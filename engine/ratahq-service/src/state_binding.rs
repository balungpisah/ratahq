//! Cryptographically bound sealed service state.
//!
//! The components of a sealed service state decide what every authenticated subject may do.
//! Restoring them without a binding signature would let anyone who can hand the service a
//! composite splice a stale component onto a current one — the same forgery the wave-one
//! crates closed for their own state. So the whole state gets the same treatment: its own
//! signing domain, its own key, and no public path that accepts unsigned bytes.
//!
//! The format-11 authority head signs with this key under its own domain
//! (`authority_integrity::HEAD_SIGNATURE_DOMAIN`). The legacy four-component binding message
//! below is test-only: it is the attack input proving an old composite signature by the same
//! key cannot authenticate a head.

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
                detail: "the sealed components were not sealed together".to_owned(),
            })
    }
}

/// Domain separator for the signature that binds a whole sealed service state together.
///
/// `v7` binds the identity, registry, client authority and owner-grant digests plus the durable
/// revision. Earlier domains bound other component tuples, so their signatures can never
/// authenticate this composite with a component silently omitted.
pub const SERVICE_STATE_SIGNING_DOMAIN: &str = "ratahq:service:sealed-state-binding:v7";

/// The message that binds every component of a sealed service state to the others.
///
/// Identity and registry carry their own signatures, proving each was sealed by this
/// operator. Client authority and owner grants carry no separate signature. This binding
/// authenticates all four components and proves they were sealed *together*: without it,
/// individually valid components could be spliced between snapshots or raw authority bytes
/// substituted to revive authority withdrawn in a newer state.
///
/// Nor does it prove the composite is *current*, which is why the store revision is a field of
/// the signed message: sealing binds the four digests to the revision the durable row held at
/// sealing time, and restore recomputes the same message from the sealed state's own revision.
/// A revision outside the binding could be stripped while every signature still verified, and
/// a complete OLDER state would restore.
#[cfg(test)]
pub(crate) fn state_binding_message(
    components: [&[u8]; 4],
    revision: ratahq_store::SnapshotRevision,
) -> Vec<u8> {
    let mut fields: Vec<String> = components
        .iter()
        .map(|bytes| format!("sha256:{:x}", <sha2::Sha256 as sha2::Digest>::digest(bytes)))
        .collect();
    fields.push(format!("revision:{}", revision.0));
    canonical_message(
        SERVICE_STATE_SIGNING_DOMAIN,
        fields.iter().map(String::as_str),
    )
}

#[cfg(test)]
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

    const COMPONENTS: [&[u8]; 4] = [b"identity", b"registry", b"client", b"owner_grants"];

    fn binding_message() -> Vec<u8> {
        state_binding_message(COMPONENTS, ratahq_store::SnapshotRevision(1))
    }

    #[test]
    fn a_signed_state_binding_verifies() {
        let signer = signer();
        let key = verifying(&signer);
        let message = binding_message();
        let signature = signer.sign_message(&message);
        assert!(key.verify_message(&message, &signature).is_ok());
    }

    #[test]
    fn a_mutated_state_binding_refuses() {
        let signer = signer();
        let key = verifying(&signer);
        let signature = signer.sign_message(&binding_message());
        for (position, component) in COMPONENTS.iter().enumerate() {
            let mut tampered = component.to_vec();
            tampered[0] ^= 1;
            let mut components: [&[u8]; 4] = COMPONENTS;
            components[position] = &tampered;
            let mutated = state_binding_message(components, ratahq_store::SnapshotRevision(1));
            let error = key.verify_message(&mutated, &signature).unwrap_err();
            assert!(
                matches!(error, ServiceError::StateBindingInvalid { .. }),
                "component {position}: {error:?}"
            );
        }
        let moved = state_binding_message(COMPONENTS, ratahq_store::SnapshotRevision(2));
        assert!(key.verify_message(&moved, &signature).is_err());
    }

    #[test]
    fn a_signature_from_the_wrong_key_refuses() {
        let key = verifying(&signer());
        let foreign = StateBindingSigner::from_custody_secret([8u8; 32]);
        let signature = foreign.sign_message(&binding_message());
        assert!(key.verify_message(&binding_message(), &signature).is_err());
    }

    #[test]
    fn a_malformed_signature_refuses_before_verification() {
        let key = verifying(&signer());
        for malformed in ["", "zz", &"a".repeat(127), &"A".repeat(128)] {
            assert!(
                key.verify_message(&binding_message(), malformed).is_err(),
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
        let domains: [&[u8]; 29] = [
            // ratahq-service
            SERVICE_STATE_SIGNING_DOMAIN.as_bytes(),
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
            // The retired control-receipt and control-authority domains: a live domain that
            // reused one would accept signatures made for another purpose.
            b"ratahq:control-receipt:v1",
            b"ratahq:signed-control-receipt-audit:v1",
            b"ratahq:operator-control-authority:v1",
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
