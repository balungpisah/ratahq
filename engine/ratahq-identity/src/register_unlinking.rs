//! The accounts of one person from their RataHQ sign-in: which ones there are, a confirmation
//! that names one of them, unlinking one, and leaving RataHQ with a decision for each.
//!
//! An unlinked account goes back to the person record it had before the link. The application's
//! own sign-ins that the link ended open it again, and nothing else of the person comes along.

use super::*;
use crate::{
    membership::{LinkHistory, Linker, ListedLink, SignInChecks, UnlinkRefusal, Unlinked},
    passkey::PasskeyRefusal,
    recovery::RecoveryBasis,
    subject::{StepUp, StepUpAction, StepUpProof, SubjectSessionAnchor},
};

/// What becomes of one linked account when its person leaves RataHQ.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LinkedAccountChoice {
    /// It goes on by itself, and the application's sign-in may open it again.
    Unlink,
    /// Its person leaves it too.
    Leave,
}

fn no_such_account() -> IdentityError {
    IdentityError::SubjectCapabilityRefused {
        reason: "the person has no such account",
    }
}

fn unlink_refused(refusal: UnlinkRefusal) -> IdentityError {
    IdentityError::UnlinkRefused { refusal }
}

/// Whether the RataHQ sign-in `sign_in` is on another account than `account`, as where a person
/// leaves another one of theirs from there. Not whether that one was linked: what a merge joined
/// ends with its split, and the record of the leave stays.
pub(super) fn leaves_another(sign_in: &BindingRecord, account: &MembershipRecord) -> bool {
    sign_in.membership_id != account.membership_id
        && sign_in
            .sign_in_route
            .as_ref()
            .is_some_and(|route| route.scope.is_ratahq_core())
}

impl IdentityRegister {
    /// The open accounts that the session may see: from a RataHQ sign-in all of its person's,
    /// from any other one only the account it signed in to.
    pub fn subject_accounts(
        &self,
        cap: &SubjectCapability,
    ) -> Result<Vec<&MembershipRecord>, IdentityError> {
        let mut held = self.subject_memberships(cap)?;
        let all = self.is_ratahq_core_session(cap);
        held.retain(|account| {
            account.state.is_pair_reserving()
                && !account.link.unlink_listed
                && (all || cap.membership() == Some(&account.membership_id))
        });
        Ok(held)
    }

    /// As [`Self::subject_accounts`], and for whoever has left RataHQ also the accounts they still
    /// have to decide about ([`Self::leave_ratahq`]). Those are only shown and decided about: the
    /// session reaches none of them otherwise.
    pub fn listed_accounts(
        &self,
        cap: &SubjectCapability,
    ) -> Result<Vec<&MembershipRecord>, IdentityError> {
        let mut listed = self.subject_accounts(cap)?;
        let leaves_ratahq = cap.class == SubjectSessionClass::Departure
            && cap
                .membership()
                .and_then(|own| self.memberships.get(own))
                .is_some_and(|own| self.is_ratahq_account(own));
        if leaves_ratahq {
            listed.extend(self.accounts_to_decide(&cap.subject));
        }
        Ok(listed)
    }

    /// The account that a confirmation of the session `cap` names, if it is another one of the
    /// person's.
    pub fn account_confirmed(
        &self,
        cap: &SubjectCapability,
        step_up: &StepUp,
    ) -> Option<&MembershipRecord> {
        if !self.is_ratahq_core_session(cap) {
            return None;
        }
        let named = step_up.account?;
        self.memberships_of(&cap.subject)
            .find(|held| membership_ordinal(&held.membership_id) == Some(named))
    }

    /// Every membership that is `person`'s now, open or not.
    pub fn memberships_of_person(
        &self,
        person: &SubjectId,
    ) -> impl Iterator<Item = &MembershipRecord> {
        self.memberships_of(person)
    }

    /// Whether `account` is RataHQ's own, or one that its person linked.
    pub fn is_ratahq_account(&self, account: &MembershipRecord) -> bool {
        self.is_ratahq_application(&account.application)
    }

    /// Whether only the RataHQ sign-in of its person opens `account`, because they linked it.
    pub fn is_linked_account(&self, account: &MembershipRecord) -> bool {
        !self.is_ratahq_account(account)
            && self.product_sign_in_ended(&account.subject, &account.application)
    }

