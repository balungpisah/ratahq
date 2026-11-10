//! Bounded HTTP/1.1 server loop for the shell.
//!
//! Same shape as `ratahq-api`'s `serve_http_bounded` (a separate copy until the API side
//! settles a shared loop), plus the per-connection peer address the shell's rate limits key on, a
//! whole-request deadline, and a graceful-shutdown deadline:
//!
//! - hyper's header-read timer is armed, so a client that trickles headers is dropped.
//! - Keep-alive is off: every response carries `Connection: close` and each connection serves
//!   one request. hyper's header-read timer also bounds the idle wait for a next request, so a
//!   kept-alive connection would be closed after that timeout while a pooling proxy (Caddy keeps
//!   idle upstream connections longer) could still send on it and surface a 502.
//! - At most `max_connections` are served at once; excess connections are closed unserved.
//! - One connection (so one request) lives at most `request_timeout`; then it is dropped.
//! - On shutdown the listener stops accepting, in-flight requests may finish, and after
//!   `shutdown_grace` whatever is left is aborted.

use std::{future::Future, time::Duration};

use axum::{Router, extract::ConnectInfo, http::Request};

/// Server bounds. [`ServeLimits::for_upstream_timeout`] derives the production values.
#[derive(Clone, Copy, Debug)]
pub struct ServeLimits {
    pub header_read_timeout: Duration,
    pub max_connections: usize,
    pub request_timeout: Duration,
    pub shutdown_grace: Duration,
}

/// hyper arms this timer when a connection is accepted, so it also closes a connection on which
/// no request ever arrived. Browsers keep such an unused connection for reuse for up to 10 s
/// (Chrome's unused idle socket timeout), so a server timeout of exactly 10 s races the browser:
/// a request sent on a connection the shell is closing gets no response bytes at all and the
/// browser reports `ERR_EMPTY_RESPONSE`, with no shell request log line. Twice that window keeps
/// the slow-header bound while browsers retire unused connections first.
pub const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(20);
pub const MAX_CONNECTIONS: usize = 1024;
pub const SHUTDOWN_GRACE: Duration = Duration::from_secs(10);
/// Floor for the whole-request deadline.
const MIN_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// The slowest handler (the SSO callback) makes three sequential upstream calls (Discovery,
/// JWKS, token), each bounded by the upstream timeout; one more is headroom.
const UPSTREAM_CALLS_PER_REQUEST: u32 = 4;

impl ServeLimits {
    /// Production bounds for a given upstream (`RATAHQ_SHELL_HTTP_TIMEOUT_SECONDS`) timeout:
    /// the request deadline never cuts a handler that is still within its own upstream bounds.
    pub fn for_upstream_timeout(upstream: Duration) -> Self {
        Self {
            header_read_timeout: HEADER_READ_TIMEOUT,
            max_connections: MAX_CONNECTIONS,
            request_timeout: upstream
                .saturating_mul(UPSTREAM_CALLS_PER_REQUEST)
                .max(MIN_REQUEST_TIMEOUT),
            shutdown_grace: SHUTDOWN_GRACE,
        }
    }
}

/// How the server stopped after `shutdown` resolved.
#[derive(Debug, PartialEq, Eq)]
pub enum Stopped {
    /// Every in-flight connection finished within the grace period.
    Drained,
    /// The grace period ran out; this many connections were aborted.
    GraceExpired { aborted: usize },
}

