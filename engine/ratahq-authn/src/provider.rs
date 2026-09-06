//! The external-provider verification boundary, as data.
//!
//! # IN-PROCESS TRUST BOUNDARY — read this before reading anything else here
//!
//! **A caller that constructs a [`ProviderAssertion`] is asserting that the ceremony
//! happened.** [`ProviderAssertion`] is a plain struct with public fields; any code in the
//! same process can write `verification_outcome:
//! ProviderVerificationOutcome::VerifiedByExternalVerifier` and put any 64 hex characters in
//! `verifier_evidence_digest`. Sibling code **without** the route's configured adapter
//! verifying key cannot mint a [`VerifiedProviderAssertion`]: [`ProviderRoute::accept`]
//! requires a domain-separated ed25519 signature under that key over the assertion's
//! content digest. Setting the outcome enum alone is insufficient.
//!
//! This crate still verifies **no** provider protocol signature, **no** token, **no** PKCE
//! code verifier, **no** `state`/`nonce` challenge, and **no** attestation. Route admission
//! checks shape, binding, freshness, and adapter custody of the configured key — not the
//! provider's honesty or whether the ceremony happened. A process that holds the adapter
//! custody secret can still forge; the key is the residual trust floor.
//!
//! **The cryptographic provider verification is not in this module and is not in this
//! crate.** OIDC code exchange, ID-token signature and `alg` checking, JWKS freshness,
//! `state`/`nonce`/PKCE replay defense, issuer mix-up defense, exact redirect matching,
//! and the WebAuthn signature/challenge/origin/relying-party checks all live outside, in
//! the adapter that owns the protocol library. This is exactly how
//! [`ratahq_engine::execution`] models the executor: the boundary is modelled as data, and
//! the module's honesty depends on saying so rather than on simulating the step.
//!
//! What this module *does* own is the fail-closed admission of what an adapter hands back:
//!
//! - the assertion is a canonical, bounded, `deny_unknown_fields` record with a fixed
//!   schema version, so an unrecognised or extended shape refuses instead of being
//!   partially understood;
//! - it must carry a `verifier_evidence_digest` binding it to the external verification
//!   record, so an assertion can never be separated from the evidence that produced it;
//! - it is checked against a pre-registered [`ProviderRoute`] — exact issuer, provider
//!   namespace, application, canonical tenant, audience, permitted factor classes, freshness
//!   bound, user-verification requirement, and configured adapter verifying key — and every
//!   mismatch refuses;
//! - admission requires a valid adapter signature; the [`ProviderVerificationOutcome`] enum
//!   is recorded shape, not a trust gate.
//!
//! [`VerifiedProviderAssertion`] has no public constructor and no `Deserialize`. The only
//! way to obtain one is [`ProviderRoute::accept`], so the type system — not a code review —
//! guarantees that nothing downstream sees an assertion that skipped route admission.
//!
//! # Recorded limitations — preserved, not solved
//!
//! - Route admission establishes that a *registered adapter* with custody of the configured
//!   key reported a ceremony in a bounded, well-formed shape. It does not establish that the
//!   provider's signature was checked correctly, that the provider is honest, or that the
//!   ceremony happened. A compromised adapter with the key produces bytes indistinguishable
//!   from a sound one.
//! - `verifier_evidence_digest` binds an assertion to an evidence record; this crate never
//!   fetches, stores, or re-verifies that record. That binding is a hook for a later wave,
//!   not a completed control.

use std::collections::{BTreeMap, BTreeSet};

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    domain::{
        ApplicationId, CeremonyId, CredentialHandle, FactorClass, ProviderIssuerId,
        ProviderNamespaceId, TenantId, UnixSeconds, canonical_message, decode_hex, digest_of,
        encode_hex,
    },
    error::{
        AuthnError, REASON_ROUTE_FACTOR_CLASS_SET_EMPTY, REASON_ROUTE_MALFORMED_ADAPTER_KEY,
        REASON_ROUTE_ZERO_MAX_AGE,
    },
};

/// The only assertion schema this boundary accepts. A different version refuses; it is
/// never coerced. Version 2 integrity-binds the validity window, presence, verification,
/// and outcome fields that admission interprets.
pub const PROVIDER_ASSERTION_SCHEMA_VERSION: &str = "ratahq-provider-assertion/2";

/// Domain separator for adapter signatures over a provider assertion's content digest.
pub const PROVIDER_ASSERTION_SIGNING_DOMAIN: &str = "ratahq:authn:provider-assertion-sig:v1";

const VERIFICATION_KEY_BYTES: usize = 32;
const SIGNATURE_BYTES: usize = 64;

/// What the adapter reports about its own verification.
///
/// Only one arm is admissible. The others exist so an adapter can report an unfinished or
/// failed ceremony in the same shape, and be refused by name rather than by silence.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderVerificationOutcome {
    /// The out-of-crate verifier completed the protocol checks it owns and they passed.
    VerifiedByExternalVerifier,
    /// The adapter received a payload but did not complete verification.
    ReceivedUnverified,
    /// The adapter completed verification and it failed.
    VerificationFailed,
    /// The adapter could not reach a verdict within its freshness bound.
    VerifierUnavailable,
}

impl ProviderVerificationOutcome {
    /// Stable tag used in canonical signing bytes. Independent of serde so a rename
    /// cannot silently change what adapters sign.
    pub fn tag(self) -> &'static str {
        match self {
            Self::VerifiedByExternalVerifier => "verified-by-external-verifier",
            Self::ReceivedUnverified => "received-unverified",
            Self::VerificationFailed => "verification-failed",
            Self::VerifierUnavailable => "verifier-unavailable",
        }
    }
}

