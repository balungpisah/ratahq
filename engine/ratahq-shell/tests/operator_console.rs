//! Operator console endpoints against an in-test upstream serving `/readyz`, `/metrics`, and the
//! management onboarding routes. The same mock serves as public edge and management origin.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::{
    net::SocketAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use ratahq_consumer_client::Credential;
use ratahq_shell::{
    app::{ShellState, build_router},
    config::{DemoRoutes, ShellConfig},
    console::SAMPLE_TTL,
};

const TOKEN: &str = "operator-console-secret-token-1234";
const OP_ID: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const DOC_CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";
const API_CSP: &str = "default-src 'none'; frame-ancestors 'none'";
const CONSOLE_ENDPOINTS: [&str; 7] = [
    "/operator/status",
    "/operator/readiness",
    "/operator/alerts",
    "/operator/activity",
    "/operator/operations",
    "/operator/history",
    "/operator/clients",
];
/// Rules evaluated from `ratahq-api` counter/histogram windows.
const WINDOWED_RULES: [&str; 9] = [
    "RataHQAuthenticationRefusalSurge",
    "RataHQAuthorizationOrIsolationRefusals",
    "RataHQStaleAuthorityRefusals",
    "RataHQIdempotencyConflicts",
    "RataHQCapacityExhausted",
    "RataHQRequestSizeRefusals",
    "RataHQDependencyUnavailable",
    "RataHQServerErrors",
    "RataHQSlowRequests",
];
#[derive(Clone, Default)]
struct Upstream {
    degraded: Arc<AtomicBool>,
    metrics_hits: Arc<AtomicUsize>,
    ready_hits: Arc<AtomicUsize>,
    metrics_delay_ms: Arc<AtomicU64>,
    metrics_in_flight: Arc<AtomicUsize>,
    metrics_max_in_flight: Arc<AtomicUsize>,
    oversized_metrics: Arc<AtomicBool>,
    registration_decided: Arc<AtomicBool>,
    registration_status: Arc<Mutex<String>>,
    /// Exposition lines appended to every normal `/metrics` response.
    extra_metrics: Arc<Mutex<String>>,
}

fn metrics_text(degraded: bool) -> String {
    let database = u8::from(!degraded);
    format!(
        "# HELP ratahq_build_info Build identity of the running process.\n\
# TYPE ratahq_build_info gauge\n\
ratahq_build_info{{version=\"0.1.1\"}} 1\n\
# HELP ratahq_process_start_time_seconds Unix time at which the process started.\n\
# TYPE ratahq_process_start_time_seconds gauge\n\
ratahq_process_start_time_seconds 1790000000.5\n\
# HELP ratahq_readiness Readiness component state; 1 is healthy.\n\
# TYPE ratahq_readiness gauge\n\
ratahq_readiness{{component=\"accepting\"}} 1\n\
ratahq_readiness{{component=\"database\"}} {database}\n\
ratahq_readiness{{component=\"service\"}} 1\n\
ratahq_readiness{{component=\"clock\"}} 1\n\
# TYPE ratahq_clock_drift_seconds gauge\n\
ratahq_clock_drift_seconds 0.003\n\
# TYPE ratahq_clock_steps_total counter\n\
ratahq_clock_steps_total{{direction=\"backward\"}} 0\n\
ratahq_clock_steps_total{{direction=\"forward\"}} 0\n\
# TYPE ratahq_provider_key_routes gauge\n\
ratahq_provider_key_routes{{state=\"failing\"}} 0\n\
ratahq_provider_key_routes{{state=\"expired\"}} 0\n\
# TYPE ratahq_identity_returns gauge\n\
ratahq_identity_returns{{state=\"notice-due\"}} 0\n\
ratahq_identity_returns{{state=\"waiting\"}} 0\n\
ratahq_identity_returns{{state=\"ready\"}} 0\n\
ratahq_identity_returns{{state=\"expired\"}} 0\n\
# TYPE ratahq_identity_returns_overruling_new gauge\n\
ratahq_identity_returns_overruling_new 0\n\
# TYPE ratahq_identity_return_notice_due_age_seconds gauge\n\
ratahq_identity_return_notice_due_age_seconds 0\n\
# TYPE ratahq_identity_return_objections_refused_total counter\n\
ratahq_identity_return_objections_refused_total 0\n\
# TYPE ratahq_startup_splits_pending gauge\n\
ratahq_startup_splits_pending 0\n\
# TYPE ratahq_startup_removed_sign_ins_open gauge\n\
ratahq_startup_removed_sign_ins_open 0\n\
# TYPE ratahq_access_remaining_seconds gauge\n\
ratahq_access_remaining_seconds{{role=\"operator\"}} 31536000\n\
# TYPE ratahq_http_requests_total counter\n\
ratahq_http_requests_total{{route=\"/api/v1/token\",method=\"POST\",status=\"200\"}} 12\n\
ratahq_http_requests_total{{route=\"/api/v1/contribution/typed-claims\",method=\"POST\",status=\"200\"}} 30\n\
ratahq_http_requests_total{{route=\"/api/v1/contribution/typed-claims\",method=\"POST\",status=\"409\"}} 2\n\
# TYPE ratahq_http_problems_total counter\n\
ratahq_http_problems_total{{code=\"claim-conflict\"}} 2\n\
ratahq_http_problems_total{{code=\"invalid-client\"}} 5\n\
# TYPE ratahq_http_request_duration_seconds histogram\n\
ratahq_http_request_duration_seconds_bucket{{route=\"/api/v1/token\",le=\"0.005\"}} 2\n\
ratahq_http_request_duration_seconds_bucket{{route=\"/api/v1/token\",le=\"0.01\"}} 10\n\
ratahq_http_request_duration_seconds_bucket{{route=\"/api/v1/token\",le=\"0.025\"}} 12\n\
ratahq_http_request_duration_seconds_bucket{{route=\"/api/v1/token\",le=\"1\"}} 12\n\
ratahq_http_request_duration_seconds_bucket{{route=\"/api/v1/token\",le=\"+Inf\"}} 12\n\
ratahq_http_request_duration_seconds_sum{{route=\"/api/v1/token\"}} 0.12\n\
ratahq_http_request_duration_seconds_count{{route=\"/api/v1/token\"}} 12\n\
ratahq_http_request_duration_seconds_bucket{{route=\"/api/v1/contribution/typed-claims\",le=\"0.1\"}} 31\n\
ratahq_http_request_duration_seconds_bucket{{route=\"/api/v1/contribution/typed-claims\",le=\"1\"}} 32\n\
ratahq_http_request_duration_seconds_bucket{{route=\"/api/v1/contribution/typed-claims\",le=\"+Inf\"}} 32\n\
ratahq_http_request_duration_seconds_sum{{route=\"/api/v1/contribution/typed-claims\"}} 1.6\n\
ratahq_http_request_duration_seconds_count{{route=\"/api/v1/contribution/typed-claims\"}} 32\n"
    )
}

async fn upstream_ready(State(upstream): State<Upstream>) -> Response {
    upstream.ready_hits.fetch_add(1, Ordering::SeqCst);
    if upstream.degraded.load(Ordering::SeqCst) {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({"status": "not-ready"})),
        )
            .into_response()
    } else {
        (StatusCode::OK, Json(serde_json::json!({"status": "ready"}))).into_response()
    }
}

async fn upstream_metrics(State(upstream): State<Upstream>) -> Response {
    // Read before counting the hit: a test that changes `extra_metrics` after observing N hits
    // knows those N responses did not include the change.
    let extra = upstream.extra_metrics.lock().unwrap().clone();
    upstream.metrics_hits.fetch_add(1, Ordering::SeqCst);
    let delay = upstream.metrics_delay_ms.load(Ordering::SeqCst);
    if delay > 0 {
        let now = upstream.metrics_in_flight.fetch_add(1, Ordering::SeqCst) + 1;
        upstream
            .metrics_max_in_flight
            .fetch_max(now, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_millis(delay)).await;
        upstream.metrics_in_flight.fetch_sub(1, Ordering::SeqCst);
    }
    if upstream.oversized_metrics.load(Ordering::SeqCst) {
        let mut text = metrics_text(false);
        while text.len() <= 1024 * 1024 {
            text.push_str("# padding comment line to exceed the one mebibyte metrics cap\n");
        }
        return (
            StatusCode::OK,
            [("content-type", "text/plain; version=0.0.4")],
            text,
        )
            .into_response();
    }
    let mut text = metrics_text(upstream.degraded.load(Ordering::SeqCst));
    text.push_str(&extra);
    (
        StatusCode::OK,
        [("content-type", "text/plain; version=0.0.4")],
        text,
    )
        .into_response()
}

async fn upstream_token() -> Response {
    let expires_at = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
        + 600;
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "access_token": "upstream-access-token",
            "token_type": "Bearer",
            "expires_at": expires_at,
            "scope": ["management"],
        })),
    )
        .into_response()
}

async fn upstream_onboard(body: axum::body::Bytes) -> Response {
    if String::from_utf8_lossy(&body).contains("app-refused") {
        return support::problem(
            StatusCode::UNPROCESSABLE_ENTITY,
            "application-onboarding-closed",
            "onboarding closed",
        );
    }
    (
        StatusCode::OK,
        Json(serde_json::json!({"result": {
            "operation_id": OP_ID,
            "client_id": "client-new",
            "workload_id": "workload-new",
            "application_id": "app-one",
            "tenant_id": "tenant-one"
        }})),
    )
        .into_response()
}

async fn upstream_operation(axum::extract::Path(id): axum::extract::Path<String>) -> Response {
    (
        StatusCode::OK,
        Json(serde_json::json!({"result": {
            "operation_id": id,
            "client_id": "client-new",
            "workload_id": "workload-new",
            "application_id": "app-one",
            "tenant_id": "tenant-one"
        }})),
    )
        .into_response()
}

