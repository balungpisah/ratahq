//! Operator console state: activity feed, onboard history, and a cached upstream sampler.
//!
//! Everything here is bounded and in memory only. The activity ring holds request routes as
//! matched templates (never raw paths), and upstream metrics are reduced to parsed numeric and
//! label values before they reach a browser. The sampler keeps at most one upstream sample in
//! flight, even when callers are cancelled, and shares a fresh sample between concurrent callers
//! for [`SAMPLE_TTL`].

use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use ratahq_consumer_client::{BoundedBodyError, read_response_bounded};
use ratahq_telemetry::metrics;
use serde::Serialize;

pub const ACTIVITY_CAPACITY: usize = 500;
pub const OPERATION_CAPACITY: usize = 100;
pub const SAMPLE_TTL: Duration = Duration::from_secs(2);
/// The `[10m]` window of `increase(ratahq_clock_steps_total[10m]) > 0` in `alerts.yaml`.
pub const CLOCK_STEP_WINDOW: Duration = Duration::from_secs(600);
/// Background sampling cadence: alert windows and `for:` durations accumulate without an open
/// console.
pub const ALERT_SAMPLE_PERIOD: Duration = Duration::from_secs(15);
const WINDOW_5M: Duration = Duration::from_secs(300);
const WINDOW_15M: Duration = Duration::from_secs(900);
const MAX_ALERT_WINDOW: Duration = WINDOW_15M;
/// A 900 s window holds at most ~451 observations at the [`SAMPLE_TTL`] floor; defensive only.
const MAX_WINDOW_OBSERVATIONS: usize = 512;
/// `abs(ratahq_clock_drift_seconds) > 0.5` in `alerts.yaml`.
const CLOCK_DRIFT_SECONDS: f64 = 0.5;
/// `RataHQSlowRequests` threshold; an exact `le="1"` boundary of the shared
/// `ratahq_telemetry::metrics::DURATION_BUCKETS` (asserted in the tests).
pub const SLOW_REQUEST_SECONDS: f64 = 1.0;
const MAX_METRICS_BYTES: u64 = 1024 * 1024;
const MAX_SAMPLES: usize = 20_000;
const MAX_LABELS: usize = 16;
const MAX_LABEL_CHARS: usize = 256;
const MAX_RECORDED_TEXT_CHARS: usize = 128;

pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn bounded_text(value: &str) -> String {
    value.chars().take(MAX_RECORDED_TEXT_CHARS).collect()
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EventLevel {
    Info,
    Warn,
    Error,
}

impl EventLevel {
    pub fn for_status(status: u16) -> Self {
        if status >= 500 {
            Self::Error
        } else if status >= 400 {
            Self::Warn
        } else {
            Self::Info
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct ActivityEvent {
    pub seq: u64,
    pub at_unix_ms: u64,
    pub level: EventLevel,
    #[serde(flatten)]
    pub body: EventBody,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum EventBody {
    Request {
        request_id: String,
        method: &'static str,
        route: String,
        status: u16,
        duration_ms: u64,
    },
    Readiness {
        target: String,
        from: String,
        to: String,
    },
    Alert {
        alert: &'static str,
        from: &'static str,
        to: &'static str,
    },
    Operator {
        action: &'static str,
        application_id: String,
        outcome: &'static str,
        status: u16,
        code: Option<String>,
        operation_id: Option<String>,
        request_id: String,
    },
}

#[derive(Default)]
struct ActivityRing {
    events: VecDeque<ActivityEvent>,
    last_seq: u64,
}

/// Shared handle to the bounded activity ring, cloneable into the sampler task.
#[derive(Clone, Default)]
struct Activity(Arc<Mutex<ActivityRing>>);

impl Activity {
    fn record(&self, level: EventLevel, body: EventBody) {
        let mut ring = lock(&self.0);
        ring.last_seq += 1;
        let event = ActivityEvent {
            seq: ring.last_seq,
            at_unix_ms: now_unix_ms(),
            level,
            body,
        };
        if ring.events.len() == ACTIVITY_CAPACITY {
            ring.events.pop_front();
        }
        ring.events.push_back(event);
    }
}

/// One management submission made through this shell. `action` identifies the
/// write, `application_id` is its subject, and `request_id_param` carries the
/// resource identifier needed by a typed follow-up lookup when one exists.
#[derive(Clone, Debug, Serialize)]
pub struct OperationEntry {
    pub action: &'static str,
    pub application_id: String,
    /// The resource identifier needed by a typed follow-up lookup. Registration
    /// decisions use this for `/operator/registration-requests/{request_id}`;
    /// it is retained independently of the queue currently shown in the UI.
    pub request_id_param: Option<String>,
    pub submitted_at_unix_ms: u64,
    pub outcome: &'static str,
    pub status: u16,
    pub code: Option<String>,
    pub request_id: String,
    pub operation_id: Option<String>,
    pub last_state: Option<String>,
    pub last_checked_at_unix_ms: Option<u64>,
}

/// One journaled management write. `subject` is the application or client id it
/// targeted; `request_id_param` is an optional typed resource identifier kept
/// with the entry so browser reloads do not depend on a transient queue map.
pub struct ManagementRecord<'a> {
    pub action: &'static str,
    pub subject: &'a str,
    pub request_id_param: Option<&'a str>,
    pub status: u16,
    pub code: Option<String>,
    pub request_id: &'a str,
    pub operation_id: Option<String>,
    pub last_state: Option<String>,
}

/// Outcome class for a management attempt, from the status and problem code the shell returned.
pub fn management_outcome(status: u16, code: Option<&str>) -> &'static str {
    if (200..300).contains(&status) {
        "accepted"
    } else if status >= 500
        || matches!(
            code,
            Some("upstream-unavailable" | "dependency-unavailable")
        )
    {
        "unavailable"
    } else {
        "refused"
    }
}

/// `result.operation_id` from a canonical operation response, if it has the operation grammar.
pub fn extract_operation_id(value: &serde_json::Value) -> Option<String> {
    value
        .get("result")
        .and_then(|result| result.get("operation_id"))
        .and_then(serde_json::Value::as_str)
        .filter(|id| ratahq_contract::valid_operation_id(id))
        .map(str::to_owned)
}

/// `result.state` (or `result.status`) from a canonical operation response, bounded.
pub fn extract_state(value: &serde_json::Value) -> Option<String> {
    let result = value.get("result")?;
    result
        .get("state")
        .or_else(|| result.get("status"))
        .and_then(serde_json::Value::as_str)
        .map(bounded_text)
}

/// Upstream endpoints the sampler reads, with the pinned-root readiness client.
#[derive(Clone)]
pub struct SampleTargets {
    pub client: reqwest::Client,
    pub edge_readyz: Arc<str>,
    pub management_readyz: Arc<str>,
    pub metrics: Arc<str>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ProbeView {
    pub target: &'static str,
    pub state: &'static str,
    pub http_status: Option<u16>,
    pub latency_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct ProcessError {
    pub code: &'static str,
    pub http_status: Option<u16>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ComponentView {
    pub name: String,
    pub healthy: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct RequestCount {
    pub route: String,
    pub method: String,
    pub status: u16,
    pub count: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct ProblemCount {
    pub code: String,
    pub count: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct LatencyView {
    pub route: String,
    pub count: u64,
    pub mean_seconds: Option<f64>,
    pub p95_upper_bound_seconds: Option<f64>,
    /// Cumulative count in the `le` bucket equal to `SLOW_REQUEST_SECONDS`, if exported. Not
    /// serialized.
    #[serde(skip)]
    pub within_slow_threshold: Option<u64>,
}

#[derive(Clone, Debug, Default)]
pub struct ProcessMetrics {
    pub version: Option<String>,
    pub started_at_unix_seconds: Option<f64>,
    pub components: Vec<ComponentView>,
    pub clock_drift_seconds: Option<f64>,
    /// The time left for each exported role, and whether the operator is one of them.
    pub access_remaining_seconds: Vec<f64>,
    pub operator_access_known: bool,
    pub clock_steps_backward: Option<u64>,
    pub clock_steps_forward: Option<u64>,
    pub requests: Vec<RequestCount>,
    pub problems: Vec<ProblemCount>,
    pub latency: Vec<LatencyView>,
    pub evidence_intake_refused: u64,
    pub evidence_cut_cache_miss: u64,
    pub trust_opinion_abstained: u64,
    pub store_ssi_retries: u64,
    pub subject_rate_limited: u64,
    pub provider_key_routes_failing: Option<u64>,
    pub provider_key_routes_expired: Option<u64>,
}

impl ProcessMetrics {
    pub fn component(&self, name: &str) -> Option<bool> {
        self.components
            .iter()
            .find(|component| component.name == name)
            .map(|component| component.healthy)
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct AlertView {
    pub id: &'static str,
    pub severity: &'static str,
    pub state: &'static str,
    pub summary: &'static str,
    pub runbook: Option<&'static str>,
    pub since_unix_ms: Option<u64>,
}

/// One shared upstream observation.
#[derive(Debug)]
pub struct Sample {
    pub observed_at_unix_ms: u64,
    pub probes: Vec<ProbeView>,
    pub process: Result<ProcessMetrics, ProcessError>,
    pub alerts: Vec<AlertView>,
}

#[derive(Default)]
struct SamplerState {
    cached: Option<(Instant, Arc<Sample>)>,
    probe_states: HashMap<&'static str, &'static str>,
    component_states: BTreeMap<String, bool>,
    alert_states: HashMap<&'static str, (&'static str, u64)>,
    clock_steps: Option<ClockStepTrack>,
    windows: Option<WindowHistory>,
    /// When each rule's raw condition started holding, for `for:` gating.
    pending_since: HashMap<&'static str, Instant>,
    /// Process start the `for:` timers belong to; `None` until the first successful scrape.
    gate_started_at: Option<Option<f64>>,
}

/// What the shell has seen of `ratahq_clock_steps_total` (backward + forward) for one process
/// incarnation, identified by `ratahq_process_start_time_seconds`.
#[derive(Clone, Copy, Debug)]
struct ClockStepTrack {
    started_at_unix_seconds: Option<f64>,
    total: u64,
    first_seen: Instant,
    last_increase: Option<Instant>,
    /// The first observation already carried steps that cannot be placed in time.
    unexplained_initial: bool,
}

/// Windowed `RataHQClockStepped`: `firing` only when the step total increased within
/// [`CLOCK_STEP_WINDOW`], mirroring `increase(ratahq_clock_steps_total[10m]) > 0`.
///
/// - Same process (same start time, total not decreased): an increase since the previous
///   sample is stamped at this observation (the latest moment it can have happened, so the
///   alert never clears early), and fires until the window has passed.
/// - First observation of a process (shell boot, a new start time, or a counter reset): a total
///   of 0 is `ok`. A non-zero total fires if the process started within the window, since every
///   step it counts then happened inside the window; it is stamped at this observation. If the
///   process is older (or its start time is absent), the steps may or may not be recent, so the
///   state is `unknown` until the shell has watched the counter for a full window without an
///   increase, then `ok`. The shell does not guess `ok` for a step it cannot place.
/// - No step series: `unknown`, as before.
///
/// Window arithmetic uses the monotonic clock; only the process-start comparison needs wall time.
fn clock_stepped_state(
    track: &mut Option<ClockStepTrack>,
    process: &Result<ProcessMetrics, ProcessError>,
    now: Instant,
    now_unix_ms: u64,
) -> &'static str {
    let Ok(metrics) = process else {
        return "unknown";
    };
    if metrics.clock_steps_backward.is_none() && metrics.clock_steps_forward.is_none() {
        return "unknown";
    }
    let total = metrics
        .clock_steps_backward
        .unwrap_or(0)
        .saturating_add(metrics.clock_steps_forward.unwrap_or(0));
    let started_at = metrics.started_at_unix_seconds;
    let next = match *track {
        Some(previous)
            if previous.started_at_unix_seconds == started_at && total >= previous.total =>
        {
            ClockStepTrack {
                total,
                last_increase: if total > previous.total {
                    Some(now)
                } else {
                    previous.last_increase
                },
                ..previous
            }
        }
        _ => {
            let now_unix_seconds = now_unix_ms as f64 / 1000.0;
            let started_recently = started_at.is_some_and(|started| {
                now_unix_seconds - started <= CLOCK_STEP_WINDOW.as_secs_f64()
            });
            ClockStepTrack {
                started_at_unix_seconds: started_at,
                total,
                first_seen: now,
                last_increase: (total > 0 && started_recently).then_some(now),
                unexplained_initial: total > 0 && !started_recently,
            }
        }
    };
    *track = Some(next);
    if next
        .last_increase
        .is_some_and(|at| now.saturating_duration_since(at) < CLOCK_STEP_WINDOW)
    {
        "firing"
    } else if next.unexplained_initial
        && now.saturating_duration_since(next.first_seen) < CLOCK_STEP_WINDOW
    {
        "unknown"
    } else {
        "ok"
    }
}

/// Counters the windowed rules read at one observation.
#[derive(Clone, Debug)]
struct WindowObservation {
    at: Instant,
    /// Selector total per `RULES` index; 0 for rules without a counter selector.
    counters: Vec<u64>,
    /// `(route, count, within_slow_threshold)` for routes exporting that bucket, sorted by route.
    latency: Vec<(String, u64, u64)>,
    /// Some route reported latency but none exported the [`SLOW_REQUEST_SECONDS`] bucket, so
    /// the slow-request rule cannot be evaluated.
    slow_bucket_missing: bool,
}

impl WindowObservation {
    fn from_metrics(metrics: &ProcessMetrics, now: Instant) -> Self {
        let counters = RULES
            .iter()
            .map(|rule| match rule.eval {
                Eval::Increase { selector, .. } | Eval::Rate { selector, .. } => {
                    selector.total(metrics)
                }
                _ => 0,
            })
            .collect();
        let mut latency: Vec<(String, u64, u64)> = metrics
            .latency
            .iter()
            .filter_map(|view| {
                view.within_slow_threshold
                    .map(|within| (view.route.clone(), view.count, within))
            })
            .collect();
        latency.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        Self {
            at: now,
            counters,
            slow_bucket_missing: latency.is_empty() && !metrics.latency.is_empty(),
            latency,
        }
    }

    /// `(count, within_slow_threshold)` for `route`, if this observation exported it.
    fn route(&self, route: &str) -> Option<(u64, u64)> {
        self.latency
            .binary_search_by(|(candidate, _, _)| candidate.as_str().cmp(route))
            .ok()
            .map(|index| (self.latency[index].1, self.latency[index].2))
    }

    /// No counter, and no route exported by both observations, went backwards since `previous`.
    fn continues(&self, previous: &Self) -> bool {
        self.counters
            .iter()
            .zip(&previous.counters)
            .all(|(now, before)| now >= before)
            && self.latency.iter().all(|(route, count, within)| {
                previous
                    .route(route)
                    .is_none_or(|(before_count, before_within)| {
                        *count >= before_count && *within >= before_within
                    })
            })
    }
}

/// Observations of one `ratahq-api` incarnation (`ratahq_process_start_time_seconds`).
#[derive(Debug)]
struct WindowHistory {
    started_at_unix_seconds: Option<f64>,
    first_seen_unix_ms: u64,
    observations: VecDeque<WindowObservation>,
}

impl WindowHistory {
    /// The observation a `window` ending at `now` is measured from; `None` is an all-zero baseline.
    ///
    /// Mirrors [`clock_stepped_state`]: an increase between observations is stamped at the later
    /// one, and counts present at the first observation count only if the process started within
    /// the window. Otherwise the first observation is the baseline, so counts the shell cannot
    /// place in time never fire.
    fn baseline(&self, window: Duration, now: Instant) -> Option<&WindowObservation> {
        if let Some(observed) = self
            .observations
            .iter()
            .rev()
            .find(|observation| now.saturating_duration_since(observation.at) >= window)
        {
            return Some(observed);
        }
        let started_within = self.started_at_unix_seconds.is_some_and(|started| {
            self.first_seen_unix_ms as f64 / 1000.0 - started <= window.as_secs_f64()
        });
        if started_within {
            None
        } else {
            self.observations.front()
        }
    }
}

/// Append one successful scrape to the incarnation's history, or start a new history on a new
/// process start time or any counter decrease (as [`ClockStepTrack`] does).
fn observe_windows(
    history: &mut Option<WindowHistory>,
    metrics: &ProcessMetrics,
    now: Instant,
    now_unix_ms: u64,
) {
    let observation = WindowObservation::from_metrics(metrics, now);
    if let Some(existing) = history.as_mut()
        && existing.started_at_unix_seconds == metrics.started_at_unix_seconds
        && existing
            .observations
            .back()
            .is_some_and(|newest| observation.continues(newest))
    {
        let observations = &mut existing.observations;
        observations.push_back(observation);
        while observations.len() > 1
            && now.saturating_duration_since(observations[1].at) >= MAX_ALERT_WINDOW
        {
            observations.pop_front();
        }
        while observations.len() > MAX_WINDOW_OBSERVATIONS {
            observations.pop_front();
        }
        return;
    }
    *history = Some(WindowHistory {
        started_at_unix_seconds: metrics.started_at_unix_seconds,
        first_seen_unix_ms: now_unix_ms,
        observations: VecDeque::from([observation]),
    });
}

/// History-based state of the windowed rule at `RULES[index]`.
///
/// - `Increase`: the selector total grew since the window baseline.
/// - `Rate`: growth over the full window length (never the elapsed time since the baseline)
///   exceeds `per_second`.
/// - `SlowRequests`: some route served fewer than `quantile` of its window requests within
///   [`SLOW_REQUEST_SECONDS`]. Under Prometheus bucket interpolation that is exactly when the
///   quantile exceeds the bucket boundary; routes without that bucket never fire, and when no
///   route exports it the rule is `unknown`, not `ok`.
fn windowed_state(history: &WindowHistory, index: usize, eval: Eval, now: Instant) -> &'static str {
    let Some(current) = history.observations.back() else {
        return "unknown";
    };
    let counter_delta = |window: Duration| {
        let base = history
            .baseline(window, now)
            .map_or(0, |baseline| baseline.counters[index]);
        current.counters[index].saturating_sub(base)
    };
    match eval {
        Eval::Increase { window, .. } => firing(counter_delta(window) > 0),
        Eval::Rate {
            window, per_second, ..
        } => firing(counter_delta(window) as f64 / window.as_secs_f64() > per_second),
        Eval::SlowRequests { .. } if current.slow_bucket_missing => "unknown",
        Eval::SlowRequests { window, quantile } => {
            let baseline = history.baseline(window, now);
            firing(current.latency.iter().any(|(route, count, within)| {
                let (base_count, base_within) = baseline
                    .and_then(|observation| observation.route(route))
                    .unwrap_or((0, 0));
                let requests = count.saturating_sub(base_count);
                let fast = within.saturating_sub(base_within);
                requests > 0 && (fast as f64) < quantile * requests as f64
            }))
        }
        _ => "unknown",
    }
}

pub struct Console {
    started_at_unix_ms: u64,
    started: Instant,
    activity: Activity,
    operations: Mutex<VecDeque<OperationEntry>>,
    sampler: Arc<tokio::sync::Mutex<SamplerState>>,
}

impl Default for Console {
    fn default() -> Self {
        Self::new()
    }
}

impl Console {
    pub fn new() -> Self {
        Self {
            started_at_unix_ms: now_unix_ms(),
            started: Instant::now(),
            activity: Activity::default(),
            operations: Mutex::new(VecDeque::with_capacity(OPERATION_CAPACITY)),
            sampler: Arc::new(tokio::sync::Mutex::new(SamplerState::default())),
        }
    }

    pub fn started_at_unix_ms(&self) -> u64 {
        self.started_at_unix_ms
    }

    pub fn started_at_unix_seconds(&self) -> u64 {
        self.started_at_unix_ms / 1000
    }

    pub fn uptime_seconds(&self) -> u64 {
        self.started.elapsed().as_secs()
    }

    pub fn record(&self, level: EventLevel, body: EventBody) {
        self.activity.record(level, body);
    }

    /// Newest first, only `seq > after`, at most `limit`. Returns the page and the latest seq.
    pub fn activity_page(&self, after: u64, limit: usize) -> (Vec<ActivityEvent>, u64) {
        let ring = lock(&self.activity.0);
        let events = ring
            .events
            .iter()
            .rev()
            .take_while(|event| event.seq > after)
            .take(limit)
            .cloned()
            .collect();
        (events, ring.last_seq)
    }

    pub fn record_onboard(
        &self,
        application_id: &str,
        status: u16,
        code: Option<String>,
        request_id: &str,
        operation_id: Option<String>,
        last_state: Option<String>,
    ) {
        self.record_management(ManagementRecord {
            action: "onboard",
            subject: application_id,
            request_id_param: None,
            status,
            code,
            request_id,
            operation_id,
            last_state,
        });
    }

    /// Record any management write.
    pub fn record_management(&self, record: ManagementRecord<'_>) {
        let ManagementRecord {
            action,
            subject,
            request_id_param,
            status,
            code,
            request_id,
            operation_id,
            last_state,
        } = record;
        let outcome = management_outcome(status, code.as_deref());
        let application_id = bounded_text(subject);
        let request_id_param = request_id_param.map(bounded_text);
        let entry = OperationEntry {
            action,
            application_id: application_id.clone(),
            request_id_param,
            submitted_at_unix_ms: now_unix_ms(),
            outcome,
            status,
            code: code.clone(),
            request_id: request_id.to_owned(),
            operation_id: operation_id.clone(),
            last_state,
            last_checked_at_unix_ms: None,
        };
        {
            let mut operations = lock(&self.operations);
            if operations.len() == OPERATION_CAPACITY {
                operations.pop_back();
            }
            operations.push_front(entry);
        }
        let level = match outcome {
            "accepted" => EventLevel::Info,
            "refused" => EventLevel::Warn,
            _ => EventLevel::Error,
        };
        self.record(
            level,
            EventBody::Operator {
                action,
                application_id,
                outcome,
                status,
                code,
                operation_id,
                request_id: request_id.to_owned(),
            },
        );
    }

    /// Update every history entry for `operation_id` after a successful lookup.
    pub fn record_operation_check(&self, operation_id: &str, state: Option<String>) {
        let now = now_unix_ms();
        let mut operations = lock(&self.operations);
        for entry in operations
            .iter_mut()
            .filter(|entry| entry.operation_id.as_deref() == Some(operation_id))
        {
            entry.last_state.clone_from(&state);
            entry.last_checked_at_unix_ms = Some(now);
        }
    }

    pub fn operations(&self) -> Vec<OperationEntry> {
        lock(&self.operations).iter().cloned().collect()
    }

    /// Return the cached sample if younger than [`SAMPLE_TTL`], else take exactly one new
    /// sample while holding the sampler lock so concurrent callers share it.
    ///
    /// The upstream sample runs in a spawned task that owns the lock guard and writes the cache.
    /// A caller that is dropped mid-sample (client abort) therefore neither releases the lock
    /// nor loses the result: callers queued behind it, or arriving later, get the cached sample.
    /// At most one upstream sample is ever in flight.
    pub async fn sample(&self, targets: &SampleTargets) -> Arc<Sample> {
        let mut guard = Arc::clone(&self.sampler).lock_owned().await;
        if let Some((at, sample)) = &guard.cached
            && at.elapsed() < SAMPLE_TTL
        {
            return Arc::clone(sample);
        }
        let activity = self.activity.clone();
        let targets = targets.clone();
        let task = tokio::spawn(async move {
            let (probes, process) = collect(&targets).await;
            finish_sample(
                &mut guard,
                &activity,
                probes,
                process,
                Instant::now(),
                now_unix_ms(),
            )
        });
        task.await.unwrap_or_else(|_| unavailable_sample())
    }
}

/// Evaluate, record transitions, cache, and return one sample. Runs under the sampler lock.
///
/// Raw states come from `evaluate_alerts`; `RataHQClockStepped` and the windowed rules are then
/// replaced with history-based states, and every rule is gated by its `for:` duration before
/// transitions are recorded.
fn finish_sample(
    state: &mut SamplerState,
    activity: &Activity,
    probes: Vec<ProbeView>,
    process: Result<ProcessMetrics, ProcessError>,
    now: Instant,
    observed_at_unix_ms: u64,
) -> Arc<Sample> {
    let mut evaluated = evaluate_alerts(&probes, &process);
    let clock_stepped =
        clock_stepped_state(&mut state.clock_steps, &process, now, observed_at_unix_ms);
    if let Ok(metrics) = &process {
        observe_windows(&mut state.windows, metrics, now, observed_at_unix_ms);
    }
    let windows = state.windows.as_ref().filter(|_| process.is_ok());
    // `evaluate_alerts` preserves `RULES` order, so the index addresses the window counters.
    for (index, (rule, alert_state)) in evaluated.iter_mut().enumerate() {
        match rule.eval {
            Eval::ClockStepped => *alert_state = clock_stepped,
            Eval::Increase { .. } | Eval::Rate { .. } | Eval::SlowRequests { .. } => {
                if let Some(history) = windows {
                    *alert_state = windowed_state(history, index, rule.eval, now);
                }
            }
            _ => {}
        }
    }
    apply_for_durations(state, &process, &mut evaluated, now);
    record_transitions(activity, state, &probes, &process, &evaluated);
    let alerts = order_alerts(
        evaluated
            .into_iter()
            .map(|(rule, alert_state)| {
                let since_unix_ms = state.alert_states.get(rule.id).map(|(_, since)| *since);
                AlertView {
                    id: rule.id,
                    severity: rule.severity,
                    state: alert_state,
                    summary: rule.summary,
                    runbook: rule.runbook,
                    since_unix_ms,
                }
            })
            .collect(),
    );
    let sample = Arc::new(Sample {
        observed_at_unix_ms,
        probes,
        process,
        alerts,
    });
    state.cached = Some((Instant::now(), Arc::clone(&sample)));
    sample
}

/// Prometheus `for:` semantics: a raw `firing` state is reported as `pending` until the condition
/// has held for the rule's `for_duration` on every sample since it began. Any other raw state
/// (including missing input) resets the timer, and so does a new process start time.
fn apply_for_durations(
    state: &mut SamplerState,
    process: &Result<ProcessMetrics, ProcessError>,
    evaluated: &mut [(&'static Rule, &'static str)],
    now: Instant,
) {
    if let Ok(metrics) = process {
        if state
            .gate_started_at
            .is_some_and(|previous| previous != metrics.started_at_unix_seconds)
        {
            state.pending_since.clear();
        }
        state.gate_started_at = Some(metrics.started_at_unix_seconds);
    }
    for (rule, alert_state) in evaluated {
        if *alert_state == "firing" {
            let since = *state.pending_since.entry(rule.id).or_insert(now);
            if now.saturating_duration_since(since) < rule.for_duration {
                *alert_state = "pending";
            }
        } else {
            state.pending_since.remove(rule.id);
        }
    }
}

/// Only if the sampler task itself panicked: an uncached, all-unreachable view.
fn unavailable_sample() -> Arc<Sample> {
    let unreachable = |target| ProbeView {
        target,
        state: "unreachable",
        http_status: None,
        latency_ms: None,
    };
    let probes = vec![unreachable("edge"), unreachable("management")];
    let process = Err(ProcessError {
        code: "unreachable",
        http_status: None,
    });
    let alerts = order_alerts(
        evaluate_alerts(&probes, &process)
            .into_iter()
            .map(|(rule, alert_state)| AlertView {
                id: rule.id,
                severity: rule.severity,
                state: alert_state,
                summary: rule.summary,
                runbook: rule.runbook,
                since_unix_ms: None,
            })
            .collect(),
    );
    Arc::new(Sample {
        observed_at_unix_ms: now_unix_ms(),
        probes,
        process,
        alerts,
    })
}

/// Compare against the previous observation and push readiness/alert events. The first
/// observation of a target reports only non-healthy states so a healthy boot stays quiet.
fn record_transitions(
    activity: &Activity,
    state: &mut SamplerState,
    probes: &[ProbeView],
    process: &Result<ProcessMetrics, ProcessError>,
    alerts: &[(&'static Rule, &'static str)],
) {
    for probe in probes {
        let previous = state.probe_states.insert(probe.target, probe.state);
        let from = previous.unwrap_or("unknown");
        if from != probe.state && !(previous.is_none() && probe.state == "ready") {
            activity.record(
                if probe.state == "ready" {
                    EventLevel::Info
                } else {
                    EventLevel::Warn
                },
                EventBody::Readiness {
                    target: probe.target.to_owned(),
                    from: from.to_owned(),
                    to: probe.state.to_owned(),
                },
            );
        }
    }
    if let Ok(metrics) = process {
        for component in &metrics.components {
            let previous = state
                .component_states
                .insert(component.name.clone(), component.healthy);
            if previous == Some(component.healthy) || (previous.is_none() && component.healthy) {
                continue;
            }
            let label = |healthy: bool| if healthy { "healthy" } else { "unhealthy" };
            activity.record(
                if component.healthy {
                    EventLevel::Info
                } else {
                    EventLevel::Warn
                },
                EventBody::Readiness {
                    target: format!("process.{}", component.name),
                    from: previous.map_or("unknown", label).to_owned(),
                    to: label(component.healthy).to_owned(),
                },
            );
        }
    }
    let now = now_unix_ms();
    for (rule, alert_state) in alerts {
        let previous = state.alert_states.get(rule.id).map(|(s, _)| *s);
        if previous == Some(*alert_state) {
            continue;
        }
        state.alert_states.insert(rule.id, (alert_state, now));
        let from = previous.unwrap_or("unknown");
        if from == *alert_state || (previous.is_none() && *alert_state == "ok") {
            continue;
        }
        let level = match (*alert_state, rule.severity) {
            ("firing", "page") => EventLevel::Error,
            ("ok", _) => EventLevel::Info,
            _ => EventLevel::Warn,
        };
        activity.record(
            level,
            EventBody::Alert {
                alert: rule.id,
                from,
                to: alert_state,
            },
        );
    }
}

async fn collect(
    targets: &SampleTargets,
) -> (Vec<ProbeView>, Result<ProcessMetrics, ProcessError>) {
    let (edge, management, metrics) = tokio::join!(
        probe(&targets.client, "edge", &targets.edge_readyz),
        probe(&targets.client, "management", &targets.management_readyz),
        scrape(&targets.client, &targets.metrics)
    );
    (vec![edge, management], metrics)
}

async fn probe(client: &reqwest::Client, target: &'static str, url: &str) -> ProbeView {
    let started = Instant::now();
    match client.get(url).send().await {
        Ok(response) => {
            let status = response.status();
            ProbeView {
                target,
                state: if status.is_success() {
                    "ready"
                } else {
                    "not-ready"
                },
                http_status: Some(status.as_u16()),
                latency_ms: Some(u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)),
            }
        }
        Err(_) => ProbeView {
            target,
            state: "unreachable",
            http_status: None,
            latency_ms: None,
        },
    }
}

async fn scrape(client: &reqwest::Client, url: &str) -> Result<ProcessMetrics, ProcessError> {
    let mut response = client.get(url).send().await.map_err(|_| ProcessError {
        code: "unreachable",
        http_status: None,
    })?;
    let status = response.status();
    let http_status = Some(status.as_u16());
    if !status.is_success() {
        return Err(ProcessError {
            code: "http-status",
            http_status,
        });
    }
    let unparseable = ProcessError {
        code: "unparseable",
        http_status,
    };
    let body = read_response_bounded(&mut response, MAX_METRICS_BYTES)
        .await
        .map_err(|error| match error {
            BoundedBodyError::TooLarge => ProcessError {
                code: "unparseable",
                http_status,
            },
            BoundedBodyError::Transport(_) => ProcessError {
                code: "unreachable",
                http_status,
            },
        })?;
    let text = std::str::from_utf8(&body).map_err(|_| unparseable)?;
    process_metrics(&parse_prometheus(text)).ok_or(unparseable)
}

#[derive(Clone, Debug, PartialEq)]
pub struct MetricSample {
    pub name: String,
    pub labels: Vec<(String, String)>,
    pub value: f64,
}

impl MetricSample {
    pub fn label(&self, key: &str) -> Option<&str> {
        self.labels
            .iter()
            .find(|(candidate, _)| candidate == key)
            .map(|(_, value)| value.as_str())
    }
}

/// Parse Prometheus text exposition (0.0.4). Comments, blank lines, and malformed lines are
/// ignored; at most `MAX_SAMPLES` samples are kept.
pub fn parse_prometheus(text: &str) -> Vec<MetricSample> {
    text.lines()
        .filter_map(parse_line)
        .take(MAX_SAMPLES)
        .collect()
}

fn parse_line(line: &str) -> Option<MetricSample> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let name_end = line
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == ':'))
        .unwrap_or(line.len());
    let name = &line[..name_end];
    if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let mut rest = &line[name_end..];
    let mut labels = Vec::new();
    if let Some(after) = rest.strip_prefix('{') {
        let (parsed, remaining) = parse_labels(after)?;
        labels = parsed;
        rest = remaining;
    }
    if !rest.starts_with([' ', '\t']) {
        return None;
    }
    let mut fields = rest.split_ascii_whitespace();
    let value = parse_value(fields.next()?)?;
    if let Some(timestamp) = fields.next() {
        timestamp.parse::<i64>().ok()?;
    }
    if fields.next().is_some() {
        return None;
    }
    Some(MetricSample {
        name: name.to_owned(),
        labels,
        value,
    })
}

fn parse_labels(mut rest: &str) -> Option<(Vec<(String, String)>, &str)> {
    let mut labels = Vec::new();
    loop {
        rest = rest.trim_start();
        if let Some(remaining) = rest.strip_prefix('}') {
            return Some((labels, remaining));
        }
        let key_end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))?;
        let key = &rest[..key_end];
        if key.is_empty() || key.starts_with(|c: char| c.is_ascii_digit()) {
            return None;
        }
        rest = rest[key_end..]
            .trim_start()
            .strip_prefix('=')?
            .trim_start()
            .strip_prefix('"')?;
        let mut value = String::new();
        let mut chars = rest.char_indices();
        let close = loop {
            let (index, c) = chars.next()?;
            match c {
                '"' => break index,
                '\\' => {
                    let (_, escaped) = chars.next()?;
                    match escaped {
                        'n' => value.push('\n'),
                        '\\' => value.push('\\'),
                        '"' => value.push('"'),
                        other => {
                            value.push('\\');
                            value.push(other);
                        }
                    }
                }
                other => value.push(other),
            }
        };
        rest = &rest[close + 1..];
        if labels.len() >= MAX_LABELS || value.chars().count() > MAX_LABEL_CHARS {
            return None;
        }
        labels.push((key.to_owned(), value));
        rest = rest.trim_start();
        if let Some(remaining) = rest.strip_prefix(',') {
            rest = remaining;
        } else if !rest.starts_with('}') {
            return None;
        }
    }
}

fn parse_value(raw: &str) -> Option<f64> {
    match raw {
        "+Inf" | "Inf" => Some(f64::INFINITY),
        "-Inf" => Some(f64::NEG_INFINITY),
        "NaN" => Some(f64::NAN),
        _ if raw
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'.' | b'-' | b'+' | b'e' | b'E')) =>
        {
            raw.parse().ok()
        }
        _ => None,
    }
}

