//! Production Consumer Path v1 process boundary and offline runtime initializer.
//!
//! `init` creates new local runtime material without reading a database or opening a listener.
//! `--migrate-only` applies PostgreSQL migrations without reading runtime or custody files.
//! Normal startup uses a migration-free connection, restores the owning service, completes the
//! exact approved genesis, durably installs the configured management authority, and only then
//! becomes ready. No operator token or maintenance capability enters HTTP state.

mod bootstrap;
mod operator;
mod runtime_config;
mod seed;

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
use ratahq_engine::OperatorPrincipal;
use ratahq_service::{PersistedService, PersistenceStatus};
use ratahq_store_postgres::{PostgresStore, ProcessLock, ProcessLockCheck, ProcessLockError};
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
/// Bound on closing the database pools at shutdown or refused startup.
const STORE_CLOSE_TIMEOUT: Duration = Duration::from_secs(10);
/// Bound on the one-time startup audit, which now covers the serving and writer pools.
const STARTUP_AUDIT_TIMEOUT: Duration = Duration::from_secs(10);
/// A client must deliver a complete request head within this time or the connection is closed.
/// hyper enforces it only with a timer.
const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(10);
/// Includes sockets still receiving headers, before request admission.
const MAX_CONNECTIONS: usize = 1024;
/// How long a starting service waits for the process it replaces. Longer than PostgreSQL needs to
/// end the session of a host that vanished.
const PROCESS_LOCK_SERVE_WAIT: Duration = Duration::from_secs(30);
/// An offline command waits only for the session of a process that has just exited.
pub(crate) const PROCESS_LOCK_COMMAND_WAIT: Duration = Duration::from_secs(2);
const PROCESS_LOCK_CHECK_INTERVAL: Duration = Duration::from_secs(1);
const USAGE: &str = "usage:\n  ratahq-api [serve]\n  ratahq-api migrate-only\n  ratahq-api --migrate-only\n  ratahq-api seed --file <seed.json> [--bootstrap-summary <summary.json>]\n  ratahq-api init --directory <path> --public-origin <https-origin> [--listen <address>] [--container-paths] [--adjudicators <1-5>]\n  ratahq-api evidence admit --file <bundle.json>\n  ratahq-api evidence transition --file <transitions.json>\n  ratahq-api evidence retention --file <query.json>\n  ratahq-api grouping sign --file <content.json>\n  ratahq-api trust-release sign --file <content.json>\n  ratahq-api roster publish --file <roster.json>\n  ratahq-api membership transition --file <transition.json>\n  ratahq-api removals init\n  ratahq-api operator-access renew\n";

#[derive(Debug, Eq, PartialEq)]
enum Mode {
    Serve,
    MigrateOnly,
    Seed(seed::SeedOptions),
    Init(bootstrap::InitOptions),
    Operator(operator::OperatorCommand),
    Help,
}

#[derive(Debug, Eq, PartialEq)]
enum StopReason {
    Signal,
    Poisoned,
    ClockStepped,
    LockTaken,
    ServerFinished,
    ServerFailed,
}

