use std::collections::{BTreeMap, BTreeSet};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::VerifyingKey;
use serde::{Deserialize, Serialize};

use super::{
    AffectedHistoryScope, ApplicationActivationDecision, ConsumerOperationResult, MANAGEMENT_SCOPE,
    OperationHistoryDescriptor, OperationView, PreparedConsumerOperation, SUBMISSION_SCOPE,
    onboarding::ApplicationRegistrationParts,
    operation::{
        ConsumerOperationIntent, check_command, consumer_refusal, engine_refusal, fingerprint,
        store_view,
    },
};
use crate::{
    client_auth::{
        MAX_PENDING_REGISTRATION_REQUESTS, MAX_REGISTRATION_APPLICATION_ID_BYTES,
        MAX_REGISTRATION_CONTACT_BYTES, MAX_REGISTRATION_REASON_BYTES, MAX_REGISTRATION_SUBJECTS,
        PENDING_REGISTRATION_REQUEST_TTL_SECONDS, RegisteredWorkloadClient,
        StoredRegistrationDecision, StoredRegistrationRequest, WorkloadGrant,
    },
    error::ServiceError,
    service::{RataHqService, ReadCore},
};
use ratahq_engine::{
    AdmissionPolicySet, AuthorityGroup, AuthorityGroupId, AuthorityPolicy, ControllerId,
    EvidenceEpochId, FirstPartyControlRoster, IssuerId, OperatorPrincipal, PolicyScopeId,
    SubjectId,
};
use ratahq_tenancy::{
    domain::{
        ApplicationId, ApplicationLifecycleState, ApprovalReference, ConsequenceClass,
        CredentialReference, Environment, IntegrationCapabilityId, OperatorReference, QuotaClass,
        QuotaProfileId, TenantId, TransitionReason,
    },
    lifecycle::RecordedApprovals,
    record::{
        ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire, QuotaProfile, QuotaProfileWire,
    },
};

/// Grant purpose carried by approval-created clients. Mirrors the deployment's own approved
/// packages, whose consumer grants share this purpose.
const CONSUMER_TRUST_PURPOSE: &str = "consumer-trust";
/// Credential lifetime granted to approval-created clients. Mirrors the one-year application
/// credential expiry the deployment's own approved packages carry.
const REGISTRATION_CREDENTIAL_TTL_SECONDS: u64 = 365 * 24 * 60 * 60;
/// Delay between application registration and activation review, mirroring the approved
/// packages' registration-to-activation gap.
const REGISTRATION_ACTIVATION_DELAY_SECONDS: u64 = 10;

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

impl RataHqService {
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
            .core
            .client_authority()
            .application_registered(&command.application_id)
        {
            return consumer_refusal(
                "application-already-registered",
                "application identifier is already registered",
            );
        }
        if self
            .core
            .client_authority()
            .pending_registration_request_for_application(&command.application_id)
        {
            return consumer_refusal(
                "registration-request-pending",
                "application identifier already has a pending request",
            );
        }
        if self
            .core
            .client_authority()
            .pending_registration_request_count()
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
            retention_deadline_unix_seconds: now
                .saturating_add(self.core.history_retention_seconds()),
            provenance: "atomic-operation".to_owned(),
            coverage_revision: 0,
            decision: None,
        };
        let view = store_view(self, intent, command.created_at_unix_seconds, now, result)?;
        self.stage_registration_archive(archive)?;
        Ok(view)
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
            .core
            .registration_request_for_tenant(&command.request_id, &intent.workload.tenant_id, now)?
            .cloned()
            .ok_or_else(ReadCore::registration_request_not_found)?;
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
                .core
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
            retention_deadline_unix_seconds: now
                .saturating_add(self.core.history_retention_seconds()),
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
            .core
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
        if self
            .core
            .client_authority()
            .registration(&client_id)
            .is_some()
        {
            return consumer_refusal(
                "client_registration_conflict",
                "derived client identifier is already registered",
            );
        }
        // Approving past replay/token capacity would seal a state the next boot refuses.
        let eligible = self.core.client_authority().eligible_client_count();
        if self
            .core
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
            .core
            .client_authority()
            .registration(&manager.client_id)
            .cloned()
            .ok_or_else(|| ServiceError::StartRefused {
                detail: "approving manager registration is missing".to_owned(),
            })?;
        let manager_grant = self
            .core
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
                .core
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
                self.core
                    .client_authority()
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
            retention_deadline_unix_seconds: now
                .saturating_add(self.core.history_retention_seconds()),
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
}

impl ReadCore {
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
    // Approval derives `client-{application_id}`; the adjudicator client namespace is reserved.
    if crate::client_auth::reserved_for_adjudicator(application_id) {
        return consumer_refusal(
            "registration-request-invalid",
            "application identifier uses the reserved adjudicator namespace",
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

/// Registration retries may receive a fresh transport wrapper timestamp after a lost response.
/// Rebuild the typed command and run the exact same serializer used for the original fingerprint;
/// serializing through `serde_json::Value` would reorder object keys and reject every otherwise
/// identical retry.
pub(super) fn registration_filing_fingerprint_with_created_at(
    command: &RegistrationFilingCommand,
    created_at_unix_seconds: u64,
) -> Result<String, ServiceError> {
    let mut candidate = command.clone();
    candidate.created_at_unix_seconds = created_at_unix_seconds;
    fingerprint(&candidate)
}

pub(super) fn registration_decision_fingerprint_with_created_at(
    command: &RegistrationDecisionCommand,
    created_at_unix_seconds: u64,
) -> Result<String, ServiceError> {
    let mut candidate = command.clone();
    candidate.created_at_unix_seconds = created_at_unix_seconds;
    fingerprint(&candidate)
}
