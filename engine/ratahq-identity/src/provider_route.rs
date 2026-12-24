//! Per-application provider trust material (`docs/plans/end-person-authentication.md` §2).
//!
//! A [`ProviderRoute`] is what a tenant administrator registers for one of its own
//! applications: the exact OIDC issuer, the client id, the exact redirect URI, the namespace
//! the route's logins land in, and a versioned set of pinned verification keys. ID tokens are
//! verified offline against exactly these keys by [`crate::provider_verify`]; nothing here
//! fetches anything. A new key becomes usable only through a journalled key-set version
//! advance: by the tenant administrator, or by the service from the key-set address the
//! administrator registered with the route ([`crate::provider_keys`]).
//!
//! The namespace is the route's own and is confined to the `application` or `tenant` scope.
//! Provider-public and pairwise-sector namespaces span tenants, so a tenant administrator can
//! never declare one.
//!
//! [`ProviderRouteConfig`] is caller-constructible and deserializable: it is not in a mint
//! position. It becomes a usable
//! route only through the register's tenant-checked registration.

use std::collections::BTreeSet;

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    domain::{
        ApplicationId, ExternalPrincipalRef, NamespaceScopeId, NamespaceScopeKind,
        NamespaceVersion, ProviderIssuer, ProviderRouteId, ProviderSubject, TenantId,
    },
    error::IdentityError,
    provider_keys::{
        DroppedProviderKey, KEY_SET_CONFIRMATION_SECONDS, KEY_SET_MAX_AGE_SECONDS,
        ProviderKeyRefresh, ProviderKeySource,
    },
};

/// The provider kind every route login records. Routes speak OpenID Connect only.
pub const ROUTE_PROVIDER_KIND: &str = "oidc";
/// Upper bound on pinned keys per key-set version.
pub const MAX_ROUTE_KEYS: usize = 8;
/// Upper bound on issuer, client id, redirect URI and key id lengths.
pub const MAX_ROUTE_TEXT_BYTES: usize = 255;
/// Smallest accepted RSA modulus.
pub const MIN_RSA_MODULUS_BITS: usize = 2048;

/// One pinned verification key, in JWK member names. The JWS algorithm is implied by the key
/// type — `EdDSA` for `OKP`/`Ed25519`, `RS256` for `RSA` — so no token header can choose a
/// different algorithm for a pinned key.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "kty")]
pub enum PinnedKey {
    #[serde(rename = "OKP")]
    Okp { kid: String, crv: String, x: String },
    #[serde(rename = "RSA")]
    Rsa { kid: String, n: String, e: String },
}

/// The JWS algorithm a pinned key verifies.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum RouteAlgorithm {
    EdDsa,
    Rs256,
}

impl RouteAlgorithm {
    pub fn jws_name(self) -> &'static str {
        match self {
            Self::EdDsa => "EdDSA",
            Self::Rs256 => "RS256",
        }
    }
}

impl PinnedKey {
    pub fn kid(&self) -> &str {
        match self {
            Self::Okp { kid, .. } | Self::Rsa { kid, .. } => kid,
        }
    }

    pub fn algorithm(&self) -> RouteAlgorithm {
        match self {
            Self::Okp { .. } => RouteAlgorithm::EdDsa,
            Self::Rsa { .. } => RouteAlgorithm::Rs256,
        }
    }

    /// SHA-256 of the key itself: neither its id nor, for RSA, the exponent tells two apart.
    pub(crate) fn digest(&self) -> Result<String, IdentityError> {
        let (kind, bytes) = match self {
            Self::Okp { x, .. } => ("ed25519:", decode_b64url("x", x)?),
            Self::Rsa { n, .. } => ("rsa:", decode_b64url("n", n)?),
        };
        Ok(hex::encode(
            Sha256::new()
                .chain_update(kind)
                .chain_update(bytes)
                .finalize(),
        ))
    }

    pub(crate) fn validate(&self) -> Result<(), IdentityError> {
        validate_text("key id", self.kid())?;
        match self {
            Self::Okp { crv, x, .. } => {
                if crv != "Ed25519" {
                    return refuse("only the Ed25519 OKP curve is accepted");
                }
                let bytes = decode_b64url("x", x)?;
                let bytes: [u8; 32] = bytes
                    .try_into()
                    .map_err(|_| route_error("an Ed25519 key must be exactly 32 bytes"))?;
                ed25519_dalek::VerifyingKey::from_bytes(&bytes)
                    .map_err(|_| route_error("the Ed25519 key is not a valid curve point"))?;
            }
            Self::Rsa { n, e, .. } => {
                let modulus = decode_b64url("n", n)?;
                if modulus.first() == Some(&0) {
                    return refuse("the RSA modulus has a leading zero byte");
                }
                if modulus.len() * 8 < MIN_RSA_MODULUS_BITS {
                    return refuse("the RSA modulus is shorter than 2048 bits");
                }
                let exponent = decode_b64url("e", e)?;
                if exponent.is_empty()
                    || exponent.len() > 4
                    || exponent.first() == Some(&0)
                    || exponent.last().is_some_and(|byte| byte % 2 == 0)
                    || (exponent.len() == 1 && exponent[0] < 3)
                {
                    return refuse("the RSA public exponent is not an odd value of at least 3");
                }
            }
        }
        Ok(())
    }
}

/// How the service authenticates itself to the provider's token endpoint, in the names OpenID
/// Connect registers for `token_endpoint_auth_method`.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TokenEndpointAuthMethod {
    /// A public client: PKCE only (default).
    #[default]
    None,
    /// The client id and the custody-held client secret in the `Authorization` header.
    ClientSecretBasic,
}

impl TokenEndpointAuthMethod {
    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }
}

