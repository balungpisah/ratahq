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
        AuthorizedWorkload, ClientAssertionRequest, LifecycleExpectation, OperationPreparation,
        RegisteredWorkloadClient, RetentionPolicy, TokenEntropy, TokenOutcome, WorkloadGrant,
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

    pub fn onboard_workload(
        &mut self,
        presented_token: &str,
        command: ManagementOnboardingCommand,
        now: u64,
    ) -> Result<OperationView<OnboardingResult>, ServiceError> {
        self.client_authority_mut().observe_service_time(now)?;
        check_command(&command.idempotency_key, &command)?;
        let manager = self.authorize(presented_token, MANAGEMENT_SCOPE, now)?;
        let fingerprint = fingerprint(&command)?;
        let operation_key = operation_key(&manager, "onboard", &command.idempotency_key);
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
        if self
            .client_authority()
            .operation_matches(&operation_key, &fingerprint)?
        {
            let result = OnboardingResult {
                operation_id: operation_key.clone(),
                client_id: onboarding.registration.client_id.clone(),
                workload_id: onboarding.registration.workload_id.clone(),
                application_id: command.application_id.clone(),
                tenant_id: onboarding.registration.tenant_id.clone(),
            };
            return store_view(
                self,
                StoreViewContext {
                    workload: &manager,
                    operation_kind: "onboard",
                    idempotency_key: &command.idempotency_key,
                    created_at_unix_seconds: command.created_at_unix_seconds,
                    now,
                    operation_id: operation_key,
                    fingerprint,
                },
                result,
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
        store_view(
            self,
            StoreViewContext {
                workload: &manager,
                operation_kind: "onboard",
                idempotency_key: &command.idempotency_key,
                created_at_unix_seconds: command.created_at_unix_seconds,
                now,
                operation_id: operation_key,
                fingerprint,
            },
            result,
        )
    }

    pub fn manage_client_lifecycle(
        &mut self,
        presented_token: &str,
        command: ClientLifecycleCommand,
        now: u64,
    ) -> Result<OperationView<ClientLifecycleResult>, ServiceError> {
        self.client_authority_mut().observe_service_time(now)?;
        check_command(&command.idempotency_key, &command)?;
        crate::client_auth::validate_consumer_identifier(&command.client_id)?;
        let manager = self.authorize(presented_token, MANAGEMENT_SCOPE, now)?;
        if command.client_id == manager.client_id {
            return consumer_refusal(
                "client-lifecycle-self-refused",
                "a bearer cannot rotate or revoke its own authority",
            );
        }
        let fingerprint = fingerprint(&command)?;
        let operation_id = operation_key(&manager, "client-lifecycle", &command.idempotency_key);
        let exact_replay = self
            .client_authority()
            .operation_matches(&operation_id, &fingerprint)?;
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
            } => {
                let next_key_epoch = command
                    .expected_key_epoch
                    .checked_add(1)
                    .ok_or(crate::client_auth::ClientAuthError::LifecycleEpochExhausted)?;
                if exact_replay {
                    (
                        command.expected_client_epoch,
                        next_key_epoch,
                        command.expected_grant_epoch,
                        true,
                    )
                } else {
                    self.client_authority_mut().rotate_registered_key(
                        &expectation,
                        key_id.clone(),
                        *verifying_key,
                    )?
                }
            }
            ClientLifecycleAction::DisableAuthority => {
                let next_client_epoch = command
                    .expected_client_epoch
                    .checked_add(1)
                    .ok_or(crate::client_auth::ClientAuthError::LifecycleEpochExhausted)?;
                let next_grant_epoch = command
                    .expected_grant_epoch
                    .checked_add(1)
                    .ok_or(crate::client_auth::ClientAuthError::LifecycleEpochExhausted)?;
                if exact_replay {
                    (
                        next_client_epoch,
                        command.expected_key_epoch,
                        next_grant_epoch,
                        false,
                    )
                } else {
                    self.client_authority_mut()
                        .disable_registered_authority(&expectation)?
                }
            }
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
        store_view(
            self,
            StoreViewContext {
                workload: &manager,
                operation_kind: "client-lifecycle",
                idempotency_key: &command.idempotency_key,
                created_at_unix_seconds: command.created_at_unix_seconds,
                now,
                operation_id,
                fingerprint,
            },
            result,
        )
    }

    pub fn submit_trust_input(
        &mut self,
        presented_token: &str,
        command: ConsumerSubmissionCommand,
        now: u64,
    ) -> Result<OperationView<TrustResult>, ServiceError> {
        self.client_authority_mut().observe_service_time(now)?;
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

        let fingerprint = fingerprint(&command)?;
        let operation_key = operation_key(&workload, "submit", &command.idempotency_key);
        self.client_authority()
            .operation_matches(&operation_key, &fingerprint)?;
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
        store_view(
            self,
            StoreViewContext {
                workload: &workload,
                operation_kind: "submit",
                idempotency_key: &command.idempotency_key,
                created_at_unix_seconds: command.created_at_unix_seconds,
                now,
                operation_id: operation_key,
                fingerprint,
            },
            result,
        )
    }

    pub(crate) fn resolve_consumer_operation(
        &self,
        presented_token: &str,
        operation_id: &str,
        required_scope: &str,
        now: u64,
    ) -> Result<Option<ratahq_store::OperationKey>, ServiceError> {
        let workload = self.authorize(presented_token, required_scope, now)?;
        Ok(self.client_authority().operation_key_by_id(
            operation_id,
            &workload.client_id,
            &workload.application_id,
            &workload.tenant_id,
        )?)
    }

    fn authorize(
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

struct StoreViewContext<'a> {
    workload: &'a AuthorizedWorkload,
    operation_kind: &'a str,
    idempotency_key: &'a str,
    created_at_unix_seconds: u64,
    now: u64,
    operation_id: String,
    fingerprint: String,
}

fn store_view<T: Serialize + DeserializeOwned>(
    service: &mut RataHqService,
    context: StoreViewContext<'_>,
    result: T,
) -> Result<OperationView<T>, ServiceError> {
    let StoreViewContext {
        workload,
        operation_kind,
        idempotency_key,
        created_at_unix_seconds,
        now,
        operation_id: key,
        fingerprint,
    } = context;
    let bytes = encode(&result)?;
    let result_sha256 = format!("sha256:{:x}", Sha256::digest(&bytes));
    let prune_before_unix_seconds =
        service
            .client_authority_mut()
            .prepare_operation(OperationPreparation {
                operation_id: key.clone(),
                client_id: workload.client_id.clone(),
                application_id: workload.application_id.clone(),
                tenant_id: workload.tenant_id.clone(),
                operation_kind: operation_kind.to_owned(),
                idempotency_key: idempotency_key.to_owned(),
                fingerprint: fingerprint.clone(),
                result_sha256,
                created_at_unix_seconds,
                now,
            })?;
    service.stage_pending_operation(crate::service::PendingOperation {
        record: ratahq_store::OperationRecord {
            key: ratahq_store::OperationKey {
                client_id: workload.client_id.clone(),
                application_id: workload.application_id.clone(),
                tenant_id: workload.tenant_id.clone(),
                api_major: "1".to_owned(),
                operation_kind: operation_kind.to_owned(),
                idempotency_key: idempotency_key.to_owned(),
            },
            operation_id: key,
            semantic_fingerprint_sha256: fingerprint,
            created_at_unix_seconds,
            result_bytes: bytes.clone(),
        },
        prune_before_unix_seconds,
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
