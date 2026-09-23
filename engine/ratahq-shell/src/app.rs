//! Router, shared state, and response hardening.
//!
//! Same-origin only: no CORS headers are ever emitted. API and problem
//! responses carry `default-src 'none'`; the workbench document permits only
//! its same-origin script, style, form submissions, and BFF connections.

use std::{net::SocketAddr, sync::Arc, time::Instant};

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
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::{
    client_ip::{TrustedProxies, client_key},
    config::{DemoRoutes, ShellConfig, TrustedProxy},
    console::{Console, EventBody, EventLevel, Sample, SampleTargets},
    demo,
    error::problem_response,
    operator,
    rate_limit::RateLimiter,
    request_id::RequestId,
    telemetry::{Level, log},
};

const MAX_DEMO_BODY_BYTES: usize = 1024 * 1024;
const DEMO_RATE_PER_SECOND: f64 = 10.0;
const DEMO_RATE_BURST: u32 = 20;
const MAX_UPSTREAM_BLOCKING_CALLS: usize = 32;
const API_CSP: &str = "default-src 'none'; frame-ancestors 'none'";
const DOC_CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";

static INDEX_HTML: &str = include_str!("../static/index.html");
static APP_JS: &str = include_str!("../static/app.js");
static APP_CSS: &str = include_str!("../static/app.css");
static OPERATOR_HTML: &str = include_str!("../static/operator.html");
static OPERATOR_JS: &str = include_str!("../static/operator.js");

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
    readiness_client: reqwest::blocking::Client,
    readiness_url: Arc<str>,
    readiness_permit: Arc<Semaphore>,
    upstream_permits: Arc<Semaphore>,
    rate_limiter: RateLimiter,
    trusted_proxies: Arc<TrustedProxies>,
    console: Console,
    sample_targets: Option<SampleTargets>,
    demo_routes: DemoRoutes,
}

impl ShellState {
    /// Build with the default (enabled) demo routes.
    pub fn from_config(config: &ShellConfig) -> Result<Self, &'static str> {
        Self::from_config_with(config, DemoRoutes::Enabled)
    }

    pub fn from_config_with(
        config: &ShellConfig,
        demo_routes: DemoRoutes,
    ) -> Result<Self, &'static str> {
        Self::from_config_full(config, demo_routes, TrustedProxy::None)
    }

    /// `trusted_proxy` names the one reverse proxy whose `X-Forwarded-For` keys the demo rate
    /// limit. A named proxy is resolved here, so call this from a blocking context.
    pub fn from_config_full(
        config: &ShellConfig,
        demo_routes: DemoRoutes,
        trusted_proxy: TrustedProxy,
    ) -> Result<Self, &'static str> {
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
        if management_client.is_some() && demo_routes.is_enabled() {
            return Err("demo routes must be disabled when management is configured");
        }
        let readiness_client = readiness_client(config.http_timeout)?;
        let readiness_url: Arc<str> =
            format!("{}/readyz", config.base_url.trim_end_matches('/')).into();
        let sample_targets = config.management_base_url.as_deref().map(|management| {
            let management = management.trim_end_matches('/');
            SampleTargets {
                client: readiness_client.clone(),
                edge_readyz: Arc::clone(&readiness_url),
                management_readyz: format!("{management}/readyz").into(),
                metrics: format!("{management}/metrics").into(),
            }
        });
        Ok(Self {
            inner: Arc::new(StateInner {
                base_url: config.base_url.clone(),
                token_audience: config.token_audience.clone(),
                client_id: config.client_id.clone(),
                key_id: config.key_id.clone(),
                public_client,
                management_client,
                operator_token: config.operator_token.clone(),
                readiness_client,
                readiness_url,
                readiness_permit: Arc::new(Semaphore::new(1)),
                upstream_permits: Arc::new(Semaphore::new(MAX_UPSTREAM_BLOCKING_CALLS)),
                rate_limiter: RateLimiter::new(DEMO_RATE_PER_SECOND, DEMO_RATE_BURST),
                trusted_proxies: TrustedProxies::new(trusted_proxy),
                console: Console::new(),
                sample_targets,
                demo_routes,
            }),
        })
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
    pub fn demo_routes(&self) -> DemoRoutes {
        self.inner.demo_routes
    }
    /// The console activity feed has a consumer only when the operator role exists.
    fn records_activity(&self) -> bool {
        self.inner.operator_token.is_some()
    }
    pub fn console(&self) -> &Console {
        &self.inner.console
    }
    /// Shared, TTL-cached upstream sample; `None` when the operator role is disabled.
    pub(crate) async fn sample(&self) -> Option<Arc<Sample>> {
        let targets = self.inner.sample_targets.as_ref()?;
        Some(self.inner.console.sample(targets).await)
    }
    pub(crate) fn try_upstream_permit(&self) -> Result<OwnedSemaphorePermit, ()> {
        Arc::clone(&self.inner.upstream_permits)
            .try_acquire_owned()
            .map_err(|_| ())
    }

    fn try_readiness_permit(&self) -> Result<OwnedSemaphorePermit, ()> {
        Arc::clone(&self.inner.readiness_permit)
            .try_acquire_owned()
            .map_err(|_| ())
    }

    fn readiness_probe(&self) -> (reqwest::blocking::Client, Arc<str>) {
        (
            self.inner.readiness_client.clone(),
            Arc::clone(&self.inner.readiness_url),
        )
    }
}

