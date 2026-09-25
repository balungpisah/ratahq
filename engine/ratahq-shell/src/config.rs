//! Startup-frozen process configuration. All values are read once at boot;
//! there is no hot reload. Missing or malformed values refuse startup.

use std::{net::SocketAddr, path::PathBuf, time::Duration};

use ratahq_consumer_client::{
    AssertionBearer, ConsumerClient, Credential, Error as ClientError, validate_origin,
    validate_token_audience_for,
};
use subtle::ConstantTimeEq;

const DEFAULT_HTTP_TIMEOUT_SECONDS: u64 = 10;
const MAX_HTTP_TIMEOUT_SECONDS: u64 = 120;
const MIN_OPERATOR_TOKEN_BYTES: usize = 16;
const MIN_OIDC_SECRET_BYTES: usize = 8;
const MAX_SECRET_FILE_BYTES: usize = 4096;
const MAX_ALLOWLIST_FILE_BYTES: u64 = 65536;
const MAX_ALLOWLIST_ENTRIES: usize = 128;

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
    pub oidc: Option<OidcConfig>,
}

/// Operator SSO via a generic OpenID Connect issuer. All-or-nothing with the
/// operator role: SSO is meaningless without management, so boot refuses OIDC
/// without it. The client secret never leaves this process; the browser only
/// follows redirects and receives the standard session cookie.
#[derive(Clone)]
pub struct OidcConfig {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: Vec<u8>,
    pub allowlist: std::collections::BTreeSet<(String, String)>,
    pub redirect_url: String,
    /// Egress proxy for provider traffic. Always `Some` from validated
    /// config (the variable is required); `None` only builds a direct client
    /// for loopback test providers.
    pub proxy_url: Option<String>,
}

