//! Cryptographically sealed register snapshots.
//!
//! Public rehydration goes through [`crate::register::IdentityRegister::restore_sealed`], which
//! verifies a domain-separated ed25519 signature before structural revalidation. Unsealed bytes
//! are reachable only through crate-private restore paths used in tests.
//!
//! Signing is integrity, not encryption. The snapshot payload includes the handle-derivation
//! key; a store adapter must treat sealed bytes as custody material.

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::IdentityError;

/// Domain separator for register snapshot signatures.
pub const REGISTER_SNAPSHOT_SIGNING_DOMAIN: &str = "ratahq:identity:register-snapshot:v1";

const VERIFICATION_KEY_BYTES: usize = 32;
const SIGNATURE_BYTES: usize = 64;

/// Custody-held signing key for register snapshots.
pub struct SnapshotSigner {
    key: SigningKey,
}

impl SnapshotSigner {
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

impl std::fmt::Debug for SnapshotSigner {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SnapshotSigner")
            .field("key", &"<redacted>")
            .finish()
    }
}

/// Configured verification key for sealed register snapshots.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SnapshotVerifyingKey {
    key: VerifyingKey,
}

impl SnapshotVerifyingKey {
    /// Parse a configured key: 64 lowercase hex characters of a valid ed25519 point.
    pub fn from_configured_hex(hex: &str) -> Result<Self, IdentityError> {
        let bytes = decode_hex::<VERIFICATION_KEY_BYTES>(hex).ok_or_else(|| {
            IdentityError::SnapshotAuthorityRefused {
                detail: "verification key is not 64 lowercase hex characters".to_owned(),
            }
        })?;
        let key = VerifyingKey::from_bytes(&bytes).map_err(|_| {
            IdentityError::SnapshotAuthorityRefused {
                detail: "verification key is not a canonical ed25519 key".to_owned(),
            }
        })?;
        Ok(Self { key })
    }

    pub(crate) fn verify_snapshot(
        &self,
        snapshot: &[u8],
        signature_hex: &str,
    ) -> Result<(), IdentityError> {
        let signature_bytes = decode_hex::<SIGNATURE_BYTES>(signature_hex).ok_or_else(|| {
            IdentityError::SnapshotSignatureInvalid {
                detail: "signature is not 128 lowercase hex characters".to_owned(),
            }
        })?;
        let signature = Signature::from_bytes(&signature_bytes);
        self.key
            .verify_strict(&signing_message(snapshot), &signature)
            .map_err(|_| IdentityError::SnapshotSignatureInvalid {
                detail: "signature does not verify for this snapshot".to_owned(),
            })
    }
}

/// A register snapshot plus its detached signature.
///
/// The snapshot bytes are the custody envelope: they include the handle-derivation key in
/// plaintext. Signing proves integrity of those bytes, not confidentiality. `Debug` therefore
/// omits the payload so logs cannot print the key.
#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SealedRegisterSnapshot {
    pub snapshot: Vec<u8>,
    pub signature_hex: String,
}

impl std::fmt::Debug for SealedRegisterSnapshot {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SealedRegisterSnapshot")
            .field("snapshot_bytes", &self.snapshot.len())
            .field("signature_hex", &"<redacted>")
            .finish()
    }
}

fn signing_message(snapshot: &[u8]) -> Vec<u8> {
    let digest = format!("sha256:{:x}", Sha256::digest(snapshot));
    canonical_message(
        REGISTER_SNAPSHOT_SIGNING_DOMAIN,
        [digest.as_str(), encode_hex(snapshot).as_str()],
    )
}

fn canonical_message<'a>(domain: &'a str, fields: impl IntoIterator<Item = &'a str>) -> Vec<u8> {
    let mut message = Vec::new();
    for field in std::iter::once(domain).chain(fields) {
        message.extend_from_slice(&(field.len() as u64).to_be_bytes());
        message.extend_from_slice(field.as_bytes());
    }
    message
}

