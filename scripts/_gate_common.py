"""Shared helpers for executable gate checkers.

Gate scripts share repository-root resolution and a thin ``git`` runner here
so behaviour stays identical while the boilerplate lives in one place.
Scripts in an immediate subdirectory first add the resolved ``scripts/``
directory to ``sys.path`` before importing this module; only ``repo_root()``
resolves the repository root.
"""

from __future__ import annotations

import os
import subprocess
from pathlib import Path
from typing import MutableSequence


def repo_root() -> Path:
    """Repository root, assuming this file stays at ``scripts/_gate_common.py``."""
    return Path(__file__).resolve().parent.parent


def run_git(
    repo: Path, *args: str, quiet_stderr: bool = False
) -> subprocess.CompletedProcess[bytes]:
    """Run ``git`` in *repo*, capturing stdout as bytes.

    ``quiet_stderr=False`` preserves the historical default of most checkers
    (stderr piped). Pass ``quiet_stderr=True`` for the checkers that
    historically used ``stderr=DEVNULL`` (e.g. the standing-propagation
    review checker).
    """
    return subprocess.run(
        ["git", *args],
        cwd=repo,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL if quiet_stderr else subprocess.PIPE,
        check=False,
    )


def key_diff(expected: set[str], actual: set[str]) -> tuple[list[str], list[str]]:
    """Sorted (missing, extra) key diff for evidence-envelope checks."""
    return sorted(expected - actual), sorted(actual - expected)


def git_succeeds(repo: Path, *args: str) -> bool:
    """True when ``git`` in *repo* exits 0, silently (both streams hidden)."""
    return (
        subprocess.run(
            ["git", *args],
            cwd=repo,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
        ).returncode
        == 0
    )


def run_gate_command(
    command: list[str],
    cwd: Path,
    timeout: int = 3600,
    *,
    command_trace: MutableSequence[tuple[str, ...]] | None = None,
) -> tuple[int, str]:
    """Run one bounded gate subprocess and return ``(status, output)``.

    The caller owns its trace list because aggregate gates intentionally keep
    separate command histories. The execution policy itself is shared:
    bounded test/build parallelism, complete stdout/stderr capture, and an
    optional append-only trace file for evidence runs.
    """
    argv = tuple(str(part) for part in command)
    if command_trace is not None:
        command_trace.append(argv)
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
