#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

pub mod problem;

use std::{
    collections::BTreeMap,
    fmt,
    fs::OpenOptions,
    io::{Read, Write},
    path::Path,
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signer, SigningKey};
pub const CLIENT_ASSERTION_TYPE: &str = "urn:ietf:params:oauth:client-assertion-type:jwt-bearer";
pub const MIN_IDEMPOTENCY_KEY_BYTES: usize = 22;
pub const MAX_IDEMPOTENCY_KEY_BYTES: usize = 128;
pub const MAX_CONSUMER_IDENTIFIER_BYTES: usize = 128;

/// Canonical opaque consumer idempotency-key profile shared by transport and service.
pub fn validate_idempotency_key(value: &str) -> Result<(), Error> {
    if value.len() < MIN_IDEMPOTENCY_KEY_BYTES
        || value.len() > MAX_IDEMPOTENCY_KEY_BYTES
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(Error::InvalidIdempotencyKey);
    }
    Ok(())
}

/// Canonical configured/workload identifier profile.
pub fn validate_consumer_identifier(value: &str) -> Result<(), Error> {
    let bytes = value.as_bytes();
    if bytes.is_empty()
        || bytes.len() > MAX_CONSUMER_IDENTIFIER_BYTES
        || !bytes.first().is_some_and(u8::is_ascii_alphanumeric)
        || !bytes.last().is_some_and(u8::is_ascii_alphanumeric)
        || !bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err(Error::InvalidClientId);
    }
    Ok(())
}
use reqwest::{
    StatusCode,
    blocking::{Client, Response},
    redirect::Policy,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use url::Url;

const MAX_RESPONSE_BYTES: u64 = 4 * 1024 * 1024;

/// Largest credential or prepared-onboarding file the client reads. Both are a few hundred
/// bytes; the cap only stops a wrong path (a device, a runaway file) from being read without
/// end.
pub const MAX_LOCAL_FILE_BYTES: u64 = 64 * 1024;

/// Largest RATAHQ_EDGE_ROOT bundle read; a private edge root is a few KiB.
const MAX_EDGE_ROOT_BYTES: u64 = 1024 * 1024;

/// Refresh the cached bearer token this many seconds before `expires_at`.
/// Tokens are short-lived workload credentials; cutting over early keeps a
/// token valid for the whole request it authorizes.
const TOKEN_REFRESH_SKEW_SECONDS: u64 = 30;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid consumer credential")]
    InvalidCredential,
    #[error("invalid operation id: expected 64 lowercase hexadecimal characters")]
    InvalidOperationId,
    #[error("invalid claim or subject identifier")]
    InvalidContributionIdentifier,
    #[error("invalid expected participation epoch")]
    InvalidExpectedParticipationEpoch,
    #[error("invalid passport projection binding")]
    InvalidProjectionBinding,
    #[error("invalid client id")]
    InvalidClientId,
    #[error("invalid passport page limit: expected a value from 1 through 200")]
    InvalidPassportLimit,
    #[error("invalid passport source applications: expected up to 8 comma-free identifiers")]
    InvalidPassportSources,
    #[error("invalid registration queue status: expected pending, approved, refused or all")]
    InvalidRegistrationStatus,
    #[error("invalid business history query")]
    InvalidHistoryQuery,
    #[error("invalid business history cursor")]
    InvalidHistoryCursor,
    #[error("invalid registration status request")]
    InvalidRegistrationStatusRequest,
    #[error("invalid application id")]
    InvalidApplicationId,
    #[error("invalid idempotency key")]
    InvalidIdempotencyKey,
    #[error("invalid prepared onboarding request")]
    InvalidPreparedOnboarding,
    #[error("prepared onboarding I/O failed: {0}")]
    PreparedOnboardingIo(std::io::Error),
    #[error("prepared onboarding request does not match application id or idempotency key")]
    PreparedOnboardingMismatch,
    #[error("credential file already exists")]
    AlreadyExists,
    #[error("credential file mode {mode:03o} grants group or other access; restrict it to 0600")]
    CredentialPermissions { mode: u32 },
    #[error("credential I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid RataHQ origin")]
    InvalidOrigin,
    #[error("invalid token audience")]
    InvalidTokenAudience,
    #[error("system clock is before the Unix epoch")]
    Clock,
    #[error("cryptographic random generation failed")]
    Random,
    #[error("HTTP transport failed")]
    Transport,
    #[error("token refresh waited longer than the configured timeout for the refresh in flight")]
    RefreshDeadline,
    #[error("RATAHQ_EDGE_ROOT is not a readable PEM file with at least one certificate")]
    InvalidEdgeRoot,
    #[error("RataHQ returned HTTP {status}{code}{detail}", code = format_optional(" code=", .code.as_deref()), detail = format_optional(" detail=", .detail.as_deref()))]
    Http {
        status: StatusCode,
        code: Option<String>,
        detail: Option<String>,
        /// Numeric `Retry-After` seconds from the upstream problem response, when present.
        /// This is additive so bridge callers can preserve retry guidance without parsing raw
        /// headers; existing callers may ignore it with `..`.
        retry_after: Option<u64>,
    },
    #[error("RataHQ response was not valid JSON")]
    ResponseJson,
    #[error("RataHQ response exceeded the client limit")]
    ResponseTooLarge,
    #[error("local file exceeded the client limit of {limit} bytes")]
    LocalFileTooLarge { limit: u64 },
}

fn format_optional(prefix: &str, value: Option<&str>) -> String {
    value.map_or_else(String::new, |v| format!("{prefix}{v}"))
}

/// A workload credential, including its private Ed25519 seed.
///
/// `Serialize` produces the private credential file format — seed included — and exists
/// only to write that file (see [`Credential::save_new`]; the API bootstrap writes the same
/// format). Never serialize a `Credential` into logs or responses: use [`Credential::public`].
/// `Debug` redacts the seed.
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credential {
    client_id: String,
    key_id: String,
    seed: String,
}

impl fmt::Debug for Credential {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Credential")
            .field("client_id", &self.client_id)
            .field("key_id", &self.key_id)
            .field("seed", &"[REDACTED]")
            .finish()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct PublicCredential {
    pub client_id: String,
    pub key_id: String,
    pub verifying_key: [u8; 32],
}

#[derive(Serialize)]
struct Header<'a> {
    alg: &'static str,
    kid: &'a str,
    typ: &'static str,
}
#[derive(Serialize)]
struct Claims<'a> {
    iss: &'a str,
    sub: &'a str,
    aud: &'a str,
    iat: u64,
    exp: u64,
    jti: String,
}

impl Credential {
    pub fn generate(
        client_id: impl Into<String>,
        key_id: impl Into<String>,
    ) -> Result<Self, Error> {
        let client_id = client_id.into();
        let key_id = key_id.into();
        validate_consumer_identifier(&client_id).map_err(|_| Error::InvalidCredential)?;
        validate_consumer_identifier(&key_id).map_err(|_| Error::InvalidCredential)?;
        let mut seed = [0_u8; 32];
        getrandom::fill(&mut seed).map_err(|_| Error::Random)?;
        Ok(Self {
            client_id,
            key_id,
            seed: URL_SAFE_NO_PAD.encode(seed),
        })
    }

    fn signing_key(&self) -> Result<SigningKey, Error> {
        validate_consumer_identifier(&self.client_id).map_err(|_| Error::InvalidCredential)?;
        validate_consumer_identifier(&self.key_id).map_err(|_| Error::InvalidCredential)?;
        let bytes = URL_SAFE_NO_PAD
            .decode(&self.seed)
            .map_err(|_| Error::InvalidCredential)?;
        let seed: [u8; 32] = bytes.try_into().map_err(|_| Error::InvalidCredential)?;
        Ok(SigningKey::from_bytes(&seed))
    }

