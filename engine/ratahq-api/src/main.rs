//! Production Consumer Path v1 process boundary and offline runtime initializer.
//!
//! `init` creates new local runtime material without reading a database or opening a listener.
//! `--migrate-only` applies PostgreSQL migrations without reading runtime or custody files.
//! Normal startup uses a migration-free connection, restores the owning service, completes the
//! exact approved genesis, durably installs the configured management authority, and only then
//! becomes ready. No operator token or maintenance capability enters HTTP state.

mod bootstrap;
mod hex;
mod runtime_config;

use std::{
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use axum::{Json, http::StatusCode, routing::get};
use ratahq_api::{
    consumer::{ConsumerAppState, consumer_router_with_limit},
    telemetry::{self, Component, Level},
};
use ratahq_service::PersistedService;
use ratahq_store_postgres::PostgresStore;
use ratahq_tenancy::domain::UnixSeconds;
use serde_json::{Value, json};
use tokio::sync::oneshot;

use runtime_config::{LoadedRuntime, database_url_from_environment, load_from_environment};

/// Largest wall-clock movement, relative to the monotonic clock, tolerated between two samples
/// before the process treats the host clock as stepped. NTP slewing stays far below this; a step
/// this large means the wall clock the service uses for assertion windows, token expiry and
/// retention was moved underneath it. Overridable for evidence only through
/// `RATAHQ_CLOCK_STEP_TOLERANCE_MILLIS`; the value is bounded and never lowered below 100 ms.
const DEFAULT_CLOCK_STEP_TOLERANCE_MILLIS: i64 = 2_000;
const CLOCK_SAMPLE_INTERVAL: Duration = Duration::from_millis(500);
/// A client must deliver a complete request head within this time or the connection is closed.
/// hyper enforces it only with a timer.
const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(10);
const USAGE: &str = "usage:\n  ratahq-api [serve]\n  ratahq-api migrate-only\n  ratahq-api --migrate-only\n  ratahq-api init --directory <path> --public-origin <https-origin> [--listen <address>]\n";

#[derive(Debug, Eq, PartialEq)]
enum Mode {
    Serve,
    MigrateOnly,
    Init(bootstrap::InitOptions),
    Help,
}

#[derive(Debug, Eq, PartialEq)]
enum StopReason {
    Signal,
    Poisoned,
    ClockStepped,
    ServerFinished,
    ServerFailed,
}

impl StopReason {
    fn label(&self) -> &'static str {
        match self {
            Self::Signal => "signal",
            Self::Poisoned => "poisoned",
            Self::ClockStepped => "clock-stepped",
            Self::ServerFinished => "server-finished",
            Self::ServerFailed => "server-failed",
        }
    }
}

#[derive(Clone)]
struct Readiness {
    accepting: Arc<AtomicBool>,
    database_healthy: Arc<AtomicBool>,
    clock_healthy: Arc<AtomicBool>,
    poisoned: Arc<AtomicBool>,
    /// Set while a durable write awaits the store; poison observed together with it is healthy
    /// work, not a terminal fault.
    commit_in_flight: Arc<AtomicBool>,
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            telemetry::log(
                Level::Error,
                "process-refused",
                &[("reason", Value::from(message))],
            );
            eprintln!("ratahq-api refused: {message}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), &'static str> {
    let mode = mode()?;
    match mode {
        Mode::MigrateOnly => {
            let database_url = database_url_from_environment().map_err(|error| {
                eprintln!("ratahq-api migration configuration refused: {error}");
                "migration configuration is invalid"
            })?;
            migrate(&database_url).await
        }
        Mode::Serve => {
            let runtime = load_from_environment().map_err(|error| {
                eprintln!("ratahq-api configuration refused: {error}");
                "configuration is invalid"
            })?;
            serve(runtime).await
        }
        Mode::Init(options) => {
            let summary = bootstrap::initialize(options).map_err(|error| {
                eprintln!("ratahq-api initialization refused: {error}");
                "initialization failed"
            })?;
            let output = serde_json::to_string_pretty(&summary)
                .map_err(|_| "initialization output encoding failed")?;
            println!("{output}");
            Ok(())
        }
        Mode::Help => {
            print!("{USAGE}");
            Ok(())
        }
    }
}

fn mode() -> Result<Mode, &'static str> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    parse_mode(&arguments)
}

