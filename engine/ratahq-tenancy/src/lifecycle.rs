//! The application lifecycle state machine.
//!
//! One table, checked. [`check_transition`] answers a single question — may this actor move this
//! application from this state to that one, at this time, on this evidence — and
//! [`LifecycleHistory`] keeps the answers in order.
//!
//! The contract's transition table is reproduced here as executable code: `proposed -> review`,
//! `review -> active`, `active <-> restricted`, `active/restricted -> suspended`,
//! `suspended -> active/restricted`, any non-terminal `-> decommissioning`, and
//! `decommissioning -> tombstoned`. Nothing else is a transition. Two of those edges are gated:
//! `review -> active` needs recorded independent approvals, and reactivation from `suspended`
//! needs approvals *and* a caller-signalled new credential epoch, because the contract says
//! reactivation is never automatic after time elapses or payment resumes.
//!
//! # What this module does NOT establish
//!
//! - **It does not perform any of the required behavior.** The contract attaches real work to
//!   every row of its table: validating operator control before review, revoking credentials and
//!   deliveries within a declared bound on suspension, exporting authorized records and settling
//!   in-flight operations on decommission, deleting configuration and secrets on tombstone. This
//!   module checks that a transition is *permitted*. It does not check, and cannot check, that
//!   any of that work happened. A caller that runs `check_transition` and then does nothing has
//!   satisfied this module completely and the contract not at all.
//!
//! - **An approval here is a string, not an approver.** [`ApprovalReference`] names an approval
//!   record held elsewhere. This module counts distinct references; it cannot tell whether two
//!   references point at two genuinely independent humans, whether either approver was competent
//!   or unconflicted, or whether the approval was granted for *this* transition. Two references
//!   minted by one person defeat the count and this module will not notice.
//!
//! - **The credential epoch signal is a named claim, not a ledger.** [`CredentialEpochSignal`]
//!   records whether a new epoch was minted and, when it was, which epoch number the caller
//!   named. This module owns no credentials and cannot check that the named epoch exists or that
//!   the previous one was revoked. A caller that names an epoch without minting it still
//!   reactivates as far as this machine is concerned. Only the registry, which holds both the
//!   history and the ledger, can make the name true.
//!
//! - **The role is presented, not authenticated.** [`LifecycleTransition::actor_role`] is a
//!   field on a struct the caller builds. Competence is checked against the presented role; that
//!   the presenter actually holds a registry administration grant is a question for the
//!   authorization pipeline, not for this state machine.
//!
//! - **Ordering is per-history, not global.** [`LifecycleHistory`] enforces monotonic effective
//!   time within one application's chain. Two histories held in one process share no clock and
//!   no ordering, and this module reads no clock at all — every instant is caller-supplied.
//!
//! - **No record, registry, or storage is involved.** The state machine knows an
//!   [`ApplicationId`] only so a refusal can name what it refused about. Persisting a history,
//!   recovering it, or keeping it consistent with an application record is somebody else's
//!   contract.
//!
//! # Restore
//!
//! A [`LifecycleHistory`] is `Deserialize`, but never by derivation: it arrives as a
//! [`LifecycleHistoryWire`] with `deny_unknown_fields` and is replayed transition by transition
//! through the gates of [`LifecycleHistory::record`], the same ones that admitted them the first
//! time. A restored history therefore satisfies what a built one does — permitted edges,
//! continuation from the previous state, strictly increasing effective time, competence and
//! approvals — and the recorded `current` and `last_effective_at` must be the ones the replay
//! arrives at rather than whatever the bytes claimed. The declared bound is checked on the legacy
//! sealed snapshot only; authority rows carry one transition per row and have none.
//!
//! What that does NOT establish is the same thing the live path cannot establish: a named
//! [`CredentialEpochSignal::NewEpochMinted`] in a snapshot is still only a claim. Replay proves
//! a reactivation *recorded* a specific epoch number; it cannot prove that epoch exists or that
//! the previous one was revoked, because this module still holds no ledger. Only a restore that
//! holds both — the registry's — can check that claim against the epoch it names, and that is
//! where it is checked.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::domain::{
    ApplicationId, ApplicationLifecycleState, ApprovalReference, CredentialEpoch, RegistryRole,
    TransitionReason, UnixSeconds,
};
use crate::error::TenancyError;

use ApplicationLifecycleState as State;

/// Distinct approvals a reviewed transition requires.
///
/// Two, because one approver approving twice is one approver, and the contract asks for
/// *independent* approvals.
pub const INDEPENDENT_APPROVALS_REQUIRED: usize = 2;

