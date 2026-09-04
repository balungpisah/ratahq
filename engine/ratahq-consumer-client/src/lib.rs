#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

use std::{
    fmt,
    fs::OpenOptions,
    io::{Read, Write},
    path::Path,
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use ed25519_dalek::{Signer, SigningKey};
use ratahq_service::client_auth::{
    CLIENT_ASSERTION_TYPE, validate_consumer_identifier, validate_idempotency_key,
};
use reqwest::{
    StatusCode,
    blocking::{Client, Response},
    redirect::Policy,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use url::Url;

const MAX_RESPONSE_BYTES: u64 = 4 * 1024 * 1024;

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
    #[error("invalid application id")]
    InvalidApplicationId,
    #[error("invalid idempotency key")]
    InvalidIdempotencyKey,
    #[error("credential file already exists")]
    AlreadyExists,
    #[error("credential I/O failed: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid RataHQ origin")]
    InvalidOrigin,
    #[error("system clock is before the Unix epoch")]
    Clock,
    #[error("cryptographic random generation failed")]
    Random,
    #[error("HTTP transport failed")]
    Transport,
    #[error("RATAHQ_EDGE_ROOT is not a readable PEM certificate")]
    InvalidEdgeRoot,
    #[error("RataHQ returned HTTP {status}{code}{detail}", code = format_optional(" code=", .code.as_deref()), detail = format_optional(" detail=", .detail.as_deref()))]
    Http {
        status: StatusCode,
        code: Option<String>,
        detail: Option<String>,
    },
    #[error("RataHQ response was not valid JSON")]
    ResponseJson,
    #[error("RataHQ response exceeded the client limit")]
    ResponseTooLarge,
}

fn format_optional(prefix: &str, value: Option<&str>) -> String {
    value.map_or_else(String::new, |v| format!("{prefix}{v}"))
}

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
        let bytes = std::fs::read(path)?;
        let value: Self = serde_json::from_slice(&bytes).map_err(|_| Error::InvalidCredential)?;
        value.signing_key()?;
        Ok(value)
    }

    pub fn save_new(&self, path: impl AsRef<Path>) -> Result<(), Error> {
        self.signing_key()?;
        let path = path.as_ref();
        if path.exists() {
            return Err(Error::AlreadyExists);
        }
        let parent = path
            .parent()
            .filter(|value| !value.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let name = path
            .file_name()
            .ok_or(Error::InvalidCredential)?
            .to_string_lossy();
        let temporary = parent.join(format!(".{name}.{}.tmp", random_id()?));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        let data = serde_json::to_vec_pretty(self).map_err(|_| Error::InvalidCredential)?;
        if let Err(error) = file
            .write_all(&data)
            .and_then(|_| file.write_all(b"\n"))
            .and_then(|_| file.sync_all())
        {
            let _ = std::fs::remove_file(&temporary);
            return Err(Error::Io(error));
        }
        drop(file);
        if let Err(error) = std::fs::hard_link(&temporary, path) {
            let _ = std::fs::remove_file(&temporary);
            return if error.kind() == std::io::ErrorKind::AlreadyExists {
                Err(Error::AlreadyExists)
            } else {
                Err(Error::Io(error))
            };
        }
        std::fs::remove_file(&temporary)?;
        Ok(())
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
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| Error::Clock)
        .map(|d| d.as_secs())
}

pub struct ConsumerClient {
    origin: Url,
    token_audience: String,
    http: Client,
    credential: Credential,
    token_cache: Mutex<Option<CachedToken>>,
}

