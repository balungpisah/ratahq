
## DELETED (name absent at tip) (32)

### engine/ratahq-store-postgres/src/tests.rs
- `digest_gate_accepts_matching_content_and_rejects_tampering`

### engine/ratahq-store-postgres/tests/postgres_semantics.rs
- `rosters_replace_and_journal`
- `operation_history_backfill_pages_by_stable_cursor_against_postgres`
- `immutable_records_are_idempotent_and_conflict_refused`
- `artifacts_are_keyed_by_their_own_digest_and_conflict`
- `invalid_records_are_refused_before_storage`
- `remediation_math_01_postgres_adapter_put_artifact_matrix`
- `journal_pages_by_sequence`
- `journal_head_reports_the_last_sequence_without_gap_verification`
- `absent_records_read_as_none`

### engine/ratahq-store/src/conformance.rs
- `check_artifact_binding_store_conformance`

### engine/ratahq-store/src/conformance/engine.rs
- `check_rosters_replace_and_journal`
- `check_immutable_records_are_idempotent_and_conflict_refused`
- `check_artifact_admission`
- `check_invalid_records_are_refused_before_storage`
- `check_absent_records_read_as_none`
- `check_journal_pages_by_sequence`
- `check_journal_probes_before_hole`
- `check_journal_probes_after_hole`

### engine/ratahq-store/src/conformance/operations.rs
- `check_operation_history_backfill_pages_in_stable_order`

### engine/ratahq-store/src/lib.rs
- `a_retired_service_snapshot_replaced_journal_row_still_decodes`
- `unsupported_contribution_store_refuses_all_reads`

### engine/ratahq-store/src/memory/artifact.rs
- `journal_clamps_limit_to_max_page`

### engine/ratahq-store/src/memory/conformance_tests.rs
- `rosters_replace_and_journal`
- `immutable_records_are_idempotent_and_conflict_refused`
- `artifacts_require_their_stored_manifest_and_nul_content_refuses`
- `invalid_records_are_refused_before_storage`
- `absent_records_read_as_none`
- `journal_pages_by_sequence`
- `remediation_math_01_memory_adapter_put_artifact_matrix`
- `operation_history_backfill_pages_in_stable_order`
- `journal_head_reports_the_last_sequence_without_gap_verification`

## BODY CHANGED (same file, same name) (120)

### engine/ratahq-api/src/consumer.rs
- `reachable_service_error_groups_have_exact_registered_mappings`

### engine/ratahq-service/src/evidence_persistence.rs
- `manifest_coordinates_ignore_store_global_and_foreign_commits`
- `reopen_ignores_foreign_tenant_and_store_global_journal_growth`
- `same_second_transitions_replay_in_journal_order_not_identifier_order`
- `rebuild_refuses_a_journal_with_an_excised_middle_row`
- `tenant_partitions_rebuild_independently_under_one_journal`
- `derivation_cut_cache_refuses_failed_refresh_and_journal_gaps`

### engine/ratahq-service/src/persistence/registration_status.rs
- `authority_issues_challenge_consumes_valid_proof_and_refuses_when_poisoned`

### engine/ratahq-service/tests/authority_dual_write.rs
- `load_refuses_business_history_above_the_head_revision`
- `business_history_at_the_head_revision_starts`
- `a_pre_genesis_store_with_a_history_row_refuses`

### engine/ratahq-service/tests/consumer_restart_replay.rs
- `a_consumer_write_proven_not_committed_is_retryable_without_poisoning`

### engine/ratahq-service/tests/consumer_service_journey.rs
- `registration_management_is_scoped_before_decisions_and_receipt_replay`

### engine/ratahq-service/tests/evidence_lifecycle_concurrency.rs
- `concurrent_store_handles_commit_one_lifecycle_transition_and_no_loser_effects`

