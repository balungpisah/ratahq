//! Authenticated workload commands owned by the service.
//!
//! This module deliberately stops at the repository-approved boundary: signed evidence is
//! admitted under service-held policy, the first-party roster independently derives the
//! manifest, and execution remains withheld. There is no admitted-evidence-to-roster bridge in
//! production, so this code keeps direct evidence and contextual orientation separate and makes
//! the latter explicitly abstain instead of inventing a score.

use std::collections::{BTreeMap, BTreeSet};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::VerifyingKey;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};

use ratahq_engine::{
    AdmissionAudit, AdmissionPolicySet, AnchorDesignation, AuthorityGroup, AuthorityGroupId,
    AuthorityPolicy, ConsumerId, ControllerId, DisplayAnnex, EvidenceEpochId,
    FirstPartyControlRoster, IssuerId, MechanismManifest, Observation, ObservationSnapshot,
    OperatorPrincipal, PolicyScopeId, SignedControlReceipt, SnapshotEpoch, SubjectId,
};
use ratahq_identity::{
    ApplicationId as IdentityApplicationId, MembershipHandle, MembershipState,
    ParticipationEpochStatus, PersonDisposition, TenantId as IdentityTenantId,
};
use ratahq_tenancy::{
    domain::{
        ApplicationId, ApplicationLifecycleState, ApprovalReference, AttemptId, ConsequenceClass,
        CredentialReference, Environment, IntegrationCapabilityId, OperatorReference, QuotaClass,
        QuotaProfileId, RegistryRole, TenantId, TransitionReason, UnixSeconds,
    },
    lifecycle::RecordedApprovals,
    record::{
        ApplicationRecord, ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire,
        QuotaProfile, QuotaProfileWire, TenantRecordWire,
    },
    registry::{RegisterApplication, ResolutionOutcome, TransitionApplication},
};

use crate::{
    client_auth::{
        AuthorizedWorkload, ClientAssertionRequest, LifecycleExpectation,
        MAX_PENDING_REGISTRATION_REQUESTS, MAX_REGISTRATION_APPLICATION_ID_BYTES,
        MAX_REGISTRATION_CONTACT_BYTES, MAX_REGISTRATION_REASON_BYTES, MAX_REGISTRATION_SUBJECTS,
        OwnerPresentationGrantQuery, PENDING_REGISTRATION_REQUEST_TTL_SECONDS,
        RegisteredWorkloadClient, RetentionPolicy, StoredRegistrationDecision,
        StoredRegistrationRequest, TokenEntropy, TokenOutcome, WorkloadGrant,
    },
    error::ServiceError,
    service::RataHqService,
};

pub const MANAGEMENT_SCOPE: &str = "management-onboard";
pub const SUBMISSION_SCOPE: &str = "trust-submit";
/// Grant purpose carried by approval-created clients. Mirrors the deployment's own approved
/// packages, whose consumer grants share this purpose.
const CONSUMER_TRUST_PURPOSE: &str = "consumer-trust";
/// Credential lifetime granted to approval-created clients. Mirrors the one-year application
/// credential expiry the deployment's own approved packages carry.
const REGISTRATION_CREDENTIAL_TTL_SECONDS: u64 = 365 * 24 * 60 * 60;
/// Delay between application registration and activation review, mirroring the approved
/// packages' registration-to-activation gap.
const REGISTRATION_ACTIVATION_DELAY_SECONDS: u64 = 10;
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

/// A self-service applicant's filing. All authority coordinates stay service configured; the
/// applicant supplies only identity, public key material, a contact, and initial subjects.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationFilingCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub application_id: String,
    pub key_id: String,
    pub verifying_key: [u8; 32],
    pub contact: String,
    pub subjects: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationFilingResult {
    pub operation_id: String,
    pub request_id: String,
    pub application_id: String,
    pub status: String,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RegistrationDecision {
    Approve,
    Refuse,
}

/// An operator's ruling on one pending request. The decision is the approval: there is no
/// startup package for self-service applications, so the ruling carries the authority the
/// package would have carried.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationDecisionCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub request_id: String,
    pub decision: RegistrationDecision,
    pub reason: Option<String>,
    /// Service operator principal, filled by the persistence layer from its own configuration —
    /// never from the HTTP request — to scope the seeded roster and admission policies.
    pub operator_principal: String,
}

impl RegistrationDecisionCommand {
    pub fn with_operator_principal(mut self, operator_principal: String) -> Self {
        self.operator_principal = operator_principal;
        self
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationDecisionResult {
    pub operation_id: String,
    pub request_id: String,
    pub application_id: String,
    pub decision: String,
    pub client_id: Option<String>,
    pub workload_id: Option<String>,
    pub tenant_id: Option<String>,
}

/// Operator-visible projection of one registration request. Secrets never appear: the
/// verifying key is public key material in the API's unpadded URL-safe base64.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationRequestView {
    pub request_id: String,
    pub application_id: String,
    pub key_id: String,
    pub verifying_key: String,
    pub contact: String,
    pub subjects: Vec<String>,
    pub status: String,
    pub filed_by_client_id: String,
    pub filed_at_unix_seconds: u64,
    pub decided_by_client_id: Option<String>,
    pub decided_at_unix_seconds: Option<u64>,
    pub decision_operation_id: Option<String>,
    pub approved_client_id: Option<String>,
    pub approved_workload_id: Option<String>,
    pub tenant_id: Option<String>,
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationRequestListView {
    pub requests: Vec<RegistrationRequestView>,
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
    /// Canonical snake_case spelling used in persisted summary bindings and error text.
    /// The enum's serde rename produces the same literals — this exists for call sites
    /// that need the string without serializing.
    pub(crate) fn as_str(self) -> &'static str {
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

impl ContributionClaimState {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Withdrawn => "withdrawn",
            Self::Corrected => "corrected",
            Self::Superseded => "superseded",
            Self::Disputed => "disputed",
            Self::Revoked => "revoked",
            Self::Expired => "expired",
            Self::Final => "final",
        }
    }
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
    /// The caller's membership handle in its own application — never a canonical subject id.
    pub subject: String,
    /// Applications, in the caller's tenant, whose memberships for the same person this read
    /// explicitly selects. Each source is authorized by a standalone owner-presentation grant
    /// registered by that source application; an empty list reads only the caller's scope.
    #[serde(default)]
    pub sources: Vec<String>,
    pub owner_presentation_grant_id: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period: ContributionPeriod,
    pub after_claim_id: Option<String>,
    pub limit: Option<u16>,
}

/// A served reliability-derivation request. The caller names the evidence key and its trial
/// declarations only; the parameter set, context digests, cutoff, and all key material come
/// from governed configuration and the authorized workload — never from the request.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReliabilityDerivationServingRequest {
    pub key: crate::reliability_derivation::ReliabilityKey,
    pub declarations: Vec<crate::reliability_derivation::TrialEligibilityDeclaration>,
    /// Requested mapping hops; bounded by the governed parameter set's maximum.
    pub mapping_hops: usize,
}

/// A served room-moderation request. The caller supplies the governor-signed grouping and
/// the projection input; the room declaration and policy are catalog-owned.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RoomModerationServingRequest {
    pub room_id: crate::context_contracts::RoomId,
    pub grouping: crate::room_moderation_projection::RoomInfluenceGrouping,
    pub input: crate::room_moderation_projection::RoomModerationProjectionInput,
}

/// Everything a detached reliability-derivation fetch needs, frozen under the service lock.
/// The workload triple identifies the authorized scope; the plan carries governed material.
pub(crate) struct ReliabilityDerivationPlan {
    pub workload: AuthorizedWorkload,
    pub parts: crate::contextual_evidence::DerivationServingParts,
}