/// A provider assertion exactly as it arrives from an adapter. Nothing about this type is
/// trusted; it is data until a route admits it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderAssertion {
    /// Must equal [`PROVIDER_ASSERTION_SCHEMA_VERSION`].
    pub schema_version: String,
    /// The adapter-selected versioned subject namespace. A caller never chooses it.
    pub provider_namespace: ProviderNamespaceId,
    /// The exact issuer the ceremony ran against.
    pub issuer: ProviderIssuerId,
    /// The application the ceremony was bound to, and its canonical non-null tenant.
    pub application: ApplicationId,
    pub tenant: TenantId,
    /// The audience the assertion was minted for.
    pub audience: ApplicationId,
    /// The factor class exercised.
    pub factor_class: FactorClass,
    /// The single-use ceremony this assertion belongs to.
    pub ceremony: CeremonyId,
    /// The provider's credential/key identifier.
    pub credential_handle: CredentialHandle,
    /// When the ceremony authenticated, and when the assertion stops being usable.
    pub authenticated_at: UnixSeconds,
    pub assertion_expiry: UnixSeconds,
    /// Protocol facts, recorded as facts and never as scores.
    pub user_presence: bool,
    pub user_verification: bool,
    /// The adapter's own verdict about the verification it owns.
    pub verification_outcome: ProviderVerificationOutcome,
    /// `sha256:<hex>` binding this assertion to the external verification evidence record.
    pub verifier_evidence_digest: String,
}

impl ProviderAssertion {
    /// Every field admission interprets, in a fixed order. Schema v2 integrity-binds the
    /// validity window, presence, verification, and outcome in addition to identity.
    fn integrity_fields(&self) -> Vec<String> {
        vec![
            self.schema_version.clone(),
            self.provider_namespace.to_string(),
            self.issuer.to_string(),
            self.application.to_string(),
            self.tenant.to_string(),
            self.audience.to_string(),
            self.factor_class.tag().to_owned(),
            self.ceremony.to_string(),
            self.credential_handle.to_string(),
            self.verifier_evidence_digest.clone(),
            self.authenticated_at.to_string(),
            self.assertion_expiry.to_string(),
            if self.user_presence {
                "user-present"
            } else {
                "user-absent"
            }
            .to_owned(),
            if self.user_verification {
                "user-verified"
            } else {
                "user-presence-only"
            }
            .to_owned(),
            self.verification_outcome.tag().to_owned(),
        ]
    }

    /// The assertion's content-derived identity, `sha256:<hex>`.
    pub fn assertion_digest(&self) -> String {
        let fields = self.integrity_fields();
        crate::domain::digest_of(ASSERTION_DIGEST_DOMAIN, fields.iter().map(String::as_str))
    }

    /// The exact bytes the adapter signs under [`PROVIDER_ASSERTION_SIGNING_DOMAIN`].
    pub fn signing_message(&self) -> Vec<u8> {
        canonical_message(
            PROVIDER_ASSERTION_SIGNING_DOMAIN,
            [self.assertion_digest().as_str()],
        )
    }
}

/// Exported so the workspace-wide domain-distinctness check in `ratahq-service` compares the
/// real constant instead of a duplicated literal that could silently drift or collide.
pub const ASSERTION_DIGEST_DOMAIN: &str = "ratahq:authn:provider-assertion:v1";
/// Domain separator for the stable route identity (issuer/application/audience binding).
pub const PROVIDER_ROUTE_IDENTITY_DOMAIN: &str = "ratahq:authn:provider-route-identity:v1";

/// Why one assertion was not admitted by a route.
///
/// A rejection is not an [`AuthnError`]: it is a per-assertion outcome that a caller
/// records and counts. Every arm is non-enumerating from the outside — the caller is
/// expected to collapse them to one stable failure for an end user — but they are
/// distinguishable internally so an operator can tell a misconfiguration from an attack.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum AssertionRejection {
    /// The schema version is not the one this boundary accepts.
    SchemaVersionUnknown,
    /// The adapter did not report a completed external verification.
    NotVerifiedByExternalVerifier,
    /// The assertion's namespace, issuer, application, tenant, or audience is not the
    /// route's.
    RouteBindingMismatch,
    /// The route does not permit the asserted factor class.
    FactorClassNotPermitted,
    /// The route requires user verification and the assertion carries only presence.
    UserVerificationMissing,
    /// The assertion expired, or is not yet valid, at the evaluated instant.
    OutsideValidityWindow,
    /// The assertion is older than the route's maximum accepted age.
    StaleBeyondMaxAge,
    /// The evidence digest is not `sha256:<64 lowercase hex>`, so the assertion is not
    /// bound to any verification record.
    EvidenceDigestMalformed,
    /// The adapter signature is not 128 lowercase hex characters.
    MalformedSignature,
    /// The adapter signature does not verify under the route's configured verifying key.
    SignatureInvalid,
}

/// One pre-registered provider route: the operator-declared policy an assertion is admitted
/// against. Every field is configuration; none of it is supplied alongside the assertion.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderRouteWire {
    pub provider_namespace: ProviderNamespaceId,
    pub issuer: ProviderIssuerId,
    pub application: ApplicationId,
    pub tenant: TenantId,
    pub audience: ApplicationId,
    pub permitted_factor_classes: BTreeSet<FactorClass>,
    pub require_user_verification: bool,
    /// Maximum accepted age of an assertion, in seconds. Must be nonzero.
    pub max_assertion_age_seconds: u64,
    /// Accepted clock skew, in seconds, applied to both ends of the validity window.
    pub accepted_clock_skew_seconds: u64,
    /// 64 lowercase hex characters of the ed25519 verifying key for this route's adapter.
    /// Admission requires a signature under this key; sibling code without custody of the
    /// corresponding secret cannot mint a [`VerifiedProviderAssertion`].
    pub adapter_verifying_key_hex: String,
}