async fn upstream_lifecycle(
    axum::extract::Path(client_id): axum::extract::Path<String>,
    headers: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    // Mirror the contract shape: epochs plus a nested action object. A shell that
    // forwards anything else fails its forward tests here, not live.
    let shape_ok = serde_json::from_slice::<serde_json::Value>(&body)
        .ok()
        .and_then(|value| {
            let epochs = [
                "expected_client_epoch",
                "expected_key_epoch",
                "expected_grant_epoch",
            ]
            .iter()
            .all(|field| value.get(field).is_some_and(|epoch| epoch.is_u64()));
            let created = value
                .get("created_at_unix_seconds")
                .is_some_and(|created| created.is_u64());
            let inner = value.get("action")?;
            let action_ok = match inner.get("action")?.as_str()? {
                "rotate-key" => {
                    inner.get("key_id").is_some_and(|id| id.is_string())
                        && inner
                            .get("verifying_key")
                            .is_some_and(|key| key.is_string())
                }
                "disable-authority" | "renew-access" => {
                    inner.get("key_id").is_none() && inner.get("verifying_key").is_none()
                }
                _ => false,
            };
            Some(epochs && created && action_ok)
        })
        .unwrap_or(false);
    if !shape_ok {
        return support::problem(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "upstream mock: lifecycle body is not the contract shape",
        );
    }
    if client_id.contains("client-refused") {
        return support::problem(
            StatusCode::UNPROCESSABLE_ENTITY,
            "client-lifecycle-self-refused",
            "lifecycle refused",
        );
    }
    let text = String::from_utf8_lossy(&body);
    let action = if text.contains("disable-authority") {
        "disable-authority"
    } else if text.contains("renew-access") {
        "renew-access"
    } else {
        "rotate-key"
    };
    (
        StatusCode::OK,
        Json(serde_json::json!({"result": {
            "operation_id": OP_ID,
            "client_id": client_id,
            "action": action,
            "state": "committed",
            "client_epoch": 1,
            "key_epoch": 2,
            "grant_epoch": 1,
            "idempotency_seen": headers
                .get("idempotency-key")
                .and_then(|v| v.to_str().ok())
                .unwrap_or(""),
        }})),
    )
        .into_response()
}

async fn upstream_application_lifecycle(
    axum::extract::Path(application_id): axum::extract::Path<String>,
    headers: axum::http::HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> Response {
    let fields = body.as_object().map(serde_json::Map::len);
    let state = match body["action"].as_str() {
        Some("suspend") => "suspended",
        Some("reactivate") => "active",
        _ => "",
    };
    if fields != Some(2) || state.is_empty() || !body["created_at_unix_seconds"].is_u64() {
        return support::problem(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "upstream mock: application lifecycle body is not the contract shape",
        );
    }
    if state == "active" {
        return support::problem(
            StatusCode::CONFLICT,
            "application-lifecycle-conflict",
            "the application is not suspended",
        );
    }
    Json(serde_json::json!({"result": {
        "operation_id": OP_ID,
        "application_id": application_id,
        "tenant_id": "tenant-one",
        "state": state,
        "idempotency_seen": headers["idempotency-key"].to_str().unwrap(),
    }}))
    .into_response()
}

fn registration_view(request_id: &str, status: &str) -> serde_json::Value {
    serde_json::json!({
        "request_id": request_id,
        "application_id": "application-applicant",
        "key_id": "key-applicant-v1",
        "verifying_key": "BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc",
        "contact": "applicant@example.test",
        "subjects": ["carol"],
        "status": status,
        "filed_by_client_id": "client-local-demo",
        "filed_at_unix_seconds": 1790269000_u64,
        "decided_by_client_id": null,
        "decided_at_unix_seconds": null,
        "decision_operation_id": null,
        "approved_client_id": null,
        "approved_workload_id": null,
        "tenant_id": null,
        "reason": null,
    })
}

async fn upstream_registration_list(
    State(upstream): State<Upstream>,
    axum::extract::Query(params): axum::extract::Query<std::collections::HashMap<String, String>>,
) -> Response {
    let status = params.get("status").cloned().unwrap_or_default();
    if !["pending", "approved", "refused", "all"].contains(&status.as_str()) {
        return support::problem(StatusCode::BAD_REQUEST, "malformed-request", "bad status");
    }
    let requests = if status == "pending" && upstream.registration_decided.load(Ordering::SeqCst) {
        Vec::new()
    } else {
        vec![registration_view(OP_ID, "pending")]
    };
    (
        StatusCode::OK,
        Json(serde_json::json!({"requests": requests})),
    )
        .into_response()
}

async fn upstream_registration_request(
    State(upstream): State<Upstream>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Response {
    let status = upstream.registration_status.lock().unwrap().clone();
    let status = if status.is_empty() {
        "pending"
    } else {
        status.as_str()
    };
    (StatusCode::OK, Json(registration_view(&id, status))).into_response()
}

async fn upstream_registration_decision(
    State(upstream): State<Upstream>,
    axum::extract::Path((id, action)): axum::extract::Path<(String, String)>,
    headers: axum::http::HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    // Mirror the contract shape: created_at plus an optional reason, which is a string when
    // present. Refusals without a reason are the API's 422; anything else malformed is its 400.
    let parsed: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
    let created_ok = parsed
        .get("created_at_unix_seconds")
        .is_some_and(|created| created.is_u64());
    let reason_ok = parsed
        .get("reason")
        .is_none_or(serde_json::Value::is_string);
    if !created_ok || !reason_ok || (action != "approve" && action != "refuse") {
        return support::problem(
            StatusCode::BAD_REQUEST,
            "malformed-request",
            "upstream mock: decision body is not the contract shape",
        );
    }
    if action == "refuse" && parsed.get("reason").is_none() {
        return support::problem(
            StatusCode::UNPROCESSABLE_ENTITY,
            "registration-decision-invalid",
            "a refusal must record a reason",
        );
    }
    let approved = action == "approve";
    upstream.registration_decided.store(true, Ordering::SeqCst);
    *upstream.registration_status.lock().unwrap() = if approved {
        "approved".to_owned()
    } else {
        "refused".to_owned()
    };
    (
        StatusCode::OK,
        Json(serde_json::json!({"result": {
            "operation_id": OP_ID,
            "request_id": id,
            "application_id": "application-applicant",
            "decision": if approved { "approved" } else { "refused" },
            "client_id": if approved { Some("client-application-applicant") } else { None },
            "workload_id": if approved { Some("workload-application-applicant") } else { None },
            "tenant_id": if approved { Some("tenant-local-demo") } else { None },
            "idempotency_seen": headers
                .get("idempotency-key")
                .and_then(|v| v.to_str().ok())
                .unwrap_or(""),
        }})),
    )
        .into_response()
}

async fn upstream_lifecycle_operation(
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Response {
    (
        StatusCode::OK,
        Json(serde_json::json!({"result": {
            "operation_id": id,
            "client_id": "client-one",
            "state": "committed",
        }})),
    )
        .into_response()
}

async fn upstream_dispute_state(
    axum::extract::Path((_application_id, claim_id)): axum::extract::Path<(String, String)>,
) -> Response {
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "claim_id": claim_id,
            "participation_epoch": 3,
            "state": "admitted",
            "lifecycle_event_ids": ["evt-one"],
        })),
    )
        .into_response()
}

async fn upstream_history() -> Response {
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "events": [{
                "event_id": "evt-management-1",
                "schema_version": 1,
                "scope": {
                    "client_id": "client-one",
                    "application_id": "application-one",
                    "tenant_id": "tenant-one"
                },
                "actor_client_id": "client-one",
                "kind": "client-onboarded",
                "target": {
                    "resource_type": "client",
                    "resource_id": "client-one",
                    "secondary_id": null
                },
                "operation_id": "operation-one",
                "recorded_at_unix_seconds": 1,
                "result_state": "active",
                "summary": {"label": "client-one", "state": "active"},
                "service_revision": 1
            }],
            "next_cursor": null,
            "upper_revision": 1,
            "has_more": false
        })),
    )
        .into_response()
}

async fn upstream_history_detail(
    axum::extract::Path(event_id): axum::extract::Path<String>,
) -> Response {
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "event": {
                "event_id": event_id,
                "schema_version": 1,
                "scope": {
                    "client_id": "client-one",
                    "application_id": "application-one",
                    "tenant_id": "tenant-one"
                },
                "actor_client_id": "client-one",
                "kind": "client-onboarded",
                "target": {
                    "resource_type": "client",
                    "resource_id": "client-one",
                    "secondary_id": null
                },
                "operation_id": "operation-one",
                "recorded_at_unix_seconds": 1,
                "result_state": "active",
                "summary": {"label": "client-one", "state": "active"},
                "service_revision": 1
            },
            "detail": {"label": "client-one", "state": "active"}
        })),
    )
        .into_response()
}

