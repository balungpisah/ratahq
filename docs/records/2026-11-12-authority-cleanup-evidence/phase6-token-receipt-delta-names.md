
## DELETED (name absent at tip) (4)

### engine/ratahq-service/src/client_auth.rs
- `retention_policy_refuses_unbounded_token_cardinality`

### engine/ratahq-service/src/client_auth_rows_tests.rs
- `the_global_guard_still_bounds_every_client_together`
- `the_retired_global_replay_cap_refuses_no_client_under_its_own_bound`

### engine/ratahq-service/tests/authority_dual_write.rs
- `load_refuses_more_token_rows_than_its_read_bound`

## BODY CHANGED (same file, same name) (9)

### engine/ratahq-service/src/client_auth.rs
- `token_capacity_prunes_expiry_before_refusing_new_issuance`

### engine/ratahq-service/src/client_auth_rows_tests.rs
- `the_loader_refuses_rows_no_live_state_could_produce`

### engine/ratahq-service/tests/authority_dual_write.rs
- `a_page_from_another_revision_is_retried_then_refused`

### engine/ratahq-store-postgres/tests/postgres_semantics.rs
- `fresh_projection_failure_rolls_back_counts_members_receipt_and_journal`
- `concurrent_service_snapshot_writers_leave_exactly_one_winner`

### engine/ratahq-store/src/conformance/authority.rs
- `check_authority_start_probe_reports_empty_and_pre_genesis_history`
- `check_authority_start_probe_reports_receipts_and_highest_history_revision`
- `check_authority_start_probe_is_operator_partitioned`

### engine/ratahq-store/src/conformance/operations.rs
- `check_replay_does_not_release_an_unrelated_expired_operation_id`

## MOVED to another file (0)

## ADDED (name absent at base) (18)

### engine/ratahq-service/src/authority_rows_start_tests.rs
- `more_than_ten_thousand_tokens_within_their_per_client_bounds_start`
- `one_token_past_a_client_bound_refuses_start_without_reading_the_rest`
- `a_token_naming_an_unregistered_client_refuses_start`
- `a_verified_policy_row_naming_a_retired_field_refuses_start_by_the_loader`

### engine/ratahq-service/src/client_auth.rs
- `retention_policy_bounds_tokens_per_client_only`
- `a_policy_naming_a_retired_field_does_not_decode`

### engine/ratahq-service/src/client_auth_rows_tests.rs
- `issuance_refuses_only_at_the_per_client_bound_never_at_a_global_count`
- `the_loader_refuses_a_stored_policy_naming_a_retired_field`

### engine/ratahq-service/tests/authority_dual_write.rs
- `load_refuses_a_stuffed_token_table_at_its_first_forged_row`
- `a_head_that_moves_between_the_entity_and_token_reads_restarts_then_refuses`
- `load_refuses_an_operation_receipt_above_the_head_revision`
- `an_operation_receipt_at_or_below_the_head_revision_starts`

### engine/ratahq-store-postgres/tests/postgres_semantics.rs
- `authority_start_probe_reports_the_highest_retained_receipt_revision`
- `operation_receipts_store_their_commit_revision_and_the_probe_reads_the_highest`
- `migration_0011_stamps_old_receipts_above_every_head_and_keeps_no_default`

### engine/ratahq-store/src/conformance/authority.rs
- `check_authority_start_probe_reports_the_highest_retained_receipt_revision`

### engine/ratahq-store/src/memory/conformance_tests.rs
- `authority_start_probe_reports_the_highest_retained_receipt_revision`
- `operation_revision_index_matches_the_retained_receipts`
