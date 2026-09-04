#![allow(clippy::unwrap_used)]

#[path = "consumer_boundary_http.rs"]
mod support;

use axum::{Router, body::Body, http::StatusCode};
use serde_json::{Value, json};
use tower::ServiceExt;

use support::{app, command_request, now, onboard, request, send, token};

fn role_claim() -> Value {
    json!({
        "raya_act": "mandate_accounted",
        "rung": "role",
        "intended_use": "living_record",
        "authority": "app",
        "subject": "deliverer",
        "actor": "deliverer",
        "recorded_at": "2026-09-01T10:00:00Z",
        "receipt": "receipt-role-one",
        "context_ref": "kegiatan-one",
        "role": "bendahara",
        "period": {"from": "2026-01-01T00:00:00Z", "to": "2026-09-30T00:00:00Z"},
        "evidence": ["raya://laporan/one", "raya://pengesahan/one"],
        "entitlement": "memegang amanah bendahara",
        "vantage": "witnessed",
        "known_gaps": "off-app work not observed",
        "contest_path": "raya://orang/deliverer/amanah/case/1",
        "sensitivity": "member-visible",
        "observed_at": "2026-09-01T10:00:00Z"
    })
}

fn reviewed_outcome_claim() -> Value {
    json!({
        "raya_act": "accept_lpj",
        "rung": "reviewed_outcome",
        "intended_use": "living_record",
        "authority": "human",
        "subject": "deliverer",
        "actor": "accepter",
        "recorded_at": "2026-09-02T10:00:00Z",
        "receipt": "receipt-outcome-one",
        "context_ref": "kegiatan-one",
        "claim": "LPJ examined under the room rule",
        "outcome": "accepted",
        "evidence": ["raya://laporan/one", "raya://pengesahan/one"],
        "entitlement": "berhak menerima LPJ kegiatan",
        "vantage": "direct",
        "known_gaps": "off-app work not observed",
        "contest_path": "raya://orang/deliverer/amanah/case/2",
        "sensitivity": "member-visible",
        "claimed_at": "2026-09-02T10:00:00Z"
    })
}

fn flow_outcome_claim() -> Value {
    json!({
        "raya_act": "flow_outcome",
        "rung": "reviewed_outcome",
        "intended_use": "living_record",
        "authority": "app",
        "subject": "holder",
        "actor": "holder",
        "recorded_at": "2026-09-02T11:00:00Z",
        "receipt": "receipt-flow-one",
        "context_ref": "kegiatan-one",
        "claim": "procurement node completed",
        "outcome": "completed",
        "evidence": ["raya://flow/node/one"],
        "entitlement": "memegang amanah alur pengadaan",
        "vantage": "witnessed",
        "known_gaps": "off-app work not observed",
        "contest_path": "raya://orang/holder/amanah/case/1",
        "sensitivity": "member-visible",
        "observed_at": "2026-09-02T11:00:00Z"
    })
}

fn claim_request(body: Value, token: &str, key: &str, epoch: u64) -> axum::http::Request<Body> {
    let mut request = request(
        "POST",
        "/api/v1/contribution/typed-claims",
        body.to_string(),
        Some(token),
    );
    request.headers_mut().insert(
        "idempotency-key",
        format!("test_{key:_<22}").parse().unwrap(),
    );
    request.headers_mut().insert(
        "expected-participation-epoch",
        epoch.to_string().parse().unwrap(),
    );
    request.headers_mut().insert(
        "owner-presentation-grant-id",
        "owner-grant-raya-00001".parse().unwrap(),
    );
    request
}

fn dispute_event() -> Value {
    json!({
        "event": {
            "event_id": "event-raya-dispute",
            "target_claim_id": "receipt-role-one",
            "kind": "Dispute",
            "actor": "deliverer",
            "reason": "subject filed a case",
            "occurred_at_unix_seconds": 4,
            "replacement_claim_id": null
        }
    })
}

