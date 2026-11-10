//! The HTTP transport: one origin, no redirects, no ambient proxy, bounded responses, and the
//! two bearer disciplines (a cached workload token, or one exchange per supplied assertion).

use std::{
    path::Path,
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use reqwest::{Client, Response, StatusCode, redirect::Policy};
use serde::Deserialize;
use serde_json::{Value, json};
use url::Url;

use crate::{
    CLIENT_ASSERTION_TYPE, Credential, Error,
    credential::read_bounded,
    endpoints, generate_idempotency_key,
    onboarding::PreparedCache,
    validate::{validate_idempotency_key, validate_origin, validate_token_audience_for},
};

pub(crate) const MAX_RESPONSE_BYTES: u64 = 4 * 1024 * 1024;

/// Largest RATAHQ_EDGE_ROOT bundle read; a private edge root is a few KiB.
const MAX_EDGE_ROOT_BYTES: u64 = 1024 * 1024;

/// Refresh the cached bearer token this many seconds before `expires_at`.
/// Tokens are short-lived workload credentials; cutting over early keeps a
/// token valid for the whole request it authorizes.
pub(crate) const TOKEN_REFRESH_SKEW_SECONDS: u64 = 30;

pub struct ConsumerClient {
    pub(crate) origin: Url,
    token_audience: String,
    http: Client,
    pub(crate) credential: Credential,
    token_cache: Mutex<TokenCache>,
    pub(crate) token_refresh: tokio::sync::Mutex<()>,
    /// Bound for waiting on `token_refresh`; equal to the HTTP timeout the client was built with.
    http_timeout: Duration,
    pub(crate) prepared_onboarding: Mutex<PreparedCache>,
}

/// A bearer token held in memory only: never logged, never written to disk,
/// refreshed before it expires. `generation` identifies the install so a
/// delayed 401 cannot drop a newer cache entry.
struct CachedToken {
    access_token: String,
    expires_at: u64,
    generation: u64,
}

struct TokenCache {
    token: Option<CachedToken>,
    /// Monotonic even when `token` is cleared, so a delayed 401 for an older
    /// generation cannot erase a newer install that reused the empty slot.
    last_generation: u64,
}

struct IssuedToken {
    access_token: String,
    generation: u64,
}

/// One exchange result, uncached. The bearer lives in the caller's frame only.
pub(crate) struct ExchangedToken {
    pub(crate) access_token: String,
    pub(crate) expires_at: u64,
    pub(crate) scope: Vec<String>,
}

/// The metadata an unlock check may show: expiry and scope, never the bearer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssertionGrant {
    pub expires_at: u64,
    pub scope: Vec<String>,
}

/// Exchange caller-supplied client assertions for single-use bearers.
///
/// Unlike [`ConsumerClient`], this holds no credential and keeps no token
/// cache: each call exchanges the supplied assertion exactly once and uses
/// the resulting bearer for one request. There is no 401 retry: with a fresh
/// token a 401 is authoritative, and re-exchanging the same assertion would
/// strike the service's assertion-replay protection. The shell's consumer
/// console uses this so a browser can act as an approved workload while its
/// seed never leaves the page.
pub struct AssertionBearer {
    pub(crate) http: Client,
    pub(crate) origin: Url,
}

/// The idempotency key a consequential write carries: the caller's, checked, or a fresh one.
pub(crate) fn write_key(supplied: Option<&str>) -> Result<String, Error> {
    match supplied {
        Some(value) => {
            validate_idempotency_key(value)?;
            Ok(value.to_owned())
        }
        None => generate_idempotency_key(),
    }
}

/// Read a `RATAHQ_EDGE_ROOT` PEM bundle: bounded, and holding at least one certificate. Every
/// HTTP client that talks to the edge (this client, and callers that build their own, such as the
/// shell's readiness probe) must load the trust anchors the same way.
pub fn load_edge_roots(path: &Path) -> Result<Vec<reqwest::Certificate>, Error> {
    let file = std::fs::File::open(path).map_err(|_| Error::InvalidEdgeRoot)?;
    let pem = read_bounded(file, MAX_EDGE_ROOT_BYTES)
        .map_err(|_| Error::InvalidEdgeRoot)?
        .ok_or(Error::InvalidEdgeRoot)?;
    let roots = reqwest::Certificate::from_pem_bundle(&pem).map_err(|_| Error::InvalidEdgeRoot)?;
    if roots.is_empty() {
        return Err(Error::InvalidEdgeRoot);
    }
    Ok(roots)
}

