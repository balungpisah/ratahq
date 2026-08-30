//! Cryptographically sealed principal-directory snapshots.
//!
//! The directory decides what every authenticated subject may do. Restoring one from unsigned
//! bytes would let anyone who can hand the service a snapshot appoint themselves a
//! `TenantAdministrator` — the same forgery the wave-one crates closed for their own state. So
//! the directory gets the same treatment: its own signing domain, its own key, and no public
//! path that accepts unsigned bytes.
//!
//! The construction mirrors `ratahq_identity::snapshot` deliberately, including the
//! length-prefixed canonical message and `verify_strict`. A second, subtly different
//! implementation of the same thing is a place for the two to disagree.

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::ServiceError;

/// Domain separator for principal-directory snapshot signatures.
pub const DIRECTORY_SNAPSHOT_SIGNING_DOMAIN: &str = "ratahq:service:principal-directory:v1";

const VERIFICATION_KEY_BYTES: usize = 32;
const SIGNATURE_BYTES: usize = 64;

/// Custody-held signing key for directory snapshots.
pub struct DirectorySnapshotSigner {
    key: SigningKey,
}

impl DirectorySnapshotSigner {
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

    /// Sign a pre-built message, for the whole-state binding.
    pub(crate) fn sign_message(&self, message: &[u8]) -> String {
        encode_hex(&self.key.sign(message).to_bytes())
    }
}

impl std::fmt::Debug for DirectorySnapshotSigner {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DirectorySnapshotSigner")
            .field("key", &"<redacted>")
            .finish()
    }
}

/// Configured verification key for sealed directory snapshots.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DirectorySnapshotVerifyingKey {
    key: VerifyingKey,
}

impl DirectorySnapshotVerifyingKey {
    /// Parse a configured key: 64 lowercase hex characters of a valid ed25519 point.
    pub fn from_configured_hex(hex: &str) -> Result<Self, ServiceError> {
        let bytes = decode_hex::<VERIFICATION_KEY_BYTES>(hex).ok_or_else(|| {
            ServiceError::CustodyRefused {
                detail: "directory verification key is not 64 lowercase hex characters".to_owned(),
            }
        })?;
        let key = VerifyingKey::from_bytes(&bytes).map_err(|_| ServiceError::CustodyRefused {
            detail: "directory verification key is not a canonical ed25519 key".to_owned(),
        })?;
        Ok(Self { key })
    }

    /// Verify a pre-built message, for the whole-state binding.
    pub(crate) fn verify_message(
        &self,
        message: &[u8],
        signature_hex: &str,
    ) -> Result<(), ServiceError> {
        let signature_bytes = decode_hex::<SIGNATURE_BYTES>(signature_hex).ok_or_else(|| {
            ServiceError::DirectorySignatureInvalid {
                detail: "state binding signature is not 128 lowercase hex characters".to_owned(),
            }
        })?;
        let signature = Signature::from_bytes(&signature_bytes);
        self.key.verify_strict(message, &signature).map_err(|_| {
            ServiceError::DirectorySignatureInvalid {
                detail: "the sealed components were not sealed together".to_owned(),
            }
        })
    }

    pub(crate) fn verify_snapshot(
        &self,
        snapshot: &[u8],
        signature_hex: &str,
    ) -> Result<(), ServiceError> {
        let signature_bytes = decode_hex::<SIGNATURE_BYTES>(signature_hex).ok_or_else(|| {
            ServiceError::DirectorySignatureInvalid {
                detail: "signature is not 128 lowercase hex characters".to_owned(),
            }
        })?;
        let signature = Signature::from_bytes(&signature_bytes);
        self.key
            .verify_strict(&signing_message(snapshot), &signature)
            .map_err(|_| ServiceError::DirectorySignatureInvalid {
                detail: "signature does not verify for this directory snapshot".to_owned(),
            })
    }
}

/// Domain separator for the signature that binds a whole sealed service state together.
pub const SERVICE_STATE_SIGNING_DOMAIN: &str = "ratahq:service:sealed-state-binding:v1";

/// A directory snapshot plus its detached signature.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SealedDirectorySnapshot {
    pub snapshot: Vec<u8>,
    pub signature_hex: String,
}

