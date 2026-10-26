//! End-person login under `/api/v1/subject/*` (`docs/plans/end-person-authentication.md`
//! §3, P2).
//!
//! The OpenID Connect authorization-code flow with PKCE `S256`, a transaction-specific
//! `state` and `nonce`, and a browser-binding cookie, against the application's registered
//! provider route. The service owns the session authority; this adapter owns HTTP, cookies and
//! the one network egress: the code exchange, sent only to the route's registered token
//! endpoint (never a URL derived from the request), with no redirects followed, bounded
//! timeouts and a response size cap. The ID token is verified offline by the identity
//! register. `openidconnect` is deliberately not used (crypto-bigint exposure guard).
//!
//! Every failure is non-enumerating: JSON routes answer `401 invalid-token`; the browser
//! callback always redirects to `/me?signin=failed`. An unbound principal is indistinguishable
//! from a refused one.

use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex},
    time::Duration,
};

use axum::{
    Json,
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ratahq_service::{RedeemInvitationCommand, SubjectLoginRoute};
use ratahq_store::Store;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;

use super::{ApiError, ConsumerAppState};
use crate::{
    extract::StrictJson,
    peer::{KeyedRateLimiter, PeerAddress, RateLimiter, TrustedProxies, TrustedProxy, client_key},
};

/// The session cookie. Host-only, `Secure`, `HttpOnly`, `SameSite=Strict`.
pub const SESSION_COOKIE: &str = "__Host-ratahq-subject";
/// The login-transaction browser binding. `SameSite=Lax` so the provider's top-level redirect
/// back to the callback carries it.
pub const LOGIN_COOKIE: &str = "__Host-ratahq-subject-login";
/// Header carrying the per-session CSRF token on state-changing subject requests.
pub const CSRF_HEADER: &str = "x-csrf-token";
/// Lifetime of one pending sign-in. Long enough for a provider round trip, short enough that
/// an abandoned start soon frees its slot.
pub const LOGIN_TRANSACTION_TTL_SECONDS: u64 = 300;
/// Pending sign-ins held at once, in total.
pub const MAX_LOGIN_TRANSACTIONS: usize = 4096;
/// Pending sign-ins one client address may hold.
pub const MAX_PENDING_PER_PEER: usize = 8;
/// Pending sign-ins one provider route may hold, so one route cannot starve the others.
pub const MAX_PENDING_PER_ROUTE: usize = 512;
/// Starts per client address: a burst, then a steady refill.
pub const STARTS_BURST_PER_PEER: u32 = 10;
pub const STARTS_PER_SECOND_PER_PEER: f64 = 0.2;
/// Starts per provider route, across all client addresses: rotating addresses (for example
/// many IPv6 /64s) cannot fill one route's pending set faster than this.
pub const STARTS_BURST_PER_ROUTE: u32 = 64;
pub const STARTS_PER_SECOND_PER_ROUTE: f64 = 1.0;
/// Callbacks (each one code exchange) in flight at once, apart from every other read slot.
pub const MAX_CONCURRENT_CALLBACKS: usize = 16;
/// Token-endpoint response bound.
pub const MAX_TOKEN_RESPONSE_BYTES: usize = 64 * 1024;
const TOKEN_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const TOKEN_TOTAL_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_CODE_BYTES: usize = 2048;
/// Loopback token endpoints (the local test IdP) are reachable only in this crate's tests and
/// `dev-identity` builds; release builds send a code exchange to public addresses only.
const LOOPBACK_EGRESS_ALLOWED: bool = cfg!(any(test, feature = "dev-identity"));

#[derive(Clone)]
enum Purpose {
    Login,
    Redeem { invitation: String },
}

struct Transaction {
    application: String,
    route: String,
    nonce: String,
    code_verifier: String,
    binding_digest: [u8; 32],
    purpose: Purpose,
    created_at: u64,
    peer: IpAddr,
}

/// A resolver that refuses a token-endpoint host resolving to any non-public address, so a
/// registered name cannot be pointed at internal services (SSRF). Every resolved address must
/// be public; one private answer refuses the whole name.
struct PublicOnlyResolver {
    loopback_allowed: bool,
}

impl reqwest::dns::Resolve for PublicOnlyResolver {
    fn resolve(&self, name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        let host = name.as_str().to_owned();
        let loopback_allowed = self.loopback_allowed;
        Box::pin(async move {
            let addresses: Vec<SocketAddr> =
                tokio::net::lookup_host((host.as_str(), 0)).await?.collect();
            let acceptable = |address: &SocketAddr| {
                ratahq_identity::provider_route::is_public_ip(address.ip())
                    || (loopback_allowed && address.ip().is_loopback())
            };
            if addresses.is_empty() || !addresses.iter().all(acceptable) {
                return Err("token endpoint resolves to a non-public address".into());
            }
            let addresses: reqwest::dns::Addrs = Box::new(addresses.into_iter());
            Ok(addresses)
        })
    }
}

/// Whether the service may send a request to this URL's host at all: an IP-literal host must
/// be public (loopback only in development); a name is checked by [`PublicOnlyResolver`].
fn egress_host_acceptable(url: &str, loopback_allowed: bool) -> bool {
    let Ok(parsed) = url::Url::parse(url) else {
        return false;
    };
    let literal = match parsed.host() {
        Some(url::Host::Ipv4(v4)) => IpAddr::V4(v4),
        Some(url::Host::Ipv6(v6)) => IpAddr::V6(v6),
        Some(url::Host::Domain(_)) => return parsed.scheme() == "https" || loopback_allowed,
        None => return false,
    };
    ratahq_identity::provider_route::is_public_ip(literal)
        || (loopback_allowed && literal.is_loopback())
}

/// Server-side login transactions, their per-peer and per-route bounds, and the bounded
/// egress client.
pub struct SubjectLogins {
    transactions: Mutex<HashMap<String, Transaction>>,
    starts: RateLimiter,
    route_starts: KeyedRateLimiter<(String, String)>,
    trusted: Arc<TrustedProxies>,
    callbacks: Arc<Semaphore>,
    loopback_egress: bool,
    http: reqwest::Client,
}

impl std::fmt::Debug for SubjectLogins {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SubjectLogins")
            .finish_non_exhaustive()
    }
}

