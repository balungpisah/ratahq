//! Offline OpenID Connect ID-token verification against one route's pinned keys
//! (`docs/plans/end-person-authentication.md` §2).
//!
//! [`verify_id_token`] is the only producer of a [`VerifiedProviderLogin`], and a verified
//! login is the only input from which the register mints a provider
//! [`crate::domain::AuthenticatedPrincipal`]. The provider subject is therefore never a caller
//! argument: it is the `sub` of a token whose signature verified under a key the tenant
//! administrator pinned for that exact route.
//!
//! # One strict profile, not a generic JOSE parser
//!
//! The token must be a three-segment compact JWS. Its header is parsed into an untrusted,
//! duplicate-refusing object; `kid` is mandatory and must name exactly one pinned key; the
//! algorithm is the one that key's type implies (`EdDSA` for Ed25519, `RS256` for RSA) and
//! a header naming any other refuses before any signature work. `crit`, `jku`, `jwk`,
//! `x5u`, `x5c`, `cty`, `enc` and `zip` refuse. The signature is verified over the exact
//! signing input before the payload is parsed at all. Signature primitives come from
//! libraries already in the lockfile: `ed25519-dalek` (`verify_strict`) and `ring`
//! (`RSA_PKCS1_2048_8192_SHA256`); this module writes no cryptography.
//!
//! `openidconnect` is deliberately not used here: its ECDSA support pulls `crypto-bigint`
//! 0.5, whose RUSTSEC-2026-0387 exception is reviewed only for `ratahq-shell`
//! (`audit/2026-10-24-crypto-bigint-public-verification.md`) and guarded against any new
//! consumer by `scripts/security/check_crypto_bigint_exposure.py`.
//!
//! Claims then checked: exact `iss`; `aud` exactly the route's client id (one audience);
//! `azp`, when present, equal to it; `exp` in the future; `iat` within
//! [`MAX_ISSUED_AT_AGE_SECONDS`] and not more than [`CLOCK_SKEW_SECONDS`] ahead; `nonce`
//! equal to the transaction's (constant-time); with `max_age`, a fresh `auth_time`; and a
//! bounded `sub`, recorded only as a domain-separated digest. `nbf` must not lie ahead, and
//! `auth_time` never after `now` or `iat` (plus skew). The transaction nonce must be at
//! least [`MIN_NONCE_BYTES`]. Every refusal is one fixed reason class.
//!
//! What this does NOT do: discovery, key refresh ([`crate::provider_keys`]), the authorization-code exchange, PKCE and
//! redirect binding. Those belong to the code-flow transaction (plan P2); the route records
//! the exact redirect URI the exchange must bind.

use std::collections::BTreeMap;

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::de::{Deserialize, Deserializer, MapAccess, Visitor};
use serde_json::Value;
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::{
    domain::{ApplicationId, ExternalPrincipalRef, ProviderRouteId, ProviderSubject},
    provider_route::{PinnedKey, ProviderRoute, SignInRoute},
};

/// Upper bound on a presented compact ID token.
pub const MAX_ID_TOKEN_BYTES: usize = 16 * 1024;
/// Maximum age of `iat` at verification.
pub const MAX_ISSUED_AT_AGE_SECONDS: u64 = 600;
/// Accepted clock skew for future-dated `iat`, `nbf` and `auth_time`.
pub const CLOCK_SKEW_SECONDS: u64 = 60;
/// How long after verification a login may still mint a principal or subject capability.
pub const MAX_LOGIN_AGE_SECONDS: u64 = 300;
/// Smallest accepted transaction nonce. The transaction mints it from a CSPRNG; a shorter
/// expectation is a caller defect and refuses rather than weakening replay binding.
pub const MIN_NONCE_BYTES: usize = 16;
/// Domain separator for the namespace component derived from a provider `sub`.
pub const PROVIDER_SUBJECT_DIGEST_DOMAIN: &str = "ratahq:identity:oidc-sub:v1";
/// Upper bound on a presented `sub` (OIDC Core §2: at most 255 ASCII characters; bytes here).
pub const MAX_PROVIDER_SUBJECT_BYTES: usize = 255;

/// Header parameters that change how a JWS must be processed. This profile supports none.
const REFUSED_HEADER_PARAMETERS: [&str; 8] =
    ["crit", "jku", "jwk", "x5u", "x5c", "cty", "enc", "zip"];

/// What the login transaction expects of the token.
#[derive(Clone, Copy, Debug)]
pub struct LoginExpectation<'a> {
    /// The transaction's single-use nonce.
    pub nonce: &'a str,
    pub now_unix_seconds: u64,
    /// When set (step-up, or a `max_age` request), `auth_time` is required and must be no
    /// older than this.
    pub max_age_seconds: Option<u64>,
}

/// Why a token was refused. Callers collapse every arm to one non-enumerating outcome.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProviderLoginRejection {
    RouteWithdrawn,
    KeySetExpired,
    Oversized,
    Malformed,
    KeyIdMissing,
    UnknownKey,
    AlgorithmNotAllowed,
    SignatureInvalid,
    IssuerMismatch,
    AudienceMismatch,
    AuthorizedPartyMismatch,
    Expired,
    IssuedAtOutOfBounds,
    NonceMismatch,
    NonceTooShort,
    NotYetValid,
    AuthTimeMissing,
    AuthTimeStale,
    SubjectInvalid,
}