    /// The session's capability for one account of its person. The account the session signed in
    /// to answers as before. For any other one it must be an ordinary RataHQ sign-in, and only a
    /// confirmation that names this account comes along. A leave that was begun is open for its
    /// second half only.
    pub fn capability_for_account(
        &self,
        cap: SubjectCapability,
        account: &MembershipId,
    ) -> Result<SubjectCapability, IdentityError> {
        if cap.membership() == Some(account) {
            return Ok(cap);
        }
        self.require_subject(&cap, "use-account", &cap.subject)?;
        if cap.class != SubjectSessionClass::Ordinary || !self.is_ratahq_core_session(&cap) {
            return Err(IdentityError::SubjectMismatch {
                action: "use-account",
                reason: "only a RataHQ sign-in reaches another account",
            });
        }
        let held = self
            .memberships
            .get(account)
            .filter(|held| {
                held.subject == cap.subject
                    && held.state.is_pair_reserving()
                    && !held.link.unlink_listed
            })
            .ok_or_else(no_such_account)?;
        let step_up = match cap.step_up {
            StepUpProof::Fresh(step_up)
                if step_up.account.is_none() || step_up.account != membership_ordinal(account) =>
            {
                StepUpProof::None
            }
            other => other,
        };
        let class = if held.state == MembershipState::Leaving {
            SubjectSessionClass::Departure
        } else {
            SubjectSessionClass::Ordinary
        };
        let relation = cap
            .relation
            .map(|relation| crate::subject::SubjectRelation {
                application: held.application.clone(),
                membership: held.membership_id.clone(),
                membership_epoch: held.membership_epoch,
                ..relation
            });
        Ok(SubjectCapability {
            relation,
            class,
            step_up,
            ..cap
        })
    }

    /// As [`Self::stepped_up_capability_from_anchor`], for `account`, which the confirmation must
    /// name unless the session signed in to it.
    pub fn stepped_up_capability_for_account(
        &self,
        anchor: &SubjectSessionAnchor,
        account: &MembershipId,
        action: StepUpAction,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        if &anchor.membership == account {
            return self.stepped_up_capability_from_anchor(anchor, action, now);
        }
        let mut cap = self.capability_from_anchor(anchor)?;
        cap.step_up = anchor
            .step_up
            .filter(|step_up| step_up.action == action && self.step_up_counts(&cap, *step_up, now))
            .map_or(StepUpProof::None, StepUpProof::Fresh);
        let cap = self.capability_for_account(cap, account)?;
        self.require_step_up(&cap, action)?;
        Ok(cap)
    }

    /// Confirm `action` for `account`, and nothing else, with a checked passkey use.
    pub fn step_up_for_account(
        &mut self,
        cap: SubjectCapability,
        used: &ratahq_passkey::PasskeyUse,
        action: StepUpAction,
        account: &MembershipId,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        let mut cap = self.step_up_with_passkey(cap, used, action, now)?;
        if let StepUpProof::Fresh(step_up) = &mut cap.step_up {
            step_up.account = membership_ordinal(account);
        }
        Ok(cap)
    }

    /// The account, if its person could unlink it now, whatever they still have to confirm.
    pub fn unlinkable_account(
        &self,
        cap: &SubjectCapability,
        account: &MembershipId,
    ) -> Result<&MembershipRecord, IdentityError> {
        self.require_subject(cap, "unlink-account", &cap.subject)?;
        if cap.class != SubjectSessionClass::Ordinary || !self.is_ratahq_core_session(cap) {
            return Err(IdentityError::SubjectMismatch {
                action: "unlink-account",
                reason: "only a RataHQ sign-in unlinks an account",
            });
        }
        let held = self
            .memberships
            .get(account)
            .filter(|held| {
                held.subject == cap.subject
                    && held.state.is_pair_reserving()
                    && !held.link.unlink_listed
            })
            .ok_or_else(no_such_account)?;
        // Nothing holds the person of an ordinary session: whatever begins to hold them moves
        // their epoch, and a new session is not ordinary.
        self.check_can_go_back(held)?;
        Ok(held)
    }

    /// Whether the application's own sign-in would open the account once it is unlinked. Without
    /// one its person can still come back through a new link from the application.
    pub fn sign_in_opens_again(&self, account: &MembershipRecord) -> bool {
        account.earlier_holder().is_some_and(|to| {
            !self
                .sign_ins_to_reopen(account, to, &account.subject)
                .is_empty()
        })
    }