fn lifecycle_request(body: Value, token: &str, key: &str, epoch: u64) -> axum::http::Request<Body> {
    let mut request = request(
        "POST",
        "/api/v1/contribution/lifecycle-events",
        body.to_string(),
        Some(token),
    );
    request.headers_mut().insert(
        "idempotency-key",
        format!("test_{key:_<22}").parse().unwrap(),
    );
    request.headers_mut().insert(
        "expected-participation-epoch",
        epoch.to_string().parse().unwrap(),
    );
    request
}

async fn send_raw(app: &Router, request: axum::http::Request<Body>) -> (StatusCode, Vec<u8>) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    (status, bytes.to_vec())
}

const F1_AYU_REQUEST: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F1/request-ayu.json");
const F1_BIMA_REQUEST: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F1/request-bima.json");
const F2_REQUEST: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F2/request.json");
const F3_REQUEST: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F3/request.json");
const F4_VOUCH_REQUEST: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F4/request-vouch.json");
const F4_VERIFY_REQUEST: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F4/request-verify.json");
const F4_FINALITY_REQUEST: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F4/request-finality.json");
const F5_ROLE_REQUEST: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F5/request-role.json");
const F5_ACCEPT_LPJ_REQUEST: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F5/request-accept-lpj.json");
const F5_FLOW_OUTCOME_REQUEST: &[u8] = include_bytes!(
    "../../../api/production-consumer-v1/fixtures/raya/F5/request-flow-outcome.json"
);
const F6_DISPUTE_REQUEST: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F6/request-dispute.json");
const F6_REVOCATION_REQUEST: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F6/request-revocation.json");

const F1_AYU_RESPONSE: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F1/response-ayu.json");
const F1_BIMA_RESPONSE: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F1/response-bima.json");
const F2_RESPONSE: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F2/response.json");
const F3_RESPONSE: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F3/response.json");
const F4_VOUCH_RESPONSE: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F4/response-vouch.json");
const F4_VERIFY_RESPONSE: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F4/response-verify.json");
const F4_FINALITY_RESPONSE: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F4/response-finality.json");
const F4_STATE_RESPONSE: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F4/response-state.json");
const F5_ROLE_RESPONSE: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F5/response-role.json");
const F5_ACCEPT_LPJ_RESPONSE: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F5/response-accept-lpj.json");
const F5_FLOW_OUTCOME_RESPONSE: &[u8] = include_bytes!(
    "../../../api/production-consumer-v1/fixtures/raya/F5/response-flow-outcome.json"
);
const F6_DISPUTE_RESPONSE: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F6/response-dispute.json");
const F6_REVOCATION_RESPONSE: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F6/response-revocation.json");
const F6_STATE_RESPONSE: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F6/response-state.json");
const F8_RESPONSE: &[u8] =
    include_bytes!("../../../api/production-consumer-v1/fixtures/raya/F8/response.json");

const F1_TEST: &str =
    include_str!("../../../api/production-consumer-v1/fixtures/raya/F1/test.json");
const F2_TEST: &str =
    include_str!("../../../api/production-consumer-v1/fixtures/raya/F2/test.json");
const F3_TEST: &str =
    include_str!("../../../api/production-consumer-v1/fixtures/raya/F3/test.json");
const F4_TEST: &str =
    include_str!("../../../api/production-consumer-v1/fixtures/raya/F4/test.json");
const F5_TEST: &str =
    include_str!("../../../api/production-consumer-v1/fixtures/raya/F5/test.json");
const F6_TEST: &str =
    include_str!("../../../api/production-consumer-v1/fixtures/raya/F6/test.json");
const F7_TEST: &str =
    include_str!("../../../api/production-consumer-v1/fixtures/raya/F7/test.json");
const F8_TEST: &str =
    include_str!("../../../api/production-consumer-v1/fixtures/raya/F8/test.json");

fn fixture_metadata(source: &str) -> Value {
    serde_json::from_str(source).unwrap()
}

fn fixture_step(metadata: &Value, index: usize) -> &Value {
    &metadata["steps"][index]
}

