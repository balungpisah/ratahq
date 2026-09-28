//! Operator console state: activity feed, onboard history, and a cached upstream sampler.
//!
//! Everything here is bounded and in memory only. The activity ring holds request routes as
//! matched templates (never raw paths), and upstream metrics are reduced to parsed numeric and
//! label values before they reach a browser. The sampler keeps at most one upstream sample in
//! flight, even when callers are cancelled, and shares a fresh sample between concurrent callers
//! for [`SAMPLE_TTL`].

use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    io::Read as _,
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use serde::Serialize;

pub const ACTIVITY_CAPACITY: usize = 500;
pub const OPERATION_CAPACITY: usize = 100;
pub const SAMPLE_TTL: Duration = Duration::from_secs(2);
/// The `[10m]` window of `increase(ratahq_clock_steps_total[10m]) > 0` in `alerts.yaml`.
pub const CLOCK_STEP_WINDOW: Duration = Duration::from_secs(600);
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

// ---------------------------------------------------------------------------------------------
// Activity
// ---------------------------------------------------------------------------------------------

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
        .filter(|id| crate::config::valid_operation_id(id))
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

// ---------------------------------------------------------------------------------------------
// Sampler model
// ---------------------------------------------------------------------------------------------

/// Upstream endpoints the sampler reads, with the pinned-root readiness client.
#[derive(Clone)]
pub struct SampleTargets {
    pub client: reqwest::blocking::Client,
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
}

