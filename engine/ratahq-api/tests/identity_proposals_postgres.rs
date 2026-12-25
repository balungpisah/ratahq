//! Real-PostgreSQL persistence of Phase C dual-control proposals: a pending proposal is sealed
//! into the PostgreSQL service snapshot, survives a restart from the same database, and is
//! approvable after it. Requires RATAHQ_TEST_DATABASE_URL (run by postgres-gate.sh); it never
//! skips. The harness is shared in shape with identity_proposals_http.rs.
//! Phase A doc kept for context: HTTP tests for the Phase A identity adjudication routes
//! (`docs/plans/identity-adjudication-api.md`): only the separately provisioned adjudicator
//! client (`identity-adjudication` scope) may call them, writes are exactly-once under one
//! `Idempotency-Key` header, and each identity refusal carries its registered problem code.
#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

use std::{
    collections::BTreeSet,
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
use ratahq_engine::OperatorPrincipal;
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
            history_cursor_secret: [104; 32],
            state_binding: [105; 32],
            evidence: ratahq_service::EvidenceCustodyMaterial::default(),
            authority_integrity: Some([0xa1; 32]),
            provider_client_secrets: Vec::new(),
        },
        contextual_evidence: ratahq_service::ContextualEvidenceCatalog::default(),
    }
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
const PERSONS: &str = "/api/v1/management/identity/persons";
const SECOND_ADJUDICATOR: &str = "client-http-adjudicator-two";
const SECOND_KEY: &str = "adjudicator-two-http-key";
const SECOND_SEED: u8 = 14;
const IDENTITY: &str = "/api/v1/management/identity";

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
    let mut second = adjudication_authority(at);
    second.registration.client_id = SECOND_ADJUDICATOR.to_owned();
    second.grant.client_id = SECOND_ADJUDICATOR.to_owned();
    second.registration.key_id = SECOND_KEY.to_owned();
    second.registration.verifying_key = signing_key(SECOND_SEED).verifying_key().to_bytes();
    service
        .commit(|owner| {
            owner.reconcile_adjudication_authorities(vec![adjudication_authority(at), second])
        })
        .await
        .unwrap();
    for subject in ["subject-duplicate-1"] {
        service
            .commit(|owner| {
                owner.provision_identity_membership(IdentityMembershipProvisioning {
                    application: "application-http-consumer".to_owned(),
                    tenant: TENANT.to_owned(),
                    subject: subject.to_owned(),
                    participation_epoch: format!("epoch-{subject}"),
                    account_user: format!("user-{subject}"),
                })
            })
            .await
            .unwrap();
    }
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

async fn send_raw(app: &Router, request: Request<Body>) -> (StatusCode, Vec<u8>) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    (status, bytes.to_vec())
}

fn open_body(key: &str, case: &str, decision: &str) -> Value {
    json!({
        "idempotency_key": key,
        "created_at_unix_seconds": now(),
        "case": case,
        "decision": decision,
        "reason_class": "continuity-contested"
    })
}

fn adjudication_body(key: &str, reason_class: &str) -> Value {
    json!({
        "idempotency_key": key,
        "created_at_unix_seconds": now(),
        "reason_class": reason_class
    })
}