/// Whether the caller minted a new credential epoch for this transition.
///
/// Deliberately not a `bool`: `true` at a call site says nothing, and the whole point of this
/// field is that reactivation is a decision somebody made rather than a default that fell out.
/// [`Self::NewEpochMinted`] names the epoch so a restore that also holds the credential ledger
/// can check the claim against that epoch rather than against "some active epoch exists".
/// Not `Deserialize` by derivation — accepting this off a wire would let a serialized document
/// authorize a reactivation.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case", try_from = "CredentialEpochSignalWire")]
pub enum CredentialEpochSignal {
    /// No new epoch was minted for this transition.
    NoNewEpoch,
    /// A new credential epoch was minted, and the previous one is no longer current.
    ///
    /// The number is the minted epoch, not a later one. Epoch `0` is not a mint the ledger
    /// can produce; restore refuses it.
    NewEpochMinted(CredentialEpoch),
}

impl CredentialEpochSignal {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::NoNewEpoch => "no-new-epoch",
            Self::NewEpochMinted(_) => "new-epoch-minted",
        }
    }

    pub fn is_new_epoch(self) -> bool {
        matches!(self, Self::NewEpochMinted(_))
    }

    pub fn minted_epoch(self) -> Option<CredentialEpoch> {
        match self {
            Self::NoNewEpoch => None,
            Self::NewEpochMinted(epoch) => Some(epoch),
        }
    }
}

/// The wire form of a [`CredentialEpochSignal`].
///
/// It exists so that no path into the signal is a derived `Deserialize`. The unit token
/// `"new-epoch-minted"` is the previous incomplete schema and is refused: a minted signal must
/// name the epoch. The claim that the named epoch actually exists is checked where the evidence
/// is, on [`crate::registry::ApplicationRegistry::restore_sealed`].
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum CredentialEpochSignalWire {
    NoNewEpoch,
    NewEpochMinted(CredentialEpoch),
}

impl TryFrom<CredentialEpochSignalWire> for CredentialEpochSignal {
    type Error = TenancyError;

    fn try_from(wire: CredentialEpochSignalWire) -> Result<Self, Self::Error> {
        match wire {
            CredentialEpochSignalWire::NoNewEpoch => Ok(Self::NoNewEpoch),
            CredentialEpochSignalWire::NewEpochMinted(epoch) if epoch.0 == 0 => {
                Err(TenancyError::RestoreRevalidationFailed {
                    detail: "a minted credential epoch signal must name a nonzero epoch".to_owned(),
                })
            }
            CredentialEpochSignalWire::NewEpochMinted(epoch) => Ok(Self::NewEpochMinted(epoch)),
        }
    }
}

impl std::fmt::Display for CredentialEpochSignal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_token())
    }
}

/// The approvals recorded against one transition, in the order they were presented.
///
/// Order is kept because the record is evidence and evidence is not a set; independence is
/// judged on [`RecordedApprovals::distinct_count`], which is a set question.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(try_from = "RecordedApprovalsWire")]
pub struct RecordedApprovals(Vec<ApprovalReference>);

/// The wire form of [`RecordedApprovals`]. A sequence, so there are no unknown fields to deny;
/// what restore re-establishes is the bound, through the same constructor a caller uses.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(transparent)]
pub struct RecordedApprovalsWire(pub Vec<ApprovalReference>);

impl TryFrom<RecordedApprovalsWire> for RecordedApprovals {
    type Error = TenancyError;

    fn try_from(wire: RecordedApprovalsWire) -> Result<Self, Self::Error> {
        Self::new(wire.0)
    }
}

impl RecordedApprovals {
    /// The most approvals one transition may record.
    pub const MAX: usize = 32;

    pub fn new(
        approvals: impl IntoIterator<Item = ApprovalReference>,
    ) -> Result<Self, TenancyError> {
        // Bounded while consuming, not after. Collecting first and then checking the length
        // means an enormous — or endless — iterator has already been allocated by the time the
        // bound is consulted, which is the bound failing to do its job.
        let mut recorded: Vec<ApprovalReference> = Vec::new();
        for approval in approvals {
            if recorded.len() == Self::MAX {
                return Err(TenancyError::RegistryCapacityExhausted {
                    what: "approvals on one lifecycle transition",
                    limit: Self::MAX,
                });
            }
            recorded.push(approval);
        }
        Ok(Self(recorded))
    }

    pub fn none() -> Self {
        Self(Vec::new())
    }

    pub fn as_slice(&self) -> &[ApprovalReference] {
        &self.0
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// How many *different* approvals were presented. Duplicates collapse.
    pub fn distinct_count(&self) -> usize {
        self.0.iter().collect::<BTreeSet<_>>().len()
    }
}

/// One proposed move through the lifecycle.
///
/// Never `Deserialize` by derivation: it carries an actor role and approvals, and a document that
/// could name its own authority is a document that grants it. Restore goes through
/// [`LifecycleTransitionWire`], and every transition that arrives that way is put back through
/// [`check_transition`] before it becomes one.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(try_from = "LifecycleTransitionWire")]
pub struct LifecycleTransition {
    /// Named only so a refusal can say what it refused about.
    pub application: ApplicationId,
    pub from: State,
    pub to: State,
    pub reason: TransitionReason,
    pub actor_role: RegistryRole,
    pub approvals: RecordedApprovals,
    pub credential_epoch: CredentialEpochSignal,
    pub effective_at: UnixSeconds,
}

/// The wire form of a [`LifecycleTransition`].
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LifecycleTransitionWire {
    pub application: ApplicationId,
    pub from: State,
    pub to: State,
    pub reason: TransitionReason,
    pub actor_role: RegistryRole,
    pub approvals: RecordedApprovals,
    pub credential_epoch: CredentialEpochSignal,
    pub effective_at: UnixSeconds,
}

impl TryFrom<LifecycleTransitionWire> for LifecycleTransition {
    type Error = TenancyError;

