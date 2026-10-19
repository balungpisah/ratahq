#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "process_support/mod.rs"]
mod support;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use ratahq_service::client_auth::CLIENT_ASSERTION_TYPE;
use serde_json::{Value, json};

use support::{
    Fixture, JOURNEY_LOCK, Names, PUBLIC_ISSUER, access_token, assert_config_refusal_is_redacted,
    base64url, docker_output, free_port, idempotency, jwt, lifecycle_event, manage_client, onboard,
    onboard_second, request, request_with_command_headers, request_with_idempotency, send_request,
    sha256, signing_key, submit, submit_lifecycle, submit_with_epoch, token_request, typed_claim,
    with_database, write_fixture_files,
};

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
    assert_eq!(
        submit(&fixture, &manager, fixture.alice(), "wrong-scope", 3).status,
        403
    );
    let accepted = submit(&fixture, &consumer, fixture.alice(), "bounded-j2", 3);
    assert_eq!(accepted.status, 200, "{:?}", accepted.body);
    let accepted_json: Value = serde_json::from_slice(&accepted.body).unwrap();
    assert_eq!(accepted_json["result"]["claim_id"], "receipt-bounded-j2");
    assert_eq!(accepted_json["result"]["participation_epoch"], 1);
    assert_eq!(accepted_json["result"]["state"], "active");
    let second_accepted = submit(
        &fixture,
        &second_consumer,
        fixture.alice_second(),
        "bounded-second-j2",
        3,
    );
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
        submit(
            &fixture,
            &consumer,
            fixture.alice(),
            "old-token-after-rotation",
            3
        )
        .status,
        409
    );
    let rotated_consumer = access_token(&fixture.rotated_consumer_token("rotated-consumer-j2"));
    assert_eq!(
        submit(
            &fixture,
            &rotated_consumer,
            fixture.alice(),
            "rotated-submit-j2",
            3
        )
        .status,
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
        submit(
            &fixture,
            &rotated_consumer,
            fixture.alice(),
            "disabled-submit-j2",
            3
        )
        .status,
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

    let operation_a = submit(&fixture, &consumer, fixture.alice(), "operation-a-j3", 3);
    assert_eq!(operation_a.status, 200, "{:?}", operation_a.body);
    let retry = submit(&fixture, &consumer, fixture.alice(), "operation-a-j3", 3);
    assert_eq!(retry.status, 200);
    assert_eq!(operation_a.body, retry.body);
    let value: Value = serde_json::from_slice(&operation_a.body).unwrap();
    assert_eq!(value["result"]["claim_id"], "receipt-operation-a-j3");
    assert_eq!(value["result"]["participation_epoch"], 1);
    assert_eq!(value["result"]["state"], "active");
    assert_eq!(
        submit(&fixture, &consumer, fixture.alice(), "operation-a-j3", 4).status,
        409
    );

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
    let operation_a_after_database_restart =
        submit(&fixture, &consumer, fixture.alice(), "operation-a-j3", 3);
    assert_eq!(operation_a.body, operation_a_after_database_restart.body);
    let dispute_after_database_restart =
        request(&fixture.address, "GET", dispute_path, Some(&consumer), None).unwrap();
    assert_eq!(dispute.body, dispute_after_database_restart.body);

    fixture.stop_database_while_serving();
    // An idempotent command consults the durable operation ledger before it mutates anything.
    // During an outage that read-only lookup refuses, the live state is untouched and nothing
    // poisons, so the same instance recovers readiness once the database returns.
    let operation_b_body =
        serde_json::to_vec(&typed_claim(fixture.alice(), "operation-b-j3", 3)).unwrap();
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
    assert_eq!(token_during_outage.retry_after(), Some("1"));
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

    let operation_b = submit(&fixture, &consumer, fixture.alice(), "operation-b-j3", 3);
    assert_eq!(operation_b.status, 200, "{:?}", operation_b.body);
    let operation_b_retry = submit(&fixture, &consumer, fixture.alice(), "operation-b-j3", 3);
    assert_eq!(operation_b_retry.status, 200);
    assert_eq!(operation_b.body, operation_b_retry.body);

    let operation_c = submit(&fixture, &consumer, fixture.alice(), "operation-c-j3", 3);
    assert_eq!(operation_c.status, 200, "{:?}", operation_c.body);

    fixture.restart_process();
    let operation_a_after_restart =
        submit(&fixture, &consumer, fixture.alice(), "operation-a-j3", 3);
    let operation_b_after_restart =
        submit(&fixture, &consumer, fixture.alice(), "operation-b-j3", 3);
    let operation_c_after_restart =
        submit(&fixture, &consumer, fixture.alice(), "operation-c-j3", 3);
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
    let unauthorized_body =
        serde_json::to_vec(&typed_claim(fixture.alice(), "unauthorized-j4", 3)).unwrap();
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
        submit(
            &fixture,
            "not-a-token",
            fixture.alice(),
            "malformed-token",
            3
        )
        .status,
        401
    );
    assert_eq!(
        request(
            &fixture.address,
            "POST",
            "/api/v1/contribution/typed-claims",
            Some(&consumer),
            Some(
                &serde_json::to_vec(&typed_claim(fixture.alice(), "missing-header-j4", 3)).unwrap()
            ),
        )
        .unwrap()
        .status,
        400
    );

    assert_eq!(
        submit(
            &fixture,
            &consumer,
            fixture.alice(),
            "epoch-established-j4",
            3
        )
        .status,
        200
    );
    assert_eq!(
        submit_with_epoch(&fixture, &consumer, fixture.alice(), "stale-j4", 3, 9).status,
        409
    );
    let accepted = submit(&fixture, &consumer, fixture.alice(), "accepted-j4", 3);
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
    let accepted = submit(&source, &consumer, source.alice(), "restore-a-j6", 3);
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
        handles: BTreeMap::new(),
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

    let restored_retry = submit(
        &restored,
        &restored_consumer,
        restored.alice(),
        "restore-a-j6",
        3,
    );
    assert_eq!(restored_retry.status, 200, "{:?}", restored_retry.body);
    assert_eq!(restored_retry.body, accepted.body);
    assert_eq!(
        submit(
            &restored,
            &restored_consumer,
            restored.alice(),
            "restore-a-j6",
            4
        )
        .status,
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
    let source_retry = submit(&source, &consumer, source.alice(), "restore-a-j6", 3);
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
