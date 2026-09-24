//! Startup-frozen process configuration. All values are read once at boot;
//! there is no hot reload. Missing or malformed values refuse startup.

use std::{net::SocketAddr, path::PathBuf, time::Duration};

use ratahq_consumer_client::{
    ConsumerClient, Credential, Error as ClientError, validate_origin, validate_token_audience_for,
};
use subtle::ConstantTimeEq;

const DEFAULT_HTTP_TIMEOUT_SECONDS: u64 = 10;
const MAX_HTTP_TIMEOUT_SECONDS: u64 = 120;
const MIN_OPERATOR_TOKEN_BYTES: usize = 16;

/// Everything the process needs after successful boot. Cloning is cheap
/// where it matters (`Credential` clones its encoded seed string).
pub struct ShellConfig {
    pub listen: SocketAddr,
    pub base_url: String,
    pub token_audience: String,
    pub credential: Credential,
    pub client_id: String,
    pub key_id: String,
    pub management_base_url: Option<String>,
    pub operator_token: Option<Vec<u8>>,
    pub contribution_credential: Option<Credential>,
    pub http_timeout: Duration,
}

impl std::fmt::Debug for ShellConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ShellConfig")
            .field("listen", &self.listen)
            .field("base_url", &self.base_url)
            .field("token_audience", &self.token_audience)
            .field("credential", &self.credential)
            .field("client_id", &self.client_id)
            .field("key_id", &self.key_id)
            .field("management_base_url", &self.management_base_url)
            .field(
                "operator_token",
                &self.operator_token.as_ref().map(|_| "[REDACTED]"),
            )
            .field("contribution_credential", &self.contribution_credential)
            .field("http_timeout", &self.http_timeout)
            .finish()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    Missing(&'static str),
    Invalid(&'static str),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(name) => write!(f, "{name} is required"),
            Self::Invalid(name) => write!(f, "{name} is invalid"),
        }
    }
}

