#![allow(clippy::unwrap_used)]

mod common;

#[path = "consumer_service_journey/membership_enrolment.rs"]
mod membership_enrolment;

use std::collections::BTreeSet;
use std::sync::OnceLock;

use base64::Engine as _;
use common::{quota_with, signing_key};
use ed25519_dalek::{Signer, VerifyingKey};
use ratahq_engine::OperatorPrincipal;
use ratahq_identity::HandleDerivationKey;
use ratahq_service::{
    AffectedParties, ApplicationActivationDecision, ApplicationLifecycleAction,
    ApplicationLifecycleCommand, ApprovedConsumerPackage, BusinessHistoryRequest,
    ClientLifecycleAction, ClientLifecycleCommand, ContributionClaimState, ContributionClaimType,
    ContributionEvidenceKind, ContributionLifecycleEvent, ContributionLifecycleKind,
    ContributionOrigin, ContributionPeriod, ContributionPurpose, ContributionSensitivity,
    IdentityMembershipProvisioning, InitialManagementAuthority, LocalGenesisApproval,
    ManagementOnboardingCommand, OwnerPresentedProjectionRequest, PersistedService,
    RegistrationDecision, RegistrationDecisionCommand, RegistrationFilingCommand, RetentionPolicy,
    ServiceConfig, ServiceError, SubmitLifecycleEventCommand, SubmitTypedClaimCommand,
    TestimonyVantage, TypedClaimResult, UnstampedContributionClaimEnvelope, UnstampedTypedClaim,
    client_auth::{
        CLIENT_ASSERTION_TYPE, ClientAssertionRequest, ClientAuthError, RegisteredWorkloadClient,
        TokenEntropy, WorkloadGrant,
    },
    custody::CustodyMaterial,
    service::InstanceId,
};
use ratahq_store::{
    BusinessEventKind, ContributionLedgerStore, ContributionRecordKind, InMemoryStore,
    ServiceStateStore,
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
    plan_with(None, NOW + 10_000)
}

/// As the shipped setup records it: the operator's credential ends too.
fn plan_expiring(expires_at: u64) -> GenesisRegistryPlan {
    plan_with(Some(UnixSeconds(expires_at)), expires_at)
}

fn plan_with(credential_expires_at: Option<UnixSeconds>, expires_at: u64) -> GenesisRegistryPlan {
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
        credential_expires_at,
        UnixSeconds(expires_at),
    )
    .unwrap()
}

fn config() -> ServiceConfig {
    ServiceConfig {
        operator: OperatorPrincipal::new(OPERATOR).unwrap(),
        instance_id: InstanceId::new("instance-consumer-path").unwrap(),
        local_genesis_approval: Some(
            LocalGenesisApproval::new(AttemptId::new("attempt-consumer-path").unwrap(), &plan())
                .unwrap(),
        ),
        handle_key: HandleDerivationKey::new("consumer-path-handle-key").unwrap(),
        custody: CustodyMaterial {
            history_cursor_secret: [4; 32],
            state_binding: [5; 32],
            evidence: ratahq_service::EvidenceCustodyMaterial::default(),
            authority_integrity: Some([0xa1; 32]),
            provider_client_secrets: Vec::new(),
        },
        contextual_evidence: ratahq_service::ContextualEvidenceCatalog::default(),
    }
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
            max_live_assertions_per_client:
                ratahq_service::client_auth::DEFAULT_MAX_LIVE_ASSERTIONS_PER_CLIENT,
            max_live_tokens_per_client:
                ratahq_service::client_auth::DEFAULT_MAX_LIVE_TOKENS_PER_CLIENT,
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
    let subject = provision_member(&mut service, "subject", CONSUMER_APPLICATION, TENANT).await;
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
            .submit_typed_claim(
                &old_token,
                claim_command("old-token", "claim-old-token", &subject),
                NOW
            )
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
    admit_claim_as(&mut service, &new_token, "claim-new-token", &subject).await;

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
    // A disabled client has no further lifecycle, so its history never holds a rotation that
    // could not take effect.
    let mut rotate_disabled = lifecycle_command(
        "rotate-disabled-consumer",
        ClientLifecycleAction::RotateKey {
            key_id: "consumer-key-v3".to_owned(),
            verifying_key: signing_key(14).verifying_key().to_bytes(),
        },
    );
    rotate_disabled.expected_client_epoch = 2;
    rotate_disabled.expected_key_epoch = 2;
    rotate_disabled.expected_grant_epoch = 2;
    assert!(matches!(
        service
            .manage_client_lifecycle(&manager, rotate_disabled, NOW)
            .await,
        Err(ServiceError::ClientAuth(ClientAuthError::AuthorityRevoked))
    ));
    assert!(matches!(
        service
            .submit_typed_claim(
                &new_token,
                claim_command("revoked-token", "claim-revoked-token", &subject),
                NOW
            )
            .await,
        Err(ServiceError::ClientAuth(_))
    ));
    let disabled_assertion = jwt(CONSUMER_CLIENT, "consumer-key-v2", 13, "key-after-disable");
    assert!(matches!(
        service
            .commit(|service| service.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: CONSUMER_CLIENT,
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &disabled_assertion,
                },
                TokenEntropy::from_csprng([75; 32]).unwrap(),
                NOW,
            ))
            .await,
        Err(ServiceError::ClientAuth(_))
    ));
}

fn application_command(
    key: &str,
    application_id: &str,
    action: ApplicationLifecycleAction,
) -> ApplicationLifecycleCommand {
    ApplicationLifecycleCommand {
        idempotency_key: format!("test_{key:_<22}"),
        created_at_unix_seconds: NOW,
        application_id: application_id.to_owned(),
        action,
    }
}

fn refusal_code<T: std::fmt::Debug>(outcome: Result<T, ServiceError>) -> &'static str {
    match outcome.unwrap_err() {
        ServiceError::ConsumerRefused { code, .. } => code,
        other => panic!("{other:?}"),
    }
}

/// Suspension refuses tokens issued before it and new token requests, survives a restart and can
/// be undone; the credentials and epochs stay as they were.
#[tokio::test]
async fn a_suspended_application_is_refused_until_it_is_reactivated() {
    use ApplicationLifecycleAction::{Reactivate, Suspend};
    let store = InMemoryStore::new();
    let mut service = initialized_with(store.clone(), initial_authority()).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-application-lifecycle",
        171,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("application-lifecycle"), NOW)
        .await
        .unwrap();
    let subject = provision_member(&mut service, "subject", CONSUMER_APPLICATION, TENANT).await;
    let consumer = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "consumer-before-suspension",
        172,
    )
    .await;
    admit_claim_as(&mut service, &consumer, "claim-before", &subject).await;

    assert_eq!(
        refusal_code(
            service
                .manage_application_lifecycle(
                    &manager,
                    application_command("too-early", CONSUMER_APPLICATION, Reactivate),
                    NOW,
                )
                .await
        ),
        "application-lifecycle-conflict"
    );
    let suspend = application_command("suspend", CONSUMER_APPLICATION, Suspend);
    let suspended = service
        .manage_application_lifecycle(&manager, suspend.clone(), NOW)
        .await
        .unwrap();
    assert_eq!(suspended.result.application_id, CONSUMER_APPLICATION);
    assert_eq!(suspended.result.state, ApplicationLifecycleState::Suspended);
    assert_eq!(
        refusal_code(
            service
                .manage_application_lifecycle(
                    &manager,
                    application_command("suspend-again", CONSUMER_APPLICATION, Suspend),
                    NOW,
                )
                .await
        ),
        "application-lifecycle-conflict"
    );
    drop(service);

    let mut service = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(
        service
            .manage_application_lifecycle(&manager, suspend, NOW)
            .await
            .unwrap(),
        suspended,
        "the same command answers with its stored result"
    );
    assert_eq!(
        refusal_code(
            service
                .submit_typed_claim(
                    &consumer,
                    claim_command("while-suspended", "claim-while-suspended", &subject),
                    NOW,
                )
                .await
        ),
        "application-not-active"
    );
    let assertion = jwt(CONSUMER_CLIENT, "consumer-key", 12, "while-suspended");
    assert_eq!(
        refusal_code(
            service
                .commit(|service| service.exchange_client_assertion(
                    ClientAssertionRequest {
                        client_id: CONSUMER_CLIENT,
                        client_assertion_type: CLIENT_ASSERTION_TYPE,
                        client_assertion: &assertion,
                    },
                    TokenEntropy::from_csprng([173; 32]).unwrap(),
                    NOW,
                ))
                .await
        ),
        "application-not-active"
    );
    let row = |service: &PersistedService<InMemoryStore>| {
        service
            .read_authority()
            .management_client_inventory(&manager, NOW)
            .unwrap()
            .clients
            .into_iter()
            .find(|client| client.client_id == CONSUMER_CLIENT)
            .unwrap()
    };
    let while_suspended = row(&service);
    assert_eq!(
        while_suspended.application_state,
        ApplicationLifecycleState::Suspended
    );

    let reactivated = service
        .manage_application_lifecycle(
            &manager,
            application_command("reactivate", CONSUMER_APPLICATION, Reactivate),
            NOW,
        )
        .await
        .unwrap();
    assert_eq!(reactivated.result.state, ApplicationLifecycleState::Active);
    let after = row(&service);
    assert_eq!(after.application_state, ApplicationLifecycleState::Active);
    assert_eq!(
        (after.client_epoch, after.key_epoch, after.grant_epoch),
        (
            while_suspended.client_epoch,
            while_suspended.key_epoch,
            while_suspended.grant_epoch
        )
    );
    admit_claim_as(&mut service, &consumer, "claim-after", &subject).await;

    // The affected client reads both changes in its own history.
    let reader = service.read_authority();
    let prepared = reader
        .prepare_consumer_business_history(&consumer, BusinessHistoryRequest::default(), NOW)
        .unwrap();
    let history = reader
        .finalize_business_history_read(prepared.fetch().await, NOW)
        .unwrap();
    for kind in [
        ratahq_store::BusinessEventKind::ApplicationSuspended,
        ratahq_store::BusinessEventKind::ApplicationReactivated,
    ] {
        let event = history
            .events
            .iter()
            .find(|event| event.kind == kind)
            .unwrap();
        assert_eq!(event.actor_client_id, MANAGEMENT_CLIENT);
        assert_eq!(event.target.resource_id, CONSUMER_APPLICATION);
    }
}