async fn upstream_clients() -> Response {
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

async fn spawn_upstream(upstream: Upstream) -> String {
    let app = Router::new()
        .route("/readyz", get(upstream_ready))
        .route("/metrics", get(upstream_metrics))
        .route("/api/v1/token", post(upstream_token))
        .route("/api/v1/management/applications", post(upstream_onboard))
        .route(
            "/api/v1/management/operations/{id}",
            get(upstream_operation),
        )
        .route(
            "/api/v1/management/applications/{application_id}/lifecycle",
            post(upstream_application_lifecycle),
        )
        .route(
            "/api/v1/management/clients/{client_id}/lifecycle",
            post(upstream_lifecycle),
        )
        .route(
            "/api/v1/management/client-lifecycle-operations/{id}",
            get(upstream_lifecycle_operation),
        )
        .route(
            "/api/v1/management/applications/{application_id}/claims/{claim_id}/dispute-state",
            get(upstream_dispute_state),
        )
        .route("/api/v1/management/history", get(upstream_history))
        .route(
            "/api/v1/management/history/{event_id}",
            get(upstream_history_detail),
        )
        .route("/api/v1/management/clients", get(upstream_clients))
        .route(
            "/api/v1/management/registration-requests",
            get(upstream_registration_list),
        )
        .route(
            "/api/v1/management/registration-requests/{id}",
            get(upstream_registration_request),
        )
        .route(
            "/api/v1/management/registration-requests/{id}/{action}",
            post(upstream_registration_decision),
        )
        .with_state(upstream);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app.into_make_service())
            .await
            .unwrap();
    });
    format!("http://{addr}")
}

async fn spawn_shell(base_url: String, management: Option<String>) -> String {
    spawn_shell_with(base_url, management, DemoRoutes::Enabled)
        .await
        .0
}