impl StopReason {
    fn label(&self) -> &'static str {
        match self {
            Self::Signal => "signal",
            Self::Poisoned => "poisoned",
            Self::ClockStepped => "clock-stepped",
            Self::LockTaken => "process-lock-taken",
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
        Mode::Seed(options) => {
            let runtime = load_from_environment().map_err(|error| {
                eprintln!("ratahq-api configuration refused: {error}");
                "configuration is invalid"
            })?;
            seed::seed(runtime, &options).await
        }
        Mode::Operator(command) => {
            if command == operator::OperatorCommand::Help {
                println!("{}", operator::OPERATOR_USAGE);
                return Ok(());
            }
            let runtime = load_from_environment().map_err(|error| {
                eprintln!("ratahq-api configuration refused: {error}");
                "configuration is invalid"
            })?;
            operator::run(runtime, command).await.map_err(|detail| {
                eprintln!("ratahq-api operator command refused: {detail}");
                "operator command refused"
            })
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
        [command, rest @ ..] if command == "seed" => parse_seed_mode(rest),
        [command, ..]
            if matches!(
                command.as_str(),
                "evidence"
                    | "grouping"
                    | "trust-release"
                    | "roster"
                    | "membership"
                    | "removals"
                    | "operator-access"
            ) =>
        {
            operator::parse(arguments).map(Mode::Operator)
        }
        _ => Err(USAGE),
    }
}

fn parse_init_mode(arguments: &[String]) -> Result<Mode, &'static str> {
    let mut directory = None;
    let mut public_origin = None;
    let mut listen_address = None;
    let mut container_paths = false;
    let mut adjudicators: Option<u8> = None;
    let mut index = 0;
    while index < arguments.len() {
        let flag = arguments[index].as_str();
        if flag == "--container-paths" {
            if container_paths {
                return Err(USAGE);
            }
            container_paths = true;
            index += 1;
            continue;
        }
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
            "--listen" | "--listen-address" if listen_address.is_none() => {
                listen_address = Some(value.clone());
            }
            "--adjudicators" if adjudicators.is_none() => {
                let count = value.parse::<u8>().map_err(|_| USAGE)?;
                if !(1..=bootstrap::MAX_BOOTSTRAP_ADJUDICATORS).contains(&count) {
                    return Err(USAGE);
                }
                adjudicators = Some(count);
            }
            _ => return Err(USAGE),
        }
        index += 2;
    }
    Ok(Mode::Init(bootstrap::InitOptions {
        directory: directory.ok_or(USAGE)?,
        public_origin: public_origin.ok_or(USAGE)?,
        listen_address,
        container_paths,
        adjudicators: adjudicators.unwrap_or(0),
    }))
}

