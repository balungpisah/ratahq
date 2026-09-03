#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

use std::{
    fmt,
    fs::OpenOptions,
    io::{Read, Write},
    path::Path,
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

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid consumer credential")]
    InvalidCredential,
    #[error("invalid operation id: expected 64 lowercase hexadecimal characters")]
    InvalidOperationId,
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
    pub fn submit(&self, body: &Value, idempotency: Option<&str>) -> Result<Value, Error> {
        self.post("api/v1/trust/operations", body, idempotency)
    }
    pub fn get(&self, operation_id: &str) -> Result<Value, Error> {
        if operation_id.len() != 64
            || !operation_id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(Error::InvalidOperationId);
        }
        let token = self.token()?;
        let url = self
            .origin
            .join(&format!("api/v1/trust/operations/{operation_id}"))
            .map_err(|_| Error::InvalidOrigin)?;
        parse(
            self.http
                .get(url)
                .bearer_auth(token)
                .send()
                .map_err(|_| Error::Transport)?,
        )
    }
    fn token(&self) -> Result<String, Error> {
        let url = self
            .origin
            .join("api/v1/token")
            .map_err(|_| Error::InvalidOrigin)?;
        let assertion = self
            .credential
            .signed_assertion(&self.token_audience, now()?)?;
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
            || token.expires_at <= now()?
        {
            return Err(Error::ResponseJson);
        }
        Ok(token.access_token)
    }
    fn post(&self, path: &str, body: &Value, supplied: Option<&str>) -> Result<Value, Error> {
        let key = match supplied {
            Some(v) => {
                validate_idempotency_key(v).map_err(|_| Error::InvalidIdempotencyKey)?;
                v.to_owned()
            }
            None => random_id()?,
        };
        let token = self.token()?;
        let url = self.origin.join(path).map_err(|_| Error::InvalidOrigin)?;
        parse(
            self.http
                .post(url)
                .bearer_auth(token)
                .header("Idempotency-Key", key)
                .json(body)
                .send()
                .map_err(|_| Error::Transport)?,
        )
    }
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
            "https://example.test/api/v1/trust/operations",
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
            client.get("not-an-operation"),
            Err(Error::InvalidOperationId)
        ));
        assert!(matches!(
            client.get(&"A".repeat(64)),
            Err(Error::InvalidOperationId)
        ));
        assert!(matches!(
            client.onboard("", None),
            Err(Error::InvalidApplicationId)
        ));
        assert!(matches!(
            client.submit(&json!({}), Some("has whitespace")),
            Err(Error::InvalidIdempotencyKey)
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
            assert!(submit_headers.starts_with("POST /api/v1/trust/operations HTTP/1.1"));
            let normalized = submit_headers.to_ascii_lowercase();
            assert!(normalized.contains("authorization: bearer rt1_test_token\r\n"));
            assert!(normalized.contains("idempotency-key: abcdefghijklmnopqrstuvwxyz123456\r\n"));
            assert_eq!(submit_body, json!({"snapshot":"real-body"}));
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
            .submit(
                &json!({"snapshot":"real-body"}),
                Some("abcdefghijklmnopqrstuvwxyz123456"),
            )
            .unwrap();
        assert_eq!(result["result"]["operation_id"], "test-operation");
        server.join().unwrap();
    }
}