/// A validated provider route.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(try_from = "ProviderRouteWire", into = "ProviderRouteWire")]
pub struct ProviderRoute {
    wire: ProviderRouteWire,
    adapter_verifying_key: VerifyingKey,
}

impl From<ProviderRoute> for ProviderRouteWire {
    fn from(route: ProviderRoute) -> Self {
        route.wire
    }
}

impl TryFrom<ProviderRouteWire> for ProviderRoute {
    type Error = AuthnError;

    fn try_from(wire: ProviderRouteWire) -> Result<Self, Self::Error> {
        ProviderRoute::new(wire)
    }
}

impl ProviderRoute {
    pub fn new(wire: ProviderRouteWire) -> Result<Self, AuthnError> {
        let refuse = |reason_class: &'static str, detail: String| {
            Err(AuthnError::ProviderRouteRefused {
                route: format!("{}@{}", wire.provider_namespace, wire.issuer),
                reason_class,
                detail,
            })
        };
        if wire.permitted_factor_classes.is_empty() {
            return refuse(
                REASON_ROUTE_FACTOR_CLASS_SET_EMPTY,
                "a route that permits no factor class can never admit an assertion".to_owned(),
            );
        }
        if wire.max_assertion_age_seconds == 0 {
            return refuse(
                REASON_ROUTE_ZERO_MAX_AGE,
                "a zero maximum assertion age is never satisfiable".to_owned(),
            );
        }
        let key_bytes = match decode_hex::<VERIFICATION_KEY_BYTES>(&wire.adapter_verifying_key_hex)
        {
            Some(bytes) => bytes,
            None => {
                return refuse(
                    REASON_ROUTE_MALFORMED_ADAPTER_KEY,
                    "adapter verifying key is not 64 lowercase hex characters".to_owned(),
                );
            }
        };
        let adapter_verifying_key = match VerifyingKey::from_bytes(&key_bytes) {
            Ok(key) => key,
            Err(_) => {
                return refuse(
                    REASON_ROUTE_MALFORMED_ADAPTER_KEY,
                    "adapter verifying key is not a canonical ed25519 key".to_owned(),
                );
            }
        };
        Ok(Self {
            wire,
            adapter_verifying_key,
        })
    }

    pub fn provider_namespace(&self) -> &ProviderNamespaceId {
        &self.wire.provider_namespace
    }

    pub fn application(&self) -> &ApplicationId {
        &self.wire.application
    }

    pub fn tenant(&self) -> &TenantId {
        &self.wire.tenant
    }

    /// Content fingerprint of this exact route configuration. Deterministic because the
    /// wire form is built from ordered collections.
    pub fn fingerprint(&self) -> String {
        let bytes = serde_json::to_vec(&self.wire).unwrap_or_default();
        format!("sha256:{:x}", Sha256::digest(bytes))
    }

    /// Stable identity of this route independent of key material, freshness, and
    /// factor-class policy. Replacement is keyed by this identity; additive registration
    /// is keyed by [`Self::fingerprint`].
    pub fn identity(&self) -> String {
        digest_of(
            PROVIDER_ROUTE_IDENTITY_DOMAIN,
            [
                self.wire.provider_namespace.as_str(),
                self.wire.issuer.as_str(),
                self.wire.application.as_str(),
                self.wire.tenant.as_str(),
                self.wire.audience.as_str(),
            ],
        )
    }

    /// The only path from an adapter-supplied [`ProviderAssertion`] to a
    /// [`VerifiedProviderAssertion`]. Every check is fail-closed and every failure is
    /// named. Admission requires a valid adapter signature under the route's configured
    /// verifying key; the [`ProviderVerificationOutcome`] enum alone is not sufficient.
    pub fn accept(
        &self,
        assertion: &ProviderAssertion,
        adapter_signature_hex: &str,
        now: UnixSeconds,
    ) -> Result<VerifiedProviderAssertion, AssertionRejection> {
        if assertion.schema_version != PROVIDER_ASSERTION_SCHEMA_VERSION {
            return Err(AssertionRejection::SchemaVersionUnknown);
        }
        if assertion.provider_namespace != self.wire.provider_namespace
            || assertion.issuer != self.wire.issuer
            || assertion.application != self.wire.application
            || assertion.tenant != self.wire.tenant
            || assertion.audience != self.wire.audience
        {
            return Err(AssertionRejection::RouteBindingMismatch);
        }
        if !self
            .wire
            .permitted_factor_classes
            .contains(&assertion.factor_class)
        {
            return Err(AssertionRejection::FactorClassNotPermitted);
        }
        if self.wire.require_user_verification && !assertion.user_verification {
            return Err(AssertionRejection::UserVerificationMissing);
        }
        let digest_hex = assertion
            .verifier_evidence_digest
            .strip_prefix("sha256:")
            .ok_or(AssertionRejection::EvidenceDigestMalformed)?;
        decode_hex::<32>(digest_hex).ok_or(AssertionRejection::EvidenceDigestMalformed)?;

        let signature_bytes = decode_hex::<SIGNATURE_BYTES>(adapter_signature_hex)
            .ok_or(AssertionRejection::MalformedSignature)?;
        let signature = Signature::from_bytes(&signature_bytes);
        self.adapter_verifying_key
            .verify_strict(&assertion.signing_message(), &signature)
            .map_err(|_| AssertionRejection::SignatureInvalid)?;

        let skew = self.wire.accepted_clock_skew_seconds;
        // The window must be well-formed: an assertion whose authentication instant is not
        // strictly before its expiry has an empty or inverted validity window and is refused
        // outright, rather than being rescued by saturating arithmetic.
        if assertion.authenticated_at.as_u64() >= assertion.assertion_expiry.as_u64() {
            return Err(AssertionRejection::OutsideValidityWindow);
        }
        // Both skewed bounds are computed with checked arithmetic; an overflow means no
        // bounded window exists, so the assertion is refused rather than silently widened.
        let now_plus_skew = now
            .as_u64()
            .checked_add(skew)
            .ok_or(AssertionRejection::OutsideValidityWindow)?;
        if now_plus_skew < assertion.authenticated_at.as_u64() {
            return Err(AssertionRejection::OutsideValidityWindow);
        }
        let expiry_plus_skew = assertion
            .assertion_expiry
            .as_u64()
            .checked_add(skew)
            .ok_or(AssertionRejection::OutsideValidityWindow)?;
        if now.as_u64() >= expiry_plus_skew {
            return Err(AssertionRejection::OutsideValidityWindow);
        }
        let age = now
            .as_u64()
            .saturating_sub(assertion.authenticated_at.as_u64());
        if age > self.wire.max_assertion_age_seconds {
            return Err(AssertionRejection::StaleBeyondMaxAge);
        }

        Ok(VerifiedProviderAssertion {
            assertion: assertion.clone(),
            route_fingerprint: self.fingerprint(),
        })
    }
}

