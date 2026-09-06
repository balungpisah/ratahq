#!/usr/bin/env python3
"""Validate production-admission evidence packets.

Schema validity is not admission. This tool prints ADMITTED only when a
caller-injected Ed25519 public key verifies a receipt over the candidate,
environment, and evidence-index digest. Without that key, ADMITTED is
unreachable even if every field is well-formed.
"""
from __future__ import annotations

import argparse
import copy
import datetime as dt
import hashlib
import json
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from urllib.parse import unquote, urlparse

ROOT = Path(__file__).resolve().parents[2]
PACKET = ROOT / "operations/production-admission/evidence.json"
SHA256 = re.compile(r"^[0-9a-f]{64}$")
GIT_COMMIT = re.compile(r"^(?:[0-9a-f]{40}|[0-9a-f]{64})$")
IMAGE_DIGEST = re.compile(r"^sha256:[0-9a-f]{64}$")
RECEIPT_VERSION = "RATAHQ_ADMISSION_RECEIPT_V1"
MAX_ARTIFACT_BYTES = 32 * 1024 * 1024
MAX_PUBKEY_BYTES = 16 * 1024
ED25519_SIGNATURE_BYTES = 64
REQUIRED_IDS = {
    "engineering.observability-mechanism", "engineering.clock-health-mechanism", "engineering.restore-mechanism",
    "engineering.image-provenance-workflow", "engineering.signed-image-evidence", "engineering.real-host-tls-ingress",
    "engineering.real-host-clock-observation", "engineering.real-alert-delivery", "engineering.real-encrypted-backup-restore",
    "operations.templates", "operations.assigned-and-accepted-roles", "operations.channels-and-escalation-live",
    "operations.access-secret-breakglass-drills", "operations.keys-in-governed-custody", "governance.templates",
    "governance.independent-security-review", "governance.independent-privacy-review", "governance.custody-ceremony",
    "governance.signed-admission",
}
MANDATORY_RELEASE_IDS = {
    "engineering.signed-image-evidence", "engineering.real-host-tls-ingress",
    "engineering.real-host-clock-observation", "engineering.real-alert-delivery",
    "engineering.real-encrypted-backup-restore", "operations.assigned-and-accepted-roles",
    "operations.channels-and-escalation-live", "operations.access-secret-breakglass-drills",
    "operations.keys-in-governed-custody", "governance.independent-security-review",
    "governance.independent-privacy-review", "governance.custody-ceremony",
    "governance.signed-admission",
}
PACKET_FIELDS = {"schema_version", "admission_status", "updated_at", "candidate", "controls"}
CANDIDATE_FIELDS = {"source_commit", "image_digest", "environment", "external_decision_receipt"}
CONTROL_FIELDS = {"id", "group", "status", "release_required", "repository_artifacts", "evidence"}
EVIDENCE_FIELDS = {
    "artifact_sha256", "observed_at", "expires_at", "environment", "issuer",
    "immutable_uri", "verification", "source_commit", "image_digest",
}


class InvalidPacket(ValueError):
    pass


def timestamp(value: object, field: str) -> dt.datetime:
    if not isinstance(value, str) or not value.endswith("Z"):
        raise InvalidPacket(f"{field} must be a UTC timestamp ending in Z")
    try:
        return dt.datetime.fromisoformat(value[:-1] + "+00:00")
    except ValueError as error:
        raise InvalidPacket(f"{field} is not an ISO-8601 timestamp") from error


def refuse_unknown(value: object, allowed: set[str], label: str) -> dict:
    if not isinstance(value, dict):
        raise InvalidPacket(f"{label} must be an object")
    extra = sorted(set(value) - allowed)
    if extra:
        raise InvalidPacket(f"{label}: unknown field(s) {extra}")
    return value


def utc_now(now: dt.datetime | None) -> dt.datetime:
    if now is None:
        return dt.datetime.now(dt.timezone.utc)
    if now.tzinfo is None:
        raise InvalidPacket("injected clock must be timezone-aware")
    return now.astimezone(dt.timezone.utc)


def require_token(value: object, field: str) -> str:
    if not isinstance(value, str) or not value or value == "UNASSIGNED":
        raise InvalidPacket(f"{field} is empty or unassigned")
    if any(ch in value for ch in "\r\n\0"):
        raise InvalidPacket(f"{field} contains a disallowed control character")
    return value


