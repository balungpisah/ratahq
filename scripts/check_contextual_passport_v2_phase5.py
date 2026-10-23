#!/usr/bin/env python3
"""Executable gates for Contextual Passport v2 Phase 5 room projection.

Workspace verification delegates to Phase 4's disposable-PostgreSQL path. Named
service groups share one library suite execution per process. `--all` does not
re-invoke Phase 4 `--all` or `--workspace` as a subprocess.
"""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
from pathlib import Path

from _gate_common import repo_root

REPO = repo_root()
ENGINE = REPO / "engine"

import check_contextual_passport_v2_phase4 as phase4

BASELINE_TESTS = (
    "room_moderation_projection::tests::newcomer_without_history_receives_nonzero_equal_control_baseline",
    "room_moderation_projection::tests::shared_control_handles_split_one_positive_baseline_without_group_disclosure",
    "room_moderation_projection::tests::prior_reliability_bonus_is_exact_and_capped_by_policy",
)
FREEZE_TESTS = (
    "room_moderation_projection::tests::current_epoch_or_post_freeze_snapshot_refuses",
    "room_moderation_projection::tests::consumer_policy_cannot_change_passport_parameters_or_bounds",
    "room_moderation_projection::tests::projection_replay_is_byte_identical_and_tampering_refuses",
)
BUDGET_TESTS = (
    "room_moderation_projection::tests::shared_control_cannot_multiply_bonus_budget",
    "room_moderation_projection::tests::principal_group_cannot_multiply_bonus_across_distinct_controls",
    "room_moderation_projection::tests::reciprocal_group_cannot_multiply_bonus_across_distinct_controls",
    "room_moderation_projection::tests::incomplete_or_duplicate_governed_grouping_refuses",
    "evidence_persistence::tests::derivation_governor_artifacts_require_this_ledgers_governor_and_tenant",
)
PHASE4_REPAIR_TEST = (
    "reliability_derivation::tests::unrelated_established_roster_entries_do_not_block_source_derivation",
)
SERVICE_TESTS = BASELINE_TESTS + FREEZE_TESTS + BUDGET_TESTS + PHASE4_REPAIR_TEST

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
    print(f"CPV2_PHASE5_REFUSED: {message}", file=sys.stderr)
    if output:
        print(output[-12_000:], file=sys.stderr)
    return 1


def service_output() -> tuple[int, str]:
    global _SERVICE_RESULT
    if _SERVICE_RESULT is None:
        _SERVICE_RESULT = run(
            ["cargo", "test", "--locked", "-p", "ratahq-service", "--lib"], ENGINE
        )
    return _SERVICE_RESULT


def check_service(names: tuple[str, ...], sentinel: str) -> int:
    status, output = service_output()
    if status != 0:
        return fail("ratahq-service library suite failed", output)
    return phase4.evaluate_service_output(output, names, sentinel)


def check_workspace() -> int:
    # Phase 5 inherits Phase 4's complete required-name inventory and zero/skipped refusal:
    # `phase4.check_workspace` evaluates the same disposable-PostgreSQL run against
    # `phase4.REQUIRED_WORKSPACE_TESTS`, so a Phase-4-only named test cannot be deleted and
    # escape this aggregate.
    status = phase4.check_workspace()
    if status != 0:
        return fail("Phase 4 workspace gate failed after Phase 5")
    print("Phase 5 workspace checks use the disposable PostgreSQL harness with no failure allowlist")
    print("CPV2_PHASE5_WORKSPACE_OK")
    return 0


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


def check_regression() -> int:
    status, output = run(
        ["python3", "scripts/check_contextual_passport_v2_phase4.py", "--all"], REPO
    )
    if status != 0 or "CPV2_PHASE4_ALL_OK" not in output:
        return fail("Phase 4 complete gate regressed", output)
    if check_production_invariants() != 0:
        return 1
    print("Phase 4, current gates, PostgreSQL evidence and production abstention remain green")
    print("CPV2_PHASE5_REGRESSION_OK")
    return 0


def combined_trace() -> list[tuple[str, ...]]:
    return list(COMMAND_TRACE) + list(phase4.COMMAND_TRACE)


def main() -> int:
    parser = argparse.ArgumentParser()
    group = parser.add_mutually_exclusive_group(required=True)
    for option in ("service", "freeze", "budgets", "workspace", "regression", "all"):
        group.add_argument(f"--{option}", action="store_true")
    args = parser.parse_args()

    groups: list[tuple[tuple[str, ...], str]] = []
    if args.service:
        groups.append((SERVICE_TESTS, "CPV2_PHASE5_SERVICE_OK"))
    elif args.freeze:
        groups.append((FREEZE_TESTS, "CPV2_PHASE5_FREEZE_OK"))
    elif args.budgets:
        groups.append((BUDGET_TESTS, "CPV2_PHASE5_BUDGETS_OK"))
    elif args.all:
        groups.extend(
            (
                (SERVICE_TESTS, "CPV2_PHASE5_SERVICE_OK"),
                (FREEZE_TESTS, "CPV2_PHASE5_FREEZE_OK"),
                (BUDGET_TESTS, "CPV2_PHASE5_BUDGETS_OK"),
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
        if check_production_invariants() != 0:
            return 1
        recursive = [
            command
            for command in combined_trace()
            if any("check_contextual_passport_v2_phase4.py" in part for part in command)
            and any(part in {"--all", "--workspace", "--regression"} for part in command)
        ]
        if recursive:
            return fail(f"Phase 5 aggregate recursively re-ran Phase 4: {recursive}")
        duplicates = phase4.duplicate_commands(combined_trace())
        if duplicates:
            return fail(f"identical suites executed more than once: {duplicates}")
        print("Phase 5 aggregate used one service suite and one disposable PostgreSQL workspace run")
        print("CPV2_PHASE5_ALL_OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
