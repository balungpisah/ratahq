#!/usr/bin/env python3
"""Executable gates for Contextual Passport v2 Phase 5 room projection."""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
ENGINE = REPO / "engine"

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
    "room_moderation_projection::tests::production_contract_remains_outside_projection_module",
)
PHASE4_REPAIR_TEST = (
    "reliability_derivation::tests::unrelated_established_roster_entries_do_not_block_source_derivation",
)
SERVICE_TESTS = BASELINE_TESTS + FREEZE_TESTS + BUDGET_TESTS + PHASE4_REPAIR_TEST


def run(command: list[str], cwd: Path, timeout: int = 3600) -> tuple[int, str]:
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


def check_service(names: tuple[str, ...], sentinel: str) -> int:
    status, output = run(
        ["cargo", "test", "--locked", "-p", "ratahq-service", "--lib"], ENGINE
    )
    if status != 0:
        return fail("ratahq-service library suite failed", output)
    for name in names:
        if not re.search(rf"^test {re.escape(name)} \.\.\. ok$", output, re.MULTILINE):
            return fail(f"required test did not execute successfully: {name}", output)
    summary = re.search(r"test result: ok\. (\d+) passed; 0 failed", output)
    if not summary:
        return fail("service suite emitted no zero-failure summary", output)
    print(
        f"ratahq-service: {summary.group(1)} passed, 0 failed; "
        f"{len(names)} required tests present"
    )
    print(sentinel)
    return 0


def check_workspace() -> int:
    status, output = run(
        ["python3", "scripts/check_contextual_passport_v2_phase4.py", "--workspace"],
        REPO,
    )
    if status != 0 or "CPV2_PHASE4_WORKSPACE_OK" not in output:
        return fail("Phase 4 workspace gate failed after Phase 5", output)
    print("Phase 5 workspace checks preserve the documented seventeen environment gates")
    print("CPV2_PHASE5_WORKSPACE_OK")
    return 0


def check_regression() -> int:
    status, output = run(
        ["python3", "scripts/check_contextual_passport_v2_phase4.py", "--all"], REPO
    )
    if status != 0 or "CPV2_PHASE4_ALL_OK" not in output:
        return fail("Phase 4 complete gate regressed", output)
    consumer = (ENGINE / "ratahq-service" / "src" / "consumer.rs").read_text()
    projection = (
        ENGINE / "ratahq-service" / "src" / "room_moderation_projection.rs"
    ).read_text()
    if "ContextualAbstentionReason::PropagationNotAuthorized" not in consumer:
        return fail("production propagation-not-authorized branch is absent")
    if "verify_derivation_governor_artifact" not in projection:
        return fail("governor-authenticated influence grouping boundary is absent")
    if "current_vote" in projection.lower():
        return fail("projection source admits a current-vote input")
    print("Phase 4, current gates, PostgreSQL evidence and production abstention remain green")
    print("CPV2_PHASE5_REGRESSION_OK")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser()
    group = parser.add_mutually_exclusive_group(required=True)
    for option in ("service", "freeze", "budgets", "workspace", "regression", "all"):
        group.add_argument(f"--{option}", action="store_true")
    args = parser.parse_args()

    checks = []
    if args.service or args.all:
        checks.append(lambda: check_service(SERVICE_TESTS, "CPV2_PHASE5_SERVICE_OK"))
    if args.freeze or args.all:
        checks.append(lambda: check_service(FREEZE_TESTS, "CPV2_PHASE5_FREEZE_OK"))
    if args.budgets or args.all:
        checks.append(lambda: check_service(BUDGET_TESTS, "CPV2_PHASE5_BUDGETS_OK"))
    if args.workspace or args.all:
        checks.append(check_workspace)
    if args.regression or args.all:
        checks.append(check_regression)
    for check in checks:
        status = check()
        if status != 0:
            return status
    if args.all:
        print("CPV2_PHASE5_ALL_OK")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
