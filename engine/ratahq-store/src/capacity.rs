//! Generated persistable-capacity model for sealed snapshots.
//!
//! Independent producer collection maxima do not prove a complete service can be stored or
//! restarted. This module derives publication budgets from the **real** encoding and backend:
//!
//! 1. PostgreSQL `bytea` cannot hold more than [`POSTGRES_BYTEA_MAX_BYTES`].
//! 2. The public complete snapshot is compact JSON. All six component payloads are padded
//!    standard-base64 strings: four encoded bytes per three payload bytes, plus quotes.
//!    Contribution records and retained operations live in their own tables, not in the seal.
//! 3. Retained history (lifecycle transitions, credential epochs, identity events, authn
//!    journals) is included in the partial estimate. Identity events and the authn journal have
//!    no producer count cap besides `u64` exhaustion; they are fenced only by the encoded
//!    publication budget in the store; the owning service now also counts canonical
//!    payload bytes before staging copies and candidate encoding.
//!
//! The aggregate deliberately omits PDP policy/delegation payloads. It is therefore only a
//! comparison of modelled component estimates with the budgets, never a complete-state fit
//! assertion. Worst-case JSON expansion of estimated payload bytes does not make the estimate
//! a lower bound for the complete composite.
//!
//! A local constrained-container authority ramp is recorded in
//! `audit/2026-09-28/system-sweep/snapshot-capacity.md`. Production/worst-case RSS and
//! p95 remain unmeasured by this analytical model ([`CAPACITY_MEASUREMENT_RESIDUAL`]).
//! Do not treat these constants as a proved latency or peak-allocation worst case.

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

/// JSON keys, `format_version`, revision, six signature strings, and empty component strings in
/// the complete composite. Measured from [`minimal_complete_composite_envelope_bytes`] in tests;
/// this reserve is strictly larger so the derived registry cap stays inside the publication
/// budget even if field names grow slightly.
pub const COMPLETE_COMPOSITE_ENVELOPE_RESERVE_BYTES: u64 = 4096;

/// Local fixtures do not establish the production/worst-case memory or latency bound.
/// CLOSE-05 remains the deployed operational measurement gate.
pub const CAPACITY_MEASUREMENT_RESIDUAL: &str = "UNMEASURED_WORST_CASE: local constrained-container authority fixtures are recorded in \
    audit/2026-09-28/system-sweep/snapshot-capacity.md; deployed PostgreSQL/HTTP p95 and \
    all-shape peak RSS still require the operational admission gate.";

/// Declared producer collection maxima mirrored from owning crates. Changing a producer
/// constant without updating this struct makes the generated model stale; tests compare the
/// registry identifier-character term to the audit's 50_000 × 256 × 128 figure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ProducerBounds {
    pub applications: u64,
    pub tenants: u64,
    pub attempts: u64,
    pub tombstones: u64,
    pub capabilities_per_application: u64,
    pub identifier_bytes: u64,
    pub endpoints_per_application: u64,
    pub contacts_per_application: u64,
    pub credential_references_per_application: u64,
    pub display_name_bytes: u64,
    pub description_bytes: u64,
    pub lifecycle_transitions_per_application: u64,
    pub credential_ledger_applications: u64,
    pub epochs_per_application: u64,
    pub enrolled_principals: u64,
    pub retained_tokens: u64,
    pub retained_assertions: u64,
    pub continuity_entries: u64,
    pub authz_event_log_records: u64,
    /// `None` means no producer count cap (identity events / authn journal).
    pub identity_events: Option<u64>,
    pub authn_journal_entries: Option<u64>,
}

impl ProducerBounds {
    /// Production declared maxima as of the 2026-09-05 persistence audit. These are **not** a
    /// persistability proof.
    pub const DECLARED: Self = Self {
        applications: 50_000,
        tenants: 10_000,
        attempts: 50_000,
        tombstones: 50_000,
        capabilities_per_application: 256,
        identifier_bytes: 128,
        endpoints_per_application: 64,
        contacts_per_application: 32,
        credential_references_per_application: 16,
        display_name_bytes: 256,
        description_bytes: 1024,
        lifecycle_transitions_per_application: 1024,
        credential_ledger_applications: 4_096,
        epochs_per_application: 256,
        enrolled_principals: 100_000,
        retained_tokens: 10_000,
        retained_assertions: 10_000,
        continuity_entries: 16_384,
        authz_event_log_records: 262_144,
        identity_events: Some(16_384),
        authn_journal_entries: Some(16_384),
    };
}

/// One bounded collection's contribution to encoded size.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CollectionTerm {
    pub count: u64,
    pub bytes_per_item_estimate: u64,
    pub payload_estimate: u64,
    pub worst_nested_json_estimate: u64,
}