#[tokio::test]
async fn application_suspension_refuses_management_and_unknown_applications() {
    let mut service = initialized().await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-application-refusals",
        174,
    )
    .await;
    assert_eq!(
        refusal_code(
            service
                .manage_application_lifecycle(
                    &manager,
                    application_command(
                        "own",
                        MANAGEMENT_APPLICATION,
                        ApplicationLifecycleAction::Suspend,
                    ),
                    NOW,
                )
                .await
        ),
        "client-lifecycle-self-refused"
    );
    // Not onboarded yet, so no client of this tenant has it.
    assert!(matches!(
        service
            .manage_application_lifecycle(
                &manager,
                application_command(
                    "unknown",
                    CONSUMER_APPLICATION,
                    ApplicationLifecycleAction::Suspend,
                ),
                NOW,
            )
            .await,
        Err(ServiceError::ClientAuth(ClientAuthError::ContextMismatch))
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
    let subject = provision_member(&mut service, "subject", CONSUMER_APPLICATION, TENANT).await;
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
            .submit_typed_claim(
                &token_before_disable,
                claim_command(
                    "disabled-after-restart",
                    "claim-disabled-after-restart",
                    &subject
                ),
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
async fn two_live_tenants_are_mutually_isolated() {
    let mut authority = initial_authority();
    authority.approved_packages.push(second_tenant_package());
    let store = InMemoryStore::new();
    let mut service = initialized_with(store.clone(), authority).await;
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
    let first_subject =
        provision_member(&mut service, "subject", CONSUMER_APPLICATION, TENANT).await;
    let second_subject = provision_member(
        &mut service,
        "subject",
        "application-secondary",
        "tenant-secondary",
    )
    .await;
    let first = service
        .submit_typed_claim(
            &first_token,
            claim_command("same-request-key", "claim-shared", &first_subject),
            NOW,
        )
        .await
        .unwrap();
    let second = service
        .submit_typed_claim(
            &second_token,
            claim_command("same-request-key", "claim-shared", &second_subject),
            NOW,
        )
        .await
        .unwrap();
    assert_ne!(first.result.operation_id, second.result.operation_id);
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    for (operation_id, tenant, application) in [
        (&first.result.operation_id, TENANT, CONSUMER_APPLICATION),
        (
            &second.result.operation_id,
            "tenant-secondary",
            "application-secondary",
        ),
    ] {
        let stored = store
            .get_operation_by_id(&operator, operation_id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            (
                stored.key.tenant_id.as_str(),
                stored.key.application_id.as_str()
            ),
            (tenant, application)
        );
    }
    assert!(matches!(
        service
            .read_authority_handle()
            .get_consumer_operation::<TypedClaimResult>(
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
            .read_authority_handle()
            .get_consumer_operation::<TypedClaimResult>(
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
    let first_subject =
        provision_member(&mut service, "subject", CONSUMER_APPLICATION, TENANT).await;
    let second_subject = provision_member(
        &mut service,
        "subject",
        "application-secondary",
        "tenant-secondary",
    )
    .await;
    let first_command = claim_command("shared-cross-replay", "claim-cross-shared", &first_subject);
    let second_command =
        claim_command("shared-cross-replay", "claim-cross-shared", &second_subject);
    let first = service
        .submit_typed_claim(&first_token, first_command.clone(), NOW)
        .await
        .unwrap();
    let second = service
        .submit_typed_claim(&second_token, second_command.clone(), NOW)
        .await
        .unwrap();
    let first_replay = service
        .submit_typed_claim(&first_token, first_command, NOW)
        .await
        .unwrap();
    let second_replay = service
        .submit_typed_claim(&second_token, second_command, NOW)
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
                .read_authority_handle()
                .get_consumer_operation::<TypedClaimResult>(
                    foreign_token,
                    operation_id,
                    "trust-submit",
                    NOW,
                )
                .await,
            Ok(None)
        ));
    }
    assert!(matches!(
        service
            .submit_typed_claim(
                "not-a-token",
                claim_command("cross-malformed", "claim-cross-malformed", &first_subject),
                NOW,
            )
            .await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "access_token_invalid"
    ));
    // A foreign workload cannot learn that the operation exists: the read collapses to absence
    // rather than a context-mismatch refusal that would confirm the identifier.
    assert!(
        service
            .read_authority_handle()
            .get_consumer_operation::<TypedClaimResult>(
                &bootstrap,
                &first.result.operation_id,
                "management-onboard",
                NOW
            )
            .await
            .unwrap()
            .is_none()
    );
    assert!(matches!(
        service
            .read_authority_handle().get_consumer_operation::<TypedClaimResult>(
                &first_token,
                &first.result.operation_id,
                "trust-submit",
                NOW - 1
            )
            .await,
        Err(ServiceError::ClientAuth(error)) if error.code() == "clock-rollback-refused"
    ));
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
    admit_claim_as(
        &mut service,
        &second_token,
        "claim-foreign-still-active",
        &second_subject,
    )
    .await;
}

/// Per-client bounds, with global guards far above them, so every refusal below is a client's
/// own bound.
fn share_policy(
    max_live_assertions_per_client: usize,
    max_live_tokens_per_client: usize,
) -> RetentionPolicy {
    RetentionPolicy {
        idempotency_max_age_seconds: 600,
        idempotency_max_future_skew_seconds: 10,
        replay_horizon_seconds: 610,
        max_live_assertions_per_client,
        max_live_tokens_per_client,
    }
}

#[tokio::test]
async fn per_client_retention_shares_survive_restart_and_isolate_noisy_neighbors() {
    // Assertion replays: A exhausts its own two-entry bound; B retains both of its entries
    // across restart, where the counts are rebuilt from the restored entries. The token bound
    // is deliberately larger so the refusal names assertion capacity.
    let assertion_store = InMemoryStore::new();
    let mut assertions =
        initialized_two_tenants(assertion_store.clone(), share_policy(2, 3), 104).await;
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
    // A is still at its bound after the restart: the rebuilt count refuses it exactly.
    let fourth_assertion = jwt(
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "assertion-share-a-four",
    );
    assert!(matches!(
        assertions
            .commit(|service| service.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: CONSUMER_CLIENT,
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &fourth_assertion,
                },
                TokenEntropy::from_csprng([117; 32]).unwrap(),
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
        "assertion-share-b-two",
        109,
    )
    .await;

    // Tokens: the replay bound is deliberately larger so A's third exact authentication reaches
    // and is refused by its own two-token bound; B remains issuable before and after restart.
    let token_store = InMemoryStore::new();
    let mut tokens = initialized_two_tenants(token_store.clone(), share_policy(3, 2), 110).await;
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
    let fourth_token_assertion = jwt(CONSUMER_CLIENT, "consumer-key", 12, "token-share-a-four");
    assert!(matches!(
        tokens
            .commit(|service| service.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: CONSUMER_CLIENT,
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &fourth_token_assertion,
                },
                TokenEntropy::from_csprng([118; 32]).unwrap(),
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

fn typed_claim(claim_id: &str) -> UnstampedTypedClaim {
    typed_claim_for(&subject_handle(), claim_id)
}

fn typed_claim_for(subject: &str, claim_id: &str) -> UnstampedTypedClaim {
    UnstampedTypedClaim {
        claim_id: claim_id.to_owned(),
        signal_type: "test:affirmation/v1".to_owned(),
        category: ContributionClaimType::Affirmation,
        origin: ContributionOrigin::Human,
        envelope: UnstampedContributionClaimEnvelope {
            actor: "actor".to_owned(),
            subject: subject.to_owned(),
            activity_context: "context".to_owned(),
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
    projection_request_for(&subject_handle())
}

fn projection_request_for(subject: &str) -> OwnerPresentedProjectionRequest {
    OwnerPresentedProjectionRequest {
        subject: subject.to_owned(),
        sources: Vec::new(),
        owner_presentation_grant_id: "grant".to_owned(),
        purpose: ContributionPurpose::LivingRecord,
        recipient: "recipient".to_owned(),
        period: contribution_period(),
        after_claim_id: None,
        limit: None,
    }
}

async fn affirmation_count(service: &PersistedService<InMemoryStore>, token: &str) -> u32 {
    affirmation_count_of(service, token, &subject_handle()).await
}

async fn affirmation_count_of(
    service: &PersistedService<InMemoryStore>,
    token: &str,
    subject: &str,
) -> u32 {
    service
        .read_authority_handle()
        .owner_presented_passport_projection(token, projection_request_for(subject), || NOW)
        .await
        .unwrap()
        .counts_by_type
        .get("test:affirmation/v1")
        .map_or(0, |counts| counts.active)
}
/// Provision the shared member's identity for the consumer application and return its
/// membership handle — the only coordinate claims and projection subjects may carry.
/// The once-locked handle is deterministic per (key, application, subject), so every test
/// that provisions sees the same value.
async fn member(service: &mut PersistedService<InMemoryStore>) -> String {
    let handle = provision_member(service, "subject", CONSUMER_APPLICATION, TENANT).await;
    let _ = MEMBER_HANDLE.set(handle.clone());
    handle
}

/// Provision an identity membership for one (subject, application, tenant) triple and return
/// its handle. Idempotent across calls; the caller chooses whether to cache it.
/// A subject used in two applications is one person in both (test fixture only).
async fn provision_member(
    service: &mut PersistedService<InMemoryStore>,
    subject: &str,
    application: &str,
    tenant: &str,
) -> String {
    service
        .commit(|service| {
            service.provision_joined_membership(IdentityMembershipProvisioning {
                application: application.to_owned(),
                tenant: tenant.to_owned(),
                subject: subject.to_owned(),
                participation_epoch: "epoch-consumer".to_owned(),
                account_user: format!("user-{subject}"),
            })
        })
        .await
        .unwrap()
        .handle
}

/// The shared consumer-application member handle. Panics if no test provisioned it first —
/// every claim or projection flow must run `member` or `admit_claim` before building one.
fn subject_handle() -> String {
    MEMBER_HANDLE.get().unwrap().clone()
}

/// The opaque continuation cursor wire form: URL-safe base64 of the complete record key
/// `{tenant}\u{1f}{application}\u{1f}{claim_id}`. Tests build one only to position a
/// store-side boundary; they never pin emitted cursor bytes.
fn journey_cursor(claim_id: &str) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(format!(
        "{TENANT}\u{1f}{CONSUMER_APPLICATION}\u{1f}{claim_id}"
    ))
}

static MEMBER_HANDLE: OnceLock<String> = OnceLock::new();

async fn admit_claim(service: &mut PersistedService<InMemoryStore>, token: &str, claim_id: &str) {
    let subject = member(service).await;
    admit_claim_as(service, token, claim_id, &subject).await;
}

fn claim_command(key: &str, claim_id: &str, subject: &str) -> SubmitTypedClaimCommand {
    SubmitTypedClaimCommand {
        idempotency_key: command_key(key),
        created_at_unix_seconds: NOW,
        expected_participation_epoch: 1,
        claim: typed_claim_for(subject, claim_id),
    }
}

/// Admit a claim whose envelope subject is an explicit membership handle, for flows whose
/// token belongs to a non-default application or tenant.
async fn admit_claim_as(
    service: &mut PersistedService<InMemoryStore>,
    token: &str,
    claim_id: &str,
    subject: &str,
) {
    service
        .submit_typed_claim(
            token,
            claim_command(&format!("{claim_id}-admit"), claim_id, subject),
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
    member(&mut service).await;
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
    for (claim_id, state, finalized, continues) in [
        ("claim-a", ContributionClaimState::Final, true, true),
        ("claim-z", ContributionClaimState::Disputed, false, true),
        ("claim-中", ContributionClaimState::Active, false, false),
    ] {
        let page = service
            .read_authority_handle()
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
        assert_eq!(page.next_cursor.is_some(), continues);
        request.after_claim_id = Some(journey_cursor(claim_id));
    }
    let exhausted = service
        .read_authority_handle()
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
    member(&mut service).await;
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
            .read_authority_handle()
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
    member(&mut service).await;
    let mut confidential = typed_claim("claim-confidential-living");
    confidential.envelope.sensitivity = ContributionSensitivity::Confidential;
    let mut standing = typed_claim("claim-standing");
    standing.envelope.audience_purpose = ContributionPurpose::StandingEvidence;
    let mut safety = typed_claim("claim-safety");
    safety.category = ContributionClaimType::SafetyReport;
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
            .read_authority_handle()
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
        .read_authority_handle()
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
                .read_authority_handle()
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
async fn typed_claim_admission_derives_evidence_and_provenance() {
    use ContributionClaimType as Category;
    use ContributionEvidenceKind as Kind;
    use ContributionOrigin as Origin;
    use TestimonyVantage as Vantage;
    let (mut service, token) = onboarded().await;
    let subject = member(&mut service).await;
    let rows = [
        (
            "participation",
            Category::Participation,
            Origin::App,
            Vantage::Witnessed,
            Kind::AppWitnessedActivity,
        ),
        (
            "role",
            Category::Role,
            Origin::App,
            Vantage::Witnessed,
            Kind::AppWitnessedActivity,
        ),
        (
            "acknowledgment",
            Category::Acknowledgment,
            Origin::App,
            Vantage::Witnessed,
            Kind::AppWitnessedActivity,
        ),
        (
            "task-completion",
            Category::TaskCompletion,
            Origin::App,
            Vantage::Witnessed,
            Kind::AppWitnessedActivity,
        ),
        (
            "fulfilment",
            Category::Fulfilment,
            Origin::App,
            Vantage::Witnessed,
            Kind::AppWitnessedActivity,
        ),
        (
            "observation",
            Category::Observation,
            Origin::App,
            Vantage::Witnessed,
            Kind::AppWitnessedActivity,
        ),
        (
            "affirmation",
            Category::Affirmation,
            Origin::Human,
            Vantage::Direct,
            Kind::HumanTestimony,
        ),
        (
            "attestation",
            Category::Attestation,
            Origin::Human,
            Vantage::Direct,
            Kind::HumanTestimony,
        ),
        (
            "expert-voucher",
            Category::ExpertVoucher,
            Origin::Human,
            Vantage::Direct,
            Kind::HumanTestimony,
        ),
        (
            "reaction",
            Category::Reaction,
            Origin::Human,
            Vantage::Direct,
            Kind::HumanTestimony,
        ),
        (
            "safety-report",
            Category::SafetyReport,
            Origin::Human,
            Vantage::Direct,
            Kind::HumanTestimonyReviewed,
        ),
        (
            "voucher-verification",
            Category::VoucherVerification,
            Origin::App,
            Vantage::Witnessed,
            Kind::ReviewedOutcome,
        ),
        (
            "reviewed-outcome-human",
            Category::ReviewedOutcome,
            Origin::Human,
            Vantage::Direct,
            Kind::ReviewedOutcome,
        ),
        (
            "reviewed-outcome-app",
            Category::ReviewedOutcome,
            Origin::App,
            Vantage::Witnessed,
            Kind::ReviewedOutcome,
        ),
        (
            "self-declaration",
            Category::SelfDeclaration,
            Origin::Human,
            Vantage::Direct,
            Kind::SelfDeclared,
        ),
        (
            "credential",
            Category::Credential,
            Origin::App,
            Vantage::Witnessed,
            Kind::PlatformIssuedCredential,
        ),
        (
            "interpretation",
            Category::Interpretation,
            Origin::Human,
            Vantage::Inferred,
            Kind::DerivedInterpretation,
        ),
    ];
    for (label, category, origin, vantage, _) in rows {
        let mut claim = typed_claim_for(&subject, &format!("claim-derive-{label}"));
        claim.category = category;
        claim.origin = origin;
        claim.envelope.vantage = Some(vantage);
        match category {
            Category::SelfDeclaration => claim.envelope.actor = subject.clone(),
            Category::Attestation => {
                claim.domain = Some(ratahq_service::ContributionDomain {
                    id: "domain".to_owned(),
                    version: "1".to_owned(),
                });
            }
            Category::ExpertVoucher => {
                claim.domain = Some(ratahq_service::ContributionDomain {
                    id: "domain".to_owned(),
                    version: "1".to_owned(),
                });
                claim.basis = Some("basis".to_owned());
            }
            Category::VoucherVerification => {
                claim.basis = Some("basis".to_owned());
                claim.outcome = Some("verified".to_owned());
            }
            Category::ReviewedOutcome => {
                claim.claim_text = Some("reviewed".to_owned());
                claim.outcome = Some("accepted".to_owned());
                claim.criteria = Some("criteria".to_owned());
            }
            Category::Role => {
                claim.role_label = Some("treasurer".to_owned());
                claim.period = Some(contribution_period());
            }
            Category::Credential => claim.claim_text = Some("credential".to_owned()),
            Category::Interpretation => {
                claim.basis = Some("method".to_owned());
                claim.criteria = Some("criteria".to_owned());
            }
            Category::SafetyReport => {
                claim.envelope.audience_purpose = ContributionPurpose::Safety;
                claim.envelope.sensitivity = ContributionSensitivity::Confidential;
            }
            _ => {}
        }
        service
            .submit_typed_claim(
                &token,
                SubmitTypedClaimCommand {
                    idempotency_key: command_key(&format!("derive-{label}")),
                    created_at_unix_seconds: NOW,
                    expected_participation_epoch: 1,
                    claim,
                },
                NOW,
            )
            .await
            .unwrap_or_else(|error| panic!("{label} admits: {error:?}"));
    }
    let mut signals = std::collections::BTreeMap::new();
    for purpose in [
        ContributionPurpose::LivingRecord,
        ContributionPurpose::Safety,
    ] {
        let mut request = projection_request_for(&subject);
        request.purpose = purpose;
        request.limit = Some(ratahq_service::MAX_PASSPORT_LIMIT);
        let projection = service
            .read_authority_handle()
            .owner_presented_passport_projection(&token, request, || NOW)
            .await
            .unwrap();
        assert_eq!(projection.next_cursor, None);
        for signal in projection.signals {
            signals.insert(signal.claim.claim_id.clone(), signal.claim);
        }
    }
    let platform_authority = format!("tenant:{TENANT}/application:{CONSUMER_APPLICATION}");
    assert_eq!(signals.len(), rows.len());
    for (label, category, origin, _, expected_kind) in rows {
        let claim = &signals[&format!("claim-derive-{label}")];
        assert_eq!(claim.category, category, "{label}");
        assert_eq!(claim.origin, origin, "{label}");
        assert_eq!(claim.evidence_kind, expected_kind, "{label}");
        assert_eq!(
            claim.envelope.protected_origin_attribution, platform_authority,
            "{label}"
        );
        assert_eq!(
            claim.envelope.witness_source, CONSUMER_APPLICATION,
            "{label}"
        );
        assert_eq!(
            claim.envelope.accountable_operator, platform_authority,
            "{label}"
        );
    }
}

#[tokio::test]
async fn typed_claim_admission_keeps_origin_and_self_relation_refusals() {
    let (mut service, token) = onboarded().await;
    let subject = member(&mut service).await;
    let mut app_affirmation = typed_claim_for(&subject, "claim-app-affirmation");
    app_affirmation.origin = ContributionOrigin::App;
    app_affirmation.envelope.vantage = Some(TestimonyVantage::Witnessed);
    let mut other_actor = typed_claim_for(&subject, "claim-other-actor-self");
    other_actor.category = ContributionClaimType::SelfDeclaration;
    assert_ne!(other_actor.envelope.actor, subject);
    for claim in [app_affirmation, other_actor] {
        let revision = service.revision();
        let label = claim.claim_id.clone();
        let refused = service
            .submit_typed_claim(
                &token,
                SubmitTypedClaimCommand {
                    idempotency_key: command_key(&format!("refuse-{label}")),
                    created_at_unix_seconds: NOW,
                    expected_participation_epoch: 1,
                    claim,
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
        assert_eq!(service.revision(), revision, "{label}");
    }
}

#[tokio::test]
async fn typed_claim_bound_counts_service_stamps_before_semantic_validation() {
    let (mut service, token) = onboarded().await;
    let subject = member(&mut service).await;
    let mut command = SubmitTypedClaimCommand {
        idempotency_key: command_key("bound-stamped"),
        created_at_unix_seconds: NOW,
        expected_participation_epoch: 1,
        claim: typed_claim_for(&subject, "claim-bound-stamped"),
    };
    command.claim.envelope.known_gaps = String::new();
    let base = serde_json::to_vec(&command).unwrap().len();
    command.claim.envelope.known_gaps = "x".repeat(1024 * 1024 - base);
    assert_eq!(serde_json::to_vec(&command).unwrap().len(), 1024 * 1024);
    let revision = service.revision();
    let refused = service.submit_typed_claim(&token, command, NOW).await;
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
    assert_eq!(service.revision(), revision);
}

#[tokio::test]
async fn typed_claim_input_refuses_service_owned_fields() {
    let (mut service, _token) = onboarded().await;
    let subject = member(&mut service).await;
    let valid = serde_json::to_value(SubmitTypedClaimCommand {
        idempotency_key: command_key("service-owned-fields"),
        created_at_unix_seconds: NOW,
        expected_participation_epoch: 1,
        claim: typed_claim_for(&subject, "claim-service-owned-fields"),
    })
    .unwrap();
    serde_json::from_value::<SubmitTypedClaimCommand>(valid.clone()).unwrap();
    let mut forged = vec![{
        let mut command = valid.clone();
        command["claim"]["evidence_kind"] = serde_json::json!("human-testimony");
        ("evidence_kind", command)
    }];
    for field in [
        "protected_origin_attribution",
        "witness_source",
        "accountable_operator",
    ] {
        let mut command = valid.clone();
        command["claim"]["envelope"][field] = serde_json::json!("forged");
        forged.push((field, command));
    }
    for (field, command) in forged {
        assert!(
            serde_json::from_value::<SubmitTypedClaimCommand>(command).is_err(),
            "{field} is service-owned"
        );
    }
}

#[tokio::test]
async fn remediation_persist_01_inactive_finality_keeps_projection_excluded() {
    let (mut service, token) = onboarded().await;
    // One that is disputed cannot be made final at all.
    let withdrawn = |(_, kind, _): &(_, ContributionLifecycleKind, _)| {
        *kind != ContributionLifecycleKind::Dispute
    };
    for (label, kind, expected_state) in inactive_lifecycle_cases().into_iter().filter(withdrawn) {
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
            .read_authority_handle()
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
        .read_authority_handle()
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
    // Whoever disputed it is still owed an answer, so the application cannot close it.
    assert_transition_invalid(
        try_lifecycle(
            &mut service,
            &token,
            "final-disputed-restart",
            "claim-disputed-restart",
            ContributionLifecycleKind::Finality,
            None,
        )
        .await,
    );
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
        .read_authority_handle()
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
    assert!(!disputed.finalized);
    assert_eq!(
        restarted
            .read_authority_handle()
            .contribution_dispute_state(&token, "claim-revoked-restart", NOW)
            .await
            .unwrap()
            .state,
        ContributionClaimState::Revoked
    );
    assert_eq!(
        restarted
            .read_authority_handle()
            .contribution_dispute_state(&token, "claim-active-restart", NOW)
            .await
            .unwrap()
            .state,
        ContributionClaimState::Final
    );
    let checkpoint = restarted.state_fingerprint_for_test().unwrap();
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
    assert_eq!(restarted.state_fingerprint_for_test().unwrap(), checkpoint);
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
        .read_authority_handle()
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
            .read_authority_handle()
            .contribution_dispute_state(&token, &claim_id, NOW)
            .await
            .unwrap();
        assert_eq!(state.state, expected_state);
        assert_eq!(state.lifecycle_event_ids.len(), 1);
    }
    // The application has finished with a final claim, so it files no dispute about it either. The
    // person still can: the tests of their own page show it.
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
        .read_authority_handle()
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
    let other_subject =
        provision_member(&mut service, "other-subject", CONSUMER_APPLICATION, TENANT).await;
    let foreign = typed_claim_for(&other_subject, "claim-other-subject");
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
            .read_authority_handle()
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
        .read_authority_handle()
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
            .read_authority_handle()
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
        .read_authority_handle()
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
    let checkpoint = service.state_fingerprint_for_test().unwrap();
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
    assert_eq!(service.state_fingerprint_for_test().unwrap(), checkpoint);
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
        .read_authority()
        .registration_request(&manager, &filed.result.request_id, NOW)
        .await
        .unwrap();
    assert_eq!(view.status, "pending");
    assert_eq!(view.subjects, vec!["carol".to_owned(), "dave".to_owned()]);
    let pending = service
        .read_authority()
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
    let applicant_subject =
        provision_member(&mut service, "subject", APPLICANT_APPLICATION, TENANT).await;
    admit_claim_as(
        &mut service,
        &applicant,
        "claim-applicant-one",
        &applicant_subject,
    )
    .await;
    assert_eq!(
        affirmation_count_of(&service, &applicant, &applicant_subject).await,
        1
    );

    // A second claim through the approved credential counts against the same membership.
    admit_claim_as(
        &mut service,
        &applicant,
        "claim-applicant-two",
        &applicant_subject,
    )
    .await;
    assert_eq!(
        affirmation_count_of(&service, &applicant, &applicant_subject).await,
        2
    );

    // A real membership provisioned for another application in the same tenant is not
    // admitted through the applicant's workload.
    let consumer_subject =
        provision_member(&mut service, "subject", CONSUMER_APPLICATION, TENANT).await;
    let refused = service
        .submit_typed_claim(
            &applicant,
            claim_command(
                "applicant-foreign",
                "claim-applicant-foreign",
                &consumer_subject,
            ),
            NOW,
        )
        .await
        .unwrap_err();
    assert!(matches!(
        refused,
        ServiceError::ConsumerRefused {
            code: "membership-not-admitted",
            ..
        }
    ));
}

#[tokio::test]
async fn registration_management_is_scoped_before_decisions_and_receipt_replay() {
    // R8 phase 5: the receipt is planted through a real staged commit that carries only the
    // operation (the head advances by one valid revision), with the integrity secret set.
    let store = InMemoryStore::new_with_clock(NOW);
    let operator = OperatorPrincipal::new(OPERATOR).unwrap();
    let mut authority = initial_authority();
    let mut secondary = second_tenant_package();
    secondary.grant.scopes.push("management-onboard".to_owned());
    authority.approved_packages.push(secondary);
    let mut service = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    service
        .genesis(
            plan(),
            AttemptId::new("attempt-consumer-path").unwrap(),
            UnixSeconds(NOW),
        )
        .await
        .unwrap();
    service
        .commit(|owner| owner.install_initial_management_authority(authority))
        .await
        .unwrap();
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
        // Any receipt a refused decision wrote would move the probe's receipt maximum.
        let receipts = store.authority_start_probe(&operator).await.unwrap();
        // Every stored receipt of every operator, every field: a stray, removed or rewritten
        // receipt is seen whatever its revision.
        let all_receipts = store.operations_for_test().unwrap();
        assert!(
            all_receipts
                .iter()
                .any(|row| row.record.operation_id == own.result.operation_id),
            "the witness holds the receipts written so far"
        );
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
                .read_authority()
                .registration_request(&manager, request_id, NOW)
                .await,
            Err(ServiceError::ConsumerRefused {
                code: "registration-request-not-found",
                ..
            })
        ));
        for status in ["pending", "approved", "refused", "all"] {
            let list = service
                .read_authority()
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
            store.authority_start_probe(&operator).await.unwrap(),
            receipts
        );
        assert_eq!(store.operations_for_test().unwrap(), all_receipts);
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
                .read_authority()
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
        legacy.semantic_fingerprint_sha256 = format!(
            "sha256:{:x}",
            Sha256::digest(serde_json::to_vec(&owner_command).unwrap())
        );
        let planted_at = service.revision().unwrap();
        service
            .commit_operation_receipt_for_test(legacy.clone())
            .await
            .unwrap();
        let planted_legacy = store
            .get_operation(&operator, &legacy.key)
            .await
            .unwrap()
            .unwrap();
        assert!(planted_legacy.receipt_mac.is_some());
        assert_eq!(
            service.revision(),
            Some(ratahq_store::SnapshotRevision(planted_at.0 + 1))
        );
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
            Some(planted_legacy)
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
/// Start as the server does, first or again: every access of the setup ends after `lifetime`.
async fn started_for(
    store: InMemoryStore,
    lifetime: u64,
) -> Result<PersistedService<InMemoryStore>, ServiceError> {
    let expires_at = NOW + lifetime;
    let mut config = config();
    config.local_genesis_approval = Some(
        LocalGenesisApproval::new(
            AttemptId::new("attempt-consumer-path").unwrap(),
            &plan_expiring(expires_at),
        )
        .unwrap(),
    );
    let mut service = PersistedService::start(config, store).await?;
    service
        .genesis(
            plan_expiring(expires_at),
            AttemptId::new("attempt-consumer-path").unwrap(),
            UnixSeconds(NOW),
        )
        .await?;
    let mut authority = initial_authority();
    authority.grant.expires_at = expires_at;
    for package in &mut authority.approved_packages {
        package.grant.expires_at = expires_at;
        package.application_credential_expires_at = expires_at;
    }
    service
        .commit(|service| service.install_initial_management_authority(authority))
        .await?;
    Ok(service)
}

async fn onboarded_for(lifetime: u64) -> (PersistedService<InMemoryStore>, String) {
    let mut service = started_for(InMemoryStore::new(), lifetime).await.unwrap();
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

/// A self-registered product's access lasts one year. In its last 60 days the product and the
/// operator are both told, and the operator's approval gives one more year from that day. The
/// product changes nothing: its key works across the old end.
#[tokio::test]
async fn a_products_access_is_renewed_before_it_ends() {
    const DAY: u64 = 24 * 60 * 60;
    let year_end = NOW + 365 * DAY;
    let (mut service, consumer) = onboarded_for(1_000 * DAY).await;
    let manager_at =
        async |service: &mut PersistedService<InMemoryStore>, jti: &str, entropy, now| {
            token_at(
                service,
                MANAGEMENT_CLIENT,
                "management-key",
                11,
                jti,
                entropy,
                now,
            )
            .await
        };
    let applicant_at =
        async |service: &mut PersistedService<InMemoryStore>, jti: &str, entropy, now| {
            token_at(
                service,
                APPLICANT_CLIENT,
                "applicant-key",
                APPLICANT_SEED,
                jti,
                entropy,
                now,
            )
            .await
        };
    let manager = manager_at(&mut service, "renew-manager-start", 101, NOW).await;
    let filed = service
        .file_registration_request(&consumer, filing("renew-filing"), NOW)
        .await
        .unwrap();
    service
        .decide_registration_request(
            &manager,
            applicant_decision(
                "renew-approve",
                &filed.result.request_id,
                RegistrationDecision::Approve,
                None,
            ),
            NOW,
        )
        .await
        .unwrap();
    let renew = |key: &str, now: u64| {
        let mut command = lifecycle_command(key, ClientLifecycleAction::RenewAccess);
        command.client_id = APPLICANT_CLIENT.to_owned();
        command.created_at_unix_seconds = now;
        command
    };
    let refusal = |outcome: Result<(), ServiceError>| match outcome {
        Err(ServiceError::ConsumerRefused { code, .. }) => code,
        other => panic!("expected a refusal, got {other:?}"),
    };

    // One second before the notice period nobody is warned, and an approval is refused.
    let early = year_end - 60 * DAY - 1;
    let applicant = applicant_at(&mut service, "renew-applicant-early", 102, early).await;
    let manager = manager_at(&mut service, "renew-manager-early", 103, early).await;
    let access = service.read_authority().access(&applicant, early).unwrap();
    assert_eq!(access.application_id, APPLICANT_APPLICATION);
    assert_eq!(access.client_id, APPLICANT_CLIENT);
    assert_eq!(access.access_ends_at_unix_seconds, year_end);
    assert!(!access.renewal_due);
    let refused = service
        .manage_client_lifecycle(&manager, renew("renew-early", early), early)
        .await
        .map(|_| ());
    assert_eq!(refusal(refused), "access-renewal-refused");

    // From that second on both are warned.
    let due = early + 1;
    assert!(
        service
            .read_authority()
            .access(&applicant, due)
            .unwrap()
            .renewal_due
    );
    let inventory = service
        .read_authority()
        .management_client_inventory(&manager, due)
        .unwrap();
    let row = inventory
        .clients
        .iter()
        .find(|row| row.client_id == APPLICANT_CLIENT)
        .unwrap();
    assert_eq!(row.access_ends_at_unix_seconds, year_end);
    assert!(row.renewal_due);

    // The approval gives one year from the day it is given, and replays unchanged.
    let last = year_end - 60;
    let applicant = applicant_at(&mut service, "renew-applicant-last", 104, last).await;
    let manager = manager_at(&mut service, "renew-manager-last", 105, last).await;
    let renewed = service
        .manage_client_lifecycle(&manager, renew("renew-approved", last), last)
        .await
        .unwrap();
    assert_eq!(
        renewed.result.access_ends_at_unix_seconds,
        Some(last + 365 * DAY)
    );
    assert!(renewed.result.enabled);
    assert_eq!(
        (
            renewed.result.client_epoch,
            renewed.result.key_epoch,
            renewed.result.grant_epoch
        ),
        (1, 1, 1)
    );
    let replayed = service
        .manage_client_lifecycle(&manager, renew("renew-approved", last), last)
        .await
        .unwrap();
    assert_eq!(replayed.result, renewed.result);
    // A second approval would reach no further, so it is refused until the next notice period.
    let again = service
        .manage_client_lifecycle(&manager, renew("renew-again", last), last)
        .await
        .map(|_| ());
    assert_eq!(refusal(again), "access-renewal-refused");

    // The open token was not cut off by the renewal, and the same key works across the old end.
    assert!(
        service
            .read_authority()
            .access(&applicant, last + 30)
            .is_ok()
    );
    let across = applicant_at(&mut service, "renew-applicant-across", 106, last + 30).await;
    let after = year_end + 60;
    let access = service.read_authority().access(&across, after).unwrap();
    assert_eq!(access.access_ends_at_unix_seconds, last + 365 * DAY);
    assert!(!access.renewal_due);
    applicant_at(&mut service, "renew-applicant-after", 110, after).await;
}

/// Access that has ended or was disabled is not brought back by a renewal, nor by reactivating
/// an application whose access ended while it was suspended.
#[tokio::test]
async fn ended_or_disabled_access_is_not_renewed() {
    const DAY: u64 = 24 * 60 * 60;
    let (mut service, _) = onboarded_for(30 * DAY).await;
    let mut disable = lifecycle_command("renew-disable", ClientLifecycleAction::DisableAuthority);
    disable.created_at_unix_seconds = NOW;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "renew-manager-disabled",
        107,
    )
    .await;
    service
        .manage_client_lifecycle(&manager, disable, NOW)
        .await
        .unwrap();
    let mut renew = lifecycle_command("renew-disabled", ClientLifecycleAction::RenewAccess);
    renew.expected_client_epoch = 2;
    renew.expected_grant_epoch = 2;
    assert!(matches!(
        service.manage_client_lifecycle(&manager, renew, NOW).await,
        Err(ServiceError::ConsumerRefused {
            code: "access-renewal-refused",
            ..
        })
    ));
    let inventory = service
        .read_authority()
        .management_client_inventory(&manager, NOW)
        .unwrap();
    let due: Vec<_> = inventory
        .clients
        .iter()
        .filter(|row| row.renewal_due)
        .map(|row| row.client_id.as_str())
        .collect();
    assert_eq!(
        due,
        [MANAGEMENT_CLIENT],
        "the disabled client is not listed"
    );

    // Ended: the operator's own access outlives the product's.
    let (mut service, consumer) = onboarded_for(1_000 * DAY).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "renew-manager-ended",
        108,
    )
    .await;
    let filed = service
        .file_registration_request(&consumer, filing("renew-ended-filing"), NOW)
        .await
        .unwrap();
    service
        .decide_registration_request(
            &manager,
            applicant_decision(
                "renew-ended-approve",
                &filed.result.request_id,
                RegistrationDecision::Approve,
                None,
            ),
            NOW,
        )
        .await
        .unwrap();
    service
        .manage_application_lifecycle(
            &manager,
            application_command(
                "renew-ended-suspend",
                APPLICANT_APPLICATION,
                ApplicationLifecycleAction::Suspend,
            ),
            NOW,
        )
        .await
        .unwrap();
    let ended = NOW + 365 * DAY;
    let manager = token_at(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "renew-manager-after-end",
        109,
        ended,
    )
    .await;
    let renew = |key: &str| {
        let mut command = lifecycle_command(key, ClientLifecycleAction::RenewAccess);
        command.client_id = APPLICANT_CLIENT.to_owned();
        command.created_at_unix_seconds = ended;
        command
    };
    assert_eq!(
        refusal_code(
            service
                .manage_client_lifecycle(&manager, renew("renew-ended-suspended"), ended)
                .await
        ),
        "access-renewal-refused"
    );
    let mut reactivate = application_command(
        "renew-ended-reactivate",
        APPLICANT_APPLICATION,
        ApplicationLifecycleAction::Reactivate,
    );
    reactivate.created_at_unix_seconds = ended;
    service
        .manage_application_lifecycle(&manager, reactivate, ended)
        .await
        .unwrap();
    assert_eq!(
        refusal_code(
            service
                .manage_client_lifecycle(&manager, renew("renew-ended"), ended)
                .await
        ),
        "access-renewal-refused"
    );
}

/// Access that ends is never brought back, so a suspended application keeps its renewal warning
/// and can be renewed before the end. The renewal does not reactivate it.
#[tokio::test]
async fn a_suspended_applications_access_can_be_renewed_before_it_ends() {
    const DAY: u64 = 24 * 60 * 60;
    let (mut service, _) = onboarded_for(30 * DAY).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "renew-manager-suspended",
        107,
    )
    .await;
    let row = |service: &PersistedService<InMemoryStore>| {
        service
            .read_authority()
            .management_client_inventory(&manager, NOW)
            .unwrap()
            .clients
            .into_iter()
            .find(|row| row.client_id == CONSUMER_CLIENT)
            .unwrap()
    };
    let before = row(&service);
    assert!(before.renewal_due);

    service
        .manage_application_lifecycle(
            &manager,
            application_command(
                "renew-suspend",
                CONSUMER_APPLICATION,
                ApplicationLifecycleAction::Suspend,
            ),
            NOW,
        )
        .await
        .unwrap();
    let suspended = row(&service);
    assert!(suspended.renewal_due);
    assert_eq!(
        suspended.access_ends_at_unix_seconds,
        before.access_ends_at_unix_seconds
    );

    let mut renew = lifecycle_command("renew-suspended", ClientLifecycleAction::RenewAccess);
    renew.created_at_unix_seconds = NOW;
    let renewed = service
        .manage_client_lifecycle(&manager, renew, NOW)
        .await
        .unwrap();
    let ends_at = NOW + 365 * DAY;
    assert_eq!(renewed.result.access_ends_at_unix_seconds, Some(ends_at));
    let after = row(&service);
    assert_eq!(after.access_ends_at_unix_seconds, ends_at);
    assert!(!after.renewal_due);
    assert_eq!(
        after.application_state,
        ApplicationLifecycleState::Suspended
    );
    let assertion = jwt(
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "suspended-after-renewal",
    );
    assert!(
        service
            .commit(|service| service.exchange_client_assertion(
                ClientAssertionRequest {
                    client_id: CONSUMER_CLIENT,
                    client_assertion_type: CLIENT_ASSERTION_TYPE,
                    client_assertion: &assertion,
                },
                TokenEntropy::from_csprng([108; 32]).unwrap(),
                NOW,
            ))
            .await
            .is_err(),
        "the renewed application is still suspended"
    );
    service
        .manage_application_lifecycle(
            &manager,
            application_command(
                "renew-reactivate",
                CONSUMER_APPLICATION,
                ApplicationLifecycleAction::Reactivate,
            ),
            NOW,
        )
        .await
        .unwrap();
    token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "reactivated-after-renewal",
        109,
    )
    .await;
}

/// The operator's own access is renewed on the server, year after year, under the rules of a
/// product's renewal, and every start after it accepts the later end.
#[tokio::test]
async fn the_operators_own_access_is_renewed_on_the_server_every_year() {
    const DAY: u64 = 24 * 60 * 60;
    const YEAR: u64 = 365 * DAY;
    let store = InMemoryStore::new();
    let mut service = started_for(store.clone(), YEAR).await.unwrap();
    let operator_at =
        async |service: &mut PersistedService<InMemoryStore>, jti: &str, entropy, now| {
            token_at(
                service,
                MANAGEMENT_CLIENT,
                "management-key",
                11,
                jti,
                entropy,
                now,
            )
            .await
        };
    let own_row = |service: &PersistedService<InMemoryStore>, bearer: &str, now: u64| {
        let clients = service
            .read_authority()
            .management_client_inventory(bearer, now)
            .unwrap()
            .clients;
        let row = clients
            .into_iter()
            .find(|row| row.client_id == MANAGEMENT_CLIENT)
            .unwrap();
        (row.access_ends_at_unix_seconds, row.renewal_due)
    };
    let mut ends_at = NOW + YEAR;
    for year in 1..=4_u8 {
        // Not before the notice period, and only then a warning.
        let early = ends_at - 60 * DAY - 1;
        let refused = service.renew_operator_access(early).await.unwrap_err();
        assert!(
            matches!(
                refused,
                ServiceError::ConsumerRefused {
                    code: "access-renewal-refused",
                    ..
                }
            ),
            "{refused:?}"
        );
        let due = early + 1;
        let bearer = operator_at(&mut service, &format!("own-{year}"), 120 + year, early).await;
        assert_eq!(own_row(&service, &bearer, early), (ends_at, false));
        assert_eq!(own_row(&service, &bearer, due), (ends_at, true));

        // Still not over HTTP: a bearer cannot renew itself.
        let mut own = lifecycle_command(
            &format!("own-over-http-{year}"),
            ClientLifecycleAction::RenewAccess,
        );
        own.client_id = MANAGEMENT_CLIENT.to_owned();
        own.created_at_unix_seconds = due;
        assert!(matches!(
            service.manage_client_lifecycle(&bearer, own, due).await,
            Err(ServiceError::ConsumerRefused {
                code: "client-lifecycle-self-refused",
                ..
            })
        ));

        let renewed = service.renew_operator_access(due).await.unwrap();
        ends_at = due + YEAR;
        assert_eq!(renewed.result.client_id, MANAGEMENT_CLIENT);
        assert_eq!(renewed.result.access_ends_at_unix_seconds, Some(ends_at));
        // The open token goes on, and the history says who was renewed.
        assert_eq!(own_row(&service, &bearer, due), (ends_at, false));
        let query = BusinessHistoryRequest {
            cursor_position: None,
            upper_revision: None,
            limit: None,
            kind: Some(ratahq_store::BusinessEventKind::ClientRenewed),
            state: None,
            from_unix_seconds: Some(due),
            to_unix_seconds: None,
            identifier: None,
        };
        let page = service
            .read_authority_handle()
            .management_business_history(&bearer, query, due)
            .await
            .unwrap();
        assert_eq!(page.events.len(), 1, "{:?}", page.events);
        assert_eq!(
            page.events[0].operation_id.as_deref(),
            Some(renewed.result.operation_id.as_str())
        );
        // A second run reaches no further, so it is refused.
        assert!(service.renew_operator_access(due + 1).await.is_err());

        // The server starts again with the setup files it has always had.
        service = started_for(store.clone(), YEAR)
            .await
            .unwrap_or_else(|error| panic!("start after renewal {year}: {error}"));
    }
}

/// Access that ended is not brought back on the server either.
#[tokio::test]
async fn ended_operator_access_is_not_renewed() {
    const DAY: u64 = 24 * 60 * 60;
    let mut service = started_for(InMemoryStore::new(), 30 * DAY).await.unwrap();
    let refused = service
        .renew_operator_access(NOW + 30 * DAY)
        .await
        .unwrap_err();
    assert!(
        matches!(
            &refused,
            ServiceError::ConsumerRefused { code: "access-renewal-refused", detail }
                if detail == "this access has already ended"
        ),
        "{refused:?}"
    );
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
        .read_authority()
        .registration_requests(&manager, "pending", lapse)
        .await
        .unwrap();
    assert!(pending.requests.is_empty());
    assert!(matches!(
        service
            .read_authority()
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
        .read_authority()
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
            .read_authority()
            .registration_requests(&consumer, "pending", NOW)
            .await
            .map(|_| ()),
        service
            .read_authority()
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
            .read_authority()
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
/// nothing, and an exact retry is not replayed — the retained claim refuses it instead.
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
    let subject = provision_member(&mut service, "subject", CONSUMER_APPLICATION, TENANT).await;
    let original = service
        .submit_typed_claim(
            &consumer,
            claim_command("expiry", "claim-expiry", &subject),
            NOW,
        )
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
            .read_authority_handle()
            .get_consumer_operation::<TypedClaimResult>(
                &late,
                &original.result.operation_id,
                "trust-submit",
                later,
            )
            .await
            .unwrap()
            .is_none()
    );
    // The expired receipt no longer replays, but the claim it admitted is retained ledger
    // state, so the exact resubmission refuses as a claim conflict rather than replaying.
    assert!(matches!(
        service
            .submit_typed_claim(
                &late,
                claim_command("expiry", "claim-expiry", &subject),
                later,
            )
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "claim-conflict",
            ..
        })
    ));
    // The receipt has expired, so new semantic content is a new generation under the same
    // scoped key. Its operation/history identity must differ from the retained generation.
    let fresh = service
        .submit_typed_claim(
            &late,
            claim_command("expiry", "claim-expiry-fresh", &subject),
            later,
        )
        .await
        .unwrap();
    assert_ne!(original.result.operation_id, fresh.result.operation_id);
    assert!(!service.is_poisoned());
    assert!(
        service
            .read_authority_handle()
            .get_consumer_operation::<TypedClaimResult>(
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
        .read_authority_handle()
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
    let revision_before_conflict = service.revision();
    assert!(matches!(
        service
            .submit_typed_claim(
                &late,
                claim_command("expiry", "claim-expiry-changed", &subject),
                later,
            )
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "idempotency-conflict",
            ..
        })
    ));
    assert_eq!(service.revision(), revision_before_conflict);
    assert!(!service.is_poisoned());

    let unrelated_result = service
        .submit_typed_claim(
            &late,
            claim_command("after-expiry", "claim-after-expiry", &subject),
            later,
        )
        .await
        .unwrap();
    assert!(!service.is_poisoned());
    assert_ne!(
        fresh.result.operation_id,
        unrelated_result.result.operation_id
    );
}

#[tokio::test]
async fn management_dispute_lookup_selects_one_application_and_reauthorizes_release() {
    let mut authority = initial_authority();
    let mut second = second_tenant_package();
    second.tenant_template = tenant_wire(TENANT);
    second.application_template =
        application_wire("application-secondary", TENANT, "credential-secondary-v1");
    second.registration.tenant_id = TENANT.to_owned();
    second.grant.tenant_id = TENANT.to_owned();
    authority.approved_packages.push(second);
    let mut service = initialized_with(InMemoryStore::new(), authority).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-dispute-scope",
        91,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("dispute-primary-onboard"), NOW)
        .await
        .unwrap();
    service
        .onboard_workload(
            &manager,
            ManagementOnboardingCommand {
                idempotency_key: command_key("dispute-secondary-onboard"),
                created_at_unix_seconds: NOW,
                application_id: "application-secondary".to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    let first = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "first-dispute-scope",
        92,
    )
    .await;
    let second = token(
        &mut service,
        "client-secondary",
        "secondary-key",
        16,
        "second-dispute-scope",
        93,
    )
    .await;
    let second_subject =
        provision_member(&mut service, "subject", "application-secondary", TENANT).await;
    admit_claim(&mut service, &first, "same-local-claim").await;
    admit_claim_as(&mut service, &second, "same-local-claim", &second_subject).await;
    apply_lifecycle(
        &mut service,
        &second,
        "second-dispute",
        "same-local-claim",
        ContributionLifecycleKind::Dispute,
        None,
    )
    .await;
    for (application, expected) in [
        (CONSUMER_APPLICATION, ContributionClaimState::Active),
        ("application-secondary", ContributionClaimState::Disputed),
    ] {
        let fetched = service
            .read_authority()
            .prepare_management_dispute_state_read(&manager, application, "same-local-claim", NOW)
            .unwrap()
            .fetch()
            .await;
        let result = service
            .read_authority()
            .finalize_dispute_state_read(fetched, NOW)
            .unwrap();
        assert_eq!(result.claim_id, "same-local-claim");
        assert_eq!(result.state, expected);
    }
    admit_claim_as(
        &mut service,
        &second,
        "secondary-only-claim",
        &second_subject,
    )
    .await;
    let fetched = service
        .read_authority()
        .prepare_management_dispute_state_read(
            &manager,
            CONSUMER_APPLICATION,
            "secondary-only-claim",
            NOW,
        )
        .unwrap()
        .fetch()
        .await;
    assert!(matches!(
        service
            .read_authority()
            .finalize_dispute_state_read(fetched, NOW),
        Err(ServiceError::ConsumerRefused {
            code: "claim-not-found",
            ..
        })
    ));
    assert!(matches!(
        service
            .read_authority()
            .prepare_management_dispute_state_read(
                &manager,
                "application-unregistered",
                "same-local-claim",
                NOW,
            ),
        Err(ServiceError::ConsumerRefused {
            code: "claim-not-found",
            ..
        })
    ));
    assert!(matches!(
        service
            .read_authority()
            .prepare_management_dispute_state_read(
                &first,
                CONSUMER_APPLICATION,
                "same-local-claim",
                NOW,
            ),
        Err(ServiceError::ClientAuth(_))
    ));
    let fetched = service
        .read_authority()
        .prepare_management_dispute_state_read(
            &manager,
            CONSUMER_APPLICATION,
            "same-local-claim",
            NOW,
        )
        .unwrap()
        .fetch()
        .await;
    assert!(matches!(
        service
            .read_authority()
            .finalize_dispute_state_read(fetched, NOW + 3_601),
        Err(ServiceError::ClientAuth(_))
    ));
}

/// Owner-presentation grant isolation, finding 3: a source scope's matched rows must never
/// authorize the caller's own scope. The caller presents no claim of its own and no
/// standalone grant; only the source application's scope carries a matching row. Before the
/// caller-scope probe, the union `matched_grant` released this read.
#[tokio::test]
async fn source_scope_match_never_authorizes_the_callers_own_scope() {
    let mut authority = initial_authority();
    let mut secondary = second_tenant_package();
    secondary.tenant_template = tenant_wire(TENANT);
    secondary.application_template =
        application_wire("application-secondary", TENANT, "credential-secondary-v1");
    secondary.registration.tenant_id = TENANT.to_owned();
    secondary.grant.tenant_id = TENANT.to_owned();
    authority.approved_packages.push(secondary);
    let mut service = initialized_with(InMemoryStore::new(), authority).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-source-scope",
        55,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("primary-source-scope"), NOW)
        .await
        .unwrap();
    service
        .onboard_workload(
            &manager,
            ManagementOnboardingCommand {
                idempotency_key: command_key("secondary-source-scope"),
                created_at_unix_seconds: NOW,
                application_id: "application-secondary".to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    let caller = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "caller-source-scope",
        56,
    )
    .await;
    let source = token(
        &mut service,
        "client-secondary",
        "secondary-key",
        16,
        "source-source-scope",
        57,
    )
    .await;
    service.publish_sharing_for_test();
    // One person, two per-application membership handles; the caller passes its own handle.
    let caller_handle = member(&mut service).await;
    let source_handle =
        provision_member(&mut service, "subject", "application-secondary", TENANT).await;
    // The source scope carries a claim matching the request tuple; the caller scope has
    // none. Stored grants validate the grant id as a canonical idempotency key, so the claim
    // consent tuple, the standalone registration, and the read request all name one
    // well-formed id.
    const ISOLATION_GRANT: &str = "grant-source-scope-isolation";
    let mut source_claim = typed_claim_for(&source_handle, "source-scope-claim");
    source_claim.envelope.consent_grant_id = ISOLATION_GRANT.to_owned();
    service
        .submit_typed_claim(
            &source,
            SubmitTypedClaimCommand {
                idempotency_key: command_key("source-scope-claim"),
                created_at_unix_seconds: NOW,
                expected_participation_epoch: 1,
                claim: source_claim,
            },
            NOW,
        )
        .await
        .unwrap();
    // The source application consents to cross-application selection with a standalone grant
    // bound to its own handle — the caller registers no grant of its own.
    service
        .register_owner_presentation_grant(
            &source,
            ratahq_service::RegisterOwnerPresentationGrantCommand {
                idempotency_key: command_key("source-scope-grant"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: ISOLATION_GRANT.to_owned(),
                subject: source_handle,
                purpose: ContributionPurpose::LivingRecord,
                recipient: "recipient".to_owned(),
                period: contribution_period(),
                expected_consent_revision: 0,
            },
            NOW,
        )
        .await
        .unwrap();
    let mut request = projection_request_for(&caller_handle);
    request.owner_presentation_grant_id = ISOLATION_GRANT.to_owned();
    request.sources = vec!["application-secondary".to_owned()];
    assert!(matches!(
        service
            .read_authority_handle()
            .owner_presented_passport_projection(&caller, request, || NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "owner-presentation-refused",
            ..
        })
    ));
}

/// Owner-presentation grant fencing: a standalone grant committed between fetch and
/// finalize is a consent generation change, so the frozen witness no longer matches and
/// the read is refused rather than legalized on moving authority.
#[tokio::test]
async fn grant_arriving_during_fetch_refuses_the_fetched_snapshot() {
    let (mut service, token) = onboarded().await;
    member(&mut service).await;
    const MID_FETCH_GRANT: &str = "grant-mid-fetch-registration";
    let mut request = projection_request();
    request.owner_presentation_grant_id = MID_FETCH_GRANT.to_owned();
    let prepared = service
        .read_authority()
        .prepare_passport_read(&token, request, NOW)
        .unwrap();
    let fetched = prepared.fetch().await;
    service
        .register_owner_presentation_grant(
            &token,
            ratahq_service::RegisterOwnerPresentationGrantCommand {
                idempotency_key: command_key("mid-fetch-grant"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: MID_FETCH_GRANT.to_owned(),
                subject: subject_handle(),
                purpose: ContributionPurpose::LivingRecord,
                recipient: "recipient".to_owned(),
                period: contribution_period(),
                expected_consent_revision: 0,
            },
            NOW,
        )
        .await
        .unwrap();
    assert!(matches!(
        service
            .read_authority()
            .finalize_passport_read(fetched, NOW),
        Err(ServiceError::ConsumerRefused {
            code: "owner-presentation-refused",
            ..
        })
    ));
}

/// Grant lifecycle CAS: every mutation carries the membership's consent revision.
/// A stale expectation is refused `owner-presentation-revision`; a narrow outside the
/// stored period is refused `owner-presentation-refused`; the effective mutation
/// advances the revision exactly once.
#[tokio::test]
async fn owner_grant_mutation_enforces_consent_revision_cas() {
    let (mut service, token) = onboarded().await;
    member(&mut service).await;
    const CAS_GRANT: &str = "grant-consent-revision-cas";
    service
        .register_owner_presentation_grant(
            &token,
            ratahq_service::RegisterOwnerPresentationGrantCommand {
                idempotency_key: command_key("cas-grant-register"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: CAS_GRANT.to_owned(),
                subject: subject_handle(),
                purpose: ContributionPurpose::LivingRecord,
                recipient: "recipient".to_owned(),
                period: contribution_period(),
                expected_consent_revision: 0,
            },
            NOW,
        )
        .await
        .unwrap();
    // The expected revision is part of the request: the same key with another one conflicts.
    assert!(matches!(
        service
            .register_owner_presentation_grant(
                &token,
                ratahq_service::RegisterOwnerPresentationGrantCommand {
                    idempotency_key: command_key("cas-grant-register"),
                    created_at_unix_seconds: NOW,
                    owner_presentation_grant_id: CAS_GRANT.to_owned(),
                    subject: subject_handle(),
                    purpose: ContributionPurpose::LivingRecord,
                    recipient: "recipient".to_owned(),
                    period: contribution_period(),
                    expected_consent_revision: 5,
                },
                NOW,
            )
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "idempotency-conflict",
            ..
        })
    ));
    // A period exceeding the stored bounds is refused as a narrow regardless of revision.
    assert!(matches!(
        service
            .narrow_owner_presentation_grant(
                &token,
                ratahq_service::NarrowOwnerPresentationGrantCommand {
                    idempotency_key: command_key("cas-narrow-outside"),
                    created_at_unix_seconds: NOW,
                    owner_presentation_grant_id: CAS_GRANT.to_owned(),
                    subject: subject_handle(),
                    period: ContributionPeriod {
                        starts_at_unix_seconds: NOW - 100,
                        ends_at_unix_seconds: NOW + 200,
                    },
                    expected_consent_revision: 1,
                },
                NOW,
            )
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "owner-presentation-refused",
            ..
        })
    ));
    // A strictly contained period under a stale revision names the consent CAS.
    assert!(matches!(
        service
            .narrow_owner_presentation_grant(
                &token,
                ratahq_service::NarrowOwnerPresentationGrantCommand {
                    idempotency_key: command_key("cas-narrow-stale"),
                    created_at_unix_seconds: NOW,
                    owner_presentation_grant_id: CAS_GRANT.to_owned(),
                    subject: subject_handle(),
                    period: ContributionPeriod {
                        starts_at_unix_seconds: NOW - 50,
                        ends_at_unix_seconds: NOW + 50,
                    },
                    expected_consent_revision: 0,
                },
                NOW,
            )
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "owner-presentation-revision",
            ..
        })
    ));
    // The stored grant is untouched by both refusals.
    let status = service
        .read_authority()
        .inspect_owner_presentation_grant(&token, CAS_GRANT, &subject_handle(), NOW)
        .unwrap();
    assert_eq!(status.consent_revision, 1);
    assert_eq!(status.grant.unwrap().period_ends_at_unix_seconds, NOW + 100);
    // The contained narrow succeeds at the current revision and advances it once.
    service
        .narrow_owner_presentation_grant(
            &token,
            ratahq_service::NarrowOwnerPresentationGrantCommand {
                idempotency_key: command_key("cas-narrow-commit"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: CAS_GRANT.to_owned(),
                subject: subject_handle(),
                period: ContributionPeriod {
                    starts_at_unix_seconds: NOW - 50,
                    ends_at_unix_seconds: NOW + 50,
                },
                expected_consent_revision: 1,
            },
            NOW,
        )
        .await
        .unwrap();
    let status = service
        .read_authority()
        .inspect_owner_presentation_grant(&token, CAS_GRANT, &subject_handle(), NOW)
        .unwrap();
    assert_eq!(status.consent_revision, 2);
    assert_eq!(status.grant.unwrap().period_ends_at_unix_seconds, NOW + 50);
    // Withdraw at the fresh revision; afterwards the tombstone CAS still enforces, so a
    // replacement create against revision zero is refused.
    service
        .withdraw_owner_presentation_grant(
            &token,
            ratahq_service::WithdrawOwnerPresentationGrantCommand {
                idempotency_key: command_key("cas-grant-withdraw"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: CAS_GRANT.to_owned(),
                subject: subject_handle(),
                expected_consent_revision: 2,
            },
            NOW,
        )
        .await
        .unwrap();
    let status = service
        .read_authority()
        .inspect_owner_presentation_grant(&token, CAS_GRANT, &subject_handle(), NOW)
        .unwrap();
    assert_eq!(status.consent_revision, 3);
    assert!(status.grant.is_none());
    assert!(matches!(
        service
            .register_owner_presentation_grant(
                &token,
                ratahq_service::RegisterOwnerPresentationGrantCommand {
                    idempotency_key: command_key("cas-grant-recreate"),
                    created_at_unix_seconds: NOW,
                    owner_presentation_grant_id: CAS_GRANT.to_owned(),
                    subject: subject_handle(),
                    purpose: ContributionPurpose::LivingRecord,
                    recipient: "recipient".to_owned(),
                    period: contribution_period(),
                    expected_consent_revision: 0,
                },
                NOW,
            )
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "owner-presentation-revision",
            ..
        })
    ));
}

/// Membership lifecycle fencing: grants bound to one membership generation stop matching
/// across a suspend/reactivate cycle, and a read fetched mid-transition refuses on the
/// drifted witness. A fresh grant bound to the new generation re-admits reads.
#[tokio::test]
async fn owner_grant_suspend_reactivate_fences_prior_grants() {
    let (mut service, token) = onboarded().await;
    let membership = service
        .commit(|service| {
            service.provision_identity_membership(IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: TENANT.to_owned(),
                subject: "subject".to_owned(),
                participation_epoch: "epoch-consumer".to_owned(),
                account_user: "user-subject".to_owned(),
            })
        })
        .await
        .unwrap();
    const FENCED_GRANT: &str = "grant-membership-generation";
    service
        .register_owner_presentation_grant(
            &token,
            ratahq_service::RegisterOwnerPresentationGrantCommand {
                idempotency_key: command_key("fenced-grant-register"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: FENCED_GRANT.to_owned(),
                subject: membership.handle.clone(),
                purpose: ContributionPurpose::LivingRecord,
                recipient: "recipient".to_owned(),
                period: contribution_period(),
                expected_consent_revision: 0,
            },
            NOW,
        )
        .await
        .unwrap();
    let mut request = projection_request_for(&membership.handle);
    request.owner_presentation_grant_id = FENCED_GRANT.to_owned();
    // A read already fetched at the old generation refuses once the membership moves.
    let prepared = service
        .read_authority()
        .prepare_passport_read(&token, request.clone(), NOW)
        .unwrap();
    let fetched = prepared.fetch().await;
    service
        .commit(|service| {
            service.transition_identity_membership(
                MANAGEMENT_CLIENT,
                &membership.membership,
                ratahq_identity::MembershipTransition::Suspend,
                "fencing-test",
            )
        })
        .await
        .unwrap();
    assert!(matches!(
        service
            .read_authority()
            .finalize_passport_read(fetched, NOW),
        Err(ServiceError::ConsumerRefused { .. })
    ));
    service
        .commit(|service| {
            service.transition_identity_membership(
                MANAGEMENT_CLIENT,
                &membership.membership,
                ratahq_identity::MembershipTransition::Reactivate,
                "fencing-test",
            )
        })
        .await
        .unwrap();
    // The reactivated membership runs a new generation; the old grant no longer matches.
    assert!(matches!(
        service
            .read_authority_handle()
            .owner_presented_passport_projection(&token, request.clone(), || NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "owner-presentation-refused",
            ..
        })
    ));
    // Revocation stays legal even against a stale generation — the subject can always
    // pull consent; it still advances the revision.
    service
        .withdraw_owner_presentation_grant(
            &token,
            ratahq_service::WithdrawOwnerPresentationGrantCommand {
                idempotency_key: command_key("fenced-grant-withdraw"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: FENCED_GRANT.to_owned(),
                subject: membership.handle.clone(),
                expected_consent_revision: 1,
            },
            NOW,
        )
        .await
        .unwrap();
    // A fresh binding at the new generation re-admits reads.
    service
        .register_owner_presentation_grant(
            &token,
            ratahq_service::RegisterOwnerPresentationGrantCommand {
                idempotency_key: command_key("fenced-grant-rebound"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: "grant-rebound-generation".to_owned(),
                subject: membership.handle.clone(),
                purpose: ContributionPurpose::LivingRecord,
                recipient: "recipient".to_owned(),
                period: contribution_period(),
                expected_consent_revision: 2,
            },
            NOW,
        )
        .await
        .unwrap();
    let mut rebounded = request;
    rebounded.owner_presentation_grant_id = "grant-rebound-generation".to_owned();
    service
        .read_authority_handle()
        .owner_presented_passport_projection(&token, rebounded, || NOW)
        .await
        .unwrap();
}

/// Terminal membership reclaim: closing a departure removes the membership's grants and
/// its consent revision. A re-provisioned membership under the same handle starts at
/// revision zero — its capacity and CAS budget were freed with the departed generation.
#[tokio::test]
async fn terminal_membership_transition_reclaims_owner_grants() {
    let (mut service, token) = onboarded().await;
    let membership = service
        .commit(|service| {
            service.provision_identity_membership(IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: TENANT.to_owned(),
                subject: "subject".to_owned(),
                participation_epoch: "epoch-consumer".to_owned(),
                account_user: "user-subject".to_owned(),
            })
        })
        .await
        .unwrap();
    const DEPARTED_GRANT: &str = "grant-departed-membership";
    service
        .register_owner_presentation_grant(
            &token,
            ratahq_service::RegisterOwnerPresentationGrantCommand {
                idempotency_key: command_key("departed-grant-register"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: DEPARTED_GRANT.to_owned(),
                subject: membership.handle.clone(),
                purpose: ContributionPurpose::LivingRecord,
                recipient: "recipient".to_owned(),
                period: contribution_period(),
                expected_consent_revision: 0,
            },
            NOW,
        )
        .await
        .unwrap();
    // The operator channel refuses departure outright: it is the subject's own act.
    assert!(matches!(
        service
            .commit(|service| {
                service.transition_identity_membership(
                    MANAGEMENT_CLIENT,
                    &membership.membership,
                    ratahq_identity::MembershipTransition::Leave,
                    "fencing-test",
                )
            })
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "identity-authority-insufficient",
            ..
        })
    ));
    // The subject leaves and closes with its own capability (forged through test support:
    // no login exists in this journey).
    service
        .commit(|service| {
            let subject = ratahq_engine::SubjectId::new("subject").unwrap();
            let application =
                ratahq_identity::domain::ApplicationId::new(CONSUMER_APPLICATION).unwrap();
            let cap = service.identity().test_subject_capability(
                &subject,
                Some(&application),
                ratahq_identity::SubjectSessionClass::Ordinary,
            )?;
            let departure = service.subject_leave_application(cap)?;
            service.subject_close_departure(&departure)
        })
        .await
        .unwrap();
    // The terminated membership no longer admits — and so cannot be probed at all.
    assert!(matches!(
        service.read_authority().inspect_owner_presentation_grant(
            &token,
            DEPARTED_GRANT,
            &membership.handle,
            NOW
        ),
        Err(ServiceError::ConsumerRefused {
            code: "membership-not-admitted",
            ..
        })
    ));
    // Ordinary provisioning does not bring a person who left back in.
    let again = IdentityMembershipProvisioning {
        application: CONSUMER_APPLICATION.to_owned(),
        tenant: TENANT.to_owned(),
        subject: "subject".to_owned(),
        participation_epoch: "epoch-consumer".to_owned(),
        account_user: "user-subject".to_owned(),
    };
    assert!(matches!(
        service
            .commit(|service| service.provision_identity_membership(again.clone()))
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "identity-provisioning-refused",
            ..
        })
    ));
    // Re-provisioning the same pair yields a fresh generation whose consent ledger is
    // empty — register at revision zero, which would CAS-fail against reclaimed residue.
    let reprovisioned = service
        .commit(|service| {
            service.provision_joined_membership(IdentityMembershipProvisioning {
                application: CONSUMER_APPLICATION.to_owned(),
                tenant: TENANT.to_owned(),
                subject: "subject".to_owned(),
                participation_epoch: "epoch-consumer".to_owned(),
                account_user: "user-subject".to_owned(),
            })
        })
        .await
        .unwrap();
    assert_ne!(reprovisioned.handle, membership.handle);
    service
        .register_owner_presentation_grant(
            &token,
            ratahq_service::RegisterOwnerPresentationGrantCommand {
                idempotency_key: command_key("rebound-after-terminate"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: DEPARTED_GRANT.to_owned(),
                subject: reprovisioned.handle.clone(),
                purpose: ContributionPurpose::LivingRecord,
                recipient: "recipient".to_owned(),
                period: contribution_period(),
                expected_consent_revision: 0,
            },
            NOW,
        )
        .await
        .unwrap();
    let status = service
        .read_authority()
        .inspect_owner_presentation_grant(&token, DEPARTED_GRANT, &reprovisioned.handle, NOW)
        .unwrap();
    assert_eq!(status.consent_revision, 1);
    assert!(status.grant.is_some());
}

/// A withdrawn grant stays withdrawn across a snapshot/restart cycle: the tombstone,
/// the consent revision, and the projection refusal all survive restore.
#[tokio::test]
async fn owner_grant_withdraw_survives_restart() {
    let store = InMemoryStore::new();
    let mut service = initialized_with(store.clone(), initial_authority()).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-grant-restart",
        41,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("grant-restart"), NOW)
        .await
        .unwrap();
    let consumer = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "consumer-grant-restart",
        42,
    )
    .await;
    member(&mut service).await;
    const RESTART_GRANT: &str = "grant-restart-withdraw";
    service
        .register_owner_presentation_grant(
            &consumer,
            ratahq_service::RegisterOwnerPresentationGrantCommand {
                idempotency_key: command_key("restart-grant-register"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: RESTART_GRANT.to_owned(),
                subject: subject_handle(),
                purpose: ContributionPurpose::LivingRecord,
                recipient: "recipient".to_owned(),
                period: contribution_period(),
                expected_consent_revision: 0,
            },
            NOW,
        )
        .await
        .unwrap();
    service
        .withdraw_owner_presentation_grant(
            &consumer,
            ratahq_service::WithdrawOwnerPresentationGrantCommand {
                idempotency_key: command_key("restart-grant-withdraw"),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: RESTART_GRANT.to_owned(),
                subject: subject_handle(),
                expected_consent_revision: 1,
            },
            NOW,
        )
        .await
        .unwrap();
    let restarted = PersistedService::start(config(), store.clone())
        .await
        .unwrap();
    let status = restarted
        .read_authority()
        .inspect_owner_presentation_grant(&consumer, RESTART_GRANT, &subject_handle(), NOW)
        .unwrap();
    assert!(status.grant.is_none());
    assert_eq!(status.consent_revision, 2);
    let mut request = projection_request();
    request.owner_presentation_grant_id = RESTART_GRANT.to_owned();
    assert!(matches!(
        restarted
            .read_authority_handle()
            .owner_presented_passport_projection(&consumer, request, || NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "owner-presentation-refused",
            ..
        })
    ));
}

