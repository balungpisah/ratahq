#!/usr/bin/env python3
"""Verify immutable evidence for the rejected standing-successor v3 review."""

from __future__ import annotations

import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path
from typing import Any


REVIEWED_COMMIT = "ae3bf0ca9a9f2b7a60446cf5d5b486b0a09c5a4d"
FREEZE_COMMIT = "ec289b7fe082b2b0951083683e5a2427776bd190"
ARTIFACT_COMMIT = "1e64f5ac4dacf22c7f4811610e808ac9e77ebdd2"
VERDICT = "Not ready for held-out execution"
AUTHORITY = "three-fresh-isolated-read-only-reviewers-without-seed-access"
COUNTS = {"blockers": 6, "majors": 4, "minors": 1, "notes": 4}
REPORTS = [
    {
        "role": "code-review",
        "path": "knowledge/references/ratahq-standing-successor-v3-code-review-ae3bf0c.md",
        "sha256": "7b878813c0df9ea872453a596b5c5790e97b17a3bea7ee52be3624db16cf196d",
        "line_count": 39,
        "independence": "Scope: independent, read-only cold code review",
        "no_seed": "had no seed access",
    },
    {
        "role": "protocol-review",
        "path": "knowledge/references/ratahq-standing-successor-v3-protocol-review-ae3bf0c.md",
        "sha256": "6dee4ded474594bfc64edd2e48fb1e3d32c0b81d87b7f0c9c7554aff5b5a9175",
        "line_count": 35,
        "independence": "Independence/conflicts: I did not author the target",
        "no_seed": "had no successor-seed access",
    },
    {
        "role": "red-team",
        "path": "knowledge/references/ratahq-standing-successor-v3-red-team-ae3bf0c.md",
        "sha256": "01bba70234e569a1e88ca483457f720c4ddcaa7e38f4f16182c526e9d9c0eae5",
        "line_count": 31,
        "independence": "Independence/conflict statement: I reviewed the exact clean commit read-only",
        "no_seed": "access any external seed",
    },
]
RECONCILIATION_PATH = "knowledge/prior-art/standing-successor-v3-review-reconciliation.md"
RECONCILIATION_SHA256 = "03b70c5be1637e3735efddded944bcf6178bbb47d7e3c325b2ebbf2330a849fc"
FIXTURE_PATH = "experiments/standing-propagation-oracle/fixtures/falsification-pilot-v3.preregistration.json"
FIXTURE_SHA256 = "09f8a194853f2589099346afc0a771b6f691262056df292c64ae2455941695b1"
FINDING_IDS = [
    *(f"V3R-BLK-{index:02d}" for index in range(1, 7)),
    *(f"V3R-MAJ-{index:02d}" for index in range(1, 5)),
    "V3R-MIN-01",
    *(f"V3R-NOTE-{index:02d}" for index in range(1, 5)),
]
EXPECTED_KEYS = {
    "schema_version", "reviewed_commit", "v3_preregistration_freeze_commit",
    "review_artifact_commit", "reports", "reconciliation_path",
    "reconciliation_sha256", "fixture_path", "fixture_sha256", "verdict",
    "blockers", "majors", "minors", "notes", "finding_ids",
    "review_authority", "held_out_execution_authorized", "production_authorized",
    "seed_revealed",
}
REPORT_KEYS = {"role", "path", "sha256", "line_count"}


def git(repo: Path, *args: str) -> subprocess.CompletedProcess[bytes]:
    return subprocess.run(
        ["git", *args], cwd=repo, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        check=False,
    )


def repository_file(repo: Path, value: Any, label: str, errors: list[str]) -> tuple[Path | None, str]:
    if not isinstance(value, str) or not value or Path(value).is_absolute():
        errors.append(f"{label} must be a nonempty repository-relative path")
        return None, ""
    candidate = (repo / value).resolve()
    try:
        relative = candidate.relative_to(repo.resolve()).as_posix()
    except ValueError:
        errors.append(f"{label} escapes repository")
        return None, ""
    if not candidate.is_file():
        errors.append(f"{label} does not exist")
        return None, relative
    return candidate, relative


def verify_frozen_bytes(
    repo: Path, path: Path, relative: str, commit: str, label: str, errors: list[str]
) -> bytes:
    current = path.read_bytes()
    frozen = git(repo, "show", f"{commit}:{relative}")
    if frozen.returncode or frozen.stdout != current:
        errors.append(f"{label} bytes differ from {commit}")
    return current


