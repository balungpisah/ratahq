//! Encoded-size helpers for the retired sealed composite.
//!
//! The persisted authority is now the authority rows plus a head bounded by
//! [`MAX_AUTHORITY_HEAD_BYTES`](crate::MAX_AUTHORITY_HEAD_BYTES). What remains here measures
//! the old complete composite (compact JSON whose component payloads are padded
//! standard-base64 strings) and its budget. It stays only while `ratahq-service` still
//! imports [`complete_composite_encoded_len`], [`encoded_complete_composite_is_persistable`]
//! and the budgets derived from these helpers; the declared-producer capacity model that
//! used to live here is gone with the composite write.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::Serialize;

use crate::StoreError;

/// PostgreSQL `bytea` maximum. A store publication that exceeds this cannot restart on the
/// production adapter, regardless of the in-memory reference.
pub const POSTGRES_BYTEA_MAX_BYTES: usize = 1024 * 1024 * 1024;

/// Largest payload whose padded base64 JSON string fits in `encoded_budget`.
pub const fn max_payload_for_base64_budget(encoded_budget: u64) -> u64 {
    3 * (encoded_budget.saturating_sub(2) / 4)
}

/// Compact JSON standard-base64 string encoding of `n` payload bytes: `"` + 4·⌈n/3⌉ + `"`.
pub const fn json_base64_string_encoded_len(payload_len: u64) -> u64 {
    payload_len.div_ceil(3).saturating_mul(4).saturating_add(2)
}

/// JSON keys, `format_version`, revision, three signature strings, and empty component strings in
/// the complete composite. Measured from [`minimal_complete_composite_envelope_bytes`] in tests;
/// this reserve is strictly larger so the derived registry cap stays inside the publication
/// budget even if field names grow slightly.
pub const COMPLETE_COMPOSITE_ENVELOPE_RESERVE_BYTES: u64 = 4096;

/// Wire shape matching `ratahq-service` `SealedServiceStateWire` field names and types so the
/// store crate can measure nested encoding without depending on the service crate.
#[derive(Serialize)]
struct CompleteCompositeWire<'a> {
    format_version: u32,
    identity: SealedComponentWire<'a>,
    registry: SealedComponentWire<'a>,
    client_authority: String,
    owner_grants: String,
    binding_signature_hex: &'a str,
    revision: u64,
}

#[derive(Serialize)]
struct SealedComponentWire<'a> {
    snapshot: String,
    signature_hex: &'a str,
}

const MODEL_SIGNATURE_HEX: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

/// JSON bytes of a complete composite with the given component payloads, the real component
/// signature width, and the caller-supplied binding signature width.
pub fn complete_composite_encoded_len(
    identity: &[u8],
    registry: &[u8],
    client_authority: &[u8],
    owner_grants: &[u8],
    binding_signature_hex: &str,
    revision: u64,
) -> Result<usize, StoreError> {
    let wire = CompleteCompositeWire {
        format_version: 10,
        identity: SealedComponentWire {
            snapshot: STANDARD.encode(identity),
            signature_hex: MODEL_SIGNATURE_HEX,
        },
        registry: SealedComponentWire {
            snapshot: STANDARD.encode(registry),
            signature_hex: MODEL_SIGNATURE_HEX,
        },
        client_authority: STANDARD.encode(client_authority),
        owner_grants: STANDARD.encode(owner_grants),
        binding_signature_hex,
        revision,
    };
    serde_json::to_vec(&wire)
        .map(|bytes| bytes.len())
        .map_err(|error| StoreError::Serialization {
            reason: error.to_string(),
        })
}

/// Envelope size: empty component payloads, real signature width, and the current format.
pub fn minimal_complete_composite_envelope_bytes() -> Result<usize, StoreError> {
    complete_composite_encoded_len(b"", b"", b"", b"", MODEL_SIGNATURE_HEX, 1)
}

/// Publication fence used by snapshot gates. Parameterized so tests can prove the boundary
/// without allocating the production maximum.
pub fn check_encoded_len_against_budget(
    encoded_len: usize,
    budget: usize,
    label: &str,
) -> Result<(), StoreError> {
    if encoded_len == 0 || encoded_len > budget {
        return Err(StoreError::RecordRefused {
            reason: format!(
                "{label} encoded length {encoded_len} is outside the persistable publication \
                 budget of {budget} bytes"
            ),
        });
    }
    Ok(())
}

/// True when the encoded complete composite can be stored and restored on the production
/// adapter (under the complete-service budget, which is already below `bytea`).
pub fn encoded_complete_composite_is_persistable(encoded_len: usize) -> bool {
    encoded_len > 0
        && encoded_len <= crate::MAX_SERVICE_SNAPSHOT_BYTES
        && encoded_len <= POSTGRES_BYTEA_MAX_BYTES
}

