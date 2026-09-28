//! Cryptographically sealed policy-decision-point snapshots.
//!
//! Public rehydration goes through [`crate::pdp::PolicyDecisionPoint::restore_sealed`], which
//! verifies a domain-separated ed25519 signature before structural revalidation. Unsealed restore
//! is reachable only through [`crate::pdp::PolicyDecisionPoint::restore`] for tests and internal
//! callers that already hold validated components.

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    delegation::StoredDelegationLedger, error::AuthzError, policy::PolicyRegistry,
    registry::ContextRegistry,
};

/// Domain separator for policy-decision-point snapshot signatures.
///
/// v2 binds the snapshot schema that carries a delegation-authority generation. v1 snapshots
/// (missing that field, unsigned against this domain) refuse restore rather than defaulting
/// the generation to zero.
pub const PDP_SNAPSHOT_SIGNING_DOMAIN: &str = "ratahq:authz:pdp-snapshot:v2";

/// Persisted snapshot schema version. Restore refuses any other value.
pub const PDP_SNAPSHOT_SCHEMA_VERSION: u32 = 2;

const VERIFICATION_KEY_BYTES: usize = 32;
const SIGNATURE_BYTES: usize = 64;

/// Custody-held signing key for policy-decision-point snapshots.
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

/// Configured verification key for sealed policy-decision-point snapshots.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SnapshotVerifyingKey {
    key: VerifyingKey,
}

impl SnapshotVerifyingKey {
    /// Parse a configured key: 64 lowercase hex characters of a valid ed25519 point.
    pub fn from_configured_hex(hex: &str) -> Result<Self, AuthzError> {
        let bytes = decode_hex::<VERIFICATION_KEY_BYTES>(hex).ok_or_else(|| {
            AuthzError::SnapshotAuthorityRefused {
                detail: "verification key is not 64 lowercase hex characters".to_owned(),
            }
        })?;
        let key =
            VerifyingKey::from_bytes(&bytes).map_err(|_| AuthzError::SnapshotAuthorityRefused {
                detail: "verification key is not a canonical ed25519 key".to_owned(),
            })?;
        Ok(Self { key })
    }

    pub(crate) fn verify_snapshot(
        &self,
        snapshot: &[u8],
        signature_hex: &str,
    ) -> Result<(), AuthzError> {
        let signature_bytes = decode_hex::<SIGNATURE_BYTES>(signature_hex).ok_or_else(|| {
            AuthzError::SnapshotSignatureInvalid {
                detail: "signature is not 128 lowercase hex characters".to_owned(),
            }
        })?;
        let signature = Signature::from_bytes(&signature_bytes);
        self.key
            .verify_strict(&signing_message(snapshot), &signature)
            .map_err(|_| AuthzError::SnapshotSignatureInvalid {
                detail: "signature does not verify for this snapshot".to_owned(),
            })
    }
}

/// A policy-decision-point snapshot plus its detached signature.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SealedPdpSnapshot {
    pub snapshot: Vec<u8>,
    pub signature_hex: String,
}

/// Canonical JSON bytes of the durable authority state a restore accepts.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PdpSnapshotWire {
    pub(crate) schema_version: u32,
    pub(crate) registry: String,
    pub(crate) policies: String,
    pub(crate) delegations: String,
}

/// Serialize the durable authority state held by a decision point.
pub(crate) fn encode_pdp_snapshot(
    registry: &ContextRegistry,
    policies: &PolicyRegistry,
    delegations: &crate::delegation::DelegationLedger,
) -> Result<Vec<u8>, AuthzError> {
    let mut snapshot = Vec::new();
    write_pdp_snapshot(&mut snapshot, registry, policies, delegations).map_err(|error| {
        AuthzError::Serialization {
            reason: error.to_string(),
        }
    })?;
    Ok(snapshot)
}