/// An assertion that a pre-registered route admitted.
///
/// No public constructor, no `Deserialize`. Admission is not truth: this says the route
/// accepted a well-formed, bound, fresh report from a registered adapter, never that the
/// provider is honest or that the human is who the provider says.
///
/// # An admitted assertion is single-use
///
/// Deliberately **not `Clone`**, and
/// [`AuthenticationFact::from_verified_assertion`](crate::fact::AuthenticationFact::from_verified_assertion)
/// takes it **by value**. One admission therefore yields at most one authentication fact:
/// there is no way to hold an admitted assertion and mint from it twice, because minting
/// consumes it. Before this, admission was borrowed and the value was `Clone`, so a single
/// admitted assertion minted arbitrarily many facts — each with its own digest — and only the
/// ceremony key of the consumption ledger stood between that and a stream of sessions.
///
/// Re-admitting the *same* [`ProviderAssertion`] through [`ProviderRoute::accept`] produces a
/// fresh value, which is intended: downstream authority state, rather than this admission
/// wrapper, durably consumes the ceremony when it funds a session or recovery challenge.
#[derive(Debug, Eq, PartialEq, Serialize)]
pub struct VerifiedProviderAssertion {
    assertion: ProviderAssertion,
    /// Fingerprint of the exact route that admitted it, so an assertion accepted under one
    /// route cannot be laundered into another that happens to share identifiers.
    route_fingerprint: String,
}

impl VerifiedProviderAssertion {
    pub fn assertion(&self) -> &ProviderAssertion {
        &self.assertion
    }

    pub fn route_fingerprint(&self) -> &str {
        &self.route_fingerprint
    }

    /// Dedicated outcome check. Admission records the enum as shape and still admits a
    /// correctly signed `NotVerified` report; this check is the trust gate for callers that
    /// require completed external verification. Tampering with the enum on a signed
    /// assertion is a signature failure, not a way around this check.
    pub fn require_verified_by_external_verifier(&self) -> Result<(), AssertionRejection> {
        match self.assertion.verification_outcome {
            ProviderVerificationOutcome::VerifiedByExternalVerifier => Ok(()),
            _ => Err(AssertionRejection::NotVerifiedByExternalVerifier),
        }
    }
}

/// The adapter's signing key for provider assertions, supplied by custody/configuration.
///
/// No `Serialize`, redacted `Debug`. Production key material comes from custody; this crate
/// never generates or rotates it. Sibling code without custody of the secret cannot sign
/// assertions a route will admit.
pub struct AdapterSigner {
    key: SigningKey,
}

impl AdapterSigner {
    pub fn from_custody_secret(secret: [u8; 32]) -> Self {
        Self {
            key: SigningKey::from_bytes(&secret),
        }
    }

    /// The public half, as it would be recorded in route configuration.
    pub fn verifying_key_hex(&self) -> String {
        encode_hex(self.key.verifying_key().as_bytes())
    }

    /// A domain-separated signature over the assertion's content digest, as 128 lowercase
    /// hex characters.
    pub fn sign_assertion(&self, assertion: &ProviderAssertion) -> String {
        encode_hex(&self.key.sign(&assertion.signing_message()).to_bytes())
    }
}

impl std::fmt::Debug for AdapterSigner {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AdapterSigner")
            .field("key", &"<redacted>")
            .finish()
    }
}

/// The set of provider routes an operator has **currently** registered.
///
/// A route fingerprint recorded on an authentication fact at ceremony time says which policy
/// admitted the assertion *then*. It says nothing about now. Session issuance therefore
/// consults this registry at the moment of use: a fact whose route has since been withdrawn,
/// or edited in any field the fingerprint covers — issuer, namespace, application, tenant,
/// audience, permitted factor classes, the user-verification requirement, the freshness bound,
/// the accepted skew, or the adapter verifying key — no longer issues anything.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub struct ProviderRouteRegistry {
    routes: BTreeMap<String, ProviderRoute>,
}

