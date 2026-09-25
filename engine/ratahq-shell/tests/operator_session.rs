//! Operator session login against a shell whose management origin is unroutable.
//!
//! Reads never touch upstream, so they assert full bodies. Mutations run
//! through the gate and then fail at the dead upstream with 502
//! `upstream-unavailable`, which proves the gate passed without a mock.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{net::SocketAddr, time::Duration};

use ratahq_consumer_client::Credential;
use ratahq_shell::{
    app::{ShellState, build_router},
    config::{DemoRoutes, ShellConfig},
};
use reqwest::header::HeaderMap;

const TOKEN: &str = "operator-session-test-token-5678";
const DEAD_UPSTREAM: &str = "http://127.0.0.1:1";

async fn spawn_shell(management: Option<String>) -> String {
    let credential = Credential::generate("client-one", "key-one").unwrap();
    let public = credential.public().unwrap();
    let operator_token = management.as_ref().map(|_| TOKEN.as_bytes().to_vec());
    let contribution_credential = management
        .as_ref()
        .map(|_| Credential::generate("client-contribution", "key-contribution").unwrap());
    let config = ShellConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        base_url: DEAD_UPSTREAM.to_owned(),
        token_audience: "https://ratahq.internal/api/v1/token".to_owned(),
        credential,
        client_id: public.client_id,
        key_id: public.key_id,
        management_base_url: management,
        operator_token,
        contribution_credential,
        http_timeout: Duration::from_secs(3),
        oidc: None,
    };
    let state = tokio::task::spawn_blocking(move || {
        ShellState::from_config_with(&config, DemoRoutes::Disabled)
    })
    .await
    .unwrap()
    .unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr: SocketAddr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(
            listener,
            build_router(state).into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
        .unwrap();
    });
    format!("http://{addr}")
}

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap()
}

/// `name=value` pair of the first `Set-Cookie` response header.
fn session_pair(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .next()
        .and_then(|value| value.to_str().ok())
        .and_then(|cookie| cookie.split(';').next())
        .map(str::to_owned)
}

async fn login(shell: &str, token: &str) -> (u16, HeaderMap, serde_json::Value) {
    let response = client()
        .post(format!("{shell}/operator/session"))
        .json(&serde_json::json!({"token": token}))
        .send()
        .await
        .unwrap();
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    (status, headers, response.json().await.unwrap())
}

#[tokio::test]
async fn login_sets_session_cookie_with_flags() {
    let shell = spawn_shell(Some(DEAD_UPSTREAM.to_owned())).await;
    let (status, headers, body) = login(&shell, TOKEN).await;
    assert_eq!(status, 200, "{body}");
    let csrf = body["csrf_token"].as_str().unwrap();
    assert!(!csrf.is_empty());
    let set_cookie = headers
        .get(reqwest::header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(
        set_cookie.starts_with("ratahq-operator-session="),
        "{set_cookie}"
    );
    assert!(set_cookie.contains("Path=/operator"), "{set_cookie}");
    assert!(set_cookie.contains("Secure"), "{set_cookie}");
    assert!(set_cookie.contains("HttpOnly"), "{set_cookie}");
    assert!(set_cookie.contains("SameSite=Strict"), "{set_cookie}");
    assert!(set_cookie.contains("Max-Age=43200"), "{set_cookie}");
    assert!(!set_cookie.contains(TOKEN));
}

#[tokio::test]
async fn login_rejects_wrong_token() {
    let shell = spawn_shell(Some(DEAD_UPSTREAM.to_owned())).await;
    let (status, headers, body) = login(&shell, "wrong-token-value-0000").await;
    assert_eq!(status, 401, "{body}");
    assert_eq!(body["code"], "invalid-token");
    assert!(headers.get(reqwest::header::SET_COOKIE).is_none());
}

#[tokio::test]
async fn login_rejects_malformed_body() {
    let shell = spawn_shell(Some(DEAD_UPSTREAM.to_owned())).await;
    let response = client()
        .post(format!("{shell}/operator/session"))
        .json(&serde_json::json!({"token": TOKEN, "extra": true}))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 400);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["code"], "malformed-request");
}

#[tokio::test]
async fn session_endpoints_are_not_found_without_the_role() {
    let shell = spawn_shell(None).await;
    let (status, _, body) = login(&shell, TOKEN).await;
    assert_eq!(status, 404, "{body}");
    assert_eq!(body["code"], "not-found");
    let response = client()
        .get(format!("{shell}/operator/session"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 404);
    let response = client()
        .delete(format!("{shell}/operator/session"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 404);
}

#[tokio::test]
async fn session_cookie_opens_read_endpoints() {
    let shell = spawn_shell(Some(DEAD_UPSTREAM.to_owned())).await;
    let (status, headers, _) = login(&shell, TOKEN).await;
    assert_eq!(status, 200);
    let cookie = session_pair(&headers).unwrap();
    for path in [
        "/operator/status",
        "/operator/activity",
        "/operator/operations",
    ] {
        let response = client()
            .get(format!("{shell}{path}"))
            .header(reqwest::header::COOKIE, &cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status().as_u16(), 200, "{path}");
    }
    let status_body: serde_json::Value = client()
        .get(format!("{shell}/operator/status"))
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(status_body["client_id"], "client-one");
}

#[tokio::test]
async fn bogus_cookie_is_unauthorized() {
    let shell = spawn_shell(Some(DEAD_UPSTREAM.to_owned())).await;
    let response = client()
        .get(format!("{shell}/operator/status"))
        .header(reqwest::header::COOKIE, "ratahq-operator-session=bogus")
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 401);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["code"], "invalid-token");
}