fn request_from_fixture(
    step: &Value,
    body: Option<&'static [u8]>,
    token: &str,
) -> axum::http::Request<Body> {
    let mut request = request(
        step["method"].as_str().unwrap(),
        step["path"].as_str().unwrap(),
        body.map_or_else(Body::empty, Body::from),
        Some(token),
    );
    for (name, value) in step["headers"].as_object().unwrap() {
        if name == "Authorization" {
            continue;
        }
        request.headers_mut().insert(
            name.parse::<axum::http::HeaderName>().unwrap(),
            value.as_str().unwrap().parse().unwrap(),
        );
    }
    request
}

fn assert_fixture_response(actual: &Value, expected_bytes: &[u8]) {
    let expected: Value = serde_json::from_slice(expected_bytes).unwrap();
    let mut normalized = actual.clone();
    if let Some(operation_id) = normalized
        .pointer("/result/operation_id")
        .and_then(Value::as_str)
    {
        assert_eq!(
            operation_id.len(),
            64,
            "operation id must be 64 hex characters"
        );
        assert!(
            operation_id
                .bytes()
                .all(|byte| byte.is_ascii_digit() || matches!(byte, b'a'..=b'f')),
            "operation id must be lowercase hexadecimal"
        );
        normalized["result"]["operation_id"] = expected["result"]["operation_id"].clone();
    }
    assert_eq!(normalized, expected);
}

async fn execute_fixture_step(
    app: &Router,
    token: &str,
    step: &Value,
    body: Option<&'static [u8]>,
    expected_response: &[u8],
) -> Value {
    let (status, _, actual) = send(app, request_from_fixture(step, body, token)).await;
    assert_eq!(
        status.as_u16(),
        step["expected"]["status"].as_u64().unwrap() as u16,
        "{}: {actual}",
        step["name"].as_str().unwrap()
    );
    let expected_state = step["expected"]["state"].as_str().unwrap();
    if let Some(actual_state) = actual
        .pointer("/result/state")
        .or_else(|| actual.get("state"))
        .and_then(Value::as_str)
    {
        assert_eq!(actual_state, expected_state);
    } else {
        assert!(
            actual["coverage_states"]
                .as_array()
                .unwrap()
                .iter()
                .any(|state| state == expected_state)
        );
    }
    assert_fixture_response(&actual, expected_response);
    actual
}

async fn authenticated_raya_fixture_app() -> (Router, String) {
    let app = app().await;
    let manager = token(&app, "client-http-management", "management-http-key", 11).await;
    onboard(
        &app,
        &manager,
        "application-http-consumer",
        "client-http-consumer",
        12,
    )
    .await;
    let consumer = token(&app, "client-http-consumer", "consumer-http-key", 12).await;
    (app, consumer)
}

