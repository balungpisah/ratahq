//! Startup-frozen process configuration. All values are read once at boot;
//! there is no hot reload. Missing, malformed or contradictory values refuse startup.
//!
//! [`ShellConfig`] holds every setting and has one validator, `ShellConfig::validate`:
//! [`ShellConfig::from_env`] reads the environment into it, tests build it with
//! [`ShellConfig::builder`], and both pass through the same checks.

use std::{net::SocketAddr, path::PathBuf, time::Duration};

use ratahq_consumer_client::{
    AssertionBearer, ConsumerClient, Credential, Error as ClientError, read_bounded,
    refuse_shared_file, validate_origin, validate_token_audience_for,
};
use subtle::ConstantTimeEq;

const DEFAULT_HTTP_TIMEOUT_SECONDS: u64 = 10;
const MAX_HTTP_TIMEOUT_SECONDS: u64 = 120;
const MIN_OPERATOR_TOKEN_BYTES: usize = 16;
const MIN_OIDC_SECRET_BYTES: usize = 8;
const MAX_SECRET_FILE_BYTES: usize = 4096;
const MAX_ALLOWLIST_FILE_BYTES: u64 = 65536;
const MAX_ALLOWLIST_ENTRIES: usize = 128;

const BASE_URL: &str = "RATAHQ_SHELL_BASE_URL";
const TOKEN_AUDIENCE: &str = "RATAHQ_SHELL_TOKEN_AUDIENCE";
const CREDENTIAL: &str = "RATAHQ_SHELL_CREDENTIAL";
const MANAGEMENT_BASE_URL: &str = "RATAHQ_SHELL_MANAGEMENT_BASE_URL";
const OPERATOR_TOKEN_FILE: &str = "RATAHQ_SHELL_OPERATOR_TOKEN_FILE";
const HTTP_TIMEOUT_SECONDS: &str = "RATAHQ_SHELL_HTTP_TIMEOUT_SECONDS";
const EDGE_ROOT: &str = "RATAHQ_EDGE_ROOT";

/// Everything the process needs after successful boot.
pub struct ShellConfig {
    listen: SocketAddr,
    base_url: String,
    token_audience: String,
    credential: Credential,
    management: Option<Management>,
    http_timeout: Duration,
    oidc: Option<OidcConfig>,
    demo_routes: DemoRoutes,
    trusted_proxy: TrustedProxy,
    adjudicator: Option<Credential>,
}

/// The operator role: the management origin and the operator bearer secret exist together.
struct Management {
    base_url: String,
    operator_token: Vec<u8>,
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
            .field(
                "management_base_url",
                &self.management.as_ref().map(|m| &m.base_url),
            )
            .field(
                "operator_token",
                &self.management.as_ref().map(|_| "[REDACTED]"),
            )
            .field("http_timeout", &self.http_timeout)
            .field("oidc", &self.oidc)
            .field("demo_routes", &self.demo_routes)
            .field("trusted_proxy", &self.trusted_proxy)
            .field("adjudicator", &self.adjudicator)
            .finish()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConfigError {
    Missing(&'static str),
    Invalid(&'static str),
    /// Settings that are each valid but contradict each other, or a startup step that failed;
    /// the message is complete as written.
    Refused(&'static str),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Missing(name) => write!(f, "{name} is required"),
            Self::Invalid(name) => write!(f, "{name} is invalid"),
            Self::Refused(message) => f.write_str(message),
        }
    }
}

/// Raw environment values, before validation.
#[derive(Default)]
struct EnvValues {
    listen: String,
    base_url: String,
    token_audience: String,
    credential_path: String,
    management_base_url: Option<String>,
    operator_token_file: Option<String>,
    http_timeout: Option<String>,
    oidc_issuer: Option<String>,
    oidc_client_id: Option<String>,
    oidc_secret_file: Option<String>,
    oidc_allowlist_file: Option<String>,
    oidc_redirect_url: Option<String>,
    oidc_proxy_url: Option<String>,
    demo_routes: Option<String>,
    trusted_proxy: Option<String>,
    adjudicator_file: Option<String>,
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
        // These three distinguish an empty value from an absent one: empty is invalid.
        let get_raw = |name: &'static str| match std::env::var(name) {
            Err(std::env::VarError::NotPresent) => Ok(None),
            Err(std::env::VarError::NotUnicode(_)) => Err(ConfigError::Invalid(name)),
            Ok(v) => Ok(Some(v)),
        };
        Self::from_values(EnvValues {
            listen: get("RATAHQ_SHELL_LISTEN")?,
            base_url: get(BASE_URL)?,
            token_audience: get(TOKEN_AUDIENCE)?,
            credential_path: get(CREDENTIAL)?,
            management_base_url: get_opt(MANAGEMENT_BASE_URL)?,
            operator_token_file: get_opt(OPERATOR_TOKEN_FILE)?,
            http_timeout: get_opt(HTTP_TIMEOUT_SECONDS)?,
            oidc_issuer: get_oidc_opt("RATAHQ_SHELL_OIDC_ISSUER")?,
            oidc_client_id: get_oidc_opt("RATAHQ_SHELL_OIDC_CLIENT_ID")?,
            oidc_secret_file: get_oidc_opt("RATAHQ_SHELL_OIDC_CLIENT_SECRET_FILE")?,
            oidc_allowlist_file: get_oidc_opt("RATAHQ_SHELL_OIDC_ALLOWLIST_FILE")?,
            oidc_redirect_url: get_oidc_opt("RATAHQ_SHELL_OIDC_REDIRECT_URL")?,
            oidc_proxy_url: get_oidc_opt("RATAHQ_SHELL_OIDC_EGRESS_PROXY")?,
            demo_routes: get_raw(DemoRoutes::ENV)?,
            trusted_proxy: get_raw(TrustedProxy::ENV)?,
            adjudicator_file: get_raw(AdjudicatorCredential::ENV)?,
        })
    }