/// A tenant administrator's declaration of one route. Plain configuration, not a mint.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderRouteConfig {
    pub route: ProviderRouteId,
    pub application: ApplicationId,
    /// The exact `iss` value, compared byte for byte.
    pub issuer: String,
    /// The exact `aud` (and `azp`, when present) value.
    pub client_id: String,
    /// The exact registered redirect URI the code flow binds (enforced at code exchange).
    pub redirect_uri: String,
    /// The provider's authorization endpoint the browser is sent to.
    pub authorization_endpoint: String,
    /// The provider's token endpoint. With the key-set address, the only URL the service ever
    /// sends a request to for this route; nothing from a request selects or alters it.
    pub token_endpoint: String,
    /// `application` or `tenant`. Cross-tenant namespaces are refused.
    pub namespace_scope_kind: NamespaceScopeKind,
    /// Canonicalization version of `sub` within the route's namespace.
    pub namespace_version: NamespaceVersion,
    pub keys: Vec<PinnedKey>,
    /// Where the service refreshes the keys itself. Without one, only the administrator
    /// replaces them and they carry no time limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_source: Option<ProviderKeySource>,
    #[serde(default, skip_serializing_if = "TokenEndpointAuthMethod::is_none")]
    pub token_endpoint_auth_method: TokenEndpointAuthMethod,
}

/// Whether a provider route is owned by an application (scoped to that application's local
/// sign-ins; never authorizes a RataHQ-level claim ceremony) or is a RataHQ-core route
/// (authenticates the human at the RataHQ level, enabling independent membership claiming).
#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize,
)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderScope {
    /// Application-owned OIDC route (default).
    #[default]
    Application,
    /// RataHQ-core OIDC route.
    #[serde(rename = "ratahq-core")]
    RataHqCore,
}

impl ProviderScope {
    pub fn as_token(self) -> &'static str {
        match self {
            Self::Application => "application",
            Self::RataHqCore => "ratahq-core",
        }
    }

    pub fn is_application(&self) -> bool {
        matches!(self, Self::Application)
    }

    pub fn is_ratahq_core(self) -> bool {
        matches!(self, Self::RataHqCore)
    }
}

/// The exact route a sign-in method or a session was made through, within its membership's
/// application, and that route's scope. Recorded when the token is verified, never inferred
/// later: a record without one is not known to have used any route.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignInRoute {
    pub route: ProviderRouteId,
    pub scope: ProviderScope,
}

/// A registered, validated route. Fields are private, it has no public constructor and it
/// does not derive `Deserialize`; rehydration goes through the crate-private
/// `StoredProviderRoute` and revalidates every field.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ProviderRoute {
    route: ProviderRouteId,
    application: ApplicationId,
    tenant: TenantId,
    issuer: String,
    client_id: String,
    redirect_uri: String,
    authorization_endpoint: String,
    token_endpoint: String,
    namespace_scope_kind: NamespaceScopeKind,
    namespace_version: NamespaceVersion,
    canonical_issuer: ProviderIssuer,
    key_set_version: u64,
    keys: Vec<PinnedKey>,
    withdrawn: bool,
    #[serde(default, skip_serializing_if = "ProviderScope::is_application")]
    scope: ProviderScope,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    key_source: Option<ProviderKeySource>,
    #[serde(default, skip_serializing_if = "TokenEndpointAuthMethod::is_none")]
    token_endpoint_auth_method: TokenEndpointAuthMethod,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    dropped_keys: Vec<DroppedProviderKey>,
}

/// Crate-private deserialization mirror of [`ProviderRoute`] for store rehydration only.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StoredProviderRoute {
    route: ProviderRouteId,
    application: ApplicationId,
    tenant: TenantId,
    issuer: String,
    client_id: String,
    redirect_uri: String,
    authorization_endpoint: String,
    token_endpoint: String,
    namespace_scope_kind: NamespaceScopeKind,
    namespace_version: NamespaceVersion,
    canonical_issuer: ProviderIssuer,
    key_set_version: u64,
    keys: Vec<PinnedKey>,
    withdrawn: bool,
    #[serde(default)]
    scope: ProviderScope,
    #[serde(default)]
    key_source: Option<ProviderKeySource>,
    #[serde(default)]
    token_endpoint_auth_method: TokenEndpointAuthMethod,
    #[serde(default)]
    dropped_keys: Vec<DroppedProviderKey>,
}

impl StoredProviderRoute {
    /// Rebuild through the same validation as registration, then check the stored derived
    /// issuer key and version against what the declaration implies.
    pub(crate) fn into_route(self) -> Result<ProviderRoute, IdentityError> {
        let mut route = ProviderRoute::from_config_with_scope(
            ProviderRouteConfig {
                route: self.route,
                application: self.application,
                issuer: self.issuer,
                client_id: self.client_id,
                redirect_uri: self.redirect_uri,
                authorization_endpoint: self.authorization_endpoint,
                token_endpoint: self.token_endpoint,
                namespace_scope_kind: self.namespace_scope_kind,
                namespace_version: self.namespace_version,
                keys: self.keys,
                key_source: self.key_source,
                token_endpoint_auth_method: self.token_endpoint_auth_method,
            },
            self.tenant,
            self.scope,
        )?;
        if route.canonical_issuer != self.canonical_issuer || self.key_set_version == 0 {
            return refuse("stored route does not match its own declaration");
        }
        route.key_set_version = self.key_set_version;
        route.withdrawn = self.withdrawn;
        let pinned = digests(&route.keys)?;
        if self.dropped_keys.iter().any(|dropped| {
            route.key_source.is_none()
                || validate_text("key id", &dropped.kid).is_err()
                || dropped.digest.len() != 64
                || !dropped
                    .digest
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
                || pinned.contains(&dropped.digest)
        }) {
            return refuse("stored route has an invalid dropped key");
        }
        route.dropped_keys = self.dropped_keys;
        Ok(route)
    }
}