#[derive(Clone, Debug, Default)]
pub struct ProcessMetrics {
    pub version: Option<String>,
    pub started_at_unix_seconds: Option<f64>,
    pub components: Vec<ComponentView>,
    pub clock_drift_seconds: Option<f64>,
    pub clock_steps_backward: Option<u64>,
    pub clock_steps_forward: Option<u64>,
    pub requests: Vec<RequestCount>,
    pub problems: Vec<ProblemCount>,
    pub latency: Vec<LatencyView>,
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

// ---------------------------------------------------------------------------------------------
// Console
// ---------------------------------------------------------------------------------------------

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
    for (rule, alert_state) in &mut evaluated {
        if matches!(rule.eval, Eval::ClockStepped) {
            *alert_state = clock_stepped;
        }
    }
    record_transitions(activity, state, &probes, &process, &evaluated);
    let alerts = order_alerts(
        evaluated
            .into_iter()
            .map(|(rule, alert_state)| {
                let since_unix_ms = (alert_state != "not-evaluated")
                    .then(|| state.alert_states.get(rule.id).map(|(_, since)| *since))
                    .flatten();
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
        if *alert_state == "not-evaluated" {
            continue;
        }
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
    let edge = {
        let client = targets.client.clone();
        let url = Arc::clone(&targets.edge_readyz);
        tokio::task::spawn_blocking(move || probe(&client, "edge", &url))
    };
    let management = {
        let client = targets.client.clone();
        let url = Arc::clone(&targets.management_readyz);
        tokio::task::spawn_blocking(move || probe(&client, "management", &url))
    };
    let metrics = {
        let client = targets.client.clone();
        let url = Arc::clone(&targets.metrics);
        tokio::task::spawn_blocking(move || scrape(&client, &url))
    };
    let (edge, management, metrics) = tokio::join!(edge, management, metrics);
    let unreachable = |target| ProbeView {
        target,
        state: "unreachable",
        http_status: None,
        latency_ms: None,
    };
    let probes = vec![
        edge.unwrap_or_else(|_| unreachable("edge")),
        management.unwrap_or_else(|_| unreachable("management")),
    ];
    let process = metrics.unwrap_or(Err(ProcessError {
        code: "unreachable",
        http_status: None,
    }));
    (probes, process)
}

fn probe(client: &reqwest::blocking::Client, target: &'static str, url: &str) -> ProbeView {
    let started = Instant::now();
    match client.get(url).send() {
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

fn scrape(client: &reqwest::blocking::Client, url: &str) -> Result<ProcessMetrics, ProcessError> {
    let response = client.get(url).send().map_err(|_| ProcessError {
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
    if response
        .content_length()
        .is_some_and(|length| length > MAX_METRICS_BYTES)
    {
        return Err(unparseable);
    }
    let mut body = Vec::new();
    response
        .take(MAX_METRICS_BYTES + 1)
        .read_to_end(&mut body)
        .map_err(|_| ProcessError {
            code: "unreachable",
            http_status,
        })?;
    if body.len() as u64 > MAX_METRICS_BYTES {
        return Err(unparseable);
    }
    let text = std::str::from_utf8(&body).map_err(|_| unparseable)?;
    process_metrics(&parse_prometheus(text)).ok_or(unparseable)
}

// ---------------------------------------------------------------------------------------------
// Prometheus text parsing
// ---------------------------------------------------------------------------------------------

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
            "ratahq_build_info" => {
                known = true;
                metrics.version = sample.label("version").map(str::to_owned);
            }
            "ratahq_process_start_time_seconds" => {
                known = true;
                metrics.started_at_unix_seconds = finite(sample.value);
            }
            "ratahq_readiness" => {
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
            "ratahq_clock_drift_seconds" => {
                known = true;
                metrics.clock_drift_seconds = finite(sample.value);
            }
            "ratahq_clock_steps_total" => {
                known = true;
                match sample.label("direction") {
                    Some("backward") => metrics.clock_steps_backward = Some(count(sample.value)),
                    Some("forward") => metrics.clock_steps_forward = Some(count(sample.value)),
                    _ => {}
                }
            }
            "ratahq_http_requests_total" => {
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
            "ratahq_http_problems_total" => {
                known = true;
                if let Some(code) = sample.label("code") {
                    *problems.entry(code.to_owned()).or_insert(0) += count(sample.value);
                }
            }
            "ratahq_http_request_duration_seconds_bucket" => {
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
            "ratahq_http_request_duration_seconds_sum" => {
                known = true;
                if let Some(route) = sample.label("route") {
                    histograms.entry(route.to_owned()).or_default().sum = finite(sample.value);
                }
            }
            "ratahq_http_request_duration_seconds_count" => {
                known = true;
                if let Some(route) = sample.label("route") {
                    histograms.entry(route.to_owned()).or_default().count = finite(sample.value);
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
    }
}

// ---------------------------------------------------------------------------------------------
// Alert evaluation
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
enum Eval {
    TargetDown,
    Gauge(&'static str),
    ClockStepped,
    ClockDrifting,
    EdgeNotReady,
    NotEvaluated,
}

#[derive(Debug)]
pub struct Rule {
    pub id: &'static str,
    pub severity: &'static str,
    pub summary: &'static str,
    pub runbook: Option<&'static str>,
    eval: Eval,
}

const RUNBOOK_STEADY: &str = "operations/production-consumer-v1.md#steady-state-operation";
const RUNBOOK_DATABASE: &str =
    "operations/production-consumer-v1.md#database-preparation-and-least-privilege";
const RUNBOOK_INCIDENT: &str =
    "operations/production-consumer-v1.md#conflict-poison-and-incident-response";
const RUNBOOK_ROTATION: &str = "operations/production-consumer-v1.md#rotation-and-revocation";
const RUNBOOK_CONTEXTUAL: &str =
    "operations/production-consumer-v1.md#deferred-contextual-orientation-release-authority";

/// Mirror of `deploy/observability/alerts.yaml` plus the shell-only edge rule. Rules that need
/// `rate()`/`increase()`/`absent()` windows are listed as `not-evaluated`.
pub static RULES: &[Rule] = &[
    Rule {
        id: "RataHQTargetDown",
        severity: "page",
        summary: "RataHQ process is not scrapeable",
        runbook: Some(RUNBOOK_STEADY),
        eval: Eval::TargetDown,
    },
    Rule {
        id: "RataHQNotAccepting",
        severity: "page",
        summary: "RataHQ has withdrawn from readiness",
        runbook: Some(RUNBOOK_STEADY),
        eval: Eval::Gauge("accepting"),
    },
    Rule {
        id: "RataHQDatabaseUnhealthy",
        severity: "page",
        summary: "RataHQ cannot verify its PostgreSQL runtime posture",
        runbook: Some(RUNBOOK_DATABASE),
        eval: Eval::Gauge("database"),
    },
    Rule {
        id: "RataHQServicePoisoned",
        severity: "page",
        summary: "RataHQ owning service is poisoned; the process is exiting for supervisor restart",
        runbook: Some(RUNBOOK_INCIDENT),
        eval: Eval::Gauge("service"),
    },
    Rule {
        id: "RataHQClockStepped",
        severity: "page",
        summary: "Host wall clock stepped beyond tolerance",
        runbook: Some(RUNBOOK_STEADY),
        eval: Eval::ClockStepped,
    },
    Rule {
        id: "RataHQClockDrifting",
        severity: "warn",
        summary: "Wall clock is drifting against the monotonic clock",
        runbook: None,
        eval: Eval::ClockDrifting,
    },
    Rule {
        id: "ShellEdgeNotReady",
        severity: "page",
        summary: "The shell cannot reach a ready public API edge",
        runbook: None,
        eval: Eval::EdgeNotReady,
    },
    Rule {
        id: "RataHQAuthenticationRefusalSurge",
        severity: "warn",
        summary: "Sustained client authentication refusals",
        runbook: Some(RUNBOOK_ROTATION),
        eval: Eval::NotEvaluated,
    },
    Rule {
        id: "RataHQAuthorizationOrIsolationRefusals",
        severity: "warn",
        summary: "Sustained authorization, revoked-authority or cross-tenant read refusals",
        runbook: Some(RUNBOOK_INCIDENT),
        eval: Eval::NotEvaluated,
    },
    Rule {
        id: "RataHQStaleAuthorityRefusals",
        severity: "warn",
        summary: "Sustained stale-authority refusals; a caller is retrying with outdated epochs",
        runbook: Some(RUNBOOK_ROTATION),
        eval: Eval::NotEvaluated,
    },
    Rule {
        id: "RataHQIdempotencyConflicts",
        severity: "warn",
        summary: "A caller reused an idempotency key with a different request",
        runbook: Some(RUNBOOK_INCIDENT),
        eval: Eval::NotEvaluated,
    },
    Rule {
        id: "RataHQCapacityExhausted",
        severity: "page",
        summary: "Retention-bounded capacity is exhausted",
        runbook: None,
        eval: Eval::NotEvaluated,
    },
    Rule {
        id: "RataHQRequestSizeRefusals",
        severity: "warn",
        summary: "Sustained oversized-request refusals",
        runbook: None,
        eval: Eval::NotEvaluated,
    },
    Rule {
        id: "RataHQDependencyUnavailable",
        severity: "page",
        summary: "Consumer requests are failing on a backend dependency",
        runbook: None,
        eval: Eval::NotEvaluated,
    },
    Rule {
        id: "RataHQServerErrors",
        severity: "page",
        summary: "RataHQ is returning 5xx responses",
        runbook: None,
        eval: Eval::NotEvaluated,
    },
    Rule {
        id: "RataHQSlowRequests",
        severity: "warn",
        summary: "p99 latency above one second on a route",
        runbook: None,
        eval: Eval::NotEvaluated,
    },
    Rule {
        id: "RataHQContextualProbeMissing",
        severity: "warn",
        summary: "No synthetic probe is asserting contextual-orientation abstention",
        runbook: Some(RUNBOOK_CONTEXTUAL),
        eval: Eval::NotEvaluated,
    },
    Rule {
        id: "RataHQContextualProbeViolation",
        severity: "page",
        summary: "Synthetic probe observed a non-abstaining contextual orientation response",
        runbook: Some(RUNBOOK_CONTEXTUAL),
        eval: Eval::NotEvaluated,
    },
    Rule {
        id: "RataHQContextualProbeStale",
        severity: "warn",
        summary: "Contextual abstention probe is stale",
        runbook: Some(RUNBOOK_CONTEXTUAL),
        eval: Eval::NotEvaluated,
    },
];

fn firing(condition: bool) -> &'static str {
    if condition { "firing" } else { "ok" }
}

/// Stateless evaluation of one observation. `RataHQClockStepped` here only reports whether any
/// step has been counted since the process started; [`Console::sample`] replaces it with the
/// windowed state from `clock_stepped_state` before anything reaches a caller.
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
                    .map_or("unknown", |drift| firing(drift.abs() > 0.5)),
                Eval::EdgeNotReady => firing(
                    probes
                        .iter()
                        .find(|probe| probe.target == "edge")
                        .is_none_or(|probe| probe.state != "ready"),
                ),
                Eval::NotEvaluated => "not-evaluated",
            };
            (rule, state)
        })
        .collect()
}

/// Firing page, firing warn, unknown, ok, not-evaluated; stable within each group.
fn order_alerts(mut alerts: Vec<AlertView>) -> Vec<AlertView> {
    alerts.sort_by_key(|alert| match (alert.state, alert.severity) {
        ("firing", "page") => 0,
        ("firing", _) => 1,
        ("unknown", _) => 2,
        ("ok", _) => 3,
        _ => 4,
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
        assert_eq!(states["ShellEdgeNotReady"], "ok");
        assert_eq!(states["RataHQServerErrors"], "not-evaluated");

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
        assert_eq!(down["ShellEdgeNotReady"], "firing");
    }

    #[test]
    fn alert_rule_table_covers_alerts_yaml() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../deploy/observability/alerts.yaml");
        let yaml = std::fs::read_to_string(path).unwrap();
        let yaml_ids: Vec<&str> = yaml
            .lines()
            .filter_map(|line| line.trim().strip_prefix("- alert:"))
            .map(str::trim)
            .collect();
        assert!(!yaml_ids.is_empty());
        let table_ids: Vec<&str> = RULES
            .iter()
            .map(|rule| rule.id)
            .filter(|id| !id.starts_with("Shell"))
            .collect();
        let mut sorted_yaml = yaml_ids.clone();
        sorted_yaml.sort_unstable();
        let mut sorted_table = table_ids.clone();
        sorted_table.sort_unstable();
        assert_eq!(sorted_table, sorted_yaml);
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
}
