#![allow(clippy::unwrap_used)]

mod common;

use std::collections::{BTreeMap, BTreeSet};

use common::{quota_with, signing_key};
use ed25519_dalek::{Signer, VerifyingKey};
use ratahq_authn::{
    AssuranceCatalog, AssuranceProfile, AssuranceProfileId, FactorClass, ProviderNamespaceId,
    ProviderRouteRegistry, StepUpBoundary,
};
use ratahq_engine::{
    AdmissionPolicySet, AnchorDesignation, AssertedControl, AuthorityGroup, AuthorityGroupId,
    AuthorityPolicy, ControlReceiptContent, ControllerId, DisplayAnnex, EvidenceEpochId,
    FirstPartyControlRoster, IssuerId, Observation, OperatorPrincipal, PolicyScopeId,
    RECEIPT_AUDIT_DIGEST_DOMAIN, Rational, ReceiptRejection, SignedControlReceipt,
    SignedReceiptDisposition, SnapshotEpoch, SubjectId,
};
use ratahq_identity::HandleDerivationKey;
use ratahq_service::{
    AffectedParties, ApplicationActivationDecision, ApprovedConsumerPackage,
    BusinessHistoryRequest, ClientLifecycleAction, ClientLifecycleCommand,
    ConsumerSubmissionCommand, ContributionClaimEnvelope, ContributionClaimState,
    ContributionClaimType, ContributionEvidenceKind, ContributionLifecycleEvent,
    ContributionLifecycleKind, ContributionOrigin, ContributionPeriod, ContributionPurpose,
    ContributionSensitivity, InitialManagementAuthority, LocalGenesisApproval,
    ManagementOnboardingCommand, OwnerPresentedProjectionRequest, PersistedService,
    RegistrationDecision, RegistrationDecisionCommand, RegistrationFilingCommand, RetentionPolicy,
    ServiceConfig, ServiceError, SnapshotInput, SubmitLifecycleEventCommand,
    SubmitTypedClaimCommand, TestimonyVantage, TypedContributionClaim,
    client_auth::{
        CLIENT_ASSERTION_TYPE, ClientAssertionRequest, ClientAuthError, RegisteredWorkloadClient,
        TokenEntropy, WorkloadGrant,
    },
    custody::CustodyMaterial,
    service::InstanceId,
};
use ratahq_store::{
    BusinessEventKind, ContributionRecordKind, InMemoryStore, ServiceOperationWrite, Store,
};
use ratahq_tenancy::{
    GenesisDeploymentId, GenesisIdentity, GenesisRegistryPlan,
    domain::{
        ApplicationId, ApplicationLifecycleState, ApprovalReference, AssuranceTierId, AttemptId,
        ConsequenceClass, CredentialReference, Environment, IntegrationCapabilityId,
        OperatorReference, PolicyVersion, ResidencyProfileId, TenantId, TenantKind,
        TransitionReason, UnixSeconds,
    },
    lifecycle::RecordedApprovals,
    record::{
        ApplicationRecord, ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire,
        QuotaProfile, TenantRecord, TenantRecordWire,
    },
};
use sha2::{Digest, Sha256};

const NOW: u64 = 1_800_000_000;
const OPERATOR: &str = "operator-consumer-path";
const TENANT: &str = "tenant-management";
const MANAGEMENT_APPLICATION: &str = "application-management";
const MANAGEMENT_CLIENT: &str = "client-management";
const CONSUMER_CLIENT: &str = "client-consumer";
const CONSUMER_APPLICATION: &str = "application-consumer";

fn quota() -> QuotaProfile {
    quota_with("quota-consumer-v1", 100)
}

fn application_wire(application: &str, tenant: &str, credential: &str) -> ApplicationRecordWire {
    ApplicationRecordWire {
        application: ApplicationId::new(application).unwrap(),
        owning_tenant: TenantId::new(tenant).unwrap(),
        environment: Environment::Production,
        display: DisplayMetadata::new(DisplayMetadataWire {
            display_name: "Consumer application".to_owned(),
            description: String::new(),
        })
        .unwrap(),
        verified_operator: OperatorReference::new("operator-custodian").unwrap(),
        accountable_contacts: BTreeSet::new(),
        declared_endpoints: BTreeSet::new(),
        declared_capabilities: BTreeSet::from([
            IntegrationCapabilityId::new("trust-submit").unwrap()
        ]),
        consequence_ceiling: ConsequenceClass::Ordinary,
        quota_profile: quota(),
        residency_profile: ResidencyProfileId::new("global").unwrap(),
        assurance_tier: AssuranceTierId::new("tier-one").unwrap(),
        effective_policy_version: PolicyVersion(1),
        lifecycle_state: ApplicationLifecycleState::Proposed,
        credential_references: BTreeSet::from([CredentialReference::new(credential).unwrap()]),
        predecessor: None,
    }
}

fn tenant_wire(tenant: &str) -> TenantRecordWire {
    TenantRecordWire {
        tenant: TenantId::new(tenant).unwrap(),
        kind: TenantKind::Ordinary,
        display: DisplayMetadata::new(DisplayMetadataWire {
            display_name: "Management tenant".to_owned(),
            description: String::new(),
        })
        .unwrap(),
        accountable_operator: OperatorReference::new("operator-custodian").unwrap(),
        created_at: UnixSeconds(1_000),
    }
}

fn plan() -> GenesisRegistryPlan {
    plan_expiring(NOW + 10_000)
}

fn plan_expiring(management_credential_expires_at: u64) -> GenesisRegistryPlan {
    let credential = CredentialReference::new("credential-management-v1").unwrap();
    let tenant = TenantRecord::new(tenant_wire(TENANT)).unwrap();
    let application = ApplicationRecord::new(application_wire(
        MANAGEMENT_APPLICATION,
        TENANT,
        credential.as_str(),
    ))
    .unwrap();
    GenesisRegistryPlan::new(
        GenesisDeploymentId::new("deployment-consumer-path").unwrap(),
        GenesisIdentity::new("identity-consumer-path").unwrap(),
        tenant,
        application,
        credential,
        None,
        UnixSeconds(management_credential_expires_at),
    )
    .unwrap()
}

fn config() -> ServiceConfig {
    let profile = AssuranceProfileId::new("assurance.passkey.v1").unwrap();
    ServiceConfig {
        operator: OperatorPrincipal::new(OPERATOR).unwrap(),
        instance_id: InstanceId::new("instance-consumer-path").unwrap(),
        control_scope: (
            ratahq_authz::TenantId::new("tenant-control").unwrap(),
            ratahq_authz::ApplicationId::new("application-control").unwrap(),
        ),
        local_genesis_approval: Some(
            LocalGenesisApproval::new(AttemptId::new("attempt-consumer-path").unwrap(), &plan())
                .unwrap(),
        ),
        handle_key: HandleDerivationKey::new("consumer-path-handle-key").unwrap(),
        custody: CustodyMaterial {
            identity_snapshot: [1; 32],
            authn_snapshot: [2; 32],
            authz_snapshot: [3; 32],
            session_signing: [4; 32],
            directory_snapshot: [5; 32],
            registry_snapshot: [6; 32],
            session_signing_key_id: "session-key.v1".to_owned(),
        },
        assurance_catalog: AssuranceCatalog::new(
            BTreeMap::from([(
                profile.clone(),
                AssuranceProfile {
                    profile: profile.clone(),
                    factor_class: FactorClass::Passkey,
                    permitted_provider_namespaces: BTreeSet::from([ProviderNamespaceId::new(
                        "namespace.first-party",
                    )
                    .unwrap()]),
                    requires_user_verification: true,
                    absolute_session_lifetime_seconds: 3_600,
                    idle_session_lifetime_seconds: 900,
                    rank: 10,
                    step_up_boundaries: BTreeSet::from([StepUpBoundary::Export]),
                },
            )]),
            profile,
        )
        .unwrap(),
        max_authentication_fact_age_seconds: 300,
        provider_routes: ProviderRouteRegistry::default(),
    }
}

fn roster() -> FirstPartyControlRoster {
    FirstPartyControlRoster {
        operator_principal: OperatorPrincipal::new(OPERATOR).unwrap(),
        entries: BTreeMap::from([
            (
                SubjectId::new("alice").unwrap(),
                ControllerId::new("alice-owner").unwrap(),
            ),
            (
                SubjectId::new("bob").unwrap(),
                ControllerId::new("bob-owner").unwrap(),
            ),
        ]),
    }
}

fn admission_policies() -> AdmissionPolicySet {
    let issuer_key = signing_key(31).verifying_key();
    let issuer = IssuerId::new("issuer-control").unwrap();
    let group = AuthorityGroupId::new("authority-one").unwrap();
    let policies = ["alice", "bob"]
        .into_iter()
        .map(|subject| {
            let subject = SubjectId::new(subject).unwrap();
            let policy = AuthorityPolicy::new(
                OperatorPrincipal::new(OPERATOR).unwrap(),
                subject.clone(),
                EvidenceEpochId::new("evidence-v1").unwrap(),
                PolicyScopeId::new("policy-v1").unwrap(),
                BTreeMap::from([(
                    group.clone(),
                    AuthorityGroup {
                        members: BTreeMap::from([(
                            issuer.clone(),
                            issuer_key
                                .as_bytes()
                                .iter()
                                .map(|byte| format!("{byte:02x}"))
                                .collect(),
                        )]),
                    },
                )]),
                1,
            )
            .unwrap();
            (subject, policy)
        })
        .collect();
    AdmissionPolicySet::new(policies).unwrap()
}

fn initial_authority() -> InitialManagementAuthority {
    InitialManagementAuthority {
        registration: RegisteredWorkloadClient {
            client_id: MANAGEMENT_CLIENT.to_owned(),
            token_endpoint_audience: "https://api.ratahq.test/v1/token".to_owned(),
            key_id: "management-key".to_owned(),
            verifying_key: signing_key(11).verifying_key().to_bytes(),
            enabled: true,
            client_epoch: 1,
            key_epoch: 1,
            workload_id: "workload-management".to_owned(),
            application_id: MANAGEMENT_APPLICATION.to_owned(),
            tenant_id: TENANT.to_owned(),
            environment: "production".to_owned(),
            credential_reference: "credential-management-v1".to_owned(),
        },
        grant: WorkloadGrant {
            client_id: MANAGEMENT_CLIENT.to_owned(),
            workload_id: "workload-management".to_owned(),
            application_id: MANAGEMENT_APPLICATION.to_owned(),
            tenant_id: TENANT.to_owned(),
            environment: "production".to_owned(),
            audience: "ratahq-consumer-api".to_owned(),
            purpose: "consumer-management".to_owned(),
            scopes: vec!["management-onboard".to_owned()],
            mandate_epoch: 1,
            grant_epoch: 1,
            policy_root_epoch: 1,
            expires_at: NOW + 3_600,
        },
        approved_packages: vec![ApprovedConsumerPackage {
            tenant_template: tenant_wire(TENANT),
            application_template: application_wire(
                CONSUMER_APPLICATION,
                TENANT,
                "credential-consumer-v1",
            ),
            registration: RegisteredWorkloadClient {
                client_id: CONSUMER_CLIENT.to_owned(),
                token_endpoint_audience: "https://api.ratahq.test/v1/token".to_owned(),
                key_id: "consumer-key".to_owned(),
                verifying_key: signing_key(12).verifying_key().to_bytes(),
                enabled: true,
                client_epoch: 1,
                key_epoch: 1,
                workload_id: "workload-consumer".to_owned(),
                application_id: CONSUMER_APPLICATION.to_owned(),
                tenant_id: TENANT.to_owned(),
                environment: "production".to_owned(),
                credential_reference: "credential-consumer-v1".to_owned(),
            },
            grant: WorkloadGrant {
                client_id: CONSUMER_CLIENT.to_owned(),
                workload_id: "workload-consumer".to_owned(),
                application_id: CONSUMER_APPLICATION.to_owned(),
                tenant_id: TENANT.to_owned(),
                environment: "production".to_owned(),
                audience: "ratahq-consumer-api".to_owned(),
                purpose: "trust-computation".to_owned(),
                scopes: vec!["trust-submit".to_owned()],
                mandate_epoch: 1,
                grant_epoch: 1,
                policy_root_epoch: 1,
                expires_at: NOW + 3_600,
            },
            roster: roster(),
            admission_policies: admission_policies(),
            activation: ApplicationActivationDecision {
                approvals: RecordedApprovals::new([
                    ApprovalReference::new("consumer-approval-one").unwrap(),
                    ApprovalReference::new("consumer-approval-two").unwrap(),
                ])
                .unwrap(),
                reason: TransitionReason::new("reviewed-consumer-onboarding").unwrap(),
                effective_at: NOW - 2,
            },
            application_registration_at: NOW - 3,
            application_credential_expires_at: NOW + 3_600,
        }],
        management_activation: ApplicationActivationDecision {
            approvals: RecordedApprovals::new([
                ApprovalReference::new("management-approval-one").unwrap(),
                ApprovalReference::new("management-approval-two").unwrap(),
            ])
            .unwrap(),
            reason: TransitionReason::new("reviewed-management-activation").unwrap(),
            effective_at: NOW - 10,
        },
        retention_policy: RetentionPolicy {
            idempotency_max_age_seconds: 600,
            idempotency_max_future_skew_seconds: 10,
            replay_horizon_seconds: 610,
            max_assertion_replays: 128,
            max_tokens: 128,
        },
    }
}

fn second_tenant_package() -> ApprovedConsumerPackage {
    let mut package = initial_authority().approved_packages.remove(0);
    package.tenant_template = tenant_wire("tenant-secondary");
    package.application_template = application_wire(
        "application-secondary",
        "tenant-secondary",
        "credential-secondary-v1",
    );
    package.registration.client_id = "client-secondary".to_owned();
    package.registration.key_id = "secondary-key".to_owned();
    package.registration.verifying_key = signing_key(16).verifying_key().to_bytes();
    package.registration.workload_id = "workload-secondary".to_owned();
    package.registration.application_id = "application-secondary".to_owned();
    package.registration.tenant_id = "tenant-secondary".to_owned();
    package.registration.credential_reference = "credential-secondary-v1".to_owned();
    package.grant.client_id = "client-secondary".to_owned();
    package.grant.workload_id = "workload-secondary".to_owned();
    package.grant.application_id = "application-secondary".to_owned();
    package.grant.tenant_id = "tenant-secondary".to_owned();
    package.activation = ApplicationActivationDecision {
        approvals: RecordedApprovals::new([
            ApprovalReference::new("secondary-approval-one").unwrap(),
            ApprovalReference::new("secondary-approval-two").unwrap(),
        ])
        .unwrap(),
        reason: TransitionReason::new("reviewed-secondary-onboarding").unwrap(),
        effective_at: NOW - 2,
    };
    package
}

async fn initialized() -> PersistedService<InMemoryStore> {
    let store = InMemoryStore::new();
    initialized_with(store, initial_authority()).await
}

async fn initialized_with(
    store: InMemoryStore,
    authority: InitialManagementAuthority,
) -> PersistedService<InMemoryStore> {
    let mut service = genesis_only(store).await;
    service
        .commit(|service| service.install_initial_management_authority(authority))
        .await
        .unwrap();
    service
}