fn parse_mode(arguments: &[String]) -> Result<Mode, &'static str> {
    match arguments {
        [] => Ok(Mode::Serve),
        [value] if value == "serve" => Ok(Mode::Serve),
        [value] if value == "--migrate-only" || value == "migrate-only" => Ok(Mode::MigrateOnly),
        [value] if value == "--help" || value == "-h" || value == "help" => Ok(Mode::Help),
        [command, flag] if command == "init" && (flag == "--help" || flag == "-h") => {
            Ok(Mode::Help)
        }
        [command, rest @ ..] if command == "init" => parse_init_mode(rest),
        _ => Err(USAGE),
    }
}

fn parse_init_mode(arguments: &[String]) -> Result<Mode, &'static str> {
    let mut directory = None;
    let mut public_origin = None;
    let mut listen_address = None;
    let mut index = 0;
    while index < arguments.len() {
        let flag = arguments[index].as_str();
        let value = arguments
            .get(index + 1)
            .filter(|value| !value.starts_with("--"))
            .ok_or(USAGE)?;
        match flag {
            "--directory" if directory.is_none() => {
                directory = Some(std::path::PathBuf::from(value));
            }
            "--public-origin" if public_origin.is_none() => {
                public_origin = Some(value.clone());
            }
            "--listen" if listen_address.is_none() => {
                listen_address = Some(value.clone());
            }
            _ => return Err(USAGE),
        }
        index += 2;
    }
    Ok(Mode::Init(bootstrap::InitOptions {
        directory: directory.ok_or(USAGE)?,
        public_origin: public_origin.ok_or(USAGE)?,
        listen_address,
    }))
}

async fn migrate(database_url: &str) -> Result<(), &'static str> {
    PostgresStore::migrate(database_url)
        .await
        .map_err(|_| "database migration failed")?;
    telemetry::log(Level::Info, "migrations-complete", &[]);
    println!("ratahq-api migrations complete");
    Ok(())
}

