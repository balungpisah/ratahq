//! The custody-held Ed25519 key that signs the authority head.
//!
//! The head decides which stored rows are the service state. The format-11 head signs under its
//! own domain (`authority_integrity::HEAD_SIGNATURE_DOMAIN`); there is no path that accepts an
//! unsigned one.

use std::sync::Arc;

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};

use crate::{custody::zeroize_bytes, error::ServiceError};

const VERIFICATION_KEY_BYTES: usize = 32;
const SIGNATURE_BYTES: usize = 64;

/// Signing boundary for custody-held Ed25519 keys.
///
/// The default implementation ([`InMemoryEd25519Signer`]) holds the Ed25519 key in process
/// memory; an external KMS or HSM adapter can implement this trait without changing callers.
pub trait CustodySigner: Send + Sync + std::fmt::Debug {
    /// Sign `message` and return the 64-byte Ed25519 signature.
    fn sign(&self, message: &[u8]) -> [u8; SIGNATURE_BYTES];

    /// The 32-byte compressed Ed25519 verifying key.
    fn verifying_key_bytes(&self) -> [u8; VERIFICATION_KEY_BYTES];
}

/// Default in-memory Ed25519 implementation of [`CustodySigner`].
pub struct InMemoryEd25519Signer {
    key: SigningKey,
}

impl InMemoryEd25519Signer {
    pub fn from_seed(mut seed: [u8; 32]) -> Self {
        let key = SigningKey::from_bytes(&seed);
        zeroize_bytes(&mut seed);
        Self { key }
    }
}

impl CustodySigner for InMemoryEd25519Signer {
    fn sign(&self, message: &[u8]) -> [u8; SIGNATURE_BYTES] {
        self.key.sign(message).to_bytes()
    }

    fn verifying_key_bytes(&self) -> [u8; VERIFICATION_KEY_BYTES] {
        self.key.verifying_key().to_bytes()
    }
}

impl std::fmt::Debug for InMemoryEd25519Signer {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("InMemoryEd25519Signer")
            .field("key", &"<redacted>")
            .finish()
    }
}

/// Custody-held signing key for state bindings.
pub struct StateBindingSigner {
    signer: Arc<dyn CustodySigner>,
}

impl StateBindingSigner {
    pub fn from_custody_secret(secret: [u8; 32]) -> Self {
        Self::from_signer(Arc::new(InMemoryEd25519Signer::from_seed(secret)))
    }

    /// Build a state-binding signer backed by a custom [`CustodySigner`] (for example a KMS/HSM
    /// adapter).
    pub fn from_signer(signer: Arc<dyn CustodySigner>) -> Self {
        Self { signer }
    }

    /// The public half, as lowercase hex for verification configuration.
    pub fn verification_key_hex(&self) -> String {
        encode_hex(&self.signer.verifying_key_bytes())
    }

    /// Sign a pre-built state-binding message.
    pub(crate) fn sign_message(&self, message: &[u8]) -> String {
        encode_hex(&self.signer.sign(message))
    }
}

impl std::fmt::Debug for StateBindingSigner {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("StateBindingSigner")
            .field("key", &"<redacted>")
            .finish()
    }
}

/// Configured verification key for state bindings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StateBindingVerifyingKey {
    key: VerifyingKey,
}

impl StateBindingVerifyingKey {
    /// Parse a configured key: 64 lowercase hex characters of a valid ed25519 point.
    pub fn from_configured_hex(hex: &str) -> Result<Self, ServiceError> {
        let bytes = decode_hex::<VERIFICATION_KEY_BYTES>(hex).ok_or_else(|| {
            ServiceError::CustodyRefused {
                detail: "state binding verification key is not 64 lowercase hex characters"
                    .to_owned(),
            }
        })?;
        let key = VerifyingKey::from_bytes(&bytes).map_err(|_| ServiceError::CustodyRefused {
            detail: "state binding verification key is not a canonical ed25519 key".to_owned(),
        })?;
        Ok(Self { key })
    }

    /// Verify a pre-built state-binding message.
    pub(crate) fn verify_message(
        &self,
        message: &[u8],
        signature_hex: &str,
    ) -> Result<(), ServiceError> {
        let signature_bytes = decode_hex::<SIGNATURE_BYTES>(signature_hex).ok_or_else(|| {
            ServiceError::StateBindingInvalid {
                detail: "state binding signature is not 128 lowercase hex characters".to_owned(),
            }
        })?;
        let signature = Signature::from_bytes(&signature_bytes);
        self.key
            .verify_strict(message, &signature)
            .map_err(|_| ServiceError::StateBindingInvalid {
                detail: "the state binding signature does not verify".to_owned(),
            })
    }
}

fn decode_hex<const N: usize>(value: &str) -> Option<[u8; N]> {
    let bytes = value.as_bytes();
    if bytes.len() != N * 2 {
        return None;
    }
    let mut out = [0_u8; N];
    let (chunks, _) = bytes.as_chunks::<2>();
    for (index, pair) in chunks.iter().enumerate() {
        out[index] = (hex_nibble(pair[0])? << 4) | hex_nibble(pair[1])?;
    }
    Some(out)
}