impl ShellConfig {
    /// Read and validate the whole environment. Fails closed: any missing or
    /// malformed value is an error, and file contents are never echoed.
    pub fn from_env() -> Result<Self, ConfigError> {
        let get = |name: &'static str| {
            std::env::var(name)
                .map_err(|_| ConfigError::Missing(name))
                .and_then(|v| {
                    if v.is_empty() || v.chars().any(char::is_control) {
                        Err(ConfigError::Invalid(name))
                    } else {
                        Ok(v)
                    }
                })
        };
        let get_opt = |name: &'static str| match std::env::var(name) {
            Err(std::env::VarError::NotPresent) => Ok(None),
            Err(std::env::VarError::NotUnicode(_)) => Err(ConfigError::Invalid(name)),
            Ok(v) if v.is_empty() || v.chars().any(char::is_control) => {
                Err(ConfigError::Invalid(name))
            }
            Ok(v) => Ok(Some(v)),
        };

        let listen_raw = get("RATAHQ_SHELL_LISTEN")?;
        let base_url = get("RATAHQ_SHELL_BASE_URL")?;
        let token_audience = get("RATAHQ_SHELL_TOKEN_AUDIENCE")?;
        let credential_path = get("RATAHQ_SHELL_CREDENTIAL")?;
        let management_base_url = get_opt("RATAHQ_SHELL_MANAGEMENT_BASE_URL")?;
        let operator_token_file = get_opt("RATAHQ_SHELL_OPERATOR_TOKEN_FILE")?;
        let contribution_credential_file = get_opt("RATAHQ_SHELL_CONTRIBUTION_CREDENTIAL")?;
        let timeout_raw = get_opt("RATAHQ_SHELL_HTTP_TIMEOUT_SECONDS")?;

        Self::build(
            &listen_raw,
            &base_url,
            &token_audience,
            &credential_path,
            management_base_url.as_deref(),
            operator_token_file.as_deref(),
            contribution_credential_file.as_deref(),
            timeout_raw.as_deref(),
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn build(
        listen_raw: &str,
        base_url: &str,
        token_audience: &str,
        credential_path: &str,
        management_base_url: Option<&str>,
        operator_token_file: Option<&str>,
        contribution_credential_file: Option<&str>,
        timeout_raw: Option<&str>,
    ) -> Result<Self, ConfigError> {
        let listen: SocketAddr = listen_raw
            .parse()
            .map_err(|_| ConfigError::Invalid("RATAHQ_SHELL_LISTEN"))?;
        // The consumer client's own validators, not a mirror of them: config refuses exactly
        // what `ConsumerClient::new` would, and names the variable that is wrong.
        let base_origin =
            validate_origin(base_url).map_err(|_| ConfigError::Invalid("RATAHQ_SHELL_BASE_URL"))?;
        validate_token_audience_for(&base_origin, token_audience)
            .map_err(|_| ConfigError::Invalid("RATAHQ_SHELL_TOKEN_AUDIENCE"))?;

        if management_base_url.is_some() != operator_token_file.is_some() {
            return Err(ConfigError::Invalid(
                "RATAHQ_SHELL_MANAGEMENT_BASE_URL and RATAHQ_SHELL_OPERATOR_TOKEN_FILE must be set together",
            ));
        }
        if let Some(url) = management_base_url {
            // The management client reuses the public token audience, so the management origin
            // must accept it too (an http loopback tunnel may; another https edge may not).
            let management_origin = validate_origin(url)
                .map_err(|_| ConfigError::Invalid("RATAHQ_SHELL_MANAGEMENT_BASE_URL"))?;
            validate_token_audience_for(&management_origin, token_audience)
                .map_err(|_| ConfigError::Invalid("RATAHQ_SHELL_MANAGEMENT_BASE_URL"))?;
        }
        let operator_token = match operator_token_file {
            None => None,
            Some(path) => Some(read_operator_token(path)?),
        };
        // Workload credential for the operator's contribution reads (dispute state).
        // Management tokens carry no contribution scope, so dispute reads mint with
        // this credential instead. Required exactly when management is configured.
        if management_base_url.is_some() != contribution_credential_file.is_some() {
            return Err(ConfigError::Invalid(
                "RATAHQ_SHELL_MANAGEMENT_BASE_URL and RATAHQ_SHELL_CONTRIBUTION_CREDENTIAL must be set together",
            ));
        }
        let contribution_credential = match contribution_credential_file {
            None => None,
            Some(path) => Some(
                Credential::load(PathBuf::from(path))
                    .map_err(|_| ConfigError::Invalid("RATAHQ_SHELL_CONTRIBUTION_CREDENTIAL"))?,
            ),
        };

        let http_timeout = match timeout_raw {
            None => Duration::from_secs(DEFAULT_HTTP_TIMEOUT_SECONDS),
            Some(raw) => {
                let secs: u64 = raw
                    .parse()
                    .map_err(|_| ConfigError::Invalid("RATAHQ_SHELL_HTTP_TIMEOUT_SECONDS"))?;
                if secs == 0 || secs > MAX_HTTP_TIMEOUT_SECONDS {
                    return Err(ConfigError::Invalid("RATAHQ_SHELL_HTTP_TIMEOUT_SECONDS"));
                }
                Duration::from_secs(secs)
            }
        };

        let credential = Credential::load(PathBuf::from(credential_path))
            .map_err(|_| ConfigError::Invalid("RATAHQ_SHELL_CREDENTIAL"))?;
        let public = credential
            .public()
            .map_err(|_| ConfigError::Invalid("RATAHQ_SHELL_CREDENTIAL"))?;

        Ok(Self {
            listen,
            base_url: base_url.to_owned(),
            token_audience: token_audience.to_owned(),
            credential,
            client_id: public.client_id,
            key_id: public.key_id,
            management_base_url: management_base_url.map(str::to_owned),
            operator_token,
            contribution_credential,
            http_timeout,
        })
    }

    /// Upstream client for the public edge.
    pub fn public_client(&self) -> Result<ConsumerClient, ConfigError> {
        ConsumerClient::new(
            &self.base_url,
            Some(&self.token_audience),
            self.credential.clone(),
            self.http_timeout,
        )
        .map_err(|error| client_config_error(&error, "RATAHQ_SHELL_BASE_URL"))
    }

    /// Upstream client for the management origin over the SSH tunnel. The
    /// token audience stays the public HTTPS URL even though the request
    /// travels through the tunnel.
    pub fn management_client(&self) -> Option<Result<ConsumerClient, ConfigError>> {
        let mgmt = self.management_base_url.as_deref()?;
        Some(
            ConsumerClient::new(
                mgmt,
                Some(&self.token_audience),
                self.credential.clone(),
                self.http_timeout,
            )
            .map_err(|error| client_config_error(&error, "RATAHQ_SHELL_MANAGEMENT_BASE_URL")),
        )
    }

    /// Upstream client for the operator's contribution reads, minted with the
    /// workload credential: management tokens carry no contribution scope.
    pub fn contribution_client(&self) -> Option<Result<ConsumerClient, ConfigError>> {
        let mgmt = self.management_base_url.as_deref()?;
        let credential = self.contribution_credential.clone()?;
        Some(
            ConsumerClient::new(
                mgmt,
                Some(&self.token_audience),
                credential,
                self.http_timeout,
            )
            .map_err(|error| client_config_error(&error, "RATAHQ_SHELL_CONTRIBUTION_CREDENTIAL")),
        )
    }
}