impl std::fmt::Debug for OidcConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OidcConfig")
            .field("issuer", &self.issuer)
            .field("client_id", &self.client_id)
            .field("client_secret", &"[REDACTED]")
            .field("allowlist_entries", &self.allowlist.len())
            .field("redirect_url", &self.redirect_url)
            .field("proxy_url", &self.proxy_url)
            .finish()
    }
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
            .field("oidc", &self.oidc)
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
        // OIDC switches are optional as a group: the operator overlay renders an
        // unconfigured switch as an empty value, which disables SSO exactly like an
        // absent variable. Anything else stays strict: control characters refuse.
        let get_oidc_opt = |name: &'static str| match std::env::var(name) {
            Err(std::env::VarError::NotPresent) => Ok(None),
            Err(std::env::VarError::NotUnicode(_)) => Err(ConfigError::Invalid(name)),
            Ok(v) => oidc_optional_env(name, v),
        };

        let listen_raw = get("RATAHQ_SHELL_LISTEN")?;
        let base_url = get("RATAHQ_SHELL_BASE_URL")?;
        let token_audience = get("RATAHQ_SHELL_TOKEN_AUDIENCE")?;
        let credential_path = get("RATAHQ_SHELL_CREDENTIAL")?;
        let management_base_url = get_opt("RATAHQ_SHELL_MANAGEMENT_BASE_URL")?;
        let operator_token_file = get_opt("RATAHQ_SHELL_OPERATOR_TOKEN_FILE")?;
        let contribution_credential_file = get_opt("RATAHQ_SHELL_CONTRIBUTION_CREDENTIAL")?;
        let timeout_raw = get_opt("RATAHQ_SHELL_HTTP_TIMEOUT_SECONDS")?;
        let oidc_issuer = get_oidc_opt("RATAHQ_SHELL_OIDC_ISSUER")?;
        let oidc_client_id = get_oidc_opt("RATAHQ_SHELL_OIDC_CLIENT_ID")?;
        let oidc_secret_file = get_oidc_opt("RATAHQ_SHELL_OIDC_CLIENT_SECRET_FILE")?;
        let oidc_allowlist_file = get_oidc_opt("RATAHQ_SHELL_OIDC_ALLOWLIST_FILE")?;
        let oidc_redirect_url = get_oidc_opt("RATAHQ_SHELL_OIDC_REDIRECT_URL")?;
        let oidc_proxy_url = get_oidc_opt("RATAHQ_SHELL_OIDC_EGRESS_PROXY")?;

        Self::build(
            &listen_raw,
            &base_url,
            &token_audience,
            &credential_path,
            management_base_url.as_deref(),
            operator_token_file.as_deref(),
            contribution_credential_file.as_deref(),
            timeout_raw.as_deref(),
            oidc_issuer.as_deref(),
            oidc_client_id.as_deref(),
            oidc_secret_file.as_deref(),
            oidc_allowlist_file.as_deref(),
            oidc_redirect_url.as_deref(),
            oidc_proxy_url.as_deref(),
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
        oidc_issuer: Option<&str>,
        oidc_client_id: Option<&str>,
        oidc_secret_file: Option<&str>,
        oidc_allowlist_file: Option<&str>,
        oidc_redirect_url: Option<&str>,
        oidc_proxy_url: Option<&str>,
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

        let oidc = build_oidc(
            management_base_url.is_some(),
            oidc_issuer,
            oidc_client_id,
            oidc_secret_file,
            oidc_allowlist_file,
            oidc_redirect_url,
            oidc_proxy_url,
        )?;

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
            oidc,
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

    /// Exchange for browser-supplied consumer assertions. Holds no credential;
    /// each call exchanges the supplied assertion exactly once.
    pub fn assertion_bearer(&self) -> Result<AssertionBearer, ConfigError> {
        AssertionBearer::new(&self.base_url, self.http_timeout)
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
    read_secret_file(
        path,
        "RATAHQ_SHELL_OPERATOR_TOKEN_FILE",
        MIN_OPERATOR_TOKEN_BYTES,
    )
}

/// Read one secret file with the credential-file contract: on unix, refuse a
/// file granting any group or other permission (checked on the opened file so
/// the mode belongs to the bytes actually read), tolerate one trailing
/// newline from `echo secret > file` and nothing else, and bound the length.
/// File contents are never echoed; failures name only the variable.
fn read_secret_file(
    path: &str,
    name: &'static str,
    min_bytes: usize,
) -> Result<Vec<u8>, ConfigError> {
    use std::io::Read as _;
    let file = std::fs::File::open(path).map_err(|_| ConfigError::Invalid(name))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = file
            .metadata()
            .map_err(|_| ConfigError::Invalid(name))?
            .permissions()
            .mode()
            & 0o777;
        if mode & 0o077 != 0 {
            return Err(ConfigError::Invalid(name));
        }
    }
    let mut bytes = Vec::new();
    file.take(u64::try_from(MAX_SECRET_FILE_BYTES + 2).unwrap_or(u64::MAX))
        .read_to_end(&mut bytes)
        .map_err(|_| ConfigError::Invalid(name))?;
    // Over the cap plus one tolerated newline: too long however trimmed.
    if bytes.len() > MAX_SECRET_FILE_BYTES + 1 {
        return Err(ConfigError::Invalid(name));
    }
    let mut trimmed: &[u8] = &bytes;
    if let Some(stripped) = trimmed.strip_suffix(b"\n") {
        trimmed = stripped;
    }
    if let Some(stripped) = trimmed.strip_suffix(b"\r") {
        trimmed = stripped;
    }
    if trimmed.len() < min_bytes || trimmed.len() > MAX_SECRET_FILE_BYTES {
        return Err(ConfigError::Invalid(name));
    }
    Ok(trimmed.to_vec())
}

fn https_url(value: &str, name: &'static str) -> Result<String, ConfigError> {
    let parsed = url::Url::parse(value).map_err(|_| ConfigError::Invalid(name))?;
    if parsed.scheme() != "https"
        || parsed.host_str().is_none_or(str::is_empty)
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(ConfigError::Invalid(name));
    }
    Ok(value.to_owned())
}