    fn from_values(values: EnvValues) -> Result<Self, ConfigError> {
        let listen: SocketAddr = values
            .listen
            .parse()
            .map_err(|_| ConfigError::Invalid("RATAHQ_SHELL_LISTEN"))?;
        if values.management_base_url.is_some() != values.operator_token_file.is_some() {
            return Err(ConfigError::Invalid(
                "RATAHQ_SHELL_MANAGEMENT_BASE_URL and RATAHQ_SHELL_OPERATOR_TOKEN_FILE must be set together",
            ));
        }
        let http_timeout = match values.http_timeout.as_deref() {
            None => Duration::from_secs(DEFAULT_HTTP_TIMEOUT_SECONDS),
            Some(raw) => Duration::from_secs(
                raw.parse()
                    .map_err(|_| ConfigError::Invalid(HTTP_TIMEOUT_SECONDS))?,
            ),
        };
        let credential = Credential::load(PathBuf::from(&values.credential_path))
            .map_err(|_| ConfigError::Invalid(CREDENTIAL))?;
        let management = match (values.management_base_url, values.operator_token_file) {
            (Some(base_url), Some(token_file)) => Some(Management {
                base_url,
                operator_token: read_secret_file(&token_file, OPERATOR_TOKEN_FILE, 0)?,
            }),
            _ => None,
        };
        let oidc = build_oidc(
            values.oidc_issuer.as_deref(),
            values.oidc_client_id.as_deref(),
            values.oidc_secret_file.as_deref(),
            values.oidc_allowlist_file.as_deref(),
            values.oidc_redirect_url.as_deref(),
            values.oidc_proxy_url.as_deref(),
        )?;
        let config = Self {
            listen,
            base_url: values.base_url,
            token_audience: values.token_audience,
            credential,
            management,
            http_timeout,
            oidc,
            demo_routes: DemoRoutes::parse(values.demo_routes.as_deref())?,
            trusted_proxy: values
                .trusted_proxy
                .as_deref()
                .map_or(Ok(TrustedProxy::None), TrustedProxy::parse)?,
            adjudicator: values
                .adjudicator_file
                .as_deref()
                .map(AdjudicatorCredential::load)
                .transpose()?,
        };
        config.validate()?;
        Ok(config)
    }

    /// Start a configuration for tests and embedders; [`ShellConfigBuilder::build`] runs the
    /// same validator as [`Self::from_env`].
    pub fn builder(
        base_url: impl Into<String>,
        token_audience: impl Into<String>,
        credential: Credential,
    ) -> ShellConfigBuilder {
        ShellConfigBuilder {
            config: Self {
                listen: SocketAddr::from(([127, 0, 0, 1], 8890)),
                base_url: base_url.into(),
                token_audience: token_audience.into(),
                credential,
                management: None,
                http_timeout: Duration::from_secs(DEFAULT_HTTP_TIMEOUT_SECONDS),
                oidc: None,
                demo_routes: DemoRoutes::default(),
                trusted_proxy: TrustedProxy::None,
                adjudicator: None,
            },
        }
    }

