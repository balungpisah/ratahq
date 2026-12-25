//! The in-crate identity event log.
//!
//! Every accepted lifecycle transition appends exactly one [`IdentityEvent`] with a
//! monotonic, gapless sequence number assigned by the register. The log is deterministic:
//! the same command sequence produces byte-identical events, so a store adapter can journal
//! it later without this crate knowing anything about storage.
//!
//! Each event carries the audit fields the card requires and that this wave can honestly
//! supply: actor role and accountable reference, application and registry-resolved tenant,
//! the protected person reference, membership and binding, before/after state, the named
//! transition, proof class where one was presented, the reason category, and the declared
//! dependency fence. It deliberately carries no reusable credential, raw token, recovery
//! secret, biometric material, or provider attribute.
//!
//! # The dependency fence is a declaration, not an execution
//!
//! [`DependencyFence`] records what a transition *requires* to be revoked, closed, or
//! invalidated. This crate performs none of it: sessions, OAuth artifacts, subscriptions,
//! deliveries, projections, and caches belong to other modules that do not exist yet. The
//! fence is the manifest those modules will consume, and its presence in the log is
//! evidence of the requirement, never evidence that the requirement was met.

use std::collections::BTreeSet;

use ratahq_engine::SubjectId;
use serde::{Deserialize, Serialize};

use crate::{
    account_return::{PersonCheck, ReturnContact, ReturnGround, ReturnStopper, ReturnedMembership},
    domain::{
        ActorRef, ApplicationId, BindingId, MembershipId, NamespaceScopeKind, NamespaceVersion,
        ProofClass, ProviderIssuer, ResolutionCaseId, ReturnId, TenantId,
    },
    membership::{BindingTransition, MembershipState, MembershipTransition},
};

/// The roles that may act on identity state. Application operators, tenant administrators,
/// OAuth providers, and support personnel appear here so that their refusals are recorded
/// with the role they actually presented — the model does not make them person-identity
/// authorities.
///
/// The role a caller presents is its own claim. Nothing in this crate authenticates it; see
/// [`IdentityActor`] and the crate-level "THE IN-PROCESS TRUST BOUNDARY" section.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum IdentityActorRole {
    /// Proposes ordinary creation, link, unlink, and leave actions. Never granted by the
    /// constitutional bootstrap: it exists only inside a subject capability minted from a
    /// verified login of that exact subject.
    SubjectController,
    /// Operator provisioning. May create a provisional person with its first membership,
    /// join an existing person to an application, and activate a membership — nothing else.
    /// Journalled as provisioning, never as the subject.
    IdentityProvisioner,
    /// Separately accountable. Authorizes contested continuity, merge, and erroneous-merge
    /// split after conflicts are declared.
    IdentityAdjudicator,
    /// Sets admissible proof, collision handling, privacy, and risk classes.
    ConstitutionalPolicyAuthority,
    /// Examines consequential or disputed decisions. Reads; does not transition.
    IndependentReviewer,
    ApplicationOperator,
    TenantAdministrator,
    SupportPersonnel,
    /// Somebody who presented the objection code of an open return: the person, or one of the
    /// adjudicators who were shown it. Stops that return and does nothing else. Never granted.
    ObjectionCodeHolder,
}

impl IdentityActorRole {
    pub fn as_token(&self) -> &'static str {
        match self {
            Self::SubjectController => "subject-controller",
            Self::IdentityProvisioner => "identity-provisioner",
            Self::IdentityAdjudicator => "identity-adjudicator",
            Self::ConstitutionalPolicyAuthority => "constitutional-policy-authority",
            Self::IndependentReviewer => "independent-reviewer",
            Self::ApplicationOperator => "application-operator",
            Self::TenantAdministrator => "tenant-administrator",
            Self::SupportPersonnel => "support-personnel",
            Self::ObjectionCodeHolder => "objection-code-holder",
        }
    }
}