    fn try_from(wire: LifecycleTransitionWire) -> Result<Self, Self::Error> {
        let transition = Self {
            application: wire.application,
            from: wire.from,
            to: wire.to,
            reason: wire.reason,
            actor_role: wire.actor_role,
            approvals: wire.approvals,
            credential_epoch: wire.credential_epoch,
            effective_at: wire.effective_at,
        };
        check_transition(&transition)?;
        Ok(transition)
    }
}

impl LifecycleTransition {
    /// The stable name of this edge, or `None` if the pair is not a transition at all.
    pub fn name(&self) -> Option<&'static str> {
        transition_name(self.from, self.to)
    }
}

/// The contract's transition table, and the name each edge answers to in a refusal.
///
/// The names are `'static` because [`TenancyError::RoleNotCompetent`] carries a `&'static str`;
/// writing them out is what makes every permitted edge visible in one place.
pub fn transition_name(from: State, to: State) -> Option<&'static str> {
    let name = match (from, to) {
        (State::Proposed, State::InReview) => "the proposed -> review transition",
        (State::InReview, State::Active) => "the review -> active transition",
        (State::Active, State::Restricted) => "the active -> restricted transition",
        (State::Restricted, State::Active) => "the restricted -> active transition",
        (State::Active, State::Suspended) => "the active -> suspended transition",
        (State::Restricted, State::Suspended) => "the restricted -> suspended transition",
        (State::Suspended, State::Active) => "the suspended -> active transition",
        (State::Suspended, State::Restricted) => "the suspended -> restricted transition",
        (State::Proposed, State::Decommissioning) => "the proposed -> decommissioning transition",
        (State::InReview, State::Decommissioning) => "the review -> decommissioning transition",
        (State::Active, State::Decommissioning) => "the active -> decommissioning transition",
        (State::Restricted, State::Decommissioning) => {
            "the restricted -> decommissioning transition"
        }
        (State::Suspended, State::Decommissioning) => "the suspended -> decommissioning transition",
        (State::Decommissioning, State::Tombstoned) => {
            "the decommissioning -> tombstoned transition"
        }
        _ => return None,
    };
    Some(name)
}

/// Whether this edge is a reactivation out of suspension: the one edge that must mint a new
/// credential epoch.
pub(crate) fn is_reactivation(from: State, to: State) -> bool {
    from == State::Suspended && matches!(to, State::Active | State::Restricted)
}

/// Whether this edge needs recorded independent approvals.
fn requires_approvals(from: State, to: State) -> bool {
    (from == State::InReview && to == State::Active) || is_reactivation(from, to)
}

/// Check one proposed transition against the contract's table and gates.
///
/// Refusal order is deliberate: a tombstone is answered before anything else is examined,
/// because after a tombstone there is nothing left to examine.
pub fn check_transition(transition: &LifecycleTransition) -> Result<(), TenancyError> {
    if transition.from.is_terminal() {
        return Err(TenancyError::TerminalStateImmutable {
            application: transition.application.clone(),
        });
    }

    let Some(action) = transition_name(transition.from, transition.to) else {
        return Err(TenancyError::TransitionNotPermitted {
            from: transition.from,
            to: transition.to,
        });
    };

    if !transition.actor_role.may_administer_registry() {
        return Err(TenancyError::RoleNotCompetent {
            action,
            presented: transition.actor_role,
        });
    }

    if requires_approvals(transition.from, transition.to) {
        let distinct = transition.approvals.distinct_count();
        if distinct < INDEPENDENT_APPROVALS_REQUIRED {
            return Err(TenancyError::TransitionRequiresApprovals {
                from: transition.from,
                to: transition.to,
                required: INDEPENDENT_APPROVALS_REQUIRED,
                presented: distinct,
            });
        }
    }

    if is_reactivation(transition.from, transition.to)
        && !transition.credential_epoch.is_new_epoch()
    {
        return Err(TenancyError::ReactivationRequiresNewCredentialEpoch {
            application: transition.application.clone(),
        });
    }

    if transition.credential_epoch.minted_epoch() == Some(CredentialEpoch(0)) {
        return Err(TenancyError::RecordMalformed {
            field: "credential_epoch",
            reason: "a minted credential epoch signal must name a nonzero epoch".to_owned(),
        });
    }

    Ok(())
}

