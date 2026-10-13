#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    body::Body,
    http::{Request, StatusCode, header},
};
use ed25519_dalek::{Signer, SigningKey};
use ratahq_api::consumer::{ConsumerAppState, consumer_router, consumer_router_with_limit};
use ratahq_api::dto::{ClientLifecycleRequest, ManagementOnboardingRequest};
use ratahq_authn::{
    AssuranceCatalog, AssuranceProfile, AssuranceProfileId, FactorClass, ProviderNamespaceId,
    ProviderRouteRegistry, StepUpBoundary,
};
use ratahq_engine::{
    AdmissionPolicySet, AuthorityGroup, AuthorityGroupId, AuthorityPolicy, ControllerId,
    EvidenceEpochId, FirstPartyControlRoster, IssuerId, OperatorPrincipal, PolicyScopeId,
    SubjectId,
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
const SECOND_TENANT: &str = "tenant-http-second";
const MANAGEMENT_APPLICATION: &str = "application-http-management";
const MANAGEMENT_CLIENT: &str = "client-http-management";
const TOKEN_AUDIENCE: &str = "https://api.ratahq.test/api/v1/token";
static JTI_SEQUENCE: AtomicU64 = AtomicU64::new(1);

pub(crate) fn now() -> u64 {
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

fn initial_authority(at: u64) -> InitialManagementAuthority {
    let consumer_package = ApprovedConsumerPackage {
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
    };
    let mut second_package = consumer_package.clone();
    second_package.tenant_template.tenant = TenantId::new(SECOND_TENANT).unwrap();
    second_package.application_template = application_wire(
        "application-http-second",
        SECOND_TENANT,
        "credential-http-second",
    );
    second_package.registration.client_id = "client-http-second".to_owned();
    second_package.registration.key_id = "consumer-http-second-key".to_owned();
    second_package.registration.verifying_key = signing_key(14).verifying_key().to_bytes();
    second_package.registration.workload_id = "workload-http-second".to_owned();
    second_package.registration.application_id = "application-http-second".to_owned();
    second_package.registration.tenant_id = SECOND_TENANT.to_owned();
    second_package.registration.credential_reference = "credential-http-second".to_owned();
    second_package.grant.client_id = "client-http-second".to_owned();
    second_package.grant.workload_id = "workload-http-second".to_owned();
    second_package.grant.application_id = "application-http-second".to_owned();
    second_package.grant.tenant_id = SECOND_TENANT.to_owned();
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
        approved_packages: vec![consumer_package, second_package],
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

pub(crate) async fn app() -> Router {
    consumer_router(
        ConsumerAppState::new(initialized_service().await, "https://api.ratahq.test").unwrap(),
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

pub(crate) async fn send(
    app: &Router,
    request: Request<Body>,
) -> (StatusCode, axum::http::HeaderMap, Value) {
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

pub(crate) fn request(
    method: &str,
    path: &str,
    body: impl Into<Body>,
    token: Option<&str>,
) -> Request<Body> {
    let mut builder = Request::builder()
        .method(method)
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    builder.body(body.into()).unwrap()
}

pub(crate) fn command_request(path: &str, mut body: Value, token: &str) -> Request<Body> {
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

pub(crate) async fn token(app: &Router, client: &str, key_id: &str, seed: u8) -> String {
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

pub(crate) async fn onboard(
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

#[tokio::test]
async fn retired_pair_count_routes_are_not_supported() {
    let app = app().await;
    for (method, path) in [
        ("POST", "/api/v1/trust/operations"),
        (
            "GET",
            "/api/v1/trust/operations/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        ),
    ] {
        let (status, _, body) = send(&app, request(method, path, "{}", None)).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
        assert_eq!(body["code"], "not-found");
    }
}

#[tokio::test]
async fn foreign_registration_management_returns_uniform_not_found_over_http() {
    let app = app().await;
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    onboard(
        &app,
        &manager,
        "application-http-second",
        "client-http-second",
        14,
    )
    .await;
    let foreign = token(&app, "client-http-second", "consumer-http-second-key", 14).await;
    let (status, _, filed) = send(
        &app,
        command_request(
            "/api/v1/registration-requests",
            json!({
                "idempotency_key": "http-foreign-file",
                "created_at_unix_seconds": now(),
                "application_id": "application-http-foreign-applicant",
                "key_id": "foreign-applicant-key",
                "verifying_key": base64url(&signing_key(51).verifying_key().to_bytes()),
                "contact": "foreign@example.test", "subjects": ["foreign-carol"],
            }),
            &foreign,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{filed}");
    let request_id = filed["result"]["request_id"].as_str().unwrap();
    let mut missing_body: Option<Value> = None;
    for id in ["request-unknown", request_id] {
        let (status, headers, body) = send(
            &app,
            request(
                "GET",
                &format!("/api/v1/management/registration-requests/{id}"),
                Body::empty(),
                Some(&manager),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
        assert_eq!(body["code"], "registration-request-not-found");
        assert!(
            headers[header::CONTENT_TYPE]
                .to_str()
                .unwrap()
                .starts_with("application/problem+json")
        );
        if let Some(missing) = &missing_body {
            for field in ["code", "title", "detail", "status"] {
                assert_eq!(body[field], missing[field]);
            }
        } else {
            missing_body = Some(body);
        }
        for action in ["approve", "refuse"] {
            let (status, _, body) = send(
                &app,
                command_request(
                    &format!("/api/v1/management/registration-requests/{id}/{action}"),
                    json!({
                        "idempotency_key": format!("http-denied-{action}-{id}"),
                        "created_at_unix_seconds": now(), "reason": "foreign attempt",
                    }),
                    &manager,
                ),
            )
            .await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
            assert_eq!(body["code"], "registration-request-not-found");
        }
    }
    for status_filter in ["pending", "approved", "refused", "all"] {
        let (status, _, body) = send(
            &app,
            request(
                "GET",
                &format!("/api/v1/management/registration-requests?status={status_filter}"),
                Body::empty(),
                Some(&manager),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert!(body["requests"].as_array().unwrap().is_empty(), "{body}");
    }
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
        "/api/v1/contribution/claims/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/dispute-state",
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
            "/history".to_owned(),
            "/history/detail".to_owned(),
            "/management/history".to_owned(),
            "/management/history/{event_id}".to_owned(),
            "/management/clients".to_owned(),
            "/contribution/claims/{claim_id}/dispute-state".to_owned(),
            "/contribution/lifecycle-events".to_owned(),
            "/contribution/typed-claims".to_owned(),
            "/management/client-lifecycle-operations/{operation_id}".to_owned(),
            "/management/clients/{client_id}/lifecycle".to_owned(),
            "/management/operations/{operation_id}".to_owned(),
            "/management/registration-requests".to_owned(),
            "/registration-requests".to_owned(),
            "/management/registration-requests/{request_id}".to_owned(),
            "/management/registration-requests/{request_id}/approve".to_owned(),
            "/management/registration-requests/{request_id}/refuse".to_owned(),
            "/token".to_owned(),
            "/registration-status/challenge".to_owned(),
            "/registration-status".to_owned(),
            "/passport/subjects/{subject}/projection".to_owned(),
        ])
    );
    for path in [
        "/management/applications",
        "/contribution/typed-claims",
        "/contribution/lifecycle-events",
        "/registration-requests",
    ] {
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
        ClientAuthError::OnboardingClosed,
        ClientAuthError::OperationStale,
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
async fn all_supported_routes_return_contract_shapes_and_fixture_refusals() {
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
    let (status, _, body) = send(&app, request("GET", "/api/v1/contribution/claims/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa/dispute-state", Body::empty(), None)).await;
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
        request(
            "GET",
            "/api/v1/contribution/claims/claim-after-disable/dispute-state",
            Body::empty(),
            Some(&old_token),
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
        "/api/v1/contribution/claims/not-hex/dispute-state",
        "/api/v1/contribution/claims/unknown-claim/dispute-state",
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

/// CLOSE-01 gap 4: "exactly once" is a durable property, not only a response property. The
/// parallel replay batch advances the durable revision by the same amount as one sequential
/// onboarding, adds exactly one application, and a later replay advances nothing.
#[tokio::test]
async fn remediation_close_01_gap4_parallel_replay_commits_exactly_one_durable_effect() {
    async fn revision_and_applications(
        shared: &Arc<tokio::sync::Mutex<PersistedService<InMemoryStore>>>,
    ) -> (u64, usize) {
        let service = shared.lock().await;
        (
            service.revision().map_or(0, |revision| revision.0),
            service.service().registry().application_count(),
        )
    }

    let body =
        json!({"created_at_unix_seconds": now(), "application_id":"application-http-consumer"});

    // Control: one sequential onboarding measures the durable cost of exactly one effect.
    let sequential = Arc::new(tokio::sync::Mutex::new(initialized_service().await));
    let sequential_app = consumer_router(
        ConsumerAppState::from_shared(sequential.clone(), "https://api.ratahq.test").unwrap(),
    );
    let manager = token(
        &sequential_app,
        MANAGEMENT_CLIENT,
        "management-http-key",
        11,
    )
    .await;
    let (revision_before, applications_before) = revision_and_applications(&sequential).await;
    let (status, _, response) = send(
        &sequential_app,
        raw_command(
            "/api/v1/management/applications",
            body.clone(),
            &manager,
            Some("SequentialControlKey01"),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    let (revision_after, applications_after) = revision_and_applications(&sequential).await;
    let single_revision_delta = revision_after - revision_before;
    assert!(single_revision_delta >= 1, "one onboarding must be durable");
    assert_eq!(applications_after, applications_before + 1);

    // Twenty concurrent replays of one key must cost exactly that much, once.
    let shared = Arc::new(tokio::sync::Mutex::new(initialized_service().await));
    let app = consumer_router(
        ConsumerAppState::from_shared(shared.clone(), "https://api.ratahq.test").unwrap(),
    );
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let (revision_before, applications_before) = revision_and_applications(&shared).await;
    let key = "ParallelDurableOnceKey1";
    let tasks = (0..20)
        .map(|_| {
            let app = app.clone();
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
    for task in tasks {
        let (status, _, response) = task.await.unwrap();
        assert_eq!(status, StatusCode::OK, "{response}");
        operation_ids.insert(
            response["result"]["operation_id"]
                .as_str()
                .unwrap()
                .to_owned(),
        );
    }
    assert_eq!(operation_ids.len(), 1, "one key publishes one operation id");
    let (revision_after, applications_after) = revision_and_applications(&shared).await;
    assert_eq!(
        revision_after - revision_before,
        single_revision_delta,
        "the parallel batch must commit exactly one onboarding's worth of durable revisions"
    );
    assert_eq!(applications_after, applications_before + 1);

    // A replay after the batch returns the same id and leaves the durable state unchanged.
    let (status, _, replay) = send(
        &app,
        raw_command("/api/v1/management/applications", body, &manager, Some(key)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{replay}");
    assert!(operation_ids.contains(replay["result"]["operation_id"].as_str().unwrap()));
    assert_eq!(
        revision_and_applications(&shared).await,
        (revision_after, applications_after)
    );
}

/// CLOSE-01 gap 6: malformed and unknown path parameters presented with valid credentials
/// answer with the exact shape the public contract specifies, and never reflect the bearer.
#[tokio::test]
async fn remediation_close_01_gap6_malformed_paths_with_valid_credentials_have_exact_shapes() {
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
    let consumer = token(&app, "client-http-consumer", "consumer-http-key", 12).await;

    let unknown_hex = "a".repeat(64);
    let uppercase_hex = "A".repeat(64);
    let short_hex = "a".repeat(63);
    for (path, bearer, expected_status, code) in [
        (
            "/api/v1/management/operations/not-hex".to_owned(),
            &manager,
            StatusCode::BAD_REQUEST,
            "malformed-request",
        ),
        (
            format!("/api/v1/management/operations/{uppercase_hex}"),
            &manager,
            StatusCode::BAD_REQUEST,
            "malformed-request",
        ),
        (
            format!("/api/v1/management/client-lifecycle-operations/{short_hex}"),
            &manager,
            StatusCode::BAD_REQUEST,
            "malformed-request",
        ),
        (
            format!("/api/v1/management/operations/{unknown_hex}"),
            &manager,
            StatusCode::NOT_FOUND,
            "operation-not-found",
        ),
        (
            "/api/v1/contribution/claims/unknown-claim/dispute-state".to_owned(),
            &consumer,
            StatusCode::NOT_FOUND,
            "claim-not-found",
        ),
    ] {
        let (status, _, body) =
            send(&app, request("GET", &path, Body::empty(), Some(bearer))).await;
        assert_problem(status, &body, expected_status, code);
        assert!(!body.to_string().contains(bearer.as_str()), "{path}");
    }
}

/// SEC-12 (independent review): an invalid percent-encoded path segment reaches the typed
/// problem envelope with the request ID, on every path-parameter route, with valid credentials.
/// Pre-fix these were axum's plain-text `Path` rejections.
#[tokio::test]
async fn remediation_sec_12_invalid_path_encoding_uses_the_problem_envelope() {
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
    let consumer = token(&app, "client-http-consumer", "consumer-http-key", 12).await;
    for (path, bearer) in [
        ("/api/v1/contribution/claims/%FF/dispute-state", &consumer),
        (
            "/api/v1/passport/subjects/%FF/projection?owner_presentation_grant_id=owner-grant-example-00001&purpose=living_record&recipient=kegiatan-one&period_starts_at_unix_seconds=1&period_ends_at_unix_seconds=2",
            &consumer,
        ),
        ("/api/v1/management/operations/%FF", &manager),
        (
            "/api/v1/management/client-lifecycle-operations/%FF",
            &manager,
        ),
    ] {
        let (status, headers, body) =
            send(&app, request("GET", path, Body::empty(), Some(bearer))).await;
        assert_problem(status, &body, StatusCode::BAD_REQUEST, "malformed-request");
        assert_eq!(
            headers[header::CONTENT_TYPE],
            "application/problem+json",
            "{path}"
        );
        assert_eq!(
            body["request_id"].as_str().unwrap(),
            headers["x-request-id"].to_str().unwrap(),
            "{path}"
        );
        assert!(!body.to_string().contains(bearer.as_str()));
    }
}
