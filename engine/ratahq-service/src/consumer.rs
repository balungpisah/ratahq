//! Authenticated workload commands owned by the service.
//!
//! This module deliberately stops at the repository-approved boundary: signed evidence is
//! admitted under service-held policy, the first-party roster independently derives the
//! manifest, and execution remains withheld. There is no admitted-evidence-to-roster bridge in
//! production, so this code keeps direct evidence and contextual orientation separate and makes
//! the latter explicitly abstain instead of inventing a score.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};

use ratahq_engine::{
    AdmissionAudit, AdmissionPolicySet, AnchorDesignation, ConsumerId, DisplayAnnex,
    FirstPartyControlRoster, MechanismManifest, Observation, ObservationSnapshot,
    SignedControlReceipt, SnapshotEpoch, SubjectId,
};
use ratahq_tenancy::{
    domain::{
        ApplicationId, ApplicationLifecycleState, AttemptId, CredentialReference, RegistryRole,
        TransitionReason, UnixSeconds,
    },
    lifecycle::RecordedApprovals,
    record::{ApplicationRecordWire, TenantRecordWire},
    registry::{RegisterApplication, ResolutionOutcome},
};

use crate::{
    client_auth::{
        AuthorizedWorkload, ClientAssertionRequest, LifecycleExpectation, RegisteredWorkloadClient,
        RetentionPolicy, TokenEntropy, TokenOutcome, WorkloadGrant,
    },
    error::ServiceError,
    service::RataHqService,
};

pub const MANAGEMENT_SCOPE: &str = "management-onboard";
pub const SUBMISSION_SCOPE: &str = "trust-submit";
const MAX_COMMAND_BYTES: usize = 1024 * 1024;
const MAX_SUBJECTS: usize = 1_024;
const MAX_ANCHORS: usize = 1_024;
const MAX_OBSERVATIONS: usize = 10_000;
const MAX_EVIDENCE: usize = 4_096;
const MAX_DISPLAY_LABELS: usize = 2_048;
const MAX_DISPLAY_BYTES: usize = 256 * 1024;
const MAX_APPROVED_ONBOARDING_PACKAGES: usize = 256;
/// Lifecycle events one claim may accumulate. Every event re-appends the whole claim row with its
/// event-id list, so an unbounded history would grow each row towards the store's row cap.
pub const MAX_LIFECYCLE_EVENTS_PER_CLAIM: usize = 64;

/// Process-local startup configuration for the first management workload. It is not an HTTP
/// request and is accepted exactly once, before any workload registration exists.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InitialManagementAuthority {
    pub registration: RegisteredWorkloadClient,
    pub grant: WorkloadGrant,
    pub approved_packages: Vec<ApprovedConsumerPackage>,
    /// Independently supplied approval references used by the existing reviewed activation
    /// transition. The service never accepts these from the onboarding request.
    pub management_activation: ApplicationActivationDecision,
    pub retention_policy: RetentionPolicy,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ApprovedConsumerPackage {
    pub tenant_template: TenantRecordWire,
    pub application_template: ApplicationRecordWire,
    pub registration: RegisteredWorkloadClient,
    pub grant: WorkloadGrant,
    pub roster: FirstPartyControlRoster,
    pub admission_policies: AdmissionPolicySet,
    pub activation: ApplicationActivationDecision,
    pub application_registration_at: u64,
    pub application_credential_expires_at: u64,
}

/// One exact, service-configured lifecycle decision. Approval references remain the repository's
/// documented recorded references, not proof of independent custody.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationActivationDecision {
    pub approvals: RecordedApprovals,
    pub reason: TransitionReason,
    pub effective_at: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct ApplicationAuthority {
    roster: FirstPartyControlRoster,
    admission_policies: AdmissionPolicySet,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct OnboardingAuthority {
    tenant_template: TenantRecordWire,
    application_template: ApplicationRecordWire,
    registration: RegisteredWorkloadClient,
    grant: WorkloadGrant,
    roster: FirstPartyControlRoster,
    admission_policies: AdmissionPolicySet,
    activation: ApplicationActivationDecision,
    application_registration_at: u64,
    application_credential_expires_at: u64,
}

/// Restore-time semantic validation for the opaque package bytes held by client authority.
/// This keeps the public `ClientAuthState` restore seam from accepting a state no live startup
/// transition can produce.
pub(crate) struct OnboardingPackageSummary {
    pub client_id: String,
    pub tenant_id: String,
    pub tenant_bytes: Vec<u8>,
}

pub(crate) fn validate_onboarding_package(
    application_id: &str,
    bytes: &[u8],
) -> Option<OnboardingPackageSummary> {
    let Ok(package) = serde_json::from_slice::<OnboardingAuthority>(bytes) else {
        return None;
    };
    let tenant_id = package.tenant_template.tenant.as_str().to_owned();
    let mut credentials = package.application_template.credential_references.iter();
    let credential = credentials.next()?;
    let valid = application_id == package.application_template.application.as_str()
        && credentials.next().is_none()
        && package.application_template.owning_tenant.as_str() == tenant_id
        && package.registration.application_id == application_id
        && package.grant.application_id == application_id
        && package.registration.tenant_id == tenant_id
        && package.grant.tenant_id == tenant_id
        && package.registration.credential_reference == credential.as_str()
        && package.roster.operator_principal == *package.admission_policies.operator_principal()
        && package.application_registration_at < package.activation.effective_at
        && package.application_credential_expires_at
            > package.activation.effective_at.saturating_add(1)
        && ratahq_tenancy::record::TenantRecord::new(package.tenant_template.clone()).is_ok()
        && ratahq_tenancy::record::ApplicationRecord::new(package.application_template.clone())
            .is_ok()
        && crate::client_auth::ClientAuthAuthority::validate_registration_grant(
            &package.registration,
            &package.grant,
        )
        .is_ok();
    valid.then(|| OnboardingPackageSummary {
        client_id: package.registration.client_id,
        tenant_id,
        tenant_bytes: serde_json::to_vec(&package.tenant_template).unwrap_or_default(),
    })
}

pub(crate) fn application_authority_is_valid(bytes: &[u8]) -> bool {
    serde_json::from_slice::<ApplicationAuthority>(bytes).is_ok_and(|authority| {
        authority.roster.operator_principal == *authority.admission_policies.operator_principal()
    })
}

/// The management caller selects one exact startup-approved package. All authority coordinates
/// remain service configured.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ManagementOnboardingCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub application_id: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OnboardingResult {
    pub operation_id: String,
    pub client_id: String,
    pub workload_id: String,
    pub application_id: String,
    pub tenant_id: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "action", rename_all = "kebab-case")]
pub enum ClientLifecycleAction {
    RotateKey {
        key_id: String,
        verifying_key: [u8; 32],
    },
    DisableAuthority,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClientLifecycleCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub client_id: String,
    pub expected_client_epoch: u64,
    pub expected_key_epoch: u64,
    pub expected_grant_epoch: u64,
    pub action: ClientLifecycleAction,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClientLifecycleResult {
    pub operation_id: String,
    pub client_id: String,
    pub tenant_id: String,
    pub client_epoch: u64,
    pub key_epoch: u64,
    pub grant_epoch: u64,
    pub enabled: bool,
}

/// Snapshot input without authoritative consumer/application/tenant coordinates. The service
/// constructs `ObservationSnapshot.consumer_id` from the authorized workload.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SnapshotInput {
    pub snapshot_epoch: SnapshotEpoch,
    pub subjects: Vec<SubjectId>,
    pub anchors: Vec<AnchorDesignation>,
    pub observations: Vec<Observation>,
    #[serde(default)]
    pub display: DisplayAnnex,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ConsumerSubmissionCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub expected_grant_epoch: u64,
    pub snapshot: SnapshotInput,
    pub evidence: Vec<SignedControlReceipt>,
}

