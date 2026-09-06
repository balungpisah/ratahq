//! The typed decision request, the typed decision, and the audit trace that explains it.
//!
//! ## Deny reasons are a closed vocabulary
//!
//! [`DenyReason`] is a fixed enum. No caller-supplied string ever becomes a deny reason, so a
//! denial cannot be made to echo attacker-controlled text back to an operator console, a log
//! pipeline, or an explanation artifact.
//!
//! ## What this crate's decision is, and is not
//!
//! The contract card names four results: `permit`, `deny`, `challenge`, and `unavailable`.
//! Wave 1 implements two. `challenge` (the caller must re-authenticate or confirm) and
//! `unavailable` (facts or policy could not be established within their bound) are folded
//! into [`Decision::Deny`] with the reason classes [`DenyReason::ChallengeRequired`] and
//! [`DenyReason::EvaluationFailure`]. That is strictly fail-closed — nothing that should have
//! been a challenge becomes a permit — but it is *less* useful than the card asks for,
//! because a caller cannot tell "step up and try again" apart from "stop". Splitting the two
//! out is a later wave, and is recorded as a limitation.
//!
//! ## What a caller must do to act on a permit
//!
//! Exactly three steps, and the type system permits no shortcut through any of them:
//!
//! 1. call [`crate::pdp::PolicyDecisionPoint::authorize`] and take the
//!    [`AuthoritativePermit`] out of the [`Authorization`] (`into_permit`). A [`Decision`] is a
//!    report and never authorizes anything;
//! 2. immediately before the effect, hand that permit — by value — to
//!    [`crate::pdp::PolicyDecisionPoint::admit`]. It consumes the permit, re-checks the policy
//!    identity, the policy content, and both freshness epochs, and returns either a
//!    [`PermitToAct`] or a [`PermitStaleness`];
//! 3. perform the effect while holding the [`PermitToAct`], discharging the obligations it
//!    names. The proof borrows the decision point, so nothing can change the state it was
//!    checked against for as long as it is held.
//!
//! A caller cannot skip step 2, because a bare [`AuthoritativePermit`] exposes no obligations
//! and confers nothing, and [`PermitToAct`] has no other constructor.

use std::{collections::BTreeSet, marker::PhantomData};

use serde::{Deserialize, Serialize};

use crate::domain::{
    ActionId, ActorId, ApplicationId, ContextEpoch, DelegationAuthorityGeneration, DelegationId,
    IdentityCertainty, ObligationId, PolicySetId, PolicyVersion, PurposeId, ResourceClass,
    ResourceInstance, RevocationEpoch, RuleId, TenantId,
};

/// One complete request for one protected action.
///
/// Every field is required. There is no `Option` on any dimension of the question itself:
/// an omitted actor, resource, action, or purpose is not a wildcard, so it is not
/// representable. The single optional field, [`Self::expected_policy_version`], is not part
/// of the question — it is the caller pinning the answer to a version it has already seen,
/// and a pin that no longer matches the active version denies.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionRequest {
    pub actor: ActorId,
    /// The identity certainty the *caller* believes the actor has. The registry is
    /// authoritative; a disagreement denies rather than being reconciled, because a caller
    /// that is wrong about who it is talking to is not a caller whose request can be trusted.
    pub actor_certainty: IdentityCertainty,
    pub tenant: TenantId,
    pub application: ApplicationId,
    pub resource_class: ResourceClass,
    pub resource_instance: ResourceInstance,
    pub action: ActionId,
    /// The governed purpose. Purpose-bound authorization is load-bearing: a permit for one
    /// purpose never carries to another.
    pub purpose: PurposeId,
    /// The context epoch the caller believes is current.
    pub context_epoch: ContextEpoch,
    /// Optional version pin. `Some(v)` requires `v` to be the currently active version.
    pub expected_policy_version: Option<PolicyVersion>,
}