impl ProviderRouteRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register one route under its own content fingerprint. Registration is **additive**:
    /// an edited configuration inserts a new fingerprint and leaves any previous
    /// fingerprint for the same identity registered. Use [`Self::replace`] when the
    /// documented rotation procedure must make the old fingerprint unusable.
    pub fn register(&mut self, route: ProviderRoute) -> &mut Self {
        self.routes.insert(route.fingerprint(), route);
        self
    }

    /// Atomically replace the route for this configuration's stable identity. Every
    /// previously registered fingerprint with the same identity is removed, then the new
    /// fingerprint is inserted. The removed fingerprint is unusable for issuance.
    pub fn replace(&mut self, route: ProviderRoute) -> Option<ProviderRoute> {
        let identity = route.identity();
        let stale: Vec<String> = self
            .routes
            .iter()
            .filter(|(_, existing)| existing.identity() == identity)
            .map(|(fingerprint, _)| fingerprint.clone())
            .collect();
        let mut last = None;
        for fingerprint in stale {
            last = self.routes.remove(&fingerprint);
        }
        self.routes.insert(route.fingerprint(), route);
        last
    }

    /// Withdraw a route by its fingerprint. A fact admitted under it stops issuing.
    pub fn withdraw(&mut self, fingerprint: &str) -> bool {
        self.routes.remove(fingerprint).is_some()
    }

    /// Whether this exact route configuration is registered right now.
    pub fn contains_fingerprint(&self, fingerprint: &str) -> bool {
        self.routes.contains_key(fingerprint)
    }

    pub fn len(&self) -> usize {
        self.routes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.routes.is_empty()
    }

    pub fn fingerprints(&self) -> impl Iterator<Item = &str> {
        self.routes.keys().map(String::as_str)
    }

    pub(crate) fn routes_wire(&self) -> Vec<ProviderRouteWire> {
        self.routes
            .values()
            .map(|route| route.clone().into())
            .collect()
    }
}

impl FromIterator<ProviderRoute> for ProviderRouteRegistry {
    fn from_iter<I: IntoIterator<Item = ProviderRoute>>(routes: I) -> Self {
        let mut registry = Self::new();
        for route in routes {
            registry.register(route);
        }
        registry
    }
}

#[cfg(test)]
pub(crate) mod fixture {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::assurance::fixture::{NAMESPACE_FIRST_PARTY, namespace};

    pub(crate) const ISSUER: &str = "issuer.first-party-relying-party";
    pub(crate) const APPLICATION: &str = "app.membership-console";
    pub(crate) const TENANT: &str = "tenant.singleton";
    pub(crate) const EVIDENCE_DIGEST: &str =
        "sha256:1111111111111111111111111111111111111111111111111111111111111111";

    pub(crate) fn application() -> ApplicationId {
        ApplicationId::new(APPLICATION).unwrap()
    }

    pub(crate) fn tenant() -> TenantId {
        TenantId::new(TENANT).unwrap()
    }

    pub(crate) fn adapter_signer() -> AdapterSigner {
        AdapterSigner::from_custody_secret([3u8; 32])
    }

    pub(crate) fn route() -> ProviderRoute {
        let signer = adapter_signer();
        ProviderRoute::new(ProviderRouteWire {
            provider_namespace: namespace(NAMESPACE_FIRST_PARTY),
            issuer: ProviderIssuerId::new(ISSUER).unwrap(),
            application: application(),
            tenant: tenant(),
            audience: application(),
            permitted_factor_classes: BTreeSet::from([FactorClass::Passkey]),
            require_user_verification: true,
            max_assertion_age_seconds: 120,
            accepted_clock_skew_seconds: 5,
            adapter_verifying_key_hex: signer.verifying_key_hex(),
        })
        .unwrap()
    }

    /// A route that admits presence-only passkey ceremonies. Used to prove UV is a fact of
    /// the assertion, not of the AdditionalPasskey label.
    pub(crate) fn presence_route() -> ProviderRoute {
        let mut wire: ProviderRouteWire = route().into();
        wire.require_user_verification = false;
        ProviderRoute::new(wire).unwrap()
    }

    pub(crate) fn sign_assertion(assertion: &ProviderAssertion) -> String {
        adapter_signer().sign_assertion(assertion)
    }

    pub(crate) fn accept_assertion(
        route: &ProviderRoute,
        assertion: &ProviderAssertion,
        now: UnixSeconds,
    ) -> VerifiedProviderAssertion {
        let signature = sign_assertion(assertion);
        route.accept(assertion, &signature, now).unwrap()
    }

    /// A registry holding exactly the fixture route, as an operator would have it while the
    /// route is live.
    pub(crate) fn registry() -> ProviderRouteRegistry {
        ProviderRouteRegistry::from_iter([route()])
    }