#[cfg(test)]
mod persist_07_tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::{
        MAX_REGISTRY_SNAPSHOT_BYTES, MAX_SERVICE_SNAPSHOT_BYTES, SealedServiceSnapshot,
        check_sealed_service_snapshot,
    };

    const SMALL_BUDGETS: &[usize] = &[32, 64, 128, 256, 512];

    #[test]
    fn remediation_persist_07_base64_string_length_matches_serde() {
        for len in [0usize, 1, 2, 3, 4, 5, 6, 255, 256, 3 * 1024 + 1] {
            let payload = vec![0xA5u8; len];
            let serde_len = serde_json::to_vec(&STANDARD.encode(&payload))
                .unwrap()
                .len();
            assert_eq!(
                json_base64_string_encoded_len(len as u64),
                serde_len as u64,
                "{len}"
            );
        }
    }

    #[test]
    fn remediation_persist_07_parameterized_small_limit_publication_fence() {
        for &budget in SMALL_BUDGETS {
            check_encoded_len_against_budget(budget, budget, "at-budget").unwrap();
            check_encoded_len_against_budget(1.min(budget), budget, "one-byte").unwrap();
            assert!(matches!(
                check_encoded_len_against_budget(budget + 1, budget, "over-budget"),
                Err(StoreError::RecordRefused { .. }),
            ));
            assert!(
                check_encoded_len_against_budget(0, budget, "empty").is_err(),
                "empty encoded payload is not a complete snapshot"
            );
        }
    }

    #[test]
    fn complete_composite_base64_length_is_exact_for_every_component() {
        let empty = minimal_complete_composite_envelope_bytes().unwrap();
        for len in [0usize, 1, 2, 3, 4, 255, 256] {
            let bytes = vec![255; len];
            let encoded = complete_composite_encoded_len(
                &bytes,
                &bytes,
                &bytes,
                &bytes,
                MODEL_SIGNATURE_HEX,
                1,
            )
            .unwrap();
            assert_eq!(
                encoded as u64,
                empty as u64 + 4 * (json_base64_string_encoded_len(len as u64) - 2),
            );
        }
    }

    #[test]
    fn base64_budget_inverse_admits_exactly_the_largest_payload() {
        for budget in 2..=256 {
            let payload = max_payload_for_base64_budget(budget);
            assert!(json_base64_string_encoded_len(payload) <= budget);
            assert!(json_base64_string_encoded_len(payload + 1) > budget);
        }
        assert_eq!(max_payload_for_base64_budget(0), 0);
        assert_eq!(max_payload_for_base64_budget(1), 0);
    }

    #[test]
    fn remediation_persist_07_store_gates_accept_small_snapshots_and_share_budget_predicate() {
        let ok_service = SealedServiceSnapshot {
            snapshot_bytes: vec![7; 16],
        };
        check_sealed_service_snapshot(&ok_service).unwrap();
        assert!(encoded_complete_composite_is_persistable(16));
        assert!(!encoded_complete_composite_is_persistable(0));
        assert!(!encoded_complete_composite_is_persistable(
            MAX_SERVICE_SNAPSHOT_BYTES.saturating_add(1)
        ));
        assert!(
            check_encoded_len_against_budget(
                MAX_REGISTRY_SNAPSHOT_BYTES.saturating_add(1),
                MAX_REGISTRY_SNAPSHOT_BYTES,
                "registry",
            )
            .is_err()
        );
    }

    #[test]
    fn remediation_persist_07_envelope_reserve_covers_measured_empty_composite() {
        let measured = minimal_complete_composite_envelope_bytes().unwrap();
        assert!(
            measured as u64 <= COMPLETE_COMPOSITE_ENVELOPE_RESERVE_BYTES,
            "envelope reserve {COMPLETE_COMPOSITE_ENVELOPE_RESERVE_BYTES} must cover measured {measured}"
        );
        assert!(measured > 200, "envelope must include keys and signatures");
        const {
            assert!(MAX_SERVICE_SNAPSHOT_BYTES < POSTGRES_BYTEA_MAX_BYTES);
            assert!(MAX_REGISTRY_SNAPSHOT_BYTES < MAX_SERVICE_SNAPSHOT_BYTES);
        }
        assert_eq!(
            MAX_REGISTRY_SNAPSHOT_BYTES as u64,
            max_payload_for_base64_budget(
                MAX_SERVICE_SNAPSHOT_BYTES as u64 - COMPLETE_COMPOSITE_ENVELOPE_RESERVE_BYTES
            ),
            "the registry cap is the nested-encoding budget left after the envelope reserve"
        );
        assert!(
            json_base64_string_encoded_len(MAX_REGISTRY_SNAPSHOT_BYTES as u64)
                + COMPLETE_COMPOSITE_ENVELOPE_RESERVE_BYTES
                <= MAX_SERVICE_SNAPSHOT_BYTES as u64,
            "a max-size registry nested into an otherwise-empty composite must still fit"
        );
    }
}