def require_candidate(candidate: dict) -> None:
    source = require_token(candidate.get("source_commit"), "candidate.source_commit")
    image = require_token(candidate.get("image_digest"), "candidate.image_digest")
    require_token(candidate.get("environment"), "candidate.environment")
    require_token(candidate.get("external_decision_receipt"), "candidate.external_decision_receipt")
    if GIT_COMMIT.fullmatch(source) is None or IMAGE_DIGEST.fullmatch(image) is None:
        raise InvalidPacket("candidate binding is incomplete")


def candidate_complete(candidate: dict) -> bool:
    try:
        require_candidate(candidate)
    except InvalidPacket:
        return False
    return True


def resolve_local_file(uri: str, artifact_root: Path, label: str, *, missing: str) -> Path:
    if not uri or uri == "UNASSIGNED":
        raise InvalidPacket(f"{label}: {missing}")
    if "://" in uri:
        parsed = urlparse(uri)
        if parsed.scheme != "file" or parsed.path == "":
            raise InvalidPacket(f"{label}: evidence artifact URI is not a local file")
        path = Path(unquote(parsed.path))
    else:
        path = Path(uri)
    root = artifact_root.resolve()
    if not path.is_absolute():
        path = root / path
    if path.is_symlink():
        raise InvalidPacket(f"{label}: evidence artifact must not be a symlink")
    resolved = path.resolve()
    if resolved != root and root not in resolved.parents:
        raise InvalidPacket(f"{label}: evidence artifact escapes artifact root")
    if not resolved.is_file() or resolved.is_symlink():
        raise InvalidPacket(f"{label}: {missing}")
    return resolved


def file_sha256(path: Path, label: str) -> str:
    digest = hashlib.sha256()
    total = 0
    with path.open("rb") as handle:
        while True:
            chunk = handle.read(1024 * 1024)
            if not chunk:
                break
            total += len(chunk)
            if total > MAX_ARTIFACT_BYTES:
                raise InvalidPacket(f"{label}: evidence artifact exceeds size cap")
            digest.update(chunk)
    return digest.hexdigest()


def evidence_index_sha256(packet: dict) -> str:
    rows = []
    for control in packet["controls"]:
        if control["id"] not in MANDATORY_RELEASE_IDS:
            continue
        evidence = control["evidence"]
        row = {"id": control["id"]}
        row.update({field: evidence[field] for field in sorted(EVIDENCE_FIELDS)})
        rows.append(row)
    rows.sort(key=lambda row: row["id"])
    blob = json.dumps(rows, separators=(",", ":"), sort_keys=True).encode("utf-8")
    return hashlib.sha256(blob).hexdigest()


def canonical_receipt_payload(packet: dict) -> bytes:
    candidate = packet["candidate"]
    digest = evidence_index_sha256(packet)
    text = (
        f"{RECEIPT_VERSION}\n"
        f"source_commit={candidate['source_commit']}\n"
        f"image_digest={candidate['image_digest']}\n"
        f"environment={candidate['environment']}\n"
        f"evidence_index_sha256={digest}\n"
    )
    return text.encode("utf-8")


def verify_ed25519_receipt(payload: bytes, signature_path: Path, pubkey_path: Path) -> None:
    if pubkey_path.is_symlink() or not pubkey_path.is_file():
        raise InvalidPacket("receipt public key is missing")
    if pubkey_path.stat().st_size > MAX_PUBKEY_BYTES:
        raise InvalidPacket("receipt public key exceeds size cap")
    if signature_path.is_symlink() or not signature_path.is_file():
        raise InvalidPacket("missing decision receipt")
    if signature_path.stat().st_size != ED25519_SIGNATURE_BYTES:
        raise InvalidPacket("decision receipt signature is not an Ed25519 signature")
    if len(signature_path.read_bytes()) != ED25519_SIGNATURE_BYTES:
        raise InvalidPacket("decision receipt signature is not an Ed25519 signature")
    try:
        with tempfile.TemporaryDirectory() as tmp:
            payload_path = Path(tmp) / "receipt-payload"
            payload_path.write_bytes(payload)
            result = subprocess.run(
                [
                    "openssl", "pkeyutl", "-verify", "-pubin",
                    "-inkey", str(pubkey_path.resolve()),
                    "-rawin", "-in", str(payload_path),
                    "-sigfile", str(signature_path.resolve()),
                ],
                capture_output=True,
                timeout=15,
                check=False,
            )
    except FileNotFoundError as error:
        raise InvalidPacket("ADMITTED requires OpenSSL to verify receipts; schema-valid is not admitted") from error
    except subprocess.TimeoutExpired as error:
        raise InvalidPacket("receipt signature verification timed out") from error
    if result.returncode != 0:
        raise InvalidPacket("receipt signature verification failed")


