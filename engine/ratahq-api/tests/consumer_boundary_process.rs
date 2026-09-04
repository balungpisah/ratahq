#![allow(clippy::expect_used, clippy::unwrap_used)]

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Mutex,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use ed25519_dalek::{Signer, SigningKey};
use ratahq_authn::{
    AssuranceCatalog, AssuranceProfile, AssuranceProfileId, FactorClass, ProviderNamespaceId,
    StepUpBoundary,
};
use ratahq_engine::{
    AdmissionPolicySet, AuthorityGroup, AuthorityGroupId, AuthorityPolicy, ControllerId,
    EvidenceEpochId, FirstPartyControlRoster, IssuerId, OperatorPrincipal, PolicyScopeId,
    SubjectId,
};
use ratahq_service::{
    ApplicationActivationDecision, ApprovedConsumerPackage, InitialManagementAuthority,
    ManagementOnboardingCommand,
    client_auth::{
        CLIENT_ASSERTION_TYPE, RegisteredWorkloadClient, RetentionPolicy, WorkloadGrant,
    },
};
use ratahq_tenancy::{
    GenesisDeploymentId, GenesisIdentity, GenesisRegistryPlan,
    domain::{
        ApplicationId, ApplicationLifecycleState, ApprovalReference, AssuranceTierId,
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
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

static JOURNEY_LOCK: Mutex<()> = Mutex::new(());

const PUBLIC_ISSUER: &str = "https://api.ratahq.test";
const PUBLIC_AUDIENCE: &str = "ratahq-consumer-api";

#[derive(Clone)]
struct Names {
    suffix: &'static str,
    operator: String,
    tenant: String,
    management_application: String,
    management_client: String,
    consumer_application: String,
    consumer_client: String,
    second_tenant: String,
    second_consumer_application: String,
    second_consumer_client: String,
}

impl Names {
    fn new(suffix: &'static str) -> Self {
        Self {
            suffix,
            operator: format!("operator-{suffix}"),
            tenant: format!("tenant-{suffix}"),
            management_application: format!("management-{suffix}"),
            management_client: format!("manager-{suffix}"),
            consumer_application: format!("consumer-{suffix}"),
            consumer_client: format!("client-{suffix}"),
            second_tenant: format!("tenant-second-{suffix}"),
            second_consumer_application: format!("consumer-second-{suffix}"),
            second_consumer_client: format!("client-second-{suffix}"),
        }
    }
}

struct Fixture {
    root: PathBuf,
    config: PathBuf,
    database_url: String,
    address: String,
    names: Names,
    now: u64,
    child: Option<Child>,
}

impl Fixture {
    fn start(suffix: &'static str) -> Self {
        let mut fixture = Self::prepare(suffix);
        fixture.launch();
        fixture
    }

    fn prepare(suffix: &'static str) -> Self {
        let database_url = std::env::var("RATAHQ_PROCESS_DATABASE_URL")
            .expect("RATAHQ_PROCESS_DATABASE_URL is required; process evidence never skips");
        let migration_database_url = std::env::var("RATAHQ_PROCESS_MIGRATION_DATABASE_URL").expect(
            "RATAHQ_PROCESS_MIGRATION_DATABASE_URL is required; process evidence never skips",
        );
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let names = Names::new(suffix);
        let root = std::env::temp_dir().join(format!(
            "ratahq-process-{suffix}-{}-{now}",
            std::process::id()
        ));
        fs::create_dir(&root).unwrap();
        let port = free_port();
        let address = format!("127.0.0.1:{port}");
        let config = write_fixture_files(&root, &address, &names, now);

        let migration = Command::new(env!("CARGO_BIN_EXE_ratahq-api"))
            .arg("--migrate-only")
            .env_remove("RATAHQ_CONFIG_PATH")
            .env("RATAHQ_DATABASE_URL", &migration_database_url)
            .stdin(Stdio::null())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()
            .unwrap();
        assert!(migration.success(), "migrate-only process refused");

        Self {
            root,
            config,
            database_url,
            address,
            names,
            now,
            child: None,
        }
    }

    fn launch(&mut self) {
        let child = Command::new(env!("CARGO_BIN_EXE_ratahq-api"))
            .arg("serve")
            .env("RATAHQ_CONFIG_PATH", &self.config)
            .env("RATAHQ_DATABASE_URL", &self.database_url)
            .stdin(Stdio::null())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        self.child = Some(child);
        for _ in 0..200 {
            if let Ok(response) = request(&self.address, "GET", "/readyz", None, None)
                && response.status == 200
            {
                return;
            }
            if let Some(status) = self.child.as_mut().unwrap().try_wait().unwrap() {
                panic!("ratahq-api exited before readiness: {status}");
            }
            thread::sleep(Duration::from_millis(50));
        }
        panic!("ratahq-api did not become ready");
    }

    fn restart_process(&mut self) {
        self.stop();
        self.launch();
    }

    fn stop(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };
        let status = Command::new("kill")
            .arg("-TERM")
            .arg(child.id().to_string())
            .status()
            .unwrap();
        assert!(status.success(), "could not send SIGTERM");
        let status = child.wait().unwrap();
        assert!(
            status.success(),
            "ratahq-api did not shut down cleanly: {status}"
        );
    }

    fn manager_token(&self, jti: &str) -> HttpResponse {
        token_request(
            &self.address,
            &self.names.management_client,
            "management-key",
            11,
            jti,
            self.now,
        )
    }

    fn consumer_token(&self, jti: &str) -> HttpResponse {
        token_request(
            &self.address,
            &self.names.consumer_client,
            "consumer-key",
            12,
            jti,
            self.now,
        )
    }

    fn second_consumer_token(&self, jti: &str) -> HttpResponse {
        token_request(
            &self.address,
            &self.names.second_consumer_client,
            "consumer-second-key",
            13,
            jti,
            self.now,
        )
    }

    fn rotated_consumer_token(&self, jti: &str) -> HttpResponse {
        token_request(
            &self.address,
            &self.names.consumer_client,
            "consumer-rotated-key",
            14,
            jti,
            self.now,
        )
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        if let Some(child) = self.child.as_mut() {
            let _ = Command::new("kill")
                .arg("-TERM")
                .arg(child.id().to_string())
                .status();
            let _ = child.wait();
        }
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[derive(Debug)]
struct HttpResponse {
    status: u16,
    headers: BTreeMap<String, String>,
    body: Vec<u8>,
}

fn request(
    address: &str,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    body: Option<&[u8]>,
) -> std::io::Result<HttpResponse> {
    request_with_idempotency(address, method, path, bearer, None, body)
}

fn request_with_idempotency(
    address: &str,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    idempotency_key: Option<&str>,
    body: Option<&[u8]>,
) -> std::io::Result<HttpResponse> {
    raw_request(
        address,
        method,
        path,
        bearer,
        idempotency_key.into_iter().collect(),
        "application/json",
        body.unwrap_or_default(),
    )
}

fn raw_request(
    address: &str,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    idempotency_keys: Vec<&str>,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<HttpResponse> {
    raw_request_with_expected_epoch(
        address,
        method,
        path,
        RawRequestHeaders {
            bearer,
            idempotency_keys,
            expected_epoch: None,
            content_type,
        },
        body,
    )
}

struct RawRequestHeaders<'a> {
    bearer: Option<&'a str>,
    idempotency_keys: Vec<&'a str>,
    expected_epoch: Option<u64>,
    content_type: &'a str,
}

fn raw_request_with_expected_epoch(
    address: &str,
    method: &str,
    path: &str,
    headers: RawRequestHeaders<'_>,
    body: &[u8],
) -> std::io::Result<HttpResponse> {
    let mut stream = TcpStream::connect(address)?;
    // The parallel replay case intentionally drives twenty authenticated requests through one
    // process. Keep the timeout bounded without making the process boundary depend on host speed.
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Type: {}\r\nContent-Length: {}\r\n",
        headers.content_type,
        body.len()
    )?;
    if let Some(token) = headers.bearer {
        write!(stream, "Authorization: Bearer {token}\r\n")?;
    }
    for key in headers.idempotency_keys {
        write!(stream, "Idempotency-Key: {key}\r\n")?;
    }
    if let Some(epoch) = headers.expected_epoch {
        write!(stream, "Expected-Participation-Epoch: {epoch}\r\n")?;
        write!(
            stream,
            "Owner-Presentation-Grant-Id: owner-grant-process-001\r\n"
        )?;
    }
    stream.write_all(b"\r\n")?;
    stream.write_all(body)?;
    stream.flush()?;
    let mut response = Vec::new();
    stream.read_to_end(&mut response)?;
    let split = response
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .expect("HTTP response has headers");
    let headers = std::str::from_utf8(&response[..split]).unwrap();
    let status = headers
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let headers = headers
        .lines()
        .skip(1)
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.to_ascii_lowercase(), value.trim().to_owned()))
        .collect();
    Ok(HttpResponse {
        status,
        headers,
        body: response[split + 4..].to_vec(),
    })
}

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn token_request(
    address: &str,
    client: &str,
    key_id: &str,
    seed: u8,
    jti: &str,
    now: u64,
) -> HttpResponse {
    let body = json!({
        "client_id": client,
        "client_assertion_type": CLIENT_ASSERTION_TYPE,
        "client_assertion": jwt(client, key_id, seed, jti, now),
    });
    request(
        address,
        "POST",
        "/api/v1/token",
        None,
        Some(&serde_json::to_vec(&body).unwrap()),
    )
    .unwrap()
}

