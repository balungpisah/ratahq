//! End-person login under `/api/v1/subject/*` (`docs/plans/end-person-authentication.md`
//! §3, P2).
//!
//! The OpenID Connect authorization-code flow with PKCE `S256`, a transaction-specific
//! `state` and `nonce`, and a browser-binding cookie, against the application's registered
//! provider route. The service owns the session authority; this adapter owns HTTP, cookies and
//! the network egress: the code exchange, sent only to the route's registered token endpoint
//! (never a URL derived from the request), and the key refresh of [`super::provider_keys`],
//! both with no redirects followed, bounded timeouts and a response size cap. The ID token is verified offline by the identity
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
    extract::{Query, State, rejection::QueryRejection},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ratahq_service::{
    LinkedAccountDecision, RedeemInvitationCommand, SubjectLoginRoute, TokenEndpointAuthentication,
};
use ratahq_store::Store;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tokio::sync::Semaphore;

use super::{ApiError, ConsumerAppState, map_protected_error, provider_keys::ProviderKeyRefreshes};
use crate::{
    extract::{IdempotencyKey, StrictJson},
    peer::{KeyedRateLimiter, PeerAddress, RateLimiter, TrustedProxies, TrustedProxy, client_key},
    telemetry,
};

#[path = "subject/accounts.rs"]
pub(crate) mod accounts;
#[path = "subject/passkeys.rs"]
pub(crate) mod passkeys;
#[path = "subject/returns.rs"]
pub(crate) mod returns;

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
/// Recovery-code attempts per client address: a small burst, then one a minute.
pub const RECOVERY_ATTEMPTS_BURST_PER_PEER: u32 = 5;
pub const RECOVERY_ATTEMPTS_PER_SECOND_PER_PEER: f64 = 1.0 / 60.0;
/// Recovery-code attempts per membership (whatever the address): a small burst, then one
/// every five minutes, so rotating addresses cannot brute-force one person's codes.
pub const RECOVERY_ATTEMPTS_BURST_PER_MEMBERSHIP: u32 = 5;
pub const RECOVERY_ATTEMPTS_PER_SECOND_PER_MEMBERSHIP: f64 = 1.0 / 300.0;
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
    Redeem {
        invitation: String,
    },
    /// A step-up for one action, continuing exactly one live session (by verifier: the
    /// provider's cross-site redirect back carries no `SameSite=Strict` session cookie).
    StepUp {
        action: ratahq_identity::StepUpAction,
        session_verifier: String,
    },
    /// The second transaction of a link: the new principal's own fresh login, continuing the
    /// stepped-up session.
    Link {
        session_verifier: String,
    },
    /// A sign-in that only names the provider account a person wants to come back with.
    ReturnRequest,
    /// The sign-in that completes an approved return.
    ReturnCompletion,
}

impl Purpose {
    /// The provider has to authenticate the person anew (`prompt=login`, `max_age=0`). For a
    /// return, so that nobody names or uses the account this browser happens to be signed in to.
    fn fresh_authentication(&self) -> bool {
        !matches!(self, Self::Login | Self::Redeem { .. })
    }

    /// Whether the start ends the session of this browser: another sign-in replaces it.
    fn replaces_session(&self) -> bool {
        matches!(
            self,
            Self::Login | Self::Redeem { .. } | Self::ReturnCompletion
        )
    }