impl SubjectLogins {
    pub fn new() -> Result<Self, &'static str> {
        Self::with_trusted_proxy(TrustedProxies::new(TrustedProxy::None))
    }

    pub fn with_trusted_proxy(trusted: Arc<TrustedProxies>) -> Result<Self, &'static str> {
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(TOKEN_CONNECT_TIMEOUT)
            .timeout(TOKEN_TOTAL_TIMEOUT)
            // No ambient proxy: the address check below must see the real destination.
            .no_proxy()
            .dns_resolver(Arc::new(PublicOnlyResolver {
                loopback_allowed: LOOPBACK_EGRESS_ALLOWED,
            }))
            .build()
            .map_err(|_| "subject login HTTP client could not be built")?;
        Ok(Self {
            transactions: Mutex::new(HashMap::new()),
            starts: RateLimiter::new(STARTS_PER_SECOND_PER_PEER, STARTS_BURST_PER_PEER, 10_000),
            route_starts: KeyedRateLimiter::new(
                STARTS_PER_SECOND_PER_ROUTE,
                STARTS_BURST_PER_ROUTE,
                4096,
            ),
            trusted,
            callbacks: Arc::new(Semaphore::new(MAX_CONCURRENT_CALLBACKS)),
            loopback_egress: LOOPBACK_EGRESS_ALLOWED,
            http,
        })
    }

    /// Test-only: a different per-route bucket, so pending-cap tests can reach the cap.
    #[cfg(test)]
    pub(crate) fn with_route_bucket(mut self, burst: u32, per_second: f64) -> Self {
        self.route_starts = KeyedRateLimiter::new(per_second, burst, 4096);
        self
    }

    pub(crate) fn peer_key(&self, peer: Option<PeerAddress>, headers: &HeaderMap) -> IpAddr {
        client_key(peer, headers, &self.trusted)
    }

    /// Admit one start for `peer`: its token bucket, then the per-peer, per-route and global
    /// pending bounds. A refusal is the collapsed `503 dependency-unavailable` shed.
    fn insert(&self, state: String, transaction: Transaction, now: u64) -> Result<(), ApiError> {
        let mut transactions = self
            .transactions
            .lock()
            .map_err(|_| ApiError::DependencyUnavailable)?;
        transactions
            .retain(|_, held| now.saturating_sub(held.created_at) < LOGIN_TRANSACTION_TTL_SECONDS);
        let per_peer = transactions
            .values()
            .filter(|held| held.peer == transaction.peer)
            .count();
        let per_route = transactions
            .values()
            .filter(|held| {
                held.application == transaction.application && held.route == transaction.route
            })
            .count();
        if transactions.len() >= MAX_LOGIN_TRANSACTIONS
            || per_peer >= MAX_PENDING_PER_PEER
            || per_route >= MAX_PENDING_PER_ROUTE
        {
            return Err(ApiError::DependencyUnavailable);
        }
        transactions.insert(state, transaction);
        Ok(())
    }

    /// Remove and return the transaction: single use whatever the callback's outcome.
    fn take(&self, state: &str, now: u64) -> Option<Transaction> {
        let transaction = self.transactions.lock().ok()?.remove(state)?;
        (now.saturating_sub(transaction.created_at) < LOGIN_TRANSACTION_TTL_SECONDS)
            .then_some(transaction)
    }
}