impl ProviderLoginRejection {
    pub fn reason_class(self) -> &'static str {
        match self {
            Self::RouteWithdrawn => "route-withdrawn",
            Self::KeySetExpired => "key-set-expired",
            Self::Oversized => "token-oversized",
            Self::Malformed => "token-malformed",
            Self::KeyIdMissing => "key-id-missing",
            Self::UnknownKey => "key-unknown",
            Self::AlgorithmNotAllowed => "algorithm-not-allowed",
            Self::SignatureInvalid => "signature-invalid",
            Self::IssuerMismatch => "issuer-mismatch",
            Self::AudienceMismatch => "audience-mismatch",
            Self::AuthorizedPartyMismatch => "authorized-party-mismatch",
            Self::Expired => "token-expired",
            Self::IssuedAtOutOfBounds => "issued-at-out-of-bounds",
            Self::NonceMismatch => "nonce-mismatch",
            Self::NonceTooShort => "nonce-too-short",
            Self::NotYetValid => "token-not-yet-valid",
            Self::AuthTimeMissing => "auth-time-missing",
            Self::AuthTimeStale => "auth-time-stale",
            Self::SubjectInvalid => "subject-invalid",
        }
    }
}

/// An ID token that verified against one route's pinned key set at one key-set version.
///
/// The register consumes this value once, for example to
/// [start a session](crate::register::IdentityRegister::login_session_capability),
/// [redeem an invitation](crate::register::IdentityRegister::redeem_invitation) or
/// [link a binding](crate::register::IdentityRegister::link_binding_from_login).
/// It has no public constructor and implements neither `Clone` nor `Deserialize`.
#[derive(Debug, Eq, PartialEq)]
pub struct VerifiedProviderLogin {
    pub(crate) application: ApplicationId,
    pub(crate) sign_in_route: SignInRoute,
    pub(crate) key_set_version: u64,
    pub(crate) principal: ExternalPrincipalRef,
    pub(crate) authenticated_at: u64,
    /// Whether the token carried `auth_time`. Step-up requires it: an `iat` fallback proves
    /// only when the token was issued, not when the person last authenticated.
    pub(crate) auth_time_present: bool,
    /// `now` at verification; bounds how long the login stays usable.
    pub(crate) verified_at: u64,
}

impl VerifiedProviderLogin {
    pub fn application(&self) -> &ApplicationId {
        &self.application
    }

    pub fn sign_in_route(&self) -> &SignInRoute {
        &self.sign_in_route
    }

    pub fn route(&self) -> &ProviderRouteId {
        &self.sign_in_route.route
    }

    pub fn authenticated_at(&self) -> u64 {
        self.authenticated_at
    }

    /// Whether the token proves an authentication performed for a transaction that started
    /// at `started_at`: `auth_time` present, no earlier than the start (less clock skew), not
    /// after `now` (plus skew), and no older than
    /// [`crate::subject::STEP_UP_MAX_AGE_SECONDS`] at `now` (plan §4).
    pub fn authenticated_since(&self, started_at: u64, now: u64) -> bool {
        self.auth_time_present
            && self.authenticated_at.saturating_add(CLOCK_SKEW_SECONDS) >= started_at
            && self.authenticated_at <= now.saturating_add(CLOCK_SKEW_SECONDS)
            && now.saturating_sub(self.authenticated_at) <= crate::subject::STEP_UP_MAX_AGE_SECONDS
    }
}

/// A JSON object whose duplicate member names refuse instead of silently resolving to one of
/// them, so the header and claims read here are the same ones every other parser would read.
struct StrictObject(BTreeMap<String, Value>);

impl<'de> Deserialize<'de> for StrictObject {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor;
        impl<'de> Visitor<'de> for ObjectVisitor {
            type Value = StrictObject;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a JSON object with unique member names")
            }

            fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
                let mut members = BTreeMap::new();
                while let Some((name, value)) = map.next_entry::<String, Value>()? {
                    if members.insert(name, value).is_some() {
                        return Err(serde::de::Error::custom("duplicate member name"));
                    }
                }
                Ok(StrictObject(members))
            }
        }
        deserializer.deserialize_map(ObjectVisitor)
    }
}

fn strict_object(segment: &str) -> Result<BTreeMap<String, Value>, ProviderLoginRejection> {
    let bytes = URL_SAFE_NO_PAD
        .decode(segment)
        .map_err(|_| ProviderLoginRejection::Malformed)?;
    serde_json::from_slice::<StrictObject>(&bytes)
        .map(|object| object.0)
        .map_err(|_| ProviderLoginRejection::Malformed)
}

