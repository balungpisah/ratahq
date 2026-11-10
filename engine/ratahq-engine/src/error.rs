//! Typed, fail-closed engine failures.
//!
//! Every variant is a refusal: the engine never degrades an error into a default score,
//! an empty result, or a silently skipped subject.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Reason class attached to a refused subject, mirroring the experiment vocabulary so
/// operator-facing diagnostics stay stable across the research-to-engine boundary.
pub const REASON_ROSTER_ENTRY_ABSENT: &str = "first-party-roster-entry-absent";

/// Admission reason classes. The serialized strings are reproduced verbatim from the closed
/// evidence-admission ledger so an operator can compare a production refusal against the
/// experiment that decided it; [`AdmissionReason::as_str`] is the same string.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub enum AdmissionReason {
    /// No admissible receipt was supplied for the subject.
    #[serde(rename = "admission-no-admissible-evidence")]
    NoAdmissibleEvidence,
    /// The subject has no authority policy. There is no default policy: silence is not
    /// authority.
    #[serde(rename = "admission-policy-absent")]
    PolicyAbsent,
    /// Applicable receipts existed but covered too few distinct configured authority groups.
    #[serde(rename = "admission-authority-threshold-unmet")]
    ThresholdUnmet,
    /// A policy required zero distinct authority groups, which would upgrade a subject with
    /// no evidence at all. Refused at construction, so the vacuous policy is unrepresentable.
    #[serde(rename = "admission-policy-vacuous-threshold")]
    VacuousThreshold,
    /// One issuer was configured in two authority groups, letting it choose its own
    /// authority.
    #[serde(rename = "admission-ambiguous-issuer")]
    AmbiguousIssuer,
    /// A configured verification key is not a canonical ed25519 key in lowercase hex.
    #[serde(rename = "admission-malformed-verification-key")]
    MalformedKey,
    /// A policy was filed in a policy set under a subject it does not name.
    #[serde(rename = "admission-policy-subject-mismatch")]
    PolicySubjectMismatch,
    /// Policies in one set named different operator principals, which scope every budget
    /// key.
    #[serde(rename = "admission-operator-principal-disagreement")]
    OperatorPrincipalDisagreement,
    /// A policy's configuration could not be encoded to the bytes its fingerprint is taken
    /// over, so no receipt could ever be bound to it.
    #[serde(rename = "admission-policy-unencodable")]
    PolicyUnencodable,
}

impl AdmissionReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoAdmissibleEvidence => "admission-no-admissible-evidence",
            Self::PolicyAbsent => "admission-policy-absent",
            Self::ThresholdUnmet => "admission-authority-threshold-unmet",
            Self::VacuousThreshold => "admission-policy-vacuous-threshold",
            Self::AmbiguousIssuer => "admission-ambiguous-issuer",
            Self::MalformedKey => "admission-malformed-verification-key",
            Self::PolicySubjectMismatch => "admission-policy-subject-mismatch",
            Self::OperatorPrincipalDisagreement => "admission-operator-principal-disagreement",
            Self::PolicyUnencodable => "admission-policy-unencodable",
        }
    }
}