    /// Unlink one account, which the person confirmed with a passkey for this account and this
    /// action. It goes back to the person record it had before the link, the application's own
    /// sign-ins that the link ended open it again, and every permission on it ends. Its handle
    /// stays, and so does what the application recorded under it. The person's other accounts do
    /// not change.
    pub fn unlink_account(
        &mut self,
        cap: &SubjectCapability,
        account: &MembershipId,
        now: u64,
    ) -> Result<MembershipRecord, IdentityError> {
        self.preflighted(|register| {
            register.transact(|working| {
                working.unlinkable_account(cap, account)?;
                working.require_step_up(cap, StepUpAction::UnlinkAccount)?;
                working.require_named_passkey(cap, StepUpAction::UnlinkAccount, account, now)?;
                let to = working.unlink_row(&cap.role, account, Unlinked::ByPerson { at: now })?;
                working.check_start_rules_of(&cap.subject)?;
                working.check_start_rules_of(&to)?;
                working
                    .memberships
                    .get(account)
                    .cloned()
                    .ok_or_else(no_such_account)
            })
        })
    }

    /// Refuses a confirmation that does not name `account`, or was not made with a passkey that
    /// still works and that nobody asked to remove.
    pub(super) fn require_named_passkey(
        &self,
        cap: &SubjectCapability,
        action: StepUpAction,
        account: &MembershipId,
        now: u64,
    ) -> Result<(), IdentityError> {
        if let Some(step_up) = cap.step_up.recorded()
            && (step_up.account.is_none() || step_up.account != membership_ordinal(account))
        {
            return Err(IdentityError::SubjectStepUpRequired {
                action: action.as_token(),
            });
        }
        self.require_passkey(cap, action, now)
    }

    /// Refuses a confirmation that was not made with a passkey that still works and that nobody
    /// asked to remove, where that one may not confirm `action`.
    fn require_passkey(
        &self,
        cap: &SubjectCapability,
        action: StepUpAction,
        now: u64,
    ) -> Result<(), IdentityError> {
        match (cap.step_up, cap.step_up.passkey()) {
            (_, Some(passkey)) => {
                let passkey = self.live_passkey(&cap.subject, passkey, now)?;
                Self::check_not_leaving(passkey, action)
            }
            #[cfg(any(test, feature = "test-support"))]
            (StepUpProof::TestSupport, None) => Ok(()),
            _ => Err(IdentityError::PasskeyRefused {
                refusal: PasskeyRefusal::ConfirmWithPasskey,
            }),
        }
    }

    /// Refuses while a recovery, a return, a compromise or a check for a merge holds the person.
    fn check_nothing_open(&self, subject: &SubjectId) -> Result<(), IdentityError> {
        let settled = self.persons.get(subject).is_some_and(|person| {
            *person.disposition() == PersonDisposition::Canonical
                && person.control().is_current()
                && person.uncertainty().is_none()
                && person.participation().status() == ParticipationEpochStatus::Active
        }) && self
            .recovery_attempts
            .get(subject)
            .is_none_or(|attempt| attempt.contested_at.is_some());
        if settled {
            Ok(())
        } else {
            Err(unlink_refused(UnlinkRefusal::Held))
        }
    }

    /// Whether `account` can go back now to the person record it had before the link.
    fn check_can_go_back(&self, account: &MembershipRecord) -> Result<(), IdentityError> {
        // One that a merge joined to a linked account carries no mark of its own.
        if !account.sign_in_ended_by_link
            && !self.product_sign_in_ended(&account.subject, &account.application)
        {
            return Err(unlink_refused(UnlinkRefusal::NotLinked));
        }
        let merged = self
            .indexes
            .merges_of(&account.membership_id)
            .filter_map(|case| self.merges.get(case))
            .any(|merge| merge.split_repaired_by.is_none());
        let Some(to) = account
            .earlier_holder()
            .filter(|_| !merged && account.sign_in_ended_by_link)
        else {
            return Err(unlink_refused(UnlinkRefusal::Merged));
        };
        // Somebody who linked there too may be one with that person since.
        if self.ended_by_another(to, account) {
            return Err(unlink_refused(UnlinkRefusal::Merged));
        }
        let taken = to != &account.subject
            && self
                .pair_reservations
                .contains_key(&pair_key(to, &account.application));
        if taken
            || !account.state.admits_attach_or_restore_binding()
            || account.before_compromise.is_some()
        {
            return Err(unlink_refused(UnlinkRefusal::Held));
        }
        self.check_nothing_open(to)
    }