/// The same for one room-moderation projection.
pub(crate) struct RoomModerationPlan {
    pub workload: AuthorizedWorkload,
    pub parts: crate::contextual_evidence::RoomServingParts,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegisterOwnerPresentationGrantCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub owner_presentation_grant_id: String,
    pub subject: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period: ContributionPeriod,
    /// The consent revision the caller last observed for this membership; the mutation is
    /// refused when consent moved on, so a stale create can never revive a withdrawn grant.
    pub expected_consent_revision: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerPresentationGrantResult {
    pub operation_id: String,
    pub owner_presentation_grant_id: String,
    pub subject: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period: ContributionPeriod,
    /// The consent revision after this mutation — the only value a subsequent mutation may
    /// offer as `expected_consent_revision` for the same membership.
    #[serde(default)]
    pub consent_revision: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct WithdrawOwnerPresentationGrantCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub owner_presentation_grant_id: String,
    pub subject: String,
    pub expected_consent_revision: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerPresentationGrantWithdrawResult {
    pub operation_id: String,
    pub owner_presentation_grant_id: String,
    pub subject: String,
    pub consent_revision: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SupersedeOwnerPresentationGrantCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub owner_presentation_grant_id: String,
    pub subject: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period: ContributionPeriod,
    pub expected_consent_revision: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerPresentationGrantSupersededResult {
    pub operation_id: String,
    pub owner_presentation_grant_id: String,
    pub subject: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period: ContributionPeriod,
    pub consent_revision: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NarrowOwnerPresentationGrantCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub owner_presentation_grant_id: String,
    pub subject: String,
    pub period: ContributionPeriod,
    pub expected_consent_revision: u64,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerPresentationGrantNarrowedResult {
    pub operation_id: String,
    pub owner_presentation_grant_id: String,
    pub subject: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period: ContributionPeriod,
    pub consent_revision: u64,
}

/// The public terms of one stored owner-presentation grant, without internal identity
/// coordinates — the epochs a grant binds are a fence, never an emitted field.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerPresentationGrantTerms {
    pub grant_id: String,
    pub subject: String,
    pub purpose: ContributionPurpose,
    pub recipient: String,
    pub period_starts_at_unix_seconds: u64,
    pub period_ends_at_unix_seconds: u64,
    pub registered_at_unix_seconds: u64,
}

/// One membership's view of a grant id: the stored terms when a grant exists, and always
/// the membership's current consent revision — the value lifecycle mutations compare
/// and swap against.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OwnerPresentationGrantStatus {
    pub consent_revision: u64,
    pub grant: Option<OwnerPresentationGrantTerms>,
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

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessHistoryRequest {
    pub cursor_position: Option<u64>,
    pub upper_revision: Option<u64>,
    pub limit: Option<u16>,
    pub kind: Option<ratahq_store::BusinessEventKind>,
    pub state: Option<String>,
    pub from_unix_seconds: Option<u64>,
    pub to_unix_seconds: Option<u64>,
    pub identifier: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessHistoryPageView {
    pub events: Vec<ratahq_store::BusinessHistoryEvent>,
    pub next_cursor_position: Option<u64>,
    pub upper_revision: u64,
    /// Effective server-side retention cutoff used for every row in this page. The API binds
    /// this value into its opaque cursor so a later page cannot silently change the logical
    /// retention boundary if physical cleanup is delayed.
    pub retention_before_unix_seconds: u64,
    /// The service-derived scope used for the page. API adapters use this only to bind an
    /// opaque cursor; it is never caller supplied and is already represented by each event.
    pub scope: ratahq_store::HistoryScope,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClientInventoryRow {
    pub client_id: String,
    pub application_id: String,
    pub tenant_id: String,
    pub workload_id: String,
    pub key_id: String,
    pub client_epoch: u64,
    pub key_epoch: u64,
    pub grant_epoch: u64,
    pub enabled: bool,
    pub registration_status: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClientInventoryView {
    pub clients: Vec<ClientInventoryRow>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationRosterView {
    pub application_id: String,
    pub tenant_id: String,
    pub operator_principal: String,
    pub roster: FirstPartyControlRoster,
    pub admission_policies: AdmissionPolicySet,
}

/// An authorized, validated command and its canonical durable intent. Only this module can
/// construct one; persistence checks its immutable operation row before staging the command.
type ReplayFingerprint<C> = fn(&C, u64) -> Result<String, ServiceError>;

pub(crate) struct PreparedConsumerOperation<C> {
    command: C,
    intent: ConsumerOperationIntent,
    replay_fingerprint: Option<ReplayFingerprint<C>>,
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

    /// Registration HTTP wrappers may stamp a fresh server-side creation time when a client
    /// retries after losing the response. The durable command fingerprint remains authoritative;
    /// this helper permits only the one documented timestamp substitution when comparing an old
    /// registration operation and never changes the stored fingerprint.
    pub(crate) fn fingerprint_with_created_at(
        &self,
        created_at_unix_seconds: u64,
    ) -> Result<String, ServiceError> {
        self.replay_fingerprint
            .ok_or_else(|| ServiceError::StartRefused {
                detail: "operation does not support timestamp-only replay".to_owned(),
            })?(&self.command, created_at_unix_seconds)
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

#[doc(hidden)]
pub struct OperationHistoryDescriptor {
    pub kind: ratahq_store::BusinessEventKind,
    pub target_id: Option<String>,
    pub target_secondary_id: Option<String>,
    pub state: &'static str,
    pub epoch: Option<u64>,
    pub affected_scope: AffectedHistoryScope,
}

#[doc(hidden)]
pub enum AffectedHistoryScope {
    CallerWorkload,
    RegistrationApplicant {
        application_id: String,
    },
    ApprovedWorkload {
        client_id: String,
        application_id: String,
        tenant_id: String,
    },
    RegisteredClient {
        client_id: String,
    },
}

/// The durable result shape of exactly one consumer operation kind. Receipt reads filter by this
/// kind, so an operation id presented through another operation's route is simply absent.
pub trait ConsumerOperationResult: DeserializeOwned {
    const OPERATION_KIND: &'static str;
    #[doc(hidden)]
    fn history_descriptor(&self) -> OperationHistoryDescriptor;
}

impl ConsumerOperationResult for OnboardingResult {
    const OPERATION_KIND: &'static str = "onboard";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::ClientOnboarded,
            target_id: Some(self.client_id.clone()),
            target_secondary_id: None,
            state: "committed",
            epoch: None,
            affected_scope: AffectedHistoryScope::ApprovedWorkload {
                client_id: self.client_id.clone(),
                application_id: self.application_id.clone(),
                tenant_id: self.tenant_id.clone(),
            },
        }
    }
}

impl ConsumerOperationResult for ClientLifecycleResult {
    const OPERATION_KIND: &'static str = "client-lifecycle";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: if self.enabled {
                ratahq_store::BusinessEventKind::ClientRotated
            } else {
                ratahq_store::BusinessEventKind::ClientDisabled
            },
            target_id: Some(self.client_id.clone()),
            target_secondary_id: None,
            state: "committed",
            epoch: Some(self.client_epoch),
            affected_scope: AffectedHistoryScope::RegisteredClient {
                client_id: self.client_id.clone(),
            },
        }
    }
}

impl ConsumerOperationResult for TrustResult {
    const OPERATION_KIND: &'static str = "submit";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::ClaimSubmitted,
            target_id: Some(self.client_id.clone()),
            target_secondary_id: None,
            state: "committed",
            epoch: None,
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

impl ConsumerOperationResult for TypedClaimResult {
    const OPERATION_KIND: &'static str = "typed-claim";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::ClaimSubmitted,
            target_id: Some(self.claim_id.clone()),
            target_secondary_id: None,
            state: self.state.as_str(),
            epoch: Some(self.participation_epoch),
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

impl ConsumerOperationResult for LifecycleEventResult {
    const OPERATION_KIND: &'static str = "lifecycle-event";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::LifecycleChanged,
            target_id: Some(self.event_id.clone()),
            target_secondary_id: Some(self.claim_id.clone()),
            state: self.state.as_str(),
            epoch: Some(self.participation_epoch),
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

impl ConsumerOperationResult for RegistrationFilingResult {
    const OPERATION_KIND: &'static str = "registration-request";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::RegistrationFiled,
            target_id: Some(self.request_id.clone()),
            target_secondary_id: None,
            state: "pending",
            epoch: None,
            affected_scope: AffectedHistoryScope::RegistrationApplicant {
                application_id: self.application_id.clone(),
            },
        }
    }
}

impl ConsumerOperationResult for RegistrationDecisionResult {
    const OPERATION_KIND: &'static str = "registration-decision";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        let approved = self.decision == "approved";
        let affected_scope = if approved {
            if let (Some(client_id), Some(tenant_id)) = (&self.client_id, &self.tenant_id) {
                AffectedHistoryScope::ApprovedWorkload {
                    client_id: client_id.clone(),
                    application_id: self.application_id.clone(),
                    tenant_id: tenant_id.clone(),
                }
            } else {
                AffectedHistoryScope::CallerWorkload
            }
        } else {
            AffectedHistoryScope::CallerWorkload
        };
        OperationHistoryDescriptor {
            kind: if approved {
                ratahq_store::BusinessEventKind::RegistrationApproved
            } else {
                ratahq_store::BusinessEventKind::RegistrationRefused
            },
            target_id: Some(self.request_id.clone()),
            target_secondary_id: None,
            state: if approved { "approved" } else { "refused" },
            epoch: None,
            affected_scope,
        }
    }
}

impl ConsumerOperationResult for OwnerPresentationGrantResult {
    const OPERATION_KIND: &'static str = "owner-presentation-grant";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::LifecycleChanged,
            target_id: Some(self.owner_presentation_grant_id.clone()),
            target_secondary_id: None,
            state: "committed",
            epoch: None,
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

impl ConsumerOperationResult for OwnerPresentationGrantWithdrawResult {
    const OPERATION_KIND: &'static str = "owner-presentation-grant-withdraw";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::LifecycleChanged,
            target_id: Some(self.owner_presentation_grant_id.clone()),
            target_secondary_id: None,
            state: "committed",
            epoch: None,
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

impl ConsumerOperationResult for OwnerPresentationGrantSupersededResult {
    const OPERATION_KIND: &'static str = "owner-presentation-grant-supersede";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::LifecycleChanged,
            target_id: Some(self.owner_presentation_grant_id.clone()),
            target_secondary_id: None,
            state: "committed",
            epoch: None,
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

impl ConsumerOperationResult for OwnerPresentationGrantNarrowedResult {
    const OPERATION_KIND: &'static str = "owner-presentation-grant-narrow";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: ratahq_store::BusinessEventKind::LifecycleChanged,
            target_id: Some(self.owner_presentation_grant_id.clone()),
            target_secondary_id: None,
            state: "committed",
            epoch: None,
            affected_scope: AffectedHistoryScope::CallerWorkload,
        }
    }
}

/// The complete install set for one approved application, whether its approval came from
/// a startup package or an operator's registration decision.
struct ApplicationRegistrationParts {
    application_wire: ApplicationRecordWire,
    credential: CredentialReference,
    credential_expires_at: u64,
    registration_at: u64,
    activation: ApplicationActivationDecision,
    registration: RegisteredWorkloadClient,
    grant: WorkloadGrant,
    roster: FirstPartyControlRoster,
    admission_policies: AdmissionPolicySet,
}

struct RegisteredApplicationIds {
    client_id: String,
    workload_id: String,
    application_id: String,
    tenant_id: String,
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
        let operation_id = operation_key(&workload, kind, idempotency_key, &fingerprint);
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
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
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
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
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
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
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
        // The envelope subject must name an admitted membership in this workload's
        // application: unknown or stale identities never reach the ledger.
        self.admit_membership_subject(&workload, &command.claim.envelope.subject)?;
        validate_typed_claim(&command.claim)?;
        // Receipt time is transport metadata; provenance and semantic claim content are bound.
        let fingerprint = fingerprint(&(command.expected_participation_epoch, &command.claim))?;
        let intent = ConsumerOperationIntent::new(
            workload,
            TypedClaimResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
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
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }

    pub(crate) fn onboard_workload(
        &mut self,
        prepared: PreparedConsumerOperation<ManagementOnboardingCommand>,
        now: u64,
    ) -> Result<OperationView<OnboardingResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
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
        self.client_authority_mut()
            .consume_onboarding_package(&command.application_id)?;
        let parts = ApplicationRegistrationParts {
            application_wire: onboarding.application_template,
            credential,
            credential_expires_at: onboarding.application_credential_expires_at,
            registration_at: onboarding.application_registration_at,
            activation: onboarding.activation,
            registration: onboarding.registration,
            grant: onboarding.grant,
            roster: onboarding.roster,
            admission_policies: onboarding.admission_policies,
        };
        let ids = self.register_consumer_application(operation_key, parts)?;
        let result = OnboardingResult {
            operation_id: operation_key.clone(),
            client_id: ids.client_id,
            workload_id: ids.workload_id,
            application_id: ids.application_id,
            tenant_id: ids.tenant_id,
        };
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }

    /// Register one approved application, client, grant and authority: the shared tail of
    /// package onboarding and registration approval. The caller proves approval (a startup
    /// package or an operator decision recorded under the same staged command); this function
    /// proves structural coherence and installs the records.
    fn register_consumer_application(
        &mut self,
        operation_id: &str,
        parts: ApplicationRegistrationParts,
    ) -> Result<RegisteredApplicationIds, ServiceError> {
        let application_id = parts.application_wire.application.clone();
        let record = ApplicationRecord::new(parts.application_wire)?;
        let active_at = parts.activation.effective_at.saturating_add(1);
        self.registry_consumer_registration(RegisterApplication {
            record,
            attempt: AttemptId::new(operation_id)?,
            credential: parts.credential,
            credential_expires_at: Some(UnixSeconds(parts.credential_expires_at)),
            now: UnixSeconds(parts.registration_at),
            actor_role: RegistryRole::TenantApplicationAdministrator,
        })?;
        self.registry_consumer_transition(TransitionApplication {
            application: application_id.clone(),
            to: ApplicationLifecycleState::InReview,
            reason: parts.activation.reason.clone(),
            approvals: RecordedApprovals::none(),
            actor_role: RegistryRole::TenantApplicationAdministrator,
            now: UnixSeconds(parts.activation.effective_at),
            reactivation_credential: None,
            reactivation_rotation_window: None,
        })?;
        self.registry_consumer_transition(TransitionApplication {
            application: application_id.clone(),
            to: ApplicationLifecycleState::Active,
            reason: parts.activation.reason,
            approvals: parts.activation.approvals,
            actor_role: RegistryRole::TenantApplicationAdministrator,
            now: UnixSeconds(active_at),
            reactivation_credential: None,
            reactivation_rotation_window: None,
        })?;
        let new_application_authority = encode(&ApplicationAuthority {
            roster: parts.roster,
            admission_policies: parts.admission_policies,
        })?;
        let ids = RegisteredApplicationIds {
            client_id: parts.registration.client_id.clone(),
            workload_id: parts.registration.workload_id.clone(),
            application_id: application_id.to_string(),
            tenant_id: parts.registration.tenant_id.clone(),
        };
        self.client_authority_mut()
            .register(parts.registration, parts.grant)?;
        self.client_authority_mut()
            .put_application_authority(&ids.application_id, new_application_authority)?;
        Ok(ids)
    }

    pub(crate) fn prepare_registration_filing(
        &self,
        presented_token: &str,
        command: RegistrationFilingCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<RegistrationFilingCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        validate_registration_application_id(&command.application_id)?;
        if crate::client_auth::validate_consumer_identifier(&command.key_id).is_err() {
            return consumer_refusal(
                "registration-request-invalid",
                "key identifier is not canonical",
            );
        }
        if VerifyingKey::from_bytes(&command.verifying_key).is_err() {
            return consumer_refusal(
                "registration-request-invalid",
                "verifying key is not a valid ed25519 point",
            );
        }
        if !crate::client_auth::valid_registration_text(
            &command.contact,
            MAX_REGISTRATION_CONTACT_BYTES,
        ) {
            return consumer_refusal(
                "registration-request-invalid",
                "contact must be non-empty, bounded text without control characters",
            );
        }
        if command.subjects.is_empty() || command.subjects.len() > MAX_REGISTRATION_SUBJECTS {
            return consumer_refusal(
                "registration-request-invalid",
                "subjects must name one to eight entries",
            );
        }
        {
            let mut seen = BTreeSet::new();
            for subject in &command.subjects {
                if crate::client_auth::validate_consumer_identifier(subject).is_err()
                    || !seen.insert(subject)
                {
                    return consumer_refusal(
                        "registration-request-invalid",
                        "subject identifiers must be canonical and unique",
                    );
                }
            }
        }
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let intent = ConsumerOperationIntent::new(
            workload,
            RegistrationFilingResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint(&command)?,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: Some(registration_filing_fingerprint_with_created_at),
        })
    }

    pub(crate) fn file_registration_request(
        &mut self,
        prepared: PreparedConsumerOperation<RegistrationFilingCommand>,
        now: u64,
    ) -> Result<OperationView<RegistrationFilingResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        // Lapsed requests neither hold the queue nor block their application's refiling.
        self.client_authority_mut()
            .prune_lapsed_registration_requests(now);
        if self
            .client_authority()
            .application_registered(&command.application_id)
        {
            return consumer_refusal(
                "application-already-registered",
                "application identifier is already registered",
            );
        }
        if self
            .client_authority()
            .pending_registration_request_for_application(&command.application_id)
        {
            return consumer_refusal(
                "registration-request-pending",
                "application identifier already has a pending request",
            );
        }
        if self.client_authority().pending_registration_request_count()
            >= MAX_PENDING_REGISTRATION_REQUESTS
        {
            return consumer_refusal(
                "registration-queue-exhausted",
                "registration queue is full; the operator must decide pending requests or they lapse",
            );
        }
        let request = StoredRegistrationRequest {
            request_id: intent.operation_id.clone(),
            application_id: command.application_id.clone(),
            key_id: command.key_id.clone(),
            verifying_key: command.verifying_key,
            contact: command.contact.clone(),
            subjects: command.subjects.clone(),
            filed_by_client_id: intent.workload.client_id.clone(),
            filed_at_unix_seconds: now,
            decision: None,
        };
        // Fresh operation identifiers cannot collide; a repeat is a staged-command bug.
        self.client_authority_mut()
            .insert_registration_request(request)
            .map_err(|_| ServiceError::StartRefused {
                detail: "registration filing collided with an existing request".to_owned(),
            })?;
        let result = RegistrationFilingResult {
            operation_id: intent.operation_id.clone(),
            request_id: intent.operation_id.clone(),
            application_id: command.application_id.clone(),
            status: "pending".to_owned(),
        };
        let archive = ratahq_store::RegistrationArchiveRecord {
            // The persistence wrapper fills the operator partition immediately before the
            // store transaction; the synchronous service only knows the applicant workload
            // scope here.
            operator_principal: String::new(),
            scope_tenant_id: Some(intent.workload.tenant_id.clone()),
            request_id: intent.operation_id.clone(),
            application_id: command.application_id.clone(),
            key_id: command.key_id.clone(),
            verifying_key: command.verifying_key,
            contact: command.contact.clone(),
            subjects: command.subjects.clone(),
            filed_at_unix_seconds: now,
            pending_expires_at_unix_seconds: now
                .saturating_add(PENDING_REGISTRATION_REQUEST_TTL_SECONDS),
            retention_deadline_unix_seconds: now.saturating_add(self.history_retention_seconds()),
            provenance: "atomic-operation".to_owned(),
            coverage_revision: 0,
            decision: None,
        };
        let view = store_view(self, intent, command.created_at_unix_seconds, now, result)?;
        self.stage_registration_archive(archive)?;
        Ok(view)
    }

    pub(crate) fn prepare_registration_decision(
        &self,
        presented_token: &str,
        command: RegistrationDecisionCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<RegistrationDecisionCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        if crate::client_auth::validate_consumer_identifier(&command.request_id).is_err() {
            return consumer_refusal(
                "registration-decision-invalid",
                "request identifier is not canonical",
            );
        }
        if command.reason.as_ref().is_some_and(|reason| {
            !crate::client_auth::valid_registration_text(reason, MAX_REGISTRATION_REASON_BYTES)
        }) {
            return consumer_refusal(
                "registration-decision-invalid",
                "decision reason must be non-empty, bounded text without control characters",
            );
        }
        if command.decision == RegistrationDecision::Refuse && command.reason.is_none() {
            return consumer_refusal(
                "registration-decision-invalid",
                "a refusal must record a reason",
            );
        }
        if OperatorPrincipal::new(&command.operator_principal).is_err() {
            return Err(ServiceError::StartRefused {
                detail: "service operator principal is not configured".to_owned(),
            });
        }
        let manager = self.authorize(presented_token, MANAGEMENT_SCOPE, now)?;
        self.registration_request_for_tenant(&command.request_id, &manager.tenant_id, now)?;
        let intent = ConsumerOperationIntent::new(
            manager,
            RegistrationDecisionResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint(&command)?,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: Some(registration_decision_fingerprint_with_created_at),
        })
    }

    pub(crate) fn decide_registration_request(
        &mut self,
        prepared: PreparedConsumerOperation<RegistrationDecisionCommand>,
        now: u64,
    ) -> Result<OperationView<RegistrationDecisionResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        // A lapsed request is gone: deciding it is deciding an unknown request.
        self.client_authority_mut()
            .prune_lapsed_registration_requests(now);
        let stored = self
            .registration_request_for_tenant(&command.request_id, &intent.workload.tenant_id, now)?
            .cloned()
            .ok_or_else(Self::registration_request_not_found)?;
        if let Some(previous) = stored.decision.as_ref() {
            let same = (previous.approved && command.decision == RegistrationDecision::Approve)
                || (!previous.approved && command.decision == RegistrationDecision::Refuse);
            if !same {
                return consumer_refusal(
                    "registration-decision-conflict",
                    "registration request is already decided",
                );
            }
            // Convergent re-decision: the original ruling stands, under a fresh operation
            // recording the confirm.
            let result = RegistrationDecisionResult {
                operation_id: previous.operation_id.clone(),
                request_id: stored.request_id.clone(),
                application_id: stored.application_id.clone(),
                decision: if previous.approved {
                    "approved"
                } else {
                    "refused"
                }
                .to_owned(),
                client_id: previous.approved_client_id.clone(),
                workload_id: previous.approved_workload_id.clone(),
                tenant_id: previous.tenant_id.clone(),
            };
            return store_view(self, intent, command.created_at_unix_seconds, now, result);
        }
        if command.decision == RegistrationDecision::Approve {
            return self.approve_registration_request(command, intent, stored, now);
        }
        let decision = StoredRegistrationDecision {
            approved: false,
            decided_by_client_id: intent.workload.client_id.clone(),
            decided_at_unix_seconds: now,
            operation_id: intent.operation_id.clone(),
            reason: command.reason.clone(),
            approved_client_id: None,
            approved_workload_id: None,
            tenant_id: None,
        };
        let archive = ratahq_store::RegistrationArchiveRecord {
            operator_principal: String::new(),
            scope_tenant_id: self
                .client_authority()
                .registration(&stored.filed_by_client_id)
                .map(|registration| registration.tenant_id.clone()),
            request_id: stored.request_id.clone(),
            application_id: stored.application_id.clone(),
            key_id: stored.key_id.clone(),
            verifying_key: stored.verifying_key,
            contact: stored.contact.clone(),
            subjects: stored.subjects.clone(),
            filed_at_unix_seconds: stored.filed_at_unix_seconds,
            pending_expires_at_unix_seconds: stored
                .filed_at_unix_seconds
                .saturating_add(PENDING_REGISTRATION_REQUEST_TTL_SECONDS),
            retention_deadline_unix_seconds: now.saturating_add(self.history_retention_seconds()),
            provenance: "atomic-operation".to_owned(),
            coverage_revision: 0,
            decision: Some(ratahq_store::RegistrationArchiveDecision {
                status: "refused".to_owned(),
                decided_by_client_id: decision.decided_by_client_id.clone(),
                decided_at_unix_seconds: decision.decided_at_unix_seconds,
                operation_id: decision.operation_id.clone(),
                reason: decision.reason.clone(),
                approved_client_id: None,
                approved_workload_id: None,
                tenant_id: None,
            }),
        };
        self.client_authority_mut()
            .decide_registration_request(&stored.request_id, decision)
            .map_err(|_| ServiceError::StartRefused {
                detail: "registration queue changed under a staged decision".to_owned(),
            })?;
        let result = RegistrationDecisionResult {
            operation_id: intent.operation_id.clone(),
            request_id: stored.request_id.clone(),
            application_id: stored.application_id.clone(),
            decision: "refused".to_owned(),
            client_id: None,
            workload_id: None,
            tenant_id: None,
        };
        let view = store_view(self, intent, command.created_at_unix_seconds, now, result)?;
        self.stage_registration_archive(archive)?;
        Ok(view)
    }