/// Preserve the existing nested-JSON-string wire format while streaming its bytes.
/// Inner JSON never contains unescaped control bytes, so only quote/backslash need
/// escaping again. This avoids allocating three complete intermediate strings.
pub(crate) fn write_pdp_snapshot(
    mut writer: impl std::io::Write,
    registry: &ContextRegistry,
    policies: &PolicyRegistry,
    delegations: &crate::delegation::DelegationLedger,
) -> serde_json::Result<()> {
    use std::io::Write;
    struct Quoted<'a, W>(&'a mut W);
    impl<W: Write> Write for Quoted<'_, W> {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let mut start = 0;
            for (index, byte) in bytes.iter().enumerate() {
                if matches!(byte, b'"' | b'\\') {
                    self.0.write_all(&bytes[start..index])?;
                    self.0.write_all(&[b'\\', *byte])?;
                    start = index + 1;
                }
            }
            self.0.write_all(&bytes[start..])?;
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            self.0.flush()
        }
    }
    let io = serde_json::Error::io;
    writer.write_all(b"{\"schema_version\":").map_err(io)?;
    serde_json::to_writer(&mut writer, &PDP_SNAPSHOT_SCHEMA_VERSION)?;
    writer.write_all(b",\"registry\":\"").map_err(io)?;
    serde_json::to_writer(Quoted(&mut writer), registry)?;
    writer.write_all(b"\",\"policies\":\"").map_err(io)?;
    serde_json::to_writer(Quoted(&mut writer), policies)?;
    writer.write_all(b"\",\"delegations\":\"").map_err(io)?;
    serde_json::to_writer(Quoted(&mut writer), delegations)?;
    writer.write_all(b"\"}").map_err(io)
}

/// Decode sealed snapshot bytes into the components [`crate::pdp::PolicyDecisionPoint::restore`]
/// accepts.
pub(crate) fn decode_pdp_snapshot(
    snapshot: &[u8],
) -> Result<(ContextRegistry, PolicyRegistry, StoredDelegationLedger), AuthzError> {
    let wire: PdpSnapshotWire =
        serde_json::from_slice(snapshot).map_err(|error| AuthzError::RestoreDecode {
            artifact: "policy decision point snapshot",
            reason: error.to_string(),
        })?;
    if wire.schema_version != PDP_SNAPSHOT_SCHEMA_VERSION {
        return Err(AuthzError::RestoreDecode {
            artifact: "policy decision point snapshot",
            reason: format!(
                "unsupported schema version {}, expected {PDP_SNAPSHOT_SCHEMA_VERSION}",
                wire.schema_version
            ),
        });
    }
    let registry = ContextRegistry::restore(&wire.registry)?;
    let policies = PolicyRegistry::restore(&wire.policies)?;
    let delegations = StoredDelegationLedger::decode(&wire.delegations)?;
    Ok((registry, policies, delegations))
}

fn signing_message(snapshot: &[u8]) -> Vec<u8> {
    let digest = format!("sha256:{:x}", Sha256::digest(snapshot));
    canonical_message(
        PDP_SNAPSHOT_SIGNING_DOMAIN,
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
mod streaming_wire_tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn streaming_preserves_the_nested_json_string_wire_exactly() {
        let mut registry = ContextRegistry::new();
        registry
            .register_application(
                crate::ApplicationId::new("wire-application").unwrap(),
                crate::TenantId::new("wire-tenant").unwrap(),
            )
            .unwrap();
        let policies = PolicyRegistry::new();
        let delegations = crate::delegation::DelegationLedger::new();
        let original = PdpSnapshotWire {
            schema_version: PDP_SNAPSHOT_SCHEMA_VERSION,
            registry: serde_json::to_string(&registry).unwrap(),
            policies: serde_json::to_string(&policies).unwrap(),
            delegations: serde_json::to_string(&delegations).unwrap(),
        };
        assert_eq!(
            encode_pdp_snapshot(&registry, &policies, &delegations).unwrap(),
            serde_json::to_vec(&original).unwrap()
        );
    }
}
