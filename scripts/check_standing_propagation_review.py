#!/usr/bin/env python3
"""Verify immutable Stage 11 cold-review evidence and full reconciliation.

Minor and Note counts are intentionally not hardcoded. The tracked report,
evidence metadata, stable finding headings, and reconciliation must agree.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path


EXPECTED_KEYS = {
    "reviewed_commit", "reconciliation_commit", "temporary_report_path",
    "report_path", "report_sha256", "report_line_count",
    "reconciliation_path", "verdict", "blockers", "majors", "minors",
    "notes", "unresolved_blockers", "unresolved_majors", "finding_ids",
    "reviewed_at", "reviewer",
}
FINDING_ID = re.compile(r"^SP-(BLK|MAJ|MIN|NOTE)-[0-9]{2,}$")
FINDING_HEADING = re.compile(
    r"(?m)^(#### (SP-(BLK|MAJ|MIN|NOTE)-[0-9]{2,}) — \S(?:.*\S)?)\s*$"
)
ANY_SP_HEADING = re.compile(r"(?m)^[ \t]{0,3}(#{1,})[ \t]+(SP-[^\r\n]*?)[ \t]*$")
COUNT_DECLARATION = re.compile(
    r"(?m)^Finding counts: \*\*(\d+) Blocker, (\d+) Major, "
    r"(\d+) Minor, (\d+) Note\*\*\.$"
)
ID_SEVERITY = {
    "BLK": "blockers", "MAJ": "majors", "MIN": "minors", "NOTE": "notes",
}


def git(repo: Path, *args: str) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run(
        ["git", *args], cwd=repo, stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL, check=False,
    )


def tracked_repo_file(
    repo: Path, value: object, label: str, errors: list[str]
) -> tuple[Path | None, str | None]:
    if not isinstance(value, str) or not value:
        errors.append(f"{label} must be a nonempty repository-relative path")
        return None, None
    candidate = Path(value)
    if candidate.is_absolute():
        errors.append(f"{label} must be repository-relative")
        return None, None
    path = (repo / candidate).resolve()
    try:
        relative = path.relative_to(repo.resolve()).as_posix()
    except ValueError:
        errors.append(f"{label} must stay inside the repository")
        return None, None
    if not path.is_file():
        errors.append(f"{label} does not exist")
        return None, relative
    if git(repo, "ls-files", "--error-unmatch", relative).returncode:
        errors.append(f"{label} is not tracked")
    return path, relative


def validate_counts(data: dict[str, object], errors: list[str]) -> None:
    for field in ("blockers", "majors", "minors", "notes"):
        value = data.get(field)
        if not isinstance(value, int) or isinstance(value, bool) or value < 0:
            errors.append(f"{field} must be a nonnegative integer")
    if data.get("blockers") != 0:
        errors.append("blockers must equal 0")
    if data.get("majors") != 0:
        errors.append("majors must equal 0")
    if data.get("unresolved_blockers") != []:
        errors.append("unresolved_blockers must be an empty list")
    if data.get("unresolved_majors") != []:
        errors.append("unresolved_majors must be an empty list")


def validate_report(
    data: dict[str, object], text: str, reviewed_commit: str, errors: list[str]
) -> list[str]:
    verdict = data.get("verdict")
    if not isinstance(verdict, str) or not verdict.strip():
        errors.append("verdict must be a nonempty string")
        verdict = ""
    elif not verdict.startswith("Ready"):
        errors.append("verdict must be a Ready disposition")

    malformed: list[str] = []
    for match in ANY_SP_HEADING.finditer(text):
        depth = len(match.group(1))
        heading_text = match.group(2).strip()
        if depth != 4 or not re.fullmatch(
            r"SP-(?:BLK|MAJ|MIN|NOTE)-[0-9]{2,} — \S(?:.*\S)?", heading_text
        ):
            malformed.append(match.group(0).strip())
    if malformed:
        errors.append("report contains malformed SP finding headings: " + "; ".join(malformed))

    matches = list(FINDING_HEADING.finditer(text))
    report_ids = [match.group(2) for match in matches]
    evidence_ids = data.get("finding_ids")
    if not isinstance(evidence_ids, list) or any(
        not isinstance(value, str) or not FINDING_ID.fullmatch(value)
        for value in evidence_ids
    ):
        errors.append("finding_ids must be a list of stable SP finding IDs")
        evidence_ids = []
    if len(evidence_ids) != len(set(evidence_ids)):
        errors.append("finding_ids contains duplicates")
    if report_ids != evidence_ids:
        errors.append("finding_ids must exactly match report heading order")
    if len(report_ids) != len(set(report_ids)):
        errors.append("review report contains duplicate finding headings")

    derived = {field: 0 for field in ("blockers", "majors", "minors", "notes")}
    for finding_id in report_ids:
        derived[ID_SEVERITY[finding_id.split("-")[1]]] += 1
    for field, count in derived.items():
        if data.get(field) != count:
            errors.append(f"{field}={data.get(field)!r} does not match {count} finding headings")

    declarations = list(COUNT_DECLARATION.finditer(text))
    expected_count_line = (
        f"Finding counts: **{data.get('blockers')} Blocker, {data.get('majors')} Major, "
        f"{data.get('minors')} Minor, {data.get('notes')} Note**."
    )
    raw_count_lines = re.findall(r"(?m)^Finding counts:[^\r\n]*$", text)
    if len(declarations) != 1 or raw_count_lines != [expected_count_line]:
        errors.append("report must contain exactly one literal canonical Finding counts line")
    else:
        report_counts = tuple(int(declarations[0].group(i)) for i in range(1, 5))
        evidence_counts = tuple(data.get(field) for field in ("blockers", "majors", "minors", "notes"))
        if report_counts != evidence_counts:
            errors.append("report Finding counts do not match evidence")

    expected_verdict = f"Final verdict: **{verdict}**"
    verdict_lines = re.findall(r"(?m)^Final verdict:[^\r\n]*$", text)
    if verdict_lines != [expected_verdict]:
        errors.append("report must contain exactly one Final verdict line equal to evidence")
    if reviewed_commit and reviewed_commit not in text:
        errors.append("review report does not name the full reviewed commit")
    if re.findall(r"(?m)^Unresolved Blocker IDs:[^\r\n]*$", text) != [
        "Unresolved Blocker IDs: none"
    ]:
        errors.append("report must contain exactly `Unresolved Blocker IDs: none`")
    if re.findall(r"(?m)^Unresolved Major IDs:[^\r\n]*$", text) != [
        "Unresolved Major IDs: none"
    ]:
        errors.append("report must contain exactly `Unresolved Major IDs: none`")
    return report_ids


def validate_reconciliation(
    data: dict[str, object], text: str, report_ids: list[str], errors: list[str]
) -> None:
    rows = re.findall(r"(?m)^\| (SP-(?:BLK|MAJ|MIN|NOTE)-[0-9]{2,}) \|", text)
    if rows != report_ids:
        errors.append("reconciliation rows must disposition every report finding exactly once in report order")
    if not report_ids and "No findings required reconciliation." not in text:
        errors.append("zero-finding reconciliation must state `No findings required reconciliation.`")
    expected_phrases = (
        str(data.get("reviewed_commit", "")),
        str(data.get("reconciliation_commit", "")),
        str(data.get("report_sha256", "")),
        f"{data.get('report_line_count')} lines",
        str(data.get("verdict", "")),
        f"{data.get('blockers')} Blocker, {data.get('majors')} Major, "
        f"{data.get('minors')} Minor, {data.get('notes')} Note",
        "zero unresolved Blockers and zero unresolved Majors",
    )
    for phrase in expected_phrases:
        if phrase not in text:
            errors.append(f"reconciliation lacks exact review evidence: {phrase}")


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("evidence", type=Path)
    args = parser.parse_args()
    repo = Path(__file__).resolve().parent.parent
    errors: list[str] = []

    evidence_path = args.evidence.resolve()
    try:
        data = json.loads(evidence_path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as exc:
        print(f"ERROR: cannot read standing-propagation review evidence: {exc}", file=sys.stderr)
        return 1
    if not isinstance(data, dict):
        print("ERROR: review evidence root must be an object", file=sys.stderr)
        return 1
    if set(data) != EXPECTED_KEYS:
        missing = sorted(EXPECTED_KEYS - set(data))
        extra = sorted(set(data) - EXPECTED_KEYS)
        if missing:
            errors.append("evidence lacks keys: " + ", ".join(missing))
        if extra:
            errors.append("evidence has unknown keys: " + ", ".join(extra))

    try:
        evidence_relative = evidence_path.relative_to(repo.resolve()).as_posix()
    except ValueError:
        errors.append("review evidence file must stay inside the repository")
    else:
        if git(repo, "ls-files", "--error-unmatch", evidence_relative).returncode:
            errors.append("review evidence file is not tracked")

    reviewed = str(data.get("reviewed_commit", ""))
    reconciled = str(data.get("reconciliation_commit", ""))
    for field, commit in (("reviewed_commit", reviewed), ("reconciliation_commit", reconciled)):
        if not re.fullmatch(r"[0-9a-f]{40}", commit):
            errors.append(f"{field} must be a full lowercase Git commit ID")
        elif git(repo, "cat-file", "-e", f"{commit}^{{commit}}").returncode:
            errors.append(f"{field} does not resolve to a commit")
    if re.fullmatch(r"[0-9a-f]{40}", reviewed) and re.fullmatch(r"[0-9a-f]{40}", reconciled):
        if git(repo, "merge-base", "--is-ancestor", reviewed, reconciled).returncode:
            errors.append("reviewed_commit is not an ancestor of reconciliation_commit")
        if git(repo, "merge-base", "--is-ancestor", reconciled, "HEAD").returncode:
            errors.append("reconciliation_commit is not an ancestor of current HEAD")

    temporary_value = data.get("temporary_report_path")
    if not isinstance(temporary_value, str) or not temporary_value:
        errors.append("temporary_report_path must be a nonempty absolute Markdown path")
    else:
        temporary = Path(temporary_value)
        if not temporary.is_absolute() or temporary.suffix.casefold() != ".md":
            errors.append("temporary_report_path must be an absolute Markdown path")
        else:
            try:
                temporary.resolve().relative_to(repo.resolve())
            except ValueError:
                pass
            else:
                errors.append("temporary_report_path must be outside the repository")

    report_path, _ = tracked_repo_file(repo, data.get("report_path"), "report_path", errors)
    reconciliation_path, _ = tracked_repo_file(
        repo, data.get("reconciliation_path"), "reconciliation_path", errors
    )
    validate_counts(data, errors)
    if not isinstance(data.get("report_line_count"), int) or isinstance(data.get("report_line_count"), bool) or data.get("report_line_count", 0) <= 0:
        errors.append("report_line_count must be a positive integer")
    if not re.fullmatch(r"[0-9a-f]{64}", str(data.get("report_sha256", ""))):
        errors.append("report_sha256 must be a lowercase SHA-256 digest")

    report_ids: list[str] = []
    if report_path is not None:
        payload = report_path.read_bytes()
        try:
            report_text = payload.decode("utf-8")
        except UnicodeDecodeError as exc:
            errors.append(f"review report is not UTF-8: {exc}")
            report_text = ""
        if hashlib.sha256(payload).hexdigest() != data.get("report_sha256"):
            errors.append("review report SHA-256 does not match evidence")
        if len(report_text.splitlines()) != data.get("report_line_count"):
            errors.append("review report line count does not match evidence")
        if report_text:
            report_ids = validate_report(data, report_text, reviewed, errors)
        temporary = Path(str(temporary_value)) if isinstance(temporary_value, str) else None
        if temporary is not None and temporary.is_file() and temporary.read_bytes() != payload:
            errors.append("tracked report is not verbatim-identical to the retained temporary report")

    if reconciliation_path is not None:
        try:
            reconciliation_text = reconciliation_path.read_text(encoding="utf-8")
        except (OSError, UnicodeError) as exc:
            errors.append(f"reconciliation is unreadable UTF-8: {exc}")
        else:
            validate_reconciliation(data, reconciliation_text, report_ids, errors)

    if not isinstance(data.get("reviewer"), str) or not str(data.get("reviewer", "")).strip():
        errors.append("reviewer must be nonempty")
    if not re.fullmatch(r"\d{4}-\d{2}-\d{2}(?:T[^\s]+)?", str(data.get("reviewed_at", ""))):
        errors.append("reviewed_at must start with an ISO date")

    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1
    print("STANDING PROPAGATION REVIEW: verified")
    print(f"REVIEWED COMMIT: {reviewed}")
    print(f"RECONCILIATION COMMIT: {reconciled}")
    print(f"REVIEW VERDICT: {data.get('verdict')}")
    print("REVIEW BLOCKERS: 0")
    print("REVIEW MAJORS: 0")
    print(f"REVIEW MINORS: {data.get('minors')}")
    print(f"REVIEW NOTES: {data.get('notes')}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