/// Reusable signal categories. A category constrains source/evidence semantics; the separately
/// persisted `signal_type` carries each platform's versioned local meaning.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContributionClaimType {
    Participation,
    Affirmation,
    Attestation,
    ExpertVoucher,
    VoucherVerification,
    SafetyReport,
    Role,
    ReviewedOutcome,
    Acknowledgment,
    TaskCompletion,
    Fulfilment,
    Observation,
    Reaction,
    SelfDeclaration,
    Credential,
    Interpretation,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContributionEvidenceKind {
    AppWitnessedActivity,
    HumanTestimony,
    HumanTestimonyReviewed,
    ReviewedOutcome,
    SelfDeclared,
    PlatformIssuedCredential,
    DerivedInterpretation,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ContributionOrigin {
    App,
    Human,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TestimonyVantage {
    Direct,
    Hearsay,
    Opinion,
    Unstated,
    Witnessed,
    Inferred,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ContributionPurpose {
    LivingRecord,
    StandingEvidence,
    Safety,
}

impl ContributionPurpose {
    fn as_str(self) -> &'static str {
        match self {
            Self::LivingRecord => "living_record",
            Self::StandingEvidence => "standing_evidence",
            Self::Safety => "safety",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContributionSensitivity {
    MemberVisible,
    Confidential,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContributionPeriod {
    pub starts_at_unix_seconds: u64,
    pub ends_at_unix_seconds: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContributionDomain {
    pub id: String,
    pub version: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContributionIncentiveContext {
    pub mechanisms: Vec<String>,
    pub description: String,
}

/// Affected parties are never guessed. A platform that cannot derive them records that
/// unavailability explicitly instead of turning absence into an empty fact.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(untagged)]
pub enum AffectedParties {
    Available(Vec<String>),
    Unavailable { unavailable: String },
}

/// Public realization of the fifteen-field claim envelope. Compound conceptual fields are
/// represented explicitly so absence can never be confused with an omitted transport value.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContributionClaimEnvelope {
    pub actor: String,
    pub subject: String,
    pub protected_origin_attribution: String,
    pub activity_context: String,
    pub witness_source: String,
    pub vantage: Option<TestimonyVantage>,
    pub authority: String,
    pub audience_purpose: ContributionPurpose,
    pub evidence_uris: Vec<String>,
    pub known_gaps: String,
    pub activity_at_unix_seconds: u64,
    pub observed_at_unix_seconds: u64,
    pub claimed_at_unix_seconds: u64,
    pub book_open_at_unix_seconds: u64,
    pub consent_grant_id: String,
    pub consent_recipient: String,
    pub consent_period: ContributionPeriod,
    pub contest_path: String,
    pub sensitivity: ContributionSensitivity,
    pub processing_basis: String,
    pub jurisdiction: String,
    pub affected_parties: AffectedParties,
    pub accountable_operator: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypedContributionClaim {
    pub claim_id: String,
    pub signal_type: String,
    pub evidence_kind: ContributionEvidenceKind,
    pub category: ContributionClaimType,
    pub origin: ContributionOrigin,
    pub envelope: ContributionClaimEnvelope,
    pub domain: Option<ContributionDomain>,
    pub claim_text: Option<String>,
    pub basis: Option<String>,
    pub modifier: Option<String>,
    pub stake: Option<u32>,
    pub outcome: Option<String>,
    pub criteria: Option<String>,
    pub role_label: Option<String>,
    pub period: Option<ContributionPeriod>,
    pub assisted_by: Option<String>,
    pub supersedes: Option<String>,
    pub value: Option<serde_json::Value>,
    pub incentive_context: Option<ContributionIncentiveContext>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubmitTypedClaimCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub expected_participation_epoch: u64,
    pub claim: TypedContributionClaim,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ContributionClaimState {
    Active,
    Withdrawn,
    Corrected,
    Superseded,
    Disputed,
    Revoked,
    Expired,
    Final,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct StoredContributionClaim {
    claim: TypedContributionClaim,
    participation_epoch: u64,
    state: ContributionClaimState,
    /// Orthogonal to substantive eligibility: `true` means a Finality event has been applied and
    /// the record refuses further lifecycle. `state == Final` is only ever written together with
    /// `finalized == true`; a record that says otherwise is not this format.
    finalized: bool,
    lifecycle_event_ids: Vec<String>,
}

impl StoredContributionClaim {
    fn projection_fields(&self) -> ratahq_store::ContributionProjectionFields {
        let envelope = &self.claim.envelope;
        ratahq_store::ContributionProjectionFields {
            grant_id: envelope.consent_grant_id.clone(),
            purpose: envelope.audience_purpose.as_str().to_owned(),
            recipient: envelope.consent_recipient.clone(),
            consent_start: envelope.consent_period.starts_at_unix_seconds,
            consent_end: envelope.consent_period.ends_at_unix_seconds,
            activity_at: envelope.activity_at_unix_seconds,
            confidential: envelope.sensitivity == ContributionSensitivity::Confidential,
            signal_type: self.claim.signal_type.clone(),
            state: match self.state {
                ContributionClaimState::Active | ContributionClaimState::Final => {
                    ratahq_store::ContributionProjectionState::Active
                }
                ContributionClaimState::Disputed => {
                    ratahq_store::ContributionProjectionState::Disputed
                }
                ContributionClaimState::Withdrawn
                | ContributionClaimState::Corrected
                | ContributionClaimState::Superseded
                | ContributionClaimState::Revoked
                | ContributionClaimState::Expired => {
                    ratahq_store::ContributionProjectionState::Ineligible
                }
            },
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TypedClaimResult {
    pub operation_id: String,
    pub claim_id: String,
    pub participation_epoch: u64,
    pub state: ContributionClaimState,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum ContributionLifecycleKind {
    Withdrawal,
    Correction,
    Supersession,
    Dispute,
    Revocation,
    Expiry,
    Finality,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContributionLifecycleEvent {
    pub event_id: String,
    pub target_claim_id: String,
    pub kind: ContributionLifecycleKind,
    pub actor: String,
    pub reason: String,
    pub occurred_at_unix_seconds: u64,
    pub replacement_claim_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct StoredContributionLifecycleEvent {
    event: ContributionLifecycleEvent,
    participation_epoch: u64,
    resulting_state: ContributionClaimState,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubmitLifecycleEventCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub expected_participation_epoch: u64,
    pub event: ContributionLifecycleEvent,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LifecycleEventResult {
    pub operation_id: String,
    pub event_id: String,
    pub claim_id: String,
    pub participation_epoch: u64,
    pub state: ContributionClaimState,
}

pub const DEFAULT_PASSPORT_LIMIT: u16 = 50;
pub const MAX_PASSPORT_LIMIT: u16 = 200;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerPresentedProjectionRequest {
    pub subject: String,
    pub owner_presentation_grant_id: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period: ContributionPeriod,
    pub after_claim_id: Option<String>,
    pub limit: Option<u16>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignalTypeCounts {
    pub active: u32,
    pub disputed: u32,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PassportSignal {
    pub claim: TypedContributionClaim,
    pub state: ContributionClaimState,
    pub finalized: bool,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContributionCoverageState {
    ObservedActivity,
    DeclaredInactivity,
    NotObserved,
    NotIntegrated,
    NotDisclosed,
    Unknown,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PassportProjection {
    pub subject: String,
    pub owner_presentation_grant_id: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period: ContributionPeriod,
    pub signals: Vec<PassportSignal>,
    pub counts_by_type: BTreeMap<String, SignalTypeCounts>,
    pub next_cursor: Option<String>,
    pub coverage_states: Vec<ContributionCoverageState>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DisputeState {
    pub claim_id: String,
    pub participation_epoch: u64,
    pub state: ContributionClaimState,
    pub lifecycle_event_ids: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContextualOrientationPurpose {
    SocialColdStart,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContextualOrientationMode {
    CommonStanding,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContextualOrientationContext {
    pub purpose: ContextualOrientationPurpose,
    pub mode: ContextualOrientationMode,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContextualOrientationCoverage {
    pub eligible_subject_count: usize,
    pub oriented_subject_count: usize,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContextualOrientationLineage {
    pub input_manifest_sha256: String,
    pub candidate_id: String,
    pub technical_advancement_package_sha256: Option<String>,
    pub external_authorization_id: Option<String>,
    pub method_release: Option<String>,
    pub parameter_set_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum OrientationBand {
    Cautionary,
    Indeterminate,
    Supportive,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ConfidenceBand {
    Low,
    Moderate,
    High,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GraphEvidenceSufficiency {
    Sparse,
    Adequate,
    Strong,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectContextualOrientation {
    pub orientation: OrientationBand,
    pub confidence: ConfidenceBand,
    pub graph_evidence_sufficiency: GraphEvidenceSufficiency,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContextualAbstentionReason {
    PropagationNotAuthorized,
    InsufficientEvidence,
    ConfidenceBelowThreshold,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContextualOrientationLimitation {
    HiddenCommonControl,
    RepresentativeValidityUnestablished,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "status", rename_all = "kebab-case", deny_unknown_fields)]
pub enum ContextualOrientationOutcome {
    Available {
        orientations: BTreeMap<String, SubjectContextualOrientation>,
    },
    Abstained {
        reason: ContextualAbstentionReason,
        limitations: Vec<ContextualOrientationLimitation>,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContextualOrientationChannel {
    pub context: ContextualOrientationContext,
    pub coverage: ContextualOrientationCoverage,
    pub lineage: ContextualOrientationLineage,
    pub outcome: ContextualOrientationOutcome,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TrustResult {
    pub operation_id: String,
    pub client_id: String,
    pub workload_id: String,
    pub application_id: String,
    pub tenant_id: String,
    pub evidence_admission: AdmissionAudit,
    pub manifest: MechanismManifest,
    pub contextual_orientation: ContextualOrientationChannel,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OperationView<T> {
    pub result: T,
    /// Exact canonical bytes durably sealed for this operation. Exact replay returns these
    /// bytes, not a newly formatted approximation.
    pub result_bytes: Vec<u8>,
}

/// An authorized, validated command and its canonical durable intent. Only this module can
/// construct one; persistence checks its immutable operation row before staging the command.
pub(crate) struct PreparedConsumerOperation<C> {
    command: C,
    intent: ConsumerOperationIntent,
}

impl<C> PreparedConsumerOperation<C> {
    pub(crate) fn key(&self) -> &ratahq_store::OperationKey {
        &self.intent.key
    }

    pub(crate) fn fingerprint(&self) -> &str {
        &self.intent.fingerprint
    }

    pub(crate) fn command(&self) -> &C {
        &self.command
    }

    pub(crate) fn workload(&self) -> &AuthorizedWorkload {
        &self.intent.workload
    }
}

pub(crate) struct TypedClaimRows {
    pub claim_key: String,
    pub subject_key: String,
    pub claim: Option<ratahq_store::StoredContributionRecord>,
    pub first_subject_claim: Option<ratahq_store::StoredContributionRecord>,
}

pub(crate) struct LifecycleEventRows {
    pub claim_key: String,
    pub event_key: String,
    pub claim: Option<ratahq_store::StoredContributionRecord>,
    pub event: Option<ratahq_store::StoredContributionRecord>,
    pub replacement_claim: Option<ratahq_store::StoredContributionRecord>,
}

/// The durable result shape of exactly one consumer operation kind. Receipt reads filter by this
/// kind, so an operation id presented through another operation's route is simply absent.
pub trait ConsumerOperationResult: DeserializeOwned {
    const OPERATION_KIND: &'static str;
}

impl ConsumerOperationResult for OnboardingResult {
    const OPERATION_KIND: &'static str = "onboard";
}

impl ConsumerOperationResult for ClientLifecycleResult {
    const OPERATION_KIND: &'static str = "client-lifecycle";
}

impl ConsumerOperationResult for TrustResult {
    const OPERATION_KIND: &'static str = "submit";
}

impl ConsumerOperationResult for TypedClaimResult {
    const OPERATION_KIND: &'static str = "typed-claim";
}

impl ConsumerOperationResult for LifecycleEventResult {
    const OPERATION_KIND: &'static str = "lifecycle-event";
}

struct ConsumerOperationIntent {
    workload: AuthorizedWorkload,
    key: ratahq_store::OperationKey,
    operation_id: String,
    fingerprint: String,
}

impl ConsumerOperationIntent {
    fn new(
        workload: AuthorizedWorkload,
        kind: &str,
        idempotency_key: &str,
        fingerprint: String,
    ) -> Self {
        let operation_id = operation_key(&workload, kind, idempotency_key);
        let key = ratahq_store::OperationKey {
            client_id: workload.client_id.clone(),
            application_id: workload.application_id.clone(),
            tenant_id: workload.tenant_id.clone(),
            api_major: "1".to_owned(),
            operation_kind: kind.to_owned(),
            idempotency_key: idempotency_key.to_owned(),
        };
        Self {
            workload,
            key,
            operation_id,
            fingerprint,
        }
    }
}

impl RataHqService {
    /// Install the process-configured first management authority. This seam is deliberately
    /// crate-owned startup work, never a maintenance-token or transport operation.
    pub fn install_initial_management_authority(
        &mut self,
        initial: InitialManagementAuthority,
    ) -> Result<(), ServiceError> {
        if !initial
            .grant
            .scopes
            .iter()
            .any(|scope| scope == MANAGEMENT_SCOPE)
        {
            return consumer_refusal(
                "management-scope-missing",
                "the initial grant lacks the fixed management onboarding scope",
            );
        }
        if initial.registration.application_id != initial.grant.application_id
            || initial.registration.tenant_id != initial.grant.tenant_id
        {
            return consumer_refusal(
                "management-authority-incoherent",
                "startup authority coordinates disagree",
            );
        }
        let management_application =
            ApplicationId::new(initial.registration.application_id.clone())?;
        match self.registry().lifecycle_state(&management_application) {
            Some(ApplicationLifecycleState::Proposed) => {
                self.registry_consumer_transition(
                    ratahq_tenancy::registry::TransitionApplication {
                        application: management_application.clone(),
                        to: ApplicationLifecycleState::InReview,
                        reason: initial.management_activation.reason.clone(),
                        approvals: RecordedApprovals::none(),
                        actor_role: RegistryRole::TenantApplicationAdministrator,
                        now: UnixSeconds(initial.management_activation.effective_at),
                        reactivation_credential: None,
                        reactivation_rotation_window: None,
                    },
                )?;
                self.registry_consumer_transition(
                    ratahq_tenancy::registry::TransitionApplication {
                        application: management_application,
                        to: ApplicationLifecycleState::Active,
                        reason: initial.management_activation.reason.clone(),
                        approvals: initial.management_activation.approvals.clone(),
                        actor_role: RegistryRole::TenantApplicationAdministrator,
                        now: UnixSeconds(
                            initial.management_activation.effective_at.saturating_add(1),
                        ),
                        reactivation_credential: None,
                        reactivation_rotation_window: None,
                    },
                )?;
            }
            Some(ApplicationLifecycleState::Active | ApplicationLifecycleState::Restricted) => {}
            _ => {
                return consumer_refusal(
                    "application-not-active",
                    "management application is not serving",
                );
            }
        }
        if initial.approved_packages.is_empty()
            || initial.approved_packages.len() > MAX_APPROVED_ONBOARDING_PACKAGES
        {
            return consumer_refusal(
                "application-onboarding-package-bound",
                "startup must configure between one and 256 exact onboarding packages",
            );
        }
        let mut packages = BTreeMap::new();
        let mut package_clients = BTreeSet::from([initial.registration.client_id.clone()]);
        let mut tenant_templates = BTreeMap::new();
        for package in initial.approved_packages {
            crate::client_auth::ClientAuthAuthority::validate_registration_grant(
                &package.registration,
                &package.grant,
            )?;
            let application_id = package.application_template.application.as_str().to_owned();
            let tenant_id = package.tenant_template.tenant.as_str();
            if package.application_template.owning_tenant.as_str() != tenant_id
                || package.registration.application_id != application_id
                || package.grant.application_id != application_id
                || package.registration.tenant_id != tenant_id
                || package.grant.tenant_id != tenant_id
                || package.roster.operator_principal
                    != *package.admission_policies.operator_principal()
            {
                return consumer_refusal(
                    "management-authority-incoherent",
                    "an approved package has inconsistent service-owned coordinates",
                );
            }
            ratahq_tenancy::record::TenantRecord::new(package.tenant_template.clone())?;
            ratahq_tenancy::record::ApplicationRecord::new(package.application_template.clone())?;
            if !package_clients.insert(package.registration.client_id.clone()) {
                return consumer_refusal(
                    "application-onboarding-package-conflict",
                    "startup configured one client identifier in more than one authority",
                );
            }
            match tenant_templates.insert(tenant_id.to_owned(), package.tenant_template.clone()) {
                Some(existing) if existing != package.tenant_template => {
                    return consumer_refusal(
                        "application-onboarding-package-conflict",
                        "startup configured conflicting records for one tenant",
                    );
                }
                _ => {}
            }
            let encoded = encode(&OnboardingAuthority {
                tenant_template: package.tenant_template,
                application_template: package.application_template,
                registration: package.registration,
                grant: package.grant,
                roster: package.roster,
                admission_policies: package.admission_policies,
                activation: package.activation,
                application_registration_at: package.application_registration_at,
                application_credential_expires_at: package.application_credential_expires_at,
            })?;
            if packages.insert(application_id, encoded).is_some() {
                return consumer_refusal(
                    "application-onboarding-package-conflict",
                    "startup configured the same application package more than once",
                );
            }
        }
        self.client_authority_mut().install_initial(
            initial.registration,
            initial.grant,
            packages,
            initial.retention_policy,
        )?;
        Ok(())
    }

    /// Read-only token-exchange filter: the same registration, serving, and assertion checks
    /// as `exchange_client_assertion` without replay capacity, mutation, or sealing. A caller
    /// may refuse early on its error; success authorizes nothing.
    pub fn preverify_client_assertion(
        &self,
        request: ClientAssertionRequest<'_>,
        now: u64,
    ) -> Result<(), ServiceError> {
        crate::client_auth::validate_consumer_identifier(request.client_id)?;
        self.require_serving_registration(request.client_id, now)?;
        Ok(self.client_authority().preverify_registered(request, now)?)
    }

    /// Authenticate and issue a short-lived opaque token as one state transition. A caller must
    /// run this through `PersistedService::commit` before returning the token.
    pub fn exchange_client_assertion(
        &mut self,
        request: ClientAssertionRequest<'_>,
        entropy: TokenEntropy,
        now: u64,
    ) -> Result<TokenOutcome, ServiceError> {
        crate::client_auth::validate_consumer_identifier(request.client_id)?;
        self.require_serving_registration(request.client_id, now)?;
        let authenticated = self
            .client_authority_mut()
            .authenticate_registered(request, now)?;
        Ok(self
            .client_authority_mut()
            .issue_registered_token(&authenticated, entropy, now)?)
    }

    pub(crate) fn prepare_onboarding(
        &self,
        presented_token: &str,
        command: ManagementOnboardingCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<ManagementOnboardingCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        let manager = self.authorize(presented_token, MANAGEMENT_SCOPE, now)?;
        let intent = ConsumerOperationIntent::new(
            manager,
            OnboardingResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint(&command)?,
        );
        Ok(PreparedConsumerOperation { command, intent })
    }

    pub(crate) fn prepare_client_lifecycle(
        &self,
        presented_token: &str,
        command: ClientLifecycleCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<ClientLifecycleCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        crate::client_auth::validate_consumer_identifier(&command.client_id)?;
        let manager = self.authorize(presented_token, MANAGEMENT_SCOPE, now)?;
        if command.client_id == manager.client_id {
            return consumer_refusal(
                "client-lifecycle-self-refused",
                "a bearer cannot rotate or revoke its own authority",
            );
        }
        let intent = ConsumerOperationIntent::new(
            manager,
            ClientLifecycleResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint(&command)?,
        );
        Ok(PreparedConsumerOperation { command, intent })
    }

    pub(crate) fn prepare_trust_input(
        &self,
        presented_token: &str,
        command: ConsumerSubmissionCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<ConsumerSubmissionCommand>, ServiceError> {
        check_submission(&command)?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let grant =
            self.client_authority()
                .grant(&workload.client_id)
                .ok_or(ServiceError::ClientAuth(
                    crate::client_auth::ClientAuthError::InvalidGrant,
                ))?;
        if command.expected_grant_epoch != grant.grant_epoch {
            return consumer_refusal("authority-stale", "the expected grant epoch is not current");
        }
        let intent = ConsumerOperationIntent::new(
            workload,
            TrustResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint(&command)?,
        );
        Ok(PreparedConsumerOperation { command, intent })
    }

    pub(crate) fn prepare_typed_claim(
        &self,
        presented_token: &str,
        mut command: SubmitTypedClaimCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<SubmitTypedClaimCommand>, ServiceError> {
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        stamp_workload_provenance(&mut command.claim, &workload);
        check_command(&command.idempotency_key, &command)?;
        validate_typed_claim(&command.claim)?;
        // Receipt time is transport metadata; provenance and semantic claim content are bound.
        let fingerprint = fingerprint(&(command.expected_participation_epoch, &command.claim))?;
        let intent = ConsumerOperationIntent::new(
            workload,
            TypedClaimResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint,
        );
        Ok(PreparedConsumerOperation { command, intent })
    }

    pub(crate) fn prepare_contribution_lifecycle_event(
        &self,
        presented_token: &str,
        command: SubmitLifecycleEventCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<SubmitLifecycleEventCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        validate_lifecycle_event(&command.event)?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let intent = ConsumerOperationIntent::new(
            workload,
            LifecycleEventResult::OPERATION_KIND,
            &command.idempotency_key,
            lifecycle_fingerprint(&command)?,
        );
        Ok(PreparedConsumerOperation { command, intent })
    }

    pub(crate) fn onboard_workload(
        &mut self,
        prepared: PreparedConsumerOperation<ManagementOnboardingCommand>,
        now: u64,
    ) -> Result<OperationView<OnboardingResult>, ServiceError> {
        let PreparedConsumerOperation { command, intent } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let operation_key = &intent.operation_id;
        let authority_bytes = self
            .client_authority()
            .onboarding_package(&command.application_id)
            .ok_or_else(|| ServiceError::ConsumerRefused {
                code: "application-onboarding-not-approved",
                detail: "requested application has no exact startup-approved package".to_owned(),
            })?;
        let onboarding: OnboardingAuthority = decode(authority_bytes)?;
        if onboarding.application_template.application.as_str() != command.application_id {
            return consumer_refusal(
                "application-onboarding-not-approved",
                "requested application does not match its approved package",
            );
        }

        let active_at = onboarding.activation.effective_at.saturating_add(1);
        if onboarding.application_registration_at >= onboarding.activation.effective_at
            || onboarding.application_credential_expires_at <= active_at
            || onboarding.application_credential_expires_at <= now
        {
            return consumer_refusal(
                "application-onboarding-not-approved",
                "approved application credential expiry is not in the future",
            );
        }
        let application_id = onboarding.application_template.application.clone();
        let mut credentials = onboarding.application_template.credential_references.iter();
        let credential =
            credentials
                .next()
                .cloned()
                .ok_or_else(|| ServiceError::ConsumerRefused {
                    code: "application-onboarding-not-approved",
                    detail: "approved package has no exact credential reference".to_owned(),
                })?;
        if credentials.next().is_some() {
            return consumer_refusal(
                "application-onboarding-not-approved",
                "approved package must name exactly one credential reference",
            );
        }
        let credential_reference = credential.as_str().to_owned();
        if onboarding.registration.credential_reference != credential_reference {
            return consumer_refusal(
                "application-onboarding-not-approved",
                "approved client is not bound to the package credential reference",
            );
        }
        let tenant_record =
            ratahq_tenancy::record::TenantRecord::new(onboarding.tenant_template.clone())?;
        match self.registry().tenant(tenant_record.tenant()) {
            Some(existing) if existing == &tenant_record => {}
            Some(_) => {
                return consumer_refusal(
                    "application-onboarding-not-approved",
                    "approved tenant identifier already has different durable meaning",
                );
            }
            None => self.registry_consumer_tenant_registration(tenant_record)?,
        }
        let application_wire = onboarding.application_template;
        let record = ratahq_tenancy::record::ApplicationRecord::new(application_wire)?;
        self.client_authority_mut()
            .consume_onboarding_package(&command.application_id)?;
        self.registry_consumer_registration(RegisterApplication {
            record,
            attempt: AttemptId::new(operation_key.clone())?,
            credential,
            credential_expires_at: Some(UnixSeconds(onboarding.application_credential_expires_at)),
            now: UnixSeconds(onboarding.application_registration_at),
            actor_role: RegistryRole::TenantApplicationAdministrator,
        })?;
        self.registry_consumer_transition(ratahq_tenancy::registry::TransitionApplication {
            application: application_id.clone(),
            to: ApplicationLifecycleState::InReview,
            reason: onboarding.activation.reason.clone(),
            approvals: RecordedApprovals::none(),
            actor_role: RegistryRole::TenantApplicationAdministrator,
            now: UnixSeconds(onboarding.activation.effective_at),
            reactivation_credential: None,
            reactivation_rotation_window: None,
        })?;
        self.registry_consumer_transition(ratahq_tenancy::registry::TransitionApplication {
            application: application_id.clone(),
            to: ApplicationLifecycleState::Active,
            reason: onboarding.activation.reason,
            approvals: onboarding.activation.approvals,
            actor_role: RegistryRole::TenantApplicationAdministrator,
            now: UnixSeconds(active_at),
            reactivation_credential: None,
            reactivation_rotation_window: None,
        })?;
        let registered_application = application_id.to_string();
        let new_application_authority = encode(&ApplicationAuthority {
            roster: onboarding.roster,
            admission_policies: onboarding.admission_policies,
        })?;

        let registration = onboarding.registration;
        let grant = onboarding.grant;
        let registered_client = registration.client_id.clone();
        let registered_workload = registration.workload_id.clone();
        let registered_tenant = registration.tenant_id.clone();
        self.client_authority_mut().register(registration, grant)?;
        self.client_authority_mut()
            .put_application_authority(&registered_application, new_application_authority)?;

        let result = OnboardingResult {
            operation_id: operation_key.clone(),
            client_id: registered_client,
            workload_id: registered_workload,
            application_id: registered_application,
            tenant_id: registered_tenant,
        };
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }

    pub(crate) fn manage_client_lifecycle(
        &mut self,
        prepared: PreparedConsumerOperation<ClientLifecycleCommand>,
        now: u64,
    ) -> Result<OperationView<ClientLifecycleResult>, ServiceError> {
        let PreparedConsumerOperation { command, intent } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let manager = &intent.workload;
        let operation_id = &intent.operation_id;
        let expectation = LifecycleExpectation {
            client_id: command.client_id.clone(),
            tenant_id: manager.tenant_id.clone(),
            expected_client_epoch: command.expected_client_epoch,
            expected_key_epoch: command.expected_key_epoch,
            expected_grant_epoch: command.expected_grant_epoch,
        };
        let (client_epoch, key_epoch, grant_epoch, enabled) = match &command.action {
            ClientLifecycleAction::RotateKey {
                key_id,
                verifying_key,
            } => self.client_authority_mut().rotate_registered_key(
                &expectation,
                key_id.clone(),
                *verifying_key,
            )?,
            ClientLifecycleAction::DisableAuthority => self
                .client_authority_mut()
                .disable_registered_authority(&expectation)?,
        };
        let result = ClientLifecycleResult {
            operation_id: operation_id.clone(),
            client_id: command.client_id.clone(),
            tenant_id: manager.tenant_id.clone(),
            client_epoch,
            key_epoch,
            grant_epoch,
            enabled,
        };
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }

    pub(crate) fn submit_trust_input(
        &mut self,
        prepared: PreparedConsumerOperation<ConsumerSubmissionCommand>,
        now: u64,
    ) -> Result<OperationView<TrustResult>, ServiceError> {
        let PreparedConsumerOperation { command, intent } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let workload = &intent.workload;
        let operation_key = &intent.operation_id;
        let authority_bytes = self
            .client_authority()
            .application_authority(&workload.application_id)
            .ok_or_else(|| ServiceError::StartRefused {
                detail: "the authorized application has no service-owned computation authority"
                    .to_owned(),
            })?;
        let authority: ApplicationAuthority = decode(authority_bytes)?;
        let snapshot = ObservationSnapshot {
            consumer_id: ConsumerId::new(workload.application_id.clone())
                .map_err(engine_refusal)?,
            snapshot_epoch: command.snapshot.snapshot_epoch,
            subjects: command.snapshot.subjects,
            anchors: command.snapshot.anchors,
            observations: command.snapshot.observations,
            display: command.snapshot.display,
        };
        let evidence_admission = authority
            .admission_policies
            .audit_dispositions(&snapshot.subjects, &command.evidence)
            .map_err(engine_refusal)?;
        // Intentionally separate: repository evidence authorizes no bridge from admitted third-
        // party evidence to the first-party roster used by manifest derivation.
        let manifest = snapshot
            .to_mechanism_manifest(&authority.roster)
            .map_err(engine_refusal)?;
        let contextual_orientation = ContextualOrientationChannel {
            context: ContextualOrientationContext {
                purpose: ContextualOrientationPurpose::SocialColdStart,
                mode: ContextualOrientationMode::CommonStanding,
            },
            coverage: ContextualOrientationCoverage {
                eligible_subject_count: 0,
                oriented_subject_count: 0,
            },
            lineage: ContextualOrientationLineage {
                input_manifest_sha256: manifest.mechanism_sha256.clone(),
                candidate_id: crate::TWO_CHANNEL_CANDIDATE_ID.to_owned(),
                technical_advancement_package_sha256: None,
                external_authorization_id: None,
                method_release: None,
                parameter_set_id: None,
            },
            outcome: ContextualOrientationOutcome::Abstained {
                reason: ContextualAbstentionReason::PropagationNotAuthorized,
                limitations: vec![
                    ContextualOrientationLimitation::HiddenCommonControl,
                    ContextualOrientationLimitation::RepresentativeValidityUnestablished,
                ],
            },
        };
        let result = TrustResult {
            operation_id: operation_key.clone(),
            client_id: workload.client_id.clone(),
            workload_id: workload.workload_id.clone(),
            application_id: workload.application_id.clone(),
            tenant_id: workload.tenant_id.clone(),
            evidence_admission,
            manifest,
            contextual_orientation,
        };
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }

    pub(crate) fn submit_typed_claim(
        &mut self,
        prepared: PreparedConsumerOperation<SubmitTypedClaimCommand>,
        rows: TypedClaimRows,
        now: u64,
    ) -> Result<OperationView<TypedClaimResult>, ServiceError> {
        let PreparedConsumerOperation { command, intent } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let operation_id = &intent.operation_id;
        let subject_epoch = rows
            .first_subject_claim
            .as_ref()
            .map(decode_contribution_claim)
            .transpose()?
            .map(|claim| claim.participation_epoch);
        if command.expected_participation_epoch == 0
            || subject_epoch.is_some_and(|epoch| epoch != command.expected_participation_epoch)
        {
            return consumer_refusal(
                "participation-epoch-mismatch",
                "the expected participation epoch is not current",
            );
        }
        if rows.claim.is_some() {
            return consumer_refusal(
                "claim-conflict",
                "claim identifier already names a different admitted claim",
            );
        }
        let stored = StoredContributionClaim {
            claim: command.claim.clone(),
            participation_epoch: command.expected_participation_epoch,
            state: ContributionClaimState::Active,
            finalized: false,
            lifecycle_event_ids: Vec::new(),
        };
        self.client_authority_mut().stage_contribution_record(
            ratahq_store::ContributionRecordKind::Claim,
            rows.claim_key,
            rows.subject_key,
            encode(&stored)?,
            Some(stored.projection_fields()),
        )?;
        let result = TypedClaimResult {
            operation_id: operation_id.clone(),
            claim_id: command.claim.claim_id,
            participation_epoch: command.expected_participation_epoch,
            state: ContributionClaimState::Active,
        };
        store_view(self, intent, now, now, result)
    }

    pub(crate) fn submit_contribution_lifecycle_event(
        &mut self,
        prepared: PreparedConsumerOperation<SubmitLifecycleEventCommand>,
        rows: LifecycleEventRows,
        now: u64,
    ) -> Result<OperationView<LifecycleEventResult>, ServiceError> {
        let PreparedConsumerOperation { command, intent } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let workload = &intent.workload;
        let operation_id = &intent.operation_id;
        let stored_row = rows
            .claim
            .as_ref()
            .ok_or_else(|| ServiceError::ConsumerRefused {
                code: "claim-not-found",
                detail: "target claim is not admitted for this workload".to_owned(),
            })?;
        let mut stored = decode_contribution_claim(stored_row)?;
        if stored.participation_epoch != command.expected_participation_epoch {
            return consumer_refusal(
                "participation-epoch-mismatch",
                "the expected participation epoch is not current",
            );
        }

        if rows.event.is_some() {
            return consumer_refusal(
                "lifecycle-event-conflict",
                "event identifier already names a different lifecycle event",
            );
        }
        let replacement = rows
            .replacement_claim
            .as_ref()
            .map(decode_contribution_claim)
            .transpose()?;
        let next_state = lifecycle_next_state(&mut stored, &command.event, replacement.as_ref())?;
        stored
            .lifecycle_event_ids
            .push(command.event.event_id.clone());
        let event = StoredContributionLifecycleEvent {
            event: command.event.clone(),
            participation_epoch: command.expected_participation_epoch,
            resulting_state: next_state,
        };
        self.client_authority_mut().stage_contribution_record(
            ratahq_store::ContributionRecordKind::Event,
            rows.event_key,
            rows.claim_key.clone(),
            encode(&event)?,
            None,
        )?;
        self.client_authority_mut().stage_contribution_record(
            ratahq_store::ContributionRecordKind::Claim,
            rows.claim_key,
            contribution_key(workload, &stored.claim.envelope.subject),
            encode(&stored)?,
            Some(stored.projection_fields()),
        )?;
        let result = LifecycleEventResult {
            operation_id: operation_id.clone(),
            event_id: command.event.event_id,
            claim_id: command.event.target_claim_id,
            participation_epoch: command.expected_participation_epoch,
            state: next_state,
        };
        store_view(self, intent, now, now, result)
    }

    pub(crate) fn prepare_passport_read(
        &self,
        presented_token: &str,
        request: &OwnerPresentedProjectionRequest,
        now: u64,
    ) -> Result<ratahq_store::ContributionProjectionQuery, ServiceError> {
        validate_projection_request(request)?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        Ok(ratahq_store::ContributionProjectionQuery {
            scope_key: contribution_key(&workload, &request.subject),
            grant_id: request.owner_presentation_grant_id.clone(),
            purpose: request.purpose.as_str().to_owned(),
            recipient: request.recipient.clone(),
            period_start: request.period.starts_at_unix_seconds,
            period_end: request.period.ends_at_unix_seconds,
            after_record_key: request
                .after_claim_id
                .as_deref()
                .map(|claim_id| contribution_key(&workload, claim_id)),
            limit: request.limit.unwrap_or(DEFAULT_PASSPORT_LIMIT),
        })
    }

    pub(crate) fn project_contribution_page(
        request: &OwnerPresentedProjectionRequest,
        query: &ratahq_store::ContributionProjectionQuery,
        page: ratahq_store::ContributionProjectionPage,
    ) -> Result<PassportProjection, ServiceError> {
        let limit = usize::from(request.limit.unwrap_or(DEFAULT_PASSPORT_LIMIT));
        if !page.matched_grant {
            return consumer_refusal(
                "owner-presentation-refused",
                "no admitted claim binds this subject, purpose, recipient, period, and owner-presented grant",
            );
        }
        let invalid_page = || ServiceError::DurableStateUnreadable {
            detail: "stored contribution page violates its authorized selection".to_owned(),
        };
        if page.records.len() > limit + 1 {
            return Err(invalid_page());
        }
        let counts_by_type = page
            .counts_by_type
            .into_iter()
            .map(|(signal_type, counts)| {
                Ok((
                    signal_type,
                    SignalTypeCounts {
                        active: projection_count(counts.active)?,
                        disputed: projection_count(counts.disputed)?,
                    },
                ))
            })
            .collect::<Result<BTreeMap<_, _>, ServiceError>>()?;
        let mut signals = Vec::with_capacity(page.records.len());
        let mut previous_key = query.after_record_key.as_deref();
        for row in &page.records {
            let fields = row.projection.as_ref().ok_or_else(invalid_page)?;
            if row.scope_key != query.scope_key
                || previous_key.is_some_and(|key| row.record_key.as_str() <= key)
                || fields.grant_id != query.grant_id
                || fields.purpose != query.purpose
                || fields.recipient != query.recipient
                || fields.consent_start > query.period_end
                || fields.consent_end < query.period_start
                || fields.activity_at < query.period_start
                || fields.activity_at > query.period_end
                || fields.state == ratahq_store::ContributionProjectionState::Ineligible
                || (fields.confidential && query.purpose != "safety")
            {
                return Err(invalid_page());
            }
            let stored = decode_contribution_claim(row)?;
            signals.push(PassportSignal {
                claim: stored.claim,
                state: stored.state,
                finalized: stored.finalized,
            });
            previous_key = Some(&row.record_key);
        }
        let next_cursor = if signals.len() > limit {
            let cursor = signals[limit - 1].claim.claim_id.clone();
            signals.truncate(limit);
            Some(cursor)
        } else {
            None
        };
        let coverage_states = if counts_by_type.is_empty() {
            vec![ContributionCoverageState::NotObserved]
        } else {
            vec![ContributionCoverageState::ObservedActivity]
        };
        Ok(PassportProjection {
            subject: request.subject.clone(),
            owner_presentation_grant_id: request.owner_presentation_grant_id.clone(),
            purpose: request.purpose,
            recipient: request.recipient.clone(),
            period: request.period.clone(),
            signals,
            counts_by_type,
            next_cursor,
            coverage_states,
        })
    }

    pub(crate) fn prepare_dispute_read(
        &self,
        presented_token: &str,
        claim_id: &str,
        now: u64,
    ) -> Result<String, ServiceError> {
        validate_text("claim_id", claim_id, 128)?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        Ok(contribution_key(&workload, claim_id))
    }

    pub(crate) fn dispute_state_from_row(
        row: Option<ratahq_store::StoredContributionRecord>,
    ) -> Result<DisputeState, ServiceError> {
        let row = row.ok_or_else(|| ServiceError::ConsumerRefused {
            code: "claim-not-found",
            detail: "claim is not admitted for this workload".to_owned(),
        })?;
        let stored = decode_contribution_claim(&row)?;
        Ok(DisputeState {
            claim_id: stored.claim.claim_id,
            participation_epoch: stored.participation_epoch,
            state: stored.state,
            lifecycle_event_ids: stored.lifecycle_event_ids,
        })
    }

    pub(crate) fn authorize(
        &self,
        token: &str,
        scope: &str,
        now: u64,
    ) -> Result<AuthorizedWorkload, ServiceError> {
        // Audience and purpose are service-held grant values. A protected request never chooses
        // either coordinate; it only proves possession of the token bound to them.
        let registration_client = self
            .client_authority()
            .authorize_registered_any_context(token, scope, now)?;
        self.require_serving_registration(&registration_client.client_id, now)?;
        Ok(registration_client)
    }

    fn require_serving_registration(&self, client_id: &str, now: u64) -> Result<(), ServiceError> {
        let registration =
            self.client_authority()
                .registration(client_id)
                .ok_or(ServiceError::ClientAuth(
                    crate::client_auth::ClientAuthError::UnknownClient,
                ))?;
        let environment = match registration.environment.as_str() {
            "production" => ratahq_tenancy::domain::Environment::Production,
            "staging" => ratahq_tenancy::domain::Environment::Staging,
            "development" => ratahq_tenancy::domain::Environment::Development,
            "local" => ratahq_tenancy::domain::Environment::Local,
            _ => {
                return consumer_refusal(
                    "application-context-invalid",
                    "registered environment is unknown",
                );
            }
        };
        let credential = CredentialReference::new(registration.credential_reference.clone())?;
        match self
            .registry()
            .resolve_application(&credential, environment, UnixSeconds(now))?
        {
            ResolutionOutcome::Resolved(context) | ResolutionOutcome::Restricted(context)
                if context.application().as_str() == registration.application_id
                    && context.owning_tenant().as_str() == registration.tenant_id =>
            {
                Ok(())
            }
            ResolutionOutcome::Resolved(_) | ResolutionOutcome::Restricted(_) => consumer_refusal(
                "application-context-mismatch",
                "registry ownership differs from workload authority",
            ),
            ResolutionOutcome::Suspended { .. } | ResolutionOutcome::Tombstoned { .. } => {
                consumer_refusal(
                    "application-not-active",
                    "registered application is not serving",
                )
            }
        }
    }
}

fn contribution_prefix(workload: &AuthorizedWorkload) -> String {
    format!(
        "{}\u{1f}{}\u{1f}",
        workload.tenant_id, workload.application_id
    )
}

fn stamp_workload_provenance(claim: &mut TypedContributionClaim, workload: &AuthorizedWorkload) {
    let platform_authority = format!(
        "tenant:{}/application:{}",
        workload.tenant_id, workload.application_id
    );
    claim.envelope.protected_origin_attribution = platform_authority.clone();
    claim.envelope.witness_source = workload.application_id.clone();
    claim.envelope.accountable_operator = platform_authority;
}

fn projection_count(count: u64) -> Result<u32, ServiceError> {
    u32::try_from(count).map_err(|_| ServiceError::ConsumerRefused {
        code: "projection-count-exhausted",
        detail: "a bounded signal-type count cannot be represented".to_owned(),
    })
}

pub(crate) fn contribution_key(workload: &AuthorizedWorkload, identifier: &str) -> String {
    format!("{}{identifier}", contribution_prefix(workload))
}

fn decode_contribution_claim(
    row: &ratahq_store::StoredContributionRecord,
) -> Result<StoredContributionClaim, ServiceError> {
    let invalid = || ServiceError::DurableStateUnreadable {
        detail: "a stored contribution claim has invalid content or coordinates".to_owned(),
    };
    let stored: StoredContributionClaim =
        serde_json::from_slice(&row.record_bytes).map_err(|_| invalid())?;
    let (prefix, identifier) = row.record_key.rsplit_once('\u{1f}').ok_or_else(invalid)?;
    let (tenant_id, application_id) = prefix.split_once('\u{1f}').ok_or_else(invalid)?;
    let platform_authority = format!("tenant:{tenant_id}/application:{application_id}");
    if row.kind != ratahq_store::ContributionRecordKind::Claim
        || identifier != stored.claim.claim_id
        || row.scope_key != format!("{prefix}\u{1f}{}", stored.claim.envelope.subject)
        || stored.participation_epoch == 0
        || (stored.state == ContributionClaimState::Final && !stored.finalized)
        || validate_typed_claim(&stored.claim).is_err()
        || stored.claim.envelope.protected_origin_attribution != platform_authority
        || stored.claim.envelope.accountable_operator != platform_authority
        || stored.claim.envelope.witness_source != application_id
        || stored
            .lifecycle_event_ids
            .iter()
            .collect::<BTreeSet<_>>()
            .len()
            != stored.lifecycle_event_ids.len()
    {
        return Err(invalid());
    }
    if row.projection.as_ref() != Some(&stored.projection_fields()) {
        return Err(invalid());
    }
    Ok(stored)
}

fn validate_text(_field: &'static str, value: &str, max: usize) -> Result<(), ServiceError> {
    if value.is_empty() || value.len() > max || value.chars().any(char::is_control) {
        return consumer_refusal(
            "typed-claim-invalid",
            "a required claim field must be non-empty, bounded UTF-8 without control characters",
        );
    }
    Ok(())
}

fn validate_typed_claim(claim: &TypedContributionClaim) -> Result<(), ServiceError> {
    validate_text("claim_id", &claim.claim_id, 128)?;
    validate_signal_type(&claim.signal_type)?;
    for (field, value, max) in [
        ("actor", claim.envelope.actor.as_str(), 512),
        ("subject", claim.envelope.subject.as_str(), 512),
        (
            "protected_origin_attribution",
            claim.envelope.protected_origin_attribution.as_str(),
            512,
        ),
        (
            "activity_context",
            claim.envelope.activity_context.as_str(),
            2048,
        ),
        (
            "witness_source",
            claim.envelope.witness_source.as_str(),
            512,
        ),
        ("authority", claim.envelope.authority.as_str(), 2048),
        ("known_gaps", claim.envelope.known_gaps.as_str(), 4096),
        (
            "consent_grant_id",
            claim.envelope.consent_grant_id.as_str(),
            512,
        ),
        (
            "consent_recipient",
            claim.envelope.consent_recipient.as_str(),
            512,
        ),
        ("contest_path", claim.envelope.contest_path.as_str(), 2048),
        (
            "processing_basis",
            claim.envelope.processing_basis.as_str(),
            512,
        ),
        ("jurisdiction", claim.envelope.jurisdiction.as_str(), 128),
        (
            "accountable_operator",
            claim.envelope.accountable_operator.as_str(),
            2048,
        ),
    ] {
        validate_text(field, value, max)?;
    }
    if claim.envelope.evidence_uris.is_empty()
        || claim.envelope.evidence_uris.len() > 256
        || claim.envelope.evidence_uris.iter().any(|value| {
            value.is_empty() || value.len() > 2048 || value.chars().any(char::is_control)
        })
        || claim.envelope.activity_at_unix_seconds > claim.envelope.observed_at_unix_seconds
        || claim.envelope.observed_at_unix_seconds > claim.envelope.claimed_at_unix_seconds
        || claim.envelope.book_open_at_unix_seconds > claim.envelope.claimed_at_unix_seconds
        || claim.envelope.consent_period.starts_at_unix_seconds
            > claim.envelope.consent_period.ends_at_unix_seconds
        || claim.envelope.activity_at_unix_seconds
            < claim.envelope.consent_period.starts_at_unix_seconds
        || claim.envelope.activity_at_unix_seconds
            > claim.envelope.consent_period.ends_at_unix_seconds
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "claim envelope collections or timestamps are invalid",
        );
    }
    match &claim.envelope.affected_parties {
        AffectedParties::Available(parties)
            if parties.len() <= 256
                && parties.iter().all(|value| {
                    !value.is_empty() && value.len() <= 2048 && !value.chars().any(char::is_control)
                }) => {}
        AffectedParties::Unavailable { unavailable }
            if unavailable == "not derived at echo time" => {}
        _ => {
            return consumer_refusal(
                "typed-claim-invalid",
                "affected parties must be values or explicitly unavailable at echo time",
            );
        }
    }

    let vantage_valid = if claim.category == ContributionClaimType::Interpretation {
        claim.envelope.vantage == Some(TestimonyVantage::Inferred)
    } else {
        matches!(
            (claim.origin, claim.envelope.vantage),
            (ContributionOrigin::App, Some(TestimonyVantage::Witnessed))
                | (
                    ContributionOrigin::Human,
                    Some(
                        TestimonyVantage::Direct
                            | TestimonyVantage::Hearsay
                            | TestimonyVantage::Opinion
                            | TestimonyVantage::Unstated,
                    ),
                )
        )
    };
    if !vantage_valid {
        return consumer_refusal(
            "typed-claim-invalid",
            "source authority, category, and vantage do not describe the same kind of signal",
        );
    }
    let mapping_valid = match claim.category {
        ContributionClaimType::Participation
        | ContributionClaimType::Role
        | ContributionClaimType::Acknowledgment
        | ContributionClaimType::TaskCompletion
        | ContributionClaimType::Fulfilment
        | ContributionClaimType::Observation => {
            claim.evidence_kind == ContributionEvidenceKind::AppWitnessedActivity
                && claim.origin == ContributionOrigin::App
        }
        ContributionClaimType::Affirmation
        | ContributionClaimType::Attestation
        | ContributionClaimType::ExpertVoucher
        | ContributionClaimType::Reaction => {
            claim.evidence_kind == ContributionEvidenceKind::HumanTestimony
                && claim.origin == ContributionOrigin::Human
        }
        ContributionClaimType::VoucherVerification => {
            claim.evidence_kind == ContributionEvidenceKind::ReviewedOutcome
                && claim.origin == ContributionOrigin::App
        }
        ContributionClaimType::SafetyReport => {
            claim.evidence_kind == ContributionEvidenceKind::HumanTestimonyReviewed
                && claim.origin == ContributionOrigin::Human
        }
        ContributionClaimType::ReviewedOutcome => {
            claim.evidence_kind == ContributionEvidenceKind::ReviewedOutcome
        }
        ContributionClaimType::SelfDeclaration => {
            claim.evidence_kind == ContributionEvidenceKind::SelfDeclared
                && claim.origin == ContributionOrigin::Human
                && claim.envelope.actor == claim.envelope.subject
        }
        ContributionClaimType::Credential => {
            claim.evidence_kind == ContributionEvidenceKind::PlatformIssuedCredential
                && claim.origin == ContributionOrigin::App
        }
        ContributionClaimType::Interpretation => {
            claim.evidence_kind == ContributionEvidenceKind::DerivedInterpretation
        }
    };
    if !mapping_valid {
        return consumer_refusal(
            "typed-claim-invalid",
            "category, evidence kind, source authority, and subject relation do not match",
        );
    }
    if (claim.category == ContributionClaimType::SafetyReport)
        != (claim.envelope.audience_purpose == ContributionPurpose::Safety
            && claim.envelope.sensitivity == ContributionSensitivity::Confidential)
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "only a reviewed safety report uses the confidential safety channel",
        );
    }
    if let Some(period) = &claim.period
        && period.starts_at_unix_seconds > period.ends_at_unix_seconds
    {
        return consumer_refusal("typed-claim-invalid", "claim period is reversed");
    }
    if let Some(domain) = &claim.domain {
        validate_text("domain.id", &domain.id, 256)?;
        validate_text("domain.version", &domain.version, 128)?;
    }
    if matches!(
        claim.category,
        ContributionClaimType::Attestation | ContributionClaimType::ExpertVoucher
    ) && claim.domain.is_none()
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "attestation and expert voucher claims require a versioned domain",
        );
    }
    if claim.category == ContributionClaimType::ExpertVoucher
        && claim.basis.as_deref().is_none_or(str::is_empty)
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "expert voucher claims require a stated basis",
        );
    }
    if claim.category == ContributionClaimType::Role
        && (claim.role_label.as_deref().is_none_or(str::is_empty) || claim.period.is_none())
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "role claims require a stated role and period",
        );
    }
    if claim.category == ContributionClaimType::ReviewedOutcome
        && (claim.claim_text.as_deref().is_none_or(str::is_empty)
            || claim.outcome.as_deref().is_none_or(str::is_empty)
            || claim.criteria.as_deref().is_none_or(str::is_empty))
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "reviewed outcomes require a stated claim, outcome, and criteria",
        );
    }
    if claim.category == ContributionClaimType::VoucherVerification
        && (claim.outcome.as_deref().is_none_or(str::is_empty)
            || claim.basis.as_deref().is_none_or(str::is_empty))
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "voucher verification requires outcome and basis",
        );
    }
    if claim.category == ContributionClaimType::Credential
        && claim.claim_text.as_deref().is_none_or(str::is_empty)
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "credential signals require stated credential meaning and evidence links",
        );
    }
    if claim.category == ContributionClaimType::Interpretation
        && (claim.basis.as_deref().is_none_or(str::is_empty)
            || claim.criteria.as_deref().is_none_or(str::is_empty))
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "interpretations require stated method or basis, criteria, and evidence links",
        );
    }
    for (field, value, max) in [
        ("claim", claim.claim_text.as_deref(), 8192),
        ("basis", claim.basis.as_deref(), 8192),
        ("modifier", claim.modifier.as_deref(), 512),
        ("outcome", claim.outcome.as_deref(), 2048),
        ("criteria", claim.criteria.as_deref(), 8192),
        ("role", claim.role_label.as_deref(), 512),
        ("assistance", claim.assisted_by.as_deref(), 2048),
        ("supersedes", claim.supersedes.as_deref(), 2048),
    ] {
        if let Some(value) = value {
            validate_text(field, value, max)?;
        }
    }
    if let Some(value) = &claim.value {
        validate_signal_value(value)?;
    }
    if let Some(context) = &claim.incentive_context
        && (context.mechanisms.len() > 16
            || context.mechanisms.iter().any(|mechanism| {
                mechanism.is_empty()
                    || mechanism.len() > 64
                    || mechanism.chars().any(char::is_control)
            })
            || context.description.len() > 2048)
    {
        return consumer_refusal(
            "typed-claim-invalid",
            "incentive context exceeds its bounded descriptive provenance",
        );
    }
    Ok(())
}

fn validate_signal_type(signal_type: &str) -> Result<(), ServiceError> {
    validate_text("signal_type", signal_type, 256)?;
    let valid = signal_type
        .split_once(':')
        .is_some_and(|(namespace, local_name)| !namespace.is_empty() && !local_name.is_empty());
    if !valid {
        return consumer_refusal(
            "typed-claim-invalid",
            "signal_type must contain a non-empty namespace and local name separated by ':'",
        );
    }
    Ok(())
}

fn validate_signal_value(value: &serde_json::Value) -> Result<(), ServiceError> {
    if !signal_value_shape_is_valid(value, 0) {
        return consumer_refusal(
            "typed-claim-invalid",
            "signal value exceeds nesting depth or contains a control-character object key",
        );
    }
    let mut counter = BoundedJsonSize::default();
    if serde_json::to_writer(&mut counter, value).is_err() {
        return consumer_refusal(
            "typed-claim-invalid",
            "signal value exceeds 16384 serialized bytes",
        );
    }
    Ok(())
}

fn signal_value_shape_is_valid(value: &serde_json::Value, container_depth: u8) -> bool {
    match value {
        serde_json::Value::Array(values) => {
            let next_depth = container_depth.saturating_add(1);
            next_depth <= 16
                && values
                    .iter()
                    .all(|value| signal_value_shape_is_valid(value, next_depth))
        }
        serde_json::Value::Object(values) => {
            let next_depth = container_depth.saturating_add(1);
            next_depth <= 16
                && values.iter().all(|(key, value)| {
                    !key.chars().any(char::is_control)
                        && signal_value_shape_is_valid(value, next_depth)
                })
        }
        _ => true,
    }
}

#[derive(Default)]
struct BoundedJsonSize {
    bytes: usize,
}

impl std::io::Write for BoundedJsonSize {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.bytes = self
            .bytes
            .checked_add(bytes.len())
            .filter(|size| *size <= 16 * 1024)
            .ok_or_else(|| std::io::Error::other("bounded JSON size exceeded"))?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn validate_lifecycle_event(event: &ContributionLifecycleEvent) -> Result<(), ServiceError> {
    // Identifiers become store keys, so they share the admitted claim_id bound rather than the
    // free-text bound; a longer value would otherwise surface as a store refusal (503).
    for (field, value) in [
        ("event_id", event.event_id.as_str()),
        ("target_claim_id", event.target_claim_id.as_str()),
    ] {
        validate_text(field, value, 128)?;
    }
    if let Some(replacement_claim_id) = &event.replacement_claim_id {
        validate_text("replacement_claim_id", replacement_claim_id, 128)?;
    }
    for (field, value) in [
        ("actor", event.actor.as_str()),
        ("reason", event.reason.as_str()),
    ] {
        validate_text(field, value, 2048)?;
    }
    if (event.kind == ContributionLifecycleKind::Supersession)
        != event.replacement_claim_id.is_some()
    {
        return consumer_refusal(
            "lifecycle-transition-invalid",
            "only Supersession requires replacement_claim_id",
        );
    }
    Ok(())
}

fn claim_is_terminal(stored: &StoredContributionClaim) -> bool {
    stored.finalized || stored.state == ContributionClaimState::Final
}

fn lifecycle_next_state(
    stored: &mut StoredContributionClaim,
    event: &ContributionLifecycleEvent,
    replacement: Option<&StoredContributionClaim>,
) -> Result<ContributionClaimState, ServiceError> {
    if claim_is_terminal(stored) {
        return consumer_refusal(
            "lifecycle-transition-invalid",
            "Finality is terminal and cannot be reopened",
        );
    }
    if stored.lifecycle_event_ids.len() >= MAX_LIFECYCLE_EVENTS_PER_CLAIM {
        return consumer_refusal(
            "input-bound-exceeded",
            "the claim has reached its bounded lifecycle event history",
        );
    }
    match event.kind {
        ContributionLifecycleKind::Withdrawal => {
            stored.state = ContributionClaimState::Withdrawn;
        }
        ContributionLifecycleKind::Correction => {
            stored.state = ContributionClaimState::Corrected;
        }
        ContributionLifecycleKind::Supersession => {
            let replacement_id = event.replacement_claim_id.as_deref().unwrap_or_default();
            // The replacement must itself be currently eligible (Active, or finalized while
            // Active) for the same subject. An ineligible replacement would silently drop credit;
            // a replacement already superseded (for example by this target) would form a cycle.
            let eligible_replacement = replacement.is_some_and(|replacement| {
                matches!(
                    replacement.state,
                    ContributionClaimState::Active | ContributionClaimState::Final
                ) && replacement.claim.envelope.subject == stored.claim.envelope.subject
            });
            if replacement_id == event.target_claim_id || !eligible_replacement {
                return consumer_refusal(
                    "lifecycle-transition-invalid",
                    "Supersession requires a distinct eligible replacement claim for the same subject",
                );
            }
            stored.state = ContributionClaimState::Superseded;
        }
        ContributionLifecycleKind::Dispute => {
            // Only an eligible claim can be contested. Disputed payloads are disclosed, so a
            // Dispute must never move a withdrawn, corrected, superseded, revoked, or expired
            // claim back into view; a repeat Dispute adds nothing but history.
            if stored.state != ContributionClaimState::Active {
                return consumer_refusal(
                    "lifecycle-transition-invalid",
                    "Dispute applies only to an active claim",
                );
            }
            stored.state = ContributionClaimState::Disputed;
        }
        ContributionLifecycleKind::Revocation => {
            stored.state = ContributionClaimState::Revoked;
        }
        ContributionLifecycleKind::Expiry => {
            stored.state = ContributionClaimState::Expired;
        }
        ContributionLifecycleKind::Finality => {
            stored.finalized = true;
            if stored.state == ContributionClaimState::Active {
                stored.state = ContributionClaimState::Final;
            }
        }
    }
    Ok(stored.state)
}

fn validate_projection_request(
    request: &OwnerPresentedProjectionRequest,
) -> Result<(), ServiceError> {
    validate_text("subject", &request.subject, 512)?;
    validate_text(
        "owner_presentation_grant_id",
        &request.owner_presentation_grant_id,
        512,
    )?;
    validate_text("recipient", &request.recipient, 512)?;
    if let Some(after_claim_id) = &request.after_claim_id {
        validate_text("after_claim_id", after_claim_id, 128)?;
    }
    if request.period.starts_at_unix_seconds > request.period.ends_at_unix_seconds {
        return consumer_refusal(
            "owner-presentation-refused",
            "projection period is reversed",
        );
    }
    if request
        .limit
        .is_some_and(|limit| limit == 0 || limit > MAX_PASSPORT_LIMIT)
    {
        return consumer_refusal(
            "owner-presentation-refused",
            "projection limit must be between 1 and 200",
        );
    }
    Ok(())
}

fn check_submission(command: &ConsumerSubmissionCommand) -> Result<(), ServiceError> {
    check_command(&command.idempotency_key, command)?;
    if command.snapshot.subjects.len() > MAX_SUBJECTS
        || command.snapshot.anchors.len() > MAX_ANCHORS
        || command.snapshot.observations.len() > MAX_OBSERVATIONS
        || command.evidence.len() > MAX_EVIDENCE
        || command.snapshot.display.subject_labels.len() > MAX_DISPLAY_LABELS
        || command
            .snapshot
            .display
            .subject_labels
            .iter()
            .map(|(key, value)| key.len().saturating_add(value.len()))
            .sum::<usize>()
            > MAX_DISPLAY_BYTES
    {
        return consumer_refusal(
            "input-bound-exceeded",
            "snapshot, evidence, or display bound exceeded",
        );
    }
    Ok(())
}

fn check_command<T: Serialize>(idempotency_key: &str, value: &T) -> Result<(), ServiceError> {
    if crate::client_auth::validate_idempotency_key(idempotency_key).is_err() {
        return consumer_refusal(
            "idempotency-key-invalid",
            "idempotency key is not canonical",
        );
    }
    if encode(value)?.len() > MAX_COMMAND_BYTES {
        return consumer_refusal("input-bound-exceeded", "canonical command exceeds one MiB");
    }
    Ok(())
}

fn store_view<T: Serialize + DeserializeOwned>(
    service: &mut RataHqService,
    intent: ConsumerOperationIntent,
    created_at_unix_seconds: u64,
    now: u64,
    result: T,
) -> Result<OperationView<T>, ServiceError> {
    let bytes = encode(&result)?;
    let prune_before_unix_seconds = service
        .client_authority_mut()
        .prepare_operation(created_at_unix_seconds, now)?;
    service.stage_pending_operation(crate::service::PendingOperation {
        record: ratahq_store::OperationRecord {
            key: intent.key,
            operation_id: intent.operation_id,
            semantic_fingerprint_sha256: intent.fingerprint,
            created_at_unix_seconds,
            result_bytes: bytes.clone(),
        },
        prune_before_unix_seconds,
        records: Vec::new(),
        expected_record_count: service.client_authority().contribution_record_count(),
    })?;
    decode_view(bytes)
}

fn decode_view<T: DeserializeOwned>(bytes: Vec<u8>) -> Result<OperationView<T>, ServiceError> {
    let result = decode(&bytes)?;
    Ok(OperationView {
        result,
        result_bytes: bytes,
    })
}

pub(crate) fn decode_operation_view<T: DeserializeOwned>(
    bytes: Vec<u8>,
) -> Result<OperationView<T>, ServiceError> {
    decode_view(bytes)
}

fn operation_key(workload: &AuthorizedWorkload, kind: &str, idempotency_key: &str) -> String {
    digest(&[
        workload.client_id.as_str(),
        workload.application_id.as_str(),
        workload.tenant_id.as_str(),
        "v1",
        kind,
        idempotency_key,
    ])
    .trim_start_matches("sha256:")
    .to_owned()
}

fn fingerprint<T: Serialize>(value: &T) -> Result<String, ServiceError> {
    Ok(format!("sha256:{:x}", Sha256::digest(encode(value)?)))
}

fn lifecycle_fingerprint(command: &SubmitLifecycleEventCommand) -> Result<String, ServiceError> {
    fingerprint(&(command.expected_participation_epoch, &command.event))
}

fn digest(fields: &[&str]) -> String {
    let mut hasher = Sha256::new();
    for field in fields {
        hasher.update((field.len() as u64).to_be_bytes());
        hasher.update(field.as_bytes());
    }
    format!("sha256:{:x}", hasher.finalize())
}

fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>, ServiceError> {
    serde_json::to_vec(value).map_err(|error| ServiceError::StartRefused {
        detail: format!("consumer value did not serialize canonically: {error}"),
    })
}

fn decode<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, ServiceError> {
    serde_json::from_slice(bytes).map_err(|error| ServiceError::StartRefused {
        detail: format!("sealed consumer value did not decode: {error}"),
    })
}

fn engine_refusal(error: ratahq_engine::EngineError) -> ServiceError {
    use ratahq_engine::EngineError;

    let code = match &error {
        EngineError::InvalidIdentifier { .. } => "engine-invalid-identifier",
        EngineError::RosterIncomplete { .. } => "first-party-roster-entry-absent",
        EngineError::DuplicateSubject { .. } => "engine-duplicate-subject",
        EngineError::EmptySubjectSet => "engine-empty-subject-set",
        EngineError::ArtifactRefused { .. } => "engine-artifact-refused",
        EngineError::AuthorityPolicyRefused { reason_class, .. } => reason_class,
        EngineError::AdmissionRefused { reason_class, .. } => match reason_class.as_str() {
            ratahq_engine::REASON_ADMISSION_NO_ADMISSIBLE_EVIDENCE => {
                ratahq_engine::REASON_ADMISSION_NO_ADMISSIBLE_EVIDENCE
            }
            ratahq_engine::REASON_ADMISSION_POLICY_ABSENT => {
                ratahq_engine::REASON_ADMISSION_POLICY_ABSENT
            }
            ratahq_engine::REASON_ADMISSION_THRESHOLD_UNMET => {
                ratahq_engine::REASON_ADMISSION_THRESHOLD_UNMET
            }
            ratahq_engine::REASON_ADMISSION_VACUOUS_THRESHOLD => {
                ratahq_engine::REASON_ADMISSION_VACUOUS_THRESHOLD
            }
            ratahq_engine::REASON_ADMISSION_AMBIGUOUS_ISSUER => {
                ratahq_engine::REASON_ADMISSION_AMBIGUOUS_ISSUER
            }
            ratahq_engine::REASON_ADMISSION_MALFORMED_KEY => {
                ratahq_engine::REASON_ADMISSION_MALFORMED_KEY
            }
            ratahq_engine::REASON_ADMISSION_POLICY_SUBJECT_MISMATCH => {
                ratahq_engine::REASON_ADMISSION_POLICY_SUBJECT_MISMATCH
            }
            ratahq_engine::REASON_OPERATOR_PRINCIPAL_DISAGREEMENT => {
                ratahq_engine::REASON_OPERATOR_PRINCIPAL_DISAGREEMENT
            }
            _ => "engine-admission-refused",
        },
        EngineError::EmptyAnchorSet => "engine-empty-anchor-set",
        EngineError::UnknownAnchorSubject { .. } => "engine-unknown-anchor-subject",
        EngineError::DuplicateAnchorDesignation { .. } => "engine-duplicate-anchor-designation",
        EngineError::NonPositiveAnchorWeight { .. } => "engine-non-positive-anchor-weight",
        EngineError::UnknownObservationEndpoint { .. } => "engine-unknown-observation-endpoint",
        EngineError::SelfObservation { .. } => "engine-self-observation",
        EngineError::UnobservedCount { .. } => "engine-unobserved-count",
        EngineError::ConflictingDuplicateObservation { .. } => {
            "engine-conflicting-duplicate-observation"
        }
        EngineError::ExclusionAccountingUnbalanced { .. } => {
            "engine-exclusion-accounting-unbalanced"
        }
        EngineError::ManifestSerialization { .. } => "engine-manifest-serialization",
        EngineError::ManifestDigestMismatch { .. } => "engine-manifest-digest-mismatch",
        EngineError::AttributionUnconserved { .. } => "engine-attribution-unconserved",
        EngineError::SubjectNotDesignatedAnchor { .. } => "engine-subject-not-designated-anchor",
        EngineError::LastAnchorRevocation { .. } => "engine-last-anchor-revocation",
        EngineError::RevocationResidue { .. } => "engine-revocation-residue",
        EngineError::AnchorGroupAbsent { .. } => "engine-anchor-group-absent",
        EngineError::DerivedValueUnencodable { .. } => "engine-derived-value-unencodable",
    };
    ServiceError::ConsumerRefused {
        code,
        detail: error.to_string(),
    }
}

fn consumer_refusal<T>(code: &'static str, detail: &'static str) -> Result<T, ServiceError> {
    Err(ServiceError::ConsumerRefused {
        code,
        detail: detail.to_owned(),
    })
}

#[cfg(test)]
mod lifecycle_wire_tests {
    use super::*;

    fn command(created_at_unix_seconds: u64) -> SubmitLifecycleEventCommand {
        SubmitLifecycleEventCommand {
            idempotency_key: "abcdefghijklmnopqrstuvwxyz123456".to_owned(),
            created_at_unix_seconds,
            expected_participation_epoch: 1,
            event: ContributionLifecycleEvent {
                event_id: "event-static-fixture".to_owned(),
                target_claim_id: "claim-static-fixture".to_owned(),
                kind: ContributionLifecycleKind::Dispute,
                actor: "example://member/ayu".to_owned(),
                reason: "subject filed case".to_owned(),
                occurred_at_unix_seconds: 4,
                replacement_claim_id: None,
            },
        }
    }

    #[test]
    fn lifecycle_fingerprint_excludes_service_receipt_time() -> Result<(), ServiceError> {
        let first = command(10);
        let eight_days_later = command(10 + 8 * 24 * 60 * 60);
        assert_eq!(
            lifecycle_fingerprint(&first)?,
            lifecycle_fingerprint(&eight_days_later)?,
            "service receipt time must not age a byte-identical semantic event body"
        );

        let mut different_epoch = eight_days_later.clone();
        different_epoch.expected_participation_epoch = 2;
        assert_ne!(
            lifecycle_fingerprint(&first)?,
            lifecycle_fingerprint(&different_epoch)?
        );
        let mut different_event = eight_days_later;
        different_event.event.reason = "different semantic event".to_owned();
        assert_ne!(
            lifecycle_fingerprint(&first)?,
            lifecycle_fingerprint(&different_event)?
        );
        Ok(())
    }
}
