//! Router, shared state, and response hardening.
//!
//! Same-origin only: no CORS headers are ever emitted. API and problem
//! responses carry `default-src 'none'`; documents and static assets permit only
//! same-origin script, style, form submissions, and BFF connections.

use std::{
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};

use axum::{
    Json,
    body::Body,
    extract::{MatchedPath, Request, State},
    http::{HeaderName, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{MethodRouter, get, post},
};
use ratahq_consumer_client::{
    AssertionBearer, ConsumerClient, Error as ConsumerClientError, build_http_client,
};
use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore},
    time::MissedTickBehavior,
};

use crate::{
    client_ip::{TrustedProxies, client_key},
    config::{ConfigError, DemoRoutes, ShellConfig},
    console::{Console, EventBody, EventLevel, Sample, SampleTargets},
    demo,
    error::{problem_response, rate_limited},
    operator,
    rate_limit::RateLimiter,
    request_id::RequestId,
    session::{LOGIN_BURST, LOGIN_REFILL_PER_SECOND, SessionTable},
    telemetry::{Level, log},
};

const MAX_DEMO_BODY_BYTES: usize = 1024 * 1024;
const DEMO_RATE_PER_SECOND: f64 = 10.0;
const DEMO_RATE_BURST: u32 = 20;
const MAX_UPSTREAM_CALLS: usize = 32;
const API_CSP: &str = "default-src 'none'; frame-ancestors 'none'";
const DOC_CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'";
const OPERATOR_PREFIX: &str = "/operator";
const HEALTHZ: &str = "/healthz";
const READYZ: &str = "/readyz";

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
    assertion_bearer: Arc<AssertionBearer>,
    operator: Option<Arc<OperatorRole>>,
    readiness_client: reqwest::Client,
    readiness_url: Arc<str>,
    readiness_permit: Arc<Semaphore>,
    upstream_permits: Arc<Semaphore>,
    rate_limiter: RateLimiter,
    login_limiter: RateLimiter,
    join_limiter: RateLimiter,
    status_limiter: RateLimiter,
    oidc: Option<crate::oidc::OidcState>,
    sessions: SessionTable,
    trusted_proxies: Arc<TrustedProxies>,
    console: Console,
    demo_routes: DemoRoutes,
}

/// The operator role: present exactly when the operator bearer, the management client and the
/// upstream sample targets all exist, so a passed operator gate proves all three.
pub(crate) struct OperatorRole {
    token: Vec<u8>,
    management: Arc<ConsumerClient>,
    sample_targets: SampleTargets,
    adjudicator: Option<Arc<Adjudicator>>,
}

/// The identity adjudicator: its own credential over the management origin.
pub(crate) struct Adjudicator {
    pub(crate) client: Arc<ConsumerClient>,
    pub(crate) client_id: String,
}

impl OperatorRole {
    pub(crate) fn token(&self) -> &[u8] {
        &self.token
    }
    pub(crate) fn management(&self) -> &ConsumerClient {
        &self.management
    }
    pub(crate) fn adjudicator(&self) -> Option<&Arc<Adjudicator>> {
        self.adjudicator.as_ref()
    }
}