impl CollectionTerm {
    pub const fn from_count_and_item(count: u64, bytes_per_item_estimate: u64) -> Self {
        let payload_estimate = count.saturating_mul(bytes_per_item_estimate);
        Self {
            count,
            bytes_per_item_estimate,
            payload_estimate,
            worst_nested_json_estimate: json_base64_string_encoded_len(payload_estimate),
        }
    }
}

/// Generated aggregate model. Arithmetic only — never allocates the modelled payload.
/// Retained operations live only in the `operations` table, bounded by the service-supplied
/// retention cutoff; they contribute no bytes to the sealed client authority.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CapacityModel {
    pub bounds: ProducerBounds,
    pub registry_identifier_chars: CollectionTerm,
    pub registry_other_record_fields: CollectionTerm,
    pub lifecycle_history: CollectionTerm,
    pub credential_epochs: CollectionTerm,
    pub directory_principals: CollectionTerm,
    pub client_authority_tokens: CollectionTerm,
    pub client_authority_assertions: CollectionTerm,
    pub continuity_roster_entries: CollectionTerm,
    /// Authz event log is in-memory in the current PDP snapshot schema (not a composite
    /// field). Modelled so a future snapshot that started retaining it cannot silently
    /// exceed the budget.
    pub authz_event_log: CollectionTerm,
    pub identity_events_unbounded: bool,
    pub authn_journal_unbounded: bool,
    /// Worst JSON expansion of the estimated payloads for modelled components. This excludes
    /// PDP decisions and is not a bound or fit verdict for a complete service snapshot.
    pub modelled_components_worst_nested_json_estimate: u64,
    pub publication_budget: u64,
    pub postgres_bytea_max: u64,
    pub derived_max_registry_snapshot_bytes: u64,
    /// Whether this partial estimate is within both budgets. This says nothing about whether
    /// complete state fits because PDP policy/delegation payloads are absent.
    pub partial_estimate_within_budgets: bool,
    pub measurement_residual: &'static str,
}

