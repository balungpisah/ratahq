//! Cryptographically sealed session-authority snapshots.
//!
//! Public rehydration goes through [`crate::session::SessionAuthority::restore_sealed`], which
//! verifies a domain-separated ed25519 signature before structural revalidation. Unsealed bytes
//! are reachable only through crate-private restore paths used in tests.

use std::collections::BTreeMap;

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    assurance::AssuranceCatalogWire,
    domain::{SigningKeyId, UnixSeconds, canonical_message, decode_hex, encode_hex},
    error::AuthnError,
    journal::AuthnJournal,
    provider::ProviderRouteWire,
    session::{RecoveryPasskeyEnrollment, RevocationState, SessionStore},
};

/// The only session-authority snapshot schema this crate emits or accepts.
pub const SESSION_AUTHORITY_SNAPSHOT_SCHEMA_VERSION: &str = "ratahq-session-authority-snapshot/2";
/// Domain separator for session-authority snapshot signatures.
pub const SESSION_AUTHORITY_SNAPSHOT_SIGNING_DOMAIN: &str =
    "ratahq:authn:session-authority-snapshot:v2";

const VERIFICATION_KEY_BYTES: usize = 32;
const SIGNATURE_BYTES: usize = 64;

/// Custody-held signing key for session-authority snapshots.
pub struct AuthoritySnapshotSigner {
    key: SigningKey,
}

impl AuthoritySnapshotSigner {
    pub fn from_custody_secret(secret: [u8; 32]) -> Self {
        Self {
            key: SigningKey::from_bytes(&secret),
        }
    }

    /// The public half, as lowercase hex for verification configuration.
    pub fn verification_key_hex(&self) -> String {
        encode_hex(self.key.verifying_key().as_bytes())
    }

    pub(crate) fn sign_snapshot(&self, snapshot: &[u8]) -> String {
        encode_hex(&self.key.sign(&signing_message(snapshot)).to_bytes())
    }
}

impl std::fmt::Debug for AuthoritySnapshotSigner {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AuthoritySnapshotSigner")
            .field("key", &"<redacted>")
            .finish()
    }
}

/// Configured verification key for sealed session-authority snapshots.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuthoritySnapshotVerifyingKey {
    key: VerifyingKey,
}

impl AuthoritySnapshotVerifyingKey {
    /// Parse a configured key: 64 lowercase hex characters of a valid ed25519 point.
    pub fn from_configured_hex(hex: &str) -> Result<Self, AuthnError> {
        let bytes = decode_hex::<VERIFICATION_KEY_BYTES>(hex).ok_or_else(|| {
            AuthnError::SnapshotAuthorityRefused {
                detail: "verification key is not 64 lowercase hex characters".to_owned(),
            }
        })?;
        let key =
            VerifyingKey::from_bytes(&bytes).map_err(|_| AuthnError::SnapshotAuthorityRefused {
                detail: "verification key is not a canonical ed25519 key".to_owned(),
            })?;
        Ok(Self { key })
    }

    pub(crate) fn verify_snapshot(
        &self,
        snapshot: &[u8],
        signature_hex: &str,
    ) -> Result<(), AuthnError> {
        let signature_bytes = decode_hex::<SIGNATURE_BYTES>(signature_hex).ok_or_else(|| {
            AuthnError::SnapshotSignatureInvalid {
                detail: "signature is not 128 lowercase hex characters".to_owned(),
            }
        })?;
        let signature = Signature::from_bytes(&signature_bytes);
        self.key
            .verify_strict(&signing_message(snapshot), &signature)
            .map_err(|_| AuthnError::SnapshotSignatureInvalid {
                detail: "signature does not verify for this snapshot".to_owned(),
            })
    }
}

/// A session-authority snapshot plus its detached signature.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SealedAuthoritySnapshot {
    pub snapshot: Vec<u8>,
    pub signature_hex: String,
}

/// Private wire body for a sealed session-authority snapshot.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct AuthoritySnapshotWire {
    pub schema_version: String,
    pub session_verification_key_id: SigningKeyId,
    pub session_verification_key_hex: String,
    pub catalog: AssuranceCatalogWire,
    pub max_authentication_fact_age_seconds: u64,
    pub routes: Vec<ProviderRouteWire>,
    pub store: SessionStore,
    pub revocations: RevocationState,
    pub fact_consumption_ledger: BTreeMap<String, UnixSeconds>,
    pub recovery_passkey_enrollments: BTreeMap<String, RecoveryPasskeyEnrollment>,
    pub recovery_passkey_ceremony_consumption: BTreeMap<String, UnixSeconds>,
    pub journal: AuthnJournal,
}