impl fmt::Display for AdmissionReason {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum EngineError {
    /// An identifier failed canonical validation before any computation started.
    #[error("invalid identifier for {field}: {reason}")]
    InvalidIdentifier { field: &'static str, reason: String },
    /// The roster does not cover a requested subject. The whole run refuses; there is no
    /// partial output. The subject and reason class are reported for the operator.
    #[error(
        "control roster is incomplete: subject {subject} is unknown-or-unavailable ({reason_class})"
    )]
    RosterIncomplete {
        subject: String,
        reason_class: &'static str,
    },
    #[error("duplicate subject in request: {subject}")]
    DuplicateSubject { subject: String },
    #[error("a control-disposition request requires at least one subject")]
    EmptySubjectSet,
    /// An executed artifact failed fail-closed structural validation and does not exist to
    /// the rest of the crate.
    #[error("execution artifact refused: {reason}")]
    ArtifactRefused { reason: String },
    /// An operator control-authority key or snapshot was refused: an invalid key, a bad
    /// signature, a non-monotonic epoch or lifecycle, or a request the installed authority
    /// cannot answer. The previously installed authority is unchanged.
    #[error("control authority refused: {reason}")]
    ControlAuthorityRefused { reason: String },
    /// An authority policy could not be applied honestly and is refused before any receipt
    /// is read: a vacuous threshold, an issuer in two authority groups, a malformed
    /// verification key, or a policy set that is internally inconsistent.
    #[error("authority policy for subject {subject} is refused ({reason_class}): {detail}")]
    AuthorityPolicyRefused {
        subject: String,
        reason_class: AdmissionReason,
        detail: String,
    },
    /// Admission produced no disposition for a subject. The whole run refuses; there is no
    /// partial output and no defaulted disposition a caller could mistake for a computed
    /// one.
    #[error(
        "evidence admission refused: subject {subject} is unknown-or-unavailable ({reason_class})"
    )]
    AdmissionRefused {
        subject: String,
        reason_class: AdmissionReason,
    },
    /// A snapshot designated no anchors. Propagation without an anchor has no origin, so
    /// the manifest refuses rather than emitting an anchorless mechanism.
    #[error("a snapshot requires at least one designated anchor")]
    EmptyAnchorSet,
    /// An anchor designation named a subject outside the snapshot population.
    #[error("anchor designation names unknown subject {subject}")]
    UnknownAnchorSubject { subject: String },
    /// One subject was designated as an anchor more than once.
    #[error("duplicate anchor designation for subject {subject}")]
    DuplicateAnchorDesignation { subject: String },
    /// Anchor weights are exact rationals and must be strictly positive.
    #[error("anchor {subject} has non-positive raw weight {weight}")]
    NonPositiveAnchorWeight { subject: String, weight: String },
    /// An observation named an endpoint outside the snapshot population.
    #[error(
        "observation {source_subject}->{target_subject} ({dependency}) names unknown subject {endpoint}"
    )]
    UnknownObservationEndpoint {
        source_subject: String,
        target_subject: String,
        dependency: String,
        endpoint: String,
    },
    /// An observation whose source and target are the same subject.
    #[error("self-observation by {subject} ({dependency}) is not an observation")]
    SelfObservation { subject: String, dependency: String },
    /// An observation with neither an affirmative nor an adverse count observed nothing.
    #[error(
        "observation {source_subject}->{target_subject} ({dependency}) carries no observed count"
    )]
    UnobservedCount {
        source_subject: String,
        target_subject: String,
        dependency: String,
    },
    /// Two observations share one slot identity but differ in content. They are never
    /// averaged, merged, or resolved last-write-wins; the whole snapshot refuses.
    #[error("conflicting duplicate observation {source_subject}->{target_subject} ({dependency})")]
    ConflictingDuplicateObservation {
        source_subject: String,
        target_subject: String,
        dependency: String,
    },
    /// The mechanism content could not be encoded to its canonical bytes, so no digest
    /// exists and no manifest is emitted.
    #[error("mechanism content could not be serialized for digesting: {reason}")]
    ManifestSerialization { reason: String },
    /// A manifest's declared digest does not match its own mechanism bytes.
    #[error("manifest digest mismatch: declared {declared}, recomputed {recomputed}")]
    ManifestDigestMismatch {
        declared: String,
        recomputed: String,
    },
    /// A manifest read from outside the engine breaks an invariant the engine's own
    /// construction guarantees, so it is not a mechanism this engine could have built.
    #[error("manifest content refused: {reason}")]
    ManifestContentInvalid { reason: String },
    /// A terminal's per-anchor-group contributions do not sum to its own exact value.
    /// Attribution is bookkeeping, not estimation: an unattributed remainder means the
    /// artifact's atoms do not explain its value, so the whole attribution refuses rather
    /// than reporting a partial decomposition.
    #[error("attribution does not conserve for {terminal}: atoms sum to {attributed}, not {value}")]
    AttributionUnconserved {
        terminal: String,
        value: String,
        attributed: String,
    },
    /// A revocation named a subject that holds no anchor designation. Revocation is not
    /// idempotent-by-silence: a caller must never believe it revoked something it did not.
    #[error("subject {subject} is not a designated anchor and cannot be revoked")]
    SubjectNotDesignatedAnchor { subject: String },
    /// Revoking would leave the snapshot with no designated anchor at all. Propagation
    /// without an anchor has no origin, so the revocation is refused at the decision rather
    /// than later, at manifest construction.
    #[error("revoking anchor {subject} would empty the anchor set")]
    LastAnchorRevocation { subject: String },
    /// A revoked anchor group still appears somewhere in an executed artifact. Revocation
    /// must leave no residue, so the audit refuses and names where the trace was found.
    #[error("revocation residue: anchor group {group} still appears in {location}")]
    RevocationResidue { group: String, location: String },
    /// A residue audit named a group that is not `anchor-group:<subject>` for a subject the
    /// audited artifact knows. "Residue-free" about a group nobody ever held would be vacuous,
    /// so the audit refuses instead.
    #[error("anchor group {group} names no subject known to the audited artifact")]
    UnknownAnchorGroup { group: String },
    /// A group compared across a revocation is missing from one side's anchor vector, so
    /// no normalization ratio exists for it. A revoked group is not a rescaled one.
    #[error("anchor group {group} is absent from the {side} artifact's anchor vector")]
    AnchorGroupAbsent { group: String, side: &'static str },
    /// An engine-derived exact value exceeds the crate's own 64-digit canonical encoding
    /// bound, or a running sum over untrusted values exceeds
    /// [`crate::rational::MAX_RUNNING_SUM_BITS`]. The derivation refuses instead of emitting
    /// an unreadable result or growing without limit.
    #[error("derived exact value is not canonically encodable: {context}")]
    DerivedValueUnencodable { context: String },
}

