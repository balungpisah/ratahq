//! What linking an account ends, and which confirmations count for a whole person.
//!
//! A person who links an account signs in through RataHQ from then on. The application's own
//! sign-in opens nothing for them any more, whatever happens to the account later. Its workload
//! keeps the membership it declared.

use super::*;
use crate::{
    passkey::PasskeyRefusal,
    subject::{StepUpAction, StepUpProof},
};

impl IdentityRegister {
    /// Whether the person linked an account in `application`, so that its own sign-in opens
    /// nothing for them: a membership was linked that they hold or held there, or that anybody a
    /// standing merge put into them does, or that such a merge put into one of theirs. The rule
    /// names no provider account, which may go on signing in to RataHQ itself or to another
    /// application.
    ///
    /// A merge that the removals list knows as undone joins nobody here, although its split has
    /// still to be repeated.
    pub fn product_sign_in_ended(&self, subject: &SubjectId, application: &ApplicationId) -> bool {
        self.ended_by(subject, application, |_| true)
    }

    /// As [`Self::product_sign_in_ended`], without what others linked whom a merge joined to them.
    pub(super) fn linked_there_themselves(
        &self,
        subject: &SubjectId,
        application: &ApplicationId,
    ) -> bool {
        self.ended_by(subject, application, |_| false)
    }

    fn ended_by(
        &self,
        subject: &SubjectId,
        application: &ApplicationId,
        counts: impl Fn(&MergeRecord) -> bool + Copy,
    ) -> bool {
        let counts = |merge: &MergeRecord| !merge.added_access_ended && counts(merge);
        // A merge names no account that had ended before it, so the people count too.
        let held = self
            .merged_people_by(subject, counts)
            .into_iter()
            .flat_map(|person| self.memberships_of(person))
            .filter(|held| &held.application == application)
            .map(|held| &held.membership_id)
            .collect();
        self.carried_memberships_by(held, counts)
            .into_iter()
            .filter_map(|id| self.memberships.get(id))
            .any(|held| {
                held.sign_in_ended_by_link
                    // What a merge made by mistake was never this person's.
                    && (held.claimed.is_some() || !self.opened_by_mistake(held))
            })
    }

    /// Whether a merge opened `held`, and its split gave what that carried to somebody else. Where
    /// the split left unclear whose it is, `held.subject` may be the one who linked it, whatever
    /// became of the account since.
    fn opened_by_mistake(&self, held: &MembershipRecord) -> bool {
        let id = &held.membership_id;
        held.state.is_terminal()
            && self
                .indexes
                .merges_of(id)
                .filter_map(|case| self.merges.get(case))
                .filter(|merge| merge.split_repaired_by.is_some())
                .any(|merge| {
                    merge.memberships.iter().any(|merged| {
                        matches!(
                            &merged.outcome,
                            MergeMembershipOutcome::SupersededWithSuccessor { successor_membership }
                                if successor_membership == id
                        ) && !merge.left_unclear.contains(&merged.origin_membership)
                    })
                })
    }

    /// Of `left_out`, the sign-ins that `merge` leaves out only because the other person linked
    /// an account in that application: the continuing person's own that no return closed.
    pub(super) fn left_out_only_by_link(
        &self,
        merge: &MergeAuthorization,
        left_out: &BTreeSet<BindingId>,
    ) -> BTreeSet<BindingId> {
        let people = [&merge.continuing, &merge.duplicate];
        left_out
            .iter()
            .filter(|id| {
                self.bindings.get(*id).is_some_and(|binding| {
                    self.memberships
                        .get(&binding.membership_id)
                        .is_some_and(|held| held.subject == merge.continuing)
                        && !people
                            .iter()
                            .any(|person| self.closed_by_return(person, &binding.key))
                })
            })
            .cloned()
            .collect()
    }

    /// The sign-ins that `split` gives back: a merge quarantined them only because somebody else
    /// had linked an account there, and with this split nobody did any more whom a merge joins
    /// to their person. For the adjudicators who decide it; the same before and after it.
    pub fn sign_ins_given_back(&self, split: &SplitAuthorization) -> BTreeSet<BindingId> {
        let Some(merge) = self.merges.get(&split.merge_case) else {
            return BTreeSet::new();
        };
        if let Some(repair) = &merge.split_repaired_by {
            return if repair == &split.case {
                merge.sign_ins_given_back.clone()
            } else {
                BTreeSet::new()
            };
        }
        self.free_of_links(split, |other| other.case != merge.case)
    }

    /// The memberships `split` assigns whose application's own sign-in stays ended, because a link
    /// ended it: the linked ones, and with an unclear assignment any that was either person's. For
    /// the adjudicators, because whoever signed in there before the link stays out for good; the
    /// same before and after the split.
    pub fn kept_closed_by_link(&self, split: &SplitAuthorization) -> BTreeSet<MembershipId> {
        let Some(merge) = self.merges.get(&split.merge_case) else {
            return BTreeSet::new();
        };
        if let Some(repair) = &merge.split_repaired_by {
            return if repair == &split.case {
                merge.kept_closed_by_link.clone()
            } else {
                BTreeSet::new()
            };
        }
        merge
            .memberships
            .iter()
            .filter(|merged| {
                self.is_marked(&merged.origin_membership)
                    || self.ended_by(&merged.origin_subject, &merged.application, |other| {
                        other.case != merge.case
                    })
                    || matches!(
                        split.assignments.get(&merged.origin_membership),
                        Some(SplitAssignment::Ambiguous)
                    ) && [&merge.continuing, &merge.duplicate]
                        .iter()
                        .any(|who| self.product_sign_in_ended(who, &merged.application))
            })
            .map(|merged| merged.origin_membership.clone())
            .collect()
    }

    /// The sign-ins that wait only for the end of a merge, on an account that nobody's link
    /// closes by the merges for which `counts` holds, and whose person `split` leaves clear.
    pub(super) fn free_of_links(
        &self,
        split: &SplitAuthorization,
        counts: impl Fn(&MergeRecord) -> bool + Copy,
    ) -> BTreeSet<BindingId> {
        let unclear = self
            .merges
            .get(&split.merge_case)
            .map(|merge| self.unclear_by(merge, split))
            .unwrap_or_default();
        // Order-insensitive: the result is a set.
        self.bindings
            .unordered_iter()
            .map(|(_, binding)| binding)
            .filter(|binding| binding.left_out_by_link)
            .filter(|binding| {
                self.memberships
                    .get(&binding.membership_id)
                    .is_some_and(|held| {
                        held.state.admits_attach_or_restore_binding()
                            && !matches!(
                                split.assignments.get(&held.membership_id),
                                Some(SplitAssignment::Ambiguous)
                            )
                            && !self.ended_by(&held.subject, &held.application, counts)
                            && self
                                .carried_memberships_by(vec![&held.membership_id], |merge| {
                                    !merge.added_access_ended && counts(merge)
                                })
                                .into_iter()
                                .all(|id| !unclear.contains(id))
                            && !self.closed_by_return(&held.subject, &binding.key)
                    })
            })
            .map(|binding| binding.binding_id.clone())
            .collect()
    }

    /// Every account that `split` leaves unclear, with what merges and splits made of it, where
    /// the application's own sign-in is ended for either person of `merge`.
    fn unclear_by(
        &self,
        merge: &MergeRecord,
        split: &SplitAuthorization,
    ) -> BTreeSet<MembershipId> {
        merge
            .memberships
            .iter()
            .filter(|merged| {
                matches!(
                    split.assignments.get(&merged.origin_membership),
                    Some(SplitAssignment::Ambiguous)
                ) && [&merge.continuing, &merge.duplicate]
                    .iter()
                    .any(|who| self.product_sign_in_ended(who, &merged.application))
            })
            .filter_map(|merged| match &merged.outcome {
                MergeMembershipOutcome::SupersededWithSuccessor {
                    successor_membership,
                } => Some(successor_membership),
                MergeMembershipOutcome::RemainedCurrent => Some(&merged.origin_membership),
                MergeMembershipOutcome::SupersededIntoExisting { .. } => None,
            })
            .flat_map(|id| self.made_of(id))
            .collect()
    }

    /// The end of `merge` leaves the mark of a link on every account that carried it: what the
    /// merge made of the linked one, whoever keeps it, and any other account that was either
    /// person's and of which `split` leaves unclear whose it is.
    pub(super) fn mark_carried(&mut self, merge: &MergeRecord, split: Option<&SplitAuthorization>) {
        let mut marked = split.map_or_else(BTreeSet::new, |split| self.unclear_by(merge, split));
        for merged in &merge.memberships {
            if let MergeMembershipOutcome::SupersededWithSuccessor {
                successor_membership,
            } = &merged.outcome
                && (self.product_sign_in_ended(&merged.origin_subject, &merged.application)
                    || self.is_marked(&merged.origin_membership))
            {
                // What a later merge made of it ends with this split.
                marked.insert(successor_membership.clone());
            }
        }
        for id in marked {
            if let Some(membership) = self.memberships.get_mut(&id) {
                membership.sign_in_ended_by_link = true;
            }
        }
    }

    /// Quarantine every working sign-in that [`Self::product_sign_in_ended`] now covers, until a
    /// split frees it. A split that was known and not repeated yet joined nobody; repeated, it
    /// may leave unclear an account that somebody else took in since.
    pub(super) fn hold_back_for_links(
        &mut self,
        cap: &RoleCapability,
    ) -> Result<(), IdentityError> {
        let held_back: Vec<_> = self
            .working_in_spite_of_a_link()
            .map(|binding| binding.binding_id.clone())
            .collect();
        for id in held_back {
            self.settle_binding(
                cap,
                &id,
                BindingTransition::Quarantine,
                "split-left-out-ended-sign-in",
            )?;
            if let Some(binding) = self.bindings.get_mut(&id) {
                binding.left_out_by_link = true;
            }
        }
        Ok(())
    }

    /// The sign-ins of an application that work although a link ended it for their person. One of
    /// an ended account opens nothing, and that account never comes back.
    fn working_in_spite_of_a_link(&self) -> impl Iterator<Item = &BindingRecord> {
        let any = self
            .memberships
            .unordered_iter()
            .any(|(_, membership)| membership.sign_in_ended_by_link);
        self.bindings
            .sorted_iter()
            .take_while(move |_| any)
            .map(|(_, binding)| binding)
            .filter(|binding| self.works_in_spite_of_a_link(binding))
    }

    fn works_in_spite_of_a_link(&self, binding: &BindingRecord) -> bool {
        binding.state == BindingState::Active
            && self
                .memberships
                .get(&binding.membership_id)
                .is_some_and(|membership| {
                    !membership.state.is_terminal()
                        && self
                            .require_product_sign_in(membership, &binding.key)
                            .is_err()
                })
    }

    pub(super) fn is_marked(&self, id: &MembershipId) -> bool {
        self.memberships
            .get(id)
            .is_some_and(|membership| membership.sign_in_ended_by_link)
    }

