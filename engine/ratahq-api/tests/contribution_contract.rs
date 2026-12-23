#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "consumer_boundary_http.rs"]
mod support;

use axum::{
    Router,
    body::Body,
    http::{StatusCode, header},
};
use ratahq_api::consumer::{ConsumerAppState, consumer_router};
use ratahq_service::IdentityMembershipProvisioning;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::OnceLock};
use tower::ServiceExt;

use support::{command_request, now, onboard, request, send, token};

static MEMBER_HANDLES: OnceLock<BTreeMap<String, String>> = OnceLock::new();

async fn app() -> Router {
    let mut service = support::initialized_service().await;
    let mut provisioned = BTreeMap::new();
    for (index, subject) in ["another-subject", "deliverer", "holder"]
        .iter()
        .enumerate()
    {
        let handle = service
            .commit(|service| {
                service.provision_identity_membership(IdentityMembershipProvisioning {
                    application: "application-http-consumer".to_owned(),
                    tenant: support::TENANT.to_owned(),
                    subject: (*subject).to_owned(),
                    participation_epoch: format!("epoch-http-seam-{index}"),
                    account_user: format!("user-{subject}"),
                })
            })
            .await
            .unwrap()
            .handle;
        provisioned.insert((*subject).to_owned(), handle);
    }
    if let Err(provisioned) = MEMBER_HANDLES.set(provisioned) {
        assert_eq!(MEMBER_HANDLES.get().unwrap(), &provisioned);
    }
    consumer_router(ConsumerAppState::new(service, "https://api.ratahq.test").unwrap())
}

fn subject_handle(subject: &str) -> &str {
    MEMBER_HANDLES
        .get()
        .expect("the seam fixture initializes member handles")
        .get(subject)
        .expect("unprovisioned seam subject")
}

fn role_claim() -> Value {
    json!({
        "signal_type": "community:accounted-role/v1",
        "category": "role",
        "intended_use": "living_record",
        "authority": "app",
        "subject": subject_handle("deliverer"),
        "actor": subject_handle("deliverer"),
        "recorded_at": "2026-09-01T10:00:00Z",
        "receipt": "receipt-role-one",
        "context_ref": "kegiatan-one",
        "role": "bendahara",
        "period": {"from": "2026-01-01T00:00:00Z", "to": "2026-09-30T00:00:00Z"},
        "evidence": ["example://reports/one", "example://approvals/one"],
        "entitlement": "memegang amanah bendahara",
        "vantage": "witnessed",
        "known_gaps": "off-app work not observed",
        "contest_path": "example://people/deliverer/cases/1",
        "sensitivity": "member-visible",
        "observed_at": "2026-09-01T10:00:00Z"
    })
}

fn reviewed_outcome_claim() -> Value {
    json!({
        "signal_type": "community:accountability-review/v1",
        "category": "reviewed_outcome",
        "intended_use": "living_record",
        "authority": "human",
        "subject": subject_handle("deliverer"),
        "actor": "accepter",
        "recorded_at": "2026-09-02T10:00:00Z",
        "receipt": "receipt-outcome-one",
        "context_ref": "kegiatan-one",
        "claim": "LPJ examined under the room rule",
        "outcome": "accepted",
        "criteria": "room-declared acceptance rule",
        "evidence": ["example://reports/one", "example://approvals/one"],
        "entitlement": "berhak menerima LPJ kegiatan",
        "vantage": "direct",
        "known_gaps": "off-app work not observed",
        "contest_path": "example://people/deliverer/cases/2",
        "sensitivity": "member-visible",
        "claimed_at": "2026-09-02T10:00:00Z"
    })
}

