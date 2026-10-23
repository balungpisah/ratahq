//! `ratahq-shell` binary: read env once, build upstream clients, serve.

use std::process::ExitCode;

use ratahq_shell::{
    app::{ShellState, build_router},
    config::{DemoRoutes, ShellConfig, TrustedProxy},
    serve::{ServeLimits, Stopped, serve_bounded},
    telemetry::{Level, log},
};
use serde_json::Value;

const HELP: &str = "\
ratahq-shell

Browser-facing RataHQ integration workbench and backend-for-frontend.

USAGE:
    ratahq-shell

OPTIONS:
    -h, --help       Print help
    -V, --version    Print version

Runtime configuration is read from RATAHQ_SHELL_* environment variables only
when the server is started. Help and version do not read credentials or contact
the upstream.";

#[tokio::main]
async fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    match arguments.as_slice() {
        [] => {}
        [argument] if argument == "--help" || argument == "-h" => {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        [argument] if argument == "--version" || argument == "-V" => {
            println!("ratahq-shell {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {
            eprintln!("ratahq-shell: unexpected command-line argument\n\n{HELP}");
            return ExitCode::from(2);
        }
    }

    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            log(
                Level::Error,
                "process-refused",
                &[("reason", Value::from(message))],
            );
            eprintln!("ratahq-shell refused: {message}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> Result<(), &'static str> {
    let config = ShellConfig::from_env().map_err(|error| {
        eprintln!("ratahq-shell configuration refused: {error}");
        "configuration is invalid"
    })?;
    let demo_routes = DemoRoutes::from_env().map_err(|error| {
        eprintln!("ratahq-shell configuration refused: {error}");
        "configuration is invalid"
    })?;
    let trusted_proxy = TrustedProxy::from_env().map_err(|error| {
        eprintln!("ratahq-shell configuration refused: {error}");
        "configuration is invalid"
    })?;
    let trusted_proxy_configured = trusted_proxy != TrustedProxy::None;
    let listen = config.listen;
    let limits = ServeLimits::for_upstream_timeout(config.http_timeout);
    let management_enabled = config.management_base_url.is_some();
    // A named trusted proxy uses initial `ToSocketAddrs` DNS resolution in
    // `TrustedProxies::new`: run only that branch on a blocking thread.
    let state = if matches!(&trusted_proxy, TrustedProxy::Host(_)) {
        tokio::task::spawn_blocking(move || {
            ShellState::from_config_full(&config, demo_routes, trusted_proxy)
        })
        .await
        .map_err(|_| "trusted proxy resolution thread failed")?
    } else {
        ShellState::from_config_full(&config, demo_routes, trusted_proxy)
    }
    .map_err(|error| {
        eprintln!("ratahq-shell startup refused: {error}");
        "startup is invalid"
    })?;
    log(
        Level::Info,
        "startup-begin",
        &[
            ("version", Value::from(env!("CARGO_PKG_VERSION"))),
            ("management_enabled", Value::from(management_enabled)),
            ("demo_routes_enabled", Value::from(demo_routes.is_enabled())),
            (
                "trusted_proxy_configured",
                Value::from(trusted_proxy_configured),
            ),
        ],
    );
    let alert_sampler = state.spawn_alert_sampler(ratahq_shell::console::ALERT_SAMPLE_PERIOD);
    let app = build_router(state);
    let listener = tokio::net::TcpListener::bind(listen)
        .await
        .map_err(|_| "listener bind failed")?;
    log(
        Level::Info,
        "listening",
        &[("listen_address", Value::from(listen.to_string()))],
    );
    println!("ratahq-shell listening on {listen}");
    let served = serve_bounded(listener, app, limits, shutdown_signal()).await;
    if let Some(sampler) = &alert_sampler {
        sampler.abort();
    }
    let stopped = served.map_err(|_| "HTTP server failed")?;
    let aborted = match stopped {
        Stopped::Drained => 0,
        Stopped::GraceExpired { aborted } => aborted,
    };
    log(
        Level::Info,
        "shutdown-complete",
        &[("aborted_connections", Value::from(aborted))],
    );
    Ok(())
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).ok();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {},
            _ = async {
                if let Some(signal) = terminate.as_mut() {
                    signal.recv().await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {},
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}
