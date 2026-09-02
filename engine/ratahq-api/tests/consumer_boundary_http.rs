#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use ed25519_dalek::{Signer, SigningKey};
use ratahq_api::consumer::{ConsumerAppState, consumer_router, consumer_router_with_limit};
use ratahq_api::dto::{
    ClientLifecycleRequest, ConsumerSubmissionRequest, ManagementOnboardingRequest,
};
use ratahq_authn::{
    AssuranceCatalog, AssuranceProfile, AssuranceProfileId, FactorClass, ProviderNamespaceId,
    ProviderRouteRegistry, StepUpBoundary,
};
use ratahq_engine::{
    AdmissionPolicySet, AssertedControl, AuthorityGroup, AuthorityGroupId, AuthorityPolicy,
    ControlReceiptContent, ControllerId, DisplayAnnex, EvidenceEpochId, FirstPartyControlRoster,
    IssuerId, OperatorPrincipal, PolicyScopeId, SignedControlReceipt, SubjectId,
};
use ratahq_identity::HandleDerivationKey;
use ratahq_service::{
    ApplicationActivationDecision, ApprovedConsumerPackage, InitialManagementAuthority,
    LocalGenesisApproval, PersistedService, ServiceConfig,
    client_auth::{ClientAuthError, RegisteredWorkloadClient, RetentionPolicy, WorkloadGrant},
    custody::CustodyMaterial,
    service::InstanceId,
};
use ratahq_store::InMemoryStore;
use ratahq_tenancy::{
    GenesisDeploymentId, GenesisIdentity, GenesisRegistryPlan,
    domain::{
        ApplicationId, ApplicationLifecycleState, ApprovalReference, AssuranceTierId, AttemptId,
        ConsequenceClass, CredentialReference, Environment, IntegrationCapabilityId,
        OperatorReference, PolicyVersion, QuotaClass, QuotaProfileId, ResidencyProfileId, TenantId,
        TenantKind, TransitionReason, UnixSeconds,
    },
    lifecycle::RecordedApprovals,
    record::{
        ApplicationRecord, ApplicationRecordWire, DisplayMetadata, DisplayMetadataWire,
        QuotaProfile, QuotaProfileWire, TenantRecord, TenantRecordWire,
    },
};
use serde_json::{Value, json};
use tower::ServiceExt;

const OPERATOR: &str = "operator-http-consumer";
const TENANT: &str = "tenant-http-management";
const MANAGEMENT_APPLICATION: &str = "application-http-management";
const MANAGEMENT_CLIENT: &str = "client-http-management";
const TOKEN_AUDIENCE: &str = "https://api.ratahq.test/api/v1/token";
static JTI_SEQUENCE: AtomicU64 = AtomicU64::new(1);

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn signing_key(byte: u8) -> SigningKey {
    SigningKey::from_bytes(&[byte; 32])
}

fn quota() -> QuotaProfile {
    QuotaProfile::new(QuotaProfileWire {
        profile: QuotaProfileId::new("quota-http-v1").unwrap(),
        ceilings: QuotaClass::ALL
            .into_iter()
            .map(|class| (class, 100))
            .collect(),
    })
    .unwrap()
}

