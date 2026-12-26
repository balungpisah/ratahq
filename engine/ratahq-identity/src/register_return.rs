//! The commands of an account's return ([`crate::account_return`]).
//!
//! The owning service adds the proposals, the notice, the objection code and the person's sign-in.

use sha2::{Digest, Sha256};

use super::{invitations::History, *};
use crate::{
    account_return::{
        ApprovedMembership, ClosedAccess, DecidedLeave, LeaveDecision, NEW_RETURN_SECONDS,
        OpenReturn, RETURN_COOLDOWN_SECONDS, RETURN_EXPIRED, RETURN_USE_SECONDS,
        RETURN_WAIT_SECONDS, ReturnApproval, ReturnCommitment, ReturnCompletion, ReturnContact,
        ReturnCounts, ReturnGround, ReturnHold, ReturnRefusal, ReturnState, ReturnStatus,
        ReturnStopper, ReturnedMembership, StoppedReturn, WaitBegan, is_account_name, unchanged,
    },
    domain::{ActorRef, ExternalPrincipalRef, ReturnId},
    recovery::{RecoveryAttempt, RecoveryBasis},
};

fn refused(refusal: ReturnRefusal) -> IdentityError {
    IdentityError::ReturnRefused { refusal }
}

/// When a return whose wait starts at `from` can be completed, and until when.
fn deadlines(from: u64) -> Result<(u64, u64), IdentityError> {
    let wait_until = from.checked_add(RETURN_WAIT_SECONDS);
    wait_until
        .zip(wait_until.and_then(|wait| wait.checked_add(RETURN_USE_SECONDS)))
        .ok_or_else(|| refused(ReturnRefusal::NotEligible))
}

fn closed_unmatched(subject: &SubjectId) -> IdentityError {
    IdentityError::RestoreInvariantViolated {
        detail: format!("the sign-ins that a return closed for {subject} do not match"),
    }
}

impl IdentityRegister {
    /// The commitment to the provider account of a fresh RataHQ-level login, which the person
    /// gives to each adjudicator. The login does nothing else.
    pub fn return_commitment(
        &self,
        verified: &VerifiedProviderLogin,
        now: u64,
    ) -> Result<ReturnCommitment, IdentityError> {
        self.require_current_login(verified, now)?;
        if !verified.sign_in_route.scope.is_ratahq_core() {
            return Err(refused(ReturnRefusal::NotOpen));
        }
        Ok(ReturnCommitment::of(&self.handle_key, &verified.principal))
    }

    /// Why this person's account can be returned, or that it cannot.
    ///
    /// Whoever signed in before and has no sign-in left that works may come back, as may whoever
    /// has a RataHQ account and no RataHQ-level sign-in for it. That is proved here, not taken
    /// from anybody's word. A compromise with an unknown recorder is recorded again first,
    /// because a recorder may not approve.
    pub fn return_ground(&self, subject: &SubjectId) -> Result<ReturnGround, IdentityError> {
        let not_eligible = || refused(ReturnRefusal::NotEligible);
        let person = self
            .persons
            .get(subject)
            .ok_or_else(|| IdentityError::UnknownSubject {
                subject: subject.to_string(),
            })?;
        if person.control == ControlState::RecoveryHeld {
            return Err(refused(ReturnRefusal::AlreadyOpen));
        }
        self.require_returnable(person)?;
        match person.control {
            ControlState::Compromised
                if person
                    .compromise_recorders()
                    .is_some_and(|recorders| !recorders.is_empty()) =>
            {
                Ok(ReturnGround::Compromised)
            }
            ControlState::Uncontrolled if person.separated_by_split.is_some() => {
                Ok(ReturnGround::Split)
            }
            ControlState::Controlled if self.lacks_sign_in(subject, ReturnGround::NoSignIn) => {
                Ok(ReturnGround::NoSignIn)
            }
            ControlState::Controlled
                if self.lacks_sign_in(subject, ReturnGround::NoCoreSignIn)
                    && self
                        .core_memberships_of(subject)
                        .any(|membership| membership.state.is_pair_reserving()) =>
            {
                Ok(ReturnGround::NoCoreSignIn)
            }
            _ => Err(not_eligible()),
        }
    }

    /// Whether the person still lacks the sign-in that `ground` says they lack.
    fn lacks_sign_in(&self, subject: &SubjectId, ground: ReturnGround) -> bool {
        let works = |core_only: bool| {
            self.memberships_of(subject)
                .flat_map(|membership| self.provider_bindings_of(&membership.membership_id))
                .any(|binding| {
                    (self.sign_in_works(binding) || self.finishes_leave(binding))
                        && (!core_only
                            || binding
                                .sign_in_route
                                .as_ref()
                                .is_some_and(|used| used.scope.is_ratahq_core()))
                })
        };
        match ground {
            ReturnGround::NoSignIn => {
                !works(false) && !self.sign_ins_behind(subject, History::Anybody).is_empty()
            }
            ReturnGround::NoCoreSignIn => !works(true),
            // The person is not in control, so no sign-in gives an ordinary session.
            ReturnGround::Compromised | ReturnGround::Split => true,
        }
    }

    /// Whether a login still leads through `binding` to its membership: it is active, on a
    /// membership its person holds and is not leaving, and a live provider route yields it. In
    /// the RataHQ application only the route it was made through counts.
    pub(super) fn sign_in_works(&self, binding: &BindingRecord) -> bool {
        let BindingKey::ExternalPrincipal(principal) = &binding.key else {
            return false;
        };
        binding.state == BindingState::Active
            && self
                .memberships
                .get(&binding.membership_id)
                .filter(|membership| membership.state.admits_attach_or_restore_binding())
                .is_some_and(|membership| self.route_yields(binding, principal, membership))
    }

    /// Whether a login through `binding`, which the leave of its membership fenced, can still
    /// finish that leave. Then its person is not locked out, and can object to a return.
    fn finishes_leave(&self, binding: &BindingRecord) -> bool {
        let BindingKey::ExternalPrincipal(principal) = &binding.key else {
            return false;
        };
        self.memberships
            .get(&binding.membership_id)
            .is_some_and(|membership| {
                self.leaving_sign_in(&binding.key, &membership.application)
                    .is_some_and(|leaving| leaving.binding_id == binding.binding_id)
                    && self.route_yields(binding, principal, membership)
            })
    }

    pub(super) fn route_yields(
        &self,
        binding: &BindingRecord,
        principal: &ExternalPrincipalRef,
        membership: &MembershipRecord,
    ) -> bool {
        if self.is_ratahq_application(&membership.application) {
            return binding.sign_in_route.as_ref().is_some_and(|used| {
                self.provider_route(&membership.application, &used.route)
                    .is_some_and(|route| !route.is_withdrawn())
            });
        }
        // Order-insensitive `any`.
        self.provider_routes.unordered_iter().any(|(_, route)| {
            route.application() == &membership.application
                && !route.is_withdrawn()
                && route.canonical_issuer() == principal.canonical_issuer()
        })
    }

    /// What does not depend on the ground: a canonical person without an open case who takes
    /// part, and who holds a membership, unless a split just separated them or one person alone
    /// superseded one of theirs.
    ///
    /// An open leave refuses nothing: whoever comes back decides about it. A finished one stays
    /// finished.
    fn require_returnable(&self, person: &PersonRecord) -> Result<(), IdentityError> {
        if person.disposition != PersonDisposition::Canonical
            || person.uncertainty().is_some()
            || person.participation.status != ParticipationEpochStatus::Active
            || (person.separated_by_split.is_none()
                && !self.memberships_of(&person.subject).any(|membership| {
                    membership.state.is_pair_reserving() || membership.superseded_alone_by.is_some()
                })
                && !self.gets_an_account_back(&person.subject))
        {
            return Err(refused(ReturnRefusal::NotEligible));
        }
        Ok(())
    }

    /// Every membership the person ever held in a RataHQ application.
    fn core_memberships_of(&self, subject: &SubjectId) -> impl Iterator<Item = &MembershipRecord> {
        self.memberships_of(subject)
            .filter(|membership| self.is_ratahq_application(&membership.application))
    }

    /// Every provider sign-in the person ever had, in any state, on the memberships they or
    /// somebody merged into them hold or held. A merge carries no ended membership over, but its
    /// person is this one all the same.
    fn sign_ins_ever_of(&self, subject: &SubjectId) -> impl Iterator<Item = &BindingRecord> {
        self.carried_memberships(
            self.merged_people(subject)
                .into_iter()
                .flat_map(|person| self.memberships_of(person))
                .map(|membership| &membership.membership_id)
                .collect(),
        )
        .into_iter()
        .flat_map(|membership| self.provider_bindings_of(membership))
    }

    /// The provider accounts anybody ever used for an account this person holds now, apart from
    /// those that sign somebody in now, whichever account that opens, and those that somebody
    /// added while the account was theirs by a mistake undone by name.
    fn idle_sign_ins_behind(&self, subject: &SubjectId) -> BTreeSet<ReturnCommitment> {
        let account = |binding: &BindingRecord| match &binding.key {
            BindingKey::ExternalPrincipal(principal) => {
                Some(ReturnCommitment::of(&self.handle_key, principal))
            }
            BindingKey::ApplicationAccount(_) => None,
        };
        let mut idle: BTreeSet<_> = self
            .sign_ins_behind(subject, History::NotGivenBack)
            .into_iter()
            .filter_map(account)
            .collect();
        if !idle.is_empty() {
            // Order-insensitive: it only removes from a set.
            for (_, binding) in self.bindings.unordered_iter() {
                if self.sign_in_works(binding)
                    && let Some(used) = account(binding)
                {
                    idle.remove(&used);
                }
            }
        }
        idle
    }

    fn commits_to(&self, commitment: &ReturnCommitment, binding: &BindingRecord) -> bool {
        matches!(&binding.key, BindingKey::ExternalPrincipal(principal)
            if &ReturnCommitment::of(&self.handle_key, principal) == commitment)
    }

    /// The person and everybody whom standing merges put into them.
    pub(super) fn merged_people<'a>(&'a self, subject: &'a SubjectId) -> BTreeSet<&'a SubjectId> {
        self.merged_people_by(subject, |_| true)
    }