fn decode_hex<const N: usize>(value: &str) -> Option<[u8; N]> {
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

fn encode_hex(bytes: &[u8]) -> String {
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

    use super::*;

    fn signer() -> SnapshotSigner {
        SnapshotSigner::from_custody_secret([0x42; 32])
    }

    fn verifying() -> SnapshotVerifyingKey {
        SnapshotVerifyingKey::from_configured_hex(&signer().verification_key_hex()).unwrap()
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
            SnapshotSigner::from_custody_secret([0x42; 32]).verification_key_hex(),
            signer().verification_key_hex()
        );
        assert_ne!(
            SnapshotSigner::from_custody_secret([0x43; 32]).verification_key_hex(),
            signer().verification_key_hex()
        );
    }

    #[test]
    fn configured_key_roundtrips_from_the_signer() {
        let parsed = SnapshotVerifyingKey::from_configured_hex(&signer().verification_key_hex());
        assert!(parsed.is_ok());
    }

    #[test]
    fn configured_key_refuses_malformed_hex() {
        let valid = signer().verification_key_hex();
        assert!(matches!(
            SnapshotVerifyingKey::from_configured_hex(""),
            Err(IdentityError::SnapshotAuthorityRefused { .. })
        ));
        assert!(matches!(
            SnapshotVerifyingKey::from_configured_hex(&valid[..63]),
            Err(IdentityError::SnapshotAuthorityRefused { .. })
        ));
        assert!(matches!(
            SnapshotVerifyingKey::from_configured_hex(&format!("{valid}00")),
            Err(IdentityError::SnapshotAuthorityRefused { .. })
        ));
        assert!(matches!(
            SnapshotVerifyingKey::from_configured_hex(&"zz".repeat(32)),
            Err(IdentityError::SnapshotAuthorityRefused { .. })
        ));
    }

    #[test]
    fn configured_key_is_lowercase_hex_only() {
        let upper = signer().verification_key_hex().to_uppercase();
        assert!(matches!(
            SnapshotVerifyingKey::from_configured_hex(&upper),
            Err(IdentityError::SnapshotAuthorityRefused { .. })
        ));
    }

    #[test]
    fn signature_verifies_for_the_signed_bytes_only() {
        let snapshot = b"register snapshot bytes";
        let signature = signer().sign_snapshot(snapshot);
        assert_eq!(signature.len(), 128);
        assert!(verifying().verify_snapshot(snapshot, &signature).is_ok());
        assert!(matches!(
            verifying().verify_snapshot(b"other bytes", &signature),
            Err(IdentityError::SnapshotSignatureInvalid { .. })
        ));
    }

    #[test]
    fn tampered_or_malformed_signatures_are_refused() {
        let snapshot = b"register snapshot bytes";
        let signature = signer().sign_snapshot(snapshot);
        let mut tampered = signature.clone();
        tampered.replace_range(0..1, if &signature[..1] == "a" { "b" } else { "a" });
        assert!(matches!(
            verifying().verify_snapshot(snapshot, &tampered),
            Err(IdentityError::SnapshotSignatureInvalid { .. })
        ));
        assert!(matches!(
            verifying().verify_snapshot(snapshot, "zz"),
            Err(IdentityError::SnapshotSignatureInvalid { .. })
        ));
        assert!(matches!(
            verifying().verify_snapshot(snapshot, &signature[..127]),
            Err(IdentityError::SnapshotSignatureInvalid { .. })
        ));
        assert!(matches!(
            verifying().verify_snapshot(snapshot, &signature.to_uppercase()),
            Err(IdentityError::SnapshotSignatureInvalid { .. })
        ));
    }

    #[test]
    fn wrong_custody_key_does_not_verify() {
        let snapshot = b"register snapshot bytes";
        let signature = signer().sign_snapshot(snapshot);
        let other = SnapshotVerifyingKey::from_configured_hex(
            &SnapshotSigner::from_custody_secret([0x99; 32]).verification_key_hex(),
        )
        .unwrap();
        assert!(matches!(
            other.verify_snapshot(snapshot, &signature),
            Err(IdentityError::SnapshotSignatureInvalid { .. })
        ));
    }

    #[test]
    fn debug_omits_key_material() {
        let debug = format!("{:?}", signer());
        assert!(debug.contains("<redacted>"));
        assert!(!debug.contains(&signer().verification_key_hex()));
        let sealed = SealedRegisterSnapshot {
            snapshot: vec![1, 2, 3],
            signature_hex: "ab".repeat(64),
        };
        let debug = format!("{sealed:?}");
        assert!(debug.contains('3'));
        assert!(debug.contains("<redacted>"));
        assert!(!debug.contains("abab"));
    }
}
