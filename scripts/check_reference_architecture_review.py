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

SEVERITY_FIELDS = {
    "Blocker": "blockers",
    "Major": "majors",
    "Minor": "minors",
    "Note": "notes",
}
FINDING_ID = re.compile(r"^RA-(BLK|MAJ|MIN|NOTE)-[0-9]{2,}$")
FINDING_HEADING = re.compile(
    r"(?m)^(#### (RA-(BLK|MAJ|MIN|NOTE)-[0-9]{2,}) — .+?)\s*$"
)
ANY_RA_HEADING = re.compile(
    r"(?m)^[ \t]{0,3}(#{1,})[ \t]+(RA-[^\r\n]*?)[ \t]*$"
)
CANONICAL_RA_HEADING_TEXT = re.compile(
    r"^RA-(BLK|MAJ|MIN|NOTE)-[0-9]{2,} — \S(?:.*\S)?$"
)
SETEXT_RA_HEADING = re.compile(
    r"(?m)^[^\r\n]*RA-[^\r\n]*\r?\n[ \t]*(?:={3,}|-{3,})[ \t]*$"
)
HTML_RA_HEADING = re.compile(
    r"(?im)^[ \t]*<h([1-6])\b[^>]*>[^<\r\n]*RA-[^<\r\n]*</h\1>[ \t]*$"
)
COUNT_DECLARATION = re.compile(
    r"(?im)^Finding counts:\s*\*{0,2}(\d+)\s+Blockers?,\s*"
    r"(\d+)\s+Majors?,\s*(\d+)\s+Minors?,\s*(\d+)\s+Notes?\*{0,2}\.?\s*$"
)
ID_SEVERITY = {
    "BLK": "Blocker",
    "MAJ": "Major",
    "MIN": "Minor",
    "NOTE": "Note",
}


