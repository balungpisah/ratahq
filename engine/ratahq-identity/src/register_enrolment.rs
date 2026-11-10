use super::*;
use crate::{AccountNamespace, ApplicationUserId, EnrolmentCapability, EnrolmentOrigin};

impl IdentityRegister {
    /// Returns the creation ceremony at commit; the command subsequently activates its membership.
    pub fn enrol_application_account(
        &mut self,
        cap: &EnrolmentCapability,
        account_user: ApplicationUserId,
        subject: SubjectId,
        participation_epoch: ParticipationEpochId,
    ) -> Result<CeremonyRecord, IdentityError> {
        self.preflighted(|register| {
            register.transact(|working| {
                let tenant = working.owning_tenant(&cap.application)?;
            if tenant != cap.tenant {
                return Err(IdentityError::ApplicationTenantImmutable {
                    application: cap.application.to_string(),
                    owning_tenant: tenant.to_string(),
                    attempted_tenant: cap.tenant.to_string(),
                });
            }
            if cap.origin == EnrolmentOrigin::Workload {
                let suffix = subject.as_str().strip_prefix("enr-").unwrap_or("");
                if suffix.len() != 32
                    || !suffix.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
                {
                    return Err(IdentityError::InvalidIdentifier {
                        field: "subject",
                        reason: "workload enrolment requires enr- followed by 32 lowercase hexadecimal digits".to_owned(),
                    });
                }
            }
            let (provisioner, policy, adjudicator) = cap.ceremony_roles();
            let account = ApplicationAccountRef::new(
                cap.application.clone(),
                AccountNamespace::new("local")?,
                account_user.clone(),
                NamespaceVersion::new("v1")?,
            );
            if working.account_membership(&cap.application, &account_user).is_some() {
                return Err(IdentityError::BindingKeyReserved {
                    key: BindingKey::ApplicationAccount(account).canonical(),
                });
            }
            let proof = match cap.origin {
                EnrolmentOrigin::Operator => ProofClass::ApplicationCredential,
                EnrolmentOrigin::Workload => ProofClass::ApplicationDeclaration,
            };
            let authenticated = AuthenticatedPrincipal::from_account_login(
                account, cap.application.clone(), proof,
            )?;
            let record = working.run_create_or_bind(
                &provisioner,
                CreateOrBindRequest {
                    authenticated,
                    application: cap.application.clone(),
                    route: CreationRoute::DirectSignup,
                    branch: CeremonyBranch::CreateProvisionalPerson {
                        subject: subject.clone(), participation_epoch,
                    },
                },
            )?;
            working.activate_participation_epoch(&policy, &subject)?;
            working.canonicalize_person(&adjudicator, &subject, "duplicate-review-complete")?;
            let membership = record.membership.as_ref().ok_or_else(|| IdentityError::NamespaceUnsupported {
                detail: "create-or-bind returned no membership for a created person".to_owned(),
            })?;
            working.transition_membership(
                &provisioner, membership, MembershipTransition::Activate, "provisioning-activated",
            )?;
            Ok(record)
            })
        })
    }

    pub fn account_membership(
        &self,
        application: &ApplicationId,
        account_user: &ApplicationUserId,
    ) -> Option<&MembershipRecord> {
        let account = ApplicationAccountRef::new(
            application.clone(),
            AccountNamespace::new("local").ok()?,
            account_user.clone(),
            NamespaceVersion::new("v1").ok()?,
        );
        self.indexes
            .bindings_with_key(&BindingKey::ApplicationAccount(account).canonical())
            .filter_map(|binding| self.bindings.get(binding))
            .filter_map(|binding| self.memberships.get(&binding.membership_id))
            .find(|membership| !membership.state.is_terminal())
    }