    pub fn public(&self) -> Result<PublicCredential, Error> {
        Ok(PublicCredential {
            client_id: self.client_id.clone(),
            key_id: self.key_id.clone(),
            verifying_key: self.signing_key()?.verifying_key().to_bytes(),
        })
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self, Error> {
        let file = std::fs::File::open(path)?;
        refuse_shared_credential_file(&file)?;
        let bytes = read_local_file(file, Error::Io)?;
        let value: Self = serde_json::from_slice(&bytes).map_err(|_| Error::InvalidCredential)?;
        value.signing_key()?;
        Ok(value)
    }

    pub fn save_new(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        self.signing_key()?;
        let data = serde_json::to_vec_pretty(self).map_err(|_| Error::InvalidCredential)?;
        write_new_private_json(path.as_ref(), &data, Error::InvalidCredential, Error::Io)
    }

    pub fn signed_assertion(&self, audience: &str, now: u64) -> Result<String, Error> {
        let header = Header {
            alg: "EdDSA",
            kid: &self.key_id,
            typ: "JWT",
        };
        let claims = Claims {
            iss: &self.client_id,
            sub: &self.client_id,
            aud: audience,
            iat: now,
            exp: now + 120,
            jti: random_id()?,
        };
        let h = URL_SAFE_NO_PAD
            .encode(serde_json::to_vec(&header).map_err(|_| Error::InvalidCredential)?);
        let c = URL_SAFE_NO_PAD
            .encode(serde_json::to_vec(&claims).map_err(|_| Error::InvalidCredential)?);
        let signing_input = format!("{h}.{c}");
        let signature = self.signing_key()?.sign(signing_input.as_bytes());
        Ok(format!(
            "{signing_input}.{}",
            URL_SAFE_NO_PAD.encode(signature.to_bytes())
        ))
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

/// Read at most `limit` bytes; `Ok(None)` when the source holds more.
fn read_bounded(reader: impl Read, limit: u64) -> std::io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    reader
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)?;
    Ok((bytes.len() as u64 <= limit).then_some(bytes))
}

fn read_local_file(
    file: std::fs::File,
    io_error: fn(std::io::Error) -> Error,
) -> Result<Vec<u8>, Error> {
    read_bounded(file, MAX_LOCAL_FILE_BYTES)
        .map_err(io_error)?
        .ok_or(Error::LocalFileTooLarge {
            limit: MAX_LOCAL_FILE_BYTES,
        })
}

/// The seed is a private key and the documented contract is mode 0600: on unix, refuse a
/// credential file granting any group or other permission (as ssh does for private keys).
/// Checked on the opened file, so the mode belongs to the bytes actually read.
#[cfg(unix)]
fn refuse_shared_credential_file(file: &std::fs::File) -> Result<(), Error> {
    use std::os::unix::fs::PermissionsExt;
    let mode = file.metadata()?.permissions().mode() & 0o777;
    if mode & 0o077 != 0 {
        return Err(Error::CredentialPermissions { mode });
    }
    Ok(())
}

#[cfg(not(unix))]
fn refuse_shared_credential_file(_file: &std::fs::File) -> Result<(), Error> {
    Ok(())
}

fn random_id() -> Result<String, Error> {
    let mut value = [0_u8; 16];
    getrandom::fill(&mut value).map_err(|_| Error::Random)?;
    Ok(value
        .iter()
        .fold(String::with_capacity(32), |mut out, byte| {
            use std::fmt::Write;
            let _ = write!(out, "{byte:02x}");
            out
        }))
}
fn now() -> Result<u64, Error> {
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
mod test_clock {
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

const PREPARED_ONBOARDING_SCHEMA: &str = "ratahq-prepared-onboarding/1";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PreparedOnboardingRecord {
    schema: String,
    application_id: String,
    created_at_unix_seconds: u64,
    idempotency_key: String,
}

/// Durable onboarding attempt: the exact `created_at_unix_seconds` and
/// idempotency key the service fingerprints together with `application_id`.
///
/// The in-process [`ConsumerClient`] cache reuses this record for the same
/// application and key. That cache does not survive process restart. Persist
/// the record with [`PreparedOnboarding::save_new`] / [`Self::load_or_create`]
/// (the CLI writes `<credential>.onboard.<application-id>.json` by default)
/// and replay it with [`ConsumerClient::onboard_prepared`]. Deleting the file
/// and retrying in a later second with the same key changes the fingerprint.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedOnboarding {
    application_id: String,
    created_at_unix_seconds: u64,
    idempotency_key: String,
}

impl PreparedOnboarding {
    pub fn prepare(application_id: &str, idempotency: Option<&str>) -> Result<Self, Error> {
        validate_consumer_identifier(application_id).map_err(|_| Error::InvalidApplicationId)?;
        let idempotency_key = match idempotency {
            Some(value) => {
                validate_idempotency_key(value).map_err(|_| Error::InvalidIdempotencyKey)?;
                value.to_owned()
            }
            None => random_id()?,
        };
        Ok(Self {
            application_id: application_id.to_owned(),
            created_at_unix_seconds: now()?,
            idempotency_key,
        })
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self, Error> {
        let file = std::fs::File::open(path).map_err(Error::PreparedOnboardingIo)?;
        let bytes = read_local_file(file, Error::PreparedOnboardingIo)?;
        let record: PreparedOnboardingRecord =
            serde_json::from_slice(&bytes).map_err(|_| Error::InvalidPreparedOnboarding)?;
        if record.schema != PREPARED_ONBOARDING_SCHEMA {
            return Err(Error::InvalidPreparedOnboarding);
        }
        let prepared = Self {
            application_id: record.application_id,
            created_at_unix_seconds: record.created_at_unix_seconds,
            idempotency_key: record.idempotency_key,
        };
        prepared.validate()?;
        Ok(prepared)
    }

    pub fn save_new(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        self.validate()?;
        let record = PreparedOnboardingRecord {
            schema: PREPARED_ONBOARDING_SCHEMA.to_owned(),
            application_id: self.application_id.clone(),
            created_at_unix_seconds: self.created_at_unix_seconds,
            idempotency_key: self.idempotency_key.clone(),
        };
        let data =
            serde_json::to_vec_pretty(&record).map_err(|_| Error::InvalidPreparedOnboarding)?;
        write_new_private_json(
            path.as_ref(),
            &data,
            Error::InvalidPreparedOnboarding,
            Error::PreparedOnboardingIo,
        )
    }

    /// Load an existing prepared request, or create and persist one.
    ///
    /// If two processes race on the same path, the loser loads the winner's
    /// bytes so both send the fingerprint already hashed by the service.
    pub fn load_or_create(
        path: impl AsRef<Path>,
        application_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Self, Error> {
        let path = path.as_ref();
        if path.exists() {
            return Self::load_matching(path, application_id, idempotency);
        }
        let prepared = Self::prepare(application_id, idempotency)?;
        match prepared.save_new(path) {
            Ok(()) => Ok(prepared),
            Err(Error::AlreadyExists) => Self::load_matching(path, application_id, idempotency),
            Err(error) => Err(error),
        }
    }

    fn load_matching(
        path: &Path,
        application_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Self, Error> {
        let prepared = Self::load(path)?;
        if prepared.application_id != application_id {
            return Err(Error::PreparedOnboardingMismatch);
        }
        if let Some(key) = idempotency
            && prepared.idempotency_key != key
        {
            return Err(Error::PreparedOnboardingMismatch);
        }
        Ok(prepared)
    }

    fn validate(&self) -> Result<(), Error> {
        validate_consumer_identifier(&self.application_id)
            .map_err(|_| Error::InvalidPreparedOnboarding)?;
        validate_idempotency_key(&self.idempotency_key)
            .map_err(|_| Error::InvalidPreparedOnboarding)?;
        Ok(())
    }

    pub fn application_id(&self) -> &str {
        &self.application_id
    }

    pub fn created_at_unix_seconds(&self) -> u64 {
        self.created_at_unix_seconds
    }

    pub fn idempotency_key(&self) -> &str {
        &self.idempotency_key
    }

    pub fn http_body(&self) -> Value {
        json!({
            "created_at_unix_seconds": self.created_at_unix_seconds,
            "application_id": self.application_id,
        })
    }

    pub fn http_body_bytes(&self) -> Result<Vec<u8>, Error> {
        serde_json::to_vec(&self.http_body()).map_err(|_| Error::InvalidPreparedOnboarding)
    }
}

fn write_new_private_json(
    path: &Path,
    data: &[u8],
    invalid_path: Error,
    io_error: fn(std::io::Error) -> Error,
) -> Result<(), Error> {
    if path.exists() {
        return Err(Error::AlreadyExists);
    }
    let parent = path
        .parent()
        .filter(|value| !value.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let name = path.file_name().ok_or(invalid_path)?.to_string_lossy();
    let temporary = parent.join(format!(".{name}.{}.tmp", random_id()?));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&temporary).map_err(io_error)?;
    if let Err(error) = file
        .write_all(data)
        .and_then(|_| file.write_all(b"\n"))
        .and_then(|_| file.sync_all())
    {
        let _ = std::fs::remove_file(&temporary);
        return Err(io_error(error));
    }
    drop(file);
    if let Err(error) = std::fs::hard_link(&temporary, path) {
        let _ = std::fs::remove_file(&temporary);
        return if error.kind() == std::io::ErrorKind::AlreadyExists {
            Err(Error::AlreadyExists)
        } else {
            Err(io_error(error))
        };
    }
    std::fs::remove_file(&temporary).map_err(io_error)?;
    Ok(())
}

/// Complete binding for one authorized Passport projection page.
///
/// Identifiers are opaque. In particular, `after_claim_id` is sent exactly as
/// the service returned it; the SDK does not parse or assign meaning to it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PassportQuery<'a> {
    pub subject: &'a str,
    pub owner_presentation_grant_id: &'a str,
    pub purpose: &'a str,
    pub recipient: &'a str,
    pub period_starts_at_unix_seconds: u64,
    pub period_ends_at_unix_seconds: u64,
    pub after_claim_id: Option<&'a str>,
    pub limit: Option<u16>,
    /// Explicit source applications for cross-application selection. Sent on the wire as one
    /// comma-separated `sources` query parameter, so each entry must be a canonical
    /// application id (which can never contain a comma). Empty reads the caller's own scope
    /// only.
    pub sources: &'a [&'a str],
}

impl PassportQuery<'_> {
    pub fn validate(&self) -> Result<(), Error> {
        validate_subject_identifier(self.subject)?;
        validate_projection_binding(self.owner_presentation_grant_id)?;
        validate_projection_binding(self.purpose)?;
        validate_projection_binding(self.recipient)?;
        if self.period_starts_at_unix_seconds > self.period_ends_at_unix_seconds {
            return Err(Error::InvalidProjectionBinding);
        }
        if let Some(after_claim_id) = self.after_claim_id {
            // `after_claim_id` carries the service's opaque composite cursor (URL-safe
            // base64 of a complete record key), bounded well past a bare claim id.
            validate_projection_cursor(after_claim_id)?;
        }
        if self.limit.is_some_and(|limit| !(1..=200).contains(&limit)) {
            return Err(Error::InvalidPassportLimit);
        }
        if self.sources.len() > 8
            || self
                .sources
                .iter()
                .any(|source| source.is_empty() || source.contains(','))
        {
            return Err(Error::InvalidPassportSources);
        }
        Ok(())
    }
}

pub struct ConsumerClient {
    origin: Url,
    token_audience: String,
    http: Client,
    credential: Credential,
    token_cache: Mutex<TokenCache>,
    token_refresh: Mutex<()>,
    /// Bound for waiting on `token_refresh`; equal to the HTTP timeout the client was built with.
    http_timeout: Duration,
    prepared_onboarding: Mutex<BTreeMap<(String, String), PreparedOnboarding>>,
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
struct ExchangedToken {
    access_token: String,
    expires_at: u64,
    scope: Vec<String>,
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
    http: Client,
    origin: Url,
}

impl AssertionBearer {
    pub fn new(origin: &str, timeout: Duration) -> Result<Self, Error> {
        let origin = validate_origin(origin)?;
        let http = build_http_client(timeout)?;
        Ok(Self { http, origin })
    }

    fn token_url(&self) -> Result<Url, Error> {
        self.origin
            .join("api/v1/token")
            .map_err(|_| Error::InvalidOrigin)
    }

    /// Exchange for metadata only. Proves the assertion is live without
    /// disclosing anything bearer-shaped to the caller.
    pub fn verify(&self, client_id: &str, assertion: &str) -> Result<AssertionGrant, Error> {
        validate_consumer_identifier(client_id).map_err(|_| Error::InvalidCredential)?;
        validate_supplied_assertion(assertion)?;
        let current = now()?;
        let exchanged = exchange_assertion(
            &self.http,
            &self.token_url()?,
            client_id,
            assertion,
            current,
        )?;
        Ok(AssertionGrant {
            expires_at: exchanged.expires_at,
            scope: exchanged.scope,
        })
    }

    pub fn submit_typed_claim(
        &self,
        client_id: &str,
        assertion: &str,
        body: &Value,
        expected_participation_epoch: u64,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        if expected_participation_epoch == 0 {
            return Err(Error::InvalidExpectedParticipationEpoch);
        }
        validate_idempotency_key(owner_presentation_grant_id)
            .map_err(|_| Error::InvalidProjectionBinding)?;
        let url = self
            .origin
            .join("api/v1/contribution/typed-claims")
            .map_err(|_| Error::InvalidOrigin)?;
        self.post_once(
            client_id,
            assertion,
            &url,
            body,
            idempotency,
            Some(expected_participation_epoch),
            Some(owner_presentation_grant_id),
        )
    }

    pub fn submit_lifecycle_event(
        &self,
        client_id: &str,
        assertion: &str,
        body: &Value,
        expected_participation_epoch: u64,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        if expected_participation_epoch == 0 {
            return Err(Error::InvalidExpectedParticipationEpoch);
        }
        let url = self
            .origin
            .join("api/v1/contribution/lifecycle-events")
            .map_err(|_| Error::InvalidOrigin)?;
        self.post_once(
            client_id,
            assertion,
            &url,
            body,
            idempotency,
            Some(expected_participation_epoch),
            None,
        )
    }

    pub fn get_dispute_state(
        &self,
        client_id: &str,
        assertion: &str,
        claim_id: &str,
    ) -> Result<Value, Error> {
        validate_claim_identifier(claim_id)?;
        let mut url = self
            .origin
            .join("api/v1/contribution/claims/")
            .map_err(|_| Error::InvalidOrigin)?;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(claim_id)
            .push("dispute-state");
        self.get_once(client_id, assertion, &url)
    }

    pub fn get_passport_projection(
        &self,
        client_id: &str,
        assertion: &str,
        query: &PassportQuery<'_>,
    ) -> Result<Value, Error> {
        query.validate()?;
        let mut url = self
            .origin
            .join("api/v1/passport/subjects/")
            .map_err(|_| Error::InvalidOrigin)?;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(query.subject)
            .push("projection");
        {
            let mut pairs = url.query_pairs_mut();
            pairs
                .append_pair(
                    "owner_presentation_grant_id",
                    query.owner_presentation_grant_id,
                )
                .append_pair("purpose", query.purpose)
                .append_pair("recipient", query.recipient)
                .append_pair(
                    "period_starts_at_unix_seconds",
                    &query.period_starts_at_unix_seconds.to_string(),
                )
                .append_pair(
                    "period_ends_at_unix_seconds",
                    &query.period_ends_at_unix_seconds.to_string(),
                );
            if let Some(after_claim_id) = query.after_claim_id {
                pairs.append_pair("after_claim_id", after_claim_id);
            }
            if !query.sources.is_empty() {
                pairs.append_pair("sources", &query.sources.join(","));
            }
            if let Some(limit) = query.limit {
                pairs.append_pair("limit", &limit.to_string());
            }
        }
        self.get_once(client_id, assertion, &url)
    }

    /// Read the authenticated workload's committed business history. The browser bridge may
    /// pass its request envelope through unchanged; only the history filter fields are forwarded
    /// to the versioned API, so browser assertions and identifiers can never become API body
    /// fields. One supplied assertion is exchanged exactly once and the resulting bearer is
    /// used for exactly one history request.
    pub fn get_consumer_history(
        &self,
        client_id: &str,
        assertion: &str,
        query: &Value,
    ) -> Result<Value, Error> {
        let body = history_query_body(query)?;
        let url = self
            .origin
            .join("api/v1/history")
            .map_err(|_| Error::InvalidOrigin)?;
        self.post_once(client_id, assertion, &url, &body, None, None, None)
    }

    /// Read one history event under the same workload authorization as its page query.
    pub fn get_consumer_history_detail(
        &self,
        client_id: &str,
        assertion: &str,
        event_id: &str,
    ) -> Result<Value, Error> {
        validate_event_id(event_id)?;
        let url = self
            .origin
            .join("api/v1/history/detail")
            .map_err(|_| Error::InvalidOrigin)?;
        self.post_once(
            client_id,
            assertion,
            &url,
            &json!({"event_id": event_id}),
            None,
            None,
            None,
        )
    }

    /// Issue a public applicant status challenge. This deliberately bypasses token exchange:
    /// status proof is a separate capability domain and must never be converted into a workload
    /// bearer. The body is validated before it leaves the process.
    pub fn issue_status_challenge(&self, body: &Value) -> Result<Value, Error> {
        validate_status_challenge_body(body)?;
        let url = self
            .origin
            .join("api/v1/registration-status/challenge")
            .map_err(|_| Error::InvalidOrigin)?;
        send_public_post(&self.http, &url, body)
    }

    /// Consume a dedicated applicant status proof. No token exchange or workload credential is
    /// involved. The endpoint can only return the public registration status envelope.
    pub fn check_registration_status(&self, body: &Value) -> Result<Value, Error> {
        validate_status_check_body(body)?;
        let url = self
            .origin
            .join("api/v1/registration-status")
            .map_err(|_| Error::InvalidOrigin)?;
        send_public_post(&self.http, &url, body)
    }

    #[allow(clippy::too_many_arguments)]
    fn post_once(
        &self,
        client_id: &str,
        assertion: &str,
        url: &Url,
        body: &Value,
        supplied: Option<&str>,
        expected_epoch: Option<u64>,
        owner_presentation_grant_id: Option<&str>,
    ) -> Result<Value, Error> {
        validate_consumer_identifier(client_id).map_err(|_| Error::InvalidCredential)?;
        validate_supplied_assertion(assertion)?;
        let key = match supplied {
            Some(value) => {
                validate_idempotency_key(value).map_err(|_| Error::InvalidIdempotencyKey)?;
                value.to_owned()
            }
            None => random_id()?,
        };
        let current = now()?;
        let exchanged = exchange_assertion(
            &self.http,
            &self.token_url()?,
            client_id,
            assertion,
            current,
        )?;
        send_post(
            &self.http,
            url,
            body,
            &key,
            expected_epoch,
            owner_presentation_grant_id,
            &exchanged.access_token,
        )
    }

    fn get_once(&self, client_id: &str, assertion: &str, url: &Url) -> Result<Value, Error> {
        validate_consumer_identifier(client_id).map_err(|_| Error::InvalidCredential)?;
        validate_supplied_assertion(assertion)?;
        let current = now()?;
        let exchanged = exchange_assertion(
            &self.http,
            &self.token_url()?,
            client_id,
            assertion,
            current,
        )?;
        send_get(&self.http, url, &exchanged.access_token)
    }
}

fn build_http_client(timeout: Duration) -> Result<Client, Error> {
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

/// Shape-check a caller-supplied assertion before it travels: bounded, no
/// control characters, three dot-separated parts. The service remains the
/// cryptographic authority; this only keeps malformed input off the wire.
/// Exported so the shell can refuse malformed browser input with 400 before
/// calling into this crate.
pub fn validate_supplied_assertion(assertion: &str) -> Result<(), Error> {
    const MAX_ASSERTION_BYTES: usize = 4096;
    if assertion.is_empty()
        || assertion.len() > MAX_ASSERTION_BYTES
        || assertion.chars().any(char::is_control)
    {
        return Err(Error::InvalidCredential);
    }
    let mut parts = assertion.split('.');
    let shaped = matches!(
        (parts.next(), parts.next(), parts.next(), parts.next()),
        (Some(h), Some(c), Some(s), None) if !h.is_empty() && !c.is_empty() && !s.is_empty()
    );
    if !shaped {
        return Err(Error::InvalidCredential);
    }
    Ok(())
}

fn exchange_assertion(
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
        .map_err(|_| Error::Transport)?;
    let value = parse(response)?;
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

fn send_get(http: &Client, url: &Url, token: &str) -> Result<Value, Error> {
    parse(
        http.get(url.clone())
            .bearer_auth(token)
            .send()
            .map_err(|_| Error::Transport)?,
    )
}

fn send_post(
    http: &Client,
    url: &Url,
    body: &Value,
    key: &str,
    expected_epoch: Option<u64>,
    owner_presentation_grant_id: Option<&str>,
    token: &str,
) -> Result<Value, Error> {
    let mut request = http
        .post(url.clone())
        .bearer_auth(token)
        .header("Idempotency-Key", key);
    if let Some(epoch) = expected_epoch {
        request = request.header("Expected-Participation-Epoch", epoch);
    }
    if let Some(grant_id) = owner_presentation_grant_id {
        request = request.header("Owner-Presentation-Grant-Id", grant_id);
    }
    parse(request.json(body).send().map_err(|_| Error::Transport)?)
}

fn send_public_post(http: &Client, url: &Url, body: &Value) -> Result<Value, Error> {
    parse(
        http.post(url.clone())
            .json(body)
            .send()
            .map_err(|_| Error::Transport)?,
    )
}

impl ConsumerClient {
    pub fn new(
        origin: &str,
        token_audience: Option<&str>,
        credential: Credential,
        timeout: Duration,
    ) -> Result<Self, Error> {
        let origin = validate_origin(origin)?;
        let token_endpoint = origin
            .join("api/v1/token")
            .map_err(|_| Error::InvalidOrigin)?;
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
            token_refresh: Mutex::new(()),
            http_timeout: timeout,
            prepared_onboarding: Mutex::new(BTreeMap::new()),
        })
    }
    /// Onboard `application_id`.
    ///
    /// When `idempotency` is `Some`, this client reuses the first prepared
    /// request (timestamp + key) for that pair for the lifetime of `self`.
    /// Retries after a lost response therefore keep the fingerprint the
    /// service hashes. The in-memory cache does not survive process restart;
    /// persist [`PreparedOnboarding`] and call [`Self::onboard_prepared`].
    pub fn onboard(&self, application_id: &str, idempotency: Option<&str>) -> Result<Value, Error> {
        self.onboard_prepared(&self.reuse_or_prepare_onboarding(application_id, idempotency)?)
    }
    pub fn onboard_prepared(&self, prepared: &PreparedOnboarding) -> Result<Value, Error> {
        prepared.validate()?;
        self.remember_prepared(prepared);
        self.post(
            "api/v1/management/applications",
            &prepared.http_body(),
            Some(prepared.idempotency_key()),
        )
    }
    fn reuse_or_prepare_onboarding(
        &self,
        application_id: &str,
        idempotency: Option<&str>,
    ) -> Result<PreparedOnboarding, Error> {
        validate_consumer_identifier(application_id).map_err(|_| Error::InvalidApplicationId)?;
        if let Some(key) = idempotency {
            validate_idempotency_key(key).map_err(|_| Error::InvalidIdempotencyKey)?;
            let mut map = self
                .prepared_onboarding
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            let cache_key = (application_id.to_owned(), key.to_owned());
            if let Some(existing) = map.get(&cache_key) {
                return Ok(existing.clone());
            }
            let prepared = PreparedOnboarding::prepare(application_id, Some(key))?;
            map.insert(cache_key, prepared.clone());
            return Ok(prepared);
        }
        PreparedOnboarding::prepare(application_id, None)
    }
    fn remember_prepared(&self, prepared: &PreparedOnboarding) {
        let mut map = self
            .prepared_onboarding
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        map.insert(
            (
                prepared.application_id.clone(),
                prepared.idempotency_key.clone(),
            ),
            prepared.clone(),
        );
    }
    pub fn submit_typed_claim(
        &self,
        body: &Value,
        expected_participation_epoch: u64,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        if expected_participation_epoch == 0 {
            return Err(Error::InvalidExpectedParticipationEpoch);
        }
        validate_idempotency_key(owner_presentation_grant_id)
            .map_err(|_| Error::InvalidProjectionBinding)?;
        self.post_with_expected_epoch(
            "api/v1/contribution/typed-claims",
            body,
            idempotency,
            Some(expected_participation_epoch),
            Some(owner_presentation_grant_id),
        )
    }
    pub fn submit_lifecycle_event(
        &self,
        body: &Value,
        expected_participation_epoch: u64,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        if expected_participation_epoch == 0 {
            return Err(Error::InvalidExpectedParticipationEpoch);
        }
        self.post_with_expected_epoch(
            "api/v1/contribution/lifecycle-events",
            body,
            idempotency,
            Some(expected_participation_epoch),
            None,
        )
    }
    pub fn get_dispute_state(&self, claim_id: &str) -> Result<Value, Error> {
        validate_claim_identifier(claim_id)?;
        let mut url = self
            .origin
            .join("api/v1/contribution/claims/")
            .map_err(|_| Error::InvalidOrigin)?;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(claim_id)
            .push("dispute-state");
        self.get_with_retry(&url)
    }
    /// Read one application's claim dispute state within the manager's tenant.
    pub fn get_management_dispute_state(
        &self,
        application_id: &str,
        claim_id: &str,
    ) -> Result<Value, Error> {
        validate_consumer_identifier(application_id).map_err(|_| Error::InvalidApplicationId)?;
        validate_claim_identifier(claim_id)?;
        let mut url = self
            .origin
            .join("api/v1/management/applications/")
            .map_err(|_| Error::InvalidOrigin)?;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(application_id)
            .push("claims")
            .push(claim_id)
            .push("dispute-state");
        self.get_with_retry(&url)
    }
    /// Read one registered application's control roster and admission policies.
    pub fn get_application_roster(&self, application_id: &str) -> Result<Value, Error> {
        validate_consumer_identifier(application_id).map_err(|_| Error::InvalidApplicationId)?;
        let mut url = self
            .origin
            .join("api/v1/management/applications/")
            .map_err(|_| Error::InvalidOrigin)?;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(application_id)
            .push("roster");
        self.get_with_retry(&url)
    }
    /// Register a standalone owner presentation grant for passport projection reads.
    pub fn register_owner_presentation_grant(
        &self,
        body: &Value,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        validate_idempotency_key(owner_presentation_grant_id)
            .map_err(|_| Error::InvalidProjectionBinding)?;
        self.post_with_expected_epoch(
            "api/v1/passport/grants",
            body,
            idempotency,
            None,
            Some(owner_presentation_grant_id),
        )
    }
    /// Read one grant id for a membership: the stored terms when the grant exists, and
    /// always the membership's current consent revision for compare-and-swap mutation.
    pub fn inspect_owner_presentation_grant(
        &self,
        owner_presentation_grant_id: &str,
        subject: &str,
    ) -> Result<Value, Error> {
        validate_idempotency_key(owner_presentation_grant_id)
            .map_err(|_| Error::InvalidProjectionBinding)?;
        let mut url = self
            .origin
            .join("api/v1/passport/grants/")
            .map_err(|_| Error::InvalidOrigin)?;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(owner_presentation_grant_id);
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("subject", subject);
        }
        self.get_with_retry(&url)
    }
    /// Withdraw one owner presentation grant. The body carries `{subject,
    /// expected_consent_revision}`; the path grant id is also echoed in the
    /// owner-presentation-grant-id header for binding.
    pub fn withdraw_owner_presentation_grant(
        &self,
        body: &Value,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        self.post_owner_grant_lifecycle("withdraw", body, owner_presentation_grant_id, idempotency)
    }
    /// Supersede one owner presentation grant with replacement terms. The body carries
    /// `{subject, purpose, recipient, period_starts_at_unix_seconds,
    /// period_ends_at_unix_seconds, expected_consent_revision}`.
    pub fn supersede_owner_presentation_grant(
        &self,
        body: &Value,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        self.post_owner_grant_lifecycle("supersede", body, owner_presentation_grant_id, idempotency)
    }
    /// Narrow one owner presentation grant to a strictly contained period. The body
    /// carries `{subject, period_starts_at_unix_seconds, period_ends_at_unix_seconds,
    /// expected_consent_revision}`.
    pub fn narrow_owner_presentation_grant(
        &self,
        body: &Value,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        self.post_owner_grant_lifecycle("narrow", body, owner_presentation_grant_id, idempotency)
    }
    /// Derive a Contextual Passport v2 reliability snapshot from governed evidence. The body
    /// names only `{key, declarations, mapping_hops}`; the parameter set, ledger keys, and
    /// manifest governor are service-held governed configuration.
    pub fn derive_passport_reliability(&self, body: &Value) -> Result<Value, Error> {
        self.post("api/v1/passport/reliability-derivation", body, None)
    }
    /// Project Contextual Passport v2 room moderation. The body is
    /// `{room_id, grouping, input}`; the room declaration and moderation policy are
    /// catalog-owned, and the grouping must name the caller's own tenant/application/room.
    pub fn project_passport_room_moderation(&self, body: &Value) -> Result<Value, Error> {
        self.post("api/v1/passport/room-moderation-projection", body, None)
    }
    pub fn get_passport_projection(&self, query: &PassportQuery<'_>) -> Result<Value, Error> {
        query.validate()?;
        let mut url = self
            .origin
            .join("api/v1/passport/subjects/")
            .map_err(|_| Error::InvalidOrigin)?;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(query.subject)
            .push("projection");
        {
            let mut pairs = url.query_pairs_mut();
            pairs
                .append_pair(
                    "owner_presentation_grant_id",
                    query.owner_presentation_grant_id,
                )
                .append_pair("purpose", query.purpose)
                .append_pair("recipient", query.recipient)
                .append_pair(
                    "period_starts_at_unix_seconds",
                    &query.period_starts_at_unix_seconds.to_string(),
                )
                .append_pair(
                    "period_ends_at_unix_seconds",
                    &query.period_ends_at_unix_seconds.to_string(),
                );
            if let Some(after_claim_id) = query.after_claim_id {
                pairs.append_pair("after_claim_id", after_claim_id);
            }
            if !query.sources.is_empty() {
                pairs.append_pair("sources", &query.sources.join(","));
            }
            if let Some(limit) = query.limit {
                pairs.append_pair("limit", &limit.to_string());
            }
        }
        self.get_with_retry(&url)
    }
    /// Apply a key rotation or authority disable request to a managed client.
    ///
    /// The request body is passed through unchanged so the SDK cannot assign
    /// platform meaning to management extensions. Client identity and
    /// idempotency are validated before token exchange or request transport.
    pub fn manage_client_lifecycle(
        &self,
        client_id: &str,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        validate_consumer_identifier(client_id).map_err(|_| Error::InvalidClientId)?;
        let mut url = self
            .origin
            .join("api/v1/management/clients/")
            .map_err(|_| Error::InvalidOrigin)?;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(client_id)
            .push("lifecycle");
        self.post_url(&url, body, idempotency, None, None)
    }
    /// Read one management operation through the management origin. Same
    /// validation, bearer flow, cache, and single-401-retry as contribution reads.
    pub fn get_management_operation(&self, operation_id: &str) -> Result<Value, Error> {
        validate_operation_id(operation_id)?;
        let url = self
            .origin
            .join(&format!("api/v1/management/operations/{operation_id}"))
            .map_err(|_| Error::InvalidOrigin)?;
        self.get_with_retry(&url)
    }
    /// Read one client-lifecycle operation through the management origin.
    pub fn get_client_lifecycle_operation(&self, operation_id: &str) -> Result<Value, Error> {
        validate_operation_id(operation_id)?;
        let url = self
            .origin
            .join(&format!(
                "api/v1/management/client-lifecycle-operations/{operation_id}"
            ))
            .map_err(|_| Error::InvalidOrigin)?;
        self.get_with_retry(&url)
    }

    /// Read the manager's tenant-scoped committed business history. The query is the raw
    /// percent-encoded query component supplied by the bridge; it is validated against the
    /// endpoint's allowlist before attaching it to the origin URL.
    pub fn get_operator_history(&self, query: &str) -> Result<Value, Error> {
        let query = validate_management_history_query(query)?;
        let mut url = self
            .origin
            .join("api/v1/management/history")
            .map_err(|_| Error::InvalidOrigin)?;
        if !query.is_empty() {
            url.set_query(Some(&query));
        }
        self.get_with_retry(&url)
    }

    /// Read one authorized tenant history event.
    pub fn get_operator_history_detail(&self, event_id: &str) -> Result<Value, Error> {
        validate_event_id(event_id)?;
        let url = self
            .origin
            .join("api/v1/management/history/")
            .map_err(|_| Error::InvalidOrigin)?;
        let mut url = url;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(event_id);
        self.get_with_retry(&url)
    }

    /// Read the authoritative live client inventory. This is sourced from service authority,
    /// including clients approved through registration, rather than reconstructed from console
    /// telemetry or business history.
    pub fn get_operator_clients(&self) -> Result<Value, Error> {
        let url = self
            .origin
            .join("api/v1/management/clients")
            .map_err(|_| Error::InvalidOrigin)?;
        self.get_with_retry(&url)
    }
    /// Read the workload's own committed business history.
    pub fn get_consumer_history(&self, query: &Value) -> Result<Value, Error> {
        let body = history_query_body(query)?;
        self.post("api/v1/history", &body, None)
    }
    /// Read one history event under the workload's own authorization.
    pub fn get_consumer_history_detail(&self, event_id: &str) -> Result<Value, Error> {
        validate_event_id(event_id)?;
        self.post(
            "api/v1/history/detail",
            &json!({"event_id": event_id}),
            None,
        )
    }
    /// File a self-service registration request. The body carries public key material only;
    /// applicant secrets never leave the applicant. Any submission-scoped credential files.
    pub fn file_registration_request(
        &self,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        self.post("api/v1/registration-requests", body, idempotency)
    }
    /// Record an approval or refusal on one pending request. Request identifiers are the
    /// filing operation digests, so they validate as operation ids.
    pub fn decide_registration_request(
        &self,
        request_id: &str,
        approve: bool,
        body: &Value,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        validate_operation_id(request_id)?;
        let action = if approve { "approve" } else { "refuse" };
        let url = self
            .origin
            .join(&format!(
                "api/v1/management/registration-requests/{request_id}/{action}"
            ))
            .map_err(|_| Error::InvalidOrigin)?;
        self.post_url(&url, body, idempotency, None, None)
    }
    /// List registration requests in filing order, filtered by decision state.
    pub fn list_registration_requests(&self, status: &str) -> Result<Value, Error> {
        if !matches!(status, "pending" | "approved" | "refused" | "all") {
            return Err(Error::InvalidRegistrationStatus);
        }
        let url = self
            .origin
            .join(&format!(
                "api/v1/management/registration-requests?status={status}"
            ))
            .map_err(|_| Error::InvalidOrigin)?;
        self.get_with_retry(&url)
    }
    /// Read one registration request and its decision, if any.
    pub fn get_registration_request(&self, request_id: &str) -> Result<Value, Error> {
        validate_operation_id(request_id)?;
        let url = self
            .origin
            .join(&format!(
                "api/v1/management/registration-requests/{request_id}"
            ))
            .map_err(|_| Error::InvalidOrigin)?;
        self.get_with_retry(&url)
    }
    /// GET with exactly one retry: on a 401 the cached token is dropped only
    /// if that request's generation is still current, then the request is sent
    /// once more with a fresh token. Any other outcome, including a second
    /// 401, is returned as-is. The token exchange itself is never retried.
    fn get_with_retry(&self, url: &Url) -> Result<Value, Error> {
        let issued = self.token()?;
        match send_get(&self.http, url, &issued.access_token) {
            Err(error) if is_unauthorized(&error) => {
                self.invalidate_generation(issued.generation);
                let issued = self.token()?;
                send_get(&self.http, url, &issued.access_token)
            }
            outcome => outcome,
        }
    }
    /// Wait for the single refresh slot, but never longer than the configured HTTP timeout.
    /// A refresh that is itself stuck on a slow token endpoint therefore delays a waiter by at
    /// most one timeout period; the waiter then fails typed instead of queueing indefinitely.
    fn acquire_refresh_slot(&self) -> Result<std::sync::MutexGuard<'_, ()>, Error> {
        let deadline = Instant::now() + self.http_timeout;
        loop {
            match self.token_refresh.try_lock() {
                Ok(guard) => return Ok(guard),
                Err(std::sync::TryLockError::Poisoned(poisoned)) => {
                    return Ok(poisoned.into_inner());
                }
                Err(std::sync::TryLockError::WouldBlock) => {
                    if Instant::now() >= deadline {
                        return Err(Error::RefreshDeadline);
                    }
                    std::thread::sleep(Duration::from_millis(5));
                }
            }
        }
    }

    fn token(&self) -> Result<IssuedToken, Error> {
        let current = now()?;
        if let Some(issued) = self.cached_token(current) {
            return Ok(issued);
        }
        let _refresh = self.acquire_refresh_slot()?;
        let current = now()?;
        if let Some(issued) = self.cached_token(current) {
            return Ok(issued);
        }
        self.exchange_and_store(current)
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
    fn exchange_and_store(&self, current: u64) -> Result<IssuedToken, Error> {
        let url = self
            .origin
            .join("api/v1/token")
            .map_err(|_| Error::InvalidOrigin)?;
        let assertion = self
            .credential
            .signed_assertion(&self.token_audience, current)?;
        let exchanged = exchange_assertion(
            &self.http,
            &url,
            &self.credential.client_id,
            &assertion,
            current,
        )?;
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
    fn post(&self, path: &str, body: &Value, supplied: Option<&str>) -> Result<Value, Error> {
        let url = self.origin.join(path).map_err(|_| Error::InvalidOrigin)?;
        self.post_url(&url, body, supplied, None, None)
    }
    fn post_with_expected_epoch(
        &self,
        path: &str,
        body: &Value,
        supplied: Option<&str>,
        expected_epoch: Option<u64>,
        owner_presentation_grant_id: Option<&str>,
    ) -> Result<Value, Error> {
        let url = self.origin.join(path).map_err(|_| Error::InvalidOrigin)?;
        self.post_url(
            &url,
            body,
            supplied,
            expected_epoch,
            owner_presentation_grant_id,
        )
    }
    /// Shared POST for the grant lifecycle routes: the grant id lives in the path segment
    /// and is echoed in the owner-presentation-grant-id header for binding.
    fn post_owner_grant_lifecycle(
        &self,
        action: &str,
        body: &Value,
        owner_presentation_grant_id: &str,
        idempotency: Option<&str>,
    ) -> Result<Value, Error> {
        validate_idempotency_key(owner_presentation_grant_id)
            .map_err(|_| Error::InvalidProjectionBinding)?;
        let mut url = self
            .origin
            .join("api/v1/passport/grants/")
            .map_err(|_| Error::InvalidOrigin)?;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(owner_presentation_grant_id)
            .push(action);
        self.post_url(
            &url,
            body,
            idempotency,
            None,
            Some(owner_presentation_grant_id),
        )
    }
    fn post_url(
        &self,
        url: &Url,
        body: &Value,
        supplied: Option<&str>,
        expected_epoch: Option<u64>,
        owner_presentation_grant_id: Option<&str>,
    ) -> Result<Value, Error> {
        let key = match supplied {
            Some(value) => {
                validate_idempotency_key(value).map_err(|_| Error::InvalidIdempotencyKey)?;
                value.to_owned()
            }
            None => random_id()?,
        };
        let issued = self.token()?;
        match send_post(
            &self.http,
            url,
            body,
            &key,
            expected_epoch,
            owner_presentation_grant_id,
            &issued.access_token,
        ) {
            Err(error) if is_unauthorized(&error) => {
                self.invalidate_generation(issued.generation);
                let issued = self.token()?;
                send_post(
                    &self.http,
                    url,
                    body,
                    &key,
                    expected_epoch,
                    owner_presentation_grant_id,
                    &issued.access_token,
                )
            }
            outcome => outcome,
        }
    }
}

fn validate_claim_identifier(value: &str) -> Result<(), Error> {
    validate_contribution_reference(value, 128)
}

/// The projection continuation cursor is the service's opaque `next_cursor`: URL-safe
/// base64 of a complete `{tenant}\u{1f}{application}\u{1f}{claim_id}` record key, bounded
/// to what the service itself validates (768 bytes covers any in-spec key).
fn validate_projection_cursor(value: &str) -> Result<(), Error> {
    validate_contribution_reference(value, 768)
}

fn validate_event_id(value: &str) -> Result<(), Error> {
    validate_contribution_reference(value, 256).map_err(|_| Error::InvalidHistoryCursor)
}

fn validate_management_history_query(query: &str) -> Result<String, Error> {
    let query = query.strip_prefix('?').unwrap_or(query);
    if query.len() > 4096 || query.chars().any(char::is_control) {
        return Err(Error::InvalidHistoryQuery);
    }
    if query.is_empty() {
        return Ok(String::new());
    }
    let mut seen = std::collections::BTreeSet::new();
    for pair in query.split('&') {
        let (raw_name, raw_value) = pair.split_once('=').ok_or(Error::InvalidHistoryQuery)?;
        if raw_name.is_empty() || raw_value.len() > 4096 || raw_value.contains('#') {
            return Err(Error::InvalidHistoryQuery);
        }
        let mut decoded = url::form_urlencoded::parse(pair.as_bytes());
        let (name, value) = decoded.next().ok_or(Error::InvalidHistoryQuery)?;
        if decoded.next().is_some()
            || !matches!(
                name.as_ref(),
                "cursor" | "limit" | "from" | "to" | "kind" | "state" | "query"
            )
            || !seen.insert(name.to_string())
            || value.is_empty()
            || value.chars().any(char::is_control)
        {
            return Err(Error::InvalidHistoryQuery);
        }
        match name.as_ref() {
            "cursor" => {
                if value.len() > 4096
                    || value
                        .bytes()
                        .any(|byte| !(byte.is_ascii_alphanumeric() || b"-_".contains(&byte)))
                {
                    return Err(Error::InvalidHistoryCursor);
                }
            }
            "limit" => {
                let limit = value
                    .parse::<u16>()
                    .map_err(|_| Error::InvalidHistoryQuery)?;
                if !(1..=200).contains(&limit) {
                    return Err(Error::InvalidHistoryQuery);
                }
            }
            "from" | "to" => {
                value
                    .parse::<u64>()
                    .map_err(|_| Error::InvalidHistoryQuery)?;
            }
            "kind" => {
                if !matches!(
                    value.as_ref(),
                    "claim-submitted"
                        | "lifecycle-changed"
                        | "client-onboarded"
                        | "client-rotated"
                        | "client-disabled"
                        | "registration-filed"
                        | "registration-approved"
                        | "registration-refused"
                ) {
                    return Err(Error::InvalidHistoryQuery);
                }
            }
            "state" | "query" => {
                if value.len() > 512 {
                    return Err(Error::InvalidHistoryQuery);
                }
            }
            _ => unreachable!(),
        }
    }
    Ok(query.to_owned())
}

/// Keep the browser-facing history envelope out of the versioned API body. The BFF is allowed
/// to send its client/assertion coordinates alongside the filters, but those values are used
/// only by this method's authentication ceremony. Every actual filter is bounded here as well,
/// before an HTTP request is made.
fn history_query_body(query: &Value) -> Result<Value, Error> {
    let object = query.as_object().ok_or(Error::InvalidHistoryQuery)?;
    let mut output = serde_json::Map::new();
    for (name, value) in object {
        if matches!(name.as_str(), "client_id" | "client_assertion") {
            continue;
        }
        if !matches!(
            name.as_str(),
            "cursor"
                | "limit"
                | "from_unix_seconds"
                | "to_unix_seconds"
                | "kind"
                | "state"
                | "query"
        ) {
            return Err(Error::InvalidHistoryQuery);
        }
        match name.as_str() {
            "cursor" => {
                if !value.is_null() {
                    let cursor = value.as_str().ok_or(Error::InvalidHistoryCursor)?;
                    if cursor.is_empty()
                        || cursor.len() > 4096
                        || cursor
                            .bytes()
                            .any(|byte| !(byte.is_ascii_alphanumeric() || b"-_".contains(&byte)))
                    {
                        return Err(Error::InvalidHistoryCursor);
                    }
                }
            }
            "limit" => {
                let limit = value.as_u64().ok_or(Error::InvalidHistoryQuery)?;
                if !(1..=200).contains(&limit) {
                    return Err(Error::InvalidHistoryQuery);
                }
            }
            "from_unix_seconds" | "to_unix_seconds" => {
                if !value.is_null() && value.as_u64().is_none() {
                    return Err(Error::InvalidHistoryQuery);
                }
            }
            "kind" => {
                if let Some(kind) = value.as_str()
                    && !matches!(
                        kind,
                        "claim-submitted"
                            | "lifecycle-changed"
                            | "client-onboarded"
                            | "client-rotated"
                            | "client-disabled"
                            | "registration-filed"
                            | "registration-approved"
                            | "registration-refused"
                    )
                {
                    return Err(Error::InvalidHistoryQuery);
                }
                if !value.is_null() && value.as_str().is_none() {
                    return Err(Error::InvalidHistoryQuery);
                }
            }
            "state" | "query" => {
                if let Some(text) = value.as_str() {
                    if text.is_empty() || text.len() > 512 || text.chars().any(char::is_control) {
                        return Err(Error::InvalidHistoryQuery);
                    }
                } else if !value.is_null() {
                    return Err(Error::InvalidHistoryQuery);
                }
            }
            _ => unreachable!(),
        }
        output.insert(name.clone(), value.clone());
    }
    Ok(Value::Object(output))
}

fn validate_status_challenge_body(body: &Value) -> Result<(), Error> {
    let object = body
        .as_object()
        .ok_or(Error::InvalidRegistrationStatusRequest)?;
    for key in object.keys() {
        if !matches!(key.as_str(), "application_id" | "key_id" | "verifying_key") {
            return Err(Error::InvalidRegistrationStatusRequest);
        }
    }
    let application_id = object
        .get("application_id")
        .and_then(Value::as_str)
        .ok_or(Error::InvalidRegistrationStatusRequest)?;
    let key_id = object
        .get("key_id")
        .and_then(Value::as_str)
        .ok_or(Error::InvalidRegistrationStatusRequest)?;
    validate_consumer_identifier(application_id)
        .map_err(|_| Error::InvalidRegistrationStatusRequest)?;
    validate_consumer_identifier(key_id).map_err(|_| Error::InvalidRegistrationStatusRequest)?;
    let encoded = object
        .get("verifying_key")
        .and_then(Value::as_str)
        .ok_or(Error::InvalidRegistrationStatusRequest)?;
    if encoded.len() != 43
        || encoded.as_bytes()[42] == b'='
        || URL_SAFE_NO_PAD
            .decode(encoded)
            .map_or(true, |bytes| bytes.len() != 32)
    {
        return Err(Error::InvalidRegistrationStatusRequest);
    }
    Ok(())
}

fn validate_status_check_body(body: &Value) -> Result<(), Error> {
    let object = body
        .as_object()
        .ok_or(Error::InvalidRegistrationStatusRequest)?;
    if object
        .keys()
        .any(|key| !matches!(key.as_str(), "challenge_id" | "proof"))
    {
        return Err(Error::InvalidRegistrationStatusRequest);
    }
    let challenge_id = object
        .get("challenge_id")
        .and_then(Value::as_str)
        .ok_or(Error::InvalidRegistrationStatusRequest)?;
    let proof = object
        .get("proof")
        .and_then(Value::as_str)
        .ok_or(Error::InvalidRegistrationStatusRequest)?;
    if challenge_id.is_empty()
        || challenge_id.len() > 256
        || challenge_id.chars().any(char::is_control)
        || proof.is_empty()
        || proof.len() > 16 * 1024
        || proof.chars().any(char::is_control)
        || proof.split('.').count() != 3
    {
        return Err(Error::InvalidRegistrationStatusRequest);
    }
    Ok(())
}

fn validate_subject_identifier(value: &str) -> Result<(), Error> {
    validate_contribution_reference(value, 512)
}

/// Claim and subject references are opaque contribution vocabulary, not workload identifiers.
/// Mirror the service boundary: bounded, non-empty UTF-8 without control characters. In
/// particular, URI-shaped values are valid and `Url::path_segments_mut().push` safely encodes
/// the embedded slashes as one HTTP path segment. The dot segments "." and ".." are the
/// exception: `push` drops them (it resolves them against the path), so they are refused.
fn validate_contribution_reference(value: &str, max_bytes: usize) -> Result<(), Error> {
    if value.is_empty()
        || value.len() > max_bytes
        || value.chars().any(char::is_control)
        || matches!(value, "." | "..")
    {
        return Err(Error::InvalidContributionIdentifier);
    }
    Ok(())
}

fn validate_projection_binding(value: &str) -> Result<(), Error> {
    if value.is_empty() || value.len() > 512 || value.chars().any(char::is_control) {
        return Err(Error::InvalidProjectionBinding);
    }
    Ok(())
}

fn validate_operation_id(operation_id: &str) -> Result<(), Error> {
    if operation_id.len() != 64
        || !operation_id
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(Error::InvalidOperationId);
    }
    Ok(())
}

fn is_unauthorized(error: &Error) -> bool {
    matches!(
        error,
        Error::Http { status, .. } if *status == StatusCode::UNAUTHORIZED
    )
}

/// `Url::parse` trims surrounding whitespace and control characters and strips embedded
/// tabs and newlines; refuse such input instead of letting the parser repair it.
fn has_whitespace_or_control(input: &str) -> bool {
    input
        .chars()
        .any(|character| character.is_whitespace() || character.is_control())
}

fn is_loopback_host(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(domain)) => domain == "localhost",
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

/// Canonical consumer-identifier grammar (client, key, and application ids), shared with
/// the service so shells and CLIs fail fast on the same rule the API enforces.
pub fn valid_consumer_identifier(value: &str) -> bool {
    validate_consumer_identifier(value).is_ok()
}

/// Validate a RataHQ origin: `https://host[:port]`, or `http://` to a loopback host (a local
/// proxy or SSH tunnel). The input must already be canonical — `Url::parse` would otherwise
/// silently repair it (empty userinfo, `https:host`, dot segments, case, default port) — and
/// may omit only the trailing `/`.
pub fn validate_origin(input: &str) -> Result<Url, Error> {
    if has_whitespace_or_control(input) {
        return Err(Error::InvalidOrigin);
    }
    let url = Url::parse(input).map_err(|_| Error::InvalidOrigin)?;
    if url.username() != ""
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/"
        || url.host().is_none()
        || url.port() == Some(0)
        || input.strip_suffix('/').unwrap_or(input) != url.as_str().trim_end_matches('/')
    {
        return Err(Error::InvalidOrigin);
    }
    if url.scheme() != "https" && !(url.scheme() == "http" && is_loopback_host(&url)) {
        return Err(Error::InvalidOrigin);
    }
    Ok(url)
}

fn parse_token_audience(input: &str) -> Result<Url, Error> {
    if has_whitespace_or_control(input) {
        return Err(Error::InvalidTokenAudience);
    }
    let url = Url::parse(input).map_err(|_| Error::InvalidTokenAudience)?;
    if url.scheme() != "https"
        || url.username() != ""
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/api/v1/token"
        || url.host().is_none()
        || url.port() == Some(0)
        || url.as_str() != input
    {
        return Err(Error::InvalidTokenAudience);
    }
    Ok(url)
}

/// Form-only audience check, without the origin binding of [`validate_token_audience_for`].
#[cfg(test)]
fn validate_token_audience(input: &str) -> Result<String, Error> {
    parse_token_audience(input).map(String::from)
}

/// Bind the audience to the origin. An assertion names the edge that may accept it, so for
/// an `https` origin the audience must be that origin's own token endpoint; otherwise an
/// assertion replayable at another edge would be handed to this one. The only supported
/// split is an `http` loopback origin (SSH tunnel or local proxy to the edge, as the operator
/// shell's management client uses), whose audience names the public edge it reaches.
///
/// Public so configuration layers (the shell) refuse exactly what [`ConsumerClient::new`] would,
/// at configuration time, instead of mirroring these rules.
pub fn validate_token_audience_for(origin: &Url, input: &str) -> Result<String, Error> {
    let audience = parse_token_audience(input)?;
    if origin.scheme() == "https"
        && (audience.host() != origin.host()
            || audience.port_or_known_default() != origin.port_or_known_default())
    {
        return Err(Error::InvalidTokenAudience);
    }
    Ok(audience.into())
}

fn parse(response: Response) -> Result<Value, Error> {
    let status = response.status();
    let retry_after = response
        .headers()
        .get("retry-after")
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.trim().parse::<u64>().ok());
    if response
        .content_length()
        .is_some_and(|length| length > MAX_RESPONSE_BYTES)
    {
        return Err(Error::ResponseTooLarge);
    }
    let mut bytes = Vec::new();
    response
        .take(MAX_RESPONSE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Transport)?;
    if bytes.len() as u64 > MAX_RESPONSE_BYTES {
        return Err(Error::ResponseTooLarge);
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};
    use std::io::ErrorKind;
    use std::net::{TcpListener, TcpStream};
    use std::sync::{
        Arc, Barrier,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    };
    use std::thread;

    fn read_request(mut stream: &TcpStream) -> (String, Value) {
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut bytes = Vec::new();
        let mut buffer = [0_u8; 4096];
        loop {
            let count = stream.read(&mut buffer).unwrap();
            assert_ne!(count, 0, "request ended before its declared body");
            bytes.extend_from_slice(&buffer[..count]);
            let Some(header_end) = bytes.windows(4).position(|part| part == b"\r\n\r\n") else {
                continue;
            };
            let headers = String::from_utf8(bytes[..header_end].to_vec()).unwrap();
            let content_length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length: ")
                        .and_then(|value| value.parse::<usize>().ok())
                })
                .unwrap_or(0);
            if bytes.len() >= header_end + 4 + content_length {
                let body =
                    serde_json::from_slice(&bytes[header_end + 4..header_end + 4 + content_length])
                        .unwrap();
                return (headers, body);
            }
        }
    }

    fn respond(mut stream: TcpStream, status: &str, body: Value) {
        let bytes = serde_json::to_vec(&body).unwrap();
        write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            bytes.len()
        )
        .unwrap();
        stream.write_all(&bytes).unwrap();
    }

    fn respond_with_retry_after(mut stream: TcpStream, status: &str, body: Value, seconds: u64) {
        let bytes = serde_json::to_vec(&body).unwrap();
        write!(
            stream,
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nRetry-After: {seconds}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            bytes.len()
        )
        .unwrap();
        stream.write_all(&bytes).unwrap();
    }

    /// Marks the child process spawned by [`run_isolated_child`]; child tests no-op without it.
    const ISOLATED_CHILD: &str = "RATAHQ_CONSUMER_CLIENT_ISOLATED_CHILD";

    /// Re-run one child-only test of this binary in a child process with `env` applied, so
    /// process-global variables (proxy, edge root) never leak into sibling tests. Returns
    /// only when the child ran exactly that one test and it passed.
    fn run_isolated_child(test: &str, env: &[(&str, String)]) {
        let mut command = std::process::Command::new(std::env::current_exe().unwrap());
        command.args(["--exact", test, "--nocapture", "--test-threads=1"]);
        for name in [
            "HTTP_PROXY",
            "http_proxy",
            "HTTPS_PROXY",
            "https_proxy",
            "ALL_PROXY",
            "all_proxy",
            "NO_PROXY",
            "no_proxy",
            "RATAHQ_EDGE_ROOT",
        ] {
            command.env_remove(name);
        }
        command.env(ISOLATED_CHILD, "1");
        for (name, value) in env {
            command.env(name, value);
        }
        let output = command.output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success() && stdout.contains("test result: ok. 1 passed"),
            "isolated child {test} failed\nstdout:\n{stdout}\nstderr:\n{stderr}"
        );
    }

    fn is_isolated_child() -> bool {
        std::env::var_os(ISOLATED_CHILD).is_some()
    }

    /// Finding 1: reqwest honors HTTP_PROXY/ALL_PROXY unless told not to. The token POST
    /// (signed assertion) and every bearer request must go to the configured origin only.
    #[test]
    fn environment_proxy_never_receives_the_assertion_or_bearer() {
        let proxy = TcpListener::bind("127.0.0.1:0").unwrap();
        proxy.set_nonblocking(true).unwrap();
        let proxy_url = format!("http://{}", proxy.local_addr().unwrap());
        run_isolated_child(
            "tests::isolated_child_request_ignores_environment_proxy",
            &[
                ("HTTP_PROXY", proxy_url.clone()),
                ("http_proxy", proxy_url.clone()),
                ("HTTPS_PROXY", proxy_url.clone()),
                ("https_proxy", proxy_url.clone()),
                ("ALL_PROXY", proxy_url.clone()),
                ("all_proxy", proxy_url),
            ],
        );
        assert!(
            proxy
                .accept()
                .is_err_and(|error| error.kind() == ErrorKind::WouldBlock),
            "the environment proxy received a connection"
        );
    }

    #[test]
    // Runs its body only as the isolated child of environment_proxy_never_receives_the_assertion_or_bearer; a no-op otherwise.
    // (Not #[ignore]: the process-journey gate refuses any ignored test.)
    fn isolated_child_request_ignores_environment_proxy() {
        if !is_isolated_child() {
            return;
        }
        let origin = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = origin.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let server = serve_until(origin, Arc::clone(&stop), |stream| {
            let (headers, _) = read_http(&stream);
            assert!(
                headers.starts_with("POST /api/v1/token HTTP/1.1"),
                "{headers}"
            );
            respond(
                stream,
                "503 Service Unavailable",
                json!({"code": "probe-origin", "detail": "direct"}),
            );
        });
        let client = ConsumerClient::new(
            &format!("http://{address}"),
            Some("https://public.example.test/api/v1/token"),
            Credential::generate("client-proxy", "key-proxy").unwrap(),
            Duration::from_secs(2),
        )
        .unwrap();
        let outcome = client.get_management_operation(&management_operation_id());
        stop.store(true, Ordering::SeqCst);
        server.join().unwrap();
        match outcome {
            Err(Error::Http { status, code, .. }) => {
                assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
                assert_eq!(code.as_deref(), Some("probe-origin"));
            }
            other => panic!("request did not reach the origin directly: {other:?}"),
        }
    }

    /// Finding 2: guard for `redirect(Policy::none())`. A redirect from the token endpoint is
    /// a typed HTTP outcome; the assertion is never re-sent to the `Location`.
    #[test]
    fn token_endpoint_redirect_is_not_followed() {
        let elsewhere = TcpListener::bind("127.0.0.1:0").unwrap();
        elsewhere.set_nonblocking(true).unwrap();
        let location = format!("http://{}/api/v1/token", elsewhere.local_addr().unwrap());
        let origin = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = origin.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let server = serve_until(origin, Arc::clone(&stop), move |mut stream| {
            let (headers, _) = read_http(&stream);
            assert!(
                headers.starts_with("POST /api/v1/token HTTP/1.1"),
                "{headers}"
            );
            write!(
                stream,
                "HTTP/1.1 307 Temporary Redirect\r\nLocation: {location}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
        });
        let client = ConsumerClient::new(
            &format!("http://{address}"),
            Some("https://public.example.test/api/v1/token"),
            Credential::generate("client-redirect", "key-redirect").unwrap(),
            Duration::from_secs(2),
        )
        .unwrap();
        let outcome = client.get_management_operation(&management_operation_id());
        stop.store(true, Ordering::SeqCst);
        server.join().unwrap();
        assert!(
            matches!(
                outcome,
                Err(Error::Http { status, .. }) if status == StatusCode::TEMPORARY_REDIRECT
            ),
            "{outcome:?}"
        );
        assert!(
            elsewhere
                .accept()
                .is_err_and(|error| error.kind() == ErrorKind::WouldBlock),
            "the redirect target received a connection"
        );
    }

    /// Finding 9: the seed is a private key; on unix a credential file granting any group or
    /// other permission is refused rather than loaded.
    #[cfg(unix)]
    #[test]
    fn credential_file_shared_with_group_or_others_is_refused() {
        use std::os::unix::fs::PermissionsExt;
        let credential = Credential::generate("client-mode", "key-mode").unwrap();
        let path = std::env::temp_dir().join(format!(
            "ratahq-credential-mode-{}.json",
            random_id().unwrap()
        ));
        credential.save_new(&path).unwrap();
        for mode in [0o640, 0o644, 0o604, 0o620, 0o660, 0o666] {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
            let error = Credential::load(&path).unwrap_err();
            assert!(
                matches!(error, Error::CredentialPermissions { mode: found } if found == mode),
                "{mode:o} {error:?}"
            );
            assert!(error.to_string().contains("0600"), "{error}");
        }
        for mode in [0o600, 0o400] {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode)).unwrap();
            Credential::load(&path).unwrap();
        }
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        std::fs::remove_file(path).unwrap();
    }

    /// Finding 7: a missing prepared-onboarding file is reported as such, not as credential
    /// I/O.
    #[test]
    fn prepared_onboarding_io_is_not_reported_as_credential_io() {
        let missing = std::env::temp_dir()
            .join(format!("ratahq-missing-{}", random_id().unwrap()))
            .join("prepared.json");
        let error = PreparedOnboarding::load(&missing).unwrap_err();
        assert!(
            matches!(&error, Error::PreparedOnboardingIo(inner) if inner.kind() == ErrorKind::NotFound),
            "{error:?}"
        );
        assert!(!error.to_string().contains("credential"), "{error}");
        let prepared = PreparedOnboarding::prepare("application-one", None).unwrap();
        assert!(matches!(
            prepared.save_new(&missing),
            Err(Error::PreparedOnboardingIo(_))
        ));
    }

    /// Public self-signed test root (the private key was discarded). Only its parse matters.
    const TEST_EDGE_ROOT_PEM: &str = "-----BEGIN CERTIFICATE-----\nMIIBtDCCAVugAwIBAgIUHOCJNZxQaUVajvHUOVnr0sf6BCcwCgYIKoZIzj0EAwIw\nMDEuMCwGA1UEAwwlcmF0YWhxLWNvbnN1bWVyLWNsaWVudCB0ZXN0IGVkZ2Ugcm9v\ndDAeFw0yNjA5MjMyMTMwMzZaFw0zNjA5MjAyMTMwMzZaMDAxLjAsBgNVBAMMJXJh\ndGFocS1jb25zdW1lci1jbGllbnQgdGVzdCBlZGdlIHJvb3QwWTATBgcqhkjOPQIB\nBggqhkjOPQMBBwNCAASnY1XoRE2iVMQnfhBBwZy8dGCPJYc+iQzJgjWrj+/aIXpu\nvl8VAKnPk4PXPOrOyqKKdm4vpWPRV92LSD9MhsL1o1MwUTAdBgNVHQ4EFgQUt0G7\nQJBxpMe1+jdYKPGyNzvg58UwHwYDVR0jBBgwFoAUt0G7QJBxpMe1+jdYKPGyNzvg\n58UwDwYDVR0TAQH/BAUwAwEB/zAKBggqhkjOPQQDAgNHADBEAiBZwlWDRCkYoFhY\nn1ZaLpTMxRQ770es55Ra9s7cVJp1HwIgUdG5Kdp4dBDKyH9P0nDD9N13/iiO71MF\ntTeR/90sCfw=\n-----END CERTIFICATE-----\n";

    /// Finding 7: RATAHQ_EDGE_ROOT must hold at least one PEM certificate; an empty or garbage
    /// file is refused at construction. Env vars are process-global, so each case runs in an
    /// isolated child.
    #[test]
    fn edge_root_requires_at_least_one_pem_certificate() {
        let directory =
            std::env::temp_dir().join(format!("ratahq-edge-root-{}", random_id().unwrap()));
        std::fs::create_dir(&directory).unwrap();
        let cases: [(&str, &[u8], &str); 5] = [
            ("valid.pem", TEST_EDGE_ROOT_PEM.as_bytes(), "ok"),
            ("empty.pem", b"", "invalid"),
            ("garbage.pem", b"this is not a certificate\n", "invalid"),
            (
                "not-der.pem",
                b"-----BEGIN CERTIFICATE-----\naGVsbG8gd29ybGQ=\n-----END CERTIFICATE-----\n",
                "invalid",
            ),
            (
                "key-only.pem",
                b"-----BEGIN PRIVATE KEY-----\naGVsbG8gd29ybGQ=\n-----END PRIVATE KEY-----\n",
                "invalid",
            ),
        ];
        for (name, bytes, expect) in cases {
            let path = directory.join(name);
            std::fs::write(&path, bytes).unwrap();
            run_isolated_child(
                "tests::isolated_child_edge_root_outcome",
                &[
                    ("RATAHQ_EDGE_ROOT", path.to_string_lossy().into_owned()),
                    ("RATAHQ_TEST_EDGE_ROOT_EXPECT", expect.to_owned()),
                ],
            );
        }
        run_isolated_child(
            "tests::isolated_child_edge_root_outcome",
            &[
                (
                    "RATAHQ_EDGE_ROOT",
                    directory.join("absent.pem").to_string_lossy().into_owned(),
                ),
                ("RATAHQ_TEST_EDGE_ROOT_EXPECT", "invalid".to_owned()),
            ],
        );
        #[cfg(unix)]
        run_isolated_child(
            "tests::isolated_child_edge_root_outcome",
            &[
                ("RATAHQ_EDGE_ROOT", "/dev/zero".to_owned()),
                ("RATAHQ_TEST_EDGE_ROOT_EXPECT", "invalid".to_owned()),
            ],
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    // Runs its body only as the isolated child of edge_root_requires_at_least_one_pem_certificate; a no-op otherwise.
    // (Not #[ignore]: the process-journey gate refuses any ignored test.)
    fn isolated_child_edge_root_outcome() {
        if !is_isolated_child() {
            return;
        }
        let outcome = ConsumerClient::new(
            "https://example.test",
            None,
            Credential::generate("client-edge", "key-edge").unwrap(),
            Duration::from_secs(1),
        );
        match std::env::var("RATAHQ_TEST_EDGE_ROOT_EXPECT")
            .unwrap()
            .as_str()
        {
            "ok" => assert!(outcome.is_ok(), "{:?}", outcome.err()),
            "invalid" => assert!(
                matches!(outcome, Err(Error::InvalidEdgeRoot)),
                "{:?}",
                outcome.err()
            ),
            other => panic!("unknown expectation {other}"),
        }
    }

    /// Finding 8: credential and prepared-onboarding reads are bounded; an oversized file is
    /// a typed refusal rather than an unbounded read.
    #[test]
    fn oversized_local_files_are_refused_typed() {
        let path =
            std::env::temp_dir().join(format!("ratahq-oversized-{}.json", random_id().unwrap()));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&path).unwrap();
        file.write_all(&vec![
            b' ';
            usize::try_from(MAX_LOCAL_FILE_BYTES).unwrap() + 1
        ])
        .unwrap();
        drop(file);
        assert!(matches!(
            Credential::load(&path),
            Err(Error::LocalFileTooLarge { limit }) if limit == MAX_LOCAL_FILE_BYTES
        ));
        assert!(matches!(
            PreparedOnboarding::load(&path),
            Err(Error::LocalFileTooLarge { limit }) if limit == MAX_LOCAL_FILE_BYTES
        ));
        std::fs::remove_file(path).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn endless_local_file_is_refused_typed() {
        assert!(matches!(
            PreparedOnboarding::load("/dev/zero"),
            Err(Error::LocalFileTooLarge { .. })
        ));
    }

    /// Finding 5: problem `code`/`detail` are server-controlled and reach the terminal through
    /// `Display`; control characters (ANSI escapes, newlines forging extra lines) are removed.
    #[test]
    fn problem_code_and_detail_are_stripped_of_control_characters() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let _ = read_request(&stream);
            respond(
                stream,
                "400 Bad Request",
                json!({
                    "code": "bad\u{1b}[2Jcode",
                    "detail": "first\nerror: forged line\r\u{1b}[31mred\u{7}\u{85}end"
                }),
            );
        });
        let client = cached_test_client(&address);
        let error = client
            .get_management_operation(&management_operation_id())
            .unwrap_err();
        server.join().unwrap();
        let Error::Http { code, detail, .. } = &error else {
            panic!("expected a problem, got {error:?}");
        };
        assert_eq!(code.as_deref(), Some("bad[2Jcode"));
        assert_eq!(detail.as_deref(), Some("firsterror: forged line[31mredend"));
        assert!(!error.to_string().chars().any(char::is_control), "{error}");
    }

    #[test]
    fn upstream_retry_after_is_preserved_as_typed_metadata() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let _ = read_request(&stream);
            respond_with_retry_after(
                stream,
                "429 Too Many Requests",
                json!({"code": "registration-status-capacity-exhausted"}),
                17,
            );
        });
        let client = cached_test_client(&address);
        let error = client
            .get_management_operation(&management_operation_id())
            .unwrap_err();
        server.join().unwrap();
        assert!(matches!(
            error,
            Error::Http {
                status: StatusCode::TOO_MANY_REQUESTS,
                retry_after: Some(17),
                ..
            }
        ));
    }

    /// Finding 6: the origin is refused, not normalized, when the parser would have to repair
    /// it; IPv6 loopback is an http loopback origin like 127.0.0.1.
    #[test]
    fn origin_must_already_be_canonical() {
        for good in [
            "https://example.test/",
            "https://example.test:8443",
            "http://[::1]:8080",
            "http://[::1]:8080/",
        ] {
            assert!(validate_origin(good).is_ok(), "{good}");
        }
        for bad in [
            " https://example.test",
            "https://example.test ",
            "https://example.test\n",
            "https://example.test/\n",
            "https://exa\tmple.test",
            "\u{0}https://example.test",
            "https://@example.test",
            "https://:@example.test",
            "https://example.test:0",
            "http://127.0.0.1:0",
            "https:example.test",
            "https:\\\\example.test",
            "https://example.test/a/..",
            "https://example.test/./",
            "https://example.test//",
            "https://EXAMPLE.test",
            "http://[::2]:8080",
        ] {
            assert!(validate_origin(bad).is_err(), "{bad:?}");
        }
    }

    /// Finding 3: an assertion signed for another edge must not be sent to this origin. The
    /// audience is refused unless it is canonical and names the origin's own scheme, host, and
    /// port; the one supported split is an http loopback origin (SSH tunnel or local proxy)
    /// whose audience names the public edge.
    #[test]
    fn token_audience_is_canonical_and_bound_to_the_origin() {
        let new = |origin: &str, audience: &str| {
            ConsumerClient::new(
                origin,
                Some(audience),
                Credential::generate("client-audience", "key-audience").unwrap(),
                Duration::from_secs(1),
            )
        };
        for (origin, audience) in [
            ("https://example.test", "https://example.test/api/v1/token"),
            (
                "https://example.test:443",
                "https://example.test/api/v1/token",
            ),
            (
                "https://example.test:8443",
                "https://example.test:8443/api/v1/token",
            ),
            (
                "http://127.0.0.1:9",
                "https://public.example.test/api/v1/token",
            ),
            ("http://[::1]:9", "https://public.example.test/api/v1/token"),
            (
                "http://localhost:9",
                "https://public.example.test/api/v1/token",
            ),
        ] {
            if origin == "https://example.test:443" {
                // Non-canonical origin (explicit default port) is refused on its own.
                assert!(matches!(new(origin, audience), Err(Error::InvalidOrigin)));
                continue;
            }
            assert!(new(origin, audience).is_ok(), "{origin} {audience}");
        }
        for (origin, audience) in [
            ("https://example.test", "https://other.test/api/v1/token"),
            (
                "https://example.test",
                "https://example.test:8443/api/v1/token",
            ),
            (
                "https://example.test",
                "https://example.test:0/api/v1/token",
            ),
            ("https://example.test", " https://example.test/api/v1/token"),
            (
                "https://example.test",
                "https://example.test/api/v1/token\n",
            ),
            (
                "https://example.test",
                "https://example.test/./api/v1/token",
            ),
            (
                "https://example.test",
                "https://example.test/x/../api/v1/token",
            ),
            ("https://example.test", "https://@example.test/api/v1/token"),
            ("https://example.test", "https:example.test/api/v1/token"),
            ("https://example.test", "https://EXAMPLE.test/api/v1/token"),
            (
                "http://127.0.0.1:9",
                "https://public.example.test:0/api/v1/token",
            ),
            (
                "http://127.0.0.1:9",
                "\thttps://public.example.test/api/v1/token",
            ),
            (
                "http://127.0.0.1:9",
                "https://public.example.test/a/../api/v1/token",
            ),
        ] {
            assert!(
                matches!(new(origin, audience), Err(Error::InvalidTokenAudience)),
                "{origin} {audience:?}"
            );
        }
    }

    #[test]
    fn origin_policy_is_fail_closed() {
        for good in [
            "https://example.test",
            "http://localhost:8080",
            "http://127.0.0.1:9",
        ] {
            assert!(validate_origin(good).is_ok(), "{good}");
        }
        assert!(validate_token_audience("https://example.test/api/v1/token").is_ok());
        for bad in [
            "http://example.test/api/v1/token",
            "https://example.test/api/v1/token/",
            "https://example.test/api/v1/contribution/typed-claims",
        ] {
            assert!(validate_token_audience(bad).is_err(), "{bad}");
        }
        for bad in [
            "http://example.test",
            "https://u:p@example.test",
            "https://example.test/x",
            "https://example.test?q=1",
            "ftp://example.test",
        ] {
            assert!(validate_origin(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn local_input_refusals_name_the_input_not_the_credential() {
        let client = ConsumerClient::new(
            "https://example.test",
            None,
            Credential::generate("client-one", "key-one").unwrap(),
            Duration::from_secs(1),
        )
        .unwrap();
        assert!(matches!(
            client.get_management_operation("not-an-operation"),
            Err(Error::InvalidOperationId)
        ));
        assert!(matches!(
            client.get_management_operation(&"A".repeat(64)),
            Err(Error::InvalidOperationId)
        ));
        assert!(matches!(
            client.get_client_lifecycle_operation("not-an-operation"),
            Err(Error::InvalidOperationId)
        ));
        assert!(matches!(
            client.manage_client_lifecycle("-bad", &json!({}), None),
            Err(Error::InvalidClientId)
        ));
        assert!(matches!(
            client.onboard("", None),
            Err(Error::InvalidApplicationId)
        ));
        assert!(matches!(
            client.submit_typed_claim(
                &json!({}),
                1,
                "owner-grant-client-001",
                Some("has whitespace"),
            ),
            Err(Error::InvalidIdempotencyKey)
        ));
        assert!(matches!(
            client.submit_typed_claim(&json!({}), 0, "owner-grant-client-001", None),
            Err(Error::InvalidExpectedParticipationEpoch)
        ));
        // "." and ".." would be dropped by `path_segments_mut().push`, so claim ".." would
        // request /api/v1/contribution/claims/dispute-state.
        for claim_id in ["", "line\nbreak", ".", ".."] {
            assert!(matches!(
                client.get_dispute_state(claim_id),
                Err(Error::InvalidContributionIdentifier)
            ));
        }
        for subject in [".", ".."] {
            assert!(matches!(
                client.get_passport_projection(&PassportQuery {
                    subject,
                    owner_presentation_grant_id: "owner-grant-client-001",
                    purpose: "living_record",
                    recipient: "community-room-one",
                    period_starts_at_unix_seconds: 1,
                    period_ends_at_unix_seconds: 2,
                    after_claim_id: None,
                    limit: None,
                    sources: &[],
                }),
                Err(Error::InvalidContributionIdentifier)
            ));
        }
        assert!(matches!(
            client.get_dispute_state(&"x".repeat(129)),
            Err(Error::InvalidContributionIdentifier)
        ));
        assert!(matches!(
            client.get_passport_projection(&PassportQuery {
                subject: &"x".repeat(513),
                owner_presentation_grant_id: "owner-grant-client-001",
                purpose: "living_record",
                recipient: "community-room-one",
                period_starts_at_unix_seconds: 1,
                period_ends_at_unix_seconds: 2,
                after_claim_id: None,
                limit: None,
                sources: &[],
            }),
            Err(Error::InvalidContributionIdentifier)
        ));
        for limit in [0, 201] {
            assert!(matches!(
                client.get_passport_projection(&PassportQuery {
                    subject: "member-one",
                    owner_presentation_grant_id: "owner-grant-client-001",
                    purpose: "living_record",
                    recipient: "community-room-one",
                    period_starts_at_unix_seconds: 1,
                    period_ends_at_unix_seconds: 2,
                    after_claim_id: None,
                    limit: Some(limit),
                    sources: &[],
                }),
                Err(Error::InvalidPassportLimit)
            ));
        }
        assert!(matches!(
            client.get_passport_projection(&PassportQuery {
                subject: "member-one",
                owner_presentation_grant_id: "owner-grant-client-001",
                purpose: "living_record",
                recipient: "community-room-one",
                period_starts_at_unix_seconds: 1,
                period_ends_at_unix_seconds: 2,
                after_claim_id: Some("line\nbreak"),
                limit: Some(50),
                sources: &[],
            }),
            Err(Error::InvalidContributionIdentifier)
        ));
        PassportQuery {
            subject: "member-one",
            owner_presentation_grant_id: "owner-grant-client-001",
            purpose: "living_record",
            recipient: "community-room-one",
            period_starts_at_unix_seconds: 1,
            period_ends_at_unix_seconds: 2,
            after_claim_id: Some("claim-opaque-0007"),
            limit: Some(200),
            sources: &[],
        }
        .validate()
        .unwrap();
        for query in [
            PassportQuery {
                subject: "member-one",
                owner_presentation_grant_id: "owner-grant-client-001",
                purpose: "",
                recipient: "community-room-one",
                period_starts_at_unix_seconds: 1,
                period_ends_at_unix_seconds: 2,
                after_claim_id: None,
                limit: None,
                sources: &[],
            },
            PassportQuery {
                subject: "member-one",
                owner_presentation_grant_id: "owner-grant-client-001",
                purpose: "living_record",
                recipient: "community-room-one",
                period_starts_at_unix_seconds: 3,
                period_ends_at_unix_seconds: 2,
                after_claim_id: None,
                limit: None,
                sources: &[],
            },
        ] {
            assert!(matches!(
                client.get_passport_projection(&query),
                Err(Error::InvalidProjectionBinding)
            ));
        }
        assert!(matches!(
            client.get_operator_history("limit=0"),
            Err(Error::InvalidHistoryQuery)
        ));
        assert!(matches!(
            client.get_operator_history("query=ok&query=again"),
            Err(Error::InvalidHistoryQuery)
        ));
        let malformed_history = json!({
            "client_id": "client-one",
            "client_assertion": "header.payload.signature",
            "limit": 201,
        });
        let bearer = AssertionBearer::new("https://example.test", Duration::from_secs(1)).unwrap();
        assert!(matches!(
            bearer.get_consumer_history(
                "client-one",
                "header.payload.signature",
                &malformed_history,
            ),
            Err(Error::InvalidHistoryQuery)
        ));
        assert!(matches!(
            bearer.get_consumer_history_detail(
                "client-one",
                "header.payload.signature",
                "line\nbreak",
            ),
            Err(Error::InvalidHistoryCursor)
        ));
        assert!(matches!(
            bearer
                .issue_status_challenge(&json!({"application_id": "bad id", "key_id": "key-one"})),
            Err(Error::InvalidRegistrationStatusRequest)
        ));
        assert!(matches!(
            bearer.check_registration_status(
                &json!({"challenge_id": "challenge-one", "proof": "short"})
            ),
            Err(Error::InvalidRegistrationStatusRequest)
        ));
    }

    #[test]
    fn public_status_methods_never_exchange_a_workload_token() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let server = serve_until(listener, Arc::clone(&stop), |stream| {
            let (headers, body) = read_request(&stream);
            assert!(!headers.to_ascii_lowercase().contains("authorization:"));
            if headers.starts_with("POST /api/v1/registration-status/challenge HTTP/1.1") {
                assert_eq!(body["application_id"], "application-one");
                assert_eq!(body["key_id"], "key-one");
                assert!(body.get("seed").is_none());
                respond(
                    stream,
                    "200 OK",
                    json!({
                        "challenge_id":"ch_test",
                        "nonce":"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA",
                        "expires_at_unix_seconds":200,
                        "proof_audience":"ratahq-registration-status",
                        "proof_type":"ratahq-registration-status+jwt"
                    }),
                );
            } else {
                assert!(headers.starts_with("POST /api/v1/registration-status HTTP/1.1"));
                assert_eq!(body["challenge_id"], "ch_test");
                assert!(body.get("seed").is_none());
                respond(
                    stream,
                    "200 OK",
                    json!({"status":"pending","request_id":"req-one"}),
                );
            }
        });
        let bearer =
            AssertionBearer::new(&format!("http://{address}"), Duration::from_secs(5)).unwrap();
        let credential = Credential::generate("application-one", "key-one").unwrap();
        let public = credential.public().unwrap();
        let challenge = bearer
            .issue_status_challenge(&json!({
                "application_id": public.client_id,
                "key_id": public.key_id,
                "verifying_key": URL_SAFE_NO_PAD.encode(public.verifying_key),
            }))
            .unwrap();
        assert_eq!(challenge["challenge_id"], "ch_test");
        let status = bearer
            .check_registration_status(&json!({
                "challenge_id": "ch_test",
                "proof": "header.claims.signature",
            }))
            .unwrap();
        assert_eq!(status["status"], "pending");
        stop.store(true, Ordering::SeqCst);
        server.join().unwrap();
    }

    #[test]
    fn jwt_has_exact_vocabulary_and_valid_signature() {
        let credential = Credential::generate("client-one", "key-one").unwrap();
        let jwt = credential
            .signed_assertion("https://rata.test/api/v1/token", 100)
            .unwrap();
        let parts: Vec<_> = jwt.split('.').collect();
        assert_eq!(parts.len(), 3);
        let header: Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).unwrap()).unwrap();
        let claims: Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
        assert_eq!(header, json!({"alg":"EdDSA","kid":"key-one","typ":"JWT"}));
        assert_eq!(claims.as_object().unwrap().len(), 6);
        assert_eq!(claims["iss"], "client-one");
        assert_eq!(claims["sub"], "client-one");
        assert_eq!(claims["iat"], 100);
        assert_eq!(claims["exp"], 220);
        let public = credential.public().unwrap();
        let key = VerifyingKey::from_bytes(&public.verifying_key).unwrap();
        let signature = Signature::from_slice(&URL_SAFE_NO_PAD.decode(parts[2]).unwrap()).unwrap();
        key.verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &signature)
            .unwrap();
        validate_consumer_identifier(claims["jti"].as_str().unwrap()).unwrap();
        validate_idempotency_key(claims["jti"].as_str().unwrap()).unwrap();
    }

    #[test]
    fn generated_jtis_always_match_the_server_identifier_grammar() {
        let credential = Credential::generate("client-one", "key-one").unwrap();
        for _ in 0..256 {
            let jwt = credential
                .signed_assertion("https://rata.test/api/v1/token", 100)
                .unwrap();
            let claims: Value = serde_json::from_slice(
                &URL_SAFE_NO_PAD
                    .decode(jwt.split('.').nth(1).unwrap())
                    .unwrap(),
            )
            .unwrap();
            let jti = claims["jti"].as_str().unwrap();
            validate_consumer_identifier(jti).unwrap();
            validate_idempotency_key(jti).unwrap();
        }
    }

    #[test]
    fn credential_file_is_private_strict_and_never_overwritten() {
        let credential = Credential::generate("client-one", "key-one").unwrap();
        let path =
            std::env::temp_dir().join(format!("ratahq-credential-{}.json", random_id().unwrap()));
        credential.save_new(&path).unwrap();
        assert!(matches!(
            credential.save_new(&path),
            Err(Error::AlreadyExists)
        ));
        assert!(!format!("{credential:?}").contains(&credential.seed));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        let mut value: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        value["extra"] = json!(true);
        std::fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert!(matches!(
            Credential::load(&path),
            Err(Error::InvalidCredential)
        ));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn real_http_journey_exchanges_assertion_and_submits_with_bearer_and_idempotency() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (token_headers, token_body) = read_request(&token_stream);
            assert!(token_headers.starts_with("POST /api/v1/token HTTP/1.1"));
            assert_eq!(token_body["client_id"], "client-http");
            assert_eq!(token_body["client_assertion_type"], CLIENT_ASSERTION_TYPE);
            let assertion: Vec<_> = token_body["client_assertion"]
                .as_str()
                .unwrap()
                .split('.')
                .collect();
            assert_eq!(assertion.len(), 3);
            let claims: Value =
                serde_json::from_slice(&URL_SAFE_NO_PAD.decode(assertion[1]).unwrap()).unwrap();
            assert_eq!(claims["aud"], "https://public.example.test/api/v1/token");
            respond(
                token_stream,
                "200 OK",
                json!({
                    "access_token":"rt1_test_token",
                    "token_type":"Bearer",
                    "expires_at":now().unwrap() + 600,
                    "scope":["trust-submit"]
                }),
            );

            let (submit_stream, _) = listener.accept().unwrap();
            let (submit_headers, submit_body) = read_request(&submit_stream);
            assert!(submit_headers.starts_with("POST /api/v1/contribution/typed-claims HTTP/1.1"));
            let normalized = submit_headers.to_ascii_lowercase();
            assert!(normalized.contains("authorization: bearer rt1_test_token\r\n"));
            assert!(normalized.contains("idempotency-key: abcdefghijklmnopqrstuvwxyz123456\r\n"));
            assert!(normalized.contains("expected-participation-epoch: 7\r\n"));
            assert!(normalized.contains("owner-presentation-grant-id: owner-grant-client-001\r\n"));
            assert_eq!(
                submit_body,
                json!({
                    "signal_type":"collaboration:task-completed/v1",
                    "category":"task_completion"
                })
            );
            respond(
                submit_stream,
                "200 OK",
                json!({"result":{"operation_id":"test-operation"}}),
            );
        });

        let client = ConsumerClient::new(
            &format!("http://{address}"),
            Some("https://public.example.test/api/v1/token"),
            Credential::generate("client-http", "key-http").unwrap(),
            Duration::from_secs(5),
        )
        .unwrap();
        let result = client
            .submit_typed_claim(
                &json!({
                    "signal_type":"collaboration:task-completed/v1",
                    "category":"task_completion"
                }),
                7,
                "owner-grant-client-001",
                Some("abcdefghijklmnopqrstuvwxyz123456"),
            )
            .unwrap();
        assert_eq!(result["result"]["operation_id"], "test-operation");
        server.join().unwrap();
    }

    #[test]
    fn assertion_bearer_verify_exchanges_supplied_assertion_once() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (token_headers, request_body) = read_request(&token_stream);
            assert!(token_headers.starts_with("POST /api/v1/token HTTP/1.1"));
            assert_eq!(request_body["client_id"], "client-external");
            assert_eq!(request_body["client_assertion_type"], CLIENT_ASSERTION_TYPE);
            assert_eq!(request_body["client_assertion"], "header.claims.signature");
            respond(
                token_stream,
                "200 OK",
                token_body("rt_external_verify", 600),
            );
        });

        let bearer =
            AssertionBearer::new(&format!("http://{address}"), Duration::from_secs(5)).unwrap();
        let grant = bearer
            .verify("client-external", "header.claims.signature")
            .unwrap();
        assert_eq!(grant.scope, vec!["trust-submit".to_owned()]);
        assert!(grant.expires_at > now().unwrap());
        server.join().unwrap();
    }

    #[test]
    fn assertion_bearer_submit_uses_fresh_bearer_without_retry() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        let server_hits = hits.clone();
        let server = std::thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            server_hits.fetch_add(1, Ordering::SeqCst);
            let (_, request_body) = read_request(&token_stream);
            assert_eq!(request_body["client_assertion"], "header.claims.signature");
            respond(
                token_stream,
                "200 OK",
                token_body("rt_external_submit", 600),
            );

            let (submit_stream, _) = listener.accept().unwrap();
            server_hits.fetch_add(1, Ordering::SeqCst);
            let (submit_headers, _) = read_request(&submit_stream);
            let normalized = submit_headers.to_ascii_lowercase();
            assert!(normalized.contains("authorization:"));
            assert!(normalized.contains("rt_external_submit"));
            respond(
                submit_stream,
                "401 Unauthorized",
                json!({"code": "invalid-token", "detail": "revoked"}),
            );
        });

        let bearer =
            AssertionBearer::new(&format!("http://{address}"), Duration::from_secs(5)).unwrap();
        let outcome = bearer.submit_typed_claim(
            "client-external",
            "header.claims.signature",
            &json!({"signal_type": "s", "category": "c"}),
            3,
            "owner-grant-external-001",
            Some("abcdefghijklmnopqrstuvwxyz123456"),
        );
        assert!(
            matches!(outcome, Err(Error::Http { status, .. }) if status == reqwest::StatusCode::UNAUTHORIZED),
            "{outcome:?}"
        );
        // The call returned, so the count is final: one exchange, one submit, no
        // re-exchange (the same assertion must never be exchanged twice).
        assert_eq!(hits.load(Ordering::SeqCst), 2);
        server.join().unwrap();
    }

    #[test]
    fn assertion_bearer_rejects_malformed_assertion_off_wire() {
        // Unroutable origin: any wire attempt would surface as Transport, so
        // InvalidCredential proves validation happened before the first byte.
        let bearer = AssertionBearer::new("http://127.0.0.1:1", Duration::from_secs(2)).unwrap();
        let long = "a.".repeat(3000);
        for bad in [
            "",
            "no-dots-here",
            "two.only",
            "one.two.three.four",
            "header..signature",
            ".claims.signature",
            "header.claims.",
            "heade\tr.claims.signature",
            long.as_str(),
        ] {
            assert!(
                matches!(
                    bearer.verify("client-external", bad),
                    Err(Error::InvalidCredential)
                ),
                "{bad:?}"
            );
        }
        assert!(matches!(
            bearer.verify("not a client id!", "header.claims.signature"),
            Err(Error::InvalidCredential)
        ));
    }

    #[test]
    fn assertion_bearer_rejects_bad_token_shape() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (_, _) = read_request(&token_stream);
            respond(
                token_stream,
                "200 OK",
                json!({
                    "access_token": "rt_bad_shape",
                    "token_type": "MAC",
                    "expires_at": now().unwrap() + 600,
                    "scope": ["trust-submit"],
                }),
            );
        });

        let bearer =
            AssertionBearer::new(&format!("http://{address}"), Duration::from_secs(5)).unwrap();
        assert!(matches!(
            bearer.verify("client-external", "header.claims.signature"),
            Err(Error::ResponseJson)
        ));
        server.join().unwrap();
    }

    fn token_body(access_token: &str, expires_in: u64) -> Value {
        json!({
            "access_token": access_token,
            "token_type": "Bearer",
            "expires_at": now().unwrap() + expires_in,
            "scope": ["trust-submit"],
        })
    }

    /// Read only the head of a request: GETs carry no body, so the
    /// JSON-body reader cannot be used for them.
    fn read_head(mut stream: &TcpStream) -> String {
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut bytes = Vec::new();
        let mut buffer = [0_u8; 4096];
        loop {
            let count = stream.read(&mut buffer).unwrap();
            assert_ne!(count, 0, "request ended before its head");
            bytes.extend_from_slice(&buffer[..count]);
            if let Some(end) = bytes.windows(4).position(|part| part == b"\r\n\r\n") {
                return String::from_utf8(bytes[..end].to_vec()).unwrap();
            }
        }
    }

    fn cached_test_client(address: &std::net::SocketAddr) -> ConsumerClient {
        ConsumerClient::new(
            &format!("http://{address}"),
            Some("https://public.example.test/api/v1/token"),
            Credential::generate("client-cache", "key-cache").unwrap(),
            Duration::from_secs(5),
        )
        .unwrap()
    }

    #[test]
    fn second_submit_reuses_the_cached_token() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let token_hits = Arc::new(AtomicUsize::new(0));
        let server_hits = Arc::clone(&token_hits);
        let server = std::thread::spawn(move || {
            // Two submits but only one exchange: 3 connections total.
            for _ in 0..3 {
                let (stream, _) = listener.accept().unwrap();
                let (headers, _) = read_request(&stream);
                if headers.starts_with("POST /api/v1/token HTTP/1.1") {
                    server_hits.fetch_add(1, Ordering::SeqCst);
                    respond(stream, "200 OK", token_body("rt1_cached_token", 600));
                } else {
                    assert!(headers.starts_with("POST /api/v1/contribution/typed-claims HTTP/1.1"));
                    assert!(
                        headers
                            .to_ascii_lowercase()
                            .contains("authorization: bearer rt1_cached_token\r\n")
                    );
                    respond(stream, "200 OK", json!({"result": {"ok": true}}));
                }
            }
        });

        let client = cached_test_client(&address);
        for key in [
            "abcdefghijklmnopqrstuvwxyz123456",
            "bcdefghijklmnopqrstuvwxyz1234567",
        ] {
            client
                .submit_typed_claim(
                    &json!({
                        "signal_type": "community:appreciation/v1",
                        "category": "reaction"
                    }),
                    1,
                    "owner-grant-client-001",
                    Some(key),
                )
                .unwrap();
        }
        assert_eq!(token_hits.load(Ordering::SeqCst), 1);
        server.join().unwrap();
    }

    #[test]
    fn token_inside_the_refresh_skew_is_not_reused() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let token_hits = Arc::new(AtomicUsize::new(0));
        let server_hits = Arc::clone(&token_hits);
        let server = std::thread::spawn(move || {
            // Both submits re-exchange: 4 connections total.
            for _ in 0..4 {
                let (stream, _) = listener.accept().unwrap();
                let (headers, _) = read_request(&stream);
                if headers.starts_with("POST /api/v1/token HTTP/1.1") {
                    server_hits.fetch_add(1, Ordering::SeqCst);
                    respond(
                        stream,
                        "200 OK",
                        token_body("rt1_skew_token", TOKEN_REFRESH_SKEW_SECONDS - 1),
                    );
                } else {
                    respond(stream, "200 OK", json!({"result": {"ok": true}}));
                }
            }
        });

        let client = cached_test_client(&address);
        for key in [
            "abcdefghijklmnopqrstuvwxyz123456",
            "bcdefghijklmnopqrstuvwxyz1234567",
        ] {
            client
                .submit_typed_claim(
                    &json!({
                        "signal_type": "learning:self-declared-skill/v1",
                        "category": "self_declaration"
                    }),
                    1,
                    "owner-grant-client-001",
                    Some(key),
                )
                .unwrap();
        }
        assert_eq!(token_hits.load(Ordering::SeqCst), 2);
        server.join().unwrap();
    }

    #[test]
    fn unauthorized_clears_the_cache_and_retries_once() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let token_hits = Arc::new(AtomicUsize::new(0));
        let server_hits = Arc::clone(&token_hits);
        let server = std::thread::spawn(move || {
            let (first_token, _) = listener.accept().unwrap();
            let (headers, _) = read_request(&first_token);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            server_hits.fetch_add(1, Ordering::SeqCst);
            respond(first_token, "200 OK", token_body("rt1_stale_token", 600));

            let (first_submit, _) = listener.accept().unwrap();
            let (headers, _) = read_request(&first_submit);
            assert!(
                headers
                    .to_ascii_lowercase()
                    .contains("authorization: bearer rt1_stale_token\r\n")
            );
            respond(
                first_submit,
                "401 Unauthorized",
                json!({"code": "invalid-token", "detail": "token expired"}),
            );

            let (second_token, _) = listener.accept().unwrap();
            let (headers, _) = read_request(&second_token);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            server_hits.fetch_add(1, Ordering::SeqCst);
            respond(second_token, "200 OK", token_body("rt1_fresh_token", 600));

            let (retry, _) = listener.accept().unwrap();
            let (headers, _) = read_request(&retry);
            assert!(
                headers
                    .to_ascii_lowercase()
                    .contains("authorization: bearer rt1_fresh_token\r\n")
            );
            respond(retry, "200 OK", json!({"result": {"recovered": true}}));
        });

        let client = cached_test_client(&address);
        let result = client
            .submit_typed_claim(
                &json!({
                    "signal_type": "marketplace:delivery-review/v1",
                    "category": "fulfilment"
                }),
                1,
                "owner-grant-client-001",
                Some("abcdefghijklmnopqrstuvwxyz123456"),
            )
            .unwrap();
        assert_eq!(result["result"]["recovered"], true);
        assert_eq!(token_hits.load(Ordering::SeqCst), 2);
        server.join().unwrap();
    }

    #[test]
    fn forbidden_does_not_re_exchange_or_retry() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let token_hits = Arc::new(AtomicUsize::new(0));
        let server_hits = Arc::clone(&token_hits);
        let server = std::thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (headers, _) = read_request(&token_stream);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            server_hits.fetch_add(1, Ordering::SeqCst);
            respond(token_stream, "200 OK", token_body("rt1_forbidden", 600));

            let (submit_stream, _) = listener.accept().unwrap();
            let (_, _) = read_request(&submit_stream);
            respond(
                submit_stream,
                "403 Forbidden",
                json!({"code": "access-denied", "detail": "no scope"}),
            );
        });

        let client = cached_test_client(&address);
        match client.submit_typed_claim(
            &json!({
                "signal_type": "community:appreciation/v1",
                "category": "affirmation"
            }),
            1,
            "owner-grant-client-001",
            Some("abcdefghijklmnopqrstuvwxyz123456"),
        ) {
            Err(Error::Http { status, code, .. }) => {
                assert_eq!(status, StatusCode::FORBIDDEN);
                assert_eq!(code.as_deref(), Some("access-denied"));
            }
            other => panic!("expected a 403 problem, got {other:?}"),
        }
        assert_eq!(token_hits.load(Ordering::SeqCst), 1);
        server.join().unwrap();
    }

    #[test]
    fn lifecycle_and_scoped_reads_use_the_contribution_surface() {
        const CLAIM_ID: &str = "example://member/alex/event/3";
        const SUBJECT: &str = "example://member/alex";
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (headers, _) = read_request(&token_stream);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            respond(token_stream, "200 OK", token_body("rt1_contribution", 600));

            let (event_stream, _) = listener.accept().unwrap();
            let (headers, body) = read_request(&event_stream);
            assert!(headers.starts_with("POST /api/v1/contribution/lifecycle-events HTTP/1.1"));
            assert!(headers.contains("expected-participation-epoch: 1\r\n"));
            assert_eq!(body["event"]["event_id"], "event-one");
            respond(
                event_stream,
                "200 OK",
                json!({"result":{"state":"disputed"}}),
            );

            let (dispute_stream, _) = listener.accept().unwrap();
            let headers = read_head(&dispute_stream);
            assert!(headers.starts_with(
                    "GET /api/v1/contribution/claims/example:%2F%2Fmember%2Falex%2Fevent%2F3/dispute-state HTTP/1.1"
                ));
            respond(dispute_stream, "200 OK", json!({"claim_id": CLAIM_ID}));

            let (projection_stream, _) = listener.accept().unwrap();
            let headers = read_head(&projection_stream);
            assert!(headers.starts_with(
                "GET /api/v1/passport/subjects/example:%2F%2Fmember%2Falex/projection?"
            ));
            assert!(headers.contains("owner_presentation_grant_id=memegang+amanah+bendahara"));
            assert!(headers.contains("purpose=living_record"));
            assert!(headers.contains("recipient=kegiatan-process"));
            assert!(headers.contains("period_starts_at_unix_seconds=1"));
            assert!(headers.contains("period_ends_at_unix_seconds=2"));
            assert!(
                headers.contains("after_claim_id=collaboration%3A%2F%2Fclaims%2Fopaque%2F0007")
            );
            assert!(headers.contains("limit=37"));
            respond(projection_stream, "200 OK", json!({"subject": SUBJECT}));
        });

        let client = cached_test_client(&address);
        let event = json!({"event":{"event_id":"event-one"}});
        assert_eq!(
            client
                .submit_lifecycle_event(&event, 1, Some("abcdefghijklmnopqrstuvwxyz123456"))
                .unwrap()["result"]["state"],
            "disputed"
        );
        assert_eq!(
            client.get_dispute_state(CLAIM_ID).unwrap()["claim_id"],
            CLAIM_ID
        );
        let query = PassportQuery {
            subject: SUBJECT,
            owner_presentation_grant_id: "memegang amanah bendahara",
            purpose: "living_record",
            recipient: "kegiatan-process",
            period_starts_at_unix_seconds: 1,
            period_ends_at_unix_seconds: 2,
            after_claim_id: Some("collaboration://claims/opaque/0007"),
            limit: Some(37),
            sources: &[],
        };
        assert_eq!(
            client.get_passport_projection(&query).unwrap()["subject"],
            SUBJECT
        );
        server.join().unwrap();
    }

    #[test]
    fn client_remains_send_and_sync_with_the_cache() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<ConsumerClient>();
    }

    #[test]
    fn management_lifecycle_and_operation_reads_use_the_management_surface() {
        let onboarding_operation_id = "c".repeat(64);
        let lifecycle_operation_id = "d".repeat(64);
        let lifecycle_operation_id_for_server = lifecycle_operation_id.clone();
        let lifecycle_read_path = format!(
            "GET /api/v1/management/client-lifecycle-operations/{lifecycle_operation_id} HTTP/1.1"
        );
        let onboarding_read_path =
            format!("GET /api/v1/management/operations/{onboarding_operation_id} HTTP/1.1");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (headers, _) = read_request(&token_stream);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            respond(token_stream, "200 OK", token_body("rt1_mgmt_token", 600));

            let (manage_stream, _) = listener.accept().unwrap();
            let (headers, body) = read_request(&manage_stream);
            assert!(headers.starts_with(
                "POST /api/v1/management/clients/client-managed-one/lifecycle HTTP/1.1"
            ));
            let normalized = headers.to_ascii_lowercase();
            assert!(normalized.contains("authorization: bearer rt1_mgmt_token\r\n"));
            assert!(normalized.contains("idempotency-key: lifecycle-management-key-001\r\n"));
            assert_eq!(
                body,
                json!({
                    "created_at_unix_seconds": 1,
                    "expected_client_epoch": 1,
                    "expected_key_epoch": 1,
                    "expected_grant_epoch": 1,
                    "action": {"action": "disable-authority"}
                })
            );
            respond(
                manage_stream,
                "200 OK",
                json!({"result": {"operation_id": lifecycle_operation_id_for_server}}),
            );

            let (lifecycle_read_stream, _) = listener.accept().unwrap();
            let headers = read_head(&lifecycle_read_stream);
            assert!(headers.starts_with(&lifecycle_read_path), "{headers}");
            assert!(
                headers
                    .to_ascii_lowercase()
                    .contains("authorization: bearer rt1_mgmt_token\r\n")
            );
            respond(
                lifecycle_read_stream,
                "200 OK",
                json!({"result": {"operation_id": "lifecycle-operation"}}),
            );

            let (onboarding_read_stream, _) = listener.accept().unwrap();
            let headers = read_head(&onboarding_read_stream);
            assert!(headers.starts_with(&onboarding_read_path), "{headers}");
            respond(
                onboarding_read_stream,
                "200 OK",
                json!({"result": {"operation_id": "onboard-operation"}}),
            );
        });

        let client = cached_test_client(&address);
        let body = json!({
            "created_at_unix_seconds": 1,
            "expected_client_epoch": 1,
            "expected_key_epoch": 1,
            "expected_grant_epoch": 1,
            "action": {"action": "disable-authority"}
        });
        let managed = client
            .manage_client_lifecycle(
                "client-managed-one",
                &body,
                Some("lifecycle-management-key-001"),
            )
            .unwrap();
        assert_eq!(managed["result"]["operation_id"], lifecycle_operation_id);
        let lifecycle = client
            .get_client_lifecycle_operation(&lifecycle_operation_id)
            .unwrap();
        assert_eq!(lifecycle["result"]["operation_id"], "lifecycle-operation");
        let onboarding = client
            .get_management_operation(&onboarding_operation_id)
            .unwrap();
        assert_eq!(onboarding["result"]["operation_id"], "onboard-operation");
        server.join().unwrap();
    }

    struct ForcedTime;

    impl ForcedTime {
        fn new(value: u64) -> Self {
            test_clock::set(value);
            Self
        }

        fn set(&self, value: u64) {
            test_clock::set(value);
        }
    }

    impl Drop for ForcedTime {
        fn drop(&mut self) {
            test_clock::clear();
        }
    }

    const ONBOARD_KEY: &str = "abcdefghijklmnopqrstuvwxyz123456";
    const ONBOARD_RESULT: &str = "onboard-operation-one";

    fn idempotency_header(headers: &str) -> String {
        headers
            .lines()
            .find(|line| line.to_ascii_lowercase().starts_with("idempotency-key:"))
            .and_then(|line| line.split_once(':'))
            .map(|(_, value)| value.trim().to_owned())
            .expect("idempotency key")
    }

    fn bearer_token(headers: &str) -> String {
        headers
            .lines()
            .find(|line| {
                line.to_ascii_lowercase()
                    .starts_with("authorization: bearer ")
            })
            .and_then(|line| line.split_whitespace().nth(2))
            .map(str::to_owned)
            .expect("bearer")
    }

    fn read_http(mut stream: &TcpStream) -> (String, Option<Value>) {
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut bytes = Vec::new();
        let mut buffer = [0_u8; 4096];
        loop {
            let count = stream.read(&mut buffer).unwrap();
            assert_ne!(count, 0, "request ended before its declared body");
            bytes.extend_from_slice(&buffer[..count]);
            let Some(header_end) = bytes.windows(4).position(|part| part == b"\r\n\r\n") else {
                continue;
            };
            let headers = String::from_utf8(bytes[..header_end].to_vec()).unwrap();
            let content_length = headers
                .lines()
                .find_map(|line| {
                    line.to_ascii_lowercase()
                        .strip_prefix("content-length: ")
                        .and_then(|value| value.parse::<usize>().ok())
                })
                .unwrap_or(0);
            if bytes.len() >= header_end + 4 + content_length {
                let body_bytes = &bytes[header_end + 4..header_end + 4 + content_length];
                if body_bytes.is_empty() {
                    return (headers, None);
                }
                return (headers, Some(serde_json::from_slice(body_bytes).unwrap()));
            }
        }
    }

    fn serve_until(
        listener: TcpListener,
        stop: Arc<AtomicBool>,
        handler: impl Fn(TcpStream) + Send + Sync + 'static,
    ) -> thread::JoinHandle<()> {
        let handler = Arc::new(handler);
        thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            let mut children = Vec::new();
            let deadline = Instant::now() + Duration::from_secs(10);
            while Instant::now() < deadline {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let handler = Arc::clone(&handler);
                        children.push(thread::spawn(move || {
                            let _ = stream.set_nonblocking(false);
                            handler(stream);
                        }));
                    }
                    Err(error) if error.kind() == ErrorKind::WouldBlock => {
                        if stop.load(Ordering::SeqCst) {
                            break;
                        }
                        thread::sleep(Duration::from_millis(2));
                    }
                    Err(_) => break,
                }
            }
            for child in children {
                let _ = child.join();
            }
        })
    }

    fn recv_timeout<T: Send + 'static>(
        timeout: Duration,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> T {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(work());
        });
        rx.recv_timeout(timeout)
            .expect("client operation timed out")
    }

    fn management_operation_id() -> String {
        "c".repeat(64)
    }

    fn onboard_fingerprint(headers: &str, body: &Value) -> (String, u64, String) {
        (
            idempotency_header(headers),
            body["created_at_unix_seconds"].as_u64().unwrap(),
            body["application_id"].as_str().unwrap().to_owned(),
        )
    }

    #[test]
    fn remediation_sec_06_later_second_retry_returns_same_result() {
        let time = ForcedTime::new(1_700_000_000);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let server_seen = Arc::clone(&seen);
        let server = thread::spawn(move || {
            for _ in 0..3 {
                let (stream, _) = listener.accept().unwrap();
                let (headers, body) = read_request(&stream);
                if headers.starts_with("POST /api/v1/token HTTP/1.1") {
                    respond(stream, "200 OK", token_body("rt1_onboard", 600));
                    continue;
                }
                assert!(headers.starts_with("POST /api/v1/management/applications HTTP/1.1"));
                server_seen
                    .lock()
                    .unwrap()
                    .push(onboard_fingerprint(&headers, &body));
                respond(
                    stream,
                    "200 OK",
                    json!({"result": {"operation_id": ONBOARD_RESULT}}),
                );
            }
        });

        let client = cached_test_client(&address);
        let first = client
            .onboard("application-one", Some(ONBOARD_KEY))
            .unwrap();
        time.set(1_700_000_001);
        let second = client
            .onboard("application-one", Some(ONBOARD_KEY))
            .unwrap();
        assert_eq!(first, second);
        assert_eq!(first["result"]["operation_id"], ONBOARD_RESULT);
        let recorded = seen.lock().unwrap().clone();
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0], recorded[1]);
        assert_eq!(recorded[0].1, 1_700_000_000);
        server.join().unwrap();
    }

    #[test]
    fn remediation_sec_06_lost_response_retry_reuses_prepared_body() {
        let time = ForcedTime::new(1_700_000_100);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let server_seen = Arc::clone(&seen);
        let server = thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (headers, _) = read_request(&token_stream);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            respond(token_stream, "200 OK", token_body("rt1_onboard", 600));

            let (lost, _) = listener.accept().unwrap();
            let (headers, body) = read_request(&lost);
            assert!(headers.starts_with("POST /api/v1/management/applications HTTP/1.1"));
            server_seen
                .lock()
                .unwrap()
                .push(onboard_fingerprint(&headers, &body));
            drop(lost);

            let (retry, _) = listener.accept().unwrap();
            let (headers, body) = read_request(&retry);
            server_seen
                .lock()
                .unwrap()
                .push(onboard_fingerprint(&headers, &body));
            respond(
                retry,
                "200 OK",
                json!({"result": {"operation_id": ONBOARD_RESULT}}),
            );
        });

        let client = cached_test_client(&address);
        assert!(matches!(
            client.onboard("application-one", Some(ONBOARD_KEY)),
            Err(Error::Transport)
        ));
        time.set(1_700_000_101);
        let recovered = client
            .onboard("application-one", Some(ONBOARD_KEY))
            .unwrap();
        assert_eq!(recovered["result"]["operation_id"], ONBOARD_RESULT);
        let recorded = seen.lock().unwrap().clone();
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0], recorded[1]);
        server.join().unwrap();
    }

    #[test]
    fn remediation_sec_06_changed_semantic_request_conflicts() {
        let _time = ForcedTime::new(1_700_000_200);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (headers, _) = read_request(&token_stream);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            respond(token_stream, "200 OK", token_body("rt1_onboard", 600));

            let (first, _) = listener.accept().unwrap();
            let (headers, body) = read_request(&first);
            let original = onboard_fingerprint(&headers, &body);
            respond(
                first,
                "200 OK",
                json!({"result": {"operation_id": ONBOARD_RESULT}}),
            );

            let (second, _) = listener.accept().unwrap();
            let (headers, body) = read_request(&second);
            let replay = onboard_fingerprint(&headers, &body);
            assert_eq!(replay.0, original.0);
            assert_ne!(replay, original);
            respond(
                second,
                "409 Conflict",
                json!({"code": "idempotency-fingerprint-mismatch", "detail": "changed request"}),
            );
        });

        let client = cached_test_client(&address);
        let committed = client
            .onboard("application-one", Some(ONBOARD_KEY))
            .unwrap();
        assert_eq!(committed["result"]["operation_id"], ONBOARD_RESULT);
        match client.onboard("application-two", Some(ONBOARD_KEY)) {
            Err(Error::Http { status, code, .. }) => {
                assert_eq!(status, StatusCode::CONFLICT);
                assert_eq!(code.as_deref(), Some("idempotency-fingerprint-mismatch"));
            }
            other => panic!("expected a fingerprint conflict, got {other:?}"),
        }
        server.join().unwrap();
    }

    #[test]
    fn remediation_sec_06_prepared_body_bytes_identical_across_seconds() {
        let time = ForcedTime::new(1_700_000_300);
        let path =
            std::env::temp_dir().join(format!("ratahq-prepared-{}.json", random_id().unwrap()));
        let _ = std::fs::remove_file(&path);
        let first = PreparedOnboarding::load_or_create(&path, "application-one", Some(ONBOARD_KEY))
            .unwrap();
        time.set(1_700_000_301);
        let dropped = first.clone();
        drop(dropped);
        let second =
            PreparedOnboarding::load_or_create(&path, "application-one", Some(ONBOARD_KEY))
                .unwrap();
        assert_eq!(
            first.http_body_bytes().unwrap(),
            second.http_body_bytes().unwrap()
        );
        assert_eq!(first.created_at_unix_seconds(), 1_700_000_300);
        assert_eq!(second.created_at_unix_seconds(), 1_700_000_300);
        assert!(matches!(
            PreparedOnboarding::load_or_create(&path, "application-two", Some(ONBOARD_KEY)),
            Err(Error::PreparedOnboardingMismatch)
        ));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn remediation_sec_06_restart_loads_identical_prepared_bytes() {
        let time = ForcedTime::new(1_700_000_400);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let server_seen = Arc::clone(&seen);
        let server = thread::spawn(move || {
            for _ in 0..4 {
                let (stream, _) = listener.accept().unwrap();
                let (headers, body) = read_request(&stream);
                if headers.starts_with("POST /api/v1/token HTTP/1.1") {
                    respond(stream, "200 OK", token_body("rt1_onboard", 600));
                    continue;
                }
                server_seen
                    .lock()
                    .unwrap()
                    .push(onboard_fingerprint(&headers, &body));
                respond(
                    stream,
                    "200 OK",
                    json!({"result": {"operation_id": ONBOARD_RESULT}}),
                );
            }
        });

        let path = std::env::temp_dir().join(format!(
            "ratahq-prepared-restart-{}.json",
            random_id().unwrap()
        ));
        let _ = std::fs::remove_file(&path);
        let prepared =
            PreparedOnboarding::load_or_create(&path, "application-one", Some(ONBOARD_KEY))
                .unwrap();
        let first_client = cached_test_client(&address);
        let first = first_client.onboard_prepared(&prepared).unwrap();
        drop(first_client);
        time.set(1_700_000_401);
        let restored = PreparedOnboarding::load(&path).unwrap();
        assert_eq!(
            prepared.http_body_bytes().unwrap(),
            restored.http_body_bytes().unwrap()
        );
        let second_client = cached_test_client(&address);
        let second = second_client.onboard_prepared(&restored).unwrap();
        assert_eq!(first, second);
        let recorded = seen.lock().unwrap().clone();
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0], recorded[1]);
        std::fs::remove_file(path).unwrap();
        server.join().unwrap();
    }

    /// SEC-08 (independent review): waiting for the refresh slot is bounded by the client's
    /// timeout. A refresh stuck behind a slow token endpoint delays a waiter by at most one
    /// timeout period, after which the waiter fails typed instead of queueing without limit.
    #[test]
    fn remediation_sec_08_refresh_wait_is_bounded_by_the_timeout() {
        let client = Arc::new(
            ConsumerClient::new(
                "http://127.0.0.1:9",
                Some("https://public.example.test/api/v1/token"),
                Credential::generate("client-deadline", "key-deadline").unwrap(),
                Duration::from_millis(300),
            )
            .unwrap(),
        );
        let holder = {
            let client = Arc::clone(&client);
            thread::spawn(move || {
                let _slot = client.token_refresh.lock().unwrap();
                thread::sleep(Duration::from_millis(1_500));
            })
        };
        thread::sleep(Duration::from_millis(50));
        let started = Instant::now();
        let outcome = client.get_management_operation(&management_operation_id());
        let waited = started.elapsed();
        assert!(
            matches!(outcome, Err(Error::RefreshDeadline)),
            "{outcome:?}"
        );
        assert!(
            waited >= Duration::from_millis(250) && waited < Duration::from_millis(1_200),
            "waiter must give up at about one timeout, waited {waited:?}"
        );
        holder.join().unwrap();
        // Once the slot is free the same client proceeds to a real exchange attempt (which
        // fails on transport here, proving the deadline did not poison the client).
        assert!(!matches!(
            client.get_management_operation(&management_operation_id()),
            Err(Error::RefreshDeadline)
        ));
    }

    #[test]
    fn remediation_sec_08_concurrent_cold_cache_one_exchange() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let token_hits = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let server_hits = Arc::clone(&token_hits);
        let server_stop = Arc::clone(&stop);
        let server = serve_until(listener, server_stop, move |stream| {
            let (headers, _) = read_http(&stream);
            if headers.starts_with("POST /api/v1/token HTTP/1.1") {
                server_hits.fetch_add(1, Ordering::SeqCst);
                respond(stream, "200 OK", token_body("rt1_single", 600));
            } else {
                respond(stream, "200 OK", json!({"result": {"ok": true}}));
            }
        });

        let client = Arc::new(cached_test_client(&address));
        let n = 8;
        let barrier = Arc::new(Barrier::new(n));
        let operation_id = management_operation_id();
        let (tx, rx) = mpsc::channel();
        for _ in 0..n {
            let client = Arc::clone(&client);
            let barrier = Arc::clone(&barrier);
            let operation_id = operation_id.clone();
            let tx = tx.clone();
            thread::spawn(move || {
                barrier.wait();
                let _ = tx.send(client.get_management_operation(&operation_id));
            });
        }
        drop(tx);
        for _ in 0..n {
            rx.recv_timeout(Duration::from_secs(8))
                .expect("waiter timed out")
                .unwrap();
        }
        stop.store(true, Ordering::SeqCst);
        server.join().unwrap();
        assert_eq!(token_hits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn remediation_sec_08_delayed_post_401_cannot_erase_newer_token() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let token_hits = Arc::new(AtomicUsize::new(0));
        let server_hits = Arc::clone(&token_hits);
        let (held_tx, held_rx) = mpsc::channel();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let (headers, _) = read_http(&stream);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            server_hits.fetch_add(1, Ordering::SeqCst);
            respond(stream, "200 OK", token_body("rt1_gen1", 600));

            let (stream, _) = listener.accept().unwrap();
            let (headers, _) = read_http(&stream);
            assert!(headers.starts_with("POST /api/v1/contribution/typed-claims HTTP/1.1"));
            respond(stream, "200 OK", json!({"result": {"ok": true}}));

            let (stream, _) = listener.accept().unwrap();
            let (headers, _) = read_http(&stream);
            assert!(headers.starts_with("POST /api/v1/contribution/typed-claims HTTP/1.1"));
            assert_eq!(bearer_token(&headers), "rt1_gen1");
            held_tx.send(stream).unwrap();

            let (stream, _) = listener.accept().unwrap();
            let (headers, _) = read_http(&stream);
            assert_eq!(bearer_token(&headers), "rt1_gen1");
            respond(
                stream,
                "401 Unauthorized",
                json!({"code": "invalid-token", "detail": "expired"}),
            );

            let (stream, _) = listener.accept().unwrap();
            let (headers, _) = read_http(&stream);
            assert!(
                headers.starts_with("POST /api/v1/token HTTP/1.1"),
                "{headers}"
            );
            server_hits.fetch_add(1, Ordering::SeqCst);
            respond(stream, "200 OK", token_body("rt1_gen2", 600));

            let (stream, _) = listener.accept().unwrap();
            let (headers, _) = read_http(&stream);
            assert_eq!(bearer_token(&headers), "rt1_gen2");
            respond(stream, "200 OK", json!({"result": {"ok": true}}));

            let (stream, _) = listener.accept().unwrap();
            let (headers, _) = read_http(&stream);
            assert!(
                headers.starts_with("POST /api/v1/contribution/typed-claims HTTP/1.1"),
                "delayed POST 401 must retry without a third exchange: {headers}"
            );
            assert_eq!(bearer_token(&headers), "rt1_gen2");
            respond(stream, "200 OK", json!({"result": {"ok": true}}));

            let (stream, _) = listener.accept().unwrap();
            let (headers, _) = read_http(&stream);
            assert_eq!(bearer_token(&headers), "rt1_gen2");
            respond(stream, "200 OK", json!({"result": {"ok": true}}));
        });

        let client = Arc::new(cached_test_client(&address));
        let body = json!({
            "signal_type": "collaboration:task-completed/v1",
            "category": "task_completion"
        });
        client
            .submit_typed_claim(
                &body,
                1,
                "owner-grant-client-001",
                Some("warm-request-key-0000001"),
            )
            .unwrap();

        let delayed = Arc::clone(&client);
        let delayed_body = body.clone();
        let delayed_thread = thread::spawn(move || {
            delayed.submit_typed_claim(
                &delayed_body,
                1,
                "owner-grant-client-001",
                Some("delayed-request-key-0001"),
            )
        });
        let held = held_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("held POST request");

        client
            .submit_typed_claim(
                &body,
                1,
                "owner-grant-client-001",
                Some("refresh-request-key-0001"),
            )
            .unwrap();

        respond(
            held,
            "401 Unauthorized",
            json!({"code": "invalid-token", "detail": "stale"}),
        );
        delayed_thread.join().unwrap().unwrap();
        client
            .submit_typed_claim(
                &body,
                1,
                "owner-grant-client-001",
                Some("final-request-key-000001"),
            )
            .unwrap();
        server.join().unwrap();
        assert_eq!(token_hits.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn remediation_sec_08_failed_refresh_releases_waiters() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let allow = Arc::new(AtomicBool::new(false));
        let stop = Arc::new(AtomicBool::new(false));
        let server_allow = Arc::clone(&allow);
        let server_stop = Arc::clone(&stop);
        let server = serve_until(listener, server_stop, move |stream| {
            let (headers, _) = read_http(&stream);
            if headers.starts_with("POST /api/v1/token HTTP/1.1") {
                if server_allow.load(Ordering::SeqCst) {
                    respond(stream, "200 OK", token_body("rt1_recovered", 600));
                } else {
                    respond(
                        stream,
                        "500 Internal Server Error",
                        json!({"code": "token-unavailable", "detail": "denied"}),
                    );
                }
            } else {
                respond(stream, "200 OK", json!({"result": {"ok": true}}));
            }
        });

        let client = Arc::new(cached_test_client(&address));
        let operation_id = management_operation_id();
        let n = 4;
        let barrier = Arc::new(Barrier::new(n));
        let (tx, rx) = mpsc::channel();
        for _ in 0..n {
            let client = Arc::clone(&client);
            let barrier = Arc::clone(&barrier);
            let operation_id = operation_id.clone();
            let tx = tx.clone();
            thread::spawn(move || {
                barrier.wait();
                let _ = tx.send(client.get_management_operation(&operation_id));
            });
        }
        drop(tx);
        for _ in 0..n {
            assert!(
                rx.recv_timeout(Duration::from_secs(8))
                    .expect("failed waiter timed out")
                    .is_err()
            );
        }
        allow.store(true, Ordering::SeqCst);
        recv_timeout(Duration::from_secs(8), {
            let client = Arc::clone(&client);
            let operation_id = operation_id.clone();
            move || client.get_management_operation(&operation_id).unwrap()
        });
        stop.store(true, Ordering::SeqCst);
        server.join().unwrap();
    }

    #[test]
    fn remediation_sec_08_smallest_token_quota() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let token_hits = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let server_hits = Arc::clone(&token_hits);
        let server_stop = Arc::clone(&stop);
        let server = serve_until(listener, server_stop, move |stream| {
            let (headers, _) = read_http(&stream);
            if headers.starts_with("POST /api/v1/token HTTP/1.1") {
                let issued = server_hits.fetch_add(1, Ordering::SeqCst);
                if issued == 0 {
                    respond(stream, "200 OK", token_body("rt1_only", 600));
                } else {
                    respond(
                        stream,
                        "429 Too Many Requests",
                        json!({"code": "token-capacity", "detail": "quota 1"}),
                    );
                }
            } else {
                respond(stream, "200 OK", json!({"result": {"ok": true}}));
            }
        });

        let client = Arc::new(cached_test_client(&address));
        let n = 8;
        let barrier = Arc::new(Barrier::new(n));
        let operation_id = management_operation_id();
        let (tx, rx) = mpsc::channel();
        for _ in 0..n {
            let client = Arc::clone(&client);
            let barrier = Arc::clone(&barrier);
            let operation_id = operation_id.clone();
            let tx = tx.clone();
            thread::spawn(move || {
                barrier.wait();
                let _ = tx.send(client.get_management_operation(&operation_id));
            });
        }
        drop(tx);
        for _ in 0..n {
            rx.recv_timeout(Duration::from_secs(8))
                .expect("quota waiter timed out")
                .unwrap();
        }
        stop.store(true, Ordering::SeqCst);
        server.join().unwrap();
        assert_eq!(token_hits.load(Ordering::SeqCst), 1);
    }
}