def validate_verified_evidence(
    control: dict,
    candidate: dict,
    now: dt.datetime,
    artifact_root: Path,
) -> None:
    control_id = control["id"]
    require_candidate(candidate)
    evidence = refuse_unknown(control.get("evidence"), EVIDENCE_FIELDS, f"{control_id}.evidence")
    missing = EVIDENCE_FIELDS - set(evidence)
    if missing:
        raise InvalidPacket(f"{control_id}: verified status lacks complete evidence {sorted(missing)}")
    if not SHA256.fullmatch(str(evidence["artifact_sha256"])):
        raise InvalidPacket(f"{control_id}: invalid evidence artifact_sha256")
    for field in ("environment", "issuer", "immutable_uri", "verification", "source_commit", "image_digest"):
        require_token(evidence[field], f"{control_id}.{field}")
    observed = timestamp(evidence["observed_at"], f"{control_id}.observed_at")
    expires = timestamp(evidence["expires_at"], f"{control_id}.expires_at")
    if expires <= observed:
        raise InvalidPacket(f"{control_id}: evidence expiry is not after observation")
    if observed > now:
        raise InvalidPacket(f"{control_id}: future-observed evidence")
    if expires <= now:
        raise InvalidPacket(f"{control_id}: expired evidence")
    if evidence["environment"] != candidate["environment"]:
        raise InvalidPacket(f"{control_id}: wrong-environment binding")
    if evidence["source_commit"] != candidate["source_commit"] or evidence["image_digest"] != candidate["image_digest"]:
        raise InvalidPacket(f"{control_id}: wrong-candidate binding")
    if not IMAGE_DIGEST.fullmatch(evidence["image_digest"]) or not GIT_COMMIT.fullmatch(evidence["source_commit"]):
        raise InvalidPacket(f"{control_id}: wrong-candidate binding")
    artifact = resolve_local_file(
        evidence["immutable_uri"], artifact_root, control_id, missing="missing evidence artifact",
    )
    digest = file_sha256(artifact, control_id)
    if digest != evidence["artifact_sha256"]:
        raise InvalidPacket(f"{control_id}: digest mismatch")


def validate(
    packet: dict,
    check_files: bool = True,
    now: dt.datetime | None = None,
    artifact_root: Path | None = None,
    receipt_pubkey: Path | None = None,
) -> None:
    refuse_unknown(packet, PACKET_FIELDS, "packet")
    if packet.get("schema_version") != 1:
        raise InvalidPacket("schema_version must be 1")
    timestamp(packet.get("updated_at"), "updated_at")
    clock = utc_now(now)
    root = (artifact_root or ROOT).resolve()
    candidate = refuse_unknown(packet.get("candidate"), CANDIDATE_FIELDS, "candidate")
    controls = packet.get("controls")
    if not isinstance(controls, list):
        raise InvalidPacket("controls must be a list")
    ids = []
    for control in controls:
        if not isinstance(control, dict):
            raise InvalidPacket("control entries must be objects")
        refuse_unknown(control, CONTROL_FIELDS, str(control.get("id", "control")))
        ids.append(control.get("id"))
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
        flag = control.get("release_required")
        if not isinstance(flag, bool):
            raise InvalidPacket(f"{control_id}: release_required must be a boolean")
        mandatory = control_id in MANDATORY_RELEASE_IDS
        if mandatory and flag is False:
            raise InvalidPacket(f"{control_id}: required-control demotion")
        if not mandatory and flag is True:
            raise InvalidPacket(f"{control_id}: release_required promotion against frozen set")
        artifacts = control.get("repository_artifacts")
        if not isinstance(artifacts, list) or not artifacts or not all(isinstance(item, str) and item for item in artifacts):
            raise InvalidPacket(f"{control_id}: repository_artifacts missing")
        if check_files:
            missing = [item for item in artifacts if not (ROOT / item).is_file()]
            if missing:
                raise InvalidPacket(f"{control_id}: missing repository artifacts {missing}")
        if status == "verified":
            validate_verified_evidence(control, candidate, clock, root)
        elif "evidence" in control:
            raise InvalidPacket(f"{control_id}: only verified controls may carry evidence")

    if packet.get("admission_status") not in {"NOT_ADMITTED", "ADMITTED"}:
        raise InvalidPacket("admission_status is invalid")
    if packet.get("admission_status") != "ADMITTED":
        return

    by_id = {control["id"]: control for control in controls}
    unverified = [control_id for control_id in sorted(MANDATORY_RELEASE_IDS) if by_id[control_id]["status"] != "verified"]
    if unverified:
        raise InvalidPacket(f"ADMITTED requires frozen mandatory controls verified; unmet {unverified}")
    if not candidate_complete(candidate):
        raise InvalidPacket("ADMITTED requires every release control and exact signed candidate binding")
    if receipt_pubkey is None:
        raise InvalidPacket("ADMITTED requires an injected receipt public key; schema-valid is not admitted")
    receipt = resolve_local_file(
        str(candidate["external_decision_receipt"]), root, "decision-receipt", missing="missing decision receipt",
    )
    verify_ed25519_receipt(canonical_receipt_payload(packet), receipt, Path(receipt_pubkey))