    /// Historical application declaration, including revoked bindings. This is unclaimed
    /// provenance, never proof of a person claim; absence does not establish a claim.
    pub fn membership_claim(&self, membership: &MembershipId) -> Option<&BindingRecord> {
        self.indexes
            .bindings_of(membership)
            .filter_map(|binding| self.bindings.get(binding))
            .find(|binding| {
                &binding.membership_id == membership
                    && binding.proof_class == ProofClass::ApplicationDeclaration
            })
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::register::test_support::*;

    fn capability(origin: EnrolmentOrigin) -> EnrolmentCapability {
        test_bootstrap().grant_enrolment(
            TenantId::new(TENANT).unwrap(),
            application(APP_A),
            ActorRef::new(TEST_ACTOR_REF).unwrap(),
            origin,
        )
    }

    #[test]
    fn operator_enrolment_preserves_the_existing_ceremony_bytes() {
        let mut original = register();
        let mut shared = original.register.clone();
        let record = direct_signup(&mut original, "alice", APP_A, "user-1");
        original
            .activate_participation_epoch(&policy(), &subject("alice"))
            .unwrap();
        original
            .canonicalize_person(
                &adjudicator(),
                &subject("alice"),
                "duplicate-review-complete",
            )
            .unwrap();
        original
            .register
            .transition_membership(
                &provisioner(),
                record.membership.as_ref().unwrap(),
                MembershipTransition::Activate,
                "provisioning-activated",
            )
            .unwrap();
        let actual = shared
            .enrol_application_account(
                &capability(EnrolmentOrigin::Operator),
                ApplicationUserId::new("user-1").unwrap(),
                subject("alice"),
                epoch("epoch-alice"),
            )
            .unwrap();
        assert_eq!(actual, record);
        assert_eq!(shared, original.register);
        let mut expected_bytes = Vec::new();
        let mut actual_bytes = Vec::new();
        original
            .register
            .write_snapshot(&mut expected_bytes)
            .unwrap();
        shared.write_snapshot(&mut actual_bytes).unwrap();
        assert_eq!(actual_bytes, expected_bytes);
    }

    #[test]
    fn workload_enrolment_is_active_with_historical_unverified_declaration() {
        let mut harness = register();
        let register = &mut harness.register;
        let user = ApplicationUserId::new("user-1").unwrap();
        let record = register
            .enrol_application_account(
                &capability(EnrolmentOrigin::Workload),
                user.clone(),
                subject("enr-0123456789abcdef0123456789abcdef"),
                epoch("epoch-1"),
            )
            .unwrap();
        let membership = record.membership.unwrap();
        let declaration_events: Vec<_> = register
            .events()
            .iter()
            .filter(|event| event.proof_class == Some(ProofClass::ApplicationDeclaration))
            .collect();
        assert!(!declaration_events.is_empty());
        for event in declaration_events {
            assert_eq!(event.actor.actor_ref.as_str(), TEST_ACTOR_REF);
            assert!(
                serde_json::to_string(event)
                    .unwrap()
                    .contains("\"application-declaration\"")
            );
        }
        assert_eq!(
            register
                .account_membership(&application(APP_A), &user)
                .unwrap()
                .membership_id,
            membership
        );
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Active
        );
        let declaration = register.membership_claim(&membership).unwrap();
        assert_eq!(
            declaration.proof_class.as_token(),
            "application-declaration"
        );
        assert_eq!(
            serde_json::to_string(&declaration.proof_class).unwrap(),
            "\"application-declaration\""
        );
        let binding = declaration.binding_id.clone();
        register.unlink_as(&binding).unwrap();
        assert!(register.membership_claim(&membership).is_some());
        assert!(
            register
                .account_membership(&application(APP_A), &user)
                .is_some()
        );
        let restored = restore_sealed_roundtrip(register);
        assert!(restored.membership_claim(&membership).is_some());
        assert!(matches!(
            register.enrol_application_account(
                &capability(EnrolmentOrigin::Workload),
                user,
                subject("enr-1123456789abcdef0123456789abcdef"),
                epoch("epoch-2")
            ),
            Err(IdentityError::BindingKeyReserved { .. })
        ));
        assert!(
            register
                .membership_claim(&MembershipId::new("absent").unwrap())
                .is_none()
        );
    }

    #[test]
    fn enrolment_refusals_leave_every_row_unchanged() {
        let mut harness = register();
        let register = &mut harness.register;
        let user = ApplicationUserId::new("user-1").unwrap();
        for invalid in ["alice", "enr-0123456789ABCDEF0123456789abcdef", "enr-0123"] {
            let before = register.clone();
            assert!(
                register
                    .enrol_application_account(
                        &capability(EnrolmentOrigin::Workload),
                        user.clone(),
                        subject(invalid),
                        epoch("epoch-1")
                    )
                    .is_err()
            );
            assert_eq!(*register, before);
        }
        let foreign = test_bootstrap().grant_enrolment(
            TenantId::new("foreign").unwrap(),
            application(APP_A),
            ActorRef::new(TEST_ACTOR_REF).unwrap(),
            EnrolmentOrigin::Operator,
        );
        assert!(
            register
                .enrol_application_account(
                    &foreign,
                    user.clone(),
                    subject("alice"),
                    epoch("epoch-1")
                )
                .is_err()
        );
        register
            .enrol_application_account(
                &capability(EnrolmentOrigin::Operator),
                user.clone(),
                subject("alice"),
                epoch("epoch-1"),
            )
            .unwrap();
        let before = register.clone();
        assert!(
            register
                .enrol_application_account(
                    &capability(EnrolmentOrigin::Operator),
                    user,
                    subject("bob"),
                    epoch("epoch-2")
                )
                .is_err()
        );
        assert_eq!(*register, before);
        assert!(
            register
                .enrol_application_account(
                    &capability(EnrolmentOrigin::Operator),
                    ApplicationUserId::new("user-2").unwrap(),
                    subject("alice"),
                    epoch("epoch-2")
                )
                .is_err()
        );
        assert_eq!(*register, before);
    }