/// The fixed deny vocabulary. Stable across versions; each variant serializes to its
/// kebab-case class, which is what an audit record and an explanation artifact carry.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DenyReason {
    /// The registry has no such actor.
    UnknownActor,
    /// The actor exists, but its identity is `provisional`, `suspected-duplicate`,
    /// `contested`, `superseded`, `refused`, or `retired`. An open question about who someone
    /// is does not become a permit.
    ActorIdentityUncertain,
    /// The request asserted an identity certainty the registry does not hold.
    ActorCertaintyDisagreement,
    /// The registry has no such application.
    UnknownApplication,
    /// The named tenant does not own the named application.
    TenantApplicationMismatch,
    /// The registry has no such resource class.
    UnknownResourceClass,
    /// The class exists, but not this instance in it.
    UnknownResourceInstance,
    /// The registry has no such governed action.
    UnknownAction,
    /// The registry has no such governed purpose. Free text is not a purpose.
    UnknownPurpose,
    /// The request named a context epoch other than the current one, so it is deciding
    /// against session, root, or lifecycle facts that have since moved.
    StaleContextEpoch,
    /// The application has no active policy version. Silence is not a permit.
    PolicyAbsent,
    /// The request pinned a version this application never activated.
    PolicyVersionUnknown,
    /// The request pinned a version that has been retired.
    PolicyVersionRetired,
    /// A prohibition rule matched. Prohibitions outrank permissions.
    ExplicitProhibition,
    /// A rule matched every other dimension but was written for a different purpose.
    PurposeMismatch,
    /// No rule and no delegation chain reaches this request. This is the deny-by-default
    /// floor: it is what happens when nothing has been said about a question.
    NoApplicableRule,
    /// The delegation that would have carried this request has been revoked.
    DelegationRevoked,
    /// The delegation chain is longer than the declared limit.
    DelegationDepthExceeded,
    /// The chain terminates in a delegator that does not currently hold the permission —
    /// typically because the policy version that granted it was retired or replaced.
    DelegationDelegatorLacksPermission,
    /// Additional authentication or confirmation is required. Wave 1 never produces this; it
    /// is reserved so that adding the card's `challenge` result later does not renumber the
    /// vocabulary an audit record already carries.
    ChallengeRequired,
    /// Evaluation itself could not be completed: a policy set failed its integrity check, a
    /// request could not be canonically encoded, or a bound was hit. It denies.
    EvaluationFailure,
}

impl DenyReason {
    /// The stable reason class string, identical to the serde representation.
    pub fn class(self) -> &'static str {
        match self {
            DenyReason::UnknownActor => "unknown-actor",
            DenyReason::ActorIdentityUncertain => "actor-identity-uncertain",
            DenyReason::ActorCertaintyDisagreement => "actor-certainty-disagreement",
            DenyReason::UnknownApplication => "unknown-application",
            DenyReason::TenantApplicationMismatch => "tenant-application-mismatch",
            DenyReason::UnknownResourceClass => "unknown-resource-class",
            DenyReason::UnknownResourceInstance => "unknown-resource-instance",
            DenyReason::UnknownAction => "unknown-action",
            DenyReason::UnknownPurpose => "unknown-purpose",
            DenyReason::StaleContextEpoch => "stale-context-epoch",
            DenyReason::PolicyAbsent => "policy-absent",
            DenyReason::PolicyVersionUnknown => "policy-version-unknown",
            DenyReason::PolicyVersionRetired => "policy-version-retired",
            DenyReason::ExplicitProhibition => "explicit-prohibition",
            DenyReason::PurposeMismatch => "purpose-mismatch",
            DenyReason::NoApplicableRule => "no-applicable-rule",
            DenyReason::DelegationRevoked => "delegation-revoked",
            DenyReason::DelegationDepthExceeded => "delegation-depth-exceeded",
            DenyReason::DelegationDelegatorLacksPermission => {
                "delegation-delegator-lacks-permission"
            }
            DenyReason::ChallengeRequired => "challenge-required",
            DenyReason::EvaluationFailure => "evaluation-failure",
        }
    }
}

