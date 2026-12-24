//! Contextual Passport v2 evidence object and lifecycle contracts.
//!
//! This module owns Phase 2 admission only. It does not persist evidence or derive reliability
//! or stewardship. Admitted records prove
//! that their schema, digest, signature shape, lifecycle, visibility, portability, authority, and
//! dependency coordinates were internally coherent at one evaluated instant. Later phases must
//! revalidate them against authoritative persistence and identity-control state before use.
//!
//! Signature fields are format-verified only, and admission never authenticates the actor. The
//! plan defers keying, signature verification, and actor authentication to Phase 3 persistence and
//! authorization; no key registry exists in this module. Until Phase 3, every `signature_sha256`
//! is checked for canonical digest shape only, an admitted record proves nothing about who
//! produced it, and authority checks remain structural (plurality and distinct handles).
//!
//! The seven evidence objects remain distinct even when one user action creates several of them:
//! typed interaction event, assessment, outcome, resolution, boundary action, safety report, and
//! portable claim. Duplicate delivery never creates duplicate influence: records sharing one
//! upstream fact collapse to one dependency for later independence analysis.

use std::{collections::BTreeSet, fmt};

use ratahq_state::{CowMap, CowSet, Depth};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use ratahq_tenancy::domain::{ApplicationId, TenantId};

use crate::context_contracts::{
    ContextId, PortabilityDefault, RegisteredEventType, RegisteredPurposeId, RoomId,
    VisibilityDefault, VocabularyPackId, identifier_defect,
};

pub const TYPED_INTERACTION_EVENT_SCHEMA: &str = "ratahq-typed-interaction-event/1";
pub const ASSESSMENT_SCHEMA: &str = "ratahq-assessment/1";
pub const OUTCOME_SCHEMA: &str = "ratahq-outcome/1";
pub const RESOLUTION_SCHEMA: &str = "ratahq-resolution/1";
pub const BOUNDARY_ACTION_SCHEMA: &str = "ratahq-boundary-action/1";
pub const SAFETY_REPORT_SCHEMA: &str = "ratahq-safety-report/1";
pub const PORTABLE_CLAIM_SCHEMA: &str = "ratahq-portable-claim/1";
pub const EVIDENCE_LIFECYCLE_TRANSITION_SCHEMA: &str = "ratahq-evidence-lifecycle-transition/1";

/// A governed parameter: an evidence record may declare at most this many vocabulary contexts.
/// Adding contexts to manufacture broad strength fails closed.
pub const MAX_EVIDENCE_CONTEXTS: usize = 4;
/// A governed parameter: independent corroboration may strengthen the basis for protected review
/// but is bounded, and never expands a safety report's context or authority.
pub const MAX_SAFETY_CORROBORATIONS: usize = 4;
/// A governed parameter: one withdrawal permits at most this many re-entries. Withdrawal and
/// re-entry cannot be cycled to multiply influence; the documented semantics admit re-entry once.
pub const MAX_RE_ENTRIES: usize = 1;

const MAX_JUSTIFICATION_BYTES: usize = 1_024;

