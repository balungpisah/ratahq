//! Compromise and recovery lifecycle for the identity register.
//!
//! Extracted from `register.rs` without behaviour change: inherent `impl` blocks
//! may live in any module of the same crate, and this module sees the register's
//! private items through its parent.

use super::*;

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
        let mut working = self.clone();
        working.apply_record_compromise(cap, subject, reason_class)?;
        *self = working;
        Ok(())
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

    /// Hold control while an independently authenticated recovery is adjudicated.
    ///
    /// This is an administrative Identity-ledger transition, not passkey authentication.
    /// [`RoleCapability`] proves only authority to request this state change; this crate does
    /// not verify a credential or recovery ceremony. An owning service must perform and bind
    /// that authentication before invoking this command. Nothing is restored or reactivated
    /// here.
    ///
    /// The person and journal counters are preflighted before the control change, so a typed
    /// refusal cannot publish either half of the state-plus-event transaction.
    ///
    /// Only the subject may begin: the capability must be this subject's rights-recovery
    /// capability (recovery-code origin, plan P4) at the current person epoch.
    pub fn begin_recovery(
        &mut self,
        cap: &SubjectCapability,
        subject: &SubjectId,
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
        let cap = &cap.role;
        require_capability(
            cap,
            &[IdentityActorRole::SubjectController],
            "begin-recovery",
        )?;
        self.require_sequence_headroom(1)?;
        let person = self.person_mut(subject)?;
        let person_epoch = checked_advance(person.person_epoch, "person-epoch")?;
        let before = person.control;
        person.control = ControlState::RecoveryHeld;
        person.person_epoch = person_epoch;
        self.append(
            cap,
            IdentityEventKind::PersonControlChanged {
                before: before.as_token().to_owned(),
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
        Ok(())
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
    pub fn complete_recovery(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
    ) -> Result<(), IdentityError> {
        let mut working = self.clone();
        working.apply_complete_recovery(cap, subject)?;
        *self = working;
        Ok(())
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