fn readiness_client(
    timeout: std::time::Duration,
) -> Result<reqwest::blocking::Client, &'static str> {
    let mut builder = reqwest::blocking::Client::builder()
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::none());
    if let Some(path) = std::env::var_os("RATAHQ_EDGE_ROOT") {
        let pem = std::fs::read(path).map_err(|_| "upstream readiness client failed")?;
        let root =
            reqwest::Certificate::from_pem(&pem).map_err(|_| "upstream readiness client failed")?;
        builder = builder
            .tls_built_in_root_certs(false)
            .add_root_certificate(root);
    }
    builder
        .build()
        .map_err(|_| "upstream readiness client failed")
}

/// When [`DemoRoutes::Disabled`], `/demo/*` and the workbench document `GET /` are not routed at
/// all, so they fall through to the `404 not-found` fallback and no handler can reach the
/// process credential without the operator bearer. `/static/*` stays: it is inert, credential-free
/// content and `/static/app.css` also styles the operator console.
pub fn build_router(state: ShellState) -> axum::Router {
    let demo_routes = axum::Router::new()
        .route("/contribution/typed-claims", post(demo::submit))
        .route(
            "/contribution/lifecycle-events",
            post(demo::submit_lifecycle_event),
        )
        .route(
            "/contribution/claims/{claim_id}/dispute-state",
            get(demo::dispute_state),
        )
        .route(
            "/passport/subjects/{subject}/projection",
            get(demo::passport_projection),
        )
        .route_layer(axum::extract::DefaultBodyLimit::max(MAX_DEMO_BODY_BYTES))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            demo_rate_limit,
        ));

    let operator_routes = axum::Router::new()
        .route("/status", get(operator::status))
        .route("/readiness", get(operator::readiness))
        .route("/traffic", get(operator::traffic))
        .route("/alerts", get(operator::alerts))
        .route("/activity", get(operator::activity))
        .route("/applications", post(operator::onboard))
        .route("/operations", get(operator::operations))
        .route("/operations/{operation_id}", get(operator::operation))
        .route_layer(axum::extract::DefaultBodyLimit::max(MAX_DEMO_BODY_BYTES));

    let mut router = axum::Router::new()
        .route("/healthz", get(health))
        .route("/readyz", get(ready))
        .route("/static/app.js", get(app_js))
        .route("/static/app.css", get(app_css))
        .route("/operator", get(operator_page))
        .route("/static/operator.js", get(operator_js))
        .nest("/operator", operator_routes);
    if state.demo_routes().is_enabled() {
        router = router.route("/", get(index)).nest("/demo", demo_routes);
    }
    router
        .fallback(fallback)
        .method_not_allowed_fallback(method_not_allowed)
        .layer(middleware::from_fn_with_state(state.clone(), observe))
        .with_state(state)
}

