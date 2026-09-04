//! Router, shared state, and response hardening.
//!
//! Same-origin only: no CORS headers are ever emitted. API and problem
//! responses carry `default-src 'none'`; the demo document gets its own
//! policy allowing its same-origin script and style.

use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

use axum::{
    Json,
    body::Body,
    extract::{MatchedPath, Request, State},
    http::{HeaderName, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use ratahq_consumer_client::ConsumerClient;

use crate::{
    config::ShellConfig,
    demo,
    error::problem_response,
    operator,
    rate_limit::RateLimiter,
    telemetry::{Level, log},
};

const MAX_DEMO_BODY_BYTES: usize = 1024 * 1024;
const DEMO_RATE_PER_SECOND: f64 = 10.0;
const DEMO_RATE_BURST: u32 = 20;
const API_CSP: &str = "default-src 'none'; frame-ancestors 'none'";
const DOC_CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; base-uri 'none'; frame-ancestors 'none'";

static INDEX_HTML: &str = include_str!("../static/index.html");
static APP_JS: &str = include_str!("../static/app.js");
static APP_CSS: &str = include_str!("../static/app.css");

/// Shared process state. Cheap to clone; constructed once at boot.
#[derive(Clone)]
pub struct ShellState {
    inner: Arc<StateInner>,
}

struct StateInner {
    base_url: String,
    token_audience: String,
    client_id: String,
    key_id: String,
    public_client: Arc<ConsumerClient>,
    management_client: Option<Arc<ConsumerClient>>,
    operator_token: Option<Vec<u8>>,
    rate_limiter: RateLimiter,
    request_sequence: AtomicU64,
}

impl ShellState {
    pub fn from_config(config: &ShellConfig) -> Result<Self, &'static str> {
        let public_client = Arc::new(
            config
                .public_client()
                .map_err(|_| "upstream client failed")?,
        );
        let management_client = config
            .management_client()
            .transpose()
            .map_err(|_| "management client failed")?
            .map(Arc::new);
        if management_client.is_some() != config.operator_token.is_some() {
            return Err("management and operator token must agree");
        }
        Ok(Self {
            inner: Arc::new(StateInner {
                base_url: config.base_url.clone(),
                token_audience: config.token_audience.clone(),
                client_id: config.client_id.clone(),
                key_id: config.key_id.clone(),
                public_client,
                management_client,
                operator_token: config.operator_token.clone(),
                rate_limiter: RateLimiter::new(DEMO_RATE_PER_SECOND, DEMO_RATE_BURST),
                request_sequence: AtomicU64::new(1),
            }),
        })
    }

    pub fn request_id(&self) -> String {
        format!(
            "rqh-{:016x}",
            self.inner.request_sequence.fetch_add(1, Ordering::Relaxed)
        )
    }

    pub fn base_url(&self) -> &str {
        &self.inner.base_url
    }
    pub fn token_audience(&self) -> &str {
        &self.inner.token_audience
    }
    pub fn client_id(&self) -> &str {
        &self.inner.client_id
    }
    pub fn key_id(&self) -> &str {
        &self.inner.key_id
    }
    pub fn management_enabled(&self) -> bool {
        self.inner.management_client.is_some()
    }
    pub fn public_client(&self) -> Arc<ConsumerClient> {
        Arc::clone(&self.inner.public_client)
    }
    pub fn management_client(&self) -> Option<Arc<ConsumerClient>> {
        self.inner.management_client.as_ref().map(Arc::clone)
    }
    pub fn operator_token(&self) -> Option<&[u8]> {
        self.inner.operator_token.as_deref()
    }
}

pub fn build_router(state: ShellState) -> axum::Router {
    let demo_routes = axum::Router::new()
        .route("/contribution/typed-claims", post(demo::submit))
        .route(
            "/contribution/claims/{claim_id}/dispute-state",
            get(demo::dispute_state),
        )
        .route_layer(axum::extract::DefaultBodyLimit::max(MAX_DEMO_BODY_BYTES))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            demo_rate_limit,
        ));

    let operator_routes = axum::Router::new()
        .route("/status", get(operator::status))
        .route("/applications", post(operator::onboard))
        .route("/operations/{operation_id}", get(operator::operation))
        .route_layer(axum::extract::DefaultBodyLimit::max(MAX_DEMO_BODY_BYTES));

    axum::Router::new()
        .route("/healthz", get(health))
        .route("/readyz", get(ready))
        .route("/", get(index))
        .route("/static/app.js", get(app_js))
        .route("/static/app.css", get(app_css))
        .nest("/demo", demo_routes)
        .nest("/operator", operator_routes)
        .fallback(fallback)
        .method_not_allowed_fallback(method_not_allowed)
        .layer(middleware::from_fn_with_state(state.clone(), observe))
        .with_state(state)
}

