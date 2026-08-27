#!/usr/bin/env python3
"""Verify immutable evidence for the human final-review gate.

This proves artifact identity and declared verdict fields. It does not decide
whether the reviewer's reasoning is correct; that remains the human G19 gate.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("evidence", type=Path)
    args = parser.parse_args()
    repo = Path(__file__).resolve().parent.parent
    errors: list[str] = []

    try:
        data = json.loads(args.evidence.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as exc:
        print(f"ERROR: cannot read review evidence: {exc}", file=sys.stderr)
        return 1

    required = {
        "baseline_commit", "report_path", "report_sha256", "verdict",
        "blockers", "unresolved_majors", "reviewed_at", "reviewer",
    }
    missing = sorted(required - data.keys())
    if missing:
        errors.append(f"missing review-evidence fields: {', '.join(missing)}")

    baseline = str(data.get("baseline_commit", ""))
    if not re.fullmatch(r"[0-9a-f]{40}", baseline):
        errors.append("baseline_commit must be a full lowercase Git object id")
    else:
        result = subprocess.run(
            ["git", "cat-file", "-e", f"{baseline}^{{commit}}"],
            cwd=repo,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
        )
        if result.returncode != 0:
            errors.append("baseline_commit does not resolve to a commit")
        else:
            ancestor = subprocess.run(
                ["git", "merge-base", "--is-ancestor", baseline, "HEAD"],
                cwd=repo,
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
                check=False,
            )
            if ancestor.returncode != 0:
                errors.append("baseline_commit is not an ancestor of current HEAD")

    report_value = str(data.get("report_path", ""))
    report = (repo / report_value).resolve()
    try:
        report.relative_to(repo.resolve())
    except ValueError:
        errors.append("report_path must stay inside the repository")
    if not report.is_file():
        errors.append("review report does not exist")
        report_text = ""
    else:
        payload = report.read_bytes()
        digest = hashlib.sha256(payload).hexdigest()
        if digest != data.get("report_sha256"):
            errors.append("review report SHA-256 does not match evidence")
        report_text = payload.decode("utf-8")
        tracked = subprocess.run(
            ["git", "ls-files", "--error-unmatch", report_value],
            cwd=repo,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
        )
        if tracked.returncode != 0:
            errors.append("review report is not tracked in the repository")

    verdict = str(data.get("verdict", ""))
    if verdict not in {"Ready", "Ready with bounded nonblocking architecture/research gates"}:
        errors.append("verdict is not architecture-entry ready")
    if data.get("blockers") != 0:
        errors.append("blockers must equal 0")
    unresolved_majors = data.get("unresolved_majors")
    if not isinstance(unresolved_majors, list) or not all(isinstance(item, str) and item.strip() for item in unresolved_majors):
        errors.append("unresolved_majors must be a list")
    elif verdict == "Ready" and unresolved_majors:
        errors.append("plain Ready verdict cannot declare unresolved majors")
    if report_text and verdict.lower() not in report_text.lower():
        errors.append("declared verdict does not appear in report")
    if report_text and baseline not in report_text:
        errors.append("review report does not name the exact reviewed baseline commit")
    if report_text and not re.search(r"(?im)^.*blocker.*\b0\b|\bno (?:unresolved )?blockers\b", report_text):
        errors.append("report does not explicitly state zero/no blockers")
    if report_text and isinstance(unresolved_majors, list):
        for item in unresolved_majors:
            if isinstance(item, str) and item.strip() and item.lower() not in report_text.lower():
                errors.append(f"unresolved major is absent from report: {item}")

    if not isinstance(data.get("reviewer"), str) or not data.get("reviewer", "").strip():
        errors.append("reviewer must be a non-empty string")
    if not re.fullmatch(r"\d{4}-\d{2}-\d{2}(?:T[^\s]+)?", str(data.get("reviewed_at", ""))):
        errors.append("reviewed_at must start with an ISO date")

    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1
    print("FINAL REVIEW ARTIFACT: verified")
    print(f"REVIEWED BASELINE: {baseline}")
    print(f"REVIEW VERDICT: {verdict}")
    print("REVIEW BLOCKERS: 0")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
