#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "process_support/mod.rs"]
mod support;

use std::{
    collections::BTreeSet,
    io::Write as _,
    net::TcpStream,
    thread,
    time::{Duration, Instant},
};

use ed25519_dalek::Signer;
use ratahq_api::consumer::{
    BODY_READ_TIMEOUT, MAX_CLIENT_BODIES, MAX_CLIENT_BYTES, MAX_COMMAND_BODY_BYTES,
    MAX_PUBLIC_BODIES, MAX_STATUS_BODY_BYTES, MAX_SUBJECT_BODY_BYTES, MAX_TOKEN_BODY_BYTES,
};
use ratahq_service::client_auth::CLIENT_ASSERTION_TYPE;
use serde_json::{Value, json};

use support::{
    Fixture, HttpResponse, JOURNEY_LOCK, PUBLIC_ISSUER, RawRequestHeaders, access_token, base64url,
    hex, idempotency, jwt, lifecycle_event, manage_client, onboard, onboard_second, raw_request,
    raw_request_with_expected_epoch, request, request_with_idempotency, signing_key, submit,
    submit_lifecycle, typed_claim,
};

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

fn exchange_assertion(address: &str, client: &str, assertion: &str) -> HttpResponse {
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
    let claim = submit(
        &fixture,
        &consumer,
        fixture.alice(),
        "boundary-claim-shape",
        3,
    );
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
        &format!("/api/v1/passport/subjects/{}/projection?owner_presentation_grant_id=owner-grant-process-001&purpose=living_record&recipient=kegiatan-process&period_starts_at_unix_seconds=1767225600&period_ends_at_unix_seconds=1798761599", fixture.alice()),
        Some(&consumer),
        None,
    )
    .unwrap();
    assert_eq!(projection.status, 200, "{}", value(&projection));
    assert_eq!(value(&projection)["subject"], fixture.alice());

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
    let first = submit(&fixture, &consumer, fixture.alice(), "same-request-idem", 3);
    let same = submit(&fixture, &consumer, fixture.alice(), "same-request-idem", 3);
    assert_eq!(first.body, same.body);
    let changed = submit(&fixture, &consumer, fixture.alice(), "same-request-idem", 4);
    assert_problem(&changed, 409, "idempotency-conflict");
    fixture.restart_process();
    let after_restart = submit(&fixture, &consumer, fixture.alice(), "same-request-idem", 3);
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
    let parallel_body =
        serde_json::to_vec(&typed_claim(fixture.alice(), "parallel-twenty", 3)).unwrap();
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
            &exchange_assertion(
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
    let first_operation = submit(
        &fixture,
        &consumer,
        fixture.alice(),
        "auth-first-operation",
        3,
    );
    let second_operation = submit(&fixture, &second, fixture.bob(), "auth-second-operation", 3);
    let first_shared_key = submit(
        &fixture,
        &consumer,
        fixture.alice(),
        "different-client-shared-key",
        3,
    );
    let second_shared_key = submit(
        &fixture,
        &second,
        fixture.bob(),
        "different-client-shared-key",
        3,
    );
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
        &submit(
            &fixture,
            &consumer,
            fixture.alice(),
            "old-token-after-rotation-boundary",
            3,
        ),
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
        &submit(
            &fixture,
            &rotated,
            fixture.alice(),
            "reused-after-disablement",
            3,
        ),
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

/// A request whose body stays one byte short of the length it declares.
fn unfinished(address: &str, path: &str, bearer: Option<&str>, sent: usize) -> TcpStream {
    let mut stream = TcpStream::connect(address).unwrap();
    let authorization = bearer.map_or(String::new(), |token| {
        format!("Authorization: Bearer {token}\r\n")
    });
    write!(
        stream,
        "POST {path} HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/json\r\n\
         {authorization}Content-Length: {}\r\n\r\n",
        sent + 1
    )
    .unwrap();
    stream.write_all(&vec![b' '; sent]).unwrap();
    stream
}

/// Hold `count` unfinished bodies on `path` and return once the server refuses another. Closed
/// connections of an earlier round may still have a place, so a few refused senders are replaced.
fn fill(
    address: &str,
    path: &str,
    bearer: Option<&str>,
    sent: usize,
    count: usize,
) -> Vec<TcpStream> {
    let mut held: Vec<_> = (0..count)
        .map(|_| unfinished(address, path, bearer, sent))
        .collect();
    while !is_full(address, path, bearer) {
        assert!(held.len() < count + count / 4, "{path} never became full");
        thread::sleep(Duration::from_millis(50));
        held.push(unfinished(address, path, bearer, sent));
    }
    held
}

fn is_full(address: &str, path: &str, bearer: Option<&str>) -> bool {
    let response = request(address, "POST", path, bearer, Some(b"{}")).unwrap();
    if response.status == 503 {
        assert_problem(&response, 503, "dependency-unavailable");
    }
    response.status == 503
}

/// Real sockets at the production limits: while every place for a body on the routes without a
/// token is taken, a client that already holds a token writes and reads, and one client cannot
/// take the places of another.
#[test]
fn boundary_full_body_rooms_leave_token_holders_theirs() {
    let _guard = JOURNEY_LOCK
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    let mut fixture = Fixture::start("boundary-body-rooms");
    let manager = access_token(&fixture.manager_token("rooms-manager"));
    assert_eq!(
        onboard(&fixture, &manager, "RoomsOnboardingKey__01").status,
        200
    );
    assert_eq!(
        onboard_second(&fixture, &manager, "RoomsOnboardingKey__02").status,
        200
    );
    let consumer = access_token(&fixture.consumer_token("rooms-consumer"));
    let second = access_token(&fixture.second_consumer_token("rooms-second"));
    let address = fixture.address.clone();
    let subject = fixture.alice().to_owned();
    let works = |key: &str, variant: u32| {
        let started = Instant::now();
        let written = submit(&fixture, &consumer, &subject, key, variant);
        assert_eq!(written.status, 200, "{}", value(&written));
        let read = request(&address, "GET", "/api/v1/access", Some(&consumer), None).unwrap();
        assert_eq!(read.status, 200, "{}", value(&read));
        assert!(started.elapsed() < Duration::from_secs(5));
    };
    let public = [
        ("/api/v1/token", MAX_TOKEN_BODY_BYTES),
        ("/api/v1/registration-status", MAX_STATUS_BODY_BYTES),
        ("/api/v1/subject/login", MAX_SUBJECT_BODY_BYTES),
    ];
    for (whole, key) in [(false, "rooms-by-number"), (true, "rooms-by-bytes")] {
        let started = Instant::now();
        let mut held = Vec::new();
        for (path, limit) in public {
            let sent = if whole { limit - 1 } else { 1 };
            held.extend(fill(&address, path, None, sent, MAX_PUBLIC_BODIES));
        }
        works(key, u32::from(whole));
        for (path, _) in public {
            assert!(is_full(&address, path, None), "{path} had room again");
        }
        assert!(
            started.elapsed() < BODY_READ_TIMEOUT,
            "the held bodies reached their deadline during the check"
        );
    }

    // One client fills its own share: large bodies by bytes, small ones by number.
    let path = "/api/v1/contribution/typed-claims";
    for (count, sent) in [
        (
            MAX_CLIENT_BYTES / 4 / MAX_COMMAND_BODY_BYTES,
            MAX_COMMAND_BODY_BYTES - 1,
        ),
        (MAX_CLIENT_BODIES / 4, 1),
    ] {
        let held = fill(&address, path, Some(&second), sent, count);
        works(&format!("rooms-beside-{count}"), 2);
        drop(held);
    }

    // A refused body is read to its end, so the sender always sees the refusal.
    for _ in 0..20 {
        let body = vec![b' '; MAX_COMMAND_BODY_BYTES];
        let refused = request(&address, "POST", path, Some("unknown"), Some(&body)).unwrap();
        assert_problem(&refused, 401, "invalid-token");
    }
    fixture.stop();
}
