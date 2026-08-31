//! Cryptographically sealed registry snapshots.
//!
//! The registry decides which applications exist, which tenant owns each one, and which
//! identifiers are permanently reserved. Restoring one from unsigned bytes would let anyone who
//! can hand the process a snapshot invent an application, move it to a tenant of their choosing,
//! or — the one the contract calls release-blocking — drop a tombstone and reassign a retired
//! identifier. So the registry gets what the wave-one crates got: its own signing domain, its own
//! key, and no public path that accepts unsigned bytes.
//!
//! The construction mirrors `ratahq_identity::snapshot` and `ratahq_service::directory_snapshot`
//! deliberately, down to the length-prefixed canonical message and `verify_strict`. A second,
//! subtly different implementation of the same thing is a place for the two to disagree.
//!
//! # What this module does NOT establish
//!
//! - **A signature is not a fact.** It says these bytes came from the holder of that key,
//!   unaltered. It says nothing about whether the state they describe is coherent, and a
//!   correctly-signed incoherent snapshot is the threat that matters: whoever holds the sealing
//!   key can write any registry they like. Structural revalidation is what stands behind the
//!   signature, and it lives in [`crate::registry::ApplicationRegistry::restore_sealed`] and in
//!   the `TryFrom` conversions of [`crate::lifecycle`] and [`crate::credential`].
//! - **There is no custody, rotation, or revocation of the signing key itself.**
//!   [`RegistrySnapshotSigner::from_custody_secret`] takes 32 bytes from a caller who got them
//!   from somewhere this module cannot see. There is no key identifier in the sealed form, so a
//!   restore cannot tell which key it should have been signed by; it can only check the one it
//!   was handed.
//! - **There is no freshness.** A sealed snapshot carries no sequence number, no timestamp, and
//!   no link to the snapshot before it. An old snapshot, correctly signed, verifies forever, so
//!   replacing current state with a stale seal is a rollback this module cannot detect. The
//!   service layer detects it: `ratahq-service` binds the store revision into its whole-state
//!   binding and refuses a restore whose revision is not the store's current one — restores are
//!   fresh when the store is reachable and the revision is current, and not otherwise.
//! - **It is not a store.** Sealing serializes one process's memory. Nothing here writes,
//!   replicates, or orders snapshots, and two snapshots of the same registry taken at two
//!   instants have no defined relationship.

use std::collections::{BTreeMap, BTreeSet};

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::credential::CredentialLedger;
use crate::domain::{ApplicationId, AttemptId, TenantId};
use crate::error::TenancyError;
use crate::genesis::GenesisRegistryState;
use crate::lifecycle::LifecycleHistory;
use crate::record::{ApplicationRecord, TenantRecord};

/// Domain separator for registry snapshot signatures.
///
/// Distinct from every other snapshot domain in the workspace, so a snapshot sealed for one
/// module's state can never verify as another's.
pub const REGISTRY_SNAPSHOT_SIGNING_DOMAIN: &str = "ratahq:tenancy:registry-snapshot:v1";

const VERIFICATION_KEY_BYTES: usize = 32;
const SIGNATURE_BYTES: usize = 64;

/// Custody-held signing key for registry snapshots.
pub struct RegistrySnapshotSigner {
    key: SigningKey,
}

impl RegistrySnapshotSigner {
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

impl std::fmt::Debug for RegistrySnapshotSigner {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("RegistrySnapshotSigner")
            .field("key", &"<redacted>")
            .finish()
    }
}

/// Configured verification key for sealed registry snapshots.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RegistrySnapshotVerifyingKey {
    key: VerifyingKey,
}

impl RegistrySnapshotVerifyingKey {
    /// Parse a configured key: 64 lowercase hex characters of a valid ed25519 point.
    pub fn from_configured_hex(hex: &str) -> Result<Self, TenancyError> {
        let bytes = decode_hex::<VERIFICATION_KEY_BYTES>(hex).ok_or_else(|| {
            TenancyError::SnapshotAuthorityRefused {
                detail: "registry verification key is not 64 lowercase hex characters".to_owned(),
            }
        })?;
        let key = VerifyingKey::from_bytes(&bytes).map_err(|_| {
            TenancyError::SnapshotAuthorityRefused {
                detail: "registry verification key is not a canonical ed25519 key".to_owned(),
            }
        })?;
        Ok(Self { key })
    }