/// Name the variable a `ConsumerClient::new` refusal is about, instead of blaming the origin for
/// every failure (a bad audience or edge root is not a bad base URL).
fn client_config_error(error: &ClientError, origin_variable: &'static str) -> ConfigError {
    ConfigError::Invalid(match error {
        ClientError::InvalidTokenAudience => "RATAHQ_SHELL_TOKEN_AUDIENCE",
        ClientError::InvalidEdgeRoot => "RATAHQ_EDGE_ROOT",
        _ => origin_variable,
    })
}

/// Whether the unauthenticated `/demo/*` workbench routes (and the workbench document `GET /`)
/// exist in this process. Read from `RATAHQ_SHELL_DEMO_ROUTES`, separately from
/// [`ShellConfig`] so existing constructions of that struct stay valid.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DemoRoutes {
    /// Default when the variable is unset: the public workbench role.
    #[default]
    Enabled,
    /// The routes are absent (`404 not-found`). Required whenever the process holds a
    /// credential that must only be used behind the operator bearer.
    Disabled,
}

impl DemoRoutes {
    pub const ENV: &'static str = "RATAHQ_SHELL_DEMO_ROUTES";

    /// Fail closed: unset means `enabled`; only the exact values `enabled` and `disabled` are
    /// accepted. Anything else (including empty or non-Unicode) refuses boot.
    pub fn from_env() -> Result<Self, ConfigError> {
        match std::env::var(Self::ENV) {
            Err(std::env::VarError::NotPresent) => Self::parse(None),
            Err(std::env::VarError::NotUnicode(_)) => Err(ConfigError::Invalid(Self::ENV)),
            Ok(value) => Self::parse(Some(&value)),
        }
    }

    pub fn parse(raw: Option<&str>) -> Result<Self, ConfigError> {
        match raw {
            None | Some("enabled") => Ok(Self::Enabled),
            Some("disabled") => Ok(Self::Disabled),
            Some(_) => Err(ConfigError::Invalid(Self::ENV)),
        }
    }

    pub fn is_enabled(self) -> bool {
        self == Self::Enabled
    }
}

/// The one reverse proxy whose `X-Forwarded-For` the demo rate limiter believes. Read from
/// `RATAHQ_SHELL_TRUSTED_PROXY`, separately from [`ShellConfig`] like [`DemoRoutes`].
///
/// Explicit, never inferred: unset means no proxy is trusted and every request is keyed on its
/// connection peer. The value is one IP address, or one DNS name (for example the Compose service
/// `caddy`) that is re-resolved while the process runs, because a container address changes when
/// the proxy is recreated. Wildcards, CIDR ranges and lists are refused.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TrustedProxy {
    #[default]
    None,
    Address(std::net::IpAddr),
    Host(String),
}