/// Same-tenant two-application fixture: the primary consumer app and
/// `application-secondary` are both approved and onboarded, returning the caller and source
/// workload tokens.
async fn two_app_onboarded() -> (PersistedService<InMemoryStore>, String, String) {
    let mut authority = initial_authority();
    let mut secondary = second_tenant_package();
    secondary.tenant_template = tenant_wire(TENANT);
    secondary.application_template =
        application_wire("application-secondary", TENANT, "credential-secondary-v1");
    secondary.registration.tenant_id = TENANT.to_owned();
    secondary.grant.tenant_id = TENANT.to_owned();
    authority.approved_packages.push(secondary);
    let mut service = initialized_with(InMemoryStore::new(), authority).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-two-app",
        77,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("primary-two-app"), NOW)
        .await
        .unwrap();
    service
        .onboard_workload(
            &manager,
            ManagementOnboardingCommand {
                idempotency_key: command_key("secondary-two-app"),
                created_at_unix_seconds: NOW,
                application_id: "application-secondary".to_owned(),
            },
            NOW,
        )
        .await
        .unwrap();
    let caller = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "caller-two-app",
        78,
    )
    .await;
    let source = token(
        &mut service,
        "client-secondary",
        "secondary-key",
        16,
        "source-two-app",
        79,
    )
    .await;
    (service, caller, source)
}