def load(path: Path) -> dict:
    with path.open(encoding="utf-8") as source:
        packet = json.load(source)
    if not isinstance(packet, dict):
        raise InvalidPacket("packet must contain one JSON object")
    return packet


def self_test() -> None:
    if not MANDATORY_RELEASE_IDS <= REQUIRED_IDS:
        raise SystemExit("self-test failed: frozen mandatory IDs are not in the inventory")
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
    next(control for control in bad_evidence["controls"] if control["id"] in MANDATORY_RELEASE_IDS)["status"] = "verified"
    try:
        validate(bad_evidence)
    except InvalidPacket:
        pass
    else:
        raise SystemExit("self-test failed: evidence-free verification was accepted")
    demoted = copy.deepcopy(packet)
    next(control for control in demoted["controls"] if control["id"] in MANDATORY_RELEASE_IDS)["release_required"] = False
    try:
        validate(demoted)
    except InvalidPacket as error:
        if "required-control demotion" not in str(error):
            raise SystemExit(f"self-test failed: demotion not diagnosed: {error}")
    else:
        raise SystemExit("self-test failed: required-control demotion was accepted")
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        artifact = root / "artifact.bin"
        payload = b"self-test-artifact"
        artifact.write_bytes(payload)
        digest = hashlib.sha256(payload).hexdigest()
        expired = copy.deepcopy(packet)
        expired["candidate"] = {
            "source_commit": "c" * 40,
            "image_digest": "sha256:" + "d" * 64,
            "environment": "self-test-environment",
            "external_decision_receipt": "receipt.sig",
        }
        control = next(item for item in expired["controls"] if item["id"] == "engineering.signed-image-evidence")
        control["status"] = "verified"
        control["evidence"] = {
            "artifact_sha256": digest,
            "observed_at": "2000-01-01T00:00:00Z",
            "expires_at": "2000-01-02T00:00:00Z",
            "environment": "self-test-environment",
            "issuer": "self-test",
            "immutable_uri": "artifact.bin",
            "verification": "not-a-receipt",
            "source_commit": "c" * 40,
            "image_digest": "sha256:" + "d" * 64,
        }
        try:
            validate(expired, now=timestamp("2026-09-05T00:00:00Z", "now"), artifact_root=root)
        except InvalidPacket as error:
            if "expired evidence" not in str(error):
                raise SystemExit(f"self-test failed: expired evidence not diagnosed: {error}")
        else:
            raise SystemExit("self-test failed: expired evidence was accepted")
    print("PRODUCTION_ADMISSION_EVIDENCE_CHECKER_OK")


def run_cli(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(
        description="Validate a production-admission evidence packet. Schema-valid is not admitted.",
    )
    parser.add_argument("packet", nargs="?", type=Path)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--now", help="Injected UTC clock ending in Z")
    parser.add_argument("--artifact-root", type=Path)
    parser.add_argument("--receipt-pubkey", type=Path, help="Trusted Ed25519 public key PEM; required to admit")
    args = parser.parse_args(argv)
    if args.self_test:
        self_test()
        return
    if args.packet is None:
        parser.error("packet is required unless --self-test is used")
    try:
        value = load(args.packet)
        validate(
            value,
            now=timestamp(args.now, "--now") if args.now else None,
            artifact_root=args.artifact_root or args.packet.parent,
            receipt_pubkey=args.receipt_pubkey,
        )
    except (InvalidPacket, OSError, json.JSONDecodeError) as error:
        raise SystemExit(f"PRODUCTION_ADMISSION_EVIDENCE_REFUSED: {error}") from error
    if value["admission_status"] == "ADMITTED" and args.receipt_pubkey is None:
        raise SystemExit("PRODUCTION_ADMISSION_EVIDENCE_REFUSED: schema-valid is not admitted")
    print(f"PRODUCTION_ADMISSION_STATUS: {value['admission_status']}")


def _launched_as_cli() -> bool:
    return Path(sys.argv[0]).name in {"check_evidence_packet.py", Path(__file__).name}


if _launched_as_cli():
    run_cli()
