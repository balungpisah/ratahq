//! Serves the built `/me` page and the routes behind it over loopback, for
//! `web/button-check/grants.mjs`, which presses the page's buttons against these real rules.

use std::io::Write as _;

use super::*;

/// Prints one JSON line saying where to connect, then serves until standard input closes. Only
/// that script asks for it; the workspace gate refuses ignored tests, so an ordinary run returns.
#[tokio::test(flavor = "multi_thread")]
async fn serve_the_account_page_when_asked() {
    if std::env::var_os("RATAHQ_SERVE_ACCOUNT_PAGE").is_none() {
        return;
    }
    let world = world().await;
    let (_, invitation) = &world.invitations[0];
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ready = json!({
        "origin": format!("http://{}", listener.local_addr().unwrap()),
        "callback": CALLBACK,
        "application": APP,
        "route": ROUTE,
        "invitation": invitation,
    });
    let app = world.app.clone();
    let server = tokio::spawn(async move { axum::serve(listener, app).await });
    // Past the test harness's output capture, which only `println!` goes through.
    writeln!(std::io::stdout(), "\nserving {ready}").unwrap();
    tokio::task::spawn_blocking(|| std::io::copy(&mut std::io::stdin(), &mut std::io::sink()))
        .await
        .unwrap()
        .unwrap();
    server.abort();
}