    fn is_return(&self) -> bool {
        matches!(self, Self::ReturnRequest | Self::ReturnCompletion)
    }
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

/// A resolver that refuses a provider host resolving to any non-public address, so a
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
                return Err("the provider host resolves to a non-public address".into());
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

/// Lifetime of one workload-initiated claim link (15 minutes). The link stays valid until it
/// expires; a second acceptance refuses because the membership is claimed by then.
pub const CLAIM_LINK_TTL_SECONDS: u64 = 15 * 60;
/// Pending claim links held in memory at once.
pub const MAX_PENDING_CLAIM_LINKS: usize = 4096;

#[derive(Clone)]
pub(crate) struct PendingClaimLink {
    pub(crate) membership_id: ratahq_identity::domain::MembershipId,
    pub(crate) ceremony_id: String,
    pub(crate) expires_at: u64,
}

/// Server-side login transactions, pending claim links, their per-peer and per-route
/// bounds, and the bounded egress client.
pub struct SubjectLogins {
    transactions: Mutex<HashMap<String, Transaction>>,
    claim_links: Mutex<HashMap<[u8; 32], PendingClaimLink>>,
    starts: RateLimiter,
    route_starts: KeyedRateLimiter<(String, String)>,
    recovery_peers: RateLimiter,
    recovery_memberships: KeyedRateLimiter<String>,
    objections: RateLimiter,
    request_codes: Mutex<returns::ShownRequestCodes>,
    trusted: Arc<TrustedProxies>,
    callbacks: Arc<Semaphore>,
    loopback_egress: bool,
    http: reqwest::Client,
    key_refreshes: ProviderKeyRefreshes,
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
            claim_links: Mutex::new(HashMap::new()),
            starts: RateLimiter::new(STARTS_PER_SECOND_PER_PEER, STARTS_BURST_PER_PEER, 10_000),
            route_starts: KeyedRateLimiter::new(
                STARTS_PER_SECOND_PER_ROUTE,
                STARTS_BURST_PER_ROUTE,
                4096,
            ),
            recovery_peers: RateLimiter::new(
                RECOVERY_ATTEMPTS_PER_SECOND_PER_PEER,
                RECOVERY_ATTEMPTS_BURST_PER_PEER,
                10_000,
            ),
            recovery_memberships: KeyedRateLimiter::new(
                RECOVERY_ATTEMPTS_PER_SECOND_PER_MEMBERSHIP,
                RECOVERY_ATTEMPTS_BURST_PER_MEMBERSHIP,
                4096,
            ),
            objections: RateLimiter::new(
                returns::OBJECTIONS_PER_SECOND_PER_PEER,
                returns::OBJECTIONS_BURST_PER_PEER,
                10_000,
            ),
            request_codes: Mutex::new(HashMap::new()),
            trusted,
            callbacks: Arc::new(Semaphore::new(MAX_CONCURRENT_CALLBACKS)),
            loopback_egress: LOOPBACK_EGRESS_ALLOWED,
            http,
            key_refreshes: ProviderKeyRefreshes::default(),
        })
    }

    /// Test-only: a different per-route bucket, so pending-cap tests can reach the cap.
    #[cfg(test)]
    pub(crate) fn with_route_bucket(mut self, burst: u32, per_second: f64) -> Self {
        self.route_starts = KeyedRateLimiter::new(per_second, burst, 4096);
        self
    }

    pub(super) fn key_refreshes(&self) -> &ProviderKeyRefreshes {
        &self.key_refreshes
    }

    /// The bounded client, when the service may send a request to this registered URL at all.
    pub(super) fn egress_client(&self, url: &str) -> Option<&reqwest::Client> {
        egress_host_acceptable(url, self.loopback_egress).then_some(&self.http)
    }

    pub(crate) fn peer_key(&self, peer: Option<PeerAddress>, headers: &HeaderMap) -> IpAddr {
        client_key(peer, headers, &self.trusted)
    }

    /// Store one short-lived claim link keyed by the SHA-256 digest of its token.
    fn insert_claim_link(
        &self,
        token_digest: [u8; 32],
        link: PendingClaimLink,
        now: u64,
    ) -> Result<(), ApiError> {
        let mut links = self
            .claim_links
            .lock()
            .map_err(|_| ApiError::DependencyUnavailable)?;
        links.retain(|_, held| now < held.expires_at);
        if links.len() >= MAX_PENDING_CLAIM_LINKS {
            return Err(ApiError::DependencyUnavailable);
        }
        links.insert(token_digest, link);
        Ok(())
    }

    /// The live claim link a token names. Looking never uses it up: once its membership is
    /// claimed the register refuses another claim, and the same request again still finds it
    /// and is answered with its receipt.
    fn claim_link(&self, token_digest: &[u8; 32], now: u64) -> Option<PendingClaimLink> {
        let links = self.claim_links.lock().ok()?;
        let link = links.get(token_digest)?;
        (now < link.expires_at).then(|| link.clone())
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

/// Recovery attempts deliberately collapse all caller/input refusals to `invalid-token`, but
/// must still surface persistence and service-health failures as dependency errors. Mapping every
/// `ServiceError` to `refused()` would turn a committed/ambiguous store failure into a misleading
/// authentication failure and strand the one-use recovery code.
fn map_recovery_attempt_error(error: ratahq_service::ServiceError) -> ApiError {
    match error {
        ratahq_service::ServiceError::ConsumerRefused { .. }
        | ratahq_service::ServiceError::Identity(_) => refused(),
        other => map_protected_error(other),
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
    fresh_authentication: bool,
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
    if fresh_authentication {
        url.query_pairs_mut()
            .append_pair("prompt", "login")
            .append_pair("max_age", "0")
            // Some providers send the time of the last sign-in only when it is asked for by
            // name (OpenID Connect Core §5.5.1), and the step-up is refused without it.
            .append_pair("claims", r#"{"id_token":{"auth_time":{"essential":true}}}"#);
    }
    Ok(url.to_string())
}

/// Whether a limiter refused the request, counting it if so.
fn rate_limited(allowed: bool) -> bool {
    if !allowed {
        telemetry::metrics().record_subject_rate_limited();
    }
    !allowed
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
    if rate_limited(state.subject.starts.allow(peer)) {
        return Err(ApiError::DependencyUnavailable);
    }
    // The route is read from the last published authority: no writer lock for an anonymous
    // start.
    let (read, now) = state.read_for_authorized_now()?;
    let route = if purpose.is_return() {
        read.return_login_route(&application, &route_id)
    } else {
        read.subject_login_route(&application, &route_id)
    }
    .map_err(|_| refused())?;
    // Only registered routes reach the per-route bucket, so its keys are bounded.
    if rate_limited(
        state
            .subject
            .route_starts
            .allow((route.application.clone(), route.route.clone())),
    ) {
        return Err(ApiError::DependencyUnavailable);
    }
    // Nobody is sent to a provider whose answer could not be exchanged.
    if route.token_endpoint_authentication == TokenEndpointAuthentication::SecretMissing {
        telemetry::log(
            telemetry::Level::Warn,
            "provider-client-secret-missing",
            &[
                ("application", route.application.as_str().into()),
                ("route", route.route.as_str().into()),
            ],
        );
        return Err(refused());
    }
    let (transaction_state, nonce, code_verifier, binding) = (
        random_token()?,
        random_token()?,
        random_token()?,
        random_token()?,
    );
    let replaces_session = purpose.replaces_session();
    let url = authorization_url(
        &route,
        &transaction_state,
        &nonce,
        &code_verifier,
        purpose.fresh_authentication(),
    )?;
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
    // Verify via the lock-free read path that the cookie actually names an active session
    // before acquiring the global writer mutex, so unauthenticated random cookies cannot
    // serialize behind the writer lock. A session-bound flow (step-up, link) continues that
    // session instead; its callback rotates it.
    let presented = cookie(headers, SESSION_COOKIE).filter(|_| replaces_session);
    if let Some(handle) = presented.clone()
        && read
            .has_active_subject_session(&handle)
            .await
            .map_err(|_| ApiError::DependencyUnavailable)?
    {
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
    redirect_to_me_with("signin", outcome)
}

fn redirect_to_me_with(flow: &str, outcome: &str) -> Response {
    let mut response = (
        StatusCode::SEE_OTHER,
        [(header::LOCATION, format!("/me?{flow}={outcome}"))],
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
    client_secret_refused: impl FnOnce(),
) -> Option<String> {
    let mut form = vec![
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", route.redirect_uri.as_str()),
        ("code_verifier", code_verifier),
    ];
    let request = http
        .post(&route.token_endpoint)
        .header(header::ACCEPT, "application/json");
    let request = match &route.token_endpoint_authentication {
        TokenEndpointAuthentication::Public => {
            form.push(("client_id", route.client_id.as_str()));
            request
        }
        // RFC 6749 §2.3.1: both parts are form-encoded first. The header is marked sensitive.
        TokenEndpointAuthentication::ClientSecret(held) => {
            let encoded =
                |bytes: &[u8]| -> String { url::form_urlencoded::byte_serialize(bytes).collect() };
            request.basic_auth(
                encoded(route.client_id.as_bytes()),
                Some(encoded(held.expose())),
            )
        }
        TokenEndpointAuthentication::SecretMissing => return None,
    };
    let response = request.form(&form).send().await.ok()?;
    if response.status() == reqwest::StatusCode::UNAUTHORIZED
        && matches!(
            route.token_endpoint_authentication,
            TokenEndpointAuthentication::ClientSecret(_)
        )
    {
        client_secret_refused();
    }
    let body = bounded_ok_body(response, MAX_TOKEN_RESPONSE_BYTES).await?;
    serde_json::from_slice::<TokenResponse>(&body)
        .ok()
        .map(|token| token.id_token)
}

/// The body of a `200` answer no longer than `limit`; anything else is refused.
pub(super) async fn bounded_ok_body(
    mut response: reqwest::Response,
    limit: usize,
) -> Option<Vec<u8>> {
    if response.status() != reqwest::StatusCode::OK
        || response
            .content_length()
            .is_some_and(|length| length > limit as u64)
    {
        return None;
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.ok()? {
        if body.len() + chunk.len() > limit {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
    Some(body)
}

/// `GET /subject/login/callback`: the provider's redirect back.
pub(crate) async fn login_callback<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    query: Result<Query<CallbackQuery>, QueryRejection>,
) -> Response {
    let Ok(Query(query)) = query else {
        return redirect_to_me("failed");
    };
    // Its own concurrency bound: a flood of callbacks cannot take the shared read slots.
    let Ok(_permit) = Arc::clone(&state.subject.callbacks).try_acquire_owned() else {
        return redirect_to_me("failed");
    };
    match complete_callback(&state, &headers, query).await {
        Ok(response) => response,
        Err((flow, outcome)) => redirect_to_me_with(flow, outcome),
    }
}

/// How a failed callback is reported: the flow it was, when known, and that it failed. The two
/// sign-ins of a return differ, because the person does something else after each.
type Failure = (&'static str, &'static str);

fn failure_of(purpose: &Purpose) -> Failure {
    match purpose {
        Purpose::Login | Purpose::Redeem { .. } => ("signin", "failed"),
        Purpose::StepUp { .. } => ("stepup", "failed"),
        Purpose::Link { .. } => ("link", "failed"),
        Purpose::ReturnRequest => ("return", "no-code"),
        Purpose::ReturnCompletion => ("return", "failed"),
    }
}

async fn complete_callback<S: Store + 'static>(
    state: &ConsumerAppState<S>,
    headers: &HeaderMap,
    query: CallbackQuery,
) -> Result<Response, Failure> {
    let failed = ("signin", "failed");
    let now = state.trusted_unix_now().map_err(|_| failed)?;
    let transaction = state
        .subject
        .take(query.state.as_deref().ok_or(failed)?, now)
        .ok_or(failed)?;
    let flow = failure_of(&transaction.purpose);
    let binding = cookie(headers, LOGIN_COOKIE).ok_or(flow)?;
    if !bool::from(digest(&binding).ct_eq(&transaction.binding_digest)) {
        return Err(flow);
    }
    let code = query
        .code
        .filter(|code| !code.is_empty() && code.len() <= MAX_CODE_BYTES)
        .ok_or(flow)?;
    let (read, _) = state.read_for_authorized_now().map_err(|_| flow)?;
    let route = read
        .subject_login_route(&transaction.application, &transaction.route)
        .map_err(|_| flow)?;
    // Mix-up defense (RFC 9207): the authorization response must carry `iss`, and it must be
    // the route's own issuer. A response without it is refused.
    if query.iss.as_deref() != Some(route.issuer.as_str()) {
        return Err(flow);
    }
    let http = state
        .subject
        .egress_client(&route.token_endpoint)
        .ok_or(flow)?;
    // The provider's 401 to a request carrying the client secret: most likely it expired.
    let client_secret_refused = || {
        telemetry::log(
            telemetry::Level::Warn,
            "provider-client-secret-refused",
            &[
                (
                    "application",
                    serde_json::Value::from(transaction.application.as_str()),
                ),
                ("route", serde_json::Value::from(transaction.route.as_str())),
            ],
        );
    };
    let id_token = exchange_code(
        http,
        &route,
        &code,
        &transaction.code_verifier,
        client_secret_refused,
    )
    .await
    .ok_or(flow)?;
    state
        .refresh_provider_keys_for_sign_in(&transaction.application, &transaction.route, &id_token)
        .await;
    let started_at = transaction.created_at;
    match transaction.purpose {
        Purpose::ReturnRequest => {
            returns::finish_request(state, &transaction, &id_token).map_err(|_| flow)
        }
        Purpose::ReturnCompletion => returns::finish_completion(state, transaction, id_token)
            .await
            .map_err(|_| flow),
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
                .map_err(|_| flow)?;
            let mut response = redirect_to_me("ok");
            set_session_cookie(&mut response, &issued.handle);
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
                .map_err(|_| flow)?;
            Ok(redirect_to_me("redeemed"))
        }
        Purpose::StepUp {
            action,
            session_verifier,
        } => {
            let (route_id, nonce) = (transaction.route, transaction.nonce);
            let issued = state
                .run_mutation(move |service, now| {
                    Box::pin(async move {
                        service
                            .complete_subject_step_up(
                                &session_verifier,
                                &route_id,
                                &id_token,
                                &nonce,
                                action,
                                started_at,
                                now,
                            )
                            .await
                            .map_err(|_| refused())
                    })
                })
                .await
                .map_err(|_| flow)?;
            let mut response = redirect_to_me_with("stepup", action.as_token());
            set_session_cookie(&mut response, &issued.handle);
            Ok(response)
        }
        Purpose::Link { session_verifier } => {
            let (route_id, nonce, transaction_state) = (
                transaction.route,
                transaction.nonce,
                query.state.unwrap_or_default(),
            );
            let outcome = state
                .run_mutation(move |service, now| {
                    Box::pin(async move {
                        service
                            .complete_subject_link(
                                &session_verifier,
                                &route_id,
                                &id_token,
                                &nonce,
                                &transaction_state,
                                started_at,
                                now,
                            )
                            .await
                            .map_err(|_| refused())
                    })
                })
                .await
                .map_err(|_| flow)?;
            Ok(match outcome {
                ratahq_service::persistence::subject::SubjectLinkOutcome::Linked { session } => {
                    let mut response = redirect_to_me_with("link", "ok");
                    // The link consumed the step-up: the session was rotated.
                    if let Some(issued) = session {
                        set_session_cookie(&mut response, &issued.handle);
                    }
                    response
                }
                // The person proved control of this account; that it is already bound
                // elsewhere is all they learn — no person, membership or application.
                ratahq_service::persistence::subject::SubjectLinkOutcome::AlreadyBound => {
                    redirect_to_me_with("link", "conflict")
                }
            })
        }
    }
}

fn set_session_cookie(response: &mut Response, handle: &str) {
    if let Some(cookie) = set_cookie(
        SESSION_COOKIE,
        handle,
        "Strict",
        ratahq_service::persistence::subject::SUBJECT_SESSION_ABSOLUTE_SECONDS,
    ) {
        response.headers_mut().append(header::SET_COOKIE, cookie);
    }
}

/// `GET /subject/session`: the caller's own session, revalidated at use.
pub(crate) async fn session_info<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let handle = cookie(&headers, SESSION_COOKIE).ok_or_else(refused)?;
    let (read, now) = state.read_for_authorized_now()?;
    let view = read
        .subject_session(&handle, now)
        .await
        .map_err(|_| refused())?;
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

/// The session cookie and CSRF header of a state-changing subject request.
fn session_and_csrf(headers: &HeaderMap) -> Result<(String, String), ApiError> {
    let handle = cookie(headers, SESSION_COOKIE).ok_or_else(refused)?;
    let csrf = headers
        .get(CSRF_HEADER)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
        .ok_or_else(refused)?;
    Ok((handle, csrf))
}

fn json_no_store(value: impl serde::Serialize) -> Response {
    let mut response = Json(value).into_response();
    no_store(&mut response);
    response
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectStepUpRequest {
    pub route: String,
    pub action: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectLinkRequest {
    pub route: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectUnlinkRequest {
    pub binding_ref: String,
    pub acknowledged_consequence: String,
}

/// `POST /subject/step-up`: begin a forced re-authentication (`prompt=login`, `max_age=0`)
/// for one action, bound to the caller's live session. Requires the session's CSRF token.
pub(crate) async fn begin_step_up<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    peer: Option<axum::Extension<PeerAddress>>,
    headers: HeaderMap,
    StrictJson(request): StrictJson<SubjectStepUpRequest>,
) -> Result<Response, ApiError> {
    let action = ratahq_identity::StepUpAction::from_token(&request.action).ok_or_else(|| {
        ApiError::MalformedRequest {
            reason: "action must be leave, link, unlink, recovery-codes, create-grant, add-passkey or cancel-passkey-removal; a passkey confirms link-account"
                .to_owned(),
        }
    })?;
    let (handle, csrf) = session_and_csrf(&headers)?;
    let admitted = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .begin_subject_step_up(&handle, &csrf, action, now)
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    start(
        &state,
        &headers,
        peer.map(|axum::Extension(peer)| peer),
        admitted.application,
        request.route,
        Purpose::StepUp {
            action,
            session_verifier: admitted.session_verifier,
        },
    )
    .await
}

/// `POST /subject/bindings/link`: begin the new principal's own fresh sign-in. The session
/// must already carry a fresh `link` step-up.
pub(crate) async fn begin_link<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    peer: Option<axum::Extension<PeerAddress>>,
    headers: HeaderMap,
    StrictJson(request): StrictJson<SubjectLinkRequest>,
) -> Result<Response, ApiError> {
    let (handle, csrf) = session_and_csrf(&headers)?;
    let admitted = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .begin_subject_link(&handle, &csrf, now)
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    start(
        &state,
        &headers,
        peer.map(|axum::Extension(peer)| peer),
        admitted.application,
        request.route,
        Purpose::Link {
            session_verifier: admitted.session_verifier,
        },
    )
    .await
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectRecordQuery {
    pub after_claim_id: Option<String>,
    pub limit: Option<u16>,
    pub account: Option<String>,
}

/// `GET /subject/record`: the person's own record (ordinary or rights session), with
/// optional cursor pagination (`after_claim_id`, `limit`).
pub(crate) async fn record<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    crate::extract::ApiQuery(query): crate::extract::ApiQuery<SubjectRecordQuery>,
) -> Result<Response, ApiError> {
    let handle = cookie(&headers, SESSION_COOKIE).ok_or_else(refused)?;
    let (read, now) = state.read_for_authorized_now()?;
    let view = read
        .subject_record_page(
            &handle,
            query.account.as_deref(),
            query.after_claim_id.as_deref(),
            query.limit,
            now,
        )
        .await
        .map_err(map_protected_error)?;
    Ok(json_no_store(view))
}

/// `GET /subject/bindings`: the session's membership's sign-in methods, by per-session
/// reference, each with what unlinking it would do now.
pub(crate) async fn bindings<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let handle = cookie(&headers, SESSION_COOKIE).ok_or_else(refused)?;
    let (read, now) = state.read_for_authorized_now()?;
    let view = read
        .subject_bindings(&handle, now)
        .await
        .map_err(map_protected_error)?;
    Ok(json_no_store(view))
}

/// `POST /subject/bindings/unlink`: unlink one sign-in method (fresh `unlink` step-up,
/// acknowledged consequence, CSRF, `Idempotency-Key`).
pub(crate) async fn unlink<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<SubjectUnlinkRequest>,
) -> Result<Response, ApiError> {
    if request.binding_ref.len() > 64 || request.acknowledged_consequence.len() > 64 {
        return Err(ApiError::MalformedRequest {
            reason: "binding_ref and acknowledged_consequence are bounded".to_owned(),
        });
    }
    let (handle, csrf) = session_and_csrf(&headers)?;
    let key = idempotency_key.into_inner();
    let (view, ended, successor) = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .subject_unlink(
                        &handle,
                        &csrf,
                        &key,
                        &request.binding_ref,
                        &request.acknowledged_consequence,
                        now,
                    )
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    let mut response = json_no_store(serde_json::json!({
        "result": view.result,
        "session_ended": ended,
    }));
    if let Some(issued) = successor {
        // The unlink consumed the step-up: the session was rotated.
        set_session_cookie(&mut response, &issued.handle);
    } else if ended && let Some(cleared) = clear_cookie(SESSION_COOKIE, "Strict") {
        response.headers_mut().append(header::SET_COOKIE, cleared);
    }
    Ok(response)
}

/// The body of a leave and of its end. Without linked accounts there is nothing to say.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectLeaveRequest {
    /// What becomes of each linked account when its person leaves RataHQ.
    #[serde(default)]
    pub linked_accounts: Vec<LinkedAccountDecision>,
}

fn decisions_of(request: Option<StrictJson<SubjectLeaveRequest>>) -> Vec<LinkedAccountDecision> {
    request.map_or_else(Vec::new, |StrictJson(request)| request.linked_accounts)
}

/// `POST /subject/memberships/current/leave`: leave the session's membership (fresh `leave`
/// step-up, CSRF, `Idempotency-Key`). Every session of the membership is fenced; the caller
/// receives a departure-class session that alone may close the departure.
pub(crate) async fn leave<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    idempotency_key: IdempotencyKey,
    request: Option<StrictJson<SubjectLeaveRequest>>,
) -> Result<Response, ApiError> {
    let (handle, csrf) = session_and_csrf(&headers)?;
    let key = idempotency_key.into_inner();
    let decisions = decisions_of(request);
    let (view, departure) = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .subject_leave(&handle, &csrf, &key, &decisions, now)
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    let mut response = json_no_store(serde_json::json!({ "result": view.result }));
    if let Some(issued) = departure {
        set_session_cookie(&mut response, &issued.handle);
    }
    Ok(response)
}

/// `POST /subject/memberships/current/close-departure`: close the departure as `terminated`
/// (departure session, fresh `leave` step-up, CSRF, `Idempotency-Key`). Every session of the
/// membership ends.
pub(crate) async fn close_departure<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    idempotency_key: IdempotencyKey,
    request: Option<StrictJson<SubjectLeaveRequest>>,
) -> Result<Response, ApiError> {
    let (handle, csrf) = session_and_csrf(&headers)?;
    let key = idempotency_key.into_inner();
    let decisions = decisions_of(request);
    let view = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .subject_close_departure(&handle, &csrf, &key, &decisions, now)
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    let mut response = json_no_store(serde_json::json!({ "result": view.result }));
    if let Some(cleared) = clear_cookie(SESSION_COOKIE, "Strict") {
        response.headers_mut().append(header::SET_COOKIE, cleared);
    }
    Ok(response)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectRecoveryAttemptRequest {
    pub application: String,
    pub code: String,
}

/// `POST /subject/recovery-codes`: enrol (or replace) the membership's recovery codes. Needs
/// a fresh `recovery-codes` step-up (consumed: the session is rotated), CSRF and
/// `Idempotency-Key`. The codes appear in this response only; an exact replay omits them.
pub(crate) async fn enroll_recovery_codes<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    idempotency_key: IdempotencyKey,
) -> Result<Response, ApiError> {
    let (handle, csrf) = session_and_csrf(&headers)?;
    let key = idempotency_key.into_inner();
    let (view, codes, successor) = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .enroll_subject_recovery_codes(&handle, &csrf, &key, now)
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    let mut result =
        serde_json::to_value(&view.result).map_err(|_| ApiError::DependencyUnavailable)?;
    if let (Some(codes), Some(object)) = (codes, result.as_object_mut()) {
        object.insert("codes".to_owned(), serde_json::json!(codes));
    }
    let mut response = json_no_store(serde_json::json!({ "result": result }));
    if let Some(issued) = successor {
        set_session_cookie(&mut response, &issued.handle);
    }
    Ok(response)
}

/// `POST /subject/recovery/attempts`: begin recovery with a recovery code — no provider
/// account needed. Limited per client address and per membership; every refusal (including
/// an exhausted per-membership budget) is the collapsed `401 invalid-token`.
pub(crate) async fn begin_recovery<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    peer: Option<axum::Extension<PeerAddress>>,
    headers: HeaderMap,
    StrictJson(request): StrictJson<SubjectRecoveryAttemptRequest>,
) -> Result<Response, ApiError> {
    if request.code.len() > 64 || request.application.len() > 128 {
        return Err(refused());
    }
    let peer = state
        .subject
        .peer_key(peer.map(|axum::Extension(peer)| peer), &headers);
    if rate_limited(state.subject.recovery_peers.allow(peer)) {
        return Err(ApiError::DependencyUnavailable);
    }
    let (read, _) = state.read_for_authorized_now()?;
    if let Some(key) = read.recovery_attempt_key(&request.code)
        && rate_limited(state.subject.recovery_memberships.allow(key))
    {
        return Err(refused());
    }
    let presented = cookie(&headers, SESSION_COOKIE);
    let started = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .begin_subject_recovery(
                        &request.application,
                        &request.code,
                        presented.as_deref(),
                        now,
                    )
                    .await
                    .map_err(map_recovery_attempt_error)
            })
        })
        .await?;
    let mut response = json_no_store(serde_json::json!({
        "result": started.receipt.result,
        "quarantine_until_unix_seconds": started.quarantine_until,
    }));
    if let Some(cookie) = set_cookie(
        SESSION_COOKIE,
        &started.session.handle,
        "Strict",
        ratahq_service::persistence::subject::SUBJECT_RECOVERY_SESSION_SECONDS,
    ) {
        response.headers_mut().append(header::SET_COOKIE, cookie);
    }
    Ok(response)
}

