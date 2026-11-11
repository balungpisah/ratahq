# R8 phase 6: deleted and rewritten tests (owner condition: list each by name)

Owner authorisation: DamarPanuluh answered "1" on 2026-11-11 (Friday note `phase-6-owner-test-deletion`):
tests that only test the deleted legacy composite code may be deleted or rewritten, each listed with
its replacement. Source: builder reports per slice, branch r8-6 (base ea788e4). Verify against
`git diff ea788e4..<tip>` before recording.

## DELETED

### engine/ratahq-store
- service.rs `legacy_composite_writes_refuse_by_default` (added and deleted inside this phase) — no replacement: methods deleted.
- capacity.rs `remediation_persist_07_declared_partial_estimate_exceeds_publication_budget`,
  `remediation_persist_07_small_partial_estimate_can_be_within_budgets`,
  `remediation_persist_07_base64_string_length_matches_serde`,
  `remediation_persist_07_parameterized_small_limit_publication_fence`,
  `complete_composite_base64_length_is_exact_for_every_component`,
  `base64_budget_inverse_admits_exactly_the_largest_payload`,
  `remediation_persist_07_store_gates_accept_small_snapshots_and_share_budget_predicate`,
  `remediation_persist_07_envelope_reserve_covers_measured_empty_composite`
  — no replacement: composite capacity model deleted. Head bound tested by
  `the_authority_head_has_its_own_size_bound` (authority.rs) and
  `remediation_persist_07_publication_budget_boundary_is_exact` (service tests, rewritten).

### engine/ratahq-service
- src/service.rs `v9_sealed_state_requires_a_fresh_ledger` → `a_format_10_snapshot_refuses_start_and_names_reinitialisation` (tests/authority_dual_write.rs).
- src/service.rs `oversized_stored_component_is_not_retryable_workload_capacity` — no replacement: codec deleted.
- src/service.rs `owner_grants_component_over_cap_refuses_below_ordinary_limit` → `one_membership_cannot_exceed_its_grant_bound_and_others_are_unaffected` (src/owner_grants_rows_tests.rs).
- tests/remediation_persist_07.rs `remediation_persist_07_real_to_bytes_matches_store_nested_encoding_model`,
  `remediation_persist_07_parameterized_component_growth_stays_within_budget_or_is_detectable`,
  `sweep_snapshot_encoding_refuses_unsafe_runtime_growth`,
  `sweep_snapshot_decode_refuses_oversized_input_before_parsing` — no replacement: codec deleted (start-up refuses format 10 at the head).
- src/client_auth_rows_tests.rs `legacy_client_authority_bytes_differ_only_by_the_deleted_fields_and_the_version` → `rows_then_loader_equals_restore`.
- src/client_auth_rows_tests.rs `a_version_12_client_authority_is_refused_by_its_version` → `restore_refuses_every_non_current_version` (client_auth.rs).
- src/owner_grants.rs `capacity_is_a_byte_partition_refusal_and_never_evicts`, `tenant_byte_capacity_saturation_spares_other_tenants`,
  `partition_byte_capacity_refuses_before_the_global_bound`, `restore_refuses_over_quota_grant_partitions`
  → `one_membership_cannot_exceed_its_grant_bound_and_others_are_unaffected`.
- src/owner_grants_rows_tests.rs `legacy_owner_grant_bytes_are_unchanged` → `owner_grant_rows_then_loader_equals_restore`.

### engine/ratahq-identity
- src/snapshot.rs (10): `the_signing_message_and_signature_bytes_are_pinned`, `verification_key_hex_is_64_lowercase_hex_characters`,
  `custody_secret_determines_the_verification_key`, `configured_key_roundtrips_from_the_signer`, `configured_key_refuses_malformed_hex`,
  `configured_key_is_lowercase_hex_only`, `signature_verifies_for_the_signed_bytes_only`, `tampered_or_malformed_signatures_are_refused`,
  `wrong_custody_key_does_not_verify`, `debug_omits_key_material` — no replacement: signer/verifier deleted; integrity is the service head + row MACs.