/// Proxy URL shape: plain HTTP on the internal network (the proxy terminates
/// nothing; it tunnels), host required, no userinfo, query, fragment, or path.
fn proxy_url(value: &str, name: &'static str) -> Result<String, ConfigError> {
    let parsed = url::Url::parse(value).map_err(|_| ConfigError::Invalid(name))?;
    if parsed.scheme() != "http"
        || parsed.host_str().is_none_or(str::is_empty)
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
        || !matches!(parsed.path(), "" | "/")
    {
        return Err(ConfigError::Invalid(name));
    }
    Ok(value.to_owned())
}

fn opaque_token(value: &str, name: &'static str, max_bytes: usize) -> Result<String, ConfigError> {
    if value.is_empty()
        || value.len() > max_bytes
        || value.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(ConfigError::Invalid(name));
    }
    Ok(value.to_owned())
}

/// Parse the operator allowlist: one `issuer subject` pair per line, `#`
/// comments and blank lines ignored. Every line's issuer must equal the
/// configured issuer exactly (one provider per deployment); anything foreign
/// refuses boot rather than silently never matching.
fn read_allowlist(
    path: &str,
    issuer: &str,
) -> Result<std::collections::BTreeSet<(String, String)>, ConfigError> {
    use std::io::Read as _;
    const NAME: &str = "RATAHQ_SHELL_OIDC_ALLOWLIST_FILE";
    let file = std::fs::File::open(path).map_err(|_| ConfigError::Invalid(NAME))?;
    let mut bytes = Vec::new();
    file.take(MAX_ALLOWLIST_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| ConfigError::Invalid(NAME))?;
    if bytes.len() as u64 > MAX_ALLOWLIST_FILE_BYTES {
        return Err(ConfigError::Invalid(NAME));
    }
    let text = String::from_utf8(bytes).map_err(|_| ConfigError::Invalid(NAME))?;
    let mut entries = std::collections::BTreeSet::new();
    let mut lines = 0_usize;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        lines += 1;
        if lines > MAX_ALLOWLIST_ENTRIES {
            return Err(ConfigError::Invalid(NAME));
        }
        let mut parts = line.split_whitespace();
        let (Some(entry_issuer), Some(subject), None) = (parts.next(), parts.next(), parts.next())
        else {
            return Err(ConfigError::Invalid(NAME));
        };
        if entry_issuer != issuer {
            return Err(ConfigError::Invalid(NAME));
        }
        if subject.is_empty() || subject.len() > 256 {
            return Err(ConfigError::Invalid(NAME));
        }
        entries.insert((entry_issuer.to_owned(), subject.to_owned()));
    }
    if entries.is_empty() {
        return Err(ConfigError::Invalid(NAME));
    }
    Ok(entries)
}

#[allow(clippy::too_many_arguments)]
fn oidc_optional_env(name: &'static str, value: String) -> Result<Option<String>, ConfigError> {
    if value.is_empty() {
        return Ok(None);
    }
    if value.chars().any(char::is_control) {
        return Err(ConfigError::Invalid(name));
    }
    Ok(Some(value))
}

