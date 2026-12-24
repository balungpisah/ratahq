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


def falsification_errors(workflow: str) -> list[str]:
    """Why Verification could pass without falsifying every security guard."""
    job = re.search(
        rf"^  {FALSIFICATION_JOB}:\n((?:(?:    .*| *)\n)*)", workflow + "\n", flags=re.MULTILINE
    )
    if job is None:
        return [f"verification.yml has no {FALSIFICATION_JOB} job"]
    errors = []
    step = rf"^      - name: .+\n        run: {re.escape(FALSIFICATION_COMMAND)}\n(?!        )"
    if len(re.findall(step, job[1], flags=re.MULTILINE)) != 1:
        errors.append(f"the {FALSIFICATION_JOB} job must have one plain step `{FALSIFICATION_COMMAND}`")
    # GitHub reports a skipped required job as passed, and `needs` skips a job when another fails.
    for key in sorted(set(re.findall(r"^ +(?:- )?(if|needs|continue-on-error) *:", job[1], flags=re.MULTILINE))):
        errors.append(f"`{key}` in the {FALSIFICATION_JOB} job could skip or ignore guard falsification")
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

    errors += falsification_errors(
        (repo / ".github/workflows/verification.yml").read_text(encoding="utf-8")
    )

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