async fn health() -> impl IntoResponse {
    (StatusCode::OK, Json(serde_json::json!({"status": "live"})))
}

async fn ready(State(state): State<ShellState>, request_id: RequestId) -> Response {
    let Ok(permit) = state.try_readiness_permit() else {
        return problem_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency-unavailable",
            "upstream readiness capacity is exhausted".to_owned(),
            request_id.as_str(),
        );
    };
    let (client, url) = state.readiness_probe();
    let result = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        client.get(&*url).send().map(|response| response.status())
    })
    .await;
    match result {
        Ok(Ok(status)) if status.is_success() => (
            StatusCode::OK,
            Json(serde_json::json!({"status": "ready", "upstream": "ready"})),
        )
            .into_response(),
        _ => problem_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency-unavailable",
            "upstream is not ready".to_owned(),
            request_id.as_str(),
        ),
    }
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

/// The operator console document. Served even when the role is disabled: it holds no secret,
/// and its JSON routes answer `404 not-found` in that case.
async fn operator_page() -> Response {
    let mut response = (StatusCode::OK, OPERATOR_HTML).into_response();
    set_content_type(&mut response, "text/html; charset=utf-8");
    response
}

async fn operator_js() -> Response {
    let mut response = (StatusCode::OK, OPERATOR_JS).into_response();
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

async fn fallback(request_id: RequestId) -> Response {
    problem_response(
        StatusCode::NOT_FOUND,
        "not-found",
        "route not found".to_owned(),
        request_id.as_str(),
    )
}

async fn method_not_allowed(request_id: RequestId) -> Response {
    problem_response(
        StatusCode::METHOD_NOT_ALLOWED,
        "method-not-allowed",
        "method not allowed for this route".to_owned(),
        request_id.as_str(),
    )
}

/// Demo rate limit: per client IP. The key is the connection peer, except that from the one
/// configured trusted proxy it is the rightmost `X-Forwarded-For` entry (see `client_ip`).
/// Forwarded headers from any other peer are ignored. In-process callers without connection
/// info are allowed through (only the real listener enforces).
async fn demo_rate_limit(
    State(state): State<ShellState>,
    request: Request,
    next: Next,
) -> Response {
    let request_id = RequestId::from_extensions(request.extensions());
    let allow = request
        .extensions()
        .get::<axum::extract::ConnectInfo<SocketAddr>>()
        .is_none_or(|info| {
            let key = client_key(info.0.ip(), request.headers(), &state.inner.trusted_proxies);
            state.inner.rate_limiter.allow(key)
        });
    if allow {
        next.run(request).await
    } else {
        problem_response(
            StatusCode::TOO_MANY_REQUESTS,
            "operation-capacity-exhausted",
            "demo request capacity is exhausted".to_owned(),
            request_id.as_str(),
        )
    }
}

/// Outermost middleware: mints the request id once, stores it on the request,
/// hardens headers, logs one line per request, and records the console activity
/// event. Never reads bodies, auth headers, or caller-supplied `x-request-id`.
async fn observe(State(state): State<ShellState>, mut request: Request, next: Next) -> Response {
    let started = Instant::now();
    let method = request.method().clone();
    let path = request.uri().path().to_owned();
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or("unmatched".to_owned(), |m| m.as_str().to_owned());
    let request_id = RequestId::mint();
    request.extensions_mut().insert(request_id.clone());
    let mut response = next.run(request).await;
    let status = response.status();
    harden_headers(&mut response, &path, request_id.as_str());
    let is_problem = response
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v == "application/problem+json");
    let code = if is_problem { "problem" } else { "ok" };
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    if state.records_activity() && !is_console_poll(&method, &path, status) {
        state.console().record(
            EventLevel::for_status(status.as_u16()),
            EventBody::Request {
                request_id: request_id.as_str().to_owned(),
                method: recorded_method(&method),
                route: route.clone(),
                status: status.as_u16(),
                duration_ms,
            },
        );
    }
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
            ("request_id", serde_json::Value::from(request_id.as_str())),
            ("method", serde_json::Value::from(recorded_method(&method))),
            ("route", serde_json::Value::from(route)),
            ("status", serde_json::Value::from(status.as_u16())),
            ("kind", serde_json::Value::from(code)),
            ("duration_ms", serde_json::Value::from(duration_ms)),
        ],
    );
    response
}

