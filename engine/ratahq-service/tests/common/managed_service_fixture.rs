//! A persisted service with genesis and a real management client, for integration tests that
//! need the restart path (`PersistedService::start`) rather than a component codec.
//! Built from the `authority_dual_write.rs` fixture.

#![allow(clippy::unwrap_used, dead_code)]

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::Signer;
use std::collections::{BTreeMap, BTreeSet};

use ratahq_engine::OperatorPrincipal;
use ratahq_identity::domain::HandleDerivationKey;
use ratahq_service::{
    ApplicationActivationDecision, ApprovedConsumerPackage, InitialManagementAuthority,
    LocalGenesisApproval, PersistedService, ServiceConfig, ServiceError,
    client_auth::{
        CLIENT_ASSERTION_TYPE, ClientAssertionRequest, RegisteredWorkloadClient, RetentionPolicy,
        TokenEntropy, WorkloadGrant,
    },
    custody::CustodyMaterial,
    service::InstanceId,
};
use ratahq_store::Store;
use ratahq_tenancy::{
    GenesisDeploymentId, GenesisIdentity, GenesisRegistryPlan,
    domain::{
        ApplicationId, ApplicationLifecycleState, ApprovalReference, AssuranceTierId, AttemptId,
        ConsequenceClass, CredentialReference, Environment, IntegrationCapabilityId,
        OperatorReference, PolicyVersion, ResidencyProfileId, TenantId, TenantKind,
        TransitionReason, UnixSeconds,
    },
    record::{
        ApplicationRecord, ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire,
        TenantRecord, TenantRecordWire,
    },
};

pub const OPERATOR: &str = "operator-managed-service";
pub const TENANT: &str = "tenant-managed-service";
pub const APPLICATION: &str = "application-managed-service";
pub const CREDENTIAL: &str = "credential-managed-service";
pub const ATTEMPT: &str = "attempt-managed-service";
pub const NOW: u64 = 2_000;
pub const AUDIENCE: &str = "https://api.ratahq.test/api/v1/token";

/// Start over `store`, publish genesis and install the management authority.
pub async fn managed<S: Store>(store: S) -> PersistedService<S> {
    let mut service = PersistedService::start(config(), store).await.unwrap();
    service
        .genesis(plan(), AttemptId::new(ATTEMPT).unwrap(), UnixSeconds(NOW))
        .await
        .unwrap();
    install_management(&mut service).await;
    service
}

pub fn display(name: &str) -> DisplayMetadata {
    DisplayMetadata::new(DisplayMetadataWire {
        display_name: name.to_owned(),
        description: String::new(),
    })
    .unwrap()
}

pub fn plan() -> GenesisRegistryPlan {
    let credential = CredentialReference::new(CREDENTIAL).unwrap();
    let tenant = TenantRecord::new(TenantRecordWire {
        tenant: TenantId::new(TENANT).unwrap(),
        kind: TenantKind::Ordinary,
        display: display("Authority-row tenant"),
        accountable_operator: OperatorReference::new("operator-authority").unwrap(),
        created_at: UnixSeconds(1_000),
    })
    .unwrap();
    let application = ApplicationRecord::new(ApplicationRecordWire {
        application: ApplicationId::new(APPLICATION).unwrap(),
        owning_tenant: TenantId::new(TENANT).unwrap(),
        environment: Environment::Production,
        display: display("Authority-row application"),
        verified_operator: OperatorReference::new("operator-authority").unwrap(),
        accountable_contacts: BTreeSet::new(),
        declared_endpoints: BTreeSet::new(),
        declared_capabilities: BTreeSet::from([
            IntegrationCapabilityId::new("registry-admin").unwrap()
        ]),
        consequence_ceiling: ConsequenceClass::Ordinary,
        quota_profile: crate::common::quota_with("authority-row-quota", 100),
        residency_profile: ResidencyProfileId::new("global").unwrap(),
        assurance_tier: AssuranceTierId::new("tier-one").unwrap(),
        effective_policy_version: PolicyVersion(1),
        lifecycle_state: ApplicationLifecycleState::Proposed,
        credential_references: BTreeSet::from([credential.clone()]),
        predecessor: None,
    })
    .unwrap();
    GenesisRegistryPlan::new(
        GenesisDeploymentId::new("deployment-managed-service").unwrap(),
        GenesisIdentity::new("identity-managed-service").unwrap(),
        tenant,
        application,
        credential,
        None,
        UnixSeconds(10_000),
    )
    .unwrap()
}

pub fn config() -> ServiceConfig {
    let plan = plan();
    let attempt = AttemptId::new(ATTEMPT).unwrap();
    ServiceConfig {
        operator: OperatorPrincipal::new(OPERATOR).unwrap(),
        instance_id: InstanceId::new("instance-managed-service").unwrap(),
        local_genesis_approval: Some(LocalGenesisApproval::new(attempt, &plan).unwrap()),
        handle_key: HandleDerivationKey::new("managed-service-handle-key").unwrap(),
        custody: CustodyMaterial {
            identity_snapshot: [1; 32],
            history_cursor_secret: [4; 32],
            state_binding: [5; 32],
            registry_snapshot: [6; 32],
            evidence: ratahq_service::EvidenceCustodyMaterial::default(),
            authority_integrity: Some([0xa1; 32]),
        },
        contextual_evidence: ratahq_service::ContextualEvidenceCatalog::default(),
    }
}