    /// Every invariant between settings. The consumer client's own validators decide origins
    /// and audience, so config refuses exactly what `ConsumerClient::new` would and names the
    /// variable that is wrong.
    fn validate(&self) -> Result<(), ConfigError> {
        let base_origin =
            validate_origin(&self.base_url).map_err(|_| ConfigError::Invalid(BASE_URL))?;
        validate_token_audience_for(&base_origin, &self.token_audience)
            .map_err(|_| ConfigError::Invalid(TOKEN_AUDIENCE))?;
        if self.http_timeout.is_zero()
            || self.http_timeout > Duration::from_secs(MAX_HTTP_TIMEOUT_SECONDS)
        {
            return Err(ConfigError::Invalid(HTTP_TIMEOUT_SECONDS));
        }
        let process = self
            .credential
            .public()
            .map_err(|_| ConfigError::Invalid(CREDENTIAL))?;
        if let Some(management) = &self.management {
            // The management client reuses the public token audience, so the management origin
            // must accept it too (an http loopback tunnel may; another https edge may not).
            let origin = validate_origin(&management.base_url)
                .map_err(|_| ConfigError::Invalid(MANAGEMENT_BASE_URL))?;
            validate_token_audience_for(&origin, &self.token_audience)
                .map_err(|_| ConfigError::Invalid(MANAGEMENT_BASE_URL))?;
            if !(MIN_OPERATOR_TOKEN_BYTES..=MAX_SECRET_FILE_BYTES)
                .contains(&management.operator_token.len())
            {
                return Err(ConfigError::Invalid(OPERATOR_TOKEN_FILE));
            }
            // The workbench holds the process credential without the operator bearer.
            if self.demo_routes.is_enabled() {
                return Err(ConfigError::Refused(
                    "RATAHQ_SHELL_DEMO_ROUTES must be disabled when RATAHQ_SHELL_MANAGEMENT_BASE_URL is set",
                ));
            }
        } else {
            if self.oidc.is_some() {
                return Err(ConfigError::Invalid(
                    "RATAHQ_SHELL_OIDC_* requires the operator role (RATAHQ_SHELL_MANAGEMENT_BASE_URL)",
                ));
            }
            if self.adjudicator.is_some() {
                return Err(ConfigError::Refused(
                    "RATAHQ_SHELL_ADJUDICATOR_CREDENTIAL_FILE requires the operator role",
                ));
            }
        }
        if let Some(adjudicator) = &self.adjudicator {
            let public = adjudicator
                .public()
                .map_err(|_| ConfigError::Invalid(AdjudicatorCredential::ENV))?;
            if public.client_id == process.client_id
                || public.verifying_key == process.verifying_key
            {
                return Err(ConfigError::Refused(
                    "RATAHQ_SHELL_ADJUDICATOR_CREDENTIAL_FILE must not be the management credential",
                ));
            }
        }
        Ok(())
    }

    pub fn listen(&self) -> SocketAddr {
        self.listen
    }
    pub fn http_timeout(&self) -> Duration {
        self.http_timeout
    }
    pub fn demo_routes(&self) -> DemoRoutes {
        self.demo_routes
    }
    pub fn trusted_proxy(&self) -> &TrustedProxy {
        &self.trusted_proxy
    }
    pub fn management_enabled(&self) -> bool {
        self.management.is_some()
    }
    pub fn adjudicator_enabled(&self) -> bool {
        self.adjudicator.is_some()
    }