fn access_token(response: &HttpResponse) -> String {
    assert_eq!(response.status, 200, "token response: {:?}", response.body);
    serde_json::from_slice::<Value>(&response.body).unwrap()["access_token"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn public_command_bytes(command: &impl Serialize) -> Vec<u8> {
    let mut value = serde_json::to_value(command).unwrap();
    assert!(
        value
            .as_object_mut()
            .unwrap()
            .remove("idempotency_key")
            .is_some(),
        "service command fixture must carry an internal idempotency key"
    );
    serde_json::to_vec(&value).unwrap()
}

fn idempotency(key: &str) -> String {
    format!("pcv1-{key}-opaque-key")
}

fn onboard(fixture: &Fixture, manager: &str, key: &str) -> HttpResponse {
    let idempotency_key = idempotency(key);
    let command = ManagementOnboardingCommand {
        idempotency_key: idempotency_key.clone(),
        created_at_unix_seconds: fixture.now,
        application_id: fixture.names.consumer_application.clone(),
    };
    request_with_idempotency(
        &fixture.address,
        "POST",
        "/api/v1/management/applications",
        Some(manager),
        Some(&idempotency_key),
        Some(&public_command_bytes(&command)),
    )
    .unwrap()
}

fn onboard_second(fixture: &Fixture, manager: &str, key: &str) -> HttpResponse {
    let idempotency_key = idempotency(key);
    let command = ManagementOnboardingCommand {
        idempotency_key: idempotency_key.clone(),
        created_at_unix_seconds: fixture.now,
        application_id: fixture.names.second_consumer_application.clone(),
    };
    request_with_idempotency(
        &fixture.address,
        "POST",
        "/api/v1/management/applications",
        Some(manager),
        Some(&idempotency_key),
        Some(&public_command_bytes(&command)),
    )
    .unwrap()
}

fn typed_claim(key: &str, variant: u32) -> Value {
    json!({
        "raya_act": "mandate_accounted",
        "rung": "role",
        "intended_use": "living_record",
        "authority": "app",
        "subject": "alice",
        "actor": "alice",
        "recorded_at": "2026-09-01T10:00:00Z",
        "receipt": format!("receipt-{key}"),
        "context_ref": "kegiatan-process",
        "role": "bendahara",
        "period": {"from": "2026-01-01T00:00:00Z", "to": "2026-12-31T23:59:59Z"},
        "evidence": ["raya://laporan/process", "raya://pengesahan/process"],
        "entitlement": "memegang amanah bendahara",
        "vantage": "witnessed",
        "known_gaps": format!("process variant {variant}"),
        "contest_path": "raya://orang/alice/amanah/case/process",
        "sensitivity": "member-visible",
        "observed_at": "2026-09-01T10:00:00Z"
    })
}

fn submit_with_epoch(
    fixture: &Fixture,
    consumer: &str,
    key: &str,
    variant: u32,
    expected_epoch: u64,
) -> HttpResponse {
    let body = serde_json::to_vec(&typed_claim(key, variant)).unwrap();
    let idempotency_key = idempotency(key);
    raw_request_with_expected_epoch(
        &fixture.address,
        "POST",
        "/api/v1/contribution/typed-claims",
        RawRequestHeaders {
            bearer: Some(consumer),
            idempotency_keys: vec![&idempotency_key],
            expected_epoch: Some(expected_epoch),
            content_type: "application/json",
        },
        &body,
    )
    .unwrap()
}

fn submit(fixture: &Fixture, consumer: &str, key: &str, variant: u32) -> HttpResponse {
    submit_with_epoch(fixture, consumer, key, variant, 1)
}

fn lifecycle_event(claim_id: &str, event_id: &str, reason: &str, now: u64) -> Value {
    json!({
        "event": {
            "event_id": event_id,
            "target_claim_id": claim_id,
            "kind": "Dispute",
            "actor": "alice",
            "reason": reason,
            "occurred_at_unix_seconds": now,
            "replacement_claim_id": null
        }
    })
}

fn submit_lifecycle(fixture: &Fixture, consumer: &str, key: &str, body: &Value) -> HttpResponse {
    let idempotency_key = idempotency(key);
    raw_request_with_expected_epoch(
        &fixture.address,
        "POST",
        "/api/v1/contribution/lifecycle-events",
        RawRequestHeaders {
            bearer: Some(consumer),
            idempotency_keys: vec![&idempotency_key],
            expected_epoch: Some(1),
            content_type: "application/json",
        },
        &serde_json::to_vec(body).unwrap(),
    )
    .unwrap()
}

fn manage_client(
    fixture: &Fixture,
    manager: &str,
    key: &str,
    client_id: &str,
    body: &Value,
) -> HttpResponse {
    let idempotency_key = idempotency(key);
    request_with_idempotency(
        &fixture.address,
        "POST",
        &format!("/api/v1/management/clients/{client_id}/lifecycle"),
        Some(manager),
        Some(&idempotency_key),
        Some(&serde_json::to_vec(body).unwrap()),
    )
    .unwrap()
}

fn signing_key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

fn jwt(client: &str, kid: &str, seed: u8, jti: &str, now: u64) -> String {
    let header = format!(r#"{{"alg":"EdDSA","kid":"{kid}","typ":"JWT"}}"#);
    let claims = format!(
        r#"{{"iss":"{client}","sub":"{client}","aud":"{PUBLIC_ISSUER}/api/v1/token","iat":{now},"exp":{},"jti":"{jti}"}}"#,
        now + 120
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

fn quota() -> QuotaProfile {
    QuotaProfile::new(QuotaProfileWire {
        profile: QuotaProfileId::new("quota-consumer-v1").unwrap(),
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

fn tenant_wire(tenant: &str, now: u64) -> TenantRecordWire {
    TenantRecordWire {
        tenant: TenantId::new(tenant).unwrap(),
        kind: TenantKind::Ordinary,
        display: DisplayMetadata::new(DisplayMetadataWire {
            display_name: "Approved tenant".to_owned(),
            description: String::new(),
        })
        .unwrap(),
        accountable_operator: OperatorReference::new("operator-custodian").unwrap(),
        created_at: UnixSeconds(now - 100),
    }
}

fn plan(names: &Names, now: u64) -> GenesisRegistryPlan {
    let credential = CredentialReference::new("credential-management-v1").unwrap();
    let tenant = TenantRecord::new(tenant_wire(&names.tenant, now)).unwrap();
    let application = ApplicationRecord::new(application_wire(
        &names.management_application,
        &names.tenant,
        credential.as_str(),
    ))
    .unwrap();
    GenesisRegistryPlan::new(
        GenesisDeploymentId::new(format!("deployment-{}", names.suffix)).unwrap(),
        GenesisIdentity::new(format!("identity-{}", names.suffix)).unwrap(),
        tenant,
        application,
        credential,
        None,
        UnixSeconds(now + 3_600),
    )
    .unwrap()
}

struct PackageSpec<'a> {
    tenant: &'a str,
    application: &'a str,
    client: &'a str,
    key_id: &'a str,
    key_seed: u8,
    credential: &'a str,
}

fn approved_package(names: &Names, spec: PackageSpec<'_>, now: u64) -> ApprovedConsumerPackage {
    let workload = format!("workload-{}", spec.client);
    ApprovedConsumerPackage {
        tenant_template: tenant_wire(spec.tenant, now),
        application_template: application_wire(spec.application, spec.tenant, spec.credential),
        registration: RegisteredWorkloadClient {
            client_id: spec.client.to_owned(),
            token_endpoint_audience: format!("{PUBLIC_ISSUER}/api/v1/token"),
            key_id: spec.key_id.to_owned(),
            verifying_key: signing_key(spec.key_seed).verifying_key().to_bytes(),
            enabled: true,
            client_epoch: 1,
            key_epoch: 1,
            workload_id: workload.clone(),
            application_id: spec.application.to_owned(),
            tenant_id: spec.tenant.to_owned(),
            environment: "production".to_owned(),
            credential_reference: spec.credential.to_owned(),
        },
        grant: WorkloadGrant {
            client_id: spec.client.to_owned(),
            workload_id: workload,
            application_id: spec.application.to_owned(),
            tenant_id: spec.tenant.to_owned(),
            environment: "production".to_owned(),
            audience: PUBLIC_AUDIENCE.to_owned(),
            purpose: "consumer-trust".to_owned(),
            scopes: vec!["trust-submit".to_owned()],
            mandate_epoch: 1,
            grant_epoch: 1,
            policy_root_epoch: 1,
            expires_at: now + 3_600,
        },
        roster: roster(names),
        admission_policies: admission_policies(names),
        activation: ApplicationActivationDecision {
            approvals: approvals(&format!("consumer-{}", spec.client)),
            reason: TransitionReason::new("reviewed-consumer-onboarding").unwrap(),
            effective_at: now - 2,
        },
        application_registration_at: now - 3,
        application_credential_expires_at: now + 3_600,
    }
}

fn roster(names: &Names) -> FirstPartyControlRoster {
    FirstPartyControlRoster {
        operator_principal: OperatorPrincipal::new(names.operator.clone()).unwrap(),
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

fn admission_policies(names: &Names) -> AdmissionPolicySet {
    let issuer_key = signing_key(31).verifying_key();
    let issuer = IssuerId::new("issuer-control").unwrap();
    let group = AuthorityGroupId::new("authority-one").unwrap();
    AdmissionPolicySet::new(
        ["alice", "bob"]
            .into_iter()
            .map(|subject| {
                let subject = SubjectId::new(subject).unwrap();
                let policy = AuthorityPolicy::new(
                    OperatorPrincipal::new(names.operator.clone()).unwrap(),
                    subject.clone(),
                    EvidenceEpochId::new("evidence-v1").unwrap(),
                    PolicyScopeId::new("policy-v1").unwrap(),
                    BTreeMap::from([(
                        group.clone(),
                        AuthorityGroup {
                            members: BTreeMap::from([(issuer.clone(), hex(issuer_key.as_bytes()))]),
                        },
                    )]),
                    1,
                )
                .unwrap();
                (subject, policy)
            })
            .collect(),
    )
    .unwrap()
}

fn initial_authority(names: &Names, now: u64) -> InitialManagementAuthority {
    InitialManagementAuthority {
        registration: RegisteredWorkloadClient {
            client_id: names.management_client.clone(),
            token_endpoint_audience: format!("{PUBLIC_ISSUER}/api/v1/token"),
            key_id: "management-key".to_owned(),
            verifying_key: signing_key(11).verifying_key().to_bytes(),
            enabled: true,
            client_epoch: 1,
            key_epoch: 1,
            workload_id: format!("management-workload-{}", names.suffix),
            application_id: names.management_application.clone(),
            tenant_id: names.tenant.clone(),
            environment: "production".to_owned(),
            credential_reference: "credential-management-v1".to_owned(),
        },
        grant: WorkloadGrant {
            client_id: names.management_client.clone(),
            workload_id: format!("management-workload-{}", names.suffix),
            application_id: names.management_application.clone(),
            tenant_id: names.tenant.clone(),
            environment: "production".to_owned(),
            audience: PUBLIC_AUDIENCE.to_owned(),
            purpose: "consumer-management".to_owned(),
            scopes: vec!["management-onboard".to_owned()],
            mandate_epoch: 1,
            grant_epoch: 1,
            policy_root_epoch: 1,
            expires_at: now + 3_600,
        },
        approved_packages: vec![
            approved_package(
                names,
                PackageSpec {
                    tenant: &names.tenant,
                    application: &names.consumer_application,
                    client: &names.consumer_client,
                    key_id: "consumer-key",
                    key_seed: 12,
                    credential: "credential-consumer-v1",
                },
                now,
            ),
            approved_package(
                names,
                PackageSpec {
                    tenant: &names.second_tenant,
                    application: &names.second_consumer_application,
                    client: &names.second_consumer_client,
                    key_id: "consumer-second-key",
                    key_seed: 13,
                    credential: "credential-consumer-second-v1",
                },
                now,
            ),
        ],
        management_activation: ApplicationActivationDecision {
            approvals: approvals("management"),
            reason: TransitionReason::new("reviewed-management-activation").unwrap(),
            effective_at: now - 10,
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

fn approvals(prefix: &str) -> RecordedApprovals {
    RecordedApprovals::new([
        ApprovalReference::new(format!("{prefix}-approval-one")).unwrap(),
        ApprovalReference::new(format!("{prefix}-approval-two")).unwrap(),
    ])
    .unwrap()
}

#[derive(Serialize)]
struct BootstrapFile<'a> {
    registration: &'a RegisteredWorkloadClient,
    grant: &'a WorkloadGrant,
    approved_packages: Vec<ApprovedPackageFile<'a>>,
    management_activation: &'a ApplicationActivationDecision,
    retention_policy: &'a RetentionPolicy,
}

#[derive(Serialize)]
struct ApprovedPackageFile<'a> {
    tenant_template: &'a TenantRecordWire,
    application_template: &'a ApplicationRecordWire,
    registration: &'a RegisteredWorkloadClient,
    grant: &'a WorkloadGrant,
    roster: &'a FirstPartyControlRoster,
    admission_policies: &'a AdmissionPolicySet,
    activation: &'a ApplicationActivationDecision,
    application_registration_at: u64,
    application_credential_expires_at: u64,
}

fn write_fixture_files(root: &Path, address: &str, names: &Names, now: u64) -> PathBuf {
    let plan_path = root.join("genesis-plan.json");
    let plan_bytes = serde_json::to_vec(&plan(names, now)).unwrap();
    fs::write(&plan_path, &plan_bytes).unwrap();

    let authority = initial_authority(names, now);
    let approved_packages = authority
        .approved_packages
        .iter()
        .map(|package| ApprovedPackageFile {
            tenant_template: &package.tenant_template,
            application_template: &package.application_template,
            registration: &package.registration,
            grant: &package.grant,
            roster: &package.roster,
            admission_policies: &package.admission_policies,
            activation: &package.activation,
            application_registration_at: package.application_registration_at,
            application_credential_expires_at: package.application_credential_expires_at,
        })
        .collect();
    let bootstrap_path = root.join("management-bootstrap.json");
    let bootstrap_bytes = serde_json::to_vec(&BootstrapFile {
        registration: &authority.registration,
        grant: &authority.grant,
        approved_packages,
        management_activation: &authority.management_activation,
        retention_policy: &authority.retention_policy,
    })
    .unwrap();
    fs::write(&bootstrap_path, &bootstrap_bytes).unwrap();

    let custody_path = root.join("custody.json");
    let custody_bytes = serde_json::to_vec(&json!({
        "identity_snapshot": hex(&[1; 32]),
        "authn_snapshot": hex(&[2; 32]),
        "authz_snapshot": hex(&[3; 32]),
        "session_signing": hex(&[4; 32]),
        "directory_snapshot": hex(&[5; 32]),
        "registry_snapshot": hex(&[6; 32]),
        "session_signing_key_id": "session-key.v1",
        "handle_derivation_key": format!("handle-key-{}", names.suffix),
    }))
    .unwrap();
    fs::write(&custody_path, &custody_bytes).unwrap();

    let profile = AssuranceProfileId::new("assurance.passkey.v1").unwrap();
    let catalog = AssuranceCatalog::new(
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
    .unwrap();
    let config_path = root.join("runtime.json");
    let config = json!({
        "config_version": 1,
        "listen_address": address,
        "public_issuer": PUBLIC_ISSUER,
        "public_audience": PUBLIC_AUDIENCE,
        "operator_id": names.operator,
        "instance_id": format!("instance-{}", names.suffix),
        "custody_bundle": {"path": custody_path, "sha256": sha256(&custody_bytes)},
        "genesis_plan": {
            "path": plan_path,
            "sha256": sha256(&plan_bytes),
            "attempt": format!("attempt-{}", names.suffix)
        },
        "management_bootstrap": {
            "path": bootstrap_path,
            "sha256": sha256(&bootstrap_bytes)
        },
        "max_request_bytes": 1_048_576,
        "shutdown_grace_seconds": 10,
        "assurance_catalog": catalog,
        "max_authentication_fact_age_seconds": 300,
        "provider_routes": [],
    });
    fs::write(&config_path, serde_json::to_vec(&config).unwrap()).unwrap();
    config_path
}

fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn value(response: &HttpResponse) -> Value {
    serde_json::from_slice(&response.body).unwrap_or_else(|error| {
        panic!(
            "non-JSON response (status {}): {error}: {:?}",
            response.status, response.body
        )
    })
}

fn assert_problem(response: &HttpResponse, status: u16, code: &str) {
    assert_eq!(response.status, status, "{}", value(response));
    let problem = value(response);
    assert_eq!(problem["status"], status);
    assert_eq!(problem["code"], code);
    assert_eq!(
        problem
            .as_object()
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
            "request_id".to_owned(),
        ])
    );
}

fn assertion_with(
    client: &str,
    kid: &str,
    seed: u8,
    jti: &str,
    audience: &str,
    issued_at: u64,
    expires_at: u64,
) -> String {
    let header = base64url(format!(r#"{{"alg":"EdDSA","kid":"{kid}","typ":"JWT"}}"#).as_bytes());
    let claims = base64url(format!(
        r#"{{"iss":"{client}","sub":"{client}","aud":"{audience}","iat":{issued_at},"exp":{expires_at},"jti":"{jti}"}}"#
    ).as_bytes());
    let input = format!("{header}.{claims}");
    let signature = signing_key(seed).sign(input.as_bytes());
    format!("{input}.{}", base64url(&signature.to_bytes()))
}

fn exchange(address: &str, client: &str, assertion: &str) -> HttpResponse {
    let body = json!({
        "client_id": client,
        "client_assertion_type": CLIENT_ASSERTION_TYPE,
        "client_assertion": assertion,
    });
    request(
        address,
        "POST",
        "/api/v1/token",
        None,
        Some(&serde_json::to_vec(&body).unwrap()),
    )
    .unwrap()
}

#[test]
fn boundary_routes_fixtures_shapes_headers() {
    let _guard = JOURNEY_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut fixture = Fixture::start("boundary-routes");
    let manager = access_token(&fixture.manager_token("boundary-manager-routes"));

    for (path, bytes, bearer, key) in [
        ("/api/v1/token", include_bytes!("../../../api/production-consumer-v1/fixtures/negative/token-request-unknown-field.json").as_slice(), None, None),
        ("/api/v1/management/applications", include_bytes!("../../../api/production-consumer-v1/fixtures/negative/management-onboarding-request-unknown-field.json").as_slice(), Some(manager.as_str()), Some("FixtureNegativeOnboard1")),
        (&format!("/api/v1/management/clients/{}/lifecycle", fixture.names.consumer_client), include_bytes!("../../../api/production-consumer-v1/fixtures/negative/client-lifecycle-request-padded-key.json").as_slice(), Some(manager.as_str()), Some("FixtureNegativeLifecycle1")),
    ] {
        let response = request_with_idempotency(&fixture.address, "POST", path, bearer, key, Some(bytes)).unwrap();
        assert_problem(&response, 400, "malformed-request");
    }

    let token = fixture.manager_token("boundary-manager-shape");
    assert_eq!(token.status, 200);
    let token_json = value(&token);
    for field in ["access_token", "token_type", "expires_at", "scope"] {
        assert!(token_json.get(field).is_some());
    }

    let onboarding = onboard(&fixture, &manager, "boundary-onboard-shape");
    assert_eq!(onboarding.status, 200, "{}", value(&onboarding));
    let onboarding_json = value(&onboarding);
    for field in [
        "operation_id",
        "client_id",
        "workload_id",
        "application_id",
        "tenant_id",
    ] {
        assert!(
            onboarding_json["result"].get(field).is_some(),
            "missing onboarding {field}"
        );
    }
    let onboarding_id = onboarding_json["result"]["operation_id"].as_str().unwrap();
    let fetched_onboarding = request(
        &fixture.address,
        "GET",
        &format!("/api/v1/management/operations/{onboarding_id}"),
        Some(&manager),
        None,
    )
    .unwrap();
    assert_eq!(fetched_onboarding.body, onboarding.body);

    let consumer = access_token(&fixture.consumer_token("boundary-consumer-shape"));
    let claim = submit(&fixture, &consumer, "boundary-claim-shape", 3);
    assert_eq!(claim.status, 200, "{}", value(&claim));
    let claim_json = value(&claim);
    for field in ["operation_id", "claim_id", "participation_epoch", "state"] {
        assert!(
            claim_json["result"].get(field).is_some(),
            "missing typed-claim {field}"
        );
    }
    let claim_id = claim_json["result"]["claim_id"].as_str().unwrap();
    let event_body = lifecycle_event(
        claim_id,
        "event-boundary-shape",
        "shape exercise",
        fixture.now,
    );
    let event = submit_lifecycle(&fixture, &consumer, "boundary-event-shape", &event_body);
    assert_eq!(event.status, 200, "{}", value(&event));
    for field in [
        "operation_id",
        "event_id",
        "claim_id",
        "participation_epoch",
        "state",
    ] {
        assert!(value(&event)["result"].get(field).is_some());
    }
    let dispute = request(
        &fixture.address,
        "GET",
        &format!("/api/v1/contribution/claims/{claim_id}/dispute-state"),
        Some(&consumer),
        None,
    )
    .unwrap();
    assert_eq!(dispute.status, 200, "{}", value(&dispute));
    assert_eq!(value(&dispute)["state"], "disputed");

    let projection = request(
        &fixture.address,
        "GET",
        "/api/v1/passport/subjects/alice/projection?owner_presentation_grant_id=owner-grant-process-001&purpose=living_record&recipient=kegiatan-process&period_starts_at_unix_seconds=1767225600&period_ends_at_unix_seconds=1798761599",
        Some(&consumer),
        None,
    )
    .unwrap();
    assert_eq!(projection.status, 200, "{}", value(&projection));
    assert_eq!(value(&projection)["subject"], "alice");

    let rotate = json!({
        "created_at_unix_seconds": fixture.now, "expected_client_epoch": 1,
        "expected_key_epoch": 1, "expected_grant_epoch": 1,
        "action": {"action":"rotate-key", "key_id":"consumer-boundary-rotated-key", "verifying_key":base64url(signing_key(14).verifying_key().as_bytes())}
    });
    let lifecycle = manage_client(
        &fixture,
        &manager,
        "boundary-lifecycle-shape",
        &fixture.names.consumer_client,
        &rotate,
    );
    assert_eq!(lifecycle.status, 200, "{}", value(&lifecycle));
    let lifecycle_json = value(&lifecycle);
    for field in [
        "operation_id",
        "client_id",
        "tenant_id",
        "client_epoch",
        "key_epoch",
        "grant_epoch",
        "enabled",
    ] {
        assert!(
            lifecycle_json["result"].get(field).is_some(),
            "missing lifecycle {field}"
        );
    }
    let lifecycle_id = lifecycle_json["result"]["operation_id"].as_str().unwrap();
    let fetched_lifecycle = request(
        &fixture.address,
        "GET",
        &format!("/api/v1/management/client-lifecycle-operations/{lifecycle_id}"),
        Some(&manager),
        None,
    )
    .unwrap();
    assert_eq!(fetched_lifecycle.body, lifecycle.body);

    let boundary = request_with_idempotency(
        &fixture.address, "POST", &format!("/api/v1/management/clients/{}/lifecycle", fixture.names.consumer_client),
        Some(&manager), Some("FixtureBoundaryLifecycle1"),
        Some(include_bytes!("../../../api/production-consumer-v1/fixtures/boundary/client-lifecycle-request-disable.json")),
    ).unwrap();
    assert_problem(&boundary, 409, "client-lifecycle-stale");

    for response in [
        &token,
        &onboarding,
        &fetched_onboarding,
        &claim,
        &event,
        &dispute,
        &projection,
        &lifecycle,
        &fetched_lifecycle,
        &boundary,
    ] {
        assert_eq!(
            response.headers.get("cache-control").map(String::as_str),
            Some("no-store")
        );
        assert_eq!(
            response
                .headers
                .get("x-content-type-options")
                .map(String::as_str),
            Some("nosniff")
        );
        assert_eq!(
            response
                .headers
                .get("content-security-policy")
                .map(String::as_str),
            Some("default-src 'none'; frame-ancestors 'none'")
        );
        assert_eq!(
            response.headers.get("referrer-policy").map(String::as_str),
            Some("no-referrer")
        );
        assert!(response.headers.contains_key("x-request-id"));
    }
    fixture.stop();
}

#[test]
fn boundary_idempotency_and_parallel_replay() {
    let _guard = JOURNEY_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut fixture = Fixture::start("boundary-idempotency");
    let manager = access_token(&fixture.manager_token("boundary-manager-idem"));
    let body = json!({"created_at_unix_seconds":fixture.now,"application_id":fixture.names.consumer_application});
    let bytes = serde_json::to_vec(&body).unwrap();

    let missing = request(
        &fixture.address,
        "POST",
        "/api/v1/management/applications",
        Some(&manager),
        Some(&bytes),
    )
    .unwrap();
    assert_problem(&missing, 400, "malformed-request");
    let mut body_key = body.clone();
    body_key["idempotency_key"] = json!("BodyKeyMustBeRejected___1");
    let body_only = request(
        &fixture.address,
        "POST",
        "/api/v1/management/applications",
        Some(&manager),
        Some(&serde_json::to_vec(&body_key).unwrap()),
    )
    .unwrap();
    assert_problem(&body_only, 400, "malformed-request");
    let both = request_with_idempotency(
        &fixture.address,
        "POST",
        "/api/v1/management/applications",
        Some(&manager),
        Some("HeaderAndBodyKey______1"),
        Some(&serde_json::to_vec(&body_key).unwrap()),
    )
    .unwrap();
    assert_problem(&both, 400, "malformed-request");
    for (key, status) in [("a".repeat(21), 400), ("a".repeat(22), 200)] {
        let response = request_with_idempotency(
            &fixture.address,
            "POST",
            "/api/v1/management/applications",
            Some(&manager),
            Some(&key),
            Some(&bytes),
        )
        .unwrap();
        assert_eq!(response.status, status, "{}", value(&response));
    }

    // The 22-byte success onboarded the first application; use distinct valid applications for remaining probes.
    let second_body = serde_json::to_vec(&json!({"created_at_unix_seconds":fixture.now,"application_id":fixture.names.second_consumer_application})).unwrap();
    let valid_128 = request_with_idempotency(
        &fixture.address,
        "POST",
        "/api/v1/management/applications",
        Some(&manager),
        Some(&"b".repeat(128)),
        Some(&second_body),
    )
    .unwrap();
    assert_eq!(valid_128.status, 200, "{}", value(&valid_128));
    for key in ["c".repeat(129), "not+url/safe___________1".to_owned()] {
        let response = request_with_idempotency(
            &fixture.address,
            "POST",
            "/api/v1/management/applications",
            Some(&manager),
            Some(&key),
            Some(&second_body),
        )
        .unwrap();
        assert_problem(&response, 400, "malformed-request");
    }
    let duplicate = raw_request(
        &fixture.address,
        "POST",
        "/api/v1/management/applications",
        Some(&manager),
        vec!["DuplicateHeaderKey____1", "DuplicateHeaderKey____2"],
        "application/json",
        &second_body,
    )
    .unwrap();
    assert_problem(&duplicate, 400, "malformed-request");

    let consumer = access_token(&fixture.consumer_token("boundary-consumer-idem"));
    let first = submit(&fixture, &consumer, "same-request-idem", 3);
    let same = submit(&fixture, &consumer, "same-request-idem", 3);
    assert_eq!(first.body, same.body);
    let changed = submit(&fixture, &consumer, "same-request-idem", 4);
    assert_problem(&changed, 409, "idempotency-conflict");
    fixture.restart_process();
    let after_restart = submit(&fixture, &consumer, "same-request-idem", 3);
    assert_eq!(first.body, after_restart.body);
    let claim_id = value(&first)["result"]["claim_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let fetched = request(
        &fixture.address,
        "GET",
        &format!("/api/v1/contribution/claims/{claim_id}/dispute-state"),
        Some(&consumer),
        None,
    )
    .unwrap();
    assert_eq!(fetched.status, 200, "{}", value(&fetched));
    assert_eq!(value(&fetched)["claim_id"], claim_id);

    let parallel_key = idempotency("parallel-twenty");
    let parallel_body = serde_json::to_vec(&typed_claim("parallel-twenty", 3)).unwrap();
    let responses = thread::scope(|scope| {
        (0..20)
            .map(|_| {
                scope.spawn(|| {
                    raw_request_with_expected_epoch(
                        &fixture.address,
                        "POST",
                        "/api/v1/contribution/typed-claims",
                        RawRequestHeaders {
                            bearer: Some(&consumer),
                            idempotency_keys: vec![&parallel_key],
                            expected_epoch: Some(1),
                            content_type: "application/json",
                        },
                        &parallel_body,
                    )
                    .unwrap()
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|task| task.join().unwrap())
            .collect::<Vec<_>>()
    });
    assert!(responses.iter().all(|response| response.status == 200));
    assert_eq!(
        responses
            .iter()
            .map(|response| value(response)["result"]["operation_id"]
                .as_str()
                .unwrap()
                .to_owned())
            .collect::<BTreeSet<_>>()
            .len(),
        1
    );
    fixture.stop();
}

#[test]
fn boundary_auth_tenants_and_gets() {
    let _guard = JOURNEY_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut fixture = Fixture::start("boundary-auth-get");
    let token_url = format!("{PUBLIC_ISSUER}/api/v1/token");
    for assertion in [
        assertion_with(
            &fixture.names.management_client,
            "management-key",
            11,
            "expired-auth",
            &token_url,
            fixture.now - 300,
            fixture.now - 1,
        ),
        assertion_with(
            &fixture.names.management_client,
            "management-key",
            11,
            "wrong-audience",
            "https://wrong.invalid/token",
            fixture.now,
            fixture.now + 60,
        ),
        assertion_with(
            &fixture.names.management_client,
            "management-key",
            99,
            "wrong-signing-key",
            &token_url,
            fixture.now,
            fixture.now + 60,
        ),
        assertion_with(
            &fixture.names.management_client,
            "different-key",
            11,
            "wrong-key-id",
            &token_url,
            fixture.now,
            fixture.now + 60,
        ),
    ] {
        assert_problem(
            &exchange(
                &fixture.address,
                &fixture.names.management_client,
                &assertion,
            ),
            401,
            "invalid-client",
        );
    }
    let no_token = request(
        &fixture.address,
        "GET",
        "/api/v1/contribution/claims/receipt-auth-missing/dispute-state",
        None,
        None,
    )
    .unwrap();
    assert_problem(&no_token, 401, "invalid-token");

    let manager = access_token(&fixture.manager_token("boundary-manager-auth"));
    assert_eq!(
        onboard(&fixture, &manager, "auth-first-onboard").status,
        200
    );
    assert_eq!(
        onboard_second(&fixture, &manager, "auth-second-onboard").status,
        200
    );
    let consumer = access_token(&fixture.consumer_token("boundary-consumer-old-token"));
    let second = access_token(&fixture.second_consumer_token("boundary-second-token"));
    let first_operation = submit(&fixture, &consumer, "auth-first-operation", 3);
    let second_operation = submit(&fixture, &second, "auth-second-operation", 3);
    let first_shared_key = submit(&fixture, &consumer, "different-client-shared-key", 3);
    let second_shared_key = submit(&fixture, &second, "different-client-shared-key", 3);
    assert_eq!(first_shared_key.status, 200, "{}", value(&first_shared_key));
    assert_eq!(
        second_shared_key.status,
        200,
        "{}",
        value(&second_shared_key)
    );
    assert_ne!(
        value(&first_shared_key)["result"]["operation_id"],
        value(&second_shared_key)["result"]["operation_id"]
    );
    let first_id = value(&first_operation)["result"]["claim_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let first_operation_id = value(&first_operation)["result"]["operation_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let second_id = value(&second_operation)["result"]["claim_id"]
        .as_str()
        .unwrap()
        .to_owned();
    for (token, id) in [(&consumer, &second_id), (&second, &first_id)] {
        assert_problem(
            &request(
                &fixture.address,
                "GET",
                &format!("/api/v1/contribution/claims/{id}/dispute-state"),
                Some(token),
                None,
            )
            .unwrap(),
            404,
            "claim-not-found",
        );
    }
    assert_problem(
        &request(
            &fixture.address,
            "GET",
            "/api/v1/contribution/claims/not-present/dispute-state",
            Some(&consumer),
            None,
        )
        .unwrap(),
        404,
        "claim-not-found",
    );
    assert_problem(
        &request(
            &fixture.address,
            "GET",
            &format!("/api/v1/management/operations/{first_operation_id}"),
            Some(&manager),
            None,
        )
        .unwrap(),
        404,
        "operation-not-found",
    );

    let cross_tenant_lifecycle = json!({
        "created_at_unix_seconds": fixture.now,
        "expected_client_epoch": 1,
        "expected_key_epoch": 1,
        "expected_grant_epoch": 1,
        "action": {"action": "disable-authority"}
    });
    assert_problem(
        &manage_client(
            &fixture,
            &manager,
            "cross-tenant-lifecycle",
            &fixture.names.second_consumer_client,
            &cross_tenant_lifecycle,
        ),
        404,
        "operation-not-found",
    );

    let rotate = json!({"created_at_unix_seconds":fixture.now,"expected_client_epoch":1,"expected_key_epoch":1,"expected_grant_epoch":1,"action":{"action":"rotate-key","key_id":"consumer-rotated-key","verifying_key":base64url(signing_key(14).verifying_key().as_bytes())}});
    assert_eq!(
        manage_client(
            &fixture,
            &manager,
            "auth-rotate",
            &fixture.names.consumer_client,
            &rotate
        )
        .status,
        200
    );
    assert_problem(
        &fixture.consumer_token("old-key-after-rotation-boundary"),
        401,
        "invalid-client",
    );
    assert_problem(
        &submit(&fixture, &consumer, "old-token-after-rotation-boundary", 3),
        409,
        "workload_authority_stale",
    );
    let rotated = access_token(&fixture.rotated_consumer_token("rotated-token-boundary"));
    let disable = json!({"created_at_unix_seconds":fixture.now,"expected_client_epoch":1,"expected_key_epoch":2,"expected_grant_epoch":1,"action":{"action":"disable-authority"}});
    let disabled = manage_client(
        &fixture,
        &manager,
        "auth-disable",
        &fixture.names.consumer_client,
        &disable,
    );
    assert_eq!(disabled.status, 200, "{}", value(&disabled));
    assert_problem(
        &submit(&fixture, &rotated, "reused-after-disablement", 3),
        403,
        "workload_authority_revoked",
    );
    assert_problem(
        &fixture.rotated_consumer_token("assertion-after-disablement"),
        401,
        "invalid-client",
    );
    fixture.stop();
}

#[test]
fn boundary_parser_size_and_redaction() {
    let _guard = JOURNEY_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut fixture = Fixture::start("boundary-parser");
    let secret = "never-reflect-boundary-secret";
    for (body, content_type, status, code) in [
        (vec![0xff], "application/json", 400, "malformed-request"),
        (Vec::new(), "application/json", 400, "malformed-request"),
        (b"[]".to_vec(), "application/json", 400, "malformed-request"),
        (b"{}".to_vec(), "text/plain", 415, "unsupported-media-type"),
        (
            br#"{"client_id":"x","client_id":"y"}"#.to_vec(),
            "application/json",
            400,
            "malformed-request",
        ),
        (
            br#"{"unknown":true}"#.to_vec(),
            "application/json",
            400,
            "malformed-request",
        ),
    ] {
        assert_problem(
            &raw_request(
                &fixture.address,
                "POST",
                "/api/v1/token",
                None,
                vec![],
                content_type,
                &body,
            )
            .unwrap(),
            status,
            code,
        );
    }
    let deep = format!("{}0{}", "[".repeat(256), "]".repeat(256));
    assert_problem(
        &raw_request(
            &fixture.address,
            "POST",
            "/api/v1/token",
            None,
            vec![],
            "application/json",
            deep.as_bytes(),
        )
        .unwrap(),
        400,
        "malformed-request",
    );
    let long = serde_json::to_vec(&json!({"client_id":"a".repeat(129),"client_assertion_type":CLIENT_ASSERTION_TYPE,"client_assertion":"x"})).unwrap();
    assert_problem(
        &raw_request(
            &fixture.address,
            "POST",
            "/api/v1/token",
            None,
            vec![],
            "application/json",
            &long,
        )
        .unwrap(),
        400,
        "malformed-request",
    );

    let manager = access_token(&fixture.manager_token("boundary-manager-size"));
    for (size, status) in [(1_048_576, 400), (1_048_577, 413)] {
        let response = raw_request(
            &fixture.address,
            "POST",
            "/api/v1/management/applications",
            Some(&manager),
            vec!["BodySizeBoundaryKey___1"],
            "application/json",
            &vec![b' '; size],
        )
        .unwrap();
        assert_eq!(response.status, status, "size {size}: {}", value(&response));
    }
    let secret_body = format!(
        r#"{{"client_id":"unknown","client_assertion_type":"{CLIENT_ASSERTION_TYPE}","client_assertion":"{secret}"}}"#
    );
    let redacted = raw_request(
        &fixture.address,
        "POST",
        "/api/v1/token",
        Some(secret),
        vec![],
        "application/json",
        secret_body.as_bytes(),
    )
    .unwrap();
    assert_eq!(redacted.status, 401);
    let response_body = String::from_utf8_lossy(&redacted.body);
    let config_path = fixture.config.to_string_lossy();
    let key_material = hex(&signing_key(11).to_bytes());
    for protected in [
        secret,
        fixture.database_url.as_str(),
        config_path.as_ref(),
        key_material.as_str(),
    ] {
        assert!(!response_body.contains(protected));
        assert!(
            !redacted
                .headers
                .values()
                .any(|header| header.contains(protected))
        );
    }
    assert!(
        !redacted
            .headers
            .values()
            .any(|header| header.contains(secret))
    );
    fixture.stop();
}

#[test]
fn boundary_valid_json_media_type_parameters_are_accepted() {
    let _guard = JOURNEY_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut fixture = Fixture::start("boundary-json-media-type");
    let assertion = jwt(
        &fixture.names.management_client,
        "management-key",
        11,
        "boundary-json-charset",
        fixture.now,
    );
    let body = serde_json::to_vec(&json!({
        "client_id": fixture.names.management_client,
        "client_assertion_type": CLIENT_ASSERTION_TYPE,
        "client_assertion": assertion,
    }))
    .unwrap();
    let response = raw_request(
        &fixture.address,
        "POST",
        "/api/v1/token",
        None,
        vec![],
        "application/json; charset=utf-8",
        &body,
    )
    .unwrap();
    assert_eq!(
        response.status,
        200,
        "a valid application/json media type with a charset parameter was refused: {}",
        value(&response)
    );
    fixture.stop();
}