async fn initialized_two_tenants(
    store: InMemoryStore,
    retention_policy: RetentionPolicy,
    manager_entropy: u8,
) -> PersistedService<InMemoryStore> {
    let mut authority = initial_authority();
    authority.retention_policy = retention_policy;
    authority.approved_packages.push(second_tenant_package());
    let mut service = initialized_with(store, authority).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-noisy-neighbor",
        manager_entropy,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("share-first-onboard"), NOW)
        .await
        .unwrap();
    service
        .onboard_workload(
            &manager,
            ManagementOnboardingCommand {
                idempotency_key: "share-second-onboard-01".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: "application-secondary".to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    service
}

async fn genesis_only(store: InMemoryStore) -> PersistedService<InMemoryStore> {
    let mut service = PersistedService::start(config(), store).await.unwrap();
    service
        .genesis(
            plan(),
            AttemptId::new("attempt-consumer-path").unwrap(),
            UnixSeconds(NOW),
        )
        .await
        .unwrap();
    service
}

fn jwt(client: &str, kid: &str, seed: u8, jti: &str) -> String {
    let header = format!(r#"{{"alg":"EdDSA","kid":"{kid}","typ":"JWT"}}"#);
    let claims = format!(
        r#"{{"iss":"{client}","sub":"{client}","aud":"https://api.ratahq.test/v1/token","iat":{NOW},"exp":{},"jti":"{jti}"}}"#,
        NOW + 120
    );
    let header = base64url(header.as_bytes());
    let claims = base64url(claims.as_bytes());
    let input = format!("{header}.{claims}");
    let signature = signing_key(seed).sign(input.as_bytes());
    format!("{input}.{}", base64url(&signature.to_bytes()))
}

fn base64url(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut output = String::new();
    for chunk in bytes.chunks(3) {
        let word = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        output.push(char::from(TABLE[((word >> 18) & 63) as usize]));
        output.push(char::from(TABLE[((word >> 12) & 63) as usize]));
        if chunk.len() > 1 {
            output.push(char::from(TABLE[((word >> 6) & 63) as usize]));
        }
        if chunk.len() > 2 {
            output.push(char::from(TABLE[(word & 63) as usize]));
        }
    }
    output
}

async fn token(
    service: &mut PersistedService<InMemoryStore>,
    client: &'static str,
    kid: &'static str,
    seed: u8,
    jti: &str,
    entropy: u8,
) -> String {
    let assertion = jwt(client, kid, seed, jti);
    service
        .commit(|service| {
            service.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: client,
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &assertion,
                },
                TokenEntropy::from_csprng([entropy; 32]).unwrap(),
                NOW,
            )
        })
        .await
        .unwrap()
        .access_token
}

fn onboarding(key: &str) -> ManagementOnboardingCommand {
    ManagementOnboardingCommand {
        idempotency_key: format!("test_{key:_<22}"),
        created_at_unix_seconds: NOW,
        application_id: CONSUMER_APPLICATION.to_owned(),
    }
}

async fn onboarded() -> (PersistedService<InMemoryStore>, String) {
    let mut service = initialized().await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-one",
        41,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("onboard-one"), NOW)
        .await
        .unwrap();
    let consumer = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "consumer-one",
        42,
    )
    .await;
    (service, consumer)
}

fn evidence(subject: &str) -> SignedControlReceipt {
    let content = ControlReceiptContent {
        issuer: IssuerId::new("issuer-control").unwrap(),
        subject: SubjectId::new(subject).unwrap(),
        evidence_epoch: EvidenceEpochId::new("evidence-v1").unwrap(),
        policy_scope: PolicyScopeId::new("policy-v1").unwrap(),
        asserted_control: AssertedControl::Independent,
    };
    let signature = signing_key(31).sign(&content.signing_message());
    SignedControlReceipt {
        content,
        signature_hex: signature
            .to_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
    }
}

fn signed_receipt_digest(receipt: &SignedControlReceipt) -> String {
    let asserted = match &receipt.content.asserted_control {
        AssertedControl::Independent => ("independent", ""),
        AssertedControl::CommonControl { controller } => ("common-control", controller.as_str()),
    };
    let fields = [
        RECEIPT_AUDIT_DIGEST_DOMAIN,
        receipt.content.issuer.as_str(),
        receipt.content.subject.as_str(),
        receipt.content.evidence_epoch.as_str(),
        receipt.content.policy_scope.as_str(),
        asserted.0,
        asserted.1,
        receipt.signature_hex.as_str(),
    ];
    let mut hasher = Sha256::new();
    for field in fields {
        hasher.update((field.len() as u64).to_be_bytes());
        hasher.update(field.as_bytes());
    }
    format!("sha256:{:x}", hasher.finalize())
}

fn submission(key: &str) -> ConsumerSubmissionCommand {
    ConsumerSubmissionCommand {
        idempotency_key: format!("test_{key:_<22}"),
        created_at_unix_seconds: NOW,
        expected_grant_epoch: 1,
        snapshot: SnapshotInput {
            snapshot_epoch: SnapshotEpoch::new("snapshot-v1").unwrap(),
            subjects: vec![
                SubjectId::new("alice").unwrap(),
                SubjectId::new("bob").unwrap(),
            ],
            anchors: vec![AnchorDesignation {
                subject: SubjectId::new("alice").unwrap(),
                raw_weight: Rational::new(1, 1),
            }],
            observations: vec![Observation {
                source: SubjectId::new("alice").unwrap(),
                target: SubjectId::new("bob").unwrap(),
                dependency: ratahq_engine::DependencyId::new("dependency-one").unwrap(),
                affirmative: 3,
                adverse: 1,
            }],
            display: DisplayAnnex::default(),
        },
        evidence: vec![evidence("alice"), evidence("bob")],
    }
}

#[tokio::test]
async fn management_onboards_and_consumers_cannot_widen_authority() {
    let mut service = initialized().await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-c1",
        51,
    )
    .await;
    let mut unapproved = onboarding("unapproved-app");
    unapproved.application_id = "application-unapproved".to_owned();
    assert!(matches!(
        service.onboard_workload(&manager, unapproved, NOW).await,
        Err(ServiceError::ConsumerRefused {
            code: "application-onboarding-not-approved",
            ..
        })
    ));
    let result = service
        .onboard_workload(&manager, onboarding("onboard-c1"), NOW)
        .await
        .unwrap();
    assert_eq!(result.result.application_id, CONSUMER_APPLICATION);
    assert_eq!(result.result.tenant_id, TENANT);
    assert!(
        service
            .service()
            .registry()
            .application(&ApplicationId::new(CONSUMER_APPLICATION).unwrap())
            .is_some()
    );
    let second = onboarding("second-package");
    assert!(matches!(
        service.onboard_workload(&manager, second, NOW).await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "application-onboarding-closed"
    ));

    let consumer = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "consumer-c1",
        52,
    )
    .await;
    let denied = service
        .onboard_workload(&consumer, onboarding("self-onboard"), NOW)
        .await
        .unwrap_err();
    assert!(matches!(denied, ServiceError::ClientAuth(_)));

    let mut forged = serde_json::to_value(onboarding("forged-authority")).unwrap();
    forged
        .as_object_mut()
        .unwrap()
        .insert("tenant_id".to_owned(), serde_json::json!("tenant-foreign"));
    forged.as_object_mut().unwrap().insert(
        "scopes".to_owned(),
        serde_json::json!(["management-onboard"]),
    );
    forged.as_object_mut().unwrap().insert(
        "actor_role".to_owned(),
        serde_json::json!("constitutional-authority"),
    );
    assert!(serde_json::from_value::<ManagementOnboardingCommand>(forged).is_err());
}

#[tokio::test]
async fn bounded_admission_and_service_derived_coordinates_fail_closed() {
    let (mut service, consumer) = onboarded().await;
    let mut oversized = submission("oversized");
    oversized.evidence = vec![evidence("alice"); 4_097];
    assert!(matches!(
        service.submit_trust_input(&consumer, oversized, NOW).await,
        Err(ServiceError::ConsumerRefused {
            code: "input-bound-exceeded",
            ..
        })
    ));
    let accepted = service
        .submit_trust_input(&consumer, submission("bounded"), NOW)
        .await
        .unwrap();
    assert_eq!(
        accepted.result.manifest.mechanism.consumer_id.as_str(),
        CONSUMER_APPLICATION
    );
}

#[tokio::test]
async fn computation_separates_direct_evidence_from_contextual_abstention() {
    let (mut service, consumer) = onboarded().await;
    let first = service
        .submit_trust_input(&consumer, submission("deterministic"), NOW)
        .await
        .unwrap();
    let retry = service
        .submit_trust_input(&consumer, submission("deterministic"), NOW)
        .await
        .unwrap();
    assert_eq!(first.result_bytes, retry.result_bytes);
    assert_eq!(
        first.result.evidence_admission,
        retry.result.evidence_admission
    );
    assert_eq!(
        first.result.contextual_orientation.outcome,
        ratahq_service::ContextualOrientationOutcome::Abstained {
            reason: ratahq_service::ContextualAbstentionReason::PropagationNotAuthorized,
            limitations: vec![
                ratahq_service::ContextualOrientationLimitation::HiddenCommonControl,
                ratahq_service::ContextualOrientationLimitation::RepresentativeValidityUnestablished,
            ],
        }
    );
    assert_eq!(
        first
            .result
            .contextual_orientation
            .lineage
            .input_manifest_sha256,
        first.result.manifest.mechanism_sha256
    );
    assert_eq!(
        first
            .result
            .contextual_orientation
            .coverage
            .eligible_subject_count,
        0
    );
    assert_eq!(
        first
            .result
            .contextual_orientation
            .coverage
            .oriented_subject_count,
        0
    );
    assert_eq!(
        first.result.manifest.mechanism.execution_authorization,
        ratahq_engine::ExecutionAuthorization::Withheld
    );
}

#[tokio::test]
async fn retry_conflict_stale_and_isolation_outcomes_are_typed() {
    let (mut service, consumer) = onboarded().await;
    let original = service
        .submit_trust_input(&consumer, submission("retry"), NOW)
        .await
        .unwrap();
    let retry = service
        .submit_trust_input(&consumer, submission("retry"), NOW)
        .await
        .unwrap();
    assert_eq!(original.result_bytes, retry.result_bytes);

    let mut changed = submission("retry");
    changed.snapshot.observations[0].affirmative = 4;
    assert!(matches!(
        service.submit_trust_input(&consumer, changed, NOW).await,
        Err(ServiceError::ConsumerRefused {
            code: "idempotency-conflict",
            ..
        })
    ));
    let mut stale = submission("stale");
    stale.expected_grant_epoch = 9;
    assert!(matches!(
        service.submit_trust_input(&consumer, stale, NOW).await,
        Err(ServiceError::ConsumerRefused {
            code: "authority-stale",
            ..
        })
    ));
    assert!(
        service
            .get_consumer_operation::<ratahq_service::TrustResult>(
                &consumer,
                &original.result.operation_id,
                "trust-submit",
                NOW
            )
            .await
            .unwrap()
            .is_some()
    );
    let mut old_request = submission("old-window");
    old_request.created_at_unix_seconds = NOW - 601;
    assert!(matches!(
        service.submit_trust_input(&consumer, old_request, NOW).await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "idempotency-window-stale"
    ));
    let mut future_request = submission("future-window");
    future_request.created_at_unix_seconds = NOW + 11;
    assert!(matches!(
        service.submit_trust_input(&consumer, future_request, NOW).await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "idempotency-window-stale"
    ));
    assert!(matches!(
        service.submit_trust_input("not-a-token", submission("malformed"), NOW).await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "access_token_invalid"
    ));
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-cross",
        61,
    )
    .await;
    // A foreign workload cannot learn that the operation exists: the read collapses to absence
    // rather than a context-mismatch refusal that would confirm the identifier.
    assert!(
        service
            .get_consumer_operation::<ratahq_service::TrustResult>(
                &manager,
                &original.result.operation_id,
                "management-onboard",
                NOW
            )
            .await
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        service.get_consumer_operation::<ratahq_service::TrustResult>(
            &consumer, &original.result.operation_id, "trust-submit", NOW - 1
        ).await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "clock-rollback-refused"
    ));
}

fn lifecycle_command(key: &str, action: ClientLifecycleAction) -> ClientLifecycleCommand {
    ClientLifecycleCommand {
        idempotency_key: format!("test_{key:_<22}"),
        created_at_unix_seconds: NOW,
        client_id: CONSUMER_CLIENT.to_owned(),
        expected_client_epoch: 1,
        expected_key_epoch: 1,
        expected_grant_epoch: 1,
        action,
    }
}

#[tokio::test]
async fn management_lifecycle_rotates_and_revokes_durably() {
    let mut service = initialized().await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-lifecycle-one",
        71,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("lifecycle-onboard"), NOW)
        .await
        .unwrap();
    let old_token = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "consumer-before-rotation",
        72,
    )
    .await;

    let rotated = service
        .manage_client_lifecycle(
            &manager,
            lifecycle_command(
                "rotate-consumer",
                ClientLifecycleAction::RotateKey {
                    key_id: "consumer-key-v2".to_owned(),
                    verifying_key: signing_key(13).verifying_key().to_bytes(),
                },
            ),
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(rotated.result.key_epoch, 2);
    assert!(matches!(
        service
            .submit_trust_input(&old_token, submission("old-token"), NOW)
            .await,
        Err(ServiceError::ClientAuth(_))
    ));
    let old_assertion = jwt(
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "old-key-after-rotation",
    );
    assert!(matches!(
        service
            .commit(|service| service.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: CONSUMER_CLIENT,
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &old_assertion,
                },
                TokenEntropy::from_csprng([73; 32]).unwrap(),
                NOW,
            ))
            .await,
        Err(ServiceError::ClientAuth(_))
    ));
    let new_token = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key-v2",
        13,
        "consumer-after-rotation",
        74,
    )
    .await;
    service
        .submit_trust_input(&new_token, submission("new-token"), NOW)
        .await
        .unwrap();

    let mut disable =
        lifecycle_command("disable-consumer", ClientLifecycleAction::DisableAuthority);
    disable.expected_key_epoch = 2;
    let disabled = service
        .manage_client_lifecycle(&manager, disable, NOW)
        .await
        .unwrap();
    assert_eq!(
        (disabled.result.client_epoch, disabled.result.grant_epoch),
        (2, 2)
    );
    assert!(!disabled.result.enabled);
    assert!(matches!(
        service
            .submit_trust_input(&new_token, submission("revoked-token"), NOW)
            .await,
        Err(ServiceError::ClientAuth(_))
    ));
}

