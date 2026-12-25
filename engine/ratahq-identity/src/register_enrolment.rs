use super::*;
use crate::domain::MembershipClaimState;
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
                } else {
                    // The split went on with this relation as the one that points to its
                    // mistaken successor and is of its own person.
                    let mistaken: Vec<_> = merge
                        .memberships
                        .iter()
                        .filter(|entry| entry.origin_membership == id)
                        .filter_map(|entry| indexes::merge_target(&entry.outcome))
                        .collect();
                    pending.extend(
                        self.memberships_of(&membership.subject)
                            .filter(|next| {
                                next.predecessor
                                    .as_ref()
                                    .is_some_and(|before| mistaken.contains(&before))
                            })
                            .map(|next| next.membership_id.clone()),
                    );
                }
            }
        }
        None
    }
}

impl IdentityRegister {
    /// The typed claim state of one membership:
    /// - [`MembershipClaimState::Claimed`] when claimed by a human via the two-sided
    ///   RataHQ-core claim ceremony.
    /// - [`MembershipClaimState::Unclaimed`] when created by a workload declaration and not
    ///   yet claimed via that ceremony (application-route logins and invitations never claim),
    ///   neither itself nor as an earlier membership of the same person.
    /// - [`MembershipClaimState::OperatorDeclared`] when provisioned directly by an operator.
    pub fn membership_claim_state(
        &self,
        membership: &MembershipId,
    ) -> Option<MembershipClaimState> {
        let record = self.memberships.get(membership)?;
        if let Some(claim) = &record.claimed {
            return Some(MembershipClaimState::Claimed {
                claimed_at: claim.claimed_at,
                ceremony_id: claim.ceremony_id.clone(),
            });
        }
        if self.membership_claim(membership).is_some() && !self.follows_own_claim(record) {
            Some(MembershipClaimState::Unclaimed)
        } else {
            Some(MembershipClaimState::OperatorDeclared)
        }
    }

    /// Whether `membership` goes on with one its own person had claimed, as after a split.
    fn follows_own_claim(&self, membership: &MembershipRecord) -> bool {
        let mut current = membership;
        while let Some(before) = current
            .predecessor
            .as_ref()
            .filter(|before| **before < current.membership_id)
            .and_then(|before| self.memberships.get(before))
            .filter(|before| before.subject == membership.subject)
        {
            if before.claimed.is_some() {
                return true;
            }
            current = before;
        }
        false
    }

