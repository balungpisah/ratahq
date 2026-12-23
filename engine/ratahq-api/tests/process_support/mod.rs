//! Shared process-boundary harness for the `production_consumer_process` and
//! `consumer_boundary_process` suites: genesis/custody/bootstrap fixture files, database
//! migration, trusted `seed` provisioning, child-process lifecycle, and one authoritative raw
//! HTTP/1.1 wire implementation. The response parser intentionally reads headers line by line,
//! requires `Content-Length`, and reads exactly that many body bytes; it never reads to EOF
//! because a header-level refusal may close with unread request bytes.
//!
//! Every helper is compiled into both binaries; items used by only one suite are kept here
//! when they are part of the fixture/process lifecycle rather than a scenario.

#![allow(dead_code)]

use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{BufRead, BufReader, Read, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Mutex,
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use ed25519_dalek::{Signer, SigningKey};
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
use ratahq_store::ServiceStateStore;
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

/// Serializes process scenarios inside one test binary so fixture ports, databases, and
/// container operations never interleave.
pub(crate) static JOURNEY_LOCK: Mutex<()> = Mutex::new(());

pub(crate) const PUBLIC_ISSUER: &str = "https://api.ratahq.test";
pub(crate) const PUBLIC_AUDIENCE: &str = "ratahq-consumer-api";

#[derive(Clone)]
pub(crate) struct Names {
    pub(crate) suffix: &'static str,
    pub(crate) operator: String,
    pub(crate) tenant: String,
    pub(crate) management_application: String,
    pub(crate) management_client: String,
    pub(crate) consumer_application: String,
    pub(crate) consumer_client: String,
    pub(crate) second_tenant: String,
    pub(crate) second_consumer_application: String,
    pub(crate) second_consumer_client: String,
}

impl Names {
    pub(crate) fn new(suffix: &'static str) -> Self {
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

pub(crate) struct Fixture {
    pub(crate) root: PathBuf,
    pub(crate) config: PathBuf,
    pub(crate) database_url: String,
    pub(crate) migration_database_url: String,
    pub(crate) address: String,
    pub(crate) names: Names,
    /// Canonical person subjects provisioned through the trusted `ratahq-api seed` channel,
    /// keyed by the consuming application id so the same canonical subject resolves to the
    /// per-application membership handle each workload admits.
    pub(crate) handles: BTreeMap<String, String>,
    pub(crate) now: u64,
    pub(crate) child: Option<Child>,
}

impl Fixture {
    pub(crate) fn start(suffix: &'static str) -> Self {
        let mut fixture = Self::prepare(suffix);
        fixture.launch();
        fixture
    }

    pub(crate) fn prepare(suffix: &'static str) -> Self {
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
            handles: BTreeMap::new(),
            now,
            child: None,
        }
    }

    pub(crate) fn start_with_startup_refusals(suffix: &'static str) -> Self {
        let mut fixture = Self::prepare(suffix);
        fixture.assert_invalid_issuer_refuses_without_state();
        fixture.assert_a_missing_removals_list_refuses_without_state();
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

    /// No removals list is a refusal, and the development opt-out cannot stand beside a list.
    fn assert_a_missing_removals_list_refuses_without_state(&self) {
        let original = fs::read(&self.config).unwrap();
        self.edit_config(|config| {
            config["development_without_removals_list"] = json!(true);
        });
        let both = self.run_candidate(&self.database_url);
        self.edit_config(|config| {
            let fields = config.as_object_mut().unwrap();
            fields.remove("removals_file");
            fields.remove("development_without_removals_list");
        });
        let neither = self.run_candidate(&self.database_url);
        for (output, reason) in [
            (both, "development_without_removals_list exclude each other"),
            (neither, "removals_file is required"),
        ] {
            assert!(!output.status.success(), "{reason}");
            let stderr = String::from_utf8(output.stderr).unwrap();
            assert!(stderr.contains(reason), "{stderr}");
        }
        self.assert_durable_state_absent();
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

    pub(crate) fn run_candidate(&self, database_url: &str) -> std::process::Output {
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

    /// Provision the canonical person subjects the seam submits under, through the trusted
    /// `ratahq-api seed --file` channel against this fixture's database before the server
    /// starts. Membership derivation is deterministic under the fixture's fixed handle key,
    /// so a restarted or restored process admits the same handles. The receipt is the only
    /// way to learn the derived handles; the test never computes them.
    pub(crate) fn seed_identities(&mut self) {
        let seed_path = self.root.join("seed.json");
        let memberships = [
            (
                self.names.consumer_application.clone(),
                self.names.tenant.clone(),
                "alice",
            ),
            (
                self.names.second_consumer_application.clone(),
                self.names.second_tenant.clone(),
                "bob",
            ),
        ];
        let seed = json!({
            "memberships": memberships
                .iter()
                .map(|(application, tenant, subject)| json!({
                    "application": application,
                    "tenant": tenant,
                    "subject": subject,
                    "participation_epoch": format!("epoch-process-{subject}"),
                    "account_user": format!("user-{subject}"),
                }))
                .collect::<Vec<_>>()
        });
        fs::write(&seed_path, serde_json::to_vec_pretty(&seed).unwrap()).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_ratahq-api"))
            .arg("seed")
            .arg("--file")
            .arg(&seed_path)
            .env("RATAHQ_CONFIG_PATH", &self.config)
            .env("RATAHQ_DATABASE_URL", &self.database_url)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "seed process refused: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let receipt: Value = serde_json::from_slice(&output.stdout).unwrap();
        for record in receipt["memberships"].as_array().unwrap() {
            let application = record["application"].as_str().unwrap().to_owned();
            let handle = record["handle"].as_str().unwrap().to_owned();
            self.handles.insert(application, handle);
        }
    }

    /// The membership handle this fixture's seed granted in `application`: `alice` in the first
    /// one and `bob` in the second.
    pub(crate) fn member_handle(&self, application: &str) -> &str {
        self.handles
            .get(application)
            .expect("the seed receipt did not provision this application's subject")
    }

    pub(crate) fn alice(&self) -> &str {
        self.member_handle(&self.names.consumer_application)
    }

    pub(crate) fn bob(&self) -> &str {
        self.member_handle(&self.names.second_consumer_application)
    }

    pub(crate) fn launch(&mut self) {
        self.seed_identities();
        self.spawn();
    }

    /// Start `serve` against the fixture as it stands, without seeding, and wait for readiness.
    pub(crate) fn spawn(&mut self) {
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

    /// Name the removals list beside the fixture's other files, also after they were copied from
    /// another fixture, and return its path.
    pub(crate) fn own_removals(&self) -> PathBuf {
        let path = self.root.join("removals.jsonl");
        self.edit_config(|config| config["removals_file"] = json!(path));
        path
    }

    pub(crate) fn removals_init(&self) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_ratahq-api"))
            .args(["removals", "init"])
            .env("RATAHQ_CONFIG_PATH", &self.config)
            .env("RATAHQ_DATABASE_URL", &self.database_url)
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    /// Add evidence custody (ledger attestation secret, the consumer tenant's continuity
    /// governor seed) to the custody bundle and re-pin its digest in the runtime config.
    pub(crate) fn enable_evidence_custody(&self, attestation: [u8; 32], governor_seed: [u8; 32]) {
        let custody_path = self.root.join("custody.json");
        let mut custody: Value = serde_json::from_slice(&fs::read(&custody_path).unwrap()).unwrap();
        custody["evidence"] = json!({
            "attestation_secret": hex(&attestation),
            "continuity_governor_signing_seeds": [
                {"tenant_id": self.names.tenant, "seed": hex(&governor_seed)}
            ],
        });
        let bytes = serde_json::to_vec(&custody).unwrap();
        fs::write(&custody_path, &bytes).unwrap();
        self.edit_config(|config| config["custody_bundle"]["sha256"] = json!(sha256(&bytes)));
    }

    /// Add only the evidence master to the custody bundle, as `ratahq-api init` writes it: no
    /// per-tenant evidence entry, so every tenant's evidence keys are derived from it.
    pub(crate) fn enable_evidence_master(&self, master: [u8; 32]) {
        let custody_path = self.root.join("custody.json");
        let mut custody: Value = serde_json::from_slice(&fs::read(&custody_path).unwrap()).unwrap();
        custody["evidence_master"] = json!(hex(&master));
        let bytes = serde_json::to_vec(&custody).unwrap();
        fs::write(&custody_path, &bytes).unwrap();
        self.edit_config(|config| config["custody_bundle"]["sha256"] = json!(sha256(&bytes)));
    }

    pub(crate) fn edit_config(&self, edit: impl FnOnce(&mut Value)) {
        let mut config: Value = serde_json::from_slice(&fs::read(&self.config).unwrap()).unwrap();
        edit(&mut config);
        fs::write(&self.config, serde_json::to_vec(&config).unwrap()).unwrap();
    }

    /// Run one trusted offline command (`ratahq-api <words...> --file <input>`) against this
    /// fixture and return its JSON receipt; a refusal fails the test with its stderr.
    pub(crate) fn operator(&self, words: &[&str], name: &str, input: &Value) -> Value {
        let path = self.root.join(name);
        fs::write(&path, serde_json::to_vec_pretty(input).unwrap()).unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_ratahq-api"))
            .args(words)
            .arg("--file")
            .arg(&path)
            .env("RATAHQ_CONFIG_PATH", &self.config)
            .env("RATAHQ_DATABASE_URL", &self.database_url)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "operator command {words:?} refused: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    }

    /// Run one trusted offline command that reads no input file.
    pub(crate) fn run_offline(&self, words: &[&str]) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_ratahq-api"))
            .args(words)
            .env("RATAHQ_CONFIG_PATH", &self.config)
            .env("RATAHQ_DATABASE_URL", &self.database_url)
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }

    pub(crate) fn stop_database_while_serving(&mut self) {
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

    pub(crate) fn start_database(&mut self) {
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

    pub(crate) fn wait_for_api_readiness(&mut self) {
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

    pub(crate) fn restart_process(&mut self) {
        self.stop();
        self.launch();
    }

    pub(crate) fn stop(&mut self) {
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

    pub(crate) fn manager_token(&self, jti: &str) -> HttpResponse {
        token_request(
            &self.address,
            &self.names.management_client,
            "management-key",
            11,
            jti,
            self.now,
        )
    }

    pub(crate) fn consumer_token(&self, jti: &str) -> HttpResponse {
        token_request(
            &self.address,
            &self.names.consumer_client,
            "consumer-key",
            12,
            jti,
            self.now,
        )
    }

    pub(crate) fn second_consumer_token(&self, jti: &str) -> HttpResponse {
        token_request(
            &self.address,
            &self.names.second_consumer_client,
            "consumer-second-key",
            13,
            jti,
            self.now,
        )
    }

    pub(crate) fn rotated_consumer_token(&self, jti: &str) -> HttpResponse {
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
pub(crate) struct HttpResponse {
    pub(crate) status: u16,
    /// Header names lowercased; later duplicates overwrite earlier ones.
    pub(crate) headers: BTreeMap<String, String>,
    pub(crate) body: Vec<u8>,
}

impl HttpResponse {
    /// The `Retry-After` response header, when the server sent one.
    pub(crate) fn retry_after(&self) -> Option<&str> {
        self.headers.get("retry-after").map(String::as_str)
    }
}

/// Request header carrier shared by every convenience wrapper; each field maps to at most one
/// wire header except `idempotency_keys`, which intentionally can repeat for parser probes.
pub(crate) struct RawRequestHeaders<'a> {
    pub(crate) bearer: Option<&'a str>,
    pub(crate) idempotency_keys: Vec<&'a str>,
    pub(crate) expected_epoch: Option<u64>,
    pub(crate) content_type: &'a str,
}

pub(crate) fn request(
    address: &str,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    body: Option<&[u8]>,
) -> std::io::Result<HttpResponse> {
    request_with_idempotency(address, method, path, bearer, None, body)
}

pub(crate) fn request_with_idempotency(
    address: &str,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    idempotency_key: Option<&str>,
    body: Option<&[u8]>,
) -> std::io::Result<HttpResponse> {
    request_with_command_headers(address, method, path, bearer, idempotency_key, None, body)
}

pub(crate) fn request_with_command_headers(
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
        Duration::from_secs(30),
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn send_request(
    address: &str,
    method: &str,
    path: &str,
    bearer: Option<&str>,
    idempotency_key: Option<&str>,
    expected_epoch: Option<u64>,
    body: Option<&[u8]>,
    read_timeout: Duration,
) -> std::io::Result<HttpResponse> {
    exchange(
        address,
        method,
        path,
        RawRequestHeaders {
            bearer,
            idempotency_keys: idempotency_key.into_iter().collect(),
            expected_epoch,
            content_type: "application/json",
        },
        body.unwrap_or_default(),
        read_timeout,
    )
}

pub(crate) fn raw_request(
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

pub(crate) fn raw_request_with_expected_epoch(
    address: &str,
    method: &str,
    path: &str,
    headers: RawRequestHeaders<'_>,
    body: &[u8],
) -> std::io::Result<HttpResponse> {
    exchange(
        address,
        method,
        path,
        headers,
        body,
        Duration::from_secs(30),
    )
}

/// The one raw HTTP/1.1 exchange both process suites rely on: writes the request with an
/// exact `Content-Length`, then parses the framed response. The parallel replay case
/// intentionally drives twenty authenticated requests through one process, so the read
/// timeout is caller-controlled and never the socket default.
fn exchange(
    address: &str,
    method: &str,
    path: &str,
    headers: RawRequestHeaders<'_>,
    body: &[u8],
    read_timeout: Duration,
) -> std::io::Result<HttpResponse> {
    let mut stream = TcpStream::connect(address)?;
    stream.set_read_timeout(Some(read_timeout))?;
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
    read_framed_response(stream)
}

/// Parses one framed response: headers line by line, mandatory `Content-Length`, then exactly
/// that many body bytes. A header-level refusal may close with unread request bytes, so the
/// body is never read to socket EOF; a truncated body must still fail.
fn read_framed_response(stream: TcpStream) -> std::io::Result<HttpResponse> {
    let mut reader = BufReader::new(stream);
    let mut headers = String::new();
    loop {
        let start = headers.len();
        assert!(
            reader.read_line(&mut headers)? > 0,
            "HTTP response has headers"
        );
        if &headers[start..] == "\r\n" {
            break;
        }
    }
    let content_length = headers
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("content-length")
                .then_some(value.trim())
        })
        .expect("API response has Content-Length")
        .parse::<usize>()
        .unwrap();
    let mut body = vec![0; content_length];
    reader.read_exact(&mut body)?;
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
        body,
    })
}

pub(crate) fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

pub(crate) fn token_request(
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

pub(crate) fn access_token(response: &HttpResponse) -> String {
    assert_eq!(response.status, 200, "token response: {:?}", response.body);
    serde_json::from_slice::<Value>(&response.body).unwrap()["access_token"]
        .as_str()
        .unwrap()
        .to_owned()
}

pub(crate) fn public_command_bytes(command: &impl Serialize) -> Vec<u8> {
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

pub(crate) fn idempotency(key: &str) -> String {
    format!("pcv1-{key}-opaque-key")
}

pub(crate) fn onboard(fixture: &Fixture, manager: &str, key: &str) -> HttpResponse {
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

pub(crate) fn onboard_second(fixture: &Fixture, manager: &str, key: &str) -> HttpResponse {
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

pub(crate) fn typed_claim(subject: &str, key: &str, variant: u32) -> Value {
    json!({
        "signal_type": "community:accounted-role/v1",
        "category": "role",
        "intended_use": "living_record",
        "authority": "app",
        "subject": subject,
        "actor": subject,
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

pub(crate) fn submit_with_epoch(
    fixture: &Fixture,
    consumer: &str,
    subject: &str,
    key: &str,
    variant: u32,
    expected_epoch: u64,
) -> HttpResponse {
    let body = serde_json::to_vec(&typed_claim(subject, key, variant)).unwrap();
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

pub(crate) fn submit(
    fixture: &Fixture,
    consumer: &str,
    subject: &str,
    key: &str,
    variant: u32,
) -> HttpResponse {
    submit_with_epoch(fixture, consumer, subject, key, variant, 1)
}

pub(crate) fn lifecycle_event(claim_id: &str, event_id: &str, reason: &str, now: u64) -> Value {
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

pub(crate) fn submit_lifecycle(
    fixture: &Fixture,
    consumer: &str,
    key: &str,
    body: &Value,
) -> HttpResponse {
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

pub(crate) fn manage_client(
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

pub(crate) fn signing_key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

pub(crate) fn jwt(client: &str, kid: &str, seed: u8, jti: &str, now: u64) -> String {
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

pub(crate) fn base64url(bytes: &[u8]) -> String {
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
/// Runs `docker exec` against the disposable PostgreSQL container; optional stdin is written
/// on a spawned thread so a large dump never deadlocks against a full stdout pipe.
pub(crate) fn docker_output(container: &str, arguments: &[&str], stdin: Option<&[u8]>) -> Vec<u8> {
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

/// Rewrites only the database path segment of a PostgreSQL URL for the isolated restore
/// rehearsal; credentials, host, and parameters are preserved verbatim.
pub(crate) fn with_database(url: &str, database: &str) -> String {
    let (prefix, _) = url.rsplit_once('/').expect("database URL has a path");
    format!("{prefix}/{database}")
}

/// Proves a custody digest mismatch refuses startup without reflecting the database URL or the
/// custody key material in stderr.
pub(crate) fn assert_config_refusal_is_redacted() {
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
        Some(UnixSeconds(now + 3_600)),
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
            max_live_assertions_per_client:
                ratahq_service::client_auth::DEFAULT_MAX_LIVE_ASSERTIONS_PER_CLIENT,
            max_live_tokens_per_client:
                ratahq_service::client_auth::DEFAULT_MAX_LIVE_TOKENS_PER_CLIENT,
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

/// Writes the genesis plan, management bootstrap, custody bundle, and runtime config one
/// fixture consumes; returns the runtime config path. Every file digest is pinned in the
/// config so the served process reads exactly the authority this helper generated.
pub(crate) fn write_fixture_files(root: &Path, address: &str, names: &Names, now: u64) -> PathBuf {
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
        "history_cursor_secret": hex(&[4; 32]),
        "state_binding": hex(&[5; 32]),
        // R8 phase 5: the authority rows are the persisted authority; start refuses without it.
        "authority_integrity": hex(&[0xa1; 32]),
        "handle_derivation_key": format!("handle-key-fixture-{}", names.suffix),
    }))
    .unwrap();
    fs::write(&custody_path, &custody_bytes).unwrap();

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
        "removals_file": root.join("removals.jsonl"),
        "max_request_bytes": 1_048_576,
        "shutdown_grace_seconds": 10,
    });
    fs::write(&config_path, serde_json::to_vec(&config).unwrap()).unwrap();
    config_path
}

pub(crate) fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
