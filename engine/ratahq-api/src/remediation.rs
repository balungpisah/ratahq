#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, Request, StatusCode, header},
};
use serde_json::{Value, json};
use tower::ServiceExt;

use crate::{
    consumer::{ConsumerAppState, SERVICE_LOCK_WAIT, consumer_router},
    test_support::{
        MANAGEMENT_CLIENT, PUBLIC_ISSUER, VALID_PASSPORT_QUERY, assertion, command_request,
        exchange_token, initialized_service_at, request, send,
    },
};

const ORIGIN: u64 = 1_700_000_000;

fn clock(at: u64) -> Arc<AtomicU64> {
    Arc::new(AtomicU64::new(at))
}

async fn app_with_clock(
    unix_now: Arc<AtomicU64>,
    lock_wait: Duration,
) -> (Router, ConsumerAppState<ratahq_store::InMemoryStore>) {
    let service = initialized_service_at(ORIGIN).await;
    let state = ConsumerAppState::for_test(service, PUBLIC_ISSUER, unix_now, lock_wait).unwrap();
    (consumer_router(state.clone()), state)
}

async fn dispatch_after_queued_clock_advance(
    state: &ConsumerAppState<ratahq_store::InMemoryStore>,
    app: Router,
    request: Request<Body>,
    clock: &AtomicU64,
    next_now: u64,
) -> (StatusCode, HeaderMap, Value) {
    let held = Arc::clone(state.shared_service());
    let guard = held.lock().await;
    let task = tokio::spawn(async move { app.oneshot(request).await });
    // Lets the handler queue behind the held lock. On a slow machine it may queue only after the
    // clock moves: that run checks less, but the expected answer is the same, so it cannot fail.
    tokio::time::sleep(Duration::from_millis(200)).await;
    clock.store(next_now, Ordering::SeqCst);
    drop(guard);
    let response = tokio::time::timeout(Duration::from_secs(15), task)
        .await
        .expect("queued handler did not finish")
        .expect("handler task panicked")
        .expect("router");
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

#[tokio::test]
async fn remediation_sec_04_queued_expired_assertion_is_refused_on_token_exchange() {
    let unix_now = clock(ORIGIN);
    let (app, state) = app_with_clock(Arc::clone(&unix_now), SERVICE_LOCK_WAIT).await;
    let body = json!({
        "client_id": MANAGEMENT_CLIENT,
        "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
        "client_assertion": assertion(MANAGEMENT_CLIENT, "management-http-key", 11, ORIGIN, 120),
    });
    let (status, _, response) = dispatch_after_queued_clock_advance(
        &state,
        app,
        request("POST", "/api/v1/token", body.to_string(), None),
        unix_now.as_ref(),
        ORIGIN + 121,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{response}");
    assert_eq!(response["code"], "invalid-client");
    assert!(response.get("access_token").is_none());
}

#[tokio::test]
async fn remediation_sec_04_queued_expired_token_is_refused_on_write() {
    let unix_now = clock(ORIGIN);
    let (app, state) = app_with_clock(Arc::clone(&unix_now), SERVICE_LOCK_WAIT).await;
    let token = exchange_token(&app, ORIGIN).await;
    let body = json!({
        "created_at_unix_seconds": ORIGIN,
        "application_id": "application-http-consumer"
    });
    let (status, _, response) = dispatch_after_queued_clock_advance(
        &state,
        app,
        command_request(
            "/api/v1/management/applications",
            body,
            &token,
            "test_queued_write_key_____",
        ),
        unix_now.as_ref(),
        ORIGIN + 601,
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{response}");
    assert_eq!(response["code"], "invalid-token");
    assert!(response.get("result").is_none());
}

#[tokio::test]
async fn remediation_sec_04_queued_forward_clock_does_not_false_alarm_rollback() {
    let unix_now = clock(ORIGIN);
    let (app, state) = app_with_clock(Arc::clone(&unix_now), SERVICE_LOCK_WAIT).await;
    let token = exchange_token(&app, ORIGIN).await;
    let body = json!({
        "created_at_unix_seconds": ORIGIN,
        "application_id": "application-http-consumer"
    });
    let (status, _, response) = dispatch_after_queued_clock_advance(
        &state,
        app.clone(),
        command_request(
            "/api/v1/management/applications",
            body,
            &token,
            "test_queued_forward_clock__",
        ),
        unix_now.as_ref(),
        ORIGIN + 5,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    let operation_id = response["result"]["operation_id"]
        .as_str()
        .expect("onboarding must return an operation id");
    let (status, _, second) = send(
        &app,
        request(
            "GET",
            &format!("/api/v1/management/operations/{operation_id}"),
            Body::empty(),
            Some(&token),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{second}");
}

#[tokio::test]
async fn remediation_sec_04_lock_wait_deadline_refuses_without_effect() {
    let unix_now = clock(ORIGIN);
    let (app, state) = app_with_clock(Arc::clone(&unix_now), Duration::from_millis(80)).await;
    let token = exchange_token(&app, ORIGIN).await;
    let held = Arc::clone(state.shared_service());
    let guard = held.lock().await;
    let body = json!({
        "created_at_unix_seconds": ORIGIN,
        "application_id": "application-http-consumer"
    });
    let request = command_request(
        "/api/v1/management/applications",
        body,
        &token,
        "test_lock_wait_deadline_____",
    );
    let task = tokio::spawn(async move { app.clone().oneshot(request).await });
    let response = tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .expect("deadline did not fire")
        .expect("handler task panicked")
        .expect("router");
    drop(guard);
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 64 * 1024)
        .await
        .unwrap();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert_eq!(body["code"], "dependency-unavailable");
}

fn problem_envelope(status: StatusCode, headers: &HeaderMap, body: &Value, code: &str) {
    assert_eq!(headers[header::CONTENT_TYPE], "application/problem+json");
    assert_eq!(status.as_u16(), body["status"]);
    assert_eq!(body["code"], code);
    let request_id = body["request_id"].as_str().unwrap();
    assert!(request_id.starts_with("rqh-"), "{request_id}");
    assert_eq!(headers["x-request-id"], request_id);
}

#[tokio::test]
async fn remediation_sec_12_missing_malformed_duplicate_and_invalid_query_are_problem_json() {
    let service = initialized_service_at(ORIGIN).await;
    let app = consumer_router(ConsumerAppState::new(service, PUBLIC_ISSUER).unwrap());
    let bearer = "dummy-token-for-extractor-only";
    let path = "/api/v1/passport/subjects/alice/projection";
    let cases = [
        (
            "missing",
            format!("{path}?purpose=living_record"),
            "malformed-request",
        ),
        (
            "malformed",
            format!(
                "{path}?owner_presentation_grant_id=owner-grant-test-00001&purpose=living_record&recipient=kegiatan-one&period_starts_at_unix_seconds=not-a-number&period_ends_at_unix_seconds=1788480000"
            ),
            "malformed-request",
        ),
        (
            "duplicate",
            format!("{path}?{VALID_PASSPORT_QUERY}&purpose=safety"),
            "malformed-request",
        ),
        (
            "duplicate-same-value",
            format!("{path}?{VALID_PASSPORT_QUERY}&purpose=living_record"),
            "malformed-request",
        ),
        (
            "duplicate-encoded-key",
            format!("{path}?{VALID_PASSPORT_QUERY}&pur%70ose=safety"),
            "malformed-request",
        ),
        (
            "invalid-encoding",
            format!(
                "{path}?owner_presentation_grant_id=owner-grant-test-00001&purpose=living_record&recipient=kegiatan-one&period_starts_at_unix_seconds=%zz&period_ends_at_unix_seconds=1"
            ),
            "malformed-request",
        ),
        (
            "truncated-percent",
            format!(
                "{path}?owner_presentation_grant_id=owner-grant-test-00001&purpose=%&recipient=kegiatan-one&period_starts_at_unix_seconds=1&period_ends_at_unix_seconds=2"
            ),
            "malformed-request",
        ),
        (
            "unknown-field",
            format!("{path}?{VALID_PASSPORT_QUERY}&not_a_field=1"),
            "malformed-request",
        ),
        (
            "overflow-limit",
            format!("{path}?{VALID_PASSPORT_QUERY}&limit=65536"),
            "malformed-request",
        ),
        (
            "invalid-purpose",
            format!(
                "{path}?owner_presentation_grant_id=owner-grant-test-00001&purpose=not_a_purpose&recipient=kegiatan-one&period_starts_at_unix_seconds=1&period_ends_at_unix_seconds=2"
            ),
            "malformed-request",
        ),
    ];
    for (label, uri, code) in cases {
        let (status, headers, body) =
            send(&app, request("GET", &uri, Body::empty(), Some(bearer))).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{label}: {body}");
        problem_envelope(status, &headers, &body, code);
        assert_ne!(
            body["code"], "invalid-token",
            "{label} invoked the service: {body}"
        );
    }
}

#[tokio::test]
async fn remediation_sec_12_duplicate_query_fields_are_refused_not_last_wins() {
    let service = initialized_service_at(ORIGIN).await;
    let app = consumer_router(ConsumerAppState::new(service, PUBLIC_ISSUER).unwrap());
    let bearer = "dummy-token-for-extractor-only";
    let uri =
        format!("/api/v1/passport/subjects/alice/projection?{VALID_PASSPORT_QUERY}&purpose=safety");
    let (status, headers, body) =
        send(&app, request("GET", &uri, Body::empty(), Some(bearer))).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    problem_envelope(status, &headers, &body, "malformed-request");
    assert!(
        body["detail"]
            .as_str()
            .is_some_and(|detail| detail.contains("purpose") && detail.contains("exactly once")),
        "{body}"
    );
}

#[tokio::test]
async fn remediation_sec_12_valid_query_still_reaches_the_service() {
    let unix_now = clock(ORIGIN);
    let (app, _) = app_with_clock(Arc::clone(&unix_now), SERVICE_LOCK_WAIT).await;
    let token = exchange_token(&app, ORIGIN).await;
    let uri = format!("/api/v1/passport/subjects/alice/projection?{VALID_PASSPORT_QUERY}");
    let (status, headers, body) =
        send(&app, request("GET", &uri, Body::empty(), Some(&token))).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "{body}");
    problem_envelope(status, &headers, &body, "access_token_scope_insufficient");
}

/// Caller-controlled rejection text (a huge unknown JSON key or query key) must stay a bounded
/// 400 malformed-request rather than overflowing the problem projection into a 500.
#[tokio::test]
async fn huge_unknown_keys_are_bounded_malformed_requests() {
    let service = initialized_service_at(ORIGIN).await;
    let app = consumer_router(ConsumerAppState::new(service, PUBLIC_ISSUER).unwrap());
    let bearer = "dummy-token-for-extractor-only";
    let huge_key = "k".repeat(100 * 1024);
    let mut body = serde_json::Map::new();
    body.insert(huge_key.clone(), json!(1));
    let json_request = command_request(
        "/api/v1/management/applications",
        Value::Object(body),
        bearer,
        "huge-unknown-json-key-0001",
    );
    let query_key = "q".repeat(40 * 1024);
    let query_request = request(
        "GET",
        &format!("/api/v1/passport/subjects/alice/projection?{VALID_PASSPORT_QUERY}&{query_key}=1"),
        Body::empty(),
        Some(bearer),
    );
    for (label, request) in [("json", json_request), ("query", query_request)] {
        let (status, headers, body) = send(&app, request).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{label}: {body}");
        problem_envelope(status, &headers, &body, "malformed-request");
        assert!(
            body.to_string().len() < 2 * 1024,
            "{label}: problem body must stay bounded"
        );
    }
}

/// Unauthenticated token exchanges beyond the in-process admission bound are refused with the
/// registered 429 problem instead of queueing on the owning-service mutex.
#[tokio::test]
async fn token_exchanges_beyond_the_admission_bound_are_refused_429() {
    let (app, state) = app_with_clock(clock(ORIGIN), SERVICE_LOCK_WAIT).await;
    let permits = state.token_exchange_permits();
    let held = Arc::clone(&permits)
        .try_acquire_many_owned(crate::consumer::MAX_CONCURRENT_TOKEN_EXCHANGES as u32)
        .unwrap();
    let body = json!({
        "client_id": MANAGEMENT_CLIENT,
        "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
        "client_assertion": assertion(MANAGEMENT_CLIENT, "management-http-key", 11, ORIGIN, 120),
    });
    let (status, headers, problem) = send(
        &app,
        request("POST", "/api/v1/token", body.to_string(), None),
    )
    .await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS, "{problem}");
    problem_envelope(
        status,
        &headers,
        &problem,
        "access-token-capacity-exhausted",
    );
    drop(held);
    // The refused request consumed nothing: the same assertion now exchanges.
    let (status, _, response) = send(
        &app,
        request("POST", "/api/v1/token", body.to_string(), None),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{response}");
    assert_eq!(
        permits.available_permits(),
        crate::consumer::MAX_CONCURRENT_TOKEN_EXCHANGES
    );
}

/// Forged assertions are refused on the published authority: they take no exchange permit and do
/// not wait for the service lock, so a client that sends as many as there are permits while a
/// commit holds the lock does not turn a registered client away.
#[tokio::test]
async fn forged_assertions_do_not_take_the_exchange_permits() {
    let (app, state) = app_with_clock(clock(ORIGIN), SERVICE_LOCK_WAIT).await;
    let permits = state.token_exchange_permits();
    let all = crate::consumer::MAX_CONCURRENT_TOKEN_EXCHANGES;
    let exchange = |seed| {
        let app = app.clone();
        let body = json!({
            "client_id": MANAGEMENT_CLIENT,
            "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
            "client_assertion":
                assertion(MANAGEMENT_CLIENT, "management-http-key", seed, ORIGIN, 120),
        });
        async move {
            send(
                &app,
                request("POST", "/api/v1/token", body.to_string(), None),
            )
            .await
        }
    };
    let service = Arc::clone(state.shared_service());
    let commit = service.lock().await;
    let mut forged: Vec<_> = (0..all).map(|_| tokio::spawn(exchange(12))).collect();
    until(|| {
        permits.available_permits() == 0 || forged.iter().all(tokio::task::JoinHandle::is_finished)
    })
    .await;
    let genuine = tokio::spawn(exchange(11));
    until(|| genuine.is_finished() || permits.available_permits() < all).await;
    let refused_before_the_commit_ended = forged.iter().filter(|one| one.is_finished()).count();
    drop(commit);
    let (status, _, body) = genuine.await.unwrap();
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(refused_before_the_commit_ended, all);
    for one in forged.drain(..) {
        let (status, headers, problem) = one.await.unwrap();
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{problem}");
        problem_envelope(status, &headers, &problem, "invalid-client");
    }
}

/// Let the other tasks run until `reached`.
async fn until(mut reached: impl FnMut() -> bool) {
    tokio::time::timeout(Duration::from_secs(15), async {
        while !reached() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the expected state was not reached");
}

/// Beyond the process-wide in-flight bound, a request is shed at once as a registered 503 rather
/// than queued; the bound is released when requests finish.
#[tokio::test]
async fn requests_beyond_the_in_flight_bound_are_shed_503() {
    let (app, state) = app_with_clock(clock(ORIGIN), SERVICE_LOCK_WAIT).await;
    let permits = state.in_flight_permits();
    let held = Arc::clone(&permits)
        .try_acquire_many_owned(crate::consumer::MAX_IN_FLIGHT_REQUESTS as u32)
        .unwrap();
    let path = "/api/v1/contribution/claims/claim-x/dispute-state";
    let (status, headers, body) = send(
        &app,
        request(
            "GET",
            path,
            Body::empty(),
            Some("dummy-token-for-extractor-only"),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    problem_envelope(status, &headers, &body, "dependency-unavailable");
    drop(held);
    let (status, headers, body) = send(
        &app,
        request(
            "GET",
            path,
            Body::empty(),
            Some("dummy-token-for-extractor-only"),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");
    problem_envelope(status, &headers, &body, "invalid-token");
    assert_eq!(
        permits.available_permits(),
        crate::consumer::MAX_IN_FLIGHT_REQUESTS
    );
}

/// A request that cannot complete within the request bound (here: queued behind a held service
/// lock whose own wait is far longer) is ended as a registered 503 at the bound.
#[tokio::test]
async fn stalled_requests_end_at_the_request_timeout() {
    let service = initialized_service_at(ORIGIN).await;
    let state =
        ConsumerAppState::for_test(service, PUBLIC_ISSUER, clock(ORIGIN), SERVICE_LOCK_WAIT)
            .unwrap()
            .with_request_timeout(Duration::from_millis(200));
    let app = consumer_router(state.clone());
    let held = Arc::clone(state.shared_service());
    let guard = held.lock().await;
    let started = std::time::Instant::now();
    let (status, headers, body) = tokio::time::timeout(
        Duration::from_secs(15),
        send(
            &app,
            request(
                "POST",
                "/api/v1/token",
                json!({
                    "client_id": MANAGEMENT_CLIENT,
                    "client_assertion_type": "urn:ietf:params:oauth:client-assertion-type:jwt-bearer",
                    "client_assertion": assertion(MANAGEMENT_CLIENT, "management-http-key", 11, ORIGIN, 120),
                }).to_string(),
                None,
            ),
        ),
    )
    .await
    .expect("the request timeout did not end the stalled request");
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    problem_envelope(status, &headers, &body, "dependency-unavailable");
    drop(guard);
    assert_eq!(
        state.in_flight_permits().available_permits(),
        crate::consumer::MAX_IN_FLIGHT_REQUESTS
    );
}

/// A body that delivers one byte and then never completes, like a 1-byte-per-80-s sender.
struct StalledBody {
    sent: bool,
}

impl http_body::Body for StalledBody {
    type Data = axum::body::Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        mut self: std::pin::Pin<&mut Self>,
        _context: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        if self.sent {
            return std::task::Poll::Pending;
        }
        self.sent = true;
        std::task::Poll::Ready(Some(Ok(http_body::Frame::data(
            axum::body::Bytes::from_static(b"{"),
        ))))
    }
}

/// A slow-body sender is cut off at the body-read deadline with a registered 400 and releases
/// its admission slot, instead of holding it for the whole request timeout.
#[tokio::test]
async fn slow_request_bodies_are_cut_off_at_the_body_read_deadline() {
    let service = initialized_service_at(ORIGIN).await;
    let state =
        ConsumerAppState::for_test(service, PUBLIC_ISSUER, clock(ORIGIN), SERVICE_LOCK_WAIT)
            .unwrap()
            .with_body_read_timeout(Duration::from_millis(200));
    let app = consumer_router(state.clone());
    for path in ["/api/v1/token", "/api/v1/management/applications"] {
        let started = std::time::Instant::now();
        let mut stalled = request(
            "POST",
            path,
            Body::new(StalledBody { sent: false }),
            Some("dummy-token-for-extractor-only"),
        );
        stalled.headers_mut().insert(
            "idempotency-key",
            "slow-body-idempotency-0001".parse().unwrap(),
        );
        let (status, headers, body) =
            tokio::time::timeout(Duration::from_secs(15), send(&app, stalled))
                .await
                .expect("the body-read deadline did not end the slow request");
        assert!(started.elapsed() < Duration::from_secs(5), "{path}");
        // Too slow is not malformed: the refusal is the retryable one the request timeout uses.
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{path}: {body}");
        problem_envelope(status, &headers, &body, "dependency-unavailable");
        assert_eq!(
            state.in_flight_permits().available_permits(),
            crate::consumer::MAX_IN_FLIGHT_REQUESTS,
            "{path}: the slow request kept its admission slot"
        );
    }
    // A complete body within the deadline is unaffected.
    exchange_token(&app, ORIGIN).await;
}

#[test]
fn body_read_deadline_is_well_inside_the_request_timeout() {
    assert!(crate::consumer::BODY_READ_TIMEOUT <= Duration::from_secs(15));
    assert!(crate::consumer::BODY_READ_TIMEOUT < crate::consumer::REQUEST_TIMEOUT);
}
