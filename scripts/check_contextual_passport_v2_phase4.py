#!/usr/bin/env python3
"""Executable gates for Contextual Passport v2 Phase 4 derivation.

Workspace verification uses the disposable-PostgreSQL production harness and fails
closed: semantic failures, missing tests, ignored tests, missing database, and
unparseable counts never count as pass. Named service groups share one library
suite execution per process. This runner authorizes no Phase 5 or production
behavior.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from pathlib import Path

from _gate_common import repo_root

REPO = repo_root()
ENGINE = REPO / "engine"
WORKSPACE_GATE = REPO / "scripts" / "production-consumer" / "workspace-gate.sh"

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

# Former environment-gated names. They must now execute against real PostgreSQL; failure
# by these names is never waived.
REQUIRED_WORKSPACE_TESTS = (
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

SUMMARY_RE = re.compile(
    r"test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; "
    r"(\d+) measured; (\d+) filtered out"
)
COMMAND_TRACE: list[tuple[str, ...]] = []
_SERVICE_RESULT: tuple[int, str] | None = None


def run(command: list[str], cwd: Path, timeout: int = 3600) -> tuple[int, str]:
    argv = tuple(str(part) for part in command)
    COMMAND_TRACE.append(argv)
    trace_path = os.environ.get("RATAHQ_GATE_COMMAND_TRACE")
    if trace_path:
        with open(trace_path, "a", encoding="utf-8") as handle:
            handle.write(" ".join(argv) + "\n")
    environment = os.environ.copy()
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


def parse_summaries(output: str) -> list[dict[str, int | str]]:
    summaries: list[dict[str, int | str]] = []
    for match in SUMMARY_RE.finditer(output):
        summaries.append(
            {
                "verdict": match.group(1),
                "passed": int(match.group(2)),
                "failed": int(match.group(3)),
                "ignored": int(match.group(4)),
                "measured": int(match.group(5)),
                "filtered": int(match.group(6)),
            }
        )
    return summaries


def total_counts(summaries: list[dict[str, int | str]]) -> tuple[int, int, int]:
    return (
        sum(int(item["passed"]) for item in summaries),
        sum(int(item["failed"]) for item in summaries),
        sum(int(item["ignored"]) for item in summaries),
    )


def service_output() -> tuple[int, str]:
    global _SERVICE_RESULT
    if _SERVICE_RESULT is None:
        _SERVICE_RESULT = run(
            ["cargo", "test", "--locked", "-p", "ratahq-service", "--lib"], ENGINE
        )
    return _SERVICE_RESULT


def require_named_ok(output: str, names: tuple[str, ...]) -> str | None:
    for name in names:
        if not re.search(rf"^test {re.escape(name)} \.\.\. ok$", output, re.MULTILINE):
            if re.search(rf"^test {re.escape(name)} \.\.\. ignored$", output, re.MULTILINE):
                return f"required test was ignored: {name}"
            if re.search(rf"^test {re.escape(name)} \.\.\. FAILED$", output, re.MULTILINE):
                return f"required test failed: {name}"
            return f"required test did not execute successfully: {name}"
    return None


def evaluate_service_output(output: str, names: tuple[str, ...], sentinel: str) -> int:
    summaries = parse_summaries(output)
    if not summaries:
        return fail("service suite emitted no parseable test counts", output)
    passed, failed, ignored = total_counts(summaries)
    if ignored:
        return fail(f"service suite ignored {ignored} test(s); ignored tests never count as pass", output)
    if failed or any(item["verdict"] == "FAILED" for item in summaries):
        return fail(f"service suite reported {failed} failed test(s)", output)
    problem = require_named_ok(output, names)
    if problem:
        return fail(problem, output)
    print(f"ratahq-service: {passed} passed, {failed} failed, {ignored} ignored; {len(names)} required tests present")
    print(sentinel)
    return 0


def check_service(names: tuple[str, ...], sentinel: str) -> int:
    status, output = service_output()
    if status != 0:
        return fail("ratahq-service library suite failed", output)
    return evaluate_service_output(output, names, sentinel)


def evaluate_workspace_result(status: int, output: str) -> int:
    lowered = output.lower()
    if "skipped: ratahq_test_database_url unset" in lowered:
        return fail("PostgreSQL adapter suite reported its environment skip path", output)
    if re.search(r"database.*unavailable", output, re.IGNORECASE):
        return fail("workspace reported an unavailable database", output)
    if "docker is not installed" in lowered or "docker daemon is unavailable" in lowered:
        return fail("disposable PostgreSQL harness is unavailable", output)
    summaries = parse_summaries(output)
    if not summaries:
        return fail("workspace emitted no parseable test counts", output)
    passed, failed, ignored = total_counts(summaries)
    if ignored:
        return fail(
            f"workspace ignored {ignored} test(s); ignored tests never count as pass",
            output,
        )
    if failed or any(item["verdict"] == "FAILED" for item in summaries):
        return fail(f"workspace reported {failed} failed test(s)", output)
    if status != 0:
        return fail(f"workspace command failed with status {status}", output)
    # Zero executed tests is never a pass, and the required names must each be accounted for by
    # an executed, non-skipped test: a record that only names them cannot satisfy this gate.
    if passed < len(REQUIRED_WORKSPACE_TESTS):
        return fail(
            f"workspace passed {passed} test(s), fewer than the {len(REQUIRED_WORKSPACE_TESTS)} "
            "required PostgreSQL tests; zero or skipped execution never counts as pass",
            output,
        )
    for name in REQUIRED_WORKSPACE_TESTS:
        lines = re.findall(rf"^test {re.escape(name)}(?: |\.\.\.).*$", output, re.MULTILINE)
        if not lines:
            return fail(f"required workspace test did not execute: {name}", output)
        if any(re.search(r"\b(ignored|skipped|FAILED)\b", line) for line in lines):
            return fail(f"required workspace test was ignored, skipped, or failed: {name}", output)
    if "PRODUCTION_CONSUMER_WORKSPACE_OK" not in output:
        return fail("disposable PostgreSQL workspace harness emitted no success sentinel", output)
    print(
        f"workspace: {passed} passed, {failed} failed, {ignored} ignored (parsed from execution); "
        f"{len(REQUIRED_WORKSPACE_TESTS)} required PostgreSQL tests present"
    )
    print("CPV2_PHASE4_WORKSPACE_OK")
    return 0


def check_workspace() -> int:
    status, output = run(["bash", str(WORKSPACE_GATE)], REPO, 3600)
    return evaluate_workspace_result(status, output)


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
    if check_production_invariants() != 0:
        return 1
    print("current gates, Phase 3 disposable PostgreSQL gate, diff hygiene and production abstention passed")
    print("CPV2_PHASE4_REGRESSION_OK")
    return 0


def check_aggregate_regression() -> int:
    for command, timeout, marker in (
        (["bash", "scripts/test_all_gates.sh"], 3600, "ALL_CURRENT_GATES_OK"),
        (
            ["python3", "scripts/check_contextual_passport_v2_phase3.py", "--boundary"],
            600,
            "CPV2_PHASE3_BOUNDARY_OK",
        ),
        (["git", "diff", "--check"], 600, None),
    ):
        status, output = run(command, REPO, timeout)
        if status != 0 or (marker and marker not in output):
            return fail(f"regression command failed: {' '.join(command)}", output)
    if check_production_invariants() != 0:
        return 1
    print("current gates, Phase 3 boundary agreement, diff hygiene and production abstention passed")
    return 0


def duplicate_commands(trace: list[tuple[str, ...]] | None = None) -> list[tuple[str, ...]]:
    seen: dict[tuple[str, ...], int] = {}
    duplicates: list[tuple[str, ...]] = []
    for command in trace if trace is not None else COMMAND_TRACE:
        seen[command] = seen.get(command, 0) + 1
        if seen[command] == 2:
            duplicates.append(command)
    return duplicates


def main() -> int:
    parser = argparse.ArgumentParser()
    group = parser.add_mutually_exclusive_group(required=True)
    for option in ("service", "arithmetic", "refusals", "workspace", "regression", "all"):
        group.add_argument(f"--{option}", action="store_true")
    args = parser.parse_args()

    groups: list[tuple[tuple[str, ...], str]] = []
    if args.service:
        groups.append((SERVICE_TESTS, "CPV2_PHASE4_SERVICE_OK"))
    elif args.arithmetic:
        groups.append((ARITHMETIC_TESTS, "CPV2_PHASE4_ARITHMETIC_OK"))
    elif args.refusals:
        groups.append(
            (
                INVARIANT_TESTS + ATTACK_TESTS + OTHER_REQUIRED_TESTS,
                "CPV2_PHASE4_REFUSALS_OK",
            )
        )
    elif args.all:
        groups.extend(
            (
                (SERVICE_TESTS, "CPV2_PHASE4_SERVICE_OK"),
                (ARITHMETIC_TESTS, "CPV2_PHASE4_ARITHMETIC_OK"),
                (
                    INVARIANT_TESTS + ATTACK_TESTS + OTHER_REQUIRED_TESTS,
                    "CPV2_PHASE4_REFUSALS_OK",
                ),
            )
        )

    for names, sentinel in groups:
        status = check_service(names, sentinel)
        if status != 0:
            return status
    if args.workspace or args.all:
        status = check_workspace()
        if status != 0:
            return status
    if args.regression:
        status = check_regression()
        if status != 0:
            return status
    if args.all:
        status = check_aggregate_regression()
        if status != 0:
            return status
        duplicates = duplicate_commands()
        if duplicates:
            return fail(f"identical suites executed more than once: {duplicates}")
        print("CPV2_PHASE4_ALL_OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