    pub(crate) fn verify_snapshot(
        &self,
        snapshot: &[u8],
        signature_hex: &str,
    ) -> Result<(), TenancyError> {
        let signature_bytes = decode_hex::<SIGNATURE_BYTES>(signature_hex).ok_or_else(|| {
            TenancyError::SnapshotSignatureInvalid {
                detail: "signature is not 128 lowercase hex characters".to_owned(),
            }
        })?;
        let signature = Signature::from_bytes(&signature_bytes);
        self.key
            .verify_strict(&signing_message(snapshot), &signature)
            .map_err(|_| TenancyError::SnapshotSignatureInvalid {
                detail: "signature does not verify for this registry snapshot".to_owned(),
            })
    }
}

/// A registry snapshot plus its detached signature.
///
/// The bytes are opaque here on purpose: nothing constructs a [`RegistrySnapshotDocument`] from
/// them except [`crate::registry::ApplicationRegistry::restore_sealed`], which verifies the
/// signature first.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SealedRegistrySnapshot {
    pub snapshot: Vec<u8>,
    pub signature_hex: String,
}

/// The whole of the registry's state, in the order it seals.
///
/// Every field is crate-private, so no caller outside this crate can build one and hand it to a
/// restore: the only way in is through verified bytes.
#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrySnapshotDocument {
    pub(crate) tenants: BTreeMap<TenantId, TenantRecord>,
    pub(crate) applications: BTreeMap<ApplicationId, ApplicationRecord>,
    pub(crate) histories: BTreeMap<ApplicationId, LifecycleHistory>,
    pub(crate) credentials: CredentialLedger,
    pub(crate) tombstones: BTreeSet<ApplicationId>,
    pub(crate) attempts: BTreeMap<AttemptId, String>,
    /// The tenant each tombstoned application belonged to, so succession checks keep working
    /// after the record is gone.
    ///
    /// Defaulted so a snapshot written before this field existed still loads. Restore then
    /// refuses it on the substantive ground — a tombstone with no recorded former tenant —
    /// rather than on a parse error that says nothing about why.
    #[serde(default)]
    pub(crate) tombstoned_tenant: BTreeMap<ApplicationId, TenantId>,
    pub(crate) singleton_owner: BTreeMap<TenantId, ApplicationId>,
    /// The application each system-created singleton tenant has EVER held, so the "exactly one
    /// application" upper bound outlives tombstones.
    ///
    /// Tombstoning clears current ownership but never this record: the tenant's one application
    /// is spent forever, and registration refuses it a second. Defaulted, so a snapshot written
    /// before this field existed still DECODES — but it still loads UNLESS it records singleton
    /// ownership. Such snapshots refuse on the substantive ground, in both shapes: an
    /// old-format snapshot holding a LIVE singleton owner refuses because current ownership
    /// without the lifetime record is a state no sequence of operations produces, and an
    /// old-format snapshot holding a TOMBSTONED singleton application refuses because no
    /// lifetime record names the tombstoned application of its singleton former tenant.
    /// Neither refusal is a parse error; each says why. A pre-field snapshot that never held a
    /// singleton tenant still restores unchanged.
    #[serde(default)]
    pub(crate) singleton_ever_owned: BTreeMap<TenantId, ApplicationId>,
    /// `None` only while decoding a snapshot written before this field existed. Restore classifies
    /// a missing field from the registry contents, while every newly sealed snapshot writes an
    /// explicit state.
    #[serde(default)]
    pub(crate) genesis: Option<GenesisRegistryState>,
}

/// Serialize a document to the bytes that get signed.
///
/// Deterministic: every collection in it is a `BTreeMap` or `BTreeSet`, so two registries holding
/// the same content seal to the same bytes and a round trip is byte-identical.
pub(crate) fn encode_document(
    document: &RegistrySnapshotDocument,
) -> Result<Vec<u8>, TenancyError> {
    serde_json::to_vec(document).map_err(|error| TenancyError::RecordSerialization {
        reason: error.to_string(),
    })
}

