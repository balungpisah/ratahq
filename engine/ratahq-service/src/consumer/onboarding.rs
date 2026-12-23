use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{
    ADJUDICATION_SCOPE, AffectedHistoryScope, ConsumerOperationResult, MANAGEMENT_SCOPE,
    OperationHistoryDescriptor, OperationView, PreparedConsumerOperation,
    operation::{
        ConsumerOperationIntent, check_command, consumer_refusal, decode, encode, fingerprint,
        store_view,
    },
};
use crate::{
    client_auth::{LifecycleExpectation, RegisteredWorkloadClient, RetentionPolicy, WorkloadGrant},
    error::ServiceError,
    service::{RataHqService, ReadCore},
};
use ratahq_tenancy::{
    domain::{
        ApplicationId, ApplicationLifecycleState, AttemptId, CredentialReference, RegistryRole,
        TransitionReason, UnixSeconds,
    },
    lifecycle::RecordedApprovals,
    record::{ApplicationRecord, ApplicationRecordWire, TenantRecordWire},
    registry::{RegisterApplication, TransitionApplication},
};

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

/// Process-local startup configuration for the separately accountable identity adjudicator.
///
/// It is installed after the management authority and, like it, is never an HTTP request. The
/// grant must carry exactly the `identity-adjudication` scope. The registration resolves
/// through an already-serving registry application (the development bootstrap reuses the
/// management application's credential reference); it holds no contribution ledger.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InitialAdjudicationAuthority {
    pub registration: RegisteredWorkloadClient,
    pub grant: WorkloadGrant,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ApprovedConsumerPackage {
    pub tenant_template: TenantRecordWire,
    pub application_template: ApplicationRecordWire,
    pub registration: RegisteredWorkloadClient,
    pub grant: WorkloadGrant,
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
struct OnboardingAuthority {
    tenant_template: TenantRecordWire,
    application_template: ApplicationRecordWire,
    registration: RegisteredWorkloadClient,
    grant: WorkloadGrant,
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
        && package.application_registration_at < package.activation.effective_at
        && package.application_credential_expires_at
            > package.activation.effective_at.saturating_add(1)
        && !package
            .grant
            .scopes
            .iter()
            .any(|scope| scope == ADJUDICATION_SCOPE)
        && ratahq_tenancy::record::TenantRecord::new(package.tenant_template.clone()).is_ok()
        && ratahq_tenancy::record::ApplicationRecord::new(package.application_template.clone())
            .is_ok()
        && crate::client_auth::ClientAuthAuthority::validate_registration_grant(
            &package.registration,
            &package.grant,
        )
        .is_ok();
    valid.then(|| super::OnboardingPackageSummary {
        client_id: package.registration.client_id,
        tenant_id,
        tenant_bytes: serde_json::to_vec(&package.tenant_template).unwrap_or_default(),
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

/// Suspension refuses every client and token of the application, whenever they were issued,
/// until it is reactivated. Both keep its credentials, keys, epochs and expiry times.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ApplicationLifecycleAction {
    Suspend,
    Reactivate,
}

impl ApplicationLifecycleAction {
    fn edge(self) -> (ApplicationLifecycleState, ApplicationLifecycleState) {
        match self {
            Self::Suspend => (
                ApplicationLifecycleState::Active,
                ApplicationLifecycleState::Suspended,
            ),
            Self::Reactivate => (
                ApplicationLifecycleState::Suspended,
                ApplicationLifecycleState::Active,
            ),
        }
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationLifecycleCommand {
    pub idempotency_key: String,
    pub created_at_unix_seconds: u64,
    pub application_id: String,
    pub action: ApplicationLifecycleAction,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationLifecycleResult {
    pub operation_id: String,
    pub application_id: String,
    pub tenant_id: String,
    pub state: ApplicationLifecycleState,
}

impl ConsumerOperationResult for ApplicationLifecycleResult {
    const OPERATION_KIND: &'static str = "application-lifecycle";

    fn history_descriptor(&self) -> OperationHistoryDescriptor {
        OperationHistoryDescriptor {
            kind: if self.state == ApplicationLifecycleState::Suspended {
                ratahq_store::BusinessEventKind::ApplicationSuspended
            } else {
                ratahq_store::BusinessEventKind::ApplicationReactivated
            },
            target_id: Some(self.application_id.clone()),
            target_secondary_id: None,
            state: "committed",
            epoch: None,
            affected_scope: AffectedHistoryScope::RegisteredApplication {
                application_id: self.application_id.clone(),
                tenant_id: self.tenant_id.clone(),
            },
        }
    }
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
    pub application_state: ApplicationLifecycleState,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ClientInventoryView {
    pub clients: Vec<ClientInventoryRow>,
}

/// The complete install set for one approved application, whether its approval came from
/// a startup package or an operator's registration decision.
pub(super) struct ApplicationRegistrationParts {
    pub(super) application_wire: ApplicationRecordWire,
    pub(super) credential: CredentialReference,
    pub(super) credential_expires_at: u64,
    pub(super) registration_at: u64,
    pub(super) activation: ApplicationActivationDecision,
    pub(super) registration: RegisteredWorkloadClient,
    pub(super) grant: WorkloadGrant,
}

pub(super) struct RegisteredApplicationIds {
    pub(super) client_id: String,
    pub(super) workload_id: String,
    application_id: String,
    pub(super) tenant_id: String,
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
        // Management never implies identity adjudication, and no onboarding package may
        // carry it: the adjudicator is a separately installed principal.
        if initial
            .grant
            .scopes
            .iter()
            .chain(
                initial
                    .approved_packages
                    .iter()
                    .flat_map(|package| package.grant.scopes.iter()),
            )
            .any(|scope| scope == ADJUDICATION_SCOPE)
            || initial.approved_packages.iter().any(|package| {
                crate::client_auth::reserved_for_adjudicator(&package.registration.client_id)
            })
            || crate::client_auth::reserved_for_adjudicator(&initial.registration.client_id)
        {
            return consumer_refusal(
                "identity-authority-insufficient",
                "management and onboarding grants must not carry identity adjudication or \
                 use the reserved adjudicator client namespace",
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
        match self
            .core
            .registry()
            .lifecycle_state(&management_application)
        {
            Some(ApplicationLifecycleState::Proposed) => {
                self.registry_consumer_transition(
                    ratahq_tenancy::registry::TransitionApplication {
                        application: management_application.clone(),
                        to: ApplicationLifecycleState::InReview,
                        reason: initial.management_activation.reason.clone(),
                        approvals: RecordedApprovals::none(),
                        actor_role: RegistryRole::TenantApplicationAdministrator,
                        now: UnixSeconds(initial.management_activation.effective_at),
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

    /// Reconcile the startup configuration's identity adjudicators with sealed authority: the
    /// adjudicators' only lifecycle. Startup work only, run after the management authority.
    ///
    /// An installed adjudicator absent from `configured` is disabled. Each configured one is
    /// installed, kept (identical configuration), renewed (later expiry, same key) or rotated
    /// (a different key at a strictly higher `key_epoch`, which also re-enables a disabled
    /// one). Every other change refuses, so startup fails closed. Client ids must be distinct
    /// and keys pairwise distinct and distinct from every other client.
    pub fn reconcile_adjudication_authorities(
        &mut self,
        configured: Vec<InitialAdjudicationAuthority>,
    ) -> Result<(), ServiceError> {
        for initial in &configured {
            if initial.grant.scopes != [ADJUDICATION_SCOPE] {
                return consumer_refusal(
                    "identity-authority-insufficient",
                    "the adjudicator grant must carry exactly the identity adjudication scope",
                );
            }
            if initial.registration.application_id != initial.grant.application_id
                || initial.registration.tenant_id != initial.grant.tenant_id
            {
                return consumer_refusal(
                    "management-authority-incoherent",
                    "startup adjudication authority coordinates disagree",
                );
            }
        }
        if configured.is_empty() && !self.has_installed_adjudicator() {
            return Ok(());
        }
        self.client_authority_mut().reconcile_adjudicators(
            configured
                .into_iter()
                .map(|initial| (initial.registration, initial.grant))
                .collect(),
        )?;
        Ok(())
    }

    /// Whether [`Self::reconcile_adjudication_authorities`] would change sealed authority or
    /// refuse. Startup commits the reconcile only then, so an unchanged set (or already
    /// disabled adjudicators with no configuration) publishes no new durable revision. The
    /// probe runs the real reconcile on a detached copy and compares; it never mutates live
    /// state.
    pub fn adjudication_reconcile_needed_for(
        &self,
        configured: &[InitialAdjudicationAuthority],
    ) -> bool {
        if configured.is_empty() && !self.has_installed_adjudicator() {
            return false;
        }
        let current = self.core.client_authority();
        let mut probe = current.clone();
        match probe.reconcile_adjudicators(
            configured
                .iter()
                .map(|initial| (initial.registration.clone(), initial.grant.clone()))
                .collect(),
        ) {
            Ok(()) => probe != *current,
            Err(_) => true,
        }
    }

    /// True when sealed authority holds an installed adjudicator (enabled or not), so a
    /// startup without one in its configuration must reconcile to disable it.
    pub fn has_installed_adjudicator(&self) -> bool {
        self.core
            .client_authority()
            .adjudication_clients()
            .next()
            .is_some()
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
            .core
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
        match self.core.registry().tenant(tenant_record.tenant()) {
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

    /// Register one approved application, client and grant: the shared tail of
    /// package onboarding and registration approval. The caller proves approval (a startup
    /// package or an operator decision recorded under the same staged command); this function
    /// proves structural coherence and installs the records.
    pub(super) fn register_consumer_application(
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
        })?;
        self.registry_consumer_transition(TransitionApplication {
            application: application_id.clone(),
            to: ApplicationLifecycleState::Active,
            reason: parts.activation.reason,
            approvals: parts.activation.approvals,
            actor_role: RegistryRole::TenantApplicationAdministrator,
            now: UnixSeconds(active_at),
        })?;
        let ids = RegisteredApplicationIds {
            client_id: parts.registration.client_id.clone(),
            workload_id: parts.registration.workload_id.clone(),
            application_id: application_id.to_string(),
            tenant_id: parts.registration.tenant_id.clone(),
        };
        self.client_authority_mut()
            .register(parts.registration, parts.grant)?;
        Ok(ids)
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

    pub(crate) fn manage_application_lifecycle(
        &mut self,
        prepared: PreparedConsumerOperation<ApplicationLifecycleCommand>,
        now: u64,
    ) -> Result<OperationView<ApplicationLifecycleResult>, ServiceError> {
        let PreparedConsumerOperation {
            command, intent, ..
        } = prepared;
        self.client_authority_mut().observe_service_time(now)?;
        let application = ApplicationId::new(command.application_id.clone())?;
        let (from, to) = command.action.edge();
        let registry = self.core.registry();
        if registry.lifecycle_state(&application) != Some(from) {
            return consumer_refusal(
                "application-lifecycle-conflict",
                "the application is not in the state this action starts from",
            );
        }
        // Transitions of one application are strictly ordered in time.
        let effective_at = registry
            .last_transition_at(&application)
            .map_or(now, |last| now.max(last.0.saturating_add(1)));
        self.registry_consumer_transition(TransitionApplication {
            application,
            to,
            reason: TransitionReason::new(match command.action {
                ApplicationLifecycleAction::Suspend => "management-suspended",
                ApplicationLifecycleAction::Reactivate => "management-reactivated",
            })?,
            approvals: RecordedApprovals::none(),
            actor_role: RegistryRole::TenantApplicationAdministrator,
            now: UnixSeconds(effective_at),
        })?;
        let result = ApplicationLifecycleResult {
            operation_id: intent.operation_id.clone(),
            application_id: command.application_id.clone(),
            tenant_id: intent.workload.tenant_id.clone(),
            state: to,
        };
        store_view(self, intent, command.created_at_unix_seconds, now, result)
    }
}

impl ReadCore {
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
        // Rotating the adjudicator's key would hand its authority to the manager; management
        // has no lifecycle authority over the separately accountable adjudicator.
        if self
            .client_authority()
            .is_adjudication_client(&command.client_id)
        {
            return consumer_refusal(
                "identity-authority-insufficient",
                "management cannot change the identity adjudicator's authority",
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

    pub(crate) fn prepare_application_lifecycle(
        &self,
        presented_token: &str,
        command: ApplicationLifecycleCommand,
        now: u64,
    ) -> Result<PreparedConsumerOperation<ApplicationLifecycleCommand>, ServiceError> {
        check_command(&command.idempotency_key, &command)?;
        crate::client_auth::validate_consumer_identifier(&command.application_id)?;
        let manager = self.authorize(presented_token, MANAGEMENT_SCOPE, now)?;
        let authority = self.client_authority();
        let clients: Vec<&RegisteredWorkloadClient> = authority
            .registered_clients()
            .filter(|client| {
                client.application_id == command.application_id
                    && client.tenant_id == manager.tenant_id
            })
            .collect();
        if clients.is_empty() {
            return Err(crate::client_auth::ClientAuthError::ContextMismatch.into());
        }
        // The service does not start without a serving management application.
        if clients.iter().any(|client| {
            authority
                .grant(&client.client_id)
                .is_some_and(|grant| grant.scopes.iter().any(|scope| scope == MANAGEMENT_SCOPE))
        }) {
            return consumer_refusal(
                "client-lifecycle-self-refused",
                "an application that holds management authority cannot be suspended",
            );
        }
        if clients
            .iter()
            .any(|client| authority.is_adjudication_client(&client.client_id))
        {
            return consumer_refusal(
                "identity-authority-insufficient",
                "management cannot change the identity adjudicator's authority",
            );
        }
        let intent = ConsumerOperationIntent::new(
            manager,
            ApplicationLifecycleResult::OPERATION_KIND,
            &command.idempotency_key,
            fingerprint(&command)?,
        );
        Ok(PreparedConsumerOperation {
            command,
            intent,
            replay_fingerprint: None,
        })
    }
}