/// The audit trace of one decision. Every decision carries one, permits and denies alike.
///
/// ## Disclosure bound
///
/// The trace names the policy set, the exact version, the matched rule, the delegation chain,
/// the deny reason, and the two freshness positions the decision was taken at. It carries the
/// request only as a digest — never the actor, resource, or purpose in the clear. So the
/// trace discloses exactly two families of fact: the decision's own outcome, and the *names*
/// of the policy artifacts that produced it. A holder of a trace who did not make the request
/// cannot recover who asked about what.
///
/// Rule and delegation identifiers are not protected state: they are operator-authored names
/// for operator-authored artifacts, and an operator who can read an audit record is by
/// construction someone who may know which of their own rules fired.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DecisionTrace {
    /// `sha256:<hex>` over the canonical bytes of the [`DecisionRequest`].
    pub request_digest: String,
    /// The policy set consulted, if evaluation got as far as one.
    pub policy_set: Option<PolicySetId>,
    /// The exact version the decision was taken under, if any. A decision that never reached
    /// a policy version (unknown actor, absent policy) has `None` here, and is never cached.
    pub policy_version: Option<PolicyVersion>,
    /// The rule that decided this, permit or prohibition.
    pub matched_rule: Option<RuleId>,
    /// The complete delegation chain, delegate-first, that carried the permission. Empty when
    /// the permission was held directly.
    pub delegation_chain: Vec<DelegationId>,
    /// The revocation position of the delegation ledger at decision time.
    pub revocation_epoch: RevocationEpoch,
    /// The context epoch at decision time.
    pub context_epoch: ContextEpoch,
    /// The deny reason, or `None` for a permit. Duplicated from [`Decision::Deny`] so the
    /// trace alone is a complete audit record.
    pub deny_reason: Option<DenyReason>,
}

/// The typed decision. There is no third arm, and no arm carries free text.
///
/// ## A decision is a report, not a capability
///
/// `Decision` derives `Deserialize` and has public fields, so it round-trips through serde and
/// can be rebuilt by anyone. That is deliberate: it is the **audit report** of what was
/// decided. A `Decision::Permit` is therefore evidence, not authority — it must never be
/// accepted by an enforcement point as proof that this decision point permitted anything,
/// because nothing stops a caller from constructing or deserializing one. The unforgeable,
/// content-bound capability an enforcement point requires is [`AuthoritativePermit`], produced
/// only by [`crate::pdp::PolicyDecisionPoint::authorize`].
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields, tag = "decision", rename_all = "kebab-case")]
pub enum Decision {
    Permit {
        /// The exact version this permit was decided under. A permit that cannot name its
        /// version is not representable.
        policy_version: PolicyVersion,
        /// Obligations the enforcement point must discharge. For a delegated permit this is
        /// the union of the root rule's obligations and every obligation added along the
        /// chain: obligations accumulate, because each link may add duties and none may drop
        /// one.
        obligations: BTreeSet<ObligationId>,
        trace: DecisionTrace,
    },
    Deny {
        reason: DenyReason,
        trace: DecisionTrace,
    },
}

impl Decision {
    pub fn is_permit(&self) -> bool {
        matches!(self, Decision::Permit { .. })
    }

    pub fn deny_reason(&self) -> Option<DenyReason> {
        match self {
            Decision::Permit { .. } => None,
            Decision::Deny { reason, .. } => Some(*reason),
        }
    }

    pub fn trace(&self) -> &DecisionTrace {
        match self {
            Decision::Permit { trace, .. } | Decision::Deny { trace, .. } => trace,
        }
    }

    pub fn policy_version(&self) -> Option<PolicyVersion> {
        self.trace().policy_version
    }
}

/// An authoritative permit: unforgeable proof that the policy decision point permitted one
/// exact request, under one exact policy version, over one exact policy *content*.
///
/// This mirrors the gating of `ratahq-engine`'s admission `VerifiedControlReceipt`: there is
/// **no public constructor and no `Deserialize`**, so an enforcement point cannot be handed a
/// permit assembled from a struct literal or parsed from attacker-controlled JSON. The only
/// way to obtain one is [`crate::pdp::PolicyDecisionPoint::authorize`]. It derives `Serialize`
/// for audit and transport, which is one-directional and can never reconstruct one.
///
/// Beyond a bare [`Decision::Permit`] it carries the content digest of the exact active policy
/// set it was decided under, so two deployments whose version-1 policies differ produce permits
/// that differ. A permit is bound to policy content, never merely to a version number, so a
/// version-1 permit minted against one policy set cannot be replayed against another.
///
/// ## Binding is not freshness, and a permit on its own confers nothing
///
/// Content binding says *what* a permit was decided under; it says nothing about whether that
/// state still holds. A permit held across a retirement, a revocation, or a certainty change is
/// a replay, and no field on the permit alone can detect one.
///
/// So this type carries no capability. It records every position it was minted at —
/// application, policy version, policy content digest, revocation epoch, context epoch — and it
/// exposes those positions for audit, but it does **not** expose the obligations an enforcement
/// point would have to discharge, and there is no method on it that says "you may act". The only
/// thing that says so is [`PermitToAct`], and the only way to obtain one is
/// [`crate::pdp::PolicyDecisionPoint::admit`], which **consumes** the permit, revalidates every
/// binding against live state, and borrows the decision point for as long as the proof lives.
///
/// That is what makes acting on a stale permit unexpressible rather than merely discouraged:
/// there is no revalidation the caller can forget, because the capability does not exist until
/// the revalidating call has produced it, and it cannot outlive an unchanged decision point —
/// activating, retiring, granting, revoking, or deciding all need `&mut` and are therefore
/// refused by the borrow checker while a proof is outstanding.
///
/// It is deliberately **not** `Clone`: a permit authorizes one effect, and handing out copies of
/// a capability is how one authorization becomes several.
#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct AuthoritativePermit {
    application: ApplicationId,
    policy_version: PolicyVersion,
    content_digest: String,
    revocation_epoch: RevocationEpoch,
    context_epoch: ContextEpoch,
    /// The delegation-authority generation the permit was minted at. A grant or restore that
    /// moves it (without touching the revocation epoch) still stales the permit.
    authority_generation: DelegationAuthorityGeneration,
    obligations: BTreeSet<ObligationId>,
    trace: DecisionTrace,
}

