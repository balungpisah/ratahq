
## DELETED (name absent at tip) (59)

### engine/ratahq-identity/src/register_restore.rs
- `sealed_restore_round_trips_a_signed_register_snapshot`
- `sealed_restore_refuses_a_structurally_coherent_snapshot_with_a_bad_signature`
- `sealed_restore_refuses_a_structurally_coherent_snapshot_with_a_missing_signature`
- `sealed_restore_refuses_a_valid_signature_from_the_wrong_key`
- `a_legacy_compromise_restores_with_its_recorder_conflicted`
- `a_legacy_compromise_recorder_is_not_the_subject_that_contested_its_recovery`
- `a_legacy_departure_restores_its_fence_and_the_departure_sign_in_works`
- `restoring_a_current_snapshot_reseals_to_the_same_bytes`
- `legacy_seal_bytes_are_those_of_the_ordered_collections`

### engine/ratahq-identity/src/snapshot.rs
- `the_signing_message_and_signature_bytes_are_pinned`
- `verification_key_hex_is_64_lowercase_hex_characters`
- `custody_secret_determines_the_verification_key`
- `configured_key_roundtrips_from_the_signer`
- `configured_key_refuses_malformed_hex`
- `configured_key_is_lowercase_hex_only`
- `signature_verifies_for_the_signed_bytes_only`
- `tampered_or_malformed_signatures_are_refused`
- `wrong_custody_key_does_not_verify`
- `debug_omits_key_material`

### engine/ratahq-service/src/client_auth.rs
- `re_retiring_a_remembered_key_at_the_bound_is_a_no_op_and_a_new_key_fails_closed`
- `retention_policy_refuses_unbounded_token_cardinality`

### engine/ratahq-service/src/client_auth_rows_tests.rs
- `legacy_client_authority_bytes_differ_only_by_the_deleted_fields_and_the_version`
- `a_version_12_client_authority_is_refused_by_its_version`
- `the_global_guard_still_bounds_every_client_together`

### engine/ratahq-service/src/custody.rs
- `every_published_key_differs_from_every_other`

### engine/ratahq-service/src/owner_grants.rs
- `capacity_is_a_byte_partition_refusal_and_never_evicts`
- `tenant_byte_capacity_saturation_spares_other_tenants`
- `partition_byte_capacity_refuses_before_the_global_bound`
- `restore_refuses_over_quota_grant_partitions`
- `owner_grant_component_bytes_match_serialization`

### engine/ratahq-service/src/owner_grants_rows_tests.rs
- `legacy_owner_grant_bytes_are_unchanged`

### engine/ratahq-service/src/service.rs
- `v9_sealed_state_requires_a_fresh_ledger`
- `oversized_stored_component_is_not_retryable_workload_capacity`
- `owner_grants_component_over_cap_refuses_below_ordinary_limit`

### engine/ratahq-service/tests/authority_dual_write.rs
- `load_refuses_more_token_rows_than_its_read_bound`

### engine/ratahq-service/tests/remediation_persist_07.rs
- `remediation_persist_07_real_to_bytes_matches_store_nested_encoding_model`
- `remediation_persist_07_parameterized_component_growth_stays_within_budget_or_is_detectable`
- `sweep_snapshot_encoding_refuses_unsafe_runtime_growth`
- `sweep_snapshot_decode_refuses_oversized_input_before_parsing`

### engine/ratahq-store/src/capacity.rs
- `remediation_persist_07_base64_string_length_matches_serde`
- `remediation_persist_07_parameterized_small_limit_publication_fence`
- `complete_composite_base64_length_is_exact_for_every_component`
- `base64_budget_inverse_admits_exactly_the_largest_payload`
- `remediation_persist_07_declared_partial_estimate_exceeds_publication_budget`
- `remediation_persist_07_small_partial_estimate_can_be_within_budgets`
- `remediation_persist_07_store_gates_accept_small_snapshots_and_share_budget_predicate`
- `remediation_persist_07_envelope_reserve_covers_measured_empty_composite`

### engine/ratahq-tenancy/src/credential.rs
- `one_application_may_not_hold_more_epochs_than_the_declared_bound`
- `the_ledger_may_not_hold_more_applications_than_the_declared_bound`

### engine/ratahq-tenancy/src/lifecycle.rs
- `a_history_refuses_to_grow_past_its_bound`