    /// Approve one pending request: register its application, client, grant and authority
    /// under the approving manager's tenant, and record the decision — all in this one
    /// staged command. The manager's tenant is structural: lifecycle management only
    /// reaches clients in the manager's own tenant, so approved clients must live there.
    fn approve_registration_request(
        &mut self,
        command: RegistrationDecisionCommand,
        intent: ConsumerOperationIntent,
        stored: StoredRegistrationRequest,
        now: u64,
    ) -> Result<OperationView<RegistrationDecisionResult>, ServiceError> {
        let manager = &intent.workload;
        // Re-checked at decision time: a package onboarding may have landed after filing.
        if self
            .client_authority()
            .application_registered(&stored.application_id)
        {
            return consumer_refusal(
                "application-already-registered",
                "application identifier is already registered",
            );
        }
        let client_id = format!("client-{}", stored.application_id);
        let workload_id = format!("workload-{}", stored.application_id);
        let credential_reference = format!("credential-{}", stored.application_id);
        if self.client_authority().registration(&client_id).is_some() {
            return consumer_refusal(
                "client_registration_conflict",
                "derived client identifier is already registered",
            );
        }
        // Approving past replay/token capacity would seal a state the next boot refuses.
        let eligible = self.client_authority().eligible_client_count();
        if self
            .client_authority()
            .replay_token_capacity()
            .is_none_or(|capacity| eligible.saturating_add(1) > capacity)
        {
            return consumer_refusal(
                "registration-capacity-exhausted",
                "client capacity is exhausted; no further approvals can be honored",
            );
        }
        let manager_registration = self
            .client_authority()
            .registration(&manager.client_id)
            .cloned()
            .ok_or_else(|| ServiceError::StartRefused {
                detail: "approving manager registration is missing".to_owned(),
            })?;
        let manager_grant = self
            .client_authority()
            .grant(&manager.client_id)
            .cloned()
            .ok_or_else(|| ServiceError::StartRefused {
                detail: "approving manager grant is missing".to_owned(),
            })?;
        let environment = match manager_registration.environment.as_str() {
            "production" => Environment::Production,
            "staging" => Environment::Staging,
            "development" => Environment::Development,
            "local" => Environment::Local,
            _ => {
                return consumer_refusal(
                    "application-context-invalid",
                    "registered environment is unknown",
                );
            }
        };
        // Deployment-shaped values copy from the manager's own live application record, so
        // approvals stay correct in every deployment without configured defaults.
        let manager_application_id = ApplicationId::new(manager.application_id.clone())?;
        let (quota_ceilings, residency_profile, assurance_tier, effective_policy_version) = {
            let manager_application = self
                .registry()
                .application(&manager_application_id)
                .ok_or_else(|| ServiceError::StartRefused {
                    detail: "approving manager application is not registered".to_owned(),
                })?;
            let ceilings: BTreeMap<QuotaClass, u64> = QuotaClass::ALL
                .into_iter()
                .map(|class| (class, manager_application.quota_profile().ceiling(class)))
                .collect();
            (
                ceilings,
                manager_application.residency_profile().clone(),
                manager_application.assurance_tier().clone(),
                manager_application.effective_policy_version(),
            )
        };
        let operator_principal =
            OperatorPrincipal::new(command.operator_principal.clone()).map_err(engine_refusal)?;
        let credential_expires_at = now
            .checked_add(REGISTRATION_CREDENTIAL_TTL_SECONDS)
            .ok_or_else(|| ServiceError::StartRefused {
                detail: "registration credential expiry cannot be represented".to_owned(),
            })?;
        let effective_at = now.saturating_add(REGISTRATION_ACTIVATION_DELAY_SECONDS);
        let application_wire = ApplicationRecordWire {
            application: ApplicationId::new(stored.application_id.clone())?,
            owning_tenant: TenantId::new(manager.tenant_id.clone())?,
            environment,
            display: DisplayMetadata::new(DisplayMetadataWire {
                display_name: stored.application_id.clone(),
                description: "Operator-approved self-service application".to_owned(),
            })?,
            verified_operator: OperatorReference::new(manager.client_id.clone())?,
            accountable_contacts: BTreeSet::new(),
            declared_endpoints: BTreeSet::new(),
            declared_capabilities: BTreeSet::from([IntegrationCapabilityId::new("trust-submit")?]),
            consequence_ceiling: ConsequenceClass::Informational,
            quota_profile: QuotaProfile::new(QuotaProfileWire {
                profile: QuotaProfileId::new(format!("quota-{}", stored.application_id))?,
                ceilings: quota_ceilings,
            })?,
            residency_profile,
            assurance_tier,
            effective_policy_version,
            lifecycle_state: ApplicationLifecycleState::Proposed,
            credential_references: BTreeSet::from([CredentialReference::new(
                credential_reference.clone(),
            )?]),
            predecessor: None,
        };
        let registration = RegisteredWorkloadClient {
            client_id: client_id.clone(),
            token_endpoint_audience: manager_registration.token_endpoint_audience.clone(),
            key_id: stored.key_id.clone(),
            verifying_key: stored.verifying_key,
            enabled: true,
            client_epoch: 1,
            key_epoch: 1,
            workload_id: workload_id.clone(),
            application_id: stored.application_id.clone(),
            tenant_id: manager.tenant_id.clone(),
            environment: manager_registration.environment.clone(),
            credential_reference: credential_reference.clone(),
        };
        let grant = WorkloadGrant {
            client_id: client_id.clone(),
            workload_id: workload_id.clone(),
            application_id: stored.application_id.clone(),
            tenant_id: manager.tenant_id.clone(),
            environment: manager_registration.environment.clone(),
            audience: manager_grant.audience.clone(),
            purpose: CONSUMER_TRUST_PURPOSE.to_owned(),
            scopes: vec![SUBMISSION_SCOPE.to_owned()],
            mandate_epoch: 1,
            grant_epoch: 1,
            policy_root_epoch: 1,
            expires_at: credential_expires_at,
        };
        // The operator's approval is the trust root for the seeded authority: each requested
        // subject is self-controlled, and evidence for it must be signed by the applicant's
        // own approved key.
        let evidence_epoch = EvidenceEpochId::new(format!("evidence-{}-v1", stored.application_id))
            .map_err(engine_refusal)?;
        let policy_scope = PolicyScopeId::new(format!("policy-{}-v1", stored.application_id))
            .map_err(engine_refusal)?;
        let authority_group = AuthorityGroupId::new(format!("authority-{}", stored.application_id))
            .map_err(engine_refusal)?;
        let issuer =
            IssuerId::new(format!("issuer-{}", stored.application_id)).map_err(engine_refusal)?;
        let issuer_key = crate::client_auth::encode_hex(&stored.verifying_key);
        let mut roster_entries = BTreeMap::new();
        let mut policies = BTreeMap::new();
        for subject in &stored.subjects {
            let subject_id = SubjectId::new(subject.clone()).map_err(engine_refusal)?;
            let controller_id = ControllerId::new(subject.clone()).map_err(engine_refusal)?;
            roster_entries.insert(subject_id.clone(), controller_id);
            policies.insert(
                subject_id.clone(),
                AuthorityPolicy::new(
                    operator_principal.clone(),
                    subject_id,
                    evidence_epoch.clone(),
                    policy_scope.clone(),
                    BTreeMap::from([(
                        authority_group.clone(),
                        AuthorityGroup {
                            members: BTreeMap::from([(issuer.clone(), issuer_key.clone())]),
                        },
                    )]),
                    1,
                )
                .map_err(engine_refusal)?,
            );
        }
        let roster = FirstPartyControlRoster {
            operator_principal: operator_principal.clone(),
            entries: roster_entries,
        };
        let admission_policies = AdmissionPolicySet::new(policies).map_err(engine_refusal)?;
        let parts = ApplicationRegistrationParts {
            application_wire,
            credential: CredentialReference::new(credential_reference)?,
            credential_expires_at,
            registration_at: now,
            activation: ApplicationActivationDecision {
                // The reviewed transition requires two recorded approvals: the decision
                // itself and the deciding manager. Both identifiers are bounded by
                // construction (a 64-hex request digest and a live client identifier).
                approvals: RecordedApprovals::new([
                    ApprovalReference::new(format!("registration-{}", stored.request_id))?,
                    ApprovalReference::new(manager.client_id.clone())?,
                ])?,
                reason: TransitionReason::new("registration-approved")?,
                effective_at,
            },
            registration,
            grant,
            roster,
            admission_policies,
        };
        let ids = self.register_consumer_application(&intent.operation_id, parts)?;
        self.client_authority_mut()
            .admit_registration_approved_client(&ids.client_id);
        let decision = StoredRegistrationDecision {
            approved: true,
            decided_by_client_id: manager.client_id.clone(),
            decided_at_unix_seconds: now,
            operation_id: intent.operation_id.clone(),
            reason: command.reason.clone(),
            approved_client_id: Some(ids.client_id.clone()),
            approved_workload_id: Some(ids.workload_id.clone()),
            tenant_id: Some(ids.tenant_id.clone()),
        };
        let archive = ratahq_store::RegistrationArchiveRecord {
            operator_principal: String::new(),
            scope_tenant_id: decision.tenant_id.clone().or_else(|| {
                self.client_authority()
                    .registration(&stored.filed_by_client_id)
                    .map(|registration| registration.tenant_id.clone())
            }),
            request_id: stored.request_id.clone(),
            application_id: stored.application_id.clone(),
            key_id: stored.key_id.clone(),
            verifying_key: stored.verifying_key,
            contact: stored.contact.clone(),
            subjects: stored.subjects.clone(),
            filed_at_unix_seconds: stored.filed_at_unix_seconds,
            pending_expires_at_unix_seconds: stored
                .filed_at_unix_seconds
                .saturating_add(PENDING_REGISTRATION_REQUEST_TTL_SECONDS),
            retention_deadline_unix_seconds: now.saturating_add(self.history_retention_seconds()),
            provenance: "atomic-operation".to_owned(),
            coverage_revision: 0,
            decision: Some(ratahq_store::RegistrationArchiveDecision {
                status: "approved".to_owned(),
                decided_by_client_id: decision.decided_by_client_id.clone(),
                decided_at_unix_seconds: decision.decided_at_unix_seconds,
                operation_id: decision.operation_id.clone(),
                reason: decision.reason.clone(),
                approved_client_id: decision.approved_client_id.clone(),
                approved_workload_id: decision.approved_workload_id.clone(),
                tenant_id: decision.tenant_id.clone(),
            }),
        };
        self.client_authority_mut()
            .decide_registration_request(&stored.request_id, decision)
            .map_err(|_| ServiceError::StartRefused {
                detail: "registration queue changed under a staged decision".to_owned(),
            })?;
        let result = RegistrationDecisionResult {
            operation_id: intent.operation_id.clone(),
            request_id: stored.request_id.clone(),
            application_id: stored.application_id.clone(),
            decision: "approved".to_owned(),
            client_id: Some(ids.client_id),
            workload_id: Some(ids.workload_id),
            tenant_id: Some(ids.tenant_id),
        };
        let view = store_view(self, intent, command.created_at_unix_seconds, now, result)?;
        self.stage_registration_archive(archive)?;
        Ok(view)
    }