/// Why a previously minted permit may no longer be acted on.
///
/// Every variant means the same thing operationally — mint a new decision — but they are kept
/// distinct because an enforcement point that cannot say *which* position moved cannot explain
/// a refusal to the operator whose change caused it.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermitStaleness {
    /// The application the permit names now has no active policy at all: it was retired.
    PolicyAbsent,
    /// A different policy version is active now.
    PolicyVersionMoved,
    /// The same version is active, but its content is not the content the permit was bound to.
    PolicyContentChanged,
    /// A delegation has been revoked since the permit was minted.
    RevocationEpochMoved,
    /// Identity certainty, session, root, or lifecycle facts have moved since the permit was
    /// minted.
    ContextEpochMoved,
    /// A delegation grant, revocation, or restore has moved the delegation-authority generation
    /// since the permit was minted.
    DelegationAuthorityMoved,
    /// A freshness axis the permit was minted at is saturated: it can never again record a
    /// change, so the permit cannot prove it is still current.
    FreshnessAxisSaturated,
}

impl PermitStaleness {
    /// The stable class string, identical to the serde representation.
    pub fn class(self) -> &'static str {
        match self {
            PermitStaleness::PolicyAbsent => "policy-absent",
            PermitStaleness::PolicyVersionMoved => "policy-version-moved",
            PermitStaleness::PolicyContentChanged => "policy-content-changed",
            PermitStaleness::RevocationEpochMoved => "revocation-epoch-moved",
            PermitStaleness::ContextEpochMoved => "context-epoch-moved",
            PermitStaleness::DelegationAuthorityMoved => "delegation-authority-moved",
            PermitStaleness::FreshnessAxisSaturated => "freshness-axis-saturated",
        }
    }
}

impl AuthoritativePermit {
    /// The sole constructor, `pub(crate)` so that only this crate's decision point can mint an
    /// authoritative permit. Outside the crate there is no way to build one. Every binding the
    /// permit records is a separate argument on purpose: a builder or bundle would let a
    /// future call site omit one, and an omitted binding is exactly a replay window.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn seal(
        application: ApplicationId,
        policy_version: PolicyVersion,
        content_digest: String,
        revocation_epoch: RevocationEpoch,
        context_epoch: ContextEpoch,
        authority_generation: DelegationAuthorityGeneration,
        obligations: BTreeSet<ObligationId>,
        trace: DecisionTrace,
    ) -> Self {
        Self {
            application,
            policy_version,
            content_digest,
            revocation_epoch,
            context_epoch,
            authority_generation,
            obligations,
            trace,
        }
    }

    /// The application this permit was decided for.
    pub fn application(&self) -> &ApplicationId {
        &self.application
    }

    /// The exact version this permit was decided under.
    pub fn policy_version(&self) -> PolicyVersion {
        self.policy_version
    }

    /// The revocation position the permit was minted at.
    pub fn revocation_epoch(&self) -> RevocationEpoch {
        self.revocation_epoch
    }

    /// The context position the permit was minted at.
    pub fn context_epoch(&self) -> ContextEpoch {
        self.context_epoch
    }

    /// The delegation-authority generation the permit was minted at.
    pub fn authority_generation(&self) -> DelegationAuthorityGeneration {
        self.authority_generation
    }

    /// The `sha256:<hex>` content digest of the active policy set this permit is bound to.
    pub fn content_digest(&self) -> &str {
        &self.content_digest
    }

    /// The audit trace of the underlying decision.
    pub fn trace(&self) -> &DecisionTrace {
        &self.trace
    }
}

