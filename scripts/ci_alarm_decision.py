#!/usr/bin/env python3
"""Decide whether a cancelled Verification or Release image run raises the CI alarm.

A newer push replaces a waiting run on `main`, and a re-run or replacement push replaces a
cancelled release run on `main` or a tag. The newer run or attempt then decides by its own end: it
passes, or it raises the alarm itself. So a chain of cancelled runs raises the alarm at its last
run, and neither `main` nor a release tag stays unchecked in silence. When the runs cannot be read
or the target branch/tag is empty, the alarm is raised.

Reads GITHUB_REPOSITORY, WORKFLOW_ID, RUN_NUMBER, HEAD_BRANCH, optional RUN_ATTEMPT (default 1),
and GH_TOKEN. Prints `raise=true` or `raise=false`.
"""

from __future__ import annotations

import json
import os
import subprocess
import sys


def replaced(
    runs: list[dict],
    workflow_id: int,
    run_number: int,
    head_branch: str = "main",
    run_attempt: int = 1,
) -> bool:
    """True when a newer run or attempt of the same workflow exists for `head_branch`."""
    if not head_branch:
        return False
    return any(
        run["workflow_id"] == workflow_id
        and run["head_branch"] == head_branch
        # A pull request from a fork's own `main` also has this branch name.
        and run["event"] != "pull_request"
        and (
            run["run_number"] > run_number
            or (
                run["run_number"] == run_number
                and int(run.get("run_attempt", 1)) > run_attempt
            )
        )
        for run in runs
    )


def read_runs(repository: str, workflow_id: int, head_branch: str = "main") -> list[dict]:
    """The newest runs, newest first, so any newer run is on the first page."""
    query = "branch=main&per_page=100" if head_branch == "main" else "per_page=100"
    path = f"/repos/{repository}/actions/workflows/{workflow_id}/runs?{query}"
    result = subprocess.run(
        ["gh", "api", path], capture_output=True, text=True, timeout=60, check=True
    )
    return json.loads(result.stdout)["workflow_runs"]


def main() -> int:
    try:
        workflow_id = int(os.environ["WORKFLOW_ID"])
        run_number = int(os.environ["RUN_NUMBER"])
        run_attempt = int(os.environ.get("RUN_ATTEMPT") or "1")
        head_branch = os.environ["HEAD_BRANCH"]
        if not head_branch:
            silent = False
        else:
            runs = read_runs(os.environ["GITHUB_REPOSITORY"], workflow_id, head_branch)
            silent = replaced(runs, workflow_id, run_number, head_branch, run_attempt)
    except Exception as error:  # Any failed lookup must raise the alarm, not hide it.
        print(f"CI_ALARM_LOOKUP_FAILED: {type(error).__name__}: {error}", file=sys.stderr)
        silent = False
    print(f"raise={'false' if silent else 'true'}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
