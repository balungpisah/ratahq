//! Localhost operator entry point for the RataHQ HTTP shell.
//!
//! # Deliberate limits
//!
//! - **Localhost only by default.** The listener binds `127.0.0.1` and the address is a
//!   constant in this file. Binding anywhere else is an explicit operator edit to this
//!   source, not a configuration flag — because the token gate below is not an
//!   authentication stack, and exposing this process beyond the loopback interface would be
//!   a security decision disguised as an environment variable.
//! - **In-memory store.** [`InMemoryStore`] is process-local and loses everything on exit.
//!   This binary makes no durability claim.
//! - **Interim token gate.** `RATAHQ_OPERATOR_TOKEN` is one shared secret with no identity,
//!   expiry or rotation. See the crate docs; it must be replaced before any non-local
//!   deployment.
//!
//! Environment:
//! - `RATAHQ_OPERATOR_TOKEN` (required, at least 16 bytes) — the bearer token.
//! - `RATAHQ_API_PORT` (optional, default 8791) — the loopback port.

use std::{net::Ipv4Addr, process::ExitCode, sync::Arc};

use ratahq_api::{AppState, MIN_OPERATOR_TOKEN_BYTES, router};
use ratahq_store::InMemoryStore;

/// The only interface this binary binds. Deliberately not configurable; see the module docs.
const BIND_ADDRESS: Ipv4Addr = Ipv4Addr::LOCALHOST;
const DEFAULT_PORT: u16 = 8791;

#[tokio::main]
async fn main() -> ExitCode {
    match serve().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("ratahq-api refused to start: {message}");
            ExitCode::FAILURE
        }
    }
}

async fn serve() -> Result<(), String> {
    let token = operator_token()?;
    let port = port()?;

    let state = AppState::new(Arc::new(InMemoryStore::new()), token)
        .map_err(|error| format!("refused to start: {error}"))?;
    let listener = tokio::net::TcpListener::bind((BIND_ADDRESS, port))
        .await
        .map_err(|error| format!("could not bind {BIND_ADDRESS}:{port}: {error}"))?;
    println!("ratahq-api listening on http://{BIND_ADDRESS}:{port} (in-memory store)");
    axum::serve(listener, router(state))
        .with_graceful_shutdown(async {
            // In-flight requests finish before the process exits; with a transactional
            // backend this is what keeps a shutdown from becoming a commit-ambiguity.
            let _ = tokio::signal::ctrl_c().await;
        })
        .await
        .map_err(|error| format!("server stopped: {error}"))
}

/// Fail-closed startup: no token, or a token short enough to be an accident, is a refusal
/// rather than a default.
fn operator_token() -> Result<String, String> {
    let token = std::env::var("RATAHQ_OPERATOR_TOKEN").map_err(|_| {
        "RATAHQ_OPERATOR_TOKEN is unset; this shell has no anonymous mode".to_owned()
    })?;
    if token.len() < MIN_OPERATOR_TOKEN_BYTES {
        return Err(format!(
            "RATAHQ_OPERATOR_TOKEN is {} bytes; at least {MIN_OPERATOR_TOKEN_BYTES} are required",
            token.len()
        ));
    }
    Ok(token)
}

fn port() -> Result<u16, String> {
    match std::env::var("RATAHQ_API_PORT") {
        Err(_) => Ok(DEFAULT_PORT),
        Ok(value) => value
            .parse()
            .map_err(|_| format!("RATAHQ_API_PORT {value:?} is not a port number")),
    }
}
