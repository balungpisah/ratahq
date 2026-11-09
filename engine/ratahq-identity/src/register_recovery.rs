//! Compromise and recovery lifecycle for the identity register.
//!
//! Extracted from `register.rs` without behaviour change: inherent `impl` blocks
//! may live in any module of the same crate, and this module sees the register's
//! private items through its parent.

use sha2::{Digest, Sha256};

use super::*;
use crate::domain::ActorRef;

impl IdentityRegister {
    /// Record a compromise of person control: control moves to `compromised`, every
    /// pair-reserving membership is suspended, and every live binding is quarantined under
    /// the exhaustive dependency fence. The whole command runs on a working clone after
    /// preflighting every person/membership/binding epoch, revision, and event budget.
    pub fn record_compromise(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
            &[
                IdentityActorRole::IdentityAdjudicator,
                IdentityActorRole::ConstitutionalPolicyAuthority,
            ],
            "record-compromise",
        )?;
        // A compromise is a real narrowing: recording it again for a person whose control is
        // already compromised would only re-fence what is fenced and advance its epochs.
        if let Some(person) = self.persons.get(subject)
            && person.control == ControlState::Compromised
        {
            return Err(IdentityError::ControlNotCurrent {
                subject: subject.to_string(),
                control: person.control.as_token(),
                action: "be recorded compromised again",
            });
        }
        self.transact(|working| working.apply_record_compromise(cap, subject, reason_class))
    }

    fn apply_record_compromise(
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
        self.fence_subject(cap, subject, reason_class, true)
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
        self.require_subject(cap, "begin-recovery", subject)?;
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
            None => self
                .memberships
                .values()
                .find(|membership| {
                    &membership.subject == subject && !membership.state.is_terminal()
                })
                .map(|membership| membership.membership_id.clone())
                .ok_or(IdentityError::RecoveryRefused {
                    reason: "no membership to recover through",
                })?,
        };
        self.transact(|working| {
            working
                .apply_begin_recovery(&cap.role, subject, &membership, now)
                .map(|_| ())
        })
    }

    /// The control change, the attempt record and the revocation of every recovery-code set
    /// of the person, journaled. Runs on the caller's working clone.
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
        ) || matches!(
            person.disposition,
            PersonDisposition::Superseded { .. }
                | PersonDisposition::Refused
                | PersonDisposition::Retired
        ) {
            return Err(IdentityError::RecoveryRefused {
                reason: "the person cannot begin recovery",
            });
        }
        // Whoever recorded the compromise this recovery answers may not also complete it.
        let conflicted_adjudicators: Vec<ActorRef> = if prior_control == ControlState::Compromised {
            self.events
                .iter()
                .rev()
                .find(|event| {
                    event.subject.as_ref() == Some(subject)
                        && matches!(
                            &event.kind,
                            IdentityEventKind::PersonControlChanged { after, .. }
                                if after == "compromised"
                        )
                })
                .map(|event| vec![event.actor.actor_ref.clone()])
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        let quarantine_until = now
            .checked_add(crate::recovery::RECOVERY_QUARANTINE_SECONDS)
            .ok_or(IdentityError::RecoveryRefused {
                reason: "the quarantine end overflows",
            })?;
        let revoked: Vec<MembershipId> = self
            .recovery_codes
            .values()
            .filter(|set| {
                self.memberships
                    .get(&set.membership)
                    .is_some_and(|held| &held.subject == subject)
            })
            .map(|set| set.membership.clone())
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
            self.recovery_codes.remove(&revoked_membership);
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
                membership: membership.clone(),
                begun_at: now,
                quarantine_until,
                prior_control,
                contested_at: None,
                conflicted_adjudicators,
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
        Ok(quarantine_until)
    }

    /// Enrol (or replace) the recovery codes of the capability's own membership: an ordinary
    /// session with a fresh `recovery-codes` step-up, current person control, and a membership
    /// that is neither terminal nor leaving. Only lookups and keyed verifiers are kept.
    /// Returns the set's generation.
    pub fn enroll_recovery_codes(
        &mut self,
        cap: &SubjectCapability,
        material: &crate::recovery::RecoveryCodeMaterial,
        now: u64,
    ) -> Result<u64, IdentityError> {
        self.require_subject(cap, "enroll-recovery-codes", &cap.subject)?;
        let membership_id = cap
            .relation
            .as_ref()
            .map(|relation| relation.membership.clone())
            .ok_or(IdentityError::SubjectMismatch {
                action: "enroll-recovery-codes",
                reason: "the capability names no membership",
            })?;
        self.require_relation(
            cap,
            "enroll-recovery-codes",
            &membership_id,
            SubjectSessionClass::Ordinary,
        )?;
        self.require_step_up(cap, crate::subject::StepUpAction::RecoveryCodes)?;
        let membership = self.memberships.get(&membership_id).ok_or_else(|| {
            IdentityError::UnknownMembership {
                membership: membership_id.to_string(),
            }
        })?;
        let person =
            self.persons
                .get(&cap.subject)
                .ok_or_else(|| IdentityError::UnknownSubject {
                    subject: cap.subject.to_string(),
                })?;
        if membership.state.is_terminal()
            || membership.state == MembershipState::Leaving
            || !person.control.is_current()
        {
            return Err(IdentityError::RecoveryRefused {
                reason: "recovery codes cannot be enrolled now",
            });
        }
        let verifiers = material.verifiers(&self.handle_key);
        let taken = self.recovery_codes.values().any(|set| {
            set.membership != membership_id
                && set
                    .verifiers
                    .keys()
                    .any(|lookup| verifiers.contains_key(lookup))
        });
        if taken {
            return Err(IdentityError::RecoveryRefused {
                reason: "a recovery-code lookup collides",
            });
        }
        let generation = self
            .recovery_codes
            .get(&membership_id)
            .map_or(Ok(1), |set| {
                checked_advance(set.generation, "recovery-code-generation")
            })?;
        self.require_sequence_headroom(1)?;
        let (application, tenant) = (membership.application.clone(), membership.tenant.clone());
        self.recovery_codes.insert(
            membership_id.clone(),
            crate::recovery::RecoveryCodeSet {
                membership: membership_id.clone(),
                generation,
                issued_at: now,
                verifiers,
            },
        );
        self.append(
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
    }

    /// Begin recovery with a presented recovery code; no provider account is needed. The
    /// code must verify against an enrolled set of a non-terminal, non-leaving membership of a
    /// person who may begin (not already recovery-held, not uncontrolled, refused, retired or
    /// superseded). The whole set of that membership — and every other set of the person — is
    /// consumed, control becomes recovery-held and the quarantine starts. Every refusal is the
    /// same [`IdentityError::RecoveryRefused`].
    ///
    /// Returns the recovery-code-origin rights-recovery capability for the person's session.
    pub fn begin_recovery_with_code(
        &mut self,
        presented: &str,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        let refused = || IdentityError::RecoveryRefused {
            reason: "the recovery code is not usable",
        };
        let (lookup, secret) = crate::recovery::parse_presented(presented).ok_or_else(refused)?;
        let verifier = crate::recovery::keyed_verifier(&self.handle_key, &lookup, &secret);
        let membership_id = self
            .recovery_codes
            .values()
            .find(|set| {
                set.verifiers.get(&lookup).is_some_and(|stored| {
                    bool::from(subtle::ConstantTimeEq::ct_eq(
                        stored.as_bytes(),
                        verifier.as_bytes(),
                    ))
                })
            })
            .map(|set| set.membership.clone())
            .ok_or_else(refused)?;
        let membership = self.memberships.get(&membership_id).ok_or_else(refused)?;
        if membership.state.is_terminal() || membership.state == MembershipState::Leaving {
            return Err(refused());
        }
        let subject = membership.subject.clone();
        let digest = Sha256::digest(format!("recovery|{lookup}").as_bytes());
        let role = RoleCapability::subject_controller(ActorRef::new(format!(
            "subject-recovery-{}",
            &hex::encode(digest)[..32]
        ))?);
        self.transact(|working| {
            working
                .apply_begin_recovery(&role, &subject, &membership_id, now)
                .map_err(|_| refused())?;
            let membership = working
                .memberships
                .get(&membership_id)
                .ok_or_else(refused)?;
            let person = working.persons.get(&subject).ok_or_else(refused)?;
            Ok(SubjectCapability {
                role,
                subject: subject.clone(),
                person_epoch: person.person_epoch,
                relation: Some(SubjectRelation {
                    application: membership.application.clone(),
                    membership: membership_id,
                    binding: None,
                    membership_epoch: membership.membership_epoch,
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
    /// replaced.
    pub fn contest_recovery(
        &mut self,
        cap: &SubjectCapability,
        now: u64,
    ) -> Result<(), IdentityError> {
        let refused = || IdentityError::RecoveryRefused {
            reason: "no recovery can be contested",
        };
        self.require_subject(cap, "contest-recovery", &cap.subject)?;
        if cap.origin != crate::subject::SubjectOrigin::ProviderLogin || cap.binding().is_none() {
            return Err(refused());
        }
        let attempt = self
            .recovery_attempts
            .get(&cap.subject)
            .cloned()
            .filter(|attempt| attempt.contested_at.is_none() && now < attempt.quarantine_until)
            .ok_or_else(refused)?;
        let subject = cap.subject.clone();
        self.transact(|working| {
            working.require_sequence_headroom(2)?;
            let person = working.person_mut(&subject)?;
            if person.control != ControlState::RecoveryHeld {
                return Err(refused());
            }
            let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
            person.control = attempt.prior_control;
            person.person_epoch = person_epoch;
            working.append(
                &cap.role,
                IdentityEventKind::RecoveryContested,
                EventRefs {
                    subject: Some(subject.clone()),
                    membership: Some(attempt.membership.clone()),
                    person_epoch: Some(person_epoch),
                    ..EventRefs::default()
                },
                "recovery-contested",
                DependencyFence::NONE,
            )?;
            working.append(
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
            if let Some(record) = working.recovery_attempts.get_mut(&subject) {
                record.contested_at = Some(now);
            }
            Ok(())
        })
    }

    /// What the person's own session may learn about its pending recovery: the quarantine end
    /// and whether it was contested. Only for a capability of exactly this person.
    pub fn recovery_status(
        &self,
        cap: &SubjectCapability,
    ) -> Option<crate::recovery::RecoveryStatus> {
        self.require_subject(cap, "recovery-status", &cap.subject)
            .ok()?;
        self.recovery_attempts
            .get(&cap.subject)
            .map(|attempt| crate::recovery::RecoveryStatus {
                quarantine_until: attempt.quarantine_until,
                contested: attempt.contested_at.is_some(),
            })
    }

    /// The membership whose enrolled set holds the presented code's lookup, without checking
    /// its secret: the owning service's attempt-rate key, never shown to anyone.
    pub fn recovery_code_membership(&self, presented: &str) -> Option<&MembershipId> {
        let (lookup, _) = crate::recovery::parse_presented(presented)?;
        self.recovery_codes
            .values()
            .find(|set| set.verifiers.contains_key(&lookup))
            .map(|set| &set.membership)
    }

    /// The recovery-code set generation of the capability's own membership, if enrolled.
    pub fn recovery_codes_generation(&self, cap: &SubjectCapability) -> Option<u64> {
        let membership = cap.membership()?;
        self.require_subject(cap, "recovery-codes", &cap.subject)
            .ok()?;
        self.recovery_codes
            .get(membership)
            .map(|set| set.generation)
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
    /// Recovery mutates one person and every one of its live relations, so it holds the same
    /// all-or-nothing discipline as merge and split: EVERY counter it will advance — the person
    /// epoch and each relation's binding epoch — is validated before the first write, and the
    /// whole command runs on a working clone committed only on full success. Before this,
    /// `binding_epoch += 1` on a snapshot-installed ceiling epoch panicked in debug and wrapped
    /// in release, after person control had already been flipped to `controlled` and its event
    /// journalled — a partial mutation that left the register asserting a control state its own
    /// relations contradicted.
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
        require_capability(
            cap,
            &[IdentityActorRole::IdentityAdjudicator],
            "complete-recovery",
        )?;
        // A contested attempt never completes, whatever control it restored.
        if self
            .recovery_attempts
            .get(subject)
            .is_some_and(|attempt| attempt.contested_at.is_some())
        {
            return Err(IdentityError::RecoveryContested);
        }
        // A person not recovery-held has nothing to complete (checked as before P4).
        if let Some(person) = self.persons.get(subject)
            && person.control != ControlState::RecoveryHeld
        {
            return Err(IdentityError::ControlNotCurrent {
                subject: subject.to_string(),
                control: person.control.as_token(),
                action: "complete recovery",
            });
        }
        let attempt =
            self.recovery_attempts
                .get(subject)
                .ok_or(IdentityError::RecoveryRefused {
                    reason: "no recovery attempt is pending",
                })?;
        if attempt.contested_at.is_some() {
            return Err(IdentityError::RecoveryContested);
        }
        if now < attempt.quarantine_until {
            return Err(IdentityError::RecoveryQuarantineActive);
        }
        if attempt
            .conflicted_adjudicators
            .iter()
            .any(|conflicted| conflicted == &cap.actor().actor_ref)
        {
            return Err(IdentityError::RecoveryAdjudicatorConflict);
        }
        self.transact(|working| {
            working.apply_complete_recovery(cap, subject)?;
            working.recovery_attempts.remove(subject);
            Ok(())
        })
    }

    fn apply_complete_recovery(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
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
        let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
        // Pre-validate every relation's binding epoch BEFORE the first mutation. One relation at
        // its ceiling refuses the whole recovery rather than fencing some relations and not
        // others.
        let live: Vec<MembershipId> = self
            .memberships
            .values()
            .filter(|membership| {
                &membership.subject == subject && membership.state.is_pair_reserving()
            })
            .map(|membership| membership.membership_id.clone())
            .collect();
        for membership_id in &live {
            let Some(membership) = self.memberships.get(membership_id) else {
                continue;
            };
            checked_advance(membership.binding_epoch, "binding-epoch")?;
        }
        // One control event plus one binding-epoch fence per live relation.
        self.require_sequence_headroom(1 + live.len() as u64)?;

        let person = self.person_mut(subject)?;
        person.control = ControlState::Controlled;
        person.person_epoch = person_epoch;
        self.append(
            cap,
            IdentityEventKind::PersonControlChanged {
                before: "recovery-held".to_owned(),
                after: "controlled".to_owned(),
            },
            EventRefs {
                subject: Some(subject.clone()),
                person_epoch: Some(person_epoch),
                ..EventRefs::default()
            },
            "recovery-completed",
            DependencyFence::EXHAUSTIVE,
        )?;
        // New binding epochs on every live relation: old authenticator state is not current.
        // Each mutation appends its own membership event so the log can reconstruct the binding
        // epoch of every relation rather than inferring it from the person-control change. Every
        // advance below was already proved to fit above, so none of them can fail here.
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
                "recovery-binding-epoch-fenced",
                DependencyFence::BINDING_ONLY,
            )?;
        }
        Ok(())
    }
}