/// A bearer token held in memory only: never logged, never written to disk,
/// refreshed before it expires.
struct CachedToken {
    access_token: String,
    expires_at: u64,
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
            Some(value) => validate_token_audience(value)?,
            None => token_endpoint.as_str().to_owned(),
        };
        let mut builder = Client::builder().timeout(timeout).redirect(Policy::none());
        // A private edge is signed by its own root. RATAHQ_EDGE_ROOT names that PEM file and
        // replaces the built-in web roots entirely, so the pin is exact rather than additive.
        if let Some(path) = std::env::var_os("RATAHQ_EDGE_ROOT") {
            let pem = std::fs::read(path).map_err(|_| Error::InvalidEdgeRoot)?;
            let root = reqwest::Certificate::from_pem(&pem).map_err(|_| Error::InvalidEdgeRoot)?;
            builder = builder
                .tls_built_in_root_certs(false)
                .add_root_certificate(root);
        }
        let http = builder.build().map_err(|_| Error::Transport)?;
        Ok(Self {
            origin,
            token_audience,
            http,
            credential,
            token_cache: Mutex::new(None),
        })
    }
    pub fn onboard(&self, application_id: &str, idempotency: Option<&str>) -> Result<Value, Error> {
        validate_consumer_identifier(application_id).map_err(|_| Error::InvalidApplicationId)?;
        self.post(
            "api/v1/management/applications",
            &json!({"created_at_unix_seconds":now()?,"application_id":application_id}),
            idempotency,
        )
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
    #[allow(clippy::too_many_arguments)]
    pub fn get_passport_projection(
        &self,
        subject: &str,
        owner_presentation_grant_id: &str,
        purpose: &str,
        recipient: &str,
        period_starts_at_unix_seconds: u64,
        period_ends_at_unix_seconds: u64,
    ) -> Result<Value, Error> {
        validate_subject_identifier(subject)?;
        if owner_presentation_grant_id.is_empty()
            || purpose.is_empty()
            || recipient.is_empty()
            || period_starts_at_unix_seconds > period_ends_at_unix_seconds
        {
            return Err(Error::InvalidProjectionBinding);
        }
        let mut url = self
            .origin
            .join("api/v1/passport/subjects/")
            .map_err(|_| Error::InvalidOrigin)?;
        url.path_segments_mut()
            .map_err(|_| Error::InvalidOrigin)?
            .pop_if_empty()
            .push(subject)
            .push("projection");
        url.query_pairs_mut()
            .append_pair("owner_presentation_grant_id", owner_presentation_grant_id)
            .append_pair("purpose", purpose)
            .append_pair("recipient", recipient)
            .append_pair(
                "period_starts_at_unix_seconds",
                &period_starts_at_unix_seconds.to_string(),
            )
            .append_pair(
                "period_ends_at_unix_seconds",
                &period_ends_at_unix_seconds.to_string(),
            );
        self.get_with_retry(&url)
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
    /// GET with exactly one retry: on a 401 the cached token is dropped and
    /// the request is sent once more with a fresh token. Any other outcome,
    /// including a second 401, is returned as-is. The token exchange itself
    /// is never retried.
    fn get_with_retry(&self, url: &Url) -> Result<Value, Error> {
        let token = self.token()?;
        match self.send_get(url, &token) {
            Err(error) if is_unauthorized(&error) => {
                self.clear_token_cache();
                let token = self.token()?;
                self.send_get(url, &token)
            }
            outcome => outcome,
        }
    }
    fn send_get(&self, url: &Url, token: &str) -> Result<Value, Error> {
        parse(
            self.http
                .get(url.clone())
                .bearer_auth(token)
                .send()
                .map_err(|_| Error::Transport)?,
        )
    }
    fn token(&self) -> Result<String, Error> {
        let current = now()?;
        if let Some(cached) = self
            .token_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .as_ref()
            .filter(|cached| current + TOKEN_REFRESH_SKEW_SECONDS < cached.expires_at)
        {
            return Ok(cached.access_token.clone());
        }
        let url = self
            .origin
            .join("api/v1/token")
            .map_err(|_| Error::InvalidOrigin)?;
        let assertion = self
            .credential
            .signed_assertion(&self.token_audience, current)?;
        let response = self
            .http
            .post(url)
            .json(&json!({
                "client_id": self.credential.client_id,
                "client_assertion_type": CLIENT_ASSERTION_TYPE,
                "client_assertion": assertion
            }))
            .send()
            .map_err(|_| Error::Transport)?;
        let value = parse(response)?;
        let token: TokenResponse =
            serde_json::from_value(value).map_err(|_| Error::ResponseJson)?;
        if token.token_type != "Bearer"
            || token.access_token.is_empty()
            || token.access_token.len() > 256
            || token.scope.is_empty()
            || token.scope.len() > 32
            || token.expires_at <= current
        {
            return Err(Error::ResponseJson);
        }
        let access_token = token.access_token.clone();
        *self
            .token_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = Some(CachedToken {
            access_token: token.access_token,
            expires_at: token.expires_at,
        });
        Ok(access_token)
    }
    fn clear_token_cache(&self) {
        *self
            .token_cache
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
    }
    fn post(&self, path: &str, body: &Value, supplied: Option<&str>) -> Result<Value, Error> {
        self.post_with_expected_epoch(path, body, supplied, None, None)
    }
    fn post_with_expected_epoch(
        &self,
        path: &str,
        body: &Value,
        supplied: Option<&str>,
        expected_epoch: Option<u64>,
        owner_presentation_grant_id: Option<&str>,
    ) -> Result<Value, Error> {
        let key = match supplied {
            Some(v) => {
                validate_idempotency_key(v).map_err(|_| Error::InvalidIdempotencyKey)?;
                v.to_owned()
            }
            None => random_id()?,
        };
        let url = self.origin.join(path).map_err(|_| Error::InvalidOrigin)?;
        let token = self.token()?;
        match self.send_post(
            &url,
            body,
            &key,
            expected_epoch,
            owner_presentation_grant_id,
            &token,
        ) {
            Err(error) if is_unauthorized(&error) => {
                self.clear_token_cache();
                let token = self.token()?;
                self.send_post(
                    &url,
                    body,
                    &key,
                    expected_epoch,
                    owner_presentation_grant_id,
                    &token,
                )
            }
            outcome => outcome,
        }
    }
    fn send_post(
        &self,
        url: &Url,
        body: &Value,
        key: &str,
        expected_epoch: Option<u64>,
        owner_presentation_grant_id: Option<&str>,
        token: &str,
    ) -> Result<Value, Error> {
        let mut request = self
            .http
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
}

fn validate_claim_identifier(value: &str) -> Result<(), Error> {
    validate_contribution_reference(value, 128)
}

fn validate_subject_identifier(value: &str) -> Result<(), Error> {
    validate_contribution_reference(value, 512)
}

/// Claim and subject references are opaque contribution vocabulary, not workload identifiers.
/// Mirror the service boundary: bounded, non-empty UTF-8 without control characters. In
/// particular, Raya URI references are valid and `Url::path_segments_mut().push` safely encodes
/// the embedded slashes as one HTTP path segment.
fn validate_contribution_reference(value: &str, max_bytes: usize) -> Result<(), Error> {
    if value.is_empty() || value.len() > max_bytes || value.chars().any(char::is_control) {
        return Err(Error::InvalidContributionIdentifier);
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

pub fn validate_origin(input: &str) -> Result<Url, Error> {
    let mut url = Url::parse(input).map_err(|_| Error::InvalidOrigin)?;
    if url.username() != ""
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/"
    {
        return Err(Error::InvalidOrigin);
    }
    let host = url.host_str().ok_or(Error::InvalidOrigin)?;
    let loopback = host == "localhost"
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback());
    if url.scheme() != "https" && !(url.scheme() == "http" && loopback) {
        return Err(Error::InvalidOrigin);
    }
    url.set_path("/");
    Ok(url)
}

fn validate_token_audience(input: &str) -> Result<String, Error> {
    let url = Url::parse(input).map_err(|_| Error::InvalidOrigin)?;
    if url.scheme() != "https"
        || url.username() != ""
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/api/v1/token"
    {
        return Err(Error::InvalidOrigin);
    }
    Ok(url.into())
}

fn parse(response: Response) -> Result<Value, Error> {
    let status = response.status();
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
    let public = |name| {
        problem
            .get(name)
            .and_then(Value::as_str)
            .map(|s| s.chars().take(512).collect())
    };
    Err(Error::Http {
        status,
        code: public("code"),
        detail: public("detail"),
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
    use std::net::{TcpListener, TcpStream};
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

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
        for claim_id in ["", "line\nbreak"] {
            assert!(matches!(
                client.get_dispute_state(claim_id),
                Err(Error::InvalidContributionIdentifier)
            ));
        }
        assert!(matches!(
            client.get_dispute_state(&"x".repeat(129)),
            Err(Error::InvalidContributionIdentifier)
        ));
        assert!(matches!(
            client.get_passport_projection(
                &"x".repeat(513),
                "owner-grant-client-001",
                "living_record",
                "raya://room/one",
                1,
                2,
            ),
            Err(Error::InvalidContributionIdentifier)
        ));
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
            assert_eq!(submit_body, json!({"raya_act":"mandate_accounted"}));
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
                &json!({"raya_act":"mandate_accounted"}),
                7,
                "owner-grant-client-001",
                Some("abcdefghijklmnopqrstuvwxyz123456"),
            )
            .unwrap();
        assert_eq!(result["result"]["operation_id"], "test-operation");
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
                    &json!({"raya_act": "cached"}),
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
                    &json!({"raya_act": "skew"}),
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
                &json!({"raya_act": "retry"}),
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
            &json!({"raya_act": "denied"}),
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
        const CLAIM_ID: &str = "raya://orang/agusrahmat/amanah/event/3";
        const SUBJECT: &str = "raya://orang/agusrahmat";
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
                    "GET /api/v1/contribution/claims/raya:%2F%2Forang%2Fagusrahmat%2Famanah%2Fevent%2F3/dispute-state HTTP/1.1"
                ));
            respond(dispute_stream, "200 OK", json!({"claim_id": CLAIM_ID}));

            let (projection_stream, _) = listener.accept().unwrap();
            let headers = read_head(&projection_stream);
            assert!(headers.starts_with(
                "GET /api/v1/passport/subjects/raya:%2F%2Forang%2Fagusrahmat/projection?"
            ));
            assert!(headers.contains("owner_presentation_grant_id=memegang+amanah+bendahara"));
            assert!(headers.contains("purpose=living_record"));
            assert!(headers.contains("recipient=kegiatan-process"));
            assert!(headers.contains("period_starts_at_unix_seconds=1"));
            assert!(headers.contains("period_ends_at_unix_seconds=2"));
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
        assert_eq!(
            client
                .get_passport_projection(
                    SUBJECT,
                    "memegang amanah bendahara",
                    "living_record",
                    "kegiatan-process",
                    1,
                    2,
                )
                .unwrap()["subject"],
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
    fn management_operation_read_sends_bearer_and_passes_json_through() {
        let operation_id = "c".repeat(64);
        let expected_path = format!("GET /api/v1/management/operations/{operation_id} HTTP/1.1");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (headers, _) = read_request(&token_stream);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            respond(token_stream, "200 OK", token_body("rt1_mgmt_token", 600));

            let (read_stream, _) = listener.accept().unwrap();
            let headers = read_head(&read_stream);
            assert!(headers.starts_with(&expected_path), "{headers}");
            assert!(
                headers
                    .to_ascii_lowercase()
                    .contains("authorization: bearer rt1_mgmt_token\r\n")
            );
            respond(
                read_stream,
                "200 OK",
                json!({"result": {"operation_id": "mgmt-operation"}}),
            );
        });

        let client = cached_test_client(&address);
        assert!(matches!(
            client.get_management_operation("not-an-operation"),
            Err(Error::InvalidOperationId)
        ));
        let result = client.get_management_operation(&operation_id).unwrap();
        assert_eq!(result["result"]["operation_id"], "mgmt-operation");
        server.join().unwrap();
    }
}
