#!/usr/bin/env python3
"""Decide whether a cancelled Verification run on `main` raises the CI alarm.

A newer push replaces a waiting run on `main`, which GitHub reports as cancelled. The newer run then
decides by its own end: it passes, or it raises the alarm itself. So a chain of cancelled runs raises
the alarm at its last run, and `main` never stays unchecked in silence. When the runs cannot be read,
the alarm is raised.

Reads GITHUB_REPOSITORY, WORKFLOW_ID, RUN_NUMBER and GH_TOKEN. Prints `raise=true` or `raise=false`.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys


def replaced(runs: list[dict], workflow_id: int, run_number: int) -> bool:
    """True when a newer run of the same workflow exists for `main`, in any state."""
    return any(
        run["workflow_id"] == workflow_id
        and run["head_branch"] == "main"
        # A pull request from a fork's own `main` also has this branch name.
        and run["event"] != "pull_request"
        and run["run_number"] > run_number
        for run in runs
    )


def read_runs(repository: str, workflow_id: int) -> list[dict]:
    """The newest runs, newest first, so any newer run is on the first page."""
    path = f"/repos/{repository}/actions/workflows/{workflow_id}/runs?branch=main&per_page=100"
    result = subprocess.run(
        ["gh", "api", path], capture_output=True, text=True, timeout=60, check=True
    )
    return json.loads(result.stdout)["workflow_runs"]


def main() -> int:
    try:
        workflow_id = int(os.environ["WORKFLOW_ID"])
        runs = read_runs(os.environ["GITHUB_REPOSITORY"], workflow_id)
        silent = replaced(runs, workflow_id, int(os.environ["RUN_NUMBER"]))
    except Exception as error:  # Any failed lookup must raise the alarm, not hide it.
        print(f"CI_ALARM_LOOKUP_FAILED: {type(error).__name__}: {error}", file=sys.stderr)
        silent = False
    print(f"raise={'false' if silent else 'true'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
