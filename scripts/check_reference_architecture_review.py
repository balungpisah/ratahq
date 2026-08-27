#!/usr/bin/env python3
"""Verify immutable evidence for the reference-architecture review gate."""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path


ALLOWED_VERDICTS = {
    "Ready for technology-selection planning",
    "Ready for technology-selection planning with bounded nonblocking research/validation gates",
}


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("evidence", type=Path)
    args = parser.parse_args()
    repo = Path(__file__).resolve().parent.parent
    errors: list[str] = []
    try:
        data = json.loads(args.evidence.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as exc:
        print(f"ERROR: cannot read reference-architecture review evidence: {exc}", file=sys.stderr)
        return 1

    required = {
        "baseline_commit", "report_path", "report_sha256", "report_line_count",
        "verdict", "blockers", "majors", "minors", "notes",
        "unresolved_majors", "reviewed_at", "reviewer",
    }
    missing = sorted(required - data.keys())
    if missing:
        errors.append(f"missing review-evidence fields: {', '.join(missing)}")

    baseline = str(data.get("baseline_commit", ""))
    if not re.fullmatch(r"[0-9a-f]{40}", baseline):
        errors.append("baseline_commit must be a full lowercase Git object id")
    else:
        exists = subprocess.run(
            ["git", "cat-file", "-e", f"{baseline}^{{commit}}"], cwd=repo,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False,
        )
        if exists.returncode:
            errors.append("baseline_commit does not resolve to a commit")
        elif subprocess.run(
            ["git", "merge-base", "--is-ancestor", baseline, "HEAD"], cwd=repo,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False,
        ).returncode:
            errors.append("baseline_commit is not an ancestor of current HEAD")

    report_value = str(data.get("report_path", ""))
    report = (repo / report_value).resolve()
    try:
        report.relative_to(repo.resolve())
    except ValueError:
        errors.append("report_path must stay inside the repository")
    report_text = ""
    if not report.is_file():
        errors.append("review report does not exist")
    else:
        payload = report.read_bytes()
        try:
            report_text = payload.decode("utf-8")
        except UnicodeDecodeError as exc:
            errors.append(f"review report is not UTF-8: {exc}")
        if hashlib.sha256(payload).hexdigest() != data.get("report_sha256"):
            errors.append("review report SHA-256 does not match evidence")
        if len(report_text.splitlines()) != data.get("report_line_count"):
            errors.append("review report line count does not match evidence")
        if subprocess.run(
            ["git", "ls-files", "--error-unmatch", report_value], cwd=repo,
            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, check=False,
        ).returncode:
            errors.append("review report is not tracked")

    verdict = str(data.get("verdict", ""))
    if verdict not in ALLOWED_VERDICTS:
        errors.append("verdict is not technology-selection-planning ready")
    for severity in ("blockers", "majors", "minors", "notes"):
        value = data.get(severity)
        if not isinstance(value, int) or isinstance(value, bool) or value < 0:
            errors.append(f"{severity} must be a nonnegative integer")
    if data.get("blockers") != 0:
        errors.append("blockers must equal 0")
    if data.get("majors") != 0:
        errors.append("majors must equal 0 for technology-selection planning entry")
    majors = data.get("unresolved_majors")
    if not isinstance(majors, list) or any(not isinstance(item, str) or not item.strip() for item in majors):
        errors.append("unresolved_majors must be a list of nonempty strings")
    if report_text and verdict.lower() not in report_text.lower():
        errors.append("declared verdict does not appear in report")
    if report_text and baseline not in report_text:
        errors.append("review does not name the exact baseline")
    if report_text and not re.search(r"(?im)^.*blocker.*\b0\b|\bno (?:unresolved )?blockers\b", report_text):
        errors.append("review does not explicitly state zero/no blockers")
    if report_text and not re.search(r"(?im)^.*major.*\b0\b|\bno (?:unresolved )?majors\b", report_text):
        errors.append("review does not explicitly state zero/no majors")
    if report_text:
        for field, label in (("minors", "minor"), ("notes", "note")):
            value = data.get(field)
            if isinstance(value, int) and not re.search(
                rf"(?im)^.*{label}.*\b{value}\b|\b{value}\s+{label}s?\b", report_text
            ):
                errors.append(f"review does not state declared {field} count: {value}")
    if isinstance(majors, list):
        for major in majors:
            if isinstance(major, str) and major.strip() and major.lower() not in report_text.lower():
                errors.append(f"unresolved major absent from report: {major}")
    if not isinstance(data.get("reviewer"), str) or not data.get("reviewer", "").strip():
        errors.append("reviewer must be nonempty")
    if not re.fullmatch(r"\d{4}-\d{2}-\d{2}(?:T[^\s]+)?", str(data.get("reviewed_at", ""))):
        errors.append("reviewed_at must start with an ISO date")

    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1
    print("REFERENCE ARCHITECTURE REVIEW: verified")
    print(f"REVIEWED BASELINE: {baseline}")
    print(f"REVIEW VERDICT: {verdict}")
    print("REVIEW BLOCKERS: 0")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