/// One application's transitions, in order.
///
/// The history begins at `proposed` — the state an application is in before anything has
/// happened to it — and admits a transition only if it is permitted, continues from the current
/// state, and takes effect strictly after the one before it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(try_from = "LifecycleHistoryWire")]
pub struct LifecycleHistory {
    application: ApplicationId,
    current: State,
    last_effective_at: Option<UnixSeconds>,
    transitions: Vec<LifecycleTransition>,
}

/// The wire form of a [`LifecycleHistory`].
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LifecycleHistoryWire {
    pub application: ApplicationId,
    pub current: State,
    pub last_effective_at: Option<UnixSeconds>,
    pub transitions: Vec<LifecycleTransition>,
}

impl TryFrom<LifecycleHistoryWire> for LifecycleHistory {
    type Error = TenancyError;

    /// The legacy sealed snapshot's path: the declared bound, then `LifecycleHistory::replay`.
    fn try_from(wire: LifecycleHistoryWire) -> Result<Self, Self::Error> {
        if wire.transitions.len() > LifecycleHistory::MAX_TRANSITIONS {
            return Err(revalidation(format!(
                "the lifecycle history of {} holds {} transitions, beyond the bound of {}",
                wire.application,
                wire.transitions.len(),
                LifecycleHistory::MAX_TRANSITIONS
            )));
        }
        Self::replay(wire)
    }
}

impl LifecycleHistory {
    /// Re-establish a history by replaying it. The one validation path for both the legacy
    /// sealed snapshot and the row loader; the declared bound is the legacy path's alone.
    ///
    /// The replay is the check. Every transition goes back through the gates of
    /// [`LifecycleHistory::record`] from a fresh `proposed` history, so a restored chain
    /// continues from the previous state at every step, has strictly increasing effective
    /// times, and names this application throughout. Only then are the recorded `current` and
    /// `last_effective_at` compared against what the replay actually arrived at: a snapshot does
    /// not get to declare its own current state.
    pub(crate) fn replay(wire: LifecycleHistoryWire) -> Result<Self, TenancyError> {
        let LifecycleHistoryWire {
            application,
            current,
            last_effective_at,
            transitions,
        } = wire;

        let mut history = Self::new(application.clone());
        for transition in transitions {
            if transition.application != application {
                return Err(revalidation(format!(
                    "the lifecycle history of {application} holds a transition naming {}",
                    transition.application
                )));
            }
            let from = transition.from;
            let to = transition.to;
            let at = transition.effective_at;
            history.admit(transition).map_err(|error| {
                revalidation(format!(
                    "the lifecycle history of {application} cannot replay {from} -> {to} at {at}: \
                     {error}"
                ))
            })?;
        }

        if history.current != current {
            return Err(revalidation(format!(
                "the lifecycle history of {application} records {current} as its current state, \
                 but its transitions arrive at {}",
                history.current
            )));
        }
        if history.last_effective_at != last_effective_at {
            return Err(revalidation(format!(
                "the lifecycle history of {application} records a last effective time its \
                 transitions do not arrive at"
            )));
        }
        Ok(history)
    }
    /// The most transitions one application's history may hold.
    pub const MAX_TRANSITIONS: usize = 1024;

    pub fn new(application: ApplicationId) -> Self {
        Self {
            application,
            current: State::Proposed,
            last_effective_at: None,
            transitions: Vec::new(),
        }
    }

    pub fn application(&self) -> &ApplicationId {
        &self.application
    }

    pub fn current_state(&self) -> State {
        self.current
    }

    pub fn last_effective_at(&self) -> Option<UnixSeconds> {
        self.last_effective_at
    }

    pub fn transitions(&self) -> &[LifecycleTransition] {
        &self.transitions
    }

    /// Admit one transition, or refuse and leave the history untouched.
    /// Every gate [`Self::record`] applies, with nothing mutated.
    ///
    /// Split out so a caller that must mutate something else first — minting a credential
    /// epoch, say — can prove the transition will be accepted *before* it does. Recording is
    /// then the only fallible step left, and a refusal cannot leave the other mutation behind.
    /// `record` still re-applies every one of these: this is a pre-check, not a substitute.
    pub fn check(&self, transition: &LifecycleTransition) -> Result<(), TenancyError> {
        self.check_bound()?;
        self.check_continuation(transition)
    }

    fn check_bound(&self) -> Result<(), TenancyError> {
        if self.transitions.len() >= Self::MAX_TRANSITIONS {
            return Err(TenancyError::RegistryCapacityExhausted {
                what: "lifecycle transitions in one application history",
                limit: Self::MAX_TRANSITIONS,
            });
        }
        Ok(())
    }