async fn serve(runtime: LoadedRuntime) -> Result<(), &'static str> {
    let startup_started = Instant::now();
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "system clock is before the Unix epoch")?
        .as_secs();
    let clock_tolerance_millis = clock_step_tolerance_millis()?;
    telemetry::log(
        Level::Info,
        "startup-begin",
        &[
            (
                "instance_id",
                Value::from(runtime.service_config.instance_id.as_str()),
            ),
            ("version", Value::from(env!("CARGO_PKG_VERSION"))),
            (
                "clock_step_tolerance_millis",
                Value::from(clock_tolerance_millis),
            ),
        ],
    );
    let store = PostgresStore::connect_runtime(&runtime.database_url)
        .await
        .map_err(|_| "runtime database connection or migration verification failed")?;
    tokio::time::timeout(Duration::from_secs(5), store.check_runtime_readiness())
        .await
        .map_err(|_| "runtime database readiness verification timed out")?
        .map_err(|_| "runtime database readiness verification failed")?;
    telemetry::log(Level::Info, "startup-database-verified", &[]);
    let close_store = store.clone();

    let mut service = PersistedService::start(runtime.service_config, store)
        .await
        .map_err(|_| "durable service restore failed")?;
    telemetry::log(Level::Info, "startup-service-restored", &[]);
    service
        .genesis(
            runtime.genesis_plan,
            runtime.genesis_attempt,
            UnixSeconds(now),
        )
        .await
        .map_err(|_| "durable genesis failed")?;
    telemetry::log(Level::Info, "startup-genesis-settled", &[]);
    service
        .commit(move |owner| {
            owner.install_initial_management_authority(runtime.management_bootstrap)
        })
        .await
        .map_err(|_| "management bootstrap failed")?;
    telemetry::log(Level::Info, "startup-management-bootstrap-settled", &[]);

    let poison_flag = service.poison_flag();
    let commit_in_flight = service.commit_in_flight_flag();
    let state = ConsumerAppState::new(service, &runtime.public_issuer)
        .map_err(|_| "configured public issuer is invalid")?;
    let accepting = Arc::new(AtomicBool::new(false));
    let database_healthy = Arc::new(AtomicBool::new(false));
    let clock_healthy = Arc::new(AtomicBool::new(true));
    let poison_service = Arc::clone(state.shared_service());
    let readiness = Readiness {
        accepting: Arc::clone(&accepting),
        database_healthy: Arc::clone(&database_healthy),
        clock_healthy: Arc::clone(&clock_healthy),
        poisoned: Arc::clone(&poison_flag),
        commit_in_flight,
    };
    telemetry::metrics().set_readiness(Component::Clock, true);
    let app = consumer_router_with_limit(state, runtime.max_request_bytes)
        .map_err(|_| "configured request limit is invalid")?
        .route("/healthz", get(health))
        .route(
            "/readyz",
            get(move || readiness_response(readiness.clone())),
        )
        .route("/metrics", get(telemetry::metrics_handler));

    let listener = tokio::net::TcpListener::bind(runtime.listen_address)
        .await
        .map_err(|_| "listener bind failed")?;
    let probe_store = close_store.clone();
    let probe_health = Arc::clone(&database_healthy);
    let database_probe = tokio::spawn(async move {
        let mut previous: Option<bool> = None;
        loop {
            let healthy = tokio::time::timeout(
                Duration::from_secs(5),
                probe_store.check_runtime_readiness(),
            )
            .await
            .is_ok_and(|result| result.is_ok());
            probe_health.store(healthy, Ordering::Release);
            telemetry::metrics().set_readiness(Component::Database, healthy);
            if previous != Some(healthy) {
                telemetry::log(
                    if healthy { Level::Info } else { Level::Warn },
                    "database-health-changed",
                    &[("healthy", Value::from(healthy))],
                );
                previous = Some(healthy);
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    });
    wait_for_database_health(&database_healthy).await?;
    accepting.store(true, Ordering::Release);
    telemetry::metrics().set_readiness(Component::Accepting, true);
    telemetry::metrics().set_readiness(Component::Service, true);
    telemetry::log(
        Level::Info,
        "listening",
        &[
            (
                "listen_address",
                Value::from(runtime.listen_address.to_string()),
            ),
            (
                "startup_ms",
                Value::from(startup_started.elapsed().as_millis() as u64),
            ),
        ],
    );
    println!("ratahq-api listening on {}", runtime.listen_address);

    let (shutdown_sender, shutdown_receiver) = oneshot::channel::<()>();
    let mut server = tokio::spawn(serve_http(
        listener,
        app,
        HEADER_READ_TIMEOUT,
        shutdown_receiver,
    ));

    let (poison_sender, poison_receiver) = oneshot::channel::<()>();
    let poison_monitor = tokio::spawn(async move {
        // Commit briefly sets the poison flag around persistence. Observing that flag alone
        // would stop a healthy process on every write. The monitor therefore waits for a
        // free work lock, then checks the durable poison state. Readiness probes read
        // `poison_flag()` together with `commit_in_flight_flag()` and never take this mutex.
        loop {
            match poison_service.try_lock() {
                Ok(service) if service.is_poisoned() => {
                    telemetry::metrics().set_readiness(Component::Service, false);
                    telemetry::log(Level::Error, "service-poisoned", &[]);
                    let _ = poison_sender.send(());
                    return;
                }
                Ok(_) | Err(_) => {}
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    });

    let (clock_sender, clock_receiver) = oneshot::channel::<()>();
    let clock_flag = Arc::clone(&clock_healthy);
    let clock_monitor = tokio::spawn(async move {
        let mut monitor = ClockMonitor::start(clock_tolerance_millis);
        loop {
            tokio::time::sleep(CLOCK_SAMPLE_INTERVAL).await;
            if let Some(step_millis) = monitor.sample() {
                clock_flag.store(false, Ordering::Release);
                telemetry::metrics().set_readiness(Component::Clock, false);
                telemetry::metrics().record_clock_step(step_millis);
                telemetry::log(
                    Level::Error,
                    "clock-stepped",
                    &[
                        ("step_millis", Value::from(step_millis)),
                        ("tolerance_millis", Value::from(clock_tolerance_millis)),
                    ],
                );
                let _ = clock_sender.send(());
                return;
            }
        }
    });

    let stop_reason = wait_for_stop(poison_receiver, clock_receiver, &mut server).await;
    accepting.store(false, Ordering::Release);
    telemetry::metrics().set_readiness(Component::Accepting, false);
    let shutdown_started = Instant::now();
    telemetry::log(
        Level::Info,
        "shutdown-begin",
        &[(
            "reason",
            Value::from(
                stop_reason
                    .as_ref()
                    .map_or("monitor-failure", StopReason::label),
            ),
        )],
    );
    let outcome = match stop_reason {
        Ok(StopReason::ServerFinished) => Err("HTTP server stopped unexpectedly"),
        Ok(StopReason::ServerFailed) => Err("HTTP server failed"),
        stop_reason => {
            let _ = shutdown_sender.send(());
            match tokio::time::timeout(runtime.shutdown_grace, &mut server).await {
                Ok(Ok(Ok(()))) => match stop_reason {
                    Ok(StopReason::Signal) => Ok(()),
                    Ok(StopReason::Poisoned) => {
                        Err("durable service became poisoned; restart required")
                    }
                    Ok(StopReason::ClockStepped) => {
                        Err("wall clock stepped beyond tolerance; restart required")
                    }
                    Err(error) => Err(error),
                    Ok(StopReason::ServerFinished | StopReason::ServerFailed) => {
                        unreachable!("server completion was handled before shutdown")
                    }
                },
                Ok(Ok(Err(_))) => Err("HTTP server failed"),
                Ok(Err(_)) => Err("HTTP server task failed"),
                Err(_) => {
                    server.abort();
                    let _ = server.await;
                    Err("graceful shutdown deadline exceeded")
                }
            }
        }
    };
    database_probe.abort();
    let _ = database_probe.await;
    poison_monitor.abort();
    let _ = poison_monitor.await;
    clock_monitor.abort();
    let _ = clock_monitor.await;
    close_store.close().await;
    telemetry::log(
        match outcome {
            Ok(()) => Level::Info,
            Err(_) => Level::Error,
        },
        "shutdown-complete",
        &[
            (
                "shutdown_ms",
                Value::from(shutdown_started.elapsed().as_millis() as u64),
            ),
            ("outcome", Value::from(outcome.err().unwrap_or("clean"))),
        ],
    );
    outcome
}

fn clock_step_tolerance_millis() -> Result<i64, &'static str> {
    match std::env::var("RATAHQ_CLOCK_STEP_TOLERANCE_MILLIS") {
        Err(std::env::VarError::NotPresent) => parse_clock_tolerance(None),
        Err(std::env::VarError::NotUnicode(_)) => Err("clock step tolerance is not valid text"),
        Ok(value) => parse_clock_tolerance(Some(&value)),
    }
}

fn parse_clock_tolerance(value: Option<&str>) -> Result<i64, &'static str> {
    match value {
        None => Ok(DEFAULT_CLOCK_STEP_TOLERANCE_MILLIS),
        Some(value) => value
            .parse::<i64>()
            .ok()
            .filter(|millis| (100..=60_000).contains(millis))
            .ok_or("clock step tolerance must be 100 through 60000 milliseconds"),
    }
}

/// Detects wall-clock steps by comparing wall-clock progress against monotonic progress. Every
/// sample re-baselines, so gradual slew accumulates nothing; only a discrete jump between two
/// samples exceeds the tolerance.
struct ClockMonitor {
    tolerance_millis: i64,
    baseline_wall: SystemTime,
    baseline_monotonic: Instant,
}

impl ClockMonitor {
    fn start(tolerance_millis: i64) -> Self {
        Self {
            tolerance_millis,
            baseline_wall: SystemTime::now(),
            baseline_monotonic: Instant::now(),
        }
    }

    /// Returns the signed step in milliseconds when the wall clock moved beyond tolerance.
    fn sample(&mut self) -> Option<i64> {
        let wall = SystemTime::now();
        let monotonic = Instant::now();
        let drift_millis = Self::drift_millis(
            self.baseline_wall,
            wall,
            monotonic.duration_since(self.baseline_monotonic),
        );
        self.baseline_wall = wall;
        self.baseline_monotonic = monotonic;
        telemetry::metrics().record_clock_drift(drift_millis);
        (drift_millis.abs() > self.tolerance_millis).then_some(drift_millis)
    }

    fn drift_millis(
        baseline_wall: SystemTime,
        wall: SystemTime,
        monotonic_elapsed: Duration,
    ) -> i64 {
        let wall_elapsed_millis = match wall.duration_since(baseline_wall) {
            Ok(forward) => i64::try_from(forward.as_millis()).unwrap_or(i64::MAX),
            Err(backward) => -i64::try_from(backward.duration().as_millis()).unwrap_or(i64::MAX),
        };
        let monotonic_millis = i64::try_from(monotonic_elapsed.as_millis()).unwrap_or(i64::MAX);
        wall_elapsed_millis.saturating_sub(monotonic_millis)
    }
}

async fn health() -> Json<Value> {
    Json(json!({"status": "live"}))
}

async fn readiness_response(readiness: Readiness) -> (StatusCode, Json<Value>) {
    let healthy = probe_ready(&readiness);
    if healthy {
        (StatusCode::OK, Json(json!({"status": "ready"})))
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"status": "not-ready"})),
        )
    }
}