def validate_evidence(repo: Path, evidence_path: Path) -> list[str]:
    errors: list[str] = []
    try:
        data = json.loads(evidence_path.read_text(encoding="utf-8"))
    except (OSError, UnicodeError, json.JSONDecodeError) as exc:
        return [f"cannot read review evidence: {exc}"]
    if not isinstance(data, dict):
        return ["review evidence must be an object"]
    if set(data) != EXPECTED_KEYS:
        errors.append(
            f"evidence keys differ: missing={sorted(EXPECTED_KEYS - set(data))} "
            f"extra={sorted(set(data) - EXPECTED_KEYS)}"
        )

    expected_scalars = {
        "schema_version": "ratahq.standing-successor-v3-review-evidence.v1",
        "reviewed_commit": REVIEWED_COMMIT,
        "v3_preregistration_freeze_commit": FREEZE_COMMIT,
        "review_artifact_commit": ARTIFACT_COMMIT,
        "reconciliation_path": RECONCILIATION_PATH,
        "reconciliation_sha256": RECONCILIATION_SHA256,
        "fixture_path": FIXTURE_PATH,
        "fixture_sha256": FIXTURE_SHA256,
        "verdict": VERDICT,
        "review_authority": AUTHORITY,
        **COUNTS,
        "finding_ids": FINDING_IDS,
        "held_out_execution_authorized": False,
        "production_authorized": False,
        "seed_revealed": False,
    }
    for field, expected in expected_scalars.items():
        if type(data.get(field)) is not type(expected) or data.get(field) != expected:
            errors.append(f"{field} differs from the preserved rejection")

    for commit in (FREEZE_COMMIT, REVIEWED_COMMIT, ARTIFACT_COMMIT):
        if git(repo, "cat-file", "-e", f"{commit}^{{commit}}").returncode:
            errors.append(f"required commit does not resolve: {commit}")
    for older, newer in ((FREEZE_COMMIT, REVIEWED_COMMIT), (REVIEWED_COMMIT, ARTIFACT_COMMIT)):
        if git(repo, "merge-base", "--is-ancestor", older, newer).returncode:
            errors.append(f"required ancestry fails: {older} -> {newer}")

    reports = data.get("reports")
    if not isinstance(reports, list) or len(reports) != len(REPORTS):
        errors.append("reports must contain the three ordered preserved reviews")
        reports = []
    for index, expected in enumerate(REPORTS):
        if index >= len(reports) or not isinstance(reports[index], dict):
            errors.append(f"report {index} must be an object")
            continue
        report = reports[index]
        if set(report) != REPORT_KEYS:
            errors.append(f"report {index} keys differ")
        for field in REPORT_KEYS:
            if type(report.get(field)) is not type(expected[field]) or report.get(field) != expected[field]:
                errors.append(f"report {index} {field} differs")
        path, relative = repository_file(repo, report.get("path"), f"report {index} path", errors)
        if path is None:
            continue
        raw = verify_frozen_bytes(repo, path, relative, ARTIFACT_COMMIT, f"report {index}", errors)
        if hashlib.sha256(raw).hexdigest() != expected["sha256"]:
            errors.append(f"report {index} SHA-256 differs")
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError:
            errors.append(f"report {index} is not UTF-8")
            continue
        if len(text.splitlines()) != expected["line_count"]:
            errors.append(f"report {index} line count differs")
        if text.count(f"Verdict: **{VERDICT}**") != 1:
            errors.append(f"report {index} does not preserve the rejection verdict")
        if REVIEWED_COMMIT not in text:
            errors.append(f"report {index} does not bind the reviewed target")
        if expected["independence"] not in text:
            errors.append(f"report {index} lacks its independence statement")
        if expected["no_seed"] not in text:
            errors.append(f"report {index} does not deny seed access")

    reconciliation, reconciliation_rel = repository_file(
        repo, data.get("reconciliation_path"), "reconciliation_path", errors
    )
    if reconciliation is not None:
        raw = verify_frozen_bytes(
            repo, reconciliation, reconciliation_rel, ARTIFACT_COMMIT, "reconciliation", errors
        )
        if hashlib.sha256(raw).hexdigest() != RECONCILIATION_SHA256:
            errors.append("reconciliation SHA-256 differs")
        try:
            text = raw.decode("utf-8")
        except UnicodeDecodeError:
            errors.append("reconciliation is not UTF-8")
            text = ""
        rows = re.findall(r"(?m)^\| (V3R-(?:BLK|MAJ|MIN|NOTE)-[0-9]{2}) \|", text)
        if rows != FINDING_IDS:
            errors.append("reconciliation rows differ from ordered V3R findings")
        declarations = (
            REVIEWED_COMMIT,
            "6 Blocker, 4 Major, 1 Minor and 4 Note",
            "No held-out execution is authorized",
            "externally held secret remains concealed",
        )
        for declaration in declarations:
            if declaration not in text:
                errors.append(f"reconciliation lacks: {declaration}")

    fixture, fixture_rel = repository_file(repo, data.get("fixture_path"), "fixture_path", errors)
    if fixture is not None:
        raw = verify_frozen_bytes(repo, fixture, fixture_rel, ARTIFACT_COMMIT, "v3 fixture", errors)
        if hashlib.sha256(raw).hexdigest() != FIXTURE_SHA256:
            errors.append("v3 fixture SHA-256 differs")
        try:
            fixture_data = json.loads(raw)
        except (UnicodeDecodeError, json.JSONDecodeError) as exc:
            errors.append(f"cannot parse v3 fixture: {exc}")
            fixture_data = {}
        if fixture_data.get("result_artifact", object()) is not None:
            errors.append("v3 fixture result_artifact must remain null")
        review = fixture_data.get("review")
        if not isinstance(review, dict) or review.get("execution_authorized") is not False:
            errors.append("v3 fixture must not authorize execution")
        if not isinstance(review, dict) or review.get("authorization_artifact") is not None:
            errors.append("v3 fixture must not bind an authorization artifact")
        seed_plan = fixture_data.get("seed_plan")
        if not isinstance(seed_plan, dict) or seed_plan.get("tracked_secret_material") is not False:
            errors.append("v3 fixture must preserve concealed external seed custody")

    tree = git(repo, "ls-tree", "-r", "--name-only", ARTIFACT_COMMIT)
    if tree.returncode:
        errors.append("cannot inspect review artifact tree")
    else:
        paths = tree.stdout.decode("utf-8").splitlines()
        fixture_prefix = "experiments/standing-propagation-oracle/fixtures/falsification-pilot-v3."
        prohibited = [
            path for path in paths
            if (path.startswith(fixture_prefix) and path != FIXTURE_PATH)
            or (
                path.startswith("experiments/")
                and path.endswith(".json")
                and "v3" in path.lower()
                and any(token in path.lower() for token in ("result", "report", "authorization"))
            )
        ]
        if prohibited:
            errors.append(f"v3 result/authorization artifact exists: {prohibited}")
    fixture_dir = repo / "experiments/standing-propagation-oracle/fixtures"
    current_prohibited = [
        path.relative_to(repo).as_posix()
        for path in fixture_dir.glob("falsification-pilot-v3.*")
        if path.is_file() and path.relative_to(repo).as_posix() != FIXTURE_PATH
    ]
    current_prohibited.extend(
        path.relative_to(repo).as_posix()
        for path in (repo / "experiments").rglob("*.json")
        if "v3" in path.name.lower()
        and "authorization" in path.name.lower()
    )
    if current_prohibited:
        errors.append(f"current v3 result/authorization artifact exists: {sorted(current_prohibited)}")
    return errors


def main() -> int:
    default_repo = Path(__file__).resolve().parent.parent
    evidence_path = Path(sys.argv[1]).resolve() if len(sys.argv) >= 2 else default_repo / "standing-successor-v3-review-evidence.json"
    repo = Path(sys.argv[2]).resolve() if len(sys.argv) >= 3 else default_repo
    if len(sys.argv) > 3:
        print("usage: check_standing_successor_v3_review.py [evidence.json] [repo]", file=sys.stderr)
        return 2
    errors = validate_evidence(repo, evidence_path)
    if errors:
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1
    print("STANDING SUCCESSOR V3 REVIEW: verified rejection")
    print("FINDINGS: 6 Blocker, 4 Major, 1 Minor, 4 Note")
    print("HELD-OUT EXECUTION: unauthorized")
    print("PRODUCTION: unauthorized")
    print("SEED: concealed")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