### engine/ratahq-tenancy/src/registry/tests.rs
- `a_tombstoned_identifier_counts_against_the_lifetime_application_capacity`
- `a_tampered_sealed_registry_refuses`
- `a_sealed_registry_signed_by_a_different_key_refuses`
- `a_sealed_registry_with_no_signature_refuses_before_verification`
- `probe_a_snapshot_signed_by_a_foreign_key_never_becomes_a_registry`

### engine/ratahq-tenancy/src/snapshot.rs
- `the_signing_message_and_signature_bytes_are_pinned`
- `a_signed_registry_snapshot_verifies`
- `a_mutated_registry_snapshot_refuses`
- `the_snapshot_signing_domain_differs_from_the_other_snapshot_domains`

## BODY CHANGED (same file, same name) (145)

### engine/ratahq-identity/src/person.rs
- `person_records_round_trip_through_serde_with_unknown_fields_refused`

### engine/ratahq-identity/src/register.rs
- `the_register_round_trips_through_serde_and_refuses_unknown_fields`
- `capability_and_authority_tokens_are_not_deserialize_forgeable`
- `registering_a_provider_adapter_journals_its_declaration`
- `remediation_idten_02_closed_departure_has_no_live_binding_reservations`
- `remediation_idten_02_same_key_rejoins_after_departure_and_restart`
- `remediation_idten_03_every_successful_boundary_command_seals_and_restores`
- `remediation_sec_risk_02_register_debug_and_sealed_snapshot_omit_the_key`
- `the_retained_journal_keeps_exactly_the_newest_events_in_order`

### engine/ratahq-identity/src/register_enrolment.rs
- `workload_enrolment_is_active_with_historical_unverified_declaration`
- `operator_rejoin_retains_the_declaration_of_its_predecessor`
- `merge_preserves_omitted_and_unlinked_declaration_provenance_after_restore`
- `repro_a_continuing_person_later_join_inherits_declaration_after_split`
- `repro_b_account_resolves_to_continuing_person_after_origin_departs`
- `repaired_ambiguous_successor_stops_propagating_when_it_terminates`

### engine/ratahq-identity/src/register_invitations.rs
- `invitations_survive_sealed_restore_and_a_dangling_one_is_refused`

### engine/ratahq-identity/src/register_recovery.rs
- `the_compromise_recorder_stays_conflicted_after_the_journal_drops_its_event`

### engine/ratahq-identity/src/register_restore.rs
- `remediation_idten_05_restore_refuses_membership_tenant_mismatch`
- `a_restored_register_answers_every_indexed_lookup_like_the_live_one`
- `restore_refuses_a_journal_no_sequence_of_commands_leaves`
- `restore_refuses_split_records_that_disagree_with_the_merges`
- `restore_refuses_a_fence_cause_on_a_binding_the_fence_did_not_revoke`
- `a_legacy_compromise_whose_event_was_trimmed_refuses_recovery_until_recorded_again`

### engine/ratahq-identity/src/register_routes.rs
- `provider_routes_survive_sealed_restore_and_a_foreign_tenant_route_is_refused`

### engine/ratahq-identity/src/register_rows.rs
- `rows_then_loader_equals_restore`

### engine/ratahq-identity/src/register_subject.rs
- `a_departure_sign_in_still_works_after_the_journal_drops_the_fence_event`

### engine/ratahq-service/src/authority_rows_tests.rs
- `an_unverified_head_count_cannot_expand_the_startup_read_budget`

### engine/ratahq-service/src/client_auth.rs
- `token_capacity_prunes_expiry_before_refusing_new_issuance`

### engine/ratahq-service/src/client_auth_rows_tests.rs
- `the_loader_refuses_rows_no_live_state_could_produce`

### engine/ratahq-service/src/custody.rs
- `distinct_secrets_establish_custody`
- `a_secret_reused_across_two_domains_refuses`
- `every_all_zero_secret_refuses_by_name`
- `debug_output_carries_no_secret_material`

### engine/ratahq-service/src/evidence_persistence.rs
- `manifest_coordinates_ignore_store_global_and_foreign_commits`
- `reopen_ignores_foreign_tenant_and_store_global_journal_growth`

### engine/ratahq-service/src/owner_grants.rs
- `grant_ids_are_scoped_per_application_and_replays_are_idempotent`
- `restore_accepts_only_current_grant_keys_at_the_current_version`