    /// `first`, and the memberships that merges opened for it and that splits gave back for it.
    fn made_of(&self, first: &MembershipId) -> BTreeSet<MembershipId> {
        let mut made = BTreeSet::new();
        let mut open = vec![first.clone()];
        while let Some(id) = open.pop() {
            let rows = self
                .indexes
                .merges_of(&id)
                .filter_map(|case| self.merges.get(case))
                .flat_map(|merge| &merge.memberships)
                .filter(|merged| merged.origin_membership == id);
            for merged in rows {
                let successor = match &merged.outcome {
                    MergeMembershipOutcome::SupersededWithSuccessor {
                        successor_membership,
                    } => Some(successor_membership),
                    _ => None,
                };
                let given_back = self
                    .memberships_of(&merged.origin_subject)
                    .filter(|held| held.creation_route == CreationRoute::GovernedMigration)
                    .filter(|held| {
                        held.predecessor
                            .as_ref()
                            .is_some_and(|before| before == &id || Some(before) == successor)
                    })
                    .map(|held| &held.membership_id);
                open.extend(
                    given_back
                        .chain(successor)
                        .filter(|next| !made.contains(*next))
                        .cloned(),
                );
            }
            made.insert(id);
        }
        made
    }

    /// Refuses a provider sign-in on `membership` where [`Self::product_sign_in_ended`].
    pub(super) fn require_product_sign_in(
        &self,
        membership: &MembershipRecord,
        key: &BindingKey,
    ) -> Result<(), IdentityError> {
        if matches!(key, BindingKey::ExternalPrincipal(_))
            && self.product_sign_in_ended(&membership.subject, &membership.application)
        {
            return Err(IdentityError::ProductSignInEnded {
                application: membership.application.to_string(),
            });
        }
        Ok(())
    }

    /// Confirm linking `account`, and nothing else, with a checked passkey use.
    pub fn step_up_to_link(
        &mut self,
        cap: SubjectCapability,
        used: &ratahq_passkey::PasskeyUse,
        account: &MembershipId,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        let mut cap = self.step_up_with_passkey(cap, used, StepUpAction::LinkAccount, now)?;
        if let StepUpProof::Fresh(step_up) = &mut cap.step_up {
            step_up.account = membership_ordinal(account);
        }
        Ok(cap)
    }

    /// Refuses `account` where `subject` has an account in that application already, linked or
    /// not: a person has one in each.
    pub fn check_no_account_there(
        &self,
        subject: &SubjectId,
        account: &MembershipRecord,
    ) -> Result<(), IdentityError> {
        if self
            .pair_reservations
            .contains_key(&pair_key(subject, &account.application))
        {
            return Err(IdentityError::AccountAlreadyHeld {
                application: account.application.to_string(),
            });
        }
        Ok(())
    }

    /// Whether the application may give itself a permission on `account`, or a wider one, as its
    /// person allowed it there. Not once they linked it: then only they give one.
    pub fn check_application_permits(
        &self,
        account: &MembershipRecord,
    ) -> Result<(), IdentityError> {
        if self.product_sign_in_ended(&account.subject, &account.application) {
            return Err(IdentityError::PermissionNeedsPerson);
        }
        Ok(())
    }

    /// Whether the session may link `account` now: signed in to RataHQ itself, confirmed for that
    /// account with a passkey that still works and that nobody asked to remove, by a person who has saved recovery codes. From
    /// then on the RataHQ account is the only way to this one, so its own way back must exist
    /// first.
    pub fn check_ready_to_link(
        &self,
        cap: &SubjectCapability,
        account: &MembershipId,
        now: u64,
    ) -> Result<(), IdentityError> {
        self.require_subject(cap, "claim-membership", &cap.subject)?;
        if !self.is_ratahq_core_session(cap) {
            return Err(IdentityError::SubjectCapabilityRefused {
                reason: "claiming requires a RataHQ-core OIDC session",
            });
        }
        self.require_step_up(cap, StepUpAction::LinkAccount)?;
        if let Some(step_up) = cap.step_up.recorded()
            && (step_up.account.is_none() || step_up.account != membership_ordinal(account))
        {
            return Err(IdentityError::SubjectStepUpRequired {
                action: StepUpAction::LinkAccount.as_token(),
            });
        }
        match (cap.step_up, cap.step_up.passkey()) {
            (_, Some(passkey)) => {
                let passkey = self.live_passkey(&cap.subject, passkey, now)?;
                Self::check_not_leaving(passkey, StepUpAction::LinkAccount)?;
            }
            #[cfg(any(test, feature = "test-support"))]
            (StepUpProof::TestSupport, None) => {}
            _ => {
                return Err(IdentityError::PasskeyRefused {
                    refusal: PasskeyRefusal::ConfirmWithPasskey,
                });
            }
        }
        if !self.has_saved_recovery_codes(&cap.subject) {
            return Err(IdentityError::LinkNeedsRecoveryCodes);
        }
        Ok(())
    }

    /// Whether the person has recovery codes that recover them whatever else they link or join:
    /// saved through a RataHQ-level sign-in, on an account that can still begin a recovery.
    pub fn has_saved_recovery_codes(&self, subject: &SubjectId) -> bool {
        self.memberships_of(subject)
            .filter(|held| !held.state.is_terminal() && held.state != MembershipState::Leaving)
            .filter_map(|held| self.recovery_codes.get(&held.membership_id))
            .any(|set| self.is_core_sign_in(set.added_through.as_ref()))
    }

    fn is_core_sign_in(&self, through: Option<&BindingId>) -> bool {
        through
            .and_then(|id| self.bindings.get(id))
            .and_then(|binding| binding.sign_in_route.as_ref())
            .is_some_and(|route| route.scope.is_ratahq_core())
    }

    /// Whether a confirmation made through the sign-in `through` of `membership` counts for the
    /// whole person: it was a RataHQ-level sign-in, or the person has no other account. Any
    /// other one counts for its own membership only, because an application vouches for nobody's
    /// accounts elsewhere.
    pub(super) fn confirms_for_person(
        &self,
        subject: &SubjectId,
        membership: &MembershipId,
        through: Option<&BindingId>,
    ) -> bool {
        self.is_core_sign_in(through)
            || !self
                .memberships_of(subject)
                .any(|held| held.state.is_pair_reserving() && &held.membership_id != membership)
    }

    /// Refuses a session whose confirmation does not count for its whole person.
    pub(super) fn require_confirms_for_person(
        &self,
        cap: &SubjectCapability,
        action: &'static str,
    ) -> Result<(), IdentityError> {
        if cap
            .membership()
            .is_some_and(|own| self.confirms_for_person(&cap.subject, own, cap.binding()))
        {
            Ok(())
        } else {
            Err(IdentityError::ConfirmsOneMembership { action })
        }
    }

    /// End for good what came through the application's own sign-in on `membership`: every
    /// provider sign-in in any state, the recovery codes and a recovery begun with them, and an
    /// outstanding invitation. Sessions, their confirmations and grants end with the membership
    /// epoch, which the caller advances. The application's own account name stays.
    pub(super) fn end_product_sign_in(
        &mut self,
        cap: &RoleCapability,
        membership: &MembershipId,
    ) -> Result<(), IdentityError> {
        let record = self.memberships.get_mut(membership).ok_or_else(|| {
            IdentityError::UnknownMembership {
                membership: membership.to_string(),
            }
        })?;
        record.sign_in_ended_by_link = true;
        let subject = record.subject.clone();
        let sign_ins: Vec<_> = self
            .provider_bindings_of(membership)
            .map(|binding| (binding.binding_id.clone(), binding.state, binding.fenced_by))
            .collect();
        for (id, state, fence) in sign_ins {
            if next_binding_state(state, BindingTransition::Revoke).is_some() {
                self.settle_binding(cap, &id, BindingTransition::Revoke, "link-ended-sign-in")?;
            } else if fence == Some(BindingFence::Departure) {
                self.end_departure_sign_in(cap, &id, BindingFence::Link)?;
            }
        }
        if self.recovery_codes.contains_key(membership) {
            self.remove_recovery_codes(membership);
            self.append(
                cap,
                IdentityEventKind::RecoveryCodesRevoked,
                EventRefs {
                    subject: Some(subject),
                    membership: Some(membership.clone()),
                    ..EventRefs::default()
                },
                "link-ended-codes",
                DependencyFence::NONE,
            )?;
        }
        self.withdraw_invitations(
            cap,
            &BTreeSet::from([membership.clone()]),
            "link-withdrew-invitation",
        )
    }

    /// End the application's own sign-in on each of `memberships` of a copy from before their
    /// people linked them, as the links did. Only that is replayed: who holds a membership is not
    /// decided here, so the person links it again. Nothing where it already ended.
    ///
    /// All of them together, and the register is checked once at the end: one that was merged into
    /// a linked account ends the application for the same person as that account, whose sign-in
    /// works until its own turn.
    ///
    /// A merge that was undone before the link may still stand on the copy. Its listed split is
    /// settled first ([`Self::settle_listed_split`]): then it joins nobody any more, and what it
    /// made of the linked account ends like that one. The other way round is refused.
    pub fn end_listed_links(
        &mut self,
        cap: &RoleCapability,
        memberships: &BTreeSet<MembershipId>,
    ) -> Result<(), IdentityError> {
        require_capability(
            cap,
            &[IdentityActorRole::ConstitutionalPolicyAuthority],
            "listed-link",
        )?;
        self.preflighted(|register| {
            register.transact(|working| {
                for membership in memberships {
                    let record = working.memberships.get(membership).ok_or_else(|| {
                        IdentityError::UnknownMembership {
                            membership: membership.to_string(),
                        }
                    })?;
                    if record.sign_in_ended_by_link {
                        continue;
                    }
                    for id in working.made_of(membership) {
                        let Some(subject) =
                            working.memberships.get(&id).map(|row| row.subject.clone())
                        else {
                            continue;
                        };
                        working.end_recovery_through(cap, &subject, &id, "listed-link")?;
                        working.end_product_sign_in(cap, &id)?;
                        working.advance_epochs(cap, &id, "listed-link")?;
                    }
                }
                working.check_linked_sign_ins()
            })
        })
    }

    /// Test support: the session as confirmed for a link, without a passkey. Recovery codes are
    /// saved first where the person has none.
    #[cfg(any(test, feature = "test-support"))]
    pub fn test_confirmed_to_link(
        &mut self,
        mut cap: SubjectCapability,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        cap.step_up = StepUpProof::TestSupport;
        if !self.has_saved_recovery_codes(&cap.subject) {
            // The codes differ between people.
            let own: [u8; 32] = <sha2::Sha256 as sha2::Digest>::digest(cap.subject.as_str()).into();
            let codes = crate::recovery::RecoveryCodeMaterial::from_csprng_bytes(
                (0..10_u8)
                    .map(|index| {
                        let mut code = own;
                        code[0] = index;
                        code
                    })
                    .collect(),
            )
            .ok_or(IdentityError::LinkNeedsRecoveryCodes)?;
            self.enroll_recovery_codes(&cap, &codes, now)?;
        }
        Ok(cap)
    }

    /// Every membership its person linked. One where only the end of the application's sign-in was
    /// replayed is none.
    pub fn linked_memberships(&self) -> impl Iterator<Item = &MembershipRecord> {
        self.memberships
            .sorted_iter()
            .map(|(_, membership)| membership)
            .filter(|membership| membership.claimed.is_some())
    }