/// Verify one compact ID token against `route`.
pub fn verify_id_token(
    route: &ProviderRoute,
    id_token: &str,
    expectation: &LoginExpectation<'_>,
) -> Result<VerifiedProviderLogin, ProviderLoginRejection> {
    use ProviderLoginRejection as R;
    if route.is_withdrawn() {
        return Err(R::RouteWithdrawn);
    }
    if route.keys_expired(expectation.now_unix_seconds) {
        return Err(R::KeySetExpired);
    }
    if expectation.nonce.len() < MIN_NONCE_BYTES {
        return Err(R::NonceTooShort);
    }
    if id_token.len() > MAX_ID_TOKEN_BYTES {
        return Err(R::Oversized);
    }
    let mut segments = id_token.split('.');
    let (Some(header), Some(payload), Some(signature), None) = (
        segments.next(),
        segments.next(),
        segments.next(),
        segments.next(),
    ) else {
        return Err(R::Malformed);
    };
    let pinned = select_pinned_key(route, &strict_object(header)?)?;
    let signature = URL_SAFE_NO_PAD
        .decode(signature)
        .map_err(|_| R::Malformed)?;
    let signing_input = &id_token[..header.len() + 1 + payload.len()];
    verify_signature(pinned, signing_input.as_bytes(), &signature)?;
    // Only a verified payload is parsed.
    let claims = strict_object(payload)?;
    check_claims(route, &claims, expectation)
}

/// Whether a refresh could make this route accept `id_token`: its keys reached their time
/// limit, or the token names a key that is not pinned. A hint for the service only; it proves
/// nothing about the token.
pub(crate) fn needs_key_refresh(route: &ProviderRoute, id_token: &str, now: u64) -> bool {
    if route.keys_expired(now) {
        return true;
    }
    if id_token.len() > MAX_ID_TOKEN_BYTES {
        return false;
    }
    let Some((header, _)) = id_token.split_once('.') else {
        return false;
    };
    strict_object(header).is_ok_and(|header| {
        select_pinned_key(route, &header) == Err(ProviderLoginRejection::UnknownKey)
    })
}

/// Select the single pinned key the header's `kid` names, and refuse a header whose `alg` is
/// not the one that key's type implies.
fn select_pinned_key<'r>(
    route: &'r ProviderRoute,
    header: &BTreeMap<String, Value>,
) -> Result<&'r PinnedKey, ProviderLoginRejection> {
    use ProviderLoginRejection as R;
    if REFUSED_HEADER_PARAMETERS
        .iter()
        .any(|parameter| header.contains_key(*parameter))
    {
        return Err(R::Malformed);
    }
    match header.get("typ") {
        None => {}
        Some(Value::String(typ))
            if typ.eq_ignore_ascii_case("JWT") || typ.eq_ignore_ascii_case("application/jwt") => {}
        Some(_) => return Err(R::Malformed),
    }
    let Some(Value::String(algorithm)) = header.get("alg") else {
        return Err(R::Malformed);
    };
    let kid = match header.get("kid") {
        Some(Value::String(kid)) => kid,
        Some(_) => return Err(R::Malformed),
        None => return Err(R::KeyIdMissing),
    };
    let pinned = route
        .keys()
        .iter()
        .find(|key| key.kid() == kid)
        .ok_or(R::UnknownKey)?;
    if pinned.algorithm().jws_name() != algorithm {
        return Err(R::AlgorithmNotAllowed);
    }
    Ok(pinned)
}

fn verify_signature(
    pinned: &PinnedKey,
    message: &[u8],
    signature: &[u8],
) -> Result<(), ProviderLoginRejection> {
    use ProviderLoginRejection as R;
    match pinned {
        PinnedKey::Okp { x, .. } => {
            let x: [u8; 32] = URL_SAFE_NO_PAD
                .decode(x)
                .ok()
                .and_then(|bytes| bytes.try_into().ok())
                .ok_or(R::Malformed)?;
            let key = ed25519_dalek::VerifyingKey::from_bytes(&x).map_err(|_| R::Malformed)?;
            let signature: [u8; 64] = signature.try_into().map_err(|_| R::SignatureInvalid)?;
            key.verify_strict(message, &ed25519_dalek::Signature::from_bytes(&signature))
                .map_err(|_| R::SignatureInvalid)
        }
        PinnedKey::Rsa { n, e, .. } => {
            let n = URL_SAFE_NO_PAD.decode(n).map_err(|_| R::Malformed)?;
            let e = URL_SAFE_NO_PAD.decode(e).map_err(|_| R::Malformed)?;
            ring::signature::RsaPublicKeyComponents { n, e }
                .verify(
                    &ring::signature::RSA_PKCS1_2048_8192_SHA256,
                    message,
                    signature,
                )
                .map_err(|_| R::SignatureInvalid)
        }
    }
}

fn string_claim<'c>(claims: &'c BTreeMap<String, Value>, name: &str) -> Option<&'c str> {
    claims.get(name).and_then(Value::as_str)
}

/// A NumericDate claim: absent, or a non-negative integer. Anything else is malformed.
fn time_claim(
    claims: &BTreeMap<String, Value>,
    name: &str,
) -> Result<Option<u64>, ProviderLoginRejection> {
    match claims.get(name) {
        None => Ok(None),
        Some(value) => value
            .as_u64()
            .map(Some)
            .ok_or(ProviderLoginRejection::Malformed),
    }
}

