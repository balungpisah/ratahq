//! The structural checks every rehydrated register must pass before it exists, and the
//! test-only harness that rehydrates one from its serialized form.

use std::collections::BTreeMap;

use super::*;
use crate::recovery::RecoveryBasis;

/// The serialized form of an [`IdentityRegister`], decoded only by the test harness
/// [`IdentityRegister::restore`] so a test can tamper with any collection, including the
/// derived ones the loader rebuilds, and see the shared checks refuse it. Production rehydrates
/// through [`super::RegisterLoader`].
#[cfg(test)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegisterSnapshot {
    operator: OperatorPrincipal,
    #[serde(deserialize_with = "crate::domain::deserialize_handle_derivation_key")]
    handle_key: HandleDerivationKey,
    applications: BTreeMap<ApplicationId, TenantId>,
    provider_routes: BTreeMap<String, StoredProviderRoute>,
    invitations: BTreeMap<String, InvitationRecord>,
    recovery_codes: BTreeMap<MembershipId, crate::recovery::RecoveryCodeSet>,
    recovery_attempts: BTreeMap<SubjectId, crate::recovery::RecoveryAttempt>,
    passkeys: BTreeMap<SubjectId, crate::passkey::PasskeySet>,
    persons: BTreeMap<SubjectId, StoredPersonRecord>,
    memberships: BTreeMap<MembershipId, MembershipRecord>,
    pair_reservations: BTreeMap<String, MembershipId>,
    bindings: BTreeMap<BindingId, StoredBindingRecord>,
    key_reservations: BTreeMap<String, BindingId>,
    issued_handles: BTreeSet<MembershipHandle>,
    merges: BTreeMap<ResolutionCaseId, MergeRecord>,
    splits: BTreeSet<ResolutionCaseId>,
    next_membership_ordinal: u64,
    next_binding_ordinal: u64,
    next_sequence: u64,
    events: Vec<IdentityEvent>,
}

/// A borrowed view over a decoded register, carrying the structural invariant checks
/// that must pass before an `IdentityRegister` may be constructed.
struct RestoredRegisterView<'a> {
    applications: &'a BTreeMap<ApplicationId, TenantId>,
    provider_routes: &'a BTreeMap<String, ProviderRoute>,
    invitations: &'a BTreeMap<String, InvitationRecord>,
    recovery_codes: &'a BTreeMap<MembershipId, crate::recovery::RecoveryCodeSet>,
    recovery_attempts: &'a BTreeMap<SubjectId, crate::recovery::RecoveryAttempt>,
    passkeys: &'a BTreeMap<SubjectId, crate::passkey::PasskeySet>,
    persons: &'a BTreeMap<SubjectId, PersonRecord>,
    memberships: &'a BTreeMap<MembershipId, MembershipRecord>,
    pair_reservations: &'a BTreeMap<String, MembershipId>,
    bindings: &'a BTreeMap<BindingId, BindingRecord>,
    key_reservations: &'a BTreeMap<String, BindingId>,
    issued_handles: &'a BTreeSet<MembershipHandle>,
    merges: &'a BTreeMap<ResolutionCaseId, MergeRecord>,
    splits: &'a BTreeSet<ResolutionCaseId>,
    next_membership_ordinal: u64,
    next_binding_ordinal: u64,
    next_sequence: u64,
    events: &'a [IdentityEvent],
    handle_key: &'a HandleDerivationKey,
}