/// Serve `app` on `listener` until `shutdown` resolves. Handlers see
/// `ConnectInfo<SocketAddr>` as under `into_make_service_with_connect_info`. A panicking
/// connection task fails the server, as in the API.
pub async fn serve_bounded<F>(
    listener: tokio::net::TcpListener,
    app: Router,
    limits: ServeLimits,
    shutdown: F,
) -> Result<Stopped, std::io::Error>
where
    F: Future<Output = ()>,
{
    let (stop_sender, stop_receiver) = tokio::sync::watch::channel(());
    let mut connections = tokio::task::JoinSet::new();
    let mut shutdown = std::pin::pin!(shutdown);
    loop {
        let (stream, peer) = tokio::select! {
            biased;
            () = &mut shutdown => break,
            completed = connections.join_next(), if !connections.is_empty() => {
                if let Some(Err(error)) = completed {
                    return Err(std::io::Error::other(error));
                }
                continue;
            }
            accepted = listener.accept() => match accepted {
                Ok(accepted) => accepted,
                Err(_) => {
                    tokio::select! {
                        () = &mut shutdown => break,
                        () = tokio::time::sleep(Duration::from_millis(50)) => {}
                    }
                    continue;
                }
            },
        };
        if connections.len() >= limits.max_connections {
            drop(stream);
            continue;
        }
        let service = tower::ServiceExt::map_request(
            app.clone(),
            move |mut request: Request<hyper::body::Incoming>| {
                request.extensions_mut().insert(ConnectInfo(peer));
                request
            },
        );
        let service = hyper_util::service::TowerToHyperService::new(service);
        let mut stop = stop_receiver.clone();
        connections.spawn(async move {
            let mut builder = hyper::server::conn::http1::Builder::new();
            builder
                .keep_alive(false)
                .timer(hyper_util::rt::TokioTimer::new())
                .header_read_timeout(limits.header_read_timeout);
            let connection =
                builder.serve_connection(hyper_util::rt::TokioIo::new(stream), service);
            let mut connection = std::pin::pin!(connection);
            let served = async {
                tokio::select! {
                    _ = connection.as_mut() => {}
                    _ = stop.changed() => {
                        connection.as_mut().graceful_shutdown();
                        let _ = connection.as_mut().await;
                    }
                }
            };
            // Past the deadline the connection is dropped, which closes the socket. Log it: an
            // in-flight request cut here leaves no `http-request` line of its own.
            if tokio::time::timeout(limits.request_timeout, served)
                .await
                .is_err()
            {
                crate::telemetry::log(
                    crate::telemetry::Level::Warn,
                    "connection-deadline-exceeded",
                    &[(
                        "deadline_ms",
                        serde_json::Value::from(
                            u64::try_from(limits.request_timeout.as_millis()).unwrap_or(u64::MAX),
                        ),
                    )],
                );
            }
        });
    }
    drop(listener);
    let _ = stop_sender.send(());
    let drain = async {
        while let Some(completed) = connections.join_next().await {
            completed.map_err(std::io::Error::other)?;
        }
        Ok::<(), std::io::Error>(())
    };
    match tokio::time::timeout(limits.shutdown_grace, drain).await {
        Ok(result) => result.map(|()| Stopped::Drained),
        Err(_) => {
            let aborted = connections.len();
            connections.shutdown().await;
            Ok(Stopped::GraceExpired { aborted })
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;
    use axum::routing::get;
    use std::{net::SocketAddr, sync::Arc};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        sync::{Semaphore, oneshot},
    };

    const GET: &[u8] = b"GET / HTTP/1.1\r\nHost: test\r\n\r\n";

    fn limits() -> ServeLimits {
        ServeLimits {
            header_read_timeout: Duration::from_secs(5),
            max_connections: 8,
            request_timeout: Duration::from_secs(5),
            shutdown_grace: Duration::from_secs(5),
        }
    }

    /// Send `request` (possibly partial) and read until the server closes.
    async fn exchange(address: SocketAddr, request: &[u8]) -> String {
        let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
        stream.write_all(request).await.unwrap();
        let mut response = Vec::new();
        let _ = tokio::time::timeout(Duration::from_secs(10), stream.read_to_end(&mut response))
            .await
            .expect("server never closed the connection");
        String::from_utf8_lossy(&response).into_owned()
    }

    async fn spawn(
        app: Router,
        limits: ServeLimits,
    ) -> (
        SocketAddr,
        oneshot::Sender<()>,
        tokio::task::JoinHandle<Result<Stopped, std::io::Error>>,
    ) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (shutdown, receiver) = oneshot::channel::<()>();
        let server = tokio::spawn(serve_bounded(listener, app, limits, async move {
            let _ = receiver.await;
        }));
        (address, shutdown, server)
    }

    /// A handler that signals entry and then waits for one `release` permit.
    fn gated(entered: &Arc<Semaphore>, release: &Arc<Semaphore>) -> Router {
        let entered = Arc::clone(entered);
        let release = Arc::clone(release);
        Router::new().route(
            "/",
            get(move || {
                let entered = Arc::clone(&entered);
                let release = Arc::clone(&release);
                async move {
                    entered.add_permits(1);
                    release.acquire().await.unwrap().forget();
                    "ok"
                }
            }),
        )
    }

    async fn wait_entered(entered: &Semaphore) {
        tokio::time::timeout(Duration::from_secs(5), entered.acquire())
            .await
            .unwrap()
            .unwrap()
            .forget();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn handlers_see_the_peer_and_responses_close_the_connection() {
        let app = Router::new().route(
            "/",
            get(|ConnectInfo(peer): ConnectInfo<SocketAddr>| async move { peer.ip().to_string() }),
        );
        let (address, shutdown, server) = spawn(app, limits()).await;
        let response = exchange(address, GET).await;
        assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
        assert!(
            response.to_ascii_lowercase().contains("connection: close"),
            "{response}"
        );
        assert!(response.ends_with("127.0.0.1"), "{response}");
        shutdown.send(()).unwrap();
        assert_eq!(server.await.unwrap().unwrap(), Stopped::Drained);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn slow_headers_are_cut_off() {
        let app = Router::new().route("/", get(|| async { "ok" }));
        let (address, shutdown, server) = spawn(
            app,
            ServeLimits {
                header_read_timeout: Duration::from_millis(300),
                ..limits()
            },
        )
        .await;
        let started = std::time::Instant::now();
        let response = exchange(address, b"GET / HTTP/1.1\r\nHost: te").await;
        assert!(!response.contains("200 OK"), "{response}");
        assert!(started.elapsed() < Duration::from_secs(5));
        shutdown.send(()).unwrap();
        server.await.unwrap().unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn excess_connections_are_closed_unserved() {
        let entered = Arc::new(Semaphore::new(0));
        let release = Arc::new(Semaphore::new(0));
        let (address, shutdown, server) = spawn(
            gated(&entered, &release),
            ServeLimits {
                max_connections: 1,
                ..limits()
            },
        )
        .await;
        let first = tokio::spawn(async move { exchange(address, GET).await });
        wait_entered(&entered).await;
        let excess = exchange(address, GET).await;
        assert!(
            excess.is_empty(),
            "over-capacity connection was served: {excess}"
        );
        release.add_permits(1);
        assert!(first.await.unwrap().starts_with("HTTP/1.1 200 OK"));
        release.add_permits(1);
        // The slot is freed when the accept loop reaps the finished connection task, which can
        // happen just after the client sees the first connection close. Until then a new
        // connection is still over capacity, so retry until the freed slot serves it.
        let freed = tokio::time::timeout(Duration::from_secs(5), async {
            loop {
                let response = exchange(address, GET).await;
                if !response.is_empty() {
                    return response;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        })
        .await
        .expect("the released connection slot was never reused");
        assert!(freed.starts_with("HTTP/1.1 200 OK"), "{freed}");
        shutdown.send(()).unwrap();
        server.await.unwrap().unwrap();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_request_past_its_deadline_is_dropped() {
        let entered = Arc::new(Semaphore::new(0));
        let release = Arc::new(Semaphore::new(0));
        let (address, shutdown, server) = spawn(
            gated(&entered, &release),
            ServeLimits {
                request_timeout: Duration::from_millis(300),
                ..limits()
            },
        )
        .await;
        let started = std::time::Instant::now();
        let response = exchange(address, GET).await;
        assert!(response.is_empty(), "{response}");
        assert!(started.elapsed() < Duration::from_secs(5));
        shutdown.send(()).unwrap();
        assert_eq!(server.await.unwrap().unwrap(), Stopped::Drained);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn shutdown_lets_in_flight_requests_finish() {
        let entered = Arc::new(Semaphore::new(0));
        let release = Arc::new(Semaphore::new(0));
        let (address, shutdown, server) = spawn(gated(&entered, &release), limits()).await;
        let request = tokio::spawn(async move { exchange(address, GET).await });
        wait_entered(&entered).await;
        shutdown.send(()).unwrap();
        // The loop has seen the shutdown once it drops the listener: a new connection is refused.
        tokio::time::timeout(Duration::from_secs(5), async {
            while tokio::net::TcpStream::connect(address).await.is_ok() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .expect("the listener was never closed after shutdown");
        assert!(
            !server.is_finished(),
            "server stopped before the request finished"
        );
        release.add_permits(1);
        assert!(request.await.unwrap().starts_with("HTTP/1.1 200 OK"));
        assert_eq!(server.await.unwrap().unwrap(), Stopped::Drained);
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn shutdown_aborts_what_outlives_the_grace() {
        let entered = Arc::new(Semaphore::new(0));
        let release = Arc::new(Semaphore::new(0));
        let (address, shutdown, server) = spawn(
            gated(&entered, &release),
            ServeLimits {
                shutdown_grace: Duration::from_millis(200),
                ..limits()
            },
        )
        .await;
        let request = tokio::spawn(async move { exchange(address, GET).await });
        wait_entered(&entered).await;
        shutdown.send(()).unwrap();
        let stopped = tokio::time::timeout(Duration::from_secs(3), server)
            .await
            .expect("shutdown grace was not enforced")
            .unwrap()
            .unwrap();
        assert_eq!(stopped, Stopped::GraceExpired { aborted: 1 });
        assert!(request.await.unwrap().is_empty());
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn server_observes_connection_panics() {
        async fn panicking_handler() -> &'static str {
            panic!("connection task failure");
        }
        let app = Router::new().route("/", get(panicking_handler));
        let (address, _shutdown, server) = spawn(app, limits()).await;
        let request = tokio::spawn(async move { exchange(address, GET).await });
        let result = tokio::time::timeout(Duration::from_secs(5), server)
            .await
            .unwrap()
            .unwrap();
        assert!(result.is_err(), "connection panic was not supervised");
        request.await.unwrap();
    }

    /// A browser may hold an unused connection for up to 10 s before sending on it. With the
    /// production header timeout, such a connection is still served, not closed empty.
    #[tokio::test]
    async fn a_connection_idle_past_the_browser_reuse_window_is_still_served() {
        assert!(HEADER_READ_TIMEOUT > Duration::from_secs(10));
        let app = Router::new().route("/", get(|| async { "ok" }));
        let production = ServeLimits::for_upstream_timeout(Duration::from_secs(10));
        let (address, shutdown, server) = spawn(app, production).await;
        let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
        tokio::time::sleep(Duration::from_millis(10_500)).await;
        stream.write_all(GET).await.unwrap();
        let mut response = Vec::new();
        let _ = tokio::time::timeout(Duration::from_secs(10), stream.read_to_end(&mut response))
            .await
            .expect("server never closed the connection");
        let response = String::from_utf8_lossy(&response);
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");
        let _ = shutdown.send(());
        server.await.unwrap().unwrap();
    }

    #[test]
    fn request_deadline_covers_the_slowest_handler() {
        let default = ServeLimits::for_upstream_timeout(Duration::from_secs(10));
        assert_eq!(default.request_timeout, Duration::from_secs(40));
        let floor = ServeLimits::for_upstream_timeout(Duration::from_secs(1));
        assert_eq!(floor.request_timeout, MIN_REQUEST_TIMEOUT);
        let max = ServeLimits::for_upstream_timeout(Duration::from_secs(120));
        assert_eq!(max.request_timeout, Duration::from_secs(480));
        assert_eq!(default.header_read_timeout, HEADER_READ_TIMEOUT);
        assert_eq!(default.max_connections, MAX_CONNECTIONS);
    }
}
