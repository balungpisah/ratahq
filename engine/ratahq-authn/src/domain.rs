//! Canonical authentication vocabulary.
//!
//! Identifiers here introduce no new grammar. Every one delegates to
//! [`ratahq_engine::SubjectId`]'s validation — nonempty, at most 128 bytes, ASCII
//! alphanumeric plus `-`, `_`, `.`, starting and ending alphanumeric — so the two crates
//! cannot drift apart. Ordering everywhere is `BTreeMap`/`BTreeSet` lexicographic, so every
//! derived digest, journal, and serialization is deterministic.
//!
//! # The canonical subject never leaves this crate
//!
//! The contract requires that a session never expose the canonical `SubjectId` to an
//! application. That is enforced here by construction rather than by convention:
//! [`SubjectBinding`] consumes the canonical subject at construction and retains no field
//! holding it, and the only thing it emits is a [`SubjectBindingHandle`] — a digest over
//! `(canonical subject, application)`, optionally keyed.
//!
//! **Threat model.** The unkeyed constructor yields unequal handles across applications
//! and never retains the canonical identifier. It does **not** resist offline dictionary
//! matching of known or guessable subject IDs: anyone who can enumerate candidate IDs can
//! test `H(candidate, application)` against a handle. Callers that need
//! dictionary-resistance must use [`SubjectBinding::bind_keyed`] with custody-held key
//! material. Cross-application inequality without knowing the subject ID still holds;
//! dictionary-correlation does not.

use std::fmt;

use ratahq_engine::{EngineError, SubjectId};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::AuthnError;

/// Domain separator for the per-application subject binding handle (unkeyed).
pub const SUBJECT_BINDING_DOMAIN: &str = "ratahq:authn:subject-binding:v1";
/// Domain separator for keyed subject-handle derivation. Distinct from the unkeyed
/// domain so a handle minted under a key cannot collide with an unkeyed handle of the
/// same subject/application pair.
pub const SUBJECT_BINDING_KEYED_DOMAIN: &str = "ratahq:authn:subject-binding-keyed:v1";

fn validate_canonical(field: &'static str, value: &str) -> Result<(), AuthnError> {
    match SubjectId::new(value) {
        Ok(_) => Ok(()),
        Err(EngineError::InvalidIdentifier { reason, .. }) => {
            Err(AuthnError::InvalidIdentifier { field, reason })
        }
        Err(other) => Err(AuthnError::InvalidIdentifier {
            field,
            reason: other.to_string(),
        }),
    }
}

