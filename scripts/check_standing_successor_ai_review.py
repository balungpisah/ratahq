#!/usr/bin/env python3
"""Check the v7 AI technical-review rule and immutable review evidence.

This checks declared findings and artifact identity, not the truth of the review.
It produces no v6 approval receipt, signing key, custody capability, or run authority.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import stat
import subprocess
import sys
from pathlib import Path, PurePosixPath

from _gate_common import repo_root


POLICY_PATH = "experiments/standing-propagation-oracle/fixtures/standing-successor-v7.review-policy.json"
POLICY_SHA256 = "b52709329b853f1b4d6da05d85a2079271e156a948f9bbe454d0c87663494551"
CHECKER_PATH = "scripts/check_standing_successor_ai_review.py"
PREDECESSOR_PATH = "experiments/standing-propagation-oracle/fixtures/falsification-pilot-v6.preregistration.json"
EVIDENCE_SCHEMA = "ratahq.standing-successor-v7.review-evidence.v1"
POLICY_CAP = 16 * 1024
EVIDENCE_CAP = 64 * 1024
REPORT_CAP = 2 * 1024 * 1024
CHECKER_CAP = 64 * 1024
COMMIT_RE = re.compile(r"[0-9a-f]{40}")
DIGEST_RE = re.compile(r"[0-9a-f]{64}")
FINDING_RE = re.compile(
    r"^### (V7R-(BLK|MAJ|MIN|NOTE)-[0-9]{2}) \| (unresolved|resolved)$",
    re.MULTILINE,
)
REVIEW_SECTIONS = (
    "Preregistration", "Custody and replay", "Owning transaction", "Offline audit",
    "Wire, publication, and trust anchor", "Concealment", "Prior repair verification",
    "Limitations and conflicts",
)
DISCLOSURE = (
    "AI review delegated by the repository owner; organizational independence and "
    "exclusive reviewer key custody are not claimed."
)


class Refused(ValueError):
    pass


def require(condition: bool, message: str) -> None:
    if not condition:
        raise Refused(message)


def sha256(payload: bytes) -> str:
    return hashlib.sha256(payload).hexdigest()


def read_bounded(path: Path, cap: int) -> bytes:
    """Refuse symlinks/nonregular files and cap the descriptor read before JSON decoding."""
    before = path.lstat()
    require(stat.S_ISREG(before.st_mode), f"not a regular file: {path}")
    require(before.st_size <= cap, f"artifact exceeds {cap} bytes: {path}")
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, "rb") as handle:
        opened = os.fstat(handle.fileno())
        require(stat.S_ISREG(opened.st_mode), f"not a regular file: {path}")
        require((before.st_dev, before.st_ino) == (opened.st_dev, opened.st_ino), "file changed during open")
        require(opened.st_size <= cap, f"artifact exceeds {cap} bytes: {path}")
        payload = handle.read(cap + 1)
    require(len(payload) <= cap, f"artifact exceeds {cap} bytes: {path}")
    return payload


def unique_object(pairs: list[tuple[str, object]]) -> dict[str, object]:
    result: dict[str, object] = {}
    for key, value in pairs:
        require(key not in result, f"duplicate JSON field: {key}")
        result[key] = value
    return result


def invalid_constant(value: str) -> None:
    raise Refused(f"nonstandard JSON constant: {value}")


def decode_json(payload: bytes) -> dict:
    # Byte caps bound total allocation; refuse deep nesting before JSON decoding as well.
    # Brackets inside escaped strings do not count as nesting.
    depth, quoted, escaped = 0, False, False
    for byte in payload:
        if quoted:
            if escaped:
                escaped = False
            elif byte == 92:
                escaped = True
            elif byte == 34:
                quoted = False
        elif byte == 34:
            quoted = True
        elif byte in (91, 123):
            depth += 1
            require(depth <= 12, "JSON nesting exceeds 12")
        elif byte in (93, 125):
            depth -= 1
    data = json.loads(payload.decode("utf-8"), object_pairs_hook=unique_object, parse_constant=invalid_constant)
    require(type(data) is dict, "JSON artifact must be an object")
    return data


def exact_keys(data: object, keys: set[str], label: str) -> None:
    require(type(data) is dict and set(data) == keys, f"{label} fields differ from the schema")


def git(repo: Path, *args: str) -> bytes:
    result = subprocess.run(
        ["git", "--no-replace-objects", *args], cwd=repo,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False,
    )
    require(result.returncode == 0, f"Git evidence unavailable: {' '.join(args)}")
    return result.stdout


def git_blob(repo: Path, commit: str, path: str, cap: int) -> bytes:
    spec = f"{commit}:{path}"
    require(git(repo, "cat-file", "-t", spec).strip() == b"blob", "expected a Git blob")
    # Git objects are immutable and replacements are disabled. Check size before capturing bytes.
    size = int(git(repo, "cat-file", "-s", spec))
    require(size <= cap, f"Git artifact exceeds {cap} bytes: {path}")
    payload = git(repo, "cat-file", "blob", spec)
    require(len(payload) == size, "Git artifact size changed")
    return payload


def validate_policy(repo: Path) -> tuple[bytes, dict]:
    payload = read_bounded(repo / POLICY_PATH, POLICY_CAP)
    require(sha256(payload) == POLICY_SHA256, "review policy differs from the versioned rule")
    policy = decode_json(payload)
    predecessor = read_bounded(repo / PREDECESSOR_PATH, POLICY_CAP)
    require(sha256(predecessor) == policy["predecessor_preregistration_sha256"], "v6 preregistration changed")
    return payload, policy


def verify_review(repo: Path, evidence_path: Path) -> dict:
    policy_bytes, policy = validate_policy(repo)
    data = decode_json(read_bounded(evidence_path, EVIDENCE_CAP))
    exact_keys(data, {
        "schema_version", "review_policy_sha256", "policy_commit", "review_target_commit",
        "review_artifact_commit", "report_path", "report_sha256", "reviewer", "verdict",
        "unresolved_blockers", "unresolved_majors", "findings", "scope",
        "authority_from_review_alone",
    }, "review evidence")
    require(data["schema_version"] == EVIDENCE_SCHEMA, "wrong review-evidence schema")
    require(data["review_policy_sha256"] == POLICY_SHA256, "wrong review-policy digest")
    require(data["scope"] == policy["scope"], "review scope differs")
    exact_keys(data["reviewer"], {
        "kind", "identity", "authority", "organizational_independence", "exclusive_key_custody",
    }, "reviewer")
    reviewer = data["reviewer"]
    require(reviewer["kind"] == "ai-agent", "reviewer kind must disclose ai-agent")
    identity = reviewer["identity"]
    require(isinstance(identity, str) and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9 ._/-]{0,95}", identity) is not None,
            "reviewer identity must be a short, single-line system name")
    require(reviewer["authority"] == policy["reviewer_authority"], "reviewer authority differs")
    require(reviewer["organizational_independence"] == "not-claimed", "AI organization independence cannot be asserted")
    require(reviewer["exclusive_key_custody"] == "not-claimed", "AI exclusive key custody cannot be asserted")
    authorities = data["authority_from_review_alone"]
    exact_keys(authorities, set(policy["authority_from_review_alone"]), "authority")
    require(all(value is False for value in authorities.values()), "review alone cannot authorize seed access, execution, advancement, or production")

    for field in ("policy_commit", "review_target_commit", "review_artifact_commit"):
        value = data[field]
        require(isinstance(value, str) and COMMIT_RE.fullmatch(value) is not None, f"{field} must be an exact commit")
        require(git(repo, "cat-file", "-t", value).strip() == b"commit", f"{field} is not a commit")
    freeze, target, artifact = (data[field] for field in ("policy_commit", "review_target_commit", "review_artifact_commit"))
    git(repo, "merge-base", "--is-ancestor", freeze, target)
    git(repo, "merge-base", "--is-ancestor", target, artifact)
    require(target != artifact, "report must be recorded after the reviewed target was frozen")
    checker_bytes = read_bounded(repo / CHECKER_PATH, CHECKER_CAP)
    for commit in (freeze, target):
        require(git_blob(repo, commit, POLICY_PATH, POLICY_CAP) == policy_bytes, "policy was not frozen at the declared commit")
        require(git_blob(repo, commit, CHECKER_PATH, CHECKER_CAP) == checker_bytes, "checker was not frozen at the declared commit")
        require(sha256(git_blob(repo, commit, PREDECESSOR_PATH, POLICY_CAP)) == policy["predecessor_preregistration_sha256"],
                "review lineage changes the predecessor preregistration")

    path = data["report_path"]
    require(isinstance(path, str), "report path must be a string")
    relative = PurePosixPath(path)
    require(path.startswith("knowledge/references/") and relative.suffix == ".md"
            and not relative.is_absolute() and ".." not in relative.parts and str(relative) == path,
            "report must be a normalized Markdown path under knowledge/references")
    digest = data["report_sha256"]
    require(isinstance(digest, str) and DIGEST_RE.fullmatch(digest) is not None, "report SHA-256 is malformed")
    report = git_blob(repo, artifact, path, REPORT_CAP)
    require(sha256(report) == digest, "report SHA-256 differs from the committed bytes")
    text = report.decode("utf-8")
    findings = data["findings"]
    require(type(findings) is list and len(findings) <= 128, "findings must be a bounded list")
    expected_headings = []
    seen = set()
    counts = {"BLK": 0, "MAJ": 0}
    for finding in findings:
        exact_keys(finding, {"id", "status"}, "finding")
        finding_id, status = finding["id"], finding["status"]
        require(isinstance(finding_id, str) and isinstance(status, str), "finding ID/status must be strings")
        match = FINDING_RE.fullmatch(f"### {finding_id} | {status}")
        require(match is not None and finding_id not in seen, "finding ID/status invalid or duplicated")
        seen.add(finding_id)
        expected_headings.append(match.groups())
        severity = match.group(2)
        if status == "unresolved" and severity in counts:
            counts[severity] += 1
    require(FINDING_RE.findall(text) == expected_headings, "report finding headings differ from evidence")
    # Refuse near-miss headings instead of silently dropping a malformed severity from the count.
    for line in text.splitlines():
        if line.startswith("### V7R-"):
            require(FINDING_RE.fullmatch(line) is not None, "malformed finding heading")
    for field, severity in (("unresolved_blockers", "BLK"), ("unresolved_majors", "MAJ")):
        require(type(data[field]) is int and data[field] == counts[severity], f"{field} differs from findings")
    require(data["verdict"] in ("APPROVE", "REFUSE"), "unknown verdict")
    required_lines = (
        f"Review policy SHA-256: `{POLICY_SHA256}`",
        f"Reviewed commit: `{target}`",
        f"Reviewer: `{identity}`",
        f"Scope: `{policy['scope']}`",
        f"Verdict: **{data['verdict']}**",
        f"Unresolved Blockers: **{counts['BLK']}**",
        f"Unresolved Majors: **{counts['MAJ']}**",
        DISCLOSURE,
        *(f"## {section}" for section in REVIEW_SECTIONS),
    )
    lines = text.splitlines()
    for line in required_lines:
        require(lines.count(line) == 1, f"report lacks one exact declaration: {line}")
    require(data["verdict"] == "APPROVE" and counts == {"BLK": 0, "MAJ": 0}, "review gate remains refused")
    return data


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("evidence", nargs="?", type=Path, default=Path("standing-successor-v7-review-evidence.json"))
    parser.add_argument("--policy-only", action="store_true", help="validate the rule without passing the review gate")
    args = parser.parse_args()
    repo = repo_root()
    try:
        if args.policy_only:
            validate_policy(repo)
            print("STANDING_SUCCESSOR_AI_REVIEW_POLICY_VALID")
            print("REVIEW GATE: not evaluated")
        else:
            data = verify_review(repo, args.evidence)
            print("STANDING_SUCCESSOR_AI_TECHNICAL_REVIEW_APPROVED")
            print(f"REVIEWED COMMIT: {data['review_target_commit']}")
            print(f"REPORT SHA-256: {data['report_sha256']}")
        print("CAMPAIGN EXECUTION: requires separate custody and execution authority")
        return 0
    except (Refused, OSError, ValueError, UnicodeError, RecursionError) as exc:
        print(f"STANDING_SUCCESSOR_AI_REVIEW_REFUSED: {exc}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    raise SystemExit(main())
