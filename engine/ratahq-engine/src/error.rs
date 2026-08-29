//! Typed, fail-closed engine failures.
//!
//! Every variant is a refusal: the engine never degrades an error into a default score,
//! an empty result, or a silently skipped subject.

use thiserror::Error;

/// Reason class attached to a refused subject, mirroring the experiment vocabulary so
/// operator-facing diagnostics stay stable across the research-to-engine boundary.
pub const REASON_ROSTER_ENTRY_ABSENT: &str = "first-party-roster-entry-absent";

/// Admission reason classes, reproduced verbatim from the closed evidence-admission ledger
/// so an operator can compare a production refusal against the experiment that decided it.
///
/// No admissible receipt was supplied for the subject.
pub const REASON_ADMISSION_NO_ADMISSIBLE_EVIDENCE: &str = "admission-no-admissible-evidence";
/// The subject has no authority policy. There is no default policy: silence is not authority.
pub const REASON_ADMISSION_POLICY_ABSENT: &str = "admission-policy-absent";
/// Applicable receipts existed but covered too few distinct configured authority groups.
pub const REASON_ADMISSION_THRESHOLD_UNMET: &str = "admission-authority-threshold-unmet";
/// A policy required zero distinct authority groups, which would upgrade a subject with no
/// evidence at all. Refused at construction, so the vacuous policy is unrepresentable.
pub const REASON_ADMISSION_VACUOUS_THRESHOLD: &str = "admission-policy-vacuous-threshold";
/// One issuer was configured in two authority groups, letting it choose its own authority.
pub const REASON_ADMISSION_AMBIGUOUS_ISSUER: &str = "admission-ambiguous-issuer";
/// A configured verification key is not a canonical ed25519 key in lowercase hex.
pub const REASON_ADMISSION_MALFORMED_KEY: &str = "admission-malformed-verification-key";
/// A policy was filed in a policy set under a subject it does not name.
pub const REASON_ADMISSION_POLICY_SUBJECT_MISMATCH: &str = "admission-policy-subject-mismatch";
/// Policies in one set named different operator principals, which scope every budget key.
pub const REASON_OPERATOR_PRINCIPAL_DISAGREEMENT: &str =
    "admission-operator-principal-disagreement";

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
    /// The same subject was supplied more than once in one request.
    #[error("duplicate subject in request: {subject}")]
    DuplicateSubject { subject: String },
    /// A request carried no subjects at all.
    #[error("a control-disposition request requires at least one subject")]
    EmptySubjectSet,
    /// An executed artifact failed fail-closed structural validation and does not exist to
    /// the rest of the crate.
    #[error("execution artifact refused: {reason}")]
    ArtifactRefused { reason: String },
    /// An authority policy could not be applied honestly and is refused before any receipt
    /// is read: a vacuous threshold, an issuer in two authority groups, a malformed
    /// verification key, or a policy set that is internally inconsistent.
    #[error("authority policy for subject {subject} is refused ({reason_class}): {detail}")]
    AuthorityPolicyRefused {
        subject: String,
        reason_class: &'static str,
        detail: String,
    },
    /// Admission produced no disposition for a subject. The whole run refuses; there is no
    /// partial output and no defaulted disposition a caller could mistake for a computed
    /// one. The reason class is dynamic because it is carried on the admission itself.
    #[error(
        "evidence admission refused: subject {subject} is unknown-or-unavailable ({reason_class})"
    )]
    AdmissionRefused {
        subject: String,
        reason_class: String,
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
    /// Admitted plus excluded did not cover every canonical observation. An exclusion that
    /// is not counted is invisible, so the manifest refuses instead of shipping.
    #[error(
        "exclusion accounting does not balance: {admitted} admitted plus {excluded} excluded is not {canonical} canonical observations"
    )]
    ExclusionAccountingUnbalanced {
        canonical: u64,
        admitted: u64,
        excluded: u64,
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
    /// A group compared across a revocation is missing from one side's anchor vector, so
    /// no normalization ratio exists for it. A revoked group is not a rescaled one.
    #[error("anchor group {group} is absent from the {side} artifact's anchor vector")]
    AnchorGroupAbsent { group: String, side: &'static str },
    /// An engine-derived exact value exceeds the crate's own 64-digit canonical encoding
    /// bound. Emitting it would produce a document the crate's own parser refuses, so the
    /// derivation refuses instead of serializing an unreadable result.
    #[error("derived exact value is not canonically encodable: {context}")]
    DerivedValueUnencodable { context: String },
}
