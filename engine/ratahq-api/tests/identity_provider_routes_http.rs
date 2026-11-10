//! HTTP tests for the P1 provider-route management routes
//! (`docs/plans/end-person-authentication.md` §2): only the tenant administrator
//! (`management-onboard`) may register, read, rotate and withdraw a route, only for an
//! application its own tenant owns; writes are exactly-once under one `Idempotency-Key`
//! header, each refusal carries its registered problem code, and tenant history records the
//! route without key material.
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
use ratahq_api::consumer::{ConsumerAppState, consumer_router};
use ratahq_engine::{
    AdmissionPolicySet, AuthorityGroup, AuthorityGroupId, AuthorityPolicy, ControllerId,
    EvidenceEpochId, FirstPartyControlRoster, IssuerId, OperatorPrincipal, PolicyScopeId,
    SubjectId,
};
use ratahq_identity::HandleDerivationKey;
use ratahq_service::{
    ADJUDICATION_SCOPE, ApplicationActivationDecision, ApprovedConsumerPackage,
    IdentityMembershipProvisioning, InitialAdjudicationAuthority, InitialManagementAuthority,
    LocalGenesisApproval, PersistedService, ServiceConfig,
    client_auth::{RegisteredWorkloadClient, RetentionPolicy, WorkloadGrant},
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
    ServiceConfig {
        operator: OperatorPrincipal::new(OPERATOR).unwrap(),
        instance_id: InstanceId::new("instance-http-consumer").unwrap(),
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
            history_cursor_secret: [104; 32],
            state_binding: [105; 32],
            registry_snapshot: [106; 32],
            evidence: ratahq_service::EvidenceCustodyMaterial::default(),
            authority_integrity: Some([0xa1; 32]),
        },
        contextual_evidence: ratahq_service::ContextualEvidenceCatalog::default(),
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
            max_assertion_replays: 128,
            max_tokens: 128,
            max_live_assertions_per_client:
                ratahq_service::client_auth::DEFAULT_MAX_LIVE_ASSERTIONS_PER_CLIENT,
            max_live_tokens_per_client:
                ratahq_service::client_auth::DEFAULT_MAX_LIVE_TOKENS_PER_CLIENT,
        },
    }
}

const ADJUDICATOR_CLIENT: &str = "client-http-adjudicator";
const ADJUDICATOR_KEY: &str = "adjudicator-http-key";
const ADJUDICATOR_SEED: u8 = 13;
const ROUTES: &str = "/api/v1/management/identity/applications";

fn adjudication_authority(at: u64) -> InitialAdjudicationAuthority {
    InitialAdjudicationAuthority {
        registration: RegisteredWorkloadClient {
            client_id: ADJUDICATOR_CLIENT.to_owned(),
            token_endpoint_audience: TOKEN_AUDIENCE.to_owned(),
            key_id: ADJUDICATOR_KEY.to_owned(),
            verifying_key: signing_key(ADJUDICATOR_SEED).verifying_key().to_bytes(),
            enabled: true,
            client_epoch: 1,
            key_epoch: 1,
            workload_id: "workload-http-adjudicator".to_owned(),
            application_id: MANAGEMENT_APPLICATION.to_owned(),
            tenant_id: TENANT.to_owned(),
            environment: "production".to_owned(),
            credential_reference: "credential-http-management".to_owned(),
        },
        grant: WorkloadGrant {
            client_id: ADJUDICATOR_CLIENT.to_owned(),
            workload_id: "workload-http-adjudicator".to_owned(),
            application_id: MANAGEMENT_APPLICATION.to_owned(),
            tenant_id: TENANT.to_owned(),
            environment: "production".to_owned(),
            audience: "ratahq-consumer-api".to_owned(),
            purpose: "identity-adjudication".to_owned(),
            scopes: vec![ADJUDICATION_SCOPE.to_owned()],
            mandate_epoch: 1,
            grant_epoch: 1,
            policy_root_epoch: 1,
            expires_at: at + 3_600,
        },
    }
}