#[tokio::test]
async fn lifecycle_retry_conflict_and_restart_are_exact() {
    let store = InMemoryStore::new();
    let mut service = initialized_with(store.clone(), initial_authority()).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-lifecycle-restart",
        75,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("restart-lifecycle"), NOW)
        .await
        .unwrap();
    let command = lifecycle_command(
        "restart-rotation",
        ClientLifecycleAction::RotateKey {
            key_id: "consumer-key-restarted".to_owned(),
            verifying_key: signing_key(14).verifying_key().to_bytes(),
        },
    );
    let first = service
        .manage_client_lifecycle(&manager, command.clone(), NOW)
        .await
        .unwrap();
    let replay = service
        .manage_client_lifecycle(&manager, command.clone(), NOW)
        .await
        .unwrap();
    assert_eq!(first.result_bytes, replay.result_bytes);
    let mut conflict = command.clone();
    conflict.action = ClientLifecycleAction::RotateKey {
        key_id: "different-key".to_owned(),
        verifying_key: signing_key(15).verifying_key().to_bytes(),
    };
    assert!(matches!(
        service
            .manage_client_lifecycle(&manager, conflict, NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "idempotency-conflict",
            ..
        })
    ));
    drop(service);

    let mut restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let revision = restarted.revision();
    let after_restart = restarted
        .manage_client_lifecycle(&manager, command, NOW)
        .await
        .unwrap();
    assert_eq!(first.result_bytes, after_restart.result_bytes);
    assert_eq!(restarted.revision(), revision);
    let token_before_disable = token(
        &mut restarted,
        CONSUMER_CLIENT,
        "consumer-key-restarted",
        14,
        "new-key-after-restart",
        76,
    )
    .await;
    let mut disable = lifecycle_command("restart-disable", ClientLifecycleAction::DisableAuthority);
    disable.expected_key_epoch = 2;
    let disabled = restarted
        .manage_client_lifecycle(&manager, disable.clone(), NOW)
        .await
        .unwrap();
    drop(restarted);
    let mut after_disable = PersistedService::start(config(), store).await.unwrap();
    let disabled_replay = after_disable
        .manage_client_lifecycle(&manager, disable, NOW)
        .await
        .unwrap();
    assert_eq!(disabled.result_bytes, disabled_replay.result_bytes);
    assert!(matches!(
        after_disable
            .submit_trust_input(
                &token_before_disable,
                submission("disabled-after-restart"),
                NOW,
            )
            .await,
        Err(ServiceError::ClientAuth(_))
    ));
    let disabled_assertion = jwt(
        CONSUMER_CLIENT,
        "consumer-key-restarted",
        14,
        "disabled-assertion-after-restart",
    );
    assert!(matches!(
        after_disable
            .commit(|service| service.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: CONSUMER_CLIENT,
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &disabled_assertion,
                },
                TokenEntropy::from_csprng([80; 32]).unwrap(),
                NOW,
            ))
            .await,
        Err(ServiceError::ClientAuth(_))
    ));
}

#[tokio::test]
async fn lifecycle_authority_is_tenant_scoped_and_fail_closed() {
    let mut authority = initial_authority();
    authority.approved_packages[0]
        .grant
        .scopes
        .push("management-onboard".to_owned());
    authority.approved_packages.push(second_tenant_package());
    let mut service = initialized_with(InMemoryStore::new(), authority).await;
    let bootstrap_manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "bootstrap-manager-authority",
        84,
    )
    .await;
    service
        .onboard_workload(
            &bootstrap_manager,
            onboarding("manager-package-onboard"),
            NOW,
        )
        .await
        .unwrap();
    service
        .onboard_workload(
            &bootstrap_manager,
            ManagementOnboardingCommand {
                idempotency_key: "foreign-package-onboard-01".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: "application-secondary".to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    let manager = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "second-manager-authority",
        85,
    )
    .await;

    let mut self_target = lifecycle_command(
        "self-target-refusal",
        ClientLifecycleAction::DisableAuthority,
    );
    self_target.client_id = CONSUMER_CLIENT.to_owned();
    assert!(matches!(
        service
            .manage_client_lifecycle(&manager, self_target, NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "client-lifecycle-self-refused",
            ..
        })
    ));
    let stale = ClientLifecycleCommand {
        idempotency_key: "stale-manager-target-001".to_owned(),
        created_at_unix_seconds: NOW,
        client_id: MANAGEMENT_CLIENT.to_owned(),
        expected_client_epoch: 1,
        expected_key_epoch: 9,
        expected_grant_epoch: 1,
        action: ClientLifecycleAction::DisableAuthority,
    };
    assert!(matches!(
        service
            .manage_client_lifecycle(&manager, stale, NOW)
            .await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "client-lifecycle-stale"
    ));
    let unknown = ClientLifecycleCommand {
        idempotency_key: "unknown-manager-target-01".to_owned(),
        created_at_unix_seconds: NOW,
        client_id: "client-does-not-exist".to_owned(),
        expected_client_epoch: 1,
        expected_key_epoch: 1,
        expected_grant_epoch: 1,
        action: ClientLifecycleAction::DisableAuthority,
    };
    assert!(matches!(
        service
            .manage_client_lifecycle(&manager, unknown, NOW)
            .await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "access_token_context_mismatch"
    ));
    let cross_tenant = ClientLifecycleCommand {
        idempotency_key: "cross-tenant-target-0001".to_owned(),
        created_at_unix_seconds: NOW,
        client_id: "client-secondary".to_owned(),
        expected_client_epoch: 1,
        expected_key_epoch: 1,
        expected_grant_epoch: 1,
        action: ClientLifecycleAction::DisableAuthority,
    };
    assert!(matches!(
        service
            .manage_client_lifecycle(&manager, cross_tenant, NOW)
            .await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "access_token_context_mismatch"
    ));
    token(
        &mut service,
        "client-secondary",
        "secondary-key",
        16,
        "cross-tenant-unmutated",
        86,
    )
    .await;

    let rotate_initial_manager = ClientLifecycleCommand {
        idempotency_key: "rotate-initial-manager-01".to_owned(),
        created_at_unix_seconds: NOW,
        client_id: MANAGEMENT_CLIENT.to_owned(),
        expected_client_epoch: 1,
        expected_key_epoch: 1,
        expected_grant_epoch: 1,
        action: ClientLifecycleAction::RotateKey {
            key_id: "management-key-v2".to_owned(),
            verifying_key: signing_key(17).verifying_key().to_bytes(),
        },
    };
    service
        .manage_client_lifecycle(&manager, rotate_initial_manager, NOW)
        .await
        .unwrap();
    token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key-v2",
        17,
        "rotated-initial-manager",
        87,
    )
    .await;
}

#[tokio::test]
async fn malformed_rotated_key_and_noncanonical_idempotency_refuse() {
    let mut service = initialized().await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-malformed-rotation",
        77,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("malformed-onboard"), NOW)
        .await
        .unwrap();
    let invalid_key = (0_u8..=u8::MAX)
        .map(|byte| [byte; 32])
        .find(|candidate| VerifyingKey::from_bytes(candidate).is_err())
        .unwrap();
    let malformed = lifecycle_command(
        "malformed-rotation",
        ClientLifecycleAction::RotateKey {
            key_id: "malformed-key".to_owned(),
            verifying_key: invalid_key,
        },
    );
    assert!(matches!(
        service
            .manage_client_lifecycle(&manager, malformed, NOW)
            .await,
        Err(ServiceError::ClientAuth(_))
    ));
    let mut short = onboarding("valid-before-short");
    short.idempotency_key = "too-short".to_owned();
    assert!(matches!(
        service.onboard_workload(&manager, short, NOW).await,
        Err(ServiceError::ConsumerRefused {
            code: "idempotency-key-invalid",
            ..
        })
    ));
}

#[tokio::test]
async fn complete_admission_provenance_is_deterministic_and_durable() {
    let store = InMemoryStore::new();
    let mut service = initialized_with(store.clone(), initial_authority()).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-provenance",
        78,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("provenance-onboard"), NOW)
        .await
        .unwrap();
    let consumer = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "consumer-provenance",
        79,
    )
    .await;
    let mut command = submission("complete-provenance");
    let mut rejected = evidence("alice");
    rejected.signature_hex = "00".repeat(64);
    let rejected_signed_digest = signed_receipt_digest(&rejected);
    let rejected_content_digest = rejected.content.evidence_digest();
    command.evidence.extend([rejected.clone(), rejected]);
    let first = service
        .submit_trust_input(&consumer, command.clone(), NOW)
        .await
        .unwrap();
    assert_eq!(first.result.evidence_admission.admissions.len(), 2);
    for (subject, admission) in &first.result.evidence_admission.admissions {
        assert_eq!(admission.admitted_count(), 1);
        assert_eq!(admission.authority_group_count(), 1);
        let invalid_count = admission
            .rejected_receipts
            .get(&ratahq_engine::ReceiptRejection::SignatureInvalid);
        if subject.as_str() == "alice" {
            assert_eq!(invalid_count, Some(&2));
        } else {
            assert_eq!(invalid_count, None);
        }
        let digest = evidence(subject.as_str()).content.evidence_digest();
        let receipt = admission.admitted.get(&digest).unwrap();
        assert_eq!(receipt.issuer.as_str(), "issuer-control");
        assert_eq!(receipt.authority_group.as_str(), "authority-one");
        let control = first
            .result
            .evidence_admission
            .controls
            .subjects
            .iter()
            .find(|control| &control.subject == subject)
            .unwrap();
        assert_eq!(control.disposition, admission.disposition);
    }
    assert_eq!(first.result.evidence_admission.policies.len(), 2);
    for policy in first.result.evidence_admission.policies.values() {
        assert!(policy.policy_sha256.starts_with("sha256:"));
        assert_eq!(policy.policy_sha256.len(), 71);
        assert_eq!(policy.evidence_epoch.as_str(), "evidence-v1");
        assert_eq!(policy.policy_scope.as_str(), "policy-v1");
        assert_eq!(policy.required_distinct_authority_groups, 1);
    }
    assert_eq!(first.result.evidence_admission.signed_receipts.len(), 3);
    assert_eq!(
        first
            .result
            .evidence_admission
            .signed_receipts
            .iter()
            .map(|receipt| receipt.occurrence_count)
            .sum::<u64>(),
        4
    );
    let rejected_audit = first
        .result
        .evidence_admission
        .signed_receipts
        .iter()
        .find(|receipt| receipt.signed_receipt_sha256 == rejected_signed_digest)
        .unwrap();
    assert_eq!(rejected_audit.occurrence_count, 2);
    assert_eq!(
        rejected_audit.content_evidence_sha256,
        rejected_content_digest
    );
    assert_eq!(rejected_audit.issuer.as_str(), "issuer-control");
    assert_eq!(rejected_audit.subject.as_str(), "alice");
    assert_eq!(
        rejected_audit.disposition,
        SignedReceiptDisposition::Rejected {
            reason: ReceiptRejection::SignatureInvalid,
        }
    );
    for admitted in first
        .result
        .evidence_admission
        .signed_receipts
        .iter()
        .filter(|receipt| receipt.signed_receipt_sha256 != rejected_signed_digest)
    {
        assert_eq!(admitted.occurrence_count, 1);
        assert_eq!(admitted.issuer.as_str(), "issuer-control");
        assert_eq!(
            admitted.disposition,
            SignedReceiptDisposition::Admitted {
                authority_group: AuthorityGroupId::new("authority-one").unwrap(),
            }
        );
    }
    assert!(
        !String::from_utf8(first.result_bytes.clone())
            .unwrap()
            .contains(&"00".repeat(64))
    );
    drop(service);
    let mut restarted = PersistedService::start(config(), store).await.unwrap();
    let revision = restarted.revision();
    let replay = restarted
        .submit_trust_input(&consumer, command, NOW)
        .await
        .unwrap();
    assert_eq!(first.result_bytes, replay.result_bytes);
    assert_eq!(restarted.revision(), revision);
}

#[tokio::test]
async fn two_live_tenants_are_mutually_isolated() {
    let mut authority = initial_authority();
    authority.approved_packages.push(second_tenant_package());
    let mut service = initialized_with(InMemoryStore::new(), authority).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-two-tenants",
        81,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("tenant-one-onboard"), NOW)
        .await
        .unwrap();
    service
        .onboard_workload(
            &manager,
            ManagementOnboardingCommand {
                idempotency_key: "tenant-two-onboard-0001".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: "application-secondary".to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    let first_token = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "first-tenant-client",
        82,
    )
    .await;
    let second_token = token(
        &mut service,
        "client-secondary",
        "secondary-key",
        16,
        "second-tenant-client",
        83,
    )
    .await;
    let command = submission("same-request-key");
    let first = service
        .submit_trust_input(&first_token, command.clone(), NOW)
        .await
        .unwrap();
    let second = service
        .submit_trust_input(&second_token, command, NOW)
        .await
        .unwrap();
    assert_ne!(first.result.operation_id, second.result.operation_id);
    assert_eq!(first.result.tenant_id, TENANT);
    assert_eq!(second.result.tenant_id, "tenant-secondary");
    assert_eq!(
        first.result.manifest.mechanism.consumer_id.as_str(),
        CONSUMER_APPLICATION
    );
    assert_eq!(
        second.result.manifest.mechanism.consumer_id.as_str(),
        "application-secondary"
    );
    assert!(matches!(
        service
            .get_consumer_operation::<ratahq_service::TrustResult>(
                &second_token,
                &first.result.operation_id,
                "trust-submit",
                NOW,
            )
            .await,
        Ok(None)
    ));
    assert!(matches!(
        service
            .get_consumer_operation::<ratahq_service::TrustResult>(
                &first_token,
                &second.result.operation_id,
                "trust-submit",
                NOW,
            )
            .await,
        Ok(None)
    ));
}

#[tokio::test]
async fn bounded_onboarding_packages_are_exact_and_one_use() {
    let mut empty = genesis_only(InMemoryStore::new()).await;
    let mut no_packages = initial_authority();
    no_packages.approved_packages.clear();
    assert!(matches!(
        empty
            .commit(|service| service.install_initial_management_authority(no_packages))
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "application-onboarding-package-bound",
            ..
        })
    ));

    let mut over = genesis_only(InMemoryStore::new()).await;
    let mut too_many = initial_authority();
    too_many.approved_packages = vec![too_many.approved_packages[0].clone(); 257];
    assert!(matches!(
        over.commit(|service| service.install_initial_management_authority(too_many))
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "application-onboarding-package-bound",
            ..
        })
    ));

    let mut duplicate = genesis_only(InMemoryStore::new()).await;
    let mut duplicated = initial_authority();
    duplicated
        .approved_packages
        .push(duplicated.approved_packages[0].clone());
    assert!(matches!(
        duplicate
            .commit(|service| service.install_initial_management_authority(duplicated))
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "application-onboarding-package-conflict",
            ..
        })
    ));

    let mut incoherent = genesis_only(InMemoryStore::new()).await;
    let mut mismatched = initial_authority();
    mismatched.approved_packages[0].registration.tenant_id = "tenant-forged".to_owned();
    assert!(matches!(
        incoherent
            .commit(|service| service.install_initial_management_authority(mismatched))
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "management-authority-incoherent",
            ..
        }) | Err(ServiceError::ClientAuth(_))
    ));

    let mut authority = initial_authority();
    authority.approved_packages.push(second_tenant_package());
    let mut service = initialized_with(InMemoryStore::new(), authority).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-package-bounds",
        88,
    )
    .await;
    let first = onboarding("first-package-once");
    service
        .onboard_workload(&manager, first.clone(), NOW)
        .await
        .unwrap();
    let mut first_again = first;
    first_again.idempotency_key = "first-package-second-use".to_owned();
    assert!(matches!(
        service
            .onboard_workload(&manager, first_again, NOW)
            .await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "application-onboarding-closed"
    ));
    let second = ManagementOnboardingCommand {
        idempotency_key: "second-package-once-001".to_owned(),
        created_at_unix_seconds: NOW,
        application_id: "application-secondary".to_owned(),
    };
    service
        .onboard_workload(&manager, second.clone(), NOW)
        .await
        .unwrap();
    let mut second_again = second;
    second_again.idempotency_key = "second-package-second-use".to_owned();
    assert!(matches!(
        service
            .onboard_workload(&manager, second_again, NOW)
            .await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "application-onboarding-closed"
    ));
}

