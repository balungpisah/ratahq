//! Operator SSO: generic OpenID Connect login completing into standard sessions.
//!
//! `GET /operator/oidc/login` stores a pending login (PKCE verifier, nonce,
//! single-use state) and redirects the browser to the provider. The provider
//! returns to `GET /operator/oidc/callback`, where the shell exchanges the
//! code, validates the ID token (issuer, audience, signature over fresh JWKS,
//! expiry, nonce), checks the (`iss`, `sub`) allowlist, and mints the same
//! session cookie the token login issues. Every failure renders a small HTML
//! error page (these are browser navigations, not XHR).
//!
//! Provider traffic traverses the configured egress proxy as opaque CONNECT
//! tunnels; the HTTP client follows no redirects. Discovery and JWKS are
//! fetched fresh on every login and callback: logins are rare and human, so
//! freshness beats caching and there is no stale key material to reason about.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    extract::{Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use openidconnect::{
    AuthorizationCode, ClientId, ClientSecret, CsrfToken, EndpointMaybeSet, EndpointNotSet,
    EndpointSet, IssuerUrl, Nonce, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope,
    TokenResponse,
    core::{CoreAuthenticationFlow, CoreClient, CoreJsonWebKeySet, CoreProviderMetadata},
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

use crate::{
    app::ShellState,
    client_ip::{ClientPeer, client_key},
    config::OidcConfig,
    error::problem_response,
    request_id::RequestId,
    session::set_session_cookie,
    telemetry::{Level, log},
};

/// Pending logins are short-lived handshake state: a browser that does not
/// return from its provider within ten minutes starts over.
pub const PENDING_LOGIN_TTL: Duration = Duration::from_secs(600);
pub const MAX_PENDING_LOGINS: usize = 32;
/// Callback query values are opaque provider output; bound each one.
const MAX_CALLBACK_VALUE_BYTES: usize = 2048;

struct PendingLogin {
    verifier: PkceCodeVerifier,
    nonce: Nonce,
    created: Instant,
}

fn expired(now: Instant, pending: &PendingLogin) -> bool {
    now.saturating_duration_since(pending.created) > PENDING_LOGIN_TTL
}

/// Bounded server-side handshake table keyed by the `state` the browser
/// carries. No pre-session cookie exists, so the provider's return navigation
/// has no `SameSite` interplay; `state` is single-use and short-lived.
pub struct PendingLogins {
    inner: Mutex<HashMap<String, PendingLogin>>,
}

impl PendingLogins {
    pub fn new() -> Self {
        Self {
            inner: Mutex::new(HashMap::new()),
        }
    }

    /// Store one handshake. Returns the `state` to send, or `None` when
    /// entropy fails or the table is full after sweeping expired entries.
    pub fn start(&self) -> Option<(String, PkceCodeChallenge, Nonce)> {
        let mut state_bytes = [0_u8; 32];
        getrandom::fill(&mut state_bytes).ok()?;
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let nonce = Nonce::new_random();
        let state = URL_SAFE_NO_PAD.encode(state_bytes);
        let now = Instant::now();
        let mut table = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        table.retain(|_, pending| !expired(now, pending));
        if table.len() >= MAX_PENDING_LOGINS {
            return None;
        }
        table.insert(
            state.clone(),
            PendingLogin {
                verifier,
                nonce: nonce.clone(),
                created: now,
            },
        );
        Some((state, challenge, nonce))
    }

    /// Take one handshake by `state`. Single-use: the entry is removed
    /// whether it validates or not, so a callback URL never replays.
    pub fn take(&self, state: &str) -> Option<(PkceCodeVerifier, Nonce)> {
        let now = Instant::now();
        let mut table = self
            .inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let pending = table.remove(state)?;
        if expired(now, &pending) {
            return None;
        }
        Some((pending.verifier, pending.nonce))
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .len()
    }
}

impl Default for PendingLogins {
    fn default() -> Self {
        Self::new()
    }
}

/// Live OIDC state: validated config, one no-redirect HTTP client pinned to
/// the egress proxy (or direct for loopback test providers), and the
/// handshake table.
pub struct OidcState {
    config: OidcConfig,
    http: reqwest::Client,
    pending: PendingLogins,
}

impl OidcState {
    /// Build from validated config. `None` only when the HTTP client itself
    /// cannot be constructed; every URL was shape-checked at boot.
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
            pending: PendingLogins::new(),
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

/// Start an SSO login: store the handshake and redirect to the provider.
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
    let metadata = match CoreProviderMetadata::discover_async(issuer, &oidc.http).await {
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
            "Too many pending logins. Wait a minute and try again.",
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
    (
        StatusCode::FOUND,
        [(header::LOCATION, authorize_url.as_str())],
    )
        .into_response()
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
    let Some((verifier, nonce)) = oidc.pending.take(&state_value) else {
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
    let metadata = match CoreProviderMetadata::discover_async(issuer, &oidc.http).await {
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
    let jwks_url = metadata.jwks_uri().url().clone();
    let jwks_body = match oidc.http.get(jwks_url).send().await {
        Ok(response) if response.status().is_success() => match response.text().await {
            Ok(body) if body.len() <= 65536 => body,
            _ => {
                return error_page(
                    StatusCode::BAD_GATEWAY,
                    "Login failed",
                    "The sign-in service keys were unreadable. Try again.",
                    request_id.as_str(),
                );
            }
        },
        _ => {
            return error_page(
                StatusCode::BAD_GATEWAY,
                "Login failed",
                "The sign-in service keys were unreachable. Try again.",
                request_id.as_str(),
            );
        }
    };
    let jwks: CoreJsonWebKeySet = match serde_json::from_str(&jwks_body) {
        Ok(jwks) => jwks,
        Err(_) => {
            return error_page(
                StatusCode::BAD_GATEWAY,
                "Login failed",
                "The sign-in service keys were unreadable. Try again.",
                request_id.as_str(),
            );
        }
    };
    let Some(client) = oidc_client(config, metadata.set_jwks(jwks)) else {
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
        .request_async(&oidc.http)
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

    #[test]
    fn pending_roundtrip_is_single_use() {
        let table = PendingLogins::new();
        let (state, _, _) = table.start().unwrap();
        assert_eq!(table.len(), 1);
        assert!(table.take(&state).is_some());
        assert!(table.take(&state).is_none());
        assert_eq!(table.len(), 0);
    }

    #[test]
    fn unknown_state_takes_nothing() {
        let table = PendingLogins::new();
        assert!(table.take("no-such-state").is_none());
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

    #[test]
    fn table_caps_without_evicting_live_entries() {
        let table = PendingLogins::new();
        for _ in 0..MAX_PENDING_LOGINS {
            assert!(table.start().is_some());
        }
        assert_eq!(table.len(), MAX_PENDING_LOGINS);
        assert!(table.start().is_none());
        assert_eq!(table.len(), MAX_PENDING_LOGINS);
    }

    #[test]
    fn states_are_unique() {
        let table = PendingLogins::new();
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