    /// Split into what the running state holds. Only `ShellState::new` calls this, on a
    /// validated config.
    pub(crate) fn into_parts(self) -> Result<ConfigParts, ConfigError> {
        let public = self
            .credential
            .public()
            .map_err(|_| ConfigError::Invalid(CREDENTIAL))?;
        let public_client = ConsumerClient::new(
            &self.base_url,
            Some(&self.token_audience),
            self.credential.clone(),
            self.http_timeout,
        )
        .map_err(|error| client_config_error(&error, BASE_URL))?;
        let assertion_bearer = AssertionBearer::new(&self.base_url, self.http_timeout)
            .map_err(|error| client_config_error(&error, BASE_URL))?;
        let operator = match self.management {
            None => None,
            Some(management) => {
                let client = ConsumerClient::new(
                    &management.base_url,
                    Some(&self.token_audience),
                    self.credential.clone(),
                    self.http_timeout,
                )
                .map_err(|error| client_config_error(&error, MANAGEMENT_BASE_URL))?;
                let adjudicator = match self.adjudicator {
                    None => None,
                    Some(credential) => {
                        let client_id = credential
                            .public()
                            .map_err(|_| ConfigError::Invalid(AdjudicatorCredential::ENV))?
                            .client_id;
                        let client = ConsumerClient::new(
                            &management.base_url,
                            Some(&self.token_audience),
                            credential,
                            self.http_timeout,
                        )
                        .map_err(|error| client_config_error(&error, AdjudicatorCredential::ENV))?;
                        Some((client, client_id))
                    }
                };
                Some(OperatorParts {
                    base_url: management.base_url,
                    operator_token: management.operator_token,
                    client,
                    adjudicator,
                })
            }
        };
        Ok(ConfigParts {
            base_url: self.base_url,
            token_audience: self.token_audience,
            client_id: public.client_id,
            key_id: public.key_id,
            http_timeout: self.http_timeout,
            public_client,
            assertion_bearer,
            operator,
            oidc: self.oidc,
            demo_routes: self.demo_routes,
            trusted_proxy: self.trusted_proxy,
        })
    }
}

/// A validated configuration with its upstream clients built.
pub(crate) struct ConfigParts {
    pub(crate) base_url: String,
    pub(crate) token_audience: String,
    pub(crate) client_id: String,
    pub(crate) key_id: String,
    pub(crate) http_timeout: Duration,
    pub(crate) public_client: ConsumerClient,
    pub(crate) assertion_bearer: AssertionBearer,
    pub(crate) operator: Option<OperatorParts>,
    pub(crate) oidc: Option<OidcConfig>,
    pub(crate) demo_routes: DemoRoutes,
    pub(crate) trusted_proxy: TrustedProxy,
}

pub(crate) struct OperatorParts {
    pub(crate) base_url: String,
    pub(crate) operator_token: Vec<u8>,
    pub(crate) client: ConsumerClient,
    pub(crate) adjudicator: Option<(ConsumerClient, String)>,
}

/// Builds a [`ShellConfig`] in code. Defaults: listen `127.0.0.1:8890`, no operator role,
/// 10 s upstream timeout, no SSO, demo routes enabled, no trusted proxy, no adjudicator.
pub struct ShellConfigBuilder {
    config: ShellConfig,
}

impl ShellConfigBuilder {
    pub fn listen(mut self, listen: SocketAddr) -> Self {
        self.config.listen = listen;
        self
    }
    /// The operator role: the management origin and the operator bearer secret.
    pub fn management(
        mut self,
        base_url: impl Into<String>,
        operator_token: impl Into<Vec<u8>>,
    ) -> Self {
        self.config.management = Some(Management {
            base_url: base_url.into(),
            operator_token: operator_token.into(),
        });
        self
    }
    pub fn http_timeout(mut self, timeout: Duration) -> Self {
        self.config.http_timeout = timeout;
        self
    }
    pub fn oidc(mut self, oidc: OidcConfig) -> Self {
        self.config.oidc = Some(oidc);
        self
    }
    pub fn demo_routes(mut self, demo_routes: DemoRoutes) -> Self {
        self.config.demo_routes = demo_routes;
        self
    }
    pub fn trusted_proxy(mut self, trusted_proxy: TrustedProxy) -> Self {
        self.config.trusted_proxy = trusted_proxy;
        self
    }
    pub fn adjudicator(mut self, credential: Credential) -> Self {
        self.config.adjudicator = Some(credential);
        self
    }
    pub fn build(self) -> Result<ShellConfig, ConfigError> {
        self.config.validate()?;
        Ok(self.config)
    }
}

/// Name the variable a `ConsumerClient::new` refusal is about, instead of blaming the origin for
/// every failure (a bad audience or edge root is not a bad base URL).
fn client_config_error(error: &ClientError, origin_variable: &'static str) -> ConfigError {
    ConfigError::Invalid(match error {
        ClientError::InvalidTokenAudience => TOKEN_AUDIENCE,
        ClientError::InvalidEdgeRoot => EDGE_ROOT,
        _ => origin_variable,
    })
}

/// Whether the unauthenticated `/demo/*` workbench routes (and the workbench document `GET /`)
/// exist in this process. Read from `RATAHQ_SHELL_DEMO_ROUTES`.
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