#[tokio::test]
async fn cross_tenant_replay_and_management_refuse_without_mutation() {
    let mut authority = initial_authority();
    authority.approved_packages[0]
        .grant
        .scopes
        .push("management-onboard".to_owned());
    authority.approved_packages.push(second_tenant_package());
    let mut service = initialized_with(InMemoryStore::new(), authority).await;
    let bootstrap = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "bootstrap-cross-tenant",
        89,
    )
    .await;
    service
        .onboard_workload(&bootstrap, onboarding("cross-first-onboard"), NOW)
        .await
        .unwrap();
    service
        .onboard_workload(
            &bootstrap,
            ManagementOnboardingCommand {
                idempotency_key: "cross-second-onboard-01".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: "application-secondary".to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    let first_token = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "cross-first-client",
        90,
    )
    .await;
    let second_token = token(
        &mut service,
        "client-secondary",
        "secondary-key",
        16,
        "cross-second-client",
        91,
    )
    .await;
    let command = submission("shared-cross-replay");
    let first = service
        .submit_trust_input(&first_token, command.clone(), NOW)
        .await
        .unwrap();
    let second = service
        .submit_trust_input(&second_token, command.clone(), NOW)
        .await
        .unwrap();
    let first_replay = service
        .submit_trust_input(&first_token, command.clone(), NOW)
        .await
        .unwrap();
    let second_replay = service
        .submit_trust_input(&second_token, command.clone(), NOW)
        .await
        .unwrap();
    assert_eq!(first.result_bytes, first_replay.result_bytes);
    assert_eq!(second.result_bytes, second_replay.result_bytes);
    assert_ne!(first.result.operation_id, second.result.operation_id);
    for (foreign_token, operation_id) in [
        (&first_token, &second.result.operation_id),
        (&second_token, &first.result.operation_id),
    ] {
        assert!(matches!(
            service
                .get_consumer_operation::<ratahq_service::TrustResult>(
                    foreign_token,
                    operation_id,
                    "trust-submit",
                    NOW,
                )
                .await,
            Ok(None)
        ));
    }
    let cross_target = ClientLifecycleCommand {
        idempotency_key: "cross-tenant-lifecycle-01".to_owned(),
        created_at_unix_seconds: NOW,
        client_id: "client-secondary".to_owned(),
        expected_client_epoch: 1,
        expected_key_epoch: 1,
        expected_grant_epoch: 1,
        action: ClientLifecycleAction::DisableAuthority,
    };
    let mut absent_target = cross_target.clone();
    absent_target.idempotency_key = "absent-target-lifecycle-1".to_owned();
    absent_target.client_id = "client-absent".to_owned();
    for refused in [cross_target, absent_target] {
        assert!(matches!(
            service
                .manage_client_lifecycle(&first_token, refused, NOW)
                .await,
            Err(ServiceError::ClientAuth(error))
                if error.code() == "access_token_context_mismatch"
        ));
    }
    service
        .submit_trust_input(&second_token, submission("foreign-still-active"), NOW)
        .await
        .unwrap();
}

fn share_policy(max_assertion_replays: usize, max_tokens: usize) -> RetentionPolicy {
    RetentionPolicy {
        idempotency_max_age_seconds: 600,
        idempotency_max_future_skew_seconds: 10,
        replay_horizon_seconds: 610,
        max_assertion_replays,
        max_tokens,
    }
}

#[tokio::test]
async fn per_client_retention_shares_survive_restart_and_isolate_noisy_neighbors() {
    // Assertion replays: A exhausts its two-entry share; B retains both of its entries across
    // restart. Token capacity is deliberately larger so the refusal names assertion capacity.
    let assertion_store = InMemoryStore::new();
    let mut assertions =
        initialized_two_tenants(assertion_store.clone(), share_policy(6, 9), 104).await;
    for (jti, entropy) in [
        ("assertion-share-a-one", 105),
        ("assertion-share-a-two", 106),
    ] {
        token(
            &mut assertions,
            CONSUMER_CLIENT,
            "consumer-key",
            12,
            jti,
            entropy,
        )
        .await;
    }
    let third_assertion = jwt(
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "assertion-share-a-three",
    );
    assert!(matches!(
        assertions
            .commit(|service| service.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: CONSUMER_CLIENT,
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &third_assertion,
                },
                TokenEntropy::from_csprng([107; 32]).unwrap(),
                NOW,
            ))
            .await,
        Err(ServiceError::ClientAuth(error))
            if error.code() == "assertion-replay-capacity-exhausted"
    ));
    token(
        &mut assertions,
        "client-secondary",
        "secondary-key",
        16,
        "assertion-share-b-one",
        108,
    )
    .await;
    drop(assertions);
    let mut assertions = PersistedService::start(config(), assertion_store)
        .await
        .unwrap();
    token(
        &mut assertions,
        "client-secondary",
        "secondary-key",
        16,
        "assertion-share-b-two",
        109,
    )
    .await;

    // Tokens: replay capacity is deliberately larger so A's third exact authentication reaches
    // and is refused by its two-token share; B remains issuable before and after restart.
    let token_store = InMemoryStore::new();
    let mut tokens = initialized_two_tenants(token_store.clone(), share_policy(9, 6), 110).await;
    for (jti, entropy) in [("token-share-a-one", 111), ("token-share-a-two", 112)] {
        token(
            &mut tokens,
            CONSUMER_CLIENT,
            "consumer-key",
            12,
            jti,
            entropy,
        )
        .await;
    }
    let third_token_assertion = jwt(CONSUMER_CLIENT, "consumer-key", 12, "token-share-a-three");
    assert!(matches!(
        tokens
            .commit(|service| service.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: CONSUMER_CLIENT,
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &third_token_assertion,
                },
                TokenEntropy::from_csprng([113; 32]).unwrap(),
                NOW,
            ))
            .await,
        Err(ServiceError::ClientAuth(error))
            if error.code() == "access-token-capacity-exhausted"
    ));
    token(
        &mut tokens,
        "client-secondary",
        "secondary-key",
        16,
        "token-share-b-one",
        114,
    )
    .await;
    drop(tokens);
    let mut tokens = PersistedService::start(config(), token_store)
        .await
        .unwrap();
    token(
        &mut tokens,
        "client-secondary",
        "secondary-key",
        16,
        "token-share-b-two",
        115,
    )
    .await;
}

fn command_key(label: &str) -> String {
    let mut key = label.to_owned();
    while key.len() < 22 {
        key.push('0');
    }
    key
}

fn contribution_period() -> ContributionPeriod {
    ContributionPeriod {
        starts_at_unix_seconds: NOW - 100,
        ends_at_unix_seconds: NOW + 100,
    }
}

fn typed_claim(claim_id: &str) -> TypedContributionClaim {
    TypedContributionClaim {
        claim_id: claim_id.to_owned(),
        signal_type: "test:affirmation/v1".to_owned(),
        evidence_kind: ContributionEvidenceKind::HumanTestimony,
        category: ContributionClaimType::Affirmation,
        origin: ContributionOrigin::Human,
        envelope: ContributionClaimEnvelope {
            actor: "actor".to_owned(),
            subject: "subject".to_owned(),
            protected_origin_attribution: "origin".to_owned(),
            activity_context: "context".to_owned(),
            witness_source: "source".to_owned(),
            vantage: Some(TestimonyVantage::Direct),
            authority: "authority".to_owned(),
            audience_purpose: ContributionPurpose::LivingRecord,
            evidence_uris: vec!["test://evidence/affirmation".to_owned()],
            known_gaps: "none".to_owned(),
            activity_at_unix_seconds: NOW - 10,
            observed_at_unix_seconds: NOW - 9,
            claimed_at_unix_seconds: NOW - 8,
            book_open_at_unix_seconds: NOW - 20,
            consent_grant_id: "grant".to_owned(),
            consent_recipient: "recipient".to_owned(),
            consent_period: contribution_period(),
            contest_path: "contest".to_owned(),
            sensitivity: ContributionSensitivity::MemberVisible,
            processing_basis: "basis".to_owned(),
            jurisdiction: "jurisdiction".to_owned(),
            affected_parties: AffectedParties::Available(vec![]),
            accountable_operator: "operator".to_owned(),
        },
        domain: None,
        claim_text: None,
        basis: None,
        modifier: None,
        stake: None,
        outcome: None,
        criteria: None,
        role_label: None,
        period: None,
        assisted_by: None,
        supersedes: None,
        value: Some(serde_json::json!({"expression": "negative", "strength": -2})),
        incentive_context: Some(ratahq_service::ContributionIncentiveContext {
            mechanisms: vec!["community-recognition".to_owned()],
            description: "declared by the submitting platform".to_owned(),
        }),
    }
}

fn projection_request() -> OwnerPresentedProjectionRequest {
    OwnerPresentedProjectionRequest {
        subject: "subject".to_owned(),
        owner_presentation_grant_id: "grant".to_owned(),
        purpose: ContributionPurpose::LivingRecord,
        recipient: "recipient".to_owned(),
        period: contribution_period(),
        after_claim_id: None,
        limit: None,
    }
}

async fn affirmation_count(service: &PersistedService<InMemoryStore>, token: &str) -> u32 {
    service
        .owner_presented_passport_projection(token, projection_request(), || NOW)
        .await
        .unwrap()
        .counts_by_type
        .get("test:affirmation/v1")
        .map_or(0, |counts| counts.active)
}

async fn admit_claim(service: &mut PersistedService<InMemoryStore>, token: &str, claim_id: &str) {
    service
        .submit_typed_claim(
            token,
            SubmitTypedClaimCommand {
                idempotency_key: command_key(&format!("{claim_id}-admit")),
                created_at_unix_seconds: NOW,
                expected_participation_epoch: 1,
                claim: typed_claim(claim_id),
            },
            NOW,
        )
        .await
        .unwrap();
}

async fn apply_lifecycle(
    service: &mut PersistedService<InMemoryStore>,
    token: &str,
    event_id: &str,
    claim_id: &str,
    kind: ContributionLifecycleKind,
    replacement_claim_id: Option<String>,
) -> ContributionClaimState {
    service
        .submit_contribution_lifecycle_event(
            token,
            SubmitLifecycleEventCommand {
                idempotency_key: command_key(event_id),
                created_at_unix_seconds: NOW,
                expected_participation_epoch: 1,
                event: ContributionLifecycleEvent {
                    event_id: event_id.to_owned(),
                    target_claim_id: claim_id.to_owned(),
                    kind,
                    actor: "actor".to_owned(),
                    reason: "audit".to_owned(),
                    occurred_at_unix_seconds: NOW,
                    replacement_claim_id,
                },
            },
            NOW,
        )
        .await
        .unwrap()
        .result
        .state
}

fn inactive_lifecycle_cases() -> [(
    &'static str,
    ContributionLifecycleKind,
    ContributionClaimState,
); 6] {
    [
        (
            "withdrawn",
            ContributionLifecycleKind::Withdrawal,
            ContributionClaimState::Withdrawn,
        ),
        (
            "corrected",
            ContributionLifecycleKind::Correction,
            ContributionClaimState::Corrected,
        ),
        (
            "superseded",
            ContributionLifecycleKind::Supersession,
            ContributionClaimState::Superseded,
        ),
        (
            "disputed",
            ContributionLifecycleKind::Dispute,
            ContributionClaimState::Disputed,
        ),
        (
            "revoked",
            ContributionLifecycleKind::Revocation,
            ContributionClaimState::Revoked,
        ),
        (
            "expired",
            ContributionLifecycleKind::Expiry,
            ContributionClaimState::Expired,
        ),
    ]
}

#[tokio::test]
async fn passport_pages_keep_global_counts_and_latest_lifecycle_dispositions() {
    let (mut service, token) = onboarded().await;
    for (index, claim_id) in ["claim-中", "claim-é", "claim-z", "claim-a"]
        .into_iter()
        .enumerate()
    {
        service
            .submit_typed_claim(
                &token,
                SubmitTypedClaimCommand {
                    idempotency_key: command_key(&format!("page-admit-{index}")),
                    created_at_unix_seconds: NOW,
                    expected_participation_epoch: 1,
                    claim: typed_claim(claim_id),
                },
                NOW,
            )
            .await
            .unwrap();
    }
    apply_lifecycle(
        &mut service,
        &token,
        "page-final-active",
        "claim-a",
        ContributionLifecycleKind::Finality,
        None,
    )
    .await;
    apply_lifecycle(
        &mut service,
        &token,
        "page-dispute-z",
        "claim-z",
        ContributionLifecycleKind::Dispute,
        None,
    )
    .await;
    apply_lifecycle(
        &mut service,
        &token,
        "page-revoke-accented",
        "claim-é",
        ContributionLifecycleKind::Revocation,
        None,
    )
    .await;
    let mut request = projection_request();
    request.limit = Some(1);
    for (claim_id, state, finalized, cursor) in [
        (
            "claim-a",
            ContributionClaimState::Final,
            true,
            Some("claim-a"),
        ),
        (
            "claim-z",
            ContributionClaimState::Disputed,
            false,
            Some("claim-z"),
        ),
        ("claim-中", ContributionClaimState::Active, false, None),
    ] {
        let page = service
            .owner_presented_passport_projection(&token, request.clone(), || NOW)
            .await
            .unwrap();
        assert_eq!(
            page.signals
                .iter()
                .map(|signal| {
                    (
                        signal.claim.claim_id.as_str(),
                        signal.state,
                        signal.finalized,
                    )
                })
                .collect::<Vec<_>>(),
            [(claim_id, state, finalized)]
        );
        assert_eq!(page.counts_by_type["test:affirmation/v1"].active, 2);
        assert_eq!(page.counts_by_type["test:affirmation/v1"].disputed, 1);
        assert_eq!(page.next_cursor.as_deref(), cursor);
        request.after_claim_id = Some(claim_id.to_owned());
    }
    let exhausted = service
        .owner_presented_passport_projection(&token, request, || NOW)
        .await
        .unwrap();
    assert!(exhausted.signals.is_empty());
    assert_eq!(exhausted.next_cursor, None);
    assert_eq!(exhausted.counts_by_type["test:affirmation/v1"].active, 2);
    assert_eq!(exhausted.counts_by_type["test:affirmation/v1"].disputed, 1);
    assert_eq!(
        exhausted.coverage_states,
        [ratahq_service::ContributionCoverageState::ObservedActivity]
    );
}