fn finite(value: f64) -> Option<f64> {
    value.is_finite().then_some(value)
}

fn count(value: f64) -> u64 {
    if value.is_finite() && value > 0.0 {
        value as u64
    } else {
        0
    }
}

#[derive(Default)]
struct HistogramAcc {
    buckets: Vec<(f64, f64)>,
    sum: Option<f64>,
    count: Option<f64>,
}

/// Reduce parsed samples to the known `ratahq_*` series. `None` when no known series exists.
pub fn process_metrics(samples: &[MetricSample]) -> Option<ProcessMetrics> {
    let mut metrics = ProcessMetrics::default();
    let mut known = false;
    let mut requests: BTreeMap<(String, String, u16), u64> = BTreeMap::new();
    let mut problems: BTreeMap<String, u64> = BTreeMap::new();
    let mut histograms: BTreeMap<String, HistogramAcc> = BTreeMap::new();
    for sample in samples {
        match sample.name.as_str() {
            metrics::BUILD_INFO => {
                known = true;
                metrics.version = sample.label("version").map(str::to_owned);
            }
            metrics::PROCESS_START_TIME_SECONDS => {
                known = true;
                metrics.started_at_unix_seconds = finite(sample.value);
            }
            metrics::READINESS => {
                known = true;
                if let Some(name) = sample.label("component") {
                    let healthy = sample.value == 1.0;
                    if let Some(existing) = metrics.components.iter_mut().find(|c| c.name == name) {
                        existing.healthy = healthy;
                    } else {
                        metrics.components.push(ComponentView {
                            name: name.to_owned(),
                            healthy,
                        });
                    }
                }
            }
            metrics::CLOCK_DRIFT_SECONDS => {
                known = true;
                metrics.clock_drift_seconds = finite(sample.value);
            }
            metrics::ACCESS_REMAINING_SECONDS => {
                known = true;
                metrics.operator_access_known |= sample.label("role") == Some("operator");
                metrics
                    .access_remaining_seconds
                    .extend(finite(sample.value));
            }
            metrics::CLOCK_STEPS_TOTAL => {
                known = true;
                match sample.label("direction") {
                    Some("backward") => metrics.clock_steps_backward = Some(count(sample.value)),
                    Some("forward") => metrics.clock_steps_forward = Some(count(sample.value)),
                    _ => {}
                }
            }
            metrics::HTTP_REQUESTS_TOTAL => {
                known = true;
                if let (Some(route), Some(method), Some(status)) = (
                    sample.label("route"),
                    sample.label("method"),
                    sample
                        .label("status")
                        .and_then(|status| status.parse::<u16>().ok()),
                ) {
                    *requests
                        .entry((route.to_owned(), method.to_owned(), status))
                        .or_insert(0) += count(sample.value);
                }
            }
            metrics::HTTP_PROBLEMS_TOTAL => {
                known = true;
                if let Some(code) = sample.label("code") {
                    *problems.entry(code.to_owned()).or_insert(0) += count(sample.value);
                }
            }
            metrics::HTTP_REQUEST_DURATION_SECONDS_BUCKET => {
                known = true;
                if let (Some(route), Some(le)) = (sample.label("route"), sample.label("le"))
                    && let Some(le) = parse_value(le)
                {
                    histograms
                        .entry(route.to_owned())
                        .or_default()
                        .buckets
                        .push((le, sample.value));
                }
            }
            metrics::HTTP_REQUEST_DURATION_SECONDS_SUM => {
                known = true;
                if let Some(route) = sample.label("route") {
                    histograms.entry(route.to_owned()).or_default().sum = finite(sample.value);
                }
            }
            metrics::HTTP_REQUEST_DURATION_SECONDS_COUNT => {
                known = true;
                if let Some(route) = sample.label("route") {
                    histograms.entry(route.to_owned()).or_default().count = finite(sample.value);
                }
            }
            metrics::EVIDENCE_INTAKE_TOTAL => {
                known = true;
                if sample.label("outcome") == Some("refused") {
                    metrics.evidence_intake_refused = metrics
                        .evidence_intake_refused
                        .saturating_add(count(sample.value));
                }
            }
            metrics::EVIDENCE_CUT_CACHE_TOTAL => {
                known = true;
                if sample.label("outcome") == Some("miss") {
                    metrics.evidence_cut_cache_miss = metrics
                        .evidence_cut_cache_miss
                        .saturating_add(count(sample.value));
                }
            }
            metrics::TRUST_OPINION_TOTAL => {
                known = true;
                if sample.label("outcome") == Some("abstained") {
                    metrics.trust_opinion_abstained = metrics
                        .trust_opinion_abstained
                        .saturating_add(count(sample.value));
                }
            }
            metrics::STORE_SSI_RETRIES_TOTAL => {
                known = true;
                metrics.store_ssi_retries = metrics
                    .store_ssi_retries
                    .saturating_add(count(sample.value));
            }
            metrics::SUBJECT_RATE_LIMITED_TOTAL => {
                known = true;
                metrics.subject_rate_limited = metrics
                    .subject_rate_limited
                    .saturating_add(count(sample.value));
            }
            metrics::PROVIDER_KEY_ROUTES => {
                known = true;
                match sample.label("state") {
                    Some("failing") => {
                        metrics.provider_key_routes_failing = Some(count(sample.value));
                    }
                    Some("expired") => {
                        metrics.provider_key_routes_expired = Some(count(sample.value));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    if !known {
        return None;
    }
    metrics.requests = requests
        .into_iter()
        .map(|((route, method, status), count)| RequestCount {
            route,
            method,
            status,
            count,
        })
        .collect();
    metrics
        .requests
        .sort_by_key(|entry| std::cmp::Reverse(entry.count));
    metrics.problems = problems
        .into_iter()
        .map(|(code, count)| ProblemCount { code, count })
        .collect();
    metrics
        .problems
        .sort_by_key(|entry| std::cmp::Reverse(entry.count));
    metrics.latency = histograms
        .into_iter()
        .map(|(route, acc)| latency_view(route, acc))
        .collect();
    Some(metrics)
}

fn latency_view(route: String, mut acc: HistogramAcc) -> LatencyView {
    let total = acc.count.or_else(|| {
        acc.buckets
            .iter()
            .find(|(le, _)| *le == f64::INFINITY)
            .map(|(_, cumulative)| *cumulative)
    });
    let total_count = total.map_or(0, count);
    let mean_seconds = match (acc.sum, total_count) {
        (Some(sum), n) if n > 0 => finite(sum / n as f64),
        _ => None,
    };
    let within_slow_threshold = acc
        .buckets
        .iter()
        .find(|(le, _)| *le == SLOW_REQUEST_SECONDS)
        .map(|(_, cumulative)| count(*cumulative));
    acc.buckets.retain(|(le, _)| le.is_finite());
    acc.buckets.sort_by(|a, b| a.0.total_cmp(&b.0));
    let p95_upper_bound_seconds = if total_count == 0 {
        None
    } else {
        let target = 0.95 * total_count as f64;
        acc.buckets
            .iter()
            .find(|(_, cumulative)| *cumulative >= target)
            .map(|(le, _)| *le)
    };
    LatencyView {
        route,
        count: total_count,
        mean_seconds,
        p95_upper_bound_seconds,
        within_slow_threshold,
    }
}

#[derive(Clone, Copy, Debug)]
enum CounterSelector {
    /// `ratahq_http_problems_total{code="a"}` for one code, `{code=~"a|b"}` for several.
    ProblemCodes(&'static [&'static str]),
    /// `ratahq_http_problems_total{code=~".*<suffix>"}`; PromQL label regexes are fully anchored.
    ProblemCodeSuffix(&'static str),
    /// `ratahq_http_requests_total{status=~"5.."}`.
    ServerErrorStatus,
    /// `ratahq_evidence_intake_total{outcome="refused"}`.
    EvidenceIntakeRefused,
    /// `ratahq_evidence_cut_cache_total{outcome="miss"}`.
    EvidenceCutCacheMiss,
    /// `ratahq_trust_opinion_total{outcome="abstained"}`.
    TrustOpinionAbstained,
    /// `ratahq_store_ssi_retries_total`.
    StoreSsiRetries,
    /// `ratahq_subject_rate_limited_total`.
    SubjectRateLimited,
}

impl CounterSelector {
    /// Sum of the selected series; an absent series contributes 0.
    fn total(self, metrics: &ProcessMetrics) -> u64 {
        match self {
            Self::ProblemCodes(codes) => metrics
                .problems
                .iter()
                .filter(|problem| codes.contains(&problem.code.as_str()))
                .fold(0, |sum, problem| sum.saturating_add(problem.count)),
            Self::ProblemCodeSuffix(suffix) => metrics
                .problems
                .iter()
                .filter(|problem| problem.code.ends_with(suffix))
                .fold(0, |sum, problem| sum.saturating_add(problem.count)),
            Self::ServerErrorStatus => metrics
                .requests
                .iter()
                .filter(|request| (500..=599).contains(&request.status))
                .fold(0, |sum, request| sum.saturating_add(request.count)),
            Self::EvidenceIntakeRefused => metrics.evidence_intake_refused,
            Self::EvidenceCutCacheMiss => metrics.evidence_cut_cache_miss,
            Self::TrustOpinionAbstained => metrics.trust_opinion_abstained,
            Self::StoreSsiRetries => metrics.store_ssi_retries,
            Self::SubjectRateLimited => metrics.subject_rate_limited,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Eval {
    TargetDown,
    Gauge(&'static str),
    ClockStepped,
    ClockDrifting,
    /// `ratahq_provider_key_routes{state="failing"} > 0`
    ProviderKeysFailing,
    /// `ratahq_provider_key_routes{state="expired"} > 0`
    ProviderKeysExpired,
    /// `ratahq_access_remaining_seconds > above <= limit`, for any role
    AccessRemaining {
        above: Option<u32>,
        limit: u32,
    },
    /// `absent(ratahq_access_remaining_seconds{role="operator"})`
    OperatorAccessUnknown,
    EdgeNotReady,
    /// `increase(<selector>[window]) > 0`
    Increase {
        selector: CounterSelector,
        window: Duration,
    },
    /// `sum(rate(<selector>[window])) > per_second`, as window delta / full window seconds.
    Rate {
        selector: CounterSelector,
        window: Duration,
        per_second: f64,
    },
    /// `histogram_quantile(quantile, sum by (le, route)
    /// (rate(ratahq_http_request_duration_seconds_bucket[window]))) > SLOW_REQUEST_SECONDS`
    SlowRequests {
        window: Duration,
        quantile: f64,
    },
}

#[derive(Debug)]
pub struct Rule {
    pub id: &'static str,
    pub severity: &'static str,
    pub summary: &'static str,
    pub runbook: Option<&'static str>,
    /// `for:` in `alerts.yaml`: how long the condition must hold before the rule fires.
    pub for_duration: Duration,
    eval: Eval,
}

const RUNBOOK_STEADY: &str = "operations/production-consumer-v1.md#steady-state-operation";
const RUNBOOK_DATABASE: &str =
    "operations/production-consumer-v1.md#database-preparation-and-least-privilege";
const RUNBOOK_INCIDENT: &str =
    "operations/production-consumer-v1.md#conflict-poison-and-incident-response";
const RUNBOOK_ACCESS: &str = "operations/production-consumer-v1.md#when-access-is-about-to-end";
const RUNBOOK_ROTATION: &str = "operations/production-consumer-v1.md#rotation-and-revocation";
const RUNBOOK_PROVIDER_KEYS: &str = "operations/production-consumer-v1.md#sign-in-provider-keys";

/// Mirror of `deploy/observability/alerts.yaml` plus the shell-only edge rule.
pub static RULES: &[Rule] = &[
    Rule {
        id: "RataHQTargetDown",
        severity: "page",
        summary: "RataHQ process is not scrapeable",
        runbook: Some(RUNBOOK_STEADY),
        for_duration: Duration::from_secs(60),
        eval: Eval::TargetDown,
    },
    Rule {
        id: "RataHQNotAccepting",
        severity: "page",
        summary: "RataHQ has withdrawn from readiness",
        runbook: Some(RUNBOOK_STEADY),
        for_duration: Duration::from_secs(120),
        eval: Eval::Gauge("accepting"),
    },
    Rule {
        id: "RataHQDatabaseUnhealthy",
        severity: "page",
        summary: "RataHQ cannot verify its PostgreSQL runtime posture",
        runbook: Some(RUNBOOK_DATABASE),
        for_duration: Duration::from_secs(60),
        eval: Eval::Gauge("database"),
    },
    Rule {
        id: "RataHQServicePoisoned",
        severity: "page",
        summary: "RataHQ owning service is poisoned; the process is exiting for supervisor restart",
        runbook: Some(RUNBOOK_INCIDENT),
        for_duration: Duration::ZERO,
        eval: Eval::Gauge("service"),
    },
    Rule {
        id: "RataHQClockStepped",
        severity: "page",
        summary: "Host wall clock stepped beyond tolerance",
        runbook: Some(RUNBOOK_STEADY),
        for_duration: Duration::ZERO,
        eval: Eval::ClockStepped,
    },
    Rule {
        id: "RataHQClockDrifting",
        severity: "warn",
        summary: "Wall clock is drifting against the monotonic clock",
        runbook: None,
        for_duration: Duration::from_secs(300),
        eval: Eval::ClockDrifting,
    },
    Rule {
        id: "RataHQAccessEnding",
        severity: "warn",
        summary: "Operator or adjudicator access ends within 60 days",
        runbook: Some(RUNBOOK_ACCESS),
        for_duration: Duration::ZERO,
        eval: Eval::AccessRemaining {
            above: Some(1_209_600),
            limit: 5_184_000,
        },
    },
    Rule {
        id: "RataHQAccessEndingSoon",
        severity: "page",
        summary: "Operator or adjudicator access ends within 14 days",
        runbook: Some(RUNBOOK_ACCESS),
        for_duration: Duration::ZERO,
        eval: Eval::AccessRemaining {
            above: Some(0),
            limit: 1_209_600,
        },
    },
    Rule {
        id: "RataHQAccessEnded",
        severity: "page",
        summary: "Operator or adjudicator access has ended",
        runbook: Some(RUNBOOK_ACCESS),
        for_duration: Duration::ZERO,
        eval: Eval::AccessRemaining {
            above: None,
            limit: 0,
        },
    },
    Rule {
        id: "RataHQOperatorAccessUnknown",
        severity: "page",
        summary: "The end of the operator's access is not reported",
        runbook: Some(RUNBOOK_ACCESS),
        for_duration: Duration::from_secs(600),
        eval: Eval::OperatorAccessUnknown,
    },
    Rule {
        id: "ShellEdgeNotReady",
        severity: "page",
        summary: "The shell cannot reach a ready public API edge",
        runbook: None,
        for_duration: Duration::ZERO,
        eval: Eval::EdgeNotReady,
    },
    Rule {
        id: "RataHQAuthenticationRefusalSurge",
        severity: "warn",
        summary: "Sustained client authentication refusals",
        runbook: Some(RUNBOOK_ROTATION),
        for_duration: Duration::from_secs(600),
        eval: Eval::Rate {
            selector: CounterSelector::ProblemCodes(&["invalid-client", "invalid-token"]),
            window: WINDOW_5M,
            per_second: 1.0,
        },
    },
    Rule {
        id: "RataHQAuthorizationOrIsolationRefusals",
        severity: "warn",
        summary: "Sustained authorization, revoked-authority or cross-tenant read refusals",
        runbook: Some(RUNBOOK_INCIDENT),
        for_duration: Duration::from_secs(600),
        eval: Eval::Rate {
            selector: CounterSelector::ProblemCodes(&[
                "access-denied",
                "access_token_scope_insufficient",
                "workload_authority_revoked",
                "operation-not-found",
            ]),
            window: WINDOW_5M,
            per_second: 0.2,
        },
    },
    Rule {
        id: "RataHQStaleAuthorityRefusals",
        severity: "warn",
        summary: "Sustained stale-authority refusals; a caller is retrying with outdated epochs",
        runbook: Some(RUNBOOK_ROTATION),
        for_duration: Duration::from_secs(600),
        eval: Eval::Rate {
            selector: CounterSelector::ProblemCodes(&[
                "workload_authority_stale",
                "client-lifecycle-stale",
                "idempotency-window-stale",
            ]),
            window: WINDOW_5M,
            per_second: 0.1,
        },
    },
    Rule {
        id: "RataHQIdempotencyConflicts",
        severity: "warn",
        summary: "A caller reused an idempotency key with a different request",
        runbook: Some(RUNBOOK_INCIDENT),
        for_duration: Duration::ZERO,
        eval: Eval::Increase {
            selector: CounterSelector::ProblemCodes(&["idempotency-conflict"]),
            window: WINDOW_15M,
        },
    },
    Rule {
        id: "RataHQCapacityExhausted",
        severity: "page",
        summary: "Retention-bounded capacity is exhausted",
        runbook: None,
        for_duration: Duration::ZERO,
        eval: Eval::Increase {
            selector: CounterSelector::ProblemCodeSuffix("-capacity-exhausted"),
            window: WINDOW_5M,
        },
    },
    Rule {
        id: "RataHQRequestSizeRefusals",
        severity: "warn",
        summary: "Sustained oversized-request refusals",
        runbook: None,
        for_duration: Duration::from_secs(600),
        eval: Eval::Rate {
            selector: CounterSelector::ProblemCodes(&["payload-too-large"]),
            window: WINDOW_5M,
            per_second: 0.5,
        },
    },
    Rule {
        id: "RataHQDependencyUnavailable",
        severity: "page",
        summary: "Consumer requests are failing on a backend dependency",
        runbook: None,
        for_duration: Duration::from_secs(120),
        // `sum(rate(...)) > 0`: over the fixed window this is any increase.
        eval: Eval::Rate {
            selector: CounterSelector::ProblemCodes(&["dependency-unavailable"]),
            window: WINDOW_5M,
            per_second: 0.0,
        },
    },
    Rule {
        id: "RataHQServerErrors",
        severity: "page",
        summary: "RataHQ is returning 5xx responses",
        runbook: None,
        for_duration: Duration::from_secs(300),
        eval: Eval::Rate {
            selector: CounterSelector::ServerErrorStatus,
            window: WINDOW_5M,
            per_second: 0.0,
        },
    },
    Rule {
        id: "RataHQSlowRequests",
        severity: "warn",
        summary: "p99 latency above one second on a route",
        runbook: None,
        for_duration: Duration::from_secs(600),
        eval: Eval::SlowRequests {
            window: WINDOW_5M,
            quantile: 0.99,
        },
    },
    Rule {
        id: "RataHQEvidenceIntakeRefusalSurge",
        severity: "warn",
        summary: "Sustained evidence intake refusals",
        runbook: None,
        for_duration: Duration::from_secs(600),
        eval: Eval::Rate {
            selector: CounterSelector::EvidenceIntakeRefused,
            window: WINDOW_5M,
            per_second: 0.5,
        },
    },
    Rule {
        id: "RataHQEvidenceCutCacheMissSurge",
        severity: "warn",
        summary: "Sustained evidence cut cache misses",
        runbook: None,
        for_duration: Duration::from_secs(600),
        eval: Eval::Rate {
            selector: CounterSelector::EvidenceCutCacheMiss,
            window: WINDOW_5M,
            per_second: 5.0,
        },
    },
    Rule {
        id: "RataHQTrustOpinionAbstentionSurge",
        severity: "warn",
        summary: "Sustained trust opinion abstentions",
        runbook: None,
        for_duration: Duration::from_secs(600),
        eval: Eval::Rate {
            selector: CounterSelector::TrustOpinionAbstained,
            window: WINDOW_5M,
            per_second: 1.0,
        },
    },
    Rule {
        id: "RataHQStoreSsiRetrySurge",
        severity: "warn",
        summary: "Sustained PostgreSQL 40001 serialization retries",
        runbook: None,
        for_duration: Duration::from_secs(300),
        eval: Eval::Rate {
            selector: CounterSelector::StoreSsiRetries,
            window: WINDOW_5M,
            per_second: 0.5,
        },
    },
    Rule {
        id: "RataHQSubjectRateLimitedSurge",
        severity: "warn",
        summary: "Sustained subject rate-limit rejections",
        runbook: None,
        for_duration: Duration::from_secs(300),
        eval: Eval::Rate {
            selector: CounterSelector::SubjectRateLimited,
            window: WINDOW_5M,
            per_second: 1.0,
        },
    },
    Rule {
        id: "RataHQSignInProviderKeyRefreshFailing",
        severity: "warn",
        summary: "Sign-in provider keys cannot be refreshed",
        runbook: Some(RUNBOOK_PROVIDER_KEYS),
        for_duration: Duration::from_secs(900),
        eval: Eval::ProviderKeysFailing,
    },
    Rule {
        id: "RataHQSignInProviderKeysExpired",
        severity: "page",
        summary: "Sign-in is refused: a provider's keys reached their time limit",
        runbook: Some(RUNBOOK_PROVIDER_KEYS),
        for_duration: Duration::from_secs(60),
        eval: Eval::ProviderKeysExpired,
    },
];

fn firing(condition: bool) -> &'static str {
    if condition { "firing" } else { "ok" }
}

/// Stateless evaluation of one observation, without `for:` gating. `RataHQClockStepped` here only
/// reports whether any step has been counted since the process started, and the windowed rules
/// (`increase`/`rate`/`histogram_quantile`) are `unknown` because this path has no history;
/// `finish_sample` replaces both with history-based states before anything reaches a caller.
pub fn evaluate_alerts(
    probes: &[ProbeView],
    process: &Result<ProcessMetrics, ProcessError>,
) -> Vec<(&'static Rule, &'static str)> {
    let metrics = process.as_ref().ok();
    RULES
        .iter()
        .map(|rule| {
            let state = match rule.eval {
                Eval::TargetDown => firing(metrics.is_none()),
                Eval::Gauge(component) => metrics
                    .and_then(|m| m.component(component))
                    .map_or("unknown", |healthy| firing(!healthy)),
                Eval::ClockStepped => match metrics {
                    Some(m)
                        if m.clock_steps_backward.is_some() || m.clock_steps_forward.is_some() =>
                    {
                        firing(
                            m.clock_steps_backward.unwrap_or(0)
                                + m.clock_steps_forward.unwrap_or(0)
                                > 0,
                        )
                    }
                    _ => "unknown",
                },
                Eval::ClockDrifting => metrics
                    .and_then(|m| m.clock_drift_seconds)
                    .map_or("unknown", |drift| firing(drift.abs() > CLOCK_DRIFT_SECONDS)),
                Eval::ProviderKeysFailing => metrics
                    .and_then(|m| m.provider_key_routes_failing)
                    .map_or("unknown", |routes| firing(routes > 0)),
                Eval::ProviderKeysExpired => metrics
                    .and_then(|m| m.provider_key_routes_expired)
                    .map_or("unknown", |routes| firing(routes > 0)),
                Eval::AccessRemaining { above, limit } => metrics
                    .map(|m| &m.access_remaining_seconds)
                    .filter(|roles| !roles.is_empty())
                    .map_or("unknown", |roles| {
                        firing(roles.iter().any(|left| {
                            *left <= f64::from(limit)
                                && above.is_none_or(|above| *left > f64::from(above))
                        }))
                    }),
                // Like `absent()`, a failed scrape counts as missing.
                Eval::OperatorAccessUnknown => {
                    firing(!metrics.is_some_and(|m| m.operator_access_known))
                }
                Eval::EdgeNotReady => firing(
                    probes
                        .iter()
                        .find(|probe| probe.target == "edge")
                        .is_none_or(|probe| probe.state != "ready"),
                ),
                Eval::Increase { .. } | Eval::Rate { .. } | Eval::SlowRequests { .. } => "unknown",
            };
            (rule, state)
        })
        .collect()
}

/// Firing page, firing warn, pending, unknown, ok; stable within each group.
fn order_alerts(mut alerts: Vec<AlertView>) -> Vec<AlertView> {
    alerts.sort_by_key(|alert| match (alert.state, alert.severity) {
        ("firing", "page") => 0,
        ("firing", _) => 1,
        ("pending", _) => 2,
        ("unknown", _) => 3,
        ("ok", _) => 4,
        _ => 5,
    });
    alerts
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    const REALISTIC: &str = r#"# HELP ratahq_build_info Build identity of the running process.
# TYPE ratahq_build_info gauge
ratahq_build_info{version="0.1.1"} 1
# TYPE ratahq_process_start_time_seconds gauge
ratahq_process_start_time_seconds 1790000000.25
ratahq_readiness{component="accepting"} 1
ratahq_readiness{component="database"} 0
ratahq_readiness{component="service"} 1
ratahq_readiness{component="clock"} 1
ratahq_clock_drift_seconds -0.012
ratahq_clock_steps_total{direction="backward"} 0
ratahq_clock_steps_total{direction="forward"} 2
ratahq_provider_key_routes{state="failing"} 1
ratahq_provider_key_routes{state="expired"} 0
ratahq_http_requests_total{route="/api/v1/token",method="POST",status="200"} 3
ratahq_http_requests_total{route="/api/v1/contribution/typed-claims",method="POST",status="200"} 40
ratahq_http_problems_total{code="invalid-client"} 1
ratahq_http_problems_total{code="claim-conflict"} 5
ratahq_http_request_duration_seconds_bucket{route="/r",le="0.005"} 0
ratahq_http_request_duration_seconds_bucket{route="/r",le="0.01"} 50
ratahq_http_request_duration_seconds_bucket{route="/r",le="0.1"} 96
ratahq_http_request_duration_seconds_bucket{route="/r",le="+Inf"} 100
ratahq_http_request_duration_seconds_sum{route="/r"} 2.5
ratahq_http_request_duration_seconds_count{route="/r"} 100
ratahq_http_request_duration_seconds_bucket{route="/slow",le="0.1"} 1
ratahq_http_request_duration_seconds_bucket{route="/slow",le="+Inf"} 10
ratahq_http_request_duration_seconds_sum{route="/slow"} 40
ratahq_http_request_duration_seconds_count{route="/slow"} 10
"#;

    #[test]
    fn parser_handles_escaped_labels_and_ignores_garbage() {
        let text = "# comment\n\
            \n\
            garbage line without value\n\
            {nolabelname=\"x\"} 1\n\
            9bad 1\n\
            m_unterminated{a=\"x} 1\n\
            m_nospace{a=\"x\"}1\n\
            m_badvalue 12abc\n\
            m_trailing 1 2 3\n\
            m_escaped{route=\"/a\\\"b\\\\c\\nd\",other=\"z\"} 4 1700000000000\n\
            m_plain 2.5\n\
            m_inf{le=\"+Inf\"} +Inf\n";
        let samples = parse_prometheus(text);
        let names: Vec<_> = samples.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["m_escaped", "m_plain", "m_inf"]);
        assert_eq!(samples[0].label("route"), Some("/a\"b\\c\nd"));
        assert_eq!(samples[0].label("other"), Some("z"));
        assert!((samples[0].value - 4.0).abs() < f64::EPSILON);
        assert!((samples[1].value - 2.5).abs() < f64::EPSILON);
        assert_eq!(samples[2].value, f64::INFINITY);
    }

    #[test]
    fn parser_bounds_label_count_and_length() {
        let long = format!("m{{a=\"{}\"}} 1", "x".repeat(MAX_LABEL_CHARS + 1));
        assert!(parse_prometheus(&long).is_empty());
        let many: Vec<String> = (0..=MAX_LABELS).map(|i| format!("l{i}=\"v\"")).collect();
        assert!(parse_prometheus(&format!("m{{{}}} 1", many.join(","))).is_empty());
    }

    #[test]
    fn realistic_exposition_reduces_to_process_view() {
        let metrics = process_metrics(&parse_prometheus(REALISTIC)).unwrap();
        assert_eq!(metrics.version.as_deref(), Some("0.1.1"));
        assert_eq!(metrics.started_at_unix_seconds, Some(1_790_000_000.25));
        assert_eq!(metrics.component("database"), Some(false));
        assert_eq!(metrics.component("accepting"), Some(true));
        assert_eq!(metrics.clock_steps_forward, Some(2));
        assert_eq!(metrics.clock_steps_backward, Some(0));
        assert_eq!(metrics.requests[0].count, 40);
        assert_eq!(metrics.problems[0].code, "claim-conflict");
        let r = metrics.latency.iter().find(|l| l.route == "/r").unwrap();
        assert_eq!(r.count, 100);
        assert_eq!(r.p95_upper_bound_seconds, Some(0.1));
        assert_eq!(r.mean_seconds, Some(0.025));
        let slow = metrics.latency.iter().find(|l| l.route == "/slow").unwrap();
        assert_eq!(
            slow.p95_upper_bound_seconds, None,
            "only +Inf satisfies p95"
        );
        assert_eq!(slow.mean_seconds, Some(4.0));
    }

    #[test]
    fn unknown_text_is_unparseable() {
        assert!(process_metrics(&parse_prometheus("other_metric 1\n")).is_none());
        assert!(process_metrics(&parse_prometheus("<html>nope</html>")).is_none());
    }

    #[test]
    fn access_alerts_follow_each_roles_time_left() {
        let states = |text: &str| -> Vec<&'static str> {
            let metrics = process_metrics(&parse_prometheus(&format!("{REALISTIC}{text}")));
            let states: HashMap<_, _> = evaluate_alerts(&[], &Ok(metrics.unwrap()))
                .into_iter()
                .map(|(rule, state)| (rule.id, state))
                .collect();
            [
                "RataHQAccessEnding",
                "RataHQAccessEndingSoon",
                "RataHQAccessEnded",
                "RataHQOperatorAccessUnknown",
            ]
            .map(|id| states[id])
            .to_vec()
        };
        let operator = |days: i64| {
            format!(
                "ratahq_access_remaining_seconds{{role=\"operator\"}} {}\n",
                days * 86_400
            )
        };
        assert_eq!(states(&operator(61)), ["ok", "ok", "ok", "ok"]);
        assert_eq!(states(&operator(60)), ["firing", "ok", "ok", "ok"]);
        assert_eq!(states(&operator(14)), ["ok", "firing", "ok", "ok"]);
        assert_eq!(states(&operator(0)), ["ok", "ok", "firing", "ok"]);
        assert_eq!(states(""), ["unknown", "unknown", "unknown", "firing"]);
        let adjudicator = "ratahq_access_remaining_seconds{role=\"adjudicator\"} 5\n";
        assert_eq!(
            states(&format!("{}{adjudicator}", operator(40))),
            ["firing", "firing", "ok", "ok"]
        );
    }

    #[test]
    fn alert_states_follow_inputs() {
        let ready = vec![ProbeView {
            target: "edge",
            state: "ready",
            http_status: Some(200),
            latency_ms: Some(1),
        }];
        let metrics = process_metrics(&parse_prometheus(REALISTIC)).unwrap();
        let states: HashMap<_, _> = evaluate_alerts(&ready, &Ok(metrics))
            .into_iter()
            .map(|(rule, state)| (rule.id, state))
            .collect();
        assert_eq!(states["RataHQTargetDown"], "ok");
        assert_eq!(states["RataHQDatabaseUnhealthy"], "firing");
        assert_eq!(states["RataHQNotAccepting"], "ok");
        assert_eq!(states["RataHQClockStepped"], "firing");
        assert_eq!(states["RataHQClockDrifting"], "ok");
        assert_eq!(states["RataHQSignInProviderKeyRefreshFailing"], "firing");
        assert_eq!(states["RataHQSignInProviderKeysExpired"], "ok");
        assert_eq!(states["ShellEdgeNotReady"], "ok");
        assert_eq!(
            states["RataHQServerErrors"], "unknown",
            "no window history here"
        );

        let down: HashMap<_, _> = evaluate_alerts(
            &[],
            &Err(ProcessError {
                code: "unreachable",
                http_status: None,
            }),
        )
        .into_iter()
        .map(|(rule, state)| (rule.id, state))
        .collect();
        assert_eq!(down["RataHQTargetDown"], "firing");
        assert_eq!(down["RataHQDatabaseUnhealthy"], "unknown");
        assert_eq!(down["RataHQClockStepped"], "unknown");
        assert_eq!(down["RataHQClockDrifting"], "unknown");
        assert_eq!(down["RataHQSignInProviderKeyRefreshFailing"], "unknown");
        assert_eq!(down["ShellEdgeNotReady"], "firing");
    }

    /// One `- alert:` block of `alerts.yaml`.
    struct YamlRule<'a> {
        id: &'a str,
        expr: String,
        severity: &'a str,
        runbook: Option<&'a str>,
        for_duration: Duration,
    }

    fn normalize_expr(expr: &str) -> String {
        expr.split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn parse_for(id: &str, value: &str) -> Duration {
        let (number, unit) = value.split_at(value.len().saturating_sub(1));
        let number: u64 = number
            .parse()
            .unwrap_or_else(|_| panic!("{id}: unsupported for: {value:?}"));
        match unit {
            "s" => Duration::from_secs(number),
            "m" => Duration::from_secs(number * 60),
            "h" => Duration::from_secs(number * 3600),
            _ => panic!("{id}: unsupported for: {value:?}"),
        }
    }

    fn parse_alerts_yaml(yaml: &str) -> Vec<YamlRule<'_>> {
        let mut blocks: Vec<(&str, Vec<&str>)> = Vec::new();
        for line in yaml.lines() {
            if let Some(id) = line.trim().strip_prefix("- alert:") {
                blocks.push((id.trim(), Vec::new()));
            } else if let Some((_, body)) = blocks.last_mut() {
                body.push(line);
            }
        }
        let indent = |line: &str| line.len() - line.trim_start().len();
        blocks
            .into_iter()
            .map(|(id, body)| {
                let (mut expr, mut severity, mut runbook, mut for_duration) =
                    (None, None, None, None);
                let mut index = 0;
                while index < body.len() {
                    let line = body[index];
                    let trimmed = line.trim();
                    index += 1;
                    if trimmed.starts_with('#') {
                        continue;
                    }
                    if let Some(value) = trimmed.strip_prefix("expr:") {
                        let value = value.trim();
                        if matches!(value, "|" | "|-" | ">") {
                            let mut parts = Vec::new();
                            while index < body.len()
                                && !body[index].trim().is_empty()
                                && indent(body[index]) > indent(line)
                            {
                                parts.push(body[index].trim());
                                index += 1;
                            }
                            expr = Some(normalize_expr(&parts.join(" ")));
                        } else {
                            expr = Some(normalize_expr(value));
                        }
                    } else if let Some(value) = trimmed.strip_prefix("severity:") {
                        severity = Some(value.trim());
                    } else if let Some(value) = trimmed.strip_prefix("runbook:") {
                        runbook = Some(value.trim());
                    } else if let Some(value) = trimmed.strip_prefix("for:") {
                        for_duration = Some(parse_for(id, value.trim()));
                    }
                }
                YamlRule {
                    id,
                    expr: expr.unwrap_or_else(|| panic!("{id}: no expr")),
                    severity: severity.unwrap_or_else(|| panic!("{id}: no severity")),
                    runbook,
                    for_duration: for_duration.unwrap_or_else(|| panic!("{id}: no for")),
                }
            })
            .collect()
    }

    fn promql_window(window: Duration) -> String {
        let secs = window.as_secs();
        assert_eq!(secs % 60, 0, "window {window:?} is not whole minutes");
        format!("{}m", secs / 60)
    }

    fn promql_selector(selector: CounterSelector) -> String {
        match selector {
            CounterSelector::ProblemCodes([code]) => {
                format!("ratahq_http_problems_total{{code=\"{code}\"}}")
            }
            CounterSelector::ProblemCodes(codes) => format!(
                "ratahq_http_problems_total{{code=~\"{}\"}}",
                codes.join("|")
            ),
            CounterSelector::ProblemCodeSuffix(suffix) => {
                format!("ratahq_http_problems_total{{code=~\".*{suffix}\"}}")
            }
            CounterSelector::ServerErrorStatus => {
                "ratahq_http_requests_total{status=~\"5..\"}".to_owned()
            }
            CounterSelector::EvidenceIntakeRefused => {
                "ratahq_evidence_intake_total{outcome=\"refused\"}".to_owned()
            }
            CounterSelector::EvidenceCutCacheMiss => {
                "ratahq_evidence_cut_cache_total{outcome=\"miss\"}".to_owned()
            }
            CounterSelector::TrustOpinionAbstained => {
                "ratahq_trust_opinion_total{outcome=\"abstained\"}".to_owned()
            }
            CounterSelector::StoreSsiRetries => "ratahq_store_ssi_retries_total".to_owned(),
            CounterSelector::SubjectRateLimited => "ratahq_subject_rate_limited_total".to_owned(),
        }
    }

    /// The PromQL a rule's evaluator implements, rendered from the evaluator's own constants.
    fn promql(eval: Eval) -> Option<String> {
        Some(match eval {
            Eval::TargetDown => "up{job=\"ratahq\"} == 0".to_owned(),
            Eval::Gauge(component) => format!("ratahq_readiness{{component=\"{component}\"}} == 0"),
            Eval::ClockStepped => format!(
                "increase(ratahq_clock_steps_total[{}]) > 0",
                promql_window(CLOCK_STEP_WINDOW)
            ),
            Eval::ClockDrifting => {
                format!("abs(ratahq_clock_drift_seconds) > {CLOCK_DRIFT_SECONDS}")
            }
            Eval::ProviderKeysFailing => {
                "ratahq_provider_key_routes{state=\"failing\"} > 0".to_owned()
            }
            Eval::ProviderKeysExpired => {
                "ratahq_provider_key_routes{state=\"expired\"} > 0".to_owned()
            }
            Eval::Increase { selector, window } => format!(
                "increase({}[{}]) > 0",
                promql_selector(selector),
                promql_window(window)
            ),
            Eval::Rate {
                selector,
                window,
                per_second,
            } => format!(
                "sum(rate({}[{}])) > {per_second}",
                promql_selector(selector),
                promql_window(window)
            ),
            Eval::SlowRequests { window, quantile } => format!(
                "histogram_quantile({quantile}, sum by (le, route) \
                 (rate(ratahq_http_request_duration_seconds_bucket[{}]))) > {SLOW_REQUEST_SECONDS}",
                promql_window(window)
            ),
            Eval::AccessRemaining { above, limit } => {
                let above = above.map_or(String::new(), |above| format!(" > {above}"));
                format!("ratahq_access_remaining_seconds{above} <= {limit}")
            }
            Eval::OperatorAccessUnknown => {
                "absent(ratahq_access_remaining_seconds{role=\"operator\"})".to_owned()
            }
            Eval::EdgeNotReady => return None,
        })
    }

    /// Every difference between `alerts.yaml` and `RULES`, one `"<alert id>: ..."` message each.
    fn alerts_yaml_mismatches(yaml: &str) -> Vec<String> {
        let parsed = parse_alerts_yaml(yaml);
        assert!(!parsed.is_empty(), "no alerts parsed");
        let mut mismatches = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for rule in &parsed {
            if !seen.insert(rule.id) {
                mismatches.push(format!("{}: duplicate alert id", rule.id));
            }
        }
        for rule in RULES.iter().filter(|rule| !rule.id.starts_with("Shell")) {
            if !seen.contains(rule.id) {
                mismatches.push(format!("{}: in RULES but not alerts.yaml", rule.id));
            }
        }
        for yaml_rule in &parsed {
            let id = yaml_rule.id;
            let Some(rule) = RULES.iter().find(|rule| rule.id == id) else {
                mismatches.push(format!("{id}: in alerts.yaml but not RULES"));
                continue;
            };
            if rule.severity != yaml_rule.severity {
                mismatches.push(format!(
                    "{id}: severity {} != {}",
                    rule.severity, yaml_rule.severity
                ));
            }
            if rule.runbook != yaml_rule.runbook {
                mismatches.push(format!(
                    "{id}: runbook {:?} != {:?}",
                    rule.runbook, yaml_rule.runbook
                ));
            }
            if rule.for_duration != yaml_rule.for_duration {
                mismatches.push(format!(
                    "{id}: for {:?} != {:?}",
                    rule.for_duration, yaml_rule.for_duration
                ));
            }
            match promql(rule.eval) {
                Some(expr) if expr != yaml_rule.expr => {
                    mismatches.push(format!("{id}: expr {expr:?} != {:?}", yaml_rule.expr));
                }
                Some(_) => {}
                None => mismatches.push(format!(
                    "{id}: no shell evaluator for YAML expression {:?}",
                    yaml_rule.expr
                )),
            }
        }
        mismatches
    }

    fn alerts_yaml() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../deploy/observability/alerts.yaml");
        std::fs::read_to_string(path).unwrap()
    }

    #[test]
    fn alert_rule_table_covers_alerts_yaml() {
        let mismatches = alerts_yaml_mismatches(&alerts_yaml());
        assert!(mismatches.is_empty(), "{mismatches:#?}");
    }

    #[test]
    fn alerts_yaml_drift_is_detected() {
        let yaml = alerts_yaml();
        let capacity = yaml.find("- alert: RataHQCapacityExhausted").unwrap();
        let (head, tail) = yaml.split_at(capacity);
        let variants = [
            (
                yaml.replacen(
                    r#"sum(rate(ratahq_http_requests_total{status=~"5.."}[5m])) > 0"#,
                    r#"sum(rate(ratahq_http_requests_total{status=~"5.."}[5m])) > 1"#,
                    1,
                ),
                "RataHQServerErrors",
            ),
            (
                yaml.replacen(
                    r#"increase(ratahq_http_problems_total{code="idempotency-conflict"}[15m])"#,
                    r#"increase(ratahq_http_problems_total{code="idempotency-conflict"}[5m])"#,
                    1,
                ),
                "RataHQIdempotencyConflicts",
            ),
            (
                format!(
                    "{head}{}",
                    tail.replacen("severity: page", "severity: warn", 1)
                ),
                "RataHQCapacityExhausted",
            ),
        ];
        for (variant, id) in variants {
            assert_ne!(variant, yaml, "{id}: the variant must change the file");
            let mismatches = alerts_yaml_mismatches(&variant);
            assert!(
                mismatches
                    .iter()
                    .any(|message| message.starts_with(&format!("{id}:"))),
                "{id}: {mismatches:#?}"
            );
        }
    }

    #[test]
    fn operation_extraction_and_outcomes() {
        let op = "a".repeat(64);
        let value = serde_json::json!({"result": {"operation_id": op, "state": "committed"}});
        assert_eq!(extract_operation_id(&value), Some(op));
        assert_eq!(extract_state(&value).as_deref(), Some("committed"));
        let bad = serde_json::json!({"result": {"operation_id": "NOT-HEX"}});
        assert_eq!(extract_operation_id(&bad), None);
        assert_eq!(extract_state(&bad), None);
        assert_eq!(management_outcome(200, None), "accepted");
        assert_eq!(
            management_outcome(422, Some("application-context-invalid")),
            "refused"
        );
        assert_eq!(
            management_outcome(502, Some("upstream-unavailable")),
            "unavailable"
        );
        assert_eq!(
            management_outcome(503, Some("dependency-unavailable")),
            "unavailable"
        );
    }

    #[test]
    fn activity_ring_is_bounded_and_filters_by_seq() {
        let console = Console::new();
        for index in 0..(ACTIVITY_CAPACITY as u64 + 5) {
            console.record(
                EventLevel::Info,
                EventBody::Readiness {
                    target: "edge".to_owned(),
                    from: index.to_string(),
                    to: "x".to_owned(),
                },
            );
        }
        let (all, latest) = console.activity_page(0, ACTIVITY_CAPACITY);
        assert_eq!(latest, ACTIVITY_CAPACITY as u64 + 5);
        assert_eq!(all.len(), ACTIVITY_CAPACITY);
        assert_eq!(all[0].seq, latest);
        assert_eq!(all.last().unwrap().seq, 6);
        let (after, _) = console.activity_page(latest - 3, 100);
        assert_eq!(
            after.iter().map(|e| e.seq).collect::<Vec<_>>(),
            [latest, latest - 1, latest - 2]
        );
        let json = serde_json::to_value(&after[0]).unwrap();
        assert_eq!(json["kind"], "readiness");
        assert_eq!(json["level"], "info");
        assert_eq!(json["target"], "edge");
    }

    fn steps(
        backward: u64,
        forward: u64,
        started_at: Option<f64>,
    ) -> Result<ProcessMetrics, ProcessError> {
        Ok(ProcessMetrics {
            started_at_unix_seconds: started_at,
            clock_steps_backward: Some(backward),
            clock_steps_forward: Some(forward),
            ..ProcessMetrics::default()
        })
    }

    const NOW_UNIX_MS: u64 = 1_800_000_000_000;
    const NOW_UNIX_S: f64 = 1_800_000_000.0;

    #[test]
    fn clock_stepped_fires_only_within_the_window_after_an_observed_increase() {
        let t0 = Instant::now();
        let at = |secs: u64| t0 + Duration::from_secs(secs);
        let ms = |secs: u64| NOW_UNIX_MS + secs * 1000;
        let old_start = Some(NOW_UNIX_S - 86_400.0);
        let mut track = None;
        assert_eq!(
            clock_stepped_state(&mut track, &steps(0, 0, old_start), at(0), ms(0)),
            "ok"
        );
        assert_eq!(
            clock_stepped_state(&mut track, &steps(0, 1, old_start), at(10), ms(10)),
            "firing"
        );
        assert_eq!(
            clock_stepped_state(&mut track, &steps(0, 1, old_start), at(609), ms(609)),
            "firing"
        );
        assert_eq!(
            clock_stepped_state(&mut track, &steps(0, 1, old_start), at(611), ms(611)),
            "ok",
            "a step older than the window no longer fires, although steps-since-start > 0"
        );
        assert_eq!(
            clock_stepped_state(&mut track, &steps(1, 1, old_start), at(700), ms(700)),
            "firing"
        );
        assert_eq!(
            clock_stepped_state(&mut track, &steps(1, 1, old_start), at(1_301), ms(1_301)),
            "ok"
        );
    }

    #[test]
    fn clock_stepped_first_observation_uses_process_start() {
        let t0 = Instant::now();
        let later = t0 + CLOCK_STEP_WINDOW + Duration::from_secs(1);
        let later_ms = NOW_UNIX_MS + CLOCK_STEP_WINDOW.as_millis() as u64 + 1000;

        // Started 60 s ago with steps: every counted step is inside the window.
        let recent = Some(NOW_UNIX_S - 60.0);
        let mut track = None;
        assert_eq!(
            clock_stepped_state(&mut track, &steps(0, 2, recent), t0, NOW_UNIX_MS),
            "firing"
        );
        assert_eq!(
            clock_stepped_state(&mut track, &steps(0, 2, recent), later, later_ms),
            "ok"
        );

        // Started an hour ago with steps: cannot place them, so unknown until a quiet window.
        let old = Some(NOW_UNIX_S - 3_600.0);
        let mut track = None;
        assert_eq!(
            clock_stepped_state(&mut track, &steps(3, 0, old), t0, NOW_UNIX_MS),
            "unknown"
        );
        assert_eq!(
            clock_stepped_state(
                &mut track,
                &steps(3, 0, old),
                t0 + Duration::from_secs(300),
                NOW_UNIX_MS + 300_000
            ),
            "unknown"
        );
        assert_eq!(
            clock_stepped_state(&mut track, &steps(3, 0, old), later, later_ms),
            "ok"
        );

        // Missing start time is treated like an old process.
        let mut track = None;
        assert_eq!(
            clock_stepped_state(&mut track, &steps(1, 0, None), t0, NOW_UNIX_MS),
            "unknown"
        );

        // No step series, or no metrics at all: unknown and the track is untouched.
        let mut track = None;
        let no_series = Ok(ProcessMetrics::default());
        assert_eq!(
            clock_stepped_state(&mut track, &no_series, t0, NOW_UNIX_MS),
            "unknown"
        );
        let down = Err(ProcessError {
            code: "unreachable",
            http_status: None,
        });
        assert_eq!(
            clock_stepped_state(&mut track, &down, t0, NOW_UNIX_MS),
            "unknown"
        );
        assert!(track.is_none());
    }

    #[test]
    fn clock_stepped_treats_a_restart_as_a_new_process() {
        let t0 = Instant::now();
        let quiet = t0 + CLOCK_STEP_WINDOW + Duration::from_secs(1);
        let quiet_ms = NOW_UNIX_MS + CLOCK_STEP_WINDOW.as_millis() as u64 + 1000;
        let first = Some(NOW_UNIX_S - 86_400.0);
        let mut track = None;
        assert_eq!(
            clock_stepped_state(&mut track, &steps(0, 5, first), t0, NOW_UNIX_MS),
            "unknown"
        );
        assert_eq!(
            clock_stepped_state(&mut track, &steps(0, 5, first), quiet, quiet_ms),
            "ok"
        );
        // Restarted 30 s ago and already stepped once: a new start time, lower total.
        let second = Some(quiet_ms as f64 / 1000.0 - 30.0);
        assert_eq!(
            clock_stepped_state(&mut track, &steps(0, 1, second), quiet, quiet_ms),
            "firing"
        );
        // A counter reset under an unchanged start label is also a new incarnation.
        let mut track = None;
        assert_eq!(
            clock_stepped_state(&mut track, &steps(0, 0, first), t0, NOW_UNIX_MS),
            "ok"
        );
        assert_eq!(
            clock_stepped_state(&mut track, &steps(0, 4, first), t0, NOW_UNIX_MS),
            "firing"
        );
        assert_eq!(
            clock_stepped_state(&mut track, &steps(0, 0, first), quiet, quiet_ms),
            "ok",
            "reset to zero"
        );
    }

    #[test]
    fn sample_alert_list_uses_the_windowed_clock_state() {
        let mut state = SamplerState::default();
        let activity = Activity::default();
        let probes = vec![ProbeView {
            target: "edge",
            state: "ready",
            http_status: Some(200),
            latency_ms: Some(1),
        }];
        let clock_state = |sample: &Sample| {
            sample
                .alerts
                .iter()
                .find(|alert| alert.id == "RataHQClockStepped")
                .unwrap()
                .state
        };
        let t0 = Instant::now();
        // REALISTIC: started 1790000000.25, forward steps 2. Observed long after start.
        let metrics = process_metrics(&parse_prometheus(REALISTIC)).unwrap();
        let late_ms = 1_790_000_000_250 + 86_400_000;
        let first = finish_sample(
            &mut state,
            &activity,
            probes.clone(),
            Ok(metrics.clone()),
            t0,
            late_ms,
        );
        assert_eq!(clock_state(&first), "unknown");
        let later = t0 + CLOCK_STEP_WINDOW + Duration::from_secs(1);
        let second = finish_sample(
            &mut state,
            &activity,
            probes.clone(),
            Ok(metrics.clone()),
            later,
            late_ms + 601_000,
        );
        assert_eq!(
            clock_state(&second),
            "ok",
            "steps-since-start > 0 alone never fires forever"
        );
        let mut stepped = metrics;
        stepped.clock_steps_forward = Some(3);
        let third = finish_sample(
            &mut state,
            &activity,
            probes,
            Ok(stepped),
            later,
            late_ms + 601_000,
        );
        assert_eq!(clock_state(&third), "firing");
        let ring = lock(&activity.0);
        assert!(ring.events.iter().any(|event| matches!(
            event.body,
            EventBody::Alert {
                alert: "RataHQClockStepped",
                from: "ok",
                to: "firing"
            }
        )));
    }

    const WINDOWED: [&str; 9] = [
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
    const OLD_START: Option<f64> = Some(NOW_UNIX_S - 86_400.0);

    /// Drives `finish_sample` on a simulated clock: `secs` after `t0` and after `NOW_UNIX_MS`.
    struct Harness {
        state: SamplerState,
        activity: Activity,
        t0: Instant,
    }

    impl Harness {
        fn new() -> Self {
            Self {
                state: SamplerState::default(),
                activity: Activity::default(),
                t0: Instant::now(),
            }
        }

        fn sample(
            &mut self,
            secs: u64,
            process: Result<ProcessMetrics, ProcessError>,
        ) -> HashMap<&'static str, &'static str> {
            let probes = vec![ProbeView {
                target: "edge",
                state: "ready",
                http_status: Some(200),
                latency_ms: Some(1),
            }];
            let sample = finish_sample(
                &mut self.state,
                &self.activity,
                probes,
                process,
                self.t0 + Duration::from_secs(secs),
                NOW_UNIX_MS + secs * 1000,
            );
            sample
                .alerts
                .iter()
                .map(|alert| (alert.id, alert.state))
                .collect()
        }

        fn alert_states(
            &mut self,
            secs: u64,
            metrics: ProcessMetrics,
        ) -> HashMap<&'static str, &'static str> {
            self.sample(secs, Ok(metrics))
        }
    }

    /// Healthy gauges, the given problem counts, and `server_errors` 500 responses.
    fn counters(
        started: Option<f64>,
        problems: &[(&str, u64)],
        server_errors: u64,
    ) -> ProcessMetrics {
        ProcessMetrics {
            started_at_unix_seconds: started,
            components: ["accepting", "database", "service", "clock"]
                .into_iter()
                .map(|name| ComponentView {
                    name: name.to_owned(),
                    healthy: true,
                })
                .collect(),
            requests: vec![RequestCount {
                route: "/r".to_owned(),
                method: "POST".to_owned(),
                status: 500,
                count: server_errors,
            }],
            problems: problems
                .iter()
                .map(|(code, count)| ProblemCount {
                    code: (*code).to_owned(),
                    count: *count,
                })
                .collect(),
            ..ProcessMetrics::default()
        }
    }

    #[test]
    fn increase_rules_fire_on_an_observed_increase_and_clear_after_their_window() {
        let metrics = |n: u64| {
            counters(
                OLD_START,
                &[
                    ("idempotency-conflict", 3 + n),
                    ("access-token-capacity-exhausted", 2 + n),
                    ("dependency-unavailable", 4 + n),
                ],
                7 + n,
            )
        };
        let mut h = Harness::new();
        let first = h.alert_states(0, metrics(0));
        for id in [
            "RataHQIdempotencyConflicts",
            "RataHQCapacityExhausted",
            "RataHQDependencyUnavailable",
            "RataHQServerErrors",
        ] {
            assert_eq!(first[id], "ok", "{id}: counts before the first observation");
        }
        let mut server_errors = Vec::new();
        for secs in (15..=915).step_by(15) {
            let states = h.alert_states(secs, metrics(1));
            server_errors.push(states["RataHQServerErrors"]);
            match secs {
                15 => {
                    assert_eq!(states["RataHQIdempotencyConflicts"], "firing");
                    assert_eq!(states["RataHQCapacityExhausted"], "firing");
                    assert_eq!(states["RataHQDependencyUnavailable"], "pending");
                    assert_eq!(states["RataHQServerErrors"], "pending");
                }
                120 => assert_eq!(states["RataHQDependencyUnavailable"], "pending"),
                135 => {
                    assert_eq!(states["RataHQDependencyUnavailable"], "firing", "held 2m");
                    assert_eq!(states["RataHQServerErrors"], "pending");
                }
                300 => assert_eq!(states["RataHQCapacityExhausted"], "firing"),
                315 => {
                    assert_eq!(states["RataHQCapacityExhausted"], "ok");
                    assert_eq!(states["RataHQDependencyUnavailable"], "ok");
                    assert_eq!(states["RataHQServerErrors"], "ok");
                    assert_eq!(states["RataHQIdempotencyConflicts"], "firing", "15m window");
                }
                900 => assert_eq!(states["RataHQIdempotencyConflicts"], "firing"),
                915 => assert_eq!(states["RataHQIdempotencyConflicts"], "ok"),
                _ => {}
            }
        }
        assert!(
            !server_errors.contains(&"firing"),
            "one 5xx is shorter than RataHQServerErrors' for: 5m: {server_errors:?}"
        );

        let mut unselected = metrics(1);
        unselected.problems.push(ProblemCount {
            code: "unregistered".to_owned(),
            count: 1000,
        });
        unselected.requests.push(RequestCount {
            route: "/r".to_owned(),
            method: "GET".to_owned(),
            status: 404,
            count: 1000,
        });
        let states = h.alert_states(930, unselected);
        for id in WINDOWED {
            assert_eq!(states[id], "ok", "{id}: series outside its selector");
        }
    }

    const RATE_RULES: [&str; 4] = [
        "RataHQAuthenticationRefusalSurge",
        "RataHQAuthorizationOrIsolationRefusals",
        "RataHQStaleAuthorityRefusals",
        "RataHQRequestSizeRefusals",
    ];

    fn problem_metrics(counts: &BTreeMap<&str, u64>) -> ProcessMetrics {
        let problems: Vec<(&str, u64)> = counts.iter().map(|(code, n)| (*code, *n)).collect();
        counters(OLD_START, &problems, 0)
    }

    #[test]
    fn rate_rules_fire_only_above_their_five_minute_budget_and_after_ten_minutes() {
        let mut counts: BTreeMap<&'static str, u64> = BTreeMap::new();
        let add = |counts: &mut BTreeMap<&'static str, u64>, adds: &[(&'static str, u64)]| {
            for (code, n) in adds {
                *counts.entry(*code).or_insert(0) += n;
            }
        };
        let mut h = Harness::new();
        h.alert_states(0, problem_metrics(&counts));
        // Exactly each budget over 5m: 1/s, 0.2/s, 0.1/s, 0.5/s.
        add(
            &mut counts,
            &[
                ("invalid-client", 200),
                ("invalid-token", 100),
                ("access-denied", 60),
                ("workload_authority_stale", 30),
                ("payload-too-large", 150),
            ],
        );
        let states = h.alert_states(15, problem_metrics(&counts));
        for id in RATE_RULES {
            assert_eq!(states[id], "ok", "{id}: at the budget is not above it");
        }
        add(
            &mut counts,
            &[
                ("invalid-token", 1),
                ("operation-not-found", 1),
                ("workload_authority_stale", 1),
                ("payload-too-large", 1),
            ],
        );
        let states = h.alert_states(30, problem_metrics(&counts));
        for id in RATE_RULES {
            assert_eq!(states[id], "pending", "{id}: one over the budget");
        }
        // A spike that leaves the window before for: 10m elapses never fires.
        for secs in (45..=900).step_by(15) {
            let states = h.alert_states(secs, problem_metrics(&counts));
            let expected = if secs <= 300 { "pending" } else { "ok" };
            for id in RATE_RULES {
                assert_eq!(states[id], expected, "{id} at {secs}s");
            }
        }

        // Sustained above every budget: pending first, firing 10m later.
        let mut counts: BTreeMap<&'static str, u64> = BTreeMap::new();
        let mut h = Harness::new();
        h.alert_states(0, problem_metrics(&counts));
        let mut first_pending: HashMap<&str, u64> = HashMap::new();
        let mut first_firing: HashMap<&str, u64> = HashMap::new();
        for secs in (15..=1200).step_by(15) {
            add(
                &mut counts,
                &[
                    ("invalid-client", 16),
                    ("workload_authority_revoked", 4),
                    ("client-lifecycle-stale", 2),
                    ("payload-too-large", 8),
                ],
            );
            let states = h.alert_states(secs, problem_metrics(&counts));
            for id in RATE_RULES {
                match states[id] {
                    "ok" => assert!(!first_pending.contains_key(id), "{id} at {secs}s"),
                    "pending" => {
                        assert!(!first_firing.contains_key(id), "{id} at {secs}s");
                        first_pending.entry(id).or_insert(secs);
                    }
                    "firing" => {
                        assert!(first_pending.contains_key(id), "{id} skipped pending");
                        first_firing.entry(id).or_insert(secs);
                    }
                    other => panic!("{id} at {secs}s: {other}"),
                }
            }
        }
        for id in RATE_RULES {
            assert!(
                first_firing[id] >= first_pending[id] + 600,
                "{id}: pending {} firing {}",
                first_pending[id],
                first_firing[id]
            );
        }
        let states = h.alert_states(1200, problem_metrics(&counts));
        for id in RATE_RULES {
            assert_eq!(states[id], "firing", "{id}");
        }
    }

    /// Exposition text for healthy gauges and per-route duration histograms
    /// `(route, count, count within le="1")`; `None` omits the `le="1"` bucket.
    fn latency_metrics(started: f64, routes: &[(&str, u64, Option<u64>)]) -> ProcessMetrics {
        let mut text = format!("ratahq_process_start_time_seconds {started}\n");
        for component in ["accepting", "database", "service", "clock"] {
            text.push_str(&format!(
                "ratahq_readiness{{component=\"{component}\"}} 1\n"
            ));
        }
        for (route, count, within) in routes {
            let bucket = |le: &str, value: u64| {
                format!(
                    "ratahq_http_request_duration_seconds_bucket{{route=\"{route}\",le=\"{le}\"}} {value}\n"
                )
            };
            text.push_str(&bucket("0.5", within.unwrap_or(0)));
            if let Some(within) = within {
                text.push_str(&bucket("1", *within));
            }
            text.push_str(&bucket("+Inf", *count));
            text.push_str(&format!(
                "ratahq_http_request_duration_seconds_count{{route=\"{route}\"}} {count}\n"
            ));
        }
        process_metrics(&parse_prometheus(&text)).unwrap()
    }

    #[test]
    fn slow_requests_fire_when_more_than_one_percent_of_a_route_exceeds_one_second() {
        let old = NOW_UNIX_S - 86_400.0;
        let parsed = latency_metrics(old, &[("/slow", 100, Some(97))]);
        assert_eq!(parsed.latency[0].within_slow_threshold, Some(97));
        let json = serde_json::to_value(&parsed.latency[0]).unwrap();
        assert!(json.get("within_slow_threshold").is_none(), "{json}");

        let slow = |h: &mut Harness, secs: u64, count: u64, within: u64| {
            let metrics = latency_metrics(
                old,
                &[("/fast", 50, Some(50)), ("/slow", count, Some(within))],
            );
            h.alert_states(secs, metrics)["RataHQSlowRequests"]
        };
        let mut h = Harness::new();
        assert_eq!(slow(&mut h, 0, 100, 100), "ok");
        assert_eq!(slow(&mut h, 15, 200, 199), "ok", "exactly 99% within 1s");
        assert_eq!(
            slow(&mut h, 30, 300, 297),
            "pending",
            "197 of 200 within 1s"
        );
        let mut first_firing = None;
        for step in 1..=45 {
            let secs = 30 + step * 15;
            let state = slow(&mut h, secs, 300 + step * 100, 297 + step * 97);
            if state == "firing" {
                first_firing.get_or_insert(secs);
            } else {
                assert_eq!(state, "pending", "at {secs}s");
            }
        }
        assert_eq!(
            first_firing,
            Some(630),
            "10m after the first pending sample"
        );

        // No le="1" bucket: slow +Inf growth cannot be placed against the threshold, so the
        // rule cannot say "ok".
        let mut h = Harness::new();
        let without = |count| latency_metrics(old, &[("/unbucketed", count, None)]);
        assert_eq!(
            h.alert_states(0, without(10))["RataHQSlowRequests"],
            "unknown"
        );
        assert_eq!(
            h.alert_states(15, without(1000))["RataHQSlowRequests"],
            "unknown"
        );

        // Started within the window: its first observation's counts are all in the window.
        let mut h = Harness::new();
        let recent = latency_metrics(NOW_UNIX_S - 60.0, &[("/slow", 10, Some(5))]);
        assert_eq!(h.alert_states(0, recent)["RataHQSlowRequests"], "pending");
    }

    #[test]
    fn slow_requests_are_unknown_only_when_no_route_exports_the_threshold_bucket() {
        let old = NOW_UNIX_S - 86_400.0;
        let state = |h: &mut Harness, metrics: ProcessMetrics| h.alert_states(0, metrics)["RataHQSlowRequests"];
        assert_eq!(
            state(&mut Harness::new(), latency_metrics(old, &[])),
            "ok",
            "no traffic yet"
        );
        assert_eq!(
            state(
                &mut Harness::new(),
                latency_metrics(old, &[("/a", 5, None), ("/b", 7, None)])
            ),
            "unknown"
        );
        assert_eq!(
            state(
                &mut Harness::new(),
                latency_metrics(old, &[("/a", 5, None), ("/b", 7, Some(7))])
            ),
            "ok",
            "one route still exports the bucket"
        );
    }

    #[test]
    fn the_slow_threshold_is_an_exported_bucket_boundary() {
        assert!(
            ratahq_telemetry::metrics::DURATION_BUCKETS
                .iter()
                .any(|bound| bound.to_bits() == SLOW_REQUEST_SECONDS.to_bits())
        );
    }

    #[test]
    fn window_history_resets_on_restart_and_counter_decrease() {
        let conflicts =
            |started: Option<f64>, n: u64| counters(started, &[("idempotency-conflict", n)], 0);
        let state = |h: &mut Harness, secs: u64, metrics: ProcessMetrics| {
            h.alert_states(secs, metrics)["RataHQIdempotencyConflicts"]
        };
        let mut h = Harness::new();
        assert_eq!(state(&mut h, 0, conflicts(OLD_START, 0)), "ok");
        assert_eq!(state(&mut h, 15, conflicts(OLD_START, 1)), "firing");
        // Restarted 30 s before this observation and already conflicted twice.
        let restarted = Some(NOW_UNIX_S + 30.0 - 30.0);
        assert_eq!(state(&mut h, 30, conflicts(restarted, 2)), "firing");
        let again = Some(NOW_UNIX_S + 45.0 - 30.0);
        assert_eq!(state(&mut h, 45, conflicts(again, 0)), "ok");

        // Same start, lower count: a new history baselined at the old process's count.
        let mut h = Harness::new();
        assert_eq!(state(&mut h, 0, conflicts(OLD_START, 5)), "ok");
        assert_eq!(state(&mut h, 15, conflicts(OLD_START, 1)), "ok");
        assert_eq!(state(&mut h, 30, conflicts(OLD_START, 2)), "firing");

        // A failed scrape is unknown for every windowed rule and keeps the history.
        let down = || {
            Err(ProcessError {
                code: "unreachable",
                http_status: None,
            })
        };
        let mut h = Harness::new();
        assert_eq!(state(&mut h, 0, conflicts(OLD_START, 3)), "ok");
        let states = h.sample(15, down());
        for id in WINDOWED {
            assert_eq!(states[id], "unknown", "{id}");
        }
        assert_eq!(state(&mut h, 30, conflicts(OLD_START, 3)), "ok");
        assert_eq!(state(&mut h, 45, conflicts(OLD_START, 4)), "firing");
        h.sample(60, down());
        assert_eq!(
            state(&mut h, 75, conflicts(OLD_START, 4)),
            "firing",
            "the t=0 baseline survived the failed scrape"
        );
    }

    #[test]
    fn for_duration_gates_firing_and_restarts_on_new_process() {
        let accepting = |started: Option<f64>, healthy: bool| {
            let mut metrics = counters(started, &[], 0);
            metrics
                .components
                .iter_mut()
                .find(|component| component.name == "accepting")
                .unwrap()
                .healthy = healthy;
            metrics
        };
        let state = |h: &mut Harness, secs: u64, started: Option<f64>, healthy: bool| {
            h.alert_states(secs, accepting(started, healthy))["RataHQNotAccepting"]
        };
        let mut h = Harness::new();
        assert_eq!(state(&mut h, 0, OLD_START, false), "pending");
        assert_eq!(state(&mut h, 60, OLD_START, false), "pending");
        assert_eq!(state(&mut h, 120, OLD_START, false), "firing", "for: 2m");
        assert_eq!(state(&mut h, 135, OLD_START, true), "ok");
        assert_eq!(
            state(&mut h, 150, OLD_START, false),
            "pending",
            "recovery reset"
        );
        assert_eq!(state(&mut h, 250, OLD_START, false), "pending");
        // A new process start resets the timer: without it, 150 + 120 s would fire at 270.
        let restarted = Some(NOW_UNIX_S + 250.0);
        assert_eq!(state(&mut h, 260, restarted, false), "pending");
        assert_eq!(state(&mut h, 290, restarted, false), "pending");
        assert_eq!(state(&mut h, 379, restarted, false), "pending");
        assert_eq!(state(&mut h, 380, restarted, false), "firing");

        let ring = lock(&h.activity.0);
        assert!(ring.events.iter().any(|event| matches!(
            event.body,
            EventBody::Alert {
                alert: "RataHQNotAccepting",
                from: "ok",
                to: "pending"
            }
        )));
    }
}
