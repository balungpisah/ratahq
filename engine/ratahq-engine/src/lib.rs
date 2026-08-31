//! RataHQ first-party (Level A) trust engine.
//!
//! This crate is the production implementation of the decided algorithm set recorded in
//! `knowledge/trust/first-party-engine-algorithm-register.md`. It serves one operator
//! running the system over its own population, with the operator's identity system as the
//! sole control authority. Everything is deterministic, exact (arbitrary-precision
//! rationals, never floats), and fail-closed: missing or conflicting input refuses, it is
//! never defaulted.
//!
//! What this crate deliberately does NOT do, per the register's open decisions:
//! - it ships no propagation rule — the rejected pilot rule `captured-anchor gain must
//!   equal 0` stands, and accepting bounded attributable insider injection is a written
//!   operator decision that does not live in this repository;
//! - it opens no production door of the quarantined experiment oracle;
//! - it verifies neither roster truthfulness nor authority-group configuration — those
//!   are operator inputs, and their known indistinguishable counterexamples (insider
//!   intent, hidden collusion, alias self-assertion) are recorded, not solved.
//!
//! Increment 1 implemented the domain vocabulary, the exact rational core, and the
//! first-party control roster → disposition algorithm. Increment 2 adds [`admission`]:
//! where control facts arrive as receipts rather than as a roster, the disposition is
//! derived from verified receipts under an explicit authority policy. Increment 3 adds
//! [`pipeline`]: the deterministic snapshot → mechanism-manifest head of the pipeline,
//! stopping at the executor boundary, which it models as data. Increment 4 completes the
//! register: [`attribution`] does exact, fail-closed bookkeeping over an executed
//! artifact's own terminal trace atoms, conserving per anchor group without inference or
//! subtraction, and [`revocation`] withdraws an anchor designation so the revoked world is
//! digest-identical to one that never designated it, audits artifacts for residue, and
//! reports the revocation-stable anchor-relative score. Per the register's accepted
//! limitations, absolute scores are NOT comparable across revocation events; the
//! anchor-relative vector is the consumer-facing stable score, and its invariance is
//! measured on the experiment's fixture families, not proven as a general theorem.

pub mod admission;
pub mod attribution;
pub mod domain;
pub mod error;
pub mod execution;
pub mod pipeline;
pub mod rational;
pub mod revocation;
pub mod roster;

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
pub use error::{
    EngineError, REASON_ADMISSION_AMBIGUOUS_ISSUER, REASON_ADMISSION_MALFORMED_KEY,
    REASON_ADMISSION_NO_ADMISSIBLE_EVIDENCE, REASON_ADMISSION_POLICY_ABSENT,
    REASON_ADMISSION_POLICY_SUBJECT_MISMATCH, REASON_ADMISSION_THRESHOLD_UNMET,
    REASON_ADMISSION_VACUOUS_THRESHOLD, REASON_OPERATOR_PRINCIPAL_DISAGREEMENT,
    REASON_ROSTER_ENTRY_ABSENT,
};
pub use execution::{
    EXECUTION_ARTIFACT_SCHEMA_VERSION, ExecutionArtifact, NodeTerminal, PrincipalBudgetSink,
    SinkTerminal, SourceHopReceipt, TraceAtom,
};
pub use pipeline::{
    AnchorDesignation, ConsumerId, DependencyId, DisplayAnnex, ExcludedObservation,
    ExclusionAccounting, ExclusionReason, ExecutionAuthorization, MECHANISM_SCHEMA_VERSION,
    ManifestAnchor, MechanismContent, MechanismManifest, Observation, ObservationSnapshot,
    SnapshotEpoch, SupportEdge,
};
pub use rational::Rational;
pub use revocation::{
    ANCHOR_GROUP_PREFIX, AnchorRelativeScores, anchor_group_of, anchor_relative_scores,
    normalization_ratio, revoke_anchor, verify_residue_free,
};
pub use roster::{ControlDispositionSet, FirstPartyControlRoster};