- src/register_restore.rs `sealed_restore_round_trips_a_signed_register_snapshot`, `restoring_a_current_snapshot_reseals_to_the_same_bytes` → `rows_then_loader_equals_restore` (register_rows.rs).
- src/register_restore.rs `sealed_restore_refuses_a_structurally_coherent_snapshot_with_a_bad_signature`, `..._with_a_missing_signature`,
  `sealed_restore_refuses_a_valid_signature_from_the_wrong_key` — no replacement: signature layer deleted (service head integrity).
- src/register_restore.rs `a_legacy_compromise_restores_with_its_recorder_conflicted`,
  `a_legacy_compromise_recorder_is_not_the_subject_that_contested_its_recovery`,
  `a_legacy_departure_restores_its_fence_and_the_departure_sign_in_works` — no replacement: legacy backfills deleted.
- src/register_restore.rs `legacy_seal_bytes_are_those_of_the_ordered_collections` — no replacement: sealed bytes deleted.
- `#[test]` count identity/src: 192 → 174 (floor 40).

### engine/ratahq-tenancy
- src/snapshot.rs (8): `the_signing_message_and_signature_bytes_are_pinned`, `a_signed_registry_snapshot_verifies`, `a_mutated_registry_snapshot_refuses`,
  `a_signature_from_the_wrong_key_refuses`, `a_malformed_signature_refuses_before_verification`, `a_malformed_verification_key_refuses_at_configuration`,
  `the_snapshot_signing_domain_differs_from_the_other_snapshot_domains`, `the_signer_debug_output_redacts_the_key` — no replacement: signing deleted.
- src/registry/tests.rs `a_tampered_sealed_registry_refuses`, `a_sealed_registry_signed_by_a_different_key_refuses`,
  `a_sealed_registry_with_no_signature_refuses_before_verification`, `probe_a_snapshot_signed_by_a_foreign_key_never_becomes_a_registry`
  — no replacement in tenancy: signing deleted; falsifier guarantee retargeted to `authority-head-signature`
  (probe `a_tampered_head_is_refused_before_authority_rows_can_be_installed`).
- src/registry/tests.rs `a_tombstoned_identifier_counts_against_the_lifetime_application_capacity`;
  src/credential.rs `one_application_may_not_hold_more_epochs_than_the_declared_bound`, `the_ledger_may_not_hold_more_applications_than_the_declared_bound`;
  src/lifecycle.rs `a_history_refuses_to_grow_past_its_bound` → `the_row_loader_has_no_hidden_bound` (ceilings removed by design section 8).
- tenancy tests: 180 → 166.

## REWRITTEN (name kept unless stated)

### engine/ratahq-store
- conformance/service_state.rs `check_service_snapshots_replace_whole_and_journal`, `check_service_snapshot_revisions_start_at_one_and_advance`,
  `check_identical_bytes_still_advance_the_revision`, `check_stale_expectation_refuses_and_writes_nothing`, `check_existence_expectations_refuse`:
  onto commit_authority; journal-row assertions became "seeded journal unchanged" (design decision 6).
- memory/service.rs `probe_a_stale_writer_changes_neither_bytes_nor_revision`: onto commit_authority; assertions kept.
- lib.rs `remediation_persist_07_accepted_put_round_trips_and_over_budget_predicate_refuses`: 8 MiB budget → MAX_AUTHORITY_HEAD_BYTES ± 1.
- Other conformance suites (operations, auxiliary, history, authority, conformance.rs) and memory tests: write path only; assertions unchanged.