#[tokio::test]
async fn raya_fixtures_end_to_end() {
    let (app, consumer) = authenticated_raya_fixture_app().await;
    let f1 = fixture_metadata(F1_TEST);
    execute_fixture_step(
        &app,
        &consumer,
        fixture_step(&f1, 0),
        Some(F1_AYU_REQUEST),
        F1_AYU_RESPONSE,
    )
    .await;
    execute_fixture_step(
        &app,
        &consumer,
        fixture_step(&f1, 1),
        Some(F1_BIMA_REQUEST),
        F1_BIMA_RESPONSE,
    )
    .await;

    let f2 = fixture_metadata(F2_TEST);
    execute_fixture_step(
        &app,
        &consumer,
        fixture_step(&f2, 0),
        Some(F2_REQUEST),
        F2_RESPONSE,
    )
    .await;
    let f3 = fixture_metadata(F3_TEST);
    execute_fixture_step(
        &app,
        &consumer,
        fixture_step(&f3, 0),
        Some(F3_REQUEST),
        F3_RESPONSE,
    )
    .await;

    let f4 = fixture_metadata(F4_TEST);
    execute_fixture_step(
        &app,
        &consumer,
        fixture_step(&f4, 0),
        Some(F4_VOUCH_REQUEST),
        F4_VOUCH_RESPONSE,
    )
    .await;
    execute_fixture_step(
        &app,
        &consumer,
        fixture_step(&f4, 1),
        Some(F4_VERIFY_REQUEST),
        F4_VERIFY_RESPONSE,
    )
    .await;
    execute_fixture_step(
        &app,
        &consumer,
        fixture_step(&f4, 2),
        Some(F4_FINALITY_REQUEST),
        F4_FINALITY_RESPONSE,
    )
    .await;
    execute_fixture_step(
        &app,
        &consumer,
        fixture_step(&f4, 3),
        None,
        F4_STATE_RESPONSE,
    )
    .await;

    let f5 = fixture_metadata(F5_TEST);
    assert_eq!(f5["closed_loop_claims"].as_array().unwrap().len(), 2);
    execute_fixture_step(
        &app,
        &consumer,
        fixture_step(&f5, 0),
        Some(F5_ROLE_REQUEST),
        F5_ROLE_RESPONSE,
    )
    .await;
    execute_fixture_step(
        &app,
        &consumer,
        fixture_step(&f5, 1),
        Some(F5_ACCEPT_LPJ_REQUEST),
        F5_ACCEPT_LPJ_RESPONSE,
    )
    .await;
    execute_fixture_step(
        &app,
        &consumer,
        fixture_step(&f5, 2),
        Some(F5_FLOW_OUTCOME_REQUEST),
        F5_FLOW_OUTCOME_RESPONSE,
    )
    .await;

    let f8 = fixture_metadata(F8_TEST);
    let projection =
        execute_fixture_step(&app, &consumer, fixture_step(&f8, 0), None, F8_RESPONSE).await;
    for forbidden in ["score", "rating", "rank", "standing", "headline", "total"] {
        assert!(projection.get(forbidden).is_none());
    }
    for counts in projection["counts_by_domain"].as_object().unwrap().values() {
        assert_eq!(counts.as_object().unwrap().len(), 4);
        for field in ["affirmation", "attestation", "endorsement", "participation"] {
            assert!(counts.get(field).is_some());
        }
    }

    // F6 is an independent branch from the active F4 vouch. F4's verified Finality is terminal,
    // so replaying file_case after that terminal event would weaken the lifecycle contract.
    let (f6_app, f6_consumer) = authenticated_raya_fixture_app().await;
    let f6 = fixture_metadata(F6_TEST);
    execute_fixture_step(
        &f6_app,
        &f6_consumer,
        fixture_step(&f6, 0),
        Some(F4_VOUCH_REQUEST),
        F4_VOUCH_RESPONSE,
    )
    .await;
    execute_fixture_step(
        &f6_app,
        &f6_consumer,
        fixture_step(&f6, 1),
        Some(F6_DISPUTE_REQUEST),
        F6_DISPUTE_RESPONSE,
    )
    .await;
    execute_fixture_step(
        &f6_app,
        &f6_consumer,
        fixture_step(&f6, 2),
        Some(F6_REVOCATION_REQUEST),
        F6_REVOCATION_RESPONSE,
    )
    .await;
    execute_fixture_step(
        &f6_app,
        &f6_consumer,
        fixture_step(&f6, 3),
        None,
        F6_STATE_RESPONSE,
    )
    .await;

    // F7 has no submission body and no submission step. A fresh authenticated authority context
    // proves that the upstream-refused receipt was never visible to RataHQ.
    let (f7_app, f7_consumer) = authenticated_raya_fixture_app().await;
    let f7 = fixture_metadata(F7_TEST);
    assert_eq!(f7["expected_claim_submissions"], 0);
    assert!(f7["steps"].as_array().unwrap().is_empty());
    let probe = &f7["absence_probe"];
    let (status, _, absent) = send(&f7_app, request_from_fixture(probe, None, &f7_consumer)).await;
    assert_eq!(
        status.as_u16(),
        probe["expected"]["status"].as_u64().unwrap() as u16
    );
    assert_eq!(absent["code"], probe["expected"]["code"]);
}

