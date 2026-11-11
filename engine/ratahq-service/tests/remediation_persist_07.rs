//! PERSIST-07: the store's sealed-snapshot publication budget at its exact boundary.
//!
//! The service's legacy composite codec, and its encoding-model tests, were deleted in R8
//! phase 6; this file keeps only the store-ceiling check until the store slice removes it.

#![allow(clippy::unwrap_used)]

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