#[tokio::test]
async fn passport_pages_split_large_claims_by_stored_bytes_without_loss() {
    let (mut service, token) = onboarded().await;
    // Each claim stores about 390 KiB, so three exceed the 1 MiB page budget long before
    // the count limit of 200 is reached.
    let claim_ids = (0..6)
        .map(|index| format!("claim-large-{index}"))
        .collect::<Vec<_>>();
    for (index, claim_id) in claim_ids.iter().enumerate() {
        let mut claim = typed_claim(claim_id);
        claim.envelope.evidence_uris = (0..200)
            .map(|uri| format!("test://evidence/{index}/{uri}/{}", "x".repeat(1_900)))
            .collect();
        service
            .submit_typed_claim(
                &token,
                SubmitTypedClaimCommand {
                    idempotency_key: command_key(&format!("large-admit-{index}")),
                    created_at_unix_seconds: NOW,
                    expected_participation_epoch: 1,
                    claim,
                },
                NOW,
            )
            .await
            .unwrap();
    }
    let mut request = projection_request();
    request.limit = Some(200);
    let mut emitted = Vec::new();
    let mut page_sizes = Vec::new();
    loop {
        let page = service
            .owner_presented_passport_projection(&token, request.clone(), || NOW)
            .await
            .unwrap();
        assert!(!page.signals.is_empty(), "every page makes progress");
        assert_eq!(page.counts_by_type["test:affirmation/v1"].active, 6);
        page_sizes.push(page.signals.len());
        emitted.extend(
            page.signals
                .iter()
                .map(|signal| signal.claim.claim_id.clone()),
        );
        match page.next_cursor {
            Some(cursor) => {
                assert_eq!(Some(&cursor), emitted.last());
                request.after_claim_id = Some(cursor);
            }
            None => break,
        }
    }
    assert_eq!(
        emitted, claim_ids,
        "no claim lost or duplicated across pages"
    );
    assert_eq!(page_sizes, [2, 2, 2]);
}

#[tokio::test]
async fn passport_keeps_purpose_confidentiality_and_empty_match_semantics() {
    let (mut service, token) = onboarded().await;
    let mut confidential = typed_claim("claim-confidential-living");
    confidential.envelope.sensitivity = ContributionSensitivity::Confidential;
    let mut standing = typed_claim("claim-standing");
    standing.envelope.audience_purpose = ContributionPurpose::StandingEvidence;
    let mut safety = typed_claim("claim-safety");
    safety.category = ContributionClaimType::SafetyReport;
    safety.evidence_kind = ContributionEvidenceKind::HumanTestimonyReviewed;
    safety.envelope.audience_purpose = ContributionPurpose::Safety;
    safety.envelope.sensitivity = ContributionSensitivity::Confidential;
    for claim in [confidential, standing, safety] {
        service
            .submit_typed_claim(
                &token,
                SubmitTypedClaimCommand {
                    idempotency_key: command_key(&format!("admit-{}", claim.claim_id)),
                    created_at_unix_seconds: NOW,
                    expected_participation_epoch: 1,
                    claim,
                },
                NOW,
            )
            .await
            .unwrap();
    }
    for (purpose, expected_id) in [
        (ContributionPurpose::LivingRecord, None),
        (
            ContributionPurpose::StandingEvidence,
            Some("claim-standing"),
        ),
        (ContributionPurpose::Safety, Some("claim-safety")),
    ] {
        let mut request = projection_request();
        request.purpose = purpose;
        // Activity at an inclusive period endpoint is still observed.
        request.period = ContributionPeriod {
            starts_at_unix_seconds: NOW - 10,
            ends_at_unix_seconds: NOW - 10,
        };
        let projection = service
            .owner_presented_passport_projection(&token, request, || NOW)
            .await
            .unwrap();
        assert_eq!(
            projection
                .signals
                .iter()
                .map(|signal| signal.claim.claim_id.as_str())
                .collect::<Vec<_>>(),
            expected_id.into_iter().collect::<Vec<_>>()
        );
        if expected_id.is_some() {
            assert_eq!(projection.counts_by_type["test:affirmation/v1"].active, 1);
            assert_eq!(
                projection.coverage_states,
                [ratahq_service::ContributionCoverageState::ObservedActivity]
            );
        } else {
            assert!(projection.counts_by_type.is_empty());
            assert_eq!(
                projection.coverage_states,
                [ratahq_service::ContributionCoverageState::NotObserved]
            );
        }
    }
    let mut request = projection_request();
    request.purpose = ContributionPurpose::StandingEvidence;
    request.period = ContributionPeriod {
        starts_at_unix_seconds: NOW + 100,
        ends_at_unix_seconds: NOW + 100,
    };
    let empty = service
        .owner_presented_passport_projection(&token, request.clone(), || NOW)
        .await
        .unwrap();
    assert!(empty.signals.is_empty());
    assert!(empty.counts_by_type.is_empty());
    assert_eq!(empty.next_cursor, None);
    assert_eq!(
        empty.coverage_states,
        [ratahq_service::ContributionCoverageState::NotObserved]
    );
    for mismatch in ["grant", "recipient", "period"] {
        let mut refused = request.clone();
        match mismatch {
            "grant" => refused.owner_presentation_grant_id = "unbound-grant".to_owned(),
            "recipient" => refused.recipient = "different-recipient".to_owned(),
            _ => {
                refused.period.starts_at_unix_seconds += 1;
                refused.period.ends_at_unix_seconds += 1;
            }
        }
        assert!(matches!(
            service
                .owner_presented_passport_projection(&token, refused, || NOW)
                .await,
            Err(ServiceError::ConsumerRefused {
                code: "owner-presentation-refused",
                ..
            })
        ));
    }
}

#[tokio::test]
async fn remediation_persist_01_inactive_finality_keeps_projection_excluded() {
    let (mut service, token) = onboarded().await;
    for (label, kind, expected_state) in inactive_lifecycle_cases() {
        let claim_id = format!("claim-{label}");
        let prior_id = format!("prior-{label}");
        let final_id = format!("final-{label}");
        admit_claim(&mut service, &token, &claim_id).await;
        let replacement = if kind == ContributionLifecycleKind::Supersession {
            let replacement_id = format!("repl-{label}");
            admit_claim(&mut service, &token, &replacement_id).await;
            Some(replacement_id)
        } else {
            None
        };
        assert_eq!(
            apply_lifecycle(
                &mut service,
                &token,
                &prior_id,
                &claim_id,
                kind,
                replacement
            )
            .await,
            expected_state
        );
        let after_inactive = affirmation_count(&service, &token).await;
        assert_eq!(
            apply_lifecycle(
                &mut service,
                &token,
                &final_id,
                &claim_id,
                ContributionLifecycleKind::Finality,
                None,
            )
            .await,
            expected_state,
            "Finality must keep {expected_state:?}"
        );
        assert_eq!(
            affirmation_count(&service, &token).await,
            after_inactive,
            "finalizing {expected_state:?} must not restore credit"
        );
        let dispute = service
            .contribution_dispute_state(&token, &claim_id, NOW)
            .await
            .unwrap();
        assert_eq!(dispute.state, expected_state);
        let refused = service
            .submit_contribution_lifecycle_event(
                &token,
                SubmitLifecycleEventCommand {
                    idempotency_key: command_key(&format!("reopen-{label}")),
                    created_at_unix_seconds: NOW,
                    expected_participation_epoch: 1,
                    event: ContributionLifecycleEvent {
                        event_id: format!("reopen-{label}"),
                        target_claim_id: claim_id,
                        kind: ContributionLifecycleKind::Withdrawal,
                        actor: "actor".to_owned(),
                        reason: "reopen".to_owned(),
                        occurred_at_unix_seconds: NOW,
                        replacement_claim_id: None,
                    },
                },
                NOW,
            )
            .await;
        assert!(
            matches!(
                refused,
                Err(ServiceError::ConsumerRefused {
                    code: "lifecycle-transition-invalid",
                    ..
                })
            ),
            "{refused:?}"
        );
        let replayed = apply_lifecycle(
            &mut service,
            &token,
            &final_id,
            &format!("claim-{label}"),
            ContributionLifecycleKind::Finality,
            None,
        )
        .await;
        assert_eq!(replayed, expected_state);
    }
}

#[tokio::test]
async fn remediation_persist_01_active_finality_remains_eligible_and_terminal() {
    let (mut service, token) = onboarded().await;
    admit_claim(&mut service, &token, "claim-active-final").await;
    assert_eq!(affirmation_count(&service, &token).await, 1);
    assert_eq!(
        apply_lifecycle(
            &mut service,
            &token,
            "final-active-claim",
            "claim-active-final",
            ContributionLifecycleKind::Finality,
            None,
        )
        .await,
        ContributionClaimState::Final
    );
    assert_eq!(affirmation_count(&service, &token).await, 1);
    let dispute = service
        .contribution_dispute_state(&token, "claim-active-final", NOW)
        .await
        .unwrap();
    assert_eq!(dispute.state, ContributionClaimState::Final);
    let refused = service
        .submit_contribution_lifecycle_event(
            &token,
            SubmitLifecycleEventCommand {
                idempotency_key: command_key("reopen-active-final"),
                created_at_unix_seconds: NOW,
                expected_participation_epoch: 1,
                event: ContributionLifecycleEvent {
                    event_id: "reopen-active-final".to_owned(),
                    target_claim_id: "claim-active-final".to_owned(),
                    kind: ContributionLifecycleKind::Revocation,
                    actor: "actor".to_owned(),
                    reason: "reopen".to_owned(),
                    occurred_at_unix_seconds: NOW,
                    replacement_claim_id: None,
                },
            },
            NOW,
        )
        .await;
    assert!(matches!(
        refused,
        Err(ServiceError::ConsumerRefused {
            code: "lifecycle-transition-invalid",
            ..
        })
    ));
}

#[tokio::test]
async fn remediation_persist_01_supersession_cannot_double_count_after_finality() {
    let (mut service, token) = onboarded().await;
    admit_claim(&mut service, &token, "claim-original").await;
    admit_claim(&mut service, &token, "claim-replacement").await;
    assert_eq!(affirmation_count(&service, &token).await, 2);
    assert_eq!(
        apply_lifecycle(
            &mut service,
            &token,
            "supersede-original",
            "claim-original",
            ContributionLifecycleKind::Supersession,
            Some("claim-replacement".to_owned()),
        )
        .await,
        ContributionClaimState::Superseded
    );
    assert_eq!(affirmation_count(&service, &token).await, 1);
    assert_eq!(
        apply_lifecycle(
            &mut service,
            &token,
            "final-superseded-original",
            "claim-original",
            ContributionLifecycleKind::Finality,
            None,
        )
        .await,
        ContributionClaimState::Superseded
    );
    assert_eq!(affirmation_count(&service, &token).await, 1);
    assert_eq!(
        apply_lifecycle(
            &mut service,
            &token,
            "final-replacement",
            "claim-replacement",
            ContributionLifecycleKind::Finality,
            None,
        )
        .await,
        ContributionClaimState::Final
    );
    assert_eq!(affirmation_count(&service, &token).await, 1);
}

#[tokio::test]
async fn remediation_persist_01_restart_preserves_finality_disposition() {
    let store = InMemoryStore::new();
    let mut service = initialized_with(store.clone(), initial_authority()).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-finality-restart",
        81,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("finality-restart"), NOW)
        .await
        .unwrap();
    let token = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "consumer-finality-restart",
        82,
    )
    .await;
    admit_claim(&mut service, &token, "claim-revoked-restart").await;
    admit_claim(&mut service, &token, "claim-active-restart").await;
    admit_claim(&mut service, &token, "claim-disputed-restart").await;
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let admitted_rows = store.list_contribution_records(&operator).await.unwrap();
    assert_eq!(admitted_rows.len(), 3);
    apply_lifecycle(
        &mut service,
        &token,
        "revoke-restart",
        "claim-revoked-restart",
        ContributionLifecycleKind::Revocation,
        None,
    )
    .await;
    let revoked_rows = store.list_contribution_records(&operator).await.unwrap();
    assert_eq!(revoked_rows.len(), 5);
    assert_eq!(&revoked_rows[..3], admitted_rows.as_slice());
    let claim_versions = revoked_rows
        .iter()
        .filter(|row| {
            row.kind == ContributionRecordKind::Claim
                && row.record_key == admitted_rows[0].record_key
        })
        .collect::<Vec<_>>();
    assert_eq!(
        claim_versions.len(),
        2,
        "a lifecycle update appends; it does not overwrite"
    );
    assert_ne!(
        claim_versions[0].record_bytes,
        claim_versions[1].record_bytes
    );
    apply_lifecycle(
        &mut service,
        &token,
        "final-revoked-restart",
        "claim-revoked-restart",
        ContributionLifecycleKind::Finality,
        None,
    )
    .await;
    apply_lifecycle(
        &mut service,
        &token,
        "dispute-restart",
        "claim-disputed-restart",
        ContributionLifecycleKind::Dispute,
        None,
    )
    .await;
    apply_lifecycle(
        &mut service,
        &token,
        "final-disputed-restart",
        "claim-disputed-restart",
        ContributionLifecycleKind::Finality,
        None,
    )
    .await;
    apply_lifecycle(
        &mut service,
        &token,
        "final-active-restart",
        "claim-active-restart",
        ContributionLifecycleKind::Finality,
        None,
    )
    .await;
    assert_eq!(affirmation_count(&service, &token).await, 1);
    let durable_rows = store.list_contribution_records(&operator).await.unwrap();
    drop(service);
    let mut restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    assert_eq!(affirmation_count(&restarted, &token).await, 1);
    let projection = restarted
        .owner_presented_passport_projection(&token, projection_request(), || NOW)
        .await
        .unwrap();
    assert_eq!(projection.counts_by_type["test:affirmation/v1"].disputed, 1);
    let disputed = projection
        .signals
        .iter()
        .find(|signal| signal.claim.claim_id == "claim-disputed-restart")
        .unwrap();
    assert_eq!(disputed.state, ContributionClaimState::Disputed);
    assert!(disputed.finalized);
    assert_eq!(
        restarted
            .contribution_dispute_state(&token, "claim-revoked-restart", NOW)
            .await
            .unwrap()
            .state,
        ContributionClaimState::Revoked
    );
    assert_eq!(
        restarted
            .contribution_dispute_state(&token, "claim-active-restart", NOW)
            .await
            .unwrap()
            .state,
        ContributionClaimState::Final
    );
    let checkpoint = restarted.seal_state().unwrap().to_bytes().unwrap();
    assert_eq!(
        apply_lifecycle(
            &mut restarted,
            &token,
            "final-active-restart",
            "claim-active-restart",
            ContributionLifecycleKind::Finality,
            None,
        )
        .await,
        ContributionClaimState::Final
    );
    assert_eq!(
        store.list_contribution_records(&operator).await.unwrap(),
        durable_rows
    );
    assert_eq!(
        restarted.seal_state().unwrap().to_bytes().unwrap(),
        checkpoint
    );
}