/// One standalone owner-presentation grant registered by `application`'s token for
/// `subject` (a handle inside that application), consenting to the shared request tuple.
async fn standalone_grant(
    service: &mut PersistedService<InMemoryStore>,
    token: &str,
    key: &str,
    grant_id: &str,
    subject: &str,
) {
    service
        .register_owner_presentation_grant(
            token,
            ratahq_service::RegisterOwnerPresentationGrantCommand {
                idempotency_key: command_key(key),
                created_at_unix_seconds: NOW,
                owner_presentation_grant_id: grant_id.to_owned(),
                subject: subject.to_owned(),
                purpose: ContributionPurpose::LivingRecord,
                recipient: "recipient".to_owned(),
                period: contribution_period(),
                expected_consent_revision: 0,
            },
            NOW,
        )
        .await
        .unwrap();
}

/// Cross-application selection, authorized: the caller's own scope and one explicitly named
/// source scope each carry a claim under the *same local claim id*. Union pagination must
/// emit both rows exactly once and terminate, driven entirely by the returned opaque
/// cursor.
#[tokio::test]
async fn source_scope_union_paginates_colliding_claim_ids_exactly_once() {
    let (mut service, caller, source) = two_app_onboarded().await;
    service.publish_sharing_for_test();
    let caller_handle = member(&mut service).await;
    let source_handle =
        provision_member(&mut service, "subject", "application-secondary", TENANT).await;
    const UNION_GRANT: &str = "grant-source-union-0001";
    for (token, handle, context) in [
        (&caller, caller_handle.as_str(), "caller-app-context"),
        (&source, source_handle.as_str(), "source-app-context"),
    ] {
        let mut claim = typed_claim_for(handle, "shared-local-claim");
        claim.envelope.consent_grant_id = UNION_GRANT.to_owned();
        claim.envelope.activity_context = context.to_owned();
        service
            .submit_typed_claim(
                token,
                SubmitTypedClaimCommand {
                    idempotency_key: command_key(&format!("claim-{context}")),
                    created_at_unix_seconds: NOW,
                    expected_participation_epoch: 1,
                    claim,
                },
                NOW,
            )
            .await
            .unwrap();
    }
    standalone_grant(
        &mut service,
        &caller,
        "caller-union-grant",
        UNION_GRANT,
        &caller_handle,
    )
    .await;
    standalone_grant(
        &mut service,
        &source,
        "source-union-grant",
        UNION_GRANT,
        &source_handle,
    )
    .await;
    let mut request = projection_request_for(&caller_handle);
    request.owner_presentation_grant_id = UNION_GRANT.to_owned();
    request.sources = vec!["application-secondary".to_owned()];
    request.limit = Some(1);
    let first = service
        .read_authority_handle()
        .owner_presented_passport_projection(&caller, request.clone(), || NOW)
        .await
        .unwrap();
    assert_eq!(first.signals.len(), 1);
    let cursor = first.next_cursor.unwrap();
    let second = service
        .read_authority_handle()
        .owner_presented_passport_projection(
            &caller,
            OwnerPresentedProjectionRequest {
                after_claim_id: Some(cursor),
                ..request.clone()
            },
            || NOW,
        )
        .await
        .unwrap();
    assert_eq!(second.signals.len(), 1);
    assert_eq!(second.next_cursor, None);
    // Both rows share the local claim id; the union distinguished them by record key.
    let contexts: Vec<_> = first
        .signals
        .iter()
        .chain(second.signals.iter())
        .map(|signal| signal.claim.envelope.activity_context.as_str())
        .collect();
    assert_eq!(contexts.len(), 2);
    assert!(contexts.contains(&"caller-app-context"));
    assert!(contexts.contains(&"source-app-context"));
    for signal in first.signals.iter().chain(second.signals.iter()) {
        assert_eq!(signal.claim.claim_id, "shared-local-claim");
    }
    // A cursor whose application is not among this read's scopes is refused, never widened.
    let foreign_key = format!("{TENANT}\u{1f}application-secondary\u{1f}shared-local-claim");
    let foreign_cursor =
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(foreign_key.as_bytes());
    let mut narrow = projection_request_for(&caller_handle);
    narrow.owner_presentation_grant_id = UNION_GRANT.to_owned();
    narrow.after_claim_id = Some(foreign_cursor);
    assert!(matches!(
        service
            .read_authority_handle()
            .owner_presented_passport_projection(&caller, narrow, || NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "owner-presentation-refused",
            ..
        })
    ));
    // So is a cursor that never decodes into a record key at all.
    let mut opaque = projection_request_for(&caller_handle);
    opaque.owner_presentation_grant_id = UNION_GRANT.to_owned();
    opaque.after_claim_id = Some("not-a-cursor".to_owned());
    assert!(matches!(
        service
            .read_authority_handle()
            .owner_presented_passport_projection(&caller, opaque, || NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "owner-presentation-refused",
            ..
        })
    ));
}