def validate_review_semantics(
    data: dict[str, object], report_text: str, baseline: str
) -> list[str]:
    """Validate the review claims that do not require filesystem or Git access."""
    errors: list[str] = []
    verdict = str(data.get("verdict", ""))
    if verdict not in ALLOWED_VERDICTS:
        errors.append("verdict is not technology-selection-planning ready")

    for severity in SEVERITY_FIELDS.values():
        value = data.get(severity)
        if not isinstance(value, int) or isinstance(value, bool) or value < 0:
            errors.append(f"{severity} must be a nonnegative integer")
    if data.get("blockers") != 0:
        errors.append("blockers must equal 0")
    if data.get("majors") != 0:
        errors.append("majors must equal 0 for technology-selection planning entry")

    unresolved = data.get("unresolved_majors")
    if not isinstance(unresolved, list) or any(
        not isinstance(item, str) or not item.strip() for item in unresolved
    ):
        errors.append("unresolved_majors must be a list of nonempty strings")
    elif unresolved:
        errors.append("unresolved_majors must be empty for technology-selection planning entry")
    if isinstance(unresolved, list):
        normalized_unresolved = [item.strip() for item in unresolved if isinstance(item, str)]
        if len(normalized_unresolved) != len(set(normalized_unresolved)):
            errors.append("unresolved_majors contains duplicate finding IDs")
        for finding_id in normalized_unresolved:
            if not re.fullmatch(r"RA-MAJ-[0-9]{2,}", finding_id):
                errors.append(f"unresolved major has invalid stable ID: {finding_id}")

    findings = data.get("findings")
    evidence_headings: list[str] = []
    evidence_ids: list[str] = []
    derived_counts = {field: 0 for field in SEVERITY_FIELDS.values()}
    if not isinstance(findings, list):
        errors.append("findings must be a list of stable-ID evidence objects")
    else:
        for index, finding in enumerate(findings):
            if not isinstance(finding, dict):
                errors.append(f"findings[{index}] must be an object")
                continue
            if set(finding) != {"id", "severity", "heading"}:
                errors.append(
                    f"findings[{index}] must contain exactly id, severity, and heading"
                )
                continue
            finding_id = finding.get("id")
            severity = finding.get("severity")
            heading = finding.get("heading")
            if not isinstance(finding_id, str) or not FINDING_ID.fullmatch(finding_id):
                errors.append(f"findings[{index}].id is not a stable RA finding ID")
                continue
            expected_severity = ID_SEVERITY[finding_id.split("-")[1]]
            if severity != expected_severity:
                errors.append(
                    f"finding {finding_id} severity must be {expected_severity}, got {severity!r}"
                )
            if not isinstance(heading, str) or not heading.startswith(f"#### {finding_id} — "):
                errors.append(f"finding {finding_id} does not preserve its exact report heading")
            else:
                evidence_headings.append(heading)
            evidence_ids.append(finding_id)
            derived_counts[SEVERITY_FIELDS[expected_severity]] += 1

        duplicate_ids = sorted(
            finding_id for finding_id in set(evidence_ids) if evidence_ids.count(finding_id) > 1
        )
        if duplicate_ids:
            errors.append(f"duplicate finding IDs in evidence: {', '.join(duplicate_ids)}")
        duplicate_headings = sorted(
            heading for heading in set(evidence_headings) if evidence_headings.count(heading) > 1
        )
        if duplicate_headings:
            errors.append("duplicate finding headings in evidence")

    for field, derived in derived_counts.items():
        if isinstance(data.get(field), int) and not isinstance(data.get(field), bool):
            if data[field] != derived:
                errors.append(
                    f"{field} total {data[field]} does not match {derived} stable finding IDs"
                )

    raw_ra_headings = list(ANY_RA_HEADING.finditer(report_text))
    for match in raw_ra_headings:
        depth = len(match.group(1))
        heading_text = match.group(2).strip()
        if depth != 4 or not CANONICAL_RA_HEADING_TEXT.fullmatch(heading_text):
            errors.append(
                "report contains malformed RA finding heading; expected "
                f"`#### RA-SEVERITY-NN — title`: {match.group(0).strip()}"
            )
    for match in SETEXT_RA_HEADING.finditer(report_text):
        errors.append(
            "report contains Setext RA finding heading; only canonical level-four "
            f"ATX headings are allowed: {match.group(0).splitlines()[0].strip()}"
        )
    for match in HTML_RA_HEADING.finditer(report_text):
        errors.append(
            "report contains HTML RA finding heading; only canonical level-four "
            f"ATX headings are allowed: {match.group(0).strip()}"
        )

    report_matches = list(FINDING_HEADING.finditer(report_text))
    report_headings = [match.group(1) for match in report_matches]
    report_ids = [match.group(2) for match in report_matches]
    duplicate_report_ids = sorted(
        finding_id for finding_id in set(report_ids) if report_ids.count(finding_id) > 1
    )
    if duplicate_report_ids:
        errors.append(f"duplicate finding headings in report: {', '.join(duplicate_report_ids)}")
    if sorted(report_headings) != sorted(evidence_headings):
        errors.append("evidence finding headings do not exactly match preserved report headings")

    count_declarations = list(COUNT_DECLARATION.finditer(report_text))
    if len(count_declarations) != 1:
        errors.append("report must contain exactly one canonical Finding counts declaration")
    else:
        declared_counts = {
            "blockers": int(count_declarations[0].group(1)),
            "majors": int(count_declarations[0].group(2)),
            "minors": int(count_declarations[0].group(3)),
            "notes": int(count_declarations[0].group(4)),
        }
        for field, declared in declared_counts.items():
            if data.get(field) != declared:
                errors.append(
                    f"report {field} total {declared} does not match evidence total {data.get(field)!r}"
                )
    raw_count_declarations = re.findall(
        r"(?im)^[ \t]*Finding counts:[^\r\n]*$", report_text
    )
    expected_count_declaration = (
        f"Finding counts: **{data.get('blockers')} Blocker, {data.get('majors')} Major, "
        f"{data.get('minors')} Minor, {data.get('notes')} Note**."
    )
    if raw_count_declarations != [expected_count_declaration]:
        errors.append("report must contain exactly one literal canonical Finding counts line")

    final_verdict_declarations = re.findall(
        r"(?im)^[ \t]*Final verdict:[^\r\n]*$", report_text
    )
    expected_final_verdict = f"Final verdict: **{verdict}**"
    if final_verdict_declarations != [expected_final_verdict]:
        errors.append("report must contain exactly one canonical Final verdict line equal to evidence")
    if report_text and baseline not in report_text:
        errors.append("review does not name the exact baseline")

    unresolved_declarations = re.findall(
        r"(?im)^[ \t]*(?:[-*][ \t]+)?Unresolved Majors?"
        r"(?: findings?)?(?: IDs?)?[ \t]*:[^\r\n]*$",
        report_text,
    )
    if unresolved_declarations != ["Unresolved Major IDs: none"]:
        errors.append("report must contain exactly the literal line `Unresolved Major IDs: none`")

    return errors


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
        "unresolved_majors", "findings", "reviewed_at", "reviewer",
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

    errors.extend(validate_review_semantics(data, report_text, baseline))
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
    print(f"REVIEW VERDICT: {data.get('verdict', '')}")
    print("REVIEW BLOCKERS: 0")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
