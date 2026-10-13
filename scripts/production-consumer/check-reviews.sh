#!/usr/bin/env bash
set -Eeuo pipefail

# shellcheck source=scripts/production-consumer/lib.sh
source "$(dirname -- "${BASH_SOURCE[0]}")/lib.sh"
REVIEW_ROOT="$REPO_ROOT/readiness-evidence/production-consumer-path/reviews"

python3 - "$REPO_ROOT" "$REVIEW_ROOT" <<'PY' || exit 1
import copy
import hashlib
import json
import pathlib
import sys

repo = pathlib.Path(sys.argv[1]).resolve()
review_root = pathlib.Path(sys.argv[2]).resolve()
manifest_path = review_root / "manifest.json"
dispositions_path = review_root / "finding-dispositions.md"

def refuse(reason):
    raise SystemExit(f"PRODUCTION_CONSUMER_REVIEWS_REFUSED: {reason}")

if not manifest_path.is_file() or not dispositions_path.is_file():
    refuse("final review manifest or finding dispositions are absent")
manifest = json.loads(manifest_path.read_text(encoding="utf-8"))

def validate(document):
    if document.get("artifact_version") != 1:
        return "artifact version is not 1"
    reviews = document.get("reviews")
    if not isinstance(reviews, list) or len(reviews) < 2:
        return "fewer than two final reviews"
    reviewers = set()
    scopes = set()
    for review in reviews:
        if set(review) != {"reviewer", "scope", "path", "sha256", "line_count", "verdict", "findings"}:
            return "review manifest shape is not closed"
        reviewers.add(review["reviewer"])
        scopes.add(review["scope"])
        if review["verdict"] != "FIT_TO_CLOSE":
            return f"review {review['reviewer']} is not fit-to-close"
        findings = review["findings"]
        if set(findings) != {"blocker", "major", "minor", "note"}:
            return "finding-count shape is not closed"
        if findings["blocker"] != 0 or findings["major"] != 0:
            return f"review {review['reviewer']} retains blocker/major findings"
        path = (repo / review["path"]).resolve()
        if not path.is_relative_to(review_root) or not path.is_file():
            return f"review path is absent or outside review root: {review['path']}"
        payload = path.read_bytes()
        if hashlib.sha256(payload).hexdigest() != review["sha256"]:
            return f"review checksum mismatch: {review['path']}"
        if len(payload.decode("utf-8").splitlines()) != review["line_count"]:
            return f"review line count mismatch: {review['path']}"
        text = payload.decode("utf-8")
        for phrase in ("FIT_TO_CLOSE", "read-only", "not external production approval"):
            if phrase.lower() not in text.lower():
                return f"review {review['path']} omits {phrase!r}"
    if len(reviewers) != len(reviews):
        return "reviewer identities are not distinct"
    if not {"consumer-security-protocol", "durability-process-operations"}.issubset(scopes):
        return "required final review scopes are absent"
    return None

error = validate(manifest)
if error:
    refuse(error)
mutated = copy.deepcopy(manifest)
mutated["reviews"][0]["verdict"] = "REFUSE"
if validate(mutated) is None:
    refuse("negative verdict mutation was not detected")

dispositions = dispositions_path.read_text(encoding="utf-8")
for required in (
    "receipt-level provenance", "identifier parity", "problem registry",
    "retention shares", "public issuer", "least privilege", "server completion",
    "accepted and repaired", "no unresolved blocker or major",
):
    if required.lower() not in dispositions.lower():
        refuse(f"finding dispositions omit {required!r}")
PY

printf 'PRODUCTION_CONSUMER_REVIEWS_OK\n'