async fn health() -> impl IntoResponse {
    (StatusCode::OK, Json(serde_json::json!({"status": "live"})))
}

async fn ready() -> impl IntoResponse {
    (StatusCode::OK, Json(serde_json::json!({"status": "ready"})))
}

async fn index() -> Response {
    let mut response = (StatusCode::OK, INDEX_HTML).into_response();
    set_content_type(&mut response, "text/html; charset=utf-8");
    response
}

async fn app_js() -> Response {
    let mut response = (StatusCode::OK, APP_JS).into_response();
    set_content_type(&mut response, "application/javascript; charset=utf-8");
    response
}

async fn app_css() -> Response {
    let mut response = (StatusCode::OK, APP_CSS).into_response();
    set_content_type(&mut response, "text/css; charset=utf-8");
    response
}

fn set_content_type(response: &mut Response, value: &'static str) {
    response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(value));
}

async fn fallback(State(state): State<ShellState>) -> Response {
    let request_id = state.request_id();
    problem_response(
        StatusCode::NOT_FOUND,
        "not-found",
        "route not found".to_owned(),
        &request_id,
    )
}

async fn method_not_allowed(State(state): State<ShellState>) -> Response {
    let request_id = state.request_id();
    problem_response(
        StatusCode::METHOD_NOT_ALLOWED,
        "method-not-allowed",
        "method not allowed for this route".to_owned(),
        &request_id,
    )
}

/// Demo rate limit: per client IP from the connection, never from forwarded
/// headers. In-process callers without connection info are allowed through
/// (only the real listener enforces).
async fn demo_rate_limit(
    State(state): State<ShellState>,
    request: Request,
    next: Next,
) -> Response {
    let allow = request
        .extensions()
        .get::<axum::extract::ConnectInfo<SocketAddr>>()
        .is_none_or(|info| state.inner.rate_limiter.allow(info.0.ip()));
    if allow {
        next.run(request).await
    } else {
        let request_id = state.request_id();
        problem_response(
            StatusCode::TOO_MANY_REQUESTS,
            "operation-capacity-exhausted",
            "demo request capacity is exhausted".to_owned(),
            &request_id,
        )
    }
}

/// Outermost middleware: assigns the request id, hardens headers, and logs
/// one line per request. Never reads bodies or auth headers.
async fn observe(State(state): State<ShellState>, request: Request, next: Next) -> Response {
    let started = Instant::now();
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or("unmatched".to_owned(), |m| m.as_str().to_owned());
    let request_id = state.request_id();
    let mut response = next.run(request).await;
    let status = response.status();
    harden_headers(&mut response, &path, &request_id);
    let is_problem = response
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v == "application/problem+json");
    let code = if is_problem { "problem" } else { "ok" };
    log(
        if status.is_server_error() {
            Level::Error
        } else if status.is_client_error() {
            Level::Warn
        } else {
            Level::Info
        },
        "http-request",
        &[
            ("request_id", serde_json::Value::from(request_id)),
            (
                "method",
                serde_json::Value::from(method.as_str().to_owned()),
            ),
            ("route", serde_json::Value::from(route)),
            ("status", serde_json::Value::from(status.as_u16())),
            ("kind", serde_json::Value::from(code)),
            (
                "duration_ms",
                serde_json::Value::from(started.elapsed().as_millis() as u64),
            ),
        ],
    );
    response
}

fn harden_headers(response: &mut Response<Body>, path: &str, request_id: &str) {
    let headers = response.headers_mut();
    headers.remove(header::CONTENT_LENGTH);
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static(if path == "/" || path.starts_with("/static/") {
            DOC_CSP
        } else {
            API_CSP
        }),
    );
    headers.insert(
        HeaderName::from_static("referrer-policy"),
        HeaderValue::from_static("no-referrer"),
    );
    if let Ok(value) = HeaderValue::from_str(request_id) {
        headers.insert(HeaderName::from_static("x-request-id"), value);
    }
    // Same-origin only: no CORS headers are ever set. Their absence is the policy.
}
