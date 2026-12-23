//! End-to-end shell behavior against a controlled upstream.
//!
//! The upstream answers readiness, token, contribution lifecycle, typed-claim,
//! dispute-state, and Passport routes. A separate management origin counts
//! every hit so demo-role isolation is observable.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::{
    net::SocketAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    routing::{get, post},
};
use ratahq_consumer_client::Credential;
use ratahq_shell::{
    app::{ShellState, build_router},
    config::{DemoRoutes, ShellConfig},
};

const OP_ID: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const OPAQUE_CLAIM_ID: &str = "example://member/alex/event/3";

#[derive(Clone)]
struct MockState {
    mgmt_hits: Arc<AtomicUsize>,
    token_hits: Arc<AtomicUsize>,
    exchanged: Arc<Mutex<Vec<(String, String)>>>,
    problem_mode: bool,
    readiness_hits: Arc<AtomicUsize>,
}

async fn token() -> impl axum::response::IntoResponse {
    let expires_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
        + 600;
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "access_token": "shell-test-token",
            "token_type": "Bearer",
            "expires_at": expires_at,
            "scope": ["trust-submit"],
        })),
    )
}

async fn submit(
    State(state): State<MockState>,
    body: axum::body::Bytes,
) -> axum::response::Response {
    if state.problem_mode {
        // Known code, deliberately wrong status: the shell must emit the
        // table's canonical 404, not the upstream 400.
        return support::problem(StatusCode::BAD_REQUEST, "claim-not-found", "gone");
    }
    let _: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
    (
        StatusCode::OK,
        Json(serde_json::json!({"result": {"operation_id": OP_ID, "claim_id": OP_ID}})),
    )
        .into_response()
}

async fn poll(axum::extract::Path(id): axum::extract::Path<String>) -> axum::response::Response {
    (
        StatusCode::OK,
        Json(serde_json::json!({"claim_id": id, "state": "active"})),
    )
        .into_response()
}

fn history_event(event_id: &str) -> serde_json::Value {
    serde_json::json!({
        "event_id": event_id,
        "schema_version": 1,
        "scope": {
            "client_id": "client-one",
            "application_id": "application-one",
            "tenant_id": "tenant-one"
        },
        "actor_client_id": "client-one",
        "kind": "claim-submitted",
        "target": {
            "resource_type": "claim",
            "resource_id": "claim-one",
            "secondary_id": null
        },
        "operation_id": OP_ID,
        "recorded_at_unix_seconds": 1,
        "result_state": "active",
        "summary": {"label": "claim-one", "state": "active"},
        "service_revision": 7
    })
}

async fn history_page(body: axum::body::Bytes) -> axum::response::Response {
    let parsed: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
    if parsed.get("client_id").is_some() || parsed.get("client_assertion").is_some() {
        return support::problem(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "history auth coordinates must stay out of the API body",
        );
    }
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "events": [history_event("evt-bridge-1")],
            "next_cursor": null,
            "upper_revision": 7,
            "has_more": false
        })),
    )
        .into_response()
}

async fn history_detail(body: axum::body::Bytes) -> axum::response::Response {
    let parsed: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
    let event_id = parsed
        .get("event_id")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("evt-bridge-detail");
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "event": history_event(event_id),
            "detail": {"label": "claim-one", "state": "active"}
        })),
    )
        .into_response()
}

async fn workload_access(headers: axum::http::HeaderMap) -> axum::response::Response {
    if !headers["authorization"]
        .to_str()
        .unwrap()
        .starts_with("Bearer ")
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    Json(serde_json::json!({"result": {
        "application_id": "application-one",
        "client_id": "consumer-one",
        "access_ends_at_unix_seconds": 1_800_000_000,
        "renewal_due": true,
    }}))
    .into_response()
}

async fn lifecycle(
    headers: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> axum::response::Response {
    let parsed: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
    let event_id = parsed["event"]["event_id"]
        .as_str()
        .unwrap_or("event-missing")
        .to_owned();
    let claim_id = parsed["event"]["target_claim_id"]
        .as_str()
        .unwrap_or("claim-missing")
        .to_owned();
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "result": {
                "operation_id": OP_ID,
                "event_id": event_id,
                "claim_id": claim_id,
                "participation_epoch": 1,
                "state": "disputed"
            },
            "received": parsed,
            "received_expected_epoch": headers
                .get("expected-participation-epoch")
                .and_then(|value| value.to_str().ok()),
            "received_idempotency": headers
                .get("idempotency-key")
                .and_then(|value| value.to_str().ok())
        })),
    )
        .into_response()
}

async fn passport(
    axum::extract::Path(subject): axum::extract::Path<String>,
    axum::extract::RawQuery(raw_query): axum::extract::RawQuery,
) -> axum::response::Response {
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "subject": subject,
            "owner_presentation_grant_id": "owner-grant-local-demo",
            "purpose": "living_record",
            "recipient": "context-local-demo",
            "period": {
                "starts_at_unix_seconds": 0,
                "ends_at_unix_seconds": 4102444800_u64
            },
            "signals": [{
                "claim": {
                    "claim_id": "claim-passport-one",
                    "signal_type": "community:appreciation/v1",
                    "category": "reaction",
                    "evidence_kind": "human-testimony",
                    "origin": "human",
                    "envelope": {
                        "actor": "subject-demo-morgan",
                        "witness_source": "human testimony",
                        "activity_context": "demo community",
                        "known_gaps": "one person's direct experience",
                        "evidence_uris": ["demo://community/decision-notes/42"]
                    },
                },
                "state": "disputed",
                "finalized": false
            }],
            "counts_by_type": {
                "community:appreciation/v1": {"active": 0, "disputed": 1}
            },
            "coverage_states": ["observed-activity"],
            "next_cursor": "claim-passport-one",
            "received_query": raw_query
        })),
    )
        .into_response()
}

async fn upstream_ready(State(state): State<MockState>) -> axum::response::Response {
    state.readiness_hits.fetch_add(1, Ordering::SeqCst);
    if state.problem_mode {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({"status": "not-ready"})),
        )
            .into_response();
    }
    (StatusCode::OK, Json(serde_json::json!({"status": "ready"}))).into_response()
}

async fn onboard() -> impl axum::response::IntoResponse {
    (
        StatusCode::OK,
        Json(serde_json::json!({"result": {"operation_id": OP_ID}})),
    )
}