    #[test]
    fn enrolment_rolls_back_when_a_later_ceremony_step_exhausts_the_journal() {
        for remaining in [5, 6, 7] {
            let mut harness = register();
            harness.register.next_sequence = u64::MAX - remaining;
            let before = harness.register.clone();
            let mut bytes_before = Vec::new();
            before.write_snapshot(&mut bytes_before).unwrap();
            assert_eq!(
                harness
                    .register
                    .enrol_application_account(
                        &capability(EnrolmentOrigin::Operator),
                        ApplicationUserId::new("user-1").unwrap(),
                        subject("alice"),
                        epoch("epoch-1")
                    )
                    .unwrap_err(),
                IdentityError::OrdinalCeilingReached {
                    counter: "sequence"
                }
            );
            assert_eq!(harness.register, before);
            let mut bytes_after = Vec::new();
            harness.register.write_snapshot(&mut bytes_after).unwrap();
            assert_eq!(bytes_after, bytes_before);
        }
    }

    #[test]
    fn enrolment_refuses_an_unknown_application_with_the_exact_error() {
        let mut harness = register();
        let capability = test_bootstrap().grant_enrolment(
            TenantId::new(TENANT).unwrap(),
            application("unknown-app"),
            ActorRef::new(TEST_ACTOR_REF).unwrap(),
            EnrolmentOrigin::Workload,
        );
        let before = harness.register.clone();
        assert_eq!(
            harness
                .register
                .enrol_application_account(
                    &capability,
                    ApplicationUserId::new("user-1").unwrap(),
                    subject("enr-0123456789abcdef0123456789abcdef"),
                    epoch("epoch-1")
                )
                .unwrap_err(),
            IdentityError::ApplicationNotRegistered {
                application: "unknown-app".to_owned()
            }
        );
        assert_eq!(harness.register, before);
    }

    #[test]
    fn merge_preserves_omitted_and_unlinked_declaration_provenance_after_restore() {
        for existing_target in [false, true] {
            for unlinked in [false, true] {
                let mut harness = register();
                settled_person(&mut harness, "alice", APP_B, "alice-user");
                if existing_target {
                    harness
                        .join_existing("alice", APP_A, "alice-other")
                        .unwrap();
                }
                let duplicate = subject("enr-0123456789abcdef0123456789abcdef");
                let record = harness
                    .register
                    .enrol_application_account(
                        &capability(EnrolmentOrigin::Workload),
                        ApplicationUserId::new("declared-user").unwrap(),
                        duplicate.clone(),
                        epoch("epoch-declared"),
                    )
                    .unwrap();
                let source = record.membership.unwrap();
                let declaration = harness
                    .membership_claim(&source)
                    .unwrap()
                    .binding_id
                    .clone();
                if unlinked {
                    harness.register.unlink_as(&declaration).unwrap();
                }
                harness
                    .open_resolution_case(
                        &adjudicator(),
                        &duplicate,
                        case("case-declaration"),
                        DuplicateRiskDecision::SuspectedDuplicate,
                        "identity-resolution-case-opened",
                    )
                    .unwrap();
                let merged = harness
                    .merge_persons(
                        &adjudicator(),
                        MergeAuthorization {
                            case: case("case-declaration"),
                            continuing: subject("alice"),
                            duplicate,
                            rebind: BTreeSet::new(),
                        },
                    )
                    .unwrap();
                let target = merged
                    .memberships
                    .iter()
                    .find_map(|entry| match &entry.outcome {
                        MergeMembershipOutcome::SupersededIntoExisting {
                            continuing_membership,
                        } => Some(continuing_membership),
                        MergeMembershipOutcome::SupersededWithSuccessor {
                            successor_membership,
                        } => Some(successor_membership),
                        _ => None,
                    })
                    .unwrap();
                let provenance = harness.membership_claim(target).unwrap();
                assert_eq!(provenance.proof_class, ProofClass::ApplicationDeclaration);
                assert_eq!(provenance.state, BindingState::Revoked);
                assert_eq!(provenance.key, harness.binding(&declaration).unwrap().key);
                let restored = restore_sealed_roundtrip(&harness.register);
                assert_eq!(restored.membership_claim(target), Some(provenance));
            }
        }
    }
}