    fn registration_request_belongs_to_tenant(
        &self,
        request: &StoredRegistrationRequest,
        tenant_id: &str,
    ) -> bool {
        self.client_authority()
            .registration(&request.filed_by_client_id)
            .is_some_and(|registration| registration.tenant_id == tenant_id)
    }

    pub(crate) fn registration_request_not_found() -> ServiceError {
        ServiceError::ConsumerRefused {
            code: "registration-request-not-found",
            detail: "registration request is unknown".to_owned(),
        }
    }

    /// A missing live request may still have a durable receipt. Known foreign or lapsed
    /// requests must be refused before persistence can replay any receipt.
    pub(crate) fn registration_request_for_tenant(
        &self,
        request_id: &str,
        tenant_id: &str,
        now: u64,
    ) -> Result<Option<&StoredRegistrationRequest>, ServiceError> {
        let request = self.client_authority().registration_request(request_id);
        if request.is_some_and(|request| {
            request.lapsed_at(now)
                || !self.registration_request_belongs_to_tenant(request, tenant_id)
        }) {
            return Err(Self::registration_request_not_found());
        }
        Ok(request)
    }

    pub(crate) fn registration_request_view(
        &self,
        presented_token: &str,
        request_id: &str,
        now: u64,
    ) -> Result<RegistrationRequestView, ServiceError> {
        let manager = self.authorize(presented_token, MANAGEMENT_SCOPE, now)?;
        self.registration_request_for_tenant(request_id, &manager.tenant_id, now)?
            .map(registration_request_view)
            .ok_or_else(Self::registration_request_not_found)
    }

    pub(crate) fn registration_request_views(
        &self,
        presented_token: &str,
        status: &str,
        now: u64,
    ) -> Result<RegistrationRequestListView, ServiceError> {
        let manager = self.authorize(presented_token, MANAGEMENT_SCOPE, now)?;
        let mut requests: Vec<RegistrationRequestView> = self
            .client_authority()
            .registration_requests()
            // Reads hide what the next staged write at this `now` would prune.
            .filter(|request| !request.lapsed_at(now))
            .filter(|request| {
                self.registration_request_belongs_to_tenant(request, &manager.tenant_id)
            })
            .filter(|request| match status {
                "pending" => request.decision.is_none(),
                "approved" => request
                    .decision
                    .as_ref()
                    .is_some_and(|decision| decision.approved),
                "refused" => request
                    .decision
                    .as_ref()
                    .is_some_and(|decision| !decision.approved),
                "all" => true,
                _ => false,
            })
            .map(registration_request_view)
            .collect();
        requests.sort_by(|left, right| {
            (left.filed_at_unix_seconds, &left.request_id)
                .cmp(&(right.filed_at_unix_seconds, &right.request_id))
        });
        Ok(RegistrationRequestListView { requests })
    }

    pub(crate) fn application_roster_view(
        &self,
        presented_token: &str,
        application_id: &str,
        now: u64,
    ) -> Result<ApplicationRosterView, ServiceError> {
        if crate::client_auth::validate_consumer_identifier(application_id).is_err() {
            return consumer_refusal(
                "application-context-invalid",
                "application identifier is not canonical",
            );
        }
        let manager = self.authorize(presented_token, MANAGEMENT_SCOPE, now)?;
        let registered = self
            .client_authority()
            .registered_clients()
            .find(|r| r.application_id == application_id && r.tenant_id == manager.tenant_id)
            .ok_or_else(|| ServiceError::ConsumerRefused {
                code: "application-not-active",
                detail: "application is not registered in this tenant".to_owned(),
            })?;
        let authority_bytes = self
            .client_authority()
            .application_authority(&registered.application_id)
            .ok_or_else(|| ServiceError::ConsumerRefused {
                code: "application-not-active",
                detail: "application has no computation authority".to_owned(),
            })?;
        let authority: ApplicationAuthority = decode(authority_bytes)?;
        Ok(ApplicationRosterView {
            application_id: registered.application_id.clone(),
            tenant_id: registered.tenant_id.clone(),
            operator_principal: authority.roster.operator_principal.to_string(),
            roster: authority.roster,
            admission_policies: authority.admission_policies,
        })
    }