fn probe_ready(readiness: &Readiness) -> bool {
    // Poison is terminal only when no commit is awaiting the store: every healthy write sets
    // poison around its await and clears it on install, and a probe must not read that window
    // as a fault.
    let terminal_poison = readiness.poisoned.load(Ordering::Acquire)
        && !readiness.commit_in_flight.load(Ordering::Acquire);
    readiness.accepting.load(Ordering::Acquire)
        && !terminal_poison
        && readiness.database_healthy.load(Ordering::Acquire)
        && readiness.clock_healthy.load(Ordering::Acquire)
}

async fn wait_for_stop(
    mut poison_receiver: oneshot::Receiver<()>,
    mut clock_receiver: oneshot::Receiver<()>,
    server: &mut tokio::task::JoinHandle<Result<(), std::io::Error>>,
) -> Result<StopReason, &'static str> {
    tokio::select! {
        signal = wait_for_shutdown() => signal.map(|()| StopReason::Signal),
        poison = &mut poison_receiver => poison
            .map(|()| StopReason::Poisoned)
            .map_err(|_| "service poison monitor stopped unexpectedly"),
        clock = &mut clock_receiver => clock
            .map(|()| StopReason::ClockStepped)
            .map_err(|_| "clock monitor stopped unexpectedly"),
        server_result = server => Ok(match server_result {
            Ok(Ok(())) => StopReason::ServerFinished,
            Ok(Err(_)) | Err(_) => StopReason::ServerFailed,
        }),
    }
}

