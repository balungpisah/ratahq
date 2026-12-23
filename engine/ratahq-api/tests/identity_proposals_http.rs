//! HTTP tests for the Phase C dual-control merge and split routes; harness from the Phase A
//! identity adjudication tests, with two adjudicators.
//! Phase A doc kept for context: HTTP tests for the Phase A identity adjudication routes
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
use ratahq_consumer_client::Credential;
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
use ratahq_shell::{
    app::{ShellState, build_router},
    config::{DemoRoutes, ShellConfig},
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
const CONSOLE_SECRET: &str = "console-http-operator-secret";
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
            history_cursor_secret: [104; 32],
            state_binding: [105; 32],
            evidence: ratahq_service::EvidenceCustodyMaterial::default(),
            authority_integrity: Some([0xa1; 32]),
            provider_client_secrets: Vec::new(),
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

#[tokio::test]
async fn two_adjudicators_merge_and_split_over_http_without_subject_ids_in_history() {
    let (app, _) = app().await;
    let (first, second) = tokens(&app).await;
    open_duplicate_case(&app, &first).await;
    let id = file_merge(&app, &first, "merge-file").await;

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
    assert_eq!(view["payload"]["kind"], "merge");
    assert_eq!(view["proposer_client_id"], ADJUDICATOR_CLIENT);
    // The merge route does not serve it as a split, and vice versa.
    let (status, _, problem) = send(
        &app,
        request(
            "GET",
            &format!("{IDENTITY}/split-proposals/{id}"),
            Body::empty(),
            Some(&second),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{problem}");
    assert_eq!(problem["code"], "identity-proposal-unknown");

    let (status, _, approved) = send(
        &app,
        command_request(
            &format!("{IDENTITY}/merge-proposals/{id}/approve"),
            decision("merge-approve"),
            &second,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    assert_eq!(approved["result"]["proposal"]["state"], "approved");
    assert_eq!(
        approved["result"]["proposal"]["decided_by_client_id"],
        SECOND_ADJUDICATOR
    );
    let memberships = approved["result"]["merge_record"]["memberships"]
        .as_array()
        .unwrap()
        .clone();
    assert!(!memberships.is_empty());

    let assignments: serde_json::Map<String, Value> = memberships
        .iter()
        .map(|merged| {
            let origin = merged["origin_subject"].as_str().unwrap();
            let assignment = if origin == "subject-adjudication-1" {
                json!({"assignment": "remains-with", "subject": origin})
            } else {
                json!({"assignment": "assign-to", "subject": origin})
            };
            (
                merged["origin_membership"].as_str().unwrap().to_owned(),
                assignment,
            )
        })
        .collect();
    let file_split = async |label: &str| {
        let (status, _, split) = send(
            &app,
            command_request(
                &format!("{IDENTITY}/split-proposals"),
                json!({
                    "idempotency_key": label,
                    "created_at_unix_seconds": now(),
                    "case": "case-7s1",
                    "merge_case": "case-7m1",
                    "assignments": assignments,
                    "reason_class": "erroneous-merge"
                }),
                &second,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{split}");
        split["result"]["proposal"]["proposal_id"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    // Its proposer may withdraw a split and the other adjudicator may refuse one.
    for (action, state, actor) in [
        ("withdraw", "withdrawn", &second),
        ("refuse", "refused", &first),
    ] {
        let path = format!(
            "{IDENTITY}/split-proposals/{}",
            file_split(&format!("split-to-{action}")).await
        );
        let (status, _, closed) = send(
            &app,
            command_request(
                &format!("{path}/{action}"),
                decision(&format!("split-{action}")),
                actor,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{closed}");
        assert_eq!(closed["result"]["proposal"]["state"], state);
        let (status, _, view) =
            send(&app, request("GET", &path, Body::empty(), Some(&first))).await;
        assert_eq!(status, StatusCode::OK, "{view}");
        assert_eq!(view["state"], state);
        assert_eq!(view["payload"]["kind"], "split");
    }
    let split_id = file_split("split-file").await;
    let (status, _, applied) = send(
        &app,
        command_request(
            &format!("{IDENTITY}/split-proposals/{split_id}/approve"),
            decision("split-approve"),
            &first,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{applied}");
    assert_eq!(applied["result"]["proposal"]["state"], "approved");
    assert_eq!(applied["result"]["merge_record"], Value::Null);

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
    let events = history["events"].as_array().unwrap();
    assert_eq!(events.len(), 2, "{history}");
    let merge_event = events
        .iter()
        .find(|event| event["target"]["resource_id"] == json!(id))
        .unwrap();
    assert_eq!(merge_event["actor_client_id"], SECOND_ADJUDICATOR);
    assert_eq!(merge_event["target"]["secondary_id"], "case-7m1");
    assert_eq!(
        merge_event["summary"]["reason_class"],
        "second-review-concurs"
    );
    assert_eq!(
        merge_event["summary"]["proposer_client_id"],
        ADJUDICATOR_CLIENT
    );
    assert_eq!(
        merge_event["summary"]["proposer_reason_class"],
        "same-human-evidence"
    );
    let text = history.to_string();
    assert!(
        !text.contains("subject-adjudication-1") && !text.contains("subject-duplicate-1"),
        "{text}"
    );
}

#[tokio::test]
async fn proposal_refusals_carry_their_registered_codes() {
    let (app, _) = app().await;
    let (first, second) = tokens(&app).await;
    open_duplicate_case(&app, &first).await;
    let id = file_merge(&app, &first, "refusal-file").await;
    let path = |action: &str| format!("{IDENTITY}/merge-proposals/{id}/{action}");

    for (action, actor, label, status, code) in [
        (
            "approve",
            &first,
            "self-approve",
            StatusCode::FORBIDDEN,
            "identity-proposal-self-approval",
        ),
        (
            "refuse",
            &first,
            "self-refuse",
            StatusCode::FORBIDDEN,
            "identity-proposal-self-approval",
        ),
        (
            "withdraw",
            &second,
            "other-withdraw",
            StatusCode::FORBIDDEN,
            "identity-authority-insufficient",
        ),
    ] {
        let (got, _, problem) =
            send(&app, command_request(&path(action), decision(label), actor)).await;
        assert_eq!(got, status, "{action} {problem}");
        assert_eq!(problem["code"], code);
    }
    // Unknown and malformed proposal ids.
    let (status, _, problem) = send(
        &app,
        command_request(
            &format!("{IDENTITY}/merge-proposals/{}/approve", "0".repeat(64)),
            decision("unknown"),
            &second,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{problem}");
    assert_eq!(problem["code"], "identity-proposal-unknown");
    let (status, _, problem) = send(
        &app,
        request(
            "GET",
            &format!("{IDENTITY}/merge-proposals/not-hex"),
            Body::empty(),
            Some(&second),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{problem}");
    assert_eq!(problem["code"], "malformed-request");
    // A second open proposal for the same case.
    let (status, _, problem) = send(
        &app,
        command_request(
            &format!("{IDENTITY}/merge-proposals"),
            merge_body("same-case"),
            &second,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");
    assert_eq!(problem["code"], "identity-case-already-open");
    // A case id embedding a subject id is malformed; an unknown subject is unknown.
    let mut embedded = merge_body("embedded");
    embedded["case"] = json!("x-subject-duplicate-1");
    let (status, _, problem) = send(
        &app,
        command_request(&format!("{IDENTITY}/merge-proposals"), embedded, &second),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{problem}");
    let mut stranger = merge_body("stranger");
    stranger["duplicate"] = json!("subject-never-provisioned");
    stranger["case"] = json!("case-7x9");
    let (status, _, problem) = send(
        &app,
        command_request(&format!("{IDENTITY}/merge-proposals"), stranger, &second),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{problem}");
    assert_eq!(problem["code"], "identity-subject-unknown");

    // Withdrawn, then closed.
    let (status, _, _) = send(
        &app,
        command_request(&path("withdraw"), decision("withdraw"), &first),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _, problem) = send(
        &app,
        command_request(&path("approve"), decision("late-approve"), &second),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");
    assert_eq!(problem["code"], "identity-proposal-closed");

    // Replay and conflict on the decision.
    let refused = file_merge(&app, &first, "refuse-file").await;
    let refuse_path = format!("{IDENTITY}/merge-proposals/{refused}/refuse");
    let refuse_body = decision("refuse-one");
    let (status, original) = send_raw(
        &app,
        command_request(&refuse_path, refuse_body.clone(), &second),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, replay) =
        send_raw(&app, command_request(&refuse_path, refuse_body, &second)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(replay, original);
    let (status, _, problem) = send(
        &app,
        command_request(
            &refuse_path,
            adjudication_body("refuse-one", "other-reason"),
            &second,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");
    assert_eq!(problem["code"], "idempotency-conflict");
}

#[tokio::test]
async fn management_and_consumer_tokens_are_refused_on_every_proposal_route() {
    let (app, _) = app().await;
    let (first, _) = tokens(&app).await;
    open_duplicate_case(&app, &first).await;
    let id = file_merge(&app, &first, "token-file").await;
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let consumer = onboarded_consumer_token(&app).await;
    for refused in [&manager, &consumer] {
        let mut requests = vec![
            request(
                "GET",
                &format!("{IDENTITY}/merge-proposals/{id}"),
                Body::empty(),
                Some(refused),
            ),
            request(
                "GET",
                &format!("{IDENTITY}/split-proposals/{id}"),
                Body::empty(),
                Some(refused),
            ),
            command_request(
                &format!("{IDENTITY}/merge-proposals"),
                merge_body("token-merge"),
                refused,
            ),
            command_request(
                &format!("{IDENTITY}/split-proposals"),
                json!({
                    "idempotency_key": "token-split",
                    "created_at_unix_seconds": now(),
                    "case": "case-7s9",
                    "merge_case": "case-7m1",
                    "assignments": {"mem-000000000001": {"assignment": "ambiguous"}},
                    "reason_class": "erroneous-merge"
                }),
                refused,
            ),
        ];
        for kind in ["merge", "split"] {
            for action in ["approve", "withdraw", "refuse"] {
                requests.push(command_request(
                    &format!("{IDENTITY}/{kind}-proposals/{id}/{action}"),
                    decision(&format!("token-{kind}-{action}")),
                    refused,
                ));
            }
        }
        for request in requests {
            let (status, _, problem) = send(&app, request).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{problem}");
            assert_eq!(problem["code"], "access_token_scope_insufficient");
        }
    }
}

#[test]
fn the_proposal_routes_and_codes_are_documented() {
    let openapi: Value = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/openapi.json"
    ))
    .unwrap();
    let paths = openapi["paths"].as_object().unwrap();
    for kind in ["merge", "split"] {
        assert!(paths[&format!("/management/identity/{kind}-proposals")]["post"].is_object());
        assert!(
            paths[&format!("/management/identity/{kind}-proposals/{{proposal_id}}")]["get"]
                .is_object()
        );
        for action in ["approve", "withdraw", "refuse"] {
            let operation = &paths
                [&format!("/management/identity/{kind}-proposals/{{proposal_id}}/{action}")]["post"];
            assert!(
                operation["parameters"]
                    .as_array()
                    .unwrap()
                    .contains(&json!({"$ref": "#/components/parameters/IdempotencyKey"}))
            );
        }
    }
    for (code, status) in [
        ("identity-proposal-unknown", 404),
        ("identity-proposal-self-approval", 403),
        ("identity-proposal-expired", 409),
        ("identity-proposal-closed", 409),
        ("identity-proposal-capacity-exhausted", 429),
        ("identity-proposal-digest-mismatch", 409),
    ] {
        assert_eq!(
            ratahq_contract::problem::canonical_status(code),
            Some(status),
            "{code}"
        );
    }
}

#[tokio::test]
async fn approval_can_bind_to_the_reviewed_payload_digest() {
    let (app, _) = app().await;
    let (first, second) = tokens(&app).await;
    open_duplicate_case(&app, &first).await;
    let id = file_merge(&app, &first, "digest-file").await;
    let (_, _, view) = send(
        &app,
        request(
            "GET",
            &format!("{IDENTITY}/merge-proposals/{id}"),
            Body::empty(),
            Some(&second),
        ),
    )
    .await;
    let digest = view["payload_digest"].as_str().unwrap().to_owned();
    let approve = format!("{IDENTITY}/merge-proposals/{id}/approve");
    let mut wrong = decision("digest-wrong");
    wrong["expected_payload_digest"] = json!(format!("sha256:{}", "0".repeat(64)));
    let (status, _, problem) = send(&app, command_request(&approve, wrong, &second)).await;
    assert_eq!(status, StatusCode::CONFLICT, "{problem}");
    assert_eq!(problem["code"], "identity-proposal-digest-mismatch");
    let mut malformed = decision("digest-malformed");
    malformed["expected_payload_digest"] = json!("not-a-digest");
    let (status, _, problem) = send(&app, command_request(&approve, malformed, &second)).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{problem}");
    let mut right = decision("digest-right");
    right["expected_payload_digest"] = json!(digest);
    let (status, _, approved) = send(&app, command_request(&approve, right, &second)).await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    assert_eq!(approved["result"]["proposal"]["state"], "approved");
}

/// The operator console in front of this router, as the given adjudicator.
async fn console(app: &Router, client: &str, key_id: &str, seed: u8) -> Router {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let served = app.clone();
    tokio::spawn(async move { axum::serve(listener, served).await.unwrap() });
    let credential = |client: &str, key_id: &str, seed: u8| -> Credential {
        serde_json::from_value(json!({
            "client_id": client,
            "key_id": key_id,
            "seed": base64url(&signing_key(seed).to_bytes()),
        }))
        .unwrap()
    };
    let config = ShellConfig::builder(
        &origin,
        TOKEN_AUDIENCE,
        credential(MANAGEMENT_CLIENT, "management-http-key", 11),
    )
    .management(&origin, CONSOLE_SECRET.as_bytes().to_vec())
    .demo_routes(DemoRoutes::Disabled)
    .adjudicator(credential(client, key_id, seed))
    .build()
    .unwrap();
    build_router(ShellState::new(config).unwrap())
}

/// The console page keeps one key and one timestamp for one decision, so pressing again after an
/// answer was lost gets the first answer, not a conflict.
#[tokio::test]
async fn a_console_decision_replays_after_a_lost_answer() {
    let (app, _) = app().await;
    let (first, _) = tokens(&app).await;
    open_duplicate_case(&app, &first).await;
    let id = file_merge(&app, &first, "console-file").await;
    let console = console(&app, SECOND_ADJUDICATOR, SECOND_KEY, SECOND_SEED).await;
    let decision = json!({
        "created_at_unix_seconds": now(),
        "idempotency_key": "console-decision-0000001",
        "reason_class": "second-review-concurs",
    });
    let press = || {
        request(
            "POST",
            &format!("/operator/identity/merge-proposals/{id}/approve"),
            decision.to_string(),
            Some(CONSOLE_SECRET),
        )
    };
    let (status, _, approved) = send(&console, press()).await;
    assert_eq!(status, StatusCode::OK, "{approved}");
    assert_eq!(approved["result"]["proposal"]["state"], "approved");
    // The next press comes in a later second.
    let pressed_at = now();
    while now() == pressed_at {
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    let (status, _, replayed) = send(&console, press()).await;
    assert_eq!(status, StatusCode::OK, "{replayed}");
    assert_eq!(replayed, approved);
}
