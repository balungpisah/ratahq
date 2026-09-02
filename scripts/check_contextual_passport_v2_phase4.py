#!/usr/bin/env python3
"""Executable gates for Contextual Passport v2 Phase 4 derivation.

The runner fails closed on missing named tests and recognizes exactly the repository's seventeen
documented environment-gated workspace failures. It authorizes no Phase 5 or production behavior.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
ENGINE = REPO / "engine"

ARITHMETIC_TESTS = (
    "reliability_derivation::tests::deterministic_bounded_precision_replay_is_bit_identical",
    "reliability_derivation::tests::outward_rounding_is_monotone_conservative",
    "reliability_derivation::tests::beta_quantiles_enclose_independent_closed_form_references",
    "reliability_derivation::tests::exact_ledger_cut_derives_and_replays_byte_identically",
)
INVARIANT_TESTS = tuple(
    f"reliability_derivation::tests::invariant_{number}_{suffix}"
    for number, suffix in (
        (1, "terminal_before_cutoff_refuses"),
        (2, "current_event_self_weighting_refuses"),
        (3, "passport_created_validation_refuses"),
        (4, "propagated_values_refuse_reentry_as_truth"),
        (5, "majority_self_resolution_refuses"),
        (6, "observation_and_confounding_remain_explicit"),
        (7, "copied_observation_has_one_dependency"),
        (8, "common_control_cannot_multiply_budget"),
        (9, "favorable_and_adverse_never_cancel"),
        (10, "missing_evidence_is_abstention_not_adverse"),
        (11, "unapproved_context_transfer_refuses"),
        (12, "nonreproducing_snapshot_refuses"),
    )
)
ATTACK_TESTS = tuple(
    f"reliability_derivation::tests::matched_{name}_scenario_has_no_budget_multiplication"
    for name in ("sybil", "copied_evidence", "reciprocal_ring", "popularity_feedback")
)
OTHER_REQUIRED_TESTS = (
    "reliability_derivation::tests::every_governed_parameter_bound_refuses",
    "reliability_derivation::tests::post_outcome_trial_declaration_without_durable_precommit_refuses",
    "reliability_derivation::tests::caller_named_source_continuity_must_match_authenticated_assessment",
    "reliability_derivation::tests::unrelated_established_roster_entries_do_not_block_source_derivation",
    "reliability_derivation::tests::stewardship_double_count_refuses",
    "reliability_derivation::tests::first_class_comparators_are_computable",
    "reliability_derivation::tests::unknown_control_is_typed_abstention_not_accusation",
    "reliability_derivation::tests::abstention_collects_every_applicable_reason",
)
SERVICE_TESTS = ARITHMETIC_TESTS + INVARIANT_TESTS + ATTACK_TESTS + OTHER_REQUIRED_TESTS

ALLOWED_WORKSPACE_FAILURES = {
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
    "migration_preserves_registry_and_adds_complete_consumer_state",
    "atomic_service_operation_is_concurrent_partitioned_and_restart_durable",
    "evidence_records_are_immutable_and_deliveries_are_idempotent_against_postgres",
    "evidence_gates_refuse_invalid_input_before_storage_against_postgres",
    "transitions_require_their_stored_target_and_are_immutable_against_postgres",
    "erasure_requires_its_stored_transition_and_tombstones_against_postgres",
    "continuity_rosters_replace_whole_and_journal_against_postgres",
}


def run(command: list[str], cwd: Path, timeout: int = 3600) -> tuple[int, str]:
    environment = os.environ.copy()
    # Keep the executable gate reliable on developer machines with many concurrent services. This
    # changes only scheduling, never which targets or tests execute.
    environment.setdefault("CARGO_BUILD_JOBS", "2")
    environment.setdefault("RUST_TEST_THREADS", "4")
    completed = subprocess.run(
        command,
        cwd=cwd,
        env=environment,
        capture_output=True,
        text=True,
        timeout=timeout,
        check=False,
    )
    return completed.returncode, completed.stdout + completed.stderr


def fail(message: str, output: str = "") -> int:
    print(f"CPV2_PHASE4_REFUSED: {message}", file=sys.stderr)
    if output:
        print(output[-12_000:], file=sys.stderr)
    return 1


def service_output() -> tuple[int, str]:
    return run(["cargo", "test", "--locked", "-p", "ratahq-service", "--lib"], ENGINE)


def require_named(output: str, names: tuple[str, ...]) -> str | None:
    for name in names:
        if not re.search(rf"^test {re.escape(name)} \.\.\. ok$", output, re.MULTILINE):
            return f"required test did not execute successfully: {name}"
    return None


def check_service(names: tuple[str, ...], sentinel: str) -> int:
    status, output = service_output()
    if status != 0:
        return fail("ratahq-service library suite failed", output)
    problem = require_named(output, names)
    if problem:
        return fail(problem, output)
    summary = re.search(r"test result: ok\. (\d+) passed; 0 failed", output)
    if not summary:
        return fail("service suite emitted no zero-failure summary", output)
    print(f"ratahq-service: {summary.group(1)} passed, 0 failed; {len(names)} required tests present")
    print(sentinel)
    return 0


def check_workspace() -> int:
    commands = (
        (["cargo", "fmt", "--all", "--", "--check"], 600),
        (["cargo", "clippy", "--workspace", "--all-targets", "--", "-D", "warnings"], 3600),
        (["cargo", "check", "--workspace"], 1800),
        (["cargo", "test", "-p", "ratahq-service"], 1800),
        (["cargo", "test", "-p", "ratahq-store"], 1800),
        (["cargo", "test", "-p", "ratahq-store-postgres", "--lib"], 1800),
    )
    for command, timeout in commands:
        status, output = run(command, ENGINE, timeout)
        if status != 0:
            return fail(f"workspace command failed: {' '.join(command)}", output)

    status, output = run(
        ["cargo", "test", "--workspace", "--no-fail-fast"], ENGINE, 3600
    )
    failures = set(re.findall(r"^test (.+) \.\.\. FAILED$", output, re.MULTILINE))
    if status == 0:
        if failures:
            return fail("workspace exited successfully but reported failed tests", output)
    elif failures != ALLOWED_WORKSPACE_FAILURES:
        return fail(
            "workspace failures differ from the seventeen documented environment gates: "
            f"actual={sorted(failures)}",
            output,
        )
    print("workspace formatting, lint, check and three required crate suites passed")
    print("workspace aggregate: only 17 documented environment-gated failures")
    print("CPV2_PHASE4_WORKSPACE_OK")
    return 0


def check_regression() -> int:
    for command, timeout, marker in (
        (["bash", "scripts/test_all_gates.sh"], 3600, "ALL_CURRENT_GATES_OK"),
        (
            ["python3", "scripts/check_contextual_passport_v2_phase3.py", "--all"],
            3600,
            "CPV2_PHASE3_ALL_OK",
        ),
        (["git", "diff", "--check"], 600, None),
    ):
        status, output = run(command, REPO, timeout)
        if status != 0 or (marker and marker not in output):
            return fail(f"regression command failed: {' '.join(command)}", output)
    consumer = (ENGINE / "ratahq-service" / "src" / "consumer.rs").read_text()
    if "ContextualAbstentionReason::PropagationNotAuthorized" not in consumer:
        return fail("production propagation-not-authorized branch is absent")
    print("current gates, Phase 3 disposable PostgreSQL gate, diff hygiene and production abstention passed")
    print("CPV2_PHASE4_REGRESSION_OK")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    group = parser.add_mutually_exclusive_group(required=True)
    for option in ("service", "arithmetic", "refusals", "workspace", "regression", "all"):
        group.add_argument(f"--{option}", action="store_true")
    args = parser.parse_args()

    checks = []
    if args.service or args.all:
        checks.append(lambda: check_service(SERVICE_TESTS, "CPV2_PHASE4_SERVICE_OK"))
    if args.arithmetic or args.all:
        checks.append(lambda: check_service(ARITHMETIC_TESTS, "CPV2_PHASE4_ARITHMETIC_OK"))
    if args.refusals or args.all:
        checks.append(
            lambda: check_service(
                INVARIANT_TESTS + ATTACK_TESTS + OTHER_REQUIRED_TESTS,
                "CPV2_PHASE4_REFUSALS_OK",
            )
        )
    if args.workspace or args.all:
        checks.append(check_workspace)
    if args.regression or args.all:
        checks.append(check_regression)
    for check in checks:
        status = check()
        if status != 0:
            return status
    if args.all:
        print("CPV2_PHASE4_ALL_OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
