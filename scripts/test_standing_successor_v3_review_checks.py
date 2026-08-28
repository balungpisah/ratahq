#!/usr/bin/env python3
"""Mutation tests for the standing-successor v3 review verifier."""

from __future__ import annotations

import copy
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path


REPO = Path(__file__).resolve().parent.parent
CHECKER = REPO / "scripts/check_standing_successor_v3_review.py"
EVIDENCE = REPO / "standing-successor-v3-review-evidence.json"
SOURCE = json.loads(EVIDENCE.read_text(encoding="utf-8"))


def run(payload: dict[str, object], repo: Path = REPO) -> subprocess.CompletedProcess[bytes]:
    with tempfile.NamedTemporaryFile(mode="w", suffix=".json", encoding="utf-8") as handle:
        json.dump(payload, handle)
        handle.flush()
        return subprocess.run(
            ["python3", str(CHECKER), handle.name, str(repo)], cwd=REPO,
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False,
        )


def require(payload: dict[str, object], should_pass: bool, repo: Path = REPO) -> None:
    result = run(payload, repo)
    if (result.returncode == 0) != should_pass:
        raise AssertionError(result.stdout.decode() + result.stderr.decode())


require(SOURCE, True)
mutations: list[dict[str, object]] = []
for field, value in (
    ("reviewed_commit", "0" * 40),
    ("v3_preregistration_freeze_commit", SOURCE["reviewed_commit"]),
    ("review_artifact_commit", SOURCE["reviewed_commit"]),
    ("verdict", "Ready for held-out execution"),
    ("review_authority", "self-review"),
    ("held_out_execution_authorized", True),
    ("production_authorized", True),
    ("seed_revealed", True),
    ("seed_revealed", 0),
    ("blockers", 5),
    ("majors", 3),
    ("minors", 0),
    ("notes", 3),
    ("fixture_sha256", "0" * 64),
):
    mutated = copy.deepcopy(SOURCE)
    mutated[field] = value
    mutations.append(mutated)

for index, field, value in (
    (0, "path", SOURCE["reports"][1]["path"]),
    (1, "sha256", "0" * 64),
    (2, "line_count", 30),
    (0, "role", "author"),
):
    mutated = copy.deepcopy(SOURCE)
    mutated["reports"][index][field] = value
    mutations.append(mutated)

mutated = copy.deepcopy(SOURCE)
mutated["finding_ids"][0], mutated["finding_ids"][1] = (
    mutated["finding_ids"][1], mutated["finding_ids"][0]
)
mutations.append(mutated)
mutated = copy.deepcopy(SOURCE)
mutated["finding_ids"] = mutated["finding_ids"][:-1]
mutations.append(mutated)

for mutation in mutations:
    require(mutation, False)

with tempfile.TemporaryDirectory() as temporary:
    copied_repo = Path(temporary) / "repo"
    copied_repo.mkdir()
    git_entry = REPO / ".git"
    os.symlink(git_entry.resolve(), copied_repo / ".git", target_is_directory=git_entry.is_dir())
    required_paths = [
        *(item["path"] for item in SOURCE["reports"]),
        SOURCE["reconciliation_path"],
        SOURCE["fixture_path"],
    ]
    for relative in required_paths:
        destination = copied_repo / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(REPO / relative, destination)
    report = copied_repo / SOURCE["reports"][0]["path"]
    report.write_bytes(report.read_bytes() + b"\nmutated\n")
    require(SOURCE, False, copied_repo)

print(f"STANDING_SUCCESSOR_V3_REVIEW_CHECK_TESTS_OK {len(mutations) + 1} mutations")