    /// Of the sign-ins the link ended, those that open the account again for `to`: nobody uses
    /// them since, and no return closed them for either person.
    fn sign_ins_to_reopen(
        &self,
        account: &MembershipRecord,
        to: &SubjectId,
        from: &SubjectId,
    ) -> Vec<BindingRecord> {
        account
            .link
            .ended_sign_ins
            .iter()
            .filter_map(|id| self.bindings.get(id))
            .filter(|ended| {
                let key = ended.key.canonical();
                ended.state == BindingState::Revoked
                    && !self.key_reservations.contains_key(&key)
                    && !self.closed_by_return(from, &ended.key)
                    && !self.closed_by_return(to, &ended.key)
                    && !self.is_kept_closed(account, &ended.key)
                    && !self.indexes.bindings_with_key(&key).any(|later| {
                        merge::binding_ordinal(later) > merge::binding_ordinal(&ended.binding_id)
                    })
            })
            .cloned()
            .collect()
    }

    /// Whether an earlier unlink of `account`, here or in the list of removals, left the sign-in
    /// with `key` closed.
    fn is_kept_closed(&self, account: &MembershipRecord, key: &BindingKey) -> bool {
        account
            .link
            .kept_closed
            .iter()
            .any(|(id, closed)| closed.contains(&self.closed_check(id, key)))
    }

    /// What an unlink of `account` leaves closed: every sign-in that opened the account before and
    /// is not among those it opens now. A copy may not know why.
    fn left_closed(&self, account: &MembershipRecord, reopened: &[BindingRecord]) -> SignInChecks {
        let mut kept = account.link.kept_closed.clone();
        let ended = &account.link.ended_sign_ins;
        let closed: BTreeSet<_> = ended
            .iter()
            .filter_map(|id| self.bindings.get(id))
            .chain(self.provider_bindings_of(&account.membership_id))
            .filter(|row| reopened.iter().all(|open| open.key != row.key))
            .map(|row| self.closed_check(&account.membership_id, &row.key))
            .collect();
        if !closed.is_empty() {
            let of_this = kept.entry(account.membership_id.clone()).or_default();
            of_this.extend(closed);
        }
        kept
    }

    fn closed_check(&self, account: &MembershipId, key: &BindingKey) -> String {
        self.linker_check(account, "closed-sign-in", &key.canonical())
    }

    /// The sign-ins that open `account` now, before its person links it, came back to it by a
    /// command of their own. What an earlier unlink left closed says nothing about them any more.
    pub(super) fn forget_kept_closed(&mut self, account: &MembershipId) {
        let Some(row) = self.memberships.get(account) else {
            return;
        };
        let mut kept = row.link.kept_closed.clone();
        if kept.is_empty() {
            return;
        }
        for (id, closed) in &mut kept {
            for open in self.provider_bindings_of(account) {
                if open.state == BindingState::Active {
                    closed.remove(&self.closed_check(id, &open.key));
                }
            }
        }
        kept.retain(|_, closed| !closed.is_empty());
        if let Some(row) = self.memberships.get_mut(account) {
            row.link.kept_closed = kept;
        }
    }

