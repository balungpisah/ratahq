//! The shared conformance suites, driven against the in-memory reference.

#![allow(clippy::unwrap_used)]

use super::InMemoryStore;
use crate::conformance;

use std::collections::BTreeSet;

#[tokio::test]
async fn rosters_replace_and_journal() {
    conformance::check_rosters_replace_and_journal(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn immutable_records_are_idempotent_and_conflict_refused() {
    conformance::check_immutable_records_are_idempotent_and_conflict_refused(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn artifacts_require_their_stored_manifest_and_nul_content_refuses() {
    conformance::check_artifact_admission(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn invalid_records_are_refused_before_storage() {
    conformance::check_invalid_records_are_refused_before_storage(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn absent_records_read_as_none() {
    conformance::check_absent_records_read_as_none(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn journal_pages_by_sequence() {
    conformance::check_journal_pages_by_sequence(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn remediation_math_01_memory_adapter_put_artifact_matrix() {
    conformance::check_artifact_binding_store_conformance(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn service_snapshots_replace_whole_and_journal() {
    conformance::check_service_snapshots_replace_whole_and_journal(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn empty_service_snapshots_refuse_and_operators_are_isolated() {
    conformance::check_empty_service_snapshots_are_refused(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn service_snapshot_revisions_start_at_one_and_advance() {
    conformance::check_service_snapshot_revisions_start_at_one_and_advance(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn identical_bytes_written_twice_still_advance_the_revision() {
    conformance::check_identical_bytes_still_advance_the_revision(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_stale_expected_revision_refuses_and_changes_nothing() {
    conformance::check_stale_expectation_refuses_and_writes_nothing(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn a_fresh_writer_may_not_clobber_an_existing_row_and_a_stale_one_may_not_invent_it() {
    conformance::check_existence_expectations_refuse(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn production_consumer_records_are_fenced_exact_and_replay_safe() {
    conformance::check_atomic_records_are_fenced_exact_and_replay_safe(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn record_keys_are_bound_to_one_scope() {
    conformance::check_record_key_is_bound_to_one_scope(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn atomic_operations_are_operator_partitioned_and_pruned_locally() {
    conformance::check_operations_are_operator_partitioned_and_pruned(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn operation_purge_is_capped_oldest_first_and_releases_ids_eagerly() {
    conformance::check_operation_purge_is_capped_oldest_first_and_releases_ids_eagerly(
        &InMemoryStore::new(),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn expired_operation_key_neither_replays_nor_conflicts() {
    conformance::check_expired_operation_key_neither_replays_nor_conflicts(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn replay_does_not_release_an_unrelated_expired_operation_id() {
    conformance::check_replay_does_not_release_an_unrelated_expired_operation_id(
        &InMemoryStore::new(),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn replay_precedes_history_and_archive_preflight() {
    conformance::check_replay_precedes_history_and_archive_preflight(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn operation_history_backfill_pages_in_stable_order() {
    conformance::check_operation_history_backfill_pages_in_stable_order(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn contribution_scope_claims_obey_shared_store_contract() {
    conformance::check_contribution_scope_claims_conformance(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn contribution_projection_obeys_shared_store_contract() {
    conformance::check_contribution_projection_store_conformance(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn contribution_projection_pages_are_bounded_by_stored_bytes() {
    conformance::check_contribution_projection_byte_budget_conformance(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn history_rows_are_workload_scoped() {
    conformance::check_history_rows_are_workload_scoped(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn business_history_scopes_tenant_rows_and_uses_last_returned_cursor() {
    conformance::check_business_history_tenant_reads_use_the_last_returned_cursor(
        &InMemoryStore::new(),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn business_history_selective_filter_scans_a_bounded_window_per_page() {
    conformance::check_business_history_selective_filters_scan_bounded_windows(
        &InMemoryStore::new(),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn business_history_list_and_detail_apply_retention_cutoff() {
    conformance::check_business_history_reads_apply_retention_cutoff(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn business_history_append_preserves_explicit_coverage_revision() {
    conformance::check_business_history_append_preserves_explicit_coverage_revision(
        &InMemoryStore::new(),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn business_history_duplicate_preflight_does_not_partially_append() {
    conformance::check_history_batch_conflict_appends_nothing(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn atomic_history_preflight_keeps_snapshot_operation_and_rows_unchanged() {
    conformance::check_atomic_history_conflict_keeps_snapshot_operation_and_rows(
        &InMemoryStore::new(),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn registration_redecision_outcomes() {
    conformance::check_registration_redecision_outcomes(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn commit_purges_only_its_own_operators_expired_archives() {
    conformance::check_commit_purges_only_its_own_operators_expired_archives(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn status_challenge_insert_purges_expired_challenges() {
    conformance::check_status_challenge_insert_purges_expired_challenges(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn subject_sessions_persist_revoke_and_purge() {
    conformance::check_subject_sessions_persist_revoke_and_purge(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn subject_session_purge_is_capped_oldest_first() {
    conformance::check_subject_session_purge_is_capped_oldest_first(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn subject_session_bounds_are_refused() {
    conformance::check_subject_session_bounds_are_refused(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn evidence_records_are_immutable_and_deliveries_are_idempotent() {
    conformance::check_evidence_records_are_immutable_and_deliveries_are_idempotent(
        &InMemoryStore::new(),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn evidence_gates_refuse_invalid_input_before_storage() {
    conformance::check_evidence_gates_refuse_invalid_input_before_storage(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn transitions_require_their_stored_target_and_are_immutable() {
    conformance::check_transitions_require_their_stored_target_and_are_immutable(
        &InMemoryStore::new(),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn erasure_requires_its_stored_transition_and_tombstones_without_reconstruction() {
    conformance::check_erasure_requires_its_stored_transition_and_tombstones(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn remediation_persist_06_memory_adapter_shape_cas_and_conflict() {
    conformance::check_continuity_signature_store_conformance(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn oversized_stored_heads_are_refused_by_kind() {
    let store = InMemoryStore::new();
    conformance::check_oversized_stored_heads_are_refused_by_kind(&store, |operator, bytes| {
        let result = store
            .overwrite_service_snapshot_bytes_for_test(&operator, bytes)
            .map_err(|error| error.to_string());
        async move { result }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn authority_entity_writes_are_exact_or_refuse_whole() {
    conformance::check_authority_entity_writes_are_exact_or_refuse_whole(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn authority_conflict_writes_no_rows_tokens_or_operation() {
    conformance::check_authority_conflict_writes_no_rows_tokens_or_operation(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn authority_replay_writes_no_entity_rows() {
    conformance::check_authority_replay_writes_no_entity_rows(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn authority_pages_are_ordered_bounded_and_report_one_revision() {
    conformance::check_authority_pages_are_ordered_bounded_and_report_one_revision(
        &InMemoryStore::new(),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn authority_tokens_insert_delete_and_page() {
    conformance::check_authority_tokens_insert_delete_and_page(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn authority_rows_are_operator_partitioned() {
    conformance::check_authority_rows_are_operator_partitioned(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn authority_commit_bounds_are_refused() {
    conformance::check_authority_commit_bounds_are_refused(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn authority_snapshot_reads_one_revision_and_stops_early() {
    conformance::check_authority_snapshot_reads_one_revision_and_stops_early(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn authority_start_probe_reports_empty_and_pre_genesis_history() {
    let store = InMemoryStore::new();
    conformance::check_authority_start_probe_reports_empty_and_pre_genesis_history(
        &store,
        |operator, events| {
            let result = store
                .append_business_history_for_test(&operator, &events)
                .map_err(|error| error.to_string());
            async move { result }
        },
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn authority_start_probe_reports_receipts_and_highest_history_revision() {
    conformance::check_authority_start_probe_reports_receipts_and_highest_history_revision(
        &InMemoryStore::new(),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn authority_start_probe_is_operator_partitioned() {
    conformance::check_authority_start_probe_is_operator_partitioned(&InMemoryStore::new())
        .await
        .unwrap();
}

#[tokio::test]
async fn authority_start_probe_reports_the_highest_retained_receipt_revision() {
    conformance::check_authority_start_probe_reports_the_highest_retained_receipt_revision(
        &InMemoryStore::new(),
    )
    .await
    .unwrap();
}

/// The memory store's receipt-revision index holds exactly the retained receipts: pruning and
/// re-binding remove their entries, so no stale revision can survive into the probe.
#[tokio::test]
async fn operation_revision_index_matches_the_retained_receipts() {
    let store = InMemoryStore::new();
    conformance::check_authority_start_probe_reports_the_highest_retained_receipt_revision(&store)
        .await
        .unwrap();
    store
        .with_state(|state| {
            let indexed: BTreeSet<_> = state.operation_revisions.iter().cloned().collect();
            let stored: BTreeSet<_> = state
                .operations
                .iter()
                .map(|((owner, key), stored)| (owner.clone(), stored.service_revision, key.clone()))
                .collect();
            assert_eq!(indexed, stored);
            assert_eq!(indexed.len(), 2, "one retained receipt per operator");
        })
        .unwrap();
}

#[tokio::test]
async fn authority_revision_ceiling_is_refused() {
    let store = InMemoryStore::new();
    conformance::check_authority_revision_ceiling_is_refused(&store, |operator, revision| {
        let result = store
            .set_service_snapshot_revision_for_test(&operator, revision)
            .map_err(|error| error.to_string());
        async move { result }
    })
    .await
    .unwrap();
}