impl CapacityModel {
    /// Derive the model from parameterized bounds. Small limits are for tests; [`ProducerBounds::DECLARED`]
    /// is the production declared-maxima report.
    pub const fn generate(
        bounds: ProducerBounds,
        publication_budget: u64,
        postgres_bytea_max: u64,
    ) -> Self {
        let registry_identifier_chars = CollectionTerm::from_count_and_item(
            bounds
                .applications
                .saturating_mul(bounds.capabilities_per_application),
            bounds.identifier_bytes,
        );
        let per_application_other = bounds
            .identifier_bytes
            .saturating_mul(2)
            .saturating_add(bounds.display_name_bytes)
            .saturating_add(bounds.description_bytes)
            .saturating_add(
                bounds
                    .endpoints_per_application
                    .saturating_mul(bounds.identifier_bytes),
            )
            .saturating_add(
                bounds
                    .contacts_per_application
                    .saturating_mul(bounds.identifier_bytes),
            )
            .saturating_add(
                bounds
                    .credential_references_per_application
                    .saturating_mul(bounds.identifier_bytes),
            );
        let tenant_payload = bounds.tenants.saturating_mul(
            bounds
                .identifier_bytes
                .saturating_add(bounds.display_name_bytes)
                .saturating_add(bounds.description_bytes),
        );
        let attempt_payload = bounds
            .attempts
            .saturating_mul(bounds.identifier_bytes.saturating_mul(2));
        let tombstone_payload = bounds.tombstones.saturating_mul(bounds.identifier_bytes);
        let registry_other_record_fields = CollectionTerm {
            count: bounds.applications,
            bytes_per_item_estimate: per_application_other,
            payload_estimate: bounds
                .applications
                .saturating_mul(per_application_other)
                .saturating_add(tenant_payload)
                .saturating_add(attempt_payload)
                .saturating_add(tombstone_payload),
            worst_nested_json_estimate: json_base64_string_encoded_len(
                bounds
                    .applications
                    .saturating_mul(per_application_other)
                    .saturating_add(tenant_payload)
                    .saturating_add(attempt_payload)
                    .saturating_add(tombstone_payload),
            ),
        };
        let lifecycle_history = CollectionTerm::from_count_and_item(
            bounds
                .applications
                .saturating_mul(bounds.lifecycle_transitions_per_application),
            bounds.identifier_bytes.saturating_add(64),
        );
        let credential_epochs = CollectionTerm::from_count_and_item(
            bounds
                .credential_ledger_applications
                .saturating_mul(bounds.epochs_per_application),
            bounds.identifier_bytes.saturating_add(32),
        );
        let directory_principals = CollectionTerm::from_count_and_item(
            bounds.enrolled_principals,
            71 + bounds.identifier_bytes.saturating_mul(2) + 32,
        );
        let client_authority_tokens = CollectionTerm::from_count_and_item(
            bounds.retained_tokens,
            bounds
                .identifier_bytes
                .saturating_mul(44)
                .saturating_add(2_048),
        );
        let client_authority_assertions = CollectionTerm::from_count_and_item(
            bounds.retained_assertions,
            bounds
                .identifier_bytes
                .saturating_mul(4)
                .saturating_add(512),
        );
        let continuity_roster_entries = CollectionTerm::from_count_and_item(
            bounds.continuity_entries,
            bounds.identifier_bytes.saturating_add(96),
        );
        let authz_event_log = CollectionTerm::from_count_and_item(
            bounds.authz_event_log_records,
            bounds.identifier_bytes.saturating_add(48),
        );

        let identity_events_unbounded = bounds.identity_events.is_none();
        let authn_journal_unbounded = bounds.authn_journal_entries.is_none();
        let identity_event_payload = match bounds.identity_events {
            Some(count) => count.saturating_mul(bounds.identifier_bytes.saturating_add(96)),
            None => 0,
        };
        let authn_journal_payload = match bounds.authn_journal_entries {
            Some(count) => count.saturating_mul(bounds.identifier_bytes.saturating_add(80)),
            None => 0,
        };

        let registry_document_payload = registry_identifier_chars
            .payload_estimate
            .saturating_add(registry_other_record_fields.payload_estimate)
            .saturating_add(lifecycle_history.payload_estimate)
            .saturating_add(credential_epochs.payload_estimate);
        let client_authority_payload = client_authority_tokens
            .payload_estimate
            .saturating_add(client_authority_assertions.payload_estimate);
        let modelled_components_worst_nested_json_estimate =
            COMPLETE_COMPOSITE_ENVELOPE_RESERVE_BYTES
                .saturating_add(json_base64_string_encoded_len(registry_document_payload))
                .saturating_add(json_base64_string_encoded_len(identity_event_payload))
                .saturating_add(json_base64_string_encoded_len(authn_journal_payload))
                .saturating_add(directory_principals.worst_nested_json_estimate)
                .saturating_add(json_base64_string_encoded_len(client_authority_payload));
        // Decisions (PDP policies/delegations) are an additional base64 payload not bounded
        // by the tenancy/directory/client-auth maxima above. Consequently this comparison must
        // not be interpreted as asserting that a complete snapshot fits.

        let derived_max_registry_snapshot_bytes = max_payload_for_base64_budget(
            publication_budget.saturating_sub(COMPLETE_COMPOSITE_ENVELOPE_RESERVE_BYTES),
        );

        let partial_estimate_within_budgets = modelled_components_worst_nested_json_estimate
            <= publication_budget
            && modelled_components_worst_nested_json_estimate <= postgres_bytea_max
            && !identity_events_unbounded
            && !authn_journal_unbounded;

        Self {
            bounds,
            registry_identifier_chars,
            registry_other_record_fields,
            lifecycle_history,
            credential_epochs,
            directory_principals,
            client_authority_tokens,
            client_authority_assertions,
            continuity_roster_entries,
            authz_event_log,
            identity_events_unbounded,
            authn_journal_unbounded,
            modelled_components_worst_nested_json_estimate,
            publication_budget,
            postgres_bytea_max,
            derived_max_registry_snapshot_bytes,
            partial_estimate_within_budgets,
            measurement_residual: CAPACITY_MEASUREMENT_RESIDUAL,
        }
    }

    pub const fn declared() -> Self {
        Self::generate(
            ProducerBounds::DECLARED,
            super::MAX_SERVICE_SNAPSHOT_BYTES as u64,
            POSTGRES_BYTEA_MAX_BYTES as u64,
        )
    }
}

/// Wire shape matching `ratahq-service` `SealedServiceStateWire` field names and types so the
/// store crate can measure nested encoding without depending on the service crate.
#[derive(Serialize)]
struct CompleteCompositeWire<'a> {
    format_version: u32,
    identity: SealedComponentWire<'a>,
    sessions: SealedComponentWire<'a>,
    decisions: SealedComponentWire<'a>,
    directory: SealedComponentWire<'a>,
    registry: SealedComponentWire<'a>,
    client_authority: String,
    binding_signature_hex: &'a str,
    revision: u64,
}

#[derive(Serialize)]
struct SealedComponentWire<'a> {
    snapshot: String,
    signature_hex: &'a str,
}

const MODEL_SIGNATURE_HEX: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