    /// Register a RataHQ-core OIDC provider route (`ProviderScope::RataHqCore`), distinct from
    /// application-owned routes. Only sessions authenticated through a RataHQ-core route may
    /// complete the two-sided claim ceremony.
    ///
    /// The operator only. The first one makes `config.application` the RataHQ application, so
    /// it is refused where a tenant administrator already registered a route.
    pub fn register_ratahq_core_provider_route(
        &mut self,
        cap: &RoleCapability,
        caller_tenant: &TenantId,
        config: crate::provider_route::ProviderRouteConfig,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            require_capability(
                cap,
                &[IdentityActorRole::ConstitutionalPolicyAuthority],
                "register-ratahq-core-provider-route",
            )?;
            let tenant = register.owning_tenant(&config.application)?;
            if tenant != *caller_tenant {
                return Err(IdentityError::ApplicationTenantImmutable {
                    application: config.application.to_string(),
                    owning_tenant: tenant.to_string(),
                    attempted_tenant: caller_tenant.to_string(),
                });
            }
            let key = ProviderRoute::registry_key(&config.application, &config.route);
            if register.provider_routes.contains_key(&key) {
                return Err(IdentityError::ProviderRouteConflict {
                    reason: "the route id is already registered for this application",
                });
            }
            if !register.is_ratahq_application(&config.application)
                && register
                    .provider_routes
                    .unordered_iter()
                    .any(|(_, route)| route.application() == &config.application)
            {
                return Err(IdentityError::ProviderRouteConflict {
                    reason: "the application already has product routes",
                });
            }
            let route = ProviderRoute::from_config_with_scope(
                config,
                tenant.clone(),
                crate::provider_route::ProviderScope::RataHqCore,
            )?;
            register.require_sequence_headroom(1)?;
            let kind = IdentityEventKind::ProviderRouteRegistered {
                route: route.route().to_string(),
                canonical_issuer: route.canonical_issuer().clone(),
                namespace_scope_kind: route.namespace_scope_kind(),
                namespace_version: route.namespace_version().clone(),
                key_set_version: route.key_set_version(),
                key_ids: route.key_ids(),
            };
            let application = route.application().clone();
            register.provider_routes.insert(key, route);
            register.append(
                cap,
                kind,
                EventRefs {
                    application: Some(application),
                    tenant: Some(tenant),
                    ..EventRefs::default()
                },
                "ratahq-core-provider-route-registered",
                DependencyFence::NONE,
            )
        })
    }

    /// Execute the person-consented half of the two-sided claim ceremony: re-parent an
    /// `Unclaimed` workload-enrolled membership onto the signed-in human's canonical
    /// [`SubjectId`] WITHOUT changing its [`MembershipHandle`], transitioning its claim state
    /// to [`MembershipClaimState::Claimed`].
    ///
    /// Enforces:
    /// - `cap` must be a live `Ordinary` session authenticated through a
    ///   `ProviderScope::RataHqCore` OIDC route (application-route logins and invitations
    ///   never transition a membership to `Claimed`).
    /// - The canonical person must be `Canonical`, currently controlled, free of uncertainty,
    ///   and on an `Active` participation epoch.
    /// - `target_membership_id` must be `Active`, in the same tenant, currently `Unclaimed`,
    ///   and not already owned by `cap.subject`.
    /// - `cap.subject` must not already hold a pair-reserving membership in the target
    ///   membership's application.
    pub fn claim_unclaimed_membership(
        &mut self,
        cap: &SubjectCapability,
        target_membership_id: &MembershipId,
        ceremony_id: &str,
        now: u64,
    ) -> Result<MembershipRecord, IdentityError> {
        self.preflighted(|register| {
            register.transact(|working| {
                working.require_subject(cap, "claim-membership", &cap.subject)?;
                if !working.is_ratahq_core_session(cap) {
                    return Err(IdentityError::SubjectCapabilityRefused {
                        reason: "claiming requires a RataHQ-core OIDC session",
                    });
                }
                let session_membership_id = cap
                    .relation
                    .as_ref()
                    .map(|relation| relation.membership.clone())
                    .ok_or(IdentityError::SubjectCapabilityRefused {
                        reason: "session has no membership relation",
                    })?;
                let session_tenant = working
                    .memberships
                    .get(&session_membership_id)
                    .map(|m| m.tenant.clone())
                    .ok_or_else(|| IdentityError::UnknownMembership {
                        membership: session_membership_id.to_string(),
                    })?;
                let canonical_subject = cap.subject.clone();
                let canonical_person =
                    working.persons.get(&canonical_subject).ok_or_else(|| {
                        IdentityError::UnknownSubject {
                            subject: canonical_subject.to_string(),
                        }
                    })?;
                if *canonical_person.disposition() != PersonDisposition::Canonical
                    || !canonical_person.control().is_current()
                    || canonical_person.uncertainty().is_some()
                    || canonical_person.participation().status() != ParticipationEpochStatus::Active
                {
                    return Err(IdentityError::SubjectCapabilityRefused {
                        reason: "canonical person is not eligible to claim memberships",
                    });
                }
                let canonical_epoch = canonical_person.participation().epoch().clone();
                let target = working
                    .memberships
                    .get(target_membership_id)
                    .cloned()
                    .ok_or_else(|| IdentityError::UnknownMembership {
                        membership: target_membership_id.to_string(),
                    })?;
                if target.tenant != session_tenant {
                    return Err(IdentityError::SubjectCapabilityRefused {
                        reason: "target membership belongs to another tenant",
                    });
                }
                if target.state != MembershipState::Active {
                    return Err(IdentityError::SubjectCapabilityRefused {
                        reason: "target membership is not active",
                    });
                }
                if working.membership_claim_state(target_membership_id)
                    != Some(crate::domain::MembershipClaimState::Unclaimed)
                {
                    return Err(IdentityError::SubjectCapabilityRefused {
                        reason: "target membership is not unclaimed",
                    });
                }
                if target.subject == canonical_subject {
                    return Err(IdentityError::SubjectCapabilityRefused {
                        reason: "target membership already belongs to this person",
                    });
                }
                if working.open_return(&target.subject).is_some() {
                    return Err(IdentityError::SubjectCapabilityRefused {
                        reason: "the account of the membership's person is being returned",
                    });
                }
                let new_pair = pair_key(&canonical_subject, &target.application);
                if working.pair_reservations.contains_key(&new_pair) {
                    return Err(IdentityError::SubjectCapabilityRefused {
                        reason: "canonical person already holds a membership in this application",
                    });
                }
                let next_epoch = checked_advance(target.membership_epoch, "membership-epoch")?;
                working.end_recovery_through(
                    &cap.role,
                    &target.subject,
                    target_membership_id,
                    "membership-claimed",
                )?;
                working.require_sequence_headroom(1)?;

                let old_pair = pair_key(&target.subject, &target.application);
                let claimed_after = working
                    .merges
                    .sorted_iter()
                    .filter(|(_, merge)| merge.continuing == target.subject)
                    .map(|(case, _)| case.clone())
                    .collect();
                working.indexes.move_membership(&target, &canonical_subject);
                let mut updated = target;
                let declared_subject =
                    std::mem::replace(&mut updated.subject, canonical_subject.clone());
                updated.participation_epoch = canonical_epoch;
                updated.membership_epoch = next_epoch;
                updated.controller_confirmed = true;
                updated.claimed_through = cap.binding().cloned();
                updated.claimed_after = Some(claimed_after);
                updated.claimed = Some(crate::membership::ClaimRecord {
                    claimed_at: now,
                    ceremony_id: ceremony_id.to_owned(),
                    declared_subject,
                });

                working.pair_reservations.remove(&old_pair);
                working
                    .pair_reservations
                    .insert(new_pair, target_membership_id.clone());
                working
                    .memberships
                    .insert(target_membership_id.clone(), updated.clone());
                working.append(
                    &cap.role,
                    IdentityEventKind::MembershipTransitioned {
                        transition: MembershipTransition::Activate,
                        before: MembershipState::Active.as_token().to_owned(),
                        after: MembershipState::Active.as_token().to_owned(),
                    },
                    EventRefs {
                        subject: Some(canonical_subject),
                        application: Some(updated.application.clone()),
                        tenant: Some(updated.tenant.clone()),
                        membership: Some(target_membership_id.clone()),
                        ..EventRefs::default()
                    },
                    "membership-claimed",
                    DependencyFence::NONE,
                )?;
                // A sign-in that a return of the claimant closed is no way back in through it.
                let closed: Vec<BindingId> = working
                    .provider_bindings_of(target_membership_id)
                    .filter(|binding| {
                        binding.state.holds_reservation()
                            && working.closed_by_return(&updated.subject, &binding.key)
                    })
                    .map(|binding| binding.binding_id.clone())
                    .collect();
                for binding in closed {
                    working.transition_binding(
                        &cap.role,
                        &binding,
                        BindingTransition::Revoke,
                        "claim-closed-sign-in",
                    )?;
                }
                working
                    .memberships
                    .get(target_membership_id)
                    .cloned()
                    .ok_or_else(|| IdentityError::UnknownMembership {
                        membership: target_membership_id.to_string(),
                    })
            })
        })
    }

    /// Historical application declaration, including revoked bindings. This is unclaimed
    /// provenance, never proof of a person claim; absence does not establish a claim.
    /// The returned binding may belong to a predecessor or an unrepaired merge origin.
    /// Once claimed via [`Self::claim_unclaimed_membership`], this returns `None`.
    pub fn membership_claim(&self, membership: &MembershipId) -> Option<&BindingRecord> {
        if self
            .memberships
            .get(membership)
            .is_some_and(|record| record.claimed.is_some())
        {
            return None;
        }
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
        let restored = rows_roundtrip(register);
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
        let restored = rows_roundtrip(&harness.register);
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
                        let restored = rows_roundtrip(&harness.register);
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
                        let after = rows_roundtrip(&harness.register);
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
        let restored = rows_roundtrip(&harness.register);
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
        let restored = rows_roundtrip(&harness.register);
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
        let restored = rows_roundtrip(&harness.register);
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
        let restored = rows_roundtrip(&harness.register);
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

    #[test]
    fn claim_state_distinguishes_workload_unclaimed_operator_declared_and_ratahq_core_claimed() {
        use crate::{
            domain::MembershipClaimState,
            provider_verify::test_tokens::{ed_header, ed_pinned, ed_token, route_config},
        };

        let mut harness = register();
        let tenant = TenantId::new(TENANT).unwrap();

        // The operator registers a RataHQ-core OIDC route on APP_B, then an application route.
        let core_issuer = "https://core-idp.example";
        let core_client = "core-client";
        let mut core_route_cfg = route_config(APP_B, "ratahq-core");
        core_route_cfg.issuer = core_issuer.to_owned();
        core_route_cfg.client_id = core_client.to_owned();
        core_route_cfg.authorization_endpoint = format!("{core_issuer}/authorize");
        core_route_cfg.token_endpoint = format!("{core_issuer}/token");
        core_route_cfg.keys = vec![ed_pinned("core-k1", 22)];
        harness
            .register_ratahq_core_provider_route(&policy(), &tenant, core_route_cfg)
            .unwrap();

        let app_issuer = "https://app-idp.example";
        let app_client = "app-client";
        let mut app_route_cfg = route_config(APP_B, "app-route");
        app_route_cfg.issuer = app_issuer.to_owned();
        app_route_cfg.client_id = app_client.to_owned();
        app_route_cfg.authorization_endpoint = format!("{app_issuer}/authorize");
        app_route_cfg.token_endpoint = format!("{app_issuer}/token");
        app_route_cfg.keys = vec![ed_pinned("app-k1", 11)];
        harness
            .register_provider_route(&policy(), &tenant, app_route_cfg)
            .unwrap();

        assert!(
            !harness
                .provider_route(
                    &application(APP_B),
                    &ProviderRouteId::new("app-route").unwrap()
                )
                .unwrap()
                .is_ratahq_core()
        );
        assert!(
            harness
                .provider_route(
                    &application(APP_B),
                    &ProviderRouteId::new("ratahq-core").unwrap()
                )
                .unwrap()
                .is_ratahq_core()
        );

        let now = 1_700_000_000_u64;
        let mint = |issuer: &str, client: &str, kid: &str, seed: u8, sub: &str, nonce: &str| {
            ed_token(
                &ed_header(kid),
                &serde_json::json!({
                    "iss": issuer,
                    "aud": client,
                    "sub": sub,
                    "iat": now - 5,
                    "exp": now + 300,
                    "auth_time": now - 2,
                    "nonce": nonce,
                }),
                seed,
            )
        };

        // 1. Alice signs up in APP_B through the core route and links an application-route principal.
        let core_nonce = "nonce-core-0123456789abcdef";
        let core_token = mint(
            core_issuer,
            core_client,
            "core-k1",
            22,
            "alice-core-sub",
            core_nonce,
        );
        let core_verified = harness
            .verify_provider_login(
                &application(APP_B),
                &ProviderRouteId::new("ratahq-core").unwrap(),
                &core_token,
                &crate::provider_verify::LoginExpectation {
                    nonce: core_nonce,
                    now_unix_seconds: now,
                    max_age_seconds: Some(300),
                },
            )
            .unwrap();
        let alice_b = harness
            .create_or_bind_from_login(
                core_verified,
                now,
                CreationRoute::Oauth,
                CeremonyBranch::CreateProvisionalPerson {
                    subject: subject("alice"),
                    participation_epoch: epoch("epoch-alice"),
                },
            )
            .unwrap()
            .membership
            .unwrap();
        activate_person(&mut harness, "alice", &alice_b);
        assert_eq!(
            harness.membership_claim_state(&alice_b),
            Some(MembershipClaimState::OperatorDeclared)
        );

        let app_nonce = "nonce-app-0123456789abcdef";
        let app_token = mint(
            app_issuer,
            app_client,
            "app-k1",
            11,
            "alice-app-sub",
            app_nonce,
        );
        let app_verified = harness
            .verify_provider_login(
                &application(APP_B),
                &ProviderRouteId::new("app-route").unwrap(),
                &app_token,
                &crate::provider_verify::LoginExpectation {
                    nonce: app_nonce,
                    now_unix_seconds: now,
                    max_age_seconds: Some(300),
                },
            )
            .unwrap();
        let alice_cap = harness
            .test_subject_capability(
                &subject("alice"),
                Some(&application(APP_B)),
                SubjectSessionClass::Ordinary,
            )
            .unwrap();
        harness
            .link_binding_from_login(&alice_cap, &subject("alice"), app_verified, now)
            .unwrap();

        // 2. Workload-enrol an Unclaimed membership in APP_A.
        let unclaimed_id = harness
            .register
            .enrol_application_account(
                &capability(EnrolmentOrigin::Workload),
                ApplicationUserId::new("declared-alice").unwrap(),
                subject("enr-0123456789abcdef0123456789abcdef"),
                epoch("epoch-declared"),
            )
            .unwrap()
            .membership
            .unwrap();
        let original_handle = harness.membership(&unclaimed_id).unwrap().handle.clone();
        assert_eq!(
            harness.membership_claim_state(&unclaimed_id),
            Some(MembershipClaimState::Unclaimed)
        );
        assert!(harness.membership_claim(&unclaimed_id).is_some());

        // 3. Application-route session MUST NOT be able to claim the membership!
        let app_login_nonce = "nonce-login-app-0123456789abcdef";
        let app_login_token = mint(
            app_issuer,
            app_client,
            "app-k1",
            11,
            "alice-app-sub",
            app_login_nonce,
        );
        let app_login = harness
            .verify_provider_login(
                &application(APP_B),
                &ProviderRouteId::new("app-route").unwrap(),
                &app_login_token,
                &crate::provider_verify::LoginExpectation {
                    nonce: app_login_nonce,
                    now_unix_seconds: now,
                    max_age_seconds: None,
                },
            )
            .unwrap();
        let app_session_cap = harness.login_session_capability(app_login, now).unwrap();
        assert!(!harness.is_ratahq_core_session(&app_session_cap));
        assert!(
            harness
                .claim_unclaimed_membership(&app_session_cap, &unclaimed_id, "ceremony-001", now)
                .is_err()
        );
        // State stays Unclaimed!
        assert_eq!(
            harness.membership_claim_state(&unclaimed_id),
            Some(MembershipClaimState::Unclaimed)
        );

        // 4. RataHQ-core session completes the two-sided claim ceremony!
        let core_login_nonce = "nonce-login-core-0123456789abcdef";
        let core_login_token = mint(
            core_issuer,
            core_client,
            "core-k1",
            22,
            "alice-core-sub",
            core_login_nonce,
        );
        let core_login = harness
            .verify_provider_login(
                &application(APP_B),
                &ProviderRouteId::new("ratahq-core").unwrap(),
                &core_login_token,
                &crate::provider_verify::LoginExpectation {
                    nonce: core_login_nonce,
                    now_unix_seconds: now,
                    max_age_seconds: None,
                },
            )
            .unwrap();
        let core_session_cap = harness.login_session_capability(core_login, now).unwrap();
        assert!(harness.is_ratahq_core_session(&core_session_cap));

        let claimed = harness
            .claim_unclaimed_membership(&core_session_cap, &unclaimed_id, "ceremony-001", now)
            .unwrap();
        // Re-parented onto Alice's canonical SubjectId WITHOUT changing membership_handle!
        assert_eq!(claimed.subject, subject("alice"));
        assert_eq!(claimed.handle, original_handle);
        assert_eq!(
            harness.membership_claim_state(&unclaimed_id),
            Some(MembershipClaimState::Claimed {
                claimed_at: now,
                ceremony_id: "ceremony-001".to_owned(),
            })
        );
        assert!(harness.membership_claim(&unclaimed_id).is_none());
        assert_eq!(
            harness
                .pair_reserving_membership(&subject("alice"), &application(APP_A))
                .unwrap()
                .membership_id,
            unclaimed_id
        );

        // Double-claim is refused!
        assert!(
            harness
                .claim_unclaimed_membership(&core_session_cap, &unclaimed_id, "ceremony-002", now)
                .is_err()
        );

        // Survives full row roundtrip!
        let restored = rows_roundtrip(&harness.register);
        assert_whole_state_eq(&restored, &harness.register);
        assert_eq!(
            restored.membership_claim_state(&unclaimed_id),
            Some(MembershipClaimState::Claimed {
                claimed_at: now,
                ceremony_id: "ceremony-001".to_owned(),
            })
        );
        assert!(restored.membership_claim(&unclaimed_id).is_none());

        // A merge after the claim gives the relation a successor with another id and another
        // subject. The way back leads to the claimed membership and both subjects it had.
        settled_person(&mut harness, "carol", APP_B, "carol-user");
        harness
            .open_resolution_case(
                &adjudicator(),
                &subject("alice"),
                case("case-claimed"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            )
            .unwrap();
        harness
            .merge_persons(
                &adjudicator(),
                MergeAuthorization {
                    case: case("case-claimed"),
                    continuing: subject("carol"),
                    duplicate: subject("alice"),
                    rebind: BTreeSet::new(),
                },
            )
            .unwrap();
        let successor = harness
            .pair_reserving_membership(&subject("carol"), &application(APP_A))
            .unwrap();
        assert_ne!(successor.membership_id, unclaimed_id);
        let earlier = harness.earlier_memberships(&successor.membership_id);
        assert_eq!(earlier.len(), 1);
        assert_eq!(earlier[0].membership_id, unclaimed_id);
        assert_eq!(
            earlier[0].subjects().collect::<Vec<_>>(),
            [
                &subject("alice"),
                &subject("enr-0123456789abcdef0123456789abcdef")
            ]
        );
    }

    /// A person who signs up in APP_B through its RataHQ-level route.
    fn core_member(h: &mut RegisterHarness, who: &str, sub: &str) -> (MembershipId, BindingId) {
        core_member_of(h, APP_B, who, sub)
    }

    fn core_member_of(
        h: &mut RegisterHarness,
        app: &str,
        who: &str,
        sub: &str,
    ) -> (MembershipId, BindingId) {
        let login = fresh_login(h, app, sub);
        let signed_up = h
            .create_or_bind_from_login(
                login,
                tokens::NOW,
                CreationRoute::Oauth,
                CeremonyBranch::CreateProvisionalPerson {
                    subject: subject(who),
                    participation_epoch: epoch(&format!("epoch-{who}")),
                },
            )
            .unwrap();
        let membership = signed_up.membership.unwrap();
        activate_person(h, who, &membership);
        (membership, signed_up.binding.unwrap())
    }

    /// A register whose APP_B route is RataHQ-level, and a membership a workload declared in
    /// APP_A, already joined by its owner's own login.
    fn with_declared() -> (RegisterHarness, MembershipId) {
        let mut h = register();
        h.register_ratahq_core_provider_route(
            &policy(),
            &tenant_one(),
            tokens::route_config(APP_B, "primary"),
        )
        .unwrap();
        with_route(&mut h, APP_A);
        let declared = h
            .enrol_application_account(
                &capability(EnrolmentOrigin::Workload),
                ApplicationUserId::new("declared-other").unwrap(),
                subject("enr-0123456789abcdef0123456789abcdef"),
                epoch("epoch-declared"),
            )
            .unwrap()
            .membership
            .unwrap();
        h.issue_invitation(&provisioner(), &declared, &secret(1), tokens::NOW)
            .unwrap();
        h.redeem_with(&secret(1).expose_once(), APP_A, "sub-declared", tokens::NOW)
            .unwrap();
        (h, declared)
    }

    fn claim(h: &mut RegisterHarness, sub: &str, target: &MembershipId, now: u64) {
        let cap = h
            .login_session_capability(fresh_login(h, APP_B, sub), tokens::NOW)
            .unwrap();
        h.claim_unclaimed_membership(&cap, target, "ceremony-001", now)
            .unwrap();
    }

    /// Whoever signs in to APP_A with `sub`, stepped up for `action`.
    fn stepped(
        h: &RegisterHarness,
        sub: &str,
        action: crate::subject::StepUpAction,
    ) -> SubjectCapability {
        let cap = h
            .login_session_capability(fresh_login(h, APP_A, sub), tokens::NOW)
            .unwrap();
        h.step_up(
            cap,
            fresh_login(h, APP_A, sub),
            action,
            STEP_UP_STARTED,
            tokens::NOW,
        )
        .unwrap()
    }

    fn enrol_codes(h: &mut RegisterHarness, sub: &str, seed: u8) -> Vec<String> {
        let cap = stepped(h, sub, crate::subject::StepUpAction::RecoveryCodes);
        let material = codes(seed);
        h.enroll_recovery_codes(&cap, &material, tokens::NOW)
            .unwrap();
        material.expose_once()
    }

    #[test]
    fn a_claim_settles_the_earlier_holders_recovery() {
        for contested in [false, true] {
            let (mut h, declared) = with_declared();
            core_member(&mut h, "alice", "sub-alice");
            let holder = h.membership(&declared).unwrap().subject.clone();
            let control = h.person(&holder).unwrap().control;
            let shown = enrol_codes(&mut h, "sub-declared", 23);
            h.begin_recovery_with_code(&shown[0], tokens::NOW).unwrap();
            if contested {
                let cap = h
                    .login_session_capability(fresh_login(&h, APP_A, "sub-declared"), tokens::NOW)
                    .unwrap();
                h.contest_recovery(&cap, tokens::NOW).unwrap();
            }
            claim(&mut h, "sub-alice", &declared, tokens::NOW);
            let restarted = rows_roundtrip(&h);
            assert!(!restarted.recovery_attempts.contains_key(&holder));
            assert_eq!(restarted.person(&holder).unwrap().control, control);
            assert_eq!(
                restarted.membership(&declared).unwrap().subject,
                subject("alice")
            );
        }
    }

    fn merge_into<'a>(
        h: &mut RegisterHarness,
        name: &str,
        continuing: &str,
        duplicate: &str,
        moved: impl IntoIterator<Item = &'a BindingId>,
    ) {
        h.open_resolution_case(
            &adjudicator(),
            &subject(duplicate),
            case(name),
            DuplicateRiskDecision::SuspectedDuplicate,
            "identity-resolution-case-opened",
        )
        .unwrap();
        h.merge_persons(
            &adjudicator(),
            MergeAuthorization {
                case: case(name),
                continuing: subject(continuing),
                duplicate: subject(duplicate),
                rebind: moved.into_iter().cloned().collect(),
            },
        )
        .unwrap();
    }

    /// The register as commands from before anything was recorded left it.
    fn without_records(register: &IdentityRegister) -> IdentityRegister {
        restore_patched(register, |snapshot| {
            for collection in ["memberships", "bindings", "merges"] {
                for (_, record) in snapshot[collection].as_object_mut().unwrap() {
                    let record = record.as_object_mut().unwrap();
                    for field in [
                        "claimed_through",
                        "claimed_after",
                        "added_through",
                        "bindings_since",
                    ] {
                        record.remove(field);
                    }
                }
            }
        })
    }

    /// Split `case-merge` (alias into alice, both in APP_B), across restarts.
    fn split(
        register: &IdentityRegister,
        recorded: bool,
        own: &MembershipId,
        other: &MembershipId,
        merged_at: &[(&str, u64)],
    ) -> IdentityRegister {
        let mut register = rows_roundtrip(register);
        if !recorded {
            register = without_records(&register);
        }
        let merged_at = merged_at
            .iter()
            .map(|(name, merged_at)| (case(name), *merged_at))
            .collect();
        register
            .split_merge_at(
                &adjudicator(),
                SplitAuthorization {
                    case: case("case-split"),
                    merge_case: case("case-merge"),
                    assignments: BTreeMap::from([
                        (
                            own.clone(),
                            SplitAssignment::RemainsWith {
                                subject: subject("alice"),
                            },
                        ),
                        (
                            other.clone(),
                            SplitAssignment::AssignTo {
                                subject: subject("alias"),
                            },
                        ),
                    ]),
                },
                tokens::NOW,
                None,
                &merged_at,
            )
            .unwrap();
        rows_roundtrip(&register)
    }

    fn invited(h: &mut RegisterHarness, membership: &MembershipId, sub: &str) -> BindingId {
        let_in_by_invitation(h, membership, APP_A, sub)
    }

    /// Whoever signs in to APP_A with `from` links `to`.
    fn link(h: &mut RegisterHarness, from: &str, to: &str) -> BindingId {
        let cap = stepped(h, from, crate::subject::StepUpAction::Link);
        let login = fresh_login(h, APP_A, to);
        h.link_binding_from_login(&cap, &cap.subject().clone(), login, tokens::NOW)
            .unwrap()
    }

    /// `who`, from their RataHQ-level session, links `to`.
    fn link_core(h: &mut RegisterHarness, who: &str, from: &str, to: &str) -> BindingId {
        let cap = h
            .login_session_capability(fresh_login(h, APP_B, from), tokens::NOW)
            .unwrap();
        let cap = h
            .step_up(
                cap,
                fresh_login(h, APP_B, from),
                crate::subject::StepUpAction::Link,
                STEP_UP_STARTED,
                tokens::NOW,
            )
            .unwrap();
        let login = fresh_login(h, APP_B, to);
        h.link_binding_from_login(&cap, &subject(who), login, tokens::NOW)
            .unwrap()
    }

    /// Alias, who signs in to `app`, is merged by mistake into the declared person who holds
    /// `declared`. Returns alias's sign-in there afterwards, where it was moved.
    fn merge_into_declared(
        h: &mut RegisterHarness,
        declared: &MembershipId,
        app: &str,
        moved: bool,
    ) -> Option<BindingId> {
        let holder = h.membership(declared).unwrap().subject.clone();
        let sign_in = if app == APP_A {
            let membership = login_settled(h, "alias", "sub-other");
            alice_binding(h, &membership)
        } else {
            core_member(h, "alias", "sub-other").1
        };
        let sign_in = moved.then_some(sign_in);
        merge_into(h, "case-merge", holder.as_str(), "alias", sign_in.as_ref());
        sign_in.map(|id| h.binding(&id).unwrap().successor.clone().unwrap())
    }

    /// Split `case-merge` as its manifest records, across restarts.
    fn repair(register: &IdentityRegister, recorded: bool) -> IdentityRegister {
        repair_knowing(register, recorded, None)
    }

    /// [`repair`] where the time of the merge may be known.
    fn repair_knowing(
        register: &IdentityRegister,
        recorded: bool,
        merged_at: Option<u64>,
    ) -> IdentityRegister {
        let mut register = if recorded {
            rows_roundtrip(register)
        } else {
            without_records(register)
        };
        let assignments = register
            .merge_record(&case("case-merge"))
            .unwrap()
            .memberships
            .iter()
            .map(|merged| {
                let subject = merged.origin_subject.clone();
                let assignment = match merged.outcome {
                    MergeMembershipOutcome::RemainedCurrent => {
                        SplitAssignment::RemainsWith { subject }
                    }
                    _ => SplitAssignment::AssignTo { subject },
                };
                (merged.origin_membership.clone(), assignment)
            })
            .collect();
        register
            .split_merge_at(
                &adjudicator(),
                SplitAuthorization {
                    case: case("case-split"),
                    merge_case: case("case-merge"),
                    assignments,
                },
                tokens::NOW,
                None,
                &merged_at
                    .map(|merged_at| (case("case-merge"), merged_at))
                    .into_iter()
                    .collect(),
            )
            .unwrap();
        rows_roundtrip(&register)
    }

    /// Whether the merge names the declared membership (alias was in APP_A too) or not, moved
    /// a sign-in or not, and is recorded or not.
    fn every_merge() -> impl Iterator<Item = (&'static str, bool, bool)> {
        [(APP_A, true), (APP_A, false), (APP_B, true), (APP_B, false)]
            .into_iter()
            .flat_map(|(app, recorded)| [true, false].map(|moved| (app, moved, recorded)))
    }

    #[test]
    fn a_pending_departure_refuses_a_claim_before_either_repair() {
        for listed in [true, false] {
            let (mut h, id) = with_declared();
            core_member(&mut h, "dana", "sub-dana");
            merge_into_declared(&mut h, &id, APP_A, true);
            let cap = stepped(&h, "sub-other", crate::subject::StepUpAction::Leave);
            let holder = cap.subject().clone();
            h.leave_application(&cap, &holder, &application(APP_A))
                .unwrap();
            let cap = h
                .login_session_capability(fresh_login(&h, APP_B, "sub-dana"), tokens::NOW)
                .unwrap();
            assert!(matches!(
                h.claim_unclaimed_membership(&cap, &id, "ceremony-001", tokens::NOW),
                Err(IdentityError::SubjectCapabilityRefused {
                    reason: "target membership is not active"
                })
            ));
            let after = if listed {
                let mut copy = rows_roundtrip(&h);
                copy.end_listed_split_access(
                    &policy(),
                    &case("case-merge"),
                    tokens::NOW,
                    &BTreeMap::new(),
                )
                .unwrap();
                rows_roundtrip(&copy)
            } else {
                repair(&h, true)
            };
            let row = after.membership(&id).unwrap();
            assert_eq!(row.subject, holder);
            assert_eq!(row.state, MembershipState::Active);
            assert!(after.provider_principal_bound(&fresh_login(&after, APP_A, "sub-declared")));
        }
    }

    #[test]
    fn a_split_reaches_a_membership_somebody_claimed_since_the_merge() {
        for (app, moved, recorded) in every_merge() {
            let (mut h, declared) = with_declared();
            core_member(&mut h, "dana", "sub-dana");
            let moved = merge_into_declared(&mut h, &declared, app, moved);
            let mut ended = vec![
                invited(&mut h, &declared, "sub-invited"),
                link(&mut h, "sub-invited", "sub-linked"),
            ];
            ended.extend(moved);
            enrol_codes(&mut h, "sub-linked", 23);
            outstanding_invitation(&mut h, &declared, 3);
            claim(&mut h, "sub-dana", &declared, tokens::NOW);
            ended.push(link(&mut h, "sub-linked", "sub-later"));

            let after = repair(&h, recorded);
            for binding in &ended {
                assert_eq!(after.binding(binding).unwrap().state, BindingState::Revoked);
            }
            assert!(!after.recovery_codes.contains_key(&declared));
            assert!(!invited_to(&after, &declared));
            // The membership stays hers, with the sign-in from before the merge.
            let kept = after.membership(&declared).unwrap();
            assert_eq!(kept.subject, subject("dana"));
            assert_eq!(kept.state, MembershipState::Active);
            assert!(after.provider_principal_bound(&fresh_login(&after, APP_A, "sub-declared")));
        }
    }

    #[test]
    fn a_split_keeps_what_the_claimant_added_elsewhere() {
        for (app, moved, recorded) in every_merge() {
            let (mut h, declared) = with_declared();
            let (own, first) = core_member(&mut h, "dana", "sub-dana");
            merge_into_declared(&mut h, &declared, app, moved);
            invited(&mut h, &declared, "sub-invited");
            claim(&mut h, "sub-dana", &declared, tokens::NOW);
            let second = link_core(&mut h, "dana", "sub-dana", "sub-dana-second");
            outstanding_invitation(&mut h, &own, 3);

            let after = repair(&h, recorded);
            for binding in [&first, &second] {
                assert_eq!(after.binding(binding).unwrap().state, BindingState::Active);
            }
            assert!(invited_to(&after, &own));
        }
    }

    #[test]
    fn a_split_follows_a_claimed_membership_through_a_merge_of_its_claimant() {
        for recorded in [true, false] {
            let (mut h, declared) = with_declared();
            core_member(&mut h, "dana", "sub-dana");
            core_member(&mut h, "eve", "sub-eve");
            merge_into_declared(&mut h, &declared, APP_A, true);
            let let_in = invited(&mut h, &declared, "sub-invited");
            claim(&mut h, "sub-dana", &declared, tokens::NOW);
            merge_into(&mut h, "case-later", "eve", "dana", Some(&let_in));
            let carried = h.binding(&let_in).unwrap().successor.clone().unwrap();
            let successor = h.binding(&carried).unwrap().membership_id.clone();
            let again = invited(&mut h, &successor, "sub-again");
            let own = link_core(&mut h, "eve", "sub-eve", "sub-eve-second");

            let after = repair(&h, recorded);
            for binding in [&carried, &again] {
                assert_eq!(after.binding(binding).unwrap().state, BindingState::Revoked);
            }
            assert_eq!(after.binding(&own).unwrap().state, BindingState::Active);
        }
    }

    #[test]
    fn a_split_leaves_a_membership_claimed_before_the_merge() {
        let (mut h, declared) = with_declared();
        core_member(&mut h, "dana", "sub-dana");
        let holder = h.membership(&declared).unwrap().subject.clone();
        claim(&mut h, "sub-dana", &declared, tokens::NOW);
        let (_, sign_in) = core_member(&mut h, "alias", "sub-other");
        merge_into(
            &mut h,
            "case-merge",
            holder.as_str(),
            "alias",
            Some(&sign_in),
        );
        let own = invited(&mut h, &declared, "sub-dana-invited");
        // Without a record, only a claim known to be older than the merge stays.
        for (recorded, merged_at, state) in [
            (true, None, BindingState::Active),
            (false, Some(tokens::NOW + 1), BindingState::Active),
            (false, Some(tokens::NOW), BindingState::Revoked),
            (false, None, BindingState::Revoked),
        ] {
            let after = repair_knowing(&h, recorded, merged_at);
            assert_eq!(after.binding(&own).unwrap().state, state);
        }
    }

    #[test]
    fn restore_refuses_an_earlier_holder_a_membership_cannot_have_had() {
        let (mut h, declared) = with_declared();
        let (own, _) = core_member(&mut h, "dana", "sub-dana");
        merge_into_declared(&mut h, &declared, APP_A, true);
        claim(&mut h, "sub-dana", &declared, tokens::NOW);
        let from = |membership: &MembershipId, subject: &str, merges: &[&str]| {
            restore_forged(&h, |snapshot| {
                let record = &mut snapshot["memberships"][membership.as_str()];
                record["claimed_after"] = serde_json::json!(merges);
                if record.get("claimed").is_some_and(|claim| !claim.is_null()) {
                    record["claimed"]["declared_subject"] = serde_json::json!(subject);
                }
            })
        };
        let holder = "enr-0123456789abcdef0123456789abcdef";
        from(&declared, holder, &["case-merge"]).unwrap();
        for (membership, subject, merges) in [
            (&own, holder, &["case-merge"][..]),
            (&declared, "dana", &[][..]),
            (&declared, "nobody", &["case-merge"][..]),
            (&declared, "alias", &["case-merge"][..]),
            (&declared, holder, &["case-unknown"][..]),
        ] {
            refused_with(from(membership, subject, merges), "cannot have had");
        }
    }

    #[test]
    fn a_split_suspends_a_membership_claimed_through_a_moved_sign_in() {
        let (mut h, target) = with_declared();
        let (own, _) = core_member(&mut h, "alice", "sub-alice");
        let (other, moved) = core_member(&mut h, "alias", "sub-other");
        merge_into(&mut h, "case-merge", "alice", "alias", Some(&moved));
        claim(&mut h, "sub-other", &target, tokens::NOW);
        // With a record the time never matters; without one, only a claim known to be older
        // than the merge stays.
        for (recorded, merged_at, suspended) in [
            (true, None, true),
            (true, Some(tokens::NOW + 1), true),
            (false, None, true),
            (false, Some(tokens::NOW), true),
            (false, Some(tokens::NOW + 1), false),
        ] {
            let known: Vec<_> = merged_at.map(|at| ("case-merge", at)).into_iter().collect();
            let after = split(&h, recorded, &own, &other, &known);
            assert_eq!(
                after.membership(&own).unwrap().state,
                MembershipState::Active
            );
            let state = after.membership(&target).unwrap().state;
            let login = fresh_login(&after, APP_A, "sub-declared");
            if !suspended {
                assert_eq!(state, MembershipState::Active);
                assert!(after.provider_principal_bound(&login));
                continue;
            }
            assert_eq!(state, MembershipState::Suspended);
            // The login there is free to be proved again, and opens nothing meanwhile.
            assert!(!after.provider_principal_bound(&login));
            assert!(after.login_session_capability(login, tokens::NOW).is_err());
            // The application's own account stays reserved, so it is not enrolled anew.
            for id in after.indexes.bindings_of(&target) {
                let binding = after.binding(id).unwrap();
                let expected = match binding.key {
                    BindingKey::ApplicationAccount(_) => BindingState::Quarantined,
                    BindingKey::ExternalPrincipal(_) => BindingState::Revoked,
                };
                assert_eq!(binding.state, expected);
            }
        }
    }

    #[test]
    fn a_split_leaves_a_membership_somebody_claimed_after_it_moved_on() {
        for recorded in [true, false] {
            // The moved sign-in claims the membership for alice, who is merged into carol.
            let (mut h, target) = with_declared();
            core_member(&mut h, "alice", "sub-alice");
            let (_, moved) = core_member(&mut h, "alias", "sub-other");
            core_member(&mut h, "carol", "sub-carol");
            core_member(&mut h, "dana", "sub-dana");
            let own = h
                .indexes
                .bindings_of(&target)
                .find(|id| matches!(h.binding(id).unwrap().key, BindingKey::ExternalPrincipal(_)))
                .unwrap()
                .clone();
            merge_into(&mut h, "case-merge", "alice", "alias", Some(&moved));
            claim(&mut h, "sub-other", &target, tokens::NOW);
            let let_in = invited(&mut h, &target, "sub-invited");
            merge_into(&mut h, "case-later", "carol", "alice", [&own, &let_in]);
            let next = |id: &BindingId| h.binding(id).unwrap().successor.clone().unwrap();
            let (own, let_in) = (next(&own), next(&let_in));
            let carried = h.binding(&own).unwrap().membership_id.clone();
            h.transition_membership(
                &provisioner(),
                &carried,
                MembershipTransition::Activate,
                "provisioning-activated",
            )
            .unwrap();
            let linked = link(&mut h, "sub-invited", "sub-linked");
            claim(&mut h, "sub-dana", &carried, tokens::NOW);

            let after = repair(&h, recorded);
            let kept = after.membership(&carried).unwrap();
            assert_eq!(kept.subject, subject("dana"));
            assert_eq!(kept.state, MembershipState::Active);
            let state = |id: &BindingId| after.binding(id).unwrap().state;
            // What the mistaken merge let in before her claim still ends.
            assert_eq!(state(&let_in), BindingState::Revoked);
            assert_eq!(state(&linked), BindingState::Revoked);
            // Without a record nothing tells that this one is older.
            assert_eq!(state(&own) == BindingState::Active, recorded);
        }
    }

    #[test]
    fn a_split_finds_somebody_elses_claim_anywhere_along_later_merges() {
        for recorded in [true, false] {
            // Dana claims after the first later merge, or after the second one.
            for first in [true, false] {
                let (mut h, target) = with_declared();
                core_member(&mut h, "alice", "sub-alice");
                let (_, moved) = core_member(&mut h, "alias", "sub-other");
                for (who, sub) in [
                    ("carol", "sub-carol"),
                    ("dana", "sub-dana"),
                    ("eve", "sub-eve"),
                ] {
                    core_member(&mut h, who, sub);
                }
                let mut own = h
                    .indexes
                    .bindings_of(&target)
                    .find(|id| {
                        matches!(h.binding(id).unwrap().key, BindingKey::ExternalPrincipal(_))
                    })
                    .unwrap()
                    .clone();
                merge_into(&mut h, "case-merge", "alice", "alias", Some(&moved));
                claim(&mut h, "sub-other", &target, tokens::NOW);
                let mut let_in = invited(&mut h, &target, "sub-invited");
                let mut carried = target;
                for (name, into, from, claimed) in [
                    ("case-later", "carol", "alice", first),
                    (
                        "case-last",
                        "eve",
                        if first { "dana" } else { "carol" },
                        !first,
                    ),
                ] {
                    merge_into(&mut h, name, into, from, [&own, &let_in]);
                    own = h.binding(&own).unwrap().successor.clone().unwrap();
                    let_in = h.binding(&let_in).unwrap().successor.clone().unwrap();
                    carried = h.binding(&own).unwrap().membership_id.clone();
                    h.transition_membership(
                        &provisioner(),
                        &carried,
                        MembershipTransition::Activate,
                        "provisioning-activated",
                    )
                    .unwrap();
                    if claimed {
                        claim(&mut h, "sub-dana", &carried, tokens::NOW);
                    }
                }

                let after = repair(&h, recorded);
                let kept = after.membership(&carried).unwrap();
                assert_eq!(kept.subject, subject(if first { "eve" } else { "dana" }));
                assert_eq!(kept.state, MembershipState::Active, "{recorded} {first}");
                let state = |id: &BindingId| after.binding(id).unwrap().state;
                assert_eq!(state(&let_in), BindingState::Revoked);
                assert_eq!(state(&own) == BindingState::Active, recorded);
            }
        }
    }

    #[test]
    fn a_split_ends_a_later_claim_made_through_a_moved_sign_in() {
        let (mut h, _) = with_declared();
        // A declared person of APP_B, whose membership there takes RataHQ-level sign-ins.
        let holder = "enr-1123456789abcdef0123456789abcdef";
        let elsewhere = application("app-three");
        h.register_application(&registry(), elsewhere.clone(), tenant_one())
            .unwrap();
        let mut declare = |app: &str, who: &str| {
            let cap = test_bootstrap().grant_enrolment(
                tenant_one(),
                application(app),
                crate::domain::ActorRef::new("workload").unwrap(),
                EnrolmentOrigin::Workload,
            );
            h.enrol_application_account(
                &cap,
                ApplicationUserId::new("declared-later").unwrap(),
                subject(who),
                epoch(&format!("epoch-{app}")),
            )
            .unwrap()
            .membership
            .unwrap()
        };
        let own = declare(APP_B, holder);
        let target = declare("app-three", "enr-2123456789abcdef0123456789abcdef");
        let (_, moved) = core_member(&mut h, "alias", "sub-other");
        merge_into(&mut h, "case-merge", holder, "alias", Some(&moved));
        claim(&mut h, "sub-other", &target, tokens::NOW);
        // Dana takes over the membership the moved sign-in is on, so it now signs in as her.
        h.register_application(&registry(), application("app-four"), tenant_one())
            .unwrap();
        h.register_ratahq_core_provider_route(
            &policy(),
            &tenant_one(),
            tokens::route_config("app-four", "primary"),
        )
        .unwrap();
        let (dana, _) = core_member_of(&mut h, "app-four", "dana", "sub-dana");
        assert_eq!(h.membership(&dana).unwrap().subject, subject("dana"));
        let cap = h
            .login_session_capability(fresh_login(&h, "app-four", "sub-dana"), tokens::NOW)
            .unwrap();
        h.claim_unclaimed_membership(&cap, &own, "ceremony-002", tokens::NOW)
            .unwrap();
        core_member_of(&mut h, "app-four", "carol", "sub-carol");
        merge_into(&mut h, "case-later", "carol", holder, []);
        let carried = h
            .pair_reserving_membership(&subject("carol"), &elsewhere)
            .unwrap()
            .membership_id
            .clone();
        h.transition_membership(
            &provisioner(),
            &carried,
            MembershipTransition::Activate,
            "provisioning-activated",
        )
        .unwrap();
        claim(&mut h, "sub-other", &carried, tokens::NOW);
        assert_eq!(h.membership(&carried).unwrap().subject, subject("dana"));

        let after = repair(&h, true);
        assert_eq!(
            after.membership(&carried).unwrap().state,
            MembershipState::Suspended
        );
        assert_eq!(
            after.membership(&own).unwrap().state,
            MembershipState::Active
        );
        assert_eq!(
            after.membership(&dana).unwrap().state,
            MembershipState::Active
        );
    }

    #[test]
    fn an_old_claim_is_dated_against_the_merge_that_reached_its_person() {
        // Carol claims before or after alice, with the moved sign-in, is merged into her.
        for (claimed_at, suspended) in [(tokens::NOW + 15, false), (tokens::NOW + 25, true)] {
            let (mut h, target) = with_declared();
            let (own, _) = core_member(&mut h, "alice", "sub-alice");
            let (other, moved) = core_member(&mut h, "alias", "sub-other");
            core_member(&mut h, "carol", "sub-carol");
            merge_into(&mut h, "case-merge", "alice", "alias", Some(&moved));
            if !suspended {
                claim(&mut h, "sub-carol", &target, claimed_at);
            }
            let moved = h.bindings.get(&moved).unwrap().successor.clone().unwrap();
            merge_into(&mut h, "case-later", "carol", "alice", Some(&moved));
            if suspended {
                claim(&mut h, "sub-carol", &target, claimed_at);
            }
            let known = [
                ("case-merge", tokens::NOW + 10),
                ("case-later", tokens::NOW + 20),
            ];
            let after = split(&h, false, &own, &other, &known);
            assert_eq!(
                after.membership(&target).unwrap().state == MembershipState::Suspended,
                suspended
            );
        }
    }

    /// The declared person is merged into alice by mistake and split off again.
    fn separated() -> (IdentityRegister, SubjectId, MembershipId, String) {
        let (mut h, declared) = with_declared();
        core_member(&mut h, "alice", "sub-alice");
        core_member(&mut h, "dana", "sub-dana");
        let shown = enrol_codes(&mut h, "sub-declared", 23).remove(0);
        let holder = h.membership(&declared).unwrap().subject.clone();
        merge_into(&mut h, "case-merge", "alice", holder.as_str(), None);
        let after = repair(&h, true);
        let restored = after
            .pair_reserving_membership(&holder, &application(APP_A))
            .unwrap()
            .membership_id
            .clone();
        assert_ne!(restored, declared);
        (after, holder, restored, shown)
    }

    #[test]
    fn nothing_an_application_does_gives_a_separated_person_control() {
        let (mut register, holder, restored, shown) = separated();
        assert_eq!(
            register.person(&holder).unwrap().control,
            crate::person::ControlState::Uncontrolled
        );
        assert!(!register.provider_principal_bound(&fresh_login(&register, APP_A, "sub-declared")));
        let before = register.clone();
        assert!(matches!(
            register
                .issue_invitation(&provisioner(), &restored, &secret(4), tokens::NOW)
                .unwrap_err(),
            IdentityError::InvitationRefused { .. }
        ));
        assert_whole_state_eq(&register, &before);
        outstanding_invitation(&mut register, &restored, 4);
        // The second pass starts from the stored rows.
        for _ in 0..2 {
            let before = register.clone();
            for sub in ["sub-declared", "sub-stranger"] {
                let login = fresh_login(&register, APP_A, sub);
                assert!(matches!(
                    register
                        .redeem_invitation(&secret(4).expose_once(), login, tokens::NOW)
                        .unwrap_err(),
                    IdentityError::InvitationRefused { .. }
                ));
            }
            assert!(
                register
                    .begin_recovery_with_code(&shown, tokens::NOW)
                    .is_err()
            );
            assert!(matches!(
                register.begin_recovery_as(&holder).unwrap_err(),
                IdentityError::RecoveryRefused { .. }
            ));
            assert_whole_state_eq(&register, &before);
            register = rows_roundtrip(&register);
        }
    }

    #[test]
    fn nobody_claims_the_membership_of_a_separated_person() {
        let (mut register, holder, restored, _) = separated();
        // The second pass starts from the stored rows.
        for _ in 0..2 {
            let before = register.clone();
            // The declaration came back with the relation, so only its state holds a claim off.
            assert_eq!(
                register.membership_claim_state(&restored),
                Some(crate::domain::MembershipClaimState::Unclaimed)
            );
            // Enrolling the declared name again finds the same membership and opens no other.
            let name = ApplicationUserId::new("declared-other").unwrap();
            assert_eq!(
                register
                    .account_membership(&application(APP_A), &name)
                    .unwrap()
                    .membership_id,
                restored
            );
            assert!(matches!(
                register
                    .enrol_application_account(
                        &capability(EnrolmentOrigin::Workload),
                        name,
                        subject("enr-3123456789abcdef0123456789abcdef"),
                        epoch("epoch-again"),
                    )
                    .unwrap_err(),
                IdentityError::BindingKeyReserved { .. }
            ));
            assert!(matches!(
                register
                    .transition_membership(
                        &provisioner(),
                        &restored,
                        MembershipTransition::Activate,
                        "provisioning-activated",
                    )
                    .unwrap_err(),
                IdentityError::ControlNotCurrent { .. }
            ));
            for sub in ["sub-alice", "sub-dana"] {
                let cap = register
                    .login_session_capability(fresh_login(&register, APP_B, sub), tokens::NOW)
                    .unwrap();
                assert!(matches!(
                    register
                        .claim_unclaimed_membership(&cap, &restored, "ceremony-002", tokens::NOW)
                        .unwrap_err(),
                    IdentityError::SubjectCapabilityRefused {
                        reason: "target membership is not active"
                    }
                ));
            }
            assert_whole_state_eq(&register, &before);
            assert_eq!(register.membership(&restored).unwrap().subject, holder);
            register = rows_roundtrip(&register);
        }
    }

    #[test]
    fn a_merge_an_earlier_version_split_loads_and_stays_as_it_is() {
        let (mut h, declared) = with_declared();
        let moved = merge_into_declared(&mut h, &declared, APP_A, true).unwrap();
        let added = link(&mut h, "sub-other", "sub-linked");
        // An earlier version revoked the moved sign-in alone and recorded nothing.
        let unlinked = restore_patched(&h, |snapshot| {
            snapshot["bindings"][added.as_str()]
                .as_object_mut()
                .unwrap()
                .remove("added_through")
                .unwrap();
        });
        let split = without_records(&repair(&unlinked, true));
        let mut loaded = rows_roundtrip(&split);
        assert_whole_state_eq(&loaded, &split);
        let state = |id: &BindingId| loaded.binding(id).unwrap().state;
        assert_eq!(state(&moved), BindingState::Revoked);
        assert_eq!(state(&added), BindingState::Active);

        let merge = loaded.merge_record(&case("case-merge")).unwrap();
        assert_eq!(merge.split_repaired_by, Some(case("case-split")));
        let assignments = merge
            .memberships
            .iter()
            .map(|merged| (merged.origin_membership.clone(), SplitAssignment::Ambiguous))
            .collect();
        assert!(matches!(
            loaded
                .split_merge(
                    &adjudicator(),
                    SplitAuthorization {
                        case: case("case-again"),
                        merge_case: case("case-merge"),
                        assignments,
                    },
                )
                .unwrap_err(),
            IdentityError::MergeCaseRefused { .. }
        ));
        assert_whole_state_eq(&loaded, &split);
    }

    #[test]
    fn a_split_keeps_an_account_an_operator_set_up_with_its_person() {
        // Alice has no membership in APP_A, or one of her own.
        for joined in [false, true] {
            let mut h = register();
            settled_person(&mut h, "alice", APP_B, "alice-user");
            if joined {
                h.join_existing("alice", APP_A, "alice-own").unwrap();
            }
            let name = ApplicationUserId::new("set-up").unwrap();
            h.enrol_application_account(
                &capability(EnrolmentOrigin::Operator),
                name.clone(),
                subject("alias"),
                epoch("epoch-alias"),
            )
            .unwrap();
            merge_into(&mut h, "case-merge", "alice", "alias", None);
            let mut after = repair(&h, true);
            let found = after.account_membership(&application(APP_A), &name);
            assert_eq!(
                found.map(|membership| membership.subject.clone()),
                Some(subject("alias")),
                "{joined}"
            );
            assert!(matches!(
                after.enrol_application_account(
                    &capability(EnrolmentOrigin::Operator),
                    name,
                    subject("alias-again"),
                    epoch("epoch-again"),
                ),
                Err(IdentityError::BindingKeyReserved { .. })
            ));
        }
    }

    #[test]
    fn a_split_does_not_make_a_claimed_membership_look_unclaimed() {
        // Alice has no membership in APP_A, or one of her own.
        for joined in [false, true] {
            let (mut h, target) = with_declared();
            core_member(&mut h, "alice", "sub-alice");
            core_member(&mut h, "alias", "sub-other");
            core_member(&mut h, "dana", "sub-dana");
            if joined {
                h.join_existing("alice", APP_A, "alice-own").unwrap();
            }
            claim(&mut h, "sub-other", &target, tokens::NOW);
            merge_into(&mut h, "case-merge", "alice", "alias", None);
            let mut after = repair(&h, true);
            let restored = after
                .pair_reserving_membership(&subject("alias"), &application(APP_A))
                .unwrap()
                .membership_id
                .clone();
            let cap = after
                .login_session_capability(fresh_login(&after, APP_B, "sub-dana"), tokens::NOW)
                .unwrap();
            assert!(
                after
                    .claim_unclaimed_membership(&cap, &restored, "ceremony-002", tokens::NOW)
                    .is_err()
            );
            assert_eq!(
                after.membership_claim_state(&restored),
                Some(crate::domain::MembershipClaimState::OperatorDeclared),
                "{joined}"
            );
            // Its application declared it, so it stays confined to that application.
            assert_eq!(after.membership_claim(&restored).is_some(), joined);
        }
    }
}