/// Borrow the growing ledgers; configuration wire values remain small owned values.
#[derive(Serialize)]
pub(crate) struct AuthoritySnapshotRef<'a> {
    pub schema_version: String,
    pub session_verification_key_id: SigningKeyId,
    pub session_verification_key_hex: String,
    pub catalog: AssuranceCatalogWire,
    pub max_authentication_fact_age_seconds: u64,
    pub routes: Vec<ProviderRouteWire>,
    pub store: &'a SessionStore,
    pub revocations: &'a RevocationState,
    pub fact_consumption_ledger: &'a BTreeMap<String, UnixSeconds>,
    pub recovery_passkey_enrollments: &'a BTreeMap<String, RecoveryPasskeyEnrollment>,
    pub recovery_passkey_ceremony_consumption: &'a BTreeMap<String, UnixSeconds>,
    pub journal: &'a AuthnJournal,
}

fn signing_message(snapshot: &[u8]) -> Vec<u8> {
    let digest = format!("sha256:{:x}", Sha256::digest(snapshot));
    canonical_message(
        SESSION_AUTHORITY_SNAPSHOT_SIGNING_DOMAIN,
        [digest.as_str(), encode_hex(snapshot).as_str()],
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn signer() -> AuthoritySnapshotSigner {
        AuthoritySnapshotSigner::from_custody_secret([0x42; 32])
    }

    fn verifying() -> AuthoritySnapshotVerifyingKey {
        AuthoritySnapshotVerifyingKey::from_configured_hex(&signer().verification_key_hex())
            .unwrap()
    }

    #[test]
    fn verification_key_hex_is_64_lowercase_hex_characters() {
        let hex = signer().verification_key_hex();
        assert_eq!(hex.len(), 64);
        assert!(
            hex.bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
        );
    }

    #[test]
    fn custody_secret_determines_the_verification_key() {
        assert_eq!(
            AuthoritySnapshotSigner::from_custody_secret([0x42; 32]).verification_key_hex(),
            signer().verification_key_hex()
        );
        assert_ne!(
            AuthoritySnapshotSigner::from_custody_secret([0x43; 32]).verification_key_hex(),
            signer().verification_key_hex()
        );
    }

    #[test]
    fn configured_key_refuses_malformed_or_non_canonical_keys() {
        let valid = signer().verification_key_hex();
        assert!(
            AuthoritySnapshotVerifyingKey::from_configured_hex(&valid).is_ok(),
            "the signer's own key must parse"
        );
        // Point validity itself is delegated to ed25519-dalek: this gate owns the
        // lowercase-hex shape only, so every refusal below is a shape refusal.
        for bad in [
            String::new(),
            valid[..63].to_owned(),
            format!("{valid}00"),
            "zz".repeat(32),
            valid.to_uppercase(),
        ] {
            assert!(
                matches!(
                    AuthoritySnapshotVerifyingKey::from_configured_hex(&bad),
                    Err(AuthnError::SnapshotAuthorityRefused { .. })
                ),
                "key must be refused: {bad}"
            );
        }
    }

    #[test]
    fn signature_verifies_for_the_signed_bytes_only() {
        let snapshot = b"session authority snapshot bytes";
        let signature = signer().sign_snapshot(snapshot);
        assert_eq!(signature.len(), 128);
        assert!(verifying().verify_snapshot(snapshot, &signature).is_ok());
        assert!(matches!(
            verifying().verify_snapshot(b"other bytes", &signature),
            Err(AuthnError::SnapshotSignatureInvalid { .. })
        ));
    }

    #[test]
    fn tampered_or_malformed_signatures_are_refused() {
        let snapshot = b"session authority snapshot bytes";
        let signature = signer().sign_snapshot(snapshot);
        let mut tampered = signature.clone();
        tampered.replace_range(0..1, if &signature[..1] == "a" { "b" } else { "a" });
        for bad in [
            tampered,
            "zz".to_owned(),
            signature[..127].to_owned(),
            signature.to_uppercase(),
        ] {
            assert!(
                matches!(
                    verifying().verify_snapshot(snapshot, &bad),
                    Err(AuthnError::SnapshotSignatureInvalid { .. })
                ),
                "signature must be refused: {bad}"
            );
        }
    }

    #[test]
    fn wrong_custody_key_does_not_verify() {
        let snapshot = b"session authority snapshot bytes";
        let signature = signer().sign_snapshot(snapshot);
        let other = AuthoritySnapshotVerifyingKey::from_configured_hex(
            &AuthoritySnapshotSigner::from_custody_secret([0x99; 32]).verification_key_hex(),
        )
        .unwrap();
        assert!(matches!(
            other.verify_snapshot(snapshot, &signature),
            Err(AuthnError::SnapshotSignatureInvalid { .. })
        ));
    }

    #[test]
    fn debug_omits_key_material() {
        let debug = format!("{:?}", signer());
        assert!(debug.contains("<redacted>"));
        assert!(!debug.contains(&signer().verification_key_hex()));
    }
}
