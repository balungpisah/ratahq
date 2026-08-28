#!/usr/bin/env python3
"""Verify the immutable rejected standing-successor cold-review evidence."""

from __future__ import annotations

import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path


EXPECTED_KEYS = {
    "reviewed_commit", "freeze_commit", "review_artifact_commit",
    "reconciliation_commit", "report_path", "report_sha256",
    "report_line_count", "reconciliation_path", "verdict", "blockers",
    "majors", "minors", "notes", "unresolved_blockers",
    "unresolved_majors", "finding_ids", "held_out_execution_authorized",
    "production_authorized", "reviewed_at", "reviewer",
}
ID_RE = re.compile(r"^SCR-(BLK|MAJ|MIN|NOTE)-[0-9]{2}$")
HEADING_RE = re.compile(r"(?m)^#### (SCR-(BLK|MAJ|MIN|NOTE)-[0-9]{2}) — .+$")
SEVERITY_FIELD = {"BLK": "blockers", "MAJ": "majors", "MIN": "minors", "NOTE": "notes"}


def git(repo: Path, *args: str) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run(
        ["git", *args], cwd=repo, stdout=subprocess.PIPE,
        stderr=subprocess.PIPE, check=False,
    )


def repo_file(repo: Path, value: object, label: str, errors: list[str]) -> tuple[Path | None, str]:
    if not isinstance(value, str) or not value or Path(value).is_absolute():
        errors.append(f"{label} must be a nonempty repository-relative path")
        return None, ""
    path = (repo / value).resolve()
    try:
        relative = path.relative_to(repo.resolve()).as_posix()
    except ValueError:
        errors.append(f"{label} escapes repository")
        return None, ""
    if not path.is_file():
        errors.append(f"{label} does not exist")
        return None, relative
    return path, relative


