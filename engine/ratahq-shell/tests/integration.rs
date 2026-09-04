//! End-to-end shell behavior against a mock upstream.
//!
//! The mock answers the token, typed-claim, and dispute-state contribution routes
//! and counts (then refuses) any `/api/v1/management/*` hit so the demo
//! role's isolation is observable.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    net::SocketAddr,
    sync::{
        Arc,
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
    config::ShellConfig,
};

const OP_ID: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const RAYA_CLAIM_ID: &str = "raya://orang/agusrahmat/amanah/event/3";

#[derive(Clone)]
struct MockState {
    mgmt_hits: Arc<AtomicUsize>,
    token_hits: Arc<AtomicUsize>,
    problem_mode: bool,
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
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"code": "claim-not-found", "detail": "gone"})),
        )
            .into_response();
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

async fn onboard() -> impl axum::response::IntoResponse {
    (
        StatusCode::OK,
        Json(serde_json::json!({"result": {"operation_id": OP_ID}})),
    )
}

async fn mgmt_fallback(State(state): State<MockState>) -> impl axum::response::IntoResponse {
    state.mgmt_hits.fetch_add(1, Ordering::SeqCst);
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        Json(serde_json::json!({"code": "serialization", "detail": "must never happen"})),
    )
}

use axum::response::IntoResponse as _;

fn mock_router(state: MockState) -> Router {
    let token_state = state.clone();
    Router::new()
        .route(
            "/api/v1/token",
            post(move || {
                let token_state = token_state.clone();
                async move {
                    token_state.token_hits.fetch_add(1, Ordering::SeqCst);
                    token().await.into_response()
                }
            }),
        )
        .route("/api/v1/contribution/typed-claims", post(submit))
        .route("/api/v1/contribution/claims/{id}/dispute-state", get(poll))
        .route("/api/v1/management/applications", post(onboard))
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
    _tasks: Vec<tokio::task::JoinHandle<()>>,
}

/// Both mocks always run: the public mock serves token+trust, the management
/// mock serves token+management and counts every request it receives. Shells
/// wired with management point at the second origin, so the demo role's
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
    let mock_state = MockState {
        mgmt_hits: Arc::clone(&mgmt_hits),
        token_hits: Arc::clone(&token_hits),
        problem_mode,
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
        .fallback({
            let mgmt_hits = Arc::clone(&mgmt_hits);
            move || {
                let mgmt_hits = Arc::clone(&mgmt_hits);
                async move {
                    mgmt_hits.fetch_add(1, Ordering::SeqCst);
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(serde_json::json!({"code": "serialization", "detail": "unexpected management path"})),
                    )
                        .into_response()
                }
            }
        });
    let mgmt_task = tokio::spawn(async move {
        axum::serve(mgmt_listener, mgmt_app.into_make_service())
            .await
            .unwrap();
    });
    let mgmt_origin = format!("http://{mgmt_addr}");
    let (management_base_url, operator_token) = if with_management {
        (Some(mgmt_origin), Some(std::fs::read(&token_path).unwrap()))
    } else {
        (None, None)
    };
    let config = ShellConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        base_url: mock_origin,
        token_audience: "https://ratahq.internal/api/v1/token".to_owned(),
        credential: Credential::load(&cred_path).unwrap(),
        client_id: "client-one".to_owned(),
        key_id: "key-one".to_owned(),
        management_base_url,
        operator_token,
        http_timeout: Duration::from_secs(10),
    };
    let state = tokio::task::spawn_blocking(move || ShellState::from_config(&config))
        .await
        .unwrap()
        .unwrap();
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
    let fx = fixture(false, true).await;
    let http = client();
    let response = http
        .post(format!("{}/demo/contribution/typed-claims", fx.shell_base))
        .json(&serde_json::json!({
            "claim": {"raya_act": "mandate_accounted"},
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
            "{}/demo/contribution/claims/raya:%2F%2Forang%2Fagusrahmat%2Famanah%2Fevent%2F3/dispute-state",
            fx.shell_base
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["claim_id"], RAYA_CLAIM_ID);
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
            "claim": {"raya_act": "mandate_accounted"},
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
                "claim": {"raya_act": "cached"},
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
