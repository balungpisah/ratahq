//! Operator SSO against an in-process mock OpenID provider.
//!
//! The mock speaks Discovery, authorize, token exchange, and JWKS on loopback
//! and mints real RS256/HS256 ID tokens. Tests play the browser: they follow
//! the shell's login redirect to the mock authorize endpoint (which captures
//! the nonce and PKCE challenge the shell generated), then call the shell
//! callback with the mock-issued code. Every refusal below therefore proves
//! the shell's own checks rather than the provider's UI.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::{
    collections::{BTreeSet, HashMap, HashSet},
    net::SocketAddr,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use axum::{
    Form, Json, Router,
    extract::State as AxumState,
    http::{HeaderMap, StatusCode},
    routing::{get, post},
};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use hmac::{Hmac, Mac};
use ratahq_consumer_client::Credential;
use ratahq_shell::{
    app::{ShellState, build_router},
    config::{DemoRoutes, OidcConfig, ShellConfig, TrustedProxy},
};
use rsa::{RsaPrivateKey, pkcs1v15::SigningKey, traits::PublicKeyParts};
use sha2::{Digest, Sha256};
use signature::{SignatureEncoding, Signer};

const TOKEN: &str = "operator-oidc-test-token-9012";
const DEAD_UPSTREAM: &str = "http://127.0.0.1:1";
const CLIENT_ID: &str = "mock-client-id";
const CLIENT_SECRET: &[u8] = b"mock-client-secret-0123456789";
const REDIRECT: &str = "https://operator.example.test/operator/oidc/callback";
const SUBJECT: &str = "subject-alice";
const RSA_KID: &str = "mock-rsa-1";

fn now_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Alg {
    Rs256,
    Hs256,
}

#[derive(Default)]
struct Knobs {
    alg: Option<Alg>,
    nonce_override: Option<String>,
    aud_override: Option<String>,
    exp_offset_secs: Option<i64>,
    sub_override: Option<String>,
    corrupt_signature: bool,
    wrong_hmac_key: bool,
    rejected_codes: Vec<String>,
}

/// One browser visit: what the shell asked the provider for.
struct AuthRequest {
    nonce: String,
    challenge: String,
}

struct MockOp {
    issuer: String,
    rsa: RsaPrivateKey,
    knobs: Knobs,
    used_codes: Mutex<HashSet<String>>,
    issued: Mutex<HashMap<String, AuthRequest>>,
    code_counter: AtomicUsize,
    authorize_hits: AtomicUsize,
    jwks_hits: AtomicUsize,
}

/// One RSA key per test binary: keygen dominates suite time, and every mock
/// serves its own JWKS consistently from the shared key.
fn shared_rsa() -> &'static RsaPrivateKey {
    static KEY: OnceLock<RsaPrivateKey> = OnceLock::new();
    KEY.get_or_init(|| RsaPrivateKey::new(&mut rand::thread_rng(), 2048).unwrap())
}

impl MockOp {
    async fn spawn(knobs: Knobs) -> (String, Arc<Self>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr: SocketAddr = listener.local_addr().unwrap();
        let this = Arc::new(Self {
            issuer: format!("http://{addr}"),
            rsa: shared_rsa().clone(),
            knobs,
            used_codes: Mutex::new(HashSet::new()),
            issued: Mutex::new(HashMap::new()),
            code_counter: AtomicUsize::new(0),
            authorize_hits: AtomicUsize::new(0),
            jwks_hits: AtomicUsize::new(0),
        });
        let router = Router::new()
            .route("/.well-known/openid-configuration", get(discovery))
            .route("/authorize", get(authorize))
            .route("/token", post(token))
            .route("/jwks", get(jwks))
            .with_state(Arc::clone(&this));
        tokio::spawn(async move {
            axum::serve(listener, router.into_make_service())
                .await
                .unwrap();
        });
        let issuer = this.issuer.clone();
        (issuer, this)
    }

    fn alg(&self) -> Alg {
        self.knobs.alg.unwrap_or(Alg::Rs256)
    }