    fn check_continuation(&self, transition: &LifecycleTransition) -> Result<(), TenancyError> {
        if transition.application != self.application {
            return Err(TenancyError::LifecycleTransitionApplicationMismatch {
                history: self.application.clone(),
                presented: transition.application.clone(),
            });
        }

        if transition.from != self.current {
            // The requested edge may be a real one, but not from where this application is.
            return Err(TenancyError::TransitionNotPermitted {
                from: self.current,
                to: transition.to,
            });
        }

        check_transition(transition)?;

        if let Some(previous) = self.last_effective_at
            && transition.effective_at <= previous
        {
            return Err(TenancyError::EffectiveTimeNotMonotonic {
                previous,
                presented: transition.effective_at,
            });
        }

        Ok(())
    }

    pub fn record(&mut self, transition: LifecycleTransition) -> Result<(), TenancyError> {
        self.check_bound()?;
        self.admit(transition)
    }

    /// Every gate of [`Self::record`] except the declared bound.
    fn admit(&mut self, transition: LifecycleTransition) -> Result<(), TenancyError> {
        self.check_continuation(&transition)?;
        self.current = transition.to;
        self.last_effective_at = Some(transition.effective_at);
        self.transitions.push(transition);
        Ok(())
    }

    /// Lets a test build a history beyond the declared bound, to show the row path has none.
    #[cfg(test)]
    pub(crate) fn record_beyond_the_bound(
        &mut self,
        transition: LifecycleTransition,
    ) -> Result<(), TenancyError> {
        self.admit(transition)
    }
}