    /// Give `account` back to the person record it had before the link. The caller proved that it
    /// can go back, and works on a copy. Answers who that is.
    fn unlink_row(
        &mut self,
        cap: &RoleCapability,
        account: &MembershipId,
        how: Unlinked,
    ) -> Result<SubjectId, IdentityError> {
        let before = self
            .memberships
            .get(account)
            .cloned()
            .ok_or_else(no_such_account)?;
        let to = before.earlier_holder().unwrap_or(&before.subject).clone();
        let participation = self
            .persons
            .get(&to)
            .map(|person| person.participation().epoch().clone())
            .ok_or_else(|| IdentityError::UnknownSubject {
                subject: to.to_string(),
            })?;
        let reopened = self.sign_ins_to_reopen(&before, &to, &before.subject);
        let kept_closed = self.left_closed(&before, &reopened);
        self.end_recovery_through(cap, &before.subject, account, "account-unlinked")?;
        // Only on a copy: whoever unlinks has no open return. It goes on without this account.
        if let Some(RecoveryBasis::Return(open)) = self
            .recovery_attempts
            .get_mut(&before.subject)
            .map(|attempt| &mut attempt.basis)
        {
            open.memberships.remove(account);
        }
        self.remove_recovery_codes(account);
        self.withdraw_invitations(
            cap,
            &BTreeSet::from([account.clone()]),
            "unlink-withdrew-invitation",
        )?;
        self.indexes.give_back_membership(&before, &to);
        self.pair_reservations
            .remove(&pair_key(&before.subject, &before.application));
        self.pair_reservations
            .insert(pair_key(&to, &before.application), account.clone());
        let link = LinkHistory {
            turn: checked_advance(before.link.turn, "link-turn")?,
            applied_line: before.link.applied_line,
            unlinked: Some(how),
            kept_closed,
            ..LinkHistory::default()
        };
        let mut after = before.clone();
        after.subject = to.clone();
        after.participation_epoch = participation;
        if let Some(first) = before.in_place_of() {
            // The application's declaration is found from there.
            after.predecessor = Some(first.clone());
        }
        after.claimed = None;
        after.claimed_through = None;
        after.claimed_after = None;
        after.sign_in_ended_by_link = false;
        after.link = link;
        self.memberships.insert(account.clone(), after.clone());
        // A compromise of the person who had linked it holds none of its account names any more.
        let names: Vec<_> = self.indexes.bindings_of(account).cloned().collect();
        for name in names {
            let person = self.person_mut(&before.subject)?;
            if person.compromise_held_names.remove(&name) {
                self.change_binding(
                    cap,
                    &name,
                    BindingTransition::Restore,
                    "account-unlinked",
                    None,
                )?;
            }
        }
        self.advance_epochs(cap, account, "account-unlinked")?;
        for ended in reopened {
            let id = self.attach_binding(
                cap,
                account,
                ended.key,
                ended.sign_in_route,
                ended.proof_class,
                BindingCause::Unlinked,
                BindingState::Active,
            )?;
            if let Some(binding) = self.bindings.get_mut(&id) {
                // A repair that ends the original ends this one too.
                binding.added_through = Some(ended.binding_id);
            }
        }
        Ok(to)
    }

    // -----------------------------------------------------------------------------------
    // Leaving RataHQ
    // -----------------------------------------------------------------------------------

    /// The open accounts that only the RataHQ sign-in of `subject` opens. Whoever leaves RataHQ
    /// decides about each of them first.
    pub fn accounts_to_decide(&self, subject: &SubjectId) -> Vec<&MembershipRecord> {
        self.memberships_of(subject)
            .filter(|held| {
                held.state.is_pair_reserving()
                    && held.state != MembershipState::Leaving
                    && !held.link.unlink_listed
                    && !self.is_ratahq_application(&held.application)
                    && self.product_sign_in_ended(subject, &held.application)
            })
            .collect()
    }

    /// Leave RataHQ itself. `choices` names every linked account and what becomes of it, all in
    /// the same command: one is missing, or cannot be unlinked now, and nothing happens at all.
    /// Whatever the person leaves too has a leave of its own; closing the one of the RataHQ
    /// account closes them ([`Self::close_departure`]).
    ///
    /// Whoever left already, and got a linked account since because a merge joined somebody to
    /// them, names that one here before they close their leave. They can only leave it: to unlink
    /// takes a passkey in an ordinary session.
    pub fn leave_ratahq(
        &mut self,
        cap: &SubjectCapability,
        choices: BTreeMap<MembershipId, (LinkedAccountChoice, DepartureId)>,
        id: DepartureId,
        now: u64,
    ) -> Result<MembershipId, IdentityError> {
        self.preflighted(|register| {
            register.transact(|working| {
                let own = cap.membership().cloned().ok_or_else(no_such_account)?;
                let has_left = cap.class == SubjectSessionClass::Departure;
                working.require_relation(cap, "leave", &own, cap.class)?;
                working.require_subject(cap, "leave", &cap.subject)?;
                working.require_step_up(cap, StepUpAction::Leave)?;
                let open: BTreeSet<_> = working
                    .accounts_to_decide(&cap.subject)
                    .into_iter()
                    .map(|held| held.membership_id.clone())
                    .collect();
                let application = working
                    .memberships
                    .get(&own)
                    .map(|own| own.application.clone())
                    .filter(|application| working.is_ratahq_application(application))
                    .ok_or_else(no_such_account)?;
                if !(has_left || working.is_ratahq_core_session(cap))
                    || !open.iter().eq(choices.keys())
                {
                    return Err(IdentityError::LinkedAccountsUndecided);
                }
                if choices
                    .values()
                    .any(|(choice, _)| *choice == LinkedAccountChoice::Unlink)
                {
                    // Unlinking always takes a passkey, also as a part of this.
                    working.require_passkey(cap, StepUpAction::UnlinkAccount, now)?;
                }
                for (account, (choice, leave)) in choices {
                    match choice {
                        LinkedAccountChoice::Unlink => {
                            working.unlinkable_account(cap, &account)?;
                            let to = working.unlink_row(
                                &cap.role,
                                &account,
                                Unlinked::ByPerson { at: now },
                            )?;
                            working.check_start_rules_of(&to)?;
                        }
                        LinkedAccountChoice::Leave => {
                            working.begin_leave(cap, &account, leave, now)?;
                        }
                    }
                }
                if has_left && !open.is_empty() {
                    working.check_start_rules_of(&cap.subject)?;
                    return Ok(own);
                }
                working.leave_application_with_id_at(cap, &cap.subject, &application, id, now)?;
                working.check_start_rules_of(&cap.subject)?;
                Ok(own)
            })
        })
    }