impl ProviderRoute {
    pub(crate) fn from_config(
        config: ProviderRouteConfig,
        tenant: TenantId,
    ) -> Result<Self, IdentityError> {
        Self::from_config_with_scope(config, tenant, ProviderScope::Application)
    }

    pub(crate) fn from_config_with_scope(
        config: ProviderRouteConfig,
        tenant: TenantId,
        scope: ProviderScope,
    ) -> Result<Self, IdentityError> {
        validate_url("issuer", &config.issuer, false)?;
        validate_text("client id", &config.client_id)?;
        validate_url("redirect URI", &config.redirect_uri, true)?;
        validate_url(
            "authorization endpoint",
            &config.authorization_endpoint,
            true,
        )?;
        validate_url("token endpoint", &config.token_endpoint, true)?;
        if !matches!(
            config.namespace_scope_kind,
            NamespaceScopeKind::Application | NamespaceScopeKind::Tenant
        ) {
            return refuse("a route namespace must be application- or tenant-scoped");
        }
        validate_keys(&config.keys)?;
        if let Some(source) = &config.key_source {
            validate_url("key-set address", &source.jwks_uri, true)?;
        }
        let canonical_issuer = derived_issuer(&config.issuer)?;
        Ok(Self {
            route: config.route,
            application: config.application,
            tenant,
            issuer: config.issuer,
            client_id: config.client_id,
            redirect_uri: config.redirect_uri,
            authorization_endpoint: config.authorization_endpoint,
            token_endpoint: config.token_endpoint,
            namespace_scope_kind: config.namespace_scope_kind,
            namespace_version: config.namespace_version,
            canonical_issuer,
            key_set_version: 1,
            keys: config.keys,
            withdrawn: false,
            scope,
            key_source: config.key_source,
            token_endpoint_auth_method: config.token_endpoint_auth_method,
            dropped_keys: Vec::new(),
        })
    }

    pub(crate) fn registry_key(application: &ApplicationId, route: &ProviderRouteId) -> String {
        format!("{application}|{route}")
    }

    pub fn scope(&self) -> ProviderScope {
        self.scope
    }

    pub fn is_ratahq_core(&self) -> bool {
        self.scope.is_ratahq_core()
    }

    /// What a login verified by this route records on the sign-in method and the session.
    pub(crate) fn sign_in_route(&self) -> SignInRoute {
        SignInRoute {
            route: self.route.clone(),
            scope: self.scope,
        }
    }

    pub fn route(&self) -> &ProviderRouteId {
        &self.route
    }

    pub fn application(&self) -> &ApplicationId {
        &self.application
    }

    pub fn tenant(&self) -> &TenantId {
        &self.tenant
    }

    pub fn issuer(&self) -> &str {
        &self.issuer
    }

    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    pub fn redirect_uri(&self) -> &str {
        &self.redirect_uri
    }

    pub fn authorization_endpoint(&self) -> &str {
        &self.authorization_endpoint
    }

    pub fn token_endpoint(&self) -> &str {
        &self.token_endpoint
    }

    pub fn token_endpoint_auth_method(&self) -> TokenEndpointAuthMethod {
        self.token_endpoint_auth_method
    }

    pub fn namespace_scope_kind(&self) -> NamespaceScopeKind {
        self.namespace_scope_kind
    }

    pub fn namespace_version(&self) -> &NamespaceVersion {
        &self.namespace_version
    }

    /// `oidc-<sha256(issuer)>`: the exact issuer as a canonical key component.
    pub fn canonical_issuer(&self) -> &ProviderIssuer {
        &self.canonical_issuer
    }

    pub fn key_set_version(&self) -> u64 {
        self.key_set_version
    }

    pub fn keys(&self) -> &[PinnedKey] {
        &self.keys
    }

    pub fn key_ids(&self) -> Vec<String> {
        self.keys.iter().map(|key| key.kid().to_owned()).collect()
    }

    /// The ids of the keys an administrator dropped and no refresh takes over again.
    pub fn dropped_key_ids(&self) -> Vec<String> {
        self.dropped_keys
            .iter()
            .map(|dropped| dropped.kid.clone())
            .collect()
    }

    pub fn is_withdrawn(&self) -> bool {
        self.withdrawn
    }

    /// The provider's key-set address, when the service refreshes this route's keys.
    pub fn jwks_uri(&self) -> Option<&str> {
        self.key_source
            .as_ref()
            .map(|source| source.jwks_uri.as_str())
    }

    /// When the current keys stop being accepted unless the provider confirms them again.
    pub fn keys_valid_until(&self) -> Option<u64> {
        self.key_source
            .as_ref()
            .map(|source| source.keys_valid_until)
    }

    pub fn keys_expired(&self, now: u64) -> bool {
        self.keys_valid_until().is_some_and(|limit| now >= limit)
    }

    pub(crate) fn same_keys(&self, keys: &[PinnedKey]) -> bool {
        keys.len() == self.keys.len() && keys.iter().all(|key| self.keys.contains(key))
    }

    /// What a refresh with these published keys comes to when it has nothing to record.
    pub fn refresh_without_change(
        &self,
        keys: &[PinnedKey],
        now: u64,
    ) -> Option<ProviderKeyRefresh> {
        let (refresh, skipped) = self.clone().refresh(keys.to_vec(), now).ok()?;
        (skipped.is_empty() && !refresh.changes_route()).then_some(refresh)
    }

