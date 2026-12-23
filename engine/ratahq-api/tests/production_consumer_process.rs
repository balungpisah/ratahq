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
        fixture.bob(),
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

/// The operator's own access, renewed on the stopped server with the shipped command: the server
/// starts again on the same files, serves the later end, and lists the renewal in its history.
#[test]
fn process_proves_the_operator_renews_its_own_access_on_the_server() {
    let _guard = JOURNEY_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut fixture = Fixture::start("j9");
    let own_access = |fixture: &Fixture, jti: &str| {
        let manager = access_token(&fixture.manager_token(jti));
        let path = "/api/v1/management/clients";
        let listed = request(&fixture.address, "GET", path, Some(&manager), None).unwrap();
        assert_eq!(listed.status, 200, "{:?}", listed.body);
        let listed: Value = serde_json::from_slice(&listed.body).unwrap();
        let row = listed["clients"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["client_id"] == fixture.names.management_client.as_str())
            .unwrap();
        let end = row["access_ends_at_unix_seconds"].as_u64().unwrap();
        (end, row["renewal_due"].as_bool().unwrap(), manager)
    };
    let (first_end, due, _) = own_access(&fixture, "manager-j9-before");
    assert_eq!((first_end, due), (fixture.now + 3_600, true));
    // A command that writes refuses beside the running service, and the service keeps writing.
    let beside = fixture.run_offline(&["operator-access", "renew"]);
    assert!(!beside.status.success());
    let detail = String::from_utf8_lossy(&beside.stderr);
    assert!(
        detail.contains("another ratahq-api process is running on this database"),
        "{detail}"
    );
    assert_eq!(own_access(&fixture, "manager-j9-beside").0, first_end);
    fixture.stop();

    let renewed = fixture.run_offline(&["operator-access", "renew"]);
    assert!(renewed.status.success(), "{renewed:?}");
    let receipt: Value = serde_json::from_slice(&renewed.stdout).unwrap();
    assert_eq!(
        receipt["client_id"],
        fixture.names.management_client.as_str()
    );
    let end = receipt["access_ends_at_unix_seconds"].as_u64().unwrap();
    assert!(end >= fixture.now + 365 * 24 * 60 * 60, "{receipt}");
    // Renewed for a year, so it is not due again.
    let again = fixture.run_offline(&["operator-access", "renew"]);
    assert!(!again.status.success());
    let detail = String::from_utf8_lossy(&again.stderr);
    assert!(detail.contains("only in the 60 days before"), "{detail}");

    fixture.spawn();
    let (served_end, due, manager) = own_access(&fixture, "manager-j9-after");
    assert_eq!((served_end, due), (end, false));
    let path = "/api/v1/management/history?kind=client-renewed";
    let page = request(&fixture.address, "GET", path, Some(&manager), None).unwrap();
    assert_eq!(page.status, 200, "{:?}", page.body);
    let page: Value = serde_json::from_slice(&page.body).unwrap();
    assert!(
        page.to_string()
            .contains(receipt["operation_id"].as_str().unwrap()),
        "{page}"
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
    let mut source = Fixture::prepare("j6");
    let source_removals = source.enable_removals();
    source.launch();
    assert!(
        source_removals.is_file(),
        "the first start creates the list"
    );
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
    // A database with a history and no list: the list is lost, so the service does not open.
    let restored_removals = restored.enable_removals();
    let refused = restored.run_candidate(&restored.database_url);
    assert!(!refused.status.success());
    let stderr = String::from_utf8(refused.stderr).unwrap();
    assert!(
        stderr.contains("the removals list does not exist"),
        "{stderr}"
    );
    assert!(!restored_removals.exists());
    let created = restored.removals_init();
    assert!(
        created.status.success(),
        "{}",
        String::from_utf8_lossy(&created.stderr)
    );
    assert!(!restored.removals_init().status.success());
    fs::copy(&source_removals, &restored_removals).unwrap();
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

/// Wave 6 proof (`docs/plans/2026-11-10-platform-trust-api.md` §5): a platform feeds evidence
/// through the public route and reads live community and personal trust opinions; every number,
/// abstention and explanation entry equals an engine run on an engine input built by hand from
/// the same scenario, never through the service's mapping.
#[test]
fn process_proves_live_trust_opinions_match_an_independent_engine_run() {
    use trust_scenario::*;
    let _guard = JOURNEY_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut fixture = Fixture::prepare("j7");
    fixture.enable_evidence_custody(ATTESTATION_SECRET, GOVERNOR_SEED);
    let handles = seed_members(&fixture);
    let release = fixture.operator(
        &["trust-release", "sign"],
        "trust-release-content.json",
        &release_content(&fixture, &handles),
    );
    assert_eq!(release["schema_version"], "ratahq-trust-release/1");
    fixture.edit_config(|config| {
        config["contextual_evidence"] = json!({ "trust_releases": [release.clone()] });
    });
    fixture.spawn();

    let manager = access_token(&fixture.manager_token("manager-j7"));
    let onboarding = onboard(&fixture, &manager, "onboard-j7");
    assert_eq!(onboarding.status, 200, "{:?}", onboarding.body);
    let consumer = access_token(&fixture.consumer_token("consumer-j7"));

    for record in scenario(&fixture, &handles, false) {
        let response = post_evidence(&fixture, &consumer, &record);
        assert_eq!(
            response.status,
            200,
            "{}",
            String::from_utf8_lossy(&response.body)
        );
        assert_eq!(
            serde_json::from_slice::<Value>(&response.body).unwrap()["result"]["outcome"],
            "accepted"
        );
    }

    let missing_grant = opinion(
        &fixture,
        &consumer,
        &opinion_request(
            &fixture,
            &handles,
            None,
            "owner-grant-missing",
            TRUST_CONTEXT,
        ),
    );
    let missing_projection = request(
        &fixture.address,
        "GET",
        &format!(
            "/api/v1/passport/subjects/{}/projection?owner_presentation_grant_id=owner-grant-missing&purpose=standing_evidence&recipient={RECIPIENT}&period_starts_at_unix_seconds={}&period_ends_at_unix_seconds={}",
            handles["target"],
            fixture.now - 3_600,
            fixture.now + 3_600
        ),
        Some(&consumer),
        None,
    )
    .unwrap();
    assert_eq!(
        missing_grant.status,
        422,
        "{}",
        String::from_utf8_lossy(&missing_grant.body)
    );
    assert_eq!(missing_projection.status, missing_grant.status);
    let code = |response: &support::HttpResponse| {
        serde_json::from_slice::<Value>(&response.body).unwrap()["code"].clone()
    };
    assert_eq!(code(&missing_grant), "owner-presentation-refused");
    assert_eq!(code(&missing_projection), code(&missing_grant));

    let grant = register_grant(&fixture, &consumer, &handles["target"]);
    assert_eq!(
        grant.status,
        200,
        "{}",
        String::from_utf8_lossy(&grant.body)
    );

    let community_request = opinion_request(&fixture, &handles, None, GRANT, TRUST_CONTEXT);
    let community = opinion(&fixture, &consumer, &community_request);
    assert_eq!(
        community.status,
        200,
        "{}",
        String::from_utf8_lossy(&community.body)
    );
    let community_json: Value = serde_json::from_slice(&community.body).unwrap();
    assert_matches_engine(
        &community_json["result"],
        &independent(&fixture, &handles, false, None),
        "community",
    );
    assert_eq!(
        community_json["result"]["lineage"]["method_id"],
        "ratahq-evidence-flow-trust/1"
    );
    assert_eq!(
        community_json["result"]["lineage"]["release_digest"],
        release["content_digest"]
    );
    assert_eq!(
        community_json["result"]["lineage"]["parameter_digest"],
        // The digest covers the parameter set's own field order, not a re-sorted JSON map.
        json!(format!(
            "sha256:{}",
            sha256(
                &serde_json::to_vec(
                    &serde_json::from_value::<ratahq_engine::trust::parameters::TrustParameterSet>(
                        release["content"]["parameters"].clone()
                    )
                    .unwrap()
                )
                .unwrap()
            )
        ))
    );
    assert_eq!(community_json["result"]["disputed_excluded"], 0);
    assert_eq!(
        community_json["result"]["lineage"]["parameter_source"],
        "release"
    );
    assert!(
        community_json["result"]["lineage"]
            .get("parameter_set_id")
            .is_none()
    );
    let first_head = community_json["result"]["lineage"]["evidence_journal_head"]
        .as_u64()
        .unwrap();

    let personal = opinion(
        &fixture,
        &consumer,
        &opinion_request(
            &fixture,
            &handles,
            Some(&handles["viewer"]),
            GRANT,
            TRUST_CONTEXT,
        ),
    );
    assert_eq!(
        personal.status,
        200,
        "{}",
        String::from_utf8_lossy(&personal.body)
    );
    let personal_json: Value = serde_json::from_slice(&personal.body).unwrap();
    assert_matches_engine(
        &personal_json["result"],
        &independent(&fixture, &handles, false, Some("viewer")),
        "personal",
    );
    assert_eq!(personal_json["result"]["viewer"], json!(handles["viewer"]));

    // Same journal head, same release, no decay: the second read is the cached graph's answer.
    let again = opinion(&fixture, &consumer, &community_request);
    assert_eq!(again.status, 200);
    assert_eq!(again.body, community.body);

    let unreleased = opinion(
        &fixture,
        &consumer,
        &opinion_request(
            &fixture,
            &handles,
            None,
            GRANT,
            "context-process-unreleased",
        ),
    );
    assert_eq!(
        unreleased.status,
        200,
        "{}",
        String::from_utf8_lossy(&unreleased.body)
    );
    // A context without a release is served by the defaults (zero configuration); here the
    // platform never spoke as itself, so the community view abstains.
    let unreleased_json: Value = serde_json::from_slice(&unreleased.body).unwrap();
    assert_eq!(
        unreleased_json["result"]["abstentions"],
        json!(["no-platform-attestation"])
    );
    assert_zero_config_lineage(&unreleased_json["result"]["lineage"]);
    for withheld in [
        "favourable",
        "unfavourable",
        "expected",
        "lower_bound",
        "uncertainty",
        "band",
    ] {
        assert!(
            unreleased_json["result"].get(withheld).is_none(),
            "{withheld}"
        );
    }

    let extra = scenario(&fixture, &handles, true);
    let response = post_evidence(&fixture, &consumer, extra.last().unwrap());
    assert_eq!(
        response.status,
        200,
        "{}",
        String::from_utf8_lossy(&response.body)
    );
    let after = opinion(&fixture, &consumer, &community_request);
    assert_eq!(after.status, 200);
    let after_json: Value = serde_json::from_slice(&after.body).unwrap();
    assert!(
        after_json["result"]["lineage"]["evidence_journal_head"]
            .as_u64()
            .unwrap()
            > first_head
    );
    assert_ne!(
        after_json["result"]["favourable"],
        community_json["result"]["favourable"]
    );
    assert_matches_engine(
        &after_json["result"],
        &independent(&fixture, &handles, true, None),
        "community after one more record",
    );
    fixture.stop();
}

/// Wave 6d/6e proof (`docs/plans/2026-11-10-platform-trust-api.md` §4, zero configuration):
/// the server configuration names NO trust release, the custody bundle holds NO per-tenant
/// evidence entry (only the evidence master `init` writes), and NO continuity roster is
/// published. A platform is onboarded, adds its members through the membership route, learns its platform
/// handle from the route and feeds member and platform signals; without any restart it reads a
/// personal opinion at once, a community opinion that abstains `no-platform-attestation` until
/// the platform speaks as itself, and then a community opinion whose every number, abstention
/// and explanation entry equals an engine run on an input built by hand under the defaults
/// `ratahq-trust-defaults/1`, seeded at the platform handle, with every member `provisional`.
#[test]
fn process_proves_zero_configuration_trust_from_platform_and_member_signals() {
    use trust_scenario::*;
    let _guard = JOURNEY_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut fixture = Fixture::prepare("j8");
    fixture.enable_evidence_master(EVIDENCE_MASTER);
    let config: Value = serde_json::from_slice(&std::fs::read(&fixture.config).unwrap()).unwrap();
    assert!(
        config
            .pointer("/contextual_evidence/trust_releases")
            .is_none_or(|releases| releases.as_array().is_some_and(Vec::is_empty)),
        "the server configuration names no trust release: {config}"
    );
    let custody: Value = serde_json::from_slice(
        &std::fs::read(config["custody_bundle"]["path"].as_str().unwrap()).unwrap(),
    )
    .unwrap();
    assert!(
        custody.get("evidence").is_none() && custody.get("evidence_master").is_some(),
        "the custody bundle holds no per-tenant evidence entry, only the master"
    );
    fixture.spawn();
    let server = fixture.child.as_ref().unwrap().id();

    let manager = access_token(&fixture.manager_token("manager-j8"));
    let onboarding = onboard(&fixture, &manager, "onboard-j8");
    assert_eq!(onboarding.status, 200, "{:?}", onboarding.body);
    let consumer = access_token(&fixture.consumer_token("consumer-j8"));
    let handles = enrol_members(&fixture, &consumer);

    let route = request(
        &fixture.address,
        "GET",
        "/api/v1/evidence/platform-handle",
        Some(&consumer),
        None,
    )
    .unwrap();
    assert_eq!(
        route.status,
        200,
        "{}",
        String::from_utf8_lossy(&route.body)
    );
    let route: Value = serde_json::from_slice(&route.body).unwrap();
    let platform = route["result"]["platform_handle"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        route["result"],
        json!({
            "platform_handle": ratahq_contract::platform_handle(
                &fixture.names.tenant,
                &fixture.names.consumer_application
            ),
            "tenant_id": fixture.names.tenant,
            "application_id": fixture.names.consumer_application,
        })
    );
    assert!(!handles.values().any(|handle| *handle == platform));

    let post_all = |records: &[Record]| {
        for record in records {
            let response = post_evidence(&fixture, &consumer, record);
            assert_eq!(
                response.status,
                200,
                "{}",
                String::from_utf8_lossy(&response.body)
            );
            assert_eq!(
                serde_json::from_slice::<Value>(&response.body).unwrap()["result"]["outcome"],
                "accepted"
            );
        }
    };
    post_all(&zero_config_member_records(&fixture, &handles));
    let grant = register_grant(&fixture, &consumer, &handles["target"]);
    assert_eq!(
        grant.status,
        200,
        "{}",
        String::from_utf8_lossy(&grant.body)
    );

    let read = |viewer: Option<&str>| {
        let response = opinion(
            &fixture,
            &consumer,
            &opinion_request(&fixture, &handles, viewer, GRANT, TRUST_CONTEXT),
        );
        assert_eq!(
            response.status,
            200,
            "{}",
            String::from_utf8_lossy(&response.body)
        );
        serde_json::from_slice::<Value>(&response.body).unwrap()["result"].clone()
    };
    let community = read(None);
    assert_eq!(community["abstentions"], json!(["no-platform-attestation"]));
    for withheld in [
        "favourable",
        "unfavourable",
        "evidence",
        "expected",
        "lower_bound",
        "uncertainty",
        "band",
        "contributing_referees",
        "explanation",
    ] {
        assert!(community.get(withheld).is_none(), "{withheld}: {community}");
    }
    assert_zero_config_lineage(&community["lineage"]);
    let personal = read(Some(&handles["viewer"]));
    let now = personal["lineage"]["evaluated_at_unix_seconds"]
        .as_u64()
        .unwrap();
    assert_zero_config_lineage(&personal["lineage"]);
    assert_eq!(personal["abstentions"], json!([]), "{personal}");
    assert_matches_engine(
        &personal,
        &zero_config_independent(&fixture, &handles, &platform, false, Some("viewer"), now),
        "personal before the platform speaks",
    );

    post_all(&zero_config_platform_records(&fixture, &handles, &platform));
    let community = read(None);
    assert_zero_config_lineage(&community["lineage"]);
    assert_matches_engine(
        &community,
        &zero_config_independent(&fixture, &handles, &platform, true, None, now),
        "community under the defaults",
    );
    assert_eq!(community["abstentions"], json!([]), "{community}");
    assert_eq!(community["disputed_excluded"], 0);
    assert_eq!(
        community["explanation"]["referees"][0]["path"]["members"][0],
        json!(platform),
        "the community view is seeded at the platform handle"
    );
    let personal = read(Some(&handles["viewer"]));
    assert_matches_engine(
        &personal,
        &zero_config_independent(&fixture, &handles, &platform, true, Some("viewer"), now),
        "personal after the platform speaks",
    );

    let process = fixture.child.as_mut().unwrap();
    assert_eq!(
        process.id(),
        server,
        "no restart between onboarding and the answers"
    );
    assert!(
        process.try_wait().unwrap().is_none(),
        "the server is still the first one"
    );
    fixture.stop();
}

mod trust_scenario {
    //! The wave 6 process scenario and its independent engine construction.
    use std::collections::{BTreeMap, BTreeSet};

    use ed25519_dalek::Signer;
    use ratahq_engine::trust::{
        number::Interval64,
        request::{AreaRequest, Arithmetic, assess},
    };
    use ratahq_service::{
        ASSESSMENT_SCHEMA, AssessmentContent, AssessmentDirection, AssessmentId, AssessmentMeaning,
        AssessmentWire, ContextId, EvidenceContextRef, EvidenceEnvelope, EvidenceIdempotencyKey,
        EvidenceRecordRequest, EvidenceRetentionPolicy, MembershipHandle, OUTCOME_SCHEMA,
        ObservationOpportunityId, OutcomeContent, OutcomeId, OutcomeTypeId, OutcomeWire,
        PortabilityDefault, ProvenanceChannel, RESOLUTION_SCHEMA, RecordAuthorityDeclaration,
        RegisteredEventType, RegisteredPurposeId, ResolutionBearing, ResolutionContent,
        ResolutionId, ResolutionWire, RoomId, SubmittedEvidenceRecord, SubmittedProtectedReference,
        SubmittedProvenance, TYPED_INTERACTION_EVENT_SCHEMA, TypedInteractionEventContent,
        TypedInteractionEventWire, UpstreamFactId, VisibilityDefault, VocabularyPackId,
    };
    use ratahq_tenancy::domain::{ApplicationId, TenantId};
    use serde_json::{Value, json};

    use super::support::{
        Fixture, HttpResponse, request_with_command_headers, request_with_idempotency, sha256,
        signing_key,
    };

    pub(crate) const ATTESTATION_SECRET: [u8; 32] = [
        17, 48, 79, 110, 141, 172, 203, 234, 9, 40, 71, 102, 133, 164, 195, 226, 1, 32, 63, 94,
        125, 156, 187, 218, 249, 24, 55, 86, 117, 148, 179, 210,
    ];
    pub(crate) const GOVERNOR_SEED: [u8; 32] = [77; 32];
    pub(crate) const EVIDENCE_MASTER: [u8; 32] = [
        201, 14, 99, 180, 3, 66, 129, 192, 255, 62, 125, 188, 251, 58, 121, 184, 247, 54, 117, 180,
        243, 50, 113, 176, 239, 46, 109, 172, 235, 42, 105, 168,
    ];
    pub(crate) const TRUST_CONTEXT: &str = "context-process-trust";
    pub(crate) const GRANT: &str = "owner-grant-process-001";
    pub(crate) const RECIPIENT: &str = "recipient-process-trust";
    const MEMBERS: [&str; 6] = [
        "anchor-one",
        "anchor-two",
        "referee",
        "target",
        "viewer",
        "witness",
    ];
    /// The consumer client's registered workload key (`approved_package` seed 12).
    const CONSUMER_KEY_SEED: u8 = 12;

    /// Provision the six members and publish an established continuity roster for them
    /// through the trusted `seed` channel; returns the derived handles by role.
    pub(crate) fn seed_members(fixture: &Fixture) -> BTreeMap<&'static str, String> {
        seed(fixture, true)
    }

    /// Enrol every member through the workload route; no operator seed or roster is used.
    pub(crate) fn enrol_members(fixture: &Fixture, token: &str) -> BTreeMap<&'static str, String> {
        MEMBERS
            .iter()
            .map(|member| {
                let body = serde_json::to_vec(&json!({
                    "account_ref": format!("user-trust-{member}"),
                }))
                .unwrap();
                let response = request_with_idempotency(
                    &fixture.address,
                    "POST",
                    "/api/v1/memberships",
                    Some(token),
                    Some(&super::support::idempotency(&format!("enrol-{member}"))),
                    Some(&body),
                )
                .unwrap();
                assert_eq!(
                    response.status,
                    200,
                    "{}",
                    String::from_utf8_lossy(&response.body)
                );
                let result: Value = serde_json::from_slice(&response.body).unwrap();
                assert_eq!(result["result"]["state"], "unclaimed", "{result}");
                assert_eq!(result["result"]["created"], true, "{result}");
                let handle = result["result"]["membership_handle"]
                    .as_str()
                    .unwrap()
                    .to_owned();
                (*member, handle)
            })
            .collect()
    }

    fn seed(fixture: &Fixture, with_roster: bool) -> BTreeMap<&'static str, String> {
        let application = &fixture.names.consumer_application;
        let mut seed = json!({
            "memberships": MEMBERS.iter().map(|member| json!({
                "application": application,
                "tenant": fixture.names.tenant,
                "subject": format!("trust-{member}"),
                "participation_epoch": format!("epoch-trust-{member}"),
                "account_user": format!("user-trust-{member}"),
            })).collect::<Vec<_>>(),
        });
        if with_roster {
            seed["continuity_roster"] = json!({
                "tenant_id": fixture.names.tenant,
                "roster_version": 1,
                "entries": MEMBERS.iter().map(|member| json!({
                    "application": application,
                    "subject": format!("trust-{member}"),
                    "control_group_id": format!("control-{member}"),
                    "disposition": "established",
                })).collect::<Vec<_>>(),
            });
        }
        let receipt = fixture.operator(&["seed"], "trust-seed.json", &seed);
        assert_eq!(
            receipt["continuity_roster"].is_null(),
            !with_roster,
            "{receipt}"
        );
        let mut handles = BTreeMap::new();
        for record in receipt["memberships"].as_array().unwrap() {
            let subject = record["subject"].as_str().unwrap();
            let member = MEMBERS
                .iter()
                .find(|member| format!("trust-{member}") == subject)
                .unwrap();
            handles.insert(*member, record["handle"].as_str().unwrap().to_owned());
        }
        assert_eq!(handles.len(), MEMBERS.len(), "{receipt}");
        handles
    }

    /// The worked vector's parameters (`docs/plans/2026-11-10-trust-math-v2.md` §9), no decay.
    fn parameters() -> Value {
        let disabled = json!({"kind": "disabled"});
        json!({
            "restart": "1/2", "decay": "1", "depth": 2, "prior_weight": "2", "base_rate": "1/2",
            "judge_prior": "1/2", "judge_prior_weight": "2",
            "class_weights": {"outcome-verified": "1", "activity-attested": "1", "vouch": "1",
                "hearsay": "1", "interaction": "1"},
            "endorsement_weight": "1",
            "time_decay": {"outcome-verified": disabled, "activity-attested": disabled,
                "vouch": disabled, "hearsay": disabled, "interaction": disabled},
            "endorsement_decay": disabled,
            "area_mapping": [],
            "pair_cap": "1000000",
            "budgets": {"independent": "1", "common_control": "1", "provisional": "1"},
            "clip_cap": "1", "anchor_quorum": 1, "publication_floor": "0",
            "bands": {"weak": "1/2", "moderate": "2", "strong": "8"},
            "lower_tail": "1/20", "decimal_places": 4, "quantile_series_terms": 4096,
            "ceilings": {"members": 1000, "atoms": 1000, "edges": 1000, "seed_groups": 8}
        })
    }

    const ANCHORS: [(&str, &str); 2] = [
        ("anchor-one", "anchor-group-one"),
        ("anchor-two", "anchor-group-two"),
    ];

    pub(crate) fn release_content(
        fixture: &Fixture,
        handles: &BTreeMap<&'static str, String>,
    ) -> Value {
        json!({
            "tenant_id": fixture.names.tenant,
            "application_id": fixture.names.consumer_application,
            "context_id": TRUST_CONTEXT,
            "parameters": parameters(),
            "anchors": ANCHORS.iter().map(|(member, group)| json!({
                "membership_handle": handles[member],
                "anchor_group": group,
                "raw_weight": "1",
            })).collect::<Vec<_>>(),
            // The scenario's one resolution is the target's: it counts only from a verifier.
            "verifiers": [handles["target"]],
            "effective_at_unix_seconds": fixture.now - 60,
            "expires_at_unix_seconds": fixture.now + 3_600,
        })
    }

    fn local(fixture: &Fixture, id: &str) -> String {
        format!("{}:{id}", fixture.names.consumer_application)
    }

    fn delivery(id: &str) -> String {
        format!("trust_process_{}", id.replace('-', "_"))
            .chars()
            .chain(std::iter::repeat('_'))
            .take(30)
            .collect()
    }

    fn envelope(fixture: &Fixture, actor: &str, id: &str, occurred_at: u64) -> EvidenceEnvelope {
        EvidenceEnvelope {
            tenant_id: TenantId::new(fixture.names.tenant.clone()).unwrap(),
            application_id: ApplicationId::new(fixture.names.consumer_application.clone()).unwrap(),
            actor_handle: MembershipHandle::new(actor).unwrap(),
            idempotency_key: EvidenceIdempotencyKey::new(delivery(id)).unwrap(),
            key_epoch: 1,
            contexts: BTreeSet::from([EvidenceContextRef {
                context_id: ContextId::new(TRUST_CONTEXT).unwrap(),
                vocabulary_pack_id: VocabularyPackId::new("vocabulary-process").unwrap(),
                vocabulary_pack_version: 1,
            }]),
            visibility: VisibilityDefault::PurposeBoundRecipient,
            portability: PortabilityDefault::PortablePassportEvidence,
            occurred_at,
            expires_at: fixture.now + 86_400,
        }
    }

    fn signed<C: serde::Serialize>(content: &C) -> (String, String, String) {
        let bytes = serde_json::to_vec(content).unwrap();
        let signature = signing_key(CONSUMER_KEY_SEED).sign(&bytes).to_bytes();
        (
            format!("sha256:{}", sha256(&signature)),
            format!("sha256:{}", sha256(&bytes)),
            super::support::hex(&signature),
        )
    }

    fn submission(record: SubmittedEvidenceRecord, signature_hex: String) -> EvidenceRecordRequest {
        EvidenceRecordRequest {
            record,
            signature_hex,
            provenance: SubmittedProvenance {
                channel: ProvenanceChannel::ConsumerDeclaration,
                observation_opportunity_id: ObservationOpportunityId::new("opportunity-process")
                    .unwrap(),
            },
            authority: RecordAuthorityDeclaration {
                purposes: BTreeSet::from([RegisteredPurposeId::new("moderation").unwrap()]),
                conflicts: BTreeSet::new(),
                independence_dependencies: BTreeSet::new(),
            },
            protected_references: vec![SubmittedProtectedReference {
                content_sha256: format!("sha256:{}", sha256(b"platform-held content")),
            }],
            retention: EvidenceRetentionPolicy::RetainedUntilExpiry,
        }
    }

    /// One scenario record, as the platform sends it.
    pub(crate) struct Record {
        pub(crate) delivery: String,
        pub(crate) body: EvidenceRecordRequest,
    }

    fn assessment(
        fixture: &Fixture,
        id: &str,
        (actor, subject): (&str, &str),
        meaning: AssessmentMeaning,
        direction: AssessmentDirection,
        occurred_at: u64,
    ) -> Record {
        let content = AssessmentContent {
            assessment_id: AssessmentId::new(local(fixture, id)).unwrap(),
            envelope: envelope(fixture, actor, id, occurred_at),
            subject_handle: MembershipHandle::new(subject).unwrap(),
            meaning,
            direction,
            upstream_fact: UpstreamFactId::new(local(fixture, &format!("fact-{id}"))).unwrap(),
        };
        let (signature_sha256, content_digest, signature_hex) = signed(&content);
        Record {
            delivery: delivery(id),
            body: submission(
                SubmittedEvidenceRecord::Assessment {
                    wire: AssessmentWire {
                        schema_version: ASSESSMENT_SCHEMA.to_owned(),
                        content,
                        signature_sha256,
                        content_digest,
                    },
                },
                signature_hex,
            ),
        }
    }

    /// The scenario, with `t` = the fixture's start time:
    ///
    /// - anchor-one vouches for the referee (inferred capability, favourable);
    /// - anchor-two observes the referee; the witness records the outcome; the target, the
    ///   release's verifier, resolves it as corroborating;
    /// - the referee vouches for the target, observes the target (no resolution), and gives
    ///   one adverse vouch;
    /// - the viewer vouches for the referee;
    /// - anchor-one interacts with the target (typed interaction event);
    /// - `extra`: anchor-two then vouches for the target.
    pub(crate) fn scenario(
        fixture: &Fixture,
        handles: &BTreeMap<&'static str, String>,
        extra: bool,
    ) -> Vec<Record> {
        use AssessmentDirection::{Adverse, Favorable};
        use AssessmentMeaning::{InferredCapability, Observation};
        let h = |member: &str| handles[member].as_str();
        let t = fixture.now;
        let mut records = vec![
            assessment(
                fixture,
                "a1-r",
                (h("anchor-one"), h("referee")),
                InferredCapability,
                Favorable,
                t - 300,
            ),
            assessment(
                fixture,
                "a2-r",
                (h("anchor-two"), h("referee")),
                Observation,
                Favorable,
                t - 290,
            ),
        ];
        let outcome = OutcomeContent {
            outcome_id: OutcomeId::new(local(fixture, "o-a2-r")).unwrap(),
            envelope: envelope(fixture, h("witness"), "o-a2-r", t - 280),
            subject_handle: MembershipHandle::new(h("referee")).unwrap(),
            outcome_type: OutcomeTypeId::new("delivered").unwrap(),
            upstream_fact: UpstreamFactId::new(local(fixture, "fact-a2-r")).unwrap(),
            assessed_record: Some(AssessmentId::new(local(fixture, "a2-r")).unwrap()),
        };
        let (signature_sha256, content_digest, signature_hex) = signed(&outcome);
        records.push(Record {
            delivery: delivery("o-a2-r"),
            body: submission(
                SubmittedEvidenceRecord::Outcome {
                    wire: OutcomeWire {
                        schema_version: OUTCOME_SCHEMA.to_owned(),
                        content: outcome,
                        signature_sha256,
                        content_digest,
                    },
                },
                signature_hex,
            ),
        });
        let resolution = ResolutionContent {
            resolution_id: ResolutionId::new(local(fixture, "res-a2-r")).unwrap(),
            envelope: envelope(fixture, h("target"), "res-a2-r", t - 270),
            assessment_id: AssessmentId::new(local(fixture, "a2-r")).unwrap(),
            outcome_id: OutcomeId::new(local(fixture, "o-a2-r")).unwrap(),
            bearing: ResolutionBearing::Corroborates,
            finding_justification: "the delivery was independently confirmed".to_owned(),
        };
        let (signature_sha256, content_digest, signature_hex) = signed(&resolution);
        records.push(Record {
            delivery: delivery("res-a2-r"),
            body: submission(
                SubmittedEvidenceRecord::Resolution {
                    wire: ResolutionWire {
                        schema_version: RESOLUTION_SCHEMA.to_owned(),
                        content: resolution,
                        signature_sha256,
                        content_digest,
                    },
                },
                signature_hex,
            ),
        });
        records.extend([
            assessment(
                fixture,
                "r-t-1",
                (h("referee"), h("target")),
                InferredCapability,
                Favorable,
                t - 260,
            ),
            assessment(
                fixture,
                "r-t-2",
                (h("referee"), h("target")),
                Observation,
                Favorable,
                t - 250,
            ),
            assessment(
                fixture,
                "r-t-3",
                (h("referee"), h("target")),
                InferredCapability,
                Adverse,
                t - 240,
            ),
            assessment(
                fixture,
                "v-r",
                (h("viewer"), h("referee")),
                InferredCapability,
                Favorable,
                t - 230,
            ),
        ]);
        let event = TypedInteractionEventContent {
            event_id: ratahq_service::EventId::new(local(fixture, "e-a1-t")).unwrap(),
            envelope: envelope(fixture, h("anchor-one"), "e-a1-t", t - 220),
            subject_handle: MembershipHandle::new(h("target")).unwrap(),
            room_id: RoomId::new("room-process").unwrap(),
            event_type: RegisteredEventType::new("typed-vote").unwrap(),
            upstream_fact: UpstreamFactId::new(local(fixture, "fact-e-a1-t")).unwrap(),
        };
        let (signature_sha256, content_digest, signature_hex) = signed(&event);
        records.push(Record {
            delivery: delivery("e-a1-t"),
            body: submission(
                SubmittedEvidenceRecord::Event {
                    wire: TypedInteractionEventWire {
                        schema_version: TYPED_INTERACTION_EVENT_SCHEMA.to_owned(),
                        content: event,
                        signature_sha256,
                        content_digest,
                    },
                },
                signature_hex,
            ),
        });
        if extra {
            records.push(assessment(
                fixture,
                "a2-t",
                (h("anchor-two"), h("target")),
                InferredCapability,
                Favorable,
                t - 210,
            ));
        }
        records
    }

    pub(crate) fn post_evidence(fixture: &Fixture, token: &str, record: &Record) -> HttpResponse {
        request_with_idempotency(
            &fixture.address,
            "POST",
            "/api/v1/evidence/records",
            Some(token),
            Some(&record.delivery),
            Some(&serde_json::to_vec(&record.body).unwrap()),
        )
        .unwrap()
    }

    /// Registers the target's standalone owner-presentation grant (`GRANT`; the harness sends
    /// it as the `Owner-Presentation-Grant-Id` header).
    pub(crate) fn register_grant(fixture: &Fixture, token: &str, target: &str) -> HttpResponse {
        let body = json!({
            "subject": target,
            "purpose": "standing_evidence",
            "recipient": RECIPIENT,
            "period_starts_at_unix_seconds": fixture.now - 3_600,
            "period_ends_at_unix_seconds": fixture.now + 3_600,
            "expected_consent_revision": 0,
        });
        request_with_command_headers(
            &fixture.address,
            "POST",
            "/api/v1/passport/grants",
            Some(token),
            Some(&delivery("grant-target")),
            Some(1),
            Some(&serde_json::to_vec(&body).unwrap()),
        )
        .unwrap()
    }

    pub(crate) fn opinion_request(
        fixture: &Fixture,
        handles: &BTreeMap<&'static str, String>,
        viewer: Option<&str>,
        grant: &str,
        context: &str,
    ) -> Value {
        let mut body = json!({
            "subject": handles["target"],
            "context_id": context,
            "view": if viewer.is_some() { "personal" } else { "community" },
            "owner_presentation_grant_id": grant,
            "purpose": "standing_evidence",
            "recipient": RECIPIENT,
            "period": {
                "starts_at_unix_seconds": fixture.now - 3_600,
                "ends_at_unix_seconds": fixture.now + 3_600,
            },
            "explain": true,
        });
        if let Some(viewer) = viewer {
            body["viewer"] = json!(viewer);
        }
        body
    }

    pub(crate) fn opinion(fixture: &Fixture, token: &str, body: &Value) -> HttpResponse {
        super::request(
            &fixture.address,
            "POST",
            "/api/v1/passport/trust-opinion",
            Some(token),
            Some(&serde_json::to_vec(body).unwrap()),
        )
        .unwrap()
    }

    /// `u64` length then bytes for each field: the length-prefixed encoding the service's
    /// identifier rule names, written out here so the test does not call the service.
    fn length_prefixed(fields: &[&str]) -> Vec<u8> {
        let mut bytes = Vec::new();
        for field in fields {
            bytes.extend_from_slice(&(field.len() as u64).to_be_bytes());
            bytes.extend_from_slice(field.as_bytes());
        }
        bytes
    }

    fn mapped(prefix: &str, domain: &str, fields: &[&str]) -> String {
        let mut all = vec![domain];
        all.extend_from_slice(fields);
        format!("{prefix}-{}", sha256(&length_prefixed(&all)))
    }

    fn fact(application: &str, id: &str) -> String {
        mapped(
            "d",
            "ratahq-trust-dependency/1",
            &["upstream-fact", &format!("{application}:fact-{id}")],
        )
    }

    /// The engine input built by hand from the scenario, run through `ratahq_engine::trust`
    /// in the production number system. Members are the handles themselves (32 lowercase hex).
    pub(crate) fn independent(
        fixture: &Fixture,
        handles: &BTreeMap<&'static str, String>,
        extra: bool,
        viewer: Option<&str>,
    ) -> Value {
        let application = fixture.names.consumer_application.clone();
        let area = mapped("a", "ratahq-trust-area/1", &[TRUST_CONTEXT]);
        let mut roles: Vec<&str> = MEMBERS
            .iter()
            .copied()
            .filter(|member| *member != "witness")
            .collect();
        roles.sort_by(|left, right| handles[left].cmp(&handles[right]));
        let members: Vec<Value> = roles
            .iter()
            .map(|member| {
                json!({
                    "id": handles[member],
                    "budget_key": mapped("b", "ratahq-trust-budget/1", &[&format!("control-{member}")]),
                    "budget_class": "independent",
                })
            })
            .collect();
        let atom = |source: &str,
                    target: &str,
                    polarity: &str,
                    class: &str,
                    id: &str,
                    observed_at: u64| {
            json!({
                "source": handles[source], "target": handles[target], "area": area,
                "polarity": polarity, "class": class,
                "dependency": fact(&application, id), "observed_at": observed_at,
            })
        };
        let t = fixture.now;
        let mut atoms = vec![
            atom(
                "anchor-one",
                "referee",
                "favourable",
                "vouch",
                "a1-r",
                t - 300,
            ),
            atom(
                "anchor-two",
                "referee",
                "favourable",
                "outcome-verified",
                "a2-r",
                t - 290,
            ),
            atom("referee", "target", "favourable", "vouch", "r-t-1", t - 260),
            atom(
                "referee",
                "target",
                "favourable",
                "activity-attested",
                "r-t-2",
                t - 250,
            ),
            atom(
                "referee",
                "target",
                "unfavourable",
                "vouch",
                "r-t-3",
                t - 240,
            ),
            atom("viewer", "referee", "favourable", "vouch", "v-r", t - 230),
            atom(
                "anchor-one",
                "target",
                "favourable",
                "interaction",
                "e-a1-t",
                t - 220,
            ),
        ];
        if extra {
            atoms.push(atom(
                "anchor-two",
                "target",
                "favourable",
                "vouch",
                "a2-t",
                t - 210,
            ));
        }
        let view = match viewer {
            Some(viewer) => json!({"kind": "personal", "viewer": handles[viewer]}),
            None => {
                json!({"kind": "community", "anchors": ANCHORS.iter().map(|(member, group)| json!({
                "member": handles[member], "group": group, "raw_weight": "1",
            })).collect::<Vec<_>>()})
            }
        };
        let request: AreaRequest = serde_json::from_value(json!({
            "area": area,
            "now": u64::MAX,
            "parameters": parameters(),
            "evidence": {
                "members": members,
                "atoms": atoms,
                "judgements": [{
                    "assessor": handles["anchor-two"], "area": area, "outcome": "corroborated",
                    "dependency": fact(&application, "a2-r"),
                }],
            },
            "view": view,
            "targets": [handles["target"]],
        }))
        .unwrap();
        let assessment = assess::<Interval64>(&request, Arithmetic::Interval64, Some(16)).unwrap();
        let mut explanation = serde_json::to_value(&assessment.explanations.unwrap()[0]).unwrap();
        explanation.as_object_mut().unwrap().remove("target");
        json!({
            "opinion": serde_json::to_value(&assessment.opinions[0]).unwrap(),
            "explanation": explanation,
        })
    }

    /// `lineage` of a zero-configuration answer: the defaults, no release.
    pub(crate) fn assert_zero_config_lineage(lineage: &Value) {
        assert_eq!(lineage["method_id"], "ratahq-evidence-flow-trust/1");
        assert_eq!(lineage["parameter_source"], "default");
        assert_eq!(lineage["parameter_set_id"], "ratahq-trust-defaults/1");
        assert!(lineage.get("release_digest").is_none(), "{lineage}");
        let set: ratahq_engine::trust::parameters::TrustParameterSet =
            serde_json::from_value(default_parameters()).unwrap();
        assert_eq!(
            lineage["parameter_digest"],
            json!(format!(
                "sha256:{}",
                sha256(&serde_json::to_vec(&set).unwrap())
            ))
        );
        let bucket = 30 * 24 * 60 * 60;
        let evaluated = lineage["evaluated_at_unix_seconds"].as_u64().unwrap();
        assert_eq!(
            evaluated % bucket,
            bucket - 1,
            "the last second of a 30-day bucket"
        );
    }

    /// `ratahq-trust-defaults/1` as the design §4 table states it, written out by hand.
    fn default_parameters() -> Value {
        let monthly = |retention: &str| json!({"kind": "retention", "retention": retention, "bucket_seconds": 2_592_000});
        json!({
            "restart": "1/4", "decay": "1", "depth": 3, "prior_weight": "2", "base_rate": "1/2",
            "judge_prior": "1/4", "judge_prior_weight": "2",
            "class_weights": {"outcome-verified": "1", "activity-attested": "3/4", "vouch": "1/2",
                "hearsay": "1/8", "interaction": "1/20"},
            "endorsement_weight": "1/2",
            "time_decay": {"outcome-verified": monthly("17/18"), "activity-attested": monthly("17/18"),
                "vouch": monthly("17/18"), "hearsay": monthly("17/18"), "interaction": monthly("3/4")},
            "endorsement_decay": monthly("17/18"),
            "area_mapping": [],
            "pair_cap": "5",
            "budgets": {"independent": "1", "common_control": "1/2", "provisional": "1/4"},
            "clip_cap": "1", "anchor_quorum": 1, "publication_floor": "1/4",
            "bands": {"weak": "1/2", "moderate": "3", "strong": "10"},
            "lower_tail": "1/10", "decimal_places": 4, "quantile_series_terms": 4096,
            "ceilings": {"members": 200000, "atoms": 2000000, "edges": 2000000, "seed_groups": 64}
        })
    }

    fn outcome_record(
        fixture: &Fixture,
        id: &str,
        (actor, subject): (&str, &str),
        assessed: &str,
        occurred_at: u64,
    ) -> Record {
        let content = OutcomeContent {
            outcome_id: OutcomeId::new(local(fixture, id)).unwrap(),
            envelope: envelope(fixture, actor, id, occurred_at),
            subject_handle: MembershipHandle::new(subject).unwrap(),
            outcome_type: OutcomeTypeId::new("delivered").unwrap(),
            upstream_fact: UpstreamFactId::new(local(fixture, &format!("fact-{assessed}")))
                .unwrap(),
            assessed_record: Some(AssessmentId::new(local(fixture, assessed)).unwrap()),
        };
        let (signature_sha256, content_digest, signature_hex) = signed(&content);
        Record {
            delivery: delivery(id),
            body: submission(
                SubmittedEvidenceRecord::Outcome {
                    wire: OutcomeWire {
                        schema_version: OUTCOME_SCHEMA.to_owned(),
                        content,
                        signature_sha256,
                        content_digest,
                    },
                },
                signature_hex,
            ),
        }
    }

    fn resolution_record(
        fixture: &Fixture,
        id: &str,
        actor: &str,
        (assessment, outcome): (&str, &str),
        occurred_at: u64,
    ) -> Record {
        let content = ResolutionContent {
            resolution_id: ResolutionId::new(local(fixture, id)).unwrap(),
            envelope: envelope(fixture, actor, id, occurred_at),
            assessment_id: AssessmentId::new(local(fixture, assessment)).unwrap(),
            outcome_id: OutcomeId::new(local(fixture, outcome)).unwrap(),
            bearing: ResolutionBearing::Corroborates,
            finding_justification: "the platform confirmed the delivery".to_owned(),
        };
        let (signature_sha256, content_digest, signature_hex) = signed(&content);
        Record {
            delivery: delivery(id),
            body: submission(
                SubmittedEvidenceRecord::Resolution {
                    wire: ResolutionWire {
                        schema_version: RESOLUTION_SCHEMA.to_owned(),
                        content,
                        signature_sha256,
                        content_digest,
                    },
                },
                signature_hex,
            ),
        }
    }

    fn event_record(
        fixture: &Fixture,
        id: &str,
        (actor, subject): (&str, &str),
        occurred_at: u64,
    ) -> Record {
        let content = TypedInteractionEventContent {
            event_id: ratahq_service::EventId::new(local(fixture, id)).unwrap(),
            envelope: envelope(fixture, actor, id, occurred_at),
            subject_handle: MembershipHandle::new(subject).unwrap(),
            room_id: RoomId::new("room-process").unwrap(),
            event_type: RegisteredEventType::new("typed-vote").unwrap(),
            upstream_fact: UpstreamFactId::new(local(fixture, &format!("fact-{id}"))).unwrap(),
        };
        let (signature_sha256, content_digest, signature_hex) = signed(&content);
        Record {
            delivery: delivery(id),
            body: submission(
                SubmittedEvidenceRecord::Event {
                    wire: TypedInteractionEventWire {
                        schema_version: TYPED_INTERACTION_EVENT_SCHEMA.to_owned(),
                        content,
                        signature_sha256,
                        content_digest,
                    },
                },
                signature_hex,
            ),
        }
    }

    /// The members' own signals, with `t` = the fixture's start time:
    /// - the referee vouches for the target, observes the target (`z-r-t-2`, verified later by
    ///   the platform) and gives one adverse vouch;
    /// - the viewer vouches for the referee and observes the target;
    /// - the witness records the outcome of the referee's observation;
    /// - the viewer interacts with the target (typed interaction event).
    pub(crate) fn zero_config_member_records(
        fixture: &Fixture,
        handles: &BTreeMap<&'static str, String>,
    ) -> Vec<Record> {
        use AssessmentDirection::{Adverse, Favorable};
        use AssessmentMeaning::{InferredCapability, Observation};
        let h = |member: &str| handles[member].as_str();
        let t = fixture.now;
        vec![
            assessment(
                fixture,
                "z-r-t-1",
                (h("referee"), h("target")),
                InferredCapability,
                Favorable,
                t - 300,
            ),
            assessment(
                fixture,
                "z-r-t-2",
                (h("referee"), h("target")),
                Observation,
                Favorable,
                t - 290,
            ),
            assessment(
                fixture,
                "z-r-t-3",
                (h("referee"), h("target")),
                InferredCapability,
                Adverse,
                t - 280,
            ),
            assessment(
                fixture,
                "z-v-r",
                (h("viewer"), h("referee")),
                InferredCapability,
                Favorable,
                t - 270,
            ),
            assessment(
                fixture,
                "z-v-t",
                (h("viewer"), h("target")),
                Observation,
                Favorable,
                t - 260,
            ),
            outcome_record(
                fixture,
                "z-o-r-t-2",
                (h("witness"), h("target")),
                "z-r-t-2",
                t - 250,
            ),
            event_record(fixture, "z-e-v-t", (h("viewer"), h("target")), t - 240),
        ]
    }

    /// What the platform knows first-hand, as itself: the referee and the target each completed
    /// an order (observations), and the platform confirms the outcome of the referee's
    /// observation of the target (its resolution, the default verifier's).
    pub(crate) fn zero_config_platform_records(
        fixture: &Fixture,
        handles: &BTreeMap<&'static str, String>,
        platform: &str,
    ) -> Vec<Record> {
        use AssessmentDirection::Favorable;
        use AssessmentMeaning::Observation;
        let t = fixture.now;
        vec![
            assessment(
                fixture,
                "z-p-r",
                (platform, &handles["referee"]),
                Observation,
                Favorable,
                t - 230,
            ),
            assessment(
                fixture,
                "z-p-t",
                (platform, &handles["target"]),
                Observation,
                Favorable,
                t - 220,
            ),
            resolution_record(
                fixture,
                "z-res-r-t-2",
                platform,
                ("z-r-t-2", "z-o-r-t-2"),
                t - 210,
            ),
        ]
    }

    /// The zero-configuration engine input built by hand: members are the handles themselves;
    /// no roster is published, so every member is `provisional` with its own `n-` budget key
    /// (`ratahq-trust-provisional/1` over the handle); the platform handle is a member with its
    /// own `p-` budget key, independent; the community view is seeded at the platform handle
    /// alone (group `platform`, weight 1). Before the platform speaks (`spoke` false) the
    /// referee's observation is unverified.
    pub(crate) fn zero_config_independent(
        fixture: &Fixture,
        handles: &BTreeMap<&'static str, String>,
        platform: &str,
        spoke: bool,
        viewer: Option<&str>,
        now: u64,
    ) -> Value {
        let application = fixture.names.consumer_application.clone();
        let area = mapped("a", "ratahq-trust-area/1", &[TRUST_CONTEXT]);
        let mut members: Vec<Value> = ["referee", "target", "viewer"]
            .iter()
            .map(|member| {
                json!({
                    "id": handles[member],
                    "budget_key": mapped("n", "ratahq-trust-provisional/1", &[&handles[member]]),
                    "budget_class": "provisional",
                })
            })
            .collect();
        members.push(json!({
            "id": platform,
            "budget_key": mapped("p", "ratahq-trust-platform-budget/1", &[&application]),
            "budget_class": "independent",
        }));
        members.sort_by(|left, right| left["id"].as_str().cmp(&right["id"].as_str()));
        let handle = |member: &str| -> String {
            if member == "platform" {
                platform.to_owned()
            } else {
                handles[member].clone()
            }
        };
        let atom =
            |(source, target): (&str, &str), polarity: &str, class: &str, id: &str, at: u64| {
                json!({
                    "source": handle(source), "target": handle(target), "area": area,
                    "polarity": polarity, "class": class,
                    "dependency": fact(&application, id), "observed_at": at,
                })
            };
        let t = fixture.now;
        let verified = if spoke {
            "outcome-verified"
        } else {
            "activity-attested"
        };
        let mut atoms = vec![
            atom(
                ("referee", "target"),
                "favourable",
                "vouch",
                "z-r-t-1",
                t - 300,
            ),
            atom(
                ("referee", "target"),
                "favourable",
                verified,
                "z-r-t-2",
                t - 290,
            ),
            atom(
                ("referee", "target"),
                "unfavourable",
                "vouch",
                "z-r-t-3",
                t - 280,
            ),
            atom(
                ("viewer", "referee"),
                "favourable",
                "vouch",
                "z-v-r",
                t - 270,
            ),
            atom(
                ("viewer", "target"),
                "favourable",
                "activity-attested",
                "z-v-t",
                t - 260,
            ),
            atom(
                ("viewer", "target"),
                "favourable",
                "interaction",
                "z-e-v-t",
                t - 240,
            ),
        ];
        let mut judgements = Vec::new();
        if spoke {
            atoms.push(atom(
                ("platform", "referee"),
                "favourable",
                "outcome-verified",
                "z-p-r",
                t - 230,
            ));
            atoms.push(atom(
                ("platform", "target"),
                "favourable",
                "outcome-verified",
                "z-p-t",
                t - 220,
            ));
            judgements.push(json!({
                "assessor": handles["referee"], "area": area, "outcome": "corroborated",
                "dependency": fact(&application, "z-r-t-2"),
            }));
        }
        let view = match viewer {
            Some(viewer) => json!({"kind": "personal", "viewer": handles[viewer]}),
            None => json!({"kind": "community", "anchors": [
                {"member": platform, "group": "platform", "raw_weight": "1"}
            ]}),
        };
        let request: AreaRequest = serde_json::from_value(json!({
            "area": area,
            "now": now,
            "parameters": default_parameters(),
            "evidence": {"members": members, "atoms": atoms, "judgements": judgements},
            "view": view,
            "targets": [handles["target"]],
        }))
        .unwrap();
        let assessment = assess::<Interval64>(&request, Arithmetic::Interval64, Some(16)).unwrap();
        let mut explanation = serde_json::to_value(&assessment.explanations.unwrap()[0]).unwrap();
        explanation.as_object_mut().unwrap().remove("target");
        json!({
            "opinion": serde_json::to_value(&assessment.opinions[0]).unwrap(),
            "explanation": explanation,
        })
    }

    /// Every published number, abstention and explanation entry equals the engine's.
    pub(crate) fn assert_matches_engine(served: &Value, engine: &Value, label: &str) {
        let opinion = &engine["opinion"];
        assert_eq!(
            served["abstentions"], opinion["abstentions"],
            "{label}: abstentions"
        );
        assert_eq!(
            served["contributing_referees"], opinion["contributing_referees"],
            "{label}: contributing referees"
        );
        assert_eq!(
            served["distinct_dependencies"], opinion["distinct_dependencies"],
            "{label}: distinct dependencies"
        );
        let values = &opinion["values"];
        assert!(
            values.is_object(),
            "{label}: the scenario publishes values: {engine}"
        );
        for field in [
            "favourable",
            "unfavourable",
            "evidence",
            "expected",
            "lower_bound",
            "uncertainty",
            "band",
        ] {
            assert_eq!(served[field], values[field], "{label}: {field}");
        }
        let mut served_explanation = served["explanation"].clone();
        if let Some(referees) = served_explanation
            .get_mut("referees")
            .and_then(Value::as_array_mut)
        {
            for referee in referees {
                if let Some(object) = referee.as_object_mut() {
                    object.remove("is_platform");
                    if let Some(path) = object.get_mut("path").and_then(Value::as_object_mut) {
                        path.remove("is_platform");
                    }
                }
            }
        }
        assert_eq!(
            served_explanation, engine["explanation"],
            "{label}: explanation"
        );
    }
}