#[tokio::test]
async fn wire_ceremony() {
    let app = app().await;
    let manager = token(&app, "client-http-management", "management-http-key", 11).await;
    onboard(
        &app,
        &manager,
        "application-http-consumer",
        "client-http-consumer",
        12,
    )
    .await;
    let consumer = token(&app, "client-http-consumer", "consumer-http-key", 12).await;
    onboard(
        &app,
        &manager,
        "application-http-second",
        "client-http-second",
        14,
    )
    .await;
    let second_consumer = token(&app, "client-http-second", "consumer-http-second-key", 14).await;

    let (status, _, wrong_scope) = send(
        &app,
        claim_request(role_claim(), &manager, "manager-scope-refused", 1),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(wrong_scope["code"], "access_token_scope_insufficient");
    let (status, _, invalid_token) = send(
        &app,
        claim_request(role_claim(), "not-a-token", "invalid-token-refused", 1),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(invalid_token["code"], "invalid-token");

    let role = role_claim();
    let (status, first_bytes) = send_raw(
        &app,
        claim_request(role.clone(), &consumer, "role-wire-one", 1),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let role_result: Value = serde_json::from_slice(&first_bytes).unwrap();
    assert_eq!(role_result["result"]["claim_id"], "receipt-role-one");
    assert_eq!(role_result["result"]["state"], "active");
    let (status, retry_bytes) = send_raw(
        &app,
        claim_request(role.clone(), &consumer, "role-wire-one", 1),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first_bytes, retry_bytes, "retry bytes must be identical");

    let (status, _, epoch_problem) = send(
        &app,
        claim_request(role.clone(), &consumer, "role-wire-epoch", 2),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(epoch_problem["code"], "participation-epoch-mismatch");

    let mut divergent = role;
    divergent["known_gaps"] = json!("different bytes");
    let (status, _, conflict) = send(
        &app,
        claim_request(divergent, &consumer, "role-wire-one", 1),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(conflict["code"], "idempotency-conflict");

    let (status, _, reviewed) = send(
        &app,
        claim_request(reviewed_outcome_claim(), &consumer, "reviewed-wire-one", 1),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{reviewed}");
    assert_eq!(reviewed["result"]["claim_id"], "receipt-outcome-one");

    let (status, _, flow) = send(
        &app,
        claim_request(flow_outcome_claim(), &consumer, "flow-wire-one", 1),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{flow}");
    assert_eq!(flow["result"]["claim_id"], "receipt-flow-one");

    let mut open_review = reviewed_outcome_claim();
    open_review["authority"] = json!("app");
    let (status, _, open_problem) = send(
        &app,
        claim_request(open_review, &consumer, "open-review-refused", 1),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(open_problem["code"], "typed-claim-invalid");

    let mut submitted_counts = reviewed_outcome_claim();
    submitted_counts["affirmative"] = json!(4);
    submitted_counts["adverse"] = json!(1);
    let (status, _, problem) = send(
        &app,
        claim_request(submitted_counts, &consumer, "count-wire-refused", 1),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(problem["code"], "malformed-request");

    let event = dispute_event();
    let (status, first_event_bytes) = send_raw(
        &app,
        lifecycle_request(event.clone(), &consumer, "event-wire-one", 1),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, event_retry_bytes) = send_raw(
        &app,
        lifecycle_request(event.clone(), &consumer, "event-wire-one", 1),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first_event_bytes, event_retry_bytes);

    let mut divergent_event = event.clone();
    divergent_event["event"]["reason"] = json!("different bytes");
    let (status, _, event_conflict) = send(
        &app,
        lifecycle_request(divergent_event, &consumer, "event-wire-one", 1),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(event_conflict["code"], "idempotency-conflict");

    let (status, _, event_epoch_problem) = send(
        &app,
        lifecycle_request(dispute_event(), &consumer, "event-wire-epoch", 2),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(event_epoch_problem["code"], "participation-epoch-mismatch");

    let (status, _, state) = send(
        &app,
        request(
            "GET",
            "/api/v1/contribution/claims/receipt-role-one/dispute-state",
            Body::empty(),
            Some(&consumer),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{state}");
    assert_eq!(state["state"], "disputed");

    let mut revocation = event.clone();
    revocation["event"]["event_id"] = json!("event-raya-revocation");
    revocation["event"]["kind"] = json!("Revocation");
    revocation["event"]["reason"] = json!("review found the claim void");
    let (status, _, revoked) = send(
        &app,
        lifecycle_request(revocation, &consumer, "event-wire-revoke", 1),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{revoked}");
    assert_eq!(revoked["result"]["state"], "revoked");

    let (status, retry_after_transition_bytes) = send_raw(
        &app,
        lifecycle_request(event.clone(), &consumer, "event-wire-one", 1),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        first_event_bytes, retry_after_transition_bytes,
        "later lifecycle transitions must not rewrite an earlier admission receipt"
    );

    let (status, retry_after_lifecycle_bytes) = send_raw(
        &app,
        claim_request(role_claim(), &consumer, "role-wire-one", 1),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        first_bytes, retry_after_lifecycle_bytes,
        "lifecycle changes must not rewrite the original command receipt"
    );

    let (status, _, isolated) = send(
        &app,
        request(
            "GET",
            "/api/v1/contribution/claims/receipt-role-one/dispute-state",
            Body::empty(),
            Some(&second_consumer),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(isolated["code"], "claim-not-found");

    let entitlement_as_grant = "/api/v1/passport/subjects/deliverer/projection?owner_presentation_grant_id=memegang%20amanah%20bendahara&purpose=living_record&recipient=kegiatan-one&period_starts_at_unix_seconds=1767225600&period_ends_at_unix_seconds=1788480000";
    let (status, _, entitlement_problem) = send(
        &app,
        request("GET", entitlement_as_grant, Body::empty(), Some(&consumer)),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(entitlement_problem["code"], "owner-presentation-refused");

    let projection = "/api/v1/passport/subjects/deliverer/projection?owner_presentation_grant_id=owner-grant-raya-00001&purpose=living_record&recipient=kegiatan-one&period_starts_at_unix_seconds=1767225600&period_ends_at_unix_seconds=1788480000";
    let (status, _, projection_body) = send(
        &app,
        request("GET", projection, Body::empty(), Some(&consumer)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{projection_body}");
    assert!(projection_body.get("score").is_none());

    let missing_epoch = request(
        "POST",
        "/api/v1/contribution/typed-claims",
        reviewed_outcome_claim().to_string(),
        Some(&consumer),
    );
    let (status, _, missing_epoch_problem) = send(&app, missing_epoch).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(missing_epoch_problem["code"], "malformed-request");

    let mut lifecycle_missing_epoch = request(
        "POST",
        "/api/v1/contribution/lifecycle-events",
        event.to_string(),
        Some(&consumer),
    );
    lifecycle_missing_epoch.headers_mut().insert(
        "idempotency-key",
        "missing_lifecycle_epoch".parse().unwrap(),
    );
    let (status, _, missing_lifecycle_epoch_problem) = send(&app, lifecycle_missing_epoch).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(missing_lifecycle_epoch_problem["code"], "malformed-request");

    let mut missing_owner_grant = request(
        "POST",
        "/api/v1/contribution/typed-claims",
        reviewed_outcome_claim().to_string(),
        Some(&consumer),
    );
    missing_owner_grant
        .headers_mut()
        .insert("idempotency-key", "missing_owner_grant_01".parse().unwrap());
    missing_owner_grant
        .headers_mut()
        .insert("expected-participation-epoch", "1".parse().unwrap());
    let (status, _, missing_owner_problem) = send(&app, missing_owner_grant).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(missing_owner_problem["code"], "malformed-request");

    for retired in [
        "/api/v1/trust/operations",
        "/api/v1/trust/operations/aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ] {
        let (status, _, body) = send(&app, request("POST", retired, "{}", Some(&consumer))).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    }

    let disable = json!({
        "idempotency_key": "disable-raya-authority",
        "created_at_unix_seconds": now(),
        "expected_client_epoch": 1,
        "expected_key_epoch": 1,
        "expected_grant_epoch": 1,
        "action": {"action": "disable-authority"}
    });
    let (status, _, disabled) = send(
        &app,
        command_request(
            "/api/v1/management/clients/client-http-consumer/lifecycle",
            disable,
            &manager,
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{disabled}");
    let (status, _, revoked) = send(
        &app,
        request(
            "GET",
            "/api/v1/contribution/claims/receipt-role-one/dispute-state",
            Body::empty(),
            Some(&consumer),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(revoked["code"], "workload_authority_revoked");
}