    /// Leave out the published keys an administrator dropped, by the key itself or by an id
    /// that no administrator has given to another key since.
    /// Returns the ids skipped for the first time since they were dropped.
    fn skip_dropped(&mut self, keys: &mut Vec<PinnedKey>) -> Result<Vec<String>, IdentityError> {
        let mut first_skipped = Vec::new();
        let mut usable = Vec::with_capacity(keys.len());
        for key in keys.drain(..) {
            let digest = key.digest()?;
            let mut skip = false;
            for dropped in &mut self.dropped_keys {
                if dropped.digest == digest || (dropped.id_refused && dropped.kid == key.kid()) {
                    skip = true;
                    if !dropped.skipped {
                        dropped.skipped = true;
                        first_skipped.push(key.kid().to_owned());
                    }
                }
            }
            if !skip {
                usable.push(key);
            }
        }
        first_skipped.dedup();
        *keys = usable;
        Ok(first_skipped)
    }

    /// Whether these published keys are the current ones and were confirmed recently.
    fn keys_recently_confirmed(&self, keys: &[PinnedKey], now: u64) -> bool {
        self.keys_valid_until().is_some_and(|limit| {
            let confirmed_at = limit.saturating_sub(KEY_SET_MAX_AGE_SECONDS);
            now.saturating_sub(confirmed_at) < KEY_SET_CONFIRMATION_SECONDS
        }) && self.same_keys(keys)
    }

    /// Take over the keys the provider published at the registered address, without those an
    /// administrator dropped. Also returns the published ids skipped for the first time.
    pub(crate) fn refresh(
        &mut self,
        mut keys: Vec<PinnedKey>,
        now: u64,
    ) -> Result<(ProviderKeyRefresh, Vec<String>), IdentityError> {
        if self.key_source.is_none() {
            return Err(IdentityError::ProviderRouteConflict {
                reason: "the route has no key-set address to refresh from",
            });
        }
        if self.withdrawn {
            return Err(IdentityError::ProviderRouteConflict {
                reason: "a withdrawn route cannot refresh keys",
            });
        }
        validate_keys(&keys)?;
        let skipped = self.skip_dropped(&mut keys)?;
        let refresh = if keys.is_empty() {
            ProviderKeyRefresh::OnlyDropped
        } else if self.keys_recently_confirmed(&keys, now) {
            ProviderKeyRefresh::Unchanged
        } else if self.same_keys(&keys) {
            self.extend_keys(now)?;
            ProviderKeyRefresh::Confirmed
        } else {
            let key_set_version = self.replace_keys(keys, now)?;
            ProviderKeyRefresh::Changed { key_set_version }
        };
        Ok((refresh, skipped))
    }

    /// Start a new time limit at `now`, for a route whose keys carry one.
    fn extend_keys(&mut self, now: u64) -> Result<(), IdentityError> {
        if let Some(source) = &mut self.key_source {
            source.keys_valid_until = now
                .checked_add(KEY_SET_MAX_AGE_SECONDS)
                .ok_or_else(|| route_error("the key time limit is out of range"))?;
        }
        Ok(())
    }

    /// Set the keys an administrator chose. On a refreshed route the current keys they left out
    /// are dropped, a dropped key they set is usable again, and so is the id of a dropped key
    /// they gave to another key.
    pub(crate) fn rotate(&mut self, keys: Vec<PinnedKey>, now: u64) -> Result<u64, IdentityError> {
        if self.withdrawn {
            return Err(IdentityError::ProviderRouteConflict {
                reason: "a withdrawn route cannot rotate keys",
            });
        }
        validate_keys(&keys)?;
        // On a refreshed route, setting the same keys confirms them and starts a new limit.
        if self.key_source.is_none() && keys == self.keys {
            return Err(IdentityError::ProviderRouteConflict {
                reason: "the new key set equals the current one",
            });
        }
        let mut dropped_keys = self.dropped_keys.clone();
        if self.key_source.is_some() {
            let chosen = digests(&keys)?;
            let id_chosen = |kid: &str| keys.iter().any(|key| key.kid() == kid);
            dropped_keys.retain(|dropped| !chosen.contains(&dropped.digest));
            for dropped in &mut dropped_keys {
                dropped.id_refused &= !id_chosen(&dropped.kid);
            }
            for key in &self.keys {
                let digest = key.digest()?;
                if !chosen.contains(&digest) {
                    dropped_keys.push(DroppedProviderKey {
                        kid: key.kid().to_owned(),
                        digest,
                        id_refused: !id_chosen(key.kid()),
                        skipped: false,
                    });
                }
            }
        }
        let version = self.replace_keys(keys, now)?;
        self.dropped_keys = dropped_keys;
        Ok(version)
    }

    fn replace_keys(&mut self, keys: Vec<PinnedKey>, now: u64) -> Result<u64, IdentityError> {
        let next =
            self.key_set_version
                .checked_add(1)
                .ok_or(IdentityError::OrdinalCeilingReached {
                    counter: "key-set-version",
                })?;
        self.extend_keys(now)?;
        self.keys = keys;
        self.key_set_version = next;
        Ok(next)
    }

    pub(crate) fn withdraw(&mut self) -> Result<(), IdentityError> {
        if self.withdrawn {
            return Err(IdentityError::ProviderRouteConflict {
                reason: "the route is already withdrawn",
            });
        }
        self.withdrawn = true;
        Ok(())
    }

    /// The canonical external key a verified `sub` reserves under this route.
    pub(crate) fn principal(
        &self,
        subject: ProviderSubject,
    ) -> Result<ExternalPrincipalRef, IdentityError> {
        let scope = match self.namespace_scope_kind {
            NamespaceScopeKind::Tenant => NamespaceScopeId::new(self.tenant.as_str())?,
            _ => NamespaceScopeId::new(self.application.as_str())?,
        };
        ExternalPrincipalRef::from_route(
            self.canonical_issuer.clone(),
            self.namespace_scope_kind,
            scope,
            subject,
            self.namespace_version.clone(),
        )
    }
}

fn route_error(reason: &str) -> IdentityError {
    IdentityError::ProviderRouteRefused {
        reason: reason.to_owned(),
    }
}

fn refuse<T>(reason: &str) -> Result<T, IdentityError> {
    Err(route_error(reason))
}