    /// As [`Self::merged_people`], by the merges for which `counts` holds.
    pub(super) fn merged_people_by<'a>(
        &'a self,
        subject: &'a SubjectId,
        counts: impl Fn(&MergeRecord) -> bool,
    ) -> BTreeSet<&'a SubjectId> {
        let mut people = BTreeSet::new();
        let mut open = vec![subject];
        while let Some(person) = open.pop() {
            if people.insert(person) {
                open.extend(
                    self.indexes
                        .merges_into(person)
                        .filter_map(|case| self.merges.get(case))
                        .filter(|merge| merge.split_repaired_by.is_none() && counts(merge))
                        .map(|merge| &merge.duplicate),
                );
            }
        }
        people
    }

    /// Every sign-in that a completed return closed for good, for this person, for somebody
    /// merged into them, or for whoever had an account that this person holds now. Each return
    /// closes what its own person had.
    fn closed_sign_ins(&self, subject: &SubjectId) -> BTreeSet<&ReturnCommitment> {
        let mut people = self.merged_people(subject);
        let held = self
            .memberships_of(subject)
            .filter(|membership| membership.state.is_pair_reserving())
            .map(|membership| &membership.membership_id)
            .collect();
        for membership in self.ever_carried(held, None) {
            if let Some(membership) = self.memberships.get(membership) {
                let declared = membership.claimed.as_ref();
                people.insert(&membership.subject);
                people.extend(declared.map(|claim| &claim.declared_subject));
            }
        }
        self.closed_for(people)
    }

    fn closed_for(&self, people: BTreeSet<&SubjectId>) -> BTreeSet<&ReturnCommitment> {
        people
            .into_iter()
            .filter_map(|person| self.persons.get(person)?.closed_access.as_ref())
            .flat_map(|closed| &closed.sign_ins)
            .collect()
    }

    /// Whether a completed return closed the sign-in with `key` for this person for good.
    pub(super) fn closed_by_return(&self, subject: &SubjectId, key: &BindingKey) -> bool {
        let BindingKey::ExternalPrincipal(principal) = key else {
            return false;
        };
        let closed = self.closed_sign_ins(subject);
        !closed.is_empty() && closed.contains(&ReturnCommitment::of(&self.handle_key, principal))
    }

    /// Whether anybody ever signed in to an account of this person with the provider account
    /// that `request` names.
    pub(super) fn is_old_sign_in(&self, subject: &SubjectId, request: &ReturnCommitment) -> bool {
        self.closed_sign_ins(subject).contains(request)
            || self
                .sign_ins_behind(subject, History::Anybody)
                .into_iter()
                .any(|binding| self.commits_to(request, binding))
    }

    /// No open return waits for a provider account its person had before: no approval names one.
    /// Only what nobody else can change since the approval counts here: whoever holds an account
    /// that was mistaken for this person's may sign in to it with a new one meanwhile.
    pub(super) fn check_open_requests(&self) -> Result<(), IdentityError> {
        self.recovery_attempts
            .sorted_iter()
            .try_for_each(|(subject, _)| self.check_open_request_of(subject))
    }

    /// As [`Self::check_open_requests`], for one person.
    pub(super) fn check_open_request_of(&self, subject: &SubjectId) -> Result<(), IdentityError> {
        if let Some(open) = self.open_return(subject)
            && (self
                .closed_for(self.merged_people(subject))
                .contains(&open.request)
                || self
                    .sign_ins_ever_of(subject)
                    .any(|binding| self.commits_to(&open.request, binding)))
        {
            return Err(IdentityError::RestoreInvariantViolated {
                detail: "an open return names an old sign-in".to_owned(),
            });
        }
        Ok(())
    }

    /// What completed returns closed is what their people had: every sign-in from before the last
    /// one is closed and ended, and each closed one was a sign-in of somebody, such as of a person
    /// merged in at the time. A membership somebody claimed brings along what its earlier holder used.
    pub(super) fn check_closed_sign_ins(&self) -> Result<(), IdentityError> {
        let mut known = BTreeSet::new();
        for (_, person) in self.persons.sorted_iter() {
            let Some(closed) = &person.closed_access else {
                continue;
            };
            if known.is_empty() {
                known.extend(
                    self.bindings
                        .sorted_iter()
                        .filter_map(|(_, row)| match &row.key {
                            BindingKey::ExternalPrincipal(principal) => {
                                Some(ReturnCommitment::of(&self.handle_key, principal))
                            }
                            _ => None,
                        }),
                );
            }
            if !closed.sign_ins.is_subset(&known) {
                return Err(closed_unmatched(&person.subject));
            }
            self.check_closed_sign_ins_of(&person.subject)?;
        }
        Ok(())
    }

    /// As [`Self::check_closed_sign_ins`], for one person. That each closed one was somebody's
    /// sign-in stays true, because no sign-in is ever forgotten.
    pub(super) fn check_closed_sign_ins_of(
        &self,
        subject: &SubjectId,
    ) -> Result<(), IdentityError> {
        let person = self.persons.get(subject);
        let Some(closed) = person.and_then(|person| person.closed_access.as_ref()) else {
            return Ok(());
        };
        let last = closed
            .through
            .iter()
            .filter_map(merge::binding_ordinal)
            .max();
        let missed = self
            .memberships_of(subject)
            .filter(|membership| membership.claimed.is_none())
            .flat_map(|membership| self.provider_bindings_of(&membership.membership_id))
            .filter(|row| merge::binding_ordinal(&row.binding_id) < last)
            .any(|row| {
                !row.state.is_terminal()
                    || !matches!(&row.key, BindingKey::ExternalPrincipal(principal)
                        if closed.sign_ins.contains(
                            &ReturnCommitment::of(&self.handle_key, principal)))
            });
        if missed {
            return Err(closed_unmatched(subject));
        }
        Ok(())
    }

    /// The sign-ins that `merge` would leave out, because a completed return closed them for one
    /// of the two people, or because one of them linked their account in that application: of
    /// those it names, and of those the continuing person uses. The merge goes ahead without
    /// them, and each stays quarantined. For the adjudicators who decide it.
    pub fn sign_ins_left_out(&self, merge: &MergeAuthorization) -> BTreeSet<BindingId> {
        let mut closed = self.closed_sign_ins(&merge.continuing);
        closed.extend(self.closed_sign_ins(&merge.duplicate));
        let people = [&merge.continuing, &merge.duplicate];
        let linked = |binding: &BindingRecord| {
            self.memberships
                .get(&binding.membership_id)
                .is_some_and(|held| {
                    people
                        .iter()
                        .any(|person| self.product_sign_in_ended(person, &held.application))
                })
        };
        let own = self
            .memberships_of(&merge.continuing)
            .flat_map(|membership| self.provider_bindings_of(&membership.membership_id))
            .filter(|binding| !binding.state.is_terminal());
        merge
            .rebind
            .iter()
            .filter_map(|id| self.bindings.get(id))
            .filter(|binding| binding.state != BindingState::Transferred)
            .chain(own)
            .filter(|binding| {
                matches!(&binding.key, BindingKey::ExternalPrincipal(principal)
                    if linked(binding)
                        || closed.contains(&ReturnCommitment::of(&self.handle_key, principal)))
            })
            .map(|binding| binding.binding_id.clone())
            .collect()
    }

    /// Who came back by a completed return since `merge`: its continuing person, and whoever later
    /// took them in. The two adjudicators of that return checked one person, so those of a split
    /// must know about it before they decide who gets which account.
    pub fn returned_since(&self, merge: &MergeRecord) -> BTreeSet<SubjectId> {
        let since = merge.first_binding_since();
        let mut people = BTreeSet::new();
        let mut open = vec![&merge.continuing];
        while let Some(person) = open.pop() {
            if people.insert(person) {
                // Order-insensitive: the result is a set.
                open.extend(
                    self.merges
                        .unordered_iter()
                        .map(|(_, later)| later)
                        .filter(|later| {
                            later.split_repaired_by.is_none() && &later.duplicate == person
                        })
                        .map(|later| &later.continuing),
                );
            }
        }
        people
            .into_iter()
            .filter(|person| {
                self.persons
                    .get(person)
                    .and_then(|person| person.closed_access.as_ref())
                    .is_some_and(|closed| {
                        closed
                            .through
                            .iter()
                            .filter_map(merge::binding_ordinal)
                            .any(|through| through >= since)
                    })
            })
            .cloned()
            .collect()
    }

    /// The memberships of this person that one person alone superseded since their last completed
    /// return. An approval names them all, and none of them comes back.
    pub fn superseded_alone(&self, subject: &SubjectId) -> BTreeSet<MembershipId> {
        self.memberships_of(subject)
            .filter(|membership| membership.superseded_alone_by.is_some())
            .map(|membership| membership.membership_id.clone())
            .collect()
    }

    /// The memberships a return of this person can bring back, each with every hold on it. The
    /// RataHQ account always comes back; the adjudicators name the others, and every hold that
    /// is to end. None is lifted here. One whose listed unlink still waits is not theirs any more.
    pub fn returnable_memberships(&self, subject: &SubjectId) -> Vec<ReturnedMembership> {
        self.memberships_of(subject)
            .filter(|held| held.state.is_pair_reserving() && !held.link.unlink_listed)
            .map(|membership| ReturnedMembership {
                membership: membership.membership_id.clone(),
                holds: membership.holds(),
                names_held: self.names_held(membership),
                lifted: BTreeSet::new(),
            })
            .collect()
    }

    /// The account names of `membership` that a decision other than the present compromise
    /// quarantined. A return leaves them so.
    fn names_held(&self, membership: &MembershipRecord) -> BTreeSet<BindingId> {
        let by_compromise = self
            .persons
            .get(&membership.subject)
            .map(|person| &person.compromise_held_names);
        let live = self
            .live_bindings_of(&membership.membership_id)
            .into_iter()
            .filter(|id| {
                self.bindings
                    .get(id)
                    .is_some_and(|name| name.state == BindingState::Quarantined)
            });
        let left = membership
            .departure
            .iter()
            .flat_map(|leave| &leave.bindings)
            .filter(|(_, state)| **state == BindingState::Quarantined)
            .map(|(id, _)| id.clone());
        live.chain(left)
            .filter(|id| {
                self.bindings.get(id).is_some_and(is_account_name)
                    && !by_compromise.is_some_and(|names| names.contains(id))
            })
            .collect()
    }

    pub fn open_return(&self, subject: &SubjectId) -> Option<&OpenReturn> {
        match &self.recovery_attempts.get(subject)?.basis {
            RecoveryBasis::Return(open) => Some(open),
            RecoveryBasis::Code { .. } => None,
        }
    }

    /// Whether the person came back by a completed return and has no recovery codes since: it
    /// ended all they had.
    pub fn returned_without_codes(&self, subject: &SubjectId) -> bool {
        self.persons
            .get(subject)
            .is_some_and(|person| person.closed_access.is_some())
            && !self
                .memberships_of(subject)
                .any(|held| self.recovery_codes.contains_key(&held.membership_id))
    }

    /// The person's open return, or else the last one that was stopped.
    pub fn return_status(&self, subject: &SubjectId, now: u64) -> Option<ReturnStatus> {
        if let Some(open) = self.open_return(subject) {
            return Some(ReturnStatus {
                return_id: open.return_id.clone(),
                state: open.state(now),
                wait_until: open.wait_until,
                use_until: open.use_until,
            });
        }
        let stopped = self.persons.get(subject)?.stopped_return.as_ref()?;
        Some(ReturnStatus {
            return_id: stopped.return_id.clone(),
            state: ReturnState::Stopped,
            wait_until: None,
            use_until: None,
        })
    }

    /// How many returns are in which state.
    pub fn return_counts(&self, now: u64) -> ReturnCounts {
        let mut counts = ReturnCounts::default();
        for (_, attempt) in self.recovery_attempts.sorted_iter() {
            if let RecoveryBasis::Return(open) = &attempt.basis {
                *match open.state(now) {
                    ReturnState::NoticeDue => &mut counts.notice_due,
                    ReturnState::Waiting => &mut counts.waiting,
                    ReturnState::Ready => &mut counts.ready,
                    ReturnState::Expired | ReturnState::Stopped => &mut counts.expired,
                } += 1;
                let age = now.saturating_sub(attempt.begun_at);
                if open.state(now) == ReturnState::NoticeDue {
                    counts.notice_due_age = counts.notice_due_age.max(age);
                }
                counts.overruling_new +=
                    u64::from(open.overrules.is_some() && age < NEW_RETURN_SECONDS);
            }
        }
        counts.stopped = self
            .persons
            .sorted_iter()
            .filter(|(subject, person)| {
                person
                    .stopped_return
                    .as_ref()
                    .is_some_and(|stopped| !stopped.expired)
                    && self.open_return(subject).is_none()
            })
            .count() as u64;
        counts
    }

    /// Approve the return another adjudicator proposed. The person becomes recovery-held and
    /// every session of theirs ends; their codes, passkeys and sign-ins stay, so that a false
    /// claim costs the owner nothing and the owner can object. Outstanding invitations are
    /// withdrawn.
    ///
    /// The approver is neither the proposer nor anybody who recorded the compromise, and got the
    /// same request from the person as the proposer. Whether the person's account can be
    /// returned is proved again here. Every hold that is to end is named, and history lists the
    /// RataHQ account and the approved memberships with all their holds.
    ///
    /// A return that goes on after an objection names the stopped one. It quarantines every
    /// provider sign-in the person has left. If it is stopped or expires they stay so. No command
    /// of the service restores one: what is left is a new return.
    pub fn approve_return(
        &mut self,
        cap: &RoleCapability,
        approval: ReturnApproval<'_>,
        approver_reason_class: &str,
        now: u64,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            register.transact(|working| {
                working.apply_approve_return(cap, approval, approver_reason_class, now)
            })
        })
    }

    /// Whether both adjudicators have to record how they checked the person: nobody can be told,
    /// or the contact on record may be the one of the product that ended the last sign-in, or
    /// there never was a sign-in that ties the account to a person.
    pub fn needs_both_checks(
        &self,
        subject: &SubjectId,
        contact: ReturnContact,
        ground: ReturnGround,
    ) -> bool {
        contact.is_missing()
            || ground == ReturnGround::NoSignIn
            || !self.superseded_alone(subject).is_empty()
            || self.sign_ins_ever_of(subject).next().is_none()
    }

    /// Whether `approval` could be approved now, as far as its approver does not matter. For the
    /// owning service when the proposal is filed: nothing changes here, and
    /// [`Self::approve_return`] proves all of it again.
    pub fn check_return_proposal(
        &self,
        approval: &ReturnApproval<'_>,
        now: u64,
    ) -> Result<(), IdentityError> {
        let ground = self.return_ground(approval.subject)?;
        self.require_approvable(approval, ground, now).map(|_| ())
    }

    /// What a return needs whoever approves it. Answers the RataHQ account and the approved
    /// memberships, with all their holds and those that are lifted.
    fn require_approvable(
        &self,
        approval: &ReturnApproval<'_>,
        ground: ReturnGround,
        now: u64,
    ) -> Result<Vec<ReturnedMembership>, IdentityError> {
        let subject = approval.subject;
        let person = self
            .persons
            .get(subject)
            .ok_or_else(|| refused(ReturnRefusal::NotEligible))?;
        if approval.proposer_check.is_none()
            && self.needs_both_checks(subject, approval.contact, ground)
        {
            return Err(refused(ReturnRefusal::CheckMissing));
        }
        if approval.superseded != &self.superseded_alone(subject) {
            return Err(refused(ReturnRefusal::SupersededNotNamed));
        }
        if self.is_old_sign_in(subject, approval.request) {
            return Err(refused(ReturnRefusal::OldSignIn));
        }
        // One id names one return, and one login completes one.
        if self
            .persons
            .unordered_iter()
            .any(|(_, person)| person.returns.contains(approval.return_id))
        {
            return Err(refused(ReturnRefusal::IdUsed));
        }
        if self
            .recovery_attempts
            .unordered_iter()
            .any(|(_, attempt)| match &attempt.basis {
                RecoveryBasis::Return(open) => &open.request == approval.request,
                RecoveryBasis::Code { .. } => false,
            })
        {
            return Err(refused(ReturnRefusal::AlreadyOpen));
        }
        let stopped = person
            .stopped_return
            .as_ref()
            .filter(|stopped| !stopped.expired);
        match (approval.overrules, stopped) {
            (Some(overruled), Some(stopped)) if overruled == &stopped.return_id => {}
            (Some(_), _) => return Err(refused(ReturnRefusal::OverrulesOther)),
            (None, Some(stopped))
                if now < stopped.stopped_at.saturating_add(RETURN_COOLDOWN_SECONDS) =>
            {
                return Err(refused(ReturnRefusal::Cooldown));
            }
            (None, _) => {}
        }
        for id in approval.memberships {
            if !self.memberships.get(id).is_some_and(|membership| {
                &membership.subject == subject
                    && membership.state.is_pair_reserving()
                    && !membership.link.unlink_listed
                    && membership.participation_epoch == person.participation.epoch
            }) {
                return Err(refused(ReturnRefusal::MembershipNotEligible));
            }
        }
        let accounts: BTreeSet<MembershipId> = self
            .core_memberships_of(subject)
            .filter(|membership| membership.state.is_pair_reserving())
            .map(|membership| membership.membership_id.clone())
            .collect();
        let returned: Vec<ReturnedMembership> = accounts
            .union(approval.memberships)
            .filter_map(|id| self.memberships.get(id))
            .map(|membership| ReturnedMembership {
                membership: membership.membership_id.clone(),
                holds: membership.holds(),
                names_held: self.names_held(membership),
                lifted: approval
                    .lifted
                    .iter()
                    .filter(|(id, _)| id == &membership.membership_id)
                    .map(|(_, hold)| *hold)
                    .collect(),
            })
            .collect();
        // Of a product's membership only the returned person decides whether they leave it.
        if approval.lifted.iter().any(|(id, hold)| {
            !returned
                .iter()
                .any(|returned| &returned.membership == id && returned.holds.contains(hold))
                || (*hold == ReturnHold::Leaving && !accounts.contains(id))
        }) {
            return Err(refused(ReturnRefusal::HoldNotThere));
        }
        if returned.iter().any(|returned| {
            accounts.contains(&returned.membership)
                && returned.holds.contains(&ReturnHold::Leaving)
                && !returned.lifted.contains(&ReturnHold::Leaving)
        }) {
            return Err(refused(ReturnRefusal::LeaveNotNamed));
        }
        // Last, because it reads every sign-in there is.
        if self.request_is_in_use(approval.request) {
            return Err(refused(ReturnRefusal::AccountInUse));
        }
        Ok(returned)
    }

    /// Whether the provider account that `request` names is bound to somebody, so that no return
    /// can be completed with it.
    pub fn request_is_in_use(&self, request: &ReturnCommitment) -> bool {
        self.bindings.unordered_iter().any(|(_, binding)| {
            binding.state.holds_reservation() && self.commits_to(request, binding)
        })
    }

    fn apply_approve_return(
        &mut self,
        cap: &RoleCapability,
        approval: ReturnApproval<'_>,
        approver_reason_class: &str,
        now: u64,
    ) -> Result<(), IdentityError> {
        // Refuses a proposer who approves alone, and journals both.
        self.record_dual_control_approval(
            cap,
            DualControlApproval {
                proposal: approval.return_id.as_str(),
                action: "return",
                case: None,
                proposer: approval.proposer,
                proposer_reason_class: approval.proposer_reason_class,
            },
            approver_reason_class,
        )?;
        let subject = approval.subject;
        let ground = self.return_ground(subject)?;
        let person = self.person_mut(subject)?.clone();
        let conflicted_adjudicators: Vec<ActorRef> =
            person.compromise_recorders.iter().cloned().collect();
        let approver = cap.actor().actor_ref;
        if conflicted_adjudicators.contains(&approver)
            || self.is_listed_recorder(subject, &approver)
        {
            return Err(IdentityError::RecoveryAdjudicatorConflict);
        }
        if approval.request != approval.confirmed_request {
            return Err(refused(ReturnRefusal::RequestMismatch));
        }
        // Whoever took the only sign-in away could otherwise give the account to anybody.
        if self
            .sign_ins_behind(subject, History::Anybody)
            .iter()
            .any(|binding| binding.taken_by.contains(&approver))
            || self
                .memberships_behind(subject, History::Anybody)
                .into_iter()
                .filter_map(|id| self.memberships.get(id))
                .any(|membership| membership.superseded_alone_by.as_ref() == Some(&approver))
        {
            return Err(IdentityError::RecoveryAdjudicatorConflict);
        }
        if approval.approver_check.is_none()
            && self.needs_both_checks(subject, approval.contact, ground)
        {
            return Err(refused(ReturnRefusal::CheckMissing));
        }
        let returned = self.require_approvable(&approval, ground, now)?;

        self.withdraw_invitations_of(cap, subject, "return-withdrew-invitation")?;
        if approval.overrules.is_some() {
            self.close_sign_ins(
                cap,
                subject,
                BindingTransition::Quarantine,
                "return-overruled-sign-in",
            )?;
        }
        let person_epoch =
            self.change_control(cap, subject, ControlState::RecoveryHeld, "return-approved")?;
        self.person_mut(subject)?
            .returns
            .insert(approval.return_id.clone());
        let memberships = returned
            .iter()
            .filter_map(|returned| {
                let membership = self.memberships.get(&returned.membership)?;
                Some((
                    returned.membership.clone(),
                    ApprovedMembership {
                        membership_epoch: membership.membership_epoch,
                        lifted: returned.lifted.clone(),
                    },
                ))
            })
            .collect();
        let deadlines = approval
            .contact
            .is_missing()
            .then(|| deadlines(now))
            .transpose()?;
        self.recovery_attempts.insert(
            subject.clone(),
            RecoveryAttempt {
                begun_at: now,
                prior_control: person.control,
                contested_at: None,
                contested_through: None,
                conflicted_adjudicators,
                basis: RecoveryBasis::Return(OpenReturn {
                    return_id: approval.return_id.clone(),
                    ground,
                    request: approval.request.clone(),
                    approved_by: approver,
                    memberships,
                    wait_began: deadlines.map(|_| WaitBegan::ApprovedWithoutContact),
                    wait_until: deadlines.map(|(wait_until, _)| wait_until),
                    use_until: deadlines.map(|(_, use_until)| use_until),
                    overrules: approval.overrules.cloned(),
                    sign_in_taken: false,
                    code_shown_to: BTreeMap::new(),
                }),
            },
        );
        self.append(
            cap,
            IdentityEventKind::ReturnApproved {
                return_id: approval.return_id.clone(),
                ground,
                contact: approval.contact,
                proposer_check: approval.proposer_check,
                approver_check: approval.approver_check,
                memberships: returned,
                superseded: approval.superseded.clone(),
                overrules: approval.overrules.cloned(),
                wait_until: deadlines.map(|(wait_until, _)| wait_until),
            },
            EventRefs {
                subject: Some(subject.clone()),
                person_epoch: Some(person_epoch),
                ..EventRefs::default()
            },
            approver_reason_class,
            DependencyFence::NONE,
        )
    }

    /// Record that this adjudicator makes the notice of an open return, for which the owning
    /// service shows them the objection code. They may do so again.
    pub fn make_return_notice(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        return_id: &ReturnId,
        now: u64,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            require_capability(
                cap,
                &[IdentityActorRole::IdentityAdjudicator],
                "make-return-notice",
            )?;
            register.require_open_return(subject, return_id)?;
            register.require_sequence_headroom(1)?;
            if let Some(RecoveryBasis::Return(open)) = register
                .recovery_attempts
                .get_mut(subject)
                .map(|attempt| &mut attempt.basis)
            {
                open.code_shown_to.insert(cap.actor().actor_ref, now);
            }
            register.append(
                cap,
                IdentityEventKind::ReturnNoticeMade {
                    return_id: return_id.clone(),
                    at: now,
                },
                EventRefs {
                    subject: Some(subject.clone()),
                    ..EventRefs::default()
                },
                "return-notice-made",
                DependencyFence::NONE,
            )
        })
    }

    /// Make the notice, if nobody did yet, and record it.
    #[cfg(test)]
    pub(crate) fn tell_of_return(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        return_id: &ReturnId,
        now: u64,
    ) -> Result<(), IdentityError> {
        if self
            .open_return(subject)
            .is_some_and(|open| open.code_shown_to.is_empty())
        {
            self.make_return_notice(cap, subject, return_id, now)?;
        }
        self.record_return_notice(cap, subject, return_id, now)
    }

    /// Record, once, that the person was told of the return. The wait starts now.
    pub fn record_return_notice(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        return_id: &ReturnId,
        now: u64,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            require_capability(
                cap,
                &[IdentityActorRole::IdentityAdjudicator],
                "record-return-notice",
            )?;
            let begun_at = register.require_open_return(subject, return_id)?.0;
            let at = now.max(begun_at);
            let (wait_until, use_until) = deadlines(at)?;
            register.require_sequence_headroom(1)?;
            let open = match register
                .recovery_attempts
                .get(subject)
                .map(|attempt| &attempt.basis)
            {
                Some(RecoveryBasis::Return(open)) if open.wait_until.is_none() => open.clone(),
                _ => return Err(refused(ReturnRefusal::NoticeRecorded)),
            };
            if open.code_shown_to.is_empty() {
                return Err(refused(ReturnRefusal::NoticeNotMade));
            }
            if let Some(attempt) = register.recovery_attempts.get_mut(subject) {
                attempt.basis = RecoveryBasis::Return(OpenReturn {
                    wait_began: Some(WaitBegan::NoticeRecorded {
                        by: cap.actor().actor_ref,
                        at,
                    }),
                    wait_until: Some(wait_until),
                    use_until: Some(use_until),
                    ..open
                });
            }
            register.append(
                cap,
                IdentityEventKind::ReturnNoticeRecorded {
                    return_id: return_id.clone(),
                    wait_until,
                    use_until,
                },
                EventRefs {
                    subject: Some(subject.clone()),
                    ..EventRefs::default()
                },
                "return-notice-recorded",
                DependencyFence::NONE,
            )
        })
    }

    /// Stop an open return, at any time before it is completed. One adjudicator is enough:
    /// it only takes the return away, and the person's control is again what it was.
    /// [`RETURN_EXPIRED`] as the reason closes one whose time passed, and nothing else.
    pub fn stop_return(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        return_id: &ReturnId,
        reason_class: &str,
        now: u64,
    ) -> Result<(), IdentityError> {
        self.preflighted(|register| {
            require_capability(
                cap,
                &[IdentityActorRole::IdentityAdjudicator],
                "stop-return",
            )?;
            let open = register.require_open_return(subject, return_id)?.1;
            let (state, taken) = (open.state(now), open.sign_in_taken);
            let expired = reason_class == RETURN_EXPIRED;
            if expired && state != ReturnState::Expired {
                return Err(refused(ReturnRefusal::NotExpired));
            }
            register.apply_stop_return(
                cap,
                subject,
                ReturnStopper::Adjudicator,
                reason_class,
                expired && !taken,
                now,
            )
        })
    }

    /// Stop an open return for whoever presents its objection code, which the owning service has
    /// checked. The code alone is enough, because no sign-in of a compromised person works. It
    /// gives no access, and a person's control is again what it was.
    pub fn object_to_return(
        &mut self,
        _authority: &ConstitutionalBootstrap,
        return_id: &ReturnId,
        now: u64,
    ) -> Result<(), IdentityError> {
        let subject = self
            .open_return_by_id(return_id)
            .map(|(subject, _)| subject.clone())
            .ok_or_else(|| refused(ReturnRefusal::NotOpen))?;
        let digest = Sha256::digest(format!("return-objection|{return_id}").as_bytes());
        let objector = RoleCapability::of_objection_code(ActorRef::new(format!(
            "objection-code-{}",
            &hex::encode(digest)[..32]
        ))?);
        self.preflighted(|register| {
            register.apply_stop_return(
                &objector,
                &subject,
                ReturnStopper::SomebodyWithObjectionCode,
                "return-objected",
                false,
                now,
            )
        })
    }

    fn require_open_return(
        &self,
        subject: &SubjectId,
        return_id: &ReturnId,
    ) -> Result<(u64, &OpenReturn), IdentityError> {
        self.recovery_attempts
            .get(subject)
            .and_then(|attempt| match &attempt.basis {
                RecoveryBasis::Return(open) if &open.return_id == return_id => {
                    Some((attempt.begun_at, open))
                }
                _ => None,
            })
            .ok_or_else(|| refused(ReturnRefusal::NotOpen))
    }

    /// The person's open return ends without giving access.
    pub(super) fn apply_stop_return(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        by: ReturnStopper,
        reason_class: &str,
        expired: bool,
        now: u64,
    ) -> Result<(), IdentityError> {
        let OpenReturn {
            return_id,
            code_shown_to,
            ..
        } = self
            .open_return(subject)
            .cloned()
            .ok_or_else(|| refused(ReturnRefusal::NotOpen))?;
        let prior_control = self
            .recovery_attempts
            .get(subject)
            .map(|attempt| attempt.prior_control)
            .ok_or_else(|| refused(ReturnRefusal::NotOpen))?;
        self.require_sequence_headroom(2)?;
        let person_epoch = self.change_control(cap, subject, prior_control, reason_class)?;
        self.recovery_attempts.remove(subject);
        self.person_mut(subject)?.stopped_return = Some(StoppedReturn {
            return_id: return_id.clone(),
            stopped_at: now,
            expired,
            by,
            code_shown_to,
        });
        self.append(
            cap,
            IdentityEventKind::ReturnStopped { return_id, by },
            EventRefs {
                subject: Some(subject.clone()),
                person_epoch: Some(person_epoch),
                ..EventRefs::default()
            },
            reason_class,
            DependencyFence::NONE,
        )?;
        self.settle_waiting_unlinks(cap);
        Ok(())
    }

    /// Complete the return that waits for exactly this provider account, with a fresh
    /// RataHQ-level login by it. No adjudicator can: the login is the only way.
    ///
    /// All or nothing. Every earlier provider sign-in, passkey, recovery code and invitation of
    /// the person ends for good, the login becomes their sign-in, and their control is current
    /// again. The RataHQ account and the memberships approved by name come back, with their
    /// application's own account names, except where an adjudicator decided something about one
    /// after the approval. A hold that the approval does not lift by name stays. Ended
    /// memberships stay ended. An open leave of the RataHQ account is cancelled; about any other
    /// the person decides with [`Self::decide_open_leave`].
    ///
    /// Refused once one person alone took a sign-in of this person away since the approval.
    pub fn complete_return(
        &mut self,
        verified: VerifiedProviderLogin,
        now: u64,
    ) -> Result<ReturnCompletion, IdentityError> {
        self.preflighted(|register| {
            register.transact(|working| {
                let done = working.apply_complete_return(verified, now)?;
                let subject = working.memberships.get(&done.membership);
                if let Some(subject) = subject.map(|account| account.subject.clone()) {
                    working.check_start_rules_of(&subject)?;
                }
                Ok(done)
            })
        })
    }

    fn apply_complete_return(
        &mut self,
        verified: VerifiedProviderLogin,
        now: u64,
    ) -> Result<ReturnCompletion, IdentityError> {
        let request = self.return_commitment(&verified, now)?;
        let (subject, open) = self
            .recovery_attempts
            .sorted_iter()
            .find_map(|(subject, attempt)| match &attempt.basis {
                RecoveryBasis::Return(open) if open.request == request => {
                    Some((subject.clone(), open.clone()))
                }
                _ => None,
            })
            .ok_or_else(|| refused(ReturnRefusal::NotOpen))?;
        match open.state(now) {
            ReturnState::Ready => {}
            ReturnState::NoticeDue => return Err(refused(ReturnRefusal::NoticeDue)),
            ReturnState::Waiting => return Err(refused(ReturnRefusal::Waiting)),
            ReturnState::Expired => return Err(refused(ReturnRefusal::Expired)),
            ReturnState::Stopped => return Err(refused(ReturnRefusal::NotOpen)),
        }
        let person = self.person_mut(&subject)?.clone();
        if person.control != ControlState::RecoveryHeld {
            return Err(refused(ReturnRefusal::NotOpen));
        }
        self.require_returnable(&person)?;
        if open.sign_in_taken {
            return Err(refused(ReturnRefusal::SignInTaken));
        }
        if !self.lacks_sign_in(&subject, open.ground) {
            return Err(refused(ReturnRefusal::SignInWorks));
        }
        if self.is_old_sign_in(&subject, &request) {
            return Err(refused(ReturnRefusal::OldSignIn));
        }
        if self.provider_principal_bound(&verified) {
            return Err(refused(ReturnRefusal::AccountInUse));
        }
        let closed: BTreeSet<ReturnCommitment> = self
            .sign_ins_ever_of(&subject)
            .filter_map(|binding| match &binding.key {
                BindingKey::ExternalPrincipal(principal) => {
                    Some(ReturnCommitment::of(&self.handle_key, principal))
                }
                BindingKey::ApplicationAccount(_) => None,
            })
            // Of an account that was somebody else's, not what signs that person in elsewhere.
            .chain(self.idle_sign_ins_behind(&subject))
            .chain(self.closed_sign_ins(&subject).into_iter().cloned())
            .collect();
        // What nobody decided about since the approval, before anything here changes it: the
        // state each comes back in, and the leaves of the RataHQ account that end.
        let mut reactivated: Vec<(MembershipId, MembershipState)> = Vec::new();
        let mut cancelled = BTreeSet::new();
        let mut renamed = Vec::new();
        for (id, approved) in &open.memberships {
            let membership = self
                .memberships
                .get(id)
                .filter(|membership| membership.subject == subject)
                .ok_or_else(|| refused(ReturnRefusal::MembershipNotEligible))?;
            if unchanged(approved, membership) {
                let stays =
                    |hold| membership.holds().contains(&hold) && !approved.lifted.contains(&hold);
                reactivated.push((
                    id.clone(),
                    if stays(ReturnHold::Suspended) {
                        MembershipState::Suspended
                    } else if stays(ReturnHold::Restricted) {
                        MembershipState::Restricted
                    } else {
                        MembershipState::Active
                    },
                ));
                if approved.lifted.contains(&ReturnHold::Leaving) {
                    cancelled.insert(id.clone());
                }
                renamed.push(id.clone());
            }
        }

        // A leave that nobody named, such as one the removals list began again.
        if self.core_memberships_of(&subject).any(|account| {
            account.state == MembershipState::Leaving && !cancelled.contains(&account.membership_id)
        }) {
            return Err(refused(ReturnRefusal::LeaveNotNamed));
        }

        // Its own quarantine is all that a compromise gives back; without one there is none.
        let mut names = person.compromise_held_names.clone();

        let digest = Sha256::digest(format!("return|{}", open.return_id).as_bytes());
        let claimant = RoleCapability::subject_controller(ActorRef::new(format!(
            "subject-return-{}",
            &hex::encode(digest)[..32]
        ))?);
        let approver = RoleCapability::of_approved_return(open.approved_by.clone());

        self.end_all_access(
            &claimant,
            &subject,
            "return-closed-sign-in",
            "return-completed",
            now,
        )?;

        let person_epoch = self.change_control(
            &claimant,
            &subject,
            ControlState::Controlled,
            "return-completed",
        )?;
        self.recovery_attempts.remove(&subject);
        // Its account names come back with a cancelled leave; the provider sign-ins ended above.
        let leaves: BTreeSet<String> = cancelled
            .iter()
            .filter_map(|id| self.memberships.get(id)?.departure_id().map(str::to_owned))
            .collect();
        let held_before: BTreeSet<BindingId> = cancelled
            .iter()
            .flat_map(|id| self.live_bindings_of(id))
            .collect();
        let cancelled_leaves = self.reopen_leaves(
            &claimant,
            &merge::SplitAccess::default(),
            &leaves,
            Some(&cancelled),
            None,
            now,
        )?;
        if !person.compromise_recorders.is_empty() {
            // Names that a leave had ended, and that the compromise suspended with their account.
            for id in &cancelled {
                names.extend(self.live_bindings_of(id).into_iter().filter(|name| {
                    self.bindings
                        .get(name)
                        .is_some_and(|name| is_account_name(name) && name.added_through.is_some())
                        && !held_before.contains(name)
                }));
            }
        }
        self.fence_binding_epochs(&claimant, &subject, person_epoch, "return-completed")?;

        let application = verified.application.clone();
        let account = match self
            .pair_reservations
            .get(&pair_key(&subject, &application))
        {
            Some(account) => account.clone(),
            None => {
                let tenant = self.owning_tenant(&application)?;
                let account = self.open_membership(
                    &claimant,
                    &subject,
                    &application,
                    &tenant,
                    &person.participation.epoch,
                    MembershipState::Provisional,
                    CreationRoute::Oauth,
                )?;
                reactivated.push((account.clone(), MembershipState::Active));
                account
            }
        };
        for (id, back) in reactivated {
            self.bring_back(&claimant, &approver, &id, back)?;
        }
        for membership in self
            .memberships_of(&subject)
            .filter(|membership| membership.state == MembershipState::Leaving)
            .map(|membership| membership.membership_id.clone())
            .collect::<Vec<_>>()
        {
            if let Some(leave) = self
                .memberships
                .get_mut(&membership)
                .and_then(|membership| membership.departure.as_mut())
            {
                leave.person_decides = true;
            }
        }
        for id in renamed {
            for binding in self.live_bindings_of(&id) {
                if names.contains(&binding) {
                    self.settle_binding(
                        &approver,
                        &binding,
                        BindingTransition::Restore,
                        "return-completed",
                    )?;
                }
            }
        }
        let binding = self.attach_binding(
            &claimant,
            &account,
            BindingKey::ExternalPrincipal(verified.principal),
            Some(verified.sign_in_route),
            ProofClass::ProviderAssertion,
            BindingCause::Recovery,
            BindingState::Active,
        )?;
        // The person has control again, which settles who took an old one away. Of somebody merged
        // into them it stays known: a split may separate that person again.
        let settled: Vec<BindingId> = self
            .memberships_of(&subject)
            .flat_map(|membership| self.provider_bindings_of(&membership.membership_id))
            .filter(|old| !old.taken_by.is_empty())
            .map(|old| old.binding_id.clone())
            .collect();
        for old in settled {
            if let Some(old) = self.bindings.get_mut(&old) {
                old.taken_by.clear();
            }
        }
        for id in self.superseded_alone(&subject) {
            if let Some(ended) = self.memberships.get_mut(&id) {
                ended.superseded_alone_by = None;
            }
        }
        self.record_closure(&subject, true)?;
        let closed_access = &mut self.person_mut(&subject)?.closed_access;
        let mut through = BTreeSet::from([binding.clone()]);
        let mut leaves = cancelled_leaves.clone();
        if let Some(earlier) = closed_access.take() {
            through.extend(earlier.through);
            leaves.extend(earlier.cancelled_leaves);
        }
        *closed_access = Some(ClosedAccess {
            at_epoch: person_epoch,
            through,
            sign_ins: closed,
            cancelled_leaves: leaves,
        });
        let membership_state = self
            .memberships
            .get(&account)
            .map(|membership| membership.state)
            .ok_or_else(|| refused(ReturnRefusal::MembershipNotEligible))?;
        self.append(
            &claimant,
            IdentityEventKind::ReturnCompleted {
                return_id: open.return_id.clone(),
                account_state: membership_state,
            },
            EventRefs {
                subject: Some(subject),
                application: Some(application.clone()),
                membership: Some(account.clone()),
                binding: Some(binding.clone()),
                person_epoch: Some(person_epoch),
                ..EventRefs::default()
            },
            "return-completed",
            DependencyFence::NONE,
        )?;
        self.settle_waiting_unlinks(&claimant);
        Ok(ReturnCompletion {
            return_id: open.return_id,
            application,
            membership: account,
            membership_state,
            binding,
            cancelled_leaves,
        })
    }

    /// An approved membership becomes `back`. What it was before a compromise is settled now. A
    /// product's membership that is leaving stays so, and takes the state `back` if its person
    /// cancels the leave.
    fn bring_back(
        &mut self,
        claimant: &RoleCapability,
        approver: &RoleCapability,
        id: &MembershipId,
        back: MembershipState,
    ) -> Result<(), IdentityError> {
        let Some(membership) = self.memberships.get_mut(id) else {
            return Ok(());
        };
        if membership.state == MembershipState::Leaving {
            membership.before_compromise = None;
            if let Some(leave) = &mut membership.departure {
                leave.before = back;
                leave.suspended_during_leave = false;
            }
            return Ok(());
        }
        let step = match (membership.state, back) {
            (MembershipState::Provisional, MembershipState::Active) => {
                Some((claimant, MembershipTransition::Activate))
            }
            (MembershipState::Suspended, MembershipState::Active) => {
                Some((approver, MembershipTransition::Reactivate))
            }
            (MembershipState::Suspended, MembershipState::Restricted) => {
                Some((approver, MembershipTransition::ReactivateRestricted))
            }
            (MembershipState::Restricted, MembershipState::Active) => {
                Some((approver, MembershipTransition::Unrestrict))
            }
            _ => None,
        };
        if let Some((cap, transition)) = step {
            self.transition_membership(cap, id, transition, "return-completed")?;
        } else {
            membership.before_compromise = None;
        }
        Ok(())
    }

    /// The leaves that a returned person found begun and has not decided about, for a session
    /// that may decide.
    pub fn leaves_to_decide(&self, cap: &SubjectCapability) -> Vec<&MembershipRecord> {
        if self
            .require_subject(cap, "decide-open-leave", &cap.subject)
            .is_err()
            || !self.is_ratahq_core_session(cap)
        {
            return Vec::new();
        }
        self.memberships_of(&cap.subject)
            .filter(|held| {
                held.state == MembershipState::Leaving
                    && held
                        .departure
                        .as_ref()
                        .is_some_and(|leave| leave.person_decides)
            })
            .collect()
    }

    /// A returned person finishes or cancels a leave they found begun and not finished, from a
    /// RataHQ-level session with a fresh confirmation of a leave. Cancelling gives the
    /// membership the state it would have without the leave, with every later hold, and brings
    /// no provider sign-in back that the return closed.
    pub fn decide_open_leave(
        &mut self,
        cap: &SubjectCapability,
        membership: &MembershipId,
        decision: LeaveDecision,
    ) -> Result<DecidedLeave, IdentityError> {
        self.preflighted(|register| {
            register.transact(|working| {
                working.require_subject(cap, "decide-open-leave", &cap.subject)?;
                if !working.is_ratahq_core_session(cap) {
                    return Err(IdentityError::SubjectCapabilityRefused {
                        reason: "deciding about an open leave requires a RataHQ-level session",
                    });
                }
                working.require_step_up(cap, crate::subject::StepUpAction::Leave)?;
                let leave = working
                    .memberships
                    .get(membership)
                    .filter(|held| {
                        held.subject == cap.subject && held.state == MembershipState::Leaving
                    })
                    .and_then(|held| held.departure.as_ref())
                    .filter(|leave| leave.person_decides)
                    .map(|leave| leave.id.clone())
                    .ok_or_else(|| refused(ReturnRefusal::NoLeaveToDecide))?;
                let mut cancelled = CancelledLeaves::new();
                match decision {
                    LeaveDecision::Finish => {
                        working.apply_leave_or_close(
                            &cap.role,
                            membership,
                            MembershipTransition::CloseTermination,
                            "returned-person-finished-leave",
                            None,
                        )?;
                    }
                    LeaveDecision::Cancel => {
                        cancelled = working.reopen_leaves(
                            &cap.role,
                            &merge::SplitAccess::default(),
                            &BTreeSet::from([leave]),
                            Some(&BTreeSet::from([membership.clone()])),
                            None,
                            cap.authenticated_at(),
                        )?;
                        // An older copy still has it open, so it stays known.
                        if let Some(closed) = &mut working.person_mut(&cap.subject)?.closed_access {
                            closed.cancelled_leaves.extend(cancelled.clone());
                        }
                    }
                }
                let state = working
                    .memberships
                    .get(membership)
                    .map(|held| held.state)
                    .ok_or_else(|| refused(ReturnRefusal::NoLeaveToDecide))?;
                Ok(DecidedLeave { state, cancelled })
            })
        })
    }

    /// End every provider sign-in, passkey, recovery code and invitation of the person for good.
    pub(super) fn end_all_access(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        sign_in_reason: &str,
        reason_class: &str,
        now: u64,
    ) -> Result<(), IdentityError> {
        self.close_sign_ins(cap, subject, BindingTransition::Revoke, sign_in_reason)?;
        self.clear_departure_passkeys_for_recovery(subject, now);
        // Kept expired-removal records of a person merged into `subject` stay under that merged
        // person: a later split may say they are another person, and one person's return must not
        // end another person's key. Later erasure covers such records.
        if self.has_usable_passkeys(subject, now) {
            self.end_passkeys(
                cap,
                subject,
                passkeys::PasskeyEnd::Recovery(reason_class, now),
            )?;
        } else {
            self.drop_expired_passkeys_for_recovery(subject, now);
        }
        let codes: Vec<MembershipId> = self
            .memberships_of(subject)
            .map(|membership| membership.membership_id.clone())
            .filter(|membership| self.recovery_codes.contains_key(membership))
            .collect();
        for membership in codes {
            self.remove_recovery_codes(&membership);
            self.append(
                cap,
                IdentityEventKind::RecoveryCodesRevoked,
                EventRefs {
                    subject: Some(subject.clone()),
                    membership: Some(membership),
                    ..EventRefs::default()
                },
                reason_class,
                DependencyFence::NONE,
            )?;
        }
        self.withdraw_invitations_of(cap, subject, "return-withdrew-invitation")
    }

    /// Apply `transition` to every provider sign-in of the person that admits it. A revocation
    /// also ends a sign-in that could still finish a departure; the departure itself stands.
    fn close_sign_ins(
        &mut self,
        cap: &RoleCapability,
        subject: &SubjectId,
        transition: BindingTransition,
        reason_class: &str,
    ) -> Result<(), IdentityError> {
        let held: Vec<(BindingId, BindingState, Option<BindingFence>)> = self
            .memberships_of(subject)
            .flat_map(|membership| self.provider_bindings_of(&membership.membership_id))
            .map(|binding| (binding.binding_id.clone(), binding.state, binding.fenced_by))
            .collect();
        for (id, state, fence) in held {
            if next_binding_state(state, transition).is_some() {
                self.settle_binding(cap, &id, transition, reason_class)?;
            } else if transition == BindingTransition::Revoke
                && fence == Some(BindingFence::Departure)
            {
                self.end_departure_sign_in(cap, &id, BindingFence::Return)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "register_return_orders.rs"]
mod orders;

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::{super::test_support::*, *};
    use crate::{
        account_return::{PersonCheck, ReturnContact},
        person::PersonDisposition,
    };

    /// RataHQ itself in these tests; [`APP_A`] is a product.
    const CORE: &str = APP_B;
    const NOW: u64 = tokens::NOW;
    /// When the notice is recorded, the wait is over, and the time to complete is over.
    const TOLD: u64 = NOW + 3_600;
    const READY: u64 = TOLD + RETURN_WAIT_SECONDS;
    const OVER: u64 = READY + RETURN_USE_SECONDS;
    /// The provider account a person comes back with.
    const NEW: &str = "sub-new";

    fn id(value: &str) -> ReturnId {
        ReturnId::new(value).unwrap()
    }

    /// Two adjudicators besides [`adjudicator`], who records compromises here.
    fn approver() -> RoleCapability {
        other_adjudicator()
    }

    fn proposer() -> ActorRef {
        ActorRef::new("adjudicator-third").unwrap()
    }

    /// What two adjudicators decide, to be changed by each test.
    #[derive(Clone)]
    struct Asked {
        id: ReturnId,
        subject: SubjectId,
        request: ReturnCommitment,
        confirmed: ReturnCommitment,
        memberships: BTreeSet<MembershipId>,
        superseded: BTreeSet<MembershipId>,
        lifted: BTreeSet<(MembershipId, ReturnHold)>,
        contact: ReturnContact,
        proposer: ActorRef,
        checks: (Option<PersonCheck>, Option<PersonCheck>),
        overrules: Option<ReturnId>,
    }

    fn asked(register: &IdentityRegister, name: &str, who: &str) -> Asked {
        let request = commitment(register, NEW);
        Asked {
            id: id(name),
            subject: subject(who),
            confirmed: request.clone(),
            request,
            memberships: BTreeSet::new(),
            superseded: register.superseded_alone(&subject(who)),
            lifted: BTreeSet::new(),
            contact: ReturnContact::ApplicationRecord,
            proposer: proposer(),
            checks: (
                Some(PersonCheck::KnownInPerson),
                Some(PersonCheck::KnownInPerson),
            ),
            overrules: None,
        }
    }

    fn commitment(register: &IdentityRegister, sub: &str) -> ReturnCommitment {
        register
            .return_commitment(&core_login(register, CORE, sub), NOW)
            .unwrap()
    }

    impl Asked {
        fn approve_as(
            &self,
            register: &mut IdentityRegister,
            cap: &RoleCapability,
            now: u64,
        ) -> Result<(), IdentityError> {
            let approved = register.approve_return(
                cap,
                ReturnApproval {
                    return_id: &self.id,
                    subject: &self.subject,
                    request: &self.request,
                    confirmed_request: &self.confirmed,
                    memberships: &self.memberships,
                    superseded: &self.superseded,
                    lifted: &self.lifted,
                    contact: self.contact,
                    proposer: &self.proposer,
                    proposer_reason_class: "lost-access",
                    proposer_check: self.checks.0,
                    approver_check: self.checks.1,
                    overrules: self.overrules.as_ref(),
                },
                "person-checked",
                now,
            );
            if approved.is_ok() {
                rows_roundtrip(register);
            }
            approved
        }

        fn approve(&self, register: &mut IdentityRegister, now: u64) -> Result<(), IdentityError> {
            self.approve_as(register, &approver(), now)
        }

        /// Approved now, and the person told at [`TOLD`].
        fn wait(&self, register: &mut IdentityRegister) {
            self.approve(register, NOW).unwrap();
            register
                .tell_of_return(&adjudicator(), &self.subject, &self.id, TOLD)
                .unwrap();
        }
    }

    /// A register that refuses leaves nothing behind: `preflighted` compares it whole.
    #[track_caller]
    fn refuses<T: std::fmt::Debug>(result: Result<T, IdentityError>, refusal: ReturnRefusal) {
        assert_eq!(result.unwrap_err(), refused(refusal));
    }

    fn complete(
        register: &mut IdentityRegister,
        sub: &str,
        now: u64,
    ) -> Result<ReturnCompletion, IdentityError> {
        let login = core_login_at(register, CORE, sub, now);
        register.complete_return(login, now)
    }

    fn session_at(
        register: &IdentityRegister,
        sub: &str,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        register.login_session_capability(core_login_at(register, CORE, sub, now), now)
    }

    fn stepped(register: &IdentityRegister, sub: &str, action: StepUpAction) -> SubjectCapability {
        register
            .step_up(
                session_at(register, sub, NOW).unwrap(),
                core_login(register, CORE, sub),
                action,
                STEP_UP_STARTED,
                NOW,
            )
            .unwrap()
    }

    /// The returned person's session, confirmed again for `action`.
    fn stepped_new(register: &IdentityRegister, action: StepUpAction) -> SubjectCapability {
        register
            .step_up(
                session_at(register, NEW, READY).unwrap(),
                core_login_at(register, CORE, NEW, READY),
                action,
                READY - 60,
                READY,
            )
            .unwrap()
    }

    fn core_register() -> RegisterHarness {
        let mut register = register();
        with_core_and_application_route(&mut register, CORE);
        with_route(&mut register, APP_A);
        register
    }

    fn joined(register: &mut RegisterHarness, who: &str, app: &str) -> MembershipId {
        let (membership, _) = register
            .join_existing(who, app, &format!("user-{who}"))
            .unwrap();
        let_in_by_invitation(register, &membership, app, &format!("sub-{who}"));
        membership
    }

    /// Alice with a RataHQ account, a product membership with an account name and a sign-in, a
    /// passkey and recovery codes.
    struct Alice {
        register: RegisterHarness,
        account: MembershipId,
        product: MembershipId,
        codes: Vec<String>,
    }

    fn alice() -> Alice {
        let mut register = core_register();
        let login = core_login(&register, CORE, "sub-alice");
        let (account, _) = sign_up(&mut register, "alice", login);
        let product = joined(&mut register, "alice", APP_A);
        let cap = stepped(&register, "sub-alice", StepUpAction::AddPasskey);
        register
            .add_passkey_when(
                true,
                &cap,
                &new_passkey(&mut device(1), [7; 16]),
                "phone",
                NOW,
            )
            .unwrap();
        let material = codes(3);
        let cap = stepped(&register, "sub-alice", StepUpAction::RecoveryCodes);
        register
            .enroll_recovery_codes(&cap, &material, NOW)
            .unwrap();
        Alice {
            register,
            account,
            product,
            codes: material.expose_once(),
        }
    }

    /// [`alice`] after an adjudicator recorded her account as compromised.
    fn compromised() -> Alice {
        let mut alice = alice();
        alice
            .register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        alice
    }

    /// [`alice`] after her RataHQ-level sign-in ended: one through an application's route to the
    /// same account is left. It works while she awaits a return, which one compromised does not.
    fn locked_out() -> Alice {
        let mut alice = alice();
        let own = alice_binding(&alice.register, &alice.account);
        let account = alice.account.clone();
        let_in_by_invitation(&mut alice.register, &account, CORE, "sub-alice-app");
        alice.register.unlink_as(&own).unwrap();
        assert_eq!(
            alice.register.return_ground(&subject("alice")),
            Ok(ReturnGround::NoCoreSignIn)
        );
        alice
    }

    /// The session [`locked_out`] Alice still gets.
    fn app_session_at(
        register: &IdentityRegister,
        now: u64,
    ) -> Result<SubjectCapability, IdentityError> {
        let mut claims = tokens::claims("sub-alice-app");
        for (claim, at) in [
            ("iat", now - 5),
            ("exp", now + 300),
            ("auth_time", now - 10),
        ] {
            claims[claim] = serde_json::json!(at);
        }
        let login = register
            .verify_provider_login(
                &application(CORE),
                &ProviderRouteId::new("primary").unwrap(),
                &tokens::ed_token(&tokens::ed_header(tokens::ED_KID), &claims, 7),
                &LoginExpectation {
                    now_unix_seconds: now,
                    ..login_expectation()
                },
            )
            .unwrap();
        register.login_session_capability(login, now)
    }

    /// Alice's RataHQ account only has a sign-in through an application's route.
    fn without_core_sign_in() -> (RegisterHarness, MembershipId) {
        let mut register = core_register();
        let login = fresh_login(&register, CORE, "sub-alice");
        let (account, _) = sign_up(&mut register, "alice", login);
        (register, account)
    }

    fn control(register: &IdentityRegister, who: &str) -> ControlState {
        register.person(&subject(who)).unwrap().control
    }

    fn state_at(register: &IdentityRegister, now: u64) -> ReturnState {
        register
            .return_status(&subject("alice"), now)
            .unwrap()
            .state
    }

    fn last_events(register: &IdentityRegister) -> String {
        serde_json::to_string(register.events()).unwrap()
    }

    /// Merge alias into alice by mistake, with the sign-ins of alias moved to alice. Returns
    /// the repairing split.
    fn merge_alias(register: &mut RegisterHarness, products: &[&str]) -> SplitAuthorization {
        let held: Vec<(MembershipId, ApplicationId)> = register
            .memberships_of(&subject("alias"))
            .map(|held| (held.membership_id.clone(), held.application.clone()))
            .collect();
        assert_eq!(held.len(), products.len());
        let rebind = held
            .iter()
            .flat_map(|(held, _)| register.provider_bindings_of(held))
            .filter(|binding| binding.state == BindingState::Active)
            .map(|binding| binding.binding_id.clone())
            .collect();
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alias"),
                case("case-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            )
            .unwrap();
        let own: Vec<_> = register
            .memberships_of(&subject("alice"))
            .map(|own| (own.membership_id.clone(), own.application.clone()))
            .collect();
        merge(register, rebind);
        let mut assignments: BTreeMap<_, _> = own
            .into_iter()
            .filter(|(_, application)| held.iter().any(|(_, other)| other == application))
            .map(|(membership, _)| {
                (
                    membership,
                    SplitAssignment::RemainsWith {
                        subject: subject("alice"),
                    },
                )
            })
            .collect();
        assignments.extend(held.into_iter().map(|(membership, _)| {
            (
                membership,
                SplitAssignment::AssignTo {
                    subject: subject("alias"),
                },
            )
        }));
        SplitAuthorization {
            case: case("case-split"),
            merge_case: case("case-merge"),
            assignments,
        }
    }

    /// Alias, separated from alice again, without a sign-in.
    fn separated(with_account: bool) -> RegisterHarness {
        let mut register = alice().register;
        let apps: &[&str] = if with_account {
            &[CORE, APP_A]
        } else {
            &[APP_A]
        };
        if with_account {
            let login = core_login(&register, CORE, "sub-alias");
            sign_up(&mut register, "alias", login);
            joined(&mut register, "alias", APP_A);
        } else {
            login_settled(&mut register, "alias", "sub-alias");
        }
        let split = merge_alias(&mut register, apps);
        register
            .split_merge_at(&adjudicator(), split, NOW, None, &BTreeMap::new())
            .unwrap();
        assert_eq!(control(&register, "alias"), ControlState::Uncontrolled);
        assert!(
            register
                .sign_ins_ever_of(&subject("alias"))
                .all(|binding| binding.state != BindingState::Active)
        );
        register
    }

    #[test]
    fn two_adjudicators_return_a_compromised_account_after_the_wait() {
        let Alice {
            mut register,
            account,
            product,
            ..
        } = compromised();
        let mut ask = asked(&register, "return-one", "alice");
        ask.memberships.insert(product.clone());
        assert_eq!(
            register.return_ground(&ask.subject),
            Ok(ReturnGround::Compromised)
        );
        ask.approve(&mut register, NOW).unwrap();
        assert_eq!(control(&register, "alice"), ControlState::RecoveryHeld);
        assert_eq!(state_at(&register, NOW), ReturnState::NoticeDue);
        refuses(complete(&mut register, NEW, NOW), ReturnRefusal::NoticeDue);
        refuses(
            complete(&mut register, NEW, READY),
            ReturnRefusal::NoticeDue,
        );
        register
            .tell_of_return(&adjudicator(), &ask.subject, &ask.id, TOLD)
            .unwrap();
        for again in [TOLD, READY] {
            refuses(
                register.tell_of_return(&adjudicator(), &ask.subject, &ask.id, again),
                ReturnRefusal::NoticeRecorded,
            );
        }
        refuses(complete(&mut register, NEW, TOLD), ReturnRefusal::Waiting);

        let done = complete(&mut register, NEW, READY).unwrap();
        assert_eq!(done.return_id, ask.id);
        assert_eq!(done.membership, account);
        assert_eq!(control(&register, "alice"), ControlState::Controlled);
        assert_eq!(register.return_status(&ask.subject, READY), None);
        for membership in [&account, &product] {
            assert_eq!(
                register.membership(membership).unwrap().state,
                MembershipState::Active
            );
        }
        let person = register.person(&ask.subject).unwrap();
        assert_eq!(
            person.closed_access().unwrap().at_epoch(),
            person.person_epoch
        );
        // The application's own name for her works again.
        assert!(register.bindings.sorted_iter().any(|(_, binding)| {
            binding.membership_id == product
                && is_account_name(binding)
                && binding.state == BindingState::Active
        }));
        let session = session_at(&register, NEW, READY).unwrap();
        assert_eq!(session.class(), SubjectSessionClass::Ordinary);
        assert!(register.is_ratahq_core_session(&session));
        assert_eq!(session.membership(), Some(&account));
        // The login completes it once.
        refuses(complete(&mut register, NEW, READY), ReturnRefusal::NotOpen);
        assert_whole_state_eq(&rows_roundtrip(&register), &register);
    }

    #[test]
    fn a_person_without_a_ratahq_level_sign_in_gets_one_by_a_return() {
        let (mut register, account) = without_core_sign_in();
        let ask = asked(&register, "return-one", "alice");
        assert_eq!(
            register.return_ground(&ask.subject),
            Ok(ReturnGround::NoCoreSignIn)
        );
        ask.wait(&mut register);
        let done = complete(&mut register, NEW, READY).unwrap();
        assert_eq!(done.membership, account);
        assert!(register.is_ratahq_core_session(&session_at(&register, NEW, READY).unwrap()));
        // The application's sign-in to the same account ended with the rest.
        let login = fresh_login(&register, CORE, "sub-alice");
        assert!(register.login_session_capability(login, NOW).is_err());
        refuses(
            register.return_ground(&ask.subject),
            ReturnRefusal::NotEligible,
        );
    }

    #[test]
    fn a_person_separated_by_a_split_comes_back_by_the_same_rules() {
        for with_account in [true, false] {
            let mut register = separated(with_account);
            let who = subject("alias");
            assert_eq!(register.return_ground(&who), Ok(ReturnGround::Split));
            let products: BTreeSet<MembershipId> = register
                .memberships_of(&who)
                .filter(|held| {
                    held.application == application(APP_A) && held.state.is_pair_reserving()
                })
                .map(|held| held.membership_id.clone())
                .collect();
            assert_eq!(products.len(), 1);
            let product = products.first().unwrap().clone();
            // No invitation gives the account back.
            assert!(
                register
                    .issue_invitation(&provisioner(), &product, &secret(2), NOW)
                    .is_err()
            );
            let mut ask = asked(&register, "return-one", "alias");
            ask.memberships = products;

            // An old provider account does not come back, wherever the split left it.
            let request = commitment(&register, "sub-alias");
            let old = Asked {
                confirmed: request.clone(),
                request,
                ..ask.clone()
            };
            refuses(old.approve(&mut register, NOW), ReturnRefusal::OldSignIn);

            // Nobody can be told, so both adjudicators say how they checked the person.
            for contact in [ReturnContact::NoneOnRecord, ReturnContact::ContactDisputed] {
                for checks in [
                    (None, None),
                    (Some(PersonCheck::KnownInPerson), None),
                    (None, Some(PersonCheck::VideoWithDocument)),
                ] {
                    let unchecked = Asked {
                        contact,
                        checks,
                        ..ask.clone()
                    };
                    refuses(
                        unchecked.approve(&mut register, NOW),
                        ReturnRefusal::CheckMissing,
                    );
                }
            }
            ask.contact = ReturnContact::NoneOnRecord;
            ask.checks = (
                Some(PersonCheck::KnownInPerson),
                Some(PersonCheck::VideoWithDocument),
            );
            ask.approve(&mut register, NOW).unwrap();
            assert!(last_events(&register).contains("known-in-person"));
            assert!(last_events(&register).contains("video-with-document"));
            // The wait starts with the approval.
            refuses(
                register.tell_of_return(&adjudicator(), &who, &ask.id, TOLD),
                ReturnRefusal::NoticeRecorded,
            );
            let mut register = rows_roundtrip(&register);
            let ready = NOW + RETURN_WAIT_SECONDS;
            refuses(
                complete(&mut register, NEW, ready - 1),
                ReturnRefusal::Waiting,
            );

            let done = complete(&mut register, NEW, ready).unwrap();
            assert_eq!(done.application, application(CORE));
            let session = session_at(&register, NEW, ready).unwrap();
            assert_eq!(session.class(), SubjectSessionClass::Ordinary);
            assert_eq!(session.subject(), &who);
            assert!(register.is_ratahq_core_session(&session));
            assert_eq!(
                register.membership(&product).unwrap().state,
                MembershipState::Active
            );
            // Alice was not touched.
            assert_eq!(
                session_at(&register, "sub-alice", NOW).unwrap().subject(),
                &subject("alice")
            );
            assert_whole_state_eq(&rows_roundtrip(&register), &register);
        }
    }

    #[test]
    fn an_approval_needs_two_adjudicators_who_got_the_same_request() {
        let Alice {
            mut register,
            product,
            ..
        } = compromised();
        let ask = asked(&register, "return-one", "alice");
        // One adjudicator alone, whoever else is named.
        let alone = Asked {
            proposer: approver().actor().actor_ref,
            ..ask.clone()
        };
        assert!(matches!(
            alone.approve(&mut register, NOW),
            Err(IdentityError::AuthorityInsufficient { .. })
        ));
        // Who recorded the compromise.
        assert_eq!(
            ask.approve_as(&mut register, &adjudicator(), NOW),
            Err(IdentityError::RecoveryAdjudicatorConflict)
        );
        // Not an adjudicator.
        for cap in [policy(), provisioner(), registry(), controller()] {
            assert!(ask.approve_as(&mut register, &cap, NOW).is_err());
        }
        let other = Asked {
            confirmed: commitment(&register, "sub-somebody"),
            ..ask.clone()
        };
        refuses(
            other.approve(&mut register, NOW),
            ReturnRefusal::RequestMismatch,
        );
        // Another person's membership.
        let login = core_login(&register, CORE, "sub-bob");
        let (bobs, _) = sign_up(&mut register, "bob", login);
        for membership in [bobs, MembershipId::new("mem-000000000099").unwrap()] {
            let foreign = Asked {
                memberships: BTreeSet::from([product.clone(), membership]),
                ..ask.clone()
            };
            refuses(
                foreign.approve(&mut register, NOW),
                ReturnRefusal::MembershipNotEligible,
            );
        }
        // Nothing was stopped, so nothing can be overruled.
        let overruling = Asked {
            overrules: Some(id("return-zero")),
            ..ask.clone()
        };
        refuses(
            overruling.approve(&mut register, NOW),
            ReturnRefusal::OverrulesOther,
        );
        ask.approve(&mut register, NOW).unwrap();
        // One at a time.
        for name in ["return-one", "return-two"] {
            let again = Asked {
                id: id(name),
                ..ask.clone()
            };
            refuses(
                again.approve(&mut register, NOW),
                ReturnRefusal::AlreadyOpen,
            );
        }
        // Neither the same request nor the same id serves another person.
        register
            .record_compromise(&adjudicator(), &subject("bob"), "account-takeover")
            .unwrap();
        let bob = Asked {
            subject: subject("bob"),
            ..ask.clone()
        };
        let fresh = commitment(&register, "sub-bob-new");
        for (reused, refusal) in [
            (
                Asked {
                    id: id("return-two"),
                    ..bob.clone()
                },
                ReturnRefusal::AlreadyOpen,
            ),
            (
                Asked {
                    request: fresh.clone(),
                    confirmed: fresh,
                    ..bob
                },
                ReturnRefusal::IdUsed,
            ),
        ] {
            refuses(reused.approve(&mut register, NOW), refusal);
        }
    }

    #[test]
    fn a_return_is_refused_to_a_person_who_can_sign_in_or_never_had_an_account() {
        let mut register = alice().register;
        let working = asked(&register, "return-one", "alice");
        refuses(
            working.approve(&mut register, NOW),
            ReturnRefusal::NotEligible,
        );
        // Only a product membership.
        login_settled(&mut register, "bob", "sub-bob");
        let never = asked(&register, "return-one", "bob");
        refuses(
            never.approve(&mut register, NOW),
            ReturnRefusal::NotEligible,
        );
        let unknown = asked(&register, "return-one", "nobody");
        assert!(matches!(
            unknown.approve(&mut register, NOW),
            Err(IdentityError::UnknownSubject { .. })
        ));
        // A pending recovery by code.
        let Alice {
            mut register,
            codes,
            ..
        } = alice();
        register.begin_recovery_with_code(&codes[0], NOW).unwrap();
        let ask = asked(&register, "return-one", "alice");
        refuses(ask.approve(&mut register, NOW), ReturnRefusal::AlreadyOpen);

        // An open case.
        let (mut register, _) = without_core_sign_in();
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alice"),
                case("case-open"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            )
            .unwrap();
        let ask = asked(&register, "return-one", "alice");
        refuses(ask.approve(&mut register, NOW), ReturnRefusal::NotEligible);

        // Both adjudicators name an open leave of the RataHQ account; a finished one stays so.
        let (mut register, account) = without_core_sign_in();
        register
            .leave_as(&subject("alice"), &application(CORE))
            .unwrap();
        refuses(
            ask.approve(&mut register, NOW),
            ReturnRefusal::LeaveNotNamed,
        );
        register.close_departure_as(&account).unwrap();
        refuses(ask.approve(&mut register, NOW), ReturnRefusal::NotEligible);

        // Merged into another person.
        let mut register = alice().register;
        let login = core_login(&register, CORE, "sub-alias");
        sign_up(&mut register, "alias", login);
        merge_alias(&mut register, &[CORE]);
        let superseded = asked(&register, "return-one", "alias");
        refuses(
            superseded.approve(&mut register, NOW),
            ReturnRefusal::NotEligible,
        );
        assert!(matches!(
            register.person(&subject("alias")).unwrap().disposition,
            PersonDisposition::Superseded { .. }
        ));
    }

    #[test]
    fn a_compromise_without_a_known_recorder_is_recorded_again_before_a_return() {
        let mut register = restore_patched(&compromised().register, |snapshot| {
            snapshot["persons"]["alice"]["compromise_recorders"] = serde_json::json!([]);
        });
        let ask = asked(&register, "return-one", "alice");
        refuses(ask.approve(&mut register, NOW), ReturnRefusal::NotEligible);
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        ask.approve(&mut register, NOW).unwrap();
    }

    #[test]
    fn a_return_completes_from_the_end_of_the_wait_until_its_time_is_over() {
        let mut register = compromised().register;
        asked(&register, "return-one", "alice").wait(&mut register);
        for (now, state) in [
            (READY - 1, ReturnState::Waiting),
            (READY, ReturnState::Ready),
            (READY + 1, ReturnState::Ready),
            (OVER - 1, ReturnState::Ready),
            (OVER, ReturnState::Expired),
            (OVER + 1, ReturnState::Expired),
        ] {
            assert_eq!(state_at(&register, now), state);
            let mut register = rows_roundtrip(&register);
            let result = complete(&mut register, NEW, now);
            match state {
                ReturnState::Waiting => refuses(result, ReturnRefusal::Waiting),
                ReturnState::Expired => refuses(result, ReturnRefusal::Expired),
                _ => assert!(result.is_ok()),
            }
        }
    }

    #[test]
    fn only_a_fresh_ratahq_level_login_by_the_named_account_completes_a_return() {
        let mut register = compromised().register;
        // A product-level login asks for nothing, and an old sign-in is not accepted.
        let product_login = fresh_login(&register, CORE, NEW);
        refuses(
            register.return_commitment(&product_login, NOW),
            ReturnRefusal::NotOpen,
        );
        let old = commitment(&register, "sub-alice");
        let by_old = Asked {
            request: old.clone(),
            confirmed: old,
            ..asked(&register, "return-one", "alice")
        };
        refuses(by_old.approve(&mut register, NOW), ReturnRefusal::OldSignIn);

        asked(&register, "return-one", "alice").wait(&mut register);
        for other in ["sub-somebody", "sub-alice"] {
            refuses(
                complete(&mut register, other, READY),
                ReturnRefusal::NotOpen,
            );
        }
        let stale = core_login(&register, CORE, NEW);
        assert_eq!(
            register.complete_return(stale, READY),
            Err(IdentityError::ProviderLoginRefused {
                reason: "login-stale"
            })
        );
        // The time of this login is set back to when an application's login is fresh.
        let mut early = restore_patched(&register, |snapshot| {
            let attempt = &mut snapshot["recovery_attempts"]["alice"];
            attempt["begun_at"] = serde_json::json!(NOW - RETURN_WAIT_SECONDS);
            attempt["basis"]["wait_began"]["notice-recorded"]["at"] =
                serde_json::json!(NOW - RETURN_WAIT_SECONDS);
            attempt["basis"]["wait_until"] = serde_json::json!(NOW);
            attempt["basis"]["use_until"] = serde_json::json!(NOW + RETURN_USE_SECONDS);
        });
        let product_login = fresh_login(&early, CORE, NEW);
        refuses(
            early.complete_return(product_login, NOW),
            ReturnRefusal::NotOpen,
        );
        complete(&mut early, NEW, NOW).unwrap();

        // Somebody signed up with the named account in the meantime.
        let login = core_login(&register, CORE, NEW);
        sign_up(&mut register, "mallory", login);
        assert!(complete(&mut register, NEW, READY).is_err());
        assert_eq!(control(&register, "alice"), ControlState::RecoveryHeld);
    }

    #[test]
    fn one_adjudicator_finishes_neither_a_return_nor_a_code_recovery_by_the_other_command() {
        let mut register = compromised().register;
        let ask = asked(&register, "return-one", "alice");
        ask.approve(&mut register, NOW).unwrap();
        for now in [NOW, READY, OVER] {
            for cap in [adjudicator(), approver()] {
                assert!(register.complete_recovery(&cap, &ask.subject, now).is_err());
            }
        }
        register
            .tell_of_return(&adjudicator(), &ask.subject, &ask.id, TOLD)
            .unwrap();
        for now in [TOLD, READY, OVER] {
            for cap in [adjudicator(), approver()] {
                assert!(register.complete_recovery(&cap, &ask.subject, now).is_err());
            }
        }
        assert_eq!(control(&register, "alice"), ControlState::RecoveryHeld);

        let Alice {
            mut register,
            codes,
            ..
        } = alice();
        register.begin_recovery_with_code(&codes[0], NOW).unwrap();
        for sub in [NEW, "sub-alice"] {
            refuses(complete(&mut register, sub, READY), ReturnRefusal::NotOpen);
        }
        refuses(
            register.stop_return(
                &adjudicator(),
                &subject("alice"),
                &id("return-one"),
                "x",
                NOW,
            ),
            ReturnRefusal::NotOpen,
        );
    }

    #[test]
    fn a_return_can_be_stopped_until_it_is_completed_and_costs_the_owner_nothing() {
        // A compromise left no sign-in that works, so only an adjudicator can stop that one.
        for (ground, by_sign_in) in [
            (ReturnGround::NoCoreSignIn, true),
            (ReturnGround::NoCoreSignIn, false),
            (ReturnGround::Compromised, false),
        ] {
            for (now, told, state) in [
                (NOW + 60, false, ReturnState::NoticeDue),
                (READY - 1, true, ReturnState::Waiting),
                (READY, true, ReturnState::Ready),
                (OVER, true, ReturnState::Expired),
            ] {
                let Alice {
                    mut register,
                    codes,
                    ..
                } = match ground {
                    ReturnGround::Compromised => compromised(),
                    _ => locked_out(),
                };
                let anchor = app_session_at(&register, NOW)
                    .ok()
                    .map(|session| register.session_anchor(&session).unwrap());
                let before = register.register.clone();
                let ask = asked(&register, "return-one", "alice");
                ask.approve(&mut register, NOW).unwrap();
                if told {
                    register
                        .tell_of_return(&adjudicator(), &ask.subject, &ask.id, TOLD)
                        .unwrap();
                }
                assert_eq!(state_at(&register, now), state);
                if by_sign_in {
                    let session = app_session_at(&register, now).unwrap();
                    assert_eq!(session.class(), SubjectSessionClass::RightsRecovery);
                    register.contest_recovery(&session, now).unwrap();
                } else {
                    register
                        .stop_return(&adjudicator(), &ask.subject, &ask.id, "false-claim", now)
                        .unwrap();
                }
                // Access is what it was before, and no more.
                assert_eq!(control(&register, "alice"), control(&before, "alice"));
                assert_eq!(state_at(&register, now), ReturnState::Stopped);
                assert_eq!(register.bindings, before.bindings);
                assert_eq!(register.memberships, before.memberships);
                assert_eq!(register.passkeys, before.passkeys);
                assert_eq!(register.recovery_codes, before.recovery_codes);
                assert!(register.recovery_attempts.is_empty());
                // The approval ended every session there was.
                if let Some(anchor) = anchor {
                    assert!(register.capability_from_anchor(&anchor).is_err());
                }
                // It is over.
                refuses(complete(&mut register, NEW, READY), ReturnRefusal::NotOpen);
                refuses(
                    register.stop_return(&adjudicator(), &ask.subject, &ask.id, "again", now),
                    ReturnRefusal::NotOpen,
                );
                refuses(
                    register.tell_of_return(&adjudicator(), &ask.subject, &ask.id, now),
                    ReturnRefusal::NotOpen,
                );
                assert_whole_state_eq(&rows_roundtrip(&register), &register);
                if let Ok(session) = app_session_at(&register, now) {
                    assert_eq!(session.class(), SubjectSessionClass::Ordinary);
                    assert!(register.contest_recovery(&session, now).is_err());
                }
                // The codes still begin a recovery.
                register.begin_recovery_with_code(&codes[0], now).unwrap();
            }
        }
    }

    #[test]
    fn an_objection_restores_the_control_of_a_person_who_had_it() {
        let (mut register, _) = without_core_sign_in();
        let ask = asked(&register, "return-one", "alice");
        ask.approve(&mut register, NOW).unwrap();
        let login = fresh_login(&register, CORE, "sub-alice");
        let session = register.login_session_capability(login, NOW).unwrap();
        assert_eq!(session.class(), SubjectSessionClass::RightsRecovery);
        register.contest_recovery(&session, NOW).unwrap();
        assert_eq!(control(&register, "alice"), ControlState::Controlled);
        let login = fresh_login(&register, CORE, "sub-alice");
        assert_eq!(
            register
                .login_session_capability(login, NOW)
                .unwrap()
                .class(),
            SubjectSessionClass::Ordinary
        );
    }

    #[test]
    fn a_completed_return_cannot_be_stopped_and_other_ids_name_nothing() {
        let mut register = locked_out().register;
        let ask = asked(&register, "return-one", "alice");
        ask.wait(&mut register);
        for cap in [adjudicator(), approver()] {
            refuses(
                register.stop_return(&cap, &ask.subject, &id("return-two"), "x", READY),
                ReturnRefusal::NotOpen,
            );
        }
        for cap in [policy(), provisioner(), registry(), controller()] {
            assert!(
                register
                    .stop_return(&cap, &ask.subject, &ask.id, "x", READY)
                    .is_err()
            );
            assert!(
                register
                    .tell_of_return(&cap, &ask.subject, &ask.id, READY)
                    .is_err()
            );
        }
        let before = app_session_at(&register, READY).unwrap();
        complete(&mut register, NEW, READY).unwrap();
        refuses(
            register.stop_return(&adjudicator(), &ask.subject, &ask.id, "x", READY),
            ReturnRefusal::NotOpen,
        );
        assert!(register.contest_recovery(&before, READY).is_err());
        let new = session_at(&register, NEW, READY).unwrap();
        assert!(register.contest_recovery(&new, READY).is_err());
    }

    #[test]
    fn a_new_return_waits_for_the_cooldown_or_overrules_the_stopped_one() {
        let mut register = locked_out().register;
        let first = asked(&register, "return-one", "alice");
        first.approve(&mut register, NOW).unwrap();
        let session = app_session_at(&register, NOW).unwrap();
        register.contest_recovery(&session, NOW).unwrap();

        let next = Asked {
            id: id("return-two"),
            ..first.clone()
        };
        let over = NOW + RETURN_COOLDOWN_SECONDS;
        for now in [NOW, over - 1] {
            refuses(next.approve(&mut register, now), ReturnRefusal::Cooldown);
        }
        next.approve(&mut rows_roundtrip(&register), over).unwrap();
        // An id names one return.
        refuses(first.approve(&mut register, over), ReturnRefusal::IdUsed);
        let wrong = Asked {
            overrules: Some(id("return-zero")),
            ..next.clone()
        };
        refuses(
            wrong.approve(&mut register, over),
            ReturnRefusal::OverrulesOther,
        );

        let overruling = Asked {
            overrules: Some(id("return-one")),
            ..next.clone()
        };
        overruling.approve(&mut register, NOW).unwrap();
        // Who objected cannot sign in any more, so cannot object again.
        assert!(app_session_at(&register, NOW).is_err());
        assert!(register.contest_recovery(&session, NOW).is_err());
        assert_whole_state_eq(&rows_roundtrip(&register), &register);
        // Stopped by an adjudicator, the overruled sign-ins stay out.
        let mut stopped = register.register.clone();
        stopped
            .stop_return(
                &adjudicator(),
                &subject("alice"),
                &next.id,
                "false-claim",
                NOW,
            )
            .unwrap();
        assert!(app_session_at(&stopped, NOW).is_err());
        // Now this is the last stopped one.
        let third = Asked {
            id: id("return-three"),
            ..overruling.clone()
        };
        refuses(
            third.approve(&mut stopped, NOW),
            ReturnRefusal::OverrulesOther,
        );

        register
            .tell_of_return(&adjudicator(), &subject("alice"), &next.id, TOLD)
            .unwrap();
        complete(&mut register, NEW, READY).unwrap();
        assert!(app_session_at(&register, READY).is_err());
        assert_whole_state_eq(&rows_roundtrip(&register), &register);
    }

    /// What the alerts read: a second return is as new as the first, whatever else is open.
    #[test]
    fn the_counts_follow_each_return() {
        let mut register = locked_out().register;
        let first = asked(&register, "return-one", "alice");
        first.approve(&mut register, NOW).unwrap();
        let seen = |register: &IdentityRegister, now| {
            let counts = register.return_counts(now);
            (
                counts.notice_due,
                counts.notice_due_age,
                counts.overruling_new,
            )
        };
        assert_eq!(seen(&register, NOW + 100), (1, 100, 0));
        let mut stopped = first;
        let mut at = NOW + 100;
        for name in ["return-two", "return-three"] {
            register
                .stop_return(&adjudicator(), &stopped.subject, &stopped.id, "again", at)
                .unwrap();
            assert_eq!(seen(&register, at), (0, 0, 0));
            stopped = Asked {
                overrules: Some(stopped.id.clone()),
                id: id(name),
                ..stopped
            };
            stopped.approve(&mut register, at).unwrap();
            assert_eq!(seen(&register, at), (1, 0, 1));
            at += NEW_RETURN_SECONDS;
            assert_eq!(seen(&register, at - 1), (1, NEW_RETURN_SECONDS - 1, 1));
            assert_eq!(seen(&register, at), (1, NEW_RETURN_SECONDS, 0));
        }
        register
            .tell_of_return(&adjudicator(), &stopped.subject, &stopped.id, at)
            .unwrap();
        assert_eq!(seen(&register, at), (0, 0, 0));
    }

    #[test]
    fn an_expired_return_is_closed_without_a_cooldown() {
        let mut register = locked_out().register;
        let first = asked(&register, "return-one", "alice");
        first.wait(&mut register);
        for now in [TOLD, READY, OVER - 1] {
            refuses(
                register.stop_return(
                    &adjudicator(),
                    &first.subject,
                    &first.id,
                    RETURN_EXPIRED,
                    now,
                ),
                ReturnRefusal::NotExpired,
            );
        }
        register
            .stop_return(
                &adjudicator(),
                &first.subject,
                &first.id,
                RETURN_EXPIRED,
                OVER,
            )
            .unwrap();
        assert_eq!(control(&register, "alice"), ControlState::Controlled);
        let next = Asked {
            id: id("return-two"),
            ..first.clone()
        };
        // Nobody objected, so there is nothing to overrule.
        let overruling = Asked {
            overrules: Some(first.id.clone()),
            ..next.clone()
        };
        refuses(
            overruling.approve(&mut register, OVER),
            ReturnRefusal::OverrulesOther,
        );
        next.approve(&mut register, OVER).unwrap();
        assert!(app_session_at(&register, OVER).is_ok());
    }

    #[test]
    fn what_an_adjudicator_decides_after_the_approval_stands() {
        for (lifted, later, expected) in [
            (false, None, MembershipState::Suspended),
            (true, None, MembershipState::Active),
            (
                false,
                Some(MembershipTransition::Suspend),
                MembershipState::Suspended,
            ),
            (
                false,
                Some(MembershipTransition::Restrict),
                MembershipState::Restricted,
            ),
        ] {
            let Alice {
                mut register,
                account,
                product,
                ..
            } = locked_out();
            if later.is_none() {
                change(&mut register, &product, MembershipTransition::Suspend);
            }
            let mut ask = asked(&register, "return-one", "alice");
            ask.memberships.insert(product.clone());
            if lifted {
                ask.lifted.insert((product.clone(), ReturnHold::Suspended));
            }
            ask.wait(&mut register);
            if let Some(later) = later {
                change(&mut register, &product, later);
                change(&mut register, &account, later);
            }
            let done = complete(&mut register, NEW, READY).unwrap();
            assert_eq!(done.membership, account);
            assert_eq!(state_of(&register, &product), expected);
            // The adjudicators are told where the RataHQ account did not come back in full.
            let account_state = later.map_or(MembershipState::Active, |_| expected);
            assert_eq!(done.membership_state, account_state);
            assert_eq!(state_of(&register, &account), account_state);
            let told = format!("\"account_state\":\"{}\"", account_state.as_token());
            assert!(last_events(&register).contains(&told));
        }
    }

    #[test]
    fn a_hold_from_before_the_compromise_ends_only_where_both_adjudicators_name_it() {
        for (hold, before) in [
            (ReturnHold::Restricted, MembershipTransition::Restrict),
            (ReturnHold::Suspended, MembershipTransition::Suspend),
        ] {
            for lifted in [false, true] {
                let Alice {
                    mut register,
                    account,
                    product,
                    codes,
                } = alice();
                for membership in [&account, &product] {
                    change(&mut register, membership, before);
                }
                let held = state_of(&register, &product);
                compromise(&mut register, &adjudicator(), "alice");
                // A second compromise, also after a recovery by code, does not hide it.
                register.begin_recovery_with_code(&codes[0], NOW).unwrap();
                compromise(&mut register, &adjudicator(), "alice");
                let mut register = rows_roundtrip(&register);
                assert_eq!(
                    register
                        .returnable_memberships(&subject("alice"))
                        .into_iter()
                        .map(|found| (found.membership, found.holds))
                        .collect::<Vec<_>>(),
                    [&account, &product].map(|id| (id.clone(), BTreeSet::from([hold])))
                );
                let mut ask = asked(&register, "return-one", "alice");
                ask.memberships.insert(product.clone());
                // Only what is there, on what comes back.
                for wrong in [
                    (product.clone(), ReturnHold::Leaving),
                    (
                        account.clone(),
                        match hold {
                            ReturnHold::Restricted => ReturnHold::Suspended,
                            _ => ReturnHold::Restricted,
                        },
                    ),
                    (MembershipId::new("mem-000000000099").unwrap(), hold),
                ] {
                    let wrong = Asked {
                        lifted: BTreeSet::from([wrong]),
                        ..ask.clone()
                    };
                    refuses(
                        wrong.approve(&mut register, NOW),
                        ReturnRefusal::HoldNotThere,
                    );
                }
                let unnamed = Asked {
                    memberships: BTreeSet::new(),
                    lifted: BTreeSet::from([(product.clone(), hold)]),
                    ..ask.clone()
                };
                refuses(
                    unnamed.approve(&mut register, NOW),
                    ReturnRefusal::HoldNotThere,
                );
                if lifted {
                    ask.lifted = [&account, &product].map(|id| (id.clone(), hold)).into();
                }
                ask.approve(&mut register, NOW).unwrap();
                let listed: Vec<ReturnedMembership> = register
                    .events()
                    .iter()
                    .find_map(|event| match &event.kind {
                        IdentityEventKind::ReturnApproved { memberships, .. } => {
                            Some(memberships.clone())
                        }
                        _ => None,
                    })
                    .unwrap();
                assert_eq!(
                    listed,
                    [&account, &product].map(|id| ReturnedMembership {
                        membership: id.clone(),
                        holds: BTreeSet::from([hold]),
                        names_held: BTreeSet::new(),
                        lifted: lifted.then_some(hold).into_iter().collect(),
                    })
                );
                let mut register = rows_roundtrip(&register);
                register
                    .tell_of_return(&adjudicator(), &ask.subject, &ask.id, TOLD)
                    .unwrap();
                let done = complete(&mut register, NEW, READY).unwrap();
                let expected = if lifted {
                    MembershipState::Active
                } else {
                    held
                };
                assert_eq!(done.membership_state, expected);
                for membership in [&account, &product] {
                    assert_eq!(state_of(&register, membership), expected);
                }
                let class = session_at(&register, NEW, READY).unwrap().class();
                assert_eq!(
                    class,
                    if expected == MembershipState::Suspended {
                        SubjectSessionClass::RightsRecovery
                    } else {
                        SubjectSessionClass::Ordinary
                    }
                );
                assert_whole_state_eq(&rows_roundtrip(&register), &register);
            }
        }
    }

    #[test]
    fn a_return_cancels_the_open_leave_of_the_ratahq_account_that_both_adjudicators_name() {
        for compromised in [true, false] {
            let (mut register, account) = if compromised {
                let alice = alice();
                (alice.register, alice.account)
            } else {
                without_core_sign_in()
            };
            register
                .leave_as(&subject("alice"), &application(CORE))
                .unwrap();
            if compromised {
                compromise(&mut register, &adjudicator(), "alice");
            } else {
                // The sign-in she has is one through an application, and it could object.
                assert_eq!(
                    register.return_ground(&subject("alice")),
                    Ok(ReturnGround::NoCoreSignIn)
                );
            }
            let mut ask = asked(&register, "return-one", "alice");
            refuses(
                ask.approve(&mut register, NOW),
                ReturnRefusal::LeaveNotNamed,
            );
            ask.lifted.insert((account.clone(), ReturnHold::Leaving));
            ask.wait(&mut register);
            let mut register = rows_roundtrip(&register);
            let done = complete(&mut register, NEW, READY).unwrap();
            assert_eq!(
                (done.membership, done.membership_state),
                (account.clone(), MembershipState::Active)
            );
            assert!(session_at(&register, NEW, READY).is_ok());
            assert!(session_at(&register, "sub-alice", READY).is_err());
            // An older copy still has the leave, so the record tells which it was.
            let closed = register
                .person(&subject("alice"))
                .unwrap()
                .closed_access()
                .unwrap();
            let listed: Vec<_> = closed
                .cancelled_leaves()
                .values()
                .flat_map(BTreeMap::keys)
                .collect();
            assert_eq!(listed, [&account]);
            assert_whole_state_eq(&rows_roundtrip(&register), &register);
        }
    }

    #[test]
    fn completed_return_during_open_leave_ends_saved_passkeys_and_grants_one_replacement() {
        let Alice {
            mut register,
            account,
            ..
        } = alice();
        let alice_id = subject("alice");
        assert!(register.passkeys.contains_key(&alice_id));

        // Open a leave on Alice's RataHQ account (saving her passkey in departure.ended_passkeys).
        register.leave_as(&alice_id, &application(CORE)).unwrap();
        assert!(!register.passkeys.contains_key(&alice_id));

        // Compromise Alice and approve an account return cancelling that open leave.
        compromise(&mut register, &adjudicator(), "alice");
        let mut ask = asked(&register, "return-passkeys", "alice");
        ask.lifted.insert((account.clone(), ReturnHold::Leaving));
        ask.wait(&mut register);
        let mut register = rows_roundtrip(&register);
        let done = complete(&mut register, NEW, READY).unwrap();
        assert_eq!(
            (done.membership, done.membership_state),
            (account, MembershipState::Active)
        );

        // Old passkeys MUST stay permanently ended, and exactly one replacement is due.
        let register = rows_roundtrip(&register);
        let session = session_at(&register, NEW, READY).unwrap();
        assert!(
            register
                .subject_passkeys(&session, READY)
                .unwrap()
                .is_empty()
        );
        assert!(register.replacement_after_recovery(&session));
        assert!(
            register
                .passkeys
                .get(&alice_id)
                .unwrap()
                .passkeys
                .is_empty()
        );

        let mut after = rows_roundtrip(&register);
        let login = core_login_at(&after, CORE, NEW, READY);
        let add = after
            .step_up(session, login, StepUpAction::AddPasskey, READY, READY)
            .unwrap();
        let mut dev2 = device(2);
        after
            .add_passkey(&add, &new_passkey(&mut dev2, [7; 16]), "fresh", READY)
            .unwrap();
        assert!(!after.replacement_after_recovery(&add));
        assert!(
            after
                .add_passkey(&add, &new_passkey(&mut device(3), [7; 16]), "second", READY)
                .is_err()
        );
    }

    #[test]
    fn an_open_leave_of_a_product_waits_for_what_the_returned_person_decides() {
        for (named, decision, expected) in [
            (true, LeaveDecision::Finish, MembershipState::Terminated),
            (true, LeaveDecision::Cancel, MembershipState::Active),
            (false, LeaveDecision::Finish, MembershipState::Terminated),
            // Not approved, so it is what it would be without the leave.
            (false, LeaveDecision::Cancel, MembershipState::Suspended),
        ] {
            let Alice {
                mut register,
                product,
                ..
            } = alice();
            register
                .leave_as(&subject("alice"), &application(APP_A))
                .unwrap();
            // Without a return this is not theirs to decide.
            let cap = stepped(&register, "sub-alice", StepUpAction::Leave);
            refuses(
                register.decide_open_leave(&cap, &product, decision),
                ReturnRefusal::NoLeaveToDecide,
            );
            compromise(&mut register, &adjudicator(), "alice");
            let mut ask = asked(&register, "return-one", "alice");
            ask.memberships.extend(named.then(|| product.clone()));
            let lifted = Asked {
                memberships: BTreeSet::from([product.clone()]),
                lifted: BTreeSet::from([(product.clone(), ReturnHold::Leaving)]),
                ..ask.clone()
            };
            refuses(
                lifted.approve(&mut register, NOW),
                ReturnRefusal::HoldNotThere,
            );
            ask.wait(&mut register);
            complete(&mut register, NEW, READY).unwrap();
            let mut register = rows_roundtrip(&register);
            assert_eq!(state_of(&register, &product), MembershipState::Leaving);

            let cap = session_at(&register, NEW, READY).unwrap();
            assert!(matches!(
                register.decide_open_leave(&cap, &product, decision),
                Err(IdentityError::SubjectStepUpRequired { .. })
            ));
            let cap = stepped_new(&register, StepUpAction::Leave);
            let decided = register
                .decide_open_leave(&cap, &product, decision)
                .unwrap();
            assert_eq!(decided.state, expected);
            // An older copy still has the leave, so the record tells which was cancelled.
            let cancelled = decision == LeaveDecision::Cancel;
            assert_eq!(!decided.cancelled.is_empty(), cancelled);
            let closed = register.person(&subject("alice")).unwrap().closed_access();
            assert_eq!(closed.unwrap().cancelled_leaves(), &decided.cancelled);
            refuses(
                register.decide_open_leave(&cap, &product, decision),
                ReturnRefusal::NoLeaveToDecide,
            );
            let mut register = rows_roundtrip(&register);
            assert!(
                register
                    .provider_bindings_of(&product)
                    .all(|binding| !binding.state.holds_reservation())
            );
            let name_works = register.live_bindings_of(&product).iter().any(|id| {
                let binding = register.binding(id).unwrap();
                is_account_name(binding) && binding.state == BindingState::Active
            });
            assert_eq!(name_works, expected == MembershipState::Active);
            if decision == LeaveDecision::Finish {
                register
                    .join_application(
                        &provisioner(),
                        &subject("alice"),
                        &application(APP_A),
                        CreationRoute::DirectSignup,
                    )
                    .unwrap();
            }
        }
    }

    #[test]
    fn a_leave_that_began_after_the_approval_is_named_in_a_new_one() {
        let Alice {
            mut register,
            account,
            ..
        } = compromised();
        let mut ask = asked(&register, "return-one", "alice");
        ask.wait(&mut register);
        // The removals list began it again, in an older copy.
        register
            .reapply_departure(
                test_bootstrap(),
                ActorRef::new("removals-list").unwrap(),
                &account,
                DepartureStage::Left,
            )
            .unwrap();
        refuses(
            complete(&mut register, NEW, READY),
            ReturnRefusal::LeaveNotNamed,
        );
        register
            .stop_return(&adjudicator(), &ask.subject, &ask.id, "leave-found", READY)
            .unwrap();
        ask.id = id("return-two");
        ask.overrules = Some(id("return-one"));
        ask.lifted.insert((account.clone(), ReturnHold::Leaving));
        ask.wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();
        assert_eq!(state_of(&register, &account), MembershipState::Active);
    }

    #[test]
    fn a_session_through_an_application_does_not_decide_about_an_open_leave() {
        let Alice {
            mut register,
            account,
            product,
            ..
        } = alice();
        register
            .leave_as(&subject("alice"), &application(APP_A))
            .unwrap();
        compromise(&mut register, &adjudicator(), "alice");
        asked(&register, "return-one", "alice").wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();
        // Confirmed, and not through RataHQ's own sign-in.
        let cap = register.cap_for(
            &subject("alice"),
            Some(&application(CORE)),
            SubjectSessionClass::Ordinary,
        );
        assert_eq!(cap.membership(), Some(&account));
        assert!(matches!(
            register.decide_open_leave(&cap, &product, LeaveDecision::Finish),
            Err(IdentityError::SubjectCapabilityRefused { .. })
        ));
        assert_eq!(state_of(&register, &product), MembershipState::Leaving);
    }

    #[test]
    fn restore_refuses_a_state_from_before_a_compromise_there_was_not() {
        for (alice, before) in [(alice(), "active"), (compromised(), "terminated")] {
            let product = alice.product.as_str();
            let forged = restore_forged(&alice.register, |snapshot| {
                snapshot["memberships"][product]["before_compromise"] = serde_json::json!(before);
            });
            assert!(
                matches!(forged, Err(IdentityError::RestoreInvariantViolated { .. })),
                "{before}"
            );
        }
    }

    fn name_of(register: &IdentityRegister, membership: &MembershipId) -> BindingId {
        register
            .live_bindings_of(membership)
            .into_iter()
            .find(|id| is_account_name(register.binding(id).unwrap()))
            .unwrap()
    }

    /// Alice without a sign-in to RataHQ itself, who began to leave the product.
    fn leaving_the_product() -> Alice {
        let mut alice = alice();
        let own = alice_binding(&alice.register, &alice.account);
        alice.register.unlink_as(&own).unwrap();
        leave_product(&mut alice.register, "sub-alice");
        alice
    }

    #[test]
    fn whoever_can_still_finish_a_leave_is_not_locked_out() {
        // She is leaving RataHQ itself, and her sign-in there still finishes that.
        let mut register = alice().register;
        register
            .leave_as(&subject("alice"), &application(CORE))
            .unwrap();
        refuses(
            register.return_ground(&subject("alice")),
            ReturnRefusal::NotEligible,
        );
        // Her only membership is a product's, and she is leaving it.
        let mut register = core_register();
        login_settled(&mut register, "alice", "sub-alice");
        leave_product(&mut register, "sub-alice");
        let login = fresh_login(&register, APP_A, "sub-alice");
        let session = register.login_session_capability(login, NOW).unwrap();
        assert_eq!(session.class(), SubjectSessionClass::Departure);
        refuses(
            register.return_ground(&subject("alice")),
            ReturnRefusal::NotEligible,
        );
        refuses(
            asked(&register, "return-one", "alice").approve(&mut register, NOW),
            ReturnRefusal::NotEligible,
        );
        // A thief's leave is answered by recording the compromise first.
        compromise(&mut register, &adjudicator(), "alice");
        assert_eq!(
            register.return_ground(&subject("alice")),
            Ok(ReturnGround::Compromised)
        );
        let login = fresh_login(&register, APP_A, "sub-alice");
        assert!(register.login_session_capability(login, NOW).is_err());
        asked(&register, "return-one", "alice").wait(&mut register);
        let login = fresh_login(&register, APP_A, "sub-alice");
        assert!(register.login_session_capability(login, NOW).is_err());
        complete(&mut register, NEW, READY).unwrap();
    }

    #[test]
    fn a_sign_in_quarantined_before_the_leave_neither_finishes_it_nor_objects() {
        let mut register = core_register();
        let product = login_settled(&mut register, "alice", "sub-alice");
        let own = alice_binding(&register, &product);
        register
            .transition_binding(
                &other_adjudicator(),
                &own,
                BindingTransition::Quarantine,
                "disputed",
            )
            .unwrap();
        register
            .leave_as(&subject("alice"), &application(APP_A))
            .unwrap();
        let login = fresh_login(&register, APP_A, "sub-alice");
        assert!(register.login_session_capability(login, NOW).is_err());
        assert_eq!(
            register.return_ground(&subject("alice")),
            Ok(ReturnGround::NoSignIn)
        );
    }

    #[test]
    fn whoever_took_a_merged_persons_sign_in_away_does_not_approve_after_the_split() {
        let (mut register, _) = without_core_sign_in();
        login_settled(&mut register, "alias", "sub-alias");
        let theirs = register
            .memberships_of(&subject("alias"))
            .flat_map(|held| register.provider_bindings_of(&held.membership_id))
            .map(|own| own.binding_id.clone())
            .next()
            .unwrap();
        register
            .transition_binding(
                &approver(),
                &theirs,
                BindingTransition::Quarantine,
                "disputed",
            )
            .unwrap();
        let split = merge_alias(&mut register, &[APP_A]);
        compromise(&mut register, &adjudicator(), "alice");
        let ask = asked(&register, "return-one", "alice");
        ask.approve_as(&mut register, &fourth_adjudicator(), NOW)
            .unwrap();
        register
            .tell_of_return(&adjudicator(), &ask.subject, &ask.id, TOLD)
            .unwrap();
        complete(&mut register, NEW, READY).unwrap();
        repair(&mut register, &split);
        let mut ask = asked(&register, "return-two", "alias");
        ask.request = commitment(&register, "sub-newer");
        ask.confirmed = ask.request.clone();
        assert_eq!(
            ask.approve(&mut register, READY),
            Err(IdentityError::RecoveryAdjudicatorConflict)
        );
    }

    #[test]
    fn a_sign_in_that_can_finish_a_leave_objects_to_a_return_and_does_nothing_else() {
        let Alice {
            mut register,
            product,
            ..
        } = leaving_the_product();
        let mut ask = asked(&register, "return-one", "alice");
        ask.approve(&mut register, NOW).unwrap();
        let mut register = rows_roundtrip(&register);
        let login = |register: &IdentityRegister| fresh_login(register, APP_A, "sub-alice");
        let session = register
            .login_session_capability(login(&register), NOW)
            .unwrap();
        assert_eq!(session.subject(), &subject("alice"));
        // It finishes no leave while the return is open.
        let again = register
            .login_session_capability(login(&register), NOW)
            .unwrap();
        if let Ok(stepped) = register.step_up(
            again,
            login(&register),
            StepUpAction::Leave,
            STEP_UP_STARTED,
            NOW,
        ) {
            assert!(register.close_departure(&stepped, &product).is_err());
        }
        register.contest_recovery(&session, NOW).unwrap();
        assert_eq!(state_at(&register, NOW), ReturnState::Stopped);
        assert_eq!(control(&register, "alice"), ControlState::Controlled);

        // One that overrules the objection takes every sign-in out.
        ask.id = id("return-two");
        ask.overrules = Some(id("return-one"));
        ask.approve(&mut register, NOW).unwrap();
        assert!(
            register
                .login_session_capability(login(&register), NOW)
                .is_err()
        );
    }

    #[test]
    fn a_return_restores_only_the_account_names_the_compromise_quarantined() {
        for (separate, compromised) in [(false, true), (true, true), (true, false)] {
            let Alice {
                mut register,
                account,
                product,
                ..
            } = alice();
            let name = name_of(&register, &product);
            if separate {
                register
                    .transition_binding(
                        &other_adjudicator(),
                        &name,
                        BindingTransition::Quarantine,
                        "name-disputed",
                    )
                    .unwrap();
            }
            if compromised {
                compromise(&mut register, &adjudicator(), "alice");
            } else {
                let own = alice_binding(&register, &account);
                register.unlink_as(&own).unwrap();
            }
            // Both adjudicators see a name that will not come back, and history keeps it.
            let held = if separate {
                BTreeSet::from([name.clone()])
            } else {
                BTreeSet::new()
            };
            let rows = register.returnable_memberships(&subject("alice"));
            let row = rows.iter().find(|row| row.membership == product).unwrap();
            assert_eq!(row.names_held, held);
            let mut ask = asked(&register, "return-one", "alice");
            ask.memberships.insert(product.clone());
            ask.wait(&mut register);
            let approved = register
                .events()
                .iter()
                .find_map(|event| match &event.kind {
                    IdentityEventKind::ReturnApproved { memberships, .. } => Some(memberships),
                    _ => None,
                });
            let row = approved
                .unwrap()
                .iter()
                .find(|row| row.membership == product);
            assert_eq!(row.unwrap().names_held, held);
            let mut register = rows_roundtrip(&register);
            complete(&mut register, NEW, READY).unwrap();
            assert_eq!(
                register.binding(&name).unwrap().state,
                if separate {
                    BindingState::Quarantined
                } else {
                    BindingState::Active
                }
            );
        }
    }

    #[test]
    fn a_later_decision_about_an_account_name_outlasts_the_return() {
        let Alice {
            mut register,
            product,
            ..
        } = compromised();
        let name = name_of(&register, &product);
        for (by, transition) in [
            (adjudicator(), BindingTransition::Restore),
            (other_adjudicator(), BindingTransition::Quarantine),
        ] {
            register
                .transition_binding(&by, &name, transition, "name-disputed")
                .unwrap();
        }
        let mut ask = asked(&register, "return-one", "alice");
        ask.memberships.insert(product);
        ask.wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();
        assert_eq!(
            register.binding(&name).unwrap().state,
            BindingState::Quarantined
        );
    }

    #[test]
    fn a_name_that_a_leave_ended_before_the_compromise_comes_back() {
        for disputed in [false, true] {
            let mut register = core_register();
            login_settled(&mut register, "alice", "sub-alice");
            let (account, name) = register.join_existing("alice", CORE, "user-alice").unwrap();
            if disputed {
                register
                    .transition_binding(
                        &other_adjudicator(),
                        &name,
                        BindingTransition::Quarantine,
                        "name-disputed",
                    )
                    .unwrap();
            }
            register
                .leave_as(&subject("alice"), &application(CORE))
                .unwrap();
            compromise(&mut register, &adjudicator(), "alice");
            let mut ask = asked(&register, "return-one", "alice");
            let rows = register.returnable_memberships(&ask.subject);
            let row = rows.iter().find(|row| row.membership == account).unwrap();
            assert_eq!(row.names_held.len(), usize::from(disputed));
            ask.lifted.insert((account.clone(), ReturnHold::Leaving));
            ask.wait(&mut register);
            complete(&mut register, NEW, READY).unwrap();
            let register = rows_roundtrip(&register);
            let names = register
                .live_bindings_of(&account)
                .into_iter()
                .filter(|id| {
                    let row = register.binding(id).unwrap();
                    is_account_name(row) && row.state == BindingState::Active
                });
            assert_eq!(names.count(), usize::from(!disputed));
        }
    }

    #[test]
    fn restore_refuses_account_names_no_compromise_quarantined() {
        for quarantined in [false, true] {
            let Alice {
                mut register,
                product,
                ..
            } = alice();
            let name = name_of(&register, &product);
            if quarantined {
                register
                    .transition_binding(
                        &other_adjudicator(),
                        &name,
                        BindingTransition::Quarantine,
                        "name-disputed",
                    )
                    .unwrap();
            }
            assert!(matches!(
                restore_forged(&register, |snapshot| {
                    snapshot["persons"]["alice"]["compromise_held_names"] =
                        serde_json::json!([name]);
                }),
                Err(IdentityError::RestoreInvariantViolated { .. })
            ));
        }
    }

    #[test]
    fn what_two_adjudicators_decided_excludes_neither_from_a_return() {
        // The second of them approved a merge that left alias's sign-in out.
        let mut register = returned().register;
        let login = core_login(&register, CORE, "sub-alice");
        let (_, closed) = sign_up(&mut register, "alias", login);
        register
            .open_resolution_case(
                &approver(),
                &subject("alias"),
                case("case-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            )
            .unwrap();
        let merge = MergeAuthorization {
            case: case("case-merge"),
            continuing: subject("alice"),
            duplicate: subject("alias"),
            rebind: BTreeSet::from([closed.clone()]),
        };
        register.merge_persons(&approver(), merge).unwrap();
        assert_ne!(
            register.binding(&closed).unwrap().state,
            BindingState::Active
        );
        compromise(&mut register, &adjudicator(), "alice");
        let mut ask = asked(&register, "return-two", "alice");
        ask.request = commitment(&register, "sub-newer");
        ask.confirmed = ask.request.clone();
        ask.approve(&mut register, READY).unwrap();
    }

    #[test]
    fn a_person_without_any_sign_in_is_checked_by_both_adjudicators() {
        let mut register = core_register();
        let product = login_settled(&mut register, "alice", "sub-alice");
        let own = alice_binding(&register, &product);
        register.unlink_as(&own).unwrap();
        let mut ask = asked(&register, "return-one", "alice");
        let check = Some(PersonCheck::VideoWithDocument);
        for checks in [(None, None), (check, None), (None, check)] {
            ask.checks = checks;
            refuses(ask.approve(&mut register, NOW), ReturnRefusal::CheckMissing);
        }
        ask.checks = (check, check);
        ask.approve(&mut register, NOW).unwrap();
    }

    #[test]
    fn whoever_took_a_sign_in_away_does_not_approve_the_return() {
        for transition in [
            BindingTransition::Quarantine,
            BindingTransition::Revoke,
            BindingTransition::Transfer,
        ] {
            let mut register = core_register();
            let product = login_settled(&mut register, "alice", "sub-alice");
            let own = alice_binding(&register, &product);
            register
                .transition_binding(&approver(), &own, transition, "disputed")
                .unwrap();
            let mut register = rows_roundtrip(&register);
            let ask = asked(&register, "return-one", "alice");
            assert_eq!(
                ask.approve(&mut register, NOW),
                Err(IdentityError::RecoveryAdjudicatorConflict)
            );
            ask.approve_as(&mut register, &fourth_adjudicator(), NOW)
                .unwrap();
            register
                .tell_of_return(&adjudicator(), &ask.subject, &ask.id, TOLD)
                .unwrap();
            complete(&mut register, NEW, READY).unwrap();
            // Who took the old one away says nothing about the next return.
            compromise(&mut register, &adjudicator(), "alice");
            let mut ask = asked(&register, "return-two", "alice");
            ask.request = commitment(&register, "sub-newer");
            ask.confirmed = ask.request.clone();
            ask.approve(&mut register, READY).unwrap();
        }
        // The recorder of a compromise that a recovery code answered took them away too.
        let mut register = core_register();
        login_settled(&mut register, "alice", "sub-alice");
        let shown = alice_enrols(&mut register, 1);
        compromise(&mut register, &approver(), "alice");
        register
            .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
            .unwrap();
        register
            .complete_recovery(&adjudicator(), &subject("alice"), AFTER_QUARANTINE)
            .unwrap();
        assert_eq!(
            asked(&register, "return-one", "alice").approve(&mut register, NOW),
            Err(IdentityError::RecoveryAdjudicatorConflict)
        );
    }

    #[test]
    fn a_sign_in_one_person_alone_takes_during_the_wait_stops_the_completion() {
        type Take = fn(&mut IdentityRegister, &RoleCapability, &MembershipId, &BindingId);
        fn end(
            register: &mut IdentityRegister,
            by: &RoleCapability,
            sign_in: &BindingId,
            transition: BindingTransition,
        ) {
            register
                .transition_binding(by, sign_in, transition, "disputed")
                .unwrap();
        }
        let supersede: Take = |register, by, product, _| {
            register
                .transition_membership(by, product, MembershipTransition::Supersede, "x")
                .unwrap();
        };
        let quarantine: Take =
            |register, by, _, own| end(register, by, own, BindingTransition::Quarantine);
        let revoke: Take = |register, by, _, own| end(register, by, own, BindingTransition::Revoke);
        let transfer: Take =
            |register, by, _, own| end(register, by, own, BindingTransition::Transfer);
        // The leave fenced it, and it could still object.
        let tombstone: Take =
            |register, by, _, own| end(register, by, own, BindingTransition::Tombstone);
        for (start, take) in [
            (locked_out as fn() -> Alice, quarantine),
            (locked_out, revoke),
            (locked_out, transfer),
            (locked_out, supersede),
            (leaving_the_product, tombstone),
        ] {
            for (taker, other) in [
                (approver(), fourth_adjudicator()),
                (fourth_adjudicator(), approver()),
            ] {
                let Alice {
                    mut register,
                    product,
                    ..
                } = start();
                let own = register
                    .provider_bindings_of(&product)
                    .next()
                    .unwrap()
                    .binding_id
                    .clone();
                let first = asked(&register, "return-one", "alice");
                first.wait(&mut register);
                take(&mut register, &taker, &product, &own);
                let mut register = rows_roundtrip(&register);
                refuses(
                    complete(&mut register, NEW, READY),
                    ReturnRefusal::SignInTaken,
                );
                // Stopped, or not completed in time: the next one has to name it.
                for (reason, at) in [("sign-in-taken", READY), (RETURN_EXPIRED, OVER)] {
                    let mut register = register.clone();
                    register
                        .stop_return(&adjudicator(), &first.subject, &first.id, reason, at)
                        .unwrap();
                    let mut next = Asked {
                        id: id("return-two"),
                        superseded: register.superseded_alone(&first.subject),
                        ..first.clone()
                    };
                    refuses(
                        next.approve_as(&mut register, &other, at),
                        ReturnRefusal::Cooldown,
                    );
                    next.overrules = Some(first.id.clone());
                    assert_eq!(
                        next.approve_as(&mut register, &taker, at),
                        Err(IdentityError::RecoveryAdjudicatorConflict)
                    );
                    next.approve_as(&mut register, &other, at).unwrap();
                    register
                        .tell_of_return(&adjudicator(), &next.subject, &next.id, at)
                        .unwrap();
                    let mut register = rows_roundtrip(&register);
                    complete(&mut register, NEW, at + RETURN_WAIT_SECONDS).unwrap();
                }
            }
        }
        // Somebody else's sign-in stops nothing.
        let mut register = locked_out().register;
        let bobs = login_settled(&mut register, "bob", "sub-bob");
        asked(&register, "return-one", "alice").wait(&mut register);
        register
            .transition_membership(&approver(), &bobs, MembershipTransition::Supersede, "x")
            .unwrap();
        complete(&mut register, NEW, READY).unwrap();
    }

    #[test]
    fn whoever_ended_a_membership_does_not_approve_its_persons_return() {
        for steps in [
            &[(approver(), MembershipTransition::Supersede)][..],
            &[
                (adjudicator(), MembershipTransition::Supersede),
                (approver(), MembershipTransition::Tombstone),
            ],
        ] {
            let mut register = locked_out().register;
            let product = register
                .memberships_of(&subject("alice"))
                .find(|held| held.application == application(APP_A))
                .unwrap()
                .membership_id
                .clone();
            for (by, transition) in steps {
                register
                    .transition_membership(by, &product, *transition, "disputed")
                    .unwrap();
            }
            let mut register = rows_roundtrip(&register);
            let ask = asked(&register, "return-one", "alice");
            assert_eq!(
                ask.approve(&mut register, NOW),
                Err(IdentityError::RecoveryAdjudicatorConflict)
            );
            ask.approve_as(&mut register, &fourth_adjudicator(), NOW)
                .unwrap();
        }
    }

    #[test]
    fn whoever_lost_every_membership_to_one_person_gets_an_account_of_their_own() {
        for compromise_first in [false, true] {
            for tombstone in [false, true] {
                let Alice {
                    mut register,
                    account,
                    product,
                    ..
                } = alice();
                if compromise_first {
                    compromise(&mut register, &adjudicator(), "alice");
                }
                for ended in [&account, &product] {
                    register
                        .transition_membership(
                            &approver(),
                            ended,
                            MembershipTransition::Supersede,
                            "disputed",
                        )
                        .unwrap();
                    if tombstone {
                        register
                            .transition_membership(
                                &adjudicator(),
                                ended,
                                MembershipTransition::Tombstone,
                                "disputed",
                            )
                            .unwrap();
                    }
                }
                let mut register = rows_roundtrip(&register);
                let both = BTreeSet::from([account.clone(), product.clone()]);
                assert_eq!(register.superseded_alone(&subject("alice")), both);
                let ask = asked(&register, "return-one", "alice");
                let by = fourth_adjudicator();
                // Both checks and every such membership, the RataHQ account too; nothing else.
                let check = Some(PersonCheck::KnownInPerson);
                for checks in [(None, None), (check, None), (None, check)] {
                    let ask = Asked {
                        checks,
                        ..ask.clone()
                    };
                    refuses(
                        ask.approve_as(&mut register, &by, NOW),
                        ReturnRefusal::CheckMissing,
                    );
                }
                for superseded in [BTreeSet::new(), BTreeSet::from([product.clone()])] {
                    let ask = Asked {
                        superseded,
                        ..ask.clone()
                    };
                    refuses(
                        ask.approve_as(&mut register, &by, NOW),
                        ReturnRefusal::SupersededNotNamed,
                    );
                }
                assert_eq!(
                    ask.approve(&mut register, NOW),
                    Err(IdentityError::RecoveryAdjudicatorConflict)
                );
                ask.approve_as(&mut register, &by, NOW).unwrap();
                assert!(last_events(&register).contains(account.as_str()));
                register
                    .tell_of_return(&adjudicator(), &ask.subject, &ask.id, TOLD)
                    .unwrap();
                let mut register = rows_roundtrip(&register);
                let done = complete(&mut register, NEW, READY).unwrap();
                assert!(!both.contains(&done.membership));
                assert_eq!(done.application, application(CORE));
                assert_eq!(done.membership_state, MembershipState::Active);
                for ended in &both {
                    assert!(state_of(&register, ended).is_terminal());
                }
                let session = session_at(&register, NEW, READY).unwrap();
                assert_eq!(session.subject(), &subject("alice"));
                assert_eq!(session.class(), SubjectSessionClass::Ordinary);
                assert!(session_at(&register, "sub-alice", READY).is_err());
                // Answered: the next return starts from the new account.
                assert!(register.superseded_alone(&subject("alice")).is_empty());
                assert_whole_state_eq(&rows_roundtrip(&register), &register);
            }
        }
    }

    #[test]
    fn whoever_superseded_an_account_without_a_sign_in_does_not_approve_either() {
        // Her sign-in is a product's; the RataHQ account never had one of its own.
        let mut register = core_register();
        let product = login_settled(&mut register, "alice", "sub-alice");
        let (account, _) = register.join_existing("alice", CORE, "user-alice").unwrap();
        register
            .transition_membership(&approver(), &account, MembershipTransition::Supersede, "x")
            .unwrap();
        let own = alice_binding(&register, &product);
        register.unlink_as(&own).unwrap();
        let ask = asked(&register, "return-one", "alice");
        assert_eq!(ask.superseded, BTreeSet::from([account]));
        assert_eq!(
            ask.approve(&mut register, NOW),
            Err(IdentityError::RecoveryAdjudicatorConflict)
        );
        ask.approve_as(&mut register, &fourth_adjudicator(), NOW)
            .unwrap();
    }

    #[test]
    fn a_finished_leave_and_a_person_who_never_signed_in_still_get_no_return() {
        let mut register = core_register();
        let product = login_settled(&mut register, "alice", "sub-alice");
        register
            .leave_as(&subject("alice"), &application(APP_A))
            .unwrap();
        register.close_departure_as(&product).unwrap();
        assert!(state_of(&register, &product).is_terminal());
        refuses(
            register.return_ground(&subject("alice")),
            ReturnRefusal::NotEligible,
        );
        // Nobody ever used this one, so an application lets them in again.
        let bobs = provisioned(&mut register, "bob");
        register
            .transition_membership(&approver(), &bobs, MembershipTransition::Supersede, "x")
            .unwrap();
        refuses(
            register.return_ground(&subject("bob")),
            ReturnRefusal::NotEligible,
        );
    }

    #[test]
    fn a_merge_and_a_split_exclude_nobody_from_a_return() {
        // The approver of both ended memberships with them: alias's own, then their successor.
        let mut register = core_register();
        for who in ["alice", "alias"] {
            let login = core_login(&register, CORE, &format!("sub-{who}"));
            sign_up(&mut register, who, login);
        }
        joined(&mut register, "alias", APP_A);
        let split = merge_alias(&mut register, &[CORE, APP_A]);
        let ended = |register: &IdentityRegister, who: &str| {
            register
                .memberships_of(&subject(who))
                .filter(|held| held.state == MembershipState::Superseded)
                .count()
        };
        assert_eq!(
            (ended(&register, "alice"), ended(&register, "alias")),
            (0, 2)
        );
        assert!(register.superseded_alone(&subject("alias")).is_empty());
        let by = |register: &IdentityRegister, who: &str| {
            let mut register = register.clone();
            if register.person(&subject(who)).unwrap().control == ControlState::Controlled {
                compromise(&mut register, &fourth_adjudicator(), who);
            }
            asked(&register, "return-one", who).approve_as(&mut register, &adjudicator(), NOW)
        };
        by(&register, "alice").unwrap();
        register
            .split_merge_at(&adjudicator(), split, NOW, None, &BTreeMap::new())
            .unwrap();
        assert_eq!(ended(&register, "alice"), 1);
        by(&register, "alice").unwrap();
        by(&register, "alias").unwrap();
    }

    #[test]
    fn an_account_that_never_had_a_sign_in_is_checked_by_both_adjudicators() {
        let mut register = core_register();
        settled_person(&mut register, "bob", CORE, "user-bob");
        assert_eq!(
            register.return_ground(&subject("bob")),
            Ok(ReturnGround::NoCoreSignIn)
        );
        let mut ask = asked(&register, "return-one", "bob");
        let check = Some(PersonCheck::VideoWithDocument);
        for checks in [(None, None), (check, None), (None, check)] {
            ask.checks = checks;
            refuses(ask.approve(&mut register, NOW), ReturnRefusal::CheckMissing);
        }
        ask.checks = (check, check);
        ask.approve(&mut register, NOW).unwrap();
    }

    #[test]
    fn restore_compares_what_a_return_closed_with_the_sign_ins_there_were() {
        let register = returned().register;
        let nobodys = commitment(&register, "sub-nobody").as_str().to_owned();
        for one_more in [false, true] {
            let forged = restore_forged(&register, |snapshot| {
                let closed = snapshot["persons"]["alice"]["closed_access"]["sign_ins"]
                    .as_array_mut()
                    .unwrap();
                if one_more {
                    closed.push(nobodys.as_str().into());
                } else {
                    closed.pop().unwrap();
                }
            });
            assert!(matches!(
                forged,
                Err(IdentityError::RestoreInvariantViolated { .. })
            ));
        }
    }

    #[test]
    fn a_hold_that_came_after_the_return_outlasts_a_cancelled_leave() {
        let Alice {
            mut register,
            product,
            ..
        } = alice();
        register
            .leave_as(&subject("alice"), &application(APP_A))
            .unwrap();
        compromise(&mut register, &adjudicator(), "alice");
        let mut ask = asked(&register, "return-one", "alice");
        ask.memberships.insert(product.clone());
        ask.wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();
        register.hold_departure(&product);
        let cap = stepped_new(&register, StepUpAction::Leave);
        assert_eq!(
            register
                .decide_open_leave(&cap, &product, LeaveDecision::Cancel)
                .map(|decided| decided.state),
            Ok(MembershipState::Suspended)
        );
    }

    #[test]
    fn a_sign_in_that_works_again_during_the_wait_stops_the_return() {
        let mut register = core_register();
        login_settled(&mut register, "alice", "sub-alice");
        let primary = ProviderRouteId::new("primary").unwrap();
        register
            .withdraw_provider_route(&registry(), &tenant_one(), &application(APP_A), &primary)
            .unwrap();
        let ask = asked(&register, "return-one", "alice");
        assert_eq!(
            register.return_ground(&ask.subject),
            Ok(ReturnGround::NoSignIn)
        );
        ask.wait(&mut register);
        let mut lost = rows_roundtrip(&register);
        complete(&mut lost, NEW, READY).unwrap();
        // The product has a route to the same provider again.
        let key = ProviderRoute::registry_key(&application(APP_A), &primary);
        let mut restored = restore_patched(&register, |snapshot| {
            let route = snapshot["provider_routes"][&key].as_object_mut().unwrap();
            assert!(route.insert("withdrawn".to_owned(), false.into()).is_some());
        });
        refuses(
            complete(&mut restored, NEW, READY),
            ReturnRefusal::SignInWorks,
        );
        let login = fresh_login(&restored, APP_A, "sub-alice");
        let session = restored.login_session_capability(login, NOW).unwrap();
        restored.contest_recovery(&session, NOW).unwrap();
        assert_eq!(control(&restored, "alice"), ControlState::Controlled);
    }

    #[test]
    fn after_a_return_every_old_way_in_stays_closed() {
        let Alice {
            mut register,
            account,
            product,
            codes: shown,
        } = alice();
        let session = session_at(&register, "sub-alice", NOW).unwrap();
        let anchor = register.session_anchor(&session).unwrap();
        register
            .record_compromise(&adjudicator(), &subject("alice"), "account-takeover")
            .unwrap();
        // Whatever was open before.
        outstanding_invitation(&mut register, &product, 9);
        let old: Vec<BindingId> = register
            .sign_ins_ever_of(&subject("alice"))
            .map(|binding| binding.binding_id.clone())
            .collect();
        assert_eq!(old.len(), 2);
        let mut ask = asked(&register, "return-one", "alice");
        ask.memberships.insert(product.clone());
        ask.approve(&mut register, NOW).unwrap();
        // An invitation does not outlive the approval.
        assert!(!invited_to(&register, &product));
        register
            .tell_of_return(&adjudicator(), &ask.subject, &ask.id, TOLD)
            .unwrap();
        outstanding_invitation(&mut register, &product, 9);
        let done = complete(&mut register, NEW, READY).unwrap();
        assert!(!invited_to(&register, &product));

        let mut register = rows_roundtrip(&register);
        for now in [NOW, READY] {
            assert!(session_at(&register, "sub-alice", now).is_err());
        }
        let login = fresh_login(&register, APP_A, "sub-alice");
        assert!(register.login_session_capability(login, NOW).is_err());
        assert!(register.capability_from_anchor(&anchor).is_err());
        assert!(register.contest_recovery(&session, READY).is_err());
        let set = register.passkeys.get(&subject("alice")).unwrap();
        assert!(set.passkeys.is_empty());
        for code in &shown {
            assert_eq!(
                register.begin_recovery_with_code(code, READY).unwrap_err(),
                recovery_refused()
            );
        }
        for membership in [&account, &product] {
            assert!(
                register
                    .issue_invitation(&provisioner(), membership, &secret(4), READY)
                    .is_err()
            );
        }
        for binding in &old {
            assert_eq!(
                register.binding(binding).unwrap().state,
                BindingState::Revoked
            );
            for cap in [adjudicator(), approver()] {
                assert!(
                    register
                        .transition_binding(&cap, binding, BindingTransition::Restore, "undo")
                        .is_err()
                );
            }
        }
        // Not even the person links the old provider account again; another one they do.
        let cap = stepped_new(&register, StepUpAction::Link);
        let login = core_login_at(&register, CORE, "sub-alice", READY);
        refuses(
            register.link_binding_from_login(&cap, &subject("alice"), login, READY),
            ReturnRefusal::OldSignIn,
        );
        let login = core_login_at(&register, CORE, "sub-alice-second", READY);
        let second = register
            .link_binding_from_login(&cap, &subject("alice"), login, READY)
            .unwrap();
        // What was added after the return may be unlinked and linked again.
        register.unlink_as(&second).unwrap();
        let login = core_login_at(&register, CORE, "sub-alice-second", READY);
        let cap = stepped_new(&register, StepUpAction::Link);
        register
            .link_binding_from_login(&cap, &subject("alice"), login, READY)
            .unwrap();
        assert!(session_at(&register, NEW, READY).is_ok());
        assert_eq!(
            register.binding(&done.binding).unwrap().cause,
            BindingCause::Recovery
        );
    }

    #[test]
    fn a_compromise_ends_an_open_return_and_stands() {
        for told in [false, true] {
            for ground in [ReturnGround::Compromised, ReturnGround::NoCoreSignIn] {
                let mut register = match ground {
                    ReturnGround::Compromised => compromised().register,
                    _ => without_core_sign_in().0,
                };
                let ask = asked(&register, "return-one", "alice");
                assert_eq!(register.return_ground(&ask.subject), Ok(ground));
                ask.approve(&mut register, NOW).unwrap();
                if told {
                    register
                        .tell_of_return(&adjudicator(), &ask.subject, &ask.id, TOLD)
                        .unwrap();
                }
                register
                    .record_compromise(&approver(), &ask.subject, "account-takeover")
                    .unwrap();
                assert_eq!(control(&register, "alice"), ControlState::Compromised);
                assert!(register.recovery_attempts.is_empty());
                assert!(last_events(&register).contains("return-stopped"));
                refuses(complete(&mut register, NEW, READY), ReturnRefusal::NotOpen);
                assert_whole_state_eq(&rows_roundtrip(&register), &register);
                // The new recorder may not approve the next one.
                let next = Asked {
                    id: id("return-two"),
                    ..ask
                };
                assert_eq!(
                    next.approve(&mut register, READY),
                    Err(IdentityError::RecoveryAdjudicatorConflict)
                );
            }
        }
    }

    #[test]
    fn a_membership_is_not_claimed_while_its_person_awaits_a_return() {
        let mut register = core_register();
        let declared = unclaimed(&mut register);
        let holder = register.membership(&declared).unwrap().subject.clone();
        let account = register
            .join_application(
                &provisioner(),
                &holder,
                &application(CORE),
                CreationRoute::DirectSignup,
            )
            .unwrap();
        let_in_by_invitation(&mut register, &account, CORE, "sub-holder");
        let login = core_login(&register, CORE, "sub-bob");
        sign_up(&mut register, "bob", login);
        let session = session_at(&register, "sub-bob", NOW).unwrap();
        let session = confirmed_to_link(&mut register, session);
        let claim = |register: &mut IdentityRegister| {
            register.claim_unclaimed_membership(&session, &declared, "ceremony-1", NOW)
        };
        claim(&mut register.register.clone()).unwrap();
        let ask = Asked {
            subject: holder.clone(),
            ..asked(&register, "return-one", "bob")
        };
        ask.approve(&mut register, NOW).unwrap();
        assert_eq!(
            claim(&mut register),
            Err(IdentityError::SubjectCapabilityRefused {
                reason: "the account of the membership's person is being returned"
            })
        );
        register
            .stop_return(&adjudicator(), &holder, &ask.id, "false-claim", NOW)
            .unwrap();
        claim(&mut register).unwrap();
    }

    #[test]
    fn an_open_return_keeps_a_split_waiting() {
        let (mut register, _) = without_core_sign_in();
        login_settled(&mut register, "alias", "sub-alias");
        let split = merge_alias(&mut register, &[APP_A]);
        let ask = asked(&register, "return-one", "alice");
        ask.approve(&mut register, NOW).unwrap();
        let run = |register: &mut IdentityRegister| {
            register.split_merge_at(&adjudicator(), split.clone(), NOW, None, &BTreeMap::new())
        };
        assert!(matches!(
            run(&mut register),
            Err(IdentityError::ControlNotCurrent { .. })
        ));
        register
            .stop_return(&adjudicator(), &ask.subject, &ask.id, "false-claim", NOW)
            .unwrap();
        run(&mut register).unwrap();
    }

    #[test]
    fn a_sign_in_a_standing_merge_moved_is_an_old_one() {
        let (mut register, _) = without_core_sign_in();
        login_settled(&mut register, "alias", "sub-alias");
        merge_alias(&mut register, &[APP_A]);
        let moved = commitment(&register, "sub-alias");
        let ask = Asked {
            request: moved.clone(),
            confirmed: moved,
            ..asked(&register, "return-one", "alice")
        };
        refuses(ask.approve(&mut register, NOW), ReturnRefusal::OldSignIn);
    }

    #[test]
    fn a_return_keeps_its_deadlines_across_restarts_in_every_state() {
        let mut register = compromised().register;
        let ask = asked(&register, "return-one", "alice");
        let restarted = |register: &IdentityRegister| {
            let again = rows_roundtrip(register);
            assert_whole_state_eq(&again, register);
            for now in [NOW, TOLD, READY, OVER] {
                assert_eq!(
                    again.return_status(&subject("alice"), now),
                    register.return_status(&subject("alice"), now)
                );
            }
        };
        ask.approve(&mut register, NOW).unwrap();
        restarted(&register);
        register
            .tell_of_return(&adjudicator(), &ask.subject, &ask.id, TOLD)
            .unwrap();
        restarted(&register);
        let status = register.return_status(&ask.subject, TOLD).unwrap();
        assert_eq!(status.wait_until, Some(READY));
        assert_eq!(status.use_until, Some(OVER));
        let mut stopped = register.register.clone();
        stopped
            .stop_return(&adjudicator(), &ask.subject, &ask.id, "false-claim", TOLD)
            .unwrap();
        restarted(&stopped);
        complete(&mut register, NEW, READY).unwrap();
        restarted(&register);
    }

    #[test]
    fn restore_refuses_a_return_the_register_would_not_have_stored() {
        let Alice {
            mut register,
            product,
            ..
        } = compromised();
        let login = core_login(&register, CORE, "sub-bob");
        let (bobs, _) = sign_up(&mut register, "bob", login);
        let mut ask = asked(&register, "return-one", "alice");
        ask.memberships.insert(product.clone());
        ask.wait(&mut register);
        let forged = |change: &dyn Fn(&mut serde_json::Value)| {
            restore_forged(&register, |snapshot| {
                change(&mut snapshot["recovery_attempts"]["alice"]);
            })
        };
        forged(&|_| {}).unwrap();
        type Change<'a> = &'a dyn Fn(&mut serde_json::Value);
        let recorder = serde_json::json!(TEST_ACTOR_REF);
        let changes: [(&str, Change<'_>); 13] = [
            ("a notice that nobody made", &|at| {
                at["basis"]["code_shown_to"] = serde_json::json!({});
            }),
            ("a shorter wait", &|at| {
                at["basis"]["wait_until"] = serde_json::json!(NOW + 60);
                at["basis"]["use_until"] = serde_json::json!(NOW + 60 + RETURN_USE_SECONDS);
            }),
            ("a longer use", &|at| {
                at["basis"]["use_until"] = serde_json::json!(OVER + 1);
            }),
            ("half a notice", &|at| {
                at["basis"]["use_until"] = serde_json::Value::Null;
            }),
            ("begun after its wait", &|at| {
                at["begun_at"] = serde_json::json!(READY);
            }),
            ("approved by the recorder", &|at| {
                at["basis"]["approved_by"] = recorder.clone();
            }),
            ("no recorder", &|at| {
                at["conflicted_adjudicators"] = serde_json::json!([]);
            }),
            ("contested", &|at| {
                at["contested_at"] = serde_json::json!(TOLD);
            }),
            ("other prior control", &|at| {
                at["prior_control"] = serde_json::json!("controlled");
            }),
            ("held before", &|at| {
                at["prior_control"] = serde_json::json!("recovery-held");
            }),
            ("overrules nothing", &|at| {
                at["basis"]["overrules"] = serde_json::json!("return-zero");
            }),
            ("another person's membership", &|at| {
                let epochs = at["basis"]["memberships"][product.as_str()].clone();
                at["basis"]["memberships"][bobs.as_str()] = epochs;
            }),
            ("a later epoch", &|at| {
                at["basis"]["memberships"][product.as_str()]["membership_epoch"] =
                    serde_json::json!(999);
            }),
        ];
        for (what, change) in changes {
            assert!(
                matches!(
                    forged(change),
                    Err(IdentityError::RestoreInvariantViolated { .. })
                ),
                "{what}"
            );
        }
        // What does not parse is refused as well.
        assert!(forged(&|at| at["basis"]["request"] = serde_json::json!("short")).is_err());
        assert!(forged(&|at| at["basis"]["other"] = serde_json::json!(1)).is_err());

        // The person must be held by it, and an id names one return.
        for control in ["controlled", "compromised", "uncontrolled"] {
            assert!(
                restore_forged(&register, |snapshot| {
                    snapshot["persons"]["alice"]["control"] = serde_json::json!(control);
                })
                .is_err()
            );
        }
        let stopped = serde_json::json!({
            "return_id": "return-one", "stopped_at": NOW, "by": "adjudicator"
        });
        for who in ["alice", "bob"] {
            assert!(
                restore_forged(&register, |snapshot| {
                    snapshot["persons"][who]["stopped_return"] = stopped.clone();
                })
                .is_err()
            );
        }
        // A compromise has an id, or no older copy would hear of it.
        let compromised = compromised().register;
        restore_forged(&compromised, |_| {}).unwrap();
        assert!(matches!(
            restore_forged(&compromised, |snapshot| {
                snapshot["persons"]["alice"]["closures"] = serde_json::json!({});
            }),
            Err(IdentityError::RestoreInvariantViolated { .. })
        ));
        // Nobody took a sign-in of a person who only lost one.
        let mut lost = locked_out().register;
        asked(&lost, "return-one", "alice").wait(&mut lost);
        assert!(
            restore_forged(&lost, |snapshot| {
                snapshot["recovery_attempts"]["alice"]["basis"]["sign_in_taken"] =
                    serde_json::json!(true);
            })
            .is_err()
        );
        // Without a contact the wait begins with the approval, not earlier and not later.
        let mut untold = locked_out().register;
        Asked {
            contact: ReturnContact::NoneOnRecord,
            ..asked(&untold, "return-one", "alice")
        }
        .approve(&mut untold, NOW)
        .unwrap();
        for (moved, loads) in [(0, true), (-1, false), (1, false)] {
            let loaded = restore_forged(&untold, |snapshot| {
                let basis = &mut snapshot["recovery_attempts"]["alice"]["basis"];
                for end in ["wait_until", "use_until"] {
                    basis[end] = serde_json::json!(basis[end].as_i64().unwrap() + moved);
                }
            });
            assert_eq!(loaded.is_ok(), loads, "{moved}");
        }
        // Two people waiting for one login.
        assert!(
            restore_forged(&register, |snapshot| {
                let mut copy = snapshot["recovery_attempts"]["alice"].clone();
                copy["basis"]["return_id"] = serde_json::json!("return-two");
                copy["basis"]["memberships"] = serde_json::json!({});
                snapshot["recovery_attempts"]["bob"] = copy;
                let alice = snapshot["persons"]["alice"].clone();
                for field in ["control", "compromise_recorders"] {
                    snapshot["persons"]["bob"][field] = alice[field].clone();
                }
            })
            .is_err()
        );
    }

    /// The list must not show which closings one adjudicator had to do with.
    #[test]
    fn two_closings_by_one_adjudicator_share_no_check() {
        let mut register = compromised().register;
        login_settled(&mut register, "bob", "sub-bob");
        compromise(&mut register, &adjudicator(), "bob");
        let mut checks = BTreeSet::new();
        for closed in register.all_closed() {
            for closure in closed.closures.values() {
                assert_eq!(closure.recorders.len(), 1);
                let check = serde_json::to_value(closure.recorders.first()).unwrap();
                checks.insert(check["check"].as_str().unwrap().to_owned());
            }
        }
        assert_eq!(checks.len(), 2);
    }

    #[test]
    fn restore_refuses_a_completed_return_no_command_leaves() {
        let Alice {
            register, account, ..
        } = returned();
        type Change<'a> = &'a dyn Fn(&mut serde_json::Value);
        let old = register
            .provider_bindings_of(&account)
            .find(|binding| binding.cause != BindingCause::Recovery)
            .unwrap()
            .binding_id
            .clone();
        let changes: [(&str, Change<'_>); 10] = [
            ("closed at no epoch", &|alice| {
                alice["closed_access"]["at_epoch"] = serde_json::json!(0);
            }),
            ("closed at an epoch the person never had", &|alice| {
                alice["closed_access"]["at_epoch"] = serde_json::json!(999);
            }),
            ("closed through nothing", &|alice| {
                alice["closed_access"]["through"] = serde_json::json!([]);
            }),
            ("closed through a sign-in no return gave", &|alice| {
                alice["closed_access"]["through"] = serde_json::json!([old]);
            }),
            ("a sign-in of a return that closed nothing", &|alice| {
                alice["closed_access"] = serde_json::Value::Null;
            }),
            ("a completed return whose id is free again", &|alice| {
                alice["returns"] = serde_json::json!([]);
            }),
            ("a recorder without a compromise", &|alice| {
                alice["compromise_recorders"] = serde_json::json!([TEST_ACTOR_REF]);
            }),
            ("a listed recorder without a compromise", &|alice| {
                alice["listed_recorders"] = serde_json::json!([
                    { "closure": "ab".repeat(32), "check": "cd".repeat(32) }
                ]);
            }),
            ("a return that no closure names", &|alice| {
                alice["closures"] = serde_json::json!({});
            }),
            ("a closure without a random id", &|alice| {
                alice["closures"]["one"] =
                    serde_json::json!({ "for_good": false, "recorders": [] });
            }),
        ];
        restore_forged(&register, |_| {}).unwrap();
        for (what, change) in changes {
            assert!(
                matches!(
                    restore_forged(&register, |snapshot| {
                        change(&mut snapshot["persons"]["alice"]);
                    }),
                    Err(IdentityError::RestoreInvariantViolated { .. })
                ),
                "{what}"
            );
        }
        // Two people never use one id.
        let mut register = register;
        let login = core_login(&register, CORE, "sub-bob");
        sign_up(&mut register, "bob", login);
        assert!(
            restore_forged(&register, |snapshot| {
                snapshot["persons"]["bob"]["returns"] = serde_json::json!(["return-one"]);
            })
            .is_err()
        );
    }

    #[test]
    fn a_claim_brings_no_closed_sign_in_back() {
        // She holds no membership of the product, or she could not claim one.
        let mut register = core_register();
        let login = core_login(&register, CORE, "sub-alice");
        sign_up(&mut register, "alice", login);
        compromise(&mut register, &adjudicator(), "alice");
        asked(&register, "return-one", "alice").wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();
        // Whoever holds the old provider account uses it on a membership alice may claim.
        let declared = unclaimed(&mut register);
        let holder = register.membership(&declared).unwrap().subject.clone();
        let account = register
            .join_application(
                &provisioner(),
                &holder,
                &application(CORE),
                CreationRoute::DirectSignup,
            )
            .unwrap();
        let_in_by_invitation(&mut register, &account, CORE, "sub-holder");
        let theirs = let_in_by_invitation(&mut register, &declared, APP_A, "sub-alice");
        let session = session_at(&register, NEW, READY).unwrap();
        let session = confirmed_to_link(&mut register, session);
        register
            .claim_unclaimed_membership(&session, &declared, "ceremony-1", READY)
            .unwrap();
        assert_eq!(
            register.membership(&declared).unwrap().subject,
            subject("alice")
        );
        assert_eq!(
            register.binding(&theirs).unwrap().state,
            BindingState::Revoked
        );
        let login = fresh_login(&register, APP_A, "sub-alice");
        assert!(register.login_session_capability(login, NOW).is_err());
        assert_whole_state_eq(&rows_roundtrip(&register), &register);
    }

    #[test]
    fn recovery_codes_follow_the_sign_in_of_a_return_to_the_new_account() {
        let (mut register, split) = on_a_strangers_account();
        compromise(&mut register, &adjudicator(), "alice");
        asked(&register, "return-one", "alice").wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();
        let material = codes(9);
        let cap = stepped_new(&register, StepUpAction::RecoveryCodes);
        register
            .enroll_recovery_codes(&cap, &material, READY)
            .unwrap();
        register
            .split_merge_at(&adjudicator(), split, READY, None, &BTreeMap::new())
            .unwrap();
        let mut register = rows_roundtrip(&register);
        let session = register
            .begin_recovery_with_code(&material.expose_once()[0], READY)
            .unwrap();
        assert_eq!(session.subject(), &subject("alice"));
    }

    #[test]
    fn a_merge_proposal_can_name_the_sign_ins_the_merge_leaves_out() {
        let mut register = returned().register;
        let login = core_login(&register, CORE, "sub-alice");
        let (account, closed) = sign_up(&mut register, "alias", login);
        let other = let_in_by_invitation(&mut register, &account, CORE, "sub-alias-app");
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alias"),
                case("case-merge"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            )
            .unwrap();
        let merge_into =
            |continuing: &str, duplicate: &str, rebind: &[&BindingId]| MergeAuthorization {
                case: case("case-merge"),
                continuing: subject(continuing),
                duplicate: subject(duplicate),
                rebind: rebind.iter().map(|id| (*id).clone()).collect(),
            };
        let merge = merge_into("alice", "alias", &[&closed, &other]);
        let left_out = BTreeSet::from([closed.clone()]);
        assert_eq!(register.sign_ins_left_out(&merge), left_out);
        // Only what the merge names moves at all.
        assert_eq!(
            register.sign_ins_left_out(&merge_into("alice", "alias", &[&other])),
            BTreeSet::new()
        );
        // The other way round alias continues with it, and it is left out all the same.
        assert_eq!(
            register.sign_ins_left_out(&merge_into("alias", "alice", &[])),
            left_out
        );
        register
            .merge_persons(&adjudicator(), merge.clone())
            .unwrap();
        // The answer stays the same once the merge is applied.
        assert_eq!(register.sign_ins_left_out(&merge), left_out);
        assert_ne!(
            register.binding(&closed).unwrap().state,
            BindingState::Active
        );
    }

    #[test]
    fn history_and_debug_output_do_not_name_the_provider_account() {
        let mut register = compromised().register;
        let ask = asked(&register, "return-one", "alice");
        ask.wait(&mut register);
        let request = ask.request.as_str().to_owned();
        assert!(!format!("{:?}", register.open_return(&ask.subject)).contains(&request));
        assert!(!last_events(&register).contains(&request));
        let status = register.return_status(&ask.subject, TOLD).unwrap();
        assert!(!serde_json::to_string(&status).unwrap().contains(&request));
        complete(&mut register, NEW, READY).unwrap();
        let history = last_events(&register);
        assert!(!history.contains(&request));
        assert!(!history.contains(NEW));
    }

    #[test]
    fn a_returned_person_may_add_a_passkey_again() {
        let mut register = compromised().register;
        asked(&register, "return-one", "alice").wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();
        let cap = stepped_new(&register, StepUpAction::AddPasskey);
        // A release build lets nobody add a first one, and this is a replacement.
        register
            .add_passkey_when(
                false,
                &cap,
                &new_passkey(&mut device(2), [7; 16]),
                "new phone",
                READY,
            )
            .unwrap();
        let cap = stepped_new(&register, StepUpAction::AddPasskey);
        assert!(
            register
                .add_passkey_when(
                    false,
                    &cap,
                    &new_passkey(&mut device(3), [7; 16]),
                    "another",
                    READY,
                )
                .is_err()
        );
    }

    // What an earlier return closed stays closed, and nobody is left without a way back.

    /// Compromised, returned with [`NEW`] at [`READY`].
    fn returned() -> Alice {
        let mut alice = compromised();
        asked(&alice.register, "return-one", "alice").wait(&mut alice.register);
        complete(&mut alice.register, NEW, READY).unwrap();
        alice
    }

    fn asked_for(register: &IdentityRegister, name: &str, who: &str, sub: &str) -> Asked {
        let request = commitment(register, sub);
        Asked {
            confirmed: request.clone(),
            request,
            ..asked(register, name, who)
        }
    }

    fn state_of(register: &IdentityRegister, membership: &MembershipId) -> MembershipState {
        register.membership(membership).unwrap().state
    }

    fn change(register: &mut IdentityRegister, id: &MembershipId, to: MembershipTransition) {
        register
            .transition_membership(&policy(), id, to, "conduct")
            .unwrap();
    }

    fn compromise(register: &mut IdentityRegister, cap: &RoleCapability, who: &str) {
        register
            .record_compromise(cap, &subject(who), "account-takeover")
            .unwrap();
    }

    /// Alice only has a product membership; the account of alias, merged into her by mistake,
    /// became hers. Returns the repairing split.
    fn on_a_strangers_account() -> (RegisterHarness, SplitAuthorization) {
        let mut register = core_register();
        login_settled(&mut register, "alice", "sub-alice");
        let login = core_login(&register, CORE, "sub-alias");
        sign_up(&mut register, "alias", login);
        let split = merge_alias(&mut register, &[CORE]);
        (register, split)
    }

    #[test]
    fn a_merge_leaves_out_a_sign_in_that_a_return_of_the_continuing_person_closed() {
        let mut register = returned().register;
        // Whoever holds the old provider account signs up as somebody new.
        let login = core_login(&register, CORE, "sub-alice");
        sign_up(&mut register, "alias", login);
        merge_alias(&mut register, &[CORE]);
        assert!(session_at(&register, "sub-alice", READY).is_err());
        assert!(session_at(&register, NEW, READY).is_ok());
        assert_whole_state_eq(&rows_roundtrip(&register), &register);
    }

    #[test]
    fn a_merge_leaves_out_a_sign_in_that_a_return_of_the_duplicate_closed() {
        // Alias came back, and alice signed up with what that return closed.
        let mut register = core_register();
        let login = core_login(&register, CORE, "sub-old");
        sign_up(&mut register, "alias", login);
        compromise(&mut register, &adjudicator(), "alias");
        asked(&register, "return-one", "alias").wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();
        let login = core_login(&register, CORE, "sub-old");
        sign_up(&mut register, "alice", login);
        merge_alias(&mut register, &[CORE]);
        assert!(session_at(&register, "sub-old", READY).is_err());
        let session = session_at(&register, NEW, READY).unwrap();
        assert_eq!(session.subject(), &subject("alice"));
        assert_whole_state_eq(&rows_roundtrip(&register), &register);
    }

    #[test]
    fn a_split_proposal_can_name_who_came_back_since_the_merge() {
        let (mut register, split) = on_a_strangers_account();
        let since = |register: &IdentityRegister, case: &_| {
            register.returned_since(register.merge_record(case).unwrap())
        };
        let alice = BTreeSet::from([subject("alice")]);
        assert!(since(&register, &split.merge_case).is_empty());
        compromise(&mut register, &adjudicator(), "alice");
        asked(&register, "return-one", "alice").wait(&mut register);
        assert!(since(&register, &split.merge_case).is_empty());
        complete(&mut register, NEW, READY).unwrap();
        let register = rows_roundtrip(&register);
        assert_eq!(since(&register, &split.merge_case), alice);

        // One from before the merge says nothing about it.
        let mut register = returned().register;
        let login = core_login(&register, CORE, "sub-alias");
        sign_up(&mut register, "alias", login);
        let split = merge_alias(&mut register, &[CORE]);
        assert!(since(&register, &split.merge_case).is_empty());

        // The return of somebody who took the continuing person in later counts.
        let (mut register, split) = on_a_strangers_account();
        login_settled(&mut register, "zoe", "sub-zoe");
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("alice"),
                case("case-later"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "identity-resolution-case-opened",
            )
            .unwrap();
        let later = MergeAuthorization {
            case: case("case-later"),
            continuing: subject("zoe"),
            duplicate: subject("alice"),
            rebind: BTreeSet::new(),
        };
        register.merge_persons(&adjudicator(), later).unwrap();
        compromise(&mut register, &adjudicator(), "zoe");
        asked(&register, "return-one", "zoe").wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();
        assert_eq!(
            since(&register, &split.merge_case),
            BTreeSet::from([subject("zoe")])
        );
    }

    #[test]
    fn a_split_moves_the_sign_in_of_a_return_to_an_account_of_its_own_person() {
        let (mut register, split) = on_a_strangers_account();
        compromise(&mut register, &adjudicator(), "alice");
        asked(&register, "return-one", "alice").wait(&mut register);
        let done = complete(&mut register, NEW, READY).unwrap();
        let cap = stepped_new(&register, StepUpAction::Link);
        let login = core_login_at(&register, CORE, "sub-second", READY);
        register
            .link_binding_from_login(&cap, &subject("alice"), login, READY)
            .unwrap();
        register
            .split_merge_at(&adjudicator(), split, READY, None, &BTreeMap::new())
            .unwrap();
        let mut register = rows_roundtrip(&register);
        for sub in [NEW, "sub-second"] {
            let session = session_at(&register, sub, READY).unwrap();
            assert_eq!(session.subject(), &subject("alice"));
            assert_eq!(session.class(), SubjectSessionClass::Ordinary);
            assert!(register.is_ratahq_core_session(&session));
            assert_ne!(session.membership(), Some(&done.membership));
        }
        assert_eq!(control(&register, "alias"), ControlState::Uncontrolled);
        // What the return closed stays closed on the new account.
        let cap = stepped_new(&register, StepUpAction::Link);
        for closed in ["sub-alice", "sub-alias"] {
            let login = core_login_at(&register, CORE, closed, READY);
            refuses(
                register.link_binding_from_login(&cap, &subject("alice"), login, READY),
                ReturnRefusal::OldSignIn,
            );
        }
    }

    #[test]
    fn everybody_without_a_working_sign_in_who_signed_in_before_may_come_back() {
        // Unlinked the only sign-in, on a product.
        let mut register = core_register();
        let product = login_settled(&mut register, "alice", "sub-alice");
        let own = alice_binding(&register, &product);
        register.unlink_as(&own).unwrap();
        assert!(register.return_ground(&subject("alice")).is_ok());
        asked(&register, "return-one", "alice").wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();
        assert!(session_at(&register, NEW, READY).is_ok());

        // Compromised, and control recovered by a code: every sign-in stays quarantined.
        let mut register = core_register();
        login_settled(&mut register, "alice", "sub-alice");
        let shown = alice_enrols(&mut register, 1);
        compromise(&mut register, &adjudicator(), "alice");
        register
            .begin_recovery_with_code(&shown[0], RECOVERY_BEGUN_AT)
            .unwrap();
        register
            .complete_recovery(&other_adjudicator(), &subject("alice"), AFTER_QUARANTINE)
            .unwrap();
        assert!(register.return_ground(&subject("alice")).is_ok());

        // The product withdrew the route of its only sign-in.
        let mut register = core_register();
        login_settled(&mut register, "alice", "sub-alice");
        refuses(
            register.return_ground(&subject("alice")),
            ReturnRefusal::NotEligible,
        );
        register
            .withdraw_provider_route(
                &registry(),
                &tenant_one(),
                &application(APP_A),
                &ProviderRouteId::new("primary").unwrap(),
            )
            .unwrap();
        assert!(register.return_ground(&subject("alice")).is_ok());

        // Never signed in: an invitation lets them in, not a return.
        let mut register = core_register();
        provisioned(&mut register, "bob");
        refuses(
            register.return_ground(&subject("bob")),
            ReturnRefusal::NotEligible,
        );
    }

    fn provisioned(register: &mut RegisterHarness, who: &str) -> MembershipId {
        settled_person(register, who, APP_A, &format!("user-{who}"))
    }

    #[test]
    fn the_first_recorder_of_a_compromise_stays_excluded_after_a_second_record() {
        let Alice {
            mut register,
            codes,
            ..
        } = compromised();
        register.begin_recovery_with_code(&codes[0], NOW).unwrap();
        compromise(&mut register, &approver(), "alice");
        let mut register = rows_roundtrip(&register);
        let ask = asked(&register, "return-one", "alice");
        for recorder in [adjudicator(), approver()] {
            assert_eq!(
                ask.approve_as(&mut register, &recorder, NOW),
                Err(IdentityError::RecoveryAdjudicatorConflict)
            );
        }
    }

    #[test]
    fn a_return_closes_the_sign_ins_of_its_own_person_only() {
        let Alice {
            mut register,
            account,
            ..
        } = alice();
        let own = let_in_by_invitation(&mut register, &account, CORE, "sub-own-second");
        register.unlink_as(&own).unwrap();
        let login = fresh_login(&register, CORE, "sub-alias");
        sign_up(&mut register, "alias", login);
        asked(&register, "return-one", "alias").wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();
        merge_alias(&mut register, &[CORE]);
        let key =
            |sub: &str| BindingKey::ExternalPrincipal(core_login(&register, CORE, sub).principal);
        assert!(!register.closed_by_return(&subject("alice"), &key("sub-own-second")));
        assert!(register.closed_by_return(&subject("alice"), &key("sub-alias")));
    }

    /// Alice after alias was merged into her and that was repaired, with every account that the
    /// merge moved to her left ambiguous. `before` happens to alias first.
    fn after_an_ambiguous_split(before: impl FnOnce(&mut RegisterHarness)) -> RegisterHarness {
        split_with_doubts(&[CORE, APP_A], before)
    }

    /// [`after_an_ambiguous_split`] with the accounts in `doubts` ambiguous, the others not.
    fn split_with_doubts(
        doubts: &[&str],
        before: impl FnOnce(&mut RegisterHarness),
    ) -> RegisterHarness {
        let mut register = core_register();
        let login = core_login(&register, CORE, "sub-alice");
        sign_up(&mut register, "alice", login);
        let login = core_login(&register, CORE, "sub-alias");
        sign_up(&mut register, "alias", login);
        joined(&mut register, "alias", APP_A);
        before(&mut register);
        let mut split = merge_alias(&mut register, &[CORE, APP_A]);
        for (origin, to) in &mut split.assignments {
            let app = &register.membership(origin).unwrap().application;
            if matches!(to, SplitAssignment::AssignTo { .. }) && doubts.contains(&app.as_str()) {
                *to = SplitAssignment::Ambiguous;
            }
        }
        register
            .split_merge_at(&adjudicator(), split, NOW, None, &BTreeMap::new())
            .unwrap();
        register.register = rows_roundtrip(&register);
        register
    }

    /// Every sign-in alias had is gone, so that no merge moves one.
    fn revoke_those_of_alias(register: &mut RegisterHarness) {
        let sign_ins: Vec<_> = register
            .memberships_of(&subject("alias"))
            .flat_map(|held| register.provider_bindings_of(&held.membership_id))
            .map(|row| row.binding_id.clone())
            .collect();
        for sign_in in sign_ins {
            register
                .transition_binding(&adjudicator(), &sign_in, BindingTransition::Revoke, "x")
                .unwrap();
        }
    }

    #[test]
    fn whoever_took_a_sign_in_of_an_account_away_never_returns_it_after_a_split() {
        let mut register = after_an_ambiguous_split(|register| {
            let sign_in = register
                .memberships_of(&subject("alias"))
                .filter(|held| held.application == application(APP_A))
                .flat_map(|held| register.provider_bindings_of(&held.membership_id))
                .map(|row| row.binding_id.clone())
                .next()
                .unwrap();
            register
                .transition_binding(&approver(), &sign_in, BindingTransition::Quarantine, "x")
                .unwrap();
        });
        compromise(&mut register, &adjudicator(), "alice");
        let ask = asked(&register, "return-one", "alice");
        assert_eq!(
            ask.approve_as(&mut register, &approver(), NOW),
            Err(IdentityError::RecoveryAdjudicatorConflict)
        );
        ask.approve_as(&mut register, &fourth_adjudicator(), NOW)
            .unwrap();
    }

    #[test]
    fn whoever_ended_an_account_alone_never_returns_its_person_after_a_merge() {
        let mut register = core_register();
        let login = core_login(&register, CORE, "sub-alice");
        sign_up(&mut register, "alice", login);
        let login = core_login(&register, CORE, "sub-alias");
        sign_up(&mut register, "alias", login);
        // Nobody signed in to it, so no sign-in names who ended it.
        let (product, _) = register
            .join_existing("alias", APP_A, "user-alias")
            .unwrap();
        register
            .transition_membership(
                &approver(),
                &product,
                MembershipTransition::Supersede,
                "ended",
            )
            .unwrap();
        merge_alias(&mut register, &[CORE, APP_A]);
        compromise(&mut register, &adjudicator(), "alice");
        let ask = asked(&register, "return-one", "alice");
        assert_eq!(
            ask.approve_as(&mut register, &approver(), NOW),
            Err(IdentityError::RecoveryAdjudicatorConflict)
        );
        ask.approve_as(&mut register, &fourth_adjudicator(), NOW)
            .unwrap();
    }

    #[test]
    fn a_sign_in_of_an_account_stays_an_old_one_after_a_split() {
        let mut register = after_an_ambiguous_split(revoke_those_of_alias);
        compromise(&mut register, &adjudicator(), "alice");
        let ask = asked_for(&register, "return-one", "alice", "sub-alias");
        refuses(ask.approve(&mut register, NOW), ReturnRefusal::OldSignIn);
        // The return closes it for the account as it closes her own.
        asked(&register, "return-two", "alice").wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();
        let key =
            |sub: &str| BindingKey::ExternalPrincipal(core_login(&register, CORE, sub).principal);
        for old in ["sub-alice", "sub-alias"] {
            assert!(
                register.closed_by_return(&subject("alice"), &key(old)),
                "{old}"
            );
        }
        rows_roundtrip(&register);
    }

    #[test]
    fn what_a_return_closed_stays_closed_for_the_account_after_a_split() {
        let register = after_an_ambiguous_split(|register| {
            compromise(register, &adjudicator(), "alias");
            let ask = asked(register, "return-one", "alias");
            ask.wait(register);
            complete(register, NEW, READY).unwrap();
        });
        let key =
            |sub: &str| BindingKey::ExternalPrincipal(core_login(&register, CORE, sub).principal);
        assert!(register.closed_by_return(&subject("alice"), &key("sub-alias")));
        assert!(!register.closed_by_return(&subject("alice"), &key("sub-alice")));
    }

    /// Somebody whose accounts had all ended brings none into a merge. What they signed in with is
    /// still what the one person they now are had before.
    #[test]
    fn a_return_closes_the_sign_ins_of_somebody_merged_in_without_an_account() {
        let mut register = core_register();
        let login = core_login(&register, CORE, "sub-alice");
        sign_up(&mut register, "alice", login);
        let login = core_login(&register, CORE, "sub-alias");
        let (theirs, _) = sign_up(&mut register, "alias", login);
        revoke_those_of_alias(&mut register);
        register
            .transition_membership(
                &adjudicator(),
                &theirs,
                MembershipTransition::Supersede,
                "ended",
            )
            .unwrap();
        merge_alias(&mut register, &[CORE]);
        // Hers for good, although somebody else uses it now.
        let login = core_login(&register, CORE, "sub-alias");
        sign_up(&mut register, "newcomer", login);
        compromise(&mut register, &adjudicator(), "alice");
        let ask = asked_for(&register, "return-one", "alice", "sub-alias");
        refuses(ask.approve(&mut register, NOW), ReturnRefusal::OldSignIn);
        asked(&register, "return-two", "alice").wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();
        let old = BindingKey::ExternalPrincipal(core_login(&register, CORE, "sub-alias").principal);
        assert!(register.closed_by_return(&subject("alice"), &old));
        rows_roundtrip(&register);
    }

    /// An account the product declared, returned to its person, who gets a new sign-in. Then dana,
    /// who uses the closed one now, claims it.
    #[test]
    fn what_a_return_closed_stays_closed_for_whoever_claims_the_account() {
        let mut register = core_register();
        let declared = unclaimed(&mut register);
        let holder = register.membership(&declared).unwrap().subject.clone();
        let_in_by_invitation(&mut register, &declared, APP_A, "sub-holder");
        compromise(&mut register, &adjudicator(), holder.as_str());
        let mut ask = asked(&register, "return-one", holder.as_str());
        ask.memberships.insert(declared.clone());
        ask.wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();
        let login = core_login(&register, CORE, "sub-holder");
        let (own, sign_in) = sign_up(&mut register, "dana", login);
        let cap = session_at(&register, "sub-holder", READY).unwrap();
        let cap = register.test_confirmed_to_link(cap, READY).unwrap();
        register
            .claim_unclaimed_membership(&cap, &declared, "ceremony-001", READY)
            .unwrap();
        let row = register.binding(&sign_in).unwrap().clone();
        assert!(register.closed_by_return(&subject("dana"), &row.key));
        // The one she uses goes on, and a split can still move it to an account of her own.
        assert!(session_at(&register, "sub-holder", READY).is_ok());
        let cap = adjudicator();
        register
            .settle_binding(&cap, &sign_in, BindingTransition::Transfer, "x")
            .unwrap();
        let attach = |register: &mut IdentityRegister, cause| {
            register.attach_binding(
                &cap,
                &own,
                row.key.clone(),
                row.sign_in_route.clone(),
                row.proof_class,
                cause,
                BindingState::Active,
            )
        };
        refuses(
            attach(&mut register, BindingCause::MergeRebind),
            ReturnRefusal::OldSignIn,
        );
        attach(&mut register, BindingCause::SplitMove).unwrap();
    }

    /// Whoever holds the account that a split left open signs in there with the provider account
    /// a return was asked for with. The return is refused, and the register still loads.
    #[test]
    fn somebody_elses_new_sign_in_never_stops_the_register_from_loading() {
        let mut register = split_with_doubts(&[APP_A], |_| ());
        let kept = register
            .memberships_of(&subject("alice"))
            .find(|held| held.application == application(APP_A))
            .map(|held| held.membership_id.clone())
            .unwrap();
        register
            .transition_membership(&adjudicator(), &kept, MembershipTransition::Reactivate, "x")
            .unwrap();
        asked_for(&register, "return-one", "alias", "sub-first").wait(&mut register);
        complete(&mut register, "sub-first", READY).unwrap();
        register
            .join_application(
                &provisioner(),
                &subject("alias"),
                &application(APP_A),
                CreationRoute::DirectSignup,
            )
            .unwrap();
        compromise(&mut register, &adjudicator(), "alias");
        asked(&register, "return-two", "alias").wait(&mut register);
        let_in_by_invitation(&mut register, &kept, APP_A, NEW);
        let mut register = rows_roundtrip(&register);
        refuses(
            complete(&mut register, NEW, READY),
            ReturnRefusal::OldSignIn,
        );
    }

    /// While alias' product account was alice's by mistake, alice signed in to it with a provider
    /// account of her own, returned here. Then the split, with the account `ambiguous` or by name.
    fn added_by_mistake(ambiguous: bool) -> (RegisterHarness, BindingKey) {
        let mut register = core_register();
        for who in ["alice", "alias"] {
            let login = core_login(&register, CORE, &format!("sub-{who}"));
            sign_up(&mut register, who, login);
        }
        joined(&mut register, "alias", APP_A);
        revoke_those_of_alias(&mut register);
        let mut split = merge_alias(&mut register, &[CORE, APP_A]);
        let kept = product_of(&register, "alice");
        register
            .transition_membership(&provisioner(), &kept, MembershipTransition::Activate, "x")
            .unwrap();
        let hers = let_in_by_invitation(&mut register, &kept, APP_A, "sub-alice-product");
        let hers = register.binding(&hers).unwrap().key.clone();
        if ambiguous {
            for (origin, to) in &mut split.assignments {
                if register.membership(origin).unwrap().application == application(APP_A) {
                    *to = SplitAssignment::Ambiguous;
                }
            }
        }
        register
            .split_merge_at(&adjudicator(), split, NOW, None, &BTreeMap::new())
            .unwrap();
        (register, hers)
    }

    fn joins_product(register: &mut RegisterHarness, who: &str) {
        register
            .join_application(
                &provisioner(),
                &subject(who),
                &application(APP_A),
                CreationRoute::DirectSignup,
            )
            .unwrap();
    }

    /// The split said whose the account is, so alias' return leaves alone what alice added.
    #[test]
    fn a_return_after_a_split_by_name_leaves_what_the_other_person_added() {
        for joins_first in [false, true] {
            let (mut register, hers) = added_by_mistake(false);
            if joins_first {
                joins_product(&mut register, "alice");
            }
            asked(&register, "return-one", "alias").wait(&mut register);
            complete(&mut register, NEW, READY).unwrap();
            if !joins_first {
                joins_product(&mut register, "alice");
            }
            let register = rows_roundtrip(&register);
            assert!(!register.closed_by_return(&subject("alice"), &hers));
            let old = core_login(&register, CORE, "sub-alias").principal;
            assert!(
                register.closed_by_return(&subject("alias"), &BindingKey::ExternalPrincipal(old))
            );
        }
    }

    /// The split left open whose the account is, so a return of either person closes what alice
    /// added. Another merge into that account says nothing about it, even undone by name.
    #[test]
    fn a_return_after_an_ambiguous_split_closes_what_the_other_person_added() {
        for (returning, merged_later) in [("alice", false), ("alias", false), ("alias", true)] {
            let (mut register, hers) = added_by_mistake(true);
            if merged_later {
                merge_carol_and_split_by_name(&mut register);
            }
            if returning == "alias" {
                // Only a person in control has a new account there.
                asked_for(&register, "return-first", "alias", "sub-first").wait(&mut register);
                complete(&mut register, "sub-first", READY).unwrap();
                joins_product(&mut register, "alias");
            }
            compromise(&mut register, &adjudicator(), returning);
            asked(&register, "return-one", returning).wait(&mut register);
            complete(&mut register, NEW, READY).unwrap();
            let register = rows_roundtrip(&register);
            assert!(
                register.closed_by_return(&subject(returning), &hers),
                "{returning}, merged later: {merged_later}"
            );
        }
    }

    /// Carol's product account goes into the one alice holds, and comes back by name.
    fn merge_carol_and_split_by_name(register: &mut RegisterHarness) {
        let kept = product_of(register, "alice");
        let login = core_login(register, CORE, "sub-carol");
        sign_up(register, "carol", login);
        joins_product(register, "carol");
        register
            .open_resolution_case(
                &adjudicator(),
                &subject("carol"),
                case("case-carol"),
                DuplicateRiskDecision::SuspectedDuplicate,
                "x",
            )
            .unwrap();
        let merged = register
            .merge_persons(
                &adjudicator(),
                MergeAuthorization {
                    case: case("case-carol"),
                    continuing: subject("alice"),
                    duplicate: subject("carol"),
                    rebind: BTreeSet::new(),
                },
            )
            .unwrap();
        assert!(merged.memberships.iter().any(|row| matches!(&row.outcome,
            MergeMembershipOutcome::SupersededIntoExisting { continuing_membership }
                if continuing_membership == &kept)));
        let assignments = merged
            .memberships
            .into_iter()
            .map(|row| {
                let subject = row.origin_subject;
                let to = match row.outcome {
                    MergeMembershipOutcome::RemainedCurrent => {
                        SplitAssignment::RemainsWith { subject }
                    }
                    _ => SplitAssignment::AssignTo { subject },
                };
                (row.origin_membership, to)
            })
            .collect();
        register
            .split_merge_at(
                &adjudicator(),
                SplitAuthorization {
                    case: case("case-carol-split"),
                    merge_case: case("case-carol"),
                    assignments,
                },
                NOW,
                None,
                &BTreeMap::new(),
            )
            .unwrap();
    }

    fn product_of(register: &IdentityRegister, who: &str) -> MembershipId {
        register
            .pair_reserving_membership(&subject(who), &application(APP_A))
            .unwrap()
            .membership_id
            .clone()
    }

    /// The merge moved one sign-in of alias' account and left a quarantined one behind, and the
    /// split gave the account back by name. The one left behind never opened alice's account, so
    /// it counts for alias alone.
    #[test]
    fn a_sign_in_that_a_merge_left_behind_counts_only_for_the_person_it_was_given_back_to() {
        let mut key = None;
        let register = split_with_doubts(&[], |register| {
            let account = register
                .pair_reserving_membership(&subject("alias"), &application(CORE))
                .unwrap()
                .membership_id
                .clone();
            let left_behind = let_in_by_invitation(register, &account, CORE, "sub-alias-app");
            key = Some(register.binding(&left_behind).unwrap().key.clone());
            register
                .transition_binding(
                    &approver(),
                    &left_behind,
                    BindingTransition::Quarantine,
                    "x",
                )
                .unwrap();
        });
        let key = key.unwrap();
        for (who, counts) in [("alice", false), ("alias", true)] {
            let mut register = register.clone();
            if who == "alice" {
                compromise(&mut register, &adjudicator(), who);
            }
            let ask = asked(&register, "return-one", who);
            if counts {
                assert_eq!(
                    ask.approve_as(&mut register, &approver(), NOW),
                    Err(IdentityError::RecoveryAdjudicatorConflict)
                );
                ask.approve_as(&mut register, &fourth_adjudicator(), NOW)
                    .unwrap();
            } else {
                ask.approve_as(&mut register, &approver(), NOW).unwrap();
            }
            register
                .tell_of_return(&adjudicator(), &ask.subject, &ask.id, TOLD)
                .unwrap();
            complete(&mut register, NEW, READY).unwrap();
            assert_eq!(
                register.closed_by_return(&subject(who), &key),
                counts,
                "{who}"
            );
        }
    }

    /// A return closes nothing that still signs somebody else in.
    #[test]
    fn a_return_after_a_split_leaves_the_sign_in_of_somebody_else() {
        let mut register = after_an_ambiguous_split(revoke_those_of_alias);
        let login = core_login(&register, CORE, "sub-alias");
        sign_up(&mut register, "newcomer", login);
        compromise(&mut register, &adjudicator(), "alice");
        asked(&register, "return-one", "alice").wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();
        let theirs =
            BindingKey::ExternalPrincipal(core_login(&register, CORE, "sub-alias").principal);
        assert!(!register.closed_by_return(&subject("alice"), &theirs));
        assert!(session_at(&register, "sub-alias", READY).is_ok());
    }

    #[test]
    fn a_return_id_is_used_up_for_good() {
        // By a compromise that ended the return, and by its completion.
        let mut register = compromised().register;
        let ask = asked(&register, "return-one", "alice");
        ask.approve(&mut register, NOW).unwrap();
        compromise(&mut register, &fourth_adjudicator(), "alice");
        let mut register = rows_roundtrip(&register);
        assert!(ask.approve(&mut register, NOW).is_err());

        let mut register = returned().register;
        compromise(&mut register, &adjudicator(), "alice");
        let again = asked_for(&register, "return-one", "alice", "sub-newer");
        assert!(again.approve(&mut register, READY).is_err());
        let again = Asked {
            id: id("return-two"),
            ..again
        };
        again.approve(&mut register, READY).unwrap();
        // And by a stop that a later one replaced.
        for (name, next) in [("return-two", "return-three"), ("return-three", "return-x")] {
            register
                .stop_return(&adjudicator(), &subject("alice"), &id(name), "stop", READY)
                .unwrap();
            let next = Asked {
                id: id(next),
                overrules: Some(id(name)),
                ..again.clone()
            };
            next.approve(&mut register, READY).unwrap();
        }
        register
            .stop_return(
                &adjudicator(),
                &subject("alice"),
                &id("return-x"),
                "x",
                READY,
            )
            .unwrap();
        for used in ["return-one", "return-two", "return-three", "return-x"] {
            let reused = Asked {
                id: id(used),
                overrules: Some(id("return-x")),
                ..again.clone()
            };
            assert!(reused.approve(&mut register, READY).is_err(), "{used}");
        }
    }

    fn fourth_adjudicator() -> RoleCapability {
        RoleCapability::of_approved_return(ActorRef::new("adjudicator-fourth").unwrap())
    }

    #[test]
    fn restore_refuses_a_held_person_or_a_request_no_command_leaves() {
        let mut register = compromised().register;
        asked(&register, "return-one", "alice").wait(&mut register);
        let old = commitment(&register, "sub-alice").as_str().to_owned();
        assert!(
            restore_forged(&register, |snapshot| {
                let attempts = snapshot["recovery_attempts"].as_object_mut().unwrap();
                attempts.remove("alice").unwrap();
            })
            .is_err(),
            "held without an attempt"
        );
        assert!(
            restore_forged(&register, |snapshot| {
                snapshot["recovery_attempts"]["alice"]["basis"]["request"] = serde_json::json!(old);
            })
            .is_err(),
            "a request that names an old sign-in"
        );
    }

    #[test]
    fn one_adjudicator_restores_no_sign_in_of_a_person_who_is_compromised_or_held() {
        let Alice {
            mut register,
            account,
            ..
        } = compromised();
        let own = register
            .provider_bindings_of(&account)
            .next()
            .unwrap()
            .binding_id
            .clone();
        let restore = |register: &mut IdentityRegister| {
            register.transition_binding(&other_adjudicator(), &own, BindingTransition::Restore, "x")
        };
        assert!(matches!(
            restore(&mut register),
            Err(IdentityError::ControlNotCurrent { .. })
        ));
        asked(&register, "return-one", "alice")
            .approve(&mut register, NOW)
            .unwrap();
        assert!(matches!(
            restore(&mut register),
            Err(IdentityError::ControlNotCurrent { .. })
        ));
    }

    #[test]
    fn completing_with_an_account_somebody_else_uses_names_no_provider_account() {
        let mut register = compromised().register;
        asked(&register, "return-one", "alice").wait(&mut register);
        let login = core_login(&register, CORE, NEW);
        sign_up(&mut register, "mallory", login);
        let error = complete(&mut register, NEW, READY).unwrap_err();
        assert!(matches!(error, IdentityError::ReturnRefused { .. }));
    }

    #[test]
    fn an_invitation_answers_an_old_sign_in_like_any_other_refusal() {
        let mut register = returned().register;
        let elsewhere = application("app-three");
        register
            .register_application(&registry(), elsewhere.clone(), tenant_one())
            .unwrap();
        with_route(&mut register, "app-three");
        let (membership, _) = register
            .join_existing("alice", "app-three", "user-three")
            .unwrap();
        register
            .issue_invitation(&provisioner(), &membership, &secret(6), NOW)
            .unwrap();
        let unknown = register
            .redeem_with(&secret(7).expose_once(), "app-three", "sub-alice", NOW)
            .unwrap_err();
        let old = register
            .redeem_with(&secret(6).expose_once(), "app-three", "sub-alice", NOW)
            .unwrap_err();
        assert_eq!(old, unknown);
    }

    // How a return and the repair of an erroneous merge meet in one open leave.

    fn repair(register: &mut IdentityRegister, split: &SplitAuthorization) {
        register
            .split_merge_at(&adjudicator(), split.clone(), READY, None, &BTreeMap::new())
            .unwrap();
    }

    fn settle_listed(register: &mut IdentityRegister, split: &SplitAuthorization) {
        register
            .settle_listed_split(
                &policy(),
                &split.merge_case,
                NOW,
                &BTreeMap::new(),
                &ListedLeaves::default(),
            )
            .unwrap();
    }

    /// Leave the product with a session of `sub` there.
    fn leave_product(register: &mut IdentityRegister, sub: &str) {
        let login = || fresh_login(register, APP_A, sub);
        let cap = register.login_session_capability(login(), NOW).unwrap();
        let cap = register
            .step_up(cap, login(), StepUpAction::Leave, STEP_UP_STARTED, NOW)
            .unwrap();
        register
            .leave_application(&cap, &subject("alice"), &application(APP_A))
            .unwrap();
    }

    /// Alice, into whom the product account of alias was merged by mistake.
    fn joined_by_mistake() -> (Alice, SplitAuthorization) {
        let mut alice = alice();
        login_settled(&mut alice.register, "alias", "sub-alias");
        let split = merge_alias(&mut alice.register, &[APP_A]);
        (alice, split)
    }

    #[test]
    fn a_split_after_a_return_cancels_only_the_leave_a_stranger_began() {
        for (starter, before_split) in [
            ("sub-alias", MembershipState::Leaving),
            ("sub-alice", MembershipState::Leaving),
        ] {
            let (
                Alice {
                    mut register,
                    product,
                    ..
                },
                split,
            ) = joined_by_mistake();
            leave_product(&mut register, starter);
            compromise(&mut register, &adjudicator(), "alice");
            let mut ask = asked(&register, "return-one", "alice");
            ask.memberships.insert(product.clone());
            ask.wait(&mut register);
            complete(&mut register, NEW, READY).unwrap();
            assert_eq!(state_of(&register, &product), before_split);
            repair(&mut register, &split);
            let mut register = rows_roundtrip(&register);
            if starter == "sub-alias" {
                assert_eq!(state_of(&register, &product), MembershipState::Active);
            } else {
                // Alice's own leave stands, and she can still finish it.
                assert_eq!(state_of(&register, &product), MembershipState::Leaving);
                let cap = stepped_new(&register, StepUpAction::Leave);
                assert_eq!(
                    register
                        .decide_open_leave(&cap, &product, LeaveDecision::Finish)
                        .map(|decided| decided.state),
                    Ok(MembershipState::Terminated)
                );
            }
            // Neither brings an old sign-in back.
            for sub in ["sub-alice", "sub-alias"] {
                let login = fresh_login(&register, APP_A, sub);
                assert!(register.login_session_capability(login, NOW).is_err());
            }
            assert!(session_at(&register, NEW, READY).is_ok());
        }
    }

    #[test]
    fn a_split_settled_at_start_up_keeps_no_account_name_from_a_returned_person() {
        let (
            Alice {
                mut register,
                product,
                ..
            },
            split,
        ) = joined_by_mistake();
        let name = name_of(&register, &product);
        compromise(&mut register, &adjudicator(), "alice");
        let mut ask = asked(&register, "return-one", "alice");
        ask.memberships.insert(product);
        ask.wait(&mut register);
        // It ends a sign-in of alias on that membership, and says nothing about the name.
        settle_listed(&mut register, &split);
        complete(&mut register, NEW, READY).unwrap();
        assert_eq!(register.binding(&name).unwrap().state, BindingState::Active);
    }

    #[test]
    fn a_leave_cancelled_at_start_up_disturbs_no_open_return() {
        for overruled in [false, true] {
            for compromised in [false, true] {
                let (
                    Alice {
                        mut register,
                        account,
                        product,
                        ..
                    },
                    split,
                ) = joined_by_mistake();
                leave_product(&mut register, "sub-alias");
                if compromised {
                    compromise(&mut register, &adjudicator(), "alice");
                } else {
                    let own = alice_binding(&register, &account);
                    register.unlink_as(&own).unwrap();
                }
                let mut ask = asked(&register, "return-one", "alice");
                ask.memberships.insert(product.clone());
                if overruled {
                    ask.approve(&mut register, NOW).unwrap();
                    register
                        .stop_return(&adjudicator(), &ask.subject, &ask.id, "x", NOW)
                        .unwrap();
                    ask.id = id("return-two");
                    ask.overrules = Some(id("return-one"));
                }
                let before = register.return_ground(&ask.subject).unwrap();
                ask.wait(&mut register);
                settle_listed(&mut register, &split);
                let mut register = rows_roundtrip(&register);
                assert_ne!(state_of(&register, &product), MembershipState::Leaving);
                // Only a sign-in that neither a compromise nor two adjudicators took out can
                // object, and then there is one that works.
                let login = fresh_login(&register, APP_A, "sub-alice");
                let objects = register.login_session_capability(login, NOW);
                assert_eq!(objects.is_ok(), !overruled && !compromised);
                assert_eq!(before == ReturnGround::NoCoreSignIn, !compromised);
                // Nobody objects. What was approved comes back, as if the leave had not been.
                complete(&mut register, NEW, READY).unwrap();
                assert_eq!(state_of(&register, &product), MembershipState::Active);
                assert_whole_state_eq(&rows_roundtrip(&register), &register);
            }
        }
    }

    /// The service is stopped and started again after every step of a return, on every way
    /// through it. Whatever a command leaves has to load as it is, before the next one.
    #[test]
    fn a_return_loads_after_every_step() {
        fn loaded(register: &mut RegisterHarness, step: &str) {
            let again = load_rows(register, stored_rows(register))
                .unwrap_or_else(|error| panic!("{step}: {error}"));
            assert_whole_state_eq(&again, &register.register);
            register.register = again;
        }
        type Start = (&'static str, fn() -> RegisterHarness);
        let starts: [Start; 3] = [
            ("alice", || compromised().register),
            ("alice", || locked_out().register),
            ("alias", || separated(true)),
        ];
        let contacts = [
            ReturnContact::ApplicationRecord,
            ReturnContact::AdjudicatorRecord,
            ReturnContact::NoneOnRecord,
            ReturnContact::ContactDisputed,
        ];
        let ends = [
            "none",
            "taken",
            "stop",
            "code",
            "sign-in",
            "expiry",
            "compromise",
            "completion",
        ];
        for (who, start) in starts {
            for contact in contacts {
                for notice in [0, 1, 2] {
                    for end in ends {
                        let mut register = start();
                        let way = format!("{who} {contact:?} {notice} {end}");
                        let step = |step: &str| format!("{way}: {step}");
                        let mut ask = asked(&register, "return-one", who);
                        ask.contact = contact;
                        ask.approve(&mut register, NOW).unwrap();
                        loaded(&mut register, &step("approved"));
                        for cap in [adjudicator(), approver()].iter().take(notice) {
                            register
                                .make_return_notice(cap, &ask.subject, &ask.id, NOW)
                                .unwrap();
                            loaded(&mut register, &step("notice made"));
                        }
                        let told = register.record_return_notice(
                            &adjudicator(),
                            &ask.subject,
                            &ask.id,
                            NOW,
                        );
                        assert_eq!(told.is_ok(), notice > 0 && !contact.is_missing(), "{way}");
                        loaded(&mut register, &step("told"));
                        let ready = NOW + RETURN_WAIT_SECONDS;
                        match end {
                            "taken" => {
                                let sign_in = register
                                    .memberships_of(&ask.subject)
                                    .flat_map(|held| {
                                        register.provider_bindings_of(&held.membership_id)
                                    })
                                    .find(|row| row.state == BindingState::Active)
                                    .map(|row| row.binding_id.clone());
                                let Some(sign_in) = sign_in else { continue };
                                register
                                    .transition_binding(
                                        &adjudicator(),
                                        &sign_in,
                                        BindingTransition::Revoke,
                                        "x",
                                    )
                                    .unwrap();
                            }
                            "stop" => register
                                .stop_return(&adjudicator(), &ask.subject, &ask.id, "x", NOW)
                                .unwrap(),
                            "code" => register
                                .object_to_return(test_bootstrap(), &ask.id, NOW)
                                .unwrap(),
                            "sign-in" => {
                                let Ok(cap) = app_session_at(&register, NOW) else {
                                    continue;
                                };
                                register.contest_recovery(&cap, NOW).unwrap();
                            }
                            "expiry" => {
                                let expired = register.stop_return(
                                    &adjudicator(),
                                    &ask.subject,
                                    &ask.id,
                                    RETURN_EXPIRED,
                                    ready + RETURN_USE_SECONDS,
                                );
                                let waited = notice > 0 || contact.is_missing();
                                assert_eq!(expired.is_ok(), waited, "{way}");
                            }
                            "compromise" => {
                                compromise(&mut register, &fourth_adjudicator(), who);
                            }
                            "completion" => {
                                let done = complete(&mut register, NEW, ready);
                                let waited = notice > 0 || contact.is_missing();
                                assert_eq!(done.is_ok(), waited, "{way}");
                            }
                            _ => {}
                        }
                        loaded(&mut register, &step("end"));
                    }
                }
            }
        }
    }

    #[test]
    fn whoever_has_the_objection_code_stops_the_return_of_a_compromised_person() {
        for (now, told) in [
            (NOW + 60, false),
            (READY - 1, true),
            (READY, true),
            (OVER, true),
        ] {
            let mut register = compromised().register;
            let before = register.register.clone();
            let ask = asked(&register, "return-one", "alice");
            refuses(
                register.object_to_return(test_bootstrap(), &ask.id, now),
                ReturnRefusal::NotOpen,
            );
            ask.approve(&mut register, NOW).unwrap();
            if told {
                register
                    .tell_of_return(&adjudicator(), &ask.subject, &ask.id, TOLD)
                    .unwrap();
            }
            // No sign-in of hers works, so she has no other way to object.
            assert!(session_at(&register, "sub-alice", now).is_err());
            refuses(
                register.object_to_return(test_bootstrap(), &id("return-two"), now),
                ReturnRefusal::NotOpen,
            );
            register
                .object_to_return(test_bootstrap(), &ask.id, now)
                .unwrap();
            assert_eq!(control(&register, "alice"), ControlState::Compromised);
            assert_eq!(state_at(&register, now), ReturnState::Stopped);
            assert_eq!(register.bindings, before.bindings);
            assert_eq!(register.memberships, before.memberships);
            assert_eq!(register.passkeys, before.passkeys);
            assert_eq!(register.recovery_codes, before.recovery_codes);
            assert!(session_at(&register, "sub-alice", now).is_err());
            refuses(complete(&mut register, NEW, READY), ReturnRefusal::NotOpen);
            refuses(
                register.object_to_return(test_bootstrap(), &ask.id, now),
                ReturnRefusal::NotOpen,
            );
            let mut again = asked(&register, "return-two", "alice");
            refuses(again.approve(&mut register, now), ReturnRefusal::Cooldown);
            again.overrules = Some(ask.id.clone());
            again.approve(&mut register, now).unwrap();
            // The code of the stopped one stops nothing else.
            refuses(
                register.object_to_return(test_bootstrap(), &ask.id, now),
                ReturnRefusal::NotOpen,
            );
            assert_whole_state_eq(&rows_roundtrip(&register), &register);
        }
    }

    #[test]
    fn an_older_copy_closes_the_access_that_a_return_or_a_compromise_closed() {
        for completed in [false, true] {
            for open in [false, true] {
                let Alice {
                    mut register,
                    codes,
                    product,
                    ..
                } = locked_out();
                let ask = asked(&register, "return-one", "alice");
                if open {
                    ask.wait(&mut register);
                }
                let mut older = rows_roundtrip(&register);
                if completed {
                    if !open {
                        ask.wait(&mut register);
                    }
                    complete(&mut register, NEW, READY).unwrap();
                } else {
                    compromise(&mut register, &adjudicator(), "alice");
                }
                let closed = register.all_closed();
                assert_eq!(closed.len(), 1);
                // One for the compromise that locked her out, which the older copy has too.
                let known = older.person(&subject("alice")).unwrap().closures().clone();
                let new: Vec<_> = closed[0]
                    .closures
                    .iter()
                    .filter(|(id, _)| !known.contains_key(*id))
                    .collect();
                assert_eq!(new.len(), 1);
                assert_eq!(new[0].1.for_good, completed);
                assert!(
                    !register
                        .close_listed_access(&policy(), &closed[0], &BTreeSet::new(), READY)
                        .unwrap()
                );
                for cap in [adjudicator(), provisioner(), controller()] {
                    assert!(
                        older
                            .close_listed_access(&cap, &closed[0], &BTreeSet::new(), READY)
                            .is_err()
                    );
                }

                assert!(
                    older
                        .close_listed_access(&policy(), &closed[0], &BTreeSet::new(), READY)
                        .unwrap()
                );
                let mut older = rows_roundtrip(&older);
                assert!(
                    !older
                        .close_listed_access(&policy(), &closed[0], &BTreeSet::new(), READY)
                        .unwrap()
                );
                assert!(older.open_return(&subject("alice")).is_none());
                assert!(app_session_at(&older, READY).is_err());
                refuses(complete(&mut older, NEW, READY), ReturnRefusal::NotOpen);
                assert_eq!(older.has_passkeys(&subject("alice"), READY), !completed);
                assert_eq!(
                    older.begin_recovery_with_code(&codes[0], READY).is_ok(),
                    !completed
                );
                if !completed {
                    continue;
                }
                // Two adjudicators give it back. An id is used only once.
                assert_eq!(state_of(&older, &product), MembershipState::Suspended);
                let ask = asked(&older, "return-three", "alice");
                ask.approve(&mut older, READY).unwrap();
                older
                    .tell_of_return(&approver(), &ask.subject, &ask.id, READY)
                    .unwrap();
                complete(&mut older, NEW, READY + RETURN_WAIT_SECONDS).unwrap();
                assert_eq!(control(&older, "alice"), ControlState::Controlled);
                assert_whole_state_eq(&rows_roundtrip(&older), &older);
            }
        }
    }

    #[test]
    fn an_older_copy_closes_the_access_of_whoever_was_merged_in_before_the_return() {
        let mut register = alice().register;
        login_settled(&mut register, "alias", "sub-alias");
        let mut older = rows_roundtrip(&register);
        assert!(register.all_closed().is_empty());
        merge_alias(&mut register, &[APP_A]);
        compromise(&mut register, &adjudicator(), "alice");
        let listed: Vec<_> = register.all_closed();
        assert_eq!(listed.len(), 2);
        asked(&register, "return-one", "alice").wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();
        let closed = register.all_closed();
        assert_eq!(closed.len(), 2);
        assert!(closed.iter().all(|closed| closed.closures.len() == 2
            && closed.closures.values().any(|closure| closure.for_good)));
        // Whoever is merged in later had nothing closed by it.
        login_settled(&mut register, "bob", "sub-bob");
        assert_eq!(register.all_closed(), closed);
        for closed in &closed {
            assert!(
                older
                    .close_listed_access(&policy(), closed, &BTreeSet::new(), READY)
                    .unwrap()
            );
        }
        let login = fresh_login(&older, APP_A, "sub-alias");
        assert!(older.login_session_capability(login, NOW).is_err());
        assert_whole_state_eq(&rows_roundtrip(&older), &older);
    }

    #[test]
    fn an_older_copy_stops_a_return_that_is_over() {
        let mut register = compromised().register;
        let ask = asked(&register, "return-one", "alice");
        ask.wait(&mut register);
        assert!(register.all_returns_over().is_empty());
        let mut older = rows_roundtrip(&register);
        register
            .object_to_return(test_bootstrap(), &ask.id, READY)
            .unwrap();
        assert_eq!(register.all_returns_over(), std::slice::from_ref(&ask.id));
        assert!(
            older
                .stop_listed_return(&adjudicator(), &ask.id, READY)
                .is_err()
        );
        assert!(older.stop_listed_return(&policy(), &ask.id, READY).unwrap());
        assert!(!older.stop_listed_return(&policy(), &ask.id, READY).unwrap());
        assert!(
            !older
                .stop_listed_return(&policy(), &id("return-two"), READY)
                .unwrap()
        );
        assert_eq!(control(&older, "alice"), ControlState::Compromised);
        assert_eq!(state_at(&older, READY), ReturnState::Stopped);
        refuses(complete(&mut older, NEW, READY), ReturnRefusal::NotOpen);
        assert_whole_state_eq(&rows_roundtrip(&older), &older);
    }

    #[test]
    fn split_moving_own_sign_in_carries_passkey_removal_request_to_new_id() {
        use ratahq_passkey::{PasskeySite, UseOutcome};
        use ratahq_test_idp::passkey::SoftwarePasskey;

        // Alice starts with only APP_A (no CORE); alias has CORE (sub-alias).
        // Merging alias into Alice gives Alice alias's CORE account as a successor.
        let mut register = core_register();
        let alice_rec = direct_signup(&mut register, "alice", APP_A, "user-alice");
        let alice_mem = alice_rec.membership.unwrap();
        activate_person(&mut register, "alice", &alice_mem);
        let_in_by_invitation(&mut register, &alice_mem, APP_A, "sub-alice");
        let alias_login = core_login(&register, CORE, "sub-alias");
        let (alias_mem, _) = sign_up(&mut register, "alias", alias_login);
        let alias_id = subject("alias");
        let alice_id = subject("alice");
        let alias_binding = register
            .provider_bindings_of(&alias_mem)
            .next()
            .unwrap()
            .binding_id
            .clone();
        let merge_case = case("merge-alias-core-into-alice");
        register
            .open_resolution_case(
                &adjudicator(),
                &alias_id,
                merge_case.clone(),
                DuplicateRiskDecision::SuspectedDuplicate,
                "suspected-duplicate",
            )
            .unwrap();
        let merged = register
            .merge_persons_at(
                &adjudicator(),
                MergeAuthorization {
                    case: merge_case.clone(),
                    continuing: alice_id.clone(),
                    duplicate: alias_id.clone(),
                    rebind: BTreeSet::from([alias_binding]),
                },
                NOW,
            )
            .unwrap();
        let split = SplitAuthorization {
            case: case("split-alias-core-from-alice"),
            merge_case,
            assignments: merged
                .memberships
                .iter()
                .map(|m| {
                    let a = match m.outcome {
                        MergeMembershipOutcome::RemainedCurrent => SplitAssignment::RemainsWith {
                            subject: m.origin_subject.clone(),
                        },
                        _ => SplitAssignment::AssignTo {
                            subject: m.origin_subject.clone(),
                        },
                    };
                    (m.origin_membership.clone(), a)
                })
                .collect(),
        };

        // Alice completes a return on that CORE account (giving her own sign-in NEW on it).
        compromise(&mut register, &adjudicator(), "alice");
        let ask = asked(&register, "return-alice-core", "alice");
        ask.wait(&mut register);
        complete(&mut register, NEW, READY).unwrap();

        // Alice adds two passkeys (k1, k2) through NEW, waits 72h, and requests removal of k2.
        let mut d1 = device(1);
        let s0 = session_at(&register, NEW, READY).unwrap();
        let add1 = register
            .step_up(
                s0,
                core_login_at(&register, CORE, NEW, READY),
                StepUpAction::AddPasskey,
                READY,
                READY,
            )
            .unwrap();
        let _k1 = register
            .add_passkey_when(true, &add1, &new_passkey(&mut d1, [9; 16]), "phone", READY)
            .unwrap();
        let site = PasskeySite::new(ORIGIN).unwrap();
        let confirm_passkey = |reg: &mut IdentityRegister,
                               dev: &mut SoftwarePasskey,
                               action: StepUpAction,
                               at: u64| {
            let cap = session_at(reg, NEW, at).unwrap();
            let offered = reg.passkeys_for(&cap, action, at).unwrap();
            let (opts, pending) = site.start_use(&offered).unwrap();
            let ans = dev.get(&opts);
            let UseOutcome::Verified(used) = site.finish_use(pending, &ans, &offered).unwrap()
            else {
                panic!("not verified");
            };
            reg.step_up_with_passkey(cap, &used, action, at).unwrap()
        };
        let add2 = confirm_passkey(&mut register, &mut d1, StepUpAction::AddPasskey, READY + 10);
        let mut d2 = device(2);
        let k2 = register
            .add_passkey(&add2, &new_passkey(&mut d2, [9; 16]), "laptop", READY + 10)
            .unwrap();
        let req_at = READY + crate::passkey::NEW_PASSKEY_WAIT_SECONDS + 60;
        let rem_cap = confirm_passkey(&mut register, &mut d1, StepUpAction::RemovePasskey, req_at);
        register
            .request_passkey_removal(&rem_cap, k2, req_at)
            .unwrap();

        // Her new recovery codes were saved through NEW too.
        let cap = session_at(&register, NEW, req_at).unwrap();
        register.test_confirmed_to_link(cap, req_at).unwrap();

        // Split alias's merge: alias gets its CORE account back, and move_own_sign_ins moves
        // Alice's NEW sign-in to a fresh CORE membership with a new BindingId!
        let split_at = req_at + 60;
        register
            .split_merge_at(&adjudicator(), split, split_at, None, &BTreeMap::new())
            .unwrap();

        // After the split, the list must STILL report Alice's own request as hers, and a second
        // removal request from NEW must be refused with RemovalPending!
        let after_session = session_at(&register, NEW, split_at).unwrap();
        let keys = register.subject_passkeys(&after_session, split_at).unwrap();
        let k2_rec = keys.iter().find(|(ord, _)| *ord == k2).unwrap().1;
        assert_eq!(
            k2_rec.removal_requested_by(after_session.binding()),
            Some(true),
            "moved sign-in must still be recognized as having requested removal of k2"
        );
        let rem_again = confirm_passkey(
            &mut register,
            &mut d1,
            StepUpAction::RemovePasskey,
            split_at + 10,
        );
        assert_eq!(
            register
                .request_passkey_removal(&rem_again, k2, split_at + 10)
                .unwrap_err(),
            IdentityError::PasskeyRefused {
                refusal: crate::passkey::PasskeyRefusal::RemovalPending
            }
        );
        assert_whole_state_eq(&rows_roundtrip(&register), &register);

        // Her codes and k1 moved with her, so she can link an account. K2 confirms no link.
        let account = unclaimed(&mut register);
        let link = StepUpAction::LinkAccount;
        let at = split_at + 20;
        let cap = session_at(&register, NEW, at).unwrap();
        assert_eq!(register.passkeys_for(&cap, link, at).unwrap().len(), 1);
        let mut cap = confirm_passkey(&mut register, &mut d1, link, at);
        if let StepUpProof::Fresh(step_up) = &mut cap.step_up {
            step_up.account = membership_ordinal(&account);
        }
        register.check_ready_to_link(&cap, &account, at).unwrap();
        assert_whole_state_eq(&rows_roundtrip(&register), &register);
    }

    #[test]
    fn kept_record_of_merged_person_stays_after_return_or_finished_leave_and_restores_on_splits() {
        use ratahq_passkey::{PasskeySite, UseOutcome};
        use ratahq_test_idp::passkey::SoftwarePasskey;

        for finish_leave in [false, true] {
            let mut register = core_register();
            // Alice has CORE + passkey k1, plus Carol merged into Alice (Carol removes k1) and
            // Bob merged into Alice (Bob adds a temporary key then splits so Alice ends up with
            // 0 live keys and 1 kept expired record k1).
            let l_alice = core_login(&register, CORE, "sub-alice");
            let (alice_core, _) = sign_up(&mut register, "alice", l_alice);
            let l_carol = core_login(&register, CORE, "sub-carol");
            let (carol_core, _) = sign_up(&mut register, "carol", l_carol);
            let l_bob = core_login(&register, CORE, "sub-bob");
            let (bob_core, _) = sign_up(&mut register, "bob", l_bob);
            let l_dave = core_login(&register, CORE, "sub-dave");
            let (dave_core, _) = sign_up(&mut register, "dave", l_dave);
            let _ = alice_core;

            let merge_one = |reg: &mut RegisterHarness,
                             continuing: &str,
                             duplicate: &str,
                             mem: &MembershipId,
                             case_name: &str,
                             at: u64| {
                let rebind: BTreeSet<_> = reg
                    .provider_bindings_of(mem)
                    .map(|b| b.binding_id.clone())
                    .collect();
                let mc = case(case_name);
                reg.open_resolution_case(
                    &adjudicator(),
                    &subject(duplicate),
                    mc.clone(),
                    DuplicateRiskDecision::SuspectedDuplicate,
                    "suspected-duplicate",
                )
                .unwrap();
                let rec = reg
                    .merge_persons_at(
                        &adjudicator(),
                        MergeAuthorization {
                            case: mc.clone(),
                            continuing: subject(continuing),
                            duplicate: subject(duplicate),
                            rebind,
                        },
                        at,
                    )
                    .unwrap();
                SplitAuthorization {
                    case: case(&format!("split-{case_name}")),
                    merge_case: mc,
                    assignments: rec
                        .memberships
                        .iter()
                        .map(|m| {
                            let a = match m.outcome {
                                MergeMembershipOutcome::RemainedCurrent => {
                                    SplitAssignment::RemainsWith {
                                        subject: m.origin_subject.clone(),
                                    }
                                }
                                _ => SplitAssignment::AssignTo {
                                    subject: m.origin_subject.clone(),
                                },
                            };
                            (m.origin_membership.clone(), a)
                        })
                        .collect(),
                }
            };

            let split_carol = merge_one(
                &mut register,
                "alice",
                "carol",
                &carol_core,
                "m-carol-alice",
                NOW,
            );
            let split_bob = merge_one(&mut register, "alice", "bob", &bob_core, "m-bob-alice", NOW);

            // Bob adds temporary key, Alice adds k1, Carol removes k1, k1 expires, Bob splits.
            let mut now = NOW + 100;
            let bob_s = session_at(&register, "sub-bob", now).unwrap();
            let bob_add = register
                .step_up(
                    bob_s,
                    core_login_at(&register, CORE, "sub-bob", now),
                    StepUpAction::AddPasskey,
                    now,
                    now,
                )
                .unwrap();
            let mut d_bob = device(1);
            register
                .add_passkey_when(
                    true,
                    &bob_add,
                    &new_passkey(&mut d_bob, [8; 16]),
                    "bob",
                    now,
                )
                .unwrap();
            let site = PasskeySite::new(ORIGIN).unwrap();
            let confirm_key = |reg: &mut IdentityRegister,
                               sub: &str,
                               dev: &mut SoftwarePasskey,
                               action: StepUpAction,
                               at: u64| {
                let cap = session_at(reg, sub, at).unwrap();
                let offered = reg.passkeys_for(&cap, action, at).unwrap();
                let (opts, pending) = site.start_use(&offered).unwrap();
                let ans = dev.get(&opts);
                let UseOutcome::Verified(used) = site.finish_use(pending, &ans, &offered).unwrap()
                else {
                    panic!("not verified");
                };
                reg.step_up_with_passkey(cap, &used, action, at).unwrap()
            };
            let alice_add = confirm_key(
                &mut register,
                "sub-alice",
                &mut d_bob,
                StepUpAction::AddPasskey,
                now + 10,
            );
            let mut d_alice = device(2);
            let k1 = register
                .add_passkey(
                    &alice_add,
                    &new_passkey(&mut d_alice, [8; 16]),
                    "alice-k1",
                    now + 10,
                )
                .unwrap();
            now += crate::passkey::NEW_PASSKEY_WAIT_SECONDS + 100;
            let carol_rem = confirm_key(
                &mut register,
                "sub-carol",
                &mut d_bob,
                StepUpAction::RemovePasskey,
                now,
            );
            let r1 = register
                .request_passkey_removal(&carol_rem, k1, now)
                .unwrap();
            now = r1.effective_at + 60;
            register
                .split_merge_at(&adjudicator(), split_bob, now, None, &BTreeMap::new())
                .unwrap();
            assert_eq!(
                register
                    .passkeys
                    .get(&subject("alice"))
                    .unwrap()
                    .passkeys
                    .len(),
                1
            );
            assert!(!register.has_usable_passkeys(&subject("alice"), now));

            // Alice (with only kept record k1) is merged into Dave.
            let alice_mems: Vec<MembershipId> = register
                .memberships_of(&subject("alice"))
                .map(|m| m.membership_id.clone())
                .collect();
            let rebind_alice: BTreeSet<_> = alice_mems
                .iter()
                .flat_map(|m| register.provider_bindings_of(m))
                .map(|b| b.binding_id.clone())
                .collect();
            let mc_dave = case("m-alice-dave");
            register
                .open_resolution_case(
                    &adjudicator(),
                    &subject("alice"),
                    mc_dave.clone(),
                    DuplicateRiskDecision::SuspectedDuplicate,
                    "suspected-duplicate",
                )
                .unwrap();
            let rec_dave = register
                .merge_persons_at(
                    &adjudicator(),
                    MergeAuthorization {
                        case: mc_dave.clone(),
                        continuing: subject("dave"),
                        duplicate: subject("alice"),
                        rebind: rebind_alice,
                    },
                    now,
                )
                .unwrap();
            let split_dave = SplitAuthorization {
                case: case("split-m-alice-dave"),
                merge_case: mc_dave,
                assignments: rec_dave
                    .memberships
                    .iter()
                    .map(|m| {
                        let a = match m.outcome {
                            MergeMembershipOutcome::RemainedCurrent => {
                                SplitAssignment::RemainsWith {
                                    subject: m.origin_subject.clone(),
                                }
                            }
                            _ => SplitAssignment::AssignTo {
                                subject: m.origin_subject.clone(),
                            },
                        };
                        (m.origin_membership.clone(), a)
                    })
                    .collect(),
            };

            if finish_leave {
                // Dave starts and finishes a leave on Dave's CORE account.
                let dave_s = session_at(&register, "sub-dave", now).unwrap();
                let leave_cap = register
                    .step_up(
                        dave_s,
                        core_login_at(&register, CORE, "sub-dave", now),
                        StepUpAction::Leave,
                        now,
                        now,
                    )
                    .unwrap();
                let leaving = register
                    .leave_application_at(&leave_cap, &subject("dave"), &application(CORE), now)
                    .unwrap();
                let dep_s = session_at(&register, "sub-dave", now + 10).unwrap();
                let close_cap = register
                    .step_up(
                        dep_s,
                        core_login_at(&register, CORE, "sub-dave", now + 10),
                        StepUpAction::Leave,
                        now + 10,
                        now + 10,
                    )
                    .unwrap();
                register.close_departure(&close_cap, &leaving).unwrap();
                now += 60;
            } else {
                // Dave completes an account return.
                compromise(&mut register, &adjudicator(), "dave");
                let mut ask = asked(&register, "return-dave", "dave");
                ask.request = register
                    .return_commitment(&core_login_at(&register, CORE, NEW, now), now)
                    .unwrap();
                ask.confirmed = ask.request.clone();
                ask.approve(&mut register, now).unwrap();
                let told = now + 60;
                register
                    .tell_of_return(&adjudicator(), &subject("dave"), &ask.id, told)
                    .unwrap();
                let done_at = told + crate::account_return::RETURN_WAIT_SECONDS;
                let _ = dave_core;
                complete(&mut register, NEW, done_at).unwrap();
                now = done_at + 60;
            }

            // Alice's kept record k1 MUST STAY under Alice after Dave's return or finished leave!
            assert!(
                register
                    .passkeys
                    .get(&subject("alice"))
                    .is_some_and(|s| s.passkeys.contains_key(&k1)),
                "finish_leave={finish_leave}: kept record of merged person Alice must stay"
            );
            assert_whole_state_eq(&rows_roundtrip(&register), &register);

            // Splitting Alice->Dave and Carol->Alice brings Alice's key k1 back usable!
            register
                .split_merge_at(&adjudicator(), split_dave, now, None, &BTreeMap::new())
                .unwrap();
            register
                .split_merge_at(
                    &adjudicator(),
                    split_carol,
                    now + 10,
                    None,
                    &BTreeMap::new(),
                )
                .unwrap();
            assert!(
                register.passkeys.get(&subject("alice")).unwrap().passkeys[&k1].is_live(now + 10),
                "finish_leave={finish_leave}: splitting both merges must restore Alice's key k1"
            );
            assert_whole_state_eq(&rows_roundtrip(&register), &register);
        }
    }

    #[test]
    fn depth_ignores_earlier_repaired_merge_for_both_case_id_orders() {
        use ratahq_passkey::{PasskeySite, UseOutcome};
        use ratahq_test_idp::passkey::SoftwarePasskey;

        for (inner_case_name, outer_case_name) in [("a-inner", "z-outer"), ("z-inner", "a-outer")] {
            let mut register = core_register();
            let l_alice = core_login(&register, CORE, "sub-alice");
            let (_alice_core, _) = sign_up(&mut register, "alice", l_alice);
            let l_bob = core_login(&register, CORE, "sub-bob");
            let (_bob_core, _) = sign_up(&mut register, "bob", l_bob);
            let l_carol = core_login(&register, CORE, "sub-carol");
            let (_carol_core, _) = sign_up(&mut register, "carol", l_carol);
            let l_eve = core_login(&register, CORE, "sub-eve");
            let (_eve_core, _) = sign_up(&mut register, "eve", l_eve);

            let merge_all = |reg: &mut RegisterHarness,
                             continuing: &str,
                             duplicate: &str,
                             case_name: &str,
                             at: u64| {
                let rebind: BTreeSet<_> = reg
                    .memberships_of(&subject(duplicate))
                    .flat_map(|m| reg.provider_bindings_of(&m.membership_id))
                    .filter(|b| b.state == BindingState::Active)
                    .map(|b| b.binding_id.clone())
                    .collect();
                let mc = case(case_name);
                reg.open_resolution_case(
                    &adjudicator(),
                    &subject(duplicate),
                    mc.clone(),
                    DuplicateRiskDecision::SuspectedDuplicate,
                    "suspected-duplicate",
                )
                .unwrap();
                let rec = reg
                    .merge_persons_at(
                        &adjudicator(),
                        MergeAuthorization {
                            case: mc.clone(),
                            continuing: subject(continuing),
                            duplicate: subject(duplicate),
                            rebind,
                        },
                        at,
                    )
                    .unwrap();
                SplitAuthorization {
                    case: case(&format!("split-{case_name}")),
                    merge_case: mc,
                    assignments: rec
                        .memberships
                        .iter()
                        .map(|m| {
                            let a = match m.outcome {
                                MergeMembershipOutcome::RemainedCurrent => {
                                    SplitAssignment::RemainsWith {
                                        subject: m.origin_subject.clone(),
                                    }
                                }
                                _ => SplitAssignment::AssignTo {
                                    subject: m.origin_subject.clone(),
                                },
                            };
                            (m.origin_membership.clone(), a)
                        })
                        .collect(),
                }
            };

            // Step 1: Bob is merged into Alice by mistake and split again; Bob comes back through
            // an account return so he has an active sign-in (`sub-bob-ret`) again.
            let mut now = NOW + 100;
            let split_old_bob = merge_all(&mut register, "alice", "bob", "old-bob-into-alice", now);
            now += 60;
            register
                .split_merge_at(&adjudicator(), split_old_bob, now, None, &BTreeMap::new())
                .unwrap();
            now += 60;
            let mut bob_ask = asked(&register, "return-bob", "bob");
            bob_ask.request = register
                .return_commitment(&core_login_at(&register, CORE, "sub-bob-ret", now), now)
                .unwrap();
            bob_ask.confirmed = bob_ask.request.clone();
            bob_ask.approve(&mut register, now).unwrap();
            let bob_told = now + 60;
            register
                .tell_of_return(&adjudicator(), &subject("bob"), &bob_ask.id, bob_told)
                .unwrap();
            now = bob_told + crate::account_return::RETURN_WAIT_SECONDS;
            complete(&mut register, "sub-bob-ret", now).unwrap();
            now += 60;

            // Step 2: Bob is merged into Carol by mistake (`inner_case_name`), Carol (Alice's
            // second account) is merged into Alice (`outer_case_name`), Eve is merged into Alice.
            let split_inner = merge_all(&mut register, "carol", "bob", inner_case_name, now);
            let _split_outer = merge_all(&mut register, "alice", "carol", outer_case_name, now);
            let _split_eve = merge_all(&mut register, "alice", "eve", "m-eve-alice", now);
            now += 60;

            // Step 3: Alice adds k0 herself and good key k1 through Carol. Bob removes k1 and it
            // runs out.
            let alice_s = session_at(&register, "sub-alice", now).unwrap();
            let add0 = register
                .step_up(
                    alice_s,
                    core_login_at(&register, CORE, "sub-alice", now),
                    StepUpAction::AddPasskey,
                    now,
                    now,
                )
                .unwrap();
            let mut d0 = device(1);
            let k0 = register
                .add_passkey_when(true, &add0, &new_passkey(&mut d0, [6; 16]), "k0", now)
                .unwrap();
            now += crate::passkey::NEW_PASSKEY_WAIT_SECONDS + 60;

            let site = PasskeySite::new(ORIGIN).unwrap();
            let confirm_key = |reg: &mut IdentityRegister,
                               sub: &str,
                               dev: &mut SoftwarePasskey,
                               action: StepUpAction,
                               at: u64| {
                let cap = session_at(reg, sub, at).unwrap();
                let offered = reg.passkeys_for(&cap, action, at).unwrap();
                let (opts, pending) = site.start_use(&offered).unwrap();
                let ans = dev.get(&opts);
                let UseOutcome::Verified(used) = site.finish_use(pending, &ans, &offered).unwrap()
                else {
                    panic!("not verified");
                };
                reg.step_up_with_passkey(cap, &used, action, at).unwrap()
            };

            let carol_add = confirm_key(
                &mut register,
                "sub-carol",
                &mut d0,
                StepUpAction::AddPasskey,
                now,
            );
            let mut d1 = device(2);
            let k1 = register
                .add_passkey(&carol_add, &new_passkey(&mut d1, [6; 16]), "carol-k1", now)
                .unwrap();
            now += 60;
            let bob_rem = confirm_key(
                &mut register,
                "sub-bob-ret",
                &mut d0,
                StepUpAction::RemovePasskey,
                now,
            );
            let r1 = register.request_passkey_removal(&bob_rem, k1, now).unwrap();
            now = r1.effective_at + 60;

            // Step 4: Every three days (4 rounds, through day 12), Bob adds 7 keys and Eve
            // removes them.
            let mut seed: u8 = 3;
            for _round in 0..4 {
                let mut added = Vec::new();
                for _ in 0..7 {
                    let add_cap = confirm_key(
                        &mut register,
                        "sub-bob-ret",
                        &mut d0,
                        StepUpAction::AddPasskey,
                        now,
                    );
                    let mut dev = device(seed);
                    seed += 1;
                    let ord = register
                        .add_passkey(&add_cap, &new_passkey(&mut dev, [6; 16]), "bob-junk", now)
                        .unwrap();
                    added.push(ord);
                }
                let mut last_eff = now;
                for ord in added {
                    let rem_cap = confirm_key(
                        &mut register,
                        "sub-eve",
                        &mut d0,
                        StepUpAction::RemovePasskey,
                        now,
                    );
                    let r = register
                        .request_passkey_removal(&rem_cap, ord, now)
                        .unwrap();
                    last_eff = last_eff.max(r.effective_at);
                }
                now = last_eff + 60;
            }

            // Step 5: Splitting Bob->Carol must bring Alice's good key k1 back for BOTH case-id
            // orders (`a-inner`/`z-outer` AND `z-inner`/`a-outer`)!
            register
                .split_merge_at(&adjudicator(), split_inner, now, None, &BTreeMap::new())
                .unwrap();
            let after_s = session_at(&register, "sub-alice", now).unwrap();
            let live: Vec<u64> = register
                .subject_passkeys(&after_s, now)
                .unwrap()
                .into_iter()
                .map(|(ord, _)| ord)
                .collect();
            assert_eq!(
                live,
                [k0, k1],
                "({inner_case_name}/{outer_case_name}): earlier repaired merge must not flatten depth and let Bob push out Carol's key k1"
            );
        }
    }
}
