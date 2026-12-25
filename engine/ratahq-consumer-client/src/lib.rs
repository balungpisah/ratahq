#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

/// The platform handle of an application: the handle the platform names as the actor of
/// evidence it states as itself. A pure derivation — the contract crate's, shared with the
/// service — so it needs no request; `ConsumerClient::get_platform_handle` asks the service.
pub use ratahq_contract::platform_handle;
pub use ratahq_contract::problem;
pub use ratahq_contract::{
    CLIENT_ASSERTION_TYPE, HistoryFilter, MAX_CONSUMER_IDENTIFIER_BYTES, MAX_IDEMPOTENCY_KEY_BYTES,
    MIN_IDEMPOTENCY_KEY_BYTES,
};
use reqwest::StatusCode;

mod assertion;
mod credential;
mod endpoints;
mod evidence;
mod identity;
mod management;
mod onboarding;
mod transport;
mod validate;
mod workload;

pub use credential::{
    Credential, MAX_LOCAL_FILE_BYTES, PublicCredential, read_bounded, refuse_shared_file,
};
pub use evidence::{
    SignedEvidence, canonical_evidence_record_content, canonical_evidence_transition_content,
    sign_evidence_content,
};
pub use onboarding::PreparedOnboarding;
pub use transport::{
    AssertionBearer, AssertionGrant, BoundedBodyError, ConsumerClient, build_http_client,
    load_edge_roots, read_response_bounded,
};
pub use validate::{
    PassportQuery, normalize_consumer_history_query, validate_consumer_identifier,
    validate_idempotency_key, validate_membership_account_ref, validate_membership_handle,
    validate_origin, validate_supplied_assertion, validate_token_audience_for,
};

#[cfg(test)]
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
#[cfg(test)]
use serde_json::{Value, json};
#[cfg(test)]
use std::sync::Mutex;
#[cfg(test)]
use std::{
    fs::OpenOptions,
    io::{Read, Write},
    time::Duration,
};
#[cfg(test)]
use transport::{MAX_RESPONSE_BYTES, TOKEN_REFRESH_SKEW_SECONDS, now, test_clock};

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
    #[error("invalid membership account reference")]
    InvalidMembershipAccountRef,
    #[error("invalid membership handle: expected 32 lowercase hexadecimal characters")]
    InvalidMembershipHandle,
    #[error("invalid passport page limit: expected a value from 1 through 200")]
    InvalidPassportLimit,
    #[error("invalid passport source applications: expected up to 8 canonical application ids")]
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
    #[error("invalid identity adjudication coordinate (subject, case, proposal kind or decision)")]
    InvalidIdentityCoordinate,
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
        retry_after: Option<u64>,
    },
    #[error("RataHQ response was not valid JSON")]
    ResponseJson,
    #[error("RataHQ response exceeded the client limit")]
    ResponseTooLarge,
    #[error("local file exceeded the client limit of {limit} bytes")]
    LocalFileTooLarge { limit: u64 },
    /// The evidence submission does not follow the contract. The message names a member path,
    /// never a value.
    #[error("invalid evidence submission: {0}")]
    InvalidEvidence(String),
}

fn format_optional(prefix: &str, value: Option<&str>) -> String {
    value.map_or_else(String::new, |v| format!("{prefix}{v}"))
}