/// Build the process transport used by workload clients and unauthenticated probes.
///
/// The caller still chooses the error mapping appropriate to its surface, but all
/// request paths share the same redirect, proxy, and private-root policy.
pub fn build_http_client(timeout: Duration) -> Result<Client, Error> {
    // The origin is the only peer: never follow a redirect (the signed assertion and bearer
    // would be re-sent to the Location) and never route through an ambient
    // HTTP_PROXY/HTTPS_PROXY/ALL_PROXY, which would receive both.
    let mut builder = Client::builder()
        .timeout(timeout)
        .redirect(Policy::none())
        .no_proxy();
    // A private edge is signed by its own root. RATAHQ_EDGE_ROOT names a PEM bundle of one
    // or more root certificates that replaces the built-in web roots entirely: the origin
    // must chain to one of those roots. It is a trust-anchor set, not a pin of one leaf.
    let edge_root = std::env::var_os("RATAHQ_EDGE_ROOT");
    if let Some(path) = &edge_root {
        let roots = load_edge_roots(Path::new(path))?;
        builder = builder.tls_built_in_root_certs(false);
        for root in roots {
            builder = builder.add_root_certificate(root);
        }
    }
    // With RATAHQ_EDGE_ROOT set, a build failure is the root store refusing a certificate.
    builder.build().map_err(|_| {
        if edge_root.is_some() {
            Error::InvalidEdgeRoot
        } else {
            Error::Transport
        }
    })
}

/// Why a bounded response body could not be read.
#[derive(Debug)]
pub enum BoundedBodyError {
    TooLarge,
    Transport(reqwest::Error),
}