### engine/ratahq-store-postgres/tests/postgres_semantics.rs
- `runtime_readiness_requires_primary_writable_and_least_privilege_dml`
- `runtime_readiness_refuses_column_grants_role_membership_and_database_create`
- `identity_adjudication_history_kinds_persist_and_filter_like_memory`
- `business_history_identifier_search_is_literal_across_adapters_and_pages`
- `business_history_selective_filters_page_through_bounded_scan_windows`
- `business_history_reads_apply_retention_cutoff_against_postgres`
- `history_batch_conflict_rolls_back_events_and_cursor_reservation`
- `history_cursor_exhaustion_refuses_without_partial_append`
- `concurrent_history_appends_recover_legacy_fence_without_reusing_positions`
- `service_snapshot_is_the_only_revision_authority`
- `fresh_projection_path_matches_reference_without_general_update`
- `fresh_projection_guard_detects_counts_members_and_journal_drift`
- `fresh_projection_failure_rolls_back_counts_members_receipt_and_journal`
- `partition_numbers_are_unique_exhausted_and_restored`
- `contribution_projection_matches_reference_contract`
- `contribution_scope_claims_match_reference_contract`
- `contribution_projection_pages_are_bounded_by_stored_bytes`
- `contribution_records_are_atomic_fenced_replay_safe_and_digest_checked`
- `operation_id_lookup_is_exact_partitioned_pruned_and_unique`
- `operation_purge_is_capped_oldest_first_and_releases_ids_eagerly`
- `service_snapshots_replace_whole_and_journal`
- `empty_service_snapshots_are_refused_before_storage`
- `service_snapshot_revisions_start_at_one_and_advance`
- `identical_service_snapshot_bytes_still_advance_the_revision`
- `a_stale_expectation_refuses_and_writes_nothing`
- `expectations_that_disagree_about_the_row_existing_refuse`
- `concurrent_service_snapshot_writers_leave_exactly_one_winner`
- `expired_operation_key_neither_replays_nor_conflicts`
- `replay_does_not_release_an_unrelated_expired_operation_id`
- `concurrent_appends_keep_the_sequence_gapless`
- `evidence_records_are_immutable_and_deliveries_are_idempotent_against_postgres`
- `evidence_gates_refuse_invalid_input_before_storage_against_postgres`
- `transitions_require_their_stored_target_and_are_immutable_against_postgres`
- `remediation_persist_03_transition_cas_is_atomic_against_postgres`
- `erasure_requires_its_stored_transition_and_tombstones_against_postgres`
- `continuity_rosters_replace_whole_and_journal_against_postgres`
- `tenant_journal_streams_partition_fence_and_refuse_holes_against_postgres`
- `terminated_writer_sessions_never_acknowledge_an_uncommitted_snapshot`
- `writes_and_readback_proceed_while_every_serving_connection_is_held_by_reads`
- `oversized_stored_heads_are_refused_by_kind`
- `migration_0004_backfills_and_partitions_populated_legacy_evidence`
- `subject_sessions_persist_revoke_and_purge_like_memory`
- `record_keys_are_bound_to_one_scope`
- `replay_precedes_history_and_archive_preflight`
- `history_rows_are_workload_scoped`
- `business_history_scopes_tenant_rows_and_uses_last_returned_cursor`
- `business_history_append_preserves_explicit_coverage_revision`
- `atomic_history_preflight_keeps_snapshot_operation_and_rows_unchanged`
- `registration_redecision_outcomes`
- `commit_purges_only_its_own_operators_expired_archives`
- `status_challenge_insert_purges_expired_challenges`
- `subject_session_bounds_are_refused`
- `subject_session_purge_is_capped_oldest_first`
- `authority_entity_writes_are_exact_or_refuse_whole`
- `authority_conflict_writes_no_rows_tokens_or_operation`
- `authority_replay_writes_no_entity_rows`
- `authority_pages_are_ordered_bounded_and_report_one_revision`
- `authority_tokens_insert_delete_and_page`
- `authority_rows_are_operator_partitioned`
- `authority_commit_bounds_are_refused`
- `authority_snapshot_reads_one_revision_and_stops_early`
- `authority_start_probe_reports_empty_and_pre_genesis_history`
- `authority_start_probe_reports_receipts_and_highest_history_revision`
- `authority_start_probe_is_operator_partitioned`
- `authority_start_probe_reports_the_highest_retained_receipt_revision`

### engine/ratahq-store-postgres/tests/remediation_persist_06.rs
- `remediation_persist_06_postgres_adapter_shape_cas_and_conflict`

### engine/ratahq-store/src/conformance.rs
- `check_continuity_signature_store_conformance`

