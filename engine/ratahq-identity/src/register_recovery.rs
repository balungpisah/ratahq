//! Compromise and recovery lifecycle for the identity register.

use sha2::{Digest, Sha256};

use super::*;
use crate::{account_return::ReturnStopper, domain::ActorRef, recovery::RecoveryBasis};

impl IdentityRegister {
    /// Record a compromise of person control: control moves to `compromised`, every
    /// pair-reserving membership is suspended, every outstanding invitation is withdrawn, and
    /// every live binding is quarantined under the exhaustive dependency fence. Every person/membership/binding epoch, revision, and
    /// the event budget is preflighted, so a refusal writes nothing. The recording actor is
    /// kept on the person with every earlier one since control was last current: none of them
    /// may complete the recovery that answers this compromise. Each membership keeps what it
    /// was before.
    ///
    /// Somebody merged away is refused: their sign-ins belong to whoever they were merged into,
    /// so it would stop none of them, and the merge could never be split again.
    pub fn record_compromise(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            require_capability(
                cap,
                &[
                    IdentityActorRole::IdentityAdjudicator,
                    IdentityActorRole::ConstitutionalPolicyAuthority,
                ],
                "record-compromise",
            )?;
            register.require_standing(subject)?;
            // A compromise is a real narrowing: recording it again for a person whose control is
            // already compromised would only re-fence what is fenced and advance its epochs. The
            // one exception is a compromise whose recorder is unknown: recording it again is how
            // an adjudicator gives the recovery that answers it a recorder to exclude.
            if let Some(person) = register.persons.get(subject)
                && person
                    .compromise_recorders()
                    .is_some_and(|recorders| !recorders.is_empty())
            {
                return Err(IdentityError::ControlNotCurrent {
                    subject: subject.to_string(),
                    control: person.control.as_token(),
                    action: "be recorded compromised again",
                });
            }
            register.apply_record_compromise(cap, subject, reason_class)?;
            register.record_closure(subject, false)
        })
    }

    pub(super) fn apply_record_compromise(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        self.preflight_compromise(subject)?;
        let person = self.person_mut(subject)?;
        let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
        let before = person.control;
        person.control = ControlState::Compromised;
        person.person_epoch = person_epoch;
        person.compromise_recorders.insert(cap.actor().actor_ref);
        let returning = self.open_return(subject).map(|open| open.return_id.clone());
        self.recovery_attempts.remove(subject);
        self.append(
            cap,
            IdentityEventKind::PersonControlChanged {
                before: before.as_token().to_owned(),
                after: "compromised".to_owned(),
            },
            EventRefs {
                subject: Some(subject.clone()),
                person_epoch: Some(person_epoch),
                ..EventRefs::default()
            },
            reason_class,
            DependencyFence::EXHAUSTIVE,
        )?;
        if let Some(return_id) = returning {
            self.append(
                cap,
                IdentityEventKind::ReturnStopped {
                    return_id,
                    by: ReturnStopper::Compromise,
                },
                EventRefs {
                    subject: Some(subject.clone()),
                    person_epoch: Some(person_epoch),
                    ..EventRefs::default()
                },
                reason_class,
                DependencyFence::NONE,
            )?;
        }
        self.withdraw_invitations_of(cap, subject, "compromise-withdrew-invitation")?;
        let settled: Vec<(MembershipId, MembershipState)> = self
            .memberships_of(subject)
            .filter(|membership| membership.state.is_pair_reserving())
            .map(|membership| (membership.membership_id.clone(), membership.settled_state()))
            .collect();
        for (id, before) in settled {
            if let Some(membership) = self.memberships.get_mut(&id) {
                membership.before_compromise = Some(before);
            }
        }
        let names: Vec<BindingId> = self
            .memberships_of(subject)
            .flat_map(|membership| self.live_bindings_of(&membership.membership_id))
            .filter(|id| {
                self.bindings.get(id).is_some_and(|name| {
                    crate::account_return::is_account_name(name)
                        && name.state == BindingState::Active
                })
            })
            .collect();
        self.fence_subject(cap, subject, reason_class, true)?;
        self.person_mut(subject)?
            .compromise_held_names
            .extend(names);
        // Its person came by none of them safely any more, so no split gives one back.
        let waiting: Vec<BindingId> = self
            .memberships_of(subject)
            .flat_map(|membership| self.provider_bindings_of(&membership.membership_id))
            .filter(|binding| binding.left_out_by_link)
            .map(|binding| binding.binding_id.clone())
            .collect();
        for id in waiting {
            if let Some(binding) = self.bindings.get_mut(&id) {
                binding.left_out_by_link = false;
            }
        }
        Ok(())
    }

    /// Hold control while an independently authenticated recovery is adjudicated, and open
    /// the recovery attempt whose quarantine ([`crate::recovery::RECOVERY_QUARANTINE_SECONDS`])
    /// must pass before an adjudicator may complete it.
    ///
    /// Only the subject may begin: the capability must be this subject's rights-recovery
    /// capability of a recovery-code origin (plan P4) at the current person epoch. The
    /// production path is [`Self::begin_recovery_with_code`], which mints that capability from
    /// a verified code inside the same command. Nothing is restored or reactivated here.
    pub fn begin_recovery(
        &mut self,
        cap: &SubjectCapability,
        subject: &SubjectId,
        now: u64,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            register.require_subject(cap, "begin-recovery", subject)?;
            if cap.class != SubjectSessionClass::RightsRecovery {
                return Err(IdentityError::SubjectMismatch {
                    action: "begin-recovery",
                    reason: "a rights-recovery session class is required",
                });
            }
            // A rights-recovery session minted from a provider login (plan §5) only reads; the
            // recovery-code origin (plan P4) alone may begin recovery.
            if cap.origin == crate::subject::SubjectOrigin::ProviderLogin {
                return Err(IdentityError::SubjectMismatch {
                    action: "begin-recovery",
                    reason: "only a recovery-code origin may begin recovery",
                });
            }
            require_capability(
                &cap.role,
                &[IdentityActorRole::SubjectController],
                "begin-recovery",
            )?;
            let membership = match cap.relation.as_ref() {
                Some(relation) => relation.membership.clone(),
                None => register
                    .memberships_of(subject)
                    .find(|membership| !membership.state.is_terminal())
                    .map(|membership| membership.membership_id.clone())
                    .ok_or(IdentityError::RecoveryRefused {
                        reason: "no membership to recover through",
                    })?,
            };
            register
                .apply_begin_recovery(&cap.role, subject, &membership, now)
                .map(|_| ())
        })
    }

    /// The control change, the attempt record and the revocation of every recovery-code set
    /// of the person, journaled. Every refusal precedes the first write. Returns the advanced
    /// person epoch.
    fn apply_begin_recovery(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        membership: &MembershipId,
        now: u64,
    ) -> Result<u64, IdentityError> {
        let person = self
            .persons
            .get(subject)
            .ok_or_else(|| IdentityError::UnknownSubject {
                subject: subject.to_string(),
            })?;
        let prior_control = person.control;
        if matches!(
            prior_control,
            ControlState::RecoveryHeld | ControlState::Uncontrolled
        ) || !person.admits_relation()
        {
            return Err(IdentityError::RecoveryRefused {
                reason: "the person cannot begin recovery",
            });
        }
        // Whoever recorded the compromise this recovery answers may not also complete it. An
        // unknown recorder could be any adjudicator, so the recovery does not begin (and
        // consumes no code) until the compromise is recorded again.
        let conflicted_adjudicators: Vec<ActorRef> = match person.compromise_recorders() {
            Some(recorders) if !recorders.is_empty() => recorders.iter().cloned().collect(),
            Some(_) => {
                return Err(IdentityError::RecoveryRefused {
                    reason: "the compromise must be recorded again before recovery begins",
                });
            }
            None => Vec::new(),
        };
        let quarantine_until = now
            .checked_add(crate::recovery::RECOVERY_QUARANTINE_SECONDS)
            .ok_or(IdentityError::RecoveryRefused {
                reason: "the quarantine end overflows",
            })?;
        let codes = self.recovery_codes.get(membership);
        if codes.is_some_and(|set| {
            !self.confirms_for_person(subject, membership, set.added_through.as_ref())
        }) {
            return Err(IdentityError::ConfirmsOneMembership {
                action: "begin-recovery",
            });
        }
        let added_through = codes.and_then(|set| set.added_through.clone());
        let revoked: Vec<MembershipId> = self
            .indexes
            .memberships_of(subject)
            .filter(|membership| self.recovery_codes.contains_key(*membership))
            .cloned()
            .collect();
        self.require_sequence_headroom(2 + revoked.len() as u64)?;
        let person = self.person_mut(subject)?;
        let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
        person.control = ControlState::RecoveryHeld;
        person.person_epoch = person_epoch;
        self.append(
            cap,
            IdentityEventKind::PersonControlChanged {
                before: prior_control.as_token().to_owned(),
                after: "recovery-held".to_owned(),
            },
            EventRefs {
                subject: Some(subject.clone()),
                person_epoch: Some(person_epoch),
                ..EventRefs::default()
            },
            "recovery-started",
            DependencyFence::EXHAUSTIVE,
        )?;
        // Every recovery code of the person is an affected authenticator: all sets go.
        for revoked_membership in revoked {
            self.remove_recovery_codes(&revoked_membership);
            self.append(
                cap,
                IdentityEventKind::RecoveryCodesRevoked,
                EventRefs {
                    subject: Some(subject.clone()),
                    membership: Some(revoked_membership),
                    ..EventRefs::default()
                },
                "recovery-started",
                DependencyFence::NONE,
            )?;
        }
        self.recovery_attempts.insert(
            subject.clone(),
            crate::recovery::RecoveryAttempt {
                begun_at: now,
                prior_control,
                contested_at: None,
                contested_through: None,
                conflicted_adjudicators,
                basis: RecoveryBasis::Code {
                    membership: membership.clone(),
                    quarantine_until,
                    added_through,
                },
            },
        );
        self.append(
            cap,
            IdentityEventKind::RecoveryBegun { quarantine_until },
            EventRefs {
                subject: Some(subject.clone()),
                membership: Some(membership.clone()),
                person_epoch: Some(person_epoch),
                ..EventRefs::default()
            },
            "recovery-started",
            DependencyFence::NONE,
        )?;
        Ok(person_epoch)
    }

    /// Enrol (or replace) the recovery codes of the capability's own membership: an ordinary
    /// session with a fresh `recovery-codes` step-up, current person control, and a membership
    /// that is neither terminal nor leaving. The codes recover the whole person, so the session's
    /// sign-in must count for the whole person (`confirms_for_person`). Only lookups and
    /// keyed verifiers are kept.
    /// Returns the set's generation.
    pub fn enroll_recovery_codes(
        &mut self,
        cap: &SubjectCapability,
        material: &crate::recovery::RecoveryCodeMaterial,
        now: u64,
    ) -> Result<u64, IdentityError> {
        self.preflighted(|register| {
            register.require_subject(cap, "enroll-recovery-codes", &cap.subject)?;
            let membership_id = cap
                .relation
                .as_ref()
                .map(|relation| relation.membership.clone())
                .ok_or(IdentityError::SubjectMismatch {
                    action: "enroll-recovery-codes",
                    reason: "the capability names no membership",
                })?;
            register.require_relation(
                cap,
                "enroll-recovery-codes",
                &membership_id,
                SubjectSessionClass::Ordinary,
            )?;
            register.require_step_up(cap, crate::subject::StepUpAction::RecoveryCodes)?;
            register.require_confirms_for_person(cap, "recovery-codes")?;
            let membership = register.memberships.get(&membership_id).ok_or_else(|| {
                IdentityError::UnknownMembership {
                    membership: membership_id.to_string(),
                }
            })?;
            let person = register.persons.get(&cap.subject).ok_or_else(|| {
                IdentityError::UnknownSubject {
                    subject: cap.subject.to_string(),
                }
            })?;
            if membership.state.is_terminal()
                || membership.state == MembershipState::Leaving
                || !person.control.is_current()
            {
                return Err(IdentityError::RecoveryRefused {
                    reason: "recovery codes cannot be enrolled now",
                });
            }
            let verifiers = material.verifiers(&register.handle_key);
            let taken = verifiers.keys().any(|lookup| {
                register
                    .indexes
                    .recovery_membership(lookup)
                    .is_some_and(|holder| holder != &membership_id)
            });
            if taken {
                return Err(IdentityError::RecoveryRefused {
                    reason: "a recovery-code lookup collides",
                });
            }
            let generation = register
                .recovery_codes
                .get(&membership_id)
                .map_or(Ok(1), |set| {
                    checked_advance(set.generation, "recovery-code-generation")
                })?;
            register.require_sequence_headroom(1)?;
            let (application, tenant) = (membership.application.clone(), membership.tenant.clone());
            register.install_recovery_codes(crate::recovery::RecoveryCodeSet {
                membership: membership_id.clone(),
                generation,
                issued_at: now,
                verifiers,
                added_through: cap.binding().cloned(),
            });
            register.append(
                &cap.role,
                IdentityEventKind::RecoveryCodesEnrolled { generation },
                EventRefs {
                    subject: Some(cap.subject.clone()),
                    application: Some(application),
                    tenant: Some(tenant),
                    membership: Some(membership_id),
                    ..EventRefs::default()
                },
                "recovery-codes-enrolled",
                DependencyFence::NONE,
            )?;
            Ok(generation)
        })
    }

    /// Begin recovery with a presented recovery code; no provider account is needed. The
    /// code must verify against an enrolled set of a non-terminal, non-leaving membership of a
    /// person who may begin (not already recovery-held, not uncontrolled, refused, retired or
    /// superseded), and must have been saved through a sign-in that counts for the whole person
    /// as they are now. The whole set of that membership — and every other set of the person — is
    /// consumed, control becomes recovery-held and the quarantine starts. Every refusal is the
    /// same [`IdentityError::RecoveryRefused`].
    ///
    /// Returns the recovery-code-origin rights-recovery capability for the person's session.
    pub fn begin_recovery_with_code(
        &mut self,
        presented: &str,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        self.preflighted(|register| {
            let refused = || IdentityError::RecoveryRefused {
                reason: "the recovery code is not usable",
            };
            let (lookup, secret) =
                crate::recovery::parse_presented(presented).ok_or_else(refused)?;
            let verifier = crate::recovery::keyed_verifier(&register.handle_key, &lookup, &secret);
            let membership_id = register
                .indexes
                .recovery_membership(&lookup)
                .and_then(|membership| register.recovery_codes.get(membership))
                .filter(|set| {
                    set.verifiers.get(&lookup).is_some_and(|stored| {
                        bool::from(subtle::ConstantTimeEq::ct_eq(
                            stored.as_bytes(),
                            verifier.as_bytes(),
                        ))
                    })
                })
                .map(|set| set.membership.clone())
                .ok_or_else(refused)?;
            let membership = register
                .memberships
                .get(&membership_id)
                .ok_or_else(refused)?;
            if membership.state.is_terminal() || membership.state == MembershipState::Leaving {
                return Err(refused());
            }
            let subject = membership.subject.clone();
            // Beginning recovery changes neither of these.
            let (application, membership_epoch) =
                (membership.application.clone(), membership.membership_epoch);
            let digest = Sha256::digest(format!("recovery|{lookup}").as_bytes());
            let role = RoleCapability::subject_controller(ActorRef::new(format!(
                "subject-recovery-{}",
                &hex::encode(digest)[..32]
            ))?);
            let person_epoch = register
                .apply_begin_recovery(&role, &subject, &membership_id, now)
                .map_err(|_| refused())?;
            Ok(SubjectCapability {
                role,
                subject: subject.clone(),
                person_epoch,
                relation: Some(SubjectRelation {
                    application,
                    membership: membership_id,
                    binding: None,
                    sign_in_route: None,
                    membership_epoch,
                }),
                class: SubjectSessionClass::RightsRecovery,
                authenticated_at: now,
                step_up: crate::subject::StepUpProof::None,
                origin: crate::subject::SubjectOrigin::RecoveryCode,
            })
        })
    }

    /// Contest the person's pending recovery through a still-working provider sign-in during
    /// its quarantine (plan §6). The capability must be of a provider-login origin (never the
    /// recovery code that began it) for this person at the current epoch. The attempt is
    /// marked contested — it can never complete — and control returns to what the begin
    /// replaced. A return can be contested until it is completed.
    pub fn contest_recovery(
        &mut self,
        cap: &SubjectCapability,
        now: u64,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            let refused = || IdentityError::RecoveryRefused {
                reason: "no recovery can be contested",
            };
            register.require_subject(cap, "contest-recovery", &cap.subject)?;
            if cap.origin != crate::subject::SubjectOrigin::ProviderLogin || cap.binding().is_none()
            {
                return Err(refused());
            }
            let attempt = register
                .recovery_attempts
                .get(&cap.subject)
                .cloned()
                .filter(|attempt| attempt.contested_at.is_none())
                .ok_or_else(refused)?;
            let subject = cap.subject.clone();
            let Some((membership, quarantine_until)) = attempt.code() else {
                return register.apply_stop_return(
                    &cap.role,
                    &subject,
                    ReturnStopper::SignIn,
                    "return-contested",
                    false,
                    now,
                );
            };
            if now >= quarantine_until {
                return Err(refused());
            }
            register.require_sequence_headroom(2)?;
            let person = register.person_mut(&subject)?;
            if person.control != ControlState::RecoveryHeld {
                return Err(refused());
            }
            let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
            person.control = attempt.prior_control;
            person.person_epoch = person_epoch;
            register.append(
                &cap.role,
                IdentityEventKind::RecoveryContested,
                EventRefs {
                    subject: Some(subject.clone()),
                    membership: Some(membership.clone()),
                    person_epoch: Some(person_epoch),
                    ..EventRefs::default()
                },
                "recovery-contested",
                DependencyFence::NONE,
            )?;
            register.append(
                &cap.role,
                IdentityEventKind::PersonControlChanged {
                    before: "recovery-held".to_owned(),
                    after: attempt.prior_control.as_token().to_owned(),
                },
                EventRefs {
                    subject: Some(subject.clone()),
                    person_epoch: Some(person_epoch),
                    ..EventRefs::default()
                },
                "recovery-contested",
                DependencyFence::EXHAUSTIVE,
            )?;
            if let Some(record) = register.recovery_attempts.get_mut(&subject) {
                record.contested_at = Some(now);
                record.contested_through = cap.binding().cloned();
            }
            register.settle_waiting_unlinks(&cap.role);
            Ok(())
        })
    }

    /// What the person's own session may learn about its pending recovery by code: the quarantine
    /// end and whether it was contested. A return has [`Self::return_status`]. Only for
    /// a capability of exactly this person.
    pub fn recovery_status(
        &self,
        cap: &SubjectCapability,
    ) -> Option<crate::recovery::RecoveryStatus> {
        self.require_subject(cap, "recovery-status", &cap.subject)
            .ok()?;
        let attempt = self.recovery_attempts.get(&cap.subject)?;
        Some(crate::recovery::RecoveryStatus {
            quarantine_until: attempt.code()?.1,
            contested: attempt.contested_at.is_some(),
        })
    }

    /// The membership whose enrolled set holds the presented code's lookup, without checking
    /// its secret: the owning service's attempt-rate key, never shown to anyone.
    pub fn recovery_code_membership(&self, presented: &str) -> Option<&MembershipId> {
        let (lookup, _) = crate::recovery::parse_presented(presented)?;
        self.indexes.recovery_membership(&lookup)
    }

    /// Complete recovery: bounded control is restored through new binding epochs.
    ///
    /// It creates no second person, revives no terminal membership, and reactivates nothing.
    /// A suspended membership stays suspended until a separately authorized reactivation.
    ///
    /// This is an administrative Identity-ledger adjudication, not proof that a passkey or
    /// other authenticator was verified. The adjudicator capability authorizes this ledger
    /// transition only; an owning service must independently verify and bind any required
    /// recovery ceremony before invoking it.
    ///
    /// Recovery mutates one person and every one of its live relations, all or nothing: EVERY
    /// counter it will advance — the person epoch and each relation's binding epoch — and the
    /// journal budget are validated before the first write, so one relation at its ceiling
    /// refuses the whole recovery rather than restoring control over relations it could not
    /// fence.
    ///
    /// P4: the person's recovery attempt must exist, be uncontested, and have sat out its
    /// quarantine at `now`; and the adjudicator must not be conflicted (it recorded the
    /// compromise this recovery answers). It resolves no case. The attempt record is closed.
    pub fn complete_recovery(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        now: u64,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            require_capability(
                cap,
                &[IdentityActorRole::IdentityAdjudicator],
                "complete-recovery",
            )?;
            // A contested attempt never completes, whatever control it restored.
            if register
                .recovery_attempts
                .get(subject)
                .is_some_and(|attempt| attempt.contested_at.is_some())
            {
                return Err(IdentityError::RecoveryContested);
            }
            // A person not recovery-held has nothing to complete (checked as before P4).
            if let Some(person) = register.persons.get(subject)
                && person.control != ControlState::RecoveryHeld
            {
                return Err(IdentityError::ControlNotCurrent {
                    subject: subject.to_string(),
                    control: person.control.as_token(),
                    action: "complete recovery",
                });
            }
            let attempt =
                register
                    .recovery_attempts
                    .get(subject)
                    .ok_or(IdentityError::RecoveryRefused {
                        reason: "no recovery attempt is pending",
                    })?;
            // Nobody but the returning person completes a return.
            let Some((_, quarantine_until)) = attempt.code() else {
                return Err(IdentityError::RecoveryRefused {
                    reason: "no recovery attempt is pending",
                });
            };
            if now < quarantine_until {
                return Err(IdentityError::RecoveryQuarantineActive);
            }
            if attempt
                .conflicted_adjudicators
                .iter()
                .any(|conflicted| conflicted == &cap.actor().actor_ref)
                || register.is_listed_recorder(subject, &cap.actor().actor_ref)
            {
                return Err(IdentityError::RecoveryAdjudicatorConflict);
            }
            register.apply_complete_recovery(cap, subject, now)?;
            register.recovery_attempts.remove(subject);
            register.settle_waiting_unlinks(cap);
            Ok(())
        })
    }

    fn apply_complete_recovery(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        now: u64,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::IdentityAdjudicator],
            "complete-recovery",
        )?;
        let person = self.person_mut(subject)?;
        if person.control != ControlState::RecoveryHeld {
            return Err(IdentityError::ControlNotCurrent {
                subject: subject.to_string(),
                control: person.control.as_token(),
                action: "complete recovery",
            });
        }
        checked_advance(person.person_epoch, "person-epoch")?;
        // Pre-validate every relation's binding epoch BEFORE the first mutation. One relation at
        // its ceiling refuses the whole recovery rather than fencing some relations and not
        // others.
        let live: Vec<MembershipId> = self
            .memberships_of(subject)
            .filter(|membership| membership.state.is_pair_reserving())
            .map(|membership| membership.membership_id.clone())
            .collect();
        for membership_id in &live {
            let Some(membership) = self.memberships.get(membership_id) else {
                continue;
            };
            checked_advance(membership.binding_epoch, "binding-epoch")?;
        }
        // Reserve every event before changing credentials or control.
        let end_passkeys = self.has_usable_passkeys(subject, now);
        self.require_sequence_headroom(1 + live.len() as u64 + u64::from(end_passkeys))?;
        self.clear_departure_passkeys_for_recovery(subject, now);
        if end_passkeys {
            self.end_passkeys(
                cap,
                subject,
                passkeys::PasskeyEnd::Recovery("recovery-completed", now),
            )?;
        } else {
            self.drop_expired_passkeys_for_recovery(subject, now);
        }

        let person_epoch =
            self.change_control(cap, subject, ControlState::Controlled, "recovery-completed")?;
        // New binding epochs on every live relation: old authenticator state is not current.
        // Every advance was already proved to fit above, so none of them can fail here.
        self.fence_binding_epochs(cap, subject, person_epoch, "recovery-binding-epoch-fenced")
    }

    /// The person's control becomes `after`, at a new person epoch, which it returns.
    pub(super) fn change_control(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        after: ControlState,
        reason_class: &str,
    ) -> Result<u64, IdentityError> {
        let person = self.person_mut(subject)?;
        let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
        let before = person.control;
        person.control = after;
        person.person_epoch = person_epoch;
        if after.is_current() {
            person.compromise_recorders.clear();
            person.listed_recorders.clear();
            person.compromise_held_names.clear();
        }
        self.append(
            cap,
            IdentityEventKind::PersonControlChanged {
                before: before.as_token().to_owned(),
                after: after.as_token().to_owned(),
            },
            EventRefs {
                subject: Some(subject.clone()),
                person_epoch: Some(person_epoch),
                ..EventRefs::default()
            },
            reason_class,
            DependencyFence::EXHAUSTIVE,
        )?;
        Ok(person_epoch)
    }

    /// Advance the binding epoch of every live relation of the person. Each mutation appends its
    /// own membership event so the log can reconstruct the binding epoch of every relation
    /// rather than inferring it from the person-control change.
    pub(super) fn fence_binding_epochs(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        person_epoch: u64,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        let live: Vec<MembershipId> = self
            .memberships_of(subject)
            .filter(|membership| membership.state.is_pair_reserving())
            .map(|membership| membership.membership_id.clone())
            .collect();
        for membership_id in live {
            let Some(membership) = self.memberships.get_mut(&membership_id) else {
                continue;
            };
            membership.binding_epoch = checked_advance(membership.binding_epoch, "binding-epoch")?;
            let state = membership.state;
            let binding_epoch = membership.binding_epoch;
            let membership_epoch = membership.membership_epoch;
            let application = membership.application.clone();
            let tenant = membership.tenant.clone();
            self.append(
                cap,
                IdentityEventKind::MembershipBindingEpochFenced {
                    state: state.as_token().to_owned(),
                },
                EventRefs {
                    subject: Some(subject.clone()),
                    application: Some(application),
                    tenant: Some(tenant),
                    membership: Some(membership_id.clone()),
                    membership_epoch: Some(membership_epoch),
                    binding_epoch: Some(binding_epoch),
                    person_epoch: Some(person_epoch),
                    ..EventRefs::default()
                },
                reason_class,
                DependencyFence::BINDING_ONLY,
            )?;
        }
        Ok(())
    }

    /// End the attempt of `subject` that began through `membership`, because that membership is
    /// about to change its owner. The person returns to the control held before the attempt, as
    /// after a contest: without the attempt nobody could complete or contest it, and a recovery
    /// they began for this membership must not hold their other ones.
    pub(super) fn end_recovery_through(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        membership: &MembershipId,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        let Some(attempt) = self
            .recovery_attempts
            .get(subject)
            .filter(|attempt| attempt.code().is_some_and(|(begun, _)| begun == membership))
            .cloned()
        else {
            return Ok(());
        };
        self.recovery_attempts.remove(subject);
        if attempt.contested_at.is_some() {
            return Ok(());
        }
        self.require_sequence_headroom(1)?;
        self.change_control(cap, subject, attempt.prior_control, reason_class)
            .map(|_| ())
    }

    /// Install (or replace) one membership's recovery-code set and its lookups.
    pub(super) fn install_recovery_codes(&mut self, set: crate::recovery::RecoveryCodeSet) {
        if let Some(replaced) = self.recovery_codes.remove(&set.membership) {
            self.indexes.forget_recovery_codes(&replaced);
        }
        self.indexes.record_recovery_codes(&set);
        self.recovery_codes.insert(set.membership.clone(), set);
    }

    pub(super) fn remove_recovery_codes(&mut self, membership: &MembershipId) {
        if let Some(removed) = self.recovery_codes.remove(membership) {
            self.indexes.forget_recovery_codes(&removed);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use crate::register::test_support::*;

    #[test]
    fn a_second_compromise_of_a_compromised_person_is_refused_without_effect() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        let before = (*register).clone();
        assert!(matches!(
            register
                .record_compromise(&adjudicator(), &subject("alice"), "credential-leak")
                .unwrap_err(),
            IdentityError::ControlNotCurrent {
                control: "compromised",
                ..
            }
        ));
        // Nothing changed: no event, no epoch advance.
        assert_whole_state_eq(&register, &before);
        // The refusal does not mask the role gate.
        assert!(matches!(
            register
                .record_compromise(&controller(), &subject("alice"), "credential-leak")
                .unwrap_err(),
            IdentityError::AuthorityInsufficient { .. }
        ));
    }

    #[test]
    fn compromise_suspends_every_membership_and_quarantines_every_binding() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        let oauth = oauth_login(APP_A, "provider-sub-1");
        let binding = register
            .link_as(&subject("alice"), &application(APP_A), &oauth)
            .unwrap();
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        assert_eq!(
            register.person(&subject("alice")).unwrap().control,
            ControlState::Compromised
        );
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Suspended
        );
        assert_eq!(
            register.binding(&binding).unwrap().state,
            BindingState::Quarantined
        );
        // A quarantined binding keeps its reservation and resolves no ordinary login.
        let view = register
            .membership_view(&subject("alice"), &application(APP_A))
            .unwrap();
        assert_eq!(
            register.resolve(&oauth_key(APP_A, "provider-sub-1"), &application(APP_A)),
            Ok(ResolutionOutcome::Suspended { view })
        );
        // Every compromise transition declares a dependency fence.
        assert!(
            register
                .events()
                .iter()
                .filter(|event| event.reason_class == "account-takeover")
                .all(
                    |event| event.dependency_fence == DependencyFence::EXHAUSTIVE
                        || event.dependency_fence == DependencyFence::BINDING_ONLY
                )
        );
    }

    #[test]
    fn recovery_restores_control_without_reactivating_or_creating_anything() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        register.begin_recovery_as(&subject("alice")).unwrap();
        assert_eq!(
            register.person(&subject("alice")).unwrap().control,
            ControlState::RecoveryHeld
        );
        let epoch_before = register.membership(&membership).unwrap().binding_epoch;
        register
            .complete_recovery(&other_adjudicator(), &subject("alice"), AFTER_QUARANTINE)
            .unwrap();
        assert_eq!(
            register.person(&subject("alice")).unwrap().control,
            ControlState::Controlled
        );
        assert!(register.membership(&membership).unwrap().binding_epoch > epoch_before);
        // Recovery reactivates nothing by itself: the relation stays suspended, and only the
        // person-level control fact was restored.
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Suspended
        );
        assert!(
            !register
                .membership(&membership)
                .unwrap()
                .state
                .authorizes_effects()
        );
        // Reactivation is separately authorized, and only the adjudicator holds it.
        assert!(matches!(
            register
                .transition_membership(
                    &controller(),
                    &membership,
                    MembershipTransition::Reactivate,
                    "post-recovery",
                )
                .unwrap_err(),
            IdentityError::AuthorityInsufficient { .. }
        ));
        register
            .transition_membership(
                &adjudicator(),
                &membership,
                MembershipTransition::Reactivate,
                "post-recovery",
            )
            .unwrap();
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Active
        );
        let alice = register.person(&subject("alice")).unwrap();
        assert!(alice.control.is_current());
        assert_eq!(alice.uncertainty(), None);
    }

    #[test]
    fn recovery_cannot_be_completed_without_having_been_begun() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        assert!(matches!(
            register
                .complete_recovery(&other_adjudicator(), &subject("alice"), AFTER_QUARANTINE)
                .unwrap_err(),
            IdentityError::ControlNotCurrent { .. }
        ));
    }

    // Finding 6: recovery completion must journal one membership event per relation whose
    // binding epoch it advances, so the event log can reconstruct those epochs.
    #[test]
    fn recovery_completion_journals_a_binding_epoch_fence_per_membership() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        register.begin_recovery_as(&subject("alice")).unwrap();
        register
            .complete_recovery(&other_adjudicator(), &subject("alice"), AFTER_QUARANTINE)
            .unwrap();
        let fences: Vec<_> = register
            .events()
            .iter()
            .filter(|event| {
                matches!(
                    event.kind,
                    IdentityEventKind::MembershipBindingEpochFenced { .. }
                )
            })
            .collect();
        // Exactly one relation was fenced, and its event carries the advanced binding epoch.
        assert_eq!(fences.len(), 1);
        let fence = fences[0];
        assert_eq!(fence.membership.as_ref(), Some(&membership));
        assert_eq!(
            fence.binding_epoch,
            Some(register.membership(&membership).unwrap().binding_epoch)
        );
    }

    /// MAJOR 5. `restore` admitted ceiling epochs, and `complete_recovery` then appended the
    /// person event and flipped control to `controlled` before running `binding_epoch += 1`,
    /// which panicked in debug and wrapped in release — a partial mutation reachable from bytes.
    ///
    /// Every counter is now validated at restore, and recovery pre-validates every advance it
    /// will make before the first write and commits on a working clone.
    #[test]
    fn recovery_refuses_all_or_nothing_at_a_ceiling_binding_epoch() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        register.begin_recovery_as(&subject("alice")).unwrap();

        // A ceiling binding epoch is refused at restore outright.
        let mut snapshot = serde_json::to_value(&*register).unwrap();
        snapshot["memberships"][membership.as_str()]["binding_epoch"] = serde_json::json!(u64::MAX);
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&snapshot).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        // One below the reserved ceiling is legitimate state, and recovery's FIRST completion
        // consumes it to `MAX - 1`. The second relation-fencing advance would publish
        // unrestorable `MAX`, so the whole command refuses.
        snapshot["memberships"][membership.as_str()]["binding_epoch"] =
            serde_json::json!(u64::MAX - 2);
        register.register =
            IdentityRegister::restore(&serde_json::to_vec(&snapshot).unwrap()).unwrap();
        register
            .complete_recovery(&other_adjudicator(), &subject("alice"), AFTER_QUARANTINE)
            .unwrap();
        assert_eq!(
            register.membership(&membership).unwrap().binding_epoch,
            u64::MAX - 1
        );

        let before = serde_json::to_vec(&*register).unwrap();
        register.begin_recovery_as(&subject("alice")).unwrap();
        let control_before = register.person(&subject("alice")).unwrap().control;
        let staged = serde_json::to_vec(&*register).unwrap();
        assert_ne!(staged, before);
        assert_eq!(
            register
                .complete_recovery(&other_adjudicator(), &subject("alice"), AFTER_QUARANTINE)
                .unwrap_err(),
            IdentityError::OrdinalCeilingReached {
                counter: "binding-epoch"
            }
        );
        // ALL of nothing: control was not flipped, no event was journalled, and the aggregate is
        // byte-identical to the moment before the refused command.
        assert_eq!(
            register.person(&subject("alice")).unwrap().control,
            control_before
        );
        assert_eq!(serde_json::to_vec(&*register).unwrap(), staged);
    }

    #[test]
    fn remediation_idten_01_compromise_epoch_exhaustion_is_atomic_across_memberships() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        let (second, _) = register.join_existing("alice", APP_B, "user-1b").unwrap();
        register.register = restore_patched(&register, |snapshot| {
            snapshot["memberships"][second.as_str()]["membership_epoch"] =
                serde_json::json!(u64::MAX - 1);
        });
        let before = register.register.clone();
        assert_eq!(
            register
                .record_compromise(&adjudicator(), &subject("alice"), "theft")
                .unwrap_err(),
            IdentityError::OrdinalCeilingReached {
                counter: "membership-epoch"
            }
        );
        assert_whole_state_eq(&register.register, &before);
        assert_eq!(
            register.person(&subject("alice")).unwrap().control,
            ControlState::Controlled
        );
    }

    #[test]
    fn a_compromise_quarantines_every_live_binding_even_of_an_already_suspended_membership() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        // A binding linked before the compromise, then the membership is suspended first.
        let second = alice_links_second(&mut register);
        register
            .transition_membership(
                &mint(required_membership_roles(MembershipTransition::Suspend)[0]),
                &membership,
                MembershipTransition::Suspend,
                "policy",
            )
            .unwrap();
        assert_eq!(
            register.binding(&second).unwrap().state,
            BindingState::Active
        );
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        let live: Vec<_> = register
            .bindings
            .sorted_iter()
            .map(|(_, binding)| binding)
            .filter(|binding| {
                binding.membership_id == membership && binding.state == BindingState::Active
            })
            .collect();
        assert!(live.is_empty(), "{live:?}");
        assert_eq!(
            register.binding(&second).unwrap().state,
            BindingState::Quarantined
        );
        for sub in ["sub-alice", "sub-alice-second"] {
            assert!(
                register
                    .login_session_capability(fresh_login(&register, APP_A, sub), tokens::NOW)
                    .is_err(),
                "{sub}"
            );
        }
    }

    #[test]
    fn recovery_codes_need_a_step_up_and_only_keyed_verifiers_are_kept() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let plain = alice_cap(&register);
        assert_eq!(
            register
                .enroll_recovery_codes(&plain, &codes(1), RECOVERY_BEGUN_AT)
                .unwrap_err(),
            step_up_required("recovery-codes")
        );
        let shown = alice_enrols(&mut register, 1);
        assert_eq!(shown.len(), crate::recovery::RECOVERY_CODES_PER_SET);
        // At rest: lookups and keyed verifiers, never a secret or a shown code.
        let snapshot = serde_json::to_string(&register.register).unwrap();
        for code in &shown {
            let secret = &code[27..];
            assert!(
                !snapshot.contains(code.as_str()) && !snapshot.contains(secret),
                "{code}"
            );
        }
        assert_eq!(
            register.recovery_codes.get(&membership).unwrap().generation,
            1
        );
        // Re-enrolling replaces the set: the old codes stop working.
        let replaced = alice_enrols(&mut register, 2);
        assert_eq!(
            register.recovery_codes.get(&membership).unwrap().generation,
            2
        );
        let mut probe = register.register.clone();
        assert_eq!(
            probe
                .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
                .unwrap_err(),
            recovery_refused()
        );
        probe
            .begin_recovery_with_code(&replaced[0], RECOVERY_BEGUN_AT)
            .unwrap();
        // The set survives a restore; a set for a missing membership does not.
        let restored =
            IdentityRegister::restore(&serde_json::to_vec(&register.register).unwrap()).unwrap();
        assert_eq!(restored.recovery_codes, register.recovery_codes);
        let mut forged = serde_json::to_value(&register.register).unwrap();
        let sets = forged["recovery_codes"].as_object_mut().unwrap();
        let set = sets.values().next().unwrap().clone();
        sets.insert("membership-missing".to_owned(), set);
        assert!(IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()).is_err());
    }

    #[test]
    fn a_recovery_code_begins_recovery_once_and_every_refusal_looks_the_same() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let shown = alice_enrols(&mut register, 1);
        let before = register.register.clone();
        // Malformed, unknown lookup, and right lookup with a wrong secret: one refusal.
        let lookup_part = &shown[0][4..26];
        let wrong_secret = format!("rc1_{lookup_part}_{}", "A".repeat(22));
        let unknown = format!("rc1_{}_{}", "B".repeat(22), "A".repeat(22));
        for bad in ["rc1_x", unknown.as_str(), wrong_secret.as_str()] {
            assert_eq!(
                register
                    .begin_recovery_with_code(bad, RECOVERY_BEGUN_AT)
                    .unwrap_err(),
                recovery_refused(),
                "{bad}"
            );
        }
        assert_whole_state_eq(&before, &register);
        let cap = register
            .begin_recovery_with_code(&shown[3], RECOVERY_BEGUN_AT)
            .unwrap();
        assert_eq!(cap.class(), SubjectSessionClass::RightsRecovery);
        assert_eq!(cap.membership(), Some(&membership));
        let alice = register.person(&subject("alice")).unwrap();
        assert_eq!(alice.control, ControlState::RecoveryHeld);
        assert_eq!(
            register
                .recovery_attempts
                .get(&subject("alice"))
                .unwrap()
                .code()
                .unwrap()
                .1,
            AFTER_QUARANTINE
        );
        // The whole set is consumed: no other code of it works, nor the used one.
        assert!(register.recovery_codes.is_empty());
        for code in [&shown[3], &shown[4]] {
            assert_eq!(
                register
                    .begin_recovery_with_code(code, RECOVERY_BEGUN_AT + 1)
                    .unwrap_err(),
                recovery_refused()
            );
        }
        // The session it anchors is the code-origin rights class, with no binding.
        let anchor = register.session_anchor(&cap).unwrap();
        assert!(anchor.recovery_code && anchor.binding.is_none());
        let resumed = register.capability_from_anchor(&anchor).unwrap();
        assert_eq!(resumed.class(), SubjectSessionClass::RightsRecovery);
        // It reads only: no step-up, no leave, and it cannot contest its own recovery.
        assert!(
            register
                .step_up(
                    register.capability_from_anchor(&anchor).unwrap(),
                    fresh_login(&register, APP_A, "sub-alice"),
                    StepUpAction::Leave,
                    STEP_UP_STARTED,
                    tokens::NOW,
                )
                .is_err()
        );
        assert!(matches!(
            register
                .contest_recovery(&resumed, RECOVERY_BEGUN_AT + 10)
                .unwrap_err(),
            IdentityError::RecoveryRefused { .. }
        ));
        // A forged code-origin anchor (tag) mints nothing.
        let mut forged = anchor.clone();
        forged.membership_epoch += 1;
        assert!(register.capability_from_anchor(&forged).is_err());
    }

    #[test]
    fn a_still_working_provider_sign_in_contests_a_pending_recovery_during_its_quarantine() {
        let mut register = register();
        login_settled_alice(&mut register);
        let shown = alice_enrols(&mut register, 1);
        let code_cap = register
            .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
            .unwrap();
        let code_anchor = register.session_anchor(&code_cap).unwrap();
        // The real person's provider account still works: a rights-class sign-in.
        let login = register
            .login_session_capability(fresh_login(&register, APP_A, "sub-alice"), tokens::NOW)
            .unwrap();
        assert_eq!(login.class(), SubjectSessionClass::RightsRecovery);
        assert_eq!(
            register.recovery_status(&login).unwrap().quarantine_until,
            AFTER_QUARANTINE
        );
        // Not after the quarantine ended.
        let mut late = register.register.clone();
        assert!(late.contest_recovery(&login, AFTER_QUARANTINE).is_err());
        register
            .contest_recovery(&login, RECOVERY_BEGUN_AT + 60)
            .unwrap();
        let alice = register.person(&subject("alice")).unwrap();
        assert_eq!(alice.control, ControlState::Controlled);
        assert!(
            register
                .recovery_attempts
                .get(&subject("alice"))
                .unwrap()
                .contested_at
                .is_some()
        );
        // The code session is gone, a contested recovery never completes, even later.
        assert!(register.capability_from_anchor(&code_anchor).is_err());
        let mut probe = register.register.clone();
        probe
            .transition_membership(
                &policy(),
                &register
                    .recovery_attempts
                    .get(&subject("alice"))
                    .unwrap()
                    .code()
                    .unwrap()
                    .0
                    .clone(),
                MembershipTransition::Restrict,
                "policy",
            )
            .unwrap();
        assert_eq!(
            register
                .complete_recovery(&other_adjudicator(), &subject("alice"), AFTER_QUARANTINE)
                .unwrap_err(),
            IdentityError::RecoveryContested
        );
        // A second contest finds nothing.
        let again = register
            .login_session_capability(fresh_login(&register, APP_A, "sub-alice"), tokens::NOW)
            .unwrap();
        assert!(
            register
                .contest_recovery(&again, RECOVERY_BEGUN_AT + 61)
                .is_err()
        );
    }

    #[test]
    fn completion_waits_for_the_quarantine_and_never_by_the_compromise_recorder() {
        let mut register = register();
        let membership = login_settled_alice(&mut register);
        let shown = alice_enrols(&mut register, 1);
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        // A compromised person reaches recovery through a code, with no provider account.
        assert!(
            register
                .login_session_capability(fresh_login(&register, APP_A, "sub-alice"), tokens::NOW)
                .is_err()
        );
        register
            .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
            .unwrap();
        let early = AFTER_QUARANTINE - 1;
        assert_eq!(
            register
                .complete_recovery(&other_adjudicator(), &subject("alice"), early)
                .unwrap_err(),
            IdentityError::RecoveryQuarantineActive
        );
        assert_eq!(
            register
                .complete_recovery(&adjudicator(), &subject("alice"), AFTER_QUARANTINE)
                .unwrap_err(),
            IdentityError::RecoveryAdjudicatorConflict
        );
        register
            .complete_recovery(&other_adjudicator(), &subject("alice"), AFTER_QUARANTINE)
            .unwrap();
        let alice = register.person(&subject("alice")).unwrap();
        assert_eq!(alice.control, ControlState::Controlled);
        assert!(!register.recovery_attempts.contains_key(&subject("alice")));
        // Completion revives nothing: the membership is still suspended and the old binding
        // still quarantined. An application's invitation is no way back, before or after an
        // adjudicator reactivates the membership.
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Suspended
        );
        for reactivated in [false, true] {
            if reactivated {
                register
                    .transition_membership(
                        &mint(required_membership_roles(MembershipTransition::Reactivate)[0]),
                        &membership,
                        MembershipTransition::Reactivate,
                        "post-recovery",
                    )
                    .unwrap();
            }
            assert!(matches!(
                register
                    .issue_invitation(&provisioner(), &membership, &secret(9), tokens::NOW)
                    .unwrap_err(),
                IdentityError::InvitationRefused { .. }
            ));
            assert!(
                register
                    .login_session_capability(
                        fresh_login(&register, APP_A, "sub-alice"),
                        tokens::NOW
                    )
                    .is_err()
            );
        }
    }

    #[test]
    fn recovery_never_revives_a_terminal_membership() {
        let mut register = register();
        login_settled_alice(&mut register);
        let shown = alice_enrols(&mut register, 1);
        let leave = alice_stepped_up(&register, StepUpAction::Leave);
        register
            .leave_application(&leave, &subject("alice"), &application(APP_A))
            .unwrap();
        // Leaving and terminated memberships' codes begin nothing.
        assert_eq!(
            register
                .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
                .unwrap_err(),
            recovery_refused()
        );
        let departure = step_up_departure(&register, register.departure_capability(leave).unwrap());
        let membership = departure.membership().unwrap().clone();
        register.close_departure(&departure, &membership).unwrap();
        assert_eq!(
            register
                .begin_recovery_with_code(&shown[1], RECOVERY_BEGUN_AT)
                .unwrap_err(),
            recovery_refused()
        );
        assert_eq!(
            register.membership(&membership).unwrap().state,
            MembershipState::Terminated
        );
    }

    #[test]
    fn recovery_and_compromise_round_trip_in_either_order() {
        for compromise_first in [false, true] {
            let mut register = register();
            login_settled_alice(&mut register);
            let shown = alice_enrols(&mut register, 1);
            let alice = subject("alice");
            for compromise in [compromise_first, !compromise_first] {
                if compromise {
                    register
                        .record_compromise(&adjudicator(), &alice, "account-takeover")
                        .unwrap();
                } else {
                    register
                        .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
                        .unwrap();
                }
                register.register =
                    IdentityRegister::restore(&serde_json::to_vec(&register.register).unwrap())
                        .unwrap();
                assert_eq!(register.recovery_attempts.contains_key(&alice), !compromise);
            }
        }
    }

    #[test]
    fn a_recovery_attempt_survives_restore_and_a_forged_one_is_refused() {
        let mut register = register();
        login_settled_alice(&mut register);
        let shown = alice_enrols(&mut register, 1);
        register
            .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
            .unwrap();
        let restored =
            IdentityRegister::restore(&serde_json::to_vec(&register.register).unwrap()).unwrap();
        assert_eq!(restored.recovery_attempts, register.recovery_attempts);
        // A shortened quarantine, or an attempt for a person who is not recovery-held,
        // fails revalidation.
        let mut forged = serde_json::to_value(&register.register).unwrap();
        forged["recovery_attempts"]["alice"]["basis"]["quarantine_until"] =
            serde_json::json!(RECOVERY_BEGUN_AT + 1);
        assert!(IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()).is_err());
        let mut forged = serde_json::to_value(&register.register).unwrap();
        let attempt = forged["recovery_attempts"]["alice"].clone();
        forged["recovery_attempts"]["bob"] = attempt;
        assert!(IdentityRegister::restore(&serde_json::to_vec(&forged).unwrap()).is_err());
    }

    #[test]
    fn the_compromise_recorder_stays_conflicted_after_the_journal_drops_its_event() {
        let mut register = register();
        login_settled_alice(&mut register);
        let shown = alice_enrols(&mut register, 1);
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        flood_journal(&mut register, MAX_RETAINED_IDENTITY_EVENTS + 1);
        assert!(register.events().iter().all(|event| !matches!(
            &event.kind,
            IdentityEventKind::PersonControlChanged { after, .. } if after == "compromised"
        )));
        register.register = rows_roundtrip(&register);
        register
            .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
            .unwrap();
        assert_eq!(
            register
                .complete_recovery(&adjudicator(), &subject("alice"), AFTER_QUARANTINE)
                .unwrap_err(),
            IdentityError::RecoveryAdjudicatorConflict
        );
        register
            .complete_recovery(&other_adjudicator(), &subject("alice"), AFTER_QUARANTINE)
            .unwrap();
    }
}