impl TrustedProxy {
    pub const ENV: &'static str = "RATAHQ_SHELL_TRUSTED_PROXY";

    pub fn from_env() -> Result<Self, ConfigError> {
        match std::env::var(Self::ENV) {
            Err(std::env::VarError::NotPresent) => Ok(Self::None),
            Err(std::env::VarError::NotUnicode(_)) => Err(ConfigError::Invalid(Self::ENV)),
            Ok(value) => Self::parse(&value),
        }
    }

    pub fn parse(raw: &str) -> Result<Self, ConfigError> {
        let invalid = ConfigError::Invalid(Self::ENV);
        if let Ok(address) = raw.parse::<std::net::IpAddr>() {
            if address.is_unspecified() || address.is_multicast() {
                return Err(invalid);
            }
            return Ok(Self::Address(address.to_canonical()));
        }
        let valid_label = |label: &str| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        };
        if raw.is_empty() || raw.len() > 253 || !raw.split('.').all(valid_label) {
            return Err(invalid);
        }
        Ok(Self::Host(raw.to_ascii_lowercase()))
    }
}

fn read_operator_token(path: &str) -> Result<Vec<u8>, ConfigError> {
    use std::io::Read as _;
    const NAME: &str = "RATAHQ_SHELL_OPERATOR_TOKEN_FILE";
    let mut file = std::fs::File::open(path).map_err(|_| ConfigError::Invalid(NAME))?;
    // The operator token is a bearer secret with the same contract as credential files:
    // on unix, refuse a file granting any group or other permission. Checked on the
    // opened file so the mode belongs to the bytes actually read.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = file
            .metadata()
            .map_err(|_| ConfigError::Invalid(NAME))?
            .permissions()
            .mode()
            & 0o777;
        if mode & 0o077 != 0 {
            return Err(ConfigError::Invalid(NAME));
        }
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|_| ConfigError::Invalid(NAME))?;
    // Tolerate one trailing newline from `echo secret > file`; nothing else.
    let mut trimmed: &[u8] = &bytes;
    if let Some(stripped) = trimmed.strip_suffix(b"\n") {
        trimmed = stripped;
    }
    if let Some(stripped) = trimmed.strip_suffix(b"\r") {
        trimmed = stripped;
    }
    if trimmed.len() < MIN_OPERATOR_TOKEN_BYTES || trimmed.len() > 4096 {
        return Err(ConfigError::Invalid(NAME));
    }
    Ok(trimmed.to_vec())
}

/// Compare two secrets with `subtle::ConstantTimeEq`.
///
/// Length mismatch returns false immediately (length is not a secret here). The selected
/// stack forbids a hand-written comparison loop, so this shell uses the same maintained
/// primitive as `ratahq-authn`. That is not a claim that a timing oracle was observed here.
pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.ct_eq(right).into()
}

/// Generate a random 128-bit idempotency key as 32 lowercase hex chars.
/// 32 chars of `[0-9a-f]` satisfy the 22..128 `[A-Za-z0-9-_]` grammar.
pub fn generate_idempotency_key() -> Option<String> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).ok()?;
    // RFC 4122 version 4 shaping so the value is a UUID v4 hex.
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    let mut out = String::with_capacity(32);
    for byte in bytes {
        out.push(char::from_digit(u32::from(byte >> 4), 16)?);
        out.push(char::from_digit(u32::from(byte & 0x0f), 16)?);
    }
    Some(out)
}