/// The operator console's identity adjudicator credential, read from
/// `RATAHQ_SHELL_ADJUDICATOR_CREDENTIAL_FILE`. It is a different workload credential from the management credential and
/// must hold only the `identity-adjudication` scope upstream. Unset means the console has no
/// identity section and every `/operator/identity/*` route is `404 not-found`. The file is
/// loaded with the consumer client's owner-only (0600) check.
pub struct AdjudicatorCredential;

impl AdjudicatorCredential {
    pub const ENV: &'static str = "RATAHQ_SHELL_ADJUDICATOR_CREDENTIAL_FILE";

    pub fn load(path: &str) -> Result<Credential, ConfigError> {
        if path.is_empty() || path.chars().any(char::is_control) {
            return Err(ConfigError::Invalid(Self::ENV));
        }
        let credential =
            Credential::load(PathBuf::from(path)).map_err(|_| ConfigError::Invalid(Self::ENV))?;
        credential
            .public()
            .map_err(|_| ConfigError::Invalid(Self::ENV))?;
        Ok(credential)
    }
}

/// The one reverse proxy whose `X-Forwarded-For` the demo rate limiter believes. Read from
/// `RATAHQ_SHELL_TRUSTED_PROXY`.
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
    let file = std::fs::File::open(path).map_err(|_| ConfigError::Invalid(name))?;
    refuse_shared_file(&file).map_err(|_| ConfigError::Invalid(name))?;
    // The cap plus one tolerated newline; anything longer is too long however trimmed.
    let bytes = read_bounded(
        file,
        u64::try_from(MAX_SECRET_FILE_BYTES + 1).unwrap_or(u64::MAX),
    )
    .map_err(|_| ConfigError::Invalid(name))?
    .ok_or(ConfigError::Invalid(name))?;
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
    const NAME: &str = "RATAHQ_SHELL_OIDC_ALLOWLIST_FILE";
    let file = std::fs::File::open(path).map_err(|_| ConfigError::Invalid(NAME))?;
    let bytes = read_bounded(file, MAX_ALLOWLIST_FILE_BYTES)
        .map_err(|_| ConfigError::Invalid(NAME))?
        .ok_or(ConfigError::Invalid(NAME))?;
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
/// stack forbids a hand-written comparison loop, so this shell uses a maintained
/// constant-time primitive. That is not a claim that a timing oracle was observed here.
pub fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.ct_eq(right).into()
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
            ratahq_consumer_client::generate_idempotency_key().unwrap()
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
        let outcome = ShellConfig::from_values(EnvValues {
            listen: "127.0.0.1:8890".to_owned(),
            base_url: base_url.to_owned(),
            token_audience: token_audience.to_owned(),
            credential_path: credential_path.to_string_lossy().into_owned(),
            management_base_url: management_base_url.map(str::to_owned),
            operator_token_file: management_base_url.map(|_| token.clone()),
            demo_routes: management_base_url.map(|_| "disabled".to_owned()),
            ..EnvValues::default()
        });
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

    #[cfg(unix)]
    #[test]
    fn operator_token_file_refuses_group_or_other_access() {
        use std::os::unix::fs::PermissionsExt;
        let directory = std::env::temp_dir().join(format!(
            "ratahq-shell-token-{}-{}",
            std::process::id(),
            ratahq_consumer_client::generate_idempotency_key().unwrap()
        ));
        std::fs::create_dir(&directory).unwrap();
        let token_path = directory.join("operator-token");
        std::fs::write(&token_path, "operator-token-0123456789").unwrap();
        for mode in [0o644, 0o640, 0o604] {
            std::fs::set_permissions(&token_path, std::fs::Permissions::from_mode(mode)).unwrap();
            assert!(
                read_secret_file(token_path.to_str().unwrap(), OPERATOR_TOKEN_FILE, 0).is_err(),
                "mode {mode:03o} must refuse"
            );
        }
        std::fs::set_permissions(&token_path, std::fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(
            read_secret_file(token_path.to_str().unwrap(), OPERATOR_TOKEN_FILE, 0).unwrap(),
            b"operator-token-0123456789"
        );
        std::fs::remove_dir_all(&directory).unwrap();
    }

    #[test]
    fn env_parsing_fails_closed() {
        let values = |overrides: fn(&mut EnvValues)| {
            let mut values = EnvValues {
                listen: "127.0.0.1:8890".to_owned(),
                base_url: "https://ratahq.internal".to_owned(),
                token_audience: "https://ratahq.internal/api/v1/token".to_owned(),
                credential_path: "/nonexistent/cred.json".to_owned(),
                ..EnvValues::default()
            };
            overrides(&mut values);
            ShellConfig::from_values(values)
        };
        assert!(
            ShellConfig::from_values(EnvValues::default()).is_err(),
            "empty listen must fail"
        );
        assert_eq!(
            values(|v| v.management_base_url = Some("http://127.0.0.1:18791".to_owned()))
                .unwrap_err(),
            ConfigError::Invalid(
                "RATAHQ_SHELL_MANAGEMENT_BASE_URL and RATAHQ_SHELL_OPERATOR_TOKEN_FILE must be set together"
            )
        );
        assert!(values(|v| v.operator_token_file = Some("/tmp/token".to_owned())).is_err());
        assert!(values(|v| v.http_timeout = Some("0".to_owned())).is_err());
        assert!(values(|v| v.http_timeout = Some("99999".to_owned())).is_err());
        assert!(values(|v| v.base_url = "http://ratahq.internal".to_owned()).is_err());
    }

    fn built(builder: ShellConfigBuilder) -> Result<(), ConfigError> {
        builder.build().map(|_| ())
    }

    fn builder() -> ShellConfigBuilder {
        ShellConfig::builder(
            "https://ratahq.internal",
            "https://ratahq.internal/api/v1/token",
            Credential::generate("client-one", "key-one").unwrap(),
        )
    }

    #[test]
    fn the_validator_refuses_contradictory_settings() {
        built(builder()).unwrap();
        let operator = || {
            builder()
                .management(
                    "http://127.0.0.1:18791",
                    b"operator-token-0123456789".to_vec(),
                )
                .demo_routes(DemoRoutes::Disabled)
        };
        built(operator()).unwrap();
        assert_eq!(
            built(operator().demo_routes(DemoRoutes::Enabled)),
            Err(ConfigError::Refused(
                "RATAHQ_SHELL_DEMO_ROUTES must be disabled when RATAHQ_SHELL_MANAGEMENT_BASE_URL is set"
            ))
        );
        // The byte floor of the operator secret holds however the secret arrives.
        assert_eq!(
            built(
                builder()
                    .management("http://127.0.0.1:18791", b"too-short".to_vec())
                    .demo_routes(DemoRoutes::Disabled)
            ),
            Err(ConfigError::Invalid(OPERATOR_TOKEN_FILE))
        );
        for timeout in [
            Duration::ZERO,
            Duration::from_secs(MAX_HTTP_TIMEOUT_SECONDS + 1),
        ] {
            assert_eq!(
                built(builder().http_timeout(timeout)),
                Err(ConfigError::Invalid(HTTP_TIMEOUT_SECONDS))
            );
        }
        let adjudicator = Credential::generate("client-adjudicator", "key-adjudicator").unwrap();
        built(operator().adjudicator(adjudicator.clone())).unwrap();
        assert_eq!(
            built(builder().adjudicator(adjudicator)),
            Err(ConfigError::Refused(
                "RATAHQ_SHELL_ADJUDICATOR_CREDENTIAL_FILE requires the operator role"
            ))
        );
        let reused = Credential::generate("client-one", "key-other").unwrap();
        assert_eq!(
            built(operator().adjudicator(reused)),
            Err(ConfigError::Refused(
                "RATAHQ_SHELL_ADJUDICATOR_CREDENTIAL_FILE must not be the management credential"
            ))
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
                ratahq_consumer_client::generate_idempotency_key().unwrap()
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

    #[test]
    fn oidc_absent_by_default() {
        let outcome = build_oidc(None, None, None, None, None, None).unwrap();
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
        let outcome = build_oidc(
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
        let oidc = build_oidc(
            Some(OIDC_ISSUER),
            Some("client-one"),
            Some(&files.secret),
            Some(&files.allowlist),
            Some(OIDC_REDIRECT),
            Some(OIDC_PROXY),
        )
        .unwrap()
        .unwrap();
        let outcome = built(builder().oidc(oidc));
        assert!(
            matches!(outcome, Err(ConfigError::Invalid(_))),
            "{outcome:?}"
        );
    }
    #[test]
    fn oidc_happy_path_parses() {
        let files = OidcFiles::write(b"client-secret-0123456789", &oidc_allowlist());
        let config = build_oidc(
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
            let outcome = build_oidc(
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
            let outcome = build_oidc(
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
            let outcome = build_oidc(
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
        let outcome = build_oidc(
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
            let outcome = build_oidc(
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
        let config = build_oidc(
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