fn parse_seed_mode(arguments: &[String]) -> Result<Mode, &'static str> {
    let mut file = None;
    let mut bootstrap_summary = None;
    let mut index = 0;
    while index < arguments.len() {
        let flag = arguments[index].as_str();
        let value = arguments
            .get(index + 1)
            .filter(|value| !value.starts_with("--"))
            .ok_or(USAGE)?;
        match flag {
            "--file" if file.is_none() => {
                file = Some(std::path::PathBuf::from(value));
            }
            "--bootstrap-summary" if bootstrap_summary.is_none() => {
                bootstrap_summary = Some(std::path::PathBuf::from(value));
            }
            _ => return Err(USAGE),
        }
        index += 2;
    }
    Ok(Mode::Seed(seed::SeedOptions {
        file: file.ok_or(USAGE)?,
        bootstrap_summary,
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

/// The detail names what is wrong with the list, never a person, a record or a key.
pub(crate) fn removals_refused(error: ratahq_service::ServiceError) -> &'static str {
    if let ratahq_service::ServiceError::RemovalsRefused { detail } = &error {
        eprintln!(
            "ratahq-api removals list refused: {detail}; restore the newest copy of the list, or \
             if there never was one, create it with `ratahq-api removals init`"
        );
    }
    "removals list refused"
}

/// Take the lock that keeps a second process from writing this operator's records.
pub(crate) async fn take_process_lock(
    database_url: &str,
    operator: &OperatorPrincipal,
    wait: Duration,
) -> Result<ProcessLock, &'static str> {
    ProcessLock::acquire(database_url, operator.as_str(), wait)
        .await
        .map_err(|error| match error {
            ProcessLockError::Held => {
                "another ratahq-api process is running on this database; stop it first"
            }
            ProcessLockError::Unavailable => {
                "process lock could not be taken: database unavailable"
            }
        })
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
    // The complete migration/primary/least-privilege audit runs once, over both the serving and
    // writer pools, before anything is restored or published. The periodic probe below is the
    // one-round-trip liveness check; privilege drift after startup is not re-audited.
    tokio::time::timeout(STARTUP_AUDIT_TIMEOUT, store.check_runtime_readiness())
        .await
        .map_err(|_| "runtime database readiness verification timed out")?
        .map_err(|_| "runtime database readiness verification failed")?;
    telemetry::log(Level::Info, "startup-database-verified", &[]);
    let close_store = store.clone();
    // Taken before anything is restored: what this process reads must still be the newest state
    // when it serves. A predecessor that is still stopping gets a short time to finish.
    let mut process_lock = take_process_lock(
        &runtime.database_url,
        &runtime.service_config.operator,
        PROCESS_LOCK_SERVE_WAIT,
    )
    .await?;

    let mut service = PersistedService::start(runtime.service_config, store)
        .await
        .map_err(|error| {
            // Only the static name of the failed check: the detail can name stored keys.
            if let ratahq_service::ServiceError::AuthorityRowsRefused { check, .. } = &error {
                eprintln!(
                    "ratahq-api authority rows refused start: check {check}; the stored rows \
                     do not prove the restored service state"
                );
            }
            "durable service restore failed"
        })?;
    telemetry::log(Level::Info, "startup-service-restored", &[]);
    if let Some(path) = &runtime.removals_file {
        service.begin_removals(path).map_err(removals_refused)?;
    }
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
    // The adjudicator's only lifecycle: configured => installed, kept, renewed or rotated;
    // absent from configuration => any installed adjudicator is disabled. Committed only when
    // the reconcile would change sealed authority (or refuse, which fails startup), so an
    // unchanged restart publishes no extra revision.
    let adjudication = runtime.adjudication_bootstrap;
    if service
        .service()
        .adjudication_reconcile_needed_for(&adjudication)
    {
        service
            .commit(move |owner| owner.reconcile_adjudication_authorities(adjudication))
            .await
            .map_err(|_| "identity adjudication bootstrap failed")?;
        telemetry::log(Level::Info, "startup-adjudication-bootstrap-settled", &[]);
    }

    match &runtime.removals_file {
        Some(path) => {
            let settled = service
                .settle_removals(path)
                .await
                .map_err(removals_refused)?;
            telemetry::log(
                Level::Info,
                "startup-removals-settled",
                &[
                    ("listed", Value::from(settled.listed)),
                    (
                        "departures_applied",
                        Value::from(settled.departures_applied),
                    ),
                    ("erasures_applied", Value::from(settled.erasures_applied)),
                    ("not_present", Value::from(settled.not_present)),
                    ("appended", Value::from(settled.appended)),
                ],
            );
        }
        None => telemetry::log(Level::Warn, "startup-removals-not-configured", &[]),
    }

    let persistence_health = service.health();

    let trusted_proxy = ratahq_api::peer::TrustedProxy::from_env()?;
    let trusted_proxies = if matches!(trusted_proxy, ratahq_api::peer::TrustedProxy::Host(_)) {
        tokio::task::spawn_blocking(move || ratahq_api::peer::TrustedProxies::new(trusted_proxy))
            .await
            .map_err(|_| "trusted proxy resolution failed")?
    } else {
        ratahq_api::peer::TrustedProxies::new(trusted_proxy)
    };
    let state = ConsumerAppState::new(service, &runtime.public_issuer)
        .map_err(|_| "configured public issuer is invalid")?
        .with_subject_trusted_proxy(trusted_proxies)?
        .with_passkeys(ratahq_api::consumer::Passkeys::from_env()?);
    let accepting = Arc::new(AtomicBool::new(false));
    let database_healthy = Arc::new(AtomicBool::new(false));
    let clock_healthy = Arc::new(AtomicBool::new(true));
    let monitor_health = persistence_health.clone();
    let monitor_state = state.clone();
    let readiness_state = state.clone();
    let metrics_state = state.clone();
    let readiness = Readiness {
        accepting: Arc::clone(&accepting),
        database_healthy: Arc::clone(&database_healthy),
        clock_healthy: Arc::clone(&clock_healthy),
    };
    telemetry::metrics().set_readiness(Component::Clock, true);
    let app = consumer_router_with_limit(state.clone(), runtime.max_request_bytes)
        .map_err(|_| "configured request limit is invalid")?
        .route("/healthz", get(health))
        .route(
            "/readyz",
            get(move || {
                let status = if readiness_state.mutations_healthy() {
                    persistence_health.status()
                } else {
                    PersistenceStatus::Poisoned
                };
                readiness_response(readiness.clone(), status)
            }),
        )
        .route(
            "/metrics",
            get(move || telemetry::metrics_handler(metrics_state.access_ends())),
        );

    let listener = tokio::net::TcpListener::bind(runtime.listen_address)
        .await
        .map_err(|_| "listener bind failed")?;
    let probe_store = close_store.clone();
    let probe_health = Arc::clone(&database_healthy);
    let database_probe = tokio::spawn(async move {
        let mut previous: Option<bool> = None;
        loop {
            let healthy =
                tokio::time::timeout(Duration::from_secs(5), probe_store.check_runtime_liveness())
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
    if let Err(error) = wait_for_database_health(&database_healthy).await {
        database_probe.abort();
        let _ = database_probe.await;
        close_store_bounded(&close_store).await;
        return Err(error);
    }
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

    let provider_keys = tokio::spawn(state.clone().keep_provider_keys_current());

    let (poison_sender, poison_receiver) = oneshot::channel::<()>();
    let poison_monitor = tokio::spawn(async move {
        loop {
            if monitor_health.status() == PersistenceStatus::Poisoned
                || !monitor_state.mutations_healthy()
            {
                telemetry::metrics().set_readiness(Component::Service, false);
                telemetry::log(Level::Error, "service-poisoned", &[]);
                let _ = poison_sender.send(());
                return;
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

    let (lock_sender, lock_receiver) = oneshot::channel::<()>();
    let lock_monitor = tokio::spawn(async move {
        let mut previous = ProcessLockCheck::Held;
        loop {
            tokio::time::sleep(PROCESS_LOCK_CHECK_INTERVAL).await;
            let found = process_lock.check().await;
            if found != previous {
                telemetry::log(
                    match found {
                        ProcessLockCheck::Held => Level::Info,
                        ProcessLockCheck::Unreachable => Level::Warn,
                        ProcessLockCheck::Taken => Level::Error,
                    },
                    "process-lock-changed",
                    &[("held", Value::from(found == ProcessLockCheck::Held))],
                );
                previous = found;
            }
            // Another process may commit now, so what this one holds in memory is no longer
            // known to be current.
            if found == ProcessLockCheck::Taken {
                let _ = lock_sender.send(());
                return;
            }
        }
    });

    let stop_reason =
        wait_for_stop(poison_receiver, clock_receiver, lock_receiver, &mut server).await;
    accepting.store(false, Ordering::Release);
    telemetry::metrics().set_readiness(Component::Accepting, false);
    let shutdown_started = Instant::now();
    let shutdown_deadline = tokio::time::Instant::now() + runtime.shutdown_grace;
    provider_keys.abort();
    let _ = provider_keys.await;
    state.close_mutations();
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
    let mut outcome = match stop_reason {
        Ok(StopReason::ServerFinished) => Err("HTTP server stopped unexpectedly"),
        Ok(StopReason::ServerFailed) => Err("HTTP server failed"),
        stop_reason => {
            let _ = shutdown_sender.send(());
            match tokio::time::timeout_at(shutdown_deadline, &mut server).await {
                Ok(Ok(Ok(()))) => match stop_reason {
                    Ok(StopReason::Signal) => Ok(()),
                    Ok(StopReason::Poisoned) => {
                        Err("durable service became poisoned; restart required")
                    }
                    Ok(StopReason::ClockStepped) => {
                        Err("wall clock stepped beyond tolerance; restart required")
                    }
                    Ok(StopReason::LockTaken) => {
                        Err("another process took this operator's records; restart required")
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
    if tokio::time::timeout_at(shutdown_deadline, state.drain_mutations())
        .await
        .is_err()
    {
        outcome = Err("graceful mutation drain deadline exceeded");
    } else if !state.mutations_healthy() {
        outcome = Err("mutation supervisor failed; restart required");
    }
    database_probe.abort();
    let _ = database_probe.await;
    poison_monitor.abort();
    let _ = poison_monitor.await;
    clock_monitor.abort();
    let _ = clock_monitor.await;
    close_store_bounded(&close_store).await;
    // Last: a successor may start once the lock's session has ended.
    lock_monitor.abort();
    let _ = lock_monitor.await;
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

/// Close both database pools, but never wait past [`STORE_CLOSE_TIMEOUT`]. SQLx waits for every
/// checked-out connection and its return ping, and a black-holed database network answers
/// neither until TCP retransmission gives up (minutes). The process exits regardless; the
/// server reclaims abandoned sessions through its own timeouts.
async fn close_store_bounded(store: &PostgresStore) {
    if tokio::time::timeout(STORE_CLOSE_TIMEOUT, store.close())
        .await
        .is_err()
    {
        telemetry::log(
            Level::Warn,
            "database-close-timed-out",
            &[(
                "timeout_ms",
                Value::from(STORE_CLOSE_TIMEOUT.as_millis() as u64),
            )],
        );
    }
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

async fn readiness_response(
    readiness: Readiness,
    persistence: PersistenceStatus,
) -> (StatusCode, Json<Value>) {
    if probe_ready(&readiness, persistence) {
        (StatusCode::OK, Json(json!({"status": "ready"})))
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"status": "not-ready"})),
        )
    }
}

fn probe_ready(readiness: &Readiness, persistence: PersistenceStatus) -> bool {
    readiness.accepting.load(Ordering::Acquire)
        && persistence != PersistenceStatus::Poisoned
        && readiness.database_healthy.load(Ordering::Acquire)
        && readiness.clock_healthy.load(Ordering::Acquire)
}

async fn wait_for_stop(
    mut poison_receiver: oneshot::Receiver<()>,
    mut clock_receiver: oneshot::Receiver<()>,
    mut lock_receiver: oneshot::Receiver<()>,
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
        lock = &mut lock_receiver => lock
            .map(|()| StopReason::LockTaken)
            .map_err(|_| "process lock monitor stopped unexpectedly"),
        server_result = server => Ok(match server_result {
            Ok(Ok(())) => StopReason::ServerFinished,
            Ok(Err(_)) | Err(_) => StopReason::ServerFailed,
        }),
    }
}

/// Serve HTTP/1.1 like `axum::serve`, with keep-alive enabled and hyper's header-read timer armed.
/// `header_read_timeout` bounds both stalled request heads and idle keep-alive waits so sockets
/// cannot linger indefinitely. On shutdown the listener stops accepting, every connection is asked
/// to finish its in-flight request and close, and this returns once all connections are gone (the
/// caller bounds that wait).
async fn serve_http(
    listener: tokio::net::TcpListener,
    app: axum::Router,
    header_read_timeout: Duration,
    shutdown: oneshot::Receiver<()>,
) -> Result<(), std::io::Error> {
    serve_http_bounded(
        listener,
        app,
        header_read_timeout,
        MAX_CONNECTIONS,
        shutdown,
    )
    .await
}

async fn serve_http_bounded(
    listener: tokio::net::TcpListener,
    app: axum::Router,
    header_read_timeout: Duration,
    max_connections: usize,
    shutdown: oneshot::Receiver<()>,
) -> Result<(), std::io::Error> {
    let (stop_sender, stop_receiver) = tokio::sync::watch::channel(());
    let mut connections = tokio::task::JoinSet::new();
    let mut shutdown = std::pin::pin!(shutdown);
    loop {
        let stream = tokio::select! {
            biased;
            _ = &mut shutdown => break,
            completed = connections.join_next(), if !connections.is_empty() => {
                if let Some(Err(error)) = completed {
                    return Err(std::io::Error::other(error));
                }
                continue;
            }
            accepted = listener.accept() => match accepted {
                Ok((stream, peer)) => (stream, peer),
                Err(_) => {
                    tokio::select! {
                        _ = &mut shutdown => break,
                        _ = tokio::time::sleep(Duration::from_millis(50)) => {}
                    }
                    continue;
                }
            },
        };
        if connections.len() >= max_connections {
            drop(stream);
            continue;
        }
        let (stream, peer) = stream;
        // The connection peer, for per-client limits on unauthenticated routes.
        let service = hyper_util::service::TowerToHyperService::new(
            app.clone()
                .layer(axum::Extension(ratahq_api::peer::PeerAddress(peer))),
        );
        let mut stop = stop_receiver.clone();
        connections.spawn(async move {
            let mut builder = hyper::server::conn::http1::Builder::new();
            builder
                .keep_alive(true)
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
        });
    }
    drop(listener);
    let _ = stop_sender.send(());
    while let Some(completed) = connections.join_next().await {
        completed.map_err(std::io::Error::other)?;
    }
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
        }
    }

    #[tokio::test]
    async fn remediation_sec_05_holding_work_lock_does_not_fail_readiness() {
        let work = Arc::new(Mutex::new(()));
        let held = Arc::clone(&work);
        let guard = held.lock().await;
        let started = Instant::now();
        let (status, Json(body)) =
            readiness_response(healthy_readiness(), PersistenceStatus::Ready).await;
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
            ("shutdown", false, true, true, PersistenceStatus::Ready),
            ("database", true, false, true, PersistenceStatus::Ready),
            ("clock", true, true, false, PersistenceStatus::Ready),
            ("poison", true, true, true, PersistenceStatus::Poisoned),
        ];
        for (label, accepting, database, clock, persistence) in cases {
            let readiness = Readiness {
                accepting: flag(accepting),
                database_healthy: flag(database),
                clock_healthy: flag(clock),
            };
            let started = Instant::now();
            let (status, Json(body)) = readiness_response(readiness, persistence).await;
            assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE, "{label}: {body}");
            assert_eq!(body["status"], "not-ready", "{label}");
            assert!(started.elapsed() < Duration::from_millis(50));
        }
    }

    /// Readiness consumes one coherent lifecycle sample, never two independent flags.
    #[tokio::test]
    async fn remediation_sec_05_in_flight_commit_is_not_terminal_poison() {
        for (persistence, expected) in [
            (PersistenceStatus::Ready, StatusCode::OK),
            (PersistenceStatus::Committing, StatusCode::OK),
            (PersistenceStatus::Poisoned, StatusCode::SERVICE_UNAVAILABLE),
        ] {
            let (status, _) = readiness_response(healthy_readiness(), persistence).await;
            assert_eq!(status, expected);
        }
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
        let (status, _) = readiness_response(healthy_readiness(), PersistenceStatus::Ready).await;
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
        let (_lock_sender, lock_receiver) = oneshot::channel();
        let mut server = tokio::spawn(async { Ok(()) });

        assert_eq!(
            wait_for_stop(poison_receiver, clock_receiver, lock_receiver, &mut server).await,
            Ok(StopReason::ServerFinished)
        );
    }

    #[tokio::test]
    async fn clock_step_stops_the_process_before_server_completion() {
        let (_poison_sender, poison_receiver) = oneshot::channel();
        let (clock_sender, clock_receiver) = oneshot::channel();
        let (_lock_sender, lock_receiver) = oneshot::channel();
        let mut server = tokio::spawn(async {
            tokio::time::sleep(Duration::from_secs(30)).await;
            Ok(())
        });
        clock_sender.send(()).unwrap_or(());

        assert_eq!(
            wait_for_stop(poison_receiver, clock_receiver, lock_receiver, &mut server).await,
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

    #[test]
    fn seed_mode_accepts_optional_bootstrap_summary_flag() {
        let file_only = parse_mode(&[
            "seed".to_owned(),
            "--file".to_owned(),
            "/tmp/seed.json".to_owned(),
        ]);
        assert_eq!(
            file_only,
            Ok(Mode::Seed(seed::SeedOptions {
                file: std::path::PathBuf::from("/tmp/seed.json"),
                bootstrap_summary: None,
            }))
        );

        let with_summary = parse_mode(&[
            "seed".to_owned(),
            "--file".to_owned(),
            "/tmp/seed.json".to_owned(),
            "--bootstrap-summary".to_owned(),
            "/tmp/bootstrap-summary.json".to_owned(),
        ]);
        assert_eq!(
            with_summary,
            Ok(Mode::Seed(seed::SeedOptions {
                file: std::path::PathBuf::from("/tmp/seed.json"),
                bootstrap_summary: Some(std::path::PathBuf::from("/tmp/bootstrap-summary.json")),
            }))
        );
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

        // Keep-alive is on, so one connection serves multiple sequential requests without forcing
        // `Connection: close`, and still closes cleanly once the idle header-read timer elapses.
        let (elapsed, response) = tokio::task::spawn_blocking(move || {
            exchange_raw(
                address,
                b"GET / HTTP/1.1\r\nHost: test\r\n\r\nGET / HTTP/1.1\r\nHost: test\r\n\r\n",
            )
        })
        .await
        .unwrap();
        assert!(
            elapsed < Duration::from_secs(5),
            "idle keep-alive connection stayed open for {elapsed:?}"
        );
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
        assert_eq!(response.matches("HTTP/1.1 200 OK").count(), 2, "{response}");
        assert!(
            !response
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

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[allow(clippy::unwrap_used, clippy::expect_used)]
    async fn server_bounds_connections_and_reuses_completed_capacity() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let entered = Arc::new(tokio::sync::Semaphore::new(0));
        let release = Arc::new(tokio::sync::Semaphore::new(0));
        let app = axum::Router::new().route(
            "/",
            get({
                let entered = Arc::clone(&entered);
                let release = Arc::clone(&release);
                move || {
                    let entered = Arc::clone(&entered);
                    let release = Arc::clone(&release);
                    async move {
                        entered.add_permits(1);
                        release.acquire().await.unwrap().forget();
                        "ok"
                    }
                }
            }),
        );
        let (shutdown, receiver) = oneshot::channel();
        let server = tokio::spawn(serve_http_bounded(
            listener,
            app,
            HEADER_READ_TIMEOUT,
            1,
            receiver,
        ));
        let first = tokio::task::spawn_blocking(move || {
            exchange_raw(
                address,
                b"GET / HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n",
            )
        });
        tokio::time::timeout(Duration::from_secs(5), entered.acquire())
            .await
            .unwrap()
            .unwrap()
            .forget();
        let excess = tokio::task::spawn_blocking(move || {
            exchange_raw(
                address,
                b"GET / HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n",
            )
        });
        let (_, response) = tokio::time::timeout(Duration::from_secs(5), excess)
            .await
            .unwrap()
            .unwrap();
        assert!(
            response.is_empty(),
            "over-capacity connection was served: {response}"
        );
        release.add_permits(1);
        let (_, response) = first.await.unwrap();
        assert!(response.starts_with("HTTP/1.1 200 OK"));
        release.add_permits(1);
        // The client sees the first connection close just before the server counts it as finished,
        // and a connection that arrives in between is still over capacity. Such a refusal is empty
        // and never reaches the handler, so the released permit stays for the next try.
        let response = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let (_, response) = tokio::task::spawn_blocking(move || {
                    exchange_raw(
                        address,
                        b"GET / HTTP/1.1\r\nHost: test\r\nConnection: close\r\n\r\n",
                    )
                })
                .await
                .unwrap();
                if !response.is_empty() {
                    break response;
                }
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .expect("the completed connection's capacity was not reused");
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
        shutdown.send(()).unwrap();
        tokio::time::timeout(Duration::from_secs(5), server)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[allow(clippy::unwrap_used, clippy::expect_used)]
    async fn server_observes_connection_panics() {
        async fn panicking_handler() -> &'static str {
            panic!("connection task failure");
        }
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let app = axum::Router::new().route("/", get(panicking_handler));
        let (_shutdown, receiver) = oneshot::channel();
        let server = tokio::spawn(serve_http_bounded(
            listener,
            app,
            HEADER_READ_TIMEOUT,
            1,
            receiver,
        ));
        let request = tokio::task::spawn_blocking(move || {
            exchange_raw(address, b"GET / HTTP/1.1\r\nHost: test\r\n\r\n")
        });
        let result = tokio::time::timeout(Duration::from_secs(5), server)
            .await
            .unwrap()
            .unwrap();
        assert!(result.is_err(), "connection panic was not supervised");
        request.await.unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    #[allow(clippy::unwrap_used, clippy::expect_used)]
    async fn cancelling_server_drops_owned_connection_tasks() {
        struct Dropped(Option<oneshot::Sender<()>>);
        impl Drop for Dropped {
            fn drop(&mut self) {
                if let Some(sender) = self.0.take() {
                    let _ = sender.send(());
                }
            }
        }
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let entered = Arc::new(tokio::sync::Semaphore::new(0));
        let (dropped, observed) = oneshot::channel();
        let dropped = Arc::new(std::sync::Mutex::new(Some(dropped)));
        let app = axum::Router::new().route(
            "/",
            get({
                let entered = Arc::clone(&entered);
                move || {
                    let guard = Dropped(dropped.lock().unwrap().take());
                    let entered = Arc::clone(&entered);
                    async move {
                        let _guard = guard;
                        entered.add_permits(1);
                        std::future::pending::<&'static str>().await
                    }
                }
            }),
        );
        let (_shutdown, receiver) = oneshot::channel();
        let server = tokio::spawn(serve_http_bounded(
            listener,
            app,
            HEADER_READ_TIMEOUT,
            1,
            receiver,
        ));
        let request = tokio::task::spawn_blocking(move || {
            exchange_raw(address, b"GET / HTTP/1.1\r\nHost: test\r\n\r\n")
        });
        tokio::time::timeout(Duration::from_secs(5), entered.acquire())
            .await
            .unwrap()
            .unwrap()
            .forget();
        server.abort();
        assert!(server.await.unwrap_err().is_cancelled());
        tokio::time::timeout(Duration::from_secs(5), observed)
            .await
            .unwrap()
            .unwrap();
        request.await.unwrap();
    }
}