fn build_oidc(
    operator_role: bool,
    issuer: Option<&str>,
    client_id: Option<&str>,
    secret_file: Option<&str>,
    allowlist_file: Option<&str>,
    redirect_url: Option<&str>,
    proxy_url_value: Option<&str>,
) -> Result<Option<OidcConfig>, ConfigError> {
    let present = [
        issuer.is_some(),
        client_id.is_some(),
        secret_file.is_some(),
        allowlist_file.is_some(),
        redirect_url.is_some(),
        proxy_url_value.is_some(),
    ]
    .into_iter()
    .filter(|present| *present)
    .count();
    if present == 0 {
        return Ok(None);
    }
    if present != 6 {
        return Err(ConfigError::Invalid(
            "RATAHQ_SHELL_OIDC_ISSUER, RATAHQ_SHELL_OIDC_CLIENT_ID, RATAHQ_SHELL_OIDC_CLIENT_SECRET_FILE, RATAHQ_SHELL_OIDC_ALLOWLIST_FILE, RATAHQ_SHELL_OIDC_REDIRECT_URL and RATAHQ_SHELL_OIDC_EGRESS_PROXY must be set together",
        ));
    }
    if !operator_role {
        return Err(ConfigError::Invalid(
            "RATAHQ_SHELL_OIDC_* requires the operator role (RATAHQ_SHELL_MANAGEMENT_BASE_URL)",
        ));
    }
    let (
        Some(issuer),
        Some(client_id),
        Some(secret_file),
        Some(allowlist_file),
        Some(redirect_url),
        Some(proxy_url_value),
    ) = (
        issuer,
        client_id,
        secret_file,
        allowlist_file,
        redirect_url,
        proxy_url_value,
    )
    else {
        return Err(ConfigError::Invalid("RATAHQ_SHELL_OIDC_ISSUER"));
    };
    let issuer = https_url(issuer, "RATAHQ_SHELL_OIDC_ISSUER")?;
    let client_id = opaque_token(client_id, "RATAHQ_SHELL_OIDC_CLIENT_ID", 256)?;
    let client_secret = read_secret_file(
        secret_file,
        "RATAHQ_SHELL_OIDC_CLIENT_SECRET_FILE",
        MIN_OIDC_SECRET_BYTES,
    )?;
    let allowlist = read_allowlist(allowlist_file, &issuer)?;
    let redirect_url = https_url(redirect_url, "RATAHQ_SHELL_OIDC_REDIRECT_URL")?;
    let proxy_url = proxy_url(proxy_url_value, "RATAHQ_SHELL_OIDC_EGRESS_PROXY")?;
    Ok(Some(OidcConfig {
        issuer,
        client_id,
        client_secret,
        allowlist,
        redirect_url,
        proxy_url: Some(proxy_url),
    }))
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
            None,
            None,
            None,
            None,
            None,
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
            ShellConfig::build(
                "", "", "", "", None, None, None, None, None, None, None, None, None, None,
            )
            .is_err(),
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
                None,
                None,
                None,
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
                None,
                None,
                None,
                None,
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
                None,
                None,
                None,
                None,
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
                None,
                None,
                None,
                None,
                None,
                None,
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
                None,
                None,
                None,
                None,
                None,
                None,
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
                None,
                None,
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

    struct OidcFiles {
        directory: std::path::PathBuf,
        secret: String,
        allowlist: String,
    }

    impl OidcFiles {
        fn write(secret_body: &[u8], allowlist_body: &str) -> Self {
            let directory = std::env::temp_dir().join(format!(
                "ratahq-shell-oidc-{}-{}",
                std::process::id(),
                generate_idempotency_key().unwrap()
            ));
            std::fs::create_dir(&directory).unwrap();
            let secret_path = directory.join("client-secret");
            std::fs::write(&secret_path, secret_body).unwrap();
            let allowlist_path = directory.join("allowlist");
            std::fs::write(&allowlist_path, allowlist_body).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                for path in [&secret_path, &allowlist_path] {
                    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)).unwrap();
                }
            }
            Self {
                directory,
                secret: secret_path.to_string_lossy().into_owned(),
                allowlist: allowlist_path.to_string_lossy().into_owned(),
            }
        }
    }

    impl Drop for OidcFiles {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.directory);
        }
    }

    const OIDC_ISSUER: &str = "https://issuer.example.test";
    const OIDC_REDIRECT: &str = "https://operator.example.test/operator/oidc/callback";
    const OIDC_PROXY: &str = "http://127.0.0.1:8888";

    fn oidc_allowlist() -> String {
        format!("{OIDC_ISSUER} subject-alice\n{OIDC_ISSUER} subject-bob\n")
    }

    #[allow(clippy::too_many_arguments)]
    fn oidc_build(
        operator_role: bool,
        issuer: Option<&str>,
        client_id: Option<&str>,
        secret_file: Option<&str>,
        allowlist_file: Option<&str>,
        redirect_url: Option<&str>,
        proxy_url: Option<&str>,
    ) -> Result<Option<OidcConfig>, ConfigError> {
        build_oidc(
            operator_role,
            issuer,
            client_id,
            secret_file,
            allowlist_file,
            redirect_url,
            proxy_url,
        )
    }

    #[test]
    fn oidc_absent_by_default() {
        let outcome = oidc_build(true, None, None, None, None, None, None).unwrap();
        assert!(outcome.is_none());
    }

    #[test]
    fn oidc_empty_value_disables_like_absent() {
        let outcome = oidc_optional_env("RATAHQ_SHELL_OIDC_ISSUER", String::new()).unwrap();
        assert!(outcome.is_none());
    }

    #[test]
    fn oidc_control_characters_still_refuse() {
        let outcome = oidc_optional_env("RATAHQ_SHELL_OIDC_ISSUER", "https://x.test\n".to_owned());
        assert!(
            matches!(outcome, Err(ConfigError::Invalid(_))),
            "{outcome:?}"
        );
    }

    #[test]
    fn oidc_partial_config_refuses() {
        let files = OidcFiles::write(b"client-secret-0123456789", &oidc_allowlist());
        let outcome = oidc_build(
            true,
            Some(OIDC_ISSUER),
            Some("client-one"),
            None,
            Some(&files.allowlist),
            Some(OIDC_REDIRECT),
            Some(OIDC_PROXY),
        );
        assert!(
            matches!(outcome, Err(ConfigError::Invalid(_))),
            "{outcome:?}"
        );
    }

    #[test]
    fn oidc_without_operator_role_refuses() {
        let files = OidcFiles::write(b"client-secret-0123456789", &oidc_allowlist());
        let outcome = oidc_build(
            false,
            Some(OIDC_ISSUER),
            Some("client-one"),
            Some(&files.secret),
            Some(&files.allowlist),
            Some(OIDC_REDIRECT),
            Some(OIDC_PROXY),
        );
        assert!(
            matches!(outcome, Err(ConfigError::Invalid(_))),
            "{outcome:?}"
        );
    }

    #[test]
    fn oidc_happy_path_parses() {
        let files = OidcFiles::write(b"client-secret-0123456789", &oidc_allowlist());
        let config = oidc_build(
            true,
            Some(OIDC_ISSUER),
            Some("client-one"),
            Some(&files.secret),
            Some(&files.allowlist),
            Some(OIDC_REDIRECT),
            Some(OIDC_PROXY),
        )
        .unwrap()
        .unwrap();
        assert_eq!(config.issuer, OIDC_ISSUER);
        assert_eq!(config.client_id, "client-one");
        assert_eq!(config.client_secret, b"client-secret-0123456789");
        assert_eq!(config.allowlist.len(), 2);
        assert!(
            config
                .allowlist
                .contains(&(OIDC_ISSUER.to_owned(), "subject-alice".to_owned()))
        );
        assert_eq!(config.redirect_url, OIDC_REDIRECT);
        assert_eq!(config.proxy_url.as_deref(), Some(OIDC_PROXY));
        let debug = format!("{config:?}");
        assert!(!debug.contains("client-secret-0123456789"), "{debug}");
        assert!(debug.contains("[REDACTED]"), "{debug}");
    }

    #[test]
    fn oidc_url_shapes_refuse() {
        let files = OidcFiles::write(b"client-secret-0123456789", &oidc_allowlist());
        for (issuer, redirect, proxy) in [
            ("http://issuer.example.test", OIDC_REDIRECT, OIDC_PROXY),
            (
                "https://issuer.example.test/x?q=1",
                OIDC_REDIRECT,
                OIDC_PROXY,
            ),
            (
                "https://user@issuer.example.test",
                OIDC_REDIRECT,
                OIDC_PROXY,
            ),
            (
                "https://issuer.example.test#frag",
                OIDC_REDIRECT,
                OIDC_PROXY,
            ),
            (
                OIDC_ISSUER,
                "http://operator.example.test/callback",
                OIDC_PROXY,
            ),
            (OIDC_ISSUER, OIDC_REDIRECT, "https://127.0.0.1:8888"),
            (OIDC_ISSUER, OIDC_REDIRECT, "http://127.0.0.1:8888/proxy"),
            (OIDC_ISSUER, OIDC_REDIRECT, "http://user@127.0.0.1:8888"),
            (OIDC_ISSUER, OIDC_REDIRECT, "http://"),
            (OIDC_ISSUER, OIDC_REDIRECT, "not a url"),
        ] {
            let outcome = oidc_build(
                true,
                Some(issuer),
                Some("client-one"),
                Some(&files.secret),
                Some(&files.allowlist),
                Some(redirect),
                Some(proxy),
            );
            assert!(outcome.is_err(), "{issuer} {redirect} {proxy}");
        }
    }

    #[test]
    fn oidc_client_id_and_secret_refuse() {
        let files = OidcFiles::write(b"client-secret-0123456789", &oidc_allowlist());
        for client_id in ["", "has space", "has\ttab", &"x".repeat(257)] {
            let outcome = oidc_build(
                true,
                Some(OIDC_ISSUER),
                Some(client_id),
                Some(&files.secret),
                Some(&files.allowlist),
                Some(OIDC_REDIRECT),
                Some(OIDC_PROXY),
            );
            assert!(outcome.is_err(), "{client_id:?}");
        }
        for secret in ["/nonexistent/secret", ""] {
            let outcome = oidc_build(
                true,
                Some(OIDC_ISSUER),
                Some("client-one"),
                Some(secret),
                Some(&files.allowlist),
                Some(OIDC_REDIRECT),
                Some(OIDC_PROXY),
            );
            assert!(outcome.is_err(), "{secret:?}");
        }
        let short = OidcFiles::write(b"tiny", &oidc_allowlist());
        let outcome = oidc_build(
            true,
            Some(OIDC_ISSUER),
            Some("client-one"),
            Some(&short.secret),
            Some(&short.allowlist),
            Some(OIDC_REDIRECT),
            Some(OIDC_PROXY),
        );
        assert!(outcome.is_err(), "short secret must refuse");
    }

    #[test]
    fn oidc_allowlist_shapes_refuse() {
        let files = OidcFiles::write(b"client-secret-0123456789", &oidc_allowlist());
        let foreign = "https://other.example.test subject-x\n".to_owned();
        let three = format!("{OIDC_ISSUER} subject-x extra\n");
        let one = "subject-only\n".to_owned();
        let oversized = format!("{OIDC_ISSUER} {}\n", "s".repeat(257));
        let mut many = String::new();
        for index in 0..=MAX_ALLOWLIST_ENTRIES {
            use std::fmt::Write as _;
            writeln!(many, "{OIDC_ISSUER} subject-{index}").unwrap();
        }
        for body in [
            "",
            "# only a comment\n",
            foreign.as_str(),
            three.as_str(),
            one.as_str(),
            oversized.as_str(),
            many.as_str(),
        ] {
            let candidate = OidcFiles::write(b"client-secret-0123456789", body);
            let outcome = oidc_build(
                true,
                Some(OIDC_ISSUER),
                Some("client-one"),
                Some(&files.secret),
                Some(&candidate.allowlist),
                Some(OIDC_REDIRECT),
                Some(OIDC_PROXY),
            );
            assert!(outcome.is_err(), "{body:?}");
        }
    }

    #[test]
    fn oidc_allowlist_tolerates_comments_and_blank_lines() {
        let body = format!("# operators\n\n{OIDC_ISSUER} subject-alice\n   \n# end\n");
        let files = OidcFiles::write(b"client-secret-0123456789", &body);
        let config = oidc_build(
            true,
            Some(OIDC_ISSUER),
            Some("client-one"),
            Some(&files.secret),
            Some(&files.allowlist),
            Some(OIDC_REDIRECT),
            Some(OIDC_PROXY),
        )
        .unwrap()
        .unwrap();
        assert_eq!(config.allowlist.len(), 1);
    }
}