/// Until sharing between applications is published, a read answers from the caller's own
/// records only. Naming another application is refused in the same way whether or not the
/// person has an account there, even when that application registered a matching grant.
#[tokio::test]
async fn another_applications_records_are_refused_until_sharing_is_published() {
    let (mut service, caller, source) = two_app_onboarded().await;
    let caller_handle = member(&mut service).await;
    let source_handle =
        provision_member(&mut service, "subject", "application-secondary", TENANT).await;
    const GRANT: &str = "grant-before-sharing-0001";
    for (token, handle, key) in [
        (&caller, &caller_handle, "caller-before-sharing"),
        (&source, &source_handle, "source-before-sharing"),
    ] {
        standalone_grant(&mut service, token, key, GRANT, handle).await;
    }
    let request = |sources: &[&str]| {
        let mut request = projection_request_for(&caller_handle);
        request.owner_presentation_grant_id = GRANT.to_owned();
        request.sources = sources.iter().map(|source| (*source).to_owned()).collect();
        request
    };
    let reads = service.read_authority_handle();
    let mut refusals = Vec::new();
    for sources in [
        &["application-secondary"][..],
        &["application-never-joined"][..],
        &[CONSUMER_APPLICATION, "application-secondary"][..],
    ] {
        match reads
            .owner_presented_passport_projection(&caller, request(sources), || NOW)
            .await
        {
            Err(ServiceError::ConsumerRefused { code, detail }) => refusals.push((code, detail)),
            other => panic!("{sources:?} was not refused: {other:?}"),
        }
    }
    assert_eq!(refusals[0].0, "owner-presentation-refused");
    assert!(refusals.iter().all(|refusal| *refusal == refusals[0]));

    // The caller's own records are unaffected, named or not.
    for sources in [&[][..], &[CONSUMER_APPLICATION][..]] {
        reads
            .owner_presented_passport_projection(&caller, request(sources), || NOW)
            .await
            .unwrap();
    }

    // Control: the same grants admit the same read once sharing is published.
    service.publish_sharing_for_test();
    service
        .read_authority_handle()
        .owner_presented_passport_projection(&caller, request(&["application-secondary"]), || NOW)
        .await
        .unwrap();
}