fn application_wire(application: &str, tenant: &str, credential: &str) -> ApplicationRecordWire {
    ApplicationRecordWire {
        application: ApplicationId::new(application).unwrap(),
        owning_tenant: TenantId::new(tenant).unwrap(),
        environment: Environment::Production,
        display: DisplayMetadata::new(DisplayMetadataWire {
            display_name: "HTTP consumer application".to_owned(),
            description: String::new(),
        })
        .unwrap(),
        verified_operator: OperatorReference::new("operator-http-custodian").unwrap(),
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

fn tenant_wire(at: u64) -> TenantRecordWire {
    TenantRecordWire {
        tenant: TenantId::new(TENANT).unwrap(),
        kind: TenantKind::Ordinary,
        display: DisplayMetadata::new(DisplayMetadataWire {
            display_name: "HTTP management tenant".to_owned(),
            description: String::new(),
        })
        .unwrap(),
        accountable_operator: OperatorReference::new("operator-http-custodian").unwrap(),
        created_at: UnixSeconds(at),
    }
}

fn genesis_plan(at: u64) -> GenesisRegistryPlan {
    let credential = CredentialReference::new("credential-http-management").unwrap();
    let tenant = TenantRecord::new(tenant_wire(at)).unwrap();
    let application = ApplicationRecord::new(application_wire(
        MANAGEMENT_APPLICATION,
        TENANT,
        credential.as_str(),
    ))
    .unwrap();
    GenesisRegistryPlan::new(
        GenesisDeploymentId::new("deployment-http-consumer").unwrap(),
        GenesisIdentity::new("identity-http-consumer").unwrap(),
        tenant,
        application,
        credential,
        None,
        UnixSeconds(at + 10_000),
    )
    .unwrap()
}

fn config(at: u64) -> ServiceConfig {
    let profile = AssuranceProfileId::new("assurance.passkey.v1").unwrap();
    ServiceConfig {
        operator: OperatorPrincipal::new(OPERATOR).unwrap(),
        instance_id: InstanceId::new("instance-http-consumer").unwrap(),
        control_scope: (
            ratahq_authz::TenantId::new("tenant-http-control").unwrap(),
            ratahq_authz::ApplicationId::new("application-http-control").unwrap(),
        ),
        local_genesis_approval: Some(
            LocalGenesisApproval::new(
                AttemptId::new("attempt-http-consumer").unwrap(),
                &genesis_plan(at),
            )
            .unwrap(),
        ),
        handle_key: HandleDerivationKey::new("http-consumer-handle-key").unwrap(),
        custody: CustodyMaterial {
            identity_snapshot: [101; 32],
            authn_snapshot: [102; 32],
            authz_snapshot: [103; 32],
            session_signing: [104; 32],
            directory_snapshot: [105; 32],
            registry_snapshot: [106; 32],
            session_signing_key_id: "http-session-key.v1".to_owned(),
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
    let issuer = IssuerId::new("issuer-http-control").unwrap();
    let group = AuthorityGroupId::new("authority-http-one").unwrap();
    let policies = ["alice", "bob"]
        .into_iter()
        .map(|subject| {
            let subject = SubjectId::new(subject).unwrap();
            let policy = AuthorityPolicy::new(
                OperatorPrincipal::new(OPERATOR).unwrap(),
                subject.clone(),
                EvidenceEpochId::new("evidence-http-v1").unwrap(),
                PolicyScopeId::new("policy-http-v1").unwrap(),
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

fn threshold_two_admission_policies() -> AdmissionPolicySet {
    let groups = BTreeMap::from([
        (
            AuthorityGroupId::new("authority-http-one").unwrap(),
            AuthorityGroup {
                members: BTreeMap::from([(
                    IssuerId::new("issuer-http-control").unwrap(),
                    signing_key(31)
                        .verifying_key()
                        .as_bytes()
                        .iter()
                        .map(|byte| format!("{byte:02x}"))
                        .collect(),
                )]),
            },
        ),
        (
            AuthorityGroupId::new("authority-http-two").unwrap(),
            AuthorityGroup {
                members: BTreeMap::from([(
                    IssuerId::new("issuer-http-control-two").unwrap(),
                    signing_key(32)
                        .verifying_key()
                        .as_bytes()
                        .iter()
                        .map(|byte| format!("{byte:02x}"))
                        .collect(),
                )]),
            },
        ),
    ]);
    let policies = ["alice", "bob"]
        .into_iter()
        .map(|subject| {
            let subject = SubjectId::new(subject).unwrap();
            let policy = AuthorityPolicy::new(
                OperatorPrincipal::new(OPERATOR).unwrap(),
                subject.clone(),
                EvidenceEpochId::new("evidence-http-v1").unwrap(),
                PolicyScopeId::new("policy-http-v1").unwrap(),
                groups.clone(),
                2,
            )
            .unwrap();
            (subject, policy)
        })
        .collect();
    AdmissionPolicySet::new(policies).unwrap()
}

fn initial_authority(at: u64) -> InitialManagementAuthority {
    InitialManagementAuthority {
        registration: RegisteredWorkloadClient {
            client_id: MANAGEMENT_CLIENT.to_owned(),
            token_endpoint_audience: TOKEN_AUDIENCE.to_owned(),
            key_id: "management-http-key".to_owned(),
            verifying_key: signing_key(11).verifying_key().to_bytes(),
            enabled: true,
            client_epoch: 1,
            key_epoch: 1,
            workload_id: "workload-http-management".to_owned(),
            application_id: MANAGEMENT_APPLICATION.to_owned(),
            tenant_id: TENANT.to_owned(),
            environment: "production".to_owned(),
            credential_reference: "credential-http-management".to_owned(),
        },
        grant: WorkloadGrant {
            client_id: MANAGEMENT_CLIENT.to_owned(),
            workload_id: "workload-http-management".to_owned(),
            application_id: MANAGEMENT_APPLICATION.to_owned(),
            tenant_id: TENANT.to_owned(),
            environment: "production".to_owned(),
            audience: "ratahq-consumer-api".to_owned(),
            purpose: "consumer-management".to_owned(),
            scopes: vec!["management-onboard".to_owned()],
            mandate_epoch: 1,
            grant_epoch: 1,
            policy_root_epoch: 1,
            expires_at: at + 3_600,
        },
        approved_packages: vec![ApprovedConsumerPackage {
            tenant_template: tenant_wire(at),
            application_template: application_wire(
                "application-http-consumer",
                TENANT,
                "credential-http-consumer",
            ),
            registration: RegisteredWorkloadClient {
                client_id: "client-http-consumer".to_owned(),
                token_endpoint_audience: TOKEN_AUDIENCE.to_owned(),
                key_id: "consumer-http-key".to_owned(),
                verifying_key: signing_key(12).verifying_key().to_bytes(),
                enabled: true,
                client_epoch: 1,
                key_epoch: 1,
                workload_id: "workload-http-consumer".to_owned(),
                application_id: "application-http-consumer".to_owned(),
                tenant_id: TENANT.to_owned(),
                environment: "production".to_owned(),
                credential_reference: "credential-http-consumer".to_owned(),
            },
            grant: WorkloadGrant {
                client_id: "client-http-consumer".to_owned(),
                workload_id: "workload-http-consumer".to_owned(),
                application_id: "application-http-consumer".to_owned(),
                tenant_id: TENANT.to_owned(),
                environment: "production".to_owned(),
                audience: "ratahq-consumer-api".to_owned(),
                purpose: "trust-computation".to_owned(),
                scopes: vec!["trust-submit".to_owned()],
                mandate_epoch: 1,
                grant_epoch: 1,
                policy_root_epoch: 1,
                expires_at: at + 3_600,
            },
            roster: roster(),
            admission_policies: admission_policies(),
            activation: ApplicationActivationDecision {
                approvals: RecordedApprovals::new([
                    ApprovalReference::new("consumer-approval-http-one").unwrap(),
                    ApprovalReference::new("consumer-approval-http-two").unwrap(),
                ])
                .unwrap(),
                reason: TransitionReason::new("reviewed-http-consumer-onboarding").unwrap(),
                effective_at: at.saturating_sub(2),
            },
            application_registration_at: at.saturating_sub(3),
            application_credential_expires_at: at + 3_600,
        }],
        management_activation: ApplicationActivationDecision {
            approvals: RecordedApprovals::new([
                ApprovalReference::new("management-approval-http-one").unwrap(),
                ApprovalReference::new("management-approval-http-two").unwrap(),
            ])
            .unwrap(),
            reason: TransitionReason::new("reviewed-http-management-activation").unwrap(),
            effective_at: at.saturating_sub(10),
        },
        retention_policy: RetentionPolicy {
            idempotency_max_age_seconds: 600,
            idempotency_max_future_skew_seconds: 10,
            replay_horizon_seconds: 610,
            max_operations: 128,
            max_assertion_replays: 128,
            max_tokens: 128,
        },
    }
}

async fn initialized_service() -> PersistedService<InMemoryStore> {
    initialized_service_with_policies(admission_policies()).await
}

async fn initialized_service_with_policies(
    policies: AdmissionPolicySet,
) -> PersistedService<InMemoryStore> {
    let at = now();
    let store = InMemoryStore::new();
    let mut service = PersistedService::start(config(at), store).await.unwrap();
    service
        .genesis(
            genesis_plan(at),
            AttemptId::new("attempt-http-consumer").unwrap(),
            UnixSeconds(at),
        )
        .await
        .unwrap();
    let mut authority = initial_authority(at);
    authority.approved_packages[0].admission_policies = policies;
    service
        .commit(|owner| owner.install_initial_management_authority(authority))
        .await
        .unwrap();
    service
}

async fn app() -> Router {
    consumer_router(
        ConsumerAppState::new(initialized_service().await, "https://api.ratahq.test").unwrap(),
    )
}

async fn threshold_two_app() -> Router {
    consumer_router(
        ConsumerAppState::new(
            initialized_service_with_policies(threshold_two_admission_policies()).await,
            "https://api.ratahq.test",
        )
        .unwrap(),
    )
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

fn assertion(client: &str, key_id: &str, seed: u8) -> String {
    let at = now();
    let jti = JTI_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let header = base64url(format!(r#"{{"alg":"EdDSA","kid":"{key_id}","typ":"JWT"}}"#).as_bytes());
    let claims = base64url(
        format!(
            r#"{{"iss":"{client}","sub":"{client}","aud":"{TOKEN_AUDIENCE}","iat":{at},"exp":{},"jti":"http-{jti}"}}"#,
            at + 120
        )
        .as_bytes(),
    );
    let input = format!("{header}.{claims}");
    let signature = signing_key(seed).sign(input.as_bytes());
    format!("{input}.{}", base64url(&signature.to_bytes()))
}

async fn send(app: &Router, request: Request<Body>) -> (StatusCode, axum::http::HeaderMap, Value) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    let body = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap()
    };
    (status, headers, body)
}

fn request(method: &str, path: &str, body: impl Into<Body>, token: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    builder.body(body.into()).unwrap()
}

fn command_request(path: &str, mut body: Value, token: &str) -> Request<Body> {
    let idempotency_key = body
        .as_object_mut()
        .and_then(|object| object.remove("idempotency_key"))
        .and_then(|value| value.as_str().map(str::to_owned))
        .expect("command fixture must name its test idempotency key");
    let idempotency_key = format!("test_{idempotency_key:_<22}");
    let mut request = request("POST", path, body.to_string(), Some(token));
    request.headers_mut().insert(
        "idempotency-key",
        idempotency_key
            .parse()
            .expect("fixture key must be a header"),
    );
    request
}

async fn token(app: &Router, client: &str, key_id: &str, seed: u8) -> String {
    let body = json!({
        "client_id": client,
        "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
        "client_assertion": assertion(client, key_id, seed),
    });
    let (status, _, response) = send(
        app,
        request("POST", "/api/v1/token", body.to_string(), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    response["access_token"].as_str().unwrap().to_owned()
}

async fn onboard(
    app: &Router,
    manager: &str,
    application: &str,
    _client: &str,
    _seed: u8,
) -> Value {
    let body = json!({
        "idempotency_key": format!("onboard-{application}"),
        "created_at_unix_seconds": now(),
        "application_id": application,
    });
    let (status, _, response) = send(
        app,
        command_request("/api/v1/management/applications", body, manager),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    response
}

fn evidence(subject: &str) -> SignedControlReceipt {
    let content = ControlReceiptContent {
        issuer: IssuerId::new("issuer-http-control").unwrap(),
        subject: SubjectId::new(subject).unwrap(),
        evidence_epoch: EvidenceEpochId::new("evidence-http-v1").unwrap(),
        policy_scope: PolicyScopeId::new("policy-http-v1").unwrap(),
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

fn submission(key: &str, affirmative: u32) -> Value {
    json!({
        "idempotency_key": key,
        "created_at_unix_seconds": now(),
        "expected_grant_epoch": 1,
        "snapshot": {
            "snapshot_epoch": "snapshot-http-v1",
            "subjects": ["alice", "bob"],
            "anchors": [{"subject": "alice", "raw_weight": "1/1"}],
            "observations": [{
                "source": "alice",
                "target": "bob",
                "dependency": "dependency-http-one",
                "affirmative": affirmative,
                "adverse": 1
            }],
            "display": DisplayAnnex::default(),
        },
        "evidence": [evidence("alice"), evidence("bob")],
    })
}

#[tokio::test]
async fn v1_routes_use_only_the_owning_service() {
    let app = app().await;
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let onboarded = onboard(
        &app,
        &manager,
        "application-http-consumer",
        "client-http-consumer",
        12,
    )
    .await;
    assert_eq!(
        onboarded["result"]["application_id"],
        "application-http-consumer"
    );
    let consumer = token(&app, "client-http-consumer", "consumer-http-key", 12).await;
    let command = submission("submit-http-one", 3);
    let (status, _, first) = send(
        &app,
        command_request("/api/v1/trust/operations", command.clone(), &consumer),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let contextual = &first["result"]["contextual_orientation"];
    assert_eq!(contextual["outcome"]["status"], "abstained");
    assert_eq!(
        contextual["outcome"]["reason"],
        "propagation-not-authorized"
    );
    assert_eq!(contextual["coverage"]["eligible_subject_count"], 0);
    assert_eq!(contextual["coverage"]["oriented_subject_count"], 0);
    assert_eq!(
        contextual["lineage"]["candidate_id"],
        "social-r1of2-d1-l4-trim2--confidence-n4-delta1of20"
    );
    assert!(contextual["lineage"]["technical_advancement_package_sha256"].is_null());
    assert!(contextual["lineage"]["external_authorization_id"].is_null());
    assert_eq!(
        contextual["lineage"]["input_manifest_sha256"],
        first["result"]["manifest"]["mechanism_sha256"]
    );
    assert_eq!(
        first["result"]["manifest"]["mechanism"]["execution_authorization"],
        "withheld"
    );
    let audit = &first["result"]["evidence_admission"];
    assert_eq!(audit["policies"].as_object().unwrap().len(), 2);
    assert_eq!(audit["signed_receipts"].as_array().unwrap().len(), 2);
    for receipt in audit["signed_receipts"].as_array().unwrap() {
        for field in ["subject", "issuer"] {
            ratahq_service::validate_consumer_identifier(receipt[field].as_str().unwrap()).unwrap();
        }
        assert!(
            receipt["signed_receipt_sha256"]
                .as_str()
                .unwrap()
                .starts_with("sha256:")
        );
        assert!(
            receipt["content_evidence_sha256"]
                .as_str()
                .unwrap()
                .starts_with("sha256:")
        );
        assert_eq!(receipt["occurrence_count"], 1);
    }
    let mut normalized = first.clone();
    normalized["result"]["operation_id"] =
        json!("cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc");
    let mut golden: Value = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/trust-operation-response.json"
    ))
    .unwrap();
    golden["result"]["contextual_orientation"]["lineage"]["candidate_id"] =
        json!("social-r1of2-d1-l4-trim2--confidence-n4-delta1of20");
    golden["result"]["contextual_orientation"]["lineage"]["technical_advancement_package_sha256"] =
        Value::Null;
    golden["result"]["contextual_orientation"]["lineage"]["external_authorization_id"] =
        Value::Null;
    assert_eq!(normalized, golden);

    let (status, _, replay) = send(
        &app,
        command_request("/api/v1/trust/operations", command, &consumer),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first, replay);

    let long_display_key = "x".repeat(129);
    let mut display_command = submission("display-http-long-key", 3);
    display_command["snapshot"]["display"] =
        json!({"subject_labels": {(long_display_key.clone()): "long display label"}});
    let (status, _, displayed) = send(
        &app,
        command_request("/api/v1/trust/operations", display_command, &consumer),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{displayed}");
    assert_eq!(
        displayed["result"]["manifest"]["display"]["subject_labels"][&long_display_key],
        "long display label"
    );
    let operation_id = first["result"]["operation_id"].as_str().unwrap();
    let (status, _, recovered) = send(
        &app,
        request(
            "GET",
            &format!("/api/v1/trust/operations/{operation_id}"),
            Body::empty(),
            Some(&consumer),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first, recovered);

    let (status, _, _) = send(
        &app,
        request("POST", "/api/v1/artifact", "{}", Some(&consumer)),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn insufficient_authority_groups_preserve_the_exact_engine_reason_over_http() {
    let app = threshold_two_app().await;
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    onboard(
        &app,
        &manager,
        "application-http-consumer",
        "client-http-consumer",
        12,
    )
    .await;
    let consumer = token(&app, "client-http-consumer", "consumer-http-key", 12).await;
    let (status, _, body) = send(
        &app,
        command_request(
            "/api/v1/trust/operations",
            submission("threshold-http", 3),
            &consumer,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["code"], "admission-authority-threshold-unmet");
}

#[tokio::test]
async fn malformed_and_oversized_requests_refuse_before_domain_work() {
    let app = app().await;
    let missing_media = Request::builder()
        .method("POST")
        .uri("/api/v1/token")
        .body(Body::from("{}"))
        .unwrap();
    let (status, _, body) = send(&app, missing_media).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(body["code"], "unsupported-media-type");

    let wrong_media = Request::builder()
        .method("POST")
        .uri("/api/v1/token")
        .header(header::CONTENT_TYPE, "text/plain")
        .body(Body::from("{}"))
        .unwrap();
    let (status, _, body) = send(&app, wrong_media).await;
    assert_eq!(status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    assert_eq!(body["code"], "unsupported-media-type");

    let duplicate = format!(
        r#"{{"client_id":"{MANAGEMENT_CLIENT}","client_id":"{MANAGEMENT_CLIENT}","client_assertion_type":"x","client_assertion":"x"}}"#
    );
    let (status, _, body) = send(&app, request("POST", "/api/v1/token", duplicate, None)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "malformed-request");

    let unknown = json!({
        "client_id": MANAGEMENT_CLIENT,
        "client_assertion_type": "x",
        "client_assertion": "x",
        "maintenance_token": "forged"
    });
    let (status, _, body) = send(
        &app,
        request("POST", "/api/v1/token", unknown.to_string(), None),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "malformed-request");

    let oversized = vec![b' '; 16 * 1024 + 1];
    let (status, _, body) = send(&app, request("POST", "/api/v1/token", oversized, None)).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(body["code"], "payload-too-large");

    let mut duplicate_authorization = request(
        "GET",
        "/api/v1/trust/operations/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        Body::empty(),
        Some("first-token"),
    );
    duplicate_authorization.headers_mut().append(
        header::AUTHORIZATION,
        "Bearer second-token".parse().unwrap(),
    );
    let (status, _, body) = send(&app, duplicate_authorization).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["code"], "invalid-token");

    assert!(
        consumer_router_with_limit(
            ConsumerAppState::new(initialized_service().await, "https://api.ratahq.test").unwrap(),
            0,
        )
        .is_err()
    );
    let smaller = consumer_router_with_limit(
        ConsumerAppState::new(initialized_service().await, "https://api.ratahq.test").unwrap(),
        1_024,
    )
    .unwrap();
    let (status, _, body) = send(
        &smaller,
        request("POST", "/api/v1/token", vec![b' '; 1_025], None),
    )
    .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(body["code"], "payload-too-large");
}

#[tokio::test]
async fn authority_isolation_conflict_and_forgery_problems_are_stable() {
    let app = app().await;
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    onboard(
        &app,
        &manager,
        "application-http-consumer",
        "client-http-consumer",
        12,
    )
    .await;
    let token_a = token(&app, "client-http-consumer", "consumer-http-key", 12).await;

    let command = submission("isolation-http", 3);
    let (status, _, original) = send(
        &app,
        command_request("/api/v1/trust/operations", command, &token_a),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{original}");
    let operation = original["result"]["operation_id"].as_str().unwrap();

    let (status, _, body) = send(
        &app,
        command_request(
            "/api/v1/trust/operations",
            submission("isolation-http", 4),
            &token_a,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "idempotency-conflict");

    let mut stale = submission("stale-authority-http", 3);
    stale["expected_grant_epoch"] = Value::from(99);
    let (status, _, body) = send(
        &app,
        command_request("/api/v1/trust/operations", stale, &token_a),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "authority-stale");

    let (status, _, body) = send(
        &app,
        request(
            "GET",
            &format!("/api/v1/trust/operations/{operation}"),
            Body::empty(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(body["code"], "access_token_scope_insufficient");

    let (status, _, body) = send(
        &app,
        command_request(
            "/api/v1/trust/operations",
            submission("invalid-token", 3),
            "not-a-token",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["code"], "invalid-token");

    let mut forged = submission("forged-authority", 3);
    forged["tenant_id"] = Value::String("tenant-attacker".to_owned());
    forged["production_authorized"] = Value::Bool(true);
    let (status, _, body) = send(
        &app,
        command_request("/api/v1/trust/operations", forged, &token_a),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "malformed-request");

    let maintenance_only = Request::builder()
        .method("POST")
        .uri("/api/v1/trust/operations")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-maintenance-token", "forged-maintenance-token")
        .header("idempotency-key", "maintenance-forgery")
        .body(Body::from(submission("maintenance-forgery", 3).to_string()))
        .unwrap();
    let (status, _, body) = send(&app, maintenance_only).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["code"], "invalid-token");
}

#[tokio::test]
async fn problem_security_and_credential_redaction_are_stable() {
    let app = app().await;
    let attack_id = "attacker-controlled-request-id";
    let security_request = Request::builder()
        .method("POST")
        .uri("/api/v1/token")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-request-id", attack_id)
        .body(Body::from("{}"))
        .unwrap();
    let (status, headers, body) = send(&app, security_request).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(headers[header::X_CONTENT_TYPE_OPTIONS], "nosniff");
    assert_ne!(headers["x-request-id"], attack_id);
    assert_eq!(
        body["type"],
        "https://api.ratahq.test/problems/v1/malformed-request"
    );
    assert_eq!(headers[header::CONTENT_TYPE], "application/problem+json");
    assert_eq!(body["status"], 400);
    assert_eq!(body["code"], "malformed-request");
    assert!(body.get("instance").is_none());

    for (request, expected_status, expected_code) in [
        (
            request("GET", "/api/v1/not-a-route", Body::empty(), None),
            StatusCode::NOT_FOUND,
            "not-found",
        ),
        (
            request("GET", "/api/v1/token", Body::empty(), None),
            StatusCode::METHOD_NOT_ALLOWED,
            "method-not-allowed",
        ),
        (
            Request::builder()
                .method("POST")
                .uri("/api/v1/token")
                .header(header::CONTENT_TYPE, "text/plain")
                .body(Body::from("{}"))
                .unwrap(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "unsupported-media-type",
        ),
    ] {
        let (status, headers, problem) = send(&app, request).await;
        assert_eq!(status, expected_status);
        assert_eq!(headers[header::CONTENT_TYPE], "application/problem+json");
        assert_eq!(problem["status"], expected_status.as_u16());
        assert_eq!(problem["code"], expected_code);
        assert_eq!(
            problem["type"],
            format!("https://api.ratahq.test/problems/v1/{expected_code}")
        );
    }

    let secret = "assertion-secret-must-not-reflect";
    let token_wire = json!({
        "client_id": "unknown-client",
        "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
        "client_assertion": secret,
    });
    let (status, _, body) = send(
        &app,
        request("POST", "/api/v1/token", token_wire.to_string(), None),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["code"], "invalid-client");
    assert!(!body.to_string().contains(secret));
    let decoded: ratahq_api::dto::TokenRequest = serde_json::from_value(token_wire).unwrap();
    assert!(!format!("{decoded:?}").contains(secret));
}

#[tokio::test]
async fn consequential_requests_use_bounded_idempotency_header() {
    let app = app().await;
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let body = json!({
        "idempotency_key": "onboarding-header-profile",
        "created_at_unix_seconds": now(),
        "application_id": "application-http-consumer"
    });

    let (status, _, problem) = send(
        &app,
        request(
            "POST",
            "/api/v1/management/applications",
            body.to_string(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(problem["code"], "malformed-request");

    let mut body_key = body.clone();
    body_key["idempotency_key"] = Value::String("forbidden-body-key".to_owned());
    let mut body_key_request = request(
        "POST",
        "/api/v1/management/applications",
        body_key.to_string(),
        Some(&manager),
    );
    body_key_request.headers_mut().insert(
        "idempotency-key",
        "ValidHeaderKey_123456789".parse().unwrap(),
    );
    let (status, _, problem) = send(&app, body_key_request).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(problem["code"], "malformed-request");

    let mut duplicate = request(
        "POST",
        "/api/v1/management/applications",
        body.to_string(),
        Some(&manager),
    );
    duplicate
        .headers_mut()
        .append("idempotency-key", "first-key".parse().unwrap());
    duplicate
        .headers_mut()
        .append("idempotency-key", "second-key".parse().unwrap());
    let (status, _, problem) = send(&app, duplicate).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(problem["code"], "malformed-request");

    let mut oversized = request(
        "POST",
        "/api/v1/management/applications",
        body.to_string(),
        Some(&manager),
    );
    oversized.headers_mut().insert(
        "idempotency-key",
        "x".repeat(129).parse().expect("ASCII header"),
    );
    let (status, _, problem) = send(&app, oversized).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(problem["code"], "malformed-request");

    let mut old_body = body.clone();
    old_body
        .as_object_mut()
        .unwrap()
        .insert("client_id".to_owned(), json!("forged-client"));
    let (status, _, problem) = send(
        &app,
        command_request("/api/v1/management/applications", old_body, &manager),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(problem["code"], "malformed-request");

    let accepted = command_request("/api/v1/management/applications", body, &manager);
    let (status, _, response) = send(&app, accepted).await;
    assert_eq!(status, StatusCode::OK, "{response}");
}

#[test]
fn public_contract_golden_fixtures_match_wire_adapters() {
    let openapi: Value = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/openapi.json"
    ))
    .unwrap();
    assert_eq!(openapi["openapi"], "3.1.2");
    assert_eq!(openapi["servers"][0]["url"], "/api/v1");
    let paths = openapi["paths"].as_object().unwrap();
    assert_eq!(
        paths.keys().cloned().collect::<BTreeSet<_>>(),
        BTreeSet::from([
            "/management/applications".to_owned(),
            "/management/client-lifecycle-operations/{operation_id}".to_owned(),
            "/management/clients/{client_id}/lifecycle".to_owned(),
            "/management/operations/{operation_id}".to_owned(),
            "/token".to_owned(),
            "/trust/operations".to_owned(),
            "/trust/operations/{operation_id}".to_owned(),
        ])
    );
    for path in ["/management/applications", "/trust/operations"] {
        assert_eq!(
            paths[path]["post"]["parameters"][0]["$ref"],
            "#/components/parameters/IdempotencyKey"
        );
    }

    let onboarding_schema: Value = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/schemas/management-onboarding-request.schema.json"
    ))
    .unwrap();
    assert_eq!(onboarding_schema["additionalProperties"], false);
    assert!(
        onboarding_schema["properties"]
            .get("idempotency_key")
            .is_none()
    );
    let onboarding: ManagementOnboardingRequest = serde_json::from_value(json!({
        "created_at_unix_seconds": 1,
        "application_id": "application-one"
    }))
    .unwrap();
    assert_eq!(
        onboarding
            .into_command("golden-key".to_owned())
            .idempotency_key,
        "golden-key"
    );

    let mut trust = submission("not-in-body", 3);
    trust.as_object_mut().unwrap().remove("idempotency_key");
    let wire: ConsumerSubmissionRequest = serde_json::from_value(trust).unwrap();
    assert_eq!(
        wire.into_command("trust-golden".to_owned()).idempotency_key,
        "trust-golden"
    );

    let lifecycle: ClientLifecycleRequest = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/client-lifecycle-request.json"
    ))
    .unwrap();
    let encoded = serde_json::to_value(&lifecycle).unwrap();
    assert_eq!(
        encoded["action"]["verifying_key"].as_str().unwrap().len(),
        43
    );
    for invalid in [
        "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBw==",
        "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwd",
        "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBw",
    ] {
        let mut value = encoded.clone();
        value["action"]["verifying_key"] = json!(invalid);
        assert!(serde_json::from_value::<ClientLifecycleRequest>(value).is_err());
    }
}

#[test]
fn public_identifier_profile_matches_domain_at_exact_boundaries() {
    let valid = "a".repeat(ratahq_service::MAX_CONSUMER_IDENTIFIER_BYTES);
    let assertion_type = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer";
    let token = |client_id: &str| {
        json!({
            "client_id": client_id,
            "client_assertion_type": assertion_type,
            "client_assertion": "redacted-test-assertion"
        })
    };
    assert!(serde_json::from_value::<ratahq_api::dto::TokenRequest>(token(&valid)).is_ok());
    for invalid in [&"a".repeat(129), "bad:identifier", "-leading", "trailing_"] {
        assert!(serde_json::from_value::<ratahq_api::dto::TokenRequest>(token(invalid)).is_err());
    }

    let onboarding = |application_id: &str| {
        json!({
            "created_at_unix_seconds": 1,
            "application_id": application_id
        })
    };
    assert!(serde_json::from_value::<ManagementOnboardingRequest>(onboarding(&valid)).is_ok());
    assert!(
        serde_json::from_value::<ManagementOnboardingRequest>(onboarding(&"a".repeat(129)))
            .is_err()
    );
    assert!(
        serde_json::from_value::<ManagementOnboardingRequest>(onboarding("bad/application"))
            .is_err()
    );

    let lifecycle = |key_id: &str| {
        json!({
            "created_at_unix_seconds": 1,
            "expected_client_epoch": 1,
            "expected_key_epoch": 1,
            "expected_grant_epoch": 1,
            "action": {
                "action": "rotate-key",
                "key_id": key_id,
                "verifying_key": "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc"
            }
        })
    };
    assert!(serde_json::from_value::<ClientLifecycleRequest>(lifecycle(&valid)).is_ok());
    assert!(serde_json::from_value::<ClientLifecycleRequest>(lifecycle(&"a".repeat(129))).is_err());
    assert!(serde_json::from_value::<ClientLifecycleRequest>(lifecycle("bad,key")).is_err());
}

#[test]
fn exact_problem_codes_are_exhaustive_and_non_enumerating() {
    let registry: Value = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/problem-types.json"
    ))
    .unwrap();
    let codes = registry["codes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_str().unwrap())
        .collect::<BTreeSet<_>>();
    let exactly_exposed_client_reasons = [
        ClientAuthError::RegistrationConflict,
        ClientAuthError::AuthorityRevoked,
        ClientAuthError::StaleAuthority,
        ClientAuthError::InsufficientScope,
        ClientAuthError::OperationConflict,
        ClientAuthError::OnboardingClosed,
        ClientAuthError::OperationStale,
        ClientAuthError::OperationCapacity,
        ClientAuthError::ReplayCapacity,
        ClientAuthError::TokenCapacity,
        ClientAuthError::LifecycleStale,
        ClientAuthError::LifecycleEpochExhausted,
    ];
    for reason in exactly_exposed_client_reasons {
        assert!(
            codes.contains(reason.code()),
            "unregistered {}",
            reason.code()
        );
    }
    for private in [
        ClientAuthError::UnknownClient,
        ClientAuthError::ClientDisabled,
        ClientAuthError::InvalidToken,
        ClientAuthError::TokenRevoked,
        ClientAuthError::TokenExpired,
        ClientAuthError::ContextMismatch,
        ClientAuthError::UnsupportedStateVersion,
        ClientAuthError::BootstrapMismatch,
        ClientAuthError::RetentionPolicyMissing,
        ClientAuthError::InvalidEntropy,
        ClientAuthError::EntropyCollision,
        ClientAuthError::ClockRollback,
        ClientAuthError::InvalidRegistration,
        ClientAuthError::UnsupportedAssertionType,
        ClientAuthError::MalformedAssertion,
        ClientAuthError::InvalidBase64,
        ClientAuthError::InvalidHeader,
        ClientAuthError::InvalidClaims,
        ClientAuthError::AlgorithmMismatch,
        ClientAuthError::KeyMismatch,
        ClientAuthError::InvalidRegisteredKey,
        ClientAuthError::InvalidSignature,
        ClientAuthError::IssuerSubjectMismatch,
        ClientAuthError::AudienceMismatch,
        ClientAuthError::InvalidAssertionTime,
        ClientAuthError::AssertionReplay,
        ClientAuthError::StaleAuthentication,
        ClientAuthError::InvalidGrant,
        ClientAuthError::InvalidOperation,
    ] {
        assert!(
            !codes.contains(private.code()),
            "private code leaked: {}",
            private.code()
        );
    }
    for collapsed in ["invalid-client", "invalid-token", "operation-not-found"] {
        assert!(codes.contains(collapsed));
    }
    assert_eq!(
        registry["collapsed_non_enumerating_codes"],
        json!(["invalid-client", "invalid-token", "operation-not-found"])
    );
}

// Independently owned black-box boundary probes. Helpers above are copied from consumer_api.rs.
fn raw_command(path: &str, body: Value, token: &str, key: Option<&str>) -> Request<Body> {
    let mut request = request("POST", path, body.to_string(), Some(token));
    if let Some(key) = key {
        request
            .headers_mut()
            .insert("idempotency-key", key.parse().unwrap());
    }
    request
}

fn assertion_with(
    client: &str,
    key_id: &str,
    seed: u8,
    audience: &str,
    iat: u64,
    exp: u64,
) -> String {
    let jti = JTI_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let header = base64url(format!(r#"{{"alg":"EdDSA","kid":"{key_id}","typ":"JWT"}}"#).as_bytes());
    let claims = base64url(format!(r#"{{"iss":"{client}","sub":"{client}","aud":"{audience}","iat":{iat},"exp":{exp},"jti":"boundary-{jti}"}}"#).as_bytes());
    let input = format!("{header}.{claims}");
    format!(
        "{input}.{}",
        base64url(&signing_key(seed).sign(input.as_bytes()).to_bytes())
    )
}

async fn exchange_assertion(app: &Router, client: &str, assertion: String) -> (StatusCode, Value) {
    let body = json!({
        "client_id": client,
        "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
        "client_assertion": assertion
    });
    let (status, _, body) = send(
        app,
        request("POST", "/api/v1/token", body.to_string(), None),
    )
    .await;
    (status, body)
}

fn assert_problem(status: StatusCode, body: &Value, expected_status: StatusCode, code: &str) {
    assert_eq!(status, expected_status, "{body}");
    assert_eq!(body["status"], expected_status.as_u16());
    assert_eq!(body["code"], code);
    assert_eq!(
        body.as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([
            "type".to_owned(),
            "title".to_owned(),
            "status".to_owned(),
            "code".to_owned(),
            "detail".to_owned(),
            "request_id".to_owned()
        ])
    );
}

#[tokio::test]
async fn all_seven_routes_return_contract_shapes_and_fixture_refusals() {
    let app = app().await;
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;

    // Every checked-in negative fixture is driven through its public route.
    for (path, fixture) in [
        (
            "/api/v1/token",
            include_str!(
                "../../../api/production-consumer-v1/fixtures/negative/token-request-unknown-field.json"
            ),
        ),
        (
            "/api/v1/management/applications",
            include_str!(
                "../../../api/production-consumer-v1/fixtures/negative/management-onboarding-request-unknown-field.json"
            ),
        ),
        (
            "/api/v1/trust/operations",
            include_str!(
                "../../../api/production-consumer-v1/fixtures/negative/trust-submission-request-open-observation.json"
            ),
        ),
        (
            "/api/v1/management/clients/client-http-consumer/lifecycle",
            include_str!(
                "../../../api/production-consumer-v1/fixtures/negative/client-lifecycle-request-padded-key.json"
            ),
        ),
    ] {
        let mut req = request(
            "POST",
            path,
            fixture,
            if path.ends_with("token") {
                None
            } else {
                Some(&manager)
            },
        );
        if !path.ends_with("token") {
            req.headers_mut().insert(
                "idempotency-key",
                "FixtureBoundaryKey_1234".parse().unwrap(),
            );
        }
        let (status, _, body) = send(&app, req).await;
        assert_problem(status, &body, StatusCode::BAD_REQUEST, "malformed-request");
    }

    let onboarded = onboard(
        &app,
        &manager,
        "application-http-consumer",
        "client-http-consumer",
        12,
    )
    .await;
    let onboarding_id = onboarded["result"]["operation_id"].as_str().unwrap();
    assert_eq!(onboarded["result"].as_object().unwrap().len(), 5);
    let (status, _, fetched) = send(
        &app,
        request(
            "GET",
            &format!("/api/v1/management/operations/{onboarding_id}"),
            Body::empty(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!((status, fetched), (StatusCode::OK, onboarded));

    let consumer = token(&app, "client-http-consumer", "consumer-http-key", 12).await;
    let (status, _, trust) = send(
        &app,
        command_request(
            "/api/v1/trust/operations",
            submission("boundary-shape", 3),
            &consumer,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{trust}");
    for field in [
        "operation_id",
        "client_id",
        "workload_id",
        "application_id",
        "tenant_id",
        "evidence_admission",
        "manifest",
        "contextual_orientation",
    ] {
        assert!(trust["result"].get(field).is_some(), "missing {field}");
    }
    let trust_id = trust["result"]["operation_id"].as_str().unwrap();
    let (status, _, fetched) = send(
        &app,
        request(
            "GET",
            &format!("/api/v1/trust/operations/{trust_id}"),
            Body::empty(),
            Some(&consumer),
        ),
    )
    .await;
    assert_eq!((status, fetched), (StatusCode::OK, trust));

    let boundary: Value = serde_json::from_str(include_str!("../../../api/production-consumer-v1/fixtures/boundary/client-lifecycle-request-disable.json")).unwrap();
    let (status, _, lifecycle) = send(
        &app,
        raw_command(
            "/api/v1/management/clients/client-http-consumer/lifecycle",
            boundary,
            &manager,
            Some("LifecycleBoundaryKey_1"),
        ),
    )
    .await;
    assert_problem(
        status,
        &lifecycle,
        StatusCode::CONFLICT,
        "client-lifecycle-stale",
    );
}

#[tokio::test]
async fn idempotency_header_boundaries_replay_scope_and_parallelism() {
    let first_app = app().await;
    let manager = token(&first_app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let body =
        json!({"created_at_unix_seconds": now(), "application_id":"application-http-consumer"});
    for (key, expected) in [
        (Some("a".repeat(21)), StatusCode::BAD_REQUEST),
        (Some("a".repeat(22)), StatusCode::OK),
    ] {
        let (status, _, response) = send(
            &first_app,
            raw_command(
                "/api/v1/management/applications",
                body.clone(),
                &manager,
                key.as_deref(),
            ),
        )
        .await;
        assert_eq!(status, expected, "{response}");
    }
    // A fresh app permits independent 128/129 and character-profile probes without onboarding collision.
    for (key, expected, code) in [
        ("a".repeat(128), StatusCode::OK, ""),
        (
            "a".repeat(129),
            StatusCode::BAD_REQUEST,
            "malformed-request",
        ),
        (
            "a+b/cccccccccccccccc".to_owned(),
            StatusCode::BAD_REQUEST,
            "malformed-request",
        ),
    ] {
        let isolated = app().await;
        let manager = token(&isolated, MANAGEMENT_CLIENT, "management-http-key", 11).await;
        let (status, _, response) = send(
            &isolated,
            raw_command(
                "/api/v1/management/applications",
                body.clone(),
                &manager,
                Some(&key),
            ),
        )
        .await;
        assert_eq!(status, expected, "{response}");
        if !code.is_empty() {
            assert_eq!(response["code"], code);
        }
    }

    let isolated = app().await;
    let manager = token(&isolated, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let key = "ParallelExactlyOnceKey1";
    let requests = (0..20)
        .map(|_| {
            let app = isolated.clone();
            let manager = manager.clone();
            let body = body.clone();
            tokio::spawn(async move {
                send(
                    &app,
                    raw_command("/api/v1/management/applications", body, &manager, Some(key)),
                )
                .await
            })
        })
        .collect::<Vec<_>>();
    let mut operation_ids = BTreeSet::new();
    for task in requests {
        let (status, _, response) = task.await.unwrap();
        assert_eq!(status, StatusCode::OK, "{response}");
        operation_ids.insert(
            response["result"]["operation_id"]
                .as_str()
                .unwrap()
                .to_owned(),
        );
    }
    assert_eq!(
        operation_ids.len(),
        1,
        "same key must publish exactly one operation"
    );
}

#[tokio::test]
async fn authentication_variants_collapse_and_lifecycle_revokes_old_authority() {
    let app = app().await;
    let at = now();
    for (assertion, expected) in [
        (
            assertion_with(
                MANAGEMENT_CLIENT,
                "management-http-key",
                11,
                TOKEN_AUDIENCE,
                at - 300,
                at - 1,
            ),
            "invalid-client",
        ),
        (
            assertion_with(
                MANAGEMENT_CLIENT,
                "management-http-key",
                11,
                "https://wrong.invalid/token",
                at,
                at + 60,
            ),
            "invalid-client",
        ),
        (
            assertion_with(
                MANAGEMENT_CLIENT,
                "management-http-key",
                13,
                TOKEN_AUDIENCE,
                at,
                at + 60,
            ),
            "invalid-client",
        ),
        (
            assertion_with(
                MANAGEMENT_CLIENT,
                "different-key",
                11,
                TOKEN_AUDIENCE,
                at,
                at + 60,
            ),
            "invalid-client",
        ),
    ] {
        let (status, body) = exchange_assertion(&app, MANAGEMENT_CLIENT, assertion).await;
        assert_problem(status, &body, StatusCode::UNAUTHORIZED, expected);
    }
    let (status, _, body) = send(&app, request("GET", "/api/v1/trust/operations/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", Body::empty(), None)).await;
    assert_problem(status, &body, StatusCode::UNAUTHORIZED, "invalid-token");

    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    onboard(
        &app,
        &manager,
        "application-http-consumer",
        "client-http-consumer",
        12,
    )
    .await;
    let old_token = token(&app, "client-http-consumer", "consumer-http-key", 12).await;
    let disable = json!({"created_at_unix_seconds":now(),"expected_client_epoch":1,"expected_key_epoch":1,"expected_grant_epoch":1,"action":{"action":"disable-authority"}});
    let (status, _, response) = send(
        &app,
        raw_command(
            "/api/v1/management/clients/client-http-consumer/lifecycle",
            disable,
            &manager,
            Some("DisableAuthorityKey_123"),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    let lifecycle_id = response["result"]["operation_id"].as_str().unwrap();
    let (status, _, fetched) = send(
        &app,
        request(
            "GET",
            &format!("/api/v1/management/client-lifecycle-operations/{lifecycle_id}"),
            Body::empty(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!((status, fetched), (StatusCode::OK, response));
    let (status, _, body) = send(
        &app,
        command_request(
            "/api/v1/trust/operations",
            submission("revoked-token", 3),
            &old_token,
        ),
    )
    .await;
    assert_problem(
        status,
        &body,
        StatusCode::FORBIDDEN,
        "workload_authority_revoked",
    );
    let (status, body) = exchange_assertion(
        &app,
        "client-http-consumer",
        assertion("client-http-consumer", "consumer-http-key", 12),
    )
    .await;
    assert_problem(status, &body, StatusCode::UNAUTHORIZED, "invalid-client");
}

#[tokio::test]
async fn malformed_body_path_namespace_redaction_and_all_security_headers() {
    let app = app().await;
    for (body, content_type, expected_status, expected) in [
        (
            vec![0xff],
            "application/json",
            StatusCode::BAD_REQUEST,
            "malformed-request",
        ),
        (
            Vec::new(),
            "application/json",
            StatusCode::BAD_REQUEST,
            "malformed-request",
        ),
        (
            b"[]".to_vec(),
            "application/json",
            StatusCode::BAD_REQUEST,
            "malformed-request",
        ),
        (
            b"{}".to_vec(),
            "application/json; charset=utf-8",
            StatusCode::BAD_REQUEST,
            "malformed-request",
        ),
    ] {
        let req = Request::builder()
            .method("POST")
            .uri("/api/v1/token")
            .header(header::CONTENT_TYPE, content_type)
            .body(Body::from(body))
            .unwrap();
        let (status, _, response) = send(&app, req).await;
        assert_problem(status, &response, expected_status, expected);
    }
    for path in [
        "/api/v1/trust/operations/not-hex",
        "/api/v1/trust/operations/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "/api/v1/management/operations/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        "/api/v1/management/client-lifecycle-operations/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ] {
        let (status, _, body) = send(
            &app,
            request(
                "GET",
                path,
                Body::empty(),
                Some("rt1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
            ),
        )
        .await;
        assert!(
            matches!(
                status,
                StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED | StatusCode::NOT_FOUND
            ),
            "{status} {body}"
        );
        assert!(!body.to_string().contains("rt1_aaaaaaaa"));
    }
    let secret = "never-reflect-this-assertion-or-header";
    let req = Request::builder().method("POST").uri("/api/v1/token").header(header::CONTENT_TYPE, "application/json").header(header::AUTHORIZATION, secret).body(Body::from(format!(r#"{{"client_id":"unknown-client","client_assertion_type":"urn:ietf:params:oauth:client-assertion-type:jwt-bearer","client_assertion":"{secret}"}}"#))).unwrap();
    let (status, headers, body) = send(&app, req).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert!(!body.to_string().contains(secret));
    for (name, value) in [
        ("cache-control", "no-store"),
        ("x-content-type-options", "nosniff"),
        (
            "content-security-policy",
            "default-src 'none'; frame-ancestors 'none'",
        ),
        ("referrer-policy", "no-referrer"),
    ] {
        assert_eq!(headers[name], value);
    }
    assert!(headers.get("x-request-id").is_some());
}

#[tokio::test]
async fn configured_request_limit_is_exact_and_structural_bounds_refuse() {
    let limited = consumer_router_with_limit(
        ConsumerAppState::new(initialized_service().await, "https://api.ratahq.test").unwrap(),
        1024,
    )
    .unwrap();
    for (size, expected) in [
        (1024, StatusCode::BAD_REQUEST),
        (1025, StatusCode::PAYLOAD_TOO_LARGE),
    ] {
        let (status, _, body) = send(
            &limited,
            request("POST", "/api/v1/token", vec![b' '; size], None),
        )
        .await;
        assert_eq!(status, expected, "{body}");
    }
    let app = app().await;
    let deeply_nested = format!("{}0{}", "[".repeat(256), "]".repeat(256));
    let (status, _, body) = send(&app, request("POST", "/api/v1/token", deeply_nested, None)).await;
    assert_problem(status, &body, StatusCode::BAD_REQUEST, "malformed-request");
    let long = json!({"client_id":"a".repeat(129),"client_assertion_type":"urn:ietf:params:oauth:client-assertion-type:jwt-bearer","client_assertion":"x"});
    let (status, _, body) = send(
        &app,
        request("POST", "/api/v1/token", long.to_string(), None),
    )
    .await;
    assert_problem(status, &body, StatusCode::BAD_REQUEST, "malformed-request");
}