    pub(crate) fn assertion() -> ProviderAssertion {
        ProviderAssertion {
            schema_version: PROVIDER_ASSERTION_SCHEMA_VERSION.to_owned(),
            provider_namespace: namespace(NAMESPACE_FIRST_PARTY),
            issuer: ProviderIssuerId::new(ISSUER).unwrap(),
            application: application(),
            tenant: tenant(),
            audience: application(),
            factor_class: FactorClass::Passkey,
            ceremony: CeremonyId::new("ceremony.0001").unwrap(),
            credential_handle: CredentialHandle::new("credential.aaa-001").unwrap(),
            authenticated_at: UnixSeconds::new(1_000),
            assertion_expiry: UnixSeconds::new(1_300),
            user_presence: true,
            user_verification: true,
            verification_outcome: ProviderVerificationOutcome::VerifiedByExternalVerifier,
            verifier_evidence_digest: EVIDENCE_DIGEST.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::{fixture::*, *};
    use crate::assurance::fixture::{NAMESPACE_PARTNER_OIDC, namespace};

    const NOW: UnixSeconds = UnixSeconds::new(1_010);

    #[test]
    fn a_route_admits_a_bound_fresh_assertion_with_a_valid_adapter_signature() {
        let route = route();
        let base_assertion = assertion();
        let signature = sign_assertion(&base_assertion);
        let verified = route.accept(&base_assertion, &signature, NOW).unwrap();
        assert_eq!(verified.assertion(), &base_assertion);
        assert_eq!(verified.route_fingerprint(), route.fingerprint());
        assert!(verified.route_fingerprint().starts_with("sha256:"));
    }

    #[test]
    fn the_outcome_enum_alone_does_not_admit_without_a_signature() {
        let route = route();
        let base_assertion = assertion();
        assert_eq!(
            route.accept(&base_assertion, "", NOW),
            Err(AssertionRejection::MalformedSignature)
        );
        for outcome in [
            ProviderVerificationOutcome::VerifiedByExternalVerifier,
            ProviderVerificationOutcome::ReceivedUnverified,
            ProviderVerificationOutcome::VerificationFailed,
            ProviderVerificationOutcome::VerifierUnavailable,
        ] {
            let mut unverified_shape = base_assertion.clone();
            unverified_shape.verification_outcome = outcome;
            assert_eq!(
                route.accept(&unverified_shape, "", NOW),
                Err(AssertionRejection::MalformedSignature),
                "{outcome:?} without signature must refuse"
            );
        }
    }

    #[test]
    fn a_valid_signature_admits_regardless_of_outcome_enum() {
        let route = route();
        let mut received = assertion();
        received.verification_outcome = ProviderVerificationOutcome::ReceivedUnverified;
        let signature = sign_assertion(&received);
        let admitted = route.accept(&received, &signature, NOW).unwrap();
        assert_eq!(
            admitted.require_verified_by_external_verifier(),
            Err(AssertionRejection::NotVerifiedByExternalVerifier),
            "outcome remains informational for admission but the dedicated check fails"
        );
        let mut tampered = received.clone();
        tampered.verification_outcome = ProviderVerificationOutcome::VerifiedByExternalVerifier;
        assert_eq!(
            route.accept(&tampered, &signature, NOW),
            Err(AssertionRejection::SignatureInvalid),
            "tampering with a signed outcome invalidates the signature"
        );
        let verified_shape = assertion();
        let verified = route
            .accept(&verified_shape, &sign_assertion(&verified_shape), NOW)
            .unwrap();
        assert!(verified.require_verified_by_external_verifier().is_ok());
    }

    #[test]
    fn adapter_signature_faults_each_refuse() {
        let route = route();
        let assertion = assertion();
        let valid = sign_assertion(&assertion);

        assert_eq!(
            route.accept(&assertion, "not-hex", NOW),
            Err(AssertionRejection::MalformedSignature)
        );

        let wrong_key = AdapterSigner::from_custody_secret([9u8; 32]);
        let wrong_sig = wrong_key.sign_assertion(&assertion);
        assert_eq!(
            route.accept(&assertion, &wrong_sig, NOW),
            Err(AssertionRejection::SignatureInvalid)
        );

        let mut tampered = assertion.clone();
        tampered.credential_handle = CredentialHandle::new("credential.tampered").unwrap();
        assert_eq!(
            route.accept(&tampered, &valid, NOW),
            Err(AssertionRejection::SignatureInvalid)
        );
    }

    #[test]
    fn every_route_binding_mismatch_refuses() {
        let route = route();
        let other_app = ApplicationId::new("app.other").unwrap();

        let mut namespace_swap = assertion();
        namespace_swap.provider_namespace = namespace(NAMESPACE_PARTNER_OIDC);
        let mut issuer_swap = assertion();
        issuer_swap.issuer = ProviderIssuerId::new("issuer.hostile").unwrap();
        let mut application_swap = assertion();
        application_swap.application = other_app.clone();
        let mut tenant_swap = assertion();
        tenant_swap.tenant = TenantId::new("tenant.other").unwrap();
        let mut audience_swap = assertion();
        audience_swap.audience = other_app;

        for mutated in [
            namespace_swap,
            issuer_swap,
            application_swap,
            tenant_swap,
            audience_swap,
        ] {
            assert_eq!(
                route.accept(&mutated, &sign_assertion(&mutated), NOW),
                Err(AssertionRejection::RouteBindingMismatch)
            );
        }
    }

    #[test]
    fn shape_freshness_and_user_verification_faults_each_refuse() {
        let route = route();

        let mut wrong_schema = assertion();
        wrong_schema.schema_version = "ratahq-provider-assertion/1".to_owned();
        assert_eq!(
            route.accept(&wrong_schema, &sign_assertion(&wrong_schema), NOW),
            Err(AssertionRejection::SchemaVersionUnknown)
        );

        let mut wrong_class = assertion();
        wrong_class.factor_class = FactorClass::PasswordEquivalent;
        assert_eq!(
            route.accept(&wrong_class, &sign_assertion(&wrong_class), NOW),
            Err(AssertionRejection::FactorClassNotPermitted)
        );

        let mut presence_only = assertion();
        presence_only.user_verification = false;
        assert_eq!(
            route.accept(&presence_only, &sign_assertion(&presence_only), NOW),
            Err(AssertionRejection::UserVerificationMissing)
        );

        let mut unbound_evidence = assertion();
        unbound_evidence.verifier_evidence_digest = "not-a-digest".to_owned();
        assert_eq!(
            route.accept(&unbound_evidence, &sign_assertion(&unbound_evidence), NOW),
            Err(AssertionRejection::EvidenceDigestMalformed)
        );

        // Expired, and not-yet-valid beyond the accepted skew.
        assert_eq!(
            route.accept(
                &assertion(),
                &sign_assertion(&assertion()),
                UnixSeconds::new(1_400)
            ),
            Err(AssertionRejection::OutsideValidityWindow)
        );
        assert_eq!(
            route.accept(
                &assertion(),
                &sign_assertion(&assertion()),
                UnixSeconds::new(990)
            ),
            Err(AssertionRejection::OutsideValidityWindow)
        );

        // Inside its own validity window but older than the route's freshness bound.
        assert_eq!(
            route.accept(
                &assertion(),
                &sign_assertion(&assertion()),
                UnixSeconds::new(1_200)
            ),
            Err(AssertionRejection::StaleBeyondMaxAge)
        );
    }

    #[test]
    fn a_malformed_adapter_key_refuses_at_construction() {
        let mut wire: ProviderRouteWire = route().into();
        wire.adapter_verifying_key_hex = "not-a-key".to_owned();
        assert!(matches!(
            ProviderRoute::new(wire).unwrap_err(),
            AuthnError::ProviderRouteRefused {
                reason_class: REASON_ROUTE_MALFORMED_ADAPTER_KEY,
                ..
            }
        ));
    }

    #[test]
    fn an_unsatisfiable_route_is_refused_at_construction() {
        let mut no_class: ProviderRouteWire = route().into();
        no_class.permitted_factor_classes.clear();
        assert!(matches!(
            ProviderRoute::new(no_class).unwrap_err(),
            AuthnError::ProviderRouteRefused {
                reason_class: REASON_ROUTE_FACTOR_CLASS_SET_EMPTY,
                ..
            }
        ));

        let mut zero_age: ProviderRouteWire = route().into();
        zero_age.max_assertion_age_seconds = 0;
        assert!(matches!(
            ProviderRoute::new(zero_age).unwrap_err(),
            AuthnError::ProviderRouteRefused {
                reason_class: REASON_ROUTE_ZERO_MAX_AGE,
                ..
            }
        ));
    }

    #[test]
    fn an_inverted_or_overflowing_validity_window_is_refused() {
        let route = route();

        // Regression (finding 4): authenticated_at=100, expiry=50, now=75, skew=100. Under
        // saturating arithmetic the old code accepted this inverted window and saturated the
        // age to zero. A window whose authentication instant is not strictly before its
        // expiry must be refused outright.
        let mut inverted = assertion();
        inverted.authenticated_at = UnixSeconds::new(100);
        inverted.assertion_expiry = UnixSeconds::new(50);
        let mut skewed: ProviderRouteWire = route.clone().into();
        skewed.accepted_clock_skew_seconds = 100;
        skewed.max_assertion_age_seconds = 1_000;
        let skewed_route = ProviderRoute::new(skewed).unwrap();
        assert_eq!(
            skewed_route.accept(&inverted, &sign_assertion(&inverted), UnixSeconds::new(75)),
            Err(AssertionRejection::OutsideValidityWindow),
            "an inverted window is refused rather than rescued by saturation"
        );

        // Equal authentication and expiry instants are an empty window, also refused.
        let mut degenerate = assertion();
        degenerate.authenticated_at = UnixSeconds::new(1_000);
        degenerate.assertion_expiry = UnixSeconds::new(1_000);
        assert_eq!(
            route.accept(
                &degenerate,
                &sign_assertion(&degenerate),
                UnixSeconds::new(1_000)
            ),
            Err(AssertionRejection::OutsideValidityWindow)
        );

        // An expiry that overflows when the skew is added yields no bounded window, so it is
        // refused rather than silently widened.
        let mut overflowing = assertion();
        overflowing.authenticated_at = UnixSeconds::new(1_000);
        overflowing.assertion_expiry = UnixSeconds::new(u64::MAX);
        let mut wide: ProviderRouteWire = route.clone().into();
        wide.accepted_clock_skew_seconds = 5;
        let wide_route = ProviderRoute::new(wide).unwrap();
        assert_eq!(
            wide_route.accept(
                &overflowing,
                &sign_assertion(&overflowing),
                UnixSeconds::new(2_000)
            ),
            Err(AssertionRejection::OutsideValidityWindow)
        );
    }

    #[test]
    fn a_route_registry_tracks_the_exact_registered_configuration() {
        // Regression (finding 3): the registry is what session issuance re-consults at the
        // moment of use. Editing a route changes its fingerprint, so the configuration a fact
        // was admitted under stops being registered — it is not silently carried forward.
        let route = route();
        let mut registry = ProviderRouteRegistry::from_iter([route.clone()]);
        assert!(registry.contains_fingerprint(&route.fingerprint()));
        assert_eq!(registry.len(), 1);

        let mut tightened: ProviderRouteWire = route.clone().into();
        tightened.max_assertion_age_seconds = 30;
        let tightened = ProviderRoute::new(tightened).unwrap();
        assert_ne!(tightened.fingerprint(), route.fingerprint());
        registry.register(tightened.clone());
        assert_eq!(
            registry.len(),
            2,
            "an edit is a new registration, not an update"
        );

        assert!(registry.withdraw(&route.fingerprint()));
        assert!(!registry.contains_fingerprint(&route.fingerprint()));
        assert!(registry.contains_fingerprint(&tightened.fingerprint()));
        assert!(!registry.withdraw(&route.fingerprint()));
        assert!(!ProviderRouteRegistry::new().contains_fingerprint(&route.fingerprint()));
        assert!(ProviderRouteRegistry::new().is_empty());
        assert_eq!(
            registry.fingerprints().collect::<Vec<_>>(),
            vec![tightened.fingerprint().as_str()]
        );
    }

    #[test]
    fn assertions_round_trip_and_their_digest_tracks_every_identity_field() {
        let assertion = assertion();
        let encoded = serde_json::to_string(&assertion).unwrap();
        let decoded: ProviderAssertion = serde_json::from_str(&encoded).unwrap();
        assert_eq!(assertion, decoded);
        assert_eq!(assertion.assertion_digest(), decoded.assertion_digest());
        assert!(
            serde_json::from_str::<ProviderAssertion>(&encoded.replace('{', "{\"extra\":1,"))
                .is_err(),
            "deny_unknown_fields must refuse an extended shape"
        );

        let mut other_credential = assertion.clone();
        other_credential.credential_handle = CredentialHandle::new("credential.aaa-002").unwrap();
        assert_ne!(
            assertion.assertion_digest(),
            other_credential.assertion_digest()
        );
        let mut presence_only = assertion.clone();
        presence_only.user_verification = false;
        assert_ne!(
            assertion.assertion_digest(),
            presence_only.assertion_digest()
        );
        let mut later = assertion.clone();
        later.authenticated_at = UnixSeconds::new(1_001);
        assert_ne!(assertion.assertion_digest(), later.assertion_digest());
        let mut other_outcome = assertion.clone();
        other_outcome.verification_outcome = ProviderVerificationOutcome::ReceivedUnverified;
        assert_ne!(
            assertion.assertion_digest(),
            other_outcome.assertion_digest()
        );
    }

    #[test]
    fn remediation_sec_01_each_security_field_independently_invalidates_the_signature() {
        let permissive = presence_route();
        let original = assertion();
        let signature = sign_assertion(&original);

        let mut authenticated_at = original.clone();
        authenticated_at.authenticated_at = UnixSeconds::new(1_001);
        let mut assertion_expiry = original.clone();
        assertion_expiry.assertion_expiry = UnixSeconds::new(1_301);
        let mut user_presence = original.clone();
        user_presence.user_presence = false;
        let mut user_verification = original.clone();
        user_verification.user_verification = false;
        let mut verification_outcome = original.clone();
        verification_outcome.verification_outcome = ProviderVerificationOutcome::ReceivedUnverified;

        for (field, mutated) in [
            ("authenticated_at", authenticated_at),
            ("assertion_expiry", assertion_expiry),
            ("user_presence", user_presence),
            ("user_verification", user_verification),
            ("verification_outcome", verification_outcome),
        ] {
            assert_eq!(
                permissive.accept(&mutated, &signature, NOW),
                Err(AssertionRejection::SignatureInvalid),
                "{field} must be integrity-bound"
            );
            assert!(
                permissive
                    .accept(&mutated, &sign_assertion(&mutated), NOW)
                    .is_ok(),
                "a correctly signed {field} mutation must still admit under a permissive route"
            );
        }

        let mut v1 = original.clone();
        v1.schema_version = "ratahq-provider-assertion/1".to_owned();
        assert_eq!(
            permissive.accept(&v1, &sign_assertion(&v1), NOW),
            Err(AssertionRejection::SchemaVersionUnknown)
        );
    }

    #[test]
    fn remediation_sec_01_exclusive_expiry_and_skew_are_signed() {
        let mut wire: ProviderRouteWire = route().into();
        wire.accepted_clock_skew_seconds = 0;
        wire.max_assertion_age_seconds = 10_000;
        let exclusive = ProviderRoute::new(wire).unwrap();
        let assertion = assertion();
        let signature = sign_assertion(&assertion);
        assert!(
            exclusive
                .accept(&assertion, &signature, UnixSeconds::new(1_299))
                .is_ok()
        );
        assert_eq!(
            exclusive.accept(&assertion, &signature, UnixSeconds::new(1_300)),
            Err(AssertionRejection::OutsideValidityWindow),
            "expiry is exclusive"
        );

        let mut skewed: ProviderRouteWire = route().into();
        skewed.accepted_clock_skew_seconds = 5;
        skewed.max_assertion_age_seconds = 10_000;
        let skewed = ProviderRoute::new(skewed).unwrap();
        assert!(
            skewed
                .accept(&assertion, &signature, UnixSeconds::new(1_304))
                .is_ok(),
            "within skew the signed expiry still admits"
        );
        assert_eq!(
            skewed.accept(&assertion, &signature, UnixSeconds::new(1_305)),
            Err(AssertionRejection::OutsideValidityWindow),
            "beyond skew the signed expiry refuses"
        );
    }

    #[test]
    fn remediation_sec_01_overflow_windows_fail_closed() {
        let route = route();
        let mut overflowing = assertion();
        overflowing.authenticated_at = UnixSeconds::new(1_000);
        overflowing.assertion_expiry = UnixSeconds::new(u64::MAX);
        assert_eq!(
            route.accept(
                &overflowing,
                &sign_assertion(&overflowing),
                UnixSeconds::new(2_000)
            ),
            Err(AssertionRejection::OutsideValidityWindow)
        );
        let mut inverted = assertion();
        inverted.authenticated_at = UnixSeconds::new(1_300);
        inverted.assertion_expiry = UnixSeconds::new(1_000);
        assert_eq!(
            route.accept(
                &inverted,
                &sign_assertion(&inverted),
                UnixSeconds::new(1_010)
            ),
            Err(AssertionRejection::OutsideValidityWindow)
        );
    }

    #[test]
    fn remediation_sec_11_replace_removes_the_old_fingerprint() {
        let route = route();
        let old_fingerprint = route.fingerprint();
        let mut registry = ProviderRouteRegistry::from_iter([route.clone()]);
        let mut tightened: ProviderRouteWire = route.clone().into();
        tightened.max_assertion_age_seconds = 30;
        let tightened = ProviderRoute::new(tightened).unwrap();
        assert_eq!(route.identity(), tightened.identity());
        assert_ne!(old_fingerprint, tightened.fingerprint());

        registry.register(tightened.clone());
        assert!(
            registry.contains_fingerprint(&old_fingerprint),
            "additive register keeps the old fingerprint"
        );

        let mut replacing = ProviderRouteRegistry::from_iter([route.clone()]);
        replacing.replace(tightened.clone());
        assert!(
            !replacing.contains_fingerprint(&old_fingerprint),
            "replace must make the old fingerprint unusable"
        );
        assert!(replacing.contains_fingerprint(&tightened.fingerprint()));
        assert_eq!(replacing.len(), 1);
    }
}