impl ShellState {
    /// Build the clients a validated configuration names. A named trusted proxy is resolved
    /// here, so call this from a blocking context when the config names one.
    pub fn new(config: ShellConfig) -> Result<Self, ConfigError> {
        let parts = config.into_parts()?;
        let oidc = match parts.oidc.as_ref() {
            None => None,
            Some(oidc) => Some(
                crate::oidc::OidcState::build(oidc, parts.http_timeout)
                    .ok_or(ConfigError::Refused("oidc http client could not be built"))?,
            ),
        };
        let readiness_client = readiness_client(parts.http_timeout)?;
        let readiness_url: Arc<str> =
            format!("{}/readyz", parts.base_url.trim_end_matches('/')).into();
        let operator = parts.operator.map(|operator| {
            let management = operator.base_url.trim_end_matches('/');
            Arc::new(OperatorRole {
                token: operator.operator_token,
                management: Arc::new(operator.client),
                sample_targets: SampleTargets {
                    client: readiness_client.clone(),
                    edge_readyz: Arc::clone(&readiness_url),
                    management_readyz: format!("{management}/readyz").into(),
                    metrics: format!("{management}/metrics").into(),
                },
                adjudicator: operator.adjudicator.map(|(client, client_id)| {
                    Arc::new(Adjudicator {
                        client: Arc::new(client),
                        client_id,
                    })
                }),
            })
        });
        Ok(Self {
            inner: Arc::new(StateInner {
                base_url: parts.base_url,
                token_audience: parts.token_audience,
                client_id: parts.client_id,
                key_id: parts.key_id,
                public_client: Arc::new(parts.public_client),
                assertion_bearer: Arc::new(parts.assertion_bearer),
                operator,
                readiness_client,
                readiness_url,
                readiness_permit: Arc::new(Semaphore::new(1)),
                upstream_permits: Arc::new(Semaphore::new(MAX_UPSTREAM_CALLS)),
                rate_limiter: RateLimiter::new(DEMO_RATE_PER_SECOND, DEMO_RATE_BURST),
                login_limiter: RateLimiter::new(LOGIN_REFILL_PER_SECOND, LOGIN_BURST),
                join_limiter: RateLimiter::new(
                    crate::join::JOIN_REFILL_PER_SECOND,
                    crate::join::JOIN_BURST,
                ),
                status_limiter: RateLimiter::new(
                    crate::join::STATUS_REFILL_PER_SECOND,
                    crate::join::STATUS_BURST,
                ),
                oidc,
                sessions: SessionTable::new(),
                trusted_proxies: TrustedProxies::new(parts.trusted_proxy),
                console: Console::new(),
                demo_routes: parts.demo_routes,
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
        self.inner.operator.is_some()
    }
    pub fn public_client(&self) -> Arc<ConsumerClient> {
        Arc::clone(&self.inner.public_client)
    }
    pub fn assertion_client(&self) -> Arc<AssertionBearer> {
        Arc::clone(&self.inner.assertion_bearer)
    }
    pub(crate) fn operator(&self) -> Option<&Arc<OperatorRole>> {
        self.inner.operator.as_ref()
    }
    pub fn demo_routes(&self) -> DemoRoutes {
        self.inner.demo_routes
    }
    pub fn console(&self) -> &Console {
        &self.inner.console
    }
    pub fn sessions(&self) -> &SessionTable {
        &self.inner.sessions
    }
    pub fn oidc(&self) -> Option<&crate::oidc::OidcState> {
        self.inner.oidc.as_ref()
    }
    /// `Ok` when an operator login from `ip` may proceed; otherwise the wait for its next token.
    pub fn login_check(&self, ip: std::net::IpAddr) -> Result<(), Duration> {
        self.inner.login_limiter.check(ip)
    }
    pub fn trusted_proxies(&self) -> &Arc<TrustedProxies> {
        &self.inner.trusted_proxies
    }
    /// The shared, TTL-cached upstream sample for an operator role.
    pub(crate) async fn sample(&self, role: &OperatorRole) -> Arc<Sample> {
        self.inner.console.sample(&role.sample_targets).await
    }
    /// Sample upstream every `period` so alert windows and `for:` durations accumulate without an
    /// open console. Uses the console's single-flight sample; `None` when the operator role is
    /// disabled.
    pub fn spawn_alert_sampler(&self, period: Duration) -> Option<tokio::task::JoinHandle<()>> {
        self.inner.operator.as_ref()?;
        let state = self.clone();
        Some(tokio::spawn(async move {
            let mut ticks = tokio::time::interval(period);
            ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
            loop {
                ticks.tick().await;
                if let Some(role) = state.operator() {
                    let _ = state.sample(role).await;
                }
            }
        }))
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

    fn readiness_probe(&self) -> (reqwest::Client, Arc<str>) {
        (
            self.inner.readiness_client.clone(),
            Arc::clone(&self.inner.readiness_url),
        )
    }
}

/// The unauthenticated readiness probe gets the same transport policy as the consumer client:
/// no redirects, no ambient HTTP(S)_PROXY/ALL_PROXY (a proxy could answer `/readyz` for the
/// edge), and `RATAHQ_EDGE_ROOT` loaded as a bounded PEM bundle with at least one certificate
/// that replaces the built-in roots.
fn readiness_client(timeout: Duration) -> Result<reqwest::Client, ConfigError> {
    build_http_client(timeout).map_err(|error| match error {
        ConsumerClientError::InvalidEdgeRoot => ConfigError::Invalid("RATAHQ_EDGE_ROOT"),
        _ => ConfigError::Refused("upstream readiness client failed"),
    })
}

static LANDING_HTML: &str = include_str!("../static/landing.html");
static WORKBENCH_HTML: &str = include_str!("../static/workbench.html");
static JOIN_HTML: &str = include_str!("../static/join.html");
static CONSUMER_HTML: &str = include_str!("../static/consumer.html");
static OPERATOR_HTML: &str = include_str!("../static/operator.html");
static LLMS_TXT: &str = include_str!("../static/llms.txt");
static LLMS_FULL_TXT: &str = include_str!("../static/llms-full.txt");
static RATAHQ_CSS: &str = include_str!("../static/ratahq.css");
static RUNTIME_JS: &str = include_str!("../static/runtime.js");
static SIGNING_JS: &str = include_str!("../static/signing.js");
static OPERATOR_JS: &str = include_str!("../static/operator.js");
static LANDING_JS: &str = include_str!("../static/landing.js");
static WORKBENCH_JS: &str = include_str!("../static/workbench.js");
static JOIN_JS: &str = include_str!("../static/join.js");
static CONSUMER_JS: &str = include_str!("../static/consumer.js");
static NOBLE_ED25519_JS: &str = include_str!("../static/vendor/noble-ed25519-1.2.6.js");

/// Vendored noble-ed25519 bundle for in-page key handling. Pinned and hash-recorded; see
/// `static/vendor/README.md`.
///
/// The bundle is bare CommonJS: it fills a free `exports` binding at load and
/// reads it back at every call (`exports.utils.sha512`), so `exports` must
/// last as long as the page — a shim that deletes it breaks signing, and any
/// inline shim is blocked by `script-src 'self'` regardless. The wrap below
/// is the whole shim: an IIFE scopes `exports` (and every other top-level
/// bundle binding — a bare `const crypto` used to shadow `window.crypto`
/// realm-wide and break `crypto.randomUUID()` in the join page) while the
/// postlude publishes the filled object where the pages expect it. Strict
/// mode is kept on both sides of the wrapper.
const NOBLE_PRELUDE: &str =
    "\"use strict\";window.nobleEd25519=(function(){\"use strict\";var exports={};";
const NOBLE_POSTLUDE: &str = ";return exports;})();";

static NOBLE_WRAPPED_JS: std::sync::LazyLock<Vec<u8>> = std::sync::LazyLock::new(|| {
    let mut wrapped =
        Vec::with_capacity(NOBLE_PRELUDE.len() + NOBLE_ED25519_JS.len() + NOBLE_POSTLUDE.len());
    wrapped.extend_from_slice(NOBLE_PRELUDE.as_bytes());
    wrapped.extend_from_slice(NOBLE_ED25519_JS.as_bytes());
    wrapped.extend_from_slice(NOBLE_POSTLUDE.as_bytes());
    wrapped
});

const HTML: &str = "text/html; charset=utf-8";
const TEXT_PLAIN: &str = "text/plain; charset=utf-8";
const JAVASCRIPT: &str = "application/javascript; charset=utf-8";
const CSS: &str = "text/css; charset=utf-8";

/// Which process role serves a static file.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ServedBy {
    Every,
    /// Without the operator role the console unlock can never complete (session exchange is
    /// unmounted), so its document falls through to the `404 not-found` fallback.
    OperatorRole,
    DemoRoutes,
}

#[derive(Clone, Copy)]
enum Source {
    Text(&'static str),
    NobleBundle,
}

struct StaticFile {
    path: &'static str,
    content_type: &'static str,
    source: Source,
    served_by: ServedBy,
}

/// Every document and static asset the shell serves. `/static/*` entries are inert,
/// credential-free content; `ratahq.css`, `runtime.js`, `signing.js`, and `operator.js` are
/// shared with the operator console, so they are served by every role.
static STATIC_FILES: &[StaticFile] = &[
    // HTML Documents
    StaticFile {
        path: "/",
        content_type: HTML,
        source: Source::Text(LANDING_HTML),
        served_by: ServedBy::DemoRoutes,
    },
    StaticFile {
        path: "/workbench",
        content_type: HTML,
        source: Source::Text(WORKBENCH_HTML),
        served_by: ServedBy::DemoRoutes,
    },
    StaticFile {
        path: "/join",
        content_type: HTML,
        source: Source::Text(JOIN_HTML),
        served_by: ServedBy::DemoRoutes,
    },
    StaticFile {
        path: "/consumer",
        content_type: HTML,
        source: Source::Text(CONSUMER_HTML),
        served_by: ServedBy::DemoRoutes,
    },
    StaticFile {
        path: OPERATOR_PREFIX,
        content_type: HTML,
        source: Source::Text(OPERATOR_HTML),
        served_by: ServedBy::OperatorRole,
    },
    // Agent Discovery Handbooks
    StaticFile {
        path: "/llms.txt",
        content_type: TEXT_PLAIN,
        source: Source::Text(LLMS_TXT),
        served_by: ServedBy::DemoRoutes,
    },
    StaticFile {
        path: "/llms-full.txt",
        content_type: TEXT_PLAIN,
        source: Source::Text(LLMS_FULL_TXT),
        served_by: ServedBy::DemoRoutes,
    },
    // Shared Runtime, Styles & Signing (ServedBy::Every)
    StaticFile {
        path: "/static/ratahq.css",
        content_type: CSS,
        source: Source::Text(RATAHQ_CSS),
        served_by: ServedBy::Every,
    },
    StaticFile {
        path: "/static/runtime.js",
        content_type: JAVASCRIPT,
        source: Source::Text(RUNTIME_JS),
        served_by: ServedBy::Every,
    },
    StaticFile {
        path: "/static/signing.js",
        content_type: JAVASCRIPT,
        source: Source::Text(SIGNING_JS),
        served_by: ServedBy::Every,
    },
    StaticFile {
        path: "/static/operator.js",
        content_type: JAVASCRIPT,
        source: Source::Text(OPERATOR_JS),
        served_by: ServedBy::Every,
    },
    // Demo / Public Surface Bundles (ServedBy::DemoRoutes)
    StaticFile {
        path: "/static/landing.js",
        content_type: JAVASCRIPT,
        source: Source::Text(LANDING_JS),
        served_by: ServedBy::DemoRoutes,
    },
    StaticFile {
        path: "/static/workbench.js",
        content_type: JAVASCRIPT,
        source: Source::Text(WORKBENCH_JS),
        served_by: ServedBy::DemoRoutes,
    },
    StaticFile {
        path: "/static/join.js",
        content_type: JAVASCRIPT,
        source: Source::Text(JOIN_JS),
        served_by: ServedBy::DemoRoutes,
    },
    StaticFile {
        path: "/static/consumer.js",
        content_type: JAVASCRIPT,
        source: Source::Text(CONSUMER_JS),
        served_by: ServedBy::DemoRoutes,
    },
    StaticFile {
        path: "/static/noble-ed25519.js",
        content_type: JAVASCRIPT,
        source: Source::NobleBundle,
        served_by: ServedBy::DemoRoutes,
    },
];

/// Marks a response as a served static file: it gets the document CSP and is not console
/// activity.
#[derive(Clone, Copy)]
struct StaticResponse;

fn static_asset(file: &'static StaticFile) -> MethodRouter<ShellState> {
    get(move || async move {
        let bytes: &'static [u8] = match file.source {
            Source::Text(text) => text.as_bytes(),
            Source::NobleBundle => NOBLE_WRAPPED_JS.as_slice(),
        };
        let mut response = (StatusCode::OK, Body::from(bytes)).into_response();
        response.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static(file.content_type),
        );
        response.extensions_mut().insert(StaticResponse);
        response
    })
}

/// A per-client token bucket in front of a group of routes: the limiter, and the closed code
/// and detail of its 429.
#[derive(Clone, Copy)]
struct RateLimit {
    limiter: fn(&ShellState) -> &RateLimiter,
    code: &'static str,
    detail: &'static str,
}

const DEMO_LIMIT: RateLimit = RateLimit {
    limiter: |state| &state.inner.rate_limiter,
    code: "access-token-capacity-exhausted",
    detail: "demo request capacity is exhausted",
};
const JOIN_LIMIT: RateLimit = RateLimit {
    limiter: |state| &state.inner.join_limiter,
    code: "registration-queue-exhausted",
    detail: "registration filing capacity is exhausted",
};
/// Applicant status has its own bucket so an applicant can poll a pending request without
/// consuming the filing bucket.
const STATUS_LIMIT: RateLimit = RateLimit {
    limiter: |state| &state.inner.status_limiter,
    code: "registration-status-capacity-exhausted",
    detail: "status checks are temporarily limited",
};

fn limited(
    router: axum::Router<ShellState>,
    state: &ShellState,
    limit: RateLimit,
) -> axum::Router<ShellState> {
    router.layer(middleware::from_fn_with_state(
        (state.clone(), limit),
        rate_limit,
    ))
}

/// Per client IP. The key is the connection peer, except that from the one configured trusted
/// proxy it is the rightmost `X-Forwarded-For` entry (see `client_ip`). Forwarded headers from
/// any other peer are ignored. In-process callers without connection info are allowed through
/// (only the real listener enforces).
async fn rate_limit(
    State((state, limit)): State<(ShellState, RateLimit)>,
    request: Request,
    next: Next,
) -> Response {
    let outcome = request
        .extensions()
        .get::<axum::extract::ConnectInfo<SocketAddr>>()
        .map_or(Ok(()), |info| {
            let key = client_key(info.0.ip(), request.headers(), &state.inner.trusted_proxies);
            (limit.limiter)(&state).check(key)
        });
    match outcome {
        Ok(()) => next.run(request).await,
        Err(wait) => {
            let request_id = RequestId::from_extensions(request.extensions());
            rate_limited(limit.code, limit.detail, wait, request_id.as_str())
        }
    }
}

/// When [`DemoRoutes::Disabled`], `/demo/*` and the workbench document `GET /` are not routed at
/// all, so they fall through to the `404 not-found` fallback and no handler can reach the
/// process credential without the operator bearer. Shared `/static/*` assets stay: they are
/// inert, credential-free content.
pub fn build_router(state: ShellState) -> axum::Router {
    let demo_routes = limited(
        axum::Router::new()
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
            .route_layer(axum::extract::DefaultBodyLimit::max(MAX_DEMO_BODY_BYTES)),
        &state,
        DEMO_LIMIT,
    );

    let mut operator_routes = axum::Router::new()
        .route("/status", get(operator::status))
        .route("/readiness", get(operator::readiness))
        .route("/traffic", get(operator::traffic))
        .route("/alerts", get(operator::alerts))
        .route("/activity", get(operator::activity))
        .route("/applications", post(operator::onboard))
        .route("/operations", get(operator::operations))
        .route("/operations/{operation_id}", get(operator::operation))
        .route("/history", get(operator::history))
        .route("/history/{event_id}", get(operator::history_detail))
        .route("/clients", get(operator::clients))
        .route(
            "/clients/{client_id}/lifecycle",
            post(operator::client_lifecycle),
        )
        .route(
            "/client-lifecycle-operations/{operation_id}",
            get(operator::lifecycle_operation),
        )
        .route(
            "/applications/{application_id}/claims/{claim_id}/dispute-state",
            get(operator::dispute),
        )
        .route(
            "/applications/{application_id}/roster",
            get(operator::application_roster),
        )
        .route(
            "/registration-requests",
            get(operator::registration_requests),
        )
        .route(
            "/registration-requests/{request_id}",
            get(operator::registration_request),
        )
        .route(
            "/registration-requests/{request_id}/approve",
            post(operator::approve_registration),
        )
        .route(
            "/registration-requests/{request_id}/refuse",
            post(operator::refuse_registration),
        )
        // Identity adjudication (Phases A to C). Every route answers 404 unless the shell holds
        // its own adjudicator credential; the operator gates apply on top.
        .route("/identity", get(crate::identity::status))
        .route("/identity/persons/{subject}", get(crate::identity::person))
        .route(
            "/identity/persons/{subject}/resolution-cases",
            post(crate::identity::open_case),
        )
        .route(
            "/identity/persons/{subject}/resolution-cases/{case}/close",
            post(crate::identity::close_case),
        )
        .route(
            "/identity/persons/{subject}/canonicalize",
            post(crate::identity::canonicalize),
        )
        .route(
            "/identity/persons/{subject}/compromise",
            post(crate::identity::compromise),
        )
        .route(
            "/identity/persons/{subject}/recovery/complete",
            post(crate::identity::complete_recovery),
        )
        .route(
            "/identity/merge-proposals",
            post(crate::identity::propose_merge),
        )
        .route(
            "/identity/split-proposals",
            post(crate::identity::propose_split),
        )
        .route(
            "/identity/merge-proposals/{proposal_id}",
            get(crate::identity::merge_proposal),
        )
        .route(
            "/identity/split-proposals/{proposal_id}",
            get(crate::identity::split_proposal),
        )
        .route(
            "/identity/merge-proposals/{proposal_id}/{decision}",
            post(crate::identity::decide_merge),
        )
        .route(
            "/identity/split-proposals/{proposal_id}/{decision}",
            post(crate::identity::decide_split),
        )
        .route(
            "/trust-advisor/simulate",
            post(operator::trust_advisor_simulate),
        )
        .route(
            "/trust-advisor/health",
            post(operator::trust_advisor_health),
        )
        .route(
            "/trust-advisor/shadow-diff",
            post(operator::trust_advisor_shadow_diff),
        )
        .route(
            "/session",
            post(operator::login)
                .get(operator::get_session)
                .delete(operator::logout),
        );
    // SSO routes exist only when OIDC is configured; otherwise they fall
    // through to the `404 not-found` fallback like disabled demo routes.
    if state.oidc().is_some() {
        operator_routes = operator_routes
            .route("/oidc/login", get(crate::oidc::login))
            .route("/oidc/callback", get(crate::oidc::callback));
    }
    let operator_routes =
        operator_routes.route_layer(axum::extract::DefaultBodyLimit::max(MAX_DEMO_BODY_BYTES));

    let join_routes = limited(
        axum::Router::new()
            .route("/requests", post(crate::join::file))
            .route_layer(axum::extract::DefaultBodyLimit::max(MAX_DEMO_BODY_BYTES)),
        &state,
        JOIN_LIMIT,
    );
    let join_status_routes = limited(
        axum::Router::new()
            .route("/status/challenge", post(crate::join::status_challenge))
            .route("/status", post(crate::join::status))
            .route_layer(axum::extract::DefaultBodyLimit::max(MAX_DEMO_BODY_BYTES)),
        &state,
        STATUS_LIMIT,
    );

    // Approved-consumer actions over caller-signed assertions. Same demo
    // limiter and body cap as the workbench proxy: public, per-IP, bounded.
    let consumer_routes = limited(
        axum::Router::new()
            .route("/config", get(crate::consumer::config))
            .route("/verify", post(crate::consumer::verify))
            .route("/typed-claims", post(crate::consumer::submit_claim))
            .route(
                "/lifecycle-events",
                post(crate::consumer::submit_lifecycle_event),
            )
            .route("/projection", post(crate::consumer::projection))
            .route("/dispute-state", post(crate::consumer::dispute_state))
            .route("/history", post(crate::consumer::history))
            .route("/history/detail", post(crate::consumer::history_detail))
            .route("/memberships", post(crate::consumer::enrol_member))
            .route(
                "/memberships/inspect",
                post(crate::consumer::get_membership),
            )
            .route(
                "/evidence/platform-handle",
                post(crate::consumer::platform_handle),
            )
            .route(
                "/evidence/records",
                post(crate::consumer::submit_evidence_record),
            )
            .route(
                "/evidence/transitions",
                post(crate::consumer::submit_evidence_transition),
            )
            .route("/passport/grants", post(crate::consumer::register_grant))
            .route(
                "/passport/grants/inspect",
                post(crate::consumer::inspect_grant),
            )
            .route(
                "/passport/grants/withdraw",
                post(crate::consumer::withdraw_grant),
            )
            .route(
                "/passport/grants/supersede",
                post(crate::consumer::supersede_grant),
            )
            .route(
                "/passport/grants/narrow",
                post(crate::consumer::narrow_grant),
            )
            .route(
                "/passport/trust-opinion",
                post(crate::consumer::trust_opinion),
            )
            .route_layer(axum::extract::DefaultBodyLimit::max(MAX_DEMO_BODY_BYTES)),
        &state,
        DEMO_LIMIT,
    );

    let operator_role = state.operator().is_some();
    let demo = state.demo_routes().is_enabled();
    let mut router = axum::Router::new()
        .route(HEALTHZ, get(health))
        .route(READYZ, get(ready))
        .nest(OPERATOR_PREFIX, operator_routes);
    for file in STATIC_FILES {
        let served = match file.served_by {
            ServedBy::Every => true,
            ServedBy::OperatorRole => operator_role,
            ServedBy::DemoRoutes => demo,
        };
        if served {
            router = router.route(file.path, static_asset(file));
        }
    }
    if demo {
        router = router
            .nest("/demo", demo_routes)
            .nest("/join", join_routes)
            .nest("/join", join_status_routes)
            .nest("/consumer", consumer_routes);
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
    let Ok(_permit) = state.try_readiness_permit() else {
        return problem_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "dependency-unavailable",
            "upstream readiness capacity is exhausted".to_owned(),
            request_id.as_str(),
        );
    };
    let (client, url) = state.readiness_probe();
    let result = client
        .get(&*url)
        .send()
        .await
        .map(|response| response.status());
    match result {
        Ok(status) if status.is_success() => (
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

/// Logs `http-request-abandoned` when dropped while armed: the request future was dropped
/// before the handler produced a response.
struct AbandonedRequest {
    request_id: String,
    method: &'static str,
    route: String,
    started: Instant,
    armed: bool,
}

impl AbandonedRequest {
    fn disarm(mut self) {
        self.armed = false;
    }
}

impl Drop for AbandonedRequest {
    fn drop(&mut self) {
        if self.armed {
            log(
                Level::Warn,
                "http-request-abandoned",
                &[
                    (
                        "request_id",
                        serde_json::Value::from(self.request_id.as_str()),
                    ),
                    ("method", serde_json::Value::from(self.method)),
                    ("route", serde_json::Value::from(self.route.as_str())),
                    (
                        "duration_ms",
                        serde_json::Value::from(
                            u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX),
                        ),
                    ),
                ],
            );
        }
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
    // If the request is dropped before a response exists (client gone, connection deadline),
    // no `http-request` line follows: log the abandonment instead, so it is never silent.
    let abandoned = AbandonedRequest {
        request_id: request_id.as_str().to_owned(),
        method: recorded_method(&method),
        route: route.clone(),
        started,
        armed: true,
    };
    let mut response = next.run(request).await;
    abandoned.disarm();
    let status = response.status();
    let static_file = response.extensions().get::<StaticResponse>().is_some();
    harden_headers(&mut response, static_file, request_id.as_str());
    let is_problem = response
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v == "application/problem+json");
    let code = if is_problem { "problem" } else { "ok" };
    let duration_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
    // The console activity feed has a consumer only when the operator role exists.
    if state.operator().is_some() && !is_console_poll(&method, &path, static_file, status) {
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
fn is_console_poll(
    method: &axum::http::Method,
    path: &str,
    static_file: bool,
    status: StatusCode,
) -> bool {
    let read = method == axum::http::Method::GET || method == axum::http::Method::HEAD;
    let succeeded = status.is_success() || status.is_redirection();
    read && succeeded
        && (static_file
            || path == HEALTHZ
            || path == READYZ
            || path
                .strip_prefix(OPERATOR_PREFIX)
                .is_some_and(|rest| rest.starts_with('/')))
}

/// Served documents and static assets get the document CSP; everything else, including every
/// JSON route and problem body, keeps the API CSP.
fn harden_headers(response: &mut Response<Body>, static_file: bool, request_id: &str) {
    let headers = response.headers_mut();
    headers.remove(header::CONTENT_LENGTH);
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static(if static_file { DOC_CSP } else { API_CSP }),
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

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, clippy::unwrap_used)]

    use super::*;
    use crate::{
        config::{ShellConfigBuilder, TrustedProxy},
        telemetry::captured_log_lines,
    };
    use ratahq_consumer_client::Credential;
    use std::{
        collections::HashSet,
        net::{IpAddr, Ipv4Addr, SocketAddr},
        time::Duration,
    };

    const OPERATOR_TOKEN: &str = "sec13-operator-secret-do-not-log";
    const AUDIENCE: &str = "https://ratahq.internal/api/v1/token";

    fn config(base_url: &str) -> ShellConfigBuilder {
        ShellConfig::builder(
            base_url,
            AUDIENCE,
            Credential::generate("client-one", "key-one").unwrap(),
        )
        .http_timeout(Duration::from_millis(250))
    }

    fn operator_config(base_url: &str) -> ShellConfigBuilder {
        config(base_url)
            .management(base_url, OPERATOR_TOKEN.as_bytes().to_vec())
            .demo_routes(DemoRoutes::Disabled)
    }
    const BODY_SECRET: &str = "sec13_body_secret_must_not_be_logged";
    const INBOUND_ID: &str = "rqh-deadbeefdeadbeef";

    struct LiveShell {
        base: String,
        state: ShellState,
        _task: tokio::task::JoinHandle<()>,
    }

    async fn spawn_shell(with_management: bool) -> LiveShell {
        let config = if with_management {
            operator_config("http://127.0.0.1:1")
        } else {
            config("http://127.0.0.1:1")
        };
        let state = ShellState::new(config.build().unwrap()).unwrap();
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
        assert!(
            operator_config("http://127.0.0.1:1")
                .demo_routes(DemoRoutes::Enabled)
                .build()
                .is_err()
        );
        let config = operator_config("http://127.0.0.1:1").build().unwrap();
        assert!(ShellState::new(config).is_ok());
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
            while live.state.inner.rate_limiter.check(localhost).is_ok() {}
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
        assert_correlated(&sample, 429, "access-token-capacity-exhausted");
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
        let named = matches!(&trusted_proxy, TrustedProxy::Host(_));
        let config = config("http://127.0.0.1:1")
            .trusted_proxy(trusted_proxy)
            .build()
            .unwrap();
        let state = if named {
            tokio::task::spawn_blocking(move || ShellState::new(config))
                .await
                .unwrap()
        } else {
            ShellState::new(config)
        }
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
        // Fire BURST - 1 spoofed requests at once. A spoofed key would get a fresh bucket of
        // DEMO_RATE_BURST and pass them all; the exhausted bucket refills only
        // DEMO_RATE_PER_SECOND, so it must refuse some unless the burst took about two
        // seconds. Sequential probes let a slow (instrumented) run refill between requests.
        let spoofed = (1..DEMO_RATE_BURST).map(|_| {
            let request = client
                .get(format!("{base}/demo/contribution/claims/c1/dispute-state"))
                .header("x-forwarded-for", "198.51.100.99, 198.51.100.7");
            tokio::spawn(async move { request.send().await.unwrap().status() })
        });
        let mut limited = false;
        for handle in spoofed.collect::<Vec<_>>() {
            limited |= handle.await.unwrap() == reqwest::StatusCode::TOO_MANY_REQUESTS;
        }
        assert!(
            limited,
            "a spoofed left entry escaped the rightmost client's bucket"
        );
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

    /// Public self-signed test roots (private keys discarded). Only their parse matters.
    const TEST_ROOT_ONE: &str = "-----BEGIN CERTIFICATE-----\nMIIBtDCCAVugAwIBAgIUHOCJNZxQaUVajvHUOVnr0sf6BCcwCgYIKoZIzj0EAwIw\nMDEuMCwGA1UEAwwlcmF0YWhxLWNvbnN1bWVyLWNsaWVudCB0ZXN0IGVkZ2Ugcm9v\ndDAeFw0yNjA5MjMyMTMwMzZaFw0zNjA5MjAyMTMwMzZaMDAxLjAsBgNVBAMMJXJh\ndGFocS1jb25zdW1lci1jbGllbnQgdGVzdCBlZGdlIHJvb3QwWTATBgcqhkjOPQIB\nBggqhkjOPQMBBwNCAASnY1XoRE2iVMQnfhBBwZy8dGCPJYc+iQzJgjWrj+/aIXpu\nvl8VAKnPk4PXPOrOyqKKdm4vpWPRV92LSD9MhsL1o1MwUTAdBgNVHQ4EFgQUt0G7\nQJBxpMe1+jdYKPGyNzvg58UwHwYDVR0jBBgwFoAUt0G7QJBxpMe1+jdYKPGyNzvg\n58UwDwYDVR0TAQH/BAUwAwEB/zAKBggqhkjOPQQDAgNHADBEAiBZwlWDRCkYoFhY\nn1ZaLpTMxRQ770es55Ra9s7cVJp1HwIgUdG5Kdp4dBDKyH9P0nDD9N13/iiO71MF\ntTeR/90sCfw=\n-----END CERTIFICATE-----\n";
    const TEST_ROOT_TWO: &str = "-----BEGIN CERTIFICATE-----\nMIIBqjCCAU+gAwIBAgIUSjc6nX37YeH+beQHIUyffJ5avGIwCgYIKoZIzj0EAwIw\nKjEoMCYGA1UEAwwfcmF0YWhxLXNoZWxsIHRlc3QgZWRnZSByb290IHR3bzAeFw0y\nNjA5MjMyMTUxMjNaFw0zNjA5MjAyMTUxMjNaMCoxKDAmBgNVBAMMH3JhdGFocS1z\naGVsbCB0ZXN0IGVkZ2Ugcm9vdCB0d28wWTATBgcqhkjOPQIBBggqhkjOPQMBBwNC\nAAQ66QJtIKAYO+5WDPYbSIxGU4pev5ucVVyS2y4Or72atZ4SJ2p2rhLVdm5Khl9B\nv7SyVOPt7xzknAtxh7zvX67yo1MwUTAdBgNVHQ4EFgQU67odMry7+6+QqMmMktVO\nuT+THp0wHwYDVR0jBBgwFoAU67odMry7+6+QqMmMktVOuT+THp0wDwYDVR0TAQH/\nBAUwAwEB/zAKBggqhkjOPQQDAgNJADBGAiEA60Mdth6XczJwW6zOgXG9ioMJc0nF\nxfRC7xXxVF6d9BoCIQCr3DZ0RhkzZUWZ4VngtjzR3w96ujrv4vx1G8YRaa2MNQ==\n-----END CERTIFICATE-----\n";

    /// Set in the child process [`run_isolated_child`] spawns.
    const ISOLATED_CHILD: &str = "RATAHQ_SHELL_ISOLATED_CHILD";

    /// Re-run the calling test, by its own `test` name, in a child process with `env` applied, so
    /// process-global variables (proxies, edge root) never leak into sibling tests. In the child
    /// the same test function sees [`in_isolated_child`] and runs its child half instead.
    fn run_isolated_child(test: &str, env: &[(&str, String)]) {
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command.args(["--exact", test, "--nocapture", "--test-threads=1"]);
        for name in [
            "HTTP_PROXY",
            "http_proxy",
            "HTTPS_PROXY",
            "https_proxy",
            "ALL_PROXY",
            "all_proxy",
            "NO_PROXY",
            "no_proxy",
            "RATAHQ_EDGE_ROOT",
        ] {
            command.env_remove(name);
        }
        command.env(ISOLATED_CHILD, "1");
        for (name, value) in env {
            command.env(name, value);
        }
        let output = command.output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success() && stdout.contains("test result: ok. 1 passed"),
            "isolated child {test} failed\nstdout:\n{stdout}\nstderr:\n{stderr}"
        );
    }

    fn in_isolated_child() -> bool {
        std::env::var_os(ISOLATED_CHILD).is_some()
    }

    /// The readiness probe is unauthenticated, so a proxy from the environment could answer
    /// `/readyz` for the edge. It must never be consulted.
    #[test]
    fn readiness_probe_ignores_environment_proxies() {
        if in_isolated_child() {
            return child_readiness_ignores_proxy();
        }
        let proxy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        proxy.set_nonblocking(true).unwrap();
        let proxy_url = format!("http://{}", proxy.local_addr().unwrap());
        run_isolated_child(
            "app::tests::readiness_probe_ignores_environment_proxies",
            &[
                ("HTTP_PROXY", proxy_url.clone()),
                ("http_proxy", proxy_url.clone()),
                ("HTTPS_PROXY", proxy_url.clone()),
                ("https_proxy", proxy_url.clone()),
                ("ALL_PROXY", proxy_url.clone()),
                ("all_proxy", proxy_url),
            ],
        );
        match proxy.accept() {
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
            other => panic!("the environment proxy received a connection: {other:?}"),
        }
    }

    /// The child half of `readiness_probe_ignores_environment_proxies`, run with every proxy
    /// variable pointing at the parent's listener.
    fn child_readiness_ignores_proxy() {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(child_readiness_ignores_proxy_async());
    }

    async fn child_readiness_ignores_proxy_async() {
        let client = readiness_client(Duration::from_secs(2)).unwrap();
        // Nothing listens on port 1: without a proxy the probe fails to connect. Through the
        // proxy it would have reached the parent's listener instead.
        assert!(
            client
                .get("http://127.0.0.1:1/readyz")
                .send()
                .await
                .is_err()
        );
        assert!(
            client
                .get("http://example.test/readyz")
                .send()
                .await
                .is_err()
        );
    }

    /// RATAHQ_EDGE_ROOT is loaded exactly as the consumer client loads it: a PEM bundle with at
    /// least one certificate, so a multi-root bundle works and an empty or garbage file refuses.
    #[test]
    fn readiness_edge_root_is_a_bundle_with_at_least_one_certificate() {
        if in_isolated_child() {
            return child_readiness_edge_root();
        }
        let directory = std::env::temp_dir().join(format!(
            "ratahq-shell-edge-root-{}-{}",
            std::process::id(),
            ratahq_consumer_client::generate_idempotency_key().unwrap()
        ));
        std::fs::create_dir(&directory).unwrap();
        let bundle = format!("{TEST_ROOT_ONE}{TEST_ROOT_TWO}");
        let cases: [(&str, &[u8], &str); 5] = [
            ("one.pem", TEST_ROOT_ONE.as_bytes(), "ok"),
            ("bundle.pem", bundle.as_bytes(), "ok"),
            ("empty.pem", b"", "invalid"),
            ("garbage.pem", b"not a certificate\n", "invalid"),
            (
                "key-only.pem",
                b"-----BEGIN PRIVATE KEY-----\naGVsbG8gd29ybGQ=\n-----END PRIVATE KEY-----\n",
                "invalid",
            ),
        ];
        for (name, bytes, expect) in cases {
            let path = directory.join(name);
            std::fs::write(&path, bytes).unwrap();
            run_isolated_child(
                "app::tests::readiness_edge_root_is_a_bundle_with_at_least_one_certificate",
                &[
                    ("RATAHQ_EDGE_ROOT", path.to_string_lossy().into_owned()),
                    ("RATAHQ_TEST_EDGE_ROOT_EXPECT", expect.to_owned()),
                ],
            );
        }
        run_isolated_child(
            "app::tests::readiness_edge_root_is_a_bundle_with_at_least_one_certificate",
            &[
                (
                    "RATAHQ_EDGE_ROOT",
                    directory.join("absent.pem").to_string_lossy().into_owned(),
                ),
                ("RATAHQ_TEST_EDGE_ROOT_EXPECT", "invalid".to_owned()),
            ],
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// The child half of `readiness_edge_root_is_a_bundle_with_at_least_one_certificate`.
    fn child_readiness_edge_root() {
        let outcome = readiness_client(Duration::from_secs(1));
        match std::env::var("RATAHQ_TEST_EDGE_ROOT_EXPECT")
            .unwrap()
            .as_str()
        {
            "ok" => assert!(outcome.is_ok(), "{:?}", outcome.err()),
            "invalid" => assert_eq!(
                outcome.err(),
                Some(ConfigError::Invalid("RATAHQ_EDGE_ROOT"))
            ),
            other => panic!("unknown expectation {other}"),
        }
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

    #[tokio::test]
    async fn async_upstream_admission_releases_capacity_on_cancel() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::time::{SystemTime, UNIX_EPOCH};
        use tower::ServiceExt as _;

        let entered = Arc::new(tokio::sync::Semaphore::new(0));
        let release = Arc::new(tokio::sync::Semaphore::new(0));
        let dispute_hits = Arc::new(AtomicUsize::new(0));

        let entered_for_server = Arc::clone(&entered);
        let release_for_server = Arc::clone(&release);
        let hits_for_server = Arc::clone(&dispute_hits);
        let upstream_router = axum::Router::new()
            .route(
                "/api/v1/token",
                post(|| async {
                    let now = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap()
                        .as_secs();
                    Json(serde_json::json!({
                        "access_token": "shell-test-token",
                        "token_type": "Bearer",
                        "expires_at": now + 600,
                        "scope": ["trust-submit"],
                    }))
                }),
            )
            .route(
                "/api/v1/contribution/claims/{claim_id}/dispute-state",
                get(
                    move |axum::extract::Path(claim_id): axum::extract::Path<String>| {
                        let entered = Arc::clone(&entered_for_server);
                        let release = Arc::clone(&release_for_server);
                        let hits = Arc::clone(&hits_for_server);
                        async move {
                            let hit = hits.fetch_add(1, Ordering::SeqCst);
                            if hit == 0 {
                                entered.add_permits(1);
                                let _ = release.acquire().await.unwrap();
                            }
                            Json(serde_json::json!({
                                "claim_id": claim_id,
                                "state": "active",
                            }))
                        }
                    },
                ),
            )
            .route(
                "/readyz",
                get(|| async { Json(serde_json::json!({"status": "ready"})) }),
            );

        let upstream_listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let upstream_addr = upstream_listener.local_addr().unwrap();
        let upstream_task = tokio::spawn(async move {
            let _ = axum::serve(upstream_listener, upstream_router).await;
        });

        let config = ShellConfig::builder(
            format!("http://{upstream_addr}"),
            AUDIENCE,
            Credential::generate("client-f03", "key-f03").unwrap(),
        )
        .http_timeout(Duration::from_secs(5))
        .build()
        .unwrap();
        let state = ShellState::new(config).unwrap();

        let held_permits: Vec<_> = (0..31)
            .map(|_| state.try_upstream_permit().unwrap())
            .collect();

        let first_state = state.clone();
        let first_task = tokio::spawn(async move {
            build_router(first_state)
                .oneshot(
                    Request::builder()
                        .method("GET")
                        .uri("/demo/contribution/claims/claim-f03/dispute-state")
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap()
        });

        let _ = tokio::time::timeout(Duration::from_secs(5), entered.acquire())
            .await
            .expect("first request did not enter upstream")
            .unwrap();

        let saturated_response = tokio::time::timeout(
            Duration::from_secs(5),
            build_router(state.clone()).oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/demo/contribution/claims/claim-f03/dispute-state")
                    .body(Body::empty())
                    .unwrap(),
            ),
        )
        .await
        .expect("saturated request timed out")
        .unwrap();
        assert_eq!(saturated_response.status(), StatusCode::SERVICE_UNAVAILABLE);
        let saturated_bytes = axum::body::to_bytes(saturated_response.into_body(), 64 * 1024)
            .await
            .unwrap();
        let saturated_json: serde_json::Value = serde_json::from_slice(&saturated_bytes).unwrap();
        assert_eq!(saturated_json["code"], "dependency-unavailable");
        assert_eq!(dispute_hits.load(Ordering::SeqCst), 1);

        let ready_response = tokio::time::timeout(
            Duration::from_secs(5),
            build_router(state.clone()).oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/readyz")
                    .body(Body::empty())
                    .unwrap(),
            ),
        )
        .await
        .expect("readyz timed out")
        .unwrap();
        assert_eq!(ready_response.status(), StatusCode::OK);

        first_task.abort();
        let cancelled = tokio::time::timeout(Duration::from_secs(5), first_task)
            .await
            .expect("cancelled task did not finish");
        assert!(cancelled.unwrap_err().is_cancelled());

        let recovered_response = tokio::time::timeout(
            Duration::from_secs(5),
            build_router(state.clone()).oneshot(
                Request::builder()
                    .method("GET")
                    .uri("/demo/contribution/claims/claim-f03/dispute-state")
                    .body(Body::empty())
                    .unwrap(),
            ),
        )
        .await
        .expect("recovered request timed out")
        .unwrap();
        assert_eq!(recovered_response.status(), StatusCode::OK);
        let recovered_bytes = axum::body::to_bytes(recovered_response.into_body(), 64 * 1024)
            .await
            .unwrap();
        let recovered_json: serde_json::Value = serde_json::from_slice(&recovered_bytes).unwrap();
        assert_eq!(
            recovered_json,
            serde_json::json!({"claim_id": "claim-f03", "state": "active"})
        );

        release.add_permits(1);
        drop(held_permits);
        upstream_task.abort();
        let _ = upstream_task.await;
    }

    /// Static files come from one table: each is served with its content type and the document
    /// CSP, the shared browser modules exist for the operator console, and a demo-only asset is
    /// a plain API-CSP 404 there.
    #[tokio::test]
    async fn static_files_carry_their_type_and_the_document_policy() {
        let operator = spawn_shell(true).await;
        let demo = spawn_shell(false).await;
        let get = |base: &str, path: &str| {
            let url = format!("{base}{path}");
            async move { http_client().get(url).send().await.unwrap() }
        };
        for (base, path, content_type) in [
            (&operator.base, "/operator", "text/html; charset=utf-8"),
            (
                &operator.base,
                "/static/ratahq.css",
                "text/css; charset=utf-8",
            ),
            (
                &operator.base,
                "/static/runtime.js",
                "application/javascript; charset=utf-8",
            ),
            (
                &operator.base,
                "/static/signing.js",
                "application/javascript; charset=utf-8",
            ),
            (
                &operator.base,
                "/static/operator.js",
                "application/javascript; charset=utf-8",
            ),
            (&demo.base, "/", "text/html; charset=utf-8"),
            (&demo.base, "/workbench", "text/html; charset=utf-8"),
            (&demo.base, "/join", "text/html; charset=utf-8"),
            (&demo.base, "/consumer", "text/html; charset=utf-8"),
            (&demo.base, "/llms.txt", "text/plain; charset=utf-8"),
            (&demo.base, "/llms-full.txt", "text/plain; charset=utf-8"),
            (
                &demo.base,
                "/static/landing.js",
                "application/javascript; charset=utf-8",
            ),
            (
                &demo.base,
                "/static/workbench.js",
                "application/javascript; charset=utf-8",
            ),
            (
                &demo.base,
                "/static/join.js",
                "application/javascript; charset=utf-8",
            ),
            (
                &demo.base,
                "/static/consumer.js",
                "application/javascript; charset=utf-8",
            ),
            (
                &demo.base,
                "/static/noble-ed25519.js",
                "application/javascript; charset=utf-8",
            ),
        ] {
            let response = get(base, path).await;
            assert_eq!(response.status(), 200, "{path}");
            assert_eq!(response.headers()["content-type"], content_type, "{path}");
            assert_eq!(
                response.headers()["content-security-policy"],
                DOC_CSP,
                "{path}"
            );
        }
        for (base, path) in [
            (&operator.base, "/static/join.js"),
            (&operator.base, "/static/landing.js"),
            (&operator.base, "/llms.txt"),
            (&operator.base, "/llms-full.txt"),
            (&operator.base, "/consumer"),
            (&demo.base, "/operator"),
            (&demo.base, "/static/missing.js"),
        ] {
            let response = get(base, path).await;
            assert_eq!(response.status(), 404, "{path}");
            assert_eq!(
                response.headers()["content-security-policy"],
                API_CSP,
                "{path}"
            );
        }
        let noble = get(&demo.base, "/static/noble-ed25519.js")
            .await
            .text()
            .await
            .unwrap();
        assert!(noble.starts_with(NOBLE_PRELUDE) && noble.ends_with(NOBLE_POSTLUDE));
    }
}
