//! PERSIST-07: the store's publication bound at its exact boundary.
//!
//! The sealed composite and its 8 MiB budget were deleted in R8 phase 6. What a commit
//! publishes now is the signed authority head (plus rows bounded per row and per commit), and
//! the head's bound is [`ratahq_store::MAX_AUTHORITY_HEAD_BYTES`].

#![allow(clippy::unwrap_used)]

/// PERSIST-07 (independent review): the publication bound is enforced as a shape predicate at
/// the exact boundary. Both adapters run this same predicate in `commit_authority` before any
/// write, so an oversized head is an ordinary refusal that leaves the store untouched.
#[test]
fn remediation_persist_07_publication_budget_boundary_is_exact() {
    use ratahq_store::{MAX_AUTHORITY_HEAD_BYTES, SealedServiceSnapshot, check_authority_head};
    let at_budget = SealedServiceSnapshot {
        snapshot_bytes: vec![0u8; MAX_AUTHORITY_HEAD_BYTES],
    };
    assert!(check_authority_head(&at_budget).is_ok());
    for refused_len in [0, MAX_AUTHORITY_HEAD_BYTES + 1] {
        let refused = SealedServiceSnapshot {
            snapshot_bytes: vec![0u8; refused_len],
        };
        let error = check_authority_head(&refused).unwrap_err();
        assert!(error.to_string().contains("authority head"), "{error}");
    }
}