    /// Begin the leave of `account`, an account of the session's person.
    pub(super) fn begin_leave(
        &mut self,
        cap: &SubjectCapability,
        account: &MembershipId,
        id: DepartureId,
        leave_at: u64,
    ) -> Result<(), IdentityError> {
        self.apply_leave_or_close(
            &cap.role,
            account,
            MembershipTransition::Leave,
            "authorized-departure",
            Some(id),
        )?;
        if let Some(departure) = self
            .memberships
            .get_mut(account)
            .and_then(|row| row.departure.as_mut())
        {
            departure.starter = cap.binding().cloned();
            departure.started_at = (leave_at > 0).then_some(leave_at);
        }
        if leave_at > 0 {
            self.prune_expired_departure_passkeys(account, leave_at);
        }
        Ok(())
    }

    /// Whether `sign_in` is one to a RataHQ account, from which a person left `account`.
    pub(super) fn leaves_from_ratahq(
        &self,
        sign_in: &BindingId,
        account: &MembershipRecord,
    ) -> bool {
        self.bindings
            .get(sign_in)
            .is_some_and(|sign_in| leaves_another(sign_in, account))
    }

    /// Close every open leave of an account that only the RataHQ sign-in of `subject` opened. It
    /// has just ended for good, and nobody else could close them.
    pub(super) fn close_linked_departures(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
    ) -> Result<(), IdentityError> {
        for account in self.linked_departures(subject) {
            self.transition_membership(
                cap,
                &account,
                MembershipTransition::CloseTermination,
                "departure-closed",
            )?;
        }
        Ok(())
    }

    /// The linked accounts that `subject` began to leave.
    pub fn linked_departures(&self, subject: &SubjectId) -> Vec<MembershipId> {
        self.memberships_of(subject)
            .filter(|held| {
                held.state == MembershipState::Leaving
                    && !self.is_ratahq_application(&held.application)
                    && self.product_sign_in_ended(subject, &held.application)
            })
            .map(|held| held.membership_id.clone())
            .collect()
    }

    // -----------------------------------------------------------------------------------
    // The list of removals
    // -----------------------------------------------------------------------------------

    /// Who linked `account`, for the list of removals.
    pub fn linker_of(&self, account: &MembershipRecord) -> Linker {
        let sign_in = account
            .claimed_through
            .as_ref()
            .and_then(|id| self.bindings.get(id))
            .map(|binding| {
                self.linker_check(&account.membership_id, "sign-in", &binding.key.canonical())
            });
        Linker {
            account: account.membership_id.clone(),
            person: self.linker_check(&account.membership_id, "person", account.subject.as_str()),
            sign_in,
        }
    }

    pub(super) fn linker_check(&self, account: &MembershipId, kind: &str, who: &str) -> String {
        let mut message = Vec::new();
        for field in ["ratahq:identity:linker:v1", account.as_str(), kind, who] {
            message.extend_from_slice(&(field.len() as u64).to_be_bytes());
            message.extend_from_slice(field.as_bytes());
        }
        hex::encode(ring::hmac::sign(&self.anchor_key(), &message))
    }