/// Cross-application selection refusals: source scopes fail closed. A missing standalone
/// grant in the source application and a source with no membership for the same person are
/// refused; malformed source identifiers and empty segments are refused before admission.
#[tokio::test]
async fn source_scope_selection_fails_closed() {
    let (mut service, caller, source) = two_app_onboarded().await;
    service.publish_sharing_for_test();
    let caller_handle = member(&mut service).await;
    let source_handle =
        provision_member(&mut service, "subject", "application-secondary", TENANT).await;
    const SELECT_GRANT: &str = "grant-source-selection";
    standalone_grant(
        &mut service,
        &caller,
        "caller-selection-grant",
        SELECT_GRANT,
        &caller_handle,
    )
    .await;
    let mut request = projection_request_for(&caller_handle);
    request.owner_presentation_grant_id = SELECT_GRANT.to_owned();
    request.sources = vec!["application-secondary".to_owned()];
    // No standalone grant in the source application yet: refused.
    assert!(matches!(
        service
            .read_authority_handle()
            .owner_presented_passport_projection(&caller, request.clone(), || NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "owner-presentation-refused",
            ..
        })
    ));
    standalone_grant(
        &mut service,
        &source,
        "source-selection-grant",
        SELECT_GRANT,
        &source_handle,
    )
    .await;
    // With the source grant the same request is admitted (the union may be empty).
    service
        .read_authority_handle()
        .owner_presented_passport_projection(&caller, request.clone(), || NOW)
        .await
        .unwrap();
    // Naming the caller's own application as a source is a no-op, not a refusal.
    let mut self_named = request.clone();
    self_named.sources = vec![CONSUMER_APPLICATION.to_owned()];
    service
        .read_authority_handle()
        .owner_presented_passport_projection(&caller, self_named, || NOW)
        .await
        .unwrap();
    // A source where the same person holds no membership refuses opaquely.
    let mut unknown = request.clone();
    unknown.sources = vec!["application-never-joined".to_owned()];
    assert!(matches!(
        service
            .read_authority_handle()
            .owner_presented_passport_projection(&caller, unknown, || NOW)
            .await,
        Err(ServiceError::ConsumerRefused {
            code: "owner-presentation-refused",
            ..
        })
    ));
    // Malformed source identifiers, empty comma segments, and the source bound all refuse.
    for sources in [
        vec!["".to_owned()],
        vec!["application-secondary".to_owned(), "".to_owned()],
        vec!["bad source!".to_owned()],
        vec!["application-secondary".to_owned(); 9],
    ] {
        let mut refused = request.clone();
        refused.sources = sources;
        assert!(matches!(
            service
                .read_authority_handle()
                .owner_presented_passport_projection(&caller, refused, || NOW)
                .await,
            Err(ServiceError::ConsumerRefused {
                code: "owner-presentation-refused",
                ..
            })
        ));
    }
}