fn digests(keys: &[PinnedKey]) -> Result<BTreeSet<String>, IdentityError> {
    keys.iter().map(PinnedKey::digest).collect()
}

fn derived_issuer(issuer: &str) -> Result<ProviderIssuer, IdentityError> {
    let digest = Sha256::digest(issuer.as_bytes());
    ProviderIssuer::new(format!("oidc-{}", hex::encode(digest)))
}

fn decode_b64url(field: &str, value: &str) -> Result<Vec<u8>, IdentityError> {
    if value.is_empty() || value.len() > 2048 {
        return Err(route_error(&format!("key member {field} is out of bounds")));
    }
    URL_SAFE_NO_PAD
        .decode(value)
        .map_err(|_| route_error(&format!("key member {field} is not unpadded base64url")))
}

fn validate_text(field: &str, value: &str) -> Result<(), IdentityError> {
    if value.is_empty()
        || value.len() > MAX_ROUTE_TEXT_BYTES
        || !value.bytes().all(|byte| byte.is_ascii_graphic())
    {
        return Err(route_error(&format!(
            "{field} must be 1..=255 visible ASCII bytes"
        )));
    }
    Ok(())
}

/// `https`, or `http` only on a loopback host (the local test issuer). No userinfo, query or
/// fragment; the issuer additionally carries no path query semantics beyond exact equality.
/// Whether loopback `http` provider URLs are accepted. Only this crate's own tests and
/// builds with the `loopback-routes` feature (development, the local test IdP) accept them;
/// `scripts/security/check_release_features.py` refuses the feature in release graphs.
pub const LOOPBACK_ROUTES_ALLOWED: bool = cfg!(any(test, feature = "loopback-routes"));

/// Whether an IP address is public unicast: not loopback, private, link-local, unique-local,
/// shared (CGNAT), documentation, benchmarking, unspecified, broadcast or multicast. The
/// service only ever sends a request to a public address.
pub fn is_public_ip(address: std::net::IpAddr) -> bool {
    match address.to_canonical() {
        std::net::IpAddr::V4(v4) => {
            let [a, b, c, _] = v4.octets();
            !(v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || v4.is_documentation()
                || a == 0
                || (a == 100 && (64..=127).contains(&b))
                || (a == 192 && b == 0 && c == 0)
                || (a == 198 && (18..=19).contains(&b))
                || a >= 240)
        }
        std::net::IpAddr::V6(v6) => {
            let segments = v6.segments();
            let first = segments[0];
            // Transition and translation ranges are refused outright: each embeds or relays
            // to an IPv4 destination (possibly private) that the IPv4 rules would otherwise
            // never see. IPv4-mapped addresses were already folded to IPv4 above.
            let ipv4_compatible = segments[..6].iter().all(|segment| *segment == 0);
            let nat64 = (first == 0x0064 && segments[1] == 0xff9b)
                && (segments[2..6].iter().all(|segment| *segment == 0) || segments[2] == 0x0001);
            let six_to_four = first == 0x2002;
            let teredo = first == 0x2001 && segments[1] == 0x0000;
            !(v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || ipv4_compatible
                || nat64
                || six_to_four
                || teredo
                || (first & 0xfe00) == 0xfc00
                || (first & 0xffc0) == 0xfe80
                || (first & 0xffc0) == 0xfec0
                || first == 0x2001 && segments[1] == 0x0db8)
        }
    }
}

fn validate_url(field: &str, value: &str, path_required: bool) -> Result<(), IdentityError> {
    validate_url_with(field, value, path_required, LOOPBACK_ROUTES_ALLOWED)
}

fn validate_url_with(
    field: &str,
    value: &str,
    path_required: bool,
    loopback_allowed: bool,
) -> Result<(), IdentityError> {
    validate_text(field, value)?;
    let parsed =
        url::Url::parse(value).map_err(|_| route_error(&format!("{field} is not a URL")))?;
    let loopback = matches!(
        parsed.host(),
        Some(url::Host::Domain("localhost"))
            | Some(url::Host::Ipv4(std::net::Ipv4Addr::LOCALHOST))
            | Some(url::Host::Ipv6(std::net::Ipv6Addr::LOCALHOST))
    );
    match parsed.scheme() {
        "https" if !loopback || loopback_allowed => {}
        "http" if loopback && loopback_allowed => {}
        _ => {
            return Err(route_error(&format!(
                "{field} must use https on a public host"
            )));
        }
    }
    // An IP-literal host must be public unicast, except loopback where development allows it.
    let literal = match parsed.host() {
        Some(url::Host::Ipv4(v4)) => Some(std::net::IpAddr::V4(v4)),
        Some(url::Host::Ipv6(v6)) => Some(std::net::IpAddr::V6(v6)),
        _ => None,
    };
    if let Some(address) = literal
        && !is_public_ip(address)
        && !(loopback && loopback_allowed)
    {
        return Err(route_error(&format!(
            "{field} must not name a non-public address"
        )));
    }
    if parsed.host().is_none()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(route_error(&format!(
            "{field} must have a host and no userinfo, query or fragment"
        )));
    }
    if path_required && parsed.path() == "/" {
        return Err(route_error(&format!("{field} must name an exact path")));
    }
    Ok(())
}