    /// A claimed membership was linked, and where a person linked one, no sign-in of the
    /// application works for them.
    pub(super) fn check_linked_sign_ins(&self) -> Result<(), IdentityError> {
        for (_, membership) in self.memberships.sorted_iter() {
            check_recorded_as_linked(membership)?;
        }
        match self.working_in_spite_of_a_link().next() {
            Some(binding) => Err(works_although_linked(binding)),
            None => Ok(()),
        }
    }

    /// As [`Self::check_linked_sign_ins`], for the accounts of one person.
    pub(super) fn check_linked_sign_ins_of(
        &self,
        subject: &SubjectId,
    ) -> Result<(), IdentityError> {
        for membership in self.memberships_of(subject) {
            check_recorded_as_linked(membership)?;
            if let Some(binding) = self
                .provider_bindings_of(&membership.membership_id)
                .find(|binding| self.works_in_spite_of_a_link(binding))
            {
                return Err(works_although_linked(binding));
            }
        }
        Ok(())
    }
}

fn check_recorded_as_linked(membership: &MembershipRecord) -> Result<(), IdentityError> {
    if membership.claimed.is_some() && !membership.sign_in_ended_by_link {
        return Err(IdentityError::RestoreInvariantViolated {
            detail: format!(
                "membership {} is claimed and not recorded as linked",
                membership.membership_id
            ),
        });
    }
    Ok(())
}