fn random_token() -> Result<String, ApiError> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| ApiError::DependencyUnavailable)?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn digest(value: &str) -> [u8; 32] {
    Sha256::digest(value.as_bytes()).into()
}

fn refused() -> ApiError {
    ApiError::TypedRefusal {
        status: StatusCode::UNAUTHORIZED,
        code: "invalid-token",
        detail: "the sign-in could not be completed".to_owned(),
    }
}

/// The one value of `name` across every `Cookie` header, or `None` when absent or ambiguous
/// (a duplicate may be a planted sibling cookie and is never guessed between).
pub(crate) fn cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let mut found = None;
    for value in headers.get_all(header::COOKIE) {
        let Ok(text) = value.to_str() else {
            return None;
        };
        for pair in text.split(';') {
            let Some((key, value)) = pair.trim().split_once('=') else {
                continue;
            };
            if key == name {
                if found.is_some() {
                    return None;
                }
                found = Some(value.to_owned());
            }
        }
    }
    found
}

fn set_cookie(name: &str, value: &str, same_site: &str, max_age: u64) -> Option<HeaderValue> {
    HeaderValue::from_str(&format!(
        "{name}={value}; Path=/; Secure; HttpOnly; SameSite={same_site}; Max-Age={max_age}"
    ))
    .ok()
}

fn clear_cookie(name: &str, same_site: &str) -> Option<HeaderValue> {
    set_cookie(name, "", same_site, 0)
}

fn no_store(response: &mut Response) {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectLoginRequest {
    pub application: String,
    pub route: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectInvitationRequest {
    pub application: String,
    pub route: String,
    pub invitation: String,
}

fn authorization_url(
    route: &SubjectLoginRoute,
    state: &str,
    nonce: &str,
    code_verifier: &str,
) -> Result<String, ApiError> {
    let mut url = url::Url::parse(&route.authorization_endpoint)
        .map_err(|_| ApiError::DependencyUnavailable)?;
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(code_verifier.as_bytes()));
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", &route.client_id)
        .append_pair("redirect_uri", &route.redirect_uri)
        .append_pair("scope", "openid")
        .append_pair("state", state)
        .append_pair("nonce", nonce)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256");
    Ok(url.to_string())
}

async fn start<S: Store + 'static>(
    state: &ConsumerAppState<S>,
    headers: &HeaderMap,
    peer: Option<PeerAddress>,
    application: String,
    route_id: String,
    purpose: Purpose,
) -> Result<Response, ApiError> {
    let peer = state.subject.peer_key(peer, headers);
    if !state.subject.starts.allow(peer) {
        return Err(ApiError::DependencyUnavailable);
    }
    // The route is read from the last published authority: no writer lock for an anonymous
    // start.
    let (read, now) = state.read_for_authorized_now()?;
    let route = read
        .subject_login_route(&application, &route_id)
        .map_err(|_| refused())?;
    // Only registered routes reach the per-route bucket, so its keys are bounded.
    if !state
        .subject
        .route_starts
        .allow((route.application.clone(), route.route.clone()))
    {
        return Err(ApiError::DependencyUnavailable);
    }
    let (transaction_state, nonce, code_verifier, binding) = (
        random_token()?,
        random_token()?,
        random_token()?,
        random_token()?,
    );
    let url = authorization_url(&route, &transaction_state, &nonce, &code_verifier)?;
    state.subject.insert(
        transaction_state,
        Transaction {
            application: route.application,
            route: route.route,
            nonce,
            code_verifier,
            binding_digest: digest(&binding),
            purpose,
            created_at: now,
            peer,
        },
        now,
    )?;
    // Session rotation: this start is a same-site fetch, so a presented `SameSite=Strict`
    // session cookie is visible here (it is not on the provider's cross-site redirect back).
    // It is revoked before the new sign-in can complete.
    let presented = cookie(headers, SESSION_COOKIE);
    if let Some(handle) = presented.clone() {
        state
            .run_mutation(move |service, now| {
                Box::pin(async move {
                    service
                        .revoke_subject_session_at_login(&handle, now)
                        .await
                        .map_err(|_| ApiError::DependencyUnavailable)
                })
            })
            .await?;
    }
    let mut response = Json(serde_json::json!({ "authorization_url": url })).into_response();
    if let Some(cookie) = set_cookie(LOGIN_COOKIE, &binding, "Lax", LOGIN_TRANSACTION_TTL_SECONDS) {
        response.headers_mut().append(header::SET_COOKIE, cookie);
    }
    if presented.is_some()
        && let Some(cleared) = clear_cookie(SESSION_COOKIE, "Strict")
    {
        response.headers_mut().append(header::SET_COOKIE, cleared);
    }
    no_store(&mut response);
    Ok(response)
}