/// The acting role plus its accountable principal, as recorded on journal events.
///
/// This is an audit assertion derived from a minted [`crate::capability::RoleCapability`] at
/// command time, not an input gate. The fields remain public and the type derives
/// `Deserialize` so persisted event logs round-trip; privileged commands no longer accept this
/// type as authority. No human authentication protocol exists in this workspace, so nothing
/// binds a minted capability to an authenticated session: role capabilities are operator-
/// managed grants held by in-process callers — see the crate-level "THE IN-PROCESS TRUST
/// BOUNDARY" section.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityActor {
    pub role: IdentityActorRole,
    pub actor_ref: ActorRef,
}

impl IdentityActor {
    pub fn new(role: IdentityActorRole, actor_ref: ActorRef) -> Self {
        Self { role, actor_ref }
    }
}

/// What an accepted transition declares must be revoked, closed, or invalidated before any
/// newly permitted effect. Incomplete coverage makes the affected effect unavailable; it
/// never preserves the old epoch optimistically. This crate declares; it does not enforce.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DependencyFence {
    /// Login and recovery transactions, authentication facts, sessions, cookies, refresh
    /// families, cached resolutions, and authorization decisions.
    pub revoke_sessions: bool,
    /// OAuth PAR/authorization transactions, consents, grants, codes, tokens, refresh
    /// families, introspection caches, and queued protected effects.
    pub revoke_oauth_artifacts: bool,
    /// Membership-authorized ordinary data subscriptions, cursors, and pending deliveries.
    pub close_subscriptions: bool,
    /// Graph eligibility, derivation snapshots, indexes, projection packages, disclosure
    /// grants, recipient deliveries, exports, ratings, and explanations.
    pub invalidate_derivatives: bool,
    /// A lifecycle or correction notice through the independent control channel.
    pub emit_control_notice: bool,
}

impl DependencyFence {
    /// Nothing dependent needs fencing: a transition that creates fresh state, a provider's
    /// own routine key change, or a confirmation of unchanged keys, which end no session.
    pub const NONE: Self = Self {
        revoke_sessions: false,
        revoke_oauth_artifacts: false,
        close_subscriptions: false,
        invalidate_derivatives: false,
        emit_control_notice: false,
    };

    /// The exhaustive fence every material identity repair, compromise, and departure
    /// requires.
    pub const EXHAUSTIVE: Self = Self {
        revoke_sessions: true,
        revoke_oauth_artifacts: true,
        close_subscriptions: true,
        invalidate_derivatives: true,
        emit_control_notice: true,
    };

    /// One binding's authority is withdrawn: sessions and OAuth artifacts resolved through it
    /// die, but the membership's own subscriptions and derivatives are untouched.
    pub const BINDING_ONLY: Self = Self {
        revoke_sessions: true,
        revoke_oauth_artifacts: true,
        close_subscriptions: false,
        invalidate_derivatives: false,
        emit_control_notice: false,
    };
}