fn encode_hex(bytes: &[u8]) -> String {
    hex::encode(bytes)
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

    fn signer() -> StateBindingSigner {
        StateBindingSigner::from_custody_secret([9u8; 32])
    }

    fn verifying(signer: &StateBindingSigner) -> StateBindingVerifyingKey {
        StateBindingVerifyingKey::from_configured_hex(&signer.verification_key_hex()).unwrap()
    }

    const MESSAGE: &[u8] = b"authority-head";

    #[test]
    fn a_signed_message_verifies_and_a_changed_one_refuses() {
        let signer = signer();
        let key = verifying(&signer);
        let signature = signer.sign_message(MESSAGE);
        assert!(key.verify_message(MESSAGE, &signature).is_ok());
        let error = key
            .verify_message(b"authority-heae", &signature)
            .unwrap_err();
        assert!(
            matches!(error, ServiceError::StateBindingInvalid { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn a_signature_from_the_wrong_key_refuses() {
        let key = verifying(&signer());
        let foreign = StateBindingSigner::from_custody_secret([8u8; 32]);
        let signature = foreign.sign_message(MESSAGE);
        assert!(key.verify_message(MESSAGE, &signature).is_err());
    }

    #[test]
    fn a_malformed_signature_refuses_before_verification() {
        let key = verifying(&signer());
        for malformed in ["", "zz", &"a".repeat(127), &"A".repeat(128)] {
            assert!(
                key.verify_message(MESSAGE, malformed).is_err(),
                "{malformed:?}"
            );
        }
    }

    #[test]
    fn a_malformed_verification_key_refuses_at_configuration() {
        for malformed in ["", "zz", &"a".repeat(63), &"A".repeat(64)] {
            assert!(
                StateBindingVerifyingKey::from_configured_hex(malformed).is_err(),
                "{malformed:?}"
            );
        }
    }

    /// Domain-separated signatures, digests, MAC prefixes and key-derivation labels must not
    /// share a purpose tag.
    #[test]
    fn every_signing_domain_in_the_workspace_is_distinct() {
        let domains: [&[u8]; 28] = [
            // ratahq-service
            crate::authority_integrity::ENTITY_ROW_DOMAIN.as_bytes(),
            crate::authority_integrity::SET_TERM_DOMAIN.as_bytes(),
            crate::authority_integrity::HEAD_TAG_DOMAIN.as_bytes(),
            crate::authority_integrity::HEAD_SIGNATURE_DOMAIN.as_bytes(),
            crate::authority_integrity::TOKEN_ROW_DOMAIN.as_bytes(),
            crate::authority_integrity::WITNESS_INDEX_DOMAIN.as_bytes(),
            crate::authority_integrity::ROW_KEY_INFO,
            crate::authority_integrity::TERM_KEY_INFO,
            crate::authority_integrity::HEAD_KEY_INFO,
            crate::authority_integrity::TOKEN_KEY_INFO,
            crate::authority_integrity::WITNESS_KEY_INFO,
            crate::custody::HISTORY_CURSOR_MAC_DOMAIN,
            crate::custody::SUBJECT_SESSION_HKDF_SALT,
            crate::custody::SUBJECT_SESSION_HKDF_INFO,
            crate::custody::SUBJECT_SESSION_VERIFIER_LABEL,
            crate::custody::SUBJECT_SESSION_CSRF_LABEL,
            crate::custody::SUBJECT_BINDING_REF_LABEL,
            crate::custody::EVIDENCE_HKDF_SALT,
            crate::custody::EVIDENCE_ATTESTATION_INFO,
            crate::custody::EVIDENCE_GOVERNOR_SEED_INFO,
            // ratahq-engine (the control-receipt domain)
            ratahq_engine::admission::RECEIPT_SIGNING_DOMAIN.as_bytes(),
            ratahq_engine::admission::RECEIPT_AUDIT_DIGEST_DOMAIN.as_bytes(),
            ratahq_engine::roster::CONTROL_AUTHORITY_SIGNING_DOMAIN.as_bytes(),
            // ratahq-identity
            // The retired identity snapshot signing domain (R8 phase 6): signatures under it
            // remain in old stores, so no live domain may reuse it.
            b"ratahq:identity:register-snapshot:v1",
            ratahq_identity::provider_verify::PROVIDER_SUBJECT_DIGEST_DOMAIN.as_bytes(),
            b"ratahq-identity/handle-key-commitment/v1",
            // ratahq-tenancy
            // The retired registry snapshot signing domain, kept distinct for the same reason.
            b"ratahq:tenancy:registry-snapshot:v2",
            ratahq_tenancy::genesis::GENESIS_REGISTRY_PLAN_DIGEST_DOMAIN.as_bytes(),
        ];
        for (index, domain) in domains.iter().enumerate() {
            for other in domains.iter().skip(index + 1) {
                assert_ne!(domain, other, "two signing domains or labels collide");
                assert!(
                    !other.starts_with(domain) && !domain.starts_with(other),
                    "one label is a prefix of another: {:?} / {:?}",
                    String::from_utf8_lossy(domain),
                    String::from_utf8_lossy(other)
                );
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