/// `POST /subject/login`: begin a login. Returns the provider authorization URL.
pub(crate) async fn begin_login<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    peer: Option<axum::Extension<PeerAddress>>,
    headers: HeaderMap,
    StrictJson(request): StrictJson<SubjectLoginRequest>,
) -> Result<Response, ApiError> {
    start(
        &state,
        &headers,
        peer.map(|axum::Extension(peer)| peer),
        request.application,
        request.route,
        Purpose::Login,
    )
    .await
}

/// `POST /subject/invitations/redeem`: begin a redemption; the invitation is held
/// server-side in the transaction and never travels in a URL.
pub(crate) async fn begin_redemption<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    peer: Option<axum::Extension<PeerAddress>>,
    headers: HeaderMap,
    StrictJson(request): StrictJson<SubjectInvitationRequest>,
) -> Result<Response, ApiError> {
    if request.invitation.len() > 128 {
        return Err(refused());
    }
    start(
        &state,
        &headers,
        peer.map(|axum::Extension(peer)| peer),
        request.application,
        request.route,
        Purpose::Redeem {
            invitation: request.invitation,
        },
    )
    .await
}

#[derive(Debug, Deserialize)]
pub struct CallbackQuery {
    state: Option<String>,
    code: Option<String>,
    iss: Option<String>,
}

fn redirect_to_me(outcome: &str) -> Response {
    let mut response = (
        StatusCode::SEE_OTHER,
        [(header::LOCATION, format!("/me?signin={outcome}"))],
    )
        .into_response();
    if let Some(cookie) = clear_cookie(LOGIN_COOKIE, "Lax") {
        response.headers_mut().append(header::SET_COOKIE, cookie);
    }
    no_store(&mut response);
    response
}

#[derive(Deserialize)]
struct TokenResponse {
    id_token: String,
}

/// The code exchange. The URL is the route's registered token endpoint; nothing from the
/// callback request reaches it but the opaque `code`, sent in the form body.
async fn exchange_code(
    http: &reqwest::Client,
    route: &SubjectLoginRoute,
    code: &str,
    code_verifier: &str,
) -> Option<String> {
    let mut response = http
        .post(&route.token_endpoint)
        .header(header::ACCEPT, "application/json")
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code),
            ("redirect_uri", route.redirect_uri.as_str()),
            ("client_id", route.client_id.as_str()),
            ("code_verifier", code_verifier),
        ])
        .send()
        .await
        .ok()?;
    if response.status() != reqwest::StatusCode::OK
        || response
            .content_length()
            .is_some_and(|length| length > MAX_TOKEN_RESPONSE_BYTES as u64)
    {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if body.len() + chunk.len() > MAX_TOKEN_RESPONSE_BYTES {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    serde_json::from_slice::<TokenResponse>(&body)
        .ok()
        .map(|token| token.id_token)
}

/// `GET /subject/login/callback`: the provider's redirect back.
pub(crate) async fn login_callback<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    Query(query): Query<CallbackQuery>,
) -> Response {
    // Its own concurrency bound: a flood of callbacks cannot take the shared read slots.
    let Ok(_permit) = Arc::clone(&state.subject.callbacks).try_acquire_owned() else {
        return redirect_to_me("failed");
    };
    match complete_callback(&state, &headers, query).await {
        Ok(response) => response,
        Err(()) => redirect_to_me("failed"),
    }
}