### engine/ratahq-service/src/state_binding.rs
- `every_signing_domain_in_the_workspace_is_distinct`

### engine/ratahq-service/tests/authority_dual_write.rs
- `a_legacy_composite_only_writer_cannot_resume_a_dual_write_database`
- `a_page_from_another_revision_is_retried_then_refused`
- `a_format_10_snapshot_refuses_start_and_names_reinitialisation`

### engine/ratahq-service/tests/consumer_service_journey.rs
- `retained_grants_stay_inside_their_partition_through_seal_and_restart`

### engine/ratahq-service/tests/registry_persistence.rs
- `durable_state_that_does_not_verify_refuses_at_start_rather_than_starting_empty`

### engine/ratahq-service/tests/remediation_persist_07.rs
- `remediation_persist_07_publication_budget_boundary_is_exact`

### engine/ratahq-store-postgres/tests/postgres_semantics.rs
- `runtime_readiness_requires_primary_writable_and_least_privilege_dml`
- `registration_archive_pending_row_transitions_to_decision`
- `identity_adjudication_history_kinds_persist_and_filter_like_memory`
- `business_history_identifier_search_is_literal_across_adapters_and_pages`
- `atomic_history_retention_sees_new_rows_in_every_projection_path`
- `service_snapshot_row_lock_wait_is_bounded_and_fails_closed`
- `serving_sessions_apply_bounds_and_statement_timeout_fails_closed_without_retry`
- `service_snapshot_is_the_only_revision_authority`
- `fresh_projection_path_matches_reference_without_general_update`
- `fresh_projection_guard_detects_counts_members_and_journal_drift`
- `fresh_projection_failure_rolls_back_counts_members_receipt_and_journal`
- `temporal_projection_matches_memory_for_arbitrary_ranges_and_sparse_pages`
- `temporal_projection_batches_cancel_deltas_and_remove_old_partitions`
- `membership_index_skips_stable_eligibility_and_reads_sequence_from_current`
- `projection_apply_resolves_partitions_by_primary_key_without_relation_predicate_lock`
- `partition_numbers_are_unique_exhausted_and_restored`
- `concurrent_partition_numbers_stay_unique`
- `grant_overlap_is_independent_of_eligibility_and_preserves_wide_identities`
- `projection_revision_counts_and_payload_share_one_snapshot_under_writes`
- `contribution_records_are_atomic_fenced_replay_safe_and_digest_checked`
- `contribution_indexed_reads_select_scope_versions_and_refuse_corruption`
- `contribution_projection_fetches_and_checks_only_bounded_payloads`
- `contribution_projection_count_and_page_share_snapshot_during_lifecycle_commit`
- `atomic_service_operation_is_concurrent_partitioned_and_restart_durable`
- `concurrent_service_snapshot_writers_leave_exactly_one_winner`
- `tenant_journal_streams_partition_fence_and_refuse_holes_against_postgres`
- `terminated_writer_sessions_never_acknowledge_an_uncommitted_snapshot`
- `cancelled_writer_queries_retain_capacity_until_return_validation_finishes`
- `writes_and_readback_proceed_while_every_serving_connection_is_held_by_reads`
- `a_write_that_cannot_begin_is_reported_not_committed`
- `oversized_historical_service_snapshot_is_refused_before_transfer`

### engine/ratahq-store/src/conformance.rs
- `check_contribution_projection_store_conformance`
- `check_contribution_scope_claims_conformance`
- `check_contribution_projection_byte_budget_conformance`

### engine/ratahq-store/src/conformance/authority.rs
- `check_authority_commit_bounds_are_refused`
- `check_authority_start_probe_reports_empty_and_pre_genesis_history`
- `check_authority_start_probe_reports_receipts_and_highest_history_revision`
- `check_authority_start_probe_is_operator_partitioned`

### engine/ratahq-store/src/conformance/auxiliary.rs
- `check_registration_archive_filing_transitions_to_decision`
- `check_registration_redecision_outcomes`
- `check_commit_purges_only_its_own_operators_expired_archives`

### engine/ratahq-store/src/conformance/history.rs
- `check_history_rows_are_workload_scoped`
- `check_business_history_selective_filters_scan_bounded_windows`
- `check_business_history_reads_apply_retention_cutoff`
- `check_atomic_history_conflict_keeps_snapshot_operation_and_rows`