/// JSON bytes of a complete composite with the given component payloads and 128-hex signatures.
pub fn complete_composite_encoded_len(
    identity: &[u8],
    sessions: &[u8],
    decisions: &[u8],
    directory: &[u8],
    registry: &[u8],
    client_authority: &[u8],
    revision: u64,
) -> Result<usize, StoreError> {
    let wire = CompleteCompositeWire {
        format_version: 8,
        identity: SealedComponentWire {
            snapshot: STANDARD.encode(identity),
            signature_hex: MODEL_SIGNATURE_HEX,
        },
        sessions: SealedComponentWire {
            snapshot: STANDARD.encode(sessions),
            signature_hex: MODEL_SIGNATURE_HEX,
        },
        decisions: SealedComponentWire {
            snapshot: STANDARD.encode(decisions),
            signature_hex: MODEL_SIGNATURE_HEX,
        },
        directory: SealedComponentWire {
            snapshot: STANDARD.encode(directory),
            signature_hex: MODEL_SIGNATURE_HEX,
        },
        registry: SealedComponentWire {
            snapshot: STANDARD.encode(registry),
            signature_hex: MODEL_SIGNATURE_HEX,
        },
        client_authority: STANDARD.encode(client_authority),
        binding_signature_hex: MODEL_SIGNATURE_HEX,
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
    complete_composite_encoded_len(b"", b"", b"", b"", b"", b"", 1)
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
            let encoded =
                complete_composite_encoded_len(&bytes, &bytes, &bytes, &bytes, &bytes, &bytes, 1)
                    .unwrap();
            assert_eq!(
                encoded as u64,
                empty as u64 + 6 * (json_base64_string_encoded_len(len as u64) - 2),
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
    fn remediation_persist_07_declared_partial_estimate_exceeds_publication_budget() {
        let model = CapacityModel::declared();
        assert_eq!(
            model.registry_identifier_chars.payload_estimate,
            50_000 * 256 * 128,
            "audit identifier-character term must be generated, not guessed"
        );
        assert!(
            model.registry_identifier_chars.payload_estimate > POSTGRES_BYTEA_MAX_BYTES as u64,
            "identifier characters alone already exceed PostgreSQL bytea"
        );
        assert!(
            model.modelled_components_worst_nested_json_estimate > model.publication_budget,
            "partial nested-encoding estimate must exceed the complete-service budget"
        );
        assert!(
            !model.partial_estimate_within_budgets,
            "declared producer estimates exceed the budgets without claiming complete fit"
        );
        assert!(!model.identity_events_unbounded);
        assert!(!model.authn_journal_unbounded);
        assert_eq!(model.measurement_residual, CAPACITY_MEASUREMENT_RESIDUAL);
        assert!(
            model.derived_max_registry_snapshot_bytes as usize == MAX_REGISTRY_SNAPSHOT_BYTES,
            "store registry cap must equal the generated nested-encoding budget"
        );
        const {
            assert!(MAX_SERVICE_SNAPSHOT_BYTES < POSTGRES_BYTEA_MAX_BYTES);
            assert!(MAX_REGISTRY_SNAPSHOT_BYTES < MAX_SERVICE_SNAPSHOT_BYTES);
        }
        assert!(
            json_base64_string_encoded_len(MAX_REGISTRY_SNAPSHOT_BYTES as u64)
                + COMPLETE_COMPOSITE_ENVELOPE_RESERVE_BYTES
                <= MAX_SERVICE_SNAPSHOT_BYTES as u64,
            "a max-size registry nested into an otherwise-empty composite must still fit"
        );
    }

    #[test]
    fn remediation_persist_07_small_partial_estimate_can_be_within_budgets() {
        let small = ProducerBounds {
            applications: 2,
            tenants: 1,
            attempts: 1,
            tombstones: 0,
            capabilities_per_application: 3,
            identifier_bytes: 4,
            endpoints_per_application: 1,
            contacts_per_application: 1,
            credential_references_per_application: 1,
            display_name_bytes: 4,
            description_bytes: 8,
            lifecycle_transitions_per_application: 2,
            credential_ledger_applications: 1,
            epochs_per_application: 2,
            enrolled_principals: 2,
            retained_tokens: 1,
            retained_assertions: 1,
            continuity_entries: 1,
            authz_event_log_records: 1,
            identity_events: Some(2),
            authn_journal_entries: Some(2),
        };
        let model = CapacityModel::generate(small, 64 * 1024, POSTGRES_BYTEA_MAX_BYTES as u64);
        assert!(
            model.partial_estimate_within_budgets,
            "tiny modelled-component estimate should be within both budgets"
        );
        assert_eq!(model.registry_identifier_chars.payload_estimate, 2 * 3 * 4);
        assert!(!model.identity_events_unbounded);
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
    }
}
