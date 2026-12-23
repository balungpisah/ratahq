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
    ClientLifecycleRequest, ManagementOnboardingRequest, RegistrationDecisionRequest,
    RegistrationFilingRequest,
};
use ratahq_engine::{
    AdmissionPolicySet, AuthorityGroup, AuthorityGroupId, AuthorityPolicy, ControllerId,
    EvidenceEpochId, FirstPartyControlRoster, IssuerId, OperatorPrincipal, PolicyScopeId,
    SubjectId,
};
use ratahq_identity::HandleDerivationKey;
use ratahq_service::{
    ApplicationActivationDecision, ApprovedConsumerPackage, IdentityMembershipProvisioning,
    InitialManagementAuthority, LocalGenesisApproval, PersistedService, ServiceConfig,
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

/// The subject coordinates HTTP requests may carry are membership handles derived at
/// provisioning time, not the canonical person ids. `provisioned_subject` provisions the
/// canonical subject in the consumer application on first use and returns its handle; the
/// same person id is reused across test fixtures so the once-locked handle is stable.
async fn provisioned_subject(service: &mut PersistedService<InMemoryStore>) -> String {
    service
        .commit(|service| {
            service.provision_identity_membership(IdentityMembershipProvisioning {
                application: "application-http-consumer".to_owned(),
                tenant: TENANT.to_owned(),
                subject: "subject-standalone-1".to_owned(),
                participation_epoch: "epoch-http-standalone".to_owned(),
                account_user: "user-subject-standalone-1".to_owned(),
            })
        })
        .await
        .unwrap()
        .handle
}

async fn app() -> Router {
    consumer_router(
        ConsumerAppState::new(initialized_service().await, "https://api.ratahq.test").unwrap(),
    )
}

/// The standalone-grant read needs its subject to be an admitted membership handle before
/// the router is assembled; the returned handle is the only subject text the requests may
/// carry.
async fn app_with_subject() -> (Router, String) {
    let mut service = initialized_service().await;
    let subject = provisioned_subject(&mut service).await;
    (
        consumer_router(ConsumerAppState::new(service, "https://api.ratahq.test").unwrap()),
        subject,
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

async fn onboard_workload(app: &Router) -> (String, String) {
    let manager = token(app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let (status, _, body) = send(
        app,
        command_request(
            "/api/v1/management/applications",
            json!({
                "idempotency_key": "membership-onboarding",
                "created_at_unix_seconds": now(),
                "application_id": "application-http-consumer",
            }),
            &manager,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let workload = token(app, "client-http-consumer", "consumer-http-key", 12).await;
    (workload, manager)
}

#[tokio::test]
async fn membership_enrolment_replays_exactly_and_is_idempotent_on_the_account() {
    let app = app().await;
    let (workload, _) = onboard_workload(&app).await;
    let enrol = |key: &str, account: &str| {
        command_request(
            "/api/v1/memberships",
            json!({"idempotency_key": key, "account_ref": account}),
            &workload,
        )
    };
    let (status, _, first) = send(&app, enrol("enrol-account-one", "account-one")).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    let handle = first["result"]["membership_handle"].as_str().unwrap();
    assert_eq!(
        first,
        json!({"result": {"membership_handle": handle, "state": "unclaimed", "created": true}})
    );
    let parsed: ratahq_identity::MembershipHandle = serde_json::from_value(json!(handle)).unwrap();
    assert_eq!(parsed.as_str(), handle);

    let (status, _, replay) = send(&app, enrol("enrol-account-one", "account-one")).await;
    assert_eq!(status, StatusCode::OK, "{replay}");
    assert_eq!(replay, first);
    let (status, _, existing) = send(&app, enrol("enrol-account-again", "account-one")).await;
    assert_eq!(status, StatusCode::OK, "{existing}");
    assert_eq!(
        existing,
        json!({"result": {"membership_handle": handle, "state": "unclaimed", "created": false}})
    );
    let (status, _, conflict) = send(&app, enrol("enrol-account-one", "another-account")).await;
    assert_eq!(status, StatusCode::CONFLICT, "{conflict}");
    assert_eq!(conflict["code"], "idempotency-conflict");

    let (status, _, membership) = send(
        &app,
        request(
            "GET",
            &format!("/api/v1/memberships/{handle}"),
            Body::empty(),
            Some(&workload),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{membership}");
    assert_eq!(
        membership,
        json!({"result": {"membership_handle": handle, "state": "unclaimed", "lifecycle": "active"}})
    );
}

#[tokio::test]
async fn membership_enrolment_refuses_authority_fields_and_malformed_headers_and_accounts() {
    let app = app().await;
    let (workload, _) = onboard_workload(&app).await;
    for field in [
        "tenant",
        "application",
        "subject",
        "state",
        "idempotency_key",
    ] {
        let mut body = json!({"account_ref": "bounded-account"});
        body[field] = json!("caller-cannot-select-this");
        let mut command = request(
            "POST",
            "/api/v1/memberships",
            body.to_string(),
            Some(&workload),
        );
        command.headers_mut().insert(
            "idempotency-key",
            "membership_shape_key_001".parse().unwrap(),
        );
        let (status, _, problem) = send(&app, command).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{field}: {problem}");
        assert_eq!(problem["code"], "malformed-request");
    }
    for account in [
        "".to_owned(),
        "a".repeat(129),
        "bad/account".to_owned(),
        "é".to_owned(),
    ] {
        let (status, _, problem) = send(
            &app,
            command_request(
                "/api/v1/memberships",
                json!({"idempotency_key": "enrol-bad-account", "account_ref": account}),
                &workload,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{account}: {problem}");
        assert_eq!(problem["code"], "malformed-request");
    }
    let body = json!({"account_ref": "header-account"}).to_string();
    for keys in [
        vec![],
        vec!["short"],
        vec!["membership_header_key01", "membership_header_key02"],
    ] {
        let mut command = request("POST", "/api/v1/memberships", body.clone(), Some(&workload));
        for key in keys {
            command
                .headers_mut()
                .append("idempotency-key", key.parse().unwrap());
        }
        let (status, _, problem) = send(&app, command).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{problem}");
        assert_eq!(problem["code"], "malformed-request");
    }
    let (status, _, accepted) = send(
        &app,
        command_request(
            "/api/v1/memberships",
            json!({"idempotency_key": "enrol-exact-bound", "account_ref": "a".repeat(128)}),
            &workload,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{accepted}");
}

#[tokio::test]
async fn membership_reads_refuse_foreign_unknown_and_platform_handles_identically() {
    let mut service = initialized_service().await;
    let foreign = service
        .commit(|owner| {
            owner.provision_identity_membership(IdentityMembershipProvisioning {
                application: "foreign-http-application".to_owned(),
                tenant: TENANT.to_owned(),
                subject: "foreign-http-subject".to_owned(),
                participation_epoch: "foreign-http-epoch".to_owned(),
                account_user: "foreign-http-account".to_owned(),
            })
        })
        .await
        .unwrap()
        .handle;
    let app = consumer_router(ConsumerAppState::new(service, "https://api.ratahq.test").unwrap());
    let (workload, manager) = onboard_workload(&app).await;
    let (status, _, platform) = send(
        &app,
        request(
            "GET",
            "/api/v1/evidence/platform-handle",
            Body::empty(),
            Some(&workload),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{platform}");
    let platform = platform["result"]["platform_handle"].as_str().unwrap();
    let mut refused = None;
    for handle in [
        foreign.as_str(),
        "00000000000000000000000000000000",
        platform,
    ] {
        let (status, _, mut problem) = send(
            &app,
            request(
                "GET",
                &format!("/api/v1/memberships/{handle}"),
                Body::empty(),
                Some(&workload),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
        assert_eq!(problem["code"], "membership-not-admitted");
        assert!(problem["request_id"].as_str().unwrap().starts_with("rqh-"));
        problem.as_object_mut().unwrap().remove("request_id");
        if let Some(first) = &refused {
            assert_eq!(&problem, first);
        } else {
            refused = Some(problem);
        }
    }
    for method in ["POST", "GET"] {
        let path = if method == "POST" {
            "/api/v1/memberships"
        } else {
            "/api/v1/memberships/00000000000000000000000000000000"
        };
        let mut command = request(
            method,
            path,
            json!({"account_ref": "scope-account"}).to_string(),
            Some(&manager),
        );
        if method == "POST" {
            command.headers_mut().insert(
                "idempotency-key",
                "membership_scope_key_01".parse().unwrap(),
            );
        }
        let (status, _, problem) = send(&app, command).await;
        assert_eq!(status, StatusCode::FORBIDDEN, "{problem}");
        assert_eq!(problem["code"], "access_token_scope_insufficient");
    }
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
async fn applicant_status_routes_use_the_public_proof_domain() {
    let app = app().await;
    let verifying_key = signing_key(21).verifying_key().to_bytes();
    let challenge_body = json!({
        "application_id": "application-not-filed",
        "key_id": "key-not-filed",
        "verifying_key": base64url(&verifying_key),
    });
    let (status, _, challenge) = send(
        &app,
        request(
            "POST",
            "/api/v1/registration-status/challenge",
            challenge_body.to_string(),
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{challenge}");
    assert!(
        challenge["challenge_id"]
            .as_str()
            .unwrap()
            .starts_with("ch_")
    );
    assert_eq!(challenge["proof_type"], "ratahq-registration-status+jwt");
    assert_eq!(challenge["proof_audience"], "ratahq-registration-status");
    assert_eq!(challenge["nonce"].as_str().unwrap().len(), 43);

    let (status, _, problem) = send(
        &app,
        request(
            "POST",
            "/api/v1/registration-status",
            json!({
                "challenge_id": challenge["challenge_id"].clone(),
                "proof": "a.b.c",
            })
            .to_string(),
            None,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{problem}");
    assert_eq!(problem["code"], "registration-status-invalid");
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

/// Every JSON route reads its body through one extractor and one size limit, so each can answer
/// 413 and 415, and the contract says so.
#[tokio::test]
async fn every_request_body_declares_its_size_and_media_type_refusals() {
    let app = app().await;
    for (content_type, body, expected) in [
        (
            "text/plain",
            b"{}".to_vec(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
        ),
        (
            "application/json",
            vec![b' '; 2 * 1024 * 1024],
            StatusCode::PAYLOAD_TOO_LARGE,
        ),
    ] {
        let request = Request::builder()
            .method("POST")
            .uri("/api/v1/registration-status")
            .header(header::CONTENT_TYPE, content_type)
            .body(Body::from(body))
            .unwrap();
        let (status, _, problem) = send(&app, request).await;
        assert_eq!(status, expected, "{problem}");
    }

    let openapi: Value = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/openapi.json"
    ))
    .unwrap();
    let mut undeclared = Vec::new();
    for (path, methods) in openapi["paths"].as_object().unwrap() {
        for (method, operation) in methods.as_object().unwrap() {
            for status in ["413", "415"] {
                if operation.get("requestBody").is_some()
                    && operation["responses"].get(status).is_none()
                {
                    undeclared.push(format!("{method} {path} {status}"));
                }
            }
        }
    }
    assert!(undeclared.is_empty(), "{undeclared:?}");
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
    for path in [
        "/management/applications",
        "/contribution/typed-claims",
        "/contribution/lifecycle-events",
        "/registration-requests",
        "/evidence/records",
        "/evidence/transitions",
    ] {
        assert_eq!(
            paths[path]["post"]["parameters"][0]["$ref"],
            "#/components/parameters/IdempotencyKey"
        );
    }
    evidence_fixtures_match_the_wire_adapters();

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

    let filing: RegistrationFilingRequest = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/registration-filing-request.json"
    ))
    .unwrap();
    assert_eq!(
        filing.clone().into_command("golden-key".to_owned()).key_id,
        "key-applicant-v1"
    );
    let encoded = serde_json::to_value(&filing).unwrap();
    assert_eq!(encoded["verifying_key"].as_str().unwrap().len(), 43);
    assert_eq!(encoded["subjects"].as_array().unwrap().len(), 2);

    let decision: RegistrationDecisionRequest = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/registration-decision-request.json"
    ))
    .unwrap();
    assert!(decision.reason.is_some());
}

/// The evidence fixtures are produced outside Rust from the documented canonical-bytes rule.
/// Each positive one must decode into the route's request type, re-serialize to exactly the
/// signed bytes, and verify under the illustrative client key; each wire-level negative one must
/// not decode. Receipt fixtures must be what the route's response types encode.
fn evidence_fixtures_match_the_wire_adapters() {
    use ratahq_service::{
        DeliveryOutcome, EvidenceRecordReceipt, EvidenceRecordRef, EvidenceRecordRequest,
        EvidenceTransitionReceipt, EvidenceTransitionRequest, LifecycleStatus,
        SubmittedEvidenceRecord,
    };
    use sha2::{Digest, Sha256};

    let key = signing_key(12).verifying_key();
    let digest = |bytes: &[u8]| format!("sha256:{:x}", Sha256::digest(bytes));
    let verify = |content: Vec<u8>, content_digest: &str, signature_sha256: &str, hex: &str| {
        assert_eq!(digest(&content), content_digest, "canonical content bytes");
        let signature: Vec<u8> = (0..hex.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).unwrap())
            .collect();
        assert_eq!(digest(&signature), signature_sha256);
        key.verify_strict(
            &content,
            &ed25519_dalek::Signature::from_slice(&signature).unwrap(),
        )
        .unwrap();
    };
    let records = [
        include_str!(
            "../../../api/production-consumer-v1/fixtures/positive/evidence-record-request.json"
        ),
        include_str!(
            "../../../api/production-consumer-v1/fixtures/positive/evidence-record-request-event.json"
        ),
        include_str!(
            "../../../api/production-consumer-v1/fixtures/positive/evidence-record-request-outcome.json"
        ),
        include_str!(
            "../../../api/production-consumer-v1/fixtures/positive/evidence-record-request-resolution.json"
        ),
        include_str!(
            "../../../api/production-consumer-v1/fixtures/positive/evidence-record-request-boundary-action.json"
        ),
        include_str!(
            "../../../api/production-consumer-v1/fixtures/positive/evidence-record-request-safety-report.json"
        ),
        include_str!(
            "../../../api/production-consumer-v1/fixtures/positive/evidence-record-request-portable-claim.json"
        ),
        include_str!(
            "../../../api/production-consumer-v1/fixtures/boundary/evidence-record-request-four-contexts.json"
        ),
        include_str!(
            "../../../api/production-consumer-v1/fixtures/positive/evidence-record-request-text-and-contexts.json"
        ),
    ];
    let mut kinds = BTreeSet::new();
    for fixture in records {
        let request: EvidenceRecordRequest = serde_json::from_str(fixture).unwrap();
        macro_rules! check {
            ($kind:literal, $wire:expr) => {{
                kinds.insert($kind);
                verify(
                    serde_json::to_vec(&$wire.content).unwrap(),
                    &$wire.content_digest,
                    &$wire.signature_sha256,
                    &request.signature_hex,
                );
            }};
        }
        match &request.record {
            SubmittedEvidenceRecord::Event { wire } => check!("event", wire),
            SubmittedEvidenceRecord::Assessment { wire } => check!("assessment", wire),
            SubmittedEvidenceRecord::Outcome { wire } => check!("outcome", wire),
            SubmittedEvidenceRecord::Resolution { wire } => check!("resolution", wire),
            SubmittedEvidenceRecord::BoundaryAction { wire } => check!("boundary-action", wire),
            SubmittedEvidenceRecord::SafetyReport { wire } => check!("safety-report", wire),
            SubmittedEvidenceRecord::PortableClaim { wire } => check!("portable-claim", wire),
        }
    }
    assert_eq!(kinds.len(), 7, "{kinds:?}");
    for fixture in [
        include_str!(
            "../../../api/production-consumer-v1/fixtures/positive/evidence-transition-request.json"
        ),
        include_str!(
            "../../../api/production-consumer-v1/fixtures/positive/evidence-transition-request-correction.json"
        ),
        include_str!(
            "../../../api/production-consumer-v1/fixtures/positive/evidence-transition-request-text.json"
        ),
    ] {
        let request: EvidenceTransitionRequest = serde_json::from_str(fixture).unwrap();
        let wire = &request.transition;
        verify(
            serde_json::to_vec(&wire.content).unwrap(),
            &wire.content_digest,
            &wire.signature_sha256,
            &request.signature_hex,
        );
    }
    for fixture in [
        include_str!(
            "../../../api/production-consumer-v1/fixtures/negative/evidence-record-request-unknown-field.json"
        ),
        include_str!(
            "../../../api/production-consumer-v1/fixtures/negative/evidence-record-request-provenance-source-application.json"
        ),
        include_str!(
            "../../../api/production-consumer-v1/fixtures/negative/evidence-record-request-reference-custodian.json"
        ),
        include_str!(
            "../../../api/production-consumer-v1/fixtures/negative/evidence-record-request-unknown-kind.json"
        ),
    ] {
        assert!(
            serde_json::from_str::<EvidenceRecordRequest>(fixture).is_err(),
            "{fixture}"
        );
    }
    for fixture in [
        include_str!(
            "../../../api/production-consumer-v1/fixtures/negative/evidence-transition-request-reinstate-kind.json"
        ),
        include_str!(
            "../../../api/production-consumer-v1/fixtures/negative/evidence-transition-request-target-extra-field.json"
        ),
        include_str!(
            "../../../api/production-consumer-v1/fixtures/negative/evidence-transition-request-body-idempotency-key.json"
        ),
    ] {
        assert!(
            serde_json::from_str::<EvidenceTransitionRequest>(fixture).is_err(),
            "{fixture}"
        );
    }
    // A channel other than `consumer-declaration` decodes but is refused by the route as
    // malformed, as the schema refuses it.
    let declared: EvidenceRecordRequest = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/fixtures/negative/evidence-record-request-direct-observation.json"
    ))
    .unwrap();
    assert_ne!(
        declared.provenance.channel,
        ratahq_service::ProvenanceChannel::ConsumerDeclaration
    );
    // Five contexts decode as a set but are refused at admission, as the schema refuses them.
    let five: EvidenceRecordRequest = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/fixtures/negative/evidence-record-request-five-contexts.json"
    ))
    .unwrap();
    let SubmittedEvidenceRecord::Assessment { wire } = five.record else {
        panic!("five-context fixture is an assessment");
    };
    let at = wire.content.envelope.occurred_at;
    assert!(matches!(
        ratahq_service::Assessment::admit(wire, at),
        Err(ratahq_service::EvidenceContractError::ExcessiveCollection { .. })
    ));

    let record_response: Value = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/evidence-record-response.json"
    ))
    .unwrap();
    let result = &record_response["result"];
    let encoded = serde_json::to_value(ratahq_api::dto::EvidenceRecordResponse {
        result: EvidenceRecordReceipt {
            record: serde_json::from_value::<EvidenceRecordRef>(result["record"].clone()).unwrap(),
            content_digest: result["content_digest"].as_str().unwrap().to_owned(),
            outcome: DeliveryOutcome::Accepted,
            ingested_at_unix_seconds: result["ingested_at_unix_seconds"].as_u64().unwrap(),
        },
    })
    .unwrap();
    assert_eq!(encoded, record_response);
    let transition_response: Value = serde_json::from_str(include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/evidence-transition-response.json"
    ))
    .unwrap();
    let result = &transition_response["result"];
    let encoded = serde_json::to_value(ratahq_api::dto::EvidenceTransitionResponse {
        result: EvidenceTransitionReceipt {
            transition_id: serde_json::from_value(result["transition_id"].clone()).unwrap(),
            record: serde_json::from_value::<EvidenceRecordRef>(result["record"].clone()).unwrap(),
            content_digest: result["content_digest"].as_str().unwrap().to_owned(),
            outcome: DeliveryOutcome::Accepted,
            lifecycle_status: LifecycleStatus::Withdrawn,
            ingested_at_unix_seconds: result["ingested_at_unix_seconds"].as_u64().unwrap(),
        },
    })
    .unwrap();
    assert_eq!(encoded, transition_response);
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
fn problem_vocabulary_keeps_private_client_reasons_opaque() {
    use ratahq_contract::problem::canonical_status;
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
            canonical_status(reason.code()).is_some(),
            "unregistered {}",
            reason.code()
        );
    }
    for private in [
        ClientAuthError::UnknownClient,
        ClientAuthError::ClientDisabled,
        ClientAuthError::InvalidToken,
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
            canonical_status(private.code()).is_none(),
            "private code leaked: {}",
            private.code()
        );
    }
    for collapsed in ["invalid-client", "invalid-token", "operation-not-found"] {
        assert!(canonical_status(collapsed).is_some());
    }
}

#[tokio::test]
async fn registration_queue_end_to_end_over_http() {
    let app = app().await;
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let onboard = command_request(
        "/api/v1/management/applications",
        json!({
            "idempotency_key": "http-onboard-consumer",
            "created_at_unix_seconds": now(),
            "application_id": "application-http-consumer",
        }),
        &manager,
    );
    let (status, _, body) = send(&app, onboard).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let workload = token(&app, "client-http-consumer", "consumer-http-key", 12).await;

    let applicant_key = signing_key(51).verifying_key().to_bytes();
    let filed = command_request(
        "/api/v1/registration-requests",
        json!({
            "idempotency_key": "http-file-one",
            "created_at_unix_seconds": now(),
            "application_id": "application-http-applicant",
            "key_id": "applicant-http-key",
            "verifying_key": base64url(&applicant_key),
            "contact": "applicant@example.test",
            "subjects": ["http-carol"],
        }),
        &workload,
    );
    let (status, _, body) = send(&app, filed).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["result"]["status"], "pending");
    let request_id = body["result"]["request_id"].as_str().unwrap().to_owned();

    // A submission-scoped workload files but cannot read or decide the queue.
    let (status, _, body) = send(
        &app,
        request(
            "GET",
            "/api/v1/management/registration-requests",
            Body::empty(),
            Some(&workload),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    assert_eq!(body["code"], "access_token_scope_insufficient");

    let (status, _, body) = send(
        &app,
        request(
            "GET",
            "/api/v1/management/registration-requests?status=bogus",
            Body::empty(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    let (status, _, body) = send(
        &app,
        request(
            "GET",
            "/api/v1/management/registration-requests?status=pending",
            Body::empty(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["requests"].as_array().unwrap().len(), 1);

    let (status, _, body) = send(
        &app,
        request(
            "GET",
            &format!("/api/v1/management/registration-requests/{request_id}"),
            Body::empty(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["application_id"], "application-http-applicant");

    let approved = command_request(
        &format!("/api/v1/management/registration-requests/{request_id}/approve"),
        json!({
            "idempotency_key": "http-approve-one",
            "created_at_unix_seconds": now(),
        }),
        &manager,
    );
    let (status, _, body) = send(&app, approved).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["result"]["decision"], "approved");
    assert_eq!(
        body["result"]["client_id"],
        "client-application-http-applicant"
    );

    // The approved credential exchanges a token over HTTP.
    let applicant = token(
        &app,
        "client-application-http-applicant",
        "applicant-http-key",
        51,
    )
    .await;
    assert!(!applicant.is_empty());
}

#[tokio::test]
async fn registration_refusal_and_conflicts_over_http() {
    let app = app().await;
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let onboard = command_request(
        "/api/v1/management/applications",
        json!({
            "idempotency_key": "http-onboard-consumer-two",
            "created_at_unix_seconds": now(),
            "application_id": "application-http-consumer",
        }),
        &manager,
    );
    let (status, _, body) = send(&app, onboard).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let workload = token(&app, "client-http-consumer", "consumer-http-key", 12).await;

    let applicant_key = signing_key(52).verifying_key().to_bytes();
    let filing = || {
        json!({
            "created_at_unix_seconds": now(),
            "application_id": "application-http-refused",
            "key_id": "refused-http-key",
            "verifying_key": base64url(&applicant_key),
            "contact": "refused@example.test",
            "subjects": ["http-dave"],
        })
    };
    let mut first = filing();
    first["idempotency_key"] = json!("http-file-refuse-one");
    let (status, _, body) = send(
        &app,
        command_request("/api/v1/registration-requests", first, &workload),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let request_id = body["result"]["request_id"].as_str().unwrap().to_owned();

    let mut second = filing();
    second["idempotency_key"] = json!("http-file-refuse-two");
    let (status, _, body) = send(
        &app,
        command_request("/api/v1/registration-requests", second, &workload),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "registration-request-pending");

    let refused = command_request(
        &format!("/api/v1/management/registration-requests/{request_id}/refuse"),
        json!({
            "idempotency_key": "http-refuse-one",
            "created_at_unix_seconds": now(),
            "reason": "duplicate of an existing customer",
        }),
        &manager,
    );
    let (status, _, body) = send(&app, refused).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["result"]["decision"], "refused");

    let late_approve = command_request(
        &format!("/api/v1/management/registration-requests/{request_id}/approve"),
        json!({
            "idempotency_key": "http-late-approve",
            "created_at_unix_seconds": now(),
        }),
        &manager,
    );
    let (status, _, body) = send(&app, late_approve).await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert_eq!(body["code"], "registration-decision-conflict");

    let (status, _, body) = send(
        &app,
        request(
            "GET",
            "/api/v1/management/registration-requests/request-unknown-identifier",
            Body::empty(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["code"], "registration-request-not-found");
}

#[tokio::test]
async fn standalone_grant_roster_and_management_dispute_state_over_http() {
    let (app, subject) = app_with_subject().await;
    let manager = token(&app, MANAGEMENT_CLIENT, "management-http-key", 11).await;
    let onboard = command_request(
        "/api/v1/management/applications",
        json!({
            "idempotency_key": "http-onboard-grant-roster",
            "created_at_unix_seconds": now(),
            "application_id": "application-http-consumer",
        }),
        &manager,
    );
    let (status, _, body) = send(&app, onboard).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let workload = token(&app, "client-http-consumer", "consumer-http-key", 12).await;

    // 1. Inspect application roster via management endpoint
    let (status, _, roster_body) = send(
        &app,
        request(
            "GET",
            "/api/v1/management/applications/application-http-consumer/roster",
            Body::empty(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{roster_body}");
    assert_eq!(roster_body["application_id"], "application-http-consumer");
    assert!(roster_body["roster"]["entries"].is_object());

    // 2. Register standalone owner presentation grant and project before any claim is filed
    let grant_id = "standalone-grant-000001";
    let mut grant_req = request(
        "POST",
        "/api/v1/passport/grants",
        json!({
            "subject": &subject,
            "purpose": "living_record",
            "recipient": "room-standalone-1",
            "period_starts_at_unix_seconds": 100,
            "period_ends_at_unix_seconds": 200,
            "expected_consent_revision": 0,
        })
        .to_string(),
        Some(&workload),
    );
    grant_req.headers_mut().insert(
        "idempotency-key",
        "grant-register-idempotency-01".parse().unwrap(),
    );
    grant_req
        .headers_mut()
        .insert("owner-presentation-grant-id", grant_id.parse().unwrap());
    let (status, _, grant_body) = send(&app, grant_req).await;
    assert_eq!(status, StatusCode::OK, "{grant_body}");
    assert_eq!(
        grant_body["result"]["owner_presentation_grant_id"],
        grant_id
    );

    let (status, _, proj_body) = send(
        &app,
        request(
            "GET",
            &format!(
                "/api/v1/passport/subjects/{subject}/projection?owner_presentation_grant_id={grant_id}&purpose=living_record&recipient=room-standalone-1&period_starts_at_unix_seconds=100&period_ends_at_unix_seconds=200"
            ),
            Body::empty(),
            Some(&workload),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{proj_body}");
    assert_eq!(proj_body["signals"], json!([]));
    assert_eq!(proj_body["coverage_states"], json!(["not-observed"]));

    // 3. Each later change answers with the consent revision the next one must offer.
    for (revision, action, terms) in [
        (
            1,
            "narrow",
            json!({"period_starts_at_unix_seconds": 120, "period_ends_at_unix_seconds": 180}),
        ),
        (
            2,
            "supersede",
            json!({
                "purpose": "living_record",
                "recipient": "room-standalone-2",
                "period_starts_at_unix_seconds": 100,
                "period_ends_at_unix_seconds": 200,
            }),
        ),
        (3, "withdraw", json!({})),
    ] {
        let mut change = terms;
        change["subject"] = json!(&subject);
        change["expected_consent_revision"] = json!(revision);
        change["idempotency_key"] = json!(format!("grant-{action}"));
        let (status, _, changed) = send(
            &app,
            command_request(
                &format!("/api/v1/passport/grants/{grant_id}/{action}"),
                change,
                &workload,
            ),
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{action} {changed}");
        assert_eq!(changed["result"]["consent_revision"], revision + 1);
    }

    // 4. The operator's client inventory names the onboarded workload.
    let (status, _, inventory) = send(
        &app,
        request(
            "GET",
            "/api/v1/management/clients",
            Body::empty(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{inventory}");
    assert!(
        inventory["clients"]
            .as_array()
            .unwrap()
            .iter()
            .any(|client| client["client_id"] == "client-http-consumer"),
        "{inventory}"
    );
}