fn person(subject: &str, suffix: &str) -> String {
    format!("{PERSONS}/{subject}{suffix}")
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

async fn onboarded_consumer_token(app: &Router) -> String {
    let manager = token(app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let (status, _, onboarded) = send(
        app,
        command_request(
            "/api/v1/management/applications",
            json!({
                "idempotency_key": "onboard-consumer",
                "created_at_unix_seconds": now(),
                "application_id": "application-http-consumer"
            }),
            &manager,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{onboarded}");
    token(app, "client-http-consumer", "consumer-http-key", 12).await
}

async fn tokens(app: &Router) -> (String, String) {
    (
        token(app, ADJUDICATOR_CLIENT, ADJUDICATOR_KEY, ADJUDICATOR_SEED).await,
        token(app, SECOND_ADJUDICATOR, SECOND_KEY, SECOND_SEED).await,
    )
}

/// Opens the duplicate's case `case-7m1`, as a merge requires.
async fn open_duplicate_case(app: &Router, adjudicator: &str) {
    let (status, _, body) = send(
        app,
        command_request(
            &person("subject-duplicate-1", "/resolution-cases"),
            open_body("open-duplicate", "case-7m1", "suspected-duplicate"),
            adjudicator,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

fn merge_body(label: &str) -> Value {
    json!({
        "idempotency_key": label,
        "created_at_unix_seconds": now(),
        "case": "case-7m1",
        "continuing": "subject-adjudication-1",
        "duplicate": "subject-duplicate-1",
        "rebind": [],
        "reason_class": "same-human-evidence"
    })
}

fn decision(label: &str) -> Value {
    adjudication_body(label, "second-review-concurs")
}

async fn file_merge(app: &Router, adjudicator: &str, label: &str) -> String {
    let (status, _, filed) = send(
        app,
        command_request(
            &format!("{IDENTITY}/merge-proposals"),
            merge_body(label),
            adjudicator,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{filed}");
    assert_eq!(filed["result"]["proposal"]["state"], "pending");
    filed["result"]["proposal"]["proposal_id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn schema_name_at(nanos: u128) -> String {
    static SCHEMA_COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let counter = SCHEMA_COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let schema = format!(
        "ratahq_proposals_{}_{}_{}",
        std::process::id(),
        nanos,
        counter
    );
    assert!(
        schema
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    );
    schema
}

#[test]
fn schema_names_stay_unique_at_the_same_clock_tick() {
    let fixed_nanos = 1_798_167_032_486_778_729;
    assert_ne!(schema_name_at(fixed_nanos), schema_name_at(fixed_nanos));
}

async fn postgres_store() -> (ratahq_store_postgres::PostgresStore, sqlx::PgPool, String) {
    use std::str::FromStr as _;
    let url = std::env::var("RATAHQ_TEST_DATABASE_URL").expect(
        "RATAHQ_TEST_DATABASE_URL is required for identity proposal PostgreSQL evidence; it never skips",
    );
    let admin = sqlx::PgPool::connect(&url).await.unwrap();
    let schema = schema_name_at(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
    );
    sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
        .execute(&admin)
        .await
        .unwrap();
    let options = sqlx::postgres::PgConnectOptions::from_str(&url)
        .unwrap()
        .options([("search_path", schema.as_str())]);
    let store = ratahq_store_postgres::PostgresStore::connect_with_options(options)
        .await
        .unwrap();
    (store, admin, schema)
}

async fn started<S: ratahq_store::Store + Clone + 'static>(
    store: S,
    at: u64,
) -> PersistedService<S> {
    started_for_review(store, at, at).await
}

async fn started_for_review<S: ratahq_store::Store + Clone + 'static>(
    store: S,
    at: u64,
    review_at: u64,
) -> PersistedService<S> {
    let mut service = PersistedService::start(config(at), store).await.unwrap();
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
    let mut second = adjudication_authority(review_at);
    second.registration.client_id = SECOND_ADJUDICATOR.to_owned();
    second.grant.client_id = SECOND_ADJUDICATOR.to_owned();
    second.registration.key_id = SECOND_KEY.to_owned();
    second.registration.verifying_key = signing_key(SECOND_SEED).verifying_key().to_bytes();
    let configured = vec![adjudication_authority(review_at), second];
    if service
        .service()
        .adjudication_reconcile_needed_for(&configured)
    {
        service
            .commit(|owner| owner.reconcile_adjudication_authorities(configured))
            .await
            .unwrap();
    }
    service
}

#[tokio::test]
async fn a_pending_identity_proposal_persists_in_postgres_across_restart() {
    let (store, admin, schema) = postgres_store().await;
    approved_merge(&store, now(), true).await;
    cleanup(store, admin, schema).await;
}

async fn approved_merge(
    store: &ratahq_store_postgres::PostgresStore,
    at: u64,
    shared: bool,
) -> Value {
    let mut service = started(store.clone(), at).await;
    for subject in ["subject-adjudication-1", "subject-duplicate-1"] {
        service
            .commit(|owner| {
                owner.provision_identity_membership(IdentityMembershipProvisioning {
                    application: if !shared && subject == "subject-adjudication-1" {
                        MANAGEMENT_APPLICATION
                    } else {
                        "application-http-consumer"
                    }
                    .to_owned(),
                    tenant: TENANT.to_owned(),
                    subject: subject.to_owned(),
                    participation_epoch: format!("epoch-{subject}"),
                    account_user: format!("user-{subject}"),
                })
            })
            .await
            .unwrap();
    }
    approve_merge_between(store, at, service, "case-7m1").await
}

async fn approve_merge_between(
    store: &ratahq_store_postgres::PostgresStore,
    at: u64,
    service: PersistedService<ratahq_store_postgres::PostgresStore>,
    case: &str,
) -> Value {
    let app = consumer_router(ConsumerAppState::new(service, "https://api.ratahq.test").unwrap());
    let first = token(&app, ADJUDICATOR_CLIENT, ADJUDICATOR_KEY, ADJUDICATOR_SEED).await;
    let (status, _, opened) = send(
        &app,
        command_request(
            &person("subject-duplicate-1", "/resolution-cases"),
            open_body(&format!("pg-open-{case}"), case, "suspected-duplicate"),
            &first,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{opened}");
    let (status, _, filed) = send(
        &app,
        command_request(
            &format!("{IDENTITY}/merge-proposals"),
            json!({
                "idempotency_key": format!("pg-file-{case}"),
                "created_at_unix_seconds": now(),
                "case": case,
                "continuing": "subject-adjudication-1",
                "duplicate": "subject-duplicate-1",
                "rebind": [],
                "reason_class": "same-human-evidence"
            }),
            &first,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{filed}");
    let id = filed["result"]["proposal"]["proposal_id"]
        .as_str()
        .unwrap()
        .to_owned();
    drop(app);

    // Restart from the same PostgreSQL schema: the proposal is restored from the sealed
    // snapshot, still pending, and a second adjudicator can approve it.
    let restarted = started(store.clone(), at).await;
    let app = consumer_router(ConsumerAppState::new(restarted, "https://api.ratahq.test").unwrap());
    let second = token(&app, SECOND_ADJUDICATOR, SECOND_KEY, SECOND_SEED).await;
    let (status, _, view) = send(
        &app,
        request(
            "GET",
            &format!("{IDENTITY}/merge-proposals/{id}"),
            Body::empty(),
            Some(&second),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{view}");
    assert_eq!(view["state"], "pending");
    assert_eq!(view["proposer_client_id"], ADJUDICATOR_CLIENT);
    let (status, _, approved) = send(
        &app,
        command_request(
            &format!("{IDENTITY}/merge-proposals/{id}/approve"),
            adjudication_body(&format!("pg-approve-{case}"), "second-review-concurs"),
            &second,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    assert_eq!(approved["result"]["proposal"]["state"], "approved");
    // The approval history row is in PostgreSQL with both parties and no subject id.
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let (status, _, history) = send(
        &app,
        request(
            "GET",
            "/api/v1/management/history?kind=identity-proposal-approved",
            Body::empty(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{history}");
    assert_eq!(
        history["events"][0]["summary"]["proposer_client_id"],
        ADJUDICATOR_CLIENT
    );
    assert!(!history.to_string().contains("subject-duplicate-1"));
    drop(app);

    approved["result"]["merge_record"].clone()
}

async fn cleanup(store: ratahq_store_postgres::PostgresStore, admin: sqlx::PgPool, schema: String) {
    store.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(&admin)
    .await
    .unwrap();
    admin.close().await;
}

async fn split_after_settlement(
    store: &ratahq_store_postgres::PostgresStore,
    at: u64,
    path: &std::path::Path,
    assignments: &Value,
    pending: u64,
) {
    let mut service = PersistedService::start(config(at), store.clone())
        .await
        .unwrap();
    assert_eq!(
        service.settle_removals(path).await.unwrap().splits_pending,
        pending
    );
    let app = consumer_router(ConsumerAppState::new(service, "https://api.ratahq.test").unwrap());
    let (status, approved) = submit_split(&app, assignments, "case-7s1").await;
    assert_eq!(status, StatusCode::OK, "{approved}");
}

async fn submit_split(app: &Router, assignments: &Value, case: &str) -> (StatusCode, Value) {
    let first = token(app, ADJUDICATOR_CLIENT, ADJUDICATOR_KEY, ADJUDICATOR_SEED).await;
    let second = token(app, SECOND_ADJUDICATOR, SECOND_KEY, SECOND_SEED).await;
    let (status, _, split) = send(
        app,
        command_request(
            &format!("{IDENTITY}/split-proposals"),
            json!({
                "idempotency_key":format!("pg-split-{case}"),
                "created_at_unix_seconds":now(),
                "case":case,
                "merge_case":"case-7m1",
                "assignments":assignments,
                "reason_class":"erroneous-merge"
            }),
            &second,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{split}");
    let id = split["result"]["proposal"]["proposal_id"].as_str().unwrap();
    let (status, _, approved) = send(
        app,
        command_request(
            &format!("{IDENTITY}/split-proposals/{id}/approve"),
            adjudication_body(&format!("pg-approve-{case}"), "second-review-concurs"),
            &first,
        ),
    )
    .await;
    (status, approved)
}

async fn copy_merged_state(pool: &sqlx::PgPool, schema: &str, copy: &str) {
    // With the writer dropped, copy the service, authority, and operation history
    // into an independently migrated schema before the first split.
    for table in [
        "service_snapshots",
        "authority_entities",
        "authority_tokens",
        "operations",
        "business_history",
        "business_history_high_water",
    ] {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO {copy}.{table} SELECT * FROM {schema}.{table}"
        )))
        .execute(pool)
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn direct_departure_during_a_listed_split_separates_without_reenrolment() {
    let (store, admin, schema) = postgres_store().await;
    let (backup, pool, copy) = postgres_store().await;
    let at = now();
    let merge = approved_merge(&store, at, false).await;
    copy_merged_state(&pool, &schema, &copy).await;
    let path = std::env::temp_dir().join(format!("{schema}.removals"));
    let service = PersistedService::start(config(at), store.clone())
        .await
        .unwrap();
    service.create_removals(&path).unwrap();
    drop(service);
    let origin = merge["memberships"][0]["origin_membership"]
        .as_str()
        .unwrap();
    let named = json!({(origin):{"assignment":"assign-to","subject":"subject-duplicate-1"}});
    split_after_settlement(&store, at, &path, &named, 0).await;

    let mut pending = PersistedService::start(config(at), backup.clone())
        .await
        .unwrap();
    assert_eq!(
        pending.settle_removals(&path).await.unwrap().splits_pending,
        1
    );
    let duplicate = ratahq_engine::SubjectId::new("subject-duplicate-1").unwrap();
    let continuing = ratahq_engine::SubjectId::new("subject-adjudication-1").unwrap();
    let application = ratahq_identity::ApplicationId::new("application-http-consumer").unwrap();
    let cap = pending
        .service()
        .identity()
        .test_subject_capability(
            &continuing,
            Some(&application),
            ratahq_identity::SubjectSessionClass::Ordinary,
        )
        .unwrap();
    pending
        .commit(|owner| owner.subject_leave_application(cap))
        .await
        .unwrap();
    // Approve in the same process, without running settlement again.
    let app = consumer_router(ConsumerAppState::new(pending, "https://api.ratahq.test").unwrap());
    let (status, problem) = submit_split(&app, &named, "case-7s1").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
    assert_eq!(problem["code"], "identity-transition-refused");
    let ambiguous = json!({(origin):{"assignment":"ambiguous"}});
    let (status, approved) = submit_split(&app, &ambiguous, "case-7s2").await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    drop(app);
    for _ in 0..2 {
        let mut restarted = PersistedService::start(config(at), backup.clone())
            .await
            .unwrap();
        assert_eq!(
            restarted
                .settle_removals(&path)
                .await
                .unwrap()
                .splits_pending,
            0
        );
        let identity = restarted.service().identity();
        for person in [&duplicate, &continuing] {
            assert_eq!(
                identity.person(person).unwrap().disposition(),
                &ratahq_identity::PersonDisposition::Canonical
            );
            assert!(
                identity
                    .pair_reserving_membership(person, &application)
                    .is_none()
            );
        }
    }
    assert!(
        problem["detail"]
            .as_str()
            .unwrap()
            .contains("unknown who left"),
        "{problem}"
    );
    std::fs::remove_file(path).unwrap();
    cleanup(store, admin, schema).await;
    cleanup(backup, pool, copy).await;
}

#[tokio::test]
async fn restored_shared_application_preserves_the_departed_replacement() {
    check_departed_replacement(false).await;
}

#[tokio::test]
async fn restored_shared_application_follows_a_later_merge() {
    check_departed_replacement(true).await;
}

async fn check_departed_replacement(later_merge: bool) {
    let (store, admin, schema) = postgres_store().await;
    let (backup, pool, copy) = postgres_store().await;
    let at = now();
    let merge = approved_merge(&store, at, true).await;
    let mut assignments = json!({});
    for row in merge["memberships"].as_array().unwrap() {
        let subject = &row["origin_subject"];
        let assignment = if subject == "subject-adjudication-1" {
            "remains-with"
        } else {
            "assign-to"
        };
        assignments[row["origin_membership"].as_str().unwrap()] =
            json!({"subject":subject,"assignment":assignment});
    }
    copy_merged_state(&pool, &schema, &copy).await;
    let path = std::env::temp_dir().join(format!("{schema}.removals"));
    let service = PersistedService::start(config(at), store.clone())
        .await
        .unwrap();
    service.create_removals(&path).unwrap();
    drop(service);
    split_after_settlement(&store, at, &path, &assignments, 0).await;
    let mut service = PersistedService::start(config(at), store.clone())
        .await
        .unwrap();
    service.settle_removals(&path).await.unwrap();
    let duplicate = ratahq_engine::SubjectId::new("subject-duplicate-1").unwrap();
    let continuing = ratahq_engine::SubjectId::new("subject-adjudication-1").unwrap();
    let application = ratahq_identity::ApplicationId::new("application-http-consumer").unwrap();
    let kept = service
        .service()
        .identity()
        .pair_reserving_membership(&continuing, &application)
        .unwrap()
        .membership_id
        .clone();
    let departing = if later_merge {
        approve_merge_between(&store, at, service, "case-8m2").await;
        service = PersistedService::start(config(at), store.clone())
            .await
            .unwrap();
        service.settle_removals(&path).await.unwrap();
        &continuing
    } else {
        &duplicate
    };
    let cap = service
        .service()
        .identity()
        .test_subject_capability(
            departing,
            Some(&application),
            ratahq_identity::SubjectSessionClass::Ordinary,
        )
        .unwrap();
    let leaving = service
        .commit(|owner| owner.subject_leave_application(cap))
        .await
        .unwrap();
    service
        .commit(|owner| owner.subject_close_departure(&leaving))
        .await
        .unwrap();
    service.settle_removals(&path).await.unwrap();
    drop(service);

    split_after_settlement(&backup, at, &path, &assignments, 1).await;
    for _ in 0..2 {
        let mut restarted = PersistedService::start(config(at), backup.clone())
            .await
            .unwrap();
        assert_eq!(
            restarted
                .settle_removals(&path)
                .await
                .unwrap()
                .splits_pending,
            0
        );
        let identity = restarted.service().identity();
        assert!(
            identity
                .pair_reserving_membership(&duplicate, &application)
                .is_none()
        );
        if later_merge {
            assert!(
                identity
                    .pair_reserving_membership(&continuing, &application)
                    .is_none()
            );
        } else {
            assert_eq!(
                identity
                    .pair_reserving_membership(&continuing, &application)
                    .unwrap()
                    .membership_id,
                kept
            );
        }
    }

    std::fs::remove_file(path).unwrap();
    cleanup(store, admin, schema).await;
    cleanup(backup, pool, copy).await;
}

/// An ID token of `sub` from the test provider, signed with the key the route pins.
fn id_token(sub: &str, nonce: &str, at: u64) -> String {
    let header = base64url(
        json!({"alg": "EdDSA", "kid": "idp-key"})
            .to_string()
            .as_bytes(),
    );
    let claims = base64url(
        json!({
            "iss": "https://idp.example",
            "aud": "ratahq-subject-client",
            "sub": sub,
            "iat": at,
            "exp": at + 300,
            "auth_time": at,
            "nonce": nonce,
        })
        .to_string()
        .as_bytes(),
    );
    let input = format!("{header}.{claims}");
    let signature = signing_key(77).sign(input.as_bytes());
    format!("{input}.{}", base64url(&signature.to_bytes()))
}

#[tokio::test]
async fn a_sign_in_method_and_its_session_keep_their_route_in_postgres_across_restart() {
    let (store, admin, schema) = postgres_store().await;
    let at = now();
    let mut service = started(store.clone(), at).await;
    let secret = ratahq_identity::InvitationSecret::from_csprng_bytes([7; 32]);
    let invitation = service
        .commit(move |owner| {
            let provisioned =
                owner.provision_identity_membership(IdentityMembershipProvisioning {
                    application: MANAGEMENT_APPLICATION.to_owned(),
                    tenant: TENANT.to_owned(),
                    subject: "subject-route-1".to_owned(),
                    participation_epoch: "epoch-subject-route-1".to_owned(),
                    account_user: "user-subject-route-1".to_owned(),
                })?;
            owner.issue_identity_invitation(&provisioned.membership, &secret, at)?;
            Ok(secret.expose_once())
        })
        .await
        .unwrap();
    let service = std::sync::Arc::new(tokio::sync::Mutex::new(service));
    let app = consumer_router(
        ConsumerAppState::from_shared(std::sync::Arc::clone(&service), "https://api.ratahq.test")
            .unwrap(),
    );
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let (status, _, registered) = send(
        &app,
        command_request(
            &format!(
                "/api/v1/management/identity/applications/{MANAGEMENT_APPLICATION}/provider-routes"
            ),
            json!({
                "idempotency_key": "pg-route",
                "created_at_unix_seconds": now(),
                "route": "primary",
                "issuer": "https://idp.example",
                "client_id": "ratahq-subject-client",
                "redirect_uri": "https://api.ratahq.test/api/v1/subject/login/callback",
                "authorization_endpoint": "https://idp.example/authorize",
                "token_endpoint": "https://idp.example/token",
                "namespace_scope_kind": "application",
                "namespace_version": "v1",
                "keys": [{
                    "kty": "OKP",
                    "kid": "idp-key",
                    "crv": "Ed25519",
                    "x": base64url(signing_key(77).verifying_key().as_bytes()),
                }],
            }),
            &manager,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{registered}");
    let nonce = "nonce-0123456789abcdef";
    let sign_in_at = now();
    let session = {
        let mut service = service.lock().await;
        service
            .redeem_subject_invitation(
                ratahq_service::RedeemInvitationCommand {
                    created_at_unix_seconds: sign_in_at,
                    application: MANAGEMENT_APPLICATION.to_owned(),
                    route: "primary".to_owned(),
                    invitation,
                    id_token: id_token("idp-sub-route-1", nonce, sign_in_at),
                    nonce: nonce.to_owned(),
                },
                sign_in_at,
            )
            .await
            .unwrap();
        service
            .complete_subject_login(
                MANAGEMENT_APPLICATION,
                "primary",
                &id_token("idp-sub-route-1", nonce, sign_in_at),
                nonce,
                None,
                sign_in_at,
            )
            .await
            .unwrap()
            .handle
    };
    drop((app, service));

    // Both stored records name the exact route.
    let route = json!({"route": "primary", "scope": "application"});
    let bindings: Vec<Vec<u8>> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT value_bytes FROM \"{schema}\".authority_entities WHERE collection = 'identity/binding'"
    )))
    .fetch_all(&admin)
    .await
    .unwrap();
    let recorded: Vec<Value> = bindings
        .iter()
        .map(|row| serde_json::from_slice::<Value>(row).unwrap())
        .filter(|binding| binding.get("sign_in_route").is_some())
        .collect();
    assert_eq!(recorded.len(), 1, "{recorded:?}");
    assert_eq!(recorded[0]["sign_in_route"], route);
    let anchors: Vec<Vec<u8>> = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT anchor FROM \"{schema}\".subject_sessions"
    )))
    .fetch_all(&admin)
    .await
    .unwrap();
    assert!(!anchors.is_empty());
    for anchor in &anchors {
        let anchor: Value = serde_json::from_slice(anchor).unwrap();
        assert_eq!(anchor["sign_in_route"], route);
    }

    // A restart from the same schema revalidates the session and signs the person in again.
    let mut restarted = started(store.clone(), at).await;
    restarted
        .read_authority()
        .subject_session(&session, sign_in_at)
        .await
        .unwrap();
    restarted
        .complete_subject_login(
            MANAGEMENT_APPLICATION,
            "primary",
            &id_token("idp-sub-route-1", nonce, sign_in_at),
            nonce,
            None,
            sign_in_at,
        )
        .await
        .unwrap();
    drop(restarted);

    store.close().await;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DROP SCHEMA \"{schema}\" CASCADE"
    )))
    .execute(&admin)
    .await
    .unwrap();
    admin.close().await;
}

#[tokio::test]
async fn concurrent_recovery_completions_leave_one_replacement_after_postgres_restart() {
    use ratahq_identity::StepUpAction;
    use ratahq_service::client_auth::AuthorizedWorkload;
    use ratahq_test_idp::passkey::SoftwarePasskey;

    let (store, admin, schema) = postgres_store().await;
    let review = now();
    let at = review - ratahq_identity::recovery::RECOVERY_QUARANTINE_SECONDS;
    let mut service = started_for_review(store.clone(), at, review).await;
    let manager = AuthorizedWorkload {
        client_id: MANAGEMENT_CLIENT.to_owned(),
        workload_id: "workload-http-management".to_owned(),
        application_id: MANAGEMENT_APPLICATION.to_owned(),
        tenant_id: TENANT.to_owned(),
        environment: "production".to_owned(),
        audience: "ratahq-consumer-api".to_owned(),
        purpose: "management".to_owned(),
        scope: "management-onboard".to_owned(),
    };
    let route = serde_json::from_value(json!({
        "idempotency_key":"core-route-registration-key", "created_at_unix_seconds":at,
        "application": MANAGEMENT_APPLICATION, "route":"primary",
        "issuer":"https://idp.example", "client_id":"ratahq-subject-client",
        "redirect_uri":"https://api.ratahq.test/api/v1/subject/login/callback",
        "authorization_endpoint":"https://idp.example/authorize", "token_endpoint":"https://idp.example/token",
        "namespace_scope_kind":"application","namespace_version":"v1",
        "keys":[{"kty":"OKP","kid":"idp-key","crv":"Ed25519",
            "x":base64url(signing_key(77).verifying_key().as_bytes())}]
    })).unwrap();
    let nonce = "nonce-0123456789abcdef";
    let login = id_token("idp-recovery", nonce, at);
    service
        .commit(|owner| {
            owner.register_core_provider_route_for_test(&manager, &route)?;
            owner.sign_up_through_core_route_for_test(
                (MANAGEMENT_APPLICATION, "primary"),
                "subject-recovered",
                (&login, nonce),
                at,
            )
        })
        .await
        .unwrap();
    let mut session = service
        .complete_subject_login(MANAGEMENT_APPLICATION, "primary", &login, nonce, None, at)
        .await
        .unwrap();
    let mut codes = None;
    for action in [StepUpAction::RecoveryCodes, StepUpAction::AddPasskey] {
        let start = service
            .begin_subject_step_up(&session.handle, &session.csrf_token, action, at)
            .await
            .unwrap();
        session = service
            .complete_subject_step_up(
                &start.session_verifier,
                "primary",
                &login,
                nonce,
                action,
                at,
                at,
            )
            .await
            .unwrap();
        if action == StepUpAction::RecoveryCodes {
            let (_, shown, rotated) = service
                .enroll_subject_recovery_codes(
                    &session.handle,
                    &session.csrf_token,
                    "recovery-codes-operation-01",
                    at,
                )
                .await
                .unwrap();
            session = rotated.unwrap();
            codes = shown;
        }
    }
    let origin = "https://me.example";
    let site = ratahq_passkey::PasskeySite::new(origin).unwrap();
    let start = service
        .begin_passkey_addition(&site, &session.handle, &session.csrf_token, at)
        .await
        .unwrap();
    let answer = SoftwarePasskey::new(origin, 1).create(&start.options);
    service
        .complete_passkey_addition(
            &site,
            &session.handle,
            &session.csrf_token,
            "passkey-add-operation-01",
            Some((start.pending, start.session_verifier)),
            &answer,
            "Phone",
            at,
        )
        .await
        .unwrap();
    let recovery = service
        .begin_subject_recovery(MANAGEMENT_APPLICATION, &codes.unwrap()[0], None, at)
        .await
        .unwrap();
    assert_eq!(recovery.quarantine_until, review);
    assert!(
        service
            .read_authority()
            .subject_passkeys(&recovery.session.handle, at)
            .await
            .is_err()
    );
    let app = consumer_router(
        ConsumerAppState::from_shared(
            std::sync::Arc::new(tokio::sync::Mutex::new(service)),
            "https://api.ratahq.test",
        )
        .unwrap(),
    );
    let (first, second) = tokens(&app).await;
    let complete = |token: &str, key: &str| {
        command_request(
            &format!("{PERSONS}/subject-recovered/recovery/complete"),
            json!({
                "idempotency_key":key,"created_at_unix_seconds":review,"reason_class":"recovery-review"
            }),
            token,
        )
    };
    let (a, b) = tokio::join!(
        send(&app, complete(&first, "first-completion")),
        send(&app, complete(&second, "second-completion"))
    );
    let (success, refused) = if a.0 == StatusCode::OK {
        (a, b)
    } else {
        (b, a)
    };
    assert_eq!(success.0, StatusCode::OK, "{}", success.2);
    assert_eq!(
        refused.2["code"], "identity-transition-refused",
        "{}",
        refused.2
    );
    drop(app);
    let mut restarted = PersistedService::start(config(at), store.clone())
        .await
        .unwrap();
    let now = now();
    let fresh = restarted
        .complete_subject_login(
            MANAGEMENT_APPLICATION,
            "primary",
            &id_token("idp-recovery", nonce, now),
            nonce,
            None,
            now,
        )
        .await
        .unwrap();
    let view = restarted
        .read_authority()
        .subject_passkeys(&fresh.handle, now)
        .await
        .unwrap();
    assert!(view.passkeys.is_empty());
    assert!(view.replacement_after_recovery);
    assert_eq!(
        restarted
            .service()
            .identity()
            .events()
            .iter()
            .filter(|event| matches!(
                event.kind,
                ratahq_identity::IdentityEventKind::PasskeysEnded
            ))
            .count(),
        1
    );
    drop(restarted);
    cleanup(store, admin, schema).await;
}