#[tokio::test]
async fn source_membership_refusals_do_not_disclose_linkage() {
    let (mut service, caller, _) = two_app_onboarded().await;
    service.publish_sharing_for_test();
    let caller_handle = member(&mut service).await;
    let source = service
        .commit(|service| {
            service.provision_joined_membership(IdentityMembershipProvisioning {
                application: "application-secondary".to_owned(),
                tenant: TENANT.to_owned(),
                subject: "subject".to_owned(),
                participation_epoch: "epoch-consumer".to_owned(),
                account_user: "user-subject".to_owned(),
            })
        })
        .await
        .unwrap();
    provision_member(
        &mut service,
        "subject",
        "application-other-tenant",
        "tenant-other",
    )
    .await;
    let public_refusal = |error| match error {
        ServiceError::ConsumerRefused { code, detail } => (code, detail),
        error => panic!("unexpected refusal: {error:?}"),
    };
    let mut request = projection_request_for(&caller_handle);
    request.owner_presentation_grant_id = "privacy-probe-grant-0001".to_owned();
    request.sources = vec!["application-secondary".to_owned()];
    // No caller grant is needed to reach source admission. None of these identity
    // states may be exposed to the workload, even before its own disclosure gate.
    let unconsented = public_refusal(
        service
            .read_authority_handle()
            .owner_presented_passport_projection(&caller, request.clone(), || NOW)
            .await
            .unwrap_err(),
    );
    assert_eq!(unconsented.0, "owner-presentation-refused");
    for application in ["application-never-joined", "application-other-tenant"] {
        request.sources = vec![application.to_owned()];
        let refused = service
            .read_authority_handle()
            .owner_presented_passport_projection(&caller, request.clone(), || NOW)
            .await
            .unwrap_err();
        assert_eq!(public_refusal(refused), unconsented);
    }
    service
        .commit(|service| {
            service.transition_identity_membership(
                MANAGEMENT_CLIENT,
                &source.membership,
                ratahq_identity::MembershipTransition::Suspend,
                "privacy-regression",
            )
        })
        .await
        .unwrap();
    request.sources = vec!["application-secondary".to_owned()];
    let suspended = service
        .read_authority_handle()
        .owner_presented_passport_projection(&caller, request, || NOW)
        .await
        .unwrap_err();
    assert_eq!(public_refusal(suspended), unconsented);
}