/// What happened. The vocabulary mirrors the card's disposition table.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "kebab-case")]
pub enum IdentityEventKind {
    /// The registry's `ApplicationId -> TenantId` fact was consumed.
    ApplicationRegistered,
    /// A tenant administrator registered one application's provider route: issuer, client,
    /// redirect and pinned verification keys. Records the derived issuer key and key ids only.
    ProviderRouteRegistered {
        route: String,
        canonical_issuer: ProviderIssuer,
        namespace_scope_kind: NamespaceScopeKind,
        namespace_version: NamespaceVersion,
        key_set_version: u64,
        key_ids: Vec<String>,
    },
    /// A route's pinned key set was replaced by a new version.
    ProviderRouteKeysRotated {
        route: String,
        key_set_version: u64,
        key_ids: Vec<String>,
    },
    /// The service took over the keys the provider published at the route's registered
    /// address: a new version when they changed, a later time limit when they did not.
    ProviderRouteKeysRefreshed {
        route: String,
        key_set_version: u64,
        key_ids: Vec<String>,
        keys_changed: bool,
        keys_valid_until: u64,
    },
    /// A refresh found keys an administrator dropped among the published ones and left them
    /// out. Recorded once per dropped key.
    ProviderRouteDroppedKeysSkipped {
        route: String,
        key_ids: Vec<String>,
    },
    /// A single-use first-binding invitation was issued for the membership. Records the
    /// expiry only; the secret and its verifier never enter the journal.
    InvitationIssued {
        expires_at: u64,
    },
    /// An invitation was redeemed with a fresh verified login; the binding event follows.
    InvitationRedeemed,
    /// An outstanding invitation was withdrawn unredeemed.
    InvitationWithdrawn,
    /// A recovery-code set was enrolled (or replaced) for the membership. Records the
    /// generation only; no code, lookup or verifier enters the journal.
    RecoveryCodesEnrolled {
        generation: u64,
    },
    /// A membership's recovery-code set was revoked (consumed by a begin, or the person began
    /// recovery from another membership).
    RecoveryCodesRevoked,
    /// A recovery began from a recovery code; it may complete only after `quarantine_until`.
    RecoveryBegun {
        quarantine_until: u64,
    },
    /// The person contested the pending recovery through a still-working provider sign-in.
    RecoveryContested,
    /// Two adjudicators approved the return of a person's account. It names how each of them
    /// checked the person; what the person gave them is not in the journal.
    ReturnApproved {
        return_id: ReturnId,
        ground: ReturnGround,
        contact: ReturnContact,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        proposer_check: Option<PersonCheck>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        approver_check: Option<PersonCheck>,
        /// The RataHQ account and those approved by name, each with every hold on it and the
        /// holds that end with the return.
        memberships: Vec<ReturnedMembership>,
        /// What one person alone had superseded. It stays so.
        #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
        superseded: BTreeSet<MembershipId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        overrules: Option<ReturnId>,
        /// Present when nobody could be told, so that the wait started at once.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        wait_until: Option<u64>,
    },
    /// The acting adjudicator made the notice of a return at `at`, and was shown the objection
    /// code it carries. The code is not in the journal.
    ReturnNoticeMade {
        return_id: ReturnId,
        at: u64,
    },
    /// The person was told of the return; it can be completed from `wait_until` to `use_until`.
    ReturnNoticeRecorded {
        return_id: ReturnId,
        wait_until: u64,
        use_until: u64,
    },
    /// The return ended without giving access.
    ReturnStopped {
        return_id: ReturnId,
        by: ReturnStopper,
    },
    /// The person signed in with the provider account they had named and has control again.
    ReturnCompleted {
        return_id: ReturnId,
        /// Of the RataHQ account. Not active where a hold on it stays or came later.
        account_state: MembershipState,
    },
    /// A person added a passkey to their RataHQ account. Passkey events carry its number only,
    /// never its name, key or credential id.
    PasskeyAdded {
        passkey: u64,
    },
    /// A passkey confirmed one action.
    PasskeyUsed {
        passkey: u64,
        action: String,
    },
    /// A use was refused because the device's use counter went back.
    PasskeyCounterWentBack {
        passkey: u64,
    },
    /// A removal was requested; the passkey works until `effective_at`.
    PasskeyRemovalRequested {
        passkey: u64,
        effective_at: u64,
    },
    PasskeyRemovalCancelled {
        passkey: u64,
    },
    /// The account no longer has any passkeys.
    PasskeysEnded,
    /// A route was withdrawn. Terminal: no login verifies against it again.
    ProviderRouteWithdrawn {
        route: String,
    },
    /// A create-or-bind ceremony recorded one branch.
    CeremonyBranchRecorded {
        branch: String,
    },
    PersonCreated,
    PersonDispositionChanged {
        before: String,
        after: String,
    },
    PersonControlChanged {
        before: String,
        after: String,
    },
    ResolutionCaseOpened {
        case: ResolutionCaseId,
        state: String,
    },
    ResolutionCaseClosed {
        case: ResolutionCaseId,
        state: String,
    },
    ParticipationEpochStatusChanged {
        before: String,
        after: String,
    },
    MembershipCreated {
        state: String,
    },
    /// The membership kept its state but its epochs advanced, so every dependent artifact is
    /// fenced. Used by merge and split, where a relation legitimately stays current but
    /// nothing derived from it may survive unchanged.
    MembershipEpochsAdvanced {
        state: String,
    },
    /// The membership kept its state but its binding epoch advanced because person-level
    /// control was repaired (recovery completion), so every authenticator-derived artifact
    /// resolved through it is fenced. One is appended per mutated membership, so the event log
    /// can reconstruct the binding epoch of every relation without inferring it.
    MembershipBindingEpochFenced {
        state: String,
    },
    LeaveCancelled {
        after: String,
    },
    MembershipTransitioned {
        transition: MembershipTransition,
        before: String,
        after: String,
    },
    BindingCreated {
        state: String,
    },
    BindingTransitioned {
        transition: BindingTransition,
        before: String,
        after: String,
    },
    /// A second, distinct adjudicator approved a frozen merge, split or return proposal. The
    /// event's actor is the approver and its reason class the approver's; the proposer and the
    /// proposer's reason are recorded here. The events of its effect follow in the same
    /// command, so the dual control and its effect are journalled together.
    DualControlApproved {
        proposal: String,
        action: String,
        /// Absent for a return, which has no resolution case.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        case: Option<ResolutionCaseId>,
        proposer: ActorRef,
        proposer_reason_class: String,
    },
    PersonsMerged {
        case: ResolutionCaseId,
    },
    ListedSplitAccessEnded {
        case: ResolutionCaseId,
    },
    ErroneousMergeSplit {
        case: ResolutionCaseId,
    },
}

