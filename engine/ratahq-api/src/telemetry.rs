//! Process telemetry: structured logs, request observation and a Prometheus exposition.
//!
//! Everything here is deliberately dependency-free and bounded. Log lines are one JSON object
//! per line on standard error with a closed set of static field names. Metric labels come only
//! from the router's matched path template, the HTTP method class, the response status and the
//! closed consumer problem vocabulary, so cardinality cannot be driven by a caller. No header,
//! body, path parameter, database URL, token or custody value is ever recorded.

use std::{
    collections::BTreeMap,
    fmt::Write as _,
    sync::{
        LazyLock, Mutex,
        atomic::{AtomicI64, AtomicU64, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use axum::{
    body::{Body, to_bytes},
    extract::{MatchedPath, Request},
    http::{Method, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use ratahq_identity::ReturnCounts;
use ratahq_service::AccessEnds;
pub use ratahq_telemetry::log::{Level, log};
use ratahq_telemetry::metrics::{
    EVIDENCE_CUT_CACHE_HITS, EVIDENCE_CUT_CACHE_MISSES, STORE_SSI_RETRIES,
};
use serde_json::Value;

/// Problem bodies are small; anything larger is not one of ours and is left untouched.
const MAX_PROBLEM_BYTES: usize = 64 * 1024;

/// Fixed request-duration histogram buckets in seconds.
pub const DURATION_BUCKETS: [f64; 13] = [
    0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0, 30.0, 60.0,
];

/// Readiness components exported as `ratahq_readiness{component=...}` gauges.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Component {
    Accepting,
    Database,
    Service,
    Clock,
}

impl Component {
    fn label(self) -> &'static str {
        match self {
            Self::Accepting => "accepting",
            Self::Database => "database",
            Self::Service => "service",
            Self::Clock => "clock",
        }
    }

    const ALL: [Self; 4] = [Self::Accepting, Self::Database, Self::Service, Self::Clock];
}

/// What one refresh of a provider route's keys did.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProviderKeyRefreshOutcome {
    Changed,
    Unchanged,
    Failed,
}

impl ProviderKeyRefreshOutcome {
    const ALL: [Self; 3] = [Self::Changed, Self::Unchanged, Self::Failed];

    pub fn label(self) -> &'static str {
        match self {
            Self::Changed => "changed",
            Self::Unchanged => "unchanged",
            Self::Failed => "failed",
        }
    }
}

fn unix_seconds_f64() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |duration| duration.as_secs_f64())
}

#[derive(Default)]
struct Histogram {
    buckets: [u64; DURATION_BUCKETS.len()],
    count: u64,
    sum: f64,
}

impl Histogram {
    fn observe(&mut self, seconds: f64) {
        for (index, bound) in DURATION_BUCKETS.iter().enumerate() {
            if seconds <= *bound {
                self.buckets[index] += 1;
            }
        }
        self.count += 1;
        self.sum += seconds;
    }

    fn render(&self, out: &mut String, name: &str, labels: &str) {
        for (index, bound) in DURATION_BUCKETS.iter().enumerate() {
            let _ = writeln!(
                out,
                "{name}_bucket{{{labels},le=\"{bound}\"}} {}",
                self.buckets[index]
            );
        }
        let _ = writeln!(out, "{name}_bucket{{{labels},le=\"+Inf\"}} {}", self.count);
        let _ = writeln!(out, "{name}_sum{{{labels}}} {}", self.sum);
        let _ = writeln!(out, "{name}_count{{{labels}}} {}", self.count);
    }
}

/// Fixed work phases; no tenant, operation, or credential enters these labels.
#[derive(Clone, Copy)]
pub enum WorkPhase {
    ServiceLockWait,
    Mutation,
}

impl WorkPhase {
    fn label(self) -> &'static str {
        match self {
            Self::ServiceLockWait => "service_lock_wait",
            Self::Mutation => "mutation",
        }
    }
}

/// Closed evidence intake kind label for `ratahq_evidence_intake_total`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceIntakeKind {
    Record,
    Transition,
}

impl EvidenceIntakeKind {
    fn label(self) -> &'static str {
        match self {
            Self::Record => "record",
            Self::Transition => "transition",
        }
    }

    const ALL: [Self; 2] = [Self::Record, Self::Transition];
}

/// Closed evidence intake outcome label for `ratahq_evidence_intake_total`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvidenceIntakeOutcome {
    Accepted,
    Replayed,
    Refused,
}