### engine/ratahq-store-postgres tests/postgres_semantics.rs
- `concurrent_service_snapshot_writers_leave_exactly_one_winner`: journal length round+1 → journal equals seeded journal; added winner-bytes check.
- `terminated_writer_sessions_never_acknowledge_an_uncommitted_snapshot`: `journal_head == head + 1` → `== head`.
- `serving_sessions_apply_bounds_and_statement_timeout_fails_closed_without_retry`: triggers moved from journal to service_snapshots; assertions kept.
- `temporal_projection_batches_cancel_deltas_and_remove_old_partitions`: failure injected by trigger on contribution_projection_current; `is_err()` tightened to NotCommitted + P0001; added head-unchanged check.
- `fresh_projection_guard_detects_counts_members_and_journal_drift`: journal leg seeded with put_roster.
- `tenant_journal_streams_partition_fence_and_refuse_holes_against_postgres`: global row from a roster replace; added head-advance assertion.
- `oversized_historical_service_snapshot_is_refused_before_transfer`: setup size → MAX_AUTHORITY_HEAD_BYTES + 1; assertion kept, then strengthened (reason names bound and stored length).
- All other tests: write path only (AuthorityWrites test trait).

### engine/ratahq-service
- src/custody.rs `distinct_secrets_establish_custody`: per-key checks on the two deleted public keys removed (keys no longer exist); checks remaining key shape + integrity keys.
- src/custody.rs `every_published_key_differs_from_every_other` → RENAMED `every_derived_authority_integrity_key_differs_from_every_other` (compares keys production derives).
- src/custody.rs `a_secret_reused_across_two_domains_refuses`, `every_all_zero_secret_refuses_by_name`: inputs changed to existing secrets; `debug_output_carries_no_secret_material`: stronger.
- src/client_auth.rs `re_retiring_a_remembered_key_at_the_bound_is_a_no_op_and_a_new_key_fails_closed` → RENAMED `re_retiring_a_remembered_key_is_a_no_op_and_the_set_has_no_ceiling`.
- src/owner_grants.rs `owner_grant_component_bytes_match_serialization` → RENAMED `owner_grant_state_restores_equal_after_every_lifecycle_step`;
  `restore_accepts_only_current_grant_keys_at_the_current_version`: helper call only.
- src/state_binding.rs `every_signing_domain_in_the_workspace_is_distinct`: retired domains as literal bytes.
- tests/remediation_persist_07.rs `remediation_persist_07_publication_budget_boundary_is_exact`: check_authority_head at bound / empty / +1.
- tests/consumer_service_journey.rs `retained_grants_stay_inside_their_partition_through_seal_and_restart`: one assertion → MAX_AUTHORITY_HEAD_BYTES.
- Doubles and head forgers (ProbeStore, FaultStore, SharedStore, GatedStore, fixtures, `format_10_composite` literal JSON, evidence_persistence seeds via put_roster): assertions unchanged.

### engine/ratahq-identity
- `remediation_idten_05_restore_refuses_membership_tenant_mismatch`, `a_legacy_compromise_whose_event_was_trimmed_refuses_recovery_until_recorded_again`,
  `the_register_round_trips_through_serde_and_refuses_unknown_fields`, `remediation_sec_risk_02_register_debug_and_sealed_snapshot_omit_the_key`,
  `invitations_survive_sealed_restore_and_a_dangling_one_is_refused`, `provider_routes_survive_sealed_restore_and_a_foreign_tenant_route_is_refused`,
  `rows_then_loader_equals_restore`: sealed round trip → rows + loader; tampered rows refused by loader.
- About 30 others: harness only (`rows_roundtrip`, `restore_forged`).

### engine/ratahq-tenancy
- `sealing_refuses_while_a_singleton_tenant_still_awaits_its_application`, `sealing_succeeds_once_the_singleton_tenants_application_is_registered`,
  `probe_singleton_tenants_get_exactly_one_application_over_their_lifetime`, `remediation_idten_05_restore_refuses_unfulfilled_singleton`,
  `a_snapshot_without_the_singleton_lifetime_field_refuses`: commit-capture refusal (`check_committable`) or loader refusal.
- Round trips (`tombstones_survive_restore_...`, `a_sealed_registry_round_trips_its_records_and_owning_tenants`,
  `a_restored_registry_still_authenticates_the_credential_it_was_sealed_with`, `tombstoning_a_singleton_tenants_application_leaves_a_restorable_snapshot`,
  `every_reachable_lifecycle_state_seals_into_a_restorable_snapshot`, `remediation_idten_05_{ordinary_terminal,reactivation,valid_different_tenant_successor}_round_trip`): reload through rows; byte equality → registry equality.