    fn mint(&self, nonce: &str) -> String {
        let now = now_seconds() as i64;
        let exp = now + self.knobs.exp_offset_secs.unwrap_or(300);
        let header = match self.alg() {
            Alg::Rs256 => serde_json::json!({"alg": "RS256", "kid": RSA_KID, "typ": "JWT"}),
            Alg::Hs256 => serde_json::json!({"alg": "HS256", "typ": "JWT"}),
        };
        let payload = serde_json::json!({
            "iss": self.issuer,
            "sub": self.knobs.sub_override.clone().unwrap_or_else(|| SUBJECT.to_owned()),
            "aud": self.knobs.aud_override.clone().unwrap_or_else(|| CLIENT_ID.to_owned()),
            "exp": exp,
            "iat": now,
            "nonce": self.knobs.nonce_override.clone().unwrap_or_else(|| nonce.to_owned()),
            "email": "alice@example.test",
        });
        let signing_input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(serde_json::to_string(&header).unwrap()),
            URL_SAFE_NO_PAD.encode(serde_json::to_string(&payload).unwrap())
        );
        let signature = match self.alg() {
            Alg::Rs256 => {
                let signer = SigningKey::<Sha256>::new(self.rsa.clone());
                signer.sign(signing_input.as_bytes()).to_vec()
            }
            Alg::Hs256 => {
                let key: &[u8] = if self.knobs.wrong_hmac_key {
                    b"wrong-key-000000000000000000000000"
                } else {
                    CLIENT_SECRET
                };
                let mut mac = Hmac::<Sha256>::new_from_slice(key).unwrap();
                mac.update(signing_input.as_bytes());
                mac.finalize().into_bytes().to_vec()
            }
        };
        let mut signature = signature;
        if self.knobs.corrupt_signature {
            // Flip a bit of the signature bytes, not a base64 character: the last character of
            // an unpadded 256-byte signature carries padding bits, so editing it could leave
            // the decoded signature valid (seen as a 1-in-4 pass of a corrupt token).
            signature[0] ^= 0x01;
        }
        let encoded = URL_SAFE_NO_PAD.encode(signature);
        format!("{signing_input}.{encoded}")
    }
}

async fn discovery(AxumState(op): AxumState<Arc<MockOp>>) -> Json<serde_json::Value> {
    let alg = match op.alg() {
        Alg::Rs256 => "RS256",
        Alg::Hs256 => "HS256",
    };
    Json(serde_json::json!({
        "issuer": op.issuer,
        "authorization_endpoint": format!("{}/authorize", op.issuer),
        "token_endpoint": format!("{}/token", op.issuer),
        "jwks_uri": format!("{}/jwks", op.issuer),
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": [alg],
        "scopes_supported": ["openid", "email"],
        "token_endpoint_auth_methods_supported": ["client_secret_basic"],
        "claims_supported": ["aud", "email", "exp", "iat", "iss", "nonce", "sub"],
    }))
}

async fn jwks(AxumState(op): AxumState<Arc<MockOp>>) -> Json<serde_json::Value> {
    op.jwks_hits.fetch_add(1, Ordering::SeqCst);
    if op.alg() != Alg::Rs256 {
        return Json(serde_json::json!({"keys": []}));
    }
    let public = op.rsa.to_public_key();
    Json(serde_json::json!({
        "keys": [{
            "kty": "RSA",
            "kid": RSA_KID,
            "use": "sig",
            "alg": "RS256",
            "n": URL_SAFE_NO_PAD.encode(public.n().to_bytes_be()),
            "e": URL_SAFE_NO_PAD.encode(public.e().to_bytes_be()),
        }]
    }))
}

fn provider_error(code: &str) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::BAD_REQUEST,
        Json(serde_json::json!({"error": code})),
    )
}

