//! Operator SSO: generic OpenID Connect login completing into standard sessions.
//!
//! `GET /operator/oidc/login` mints a self-authenticating `state` and redirects
//! the browser to the provider. The provider returns to
//! `GET /operator/oidc/callback`, where the shell checks the browser cookie and `state`, exchanges
//! the code, validates the ID token (issuer, audience, signature over fresh
//! JWKS, expiry, nonce), checks the (`iss`, `sub`) allowlist, and mints the
//! same session cookie the token login issues. Every failure renders a small
//! HTML error page (these are browser navigations, not XHR).
//!
//! No pending-login table exists, so there is no shared scarce resource for
//! unauthenticated callers to fill: see [`PendingLogins`].
//!
//! Provider traffic traverses the configured egress proxy as opaque CONNECT
//! tunnels; the HTTP client follows no redirects. Discovery and JWKS are
//! fetched fresh on every login and callback: logins are rare and human, so
//! freshness beats caching and there is no stale key material to reason about.

use std::{
    collections::{HashSet, VecDeque},
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use openidconnect::{
    AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointMaybeSet, EndpointNotSet,
    EndpointSet, IssuerUrl, Nonce, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope,
    TokenResponse,
    core::{CoreAuthenticationFlow, CoreClient, CoreProviderMetadata},
};

/// Client built from Discovery metadata: authorization endpoint set (logins
/// need it), token/userinfo endpoints maybe-set (optional in Discovery).
type OidcClient = CoreClient<
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointMaybeSet,
    EndpointMaybeSet,
>;
use serde::Deserialize;
use sha2::Sha256;
use subtle::ConstantTimeEq;

use crate::{
    app::ShellState,
    client_ip::{ClientPeer, client_key},
    config::OidcConfig,
    error::problem_response,
    request_id::RequestId,
    session::set_session_cookie,
    telemetry::{Level, log},
};

/// A handshake is short-lived: a browser that does not return from its
/// provider within ten minutes starts over.
pub const PENDING_LOGIN_TTL: Duration = Duration::from_secs(600);
/// Consumed `state` values remembered for single use. Only callbacks carrying
/// a genuine, unexpired `state` land here, and entries age out after
/// [`PENDING_LOGIN_TTL`]; when full the oldest entry is forgotten rather than
/// a new login refused.
pub const MAX_CONSUMED_STATES: usize = 4096;
/// Callback query values are opaque provider output; bound each one.
const MAX_CALLBACK_VALUE_BYTES: usize = 2048;

const STATE_ISSUED_BYTES: usize = 4;
const STATE_RANDOM_BYTES: usize = 12;
const STATE_BODY_BYTES: usize = STATE_ISSUED_BYTES + STATE_RANDOM_BYTES;
const STATE_TAG_BYTES: usize = 16;
const STATE_BYTES: usize = STATE_BODY_BYTES + STATE_TAG_BYTES;
const LABEL_STATE: &[u8] = b"ratahq-shell/oidc/state/v1";
const LABEL_PKCE: &[u8] = b"ratahq-shell/oidc/pkce-verifier/v1";
const LABEL_NONCE: &[u8] = b"ratahq-shell/oidc/nonce/v1";
const LABEL_BROWSER: &[u8] = b"ratahq-shell/oidc/browser/v1";
const BROWSER_COOKIE: &str = "__Host-ratahq-oidc-binding";
const MAX_PROVIDER_RESPONSE_BYTES: usize = 64 * 1024;

/// One bounded transport for discovery, signing keys, and token exchange. A
/// timeout bounds latency, not allocation; reject an oversized body as it arrives.
async fn bounded_provider_request(
    client: reqwest::Client,
    request: openidconnect::HttpRequest,
) -> Result<openidconnect::HttpResponse, std::io::Error> {
    let request = request.try_into().map_err(std::io::Error::other)?;
    let mut response = client
        .execute(request)
        .await
        .map_err(std::io::Error::other)?;
    let oversized = || std::io::Error::other("OIDC provider response exceeds byte limit");
    if response
        .content_length()
        .is_some_and(|n| n > MAX_PROVIDER_RESPONSE_BYTES as u64)
    {
        return Err(oversized());
    }
    let mut result = axum::http::Response::builder()
        .status(response.status())
        .version(response.version());
    for (name, value) in response.headers() {
        result = result.header(name, value);
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(std::io::Error::other)? {
        if chunk.len() > MAX_PROVIDER_RESPONSE_BYTES - body.len() {
            return Err(oversized());
        }
        body.extend_from_slice(&chunk);
    }
    result.body(body).map_err(std::io::Error::other)
}

type HmacSha256 = Hmac<Sha256>;

struct Consumed {
    order: VecDeque<([u8; STATE_BYTES], Instant)>,
    seen: HashSet<[u8; STATE_BYTES]>,
}

/// Stateless login handshakes under a per-process random key.
///
/// The `state` sent to the provider is `issued || random || tag`: seconds since
/// this process started (4 bytes), 12 random bytes, and a 128-bit truncated
/// HMAC-SHA256 over both. The PKCE verifier and the ID-token nonce are
/// HMAC-derived from the whole `state` on demand, so nothing is stored at
/// login, the verifier never leaves the process, and a `state` that was not
/// minted here (tampered, forged, or from before a restart) or is older than
/// [`PENDING_LOGIN_TTL`] is refused. Single use is enforced by a bounded
/// set of consumed values that evicts its oldest entry when full; the
/// provider's own single-use authorization codes still back replay refusal
/// for anything forgotten.
pub struct PendingLogins {
    key: [u8; 32],
    epoch: Instant,
    consumed: Mutex<Consumed>,
}

impl PendingLogins {
    /// `None` only when the process cannot draw a random key.
    pub fn new() -> Option<Self> {
        let mut key = [0_u8; 32];
        getrandom::fill(&mut key).ok()?;
        Some(Self {
            key,
            epoch: Instant::now(),
            consumed: Mutex::new(Consumed {
                order: VecDeque::new(),
                seen: HashSet::new(),
            }),
        })
    }

    fn mac(&self, label: &[u8], data: &[u8]) -> Option<HmacSha256> {
        let mut mac = HmacSha256::new_from_slice(&self.key).ok()?;
        mac.update(label);
        mac.update(data);
        Some(mac)
    }

    fn derive(&self, label: &[u8], state: &[u8; STATE_BYTES]) -> Option<String> {
        let digest = self.mac(label, state)?.finalize().into_bytes();
        Some(URL_SAFE_NO_PAD.encode(digest))
    }

    fn secrets(&self, state: &[u8; STATE_BYTES]) -> Option<(PkceCodeVerifier, Nonce)> {
        Some((
            PkceCodeVerifier::new(self.derive(LABEL_PKCE, state)?),
            Nonce::new(self.derive(LABEL_NONCE, state)?),
        ))
    }

    fn browser_binding(&self, state: &str) -> Option<String> {
        let state: [u8; STATE_BYTES] = URL_SAFE_NO_PAD.decode(state).ok()?.try_into().ok()?;
        self.derive(LABEL_BROWSER, &state)
    }

    fn matches_browser(&self, state: &str, headers: &HeaderMap) -> bool {
        let Some(expected) = self.browser_binding(state) else {
            return false;
        };
        let mut found = None;
        for value in headers.get_all(header::COOKIE) {
            let Ok(value) = value.to_str() else {
                return false;
            };
            for pair in value.split(';') {
                if let Some((name, value)) = pair.trim().split_once('=')
                    && name == BROWSER_COOKIE
                    && found.replace(value).is_some()
                {
                    return false;
                }
            }
        }
        found.is_some_and(|value| bool::from(expected.as_bytes().ct_eq(value.as_bytes())))
    }

    /// Mint one handshake. Returns the `state` to send, or `None` only when
    /// entropy or the process clock fails. Nothing is stored, so no number of
    /// logins from any number of sources can block another.
    pub fn start(&self) -> Option<(String, PkceCodeChallenge, Nonce)> {
        self.start_at(Instant::now())
    }

    fn start_at(&self, now: Instant) -> Option<(String, PkceCodeChallenge, Nonce)> {
        let issued = u32::try_from(now.checked_duration_since(self.epoch)?.as_secs()).ok()?;
        let mut state = [0_u8; STATE_BYTES];
        state[..STATE_ISSUED_BYTES].copy_from_slice(&issued.to_be_bytes());
        getrandom::fill(&mut state[STATE_ISSUED_BYTES..STATE_BODY_BYTES]).ok()?;
        let tag = self
            .mac(LABEL_STATE, &state[..STATE_BODY_BYTES])?
            .finalize()
            .into_bytes();
        state[STATE_BODY_BYTES..].copy_from_slice(&tag[..STATE_TAG_BYTES]);
        let (verifier, nonce) = self.secrets(&state)?;
        let challenge = PkceCodeChallenge::from_code_verifier_sha256(&verifier);
        Some((URL_SAFE_NO_PAD.encode(state), challenge, nonce))
    }

    /// Redeem one handshake by `state`. Single-use: a genuine, unexpired
    /// `state` is consumed whether or not the rest of the callback validates,
    /// so a callback URL never replays.
    pub fn take(&self, state: &str) -> Option<(PkceCodeVerifier, Nonce)> {
        self.take_at(state, Instant::now())
    }

    fn take_at(&self, state: &str, now: Instant) -> Option<(PkceCodeVerifier, Nonce)> {
        let state: [u8; STATE_BYTES] = URL_SAFE_NO_PAD.decode(state).ok()?.try_into().ok()?;
        self.mac(LABEL_STATE, &state[..STATE_BODY_BYTES])?
            .verify_truncated_left(&state[STATE_BODY_BYTES..])
            .ok()?;
        let mut issued = [0_u8; STATE_ISSUED_BYTES];
        issued.copy_from_slice(&state[..STATE_ISSUED_BYTES]);
        let issued = u64::from(u32::from_be_bytes(issued));
        let age = now
            .checked_duration_since(self.epoch)?
            .as_secs()
            .checked_sub(issued)?;
        if age > PENDING_LOGIN_TTL.as_secs() {
            return None;
        }
        {
            let mut consumed = self
                .consumed
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let Consumed { order, seen } = &mut *consumed;
            // An entry outlives its state's validity once it is older than the TTL.
            while order
                .front()
                .is_some_and(|(_, at)| now.saturating_duration_since(*at) > PENDING_LOGIN_TTL)
            {
                if let Some((old, _)) = order.pop_front() {
                    seen.remove(&old);
                }
            }
            if seen.contains(&state) {
                return None;
            }
            if order.len() >= MAX_CONSUMED_STATES
                && let Some((old, _)) = order.pop_front()
            {
                seen.remove(&old);
            }
            order.push_back((state, now));
            seen.insert(state);
        }
        self.secrets(&state)
    }

    #[cfg(test)]
    fn consumed_len(&self) -> usize {
        let consumed = self
            .consumed
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        assert_eq!(consumed.order.len(), consumed.seen.len());
        consumed.order.len()
    }
}

/// Live OIDC state: validated config, one no-redirect HTTP client pinned to
/// the egress proxy (or direct for loopback test providers), and the
/// handshake key.
pub struct OidcState {
    config: OidcConfig,
    http: reqwest::Client,
    pending: PendingLogins,
}

impl OidcState {
    /// Build from validated config. `None` only when the HTTP client itself
    /// cannot be constructed or no random handshake key can be drawn; every
    /// URL was shape-checked at boot.
    pub fn build(config: &OidcConfig, timeout: Duration) -> Option<Self> {
        let mut builder = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .timeout(timeout);
        if let Some(proxy_url) = config.proxy_url.as_deref() {
            let proxy = reqwest::Proxy::all(proxy_url).ok()?;
            builder = builder.proxy(proxy);
        }
        let http = builder.build().ok()?;
        Some(Self {
            config: config.clone(),
            http,
            pending: PendingLogins::new()?,
        })
    }

    pub fn config(&self) -> &OidcConfig {
        &self.config
    }
}

fn role_disabled(request_id: &RequestId) -> Response {
    problem_response(
        StatusCode::NOT_FOUND,
        "not-found",
        "sso is disabled".to_owned(),
        request_id.as_str(),
    )
}

fn limited(request_id: &RequestId) -> Response {
    error_page(
        StatusCode::TOO_MANY_REQUESTS,
        "Too many logins",
        "Login capacity is exhausted. Wait a minute and try again.",
        request_id.as_str(),
    )
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// Browser-facing refusal page. Pure hypertext: no scripts, styles, forms, or
/// subresources, so it renders under the API content policy. Every
/// interpolated value is escaped; provider output never lands raw.
fn error_page(status: StatusCode, title: &str, detail: &str, request_id: &str) -> Response {
    let body = format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <title>{}</title></head><body><main>\
         <h1>{}</h1><p>{}</p>\
         <p><a href=\"/operator\">Back to the console login</a></p>\
         <p>Request {}</p>\
         </main></body></html>",
        escape(title),
        escape(title),
        escape(detail),
        escape(request_id),
    );
    (
        status,
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        body,
    )
        .into_response()
}

fn login_allowed(
    state: &ShellState,
    peer: Option<std::net::SocketAddr>,
    headers: &HeaderMap,
) -> bool {
    peer.is_none_or(|addr| {
        let key = client_key(addr.ip(), headers, state.trusted_proxies());
        state.login_allowed(key)
    })
}

fn oidc_client(config: &OidcConfig, metadata: CoreProviderMetadata) -> Option<OidcClient> {
    let issuer = IssuerUrl::new(config.issuer.clone()).ok()?;
    if metadata.issuer() != &issuer {
        return None;
    }
    let secret = std::str::from_utf8(&config.client_secret).ok()?;
    Some(
        CoreClient::from_provider_metadata(
            metadata,
            ClientId::new(config.client_id.clone()),
            Some(ClientSecret::new(secret.to_owned())),
        )
        .set_redirect_uri(RedirectUrl::new(config.redirect_url.clone()).ok()?),
    )
}

/// Start an SSO login: mint the handshake and redirect to the provider.
/// Rate-limited per client IP like the token login.
pub async fn login(
    State(state): State<ShellState>,
    ClientPeer(peer): ClientPeer,
    request_id: RequestId,
    headers: HeaderMap,
) -> Response {
    let Some(oidc) = state.oidc() else {
        return role_disabled(&request_id);
    };
    if !login_allowed(&state, peer, &headers) {
        return limited(&request_id);
    }
    let config = oidc.config();
    let issuer = match IssuerUrl::new(config.issuer.clone()) {
        Ok(issuer) => issuer,
        Err(_) => {
            return error_page(
                StatusCode::SERVICE_UNAVAILABLE,
                "Login unavailable",
                "The sign-in service is misconfigured.",
                request_id.as_str(),
            );
        }
    };
    let http = |request| bounded_provider_request(oidc.http.clone(), request);
    let metadata = match CoreProviderMetadata::discover_async(issuer, &http).await {
        Ok(metadata) => metadata,
        Err(_) => {
            return error_page(
                StatusCode::SERVICE_UNAVAILABLE,
                "Login unavailable",
                "The sign-in service did not answer. Try again, or use the operator token.",
                request_id.as_str(),
            );
        }
    };
    let Some(client) = oidc_client(config, metadata) else {
        return error_page(
            StatusCode::SERVICE_UNAVAILABLE,
            "Login unavailable",
            "The sign-in service is misconfigured.",
            request_id.as_str(),
        );
    };
    let Some((state_value, challenge, nonce)) = oidc.pending.start() else {
        return error_page(
            StatusCode::SERVICE_UNAVAILABLE,
            "Login unavailable",
            "The sign-in handshake could not be started. Try again.",
            request_id.as_str(),
        );
    };
    // A distinct secret stays in the initiating browser. The signed state and
    // PKCE verifier alone identify a server transaction, not the browser returning
    // it. A host-only cookie also prevents a sibling origin planting a binding.
    let cookie = oidc
        .pending
        .browser_binding(&state_value)
        .and_then(|binding| {
            let ttl = PENDING_LOGIN_TTL.as_secs();
            let value = format!(
                "{BROWSER_COOKIE}={binding}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age={ttl}"
            );
            HeaderValue::from_str(&value).ok()
        });
    let Some(cookie) = cookie else {
        return error_page(
            StatusCode::SERVICE_UNAVAILABLE,
            "Login unavailable",
            "The sign-in handshake could not be started. Try again.",
            request_id.as_str(),
        );
    };
    let (authorize_url, _, _) = client
        .authorize_url(
            CoreAuthenticationFlow::AuthorizationCode,
            || CsrfToken::new(state_value),
            || nonce,
        )
        .add_scope(Scope::new("email".to_owned()))
        .set_pkce_challenge(challenge)
        .url();
    let mut response = (
        StatusCode::FOUND,
        [(header::LOCATION, authorize_url.as_str())],
    )
        .into_response();
    response.headers_mut().insert(header::SET_COOKIE, cookie);
    response
}

#[derive(Debug, Deserialize)]
pub struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    iss: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

fn bounded(value: Option<String>) -> Option<String> {
    value.filter(|v| v.len() <= MAX_CALLBACK_VALUE_BYTES)
}

/// Complete an SSO login: validate the callback once, exchange the code,
/// verify the ID token, check the allowlist, and mint the standard session.
pub async fn callback(
    State(state): State<ShellState>,
    ClientPeer(peer): ClientPeer,
    request_id: RequestId,
    headers: HeaderMap,
    Query(query): Query<CallbackQuery>,
) -> Response {
    let Some(oidc) = state.oidc() else {
        return role_disabled(&request_id);
    };
    if !login_allowed(&state, peer, &headers) {
        return limited(&request_id);
    }
    let config = oidc.config();
    if let Some(error) = bounded(query.error) {
        let detail = match bounded(query.error_description) {
            Some(description) => {
                format!("The sign-in service refused the login: {error} ({description}).")
            }
            None => format!("The sign-in service refused the login: {error}."),
        };
        return error_page(
            StatusCode::BAD_REQUEST,
            "Login refused",
            &detail,
            request_id.as_str(),
        );
    }
    let (Some(code), Some(state_value)) = (bounded(query.code), bounded(query.state)) else {
        return error_page(
            StatusCode::BAD_REQUEST,
            "Login incomplete",
            "The sign-in response was missing its code. Start over from the console login.",
            request_id.as_str(),
        );
    };
    if bounded(query.iss).is_some_and(|iss| iss != config.issuer) {
        return error_page(
            StatusCode::BAD_REQUEST,
            "Login refused",
            "The sign-in response came from an unexpected issuer.",
            request_id.as_str(),
        );
    }
    let handshake = oidc
        .pending
        .matches_browser(&state_value, &headers)
        .then(|| oidc.pending.take(&state_value))
        .flatten();
    let Some((verifier, nonce)) = handshake else {
        return error_page(
            StatusCode::BAD_REQUEST,
            "Login expired",
            "This sign-in response is unknown or expired. Start over from the console login.",
            request_id.as_str(),
        );
    };
    let issuer = match IssuerUrl::new(config.issuer.clone()) {
        Ok(issuer) => issuer,
        Err(_) => {
            return error_page(
                StatusCode::SERVICE_UNAVAILABLE,
                "Login unavailable",
                "The sign-in service is misconfigured.",
                request_id.as_str(),
            );
        }
    };
    let http = |request| bounded_provider_request(oidc.http.clone(), request);
    let metadata = match CoreProviderMetadata::discover_async(issuer, &http).await {
        Ok(metadata) => metadata,
        Err(_) => {
            return error_page(
                StatusCode::SERVICE_UNAVAILABLE,
                "Login unavailable",
                "The sign-in service did not answer. Try again, or use the operator token.",
                request_id.as_str(),
            );
        }
    };
    let Some(client) = oidc_client(config, metadata) else {
        return error_page(
            StatusCode::SERVICE_UNAVAILABLE,
            "Login unavailable",
            "The sign-in service is misconfigured.",
            request_id.as_str(),
        );
    };
    let exchange = match client.exchange_code(AuthorizationCode::new(code)) {
        Ok(exchange) => exchange,
        Err(_) => {
            return error_page(
                StatusCode::SERVICE_UNAVAILABLE,
                "Login unavailable",
                "The sign-in service is misconfigured.",
                request_id.as_str(),
            );
        }
    };
    let token = match exchange
        .set_pkce_verifier(verifier)
        .request_async(&http)
        .await
    {
        Ok(token) => token,
        Err(_) => {
            return error_page(
                StatusCode::BAD_REQUEST,
                "Login refused",
                "The sign-in service refused this login. Start over from the console login.",
                request_id.as_str(),
            );
        }
    };
    let Some(id_token) = token.id_token() else {
        return error_page(
            StatusCode::BAD_GATEWAY,
            "Login failed",
            "The sign-in service returned no identity. Try again, or use the operator token.",
            request_id.as_str(),
        );
    };
    let verifier = client.id_token_verifier();
    let claims = match id_token.claims(&verifier, &nonce) {
        Ok(claims) => claims,
        Err(_) => {
            return error_page(
                StatusCode::FORBIDDEN,
                "Login refused",
                "The sign-in proof did not verify. Start over from the console login.",
                request_id.as_str(),
            );
        }
    };
    if !config
        .allowlist
        .contains(&(claims.issuer().to_string(), claims.subject().to_string()))
    {
        // Audit + onboarding: a verified login from an unknown subject records who
        // was refused, so the allowlist can be completed from the host's own logs.
        log(
            Level::Warn,
            "oidc-unknown-subject",
            &unknown_subject_fields(
                request_id.as_str(),
                &claims.issuer().to_string(),
                &claims.subject().to_string(),
            ),
        );
        return error_page(
            StatusCode::FORBIDDEN,
            "Not authorized",
            "This account is not on the operator list for this deployment.",
            request_id.as_str(),
        );
    }
    let Some((id, _csrf)) = state.sessions().create() else {
        return error_page(
            StatusCode::SERVICE_UNAVAILABLE,
            "Login unavailable",
            "The session store is full. Try again shortly.",
            request_id.as_str(),
        );
    };
    let Some(cookie) = set_session_cookie(&id) else {
        state.sessions().destroy(&id);
        return error_page(
            StatusCode::SERVICE_UNAVAILABLE,
            "Login unavailable",
            "The session store is unavailable. Try again shortly.",
            request_id.as_str(),
        );
    };
    let mut response = (StatusCode::FOUND, [(header::LOCATION, "/operator")]).into_response();
    response.headers_mut().insert(header::SET_COOKIE, cookie);
    response
}

fn unknown_subject_fields(
    request_id: &str,
    issuer: &str,
    subject: &str,
) -> [(&'static str, serde_json::Value); 3] {
    [
        ("request_id", serde_json::Value::from(request_id)),
        ("issuer", serde_json::Value::from(issuer)),
        ("subject", serde_json::Value::from(subject)),
    ]
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[tokio::test]
    async fn remediation_sweep_oidc_provider_bodies_are_bounded_before_completion() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        for chunked in [false, true] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let server = tokio::spawn(async move {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut request = [0; 4096];
                assert!(stream.read(&mut request).await.unwrap() > 0);
                let wire = if chunked {
                    format!(
                        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{}\r\n",
                        MAX_PROVIDER_RESPONSE_BYTES + 1,
                        "x".repeat(MAX_PROVIDER_RESPONSE_BYTES + 1)
                    )
                } else {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n",
                        MAX_PROVIDER_RESPONSE_BYTES + 1
                    )
                };
                stream.write_all(wire.as_bytes()).await.unwrap();
                // No EOF or final chunk: a post-download check would hang here.
                std::future::pending::<()>().await;
            });
            let request = axum::http::Request::builder()
                .uri(format!("http://{address}/"))
                .body(Vec::new())
                .unwrap();
            let result = tokio::time::timeout(
                Duration::from_secs(2),
                bounded_provider_request(
                    reqwest::Client::builder().no_proxy().build().unwrap(),
                    request,
                ),
            )
            .await;
            server.abort();
            let _ = server.await;
            let error = result
                .expect("must refuse without waiting for EOF")
                .unwrap_err();
            assert!(error.to_string().contains("exceeds byte limit"), "{error}");
        }
    }

    #[test]
    fn remediation_sweep_oidc_browser_binding_refuses_ambiguous_cookies() {
        let table = PendingLogins::new().unwrap();
        let (state, _, _) = table.start().unwrap();
        let binding = table.browser_binding(&state).unwrap();
        let cookie = HeaderValue::from_str(&format!("{BROWSER_COOKIE}={binding}")).unwrap();
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, cookie.clone());
        assert!(table.matches_browser(&state, &headers));
        headers.append(header::COOKIE, cookie);
        assert!(!table.matches_browser(&state, &headers));
        headers.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!(
                "{BROWSER_COOKIE}={binding}; {BROWSER_COOKIE}={binding}"
            ))
            .unwrap(),
        );
        assert!(!table.matches_browser(&state, &headers));
    }

    #[test]
    fn pending_roundtrip_is_single_use() {
        let table = PendingLogins::new().unwrap();
        let (state, _, _) = table.start().unwrap();
        // Nothing is stored at login; the redeemed state is remembered.
        assert_eq!(table.consumed_len(), 0);
        assert!(table.take(&state).is_some());
        assert!(table.take(&state).is_none());
        assert_eq!(table.consumed_len(), 1);
    }

    #[test]
    fn unknown_state_takes_nothing() {
        let table = PendingLogins::new().unwrap();
        assert!(table.take("no-such-state").is_none());
        assert_eq!(table.consumed_len(), 0);
    }

    #[test]
    fn unknown_subject_audit_fields_carry_issuer_and_subject_verbatim() {
        let fields = unknown_subject_fields(
            "rqh-00000000000000ab",
            "https://issuer.example.test",
            "subject-mallory",
        );
        assert_eq!(fields[0].0, "request_id");
        assert_eq!(fields[0].1, serde_json::Value::from("rqh-00000000000000ab"));
        assert_eq!(fields[1].0, "issuer");
        assert_eq!(
            fields[1].1,
            serde_json::Value::from("https://issuer.example.test")
        );
        assert_eq!(fields[2].0, "subject");
        assert_eq!(fields[2].1, serde_json::Value::from("subject-mallory"));
    }

    /// Replaces the old fixed-table cap test: the defect was that 32 live
    /// entries refused every further login. Now no count of started logins
    /// blocks another, and none of them displaces an earlier one.
    #[test]
    fn many_started_logins_neither_block_nor_displace_each_other() {
        let table = PendingLogins::new().unwrap();
        let (first, first_challenge, first_nonce) = table.start().unwrap();
        for _ in 0..1000 {
            assert!(table.start().is_some());
        }
        let (last, _, _) = table.start().unwrap();
        let (verifier, nonce) = table.take(&first).unwrap();
        assert_eq!(
            PkceCodeChallenge::from_code_verifier_sha256(&verifier).as_str(),
            first_challenge.as_str()
        );
        assert_eq!(nonce.secret(), first_nonce.secret());
        assert!(table.take(&last).is_some());
    }

    #[test]
    fn redeemed_secrets_match_what_the_login_sent() {
        let table = PendingLogins::new().unwrap();
        let (state, challenge, nonce) = table.start().unwrap();
        assert_eq!(state.len(), 43);
        let (verifier, taken_nonce) = table.take(&state).unwrap();
        assert!(verifier.secret().len() >= 43);
        assert_eq!(
            PkceCodeChallenge::from_code_verifier_sha256(&verifier).as_str(),
            challenge.as_str()
        );
        assert_eq!(taken_nonce.secret(), nonce.secret());
        // The verifier is not derivable from anything the browser holds.
        assert!(!state.contains(verifier.secret().as_str()));
    }

    #[test]
    fn tampered_state_is_refused_and_not_consumed() {
        let table = PendingLogins::new().unwrap();
        let (state, _, _) = table.start().unwrap();
        let raw = URL_SAFE_NO_PAD.decode(&state).unwrap();
        for index in 0..raw.len() {
            let mut tampered = raw.clone();
            tampered[index] ^= 0x01;
            assert!(
                table.take(&URL_SAFE_NO_PAD.encode(&tampered)).is_none(),
                "byte {index} flipped"
            );
        }
        assert!(table.take(&state[..42]).is_none(), "truncated");
        assert!(table.take(&format!("{state}AA")).is_none(), "extended");
        assert_eq!(table.consumed_len(), 0);
        assert!(table.take(&state).is_some(), "genuine state still redeems");
    }

    #[test]
    fn state_from_another_process_key_is_refused() {
        let ours = PendingLogins::new().unwrap();
        let theirs = PendingLogins::new().unwrap();
        let (state, _, _) = theirs.start().unwrap();
        assert!(ours.take(&state).is_none());
    }

    #[test]
    fn expired_state_is_refused() {
        let table = PendingLogins::new().unwrap();
        let issued_at = Instant::now();
        let (fresh, _, _) = table.start_at(issued_at).unwrap();
        let (stale, _, _) = table.start_at(issued_at).unwrap();
        let just_inside = issued_at + PENDING_LOGIN_TTL - Duration::from_secs(1);
        let past = issued_at + PENDING_LOGIN_TTL + Duration::from_secs(2);
        assert!(table.take_at(&fresh, just_inside).is_some());
        assert!(table.take_at(&stale, past).is_none());
    }

    #[test]
    fn consumed_set_stays_bounded_and_ages_out() {
        let table = PendingLogins::new().unwrap();
        let now = Instant::now();
        for _ in 0..MAX_CONSUMED_STATES + 50 {
            let (state, _, _) = table.start_at(now).unwrap();
            assert!(table.take_at(&state, now).is_some());
        }
        assert_eq!(table.consumed_len(), MAX_CONSUMED_STATES);
        let later = now + PENDING_LOGIN_TTL + Duration::from_secs(5);
        let (state, _, _) = table.start_at(later).unwrap();
        assert!(table.take_at(&state, later).is_some());
        assert_eq!(table.consumed_len(), 1, "aged-out entries swept");
    }

    #[test]
    fn states_are_unique() {
        let table = PendingLogins::new().unwrap();
        let (first, _, _) = table.start().unwrap();
        let (second, _, _) = table.start().unwrap();
        assert_ne!(first, second);
    }

    #[tokio::test]
    async fn error_page_escapes_provider_output() {
        let request_id = RequestId::mint();
        let response = error_page(
            StatusCode::BAD_REQUEST,
            "Login <refused>",
            "evil & \"quoted\"",
            request_id.as_str(),
        );
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body = axum::body::to_bytes(response.into_body(), 8192)
            .await
            .unwrap();
        let text = String::from_utf8(body.to_vec()).unwrap();
        assert!(text.contains("Login &lt;refused&gt;"), "{text}");
        assert!(text.contains("evil &amp; &quot;quoted&quot;"), "{text}");
        assert!(!text.contains("<refused>"), "{text}");
    }
}
