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
            if working.account_membership(&cap.application, &account_user).is_some()
                || working.indexes.bindings_with_key(&BindingKey::ApplicationAccount(account.clone()).canonical())
                    .filter_map(|id| working.bindings.get(id))
                    .any(|binding| binding.proof_class == ProofClass::ApplicationDeclaration)
            {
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
        let mut pending: Vec<_> = self
            .indexes
            .bindings_with_key(&BindingKey::ApplicationAccount(account).canonical())
            .filter_map(|binding| self.bindings.get(binding))
            // Rebound keys belong to their original relation's lineage, even after reversal.
            .filter(|binding| binding.predecessor.is_none())
            .map(|binding| binding.membership_id.clone())
            .collect();
        let mut visited = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if !visited.insert(id.clone()) {
                continue;
            }
            let membership = self.memberships.get(&id)?;
            if self.is_repaired_terminal_merge_successor(&id) {
                continue;
            }
            if !membership.state.is_terminal() {
                return Some(membership);
            }
            pending.extend(membership.successor.iter().cloned());
            pending.extend(
                self.memberships_of(&membership.subject)
                    .filter(|next| next.predecessor.as_ref() == Some(&id))
                    .map(|next| next.membership_id.clone()),
            );
            for case in self.indexes.merges_of(&id) {
                let merge = self.merges.get(case)?;
                if merge.split_repaired_by.is_none() {
                    pending.extend(
                        merge
                            .memberships
                            .iter()
                            .filter(|entry| entry.origin_membership == id)
                            .filter_map(|entry| indexes::merge_target(&entry.outcome))
                            .cloned(),
                    );
                }
            }
        }
        None
    }

    /// Historical application declaration, including revoked bindings. This is unclaimed
    /// provenance, never proof of a person claim; absence does not establish a claim.
    /// The returned binding may belong to a predecessor or an unrepaired merge origin.
    pub fn membership_claim(&self, membership: &MembershipId) -> Option<&BindingRecord> {
        let mut pending = vec![membership.clone()];
        let mut visited = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if !visited.insert(id.clone()) {
                continue;
            }
            if self.is_repaired_terminal_merge_successor(&id) {
                continue;
            }
            // Only original declarations establish provenance. Rebind copies are resolved
            // through the merge manifest, whose reversal removes the mistaken attribution.
            if let Some(binding) = self
                .indexes
                .bindings_of(&id)
                .filter_map(|binding| self.bindings.get(binding))
                .find(|binding| {
                    binding.proof_class == ProofClass::ApplicationDeclaration
                        && binding.predecessor.is_none()
                })
            {
                return Some(binding);
            }
            pending.extend(self.memberships.get(&id)?.predecessor.iter().cloned());
            for case in self.indexes.merges_of(&id) {
                let merge = self.merges.get(case)?;
                if merge.split_repaired_by.is_none() {
                    pending.extend(
                        merge
                            .memberships
                            .iter()
                            .filter(|entry| indexes::merge_target(&entry.outcome) == Some(&id))
                            .map(|entry| entry.origin_membership.clone()),
                    );
                }
            }
        }
        None
    }

    /// A repaired merge's terminal successor is a mistaken attribution, not the
    /// continuing human's history. A still-live ambiguous successor remains confined
    /// by its declaration until adjudication resolves it.
    fn is_repaired_terminal_merge_successor(&self, membership: &MembershipId) -> bool {
        self.memberships
            .get(membership)
            .is_some_and(|record| record.state.is_terminal())
            && self.indexes.merges_of(membership).any(|case| {
                self.merges.get(case).is_some_and(|merge| {
                    merge.split_repaired_by.is_some()
                        && merge.memberships.iter().any(|entry| {
                            matches!(&entry.outcome,
                            MergeMembershipOutcome::SupersededWithSuccessor { successor_membership }
                            if successor_membership == membership)
                        })
                })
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
    fn operator_rejoin_retains_the_declaration_of_its_predecessor() {
        let mut harness = register();
        let name = "enr-0123456789abcdef0123456789abcdef";
        let first = harness
            .register
            .enrol_application_account(
                &capability(EnrolmentOrigin::Workload),
                ApplicationUserId::new("declared-user").unwrap(),
                subject(name),
                epoch("epoch-declared"),
            )
            .unwrap()
            .membership
            .unwrap();
        harness
            .leave_as(&subject(name), &application(APP_A))
            .unwrap();
        harness.close_departure_as(&first).unwrap();
        let (next, _) = harness
            .join_existing(name, APP_A, "operator-rejoin")
            .unwrap();
        assert!(harness.membership_claim(&next).is_some());
        let restored = restore_sealed_roundtrip(&harness.register);
        assert!(restored.membership_claim(&next).is_some());
        assert_eq!(
            restored
                .account_membership(
                    &application(APP_A),
                    &ApplicationUserId::new("declared-user").unwrap()
                )
                .unwrap()
                .membership_id,
            next
        );
    }

    #[test]
    fn merge_preserves_omitted_and_unlinked_declaration_provenance_after_restore() {
        for existing_target in [false, true] {
            for unlinked in [false, true] {
                for rebind in [false, true] {
                    if unlinked && rebind {
                        continue;
                    }
                    for ambiguous in [false, true] {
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
                                    duplicate: duplicate.clone(),
                                    rebind: if rebind {
                                        BTreeSet::from([declaration.clone()])
                                    } else {
                                        BTreeSet::new()
                                    },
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
                            .unwrap()
                            .clone();
                        let provenance = harness.membership_claim(&target).unwrap();
                        assert_eq!(provenance.proof_class, ProofClass::ApplicationDeclaration);
                        assert_eq!(provenance.key, harness.binding(&declaration).unwrap().key);
                        let restored = restore_sealed_roundtrip(&harness.register);
                        assert_whole_state_eq(&restored, &harness.register);
                        assert_eq!(restored.membership_claim(&target), Some(provenance));
                        let user = ApplicationUserId::new("declared-user").unwrap();
                        assert_eq!(
                            restored
                                .account_membership(&application(APP_A), &user)
                                .unwrap()
                                .membership_id,
                            target
                        );
                        let assignments = merged
                            .memberships
                            .iter()
                            .map(|entry| {
                                let assignment = if entry.origin_membership == source {
                                    if ambiguous {
                                        SplitAssignment::Ambiguous
                                    } else {
                                        SplitAssignment::AssignTo {
                                            subject: duplicate.clone(),
                                        }
                                    }
                                } else {
                                    SplitAssignment::RemainsWith {
                                        subject: entry.origin_subject.clone(),
                                    }
                                };
                                (entry.origin_membership.clone(), assignment)
                            })
                            .collect();
                        harness
                            .split_merge(
                                &adjudicator(),
                                SplitAuthorization {
                                    case: case("case-declaration-split"),
                                    merge_case: case("case-declaration"),
                                    assignments,
                                },
                            )
                            .unwrap();
                        let after = restore_sealed_roundtrip(&harness.register);
                        assert_whole_state_eq(&after, &harness.register);
                        if !ambiguous {
                            let member = after
                                .account_membership(&application(APP_A), &user)
                                .unwrap();
                            assert_eq!(member.subject, duplicate);
                            assert!(after.membership_claim(&member.membership_id).is_some());
                            if existing_target {
                                assert!(after.membership_claim(&target).is_none());
                                assert_ne!(member.membership_id, target);
                            }
                        } else if !existing_target {
                            assert!(after.membership_claim(&target).is_some());
                            assert_eq!(
                                after
                                    .account_membership(&application(APP_A), &user)
                                    .unwrap()
                                    .membership_id,
                                target
                            );
                        } else {
                            assert!(after.membership_claim(&target).is_none());
                            assert!(
                                after
                                    .account_membership(&application(APP_A), &user)
                                    .is_none()
                            );
                        }
                        let mut replay = after.clone();
                        assert!(matches!(
                            replay.enrol_application_account(
                                &capability(EnrolmentOrigin::Workload),
                                user.clone(),
                                subject("enr-bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"),
                                epoch("epoch-retry"),
                            ),
                            Err(IdentityError::BindingKeyReserved { .. })
                        ));
                    }
                }
            }
        }
    }

    fn repro_setup() -> (RegisterHarness, SubjectId, ApplicationUserId, MembershipId) {
        repro_setup_with_assignment(false)
    }

    fn repro_setup_with_assignment(
        ambiguous: bool,
    ) -> (RegisterHarness, SubjectId, ApplicationUserId, MembershipId) {
        let mut harness = register();
        settled_person(&mut harness, "alice", APP_B, "alice-user");
        let duplicate = subject("enr-0123456789abcdef0123456789abcdef");
        let user = ApplicationUserId::new("declared-user").unwrap();
        let source = harness
            .register
            .enrol_application_account(
                &capability(EnrolmentOrigin::Workload),
                user.clone(),
                duplicate.clone(),
                epoch("epoch-declared"),
            )
            .unwrap()
            .membership
            .unwrap();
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
                    duplicate: duplicate.clone(),
                    rebind: BTreeSet::new(),
                },
            )
            .unwrap();
        let assignments = merged
            .memberships
            .iter()
            .map(|entry| {
                let assignment = if entry.origin_membership == source {
                    if ambiguous {
                        SplitAssignment::Ambiguous
                    } else {
                        SplitAssignment::AssignTo {
                            subject: duplicate.clone(),
                        }
                    }
                } else {
                    SplitAssignment::RemainsWith {
                        subject: entry.origin_subject.clone(),
                    }
                };
                (entry.origin_membership.clone(), assignment)
            })
            .collect();
        harness
            .split_merge(
                &adjudicator(),
                SplitAuthorization {
                    case: case("case-declaration-split"),
                    merge_case: case("case-declaration"),
                    assignments,
                },
            )
            .unwrap();
        (harness, duplicate, user, source)
    }

    #[test]
    fn repro_a_continuing_person_later_join_inherits_declaration_after_split() {
        let (mut harness, _duplicate, _user, _source) = repro_setup();
        let (alice_a, _) = harness.join_existing("alice", APP_A, "alice-own").unwrap();
        let record = harness.membership(&alice_a).unwrap().clone();
        eprintln!(
            "alice new membership {:?} predecessor {:?}",
            alice_a, record.predecessor
        );
        let claim = harness
            .membership_claim(&alice_a)
            .map(|b| (b.membership_id.clone(), b.key.clone()));
        eprintln!("claim on alice: {claim:?}");
        assert!(
            claim.is_none(),
            "alice inherited another human's declaration"
        );
        let restored = restore_sealed_roundtrip(&harness.register);
        assert_whole_state_eq(&restored, &harness.register);
        assert!(restored.membership_claim(&alice_a).is_none());
    }

    #[test]
    fn repro_b_account_resolves_to_continuing_person_after_origin_departs() {
        let (mut harness, duplicate, user, _source) = repro_setup();
        let restored = harness
            .account_membership(&application(APP_A), &user)
            .unwrap()
            .clone();
        assert_eq!(restored.subject, duplicate);
        harness.leave_as(&duplicate, &application(APP_A)).unwrap();
        harness.close_departure_as(&restored.membership_id).unwrap();
        assert!(
            harness
                .account_membership(&application(APP_A), &user)
                .is_none()
        );
        let (alice_a, _) = harness.join_existing("alice", APP_A, "alice-own").unwrap();
        let found = harness
            .account_membership(&application(APP_A), &user)
            .map(|m| (m.membership_id.clone(), m.subject.clone()));
        eprintln!("account declared-user resolves to {found:?}; alice membership {alice_a:?}");
        assert!(
            found.is_none(),
            "declared-user resolved to another human's membership"
        );
        let restored = restore_sealed_roundtrip(&harness.register);
        assert_whole_state_eq(&restored, &harness.register);
        assert!(
            restored
                .account_membership(&application(APP_A), &user)
                .is_none()
        );
        assert!(restored.membership_claim(&alice_a).is_none());
    }

    #[test]
    fn repaired_ambiguous_successor_stops_propagating_when_it_terminates() {
        let (mut harness, _, user, source) = repro_setup_with_assignment(true);
        let successor = harness
            .membership(&source)
            .unwrap()
            .successor
            .clone()
            .unwrap();
        assert_eq!(
            harness.membership(&successor).unwrap().state,
            MembershipState::Suspended
        );
        assert!(harness.membership_claim(&successor).is_some());
        assert_eq!(
            harness
                .account_membership(&application(APP_A), &user)
                .unwrap()
                .membership_id,
            successor
        );
        let restored = restore_sealed_roundtrip(&harness.register);
        assert!(restored.membership_claim(&successor).is_some());
        assert_eq!(
            restored
                .account_membership(&application(APP_A), &user)
                .unwrap()
                .membership_id,
            successor
        );

        harness
            .leave_as(&subject("alice"), &application(APP_A))
            .unwrap();
        harness.close_departure_as(&successor).unwrap();
        let (alice_a, _) = harness.join_existing("alice", APP_A, "alice-own").unwrap();
        assert!(harness.membership_claim(&alice_a).is_none());
        assert!(
            harness
                .account_membership(&application(APP_A), &user)
                .is_none()
        );
        let restored = restore_sealed_roundtrip(&harness.register);
        assert_whole_state_eq(&restored, &harness.register);
        assert!(restored.membership_claim(&alice_a).is_none());
        assert!(
            restored
                .account_membership(&application(APP_A), &user)
                .is_none()
        );
    }

    #[test]
    fn general_account_login_cannot_mint_a_declaration() {
        let harness = register();
        assert_eq!(
            harness
                .authenticate_account_login(
                    &provisioner(),
                    account_ref(APP_A, "declared-user"),
                    &application(APP_A),
                    ProofClass::ApplicationDeclaration,
                )
                .unwrap_err(),
            IdentityError::NamespaceUnsupported {
                detail: "application declarations require a sealed enrolment capability".to_owned(),
            }
        );
        assert!(
            harness
                .authenticate_account_login(
                    &provisioner(),
                    account_ref(APP_A, "operator-user"),
                    &application(APP_A),
                    ProofClass::ApplicationCredential,
                )
                .is_ok()
        );
    }
}