/// A fresh idempotency key (also used for assertion `jti`s and temporary file names): 16 bytes
/// from the operating-system CSPRNG as 32 lowercase hex characters, so every one of its 128 bits
/// is random. Inside the contract's 22..=128 URL-safe grammar.
pub fn generate_idempotency_key() -> Result<String, Error> {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Every generated key is 32 lowercase hex characters inside the contract grammar, and
    /// across draws each of its 128 bit positions takes both values: no bit is fixed, as the
    /// version and variant nibbles of a UUID v4 would be.
    #[test]
    fn generated_idempotency_keys_carry_128_random_bits() {
        let mut ones = [0_u32; 128];
        const DRAWS: u32 = 512;
        for _ in 0..DRAWS {
            let key = generate_idempotency_key().unwrap();
            assert_eq!(key.len(), 32, "{key}");
            assert!(
                key.bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)),
                "{key}"
            );
            assert!(ratahq_contract::valid_idempotency_key(&key), "{key}");
            let value = u128::from_str_radix(&key, 16).unwrap();
            for (bit, count) in ones.iter_mut().enumerate() {
                *count += u32::from((value >> bit) & 1 == 1);
            }
        }
        // P(a fair bit is constant over 512 draws) = 2^-511 per bit.
        for (bit, count) in ones.iter().enumerate() {
            assert!(
                (1..DRAWS).contains(count),
                "bit {bit} was {count} of {DRAWS} draws"
            );
        }
    }
    use std::io::ErrorKind;
    use std::net::{TcpListener, TcpStream};
    use std::sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    };
    use std::thread;
    use std::time::Instant;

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
                let body = if content_length == 0 {
                    Value::Null
                } else {
                    serde_json::from_slice(&bytes[header_end + 4..header_end + 4 + content_length])
                        .unwrap()
                };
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

    /// Set in the child process [`run_isolated_child`] spawns.
    const ISOLATED_CHILD: &str = "RATAHQ_CONSUMER_CLIENT_ISOLATED_CHILD";

    /// Re-run the calling test, by its own `test` name, in a child process with `env` applied, so
    /// process-global variables (proxy, edge root) never leak into sibling tests. In the child the
    /// same test function sees [`in_isolated_child`] and runs its child half instead. Returns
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

    fn in_isolated_child() -> bool {
        std::env::var_os(ISOLATED_CHILD).is_some()
    }

    /// Finding 1: reqwest honors HTTP_PROXY/ALL_PROXY unless told not to. The token POST
    /// (signed assertion) and every bearer request must go to the configured origin only.
    #[test]
    fn environment_proxy_never_receives_the_assertion_or_bearer() {
        if in_isolated_child() {
            return child_request_ignores_environment_proxy();
        }
        let proxy = TcpListener::bind("127.0.0.1:0").unwrap();
        proxy.set_nonblocking(true).unwrap();
        let proxy_url = format!("http://{}", proxy.local_addr().unwrap());
        run_isolated_child(
            "tests::environment_proxy_never_receives_the_assertion_or_bearer",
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

    /// The child half of `environment_proxy_never_receives_the_assertion_or_bearer`, run with
    /// every proxy variable pointing at the parent's listener.
    fn child_request_ignores_environment_proxy() {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(child_request_ignores_environment_proxy_async());
    }

    async fn child_request_ignores_environment_proxy_async() {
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
        let outcome = client
            .get_management_operation(&management_operation_id())
            .await;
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
    #[tokio::test(flavor = "current_thread")]
    async fn token_endpoint_redirect_is_not_followed() {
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
        let outcome = client
            .get_management_operation(&management_operation_id())
            .await;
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

    /// Finding 7: a missing prepared-onboarding file is reported as such, not as credential
    /// I/O.
    #[test]
    fn prepared_onboarding_io_is_not_reported_as_credential_io() {
        let missing = std::env::temp_dir()
            .join(format!(
                "ratahq-missing-{}",
                generate_idempotency_key().unwrap()
            ))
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
        if in_isolated_child() {
            return child_edge_root_outcome();
        }
        let directory = std::env::temp_dir().join(format!(
            "ratahq-edge-root-{}",
            generate_idempotency_key().unwrap()
        ));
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
                "tests::edge_root_requires_at_least_one_pem_certificate",
                &[
                    ("RATAHQ_EDGE_ROOT", path.to_string_lossy().into_owned()),
                    ("RATAHQ_TEST_EDGE_ROOT_EXPECT", expect.to_owned()),
                ],
            );
        }
        run_isolated_child(
            "tests::edge_root_requires_at_least_one_pem_certificate",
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
            "tests::edge_root_requires_at_least_one_pem_certificate",
            &[
                ("RATAHQ_EDGE_ROOT", "/dev/zero".to_owned()),
                ("RATAHQ_TEST_EDGE_ROOT_EXPECT", "invalid".to_owned()),
            ],
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    /// The child half of `edge_root_requires_at_least_one_pem_certificate`: construction
    /// under the `RATAHQ_EDGE_ROOT` the parent set, against `RATAHQ_TEST_EDGE_ROOT_EXPECT`.
    fn child_edge_root_outcome() {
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
        let path = std::env::temp_dir().join(format!(
            "ratahq-oversized-{}.json",
            generate_idempotency_key().unwrap()
        ));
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
    #[tokio::test(flavor = "current_thread")]
    async fn problem_code_and_detail_are_stripped_of_control_characters() {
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
            .await
            .unwrap_err();
        server.join().unwrap();
        let Error::Http { code, detail, .. } = &error else {
            panic!("expected a problem, got {error:?}");
        };
        assert_eq!(code.as_deref(), Some("bad[2Jcode"));
        assert_eq!(detail.as_deref(), Some("firsterror: forged line[31mredend"));
        assert!(!error.to_string().chars().any(char::is_control), "{error}");
    }

    #[tokio::test(flavor = "current_thread")]
    async fn upstream_retry_after_is_preserved_as_typed_metadata() {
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
            .await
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

    #[tokio::test(flavor = "current_thread")]
    async fn local_input_refusals_name_the_input_not_the_credential() {
        let client = ConsumerClient::new(
            "https://example.test",
            None,
            Credential::generate("client-one", "key-one").unwrap(),
            Duration::from_secs(1),
        )
        .unwrap();
        assert!(matches!(
            client.get_management_operation("not-an-operation").await,
            Err(Error::InvalidOperationId)
        ));
        assert!(matches!(
            client.get_management_operation(&"A".repeat(64)).await,
            Err(Error::InvalidOperationId)
        ));
        assert!(matches!(
            client
                .get_client_lifecycle_operation("not-an-operation")
                .await,
            Err(Error::InvalidOperationId)
        ));
        assert!(matches!(
            client
                .manage_client_lifecycle("-bad", &json!({}), None)
                .await,
            Err(Error::InvalidClientId)
        ));
        assert!(matches!(
            client.onboard("", None).await,
            Err(Error::InvalidApplicationId)
        ));
        assert!(matches!(
            client.enrol_member("bad/account", None).await,
            Err(Error::InvalidMembershipAccountRef)
        ));
        assert!(matches!(
            client.get_membership(&"A".repeat(32)).await,
            Err(Error::InvalidMembershipHandle)
        ));
        assert!(matches!(
            client
                .submit_typed_claim(
                    &json!({}),
                    1,
                    "owner-grant-client-001",
                    Some("has whitespace"),
                )
                .await,
            Err(Error::InvalidIdempotencyKey)
        ));
        assert!(matches!(
            client
                .submit_typed_claim(&json!({}), 0, "owner-grant-client-001", None)
                .await,
            Err(Error::InvalidExpectedParticipationEpoch)
        ));
        // "." and ".." would be dropped by `path_segments_mut().push`, so claim ".." would
        // request /api/v1/contribution/claims/dispute-state.
        for claim_id in ["", "line\nbreak", ".", ".."] {
            assert!(matches!(
                client.get_dispute_state(claim_id).await,
                Err(Error::InvalidContributionIdentifier)
            ));
        }
        for subject in [".", ".."] {
            assert!(matches!(
                client
                    .get_passport_projection(&PassportQuery {
                        subject,
                        owner_presentation_grant_id: "owner-grant-client-001",
                        purpose: "living_record",
                        recipient: "community-room-one",
                        period_starts_at_unix_seconds: 1,
                        period_ends_at_unix_seconds: 2,
                        after_claim_id: None,
                        limit: None,
                        sources: &[],
                    })
                    .await,
                Err(Error::InvalidContributionIdentifier)
            ));
        }
        assert!(matches!(
            client.get_dispute_state(&"x".repeat(129)).await,
            Err(Error::InvalidContributionIdentifier)
        ));
        assert!(matches!(
            client
                .get_passport_projection(&PassportQuery {
                    subject: &"x".repeat(513),
                    owner_presentation_grant_id: "owner-grant-client-001",
                    purpose: "living_record",
                    recipient: "community-room-one",
                    period_starts_at_unix_seconds: 1,
                    period_ends_at_unix_seconds: 2,
                    after_claim_id: None,
                    limit: None,
                    sources: &[],
                })
                .await,
            Err(Error::InvalidContributionIdentifier)
        ));
        for limit in [0, 201] {
            assert!(matches!(
                client
                    .get_passport_projection(&PassportQuery {
                        subject: "member-one",
                        owner_presentation_grant_id: "owner-grant-client-001",
                        purpose: "living_record",
                        recipient: "community-room-one",
                        period_starts_at_unix_seconds: 1,
                        period_ends_at_unix_seconds: 2,
                        after_claim_id: None,
                        limit: Some(limit),
                        sources: &[],
                    })
                    .await,
                Err(Error::InvalidPassportLimit)
            ));
        }
        assert!(matches!(
            client
                .get_passport_projection(&PassportQuery {
                    subject: "member-one",
                    owner_presentation_grant_id: "owner-grant-client-001",
                    purpose: "living_record",
                    recipient: "community-room-one",
                    period_starts_at_unix_seconds: 1,
                    period_ends_at_unix_seconds: 2,
                    after_claim_id: Some("line\nbreak"),
                    limit: Some(50),
                    sources: &[],
                })
                .await,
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
        let cursor_at_bound = "c".repeat(768);
        let cursor_over_bound = "c".repeat(769);
        let with_cursor = |after_claim_id| PassportQuery {
            subject: "member-one",
            owner_presentation_grant_id: "owner-grant-client-001",
            purpose: "living_record",
            recipient: "community-room-one",
            period_starts_at_unix_seconds: 1,
            period_ends_at_unix_seconds: 2,
            after_claim_id: Some(after_claim_id),
            limit: Some(200),
            sources: &[],
        };
        with_cursor(&cursor_at_bound).validate().unwrap();
        assert!(matches!(
            with_cursor(&cursor_over_bound).validate(),
            Err(Error::InvalidContributionIdentifier)
        ));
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
                client.get_passport_projection(&query).await,
                Err(Error::InvalidProjectionBinding)
            ));
        }
        assert!(matches!(
            client.get_operator_history("limit=0").await,
            Err(Error::InvalidHistoryQuery)
        ));
        assert!(matches!(
            client.get_operator_history("query=ok&query=again").await,
            Err(Error::InvalidHistoryQuery)
        ));
        for reversed in ["from=2&to=1", "to=1&from=2"] {
            assert!(matches!(
                client.get_operator_history(reversed).await,
                Err(Error::InvalidHistoryQuery)
            ));
        }
        assert!(matches!(
            client.get_operator_history("cursor=a%2Fb").await,
            Err(Error::InvalidHistoryCursor)
        ));
        for malformed in ["cursor=", "cursor=%0A"] {
            assert!(matches!(
                client.get_operator_history(malformed).await,
                Err(Error::InvalidHistoryQuery)
            ));
        }
        assert!(matches!(
            client.get_operator_history_detail(".").await,
            Err(Error::InvalidHistoryCursor)
        ));
        let malformed_history = HistoryFilter {
            limit: Some(201),
            ..HistoryFilter::default()
        };
        let bearer = AssertionBearer::new("https://example.test", Duration::from_secs(1)).unwrap();
        assert!(matches!(
            bearer
                .get_consumer_history("client-one", "header.payload.signature", &malformed_history,)
                .await,
            Err(Error::InvalidHistoryQuery)
        ));
        assert!(matches!(
            bearer
                .get_consumer_history_detail(
                    "client-one",
                    "header.payload.signature",
                    "line\nbreak",
                )
                .await,
            Err(Error::InvalidHistoryCursor)
        ));
        assert!(matches!(
            bearer
                .issue_status_challenge(&json!({"application_id": "bad id", "key_id": "key-one"}))
                .await,
            Err(Error::InvalidRegistrationStatusRequest)
        ));
        assert!(matches!(
            bearer
                .check_registration_status(
                    &json!({"challenge_id": "challenge-one", "proof": "short"})
                )
                .await,
            Err(Error::InvalidRegistrationStatusRequest)
        ));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn public_status_methods_never_exchange_a_workload_token() {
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
            .await
            .unwrap();
        assert_eq!(challenge["challenge_id"], "ch_test");
        let status = bearer
            .check_registration_status(&json!({
                "challenge_id": "ch_test",
                "proof": "header.claims.signature",
            }))
            .await
            .unwrap();
        assert_eq!(status["status"], "pending");
        stop.store(true, Ordering::SeqCst);
        server.join().unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn real_http_journey_exchanges_assertion_and_submits_with_bearer_and_idempotency() {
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
            .await
            .unwrap();
        assert_eq!(result["result"]["operation_id"], "test-operation");
        server.join().unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn membership_client_uses_the_workload_routes_and_header_idempotency() {
        const HANDLE: &str = "00112233445566778899aabbccddeeff";
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (token_headers, token_body) = read_request(&token_stream);
            assert!(token_headers.starts_with("POST /api/v1/token HTTP/1.1"));
            assert_eq!(token_body["client_id"], "client-membership");
            respond(
                token_stream,
                "200 OK",
                json!({
                    "access_token":"rt1_membership_token",
                    "token_type":"Bearer",
                    "expires_at":now().unwrap() + 600,
                    "scope":["trust-submit"]
                }),
            );

            let (enrol_stream, _) = listener.accept().unwrap();
            let (enrol_headers, enrol_body) = read_request(&enrol_stream);
            assert!(enrol_headers.starts_with("POST /api/v1/memberships HTTP/1.1"));
            let normalized = enrol_headers.to_ascii_lowercase();
            assert!(normalized.contains("authorization: bearer rt1_membership_token\r\n"));
            assert!(normalized.contains("idempotency-key: membership_key_0000000001\r\n"));
            assert_eq!(enrol_body, json!({"account_ref":"member-042"}));
            respond(
                enrol_stream,
                "200 OK",
                json!({
                    "result": {
                        "membership_handle": HANDLE,
                        "state": "unclaimed",
                        "created": true
                    }
                }),
            );

            let (read_stream, _) = listener.accept().unwrap();
            let (read_headers, read_body) = read_request(&read_stream);
            assert!(
                read_headers.starts_with(&format!("GET /api/v1/memberships/{HANDLE} HTTP/1.1"))
            );
            let normalized = read_headers.to_ascii_lowercase();
            assert!(normalized.contains("authorization: bearer rt1_membership_token\r\n"));
            assert!(!normalized.contains("idempotency-key:"));
            assert_eq!(read_body, json!(null));
            respond(
                read_stream,
                "200 OK",
                json!({
                    "result": {
                        "membership_handle": HANDLE,
                        "state": "unclaimed",
                        "lifecycle": "active"
                    }
                }),
            );
        });

        let client = ConsumerClient::new(
            &format!("http://{address}"),
            None,
            Credential::generate("client-membership", "key-membership").unwrap(),
            Duration::from_secs(5),
        )
        .unwrap();
        let enrolled = client
            .enrol_member("member-042", Some("membership_key_0000000001"))
            .await
            .unwrap();
        assert_eq!(enrolled["result"]["membership_handle"], HANDLE);
        assert_eq!(enrolled["result"]["state"], "unclaimed");
        let member = client.get_membership(HANDLE).await.unwrap();
        assert_eq!(member["result"]["lifecycle"], "active");
        server.join().unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn trust_opinion_helpers_post_reads_without_idempotency() {
        for supplied_assertion in [false, true] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let body = json!({"subject":"00112233445566778899aabbccddeeff", "view":"community"});
            let expected = body.clone();
            let server = std::thread::spawn(move || {
                let (stream, _) = listener.accept().unwrap();
                let (headers, _) = read_request(&stream);
                assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
                respond(stream, "200 OK", token_body("rt_trust_read", 600));
                let (stream, _) = listener.accept().unwrap();
                let (headers, received) = read_request(&stream);
                assert!(headers.starts_with("POST /api/v1/passport/trust-opinion HTTP/1.1"));
                let headers = headers.to_ascii_lowercase();
                assert!(headers.contains("authorization: bearer rt_trust_read\r\n"));
                assert!(!headers.contains("idempotency-key:"));
                assert_eq!(received, expected);
                respond(
                    stream,
                    "200 OK",
                    json!({"result":{"abstentions":["no-platform-attestation"]}}),
                );
            });
            let origin = format!("http://{address}");
            let response = if supplied_assertion {
                AssertionBearer::new(&origin, Duration::from_secs(5))
                    .unwrap()
                    .get_trust_opinion("client-trust", "header.claims.signature", &body)
                    .await
                    .unwrap()
            } else {
                ConsumerClient::new(
                    &origin,
                    None,
                    Credential::generate("client-trust", "key-trust").unwrap(),
                    Duration::from_secs(5),
                )
                .unwrap()
                .get_trust_opinion(&body)
                .await
                .unwrap()
            };
            assert_eq!(
                response["result"]["abstentions"][0],
                "no-platform-attestation"
            );
            assert!(response["result"].get("value").is_none());
            server.join().unwrap();
        }
    }

    #[tokio::test(flavor = "current_thread")]
    async fn contextual_passport_reads_post_without_idempotency() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let reliability_body = json!({"key":{"subject":"00112233445566778899aabbccddeeff"}});
        let moderation_body = json!({"room_id":"room-1"});
        let expected_rel = reliability_body.clone();
        let expected_mod = moderation_body.clone();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let (headers, _) = read_request(&stream);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            respond(stream, "200 OK", token_body("rt_ctx_read", 600));

            let (stream, _) = listener.accept().unwrap();
            let (headers, received) = read_request(&stream);
            assert!(headers.starts_with("POST /api/v1/passport/reliability-derivation HTTP/1.1"));
            let lower = headers.to_ascii_lowercase();
            assert!(lower.contains("authorization: bearer rt_ctx_read\r\n"));
            assert!(!lower.contains("idempotency-key:"));
            assert_eq!(received, expected_rel);
            respond(stream, "200 OK", json!({"result":{"status":"derived"}}));

            let (stream, _) = listener.accept().unwrap();
            let (headers, received) = read_request(&stream);
            assert!(
                headers.starts_with("POST /api/v1/passport/room-moderation-projection HTTP/1.1")
            );
            let lower = headers.to_ascii_lowercase();
            assert!(lower.contains("authorization: bearer rt_ctx_read\r\n"));
            assert!(!lower.contains("idempotency-key:"));
            assert_eq!(received, expected_mod);
            respond(stream, "200 OK", json!({"result":{"status":"projected"}}));
        });
        let client = ConsumerClient::new(
            &format!("http://{address}"),
            None,
            Credential::generate("client-ctx", "key-ctx").unwrap(),
            Duration::from_secs(5),
        )
        .unwrap();
        assert_eq!(
            client
                .derive_passport_reliability(&reliability_body)
                .await
                .unwrap()["result"]["status"],
            "derived"
        );
        assert_eq!(
            client
                .project_passport_room_moderation(&moderation_body)
                .await
                .unwrap()["result"]["status"],
            "projected"
        );
        server.join().unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn issue_membership_invitation_posts_with_idempotency() {
        let handle = "00112233445566778899aabbccddeeff";
        let body = json!({"created_at_unix_seconds": 1_700_000_000_u64});
        for supplied_assertion in [false, true] {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let expected = body.clone();
            let server = std::thread::spawn(move || {
                let (stream, _) = listener.accept().unwrap();
                let (headers, _) = read_request(&stream);
                assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
                respond(stream, "200 OK", token_body("rt_invite", 600));

                let (stream, _) = listener.accept().unwrap();
                let (headers, received) = read_request(&stream);
                assert!(headers.starts_with(&format!(
                    "POST /api/v1/memberships/{handle}/invitations HTTP/1.1"
                )));
                let lower = headers.to_ascii_lowercase();
                assert!(lower.contains("authorization: bearer rt_invite\r\n"));
                assert!(lower.contains("idempotency-key: invitation-key-0000000001\r\n"));
                assert_eq!(received, expected);
                respond(
                    stream,
                    "200 OK",
                    json!({"result":{"membership_handle":handle,"invitation":"inv_secret"}}),
                );
            });
            let origin = format!("http://{address}");
            let response = if supplied_assertion {
                AssertionBearer::new(&origin, Duration::from_secs(5))
                    .unwrap()
                    .issue_membership_invitation(
                        "client-invite",
                        "header.claims.signature",
                        handle,
                        &body,
                        Some("invitation-key-0000000001"),
                    )
                    .await
                    .unwrap()
            } else {
                ConsumerClient::new(
                    &origin,
                    None,
                    Credential::generate("client-invite", "key-invite").unwrap(),
                    Duration::from_secs(5),
                )
                .unwrap()
                .issue_membership_invitation(handle, &body, Some("invitation-key-0000000001"))
                .await
                .unwrap()
            };
            assert_eq!(response["result"]["invitation"], "inv_secret");
            server.join().unwrap();
        }
    }

    #[tokio::test(flavor = "current_thread")]
    async fn recovery_complete_and_provider_route_methods_hit_management_identity_routes() {
        let expected = vec![
            (
                "POST",
                "/api/v1/management/identity/persons/subject-one/recovery/complete",
            ),
            (
                "POST",
                "/api/v1/management/identity/applications/app-one/provider-routes",
            ),
            (
                "GET",
                "/api/v1/management/identity/applications/app-one/provider-routes/route-1",
            ),
            (
                "POST",
                "/api/v1/management/identity/applications/app-one/provider-routes/route-1/keys",
            ),
            (
                "POST",
                "/api/v1/management/identity/applications/app-one/provider-routes/route-1/withdraw",
            ),
        ];
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let routes = expected.clone();
        let server = std::thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (token_headers, _) = read_request(&token_stream);
            assert!(token_headers.starts_with("POST /api/v1/token HTTP/1.1"));
            respond(token_stream, "200 OK", token_body("rt1_mgmt_id", 600));
            fn read_head(mut stream: &TcpStream) -> String {
                let mut bytes = Vec::new();
                let mut buffer = [0_u8; 4096];
                while !bytes.windows(4).any(|part| part == b"\r\n\r\n") {
                    let count = stream.read(&mut buffer).unwrap();
                    assert_ne!(count, 0, "request ended before its headers");
                    bytes.extend_from_slice(&buffer[..count]);
                }
                String::from_utf8_lossy(&bytes).into_owned()
            }
            for (method, path) in routes {
                let (stream, _) = listener.accept().unwrap();
                let head = if method == "GET" {
                    read_head(&stream)
                } else {
                    read_request(&stream).0
                };
                assert!(
                    head.starts_with(&format!("{method} {path} HTTP/1.1")),
                    "expected {method} {path}, got {head}"
                );
                respond(stream, "200 OK", json!({"ok": true}));
            }
        });
        let client = ConsumerClient::new(
            &format!("http://{address}"),
            None,
            Credential::generate("client-mgmt", "key-mgmt").unwrap(),
            Duration::from_secs(5),
        )
        .unwrap();
        let body = json!({"reason": "verified"});
        client
            .complete_identity_recovery("subject-one", &body, Some("key-recovery-complete-0001"))
            .await
            .unwrap();
        client
            .register_provider_route("app-one", &body, Some("key-provider-register-0001"))
            .await
            .unwrap();
        client
            .get_provider_route("app-one", "route-1")
            .await
            .unwrap();
        client
            .rotate_provider_route_keys(
                "app-one",
                "route-1",
                &body,
                Some("key-provider-rotate-00001"),
            )
            .await
            .unwrap();
        client
            .withdraw_provider_route(
                "app-one",
                "route-1",
                &body,
                Some("key-provider-withdraw-001"),
            )
            .await
            .unwrap();
        server.join().unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn identity_adjudication_methods_hit_the_management_identity_routes() {
        let proposal = "a".repeat(64);
        let expected = vec![
            (
                "GET",
                "/api/v1/management/identity/persons/subject-one".to_owned(),
            ),
            (
                "POST",
                "/api/v1/management/identity/persons/subject-one/resolution-cases".to_owned(),
            ),
            (
                "POST",
                "/api/v1/management/identity/persons/subject-one/resolution-cases/case-7a/close"
                    .to_owned(),
            ),
            (
                "POST",
                "/api/v1/management/identity/persons/subject-one/canonicalize".to_owned(),
            ),
            (
                "POST",
                "/api/v1/management/identity/persons/subject-one/compromise".to_owned(),
            ),
            (
                "POST",
                "/api/v1/management/identity/merge-proposals".to_owned(),
            ),
            (
                "GET",
                format!("/api/v1/management/identity/split-proposals/{proposal}"),
            ),
            (
                "POST",
                format!("/api/v1/management/identity/merge-proposals/{proposal}/approve"),
            ),
            (
                "GET",
                "/api/v1/management/identity/persons/subject-one/return".to_owned(),
            ),
            (
                "POST",
                format!("/api/v1/management/identity/return-proposals/{proposal}/approve"),
            ),
            (
                "GET",
                format!("/api/v1/management/identity/returns/{proposal}"),
            ),
            (
                "POST",
                format!("/api/v1/management/identity/returns/{proposal}/notice"),
            ),
            (
                "POST",
                format!("/api/v1/management/identity/returns/{proposal}/notice/recorded"),
            ),
            (
                "POST",
                format!("/api/v1/management/identity/returns/{proposal}/stop"),
            ),
        ];
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let routes = expected.clone();
        let server = std::thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (token_headers, _) = read_request(&token_stream);
            assert!(token_headers.starts_with("POST /api/v1/token HTTP/1.1"));
            respond(token_stream, "200 OK", token_body("rt1_adjudicator", 600));
            // GETs carry no body, which `read_request` would try to parse as JSON.
            fn read_head(mut stream: &TcpStream) -> String {
                let mut bytes = Vec::new();
                let mut buffer = [0_u8; 4096];
                while !bytes.windows(4).any(|part| part == b"\r\n\r\n") {
                    let count = stream.read(&mut buffer).unwrap();
                    assert_ne!(count, 0, "request ended before its headers");
                    bytes.extend_from_slice(&buffer[..count]);
                }
                String::from_utf8_lossy(&bytes).into_owned()
            }
            for (method, path) in routes {
                let (stream, _) = listener.accept().unwrap();
                let headers = if method == "GET" {
                    read_head(&stream)
                } else {
                    read_request(&stream).0
                };
                assert!(
                    headers.starts_with(&format!("{method} {path} HTTP/1.1")),
                    "{headers}"
                );
                let normalized = headers.to_ascii_lowercase();
                assert!(normalized.contains("authorization: bearer rt1_adjudicator\r\n"));
                if method == "POST" {
                    assert!(
                        normalized.contains("idempotency-key: adjudication-key-0000000001\r\n")
                    );
                }
                respond(stream, "200 OK", json!({"result": {"path": path}}));
            }
        });
        let client = ConsumerClient::new(
            &format!("http://{address}"),
            Some("https://public.example.test/api/v1/token"),
            Credential::generate("client-local-adjudicator", "key-local-adjudicator").unwrap(),
            Duration::from_secs(5),
        )
        .unwrap();
        let body = json!({"created_at_unix_seconds": 1, "reason_class": "review"});
        let key = Some("adjudication-key-0000000001");
        client.get_identity_person("subject-one").await.unwrap();
        client
            .open_identity_resolution_case("subject-one", &body, key)
            .await
            .unwrap();
        client
            .close_identity_resolution_case("subject-one", "case-7a", &body, key)
            .await
            .unwrap();
        client
            .canonicalize_identity_person("subject-one", &body, key)
            .await
            .unwrap();
        client
            .compromise_identity_person("subject-one", &body, key)
            .await
            .unwrap();
        client
            .propose_identity_change("merge", &body, key)
            .await
            .unwrap();
        client
            .get_identity_proposal("split", &proposal)
            .await
            .unwrap();
        client
            .decide_identity_proposal("merge", &proposal, "approve", &body, key)
            .await
            .unwrap();
        client
            .get_identity_return_candidate("subject-one")
            .await
            .unwrap();
        client
            .decide_identity_proposal("return", &proposal, "approve", &body, key)
            .await
            .unwrap();
        client.get_identity_return(&proposal).await.unwrap();
        client
            .make_identity_return_notice(&proposal, &body, key)
            .await
            .unwrap();
        client
            .record_identity_return_notice(&proposal, &body, key)
            .await
            .unwrap();
        client
            .stop_identity_return(&proposal, &body, key)
            .await
            .unwrap();
        server.join().unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn identity_adjudication_methods_refuse_malformed_coordinates_before_any_request() {
        // Port 9 (discard) is never contacted: every refusal is local.
        let client = ConsumerClient::new(
            "http://127.0.0.1:9",
            Some("https://public.example.test/api/v1/token"),
            Credential::generate("client-local-adjudicator", "key-local-adjudicator").unwrap(),
            Duration::from_secs(1),
        )
        .unwrap();
        let body = json!({});
        for subject in ["", "a/b", "../persons", "subject one", "x%2Fy"] {
            assert!(matches!(
                client.get_identity_person(subject).await,
                Err(Error::InvalidIdentityCoordinate)
            ));
        }
        assert!(matches!(
            client
                .close_identity_resolution_case("subject-one", "case/7", &body, None)
                .await,
            Err(Error::InvalidIdentityCoordinate)
        ));
        assert!(matches!(
            client
                .propose_identity_change("recovery", &body, None)
                .await,
            Err(Error::InvalidIdentityCoordinate)
        ));
        assert!(matches!(
            client.get_identity_proposal("merge", "not-hex").await,
            Err(Error::InvalidOperationId)
        ));
        assert!(matches!(
            client
                .decide_identity_proposal("merge", &"a".repeat(64), "complete", &body, None)
                .await,
            Err(Error::InvalidIdentityCoordinate)
        ));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn assertion_bearer_verify_exchanges_supplied_assertion_once() {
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
            .await
            .unwrap();
        assert_eq!(grant.scope, vec!["trust-submit".to_owned()]);
        assert!(grant.expires_at > now().unwrap());
        server.join().unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn assertion_bearer_submit_uses_fresh_bearer_without_retry() {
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
        let outcome = bearer
            .submit_typed_claim(
                "client-external",
                "header.claims.signature",
                &json!({"signal_type": "s", "category": "c"}),
                3,
                "owner-grant-external-001",
                Some("abcdefghijklmnopqrstuvwxyz123456"),
            )
            .await;
        assert!(
            matches!(outcome, Err(Error::Http { status, .. }) if status == reqwest::StatusCode::UNAUTHORIZED),
            "{outcome:?}"
        );
        // The call returned, so the count is final: one exchange, one submit, no
        // re-exchange (the same assertion must never be exchanged twice).
        assert_eq!(hits.load(Ordering::SeqCst), 2);
        server.join().unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn assertion_bearer_rejects_malformed_assertion_off_wire() {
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
                    bearer.verify("client-external", bad).await,
                    Err(Error::InvalidCredential)
                ),
                "{bad:?}"
            );
        }
        assert!(matches!(
            bearer
                .verify("not a client id!", "header.claims.signature")
                .await,
            Err(Error::InvalidCredential)
        ));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn assertion_bearer_rejects_bad_token_shape() {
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
            bearer
                .verify("client-external", "header.claims.signature")
                .await,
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

    #[tokio::test(flavor = "current_thread")]
    async fn second_submit_reuses_the_cached_token() {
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
                .await
                .unwrap();
        }
        assert_eq!(token_hits.load(Ordering::SeqCst), 1);
        server.join().unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn token_inside_the_refresh_skew_is_not_reused() {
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
                .await
                .unwrap();
        }
        assert_eq!(token_hits.load(Ordering::SeqCst), 2);
        server.join().unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn unauthorized_clears_the_cache_and_retries_once() {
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
            .await
            .unwrap();
        assert_eq!(result["result"]["recovered"], true);
        assert_eq!(token_hits.load(Ordering::SeqCst), 2);
        server.join().unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn forbidden_does_not_re_exchange_or_retry() {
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
        match client
            .submit_typed_claim(
                &json!({
                    "signal_type": "community:appreciation/v1",
                    "category": "affirmation"
                }),
                1,
                "owner-grant-client-001",
                Some("abcdefghijklmnopqrstuvwxyz123456"),
            )
            .await
        {
            Err(Error::Http { status, code, .. }) => {
                assert_eq!(status, StatusCode::FORBIDDEN);
                assert_eq!(code.as_deref(), Some("access-denied"));
            }
            other => panic!("expected a 403 problem, got {other:?}"),
        }
        assert_eq!(token_hits.load(Ordering::SeqCst), 1);
        server.join().unwrap();
    }

    /// History reads travel as POST bodies but change nothing: they carry no idempotency key,
    /// and the body is exactly the typed filter.
    #[tokio::test(flavor = "current_thread")]
    async fn history_reads_send_the_filter_without_an_idempotency_key() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (headers, _) = read_request(&token_stream);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            respond(token_stream, "200 OK", token_body("rt1_history", 600));
            for (path, body) in [
                (
                    "/api/v1/history",
                    json!({"limit": 5, "kind": "claim-submitted"}),
                ),
                ("/api/v1/history/detail", json!({"event_id": "event-one"})),
            ] {
                let (stream, _) = listener.accept().unwrap();
                let (headers, sent) = read_request(&stream);
                assert!(
                    headers.starts_with(&format!("POST {path} HTTP/1.1")),
                    "{headers}"
                );
                assert!(
                    !headers.to_ascii_lowercase().contains("idempotency-key"),
                    "{headers}"
                );
                assert_eq!(sent, body);
                respond(stream, "200 OK", json!({"events": []}));
            }
        });
        let client = cached_test_client(&address);
        let filter = HistoryFilter {
            limit: Some(5),
            kind: Some("claim-submitted".to_owned()),
            ..HistoryFilter::default()
        };
        client.get_consumer_history(&filter).await.unwrap();
        client
            .get_consumer_history_detail("event-one")
            .await
            .unwrap();
        server.join().unwrap();
    }

    /// The shared contract fixture pins the derivation the client re-exports.
    #[test]
    fn platform_handle_equals_the_published_fixture() {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../api/production-consumer-v1/fixtures/positive/platform-handle-response.json"
        ))
        .unwrap();
        let result = &fixture["result"];
        assert_eq!(
            crate::platform_handle(
                result["tenant_id"].as_str().unwrap(),
                result["application_id"].as_str().unwrap()
            ),
            result["platform_handle"].as_str().unwrap()
        );
    }

    #[tokio::test(flavor = "current_thread")]
    async fn get_platform_handle_reads_the_evidence_surface_with_the_bearer() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (headers, _) = read_request(&token_stream);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            respond(
                token_stream,
                "200 OK",
                token_body("rt1_platform_handle", 600),
            );
            let (stream, _) = listener.accept().unwrap();
            let headers = read_head(&stream);
            assert!(headers.starts_with("GET /api/v1/evidence/platform-handle HTTP/1.1"));
            assert!(
                headers
                    .to_ascii_lowercase()
                    .contains("authorization: bearer rt1_platform_handle\r\n")
            );
            respond(
                stream,
                "200 OK",
                json!({"result": {"platform_handle": "86dbafadf89fac849a392392f5015f83"}}),
            );
        });
        let client = cached_test_client(&address);
        let answer = client.get_platform_handle().await.unwrap();
        assert_eq!(
            answer["result"]["platform_handle"],
            "86dbafadf89fac849a392392f5015f83"
        );
        server.join().unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn get_access_reads_when_the_callers_access_ends() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (headers, _) = read_request(&token_stream);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            respond(token_stream, "200 OK", token_body("rt1_access", 600));
            let (stream, _) = listener.accept().unwrap();
            let headers = read_head(&stream);
            assert!(headers.starts_with("GET /api/v1/access HTTP/1.1"));
            assert!(
                headers
                    .to_ascii_lowercase()
                    .contains("authorization: bearer rt1_access\r\n")
            );
            respond(
                stream,
                "200 OK",
                serde_json::from_str(include_str!(
                    "../../../api/production-consumer-v1/fixtures/positive/access-response-due.json"
                ))
                .unwrap(),
            );
        });
        let client = cached_test_client(&address);
        let answer = client.get_access().await.unwrap();
        assert_eq!(
            answer["result"]["access_ends_at_unix_seconds"],
            1_800_000_000
        );
        assert_eq!(answer["result"]["renewal_due"], true);
        server.join().unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn lifecycle_and_scoped_reads_use_the_contribution_surface() {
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
                .await
                .unwrap()["result"]["state"],
            "disputed"
        );
        assert_eq!(
            client.get_dispute_state(CLAIM_ID).await.unwrap()["claim_id"],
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
            client.get_passport_projection(&query).await.unwrap()["subject"],
            SUBJECT
        );
        server.join().unwrap();
    }

    #[test]
    fn client_remains_send_and_sync_with_the_cache() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<ConsumerClient>();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn management_lifecycle_and_operation_reads_use_the_management_surface() {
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
            .await
            .unwrap();
        assert_eq!(managed["result"]["operation_id"], lifecycle_operation_id);
        let lifecycle = client
            .get_client_lifecycle_operation(&lifecycle_operation_id)
            .await
            .unwrap();
        assert_eq!(lifecycle["result"]["operation_id"], "lifecycle-operation");
        let onboarding = client
            .get_management_operation(&onboarding_operation_id)
            .await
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
            // A handler's assertion failure is the test's failure: re-raise it here so the
            // caller's `server.join().unwrap()` fails instead of the panic being dropped.
            for child in children {
                if let Err(panic) = child.join() {
                    std::panic::resume_unwind(panic);
                }
            }
        })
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

    #[tokio::test(flavor = "current_thread")]
    async fn remediation_sec_06_later_second_retry_returns_same_result() {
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
            .await
            .unwrap();
        time.set(1_700_000_001);
        let second = client
            .onboard("application-one", Some(ONBOARD_KEY))
            .await
            .unwrap();
        assert_eq!(first, second);
        assert_eq!(first["result"]["operation_id"], ONBOARD_RESULT);
        let recorded = seen.lock().unwrap().clone();
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0], recorded[1]);
        assert_eq!(recorded[0].1, 1_700_000_000);
        server.join().unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn remediation_sec_06_lost_response_retry_reuses_prepared_body() {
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
            client.onboard("application-one", Some(ONBOARD_KEY)).await,
            Err(Error::Transport)
        ));
        time.set(1_700_000_101);
        let recovered = client
            .onboard("application-one", Some(ONBOARD_KEY))
            .await
            .unwrap();
        assert_eq!(recovered["result"]["operation_id"], ONBOARD_RESULT);
        let recorded = seen.lock().unwrap().clone();
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0], recorded[1]);
        server.join().unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn remediation_sec_06_changed_semantic_request_conflicts() {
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
            .await
            .unwrap();
        assert_eq!(committed["result"]["operation_id"], ONBOARD_RESULT);
        match client.onboard("application-two", Some(ONBOARD_KEY)).await {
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
        let path = std::env::temp_dir().join(format!(
            "ratahq-prepared-{}.json",
            generate_idempotency_key().unwrap()
        ));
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

    #[tokio::test(flavor = "current_thread")]
    async fn remediation_sec_06_restart_loads_identical_prepared_bytes() {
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
            generate_idempotency_key().unwrap()
        ));
        let _ = std::fs::remove_file(&path);
        let prepared =
            PreparedOnboarding::load_or_create(&path, "application-one", Some(ONBOARD_KEY))
                .unwrap();
        let first_client = cached_test_client(&address);
        let first = first_client.onboard_prepared(&prepared).await.unwrap();
        drop(first_client);
        time.set(1_700_000_401);
        let restored = PreparedOnboarding::load(&path).unwrap();
        assert_eq!(
            prepared.http_body_bytes().unwrap(),
            restored.http_body_bytes().unwrap()
        );
        let second_client = cached_test_client(&address);
        let second = second_client.onboard_prepared(&restored).await.unwrap();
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
    #[tokio::test(flavor = "current_thread")]
    async fn remediation_sec_08_refresh_wait_is_bounded_by_the_timeout() {
        let client = ConsumerClient::new(
            "http://127.0.0.1:9",
            Some("https://public.example.test/api/v1/token"),
            Credential::generate("client-deadline", "key-deadline").unwrap(),
            Duration::from_millis(300),
        )
        .unwrap();
        let slot = client.token_refresh.lock().await;
        let started = Instant::now();
        let outcome = client
            .get_management_operation(&management_operation_id())
            .await;
        let waited = started.elapsed();
        assert!(
            matches!(outcome, Err(Error::RefreshDeadline)),
            "{outcome:?}"
        );
        assert!(
            waited >= Duration::from_millis(250) && waited < Duration::from_millis(1_200),
            "waiter must give up at about one timeout, waited {waited:?}"
        );
        drop(slot);
        // Once the slot is free the same client proceeds to a real exchange attempt (which
        // fails on transport here, proving the deadline did not poison the client).
        assert!(matches!(
            client
                .get_management_operation(&management_operation_id())
                .await,
            Err(Error::Transport)
        ));
    }

    #[tokio::test(flavor = "current_thread")]
    async fn remediation_sec_08_concurrent_cold_cache_one_exchange() {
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
        let barrier = Arc::new(tokio::sync::Barrier::new(n));
        let operation_id = management_operation_id();
        let mut tasks = tokio::task::JoinSet::new();
        for _ in 0..n {
            let client = Arc::clone(&client);
            let barrier = Arc::clone(&barrier);
            let operation_id = operation_id.clone();
            tasks.spawn(async move {
                barrier.wait().await;
                client.get_management_operation(&operation_id).await
            });
        }
        tokio::time::timeout(Duration::from_secs(8), async {
            while let Some(joined) = tasks.join_next().await {
                joined.unwrap().unwrap();
            }
        })
        .await
        .expect("waiter timed out");
        stop.store(true, Ordering::SeqCst);
        server.join().unwrap();
        assert_eq!(token_hits.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn remediation_sec_08_delayed_post_401_cannot_erase_newer_token() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let token_hits = Arc::new(AtomicUsize::new(0));
        let server_hits = Arc::clone(&token_hits);
        let (held_tx, held_rx) = tokio::sync::oneshot::channel::<TcpStream>();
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
            .await
            .unwrap();

        let delayed = Arc::clone(&client);
        let delayed_body = body.clone();
        let delayed_task = tokio::spawn(async move {
            delayed
                .submit_typed_claim(
                    &delayed_body,
                    1,
                    "owner-grant-client-001",
                    Some("delayed-request-key-0001"),
                )
                .await
        });
        let held = tokio::time::timeout(Duration::from_secs(5), held_rx)
            .await
            .expect("held POST request timed out")
            .expect("held POST request");

        client
            .submit_typed_claim(
                &body,
                1,
                "owner-grant-client-001",
                Some("refresh-request-key-0001"),
            )
            .await
            .unwrap();

        let writer = thread::spawn(move || {
            respond(
                held,
                "401 Unauthorized",
                json!({"code": "invalid-token", "detail": "stale"}),
            );
        });
        tokio::time::timeout(Duration::from_secs(5), delayed_task)
            .await
            .expect("delayed submit timed out")
            .unwrap()
            .unwrap();
        writer.join().unwrap();
        client
            .submit_typed_claim(
                &body,
                1,
                "owner-grant-client-001",
                Some("final-request-key-000001"),
            )
            .await
            .unwrap();
        server.join().unwrap();
        assert_eq!(token_hits.load(Ordering::SeqCst), 2);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn remediation_sec_08_failed_refresh_releases_waiters() {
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
        let barrier = Arc::new(tokio::sync::Barrier::new(n));
        let mut tasks = tokio::task::JoinSet::new();
        for _ in 0..n {
            let client = Arc::clone(&client);
            let barrier = Arc::clone(&barrier);
            let operation_id = operation_id.clone();
            tasks.spawn(async move {
                barrier.wait().await;
                client.get_management_operation(&operation_id).await
            });
        }
        tokio::time::timeout(Duration::from_secs(8), async {
            while let Some(joined) = tasks.join_next().await {
                assert!(joined.unwrap().is_err());
            }
        })
        .await
        .expect("failed waiter timed out");
        allow.store(true, Ordering::SeqCst);
        tokio::time::timeout(
            Duration::from_secs(8),
            client.get_management_operation(&operation_id),
        )
        .await
        .expect("recovery timed out")
        .unwrap();
        stop.store(true, Ordering::SeqCst);
        server.join().unwrap();
    }

    #[tokio::test(flavor = "current_thread")]
    async fn remediation_sec_08_smallest_token_quota() {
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
        let barrier = Arc::new(tokio::sync::Barrier::new(n));
        let operation_id = management_operation_id();
        let mut tasks = tokio::task::JoinSet::new();
        for _ in 0..n {
            let client = Arc::clone(&client);
            let barrier = Arc::clone(&barrier);
            let operation_id = operation_id.clone();
            tasks.spawn(async move {
                barrier.wait().await;
                client.get_management_operation(&operation_id).await
            });
        }
        tokio::time::timeout(Duration::from_secs(8), async {
            while let Some(joined) = tasks.join_next().await {
                joined.unwrap().unwrap();
            }
        })
        .await
        .expect("quota waiter timed out");
        stop.store(true, Ordering::SeqCst);
        server.join().unwrap();
        assert_eq!(token_hits.load(Ordering::SeqCst), 1);
    }

    #[tokio::test(flavor = "current_thread")]
    async fn oversized_declared_response_is_refused() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let server = thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (headers, _) = read_http(&token_stream);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            respond(token_stream, "200 OK", token_body("rt1_declared", 600));

            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_write_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let (headers, _) = read_http(&stream);
            assert!(headers.starts_with("GET /api/v1/management/operations/"));
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 4194305\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            stream.flush().unwrap();
            release_rx
                .recv_timeout(Duration::from_secs(5))
                .expect("test did not release declared response stream");
        });

        let client = cached_test_client(&address);
        let outcome = tokio::time::timeout(
            Duration::from_secs(5),
            client.get_management_operation(&management_operation_id()),
        )
        .await;
        let _ = release_tx.send(());
        server.join().unwrap();
        let outcome = outcome.expect("declared response check timed out");
        assert!(
            matches!(outcome, Err(Error::ResponseTooLarge)),
            "{outcome:?}"
        );
    }

    #[tokio::test(flavor = "current_thread")]
    async fn oversized_chunked_body_is_refused() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (release_tx, release_rx) = std::sync::mpsc::channel();
        let server = thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (headers, _) = read_http(&token_stream);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            respond(token_stream, "200 OK", token_body("rt1_chunked", 600));

            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_write_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let (headers, _) = read_http(&stream);
            assert!(headers.starts_with("GET /api/v1/management/operations/"));
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            let chunk = [b'x'; 65536];
            let mut write_chunk = |bytes: &[u8]| -> std::io::Result<()> {
                write!(stream, "{:x}\r\n", bytes.len())?;
                stream.write_all(bytes)?;
                stream.write_all(b"\r\n")?;
                stream.flush()
            };
            for _ in 0..64 {
                if let Err(error) = write_chunk(&chunk) {
                    assert!(
                        matches!(
                            error.kind(),
                            ErrorKind::BrokenPipe | ErrorKind::ConnectionReset
                        ),
                        "unexpected write error: {error}"
                    );
                    let _ = release_rx.recv_timeout(Duration::from_secs(5));
                    return;
                }
            }
            if let Err(error) = write_chunk(b"x") {
                assert!(
                    matches!(
                        error.kind(),
                        ErrorKind::BrokenPipe | ErrorKind::ConnectionReset
                    ),
                    "unexpected write error on final byte: {error}"
                );
            }
            release_rx
                .recv_timeout(Duration::from_secs(5))
                .expect("test did not release chunked response stream");
        });

        let client = cached_test_client(&address);
        let outcome = tokio::time::timeout(
            Duration::from_secs(5),
            client.get_management_operation(&management_operation_id()),
        )
        .await;
        let _ = release_tx.send(());
        server.join().unwrap();
        let outcome = outcome.expect("chunked response check timed out");
        assert!(
            matches!(outcome, Err(Error::ResponseTooLarge)),
            "{outcome:?}"
        );
    }

    #[tokio::test(flavor = "current_thread")]
    async fn response_at_bound_is_accepted() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let padding_len = usize::try_from(MAX_RESPONSE_BYTES).unwrap() - 8;
        let server = thread::spawn(move || {
            let (token_stream, _) = listener.accept().unwrap();
            let (headers, _) = read_http(&token_stream);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            respond(token_stream, "200 OK", token_body("rt1_at_bound", 600));

            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_write_timeout(Some(Duration::from_secs(5)))
                .unwrap();
            let (headers, _) = read_http(&stream);
            assert!(headers.starts_with("GET /api/v1/management/operations/"));
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            let mut write_chunk = |bytes: &[u8]| {
                write!(stream, "{:x}\r\n", bytes.len()).unwrap();
                stream.write_all(bytes).unwrap();
                stream.write_all(b"\r\n").unwrap();
            };
            write_chunk(b"{\"p\":\"");
            let chunk = [b'x'; 65536];
            let mut remaining = padding_len;
            while remaining > 0 {
                let len = remaining.min(chunk.len());
                write_chunk(&chunk[..len]);
                remaining -= len;
            }
            write_chunk(b"\"}");
            stream.write_all(b"0\r\n\r\n").unwrap();
            stream.flush().unwrap();
        });

        let client = cached_test_client(&address);
        let value = tokio::time::timeout(
            Duration::from_secs(5),
            client.get_management_operation(&management_operation_id()),
        )
        .await
        .expect("at-bound response timed out")
        .unwrap();
        server.join().unwrap();
        let expected_padding = "x".repeat(padding_len);
        assert_eq!(value["p"].as_str(), Some(expected_padding.as_str()));
    }

    const EVIDENCE_RECORD_REQUEST: &str = include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/evidence-record-request.json"
    );
    const EVIDENCE_RECORD_RESPONSE: &str = include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/evidence-record-response.json"
    );
    const EVIDENCE_TRANSITION_REQUEST: &str = include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/evidence-transition-request.json"
    );
    const EVIDENCE_TRANSITION_RESPONSE: &str = include_str!(
        "../../../api/production-consumer-v1/fixtures/positive/evidence-transition-response.json"
    );

    fn evidence_client(address: &std::net::SocketAddr) -> ConsumerClient {
        ConsumerClient::new(
            &format!("http://{address}"),
            Some("https://public.example.test/api/v1/token"),
            evidence::tests::fixture_credential(),
            Duration::from_secs(5),
        )
        .unwrap()
    }

    fn header_present(headers: &str, name: &str) -> bool {
        headers
            .lines()
            .any(|line| line.to_ascii_lowercase().starts_with(&format!("{name}:")))
    }

    /// The record route receives exactly the contract fixture: signed by the client's own key,
    /// with the content's delivery key as the only Idempotency-Key and no contribution headers.
    #[tokio::test(flavor = "current_thread")]
    async fn evidence_record_reaches_the_records_route_signed_with_the_content_key() {
        let signed: Value = serde_json::from_str(EVIDENCE_RECORD_REQUEST).unwrap();
        let receipt: Value = serde_json::from_str(EVIDENCE_RECORD_RESPONSE).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let expected = signed.clone();
        let answer = receipt.clone();
        let stop = Arc::new(AtomicBool::new(false));
        let server = serve_until(listener, Arc::clone(&stop), move |stream| {
            let (headers, body) = read_request(&stream);
            if headers.starts_with("POST /api/v1/token HTTP/1.1") {
                return respond(stream, "200 OK", token_body("rt1_evidence", 600));
            }
            assert!(
                headers.starts_with("POST /api/v1/evidence/records HTTP/1.1"),
                "{headers}"
            );
            assert_eq!(bearer_token(&headers), "rt1_evidence");
            assert_eq!(idempotency_header(&headers), "Kq3yN0b2fGx7TzA1pLw9cE");
            assert!(!header_present(&headers, "expected-participation-epoch"));
            assert!(!header_present(&headers, "owner-presentation-grant-id"));
            assert_eq!(body, expected);
            respond(stream, "200 OK", answer.clone());
        });
        let client = evidence_client(&address);
        let result = client
            .submit_evidence_record(&evidence::tests::unsigned_record(&signed))
            .await
            .unwrap();
        assert_eq!(result, receipt);
        stop.store(true, Ordering::SeqCst);
        server.join().unwrap();
    }

    /// A 401 drops the cached token and resends once; the signed body and its delivery key are
    /// identical on both attempts, so the retry is the same delivery.
    #[tokio::test(flavor = "current_thread")]
    async fn evidence_transition_retries_one_401_with_the_same_body_and_key() {
        let signed: Value = serde_json::from_str(EVIDENCE_TRANSITION_REQUEST).unwrap();
        let receipt: Value = serde_json::from_str(EVIDENCE_TRANSITION_RESPONSE).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let expected = signed.clone();
        let answer = receipt.clone();
        let server = std::thread::spawn(move || {
            let mut deliveries = Vec::new();
            for (token, status) in [("rt1_stale", "401 Unauthorized"), ("rt1_fresh", "200 OK")] {
                let (stream, _) = listener.accept().unwrap();
                let (headers, _) = read_request(&stream);
                assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
                respond(stream, "200 OK", token_body(token, 600));
                let (stream, _) = listener.accept().unwrap();
                let (headers, body) = read_request(&stream);
                assert!(headers.starts_with("POST /api/v1/evidence/transitions HTTP/1.1"));
                assert_eq!(bearer_token(&headers), token);
                deliveries.push((idempotency_header(&headers), body));
                if token == "rt1_stale" {
                    respond(stream, status, json!({"code": "invalid-token"}));
                } else {
                    respond(stream, status, answer.clone());
                }
            }
            for (key, body) in &deliveries {
                assert_eq!(key, "Wd9XyZ1aB3cD5eF7gH9iJ1");
                assert_eq!(body, &expected);
            }
        });
        let result = evidence_client(&address)
            .submit_evidence_transition(&evidence::tests::unsigned_transition(&signed))
            .await
            .unwrap();
        assert_eq!(result, receipt);
        server.join().unwrap();
    }

    /// Every problem the evidence routes answer reaches the caller as the crate's typed HTTP
    /// error with its contract status and code, without a retry (only 401 retries).
    #[tokio::test(flavor = "current_thread")]
    async fn evidence_problem_codes_surface_as_typed_http_errors() {
        let signed: Value = serde_json::from_str(EVIDENCE_RECORD_REQUEST).unwrap();
        let unsigned = evidence::tests::unsigned_record(&signed);
        for code in [
            "malformed-request",
            "evidence-scope-refused",
            "evidence-record-not-found",
            "idempotency-conflict",
            "evidence-record-conflict",
            "evidence-transition-forbidden",
            "membership-not-admitted",
            "contextual-evidence-unconfigured",
            "evidence-record-invalid",
            "evidence-signature-refused",
            "evidence-unavailable",
        ] {
            let status = problem::canonical_status(code).unwrap();
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let submits = Arc::new(AtomicUsize::new(0));
            let counted = Arc::clone(&submits);
            let stop = Arc::new(AtomicBool::new(false));
            let server = serve_until(listener, Arc::clone(&stop), move |stream| {
                let (headers, _) = read_request(&stream);
                if headers.starts_with("POST /api/v1/token HTTP/1.1") {
                    return respond(stream, "200 OK", token_body("rt1_problem", 600));
                }
                counted.fetch_add(1, Ordering::SeqCst);
                respond_with_retry_after(
                    stream,
                    &format!("{status} Problem"),
                    json!({"code": code, "detail": "refused"}),
                    7,
                );
            });
            let outcome = evidence_client(&address)
                .submit_evidence_record(&unsigned)
                .await;
            stop.store(true, Ordering::SeqCst);
            server.join().unwrap();
            match outcome {
                Err(Error::Http {
                    status: received,
                    code: Some(received_code),
                    retry_after,
                    ..
                }) => {
                    assert_eq!(received.as_u16(), status, "{code}");
                    assert_eq!(received_code, code);
                    assert_eq!(retry_after, Some(7), "{code}");
                }
                other => panic!("{code}: {other:?}"),
            }
            assert_eq!(submits.load(Ordering::SeqCst), 1, "{code}");
        }
    }

    /// Evidence input refusals happen before any token exchange and name the input member, never
    /// the credential; only a broken credential is reported as one.
    #[tokio::test(flavor = "current_thread")]
    async fn evidence_input_refusals_name_the_input_not_the_credential() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let client = evidence_client(&listener.local_addr().unwrap());
        let record: Value = serde_json::from_str(EVIDENCE_RECORD_REQUEST).unwrap();
        let transition: Value = serde_json::from_str(EVIDENCE_TRANSITION_REQUEST).unwrap();
        let unsigned = evidence::tests::unsigned_record(&record);
        let mutate = |edit: &dyn Fn(&mut Value)| {
            let mut value = unsigned.clone();
            edit(&mut value);
            value
        };
        let record_cases = [
            (mutate(&|v| v["kind"] = json!("reputation-score")), "`kind`"),
            (
                mutate(&|v| v["content"]["score"] = json!(5)),
                "`content.score`",
            ),
            (
                mutate(&|v| {
                    v["content"]
                        .as_object_mut()
                        .unwrap()
                        .remove("upstream_fact");
                }),
                "`content.upstream_fact`",
            ),
            (
                mutate(&|v| v["content"]["envelope"]["key_epoch"] = json!(-1)),
                "`content.envelope.key_epoch`",
            ),
            (
                mutate(&|v| v["content"]["envelope"]["occurred_at"] = json!(1.5)),
                "`content.envelope.occurred_at`",
            ),
            (
                mutate(&|v| v["content"]["envelope"]["contexts"][0]["extra"] = json!("x")),
                "`content.envelope.contexts[0].extra`",
            ),
            (
                mutate(&|v| v["content"]["envelope"]["idempotency_key"] = json!("short")),
                "`content.envelope.idempotency_key`",
            ),
            (
                mutate(&|v| v["content"]["envelope"]["actor_handle"] = Value::Null),
                "`content.envelope.actor_handle`",
            ),
            (
                mutate(&|v| v["signature_hex"] = json!("00")),
                "`signature_hex`",
            ),
            (
                mutate(&|v| {
                    v.as_object_mut().unwrap().remove("retention");
                }),
                "`retention`",
            ),
            (json!([]), "evidence request"),
        ];
        for (input, member) in record_cases {
            match client.submit_evidence_record(&input).await {
                Err(Error::InvalidEvidence(message)) => {
                    assert!(message.contains(member), "{member}: {message}");
                    assert!(!message.contains("credential"), "{message}");
                }
                other => panic!("{member}: {other:?}"),
            }
        }
        let mut target = evidence::tests::unsigned_transition(&transition);
        target["content"]["target"]["custodian"] = json!("application-example");
        let mut body_key = evidence::tests::unsigned_transition(&transition);
        body_key["idempotency_key"] = json!("Wd9XyZ1aB3cD5eF7gH9iJ1");
        for (input, member) in [
            (target, "`content.target.custodian`"),
            (body_key, "`idempotency_key`"),
        ] {
            match client.submit_evidence_transition(&input).await {
                Err(Error::InvalidEvidence(message)) => {
                    assert!(message.contains(member), "{member}: {message}");
                    assert!(!message.contains("credential"), "{message}");
                }
                other => panic!("{member}: {other:?}"),
            }
        }
        let bearer = AssertionBearer::new("https://example.test", Duration::from_secs(1)).unwrap();
        let signed = SignedEvidence::from_signed_transition(&transition).unwrap();
        assert!(matches!(
            bearer
                .submit_evidence_record("client-one", "header.payload.signature", &signed)
                .await,
            Err(Error::InvalidEvidence(message)) if !message.contains("credential")
        ));
        let broken: Credential = serde_json::from_value(json!({
            "client_id": "client-one", "key_id": "key-one", "seed": "too-short"
        }))
        .unwrap();
        assert!(matches!(
            SignedEvidence::sign_record(&broken, &unsigned),
            Err(Error::InvalidCredential)
        ));
        assert!(
            listener
                .accept()
                .is_err_and(|error| error.kind() == ErrorKind::WouldBlock),
            "a refused submission reached the network"
        );
    }

    /// The assertion bearer sends a request signed elsewhere unchanged, once, with its key.
    #[tokio::test(flavor = "current_thread")]
    async fn assertion_bearer_submits_presigned_evidence_once() {
        let signed: Value = serde_json::from_str(EVIDENCE_RECORD_REQUEST).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let expected = signed.clone();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let (headers, _) = read_request(&stream);
            assert!(headers.starts_with("POST /api/v1/token HTTP/1.1"));
            respond(stream, "200 OK", token_body("rt1_once", 600));
            let (stream, _) = listener.accept().unwrap();
            let (headers, body) = read_request(&stream);
            assert!(headers.starts_with("POST /api/v1/evidence/records HTTP/1.1"));
            assert_eq!(idempotency_header(&headers), "Kq3yN0b2fGx7TzA1pLw9cE");
            assert_eq!(body, expected);
            respond(stream, "401 Unauthorized", json!({"code": "invalid-token"}));
        });
        let bearer =
            AssertionBearer::new(&format!("http://{address}"), Duration::from_secs(5)).unwrap();
        let presigned = SignedEvidence::from_signed_record(&signed).unwrap();
        let outcome = bearer
            .submit_evidence_record(
                "application-example",
                "header.payload.signature",
                &presigned,
            )
            .await;
        assert!(
            matches!(
                outcome,
                Err(Error::Http { status, .. })
                    if status == StatusCode::UNAUTHORIZED
            ),
            "{outcome:?}"
        );
        server.join().unwrap();
    }
}