impl EvidenceIntakeOutcome {
    fn label(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Replayed => "replayed",
            Self::Refused => "refused",
        }
    }

    const ALL: [Self; 3] = [Self::Accepted, Self::Replayed, Self::Refused];
}

impl From<ratahq_service::DeliveryOutcome> for EvidenceIntakeOutcome {
    fn from(outcome: ratahq_service::DeliveryOutcome) -> Self {
        match outcome {
            ratahq_service::DeliveryOutcome::Accepted => Self::Accepted,
            ratahq_service::DeliveryOutcome::DuplicateDelivery => Self::Replayed,
        }
    }
}

/// Closed trust opinion view label for `ratahq_trust_opinion_total`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrustOpinionView {
    Community,
    Personal,
}

impl TrustOpinionView {
    fn label(self) -> &'static str {
        match self {
            Self::Community => "community",
            Self::Personal => "personal",
        }
    }

    const ALL: [Self; 2] = [Self::Community, Self::Personal];
}

impl From<ratahq_service::TrustOpinionView> for TrustOpinionView {
    fn from(view: ratahq_service::TrustOpinionView) -> Self {
        match view {
            ratahq_service::TrustOpinionView::Community => Self::Community,
            ratahq_service::TrustOpinionView::Personal => Self::Personal,
        }
    }
}

/// Closed trust opinion outcome label for `ratahq_trust_opinion_total`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrustOpinionOutcome {
    Computed,
    Abstained,
    Refused,
}

impl TrustOpinionOutcome {
    fn label(self) -> &'static str {
        match self {
            Self::Computed => "computed",
            Self::Abstained => "abstained",
            Self::Refused => "refused",
        }
    }

    const ALL: [Self; 3] = [Self::Computed, Self::Abstained, Self::Refused];
}

#[derive(Default)]
struct RequestTables {
    requests: BTreeMap<(String, &'static str, u16), u64>,
    problems: BTreeMap<String, u64>,
    durations: BTreeMap<String, Histogram>,
    work_durations: [Histogram; 2],
}

/// Process-wide metric registry. Counters only increase; gauges reflect the latest observation.
pub struct Metrics {
    tables: Mutex<RequestTables>,
    readiness: [AtomicU64; Component::ALL.len()],
    clock_drift_millis: AtomicI64,
    clock_steps_backward: AtomicU64,
    clock_steps_forward: AtomicU64,
    evidence_intake: [[AtomicU64; EvidenceIntakeOutcome::ALL.len()]; EvidenceIntakeKind::ALL.len()],
    trust_opinion: [[AtomicU64; TrustOpinionOutcome::ALL.len()]; TrustOpinionView::ALL.len()],
    subject_rate_limited: AtomicU64,
    return_objections_refused: AtomicU64,
    provider_key_refresh: [AtomicU64; ProviderKeyRefreshOutcome::ALL.len()],
    splits_pending: AtomicU64,
    removed_sign_ins_open: AtomicU64,
    provider_key_routes_failing: AtomicU64,
    provider_key_routes_expired: AtomicU64,
    process_start_seconds: f64,
}

impl Metrics {
    fn new() -> Self {
        Self {
            tables: Mutex::new(RequestTables {
                problems: ratahq_contract::problem::CONSUMER_PROBLEM_CODES
                    .iter()
                    .map(|(code, _)| *code)
                    .chain(["unregistered"])
                    .map(|code| (code.to_owned(), 0))
                    .collect(),
                ..RequestTables::default()
            }),
            readiness: Default::default(),
            clock_drift_millis: AtomicI64::new(0),
            clock_steps_backward: AtomicU64::new(0),
            clock_steps_forward: AtomicU64::new(0),
            evidence_intake: Default::default(),
            trust_opinion: Default::default(),
            subject_rate_limited: AtomicU64::new(0),
            return_objections_refused: AtomicU64::new(0),
            provider_key_refresh: Default::default(),
            splits_pending: AtomicU64::new(0),
            removed_sign_ins_open: AtomicU64::new(0),
            provider_key_routes_failing: AtomicU64::new(0),
            provider_key_routes_expired: AtomicU64::new(0),
            process_start_seconds: unix_seconds_f64(),
        }
    }

    fn tables(&self) -> std::sync::MutexGuard<'_, RequestTables> {
        self.tables
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn record_request(&self, route: &str, method: &Method, status: StatusCode, seconds: f64) {
        let mut tables = self.tables();
        *tables
            .requests
            .entry((route.to_owned(), method_class(method), status.as_u16()))
            .or_insert(0) += 1;
        tables
            .durations
            .entry(route.to_owned())
            .or_default()
            .observe(seconds);
    }