fn works_although_linked(binding: &BindingRecord) -> IdentityError {
    IdentityError::RestoreInvariantViolated {
        detail: format!(
            "sign-in {} works on an account that was linked",
            binding.binding_id
        ),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::{super::test_support::*, *};
    use crate::{passkey::PasskeyRefusal, subject::StepUp};

    /// RataHQ itself in these tests; [`APP_A`] is a product.
    const CORE: &str = APP_B;
    const NOW: u64 = tokens::NOW;
    const LATER: u64 = NOW + crate::recovery::RECOVERY_QUARANTINE_SECONDS;

    /// Alice has a RataHQ account; the product declared a membership, which somebody uses
    /// through the product's own sign-in `sub-declared`.
    fn before_link() -> (RegisterHarness, MembershipId) {
        let mut register = register();
        with_core_and_application_route(&mut register, CORE);
        with_route(&mut register, APP_A);
        let login = core_login(&register, CORE, "sub-alice");
        sign_up(&mut register, "alice", login);
        let declared = unclaimed(&mut register);
        register
            .issue_invitation(&provisioner(), &declared, &secret(1), NOW)
            .unwrap();
        register
            .redeem_with(&secret(1).expose_once(), APP_A, "sub-declared", NOW)
            .unwrap();
        (register, declared)
    }

    fn alice(register: &IdentityRegister) -> VerifiedProviderLogin {
        core_login(register, CORE, "sub-alice")
    }

    fn accept(
        register: &mut RegisterHarness,
        cap: &SubjectCapability,
        target: &MembershipId,
    ) -> Result<MembershipRecord, IdentityError> {
        register.claim_unclaimed_membership(cap, target, "ceremony-1", NOW)
    }

    fn linked() -> (RegisterHarness, MembershipId) {
        let (mut register, declared) = before_link();
        let cap = ready_to_link(&mut register, alice, &declared);
        accept(&mut register, &cap, &declared).unwrap();
        (register, declared)
    }

    /// The session a sign-in of the product gives.
    fn product_session(
        register: &IdentityRegister,
        sub: &str,
    ) -> Result<SubjectCapability, IdentityError> {
        register.login_session_capability(fresh_login(register, APP_A, sub), NOW)
    }

    fn product_step_up(
        register: &IdentityRegister,
        sub: &str,
        action: StepUpAction,
    ) -> SubjectCapability {
        let cap = product_session(register, sub).unwrap();
        let again = fresh_login(register, APP_A, sub);
        register
            .step_up(cap, again, action, STEP_UP_STARTED, NOW)
            .unwrap()
    }

    fn enrol(register: &mut RegisterHarness, cap: &SubjectCapability, seed: u8) -> Vec<String> {
        let material = codes(seed);
        register.enroll_recovery_codes(cap, &material, NOW).unwrap();
        material.expose_once()
    }

    fn sign_in_of(register: &IdentityRegister, sub: &str) -> BindingRecord {
        let principal = fresh_login(register, APP_A, sub).principal;
        let key = BindingKey::ExternalPrincipal(principal).canonical();
        let last = register.indexes.bindings_with_key(&key).max().unwrap();
        register.binding(last).unwrap().clone()
    }

    fn merge_people(
        register: &mut RegisterHarness,
        continuing: &str,
        duplicate: &str,
        rebind: &[BindingId],
    ) {
        merge_as(register, "case-merge", continuing, duplicate, rebind);
    }

    fn merge_as(
        register: &mut RegisterHarness,
        name: &str,
        continuing: &str,
        duplicate: &str,
        rebind: &[BindingId],
    ) {
        register
            .open_resolution_case(
                &adjudicator(),
                &subject(duplicate),
                case(name),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            )
            .unwrap();
        register
            .merge_persons(
                &adjudicator(),
                MergeAuthorization {
                    case: case(name),
                    continuing: subject(continuing),
                    duplicate: subject(duplicate),
                    rebind: rebind.iter().cloned().collect(),
                },
            )
            .unwrap();
    }

    fn split_again(register: &mut RegisterHarness) {
        split_as(register, "case-merge", &[]);
    }

    /// The split of the merge `name` that says for each account whose it is, except `ambiguous`.
    fn split_of(
        register: &IdentityRegister,
        name: &str,
        ambiguous: &[MembershipId],
    ) -> SplitAuthorization {
        let assignments = register
            .merge_record(&case(name))
            .unwrap()
            .memberships
            .iter()
            .map(|merged| {
                let subject = merged.origin_subject.clone();
                let assignment = match merged.outcome {
                    _ if ambiguous.contains(&merged.origin_membership) => {
                        SplitAssignment::Ambiguous
                    }
                    MergeMembershipOutcome::RemainedCurrent => {
                        SplitAssignment::RemainsWith { subject }
                    }
                    _ => SplitAssignment::AssignTo { subject },
                };
                (merged.origin_membership.clone(), assignment)
            })
            .collect();
        SplitAuthorization {
            case: case(&format!("split-{name}")),
            merge_case: case(name),
            assignments,
        }
    }

    fn split_as(register: &mut RegisterHarness, name: &str, ambiguous: &[MembershipId]) {
        let split = split_of(register, name, ambiguous);
        let listed = register
            .merge_record(&case(name))
            .unwrap()
            .rebound_access_ended;
        register
            .split_merge_at(
                &adjudicator(),
                split,
                NOW,
                listed.then(SplitDepartureEvidence::default).as_ref(),
                &BTreeMap::new(),
            )
            .unwrap();
        register.register = rows_roundtrip(register);
    }

    /// The account `who` holds at the product, made usable where a merge or a split opened it.
    fn account_of(register: &mut RegisterHarness, who: &str) -> MembershipId {
        let account = register
            .pair_reserving_membership(&subject(who), &application(APP_A))
            .unwrap()
            .clone();
        // Somebody whom a split restored has no control yet, so nothing of theirs is activated.
        let controlled = register.person(&subject(who)).unwrap().control.is_current();
        if account.state == MembershipState::Provisional && controlled {
            register
                .transition_membership(
                    &provisioner(),
                    &account.membership_id,
                    MembershipTransition::Activate,
                    "provisioning-activated",
                )
                .unwrap();
        }
        account.membership_id
    }

    /// Alice linked an account and has no passkey, so that a merge can take her in.
    fn linked_without_passkey() -> (RegisterHarness, MembershipId) {
        let (mut register, declared) = before_link();
        let cap = register
            .login_session_capability(alice(&register), NOW)
            .unwrap();
        let cap = confirmed_to_link(&mut register, cap);
        accept(&mut register, &cap, &declared).unwrap();
        (register, declared)
    }

    /// `who` signs up at RataHQ only.
    fn at_ratahq(register: &mut RegisterHarness, who: &str) {
        let login = core_login(register, CORE, &format!("sub-{who}-core"));
        sign_up(register, who, login);
    }

    /// The person of [`declared_too`].
    const OTHER: &str = "enr-1123456789abcdef0123456789abcdef";

    /// Another account the product declared, whose person nobody knows yet.
    fn declared_too(register: &mut RegisterHarness) -> MembershipId {
        let theirs = test_bootstrap().grant_enrolment(
            tenant_one(),
            application(APP_A),
            crate::domain::ActorRef::new(TEST_ACTOR_REF).unwrap(),
            crate::capability::EnrolmentOrigin::Workload,
        );
        register
            .enrol_application_account(
                &theirs,
                ApplicationUserId::new("other-user").unwrap(),
                subject(OTHER),
                epoch("epoch-other"),
            )
            .unwrap()
            .membership
            .unwrap()
    }

    /// The product's own sign-in cannot come to `membership` by any command.
    fn stays_closed(register: &mut RegisterHarness, membership: &MembershipId) {
        let before = register.clone();
        assert!(
            register
                .issue_invitation(&provisioner(), membership, &secret(41), NOW)
                .is_err()
        );
        let login = fresh_login(register, APP_A, "sub-stranger");
        let refused = register.test_let_in_by_invitation(membership, login).err();
        // Somebody a split restored has no control yet, which refuses first.
        assert!(
            refused == Some(ended())
                || matches!(refused, Some(IdentityError::ControlNotCurrent { .. })),
            "{refused:?}"
        );
        let row = register.membership(membership).unwrap();
        assert!(register.product_sign_in_ended(&row.subject, &row.application));
        assert_whole_state_eq(register, &before);
        // One that was already on its way.
        let mut late = register.register.clone();
        outstanding_invitation(&mut late, membership, 42);
        let login = fresh_login(&late, APP_A, "sub-stranger");
        assert!(
            late.redeem_invitation(&secret(42).expose_once(), login, NOW)
                .is_err()
        );
    }

    #[test]
    fn nobody_links_an_account_that_carries_a_linked_one() {
        let refuses_dana = |register: &mut RegisterHarness, target: &MembershipId| {
            assert_eq!(
                register.membership(target).unwrap().state,
                MembershipState::Active
            );
            assert_ne!(
                register.membership_claim_state(target),
                Some(crate::domain::MembershipClaimState::Unclaimed)
            );
            let cap = register
                .login_session_capability(core_login(register, CORE, "sub-dana-core"), NOW)
                .unwrap();
            let cap = confirmed_to_link(register, cap);
            let before = register.clone();
            assert_eq!(
                accept(register, &cap, target).err(),
                Some(IdentityError::SubjectCapabilityRefused {
                    reason: "target membership is not unclaimed"
                })
            );
            assert_whole_state_eq(register, &before);
        };
        // The person merged away had linked it. The one who continues had an account the product
        // declared, or none.
        for existing in [false, true] {
            let (mut register, declared) = linked_without_passkey();
            at_ratahq(&mut register, "dana");
            let continues = if existing {
                declared_too(&mut register);
                OTHER
            } else {
                at_ratahq(&mut register, "carol");
                "carol"
            };
            merge_people(&mut register, continues, "alice", &[]);
            let carries = account_of(&mut register, continues);
            assert_ne!(carries, declared);
            refuses_dana(&mut register, &carries);
            if !existing {
                // Nor once the merge is undone and nobody could say whose it is.
                split_as(&mut register, "case-merge", std::slice::from_ref(&declared));
                register
                    .transition_membership(
                        &adjudicator(),
                        &carries,
                        MembershipTransition::Reactivate,
                        "settled",
                    )
                    .unwrap();
                refuses_dana(&mut register, &carries);
            }
        }
        // Nor one that took in an account of which nobody could say whether it was linked.
        let (mut register, _) = linked_without_passkey();
        for who in ["dana", "carol"] {
            at_ratahq(&mut register, who);
        }
        let (own, _) = register
            .join_existing("carol", APP_A, "user-carol")
            .unwrap();
        merge_people(&mut register, "carol", "alice", &[]);
        split_as(&mut register, "case-merge", std::slice::from_ref(&own));
        let takes_in = declared_too(&mut register);
        merge_as(&mut register, "case-second", OTHER, "carol", &[]);
        refuses_dana(&mut register, &takes_in);
        // The person who continues had linked it.
        let (mut register, declared) = linked();
        at_ratahq(&mut register, "dana");
        declared_too(&mut register);
        merge_people(&mut register, "alice", OTHER, &[]);
        assert_eq!(account_of(&mut register, "alice"), declared);
        refuses_dana(&mut register, &declared);
    }

    #[test]
    fn a_split_marks_every_account_that_carried_a_linked_one() {
        for ambiguous in [true, false] {
            let (mut register, declared) = linked_without_passkey();
            at_ratahq(&mut register, "carol");
            merge_people(&mut register, "carol", "alice", &[]);
            let carried = account_of(&mut register, "carol");
            let unclear = if ambiguous {
                vec![declared.clone()]
            } else {
                Vec::new()
            };
            // The adjudicators see which accounts stay closed, before they decide and afterwards.
            let split = split_of(&register, "case-merge", &unclear);
            let closed = BTreeSet::from([declared.clone()]);
            assert_eq!(register.kept_closed_by_link(&split), closed);
            split_as(&mut register, "case-merge", &unclear);
            assert_eq!(register.kept_closed_by_link(&split), closed);
            let marked = |register: &IdentityRegister, id: &MembershipId| {
                register.membership(id).unwrap().sign_in_ended_by_link()
            };
            assert!(marked(&register, &carried));
            let holder = if ambiguous {
                register
                    .transition_membership(
                        &adjudicator(),
                        &carried,
                        MembershipTransition::Reactivate,
                        "settled",
                    )
                    .unwrap();
                carried.clone()
            } else {
                // Carol keeps nothing of it, so nothing is ended for her.
                assert!(!register.product_sign_in_ended(&subject("carol"), &application(APP_A)));
                account_of(&mut register, "alice")
            };
            assert!(marked(&register, &holder));
            stays_closed(&mut register, &holder);
        }
    }

    #[test]
    fn a_mark_follows_through_two_merges_that_are_undone() {
        let (mut register, declared) = linked_without_passkey();
        at_ratahq(&mut register, "carol");
        at_ratahq(&mut register, "zed");
        merge_as(&mut register, "case-first", "carol", "alice", &[]);
        let first = account_of(&mut register, "carol");
        merge_as(&mut register, "case-second", "zed", "carol", &[]);
        let second = account_of(&mut register, "zed");
        split_as(&mut register, "case-first", std::slice::from_ref(&declared));
        register
            .transition_membership(
                &adjudicator(),
                &second,
                MembershipTransition::Reactivate,
                "settled",
            )
            .unwrap();
        stays_closed(&mut register, &second);
        assert!(register.product_sign_in_ended(&subject("zed"), &application(APP_A)));
        split_as(&mut register, "case-second", &[]);
        let last = account_of(&mut register, "carol");
        assert!(![first, second].contains(&last));
        stays_closed(&mut register, &last);
        assert!(!register.product_sign_in_ended(&subject("zed"), &application(APP_A)));
    }

    fn restore_sign_in(
        register: &mut RegisterHarness,
        binding: &BindingId,
    ) -> Result<(), IdentityError> {
        register.transition_binding(
            &adjudicator(),
            binding,
            BindingTransition::Restore,
            "sign-in-restored",
        )
    }

    fn ended() -> IdentityError {
        IdentityError::ProductSignInEnded {
            application: APP_A.to_owned(),
        }
    }

    fn one_membership_only(action: &'static str) -> IdentityError {
        IdentityError::ConfirmsOneMembership { action }
    }

    #[test]
    fn linking_ends_everything_that_came_through_the_product() {
        let (mut register, declared) = before_link();
        let cap = product_step_up(&register, "sub-declared", StepUpAction::Link);
        let holder = cap.subject().clone();
        let second = fresh_login(&register, APP_A, "sub-second");
        register
            .link_binding_from_login(&cap, &holder, second, NOW)
            .unwrap();
        // One an adjudicator holds back must not wait to be restored either.
        let third = let_in_by_invitation(&mut register, &declared, APP_A, "sub-third");
        register
            .transition_binding(
                &adjudicator(),
                &third,
                BindingTransition::Quarantine,
                "disputed",
            )
            .unwrap();
        outstanding_invitation(&mut register, &declared, 7);
        let enrols = product_step_up(&register, "sub-declared", StepUpAction::RecoveryCodes);
        let shown = enrol(&mut register, &enrols, 21);
        let session = register
            .session_anchor(&product_session(&register, "sub-second").unwrap())
            .unwrap();
        let confirmation = register.session_anchor(&enrols).unwrap();
        let before = register.membership(&declared).unwrap().clone();

        let cap = ready_to_link(&mut register, alice, &declared);
        accept(&mut register, &cap, &declared).unwrap();

        for restarted in [false, true] {
            if restarted {
                register.register = rows_roundtrip(&register);
            }
            for sub in ["sub-declared", "sub-second", "sub-third"] {
                assert_eq!(sign_in_of(&register, sub).state, BindingState::Revoked);
                assert!(product_session(&register, sub).is_err());
            }
            assert!(register.capability_from_anchor(&session).is_err());
            assert!(
                register
                    .stepped_up_capability_from_anchor(
                        &confirmation,
                        StepUpAction::RecoveryCodes,
                        NOW
                    )
                    .is_err()
            );
            assert_eq!(
                register.begin_recovery_with_code(&shown[0], NOW).err(),
                Some(recovery_refused())
            );
            assert!(!invited_to(&register, &declared));
            assert!(
                register
                    .redeem_with(&secret(7).expose_once(), APP_A, "sub-new", NOW)
                    .is_err()
            );
            let after = register.membership(&declared).unwrap();
            assert_eq!(after.handle, before.handle);
            assert_eq!(after.state, MembershipState::Active);
            assert_eq!(after.subject, subject("alice"));
            // The workload goes on: the application's own account name still leads here.
            assert!(
                register
                    .live_bindings_of(&declared)
                    .iter()
                    .filter_map(|id| register.binding(id))
                    .any(crate::account_return::is_account_name)
            );
            // RataHQ's own sign-in is untouched.
            assert!(
                register
                    .login_session_capability(alice(&register), NOW)
                    .is_ok()
            );
        }
    }

    #[test]
    fn an_account_linked_before_anybody_signed_in_to_it_takes_no_first_sign_in() {
        let mut register = register();
        with_core_and_application_route(&mut register, CORE);
        with_route(&mut register, APP_A);
        let login = core_login(&register, CORE, "sub-alice");
        sign_up(&mut register, "alice", login);
        let declared = unclaimed(&mut register);
        let row = register.membership(&declared).unwrap().clone();
        assert!(register.awaits_first_sign_in(&row));
        let cap = ready_to_link(&mut register, alice, &declared);
        accept(&mut register, &cap, &declared).unwrap();

        let row = register.membership(&declared).unwrap().clone();
        assert!(!register.awaits_first_sign_in(&row));
        assert!(
            register
                .issue_invitation(&provisioner(), &declared, &secret(1), NOW)
                .is_err()
        );
    }

    #[test]
    fn no_later_invitation_or_link_opens_a_linked_account() {
        let (mut register, declared) = linked();
        assert!(register.product_sign_in_ended(&subject("alice"), &application(APP_A)));
        let row = register.membership(&declared).unwrap().clone();
        assert!(!register.awaits_first_sign_in(&row));
        outstanding_invitation(&mut register, &declared, 8);
        let before = register.clone();
        assert!(
            register
                .issue_invitation(&provisioner(), &declared, &secret(9), NOW)
                .is_err()
        );
        assert!(
            register
                .redeem_with(&secret(8).expose_once(), APP_A, "sub-new", NOW)
                .is_err()
        );
        let login = fresh_login(&register, APP_A, "sub-new");
        assert_eq!(
            register.test_let_in_by_invitation(&declared, login).err(),
            Some(ended())
        );
        let cap = register.cap_for(
            &subject("alice"),
            Some(&application(APP_A)),
            SubjectSessionClass::Ordinary,
        );
        let login = fresh_login(&register, APP_A, "sub-new");
        let principal = AuthenticatedPrincipal::from_provider_login(
            login.principal.clone(),
            application(APP_A),
            login.authenticated_at,
            login.sign_in_route.clone(),
        );
        // Each command that could write one refuses by itself, whatever ran before it.
        assert_eq!(
            register
                .link_target(&cap, &subject("alice"), &application(APP_A), &principal)
                .err(),
            Some(ended())
        );
        let mut working = register.register.clone();
        assert_eq!(
            working
                .attach_binding(
                    &provisioner(),
                    &declared,
                    BindingKey::ExternalPrincipal(login.principal.clone()),
                    Some(login.sign_in_route.clone()),
                    ProofClass::ProviderAssertion,
                    BindingCause::Link,
                    BindingState::Active,
                )
                .err(),
            Some(ended())
        );
        assert_eq!(
            register
                .link_binding_from_login(&cap, &subject("alice"), login, NOW)
                .err(),
            Some(ended())
        );
        assert_whole_state_eq(&register, &before);
    }

    #[test]
    fn linking_needs_a_passkey_and_saved_codes_and_a_refusal_changes_nothing() {
        let (mut register, declared) = before_link();
        let cap = |register: &IdentityRegister, passkey| {
            let mut cap = register
                .login_session_capability(alice(register), NOW)
                .unwrap();
            cap.step_up = StepUpProof::Fresh(StepUp {
                action: StepUpAction::LinkAccount,
                authenticated_at: NOW,
                passkey,
                account: membership_ordinal(&declared),
            });
            cap
        };
        let needs_passkey = IdentityError::PasskeyRefused {
            refusal: PasskeyRefusal::ConfirmWithPasskey,
        };
        let refuses =
            |register: &mut RegisterHarness, cap: &SubjectCapability, error: &IdentityError| {
                let before = register.clone();
                assert_eq!(accept(register, cap, &declared).as_ref().err(), Some(error));
                assert_eq!(
                    register
                        .check_ready_to_link(cap, &declared, NOW)
                        .as_ref()
                        .err(),
                    Some(error)
                );
                assert_whole_state_eq(register, &before);
                assert_eq!(stored_rows(register), stored_rows(&before));
            };

        // Nothing at all, then a sign-in alone.
        let plain = register
            .login_session_capability(alice(&register), NOW)
            .unwrap();
        refuses(&mut register, &plain, &step_up_required("link-account"));
        let signed_in = cap(&register, None);
        refuses(&mut register, &signed_in, &needs_passkey);

        let ready = ready_to_link(&mut register, alice, &declared);
        let passkey = ready.step_up.passkey();
        let own = ready.membership().unwrap().clone();
        // A confirmation of something else: adding a sign-in, or another account or none.
        for (action, account) in [
            (StepUpAction::Link, None),
            (StepUpAction::Link, membership_ordinal(&declared)),
            (StepUpAction::LinkAccount, membership_ordinal(&own)),
            (StepUpAction::LinkAccount, None),
        ] {
            let mut other = cap(&register, passkey);
            other.step_up = StepUpProof::Fresh(StepUp {
                action,
                authenticated_at: NOW,
                passkey,
                account,
            });
            refuses(&mut register, &other, &step_up_required("link-account"));
        }
        // Nor does this one add a sign-in, and no other account can be written into it.
        let second = core_login(&register, CORE, "sub-alice-second");
        assert_eq!(
            register
                .link_binding_from_login(&ready, &subject("alice"), second, NOW)
                .err(),
            Some(step_up_required("link"))
        );
        let mut anchor = register.session_anchor(&ready).unwrap();
        let confirms = |register: &IdentityRegister, anchor: &SubjectSessionAnchor| {
            register
                .stepped_up_capability_from_anchor(anchor, StepUpAction::LinkAccount, NOW)
                .is_ok()
        };
        assert!(confirms(&register, &anchor));
        anchor.step_up = anchor.step_up.map(|step_up| StepUp {
            account: membership_ordinal(&own),
            ..step_up
        });
        assert!(!confirms(&register, &anchor));
        // A passkey that is gone.
        let gone = cap(&register, Some(99));
        refuses(
            &mut register,
            &gone,
            &IdentityError::PasskeyRefused {
                refusal: PasskeyRefusal::NotFound,
            },
        );
        // No saved codes: none, or only some that do not count for the whole person.
        let saved = register.recovery_codes.get(&own).unwrap().clone();
        register.remove_recovery_codes(&own);
        refuses(
            &mut register,
            &ready,
            &IdentityError::LinkNeedsRecoveryCodes,
        );
        let mut unrecorded = saved.clone();
        unrecorded.added_through = None;
        register.install_recovery_codes(unrecorded);
        refuses(
            &mut register,
            &ready,
            &IdentityError::LinkNeedsRecoveryCodes,
        );
        register.install_recovery_codes(saved);
        accept(&mut register, &ready, &declared).unwrap();
    }

    #[test]
    fn nobody_links_a_second_account_of_one_application() {
        let (mut register, _) = linked();
        let second = declared_too(&mut register);
        let cap = ready_to_link(&mut register, alice, &second);
        let held = IdentityError::AccountAlreadyHeld {
            application: APP_A.to_owned(),
        };
        let before = register.clone();
        assert_eq!(accept(&mut register, &cap, &second), Err(held));
        assert_whole_state_eq(&register, &before);
    }

    #[test]
    fn an_application_permits_itself_nothing_on_a_linked_account() {
        let permits = |register: &IdentityRegister, id: &MembershipId| {
            register.check_application_permits(register.membership(id).unwrap())
        };
        let (register, declared) = before_link();
        assert_eq!(permits(&register, &declared), Ok(()));
        let (register, declared) = linked();
        assert_eq!(
            permits(&register, &declared),
            Err(IdentityError::PermissionNeedsPerson)
        );
        // Nor on what a merge made of it, however that ends.
        let (mut register, declared) = linked_without_passkey();
        at_ratahq(&mut register, "carol");
        merge_people(&mut register, "carol", "alice", &[]);
        let carries = account_of(&mut register, "carol");
        assert!(permits(&register, &carries).is_err());
        split_as(&mut register, "case-merge", std::slice::from_ref(&declared));
        assert!(permits(&register, &carries).is_err());
    }

    #[test]
    fn a_ratahq_account_is_not_linked() {
        let (mut register, _) = before_link();
        let theirs = test_bootstrap().grant_enrolment(
            tenant_one(),
            application(CORE),
            crate::domain::ActorRef::new(TEST_ACTOR_REF).unwrap(),
            crate::capability::EnrolmentOrigin::Workload,
        );
        let account = register
            .enrol_application_account(
                &theirs,
                ApplicationUserId::new("other-user").unwrap(),
                subject("enr-1123456789abcdef0123456789abcdef"),
                epoch("epoch-other"),
            )
            .unwrap()
            .membership
            .unwrap();
        // Alice has left her own account name free: the pair is what would refuse her.
        let cap = ready_to_link(&mut register, alice, &account);
        let before = register.clone();
        assert_eq!(
            accept(&mut register, &cap, &account).err(),
            Some(IdentityError::SubjectCapabilityRefused {
                reason: "a RataHQ account is not linked"
            })
        );
        assert_whole_state_eq(&register, &before);
    }

    #[test]
    fn a_merge_and_its_split_bring_no_ended_sign_in_back() {
        // The linked person continues.
        let (mut register, _) = linked();
        login_settled(&mut register, "alias", "sub-alias");
        let theirs = sign_in_of(&register, "sub-alias").binding_id;
        merge_people(
            &mut register,
            "alice",
            "alias",
            std::slice::from_ref(&theirs),
        );
        register.register = rows_roundtrip(&register);
        assert!(product_session(&register, "sub-alias").is_err());
        assert_eq!(
            sign_in_of(&register, "sub-alias").state,
            BindingState::Quarantined
        );
        split_again(&mut register);
        register.register = rows_roundtrip(&register);
        assert!(product_session(&register, "sub-declared").is_err());
        assert!(register.product_sign_in_ended(&subject("alice"), &application(APP_A)));
        // Alias never linked anything.
        assert!(!register.product_sign_in_ended(&subject("alias"), &application(APP_A)));

        // The linked person is the duplicate; a recovery took their passkey, or no merge runs.
        let (mut register, declared) = linked();
        let cap = register
            .login_session_capability(alice(&register), NOW)
            .unwrap();
        let mut cap = cap;
        cap.step_up = StepUpProof::TestSupport;
        let shown = enrol(&mut register, &cap, 33);
        register.begin_recovery_with_code(&shown[0], NOW).unwrap();
        register
            .complete_recovery(&adjudicator(), &subject("alice"), LATER)
            .unwrap();
        login_settled(&mut register, "carol", "sub-carol");
        assert!(product_session(&register, "sub-carol").is_ok());
        let authorization = MergeAuthorization {
            case: case("case-merge"),
            continuing: subject("carol"),
            duplicate: subject("alice"),
            rebind: BTreeSet::new(),
        };
        let theirs = sign_in_of(&register, "sub-carol").binding_id;
        // The adjudicators see it before they decide.
        assert_eq!(
            register.sign_ins_left_out(&authorization),
            BTreeSet::from([theirs.clone()])
        );
        merge_people(&mut register, "carol", "alice", &[]);
        register.register = rows_roundtrip(&register);
        assert!(register.product_sign_in_ended(&subject("carol"), &application(APP_A)));
        assert!(product_session(&register, "sub-carol").is_err());
        let before = register.clone();
        assert_eq!(restore_sign_in(&mut register, &theirs).err(), Some(ended()));
        assert_whole_state_eq(&register, &before);
        split_again(&mut register);
        // Carol linked nothing, so her own sign-in is back.
        assert!(!register.product_sign_in_ended(&subject("carol"), &application(APP_A)));
        assert!(product_session(&register, "sub-carol").is_ok());
        assert!(product_session(&register, "sub-declared").is_err());
        assert!(register.product_sign_in_ended(&subject("alice"), &application(APP_A)));
        assert_eq!(
            register.membership(&declared).unwrap().subject,
            subject("alice")
        );
    }

    #[test]
    fn a_linked_account_that_ended_before_a_merge_still_counts() {
        // Without a passkey, because a merge takes nobody in who has one.
        let (mut register, declared) = before_link();
        let cap = register
            .login_session_capability(alice(&register), NOW)
            .unwrap();
        let cap = confirmed_to_link(&mut register, cap);
        accept(&mut register, &cap, &declared).unwrap();
        register
            .transition_membership(
                &adjudicator(),
                &declared,
                MembershipTransition::Supersede,
                "x",
            )
            .unwrap();
        login_settled(&mut register, "carol", "sub-carol");
        let theirs = sign_in_of(&register, "sub-carol").binding_id;
        // A merge names no ended account, so only the people lead back to this one.
        merge_people(&mut register, "carol", "alice", &[]);
        register.register = rows_roundtrip(&register);
        assert!(register.product_sign_in_ended(&subject("carol"), &application(APP_A)));
        assert_eq!(restore_sign_in(&mut register, &theirs).err(), Some(ended()));
        assert!(product_session(&register, "sub-carol").is_err());
        split_again(&mut register);
        assert!(!register.product_sign_in_ended(&subject("carol"), &application(APP_A)));
    }

    #[test]
    fn neither_a_compromise_nor_leaving_and_joining_again_brings_it_back() {
        let (mut register, _) = linked();
        let old = sign_in_of(&register, "sub-declared").binding_id;
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        assert!(restore_sign_in(&mut register, &old).is_err());
        assert!(product_session(&register, "sub-declared").is_err());

        let (mut register, declared) = linked();
        register
            .leave_as(&subject("alice"), &application(APP_A))
            .unwrap();
        register.close_departure_as(&declared).unwrap();
        let (again, _) = register
            .join_existing("alice", APP_A, "user-again")
            .unwrap();
        register.register = rows_roundtrip(&register);
        let row = register.membership(&again).unwrap().clone();
        assert!(!register.awaits_first_sign_in(&row));
        assert!(register.product_sign_in_ended(&subject("alice"), &application(APP_A)));
        let login = fresh_login(&register, APP_A, "sub-declared");
        assert_eq!(
            register.test_let_in_by_invitation(&again, login).err(),
            Some(ended())
        );
    }

    /// Alice, who linked an account, is merged into carol, who signs in with `sub-carol`.
    fn linked_into_carol() -> (RegisterHarness, BindingId) {
        let (mut register, _) = linked_without_passkey();
        login_settled(&mut register, "carol", "sub-carol");
        let theirs = sign_in_of(&register, "sub-carol").binding_id;
        merge_people(&mut register, "carol", "alice", &[]);
        assert!(product_session(&register, "sub-carol").is_err());
        (register, theirs)
    }

    #[test]
    fn a_split_gives_back_only_what_its_merge_took_because_of_a_link() {
        let given = |register: &IdentityRegister, name: &str, ambiguous: &[MembershipId]| {
            register.sign_ins_given_back(&split_of(register, name, ambiguous))
        };
        // The adjudicators see it before they decide, and in the record afterwards.
        let (mut register, theirs) = linked_into_carol();
        let expected = BTreeSet::from([theirs.clone()]);
        assert_eq!(given(&register, "case-merge", &[]), expected);
        split_as(&mut register, "case-merge", &[]);
        assert_eq!(given(&register, "case-merge", &[]), expected);
        assert!(product_session(&register, "sub-carol").is_ok());

        // Nobody could say whose carol's account is: it stays closed.
        let (mut register, _) = linked_into_carol();
        let own = account_of(&mut register, "carol");
        assert_eq!(
            given(&register, "case-merge", std::slice::from_ref(&own)),
            BTreeSet::new()
        );
        let split = split_of(&register, "case-merge", std::slice::from_ref(&own));
        let closed = register.kept_closed_by_link(&split);
        assert!(closed.contains(&own) && closed.len() == 2, "{closed:?}");
        split_as(&mut register, "case-merge", std::slice::from_ref(&own));
        assert_eq!(register.kept_closed_by_link(&split), closed);
        assert!(product_session(&register, "sub-carol").is_err());

        // An adjudicator ended it on their own.
        let (mut register, theirs) = linked_into_carol();
        register
            .transition_binding(
                &adjudicator(),
                &theirs,
                BindingTransition::Revoke,
                "disputed",
            )
            .unwrap();
        assert_eq!(given(&register, "case-merge", &[]), BTreeSet::new());
        split_as(&mut register, "case-merge", &[]);
        assert!(product_session(&register, "sub-carol").is_err());

        // One had been quarantined for another reason before the merge.
        let (mut register, _) = linked_without_passkey();
        login_settled(&mut register, "carol", "sub-carol");
        let theirs = sign_in_of(&register, "sub-carol").binding_id;
        register
            .transition_binding(
                &adjudicator(),
                &theirs,
                BindingTransition::Quarantine,
                "disputed",
            )
            .unwrap();
        merge_people(&mut register, "carol", "alice", &[]);
        assert_eq!(given(&register, "case-merge", &[]), BTreeSet::new());
        split_as(&mut register, "case-merge", &[]);
        assert!(product_session(&register, "sub-carol").is_err());

        // Carol's account was compromised since, and she recovered it with a code.
        let (mut register, _) = linked_without_passkey();
        at_ratahq(&mut register, "carol");
        let (product, _) = register
            .join_existing("carol", APP_A, "user-carol")
            .unwrap();
        let_in_by_invitation(&mut register, &product, APP_A, "sub-carol");
        let cap = register
            .login_session_capability(core_login(&register, CORE, "sub-carol-core"), NOW)
            .unwrap();
        let mut cap = cap;
        cap.step_up = StepUpProof::TestSupport;
        let shown = enrol(&mut register, &cap, 61);
        merge_people(&mut register, "carol", "alice", &[]);
        register
            .record_compromise(&other_adjudicator(), &subject("carol"), "account-takeover")
            .unwrap();
        register.begin_recovery_with_code(&shown[0], NOW).unwrap();
        register
            .complete_recovery(&adjudicator(), &subject("carol"), LATER)
            .unwrap();
        assert_eq!(given(&register, "case-merge", &[]), BTreeSet::new());
        split_as(&mut register, "case-merge", &[]);
        assert!(product_session(&register, "sub-carol").is_err());
    }

    #[test]
    fn a_cancelled_leave_waits_for_the_split_where_somebody_else_linked() {
        // Alice's linked account ended before the merge, so carol's may be leaving during it.
        let (mut register, declared) = linked_without_passkey();
        register
            .transition_membership(
                &adjudicator(),
                &declared,
                MembershipTransition::Supersede,
                "x",
            )
            .unwrap();
        login_settled(&mut register, "carol", "sub-carol");
        let own = register
            .leave_as(&subject("carol"), &application(APP_A))
            .unwrap();
        merge_people(&mut register, "carol", "alice", &[]);
        let leave = register
            .membership(&own)
            .unwrap()
            .departure_id()
            .unwrap()
            .to_owned();
        register
            .cancel_listed_leaves(&policy(), &BTreeSet::from([leave]), NOW)
            .unwrap();
        register.register = rows_roundtrip(&register);
        assert!(product_session(&register, "sub-carol").is_err());
        split_as(&mut register, "case-merge", &[]);
        assert!(product_session(&register, "sub-carol").is_ok());
    }

    #[test]
    fn a_sign_in_waits_until_nobody_who_linked_is_joined_to_its_person() {
        // Zed took in alice and dana, and each of them had linked an account there.
        let (mut register, _) = linked_without_passkey();
        at_ratahq(&mut register, "dana");
        let theirs = declared_too(&mut register);
        let cap = register
            .login_session_capability(core_login(&register, CORE, "sub-dana-core"), NOW)
            .unwrap();
        let cap = confirmed_to_link(&mut register, cap);
        accept(&mut register, &cap, &theirs).unwrap();
        login_settled(&mut register, "zed", "sub-zed");
        merge_as(&mut register, "case-alice", "zed", "alice", &[]);
        merge_as(&mut register, "case-dana", "zed", "dana", &[]);
        for (name, works) in [("case-alice", false), ("case-dana", true)] {
            split_as(&mut register, name, &[]);
            assert_eq!(product_session(&register, "sub-zed").is_ok(), works);
        }
    }

    #[test]
    fn a_sign_in_comes_back_when_the_last_merge_that_closed_it_is_undone() {
        // Zed lost his sign-in because carol, whom he took in, had taken in alice, who linked.
        for first_undone in ["case-first", "case-second"] {
            let (mut register, _) = linked_without_passkey();
            at_ratahq(&mut register, "carol");
            login_settled(&mut register, "zed", "sub-zed");
            merge_as(&mut register, "case-first", "carol", "alice", &[]);
            merge_as(&mut register, "case-second", "zed", "carol", &[]);
            assert!(product_session(&register, "sub-zed").is_err());
            split_as(&mut register, first_undone, &[]);
            assert!(product_session(&register, "sub-zed").is_ok());
        }
    }

    #[test]
    fn what_a_split_gives_back_stays_closed_only_while_a_linked_person_is_joined() {
        // Zed took in carol, who linked nothing but had taken in alice, who did.
        for first_undone in ["case-first", "case-second"] {
            let (mut register, _) = linked_without_passkey();
            login_settled(&mut register, "carol", "sub-carol");
            at_ratahq(&mut register, "zed");
            merge_as(&mut register, "case-first", "carol", "alice", &[]);
            merge_as(&mut register, "case-second", "zed", "carol", &[]);
            let ended = |register: &IdentityRegister| {
                register.product_sign_in_ended(&subject("carol"), &application(APP_A))
            };
            split_as(&mut register, first_undone, &[]);
            assert_eq!(ended(&register), first_undone == "case-second");
            let other = if first_undone == "case-first" {
                "case-second"
            } else {
                "case-first"
            };
            split_as(&mut register, other, &[]);
            let own = account_of(&mut register, "carol");
            let row = register.membership(&own).unwrap();
            assert!(!row.sign_in_ended_by_link(), "{first_undone}");
            assert!(!ended(&register), "{first_undone}");
        }
    }

    #[test]
    fn whoever_took_in_an_unclear_account_has_no_product_sign_in_until_that_is_undone() {
        // Zed signs in to the product and took in carol, who had taken in alice, who linked.
        // Nobody can say whether carol's account there is alice's.
        let (mut register, declared) = linked_without_passkey();
        at_ratahq(&mut register, "carol");
        login_settled(&mut register, "zed", "sub-zed");
        merge_as(&mut register, "case-first", "carol", "alice", &[]);
        merge_as(&mut register, "case-second", "zed", "carol", &[]);
        let unclear = [declared];
        let split = split_of(&register, "case-first", &unclear);
        assert_eq!(register.sign_ins_given_back(&split), BTreeSet::new());
        split_as(&mut register, "case-first", &unclear);
        assert!(register.product_sign_in_ended(&subject("zed"), &application(APP_A)));
        assert!(product_session(&register, "sub-zed").is_err());
        split_as(&mut register, "case-second", &[]);
        assert!(!register.product_sign_in_ended(&subject("zed"), &application(APP_A)));
        assert!(product_session(&register, "sub-zed").is_ok());
        let own = account_of(&mut register, "carol");
        stays_closed(&mut register, &own);
    }

    #[test]
    fn ending_an_unclear_account_opens_the_product_for_nobody() {
        // Alice linked an account, and nobody can say whether she or carol did. An adjudicator
        // ends what the merge had opened for carol, before the split or after it. That says
        // nothing about who linked it.
        for before_split in [true, false] {
            let (mut register, declared) = linked_without_passkey();
            at_ratahq(&mut register, "carol");
            login_settled(&mut register, "zed", "sub-zed");
            merge_people(&mut register, "carol", "alice", &[]);
            let unclear = account_of(&mut register, "carol");
            let end = |register: &mut RegisterHarness| {
                register
                    .transition_membership(
                        &other_adjudicator(),
                        &unclear,
                        MembershipTransition::Supersede,
                        "disputed",
                    )
                    .unwrap();
            };
            let ended = |register: &IdentityRegister, who| {
                register.product_sign_in_ended(&subject(who), &application(APP_A))
            };
            if before_split {
                end(&mut register);
            }
            assert!(ended(&register, "carol"));
            split_as(&mut register, "case-merge", std::slice::from_ref(&declared));
            if !before_split {
                assert!(ended(&register, "carol"));
                end(&mut register);
            }
            assert!(
                ended(&register, "carol"),
                "before the split: {before_split}"
            );

            // Joining again opens nothing, and the product permits itself nothing there.
            let mut joined = RegisterHarness {
                register: register.register.clone(),
                _bootstrap: ConstitutionalBootstrap::new(),
            };
            let (again, _) = joined.join_existing("carol", APP_A, "user-again").unwrap();
            stays_closed(&mut joined, &again);
            let row = joined.membership(&again).unwrap();
            assert!(joined.check_application_permits(row).is_err());

            // Whoever turns out to be carol signs in through RataHQ, until that is undone.
            merge_as(&mut register, "case-second", "zed", "carol", &[]);
            assert!(product_session(&register, "sub-zed").is_err());
            split_as(&mut register, "case-second", &[]);
            assert!(product_session(&register, "sub-zed").is_ok());
        }
    }

    #[test]
    fn a_repeated_split_that_leaves_an_account_unclear_holds_back_whoever_took_it_in() {
        // On a restored copy the split is known and not repeated yet, so it joins nobody. Zed
        // takes in carol in the meantime. Then it is repeated and says nothing about whose
        // carol's account is.
        let (mut register, declared) = linked_without_passkey();
        login_settled(&mut register, "carol", "sub-carol");
        login_settled(&mut register, "zed", "sub-zed");
        merge_people(&mut register, "carol", "alice", &[]);
        let own = account_of(&mut register, "carol");
        register
            .settle_listed_split(
                &policy(),
                &case("case-merge"),
                NOW,
                &BTreeMap::new(),
                &ListedLeaves::default(),
            )
            .unwrap();
        merge_as(&mut register, "case-second", "zed", "carol", &[]);
        assert!(product_session(&register, "sub-zed").is_ok());
        // It loads the rows again, as the next start does.
        split_as(&mut register, "case-merge", &[declared, own]);
        assert!(register.product_sign_in_ended(&subject("zed"), &application(APP_A)));
        assert!(product_session(&register, "sub-zed").is_err());
        split_as(&mut register, "case-second", &[]);
        assert!(product_session(&register, "sub-zed").is_ok());
    }

    /// Leaving the one account stays possible with the sign-in that began it, and nothing else.
    #[test]
    fn whoever_takes_in_a_linked_person_while_leaving_can_still_finish_that_leave() {
        let (mut register, declared) = linked_without_passkey();
        register
            .transition_membership(
                &adjudicator(),
                &declared,
                MembershipTransition::Supersede,
                "x",
            )
            .unwrap();
        login_settled(&mut register, "carol", "sub-carol");
        let own = register
            .leave_as(&subject("carol"), &application(APP_A))
            .unwrap();
        merge_people(&mut register, "carol", "alice", &[]);
        let session = product_session(&register, "sub-carol").unwrap();
        assert_eq!(session.class(), SubjectSessionClass::Departure);
        assert_eq!(session.membership(), Some(&own));
    }

    #[test]
    fn whoever_took_in_a_mistaken_account_is_free_once_it_goes_back() {
        // Alice linked an account and was merged into carol by mistake, and carol into zed. The
        // split gives it back to alice, so what the merges had made of it was never zed's.
        let (mut register, _) = linked_without_passkey();
        for who in ["carol", "zed"] {
            at_ratahq(&mut register, who);
        }
        merge_as(&mut register, "case-first", "carol", "alice", &[]);
        merge_as(&mut register, "case-second", "zed", "carol", &[]);
        let last = account_of(&mut register, "zed");
        split_as(&mut register, "case-first", &[]);
        let gone = register.membership(&last).unwrap().state;
        assert!(gone.is_terminal(), "{gone:?}");
        let ended = |register: &IdentityRegister, who| {
            register.product_sign_in_ended(&subject(who), &application(APP_A))
        };
        assert!(ended(&register, "alice"));
        assert!(!ended(&register, "zed"));
        let (again, _) = register.join_existing("zed", APP_A, "user-again").unwrap();
        let row = register.membership(&again).unwrap();
        assert_eq!(register.check_application_permits(row), Ok(()));
    }

    #[test]
    fn somebody_whose_own_account_there_was_ended_links_another() {
        let (mut register, declared) = before_link();
        at_ratahq(&mut register, "carol");
        let (own, _) = register
            .join_existing("carol", APP_A, "user-carol")
            .unwrap();
        let_in_by_invitation(&mut register, &own, APP_A, "sub-carol");
        register
            .transition_membership(&adjudicator(), &own, MembershipTransition::Supersede, "x")
            .unwrap();
        let cap = register
            .login_session_capability(core_login(&register, CORE, "sub-carol-core"), NOW)
            .unwrap();
        let cap = confirmed_to_link(&mut register, cap);
        accept(&mut register, &cap, &declared).unwrap();
        // A start accepts what that left.
        register.register = rows_roundtrip(&register);
        assert!(product_session(&register, "sub-carol").is_err());
    }

    /// Bob uses only the product, with saved codes; then he is merged with somebody.
    fn bob_with_codes() -> (RegisterHarness, Vec<String>) {
        let (mut register, _) = before_link();
        login_settled(&mut register, "bob", "sub-bob");
        let cap = product_step_up(&register, "sub-bob", StepUpAction::RecoveryCodes);
        let shown = enrol(&mut register, &cap, 25);
        (register, shown)
    }

    #[test]
    fn a_product_sign_in_recovers_nobody_who_has_other_accounts() {
        // Alone, bob's codes are his way back.
        let (register, shown) = bob_with_codes();
        let mut alone = RegisterHarness {
            register: register.register.clone(),
            _bootstrap: ConstitutionalBootstrap::new(),
        };
        alone.begin_recovery_with_code(&shown[0], NOW).unwrap();

        // Alice, who has a RataHQ account, turns out to be bob.
        let mut register = register;
        merge_people(&mut register, "bob", "alice", &[]);
        let before = register.clone();
        assert_eq!(
            register.begin_recovery_with_code(&shown[0], NOW).err(),
            Some(recovery_refused())
        );
        let cap = product_step_up(&register, "sub-bob", StepUpAction::RecoveryCodes);
        assert_eq!(
            register.check_sign_in_confirms(&cap, StepUpAction::RecoveryCodes, NOW),
            Err(one_membership_only("recovery-codes"))
        );
        assert_eq!(
            register.enroll_recovery_codes(&cap, &codes(26), NOW),
            Err(one_membership_only("recovery-codes"))
        );
        assert_whole_state_eq(&register, &before);

        // Leaving the one account stays possible, and what is left then is all bob has here.
        let cap = product_step_up(&register, "sub-bob", StepUpAction::Leave);
        let mut left = register.register.clone();
        left.leave_application(&cap, &subject("bob"), &application(APP_A))
            .unwrap();

        // Apart again, the codes count as they did.
        split_again(&mut register);
        register.begin_recovery_with_code(&shown[0], NOW).unwrap();
    }

    #[test]
    fn a_product_sign_in_still_objects_to_a_recovery_of_the_whole_person() {
        let (mut register, _) = bob_with_codes();
        let mut cap = register
            .login_session_capability(alice(&register), NOW)
            .unwrap();
        cap.step_up = StepUpProof::TestSupport;
        let shown = enrol(&mut register, &cap, 27);
        let theirs = sign_in_of(&register, "sub-bob").binding_id;
        // Bob's product account joins alice's; its sign-in moves with it.
        merge_people(&mut register, "alice", "bob", &[theirs]);
        let moved = register
            .pair_reserving_membership(&subject("alice"), &application(APP_A))
            .unwrap()
            .membership_id
            .clone();
        register
            .transition_membership(
                &provisioner(),
                &moved,
                MembershipTransition::Activate,
                "provisioning-activated",
            )
            .unwrap();
        register.begin_recovery_with_code(&shown[0], NOW).unwrap();
        let session = product_session(&register, "sub-bob").unwrap();
        register.contest_recovery(&session, NOW).unwrap();
        assert!(
            register
                .complete_recovery(&adjudicator(), &subject("alice"), LATER)
                .is_err()
        );
    }

    #[test]
    fn a_listed_link_ends_the_same_on_a_copy_from_before_it() {
        for leaving in [false, true] {
            let (mut copy, declared) = before_link();
            let enrols = product_step_up(&copy, "sub-declared", StepUpAction::RecoveryCodes);
            let shown = enrol(&mut copy, &enrols, 22);
            outstanding_invitation(&mut copy, &declared, 7);
            let holder = copy.membership(&declared).unwrap().subject.clone();
            let session = copy
                .session_anchor(&product_session(&copy, "sub-declared").unwrap())
                .unwrap();
            if leaving {
                copy.leave_as(&holder, &application(APP_A)).unwrap();
            }
            assert!(product_session(&copy, "sub-declared").is_ok());
            let refused =
                copy.end_listed_links(&adjudicator(), &BTreeSet::from([declared.clone()]));
            assert!(refused.is_err());

            copy.end_listed_links(&policy(), &BTreeSet::from([declared.clone()]))
                .unwrap();
            copy.register = rows_roundtrip(&copy);
            assert!(product_session(&copy, "sub-declared").is_err());
            assert!(copy.capability_from_anchor(&session).is_err());
            assert!(copy.begin_recovery_with_code(&shown[0], NOW).is_err());
            assert!(!invited_to(&copy, &declared));
            assert!(copy.product_sign_in_ended(&holder, &application(APP_A)));
            // Replaying it again changes nothing.
            let once = copy.clone();
            copy.end_listed_links(&policy(), &BTreeSet::from([declared.clone()]))
                .unwrap();
            assert_whole_state_eq(&copy, &once);
            if leaving {
                // Cancelling the leave brings the account back and no sign-in.
                let leave = copy
                    .membership(&declared)
                    .unwrap()
                    .departure_id()
                    .unwrap()
                    .to_owned();
                copy.cancel_listed_leaves(&policy(), &BTreeSet::from([leave]), NOW)
                    .unwrap();
                assert_eq!(
                    copy.membership(&declared).unwrap().state,
                    MembershipState::Active
                );
                assert!(product_session(&copy, "sub-declared").is_err());
            }
            // The link itself is made again.
            let cap = ready_to_link(&mut copy, alice, &declared);
            accept(&mut copy, &cap, &declared).unwrap();
            assert_eq!(
                copy.membership(&declared).unwrap().subject,
                subject("alice")
            );
        }
    }

    /// A listed link on a copy where the merge that was undone before it still stands.
    #[test]
    fn a_listed_link_on_a_copy_with_an_undone_merge_closes_nobody_elses_sign_in() {
        for existing in [false, true] {
            let (mut copy, declared) = before_link();
            let holder = copy.membership(&declared).unwrap().subject.to_string();
            let theirs = sign_in_of(&copy, "sub-declared").binding_id;
            if existing {
                login_settled(&mut copy, "carol", "sub-carol");
            } else {
                at_ratahq(&mut copy, "carol");
            }
            merge_people(&mut copy, "carol", &holder, std::slice::from_ref(&theirs));
            let carries = account_of(&mut copy, "carol");

            // The other way round would close carol's sign-in, or leave rows no start accepts.
            if existing {
                let before = copy.clone();
                assert!(matches!(
                    copy.end_listed_links(&policy(), &BTreeSet::from([declared.clone()])),
                    Err(IdentityError::RestoreInvariantViolated { .. })
                ));
                assert_whole_state_eq(&copy, &before);
            }

            copy.settle_listed_split(
                &policy(),
                &case("case-merge"),
                NOW,
                &BTreeMap::new(),
                &ListedLeaves::default(),
            )
            .unwrap();
            copy.end_listed_links(&policy(), &BTreeSet::from([declared.clone()]))
                .unwrap();
            copy.register = rows_roundtrip(&copy);
            assert!(product_session(&copy, "sub-declared").is_err());
            assert_eq!(product_session(&copy, "sub-carol").is_ok(), existing);
            if !existing {
                // It is the linked account under another number.
                stays_closed(&mut copy, &carries);
            }
            // The adjudicators repeat the split.
            split_as(&mut copy, "case-merge", &[]);
            assert_eq!(product_session(&copy, "sub-carol").is_ok(), existing);
            assert!(!copy.product_sign_in_ended(&subject("carol"), &application(APP_A)));
            assert!(copy.product_sign_in_ended(&subject(&holder), &application(APP_A)));
        }
    }

    /// The merge is listed as undone, and the copy knew the link already.
    #[test]
    fn an_undone_merge_does_not_open_the_account_that_carried_a_linked_one() {
        let (mut copy, _) = linked_without_passkey();
        at_ratahq(&mut copy, "carol");
        merge_people(&mut copy, "carol", "alice", &[]);
        let carries = account_of(&mut copy, "carol");
        copy.settle_listed_split(
            &policy(),
            &case("case-merge"),
            NOW,
            &BTreeMap::new(),
            &ListedLeaves::default(),
        )
        .unwrap();
        copy.register = rows_roundtrip(&copy);
        stays_closed(&mut copy, &carries);
    }

    #[test]
    fn a_listed_link_ends_a_recovery_in_progress_and_every_permission() {
        let (mut copy, declared) = before_link();
        let enrols = product_step_up(&copy, "sub-declared", StepUpAction::RecoveryCodes);
        let holder = enrols.subject().clone();
        let shown = enrol(&mut copy, &enrols, 23);
        copy.begin_recovery_with_code(&shown[0], NOW).unwrap();
        let before = copy.membership(&declared).unwrap().clone();
        copy.end_listed_links(&policy(), &BTreeSet::from([declared.clone()]))
            .unwrap();
        copy.register = rows_roundtrip(&copy);
        assert!(copy.recovery_attempts.get(&holder).is_none());
        // A permission names the epoch it was given in.
        let after = copy.membership(&declared).unwrap();
        assert!(after.membership_epoch > before.membership_epoch);
    }

    #[test]
    fn restore_refuses_a_linked_account_whose_product_still_signs_in() {
        let (register, declared) = linked();
        refused_with(
            restore_forged(&register, |snapshot| {
                snapshot["memberships"][declared.as_str()]
                    .as_object_mut()
                    .unwrap()
                    .remove("sign_in_ended_by_link")
                    .unwrap();
            }),
            "linked",
        );
        let (register, declared) = before_link();
        refused_with(
            restore_forged(&register, |snapshot| {
                snapshot["memberships"][declared.as_str()]["sign_in_ended_by_link"] =
                    serde_json::json!(true);
            }),
            "linked",
        );
    }

    /// `cap` as confirmed for `action` with the passkey `with`, or with a sign-in.
    fn confirmed(
        mut cap: SubjectCapability,
        action: StepUpAction,
        with: Option<u64>,
        account: Option<&MembershipId>,
        at: u64,
    ) -> SubjectCapability {
        cap.step_up = StepUpProof::Fresh(StepUp {
            action,
            authenticated_at: at,
            passkey: with,
            account: account.and_then(membership_ordinal),
        });
        cap
    }

    /// The session that the RataHQ sign-in `sub` gives.
    fn at_core(register: &IdentityRegister, sub: &str) -> SubjectCapability {
        register
            .login_session_capability(core_login(register, CORE, sub), NOW)
            .unwrap()
    }

    /// Adds a passkey of the device `seed`, confirmed with the passkey `with`.
    fn adds_passkey(register: &mut RegisterHarness, sub: &str, with: Option<u64>, seed: u8) -> u64 {
        let cap = at_core(register, sub);
        let handle = register.passkeys.get(cap.subject()).map_or([7; 16], |set| {
            hex::decode(&set.user_handle).unwrap().try_into().unwrap()
        });
        let cap = confirmed(cap, StepUpAction::AddPasskey, with, None, NOW);
        let new = new_passkey(&mut device(seed), handle);
        register
            .add_passkey_when(true, &cap, &new, "phone", NOW)
            .unwrap()
    }

    const HOUR: u64 = 60 * 60;
    /// A passkey added at `NOW` is no longer new.
    const OLD: u64 = NOW + 73 * HOUR;
    /// A removal asked for at `OLD` has taken effect.
    const REMOVED: u64 = OLD + 73 * HOUR;

    #[test]
    fn a_passkey_that_somebody_asked_to_remove_links_nothing() {
        use ratahq_passkey::{PasskeySite, UseOutcome};
        let (mut register, declared) = before_link();
        let cap = ready_to_link(&mut register, alice, &declared);
        let first = cap.step_up.passkey().unwrap();
        let second = adds_passkey(&mut register, "sub-alice", Some(first), 91);
        let links = |register: &IdentityRegister, with, at| {
            confirmed(
                at_core(register, "sub-alice"),
                StepUpAction::LinkAccount,
                Some(with),
                Some(&declared),
                at,
            )
        };
        let refuses = |register: &IdentityRegister, with, at, why| {
            let mut refused = register.clone();
            let cap = links(register, with, at);
            assert_eq!(
                refused
                    .claim_unclaimed_membership(&cap, &declared, "ceremony-1", at)
                    .err(),
                Some(IdentityError::PasskeyRefused { refusal: why })
            );
            assert_whole_state_eq(&refused, register);
        };
        let accepts = |register: &IdentityRegister, with, at| {
            let mut linked = register.clone();
            linked
                .claim_unclaimed_membership(&links(register, with, at), &declared, "ceremony-1", at)
                .unwrap();
            assert!(product_session(&linked, "sub-declared").is_err());
        };
        accepts(&register, first, OLD);
        // The device answers a request that was sent before somebody asked to remove it.
        let site = PasskeySite::new(ORIGIN).unwrap();
        let offered = register
            .passkeys_for(&cap, StepUpAction::LinkAccount, OLD)
            .unwrap();
        assert_eq!(offered.len(), 2);
        let (options, pending) = site.start_use(&offered[..1]).unwrap();
        let seed = "alice"
            .bytes()
            .fold(0_u8, |seed, byte| seed.wrapping_mul(31).wrapping_add(byte));
        let mut phone = device(seed);
        new_passkey(&mut phone, [seed; 16]);
        let answer = phone.get(&options);
        let UseOutcome::Verified(used) = site.finish_use(pending, &answer, &offered[..1]).unwrap()
        else {
            panic!("not verified");
        };

        let removes = confirmed(
            at_core(&register, "sub-alice"),
            StepUpAction::RemovePasskey,
            Some(second),
            None,
            OLD,
        );
        register
            .request_passkey_removal(&removes, first, OLD)
            .unwrap();
        let cap = at_core(&register, "sub-alice");
        // It still confirms anything else, and is not even offered for this.
        let offered = |action| register.passkeys_for(&cap, action, OLD).unwrap().len();
        assert_eq!(offered(StepUpAction::Leave), 2);
        assert_eq!(offered(StepUpAction::LinkAccount), 1);
        let before = register.clone();
        assert_eq!(
            register.step_up_to_link(cap, &used, &declared, OLD).err(),
            Some(IdentityError::PasskeyRefused {
                refusal: PasskeyRefusal::RemovalPending
            })
        );
        assert_whole_state_eq(&register, &before);
        refuses(&register, first, OLD, PasskeyRefusal::RemovalPending);
        accepts(&register, second, OLD);
        refuses(&register, first, REMOVED, PasskeyRefusal::NotFound);
        accepts(&register, second, REMOVED);
        // One whose removal is held back does not go, and may be the only one left.
        let key = register
            .passkeys
            .get_mut(&subject("alice"))
            .and_then(|set| set.passkeys.get_mut(&first))
            .unwrap();
        key.removal = None;
        key.removal_held_back = true;
        accepts(&register, first, OLD);
    }

    #[test]
    fn a_split_gives_back_a_passkey_and_a_product_sign_in_each_by_its_own_rule() {
        for (carol_linked, carol_asked_too) in
            [(false, false), (false, true), (true, false), (true, true)]
        {
            // Carol has two passkeys, and uses the product or linked an account there. Alice, who
            // linked one or uses the product, is merged into her by mistake.
            let (mut register, declared) = if carol_linked {
                before_link()
            } else {
                linked_without_passkey()
            };
            at_ratahq(&mut register, "carol");
            let first = adds_passkey(&mut register, "sub-carol-core", None, 92);
            let second = adds_passkey(&mut register, "sub-carol-core", Some(first), 93);
            let user = if carol_linked { "alice" } else { "carol" };
            if carol_linked {
                let cap = at_core(&register, "sub-carol-core");
                let cap = confirmed_to_link(&mut register, cap);
                accept(&mut register, &cap, &declared).unwrap();
            }
            let (uses, _) = register.join_existing(user, APP_A, "user-too").unwrap();
            let_in_by_invitation(&mut register, &uses, APP_A, "sub-user");
            let alices = at_core(&register, "sub-alice").binding().unwrap().clone();
            merge_people(&mut register, "carol", "alice", &[alices]);
            assert!(product_session(&register, "sub-user").is_err());

            // Alice's sign-in asks to remove one of carol's passkeys. Carol may ask for it too.
            let mistaken = at_core(&register, "sub-alice");
            assert_eq!(mistaken.subject(), &subject("carol"));
            for (cap, asks) in [
                (mistaken, true),
                (at_core(&register, "sub-carol-core"), carol_asked_too),
            ] {
                if asks {
                    let cap = confirmed(cap, StepUpAction::RemovePasskey, Some(second), None, OLD);
                    register.request_passkey_removal(&cap, first, OLD).unwrap();
                }
            }
            register.register = rows_roundtrip(&register);
            let split = split_of(&register, "case-merge", &[]);
            register
                .split_merge_at(&adjudicator(), split, REMOVED, None, &BTreeMap::new())
                .unwrap();
            register.register = rows_roundtrip(&register);

            // The passkey is back unless carol herself wanted it gone.
            let carol = at_core(&register, "sub-carol-core");
            let works: Vec<_> = register
                .subject_passkeys(&carol, REMOVED)
                .unwrap()
                .into_iter()
                .map(|(number, _)| number)
                .collect();
            assert_eq!(works.contains(&first), !carol_asked_too);
            // Who linked stays out through the product. Carol's own sign-in there, which only
            // alice's link had closed, works again. Alice proves hers again after a split.
            let ended =
                |who: &str| register.product_sign_in_ended(&subject(who), &application(APP_A));
            assert_eq!(
                (ended("carol"), ended("alice")),
                (carol_linked, !carol_linked)
            );
            assert!(product_session(&register, "sub-declared").is_err());
            assert_eq!(
                product_session(&register, "sub-user").is_ok(),
                !carol_linked
            );
        }
    }

    #[test]
    fn a_split_that_cancels_a_leave_brings_back_the_passkeys_and_no_ended_sign_in() {
        // Carol linked an account. Alice's sign-in, which a mistaken merge moved to her, leaves
        // RataHQ with one of her passkeys.
        let (mut register, declared) = before_link();
        at_ratahq(&mut register, "carol");
        let first = adds_passkey(&mut register, "sub-carol-core", None, 94);
        let second = adds_passkey(&mut register, "sub-carol-core", Some(first), 95);
        let cap = at_core(&register, "sub-carol-core");
        let cap = confirmed_to_link(&mut register, cap);
        accept(&mut register, &cap, &declared).unwrap();
        let alices = at_core(&register, "sub-alice").binding().unwrap().clone();
        merge_people(&mut register, "carol", "alice", &[alices]);
        let leaves = confirmed(
            at_core(&register, "sub-alice"),
            StepUpAction::Leave,
            Some(first),
            None,
            OLD,
        );
        register
            .leave_application_at(&leaves, &subject("carol"), &application(CORE), OLD)
            .unwrap();
        assert!(!register.has_usable_passkeys(&subject("carol"), OLD));
        register.register = rows_roundtrip(&register);

        let split = split_of(&register, "case-merge", &[]);
        register
            .split_merge_at(&adjudicator(), split, OLD + HOUR, None, &BTreeMap::new())
            .unwrap();
        register.register = rows_roundtrip(&register);
        let carol = at_core(&register, "sub-carol-core");
        let back: Vec<_> = register
            .subject_passkeys(&carol, OLD + HOUR)
            .unwrap()
            .into_iter()
            .map(|(number, _)| number)
            .collect();
        assert_eq!(back, [first, second]);
        stays_closed(&mut register, &declared);
        assert!(product_session(&register, "sub-declared").is_err());
        assert!(!register.product_sign_in_ended(&subject("alice"), &application(APP_A)));
    }
}
