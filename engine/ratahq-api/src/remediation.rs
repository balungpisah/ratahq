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
        exchange_token, initialized_service_at, request, send, until,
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
    let state =
        ConsumerAppState::for_test(service, PUBLIC_ISSUER, clock(ORIGIN), SERVICE_LOCK_WAIT);
    let app = consumer_router(state.unwrap());
    let token = exchange_token(&app, ORIGIN).await;
    let bearer = token.as_str();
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
    first: Option<axum::body::Bytes>,
    /// Counts the bodies the server waits for.
    awaited: Arc<AtomicU64>,
}

impl StalledBody {
    fn new(first: usize, awaited: &Arc<AtomicU64>) -> Self {
        Self {
            first: Some(vec![b'{'; first].into()),
            awaited: Arc::clone(awaited),
        }
    }
}

impl http_body::Body for StalledBody {
    type Data = axum::body::Bytes;
    type Error = std::convert::Infallible;

    fn poll_frame(
        mut self: std::pin::Pin<&mut Self>,
        _context: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        let Some(first) = self.first.take() else {
            self.awaited.fetch_add(1, Ordering::SeqCst);
            return std::task::Poll::Pending;
        };
        std::task::Poll::Ready(Some(Ok(http_body::Frame::data(first))))
    }
}

/// A slow-body sender is cut off at the body-read deadline with a registered, retryable 503.
#[tokio::test]
async fn slow_request_bodies_are_cut_off_at_the_body_read_deadline() {
    let service = initialized_service_at(ORIGIN).await;
    let state =
        ConsumerAppState::for_test(service, PUBLIC_ISSUER, clock(ORIGIN), SERVICE_LOCK_WAIT)
            .unwrap()
            .with_body_read_timeout(Duration::from_millis(200));
    let app = consumer_router(state.clone());
    let token = exchange_token(&app, ORIGIN).await;
    let slow = (StatusCode::SERVICE_UNAVAILABLE, "dependency-unavailable");
    let unknown = (StatusCode::UNAUTHORIZED, "invalid-token");
    for (path, bearer, (expected, code)) in [
        ("/api/v1/token", None, slow),
        (
            "/api/v1/management/applications",
            Some(token.as_str()),
            slow,
        ),
        ("/api/v1/management/applications", Some("unknown"), unknown),
    ] {
        let started = std::time::Instant::now();
        let mut stalled = request(
            "POST",
            path,
            Body::new(StalledBody::new(1, &Arc::default())),
            bearer,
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
        assert_eq!(status, expected, "{path}: {body}");
        problem_envelope(status, &headers, &body, code);
        assert_eq!(
            state.in_flight_permits().available_permits(),
            crate::consumer::MAX_IN_FLIGHT_REQUESTS,
            "{path}: the slow request kept its admission slot"
        );
    }
    // A complete body within the deadline is unaffected.
    let (status, _, body) = send(&app, onboarding(&token, "after-slow-body-key-000001")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

fn onboarding(token: &str, key: &str) -> Request<Body> {
    let body = json!({
        "created_at_unix_seconds": ORIGIN,
        "application_id": "application-http-consumer"
    });
    command_request("/api/v1/management/applications", body, token, key)
}

/// Start `count` requests whose bodies never complete, and return once the server waits for all of
/// them.
async fn stall_requests(
    app: &Router,
    path: &'static str,
    token: Option<&str>,
    count: usize,
    first: usize,
) -> tokio::task::JoinSet<(StatusCode, HeaderMap, Value)> {
    let awaited = Arc::new(AtomicU64::new(0));
    let mut stalled = tokio::task::JoinSet::new();
    for _ in 0..count {
        let app = app.clone();
        let body = Body::new(StalledBody::new(first, &awaited));
        let request = request("POST", path, body, token);
        stalled.spawn(async move { send(&app, request).await });
    }
    until(|| awaited.load(Ordering::SeqCst) >= count as u64).await;
    stalled
}

/// A body still arriving holds no admission slot: with a slow sender for every write slot, and
/// then for every slot there is, a write is still served.
#[tokio::test]
async fn slow_senders_do_not_hold_the_admission_slots() {
    let (app, state) = app_with_clock(clock(ORIGIN), SERVICE_LOCK_WAIT).await;
    let slots = crate::consumer::MAX_IN_FLIGHT_REQUESTS;
    let _writes = stall_requests(&app, "/api/v1/token", None, slots / 2, 1).await;
    exchange_token(&app, ORIGIN).await;
    let _rest = stall_requests(&app, "/api/v1/token", None, slots / 2, 1).await;
    exchange_token(&app, ORIGIN).await;
    assert_eq!(state.in_flight_permits().available_permits(), slots);
}

const PUBLIC_ROUTES: [(&str, usize); 3] = [
    ("/api/v1/token", crate::consumer::MAX_TOKEN_BODY_BYTES),
    (
        "/api/v1/registration-status",
        crate::consumer::MAX_STATUS_BODY_BYTES,
    ),
    (
        "/api/v1/subject/login",
        crate::consumer::MAX_SUBJECT_BODY_BYTES,
    ),
];

/// With every place for bodies on the routes without a token taken, by one-byte bodies and then by
/// bodies just short of each route's limit, a client that holds a token still writes and reads.
#[tokio::test]
async fn full_public_rooms_leave_token_holders_their_own() {
    let (app, _state) = app_with_clock(clock(ORIGIN), SERVICE_LOCK_WAIT).await;
    let token = exchange_token(&app, ORIGIN).await;
    for whole in [false, true] {
        let mut stalled = Vec::new();
        for (index, (path, limit)) in PUBLIC_ROUTES.into_iter().enumerate() {
            // The rooms filled so far do not take a place from this route.
            let (status, _, body) = send(&app, request("POST", path, "{}".to_owned(), None)).await;
            assert_ne!(status, StatusCode::SERVICE_UNAVAILABLE, "{index}: {body}");
            let first = if whole { limit - 1 } else { 1 };
            let places = crate::consumer::MAX_PUBLIC_BODIES;
            stalled.push(stall_requests(&app, path, None, places, first).await);
            let (status, headers, body) =
                send(&app, request("POST", path, "{}".to_owned(), None)).await;
            assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
            problem_envelope(status, &headers, &body, "dependency-unavailable");
        }
        // An unknown token does not open the clients' room either.
        let bad = "/api/v1/management/applications";
        let unknown = stall_requests(&app, bad, Some("unknown"), 128, 1).await;
        let (status, _, body) = send(&app, request("POST", bad, "{}".to_owned(), None)).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{body}");

        let write = onboarding(&token, "full-public-rooms-key-00001");
        let (status, _, body) = send(&app, write).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        let clients = "/api/v1/management/clients";
        let read = request("GET", clients, Body::empty(), Some(&token));
        let (status, _, body) = send(&app, read).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        drop((stalled, unknown));
        tokio::task::yield_now().await;
    }
    exchange_token(&app, ORIGIN).await;
}

/// One client can neither take more than its share of the room, by number or by reserved bytes,
/// nor keep it: a sender that goes away gives its place back.
#[tokio::test]
async fn a_client_receives_at_most_its_share_of_bodies() {
    let (app, state) = app_with_clock(clock(ORIGIN), SERVICE_LOCK_WAIT).await;
    let token = exchange_token(&app, ORIGIN).await;
    let path = "/api/v1/management/applications";
    // Without a declared length the whole limit is reserved, whatever has arrived.
    let share = crate::consumer::MAX_CLIENT_BYTES / 4 / crate::consumer::MAX_COMMAND_BODY_BYTES;
    let mut stalled = stall_requests(&app, path, Some(&token), share, 1).await;
    let extra = onboarding(&token, "beyond-the-share-key-00001");
    let (status, headers, body) = send(&app, extra).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    problem_envelope(status, &headers, &body, "dependency-unavailable");
    assert_eq!(
        state.in_flight_permits().available_permits(),
        crate::consumer::MAX_IN_FLIGHT_REQUESTS
    );
    stalled.shutdown().await;
    let (status, _, body) = send(&app, onboarding(&token, "beyond-the-share-key-00001")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

/// Every route's own limit is enforced while its body is received.
#[tokio::test]
async fn a_body_over_its_routes_limit_is_refused() {
    let (app, _state) = app_with_clock(clock(ORIGIN), SERVICE_LOCK_WAIT).await;
    let token = exchange_token(&app, ORIGIN).await;
    let command = crate::consumer::MAX_COMMAND_BODY_BYTES;
    let routes = PUBLIC_ROUTES.map(|(path, limit)| (path, limit, None));
    for (path, limit, bearer) in routes.into_iter().chain([(
        "/api/v1/management/applications",
        command,
        Some(token.as_str()),
    )]) {
        for declared in [true, false] {
            let body = vec![b' '; limit + 1];
            let body = if declared {
                Body::from(body)
            } else {
                Body::new(StalledBody {
                    first: Some(body.into()),
                    awaited: Arc::default(),
                })
            };
            let (status, headers, body) = send(&app, request("POST", path, body, bearer)).await;
            assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "{path}: {body}");
            problem_envelope(status, &headers, &body, "payload-too-large");
        }
    }
}

/// Four clients that each take their whole share fill the clients' room together: a fifth is
/// refused until one of them is done, while its requests without a body are still served.
#[tokio::test]
async fn four_clients_can_fill_the_clients_room_together() {
    let (app, state) = app_with_clock(clock(ORIGIN), SERVICE_LOCK_WAIT).await;
    let token = exchange_token(&app, ORIGIN).await;
    let mut shares: Vec<_> = ["one", "two", "three", "four"]
        .iter()
        .map(|client| state.fill_client_share(client))
        .collect();
    let places = shares.iter().map(Vec::len).sum::<usize>();
    assert_eq!(places, crate::consumer::MAX_CLIENT_BODIES);
    let write = || onboarding(&token, "beside-four-clients-key-01");
    let (status, headers, body) = send(&app, write()).await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
    assert!(headers.contains_key(header::RETRY_AFTER));
    problem_envelope(status, &headers, &body, "dependency-unavailable");
    let clients = "/api/v1/management/clients";
    let read = request("GET", clients, Body::empty(), Some(&token));
    let (status, _, body) = send(&app, read).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    exchange_token(&app, ORIGIN).await;
    shares.pop();
    let (status, _, body) = send(&app, write()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}

/// Everything that can happen to a request before its handler runs, on every operation of the
/// published contract. `check-surface.sh` holds the contract's operations to the router's, and
/// the conformance layer panics on an answer that an operation does not document.
#[tokio::test]
async fn every_operation_documents_its_admission_answers() {
    let service = initialized_service_at(ORIGIN).await;
    let state =
        ConsumerAppState::for_test(service, PUBLIC_ISSUER, clock(ORIGIN), SERVICE_LOCK_WAIT)
            .unwrap()
            .with_body_read_timeout(Duration::from_millis(5));
    let app = consumer_router(state.clone());
    let token = exchange_token(&app, ORIGIN).await;
    let contract = ratahq_contract_conformance::contract_root().join("openapi.json");
    let contract: Value = serde_json::from_slice(&std::fs::read(contract).unwrap()).unwrap();
    let too_large = || Body::from(vec![b' '; crate::consumer::MAX_COMMAND_BODY_BYTES + 1]);
    let slow = || Body::new(StalledBody::new(1, &Arc::default()));
    let mut undocumented = Vec::new();
    let mut operations = 0;
    for (path, item) in contract["paths"].as_object().unwrap() {
        let uri = format!("/api/v1{}", path.replace(['{', '}'], ""));
        for method in ["get", "post"] {
            let Some(operation) = item.get(method) else {
                continue;
            };
            operations += 1;
            let open = !operation["security"][0]
                .as_object()
                .is_some_and(|scheme| scheme.contains_key("workloadBearer"));
            let mut cases = vec![("no place", Body::empty(), Some(503))];
            if method == "post" {
                cases.extend([
                    ("too large", too_large(), Some(413)),
                    ("too slow", slow(), Some(503)),
                    ("unreadable", Body::new(BrokenBody), Some(400)),
                    ("no room", Body::from("{}"), Some(503)),
                ]);
            }
            cases.push((
                "unknown token",
                Body::from("{}"),
                (!open && method == "post").then_some(401),
            ));
            for (case, body, expected) in cases {
                let _places = (case == "no place").then(|| {
                    let all = u32::try_from(crate::consumer::MAX_IN_FLIGHT_REQUESTS).unwrap();
                    state
                        .in_flight_permits()
                        .try_acquire_many_owned(all)
                        .unwrap()
                });
                let _room = (case == "no room").then(|| state.fill_every_room());
                let bearer = if case == "unknown token" {
                    "unknown"
                } else {
                    token.as_str()
                };
                let request = request(&method.to_uppercase(), &uri, body, Some(bearer));
                let app = app.clone();
                let answer = tokio::spawn(async move { send(&app, request).await.0 }).await;
                match (answer, expected) {
                    (Err(_), _) => undocumented.push(format!("{method} {path}: {case}")),
                    (Ok(status), Some(expected)) => {
                        assert_eq!(status.as_u16(), expected, "{method} {path}: {case}");
                    }
                    (Ok(_), None) => {}
                }
            }
        }
    }
    assert!(operations > 80, "only {operations} operations");
    assert!(undocumented.is_empty(), "{undocumented:#?}");
}

/// A body whose connection breaks.
struct BrokenBody;

impl http_body::Body for BrokenBody {
    type Data = axum::body::Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        self: std::pin::Pin<&mut Self>,
        _context: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Option<Result<http_body::Frame<Self::Data>, Self::Error>>> {
        std::task::Poll::Ready(Some(Err(std::io::ErrorKind::ConnectionReset.into())))
    }
}

/// Requests on the end-person routes wait for the service lock with an unchecked session, so they
/// get only part of the write slots.
#[tokio::test]
async fn unchecked_sessions_do_not_take_every_write_slot() {
    let (app, state) = app_with_clock(clock(ORIGIN), SERVICE_LOCK_WAIT).await;
    let token = exchange_token(&app, ORIGIN).await;
    let service = Arc::clone(state.shared_service());
    let commit = service.lock().await;
    let logouts: Vec<_> = (0..crate::consumer::MAX_IN_FLIGHT_REQUESTS)
        .map(|_| {
            let app = app.clone();
            let mut request = request("POST", "/api/v1/subject/logout", Body::empty(), None);
            let headers = request.headers_mut();
            let cookie = format!("{}=unknown", crate::consumer::SUBJECT_SESSION_COOKIE);
            headers.insert(header::COOKIE, cookie.parse().unwrap());
            headers.insert(crate::consumer::SUBJECT_CSRF_HEADER, "x".parse().unwrap());
            tokio::spawn(async move { send(&app, request).await })
        })
        .collect();
    let most = crate::consumer::MAX_CONCURRENT_SUBJECT_REQUESTS;
    until(|| logouts.iter().filter(|one| !one.is_finished()).count() <= most).await;
    let write = tokio::spawn({
        let (app, write) = (
            app.clone(),
            onboarding(&token, "beside-unchecked-key-00001"),
        );
        async move { send(&app, write).await }
    });
    let in_use = crate::consumer::MAX_IN_FLIGHT_REQUESTS - most - 1;
    until(|| write.is_finished() || state.in_flight_permits().available_permits() == in_use).await;
    drop(commit);
    let (status, _, body) = write.await.unwrap();
    assert_eq!(status, StatusCode::OK, "{body}");
}

#[test]
fn body_read_deadline_is_well_inside_the_request_timeout() {
    assert!(crate::consumer::BODY_READ_TIMEOUT <= Duration::from_secs(15));
    assert!(crate::consumer::BODY_READ_TIMEOUT < crate::consumer::REQUEST_TIMEOUT);
}