/// Genesis, the management authority, the separately installed adjudicator, and one
/// provisioned canonical person. Returns the router and that person's consumer handle.
async fn app() -> (Router, String) {
    let at = now();
    let mut service = PersistedService::start(config(at), InMemoryStore::new())
        .await
        .unwrap();
    service
        .genesis(
            genesis_plan(at),
            AttemptId::new("attempt-http-consumer").unwrap(),
            UnixSeconds(at),
        )
        .await
        .unwrap();
    service
        .commit(|owner| owner.install_initial_management_authority(initial_authority(at)))
        .await
        .unwrap();
    service
        .commit(|owner| owner.install_initial_adjudication_authority(adjudication_authority(at)))
        .await
        .unwrap();
    let handle = service
        .commit(|owner| {
            owner.provision_identity_membership(IdentityMembershipProvisioning {
                application: "application-http-consumer".to_owned(),
                tenant: TENANT.to_owned(),
                subject: "subject-adjudication-1".to_owned(),
                participation_epoch: "epoch-http-adjudication".to_owned(),
                account_user: "user-subject-adjudication-1".to_owned(),
            })
        })
        .await
        .unwrap()
        .handle;
    (
        consumer_router(ConsumerAppState::new(service, "https://api.ratahq.test").unwrap()),
        handle,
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

const CONSUMER_APP: &str = "application-http-consumer";
const MANAGER_KEY: &str = "management-http-key";
const MANAGER_SEED: u8 = 11;
/// RFC 8037 Appendix A Ed25519 public key: a valid curve point.
const PUBLIC_X: &str = "11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo";

fn routes(application: &str, suffix: &str) -> String {
    format!("{ROUTES}/{application}/provider-routes{suffix}")
}

fn key(kid: &str) -> Value {
    json!({"kty": "OKP", "kid": kid, "crv": "Ed25519", "x": PUBLIC_X})
}

fn register_body(idempotency: &str, route: &str) -> Value {
    json!({
        "idempotency_key": idempotency,
        "created_at_unix_seconds": now(),
        "route": route,
        "issuer": "https://idp.example",
        "client_id": "ratahq-app-consumer",
        "redirect_uri": "https://ratahq.test/me/callback",
        "authorization_endpoint": "https://idp.example/authorize",
        "token_endpoint": "https://idp.example/token",
        "namespace_scope_kind": "application",
        "namespace_version": "v1",
        "keys": [key("idp-key-1")]
    })
}

async fn manager(app: &Router) -> String {
    token(app, MANAGEMENT_CLIENT, MANAGER_KEY, MANAGER_SEED).await
}

#[tokio::test]
async fn the_tenant_administrator_registers_reads_rotates_and_withdraws_a_route() {
    let (app, _) = app().await;
    let manager = manager(&app).await;
    let (status, _, registered) = send(
        &app,
        command_request(
            &routes(CONSUMER_APP, ""),
            register_body("route-register", "primary"),
            &manager,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{registered}");
    let route = &registered["result"]["route"];
    assert_eq!(route["key_set_version"], 1);
    assert_eq!(route["state"], "active");
    assert_eq!(route["key_ids"], json!(["idp-key-1"]));
    assert!(!registered.to_string().contains(PUBLIC_X), "{registered}");

    let (status, _, read) = send(
        &app,
        request(
            "GET",
            &routes(CONSUMER_APP, "/primary"),
            Body::empty(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{read}");
    assert_eq!(&read, route);

    let (status, _, rotated) = send(
        &app,
        command_request(
            &routes(CONSUMER_APP, "/primary/keys"),
            json!({"idempotency_key": "route-rotate", "created_at_unix_seconds": now(),
                   "keys": [key("idp-key-2")]}),
            &manager,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{rotated}");
    assert_eq!(rotated["result"]["route"]["key_set_version"], 2);
    assert_eq!(rotated["result"]["route"]["key_ids"], json!(["idp-key-2"]));

    let (status, _, withdrawn) = send(
        &app,
        command_request(
            &routes(CONSUMER_APP, "/primary/withdraw"),
            json!({"idempotency_key": "route-withdraw", "created_at_unix_seconds": now()}),
            &manager,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{withdrawn}");
    assert_eq!(withdrawn["result"]["route"]["state"], "withdrawn");

    // A withdrawn route is terminal: a second withdrawal and a rotation both conflict.
    for (path, body) in [
        (
            routes(CONSUMER_APP, "/primary/withdraw"),
            json!({"idempotency_key": "route-withdraw-again", "created_at_unix_seconds": now()}),
        ),
        (
            routes(CONSUMER_APP, "/primary/keys"),
            json!({"idempotency_key": "route-rotate-withdrawn", "created_at_unix_seconds": now(),
                   "keys": [key("idp-key-3")]}),
        ),
    ] {
        let (status, _, problem) = send(&app, command_request(&path, body, &manager)).await;
        assert_eq!(status, StatusCode::CONFLICT, "{path} {problem}");
        assert_eq!(problem["code"], "identity-provider-route-conflict");
    }
}

#[tokio::test]
async fn route_writes_replay_exactly_and_refuse_a_reused_key_with_a_different_body() {
    let (app, _) = app().await;
    let manager = manager(&app).await;
    let path = routes(CONSUMER_APP, "");
    let first = send(
        &app,
        command_request(&path, register_body("route-replay", "primary"), &manager),
    )
    .await;
    assert_eq!(first.0, StatusCode::OK, "{}", first.2);
    let replay = send(
        &app,
        command_request(&path, register_body("route-replay", "primary"), &manager),
    )
    .await;
    assert_eq!(replay.0, StatusCode::OK, "{}", replay.2);
    assert_eq!(replay.2, first.2);
    let (status, _, problem) = send(
        &app,
        command_request(&path, register_body("route-replay", "secondary"), &manager),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");
    assert_eq!(problem["code"], "idempotency-conflict");
    // A new key naming the same route id is a route conflict, not a second route.
    let (status, _, problem) = send(
        &app,
        command_request(&path, register_body("route-duplicate", "primary"), &manager),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");
    assert_eq!(problem["code"], "identity-provider-route-conflict");
}

#[tokio::test]
async fn route_refusals_carry_their_registered_codes_and_reveal_no_other_tenant() {
    let (app, _) = app().await;
    let manager = manager(&app).await;
    // An application no registration of this tenant owns refuses exactly like an unknown
    // route, so a tenant cannot probe for another tenant's applications.
    let (status, _, problem) = send(
        &app,
        command_request(
            &routes("application-of-someone-else", ""),
            register_body("route-foreign", "primary"),
            &manager,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{problem}");
    assert_eq!(problem["code"], "identity-provider-route-unknown");
    assert!(
        !problem.to_string().contains("application-of-someone-else"),
        "{problem}"
    );
    let (status, _, problem) = send(
        &app,
        request(
            "GET",
            &routes(CONSUMER_APP, "/absent"),
            Body::empty(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{problem}");
    assert_eq!(problem["code"], "identity-provider-route-unknown");

    // Invalid declarations: an insecure issuer and a cross-tenant namespace.
    for (suffix, field, value) in [
        ("http", "issuer", json!("http://idp.example")),
        ("public", "namespace_scope_kind", json!("provider-public")),
        (
            "weak",
            "keys",
            json!([{"kty": "RSA", "kid": "r", "n": "AQAB", "e": "AQAB"}]),
        ),
    ] {
        let mut body = register_body(&format!("route-invalid-{suffix}"), "primary");
        body[field] = value;
        let (status, _, problem) = send(
            &app,
            command_request(&routes(CONSUMER_APP, ""), body, &manager),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{suffix} {problem}"
        );
        assert_eq!(problem["code"], "identity-provider-route-invalid");
    }

    // Neither a role nor a tenant nor a key `alg` can ride the wire.
    for (suffix, field, value) in [
        ("tenant", "tenant", json!("tenant-other")),
        ("role", "role", json!("tenant-administrator")),
    ] {
        let mut body = register_body(&format!("route-field-{suffix}"), "primary");
        body[field] = value;
        let (status, _, problem) = send(
            &app,
            command_request(&routes(CONSUMER_APP, ""), body, &manager),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{suffix} {problem}");
        assert_eq!(problem["code"], "malformed-request");
    }
    let mut body = register_body("route-field-alg", "primary");
    body["keys"][0]["alg"] = json!("HS256");
    let (status, _, problem) = send(
        &app,
        command_request(&routes(CONSUMER_APP, ""), body, &manager),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{problem}");
}

#[tokio::test]
async fn only_the_management_scope_reaches_the_route_management_routes() {
    let (app, _) = app().await;
    let adjudicator = token(&app, ADJUDICATOR_CLIENT, ADJUDICATOR_KEY, ADJUDICATOR_SEED).await;
    let (status, _, problem) = send(
        &app,
        command_request(
            &routes(CONSUMER_APP, ""),
            register_body("route-adjudicator", "primary"),
            &adjudicator,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{problem}");
    assert_eq!(problem["code"], "access_token_scope_insufficient");
    let (status, _, _) = send(
        &app,
        request(
            "GET",
            &routes(CONSUMER_APP, "/primary"),
            Body::empty(),
            Some(&adjudicator),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, _, _) = send(
        &app,
        command_request(
            &routes(CONSUMER_APP, ""),
            register_body("route-anonymous", "primary"),
            "not-a-token",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn a_route_on_the_management_application_registers_its_identity_tenant_fact() {
    let (app, _) = app().await;
    let manager = manager(&app).await;
    let (status, _, registered) = send(
        &app,
        command_request(
            &routes(MANAGEMENT_APPLICATION, ""),
            register_body("route-management-app", "primary"),
            &manager,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{registered}");
    assert_eq!(
        registered["result"]["route"]["application"],
        MANAGEMENT_APPLICATION
    );
}

#[tokio::test]
async fn tenant_history_records_route_writes_without_key_material() {
    let (app, _) = app().await;
    let manager = manager(&app).await;
    let (status, _, registered) = send(
        &app,
        command_request(
            &routes(CONSUMER_APP, ""),
            register_body("route-history", "primary"),
            &manager,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{registered}");
    let (status, _, history) = send(
        &app,
        request(
            "GET",
            "/api/v1/management/history?kind=identity-provider-route-registered",
            Body::empty(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{history}");
    let events = history["events"].as_array().unwrap();
    assert_eq!(events.len(), 1, "{history}");
    assert_eq!(events[0]["actor_client_id"], MANAGEMENT_CLIENT);
    assert_eq!(events[0]["target"]["resource_id"], "primary");
    assert_eq!(events[0]["target"]["secondary_id"], CONSUMER_APP);
    assert!(!history.to_string().contains(PUBLIC_X), "{history}");
}

#[test]
fn the_route_management_routes_are_documented_management_routes() {
    let openapi: Value = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/openapi.json"
    ))
    .unwrap();
    let paths = openapi["paths"].as_object().unwrap();
    for (path, method) in [
        (
            "/management/identity/applications/{application}/provider-routes",
            "post",
        ),
        (
            "/management/identity/applications/{application}/provider-routes/{route}",
            "get",
        ),
        (
            "/management/identity/applications/{application}/provider-routes/{route}/keys",
            "post",
        ),
        (
            "/management/identity/applications/{application}/provider-routes/{route}/withdraw",
            "post",
        ),
    ] {
        let operation = &paths[path][method];
        assert_eq!(
            operation["security"],
            json!([{"workloadBearer": []}]),
            "{path}"
        );
        let has_key = operation["parameters"]
            .as_array()
            .unwrap()
            .contains(&json!({"$ref": "#/components/parameters/IdempotencyKey"}));
        assert_eq!(has_key, method == "post", "{path}");
    }
}