#[tokio::test]
async fn get_session_returns_csrf_for_live_cookie() {
    let shell = spawn_shell(Some(DEAD_UPSTREAM.to_owned())).await;
    let (status, headers, login_body) = login(&shell, TOKEN).await;
    assert_eq!(status, 200);
    let cookie = session_pair(&headers).unwrap();
    let response = client()
        .get(format!("{shell}/operator/session"))
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 200);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["csrf_token"], login_body["csrf_token"]);

    let naked = client()
        .get(format!("{shell}/operator/session"))
        .send()
        .await
        .unwrap();
    assert_eq!(naked.status().as_u16(), 401);
}

#[tokio::test]
async fn get_session_401_carries_sso_availability() {
    // OIDC is disabled in this harness: the flag reads false.
    let shell = spawn_shell(Some(DEAD_UPSTREAM.to_owned())).await;
    let response = client()
        .get(format!("{shell}/operator/session"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 401);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["code"], "invalid-token");
    assert_eq!(body["sso_available"], false);
}

#[tokio::test]
async fn mutation_requires_csrf_with_cookie() {
    let shell = spawn_shell(Some(DEAD_UPSTREAM.to_owned())).await;
    let (status, headers, login_body) = login(&shell, TOKEN).await;
    assert_eq!(status, 200);
    let cookie = session_pair(&headers).unwrap();
    let csrf = login_body["csrf_token"].as_str().unwrap();
    let onboard = serde_json::json!({
        "application_id": "app-one",
        "idempotency_key": "0123456789abcdef0123456789abcdef",
    });

    let naked = client()
        .post(format!("{shell}/operator/applications"))
        .header(reqwest::header::COOKIE, &cookie)
        .json(&onboard)
        .send()
        .await
        .unwrap();
    assert_eq!(naked.status().as_u16(), 403);
    let naked_body: serde_json::Value = naked.json().await.unwrap();
    assert_eq!(naked_body["code"], "access-denied");

    let wrong = client()
        .post(format!("{shell}/operator/applications"))
        .header(reqwest::header::COOKIE, &cookie)
        .header(
            "x-csrf-token",
            "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
        )
        .json(&onboard)
        .send()
        .await
        .unwrap();
    assert_eq!(wrong.status().as_u16(), 403);

    // Correct CSRF passes the gate; the dead upstream then fails closed.
    let passed = client()
        .post(format!("{shell}/operator/applications"))
        .header(reqwest::header::COOKIE, &cookie)
        .header("x-csrf-token", csrf)
        .json(&onboard)
        .send()
        .await
        .unwrap();
    assert_eq!(passed.status().as_u16(), 502);
    let passed_body: serde_json::Value = passed.json().await.unwrap();
    assert_eq!(passed_body["code"], "upstream-unavailable");
}

#[tokio::test]
async fn bearer_still_works_without_csrf() {
    let shell = spawn_shell(Some(DEAD_UPSTREAM.to_owned())).await;
    let response = client()
        .post(format!("{shell}/operator/applications"))
        .header("authorization", format!("Bearer {TOKEN}"))
        .json(&serde_json::json!({
            "application_id": "app-one",
            "idempotency_key": "0123456789abcdef0123456789abcdef",
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 502);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["code"], "upstream-unavailable");
}

#[tokio::test]
async fn logout_clears_and_invalidates() {
    let shell = spawn_shell(Some(DEAD_UPSTREAM.to_owned())).await;
    let (status, headers, _) = login(&shell, TOKEN).await;
    assert_eq!(status, 200);
    let cookie = session_pair(&headers).unwrap();
    let response = client()
        .delete(format!("{shell}/operator/session"))
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 200);
    let cleared = response
        .headers()
        .get(reqwest::header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(cleared.contains("Max-Age=0"), "{cleared}");

    let stale = client()
        .get(format!("{shell}/operator/status"))
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(stale.status().as_u16(), 401);
}

#[tokio::test]
async fn login_is_rate_limited() {
    let shell = spawn_shell(Some(DEAD_UPSTREAM.to_owned())).await;
    // Burst of 5 wrong logins passes the limiter (each 401s on the secret);
    // the 6th is refused before the secret is even compared.
    for _ in 0..5 {
        let (status, _, _) = login(&shell, "wrong-token-value-0000").await;
        assert_eq!(status, 401);
    }
    let (status, _, body) = login(&shell, "wrong-token-value-0000").await;
    assert_eq!(status, 429, "{body}");
    assert_eq!(body["code"], "operation-capacity-exhausted");
}