    /// Refuses `account` where a list of removals says who linked it, and that was neither the
    /// session's person nor anybody whom a standing merge joined to them. Nobody links one whose
    /// listed unlink still waits: they would never see it.
    pub fn check_linked_by(
        &self,
        cap: &SubjectCapability,
        account: &MembershipRecord,
    ) -> Result<(), IdentityError> {
        if account.link.unlink_listed {
            return Err(IdentityError::SubjectCapabilityRefused {
                reason: "an unlink of this account is not finished",
            });
        }
        let Some(linker) = &account.link.linker else {
            return Ok(());
        };
        let same = |check: &str, kind: &str, who: &str| {
            bool::from(subtle::ConstantTimeEq::ct_eq(
                check.as_bytes(),
                self.linker_check(&linker.account, kind, who).as_bytes(),
            ))
        };
        let person = self
            .merged_people_by(&cap.subject, |merge| !merge.added_access_ended)
            .into_iter()
            .any(|person| same(&linker.person, "person", person.as_str()));
        let sign_in = || {
            cap.binding()
                .and_then(|id| self.bindings.get(id))
                .zip(linker.sign_in.as_ref())
                .is_some_and(|(binding, check)| same(check, "sign-in", &binding.key.canonical()))
        };
        if person || sign_in() {
            Ok(())
        } else {
            Err(IdentityError::SubjectCapabilityRefused {
                reason: "somebody else linked this account",
            })
        }
    }

