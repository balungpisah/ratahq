#!/usr/bin/env python3
"""Destructive metadata tests for the standing-successor review verifier."""

from __future__ import annotations

import copy
import json
import subprocess
import tempfile
from pathlib import Path


repo = Path(__file__).resolve().parent.parent
checker = repo / "scripts/check_standing_successor_review.py"
source = json.loads((repo / "standing-successor-review-evidence.json").read_text(encoding="utf-8"))


def verify(payload: dict[str, object], should_pass: bool) -> None:
    with tempfile.NamedTemporaryFile(mode="w", suffix=".json", encoding="utf-8") as handle:
        json.dump(payload, handle)
        handle.flush()
        result = subprocess.run(["python3", str(checker), handle.name], cwd=repo, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
    if (result.returncode == 0) != should_pass:
        raise AssertionError(result.stdout.decode() + result.stderr.decode())


verify(source, True)
mutations: list[dict[str, object]] = []
for field, value in (
    ("report_sha256", "0" * 64),
    ("report_line_count", 194),
    ("verdict", "Ready for held-out execution"),
    ("blockers", 5),
    ("held_out_execution_authorized", True),
    ("production_authorized", True),
    ("review_artifact_commit", source["reviewed_commit"]),
    ("reconciliation_commit", source["review_artifact_commit"]),
):
    mutated = copy.deepcopy(source)
    mutated[field] = value
    mutations.append(mutated)
mutated = copy.deepcopy(source)
mutated["finding_ids"][0], mutated["finding_ids"][1] = mutated["finding_ids"][1], mutated["finding_ids"][0]
mutations.append(mutated)
mutated = copy.deepcopy(source)
mutated["unresolved_majors"] = []
mutations.append(mutated)
for mutation in mutations:
    verify(mutation, False)

print(f"STANDING_SUCCESSOR_REVIEW_CHECK_TESTS_OK {len(mutations)} mutations")