### engine/ratahq-store/src/conformance/operations.rs
- `check_atomic_records_are_fenced_exact_and_replay_safe`
- `check_contribution_reads_select_scope_versions`
- `check_record_key_is_bound_to_one_scope`
- `check_operations_are_operator_partitioned_and_pruned`
- `check_operation_purge_is_capped_oldest_first_and_releases_ids_eagerly`
- `check_expired_operation_key_neither_replays_nor_conflicts`
- `check_replay_does_not_release_an_unrelated_expired_operation_id`
- `check_replay_precedes_history_and_archive_preflight`
- `check_operation_history_backfill_pages_in_stable_order`

### engine/ratahq-store/src/conformance/service_state.rs
- `check_service_snapshots_replace_whole_and_journal`
- `check_empty_service_snapshots_are_refused`
- `check_service_snapshot_revisions_start_at_one_and_advance`
- `check_identical_bytes_still_advance_the_revision`
- `check_stale_expectation_refuses_and_writes_nothing`
- `check_existence_expectations_refuse`

### engine/ratahq-store/src/lib.rs
- `remediation_persist_07_accepted_put_round_trips_and_over_budget_predicate_refuses`

### engine/ratahq-store/src/memory/contribution.rs
- `contribution_reads_select_scope_versions_and_refuse_corruption`

### engine/ratahq-store/src/memory/service.rs
- `atomic_late_failure_rolls_back_expired_operation_release`
- `probe_a_stale_writer_changes_neither_bytes_nor_revision`

### engine/ratahq-tenancy/src/registry/tests.rs
- `sealing_refuses_while_a_singleton_tenant_still_awaits_its_application`
- `sealing_succeeds_once_the_singleton_tenants_application_is_registered`
- `the_attempt_digest_bytes_are_pinned`
- `tombstones_survive_restore_and_a_restored_registry_still_refuses_to_reassign_them`
- `a_sealed_registry_round_trips_its_records_and_owning_tenants`
- `a_restored_registry_still_authenticates_the_credential_it_was_sealed_with`
- `a_correctly_signed_snapshot_whose_application_names_an_absent_tenant_refuses`
- `a_correctly_signed_snapshot_with_a_forged_former_tenant_refuses`
- `a_correctly_signed_snapshot_with_a_serving_application_and_no_active_credential_refuses`
- `a_correctly_signed_snapshot_whose_map_key_disagrees_with_its_record_refuses`
- `a_correctly_signed_snapshot_listing_one_application_as_both_live_and_tombstoned_refuses`
- `a_correctly_signed_snapshot_whose_singleton_tenant_owns_two_applications_refuses`
- `a_correctly_signed_snapshot_claiming_a_singleton_tenant_held_two_applications_refuses`
- `a_snapshot_without_the_singleton_lifetime_field_refuses`
- `tombstoning_a_singleton_tenants_application_leaves_a_restorable_snapshot`
- `every_reachable_lifecycle_state_seals_into_a_restorable_snapshot`
- `probe_a_snapshot_with_a_disagreeing_map_key_never_becomes_a_registry`
- `probe_a_snapshot_with_a_forged_former_tenant_never_becomes_a_registry`
- `probe_a_snapshot_with_a_serving_app_and_no_active_credential_never_becomes_a_registry`
- `probe_singleton_tenants_get_exactly_one_application_over_their_lifetime`
- `remediation_idten_05_restore_refuses_unfulfilled_singleton`
- `remediation_idten_05_restore_refuses_self_or_same_tenant_successor`
- `remediation_idten_05_ordinary_terminal_round_trip`
- `remediation_idten_05_restore_refuses_active_epoch_under_suspension`
- `remediation_idten_05_restore_refuses_reactivation_without_distinct_minted_epoch`
- `remediation_idten_05_restore_refuses_unnamed_new_epoch_minted_signal`
- `remediation_idten_05_reactivation_round_trip`
- `remediation_idten_05_valid_different_tenant_successor_round_trip`

### engine/ratahq-tenancy/src/registry/tests/rows.rs
- `the_generated_registry_seals_to_the_bytes_captured_before_copy_on_write`
- `the_row_loader_has_no_hidden_bound`

### engine/ratahq-tenancy/src/registry_rows.rs
- `capture_reports_exact_base_presence_and_preserves_the_wrapper`