    /// Apply to a copy the links and unlinks it lacks, the last one for each membership. A link is
    /// not repeated: it ends the application's own sign-in, and only whoever made it makes it
    /// again. An unlink is repeated, also where the copy holds a link that ended before the last
    /// one.
    ///
    /// All of them together, and the register is checked once at the end: one that was merged into
    /// a linked account ends the application for the same person as that account, whose sign-in
    /// works until its own turn.
    ///
    /// A merge that was undone before the link may still stand on the copy. Its listed split is
    /// settled first ([`Self::settle_listed_split`]): then it joins nobody any more, and what it
    /// made of the linked account ends like that one. The other way round is refused. An unlink
    /// that needs the repeated split, or the end of whatever still holds the person here, waits
    /// for it ([`Self::waiting_unlinks`]). With nothing in `listed` this does those that are free.
    pub fn apply_listed_links(
        &mut self,
        cap: &RoleCapability,
        listed: &BTreeMap<MembershipId, ListedLink>,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::ConstitutionalPolicyAuthority],
            "listed-link",
        )?;
        self.preflighted(|register| {
            register.transact(|working| {
                for (id, last) in listed {
                    let row = working.memberships.get(id).ok_or_else(|| {
                        IdentityError::UnknownMembership {
                            membership: id.to_string(),
                        }
                    })?;
                    if row.link.applied_line >= last.line {
                        continue;
                    }
                    // What is linked here ended before the last one, or is that one, which this
                    // copy has not as a link of its own.
                    let linked = row.claimed.is_some()
                        || row.link.in_place_of.is_some()
                        || row.link.linker.is_some();
                    let undo = linked && (row.sign_in_ended_by_link || row.link.unlink_listed);
                    let turn = last.turn.max(row.link.turn);
                    if let Some(row) = working.memberships.get_mut(id) {
                        row.link.applied_line = last.line;
                        row.link.turn = turn;
                        row.link.linker.clone_from(&last.linked_by);
                        row.link.unlink_listed = undo;
                        for (id, closed) in &last.kept_closed {
                            let known = row.link.kept_closed.entry(id.clone()).or_default();
                            known.extend(closed.iter().cloned());
                        }
                        // What its person did here is over, and the list has what came after.
                        row.link.unlinked = row.link.unlinked.map(|_| Unlinked::Listed);
                    }
                    if !undo && last.linked_by.is_none() && !working.is_closed(id) {
                        if !last.kept_closed.is_empty() {
                            // A sign-in that the unlink left closed may work here. The link and
                            // the unlink are done, which opens only what is not closed.
                            working.end_product_sign_in_of(cap, id)?;
                            if let Some(row) = working.memberships.get_mut(id) {
                                row.link.unlink_listed = true;
                            }
                        }
                        // The permissions from before the link ended with it.
                        working.advance_epochs(cap, id, "listed-unlink")?;
                    }
                }
                working.settle_listed_unlinks(cap)?;
                for (id, last) in listed {
                    let waits = working
                        .memberships
                        .get(id)
                        .is_none_or(|row| row.link.unlink_listed);
                    if last.linked_by.is_some() && !waits {
                        working.end_listed_link(cap, id)?;
                    }
                }
                working.check_linked_sign_ins()
            })
        })
    }

    fn is_closed(&self, id: &MembershipId) -> bool {
        self.memberships
            .get(id)
            .is_none_or(|row| row.state.is_terminal())
    }

    /// What a split carries on of the links of `origin` to the membership it gives back in its
    /// place, so that its person can still unlink that one.
    pub(super) fn link_given_back(&self, origin: &MembershipId) -> LinkHistory {
        let Some(origin) = self
            .memberships
            .get(origin)
            .filter(|origin| origin.sign_in_ended_by_link)
        else {
            return LinkHistory::default();
        };
        let in_place_of = match &origin.claimed {
            Some(claim) => Some((origin.membership_id.clone(), claim.declared_subject.clone())),
            None => origin.link.in_place_of.clone(),
        };
        LinkHistory {
            in_place_of,
            ..origin.link.clone()
        }
    }

    /// The accounts that a list of removals knows as unlinked and that cannot go back yet. Nobody
    /// uses them until then.
    pub fn waiting_unlinks(&self) -> impl Iterator<Item = &MembershipRecord> {
        self.memberships
            .sorted_iter()
            .map(|(_, row)| row)
            .filter(|row| row.link.unlink_listed && !row.state.is_terminal())
    }

    /// Do every listed unlink that nothing stands in the way of any more.
    pub(super) fn settle_listed_unlinks(
        &mut self,
        cap: &RoleCapability,
    ) -> Result<(), IdentityError> {
        let waiting: Vec<_> = self
            .waiting_unlinks()
            .map(|row| row.membership_id.clone())
            .collect();
        for id in waiting {
            let Some(row) = self.memberships.get(&id).cloned() else {
                continue;
            };
            let undo = LinkHistory {
                unlink_listed: false,
                ..row.link.clone()
            };
            let mut free = row.clone();
            free.link = undo;
            // A compromise that this copy still has open was over before the unlink.
            if let Some(before) = free.before_compromise.take() {
                free.state = before;
            }
            // Its earlier person is the present one where the copy only had the end of the link.
            if free.earlier_holder().is_none() {
                free.link.in_place_of = Some((id.clone(), free.subject.clone()));
            }
            if self.check_can_go_back(&free).is_err() {
                continue;
            }
            self.memberships.insert(id.clone(), free);
            self.unlink_row(cap, &id, Unlinked::Listed)?;
            if let Some(after) = self.memberships.get_mut(&id) {
                after.link.turn = row.link.turn;
                after.predecessor = match row.in_place_of() {
                    Some(first) => Some(first.clone()),
                    None => row.predecessor.clone(),
                };
                after.link.linker.clone_from(&row.link.linker);
            }
            if row.link.linker.is_some() {
                self.end_listed_link(cap, &id)?;
            }
        }
        Ok(())
    }

    /// Something that may have held a listed unlink is over. One that still cannot be done goes on
    /// waiting and refuses nothing: the next start tries it again.
    pub(super) fn settle_waiting_unlinks(&mut self, cap: &RoleCapability) {
        if self.waiting_unlinks().next().is_none() {
            return;
        }
        let settled = self.transact(|working| {
            working.settle_listed_unlinks(cap)?;
            working.check_linked_sign_ins()
        });
        drop(settled);
    }

    /// End the application's own sign-in on `id` and on what merges and splits made of it, as the
    /// link did.
    fn end_listed_link(
        &mut self,
        cap: &RoleCapability,
        id: &MembershipId,
    ) -> Result<(), IdentityError> {
        for made in self.made_of(id) {
            let Some(row) = self.memberships.get(&made) else {
                continue;
            };
            if row.sign_in_ended_by_link {
                continue;
            }
            self.end_product_sign_in_of(cap, &made)?;
            self.advance_epochs(cap, &made, "listed-link")?;
        }
        Ok(())
    }

    fn end_product_sign_in_of(
        &mut self,
        cap: &RoleCapability,
        id: &MembershipId,
    ) -> Result<(), IdentityError> {
        let Some(subject) = self.memberships.get(id).map(|row| row.subject.clone()) else {
            return Ok(());
        };
        self.end_recovery_through(cap, &subject, id, "listed-link")?;
        self.end_product_sign_in(cap, id)
    }

    /// Whether an unlink that still waits gives `subject` an account back.
    pub(super) fn gets_an_account_back(&self, subject: &SubjectId) -> bool {
        self.waiting_unlinks()
            .any(|row| row.earlier_holder().unwrap_or(&row.subject) == subject)
    }
}