    pub(crate) fn manage_client_lifecycle(
        &mut self,
        prepared: PreparedConsumerOperation<ClientLifecycleCommand>,
        now: u64,
    ) -> Result<OperationView<ClientLifecycleResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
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
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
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
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let operation_id = &intent.operation_id;
        // Re-admit at commit so a membership suspended after preparation never lands a claim.
        self.admit_membership_subject(&intent.workload, &command.claim.envelope.subject)?;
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
            claim_id: command.claim.claim_id.clone(),
            participation_epoch: command.expected_participation_epoch,
            state: ContributionClaimState::Active,
        };
        let purpose = command.claim.envelope.audience_purpose.as_str();
        store_view_with_summary(
            self,
            intent,
            now,
            now,
            result,
            Some(ClaimSummaryBindings {
                signal_type: command.claim.signal_type,
                subject: command.claim.envelope.subject,
                owner_presentation_grant_id: command.claim.envelope.consent_grant_id,
                purpose: purpose.to_owned(),
                recipient: command.claim.envelope.consent_recipient,
            }),
        )
    }

    pub(crate) fn submit_contribution_lifecycle_event(
        &mut self,
        prepared: PreparedConsumerOperation<SubmitLifecycleEventCommand>,
        rows: LifecycleEventRows,
        now: u64,
    ) -> Result<OperationView<LifecycleEventResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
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

    pub(crate) fn prepare_owner_presentation_grant(
        &self,
        presented_token: &str,
        command: RegisterOwnerPresentationGrantCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<RegisterOwnerPresentationGrantCommand>, ServiceError>
    {
        check_command(&command.idempotency_key, &command)?;
        validate_projection_request(&OwnerPresentedProjectionRequest {
            subject: command.subject.clone(),
            sources: Vec::new(),
            owner_presentation_grant_id: command.owner_presentation_grant_id.clone(),
            purpose: command.purpose,
            recipient: command.recipient.clone(),
            period: command.period.clone(),
            after_claim_id: None,
            limit: None,
        })?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let fingerprint = fingerprint(&(
            &command.owner_presentation_grant_id,
            &command.subject,
            command.purpose,
            &command.recipient,
            &command.period,
        ))?;
        let intent = ConsumerOperationIntent::new(
            workload,
            OwnerPresentationGrantResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }

    pub(crate) fn register_owner_presentation_grant(
        &mut self,
        prepared: PreparedConsumerOperation<RegisterOwnerPresentationGrantCommand>,
        now: u64,
    ) -> Result<OperationView<OwnerPresentationGrantResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let workload = &intent.workload;
        // The stored subject is the caller's admitted membership handle, resolved under the
        // same staged command as the insert: the grant authorizes that application's own
        // membership scope, not a free-text subject other applications could reinterpret.
        let admitted = self.admit_membership_subject(workload, &command.subject)?;
        let stored_subject = admitted.handle.as_str().to_owned();
        let consent_revision = self
            .client_authority_mut()
            .insert_owner_presentation_grant(
                crate::client_auth::StoredOwnerPresentationGrant {
                    grant_id: command.owner_presentation_grant_id.clone(),
                    tenant_id: workload.tenant_id.clone(),
                    application_id: workload.application_id.clone(),
                    subject: stored_subject.clone(),
                    purpose: command.purpose,
                    recipient: command.recipient.clone(),
                    period_start: command.period.starts_at_unix_seconds,
                    period_end: command.period.ends_at_unix_seconds,
                    registered_at_unix_seconds: now,
                    identity: Some(crate::client_auth::StoredGrantIdentityBinding {
                        membership_epoch: admitted.membership_epoch,
                        binding_epoch: admitted.binding_epoch,
                    }),
                },
                command.expected_consent_revision,
            )
            .map_err(owner_grant_mutation_refusal)?;
        let result = OwnerPresentationGrantResult {
            operation_id: intent.operation_id.clone(),
            owner_presentation_grant_id: command.owner_presentation_grant_id.clone(),
            subject: stored_subject.clone(),
            purpose: command.purpose,
            recipient: command.recipient.clone(),
            period: command.period,
            consent_revision,
        };
        store_view_with_summary(
            self,
            intent,
            command.created_at_unix_seconds,
            now,
            result,
            Some(ClaimSummaryBindings {
                signal_type: "passport:owner-presentation-grant/v1".to_owned(),
                subject: stored_subject,
                owner_presentation_grant_id: command.owner_presentation_grant_id,
                purpose: command.purpose.as_str().to_owned(),
                recipient: command.recipient,
            }),
        )
    }

    pub(crate) fn prepare_owner_presentation_grant_withdraw(
        &self,
        presented_token: &str,
        command: WithdrawOwnerPresentationGrantCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<WithdrawOwnerPresentationGrantCommand>, ServiceError>
    {
        check_command(&command.idempotency_key, &command)?;
        validate_owner_grant_field(
            "owner_presentation_grant_id",
            &command.owner_presentation_grant_id,
        )?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let fingerprint = fingerprint(&(
            &command.owner_presentation_grant_id,
            &command.subject,
            command.expected_consent_revision,
        ))?;
        let intent = ConsumerOperationIntent::new(
            workload,
            OwnerPresentationGrantWithdrawResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }

    pub(crate) fn withdraw_owner_presentation_grant(
        &mut self,
        prepared: PreparedConsumerOperation<WithdrawOwnerPresentationGrantCommand>,
        now: u64,
    ) -> Result<OperationView<OwnerPresentationGrantWithdrawResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let workload = &intent.workload;
        // Withdrawal is identity-free: it reaches suspended, terminal-bound, and
        // legacy-unbound grants, so the stored subject — not admission — decides the
        // membership scope. The consent revision CAS still fences stale replays.
        let bindings = self
            .client_authority()
            .inspect_owner_presentation_grant(
                &workload.tenant_id,
                &workload.application_id,
                &command.owner_presentation_grant_id,
                &command.subject,
            )
            .0
            .map(|grant| ClaimSummaryBindings {
                signal_type: "passport:owner-presentation-grant/v1".to_owned(),
                subject: command.subject.clone(),
                owner_presentation_grant_id: command.owner_presentation_grant_id.clone(),
                purpose: grant.purpose.as_str().to_owned(),
                recipient: grant.recipient.clone(),
            });
        let consent_revision = self
            .client_authority_mut()
            .withdraw_owner_presentation_grant(
                &workload.tenant_id,
                &workload.application_id,
                &command.owner_presentation_grant_id,
                &command.subject,
                command.expected_consent_revision,
            )
            .map_err(owner_grant_mutation_refusal)?;
        let result = OwnerPresentationGrantWithdrawResult {
            operation_id: intent.operation_id.clone(),
            owner_presentation_grant_id: command.owner_presentation_grant_id.clone(),
            subject: command.subject.clone(),
            consent_revision,
        };
        store_view_with_summary(
            self,
            intent,
            command.created_at_unix_seconds,
            now,
            result,
            bindings,
        )
    }

    pub(crate) fn prepare_owner_presentation_grant_supersede(
        &self,
        presented_token: &str,
        command: SupersedeOwnerPresentationGrantCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<SupersedeOwnerPresentationGrantCommand>, ServiceError>
    {
        check_command(&command.idempotency_key, &command)?;
        validate_projection_request(&OwnerPresentedProjectionRequest {
            subject: command.subject.clone(),
            sources: Vec::new(),
            owner_presentation_grant_id: command.owner_presentation_grant_id.clone(),
            purpose: command.purpose,
            recipient: command.recipient.clone(),
            period: command.period.clone(),
            after_claim_id: None,
            limit: None,
        })?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let fingerprint = fingerprint(&(
            &command.owner_presentation_grant_id,
            &command.subject,
            command.purpose,
            &command.recipient,
            &command.period,
            command.expected_consent_revision,
        ))?;
        let intent = ConsumerOperationIntent::new(
            workload,
            OwnerPresentationGrantSupersededResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }

    pub(crate) fn supersede_owner_presentation_grant(
        &mut self,
        prepared: PreparedConsumerOperation<SupersedeOwnerPresentationGrantCommand>,
        now: u64,
    ) -> Result<OperationView<OwnerPresentationGrantSupersededResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let workload = &intent.workload;
        // Supersession rebinds the grant to the caller's currently admitted membership
        // epochs: a grant written under an older fence takes the new terms and the new
        // identity binding together.
        let admitted = self.admit_membership_subject(workload, &command.subject)?;
        let stored_subject = admitted.handle.as_str().to_owned();
        let consent_revision = self
            .client_authority_mut()
            .supersede_owner_presentation_grant(
                crate::client_auth::StoredOwnerPresentationGrant {
                    grant_id: command.owner_presentation_grant_id.clone(),
                    tenant_id: workload.tenant_id.clone(),
                    application_id: workload.application_id.clone(),
                    subject: stored_subject.clone(),
                    purpose: command.purpose,
                    recipient: command.recipient.clone(),
                    period_start: command.period.starts_at_unix_seconds,
                    period_end: command.period.ends_at_unix_seconds,
                    registered_at_unix_seconds: now,
                    identity: Some(crate::client_auth::StoredGrantIdentityBinding {
                        membership_epoch: admitted.membership_epoch,
                        binding_epoch: admitted.binding_epoch,
                    }),
                },
                command.expected_consent_revision,
            )
            .map_err(owner_grant_mutation_refusal)?;
        let result = OwnerPresentationGrantSupersededResult {
            operation_id: intent.operation_id.clone(),
            owner_presentation_grant_id: command.owner_presentation_grant_id.clone(),
            subject: stored_subject.clone(),
            purpose: command.purpose,
            recipient: command.recipient.clone(),
            period: command.period,
            consent_revision,
        };
        store_view_with_summary(
            self,
            intent,
            command.created_at_unix_seconds,
            now,
            result,
            Some(ClaimSummaryBindings {
                signal_type: "passport:owner-presentation-grant/v1".to_owned(),
                subject: stored_subject,
                owner_presentation_grant_id: command.owner_presentation_grant_id,
                purpose: command.purpose.as_str().to_owned(),
                recipient: command.recipient,
            }),
        )
    }

    pub(crate) fn prepare_owner_presentation_grant_narrow(
        &self,
        presented_token: &str,
        command: NarrowOwnerPresentationGrantCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<NarrowOwnerPresentationGrantCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        validate_owner_grant_field(
            "owner_presentation_grant_id",
            &command.owner_presentation_grant_id,
        )?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let fingerprint = fingerprint(&(
            &command.owner_presentation_grant_id,
            &command.subject,
            &command.period,
            command.expected_consent_revision,
        ))?;
        let intent = ConsumerOperationIntent::new(
            workload,
            OwnerPresentationGrantNarrowedResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }

    pub(crate) fn narrow_owner_presentation_grant(
        &mut self,
        prepared: PreparedConsumerOperation<NarrowOwnerPresentationGrantCommand>,
        now: u64,
    ) -> Result<OperationView<OwnerPresentationGrantNarrowedResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let workload = &intent.workload;
        // Narrowing keeps the stored terms and identity binding; it can only shrink the
        // covered period, so admission is not re-required. The stored grant supplies the
        // purpose and recipient echoed in the result.
        let consent_revision = self
            .client_authority_mut()
            .narrow_owner_presentation_grant(
                &workload.tenant_id,
                &workload.application_id,
                &command.owner_presentation_grant_id,
                &command.subject,
                (
                    command.period.starts_at_unix_seconds,
                    command.period.ends_at_unix_seconds,
                ),
                command.expected_consent_revision,
            )
            .map_err(owner_grant_mutation_refusal)?;
        let (stored, _) = self.client_authority().inspect_owner_presentation_grant(
            &workload.tenant_id,
            &workload.application_id,
            &command.owner_presentation_grant_id,
            &command.subject,
        );
        let (purpose, recipient) = stored
            .map(|grant| (grant.purpose, grant.recipient.clone()))
            .ok_or_else(|| ServiceError::DurableStateUnreadable {
                detail: "a narrowed owner presentation grant is absent".to_owned(),
            })?;
        let result = OwnerPresentationGrantNarrowedResult {
            operation_id: intent.operation_id.clone(),
            owner_presentation_grant_id: command.owner_presentation_grant_id.clone(),
            subject: command.subject.clone(),
            purpose,
            recipient: recipient.clone(),
            period: command.period.clone(),
            consent_revision,
        };
        store_view_with_summary(
            self,
            intent,
            command.created_at_unix_seconds,
            now,
            result,
            Some(ClaimSummaryBindings {
                signal_type: "passport:owner-presentation-grant/v1".to_owned(),
                subject: command.subject,
                owner_presentation_grant_id: command.owner_presentation_grant_id,
                purpose: purpose.as_str().to_owned(),
                recipient,
            }),
        )
    }

    /// One membership's view of a grant id: the stored terms when the grant exists, and
    /// always the membership's current consent revision — the value lifecycle mutations
    /// compare and swap against. The subject handle must admit for this workload, so the
    /// route can never be probed for another application's consent state.
    pub(crate) fn inspect_owner_presentation_grant(
        &self,
        presented_token: &str,
        owner_presentation_grant_id: &str,
        subject: &str,
        now: u64,
    ) -> Result<OwnerPresentationGrantStatus, ServiceError> {
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let admitted = self.admit_membership_subject(&workload, subject)?;
        let (stored, consent_revision) = self.client_authority().inspect_owner_presentation_grant(
            &workload.tenant_id,
            &workload.application_id,
            owner_presentation_grant_id,
            admitted.handle.as_str(),
        );
        Ok(OwnerPresentationGrantStatus {
            consent_revision,
            grant: stored.map(|grant| OwnerPresentationGrantTerms {
                grant_id: owner_presentation_grant_id.to_owned(),
                subject: admitted.handle.as_str().to_owned(),
                purpose: grant.purpose,
                recipient: grant.recipient.clone(),
                period_starts_at_unix_seconds: grant.period_start,
                period_ends_at_unix_seconds: grant.period_end,
                registered_at_unix_seconds: grant.registered_at_unix_seconds,
            }),
        })
    }

    /// Parse a presented membership handle and admit its membership for this workload's
    /// effects. Handles are the only application-visible subject coordinates: admission
    /// resolves the handle inside the workload's application, requires the membership to be
    /// the pair-reserving, Active membership of a canonical, currently controlled person in
    /// the workload's tenant, and requires that person's participation epoch to be Active.
    ///
    /// Every refusal is opaque: malformed handle, unknown handle, foreign tenant, any
    /// non-active membership state, a provisional or terminal person, suspected-duplicate or
    /// contested uncertainty, withdrawn control, and a non-active epoch all return the same
    /// refusal so the endpoint is never an oracle over identity states.
    pub(crate) fn admit_membership_subject(
        &self,
        workload: &AuthorizedWorkload,
        subject: &str,
    ) -> Result<AdmittedMembership, ServiceError> {
        let handle = MembershipHandle::deserialize(serde::de::value::StrDeserializer::<
            serde::de::value::Error,
        >::new(subject))
        .map_err(|_| membership_not_admitted())?;
        let Ok(application) = IdentityApplicationId::new(workload.application_id.clone()) else {
            return Err(membership_not_admitted());
        };
        let Ok(tenant) = IdentityTenantId::new(workload.tenant_id.clone()) else {
            return Err(membership_not_admitted());
        };
        let membership = self
            .identity()
            .membership_by_handle(&application, &handle)
            .filter(|membership| {
                membership.tenant == tenant && membership.state == MembershipState::Active
            })
            .ok_or_else(membership_not_admitted)?;
        let person = self
            .identity()
            .person(&membership.subject)
            .filter(|person| {
                person.uncertainty().is_none()
                    && person.control().is_current()
                    && *person.disposition() == PersonDisposition::Canonical
                    && person.participation().status() == ParticipationEpochStatus::Active
            })
            .ok_or_else(membership_not_admitted)?;
        let _ = person;
        Ok(AdmittedMembership {
            handle,
            subject: membership.subject.clone(),
            membership_epoch: membership.membership_epoch,
            binding_epoch: membership.binding_epoch,
        })
    }

    /// Authorize one owner-presented read and freeze its selection: the caller's membership
    /// handle resolves to its admitted scope first, then each named source application
    /// contributes the same person's own membership scope. The returned vector pairs each
    /// `scope_keys[1..]` with the source application and handle it was authorized under, so
    /// release re-authorization can re-check the standalone grant per source scope. The
    /// witness freezes the caller's identity epochs, its standalone-grant match, and the
    /// membership's consent revision so a consent change mid-fetch is refused at finalize.
    pub(crate) fn prepare_passport_read(
        &self,
        presented_token: &str,
        request: &OwnerPresentedProjectionRequest,
        now: u64,
    ) -> Result<
        (
            ratahq_store::ContributionProjectionQuery,
            Vec<AuthorizedSourceScope>,
            ConsentWitness,
        ),
        ServiceError,
    > {
        validate_projection_request(request)?;
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let admitted = self.admit_membership_subject(&workload, &request.subject)?;
        let caller_subject = admitted.handle.as_str();
        let mut scope_keys = vec![contribution_key(&workload, caller_subject)];
        let mut sources = Vec::with_capacity(request.sources.len());
        let tenant_id = workload.tenant_id.clone();
        for source_application_id in &request.sources {
            // Naming the caller's own application adds nothing: it is already scope zero.
            if source_application_id == &workload.application_id {
                continue;
            }
            let application =
                IdentityApplicationId::new(source_application_id.clone()).map_err(|_| {
                    ServiceError::ConsumerRefused {
                        code: "owner-presentation-refused",
                        detail: "a source application id is malformed".to_owned(),
                    }
                })?;
            // The source scope is derived from the same canonical person's Active,
            // same-tenant membership. Its existence is not disclosure consent: absence
            // must be indistinguishable from a missing source-owned grant.
            let membership = self
                .identity()
                .pair_reserving_membership(&admitted.subject, &application)
                .filter(|membership| {
                    membership.subject == admitted.subject
                        && membership.tenant.as_str() == tenant_id
                        && membership.state == MembershipState::Active
                })
                .ok_or_else(|| ServiceError::ConsumerRefused {
                    code: "owner-presentation-refused",
                    detail: "a source scope has no matching owner-presented grant".to_owned(),
                })?;
            // Claim rows cannot consent to cross-application selection: the source scope is
            // authorized only by a standalone owner-presentation grant the source
            // application registered for its own handle, under the epochs live right now.
            if !self.client_authority().matches_owner_presentation_grant(
                OwnerPresentationGrantQuery {
                    tenant_id: &tenant_id,
                    application_id: source_application_id,
                    subject: membership.handle.as_str(),
                    grant_id: &request.owner_presentation_grant_id,
                    purpose: request.purpose,
                    recipient: &request.recipient,
                    period: (
                        request.period.starts_at_unix_seconds,
                        request.period.ends_at_unix_seconds,
                    ),
                    membership_epoch: membership.membership_epoch,
                    binding_epoch: membership.binding_epoch,
                },
            ) {
                return consumer_refusal(
                    "owner-presentation-refused",
                    "a source scope has no matching owner-presented grant",
                );
            }
            scope_keys.push(contribution_scope_key(
                &tenant_id,
                source_application_id,
                membership.handle.as_str(),
            ));
            sources.push(AuthorizedSourceScope {
                application_id: source_application_id.clone(),
                subject: membership.handle.as_str().to_owned(),
                membership_epoch: membership.membership_epoch,
                binding_epoch: membership.binding_epoch,
                consent_revision: self.client_authority().owner_grant_consent_revision(
                    &tenant_id,
                    source_application_id,
                    membership.handle.as_str(),
                ),
            });
        }
        let after_record_key = request
            .after_claim_id
            .as_deref()
            .map(|cursor| decode_projection_cursor(cursor, &workload.tenant_id, &scope_keys))
            .transpose()?;
        let caller_consent = ConsentWitness {
            membership_epoch: admitted.membership_epoch,
            binding_epoch: admitted.binding_epoch,
            consent_revision: self.client_authority().owner_grant_consent_revision(
                &tenant_id,
                &workload.application_id,
                caller_subject,
            ),
            standalone_matched: self.client_authority().matches_owner_presentation_grant(
                OwnerPresentationGrantQuery {
                    tenant_id: &tenant_id,
                    application_id: &workload.application_id,
                    subject: caller_subject,
                    grant_id: &request.owner_presentation_grant_id,
                    purpose: request.purpose,
                    recipient: &request.recipient,
                    period: (
                        request.period.starts_at_unix_seconds,
                        request.period.ends_at_unix_seconds,
                    ),
                    membership_epoch: admitted.membership_epoch,
                    binding_epoch: admitted.binding_epoch,
                },
            ),
        };
        Ok((
            ratahq_store::ContributionProjectionQuery {
                scope_keys,
                grant_id: request.owner_presentation_grant_id.clone(),
                purpose: request.purpose.as_str().to_owned(),
                recipient: request.recipient.clone(),
                period_start: request.period.starts_at_unix_seconds,
                period_end: request.period.ends_at_unix_seconds,
                after_record_key,
                limit: request.limit.unwrap_or(DEFAULT_PASSPORT_LIMIT),
            },
            sources,
            caller_consent,
        ))
    }

    pub(crate) fn project_contribution_page(
        request: &OwnerPresentedProjectionRequest,
        query: &ratahq_store::ContributionProjectionQuery,
        page: ratahq_store::ContributionProjectionPage,
    ) -> Result<PassportProjection, ServiceError> {
        let request_limit = request.limit.unwrap_or(DEFAULT_PASSPORT_LIMIT);
        if !page.matched_grant {
            return consumer_refusal(
                "owner-presentation-refused",
                "no admitted claim binds this subject, purpose, recipient, period, and owner-presented grant",
            );
        }
        let invalid_page = || ServiceError::DurableStateUnreadable {
            detail: "stored contribution page violates its authorized selection".to_owned(),
        };
        // Pages are bounded by count and by stored bytes; either kind of truncation ends in
        // one lookahead row that is decoded and validated (a corrupt successor must not
        // manufacture a cursor), then dropped without being emitted.
        let record_lengths = page
            .records
            .iter()
            .map(|row| row.record_bytes.len())
            .collect::<Vec<_>>();
        let (emitted, truncated) =
            ratahq_store::split_contribution_projection_page(&record_lengths, request_limit)
                .map_err(|_| invalid_page())?;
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
        let mut signals = Vec::with_capacity(emitted);
        let mut next_cursor = None;
        let mut previous_key = query.after_record_key.as_deref();
        for (position, row) in page.records.iter().enumerate() {
            let fields = row.projection.as_ref().ok_or_else(invalid_page)?;
            if !query.scope_keys.iter().any(|scope| scope == &row.scope_key)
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
            previous_key = Some(&row.record_key);
            let stored = decode_contribution_claim(row)?;
            if position >= emitted {
                continue;
            }
            if truncated && position + 1 == emitted {
                next_cursor = Some(encode_projection_cursor(&row.record_key));
            }
            signals.push(PassportSignal {
                claim: stored.claim,
                state: stored.state,
                finalized: stored.finalized,
            });
        }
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

    pub(crate) fn prepare_management_dispute_read(
        &self,
        presented_token: &str,
        application_id: &str,
        claim_id: &str,
        now: u64,
    ) -> Result<String, ServiceError> {
        validate_text("claim_id", claim_id, 128)?;
        if crate::client_auth::validate_consumer_identifier(application_id).is_err() {
            return consumer_refusal(
                "application-context-invalid",
                "application identifier is not canonical",
            );
        }
        let manager = self.authorize(presented_token, MANAGEMENT_SCOPE, now)?;
        if !self
            .client_authority()
            .registered_clients()
            .any(|registration| {
                registration.tenant_id == manager.tenant_id
                    && registration.application_id == application_id
            })
        {
            return consumer_refusal(
                "claim-not-found",
                "claim is not admitted for this application",
            );
        }
        Ok(format!(
            "{}\u{1f}{application_id}\u{1f}{claim_id}",
            manager.tenant_id
        ))
    }

    /// Authorize one served reliability derivation and freeze every governed input under the
    /// service lock. The request contributes only the key, declarations, and requested hops;
    /// workload tenant/application bind the parameter set, the ledger partition, and the
    /// governor that seals the manifest.
    pub(crate) fn prepare_reliability_derivation(
        &self,
        presented_token: &str,
        request: ReliabilityDerivationServingRequest,
        now: u64,
    ) -> Result<ReliabilityDerivationPlan, ServiceError> {
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        // The reliability subject must be an Active, pair-reserving membership inside this
        // workload's own application — the roster alone cannot establish current membership.
        self.admit_membership_subject(&workload, request.key.source_continuity.as_str())?;
        let catalog = self
            .contextual_evidence()
            .ok_or_else(|| ServiceError::ConsumerRefused {
                code: "contextual-evidence-unconfigured",
                detail: "no governed contextual evidence is configured for this service".to_owned(),
            })?;
        let tenant = TenantId::new(workload.tenant_id.clone()).map_err(|_| {
            ServiceError::ConsumerRefused {
                code: "application-context-invalid",
                detail: "workload tenant is not canonical".to_owned(),
            }
        })?;
        let application = ApplicationId::new(workload.application_id.clone()).map_err(|_| {
            ServiceError::ConsumerRefused {
                code: "application-context-invalid",
                detail: "workload application is not canonical".to_owned(),
            }
        })?;
        let parts =
            catalog.derivation_parts(&tenant, &application, request, self.custody(), now)?;
        Ok(ReliabilityDerivationPlan { workload, parts })
    }

    /// Authorize one served room-moderation projection under the service lock. The grouping's
    /// declared tenant, application, and room must equal the authorized workload's own —
    /// checked here as an explicit refusal before any opaque engine check.
    pub(crate) fn prepare_room_moderation(
        &self,
        presented_token: &str,
        request: RoomModerationServingRequest,
        now: u64,
    ) -> Result<RoomModerationPlan, ServiceError> {
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        let catalog = self
            .contextual_evidence()
            .ok_or_else(|| ServiceError::ConsumerRefused {
                code: "contextual-evidence-unconfigured",
                detail: "no governed contextual evidence is configured for this service".to_owned(),
            })?;
        let tenant = TenantId::new(workload.tenant_id.clone()).map_err(|_| {
            ServiceError::ConsumerRefused {
                code: "application-context-invalid",
                detail: "workload tenant is not canonical".to_owned(),
            }
        })?;
        let application = ApplicationId::new(workload.application_id.clone()).map_err(|_| {
            ServiceError::ConsumerRefused {
                code: "application-context-invalid",
                detail: "workload application is not canonical".to_owned(),
            }
        })?;
        let parts = catalog.room_parts(&tenant, &application, request, self.custody(), now)?;
        Ok(RoomModerationPlan { workload, parts })
    }

    /// Reauthorize after a detached fetch and prove the workload selection did not change
    /// while the service lock was released. The governed plan is config-deterministic, so a
    /// matching workload triple plus a matching unconfigured state reproduces it exactly.
    pub(crate) fn finalize_reliability_derivation_authorization(
        &self,
        presented_token: &str,
        plan: &ReliabilityDerivationPlan,
        now: u64,
    ) -> Result<(), ServiceError> {
        self.check_frozen_workload(presented_token, &plan.workload, now)?;
        // Re-admit at release: a membership suspended during the detached fetch must still
        // refuse, so a snapshot is never released on a stale Active claim.
        self.admit_membership_subject(
            &plan.workload,
            plan.parts.input.key.source_continuity.as_str(),
        )?;
        Ok(())
    }

    /// The room counterpart: reauthorize and compare the frozen workload.
    pub(crate) fn finalize_room_moderation_authorization(
        &self,
        presented_token: &str,
        plan: &RoomModerationPlan,
        now: u64,
    ) -> Result<(), ServiceError> {
        self.check_frozen_workload(presented_token, &plan.workload, now)
    }

    fn check_frozen_workload(
        &self,
        presented_token: &str,
        frozen: &AuthorizedWorkload,
        now: u64,
    ) -> Result<(), ServiceError> {
        let workload = self.authorize(presented_token, SUBMISSION_SCOPE, now)?;
        if (
            &workload.client_id,
            &workload.application_id,
            &workload.tenant_id,
        ) != (&frozen.client_id, &frozen.application_id, &frozen.tenant_id)
        {
            return Err(ServiceError::DurableStateUnreadable {
                detail: "derivation authorization changed its workload during fetch".to_owned(),
            });
        }
        Ok(())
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

    pub fn authorize(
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
    contribution_prefix_from(&workload.tenant_id, &workload.application_id)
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

/// The complete scope coordinate of one membership's contribution records.
pub(crate) fn contribution_scope_key(
    tenant_id: &str,
    application_id: &str,
    subject: &str,
) -> String {
    format!("{tenant_id}\u{1f}{application_id}\u{1f}{subject}")
}

/// The `{tenant}\u{1f}{application}\u{1f}` prefix every contribution record key in that
/// application scope starts with.
pub(crate) fn contribution_prefix_from(tenant_id: &str, application_id: &str) -> String {
    format!("{tenant_id}\u{1f}{application_id}\u{1f}")
}

/// Split one contribution record key back into its tenant, application, and identifier
/// segments; `None` when the key does not carry exactly two separators.
pub(crate) fn parse_contribution_key(key: &str) -> Option<(&str, &str, &str)> {
    let (prefix, identifier) = key.rsplit_once('\u{1f}')?;
    let (tenant_id, application_id) = prefix.split_once('\u{1f}')?;
    (!identifier.is_empty() && !application_id.is_empty()).then_some((
        tenant_id,
        application_id,
        identifier,
    ))
}

/// Wire bound for the encoded projection cursor. The cursor encodes a complete record
/// key — three segments of at most 128 bytes plus two separators — in unpadded base64,
/// so any longer encoding is malformed by construction.
pub(crate) const MAX_PROJECTION_CURSOR_BYTES: usize = (3 * 128_usize + 2).div_ceil(3) * 4;

/// Map a grant-ledger failure onto the public refusal surface: capacity and stale
/// compare-and-swap get their own codes; every other refusal stays opaque.
fn owner_grant_mutation_refusal(error: crate::client_auth::ClientAuthError) -> ServiceError {
    match error {
        crate::client_auth::ClientAuthError::OwnerGrantCapacity => ServiceError::ConsumerRefused {
            code: "owner-presentation-capacity",
            detail: "the owner-presentation grant partition has no room for this grant".to_owned(),
        },
        crate::client_auth::ClientAuthError::OwnerGrantStale => ServiceError::ConsumerRefused {
            code: "owner-presentation-revision",
            detail: "the membership's consent revision no longer matches".to_owned(),
        },
        _ => ServiceError::ConsumerRefused {
            code: "owner-presentation-refused",
            detail: "owner presentation grant conflicts with an existing grant binding".to_owned(),
        },
    }
}

/// The grant-shape checks `validate_projection_request` gives read commands, for lifecycle
/// commands that carry no full request.
fn validate_owner_grant_field(_field: &'static str, value: &str) -> Result<(), ServiceError> {
    if value.is_empty() || value.len() > 512 || value.chars().any(char::is_control) {
        return consumer_refusal(
            "owner-presentation-refused",
            "the owner presentation grant id is malformed",
        );
    }
    Ok(())
}

/// The cursor's wire form: URL-safe base64 of the complete record key
/// (`{tenant}\u{1f}{application}\u{1f}{claim_id}`) of the last emitted row. Opaque to
/// callers; only this encoding proves which authorized scope produced the boundary row.
fn encode_projection_cursor(record_key: &str) -> String {
    URL_SAFE_NO_PAD.encode(record_key)
}

/// Decode a presented cursor back to a complete record key and prove its tenant and
/// application belong to the frozen authorized scopes. A malformed encoding, a foreign
/// tenant, or an application outside `scope_keys` is refused rather than widened into a
/// row the read was not authorized to reach.
fn decode_projection_cursor(
    cursor: &str,
    tenant_id: &str,
    scope_keys: &[String],
) -> Result<String, ServiceError> {
    let invalid = || ServiceError::ConsumerRefused {
        code: "owner-presentation-refused",
        detail: "the projection cursor is not a row this read is authorized to continue from"
            .to_owned(),
    };
    let decoded = URL_SAFE_NO_PAD.decode(cursor).map_err(|_| invalid())?;
    let record_key = String::from_utf8(decoded).map_err(|_| invalid())?;
    let (cursor_tenant, cursor_application, identifier) =
        parse_contribution_key(&record_key).ok_or_else(invalid)?;
    let _ = identifier;
    // The cursor's scope must be one of the frozen authorized scopes: same tenant and
    // application — the record's identifier segment is unconstrained.
    let scope_authorized = scope_keys.iter().any(|scope| {
        parse_contribution_key(scope).is_some_and(|(scope_tenant, scope_application, _)| {
            scope_tenant == cursor_tenant && scope_application == cursor_application
        })
    });
    if cursor_tenant != tenant_id || !scope_authorized {
        return Err(invalid());
    }
    Ok(record_key)
}

/// A membership admitted to stand in for its person in one workload's effects. The handle is
/// the only application-visible coordinate it carries; `subject` and the two identity epochs
/// stay service-internal.
pub(crate) struct AdmittedMembership {
    /// The application-visible address of the admitted membership.
    pub handle: MembershipHandle,
    /// The canonical person behind it — used for same-person comparisons only, never emitted.
    pub subject: SubjectId,
    /// The membership epoch at admission: the identity fence grants bind and reads freeze.
    pub membership_epoch: u64,
    /// The binding epoch at admission: changes whenever a relation is rebound.
    pub binding_epoch: u64,
}

/// One explicitly authorized cross-application source scope: the source application and the
/// same person's derived membership handle in it. Frozen at read preparation, re-authorized
/// at release; never part of any emitted result.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AuthorizedSourceScope {
    pub application_id: String,
    /// Membership handle text as presented inside `application_id`.
    pub subject: String,
    /// The source membership's epoch frozen at preparation — any transition drifts the read.
    pub membership_epoch: u64,
    /// The source membership's binding epoch frozen at preparation.
    pub binding_epoch: u64,
    /// The source membership's consent revision frozen at preparation: a grant mutation
    /// mid-fetch is a release refusal, never a straddled generation.
    pub consent_revision: u64,
}

/// The caller membership's frozen consent state for one prepared read: its identity epochs,
/// its standalone-grant match, and the consent revision live at preparation. Finalize
/// compares a freshly frozen witness — any drift refuses release.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ConsentWitness {
    pub membership_epoch: u64,
    pub binding_epoch: u64,
    pub consent_revision: u64,
    /// Whether the caller's own standalone grant matched at preparation.
    pub standalone_matched: bool,
}

/// The one refusal identity admission emits: no caller can distinguish a malformed handle,
/// an unknown membership, a foreign tenant, or a person in any non-admitting state.
fn membership_not_admitted() -> ServiceError {
    ServiceError::ConsumerRefused {
        code: "membership-not-admitted",
        detail: "the presented membership does not admit this effect".to_owned(),
    }
}

fn decode_contribution_claim(
    row: &ratahq_store::StoredContributionRecord,
) -> Result<StoredContributionClaim, ServiceError> {
    let invalid = || ServiceError::DurableStateUnreadable {
        detail: "a stored contribution claim has invalid content or coordinates".to_owned(),
    };
    let stored: StoredContributionClaim =
        serde_json::from_slice(&row.record_bytes).map_err(|_| invalid())?;
    let (tenant_id, application_id, identifier) =
        parse_contribution_key(&row.record_key).ok_or_else(invalid)?;
    let platform_authority = format!("tenant:{tenant_id}/application:{application_id}");
    if row.kind != ratahq_store::ContributionRecordKind::Claim
        || identifier != stored.claim.claim_id
        || row.scope_key
            != contribution_scope_key(tenant_id, application_id, &stored.claim.envelope.subject)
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
    // `subject` is a membership handle: shape, resolution, and every boundary refusal
    // belong to `admit_membership_subject`, not to free-text validation here.
    validate_text(
        "owner_presentation_grant_id",
        &request.owner_presentation_grant_id,
        512,
    )?;
    validate_text("recipient", &request.recipient, 512)?;
    if request.sources.len() > ratahq_store::MAX_PROJECTION_SOURCES {
        return consumer_refusal(
            "owner-presentation-refused",
            "projection source bound exceeded",
        );
    }
    {
        let mut seen = BTreeSet::new();
        for source in &request.sources {
            // Empty or oversized segments (a stray comma in the wire parameter) are refused,
            // never widened or narrowed into another scope.
            if source.is_empty() || source.len() > 128 || source.chars().any(char::is_control) {
                return consumer_refusal(
                    "owner-presentation-refused",
                    "a projection source application id is malformed",
                );
            }
            if !seen.insert(source) {
                return consumer_refusal(
                    "owner-presentation-refused",
                    "projection sources must be distinct",
                );
            }
        }
    }
    if let Some(after_claim_id) = &request.after_claim_id {
        // The opaque cursor encodes a complete record key, not a bare claim id; an oversized
        // or control-bearing cursor is a scope refusal, not a claim-validation defect.
        if after_claim_id.len() > MAX_PROJECTION_CURSOR_BYTES
            || after_claim_id.chars().any(char::is_control)
        {
            return consumer_refusal(
                "owner-presentation-refused",
                "the projection cursor is malformed",
            );
        }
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

fn validate_registration_application_id(application_id: &str) -> Result<(), ServiceError> {
    if crate::client_auth::validate_consumer_identifier(application_id).is_err()
        || application_id.len() > MAX_REGISTRATION_APPLICATION_ID_BYTES
    {
        return consumer_refusal(
            "registration-request-invalid",
            "application identifier is not canonical or exceeds 64 bytes",
        );
    }
    Ok(())
}

fn registration_request_view(stored: &StoredRegistrationRequest) -> RegistrationRequestView {
    let status = match stored.decision.as_ref() {
        None => "pending",
        Some(decision) if decision.approved => "approved",
        Some(_) => "refused",
    };
    let decided = stored.decision.as_ref();
    RegistrationRequestView {
        request_id: stored.request_id.clone(),
        application_id: stored.application_id.clone(),
        key_id: stored.key_id.clone(),
        verifying_key: URL_SAFE_NO_PAD.encode(stored.verifying_key),
        contact: stored.contact.clone(),
        subjects: stored.subjects.clone(),
        status: status.to_owned(),
        filed_by_client_id: stored.filed_by_client_id.clone(),
        filed_at_unix_seconds: stored.filed_at_unix_seconds,
        decided_by_client_id: decided.map(|decision| decision.decided_by_client_id.clone()),
        decided_at_unix_seconds: decided.map(|decision| decision.decided_at_unix_seconds),
        decision_operation_id: decided.map(|decision| decision.operation_id.clone()),
        approved_client_id: decided.and_then(|decision| decision.approved_client_id.clone()),
        approved_workload_id: decided.and_then(|decision| decision.approved_workload_id.clone()),
        tenant_id: decided.and_then(|decision| decision.tenant_id.clone()),
        reason: decided.and_then(|decision| decision.reason.clone()),
    }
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

pub(crate) struct ClaimSummaryBindings {
    pub signal_type: String,
    pub subject: String,
    pub owner_presentation_grant_id: String,
    pub purpose: String,
    pub recipient: String,
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_operation_history_event(
    service: &RataHqService,
    operation_id: &str,
    key: &ratahq_store::OperationKey,
    descriptor: OperationHistoryDescriptor,
    recorded_at_unix_seconds: u64,
    provenance: &'static str,
    coverage_revision: u64,
    claim_bindings: Option<ClaimSummaryBindings>,
) -> ratahq_store::BusinessHistoryEvent {
    // The authenticated workload remains the actor, while state-changing management actions
    // are visible to the workload they affected. Tenant history includes this workload event
    // through the store's tenant/workload scope relation. A filing has no approved client yet,
    // so it uses the deterministic workload coordinates that approval will create; this keeps
    // the filed event with the applicant's eventual client instead of a shared filing/demo
    // credential. Approved decisions use the newly approved client coordinates as well.
    let affected_scope = match descriptor.affected_scope {
        AffectedHistoryScope::CallerWorkload => None,
        AffectedHistoryScope::RegistrationApplicant { application_id } => {
            Some(registration_history_scope(&application_id, &key.tenant_id))
        }
        AffectedHistoryScope::ApprovedWorkload {
            client_id,
            application_id,
            tenant_id,
        } => Some(ratahq_store::HistoryScope::Workload {
            client_id,
            application_id,
            tenant_id,
        }),
        AffectedHistoryScope::RegisteredClient { client_id } => service
            .client_authority()
            .registration(&client_id)
            .map(|registration| ratahq_store::HistoryScope::Workload {
                client_id: registration.client_id.clone(),
                application_id: registration.application_id.clone(),
                tenant_id: registration.tenant_id.clone(),
            }),
    };
    let history_scope = affected_scope.unwrap_or_else(|| ratahq_store::HistoryScope::Workload {
        client_id: key.client_id.clone(),
        application_id: key.application_id.clone(),
        tenant_id: key.tenant_id.clone(),
    });
    let target_id = descriptor
        .target_id
        .unwrap_or_else(|| operation_id.to_owned());
    let state = descriptor.state.to_owned();
    let operation_kind = key.operation_kind.clone();
    ratahq_store::BusinessHistoryEvent {
        event_id: format!("history-{operation_id}"),
        schema_version: 1,
        scope: history_scope,
        actor_client_id: key.client_id.clone(),
        kind: descriptor.kind,
        target: ratahq_store::HistoryTarget {
            resource_type: operation_kind.clone(),
            resource_id: target_id,
            secondary_id: descriptor.target_secondary_id,
        },
        operation_id: Some(operation_id.to_owned()),
        recorded_at_unix_seconds,
        result_state: state.clone(),
        summary: ratahq_store::BusinessEventSummary {
            label: Some(operation_kind),
            state: Some(state),
            epoch: descriptor.epoch,
            signal_type: claim_bindings.as_ref().map(|b| b.signal_type.clone()),
            subject_count: None,
            idempotency_key: Some(key.idempotency_key.clone()),
            subject: claim_bindings.as_ref().map(|b| b.subject.clone()),
            owner_presentation_grant_id: claim_bindings
                .as_ref()
                .map(|b| b.owner_presentation_grant_id.clone()),
            purpose: claim_bindings.as_ref().map(|b| b.purpose.clone()),
            recipient: claim_bindings.as_ref().map(|b| b.recipient.clone()),
        },
        provenance: provenance.to_owned(),
        coverage_revision,
        service_revision: 0,
        event_position: 0,
    }
}

fn store_view<T: Serialize + ConsumerOperationResult>(
    service: &mut RataHqService,
    intent: ConsumerOperationIntent,
    created_at_unix_seconds: u64,
    now: u64,
    result: T,
) -> Result<OperationView<T>, ServiceError> {
    store_view_with_summary(service, intent, created_at_unix_seconds, now, result, None)
}

fn store_view_with_summary<T: Serialize + ConsumerOperationResult>(
    service: &mut RataHqService,
    intent: ConsumerOperationIntent,
    created_at_unix_seconds: u64,
    now: u64,
    result: T,
    claim_bindings: Option<ClaimSummaryBindings>,
) -> Result<OperationView<T>, ServiceError> {
    let bytes = encode(&result)?;
    let descriptor = result.history_descriptor();
    let event = build_operation_history_event(
        service,
        &intent.operation_id,
        &intent.key,
        descriptor,
        now,
        "atomic-operation",
        0,
        claim_bindings,
    );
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
        history: ratahq_store::BusinessHistoryWrite {
            events: vec![event],
            retention_before_unix_seconds: now.saturating_sub(service.history_retention_seconds()),
            registration_archive: None,
        },
    })?;
    Ok(OperationView {
        result,
        result_bytes: bytes,
    })
}

fn decode_view<T: DeserializeOwned>(bytes: Vec<u8>) -> Result<OperationView<T>, ServiceError> {
    let result = decode(&bytes)?;
    Ok(OperationView {
        result,
        result_bytes: bytes,
    })
}

pub(crate) fn registration_history_scope(
    application_id: &str,
    tenant_id: &str,
) -> ratahq_store::HistoryScope {
    ratahq_store::HistoryScope::Workload {
        client_id: format!("client-{application_id}"),
        application_id: application_id.to_owned(),
        tenant_id: tenant_id.to_owned(),
    }
}

pub(crate) fn decode_operation_view<T: DeserializeOwned>(
    bytes: Vec<u8>,
) -> Result<OperationView<T>, ServiceError> {
    decode_view(bytes)
}

fn operation_key(
    workload: &AuthorizedWorkload,
    kind: &str,
    idempotency_key: &str,
    semantic_fingerprint: &str,
) -> String {
    let scoped_key = digest(&[
        workload.client_id.as_str(),
        workload.application_id.as_str(),
        workload.tenant_id.as_str(),
        "v1",
        kind,
        idempotency_key,
    ]);
    // OperationKey is the durable lookup identity and remains unchanged so a surviving receipt
    // always replays its stored operation ID/fingerprint. A newly staged generation also binds
    // its opaque operation/event/archive identity to canonical meaning. After receipt pruning a
    // changed command can therefore coexist with retained history under the same client key;
    // semantically identical typed claim/lifecycle retries keep the same generation identity.
    digest(&[
        "ratahq-operation-generation-v2",
        scoped_key.as_str(),
        semantic_fingerprint,
    ])
    .trim_start_matches("sha256:")
    .to_owned()
}

fn fingerprint<T: Serialize>(value: &T) -> Result<String, ServiceError> {
    Ok(format!("sha256:{:x}", Sha256::digest(encode(value)?)))
}

/// Registration retries may receive a fresh transport wrapper timestamp after a lost response.
/// Rebuild the typed command and run the exact same serializer used for the original fingerprint;
/// serializing through `serde_json::Value` would reorder object keys and reject every otherwise
/// identical retry.
fn registration_filing_fingerprint_with_created_at(
    command: &RegistrationFilingCommand,
    created_at_unix_seconds: u64,
) -> Result<String, ServiceError> {
    let mut candidate = command.clone();
    candidate.created_at_unix_seconds = created_at_unix_seconds;
    fingerprint(&candidate)
}

fn registration_decision_fingerprint_with_created_at(
    command: &RegistrationDecisionCommand,
    created_at_unix_seconds: u64,
) -> Result<String, ServiceError> {
    let mut candidate = command.clone();
    candidate.created_at_unix_seconds = created_at_unix_seconds;
    fingerprint(&candidate)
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

    fn filing_command(created_at_unix_seconds: u64) -> RegistrationFilingCommand {
        RegistrationFilingCommand {
            idempotency_key: "registration-replay-key-1234567890".to_owned(),
            created_at_unix_seconds,
            application_id: "application-replay".to_owned(),
            key_id: "key-replay".to_owned(),
            verifying_key: [7; 32],
            contact: "applicant@example.test".to_owned(),
            subjects: vec!["subject-replay".to_owned()],
        }
    }

    fn decision_command(created_at_unix_seconds: u64) -> RegistrationDecisionCommand {
        RegistrationDecisionCommand {
            idempotency_key: "decision-replay-key-1234567890".to_owned(),
            created_at_unix_seconds,
            request_id: "request-replay".to_owned(),
            decision: RegistrationDecision::Approve,
            reason: None,
            operator_principal: "operator-replay".to_owned(),
        }
    }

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

    #[test]
    fn registration_timestamp_replay_uses_typed_field_order() -> Result<(), ServiceError> {
        let filing = filing_command(10);
        let later_filing = filing_command(20);
        assert_eq!(
            registration_filing_fingerprint_with_created_at(&filing, 20)?,
            fingerprint(&later_filing)?,
            "timestamp-only filing replay must use the original typed serializer"
        );
        let decision = decision_command(10);
        let later_decision = decision_command(20);
        assert_eq!(
            registration_decision_fingerprint_with_created_at(&decision, 20)?,
            fingerprint(&later_decision)?,
            "timestamp-only decision replay must use the original typed serializer"
        );
        let mut changed = later_filing;
        changed.subjects.push("different-subject".to_owned());
        assert_ne!(
            registration_filing_fingerprint_with_created_at(&filing, 20)?,
            fingerprint(&changed)?,
            "semantic filing changes remain idempotency conflicts"
        );
        Ok(())
    }

    #[test]
    fn operation_generation_identity_is_semantic_and_scope_bound() -> Result<(), ServiceError> {
        let workload = AuthorizedWorkload {
            client_id: "client-operation-generation".to_owned(),
            workload_id: "workload-operation-generation".to_owned(),
            application_id: "application-operation-generation".to_owned(),
            tenant_id: "tenant-operation-generation".to_owned(),
            environment: "production".to_owned(),
            audience: "https://api.ratahq.test/v1".to_owned(),
            purpose: "consumer-trust".to_owned(),
            scope: SUBMISSION_SCOPE.to_owned(),
        };
        let first_fingerprint = lifecycle_fingerprint(&command(10))?;
        let same_semantic_fingerprint = lifecycle_fingerprint(&command(10 + 8 * 24 * 60 * 60))?;
        assert_eq!(first_fingerprint, same_semantic_fingerprint);
        assert_eq!(
            operation_key(
                &workload,
                LifecycleEventResult::OPERATION_KIND,
                "operation-generation-key",
                &first_fingerprint,
            ),
            operation_key(
                &workload,
                LifecycleEventResult::OPERATION_KIND,
                "operation-generation-key",
                &same_semantic_fingerprint,
            ),
            "receipt-time-only lifecycle retries remain one semantic generation"
        );

        let mut changed = command(10);
        changed.event.reason = "different semantic event".to_owned();
        let changed_fingerprint = lifecycle_fingerprint(&changed)?;
        assert_ne!(first_fingerprint, changed_fingerprint);
        assert_ne!(
            operation_key(
                &workload,
                LifecycleEventResult::OPERATION_KIND,
                "operation-generation-key",
                &first_fingerprint,
            ),
            operation_key(
                &workload,
                LifecycleEventResult::OPERATION_KIND,
                "operation-generation-key",
                &changed_fingerprint,
            ),
            "a changed semantic generation receives a distinct retained-history identity"
        );
        Ok(())
    }
}
