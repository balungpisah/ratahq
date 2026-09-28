//! PERSIST-07: real complete-service JSON nested encoding vs the store capacity model.
//!
//! Does not allocate production-scale fixtures. Hardware RSS/p95 remain unmeasured.

#![allow(clippy::unwrap_used)]

use ratahq_authn::authority_snapshot::SealedAuthoritySnapshot;
use ratahq_authz::snapshot::SealedPdpSnapshot;
use ratahq_identity::snapshot::SealedRegisterSnapshot;
use ratahq_service::directory_snapshot::SealedDirectorySnapshot;
use ratahq_service::service::SealedServiceState;
use ratahq_store::{
    SnapshotRevision, complete_composite_encoded_len, encoded_complete_composite_is_persistable,
};
use ratahq_tenancy::snapshot::SealedRegistrySnapshot;

const SIGNATURE_HEX: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn sealed_state(
    identity: Vec<u8>,
    sessions: Vec<u8>,
    decisions: Vec<u8>,
    directory: Vec<u8>,
    registry: Vec<u8>,
    client_authority: Vec<u8>,
    revision: u64,
) -> SealedServiceState {
    SealedServiceState {
        identity: SealedRegisterSnapshot {
            snapshot: identity,
            signature_hex: SIGNATURE_HEX.to_owned(),
        },
        sessions: SealedAuthoritySnapshot {
            snapshot: sessions,
            signature_hex: SIGNATURE_HEX.to_owned(),
        },
        decisions: SealedPdpSnapshot {
            snapshot: decisions,
            signature_hex: SIGNATURE_HEX.to_owned(),
        },
        directory: SealedDirectorySnapshot {
            snapshot: directory,
            signature_hex: SIGNATURE_HEX.to_owned(),
        },
        registry: SealedRegistrySnapshot {
            snapshot: registry,
            signature_hex: SIGNATURE_HEX.to_owned(),
        },
        client_authority,
        binding_signature_hex: SIGNATURE_HEX.to_owned(),
        revision: SnapshotRevision(revision),
    }
}

#[test]
fn remediation_persist_07_real_to_bytes_matches_store_nested_encoding_model() {
    let payloads = [
        (
            b"id".as_slice(),
            b"sess".as_slice(),
            b"dec".as_slice(),
            b"dir".as_slice(),
            b"reg".as_slice(),
            b"ca".as_slice(),
            1u64,
        ),
        (
            &[0, 10, 99, 100, 255],
            &[255; 8],
            &[],
            &[1],
            &[2, 3, 4],
            &[5; 16],
            99,
        ),
    ];
    for (identity, sessions, decisions, directory, registry, client, revision) in payloads {
        let state = sealed_state(
            identity.to_vec(),
            sessions.to_vec(),
            decisions.to_vec(),
            directory.to_vec(),
            registry.to_vec(),
            client.to_vec(),
            revision,
        );
        let actual = state.to_bytes().unwrap();
        let modelled = complete_composite_encoded_len(
            identity, sessions, decisions, directory, registry, client, revision,
        )
        .unwrap();
        assert_eq!(
            actual.len(),
            modelled,
            "SealedServiceState::to_bytes must match the store nested-encoding model"
        );
        assert!(encoded_complete_composite_is_persistable(actual.len()));
    }
}

#[test]
fn remediation_persist_07_parameterized_component_growth_stays_within_budget_or_is_detectable() {
    for registry_len in [0usize, 1, 8, 64, 256] {
        let registry = vec![255u8; registry_len];
        let state = sealed_state(
            b"i".to_vec(),
            b"s".to_vec(),
            b"d".to_vec(),
            b"y".to_vec(),
            registry.clone(),
            b"c".to_vec(),
            2,
        );
        let encoded = state.to_bytes().unwrap();
        let modelled =
            complete_composite_encoded_len(b"i", b"s", b"d", b"y", &registry, b"c", 2).unwrap();
        assert_eq!(encoded.len(), modelled);
        assert!(encoded_complete_composite_is_persistable(encoded.len()));
    }
}

/// PERSIST-07 (independent review): the publication budget is enforced as a preflight predicate
/// at the exact boundary. `PersistedService::commit` calls this same predicate before it
/// poisons itself, so an oversized command is an ordinary refusal, not a poisoned service.
/// The over-budget fixture is a lazily zeroed allocation; only its length is inspected.
#[test]
fn remediation_persist_07_publication_budget_boundary_is_exact() {
    use ratahq_store::{
        MAX_SERVICE_SNAPSHOT_BYTES, SealedServiceSnapshot, check_sealed_service_snapshot,
    };
    let at_budget = SealedServiceSnapshot {
        snapshot_bytes: vec![0u8; MAX_SERVICE_SNAPSHOT_BYTES],
    };
    assert!(check_sealed_service_snapshot(&at_budget).is_ok());
    let over_budget = SealedServiceSnapshot {
        snapshot_bytes: vec![0u8; MAX_SERVICE_SNAPSHOT_BYTES + 1],
    };
    let error = check_sealed_service_snapshot(&over_budget).unwrap_err();
    assert!(
        error.to_string().contains("sealed service snapshot"),
        "{error}"
    );
}

#[test]
fn sweep_snapshot_encoding_refuses_unsafe_runtime_growth() {
    // This is far below the old 512 MiB store ceiling, but cannot be admitted as
    // authority state in the 512 MiB deployment's staging/restore envelope.
    let state = sealed_state(
        vec![0; 8 * 1024 * 1024],
        vec![],
        vec![],
        vec![],
        vec![],
        vec![],
        1,
    );
    assert!(
        state.to_bytes().is_err(),
        "must refuse before base64 encoding and copying payloads"
    );
}

#[test]
fn sweep_snapshot_decode_refuses_oversized_input_before_parsing() {
    let bytes = vec![b' '; ratahq_store::MAX_SERVICE_SNAPSHOT_BYTES + 1];
    assert!(matches!(
        SealedServiceState::from_bytes(&bytes),
        Err(ratahq_service::ServiceError::PersistenceFailed { .. })
    ));
}