macro_rules! authn_identifier {
    ($(#[$doc:meta])* $name:ident, $field:literal) => {
        $(#[$doc])*
        ///
        /// Validated against the single canonical identifier grammar of
        /// [`ratahq_engine::SubjectId`].
        #[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, AuthnError> {
                let value = value.into();
                validate_canonical($field, &value)?;
                Ok(Self(value))
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(&self.0)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(
                deserializer: D,
            ) -> Result<Self, D::Error> {
                let value = String::deserialize(deserializer)?;
                Self::new(value).map_err(serde::de::Error::custom)
            }
        }
    };
}

authn_identifier!(
    /// One registered application. Every fact, session, and revocation family is scoped to
    /// exactly one; there is no application-less session.
    ApplicationId,
    "application_id"
);
authn_identifier!(
    /// The registry-owned canonical tenant of an application. A standalone application
    /// still carries its system-created singleton tenant; it is never null.
    TenantId,
    "tenant_id"
);
authn_identifier!(
    /// The adapter-selected, versioned subject namespace an external principal lives in.
    /// Supplied by configuration and by the adapter, never chosen by a caller and never
    /// compared across its declared boundary.
    ProviderNamespaceId,
    "provider_namespace_id"
);
authn_identifier!(
    /// The exact issuer a provider route is registered against.
    ProviderIssuerId,
    "provider_issuer_id"
);
authn_identifier!(
    /// A declared assurance profile name. Unknown names refuse; they never fall back.
    AssuranceProfileId,
    "assurance_profile_id"
);
authn_identifier!(
    /// One single-use authentication ceremony (an OIDC transaction, a WebAuthn ceremony).
    CeremonyId,
    "ceremony_id"
);
authn_identifier!(
    /// The provider's opaque credential/key identifier for the authenticator that was
    /// exercised. It is a bounded protocol fact, never a person.
    CredentialHandle,
    "credential_handle"
);
authn_identifier!(
    /// One recovery attempt.
    RecoveryAttemptId,
    "recovery_attempt_id"
);
authn_identifier!(
    /// The lifecycle identity of a session signing key. Rotation creates a new version;
    /// the identifier is recorded in the claim so a verifier can never be ambiguous about
    /// which key it is asserting under.
    SigningKeyId,
    "signing_key_id"
);

/// Wall-clock seconds, supplied by the caller.
///
/// This crate reads no clock. Time is an explicit input at every boundary, so the whole
/// lifecycle — issue, expiry, quarantine — is deterministic and testable, and a caller
/// cannot accidentally evaluate two checks of one request against two different instants.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct UnixSeconds(u64);

impl UnixSeconds {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn as_u64(self) -> u64 {
        self.0
    }

    /// Add a bounded duration, returning `None` on overflow so an unbounded lifetime is a
    /// refusal rather than a wrap-around.
    pub fn checked_add_seconds(self, seconds: u64) -> Option<Self> {
        self.0.checked_add(seconds).map(Self)
    }
}

impl fmt::Display for UnixSeconds {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// A monotonic session-family generation. Application and binding families are independent:
/// a claim verifies only when both recorded epochs are at least the live epoch of that
/// family. Exhaustion (`u64::MAX`) refuses the next cut rather than saturating.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct SessionEpoch(u64);

impl SessionEpoch {
    pub const GENESIS: Self = Self(0);

    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn as_u64(self) -> u64 {
        self.0
    }

    /// The next epoch. `None` at `u64::MAX` so generation exhaustion is a refusal rather
    /// than a saturating successful cut.
    pub fn checked_next(self) -> Option<Self> {
        self.0.checked_add(1).map(Self)
    }

    /// True at the last representable epoch. A family at this position can never record
    /// another cut, so nothing minted or verified against it can prove it is still current:
    /// issuance and verification fail closed here rather than trusting a frozen counter.
    pub fn is_saturated(self) -> bool {
        self.0 == u64::MAX
    }
}

impl fmt::Display for SessionEpoch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// The class of authenticator that was exercised.
///
/// This is a *declared* class, taken from the selected stack's profiles. It says which
/// kind of ceremony happened. It does not rank humans, prove uniqueness, or authorize
/// anything.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FactorClass {
    /// A first-party WebAuthn passkey ceremony.
    Passkey,
    /// A federated OIDC authorization-code ceremony at a registered issuer.
    ExternalProvider,
    /// A shared-secret-equivalent ceremony. The initial product is passwordless; this
    /// class exists so a later compatibility population is *named* rather than smuggled in
    /// as a passkey.
    PasswordEquivalent,
    /// A single-use pre-enrolled recovery credential, usable only inside the recovery
    /// state machine.
    RecoveryCredential,
}

impl FactorClass {
    /// The stable tag used in every digest and signing message.
    pub fn tag(self) -> &'static str {
        match self {
            Self::Passkey => "passkey",
            Self::ExternalProvider => "external-provider",
            Self::PasswordEquivalent => "password-equivalent",
            Self::RecoveryCredential => "recovery-credential",
        }
    }
}

impl fmt::Display for FactorClass {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.tag())
    }
}

/// The application-facing identity of an authenticated actor: a domain-separated digest
/// over the canonical subject and the application, as `sha256:<hex>`.
///
/// It is the *only* subject identity that reaches a session claim, a journal event, or a
/// caller. It is per-application by construction: two applications receive unequal handles
/// for the same human. Unkeyed handles do **not** resist dictionary matching of known
/// subject IDs; see [`SubjectBinding`].
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct SubjectBindingHandle(String);

impl SubjectBindingHandle {
    /// Parse a handle from its canonical `sha256:<64 lowercase hex>` form. Anything else
    /// refuses, so a deserialized claim cannot carry a handle shape this crate never
    /// produced.
    pub fn parse(value: impl Into<String>) -> Result<Self, AuthnError> {
        let value = value.into();
        let refuse = || AuthnError::InvalidIdentifier {
            field: "subject_binding_handle",
            reason: "must be sha256:<64 lowercase hex>".to_owned(),
        };
        let hex = value.strip_prefix("sha256:").ok_or_else(refuse)?;
        decode_hex::<32>(hex).ok_or_else(refuse)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl<'de> Deserialize<'de> for SubjectBindingHandle {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::parse(value).map_err(serde::de::Error::custom)
    }
}

impl fmt::Display for SubjectBindingHandle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Custody-held secret for dictionary-resistant subject-handle derivation.
///
/// No `Serialize`, no `Clone` of the raw bytes out, redacted `Debug`. Production key
/// material comes from custody; this crate never generates or rotates it. Without this
/// key, a known subject ID cannot be matched to a keyed handle.
pub struct SubjectBindingKey([u8; 32]);

impl SubjectBindingKey {
    /// Take 32 bytes from custody. This crate generates no randomness and cannot attest
    /// to the quality of what it is given.
    pub fn from_custody_secret(secret: [u8; 32]) -> Self {
        Self(secret)
    }
}

impl std::fmt::Debug for SubjectBindingKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SubjectBindingKey")
            .field("key", &"<redacted>")
            .finish()
    }
}