impl RestoredRegisterView<'_> {
    /// Recheck every structural invariant a live register maintains, so that no rehydrated
    /// register can smuggle in state the command methods would never produce.
    fn validate_invariants(&self) -> Result<(), IdentityError> {
        self.check_keyed_map_identities()?;
        self.check_ordinal_counters()?;
        self.check_retained_journal()?;
        self.check_counter_ceilings()?;
        self.check_merge_repairs()?;
        self.check_merge_ordinals()?;
        self.check_added_through()?;
        self.check_claimed_after()?;
        self.check_binding_fences()?;
        self.check_provider_routes()?;
        self.check_sign_in_routes()?;
        self.check_invitations()?;
        self.check_recovery()?;
        self.check_passkeys()?;
        self.check_pair_reservations()?;
        self.check_key_reservations()?;
        self.check_membership_handles()?;
        Ok(())
    }

    fn refuse_restore<T>(detail: String) -> Result<T, IdentityError> {
        Err(IdentityError::RestoreInvariantViolated { detail })
    }

    /// The retained journal is what `append` leaves: at most the retention bound, in strictly
    /// increasing sequence order (each sequence below `next_sequence` is checked with the
    /// counters).
    fn check_retained_journal(&self) -> Result<(), IdentityError> {
        if self.events.len() > MAX_RETAINED_IDENTITY_EVENTS {
            return Self::refuse_restore(format!(
                "the journal retains {} events, beyond the bound of {MAX_RETAINED_IDENTITY_EVENTS}",
                self.events.len()
            ));
        }
        for pair in self.events.windows(2) {
            if pair[1].sequence <= pair[0].sequence {
                return Self::refuse_restore(format!(
                    "journal sequence {} is followed by {}",
                    pair[0].sequence, pair[1].sequence
                ));
            }
        }
        Ok(())
    }

    /// `splits` is exactly the set of cases named as a merge's repair, and no two merges name
    /// the same repair: a split records both halves in one command.
    fn check_merge_repairs(&self) -> Result<(), IdentityError> {
        let mut repairs = BTreeSet::new();
        for merge in self.merges.values() {
            if let Some(repair) = &merge.split_repaired_by
                && !repairs.insert(repair)
            {
                return Self::refuse_restore(format!(
                    "split case {repair} is recorded as the repair of more than one merge"
                ));
            }
        }
        if repairs.len() != self.splits.len()
            || !repairs.iter().all(|repair| self.splits.contains(*repair))
        {
            return Self::refuse_restore(
                "the split set and the merges' recorded repairs disagree".to_owned(),
            );
        }
        for merge in self.merges.values() {
            if !merge.given_back_is_sound() {
                return Self::refuse_restore(format!(
                    "merge {} gives back an account it did not take or no split repaired",
                    merge.case
                ));
            }
        }
        Ok(())
    }

    /// A merge's recorded binding ordinal separates the sign-ins it found from those it made.
    fn check_merge_ordinals(&self) -> Result<(), IdentityError> {
        for merge in self.merges.values() {
            let Some(since) = merge.bindings_since else {
                continue;
            };
            let later = |id: &BindingId| merge::binding_ordinal(id).is_some_and(|n| n >= since);
            if since > self.next_binding_ordinal
                || merge.bindings.iter().any(|merged| {
                    later(&merged.origin_binding)
                        || matches!(&merged.outcome, MergeBindingOutcome::Rebound { new_binding }
                            if !later(new_binding))
                })
            {
                return Self::refuse_restore(format!(
                    "merge {} records a binding ordinal its own bindings disagree with",
                    merge.case
                ));
            }
        }
        Ok(())
    }

    /// The sign-in a thing was added through exists, is older, and could have added it. Its
    /// state proves nothing: it may since have been unlinked, moved or superseded.
    fn check_added_through(&self) -> Result<(), IdentityError> {
        let refuse = |what: String| {
            Self::refuse_restore(format!(
                "{what} names a sign-in it cannot have come through"
            ))
        };
        // A link is made from a session of the same membership; a merge or a split copies the
        // sign-in it moves. Nothing else records a source.
        for binding in self.bindings.values() {
            let Some(source_id) = &binding.added_through else {
                continue;
            };
            let related = self.bindings.get(source_id).is_some_and(|source| {
                merge::binding_ordinal(source_id) < merge::binding_ordinal(&binding.binding_id)
                    && match binding.cause {
                        BindingCause::Link | BindingCause::LeaveCancelled => {
                            source.membership_id == binding.membership_id
                        }
                        // The link may have ended it on the one that this one replaces.
                        BindingCause::Unlinked => {
                            source.membership_id == binding.membership_id
                                || self
                                    .memberships
                                    .get(&binding.membership_id)
                                    .is_some_and(|row| {
                                        row.predecessor.as_ref() == Some(&source.membership_id)
                                    })
                        }
                        BindingCause::MergeRebind | BindingCause::SplitMove => {
                            binding.predecessor.as_ref() == Some(source_id)
                                && source.successor.as_ref() == Some(&binding.binding_id)
                        }
                        _ => false,
                    }
            });
            if !related {
                return refuse(format!("binding {}", binding.binding_id));
            }
        }
        // A session belongs to the person of its sign-in's membership. Only a later claim of
        // that membership gives it to somebody else.
        let signs_in = |id: &BindingId, person: &SubjectId| {
            self.bindings
                .get(id)
                .and_then(|binding| self.memberships.get(&binding.membership_id))
                .is_some_and(|membership| membership.subjects().any(|subject| subject == person))
        };
        let on_membership = |id: &BindingId, membership: &MembershipId| {
            self.bindings
                .get(id)
                .is_some_and(|binding| &binding.membership_id == membership)
        };
        for membership in self.memberships.values() {
            if DepartureStage::of(membership).is_some() && membership.departure.is_none() {
                return Self::refuse_restore("missing departure record".into());
            }
            if let Some(d) = &membership.departure
                && (d.id.len() != 64
                    || !d.id.bytes().all(|b| b.is_ascii_hexdigit())
                    || next_membership_state(d.before, MembershipTransition::Leave).is_none()
                    || d.bindings.iter().any(|(id, state)| {
                        !on_membership(id, &membership.membership_id)
                            || !matches!(state, BindingState::Active | BindingState::Quarantined)
                    })
                    || d.waited
                        .iter()
                        .any(|id| d.bindings.get(id) != Some(&BindingState::Quarantined))
                    || d.starter.as_ref().is_some_and(|id| {
                        d.bindings.get(id) != Some(&BindingState::Active)
                            && !self.bindings.get(id).is_some_and(|sign_in| {
                                unlinking::leaves_another(sign_in, membership)
                            })
                    }))
            {
                return Self::refuse_restore("inconsistent departure record".into());
            }
            if membership.before_compromise.is_some_and(|before| {
                !matches!(
                    membership.state,
                    MembershipState::Suspended | MembershipState::Leaving
                ) || next_membership_state(before, MembershipTransition::Leave).is_none()
            }) {
                return Self::refuse_restore(format!(
                    "membership {} records a state from before a compromise it cannot have had",
                    membership.membership_id
                ));
            }
            if let Some(source) = &membership.claimed_through
                && (on_membership(source, &membership.membership_id)
                    || !signs_in(source, &membership.subject))
            {
                return refuse(format!("the claim of {}", membership.membership_id));
            }
        }
        for (membership, set) in self.recovery_codes {
            if let Some(source) = &set.added_through
                && !on_membership(source, membership)
            {
                return refuse(format!("the recovery codes of {membership}"));
            }
        }
        for (person, attempt) in self.recovery_attempts {
            let begun = attempt.code().map(|(membership, _)| membership);
            if attempt.added_through().is_some_and(|source| {
                !begun.is_some_and(|membership| on_membership(source, membership))
            }) || attempt
                .contested_through
                .as_ref()
                .is_some_and(|source| !signs_in(source, person))
            {
                return refuse(format!("the recovery of {person}"));
            }
        }
        Ok(())
    }

    /// Only a claimed membership had another person before, into whom each recorded merge went.
    fn check_claimed_after(&self) -> Result<(), IdentityError> {
        for membership in self.memberships.values() {
            let Some(merges) = &membership.claimed_after else {
                continue;
            };
            if !membership.claimed.as_ref().is_some_and(|claim| {
                claim.declared_subject != membership.subject
                    && merges.iter().all(|case| {
                        self.merges
                            .get(case)
                            .is_some_and(|merge| merge.continuing == claim.declared_subject)
                    })
            }) {
                return Self::refuse_restore(format!(
                    "membership {} records an earlier holder it cannot have had",
                    membership.membership_id
                ));
            }
        }
        Ok(())
    }

    /// A recorded fence cause belongs only to a binding that fence revoked (and that may since
    /// have been tombstoned, the one edge out of `revoked`).
    fn check_binding_fences(&self) -> Result<(), IdentityError> {
        for binding in self.bindings.values() {
            if binding.left_out_by_link
                && (binding.state != BindingState::Quarantined
                    || !matches!(binding.key, BindingKey::ExternalPrincipal(_)))
            {
                return Self::refuse_restore(format!(
                    "binding {} waits for a split and is no quarantined sign-in",
                    binding.binding_id
                ));
            }
            if binding.fenced_by.is_some()
                && !matches!(
                    binding.state,
                    BindingState::Revoked | BindingState::Tombstoned
                )
            {
                return Self::refuse_restore(format!(
                    "binding {} records a fence cause but is {}",
                    binding.binding_id,
                    binding.state.as_token()
                ));
            }
        }
        Ok(())
    }

    /// Every invitation names an existing membership of its own application, is filed under a
    /// verifier-shaped key, and has a bounded lifetime, and no membership holds two: issuing
    /// replaces a membership's previous invitation, which bounds invitations by population.
    fn check_invitations(&self) -> Result<(), IdentityError> {
        let mut invited = BTreeSet::new();
        for (verifier, invitation) in self.invitations {
            if !invited.insert(&invitation.membership) {
                return Self::refuse_restore(format!(
                    "membership {} holds more than one invitation",
                    invitation.membership
                ));
            }
            let shaped = verifier.len() == 64
                && verifier
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
            let membership_matches = self
                .memberships
                .get(&invitation.membership)
                .is_some_and(|membership| membership.application == invitation.application);
            if !shaped
                || !membership_matches
                || invitation.expires_at < invitation.issued_at
                || invitation.expires_at - invitation.issued_at
                    > crate::invitation::INVITATION_TTL_SECONDS
            {
                return Self::refuse_restore("an invitation fails revalidation".to_owned());
            }
        }
        Ok(())
    }

    /// Every recovery-code set is filed under its own existing membership with exactly the
    /// enrolled count of lookup- and verifier-shaped entries, and no lookup is shared between
    /// sets; every attempt names an existing person whose control is recovery-held (or, once
    /// contested, anything) and an existing membership of that person, with a quarantine no
    /// shorter than the governed one.
    fn check_recovery(&self) -> Result<(), IdentityError> {
        let refuse = || Self::refuse_restore("recovery state fails revalidation".to_owned());
        let hex64 = |value: &str| {
            value.len() == 64
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        };
        let mut lookups = BTreeSet::new();
        for (membership, set) in self.recovery_codes {
            if &set.membership != membership
                || !self.memberships.contains_key(membership)
                || set.verifiers.len() != crate::recovery::RECOVERY_CODES_PER_SET
                || set.verifiers.iter().any(|(lookup, verifier)| {
                    lookup.len() != 22 || !hex64(verifier) || !lookups.insert(lookup.clone())
                })
            {
                return refuse();
            }
        }
        self.check_returns()?;
        self.check_closures()?;
        let mut requests = BTreeSet::new();
        for person in self.persons.values() {
            // Only its pending recovery ends a hold.
            if person.control == ControlState::RecoveryHeld
                && !self
                    .recovery_attempts
                    .get(&person.subject)
                    .is_some_and(|attempt| attempt.contested_at.is_none())
            {
                return refuse();
            }
            // Recorders are kept while a compromise is, and while a recovery answers it.
            let answered = self
                .recovery_attempts
                .get(&person.subject)
                .is_some_and(|attempt| attempt.prior_control == ControlState::Compromised);
            let held = person.control == ControlState::Compromised
                || (person.control == ControlState::RecoveryHeld && answered);
            if (!held && !person.compromise_held_names.is_empty())
                || !person.compromise_held_names.iter().all(|id| {
                    self.bindings.get(id).is_some_and(|name| {
                        crate::account_return::is_account_name(name)
                            && name.state == BindingState::Quarantined
                            && self
                                .memberships
                                .get(&name.membership_id)
                                .is_some_and(|held| held.subject == person.subject)
                    })
                })
            {
                return Self::refuse_restore(format!(
                    "person {} records account names no compromise quarantined",
                    person.subject
                ));
            }
            if (!person.compromise_recorders.is_empty() || !person.listed_recorders.is_empty())
                && !held
            {
                return refuse();
            }
        }
        for (subject, attempt) in self.recovery_attempts {
            let Some(person) = self.persons.get(subject) else {
                return refuse();
            };
            let ok = match &attempt.basis {
                RecoveryBasis::Code {
                    membership,
                    quarantine_until,
                    ..
                } => {
                    (attempt.contested_at.is_some() || person.control == ControlState::RecoveryHeld)
                        && self
                            .memberships
                            .get(membership)
                            .is_some_and(|membership| &membership.subject == subject)
                        && *quarantine_until
                            >= attempt
                                .begun_at
                                .saturating_add(crate::recovery::RECOVERY_QUARANTINE_SECONDS)
                }
                RecoveryBasis::Return(open) => {
                    requests.insert(&open.request) && self.return_holds(person, attempt, open)
                }
            };
            if !ok {
                return refuse();
            }
        }
        Ok(())
    }

    /// A closure's id names one closing, for everybody whose access it was. Whoever is
    /// compromised has one, and so has whoever completed a return, or a restored backup would
    /// not learn of it.
    fn check_closures(&self) -> Result<(), IdentityError> {
        use crate::account_return::{AccessClosure, RecorderCheck, is_hex_id};
        let mut known = BTreeMap::<&String, &AccessClosure>::new();
        for person in self.persons.values() {
            if !person.listed_recorders.iter().all(RecorderCheck::is_sound)
                || !person.closures.iter().all(|(id, closure)| {
                    is_hex_id(id)
                        && closure.recorders.iter().all(RecorderCheck::is_sound)
                        && *known.entry(id).or_insert(closure) == closure
                })
                || (person.control == ControlState::Compromised && person.closures.is_empty())
                || (person.closed_access.is_some()
                    && !person.closures.values().any(|closure| closure.for_good))
            {
                return Self::refuse_restore(format!(
                    "person {} records closed access no command closed",
                    person.subject
                ));
            }
        }
        Ok(())
    }

    /// An id names one return of one person, for good. The sign-ins that returns gave are
    /// exactly those their people's closed access names, each once.
    fn check_returns(&self) -> Result<(), IdentityError> {
        let refuse = || Self::refuse_restore("return state fails revalidation".to_owned());
        let mut returns = BTreeSet::new();
        let mut through = BTreeSet::new();
        for (subject, person) in self.persons {
            let open =
                self.recovery_attempts
                    .get(subject)
                    .and_then(|attempt| match &attempt.basis {
                        RecoveryBasis::Return(open) => Some(open),
                        RecoveryBasis::Code { .. } => None,
                    });
            let stopped = person.stopped_return.as_ref();
            if !person.returns.iter().all(|id| returns.insert(id))
                || open.is_some_and(|open| !person.returns.contains(&open.return_id))
                || stopped.is_some_and(|stopped| {
                    !person.returns.contains(&stopped.return_id)
                        || open.is_some_and(|open| open.return_id == stopped.return_id)
                })
            {
                return refuse();
            }
            if let Some(closed) = &person.closed_access
                && (closed.at_epoch == 0
                    || closed.at_epoch > person.person_epoch
                    || closed.through.is_empty()
                    || closed.through.len() > person.returns.len()
                    || !closed.through.iter().all(|id| through.insert(id)))
            {
                return refuse();
            }
        }
        let given: BTreeSet<&BindingId> = self
            .bindings
            .values()
            .filter(|binding| binding.cause == BindingCause::Recovery)
            .map(|binding| &binding.binding_id)
            .collect();
        if given != through {
            return refuse();
        }
        Ok(())
    }

    /// Whether `open` is a return the register would have stored for `person`: approved by
    /// somebody who may, never contested (a stopped one leaves no attempt), of memberships the
    /// person holds at epochs they had, with a wait and a time to complete it that are exactly
    /// the governed ones after an equally recorded start.
    fn return_holds(
        &self,
        person: &PersonRecord,
        attempt: &crate::recovery::RecoveryAttempt,
        open: &crate::account_return::OpenReturn,
    ) -> bool {
        use crate::account_return::{RETURN_USE_SECONDS, RETURN_WAIT_SECONDS, WaitBegan};
        let deadlines_ok = match (&open.wait_began, open.wait_until, open.use_until) {
            (None, None, None) => true,
            (Some(began), Some(wait_until), Some(use_until)) => {
                let earliest = attempt.begun_at.saturating_add(RETURN_WAIT_SECONDS);
                let began_ok = match began {
                    WaitBegan::ApprovedWithoutContact => wait_until == earliest,
                    WaitBegan::NoticeRecorded { at, .. } => {
                        !open.code_shown_to.is_empty()
                            && *at >= attempt.begun_at
                            && at.checked_add(RETURN_WAIT_SECONDS) == Some(wait_until)
                    }
                };
                began_ok && wait_until.checked_add(RETURN_USE_SECONDS) == Some(use_until)
            }
            _ => false,
        };
        use crate::account_return::ReturnGround;
        // Every recorder of the compromise it answers is known, and did not approve it.
        let conflict_ok = match attempt.prior_control {
            ControlState::Compromised => person
                .compromise_recorders
                .iter()
                .eq(&attempt.conflicted_adjudicators),
            ControlState::Uncontrolled => {
                person.separated_by_split.is_some() && attempt.conflicted_adjudicators.is_empty()
            }
            ControlState::Controlled => attempt.conflicted_adjudicators.is_empty(),
            ControlState::RecoveryHeld => false,
        } && !attempt.conflicted_adjudicators.contains(&open.approved_by)
            && !person
                .listed_recorders
                .iter()
                .any(|listed| listed.is_of(self.handle_key, &open.approved_by))
            && (attempt.prior_control != ControlState::Compromised
                || !attempt.conflicted_adjudicators.is_empty())
            && matches!(
                (attempt.prior_control, open.ground),
                (ControlState::Compromised, ReturnGround::Compromised)
                    | (ControlState::Uncontrolled, ReturnGround::Split)
                    | (
                        ControlState::Controlled,
                        ReturnGround::NoCoreSignIn | ReturnGround::NoSignIn
                    )
            );
        person.control == ControlState::RecoveryHeld
            && person.disposition == PersonDisposition::Canonical
            && attempt.contested_at.is_none()
            && attempt.contested_through.is_none()
            && deadlines_ok
            && conflict_ok
            && (!open.sign_in_taken
                || self.bindings.values().any(|binding| {
                    !binding.taken_by.is_empty()
                        && self
                            .memberships
                            .get(&binding.membership_id)
                            .is_some_and(|membership| membership.subject == person.subject)
                }))
            && open.overrules.as_ref()
                == open
                    .overrules
                    .as_ref()
                    .and(person.stopped_return.as_ref())
                    .filter(|stopped| !stopped.expired)
                    .map(|stopped| &stopped.return_id)
            && open.memberships.iter().all(|(id, approved)| {
                self.memberships.get(id).is_some_and(|membership| {
                    membership.subject == person.subject
                        && approved.membership_epoch <= membership.membership_epoch
                        && (!crate::account_return::unchanged(approved, membership)
                            || approved.lifted.is_subset(&membership.holds()))
                })
            })
    }

    /// Every passkey set belongs to a known person, every passkey is one this service would have
    /// stored under its own credential id, and no two passkeys share one.
    fn check_passkeys(&self) -> Result<(), IdentityError> {
        use crate::passkey::{PASSKEY_REMOVAL_WAIT_SECONDS, PasskeyRemovalActKind};
        let repaired: BTreeSet<_> = self
            .merges
            .values()
            .filter(|merge| merge.split_repaired_by.is_some() || merge.rebound_access_ended)
            .flat_map(MergeRecord::rebound_bindings)
            .collect();
        let any_repaired_merge = self
            .merges
            .values()
            .any(|merge| merge.split_repaired_by.is_some() || merge.rebound_access_ended);
        let merged_into_subject = |candidate: &SubjectId, target: &SubjectId| -> bool {
            let mut pending = vec![target];
            let mut seen = BTreeSet::from([target]);
            while let Some(owner) = pending.pop() {
                for merge in self.merges.values() {
                    if &merge.continuing == owner && seen.insert(&merge.duplicate) {
                        if &merge.duplicate == candidate {
                            return true;
                        }
                        pending.push(&merge.duplicate);
                    }
                }
            }
            false
        };
        let standing_merge_count = |subject: &SubjectId| -> usize {
            let mut people = BTreeSet::from([subject]);
            let mut queue = vec![subject];
            let mut seen_cases = BTreeSet::new();
            let mut count = 0usize;
            while let Some(person) = queue.pop() {
                for merge in self.merges.values() {
                    if &merge.continuing == person && seen_cases.insert(&merge.case) {
                        if merge.split_repaired_by.is_none() {
                            count += 1;
                        }
                        if people.insert(&merge.duplicate) {
                            queue.push(&merge.duplicate);
                        }
                    }
                }
                for membership in self.memberships.values() {
                    if &membership.subject == person
                        && let Some(claim) = &membership.claimed
                        && people.insert(&claim.declared_subject)
                    {
                        queue.push(&claim.declared_subject);
                    }
                }
            }
            count
        };
        let has_standing_merge_for =
            |subject: &SubjectId| -> bool { standing_merge_count(subject) > 0 };
        let binding_ok = |subject: &SubjectId, id: &BindingId| {
            !repaired.contains(id)
                && self
                    .bindings
                    .get(id)
                    .filter(|binding| matches!(binding.key, BindingKey::ExternalPrincipal(_)))
                    .and_then(|binding| self.memberships.get(&binding.membership_id))
                    .is_some_and(|membership| &membership.subject == subject)
        };
        let check_set = |subject: &SubjectId,
                         set: &crate::passkey::PasskeySet,
                         credential_ids: &mut BTreeSet<String>|
         -> Result<(), IdentityError> {
            let handle_ok = hex::decode(&set.user_handle).is_ok_and(|handle| handle.len() == 16);
            if !self.persons.contains_key(subject)
                || !handle_ok
                || set.next_ordinal < 2
                || set.next_ordinal == u64::MAX
            {
                return Self::refuse_restore("passkey state fails revalidation".to_owned());
            }
            if set.passkeys.len()
                > crate::passkey::max_stored_passkeys(standing_merge_count(subject))
            {
                return Self::refuse_restore("passkey set exceeds stored limit".to_owned());
            }
            for (ordinal, passkey) in &set.passkeys {
                let mut orders = BTreeSet::new();
                let acts_ok = passkey.removal_acts.iter().all(|(binding, act)| {
                    binding_ok(subject, binding)
                        && act.order > 0
                        && act.order < u64::MAX
                        && orders.insert(act.order)
                });
                let latest_act = passkey.latest_removal_act().map(|(_, act)| act);
                let removal_ok = match (passkey.removal, passkey.removal_held_back, latest_act) {
                    (None, false, None) => true,
                    (
                        None,
                        false,
                        Some(crate::passkey::PasskeyRemovalAct {
                            kind: PasskeyRemovalActKind::Cancel,
                            ..
                        }),
                    ) => true,
                    (
                        None,
                        true,
                        Some(crate::passkey::PasskeyRemovalAct {
                            kind: PasskeyRemovalActKind::Request,
                            ..
                        }),
                    ) => true,
                    (
                        Some(removal),
                        false,
                        Some(crate::passkey::PasskeyRemovalAct {
                            kind: PasskeyRemovalActKind::Request,
                            order,
                            ..
                        }),
                    ) => {
                        removal.requested_at <= removal.effective_at
                            && removal.started_order > 0
                            && order >= removal.started_order
                    }
                    _ => false,
                };
                if !binding_ok(subject, &passkey.added_through)
                    || !acts_ok
                    || !removal_ok
                    || *ordinal == 0
                    || *ordinal >= set.next_ordinal
                    || passkey.key.credential_id().as_deref() != Ok(&passkey.credential_id)
                    || !credential_ids.insert(passkey.credential_id.clone())
                    || !crate::passkey::valid_name(&passkey.name)
                {
                    return Self::refuse_restore("passkey state fails revalidation".to_owned());
                }
            }
            let held_back_count = set
                .passkeys
                .values()
                .filter(|key| key.removal_held_back)
                .count();
            if held_back_count > 1 {
                return Self::refuse_restore(
                    "passkey set has more than one held-back removal".to_owned(),
                );
            }
            if held_back_count == 1
                && (set.replacement_due
                    || set
                        .passkeys
                        .values()
                        .any(|key| !key.removal_held_back && key.removal.is_none()))
            {
                return Self::refuse_restore(
                    "held-back removal cannot coexist with another unscheduled passkey".to_owned(),
                );
            }
            if set.replacement_due {
                if !set.passkeys.is_empty()
                    && (!set.passkeys.values().all(|key| key.removal.is_some())
                        || !has_standing_merge_for(subject))
                {
                    return Self::refuse_restore(
                        "passkey replacement_due set cannot hold live keys".to_owned(),
                    );
                }
            } else {
                if set.passkeys.is_empty() {
                    return Self::refuse_restore(
                        "empty passkey set without replacement_due".to_owned(),
                    );
                }
                let all_removing = set.passkeys.values().all(|key| key.removal.is_some());
                if all_removing && !(any_repaired_merge && has_standing_merge_for(subject)) {
                    return Self::refuse_restore(
                        "passkey set has no usable key without a removal".to_owned(),
                    );
                }
            }
            Ok(())
        };
        let mut credential_ids = BTreeSet::new();
        for (subject, set) in self.passkeys {
            check_set(subject, set, &mut credential_ids)?;
        }
        for membership in self.memberships.values() {
            let Some(departure) = &membership.departure else {
                continue;
            };
            if let Some(started_at) = departure.started_at
                && started_at
                    .checked_add(PASSKEY_REMOVAL_WAIT_SECONDS)
                    .is_none()
            {
                return Self::refuse_restore("departure started_at is out of bounds".to_owned());
            }
            if departure.ended_passkeys.is_empty() {
                continue;
            }
            let is_ratahq = self.provider_routes.values().any(|route| {
                route.is_ratahq_core() && route.application() == &membership.application
            });
            if membership.state != MembershipState::Leaving {
                return Self::refuse_restore(
                    "departure ended_passkeys are only valid on an open leave".to_owned(),
                );
            }
            if !is_ratahq {
                return Self::refuse_restore(
                    "departure ended_passkeys are only valid on the RataHQ application".to_owned(),
                );
            }
            let mut departure_credentials = BTreeSet::new();
            for (owner, set) in &departure.ended_passkeys {
                if owner == &membership.subject {
                    if self.passkeys.contains_key(owner) {
                        return Self::refuse_restore(
                            "departure ended_passkeys overlap live passkeys".to_owned(),
                        );
                    }
                } else if !set.passkeys.is_empty()
                    || !set.replacement_due
                    || !merged_into_subject(owner, &membership.subject)
                {
                    return Self::refuse_restore(
                        "departure ended_passkeys name an unrelated person".to_owned(),
                    );
                }
                check_set(owner, set, &mut departure_credentials)?;
                if let Some(started_at) = departure.started_at {
                    for passkey in set.passkeys.values() {
                        let timestamps_ok = passkey.added_at <= started_at
                            && passkey.last_used_at.is_none_or(|used| used <= started_at)
                            && passkey
                                .removal_acts
                                .values()
                                .all(|act| act.at <= started_at)
                            && passkey.removal.is_none_or(|r| r.requested_at <= started_at);
                        let expired_before_leave_ok = passkey.removal.is_none_or(|r| {
                            started_at < r.effective_at || has_standing_merge_for(owner)
                        });
                        if !timestamps_ok || !expired_before_leave_ok {
                            return Self::refuse_restore(
                                "departure started_at disagrees with ended passkeys".to_owned(),
                            );
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Every route is filed under its own `application|route` key and belongs to a
    /// registered application whose owning tenant is the route's tenant. At most one application
    /// may carry RataHQ-core routes.
    fn check_provider_routes(&self) -> Result<(), IdentityError> {
        let mut ratahq_app: Option<&ApplicationId> = None;
        for (key, route) in self.provider_routes {
            if key != &ProviderRoute::registry_key(route.application(), route.route()) {
                return Self::refuse_restore(format!(
                    "provider route {key} is filed under a key it does not carry"
                ));
            }
            if self.applications.get(route.application()) != Some(route.tenant()) {
                return Self::refuse_restore(format!(
                    "provider route {key} names an application not owned by its tenant"
                ));
            }
            if route.is_ratahq_core() {
                if let Some(existing) = ratahq_app
                    && existing != route.application()
                {
                    return Self::refuse_restore(format!(
                        "multiple applications carry RataHQ-core routes ({existing} and {})",
                        route.application()
                    ));
                }
                ratahq_app = Some(route.application());
            }
        }
        Ok(())
    }

    /// A recorded sign-in route is on a provider-login binding only, and names a route of the
    /// binding's own application with that scope and the binding's own issuer.
    fn check_sign_in_routes(&self) -> Result<(), IdentityError> {
        for binding in self.bindings.values() {
            let Some(recorded) = &binding.sign_in_route else {
                continue;
            };
            let matches = match &binding.key {
                BindingKey::ExternalPrincipal(principal) => self
                    .memberships
                    .get(&binding.membership_id)
                    .and_then(|membership| {
                        self.provider_routes.get(&ProviderRoute::registry_key(
                            &membership.application,
                            &recorded.route,
                        ))
                    })
                    .is_some_and(|route| {
                        route.sign_in_route() == *recorded
                            && route.canonical_issuer() == principal.canonical_issuer()
                    }),
                BindingKey::ApplicationAccount(_) => false,
            };
            if !matches {
                return Self::refuse_restore(format!(
                    "binding {} records a sign-in route it cannot have used",
                    binding.binding_id
                ));
            }
        }
        Ok(())
    }

    // EVERY keyed map must be filed under the identity the record carries.
    //
    // The command methods only ever insert `map[record.id] = record`. A snapshot filing
    // `alice`'s person record under the key `mallory` would make every later lookup answer
    // with a record naming a different subject, membership, binding, or case than the one
    // asked for, so every keyed map is checked here, not only the ones whose keys are derived
    // strings (`pair_reservations`, `key_reservations`, checked below).
    fn check_keyed_map_identities(&self) -> Result<(), IdentityError> {
        for (subject, person) in self.persons {
            if &person.subject != subject {
                return Self::refuse_restore(format!(
                    "person filed under {subject} carries subject {}",
                    person.subject
                ));
            }
        }
        for (membership_id, membership) in self.memberships {
            if membership.departure_replayed && DepartureStage::of(membership).is_none() {
                return Self::refuse_restore(format!(
                    "membership {membership_id} records a replay without a departure"
                ));
            }
            if membership.superseded_alone_by.is_some()
                && !matches!(
                    membership.tombstoned_from.unwrap_or(membership.state),
                    MembershipState::Superseded
                )
            {
                return Self::refuse_restore(format!(
                    "membership {membership_id} names who superseded it, and nobody did"
                ));
            }
            let valid_origin = match membership.tombstoned_from {
                Some(before) => {
                    membership.state == MembershipState::Tombstoned
                        && next_membership_state(before, MembershipTransition::Tombstone)
                            == Some(membership.state)
                }
                None => membership.state != MembershipState::Tombstoned,
            };
            if !valid_origin {
                return Self::refuse_restore(format!(
                    "membership {membership_id} has an invalid tombstone origin"
                ));
            }
            if &membership.membership_id != membership_id {
                return Self::refuse_restore(format!(
                    "membership filed under {membership_id} carries membership {}",
                    membership.membership_id
                ));
            }
        }
        for (binding_id, binding) in self.bindings {
            if &binding.binding_id != binding_id {
                return Self::refuse_restore(format!(
                    "binding filed under {binding_id} carries binding {}",
                    binding.binding_id
                ));
            }
        }
        let mut ids = BTreeSet::new();
        for (case, merge) in self.merges {
            if merge.merge_id.len() != 64
                || !merge
                    .merge_id
                    .bytes()
                    .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
                || merge.merge_id.bytes().all(|b| b == b'0')
                || !ids.insert(&merge.merge_id)
            {
                return Self::refuse_restore(format!(
                    "invalid or repeated merge identifier for {case}"
                ));
            }
            if merge.added_access_ended && !merge.rebound_access_ended {
                return Self::refuse_restore(format!(
                    "merge {case} ended what was added through access it did not end"
                ));
            }
            if merge.rebound_access_ended
                && merge.rebound_bindings().any(|id| {
                    self.bindings
                        .get(id)
                        .is_none_or(|record| !record.state.is_terminal())
                })
            {
                return Self::refuse_restore(format!(
                    "merge {case} retains rebound access after a listed split"
                ));
            }
            if &merge.case != case {
                return Self::refuse_restore(format!(
                    "merge record filed under {case} carries case {}",
                    merge.case
                ));
            }
        }
        Ok(())
    }

    // Ordinal counters must sit strictly ahead of every value they have handed out, and
    // below their ceiling, so the next allocation can neither reuse an identifier nor
    // overflow. `u64::MAX` is refused outright: a counter parked there would panic or wrap
    // on the next `checked_add`-guarded allocation's predecessor state.
    fn check_ordinal_counters(&self) -> Result<(), IdentityError> {
        for (name, counter) in [
            ("membership", self.next_membership_ordinal),
            ("binding", self.next_binding_ordinal),
            ("sequence", self.next_sequence),
        ] {
            if counter == u64::MAX {
                return Self::refuse_restore(format!(
                    "the {name} ordinal counter is parked at its ceiling"
                ));
            }
        }
        for membership in self.memberships.values() {
            if let Some(ordinal) = super::membership_ordinal(&membership.membership_id)
                && ordinal >= self.next_membership_ordinal
            {
                return Self::refuse_restore(format!(
                    "membership {} has ordinal {ordinal} at or beyond next_membership_ordinal {}",
                    membership.membership_id, self.next_membership_ordinal
                ));
            }
        }
        for binding in self.bindings.values() {
            let ordinal = binding
                .binding_id
                .as_str()
                .strip_prefix("bnd-")
                .and_then(|digits| digits.parse::<u64>().ok());
            if let Some(ordinal) = ordinal
                && ordinal >= self.next_binding_ordinal
            {
                return Self::refuse_restore(format!(
                    "binding {} has ordinal {ordinal} at or beyond next_binding_ordinal {}",
                    binding.binding_id, self.next_binding_ordinal
                ));
            }
        }
        for event in self.events {
            if event.sequence >= self.next_sequence {
                return Self::refuse_restore(format!(
                    "event sequence {} is at or beyond next_sequence {}",
                    event.sequence, self.next_sequence
                ));
            }
        }
        Ok(())
    }

    // EVERY monotonic counter, not only the three allocators. A person epoch, participation
    // ordinal, membership epoch, binding epoch, binding revision, or rejoin ordinal parked at
    // `u64::MAX` would make the next advance of that counter overflow.
    fn check_counter_ceilings(&self) -> Result<(), IdentityError> {
        for person in self.persons.values() {
            for (name, counter) in [
                ("person_epoch", person.person_epoch),
                ("participation ordinal", person.participation.ordinal),
            ] {
                if counter == u64::MAX {
                    return Self::refuse_restore(format!(
                        "person {}'s {name} is parked at its ceiling",
                        person.subject
                    ));
                }
            }
        }
        for membership in self.memberships.values() {
            for (name, counter) in [
                ("membership_epoch", membership.membership_epoch),
                ("binding_epoch", membership.binding_epoch),
                ("rejoin_ordinal", membership.rejoin_ordinal),
            ] {
                if counter == u64::MAX {
                    return Self::refuse_restore(format!(
                        "membership {}'s {name} is parked at its ceiling",
                        membership.membership_id
                    ));
                }
            }
        }
        for binding in self.bindings.values() {
            for (name, counter) in [
                ("binding_revision", binding.binding_revision),
                ("binding_epoch", binding.binding_epoch),
            ] {
                if counter == u64::MAX {
                    return Self::refuse_restore(format!(
                        "binding {}'s {name} is parked at its ceiling",
                        binding.binding_id
                    ));
                }
            }
        }
        Ok(())
    }

    // Every pair reservation must point at an existing, pair-reserving membership whose own
    // (subject, application) hashes back to the reservation key, and no two reservations may
    // name the same membership. This rejects a snapshot that installs a duplicate or
    // mislabelled reservation the command methods could never create.
    fn check_pair_reservations(&self) -> Result<(), IdentityError> {
        let mut reserved_memberships: BTreeSet<&MembershipId> = BTreeSet::new();
        for (key, membership_id) in self.pair_reservations {
            let membership = self.memberships.get(membership_id).ok_or_else(|| {
                IdentityError::RestoreInvariantViolated {
                    detail: format!(
                        "pair reservation {key} names unknown membership {membership_id}"
                    ),
                }
            })?;
            if !membership.state.is_pair_reserving() {
                return Self::refuse_restore(format!(
                    "pair reservation {key} names {membership_id}, which is {} and holds no reservation",
                    membership.state.as_token()
                ));
            }
            if &pair_key(&membership.subject, &membership.application) != key {
                return Self::refuse_restore(format!(
                    "pair reservation {key} does not match membership {membership_id}'s own pair"
                ));
            }
            if !reserved_memberships.insert(membership_id) {
                return Self::refuse_restore(format!(
                    "membership {membership_id} holds more than one pair reservation"
                ));
            }
        }
        // Conversely, every pair-reserving membership must actually hold its reservation.
        for membership in self.memberships.values() {
            if membership.state.is_pair_reserving()
                && self
                    .pair_reservations
                    .get(&pair_key(&membership.subject, &membership.application))
                    != Some(&membership.membership_id)
            {
                return Self::refuse_restore(format!(
                    "pair-reserving membership {} holds no matching pair reservation",
                    membership.membership_id
                ));
            }
        }
        Ok(())
    }

    // Every key reservation must point at an existing binding that still holds a reservation
    // and whose canonical key hashes back to the reservation key; and every reservation-
    // holding binding must be the one recorded for its key.
    fn check_key_reservations(&self) -> Result<(), IdentityError> {
        let mut reserved_bindings: BTreeSet<&BindingId> = BTreeSet::new();
        for (key, binding_id) in self.key_reservations {
            let binding = self.bindings.get(binding_id).ok_or_else(|| {
                IdentityError::RestoreInvariantViolated {
                    detail: format!("key reservation {key} names unknown binding {binding_id}"),
                }
            })?;
            if !binding.state.holds_reservation() {
                return Self::refuse_restore(format!(
                    "key reservation {key} names {binding_id}, which is {} and holds no reservation",
                    binding.state.as_token()
                ));
            }
            if &binding.key.canonical() != key {
                return Self::refuse_restore(format!(
                    "key reservation {key} does not match binding {binding_id}'s canonical key"
                ));
            }
            if !reserved_bindings.insert(binding_id) {
                return Self::refuse_restore(format!(
                    "binding {binding_id} holds more than one key reservation"
                ));
            }
        }
        for binding in self.bindings.values() {
            if binding.state.holds_reservation() {
                if !self.memberships.contains_key(&binding.membership_id) {
                    return Self::refuse_restore(format!(
                        "binding {} names unknown membership {}",
                        binding.binding_id, binding.membership_id
                    ));
                }
                if self.key_reservations.get(&binding.key.canonical()) != Some(&binding.binding_id)
                {
                    return Self::refuse_restore(format!(
                        "reservation-holding binding {} is not the recorded holder of its key",
                        binding.binding_id
                    ));
                }
            }
        }
        Ok(())
    }

    // Every membership names a known person, its handle is exactly the one the register's
    // own deriver would produce from its key, that handle is globally unique, and the
    // issued-handle set is exactly the set of membership handles.
    //
    // Re-DERIVING is the load-bearing part: membership presence in `issued_handles` alone
    // would accept any hand-crafted 32-hex string the snapshot also listed, and a handle is a
    // never-reassigned per-application address.
    fn check_membership_handles(&self) -> Result<(), IdentityError> {
        let mut seen_handles: BTreeSet<&MembershipHandle> = BTreeSet::new();
        for membership in self.memberships.values() {
            if !self.persons.contains_key(&membership.subject) {
                return Self::refuse_restore(format!(
                    "membership {} names unknown subject {}",
                    membership.membership_id, membership.subject
                ));
            }
            if let Err(error) = revalidate_membership_tenant(
                self.applications.get(&membership.application),
                membership,
            ) {
                return Self::refuse_restore(format!(
                    "membership {} tenant does not match the registered application: {error}",
                    membership.membership_id
                ));
            }
            let expected = MembershipHandle::derive(
                self.handle_key,
                &membership.application,
                &membership.membership_id,
                membership.rejoin_ordinal,
            );
            if membership.handle != expected {
                return Self::refuse_restore(format!(
                    "membership {}'s handle is not the one derived from its own key",
                    membership.membership_id
                ));
            }
            if !seen_handles.insert(&membership.handle) {
                return Self::refuse_restore(format!(
                    "membership {} shares its handle with another membership",
                    membership.membership_id
                ));
            }
            if !self.issued_handles.contains(&membership.handle) {
                return Self::refuse_restore(format!(
                    "membership {}'s handle is not in the issued-handle set",
                    membership.membership_id
                ));
            }
        }
        if self.issued_handles.len() != seen_handles.len() {
            return Self::refuse_restore(format!(
                "the issued-handle set holds {} handles but {} memberships exist; a handle was \
                 issued to no membership or withdrawn from one",
                self.issued_handles.len(),
                seen_handles.len()
            ));
        }
        Ok(())
    }
}

/// Every collection a register is built from, decoded but not yet checked. The row set
/// through [`super::RegisterLoader`] produces it, as does the test harness
/// [`IdentityRegister::restore`], so both run exactly the same checks and index rebuild in
/// [`Self::into_register`].
pub(super) struct RegisterParts {
    pub(super) operator: OperatorPrincipal,
    pub(super) handle_key: HandleDerivationKey,
    pub(super) applications: BTreeMap<ApplicationId, TenantId>,
    pub(super) provider_routes: BTreeMap<String, ProviderRoute>,
    pub(super) invitations: BTreeMap<String, InvitationRecord>,
    pub(super) recovery_codes: BTreeMap<MembershipId, crate::recovery::RecoveryCodeSet>,
    pub(super) recovery_attempts: BTreeMap<SubjectId, crate::recovery::RecoveryAttempt>,
    pub(super) passkeys: BTreeMap<SubjectId, crate::passkey::PasskeySet>,
    pub(super) persons: BTreeMap<SubjectId, PersonRecord>,
    pub(super) memberships: BTreeMap<MembershipId, MembershipRecord>,
    pub(super) pair_reservations: BTreeMap<String, MembershipId>,
    pub(super) bindings: BTreeMap<BindingId, BindingRecord>,
    pub(super) key_reservations: BTreeMap<String, BindingId>,
    pub(super) issued_handles: BTreeSet<MembershipHandle>,
    pub(super) merges: BTreeMap<ResolutionCaseId, MergeRecord>,
    pub(super) splits: BTreeSet<ResolutionCaseId>,
    pub(super) next_membership_ordinal: u64,
    pub(super) next_binding_ordinal: u64,
    pub(super) next_sequence: u64,
    /// In journal order.
    pub(super) events: Vec<IdentityEvent>,
}

impl RegisterParts {
    pub(super) fn into_register(self) -> Result<IdentityRegister, IdentityError> {
        // A borrowed view runs every structural check before the register exists: input that
        // violates an invariant can never produce even a transiently invalid register.
        RestoredRegisterView {
            applications: &self.applications,
            provider_routes: &self.provider_routes,
            invitations: &self.invitations,
            recovery_codes: &self.recovery_codes,
            recovery_attempts: &self.recovery_attempts,
            passkeys: &self.passkeys,
            persons: &self.persons,
            memberships: &self.memberships,
            pair_reservations: &self.pair_reservations,
            bindings: &self.bindings,
            key_reservations: &self.key_reservations,
            issued_handles: &self.issued_handles,
            merges: &self.merges,
            splits: &self.splits,
            next_membership_ordinal: self.next_membership_ordinal,
            next_binding_ordinal: self.next_binding_ordinal,
            next_sequence: self.next_sequence,
            events: &self.events,
            handle_key: &self.handle_key,
        }
        .validate_invariants()?;
        let indexes = RegisterIndexes::rebuild(
            self.memberships.values(),
            self.bindings.values(),
            self.recovery_codes.values(),
            &self.passkeys,
            self.merges.values(),
        );
        let register = IdentityRegister {
            operator: self.operator,
            handle_key: self.handle_key,
            applications: base_map(depths::APPLICATIONS, self.applications),
            provider_routes: base_map(depths::PROVIDER_ROUTES, self.provider_routes),
            invitations: base_map(depths::INVITATIONS, self.invitations),
            recovery_codes: base_map(depths::RECOVERY_CODES, self.recovery_codes),
            recovery_attempts: base_map(depths::RECOVERY_ATTEMPTS, self.recovery_attempts),
            passkeys: base_map(depths::PASSKEYS, self.passkeys),
            persons: base_map(depths::POPULATION, self.persons),
            memberships: base_map(depths::POPULATION, self.memberships),
            pair_reservations: base_map(depths::POPULATION, self.pair_reservations),
            bindings: base_map(depths::POPULATION, self.bindings),
            key_reservations: base_map(depths::POPULATION, self.key_reservations),
            issued_handles: base_set(depths::POPULATION, self.issued_handles),
            merges: base_map(depths::MERGES, self.merges),
            splits: base_set(depths::MERGES, self.splits),
            next_membership_ordinal: self.next_membership_ordinal,
            next_binding_ordinal: self.next_binding_ordinal,
            next_sequence: self.next_sequence,
            events: RetainedEvents::from_ordered(self.events, self.next_sequence),
            indexes,
        };
        register.check_start_rules()?;
        Ok(register)
    }
}

impl IdentityRegister {
    /// What a loaded register must also hold about returned and linked accounts. A start that
    /// changes the register proves it before each commit, so the next start loads what it wrote.
    pub fn check_start_rules(&self) -> Result<(), IdentityError> {
        self.check_open_requests()?;
        self.check_closed_sign_ins()?;
        self.check_linked_sign_ins()
    }

    /// As [`Self::check_start_rules`], where a command changed only what `subject` holds. It costs
    /// what that one person holds, whatever the size of the register.
    pub(super) fn check_start_rules_of(&self, subject: &SubjectId) -> Result<(), IdentityError> {
        self.check_open_request_of(subject)?;
        self.check_closed_sign_ins_of(subject)?;
        self.check_linked_sign_ins_of(subject)
    }
}

impl IdentityRegister {
    /// Rehydrate a register from its serialized form. Test-only: a harness for tampering with
    /// any collection; production loads rows through [`super::RegisterLoader`].
    #[cfg(test)]
    pub(crate) fn restore(serialized: &[u8]) -> Result<Self, IdentityError> {
        let snapshot: RegisterSnapshot = serde_json::from_slice(serialized).map_err(|error| {
            IdentityError::RecordSerialization {
                reason: error.to_string(),
            }
        })?;
        let provider_routes = snapshot
            .provider_routes
            .into_iter()
            .map(|(key, route)| route.into_route().map(|route| (key, route)))
            .collect::<Result<BTreeMap<_, _>, _>>()
            .map_err(|error| IdentityError::RestoreInvariantViolated {
                detail: format!("provider route failed revalidation: {error}"),
            })?;
        RegisterParts {
            operator: snapshot.operator,
            handle_key: snapshot.handle_key,
            applications: snapshot.applications,
            provider_routes,
            invitations: snapshot.invitations,
            recovery_codes: snapshot.recovery_codes,
            recovery_attempts: snapshot.recovery_attempts,
            passkeys: snapshot.passkeys,
            persons: snapshot
                .persons
                .into_iter()
                .map(|(subject, record)| (subject, record.into_record()))
                .collect(),
            memberships: snapshot.memberships,
            pair_reservations: snapshot.pair_reservations,
            bindings: snapshot
                .bindings
                .into_iter()
                .map(|(id, record)| (id, record.into_record()))
                .collect(),
            key_reservations: snapshot.key_reservations,
            issued_handles: snapshot.issued_handles,
            merges: snapshot.merges,
            splits: snapshot.splits,
            next_membership_ordinal: snapshot.next_membership_ordinal,
            next_binding_ordinal: snapshot.next_binding_ordinal,
            next_sequence: snapshot.next_sequence,
            events: snapshot.events,
        }
        .into_register()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use crate::register::test_support::*;

    // Finding 7: `restore` must reject a snapshot that violates an invariant a live register
    // maintains, and it must refuse a counter parked at its ceiling.
    #[test]
    fn restore_refuses_snapshots_that_violate_invariants() {
        let (mut register, _a, _b, _c) = merge_fixture();
        merge(&mut register, BTreeSet::new());
        let snapshot = serde_json::to_value(&*register).unwrap();

        // A counter behind the state it must sit ahead of.
        let mut behind = snapshot.clone();
        behind["next_membership_ordinal"] = serde_json::json!(1);
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&behind).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        // A counter parked at its ceiling.
        let mut parked = snapshot.clone();
        parked["next_binding_ordinal"] = serde_json::json!(u64::MAX);
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&parked).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        // A dangling pair reservation.
        let mut dangling = snapshot;
        let reservations = dangling["pair_reservations"].as_object_mut().unwrap();
        let some_key = reservations.keys().next().unwrap().clone();
        reservations[&some_key] = serde_json::json!("mem-000000009999");
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&dangling).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));
    }

    /// MAJOR 4. `restore` did not re-derive handles or enforce their uniqueness, so a snapshot
    /// could hand two memberships the same hand-crafted handle — and a handle is supposed to be
    /// a never-reassigned per-application address.
    #[test]
    fn restore_re_derives_every_handle_and_refuses_a_shared_one() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        settled_person(&mut register, "bob", APP_A, "user-2");
        let snapshot = serde_json::to_value(&*register).unwrap();

        // Two memberships, one handle. Serde parses this happily; only re-derivation catches it.
        let mut shared = snapshot.clone();
        {
            let memberships = shared["memberships"].as_object_mut().unwrap();
            let ids: Vec<String> = memberships.keys().cloned().collect();
            assert_eq!(ids.len(), 2);
            let first = memberships[&ids[0]]["handle"].clone();
            memberships[&ids[1]]["handle"] = first;
        }
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&shared).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        // A handle derived under a DIFFERENT derivation key is refused too: the register must
        // be able to reproduce every handle it claims to have issued.
        let mut foreign = snapshot.clone();
        {
            let memberships = foreign["memberships"].as_object_mut().unwrap();
            let id = memberships.keys().next().unwrap().clone();
            let real = memberships[&id]["handle"].as_str().unwrap().to_owned();
            let forged = MembershipHandle::derive(
                &HandleDerivationKey::new("some-other-operators-key").unwrap(),
                &application(APP_A),
                &MembershipId::new(&id).unwrap(),
                0,
            );
            memberships[&id]["handle"] = serde_json::json!(forged.as_str());
            for entry in foreign["issued_handles"].as_array_mut().unwrap().iter_mut() {
                if entry.as_str() == Some(real.as_str()) {
                    *entry = serde_json::json!(forged.as_str());
                }
            }
        }
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&foreign).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        // And the issued-handle set must be exactly the set of membership handles: an extra
        // entry means a handle was issued to no relation and could be handed out again.
        let mut padded = snapshot;
        padded["issued_handles"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!("0123456789abcdef0123456789abcdef"));
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&padded).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));
    }

    /// B4, the half of it that is a real validator gap rather than the trust boundary:
    /// `validate_invariants` iterated every keyed map by `values()` and never compared a map KEY
    /// to the identity the record under it carries. The command methods only ever write
    /// `map[record.id] = record`, so a snapshot that files a record under a foreign key installs
    /// state no command could produce, and every later lookup — `persons.get(&subject)`,
    /// `memberships.get(id)`, `bindings.get(id)`, `merges.get(&case)` — answers with a record
    /// naming something other than what was asked for.
    ///
    /// Every case below is deliberately chosen so no OTHER invariant catches it: the person
    /// mismatch keeps both subjects present, and the membership and binding mismatches use a
    /// departed relation that holds no reservation. Deleting the key/record identity checks
    /// makes all four of these restores succeed.
    #[test]
    fn restore_refuses_every_map_key_that_disagrees_with_its_record() {
        // A person record filed under one subject while carrying another.
        let mut register = register();
        let _ = settled_person(&mut register, "alice", APP_A, "user-1");
        let _ = settled_person(&mut register, "alias", APP_B, "user-2b");
        let mut persons = serde_json::to_value(&*register).unwrap();
        persons["persons"]["alias"]["subject"] = serde_json::json!("alice");
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&persons).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        let (departed, membership, binding) = departed_fixture();
        let snapshot = serde_json::to_value(&*departed).unwrap();

        // A membership record filed under a key that is not its own membership identifier.
        let mut memberships = snapshot.clone();
        let record = memberships["memberships"]
            .as_object_mut()
            .unwrap()
            .remove(membership.as_str())
            .unwrap();
        memberships["memberships"]["mem-000000000999"] = record;
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&memberships).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        // A binding record filed under a key that is not its own binding identifier.
        let mut bindings = snapshot;
        let record = bindings["bindings"]
            .as_object_mut()
            .unwrap()
            .remove(binding.as_str())
            .unwrap();
        bindings["bindings"]["bnd-000000000999"] = record;
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&bindings).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));

        // A merge record filed under a case identifier other than the one it names.
        let (mut merged, _a, _b, _c) = merge_fixture();
        merge(&mut merged, BTreeSet::new());
        let mut merges = serde_json::to_value(&*merged).unwrap();
        merges["merges"]["case-merge"]["case"] = serde_json::json!("case-other");
        assert!(matches!(
            IdentityRegister::restore(&serde_json::to_vec(&merges).unwrap()).unwrap_err(),
            IdentityError::RestoreInvariantViolated { .. }
        ));
    }

    #[test]
    fn remediation_idten_05_restore_refuses_membership_tenant_mismatch() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        // The membership row moved to another tenant, with every row whose tenant follows the
        // membership moved with it, so only the application's owning tenant disagrees.
        let mut rows = stored_rows(&register);
        let binding_keys: Vec<String> = register
            .bindings
            .sorted_iter()
            .filter(|(_, binding)| binding.membership_id == membership)
            .map(|(id, _)| id.to_string())
            .collect();
        for row in &mut rows {
            let follows = (row.collection == "identity/membership"
                || row.collection == "identity/recovery-codes")
                && row.key == membership.as_str()
                || row.collection == "identity/binding" && binding_keys.contains(&row.key);
            if !follows {
                continue;
            }
            row.tenant = Some("tenant-two".to_owned());
            if row.collection == "identity/membership" {
                let mut value: serde_json::Value =
                    serde_json::from_slice(row.value.as_deref().unwrap()).unwrap();
                value["tenant"] = serde_json::json!("tenant-two");
                row.value = Some(serde_json::to_vec(&value).unwrap());
            }
        }
        let error = load_rows(&register, rows).unwrap_err();
        assert!(
            matches!(error, IdentityError::RestoreInvariantViolated { .. }),
            "{error:?}"
        );
        assert!(
            error
                .to_string()
                .contains("tenant does not match the registered application"),
            "tenant mismatch must be named: {error}"
        );
        let ordinary = rows_roundtrip(&register);
        assert_whole_state_eq(&register.register, &ordinary);
    }

    #[test]
    fn a_restored_register_answers_every_indexed_lookup_like_the_live_one() {
        let (register, shown_codes) = generated_register();
        let restored = rows_roundtrip(&register);
        assert_eq!(restored.indexes(), register.indexes());
        for membership in register
            .memberships
            .sorted_iter()
            .map(|(_, membership)| membership)
        {
            let found = restored
                .membership_by_handle(&membership.application, &membership.handle)
                .unwrap();
            assert_eq!(found, membership);
            let other = if membership.application.as_str() == APP_A {
                APP_B
            } else {
                APP_A
            };
            assert!(
                restored
                    .membership_by_handle(&application(other), &membership.handle)
                    .is_none()
            );
        }
        for subject_id in register.persons.sorted_iter().map(|(subject, _)| subject) {
            let live: Vec<_> = register.memberships_of(subject_id).collect();
            let back: Vec<_> = restored.memberships_of(subject_id).collect();
            assert_eq!(live, back);
            for membership in live {
                assert_eq!(
                    register.live_bindings_of(&membership.membership_id),
                    restored.live_bindings_of(&membership.membership_id)
                );
            }
        }
        assert!(!shown_codes.is_empty());
        for (shown, membership) in &shown_codes {
            for code in shown {
                assert_eq!(restored.recovery_code_membership(code), Some(membership));
                assert_eq!(register.recovery_code_membership(code), Some(membership));
            }
        }
    }

    #[test]
    fn restore_refuses_a_journal_no_sequence_of_commands_leaves() {
        let mut register = register();
        settled_person(&mut register, "alice", APP_A, "user-1");
        assert!(register.events().len() > 3);
        // Out of order.
        refused_with(
            restore_forged(&register, |snapshot| {
                let events = snapshot["events"].as_array_mut().unwrap();
                events.swap(1, 2);
            }),
            "journal sequence",
        );
        // A repeated sequence.
        refused_with(
            restore_forged(&register, |snapshot| {
                let events = snapshot["events"].as_array_mut().unwrap();
                let repeated = events[1]["sequence"].clone();
                events[2]["sequence"] = repeated;
            }),
            "journal sequence",
        );
        // More than the retention bound.
        refused_with(
            restore_forged(&register, |snapshot| {
                let template = snapshot["events"][0].clone();
                let events: Vec<serde_json::Value> = (1..=MAX_RETAINED_IDENTITY_EVENTS as u64 + 1)
                    .map(|sequence| {
                        let mut event = template.clone();
                        event["sequence"] = serde_json::json!(sequence);
                        event
                    })
                    .collect();
                snapshot["events"] = serde_json::Value::Array(events);
                snapshot["next_sequence"] =
                    serde_json::json!(MAX_RETAINED_IDENTITY_EVENTS as u64 + 2);
            }),
            "beyond the bound",
        );
        // The untouched snapshot still restores.
        restore_forged(&register, |_| {}).unwrap();
    }

    #[test]
    fn restore_refuses_split_records_that_disagree_with_the_merges() {
        let (mut register, _alice_a, alice_b, alias_b) = merge_fixture();
        merge(&mut register, BTreeSet::new());
        register
            .split_merge(
                &adjudicator(),
                SplitAuthorization {
                    case: case("case-split"),
                    merge_case: case("case-merge"),
                    assignments: BTreeMap::from([
                        (
                            alias_b,
                            SplitAssignment::AssignTo {
                                subject: subject("alias"),
                            },
                        ),
                        (
                            alice_b,
                            SplitAssignment::RemainsWith {
                                subject: subject("alice"),
                            },
                        ),
                    ]),
                },
            )
            .unwrap();
        restore_forged(&register, |_| {}).unwrap();
        // The merge forgets its repair: a second split could then run.
        refused_with(
            restore_forged(&register, |snapshot| {
                snapshot["merges"]["case-merge"]["split_repaired_by"] = serde_json::Value::Null;
            }),
            "split set",
        );
        // The split set forgets the case.
        refused_with(
            restore_forged(&register, |snapshot| {
                snapshot["splits"] = serde_json::json!([]);
            }),
            "split set",
        );
        // A split case no merge names.
        refused_with(
            restore_forged(&register, |snapshot| {
                snapshot["splits"] = serde_json::json!(["case-split", "case-stray"]);
            }),
            "split set",
        );
        // Two merges naming one repair.
        refused_with(
            restore_forged(&register, |snapshot| {
                let mut copy = snapshot["merges"]["case-merge"].clone();
                copy["case"] = serde_json::json!("case-merge-copy");
                copy["merge_id"] = serde_json::json!("ab".repeat(32));
                snapshot["merges"]["case-merge-copy"] = copy;
            }),
            "more than one merge",
        );
    }

    #[test]
    fn restore_refuses_a_source_a_thing_cannot_have_come_through() {
        let mut register = register();
        let own = login_settled_alice(&mut register);
        let first = alice_binding(&register, &own);
        let bob = login_settled(&mut register, "bob", "sub-bob");
        let foreign = alice_binding(&register, &bob);
        let second = alice_links_second(&mut register);
        let shown = alice_enrols(&mut register, 1);
        let cannot = "cannot have come through";
        let accepted = |register: &IdentityRegister, at: [&str; 3], source: &str| {
            restore_forged(register, |snapshot| {
                snapshot[at[0]][at[1]][at[2]] = serde_json::json!(source);
            })
        };
        let link = ["bindings", second.as_str(), "added_through"];
        let set = ["recovery_codes", own.as_str(), "added_through"];
        accepted(&register, link, first.as_str()).unwrap();
        for source in ["bnd-000000000099", second.as_str(), foreign.as_str()] {
            refused_with(accepted(&register, link, source), cannot);
        }
        // A first sign-in came through none.
        let signup = ["bindings", second.as_str(), "added_through"];
        refused_with(
            restore_forged(&register, |snapshot| {
                snapshot[signup[0]][signup[1]]["cause"] = serde_json::json!("oauth-signup");
            }),
            cannot,
        );
        for source in ["bnd-000000000099", foreign.as_str()] {
            refused_with(accepted(&register, set, source), cannot);
            refused_with(
                accepted(
                    &register,
                    ["memberships", own.as_str(), "claimed_through"],
                    source,
                ),
                cannot,
            );
        }
        register
            .begin_recovery_with_code(&shown[0], tokens::NOW)
            .unwrap();
        let cap = register
            .login_session_capability(
                fresh_login(&register, APP_A, "sub-alice-second"),
                tokens::NOW,
            )
            .unwrap();
        register.contest_recovery(&cap, tokens::NOW).unwrap();
        // The source stays valid after it is unlinked.
        let cap = alice_stepped_up(&register, StepUpAction::Unlink);
        register.unlink_binding(&cap, &second).unwrap();
        restore_forged(&register, |_| {}).unwrap();
        for path in [&["basis", "added_through"][..], &["contested_through"]] {
            for source in ["bnd-000000000099", foreign.as_str()] {
                refused_with(
                    restore_forged(&register, |snapshot| {
                        let mut at = &mut snapshot["recovery_attempts"]["alice"];
                        for part in path {
                            at = &mut at[*part];
                        }
                        *at = serde_json::json!(source);
                    }),
                    cannot,
                );
            }
        }
    }

    #[test]
    fn restore_refuses_a_merge_whose_binding_ordinal_its_bindings_disagree_with() {
        let (mut register, _alice_a, _alice_b, alias_b) = merge_fixture();
        let moved = alice_binding(&register, &alias_b);
        merge(&mut register, BTreeSet::from([moved]));
        restore_forged(&register, |_| {}).unwrap();
        for since in [0, register.next_binding_ordinal, u64::MAX] {
            refused_with(
                restore_forged(&register, |snapshot| {
                    snapshot["merges"]["case-merge"]["bindings_since"] = serde_json::json!(since);
                }),
                "disagree with",
            );
        }
    }

    #[test]
    fn restore_refuses_a_fence_cause_on_a_binding_the_fence_did_not_revoke() {
        let mut register = register();
        let membership = settled_person(&mut register, "alice", APP_A, "user-1");
        let binding = register.live_bindings_of(&membership)[0].clone();
        refused_with(
            restore_forged(&register, |snapshot| {
                snapshot["bindings"][binding.as_str()]["fenced_by"] =
                    serde_json::json!("departure");
            }),
            "fence cause",
        );
        register
            .leave_as(&subject("alice"), &application(APP_A))
            .unwrap();
        assert_eq!(
            register.binding(&binding).unwrap().fenced_by,
            Some(BindingFence::Departure)
        );
        restore_forged(&register, |_| {}).unwrap();
    }

    #[test]
    fn a_legacy_compromise_whose_event_was_trimmed_refuses_recovery_until_recorded_again() {
        let mut register = register();
        login_settled_alice(&mut register);
        let shown = alice_enrols(&mut register, 1);
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        // A stored person row that names no recorder for its compromise. Nothing else holds
        // the fact (no decision reads the journal), so the loaded person's recorder is unknown.
        let mut restored = load_patched_row(&register, "identity/person", "alice", |person, _| {
            person
                .as_object_mut()
                .unwrap()
                .remove("compromise_recorders")
                .unwrap();
        })
        .unwrap();
        assert_eq!(
            restored
                .person(&subject("alice"))
                .unwrap()
                .compromise_recorders(),
            Some(&BTreeSet::new())
        );
        assert_eq!(rows_roundtrip(&restored), restored);
        // No recovery begins, so no adjudicator can complete one, and no code is consumed.
        let before = restored.clone();
        assert_eq!(
            restored
                .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
                .unwrap_err(),
            recovery_refused()
        );
        assert!(matches!(
            restored.begin_recovery_as(&subject("alice")).unwrap_err(),
            IdentityError::RecoveryRefused { .. }
        ));
        assert_whole_state_eq(&before, &restored);
        for adjudicator in [adjudicator(), other_adjudicator()] {
            assert!(matches!(
                restored
                    .complete_recovery(&adjudicator, &subject("alice"), AFTER_QUARANTINE)
                    .unwrap_err(),
                IdentityError::ControlNotCurrent { .. }
            ));
        }
        // Recording the compromise again names a recorder, who is then the one excluded.
        restored
            .record_compromise(&other_adjudicator(), &subject("alice"), "re-recorded")
            .unwrap();
        restored
            .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
            .unwrap();
        assert_eq!(
            restored
                .complete_recovery(&other_adjudicator(), &subject("alice"), AFTER_QUARANTINE)
                .unwrap_err(),
            IdentityError::RecoveryAdjudicatorConflict
        );
        restored
            .complete_recovery(&adjudicator(), &subject("alice"), AFTER_QUARANTINE)
            .unwrap();
    }
}