- Forgeries (`a_correctly_signed_snapshot_*` (7), `probe_a_snapshot_with_*` (3), `remediation_idten_05_restore_refuses_{...}` (4)): test document harness calls the same `ApplicationRegistry::validated` the loader uses.
- registry/tests/rows.rs (4), registry_rows.rs `capture_reports_exact_base_presence_and_preserves_the_wrapper` (setup), tests/genesis_transition.rs (6; unsigned-forgery leg dropped: signing deleted).

## NEW TESTS (selection)
`the_authority_head_has_its_own_size_bound`, `an_oversized_authority_head_is_refused_by_the_store_bound_and_the_database`,
`a_retired_service_snapshot_replaced_journal_row_still_decodes`, `a_custody_bundle_naming_a_retired_snapshot_secret_is_refused_by_name`,
`the_retired_global_replay_cap_refuses_no_client_under_its_own_bound`, `two_invitations_for_one_membership_are_refused_on_load`,
`a_commit_refuses_a_pre_genesis_registry_that_holds_anything`, `a_commit_refuses_a_reactivation_naming_no_distinct_minted_epoch`,
`oversized_stored_heads_are_refused_by_kind` (both backends), `a_real_size_format_10_composite_is_refused_as_legacy_without_transfer`,
`a_real_size_format_10_composite_refuses_start_by_format`, `probe_a_head_re_signed_at_another_revision_never_loads`.

## Deleted scripts
`scripts/production-consumer/snapshot-capacity-preflight.sql`, `scripts/production-consumer/test_snapshot_capacity_preflight.py` and its CI line
(.github/workflows/verification.yml): subject (composite byte budgets) deleted; head bound guarded by store check + migration 0010.

## Open points after phase 6 (SUPERSEDED: global token cap removed in r8-6-tok; D13/D14 done in r8-6b. Current list: last section)
- Global token cap stays (`max_tokens`, `MAX_RETAINED_TOKENS`, start-up `token_read_bound`; bootstrap 128 tokens/client): needs a two-step token
  read and a store read of head + entities without tokens. Separate slice.
- Policy fields `max_tokens`, `max_assertion_replays` stay on the wire (`max_assertion_replays` limits nothing now).
- `check_committable` scans the whole registry on each registry-touching commit (privileged commands only).
- Legacy whole-object decoders for CredentialLedger / LifecycleHistory remain. D13/D14 beyond the five defaults deferred.
- Operator: remove `identity_snapshot`, `registry_snapshot` from custody.json, repin digest, re-initialise pre-cutover stores
  (deploy/development/README.md ~624-683). Deploys need the owner's word.
- First PostgreSQL gate on S1 failed 3 times under host load 235-786 (logs /tmp/r8-6-pg-gate-run{1,2,3}.log), passed on run 4; later runs passed first time.

## Additions after Codex closure review of eb4cd34 (2026-11-11)
- RETAINED LIMITATION (F4, narrower than the literal text): `OperationRecord` carries no revision. With a head present, start-up
  checks only the highest business-history revision; receipts count only in the headless refusal. If an attacker with database
  write access rolls back head + rows AND removes the newer history rows while keeping a later receipt, an older valid head can
  start and replay that receipt. Do not claim full receipt freshness protection. (Step C lead decision 3; Codex workers 1 and 2.)
- Lead-deferred scope, NOT done in phase 6: journal table + EngineArtifactStore (still used by rosters and tenant evidence streams);
  D13/D14 beyond the five marked defaults (moved to Step G, untangling pass 2).
- Exact per-test lists: /tmp/r8-6-testdiff/reasons-identity-tenancy.md and /tmp/r8-6-testdiff/reasons-service-store.md
  (mechanical base list /tmp/r8-6-testdiff/out.md; known script errors: `the_loader_refuses_rows_no_live_state_could_produce`
  is unchanged; the 4 "MOVED" tenancy snapshot.rs names are deletions; Python `test_snapshot_capacity_preflight.py` main is deleted).