/// Serve HTTP/1.1 like `axum::serve`, but with hyper's header-read timer armed and keep-alive off.
/// hyper's header-read timer also bounds the idle wait for a next request and hyper has no
/// separate idle timeout, so a kept-alive connection would be closed after `HEADER_READ_TIMEOUT`
/// idle; a pooling proxy with a longer idle timeout could then send a non-replayable request on a
/// connection this side is closing and surface a 502. Every response therefore carries
/// `Connection: close` and each connection serves exactly one request. On shutdown the
/// listener stops accepting, every connection is asked to finish its in-flight request and close,
/// and this returns once all connections are gone (the caller bounds that wait).
async fn serve_http(
    listener: tokio::net::TcpListener,
    app: axum::Router,
    header_read_timeout: Duration,
    shutdown: oneshot::Receiver<()>,
) -> Result<(), std::io::Error> {
    let (stop_sender, stop_receiver) = tokio::sync::watch::channel(());
    let (open_sender, open_receiver) = tokio::sync::watch::channel(());
    let mut shutdown = std::pin::pin!(shutdown);
    loop {
        let stream = tokio::select! {
            accepted = listener.accept() => match accepted {
                Ok((stream, _)) => stream,
                // Per-connection failures (reset before accept, descriptor exhaustion) must not
                // stop the server; back off briefly as axum::serve does.
                Err(_) => {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    continue;
                }
            },
            _ = &mut shutdown => break,
        };
        let service = hyper_util::service::TowerToHyperService::new(app.clone());
        let mut stop = stop_receiver.clone();
        let open = open_receiver.clone();
        tokio::spawn(async move {
            let mut builder = hyper::server::conn::http1::Builder::new();
            builder
                .keep_alive(false)
                .timer(hyper_util::rt::TokioTimer::new())
                .header_read_timeout(header_read_timeout);
            let connection =
                builder.serve_connection(hyper_util::rt::TokioIo::new(stream), service);
            let mut connection = std::pin::pin!(connection);
            tokio::select! {
                _ = connection.as_mut() => {}
                _ = stop.changed() => {
                    connection.as_mut().graceful_shutdown();
                    let _ = connection.as_mut().await;
                }
            }
            drop(open);
        });
    }
    drop(listener);
    drop(open_receiver);
    let _ = stop_sender.send(());
    open_sender.closed().await;
    Ok(())
}