def main() -> int:
    repo = Path(__file__).resolve().parent.parent
    evidence_path = Path(sys.argv[1]).resolve() if len(sys.argv) == 2 else repo / "standing-successor-review-evidence.json"
    errors: list[str] = []
    try:
        data = json.loads(evidence_path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as exc:
        print(f"ERROR: cannot read review evidence: {exc}", file=sys.stderr)
        return 1
    if not isinstance(data, dict):
        print("ERROR: review evidence must be an object", file=sys.stderr)
        return 1
    if set(data) != EXPECTED_KEYS:
        errors.append(f"evidence keys differ: missing={sorted(EXPECTED_KEYS - set(data))} extra={sorted(set(data) - EXPECTED_KEYS)}")

    commits = ["reviewed_commit", "freeze_commit", "review_artifact_commit", "reconciliation_commit"]
    for field in commits:
        value = data.get(field)
        if not isinstance(value, str) or not re.fullmatch(r"[0-9a-f]{40}", value):
            errors.append(f"{field} must be a full lowercase Git commit")
        elif git(repo, "cat-file", "-e", f"{value}^{{commit}}").returncode:
            errors.append(f"{field} does not resolve")
    ancestry = [("freeze_commit", "reviewed_commit"), ("reviewed_commit", "review_artifact_commit"), ("review_artifact_commit", "reconciliation_commit")]
    for older, newer in ancestry:
        if isinstance(data.get(older), str) and isinstance(data.get(newer), str) and git(repo, "merge-base", "--is-ancestor", data[older], data[newer]).returncode:
            errors.append(f"{older} must be an ancestor of {newer}")

    report_path, report_rel = repo_file(repo, data.get("report_path"), "report_path", errors)
    reconciliation_path, reconciliation_rel = repo_file(repo, data.get("reconciliation_path"), "reconciliation_path", errors)
    report_ids: list[str] = []
    if report_path is not None:
        report_bytes = report_path.read_bytes()
        report_text = report_bytes.decode("utf-8")
        if hashlib.sha256(report_bytes).hexdigest() != data.get("report_sha256"):
            errors.append("report SHA-256 differs")
        if len(report_text.splitlines()) != data.get("report_line_count"):
            errors.append("report line count differs")
        frozen = git(repo, "show", f"{data.get('review_artifact_commit')}:{report_rel}")
        if frozen.returncode or frozen.stdout != report_bytes:
            errors.append("report bytes differ from review_artifact_commit")
        report_ids = [match.group(1) for match in HEADING_RE.finditer(report_text)]
        if report_ids != data.get("finding_ids"):
            errors.append("finding_ids differ from ordered report headings")
        expected_count_line = f"Finding counts: **{data.get('blockers')} Blocker, {data.get('majors')} Major, {data.get('minors')} Minor, {data.get('notes')} Note**."
        if report_text.count(expected_count_line) != 1:
            errors.append("canonical finding-count declaration differs")
        verdict_line = f"Final verdict: **{data.get('verdict')}**"
        if report_text.count(verdict_line) != 1:
            errors.append("canonical verdict declaration differs")
        for commit_field in ("reviewed_commit", "freeze_commit"):
            if str(data.get(commit_field)) not in report_text:
                errors.append(f"report lacks {commit_field}")

    finding_ids = data.get("finding_ids")
    if not isinstance(finding_ids, list) or any(not isinstance(item, str) or not ID_RE.fullmatch(item) for item in finding_ids):
        errors.append("finding_ids must contain stable SCR IDs")
        finding_ids = []
    if len(finding_ids) != len(set(finding_ids)):
        errors.append("finding_ids contain duplicates")
    derived = {field: 0 for field in ("blockers", "majors", "minors", "notes")}
    for finding_id in finding_ids:
        derived[SEVERITY_FIELD[finding_id.split("-")[1]]] += 1
    for field, value in derived.items():
        if data.get(field) != value:
            errors.append(f"{field} does not match finding IDs")
    blockers = [item for item in finding_ids if item.startswith("SCR-BLK-")]
    majors = [item for item in finding_ids if item.startswith("SCR-MAJ-")]
    if data.get("unresolved_blockers") != blockers:
        errors.append("unresolved_blockers must equal all Blocker IDs")
    if data.get("unresolved_majors") != majors:
        errors.append("unresolved_majors must equal all Major IDs")
    if data.get("verdict") != "Not ready for held-out execution":
        errors.append("verdict must preserve rejection")
    if data.get("held_out_execution_authorized") is not False or data.get("production_authorized") is not False:
        errors.append("execution and production must remain unauthorized")

    if reconciliation_path is not None:
        reconciliation_bytes = reconciliation_path.read_bytes()
        frozen = git(repo, "show", f"{data.get('reconciliation_commit')}:{reconciliation_rel}")
        if frozen.returncode or frozen.stdout != reconciliation_bytes:
            errors.append("reconciliation bytes differ from reconciliation_commit")
        text = reconciliation_bytes.decode("utf-8")
        rows = re.findall(r"(?m)^\| (SCR-(?:BLK|MAJ|MIN|NOTE)-[0-9]{2}) \|", text)
        if rows != finding_ids:
            errors.append("reconciliation rows differ from ordered findings")
        for phrase in (str(data.get("reviewed_commit")), str(data.get("report_sha256")), "No held-out execution is authorized"):
            if phrase not in text:
                errors.append(f"reconciliation lacks: {phrase}")

    fixture = repo / "experiments/standing-propagation-oracle/fixtures/falsification-pilot-v2.preregistration.json"
    try:
        fixture_data = json.loads(fixture.read_text(encoding="utf-8"))
        if fixture_data.get("result_artifact") is not None:
            errors.append("successor fixture unexpectedly binds a result artifact")
    except (OSError, json.JSONDecodeError) as exc:
        errors.append(f"cannot verify successor fixture: {exc}")
    report_glob = list((repo / "experiments/standing-propagation-oracle/fixtures").glob("*pilot-v2*report*"))
    if report_glob:
        errors.append("successor report artifact exists")

    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1
    print("STANDING SUCCESSOR REVIEW: verified rejection")
    print(f"FINDINGS: {data['blockers']} Blocker, {data['majors']} Major, {data['minors']} Minor, {data['notes']} Note")
    print("HELD-OUT EXECUTION: unauthorized")
    print("PRODUCTION: unauthorized")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