async fn try_lifecycle(
    service: &mut PersistedService<InMemoryStore>,
    token: &str,
    event_id: &str,
    claim_id: &str,
    kind: ContributionLifecycleKind,
    replacement_claim_id: Option<String>,
) -> Result<ContributionClaimState, ServiceError> {
    service
        .submit_contribution_lifecycle_event(
            token,
            SubmitLifecycleEventCommand {
                idempotency_key: command_key(event_id),
                created_at_unix_seconds: NOW,
                expected_participation_epoch: 1,
                event: ContributionLifecycleEvent {
                    event_id: event_id.to_owned(),
                    target_claim_id: claim_id.to_owned(),
                    kind,
                    actor: "actor".to_owned(),
                    reason: "audit".to_owned(),
                    occurred_at_unix_seconds: NOW,
                    replacement_claim_id,
                },
            },
            NOW,
        )
        .await
        .map(|view| view.result.state)
}

fn assert_transition_invalid(outcome: Result<ContributionClaimState, ServiceError>) {
    assert!(
        matches!(
            outcome,
            Err(ServiceError::ConsumerRefused {
                code: "lifecycle-transition-invalid",
                ..
            })
        ),
        "{outcome:?}"
    );
}

/// Projection view of one claim (`None` when it is not disclosed) with the active and disputed
/// counts for the test signal type.
async fn disclosed_state(
    service: &PersistedService<InMemoryStore>,
    token: &str,
    claim_id: &str,
) -> (Option<ContributionClaimState>, u32, u32) {
    let projection = service
        .owner_presented_passport_projection(token, projection_request(), || NOW)
        .await
        .unwrap();
    let (active, disputed) = projection
        .counts_by_type
        .get("test:affirmation/v1")
        .map_or((0, 0), |counts| (counts.active, counts.disputed));
    (
        projection
            .signals
            .iter()
            .find(|signal| signal.claim.claim_id == claim_id)
            .map(|signal| signal.state),
        active,
        disputed,
    )
}

#[tokio::test]
async fn remediation_persist_01_dispute_cannot_resurrect_ineligible_claims() {
    let (mut service, token) = onboarded().await;
    for (label, kind, expected_state) in inactive_lifecycle_cases() {
        if kind == ContributionLifecycleKind::Dispute {
            continue;
        }
        let claim_id = format!("claim-resurrect-{label}");
        admit_claim(&mut service, &token, &claim_id).await;
        let replacement = if kind == ContributionLifecycleKind::Supersession {
            let replacement_id = format!("repl-resurrect-{label}");
            admit_claim(&mut service, &token, &replacement_id).await;
            Some(replacement_id)
        } else {
            None
        };
        assert_eq!(
            apply_lifecycle(
                &mut service,
                &token,
                &format!("inactive-resurrect-{label}"),
                &claim_id,
                kind,
                replacement,
            )
            .await,
            expected_state
        );
        let before = disclosed_state(&service, &token, &claim_id).await;
        assert_eq!(before.0, None, "{expected_state:?} must not be disclosed");
        assert_transition_invalid(
            try_lifecycle(
                &mut service,
                &token,
                &format!("dispute-resurrect-{label}"),
                &claim_id,
                ContributionLifecycleKind::Dispute,
                None,
            )
            .await,
        );
        assert_eq!(
            disclosed_state(&service, &token, &claim_id).await,
            before,
            "a refused Dispute must not disclose or count {expected_state:?}"
        );
        let state = service
            .contribution_dispute_state(&token, &claim_id, NOW)
            .await
            .unwrap();
        assert_eq!(state.state, expected_state);
        assert_eq!(state.lifecycle_event_ids.len(), 1);
    }
    // A claim finalized while active is terminal, so it cannot be disputed either.
    admit_claim(&mut service, &token, "claim-resurrect-final").await;
    apply_lifecycle(
        &mut service,
        &token,
        "final-resurrect",
        "claim-resurrect-final",
        ContributionLifecycleKind::Finality,
        None,
    )
    .await;
    assert_transition_invalid(
        try_lifecycle(
            &mut service,
            &token,
            "dispute-resurrect-final",
            "claim-resurrect-final",
            ContributionLifecycleKind::Dispute,
            None,
        )
        .await,
    );
}

#[tokio::test]
async fn remediation_persist_01_repeat_dispute_is_refused() {
    let (mut service, token) = onboarded().await;
    admit_claim(&mut service, &token, "claim-repeat-dispute").await;
    assert_eq!(
        apply_lifecycle(
            &mut service,
            &token,
            "dispute-once",
            "claim-repeat-dispute",
            ContributionLifecycleKind::Dispute,
            None,
        )
        .await,
        ContributionClaimState::Disputed
    );
    assert_transition_invalid(
        try_lifecycle(
            &mut service,
            &token,
            "dispute-twice",
            "claim-repeat-dispute",
            ContributionLifecycleKind::Dispute,
            None,
        )
        .await,
    );
    let state = service
        .contribution_dispute_state(&token, "claim-repeat-dispute", NOW)
        .await
        .unwrap();
    assert_eq!(state.state, ContributionClaimState::Disputed);
    assert_eq!(state.lifecycle_event_ids, ["dispute-once"]);
    // A disputed claim can still be resolved out of view.
    assert_eq!(
        apply_lifecycle(
            &mut service,
            &token,
            "revoke-after-dispute",
            "claim-repeat-dispute",
            ContributionLifecycleKind::Revocation,
            None,
        )
        .await,
        ContributionClaimState::Revoked
    );
}

#[tokio::test]
async fn remediation_persist_01_supersession_requires_an_eligible_same_subject_replacement() {
    let (mut service, token) = onboarded().await;
    for claim_id in [
        "claim-target",
        "claim-withdrawn-replacement",
        "claim-disputed-replacement",
        "claim-final-replacement",
        "claim-cycle-a",
        "claim-cycle-b",
    ] {
        admit_claim(&mut service, &token, claim_id).await;
    }
    let mut foreign = typed_claim("claim-other-subject");
    foreign.envelope.subject = "other-subject".to_owned();
    service
        .submit_typed_claim(
            &token,
            SubmitTypedClaimCommand {
                idempotency_key: command_key("claim-other-subject-admit"),
                created_at_unix_seconds: NOW,
                expected_participation_epoch: 1,
                claim: foreign,
            },
            NOW,
        )
        .await
        .unwrap();
    apply_lifecycle(
        &mut service,
        &token,
        "withdraw-replacement",
        "claim-withdrawn-replacement",
        ContributionLifecycleKind::Withdrawal,
        None,
    )
    .await;
    apply_lifecycle(
        &mut service,
        &token,
        "dispute-replacement",
        "claim-disputed-replacement",
        ContributionLifecycleKind::Dispute,
        None,
    )
    .await;
    apply_lifecycle(
        &mut service,
        &token,
        "final-replacement-eligible",
        "claim-final-replacement",
        ContributionLifecycleKind::Finality,
        None,
    )
    .await;
    for (label, replacement) in [
        ("withdrawn", "claim-withdrawn-replacement"),
        ("disputed", "claim-disputed-replacement"),
        ("other-subject", "claim-other-subject"),
        ("absent", "claim-never-admitted"),
        ("self", "claim-target"),
    ] {
        assert_transition_invalid(
            try_lifecycle(
                &mut service,
                &token,
                &format!("supersede-by-{label}"),
                "claim-target",
                ContributionLifecycleKind::Supersession,
                Some(replacement.to_owned()),
            )
            .await,
        );
    }
    assert_eq!(
        service
            .contribution_dispute_state(&token, "claim-target", NOW)
            .await
            .unwrap()
            .state,
        ContributionClaimState::Active
    );
    // Cycle: once B is superseded by A, A cannot be superseded by B.
    assert_eq!(
        apply_lifecycle(
            &mut service,
            &token,
            "supersede-b-by-a",
            "claim-cycle-b",
            ContributionLifecycleKind::Supersession,
            Some("claim-cycle-a".to_owned()),
        )
        .await,
        ContributionClaimState::Superseded
    );
    assert_transition_invalid(
        try_lifecycle(
            &mut service,
            &token,
            "supersede-a-by-b",
            "claim-cycle-a",
            ContributionLifecycleKind::Supersession,
            Some("claim-cycle-b".to_owned()),
        )
        .await,
    );
    assert_eq!(
        disclosed_state(&service, &token, "claim-cycle-a").await.0,
        Some(ContributionClaimState::Active)
    );
    // A replacement finalized while active remains eligible.
    assert_eq!(
        apply_lifecycle(
            &mut service,
            &token,
            "supersede-by-final",
            "claim-target",
            ContributionLifecycleKind::Supersession,
            Some("claim-final-replacement".to_owned()),
        )
        .await,
        ContributionClaimState::Superseded
    );
}

#[tokio::test]
async fn lifecycle_history_per_claim_is_bounded() {
    let (mut service, token) = onboarded().await;
    admit_claim(&mut service, &token, "claim-bounded-history").await;
    for index in 0..ratahq_service::consumer::MAX_LIFECYCLE_EVENTS_PER_CLAIM {
        assert_eq!(
            apply_lifecycle(
                &mut service,
                &token,
                &format!("withdraw-bounded-{index:03}"),
                "claim-bounded-history",
                ContributionLifecycleKind::Withdrawal,
                None,
            )
            .await,
            ContributionClaimState::Withdrawn
        );
    }
    let refused = try_lifecycle(
        &mut service,
        &token,
        "withdraw-bounded-overflow",
        "claim-bounded-history",
        ContributionLifecycleKind::Withdrawal,
        None,
    )
    .await;
    assert!(
        matches!(
            refused,
            Err(ServiceError::ConsumerRefused {
                code: "input-bound-exceeded",
                ..
            })
        ),
        "{refused:?}"
    );
    let state = service
        .contribution_dispute_state(&token, "claim-bounded-history", NOW)
        .await
        .unwrap();
    assert_eq!(
        state.lifecycle_event_ids.len(),
        ratahq_service::consumer::MAX_LIFECYCLE_EVENTS_PER_CLAIM
    );
}

#[tokio::test]
async fn lifecycle_identifiers_share_the_claim_id_bound() {
    let (mut service, token) = onboarded().await;
    admit_claim(&mut service, &token, "claim-identifier-bounds").await;
    admit_claim(&mut service, &token, "claim-identifier-replacement").await;
    let long_target = "t".repeat(1100);
    for (label, event_id, target, kind, replacement) in [
        (
            "event-id-129",
            "e".repeat(129),
            "claim-identifier-bounds",
            ContributionLifecycleKind::Dispute,
            None,
        ),
        (
            "target-1100",
            "event-long-target".to_owned(),
            long_target.as_str(),
            ContributionLifecycleKind::Dispute,
            None,
        ),
        (
            "replacement-control",
            "event-control-replacement".to_owned(),
            "claim-identifier-bounds",
            ContributionLifecycleKind::Supersession,
            Some("claim\u{7}replacement".to_owned()),
        ),
        (
            "replacement-129",
            "event-long-replacement".to_owned(),
            "claim-identifier-bounds",
            ContributionLifecycleKind::Supersession,
            Some("r".repeat(129)),
        ),
    ] {
        let refused = service
            .submit_contribution_lifecycle_event(
                &token,
                SubmitLifecycleEventCommand {
                    idempotency_key: command_key(label),
                    created_at_unix_seconds: NOW,
                    expected_participation_epoch: 1,
                    event: ContributionLifecycleEvent {
                        event_id,
                        target_claim_id: target.to_owned(),
                        kind,
                        actor: "actor".to_owned(),
                        reason: "audit".to_owned(),
                        occurred_at_unix_seconds: NOW,
                        replacement_claim_id: replacement,
                    },
                },
                NOW,
            )
            .await;
        assert!(
            matches!(
                refused,
                Err(ServiceError::ConsumerRefused {
                    code: "typed-claim-invalid",
                    ..
                })
            ),
            "{label}: {refused:?}"
        );
    }
    assert!(!service.is_poisoned());
    // The 128-byte boundary itself is accepted.
    assert_eq!(
        apply_lifecycle(
            &mut service,
            &token,
            &"e".repeat(128),
            "claim-identifier-bounds",
            ContributionLifecycleKind::Supersession,
            Some("claim-identifier-replacement".to_owned()),
        )
        .await,
        ContributionClaimState::Superseded
    );
}

#[tokio::test]
async fn operation_read_through_another_kind_is_absent_not_unreadable() {
    let mut service = initialized().await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-wrong-kind",
        91,
    )
    .await;
    let onboarded = service
        .onboard_workload(&manager, onboarding("wrong-kind"), NOW)
        .await
        .unwrap();
    let operation_id = &onboarded.result.operation_id;
    assert!(
        service
            .get_consumer_operation::<ratahq_service::OnboardingResult>(
                &manager,
                operation_id,
                ratahq_service::MANAGEMENT_SCOPE,
                NOW,
            )
            .await
            .unwrap()
            .is_some()
    );
    let wrong_kind = service
        .get_consumer_operation::<ratahq_service::ClientLifecycleResult>(
            &manager,
            operation_id,
            ratahq_service::MANAGEMENT_SCOPE,
            NOW,
        )
        .await;
    assert!(matches!(wrong_kind, Ok(None)), "{wrong_kind:?}");
    assert!(!service.is_poisoned());
}

#[tokio::test]
async fn token_exchange_preverification_is_read_only_and_matches_commit_refusals() {
    let mut service = initialized().await;
    fn request<'a>(client: &'a str, assertion: &'a str) -> ClientAssertionRequest<'a> {
        ClientAssertionRequest {
            client_id: client,
            client_assertion_type: CLIENT_ASSERTION_TYPE,
            client_assertion: assertion,
        }
    }
    let valid = &jwt(MANAGEMENT_CLIENT, "management-key", 11, "preverify-valid");
    let forged = &jwt(MANAGEMENT_CLIENT, "management-key", 99, "preverify-forged");
    let wrong_kid = &jwt(MANAGEMENT_CLIENT, "other-key", 11, "preverify-kid");
    let checkpoint = service.seal_state().unwrap().to_bytes().unwrap();
    for (label, candidate, at) in [
        ("forged", request(MANAGEMENT_CLIENT, forged), NOW),
        ("wrong-kid", request(MANAGEMENT_CLIENT, wrong_kid), NOW),
        (
            "unknown-client",
            request("client-never-registered", valid),
            NOW,
        ),
        ("malformed", request(MANAGEMENT_CLIENT, "not.a.jwt"), NOW),
        ("expired", request(MANAGEMENT_CLIENT, valid), NOW + 121),
    ] {
        let refused = service.preverify_client_assertion(candidate, at);
        assert!(
            matches!(refused, Err(ServiceError::ClientAuth(_))),
            "{label}: {refused:?}"
        );
    }
    service
        .preverify_client_assertion(request(MANAGEMENT_CLIENT, valid), NOW)
        .unwrap();
    // Pre-verification consumed nothing: the sealed state is byte-identical and the same
    // assertion still exchanges exactly once.
    assert_eq!(
        service.seal_state().unwrap().to_bytes().unwrap(),
        checkpoint
    );
    service
        .commit(|owner| {
            owner.exchange_client_assertion(
                request(MANAGEMENT_CLIENT, valid),
                TokenEntropy::from_csprng([93; 32]).unwrap(),
                NOW,
            )
        })
        .await
        .unwrap();
    assert!(matches!(
        service.preverify_client_assertion(request(MANAGEMENT_CLIENT, valid), NOW),
        Err(ServiceError::ClientAuth(
            ratahq_service::client_auth::ClientAuthError::AssertionReplay
        ))
    ));
    // The replay record expires with the assertion, exactly as the committed purge treats it.
    assert!(matches!(
        service.preverify_client_assertion(request(MANAGEMENT_CLIENT, valid), NOW + 121),
        Err(ServiceError::ClientAuth(
            ratahq_service::client_auth::ClientAuthError::InvalidAssertionTime
        ))
    ));
}