async fn wait_for_database_health(healthy: &AtomicBool) -> Result<(), &'static str> {
    for _ in 0..100 {
        if healthy.load(Ordering::Acquire) {
            return Ok(());
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    Err("database readiness probe did not become healthy")
}

#[cfg(unix)]
async fn wait_for_shutdown() -> Result<(), &'static str> {
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        .map_err(|_| "SIGTERM handler could not be installed")?;
    tokio::select! {
        result = tokio::signal::ctrl_c() => result.map_err(|_| "interrupt handler failed"),
        _ = terminate.recv() => Ok(()),
    }
}

#[cfg(not(unix))]
async fn wait_for_shutdown() -> Result<(), &'static str> {
    tokio::signal::ctrl_c()
        .await
        .map_err(|_| "interrupt handler failed")
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::Mutex;

    fn flag(value: bool) -> Arc<AtomicBool> {
        Arc::new(AtomicBool::new(value))
    }

    fn healthy_readiness() -> Readiness {
        Readiness {
            accepting: flag(true),
            database_healthy: flag(true),
            clock_healthy: flag(true),
            poisoned: flag(false),
            commit_in_flight: flag(false),
        }
    }

    #[tokio::test]
    async fn remediation_sec_05_holding_work_lock_does_not_fail_readiness() {
        let work = Arc::new(Mutex::new(()));
        let held = Arc::clone(&work);
        let guard = held.lock().await;
        let started = Instant::now();
        let (status, Json(body)) = readiness_response(healthy_readiness()).await;
        let elapsed = started.elapsed();
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["status"], "ready");
        assert!(
            elapsed < Duration::from_millis(50),
            "readiness blocked for {elapsed:?} behind the work lock"
        );
        drop(guard);
        drop(work);
    }

    #[tokio::test]
    async fn remediation_sec_05_poison_clock_database_and_shutdown_fail_readiness() {
        let cases = [
            ("shutdown", false, true, true, false),
            ("database", true, false, true, false),
            ("clock", true, true, false, false),
            ("poison", true, true, true, true),
        ];
        for (label, accepting, database, clock, poisoned) in cases {
            let readiness = Readiness {
                accepting: flag(accepting),
                database_healthy: flag(database),
                clock_healthy: flag(clock),
                poisoned: flag(poisoned),
                commit_in_flight: flag(false),
            };
            let started = Instant::now();
            let (status, Json(body)) = readiness_response(readiness).await;
            assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{label}: {body}");
            assert_eq!(body["status"], "not-ready", "{label}");
            assert!(
                started.elapsed() < Duration::from_millis(50),
                "{label} probe blocked for {:?}",
                started.elapsed()
            );
        }
        let (status, Json(body)) = readiness_response(healthy_readiness()).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["status"], "ready");
    }

    /// Every healthy commit sets poison around its store await. That window, marked by the
    /// in-flight flag, must read as ready; the same poison without the marker (cancelled or
    /// failed write) must not.
    #[tokio::test]
    async fn remediation_sec_05_in_flight_commit_is_not_terminal_poison() {
        let in_flight = Readiness {
            accepting: flag(true),
            database_healthy: flag(true),
            clock_healthy: flag(true),
            poisoned: flag(true),
            commit_in_flight: flag(true),
        };
        let (status, Json(body)) = readiness_response(in_flight.clone()).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["status"], "ready");

        // The write completes without clearing poison: a failed or cancelled commit.
        in_flight.commit_in_flight.store(false, Ordering::Release);
        let (status, Json(body)) = readiness_response(in_flight.clone()).await;
        assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{body}");
        assert_eq!(body["status"], "not-ready");

        // A successful install clears poison first, then the marker.
        in_flight.poisoned.store(false, Ordering::Release);
        let (status, _) = readiness_response(in_flight).await;
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn remediation_sec_05_probe_does_not_block_behind_slow_work() {
        let work = Arc::new(Mutex::new(()));
        let held = Arc::clone(&work);
        let slow = tokio::spawn(async move {
            let _guard = held.lock().await;
            tokio::time::sleep(Duration::from_millis(400)).await;
        });
        tokio::task::yield_now().await;
        let started = Instant::now();
        let (status, _) = readiness_response(healthy_readiness()).await;
        assert_eq!(status, StatusCode::OK);
        assert!(
            started.elapsed() < Duration::from_millis(80),
            "probe waited {:?}",
            started.elapsed()
        );
        slow.abort();
        let _ = slow.await;
        drop(work);
    }

    #[tokio::test]
    async fn completed_server_task_wins_the_stop_arbiter() {
        let (_poison_sender, poison_receiver) = oneshot::channel();
        let (_clock_sender, clock_receiver) = oneshot::channel();
        let mut server = tokio::spawn(async { Ok(()) });

        assert_eq!(
            wait_for_stop(poison_receiver, clock_receiver, &mut server).await,
            Ok(StopReason::ServerFinished)
        );
    }

    #[tokio::test]
    async fn clock_step_stops_the_process_before_server_completion() {
        let (_poison_sender, poison_receiver) = oneshot::channel();
        let (clock_sender, clock_receiver) = oneshot::channel();
        let mut server = tokio::spawn(async {
            tokio::time::sleep(Duration::from_secs(30)).await;
            Ok(())
        });
        clock_sender.send(()).unwrap_or(());

        assert_eq!(
            wait_for_stop(poison_receiver, clock_receiver, &mut server).await,
            Ok(StopReason::ClockStepped)
        );
        server.abort();
    }

    #[test]
    fn clock_drift_is_signed_and_relative_to_monotonic_progress() {
        let baseline = UNIX_EPOCH + Duration::from_secs(1_000_000);
        assert_eq!(
            ClockMonitor::drift_millis(
                baseline,
                baseline + Duration::from_millis(500),
                Duration::from_millis(500)
            ),
            0
        );
        assert_eq!(
            ClockMonitor::drift_millis(
                baseline,
                baseline + Duration::from_millis(5_500),
                Duration::from_millis(500)
            ),
            5_000
        );
        assert_eq!(
            ClockMonitor::drift_millis(
                baseline,
                baseline - Duration::from_millis(2_000),
                Duration::from_millis(500)
            ),
            -2_500
        );
    }

    #[test]
    fn clock_monitor_rebaselines_and_ignores_slew() {
        let mut monitor = ClockMonitor::start(2_000);
        assert_eq!(monitor.sample(), None);
        // A backward baseline shift makes the next sample observe a forward step.
        monitor.baseline_wall -= Duration::from_secs(10);
        assert!(monitor.sample().is_some_and(|step| step > 2_000));
        assert_eq!(monitor.sample(), None);
    }

    #[test]
    fn clock_tolerance_override_is_bounded() {
        assert_eq!(
            parse_clock_tolerance(None),
            Ok(DEFAULT_CLOCK_STEP_TOLERANCE_MILLIS)
        );
        for (value, expected) in [
            ("100", Ok(100)),
            ("60000", Ok(60_000)),
            (
                "99",
                Err("clock step tolerance must be 100 through 60000 milliseconds"),
            ),
            (
                "60001",
                Err("clock step tolerance must be 100 through 60000 milliseconds"),
            ),
            (
                "abc",
                Err("clock step tolerance must be 100 through 60000 milliseconds"),
            ),
            (
                "",
                Err("clock step tolerance must be 100 through 60000 milliseconds"),
            ),
        ] {
            assert_eq!(parse_clock_tolerance(Some(value)), expected, "{value}");
        }
    }

    /// Send raw bytes on a fresh blocking connection and read until the server closes it.
    #[allow(clippy::unwrap_used)]
    fn exchange_raw(address: std::net::SocketAddr, bytes: &[u8]) -> (Duration, String) {
        use std::io::{Read, Write};
        let started = Instant::now();
        let mut stream = std::net::TcpStream::connect(address).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(10)))
            .unwrap();
        stream.write_all(bytes).unwrap();
        let mut received = Vec::new();
        // A closed connection ends the read; a still-open one fails at the 10 s read timeout.
        let _ = stream.read_to_end(&mut received);
        (
            started.elapsed(),
            String::from_utf8_lossy(&received).into_owned(),
        )
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[allow(clippy::unwrap_used, clippy::expect_used)]
    async fn server_closes_connections_that_stall_the_request_head() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = axum::Router::new().route("/", get(|| async { "ok" }));
        let (shutdown, shutdown_receiver) = oneshot::channel();
        let server = tokio::spawn(serve_http(
            listener,
            app,
            Duration::from_millis(300),
            shutdown_receiver,
        ));

        let (elapsed, response) = tokio::task::spawn_blocking(move || {
            exchange_raw(address, b"GET / HTTP/1.1\r\nHost: test\r\n")
        })
        .await
        .unwrap();
        assert!(
            elapsed < Duration::from_secs(5),
            "a stalled request head held the connection for {elapsed:?}"
        );
        assert!(!response.contains("200 OK"), "{response}");

        let (_, response) = tokio::task::spawn_blocking(move || {
            exchange_raw(
                address,
                b"GET / HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n",
            )
        })
        .await
        .unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
        assert!(response.ends_with("ok"), "{response}");

        // Keep-alive is off, so no connection is ever reused and none can be closed idle under a
        // pooling proxy: two pipelined requests get exactly one response, marked close.
        let (_, response) = tokio::task::spawn_blocking(move || {
            exchange_raw(
                address,
                b"GET / HTTP/1.1\r\nHost: test\r\n\r\nGET / HTTP/1.1\r\nHost: test\r\n\r\n",
            )
        })
        .await
        .unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
        assert_eq!(response.matches("HTTP/1.1 ").count(), 1, "{response}");
        assert!(
            response
                .to_ascii_lowercase()
                .contains("connection: close\r\n"),
            "{response}"
        );

        shutdown.send(()).unwrap();
        tokio::time::timeout(Duration::from_secs(5), server)
            .await
            .expect("graceful shutdown did not finish")
            .unwrap()
            .unwrap();
    }
}