/// One journalled identity fact.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct IdentityEvent {
    /// Monotonic and gapless, assigned by the register. Deterministic across identical
    /// command sequences.
    pub sequence: u64,
    pub actor: IdentityActor,
    pub kind: IdentityEventKind,
    /// The protected person reference. It is internal: no application view carries it.
    pub subject: Option<SubjectId>,
    pub application: Option<ApplicationId>,
    /// Registry-resolved, never caller-supplied.
    pub tenant: Option<TenantId>,
    pub membership: Option<MembershipId>,
    pub binding: Option<BindingId>,
    pub proof_class: Option<ProofClass>,
    pub reason_class: String,
    pub person_epoch: Option<u64>,
    pub membership_epoch: Option<u64>,
    pub binding_epoch: Option<u64>,
    pub dependency_fence: DependencyFence,
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn an_event_round_trips_and_carries_no_credential_material() {
        let event = IdentityEvent {
            sequence: 7,
            actor: IdentityActor::new(
                IdentityActorRole::IdentityAdjudicator,
                ActorRef::new("adjudicator-1").unwrap(),
            ),
            kind: IdentityEventKind::MembershipTransitioned {
                transition: MembershipTransition::Suspend,
                before: "active".to_owned(),
                after: "suspended".to_owned(),
            },
            subject: Some(SubjectId::new("alice").unwrap()),
            application: Some(ApplicationId::new("app-one").unwrap()),
            tenant: Some(TenantId::new("tenant-one").unwrap()),
            membership: Some(MembershipId::new("mem-000000000001").unwrap()),
            binding: None,
            proof_class: None,
            reason_class: "compromise".into(),
            person_epoch: Some(1),
            membership_epoch: Some(4),
            binding_epoch: Some(2),
            dependency_fence: DependencyFence::EXHAUSTIVE,
        };
        let encoded = serde_json::to_string(&event).unwrap();
        assert_eq!(
            serde_json::from_str::<IdentityEvent>(&encoded).unwrap(),
            event
        );
        for forbidden in ["token", "secret", "password", "credential"] {
            assert!(!encoded.contains(forbidden), "{encoded}");
        }
        assert!(
            serde_json::from_str::<IdentityEvent>(
                &encoded.replace("{\"sequence\"", "{\"smuggled\":1,\"sequence\"")
            )
            .is_err()
        );
    }

    #[test]
    fn the_exhaustive_fence_covers_every_declared_dependency_class() {
        let fence = DependencyFence::EXHAUSTIVE;
        assert!(
            fence.revoke_sessions
                && fence.revoke_oauth_artifacts
                && fence.close_subscriptions
                && fence.invalidate_derivatives
                && fence.emit_control_notice
        );
        assert_eq!(
            DependencyFence::NONE,
            DependencyFence {
                revoke_sessions: false,
                revoke_oauth_artifacts: false,
                close_subscriptions: false,
                invalidate_derivatives: false,
                emit_control_notice: false,
            }
        );
    }
}