pub async fn try_exchange<S: Store>(
    service: &mut PersistedService<S>,
    jti: &str,
    now: u64,
    entropy: u8,
) -> Result<String, ServiceError> {
    let header = URL_SAFE_NO_PAD.encode(br#"{"alg":"EdDSA","kid":"manager-key","typ":"JWT"}"#);
    let claims = URL_SAFE_NO_PAD.encode(
        serde_json::to_vec(&serde_json::json!({
            "iss":"manager", "sub":"manager", "aud": AUDIENCE, "iat":now, "exp":now+120,
            "jti":jti
        }))
        .unwrap(),
    );
    let input = format!("{header}.{claims}");
    let signature = crate::common::signing_key(11).sign(input.as_bytes());
    let assertion = format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()));
    service
        .commit(|owner| {
            owner.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: "manager",
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &assertion,
                },
                TokenEntropy::from_csprng([entropy; 32]).unwrap(),
                now,
            )
        })
        .await
        .map(|outcome| outcome.access_token)
}

pub async fn install_management<S: Store>(service: &mut PersistedService<S>) {
    use ratahq_engine::{
        AdmissionPolicySet, AuthorityGroup, AuthorityGroupId, AuthorityPolicy, ControllerId,
        EvidenceEpochId, FirstPartyControlRoster, IssuerId, PolicyScopeId, SubjectId,
    };
    use ratahq_tenancy::lifecycle::RecordedApprovals;
    let registration = |client: &str, app: &str, credential: &str, seed| RegisteredWorkloadClient {
        client_id: client.to_owned(),
        token_endpoint_audience: AUDIENCE.to_owned(),
        key_id: format!("{client}-key"),
        verifying_key: crate::common::signing_key(seed).verifying_key().to_bytes(),
        enabled: true,
        client_epoch: 1,
        key_epoch: 1,
        workload_id: format!("{client}-workload"),
        application_id: app.to_owned(),
        tenant_id: TENANT.to_owned(),
        environment: "production".to_owned(),
        credential_reference: credential.to_owned(),
    };
    let grant = |client: &str, app: &str, scope: &str| WorkloadGrant {
        client_id: client.to_owned(),
        workload_id: format!("{client}-workload"),
        application_id: app.to_owned(),
        tenant_id: TENANT.to_owned(),
        environment: "production".to_owned(),
        audience: "ratahq-consumer-api".to_owned(),
        purpose: if scope == "management-onboard" {
            "consumer-management"
        } else {
            "trust-computation"
        }
        .to_owned(),
        scopes: vec![scope.to_owned()],
        mandate_epoch: 1,
        grant_epoch: 1,
        policy_root_epoch: 1,
        expires_at: NOW + 3_600,
    };
    let activation = |at| ApplicationActivationDecision {
        approvals: RecordedApprovals::new([
            ApprovalReference::new("one").unwrap(),
            ApprovalReference::new("two").unwrap(),
        ])
        .unwrap(),
        reason: TransitionReason::new("reviewed").unwrap(),
        effective_at: at,
    };
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let subject = SubjectId::new("alice").unwrap();
    let issuer = IssuerId::new("issuer").unwrap();
    let group = AuthorityGroupId::new("group").unwrap();
    let policy = AuthorityPolicy::new(
        operator.clone(),
        subject.clone(),
        EvidenceEpochId::new("e").unwrap(),
        PolicyScopeId::new("p").unwrap(),
        BTreeMap::from([(
            group,
            AuthorityGroup {
                members: BTreeMap::from([(
                    issuer,
                    hex::encode(crate::common::signing_key(31).verifying_key().to_bytes()),
                )]),
            },
        )]),
        1,
    )
    .unwrap();
    let mut application: ApplicationRecordWire =
        serde_json::from_value(serde_json::to_value(plan().application()).unwrap()).unwrap();
    application.application = ApplicationId::new("application-consumer").unwrap();
    application.credential_references =
        BTreeSet::from([CredentialReference::new("credential-consumer").unwrap()]);
    let initial = InitialManagementAuthority {
        registration: registration("manager", APPLICATION, CREDENTIAL, 11),
        grant: grant("manager", APPLICATION, "management-onboard"),
        approved_packages: vec![ApprovedConsumerPackage {
            tenant_template: serde_json::from_value(serde_json::to_value(plan().tenant()).unwrap())
                .unwrap(),
            application_template: application,
            registration: registration(
                "consumer",
                "application-consumer",
                "credential-consumer",
                12,
            ),
            grant: grant("consumer", "application-consumer", "trust-submit"),
            roster: FirstPartyControlRoster {
                operator_principal: operator,
                entries: BTreeMap::from([(
                    subject.clone(),
                    ControllerId::new("alice-owner").unwrap(),
                )]),
            },
            admission_policies: AdmissionPolicySet::new(BTreeMap::from([(subject, policy)]))
                .unwrap(),
            activation: activation(NOW - 2),
            application_registration_at: NOW - 3,
            application_credential_expires_at: NOW + 3_600,
        }],
        management_activation: activation(NOW - 10),
        retention_policy: RetentionPolicy {
            idempotency_max_age_seconds: 600,
            idempotency_max_future_skew_seconds: 10,
            replay_horizon_seconds: 610,
            max_assertion_replays: 128,
            max_tokens: 128,
            max_live_assertions_per_client:
                ratahq_service::client_auth::DEFAULT_MAX_LIVE_ASSERTIONS_PER_CLIENT,
            max_live_tokens_per_client:
                ratahq_service::client_auth::DEFAULT_MAX_LIVE_TOKENS_PER_CLIENT,
        },
    };
    service
        .commit(|owner| owner.install_initial_management_authority(initial))
        .await
        .unwrap();
}