- Test strengthening owed before the final SHA: postgres_semantics.rs:4577-4581 (bind final head to the Ok writer);
  `check_replay_does_not_release_an_unrelated_expired_operation_id` (add a head/revision no-write witness);
  `fresh_projection_failure_rolls_back_counts_members_receipt_and_journal` (seed the journal so the equality is not empty == empty).

## Update after the token + receipt slices (branch r8-6-tok)
- F4 receipt gap: FIXED in the literal sense (receipts carry the store-stamped commit revision, migration 0011; start-up refuses
  `operation-revision`). RESIDUAL GAP, OPEN (independent review M1): receipts and their stamps are NOT authenticated. An attacker
  who can write the `operations` table can lower a stamp or forge a receipt (also while the service runs). The check has the same
  strength as `history-revision`. Hardening not built: a MAC per receipt under a key derived from `authority_integrity`.
- Global token cap: REMOVED (two-step paged start-up read). Open: `max_live_tokens_per_client` has no upper sanity limit
  (operator-set, authenticated); the paged load restarts on any concurrent commit (3 attempts, then `store-moved`).
- Tests deleted in the token slice (guards the plan orders removed) and replacements:
  `load_refuses_more_token_rows_than_its_read_bound` -> `load_refuses_a_stuffed_token_table_at_its_first_forged_row` + `more_than_ten_thousand_tokens_within_their_per_client_bounds_start` + `one_token_past_a_client_bound_refuses_start_without_reading_the_rest`;
  `the_global_guard_still_bounds_every_client_together` -> `issuance_refuses_only_at_the_per_client_bound_never_at_a_global_count`;
  `the_retired_global_replay_cap_refuses_no_client_under_its_own_bound` (added earlier in phase 6) -> same + `a_policy_naming_a_retired_field_does_not_decode` + `the_loader_refuses_a_stored_policy_naming_a_retired_field`;
  `retention_policy_refuses_unbounded_token_cardinality` -> `retention_policy_bounds_tokens_per_client_only`.
- Any store created before migration 0011 refuses start (receipt stamp default = i64::MAX) until re-initialised.

## FINAL candidate: r8-6 = 853e17a (merge of r8-6-tok c6e954a into eb4cd34; tree identical to c6e954a)
Exact names, full range ea788e4..853e17a: /tmp/r8-6-testdiff/out-final.md. Counts from that file: DELETED 59, BODY CHANGED 145,
MOVED 4, ADDED 34. The 4 "MOVED" tenancy snapshot.rs names are deletions too, so 63 names are gone in total.
Per-test reasons for ea788e4..eb4cd34: reasons-identity-tenancy.md, reasons-service-store.md (same directory).
Delta eb4cd34..853e17a, exact names: /tmp/r8-6-testdiff/out-delta.md. Reasons for the delta:
- DELETED (4): listed above with replacements (guards the plan orders removed).
- BODY CHANGED: `token_capacity_prunes_expiry_before_refusing_new_issuance` (setup: per-client bound 1 instead of max_tokens 1;
  assertions unchanged); `a_page_from_another_revision_is_retried_then_refused` (counts load attempts instead of snapshot reads;
  expected values 2 and 3 unchanged); `concurrent_service_snapshot_writers_leave_exactly_one_winner` (STRONGER: head bound to the
  Ok writer's payload); `fresh_projection_failure_rolls_back_counts_members_receipt_and_journal` (STRONGER: journal seeded, equality
  no longer empty == empty); `check_replay_does_not_release_an_unrelated_expired_operation_id` (STRONGER: head and probe equal before
  and after); `check_authority_start_probe_reports_empty_and_pre_genesis_history`,
  `check_authority_start_probe_reports_receipts_and_highest_history_revision`, `check_authority_start_probe_is_operator_partitioned`
  (STRONGER: helper now asserts the exact receipt revision, not a bool);
  `the_loader_refuses_rows_no_live_state_could_produce` (NOT changed: script false positive, brace inside a string literal).