/// The internal binding of one canonical subject to one application.
///
/// The canonical subject is *consumed* at construction and never retained: the binding
/// keeps only the derived handle and the application. There is therefore no field, and no
/// accessor, from which the canonical `SubjectId` could be read back out by this crate or
/// by anything downstream of it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SubjectBinding {
    application: ApplicationId,
    handle: SubjectBindingHandle,
}

impl SubjectBinding {
    /// Unkeyed per-application digest. Prevents accidental `SubjectId` leakage and yields
    /// unequal handles across applications. It does **not** resist offline dictionary
    /// matching of known or guessable subject IDs. Use [`Self::bind_keyed`] when that
    /// property is required.
    pub fn new(subject: SubjectId, application: ApplicationId) -> Self {
        let handle = SubjectBindingHandle(digest_of(
            SUBJECT_BINDING_DOMAIN,
            [subject.as_str(), application.as_str()],
        ));
        Self {
            application,
            handle,
        }
    }

    /// Keyed per-application digest. Dictionary matching without this key does not
    /// identify the subject; the same subject under a different key produces a different
    /// handle.
    pub fn bind_keyed(
        subject: SubjectId,
        application: ApplicationId,
        key: &SubjectBindingKey,
    ) -> Self {
        let key_hex = encode_hex(&key.0);
        let handle = SubjectBindingHandle(digest_of(
            SUBJECT_BINDING_KEYED_DOMAIN,
            [key_hex.as_str(), subject.as_str(), application.as_str()],
        ));
        Self {
            application,
            handle,
        }
    }

    pub fn handle(&self) -> &SubjectBindingHandle {
        &self.handle
    }

    pub fn application(&self) -> &ApplicationId {
        &self.application
    }
}

/// The canonical encoding used by every digest and every signing message in this crate:
/// the domain separator followed by each field, each length-prefixed with its big-endian
/// `u64` byte length.
///
/// Length prefixing rather than a separator byte makes the encoding injective for
/// arbitrary field contents; a separator would need the unstated assumption that no field
/// contains it.
pub(crate) fn canonical_message<'a>(
    domain: &'a str,
    fields: impl IntoIterator<Item = &'a str>,
) -> Vec<u8> {
    let mut message = Vec::new();
    for field in std::iter::once(domain).chain(fields) {
        message.extend_from_slice(&(field.len() as u64).to_be_bytes());
        message.extend_from_slice(field.as_bytes());
    }
    message
}

/// `sha256:<hex>` over [`canonical_message`].
pub(crate) fn digest_of<'a>(domain: &'a str, fields: impl IntoIterator<Item = &'a str>) -> String {
    format!(
        "sha256:{:x}",
        Sha256::digest(canonical_message(domain, fields))
    )
}

pub(crate) fn decode_hex<const N: usize>(value: &str) -> Option<[u8; N]> {
    let bytes = value.as_bytes();
    if bytes.len() != N * 2 {
        return None;
    }
    let mut out = [0_u8; N];
    for (index, pair) in bytes.chunks_exact(2).enumerate() {
        out[index] = (hex_nibble(pair[0])? << 4) | hex_nibble(pair[1])?;
    }
    Some(out)
}