pub(crate) fn validate_keys(keys: &[PinnedKey]) -> Result<(), IdentityError> {
    if keys.is_empty() || keys.len() > MAX_ROUTE_KEYS {
        return refuse("a key set holds 1..=8 pinned keys");
    }
    let mut kids = BTreeSet::new();
    for key in keys {
        key.validate()?;
        if !kids.insert(key.kid()) {
            return refuse("key ids must be unique within a key set");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn ed_key(kid: &str) -> PinnedKey {
        let signing = ed25519_dalek::SigningKey::from_bytes(&[9_u8; 32]);
        PinnedKey::Okp {
            kid: kid.to_owned(),
            crv: "Ed25519".to_owned(),
            x: URL_SAFE_NO_PAD.encode(signing.verifying_key().as_bytes()),
        }
    }

    fn config() -> ProviderRouteConfig {
        ProviderRouteConfig {
            route: ProviderRouteId::new("primary").unwrap(),
            application: ApplicationId::new("app-one").unwrap(),
            issuer: "https://issuer.example".to_owned(),
            client_id: "client-1".to_owned(),
            redirect_uri: "https://app.example/me/callback".to_owned(),
            authorization_endpoint: "https://issuer.example/authorize".to_owned(),
            token_endpoint: "https://issuer.example/token".to_owned(),
            namespace_scope_kind: NamespaceScopeKind::Application,
            namespace_version: NamespaceVersion::new("v1").unwrap(),
            keys: vec![ed_key("k1")],
            key_source: None,
            token_endpoint_auth_method: TokenEndpointAuthMethod::None,
        }
    }

    fn tenant() -> TenantId {
        TenantId::new("tenant-one").unwrap()
    }

    fn refused(config: ProviderRouteConfig) -> bool {
        matches!(
            ProviderRoute::from_config(config, tenant()),
            Err(IdentityError::ProviderRouteRefused { .. })
        )
    }

    #[test]
    fn a_valid_declaration_registers_at_key_set_version_one() {
        let route = ProviderRoute::from_config(config(), tenant()).unwrap();
        assert_eq!(route.key_set_version(), 1);
        assert!(route.canonical_issuer().as_str().starts_with("oidc-"));
        assert_eq!(route.key_ids(), vec!["k1".to_owned()]);
    }

    #[test]
    fn the_token_endpoint_method_is_stored_only_when_it_is_not_the_default() {
        let public = ProviderRoute::from_config(config(), tenant()).unwrap();
        let stored = serde_json::to_value(&public).unwrap();
        assert!(stored.get("token_endpoint_auth_method").is_none());
        let mut declared = config();
        declared.token_endpoint_auth_method = TokenEndpointAuthMethod::ClientSecretBasic;
        let confidential = ProviderRoute::from_config(declared, tenant()).unwrap();
        let stored = serde_json::to_value(&confidential).unwrap();
        assert_eq!(stored["token_endpoint_auth_method"], "client_secret_basic");
        let restored: StoredProviderRoute = serde_json::from_value(stored).unwrap();
        assert_eq!(restored.into_route().unwrap(), confidential);
    }

    #[test]
    fn cross_tenant_namespaces_are_refused() {
        for kind in [
            NamespaceScopeKind::ProviderPublic,
            NamespaceScopeKind::PairwiseSector,
        ] {
            let mut declared = config();
            declared.namespace_scope_kind = kind;
            assert!(refused(declared), "{kind:?}");
        }
    }

    #[test]
    fn insecure_or_ambiguous_urls_are_refused() {
        for issuer in [
            "http://issuer.example",
            "https://user@issuer.example",
            "https://issuer.example?x=1",
            "https://issuer.example#frag",
            "issuer.example",
            "",
        ] {
            let mut declared = config();
            declared.issuer = issuer.to_owned();
            assert!(refused(declared), "{issuer}");
        }
        let mut declared = config();
        declared.redirect_uri = "https://app.example/".to_owned();
        assert!(refused(declared));
        for endpoint in [
            "http://idp.example/token",
            "https://idp.example/token?x=1",
            "",
        ] {
            let mut declared = config();
            declared.token_endpoint = endpoint.to_owned();
            assert!(refused(declared), "{endpoint}");
            let mut declared = config();
            declared.authorization_endpoint = endpoint.to_owned();
            assert!(refused(declared), "{endpoint}");
        }
        let mut loopback = config();
        loopback.issuer = "http://127.0.0.1:8899".to_owned();
        assert!(ProviderRoute::from_config(loopback, tenant()).is_ok());
    }

    #[test]
    fn non_public_and_ipv4_embedding_addresses_are_never_public() {
        for refused in [
            "::ffff:10.0.0.1",
            "::ffff:127.0.0.1",
            "::ffff:169.254.169.254",
            "::10.0.0.1",
            "64:ff9b::10.0.0.1",
            "64:ff9b::8.8.8.8",
            "64:ff9b:1::1",
            "2002:0a00:0001::",
            "2002:0808:0808::1",
            "2001:0000:4136:e378:8000:63bf:3fff:fdd2",
            "fec0::1",
            "fe80::1",
            "fc00::1",
            "fd12:3456::1",
            "::1",
            "::",
            "ff02::1",
            "2001:db8::1",
            "169.254.169.254",
            "100.64.0.1",
            "10.0.0.1",
            "172.16.0.1",
            "192.168.0.1",
            "127.0.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "224.0.0.1",
            "192.0.0.8",
            "198.18.0.1",
            "203.0.113.5",
            "240.0.0.1",
        ] {
            let address: std::net::IpAddr = refused.parse().unwrap();
            assert!(!is_public_ip(address), "{refused} must not be public");
        }
        for public in [
            "8.8.8.8",
            "1.1.1.1",
            "93.184.216.34",
            "::ffff:8.8.8.8",
            "2606:4700:4700::1111",
            "2001:4860:4860::8888",
            "2a00:1450:4001:80b::200e",
        ] {
            let address: std::net::IpAddr = public.parse().unwrap();
            assert!(is_public_ip(address), "{public} must be public");
        }
    }

    #[test]
    fn production_validation_refuses_loopback_and_non_public_endpoints() {
        for endpoint in [
            "http://127.0.0.1:8899/token",
            "https://127.0.0.1/token",
            "https://localhost/token",
            "https://10.0.0.5/token",
            "https://192.168.1.1/token",
            "https://169.254.169.254/latest/meta-data",
            "https://100.64.0.1/token",
            "https://[::1]/token",
            "https://[fe80::1]/token",
            "https://[fd00::1]/token",
            "https://0.0.0.0/token",
        ] {
            assert!(
                validate_url_with("token endpoint", endpoint, true, false).is_err(),
                "{endpoint}"
            );
        }
        assert!(
            validate_url_with("token endpoint", "https://idp.example/token", true, false).is_ok()
        );
        assert!(validate_url_with("token endpoint", "https://8.8.8.8/token", true, false).is_ok());
        // Development accepts loopback only, never another private range.
        assert!(
            validate_url_with("token endpoint", "http://127.0.0.1:1/token", true, true).is_ok()
        );
        assert!(validate_url_with("token endpoint", "https://10.0.0.5/token", true, true).is_err());
    }

    #[test]
    fn malformed_or_weak_keys_are_refused() {
        let mut empty = config();
        empty.keys.clear();
        assert!(refused(empty));
        let mut duplicate = config();
        duplicate.keys.push(ed_key("k1"));
        assert!(refused(duplicate));
        let mut curve = config();
        curve.keys = vec![PinnedKey::Okp {
            kid: "k1".to_owned(),
            crv: "X25519".to_owned(),
            x: URL_SAFE_NO_PAD.encode([1_u8; 32]),
        }];
        assert!(refused(curve));
        let mut short = config();
        short.keys = vec![PinnedKey::Okp {
            kid: "k1".to_owned(),
            crv: "Ed25519".to_owned(),
            x: URL_SAFE_NO_PAD.encode([1_u8; 31]),
        }];
        assert!(refused(short));
        let mut small_rsa = config();
        small_rsa.keys = vec![PinnedKey::Rsa {
            kid: "r1".to_owned(),
            n: URL_SAFE_NO_PAD.encode([0x80_u8; 128]),
            e: URL_SAFE_NO_PAD.encode([1, 0, 1]),
        }];
        assert!(refused(small_rsa));
        let mut even_exponent = config();
        even_exponent.keys = vec![PinnedKey::Rsa {
            kid: "r1".to_owned(),
            n: URL_SAFE_NO_PAD.encode([0x80_u8; 256]),
            e: URL_SAFE_NO_PAD.encode([1, 0, 0]),
        }];
        assert!(refused(even_exponent));
    }

    #[test]
    fn a_key_declaration_with_unknown_members_does_not_parse() {
        let parsed = serde_json::from_value::<PinnedKey>(serde_json::json!({
            "kty": "OKP", "kid": "k1", "crv": "Ed25519",
            "x": URL_SAFE_NO_PAD.encode([1_u8; 32]), "alg": "HS256"
        }));
        assert!(parsed.is_err());
    }

    #[test]
    fn rotation_advances_the_version_and_withdrawal_is_terminal() {
        let mut route = ProviderRoute::from_config(config(), tenant()).unwrap();
        assert!(route.rotate(vec![ed_key("k1")], 0).is_err());
        assert_eq!(route.rotate(vec![ed_key("k2")], 0).unwrap(), 2);
        assert!(!route.keys_expired(u64::MAX));
        assert!(route.refresh(vec![ed_key("k3")], 0).is_err());
        route.withdraw().unwrap();
        assert!(route.withdraw().is_err());
        assert!(route.rotate(vec![ed_key("k3")], 0).is_err());
    }

    #[test]
    fn a_dropped_key_stays_dropped_until_it_is_set_again() {
        let key = |kid: &str, seed: u8| match ed_key(kid) {
            PinnedKey::Okp { kid, crv, .. } => PinnedKey::Okp {
                kid,
                crv,
                x: URL_SAFE_NO_PAD.encode(
                    ed25519_dalek::SigningKey::from_bytes(&[seed; 32])
                        .verifying_key()
                        .to_bytes(),
                ),
            },
            PinnedKey::Rsa { .. } => unreachable!(),
        };
        let mut route = ProviderRoute::from_config(
            ProviderRouteConfig {
                key_source: Some(ProviderKeySource {
                    jwks_uri: "https://idp.example/jwks".to_owned(),
                    keys_valid_until: KEY_SET_MAX_AGE_SECONDS,
                }),
                keys: vec![key("k1", 1), key("k2", 2)],
                ..config()
            },
            TenantId::new("tenant-one").unwrap(),
        )
        .unwrap();
        route.rotate(vec![key("k2", 2)], 0).unwrap();
        assert_eq!(route.dropped_key_ids(), ["k1"]);
        // The same key, the same key under another id, and another key under its id.
        for (at, published) in [key("k1", 1), key("k9", 1), key("k1", 9)]
            .into_iter()
            .enumerate()
        {
            let (refresh, skipped) = route
                .refresh(vec![published.clone(), key("k2", 2)], 1)
                .unwrap();
            assert_eq!(refresh, ProviderKeyRefresh::Unchanged);
            assert_eq!(skipped.len(), usize::from(at == 0));
            assert_eq!(
                route.refresh(vec![published], 1).unwrap().0,
                ProviderKeyRefresh::OnlyDropped
            );
            assert_eq!(route.key_ids(), ["k2"]);
        }
        // What was dropped survives the stored form, which refuses a dropped key that is pinned.
        let stored = serde_json::to_value(&route).unwrap();
        let restore = |value| {
            serde_json::from_value::<StoredProviderRoute>(value)
                .unwrap()
                .into_route()
        };
        assert_eq!(restore(stored.clone()).unwrap(), route);
        let mut wrong = stored;
        wrong["dropped_keys"][0]["digest"] = serde_json::json!(key("k2", 2).digest().unwrap());
        assert!(restore(wrong).is_err());
        // A key the provider retires by itself is not dropped.
        route.refresh(vec![key("k3", 3)], 2).unwrap();
        assert_eq!(route.dropped_key_ids(), ["k1"]);
        // A new key set under the dropped id is used, and the old one stays dropped.
        route.rotate(vec![key("k1", 9), key("k3", 3)], 3).unwrap();
        let published = vec![key("k1", 9), key("k3", 3)];
        assert_eq!(
            route.refresh(published, 4).unwrap().0,
            ProviderKeyRefresh::Unchanged
        );
        assert_eq!(route.dropped_key_ids(), ["k1"]);
        // The id belongs to the administrator's choice now: that key, and the one the provider
        // later puts in its place, are taken over even after a refresh without them.
        route.refresh(vec![key("k3", 3)], 4).unwrap();
        for seed in [9, 8] {
            route
                .refresh(vec![key("k1", seed), key("k3", 3)], 4)
                .unwrap();
            assert_eq!(route.keys(), [key("k1", seed), key("k3", 3)]);
        }
        assert_eq!(
            route.refresh(vec![key("k1", 1)], 4).unwrap().0,
            ProviderKeyRefresh::OnlyDropped
        );
        // Setting the dropped key brings it back.
        route.rotate(vec![key("k1", 1), key("k3", 3)], 5).unwrap();
        let (refresh, skipped) = route.refresh(vec![key("k1", 1), key("k3", 3)], 6).unwrap();
        assert_eq!(
            (refresh, skipped),
            (ProviderKeyRefresh::Unchanged, Vec::new())
        );
        assert_eq!(route.dropped_key_ids(), ["k1"]);
    }

    #[test]
    fn an_rsa_key_is_the_same_key_with_another_exponent() {
        let rsa = |e: &[u8]| PinnedKey::Rsa {
            kid: "r1".to_owned(),
            n: URL_SAFE_NO_PAD.encode([0x81_u8; 256]),
            e: URL_SAFE_NO_PAD.encode(e),
        };
        assert_eq!(
            rsa(&[1, 0, 1]).digest().unwrap(),
            rsa(&[3]).digest().unwrap()
        );
    }

    #[test]
    fn a_refresh_moves_the_time_limit_and_the_version_only_when_something_changed() {
        const START: u64 = 1_000_000;
        let sourced = |jwks_uri: &str| ProviderRouteConfig {
            key_source: Some(ProviderKeySource {
                jwks_uri: jwks_uri.to_owned(),
                keys_valid_until: START + KEY_SET_MAX_AGE_SECONDS,
            }),
            ..config()
        };
        assert!(refused(sourced("http://idp.example/jwks")));
        assert!(refused(sourced("https://10.0.0.5/jwks")));

        let config = sourced("https://issuer.example/jwks");
        let mut route = ProviderRoute::from_config(config, tenant()).unwrap();
        let limit = |route: &ProviderRoute| route.keys_valid_until().unwrap();
        assert!(!route.keys_expired(limit(&route) - 1));
        assert!(route.keys_expired(limit(&route)));

        let day = KEY_SET_CONFIRMATION_SECONDS;
        let refresh = |route: &mut ProviderRoute, kid: &str, now| {
            route.refresh(vec![ed_key(kid)], now).unwrap().0
        };
        assert_eq!(
            refresh(&mut route, "k1", START + day - 1),
            ProviderKeyRefresh::Unchanged
        );
        assert_eq!(limit(&route), START + KEY_SET_MAX_AGE_SECONDS);
        assert_eq!(
            refresh(&mut route, "k1", START + day),
            ProviderKeyRefresh::Confirmed
        );
        assert_eq!(limit(&route), START + day + KEY_SET_MAX_AGE_SECONDS);
        assert_eq!(route.key_set_version(), 1);
        assert_eq!(
            refresh(&mut route, "k2", START + day + 1),
            ProviderKeyRefresh::Changed { key_set_version: 2 }
        );
        // The administrator's own replacement starts a new limit too.
        route.rotate(vec![ed_key("k3")], START + 2 * day).unwrap();
        assert_eq!(limit(&route), START + 2 * day + KEY_SET_MAX_AGE_SECONDS);
        // So does confirming the same keys, also once they reached their limit.
        let expired_at = limit(&route);
        assert_eq!(route.rotate(vec![ed_key("k3")], expired_at).unwrap(), 4);
        assert!(!route.keys_expired(expired_at));

        let stored = serde_json::to_value(&route).unwrap();
        let restored: StoredProviderRoute = serde_json::from_value(stored).unwrap();
        assert_eq!(restored.into_route().unwrap(), route);
        route.withdraw().unwrap();
        assert!(route.refresh(vec![ed_key("k4")], START).is_err());
    }

    #[test]
    fn provider_scope_defaults_to_application_and_roundtrips_ratahq_core() {
        let app_route = ProviderRoute::from_config(config(), tenant()).unwrap();
        assert_eq!(app_route.scope(), ProviderScope::Application);
        assert!(!app_route.is_ratahq_core());
        let app_json = serde_json::to_value(&app_route).unwrap();
        assert!(app_json.get("scope").is_none());
        let restored_app: StoredProviderRoute = serde_json::from_value(app_json).unwrap();
        assert_eq!(
            restored_app.into_route().unwrap().scope(),
            ProviderScope::Application
        );

        let core_route =
            ProviderRoute::from_config_with_scope(config(), tenant(), ProviderScope::RataHqCore)
                .unwrap();
        assert_eq!(core_route.scope(), ProviderScope::RataHqCore);
        assert!(core_route.is_ratahq_core());
        let core_json = serde_json::to_value(&core_route).unwrap();
        assert_eq!(core_json["scope"], "ratahq-core");
        let restored_core: StoredProviderRoute = serde_json::from_value(core_json).unwrap();
        assert_eq!(
            restored_core.into_route().unwrap().scope(),
            ProviderScope::RataHqCore
        );
    }
}