fn flow_outcome_claim() -> Value {
    json!({
        "signal_type": "collaboration:flow-outcome/v1",
        "category": "reviewed_outcome",
        "intended_use": "living_record",
        "authority": "app",
        "subject": subject_handle("holder"),
        "actor": subject_handle("holder"),
        "recorded_at": "2026-09-02T11:00:00Z",
        "receipt": "receipt-flow-one",
        "context_ref": "kegiatan-one",
        "claim": "procurement node completed",
        "outcome": "completed",
        "criteria": "node completion rule",
        "evidence": ["example://workflows/nodes/one"],
        "entitlement": "memegang amanah alur pengadaan",
        "vantage": "witnessed",
        "known_gaps": "off-app work not observed",
        "contest_path": "example://people/holder/cases/1",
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
        "owner-grant-contract-0001".parse().unwrap(),
    );
    request
}

fn dispute_event() -> Value {
    json!({
        "event": {
            "event_id": "event-contract-dispute",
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

async fn authenticated_fixture_app() -> (Router, String) {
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

    // The operator reads the same state for the application that filed the claim.
    let manager = token(&app, "client-http-management", "management-http-key", 11).await;
    let (status, _, managed) = send(
        &app,
        request(
            "GET",
            "/api/v1/management/applications/application-http-consumer/claims/receipt-role-one/dispute-state",
            Body::empty(),
            Some(&manager),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{managed}");
    assert_eq!(managed["state"], "disputed");

    let disputed_projection = format!(
        "/api/v1/passport/subjects/{}/projection?owner_presentation_grant_id=owner-grant-contract-0001&purpose=living_record&recipient=kegiatan-one&period_starts_at_unix_seconds=1767225600&period_ends_at_unix_seconds=1788480000",
        subject_handle("deliverer")
    );
    let (status, _, disputed_page) = send(
        &app,
        request("GET", &disputed_projection, Body::empty(), Some(&consumer)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{disputed_page}");
    let disputed_signal = disputed_page["signals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|signal| signal["claim"]["claim_id"] == "receipt-role-one")
        .expect("the disputed accounted-role signal remains visible");
    assert_eq!(disputed_signal["state"], "disputed");
    assert_eq!(
        disputed_page["counts_by_type"]["community:accounted-role/v1"]["active"],
        0
    );
    assert_eq!(
        disputed_page["counts_by_type"]["community:accounted-role/v1"]["disputed"],
        1
    );

    let mut revocation = event.clone();
    revocation["event"]["event_id"] = json!("event-contract-revocation");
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

    let isolated_projection = format!(
        "/api/v1/passport/subjects/{}/projection?owner_presentation_grant_id=owner-grant-contract-0001&purpose=living_record&recipient=kegiatan-one&period_starts_at_unix_seconds=1767225600&period_ends_at_unix_seconds=1788480000&limit=1",
        subject_handle("deliverer")
    );
    let (status, _, isolated_page) = send(
        &app,
        request(
            "GET",
            &isolated_projection,
            Body::empty(),
            Some(&second_consumer),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{isolated_page}");
    assert_eq!(isolated_page["code"], "membership-not-admitted");

    let entitlement_as_grant = format!(
        "/api/v1/passport/subjects/{}/projection?owner_presentation_grant_id=memegang%20amanah%20bendahara&purpose=living_record&recipient=kegiatan-one&period_starts_at_unix_seconds=1767225600&period_ends_at_unix_seconds=1788480000",
        subject_handle("deliverer")
    );
    let (status, _, entitlement_problem) = send(
        &app,
        request("GET", &entitlement_as_grant, Body::empty(), Some(&consumer)),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(entitlement_problem["code"], "owner-presentation-refused");

    let projection = format!(
        "/api/v1/passport/subjects/{}/projection?owner_presentation_grant_id=owner-grant-contract-0001&purpose=living_record&recipient=kegiatan-one&period_starts_at_unix_seconds=1767225600&period_ends_at_unix_seconds=1788480000",
        subject_handle("deliverer")
    );
    let (status, _, projection_body) = send(
        &app,
        request("GET", &projection, Body::empty(), Some(&consumer)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{projection_body}");
    let remaining = projection_body["signals"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(
        remaining
            .iter()
            .all(|signal| signal["claim"]["claim_id"] != "receipt-role-one"),
        "revoked accounted-role must not keep presentation credit: {projection_body}"
    );
    let outcome = remaining
        .iter()
        .find(|signal| signal["claim"]["claim_id"] == "receipt-outcome-one")
        .expect("the overlapping reviewed-outcome signal remains visible");
    assert_eq!(outcome["state"], "active");
    assert_eq!(outcome["claim"]["evidence_kind"], "reviewed-outcome");
    let platform_authority = format!(
        "tenant:{}/application:application-http-consumer",
        support::TENANT
    );
    assert_eq!(
        outcome["claim"]["envelope"]["protected_origin_attribution"],
        platform_authority.as_str()
    );
    assert_eq!(
        outcome["claim"]["envelope"]["witness_source"],
        "application-http-consumer"
    );
    assert_eq!(
        outcome["claim"]["envelope"]["accountable_operator"],
        platform_authority.as_str()
    );
    assert_eq!(remaining.len(), 1, "{projection_body}");
    assert_eq!(
        projection_body["counts_by_type"],
        json!({
            "community:accountability-review/v1": {"active": 1, "disputed": 0}
        })
    );
    assert!(projection_body["next_cursor"].is_null());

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
        "idempotency_key": "disable-contract-authority",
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

/// CLOSE-01 gap 2: header multiplicity is refused on its own. One valid bearer is authorized
/// and reaches the claim lookup; the same valid bearer presented twice is a token problem.
#[tokio::test]
async fn remediation_close_01_gap2_duplicate_valid_bearers_are_refused_while_one_is_authorized() {
    let (app, consumer) = authenticated_fixture_app().await;
    let path = "/api/v1/contribution/claims/receipt-gap2-absent/dispute-state";

    let (status, _, body) = send(&app, request("GET", path, Body::empty(), Some(&consumer))).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["code"], "claim-not-found");

    let mut duplicated = request("GET", path, Body::empty(), Some(&consumer));
    duplicated.headers_mut().append(
        header::AUTHORIZATION,
        format!("Bearer {consumer}").parse().unwrap(),
    );
    let (status, _, body) = send(&app, duplicated).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    assert_eq!(body["code"], "invalid-token");
    assert!(!body.to_string().contains(&consumer));
}

/// CLOSE-01 gap 3: a complete, otherwise valid typed-claim request that lacks only the
/// `expected-participation-epoch` header is refused by the epoch guard, and that refusal has no
/// durable effect: the claim stays absent and the same idempotency key still admits the
/// complete request afterwards.
#[tokio::test]
async fn remediation_close_01_gap3_typed_claim_missing_only_the_epoch_has_no_effect() {
    let (app, consumer) = authenticated_fixture_app().await;
    let key = "gap3-epoch-only";
    let dispute_state = "/api/v1/contribution/claims/receipt-outcome-one/dispute-state";

    let mut epoch_only_missing = claim_request(reviewed_outcome_claim(), &consumer, key, 1);
    assert!(
        epoch_only_missing
            .headers_mut()
            .remove("expected-participation-epoch")
            .is_some()
    );
    let (status, _, problem) = send(&app, epoch_only_missing).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{problem}");
    assert_eq!(problem["code"], "malformed-request");

    let (status, _, absent) = send(
        &app,
        request("GET", dispute_state, Body::empty(), Some(&consumer)),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{absent}");
    assert_eq!(absent["code"], "claim-not-found");

    let (status, _, admitted) = send(
        &app,
        claim_request(reviewed_outcome_claim(), &consumer, key, 1),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{admitted}");
    assert_eq!(admitted["result"]["claim_id"], "receipt-outcome-one");
    assert_eq!(admitted["result"]["state"], "active");
}

#[tokio::test]
async fn platform_signals_are_lossless_and_paginate_by_stable_claim_id() {
    let (app, consumer) = authenticated_fixture_app().await;

    let mut noncontract_claim = role_claim();
    noncontract_claim["consumer_action"] = json!("assign-role");
    let (status, _, malformed) = send(
        &app,
        claim_request(noncontract_claim, &consumer, "unknown-wire-field", 1),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{malformed}");
    assert_eq!(malformed["code"], "malformed-request");
    for field in [
        "evidence_kind",
        "protected_origin_attribution",
        "witness_source",
        "accountable_operator",
    ] {
        let mut forged = role_claim();
        forged[field] = json!("forged");
        let (status, _, malformed) = send(
            &app,
            claim_request(forged, &consumer, &format!("forged-{field}"), 1),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{field}: {malformed}");
        assert_eq!(malformed["code"], "malformed-request", "{field}");
    }

    let projection_query = format!(
        "/api/v1/passport/subjects/{}/projection?owner_presentation_grant_id=owner-grant-contract-0001&purpose=living_record&recipient=kegiatan-one&period_starts_at_unix_seconds=1767225600&period_ends_at_unix_seconds=1788480000",
        subject_handle("deliverer")
    );
    for limit in [0, 201] {
        let uri = format!("{projection_query}&limit={limit}");
        let (status, _, refused) =
            send(&app, request("GET", &uri, Body::empty(), Some(&consumer))).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{refused}");
        assert_eq!(refused["code"], "owner-presentation-refused");
    }

    let mut arbitrary_outcome = reviewed_outcome_claim();
    arbitrary_outcome["signal_type"] = json!("community:accountability-review/v9");
    arbitrary_outcome["receipt"] = json!("unprojected-arbitrary-outcome");
    arbitrary_outcome["subject"] = json!(subject_handle("another-subject"));
    arbitrary_outcome["outcome"] = json!("needs-revision");
    arbitrary_outcome["criteria"] = json!("reviewer-stated evidence sufficiency rule");
    let (status, _, admitted) = send(
        &app,
        claim_request(arbitrary_outcome, &consumer, "arbitrary-outcome", 1),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{admitted}");

    let mut unstaked_vouch = reviewed_outcome_claim();
    unstaked_vouch["signal_type"] = json!("volunteering:domain-vouch/v1");
    unstaked_vouch["category"] = json!("expert_voucher");
    unstaked_vouch["receipt"] = json!("unprojected-unstaked-vouch");
    unstaked_vouch["subject"] = json!(subject_handle("another-subject"));
    unstaked_vouch["domain"] = json!({"id": "community-mediation", "version": "2026-09"});
    unstaked_vouch["basis"] = json!("Direct review of the linked mediation record");
    let (status, _, admitted) = send(
        &app,
        claim_request(unstaked_vouch, &consumer, "unstaked-vouch", 1),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{admitted}");

    let mut observation = role_claim();
    observation["signal_type"] = json!("community:moderation-observation/v7");
    observation["category"] = json!("observation");
    observation["receipt"] = json!("signal-01-observation");
    observation["value"] = json!({
        "valence": -3,
        "stated_meaning": "participant reported that the exchange felt exclusionary"
    });
    observation["incentive_context"] = json!({
        "mechanisms": ["community-recognition", "moderator-review"],
        "description": "The platform disclosed both participation mechanisms."
    });
    observation.as_object_mut().unwrap().remove("role");

    let mut reaction = reviewed_outcome_claim();
    reaction["signal_type"] = json!("community:subjective-reaction/v2");
    reaction["category"] = json!("reaction");
    reaction["receipt"] = json!("signal-02-reaction");
    reaction["modifier"] = json!("negative");

    let mut self_declaration = reviewed_outcome_claim();
    self_declaration["signal_type"] = json!("learning:self-declared-skill/v1");
    self_declaration["category"] = json!("self_declaration");
    self_declaration["receipt"] = json!("signal-03-self");
    self_declaration["actor"] = self_declaration["subject"].clone();
    self_declaration["claim"] = json!("I can facilitate a retrospective in Bahasa Indonesia");

    let mut credential = role_claim();
    credential["signal_type"] = json!("learning:platform-course-credential/v4");
    credential["category"] = json!("credential");
    credential["receipt"] = json!("signal-04-credential");
    credential["claim"] = json!("Completed the platform's peer-mediation course");
    credential.as_object_mut().unwrap().remove("role");

    let mut interpretation = reviewed_outcome_claim();
    interpretation["signal_type"] = json!("collaboration:review-pattern-interpretation/v3");
    interpretation["category"] = json!("interpretation");
    interpretation["receipt"] = json!("signal-05-interpretation");
    interpretation["vantage"] = json!("inferred");
    interpretation["basis"] = json!("Declared comparison of three linked review records");
    interpretation["criteria"] =
        json!("Platform method revision 3; limited to this activity context");

    for (index, claim) in [
        observation,
        reaction,
        self_declaration,
        credential,
        interpretation,
    ]
    .into_iter()
    .enumerate()
    {
        let key = format!("platform-signal-{index:02}");
        let (status, _, admitted) = send(&app, claim_request(claim, &consumer, &key, 1)).await;
        assert_eq!(status, StatusCode::OK, "{admitted}");
    }

    let base = format!(
        "/api/v1/passport/subjects/{}/projection?owner_presentation_grant_id=owner-grant-contract-0001&purpose=living_record&recipient=kegiatan-one&period_starts_at_unix_seconds=1767225600&period_ends_at_unix_seconds=1788480000&limit=2",
        subject_handle("deliverer")
    );
    let (status, _, first) =
        send(&app, request("GET", &base, Body::empty(), Some(&consumer))).await;
    assert_eq!(status, StatusCode::OK, "{first}");
    assert_eq!(first["signals"].as_array().unwrap().len(), 2);
    assert_eq!(
        first["signals"][0]["claim"]["claim_id"],
        "signal-01-observation"
    );
    assert_eq!(
        first["signals"][1]["claim"]["claim_id"],
        "signal-02-reaction"
    );
    let second_cursor = first["next_cursor"].as_str().unwrap().to_owned();
    assert!(!second_cursor.is_empty());
    assert_eq!(first["signals"][0]["claim"]["value"]["valence"], -3);
    assert_eq!(
        first["signals"][0]["claim"]["incentive_context"]["mechanisms"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(first["counts_by_type"].as_object().unwrap().len(), 5);
    assert!(
        first["counts_by_type"]
            .as_object()
            .unwrap()
            .values()
            .all(|counts| counts["active"] == 1 && counts["disputed"] == 0)
    );

    let second_uri = format!("{base}&after_claim_id={second_cursor}");
    let (status, _, second) = send(
        &app,
        request("GET", &second_uri, Body::empty(), Some(&consumer)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{second}");
    assert_eq!(second["signals"].as_array().unwrap().len(), 2);
    assert_eq!(second["signals"][0]["claim"]["claim_id"], "signal-03-self");
    assert_eq!(
        second["signals"][1]["claim"]["claim_id"],
        "signal-04-credential"
    );
    let final_cursor = second["next_cursor"].as_str().unwrap().to_owned();
    assert!(!final_cursor.is_empty());

    let final_uri = format!("{base}&after_claim_id={final_cursor}");
    let (status, _, final_page) = send(
        &app,
        request("GET", &final_uri, Body::empty(), Some(&consumer)),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{final_page}");
    assert_eq!(final_page["signals"].as_array().unwrap().len(), 1);
    assert_eq!(
        final_page["signals"][0]["claim"]["claim_id"],
        "signal-05-interpretation"
    );
    assert!(final_page["next_cursor"].is_null());
    assert_eq!(final_page["counts_by_type"], first["counts_by_type"]);
    let platform_authority = format!(
        "tenant:{}/application:application-http-consumer",
        support::TENANT
    );
    let projected = [&first, &second, &final_page]
        .into_iter()
        .flat_map(|page| page["signals"].as_array().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(projected.len(), 5);
    for (claim_id, origin, evidence_kind) in [
        ("signal-01-observation", "app", "app-witnessed-activity"),
        ("signal-02-reaction", "human", "human-testimony"),
        ("signal-03-self", "human", "self-declared"),
        ("signal-04-credential", "app", "platform-issued-credential"),
        (
            "signal-05-interpretation",
            "human",
            "derived-interpretation",
        ),
    ] {
        let claim = &projected
            .iter()
            .find(|signal| signal["claim"]["claim_id"] == claim_id)
            .unwrap_or_else(|| panic!("{claim_id} is projected"))["claim"];
        assert_eq!(claim["origin"], origin, "{claim_id}");
        assert_eq!(claim["evidence_kind"], evidence_kind, "{claim_id}");
        assert_eq!(
            claim["envelope"]["protected_origin_attribution"],
            platform_authority.as_str(),
            "{claim_id}"
        );
        assert_eq!(
            claim["envelope"]["witness_source"], "application-http-consumer",
            "{claim_id}"
        );
        assert_eq!(
            claim["envelope"]["accountable_operator"],
            platform_authority.as_str(),
            "{claim_id}"
        );
    }
}

#[tokio::test]
async fn projection_requires_authorization_for_every_named_source() {
    let (app, consumer) = authenticated_fixture_app().await;
    let (status, _, receipt) = send(
        &app,
        claim_request(reviewed_outcome_claim(), &consumer, "source-consent", 1),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{receipt}");
    let base = format!(
        "/api/v1/passport/subjects/{}/projection?owner_presentation_grant_id=owner-grant-contract-0001&purpose=living_record&recipient=kegiatan-one&period_starts_at_unix_seconds=1767225600&period_ends_at_unix_seconds=1788480000",
        subject_handle("deliverer")
    );
    let (status, _, own_scope) =
        send(&app, request("GET", &base, Body::empty(), Some(&consumer))).await;
    assert_eq!(status, StatusCode::OK, "{own_scope}");
    assert_eq!(
        own_scope["signals"][0]["claim"]["claim_id"],
        "receipt-outcome-one"
    );

    // Caller authorization never licenses an additional source. Invalid selections
    // and absent foreign memberships must not silently fall back to the caller scope.
    for sources in [
        "",
        "application-http-consumer,,application-http-source",
        "application-http-source",
        "application-http-consumer,application-http-source",
        "a,a,a,a,a,a,a,a,a",
    ] {
        let (status, _, body) = send(
            &app,
            request(
                "GET",
                &format!("{base}&sources={sources}"),
                Body::empty(),
                Some(&consumer),
            ),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(body["code"], "owner-presentation-refused", "{body}");
    }
}