/// The short-lived proof that an authoritative permit was revalidated against live state, and
/// the only value in this crate that confers the right to act.
///
/// It is produced solely by [`crate::pdp::PolicyDecisionPoint::admit`], which consumes an
/// [`AuthoritativePermit`] and re-checks all five of its bindings. Two properties make it a
/// proof rather than a label:
///
/// - it borrows the decision point, so it cannot coexist with any operation that could
///   invalidate it — activation, retirement, granting, revocation, and even deciding all take
///   `&mut` and are refused by the borrow checker while a proof is alive;
/// - it is the only holder of the permit's obligations, so an enforcement point that needs to
///   know what it must discharge cannot get that from an unrevalidated permit.
///
/// It is not `Clone` and not `Deserialize`. A serialized proof would be a capability crossing a
/// process boundary having lost the borrow that makes it true, so it is not `Serialize` either.
#[derive(Debug, Eq, PartialEq)]
pub struct PermitToAct<'decision_point> {
    permit: AuthoritativePermit,
    /// Ties the proof to the borrow of the decision point that revalidated it.
    bound_to: PhantomData<&'decision_point ()>,
}

impl<'decision_point> PermitToAct<'decision_point> {
    /// `pub(crate)`, and reachable in practice only from the revalidating call: the lifetime is
    /// fixed by that call's `&self` borrow of the decision point.
    pub(crate) fn hold(permit: AuthoritativePermit) -> Self {
        Self {
            permit,
            bound_to: PhantomData,
        }
    }

    /// The obligations the enforcement point must discharge. They live here and nowhere else.
    pub fn obligations(&self) -> &BTreeSet<ObligationId> {
        &self.permit.obligations
    }

    /// The revalidated permit, for audit. Reading it grants nothing; the capability is this
    /// proof, not the permit inside it.
    pub fn permit(&self) -> &AuthoritativePermit {
        &self.permit
    }

    /// Give the permit back, ending the proof. A caller that did not act can return the permit
    /// and admit it again later — at which point it is revalidated again, against whatever state
    /// holds then.
    pub fn release(self) -> AuthoritativePermit {
        self.permit
    }
}

/// The outcome of [`crate::pdp::PolicyDecisionPoint::authorize`]: either an authoritative,
/// content-bound permit, or the deny report explaining why no permit was issued.
///
/// The `Permit` arm carries an [`AuthoritativePermit`], which has no public constructor and no
/// `Deserialize`, so an `Authorization::Permit` cannot be forged from outside this crate — the
/// `Denied` arm, by contrast, carries an ordinary [`Decision`] report, which is freely
/// constructible because a deny grants nothing. There is no `Deserialize` on this type either,
/// and no `Clone`, because the permit it may carry is not copyable.
#[derive(Debug, Eq, PartialEq, Serialize)]
pub enum Authorization {
    /// The request is authorized. The permit is unforgeable and bound to policy content.
    Permit(AuthoritativePermit),
    /// The request is not authorized. The report explains why no permit was issued.
    Denied(Decision),
}

impl Authorization {
    /// The authoritative permit, if this outcome is a permit.
    pub fn permit(&self) -> Option<&AuthoritativePermit> {
        match self {
            Authorization::Permit(permit) => Some(permit),
            Authorization::Denied(_) => None,
        }
    }

    /// Whether this outcome authorizes the request.
    pub fn is_permit(&self) -> bool {
        matches!(self, Authorization::Permit(_))
    }

    /// Take the permit out, if this outcome is one. Consuming rather than borrowing keeps the
    /// permit unique: there is no way to end up holding two.
    pub fn into_permit(self) -> Option<AuthoritativePermit> {
        match self {
            Authorization::Permit(permit) => Some(permit),
            Authorization::Denied(_) => None,
        }
    }
}