/// `POST /subject/recovery/contest`: contest the person's pending recovery from a provider
/// sign-in session (CSRF, `Idempotency-Key`). Every session of the person then ends.
pub(crate) async fn contest_recovery<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    idempotency_key: IdempotencyKey,
) -> Result<Response, ApiError> {
    let (handle, csrf) = session_and_csrf(&headers)?;
    let key = idempotency_key.into_inner();
    let view = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .subject_contest_recovery(&handle, &csrf, &key, now)
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    let mut response = json_no_store(serde_json::json!({ "result": view.result }));
    if let Some(cleared) = clear_cookie(SESSION_COOKIE, "Strict") {
        response.headers_mut().append(header::SET_COOKIE, cleared);
    }
    Ok(response)
}

/// `POST /memberships/{handle}/claim-links`: workload initiates a short-lived claim link for an
/// `Unclaimed` membership in its own application.
pub(crate) async fn issue_claim_link<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    token: crate::auth::BearerToken,
    crate::extract::ApiPath(handle): crate::extract::ApiPath<String>,
    _idempotency_key: IdempotencyKey,
) -> Result<Response, ApiError> {
    let (read, now) = state.read_for_authorized_now()?;
    let prepared = read
        .prepare_membership_claim_link(token.expose_to_service(), &handle, now)
        .map_err(map_protected_error)?;
    let claim_token = random_token()?;
    let mut ceremony_bytes = [0_u8; 8];
    getrandom::fill(&mut ceremony_bytes).map_err(|_| ApiError::DependencyUnavailable)?;
    let mut ceremony_id = String::from("claim-");
    for byte in ceremony_bytes {
        use std::fmt::Write as _;
        let _ = write!(ceremony_id, "{byte:02x}");
    }
    let expires_at = now.saturating_add(CLAIM_LINK_TTL_SECONDS);
    state.subject.insert_claim_link(
        digest(&claim_token),
        PendingClaimLink {
            membership_id: prepared.membership_id,
            ceremony_id: ceremony_id.clone(),
            expires_at,
        },
        now,
    )?;
    Ok(json_no_store(serde_json::json!({
        "result": {
            "membership_handle": prepared.membership_handle,
            "claim_token": claim_token,
            "ceremony_id": ceremony_id,
            "expires_at_unix_seconds": expires_at,
        }
    })))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectClaimAcceptRequest {
    pub claim_token: String,
}

/// The live claim link of a request, or the collapsed refusal.
fn presented_claim_link<S>(
    state: &ConsumerAppState<S>,
    claim_token: &str,
) -> Result<PendingClaimLink, ApiError>
where
    S: Store + 'static,
{
    if claim_token.is_empty() || claim_token.len() > 128 {
        return Err(ApiError::MalformedRequest {
            reason: "claim_token must be 1..=128 characters".to_owned(),
        });
    }
    let now = state.trusted_unix_now()?;
    state
        .subject
        .claim_link(&digest(claim_token), now)
        .ok_or_else(refused)
}

/// `POST /subject/claims/preview`: which application a claim link is for, before the person
/// accepts it. The token stays out of the URL; nothing changes.
pub(crate) async fn preview_claim_link<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    StrictJson(request): StrictJson<SubjectClaimAcceptRequest>,
) -> Result<Response, ApiError> {
    let (handle, csrf) = session_and_csrf(&headers)?;
    let link = presented_claim_link(&state, &request.claim_token)?;
    let (read, now) = state.read_for_authorized_now()?;
    let preview = read
        .subject_claim_preview(&handle, &csrf, &link.membership_id, now)
        .await
        .map_err(map_protected_error)?;
    Ok(json_no_store(serde_json::json!({
        "application": preview.application,
        "recovery_codes_saved": preview.recovery_codes_saved,
        "expires_at_unix_seconds": link.expires_at,
    })))
}