async fn file_registration(body: axum::body::Bytes) -> axum::response::Response {
    // The shell stamps server time and forwards public material only. A shell that
    // forwards anything else fails its forward tests here, not live.
    let parsed: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
    let shape_ok = parsed
        .get("created_at_unix_seconds")
        .is_some_and(|created| created.is_u64())
        && parsed
            .get("application_id")
            .is_some_and(|id| id.is_string())
        && parsed.get("key_id").is_some_and(|id| id.is_string())
        && parsed
            .get("verifying_key")
            .is_some_and(|key| key.is_string())
        && parsed
            .get("contact")
            .is_some_and(|contact| contact.is_string())
        && parsed
            .get("subjects")
            .is_some_and(|subjects| subjects.is_array())
        && parsed.get("seed").is_none()
        && parsed.get("idempotency_key").is_none();
    if !shape_ok {
        return support::problem(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "upstream mock: filing body is not the contract shape",
        );
    }
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "result": {
                "operation_id": OP_ID,
                "request_id": OP_ID,
                "application_id": parsed["application_id"],
                "status": "pending"
            },
            "received": parsed,
        })),
    )
        .into_response()
}

async fn mgmt_fallback(State(state): State<MockState>) -> axum::response::Response {
    state.mgmt_hits.fetch_add(1, Ordering::SeqCst);
    support::problem(
        StatusCode::INTERNAL_SERVER_ERROR,
        "serialization",
        "must never happen",
    )
}

use axum::response::IntoResponse as _;

fn mock_router(state: MockState) -> Router {
    let token_state = state.clone();
    Router::new()
        .route(
            "/api/v1/token",
            post(move |body: axum::body::Bytes| {
                let token_state = token_state.clone();
                async move {
                    token_state.token_hits.fetch_add(1, Ordering::SeqCst);
                    let parsed: serde_json::Value =
                        serde_json::from_slice(&body).unwrap_or_default();
                    if let (Some(client_id), Some(assertion)) = (
                        parsed.get("client_id").and_then(|id| id.as_str()),
                        parsed
                            .get("client_assertion")
                            .and_then(|assertion| assertion.as_str()),
                    ) {
                        token_state
                            .exchanged
                            .lock()
                            .unwrap()
                            .push((client_id.to_owned(), assertion.to_owned()));
                    }
                    token().await.into_response()
                }
            }),
        )
        .route("/api/v1/contribution/typed-claims", post(submit))
        .route("/api/v1/history", post(history_page))
        .route("/api/v1/history/detail", post(history_detail))
        .route("/api/v1/access", get(workload_access))
        .route("/readyz", get(upstream_ready))
        .route("/api/v1/contribution/lifecycle-events", post(lifecycle))
        .route(
            "/api/v1/passport/subjects/{subject}/projection",
            get(passport),
        )
        .route("/api/v1/contribution/claims/{id}/dispute-state", get(poll))
        .route("/api/v1/management/applications", post(onboard))
        .route("/api/v1/registration-requests", post(file_registration))
        .fallback({
            let state = state.clone();
            move || {
                let state = state.clone();
                async move { mgmt_fallback(State(state)).await.into_response() }
            }
        })
        .with_state(state)
}

struct Fixture {
    shell_base: String,
    mgmt_hits: Arc<AtomicUsize>,
    mgmt_op_hits: Arc<AtomicUsize>,
    token_hits: Arc<AtomicUsize>,
    exchanged: Arc<Mutex<Vec<(String, String)>>>,
    readiness_hits: Arc<AtomicUsize>,
    _tasks: Vec<tokio::task::JoinHandle<()>>,
}

/// Both mocks always run: the public mock serves readiness, token, and consumer
/// APIs; the management mock serves token+management and counts every request.
/// Shells wired with management point at the second origin, so the demo role's
/// isolation reads as "management mock saw zero requests" with the counter
/// proven live by the operator test below.
async fn fixture(problem_mode: bool, with_management: bool) -> Fixture {
    fixture_named(problem_mode, with_management, "shared").await
}

static FIXTURE_COUNTER: AtomicUsize = AtomicUsize::new(0);