async fn complete_callback<S: Store + 'static>(
    state: &ConsumerAppState<S>,
    headers: &HeaderMap,
    query: CallbackQuery,
) -> Result<Response, ()> {
    let now = state.trusted_unix_now().map_err(|_| ())?;
    let transaction = state
        .subject
        .take(query.state.as_deref().ok_or(())?, now)
        .ok_or(())?;
    let binding = cookie(headers, LOGIN_COOKIE).ok_or(())?;
    if !bool::from(digest(&binding).ct_eq(&transaction.binding_digest)) {
        return Err(());
    }
    let code = query
        .code
        .filter(|code| !code.is_empty() && code.len() <= MAX_CODE_BYTES)
        .ok_or(())?;
    let (read, _) = state.read_for_authorized_now().map_err(|_| ())?;
    let route = read
        .subject_login_route(&transaction.application, &transaction.route)
        .map_err(|_| ())?;
    // Mix-up defense (RFC 9207): the authorization response must carry `iss`, and it must be
    // the route's own issuer. A response without it is refused.
    if query.iss.as_deref() != Some(route.issuer.as_str()) {
        return Err(());
    }
    if !egress_host_acceptable(&route.token_endpoint, state.subject.loopback_egress) {
        return Err(());
    }
    let id_token = exchange_code(
        &state.subject.http,
        &route,
        &code,
        &transaction.code_verifier,
    )
    .await
    .ok_or(())?;
    match transaction.purpose {
        Purpose::Login => {
            let previous = cookie(headers, SESSION_COOKIE);
            let (application, route_id, nonce) = (
                transaction.application,
                transaction.route,
                transaction.nonce,
            );
            let issued = state
                .run_mutation(move |service, now| {
                    Box::pin(async move {
                        service
                            .complete_subject_login(
                                &application,
                                &route_id,
                                &id_token,
                                &nonce,
                                previous.as_deref(),
                                now,
                            )
                            .await
                            .map_err(|_| refused())
                    })
                })
                .await
                .map_err(|_| ())?;
            let mut response = redirect_to_me("ok");
            if let Some(cookie) = set_cookie(
                SESSION_COOKIE,
                &issued.handle,
                "Strict",
                ratahq_service::persistence::subject::SUBJECT_SESSION_ABSOLUTE_SECONDS,
            ) {
                response.headers_mut().append(header::SET_COOKIE, cookie);
            }
            Ok(response)
        }
        Purpose::Redeem { invitation } => {
            let command = RedeemInvitationCommand {
                created_at_unix_seconds: now,
                application: transaction.application,
                route: transaction.route,
                invitation,
                id_token,
                nonce: transaction.nonce,
            };
            state
                .run_mutation(move |service, now| {
                    Box::pin(async move {
                        service
                            .redeem_subject_invitation(command, now)
                            .await
                            .map_err(|_| refused())
                    })
                })
                .await
                .map_err(|_| ())?;
            Ok(redirect_to_me("redeemed"))
        }
    }
}

/// `GET /subject/session`: the caller's own session, revalidated at use.
pub(crate) async fn session_info<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let handle = cookie(&headers, SESSION_COOKIE).ok_or_else(refused)?;
    let view = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .subject_session(&handle, now)
                    .await
                    .map_err(|_| refused())
            })
        })
        .await?;
    let mut response = Json(view).into_response();
    no_store(&mut response);
    Ok(response)
}

/// `POST /subject/logout`: revoke the caller's session. Requires the session's CSRF token.
pub(crate) async fn logout<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let handle = cookie(&headers, SESSION_COOKIE).ok_or_else(refused)?;
    let csrf = headers
        .get(CSRF_HEADER)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
        .ok_or_else(refused)?;
    state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .logout_subject_session(&handle, &csrf, now)
                    .await
                    .map_err(|_| refused())
            })
        })
        .await?;
    let mut response = StatusCode::NO_CONTENT.into_response();
    if let Some(cookie) = clear_cookie(SESSION_COOKIE, "Strict") {
        response.headers_mut().insert(header::SET_COOKIE, cookie);
    }
    no_store(&mut response);
    Ok(response)
}
