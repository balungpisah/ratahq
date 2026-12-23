#!/usr/bin/env python3
"""Contextual Passport gate: evidence persistence, reliability derivation and room projection.

    --boundary   static agreement of the least-privilege database boundary across the privilege
                 manifest, the deployment SQL template, the process gate and the readiness test.
    --workspace  the locked whole-workspace suite against a disposable PostgreSQL, once. It is the
                 only place CI runs that suite. Every test named below must have run in it, so
                 none can be deleted, filtered or skipped without this gate failing.

Both fail closed: no test, a skipped database path or an ignored test never counts as a pass.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

from _gate_common import repo_root, run_gate_command
from generate_postgres_capabilities import (
    check_template,
    load_manifest,
    manifest_function_signatures,
    manifest_table_privileges,
)

REPO = repo_root()
ENGINE = REPO / "engine"
WORKSPACE_GATE = REPO / "scripts" / "production-consumer" / "workspace-gate.sh"

REQUIRED_LIBRARY_TESTS = (
    "evidence_persistence::tests::admitted_evidence_persists_and_rebuilds_byte_equivalently",
    "evidence_persistence::tests::ingestion_time_is_ledger_stamped_and_distinct_from_occurred_at",
    "evidence_persistence::tests::signature_authentication_fails_closed",
    "evidence_persistence::tests::key_registry_establishment_fails_closed",
    "evidence_persistence::tests::propagated_or_inferred_provenance_is_refused_and_nothing_is_stored",
    "evidence_persistence::tests::authority_bounds_and_independence_grounding_are_enforced",
    "evidence_persistence::tests::protected_references_are_bounded_and_digest_verified",
    "evidence_persistence::tests::inspection_visibility_matrix_fails_closed",
    "evidence_persistence::tests::durable_duplicate_delivery_is_idempotent_and_conflicts_refuse",
    "evidence_persistence::tests::erasure_tombstones_preserve_identity_and_refuse_resurrection",
    "evidence_persistence::tests::rebuild_completes_a_pending_erasure",
    "evidence_persistence::tests::rollback_and_stale_snapshots_are_refused",
    "evidence_persistence::tests::rebuild_refuses_corrupt_history",
    "evidence_persistence::tests::continuity_roster_is_forward_only_signed_and_nondisclosing",
    "evidence_persistence::tests::continuity_registry_establishment_fails_closed",
    "evidence_persistence::tests::same_second_transitions_replay_in_journal_order_not_identifier_order",
    "evidence_persistence::tests::rebuild_refuses_a_deleted_erasure_transition_as_resurrection",
    "evidence_persistence::tests::rebuild_refuses_tampered_record_bytes_even_with_a_recomputed_witness",
    "evidence_persistence::tests::rebuild_refuses_a_stored_propagated_provenance_row",
    "evidence_persistence::tests::rebuild_refuses_an_empty_registry_when_records_exist",
    "evidence_persistence::tests::stored_roster_signature_is_re_verified_on_open",
    "evidence_persistence::tests::tombstone_failure_after_view_swap_leaves_a_pending_erasure_rebuild_completes",
    "evidence_persistence::tests::inspection_is_authorized_against_the_stored_declaration_not_a_synthesized_one",
    "evidence_persistence::tests::content_digest_must_bind_content_before_the_duplicate_short_circuit",
    "evidence_persistence::tests::stale_roster_revision_publish_is_refused_by_the_store_fence",
    "evidence_persistence::tests::rebuild_refuses_a_journal_with_an_excised_middle_row",
    "evidence_persistence::tests::unsigned_or_forged_manifests_are_refused_before_coordinate_comparison",
    "evidence_persistence::tests::a_manifest_sealed_for_another_tenant_is_foreign",
    "evidence_persistence::tests::authority_conflicts_and_dependencies_are_bounded",
    "evidence_persistence::tests::continuity_roster_entries_are_bounded",
    "evidence_contracts::tests::a_refused_transition_leaves_deliveries_unchanged",
    "memory::tests::evidence_reads_fail_closed_on_corrupted_bytes_get_and_list",
    "memory::tests::corrupted_tombstone_bytes_are_refused_on_read",
    "memory::tests::a_stale_expected_revision_refuses_and_changes_nothing",
    "reliability_derivation::tests::outward_rounding_is_monotone_conservative",
    "reliability_derivation::tests::beta_quantiles_enclose_independent_closed_form_references",
    "reliability_derivation::tests::exact_ledger_cut_derives_and_replays_byte_identically",
    "reliability_derivation::tests::invariant_1_terminal_before_cutoff_refuses",
    "reliability_derivation::tests::invariant_2_current_event_self_weighting_refuses",
    "reliability_derivation::tests::invariant_3_passport_created_validation_refuses",
    "reliability_derivation::tests::invariant_4_propagated_values_refuse_reentry_as_truth",
    "reliability_derivation::tests::invariant_5_majority_self_resolution_refuses",
    "reliability_derivation::tests::invariant_6_observation_and_confounding_remain_explicit",
    "reliability_derivation::tests::invariant_7_copied_observation_has_one_dependency",
    "reliability_derivation::tests::invariant_8_common_control_cannot_multiply_budget",
    "reliability_derivation::tests::invariant_9_favorable_and_adverse_never_cancel",
    "reliability_derivation::tests::invariant_10_missing_evidence_is_abstention_not_adverse",
    "reliability_derivation::tests::invariant_11_unapproved_context_transfer_refuses",
    "reliability_derivation::tests::invariant_12_nonreproducing_snapshot_refuses",
    "reliability_derivation::tests::matched_sybil_scenario_has_no_budget_multiplication",
    "reliability_derivation::tests::matched_copied_evidence_scenario_has_no_budget_multiplication",
    "reliability_derivation::tests::matched_reciprocal_ring_scenario_has_no_budget_multiplication",
    "reliability_derivation::tests::matched_popularity_feedback_scenario_has_no_budget_multiplication",
    "reliability_derivation::tests::every_governed_parameter_bound_refuses",
    "reliability_derivation::tests::post_outcome_trial_declaration_without_durable_precommit_refuses",
    "reliability_derivation::tests::caller_named_source_continuity_must_match_authenticated_assessment",
    "reliability_derivation::tests::unrelated_established_roster_entries_do_not_block_source_derivation",
    "reliability_derivation::tests::unknown_control_is_typed_abstention_not_accusation",
    "reliability_derivation::tests::abstention_collects_every_applicable_reason",
    "room_moderation_projection::tests::newcomer_without_history_receives_nonzero_equal_control_baseline",
    "room_moderation_projection::tests::shared_control_handles_split_one_positive_baseline_without_group_disclosure",
    "room_moderation_projection::tests::prior_reliability_bonus_is_exact_and_capped_by_policy",
    "room_moderation_projection::tests::current_epoch_or_post_freeze_snapshot_refuses",
    "room_moderation_projection::tests::consumer_policy_cannot_change_passport_parameters_or_bounds",
    "room_moderation_projection::tests::projection_replay_is_byte_identical_and_tampering_refuses",
    "room_moderation_projection::tests::shared_control_cannot_multiply_bonus_budget",
    "room_moderation_projection::tests::principal_group_cannot_multiply_bonus_across_distinct_controls",
    "room_moderation_projection::tests::reciprocal_group_cannot_multiply_bonus_across_distinct_controls",
    "room_moderation_projection::tests::incomplete_or_duplicate_governed_grouping_refuses",
    "evidence_persistence::tests::derivation_governor_artifacts_require_this_ledgers_governor_and_tenant",
)

REQUIRED_DATABASE_TESTS = (
    "boundary_auth_tenants_and_gets",
    "boundary_idempotency_and_parallel_replay",
    "boundary_parser_size_and_redaction",
    "boundary_routes_fixtures_shapes_headers",
    "boundary_valid_json_media_type_parameters_are_accepted",
    "process_proves_genesis_onboarding_auth_and_bounded_isolation",
    "process_proves_result_retry_conflict_restart_and_recovery",
    "process_refuses_all_negative_cases_without_bypass",
    "process_proves_backup_restore_into_isolated_database",
    "explicit_migration_and_runtime_verification_are_separated",
    "runtime_readiness_requires_primary_writable_and_least_privilege_dml",
    "service_snapshot_is_the_only_revision_authority",
    "atomic_service_operation_is_concurrent_partitioned_and_restart_durable",
    "evidence_records_are_immutable_and_deliveries_are_idempotent_against_postgres",
    "evidence_gates_refuse_invalid_input_before_storage_against_postgres",
    "transitions_require_their_stored_target_and_are_immutable_against_postgres",
    "erasure_requires_its_stored_transition_and_tombstones_against_postgres",
    "continuity_rosters_replace_whole_and_journal_against_postgres",
)

# Independent evidence requirements. The manifest owns grant generation; this gate
# checks that those generated capabilities still satisfy the approved evidence boundary.
EVIDENCE_TABLES = {
    "evidence_records": {"SELECT", "INSERT", "UPDATE"},
    "evidence_transitions": {"SELECT", "INSERT"},
    "evidence_deliveries": {"SELECT", "INSERT"},
    "continuity_rosters": {"SELECT", "INSERT", "UPDATE", "DELETE"},
}

PRIVILEGE_MANIFEST = ENGINE / "ratahq-store-postgres" / "permissions.json"
LEAST_PRIVILEGE_TEMPLATE = REPO / "deploy" / "sql" / "least-privilege.sql.example"
PROCESS_GATE = REPO / "scripts" / "production-consumer" / "process-journey.sh"
READINESS_TEST = ENGINE / "ratahq-store-postgres" / "tests" / "postgres_semantics.rs"

SUMMARY_RE = re.compile(
    r"test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; "
    r"(\d+) measured; (\d+) filtered out"
)


def fail(message: str, output: str = "") -> int:
    print(f"CONTEXTUAL_PASSPORT_REFUSED: {message}", file=sys.stderr)
    if output:
        print(output[-12_000:], file=sys.stderr)
    return 1


def evaluate_workspace_result(status: int, output: str) -> int:
    if status != 0:
        return fail(f"workspace command failed with status {status}", output)
    summaries = SUMMARY_RE.findall(output)
    if not summaries:
        return fail("workspace emitted no parseable test counts", output)
    passed, failed, ignored = (sum(int(item[index]) for item in summaries) for index in (1, 2, 3))
    if failed or ignored:
        return fail(f"workspace reported {failed} failed and {ignored} ignored test(s)", output)
    # A spawned process may write between a test's name and its final `ok`, so this proves that
    # each named test started; the zero status and zero failed count prove that it passed.
    for name in REQUIRED_LIBRARY_TESTS + REQUIRED_DATABASE_TESTS:
        if not re.search(rf"^test {re.escape(name)}(?: |\.\.\.)", output, re.MULTILINE):
            return fail(f"required workspace test did not execute: {name}", output)
    if "PRODUCTION_CONSUMER_WORKSPACE_OK" not in output:
        return fail("disposable PostgreSQL workspace harness emitted no success sentinel", output)
    print(f"workspace: {passed} passed; every required library and PostgreSQL test executed")
    print("CONTEXTUAL_PASSPORT_WORKSPACE_OK")
    return 0


def check_workspace() -> int:
    if check_production_invariants() != 0:
        return 1
    return evaluate_workspace_result(*run_gate_command(["bash", str(WORKSPACE_GATE)], REPO, 3600))


def check_production_invariants() -> int:
    consumer_path = ENGINE / "ratahq-service" / "src" / "consumer.rs"
    consumer_dir = consumer_path.with_suffix("")
    if not consumer_dir.is_dir():
        return fail("consumer submodule directory is missing: engine/ratahq-service/src/consumer")
    consumer_sources = sorted(path for path in consumer_dir.glob("*.rs") if path.is_file())
    if not consumer_sources:
        return fail("consumer submodule directory contains no .rs files: engine/ratahq-service/src/consumer")
    production_sources = [
        consumer_path,
        *consumer_sources,
        *sorted(
            path
            for path in (ENGINE / "ratahq-api" / "src").rglob("*.rs")
            if path.is_file()
        ),
    ]
    orientation_identifier = "ContextualOrientation"
    if any(orientation_identifier in path.read_text() for path in production_sources):
        return fail("production consumer path exposes a contextual-orientation channel")
    projection = (
        ENGINE / "ratahq-service" / "src" / "room_moderation_projection.rs"
    ).read_text()
    if "verify_derivation_governor_artifact" not in projection:
        return fail("governor-authenticated influence grouping boundary is absent")
    if "current_vote" in projection.lower():
        return fail("projection source admits a current-vote input")
    return 0


def grants_in_sql(text: str) -> dict[str, set[str]]:
    """Parse `GRANT p, q ON TABLE a, b TO role` statements into table -> privileges."""
    found: dict[str, set[str]] = {}
    for match in re.finditer(
        r"GRANT\s+([A-Z,\s]+?)\s+ON\s+TABLE\s+(.+?)\s+TO\s+", text, flags=re.DOTALL
    ):
        privileges = {p.strip() for p in match.group(1).split(",")}
        for raw in match.group(2).split(","):
            table = raw.strip().split(".")[-1].strip('"')
            found.setdefault(table, set()).update(privileges)
    return found


def check_boundary() -> int:
    try:
        manifest = load_manifest(PRIVILEGE_MANIFEST)
    except ValueError as error:
        return fail(str(error))
    expected_tables = manifest_table_privileges(manifest)
    template_text = LEAST_PRIVILEGE_TEMPLATE.read_text(encoding="utf-8")
    template = grants_in_sql(template_text)
    process_text = PROCESS_GATE.read_text(encoding="utf-8")
    readiness = READINESS_TEST.read_text(encoding="utf-8")
    problems: list[str] = []
    try:
        check_template(LEAST_PRIVILEGE_TEMPLATE, PRIVILEGE_MANIFEST)
    except (OSError, ValueError) as error:
        problems.append(str(error))
    for table, expected in expected_tables.items():
        actual = template.get(table)
        if actual != expected:
            problems.append(
                f"deployment template: {table} grants {sorted(actual or [])}, expected {sorted(expected)}"
            )
    ledger = manifest["migration_ledger"]
    if template.get(ledger["name"]) != set(ledger["privileges"]):
        problems.append(
            f"deployment template: {ledger['name']} grants "
            f"{sorted(template.get(ledger['name']) or [])}, expected {sorted(set(ledger['privileges']))}"
        )
    for signature in manifest_function_signatures(manifest):
        if signature not in template_text:
            problems.append(f"deployment template does not grant manifest function {signature}")
    if ('scripts/generate_postgres_capabilities.py" --sql' not in process_text
            or '--file=- < "$WORK_DIR/runtime-capabilities.sql"' not in process_text):
        problems.append("process gate does not apply the manifest-generated runtime capabilities")
    if "--variable ratahq_schema=public" not in process_text:
        problems.append("process gate does not bind the least-privilege schema variable")
    if "--variable ratahq_runtime_role=" not in process_text:
        problems.append("process gate does not bind the least-privilege runtime role variable")
    if 'include_str!("../permissions.json")' not in readiness:
        problems.append("readiness test does not consume permissions.json")
    if "least_privilege_grants" not in readiness:
        problems.append("readiness test has no manifest-backed grant setup")
    for table, approved in EVIDENCE_TABLES.items():
        if expected_tables.get(table) != approved:
            problems.append(
                f"manifest: {table} grants {sorted(expected_tables.get(table, set()))}, "
                f"expected approved evidence privileges {sorted(approved)}"
            )
        if table not in readiness:
            problems.append(f"readiness test does not mention evidence table {table}")
    if problems:
        for problem in problems:
            print(f"ERROR: {problem}", file=sys.stderr)
        return fail("least-privilege boundary sites disagree")
    print("least-privilege boundary: manifest, deployment template, process gate and readiness test agree on all current capabilities")
    print("CONTEXTUAL_PASSPORT_BOUNDARY_OK")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--boundary", action="store_true")
    group.add_argument("--workspace", action="store_true")
    return check_boundary() if parser.parse_args().boundary else check_workspace()


if __name__ == "__main__":
    raise SystemExit(main())
