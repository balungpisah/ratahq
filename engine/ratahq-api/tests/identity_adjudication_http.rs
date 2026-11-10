//! HTTP tests for the Phase A identity adjudication routes
//! (`docs/plans/identity-adjudication-api.md`): only the separately provisioned adjudicator
//! client (`identity-adjudication` scope) may call them, writes are exactly-once under one
//! `Idempotency-Key` header, and each identity refusal carries its registered problem code.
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
const PERSONS: &str = "/api/v1/management/identity/persons";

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

#[tokio::test]
async fn a_management_token_is_refused_on_every_adjudication_route() {
    let (app, _) = app().await;
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let subject = "subject-adjudication-1";
    for request in [
        request("GET", &person(subject, ""), Body::empty(), Some(&manager)),
        command_request(
            &person(subject, "/resolution-cases"),
            open_body("manager-open", "case-m", "contested"),
            &manager,
        ),
        command_request(
            &person(subject, "/resolution-cases/case-m/close"),
            adjudication_body("manager-close", "contest-dismissed"),
            &manager,
        ),
        command_request(
            &person(subject, "/canonicalize"),
            adjudication_body("manager-canonical", "duplicate-review-complete"),
            &manager,
        ),
    ] {
        let (status, _, problem) = send(&app, request).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{problem}");
        assert_eq!(problem["code"], "access_token_scope_insufficient");
    }
    // No token at all is 401.
    let adjudicator = token(&app, ADJUDICATOR_CLIENT, ADJUDICATOR_KEY, ADJUDICATOR_SEED).await;
    let (status, _, _) = send(
        &app,
        request("GET", &person(subject, ""), Body::empty(), None),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    // The adjudicator, in turn, holds no management authority.
    let (status, _, problem) = send(
        &app,
        request(
            "GET",
            "/api/v1/management/clients",
            Body::empty(),
            Some(&adjudicator),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{problem}");
    assert_eq!(problem["code"], "access_token_scope_insufficient");
}

#[tokio::test]
async fn the_adjudicator_opens_reads_and_closes_a_case() {
    let (app, _) = app().await;
    let adjudicator = token(&app, ADJUDICATOR_CLIENT, ADJUDICATOR_KEY, ADJUDICATOR_SEED).await;
    let subject = "subject-adjudication-1";

    let (status, _, state) = send(
        &app,
        request(
            "GET",
            &person(subject, ""),
            Body::empty(),
            Some(&adjudicator),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert_eq!(
        state,
        json!({
            "subject": subject,
            "disposition": "canonical",
            "control": "controlled",
            "resolution": "settled",
            "uncertainty": null,
            "open_case": null,
            "person_epoch": state["person_epoch"],
            "participation_epoch_status": "active"
        })
    );

    let (status, _, opened) = send(
        &app,
        command_request(
            &person(subject, "/resolution-cases"),
            open_body("open-one", "case-one", "suspected-duplicate"),
            &adjudicator,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{opened}");
    let result = &opened["result"];
    assert_eq!(result["subject"], subject);
    assert_eq!(result["case"], "case-one");
    assert_eq!(result["resolution"], "suspected-duplicate");
    assert_eq!(result["open_case"], "case-one");
    assert_eq!(result["adjudicator_client_id"], ADJUDICATOR_CLIENT);
    assert_eq!(result["operator_principal"], OPERATOR);
    assert_eq!(result["reason_class"], "continuity-contested");
    assert_eq!(result["operation_id"].as_str().unwrap().len(), 64);

    let (status, _, state) = send(
        &app,
        request(
            "GET",
            &person(subject, ""),
            Body::empty(),
            Some(&adjudicator),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(state["uncertainty"], "suspected-duplicate");
    assert_eq!(state["open_case"], "case-one");
    assert_eq!(state["disposition"], "canonical");
    assert_eq!(state["control"], "controlled");

    let (status, _, closed) = send(
        &app,
        command_request(
            &person(subject, "/resolution-cases/case-one/close"),
            adjudication_body("close-one", "duplicate-dismissed"),
            &adjudicator,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{closed}");
    assert_eq!(closed["result"]["resolution"], "settled");
    assert_eq!(closed["result"]["open_case"], Value::Null);
    assert_eq!(closed["result"]["case"], "case-one");

    // The writes are business history for the tenant's management, with the caller's reason
    // and the adjudicator client, but never the canonical subject.
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let (status, _, history) = send(
        &app,
        request(
            "GET",
            "/api/v1/management/history?kind=identity-case-opened",
            Body::empty(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{history}");
    let events = history["events"].as_array().unwrap();
    assert_eq!(events.len(), 1, "{history}");
    assert_eq!(events[0]["actor_client_id"], ADJUDICATOR_CLIENT);
    assert_eq!(events[0]["target"]["resource_id"], result["operation_id"]);
    assert_eq!(events[0]["target"]["secondary_id"], "case-one");
    assert_eq!(events[0]["summary"]["reason_class"], "continuity-contested");
    assert_eq!(
        events[0]["summary"]["adjudicator_client_id"],
        ADJUDICATOR_CLIENT
    );
    assert!(!history.to_string().contains(subject), "{history}");
}

#[tokio::test]
async fn adjudication_writes_take_exactly_one_idempotency_header_and_replay_exactly() {
    let (app, _) = app().await;
    let adjudicator = token(&app, ADJUDICATOR_CLIENT, ADJUDICATOR_KEY, ADJUDICATOR_SEED).await;
    let path = person("subject-adjudication-1", "/resolution-cases");
    let mut body = open_body("unused", "case-replay", "contested");
    body.as_object_mut().unwrap().remove("idempotency_key");

    // Missing header.
    let (status, _, problem) = send(
        &app,
        request("POST", &path, body.to_string(), Some(&adjudicator)),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(problem["code"], "malformed-request");
    // Duplicate header.
    let mut duplicate = request("POST", &path, body.to_string(), Some(&adjudicator));
    duplicate.headers_mut().append(
        "idempotency-key",
        "first-idempotency-key-0001".parse().unwrap(),
    );
    duplicate.headers_mut().append(
        "idempotency-key",
        "second-idempotency-key-002".parse().unwrap(),
    );
    let (status, _, problem) = send(&app, duplicate).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(problem["code"], "malformed-request");
    // The key is never a body field, and no role (or any other unknown field) is accepted.
    let mut keyed_body = body.clone();
    keyed_body["idempotency_key"] = json!("forbidden-body-key-000001");
    let mut keyed = request("POST", &path, keyed_body.to_string(), Some(&adjudicator));
    keyed.headers_mut().insert(
        "idempotency-key",
        "valid-header-key-0000001".parse().unwrap(),
    );
    let (status, _, problem) = send(&app, keyed).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{problem}");
    assert_eq!(problem["code"], "malformed-request");
    let mut role = open_body("role-field", "case-replay", "contested");
    role["role"] = json!("identity-adjudicator");
    let (status, _, problem) = send(&app, command_request(&path, role, &adjudicator)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{problem}");
    assert_eq!(problem["code"], "malformed-request");
    // A free-text reason is not a category.
    let mut free_text = open_body("free-text", "case-replay", "contested");
    free_text["reason_class"] = json!("because I said so");
    let (status, _, problem) = send(&app, command_request(&path, free_text, &adjudicator)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(problem["code"], "malformed-request");

    // Exact replay returns the original bytes; a changed body under the same key conflicts.
    let original = open_body("replay-key", "case-replay", "contested");
    let (status, first) =
        send_raw(&app, command_request(&path, original.clone(), &adjudicator)).await;
    assert_eq!(status, StatusCode::OK);
    let (status, replay) =
        send_raw(&app, command_request(&path, original.clone(), &adjudicator)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(replay, first);
    let mut changed = original;
    changed["decision"] = json!("suspected-duplicate");
    let (status, _, problem) = send(&app, command_request(&path, changed, &adjudicator)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(problem["code"], "idempotency-conflict");
}

#[tokio::test]
async fn each_identity_refusal_carries_its_registered_code_without_identifiers() {
    let (app, handle) = app().await;
    let adjudicator = token(&app, ADJUDICATOR_CLIENT, ADJUDICATOR_KEY, ADJUDICATOR_SEED).await;
    let subject = "subject-adjudication-1";

    // identity-subject-unknown: an unknown person, and a consumer membership handle, which
    // names no person on these routes.
    for unknown in ["subject-never-provisioned", handle.as_str()] {
        let (status, _, problem) = send(
            &app,
            request(
                "GET",
                &person(unknown, ""),
                Body::empty(),
                Some(&adjudicator),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{problem}");
        assert_eq!(problem["code"], "identity-subject-unknown");
        let (status, _, problem) = send(
            &app,
            command_request(
                &person(unknown, "/resolution-cases"),
                open_body(&format!("unknown-{}", &unknown[..8]), "case-x", "contested"),
                &adjudicator,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{problem}");
        assert_eq!(problem["code"], "identity-subject-unknown");
        assert!(!problem.to_string().contains(unknown), "{problem}");
    }

    // identity-case-absent: closing a case that is not open.
    let (status, _, problem) = send(
        &app,
        command_request(
            &person(subject, "/resolution-cases/case-none/close"),
            adjudication_body("close-absent", "contest-dismissed"),
            &adjudicator,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");
    assert_eq!(problem["code"], "identity-case-absent");

    // identity-case-already-open: a second case while one is open.
    let (status, _, _) = send(
        &app,
        command_request(
            &person(subject, "/resolution-cases"),
            open_body("open-first", "case-first", "contested"),
            &adjudicator,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, problem) = send(
        &app,
        command_request(
            &person(subject, "/resolution-cases"),
            open_body("open-second", "case-second", "contested"),
            &adjudicator,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");
    assert_eq!(problem["code"], "identity-case-already-open");
    assert!(!problem.to_string().contains(subject), "{problem}");

    // identity-transition-refused: the provisioned person is already canonical. (An open case
    // also blocks it, so close first to isolate the disposition refusal.)
    let (status, _, _) = send(
        &app,
        command_request(
            &person(subject, "/resolution-cases/case-first/close"),
            adjudication_body("close-first", "contest-dismissed"),
            &adjudicator,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, problem) = send(
        &app,
        command_request(
            &person(subject, "/canonicalize"),
            adjudication_body("canonical-again", "duplicate-review-complete"),
            &adjudicator,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
    assert_eq!(problem["code"], "identity-transition-refused");

    // identity-authority-insufficient: management cannot retarget the adjudicator's key.
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let (status, _, problem) = send(
        &app,
        command_request(
            &format!("/api/v1/management/clients/{ADJUDICATOR_CLIENT}/lifecycle"),
            json!({
                "idempotency_key": "rotate-adjudicator",
                "created_at_unix_seconds": now(),
                "expected_client_epoch": 1,
                "expected_key_epoch": 1,
                "expected_grant_epoch": 1,
                "action": {
                    "action": "rotate-key",
                    "key_id": "stolen-key",
                    "verifying_key": base64url(&signing_key(11).verifying_key().to_bytes())
                }
            }),
            &manager,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{problem}");
    assert_eq!(problem["code"], "identity-authority-insufficient");
}

#[test]
fn the_adjudication_routes_are_documented_management_routes_with_the_idempotency_header() {
    let openapi: Value = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/openapi.json"
    ))
    .unwrap();
    let paths = openapi["paths"].as_object().unwrap();
    for path in [
        "/management/identity/persons/{subject}/resolution-cases",
        "/management/identity/persons/{subject}/resolution-cases/{case}/close",
        "/management/identity/persons/{subject}/canonicalize",
    ] {
        let parameters = paths[path]["post"]["parameters"].as_array().unwrap();
        assert!(parameters.contains(&json!({"$ref": "#/components/parameters/IdempotencyKey"})));
        assert_eq!(
            paths[path]["post"]["security"],
            json!([{"workloadBearer": []}])
        );
    }
    assert!(paths["/management/identity/persons/{subject}"]["get"].is_object());
    let registry: Value = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/problem-types.json"
    ))
    .unwrap();
    for (code, status) in [
        ("identity-subject-unknown", 404),
        ("identity-case-already-open", 409),
        ("identity-case-absent", 409),
        ("identity-transition-refused", 422),
        ("identity-authority-insufficient", 403),
    ] {
        assert!(registry["codes"].as_array().unwrap().contains(&json!(code)));
        assert_eq!(
            ratahq_contract::problem::canonical_status(code),
            Some(status)
        );
    }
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

#[tokio::test]
async fn a_consumer_trust_submit_token_is_refused_on_every_adjudication_route() {
    let (app, _) = app().await;
    let consumer = onboarded_consumer_token(&app).await;
    let subject = "subject-adjudication-1";
    for request in [
        request("GET", &person(subject, ""), Body::empty(), Some(&consumer)),
        command_request(
            &person(subject, "/resolution-cases"),
            open_body("consumer-open", "case-c", "contested"),
            &consumer,
        ),
        command_request(
            &person(subject, "/resolution-cases/case-c/close"),
            adjudication_body("consumer-close", "contest-dismissed"),
            &consumer,
        ),
        command_request(
            &person(subject, "/canonicalize"),
            adjudication_body("consumer-canonical", "duplicate-review-complete"),
            &consumer,
        ),
    ] {
        let (status, _, problem) = send(&app, request).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{problem}");
        assert_eq!(problem["code"], "access_token_scope_insufficient");
    }
}

#[tokio::test]
async fn malformed_subject_and_case_path_ids_are_malformed_requests() {
    let (app, _) = app().await;
    let adjudicator = token(&app, ADJUDICATOR_CLIENT, ADJUDICATOR_KEY, ADJUDICATOR_SEED).await;
    for malformed in ["-leading-hyphen", "trailing.", "has%20space"] {
        let (status, _, problem) = send(
            &app,
            request(
                "GET",
                &person(malformed, ""),
                Body::empty(),
                Some(&adjudicator),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{malformed} {problem}");
        assert_eq!(problem["code"], "malformed-request");
        let (status, _, problem) = send(
            &app,
            command_request(
                &person(malformed, "/canonicalize"),
                adjudication_body(
                    &format!("malformed-subject-{}", malformed.len()),
                    "duplicate-review-complete",
                ),
                &adjudicator,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{malformed} {problem}");
        assert_eq!(problem["code"], "malformed-request");
        let (status, _, problem) = send(
            &app,
            command_request(
                &person(
                    "subject-adjudication-1",
                    &format!("/resolution-cases/{malformed}/close"),
                ),
                adjudication_body(
                    &format!("malformed-case-{}", malformed.len()),
                    "contest-dismissed",
                ),
                &adjudicator,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{malformed} {problem}");
        assert_eq!(problem["code"], "malformed-request");
    }
}

#[tokio::test]
async fn a_registration_cannot_squat_the_reserved_adjudicator_client_namespace() {
    let (app, _) = app().await;
    let consumer = onboarded_consumer_token(&app).await;
    let mut filing: Value = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/registration-filing-request.json"
    ))
    .unwrap();
    filing["created_at_unix_seconds"] = json!(now());
    filing["verifying_key"] = json!(base64url(&signing_key(40).verifying_key().to_bytes()));
    for application in ["local-adjudicator", "adjudicator", "http.Adjudicator.app"] {
        filing["application_id"] = json!(application);
        filing["idempotency_key"] = json!(format!("squat-{}", application.len()));
        let (status, _, problem) = send(
            &app,
            command_request("/api/v1/registration-requests", filing.clone(), &consumer),
        )
        .await;
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{application} {problem}"
        );
        assert_eq!(problem["code"], "registration-request-invalid");
        assert!(
            problem["detail"]
                .as_str()
                .unwrap()
                .contains("reserved adjudicator"),
            "{problem}"
        );
    }
    // An ordinary application id still files, so the refusal is the reservation.
    filing["application_id"] = json!("local-ordinary-app");
    filing["idempotency_key"] = json!("squat-ordinary");
    let (status, _, filed) = send(
        &app,
        command_request("/api/v1/registration-requests", filing, &consumer),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{filed}");
}

#[tokio::test]
async fn compromise_is_adjudicator_only_exactly_once_and_recorded_without_the_subject() {
    let (app, _) = app().await;
    let subject = "subject-adjudication-1";
    let path = person(subject, "/compromise");
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let consumer = onboarded_consumer_token(&app).await;
    for refused in [&manager, &consumer] {
        let (status, _, problem) = send(
            &app,
            command_request(
                &path,
                adjudication_body("compromise-refused", "account-takeover-reported"),
                refused,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{problem}");
        assert_eq!(problem["code"], "access_token_scope_insufficient");
    }

    let adjudicator = token(&app, ADJUDICATOR_CLIENT, ADJUDICATOR_KEY, ADJUDICATOR_SEED).await;
    let body = adjudication_body("compromise-one", "account-takeover-reported");
    let (status, first) = send_raw(&app, command_request(&path, body.clone(), &adjudicator)).await;
    assert_eq!(
        status,
        StatusCode::OK,
        "{}",
        String::from_utf8_lossy(&first)
    );
    let result: Value = serde_json::from_slice(&first).unwrap();
    assert_eq!(result["result"]["control"], "compromised");
    assert_eq!(
        result["result"]["reason_class"],
        "account-takeover-reported"
    );
    let (status, replay) = send_raw(&app, command_request(&path, body, &adjudicator)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(replay, first);
    let (status, _, problem) = send(
        &app,
        command_request(
            &path,
            adjudication_body("compromise-one", "credential-leak"),
            &adjudicator,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");
    assert_eq!(problem["code"], "idempotency-conflict");
    let (status, _, problem) = send(
        &app,
        command_request(
            &path,
            adjudication_body("compromise-two", "credential-leak"),
            &adjudicator,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
    assert_eq!(problem["code"], "identity-transition-refused");

    let (status, _, state) = send(
        &app,
        request(
            "GET",
            &person(subject, ""),
            Body::empty(),
            Some(&adjudicator),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(state["control"], "compromised");

    let (status, _, history) = send(
        &app,
        request(
            "GET",
            "/api/v1/management/history?kind=identity-person-compromised",
            Body::empty(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{history}");
    let events = history["events"].as_array().unwrap();
    assert_eq!(events.len(), 1, "{history}");
    assert_eq!(events[0]["actor_client_id"], ADJUDICATOR_CLIENT);
    assert_eq!(
        events[0]["summary"]["reason_class"],
        "account-takeover-reported"
    );
    assert_eq!(
        events[0]["target"]["resource_id"],
        result["result"]["operation_id"]
    );
    assert!(!history.to_string().contains(subject), "{history}");
}

#[test]
fn compromise_and_subject_initiated_recovery_are_documented() {
    let openapi: Value = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/openapi.json"
    ))
    .unwrap();
    let paths = openapi["paths"].as_object().unwrap();
    for path in [
        "/management/identity/persons/{subject}/compromise",
        "/management/identity/persons/{subject}/recovery/complete",
    ] {
        let operation = &paths[path]["post"];
        assert!(
            operation["parameters"]
                .as_array()
                .unwrap()
                .contains(&json!({"$ref": "#/components/parameters/IdempotencyKey"}))
        );
        assert_eq!(operation["security"], json!([{"workloadBearer": []}]));
    }
    assert_eq!(
        paths
            .keys()
            .filter(|path| path.contains("recovery"))
            .map(String::as_str)
            .collect::<BTreeSet<_>>(),
        BTreeSet::from([
            "/management/identity/persons/{subject}/recovery/complete",
            "/subject/recovery-codes",
            "/subject/recovery/attempts",
            "/subject/recovery/contest",
        ])
    );
    assert_eq!(
        paths["/subject/recovery/attempts"]["post"]["security"],
        json!([])
    );
    for path in ["/subject/recovery-codes", "/subject/recovery/contest"] {
        assert_eq!(
            paths[path]["post"]["security"],
            json!([{"subjectSession": []}])
        );
    }
}

/// Recovery starts with the subject's own code ceremony. The adjudicator has no begin route
/// and cannot use the completion route to bypass that prerequisite.
#[tokio::test]
async fn the_adjudicator_cannot_begin_or_complete_recovery_without_the_subject() {
    let (app, _) = app().await;
    let adjudicator = token(&app, ADJUDICATOR_CLIENT, ADJUDICATOR_KEY, ADJUDICATOR_SEED).await;
    let subject = "subject-adjudication-1";
    for (suffix, post_status, get_status) in [
        (
            "/recovery/complete",
            StatusCode::UNPROCESSABLE_ENTITY,
            StatusCode::METHOD_NOT_ALLOWED,
        ),
        (
            "/recovery/begin",
            StatusCode::NOT_FOUND,
            StatusCode::NOT_FOUND,
        ),
    ] {
        let path = person(subject, suffix);
        let (status, _, problem) = send(
            &app,
            command_request(
                &path,
                adjudication_body(&format!("recovery{}", suffix.len()), "recovery-requested"),
                &adjudicator,
            ),
        )
        .await;
        assert_eq!(status, post_status, "POST {path} {problem}");
        if suffix == "/recovery/complete" {
            assert_eq!(problem["code"], "identity-transition-refused");
        }
        let (status, _, problem) = send(
            &app,
            request("GET", &path, Body::empty(), Some(&adjudicator)),
        )
        .await;
        assert_eq!(status, get_status, "GET {path} {problem}");
    }
}

/// Owner decision 1: only the application's own workload issues first-binding invitations.
/// The adjudicator and management credentials are refused before any secret exists.
#[tokio::test]
async fn neither_the_adjudicator_nor_management_can_issue_an_invitation() {
    let (app, handle) = app().await;
    let adjudicator = token(&app, ADJUDICATOR_CLIENT, ADJUDICATOR_KEY, ADJUDICATOR_SEED).await;
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    for (credential, key) in [
        (&adjudicator, "adjudicator-invite"),
        (&manager, "manager-invite"),
    ] {
        let (status, _, problem) = send(
            &app,
            command_request(
                &format!("/api/v1/memberships/{handle}/invitations"),
                json!({"idempotency_key": key, "created_at_unix_seconds": now()}),
                credential,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{problem}");
        assert_eq!(problem["code"], "access_token_scope_insufficient");
        assert!(!problem.to_string().contains("inv1_"), "{problem}");
    }
}