/// Membership-handle admission is opaque at the boundary: any subject text that is not an
/// exact canonical membership handle — including text that only *resolves* to one through
/// JSON escapes — gets the one `membership-not-admitted` refusal.
#[tokio::test]
async fn membership_subject_boundary_is_opaque() {
    let (mut service, token) = onboarded().await;
    let handle = member(&mut service).await;
    admit_claim(&mut service, &token, "boundary-claim").await;
    // A JSON-escaped rendering of a real handle must not pass admission. Escape the first
    // character unconditionally so the text always differs from any possible handle.
    let first = handle.chars().next().unwrap() as u32;
    let escaped = format!("\\u{first:04x}{}", &handle[1..]);
    for (index, subject) in [
        "not-a-handle".to_owned(),
        String::new(),
        escaped,
        format!("{handle}x"),
        handle.to_uppercase(),
    ]
    .into_iter()
    .enumerate()
    {
        let request = projection_request_for(&subject);
        assert!(matches!(
            service
                .read_authority_handle()
                .owner_presented_passport_projection(&token, request, || NOW)
                .await,
            Err(ServiceError::ConsumerRefused {
                code: "membership-not-admitted",
                ..
            })
        ));
        // Submissions through a malformed handle subject refuse the same way.
        assert!(matches!(
            service
                .submit_typed_claim(
                    &token,
                    SubmitTypedClaimCommand {
                        idempotency_key: command_key(&format!("submit-boundary-{index}")),
                        created_at_unix_seconds: NOW,
                        expected_participation_epoch: 1,
                        claim: typed_claim_for(&subject, "boundary-subject"),
                    },
                    NOW,
                )
                .await,
            Err(ServiceError::ConsumerRefused {
                code: "membership-not-admitted",
                ..
            })
        ));
    }
    // The real handle still admits both paths.
    service
        .read_authority_handle()
        .owner_presented_passport_projection(&token, projection_request_for(&handle), || NOW)
        .await
        .unwrap();
}

/// Multiple retained grants charge the reserved partition exactly: the canonical seal
/// stays inside the publication bound, restart re-validates the same ledgers, the grant
/// still authorizes its standalone read, and the MAX-limit recovery path keeps working —
/// the partition never spends the band reserved for recovery.
#[tokio::test]
async fn retained_grants_stay_inside_their_partition_through_seal_and_restart() {
    let store = InMemoryStore::new();
    let mut service = initialized_with(store.clone(), initial_authority()).await;
    let manager = token(
        &mut service,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-grant-partition",
        71,
    )
    .await;
    service
        .onboard_workload(&manager, onboarding("grant-partition-onboard"), NOW)
        .await
        .unwrap();
    let consumer = token(
        &mut service,
        CONSUMER_CLIENT,
        "consumer-key",
        12,
        "consumer-grant-partition",
        72,
    )
    .await;
    member(&mut service).await;
    // Several grants in one scope exercise per-entry metering, including the escaped
    // key separators and map framing the partition accounts byte for byte.
    for index in 0..4_usize {
        service
            .register_owner_presentation_grant(
                &consumer,
                ratahq_service::RegisterOwnerPresentationGrantCommand {
                    idempotency_key: command_key(&format!("sealed-grant-{index}")),
                    created_at_unix_seconds: NOW,
                    owner_presentation_grant_id: format!("grant-sealed-{index:016}"),
                    subject: subject_handle().to_owned(),
                    purpose: ContributionPurpose::LivingRecord,
                    recipient: format!("recipient-{index}"),
                    period: contribution_period(),
                    expected_consent_revision: index as u64,
                },
                NOW,
            )
            .await
            .unwrap();
    }
    // R8 phase 5: the committed head is within the publication bound and every grant is a
    // durable row under it.
    let fingerprint = service.state_fingerprint_for_test().unwrap();
    let head = store
        .get_service_snapshot(&OperatorPrincipal::new(OPERATOR).unwrap())
        .await
        .unwrap()
        .unwrap();
    assert!(head.snapshot.snapshot_bytes.len() <= ratahq_store::MAX_AUTHORITY_HEAD_BYTES);
    // Restart loads the rows through the component loaders: the same quotas, ledgers and
    // keys are re-proven before authority is usable again, and the live state is identical.
    let mut restarted = PersistedService::start(config(), store).await.unwrap();
    assert_eq!(restarted.state_fingerprint_for_test().unwrap(), fingerprint);
    let mut request = projection_request();
    request.owner_presentation_grant_id = "grant-sealed-0000000000000000".to_owned();
    request.recipient = "recipient-0".to_owned();
    let projection = restarted
        .read_authority_handle()
        .owner_presented_passport_projection(&consumer, request, || NOW)
        .await
        .unwrap();
    assert!(projection.signals.is_empty());
    // Recovery headroom: the MAX-limit path still admits commands with the grant
    // partition populated — its band is untouched by retained grants.
    let _post_restart_manager = token(
        &mut restarted,
        MANAGEMENT_CLIENT,
        "management-key",
        11,
        "manager-after-grants",
        73,
    )
    .await;
}