fn check_claims(
    route: &ProviderRoute,
    claims: &BTreeMap<String, Value>,
    expectation: &LoginExpectation<'_>,
) -> Result<VerifiedProviderLogin, ProviderLoginRejection> {
    use ProviderLoginRejection as R;
    let now = expectation.now_unix_seconds;
    if string_claim(claims, "iss") != Some(route.issuer()) {
        return Err(R::IssuerMismatch);
    }
    let audience_ok = match claims.get("aud") {
        Some(Value::String(audience)) => audience == route.client_id(),
        Some(Value::Array(audiences)) => {
            audiences.len() == 1 && audiences[0].as_str() == Some(route.client_id())
        }
        _ => false,
    };
    if !audience_ok {
        return Err(R::AudienceMismatch);
    }
    match claims.get("azp") {
        None => {}
        Some(Value::String(party)) if party == route.client_id() => {}
        Some(_) => return Err(R::AuthorizedPartyMismatch),
    }
    let expires = time_claim(claims, "exp")?.ok_or(R::Malformed)?;
    if now >= expires {
        return Err(R::Expired);
    }
    let issued = time_claim(claims, "iat")?.ok_or(R::Malformed)?;
    if issued > now.saturating_add(CLOCK_SKEW_SECONDS)
        || now.saturating_sub(issued) > MAX_ISSUED_AT_AGE_SECONDS
    {
        return Err(R::IssuedAtOutOfBounds);
    }
    if let Some(not_before) = time_claim(claims, "nbf")?
        && not_before > now.saturating_add(CLOCK_SKEW_SECONDS)
    {
        return Err(R::NotYetValid);
    }
    let nonce = string_claim(claims, "nonce").ok_or(R::NonceMismatch)?;
    if !bool::from(nonce.as_bytes().ct_eq(expectation.nonce.as_bytes())) {
        return Err(R::NonceMismatch);
    }
    let auth_time = time_claim(claims, "auth_time")?;
    // An authentication instant can never lie in the future or after the token was issued,
    // whether or not `max_age` was requested.
    if let Some(at) = auth_time
        && (at > now.saturating_add(CLOCK_SKEW_SECONDS)
            || at > issued.saturating_add(CLOCK_SKEW_SECONDS))
    {
        return Err(R::AuthTimeStale);
    }
    if let Some(bound) = expectation.max_age_seconds {
        let auth_time = auth_time.ok_or(R::AuthTimeMissing)?;
        if auth_time > now.saturating_add(CLOCK_SKEW_SECONDS)
            || now.saturating_sub(auth_time) > bound
        {
            return Err(R::AuthTimeStale);
        }
    }
    let subject = string_claim(claims, "sub").ok_or(R::Malformed)?;
    let principal = route
        .principal(subject_component(subject)?)
        .map_err(|_| R::SubjectInvalid)?;
    Ok(VerifiedProviderLogin {
        application: route.application().clone(),
        sign_in_route: route.sign_in_route(),
        key_set_version: route.key_set_version(),
        principal,
        authenticated_at: auth_time.unwrap_or(issued),
        auth_time_present: auth_time.is_some(),
        verified_at: now,
    })
}

/// The canonical namespace component for a provider `sub`: `s256-` plus the hex SHA-256 of
/// the domain-separated exact `sub` bytes. Any `sub` the provider may issue (`auth0|abc`,
/// unicode, ...) is accepted and compared exactly, and the raw value never reaches a
/// binding key, journal event or log.
pub(crate) fn subject_component(sub: &str) -> Result<ProviderSubject, ProviderLoginRejection> {
    if sub.is_empty() || sub.len() > MAX_PROVIDER_SUBJECT_BYTES {
        return Err(ProviderLoginRejection::SubjectInvalid);
    }
    let mut hasher = Sha256::new();
    hasher.update(PROVIDER_SUBJECT_DIGEST_DOMAIN.as_bytes());
    hasher.update([0_u8]);
    hasher.update(sub.as_bytes());
    ProviderSubject::new(format!("s256-{}", hex::encode(hasher.finalize())))
        .map_err(|_| ProviderLoginRejection::SubjectInvalid)
}

/// Test ID-token minting shared by this crate's unit tests. Signs with real Ed25519 and
/// RS256 keys; the verifier under test never sees anything but the compact token.
#[cfg(test)]
pub(crate) mod test_tokens {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use std::sync::OnceLock;

    use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
    use ed25519_dalek::Signer as _;
    use rsa::{
        RsaPrivateKey,
        signature::{SignatureEncoding as _, Signer as _},
        traits::PublicKeyParts as _,
    };
    use serde_json::{Value, json};

    use crate::{
        domain::{ApplicationId, NamespaceScopeKind, NamespaceVersion, ProviderRouteId},
        provider_route::{PinnedKey, ProviderRouteConfig},
    };

    pub const ISSUER: &str = "https://issuer.example";
    pub const CLIENT: &str = "client-1";
    pub const NONCE: &str = "nonce-0123456789abcdef";
    pub const NOW: u64 = 1_800_000_000;
    pub const ED_KID: &str = "ed-1";
    pub const RSA_KID: &str = "rsa-1";

