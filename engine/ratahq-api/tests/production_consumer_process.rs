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
use ratahq_store::Store;
use ratahq_store_postgres::PostgresStore;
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

/// Generates rehearsal-only material from the same typed constructors used by the process
/// tests. An external destination is optional; otherwise the test allocates and removes a private
/// temporary directory. No deployment credential is a source.
#[test]
fn generate_synthetic_version_compatibility_fixture() {
    let external = std::env::var_os("RATAHQ_SYNTHETIC_FIXTURE_DIR").map(PathBuf::from);
    let root = external.clone().unwrap_or_else(|| {
        std::env::temp_dir().join(format!(
            "ratahq-synthetic-fixture-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    });
    if external.is_none() {
        fs::create_dir(&root).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        }
    }
    assert!(root.is_dir(), "fixture destination is not a directory");
    assert_eq!(fs::read_dir(&root).unwrap().count(), 0);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let config_path = write_fixture_files(&root, "0.0.0.0:8791", &Names::new("compat"), now);
    let mut config: Value = serde_json::from_slice(&fs::read(&config_path).unwrap()).unwrap();
    config["custody_bundle"]["path"] = json!("/run/secrets/ratahq/custody.json");
    config["genesis_plan"]["path"] = json!("/run/config/ratahq/genesis-plan.json");
    config["management_bootstrap"]["path"] = json!("/run/secrets/ratahq/management-bootstrap.json");
    fs::write(config_path, serde_json::to_vec(&config).unwrap()).unwrap();

    let files: BTreeSet<_> = fs::read_dir(&root)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(
        files,
        [
            "custody.json".to_owned(),
            "genesis-plan.json".to_owned(),
            "management-bootstrap.json".to_owned(),
            "runtime.json".to_owned(),
        ]
        .into_iter()
        .collect()
    );
    for file in &files {
        let bytes = fs::read(root.join(file)).unwrap();
        let _: Value = serde_json::from_slice(&bytes).unwrap();
        assert!(!bytes.is_empty());
    }
    if external.is_none() {
        fs::remove_dir_all(&root).unwrap();
    }
}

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
    migration_database_url: String,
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
            migration_database_url,
            address,
            names,
            now,
            child: None,
        }
    }

    fn start_with_startup_refusals(suffix: &'static str) -> Self {
        let mut fixture = Self::prepare(suffix);
        fixture.assert_invalid_issuer_refuses_without_state();
        fixture.assert_overprivileged_runtime_refuses_without_state();
        fixture.launch();
        fixture
    }

    fn assert_invalid_issuer_refuses_without_state(&self) {
        let original = fs::read(&self.config).unwrap();
        for invalid in [
            "https://api.ratahq.test/path",
            "https://api.ratahq.test?query=1",
            "https://api.ratahq.test#fragment",
        ] {
            let mut config: Value = serde_json::from_slice(&original).unwrap();
            config["public_issuer"] = Value::String(invalid.to_owned());
            fs::write(&self.config, serde_json::to_vec(&config).unwrap()).unwrap();
            let output = self.run_candidate(&self.database_url);
            assert!(
                !output.status.success(),
                "invalid issuer was accepted: {invalid}"
            );
            let stderr = String::from_utf8(output.stderr).unwrap();
            assert!(stderr.contains("public_issuer is invalid"), "{stderr}");
            assert!(!stderr.contains(&self.database_url));
            self.assert_durable_state_absent();
        }
        fs::write(&self.config, original).unwrap();
    }

    fn assert_overprivileged_runtime_refuses_without_state(&self) {
        let output = self.run_candidate(&self.migration_database_url);
        assert!(
            !output.status.success(),
            "migration owner was accepted as the runtime role"
        );
        let stderr = String::from_utf8(output.stderr).unwrap();
        assert!(
            stderr.contains("runtime database readiness verification failed"),
            "{stderr}"
        );
        assert!(!stderr.contains(&self.migration_database_url));
        self.assert_durable_state_absent();
    }

    fn run_candidate(&self, database_url: &str) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_ratahq-api"))
            .arg("serve")
            .env("RATAHQ_CONFIG_PATH", &self.config)
            .env("RATAHQ_DATABASE_URL", database_url)
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    fn assert_durable_state_absent(&self) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime.block_on(async {
            let store = PostgresStore::connect_runtime(&self.migration_database_url)
                .await
                .unwrap();
            let operator = OperatorPrincipal::new(self.names.operator.clone()).unwrap();
            assert!(
                store
                    .get_service_snapshot(&operator)
                    .await
                    .unwrap()
                    .is_none()
            );
            store.close().await;
        });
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

    fn stop_database_while_serving(&mut self) {
        let container = std::env::var("RATAHQ_PROCESS_POSTGRES_CONTAINER")
            .expect("RATAHQ_PROCESS_POSTGRES_CONTAINER is required; database restart never skips");
        let expected_endpoint = std::env::var("RATAHQ_PROCESS_POSTGRES_ENDPOINT")
            .expect("RATAHQ_PROCESS_POSTGRES_ENDPOINT is required; endpoint identity never skips");
        let expected_volume = std::env::var("RATAHQ_PROCESS_POSTGRES_VOLUME")
            .expect("RATAHQ_PROCESS_POSTGRES_VOLUME is required; volume identity never skips");
        assert_eq!(docker_endpoint(&container), expected_endpoint);
        assert_eq!(docker_database_volume(&container), expected_volume);
        assert!(
            Command::new("docker")
                .args(["stop", &container])
                .status()
                .unwrap()
                .success(),
            "could not stop disposable PostgreSQL"
        );
        let mut unavailable = false;
        for _ in 0..300 {
            if request(&self.address, "GET", "/readyz", None, None)
                .is_ok_and(|response| response.status == 503)
            {
                unavailable = true;
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        assert!(
            unavailable,
            "readiness stayed successful during database outage"
        );
    }

    fn start_database(&mut self) {
        let container = std::env::var("RATAHQ_PROCESS_POSTGRES_CONTAINER")
            .expect("RATAHQ_PROCESS_POSTGRES_CONTAINER is required; database restart never skips");
        let expected_endpoint = std::env::var("RATAHQ_PROCESS_POSTGRES_ENDPOINT")
            .expect("RATAHQ_PROCESS_POSTGRES_ENDPOINT is required; endpoint identity never skips");
        let expected_volume = std::env::var("RATAHQ_PROCESS_POSTGRES_VOLUME")
            .expect("RATAHQ_PROCESS_POSTGRES_VOLUME is required; volume identity never skips");
        assert!(
            Command::new("docker")
                .args(["start", &container])
                .status()
                .unwrap()
                .success(),
            "could not restart disposable PostgreSQL"
        );
        assert_eq!(docker_endpoint(&container), expected_endpoint);
        assert_eq!(docker_database_volume(&container), expected_volume);
        let mut ready = false;
        for _ in 0..100 {
            if Command::new("docker")
                .args([
                    "exec",
                    &container,
                    "pg_isready",
                    "--quiet",
                    "--username",
                    "ratahq_process",
                    "--dbname",
                    "ratahq_process",
                ])
                .status()
                .is_ok_and(|status| status.success())
            {
                ready = true;
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        assert!(ready, "PostgreSQL did not recover after restart");
    }

    fn wait_for_api_readiness(&mut self) {
        for _ in 0..300 {
            if request(&self.address, "GET", "/readyz", None, None)
                .is_ok_and(|response| response.status == 200)
            {
                return;
            }
            if let Some(status) = self.child.as_mut().unwrap().try_wait().unwrap() {
                panic!("ratahq-api exited instead of recovering readiness: {status}");
            }
            thread::sleep(Duration::from_millis(50));
        }
        panic!("ratahq-api readiness did not recover within 15 seconds");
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

fn docker_endpoint(container: &str) -> String {
    let output = Command::new("docker")
        .args(["port", container, "5432/tcp"])
        .output()
        .unwrap();
    assert!(output.status.success(), "could not inspect Docker endpoint");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn docker_database_volume(container: &str) -> String {
    let output = Command::new("docker")
        .args([
            "inspect",
            "--format",
            "{{range .Mounts}}{{if eq .Destination \"/var/lib/postgresql\"}}{{.Name}}{{end}}{{end}}",
            container,
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "could not inspect Docker database volume"
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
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
    retry_after: Option<String>,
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
    request_with_command_headers(address, method, path, bearer, idempotency_key, None, body)
}

fn request_with_command_headers(
    address: &str,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    idempotency_key: Option<&str>,
    expected_epoch: Option<u64>,
    body: Option<&[u8]>,
) -> std::io::Result<HttpResponse> {
    send_request(
        address,
        method,
        path,
        bearer,
        idempotency_key,
        expected_epoch,
        body,
        Duration::from_secs(5),
    )
}

#[allow(clippy::too_many_arguments)]
fn send_request(
    address: &str,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    idempotency_key: Option<&str>,
    expected_epoch: Option<u64>,
    body: Option<&[u8]>,
    read_timeout: Duration,
) -> std::io::Result<HttpResponse> {
    let body = body.unwrap_or_default();
    let mut stream = TcpStream::connect(address)?;
    stream.set_read_timeout(Some(read_timeout))?;
    write!(
        stream,
        "{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n",
        body.len()
    )?;
    if let Some(token) = bearer {
        write!(stream, "Authorization: Bearer {token}\r\n")?;
    }
    if let Some(key) = idempotency_key {
        write!(stream, "Idempotency-Key: {key}\r\n")?;
    }
    if let Some(epoch) = expected_epoch {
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
    let retry_after = headers.lines().skip(1).find_map(|line| {
        let (name, value) = line.split_once(':')?;
        name.trim()
            .eq_ignore_ascii_case("retry-after")
            .then(|| value.trim().to_owned())
    });
    Ok(HttpResponse {
        status,
        retry_after,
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
        "signal_type": "community:accounted-role/v1",
        "category": "role",
        "intended_use": "living_record",
        "authority": "app",
        "subject": "alice",
        "actor": "alice",
        "recorded_at": "2026-09-01T10:00:00Z",
        "receipt": format!("receipt-{key}"),
        "context_ref": "kegiatan-process",
        "role": "bendahara",
        "period": {"from": "2026-01-01T00:00:00Z", "to": "2026-12-31T23:59:59Z"},
        "evidence": ["example://report/process", "example://attestation/process"],
        "entitlement": "memegang amanah bendahara",
        "vantage": "witnessed",
        "known_gaps": format!("process variant {variant}"),
        "contest_path": "example://member/alice/case/process",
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
    request_with_command_headers(
        &fixture.address,
        "POST",
        "/api/v1/contribution/typed-claims",
        Some(consumer),
        Some(&idempotency_key),
        Some(expected_epoch),
        Some(&body),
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
    request_with_command_headers(
        &fixture.address,
        "POST",
        "/api/v1/contribution/lifecycle-events",
        Some(consumer),
        Some(&idempotency_key),
        Some(1),
        Some(&serde_json::to_vec(body).unwrap()),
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

#[test]
fn process_proves_genesis_onboarding_auth_and_bounded_isolation() {
    let _guard = JOURNEY_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut fixture = Fixture::start("j2");
    assert_eq!(
        request(&fixture.address, "GET", "/healthz", None, None)
            .unwrap()
            .status,
        200
    );

    let assertion = fixture.manager_token("manager-j2");
    let manager = access_token(&assertion);
    assert_eq!(fixture.manager_token("manager-j2").status, 401);

    let onboarding = onboard(&fixture, &manager, "onboard-j2");
    assert_eq!(onboarding.status, 200, "{:?}", onboarding.body);
    let second_onboarding = onboard_second(&fixture, &manager, "onboard-second-j2");
    assert_eq!(
        second_onboarding.status, 200,
        "{:?}",
        second_onboarding.body
    );
    let consumer = access_token(&fixture.consumer_token("consumer-j2"));
    let second_consumer = access_token(&fixture.second_consumer_token("consumer-second-j2"));
    assert_eq!(submit(&fixture, &manager, "wrong-scope", 3).status, 403);

    let accepted = submit(&fixture, &consumer, "bounded-j2", 3);
    assert_eq!(accepted.status, 200, "{:?}", accepted.body);
    let accepted_json: Value = serde_json::from_slice(&accepted.body).unwrap();
    assert_eq!(accepted_json["result"]["claim_id"], "receipt-bounded-j2");
    assert_eq!(accepted_json["result"]["participation_epoch"], 1);
    assert_eq!(accepted_json["result"]["state"], "active");

    let second_accepted = submit(&fixture, &second_consumer, "bounded-second-j2", 3);
    assert_eq!(second_accepted.status, 200, "{:?}", second_accepted.body);
    let second_json: Value = serde_json::from_slice(&second_accepted.body).unwrap();
    assert_eq!(
        second_json["result"]["claim_id"],
        "receipt-bounded-second-j2"
    );
    let first_claim = accepted_json["result"]["claim_id"].as_str().unwrap();
    let second_claim = second_json["result"]["claim_id"].as_str().unwrap();
    let first_cross_read = request(
        &fixture.address,
        "GET",
        &format!("/api/v1/contribution/claims/{second_claim}/dispute-state"),
        Some(&consumer),
        None,
    )
    .unwrap();
    assert_eq!(first_cross_read.status, 404);
    assert_eq!(
        serde_json::from_slice::<Value>(&first_cross_read.body).unwrap()["code"],
        "claim-not-found"
    );
    let second_cross_read = request(
        &fixture.address,
        "GET",
        &format!("/api/v1/contribution/claims/{first_claim}/dispute-state"),
        Some(&second_consumer),
        None,
    )
    .unwrap();
    assert_eq!(second_cross_read.status, 404);
    assert_eq!(
        serde_json::from_slice::<Value>(&second_cross_read.body).unwrap()["code"],
        "claim-not-found"
    );

    let oversized = vec![b' '; 1_048_577];
    assert_eq!(
        request_with_command_headers(
            &fixture.address,
            "POST",
            "/api/v1/contribution/typed-claims",
            Some(&consumer),
            Some(&idempotency("oversized-j2")),
            Some(1),
            Some(&oversized),
        )
        .unwrap()
        .status,
        413
    );

    let rotate = json!({
        "created_at_unix_seconds": fixture.now,
        "expected_client_epoch": 1,
        "expected_key_epoch": 1,
        "expected_grant_epoch": 1,
        "action": {
            "action": "rotate-key",
            "key_id": "consumer-rotated-key",
            "verifying_key": base64url(signing_key(14).verifying_key().as_bytes())
        }
    });
    let rotated = manage_client(
        &fixture,
        &manager,
        "rotate-client-j2",
        &fixture.names.consumer_client,
        &rotate,
    );
    assert_eq!(rotated.status, 200, "{:?}", rotated.body);
    let rotated_retry = manage_client(
        &fixture,
        &manager,
        "rotate-client-j2",
        &fixture.names.consumer_client,
        &rotate,
    );
    assert_eq!(rotated.body, rotated_retry.body);
    assert_eq!(fixture.consumer_token("old-key-after-rotation").status, 401);
    assert_eq!(
        submit(&fixture, &consumer, "old-token-after-rotation", 3).status,
        409
    );
    let rotated_consumer = access_token(&fixture.rotated_consumer_token("rotated-consumer-j2"));
    assert_eq!(
        submit(&fixture, &rotated_consumer, "rotated-submit-j2", 3).status,
        200
    );

    let disable = json!({
        "created_at_unix_seconds": fixture.now,
        "expected_client_epoch": 1,
        "expected_key_epoch": 2,
        "expected_grant_epoch": 1,
        "action": { "action": "disable-authority" }
    });
    let disabled = manage_client(
        &fixture,
        &manager,
        "disable-client-j2",
        &fixture.names.consumer_client,
        &disable,
    );
    assert_eq!(disabled.status, 200, "{:?}", disabled.body);
    assert_eq!(
        submit(&fixture, &rotated_consumer, "disabled-submit-j2", 3).status,
        403
    );
    assert_eq!(
        fixture
            .rotated_consumer_token("disabled-client-assertion")
            .status,
        401
    );
    fixture.stop();
}

#[test]
fn process_proves_result_retry_conflict_restart_and_recovery() {
    let _guard = JOURNEY_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut fixture = Fixture::start("j3");
    let manager = access_token(&fixture.manager_token("manager-j3"));
    assert_eq!(onboard(&fixture, &manager, "onboard-j3").status, 200);
    let consumer = access_token(&fixture.consumer_token("consumer-j3"));

    let operation_a = submit(&fixture, &consumer, "operation-a-j3", 3);
    assert_eq!(operation_a.status, 200, "{:?}", operation_a.body);
    let retry = submit(&fixture, &consumer, "operation-a-j3", 3);
    assert_eq!(retry.status, 200);
    assert_eq!(operation_a.body, retry.body);
    let value: Value = serde_json::from_slice(&operation_a.body).unwrap();
    assert_eq!(value["result"]["claim_id"], "receipt-operation-a-j3");
    assert_eq!(value["result"]["participation_epoch"], 1);
    assert_eq!(value["result"]["state"], "active");
    assert_eq!(submit(&fixture, &consumer, "operation-a-j3", 4).status, 409);

    let event_body = lifecycle_event(
        "receipt-operation-a-j3",
        "event-operation-a-j3",
        "durable dispute",
        fixture.now,
    );
    let event = submit_lifecycle(&fixture, &consumer, "event-operation-a-j3", &event_body);
    assert_eq!(event.status, 200, "{:?}", event.body);
    let event_retry = submit_lifecycle(&fixture, &consumer, "event-operation-a-j3", &event_body);
    assert_eq!(event.body, event_retry.body);
    let mut changed_event = event_body.clone();
    changed_event["event"]["reason"] = json!("divergent dispute");
    assert_eq!(
        submit_lifecycle(&fixture, &consumer, "event-operation-a-j3", &changed_event,).status,
        409
    );
    let dispute_path = "/api/v1/contribution/claims/receipt-operation-a-j3/dispute-state";
    let dispute = request(&fixture.address, "GET", dispute_path, Some(&consumer), None).unwrap();
    assert_eq!(dispute.status, 200, "{:?}", dispute.body);
    assert_eq!(
        serde_json::from_slice::<Value>(&dispute.body).unwrap()["state"],
        "disputed"
    );

    fixture.stop_database_while_serving();
    fixture.start_database();
    fixture.wait_for_api_readiness();
    let operation_a_after_database_restart = submit(&fixture, &consumer, "operation-a-j3", 3);
    assert_eq!(operation_a.body, operation_a_after_database_restart.body);
    let dispute_after_database_restart =
        request(&fixture.address, "GET", dispute_path, Some(&consumer), None).unwrap();
    assert_eq!(dispute.body, dispute_after_database_restart.body);

    fixture.stop_database_while_serving();
    // An idempotent command consults the durable operation ledger before it mutates anything.
    // During an outage that read-only lookup refuses, the live state is untouched and nothing
    // poisons, so the same instance recovers readiness once the database returns.
    let operation_b_body = serde_json::to_vec(&typed_claim("operation-b-j3", 3)).unwrap();
    let operation_b_during_outage = request_with_command_headers(
        &fixture.address,
        "POST",
        "/api/v1/contribution/typed-claims",
        Some(&consumer),
        Some(&idempotency("operation-b-j3")),
        Some(1),
        Some(&operation_b_body),
    );
    assert!(
        operation_b_during_outage.is_err()
            || operation_b_during_outage.is_ok_and(|response| response.status != 200),
        "database-outage operation was reported successful before durable reconciliation"
    );
    fixture.start_database();
    fixture.wait_for_api_readiness();

    // A durable write with no read-only preflight (token exchange) attempted against a stopped
    // database fails before any COMMIT could be sent: the connection cannot even be acquired.
    // That outcome is proven absent, so the instance refuses with a retryable 503 carrying
    // Retry-After, stays up and unpoisoned, and serves again once the database returns. The
    // read timeout outlasts the 5 s pool-acquire bound so the refusal itself is observed.
    fixture.stop_database_while_serving();
    let assertion_during_outage = json!({
        "client_id": fixture.names.consumer_client,
        "client_assertion_type": CLIENT_ASSERTION_TYPE,
        "client_assertion": jwt(
            &fixture.names.consumer_client,
            "consumer-key",
            12,
            "consumer-j3-outage",
            fixture.now,
        ),
    });
    let token_during_outage = send_request(
        &fixture.address,
        "POST",
        "/api/v1/token",
        None,
        None,
        None,
        Some(&serde_json::to_vec(&assertion_during_outage).unwrap()),
        Duration::from_secs(30),
    )
    .unwrap();
    assert_eq!(
        token_during_outage.status,
        503,
        "outage token exchange: {:?}",
        String::from_utf8_lossy(&token_during_outage.body)
    );
    assert_eq!(
        serde_json::from_slice::<Value>(&token_during_outage.body).unwrap()["code"],
        "dependency-unavailable"
    );
    assert_eq!(token_during_outage.retry_after.as_deref(), Some("1"));
    assert!(
        fixture
            .child
            .as_mut()
            .unwrap()
            .try_wait()
            .unwrap()
            .is_none(),
        "a write proven not committed must not stop the process"
    );
    fixture.start_database();
    fixture.wait_for_api_readiness();
    let token_after_outage = token_request(
        &fixture.address,
        &fixture.names.consumer_client,
        "consumer-key",
        12,
        "consumer-j3-after-outage",
        fixture.now,
    );
    access_token(&token_after_outage);

    let operation_b = submit(&fixture, &consumer, "operation-b-j3", 3);
    assert_eq!(operation_b.status, 200, "{:?}", operation_b.body);
    let operation_b_retry = submit(&fixture, &consumer, "operation-b-j3", 3);
    assert_eq!(operation_b_retry.status, 200);
    assert_eq!(operation_b.body, operation_b_retry.body);

    let operation_c = submit(&fixture, &consumer, "operation-c-j3", 3);
    assert_eq!(operation_c.status, 200, "{:?}", operation_c.body);

    fixture.restart_process();
    let operation_a_after_restart = submit(&fixture, &consumer, "operation-a-j3", 3);
    let operation_b_after_restart = submit(&fixture, &consumer, "operation-b-j3", 3);
    let operation_c_after_restart = submit(&fixture, &consumer, "operation-c-j3", 3);
    assert_eq!(operation_a.body, operation_a_after_restart.body);
    assert_eq!(operation_b.body, operation_b_after_restart.body);
    assert_eq!(operation_c.body, operation_c_after_restart.body);
    let dispute_after_process_restart =
        request(&fixture.address, "GET", dispute_path, Some(&consumer), None).unwrap();
    assert_eq!(dispute.body, dispute_after_process_restart.body);
    let event_after_process_restart =
        submit_lifecycle(&fixture, &consumer, "event-operation-a-j3", &event_body);
    assert_eq!(event.status, event_after_process_restart.status);
    assert_eq!(
        event.body, event_after_process_restart.body,
        "lifecycle admission receipt must remain byte-identical after process restart"
    );
    fixture.stop();
}

#[test]
fn process_refuses_all_negative_cases_without_bypass() {
    let _guard = JOURNEY_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    assert_config_refusal_is_redacted();
    let mut fixture = Fixture::start_with_startup_refusals("j4");
    let malformed_token = request(
        &fixture.address,
        "POST",
        "/api/v1/token",
        None,
        Some(br#"{"client_id":"bad"}"#),
    )
    .unwrap();
    assert_eq!(malformed_token.status, 400);
    assert_eq!(
        serde_json::from_slice::<Value>(&malformed_token.body).unwrap()["type"],
        format!("{PUBLIC_ISSUER}/problems/v1/malformed-request")
    );
    let manager_response = fixture.manager_token("manager-j4");
    let manager = access_token(&manager_response);
    assert_eq!(fixture.manager_token("manager-j4").status, 401);

    let forged_tenant = json!({
        "created_at_unix_seconds": fixture.now,
        "application_id": fixture.names.consumer_application,
        "tenant_id": "tenant-forged"
    });
    assert_eq!(
        request_with_idempotency(
            &fixture.address,
            "POST",
            "/api/v1/management/applications",
            Some(&manager),
            Some(&idempotency("forged-j4")),
            Some(&serde_json::to_vec(&forged_tenant).unwrap()),
        )
        .unwrap()
        .status,
        400
    );
    let forged_role = json!({
        "created_at_unix_seconds": fixture.now,
        "application_id": fixture.names.consumer_application,
        "actor_role": "constitutional-authority"
    });
    assert_eq!(
        request_with_idempotency(
            &fixture.address,
            "POST",
            "/api/v1/management/applications",
            Some(&manager),
            Some(&idempotency("forged-role-j4")),
            Some(&serde_json::to_vec(&forged_role).unwrap()),
        )
        .unwrap()
        .status,
        400
    );
    assert_eq!(onboard(&fixture, &manager, "onboard-j4").status, 200);
    let consumer = access_token(&fixture.consumer_token("consumer-j4"));
    let unauthorized_body = serde_json::to_vec(&typed_claim("unauthorized-j4", 3)).unwrap();
    assert_eq!(
        request_with_command_headers(
            &fixture.address,
            "POST",
            "/api/v1/contribution/typed-claims",
            None,
            Some(&idempotency("unauthorized-j4")),
            Some(1),
            Some(&unauthorized_body),
        )
        .unwrap()
        .status,
        401
    );
    assert_eq!(
        submit(&fixture, "not-a-token", "malformed-token", 3).status,
        401
    );
    assert_eq!(
        request(
            &fixture.address,
            "POST",
            "/api/v1/contribution/typed-claims",
            Some(&consumer),
            Some(&serde_json::to_vec(&typed_claim("missing-header-j4", 3)).unwrap()),
        )
        .unwrap()
        .status,
        400
    );

    assert_eq!(
        submit(&fixture, &consumer, "epoch-established-j4", 3).status,
        200
    );
    assert_eq!(
        submit_with_epoch(&fixture, &consumer, "stale-j4", 3, 9).status,
        409
    );
    let accepted = submit(&fixture, &consumer, "accepted-j4", 3);
    let claim_id = serde_json::from_slice::<Value>(&accepted.body).unwrap()["result"]["claim_id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        request(
            &fixture.address,
            "GET",
            &format!("/api/v1/contribution/claims/{claim_id}/dispute-state"),
            Some(&manager),
            None,
        )
        .unwrap()
        .status,
        403
    );
    fixture.stop();
}

/// Backup, isolated restore and restart rehearsal exactly as the runbook prescribes: one
/// transactionally consistent dump of the whole database, restored into a new database (never
/// over the source), started by the exact same binary with references whose digests match the
/// restored authority, admitted to readiness only after migration and sealed-state verification,
/// then checked with deterministic read/retry/conflict/replay assertions across a graceful restart.
#[test]
fn process_proves_backup_restore_into_isolated_database() {
    let _guard = JOURNEY_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut source = Fixture::start("j6");
    let manager = access_token(&source.manager_token("manager-j6"));
    assert_eq!(onboard(&source, &manager, "onboard-j6").status, 200);
    let consumer = access_token(&source.consumer_token("consumer-j6"));
    let accepted = submit(&source, &consumer, "restore-a-j6", 3);
    assert_eq!(accepted.status, 200, "{:?}", accepted.body);
    let accepted_json: Value = serde_json::from_slice(&accepted.body).unwrap();
    let claim_id = accepted_json["result"]["claim_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let lifecycle = lifecycle_event(
        &claim_id,
        "event-restore-a-j6",
        "restore durable dispute",
        source.now,
    );
    let lifecycle_response = submit_lifecycle(&source, &consumer, "event-restore-a-j6", &lifecycle);
    assert_eq!(
        lifecycle_response.status, 200,
        "{:?}",
        lifecycle_response.body
    );
    let dispute_path = format!("/api/v1/contribution/claims/{claim_id}/dispute-state");
    let source_dispute =
        request(&source.address, "GET", &dispute_path, Some(&consumer), None).unwrap();
    assert_eq!(source_dispute.status, 200, "{:?}", source_dispute.body);

    let container = std::env::var("RATAHQ_PROCESS_POSTGRES_CONTAINER")
        .expect("RATAHQ_PROCESS_POSTGRES_CONTAINER is required; restore rehearsal never skips");
    let dump = docker_output(
        &container,
        &[
            "pg_dump",
            "--username",
            "ratahq_process",
            "--format=custom",
            "--no-password",
            "ratahq_process",
        ],
        None,
    );
    assert!(dump.len() > 1024, "backup dump is implausibly small");
    let dump_digest = sha256(&dump);
    assert_eq!(dump_digest.len(), 64);

    let restore_database = "ratahq_process_restore_j6";
    docker_output(
        &container,
        &[
            "dropdb",
            "--username",
            "ratahq_process",
            "--if-exists",
            restore_database,
        ],
        None,
    );
    docker_output(
        &container,
        &["createdb", "--username", "ratahq_process", restore_database],
        None,
    );
    docker_output(
        &container,
        &[
            "pg_restore",
            "--username",
            "ratahq_process",
            "--dbname",
            restore_database,
            "--exit-on-error",
            "--no-password",
        ],
        Some(&dump),
    );

    let restored_root = std::env::temp_dir().join(format!(
        "ratahq-process-restored-j6-{}-{}",
        std::process::id(),
        source.now
    ));
    fs::create_dir(&restored_root).unwrap();
    let restored_address = format!("127.0.0.1:{}", free_port());
    let restored_config =
        write_fixture_files(&restored_root, &restored_address, &source.names, source.now);
    let source_config_json: Value =
        serde_json::from_slice(&fs::read(&source.config).unwrap()).unwrap();
    let restored_config_json: Value =
        serde_json::from_slice(&fs::read(&restored_config).unwrap()).unwrap();
    for reference in ["custody_bundle", "genesis_plan", "management_bootstrap"] {
        assert_eq!(
            source_config_json[reference]["sha256"], restored_config_json[reference]["sha256"],
            "restored {reference} digest must match the source authority"
        );
    }
    let mut restored = Fixture {
        root: restored_root,
        config: restored_config,
        database_url: with_database(&source.database_url, restore_database),
        migration_database_url: with_database(&source.migration_database_url, restore_database),
        address: restored_address,
        names: source.names.clone(),
        now: source.now,
        child: None,
    };
    restored.launch();

    let restored_consumer = access_token(&restored.consumer_token("consumer-restored-j6"));
    assert_eq!(
        restored.consumer_token("consumer-j6").status,
        401,
        "assertion replay records did not survive the restore"
    );
    let restored_read = request(
        &restored.address,
        "GET",
        &dispute_path,
        Some(&restored_consumer),
        None,
    )
    .unwrap();
    assert_eq!(restored_read.status, 200, "{:?}", restored_read.body);
    let restored_json: Value = serde_json::from_slice(&restored_read.body).unwrap();
    assert_eq!(
        restored_json["claim_id"],
        accepted_json["result"]["claim_id"]
    );
    assert_eq!(restored_json["state"], "disputed");
    assert_eq!(restored_read.body, source_dispute.body);

    let restored_retry = submit(&restored, &restored_consumer, "restore-a-j6", 3);
    assert_eq!(restored_retry.status, 200, "{:?}", restored_retry.body);
    assert_eq!(restored_retry.body, accepted.body);
    assert_eq!(
        submit(&restored, &restored_consumer, "restore-a-j6", 4).status,
        409
    );
    let unknown = request(
        &restored.address,
        "GET",
        "/api/v1/contribution/claims/receipt-not-present/dispute-state",
        Some(&restored_consumer),
        None,
    )
    .unwrap();
    assert_eq!(unknown.status, 404);
    assert_eq!(
        serde_json::from_slice::<Value>(&unknown.body).unwrap()["code"],
        "claim-not-found"
    );

    let metrics = request(&restored.address, "GET", "/metrics", None, None).unwrap();
    assert_eq!(metrics.status, 200);
    let exposition = String::from_utf8(metrics.body).unwrap();
    for required in [
        "ratahq_readiness{component=\"database\"} 1",
        "ratahq_readiness{component=\"clock\"} 1",
        "ratahq_http_requests_total{route=\"/api/v1/contribution/claims/{claim_id}/dispute-state\",method=\"GET\",status=\"200\"}",
        "ratahq_http_problems_total{code=\"claim-not-found\"} 1",
        "ratahq_http_problems_total{code=\"idempotency-conflict\"} 1",
        "ratahq_http_problems_total{code=\"invalid-client\"} 1",
    ] {
        assert!(
            exposition.contains(required),
            "missing {required} in:\n{exposition}"
        );
    }
    assert!(!exposition.contains(&claim_id));
    assert!(!exposition.contains(&restored.database_url));

    restored.restart_process();
    let restored_after_restart = request(
        &restored.address,
        "GET",
        &dispute_path,
        Some(&access_token(
            &restored.consumer_token("consumer-restored-again-j6"),
        )),
        None,
    )
    .unwrap();
    assert_eq!(restored_after_restart.status, 200);
    assert_eq!(restored_after_restart.body, source_dispute.body);

    let source_after =
        request(&source.address, "GET", &dispute_path, Some(&consumer), None).unwrap();
    assert_eq!(source_after.status, 200);
    assert_eq!(source_after.body, source_dispute.body);
    let source_retry = submit(&source, &consumer, "restore-a-j6", 3);
    assert_eq!(source_retry.body, accepted.body);

    restored.stop();
    source.stop();
    docker_output(
        &container,
        &[
            "dropdb",
            "--username",
            "ratahq_process",
            "--if-exists",
            restore_database,
        ],
        None,
    );
}

fn docker_output(container: &str, arguments: &[&str], stdin: Option<&[u8]>) -> Vec<u8> {
    let mut command = Command::new("docker");
    command.arg("exec");
    if stdin.is_some() {
        command.arg("--interactive");
    }
    command.arg(container).args(arguments);
    command
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().unwrap();
    if let Some(bytes) = stdin {
        let mut handle = child.stdin.take().unwrap();
        let bytes = bytes.to_vec();
        thread::spawn(move || {
            let _ = handle.write_all(&bytes);
        });
    }
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "docker exec {} failed: {}",
        arguments.join(" "),
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}

fn with_database(url: &str, database: &str) -> String {
    let (prefix, _) = url.rsplit_once('/').expect("database URL has a path");
    format!("{prefix}/{database}")
}

fn assert_config_refusal_is_redacted() {
    let database_url = std::env::var("RATAHQ_PROCESS_DATABASE_URL").unwrap();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let root = std::env::temp_dir().join(format!(
        "ratahq-process-invalid-{}-{now}",
        std::process::id()
    ));
    fs::create_dir(&root).unwrap();
    let config_path = write_fixture_files(&root, "127.0.0.1:1", &Names::new("invalid"), now);
    let mut config: Value = serde_json::from_slice(&fs::read(&config_path).unwrap()).unwrap();
    config["custody_bundle"]["sha256"] = Value::String("d".repeat(64));
    fs::write(&config_path, serde_json::to_vec(&config).unwrap()).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ratahq-api"))
        .arg("serve")
        .env("RATAHQ_CONFIG_PATH", &config_path)
        .env("RATAHQ_DATABASE_URL", &database_url)
        .output()
        .unwrap();
    assert!(!output.status.success(), "digest mismatch was accepted");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(stderr.contains("custody bundle digest mismatch"));
    assert!(!stderr.contains(&database_url));
    assert!(!stderr.contains(&hex(&[1; 32])));
    fs::remove_dir_all(root).unwrap();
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
        "handle_derivation_key": format!("handle-key-fixture-{}", names.suffix),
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