macro_rules! evidence_identifier {
    ($(#[$doc:meta])* $name:ident, $field:literal) => {
        $(#[$doc])*
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, EvidenceContractError> {
                let value = value.into();
                validate_identifier($field, &value)?;
                Ok(Self(value))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(
                deserializer: D,
            ) -> Result<Self, D::Error> {
                let value = String::deserialize(deserializer)?;
                Self::new(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

evidence_identifier!(EventId, "event_id");
evidence_identifier!(AssessmentId, "assessment_id");
evidence_identifier!(OutcomeId, "outcome_id");
evidence_identifier!(ResolutionId, "resolution_id");
evidence_identifier!(BoundaryActionId, "boundary_action_id");
evidence_identifier!(SafetyReportId, "safety_report_id");
evidence_identifier!(PortableClaimId, "portable_claim_id");
evidence_identifier!(TransitionId, "transition_id");
evidence_identifier!(
    /// The application-scoped person reference. It never reveals the canonical person identifier.
    MembershipHandle,
    "membership_handle"
);
evidence_identifier!(IdempotencyKey, "idempotency_key");
evidence_identifier!(
    /// The identity of one upstream observation or fact. Copied records sharing one upstream fact
    /// remain one dependency for independence analysis.
    UpstreamFactId,
    "upstream_fact_id"
);
evidence_identifier!(OutcomeTypeId, "outcome_type");
evidence_identifier!(
    /// A separately registered claim type beyond the three declared vouch meanings.
    RegisteredClaimId,
    "registered_claim_id"
);

#[derive(Clone, Debug, Eq, Error, PartialEq)]
pub enum EvidenceContractError {
    #[error("{field} is not a canonical identifier: {reason}")]
    InvalidIdentifier {
        field: &'static str,
        reason: &'static str,
    },
    #[error("unknown schema version for {artifact}")]
    UnknownSchema { artifact: &'static str },
    #[error("{artifact} has an invalid lifecycle window")]
    InvalidLifecycle { artifact: &'static str },
    #[error("{artifact} is not active at the evaluated instant")]
    OutsideLifecycle { artifact: &'static str },
    #[error("{artifact} collection {field} must not be empty")]
    EmptyCollection {
        artifact: &'static str,
        field: &'static str,
    },
    #[error("{artifact} collection {field} exceeds its bound")]
    ExcessiveCollection {
        artifact: &'static str,
        field: &'static str,
    },
    #[error("digest is not canonical sha256")]
    MalformedDigest,
    #[error("content digest does not bind the canonical content")]
    ContentDigestMismatch,
    #[error("justification is empty or exceeds its bound")]
    InvalidJustification,
    #[error("a boundary action must remain personal to its actor")]
    BoundaryActionNotPersonal,
    #[error("a safety report must remain restricted safety material")]
    SafetyReportNotRestricted,
    #[error("a portable claim must be declared portable passport evidence")]
    PortableClaimNotPortable,
    #[error("claim meaning and registered claim type disagree")]
    MeaningRegistrationMismatch,
    #[error("a claim issuer cannot vouch for itself")]
    SelfIssuedClaim,
    #[error("safety report corroboration contains a duplicate source")]
    DuplicateCorroboration,
    #[error("idempotency key was already consumed by different content")]
    IdempotencyConflict,
    #[error("lifecycle target record is unknown")]
    UnknownRecord,
    #[error("record is not in an admissible state for this operation")]
    RecordNotActive,
    #[error("lifecycle transition is forbidden from the current state")]
    TransitionForbidden,
    #[error("lifecycle transition lineage disagrees with its declared successor rule")]
    TransitionLineageMismatch,
    #[error("lifecycle transition authority must be plural or bound to the record actor")]
    TransitionAuthorityMismatch,
    #[error("transition does not bind the predecessor record digest")]
    PredecessorDigestMismatch,
    #[error("resolution authority must be distinct from the assessment and outcome actors")]
    ResolutionAuthorityNotPlural,
    #[error("a safety report cannot corroborate itself")]
    SelfCorroboration,
    #[error("an evidence source cannot direct an assessment or outcome at itself")]
    SelfDirectedEvidence,
    #[error("the governed re-entry budget is exhausted")]
    ReEntryBudgetExhausted,
    #[error(
        "the platform handle may only be the actor of its own application's workload submissions"
    )]
    PlatformHandleMisplaced,
    #[error("record identity is immutable and already admitted")]
    ImmutableRecordIdentity,
    #[error("serialization failed: {0}")]
    Serialization(String),
}

/// Who submitted a record or transition: the operator's offline tool or an authenticated
/// workload. Only a workload may speak as its application's platform handle.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SubmissionAuthority {
    Operator,
    Workload,
}

/// The platform handle of `application` in `tenant` (`ratahq_contract::platform_handle`).
pub fn platform_handle_of(tenant: &TenantId, application: &ApplicationId) -> MembershipHandle {
    // 32 lowercase hex always passes the identifier grammar; the fallback is unreachable and
    // keeps this total without a panic.
    let handle = ratahq_contract::platform_handle(tenant.as_str(), application.as_str());
    MembershipHandle::new(handle).unwrap_or_else(|_| MembershipHandle(String::new()))
}

/// The platform-handle rule of `docs/plans/2026-11-10-platform-trust-api.md` §4 ("The platform
/// handle in the evidence rules"): the application's platform handle is admitted only as the
/// `actor` and only under workload authority; as any other handle a record names (subject,
/// boundary target, corroboration source) it is refused. Another application's platform handle
/// is not special here: it is an unknown handle, which workload admission already refuses.
pub(crate) fn require_platform_handle_placement(
    tenant: &TenantId,
    application: &ApplicationId,
    actor: &MembershipHandle,
    others: &[&MembershipHandle],
    authority: SubmissionAuthority,
) -> Result<(), EvidenceContractError> {
    let platform = platform_handle_of(tenant, application);
    if others.contains(&&platform)
        || (*actor == platform && authority != SubmissionAuthority::Workload)
    {
        return Err(EvidenceContractError::PlatformHandleMisplaced);
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssessmentMeaning {
    Observation,
    InferredCapability,
    CollaborationWillingness,
    /// Relayed assessment; counts as functional evidence only (`EvidenceClass::Hearsay`).
    Hearsay,
    /// Endorsement of another member's judgement (`JudgementEndorsement`); feeds referral only.
    JudgementEndorsement,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssessmentDirection {
    Favorable,
    Adverse,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResolutionBearing {
    Corroborates,
    Contradicts,
    Inconclusive,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BoundaryActionKind {
    Block,
    Mute,
    Allow,
    Deny,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum VouchMeaning {
    DirectObservation,
    BoundedCapabilityAssessment,
    CollaborationWillingness,
    RegisteredClaimType,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LifecycleStatus {
    Active,
    Disputed,
    Corrected,
    Withdrawn,
    Revoked,
    Erased,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum TransitionKind {
    Correction,
    Withdrawal,
    Dispute,
    Appeal,
    Revocation,
    Erasure,
    ReEntry,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum DeliveryOutcome {
    Accepted,
    DuplicateDelivery,
}

/// One vocabulary context reference carried by an evidence record: the declared context plus the
/// exact vocabulary pack and version it was declared under.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceContextRef {
    pub context_id: ContextId,
    pub vocabulary_pack_id: VocabularyPackId,
    pub vocabulary_pack_version: u64,
}

/// A stable reference to one admitted evidence record, used by resolutions and lifecycle
/// transitions so predecessor/successor lineage stays typed.
#[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(
    rename_all = "kebab-case",
    tag = "kind",
    content = "id",
    deny_unknown_fields
)]
pub enum EvidenceRecordRef {
    Event(EventId),
    Assessment(AssessmentId),
    Outcome(OutcomeId),
    Resolution(ResolutionId),
    BoundaryAction(BoundaryActionId),
    SafetyReport(SafetyReportId),
    PortableClaim(PortableClaimId),
}

/// The coordinates every authoritative evidence record shares: accountable source, idempotency
/// identity, bounded vocabulary scoping, visibility, portability, and lifecycle window.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceEnvelope {
    pub tenant_id: TenantId,
    pub application_id: ApplicationId,
    pub actor_handle: MembershipHandle,
    pub idempotency_key: IdempotencyKey,
    pub key_epoch: u64,
    pub contexts: BTreeSet<EvidenceContextRef>,
    pub visibility: VisibilityDefault,
    pub portability: PortabilityDefault,
    pub occurred_at: u64,
    pub expires_at: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypedInteractionEventContent {
    pub event_id: EventId,
    pub envelope: EvidenceEnvelope,
    pub subject_handle: MembershipHandle,
    pub room_id: RoomId,
    pub event_type: RegisteredEventType,
    pub upstream_fact: UpstreamFactId,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypedInteractionEventWire {
    pub schema_version: String,
    pub content: TypedInteractionEventContent,
    pub signature_sha256: String,
    pub content_digest: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TypedInteractionEvent(TypedInteractionEventWire);

impl TypedInteractionEvent {
    /// Admit one typed interaction event. The `signature_sha256` field is format-verified only;
    /// admission never authenticates the actor. Keying and signature verification are deferred to
    /// Phase 3, so an admitted event proves nothing about who produced it.
    pub fn admit(wire: TypedInteractionEventWire, now: u64) -> Result<Self, EvidenceContractError> {
        let expected = digest_of_value(&wire.content)?;
        verify_admission(
            AdmissionProof {
                schema_version: &wire.schema_version,
                envelope: &wire.content.envelope,
                signature_sha256: &wire.signature_sha256,
                content_digest: &wire.content_digest,
                expected_content_digest: &expected,
            },
            TYPED_INTERACTION_EVENT_SCHEMA,
            "typed-interaction-event",
            now,
        )?;
        Ok(Self(wire))
    }

    pub fn wire(&self) -> &TypedInteractionEventWire {
        &self.0
    }

    pub fn fingerprint(&self) -> Result<String, EvidenceContractError> {
        digest_of_value(&self.0)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AssessmentContent {
    pub assessment_id: AssessmentId,
    pub envelope: EvidenceEnvelope,
    pub subject_handle: MembershipHandle,
    pub meaning: AssessmentMeaning,
    pub direction: AssessmentDirection,
    pub upstream_fact: UpstreamFactId,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AssessmentWire {
    pub schema_version: String,
    pub content: AssessmentContent,
    pub signature_sha256: String,
    pub content_digest: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Assessment(AssessmentWire);

impl Assessment {
    /// Admit one assessment. The `signature_sha256` field is format-verified only; admission never
    /// authenticates the actor. Keying and signature verification are deferred to Phase 3, so an
    /// admitted assessment proves nothing about who produced it. A source may not assess itself.
    pub fn admit(wire: AssessmentWire, now: u64) -> Result<Self, EvidenceContractError> {
        let expected = digest_of_value(&wire.content)?;
        verify_admission(
            AdmissionProof {
                schema_version: &wire.schema_version,
                envelope: &wire.content.envelope,
                signature_sha256: &wire.signature_sha256,
                content_digest: &wire.content_digest,
                expected_content_digest: &expected,
            },
            ASSESSMENT_SCHEMA,
            "assessment",
            now,
        )?;
        require_not_self_directed(
            &wire.content.envelope.actor_handle,
            &wire.content.subject_handle,
        )?;
        Ok(Self(wire))
    }

    pub fn wire(&self) -> &AssessmentWire {
        &self.0
    }

    pub fn fingerprint(&self) -> Result<String, EvidenceContractError> {
        digest_of_value(&self.0)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OutcomeContent {
    pub outcome_id: OutcomeId,
    pub envelope: EvidenceEnvelope,
    pub subject_handle: MembershipHandle,
    pub outcome_type: OutcomeTypeId,
    pub upstream_fact: UpstreamFactId,
    #[serde(default)]
    pub assessed_record: Option<AssessmentId>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OutcomeWire {
    pub schema_version: String,
    pub content: OutcomeContent,
    pub signature_sha256: String,
    pub content_digest: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Outcome(OutcomeWire);

impl Outcome {
    /// Admit one outcome. The `signature_sha256` field is format-verified only; admission never
    /// authenticates the actor. Keying and signature verification are deferred to Phase 3, so an
    /// admitted outcome proves nothing about who produced it. A source may not record an outcome
    /// about itself.
    pub fn admit(wire: OutcomeWire, now: u64) -> Result<Self, EvidenceContractError> {
        let expected = digest_of_value(&wire.content)?;
        verify_admission(
            AdmissionProof {
                schema_version: &wire.schema_version,
                envelope: &wire.content.envelope,
                signature_sha256: &wire.signature_sha256,
                content_digest: &wire.content_digest,
                expected_content_digest: &expected,
            },
            OUTCOME_SCHEMA,
            "outcome",
            now,
        )?;
        require_not_self_directed(
            &wire.content.envelope.actor_handle,
            &wire.content.subject_handle,
        )?;
        Ok(Self(wire))
    }

    pub fn wire(&self) -> &OutcomeWire {
        &self.0
    }

    pub fn fingerprint(&self) -> Result<String, EvidenceContractError> {
        digest_of_value(&self.0)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResolutionContent {
    pub resolution_id: ResolutionId,
    pub envelope: EvidenceEnvelope,
    pub assessment_id: AssessmentId,
    pub outcome_id: OutcomeId,
    pub bearing: ResolutionBearing,
    pub finding_justification: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ResolutionWire {
    pub schema_version: String,
    pub content: ResolutionContent,
    pub signature_sha256: String,
    pub content_digest: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Resolution(ResolutionWire);

impl Resolution {
    /// Admit one resolution. The `signature_sha256` field is format-verified only; admission never
    /// authenticates the actor. Keying and signature verification are deferred to Phase 3, so an
    /// admitted resolution proves nothing about who produced it.
    pub fn admit(wire: ResolutionWire, now: u64) -> Result<Self, EvidenceContractError> {
        let expected = digest_of_value(&wire.content)?;
        verify_admission(
            AdmissionProof {
                schema_version: &wire.schema_version,
                envelope: &wire.content.envelope,
                signature_sha256: &wire.signature_sha256,
                content_digest: &wire.content_digest,
                expected_content_digest: &expected,
            },
            RESOLUTION_SCHEMA,
            "resolution",
            now,
        )?;
        require_justification(&wire.content.finding_justification)?;
        Ok(Self(wire))
    }

    pub fn wire(&self) -> &ResolutionWire {
        &self.0
    }

    pub fn fingerprint(&self) -> Result<String, EvidenceContractError> {
        digest_of_value(&self.0)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BoundaryActionContent {
    pub boundary_action_id: BoundaryActionId,
    pub envelope: EvidenceEnvelope,
    pub target_handle: MembershipHandle,
    pub action: BoundaryActionKind,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BoundaryActionWire {
    pub schema_version: String,
    pub content: BoundaryActionContent,
    pub signature_sha256: String,
    pub content_digest: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BoundaryAction(BoundaryActionWire);

impl BoundaryAction {
    /// Admit one boundary action. The `signature_sha256` field is format-verified only; admission
    /// never authenticates the actor. Keying and signature verification are deferred to Phase 3,
    /// so an admitted boundary action proves nothing about who produced it.
    pub fn admit(wire: BoundaryActionWire, now: u64) -> Result<Self, EvidenceContractError> {
        let expected = digest_of_value(&wire.content)?;
        verify_admission(
            AdmissionProof {
                schema_version: &wire.schema_version,
                envelope: &wire.content.envelope,
                signature_sha256: &wire.signature_sha256,
                content_digest: &wire.content_digest,
                expected_content_digest: &expected,
            },
            BOUNDARY_ACTION_SCHEMA,
            "boundary-action",
            now,
        )?;
        if wire.content.envelope.visibility != VisibilityDefault::Personal
            || wire.content.envelope.portability != PortabilityDefault::Personal
        {
            return Err(EvidenceContractError::BoundaryActionNotPersonal);
        }
        Ok(Self(wire))
    }

    pub fn wire(&self) -> &BoundaryActionWire {
        &self.0
    }

    pub fn fingerprint(&self) -> Result<String, EvidenceContractError> {
        digest_of_value(&self.0)
    }
}

/// One bounded corroboration source for a safety report. Corroboration carries no context: it may
/// strengthen the basis for protected review but cannot expand the report's context or authority.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CorroborationRef {
    pub source_handle: MembershipHandle,
    pub evidence_sha256: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SafetyReportContent {
    pub safety_report_id: SafetyReportId,
    pub envelope: EvidenceEnvelope,
    pub subject_handle: MembershipHandle,
    pub justification: String,
    pub corroborations: Vec<CorroborationRef>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SafetyReportWire {
    pub schema_version: String,
    pub content: SafetyReportContent,
    pub signature_sha256: String,
    pub content_digest: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SafetyReport(SafetyReportWire);

impl SafetyReport {
    /// Admit one safety report. The `signature_sha256` field is format-verified only; admission
    /// never authenticates the actor. Keying and signature verification are deferred to Phase 3,
    /// so an admitted safety report proves nothing about who produced it. Corroboration must come
    /// from a distinct source; a report may not corroborate itself.
    pub fn admit(wire: SafetyReportWire, now: u64) -> Result<Self, EvidenceContractError> {
        let expected = digest_of_value(&wire.content)?;
        verify_admission(
            AdmissionProof {
                schema_version: &wire.schema_version,
                envelope: &wire.content.envelope,
                signature_sha256: &wire.signature_sha256,
                content_digest: &wire.content_digest,
                expected_content_digest: &expected,
            },
            SAFETY_REPORT_SCHEMA,
            "safety-report",
            now,
        )?;
        if wire.content.envelope.visibility != VisibilityDefault::RestrictedSafety
            || wire.content.envelope.portability != PortabilityDefault::RestrictedSafety
        {
            return Err(EvidenceContractError::SafetyReportNotRestricted);
        }
        require_justification(&wire.content.justification)?;
        if wire.content.corroborations.len() > MAX_SAFETY_CORROBORATIONS {
            return Err(EvidenceContractError::ExcessiveCollection {
                artifact: "safety-report",
                field: "corroborations",
            });
        }
        let mut seen = BTreeSet::new();
        for corroboration in &wire.content.corroborations {
            require_digest(&corroboration.evidence_sha256)?;
            if corroboration.source_handle == wire.content.envelope.actor_handle {
                return Err(EvidenceContractError::SelfCorroboration);
            }
            if !seen.insert(corroboration.source_handle.clone()) {
                return Err(EvidenceContractError::DuplicateCorroboration);
            }
        }
        Ok(Self(wire))
    }

    pub fn wire(&self) -> &SafetyReportWire {
        &self.0
    }

    pub fn fingerprint(&self) -> Result<String, EvidenceContractError> {
        digest_of_value(&self.0)
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PortableClaimContent {
    pub portable_claim_id: PortableClaimId,
    pub envelope: EvidenceEnvelope,
    pub subject_handle: MembershipHandle,
    pub purpose: RegisteredPurposeId,
    pub meaning: VouchMeaning,
    #[serde(default)]
    pub registered_meaning_id: Option<RegisteredClaimId>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PortableClaimWire {
    pub schema_version: String,
    pub content: PortableClaimContent,
    pub signature_sha256: String,
    pub content_digest: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PortableClaim(PortableClaimWire);

impl PortableClaim {
    /// Admit one portable claim. The `signature_sha256` field is format-verified only; admission
    /// never authenticates the actor. Keying and signature verification are deferred to Phase 3,
    /// so an admitted portable claim proves nothing about who produced it.
    pub fn admit(wire: PortableClaimWire, now: u64) -> Result<Self, EvidenceContractError> {
        let expected = digest_of_value(&wire.content)?;
        verify_admission(
            AdmissionProof {
                schema_version: &wire.schema_version,
                envelope: &wire.content.envelope,
                signature_sha256: &wire.signature_sha256,
                content_digest: &wire.content_digest,
                expected_content_digest: &expected,
            },
            PORTABLE_CLAIM_SCHEMA,
            "portable-claim",
            now,
        )?;
        if wire.content.envelope.portability != PortabilityDefault::PortablePassportEvidence {
            return Err(EvidenceContractError::PortableClaimNotPortable);
        }
        if wire.content.envelope.actor_handle == wire.content.subject_handle {
            return Err(EvidenceContractError::SelfIssuedClaim);
        }
        let registered = wire.content.registered_meaning_id.is_some();
        if (wire.content.meaning == VouchMeaning::RegisteredClaimType) != registered {
            return Err(EvidenceContractError::MeaningRegistrationMismatch);
        }
        Ok(Self(wire))
    }

    pub fn wire(&self) -> &PortableClaimWire {
        &self.0
    }

    pub fn fingerprint(&self) -> Result<String, EvidenceContractError> {
        digest_of_value(&self.0)
    }
}

/// The successor record a correction names. Erasure and withdrawal carry no successor; a
/// correction must.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SuccessorRef {
    pub record: EvidenceRecordRef,
    pub content_digest: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceLifecycleTransitionContent {
    pub transition_id: TransitionId,
    pub actor_handle: MembershipHandle,
    pub idempotency_key: IdempotencyKey,
    pub key_epoch: u64,
    pub target: EvidenceRecordRef,
    pub kind: TransitionKind,
    pub predecessor_digest: String,
    #[serde(default)]
    pub justification: Option<String>,
    #[serde(default)]
    pub successor: Option<SuccessorRef>,
    pub occurred_at: u64,
    pub expires_at: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceLifecycleTransitionWire {
    pub schema_version: String,
    pub content: EvidenceLifecycleTransitionContent,
    pub signature_sha256: String,
    pub content_digest: String,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LedgerRecordState {
    pub(crate) status: LifecycleStatus,
    pub(crate) content_digest: String,
    pub(crate) tenant_id: TenantId,
    /// The record envelope's application. It scopes the delivery identity of every
    /// transition that targets the record.
    pub(crate) application_id: ApplicationId,
    /// The application whose workload submitted this record; `None` for an operator's record.
    pub(crate) submitted_by: Option<ApplicationId>,
    pub(crate) actor_handle: MembershipHandle,
    pub(crate) expires_at: u64,
    /// Internal re-entry counter, never carried on the wire. Bounded by [`MAX_RE_ENTRIES`].
    pub(crate) re_entries: u64,
    /// The handle that filed this record's open dispute. A withdrawal leaves the dispute open; a
    /// stored appeal ended it.
    pub(crate) disputing_handle: Option<MembershipHandle>,
    /// The record that corrected this one.
    pub(crate) corrected_by: Option<EvidenceRecordRef>,
    /// Who submitted each record that was disputed when it was corrected and that this record
    /// replaces, directly or through others. Every record in [`Self::corrected_by`] order after
    /// this one carries at least the same submitters. Whatever ends such a dispute must also
    /// clear it from every record that follows.
    pub(crate) replaces_disputed_of: BTreeSet<Option<ApplicationId>>,
    /// Per-record lifecycle revision. Starts at 0 on first admission and advances by one on
    /// every successful transition. It is not a tenant partition or a wire field.
    pub(crate) lifecycle_revision: u64,
}

impl LedgerRecordState {
    /// Whether a dispute about an earlier record holds this one too. It holds only records of the
    /// submitter whose record was disputed: a correction never takes another's record out.
    fn held(&self) -> bool {
        self.replaces_disputed_of.contains(&self.submitted_by)
    }
}

#[cfg(test)]
thread_local! {
    /// Records visited by [`UnifiedEvidenceLedger::hold_successors`] on this thread.
    static HOLD_STEPS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// One delivery identity: the scope an idempotency key is unique in.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct DeliveryIdentity {
    pub(crate) tenant_id: TenantId,
    pub(crate) application_id: ApplicationId,
    pub(crate) key_epoch: u64,
    pub(crate) idempotency_key: IdempotencyKey,
}

impl DeliveryIdentity {
    pub(crate) fn of_envelope(envelope: &EvidenceEnvelope) -> Self {
        Self {
            tenant_id: envelope.tenant_id.clone(),
            application_id: envelope.application_id.clone(),
            key_epoch: envelope.key_epoch,
            idempotency_key: envelope.idempotency_key.clone(),
        }
    }

    /// A transition's identity: the target record's tenant and application.
    pub(crate) fn of_transition(
        target: &LedgerRecordState,
        content: &EvidenceLifecycleTransitionContent,
    ) -> Self {
        Self {
            tenant_id: target.tenant_id.clone(),
            application_id: target.application_id.clone(),
            key_epoch: content.key_epoch,
            idempotency_key: content.idempotency_key.clone(),
        }
    }
}

/// The accountable in-memory admission view for Phase 2. It tracks idempotency identity, record
/// lifecycle status, and dependency identity so duplicate delivery and copied evidence can never
/// multiply influence. It is not persistence: Phase 3 owns the authoritative ledger.
///
/// Record identity (`EvidenceRecordRef`) is immutable and **not tenant-scoped**: the same typed
/// identifier cannot be re-admitted under a fresh delivery key, key epoch, or tenant, and a
/// duplicate delivery never resets a terminal lifecycle back to Active. Delivery identity is
/// the tuple `(tenant_id, application_id, key_epoch, idempotency_key)` for idempotency of one
/// submission: a record's application is its envelope's, a transition's is its target record's,
/// so two applications of one tenant never share an idempotency key. This type does not isolate
/// tenants; identical local IDs collide. The durable store remains the live HTTP fence.
///
/// Backed by [`CowMap`]/[`CowSet`] at [`Depth::Two`] so a probe clone in admission and lifecycle
/// transitions shares every shard. It also copies the keys touched since the last
/// `settle`, so a view is settled before it is installed.
#[derive(Clone, Debug, PartialEq)]
pub struct UnifiedEvidenceLedger {
    deliveries: CowMap<DeliveryIdentity, String>,
    records: CowMap<EvidenceRecordRef, LedgerRecordState>,
    dependencies: CowSet<UpstreamFactId>,
}

impl Default for UnifiedEvidenceLedger {
    fn default() -> Self {
        Self::new()
    }
}

impl UnifiedEvidenceLedger {
    pub fn new() -> Self {
        Self {
            deliveries: CowMap::with_depth(Depth::Two),
            records: CowMap::with_depth(Depth::Two),
            dependencies: CowSet::with_depth(Depth::Two),
        }
    }

    /// Forget which keys were touched. Nothing reads them: the ledger is rebuilt from the
    /// store, never written from this view. Kept, they are copied by every probe clone.
    pub(crate) fn settle(&mut self) {
        self.deliveries.take_dirty();
        self.records.take_dirty();
        self.dependencies.take_dirty();
    }

    #[cfg(test)]
    pub(crate) fn is_settled(&self) -> bool {
        !self.deliveries.has_dirty() && !self.records.has_dirty() && !self.dependencies.has_dirty()
    }

    pub fn deliver_event(
        &mut self,
        wire: TypedInteractionEventWire,
        now: u64,
    ) -> Result<DeliveryOutcome, EvidenceContractError> {
        let event = TypedInteractionEvent::admit(wire, now)?;
        let wire = event.wire();
        let outcome = self.admit_new_record(
            EvidenceRecordRef::Event(wire.content.event_id.clone()),
            &wire.content.envelope,
            &wire.content_digest,
        )?;
        if outcome == DeliveryOutcome::Accepted {
            self.dependencies.insert(wire.content.upstream_fact.clone());
        }
        Ok(outcome)
    }

    pub fn deliver_assessment(
        &mut self,
        wire: AssessmentWire,
        now: u64,
    ) -> Result<DeliveryOutcome, EvidenceContractError> {
        let assessment = Assessment::admit(wire, now)?;
        let wire = assessment.wire();
        let outcome = self.admit_new_record(
            EvidenceRecordRef::Assessment(wire.content.assessment_id.clone()),
            &wire.content.envelope,
            &wire.content_digest,
        )?;
        if outcome == DeliveryOutcome::Accepted {
            self.dependencies.insert(wire.content.upstream_fact.clone());
        }
        Ok(outcome)
    }

    pub fn admit_outcome(
        &mut self,
        wire: OutcomeWire,
        now: u64,
    ) -> Result<DeliveryOutcome, EvidenceContractError> {
        let outcome_record = Outcome::admit(wire, now)?;
        let wire = outcome_record.wire();
        let outcome = self.admit_new_record(
            EvidenceRecordRef::Outcome(wire.content.outcome_id.clone()),
            &wire.content.envelope,
            &wire.content_digest,
        )?;
        if outcome == DeliveryOutcome::Accepted {
            self.dependencies.insert(wire.content.upstream_fact.clone());
        }
        Ok(outcome)
    }

    pub fn admit_boundary_action(
        &mut self,
        wire: BoundaryActionWire,
        now: u64,
    ) -> Result<DeliveryOutcome, EvidenceContractError> {
        let action = BoundaryAction::admit(wire, now)?;
        let wire = action.wire();
        self.admit_new_record(
            EvidenceRecordRef::BoundaryAction(wire.content.boundary_action_id.clone()),
            &wire.content.envelope,
            &wire.content_digest,
        )
    }

    pub fn admit_safety_report(
        &mut self,
        wire: SafetyReportWire,
        now: u64,
    ) -> Result<DeliveryOutcome, EvidenceContractError> {
        let report = SafetyReport::admit(wire, now)?;
        let wire = report.wire();
        self.admit_new_record(
            EvidenceRecordRef::SafetyReport(wire.content.safety_report_id.clone()),
            &wire.content.envelope,
            &wire.content_digest,
        )
    }

    pub fn admit_portable_claim(
        &mut self,
        wire: PortableClaimWire,
        now: u64,
    ) -> Result<DeliveryOutcome, EvidenceContractError> {
        let claim = PortableClaim::admit(wire, now)?;
        let wire = claim.wire();
        self.admit_new_record(
            EvidenceRecordRef::PortableClaim(wire.content.portable_claim_id.clone()),
            &wire.content.envelope,
            &wire.content_digest,
        )
    }

    /// Admit a resolution connecting an outcome to an assessment. An assessment, vote, or report
    /// cannot improve the weight applied to itself, so the resolving authority must be distinct
    /// from both the assessment actor and the outcome actor, and both targets must remain live
    /// and active at the evaluated instant.
    pub fn resolve(
        &mut self,
        wire: ResolutionWire,
        now: u64,
    ) -> Result<Resolution, EvidenceContractError> {
        self.resolve_under(wire, now, SubmissionAuthority::Operator)
    }

    /// [`Self::resolve`] under an explicit submitting authority.
    ///
    /// The resolver must differ from the outcome's actor because that rule stops members
    /// validating themselves. It is relaxed only when the resolver and the outcome's actor are
    /// both the application's own platform handle on a workload submission: the platform is
    /// the declared authority in its own application and may record an outcome and the
    /// resolution that names it (`docs/plans/2026-11-10-platform-trust-api.md` §4, "The
    /// platform handle in the evidence rules"). The resolver must still differ from the
    /// assessment's actor, so the platform never resolves an assessment it authored.
    pub fn resolve_under(
        &mut self,
        wire: ResolutionWire,
        now: u64,
        authority: SubmissionAuthority,
    ) -> Result<Resolution, EvidenceContractError> {
        let resolution = Resolution::admit(wire, now)?;
        let wire = resolution.wire();
        match self.delivery_binding(&DeliveryIdentity::of_envelope(&wire.content.envelope)) {
            Some(bound) if bound == wire.content_digest.as_str() => return Ok(resolution),
            Some(_) => return Err(EvidenceContractError::IdempotencyConflict),
            None => {}
        }
        let record = EvidenceRecordRef::Resolution(wire.content.resolution_id.clone());
        if self.records.contains_key(&record) {
            return Err(EvidenceContractError::ImmutableRecordIdentity);
        }
        let assessment_ref = EvidenceRecordRef::Assessment(wire.content.assessment_id.clone());
        let outcome_ref = EvidenceRecordRef::Outcome(wire.content.outcome_id.clone());
        let assessment = self.require_live_active(&assessment_ref, now)?;
        let outcome_state = self.require_live_active(&outcome_ref, now)?;
        let envelope = &wire.content.envelope;
        let resolver = &envelope.actor_handle;
        let platform_outcome = authority == SubmissionAuthority::Workload
            && *resolver == platform_handle_of(&envelope.tenant_id, &envelope.application_id);
        if *resolver == assessment.actor_handle
            || (*resolver == outcome_state.actor_handle && !platform_outcome)
        {
            return Err(EvidenceContractError::ResolutionAuthorityNotPlural);
        }
        let delivery =
            self.admit_new_record(record, &wire.content.envelope, &wire.content_digest)?;
        debug_assert_eq!(delivery, DeliveryOutcome::Accepted);
        Ok(resolution)
    }

    /// Apply one lifecycle transition. Corrections, withdrawals, disputes, appeals, revocations,
    /// erasures, and re-entries are new records with exact predecessor/successor lineage; they do
    /// not edit history in place. The `signature_sha256` field is format-verified only; admission
    /// never authenticates the actor. Keying and signature verification are deferred to Phase 3.
    ///
    /// Delivery identity is the target's `(tenant_id, application_id)` with the transition's
    /// `(key_epoch, idempotency_key)`. A byte-identical redelivery
    /// is an idempotent no-op: it returns the record's unchanged status and never mutates state
    /// again, so duplicate delivery cannot multiply influence or re-run a transition.
    pub fn apply_transition(
        &mut self,
        wire: EvidenceLifecycleTransitionWire,
        now: u64,
    ) -> Result<LifecycleStatus, EvidenceContractError> {
        self.apply_transition_under(wire, now, SubmissionAuthority::Operator)
    }

    /// [`Self::apply_transition`] under an explicit submitting authority: the target
    /// application's platform handle ([`platform_handle_of`]) may be the transition's actor only
    /// on a workload submission.
    pub fn apply_transition_under(
        &mut self,
        wire: EvidenceLifecycleTransitionWire,
        now: u64,
        authority: SubmissionAuthority,
    ) -> Result<LifecycleStatus, EvidenceContractError> {
        self.apply(wire, now, authority, &[])
    }

    /// Apply a transition that was admitted before: one the store holds, or an erasure from the
    /// removals list. Such an erasure wins over whatever became of the record in a database that
    /// did not know it, so it also ends a corrected or revoked record. Every other rule holds.
    pub(crate) fn apply_admitted_transition(
        &mut self,
        wire: EvidenceLifecycleTransitionWire,
        now: u64,
        authority: SubmissionAuthority,
    ) -> Result<LifecycleStatus, EvidenceContractError> {
        self.apply(
            wire,
            now,
            authority,
            &[LifecycleStatus::Corrected, LifecycleStatus::Revoked],
        )
    }

    /// `also_erasable` are the statuses an erasure may end besides those of its rule.
    fn apply(
        &mut self,
        wire: EvidenceLifecycleTransitionWire,
        now: u64,
        authority: SubmissionAuthority,
        also_erasable: &[LifecycleStatus],
    ) -> Result<LifecycleStatus, EvidenceContractError> {
        require_schema(
            &wire.schema_version,
            EVIDENCE_LIFECYCLE_TRANSITION_SCHEMA,
            "evidence-lifecycle-transition",
        )?;
        require_lifecycle(
            wire.content.occurred_at,
            wire.content.expires_at,
            now,
            "evidence-lifecycle-transition",
        )?;
        require_digest(&wire.signature_sha256)?;
        require_digest(&wire.content_digest)?;
        let expected = digest_of_value(&wire.content)?;
        if wire.content_digest != expected {
            return Err(EvidenceContractError::ContentDigestMismatch);
        }
        require_digest(&wire.content.predecessor_digest)?;
        if let Some(justification) = &wire.content.justification {
            require_justification(justification)?;
        }

        let content = &wire.content;
        // Resolve the target's delivery scope and current status first. A byte-identical
        // redelivery under the same delivery identity is an idempotent no-op: return the
        // unchanged status without mutating, so duplicate delivery never re-runs the transition.
        let (delivery, current_status) = {
            let state = self
                .records
                .get(&content.target)
                .ok_or(EvidenceContractError::UnknownRecord)?;
            require_platform_handle_placement(
                &state.tenant_id,
                &state.application_id,
                &content.actor_handle,
                &[],
                authority,
            )?;
            (
                DeliveryIdentity::of_transition(state, content),
                state.status,
            )
        };
        // Delivery disposition is decided READ-ONLY here. Registering the delivery before the
        // lifecycle/predecessor/state-machine checks below would let a REFUSED transition leave a
        // binding behind; rebuild's deferred multi-pass replay would then see that binding and
        // report a corrupt ledger. Refusal must be side-effect-free, so the binding is only
        // checked here and registered on the success path, mirroring `resolve`'s ordering.
        match self.delivery_binding(&delivery) {
            Some(bound) if bound == wire.content_digest => return Ok(current_status),
            Some(_) => return Err(EvidenceContractError::IdempotencyConflict),
            None => {}
        }

        let next = {
            let state = self
                .records
                .get(&content.target)
                .ok_or(EvidenceContractError::UnknownRecord)?;
            // Expiry ends the record's validity period, not the right to contest or repair it
            // (`knowledge/evidence/claim-lifecycle.md`, "State interaction"). A stored appeal
            // still answers a dispute. Only re-entry is refused: its author withdrew the record, and
            // may not bring it back once it has lapsed.
            if content.kind == TransitionKind::ReEntry && has_expired(state.expires_at, now) {
                return Err(EvidenceContractError::OutsideLifecycle {
                    artifact: "evidence-record",
                });
            }
            if state.content_digest != content.predecessor_digest {
                return Err(EvidenceContractError::PredecessorDigestMismatch);
            }
            let (allowed, next, successor_rule, actor_rule) = transition_rule(content.kind);
            match actor_rule {
                TransitionActorRule::RecordActor => {
                    if content.actor_handle != state.actor_handle {
                        return Err(EvidenceContractError::TransitionAuthorityMismatch);
                    }
                }
                TransitionActorRule::Plural => {
                    if content.actor_handle == state.actor_handle {
                        return Err(EvidenceContractError::TransitionAuthorityMismatch);
                    }
                    // An appeal must be plural: the appealing handle may not be the handle that
                    // moved the record to Disputed, or any account could un-dispute its own claim.
                    if content.kind == TransitionKind::Appeal
                        && state.disputing_handle.as_ref() == Some(&content.actor_handle)
                    {
                        return Err(EvidenceContractError::TransitionAuthorityMismatch);
                    }
                }
                TransitionActorRule::AnyActor => {}
            }
            let erasable =
                content.kind == TransitionKind::Erasure && also_erasable.contains(&state.status);
            if !allowed.contains(&state.status) && !erasable {
                return Err(EvidenceContractError::TransitionForbidden);
            }
            // Withdrawal and re-entry cannot be cycled to multiply influence: the governed
            // re-entry budget admits re-entry only MAX_RE_ENTRIES times.
            if content.kind == TransitionKind::ReEntry && state.re_entries >= MAX_RE_ENTRIES as u64
            {
                return Err(EvidenceContractError::ReEntryBudgetExhausted);
            }
            match successor_rule {
                SuccessorRule::Required => {
                    let Some(successor) = &content.successor else {
                        return Err(EvidenceContractError::TransitionLineageMismatch);
                    };
                    require_digest(&successor.content_digest)?;
                    // The successor lineage is grounded in the ledger: the named record must exist
                    // and its stored content digest must bind the declared successor digest, so a
                    // phantom or mismatched successor is refused.
                    let successor_state = self
                        .records
                        .get(&successor.record)
                        .ok_or(EvidenceContractError::TransitionLineageMismatch)?;
                    if successor_state.content_digest != successor.content_digest {
                        return Err(EvidenceContractError::TransitionLineageMismatch);
                    }
                }
                SuccessorRule::Forbidden => {
                    if content.successor.is_some() {
                        return Err(EvidenceContractError::TransitionLineageMismatch);
                    }
                }
            }
            next
        };
        // Every precondition passed: register the delivery and mutate state. Nothing before this
        // point had a side effect, so a refusal anywhere above left the view exactly as it was.
        self.register_delivery(delivery, &wire.content_digest)?;
        let state = self
            .records
            .get_mut(&content.target)
            .ok_or(EvidenceContractError::UnknownRecord)?;
        let mut disputed_of = BTreeSet::new();
        if content.kind == TransitionKind::Correction {
            disputed_of.clone_from(&state.replaces_disputed_of);
            if state.status == LifecycleStatus::Disputed {
                disputed_of.insert(state.submitted_by.clone());
            }
        }
        state.status = next;
        state.lifecycle_revision = state.lifecycle_revision.saturating_add(1);
        if content.kind == TransitionKind::ReEntry {
            state.re_entries += 1;
        }
        if content.kind == TransitionKind::Dispute {
            state.disputing_handle = Some(content.actor_handle.clone());
        }
        if content.kind == TransitionKind::Appeal {
            state.disputing_handle = None;
        }
        if let Some(successor) = &content.successor {
            state.corrected_by = Some(successor.record.clone());
            self.hold_successors(&successor.record, disputed_of);
        }
        Ok(next)
    }

    /// Mark `first` and every record that already replaced it, in turn, as replacing a disputed
    /// record of each submitter in `disputed_of`. The records after a marked one are marked
    /// already, so each walk stops there: over the whole history a record is marked at most once
    /// per submitter, whatever the number and order of the corrections.
    fn hold_successors(
        &mut self,
        first: &EvidenceRecordRef,
        disputed_of: BTreeSet<Option<ApplicationId>>,
    ) {
        for submitter in disputed_of {
            let mut next = Some(first.clone());
            while let Some(record) = next.take() {
                #[cfg(test)]
                HOLD_STEPS.set(HOLD_STEPS.get() + 1);
                let marked =
                    |state: &LedgerRecordState| state.replaces_disputed_of.contains(&submitter);
                if self.records.get(&record).is_none_or(marked) {
                    break;
                }
                if let Some(state) = self.records.get_mut(&record) {
                    state.replaces_disputed_of.insert(submitter.clone());
                    next = state.corrected_by.clone();
                }
            }
        }
    }

    /// Whether `content` corrects a record that an open dispute holds to one that its submitter
    /// did not submit, or that does not exist. The dispute could not hold that successor, so the
    /// fact would count again, whoever signs the correction.
    pub(crate) fn corrects_past_a_dispute(
        &self,
        content: &EvidenceLifecycleTransitionContent,
    ) -> bool {
        let (Some(target), Some(successor)) =
            (self.records.get(&content.target), &content.successor)
        else {
            return false;
        };
        content.kind == TransitionKind::Correction
            && (target.status == LifecycleStatus::Disputed || target.held())
            && self
                .records
                .get(&successor.record)
                .is_none_or(|state| state.submitted_by != target.submitted_by)
    }

    /// The status `record` has for a trust opinion. An Active record that replaces a disputed one
    /// is Disputed there: it stays out, and counts as left out, until the dispute ends.
    pub(crate) fn opinion_status(&self, record: &EvidenceRecordRef) -> Option<LifecycleStatus> {
        self.records.get(record).map(|state| match state.status {
            LifecycleStatus::Active if state.held() => LifecycleStatus::Disputed,
            status => status,
        })
    }

    /// Whether a new `kind` transition would let a disputed record count again. That belongs to
    /// the person who filed the dispute or to the independent reviewer, and neither signs
    /// transitions. Stored history, written under the earlier rule, still replays.
    pub(crate) fn lifts_an_open_dispute(
        &self,
        target: &EvidenceRecordRef,
        kind: TransitionKind,
    ) -> bool {
        matches!(kind, TransitionKind::Appeal | TransitionKind::ReEntry)
            && self
                .records
                .get(target)
                .is_some_and(|state| state.disputing_handle.is_some())
    }

    pub fn status(&self, record: &EvidenceRecordRef) -> Option<LifecycleStatus> {
        self.records.get(record).map(|state| state.status)
    }

    // ------------------------------------------------------------------
    // Phase 3 rebuild seams.
    //
    // Authoritative persistence (Phase 3) rebuilds this admission view by revalidating stored
    // records and replaying stored transitions. Erased records lost their wire content by
    // design, so their admission coordinates are restored from the non-reconstructing
    // tombstone instead. These seams are crate-internal: they add no public mutation path and
    // no admission rule is relaxed — a restore that does not match stored truth is refused by
    // the rebuild's cross-checks, never silently absorbed.
    // ------------------------------------------------------------------

    /// Name the application whose workload submitted an admitted record.
    pub(crate) fn set_submitter(&mut self, record: &EvidenceRecordRef, application: ApplicationId) {
        if let Some(state) = self.records.get_mut(record) {
            state.submitted_by = Some(application);
        }
    }

    /// Restore one record state exactly as supplied. Used only when rebuilding an erased
    /// record from its tombstone; the lifecycle transitions that follow are still replayed.
    pub(crate) fn restore_record(&mut self, record: EvidenceRecordRef, state: LedgerRecordState) {
        self.records.insert(record, state);
    }

    /// Restore one delivery binding. Used only when rebuilding an erased record whose wire
    /// content no longer exists to re-register it: the binding survives erasure in the store,
    /// and the view must agree so a redelivery stays a duplicate, never a resurrection.
    pub(crate) fn restore_delivery(&mut self, delivery: DeliveryIdentity, content_digest: String) {
        self.deliveries.insert(delivery, content_digest);
    }

    /// Restore one upstream dependency identity from a tombstone. Copied deliveries sharing
    /// the fact still collapse to one dependency because the set is keyed by identity.
    pub(crate) fn restore_dependency(&mut self, fact: UpstreamFactId) {
        self.dependencies.insert(fact);
    }

    /// Whether the ledger already knows this upstream dependency. Phase 3 grounds declared
    /// independence dependencies in it: a fabricated dependency is refused, not believed.
    pub(crate) fn contains_dependency(&self, fact: &UpstreamFactId) -> bool {
        self.dependencies.contains(fact)
    }

    /// The digest one delivery identity is bound to, if any. Phase 3 checks this before
    /// persisting so duplicate and conflicting deliveries are decided identically to Phase 2.
    pub(crate) fn delivery_binding(&self, delivery: &DeliveryIdentity) -> Option<&str> {
        self.deliveries.get(delivery).map(|digest| digest.as_str())
    }

    /// The complete internal state of one record, for tombstone construction and rebuild
    /// cross-checks. Never exposed outside the crate.
    pub(crate) fn record_state(&self, record: &EvidenceRecordRef) -> Option<&LedgerRecordState> {
        self.records.get(record)
    }

    /// Number of bound delivery identities. The rebuild cross-check requires this to equal
    /// the number of stored rows, because every binding outlives its record.
    pub(crate) fn delivery_count(&self) -> usize {
        self.deliveries.len()
    }

    /// Number of records in the view, for rebuild cross-checks against stored rows.
    pub(crate) fn record_count(&self) -> usize {
        self.records.len()
    }

    /// Current in-memory lifecycle revision. Persistence passes it to the store as an expected
    /// value; only the store can enforce the durable compare-and-swap fence.
    pub(crate) fn lifecycle_revision(&self, record: &EvidenceRecordRef) -> Option<u64> {
        self.records
            .get(record)
            .map(|state| state.lifecycle_revision)
    }

    /// Admit a new record under immutable identity. Duplicate delivery of the same content is
    /// an idempotent no-op. A fresh delivery of an already-admitted record identity is refused
    /// without consuming the new delivery identity, so a rejected insert cannot burn a key.
    fn admit_new_record(
        &mut self,
        record: EvidenceRecordRef,
        envelope: &EvidenceEnvelope,
        content_digest: &str,
    ) -> Result<DeliveryOutcome, EvidenceContractError> {
        let delivery = DeliveryIdentity::of_envelope(envelope);
        match self.delivery_binding(&delivery) {
            Some(bound) if bound == content_digest => Ok(DeliveryOutcome::DuplicateDelivery),
            Some(_) => Err(EvidenceContractError::IdempotencyConflict),
            None => {
                if self.records.contains_key(&record) {
                    return Err(EvidenceContractError::ImmutableRecordIdentity);
                }
                let outcome = self.register_delivery(delivery, content_digest)?;
                debug_assert_eq!(outcome, DeliveryOutcome::Accepted);
                self.insert_record(record, envelope, content_digest);
                Ok(DeliveryOutcome::Accepted)
            }
        }
    }

    fn register_delivery(
        &mut self,
        identity: DeliveryIdentity,
        content_digest: &str,
    ) -> Result<DeliveryOutcome, EvidenceContractError> {
        match self.deliveries.get(&identity) {
            Some(existing) if existing == content_digest => Ok(DeliveryOutcome::DuplicateDelivery),
            Some(_) => Err(EvidenceContractError::IdempotencyConflict),
            None => {
                self.deliveries.insert(identity, content_digest.to_owned());
                Ok(DeliveryOutcome::Accepted)
            }
        }
    }

    fn insert_record(
        &mut self,
        record: EvidenceRecordRef,
        envelope: &EvidenceEnvelope,
        content_digest: &str,
    ) {
        self.records.insert(
            record,
            LedgerRecordState {
                status: LifecycleStatus::Active,
                content_digest: content_digest.to_owned(),
                tenant_id: envelope.tenant_id.clone(),
                application_id: envelope.application_id.clone(),
                submitted_by: None,
                actor_handle: envelope.actor_handle.clone(),
                expires_at: envelope.expires_at,
                re_entries: 0,
                disputing_handle: None,
                corrected_by: None,
                replaces_disputed_of: BTreeSet::new(),
                lifecycle_revision: 0,
            },
        );
    }

    fn require_live_active(
        &self,
        record: &EvidenceRecordRef,
        now: u64,
    ) -> Result<&LedgerRecordState, EvidenceContractError> {
        let state = self
            .records
            .get(record)
            .ok_or(EvidenceContractError::UnknownRecord)?;
        if has_expired(state.expires_at, now) {
            return Err(EvidenceContractError::OutsideLifecycle {
                artifact: "evidence-record",
            });
        }
        if state.status != LifecycleStatus::Active {
            return Err(EvidenceContractError::RecordNotActive);
        }
        Ok(state)
    }
}

#[derive(Clone, Copy)]
enum TransitionActorRule {
    RecordActor,
    Plural,
    AnyActor,
}

#[derive(Clone, Copy)]
enum SuccessorRule {
    Required,
    Forbidden,
}

fn transition_rule(
    kind: TransitionKind,
) -> (
    &'static [LifecycleStatus],
    LifecycleStatus,
    SuccessorRule,
    TransitionActorRule,
) {
    use LifecycleStatus as Status;
    use TransitionActorRule as Actor;
    use TransitionKind as Kind;
    match kind {
        Kind::Correction => (
            &[Status::Active, Status::Disputed],
            Status::Corrected,
            SuccessorRule::Required,
            Actor::RecordActor,
        ),
        Kind::Withdrawal => (
            &[Status::Active, Status::Disputed],
            Status::Withdrawn,
            SuccessorRule::Forbidden,
            Actor::RecordActor,
        ),
        Kind::Dispute => (
            &[Status::Active],
            Status::Disputed,
            SuccessorRule::Forbidden,
            Actor::AnyActor,
        ),
        Kind::Appeal => (
            &[Status::Disputed],
            Status::Active,
            SuccessorRule::Forbidden,
            Actor::Plural,
        ),
        Kind::Revocation => (
            &[Status::Active, Status::Disputed],
            Status::Revoked,
            SuccessorRule::Forbidden,
            Actor::Plural,
        ),
        Kind::Erasure => (
            &[Status::Active, Status::Disputed, Status::Withdrawn],
            Status::Erased,
            SuccessorRule::Forbidden,
            Actor::Plural,
        ),
        Kind::ReEntry => (
            &[Status::Withdrawn],
            Status::Active,
            SuccessorRule::Forbidden,
            Actor::RecordActor,
        ),
    }
}

/// The digest-bound proof every evidence wire presents at admission.
struct AdmissionProof<'a> {
    schema_version: &'a str,
    envelope: &'a EvidenceEnvelope,
    signature_sha256: &'a str,
    content_digest: &'a str,
    expected_content_digest: &'a str,
}

fn verify_admission(
    proof: AdmissionProof<'_>,
    expected_schema: &str,
    artifact: &'static str,
    now: u64,
) -> Result<(), EvidenceContractError> {
    require_schema(proof.schema_version, expected_schema, artifact)?;
    require_lifecycle(
        proof.envelope.occurred_at,
        proof.envelope.expires_at,
        now,
        artifact,
    )?;
    require_digest(proof.signature_sha256)?;
    require_digest(proof.content_digest)?;
    if proof.content_digest != proof.expected_content_digest {
        return Err(EvidenceContractError::ContentDigestMismatch);
    }
    if proof.envelope.contexts.is_empty() {
        return Err(EvidenceContractError::EmptyCollection {
            artifact,
            field: "contexts",
        });
    }
    if proof.envelope.contexts.len() > MAX_EVIDENCE_CONTEXTS {
        return Err(EvidenceContractError::ExcessiveCollection {
            artifact,
            field: "contexts",
        });
    }
    Ok(())
}

fn require_schema(
    actual: &str,
    expected: &str,
    artifact: &'static str,
) -> Result<(), EvidenceContractError> {
    if actual == expected {
        Ok(())
    } else {
        Err(EvidenceContractError::UnknownSchema { artifact })
    }
}

/// The one expiry rule: `expires_at` is the exclusive end of the validity period, so a record is
/// valid while `now < expires_at`.
pub(crate) const fn has_expired(expires_at: u64, now: u64) -> bool {
    now >= expires_at
}

fn require_lifecycle(
    effective_at: u64,
    expires_at: u64,
    now: u64,
    artifact: &'static str,
) -> Result<(), EvidenceContractError> {
    if effective_at >= expires_at {
        return Err(EvidenceContractError::InvalidLifecycle { artifact });
    }
    if now < effective_at || has_expired(expires_at, now) {
        return Err(EvidenceContractError::OutsideLifecycle { artifact });
    }
    Ok(())
}

pub(crate) fn require_digest(value: &str) -> Result<(), EvidenceContractError> {
    if ratahq_canonical::is_sha256_digest(value) {
        Ok(())
    } else {
        Err(EvidenceContractError::MalformedDigest)
    }
}

fn require_justification(value: &str) -> Result<(), EvidenceContractError> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_JUSTIFICATION_BYTES {
        return Err(EvidenceContractError::InvalidJustification);
    }
    Ok(())
}

/// An evidence source cannot direct an assessment or outcome at itself. Mirrors the
/// [`EvidenceContractError::SelfIssuedClaim`] refusal on portable claims.
fn require_not_self_directed(
    actor_handle: &MembershipHandle,
    subject_handle: &MembershipHandle,
) -> Result<(), EvidenceContractError> {
    if actor_handle == subject_handle {
        return Err(EvidenceContractError::SelfDirectedEvidence);
    }
    Ok(())
}

pub(crate) fn validate_identifier(
    field: &'static str,
    value: &str,
) -> Result<(), EvidenceContractError> {
    match identifier_defect(value) {
        Some(reason) => Err(EvidenceContractError::InvalidIdentifier { field, reason }),
        None => Ok(()),
    }
}

fn digest_of_value<T: Serialize>(value: &T) -> Result<String, EvidenceContractError> {
    let bytes = serde_json::to_vec(value)
        .map_err(|error| EvidenceContractError::Serialization(error.to_string()))?;
    Ok(ratahq_canonical::sha256_digest(&bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_000;

    fn must<T, E: fmt::Debug>(result: Result<T, E>) -> T {
        match result {
            Ok(value) => value,
            Err(error) => panic!("unexpected error: {error:?}"),
        }
    }

    fn id<T, E: fmt::Debug>(value: &str, constructor: impl FnOnce(String) -> Result<T, E>) -> T {
        must(constructor(value.to_owned()))
    }

    fn sha(seed: char) -> String {
        format!("sha256:{}", seed.to_string().repeat(64))
    }

    fn ctx_ref() -> EvidenceContextRef {
        EvidenceContextRef {
            context_id: id("testing", ContextId::new),
            vocabulary_pack_id: id("esco", VocabularyPackId::new),
            vocabulary_pack_version: 1,
        }
    }

    fn envelope_with(
        actor: &str,
        key: &str,
        visibility: VisibilityDefault,
        portability: PortabilityDefault,
    ) -> EvidenceEnvelope {
        EvidenceEnvelope {
            tenant_id: must(TenantId::new("tenant-1")),
            application_id: must(ApplicationId::new("application-1")),
            actor_handle: id(actor, MembershipHandle::new),
            idempotency_key: id(key, IdempotencyKey::new),
            key_epoch: 1,
            contexts: BTreeSet::from([ctx_ref()]),
            visibility,
            portability,
            occurred_at: 900,
            expires_at: 2_000,
        }
    }

    fn envelope(actor: &str, key: &str) -> EvidenceEnvelope {
        envelope_with(
            actor,
            key,
            VisibilityDefault::ApplicationLocal,
            PortabilityDefault::ApplicationLocal,
        )
    }

    fn event_wire(event_id: &str, actor: &str, key: &str, fact: &str) -> TypedInteractionEventWire {
        let content = TypedInteractionEventContent {
            event_id: id(event_id, EventId::new),
            envelope: envelope(actor, key),
            subject_handle: id("subject-1", MembershipHandle::new),
            room_id: id("room-1", RoomId::new),
            event_type: id("accepted-contribution", RegisteredEventType::new),
            upstream_fact: id(fact, UpstreamFactId::new),
        };
        let content_digest = must(digest_of_value(&content));
        TypedInteractionEventWire {
            schema_version: TYPED_INTERACTION_EVENT_SCHEMA.to_owned(),
            content,
            signature_sha256: sha('c'),
            content_digest,
        }
    }

    fn assessment_wire(assessment_id: &str, actor: &str, key: &str, fact: &str) -> AssessmentWire {
        let content = AssessmentContent {
            assessment_id: id(assessment_id, AssessmentId::new),
            envelope: envelope(actor, key),
            subject_handle: id("subject-1", MembershipHandle::new),
            meaning: AssessmentMeaning::Observation,
            direction: AssessmentDirection::Favorable,
            upstream_fact: id(fact, UpstreamFactId::new),
        };
        let content_digest = must(digest_of_value(&content));
        AssessmentWire {
            schema_version: ASSESSMENT_SCHEMA.to_owned(),
            content,
            signature_sha256: sha('c'),
            content_digest,
        }
    }

    fn outcome_wire(outcome_id: &str, actor: &str, key: &str, fact: &str) -> OutcomeWire {
        let content = OutcomeContent {
            outcome_id: id(outcome_id, OutcomeId::new),
            envelope: envelope(actor, key),
            subject_handle: id("subject-1", MembershipHandle::new),
            outcome_type: id("commitment-delivered", OutcomeTypeId::new),
            upstream_fact: id(fact, UpstreamFactId::new),
            assessed_record: None,
        };
        let content_digest = must(digest_of_value(&content));
        OutcomeWire {
            schema_version: OUTCOME_SCHEMA.to_owned(),
            content,
            signature_sha256: sha('c'),
            content_digest,
        }
    }

    fn resolution_wire(
        resolution_id: &str,
        actor: &str,
        key: &str,
        assessment_id: &str,
        outcome_id: &str,
    ) -> ResolutionWire {
        let content = ResolutionContent {
            resolution_id: id(resolution_id, ResolutionId::new),
            envelope: envelope(actor, key),
            assessment_id: id(assessment_id, AssessmentId::new),
            outcome_id: id(outcome_id, OutcomeId::new),
            bearing: ResolutionBearing::Corroborates,
            finding_justification: "Outcome later independently confirmed the assessment"
                .to_owned(),
        };
        let content_digest = must(digest_of_value(&content));
        ResolutionWire {
            schema_version: RESOLUTION_SCHEMA.to_owned(),
            content,
            signature_sha256: sha('c'),
            content_digest,
        }
    }

    fn boundary_wire(
        boundary_action_id: &str,
        actor: &str,
        key: &str,
        visibility: VisibilityDefault,
        portability: PortabilityDefault,
    ) -> BoundaryActionWire {
        let content = BoundaryActionContent {
            boundary_action_id: id(boundary_action_id, BoundaryActionId::new),
            envelope: envelope_with(actor, key, visibility, portability),
            target_handle: id("subject-1", MembershipHandle::new),
            action: BoundaryActionKind::Block,
        };
        let content_digest = must(digest_of_value(&content));
        BoundaryActionWire {
            schema_version: BOUNDARY_ACTION_SCHEMA.to_owned(),
            content,
            signature_sha256: sha('c'),
            content_digest,
        }
    }

    fn report_wire(
        safety_report_id: &str,
        actor: &str,
        key: &str,
        visibility: VisibilityDefault,
        portability: PortabilityDefault,
    ) -> SafetyReportWire {
        let content = SafetyReportContent {
            safety_report_id: id(safety_report_id, SafetyReportId::new),
            envelope: envelope_with(actor, key, visibility, portability),
            subject_handle: id("subject-1", MembershipHandle::new),
            justification: "Reasoned scoped cautionary claim with provenance".to_owned(),
            corroborations: Vec::new(),
        };
        let content_digest = must(digest_of_value(&content));
        SafetyReportWire {
            schema_version: SAFETY_REPORT_SCHEMA.to_owned(),
            content,
            signature_sha256: sha('c'),
            content_digest,
        }
    }

    fn claim_wire(
        portable_claim_id: &str,
        issuer: &str,
        subject: &str,
        key: &str,
        portability: PortabilityDefault,
        meaning: VouchMeaning,
        registered_meaning_id: Option<RegisteredClaimId>,
    ) -> PortableClaimWire {
        let content = PortableClaimContent {
            portable_claim_id: id(portable_claim_id, PortableClaimId::new),
            envelope: envelope_with(
                issuer,
                key,
                VisibilityDefault::PurposeBoundRecipient,
                portability,
            ),
            subject_handle: id(subject, MembershipHandle::new),
            purpose: id("capability-evidence", RegisteredPurposeId::new),
            meaning,
            registered_meaning_id,
        };
        let content_digest = must(digest_of_value(&content));
        PortableClaimWire {
            schema_version: PORTABLE_CLAIM_SCHEMA.to_owned(),
            content,
            signature_sha256: sha('c'),
            content_digest,
        }
    }

    fn transition_wire(
        actor: &str,
        key: &str,
        target: EvidenceRecordRef,
        kind: TransitionKind,
        predecessor_digest: &str,
        successor: Option<SuccessorRef>,
    ) -> EvidenceLifecycleTransitionWire {
        let content = EvidenceLifecycleTransitionContent {
            transition_id: id("transition-1", TransitionId::new),
            actor_handle: id(actor, MembershipHandle::new),
            idempotency_key: id(key, IdempotencyKey::new),
            key_epoch: 1,
            target,
            kind,
            predecessor_digest: predecessor_digest.to_owned(),
            justification: Some("Accountable lifecycle action".to_owned()),
            successor,
            occurred_at: 950,
            expires_at: 2_000,
        };
        let content_digest = must(digest_of_value(&content));
        EvidenceLifecycleTransitionWire {
            schema_version: EVIDENCE_LIFECYCLE_TRANSITION_SCHEMA.to_owned(),
            content,
            signature_sha256: sha('c'),
            content_digest,
        }
    }

    fn successor() -> SuccessorRef {
        let wire = event_wire("event-successor", "actor-successor", "delivery-s", "fact-s");
        SuccessorRef {
            record: EvidenceRecordRef::Event(wire.content.event_id.clone()),
            content_digest: wire.content_digest.clone(),
        }
    }

    fn admit_successor(ledger: &mut UnifiedEvidenceLedger) -> SuccessorRef {
        let reference = successor();
        let wire = event_wire("event-successor", "actor-successor", "delivery-s", "fact-s");
        must(ledger.deliver_event(wire, NOW));
        reference
    }

    #[test]
    fn evidence_admission_is_versioned_digest_bound_and_deterministic() {
        let event = must(TypedInteractionEvent::admit(
            event_wire("event-1", "actor-1", "delivery-1", "fact-1"),
            NOW,
        ));
        let first = must(event.fingerprint());
        let second = must(event.fingerprint());
        assert_eq!(first, second);
        assert!(first.starts_with("sha256:"));
    }

    #[test]
    fn unknown_schema_versions_and_unknown_json_fields_fail_closed() {
        let mut wire = event_wire("event-1", "actor-1", "delivery-1", "fact-1");
        wire.schema_version = "ratahq-typed-interaction-event/2".to_owned();
        assert!(matches!(
            TypedInteractionEvent::admit(wire, NOW),
            Err(EvidenceContractError::UnknownSchema { .. })
        ));

        let json = r#"{
            "schema_version":"ratahq-assessment/1",
            "content":{
                "assessment_id":"assessment-1",
                "envelope":{
                    "tenant_id":"tenant-1",
                    "application_id":"application-1",
                    "actor_handle":"actor-1",
                    "idempotency_key":"delivery-1",
                    "key_epoch":1,
                    "contexts":[],
                    "visibility":"application-local",
                    "portability":"application-local",
                    "occurred_at":900,
                    "expires_at":2000
                },
                "subject_handle":"subject-1",
                "meaning":"observation",
                "direction":"favorable",
                "upstream_fact":"fact-1",
                "unexpected":true
            },
            "signature_sha256":"sha256:cc",
            "content_digest":"sha256:cc"
        }"#;
        assert!(serde_json::from_str::<AssessmentWire>(json).is_err());
    }

    #[test]
    fn expired_or_invalid_lifecycle_evidence_fails_closed() {
        let wire = event_wire("event-1", "actor-1", "delivery-1", "fact-1");
        assert!(matches!(
            TypedInteractionEvent::admit(wire.clone(), 2_000),
            Err(EvidenceContractError::OutsideLifecycle { .. })
        ));

        let mut collapsed = wire;
        collapsed.content.envelope.expires_at = collapsed.content.envelope.occurred_at;
        collapsed.content_digest = must(digest_of_value(&collapsed.content));
        assert!(matches!(
            TypedInteractionEvent::admit(collapsed, NOW),
            Err(EvidenceContractError::InvalidLifecycle { .. })
        ));
    }

    #[test]
    fn malformed_signature_and_digest_shapes_fail_closed() {
        let mut wire = event_wire("event-1", "actor-1", "delivery-1", "fact-1");
        wire.signature_sha256 = "sha256:ZZZ".to_owned();
        assert_eq!(
            TypedInteractionEvent::admit(wire.clone(), NOW),
            Err(EvidenceContractError::MalformedDigest)
        );

        wire.signature_sha256 = sha('c');
        wire.content_digest = "md5:0000".to_owned();
        assert_eq!(
            TypedInteractionEvent::admit(wire, NOW),
            Err(EvidenceContractError::MalformedDigest)
        );
    }

    #[test]
    fn tampered_content_fails_closed_on_digest_mismatch() {
        let mut wire = event_wire("event-1", "actor-1", "delivery-1", "fact-1");
        wire.content.subject_handle = id("subject-other", MembershipHandle::new);
        assert_eq!(
            TypedInteractionEvent::admit(wire, NOW),
            Err(EvidenceContractError::ContentDigestMismatch)
        );
    }

    #[test]
    fn duplicate_delivery_is_idempotent_and_conflicting_delivery_fails_closed() {
        let mut ledger = UnifiedEvidenceLedger::new();
        let wire = event_wire("event-1", "actor-1", "delivery-1", "fact-1");
        assert_eq!(
            must(ledger.deliver_event(wire.clone(), NOW)),
            DeliveryOutcome::Accepted
        );
        assert_eq!(
            must(ledger.deliver_event(wire, NOW)),
            DeliveryOutcome::DuplicateDelivery
        );

        let conflicting = event_wire("event-other", "actor-1", "delivery-1", "fact-1");
        assert_eq!(
            ledger.deliver_event(conflicting, NOW),
            Err(EvidenceContractError::IdempotencyConflict)
        );
    }

    #[test]
    fn copied_deliveries_share_one_dependency_budget() {
        let mut ledger = UnifiedEvidenceLedger::new();
        for (index, key) in ["delivery-1", "delivery-2", "delivery-3"]
            .iter()
            .enumerate()
        {
            let wire = event_wire(
                &format!("event-copy-{index}"),
                &format!("actor-{index}"),
                key,
                "fact-1",
            );
            assert_eq!(
                must(ledger.deliver_event(wire, NOW)),
                DeliveryOutcome::Accepted
            );
        }
        let assessment = assessment_wire("assessment-1", "actor-9", "delivery-4", "fact-1");
        assert_eq!(
            must(ledger.deliver_assessment(assessment, NOW)),
            DeliveryOutcome::Accepted
        );
        // Four admitted records share one upstream fact; duplicate redelivery adds nothing.
        let duplicate = event_wire("event-copy-0", "actor-0", "delivery-1", "fact-1");
        assert_eq!(
            must(ledger.deliver_event(duplicate, NOW)),
            DeliveryOutcome::DuplicateDelivery
        );
        assert_eq!(ledger.dependencies.len(), 1);

        let distinct = event_wire("event-2", "actor-2", "delivery-5", "fact-2");
        assert_eq!(
            must(ledger.deliver_event(distinct, NOW)),
            DeliveryOutcome::Accepted
        );
        assert_eq!(ledger.dependencies.len(), 2);
    }

    #[test]
    fn boundary_actions_and_safety_reports_remain_scoped() {
        assert_eq!(
            BoundaryAction::admit(
                boundary_wire(
                    "boundary-1",
                    "actor-1",
                    "delivery-1",
                    VisibilityDefault::ApplicationLocal,
                    PortabilityDefault::Personal,
                ),
                NOW
            ),
            Err(EvidenceContractError::BoundaryActionNotPersonal)
        );
        assert_eq!(
            BoundaryAction::admit(
                boundary_wire(
                    "boundary-2",
                    "actor-1",
                    "delivery-2",
                    VisibilityDefault::Personal,
                    PortabilityDefault::PortablePassportEvidence,
                ),
                NOW
            ),
            Err(EvidenceContractError::BoundaryActionNotPersonal)
        );
        must(BoundaryAction::admit(
            boundary_wire(
                "boundary-3",
                "actor-1",
                "delivery-3",
                VisibilityDefault::Personal,
                PortabilityDefault::Personal,
            ),
            NOW,
        ));

        assert_eq!(
            SafetyReport::admit(
                report_wire(
                    "report-1",
                    "actor-1",
                    "delivery-4",
                    VisibilityDefault::Personal,
                    PortabilityDefault::RestrictedSafety,
                ),
                NOW
            ),
            Err(EvidenceContractError::SafetyReportNotRestricted)
        );
        let mut duplicated = report_wire(
            "report-2",
            "actor-1",
            "delivery-5",
            VisibilityDefault::RestrictedSafety,
            PortabilityDefault::RestrictedSafety,
        );
        let corroboration = CorroborationRef {
            source_handle: id("witness-1", MembershipHandle::new),
            evidence_sha256: sha('d'),
        };
        duplicated.content.corroborations = vec![corroboration.clone(), corroboration];
        duplicated.content_digest = must(digest_of_value(&duplicated.content));
        assert_eq!(
            SafetyReport::admit(duplicated, NOW),
            Err(EvidenceContractError::DuplicateCorroboration)
        );

        let mut excessive = report_wire(
            "report-3",
            "actor-1",
            "delivery-6",
            VisibilityDefault::RestrictedSafety,
            PortabilityDefault::RestrictedSafety,
        );
        excessive.content.corroborations = (0..=MAX_SAFETY_CORROBORATIONS)
            .map(|index| CorroborationRef {
                source_handle: id(&format!("witness-{index}"), MembershipHandle::new),
                evidence_sha256: sha('d'),
            })
            .collect();
        excessive.content_digest = must(digest_of_value(&excessive.content));
        assert!(matches!(
            SafetyReport::admit(excessive, NOW),
            Err(EvidenceContractError::ExcessiveCollection {
                field: "corroborations",
                ..
            })
        ));
    }

    #[test]
    fn portable_claims_require_plural_issuance_and_one_declared_meaning() {
        assert_eq!(
            PortableClaim::admit(
                claim_wire(
                    "claim-1",
                    "issuer-1",
                    "subject-1",
                    "delivery-1",
                    PortabilityDefault::ApplicationLocal,
                    VouchMeaning::DirectObservation,
                    None,
                ),
                NOW
            ),
            Err(EvidenceContractError::PortableClaimNotPortable)
        );
        assert_eq!(
            PortableClaim::admit(
                claim_wire(
                    "claim-2",
                    "issuer-1",
                    "issuer-1",
                    "delivery-2",
                    PortabilityDefault::PortablePassportEvidence,
                    VouchMeaning::DirectObservation,
                    None,
                ),
                NOW
            ),
            Err(EvidenceContractError::SelfIssuedClaim)
        );
        assert_eq!(
            PortableClaim::admit(
                claim_wire(
                    "claim-3",
                    "issuer-1",
                    "subject-1",
                    "delivery-3",
                    PortabilityDefault::PortablePassportEvidence,
                    VouchMeaning::RegisteredClaimType,
                    None,
                ),
                NOW
            ),
            Err(EvidenceContractError::MeaningRegistrationMismatch)
        );
        assert_eq!(
            PortableClaim::admit(
                claim_wire(
                    "claim-4",
                    "issuer-1",
                    "subject-1",
                    "delivery-4",
                    PortabilityDefault::PortablePassportEvidence,
                    VouchMeaning::DirectObservation,
                    Some(id("stewardship-record", RegisteredClaimId::new)),
                ),
                NOW
            ),
            Err(EvidenceContractError::MeaningRegistrationMismatch)
        );
        must(PortableClaim::admit(
            claim_wire(
                "claim-5",
                "issuer-1",
                "subject-1",
                "delivery-5",
                PortabilityDefault::PortablePassportEvidence,
                VouchMeaning::BoundedCapabilityAssessment,
                None,
            ),
            NOW,
        ));
    }

    fn platform() -> String {
        ratahq_contract::platform_handle("tenant-1", "application-1")
    }

    /// Design §4: the platform handle may author an outcome and the resolution naming it on a
    /// workload submission, never on an operator one, and never resolves its own assessment.
    #[test]
    fn the_platform_may_resolve_its_own_outcome_only_as_a_workload_and_never_its_assessment() {
        let platform = platform();
        let mut ledger = UnifiedEvidenceLedger::new();
        must(ledger.deliver_assessment(
            assessment_wire("assessment-1", "assessor-1", "delivery-1", "fact-1"),
            NOW,
        ));
        must(ledger.admit_outcome(
            outcome_wire("outcome-1", &platform, "delivery-2", "fact-2"),
            NOW,
        ));
        let by_platform =
            |id: &str, key: &str| resolution_wire(id, &platform, key, "assessment-1", "outcome-1");
        assert_eq!(
            ledger.resolve_under(
                by_platform("resolution-1", "delivery-3"),
                NOW,
                SubmissionAuthority::Operator
            ),
            Err(EvidenceContractError::ResolutionAuthorityNotPlural),
            "the relaxation is a workload's alone"
        );
        must(ledger.resolve_under(
            by_platform("resolution-1", "delivery-3"),
            NOW,
            SubmissionAuthority::Workload,
        ));

        // A member's outcome resolved by that same member stays refused on a workload.
        must(ledger.admit_outcome(
            outcome_wire("outcome-2", "observer-1", "delivery-4", "fact-3"),
            NOW,
        ));
        assert_eq!(
            ledger.resolve_under(
                resolution_wire(
                    "resolution-2",
                    "observer-1",
                    "delivery-5",
                    "assessment-1",
                    "outcome-2"
                ),
                NOW,
                SubmissionAuthority::Workload
            ),
            Err(EvidenceContractError::ResolutionAuthorityNotPlural)
        );

        // The platform's own assessment, resolved by the platform against its own outcome.
        must(ledger.deliver_assessment(
            assessment_wire("assessment-2", &platform, "delivery-6", "fact-4"),
            NOW,
        ));
        assert_eq!(
            ledger.resolve_under(
                resolution_wire(
                    "resolution-3",
                    &platform,
                    "delivery-7",
                    "assessment-2",
                    "outcome-1"
                ),
                NOW,
                SubmissionAuthority::Workload
            ),
            Err(EvidenceContractError::ResolutionAuthorityNotPlural)
        );
    }

    #[test]
    fn the_platform_handle_is_placed_only_as_a_workload_actor() {
        let tenant = must(TenantId::new("tenant-1"));
        let application = must(ApplicationId::new("application-1"));
        let platform_handle = platform_handle_of(&tenant, &application);
        assert_eq!(platform_handle.as_str(), platform());
        let member = id("member-1", MembershipHandle::new);
        let place = |actor: &MembershipHandle, others: &[&MembershipHandle], authority| {
            require_platform_handle_placement(&tenant, &application, actor, others, authority)
        };
        assert_eq!(
            place(&platform_handle, &[&member], SubmissionAuthority::Workload),
            Ok(())
        );
        assert_eq!(
            place(&platform_handle, &[&member], SubmissionAuthority::Operator),
            Err(EvidenceContractError::PlatformHandleMisplaced)
        );
        for authority in [SubmissionAuthority::Workload, SubmissionAuthority::Operator] {
            assert_eq!(
                place(&member, &[&platform_handle], authority),
                Err(EvidenceContractError::PlatformHandleMisplaced),
                "never a subject, target or corroboration source"
            );
            assert_eq!(place(&member, &[], authority), Ok(()));
        }
        // Another application's platform handle is not special to this application.
        let foreign = platform_handle_of(&tenant, &must(ApplicationId::new("application-2")));
        assert_eq!(
            place(&foreign, &[&member], SubmissionAuthority::Operator),
            Ok(())
        );

        // A transition by the platform handle: refused for the operator, applied for a workload.
        let mut ledger = UnifiedEvidenceLedger::new();
        let wire = assessment_wire("assessment-1", &platform(), "delivery-1", "fact-1");
        let digest = wire.content_digest.clone();
        must(ledger.deliver_assessment(wire, NOW));
        let withdrawal = transition_wire(
            &platform(),
            "delivery-2",
            EvidenceRecordRef::Assessment(id("assessment-1", AssessmentId::new)),
            TransitionKind::Withdrawal,
            &digest,
            None,
        );
        assert_eq!(
            ledger.apply_transition(withdrawal.clone(), NOW),
            Err(EvidenceContractError::PlatformHandleMisplaced)
        );
        assert_eq!(
            ledger.apply_transition_under(withdrawal, NOW, SubmissionAuthority::Workload),
            Ok(LifecycleStatus::Withdrawn)
        );
    }

    #[test]
    fn resolutions_require_plural_authority_and_live_active_targets() {
        let mut ledger = UnifiedEvidenceLedger::new();
        must(ledger.deliver_assessment(
            assessment_wire("assessment-1", "assessor-1", "delivery-1", "fact-1"),
            NOW,
        ));
        must(ledger.admit_outcome(
            outcome_wire("outcome-1", "observer-1", "delivery-2", "fact-2"),
            NOW,
        ));

        assert_eq!(
            ledger.resolve(
                resolution_wire(
                    "resolution-1",
                    "assessor-1",
                    "delivery-3",
                    "assessment-1",
                    "outcome-1"
                ),
                NOW
            ),
            Err(EvidenceContractError::ResolutionAuthorityNotPlural)
        );
        assert_eq!(
            ledger.resolve(
                resolution_wire(
                    "resolution-2",
                    "observer-1",
                    "delivery-4",
                    "assessment-1",
                    "outcome-1"
                ),
                NOW
            ),
            Err(EvidenceContractError::ResolutionAuthorityNotPlural)
        );
        must(ledger.resolve(
            resolution_wire(
                "resolution-3",
                "resolver-1",
                "delivery-5",
                "assessment-1",
                "outcome-1",
            ),
            NOW,
        ));

        assert_eq!(
            ledger.resolve(
                resolution_wire(
                    "resolution-4",
                    "resolver-1",
                    "delivery-6",
                    "assessment-unknown",
                    "outcome-1"
                ),
                NOW
            ),
            Err(EvidenceContractError::UnknownRecord)
        );

        // A withdrawn assessment cannot be resolved afterwards.
        let assessment_digest =
            assessment_wire("assessment-1", "assessor-1", "delivery-1", "fact-1").content_digest;
        must(ledger.apply_transition(
            transition_wire(
                "assessor-1",
                "delivery-7",
                EvidenceRecordRef::Assessment(id("assessment-1", AssessmentId::new)),
                TransitionKind::Withdrawal,
                &assessment_digest,
                None,
            ),
            NOW,
        ));
        assert_eq!(
            ledger.resolve(
                resolution_wire(
                    "resolution-5",
                    "resolver-1",
                    "delivery-8",
                    "assessment-1",
                    "outcome-1"
                ),
                NOW
            ),
            Err(EvidenceContractError::RecordNotActive)
        );
    }

    #[test]
    fn lifecycle_transitions_follow_the_declared_state_machine() {
        let mut ledger = UnifiedEvidenceLedger::new();
        let assessment = assessment_wire("assessment-1", "assessor-1", "delivery-1", "fact-1");
        let assessment_digest = assessment.content_digest.clone();
        must(ledger.deliver_assessment(assessment, NOW));
        let assessment_ref = EvidenceRecordRef::Assessment(id("assessment-1", AssessmentId::new));

        must(ledger.apply_transition(
            transition_wire(
                "contestant-1",
                "delivery-2",
                assessment_ref.clone(),
                TransitionKind::Dispute,
                &assessment_digest,
                None,
            ),
            NOW,
        ));
        assert_eq!(
            ledger.status(&assessment_ref),
            Some(LifecycleStatus::Disputed)
        );
        must(ledger.apply_transition(
            transition_wire(
                "reviewer-1",
                "delivery-3",
                assessment_ref.clone(),
                TransitionKind::Appeal,
                &assessment_digest,
                None,
            ),
            NOW,
        ));
        assert_eq!(
            ledger.status(&assessment_ref),
            Some(LifecycleStatus::Active)
        );
        // The successor lineage is grounded: the named successor must already be admitted.
        let successor_ref = admit_successor(&mut ledger);
        must(ledger.apply_transition(
            transition_wire(
                "assessor-1",
                "delivery-4",
                assessment_ref.clone(),
                TransitionKind::Correction,
                &assessment_digest,
                Some(successor_ref),
            ),
            NOW,
        ));
        assert_eq!(
            ledger.status(&assessment_ref),
            Some(LifecycleStatus::Corrected)
        );
        // Corrected is terminal: no further withdrawal is admitted.
        assert_eq!(
            ledger.apply_transition(
                transition_wire(
                    "assessor-1",
                    "delivery-5",
                    assessment_ref,
                    TransitionKind::Withdrawal,
                    &assessment_digest,
                    None,
                ),
                NOW
            ),
            Err(EvidenceContractError::TransitionForbidden)
        );

        // Withdrawal permits governed re-entry bound to the same record actor, once.
        let event = event_wire("event-1", "actor-1", "delivery-6", "fact-1");
        let event_digest = event.content_digest.clone();
        must(ledger.deliver_event(event, NOW));
        let event_ref = EvidenceRecordRef::Event(id("event-1", EventId::new));
        must(ledger.apply_transition(
            transition_wire(
                "actor-1",
                "delivery-7",
                event_ref.clone(),
                TransitionKind::Withdrawal,
                &event_digest,
                None,
            ),
            NOW,
        ));
        assert_eq!(
            ledger.apply_transition(
                transition_wire(
                    "actor-1",
                    "delivery-8",
                    event_ref.clone(),
                    TransitionKind::Dispute,
                    &event_digest,
                    None,
                ),
                NOW
            ),
            Err(EvidenceContractError::TransitionForbidden)
        );
        must(ledger.apply_transition(
            transition_wire(
                "actor-1",
                "delivery-9",
                event_ref.clone(),
                TransitionKind::ReEntry,
                &event_digest,
                None,
            ),
            NOW,
        ));
        assert_eq!(ledger.status(&event_ref), Some(LifecycleStatus::Active));
        assert_eq!(
            ledger.apply_transition(
                transition_wire(
                    "actor-1",
                    "delivery-10",
                    event_ref.clone(),
                    TransitionKind::ReEntry,
                    &event_digest,
                    None,
                ),
                NOW
            ),
            Err(EvidenceContractError::TransitionForbidden)
        );

        // Erasure requires an authority distinct from the record actor; erasure is terminal.
        assert_eq!(
            ledger.apply_transition(
                transition_wire(
                    "actor-1",
                    "delivery-11",
                    event_ref.clone(),
                    TransitionKind::Erasure,
                    &event_digest,
                    None,
                ),
                NOW
            ),
            Err(EvidenceContractError::TransitionAuthorityMismatch)
        );
        must(ledger.apply_transition(
            transition_wire(
                "retention-authority",
                "delivery-12",
                event_ref.clone(),
                TransitionKind::Erasure,
                &event_digest,
                None,
            ),
            NOW,
        ));
        assert_eq!(ledger.status(&event_ref), Some(LifecycleStatus::Erased));
        assert_eq!(
            ledger.apply_transition(
                transition_wire(
                    "contestant-1",
                    "delivery-13",
                    event_ref,
                    TransitionKind::Dispute,
                    &event_digest,
                    None,
                ),
                NOW
            ),
            Err(EvidenceContractError::TransitionForbidden)
        );
    }

    fn transition_at(
        actor: &str,
        key: &str,
        kind: TransitionKind,
        digest: &str,
        successor: Option<SuccessorRef>,
        window: (u64, u64),
    ) -> EvidenceLifecycleTransitionWire {
        let target = EvidenceRecordRef::Event(id("event-1", EventId::new));
        let mut wire = transition_wire(actor, key, target, kind, digest, successor);
        (wire.content.occurred_at, wire.content.expires_at) = window;
        wire.content_digest = must(digest_of_value(&wire.content));
        wire
    }

    /// Expiry ends a record's validity period, not the right to contest or repair it: every
    /// verb but re-entry applies to an expired record exactly as it does to a live one.
    #[test]
    fn an_expired_record_stays_disputable_correctable_withdrawable_and_erasable() {
        use LifecycleStatus as Status;
        use TransitionKind as Kind;
        let target = EvidenceRecordRef::Event(id("event-1", EventId::new));
        let actor_of = |kind| match kind {
            Kind::Correction | Kind::Withdrawal | Kind::ReEntry => "actor-1",
            Kind::Dispute => "contestant-1",
            Kind::Appeal | Kind::Revocation | Kind::Erasure => "reviewer-1",
        };
        // (steps while live, the step after expiry, its result)
        let cases: [(&[Kind], Kind, Status); 10] = [
            (&[], Kind::Dispute, Status::Disputed),
            (&[Kind::Dispute], Kind::Appeal, Status::Active),
            (&[], Kind::Correction, Status::Corrected),
            (&[Kind::Dispute], Kind::Correction, Status::Corrected),
            (&[], Kind::Withdrawal, Status::Withdrawn),
            (&[Kind::Dispute], Kind::Withdrawal, Status::Withdrawn),
            (&[], Kind::Revocation, Status::Revoked),
            (&[], Kind::Erasure, Status::Erased),
            (&[Kind::Dispute], Kind::Erasure, Status::Erased),
            (&[Kind::Withdrawal], Kind::Erasure, Status::Erased),
        ];
        for (before, kind, expected) in cases {
            // The record expires at 2000; the last second it is live and two after it.
            for now in [1_999, 2_000, 3_000] {
                let mut ledger = UnifiedEvidenceLedger::new();
                let event = event_wire("event-1", "actor-1", "delivery-1", "fact-1");
                let digest = event.content_digest.clone();
                must(ledger.deliver_event(event, NOW));
                let successor = admit_successor(&mut ledger);
                for (step, earlier) in before.iter().enumerate() {
                    must(ledger.apply_transition(
                        transition_at(
                            actor_of(*earlier),
                            &format!("before-{step}"),
                            *earlier,
                            &digest,
                            None,
                            (950, 2_000),
                        ),
                        NOW,
                    ));
                }
                let wire = transition_at(
                    actor_of(kind),
                    "delivery-after",
                    kind,
                    &digest,
                    (kind == Kind::Correction).then_some(successor),
                    (1_990, 4_000),
                );
                assert_eq!(
                    ledger.apply_transition(wire.clone(), now),
                    Ok(expected),
                    "{before:?} then {kind:?} at {now}"
                );
                assert_eq!(ledger.status(&target), Some(expected));
                // A redelivery changes nothing.
                let settled = ledger.clone();
                assert_eq!(ledger.apply_transition(wire, now), Ok(expected));
                assert_eq!(ledger, settled);
            }
        }
    }

    /// What expiry does still refuse, and that the ordinary rules are not relaxed by it.
    #[test]
    fn an_expired_record_is_never_revived_and_keeps_every_other_transition_rule() {
        const LATER: (u64, u64) = (2_500, 4_000);
        let mut ledger = UnifiedEvidenceLedger::new();
        let event = event_wire("event-1", "actor-1", "delivery-1", "fact-1");
        let digest = event.content_digest.clone();
        must(ledger.deliver_event(event, NOW));
        let refuse = |ledger: &mut UnifiedEvidenceLedger, wire, error| {
            let before = ledger.clone();
            assert_eq!(ledger.apply_transition(wire, 3_000), Err(error));
            assert_eq!(*ledger, before);
        };
        // The record's actor may not erase it; another handle may not withdraw it.
        for (actor, kind) in [
            ("actor-1", TransitionKind::Erasure),
            ("reviewer-1", TransitionKind::Withdrawal),
        ] {
            refuse(
                &mut ledger,
                transition_at(actor, "delivery-2", kind, &digest, None, LATER),
                EvidenceContractError::TransitionAuthorityMismatch,
            );
        }
        // The transition's own window still binds.
        refuse(
            &mut ledger,
            transition_at(
                "actor-1",
                "delivery-2",
                TransitionKind::Withdrawal,
                &digest,
                None,
                (950, 2_000),
            ),
            EvidenceContractError::OutsideLifecycle {
                artifact: "evidence-lifecycle-transition",
            },
        );
        must(ledger.apply_transition(
            transition_at(
                "actor-1",
                "delivery-2",
                TransitionKind::Withdrawal,
                &digest,
                None,
                LATER,
            ),
            3_000,
        ));
        // Withdrawn twice, and disputed once withdrawn: the state machine, not expiry.
        for (actor, kind) in [
            ("actor-1", TransitionKind::Withdrawal),
            ("contestant-1", TransitionKind::Dispute),
        ] {
            refuse(
                &mut ledger,
                transition_at(actor, "delivery-3", kind, &digest, None, LATER),
                EvidenceContractError::TransitionForbidden,
            );
        }
        // Re-entry would make lapsed evidence active again.
        refuse(
            &mut ledger,
            transition_at(
                "actor-1",
                "delivery-3",
                TransitionKind::ReEntry,
                &digest,
                None,
                LATER,
            ),
            EvidenceContractError::OutsideLifecycle {
                artifact: "evidence-record",
            },
        );
    }

    #[test]
    fn transition_lineage_binds_predecessor_and_successor_rules() {
        let mut ledger = UnifiedEvidenceLedger::new();
        let event = event_wire("event-1", "actor-1", "delivery-1", "fact-1");
        let event_digest = event.content_digest.clone();
        must(ledger.deliver_event(event, NOW));
        let event_ref = EvidenceRecordRef::Event(id("event-1", EventId::new));

        assert_eq!(
            ledger.apply_transition(
                transition_wire(
                    "actor-1",
                    "delivery-2",
                    event_ref.clone(),
                    TransitionKind::Withdrawal,
                    &sha('f'),
                    None,
                ),
                NOW
            ),
            Err(EvidenceContractError::PredecessorDigestMismatch)
        );

        assert_eq!(
            ledger.apply_transition(
                transition_wire(
                    "actor-1",
                    "delivery-3",
                    event_ref.clone(),
                    TransitionKind::Correction,
                    &event_digest,
                    None,
                ),
                NOW
            ),
            Err(EvidenceContractError::TransitionLineageMismatch)
        );

        let mut over_specified = transition_wire(
            "actor-1",
            "delivery-4",
            event_ref.clone(),
            TransitionKind::Withdrawal,
            &event_digest,
            Some(successor()),
        );
        over_specified.content_digest = must(digest_of_value(&over_specified.content));
        assert_eq!(
            ledger.apply_transition(over_specified, NOW),
            Err(EvidenceContractError::TransitionLineageMismatch)
        );

        let mut broken_successor = transition_wire(
            "actor-1",
            "delivery-5",
            event_ref.clone(),
            TransitionKind::Correction,
            &event_digest,
            Some(SuccessorRef {
                record: EvidenceRecordRef::Event(id("event-successor", EventId::new)),
                content_digest: "sha256:ZZZ".to_owned(),
            }),
        );
        broken_successor.content_digest = must(digest_of_value(&broken_successor.content));
        assert_eq!(
            ledger.apply_transition(broken_successor, NOW),
            Err(EvidenceContractError::MalformedDigest)
        );

        assert_eq!(
            ledger.apply_transition(
                transition_wire(
                    "actor-other",
                    "delivery-6",
                    event_ref.clone(),
                    TransitionKind::Correction,
                    &event_digest,
                    Some(successor()),
                ),
                NOW
            ),
            Err(EvidenceContractError::TransitionAuthorityMismatch)
        );

        assert_eq!(
            ledger.apply_transition(
                transition_wire(
                    "actor-1",
                    "delivery-7",
                    EvidenceRecordRef::Event(id("event-unknown", EventId::new)),
                    TransitionKind::Withdrawal,
                    &event_digest,
                    None,
                ),
                NOW
            ),
            Err(EvidenceContractError::UnknownRecord)
        );
    }

    #[test]
    fn evidence_context_bounds_fail_closed() {
        let mut empty = event_wire("event-1", "actor-1", "delivery-1", "fact-1");
        empty.content.envelope.contexts = BTreeSet::new();
        empty.content_digest = must(digest_of_value(&empty.content));
        assert!(matches!(
            TypedInteractionEvent::admit(empty, NOW),
            Err(EvidenceContractError::EmptyCollection {
                field: "contexts",
                ..
            })
        ));

        let mut excessive = event_wire("event-2", "actor-1", "delivery-2", "fact-1");
        excessive.content.envelope.contexts = (0..=MAX_EVIDENCE_CONTEXTS)
            .map(|index| {
                let mut context = ctx_ref();
                context.context_id = id(&format!("context-{index}"), ContextId::new);
                context
            })
            .collect();
        excessive.content_digest = must(digest_of_value(&excessive.content));
        assert!(matches!(
            TypedInteractionEvent::admit(excessive, NOW),
            Err(EvidenceContractError::ExcessiveCollection {
                field: "contexts",
                ..
            })
        ));
    }

    #[test]
    fn safety_report_self_corroboration_fails_closed() {
        let mut wire = report_wire(
            "report-1",
            "actor-1",
            "delivery-1",
            VisibilityDefault::RestrictedSafety,
            PortabilityDefault::RestrictedSafety,
        );
        wire.content.corroborations = vec![CorroborationRef {
            source_handle: id("actor-1", MembershipHandle::new),
            evidence_sha256: sha('d'),
        }];
        wire.content_digest = must(digest_of_value(&wire.content));
        assert_eq!(
            SafetyReport::admit(wire, NOW),
            Err(EvidenceContractError::SelfCorroboration)
        );
    }

    #[test]
    fn self_directed_assessments_and_outcomes_fail_closed() {
        assert_eq!(
            Assessment::admit(
                assessment_wire("assessment-1", "subject-1", "delivery-1", "fact-1"),
                NOW
            ),
            Err(EvidenceContractError::SelfDirectedEvidence)
        );
        assert_eq!(
            Outcome::admit(
                outcome_wire("outcome-1", "subject-1", "delivery-2", "fact-1"),
                NOW
            ),
            Err(EvidenceContractError::SelfDirectedEvidence)
        );
        must(Assessment::admit(
            assessment_wire("assessment-2", "assessor-1", "delivery-3", "fact-1"),
            NOW,
        ));
        must(Outcome::admit(
            outcome_wire("outcome-2", "observer-1", "delivery-4", "fact-1"),
            NOW,
        ));
    }

    #[test]
    fn appeal_authority_is_plural_and_refuses_the_disputing_handle() {
        let mut ledger = UnifiedEvidenceLedger::new();
        let assessment = assessment_wire("assessment-1", "assessor-1", "delivery-1", "fact-1");
        let assessment_digest = assessment.content_digest.clone();
        must(ledger.deliver_assessment(assessment, NOW));
        let assessment_ref = EvidenceRecordRef::Assessment(id("assessment-1", AssessmentId::new));

        // The record actor cannot un-dispute its own record.
        assert_eq!(
            ledger.apply_transition(
                transition_wire(
                    "assessor-1",
                    "delivery-2",
                    assessment_ref.clone(),
                    TransitionKind::Appeal,
                    &assessment_digest,
                    None,
                ),
                NOW
            ),
            Err(EvidenceContractError::TransitionAuthorityMismatch)
        );
        // AnyActor is not enough: appeal now requires plural authority.

        must(ledger.apply_transition(
            transition_wire(
                "contestant-1",
                "delivery-3",
                assessment_ref.clone(),
                TransitionKind::Dispute,
                &assessment_digest,
                None,
            ),
            NOW,
        ));
        // The disputing handle cannot appeal its own dispute.
        assert_eq!(
            ledger.apply_transition(
                transition_wire(
                    "contestant-1",
                    "delivery-4",
                    assessment_ref.clone(),
                    TransitionKind::Appeal,
                    &assessment_digest,
                    None,
                ),
                NOW
            ),
            Err(EvidenceContractError::TransitionAuthorityMismatch)
        );
        // A distinct plural handle may appeal.
        assert_eq!(
            must(ledger.apply_transition(
                transition_wire(
                    "reviewer-1",
                    "delivery-5",
                    assessment_ref,
                    TransitionKind::Appeal,
                    &assessment_digest,
                    None,
                ),
                NOW,
            )),
            LifecycleStatus::Active
        );
    }

    #[test]
    fn re_entry_budget_refuses_the_second_cycle() {
        assert_eq!(MAX_RE_ENTRIES, 1);
        let mut ledger = UnifiedEvidenceLedger::new();
        let event = event_wire("event-1", "actor-1", "delivery-1", "fact-1");
        let event_digest = event.content_digest.clone();
        must(ledger.deliver_event(event, NOW));
        let event_ref = EvidenceRecordRef::Event(id("event-1", EventId::new));
        let withdraw = |key: &str| {
            transition_wire(
                "actor-1",
                key,
                event_ref.clone(),
                TransitionKind::Withdrawal,
                &event_digest,
                None,
            )
        };
        let re_enter = |key: &str| {
            transition_wire(
                "actor-1",
                key,
                event_ref.clone(),
                TransitionKind::ReEntry,
                &event_digest,
                None,
            )
        };

        must(ledger.apply_transition(withdraw("delivery-2"), NOW));
        assert_eq!(
            must(ledger.apply_transition(re_enter("delivery-3"), NOW)),
            LifecycleStatus::Active
        );
        must(ledger.apply_transition(withdraw("delivery-4"), NOW));
        // The governed budget admits re-entry once; the second cycle fails closed.
        assert_eq!(
            ledger.apply_transition(re_enter("delivery-5"), NOW),
            Err(EvidenceContractError::ReEntryBudgetExhausted)
        );
        assert_eq!(ledger.status(&event_ref), Some(LifecycleStatus::Withdrawn));
    }

    #[test]
    fn redelivered_transition_is_an_idempotent_no_op() {
        let mut ledger = UnifiedEvidenceLedger::new();
        let event = event_wire("event-1", "actor-1", "delivery-1", "fact-1");
        let event_digest = event.content_digest.clone();
        must(ledger.deliver_event(event, NOW));
        let event_ref = EvidenceRecordRef::Event(id("event-1", EventId::new));
        let withdrawal = transition_wire(
            "actor-1",
            "delivery-2",
            event_ref.clone(),
            TransitionKind::Withdrawal,
            &event_digest,
            None,
        );
        assert_eq!(
            must(ledger.apply_transition(withdrawal.clone(), NOW)),
            LifecycleStatus::Withdrawn
        );
        must(ledger.apply_transition(
            transition_wire(
                "actor-1",
                "delivery-3",
                event_ref.clone(),
                TransitionKind::ReEntry,
                &event_digest,
                None,
            ),
            NOW,
        ));
        let dependencies_before = ledger.dependencies.len();

        // A byte-identical redelivery of the consumed withdrawal is an idempotent no-op: it
        // reports the record's unchanged status and never re-runs the transition.
        assert_eq!(
            must(ledger.apply_transition(withdrawal, NOW)),
            LifecycleStatus::Active
        );
        assert_eq!(ledger.status(&event_ref), Some(LifecycleStatus::Active));
        assert_eq!(ledger.dependencies.len(), dependencies_before);
    }

    #[test]
    fn delivery_identity_keys_on_tenant_epoch_and_idempotency_key() {
        let mut ledger = UnifiedEvidenceLedger::new();
        let wire = event_wire("event-1", "actor-1", "delivery-1", "fact-1");
        assert_eq!(
            must(ledger.deliver_event(wire.clone(), NOW)),
            DeliveryOutcome::Accepted
        );

        // Same key under a new key epoch is a distinct delivery when the record identity is new.
        let mut new_epoch = event_wire("event-epoch-2", "actor-1", "delivery-1", "fact-1");
        new_epoch.content.envelope.key_epoch = 2;
        new_epoch.content_digest = must(digest_of_value(&new_epoch.content));
        assert_eq!(
            must(ledger.deliver_event(new_epoch, NOW)),
            DeliveryOutcome::Accepted
        );

        // Same tuple, same content: idempotent duplicate with no extra influence.
        assert_eq!(
            must(ledger.deliver_event(wire.clone(), NOW)),
            DeliveryOutcome::DuplicateDelivery
        );
        assert_eq!(ledger.dependencies.len(), 1);

        // Same tuple, different content: fail-closed conflict.
        let conflicting = event_wire("event-2", "actor-1", "delivery-1", "fact-2");
        assert_eq!(
            ledger.deliver_event(conflicting, NOW),
            Err(EvidenceContractError::IdempotencyConflict)
        );

        // Same key and epoch under a different tenant is a distinct delivery for a new record.
        let mut other_tenant = event_wire("event-tenant-2", "actor-1", "delivery-1", "fact-1");
        other_tenant.content.envelope.tenant_id = must(TenantId::new("tenant-2"));
        other_tenant.content_digest = must(digest_of_value(&other_tenant.content));
        assert_eq!(
            must(ledger.deliver_event(other_tenant, NOW)),
            DeliveryOutcome::Accepted
        );
    }

    #[test]
    fn correction_successor_lineage_is_grounded_in_the_ledger() {
        let mut ledger = UnifiedEvidenceLedger::new();
        let assessment = assessment_wire("assessment-1", "assessor-1", "delivery-1", "fact-1");
        let assessment_digest = assessment.content_digest.clone();
        must(ledger.deliver_assessment(assessment, NOW));
        let assessment_ref = EvidenceRecordRef::Assessment(id("assessment-1", AssessmentId::new));

        // Naming a successor that was never admitted fails closed.
        assert_eq!(
            ledger.apply_transition(
                transition_wire(
                    "assessor-1",
                    "delivery-2",
                    assessment_ref.clone(),
                    TransitionKind::Correction,
                    &assessment_digest,
                    Some(successor()),
                ),
                NOW
            ),
            Err(EvidenceContractError::TransitionLineageMismatch)
        );

        // Naming an admitted successor with the wrong stored digest fails closed.
        let admitted = admit_successor(&mut ledger);
        let mut wrong_digest = admitted.clone();
        wrong_digest.content_digest = sha('e');
        assert_eq!(
            ledger.apply_transition(
                transition_wire(
                    "assessor-1",
                    "delivery-3",
                    assessment_ref.clone(),
                    TransitionKind::Correction,
                    &assessment_digest,
                    Some(wrong_digest),
                ),
                NOW
            ),
            Err(EvidenceContractError::TransitionLineageMismatch)
        );

        // Naming the admitted successor with its exact stored digest succeeds.
        assert_eq!(
            must(ledger.apply_transition(
                transition_wire(
                    "assessor-1",
                    "delivery-4",
                    assessment_ref,
                    TransitionKind::Correction,
                    &assessment_digest,
                    Some(admitted),
                ),
                NOW,
            )),
            LifecycleStatus::Corrected
        );
    }

    /// Deliver event `name`, submitted by `application`'s workload or by the operator.
    fn deliver_as(ledger: &mut UnifiedEvidenceLedger, name: &str, application: Option<&str>) {
        let wire = event_wire(name, "actor-1", &format!("deliver-{name}"), "fact-1");
        must(ledger.deliver_event(wire, NOW));
        if let Some(application) = application {
            let record = EvidenceRecordRef::Event(id(name, EventId::new));
            ledger.set_submitter(&record, id(application, ApplicationId::new));
        }
    }

    /// Dispute event `name`, or correct it with `successor`.
    fn move_event(ledger: &mut UnifiedEvidenceLedger, name: &str, successor: Option<&str>) {
        let digest = |name: &str| {
            event_wire(name, "actor-1", &format!("deliver-{name}"), "fact-1").content_digest
        };
        let event = |name: &str| EvidenceRecordRef::Event(id(name, EventId::new));
        let (step, kind) = match successor {
            Some(_) => ("correct", TransitionKind::Correction),
            None => ("dispute", TransitionKind::Dispute),
        };
        let successor = successor.map(|name| SuccessorRef {
            record: event(name),
            content_digest: digest(name),
        });
        let wire = transition_wire(
            "actor-1",
            &format!("{step}-{name}"),
            event(name),
            kind,
            &digest(name),
            successor,
        );
        must(ledger.apply_transition(wire, NOW));
    }

    fn opinion_of(ledger: &UnifiedEvidenceLedger, name: &str) -> Option<LifecycleStatus> {
        ledger.opinion_status(&EvidenceRecordRef::Event(id(name, EventId::new)))
    }

    /// Many disputed records corrected into one long chain cost one visit per record and one per
    /// correction, wherever in the chain each of them lands.
    #[test]
    fn corrections_into_a_long_chain_visit_each_record_once() {
        const LENGTH: usize = 1_500;
        let landings: [fn(usize) -> usize; 3] = [|_| 0, |index| LENGTH - 1 - index, |index| index];
        for landing in landings {
            let mut ledger = UnifiedEvidenceLedger::new();
            for index in 0..LENGTH {
                deliver_as(&mut ledger, &format!("chain-{index}"), None);
                deliver_as(&mut ledger, &format!("disputed-{index}"), None);
                move_event(&mut ledger, &format!("disputed-{index}"), None);
            }
            HOLD_STEPS.set(0);
            for index in 1..LENGTH {
                let successor = format!("chain-{index}");
                move_event(
                    &mut ledger,
                    &format!("chain-{}", index - 1),
                    Some(&successor),
                );
            }
            assert_eq!(HOLD_STEPS.get(), 0, "nothing is disputed yet");
            for index in 0..LENGTH {
                let successor = format!("chain-{}", landing(index));
                move_event(&mut ledger, &format!("disputed-{index}"), Some(&successor));
            }
            assert!(HOLD_STEPS.get() <= 2 * LENGTH, "{}", HOLD_STEPS.get());
            let last = format!("chain-{}", LENGTH - 1);
            assert_eq!(opinion_of(&ledger, &last), Some(LifecycleStatus::Disputed));
        }
    }

    /// A dispute holds only its submitter's records, in every order of the corrections: another
    /// application's record and the operator's keep counting, and passing through one of them
    /// does not free the submitter's own record behind it.
    #[test]
    fn a_dispute_holds_only_records_of_its_submitter() {
        for between in [Some("application-2"), None] {
            for order in [
                [0, 1, 2],
                [0, 2, 1],
                [1, 0, 2],
                [1, 2, 0],
                [2, 0, 1],
                [2, 1, 0],
            ] {
                let mut ledger = UnifiedEvidenceLedger::new();
                let own = Some("application-1");
                for (name, application) in [
                    ("first", own),
                    ("second", own),
                    ("between", between),
                    ("last", own),
                ] {
                    deliver_as(&mut ledger, name, application);
                }
                move_event(&mut ledger, "first", None);
                let chain = ["first", "second", "between", "last"];
                for step in order {
                    move_event(&mut ledger, chain[step], Some(chain[step + 1]));
                    // Never held, whether or not it was corrected already.
                    assert_ne!(
                        opinion_of(&ledger, "between"),
                        Some(LifecycleStatus::Disputed)
                    );
                }
                assert_eq!(
                    opinion_of(&ledger, "last"),
                    Some(LifecycleStatus::Disputed),
                    "{between:?} {order:?}"
                );
            }
        }
    }

    /// Corrections that form a circle end the walk.
    #[test]
    fn a_circle_of_corrections_is_walked_once() {
        let mut ledger = UnifiedEvidenceLedger::new();
        for name in ["first", "second", "disputed"] {
            deliver_as(&mut ledger, name, None);
        }
        move_event(&mut ledger, "disputed", None);
        move_event(&mut ledger, "first", Some("second"));
        move_event(&mut ledger, "second", Some("first"));
        HOLD_STEPS.set(0);
        move_event(&mut ledger, "disputed", Some("first"));
        assert_eq!(HOLD_STEPS.get(), 3);
    }

    #[test]
    fn a_refused_transition_leaves_deliveries_unchanged() {
        // C-B regression: `apply_transition` must be side-effect-free on refusal. Registering the
        // delivery before the state-machine checks would leave a binding behind on a forbidden
        // transition, which rebuild's deferred multi-pass replay then mistakes for a corrupt
        // ledger. The delivery is registered only on the success path, mirroring `resolve`.
        let mut ledger = UnifiedEvidenceLedger::new();
        let event = event_wire("event-1", "actor-1", "delivery-1", "fact-1");
        let digest = event.content_digest.clone();
        must(ledger.deliver_event(event, NOW));
        let event_ref = EvidenceRecordRef::Event(id("event-1", EventId::new));
        // Withdraw it, so Withdrawn is the live status; a Dispute from Withdrawn is forbidden.
        must(ledger.apply_transition(
            transition_wire(
                "actor-1",
                "delivery-2",
                event_ref.clone(),
                TransitionKind::Withdrawal,
                &digest,
                None,
            ),
            NOW,
        ));
        let deliveries_before = ledger.delivery_count();
        assert_eq!(
            ledger.apply_transition(
                transition_wire(
                    "actor-1",
                    "delivery-forbidden",
                    event_ref.clone(),
                    TransitionKind::Dispute,
                    &digest,
                    None,
                ),
                NOW
            ),
            Err(EvidenceContractError::TransitionForbidden)
        );
        // The refused attempt bound nothing: the delivery count is unchanged and the identity the
        // forbidden transition named is still free.
        assert_eq!(
            ledger.delivery_count(),
            deliveries_before,
            "a refused transition must not register a delivery"
        );
        assert!(
            ledger
                .delivery_binding(&DeliveryIdentity {
                    tenant_id: must(TenantId::new("tenant-1")),
                    application_id: must(ApplicationId::new("application-1")),
                    key_epoch: 1,
                    idempotency_key: id("delivery-forbidden", IdempotencyKey::new),
                })
                .is_none()
        );
        // A later legitimate transition under a fresh identity still applies: the deferred
        // multi-pass replay a rebuild performs sees no stray binding from the refused attempt.
        assert_eq!(
            must(ledger.apply_transition(
                transition_wire(
                    "actor-1",
                    "delivery-3",
                    event_ref,
                    TransitionKind::ReEntry,
                    &digest,
                    None,
                ),
                NOW,
            )),
            LifecycleStatus::Active
        );
    }

    fn event_with_delivery(
        event_id: &str,
        actor: &str,
        key: &str,
        fact: &str,
        tenant: &str,
        key_epoch: u64,
    ) -> TypedInteractionEventWire {
        let mut wire = event_wire(event_id, actor, key, fact);
        wire.content.envelope.tenant_id = must(TenantId::new(tenant));
        wire.content.envelope.key_epoch = key_epoch;
        wire.content_digest = must(digest_of_value(&wire.content));
        wire
    }

    #[test]
    fn remediation_math_11_fresh_delivery_cannot_reset_withdrawn_or_erased_record() {
        for (label, terminal_kind, terminal_status, actor) in [
            (
                "withdrawn",
                TransitionKind::Withdrawal,
                LifecycleStatus::Withdrawn,
                "actor-1",
            ),
            (
                "erased",
                TransitionKind::Erasure,
                LifecycleStatus::Erased,
                "eraser-1",
            ),
        ] {
            let mut ledger = UnifiedEvidenceLedger::new();
            let original = event_wire("event-stable", "actor-1", "delivery-1", "fact-1");
            let digest = original.content_digest.clone();
            must(ledger.deliver_event(original, NOW));
            let event_ref = EvidenceRecordRef::Event(id("event-stable", EventId::new));
            must(ledger.apply_transition(
                transition_wire(
                    actor,
                    "delivery-terminal",
                    event_ref.clone(),
                    terminal_kind,
                    &digest,
                    None,
                ),
                NOW,
            ));
            let re_entries_before = ledger
                .record_state(&event_ref)
                .unwrap_or_else(|| panic!("{label}: record state"))
                .re_entries;
            let deliveries_before = ledger.delivery_count();

            for (retry_label, retry) in [
                (
                    "fresh-key",
                    event_with_delivery(
                        "event-stable",
                        "actor-1",
                        "delivery-fresh-key",
                        "fact-1",
                        "tenant-1",
                        1,
                    ),
                ),
                (
                    "fresh-epoch",
                    event_with_delivery(
                        "event-stable",
                        "actor-1",
                        "delivery-fresh-epoch",
                        "fact-1",
                        "tenant-1",
                        2,
                    ),
                ),
                (
                    "fresh-tenant",
                    event_with_delivery(
                        "event-stable",
                        "actor-1",
                        "delivery-fresh-tenant",
                        "fact-1",
                        "tenant-2",
                        1,
                    ),
                ),
            ] {
                assert_eq!(
                    ledger.deliver_event(retry.clone(), NOW),
                    Err(EvidenceContractError::ImmutableRecordIdentity),
                    "{label}/{retry_label} must not reset {terminal_status:?}"
                );
                assert_eq!(
                    ledger.status(&event_ref),
                    Some(terminal_status),
                    "{label}/{retry_label} lifecycle"
                );
                assert_eq!(
                    ledger
                        .record_state(&event_ref)
                        .unwrap_or_else(|| panic!("{label}/{retry_label}: record state"))
                        .re_entries,
                    re_entries_before,
                    "{label}/{retry_label} re-entry counter"
                );
                assert_eq!(
                    ledger.delivery_count(),
                    deliveries_before,
                    "{label}/{retry_label} rejected insert must not consume delivery identity"
                );
                assert!(
                    ledger
                        .delivery_binding(&DeliveryIdentity::of_envelope(&retry.content.envelope))
                        .is_none(),
                    "{label}/{retry_label} delivery key remains free"
                );
            }

            let mut other = event_with_delivery(
                "event-other",
                "actor-1",
                "delivery-fresh-key",
                "fact-other",
                "tenant-1",
                1,
            );
            other.content_digest = must(digest_of_value(&other.content));
            assert_eq!(
                must(ledger.deliver_event(other, NOW)),
                DeliveryOutcome::Accepted,
                "{label}: the refused key must still admit a different record"
            );
        }
    }

    #[test]
    fn remediation_math_11_duplicate_resolution_delivery_does_not_reactivate() {
        for (label, kind, status) in [
            (
                "disputed",
                TransitionKind::Dispute,
                LifecycleStatus::Disputed,
            ),
            (
                "withdrawn",
                TransitionKind::Withdrawal,
                LifecycleStatus::Withdrawn,
            ),
        ] {
            let mut ledger = UnifiedEvidenceLedger::new();
            must(ledger.deliver_assessment(
                assessment_wire("assessment-1", "assessor-1", "delivery-1", "fact-1"),
                NOW,
            ));
            must(ledger.admit_outcome(
                outcome_wire("outcome-1", "observer-1", "delivery-2", "fact-2"),
                NOW,
            ));
            let resolution = resolution_wire(
                "resolution-1",
                "resolver-1",
                "delivery-3",
                "assessment-1",
                "outcome-1",
            );
            must(ledger.resolve(resolution.clone(), NOW));
            let resolution_ref =
                EvidenceRecordRef::Resolution(id("resolution-1", ResolutionId::new));
            let digest = resolution.content_digest.clone();
            let actor = if kind == TransitionKind::Withdrawal {
                "resolver-1"
            } else {
                "contestant-1"
            };
            must(ledger.apply_transition(
                transition_wire(
                    actor,
                    "delivery-4",
                    resolution_ref.clone(),
                    kind,
                    &digest,
                    None,
                ),
                NOW,
            ));
            assert_eq!(ledger.status(&resolution_ref), Some(status), "{label}");

            must(ledger.resolve(resolution, NOW));
            assert_eq!(
                ledger.status(&resolution_ref),
                Some(status),
                "duplicate resolution delivery must not reactivate {label}"
            );

            let mut fresh = resolution_wire(
                "resolution-1",
                "resolver-1",
                "delivery-fresh",
                "assessment-1",
                "outcome-1",
            );
            fresh.content.envelope.key_epoch = 2;
            fresh.content_digest = must(digest_of_value(&fresh.content));
            assert_eq!(
                ledger.resolve(fresh, NOW),
                Err(EvidenceContractError::ImmutableRecordIdentity),
                "{label} fresh identity"
            );
            assert_eq!(
                ledger.status(&resolution_ref),
                Some(status),
                "{label} preserved"
            );
        }
    }
}