/// Read a response body of at most `limit` bytes, refusing a larger declared length before
/// reading and a larger streamed body as it arrives. A timeout bounds latency, not allocation.
pub async fn read_response_bounded(
    response: &mut Response,
    limit: u64,
) -> Result<Vec<u8>, BoundedBodyError> {
    if response
        .content_length()
        .is_some_and(|length| length > limit)
    {
        return Err(BoundedBodyError::TooLarge);
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(BoundedBodyError::Transport)?
    {
        if bytes.len() as u64 + chunk.len() as u64 > limit {
            return Err(BoundedBodyError::TooLarge);
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

pub(crate) async fn exchange_assertion(
    http: &Client,
    token_url: &Url,
    client_id: &str,
    assertion: &str,
    current: u64,
) -> Result<ExchangedToken, Error> {
    let response = http
        .post(token_url.clone())
        .json(&json!({
            "client_id": client_id,
            "client_assertion_type": CLIENT_ASSERTION_TYPE,
            "client_assertion": assertion
        }))
        .send()
        .await
        .map_err(|_| Error::Transport)?;
    let value = parse(response).await?;
    let token: TokenResponse = serde_json::from_value(value).map_err(|_| Error::ResponseJson)?;
    if token.token_type != "Bearer"
        || token.access_token.is_empty()
        || token.access_token.len() > 256
        || token.scope.is_empty()
        || token.scope.len() > 32
        || token.expires_at <= current
    {
        return Err(Error::ResponseJson);
    }
    Ok(ExchangedToken {
        access_token: token.access_token,
        expires_at: token.expires_at,
        scope: token.scope,
    })
}

pub(crate) async fn send_get(http: &Client, url: &Url, token: &str) -> Result<Value, Error> {
    parse(
        http.get(url.clone())
            .bearer_auth(token)
            .send()
            .await
            .map_err(|_| Error::Transport)?,
    )
    .await
}

/// Headers a bearer POST carries besides authorization. Reads that use POST (history) carry
/// no idempotency key: they change nothing, and the service does not accept one there.
#[derive(Clone, Copy, Default)]
pub(crate) struct PostHeaders<'a> {
    pub(crate) idempotency_key: Option<&'a str>,
    pub(crate) expected_epoch: Option<u64>,
    pub(crate) owner_presentation_grant_id: Option<&'a str>,
}

pub(crate) async fn send_post(
    http: &Client,
    url: &Url,
    body: &Value,
    headers: PostHeaders<'_>,
    token: &str,
) -> Result<Value, Error> {
    let mut request = http.post(url.clone()).bearer_auth(token);
    if let Some(key) = headers.idempotency_key {
        request = request.header("Idempotency-Key", key);
    }
    if let Some(epoch) = headers.expected_epoch {
        request = request.header("Expected-Participation-Epoch", epoch);
    }
    if let Some(grant_id) = headers.owner_presentation_grant_id {
        request = request.header("Owner-Presentation-Grant-Id", grant_id);
    }
    parse(
        request
            .json(body)
            .send()
            .await
            .map_err(|_| Error::Transport)?,
    )
    .await
}

pub(crate) async fn send_public_post(
    http: &Client,
    url: &Url,
    body: &Value,
) -> Result<Value, Error> {
    parse(
        http.post(url.clone())
            .json(body)
            .send()
            .await
            .map_err(|_| Error::Transport)?,
    )
    .await
}

impl ConsumerClient {
    pub fn new(
        origin: &str,
        token_audience: Option<&str>,
        credential: Credential,
        timeout: Duration,
    ) -> Result<Self, Error> {
        let origin = validate_origin(origin)?;
        let token_endpoint = endpoints::token_url(&origin)?;
        let token_audience = match token_audience {
            Some(value) => validate_token_audience_for(&origin, value)?,
            None => token_endpoint.as_str().to_owned(),
        };
        let http = build_http_client(timeout)?;
        Ok(Self {
            origin,
            token_audience,
            http,
            credential,
            token_cache: Mutex::new(TokenCache {
                token: None,
                last_generation: 0,
            }),
            token_refresh: tokio::sync::Mutex::new(()),
            http_timeout: timeout,
            prepared_onboarding: Mutex::new(PreparedCache::default()),
        })
    }

    /// GET with exactly one retry: on a 401 the cached token is dropped only
    /// if that request's generation is still current, then the request is sent
    /// once more with a fresh token. Any other outcome, including a second
    /// 401, is returned as-is. The token exchange itself is never retried.
    pub(crate) async fn get_with_retry(&self, url: &Url) -> Result<Value, Error> {
        let issued = self.token().await?;
        match send_get(&self.http, url, &issued.access_token).await {
            Err(error) if is_unauthorized(&error) => {
                self.invalidate_generation(issued.generation);
                let issued = self.token().await?;
                send_get(&self.http, url, &issued.access_token).await
            }
            outcome => outcome,
        }
    }

    /// Wait for the single refresh slot, but never longer than the configured HTTP timeout.
    /// A refresh that is itself stuck on a slow token endpoint therefore delays a waiter by at
    /// most one timeout period; the waiter then fails typed instead of queueing indefinitely.
    async fn acquire_refresh_slot(&self) -> Result<tokio::sync::MutexGuard<'_, ()>, Error> {
        tokio::time::timeout(self.http_timeout, self.token_refresh.lock())
            .await
            .map_err(|_| Error::RefreshDeadline)
    }

    async fn token(&self) -> Result<IssuedToken, Error> {
        let current = now()?;
        if let Some(issued) = self.cached_token(current) {
            return Ok(issued);
        }
        let _refresh = self.acquire_refresh_slot().await?;
        let current = now()?;
        if let Some(issued) = self.cached_token(current) {
            return Ok(issued);
        }
        self.exchange_and_store(current).await
    }

    fn cached_token(&self, current: u64) -> Option<IssuedToken> {
        self.token_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .token
            .as_ref()
            .filter(|cached| current + TOKEN_REFRESH_SKEW_SECONDS < cached.expires_at)
            .map(|cached| IssuedToken {
                access_token: cached.access_token.clone(),
                generation: cached.generation,
            })
    }

    async fn exchange_and_store(&self, current: u64) -> Result<IssuedToken, Error> {
        let url = endpoints::token_url(&self.origin)?;
        let assertion = self
            .credential
            .signed_assertion(&self.token_audience, current)?;
        let exchanged = exchange_assertion(
            &self.http,
            &url,
            self.credential.client_id(),
            &assertion,
            current,
        )
        .await?;
        let access_token = exchanged.access_token.clone();
        let mut cache = self
            .token_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let generation = cache.last_generation.saturating_add(1);
        cache.last_generation = generation;
        cache.token = Some(CachedToken {
            access_token: exchanged.access_token,
            expires_at: exchanged.expires_at,
            generation,
        });
        Ok(IssuedToken {
            access_token,
            generation,
        })
    }

    fn invalidate_generation(&self, generation: u64) {
        let mut cache = self
            .token_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if cache
            .token
            .as_ref()
            .is_some_and(|cached| cached.generation == generation)
        {
            cache.token = None;
        }
    }

    /// A consequential POST: one idempotency key (the caller's or a fresh one) for the request
    /// and its single 401 retry.
    pub(crate) async fn post_url(
        &self,
        url: &Url,
        body: &Value,
        supplied: Option<&str>,
        expected_epoch: Option<u64>,
        owner_presentation_grant_id: Option<&str>,
    ) -> Result<Value, Error> {
        let key = write_key(supplied)?;
        self.post_with_retry(
            url,
            body,
            PostHeaders {
                idempotency_key: Some(&key),
                expected_epoch,
                owner_presentation_grant_id,
            },
        )
        .await
    }

    /// A read carried in a POST body: no idempotency key.
    pub(crate) async fn post_read_url(&self, url: &Url, body: &Value) -> Result<Value, Error> {
        self.post_with_retry(url, body, PostHeaders::default())
            .await
    }

    async fn post_with_retry(
        &self,
        url: &Url,
        body: &Value,
        headers: PostHeaders<'_>,
    ) -> Result<Value, Error> {
        let issued = self.token().await?;
        match send_post(&self.http, url, body, headers, &issued.access_token).await {
            Err(error) if is_unauthorized(&error) => {
                self.invalidate_generation(issued.generation);
                let issued = self.token().await?;
                send_post(&self.http, url, body, headers, &issued.access_token).await
            }
            outcome => outcome,
        }
    }
}

fn is_unauthorized(error: &Error) -> bool {
    matches!(
        error,
        Error::Http { status, .. } if *status == StatusCode::UNAUTHORIZED
    )
}

pub(crate) fn now() -> Result<u64, Error> {
    #[cfg(test)]
    if let Some(forced) = test_clock::get() {
        return Ok(forced);
    }
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Error::Clock)
        .map(|d| d.as_secs())
}

#[cfg(test)]
pub(crate) mod test_clock {
    use std::cell::Cell;

    thread_local! {
        static NOW: Cell<Option<u64>> = const { Cell::new(None) };
    }

    pub fn get() -> Option<u64> {
        NOW.with(Cell::get)
    }

    pub fn set(value: u64) {
        NOW.with(|cell| cell.set(Some(value)));
    }

    pub fn clear() {
        NOW.with(|cell| cell.set(None));
    }
}

async fn parse(mut response: Response) -> Result<Value, Error> {
    let status = response.status();
    let retry_after = response
        .headers()
        .get("retry-after")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok());
    let bytes = read_response_bounded(&mut response, MAX_RESPONSE_BYTES)
        .await
        .map_err(|error| match error {
            BoundedBodyError::TooLarge => Error::ResponseTooLarge,
            BoundedBodyError::Transport(_) => Error::Transport,
        })?;
    if status.is_success() {
        return serde_json::from_slice(&bytes).map_err(|_| Error::ResponseJson);
    }
    let problem: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    // Server-controlled text reaches terminals and logs through `Display`: drop control
    // characters so it cannot carry ANSI escapes or forge extra lines.
    let public = |name| {
        problem.get(name).and_then(Value::as_str).map(|s| {
            s.chars()
                .filter(|character| !character.is_control())
                .take(512)
                .collect()
        })
    };
    Err(Error::Http {
        status,
        code: public("code"),
        detail: public("detail"),
        retry_after,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TokenResponse {
    access_token: String,
    token_type: String,
    expires_at: u64,
    scope: Vec<String>,
}