/// The message that binds every component of a sealed service state to the others.
///
/// Each component already carries its own signature, which proves that component was sealed by
/// this operator. It does not prove the five were sealed *together*. Without this binding, a
/// directory from an older snapshot can be spliced onto a newer session authority: every
/// signature verifies individually, and a principal withdrawn in the newer state is restored
/// with authority it no longer has.
pub(crate) fn state_binding_message(components: [&[u8]; 5]) -> Vec<u8> {
    let digests: Vec<String> = components
        .iter()
        .map(|bytes| format!("sha256:{:x}", Sha256::digest(bytes)))
        .collect();
    canonical_message(
        SERVICE_STATE_SIGNING_DOMAIN,
        digests.iter().map(String::as_str),
    )
}

fn signing_message(snapshot: &[u8]) -> Vec<u8> {
    let digest = format!("sha256:{:x}", Sha256::digest(snapshot));
    canonical_message(
        DIRECTORY_SNAPSHOT_SIGNING_DOMAIN,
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

    fn signer() -> DirectorySnapshotSigner {
        DirectorySnapshotSigner::from_custody_secret([9u8; 32])
    }

    fn verifying(signer: &DirectorySnapshotSigner) -> DirectorySnapshotVerifyingKey {
        DirectorySnapshotVerifyingKey::from_configured_hex(&signer.verification_key_hex()).unwrap()
    }

    #[test]
    fn a_signed_directory_snapshot_verifies() {
        let signer = signer();
        let key = verifying(&signer);
        let snapshot = b"directory-bytes".to_vec();
        let signature = signer.sign_snapshot(&snapshot);
        assert!(key.verify_snapshot(&snapshot, &signature).is_ok());
    }

    #[test]
    fn a_mutated_directory_snapshot_refuses() {
        let signer = signer();
        let key = verifying(&signer);
        let signature = signer.sign_snapshot(b"directory-bytes");
        let error = key
            .verify_snapshot(b"directory-bytez", &signature)
            .unwrap_err();
        assert!(
            matches!(error, ServiceError::DirectorySignatureInvalid { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn a_signature_from_the_wrong_key_refuses() {
        let key = verifying(&signer());
        let foreign = DirectorySnapshotSigner::from_custody_secret([8u8; 32]);
        let signature = foreign.sign_snapshot(b"directory-bytes");
        assert!(key.verify_snapshot(b"directory-bytes", &signature).is_err());
    }

    #[test]
    fn a_malformed_signature_refuses_before_verification() {
        let key = verifying(&signer());
        for malformed in ["", "zz", &"a".repeat(127), &"A".repeat(128)] {
            assert!(
                key.verify_snapshot(b"directory-bytes", malformed).is_err(),
                "{malformed:?}"
            );
        }
    }

    #[test]
    fn a_malformed_verification_key_refuses_at_configuration() {
        for malformed in ["", "zz", &"a".repeat(63), &"A".repeat(64)] {
            assert!(
                DirectorySnapshotVerifyingKey::from_configured_hex(malformed).is_err(),
                "{malformed:?}"
            );
        }
    }

    /// Every signing domain in the workspace, compared pairwise.
    ///
    /// This used to compare the directory domain against identity alone while claiming to cover
    /// them all. A domain that collided with authn or authz would have passed.
    #[test]
    fn every_signing_domain_in_the_workspace_is_distinct() {
        let domains = [
            DIRECTORY_SNAPSHOT_SIGNING_DOMAIN,
            SERVICE_STATE_SIGNING_DOMAIN,
            ratahq_identity::snapshot::REGISTER_SNAPSHOT_SIGNING_DOMAIN,
            ratahq_tenancy::snapshot::REGISTRY_SNAPSHOT_SIGNING_DOMAIN,
        ];
        for (index, domain) in domains.iter().enumerate() {
            for other in domains.iter().skip(index + 1) {
                assert_ne!(domain, other, "two signing domains collide");
            }
        }
    }

    #[test]
    fn the_signer_debug_output_redacts_the_key() {
        let rendered = format!("{:?}", signer());
        assert!(rendered.contains("<redacted>"));
        assert!(!rendered.contains("0909"));
    }
}
