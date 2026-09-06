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

fn signing_message(snapshot: &[u8]) -> Vec<u8> {
    let digest = format!("sha256:{:x}", Sha256::digest(snapshot));
    canonical_message(
        SESSION_AUTHORITY_SNAPSHOT_SIGNING_DOMAIN,
        [digest.as_str(), encode_hex(snapshot).as_str()],
    )
}