/// The browser leg, driven by the test. Asserts the shell's authorize request
/// shape, captures nonce and challenge, and issues a one-time code.
async fn authorize(
    AxumState(op): AxumState<Arc<MockOp>>,
    axum::extract::Query(query): axum::extract::Query<HashMap<String, String>>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    op.authorize_hits.fetch_add(1, Ordering::SeqCst);
    let get = |key: &str| query.get(key).cloned().unwrap_or_default();
    if get("response_type") != "code"
        || get("client_id") != CLIENT_ID
        || get("redirect_uri") != REDIRECT
        || get("code_challenge_method") != "S256"
    {
        return Err(provider_error("invalid_request"));
    }
    let scope = get("scope");
    let scopes: HashSet<&str> = scope.split(' ').collect();
    if !(scopes.contains("openid") && scopes.contains("email")) {
        return Err(provider_error("invalid_scope"));
    }
    let (nonce, challenge, state) = (get("nonce"), get("code_challenge"), get("state"));
    if nonce.is_empty() || challenge.len() < 43 || state.is_empty() {
        return Err(provider_error("invalid_request"));
    }
    let n = op.code_counter.fetch_add(1, Ordering::SeqCst);
    let code = format!("mock-code-{n}");
    op.issued
        .lock()
        .unwrap()
        .insert(code.clone(), AuthRequest { nonce, challenge });
    let _ = state;
    Ok(Json(serde_json::json!({"code": code})))
}

async fn token(
    AxumState(op): AxumState<Arc<MockOp>>,
    headers: HeaderMap,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    // Confidential client over HTTP basic, never the request body.
    let expected = format!(
        "Basic {}",
        STANDARD.encode(format!(
            "{CLIENT_ID}:{}",
            String::from_utf8_lossy(CLIENT_SECRET)
        ))
    );
    if headers
        .get(axum::http::header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        != Some(expected.as_str())
    {
        return Err(provider_error("invalid_client"));
    }
    if form.get("grant_type").map(String::as_str) != Some("authorization_code") {
        return Err(provider_error("unsupported_grant_type"));
    }
    if form.get("redirect_uri").map(String::as_str) != Some(REDIRECT) {
        return Err(provider_error("invalid_grant"));
    }
    let code = form.get("code").cloned().unwrap_or_default();
    if code.is_empty() || op.knobs.rejected_codes.iter().any(|c| c == &code) {
        return Err(provider_error("invalid_grant"));
    }
    let request = {
        let issued = op.issued.lock().unwrap();
        match issued.get(&code) {
            Some(request) => AuthRequest {
                nonce: request.nonce.clone(),
                challenge: request.challenge.clone(),
            },
            None => return Err(provider_error("invalid_grant")),
        }
    };
    // PKCE: the verifier must reproduce the challenge captured at authorize
    // time. This proves the shell's pending table carried the right secret
    // from the login redirect into the exchange.
    let verifier_ok = form.get("code_verifier").is_some_and(|verifier| {
        let digest = Sha256::digest(verifier.as_bytes());
        URL_SAFE_NO_PAD.encode(digest) == request.challenge
    });
    if !verifier_ok {
        return Err(provider_error("invalid_grant"));
    }
    {
        let mut used = op.used_codes.lock().unwrap();
        if !used.insert(code) {
            return Err(provider_error("invalid_grant"));
        }
    }
    Ok(Json(serde_json::json!({
        "access_token": "mock-access-token",
        "token_type": "Bearer",
        "expires_in": 300,
        "id_token": op.mint(&request.nonce),
    })))
}

async fn spawn_shell(issuer: &str) -> String {
    spawn_shell_with(issuer, true).await
}

async fn spawn_shell_with(issuer: &str, oidc_enabled: bool) -> String {
    spawn_shell_full(issuer, oidc_enabled, TrustedProxy::None).await
}

async fn spawn_shell_full(issuer: &str, oidc_enabled: bool, trusted_proxy: TrustedProxy) -> String {
    let credential = Credential::generate("client-one", "key-one").unwrap();
    let public = credential.public().unwrap();
    let mut allowlist = BTreeSet::new();
    allowlist.insert((issuer.to_owned(), SUBJECT.to_owned()));
    let config = ShellConfig {
        listen: "127.0.0.1:0".parse().unwrap(),
        base_url: DEAD_UPSTREAM.to_owned(),
        token_audience: "https://ratahq.internal/api/v1/token".to_owned(),
        credential,
        client_id: public.client_id,
        key_id: public.key_id,
        management_base_url: Some(DEAD_UPSTREAM.to_owned()),
        operator_token: Some(TOKEN.as_bytes().to_vec()),
        http_timeout: Duration::from_secs(10),
        oidc: oidc_enabled.then(|| OidcConfig {
            issuer: issuer.to_owned(),
            client_id: CLIENT_ID.to_owned(),
            client_secret: CLIENT_SECRET.to_vec(),
            allowlist,
            redirect_url: REDIRECT.to_owned(),
            proxy_url: None,
        }),
    };
    let state = if matches!(&trusted_proxy, TrustedProxy::Host(_)) {
        tokio::task::spawn_blocking(move || {
            ShellState::from_config_full(&config, DemoRoutes::Disabled, trusted_proxy)
        })
        .await
        .unwrap()
    } else {
        ShellState::from_config_full(&config, DemoRoutes::Disabled, trusted_proxy)
    }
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
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(15))
        .build()
        .unwrap()
}