### engine/ratahq-tenancy/tests/genesis_transition.rs
- `genesis_requirement_distinguishes_fresh_and_completed_state`
- `genesis_publication_revision_is_immutable_and_restorable`
- `genesis_refusals_are_atomic_and_exhaustive`
- `genesis_disposition_survives_and_revalidates_restore`
- `genesis_restore_matrix_handles_fresh_completed_and_evolved_states`
- `remediation_idten_05_genesis_round_trip`

## MOVED to another file (4)

### engine/ratahq-tenancy/src/snapshot.rs
- `a_signature_from_the_wrong_key_refuses` -> engine/ratahq-service/src/state_binding.rs (body changed)
- `a_malformed_signature_refuses_before_verification` -> engine/ratahq-service/src/state_binding.rs (body changed)
- `a_malformed_verification_key_refuses_at_configuration` -> engine/ratahq-service/src/state_binding.rs (body changed)
- `the_signer_debug_output_redacts_the_key` -> engine/ratahq-service/src/state_binding.rs (body changed)

## ADDED (name absent at base) (34)

### engine/ratahq-api/src/runtime_config.rs
- `a_custody_bundle_naming_a_retired_snapshot_secret_is_refused_by_name`

### engine/ratahq-identity/src/register_invitations.rs
- `two_invitations_for_one_membership_are_refused_on_load`

### engine/ratahq-service/src/authority_rows_start_tests.rs
- `more_than_ten_thousand_tokens_within_their_per_client_bounds_start`
- `one_token_past_a_client_bound_refuses_start_without_reading_the_rest`
- `a_token_naming_an_unregistered_client_refuses_start`
- `a_verified_policy_row_naming_a_retired_field_refuses_start_by_the_loader`

### engine/ratahq-service/src/authority_rows_tests.rs
- `probe_a_head_re_signed_at_another_revision_never_loads`

### engine/ratahq-service/src/client_auth.rs
- `re_retiring_a_remembered_key_is_a_no_op_and_the_set_has_no_ceiling`
- `retention_policy_bounds_tokens_per_client_only`
- `a_policy_naming_a_retired_field_does_not_decode`

### engine/ratahq-service/src/client_auth_rows_tests.rs
- `issuance_refuses_only_at_the_per_client_bound_never_at_a_global_count`
- `the_loader_refuses_a_stored_policy_naming_a_retired_field`

### engine/ratahq-service/src/custody.rs
- `every_derived_authority_integrity_key_differs_from_every_other`

### engine/ratahq-service/src/owner_grants.rs
- `owner_grant_state_restores_equal_after_every_lifecycle_step`

### engine/ratahq-service/tests/authority_dual_write.rs
- `load_refuses_a_stuffed_token_table_at_its_first_forged_row`
- `a_head_that_moves_between_the_entity_and_token_reads_restarts_then_refuses`
- `load_refuses_an_operation_receipt_above_the_head_revision`
- `an_operation_receipt_at_or_below_the_head_revision_starts`
- `a_real_size_format_10_composite_refuses_start_by_format`

### engine/ratahq-store-postgres/tests/postgres_semantics.rs
- `oversized_stored_heads_are_refused_by_kind`
- `a_real_size_format_10_composite_is_refused_as_legacy_without_transfer`
- `an_oversized_authority_head_is_refused_by_the_store_bound_and_the_database`
- `authority_start_probe_reports_the_highest_retained_receipt_revision`
- `operation_receipts_store_their_commit_revision_and_the_probe_reads_the_highest`
- `migration_0011_stamps_old_receipts_above_every_head_and_keeps_no_default`

### engine/ratahq-store/src/authority.rs
- `the_authority_head_has_its_own_size_bound`

### engine/ratahq-store/src/conformance/authority.rs
- `check_authority_start_probe_reports_the_highest_retained_receipt_revision`
- `check_oversized_stored_heads_are_refused_by_kind`

### engine/ratahq-store/src/lib.rs
- `a_retired_service_snapshot_replaced_journal_row_still_decodes`

### engine/ratahq-store/src/memory/conformance_tests.rs
- `oversized_stored_heads_are_refused_by_kind`
- `authority_start_probe_reports_the_highest_retained_receipt_revision`
- `operation_revision_index_matches_the_retained_receipts`

### engine/ratahq-tenancy/src/registry/tests.rs
- `a_commit_refuses_a_pre_genesis_registry_that_holds_anything`
- `a_commit_refuses_a_reactivation_naming_no_distinct_minted_epoch`