    pub fn ed_signing(seed: u8) -> ed25519_dalek::SigningKey {
        ed25519_dalek::SigningKey::from_bytes(&[seed; 32])
    }

    pub fn ed_pinned(kid: &str, seed: u8) -> PinnedKey {
        PinnedKey::Okp {
            kid: kid.to_owned(),
            crv: "Ed25519".to_owned(),
            x: URL_SAFE_NO_PAD.encode(ed_signing(seed).verifying_key().as_bytes()),
        }
    }

    pub fn rsa_private() -> &'static RsaPrivateKey {
        static KEY: OnceLock<RsaPrivateKey> = OnceLock::new();
        KEY.get_or_init(|| RsaPrivateKey::new(&mut rand::thread_rng(), 2048).unwrap())
    }

    pub fn rsa_pinned(kid: &str) -> PinnedKey {
        let public = rsa_private().to_public_key();
        PinnedKey::Rsa {
            kid: kid.to_owned(),
            n: URL_SAFE_NO_PAD.encode(public.n().to_bytes_be()),
            e: URL_SAFE_NO_PAD.encode(public.e().to_bytes_be()),
        }
    }

    pub fn route_config(application: &str, route: &str) -> ProviderRouteConfig {
        ProviderRouteConfig {
            route: ProviderRouteId::new(route).unwrap(),
            application: ApplicationId::new(application).unwrap(),
            issuer: ISSUER.to_owned(),
            client_id: CLIENT.to_owned(),
            redirect_uri: "https://app.example/me/callback".to_owned(),
            authorization_endpoint: format!("{ISSUER}/authorize"),
            token_endpoint: format!("{ISSUER}/token"),
            namespace_scope_kind: NamespaceScopeKind::Application,
            namespace_version: NamespaceVersion::new("v1").unwrap(),
            keys: vec![ed_pinned(ED_KID, 7), rsa_pinned(RSA_KID)],
            key_source: None,
            token_endpoint_auth_method: Default::default(),
        }
    }

    /// Claims for a valid login of `sub` at [`NOW`].
    pub fn claims(sub: &str) -> Value {
        json!({
            "iss": ISSUER,
            "aud": CLIENT,
            "sub": sub,
            "iat": NOW - 5,
            "exp": NOW + 300,
            "auth_time": NOW - 10,
            "nonce": NONCE,
        })
    }

    pub fn ed_header(kid: &str) -> Value {
        json!({"alg": "EdDSA", "kid": kid, "typ": "JWT"})
    }

    fn encode(value: &Value) -> String {
        URL_SAFE_NO_PAD.encode(serde_json::to_vec(value).unwrap())
    }

    /// A compact token whose signature is the given signer's over `header.payload`.
    pub fn with_signature(
        header: &Value,
        claims: &Value,
        sign: impl FnOnce(&[u8]) -> Vec<u8>,
    ) -> String {
        let input = format!("{}.{}", encode(header), encode(claims));
        let signature = sign(input.as_bytes());
        format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature))
    }

    /// A token over raw JSON text, so tests can present what `json!` cannot express
    /// (duplicate member names).
    pub fn raw_ed_token(header: &str, claims: &str, seed: u8) -> String {
        let input = format!(
            "{}.{}",
            URL_SAFE_NO_PAD.encode(header),
            URL_SAFE_NO_PAD.encode(claims)
        );
        let signature = ed_signing(seed).sign(input.as_bytes());
        format!("{input}.{}", URL_SAFE_NO_PAD.encode(signature.to_bytes()))
    }

    pub fn ed_token(header: &Value, claims: &Value, seed: u8) -> String {
        with_signature(header, claims, |input| {
            ed_signing(seed).sign(input).to_bytes().to_vec()
        })
    }

    pub fn rsa_token(header: &Value, claims: &Value) -> String {
        with_signature(header, claims, |input| {
            rsa::pkcs1v15::SigningKey::<sha2::Sha256>::new(rsa_private().clone())
                .sign(input)
                .to_vec()
        })
    }

    pub fn valid_ed_token(sub: &str) -> String {
        ed_token(&ed_header(ED_KID), &claims(sub), 7)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use serde_json::json;

    use super::test_tokens::*;
    use super::*;
    use crate::domain::TenantId;

    fn route() -> ProviderRoute {
        ProviderRoute::from_config(
            route_config("app-one", "primary"),
            TenantId::new("tenant-one").unwrap(),
        )
        .unwrap()
    }

    fn expectation() -> LoginExpectation<'static> {
        LoginExpectation {
            nonce: NONCE,
            now_unix_seconds: NOW,
            max_age_seconds: None,
        }
    }

    fn rejected(token: &str) -> ProviderLoginRejection {
        verify_id_token(&route(), token, &expectation()).unwrap_err()
    }

    fn with(claim: &str, value: serde_json::Value) -> serde_json::Value {
        let mut claims = claims("user-1");
        claims[claim] = value;
        claims
    }

    fn without(claim: &str) -> serde_json::Value {
        let mut claims = claims("user-1");
        claims.as_object_mut().unwrap().remove(claim);
        claims
    }

    #[test]
    fn an_eddsa_token_signed_by_a_pinned_key_verifies_into_the_route_namespace() {
        let verified =
            verify_id_token(&route(), &valid_ed_token("user-1"), &expectation()).unwrap();
        assert_eq!(verified.authenticated_at(), NOW - 10);
        assert_eq!(verified.route().as_str(), "primary");
        let key = crate::domain::BindingKey::ExternalPrincipal(verified.principal).canonical();
        assert!(key.starts_with("external|oidc|oidc-"), "{key}");
        let component = subject_component("user-1").unwrap();
        assert!(
            key.ends_with(&format!("|application|app-one|{}|v1", component.as_str())),
            "{key}"
        );
        // The raw `sub` never appears in the canonical key.
        assert!(!key.contains("user-1"), "{key}");
    }

    #[test]
    fn an_rs256_token_signed_by_a_pinned_key_verifies() {
        let token = rsa_token(
            &json!({"alg": "RS256", "kid": RSA_KID, "typ": "JWT"}),
            &claims("user-1"),
        );
        assert!(verify_id_token(&route(), &token, &expectation()).is_ok());
    }

    #[test]
    fn issuer_audience_and_authorized_party_confusion_is_refused() {
        use ProviderLoginRejection as R;
        let sign = |claims| ed_token(&ed_header(ED_KID), &claims, 7);
        assert_eq!(
            rejected(&sign(with("iss", json!("https://issuer.example/")))),
            R::IssuerMismatch
        );
        assert_eq!(
            rejected(&sign(with("iss", json!("https://evil.example")))),
            R::IssuerMismatch
        );
        assert_eq!(
            rejected(&sign(with("aud", json!("client-2")))),
            R::AudienceMismatch
        );
        assert_eq!(
            rejected(&sign(with("aud", json!([CLIENT, "client-2"])))),
            R::AudienceMismatch
        );
        assert_eq!(
            rejected(&sign(with("azp", json!("client-2")))),
            R::AuthorizedPartyMismatch
        );
    }

    #[test]
    fn algorithm_and_key_confusion_is_refused() {
        use ProviderLoginRejection as R;
        let claims = claims("user-1");
        // `none` with an empty signature.
        let none = format!(
            "{}.{}.",
            URL_SAFE_NO_PAD.encode(br#"{"alg":"none","kid":"ed-1"}"#),
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims).unwrap())
        );
        assert_eq!(rejected(&none), R::AlgorithmNotAllowed);
        // HS256 keyed with the public Ed25519 key bytes.
        let hs = with_signature(&json!({"alg": "HS256", "kid": ED_KID}), &claims, |input| {
            use hmac_free::mac;
            mac(ed_signing(7).verifying_key().as_bytes(), input)
        });
        assert_eq!(rejected(&hs), R::AlgorithmNotAllowed);
        // RS256 header naming the Ed25519 key, and EdDSA naming the RSA key.
        let rs_on_ed = rsa_token(&json!({"alg": "RS256", "kid": ED_KID}), &claims);
        assert_eq!(rejected(&rs_on_ed), R::AlgorithmNotAllowed);
        let ed_on_rsa = ed_token(&json!({"alg": "EdDSA", "kid": RSA_KID}), &claims, 7);
        assert_eq!(rejected(&ed_on_rsa), R::AlgorithmNotAllowed);
        // A missing or unknown kid never falls back to trying every key.
        assert_eq!(
            rejected(&ed_token(&json!({"alg": "EdDSA"}), &claims, 7)),
            R::KeyIdMissing
        );
        assert_eq!(
            rejected(&ed_token(&ed_header("ed-unknown"), &claims, 7)),
            R::UnknownKey
        );
        // A different key under a pinned kid.
        assert_eq!(
            rejected(&ed_token(&ed_header(ED_KID), &claims, 8)),
            R::SignatureInvalid
        );
    }

    /// HMAC-SHA-256 written with `sha2` only, so the HS256 forgery needs no extra dependency.
    mod hmac_free {
        use sha2::{Digest, Sha256};

        pub fn mac(key: &[u8], message: &[u8]) -> Vec<u8> {
            let mut block = [0_u8; 64];
            block[..key.len()].copy_from_slice(key);
            let inner: Vec<u8> = block.iter().map(|byte| byte ^ 0x36).collect();
            let outer: Vec<u8> = block.iter().map(|byte| byte ^ 0x5c).collect();
            let inner_hash = Sha256::new()
                .chain_update(&inner)
                .chain_update(message)
                .finalize();
            Sha256::new()
                .chain_update(&outer)
                .chain_update(inner_hash)
                .finalize()
                .to_vec()
        }
    }

    #[test]
    fn a_tampered_payload_or_malformed_token_is_refused() {
        use ProviderLoginRejection as R;
        let token = valid_ed_token("user-1");
        let mut parts: Vec<String> = token.split('.').map(str::to_owned).collect();
        parts[1] = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&claims("user-2")).unwrap());
        assert_eq!(rejected(&parts.join(".")), R::SignatureInvalid);
        assert_eq!(rejected(&parts[..2].join(".")), R::Malformed);
        assert_eq!(rejected("not-a-token"), R::Malformed);
        assert_eq!(rejected(&"a".repeat(MAX_ID_TOKEN_BYTES + 1)), R::Oversized);
        let crit = ed_token(
            &json!({"alg": "EdDSA", "kid": ED_KID, "crit": ["exp"]}),
            &claims("user-1"),
            7,
        );
        assert_eq!(rejected(&crit), R::Malformed);
    }

    #[test]
    fn the_strict_profile_refuses_duplicates_and_processing_headers() {
        use ProviderLoginRejection as R;
        let claims_text = serde_json::to_string(&claims("user-1")).unwrap();
        // Duplicate header members, even when the last one would be acceptable.
        let duplicate_alg = raw_ed_token(
            r#"{"alg":"RS256","kid":"ed-1","alg":"EdDSA"}"#,
            &claims_text,
            7,
        );
        assert_eq!(rejected(&duplicate_alg), R::Malformed);
        // A signed payload with a duplicate `sub` refuses after signature verification.
        let duplicate_sub = raw_ed_token(
            r#"{"alg":"EdDSA","kid":"ed-1"}"#,
            &claims_text.replacen(r#""sub":"user-1""#, r#""sub":"user-1","sub":"admin""#, 1),
            7,
        );
        assert_eq!(rejected(&duplicate_sub), R::Malformed);
        for header in [
            json!({"alg": "EdDSA", "kid": ED_KID, "jwk": {"kty": "OKP"}}),
            json!({"alg": "EdDSA", "kid": ED_KID, "jku": "https://evil.example/jwks"}),
            json!({"alg": "EdDSA", "kid": ED_KID, "x5c": ["AA"]}),
            json!({"alg": "EdDSA", "kid": ED_KID, "typ": "at+jwt"}),
            json!({"alg": "EdDSA", "kid": 7}),
        ] {
            assert_eq!(
                rejected(&ed_token(&header, &claims("user-1"), 7)),
                R::Malformed,
                "{header}"
            );
        }
        // Times are integer NumericDates; a string or fractional time is malformed.
        let sign = |claims| ed_token(&ed_header(ED_KID), &claims, 7);
        assert_eq!(
            rejected(&sign(with("exp", json!(format!("{}", NOW + 300))))),
            R::Malformed
        );
        assert_eq!(rejected(&sign(with("iat", json!(1.5)))), R::Malformed);
        assert_eq!(rejected(&sign(without("sub"))), R::Malformed);
        // A signature of the wrong length never verifies.
        let token = valid_ed_token("user-1");
        let input = &token[..token.rfind('.').unwrap()];
        let short = format!("{input}.{}", URL_SAFE_NO_PAD.encode([0_u8; 63]));
        assert_eq!(rejected(&short), R::SignatureInvalid);
    }

    #[test]
    fn expiry_issued_at_and_nonce_are_enforced() {
        use ProviderLoginRejection as R;
        let sign = |claims| ed_token(&ed_header(ED_KID), &claims, 7);
        assert_eq!(rejected(&sign(with("exp", json!(NOW)))), R::Expired);
        assert_eq!(
            rejected(&sign(with(
                "iat",
                json!(NOW - MAX_ISSUED_AT_AGE_SECONDS - 1)
            ))),
            R::IssuedAtOutOfBounds
        );
        assert_eq!(
            rejected(&sign(with("iat", json!(NOW + CLOCK_SKEW_SECONDS + 1)))),
            R::IssuedAtOutOfBounds
        );
        assert_eq!(
            rejected(&sign(with("nonce", json!("another-nonce")))),
            R::NonceMismatch
        );
        assert_eq!(rejected(&sign(without("nonce"))), R::NonceMismatch);
    }

    #[test]
    fn not_before_future_auth_time_and_short_nonces_are_refused() {
        use ProviderLoginRejection as R;
        let sign = |claims| ed_token(&ed_header(ED_KID), &claims, 7);
        // nbf: an integer no later than now + skew.
        assert!(
            verify_id_token(
                &route(),
                &sign(with("nbf", json!(NOW + CLOCK_SKEW_SECONDS))),
                &expectation()
            )
            .is_ok()
        );
        assert_eq!(
            rejected(&sign(with("nbf", json!(NOW + CLOCK_SKEW_SECONDS + 1)))),
            R::NotYetValid
        );
        assert_eq!(rejected(&sign(with("nbf", json!("soon")))), R::Malformed);
        // auth_time is bounded even without max_age: never after now or iat (plus skew).
        assert_eq!(
            rejected(&sign(with("auth_time", json!(NOW + 86_400 * 365 * 100)))),
            R::AuthTimeStale
        );
        assert_eq!(
            rejected(&sign(with(
                "auth_time",
                json!(NOW + CLOCK_SKEW_SECONDS + 1)
            ))),
            R::AuthTimeStale
        );
        let mut after_iat = claims("user-1");
        after_iat["iat"] = json!(NOW - 200);
        after_iat["auth_time"] = json!(NOW - 200 + CLOCK_SKEW_SECONDS + 1);
        assert_eq!(rejected(&sign(after_iat)), R::AuthTimeStale);
        // The transaction nonce must carry at least MIN_NONCE_BYTES, even when the token
        // repeats it exactly.
        for short in ["", "nonce-15-bytes!"] {
            assert!(short.len() < MIN_NONCE_BYTES);
            let token = sign(with("nonce", json!(short)));
            let expectation = LoginExpectation {
                nonce: short,
                ..expectation()
            };
            assert_eq!(
                verify_id_token(&route(), &token, &expectation).unwrap_err(),
                R::NonceTooShort
            );
        }
    }

    #[test]
    fn authenticated_since_needs_a_present_auth_time_after_the_start_and_inside_the_window() {
        let verified = |claims: serde_json::Value| {
            verify_id_token(
                &route(),
                &ed_token(&ed_header(ED_KID), &claims, 7),
                &expectation(),
            )
            .unwrap()
        };
        // auth_time is NOW - 10 in the default claims.
        assert!(verified(claims("user-1")).authenticated_since(NOW - 60, NOW));
        // An iat fallback never counts.
        assert!(!verified(without("auth_time")).authenticated_since(NOW - 60, NOW));
        // Before the start, beyond skew.
        assert!(
            !verified(claims("user-1")).authenticated_since(NOW - 10 + CLOCK_SKEW_SECONDS + 1, NOW)
        );
        // Older than the step-up window at use.
        let late = NOW - 10 + crate::subject::STEP_UP_MAX_AGE_SECONDS + 1;
        assert!(!verified(claims("user-1")).authenticated_since(NOW - 60, late));
    }

    #[test]
    fn max_age_requires_a_fresh_auth_time() {
        use ProviderLoginRejection as R;
        let fresh = LoginExpectation {
            max_age_seconds: Some(60),
            ..expectation()
        };
        let sign = |claims| ed_token(&ed_header(ED_KID), &claims, 7);
        assert!(verify_id_token(&route(), &valid_ed_token("user-1"), &fresh).is_ok());
        assert_eq!(
            verify_id_token(&route(), &sign(without("auth_time")), &fresh).unwrap_err(),
            R::AuthTimeMissing
        );
        assert_eq!(
            verify_id_token(&route(), &sign(with("auth_time", json!(NOW - 61))), &fresh)
                .unwrap_err(),
            R::AuthTimeStale
        );
        assert_eq!(
            verify_id_token(
                &route(),
                &sign(with("auth_time", json!(NOW + CLOCK_SKEW_SECONDS + 1))),
                &fresh
            )
            .unwrap_err(),
            R::AuthTimeStale
        );
        // Without max_age an absent auth_time falls back to iat.
        let verified =
            verify_id_token(&route(), &sign(without("auth_time")), &expectation()).unwrap();
        assert_eq!(verified.authenticated_at(), NOW - 5);
    }

    #[test]
    fn any_provider_subject_is_accepted_as_an_exact_digest_and_a_withdrawn_route_refuses() {
        use ProviderLoginRejection as R;
        let key_of = |sub: &str| {
            let verified = verify_id_token(&route(), &valid_ed_token(sub), &expectation()).unwrap();
            crate::domain::BindingKey::ExternalPrincipal(verified.principal).canonical()
        };
        // Real IdP subjects that are not canonical identifiers verify, and stay distinct.
        let auth0 = key_of("auth0|abc");
        let auth0_x = key_of("auth0|x");
        let unicode = key_of("ユーザー-ü-1");
        let near = key_of("auth0|abd");
        for key in [&auth0, &auth0_x, &unicode, &near] {
            assert!(!key.contains("auth0") && !key.contains('ü'), "{key}");
        }
        assert_ne!(auth0, auth0_x);
        assert_ne!(auth0, near);
        assert_ne!(auth0, unicode);
        assert_eq!(auth0, key_of("auth0|abc"));
        // Empty and oversized subjects refuse.
        assert_eq!(rejected(&valid_ed_token("")), R::SubjectInvalid);
        assert_eq!(
            rejected(&valid_ed_token(&"s".repeat(MAX_PROVIDER_SUBJECT_BYTES + 1))),
            R::SubjectInvalid
        );
        let mut withdrawn = route();
        withdrawn.withdraw().unwrap();
        assert_eq!(
            verify_id_token(&withdrawn, &valid_ed_token("user-1"), &expectation()).unwrap_err(),
            R::RouteWithdrawn
        );
    }

    #[test]
    fn a_rotated_key_set_drops_the_old_key() {
        let mut rotated = route();
        rotated.rotate(vec![ed_pinned("ed-2", 9)], NOW).unwrap();
        assert_eq!(
            verify_id_token(&rotated, &valid_ed_token("user-1"), &expectation()).unwrap_err(),
            ProviderLoginRejection::UnknownKey
        );
        let token = ed_token(&ed_header("ed-2"), &claims("user-1"), 9);
        assert_eq!(
            verify_id_token(&rotated, &token, &expectation())
                .unwrap()
                .key_set_version,
            2
        );
    }
}