/// Drive the browser leg: login redirect, provider authorize, issued code.
async fn browser_login(shell: &str) -> (String, String, String) {
    let login = client()
        .get(format!("{shell}/operator/oidc/login"))
        .send()
        .await
        .unwrap();
    assert_eq!(login.status().as_u16(), 302);
    let location = login
        .headers()
        .get(reqwest::header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let authorize = client().get(&location).send().await.unwrap();
    assert_eq!(authorize.status().as_u16(), 200);
    let body: serde_json::Value = authorize.json().await.unwrap();
    let code = body["code"].as_str().unwrap().to_owned();
    let url = reqwest::Url::parse(&location).unwrap();
    let state = url
        .query_pairs()
        .find(|(k, _)| k == "state")
        .unwrap()
        .1
        .into_owned();
    (session_pair(login.headers()).unwrap(), code, state)
}

fn session_pair(headers: &reqwest::header::HeaderMap) -> Option<String> {
    headers
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .next()
        .and_then(|value| value.to_str().ok())
        .and_then(|cookie| cookie.split(';').next())
        .map(str::to_owned)
}

#[tokio::test]
async fn remediation_sweep_oidc_callback_requires_the_initiating_browser() {
    let (issuer, _) = MockOp::spawn(Knobs::default()).await;
    let shell = spawn_shell(&issuer).await;
    let (cookie, code, state) = browser_login(&shell).await;
    let callback = client()
        .get(format!(
            "{shell}/operator/oidc/callback?code={code}&state={state}"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(callback.status().as_u16(), 400);
    assert!(
        callback
            .headers()
            .get(reqwest::header::SET_COOKIE)
            .is_none()
    );
    // A different browser's valid cookie cannot redeem this transaction.
    let (foreign_cookie, _, _) = browser_login(&shell).await;
    let callback = client()
        .get(format!(
            "{shell}/operator/oidc/callback?code={code}&state={state}"
        ))
        .header(reqwest::header::COOKIE, foreign_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(callback.status().as_u16(), 400);
    assert!(
        callback
            .headers()
            .get(reqwest::header::SET_COOKIE)
            .is_none()
    );
    // Neither refusal consumed the genuine transaction or authorization code.
    let callback = client()
        .get(format!(
            "{shell}/operator/oidc/callback?code={code}&state={state}"
        ))
        .header(reqwest::header::COOKIE, cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(callback.status().as_u16(), 302);
}

#[tokio::test]
async fn oidc_login_redirect_carries_code_challenge_and_scopes() {
    let (issuer, op) = MockOp::spawn(Knobs::default()).await;
    let shell = spawn_shell(&issuer).await;
    let login = client()
        .get(format!("{shell}/operator/oidc/login"))
        .send()
        .await
        .unwrap();
    assert_eq!(login.status().as_u16(), 302);
    let cookie = login
        .headers()
        .get(reqwest::header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap();
    assert!(cookie.starts_with("__Host-ratahq-oidc-binding="));
    for attribute in [
        "Path=/",
        "Secure",
        "HttpOnly",
        "SameSite=Lax",
        "Max-Age=600",
    ] {
        assert!(cookie.contains(attribute), "{cookie}");
    }
    assert!(!cookie.contains("Domain="));
    let location = login
        .headers()
        .get(reqwest::header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let url = reqwest::Url::parse(&location).unwrap();
    assert_eq!(url.host_str(), Some("127.0.0.1"));
    assert_eq!(url.path(), "/authorize");
    let query: HashMap<String, String> = url.query_pairs().into_owned().collect();
    assert_eq!(query.get("response_type").map(String::as_str), Some("code"));
    assert_eq!(query.get("client_id").map(String::as_str), Some(CLIENT_ID));
    assert_eq!(
        query.get("redirect_uri").map(String::as_str),
        Some(REDIRECT)
    );
    assert_eq!(
        query.get("code_challenge_method").map(String::as_str),
        Some("S256")
    );
    assert!(query.get("code_challenge").is_some_and(|c| c.len() >= 43));
    assert!(query.get("state").is_some_and(|s| s.len() == 43));
    assert!(query.get("nonce").is_some_and(|n| !n.is_empty()));
    let scopes: HashSet<&str> = query
        .get("scope")
        .map(|s| s.split(' ').collect())
        .unwrap_or_default();
    assert!(
        scopes.contains("openid") && scopes.contains("email"),
        "{scopes:?}"
    );
    // The shell redirected; it never fetched the provider itself.
    assert_eq!(op.authorize_hits.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn oidc_callback_mints_standard_session_rs256() {
    oidc_callback_mints_standard_session(Alg::Rs256).await;
}

#[tokio::test]
async fn oidc_callback_mints_standard_session_hs256() {
    oidc_callback_mints_standard_session(Alg::Hs256).await;
}

async fn oidc_callback_mints_standard_session(alg: Alg) {
    let (issuer, op) = MockOp::spawn(Knobs {
        alg: Some(alg),
        ..Default::default()
    })
    .await;
    let shell = spawn_shell(&issuer).await;
    let (cookie, code, state) = browser_login(&shell).await;
    let callback = client()
        .get(format!(
            "{shell}/operator/oidc/callback?code={code}&state={state}"
        ))
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(
        callback.status().as_u16(),
        302,
        "{}",
        callback.text().await.unwrap()
    );
    // Re-drive for header assertions (the first call consumed the handshake).
    let (cookie, code, state) = browser_login(&shell).await;
    let callback = client()
        .get(format!(
            "{shell}/operator/oidc/callback?code={code}&state={state}"
        ))
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(callback.status().as_u16(), 302);
    assert_eq!(
        callback.headers().get(reqwest::header::LOCATION).unwrap(),
        "/operator"
    );
    let set_cookie = callback
        .headers()
        .get(reqwest::header::SET_COOKIE)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    assert!(
        set_cookie.starts_with("ratahq-operator-session="),
        "{set_cookie}"
    );
    assert!(
        set_cookie.contains("HttpOnly") && set_cookie.contains("Secure"),
        "{set_cookie}"
    );
    // The minted session opens the standard session read.
    let session = client()
        .get(format!("{shell}/operator/session"))
        .header(
            reqwest::header::COOKIE,
            session_pair(callback.headers()).unwrap(),
        )
        .send()
        .await
        .unwrap();
    assert_eq!(session.status().as_u16(), 200);
    let body: serde_json::Value = session.json().await.unwrap();
    assert!(
        body["csrf_token"]
            .as_str()
            .is_some_and(|csrf| !csrf.is_empty()),
        "{body}"
    );
    // Exactly the test's own browser visits reached authorize: the shell
    // fetched Discovery, token, and JWKS, never the authorize page.
    assert_eq!(op.authorize_hits.load(Ordering::SeqCst), 2);
    // Discovery already fetches keys: one fetch per login and callback.
    assert_eq!(op.jwks_hits.load(Ordering::SeqCst), 4);
}

#[tokio::test]
async fn oidc_callback_unknown_state_refused() {
    let (issuer, _) = MockOp::spawn(Knobs::default()).await;
    let shell = spawn_shell(&issuer).await;
    let callback = client()
        .get(format!(
            "{shell}/operator/oidc/callback?code=mock-code-0&state=no-such-state"
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(callback.status().as_u16(), 400);
    assert!(
        callback
            .headers()
            .get(reqwest::header::SET_COOKIE)
            .is_none()
    );
    let body = callback.text().await.unwrap();
    assert!(body.contains("unknown or expired"), "{body}");
}

#[tokio::test]
async fn oidc_callback_replay_refused() {
    let (issuer, _) = MockOp::spawn(Knobs::default()).await;
    let shell = spawn_shell(&issuer).await;
    let (cookie, code, state) = browser_login(&shell).await;
    let url = format!("{shell}/operator/oidc/callback?code={code}&state={state}");
    let first = client()
        .get(&url)
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(first.status().as_u16(), 302);
    let replay = client()
        .get(&url)
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(replay.status().as_u16(), 400);
    assert!(replay.headers().get(reqwest::header::SET_COOKIE).is_none());
}

#[tokio::test]
async fn oidc_callback_tampered_tokens_refused() {
    for (name, knobs, status) in [
        (
            "wrong nonce",
            Knobs {
                nonce_override: Some("wrong-nonce".to_owned()),
                ..Default::default()
            },
            403_u16,
        ),
        (
            "wrong audience",
            Knobs {
                aud_override: Some("someone-else".to_owned()),
                ..Default::default()
            },
            403,
        ),
        (
            "expired",
            Knobs {
                exp_offset_secs: Some(-600),
                ..Default::default()
            },
            403,
        ),
        (
            "corrupt signature",
            Knobs {
                corrupt_signature: true,
                ..Default::default()
            },
            403,
        ),
        (
            "unknown subject",
            Knobs {
                sub_override: Some("subject-mallory".to_owned()),
                ..Default::default()
            },
            403,
        ),
        (
            "wrong hmac key",
            Knobs {
                alg: Some(Alg::Hs256),
                wrong_hmac_key: true,
                ..Default::default()
            },
            403,
        ),
    ] {
        let (issuer, _) = MockOp::spawn(knobs).await;
        let shell = spawn_shell(&issuer).await;
        let (cookie, code, state) = browser_login(&shell).await;
        let callback = client()
            .get(format!(
                "{shell}/operator/oidc/callback?code={code}&state={state}"
            ))
            .header(reqwest::header::COOKIE, &cookie)
            .send()
            .await
            .unwrap();
        assert_eq!(callback.status().as_u16(), status, "{name}");
        assert!(
            callback
                .headers()
                .get(reqwest::header::SET_COOKIE)
                .is_none(),
            "{name}"
        );
    }
}

#[tokio::test]
async fn oidc_callback_provider_refusal_renders_escaped() {
    let (issuer, _) = MockOp::spawn(Knobs::default()).await;
    let shell = spawn_shell(&issuer).await;
    let callback = client()
        .get(format!("{shell}/operator/oidc/callback?error=access_denied&error_description=%3Cscript%3Ealert(1)%3C%2Fscript%3E"))
        .send()
        .await
        .unwrap();
    assert_eq!(callback.status().as_u16(), 400);
    let body = callback.text().await.unwrap();
    assert!(body.contains("access_denied"), "{body}");
    assert!(!body.contains("<script>"), "{body}");
    assert!(body.contains("&lt;script&gt;"), "{body}");
}

#[tokio::test]
async fn oidc_callback_unexpected_issuer_param_refused() {
    let (issuer, _) = MockOp::spawn(Knobs::default()).await;
    let shell = spawn_shell(&issuer).await;
    let (cookie, code, state) = browser_login(&shell).await;
    let callback = client()
        .get(format!("{shell}/operator/oidc/callback?code={code}&state={state}&iss=https%3A%2F%2Fevil.example.test"))
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(callback.status().as_u16(), 400);
    assert!(
        callback
            .headers()
            .get(reqwest::header::SET_COOKIE)
            .is_none()
    );
}

#[tokio::test]
async fn oidc_callback_rejected_code_refused() {
    let (issuer, op) = MockOp::spawn(Knobs {
        rejected_codes: vec!["mock-code-0".to_owned()],
        ..Default::default()
    })
    .await;
    let _ = op;
    let shell = spawn_shell(&issuer).await;
    let (cookie, code, state) = browser_login(&shell).await;
    assert_eq!(code, "mock-code-0");
    let callback = client()
        .get(format!(
            "{shell}/operator/oidc/callback?code={code}&state={state}"
        ))
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(callback.status().as_u16(), 400);
    assert!(
        callback
            .headers()
            .get(reqwest::header::SET_COOKIE)
            .is_none()
    );
}

#[tokio::test]
async fn oidc_login_limited_per_ip() {
    let (issuer, _) = MockOp::spawn(Knobs::default()).await;
    let shell = spawn_shell(&issuer).await;
    for _ in 0..5 {
        let login = client()
            .get(format!("{shell}/operator/oidc/login"))
            .send()
            .await
            .unwrap();
        assert_eq!(login.status().as_u16(), 302);
    }
    let limited = client()
        .get(format!("{shell}/operator/oidc/login"))
        .send()
        .await
        .unwrap();
    assert_eq!(limited.status().as_u16(), 429);
}

#[tokio::test]
async fn get_session_401_advertises_sso_when_enabled() {
    let (issuer, _) = MockOp::spawn(Knobs::default()).await;
    let shell = spawn_shell(&issuer).await;
    let response = client()
        .get(format!("{shell}/operator/session"))
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 401);
    let body: serde_json::Value = response.json().await.unwrap();
    assert_eq!(body["code"], "invalid-token");
    assert_eq!(body["sso_available"], true);
}

#[tokio::test]
async fn oidc_routes_absent_when_disabled() {
    let (issuer, _) = MockOp::spawn(Knobs::default()).await;
    let shell = spawn_shell_with(&issuer, false).await;
    for path in [
        "/operator/oidc/login",
        "/operator/oidc/callback?code=x&state=y",
    ] {
        let response = client().get(format!("{shell}{path}")).send().await.unwrap();
        assert_eq!(response.status().as_u16(), 404, "{path}");
    }
}

/// Browser leg as seen from one forwarded client address (the shell trusts
/// loopback as its proxy in these tests).
async fn browser_login_from(shell: &str, source: &str) -> (String, String, String) {
    let login = client()
        .get(format!("{shell}/operator/oidc/login"))
        .header("x-forwarded-for", source)
        .send()
        .await
        .unwrap();
    assert_eq!(login.status().as_u16(), 302, "{source}");
    let location = login
        .headers()
        .get(reqwest::header::LOCATION)
        .unwrap()
        .to_str()
        .unwrap()
        .to_owned();
    let authorize = client().get(&location).send().await.unwrap();
    assert_eq!(authorize.status().as_u16(), 200);
    let body: serde_json::Value = authorize.json().await.unwrap();
    let code = body["code"].as_str().unwrap().to_owned();
    let url = reqwest::Url::parse(&location).unwrap();
    let state = url
        .query_pairs()
        .find(|(k, _)| k == "state")
        .unwrap()
        .1
        .into_owned();
    (session_pair(login.headers()).unwrap(), code, state)
}

async fn callback_from(
    shell: &str,
    source: &str,
    cookie: &str,
    code: &str,
    state: &str,
) -> reqwest::Response {
    client()
        .get(format!(
            "{shell}/operator/oidc/callback?code={code}&state={state}"
        ))
        .header(reqwest::header::COOKIE, cookie)
        .header("x-forwarded-for", source)
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn oidc_logins_exhausted_from_many_sources_do_not_block_a_new_source() {
    let (issuer, _) = MockOp::spawn(Knobs::default()).await;
    let loopback = "127.0.0.1".parse().unwrap();
    let shell = spawn_shell_full(&issuer, true, TrustedProxy::Address(loopback)).await;
    // Twelve sources each spend their whole login burst: 60 abandoned logins,
    // almost twice what the old fixed 32-entry table held for ten minutes.
    for source in 1..=12 {
        let source = format!("198.51.100.{source}");
        for _ in 0..5 {
            let login = client()
                .get(format!("{shell}/operator/oidc/login"))
                .header("x-forwarded-for", &source)
                .send()
                .await
                .unwrap();
            assert_eq!(login.status().as_u16(), 302, "{source}");
        }
        let limited = client()
            .get(format!("{shell}/operator/oidc/login"))
            .header("x-forwarded-for", &source)
            .send()
            .await
            .unwrap();
        assert_eq!(limited.status().as_u16(), 429, "{source} was not limited");
    }
    // Rotating addresses inside one IPv6 /64 does not mint fresh buckets.
    for host in 1..=5 {
        let login = client()
            .get(format!("{shell}/operator/oidc/login"))
            .header("x-forwarded-for", format!("2001:db8:7:7::{host}"))
            .send()
            .await
            .unwrap();
        assert_eq!(login.status().as_u16(), 302);
    }
    let rotated = client()
        .get(format!("{shell}/operator/oidc/login"))
        .header("x-forwarded-for", "2001:db8:7:7::99")
        .send()
        .await
        .unwrap();
    assert_eq!(rotated.status().as_u16(), 429);
    // A new operator still completes SSO end to end.
    let operator = "203.0.113.50";
    let (cookie, code, state) = browser_login_from(&shell, operator).await;
    let callback = callback_from(&shell, operator, &cookie, &code, &state).await;
    assert_eq!(
        callback.status().as_u16(),
        302,
        "{}",
        callback.text().await.unwrap()
    );
    assert!(
        session_pair(callback.headers())
            .unwrap()
            .starts_with("ratahq-operator-session=")
    );
}

#[tokio::test]
async fn oidc_callback_tampered_state_refused_without_consuming_the_genuine_one() {
    let (issuer, _) = MockOp::spawn(Knobs::default()).await;
    let shell = spawn_shell(&issuer).await;
    let (cookie, code, state) = browser_login(&shell).await;
    let mut tampered = state.clone().into_bytes();
    tampered[10] = if tampered[10] == b'A' { b'B' } else { b'A' };
    let tampered = String::from_utf8(tampered).unwrap();
    let refused = client()
        .get(format!(
            "{shell}/operator/oidc/callback?code={code}&state={tampered}"
        ))
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(refused.status().as_u16(), 400);
    assert!(refused.headers().get(reqwest::header::SET_COOKIE).is_none());
    let body = refused.text().await.unwrap();
    assert!(body.contains("unknown or expired"), "{body}");
    let genuine = client()
        .get(format!(
            "{shell}/operator/oidc/callback?code={code}&state={state}"
        ))
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(genuine.status().as_u16(), 302);
}

#[tokio::test]
async fn oidc_callback_replayed_state_refused_by_the_shell() {
    let (issuer, _) = MockOp::spawn(Knobs::default()).await;
    let shell = spawn_shell(&issuer).await;
    let (first_cookie, first_code, first_state) = browser_login(&shell).await;
    let first = client()
        .get(format!(
            "{shell}/operator/oidc/callback?code={first_code}&state={first_state}"
        ))
        .header(reqwest::header::COOKIE, &first_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(first.status().as_u16(), 302);
    // Replay the used state with a fresh, never-exchanged code: the shell
    // itself refuses (not the provider), and the fresh code stays unspent.
    let (second_cookie, second_code, second_state) = browser_login(&shell).await;
    let replay = client()
        .get(format!(
            "{shell}/operator/oidc/callback?code={second_code}&state={first_state}"
        ))
        .header(reqwest::header::COOKIE, &first_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(replay.status().as_u16(), 400);
    assert!(replay.headers().get(reqwest::header::SET_COOKIE).is_none());
    let body = replay.text().await.unwrap();
    assert!(body.contains("unknown or expired"), "{body}");
    let second = client()
        .get(format!(
            "{shell}/operator/oidc/callback?code={second_code}&state={second_state}"
        ))
        .header(reqwest::header::COOKIE, &second_cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(second.status().as_u16(), 302);
}

#[tokio::test]
async fn oidc_state_from_another_shell_process_refused() {
    let (issuer, _) = MockOp::spawn(Knobs::default()).await;
    let minted_here = spawn_shell(&issuer).await;
    let redeemed_there = spawn_shell(&issuer).await;
    let (cookie, code, state) = browser_login(&minted_here).await;
    let callback = client()
        .get(format!(
            "{redeemed_there}/operator/oidc/callback?code={code}&state={state}"
        ))
        .header(reqwest::header::COOKIE, &cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(callback.status().as_u16(), 400);
    let body = callback.text().await.unwrap();
    assert!(body.contains("unknown or expired"), "{body}");
}