pub(crate) fn encode_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn hex_nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use pretty_assertions::assert_eq;

    use super::*;

    fn binding(subject: &str, application: &str) -> SubjectBinding {
        SubjectBinding::new(
            SubjectId::new(subject).unwrap(),
            ApplicationId::new(application).unwrap(),
        )
    }

    #[test]
    fn authn_identifiers_share_the_engine_grammar() {
        assert!(ApplicationId::new("app.one").is_ok());
        for invalid in ["", "-app", "app-", "a p p", "a/b", &"x".repeat(129)] {
            assert!(
                ApplicationId::new(invalid.to_owned()).is_err(),
                "{invalid:?}"
            );
            assert!(TenantId::new(invalid.to_owned()).is_err(), "{invalid:?}");
        }
        let parsed: AssuranceProfileId = serde_json::from_str("\"passkey.v1\"").unwrap();
        assert_eq!(parsed.as_str(), "passkey.v1");
        assert!(serde_json::from_str::<AssuranceProfileId>("\"-bad\"").is_err());
    }

    #[test]
    fn subject_binding_handles_do_not_correlate_across_applications() {
        let one = binding("alice", "app.one");
        let two = binding("alice", "app.two");
        assert_ne!(one.handle(), two.handle());
        // Deterministic: the same pair always derives the same handle.
        assert_eq!(one.handle(), binding("alice", "app.one").handle());
        // The canonical subject never appears in what the application receives.
        assert!(!one.handle().as_str().contains("alice"));
        assert!(one.handle().as_str().starts_with("sha256:"));
    }

    #[test]
    fn remediation_sec_risk_01_unkeyed_handles_are_dictionary_matchable() {
        // Stated threat model: unkeyed construction does not claim dictionary-resistance.
        // A party who knows or can guess the subject ID reproduces the handle.
        let published = binding("alice", "app.one");
        let dictionary = ["bob", "alice", "carol"];
        let matched = dictionary
            .iter()
            .copied()
            .find(|candidate| binding(candidate, "app.one").handle() == published.handle());
        assert_eq!(matched, Some("alice"));
        assert_eq!(
            format!("{:?}", SubjectBindingKey::from_custody_secret([7u8; 32])),
            "SubjectBindingKey { key: \"<redacted>\" }"
        );
    }

    #[test]
    fn remediation_sec_risk_01_keyed_handles_resist_dictionary_matching_without_the_key() {
        let key = SubjectBindingKey::from_custody_secret([7u8; 32]);
        let other_key = SubjectBindingKey::from_custody_secret([8u8; 32]);
        let published = SubjectBinding::bind_keyed(
            SubjectId::new("alice").unwrap(),
            ApplicationId::new("app.one").unwrap(),
            &key,
        );
        let dictionary = ["bob", "alice", "carol"];
        let matched_without_key = dictionary
            .iter()
            .copied()
            .find(|candidate| binding(candidate, "app.one").handle() == published.handle());
        assert_eq!(
            matched_without_key, None,
            "unkeyed dictionary matching must not identify a keyed handle"
        );
        let matched_wrong_key = dictionary.iter().copied().find(|candidate| {
            SubjectBinding::bind_keyed(
                SubjectId::new(*candidate).unwrap(),
                ApplicationId::new("app.one").unwrap(),
                &other_key,
            )
            .handle()
                == published.handle()
        });
        assert_eq!(matched_wrong_key, None);
        let matched_with_key = dictionary.iter().copied().find(|candidate| {
            SubjectBinding::bind_keyed(
                SubjectId::new(*candidate).unwrap(),
                ApplicationId::new("app.one").unwrap(),
                &key,
            )
            .handle()
                == published.handle()
        });
        assert_eq!(matched_with_key, Some("alice"));
        assert_ne!(
            published.handle(),
            binding("alice", "app.one").handle(),
            "keyed and unkeyed domains are distinct"
        );
        assert_ne!(
            published.handle(),
            SubjectBinding::bind_keyed(
                SubjectId::new("alice").unwrap(),
                ApplicationId::new("app.two").unwrap(),
                &key,
            )
            .handle()
        );
    }

    #[test]
    fn canonical_encoding_is_injective_and_domain_separated() {
        // Field-boundary ambiguity is impossible: ("ab", "c") and ("a", "bc") differ.
        assert_ne!(
            canonical_message("d", ["ab", "c"]),
            canonical_message("d", ["a", "bc"])
        );
        // The domain separator is part of the bytes, so the same fields under two domains
        // never produce one message.
        assert_ne!(
            canonical_message("domain.one", ["x"]),
            canonical_message("domain.two", ["x"])
        );
        assert!(canonical_message("d", ["x"]).starts_with(&1_u64.to_be_bytes()));
    }

    #[test]
    fn hex_round_trips_and_rejects_non_canonical_input() {
        assert_eq!(decode_hex::<2>("00ff"), Some([0x00, 0xff]));
        assert_eq!(encode_hex(&[0x00, 0xff]), "00ff");
        assert_eq!(decode_hex::<2>("00FF"), None, "uppercase is not canonical");
        assert_eq!(decode_hex::<2>("00f"), None);
        assert_eq!(decode_hex::<2>("zzzz"), None);
    }

    #[test]
    fn epochs_and_instants_are_bounded() {
        assert_eq!(
            SessionEpoch::GENESIS.checked_next(),
            Some(SessionEpoch::new(1))
        );
        assert_eq!(
            SessionEpoch::new(u64::MAX).checked_next(),
            None,
            "exhaustion fail-closes rather than saturating a successful cut"
        );
        assert_eq!(
            UnixSeconds::new(10).checked_add_seconds(5),
            Some(UnixSeconds::new(15))
        );
        assert_eq!(UnixSeconds::new(u64::MAX).checked_add_seconds(1), None);
    }
}