    pub fn record_problem(&self, code: &str) {
        let code = if crate::consumer::consumer_problem_status(code).is_some() {
            code
        } else {
            "unregistered"
        };
        *self.tables().problems.entry(code.to_owned()).or_insert(0) += 1;
    }

    pub fn record_work_duration(&self, phase: WorkPhase, elapsed: Duration) {
        self.tables().work_durations[phase as usize].observe(elapsed.as_secs_f64());
    }

    pub fn record_evidence_intake(&self, kind: EvidenceIntakeKind, outcome: EvidenceIntakeOutcome) {
        self.evidence_intake[kind as usize][outcome as usize].fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_trust_opinion(&self, view: TrustOpinionView, outcome: TrustOpinionOutcome) {
        self.trust_opinion[view as usize][outcome as usize].fetch_add(1, Ordering::Relaxed);
    }

    pub fn record_provider_key_refresh(&self, outcome: ProviderKeyRefreshOutcome) {
        self.provider_key_refresh[outcome as usize].fetch_add(1, Ordering::Relaxed);
    }

    pub fn set_splits_pending(&self, count: u64) {
        self.splits_pending.store(count, Ordering::Relaxed);
    }

    pub fn set_removed_sign_ins_open(&self, count: u64) {
        self.removed_sign_ins_open.store(count, Ordering::Relaxed);
    }

    /// Provider routes whose last key refresh failed, and those whose keys ran out.
    pub fn set_provider_key_status(&self, failing: u64, expired: u64) {
        self.provider_key_routes_failing
            .store(failing, Ordering::Relaxed);
        self.provider_key_routes_expired
            .store(expired, Ordering::Relaxed);
    }

    pub fn record_subject_rate_limited(&self) {
        self.subject_rate_limited.fetch_add(1, Ordering::Relaxed);
    }

    /// A presented objection code stopped nothing.
    pub fn record_return_objection_refused(&self) {
        self.return_objections_refused
            .fetch_add(1, Ordering::Relaxed);
    }

    pub fn set_readiness(&self, component: Component, healthy: bool) {
        self.readiness[component as usize].store(u64::from(healthy), Ordering::Release);
    }

    pub fn readiness(&self, component: Component) -> bool {
        self.readiness[component as usize].load(Ordering::Acquire) == 1
    }

    pub fn record_clock_drift(&self, drift_millis: i64) {
        self.clock_drift_millis
            .store(drift_millis, Ordering::Release);
    }

    pub fn record_clock_step(&self, drift_millis: i64) {
        if drift_millis < 0 {
            self.clock_steps_backward.fetch_add(1, Ordering::Relaxed);
        } else {
            self.clock_steps_forward.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Render the Prometheus text exposition (version 0.0.4).
    pub fn render(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(
            out,
            "# HELP ratahq_build_info Build identity of the running process.\n# TYPE ratahq_build_info gauge\nratahq_build_info{{version=\"{}\"}} 1",
            env!("CARGO_PKG_VERSION")
        );
        let _ = writeln!(
            out,
            "# HELP ratahq_process_start_time_seconds Unix time at which the process started.\n# TYPE ratahq_process_start_time_seconds gauge\nratahq_process_start_time_seconds {}",
            self.process_start_seconds
        );
        let _ = writeln!(
            out,
            "# HELP ratahq_readiness Readiness component state; 1 is healthy.\n# TYPE ratahq_readiness gauge"
        );
        for component in Component::ALL {
            let _ = writeln!(
                out,
                "ratahq_readiness{{component=\"{}\"}} {}",
                component.label(),
                u8::from(self.readiness(component))
            );
        }
        let _ = writeln!(
            out,
            "# HELP ratahq_clock_drift_seconds Wall-clock movement relative to the monotonic clock over the last half-second sample.\n# TYPE ratahq_clock_drift_seconds gauge\nratahq_clock_drift_seconds {}",
            self.clock_drift_millis.load(Ordering::Acquire) as f64 / 1000.0
        );
        let _ = writeln!(
            out,
            "# HELP ratahq_clock_steps_total Wall-clock steps beyond tolerance detected since start.\n# TYPE ratahq_clock_steps_total counter\nratahq_clock_steps_total{{direction=\"backward\"}} {}\nratahq_clock_steps_total{{direction=\"forward\"}} {}",
            self.clock_steps_backward.load(Ordering::Relaxed),
            self.clock_steps_forward.load(Ordering::Relaxed)
        );

        let tables = self.tables();
        let _ = writeln!(
            out,
            "# HELP ratahq_http_requests_total Consumer HTTP requests by matched route, method and status.\n# TYPE ratahq_http_requests_total counter"
        );
        for ((route, method, status), count) in &tables.requests {
            let _ = writeln!(
                out,
                "ratahq_http_requests_total{{route=\"{}\",method=\"{method}\",status=\"{status}\"}} {count}",
                escape(route)
            );
        }
        let _ = writeln!(
            out,
            "# HELP ratahq_http_problems_total Typed problem responses by closed consumer code.\n# TYPE ratahq_http_problems_total counter"
        );
        for (code, count) in &tables.problems {
            let _ = writeln!(
                out,
                "ratahq_http_problems_total{{code=\"{}\"}} {count}",
                escape(code)
            );
        }
        let _ = writeln!(
            out,
            "# HELP ratahq_http_request_duration_seconds Consumer request latency by matched route.\n# TYPE ratahq_http_request_duration_seconds histogram"
        );
        for (route, histogram) in &tables.durations {
            histogram.render(
                &mut out,
                "ratahq_http_request_duration_seconds",
                &format!("route=\"{}\"", escape(route)),
            );
        }
        let _ = writeln!(
            out,
            "# HELP ratahq_work_duration_seconds Time spent waiting for the service lock or executing an owned mutation.\n# TYPE ratahq_work_duration_seconds histogram"
        );
        for phase in [WorkPhase::ServiceLockWait, WorkPhase::Mutation] {
            tables.work_durations[phase as usize].render(
                &mut out,
                "ratahq_work_duration_seconds",
                &format!("phase=\"{}\"", phase.label()),
            );
        }
        drop(tables);

        let _ = writeln!(
            out,
            "# HELP ratahq_evidence_intake_total Platform evidence intake requests by kind and outcome.\n# TYPE ratahq_evidence_intake_total counter"
        );
        for kind in EvidenceIntakeKind::ALL {
            for outcome in EvidenceIntakeOutcome::ALL {
                let count =
                    self.evidence_intake[kind as usize][outcome as usize].load(Ordering::Relaxed);
                let _ = writeln!(
                    out,
                    "ratahq_evidence_intake_total{{kind=\"{}\",outcome=\"{}\"}} {count}",
                    kind.label(),
                    outcome.label()
                );
            }
        }
        let _ = writeln!(
            out,
            "# HELP ratahq_evidence_cut_cache_total Evidence cut cache lookups by outcome.\n# TYPE ratahq_evidence_cut_cache_total counter"
        );
        for (outcome, count) in [
            ("hit", &EVIDENCE_CUT_CACHE_HITS),
            ("miss", &EVIDENCE_CUT_CACHE_MISSES),
        ] {
            let _ = writeln!(
                out,
                "ratahq_evidence_cut_cache_total{{outcome=\"{outcome}\"}} {}",
                count.load(Ordering::Relaxed)
            );
        }
        let _ = writeln!(
            out,
            "# HELP ratahq_trust_opinion_total Trust opinion evaluations by view and outcome.\n# TYPE ratahq_trust_opinion_total counter"
        );
        for view in TrustOpinionView::ALL {
            for outcome in TrustOpinionOutcome::ALL {
                let count =
                    self.trust_opinion[view as usize][outcome as usize].load(Ordering::Relaxed);
                let _ = writeln!(
                    out,
                    "ratahq_trust_opinion_total{{view=\"{}\",outcome=\"{}\"}} {count}",
                    view.label(),
                    outcome.label()
                );
            }
        }
        let _ = writeln!(
            out,
            "# HELP ratahq_store_ssi_retries_total PostgreSQL 40001 serialization retries.\n# TYPE ratahq_store_ssi_retries_total counter\nratahq_store_ssi_retries_total {}",
            STORE_SSI_RETRIES.load(Ordering::Relaxed)
        );
        let _ = writeln!(
            out,
            "# HELP ratahq_subject_rate_limited_total End-person subject requests rejected by rate limiting.\n# TYPE ratahq_subject_rate_limited_total counter\nratahq_subject_rate_limited_total {}",
            self.subject_rate_limited.load(Ordering::Relaxed)
        );
        let _ = writeln!(
            out,
            "# HELP ratahq_identity_return_objections_refused_total Presented objection codes that stopped no return.\n# TYPE ratahq_identity_return_objections_refused_total counter\nratahq_identity_return_objections_refused_total {}",
            self.return_objections_refused.load(Ordering::Relaxed)
        );
        let _ = writeln!(
            out,
            "# HELP ratahq_startup_splits_pending Listed splits still requiring adjudication at startup.\n# TYPE ratahq_startup_splits_pending gauge\nratahq_startup_splits_pending {}",
            self.splits_pending.load(Ordering::Relaxed)
        );
        let _ = writeln!(
            out,
            "# HELP ratahq_startup_removed_sign_ins_open Sign-ins that their person had removed and that still opened an account at startup.\n# TYPE ratahq_startup_removed_sign_ins_open gauge\nratahq_startup_removed_sign_ins_open {}",
            self.removed_sign_ins_open.load(Ordering::Relaxed)
        );
        let _ = writeln!(
            out,
            "# HELP ratahq_provider_key_refresh_total Refreshes of sign-in provider keys by outcome.\n# TYPE ratahq_provider_key_refresh_total counter"
        );
        for outcome in ProviderKeyRefreshOutcome::ALL {
            let _ = writeln!(
                out,
                "ratahq_provider_key_refresh_total{{outcome=\"{}\"}} {}",
                outcome.label(),
                self.provider_key_refresh[outcome as usize].load(Ordering::Relaxed)
            );
        }
        let _ = writeln!(
            out,
            "# HELP ratahq_provider_key_routes Sign-in provider routes whose last key refresh failed, and those whose keys reached their time limit.\n# TYPE ratahq_provider_key_routes gauge\nratahq_provider_key_routes{{state=\"failing\"}} {}\nratahq_provider_key_routes{{state=\"expired\"}} {}",
            self.provider_key_routes_failing.load(Ordering::Relaxed),
            self.provider_key_routes_expired.load(Ordering::Relaxed)
        );
        out
    }
}

fn escape(label: &str) -> String {
    label
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

fn method_class(method: &Method) -> &'static str {
    match *method {
        Method::GET => "GET",
        Method::POST => "POST",
        Method::PUT => "PUT",
        Method::DELETE => "DELETE",
        Method::HEAD => "HEAD",
        Method::OPTIONS => "OPTIONS",
        Method::PATCH => "PATCH",
        _ => "OTHER",
    }
}

static METRICS: LazyLock<Metrics> = LazyLock::new(Metrics::new);

/// The one process registry.
pub fn metrics() -> &'static Metrics {
    &METRICS
}

/// Route label for requests that matched no route template.
pub const UNMATCHED_ROUTE: &str = "unmatched";

/// Outermost consumer middleware. It records the matched route template, method class, status,
/// latency and, for typed problems, the closed problem code; then emits one request log line.
/// It never reads request headers or bodies and never records path parameter values.
pub async fn observe_request(request: Request, next: Next) -> Response {
    let started = Instant::now();
    let method = request.method().clone();
    let route = request
        .extensions()
        .get::<MatchedPath>()
        .map_or(UNMATCHED_ROUTE, MatchedPath::as_str)
        .to_owned();
    let response = next.run(request).await;
    let status = response.status();
    let request_id = response
        .headers()
        .get("x-request-id")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let (response, code) = extract_problem_code(response).await;
    let seconds = started.elapsed().as_secs_f64();

    let registry = metrics();
    registry.record_request(&route, &method, status, seconds);
    if let Some(kind) = refused_intake(&route, &method, status) {
        registry.record_evidence_intake(kind, EvidenceIntakeOutcome::Refused);
    }
    if let Some(code) = &code {
        registry.record_problem(code);
    }
    let level = if status.is_server_error() {
        Level::Error
    } else if status.is_client_error() {
        Level::Warn
    } else {
        Level::Info
    };
    log(
        level,
        "http-request",
        &[
            ("request_id", Value::from(request_id)),
            ("method", Value::from(method_class(&method))),
            ("route", Value::from(route)),
            ("status", Value::from(status.as_u16())),
            ("code", Value::from(code)),
            (
                "duration_ms",
                Value::from((seconds * 1000.0).round().max(0.0) as u64),
            ),
        ],
    );
    response
}

/// The evidence intake a client error refused, including one refused before the handler ran. The
/// handlers count accepted and replayed writes; a server error is neither.
fn refused_intake(route: &str, method: &Method, status: StatusCode) -> Option<EvidenceIntakeKind> {
    if method != Method::POST || !status.is_client_error() {
        return None;
    }
    match route {
        "/api/v1/evidence/records" => Some(EvidenceIntakeKind::Record),
        "/api/v1/evidence/transitions" => Some(EvidenceIntakeKind::Transition),
        _ => None,
    }
}

async fn extract_problem_code(response: Response) -> (Response, Option<String>) {
    let is_problem = response
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|value| value == "application/problem+json");
    if !is_problem {
        return (response, None);
    }
    let (parts, body) = response.into_parts();
    match to_bytes(body, MAX_PROBLEM_BYTES).await {
        Ok(bytes) => {
            let code = serde_json::from_slice::<Value>(&bytes)
                .ok()
                .and_then(|value| value.get("code")?.as_str().map(str::to_owned));
            (Response::from_parts(parts, Body::from(bytes)), code)
        }
        Err(_) => (
            StatusCode::INTERNAL_SERVER_ERROR.into_response(),
            Some("serialization".to_owned()),
        ),
    }
}

/// Seconds until access ends, negative once it has. A role without enabled access has no sample,
/// which the alert rules report for the operator.
fn render_access_remaining(out: &mut String, ends: AccessEnds, now: f64) {
    let _ = writeln!(
        out,
        "# HELP ratahq_access_remaining_seconds Time until the operator's or the first adjudicator's access ends; negative once it has.\n# TYPE ratahq_access_remaining_seconds gauge"
    );
    for (role, end) in [
        ("operator", ends.operator),
        ("adjudicator", ends.adjudicator),
    ] {
        if let Some(end) = end {
            let _ = writeln!(
                out,
                "ratahq_access_remaining_seconds{{role=\"{role}\"}} {}",
                (end as f64 - now).floor()
            );
        }
    }
}

/// The returns of accounts by state. No label names a person, a handle or a return.
fn render_returns(out: &mut String, returns: ReturnCounts) {
    let _ = writeln!(
        out,
        "# HELP ratahq_identity_returns Returns of an account by state; stopped counts people whose last return was stopped.\n# TYPE ratahq_identity_returns gauge"
    );
    for (state, count) in [
        ("notice-due", returns.notice_due),
        ("waiting", returns.waiting),
        ("ready", returns.ready),
        ("expired", returns.expired),
        ("stopped", returns.stopped),
    ] {
        let _ = writeln!(out, "ratahq_identity_returns{{state=\"{state}\"}} {count}");
    }
    let _ = writeln!(
        out,
        "# HELP ratahq_identity_returns_overruling_new Open returns that go on after an objection and were approved within the last hour.\n# TYPE ratahq_identity_returns_overruling_new gauge\nratahq_identity_returns_overruling_new {}",
        returns.overruling_new
    );
    let _ = writeln!(
        out,
        "# HELP ratahq_identity_return_notice_due_age_seconds How long the return that waits longest for its notice has done so; 0 without one.\n# TYPE ratahq_identity_return_notice_due_age_seconds gauge\nratahq_identity_return_notice_due_age_seconds {}",
        returns.notice_due_age
    );
}

/// `GET /metrics` handler. Plain text, never cached, no caller-influenced content.
pub async fn metrics_handler(access_ends: AccessEnds, returns: ReturnCounts) -> Response {
    let mut body = metrics().render();
    render_returns(&mut body, returns);
    render_access_remaining(&mut body, access_ends, unix_seconds_f64());
    (
        StatusCode::OK,
        [
            (
                header::CONTENT_TYPE,
                "text/plain; version=0.0.4; charset=utf-8",
            ),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use axum::{Router, middleware, routing::get};
    use tower::ServiceExt;

    use super::*;

    #[test]
    fn returns_are_counted_by_state_only() {
        let mut out = String::new();
        render_returns(
            &mut out,
            ReturnCounts {
                notice_due: 1,
                waiting: 2,
                ready: 3,
                expired: 4,
                stopped: 5,
                overruling_new: 6,
                notice_due_age: 7,
            },
        );
        let samples: Vec<_> = out.lines().filter(|line| !line.starts_with('#')).collect();
        assert_eq!(
            samples,
            [
                "ratahq_identity_returns{state=\"notice-due\"} 1",
                "ratahq_identity_returns{state=\"waiting\"} 2",
                "ratahq_identity_returns{state=\"ready\"} 3",
                "ratahq_identity_returns{state=\"expired\"} 4",
                "ratahq_identity_returns{state=\"stopped\"} 5",
                "ratahq_identity_returns_overruling_new 6",
                "ratahq_identity_return_notice_due_age_seconds 7",
            ]
        );
    }

    #[test]
    fn histogram_is_cumulative() {
        let mut histogram = Histogram::default();
        let observations = [0.003, 0.3, 9.0];
        for seconds in observations {
            histogram.observe(seconds);
        }
        assert_eq!(histogram.count, 3);
        for (bucket, bound) in histogram.buckets.iter().zip(DURATION_BUCKETS) {
            assert_eq!(
                *bucket,
                observations.iter().filter(|value| **value <= bound).count() as u64
            );
        }
    }

    #[test]
    fn work_duration_metrics_have_fixed_phases_and_cover_deadlines() {
        let metrics = Metrics::new();
        metrics.record_work_duration(WorkPhase::ServiceLockWait, Duration::from_secs(30));
        metrics.record_work_duration(WorkPhase::Mutation, Duration::from_secs(60));
        let rendered = metrics.render();
        assert!(
            rendered.contains("ratahq_work_duration_seconds_count{phase=\"service_lock_wait\"} 1")
        );
        assert!(rendered.contains("ratahq_work_duration_seconds_sum{phase=\"mutation\"} 60"));
        assert!(
            rendered
                .contains("ratahq_work_duration_seconds_bucket{phase=\"mutation\",le=\"30\"} 0")
        );
        assert!(
            rendered
                .contains("ratahq_work_duration_seconds_bucket{phase=\"mutation\",le=\"60\"} 1")
        );
    }

    #[test]
    fn unregistered_problem_codes_collapse_to_one_label() {
        let registry = Metrics::new();
        registry.record_problem("invalid-client");
        registry.record_problem("caller-chosen-junk");
        registry.record_problem("another-junk");
        let rendered = registry.render();
        assert!(rendered.contains("ratahq_http_problems_total{code=\"invalid-client\"} 1"));
        assert!(rendered.contains("ratahq_http_problems_total{code=\"unregistered\"} 2"));
        assert!(!rendered.contains("caller-chosen-junk"));
    }

    /// `increase()` sees no change in a series that first appears at 1, so an alert on the first
    /// refusal of a kind needs every series from the start.
    #[test]
    fn every_problem_code_is_exported_at_zero_from_the_start() {
        let rendered = Metrics::new().render();
        for (code, _) in ratahq_contract::problem::CONSUMER_PROBLEM_CODES {
            let series = format!("ratahq_http_problems_total{{code=\"{code}\"}} 0");
            assert!(rendered.contains(&series), "{code}");
        }
        assert!(rendered.contains("ratahq_http_problems_total{code=\"unregistered\"} 0"));
    }

    #[test]
    fn access_remaining_counts_down_and_names_nobody() {
        let render = |ends, now| {
            let mut out = String::new();
            render_access_remaining(&mut out, ends, now);
            out.lines()
                .filter(|line| !line.starts_with('#'))
                .collect::<Vec<_>>()
                .join("\n")
        };
        let ends = AccessEnds {
            operator: Some(10_000),
            adjudicator: Some(9_000),
        };
        assert_eq!(
            render(ends, 9_500.0),
            "ratahq_access_remaining_seconds{role=\"operator\"} 500\n\
             ratahq_access_remaining_seconds{role=\"adjudicator\"} -500"
        );
        assert_eq!(render(AccessEnds::default(), 9_500.0), "");
    }

    #[test]
    fn readiness_and_clock_gauges_render() {
        let registry = Metrics::new();
        registry.set_readiness(Component::Database, true);
        registry.record_clock_drift(-2500);
        registry.record_clock_step(-2500);
        let rendered = registry.render();
        assert!(rendered.contains("ratahq_readiness{component=\"database\"} 1"));
        assert!(rendered.contains("ratahq_readiness{component=\"clock\"} 0"));
        assert!(rendered.contains("ratahq_clock_drift_seconds -2.5"));
        assert!(rendered.contains("ratahq_clock_steps_total{direction=\"backward\"} 1"));
    }

    #[tokio::test]
    async fn middleware_labels_by_route_template_not_path_value() {
        let app = Router::new()
            .route(
                "/things/{id}",
                get(|| async {
                    crate::error::ApiError::TypedRefusal {
                        status: StatusCode::NOT_FOUND,
                        code: "operation-not-found",
                        detail: "unavailable".to_owned(),
                    }
                }),
            )
            .layer(middleware::from_fn(observe_request));
        let response = app
            .oneshot(
                Request::builder()
                    .uri("/things/secret-value-1234")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
        let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap()["code"],
            "operation-not-found"
        );
        let rendered = metrics().render();
        assert!(rendered.contains(
            "ratahq_http_requests_total{route=\"/things/{id}\",method=\"GET\",status=\"404\"}"
        ));
        assert!(rendered.contains("ratahq_http_problems_total{code=\"operation-not-found\"}"));
        assert!(!rendered.contains("secret-value-1234"));
    }

    #[tokio::test]
    async fn metrics_endpoint_is_plain_text_and_uncached() {
        let response = metrics_handler(AccessEnds::default(), ReturnCounts::default()).await;
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "text/plain; version=0.0.4; charset=utf-8"
        );
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        let body = to_bytes(response.into_body(), 1024 * 1024).await.unwrap();
        assert!(
            std::str::from_utf8(&body)
                .unwrap()
                .contains("ratahq_build_info")
        );
    }

    #[test]
    fn domain_counters_render_with_closed_labels() {
        let registry = Metrics::new();
        registry
            .record_evidence_intake(EvidenceIntakeKind::Record, EvidenceIntakeOutcome::Accepted);
        registry.record_evidence_intake(
            EvidenceIntakeKind::Transition,
            EvidenceIntakeOutcome::Refused,
        );
        registry.record_trust_opinion(TrustOpinionView::Community, TrustOpinionOutcome::Abstained);
        registry.record_trust_opinion(TrustOpinionView::Personal, TrustOpinionOutcome::Computed);
        registry.record_subject_rate_limited();
        registry.record_subject_rate_limited();
        registry.record_provider_key_refresh(ProviderKeyRefreshOutcome::Failed);
        registry.set_provider_key_status(2, 1);
        registry.set_splits_pending(2);
        registry.set_removed_sign_ins_open(3);
        for gauge in [
            "ratahq_startup_splits_pending 2",
            "ratahq_startup_removed_sign_ins_open 3",
        ] {
            assert!(registry.render().contains(gauge), "{gauge}");
        }

        let rendered = registry.render();
        assert!(
            rendered
                .contains("ratahq_evidence_intake_total{kind=\"record\",outcome=\"accepted\"} 1")
        );
        assert!(
            rendered.contains(
                "ratahq_evidence_intake_total{kind=\"transition\",outcome=\"refused\"} 1"
            )
        );
        // Process-wide counters: other tests in this binary may move them.
        assert!(rendered.contains("ratahq_evidence_cut_cache_total{outcome=\"hit\"} "));
        assert!(rendered.contains("ratahq_evidence_cut_cache_total{outcome=\"miss\"} "));
        assert!(
            rendered
                .contains("ratahq_trust_opinion_total{view=\"community\",outcome=\"abstained\"} 1")
        );
        assert!(
            rendered
                .contains("ratahq_trust_opinion_total{view=\"personal\",outcome=\"computed\"} 1")
        );
        assert!(rendered.contains("ratahq_store_ssi_retries_total "));
        assert!(rendered.contains("ratahq_subject_rate_limited_total 2"));
        assert!(rendered.contains("ratahq_provider_key_refresh_total{outcome=\"changed\"} 0"));
        assert!(rendered.contains("ratahq_provider_key_refresh_total{outcome=\"failed\"} 1"));
        assert!(rendered.contains("ratahq_provider_key_routes{state=\"failing\"} 2"));
        assert!(rendered.contains("ratahq_provider_key_routes{state=\"expired\"} 1"));
    }

    #[test]
    fn only_a_client_error_the_caller_received_is_a_refused_intake() {
        let records = "/api/v1/evidence/records";
        let refused = |route, method, status| refused_intake(route, &method, status);
        assert_eq!(
            refused(records, Method::POST, StatusCode::BAD_REQUEST),
            Some(EvidenceIntakeKind::Record)
        );
        assert_eq!(
            refused(
                "/api/v1/evidence/transitions",
                Method::POST,
                StatusCode::CONFLICT
            ),
            Some(EvidenceIntakeKind::Transition)
        );
        for (route, method, status) in [
            (records, Method::POST, StatusCode::OK),
            // A body that arrives too slowly is answered 503.
            (records, Method::POST, StatusCode::SERVICE_UNAVAILABLE),
            (records, Method::GET, StatusCode::METHOD_NOT_ALLOWED),
            ("/api/v1/token", Method::POST, StatusCode::BAD_REQUEST),
        ] {
            assert_eq!(refused(route, method, status), None);
        }
    }
}
