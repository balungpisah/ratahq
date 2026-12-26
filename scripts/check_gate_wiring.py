#!/usr/bin/env python3
"""Check noncircular current-gate wiring and, optionally, root status.

This checks declared dependency structure and checkmarks. It does not execute
the prose CHECK fields or establish semantic truth.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

from _gate_common import repo_root


SUBSTANTIVE_ROOT_GATES = {
    2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19,
    20, 21, 22, 23, 24, 25, 26, 28,
}


FALSIFICATION_JOB = "readiness"  # A required check; a job that is not required cannot stop a merge.
FALSIFICATION_COMMAND = "python3 scripts/falsify_guards.py"  # No names: every guarantee runs.
REQUIRED_JOBS = (
    "production-consumer",
    "static-and-documentation",
    "contextual-passport",
    "readiness",
    "coverage",
    "sdk-elixir",
    "sdk-typescript",
    "sdk-python",
    "web-frontend",
)


def _job_block(workflow: str, job_name: str) -> str | None:
    match = re.search(
        rf"^  {re.escape(job_name)}:\n((?:(?:    .*| *)\n)*)",
        workflow + "\n",
        flags=re.MULTILINE,
    )
    return match[1] if match is not None else None


def _job_needs(job_body: str) -> list[str]:
    inline = re.search(r"^    needs:\s*(.+)$", job_body, flags=re.MULTILINE)
    if inline is not None:
        raw = inline[1].strip()
        if raw:
            if raw.startswith("[") and raw.endswith("]"):
                return [item.strip().strip("'\"") for item in raw[1:-1].split(",") if item.strip()]
            return [raw.strip("'\"")]
    block = re.search(r"^    needs:\s*\n((?:      -\s+.+\n)+)", job_body, flags=re.MULTILINE)
    if block is not None:
        return [
            line.split("-", 1)[1].strip().strip("'\"")
            for line in block[1].splitlines()
            if line.strip().startswith("-")
        ]
    return []


def falsification_errors(workflow: str) -> list[str]:
    """Why Verification could pass without falsifying every security guard."""
    job = _job_block(workflow, FALSIFICATION_JOB)
    if job is None:
        return [f"verification.yml has no {FALSIFICATION_JOB} job"]
    errors = []
    step = rf"^      - name: .+\n        run: {re.escape(FALSIFICATION_COMMAND)}\n(?!        )"
    if len(re.findall(step, job, flags=re.MULTILINE)) != 1:
        errors.append(f"the {FALSIFICATION_JOB} job must have one plain step `{FALSIFICATION_COMMAND}`")
    # GitHub reports a skipped required job as passed, and `needs` skips a job when another fails.
    for key in sorted(set(re.findall(r"^ +(?:- )?(if|needs|continue-on-error) *:", job, flags=re.MULTILINE))):
        errors.append(f"`{key}` in the {FALSIFICATION_JOB} job could skip or ignore guard falsification")
    return errors


def dependent_job_fail_closed_errors(workflow: str) -> list[str]:
    """Every required job using `needs` must fail closed when its upstream dependency fails.

    Without an explicit status check (`!cancelled()` or `always()`), GitHub Actions inserts an
    implicit `success()`, skipping dependent required jobs when an upstream job fails or times
    out — and GitHub Rulesets treats `skipped` as passing.
    """
    errors: list[str] = []
    for job_name in REQUIRED_JOBS:
        body = _job_block(workflow, job_name)
        if body is None:
            errors.append(f"verification.yml is missing required job `{job_name}`")
            continue
        deps = _job_needs(body)
        if not deps:
            continue
        job_if_match = re.search(r"^    if:\s*(.+)$", body, flags=re.MULTILINE)
        if job_if_match is None:
            errors.append(
                f"required job `{job_name}` uses `needs` without a job-level `if:` containing "
                "`!cancelled()` or `always()` (implicit `success()` fails open)"
            )
            continue
        job_if = job_if_match[1]
        if "!cancelled()" not in job_if and "always()" not in job_if:
            errors.append(
                f"required job `{job_name}` job-level `if:` must explicitly include `!cancelled()` "
                "or `always()` so an upstream failure cannot skip it"
            )
        for dep in deps:
            if f"needs.{dep}.outputs." in job_if:
                if f"needs.{dep}.result != 'success'" not in job_if:
                    errors.append(
                        f"required job `{job_name}` checks `needs.{dep}.outputs.*` without failing "
                        f"closed on `needs.{dep}.result != 'success'`"
                    )
                if re.search(rf"needs\.{re.escape(dep)}\.outputs\.\w+\s*==\s*'true'", job_if):
                    errors.append(
                        f"required job `{job_name}` matches `needs.{dep}.outputs.* == 'true'` "
                        "(use `!= 'false'` so missing/empty outputs fail closed)"
                    )
            for step_if in re.findall(r"^      (?:- |  )if:\s*(.+)$", body, flags=re.MULTILINE):
                if f"needs.{dep}.outputs." in step_if:
                    if f"needs.{dep}.result != 'success'" not in step_if:
                        errors.append(
                            f"required job `{job_name}` has a step `if:` checking `needs.{dep}.outputs.*` "
                            f"without `needs.{dep}.result != 'success'`"
                        )
                    if re.search(rf"needs\.{re.escape(dep)}\.outputs\.\w+\s*==\s*'true'", step_if):
                        errors.append(
                            f"required job `{job_name}` has a step `if:` matching "
                            f"`needs.{dep}.outputs.* == 'true'` (use `!= 'false'`)"
                        )
    return errors


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--wiring-only", action="store_true")
    parser.add_argument("--current-status", action="store_true")
    args = parser.parse_args()
    if args.wiring_only == args.current_status:
        parser.error("choose exactly one of --wiring-only or --current-status")

    repo = repo_root()
    errors: list[str] = []
    root_text = (repo / "GATES.md").read_text(encoding="utf-8")
    integration = (repo / "gates/review-rectification/leaf-integration.md").read_text(encoding="utf-8")
    runner = (repo / "scripts/test_all_gates.sh").read_text(encoding="utf-8")

    for path in sorted((repo / "gates").glob("*.md")):
        historical_text = path.read_text(encoding="utf-8")
        if "Historical gate record:" not in historical_text:
            errors.append(f"historical gate lacks marker: {path.relative_to(repo)}")
        if not re.search(r"(?m)^historical: true$", historical_text):
            errors.append(f"historical gate lacks machine-readable exclusion: {path.relative_to(repo)}")
    if "CHECK: python3 scripts/check_gate_wiring.py --wiring-only" not in integration:
        errors.append("IN5 must use the noncircular wiring-only check")
    if "check_gate_wiring.py --current-status" not in runner:
        errors.append("aggregate runner does not verify substantive root-gate status")
    if "check_final_review.py review-evidence.json" not in runner:
        errors.append("aggregate runner does not verify final review evidence")
    if "CHECK: python3 scripts/check_final_review.py review-evidence.json" not in root_text:
        errors.append("G19 does not verify final review evidence")

    workflow_text = (repo / ".github/workflows/verification.yml").read_text(encoding="utf-8")
    errors += falsification_errors(workflow_text)
    errors += dependent_job_fail_closed_errors(workflow_text)

    if args.current_status:
        states = {
            int(number): mark == "x"
            for mark, number in re.findall(r"^- \[([ x])\] G(\d+)\b", root_text, flags=re.MULTILINE)
        }
        missing = sorted(SUBSTANTIVE_ROOT_GATES - states.keys())
        unchecked = sorted(gate for gate in SUBSTANTIVE_ROOT_GATES if not states.get(gate, False))
        if missing:
            errors.append(f"missing substantive root gates: {missing}")
        if unchecked:
            errors.append(f"unchecked substantive root gates: {unchecked}")

    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1
    if args.wiring_only:
        print("GATE WIRING: noncircular")
    else:
        print("SUBSTANTIVE ROOT GATES: all marked")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