const APPLICANT_APPLICATION: &str = "application-applicant";
const APPLICANT_CLIENT: &str = "client-application-applicant";
const APPLICANT_WORKLOAD: &str = "workload-application-applicant";
const APPLICANT_SEED: u8 = 21;

fn filing(key: &str) -> RegistrationFilingCommand {
    RegistrationFilingCommand {
        idempotency_key: format!("test_{key:_<22}"),
        created_at_unix_seconds: NOW,
        application_id: APPLICANT_APPLICATION.to_owned(),
        key_id: "applicant-key".to_owned(),
        verifying_key: signing_key(APPLICANT_SEED).verifying_key().to_bytes(),
        contact: "carol@example.test".to_owned(),
        subjects: vec!["carol".to_owned(), "dave".to_owned()],
    }
}

fn applicant_decision(
    key: &str,
    request_id: &str,
    decision: RegistrationDecision,
    reason: Option<&str>,
) -> RegistrationDecisionCommand {
    RegistrationDecisionCommand {
        idempotency_key: format!("test_{key:_<22}"),
        created_at_unix_seconds: NOW,
        request_id: request_id.to_owned(),
        decision,
        reason: reason.map(str::to_owned),
        // The persistence layer fills the service operator; the request never carries it.
        operator_principal: String::new(),
    }
}

fn applicant_evidence(subject: &str) -> SignedControlReceipt {
    let content = ControlReceiptContent {
        issuer: IssuerId::new("issuer-application-applicant").unwrap(),
        subject: SubjectId::new(subject).unwrap(),
        evidence_epoch: EvidenceEpochId::new("evidence-application-applicant-v1").unwrap(),
        policy_scope: PolicyScopeId::new("policy-application-applicant-v1").unwrap(),
        asserted_control: AssertedControl::Independent,
    };
    let signature = signing_key(APPLICANT_SEED).sign(&content.signing_message());
    SignedControlReceipt {
        content,
        signature_hex: signature
            .to_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect(),
    }
}

fn applicant_submission(key: &str, subjects: &[&str], evidence: bool) -> ConsumerSubmissionCommand {
    ConsumerSubmissionCommand {
        idempotency_key: format!("test_{key:_<22}"),
        created_at_unix_seconds: NOW,
        expected_grant_epoch: 1,
        snapshot: SnapshotInput {
            snapshot_epoch: SnapshotEpoch::new("snapshot-applicant-v1").unwrap(),
            subjects: subjects
                .iter()
                .map(|subject| SubjectId::new(*subject).unwrap())
                .collect(),
            anchors: vec![AnchorDesignation {
                subject: SubjectId::new(subjects[0]).unwrap(),
                raw_weight: Rational::new(1, 1),
            }],
            observations: vec![Observation {
                source: SubjectId::new(subjects[0]).unwrap(),
                target: SubjectId::new(subjects[subjects.len() - 1]).unwrap(),
                dependency: ratahq_engine::DependencyId::new("dependency-one").unwrap(),
                affirmative: 3,
                adverse: 1,
            }],
            display: DisplayAnnex::default(),
        },
        evidence: if evidence {
            subjects
                .iter()
                .map(|subject| applicant_evidence(subject))
                .collect()
        } else {
            Vec::new()
        },
    }
}

async fn applicant_token(service: &mut PersistedService<InMemoryStore>, jti: &str) -> String {
    token(
        service,
        APPLICANT_CLIENT,
        "applicant-key",
        APPLICANT_SEED,
        jti,
        62,
    )
    .await
}

#[tokio::test]
async fn registration_file_approve_first_call() {
    let (mut service, consumer) = onboarded().await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-reg-approve",
        61,
    )
    .await;
    let filed = service
        .file_registration_request(&consumer, filing("file-approve-one"), NOW)
        .await
        .unwrap();
    assert_eq!(filed.result.application_id, APPLICANT_APPLICATION);
    assert_eq!(filed.result.status, "pending");
    assert_eq!(filed.result.request_id, filed.result.operation_id);

    let view = service
        .registration_request(&manager, &filed.result.request_id, NOW)
        .await
        .unwrap();
    assert_eq!(view.status, "pending");
    assert_eq!(view.subjects, vec!["carol".to_owned(), "dave".to_owned()]);
    let pending = service
        .registration_requests(&manager, "pending", NOW)
        .await
        .unwrap();
    assert_eq!(pending.requests.len(), 1);

    let approve = applicant_decision(
        "approve-one",
        &filed.result.request_id,
        RegistrationDecision::Approve,
        None,
    );
    let decided = service
        .decide_registration_request(&manager, approve, NOW)
        .await
        .unwrap();
    assert_eq!(decided.result.decision, "approved");
    assert_eq!(decided.result.client_id.as_deref(), Some(APPLICANT_CLIENT));
    assert_eq!(
        decided.result.workload_id.as_deref(),
        Some(APPLICANT_WORKLOAD)
    );
    assert_eq!(decided.result.tenant_id.as_deref(), Some(TENANT));

    // The approved credential authenticates and files its first claim.
    let applicant = applicant_token(&mut service, "applicant-one").await;
    admit_claim(&mut service, &applicant, "claim-applicant-one").await;
    assert_eq!(affirmation_count(&service, &applicant).await, 1);

    // The seeded roster and applicant-key admission policy admit trust input for the
    // requested subjects.
    let trust = service
        .submit_trust_input(
            &applicant,
            applicant_submission("trust-one", &["carol", "dave"], true),
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(trust.result.application_id, APPLICANT_APPLICATION);

    // Subjects outside the approved request fail closed.
    let refused = service
        .submit_trust_input(
            &applicant,
            applicant_submission("trust-two", &["carol", "mallory"], true),
            NOW,
        )
        .await
        .unwrap_err();
    assert!(matches!(
        refused,
        ServiceError::ConsumerRefused {
            code: "admission-policy-absent",
            ..
        }
    ));
}

#[tokio::test]
async fn registration_management_is_scoped_before_decisions_and_receipt_replay() {
    let store = InMemoryStore::new_with_clock(NOW);
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let mut authority = initial_authority();
    let mut secondary = second_tenant_package();
    secondary.grant.scopes.push("management-onboard".to_owned());
    authority.approved_packages.push(secondary);
    let mut service = initialized_with(store.clone(), authority).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "scoped-manager",
        201,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("scoped-onboard"), NOW)
        .await
        .unwrap();
    service
        .onboard_workload(
            &manager,
            ManagementOnboardingCommand {
                idempotency_key: "scoped-secondary-onboard-01".to_owned(),
                created_at_unix_seconds: NOW,
                application_id: "application-secondary".to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    let consumer = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "scoped-consumer",
        202,
    )
    .await;
    let secondary = token(
        &mut service,
        "client-secondary",
        "secondary-key",
        16,
        "scoped-secondary",
        203,
    )
    .await;
    let own = service
        .file_registration_request(&consumer, filing("scoped-own"), NOW)
        .await
        .unwrap();
    let own_command = applicant_decision(
        "scoped-own-refuse",
        &own.result.request_id,
        RegistrationDecision::Refuse,
        Some("own tenant ruling"),
    );
    service
        .decide_registration_request(&manager, own_command.clone(), NOW)
        .await
        .unwrap();

    for (label, ruling) in [
        ("approve", RegistrationDecision::Approve),
        ("refuse", RegistrationDecision::Refuse),
    ] {
        let mut command = filing(&format!("scoped-{label}"));
        command.application_id = format!("application-secondary-{label}");
        let filed = service
            .file_registration_request(&secondary, command, NOW)
            .await
            .unwrap();
        let request_id = &filed.result.request_id;
        let before = store.get_service_snapshot(&operator).await.unwrap();
        let receipts = store
            .list_operations_for_history_backfill(&operator, None, None, 100)
            .await
            .unwrap();
        let archive = store
            .get_registration_archive(&operator, request_id)
            .await
            .unwrap();
        let history_query = |tenant: &str| ratahq_store::BusinessHistoryQuery {
            scope: ratahq_store::HistoryScope::Tenant {
                tenant_id: tenant.to_owned(),
            },
            cursor_position: None,
            upper_revision: None,
            limit: 100,
            kind: None,
            state: None,
            from_unix_seconds: None,
            to_unix_seconds: None,
            identifier: None,
            retention_before_unix_seconds: 0,
        };
        let histories = [
            store
                .business_history(&operator, &history_query(TENANT))
                .await
                .unwrap(),
            store
                .business_history(&operator, &history_query("tenant-secondary"))
                .await
                .unwrap(),
        ];
        assert!(matches!(
            service
                .registration_request(&manager, request_id, NOW)
                .await,
            Err(ServiceError::ConsumerRefused {
                code: "registration-request-not-found",
                ..
            })
        ));
        for status in ["pending", "approved", "refused", "all"] {
            let list = service
                .registration_requests(&manager, status, NOW)
                .await
                .unwrap();
            assert!(
                list.requests
                    .iter()
                    .all(|request| request.request_id == own.result.request_id)
            );
        }
        for decision in [RegistrationDecision::Approve, RegistrationDecision::Refuse] {
            // A key with an existing own-tenant receipt must not bypass target authorization,
            // even to produce an idempotency conflict instead of the uniform not-found.
            for key in ["scoped-foreign-denied", "scoped-own-refuse"] {
                assert!(matches!(
                    service
                        .decide_registration_request(
                            &manager,
                            applicant_decision(key, request_id, decision, Some("foreign ruling")),
                            NOW
                        )
                        .await,
                    Err(ServiceError::ConsumerRefused {
                        code: "registration-request-not-found",
                        ..
                    })
                ));
            }
        }
        assert_eq!(store.get_service_snapshot(&operator).await.unwrap(), before);
        assert_eq!(
            store
                .list_operations_for_history_backfill(&operator, None, None, 100)
                .await
                .unwrap(),
            receipts
        );
        assert_eq!(
            store
                .get_registration_archive(&operator, request_id)
                .await
                .unwrap(),
            archive
        );
        assert_eq!(
            store
                .business_history(&operator, &history_query(TENANT))
                .await
                .unwrap(),
            histories[0]
        );
        assert_eq!(
            store
                .business_history(&operator, &history_query("tenant-secondary"))
                .await
                .unwrap(),
            histories[1]
        );

        let owner_command = applicant_decision(
            &format!("scoped-owner-{label}"),
            request_id,
            ruling,
            Some("owner ruling"),
        );
        let decided = service
            .decide_registration_request(&secondary, owner_command.clone(), NOW)
            .await
            .unwrap();
        let mut retry = owner_command.clone();
        retry.created_at_unix_seconds += 1;
        let revision = service.revision();
        assert_eq!(
            service
                .decide_registration_request(&secondary, retry, NOW)
                .await
                .unwrap()
                .result_bytes,
            decided.result_bytes
        );
        assert_eq!(service.revision(), revision);
        assert_eq!(
            service
                .registration_request(&secondary, request_id, NOW)
                .await
                .unwrap()
                .status,
            if ruling == RegistrationDecision::Approve {
                "approved"
            } else {
                "refused"
            }
        );
        let mut convergent = owner_command.clone();
        convergent.idempotency_key = format!("scoped-convergent-{label}-01");
        let revision = service.revision();
        assert!(matches!(
            service
                .decide_registration_request(&manager, convergent, NOW)
                .await,
            Err(ServiceError::ConsumerRefused {
                code: "registration-request-not-found",
                ..
            })
        ));
        assert_eq!(service.revision(), revision);

        // Simulate a matching receipt retained from the former cross-tenant refusal or
        // convergent-decision bug. It must be inaccessible after a clean restart.
        let mut legacy = store
            .get_operation_by_id(&operator, &decided.result.operation_id)
            .await
            .unwrap()
            .unwrap();
        legacy.key.client_id = MANAGEMENT_CLIENT.to_owned();
        legacy.key.application_id = MANAGEMENT_APPLICATION.to_owned();
        legacy.key.tenant_id = TENANT.to_owned();
        legacy.operation_id = format!("legacy-cross-tenant-{label}");
        let mut fingerprint_command = owner_command.clone();
        fingerprint_command.operator_principal = OPERATOR.to_owned();
        legacy.semantic_fingerprint_sha256 = format!(
            "sha256:{:x}",
            Sha256::digest(serde_json::to_vec(&fingerprint_command).unwrap())
        );
        let snapshot = store
            .get_service_snapshot(&operator)
            .await
            .unwrap()
            .unwrap();
        let legacy_snapshot = ratahq_store::SealedServiceSnapshot {
            snapshot_bytes: service
                .service()
                .seal(ratahq_store::SnapshotRevision(snapshot.revision.0 + 1))
                .unwrap()
                .to_bytes()
                .unwrap(),
        };
        store
            .put_service_snapshot_and_operation(
                &operator,
                ServiceOperationWrite {
                    snapshot: &legacy_snapshot,
                    expected: snapshot.revision,
                    operation: &legacy,
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
            )
            .await
            .unwrap();
        drop(service);
        service = PersistedService::start(config(), store.clone())
            .await
            .unwrap();
        let before = store.get_service_snapshot(&operator).await.unwrap();
        assert!(matches!(
            service
                .decide_registration_request(&manager, owner_command, NOW)
                .await,
            Err(ServiceError::ConsumerRefused {
                code: "registration-request-not-found",
                ..
            })
        ));
        assert_eq!(store.get_service_snapshot(&operator).await.unwrap(), before);
        assert_eq!(
            store.get_operation(&operator, &legacy.key).await.unwrap(),
            Some(legacy)
        );
    }
}

#[tokio::test]
async fn registration_refuse_records_reason_and_conflicts() {
    let (mut service, consumer) = onboarded().await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-reg-refuse",
        63,
    )
    .await;
    let filed = service
        .file_registration_request(&consumer, filing("file-refuse-one"), NOW)
        .await
        .unwrap();

    let missing_reason = applicant_decision(
        "refuse-no-reason",
        &filed.result.request_id,
        RegistrationDecision::Refuse,
        None,
    );
    assert!(matches!(
        service
            .decide_registration_request(&manager, missing_reason, NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "registration-decision-invalid",
            ..
        })
    ));

    let refuse = applicant_decision(
        "refuse-one",
        &filed.result.request_id,
        RegistrationDecision::Refuse,
        Some("applicant unreachable at contact"),
    );
    let refused = service
        .decide_registration_request(&manager, refuse, NOW)
        .await
        .unwrap();
    assert_eq!(refused.result.decision, "refused");
    assert!(refused.result.client_id.is_none());

    // Approving a refused request conflicts; refusing again converges on the original ruling.
    let late_approve = applicant_decision(
        "late-approve",
        &filed.result.request_id,
        RegistrationDecision::Approve,
        None,
    );
    assert!(matches!(
        service
            .decide_registration_request(&manager, late_approve, NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "registration-decision-conflict",
            ..
        })
    ));
    let repeat_refuse = applicant_decision(
        "repeat-refuse",
        &filed.result.request_id,
        RegistrationDecision::Refuse,
        Some("applicant unreachable at contact"),
    );
    let converged = service
        .decide_registration_request(&manager, repeat_refuse, NOW)
        .await
        .unwrap();
    assert_eq!(converged.result.decision, "refused");
    assert_eq!(converged.result.operation_id, refused.result.operation_id);
}