/// A closed method vocabulary: a caller-chosen extension method (which hyper accepts at any
/// length) is never stored or logged verbatim.
fn recorded_method(method: &axum::http::Method) -> &'static str {
    use axum::http::Method;
    match *method {
        Method::GET => "GET",
        Method::HEAD => "HEAD",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::DELETE => "DELETE",
        Method::PATCH => "PATCH",
        Method::OPTIONS => "OPTIONS",
        _ => "OTHER",
    }
}

/// Successful GET/HEAD requests the console itself polls; recording them would drown the feed.
/// Refusals on these paths (for example operator 401s) are still recorded.
fn is_console_poll(method: &axum::http::Method, path: &str, status: StatusCode) -> bool {
    let read = method == axum::http::Method::GET || method == axum::http::Method::HEAD;
    let succeeded = status.is_success() || status.is_redirection();
    read && succeeded
        && (path == "/"
            || path == "/operator"
            || path == "/healthz"
            || path == "/readyz"
            || path.starts_with("/static/")
            || path.starts_with("/operator/"))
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
        HeaderValue::from_static(if is_document_path(path) {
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

/// Documents get the document CSP; everything under `/operator/` is JSON and keeps the API CSP.
fn is_document_path(path: &str) -> bool {
    path == "/" || path == "/operator" || path.starts_with("/static/")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;
    use crate::{
        config::{ShellConfig, TrustedProxy},
        telemetry::captured_log_lines,
    };
    use ratahq_consumer_client::Credential;
    use std::{
        collections::HashSet,
        net::{IpAddr, Ipv4Addr, SocketAddr},
        time::Duration,
    };

    const OPERATOR_TOKEN: &str = "sec13-operator-secret-do-not-log";
    const BODY_SECRET: &str = "sec13_body_secret_must_not_be_logged";
    const INBOUND_ID: &str = "rqh-deadbeefdeadbeef";

    struct LiveShell {
        base: String,
        state: ShellState,
        _task: tokio::task::JoinHandle<()>,
    }

    async fn spawn_shell(with_management: bool) -> LiveShell {
        let credential = Credential::generate("client-one", "key-one").unwrap();
        let public = credential.public().unwrap();
        let config = ShellConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            base_url: "http://127.0.0.1:1".to_owned(),
            token_audience: "https://ratahq.internal/api/v1/token".to_owned(),
            credential,
            client_id: public.client_id,
            key_id: public.key_id,
            management_base_url: with_management.then(|| "http://127.0.0.1:1".to_owned()),
            operator_token: with_management.then(|| OPERATOR_TOKEN.as_bytes().to_vec()),
            http_timeout: Duration::from_millis(250),
        };
        let demo_routes = if with_management {
            DemoRoutes::Disabled
        } else {
            DemoRoutes::Enabled
        };
        let state =
            tokio::task::spawn_blocking(move || ShellState::from_config_with(&config, demo_routes))
                .await
                .unwrap()
                .unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let serve_state = state.clone();
        let task = tokio::spawn(async move {
            axum::serve(
                listener,
                build_router(serve_state).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        LiveShell {
            base: format!("http://{addr}"),
            state,
            _task: task,
        }
    }

    #[test]
    fn management_with_demo_routes_is_refused() {
        let credential = Credential::generate("client-one", "key-one").unwrap();
        let public = credential.public().unwrap();
        let config = ShellConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            base_url: "http://127.0.0.1:1".to_owned(),
            token_audience: "https://ratahq.internal/api/v1/token".to_owned(),
            credential,
            client_id: public.client_id,
            key_id: public.key_id,
            management_base_url: Some("http://127.0.0.1:1".to_owned()),
            operator_token: Some(OPERATOR_TOKEN.as_bytes().to_vec()),
            http_timeout: Duration::from_millis(250),
        };
        assert!(ShellState::from_config_with(&config, DemoRoutes::Enabled).is_err());
        assert!(ShellState::from_config_with(&config, DemoRoutes::Disabled).is_ok());
    }

    fn http_client() -> reqwest::Client {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .unwrap()
    }

    struct ProblemSample {
        status: reqwest::StatusCode,
        header_id: String,
        body_id: String,
        body: serde_json::Value,
    }

    async fn read_problem(response: reqwest::Response) -> ProblemSample {
        let status = response.status();
        let header_id = response
            .headers()
            .get("x-request-id")
            .and_then(|value| value.to_str().ok())
            .unwrap_or("")
            .to_owned();
        let bytes = response.bytes().await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| {
            panic!(
                "expected problem json, status={status} body={}",
                String::from_utf8_lossy(&bytes)
            )
        });
        let body_id = body["request_id"].as_str().unwrap_or("").to_owned();
        ProblemSample {
            status,
            header_id,
            body_id,
            body,
        }
    }

    fn http_logs_for(request_id: &str) -> Vec<serde_json::Value> {
        captured_log_lines()
            .into_iter()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(&line).ok())
            .filter(|value| value["event"] == "http-request" && value["request_id"] == request_id)
            .collect()
    }

    fn assert_no_secrets(text: &str) {
        assert!(
            !text.contains(OPERATOR_TOKEN),
            "operator token leaked: {text}"
        );
        assert!(
            !text.contains(BODY_SECRET),
            "body/path secret leaked: {text}"
        );
        assert!(
            !text.contains("Bearer "),
            "authorization material leaked: {text}"
        );
    }

    fn assert_correlated(sample: &ProblemSample, expected_status: u16, expected_code: &str) {
        assert_eq!(sample.status.as_u16(), expected_status, "{}", sample.body);
        assert_eq!(sample.body["code"], expected_code, "{}", sample.body);
        assert_eq!(sample.header_id, sample.body_id, "body/header request id");
        assert!(
            RequestId::is_minted_format(&sample.header_id),
            "minted format: {}",
            sample.header_id
        );
        assert_ne!(sample.header_id, INBOUND_ID, "caller-supplied id ignored");
        assert_ne!(sample.body_id, RequestId::UNASSIGNED);
        let logs = http_logs_for(&sample.header_id);
        assert_eq!(logs.len(), 1, "one observe line for {}", sample.header_id);
        assert_eq!(logs[0]["request_id"], sample.header_id);
        for line in captured_log_lines() {
            if line.contains(&sample.header_id) {
                assert_no_secrets(&line);
            }
        }
    }

    async fn send_problem(
        live: &LiveShell,
        method: reqwest::Method,
        path: &str,
        configure: impl FnOnce(reqwest::RequestBuilder) -> reqwest::RequestBuilder,
    ) -> ProblemSample {
        let builder = http_client()
            .request(method, format!("{}{path}", live.base))
            .header("x-request-id", INBOUND_ID);
        let response = configure(builder).send().await.unwrap();
        read_problem(response).await
    }

    /// SEC-13 (independent review): refusals raised by extractors before a handler runs (the
    /// body limit, an invalid path segment, or an invalid query) carry the same minted request
    /// id in body, header, and the single observe log line, and reflect no secret.
    #[tokio::test]
    async fn remediation_sec_13_extractor_rejections_share_the_request_id() {
        let live = spawn_shell(true).await;
        let demo = spawn_shell(false).await;

        let oversized = send_problem(
            &demo,
            reqwest::Method::POST,
            "/demo/contribution/typed-claims",
            |b| {
                b.header("content-type", "application/json").body(format!(
                    "{{\"pad\":\"{}{BODY_SECRET}\"}}",
                    "x".repeat(MAX_DEMO_BODY_BYTES)
                ))
            },
        )
        .await;
        assert_correlated(&oversized, 413, "payload-too-large");

        let encoded_path = send_problem(
            &demo,
            reqwest::Method::GET,
            &format!("/demo/contribution/claims/%FF{BODY_SECRET}/dispute-state"),
            |b| b,
        )
        .await;
        assert_correlated(&encoded_path, 400, "malformed-request");

        let invalid_query = send_problem(
            &demo,
            reqwest::Method::GET,
            &format!("/demo/passport/subjects/alice/projection?unexpected={BODY_SECRET}"),
            |b| b,
        )
        .await;
        assert_correlated(&invalid_query, 400, "malformed-request");

        let operator_path = send_problem(
            &live,
            reqwest::Method::GET,
            "/operator/operations/%FF",
            |b| b.header("authorization", format!("Bearer {OPERATOR_TOKEN}")),
        )
        .await;
        assert_correlated(&operator_path, 400, "malformed-request");
    }

    #[tokio::test]
    async fn remediation_sec_13_error_classes_share_body_header_log_ids() {
        let live = spawn_shell(true).await;
        let disabled = spawn_shell(false).await;

        let fallback = send_problem(
            &live,
            reqwest::Method::GET,
            &format!("/{BODY_SECRET}"),
            |b| b,
        )
        .await;
        assert_correlated(&fallback, 404, "not-found");

        let method = send_problem(&live, reqwest::Method::POST, "/healthz", |b| b).await;
        assert_correlated(&method, 405, "method-not-allowed");

        let media = send_problem(
            &disabled,
            reqwest::Method::POST,
            "/demo/contribution/typed-claims",
            |b| b.body(BODY_SECRET),
        )
        .await;
        assert_correlated(&media, 415, "unsupported-media-type");

        let malformed = send_problem(
            &disabled,
            reqwest::Method::POST,
            "/demo/contribution/typed-claims",
            |b| {
                b.header("content-type", "application/json")
                    .body(format!(r#"{{"claim":"{BODY_SECRET}""#))
            },
        )
        .await;
        assert_correlated(&malformed, 400, "malformed-request");

        let idempotency = send_problem(
            &disabled,
            reqwest::Method::POST,
            "/demo/contribution/typed-claims",
            |b| {
                b.json(&serde_json::json!({
                    "claim": {"marker": BODY_SECRET},
                    "expected_participation_epoch": 1,
                    "owner_presentation_grant_id": "owner-grant-shell-00001",
                    "idempotency_key": "short"
                }))
            },
        )
        .await;
        assert_correlated(&idempotency, 422, "idempotency-key-invalid");

        let claim = send_problem(
            &disabled,
            reqwest::Method::GET,
            &format!(
                "/demo/contribution/claims/{}/dispute-state",
                "a".repeat(129)
            ),
            |b| b,
        )
        .await;
        assert_correlated(&claim, 400, "malformed-request");

        let missing_token =
            send_problem(&live, reqwest::Method::GET, "/operator/status", |b| b).await;
        assert_correlated(&missing_token, 401, "invalid-token");

        let wrong_token = send_problem(&live, reqwest::Method::GET, "/operator/status", |b| {
            b.header("authorization", "Bearer wrong-secret-value-here")
        })
        .await;
        assert_correlated(&wrong_token, 401, "invalid-token");

        let operator_malformed = send_problem(
            &live,
            reqwest::Method::POST,
            "/operator/applications",
            |b| {
                b.header("authorization", format!("Bearer {OPERATOR_TOKEN}"))
                    .header("content-type", "application/json")
                    .body(format!(r#"{{"marker":"{BODY_SECRET}"}}"#))
            },
        )
        .await;
        assert_correlated(&operator_malformed, 400, "malformed-request");

        let operator_operation = send_problem(
            &live,
            reqwest::Method::GET,
            "/operator/operations/NOT-HEX",
            |b| b.header("authorization", format!("Bearer {OPERATOR_TOKEN}")),
        )
        .await;
        assert_correlated(&operator_operation, 400, "malformed-request");

        let operator_disabled =
            send_problem(&disabled, reqwest::Method::GET, "/operator/status", |b| {
                b.header("authorization", format!("Bearer {OPERATOR_TOKEN}"))
            })
            .await;
        assert_correlated(&operator_disabled, 404, "not-found");

        for line in captured_log_lines() {
            assert_no_secrets(&line);
        }
    }

    #[tokio::test]
    async fn remediation_sec_13_middleware_refusal_shares_ids() {
        let live = spawn_shell(false).await;
        let localhost = IpAddr::V4(Ipv4Addr::LOCALHOST);
        let mut sample = None;
        for _ in 0..8 {
            while live.state.inner.rate_limiter.allow(localhost) {}
            let response = http_client()
                .post(format!("{}/demo/contribution/typed-claims", live.base))
                .header("x-request-id", INBOUND_ID)
                .send()
                .await
                .unwrap();
            if response.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
                sample = Some(read_problem(response).await);
                break;
            }
        }
        let sample = sample.expect("demo rate limiter should refuse after the burst is spent");
        assert_correlated(&sample, 429, "operation-capacity-exhausted");
    }

    #[tokio::test]
    async fn remediation_sec_13_concurrent_requests_keep_distinct_ids() {
        let live = spawn_shell(false).await;
        let http = http_client();
        let mut handles = Vec::new();
        for index in 0..32 {
            let http = http.clone();
            let url = format!("{}/sec13-concurrent-{index}", live.base);
            handles.push(tokio::spawn(async move {
                let response = http
                    .get(url)
                    .header("x-request-id", INBOUND_ID)
                    .send()
                    .await
                    .unwrap();
                read_problem(response).await
            }));
        }
        let mut ids = HashSet::new();
        for handle in handles {
            let sample = handle.await.unwrap();
            assert_correlated(&sample, 404, "not-found");
            assert!(
                ids.insert(sample.header_id.clone()),
                "duplicate request id {}",
                sample.header_id
            );
        }
        assert_eq!(ids.len(), 32);
    }

    #[tokio::test]
    async fn remediation_sec_13_success_header_matches_log_and_ignores_inbound() {
        let live = spawn_shell(false).await;
        let response = http_client()
            .get(format!("{}/healthz", live.base))
            .header("x-request-id", INBOUND_ID)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        let header_id = response
            .headers()
            .get("x-request-id")
            .and_then(|value| value.to_str().ok())
            .unwrap()
            .to_owned();
        assert!(RequestId::is_minted_format(&header_id));
        assert_ne!(header_id, INBOUND_ID);
        let logs = http_logs_for(&header_id);
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0]["kind"], "ok");
        assert_no_secrets(&captured_log_lines().join("\n"));
    }

    async fn spawn_demo_shell(trusted_proxy: TrustedProxy) -> String {
        let credential = Credential::generate("client-one", "key-one").unwrap();
        let public = credential.public().unwrap();
        let config = ShellConfig {
            listen: "127.0.0.1:0".parse().unwrap(),
            base_url: "http://127.0.0.1:1".to_owned(),
            token_audience: "https://ratahq.internal/api/v1/token".to_owned(),
            credential,
            client_id: public.client_id,
            key_id: public.key_id,
            management_base_url: None,
            operator_token: None,
            http_timeout: Duration::from_millis(250),
        };
        let state = tokio::task::spawn_blocking(move || {
            ShellState::from_config_full(&config, DemoRoutes::Enabled, trusted_proxy)
        })
        .await
        .unwrap()
        .unwrap();
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(
                listener,
                build_router(state).into_make_service_with_connect_info::<SocketAddr>(),
            )
            .await
            .unwrap();
        });
        format!("http://{addr}")
    }

    /// Sends demo requests until one is rate limited; returns how many were sent.
    async fn requests_until_limited(
        client: &reqwest::Client,
        base: &str,
        forwarded_for: impl Fn(usize) -> Option<String>,
    ) -> Option<usize> {
        for sent in 1..=80 {
            let mut request =
                client.get(format!("{base}/demo/contribution/claims/c1/dispute-state"));
            if let Some(value) = forwarded_for(sent) {
                request = request.header("x-forwarded-for", value);
            }
            if request.send().await.unwrap().status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
                return Some(sent);
            }
        }
        None
    }

    #[tokio::test]
    async fn demo_limit_is_per_forwarded_client_behind_the_trusted_proxy() {
        let base = spawn_demo_shell(TrustedProxy::Address(IpAddr::V4(Ipv4Addr::LOCALHOST))).await;
        let client = http_client();
        let first = requests_until_limited(&client, &base, |_| Some("198.51.100.7".to_owned()))
            .await
            .expect("one forwarded client exhausts its own bucket");
        assert!(
            first > DEMO_RATE_BURST as usize / 2,
            "limited too early: {first}"
        );
        // A different client behind the same proxy still has its own full bucket.
        let second = client
            .get(format!("{base}/demo/contribution/claims/c1/dispute-state"))
            .header("x-forwarded-for", "203.0.113.1, 198.51.100.8")
            .send()
            .await
            .unwrap();
        assert_ne!(second.status(), reqwest::StatusCode::TOO_MANY_REQUESTS);
        // A client-supplied left entry cannot borrow another bucket: the rightmost entry decides.
        let spoofed = client
            .get(format!("{base}/demo/contribution/claims/c1/dispute-state"))
            .header("x-forwarded-for", "198.51.100.99, 198.51.100.7")
            .send()
            .await
            .unwrap();
        assert_eq!(spoofed.status(), reqwest::StatusCode::TOO_MANY_REQUESTS);
    }

    #[tokio::test]
    async fn forwarded_for_from_an_untrusted_peer_cannot_escape_the_limit() {
        // Nothing trusted: the loopback peer is the key whatever it claims.
        let base = spawn_demo_shell(TrustedProxy::None).await;
        let client = http_client();
        let rotating = |n: usize| Some(format!("198.51.100.{n}"));
        let limited = requests_until_limited(&client, &base, rotating).await;
        assert!(
            limited.is_some(),
            "rotating X-Forwarded-For escaped the peer bucket"
        );

        // A trusted proxy that is not this peer: the same spoof is still ignored.
        let base = spawn_demo_shell(TrustedProxy::Address(IpAddr::V4(Ipv4Addr::new(
            172, 19, 0, 5,
        ))))
        .await;
        let limited = requests_until_limited(&client, &base, rotating).await;
        assert!(limited.is_some(), "an untrusted peer chose its own bucket");
    }

    #[test]
    fn recorded_method_is_a_closed_vocabulary() {
        use axum::http::Method;
        for (method, expected) in [
            (Method::GET, "GET"),
            (Method::HEAD, "HEAD"),
            (Method::POST, "POST"),
            (Method::PUT, "PUT"),
            (Method::DELETE, "DELETE"),
            (Method::PATCH, "PATCH"),
            (Method::OPTIONS, "OPTIONS"),
            (Method::TRACE, "OTHER"),
            (Method::CONNECT, "OTHER"),
            (Method::from_bytes(b"PROPFIND").unwrap(), "OTHER"),
            (
                Method::from_bytes("X".repeat(300 * 1024).as_bytes()).unwrap(),
                "OTHER",
            ),
        ] {
            assert_eq!(recorded_method(&method), expected);
        }
    }
}