/// `POST /subject/claims/accept`: signed-in subject (authenticated via a RataHQ-core OIDC
/// route) accepts a workload-initiated claim link, re-parenting the `Unclaimed` membership
/// onto their canonical `SubjectId` without changing `membership_handle`. Confirmed with a
/// passkey; the application's own sign-in ends, and the session is rotated.
pub(crate) async fn accept_claim_link<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<SubjectClaimAcceptRequest>,
) -> Result<Response, ApiError> {
    let (handle, csrf) = session_and_csrf(&headers)?;
    let link = presented_claim_link(&state, &request.claim_token)?;
    let key = idempotency_key.into_inner();
    let (view, successor) = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .subject_accept_claim(
                        &handle,
                        &csrf,
                        &key,
                        link.membership_id,
                        link.ceremony_id,
                        now,
                    )
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    let mut response = json_no_store(serde_json::json!({ "result": view.result }));
    if let Some(issued) = successor {
        set_session_cookie(&mut response, &issued.handle);
    }
    Ok(response)
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectAccountQuery {
    /// One of the person's accounts, by its membership handle; the session's own without it.
    pub account: Option<String>,
}

/// `GET /subject/grants`: list all live presentation grants on one account.
pub(crate) async fn list_grants<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    crate::extract::ApiQuery(query): crate::extract::ApiQuery<SubjectAccountQuery>,
) -> Result<Response, ApiError> {
    let handle = cookie(&headers, SESSION_COOKIE).ok_or_else(refused)?;
    let (read, now) = state.read_for_authorized_now()?;
    let view = read
        .subject_grants(&handle, query.account.as_deref(), now)
        .await
        .map_err(map_protected_error)?;
    Ok(json_no_store(view))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectCreateGrantRequest {
    /// As [`SubjectAccountQuery::account`].
    #[serde(default)]
    pub account: Option<String>,
    pub owner_presentation_grant_id: String,
    pub purpose: ratahq_service::ContributionPurpose,
    pub recipient: String,
    pub period: ratahq_service::ContributionPeriod,
    pub expected_consent_revision: u64,
}

/// `POST /subject/grants`: `create-grant` step-up gated subject-controlled presentation grant creation.
pub(crate) async fn create_grant<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<SubjectCreateGrantRequest>,
) -> Result<Response, ApiError> {
    let (handle, csrf) = session_and_csrf(&headers)?;
    let key = idempotency_key.into_inner();
    let (view, successor) = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .subject_register_grant(
                        &handle,
                        request.account.as_deref(),
                        &csrf,
                        &key,
                        request.owner_presentation_grant_id,
                        request.purpose,
                        request.recipient,
                        request.period,
                        request.expected_consent_revision,
                        now,
                    )
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    let mut response = json_no_store(serde_json::json!({ "result": view.result }));
    if let Some(issued) = successor {
        set_session_cookie(&mut response, &issued.handle);
    }
    Ok(response)
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectNarrowGrantRequest {
    /// As [`SubjectAccountQuery::account`].
    #[serde(default)]
    pub account: Option<String>,
    pub period: ratahq_service::ContributionPeriod,
    pub expected_consent_revision: u64,
}

/// `POST /subject/grants/{grant_id}/narrow`: narrow an existing presentation grant on `/me`.
pub(crate) async fn narrow_grant<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    crate::extract::ApiPath(grant_id): crate::extract::ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<SubjectNarrowGrantRequest>,
) -> Result<Response, ApiError> {
    let (handle, csrf) = session_and_csrf(&headers)?;
    let key = idempotency_key.into_inner();
    let view = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .subject_narrow_grant(
                        &handle,
                        request.account.as_deref(),
                        &csrf,
                        &key,
                        grant_id,
                        request.period,
                        request.expected_consent_revision,
                        now,
                    )
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    Ok(json_no_store(serde_json::json!({ "result": view.result })))
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectWithdrawGrantRequest {
    /// As [`SubjectAccountQuery::account`].
    #[serde(default)]
    pub account: Option<String>,
    pub expected_consent_revision: u64,
}

/// `POST /subject/grants/{grant_id}/withdraw`: withdraw a presentation grant on `/me`.
pub(crate) async fn withdraw_grant<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    crate::extract::ApiPath(grant_id): crate::extract::ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<SubjectWithdrawGrantRequest>,
) -> Result<Response, ApiError> {
    let (handle, csrf) = session_and_csrf(&headers)?;
    let key = idempotency_key.into_inner();
    let view = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .subject_withdraw_grant(
                        &handle,
                        request.account.as_deref(),
                        &csrf,
                        &key,
                        grant_id,
                        request.expected_consent_revision,
                        now,
                    )
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    Ok(json_no_store(serde_json::json!({ "result": view.result })))
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectContestClaimRequest {
    /// As [`SubjectAccountQuery::account`].
    #[serde(default)]
    pub account: Option<String>,
    #[serde(default)]
    pub reason: Option<String>,
}

/// `POST /subject/claims/{claim_id}/contest`: record a `Dispute` lifecycle event directly
/// on a claim naming the signed-in subject's membership.
pub(crate) async fn contest_claim<S: Store + 'static>(
    State(state): State<ConsumerAppState<S>>,
    headers: HeaderMap,
    crate::extract::ApiPath(claim_id): crate::extract::ApiPath<String>,
    idempotency_key: IdempotencyKey,
    StrictJson(request): StrictJson<SubjectContestClaimRequest>,
) -> Result<Response, ApiError> {
    let reason = request
        .reason
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "subject-direct-contestation".to_owned());
    if reason.len() > 512 || reason.chars().any(char::is_control) {
        return Err(ApiError::MalformedRequest {
            reason: "reason must be bounded UTF-8 without control characters".to_owned(),
        });
    }
    let (handle, csrf) = session_and_csrf(&headers)?;
    let key = idempotency_key.into_inner();
    let view = state
        .run_mutation(move |service, now| {
            Box::pin(async move {
                service
                    .subject_contest_claim(
                        &handle,
                        request.account.as_deref(),
                        &csrf,
                        &key,
                        &claim_id,
                        &reason,
                        now,
                    )
                    .await
                    .map_err(map_protected_error)
            })
        })
        .await?;
    Ok(json_no_store(serde_json::json!({ "result": view.result })))
}

#[cfg(test)]
mod claim_link_tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[test]
    fn a_claim_link_is_found_until_it_expires() {
        let logins = SubjectLogins::new().unwrap();
        let now = 1_700_000_000_u64;
        let token_digest = digest("claim-secret-token-0001");
        let membership_id = ratahq_identity::MembershipId::new("mem-0001").unwrap();
        logins
            .insert_claim_link(
                token_digest,
                PendingClaimLink {
                    membership_id: membership_id.clone(),
                    ceremony_id: "claim-0123456789abcdef".to_owned(),
                    expires_at: now + CLAIM_LINK_TTL_SECONDS,
                },
                now,
            )
            .unwrap();
        // Looking does not use it up.
        for at in [now, now + CLAIM_LINK_TTL_SECONDS - 1] {
            let found = logins.claim_link(&token_digest, at).unwrap();
            assert_eq!(found.membership_id, membership_id);
            assert_eq!(found.ceremony_id, "claim-0123456789abcdef");
        }
        assert!(
            logins
                .claim_link(&token_digest, now + CLAIM_LINK_TTL_SECONDS)
                .is_none()
        );
    }
}