#[tokio::test]
async fn registration_filing_conflicts_and_rechecks_at_decision() {
    let (mut service, consumer) = onboarded().await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-reg-conflict",
        64,
    )
    .await;
    let filed = service
        .file_registration_request(&consumer, filing("file-conflict-one"), NOW)
        .await
        .unwrap();

    // A second pending filing for the same application refuses.
    assert!(matches!(
        service
            .file_registration_request(&consumer, filing("file-conflict-two"), NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "registration-request-pending",
            ..
        })
    ));

    // Filing for an already onboarded application refuses.
    let mut onboarded_filing = filing("file-onboarded");
    onboarded_filing.application_id = CONSUMER_APPLICATION.to_owned();
    assert!(matches!(
        service
            .file_registration_request(&consumer, onboarded_filing, NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "application-already-registered",
            ..
        })
    ));

    // Approving twice converges on the original ruling; the application stays registered.
    let approve = applicant_decision(
        "approve-conflict",
        &filed.result.request_id,
        RegistrationDecision::Approve,
        None,
    );
    let decided = service
        .decide_registration_request(&manager, approve, NOW)
        .await
        .unwrap();
    let repeat_approve = applicant_decision(
        "approve-repeat",
        &filed.result.request_id,
        RegistrationDecision::Approve,
        Some("second look, same outcome"),
    );
    let converged = service
        .decide_registration_request(&manager, repeat_approve, NOW)
        .await
        .unwrap();
    assert_eq!(converged.result.decision, "approved");
    assert_eq!(converged.result.operation_id, decided.result.operation_id);
    assert!(matches!(
        service
            .file_registration_request(&consumer, filing("file-after-approve"), NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "application-already-registered",
            ..
        })
    ));
}

#[tokio::test]
async fn registration_filing_validates_applicant_input() {
    let (mut service, consumer) = onboarded().await;
    let invalid_key = (0_u8..=u8::MAX)
        .map(|byte| [byte; 32])
        .find(|candidate| VerifyingKey::from_bytes(candidate).is_err())
        .unwrap();
    for label in [
        "empty-app",
        "long-app",
        "bad-key-id",
        "bad-key",
        "empty-contact",
        "no-subjects",
        "dup-subjects",
        "bad-subject",
    ] {
        let mut command = filing(label);
        match label {
            "empty-app" => command.application_id.clear(),
            "long-app" => {
                command.application_id = format!("application-{}", "a".repeat(64));
            }
            "bad-key-id" => command.key_id = "-bad".to_owned(),
            "bad-key" => command.verifying_key = invalid_key,
            "empty-contact" => command.contact.clear(),
            "no-subjects" => command.subjects.clear(),
            "dup-subjects" => {
                command.subjects = vec!["carol".to_owned(), "carol".to_owned()];
            }
            _ => command.subjects = vec!["-bad".to_owned()],
        }
        assert!(
            matches!(
                service
                    .file_registration_request(&consumer, command, NOW)
                    .await,
                Err(ServiceError::ConsumerRefused {
                    code: "registration-request-invalid",
                    ..
                })
            ),
            "filing case {label} must refuse"
        );
    }
    let mut too_many = filing("too-many-subjects");
    too_many.subjects = (0..9).map(|index| format!("subject-{index}")).collect();
    assert!(matches!(
        service
            .file_registration_request(&consumer, too_many, NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "registration-request-invalid",
            ..
        })
    ));
}

#[tokio::test]
async fn registration_queue_exhausted_at_capacity() {
    let (mut service, consumer) = onboarded().await;
    for index in 0..100 {
        let mut command = filing(&format!("file-cap-{index:03}"));
        command.application_id = format!("application-cap-{index:03}");
        service
            .file_registration_request(&consumer, command, NOW)
            .await
            .unwrap();
    }
    let mut overflow = filing("file-cap-overflow");
    overflow.application_id = "application-cap-overflow".to_owned();
    assert!(matches!(
        service
            .file_registration_request(&consumer, overflow, NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "registration-queue-exhausted",
            ..
        })
    ));
}

async fn token_at(
    service: &mut PersistedService<InMemoryStore>,
    client: &'static str,
    kid: &'static str,
    seed: u8,
    jti: &str,
    entropy: u8,
    now: u64,
) -> String {
    let assertion = jwt_at(client, kid, seed, jti, now);
    service
        .commit(|service| {
            service.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: client,
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &assertion,
                },
                TokenEntropy::from_csprng([entropy; 32]).unwrap(),
                now,
            )
        })
        .await
        .unwrap()
        .access_token
}

/// The shared fixture's credentials last an hour; the lapse test needs them past seven days.
async fn onboarded_for(lifetime: u64) -> (PersistedService<InMemoryStore>, String) {
    let expires_at = NOW + lifetime;
    let mut config = config();
    config.local_genesis_approval = Some(
        LocalGenesisApproval::new(
            AttemptId::new("attempt-consumer-path").unwrap(),
            &plan_expiring(expires_at),
        )
        .unwrap(),
    );
    let mut service = PersistedService::start(config, InMemoryStore::new())
        .await
        .unwrap();
    service
        .genesis(
            plan_expiring(expires_at),
            AttemptId::new("attempt-consumer-path").unwrap(),
            UnixSeconds(NOW),
        )
        .await
        .unwrap();
    let mut authority = initial_authority();
    authority.grant.expires_at = expires_at;
    for package in &mut authority.approved_packages {
        package.grant.expires_at = expires_at;
        package.application_credential_expires_at = expires_at;
    }
    service
        .commit(|service| service.install_initial_management_authority(authority))
        .await
        .unwrap();
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-long",
        74,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("onboard-long"), NOW)
        .await
        .unwrap();
    let consumer = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "consumer-long",
        75,
    )
    .await;
    (service, consumer)
}

/// Pending requests lapse after seven days: a queue filled by one burst refuses until then,
/// and at the lapse the stale requests stop counting, vanish from reads, cannot be decided,
/// and no longer block refiling their application.
#[tokio::test]
async fn registration_queue_capacity_frees_when_pending_requests_lapse() {
    const TTL: u64 = 7 * 24 * 60 * 60;
    let (mut service, consumer) = onboarded_for(TTL + 3_600).await;
    let mut first_request_id = String::new();
    for index in 0..100 {
        let mut command = filing(&format!("lapse-cap-{index:03}"));
        command.application_id = format!("application-lapse-{index:03}");
        let filed = service
            .file_registration_request(&consumer, command, NOW)
            .await
            .unwrap();
        if index == 0 {
            first_request_id = filed.result.request_id;
        }
    }

    let before = NOW + TTL - 1;
    let consumer = token_at(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "consumer-lapse-before",
        71,
        before,
    )
    .await;
    let mut overflow = filing("lapse-overflow-early");
    overflow.created_at_unix_seconds = before;
    overflow.application_id = "application-lapse-late".to_owned();
    assert!(matches!(
        service
            .file_registration_request(&consumer, overflow, before)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "registration-queue-exhausted",
            ..
        })
    ));

    let lapse = NOW + TTL;
    let consumer = token_at(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "consumer-lapse-at",
        72,
        lapse,
    )
    .await;
    let manager = token_at(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-lapse-at",
        73,
        lapse,
    )
    .await;
    // Reads already hide lapsed requests before any write prunes them.
    let pending = service
        .registration_requests(&manager, "pending", lapse)
        .await
        .unwrap();
    assert!(pending.requests.is_empty());
    assert!(matches!(
        service
            .registration_request(&manager, &first_request_id, lapse)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "registration-request-not-found",
            ..
        })
    ));

    let mut admitted = filing("lapse-overflow-late");
    admitted.created_at_unix_seconds = lapse;
    admitted.application_id = "application-lapse-late".to_owned();
    let admitted = service
        .file_registration_request(&consumer, admitted, lapse)
        .await
        .unwrap();
    // The lapsed request's application may file again.
    let mut refiled = filing("lapse-refile-000");
    refiled.created_at_unix_seconds = lapse;
    refiled.application_id = "application-lapse-000".to_owned();
    let refiled = service
        .file_registration_request(&consumer, refiled, lapse)
        .await
        .unwrap();

    let pending = service
        .registration_requests(&manager, "all", lapse)
        .await
        .unwrap();
    let mut ids = pending
        .requests
        .iter()
        .map(|request| request.request_id.clone())
        .collect::<Vec<_>>();
    ids.sort();
    let mut expected = vec![admitted.result.request_id, refiled.result.request_id];
    expected.sort();
    assert_eq!(ids, expected);

    let mut decision = applicant_decision(
        "lapse-decide-old",
        &first_request_id,
        RegistrationDecision::Refuse,
        Some("stale"),
    );
    decision.created_at_unix_seconds = lapse;
    assert!(matches!(
        service
            .decide_registration_request(&manager, decision, lapse)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "registration-request-not-found",
            ..
        })
    ));
}

#[tokio::test]
async fn registration_management_plane_requires_management_scope() {
    let (mut service, consumer) = onboarded().await;
    let filed = service
        .file_registration_request(&consumer, filing("file-scope-one"), NOW)
        .await
        .unwrap();

    // A submission-scoped workload can file but cannot read or decide the queue.
    for outcome in [
        service
            .registration_requests(&consumer, "pending", NOW)
            .await
            .map(|_| ()),
        service
            .registration_request(&consumer, &filed.result.request_id, NOW)
            .await
            .map(|_| ()),
        service
            .decide_registration_request(
                &consumer,
                applicant_decision(
                    "scope-decide",
                    &filed.result.request_id,
                    RegistrationDecision::Approve,
                    None,
                ),
                NOW,
            )
            .await
            .map(|_| ()),
    ] {
        assert!(matches!(
            outcome,
            Err(ServiceError::ClientAuth(ClientAuthError::InsufficientScope))
        ));
    }

    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-reg-scope",
        65,
    )
    .await;
    assert!(matches!(
        service
            .registration_request(&manager, "request-unknown-identifier", NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "registration-request-not-found",
            ..
        })
    ));
    let bad_id = applicant_decision("scope-bad-id", "-bad", RegistrationDecision::Approve, None);
    assert!(matches!(
        service
            .decide_registration_request(&manager, bad_id, NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "registration-decision-invalid",
            ..
        })
    ));
}

fn jwt_at(client: &str, kid: &str, seed: u8, jti: &str, issued_at: u64) -> String {
    let header = format!(r#"{{"alg":"EdDSA","kid":"{kid}","typ":"JWT"}}"#);
    let claims = format!(
        r#"{{"iss":"{client}","sub":"{client}","aud":"https://api.ratahq.test/v1/token","iat":{issued_at},"exp":{},"jti":"{jti}"}}"#,
        issued_at + 120
    );
    let header = base64url(header.as_bytes());
    let claims = base64url(claims.as_bytes());
    let input = format!("{header}.{claims}");
    let signature = signing_key(seed).sign(input.as_bytes());
    format!("{input}.{}", base64url(&signature.to_bytes()))
}

/// The store purges expired operations in amortized batches, so a row past the replay
/// horizon can outlive it. The service serves such a row as absent: a read by id finds
/// nothing, and an exact retry meets the staleness bound instead of replaying.
#[tokio::test]
async fn expired_operation_rows_are_absent_before_the_purge_reaches_them() {
    let store = InMemoryStore::new();
    let mut service = initialized_with(store.clone(), initial_authority()).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-expiry",
        43,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("onboard-expiry"), NOW)
        .await
        .unwrap();
    let consumer = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "consumer-expiry",
        44,
    )
    .await;
    let original = service
        .submit_trust_input(&consumer, submission("expiry"), NOW)
        .await
        .unwrap();

    // One second past the 610-second replay horizon, under a token minted then.
    let later = NOW + 611;
    let assertion = jwt_at(CONSUMER_CLIENT, "consumer-key", 12, "consumer-late", later);
    let late = service
        .commit(|service| {
            service.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: CONSUMER_CLIENT,
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &assertion,
                },
                TokenEntropy::from_csprng([45; 32]).unwrap(),
                later,
            )
        })
        .await
        .unwrap()
        .access_token;

    // No operation commit has run since, so the expired row is still stored.
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    assert!(
        store
            .get_operation_by_id(&operator, &original.result.operation_id)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        service
            .get_consumer_operation::<ratahq_service::TrustResult>(
                &late,
                &original.result.operation_id,
                "trust-submit",
                later,
            )
            .await
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        service.submit_trust_input(&late, submission("expiry"), later).await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "idempotency-window-stale"
    ));
    // The receipt has expired, so this fresh timestamp is a new semantic generation under the
    // same scoped key. Its operation/history identity must differ from the retained generation.
    let mut reused = submission("expiry");
    reused.created_at_unix_seconds = later;
    let fresh = service
        .submit_trust_input(&late, reused, later)
        .await
        .unwrap();
    assert_ne!(original.result.operation_id, fresh.result.operation_id);
    assert!(!service.is_poisoned());
    assert!(
        service
            .get_consumer_operation::<ratahq_service::TrustResult>(
                &late,
                &fresh.result.operation_id,
                "trust-submit",
                later,
            )
            .await
            .unwrap()
            .is_some()
    );
    let history = service
        .consumer_business_history(
            &late,
            BusinessHistoryRequest {
                limit: Some(20),
                ..BusinessHistoryRequest::default()
            },
            later,
        )
        .await
        .unwrap();
    let operation_ids: BTreeSet<_> = history
        .events
        .iter()
        .filter(|event| event.kind == BusinessEventKind::ClaimSubmitted)
        .filter_map(|event| event.operation_id.as_deref())
        .collect();
    assert!(operation_ids.contains(original.result.operation_id.as_str()));
    assert!(operation_ids.contains(fresh.result.operation_id.as_str()));
    assert_eq!(operation_ids.len(), 2);

    // The new receipt binds the reused key to this generation. A changed payload under that
    // retained receipt is a regular 409 and leaves the service ready for the next fresh key.
    let mut changed = submission("expiry");
    changed.created_at_unix_seconds = later;
    changed.snapshot.observations[0].affirmative = 4;
    let revision_before_conflict = service.revision();
    assert!(matches!(
        service.submit_trust_input(&late, changed, later).await,
        Err(ServiceError::ConsumerRefused {
            code: "idempotency-conflict",
            ..
        })
    ));
    assert_eq!(service.revision(), revision_before_conflict);
    assert!(!service.is_poisoned());

    let mut unrelated = submission("after-expiry");
    unrelated.created_at_unix_seconds = later;
    let unrelated_result = service
        .submit_trust_input(&late, unrelated, later)
        .await
        .unwrap();
    assert!(!service.is_poisoned());
    assert_ne!(
        fresh.result.operation_id,
        unrelated_result.result.operation_id
    );
}
