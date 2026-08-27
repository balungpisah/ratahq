#!/usr/bin/env python3
"""Verify immutable evidence for the identity/integration semantic-review gate."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path


EXPECTED_KEYS = {
    "reviewed_commit", "correction_commit", "report_path", "report_sha256",
    "report_line_count", "reconciliation_path", "verdict", "blockers", "majors",
    "minors", "notes", "unresolved_majors", "finding_ids", "reviewed_at", "reviewer",
}
EXPECTED_VERDICT = "Ready with bounded nonblocking corrections"
EXPECTED_IDS = ("E79-m1", "E79-m2", "E79-N1", "E79-N2", "E79-N3", "E79-N4", "E79-N5")


def git_ok(repo: Path, *args: str) -> bool:
    return subprocess.run(
        ["git", *args], cwd=repo, stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL, check=False,
    ).returncode == 0


def repository_file(repo: Path, value: object, label: str, errors: list[str]) -> Path | None:
    if not isinstance(value, str) or not value:
        errors.append(f"{label} must be a nonempty repository-relative path")
        return None
    path = (repo / value).resolve()
    try:
        path.relative_to(repo.resolve())
    except ValueError:
        errors.append(f"{label} must stay inside the repository")
        return None
    if not path.is_file():
        errors.append(f"{label} does not exist")
        return None
    if not git_ok(repo, "ls-files", "--error-unmatch", value):
        errors.append(f"{label} is not tracked")
    return path


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("evidence", type=Path)
    args = parser.parse_args()
    evidence_path = args.evidence.resolve()
    repo = Path(__file__).resolve().parent.parent
    errors: list[str] = []

    try:
        data = json.loads(evidence_path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as exc:
        print(f"ERROR: unreadable evidence: {exc}", file=sys.stderr)
        return 1
    if not isinstance(data, dict):
        print("ERROR: evidence root must be an object", file=sys.stderr)
        return 1
    if set(data) != EXPECTED_KEYS:
        missing = sorted(EXPECTED_KEYS - set(data))
        extra = sorted(set(data) - EXPECTED_KEYS)
        if missing:
            errors.append(f"evidence lacks keys: {', '.join(missing)}")
        if extra:
            errors.append(f"evidence has unknown keys: {', '.join(extra)}")

    reviewed = str(data.get("reviewed_commit", ""))
    correction = str(data.get("correction_commit", ""))
    for label, commit in (("reviewed_commit", reviewed), ("correction_commit", correction)):
        if not re.fullmatch(r"[0-9a-f]{40}", commit):
            errors.append(f"{label} must be a full lowercase Git object id")
        elif not git_ok(repo, "cat-file", "-e", f"{commit}^{{commit}}"):
            errors.append(f"{label} does not resolve to a commit")
    if re.fullmatch(r"[0-9a-f]{40}", reviewed) and re.fullmatch(r"[0-9a-f]{40}", correction):
        if not git_ok(repo, "merge-base", "--is-ancestor", reviewed, correction):
            errors.append("reviewed_commit is not an ancestor of correction_commit")
        if not git_ok(repo, "merge-base", "--is-ancestor", correction, "HEAD"):
            errors.append("correction_commit is not an ancestor of current HEAD")

    report_path = repository_file(repo, data.get("report_path"), "report_path", errors)
    reconciliation_path = repository_file(
        repo, data.get("reconciliation_path"), "reconciliation_path", errors
    )
    report_text = ""
    if report_path is not None:
        payload = report_path.read_bytes()
        try:
            report_text = payload.decode("utf-8")
        except UnicodeDecodeError:
            errors.append("review report is not UTF-8")
        if hashlib.sha256(payload).hexdigest() != data.get("report_sha256"):
            errors.append("review report SHA-256 does not match evidence")
        if len(report_text.splitlines()) != data.get("report_line_count"):
            errors.append("review report line count does not match evidence")

    expected_counts = {"blockers": 0, "majors": 0, "minors": 2, "notes": 5}
    for field, expected in expected_counts.items():
        value = data.get(field)
        if not isinstance(value, int) or isinstance(value, bool) or value != expected:
            errors.append(f"{field} must equal {expected}")
    if data.get("verdict") != EXPECTED_VERDICT:
        errors.append(f"verdict must equal {EXPECTED_VERDICT!r}")
    if data.get("unresolved_majors") != []:
        errors.append("unresolved_majors must be an empty list")
    if data.get("finding_ids") != list(EXPECTED_IDS):
        errors.append("finding_ids must list both Minors then all five Notes exactly once")
    if not isinstance(data.get("reviewer"), str) or not str(data.get("reviewer", "")).strip():
        errors.append("reviewer must be nonempty")
    if not re.fullmatch(r"\d{4}-\d{2}-\d{2}(?:T[^\s]+)?", str(data.get("reviewed_at", ""))):
        errors.append("reviewed_at must start with an ISO date")

    if report_text:
        required_report = (
            reviewed,
            "Exact verdict: **Ready with bounded nonblocking corrections**",
            "| Blocker | 0 |", "| Major | 0 |", "| Minor | 2 |",
            "| Note / explicit non-finding | 5 |",
        )
        for phrase in required_report:
            if phrase not in report_text:
                errors.append(f"review report lacks exact evidence: {phrase}")
        for finding_id in EXPECTED_IDS:
            count = len(re.findall(rf"^### {re.escape(finding_id)} —", report_text, re.MULTILINE))
            if count != 1:
                errors.append(f"review report must contain one heading for {finding_id}")

    if reconciliation_path is not None:
        reconciliation = reconciliation_path.read_text(encoding="utf-8")
        for phrase in (
            "448 lines", str(data.get("report_sha256", "")), EXPECTED_VERDICT,
            "0 Blockers, 0 Majors, 2 Minors and 5 Notes",
        ):
            if phrase not in reconciliation:
                errors.append(f"reconciliation lacks exact evidence: {phrase}")
        for finding_id in EXPECTED_IDS:
            if reconciliation.count(f"| {finding_id} |") != 1:
                errors.append(f"reconciliation must disposition {finding_id} exactly once")

    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1
    print("INTEGRATION PROTOCOL REPAIR REVIEW: verified")
    print(f"REVIEWED COMMIT: {reviewed}")
    print(f"CORRECTION COMMIT: {correction}")
    print(f"REVIEW VERDICT: {EXPECTED_VERDICT}")
    print("REVIEW BLOCKERS: 0")
    print("REVIEW MAJORS: 0")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