/// Refusals of the trust arithmetic ([`crate::beta`], [`crate::trust`]). Separate from
/// [`EngineError`] so callers that map engine refusals exhaustively are not widened.
#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum TrustError {
    /// A value is negative where only non-negative values exist, or falls outside the
    /// representable range of [`crate::trust::number::Interval64`]. Never wrapped or clamped.
    #[error("numeric value out of range: {context}")]
    NumericRange { context: String },
    /// A division whose divisor is not provably strictly positive.
    #[error("divisor is not provably positive: {context}")]
    DivisorNotProvablyPositive { context: String },
    /// A Beta-function argument outside its domain (`a, b > 0`, `0 < x < 1`, `0 <= p <= 1`).
    #[error("beta argument refused: {reason}")]
    BetaArgument { reason: String },
    /// The referral chain's input or parameters break the contract of
    /// `docs/plans/2026-11-10-trust-math-v2.md` §5.
    #[error("trust chain input refused: {reason}")]
    ChainInput { reason: String },
    /// A computation would exceed a configured resource ceiling; nothing is computed.
    #[error("trust resource ceiling exceeded: {resource} {requested} > {limit}")]
    ResourceCeiling {
        resource: &'static str,
        limit: usize,
        requested: usize,
    },
    /// A trust parameter set breaks a bound of `docs/plans/2026-11-10-trust-math-v2.md` §3 and
    /// is not admitted.
    #[error("trust parameter set refused: {reason}")]
    ParameterSet { reason: String },
    /// Area evidence or a view request is inconsistent (a member listed twice, one budget key
    /// with two control classes, contradictory judgement records, an unknown viewer).
    #[error("trust input refused: {reason}")]
    TrustInput { reason: String },
}