fn revalidation(detail: String) -> TenancyError {
    TenancyError::RestoreRevalidationFailed { detail }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use pretty_assertions::assert_eq;

    const EVERY_STATE: [State; 7] = [
        State::Proposed,
        State::InReview,
        State::Active,
        State::Restricted,
        State::Suspended,
        State::Decommissioning,
        State::Tombstoned,
    ];

    const EVERY_PERMITTED_EDGE: [(State, State); 14] = [
        (State::Proposed, State::InReview),
        (State::InReview, State::Active),
        (State::Active, State::Restricted),
        (State::Restricted, State::Active),
        (State::Active, State::Suspended),
        (State::Restricted, State::Suspended),
        (State::Suspended, State::Active),
        (State::Suspended, State::Restricted),
        (State::Proposed, State::Decommissioning),
        (State::InReview, State::Decommissioning),
        (State::Active, State::Decommissioning),
        (State::Restricted, State::Decommissioning),
        (State::Suspended, State::Decommissioning),
        (State::Decommissioning, State::Tombstoned),
    ];

    fn application() -> ApplicationId {
        ApplicationId::new("app-under-test").unwrap()
    }

    fn approval(name: &str) -> ApprovalReference {
        ApprovalReference::new(name).unwrap()
    }

    fn two_distinct_approvals() -> RecordedApprovals {
        RecordedApprovals::new([approval("approval-a"), approval("approval-b")]).unwrap()
    }

    /// A transition that satisfies every gate, so that each test can spoil exactly one thing.
    fn well_formed(from: State, to: State, at: u64) -> LifecycleTransition {
        LifecycleTransition {
            application: application(),
            from,
            to,
            reason: TransitionReason::new("reviewed-decision").unwrap(),
            actor_role: RegistryRole::TenantApplicationAdministrator,
            approvals: two_distinct_approvals(),
            credential_epoch: if is_reactivation(from, to) {
                CredentialEpochSignal::NewEpochMinted(CredentialEpoch(2))
            } else {
                CredentialEpochSignal::NoNewEpoch
            },
            effective_at: UnixSeconds(at),
        }
    }

    #[test]
    fn every_transition_in_the_contract_table_is_permitted() {
        for (from, to) in EVERY_PERMITTED_EDGE {
            assert_eq!(
                check_transition(&well_formed(from, to, 10)),
                Ok(()),
                "{from} -> {to}"
            );
        }
    }

    #[test]
    fn every_state_pair_outside_the_contract_table_is_refused_as_not_permitted() {
        for from in EVERY_STATE {
            for to in EVERY_STATE {
                if from.is_terminal() || EVERY_PERMITTED_EDGE.contains(&(from, to)) {
                    continue;
                }
                assert_eq!(
                    check_transition(&well_formed(from, to, 10)),
                    Err(TenancyError::TransitionNotPermitted { from, to }),
                    "{from} -> {to}"
                );
            }
        }
    }

    #[test]
    fn a_tombstoned_application_can_never_transition_again_whatever_the_target() {
        for to in EVERY_STATE {
            assert_eq!(
                check_transition(&well_formed(State::Tombstoned, to, 10)),
                Err(TenancyError::TerminalStateImmutable {
                    application: application()
                }),
                "tombstoned -> {to}"
            );
        }
    }

    #[test]
    fn decommissioning_is_reachable_from_every_non_terminal_state() {
        for from in EVERY_STATE {
            if from.is_terminal() || from == State::Decommissioning {
                continue;
            }
            assert_eq!(
                check_transition(&well_formed(from, State::Decommissioning, 10)),
                Ok(()),
                "{from} -> decommissioning"
            );
        }
    }

    #[test]
    fn activation_from_review_refuses_without_two_approvals() {
        for approvals in [
            RecordedApprovals::none(),
            RecordedApprovals::new([approval("approval-a")]).unwrap(),
        ] {
            let expected_presented = approvals.distinct_count();
            let mut transition = well_formed(State::InReview, State::Active, 10);
            transition.approvals = approvals;
            assert_eq!(
                check_transition(&transition),
                Err(TenancyError::TransitionRequiresApprovals {
                    from: State::InReview,
                    to: State::Active,
                    required: INDEPENDENT_APPROVALS_REQUIRED,
                    presented: expected_presented,
                })
            );
        }
    }

    #[test]
    fn one_approval_recorded_twice_counts_as_one_approval() {
        let mut transition = well_formed(State::InReview, State::Active, 10);
        transition.approvals =
            RecordedApprovals::new([approval("approval-a"), approval("approval-a")]).unwrap();
        assert_eq!(transition.approvals.len(), 2);
        assert_eq!(
            check_transition(&transition),
            Err(TenancyError::TransitionRequiresApprovals {
                from: State::InReview,
                to: State::Active,
                required: INDEPENDENT_APPROVALS_REQUIRED,
                presented: 1,
            })
        );
    }

    #[test]
    fn transitions_that_are_not_reviewed_decisions_need_no_approvals() {
        for (from, to) in EVERY_PERMITTED_EDGE {
            if requires_approvals(from, to) {
                continue;
            }
            let mut transition = well_formed(from, to, 10);
            transition.approvals = RecordedApprovals::none();
            assert_eq!(check_transition(&transition), Ok(()), "{from} -> {to}");
        }
    }

    #[test]
    fn reactivation_from_suspension_refuses_without_a_new_credential_epoch() {
        for to in [State::Active, State::Restricted] {
            let mut transition = well_formed(State::Suspended, to, 10);
            transition.credential_epoch = CredentialEpochSignal::NoNewEpoch;
            assert_eq!(
                check_transition(&transition),
                Err(TenancyError::ReactivationRequiresNewCredentialEpoch {
                    application: application()
                }),
                "suspended -> {to}"
            );
        }
    }

    #[test]
    fn reactivation_from_suspension_refuses_without_approvals_even_with_a_new_epoch() {
        for to in [State::Active, State::Restricted] {
            let mut transition = well_formed(State::Suspended, to, 10);
            transition.approvals = RecordedApprovals::none();
            assert_eq!(
                check_transition(&transition),
                Err(TenancyError::TransitionRequiresApprovals {
                    from: State::Suspended,
                    to,
                    required: INDEPENDENT_APPROVALS_REQUIRED,
                    presented: 0,
                }),
                "suspended -> {to}"
            );
        }
    }

    #[test]
    fn reactivation_from_suspension_succeeds_with_approvals_and_a_new_credential_epoch() {
        for to in [State::Active, State::Restricted] {
            let transition = well_formed(State::Suspended, to, 10);
            assert_eq!(check_transition(&transition), Ok(()), "suspended -> {to}");
        }
    }

    #[test]
    fn no_role_other_than_the_tenant_application_administrator_may_drive_a_transition() {
        for role in [
            RegistryRole::CommunityAuthority,
            RegistryRole::RecipientRelyingParty,
            RegistryRole::Payer,
            RegistryRole::ConstitutionalAuthority,
            RegistryRole::IntegrationServiceAccount,
        ] {
            for (from, to) in EVERY_PERMITTED_EDGE {
                let mut transition = well_formed(from, to, 10);
                transition.actor_role = role;
                assert_eq!(
                    check_transition(&transition),
                    Err(TenancyError::RoleNotCompetent {
                        action: transition_name(from, to).unwrap(),
                        presented: role,
                    }),
                    "{role} on {from} -> {to}"
                );
            }
        }
    }

    #[test]
    fn a_refusal_of_an_incompetent_role_names_the_transition_it_refused() {
        let mut transition = well_formed(State::Proposed, State::InReview, 10);
        transition.actor_role = RegistryRole::Payer;
        let error = check_transition(&transition).unwrap_err();
        assert_eq!(
            error.to_string(),
            "the role Payer is not competent for the proposed -> review transition"
        );
    }

    #[test]
    fn a_history_begins_proposed_with_no_effective_time() {
        let history = LifecycleHistory::new(application());
        assert_eq!(history.current_state(), State::Proposed);
        assert_eq!(history.last_effective_at(), None);
        assert!(history.transitions().is_empty());
    }

    #[test]
    fn a_history_walks_the_full_contract_path_from_proposed_to_tombstoned() {
        let mut history = LifecycleHistory::new(application());
        let path = [
            (State::Proposed, State::InReview),
            (State::InReview, State::Active),
            (State::Active, State::Restricted),
            (State::Restricted, State::Active),
            (State::Active, State::Suspended),
            (State::Suspended, State::Restricted),
            (State::Restricted, State::Suspended),
            (State::Suspended, State::Active),
            (State::Active, State::Decommissioning),
            (State::Decommissioning, State::Tombstoned),
        ];
        for (index, (from, to)) in path.into_iter().enumerate() {
            let at = 100 + index as u64;
            assert_eq!(
                history.record(well_formed(from, to, at)),
                Ok(()),
                "{from} -> {to}"
            );
            assert_eq!(history.current_state(), to);
        }
        assert_eq!(history.transitions().len(), path.len());
        assert_eq!(history.last_effective_at(), Some(UnixSeconds(109)));
    }

    #[test]
    fn a_history_refuses_a_transition_that_does_not_continue_from_the_current_state() {
        let mut history = LifecycleHistory::new(application());
        assert_eq!(
            history.record(well_formed(State::Active, State::Suspended, 100)),
            Err(TenancyError::TransitionNotPermitted {
                from: State::Proposed,
                to: State::Suspended,
            })
        );
        assert_eq!(history.current_state(), State::Proposed);
    }

    #[test]
    fn effective_time_must_be_strictly_after_the_previous_transition() {
        let mut history = LifecycleHistory::new(application());
        assert_eq!(
            history.record(well_formed(State::Proposed, State::InReview, 100)),
            Ok(())
        );
        for at in [0, 99, 100] {
            assert_eq!(
                history.record(well_formed(State::InReview, State::Active, at)),
                Err(TenancyError::EffectiveTimeNotMonotonic {
                    previous: UnixSeconds(100),
                    presented: UnixSeconds(at),
                }),
                "at {at}"
            );
        }
        assert_eq!(
            history.record(well_formed(State::InReview, State::Active, 101)),
            Ok(())
        );
        assert_eq!(history.current_state(), State::Active);
    }

    #[test]
    fn a_refused_transition_leaves_the_history_exactly_as_it_was() {
        let mut history = LifecycleHistory::new(application());
        assert_eq!(
            history.record(well_formed(State::Proposed, State::InReview, 100)),
            Ok(())
        );
        let before = history.clone();

        let mut no_approvals = well_formed(State::InReview, State::Active, 200);
        no_approvals.approvals = RecordedApprovals::none();
        assert!(history.record(no_approvals).is_err());

        let mut wrong_role = well_formed(State::InReview, State::Active, 200);
        wrong_role.actor_role = RegistryRole::Payer;
        assert!(history.record(wrong_role).is_err());

        assert!(
            history
                .record(well_formed(State::InReview, State::Active, 50))
                .is_err()
        );

        assert_eq!(history, before);
    }

    #[test]
    fn a_tombstoned_history_refuses_every_further_transition() {
        let mut history = LifecycleHistory::new(application());
        for (index, (from, to)) in [
            (State::Proposed, State::Decommissioning),
            (State::Decommissioning, State::Tombstoned),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                history.record(well_formed(from, to, 10 + index as u64)),
                Ok(())
            );
        }
        assert_eq!(history.current_state(), State::Tombstoned);
        for to in EVERY_STATE {
            assert_eq!(
                history.record(well_formed(State::Tombstoned, to, 1_000)),
                Err(TenancyError::TerminalStateImmutable {
                    application: application()
                }),
                "tombstoned -> {to}"
            );
        }
    }

    #[test]
    fn approvals_beyond_the_bound_are_refused_rather_than_recorded() {
        let within: Vec<ApprovalReference> = (0..RecordedApprovals::MAX)
            .map(|index| approval(&format!("approval-{index}")))
            .collect();
        assert!(RecordedApprovals::new(within.clone()).is_ok());

        let mut beyond = within;
        beyond.push(approval("approval-one-too-many"));
        assert_eq!(
            RecordedApprovals::new(beyond),
            Err(TenancyError::RegistryCapacityExhausted {
                what: "approvals on one lifecycle transition",
                limit: RecordedApprovals::MAX,
            })
        );
    }

    #[test]
    fn a_history_refuses_to_grow_past_its_bound() {
        let mut history = LifecycleHistory::new(application());
        let mut at = 1u64;
        // active <-> restricted is the only edge pair that can be walked indefinitely.
        assert_eq!(
            history.record(well_formed(State::Proposed, State::InReview, at)),
            Ok(())
        );
        at += 1;
        assert_eq!(
            history.record(well_formed(State::InReview, State::Active, at)),
            Ok(())
        );
        while history.transitions().len() < LifecycleHistory::MAX_TRANSITIONS {
            at += 1;
            let from = history.current_state();
            let to = if from == State::Active {
                State::Restricted
            } else {
                State::Active
            };
            assert_eq!(history.record(well_formed(from, to, at)), Ok(()));
        }
        at += 1;
        let from = history.current_state();
        let to = if from == State::Active {
            State::Restricted
        } else {
            State::Active
        };
        assert_eq!(
            history.record(well_formed(from, to, at)),
            Err(TenancyError::RegistryCapacityExhausted {
                what: "lifecycle transitions in one application history",
                limit: LifecycleHistory::MAX_TRANSITIONS,
            })
        );
        assert_eq!(
            history.transitions().len(),
            LifecycleHistory::MAX_TRANSITIONS
        );
    }

    #[test]
    fn the_credential_epoch_signal_is_an_explicit_choice_and_renders_as_its_token() {
        assert!(CredentialEpochSignal::NewEpochMinted(CredentialEpoch(2)).is_new_epoch());
        assert!(!CredentialEpochSignal::NoNewEpoch.is_new_epoch());
        assert_eq!(
            CredentialEpochSignal::NewEpochMinted(CredentialEpoch(2)).minted_epoch(),
            Some(CredentialEpoch(2))
        );
        assert_eq!(
            CredentialEpochSignal::NewEpochMinted(CredentialEpoch(2)).to_string(),
            "new-epoch-minted"
        );
        assert_eq!(
            CredentialEpochSignal::NoNewEpoch.to_string(),
            "no-new-epoch"
        );
        assert!(serde_json::from_str::<CredentialEpochSignal>(r#""new-epoch-minted""#).is_err());
        assert_eq!(
            serde_json::from_str::<CredentialEpochSignal>(r#"{"new-epoch-minted":2}"#).unwrap(),
            CredentialEpochSignal::NewEpochMinted(CredentialEpoch(2))
        );
        assert!(
            serde_json::from_str::<CredentialEpochSignal>(r#"{"new-epoch-minted":0}"#).is_err()
        );
        let mut zero = well_formed(State::Suspended, State::Active, 10);
        zero.credential_epoch = CredentialEpochSignal::NewEpochMinted(CredentialEpoch(0));
        assert!(
            matches!(
                check_transition(&zero),
                Err(TenancyError::RecordMalformed {
                    field: "credential_epoch",
                    ..
                })
            ),
            "in-memory epoch 0 must refuse so a recorded history cannot serialize what restore rejects"
        );
    }

    #[test]
    fn a_transition_names_its_edge_only_when_the_edge_exists() {
        for (from, to) in EVERY_PERMITTED_EDGE {
            assert!(well_formed(from, to, 10).name().is_some(), "{from} -> {to}");
        }
        assert!(
            well_formed(State::Proposed, State::Active, 10)
                .name()
                .is_none()
        );
    }

    fn assert_history_round_trips(history: &LifecycleHistory) {
        let encoded = serde_json::to_string(history).unwrap();
        let restored: LifecycleHistory = serde_json::from_str(&encoded).unwrap();
        assert_eq!(restored, *history);
    }

    #[test]
    fn remediation_idten_04_history_rejects_foreign_application_without_mutation() {
        let mut history = LifecycleHistory::new(application());
        assert_eq!(
            history.record(well_formed(State::Proposed, State::InReview, 100)),
            Ok(())
        );
        let before = history.clone();

        let mut foreign = well_formed(State::InReview, State::Active, 200);
        foreign.application = ApplicationId::new("app-foreign").unwrap();

        assert_eq!(
            history.check(&foreign),
            Err(TenancyError::LifecycleTransitionApplicationMismatch {
                history: application(),
                presented: foreign.application.clone(),
            })
        );
        assert_eq!(
            history.record(foreign),
            Err(TenancyError::LifecycleTransitionApplicationMismatch {
                history: application(),
                presented: ApplicationId::new("app-foreign").unwrap(),
            })
        );
        assert_eq!(history, before);

        let mut empty = LifecycleHistory::new(application());
        let empty_before = empty.clone();
        let mut first_foreign = well_formed(State::Proposed, State::InReview, 1);
        first_foreign.application = ApplicationId::new("app-foreign").unwrap();
        assert!(empty.record(first_foreign).is_err());
        assert_eq!(empty, empty_before);
    }

    #[test]
    fn remediation_idten_04_accepted_histories_round_trip() {
        let mut history = LifecycleHistory::new(application());
        assert_history_round_trips(&history);

        let path = [
            (State::Proposed, State::InReview),
            (State::InReview, State::Active),
            (State::Active, State::Restricted),
            (State::Restricted, State::Active),
            (State::Active, State::Suspended),
            (State::Suspended, State::Restricted),
            (State::Restricted, State::Suspended),
            (State::Suspended, State::Active),
            (State::Active, State::Decommissioning),
            (State::Decommissioning, State::Tombstoned),
        ];
        for (index, (from, to)) in path.into_iter().enumerate() {
            let at = 100 + index as u64;
            assert_eq!(
                history.record(well_formed(from, to, at)),
                Ok(()),
                "{from} -> {to}"
            );
            assert_history_round_trips(&history);
        }
        assert_eq!(history.current_state(), State::Tombstoned);
        assert_eq!(history.transitions().len(), path.len());
    }
}