- ADDED (18): see out-delta.md.
- Falsifier: 21 guarantees (was 19): new `history-revision` and `operation-revision` entries.
Proof at c6e954a (builder; logs /tmp/r8-6-f4-final-*.log, /tmp/r8-6-tok-*.log): fmt 0; clippy workspace -D warnings 0; service
all-features 623 passed; verify.sh VERIFY_OK; falsify 21; check-runbook OK; postgres-gate: run 1 FAILED under host load ~290
(pool timeout in runtime_readiness_requires_primary_writable_and_least_privilege_dml; log /tmp/r8-6-f4-pggate-fail-load290.log),
retry at load 36-67 passed, 206 tests (/tmp/r8-6-f4-pggate-retry.log). process-journey passed at a4c3a83 (not re-run at c6e954a).
NOT run at the final SHA: workspace-gate.sh, identity_lifecycle.sh, verification_layered.sh, process-journey.sh.
Red proof for the receipt check: /tmp/r8-6-f4-red-c6e954afa6a65c91baba54fc42736a1033ca0e03.log.
Independent reviews (Opus, read-only): token slice eb4cd34..bfbb5e9 ACCEPT (4 minors, fixed in 946aeef/8a4d70f/897c0c6);
receipt slice bfbb5e9..a4c3a83 code sound, claim corrected in c6e954a. Commits 946aeef..c6e954a (docs/tests/falsifier) have no
independent review.
(SUPERSEDED) The "phase 6b" scope named here is DONE on branch r8-6b (owner hard-clean-cut authorization). See the next section.

## FINAL: r8-6b = 63c84b4 (based on 853e17a; contains it)
Exact names, range 853e17a..63c84b4: /tmp/r8-6-testdiff/out-6b-63c.md. Counts: DELETED 32 (22 `#[test]` + 10 conformance `check_*`),
BODY CHANGED 120, MOVED 0, ADDED 13. Per-test reasons for every name: /tmp/r8-6-testdiff/reasons-6b.md (FLAGS section first).
(5d894fe had 118 changed; 63c84b4 adds `remediation_persist_06_memory_adapter_shape_cas_and_conflict` and
`remediation_persist_06_postgres_adapter_shape_cas_and_conflict`: they now pass a whole-journal witness, STRONGER.)
Only WEAKER test: `concurrent_history_appends_recover_legacy_fence_without_reusing_positions` (FLAG 1; race unreachable by contract;
Codex accepted). FLAGS 2-4 RESOLVED in 63c84b4 (whole-journal and full-receipt witnesses; Codex root review: no findings).
Retired names appended (not rewritten) to readiness-evidence/verification-layered-test-evidence/requirement-test-map.md section 22.
Gates at 63c84b4: /tmp/r8-6b-w-status.log, logs /tmp/r8-6b-w-*.log (PG first run killed by SIGTERM at a session restart, kept as
/tmp/r8-6b-w-postgres-gate-killed.log; normal mode 94 passed before the kill; rerun exit 0).
Open points after r8-6b:
- MAJOR, OPEN: receipts and their revision stamps are not authenticated (database writer can forge or lower them).
- Journal re-key (global `"sequence"` column) deferred; the `journal` table stays as the tenant evidence stream.
- Incompatible state (precise): start refuses iff (a) any `operations` row has service_revision = i64::MAX (rows that existed when
  0011 ran), or (b) the head is the format-10 composite. Such a store must be re-initialised. Migration 0012 does not refuse: it
  irreversibly drops artifacts/manifests/snapshots/rosters and deletes tenant-less journal rows. It fails only if a journal row has a
  tenant_id but a NULL tenant_sequence (not verified that this cannot happen). Deploys need the owner's word.
- `rehearse-restore.sh` not run. Test gap (non-blocking, Codex rated MINOR): no test for a head move between two token pages
  (movement between the entity read and the first token page is covered at authority_dual_write.rs:674).
- Kept on purpose: `list_contribution_records`, the refuse-old-store branches, tenancy serde forms, wire field `evidence_journal_head`.