async fn spawn_shell_with(
    base_url: String,
    management: Option<String>,
    demo_routes: DemoRoutes,
) -> (String, ShellState) {
    // Management + demo routes is a refused combination: a shell holding the
    // operator credential must run with demo routes disabled.
    let demo_routes = if management.is_some() {
        DemoRoutes::Disabled
    } else {
        demo_routes
    };
    let mut config = ShellConfig::builder(
        base_url,
        "https://ratahq.internal/api/v1/token",
        Credential::generate("client-one", "key-one").unwrap(),
    )
    .http_timeout(Duration::from_secs(3))
    .demo_routes(demo_routes);
    if let Some(management) = management {
        config = config.management(management, TOKEN.as_bytes().to_vec());
    }
    let state = ShellState::new(config.build().unwrap()).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr: SocketAddr = listener.local_addr().unwrap();
    let serve_state = state.clone();
    tokio::spawn(async move {
        axum::serve(
            listener,
            build_router(serve_state).into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    (format!("http://{addr}"), state)
}

/// Healthy mock used as both public edge and management origin.
async fn healthy_console() -> (String, Upstream) {
    let upstream = Upstream::default();
    let origin = spawn_upstream(upstream.clone()).await;
    let shell = spawn_shell(origin.clone(), Some(origin)).await;
    (shell, upstream)
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap()
}

async fn get_json(shell: &str, path: &str) -> (u16, serde_json::Value) {
    let response = client()
        .get(format!("{shell}{path}"))
        .header("authorization", format!("Bearer {TOKEN}"))
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap())
}

async fn activity_events(shell: &str) -> Vec<serde_json::Value> {
    let (status, body) = get_json(shell, "/operator/activity?limit=500").await;
    assert_eq!(status, 200, "{body}");
    body["events"].as_array().unwrap().clone()
}

#[tokio::test]
async fn every_console_endpoint_enforces_the_operator_gate() {
    let (shell, _upstream) = healthy_console().await;
    let disabled_origin = spawn_upstream(Upstream::default()).await;
    let disabled = spawn_shell(disabled_origin, None).await;
    let http = client();
    let mut endpoints: Vec<String> = CONSOLE_ENDPOINTS.iter().map(ToString::to_string).collect();
    endpoints.push(format!("/operator/client-lifecycle-operations/{OP_ID}"));
    endpoints
        .push("/operator/applications/application-demo/claims/claim-abc/dispute-state".to_owned());
    endpoints.push("/operator/registration-requests".to_owned());
    endpoints.push(format!("/operator/registration-requests/{OP_ID}"));
    for path in &endpoints {
        let ok = http
            .get(format!("{shell}{path}"))
            .header("authorization", format!("Bearer {TOKEN}"))
            .send()
            .await
            .unwrap();
        assert_eq!(ok.status(), 200, "{path} with the bearer");
        assert_eq!(ok.headers()["content-security-policy"], API_CSP, "{path}");

        for (label, auth) in [
            ("wrong", Some("Bearer wrong-operator-token-value")),
            ("missing", None),
        ] {
            let mut request = http.get(format!("{shell}{path}"));
            if let Some(auth) = auth {
                request = request.header("authorization", auth);
            }
            let response = request.send().await.unwrap();
            assert_eq!(response.status(), 401, "{path} {label} token");
            assert_eq!(
                response.headers()["content-type"],
                "application/problem+json"
            );
            let body: serde_json::Value = response.json().await.unwrap();
            assert_eq!(body["code"], "invalid-token", "{path} {label} token");
        }

        let response = http
            .get(format!("{disabled}{path}"))
            .header("authorization", format!("Bearer {TOKEN}"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 404, "{path} role disabled");
        let body: serde_json::Value = response.json().await.unwrap();
        assert_eq!(body["code"], "not-found", "{path} role disabled");
    }
}

#[tokio::test]
async fn status_reports_shell_start_and_uptime() {
    let (shell, _upstream) = healthy_console().await;
    let (status, body) = get_json(&shell, "/operator/status").await;
    assert_eq!(status, 200);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let started = body["started_at_unix_seconds"].as_u64().unwrap();
    assert!(started <= now && now - started < 60, "{body}");
    assert!(body["uptime_seconds"].as_u64().unwrap() < 60);
    assert_eq!(body["management_enabled"], true);
    assert_eq!(body["client_id"], "client-one");
}

#[tokio::test]
async fn readiness_and_alerts_reflect_a_healthy_upstream() {
    let (shell, upstream) = healthy_console().await;
    let (status, readiness) = get_json(&shell, "/operator/readiness").await;
    assert_eq!(status, 200, "{readiness}");
    assert!(readiness["observed_at_unix_ms"].as_u64().unwrap() > 0);
    assert_eq!(readiness["shell"]["state"], "live");
    assert_eq!(readiness["shell"]["version"], env!("CARGO_PKG_VERSION"));
    assert!(readiness["shell"]["started_at_unix_seconds"].is_u64());
    let probes = readiness["probes"].as_array().unwrap();
    assert_eq!(probes.len(), 2);
    for (probe, target) in probes.iter().zip(["edge", "management"]) {
        assert_eq!(probe["target"], target);
        assert_eq!(probe["state"], "ready");
        assert_eq!(probe["http_status"], 200);
        assert!(probe["latency_ms"].is_u64());
    }
    let process = &readiness["process"];
    assert_eq!(process["version"], "0.1.1");
    assert_eq!(process["started_at_unix_seconds"], 1_790_000_000.5);
    assert_eq!(process["clock_drift_seconds"], 0.003);
    assert_eq!(
        process["clock_steps"],
        serde_json::json!({"backward": 0, "forward": 0})
    );
    let components = process["components"].as_array().unwrap();
    assert_eq!(components.len(), 4);
    assert!(components.iter().all(|c| c["healthy"] == true));
    assert_eq!(components[1]["name"], "database");
    assert!(readiness["process_error"].is_null());

    let (status, alerts) = get_json(&shell, "/operator/alerts").await;
    assert_eq!(status, 200);
    assert_eq!(alerts["source"], "shell-derived");
    let list = alerts["alerts"].as_array().unwrap();
    assert!(list.iter().all(|a| a["state"] == "ok"), "{alerts}");
    for alert in list {
        assert!(alert["since_unix_ms"].is_u64(), "{alert}");
        assert!(alert["summary"].is_string());
        assert!(alert["severity"] == "page" || alert["severity"] == "warn");
    }
    let ids: Vec<_> = list.iter().map(|a| a["id"].as_str().unwrap()).collect();
    for id in [
        "RataHQTargetDown",
        "RataHQNotAccepting",
        "RataHQSignInProviderKeyRefreshFailing",
        "RataHQSignInProviderKeysExpired",
        "RataHQListedSplitPending",
        "RataHQDatabaseUnhealthy",
        "RataHQRestarted",
        "RataHQRestartLoop",
        "RataHQAccessEnding",
        "RataHQAccessEndingSoon",
        "RataHQAccessEnded",
        "RataHQOperatorAccessUnknown",
        "ShellEdgeNotReady",
        "RataHQServerErrors",
    ] {
        assert!(ids.contains(&id), "{id} listed");
    }
    for id in WINDOWED_RULES {
        let alert = list.iter().find(|a| a["id"] == id).unwrap();
        assert_eq!(alert["state"], "ok", "{alert}");
        assert!(alert["since_unix_ms"].is_u64(), "{alert}");
    }
    assert_eq!(
        upstream.metrics_hits.load(Ordering::SeqCst),
        1,
        "reads inside the TTL share one sample"
    );
}

#[tokio::test]
async fn concurrent_console_reads_share_one_upstream_sample() {
    let (shell, upstream) = healthy_console().await;
    let (a, b, c, d) = tokio::join!(
        get_json(&shell, "/operator/readiness"),
        get_json(&shell, "/operator/alerts"),
        get_json(&shell, "/operator/alerts"),
        get_json(&shell, "/operator/readiness"),
    );
    for (status, _) in [&a, &b, &c, &d] {
        assert_eq!(*status, 200);
    }
    assert_eq!(upstream.metrics_hits.load(Ordering::SeqCst), 1);
    assert_eq!(a.1["observed_at_unix_ms"], d.1["observed_at_unix_ms"]);
}

#[tokio::test]
async fn degraded_upstream_fires_alerts_and_records_transitions() {
    let (shell, upstream) = healthy_console().await;
    let (_, before) = get_json(&shell, "/operator/alerts").await;
    let before_since = before["alerts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == "RataHQDatabaseUnhealthy")
        .unwrap()["since_unix_ms"]
        .as_u64()
        .unwrap();

    upstream.degraded.store(true, Ordering::SeqCst);
    // Past the cached sample's lifetime, so the next read samples the degraded upstream.
    tokio::time::sleep(SAMPLE_TTL + Duration::from_millis(100)).await;

    let (_, readiness) = get_json(&shell, "/operator/readiness").await;
    let probes = readiness["probes"].as_array().unwrap();
    assert!(
        probes
            .iter()
            .all(|p| p["state"] == "not-ready" && p["http_status"] == 503),
        "{readiness}"
    );
    let database = readiness["process"]["components"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["name"] == "database")
        .unwrap();
    assert_eq!(database["healthy"], false);

    let (_, alerts) = get_json(&shell, "/operator/alerts").await;
    let list = alerts["alerts"].as_array().unwrap();
    let database_alert = list
        .iter()
        .find(|a| a["id"] == "RataHQDatabaseUnhealthy")
        .unwrap();
    assert_eq!(
        database_alert["state"], "pending",
        "for: 1m has not elapsed"
    );
    assert_eq!(database_alert["severity"], "page");
    assert!(database_alert["since_unix_ms"].as_u64().unwrap() >= before_since);
    let edge_alert = list
        .iter()
        .find(|a| a["id"] == "ShellEdgeNotReady")
        .unwrap();
    assert_eq!(edge_alert["state"], "firing");
    assert_eq!(list[0]["state"], "firing");
    assert_eq!(list[0]["severity"], "page");
    assert_eq!(list[1]["state"], "pending");

    let events = activity_events(&shell).await;
    let has = |predicate: &dyn Fn(&serde_json::Value) -> bool| events.iter().any(predicate);
    assert!(
        has(&|e| e["kind"] == "readiness"
            && e["target"] == "edge"
            && e["from"] == "ready"
            && e["to"] == "not-ready"
            && e["level"] == "warn"),
        "{events:?}"
    );
    assert!(has(&|e| e["kind"] == "readiness"
        && e["target"] == "management"
        && e["to"] == "not-ready"));
    assert!(has(&|e| e["kind"] == "readiness"
        && e["target"] == "process.database"
        && e["from"] == "healthy"
        && e["to"] == "unhealthy"));
    assert!(
        has(&|e| e["kind"] == "alert"
            && e["alert"] == "RataHQDatabaseUnhealthy"
            && e["from"] == "ok"
            && e["to"] == "pending"
            && e["level"] == "warn"),
        "{events:?}"
    );
    for event in &events {
        assert!(event["seq"].is_u64() && event["at_unix_ms"].is_u64());
    }
}

#[tokio::test]
async fn unreachable_management_reports_target_down_and_unknown_gauges() {
    let upstream = Upstream::default();
    let edge = spawn_upstream(upstream).await;
    let shell = spawn_shell(edge, Some("http://127.0.0.1:1".to_owned())).await;

    let (status, readiness) = get_json(&shell, "/operator/readiness").await;
    assert_eq!(status, 200, "{readiness}");
    assert!(readiness["process"].is_null());
    assert_eq!(
        readiness["process_error"],
        serde_json::json!({"code": "unreachable", "http_status": null})
    );
    let probes = readiness["probes"].as_array().unwrap();
    assert_eq!(probes[0]["target"], "edge");
    assert_eq!(probes[0]["state"], "ready");
    assert_eq!(probes[1]["target"], "management");
    assert_eq!(probes[1]["state"], "unreachable");
    assert!(probes[1]["http_status"].is_null());
    assert!(probes[1]["latency_ms"].is_null());

    let (_, alerts) = get_json(&shell, "/operator/alerts").await;
    let list = alerts["alerts"].as_array().unwrap();
    let state = |id: &str| {
        list.iter().find(|a| a["id"] == id).unwrap()["state"]
            .as_str()
            .unwrap()
            .to_owned()
    };
    assert_eq!(
        state("RataHQTargetDown"),
        "pending",
        "for: 1m has not elapsed"
    );
    assert_eq!(list[0]["id"], "RataHQTargetDown");
    for id in [
        "RataHQNotAccepting",
        "RataHQDatabaseUnhealthy",
        "RataHQRestarted",
        "RataHQRestartLoop",
    ]
    .into_iter()
    .chain(WINDOWED_RULES)
    {
        assert_eq!(state(id), "unknown", "{id}");
    }
    assert_eq!(state("ShellEdgeNotReady"), "ok");

    let events = activity_events(&shell).await;
    assert!(events.iter().any(|e| e["kind"] == "alert"
        && e["alert"] == "RataHQTargetDown"
        && e["to"] == "pending"
        && e["level"] == "warn"));
    assert!(events.iter().any(|e| e["kind"] == "readiness"
        && e["target"] == "management"
        && e["to"] == "unreachable"));
}

/// The background sampler builds window history with no console read: an increase between two
/// background samples fires, where a first read-time observation would only baseline it.
#[tokio::test]
async fn background_sampler_builds_alert_history_without_console_reads() {
    let upstream = Upstream::default();
    let origin = spawn_upstream(upstream.clone()).await;
    let (shell, state) = spawn_shell_with(origin.clone(), Some(origin), DemoRoutes::Disabled).await;
    let sampler = state
        .spawn_alert_sampler(Duration::from_millis(100))
        .unwrap();
    let wait_for_hits = |at_least: usize| {
        let hits = Arc::clone(&upstream.metrics_hits);
        async move {
            tokio::time::timeout(Duration::from_secs(5), async {
                while hits.load(Ordering::SeqCst) < at_least {
                    tokio::time::sleep(Duration::from_millis(20)).await;
                }
            })
            .await
            .expect("background sampler did not scrape");
        }
    };
    wait_for_hits(1).await;
    *upstream.extra_metrics.lock().unwrap() =
        "ratahq_http_problems_total{code=\"idempotency-conflict\"} 1\n".to_owned();
    wait_for_hits(2).await;

    let (status, alerts) = get_json(&shell, "/operator/alerts").await;
    assert_eq!(status, 200, "{alerts}");
    let conflicts = alerts["alerts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == "RataHQIdempotencyConflicts")
        .unwrap();
    assert_eq!(conflicts["state"], "firing", "{alerts}");
    sampler.abort();
}

#[tokio::test]
async fn activity_feed_excludes_console_polling_and_keeps_refusals() {
    let (shell, _upstream) = healthy_console().await;
    let http = client();
    for path in [
        "/operator",
        "/static/ratahq.css",
        "/static/runtime.js",
        "/static/signing.js",
        "/static/operator.js",
        "/healthz",
        "/readyz",
    ] {
        let response = http.get(format!("{shell}{path}")).send().await.unwrap();
        assert_eq!(response.status(), 200, "{path}");
    }
    for path in ["/operator/status", "/operator/alerts"] {
        assert_eq!(get_json(&shell, path).await.0, 200);
    }
    let refused = http
        .get(format!("{shell}/operator/status"))
        .header("authorization", "Bearer wrong-operator-token-value")
        .send()
        .await
        .unwrap();
    assert_eq!(refused.status(), 401);
    let refused_id = refused.headers()["x-request-id"]
        .to_str()
        .unwrap()
        .to_owned();
    let raw = http
        .get(format!("{shell}/raw-path-secret-marker"))
        .header("authorization", format!("Bearer {TOKEN}"))
        .send()
        .await
        .unwrap();
    assert_eq!(raw.status(), 404);
    let posted = http.post(format!("{shell}/healthz")).send().await.unwrap();
    assert_eq!(posted.status(), 405);

    let (status, body) = get_json(&shell, "/operator/activity").await;
    assert_eq!(status, 200);
    assert_eq!(body["capacity"], 500);
    assert!(body["since_unix_ms"].as_u64().unwrap() > 0);
    let text = body.to_string();
    assert!(!text.contains(TOKEN), "bearer token leaked: {text}");
    assert!(!text.contains("wrong-operator-token-value"));
    assert!(!text.contains("raw-path-secret-marker"), "raw path leaked");
    assert!(!text.contains("Bearer"));

    let events = body["events"].as_array().unwrap();
    let requests: Vec<_> = events.iter().filter(|e| e["kind"] == "request").collect();
    assert!(
        requests
            .iter()
            .all(|e| e["status"].as_u64().unwrap() >= 400),
        "2xx console polling must not be recorded: {requests:?}"
    );
    let unauthorized = requests
        .iter()
        .find(|e| e["request_id"] == refused_id.as_str())
        .expect("operator 401 recorded");
    assert_eq!(unauthorized["route"], "/operator/status");
    assert_eq!(unauthorized["method"], "GET");
    assert_eq!(unauthorized["status"], 401);
    assert_eq!(unauthorized["level"], "warn");
    assert!(unauthorized["duration_ms"].is_u64());
    assert!(
        requests
            .iter()
            .any(|e| e["route"] == "unmatched" && e["status"] == 404)
    );
    assert!(
        requests
            .iter()
            .any(|e| e["route"] == "/healthz" && e["method"] == "POST" && e["status"] == 405)
    );
    let seqs: Vec<u64> = events.iter().map(|e| e["seq"].as_u64().unwrap()).collect();
    assert!(seqs.windows(2).all(|w| w[0] > w[1]), "newest first");
    assert_eq!(body["latest_seq"], seqs[0]);
}

#[tokio::test]
async fn activity_after_filter_limit_and_strict_query() {
    let (shell, _upstream) = healthy_console().await;
    let http = client();
    for _ in 0..3 {
        http.get(format!("{shell}/operator/status"))
            .send()
            .await
            .unwrap();
    }
    let (_, first) = get_json(&shell, "/operator/activity").await;
    let latest = first["latest_seq"].as_u64().unwrap();
    assert!(latest >= 3);

    let (_, empty) = get_json(&shell, &format!("/operator/activity?after={latest}")).await;
    assert_eq!(empty["events"], serde_json::json!([]));
    assert_eq!(empty["latest_seq"], latest);

    let (_, one) = get_json(&shell, "/operator/activity?limit=1").await;
    assert_eq!(one["events"].as_array().unwrap().len(), 1);
    assert_eq!(one["events"][0]["seq"], latest);

    let (_, tail) = get_json(&shell, &format!("/operator/activity?after={}", latest - 2)).await;
    let seqs: Vec<u64> = tail["events"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["seq"].as_u64().unwrap())
        .collect();
    assert_eq!(seqs, [latest, latest - 1]);

    for query in [
        "unknown=1",
        "limit=0",
        "limit=501",
        "after=abc",
        "after=-1",
        "limit=1&limit=2",
    ] {
        let (status, body) = get_json(&shell, &format!("/operator/activity?{query}")).await;
        assert_eq!(status, 400, "{query}: {body}");
        assert_eq!(body["code"], "malformed-request", "{query}");
    }
    let unauthenticated = http
        .get(format!("{shell}/operator/activity?limit=0"))
        .send()
        .await
        .unwrap();
    assert_eq!(
        unauthenticated.status(),
        401,
        "gate runs before query parsing"
    );
}

#[tokio::test]
async fn operations_history_records_onboards_and_lookup_checks() {
    let (shell, _upstream) = healthy_console().await;
    let http = client();
    let (status, empty) = get_json(&shell, "/operator/operations").await;
    assert_eq!(status, 200);
    assert_eq!(
        empty,
        serde_json::json!({"operations": [], "capacity": 100})
    );

    let accepted = http
        .post(format!("{shell}/operator/applications"))
        .header("authorization", format!("Bearer {TOKEN}"))
        .json(&serde_json::json!({
            "application_id": "app-one",
            "idempotency_key": "abcdefghijklmnopqrstuvwxyz123456",
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(accepted.status(), 200);
    let accepted_id = accepted.headers()["x-request-id"]
        .to_str()
        .unwrap()
        .to_owned();
    let refused = http
        .post(format!("{shell}/operator/applications"))
        .header("authorization", format!("Bearer {TOKEN}"))
        .json(&serde_json::json!({
            "application_id": "app-refused",
            "idempotency_key": "zyxwvutsrqponmlkjihgfedcba654321",
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(refused.status(), 422);
    let refused_body: serde_json::Value = refused.json().await.unwrap();
    assert_eq!(refused_body["code"], "application-onboarding-closed");

    let (_, history) = get_json(&shell, "/operator/operations").await;
    let entries = history["operations"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["application_id"], "app-refused");
    assert_eq!(entries[0]["outcome"], "refused");
    assert_eq!(entries[0]["status"], 422);
    assert_eq!(entries[0]["code"], "application-onboarding-closed");
    assert!(entries[0]["operation_id"].is_null());
    assert_eq!(entries[1]["application_id"], "app-one");
    assert_eq!(entries[1]["outcome"], "accepted");
    assert_eq!(entries[1]["status"], 200);
    assert!(entries[1]["code"].is_null());
    assert_eq!(entries[1]["request_id"], accepted_id.as_str());
    assert_eq!(entries[1]["operation_id"], OP_ID);
    assert!(entries[1]["last_state"].is_null());
    assert!(entries[1]["last_checked_at_unix_ms"].is_null());
    assert!(entries[1]["submitted_at_unix_ms"].as_u64().unwrap() > 0);

    let (status, _) = get_json(&shell, &format!("/operator/operations/{OP_ID}")).await;
    assert_eq!(status, 200);
    let (_, history) = get_json(&shell, "/operator/operations").await;
    let checked = &history["operations"][1];
    assert!(checked["last_checked_at_unix_ms"].as_u64().unwrap() > 0);
    assert!(history["operations"][0]["last_checked_at_unix_ms"].is_null());

    let events = activity_events(&shell).await;
    let operator: Vec<_> = events.iter().filter(|e| e["kind"] == "operator").collect();
    assert_eq!(operator.len(), 2);
    assert_eq!(operator[0]["action"], "onboard");
    assert_eq!(operator[0]["outcome"], "refused");
    assert_eq!(operator[0]["level"], "warn");
    assert_eq!(operator[1]["outcome"], "accepted");
    assert_eq!(operator[1]["level"], "info");
    assert_eq!(operator[1]["operation_id"], OP_ID);
    assert_eq!(operator[1]["request_id"], accepted_id.as_str());
    assert!(!serde_json::Value::Array(events).to_string().contains(TOKEN));
}

const VERIFYING_KEY: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

async fn decision_post(
    shell: &str,
    request_id: &str,
    action: &str,
    body: serde_json::Value,
) -> (u16, serde_json::Value) {
    let response = client()
        .post(format!(
            "{shell}/operator/registration-requests/{request_id}/{action}"
        ))
        .header("authorization", format!("Bearer {TOKEN}"))
        .json(&body)
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap())
}

async fn lifecycle_post(
    shell: &str,
    client_id: &str,
    body: serde_json::Value,
) -> (u16, serde_json::Value) {
    let response = client()
        .post(format!("{shell}/operator/clients/{client_id}/lifecycle"))
        .header("authorization", format!("Bearer {TOKEN}"))
        .json(&body)
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap())
}

#[tokio::test]
async fn lifecycle_rotate_forwards_key_and_journals() {
    let (shell, _upstream) = healthy_console().await;
    let key = "lifecycle-idempotency-key-000001";
    let (status, body) = lifecycle_post(
        &shell,
        "client-one",
        serde_json::json!({
            "action": "rotate-key",
            "created_at_unix_seconds": 1790269000,
            "expected_client_epoch": 1,
            "expected_key_epoch": 1,
            "expected_grant_epoch": 1,
            "key_id": "key-two",
            "verifying_key": VERIFYING_KEY,
            "idempotency_key": key,
        }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["result"]["action"], "rotate-key");
    assert_eq!(body["result"]["idempotency_seen"], key);
    assert_eq!(body["result"]["client_epoch"], 1);
    assert_eq!(body["result"]["key_epoch"], 2);
    assert_eq!(body["result"]["grant_epoch"], 1);

    let (_, history) = get_json(&shell, "/operator/operations").await;
    let entries = history["operations"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["action"], "client-lifecycle");
    assert_eq!(entries[0]["application_id"], "client-one");
    assert_eq!(entries[0]["outcome"], "accepted");
    assert_eq!(entries[0]["operation_id"], OP_ID);
}

#[tokio::test]
async fn lifecycle_disable_forwards_and_refusals_journal() {
    let (shell, _upstream) = healthy_console().await;
    let (status, body) = lifecycle_post(
        &shell,
        "client-one",
        serde_json::json!({
            "action": "disable-authority",
            "created_at_unix_seconds": 1790269000,
            "expected_client_epoch": 1,
            "expected_key_epoch": 1,
            "expected_grant_epoch": 1,
            "idempotency_key": "lifecycle-idempotency-key-000002",
        }),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["result"]["action"], "disable-authority");

    let (status, refused) = lifecycle_post(
        &shell,
        "client-refused",
        serde_json::json!({
            "action": "disable-authority",
            "created_at_unix_seconds": 1790269000,
            "expected_client_epoch": 1,
            "expected_key_epoch": 1,
            "expected_grant_epoch": 1,
            "idempotency_key": "lifecycle-idempotency-key-000003",
        }),
    )
    .await;
    assert_eq!(status, 422, "{refused}");
    assert_eq!(refused["code"], "client-lifecycle-self-refused");

    let (_, history) = get_json(&shell, "/operator/operations").await;
    let entries = history["operations"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["action"], "client-lifecycle");
    assert_eq!(entries[0]["application_id"], "client-refused");
    assert_eq!(entries[0]["outcome"], "refused");
    assert_eq!(entries[0]["code"], "client-lifecycle-self-refused");
}

#[tokio::test]
async fn application_suspension_forwards_and_its_refusal_is_journaled() {
    let (shell, _upstream) = healthy_console().await;
    let post = async |application: &str, action: &str| {
        let response = client()
            .post(format!(
                "{shell}/operator/applications/{application}/lifecycle"
            ))
            .header("authorization", format!("Bearer {TOKEN}"))
            .json(&serde_json::json!({
                "action": action,
                "created_at_unix_seconds": 1790269000,
                "idempotency_key": "lifecycle-idempotency-key-000005",
            }))
            .send()
            .await
            .unwrap();
        let status = response.status().as_u16();
        (status, response.json::<serde_json::Value>().await.unwrap())
    };
    let (status, body) = post("application-one", "suspend").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["result"]["state"], "suspended");
    assert_eq!(
        body["result"]["idempotency_seen"],
        "lifecycle-idempotency-key-000005"
    );
    let (status, body) = post("application-one", "reactivate").await;
    assert_eq!(status, 409, "{body}");
    assert_eq!(body["code"], "application-lifecycle-conflict");
    // Refused here, so neither reaches the service or the journal.
    assert_eq!(post("application-one", "delete").await.0, 400);
    assert_eq!(post("Not%20Canonical", "suspend").await.0, 400);

    let (_, history) = get_json(&shell, "/operator/operations").await;
    let entries = history["operations"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[1]["action"], "application-lifecycle");
    assert_eq!(entries[1]["application_id"], "application-one");
    assert_eq!(entries[1]["last_state"], "suspended");
    assert_eq!(entries[0]["code"], "application-lifecycle-conflict");
}

#[tokio::test]
async fn lifecycle_renewal_forwards_and_takes_no_key() {
    let (shell, _upstream) = healthy_console().await;
    let mut renewal = serde_json::json!({
        "action": "renew-access",
        "created_at_unix_seconds": 1790269000,
        "expected_client_epoch": 1,
        "expected_key_epoch": 1,
        "expected_grant_epoch": 1,
        "idempotency_key": "lifecycle-idempotency-key-000004",
    });
    let (status, body) = lifecycle_post(&shell, "client-one", renewal.clone()).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["result"]["action"], "renew-access");

    renewal["key_id"] = "key-two".into();
    let (status, refused) = lifecycle_post(&shell, "client-one", renewal).await;
    assert_eq!(status, 400, "{refused}");
}

#[tokio::test]
async fn lifecycle_rejects_bad_identifiers_and_keys() {
    let (shell, _upstream) = healthy_console().await;
    let rotate = |key_id: &str, verifying_key: &str, idempotency_key: &str| {
        serde_json::json!({
            "action": "rotate-key",
            "created_at_unix_seconds": 1790269000,
            "expected_client_epoch": 1,
            "expected_key_epoch": 1,
            "expected_grant_epoch": 1,
            "key_id": key_id,
            "verifying_key": verifying_key,
            "idempotency_key": idempotency_key,
        })
    };
    let good_key = "lifecycle-idempotency-key-000004";

    let (status, body) = lifecycle_post(
        &shell,
        "-leading",
        rotate("key-two", VERIFYING_KEY, good_key),
    )
    .await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["code"], "malformed-request");

    let (status, body) = lifecycle_post(
        &shell,
        "client-one",
        rotate("trailing-", VERIFYING_KEY, good_key),
    )
    .await;
    assert_eq!(status, 400, "{body}");

    let (status, body) = lifecycle_post(
        &shell,
        "client-one",
        rotate("key-two", "too-short", good_key),
    )
    .await;
    assert_eq!(status, 400, "{body}");

    let noncanonical_tail = format!("{}B", "A".repeat(42));
    let (status, body) = lifecycle_post(
        &shell,
        "client-one",
        rotate("key-two", &noncanonical_tail, good_key),
    )
    .await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["code"], "malformed-request");

    let (status, body) =
        lifecycle_post(&shell, "client-one", rotate("key-two", VERIFYING_KEY, "x")).await;
    assert_eq!(status, 422, "{body}");
    assert_eq!(body["code"], "idempotency-key-invalid");

    let (status, body) = lifecycle_post(
        &shell,
        "client-one",
        serde_json::json!({
            "action": "disable-authority",
            "created_at_unix_seconds": 1790269000,
            "expected_client_epoch": 1,
            "expected_grant_epoch": 1,
            "idempotency_key": good_key,
        }),
    )
    .await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["code"], "malformed-request");

    // Nothing journaled: every refusal above happened before any upstream write.
    let (_, history) = get_json(&shell, "/operator/operations").await;
    assert_eq!(history["operations"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn lifecycle_operation_lookup_updates_journal() {
    let (shell, _upstream) = healthy_console().await;
    let (status, _) = lifecycle_post(
        &shell,
        "client-one",
        serde_json::json!({
            "action": "disable-authority",
            "created_at_unix_seconds": 1790269000,
            "expected_client_epoch": 1,
            "expected_key_epoch": 1,
            "expected_grant_epoch": 1,
            "idempotency_key": "lifecycle-idempotency-key-000005",
        }),
    )
    .await;
    assert_eq!(status, 200);
    let (status, read) = get_json(
        &shell,
        &format!("/operator/client-lifecycle-operations/{OP_ID}"),
    )
    .await;
    assert_eq!(status, 200, "{read}");
    assert_eq!(read["result"]["state"], "committed");
    let (_, history) = get_json(&shell, "/operator/operations").await;
    let entry = &history["operations"][0];
    assert_eq!(entry["last_state"], "committed");
    assert!(entry["last_checked_at_unix_ms"].as_u64().unwrap() > 0);
}

#[tokio::test]
async fn lifecycle_post_enforces_the_gate() {
    let (shell, _upstream) = healthy_console().await;
    let naked = client()
        .post(format!("{shell}/operator/clients/client-one/lifecycle"))
        .json(&serde_json::json!({
            "action": "disable-authority",
            "created_at_unix_seconds": 1790269000,
            "expected_client_epoch": 1,
            "expected_key_epoch": 1,
            "expected_grant_epoch": 1,
            "idempotency_key": "lifecycle-idempotency-key-000006",
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(naked.status(), 401);
    let body: serde_json::Value = naked.json().await.unwrap();
    assert_eq!(body["code"], "invalid-token");
}

#[tokio::test]
async fn operator_page_uses_document_csp_and_json_keeps_api_csp() {
    let (shell, _upstream) = healthy_console().await;
    let disabled_origin = spawn_upstream(Upstream::default()).await;
    let disabled = spawn_shell(disabled_origin, None).await;
    let http = client();
    for base in [&shell] {
        let page = http.get(format!("{base}/operator")).send().await.unwrap();
        assert_eq!(page.status(), 200);
        assert_eq!(page.headers()["content-type"], "text/html; charset=utf-8");
        assert_eq!(page.headers()["content-security-policy"], DOC_CSP);
        assert_eq!(page.headers()["x-content-type-options"], "nosniff");
        let html = page.text().await.unwrap();
        assert!(html.contains("/static/operator.js"));

        let script = http
            .get(format!("{base}/static/operator.js"))
            .send()
            .await
            .unwrap();
        assert_eq!(script.status(), 200);
        assert_eq!(
            script.headers()["content-type"],
            "application/javascript; charset=utf-8"
        );
        assert_eq!(script.headers()["content-security-policy"], DOC_CSP);
    }
    // Management-disabled shell: /operator falls through to the typed 404
    // fallback (same as the JSON routes) instead of serving a dead unlock form.
    let gated = http
        .get(format!("{disabled}/operator"))
        .send()
        .await
        .unwrap();
    assert_eq!(gated.status(), 404);
    let problem: serde_json::Value = gated.json().await.unwrap();
    assert_eq!(problem["code"], "not-found");

    let status = http
        .get(format!("{shell}/operator/status"))
        .header("authorization", format!("Bearer {TOKEN}"))
        .send()
        .await
        .unwrap();
    assert_eq!(status.status(), 200);
    assert_eq!(status.headers()["content-security-policy"], API_CSP);
    let refused = http.get(format!("{shell}/operator/")).send().await.unwrap();
    assert_eq!(refused.headers()["content-security-policy"], API_CSP);
}

// ---------------------------------------------------------------------------------------------
// Review remediation
// ---------------------------------------------------------------------------------------------

const DEMO_ROUTES: [(&str, &str); 4] = [
    ("POST", "/demo/contribution/typed-claims"),
    ("POST", "/demo/contribution/lifecycle-events"),
    ("GET", "/demo/contribution/claims/claim-one/dispute-state"),
    (
        "GET",
        "/demo/passport/subjects/alice/projection?owner_presentation_grant_id=g&purpose=p&recipient=r&period_starts_at_unix_seconds=1&period_ends_at_unix_seconds=2",
    ),
];

/// An arbitrarily long extension method is recorded (and logged) as `OTHER`, never verbatim, so
/// the activity ring cannot be inflated by unauthenticated callers.
#[tokio::test]
async fn long_custom_method_is_recorded_as_other() {
    let (shell, _upstream) = healthy_console().await;
    let long = "X".repeat(300 * 1024);
    let method = reqwest::Method::from_bytes(long.as_bytes()).unwrap();
    let response = client()
        .request(method, format!("{shell}/healthz"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 405, "the request reached the router");
    let request_id = response.headers()["x-request-id"]
        .to_str()
        .unwrap()
        .to_owned();

    let activity = client()
        .get(format!("{shell}/operator/activity?limit=500"))
        .header("authorization", format!("Bearer {TOKEN}"))
        .send()
        .await
        .unwrap();
    assert_eq!(activity.status(), 200);
    let bytes = activity.bytes().await.unwrap();
    assert!(
        bytes.len() < 16 * 1024,
        "activity stays small: {} bytes",
        bytes.len()
    );
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let event = body["events"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["request_id"] == request_id.as_str())
        .expect("custom-method request recorded");
    assert_eq!(event["method"], "OTHER");
    assert_eq!(event["route"], "/healthz");
    assert_eq!(event["status"], 405);
}

/// Without the operator role there is no console consumer, so no request activity is kept.
#[tokio::test]
async fn role_disabled_records_no_activity() {
    let origin = spawn_upstream(Upstream::default()).await;
    let (shell, state) = spawn_shell_with(origin, None, DemoRoutes::Enabled).await;
    let http = client();
    assert_eq!(
        http.get(format!("{shell}/missing"))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    assert_eq!(
        http.post(format!("{shell}/healthz"))
            .send()
            .await
            .unwrap()
            .status(),
        405
    );
    let method = reqwest::Method::from_bytes("Y".repeat(300 * 1024).as_bytes()).unwrap();
    assert_eq!(
        http.request(method, format!("{shell}/healthz"))
            .send()
            .await
            .unwrap()
            .status(),
        405
    );
    assert_eq!(
        http.get(format!("{shell}/operator/status"))
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    let (events, latest_seq) = state.console().activity_page(0, 500);
    assert!(events.is_empty(), "{events:?}");
    assert_eq!(latest_seq, 0);
}

/// Unauthenticated or wrong-token reads of the sampled endpoints never reach upstream.
#[tokio::test]
async fn refused_console_reads_cause_no_upstream_request() {
    let (shell, upstream) = healthy_console().await;
    let http = client();
    for path in ["/operator/readiness", "/operator/alerts"] {
        for auth in [
            None,
            Some("Bearer wrong-operator-token-value"),
            Some("Basic b3BlcmF0b3I6c2VjcmV0"),
            Some(TOKEN),
        ] {
            let mut request = http.get(format!("{shell}{path}"));
            if let Some(auth) = auth {
                request = request.header("authorization", auth);
            }
            let response = request.send().await.unwrap();
            assert_eq!(response.status(), 401, "{path} {auth:?}");
        }
    }
    assert_eq!(upstream.metrics_hits.load(Ordering::SeqCst), 0);
    assert_eq!(upstream.ready_hits.load(Ordering::SeqCst), 0);
}

/// Role disabled: every operator route is 404 `not-found`, with or without a bearer.
#[tokio::test]
async fn role_disabled_without_bearer_is_not_found() {
    let upstream = Upstream::default();
    let origin = spawn_upstream(upstream.clone()).await;
    let disabled = spawn_shell(origin, None).await;
    let http = client();
    let mut requests: Vec<(reqwest::Method, String)> = CONSOLE_ENDPOINTS
        .iter()
        .map(|path| (reqwest::Method::GET, (*path).to_owned()))
        .collect();
    requests.push((reqwest::Method::POST, "/operator/applications".to_owned()));
    requests.push((
        reqwest::Method::POST,
        "/operator/applications/application-demo/lifecycle".to_owned(),
    ));
    requests.push((
        reqwest::Method::GET,
        format!("/operator/operations/{OP_ID}"),
    ));
    for (method, path) in requests {
        let response = http
            .request(method.clone(), format!("{disabled}{path}"))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 404, "{method} {path}");
        assert_eq!(
            response.headers()["content-type"],
            "application/problem+json"
        );
        let body: serde_json::Value = response.json().await.unwrap();
        assert_eq!(body["code"], "not-found", "{method} {path}");
    }
    assert_eq!(upstream.metrics_hits.load(Ordering::SeqCst), 0);
    assert_eq!(upstream.ready_hits.load(Ordering::SeqCst), 0);
}

/// A metrics body over the 1 MiB cap is refused as `unparseable`; the console keeps answering.
#[tokio::test]
async fn oversized_metrics_body_is_refused_without_panic() {
    let (shell, upstream) = healthy_console().await;
    upstream.oversized_metrics.store(true, Ordering::SeqCst);
    let (status, readiness) = get_json(&shell, "/operator/readiness").await;
    assert_eq!(status, 200, "{readiness}");
    assert!(readiness["process"].is_null(), "{readiness}");
    assert_eq!(
        readiness["process_error"],
        serde_json::json!({"code": "unparseable", "http_status": 200})
    );
    let (_, alerts) = get_json(&shell, "/operator/alerts").await;
    let target_down = alerts["alerts"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["id"] == "RataHQTargetDown")
        .unwrap();
    assert_eq!(
        target_down["state"], "pending",
        "a failed scrape is target-down, gated by for: 1m"
    );
}

/// Streamed (no content-length) oversized metrics hit the read cap rather than the header check.
#[tokio::test]
async fn oversized_chunked_metrics_body_is_refused_without_panic() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let edge = spawn_upstream(Upstream::default()).await;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let management = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                return;
            };
            tokio::spawn(async move {
                let mut request = Vec::new();
                let mut buf = [0_u8; 1024];
                while !request.windows(4).any(|w| w == b"\r\n\r\n") {
                    match socket.read(&mut buf).await {
                        Ok(0) | Err(_) => return,
                        Ok(n) => request.extend_from_slice(&buf[..n]),
                    }
                }
                let head = "HTTP/1.1 200 OK\r\ncontent-type: text/plain; version=0.0.4\r\ntransfer-encoding: chunked\r\nconnection: close\r\n\r\n";
                if socket.write_all(head.as_bytes()).await.is_err() {
                    return;
                }
                let chunk = "ratahq_build_info{version=\"0.1.1\"} 1\n".repeat(1_700);
                for _ in 0..20 {
                    let framed = format!("{:x}\r\n{chunk}\r\n", chunk.len());
                    if socket.write_all(framed.as_bytes()).await.is_err() {
                        return;
                    }
                }
                let _ = socket.write_all(b"0\r\n\r\n").await;
            });
        }
    });
    let shell = spawn_shell(edge, Some(management)).await;
    let (status, readiness) = get_json(&shell, "/operator/readiness").await;
    assert_eq!(status, 200, "{readiness}");
    assert!(readiness["process"].is_null(), "{readiness}");
    assert_eq!(
        readiness["process_error"],
        serde_json::json!({"code": "unparseable", "http_status": 200})
    );
}

/// A caller that aborts mid-sample does not let a second upstream sample start: the sample
/// finishes in the background, is cached, and is shared.
#[tokio::test]
async fn aborted_callers_never_put_a_second_sample_in_flight() {
    let (shell, upstream) = healthy_console().await;
    upstream.metrics_delay_ms.store(800, Ordering::SeqCst);
    let impatient = reqwest::Client::builder()
        .timeout(Duration::from_millis(100))
        .build()
        .unwrap();
    let started = std::time::Instant::now();
    for path in [
        "/operator/readiness",
        "/operator/alerts",
        "/operator/readiness",
    ] {
        let result = impatient
            .get(format!("{shell}{path}"))
            .header("authorization", format!("Bearer {TOKEN}"))
            .send()
            .await;
        assert!(result.is_err(), "{path} should time out while sampling");
    }
    assert!(started.elapsed() < Duration::from_millis(800));
    // The background sample finishes on its own; wait for the upstream to see it complete.
    tokio::time::timeout(Duration::from_secs(5), async {
        while upstream.metrics_in_flight.load(Ordering::SeqCst) != 0 {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the background sample never finished");
    let (status, readiness) = get_json(&shell, "/operator/readiness").await;
    assert_eq!(status, 200);
    assert!(readiness["process"].is_object(), "{readiness}");
    assert_eq!(
        upstream.metrics_hits.load(Ordering::SeqCst),
        1,
        "aborted callers share the one background sample"
    );
    assert_eq!(upstream.metrics_max_in_flight.load(Ordering::SeqCst), 1);
}

/// `RATAHQ_SHELL_DEMO_ROUTES=disabled`: `/demo/*` and the workbench document are absent;
/// the operator surface, static assets, and health endpoints still answer.
#[tokio::test]
async fn demo_routes_disabled_are_not_found() {
    let upstream = Upstream::default();
    let origin = spawn_upstream(upstream.clone()).await;
    let (shell, _state) =
        spawn_shell_with(origin.clone(), Some(origin), DemoRoutes::Disabled).await;
    let http = client();
    for (method, path) in DEMO_ROUTES
        .iter()
        .copied()
        .chain([("GET", "/"), ("GET", "/workbench")])
    {
        let method = reqwest::Method::from_bytes(method.as_bytes()).unwrap();
        let response = http
            .request(method.clone(), format!("{shell}{path}"))
            .header("content-type", "application/json")
            .body("{}")
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 404, "{method} {path}");
        assert_eq!(
            response.headers()["content-type"],
            "application/problem+json"
        );
        let body: serde_json::Value = response.json().await.unwrap();
        assert_eq!(body["code"], "not-found", "{method} {path}");
    }
    for path in [
        "/operator",
        "/static/ratahq.css",
        "/static/runtime.js",
        "/static/signing.js",
        "/static/operator.js",
        "/healthz",
        "/readyz",
    ] {
        let response = http.get(format!("{shell}{path}")).send().await.unwrap();
        assert_eq!(response.status(), 200, "{path}");
    }
    assert_eq!(get_json(&shell, "/operator/status").await.0, 200);

    // Default (enabled) keeps the demo routes: they answer with their own refusals, not 404.
    let (enabled, _) = spawn_shell_with(
        spawn_upstream(Upstream::default()).await,
        None,
        DemoRoutes::Enabled,
    )
    .await;
    let response = http
        .post(format!("{enabled}/demo/contribution/typed-claims"))
        .body("{}")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status(), 415);
    assert_eq!(
        http.get(format!("{enabled}/"))
            .send()
            .await
            .unwrap()
            .status(),
        200
    );
}

#[tokio::test]
async fn registration_queue_lists_and_decisions_journal() {
    let (shell, _upstream) = healthy_console().await;
    let (status, body) = get_json(&shell, "/operator/registration-requests").await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["requests"].as_array().unwrap().len(), 1);
    assert_eq!(
        body["requests"][0]["application_id"],
        "application-applicant"
    );

    let (status, body) =
        get_json(&shell, &format!("/operator/registration-requests/{OP_ID}")).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["status"], "pending");

    let key = "decision-idempotency-key-000001";
    let (status, body) = decision_post(
        &shell,
        OP_ID,
        "approve",
        serde_json::json!({"idempotency_key": key}),
    )
    .await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(body["result"]["decision"], "approved");
    assert_eq!(body["result"]["client_id"], "client-application-applicant");
    assert_eq!(body["result"]["idempotency_seen"], key);

    let (status, refused) = decision_post(
        &shell,
        OP_ID,
        "refuse",
        serde_json::json!({
            "idempotency_key": "decision-idempotency-key-000002",
            "reason": "duplicate of an existing customer",
        }),
    )
    .await;
    assert_eq!(status, 200, "{refused}");
    assert_eq!(refused["result"]["decision"], "refused");

    let (_, history) = get_json(&shell, "/operator/operations").await;
    let entries = history["operations"].as_array().unwrap();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["action"], "registration-refuse");
    assert_eq!(entries[0]["application_id"], "application-applicant");
    assert_eq!(entries[0]["request_id_param"], OP_ID);
    assert_eq!(entries[0]["outcome"], "accepted");
    assert_eq!(entries[0]["last_state"], "refused");
    assert_eq!(entries[1]["action"], "registration-approve");
    assert_eq!(entries[1]["request_id_param"], OP_ID);
    assert_eq!(entries[1]["operation_id"], OP_ID);
    assert_eq!(entries[1]["last_state"], "approved");

    // A decided request leaves the default pending queue. The journal still
    // carries the typed route parameter, so a reloaded console can check the
    // registration record without rebuilding the transient application map.
    let (_, pending) = get_json(&shell, "/operator/registration-requests").await;
    assert!(pending["requests"].as_array().unwrap().is_empty());
    let (status, record) =
        get_json(&shell, &format!("/operator/registration-requests/{OP_ID}")).await;
    assert_eq!(status, 200, "{record}");
    assert_eq!(record["status"], "refused");
}

#[tokio::test]
async fn registration_refusal_requires_a_reason_and_bad_ids_stay_local() {
    let (shell, _upstream) = healthy_console().await;
    let (status, body) = decision_post(
        &shell,
        OP_ID,
        "refuse",
        serde_json::json!({"idempotency_key": "decision-idempotency-key-000003"}),
    )
    .await;
    assert_eq!(status, 422, "{body}");
    assert_eq!(body["code"], "registration-decision-invalid");

    let (_, history) = get_json(&shell, "/operator/operations").await;
    let entries = history["operations"].as_array().unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0]["action"], "registration-refuse");
    assert_eq!(entries[0]["outcome"], "refused");
    assert_eq!(entries[0]["code"], "registration-decision-invalid");

    // Non-hex request ids never leave the shell: the client validates first.
    let (status, body) = get_json(&shell, "/operator/registration-requests/not-hex").await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["code"], "malformed-request");

    let (status, body) = get_json(&shell, "/operator/registration-requests?status=bogus").await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["code"], "malformed-request");
}

/// Operator and identity writes take a JSON body only: another declared type is `415` before
/// any upstream call, and nothing is journaled.
#[tokio::test]
async fn operator_writes_refuse_a_non_json_content_type() {
    let (shell, _upstream) = healthy_console().await;
    let body = serde_json::json!({
        "application_id": "app-one",
        "idempotency_key": "abcdefghijklmnopqrstuvwxyz123456",
    })
    .to_string();
    for content_type in [
        None,
        Some("text/plain"),
        Some("application/x-www-form-urlencoded"),
    ] {
        let mut request = client()
            .post(format!("{shell}/operator/applications"))
            .header("authorization", format!("Bearer {TOKEN}"))
            .body(body.clone());
        if let Some(content_type) = content_type {
            request = request.header("content-type", content_type);
        }
        let response = request.send().await.unwrap();
        assert_eq!(response.status(), 415, "{content_type:?}");
        let problem: serde_json::Value = response.json().await.unwrap();
        assert_eq!(problem["code"], "unsupported-media-type");
    }
    let (_, history) = get_json(&shell, "/operator/operations").await;
    assert_eq!(history["operations"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn trust_advisor_routes_enforce_auth_csrf_role_and_governance_gate() {
    use ratahq_engine::{
        domain::SubjectId,
        rational::Rational,
        trust::{
            advisor::{PROPOSAL_SCHEMA_VERSION, TrustParameterProposal, TrustRequest},
            parameters::{default_trust_parameter_set, parameter_digest},
            signal::{
                Anchor, AreaEvidence, AreaId, BudgetKey, Dependency, EvidenceAtom, EvidenceClass,
                Member, MemberControl, Polarity, SeedGroupId, ViewSeeds,
            },
        },
    };

    let (shell, _upstream) = healthy_console().await;
    let disabled_origin = spawn_upstream(Upstream::default()).await;
    let disabled = spawn_shell(disabled_origin, None).await;
    let http = client();

    // 1. Operator role disabled -> 404 not-found on all three routes.
    for path in [
        "/operator/trust-advisor/simulate",
        "/operator/trust-advisor/health",
        "/operator/trust-advisor/shadow-diff",
    ] {
        let resp = http
            .post(format!("{disabled}{path}"))
            .json(&serde_json::json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), 404, "disabled {path}");
        let body: serde_json::Value = resp.json().await.unwrap();
        assert_eq!(body["code"], "not-found", "disabled {path}");
    }

    // 2. Unauthenticated -> 401 invalid-token on all three routes.
    for path in [
        "/operator/trust-advisor/simulate",
        "/operator/trust-advisor/health",
        "/operator/trust-advisor/shadow-diff",
    ] {
        let resp = http
            .post(format!("{shell}{path}"))
            .json(&serde_json::json!({}))
            .send()
            .await
            .unwrap();
        assert_eq!(resp.status(), 401, "unauth {path}");
        let body: serde_json::Value = resp.json().await.unwrap();
        assert_eq!(body["code"], "invalid-token", "unauth {path}");
    }

    // 3. Cookie session without CSRF -> 403 access-denied; with CSRF -> 200.
    let login = http
        .post(format!("{shell}/operator/session"))
        .json(&serde_json::json!({"token": TOKEN}))
        .send()
        .await
        .unwrap();
    assert_eq!(login.status(), 200);
    let cookie = login.headers()["set-cookie"]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_owned();
    let csrf = login.json::<serde_json::Value>().await.unwrap()["csrf_token"]
        .as_str()
        .unwrap()
        .to_owned();

    let no_csrf = http
        .post(format!("{shell}/operator/trust-advisor/simulate"))
        .header("cookie", &cookie)
        .json(&serde_json::json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(no_csrf.status(), 403);
    assert_eq!(
        no_csrf.json::<serde_json::Value>().await.unwrap()["code"],
        "access-denied"
    );

    let sim_resp = http
        .post(format!("{shell}/operator/trust-advisor/simulate"))
        .header("cookie", &cookie)
        .header("x-csrf-token", &csrf)
        .json(&serde_json::json!({}))
        .send()
        .await
        .unwrap();
    assert_eq!(sim_resp.status(), 200);
    let sim: serde_json::Value = sim_resp.json().await.unwrap();
    assert_eq!(sim["all_bounds_held"], true);
    assert_eq!(sim["scenarios"].as_array().unwrap().len(), 6);

    // 4. Malformed JSON -> 400 malformed-request.
    let bad = http
        .post(format!("{shell}/operator/trust-advisor/simulate"))
        .header("authorization", format!("Bearer {TOKEN}"))
        .json(&serde_json::json!({"unknown_field": true}))
        .send()
        .await
        .unwrap();
    assert_eq!(bad.status(), 400);
    assert_eq!(
        bad.json::<serde_json::Value>().await.unwrap()["code"],
        "malformed-request"
    );

    // 5. Valid TrustRequest -> 200 AreaHealthSnapshot on /health and 200 ShadowDiffReport on /shadow-diff.
    let area = AreaId::new("area-advisor-shell-test").unwrap();
    let base_params = default_trust_parameter_set();
    let request = TrustRequest {
        area: area.clone(),
        now: 10_000,
        parameters: base_params.clone(),
        evidence: AreaEvidence {
            members: vec![
                Member {
                    id: SubjectId::new("anchor-one").unwrap(),
                    budget_key: BudgetKey::new("bk-anchor").unwrap(),
                    budget_class: MemberControl::Independent,
                },
                Member {
                    id: SubjectId::new("member-two").unwrap(),
                    budget_key: BudgetKey::new("bk-two").unwrap(),
                    budget_class: MemberControl::Provisional,
                },
            ],
            atoms: vec![EvidenceAtom {
                source: SubjectId::new("anchor-one").unwrap(),
                target: SubjectId::new("member-two").unwrap(),
                area: area.clone(),
                polarity: Polarity::Favourable,
                class: EvidenceClass::OutcomeVerified,
                dependency: Dependency::new("dep-1").unwrap(),
                observed_at: 9_900,
            }],
            endorsements: vec![],
            judgements: vec![],
        },
        view: ViewSeeds::Community {
            anchors: vec![Anchor {
                member: SubjectId::new("anchor-one").unwrap(),
                raw_weight: Rational::one(),
                group: SeedGroupId::new("sg-1").unwrap(),
            }],
        },
        targets: vec![SubjectId::new("member-two").unwrap()],
    };

    let health_resp = http
        .post(format!("{shell}/operator/trust-advisor/health"))
        .header("authorization", format!("Bearer {TOKEN}"))
        .json(&request)
        .send()
        .await
        .unwrap();
    assert_eq!(health_resp.status(), 200);
    let health: serde_json::Value = health_resp.json().await.unwrap();
    assert_eq!(health["schema_version"], "ratahq-trust-health/1");

    let base_digest = parameter_digest(&base_params.clone().validate().unwrap()).unwrap();
    let mut proposed_params = base_params;
    proposed_params.clip_cap = Rational::new(1, 2);
    let proposal = TrustParameterProposal {
        schema_version: PROPOSAL_SCHEMA_VERSION.to_owned(),
        proposal_id: "prop-shell-test-1".to_owned(),
        advisor_identity: "test-advisor".to_owned(),
        created_at_unix_seconds: 10_000,
        base_parameter_digest: base_digest,
        proposed_parameters: proposed_params,
        observed_anomalies: vec!["none".to_owned()],
        rationale: "test shadow diff".to_owned(),
        expected_fairness_impact: "neutral".to_owned(),
        expected_security_impact: "tighter hub bound".to_owned(),
        risk_notes: vec![],
    };

    let diff_resp = http
        .post(format!("{shell}/operator/trust-advisor/shadow-diff"))
        .header("authorization", format!("Bearer {TOKEN}"))
        .json(&serde_json::json!({
            "request": request,
            "proposal": proposal,
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(diff_resp.status(), 200);
    let diff: serde_json::Value = diff_resp.json().await.unwrap();
    assert_eq!(diff["schema_version"], "ratahq-trust-shadow-diff/1");
    assert_eq!(diff["governance_gate"]["auto_apply_permitted"], false);
    assert_eq!(diff["governance_gate"]["requires_governor_signature"], true);
}
