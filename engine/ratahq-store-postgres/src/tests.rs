#![allow(clippy::unwrap_used)]

use crate::connection::{POOL_ACQUIRE_TIMEOUT, SERVING_SESSION_BOUNDS};
use crate::contribution::contribution_range_cover;
use crate::journal::journal_bounds;
use crate::rows::{from_json, to_json, verify_content_digest};
use crate::transaction::{is_commit_abort_sqlstate, is_retryable_sqlstate};
use ratahq_engine::{FirstPartyControlRoster, OperatorPrincipal};
use ratahq_store::{MAX_JOURNAL_PAGE, StoreError, content_sha256};
use serde_json::Value;
use std::time::Duration;

use ratahq_engine::{ControllerId, SubjectId};

fn roster() -> FirstPartyControlRoster {
    FirstPartyControlRoster {
        operator_principal: OperatorPrincipal::new("operator-principal").unwrap(),
        entries: [(
            SubjectId::new("alice").unwrap(),
            ControllerId::new("carol").unwrap(),
        )]
        .into(),
    }
}

#[test]
fn radix_cover_is_exact_disjoint_bounded_and_accepts_full_u64() {
    let verify = |start: u64, end: u64| {
        let (levels, prefixes) = contribution_range_cover(start, end);
        assert_eq!(levels.len(), prefixes.len());
        assert!(levels.len() <= 466);
        let mut next = u128::from(start);
        for (level, prefix) in levels.into_iter().zip(prefixes) {
            assert!((0..=16).contains(&level));
            let width = 16_u128.pow(u32::try_from(level).unwrap());
            let lower = prefix.parse::<u128>().unwrap() * width;
            assert_eq!(lower, next, "gap or overlapping range at {start}..={end}");
            next += width;
            assert!(next <= u128::from(end) + 1);
        }
        assert_eq!(next, u128::from(end) + 1);
    };
    for start in 0..128 {
        for end in start..128 {
            verify(start, end);
            verify(u64::MAX - end, u64::MAX - start);
        }
    }
    for level in 0..16 {
        let boundary = 1_u64 << (level * 4);
        verify(boundary - 1, boundary);
        verify(1, u64::MAX - boundary);
    }
    let mut random = 0x5f47_64aa_5312_8021_u64;
    for _ in 0..2048 {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        let left = random;
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        verify(left.min(random), left.max(random));
    }
    verify(0, u64::MAX);
    verify(1, u64::MAX - 1);
    assert_eq!(
        contribution_range_cover(0, u64::MAX),
        (vec![16], vec!["0".to_owned()])
    );
}

#[test]
fn only_concurrency_sqlstates_retry() {
    assert!(is_retryable_sqlstate(Some("40001")));
    assert!(is_retryable_sqlstate(Some("40P01")));
    assert!(is_retryable_sqlstate(Some("23505")));
    // Not concurrency: check violation, undefined table, insufficient privilege,
    // syntax error, and a driver error with no SQLSTATE at all.
    assert!(!is_retryable_sqlstate(Some("23514")));
    assert!(!is_retryable_sqlstate(Some("42P01")));
    assert!(!is_retryable_sqlstate(Some("42501")));
    assert!(!is_retryable_sqlstate(Some("42601")));
    assert!(!is_retryable_sqlstate(None));
}

#[test]
fn only_serialization_aborts_prove_a_failed_commit_rolled_back() {
    assert!(is_commit_abort_sqlstate(Some("40001")));
    assert!(is_commit_abort_sqlstate(Some("40P01")));
    // A unique violation is retryable inside the attempt but is not a commit-time proof,
    // and a lost connection (no SQLSTATE) or an admin termination may follow a local commit.
    assert!(!is_commit_abort_sqlstate(Some("23505")));
    assert!(!is_commit_abort_sqlstate(Some("57P01")));
    assert!(!is_commit_abort_sqlstate(Some("57014")));
    assert!(!is_commit_abort_sqlstate(None));
}

#[test]
fn serving_session_bounds_are_set_and_fail_closed_without_retry() {
    let bound = |name: &str| {
        SERVING_SESSION_BOUNDS
            .iter()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| *value)
    };
    assert_eq!(bound("statement_timeout"), Some("15s"));
    assert_eq!(bound("lock_timeout"), Some("2s"));
    assert_eq!(bound("idle_in_transaction_session_timeout"), Some("10s"));
    assert_eq!(POOL_ACQUIRE_TIMEOUT, Duration::from_secs(5));
    // query_canceled (statement/idle timeout) and lock_not_available end the operation.
    assert!(!is_retryable_sqlstate(Some("57014")));
    assert!(!is_retryable_sqlstate(Some("55P03")));
    assert!(!is_retryable_sqlstate(Some("25P03")));
}

#[test]
fn journal_bounds_exclude_impossible_pages() {
    assert_eq!(journal_bounds(0, 10), Some((0, 10)));
    assert_eq!(journal_bounds(3, 1), Some((3, 1)));
    // A zero limit can never match a row.
    assert_eq!(journal_bounds(0, 0), None);
    // No stored sequence can exceed i64::MAX, so this excludes everything rather than
    // overflowing into a negative bound that would match every row.
    assert_eq!(journal_bounds(u64::MAX, 10), None);
    let past_max = u64::try_from(i64::MAX).unwrap() + 1;
    assert_eq!(journal_bounds(past_max, 10), None);
}

#[test]
fn journal_bounds_clamps_limit_to_max_page() {
    let max = i64::try_from(MAX_JOURNAL_PAGE).unwrap();
    assert_eq!(journal_bounds(0, MAX_JOURNAL_PAGE), Some((0, max)));
    assert_eq!(journal_bounds(0, MAX_JOURNAL_PAGE + 1), Some((0, max)));
    assert_eq!(journal_bounds(0, usize::MAX), Some((0, max)));
}

#[test]
fn digest_gate_accepts_matching_content_and_rejects_tampering() {
    let value = roster();
    let digest = content_sha256(&value).unwrap();
    assert!(verify_content_digest(&value, &digest, "roster").is_ok());

    let mut tampered = value.clone();
    tampered.entries.insert(
        SubjectId::new("bob").unwrap(),
        ControllerId::new("dave").unwrap(),
    );
    let error = verify_content_digest(&tampered, &digest, "roster").unwrap_err();
    assert!(matches!(error, StoreError::Backend { .. }));
}

#[test]
fn json_round_trip_preserves_the_engine_value() {
    let value = roster();
    let encoded = to_json(&value).unwrap();
    let decoded: FirstPartyControlRoster = from_json(encoded, "roster").unwrap();
    assert_eq!(decoded, value);
}

#[test]
fn undeserializable_row_is_a_backend_failure_not_a_panic() {
    let error =
        from_json::<FirstPartyControlRoster>(Value::String("not a roster".to_owned()), "roster")
            .unwrap_err();
    assert!(matches!(error, StoreError::Backend { .. }));
}

#[test]
fn remediation_persist_06_validator_shape_table() {
    ratahq_store::conformance::check_continuity_signature_shape_cases().unwrap();
}