/// Decode verified bytes into a document, re-validating every record on the way in.
///
/// Each nested type's `TryFrom` runs here, so a decode failure is already a revalidation failure:
/// the two are the same refusal because there is no way to hold a decoded-but-unchecked record.
pub(crate) fn decode_document(bytes: &[u8]) -> Result<RegistrySnapshotDocument, TenancyError> {
    serde_json::from_slice(bytes).map_err(|error| TenancyError::RestoreRevalidationFailed {
        detail: error.to_string(),
    })
}

fn signing_message(snapshot: &[u8]) -> Vec<u8> {
    let digest = format!("sha256:{:x}", Sha256::digest(snapshot));
    canonical_message(
        REGISTRY_SNAPSHOT_SIGNING_DOMAIN,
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

    fn signer() -> RegistrySnapshotSigner {
        RegistrySnapshotSigner::from_custody_secret([4u8; 32])
    }

    fn verifying(signer: &RegistrySnapshotSigner) -> RegistrySnapshotVerifyingKey {
        RegistrySnapshotVerifyingKey::from_configured_hex(&signer.verification_key_hex()).unwrap()
    }

    #[test]
    fn a_signed_registry_snapshot_verifies() {
        let signer = signer();
        let key = verifying(&signer);
        let snapshot = b"registry-bytes".to_vec();
        let signature = signer.sign_snapshot(&snapshot);
        assert!(key.verify_snapshot(&snapshot, &signature).is_ok());
    }

    #[test]
    fn a_mutated_registry_snapshot_refuses() {
        let signer = signer();
        let key = verifying(&signer);
        let signature = signer.sign_snapshot(b"registry-bytes");
        let error = key
            .verify_snapshot(b"registry-bytez", &signature)
            .unwrap_err();
        assert!(
            matches!(error, TenancyError::SnapshotSignatureInvalid { .. }),
            "{error:?}"
        );
    }

    #[test]
    fn a_signature_from_the_wrong_key_refuses() {
        let key = verifying(&signer());
        let foreign = RegistrySnapshotSigner::from_custody_secret([5u8; 32]);
        let signature = foreign.sign_snapshot(b"registry-bytes");
        assert!(key.verify_snapshot(b"registry-bytes", &signature).is_err());
    }

    #[test]
    fn a_malformed_signature_refuses_before_verification() {
        let key = verifying(&signer());
        for malformed in ["", "zz", &"a".repeat(127), &"A".repeat(128)] {
            assert!(
                key.verify_snapshot(b"registry-bytes", malformed).is_err(),
                "{malformed:?}"
            );
        }
    }

    #[test]
    fn a_malformed_verification_key_refuses_at_configuration() {
        for malformed in ["", "zz", &"a".repeat(63), &"A".repeat(64)] {
            let error = RegistrySnapshotVerifyingKey::from_configured_hex(malformed).unwrap_err();
            assert!(
                matches!(error, TenancyError::SnapshotAuthorityRefused { .. }),
                "{malformed:?}: {error:?}"
            );
        }
    }

    /// The registry snapshot domain against the four domains this crate can see without
    /// inverting dependency direction: identity, and the two service domains. This is a LOCAL
    /// check over exactly those four literals, not a workspace-wide one — `ratahq-identity`
    /// (and authn/authz/engine) are not dependencies of this crate, and adding one for a string
    /// comparison would invert the dependency direction. The other domains are therefore
    /// compared as the literals they are declared as; if one of them is ever renamed, this test
    /// keeps asserting about a domain that no longer exists, which is the honest cost of not
    /// taking the dependency. The true workspace-wide comparison — against the real constants
    /// of every crate — lives in `ratahq-service`, which depends on all of them
    /// (`every_signing_domain_in_the_workspace_is_distinct` in `directory_snapshot`).
    #[test]
    fn the_snapshot_signing_domain_differs_from_the_other_snapshot_domains() {
        let domains = [
            REGISTRY_SNAPSHOT_SIGNING_DOMAIN,
            "ratahq:identity:register-snapshot:v1",
            "ratahq:service:principal-directory:v1",
            "ratahq:service:sealed-state-binding:v2",
        ];
        for (index, domain) in domains.iter().enumerate() {
            for other in domains.iter().skip(index + 1) {
                assert_ne!(domain, other);
            }
        }
    }

    #[test]
    fn the_signer_debug_output_redacts_the_key() {
        let rendered = format!("{:?}", signer());
        assert!(rendered.contains("<redacted>"));
        assert!(!rendered.contains("0404"));
    }
}