/// 64 lowercase hex operation id, same grammar as the consumer API.
pub fn valid_operation_id(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// Idempotency-key grammar shared with the service: 22..128 `[A-Za-z0-9-_]`.
pub fn valid_idempotency_key(value: &str) -> bool {
    !value.is_empty()
        && value.len() >= 22
        && value.len() <= 128
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    fn build_with(
        base_url: &str,
        token_audience: &str,
        management_base_url: Option<&str>,
    ) -> Result<ShellConfig, ConfigError> {
        let directory = std::env::temp_dir().join(format!(
            "ratahq-shell-config-{}-{}",
            std::process::id(),
            generate_idempotency_key().unwrap()
        ));
        std::fs::create_dir(&directory).unwrap();
        let credential_path = directory.join("credential.json");
        Credential::generate("client-one", "key-one")
            .unwrap()
            .save_new(&credential_path)
            .unwrap();
        let token_path = directory.join("operator-token");
        std::fs::write(&token_path, "operator-token-0123456789").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&token_path, std::fs::Permissions::from_mode(0o600)).unwrap();
        }
        let token = token_path.to_string_lossy().into_owned();
        let contribution_path = directory.join("contribution-credential.json");
        Credential::generate("client-contribution", "key-contribution")
            .unwrap()
            .save_new(&contribution_path)
            .unwrap();
        let contribution = contribution_path.to_string_lossy().into_owned();
        let outcome = ShellConfig::build(
            "127.0.0.1:8890",
            base_url,
            token_audience,
            &credential_path.to_string_lossy(),
            management_base_url,
            management_base_url.map(|_| token.as_str()),
            management_base_url.map(|_| contribution.as_str()),
            None,
        );
        std::fs::remove_dir_all(directory).unwrap();
        outcome
    }

    /// Config refuses exactly what the consumer client refuses, at boot, naming the variable.
    #[test]
    fn origins_and_audience_use_the_consumer_client_rules() {
        const AUDIENCE: &str = "https://ratahq.internal/api/v1/token";
        assert!(build_with("https://ratahq.internal", AUDIENCE, None).is_ok());
        assert!(build_with("https://ratahq.internal/", AUDIENCE, None).is_ok());
        // An http loopback origin (tunnel) may name the public edge it reaches.
        assert!(build_with("http://127.0.0.1:18791", AUDIENCE, None).is_ok());
        for non_canonical in [
            "https://RATAHQ.internal",
            "https://ratahq.internal:443",
            "https:ratahq.internal",
            "https://@ratahq.internal",
            "https://ratahq.internal/./",
            " https://ratahq.internal",
            "http://ratahq.internal",
        ] {
            assert_eq!(
                build_with(non_canonical, AUDIENCE, None).err(),
                Some(ConfigError::Invalid("RATAHQ_SHELL_BASE_URL")),
                "{non_canonical:?}"
            );
        }
        // An https origin's audience must be that origin's own token endpoint.
        for foreign in [
            "https://elsewhere.internal/api/v1/token",
            "https://ratahq.internal:8443/api/v1/token",
            "https://RATAHQ.internal/api/v1/token",
        ] {
            assert_eq!(
                build_with("https://ratahq.internal", foreign, None).err(),
                Some(ConfigError::Invalid("RATAHQ_SHELL_TOKEN_AUDIENCE")),
                "{foreign:?}"
            );
        }
        // The management client reuses the audience: a loopback tunnel may, another https
        // edge may not.
        assert!(
            build_with(
                "https://ratahq.internal",
                AUDIENCE,
                Some("http://127.0.0.1:18791")
            )
            .is_ok()
        );
        assert_eq!(
            build_with(
                "https://ratahq.internal",
                AUDIENCE,
                Some("https://management.internal")
            )
            .err(),
            Some(ConfigError::Invalid("RATAHQ_SHELL_MANAGEMENT_BASE_URL"))
        );
    }

    #[test]
    fn trusted_proxy_is_one_explicit_address_or_name() {
        use std::net::{IpAddr, Ipv4Addr};
        assert_eq!(
            TrustedProxy::parse("172.19.0.5").unwrap(),
            TrustedProxy::Address(IpAddr::V4(Ipv4Addr::new(172, 19, 0, 5)))
        );
        assert_eq!(
            TrustedProxy::parse("::ffff:172.19.0.5").unwrap(),
            TrustedProxy::Address(IpAddr::V4(Ipv4Addr::new(172, 19, 0, 5))),
            "a v4-mapped address is the v4 peer it names"
        );
        assert_eq!(
            TrustedProxy::parse("Caddy").unwrap(),
            TrustedProxy::Host("caddy".to_owned())
        );
        for refused in [
            "",
            "0.0.0.0",
            "::",
            "10.0.0.0/8",
            "172.16.0.0/12",
            "caddy,shell",
            "caddy:443",
            "*",
            "-caddy",
            "ca ddy",
            "caddy.",
            "224.0.0.1",
        ] {
            assert_eq!(
                TrustedProxy::parse(refused),
                Err(ConfigError::Invalid(TrustedProxy::ENV)),
                "{refused:?} must be refused"
            );
        }
    }

    #[test]
    fn operation_id_validation_matches_consumer_grammar() {
        assert!(valid_operation_id(&"a".repeat(64)));
        assert!(valid_operation_id(&"0123456789abcdef".repeat(4)));
        assert!(!valid_operation_id(""));
        assert!(!valid_operation_id(&"a".repeat(63)));
        assert!(!valid_operation_id(&"a".repeat(65)));
        assert!(!valid_operation_id(&"A".repeat(64)));
        assert!(!valid_operation_id(&"g".repeat(64)));
    }

    #[test]
    fn idempotency_grammar_accepts_generated_keys() {
        for _ in 0..64 {
            let key = generate_idempotency_key().unwrap();
            assert_eq!(key.len(), 32);
            assert!(valid_idempotency_key(&key));
        }
        assert!(!valid_idempotency_key("short"));
        assert!(!valid_idempotency_key("has whitespace here 12345"));
        assert!(!valid_idempotency_key(&"x".repeat(129)));
    }

    #[test]
    fn constant_time_compare_is_exact() {
        assert!(constant_time_eq(
            b"secret-token-value",
            b"secret-token-value"
        ));
        assert!(!constant_time_eq(
            b"secret-token-value",
            b"secret-token-valuf"
        ));
        assert!(!constant_time_eq(b"short", b"much-longer-value"));
    }

    #[test]
    fn remediation_sec_risk_03_operator_token_compare_is_exact_equality() {
        assert!(constant_time_eq(
            b"secret-token-value",
            b"secret-token-value"
        ));
        assert!(!constant_time_eq(
            b"secret-token-value",
            b"secret-token-valuf"
        ));
        assert!(!constant_time_eq(b"short", b"much-longer-value"));
        assert!(constant_time_eq(&[], &[]));
    }

    #[test]
    fn remediation_sec_risk_03_idempotency_grammar_matches_service_profile() {
        assert!(valid_idempotency_key("a234567890123456789012"));
        assert!(valid_idempotency_key(&"z".repeat(128)));
        for invalid in [
            "a23456789012345678901",
            "a2345678901234567890.2",
            "a2345678901234567890~2",
            "a2345678901234567890 2",
            "a2345678901234567890,2",
        ] {
            assert!(!valid_idempotency_key(invalid), "{invalid}");
        }
        assert!(!valid_idempotency_key(&"z".repeat(129)));
    }

    #[cfg(unix)]
    #[test]
    fn operator_token_file_refuses_group_or_other_access() {
        use std::os::unix::fs::PermissionsExt;
        let directory = std::env::temp_dir().join(format!(
            "ratahq-shell-token-{}-{}",
            std::process::id(),
            generate_idempotency_key().unwrap()
        ));
        std::fs::create_dir(&directory).unwrap();
        let token_path = directory.join("operator-token");
        std::fs::write(&token_path, "operator-token-0123456789").unwrap();
        for mode in [0o644, 0o640, 0o604] {
            std::fs::set_permissions(&token_path, std::fs::Permissions::from_mode(mode)).unwrap();
            assert!(
                read_operator_token(token_path.to_str().unwrap()).is_err(),
                "mode {mode:03o} must refuse"
            );
        }
        std::fs::set_permissions(&token_path, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(
            read_operator_token(token_path.to_str().unwrap()).unwrap(),
            b"operator-token-0123456789"
        );
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn env_parsing_fails_closed() {
        // Missing everything refuses.
        assert!(
            ShellConfig::build("", "", "", "", None, None, None, None,).is_err(),
            "empty listen must fail"
        );
        // Management URL without token file refuses.
        assert_eq!(
            ShellConfig::build(
                "127.0.0.1:8890",
                "https://ratahq.internal",
                "https://ratahq.internal/api/v1/token",
                "/nonexistent/cred.json",
                Some("http://127.0.0.1:18791"),
                None,
                None,
                None,
            )
            .unwrap_err(),
            ConfigError::Invalid(
                "RATAHQ_SHELL_MANAGEMENT_BASE_URL and RATAHQ_SHELL_OPERATOR_TOKEN_FILE must be set together"
            )
        );
        // Token file without management URL refuses.
        assert!(
            ShellConfig::build(
                "127.0.0.1:8890",
                "https://ratahq.internal",
                "https://ratahq.internal/api/v1/token",
                "/nonexistent/cred.json",
                None,
                Some("/tmp/token"),
                None,
                None,
            )
            .is_err()
        );
        // Management URL without contribution credential refuses.
        let contrib_dir = std::env::temp_dir().join(format!(
            "ratahq-shell-config-contrib-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&contrib_dir).unwrap();
        let contrib_token = contrib_dir.join("operator-token");
        std::fs::write(&contrib_token, "operator-token-0123456789").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&contrib_token, std::fs::Permissions::from_mode(0o600))
                .unwrap();
        }
        let contrib_token = contrib_token.to_string_lossy().into_owned();
        assert_eq!(
            ShellConfig::build(
                "127.0.0.1:8890",
                "https://ratahq.internal",
                "https://ratahq.internal/api/v1/token",
                "/nonexistent/cred.json",
                Some("http://127.0.0.1:18791"),
                Some(contrib_token.as_str()),
                None,
                None,
            )
            .unwrap_err(),
            ConfigError::Invalid(
                "RATAHQ_SHELL_MANAGEMENT_BASE_URL and RATAHQ_SHELL_CONTRIBUTION_CREDENTIAL must be set together"
            )
        );
        std::fs::remove_dir_all(&contrib_dir).unwrap();
        // Bad timeout refuses.
        assert!(
            ShellConfig::build(
                "127.0.0.1:8890",
                "https://ratahq.internal",
                "https://ratahq.internal/api/v1/token",
                "/nonexistent/cred.json",
                None,
                None,
                None,
                Some("0"),
            )
            .is_err()
        );
        assert!(
            ShellConfig::build(
                "127.0.0.1:8890",
                "https://ratahq.internal",
                "https://ratahq.internal/api/v1/token",
                "/nonexistent/cred.json",
                None,
                None,
                None,
                Some("99999"),
            )
            .is_err()
        );
        // Plain-http public origin refuses.
        assert!(
            ShellConfig::build(
                "127.0.0.1:8890",
                "http://ratahq.internal",
                "https://ratahq.internal/api/v1/token",
                "/nonexistent/cred.json",
                None,
                None,
                None,
                None,
            )
            .is_err()
        );
    }

    #[test]
    fn demo_routes_parsing_fails_closed() {
        assert_eq!(DemoRoutes::parse(None), Ok(DemoRoutes::Enabled), "unset");
        assert_eq!(DemoRoutes::parse(Some("enabled")), Ok(DemoRoutes::Enabled));
        assert_eq!(
            DemoRoutes::parse(Some("disabled")),
            Ok(DemoRoutes::Disabled)
        );
        for invalid in [
            "",
            "Disabled",
            "DISABLED",
            "off",
            "false",
            "0",
            " disabled",
            "disabled\n",
            "enable",
        ] {
            assert_eq!(
                DemoRoutes::parse(Some(invalid)),
                Err(ConfigError::Invalid("RATAHQ_SHELL_DEMO_ROUTES")),
                "{invalid:?}"
            );
        }
        assert!(DemoRoutes::Enabled.is_enabled());
        assert!(!DemoRoutes::Disabled.is_enabled());
        assert_eq!(DemoRoutes::default(), DemoRoutes::Enabled);
    }
}
