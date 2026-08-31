//! Production Consumer Path v1 process boundary.
//!
//! `--migrate-only` applies PostgreSQL migrations without opening a listener. Normal startup
//! uses a migration-free connection, restores the owning service, completes the exact approved
//! genesis, durably installs the configured management authority, and only then becomes ready.
//! No operator token or maintenance capability enters HTTP state.

mod runtime_config;

use std::{
    process::ExitCode,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{Json, http::StatusCode, routing::get};
use ratahq_api::consumer::{ConsumerAppState, consumer_router_with_limit};
use ratahq_service::PersistedService;
use ratahq_store_postgres::PostgresStore;
use ratahq_tenancy::domain::UnixSeconds;
use serde_json::{Value, json};
use tokio::sync::Mutex;
use tokio::sync::oneshot;

use runtime_config::{LoadedRuntime, database_url_from_environment, load_from_environment};

enum Mode {
    Serve,
    MigrateOnly,
}

#[derive(Debug, Eq, PartialEq)]
enum StopReason {
    Signal,
    Poisoned,
    ServerFinished,
    ServerFailed,
}

#[derive(Clone)]
struct Readiness {
    accepting: Arc<AtomicBool>,
    database_healthy: Arc<AtomicBool>,
    service: Arc<Mutex<PersistedService<PostgresStore>>>,
}

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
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
    }
}

fn mode() -> Result<Mode, &'static str> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.as_slice() {
        [] => Ok(Mode::Serve),
        [value] if value == "serve" => Ok(Mode::Serve),
        [value] if value == "--migrate-only" || value == "migrate-only" => Ok(Mode::MigrateOnly),
        _ => Err("usage: ratahq-api [serve|--migrate-only]"),
    }
}

async fn migrate(database_url: &str) -> Result<(), &'static str> {
    PostgresStore::migrate(database_url)
        .await
        .map_err(|_| "database migration failed")?;
    println!("ratahq-api migrations complete");
    Ok(())
}

async fn serve(runtime: LoadedRuntime) -> Result<(), &'static str> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "system clock is before the Unix epoch")?
        .as_secs();
    let store = PostgresStore::connect_runtime(&runtime.database_url)
        .await
        .map_err(|_| "runtime database connection or migration verification failed")?;
    tokio::time::timeout(
        std::time::Duration::from_secs(5),
        store.check_runtime_readiness(),
    )
    .await
    .map_err(|_| "runtime database readiness verification timed out")?
    .map_err(|_| "runtime database readiness verification failed")?;
    let close_store = store.clone();

    let mut service = PersistedService::start(runtime.service_config, store)
        .await
        .map_err(|_| "durable service restore failed")?;
    service
        .genesis(
            runtime.genesis_plan,
            runtime.genesis_attempt,
            UnixSeconds(now),
        )
        .await
        .map_err(|_| "durable genesis failed")?;
    service
        .commit(move |owner| {
            owner.install_initial_management_authority(runtime.management_bootstrap)
        })
        .await
        .map_err(|_| "management bootstrap failed")?;

    let state = ConsumerAppState::new(service, &runtime.public_issuer)
        .map_err(|_| "configured public issuer is invalid")?;
    let accepting = Arc::new(AtomicBool::new(false));
    let database_healthy = Arc::new(AtomicBool::new(false));
    let poison_service = Arc::clone(state.shared_service());
    let readiness = Readiness {
        accepting: Arc::clone(&accepting),
        database_healthy: Arc::clone(&database_healthy),
        service: Arc::clone(state.shared_service()),
    };
    let app = consumer_router_with_limit(state, runtime.max_request_bytes)
        .map_err(|_| "configured request limit is invalid")?
        .route("/healthz", get(health))
        .route(
            "/readyz",
            get(move || readiness_response(readiness.clone())),
        );

    let listener = tokio::net::TcpListener::bind(runtime.listen_address)
        .await
        .map_err(|_| "listener bind failed")?;
    let probe_store = close_store.clone();
    let probe_health = Arc::clone(&database_healthy);
    let database_probe = tokio::spawn(async move {
        loop {
            let healthy = tokio::time::timeout(
                std::time::Duration::from_secs(5),
                probe_store.check_runtime_readiness(),
            )
            .await
            .is_ok_and(|result| result.is_ok());
            probe_health.store(healthy, Ordering::Release);
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
        }
    });
    wait_for_database_health(&database_healthy).await?;
    accepting.store(true, Ordering::Release);
    println!("ratahq-api listening on {}", runtime.listen_address);

    let (shutdown_sender, shutdown_receiver) = oneshot::channel::<()>();
    let mut server = tokio::spawn(async move {
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                let _ = shutdown_receiver.await;
            })
            .await
    });

    let (poison_sender, poison_receiver) = oneshot::channel::<()>();
    let poison_monitor = tokio::spawn(async move {
        loop {
            match poison_service.try_lock() {
                Ok(service) if service.is_poisoned() => {
                    let _ = poison_sender.send(());
                    return;
                }
                Ok(_) | Err(_) => {}
            }
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
    });

    let stop_reason = wait_for_stop(poison_receiver, &mut server).await;
    accepting.store(false, Ordering::Release);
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
    close_store.close().await;
    outcome
}

async fn health() -> Json<Value> {
    Json(json!({"status": "live"}))
}

async fn readiness_response(readiness: Readiness) -> (StatusCode, Json<Value>) {
    let healthy = if readiness.accepting.load(Ordering::Acquire) {
        let service_healthy = readiness
            .service
            .try_lock()
            .is_ok_and(|service| !service.is_poisoned());
        service_healthy && readiness.database_healthy.load(Ordering::Acquire)
    } else {
        false
    };
    if healthy {
        (StatusCode::OK, Json(json!({"status": "ready"})))
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"status": "not-ready"})),
        )
    }
}

async fn wait_for_stop(
    mut poison_receiver: oneshot::Receiver<()>,
    server: &mut tokio::task::JoinHandle<Result<(), std::io::Error>>,
) -> Result<StopReason, &'static str> {
    tokio::select! {
        signal = wait_for_shutdown() => signal.map(|()| StopReason::Signal),
        poison = &mut poison_receiver => poison
            .map(|()| StopReason::Poisoned)
            .map_err(|_| "service poison monitor stopped unexpectedly"),
        server_result = server => Ok(match server_result {
            Ok(Ok(())) => StopReason::ServerFinished,
            Ok(Err(_)) | Err(_) => StopReason::ServerFailed,
        }),
    }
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

    #[tokio::test]
    async fn completed_server_task_wins_the_stop_arbiter() {
        let (_poison_sender, poison_receiver) = oneshot::channel();
        let mut server = tokio::spawn(async { Ok(()) });

        assert_eq!(
            wait_for_stop(poison_receiver, &mut server).await,
            Ok(StopReason::ServerFinished)
        );
    }
}
