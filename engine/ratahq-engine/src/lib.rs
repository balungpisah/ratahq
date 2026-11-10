//! RataHQ first-party (Level A) trust engine.
//!
//! This crate is the production implementation of the decided algorithm set recorded in
//! `knowledge/trust/first-party-engine-algorithm-register.md`. It serves one operator
//! running the system over its own population, with the operator's identity system as the
//! sole control authority. Everything is deterministic, exact or certified (arbitrary-precision
//! rationals, or integer fixed-point enclosures that provably contain the exact value; never
//! floats), and fail-closed: missing or conflicting input refuses, it is never defaulted.
//!
//! What this crate deliberately does NOT do, per the register's open decisions:
//! - it does not decide whether propagated standing is served: [`trust`] computes the referral
//!   chain of `docs/plans/2026-11-10-trust-math-v2.md`, and serving it rests on the owner's
//!   dated risk acceptance recorded in `docs/plans/2026-11-10-codebase-untangling-pass-2.md`
//!   (bounded, attributable anchor/insider influence), applied by the service under a governed
//!   release;
//! - it opens no production door of the quarantined experiment oracle;
//! - it verifies neither roster truthfulness nor authority-group configuration — those
//!   are operator inputs, and their known indistinguishable counterexamples (insider
//!   intent, hidden collusion, alias self-assertion) are recorded, not solved.
//!
//! Modules: [`roster`] derives control dispositions from the operator's roster;
//! [`admission`] derives them from verified receipts under an explicit authority policy;
//! [`pipeline`] turns a snapshot into a digested mechanism manifest and stops at the
//! executor boundary, which [`execution`] models as data; [`attribution`] does exact,
//! fail-closed bookkeeping over an executed artifact's own terminal trace atoms, conserving
//! per anchor group without inference or subtraction; and [`revocation`] withdraws an anchor
//! designation so the revoked world is digest-identical to one that never designated it,
//! audits artifacts for residue, and reports the revocation-stable anchor-relative score. Per
//! the register's accepted limitations, absolute scores are NOT comparable across revocation
//! events; the anchor-relative vector is the consumer-facing stable score, and its invariance
//! is measured on the experiment's fixture families, not proven as a general theorem.
//! [`beta`] encloses the regularized incomplete Beta function and brackets its quantiles;
//! [`trust`] holds the evidence-flow trust computation and its two number systems.

pub mod admission;
pub mod attribution;
pub mod beta;
pub mod domain;
pub mod error;
pub mod execution;
pub mod pipeline;
pub mod rational;
pub mod revocation;
pub mod roster;
pub mod trust;

pub use admission::{
    Admission, AdmissionAudit, AdmissionBudgetClass, AdmissionPolicyAudit, AdmissionPolicySet,
    AdmittedControlSet, AdmittedDisposition, AdmittedReceipt, AdmittedSubjectControl,
    AssertedControl, AuthorityGroup, AuthorityGroupId, AuthorityPolicy, ControlReceiptContent,
    EvidenceEpochId, IssuerId, PolicyScopeId, RECEIPT_AUDIT_DIGEST_DOMAIN, ReceiptRejection,
    SignedControlReceipt, SignedReceiptAudit, SignedReceiptDisposition, VerifiedControlReceipt,
};
pub use attribution::{AnchorContribution, AttributionSet, TerminalAttribution, attribute};
pub use domain::{
    BudgetClass, ControlDisposition, ControllerId, OperatorPrincipal, SubjectControl, SubjectId,
};
pub use error::{AdmissionReason, EngineError, REASON_ROSTER_ENTRY_ABSENT, TrustError};
pub use execution::{
    EXECUTION_ARTIFACT_SCHEMA_VERSION, ExecutionArtifact, NodeTerminal, PrincipalBudgetSink,
    SinkTerminal, SourceHopReceipt, TraceAtom,
};
pub use pipeline::{
    ANCHOR_GROUP_PREFIX, AnchorDesignation, ConsumerId, DependencyId, DisplayAnnex,
    ExcludedObservation, ExclusionAccounting, ExclusionReason, ExecutionAuthorization,
    MECHANISM_SCHEMA_VERSION, ManifestAnchor, MechanismContent, MechanismManifest, Observation,
    ObservationSnapshot, SnapshotEpoch, SupportEdge, anchor_group_of,
};
pub use rational::Rational;
pub use revocation::{
    AnchorRelativeScores, anchor_relative_scores, revoke_anchor, verify_residue_free,
};
pub use roster::{ControlDispositionSet, FirstPartyControlRoster};
