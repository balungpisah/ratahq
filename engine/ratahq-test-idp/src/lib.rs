//! DEV/TEST ONLY local OpenID provider (`docs/plans/end-person-authentication.md`, P2).
//!
//! Extracted in spirit from `ratahq-shell/tests/operator_oidc.rs`'s mock OP, but signing
//! `EdDSA` ID tokens so no RSA private-key code enters the dependency graph. It speaks
//! Discovery, authorize, token and JWKS on loopback, enforces PKCE `S256`, exact
//! `redirect_uri`/`client_id` and single-use codes, and exposes knobs for the negative cases a
//! relying party must refuse: a wrong nonce, a shifted or missing `auth_time`, key rotation, an error or
//! redirect from the token endpoint, an oversized token response, and a key-set endpoint that
//! fails, redirects or publishes a chosen document. It can demand a client secret, and can send
//! `auth_time` only when asked for it.
//!
//! It is excluded from every release build: the container builds name only the shipped
//! binaries, and `scripts/security/check_release_features.py` refuses a release dependency
//! graph that reaches this crate.

pub mod passkey;

use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use axum::{
    Form, Json, Router,
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{
    Engine as _,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use ed25519_dalek::{Signer as _, SigningKey};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Negative-case switches. Every knob defaults to correct provider behaviour.
#[derive(Clone, Debug, Default)]
pub struct Knobs {
    /// Put this nonce in the ID token instead of the requested one.
    pub wrong_nonce: Option<String>,
    /// Seconds added to `iat` to form `auth_time` (negative = earlier).
    pub auth_time_offset: i64,
    /// Leave `auth_time` out of the ID token entirely.
    pub omit_auth_time: bool,
    /// Respond to the token endpoint with this status and no token.
    pub token_error_status: Option<u16>,
    /// Respond to the token endpoint with a redirect to this URL.
    pub token_redirect: Option<String>,
    /// Pad the token response past any sane size bound.
    pub oversized_token_response: bool,
    /// Respond to the key-set endpoint with this status and no keys.
    pub jwks_error_status: Option<u16>,
    /// Respond to the key-set endpoint with a redirect to this URL.
    pub jwks_redirect: Option<String>,
    /// Publish exactly this document at the key-set endpoint.
    pub jwks_document: Option<Value>,
    /// Send `auth_time` only when the request asks for that claim by name.
    pub auth_time_only_on_request: bool,
}

struct Pending {
    client_id: String,
    redirect_uri: String,
    nonce: String,
    challenge: String,
    subject: String,
    auth_time_requested: bool,
}

struct Inner {
    issuer: String,
    client_id: String,
    subject: String,
    seed: u8,
    kid: String,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    knobs: Knobs,
    codes: HashMap<String, Pending>,
    next_code: u64,
    jwks_requests: u64,
    client_secret: Option<String>,
}

/// A running provider. Dropping it aborts the server.
pub struct TestIdp {
    inner: Arc<Mutex<Inner>>,
    address: SocketAddr,
    server: tokio::task::JoinHandle<()>,
}

impl Drop for TestIdp {
    fn drop(&mut self) {
        self.server.abort();
    }
}

type Shared = Arc<Mutex<Inner>>;

fn lock(inner: &Shared) -> std::sync::MutexGuard<'_, Inner> {
    inner
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl TestIdp {
    /// Bind `127.0.0.1:0` and serve. `clock` is the provider's notion of now (unix seconds),
    /// so tests can share one clock with the relying party.
    pub async fn spawn(
        client_id: &str,
        subject: &str,
        clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    ) -> std::io::Result<Self> {
        Self::spawn_on("127.0.0.1:0", client_id, subject, clock).await
    }

    pub async fn spawn_on(
        listen: &str,
        client_id: &str,
        subject: &str,
        clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    ) -> std::io::Result<Self> {
        let listener = tokio::net::TcpListener::bind(listen).await?;
        let address = listener.local_addr()?;
        let inner = Arc::new(Mutex::new(Inner {
            issuer: format!("http://{address}"),
            client_id: client_id.to_owned(),
            subject: subject.to_owned(),
            seed: 41,
            kid: "test-idp-key-1".to_owned(),
            clock,
            knobs: Knobs::default(),
            codes: HashMap::new(),
            next_code: 1,
            jwks_requests: 0,
            client_secret: None,
        }));
        let app = Router::new()
            .route("/.well-known/openid-configuration", get(discovery))
            .route("/authorize", get(authorize_http))
            .route("/token", post(token))
            .route("/jwks", get(jwks))
            .with_state(Arc::clone(&inner));
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        Ok(Self {
            inner,
            address,
            server,
        })
    }

    pub fn issuer(&self) -> String {
        lock(&self.inner).issuer.clone()
    }

    pub fn authorization_endpoint(&self) -> String {
        format!("http://{}/authorize", self.address)
    }

    pub fn token_endpoint(&self) -> String {
        format!("http://{}/token", self.address)
    }

    pub fn jwks_uri(&self) -> String {
        format!("http://{}/jwks", self.address)
    }

    /// How often the key-set endpoint was asked, whatever it answered.
    pub fn jwks_requests(&self) -> u64 {
        lock(&self.inner).jwks_requests
    }

    /// The current signing key as a pinned-key JWK (`kty`, `kid`, `crv`, `x`).
    pub fn pinned_key(&self) -> Value {
        let inner = lock(&self.inner);
        public_jwk(inner.seed, &inner.kid)
    }

    /// Issue later tokens as this provider subject.
    pub fn set_subject(&self, subject: &str) {
        lock(&self.inner).subject = subject.to_owned();
    }

    /// Demand this client secret at the token endpoint (`client_secret_basic`), or none.
    pub fn require_client_secret(&self, secret: Option<&str>) {
        lock(&self.inner).client_secret = secret.map(str::to_owned);
    }

    /// Rotate to a new signing key.
    pub fn rotate_key(&self, seed: u8, kid: &str) {
        let mut inner = lock(&self.inner);
        inner.seed = seed;
        inner.kid = kid.to_owned();
    }

    pub fn set_knobs(&self, knobs: Knobs) {
        lock(&self.inner).knobs = knobs;
    }

    /// Play the browser at the authorization endpoint: validate the request exactly as the
    /// HTTP endpoint does and return the redirect target the browser would follow.
    pub fn approve(&self, authorization_url: &str) -> Result<String, String> {
        let url = url::Url::parse(authorization_url).map_err(|e| e.to_string())?;
        let query: HashMap<String, String> = url.query_pairs().into_owned().collect();
        approve_query(&self.inner, &query)
    }
}

fn public_jwk(seed: u8, kid: &str) -> Value {
    let key = SigningKey::from_bytes(&[seed; 32]);
    json!({
        "kty": "OKP",
        "kid": kid,
        "crv": "Ed25519",
        "x": URL_SAFE_NO_PAD.encode(key.verifying_key().as_bytes()),
    })
}

fn approve_query(inner: &Shared, query: &HashMap<String, String>) -> Result<String, String> {
    let get = |name: &str| query.get(name).cloned().ok_or(format!("missing {name}"));
    let mut state = lock(inner);
    if get("response_type")? != "code" || get("scope")?.split(' ').all(|scope| scope != "openid") {
        return Err("unsupported response type or scope".to_owned());
    }
    if get("client_id")? != state.client_id {
        return Err("unknown client".to_owned());
    }
    if get("code_challenge_method")? != "S256" {
        return Err("PKCE S256 is required".to_owned());
    }
    let redirect_uri = get("redirect_uri")?;
    let pending = Pending {
        client_id: state.client_id.clone(),
        redirect_uri: redirect_uri.clone(),
        nonce: get("nonce")?,
        challenge: get("code_challenge")?,
        subject: state.subject.clone(),
        auth_time_requested: query.get("claims").is_some_and(|claims| {
            serde_json::from_str::<Value>(claims)
                .is_ok_and(|claims| claims["id_token"].get("auth_time").is_some())
        }),
    };
    let code = format!("code-{}", state.next_code);
    state.next_code += 1;
    state.codes.insert(code.clone(), pending);
    let mut target = url::Url::parse(&redirect_uri).map_err(|e| e.to_string())?;
    target
        .query_pairs_mut()
        .append_pair("code", &code)
        .append_pair("state", &get("state")?)
        .append_pair("iss", &state.issuer);
    Ok(target.to_string())
}

async fn discovery(State(inner): State<Shared>) -> Json<Value> {
    let (issuer, method) = {
        let inner = lock(&inner);
        let method = match inner.client_secret {
            Some(_) => "client_secret_basic",
            None => "none",
        };
        (inner.issuer.clone(), method)
    };
    Json(json!({
        "issuer": issuer,
        "authorization_endpoint": format!("{issuer}/authorize"),
        "token_endpoint": format!("{issuer}/token"),
        "jwks_uri": format!("{issuer}/jwks"),
        "response_types_supported": ["code"],
        "subject_types_supported": ["public"],
        "id_token_signing_alg_values_supported": ["EdDSA"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": [method],
    }))
}

async fn jwks(State(inner): State<Shared>) -> Response {
    let mut inner = lock(&inner);
    inner.jwks_requests += 1;
    if let Some(location) = inner.knobs.jwks_redirect.clone() {
        return (StatusCode::FOUND, [(header::LOCATION, location)]).into_response();
    }
    if let Some(status) = inner.knobs.jwks_error_status {
        return StatusCode::from_u16(status)
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
            .into_response();
    }
    if let Some(document) = inner.knobs.jwks_document.clone() {
        return Json(document).into_response();
    }
    Json(json!({"keys": [public_jwk(inner.seed, &inner.kid)]})).into_response()
}

async fn authorize_http(
    State(inner): State<Shared>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    match approve_query(&inner, &query) {
        Ok(target) => (StatusCode::FOUND, [(header::LOCATION, target)]).into_response(),
        Err(reason) => (StatusCode::BAD_REQUEST, reason).into_response(),
    }
}

#[derive(Deserialize)]
struct TokenForm {
    grant_type: String,
    code: String,
    redirect_uri: String,
    /// Absent when the client authenticates in the `Authorization` header.
    client_id: Option<String>,
    code_verifier: String,
}

/// The client the token request comes from, when it authenticates as this provider demands.
fn token_client(state: &Inner, headers: &HeaderMap, form: &TokenForm) -> Option<String> {
    let Some(secret) = &state.client_secret else {
        return form.client_id.clone();
    };
    let encoded = headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Basic ")?;
    let pair = String::from_utf8(STANDARD.decode(encoded).ok()?).ok()?;
    let (client, presented) = pair.split_once(':')?;
    let decode = |part: &str| -> Option<String> {
        url::form_urlencoded::parse(format!("v={part}").as_bytes())
            .next()
            .map(|(_, value)| value.into_owned())
    };
    (decode(presented)? == *secret && form.client_id.is_none()).then_some(decode(client)?)
}

async fn token(
    State(inner): State<Shared>,
    headers: HeaderMap,
    Form(form): Form<TokenForm>,
) -> Response {
    let mut state = lock(&inner);
    if let Some(location) = state.knobs.token_redirect.clone() {
        return (StatusCode::FOUND, [(header::LOCATION, location)]).into_response();
    }
    if let Some(status) = state.knobs.token_error_status {
        return (
            StatusCode::from_u16(status).unwrap_or(StatusCode::BAD_REQUEST),
            Json(json!({"error": "invalid_grant"})),
        )
            .into_response();
    }
    let Some(client) = token_client(&state, &headers, &form) else {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error": "invalid_client"})),
        )
            .into_response();
    };
    let Some(pending) = state.codes.remove(&form.code) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "invalid_grant"})),
        )
            .into_response();
    };
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(form.code_verifier.as_bytes()));
    if form.grant_type != "authorization_code"
        || form.redirect_uri != pending.redirect_uri
        || client != pending.client_id
        || challenge != pending.challenge
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({"error": "invalid_grant"})),
        )
            .into_response();
    }
    let now = (state.clock)();
    let auth_time = if state.knobs.auth_time_offset >= 0 {
        now.saturating_add(state.knobs.auth_time_offset.unsigned_abs())
    } else {
        now.saturating_sub(state.knobs.auth_time_offset.unsigned_abs())
    };
    let mut claims = json!({
        "iss": state.issuer,
        "aud": pending.client_id,
        "sub": pending.subject,
        "iat": now,
        "exp": now + 300,
        "auth_time": auth_time,
        "nonce": state.knobs.wrong_nonce.clone().unwrap_or(pending.nonce),
    });
    if (state.knobs.omit_auth_time
        || (state.knobs.auth_time_only_on_request && !pending.auth_time_requested))
        && let Some(object) = claims.as_object_mut()
    {
        object.remove("auth_time");
    }
    let header = json!({"alg": "EdDSA", "kid": state.kid, "typ": "JWT"});
    let encode = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let input = format!("{}.{}", encode(&header), encode(&claims));
    let signature = SigningKey::from_bytes(&[state.seed; 32]).sign(input.as_bytes());
    let id_token = format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()));
    let mut body = json!({
        "access_token": "test-idp-opaque-access-token",
        "token_type": "Bearer",
        "expires_in": 300,
        "id_token": id_token,
    });
    if state.knobs.oversized_token_response {
        body["padding"] = Value::String("x".repeat(256 * 1024));
    }
    Json(body).into_response()
}