### engine/ratahq-store/src/conformance/authority.rs
- `check_authority_entity_writes_are_exact_or_refuse_whole`
- `check_authority_conflict_writes_no_rows_tokens_or_operation`
- `check_authority_replay_writes_no_entity_rows`
- `check_authority_pages_are_ordered_bounded_and_report_one_revision`
- `check_authority_tokens_insert_delete_and_page`
- `check_authority_rows_are_operator_partitioned`
- `check_authority_commit_bounds_are_refused`
- `check_authority_snapshot_reads_one_revision_and_stops_early`
- `check_authority_start_probe_reports_empty_and_pre_genesis_history`
- `check_authority_start_probe_reports_receipts_and_highest_history_revision`
- `check_authority_start_probe_is_operator_partitioned`
- `check_authority_start_probe_reports_the_highest_retained_receipt_revision`
- `check_oversized_stored_heads_are_refused_by_kind`

### engine/ratahq-store/src/conformance/evidence.rs
- `check_evidence_records_are_immutable_and_deliveries_are_idempotent`
- `check_evidence_gates_refuse_invalid_input_before_storage`
- `check_transitions_require_their_stored_target_and_are_immutable`
- `check_erasure_requires_its_stored_transition_and_tombstones`

### engine/ratahq-store/src/conformance/history.rs
- `check_history_rows_are_workload_scoped`
- `check_business_history_tenant_reads_use_the_last_returned_cursor`
- `check_business_history_selective_filters_scan_bounded_windows`
- `check_business_history_reads_apply_retention_cutoff`
- `check_business_history_append_preserves_explicit_coverage_revision`
- `check_history_batch_conflict_appends_nothing`

### engine/ratahq-store/src/conformance/operations.rs
- `check_atomic_records_are_fenced_exact_and_replay_safe`
- `check_record_key_is_bound_to_one_scope`
- `check_operations_are_operator_partitioned_and_pruned`
- `check_replay_does_not_release_an_unrelated_expired_operation_id`
- `check_replay_precedes_history_and_archive_preflight`

### engine/ratahq-store/src/conformance/service_state.rs
- `check_service_snapshots_replace_whole_and_journal`
- `check_empty_service_snapshots_are_refused`
- `check_service_snapshot_revisions_start_at_one_and_advance`
- `check_identical_bytes_still_advance_the_revision`
- `check_stale_expectation_refuses_and_writes_nothing`
- `check_existence_expectations_refuse`

### engine/ratahq-store/src/lib.rs
- `remediation_persist_07_accepted_put_round_trips_and_over_budget_predicate_refuses`

### engine/ratahq-store/src/memory/conformance_tests.rs
- `remediation_persist_06_memory_adapter_shape_cas_and_conflict`
- `authority_start_probe_reports_empty_and_pre_genesis_history`

### engine/ratahq-store/src/memory/evidence.rs
- `remediation_persist_03_transition_cas_is_atomic_and_duplicate_first`
- `continuity_rosters_replace_whole_and_journal`

## MOVED to another file (0)

## ADDED (name absent at base) (13)

### engine/ratahq-service/src/persistence.rs
- `the_service_refuses_to_stage_past_the_revision_ceiling`
- `a_pre_0011_receipt_refuses_under_the_highest_admissible_head`

### engine/ratahq-service/tests/authority_dual_write.rs
- `a_receipt_that_appears_after_the_first_probe_refuses_the_start`
- `history_that_appears_after_the_first_probe_refuses_the_start`
- `a_commit_between_the_last_page_and_the_deciding_probe_restarts_the_load`
- `a_receipt_that_appears_after_the_first_probe_refuses_a_headless_start`
- `a_head_that_appears_before_the_deciding_probe_is_loaded_not_refused`
- `a_head_that_moves_before_every_deciding_probe_refuses_store_moved`

### engine/ratahq-store-postgres/tests/postgres_semantics.rs
- `authority_revision_ceiling_is_refused`

### engine/ratahq-store/src/authority.rs
- `no_commit_assigns_the_reserved_receipt_revision`

### engine/ratahq-store/src/conformance/authority.rs
- `check_authority_revision_ceiling_is_refused`

### engine/ratahq-store/src/memory/conformance_tests.rs
- `authority_revision_ceiling_is_refused`

### engine/ratahq-store/src/memory/evidence.rs
- `tenant_journal_clamps_limit_to_max_page`
