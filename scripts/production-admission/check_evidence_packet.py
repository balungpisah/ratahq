#!/usr/bin/env python3
import argparse
import copy
import datetime as dt
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PACKET = ROOT / "operations/production-admission/evidence.json"
SHA256 = re.compile(r"^[0-9a-f]{64}$")
GIT_COMMIT = re.compile(r"^(?:[0-9a-f]{40}|[0-9a-f]{64})$")
REQUIRED_IDS = {
    "engineering.observability-mechanism", "engineering.clock-health-mechanism", "engineering.restore-mechanism",
    "engineering.image-provenance-workflow", "engineering.signed-image-evidence", "engineering.real-host-tls-ingress",
    "engineering.real-host-clock-observation", "engineering.real-alert-delivery", "engineering.real-encrypted-backup-restore",
    "operations.templates", "operations.assigned-and-accepted-roles", "operations.channels-and-escalation-live",
    "operations.access-secret-breakglass-drills", "operations.keys-in-governed-custody", "governance.templates",
    "governance.independent-security-review", "governance.independent-privacy-review", "governance.custody-ceremony",
    "governance.signed-admission",
}
VERIFIED_FIELDS = {"artifact_sha256", "observed_at", "expires_at", "environment", "issuer", "immutable_uri", "verification"}


class InvalidPacket(ValueError):
    pass


def timestamp(value: object, field: str) -> dt.datetime:
    if not isinstance(value, str) or not value.endswith("Z"):
        raise InvalidPacket(f"{field} must be a UTC timestamp ending in Z")
    try:
        return dt.datetime.fromisoformat(value[:-1] + "+00:00")
    except ValueError as error:
        raise InvalidPacket(f"{field} is not an ISO-8601 timestamp") from error


def validate(packet: dict, check_files: bool = True) -> None:
    if packet.get("schema_version") != 1:
        raise InvalidPacket("schema_version must be 1")
    timestamp(packet.get("updated_at"), "updated_at")
    controls = packet.get("controls")
    if not isinstance(controls, list):
        raise InvalidPacket("controls must be a list")
    ids = [control.get("id") for control in controls if isinstance(control, dict)]
    if len(ids) != len(controls) or len(ids) != len(set(ids)) or set(ids) != REQUIRED_IDS:
        raise InvalidPacket("control inventory is incomplete, duplicated, or widened")
    for control in controls:
        control_id = control["id"]
        group = control.get("group")
        if group not in {"engineering", "operations", "governance"} or not control_id.startswith(group + "."):
            raise InvalidPacket(f"{control_id}: invalid group")
        status = control.get("status")
        if status not in {"prepared", "pending", "verified", "not-applicable"}:
            raise InvalidPacket(f"{control_id}: invalid status")
        artifacts = control.get("repository_artifacts")
        if not isinstance(artifacts, list) or not artifacts or not all(isinstance(item, str) and item for item in artifacts):
            raise InvalidPacket(f"{control_id}: repository_artifacts missing")
        if check_files:
            missing = [item for item in artifacts if not (ROOT / item).is_file()]
            if missing:
                raise InvalidPacket(f"{control_id}: missing repository artifacts {missing}")
        if status == "verified":
            evidence = control.get("evidence")
            if not isinstance(evidence, dict) or not VERIFIED_FIELDS <= set(evidence):
                raise InvalidPacket(f"{control_id}: verified status lacks complete evidence")
            if not SHA256.fullmatch(str(evidence["artifact_sha256"])):
                raise InvalidPacket(f"{control_id}: invalid evidence artifact_sha256")
            observed = timestamp(evidence["observed_at"], f"{control_id}.observed_at")
            expires = timestamp(evidence["expires_at"], f"{control_id}.expires_at")
            if expires <= observed:
                raise InvalidPacket(f"{control_id}: evidence expiry is not after observation")
            if any(not isinstance(evidence[field], str) or not evidence[field] or evidence[field] == "UNASSIGNED" for field in VERIFIED_FIELDS - {"artifact_sha256", "observed_at", "expires_at"}):
                raise InvalidPacket(f"{control_id}: verified evidence has an empty or unassigned field")
        elif "evidence" in control:
            raise InvalidPacket(f"{control_id}: only verified controls may carry evidence")

    release_controls = [control for control in controls if control.get("release_required") is True]
    all_verified = bool(release_controls) and all(control["status"] == "verified" for control in release_controls)
    candidate = packet.get("candidate", {})
    candidate_complete = (
        isinstance(candidate, dict)
        and GIT_COMMIT.fullmatch(str(candidate.get("source_commit", ""))) is not None
        and re.fullmatch(r"sha256:[0-9a-f]{64}", str(candidate.get("image_digest", ""))) is not None
        and all(isinstance(candidate.get(field), str) and candidate[field] for field in ("environment", "external_decision_receipt"))
    )
    admitted = packet.get("admission_status") == "ADMITTED"
    if packet.get("admission_status") not in {"NOT_ADMITTED", "ADMITTED"}:
        raise InvalidPacket("admission_status is invalid")
    if admitted and not (all_verified and candidate_complete):
        raise InvalidPacket("ADMITTED requires every release control and exact signed candidate binding")


def load(path: Path) -> dict:
    with path.open(encoding="utf-8") as source:
        packet = json.load(source)
    if not isinstance(packet, dict):
        raise InvalidPacket("packet must contain one JSON object")
    return packet


def self_test() -> None:
    packet = load(PACKET)
    validate(packet)
    bad_admission = copy.deepcopy(packet)
    bad_admission["admission_status"] = "ADMITTED"
    try:
        validate(bad_admission)
    except InvalidPacket:
        pass
    else:
        raise SystemExit("self-test failed: unsupported admission was accepted")
    bad_evidence = copy.deepcopy(packet)
    next(control for control in bad_evidence["controls"] if control["release_required"])["status"] = "verified"
    try:
        validate(bad_evidence)
    except InvalidPacket:
        pass
    else:
        raise SystemExit("self-test failed: evidence-free verification was accepted")
    print("PRODUCTION_ADMISSION_EVIDENCE_CHECKER_OK")


parser = argparse.ArgumentParser()
parser.add_argument("packet", nargs="?", type=Path)
parser.add_argument("--self-test", action="store_true")
args = parser.parse_args()
if args.self_test:
    self_test()
else:
    if args.packet is None:
        parser.error("packet is required unless --self-test is used")
    try:
        value = load(args.packet)
        validate(value)
    except (InvalidPacket, OSError, json.JSONDecodeError) as error:
        raise SystemExit(f"PRODUCTION_ADMISSION_EVIDENCE_REFUSED: {error}") from error
    print(f"PRODUCTION_ADMISSION_STATUS: {value['admission_status']}")