async fn fixture_named(problem_mode: bool, with_management: bool, name: &str) -> Fixture {
    let mgmt_hits = Arc::new(AtomicUsize::new(0));
    let mgmt_op_hits = Arc::new(AtomicUsize::new(0));
    let token_hits = Arc::new(AtomicUsize::new(0));
    let exchanged = Arc::new(Mutex::new(Vec::new()));
    let readiness_hits = Arc::new(AtomicUsize::new(0));
    let mock_state = MockState {
        mgmt_hits: Arc::clone(&mgmt_hits),
        token_hits: Arc::clone(&token_hits),
        exchanged: Arc::clone(&exchanged),
        problem_mode,
        readiness_hits: Arc::clone(&readiness_hits),
    };
    let mock_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mock_addr = mock_listener.local_addr().unwrap();
    let mock_app = mock_router(mock_state);
    let mock_task = tokio::spawn(async move {
        axum::serve(mock_listener, mock_app.into_make_service())
            .await
            .unwrap();
    });

    let dir = std::env::temp_dir().join(format!(
        "ratahq-shell-test-{}-{}-{}-{}",
        std::process::id(),
        name,
        FIXTURE_COUNTER.fetch_add(1, Ordering::SeqCst),
        now_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let cred_path = dir.join("cred.json");
    Credential::generate("client-one", "key-one")
        .unwrap()
        .save_new(&cred_path)
        .unwrap();
    let token_path = dir.join("operator.token");
    std::fs::write(&token_path, "operator-secret-token-value-1234").unwrap();

    let mock_origin = format!("http://{mock_addr}");

    // Dedicated management origin: every handler bumps the counter, so a
    // zero reading after demo traffic means isolation, not a dead counter.
    let mgmt_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mgmt_addr = mgmt_listener.local_addr().unwrap();
    let mgmt_app = Router::new()
        .route(
            "/api/v1/token",
            post({
                let mgmt_hits = Arc::clone(&mgmt_hits);
                move || {
                    let mgmt_hits = Arc::clone(&mgmt_hits);
                    async move {
                        mgmt_hits.fetch_add(1, Ordering::SeqCst);
                        token().await.into_response()
                    }
                }
            }),
        )
        .route(
            "/api/v1/management/applications",
            post({
                let mgmt_hits = Arc::clone(&mgmt_hits);
                move || {
                    let mgmt_hits = Arc::clone(&mgmt_hits);
                    async move {
                        mgmt_hits.fetch_add(1, Ordering::SeqCst);
                        onboard().await.into_response()
                    }
                }
            }),
        )
        .route(
            "/api/v1/management/operations/{id}",
            get({
                let mgmt_hits = Arc::clone(&mgmt_hits);
                let mgmt_op_hits = Arc::clone(&mgmt_op_hits);
                move |axum::extract::Path(id): axum::extract::Path<String>| {
                    let mgmt_hits = Arc::clone(&mgmt_hits);
                    let mgmt_op_hits = Arc::clone(&mgmt_op_hits);
                    async move {
                        mgmt_hits.fetch_add(1, Ordering::SeqCst);
                        mgmt_op_hits.fetch_add(1, Ordering::SeqCst);
                        (
                            StatusCode::OK,
                            Json(serde_json::json!({"result": {"operation_id": id, "status": "done"}})),
                        )
                            .into_response()
                    }
                }
            }),
        )
        .route(
            "/api/v1/management/history",
            get({
                let mgmt_hits = Arc::clone(&mgmt_hits);
                move || {
                    let mgmt_hits = Arc::clone(&mgmt_hits);
                    async move {
                        mgmt_hits.fetch_add(1, Ordering::SeqCst);
                        (
                            StatusCode::OK,
                            Json(serde_json::json!({
                                "events": [history_event("evt-management-1")],
                                "next_cursor": null,
                                "upper_revision": 9,
                                "has_more": false
                            })),
                        )
                            .into_response()
                    }
                }
            }),
        )
        .route(
            "/api/v1/management/history/{id}",
            get({
                let mgmt_hits = Arc::clone(&mgmt_hits);
                move |axum::extract::Path(id): axum::extract::Path<String>| {
                    let mgmt_hits = Arc::clone(&mgmt_hits);
                    async move {
                        mgmt_hits.fetch_add(1, Ordering::SeqCst);
                        (
                            StatusCode::OK,
                            Json(serde_json::json!({
                                "event": history_event(&id),
                                "detail": {"label": "management-event", "state": "active"}
                            })),
                        )
                            .into_response()
                    }
                }
            }),
        )
        .route(
            "/api/v1/management/clients",
            get({
                let mgmt_hits = Arc::clone(&mgmt_hits);
                move || {
                    let mgmt_hits = Arc::clone(&mgmt_hits);
                    async move {
                        mgmt_hits.fetch_add(1, Ordering::SeqCst);
                        (
                            StatusCode::OK,
                            Json(serde_json::json!({
                                "clients": [{
                                    "client_id": "client-one",
                                    "application_id": "application-one",
                                    "tenant_id": "tenant-one",
                                    "workload_id": "workload-one",
                                    "key_id": "key-one",
                                    "client_epoch": 1,
                                    "key_epoch": 1,
                                    "grant_epoch": 1,
                                    "enabled": true,
                                    "registration_status": "approved"
                                }],
                                "observed_at_unix_seconds": 1
                            })),
                        )
                            .into_response()
                    }
                }
            }),
        )
        .fallback({
            let mgmt_hits = Arc::clone(&mgmt_hits);
            move || {
                let mgmt_hits = Arc::clone(&mgmt_hits);
                async move {
                    mgmt_hits.fetch_add(1, Ordering::SeqCst);
                    support::problem(
                        StatusCode::INTERNAL_SERVER_ERROR,
                        "serialization",
                        "unexpected management path",
                    )
                }
            }
        });
    let mgmt_task = tokio::spawn(async move {
        axum::serve(mgmt_listener, mgmt_app.into_make_service())
            .await
            .unwrap();
    });
    let mgmt_origin = format!("http://{mgmt_addr}");
    let mut config = ShellConfig::builder(
        mock_origin,
        "https://ratahq.internal/api/v1/token",
        Credential::load(&cred_path).unwrap(),
    )
    .http_timeout(Duration::from_secs(10));
    if with_management {
        config = config
            .management(mgmt_origin, std::fs::read(&token_path).unwrap())
            .demo_routes(DemoRoutes::Disabled);
    }
    let state = ShellState::new(config.build().unwrap()).unwrap();
    let shell_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let shell_addr: SocketAddr = shell_listener.local_addr().unwrap();
    let shell_task = tokio::spawn(async move {
        axum::serve(
            shell_listener,
            build_router(state).into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    Fixture {
        shell_base: format!("http://{shell_addr}"),
        mgmt_hits,
        mgmt_op_hits,
        token_hits,
        exchanged,
        readiness_hits,
        _tasks: vec![mock_task, mgmt_task, shell_task],
    }
}

fn now_nanos() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos())
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap()
}

#[tokio::test]
async fn demo_submit_and_dispute_read_round_trip() {
    let fx = fixture(false, false).await;
    let http = client();
    let response = http
        .post(format!("{}/demo/contribution/typed-claims", fx.shell_base))
        .json(&serde_json::json!({
            "claim": {"signal_type": "community:appreciation/v1"},
            "expected_participation_epoch": 1,
            "owner_presentation_grant_id": "owner-grant-shell-00001"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let key = response
        .headers()
        .get("idempotency-key")
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    assert_eq!(key.len(), 32, "generated key is echoed in the header");
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["result"]["operation_id"], OP_ID);

    let response = http
        .get(format!(
            "{}/demo/contribution/claims/example:%2F%2Fmember%2Falex%2Fevent%2F3/dispute-state",
            fx.shell_base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["claim_id"], OPAQUE_CLAIM_ID);
    assert_eq!(
        fx.mgmt_hits.load(Ordering::SeqCst),
        0,
        "demo never reaches the separate management origin"
    );
}

#[tokio::test]
async fn upstream_problem_passes_through_with_canonical_status_and_code() {
    let fx = fixture(true, false).await;
    let http = client();
    let response = http
        .post(format!("{}/demo/contribution/typed-claims", fx.shell_base))
        .json(&serde_json::json!({
            "claim": {"signal_type": "community:appreciation/v1"},
            "expected_participation_epoch": 1,
            "owner_presentation_grant_id": "owner-grant-shell-00001"
        }))
        .send()
        .await
        .unwrap();
    // Upstream said 400; the table says claim-not-found is 404.
    assert_eq!(response.status(), 404);
    assert_eq!(
        response.headers()["content-type"],
        "application/problem+json"
    );
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["code"], "claim-not-found");
}

#[tokio::test]
async fn operator_without_secret_is_401() {
    let fx = fixture(false, true).await;
    let http = client();
    let response = http
        .get(format!("{}/operator/status", fx.shell_base))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 401);

    let response = http
        .get(format!("{}/operator/status", fx.shell_base))
        .header("authorization", "Bearer wrong-secret-value-here")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 401);
}

#[tokio::test]
async fn operator_with_secret_reports_status_and_onboards() {
    let fx = fixture(false, true).await;
    let http = client();
    let response = http
        .get(format!("{}/operator/status", fx.shell_base))
        .header("authorization", "Bearer operator-secret-token-value-1234")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["client_id"], "client-one");
    assert_eq!(body["key_id"], "key-one");
    assert_eq!(body["management_enabled"], true);
    assert!(
        body.get("access_token").is_none(),
        "no token material leaks"
    );

    let response = http
        .post(format!("{}/operator/applications", fx.shell_base))
        .header("authorization", "Bearer operator-secret-token-value-1234")
        .json(&serde_json::json!({
            "application_id": "app-one",
            "idempotency_key": "abcdefghijklmnopqrstuvwxyz123456",
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    assert!(
        fx.mgmt_hits.load(Ordering::SeqCst) > 0,
        "management mock saw the onboard round-trip, so its counter is live"
    );
}

#[tokio::test]
async fn operator_routes_are_404_when_management_unset() {
    let fx = fixture(false, false).await;
    let http = client();
    for (method, path) in [
        ("GET", "/operator/status"),
        ("POST", "/operator/applications"),
    ] {
        let builder = if method == "GET" {
            http.get(format!("{}{path}", fx.shell_base))
        } else {
            http.post(format!("{}{path}", fx.shell_base))
        };
        let response = builder
            .header("authorization", "Bearer anything-at-all-here")
            .json(&serde_json::json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 404, "{method} {path}");
    }
}

#[tokio::test]
async fn demo_rejects_bad_claim_id_locally() {
    let fx = fixture(false, false).await;
    let http = client();
    let oversized_claim_id = "a".repeat(129);
    let response = http
        .get(format!(
            "{}/demo/contribution/claims/{oversized_claim_id}/dispute-state",
            fx.shell_base,
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 400);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["code"], "malformed-request");
    assert_eq!(fx.mgmt_hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn operator_operation_read_round_trips_through_management() {
    let fx = fixture(false, true).await;
    let http = client();
    let url = format!("{}/operator/operations/{OP_ID}", fx.shell_base);

    let response = http.get(&url).send().await.unwrap();
    assert_eq!(response.status(), 401);

    let response = http
        .get(format!("{}/operator/operations/NOT-HEX", fx.shell_base))
        .header("authorization", "Bearer operator-secret-token-value-1234")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 400);

    let response = http
        .get(&url)
        .header("authorization", "Bearer operator-secret-token-value-1234")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["result"]["operation_id"], OP_ID);
    assert_eq!(fx.mgmt_op_hits.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn operator_operation_read_is_404_when_management_unset() {
    let fx = fixture(false, false).await;
    let http = client();
    let response = http
        .get(format!("{}/operator/operations/{OP_ID}", fx.shell_base))
        .header("authorization", "Bearer anything-at-all-here")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 404);
}

#[tokio::test]
async fn two_demo_submits_exchange_one_token() {
    let fx = fixture(false, false).await;
    let http = client();
    for _ in 0..2 {
        let response = http
            .post(format!("{}/demo/contribution/typed-claims", fx.shell_base))
            .json(&serde_json::json!({
                "claim": {"signal_type": "collaboration:task-completed/v1"},
                "expected_participation_epoch": 1,
                "owner_presentation_grant_id": "owner-grant-shell-00001"
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
    }
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 1);
    assert_eq!(fx.mgmt_hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn lifecycle_and_passport_demo_routes_preserve_the_public_contract() {
    let fx = fixture(false, false).await;
    let http = client();
    let upstream_request = serde_json::json!({
        "event": {
            "event_id": "event-demo-dispute-0001",
            "target_claim_id": "claim-demo-0001",
            "kind": "Dispute",
            "actor": "subject-demo-alex",
            "reason": "subject requested review",
            "occurred_at_unix_seconds": 1788609600_u64,
            "replacement_claim_id": null
        }
    });
    let response = http
        .post(format!(
            "{}/demo/contribution/lifecycle-events",
            fx.shell_base
        ))
        .json(&serde_json::json!({
            "event": upstream_request,
            "expected_participation_epoch": 1
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let response_key = response.headers()["idempotency-key"]
        .to_str()
        .unwrap()
        .to_owned();
    assert_eq!(response_key.len(), 32);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["received"], upstream_request);
    assert_eq!(body["received_expected_epoch"], "1");
    assert_eq!(body["received_idempotency"], response_key);
    assert_eq!(body["result"]["state"], "disputed");

    let response = http
        .get(format!(
            "{}/demo/passport/subjects/subject-demo-alex/projection?owner_presentation_grant_id=owner-grant-local-demo&purpose=living_record&recipient=context-local-demo&period_starts_at_unix_seconds=0&period_ends_at_unix_seconds=4102444800&after_claim_id=claim-before-page&limit=1",
            fx.shell_base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["subject"], "subject-demo-alex");
    assert_eq!(body["signals"][0]["state"], "disputed");
    assert_eq!(body["signals"][0]["claim"]["category"], "reaction");
    assert_eq!(
        body["signals"][0]["claim"]["envelope"]["actor"],
        "subject-demo-morgan"
    );
    assert_eq!(
        body["counts_by_type"]["community:appreciation/v1"]["disputed"],
        1
    );
    let query = body["received_query"].as_str().unwrap();
    assert!(query.contains("owner_presentation_grant_id=owner-grant-local-demo"));
    assert!(query.contains("purpose=living_record"));
    assert!(query.contains("recipient=context-local-demo"));
    assert!(query.contains("period_starts_at_unix_seconds=0"));
    assert!(query.contains("period_ends_at_unix_seconds=4102444800"));
    assert!(query.contains("after_claim_id=claim-before-page"));
    assert!(query.contains("limit=1"));
    assert_eq!(
        fx.mgmt_hits.load(Ordering::SeqCst),
        0,
        "both workbench routes stay on the public client"
    );
}

#[tokio::test]
async fn passport_query_is_strict_and_bounded_before_upstream_access() {
    let fx = fixture(false, false).await;
    let http = client();
    let response = http
        .get(format!(
            "{}/demo/passport/subjects/subject-demo-alex/projection?owner_presentation_grant_id=owner-grant-local-demo&purpose=living_record&recipient=context-local-demo&period_starts_at_unix_seconds=0&period_ends_at_unix_seconds=1&unexpected=true",
            fx.shell_base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 400);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["code"], "malformed-request");

    let response = http
        .get(format!(
            "{}/demo/passport/subjects/subject-demo-alex/projection?owner_presentation_grant_id=owner-grant-local-demo&purpose=living_record&recipient=context-local-demo&period_starts_at_unix_seconds=0&period_ends_at_unix_seconds=1&limit=0",
            fx.shell_base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 422);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["code"], "owner-presentation-refused");

    let response = http
        .get(format!(
            "{}/demo/passport/subjects/subject-demo-alex/projection?{}",
            fx.shell_base,
            "padding=x".repeat(1024)
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 400);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["code"], "malformed-request");
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn readiness_probes_upstream_without_minting_a_workload_token() {
    let ready = fixture(false, false).await;
    let response = client()
        .get(format!("{}/readyz", ready.shell_base))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["upstream"], "ready");
    assert_eq!(ready.readiness_hits.load(Ordering::SeqCst), 1);
    assert_eq!(ready.token_hits.load(Ordering::SeqCst), 0);

    let unavailable = fixture(true, false).await;
    let response = client()
        .get(format!("{}/readyz", unavailable.shell_base))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 503);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["code"], "dependency-unavailable");
    assert_eq!(unavailable.readiness_hits.load(Ordering::SeqCst), 1);
    assert_eq!(unavailable.token_hits.load(Ordering::SeqCst), 0);
}

const JOIN_VERIFYING_KEY: &str = "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc";

fn filing_body() -> serde_json::Value {
    serde_json::json!({
        "application_id": "application-joiner",
        "key_id": "key-joiner-v1",
        "verifying_key": JOIN_VERIFYING_KEY,
        "contact": "joiner@example.test",
        "subjects": ["join-carol"],
    })
}

#[tokio::test]
async fn join_page_and_scripts_serve_with_document_csp() {
    let fx = fixture(false, false).await;
    let http = client();
    for (path, content_type, marker) in [
        ("/join", "text/html", "/static/join.js"),
        ("/static/ratahq.css", "text/css", ""),
        ("/static/runtime.js", "application/javascript", ""),
        (
            "/static/signing.js",
            "application/javascript",
            "ratahqSigning",
        ),
        ("/static/join.js", "application/javascript", ""),
        (
            "/static/noble-ed25519.js",
            "application/javascript",
            "noble-ed25519",
        ),
    ] {
        let response = http
            .get(format!("{}{path}", fx.shell_base))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200, "{path}");
        assert!(
            response.headers()["content-type"]
                .to_str()
                .unwrap()
                .starts_with(content_type),
            "{path}"
        );
        assert_eq!(
            response.headers()["content-security-policy"],
            "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
            "{path}"
        );
        let text = response.text().await.unwrap();
        assert!(text.contains(marker), "{path} carries {marker}");
    }
}

#[tokio::test]
async fn join_filing_forwards_public_material_with_server_time() {
    let fx = fixture(false, false).await;
    let http = client();
    let response = http
        .post(format!("{}/join/requests", fx.shell_base))
        .json(&filing_body())
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let key = response
        .headers()
        .get("idempotency-key")
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    assert_eq!(key.len(), 32, "generated key is echoed in the header");
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["result"]["status"], "pending");
    assert_eq!(body["result"]["request_id"], OP_ID);
    let received = &body["received"];
    assert!(
        received["created_at_unix_seconds"].is_u64(),
        "shell stamps server time"
    );
    assert_eq!(received["application_id"], "application-joiner");
    assert!(
        received.get("seed").is_none(),
        "seed never reaches upstream"
    );
    assert!(
        received.get("idempotency_key").is_none(),
        "idempotency travels in the header"
    );
}

#[tokio::test]
async fn join_filing_rejects_secrets_and_bad_shapes() {
    let fx = fixture(false, false).await;
    let http = client();
    let mut seeded = filing_body();
    seeded["seed"] = serde_json::json!("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA");
    for (label, body) in [
        ("seed", seeded),
        (
            "missing-subjects",
            serde_json::json!({
                "application_id": "application-joiner",
                "key_id": "key-joiner-v1",
                "verifying_key": JOIN_VERIFYING_KEY,
                "contact": "joiner@example.test",
            }),
        ),
    ] {
        let response = http
            .post(format!("{}/join/requests", fx.shell_base))
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 400, "{label}");
        let problem: serde_json::Value = response.json().await.unwrap();
        assert_eq!(problem["code"], "malformed-request", "{label}");
    }
}

/// A filing is JSON: another declared type is refused with `415` and never forwarded.
#[tokio::test]
async fn join_filing_refuses_a_non_json_content_type() {
    let fx = fixture(false, false).await;
    let response = client()
        .post(format!("{}/join/requests", fx.shell_base))
        .header("content-type", "text/plain")
        .body(filing_body().to_string())
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 415);
    let problem: serde_json::Value = response.json().await.unwrap();
    assert_eq!(problem["code"], "unsupported-media-type");
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn join_filing_is_strictly_rate_limited() {
    let fx = fixture(false, false).await;
    let http = client();
    for _ in 0..3 {
        let response = http
            .post(format!("{}/join/requests", fx.shell_base))
            .json(&filing_body())
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
    }
    let response = http
        .post(format!("{}/join/requests", fx.shell_base))
        .json(&filing_body())
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 429);
    assert_eq!(response.headers()["retry-after"], "600");
    let problem: serde_json::Value = response.json().await.unwrap();
    assert_eq!(problem["code"], "registration-queue-exhausted");
}

#[tokio::test]
async fn applicant_status_routes_are_separate_and_fail_closed() {
    let fx = fixture(false, false).await;
    let http = client();
    let response = http
        .post(format!("{}/join/status/challenge", fx.shell_base))
        .json(&serde_json::json!({
            "client_id": "client-one",
            "key_id": "key-one",
            "verifying_key": "not-forwarded"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 400);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["code"], "malformed-request");
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 0);

    let response = http
        .post(format!("{}/join/status/challenge", fx.shell_base))
        .json(&serde_json::json!({
            "application_id": "application-joiner",
            "key_id": "key-joiner-v1",
            "verifying_key": JOIN_VERIFYING_KEY
        }))
        .send()
        .await
        .unwrap();
    // The mock has no status endpoint and its fallback returns an upstream
    // dependency failure. The important boundary assertion is that the shell
    // did not exchange its demo workload credential to ask for status.
    assert_eq!(response.status(), 500);
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 0);

    let response = http
        .post(format!("{}/join/status", fx.shell_base))
        .json(&serde_json::json!({"challenge_id": "", "proof": ""}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 400);
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 0);

    let mut limited = false;
    for _ in 0..16 {
        let response = http
            .post(format!("{}/join/status/challenge", fx.shell_base))
            .json(&serde_json::json!({
                "application_id": "application-joiner",
                "key_id": "key-joiner-v1",
                "verifying_key": JOIN_VERIFYING_KEY
            }))
            .send()
            .await
            .unwrap();
        if response.status() == 429 {
            assert_eq!(response.headers()["retry-after"], "30");
            let problem: serde_json::Value = response.json().await.unwrap();
            assert_eq!(problem["code"], "registration-status-capacity-exhausted");
            limited = true;
            break;
        }
        assert_eq!(response.status(), 500);
    }
    assert!(
        limited,
        "status limiter must expose a retryable capacity response"
    );
}

#[tokio::test]
async fn history_routes_reject_unscoped_or_malformed_requests_before_exchange() {
    let fx = fixture(false, false).await;
    let http = client();
    let response = http
        .post(format!("{}/consumer/history", fx.shell_base))
        .json(&serde_json::json!({
            "client_id": "client-one",
            "client_assertion": CONSUMER_ASSERTION_ONE,
            "tenant_id": "tenant-forged"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 400);
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 0);

    for body in [
        serde_json::json!({
            "client_id": "client-one",
            "client_assertion": CONSUMER_ASSERTION_ONE,
            "cursor": "cursor with spaces"
        }),
        serde_json::json!({
            "client_id": "client-one",
            "client_assertion": CONSUMER_ASSERTION_ONE,
            "kind": "unreviewed-kind"
        }),
        serde_json::json!({
            "client_id": "client-one",
            "client_assertion": CONSUMER_ASSERTION_ONE,
            "from_unix_seconds": 2,
            "to_unix_seconds": 1
        }),
    ] {
        let response = http
            .post(format!("{}/consumer/history", fx.shell_base))
            .json(&body)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 400);
        assert_eq!(fx.token_hits.load(Ordering::SeqCst), 0);
    }

    let operator = fixture(false, true).await;
    let response = http
        .get(format!(
            "{}/operator/history?tenant_id=forged",
            operator.shell_base
        ))
        .header("authorization", "Bearer operator-secret-token-value-1234")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 400);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["code"], "malformed-request");
    let response = http
        .get(format!(
            "{}/operator/history?cursor=cursor%20with%20spaces",
            operator.shell_base
        ))
        .header("authorization", "Bearer operator-secret-token-value-1234")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 400);
    assert_eq!(operator.mgmt_hits.load(Ordering::SeqCst), 0);
    for query in ["from=2&to=1", "query=a&qu%65ry=b", "cursor=a%2Fb"] {
        let response = http
            .get(format!("{}/operator/history?{query}", operator.shell_base))
            .header("authorization", "Bearer operator-secret-token-value-1234")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 400, "{query}");
        let body: serde_json::Value = response.json().await.unwrap();
        assert_eq!(body["code"], "malformed-request", "{query}");
        assert_eq!(operator.token_hits.load(Ordering::SeqCst), 0, "{query}");
        assert_eq!(operator.mgmt_hits.load(Ordering::SeqCst), 0, "{query}");
    }
    let response = http
        .get(format!("{}/operator/clients", operator.shell_base))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 401);
}

#[tokio::test]
async fn consumer_history_accepts_an_omitted_page_limit() {
    let fx = fixture(false, false).await;
    let response = client()
        .post(format!("{}/consumer/history", fx.shell_base))
        .json(&serde_json::json!({
            "client_id": "client-one",
            "client_assertion": CONSUMER_ASSERTION_ONE
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn consumer_invalid_source_is_a_local_request_error() {
    let fx = fixture(false, false).await;
    let response = client()
        .post(format!("{}/consumer/projection", fx.shell_base))
        .json(&serde_json::json!({
            "client_id": "client-one",
            "client_assertion": CONSUMER_ASSERTION_ONE,
            "subject": "subject-demo-alex",
            "owner_presentation_grant_id": "owner-grant-consumer-00001",
            "purpose": "living_record",
            "recipient": "example://context",
            "period_starts_at_unix_seconds": 0,
            "period_ends_at_unix_seconds": 10,
            "sources": [""]
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let problem: serde_json::Value = response.json().await.unwrap();
    assert_eq!(problem["code"], "malformed-request");
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn history_and_inventory_routes_forward_only_after_their_scope_gate() {
    let fx = fixture(false, false).await;
    let http = client();
    let response = http
        .post(format!("{}/consumer/history", fx.shell_base))
        .json(&serde_json::json!({
            "client_id": "client-one",
            "client_assertion": CONSUMER_ASSERTION_ONE,
            "limit": 1,
            "kind": "claim-submitted"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let page: serde_json::Value = response.json().await.unwrap();
    assert_eq!(page["events"][0]["event_id"], "evt-bridge-1");
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 1);

    let response = http
        .post(format!("{}/consumer/history/detail", fx.shell_base))
        .json(&serde_json::json!({
            "client_id": "client-one",
            "client_assertion": CONSUMER_ASSERTION_TWO,
            "event_id": "evt-bridge-1"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let detail: serde_json::Value = response.json().await.unwrap();
    assert_eq!(detail["event"]["event_id"], "evt-bridge-1");
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 2);

    let operator = fixture(false, true).await;
    let response = http
        .get(format!(
            "{}/operator/history?limit=1&kind=claim-submitted&from=1&to=2&query=claim",
            operator.shell_base
        ))
        .header("authorization", "Bearer operator-secret-token-value-1234")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let page: serde_json::Value = response.json().await.unwrap();
    assert_eq!(page["events"][0]["event_id"], "evt-management-1");

    let response = http
        .get(format!(
            "{}/operator/history/evt-management-1",
            operator.shell_base
        ))
        .header("authorization", "Bearer operator-secret-token-value-1234")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let detail: serde_json::Value = response.json().await.unwrap();
    assert_eq!(detail["event"]["event_id"], "evt-management-1");

    let response = http
        .get(format!("{}/operator/clients", operator.shell_base))
        .header("authorization", "Bearer operator-secret-token-value-1234")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let clients: serde_json::Value = response.json().await.unwrap();
    assert_eq!(clients["clients"][0]["registration_status"], "approved");
    assert!(operator.mgmt_hits.load(Ordering::SeqCst) >= 4);
}

const CONSUMER_ASSERTION_ONE: &str = "aGVhZGVy.Y2xhaW1zLW9uZQ.c2lnbmF0dXJlLW9uZQ";
const CONSUMER_ASSERTION_TWO: &str = "aGVhZGVy.Y2xhaW1zLXR3bw.c2lnbmF0dXJlLXR3bw";

#[tokio::test]
async fn consumer_config_serves_token_audience() {
    let fx = fixture(false, false).await;
    let response = client()
        .get(format!("{}/consumer/config", fx.shell_base))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(
        body["token_audience"],
        "https://ratahq.internal/api/v1/token"
    );
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn consumer_page_and_script_serve_with_document_csp() {
    let fx = fixture(false, false).await;
    let http = client();
    for (path, content_type, marker) in [
        ("/consumer", "text/html", "/static/consumer.js"),
        ("/static/consumer.js", "application/javascript", ""),
        (
            "/static/signing.js",
            "application/javascript",
            "signClientAssertion",
        ),
        (
            "/static/noble-ed25519.js",
            "application/javascript",
            "noble-ed25519",
        ),
    ] {
        let response = http
            .get(format!("{}{path}", fx.shell_base))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200, "{path}");
        assert!(
            response.headers()["content-type"]
                .to_str()
                .unwrap()
                .starts_with(content_type),
            "{path}"
        );
        assert_eq!(
            response.headers()["content-security-policy"],
            "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
            "{path}"
        );
        let text = response.text().await.unwrap();
        assert!(text.contains(marker), "{path} carries {marker}");
    }
}

#[tokio::test]
async fn consumer_verify_exchanges_once_and_returns_metadata_only() {
    let fx = fixture(false, false).await;
    let response = client()
        .post(format!("{}/consumer/verify", fx.shell_base))
        .json(&serde_json::json!({
            "client_id": "consumer-one",
            "client_assertion": CONSUMER_ASSERTION_ONE,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let body: serde_json::Value = response.json().await.unwrap();
    assert!(body["expires_at"].is_u64());
    assert_eq!(body["scope"], serde_json::json!(["trust-submit"]));
    assert!(
        body.get("access_token").is_none(),
        "grant carries expiry and scope alone"
    );
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 1);
    let exchanged = fx.exchanged.lock().unwrap();
    assert_eq!(
        exchanged.as_slice(),
        &[("consumer-one".to_owned(), CONSUMER_ASSERTION_ONE.to_owned())],
        "exactly one exchange of the supplied assertion"
    );
    assert_eq!(fx.mgmt_hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn consumer_access_reads_the_callers_own_term_with_one_exchange() {
    let fx = fixture(false, false).await;
    let response = client()
        .post(format!("{}/consumer/access", fx.shell_base))
        .json(&serde_json::json!({
            "client_id": "consumer-one",
            "client_assertion": CONSUMER_ASSERTION_ONE,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["result"]["access_ends_at_unix_seconds"], 1_800_000_000);
    assert_eq!(body["result"]["renewal_due"], true);
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 1);
    assert_eq!(fx.mgmt_hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn consumer_submit_exchanges_one_assertion_per_call_without_reuse() {
    let fx = fixture(false, false).await;
    let http = client();
    for assertion in [CONSUMER_ASSERTION_ONE, CONSUMER_ASSERTION_TWO] {
        let response = http
            .post(format!("{}/consumer/typed-claims", fx.shell_base))
            .json(&serde_json::json!({
                "client_id": "consumer-one",
                "client_assertion": assertion,
                "claim": {"signal_type": "community:appreciation/v1"},
                "expected_participation_epoch": 1,
                "owner_presentation_grant_id": "owner-grant-consumer-00001"
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        let key = response.headers()["idempotency-key"]
            .to_str()
            .unwrap()
            .to_owned();
        assert_eq!(key.len(), 32, "generated key is echoed in the header");
        let body: serde_json::Value = response.json().await.unwrap();
        assert_eq!(body["result"]["operation_id"], OP_ID);
    }
    // Two actions, two distinct assertions, two exchanges: nothing cached, nothing retried.
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 2);
    let exchanged = fx.exchanged.lock().unwrap();
    assert_eq!(exchanged.len(), 2);
    assert_eq!(exchanged[0].1, CONSUMER_ASSERTION_ONE);
    assert_eq!(exchanged[1].1, CONSUMER_ASSERTION_TWO);
    assert_eq!(fx.mgmt_hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn consumer_lifecycle_projection_and_dispute_round_trip() {
    let fx = fixture(false, false).await;
    let http = client();
    let upstream_request = serde_json::json!({
        "event": {
            "event_id": "event-consumer-0001",
            "target_claim_id": "claim-consumer-0001",
            "kind": "Dispute",
            "actor": "subject-demo-alex",
            "reason": "consumer requested review",
            "occurred_at_unix_seconds": 1788609600_u64,
            "replacement_claim_id": null
        }
    });
    let response = http
        .post(format!("{}/consumer/lifecycle-events", fx.shell_base))
        .json(&serde_json::json!({
            "client_id": "consumer-one",
            "client_assertion": CONSUMER_ASSERTION_ONE,
            "event": upstream_request,
            "expected_participation_epoch": 1
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["received"], upstream_request);
    assert_eq!(body["result"]["state"], "disputed");

    let response = http
        .post(format!("{}/consumer/projection", fx.shell_base))
        .json(&serde_json::json!({
            "client_id": "consumer-one",
            "client_assertion": CONSUMER_ASSERTION_ONE,
            "subject": "subject-demo-alex",
            "owner_presentation_grant_id": "owner-grant-local-demo",
            "purpose": "living_record",
            "recipient": "context-local-demo",
            "period_starts_at_unix_seconds": 0,
            "period_ends_at_unix_seconds": 4102444800_u64,
            "after_claim_id": "claim-before-page",
            "limit": 1
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["subject"], "subject-demo-alex");
    assert_eq!(body["signals"][0]["state"], "disputed");

    let response = http
        .post(format!("{}/consumer/dispute-state", fx.shell_base))
        .json(&serde_json::json!({
            "client_id": "consumer-one",
            "client_assertion": CONSUMER_ASSERTION_ONE,
            "claim_id": OPAQUE_CLAIM_ID,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["claim_id"], OPAQUE_CLAIM_ID);
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 3);
    assert_eq!(fx.mgmt_hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn consumer_refuses_bad_identity_and_shape_before_upstream_access() {
    let fx = fixture(false, false).await;
    let http = client();
    for (label, client_id, assertion) in [
        ("bad-client-id", "-not-an-id-", CONSUMER_ASSERTION_ONE),
        ("flat-assertion", "consumer-one", "not-a-jwt"),
        ("empty-part", "consumer-one", "header..signature"),
    ] {
        let response = http
            .post(format!("{}/consumer/verify", fx.shell_base))
            .json(&serde_json::json!({
                "client_id": client_id,
                "client_assertion": assertion,
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 400, "{label}");
        let problem: serde_json::Value = response.json().await.unwrap();
        assert_eq!(problem["code"], "malformed-request", "{label}");
    }
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 0);
    assert!(fx.exchanged.lock().unwrap().is_empty());
    assert_eq!(fx.mgmt_hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn consumer_problem_mode_remaps_upstream_status() {
    let fx = fixture(true, false).await;
    let response = client()
        .post(format!("{}/consumer/typed-claims", fx.shell_base))
        .json(&serde_json::json!({
            "client_id": "consumer-one",
            "client_assertion": CONSUMER_ASSERTION_ONE,
            "claim": {"signal_type": "community:appreciation/v1"},
            "expected_participation_epoch": 1,
            "owner_presentation_grant_id": "owner-grant-consumer-00001"
        }))
        .send()
        .await
        .unwrap();
    // Upstream said 400; the table says claim-not-found is 404.
    assert_eq!(response.status(), 404);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["code"], "claim-not-found");
}

#[tokio::test]
async fn join_surface_is_absent_without_demo_routes() {
    let fx = fixture(false, true).await;
    let http = client();
    let response = http
        .get(format!("{}/join", fx.shell_base))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 404);
    let response = http
        .post(format!("{}/join/requests", fx.shell_base))
        .json(&filing_body())
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 404);
    assert_eq!(
        fx.mgmt_hits.load(Ordering::SeqCst),
        0,
        "absent join never reaches upstream"
    );
}

#[tokio::test]
async fn demo_surfaces_serve_clean_cut_documents_and_bundles_under_document_csp() {
    let fx = fixture(false, false).await;
    let http = client();
    let doc_csp = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";
    for (path, bundle) in [
        ("/", "/static/landing.js"),
        ("/workbench", "/static/workbench.js"),
        ("/join", "/static/join.js"),
        ("/consumer", "/static/consumer.js"),
    ] {
        let response = http
            .get(format!("{}{path}", fx.shell_base))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200, "{path}");
        assert_eq!(
            response.headers()["content-type"],
            "text/html; charset=utf-8",
            "{path}"
        );
        assert_eq!(
            response.headers()["content-security-policy"],
            doc_csp,
            "{path}"
        );
        let body = response.text().await.unwrap();
        assert!(body.contains(r#"<meta property="csp-nonce""#), "{path}");
        assert!(body.contains("/static/ratahq.css"), "{path}");
        assert!(body.contains(bundle), "{path} loads {bundle}");

        let js = http
            .get(format!("{}{bundle}", fx.shell_base))
            .send()
            .await
            .unwrap();
        assert_eq!(js.status(), 200, "{bundle}");
        assert_eq!(
            js.headers()["content-type"],
            "application/javascript; charset=utf-8",
            "{bundle}"
        );
        assert_eq!(js.headers()["content-security-policy"], doc_csp, "{bundle}");
    }
}

#[tokio::test]
async fn llms_handbooks_serve_under_demo_routes_and_hide_when_disabled() {
    let enabled = fixture(false, false).await;
    let disabled = fixture(false, true).await;
    let http = client();
    let doc_csp = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";
    for (path, needle) in [
        ("/llms.txt", "# RataHQ"),
        ("/llms-full.txt", "Idempotency-Key"),
    ] {
        let ok = http
            .get(format!("{}{path}", enabled.shell_base))
            .send()
            .await
            .unwrap();
        assert_eq!(ok.status(), 200, "{path}");
        assert_eq!(
            ok.headers()["content-type"],
            "text/plain; charset=utf-8",
            "{path}"
        );
        assert_eq!(ok.headers()["content-security-policy"], doc_csp, "{path}");
        let body = ok.text().await.unwrap();
        assert!(body.contains(needle), "{path} missing {needle}");

        let hidden = http
            .get(format!("{}{path}", disabled.shell_base))
            .send()
            .await
            .unwrap();
        assert_eq!(hidden.status(), 404, "{path} when demo routes disabled");
    }
}

#[tokio::test]
async fn consumer_surface_is_absent_without_demo_routes() {
    let fx = fixture(false, true).await;
    let http = client();
    let response = http
        .get(format!("{}/consumer", fx.shell_base))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 404);
    let response = http
        .get(format!("{}/consumer/config", fx.shell_base))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 404);
    let response = http
        .post(format!("{}/consumer/verify", fx.shell_base))
        .json(&serde_json::json!({
            "client_id": "consumer-one",
            "client_assertion": CONSUMER_ASSERTION_ONE,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 404);
    assert_eq!(fx.token_hits.load(Ordering::SeqCst), 0);
    assert_eq!(
        fx.mgmt_hits.load(Ordering::SeqCst),
        0,
        "absent consumer never reaches upstream"
    );
}

/// The end-person surface is not the shell's (P2 review, M3): `/me`, its script and the
/// subject API live on the dedicated subject host and are served by the API, so the shell
/// never receives the `__Host-` session cookie and no shell page shares its origin.
#[tokio::test]
async fn the_shell_serves_no_end_person_surface() {
    let fx = fixture(false, true).await;
    let http = client();
    for path in ["/me", "/static/me.js", "/api/v1/subject/session"] {
        let response = http
            .get(format!("{}{path}", fx.shell_base))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 404, "{path}");
    }
}
