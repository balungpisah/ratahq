#!/usr/bin/env python3
"""Validate production-admission evidence packets.

Schema validity is not admission. V1 requires an injected Ed25519 receipt key.
V2 allows owner-delegated AI approval, bound to current operational evidence and
separate security/privacy reviews. V2 makes no claim of external independence.
"""
from __future__ import annotations

import argparse
import copy
import datetime as dt
import hashlib
import json
import os
import re
import stat
import subprocess
import sys
import tempfile
from pathlib import Path
from urllib.parse import unquote, urlparse

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from _gate_common import repo_root

ROOT = repo_root()
PACKET = ROOT / "operations/production-admission/evidence.json"
SHA256 = re.compile(r"^[0-9a-f]{64}$")
GIT_COMMIT = re.compile(r"^(?:[0-9a-f]{40}|[0-9a-f]{64})$")
IMAGE_DIGEST = re.compile(r"^sha256:[0-9a-f]{64}$")
RECEIPT_VERSION = "RATAHQ_ADMISSION_RECEIPT_V1"
MAX_ARTIFACT_BYTES = 32 * 1024 * 1024
MAX_PUBKEY_BYTES = 16 * 1024
ED25519_SIGNATURE_BYTES = 64
MAX_JSON_BYTES = 1024 * 1024
MAX_REVIEW_BYTES = 256 * 1024
POLICY = ROOT / "operations/production-admission/review-policy.json"
AI_POLICY_SHA256 = "b5bc8b3112306191253a02e87eff417f54be28bcc72751c4929a6242b753eb1d"
AI_PROFILE = "owner-delegated-ai"
AI_SCOPES = {
    "governance.security-review": ("security", {
        "trust-boundaries", "authentication-and-replay", "authorization-and-management",
        "tenant-isolation", "cryptographic-custody", "supply-chain-and-config",
        "ingress-and-input-bounds", "logging-and-redaction", "time-health",
        "restore-and-restart", "incident-and-rollback",
    }),
    "governance.privacy-review": ("privacy", {
        "data-inventory-and-purpose", "minimization-and-tenancy", "identifiers-logs-and-metrics",
        "retention-and-deletion", "access-and-disclosure", "processors-and-regions",
        "rights-and-incidents", "restore-and-redaction",
    }),
    "governance.ai-admission": ("admission", {
        "engineering-evidence", "operational-ownership", "key-custody",
        "security-and-privacy-reviews", "rollback-and-rollout", "readiness-applicability",
    }),
}
OPTIONAL_EXTERNAL_IDS = {
    "governance.independent-security-review", "governance.independent-privacy-review",
    "governance.signed-admission",
}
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
AI_REQUIRED_IDS = REQUIRED_IDS | set(AI_SCOPES)
AI_MANDATORY_IDS = (MANDATORY_RELEASE_IDS - OPTIONAL_EXTERNAL_IDS) | set(AI_SCOPES)
PACKET_FIELDS = {"schema_version", "admission_status", "updated_at", "candidate", "controls"}
CANDIDATE_FIELDS = {"source_commit", "image_digest", "environment", "external_decision_receipt"}
CONTROL_FIELDS = {"id", "group", "status", "release_required", "repository_artifacts", "evidence"}
EVIDENCE_FIELDS = {
    "artifact_sha256", "observed_at", "expires_at", "environment", "issuer",
    "immutable_uri", "verification", "source_commit", "image_digest",
}


class InvalidPacket(ValueError):
    pass


def read_bounded(path: Path, cap: int) -> bytes:
    before = path.lstat()
    if not stat.S_ISREG(before.st_mode):
        raise InvalidPacket(f"{path.name}: must be a regular file, not a symlink or device")
    if before.st_size > cap:
        raise InvalidPacket(f"{path.name}: exceeds size cap")
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
    with os.fdopen(fd, "rb") as handle:
        opened = os.fstat(handle.fileno())
        if not stat.S_ISREG(opened.st_mode) or (before.st_dev, before.st_ino) != (opened.st_dev, opened.st_ino):
            raise InvalidPacket(f"{path.name}: file changed during open")
        if opened.st_size > cap:
            raise InvalidPacket(f"{path.name}: exceeds size cap")
        value = handle.read(cap + 1)
    if len(value) > cap:
        raise InvalidPacket(f"{path.name}: exceeds size cap")
    return value


def json_object(blob: bytes) -> dict:
    try:
        decoded = blob.decode("utf-8")
    except UnicodeError as error:
        raise InvalidPacket("JSON must be UTF-8") from error
    # Bound nesting before the parser allocates containers, respecting string escapes.
    depth, in_string, escaped = 0, False, False
    for byte in blob:
        if in_string:
            if escaped:
                escaped = False
            elif byte == 92:
                escaped = True
            elif byte == 34:
                in_string = False
        elif byte == 34:
            in_string = True
        elif byte in (91, 123):
            depth += 1
            if depth > 24:
                raise InvalidPacket("JSON exceeds nesting cap")
        elif byte in (93, 125):
            depth -= 1

    def unique(pairs):
        result = {}
        for key, value in pairs:
            if key in result:
                raise InvalidPacket(f"duplicate JSON field: {key}")
            result[key] = value
        return result

    def reject_constant(value):
        raise InvalidPacket(f"invalid JSON constant: {value}")

    try:
        result = json.loads(decoded, object_pairs_hook=unique, parse_constant=reject_constant)
    except (ValueError, UnicodeError, RecursionError) as error:
        raise InvalidPacket(f"invalid JSON: {error}") from error
    if not isinstance(result, dict):
        raise InvalidPacket("packet must contain one JSON object")
    return result


def exact_fields(value: object, fields: set[str], label: str) -> dict:
    result = refuse_unknown(value, fields, label)
    if set(result) != fields:
        raise InvalidPacket(f"{label}: missing fields {sorted(fields - set(result))}")
    return result


def timestamp(value: object, field: str) -> dt.datetime:
    if not isinstance(value, str) or re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}(?:\.[0-9]{1,6})?Z", value) is None:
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


def require_candidate(candidate: dict, external_receipt: bool = True) -> None:
    source = require_token(candidate.get("source_commit"), "candidate.source_commit")
    image = require_token(candidate.get("image_digest"), "candidate.image_digest")
    require_token(candidate.get("environment"), "candidate.environment")
    if external_receipt:
        require_token(candidate.get("external_decision_receipt"), "candidate.external_decision_receipt")
    if GIT_COMMIT.fullmatch(source) is None or IMAGE_DIGEST.fullmatch(image) is None:
        raise InvalidPacket("candidate binding is incomplete")


def candidate_complete(candidate: dict, external_receipt: bool = True) -> bool:
    try:
        require_candidate(candidate, external_receipt)
    except InvalidPacket:
        return False
    return True


def resolve_local_file(uri: str, artifact_root: Path, label: str, *, missing: str) -> Path:
    if not uri or uri == "UNASSIGNED":
        raise InvalidPacket(f"{label}: {missing}")
    if "://" in uri:
        parsed = urlparse(uri)
        if parsed.scheme != "file" or parsed.netloc not in {"", "localhost"} or parsed.path == "" or parsed.query or parsed.fragment:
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


def file_sha256(path: Path, label: str, cap: int = MAX_ARTIFACT_BYTES) -> str:
    return hashlib.sha256(read_bounded(path, cap)).hexdigest()


def evidence_index_sha256(packet: dict, control_ids: set[str] | None = None) -> str:
    rows = []
    for control in packet["controls"]:
        if control["id"] not in (MANDATORY_RELEASE_IDS if control_ids is None else control_ids):
            continue
        if control["status"] != "verified" or "evidence" not in control:
            raise InvalidPacket(f"evidence index requires verified control {control['id']}")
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
    signature_bytes = read_bounded(signature_path, ED25519_SIGNATURE_BYTES)
    public_key_bytes = read_bounded(pubkey_path, MAX_PUBKEY_BYTES)
    if len(signature_bytes) != ED25519_SIGNATURE_BYTES:
        raise InvalidPacket("decision receipt signature is not an Ed25519 signature")
    try:
        with tempfile.TemporaryDirectory() as tmp:
            payload_path = Path(tmp) / "receipt-payload"
            payload_path.write_bytes(payload)
            # OpenSSL sees the same bounded bytes that were checked above, even if
            # a caller changes the original files during verification.
            key_copy = Path(tmp) / "public-key.pem"
            signature_copy = Path(tmp) / "signature.bin"
            key_copy.write_bytes(public_key_bytes)
            signature_copy.write_bytes(signature_bytes)
            result = subprocess.run(
                [
                    "openssl", "pkeyutl", "-verify", "-pubin",
                    "-inkey", str(key_copy),
                    "-rawin", "-in", str(payload_path),
                    "-sigfile", str(signature_copy),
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
    external_receipt: bool = True,
    artifact_cap: int = MAX_ARTIFACT_BYTES,
) -> None:
    control_id = control["id"]
    require_candidate(candidate, external_receipt)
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
    digest = file_sha256(artifact, control_id, artifact_cap)
    if digest != evidence["artifact_sha256"]:
        raise InvalidPacket(f"{control_id}: digest mismatch")


def ai_evidence_index(packet: dict, scope: str) -> str:
    # Review the ten operational controls first. The admission report also binds
    # both reviews. Excluding the report itself avoids a self-referential digest.
    ids = AI_MANDATORY_IDS - (set(AI_SCOPES) if scope != "admission" else {"governance.ai-admission"})
    return evidence_index_sha256(packet, ids)


def validate_ai_review(control: dict, packet: dict, root: Path) -> None:
    evidence = control["evidence"]
    path = resolve_local_file(evidence["immutable_uri"], root, control["id"], missing="missing AI review")
    blob = read_bounded(path, MAX_REVIEW_BYTES)
    if hashlib.sha256(blob).hexdigest() != evidence["artifact_sha256"]:
        raise InvalidPacket("AI review digest mismatch")
    report = exact_fields(json_object(blob), {
        "schema_version", "policy_sha256", "scope", "release_scope", "candidate", "reviewer",
        "observed_at", "expires_at", "verdict", "unresolved_blockers", "unresolved_majors",
        "findings", "coverage", "checks", "limitations", "evidence_index_sha256",
    }, "AI review")
    scope, topics = AI_SCOPES[control["id"]]
    expected = {
        "schema_version": "ratahq.production-ai-review.v2",
        "policy_sha256": AI_POLICY_SHA256, "scope": scope,
        "release_scope": "production-ratahq-core", "candidate": packet["candidate"],
        "observed_at": evidence["observed_at"], "expires_at": evidence["expires_at"],
        "verdict": "APPROVE", "evidence_index_sha256": ai_evidence_index(packet, scope),
    }
    for key, value in expected.items():
        if report[key] != value:
            raise InvalidPacket(f"AI {scope} review: wrong {key}")
    reviewer = exact_fields(report["reviewer"], {
        "kind", "identity", "authority", "organizational_independence", "exclusive_key_custody", "conflicts",
    }, "reviewer")
    for key, value in {
        "kind": "ai-agent", "authority": "repository-owner-delegated",
        "organizational_independence": "not-claimed", "exclusive_key_custody": "not-claimed",
    }.items():
        if reviewer[key] != value:
            raise InvalidPacket(f"reviewer: wrong {key}")
    for key in ("identity", "conflicts"):
        require_token(reviewer[key], f"reviewer.{key}")
    require_token(report["limitations"], "limitations")

    findings = report["findings"]
    if not isinstance(findings, list) or len(findings) > 256:
        raise InvalidPacket("findings must be a bounded list")
    seen, counts = set(), {"Blocker": 0, "Major": 0}
    for finding in findings:
        exact_fields(finding, {"id", "severity", "status", "description", "evidence", "resolution"}, "finding")
        finding_id = require_token(finding["id"], "finding.id")
        if finding_id in seen:
            raise InvalidPacket("duplicate finding ID")
        seen.add(finding_id)
        if finding["severity"] not in ("Blocker", "Major", "Minor", "Note") or finding["status"] not in ("resolved", "unresolved"):
            raise InvalidPacket("invalid finding severity or status")
        for key in ("description", "evidence"):
            require_token(finding[key], f"finding.{key}")
        if finding["status"] == "resolved":
            require_token(finding["resolution"], "finding.resolution")
        elif finding["resolution"] is not None:
            raise InvalidPacket("unresolved finding must have null resolution")
        if finding["status"] == "unresolved" and finding["severity"] in counts:
            counts[finding["severity"]] += 1
    for key, severity in (("unresolved_blockers", "Blocker"), ("unresolved_majors", "Major")):
        if type(report[key]) is not int or report[key] != counts[severity] or report[key] != 0:
            raise InvalidPacket(f"AI {scope} review: {key} must match findings and be zero")

    checks = report["checks"]
    if not isinstance(checks, list) or not 1 <= len(checks) <= 128:
        raise InvalidPacket("AI review requires a bounded, nonempty check register")
    check_ids = set()
    for check in checks:
        exact_fields(check, {"id", "command", "outcome", "immutable_uri", "artifact_sha256"}, "check")
        check_id = require_token(check["id"], "check.id")
        require_token(check["command"], "check.command")
        if check_id in check_ids or check["outcome"] != "PASS":
            raise InvalidPacket("AI review checks must be unique and pass")
        check_ids.add(check_id)
        uri = require_token(check["immutable_uri"], "check.immutable_uri")
        artifact = resolve_local_file(uri, root, check_id, missing="missing check evidence")
        if file_sha256(artifact, check_id) != check["artifact_sha256"]:
            raise InvalidPacket("AI review check digest mismatch")
    coverage = exact_fields(report["coverage"], topics, "coverage")
    for topic, item in coverage.items():
        exact_fields(item, {"status", "rationale", "check_ids"}, topic)
        if item["status"] not in ("examined", "not-applicable"):
            raise InvalidPacket(f"{topic}: unexamined coverage")
        # Admission assesses every prerequisite even when a product feature is absent.
        if scope == "admission" and item["status"] != "examined":
            raise InvalidPacket(f"{topic}: admission coverage cannot be waived")
        require_token(item["rationale"], f"{topic}.rationale")
        refs = item["check_ids"]
        if not isinstance(refs, list) or not refs or not all(isinstance(ref, str) and ref in check_ids for ref in refs):
            raise InvalidPacket(f"{topic}: missing coverage evidence")


def validate(
    packet: dict,
    check_files: bool = True,
    now: dt.datetime | None = None,
    artifact_root: Path | None = None,
    receipt_pubkey: Path | None = None,
) -> None:
    if not isinstance(packet, dict) or type(packet.get("schema_version")) is not int or packet["schema_version"] not in (1, 2):
        raise InvalidPacket("schema_version must be 1 or 2")
    ai = packet["schema_version"] == 2
    exact_fields(packet, PACKET_FIELDS | ({"admission_profile", "policy_sha256"} if ai else set()), "packet")
    if ai:
        if packet["admission_profile"] != AI_PROFILE or packet["policy_sha256"] != AI_POLICY_SHA256:
            raise InvalidPacket("unknown AI admission policy")
        if hashlib.sha256(read_bounded(POLICY, 16 * 1024)).hexdigest() != AI_POLICY_SHA256:
            raise InvalidPacket("AI admission policy digest mismatch")
        if receipt_pubkey is not None:
            raise InvalidPacket("v2 uses AI approval; --receipt-pubkey applies only to v1")
    required_ids = AI_REQUIRED_IDS if ai else REQUIRED_IDS
    mandatory_ids = AI_MANDATORY_IDS if ai else MANDATORY_RELEASE_IDS
    timestamp(packet.get("updated_at"), "updated_at")
    clock = utc_now(now)
    root = (artifact_root or ROOT).resolve()
    candidate = exact_fields(packet.get("candidate"), CANDIDATE_FIELDS - ({"external_decision_receipt"} if ai else set()), "candidate")
    controls = packet.get("controls")
    if not isinstance(controls, list):
        raise InvalidPacket("controls must be a list")
    ids = []
    for control in controls:
        if not isinstance(control, dict):
            raise InvalidPacket("control entries must be objects")
        refuse_unknown(control, CONTROL_FIELDS, str(control.get("id", "control")))
        ids.append(require_token(control.get("id"), "control.id"))
    if len(ids) != len(controls) or len(ids) != len(set(ids)) or set(ids) != required_ids:
        raise InvalidPacket("control inventory is incomplete, duplicated, or widened")
    for control in controls:
        control_id = control["id"]
        group = control.get("group")
        if group not in ("engineering", "operations", "governance") or not control_id.startswith(group + "."):
            raise InvalidPacket(f"{control_id}: invalid group")
        status = control.get("status")
        if status not in ("prepared", "pending", "verified", "not-applicable"):
            raise InvalidPacket(f"{control_id}: invalid status")
        flag = control.get("release_required")
        if not isinstance(flag, bool):
            raise InvalidPacket(f"{control_id}: release_required must be a boolean")
        mandatory = control_id in mandatory_ids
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
            validate_verified_evidence(
                control, candidate, clock, root, external_receipt=not ai,
                artifact_cap=MAX_REVIEW_BYTES if ai and control_id in AI_SCOPES else MAX_ARTIFACT_BYTES,
            )
        elif "evidence" in control:
            raise InvalidPacket(f"{control_id}: only verified controls may carry evidence")

    if ai:
        for control in controls:
            if control["id"] in AI_SCOPES and control["status"] == "verified":
                validate_ai_review(control, packet, root)

    if packet.get("admission_status") not in ("NOT_ADMITTED", "ADMITTED"):
        raise InvalidPacket("admission_status is invalid")
    if packet.get("admission_status") != "ADMITTED":
        return

    by_id = {control["id"]: control for control in controls}
    unverified = [control_id for control_id in sorted(mandatory_ids) if by_id[control_id]["status"] != "verified"]
    if unverified:
        raise InvalidPacket(f"ADMITTED requires frozen mandatory controls verified; unmet {unverified}")
    if not candidate_complete(candidate, external_receipt=not ai):
        raise InvalidPacket("ADMITTED requires every release control and exact candidate binding")
    if ai:
        return
    if receipt_pubkey is None:
        raise InvalidPacket("ADMITTED requires an injected receipt public key; schema-valid is not admitted")
    receipt = resolve_local_file(
        str(candidate["external_decision_receipt"]), root, "decision-receipt", missing="missing decision receipt",
    )
    verify_ed25519_receipt(canonical_receipt_payload(packet), receipt, Path(receipt_pubkey))


def load(path: Path) -> dict:
    return json_object(read_bounded(path, MAX_JSON_BYTES))


def packet_clock(packet: dict) -> dt.datetime:
    """When the packet says it was assembled.

    Development checks judge the stored packet as of this instant, so they do not
    change with the calendar. A release (--require-admitted) uses the real clock.
    """
    return timestamp(packet.get("updated_at"), "updated_at")


def earliest_expiry(packet: dict) -> dt.datetime | None:
    return min(
        (timestamp(control["evidence"]["expires_at"], f"{control['id']}.expires_at")
         for control in packet["controls"] if control["status"] == "verified"),
        default=None,
    )


def report_lapse(packet: dict) -> None:
    """Say on stderr, without failing, that the stored evidence has expired."""
    expires = earliest_expiry(packet)
    if expires is None or expires > utc_now(None):
        return
    annotation = "::warning title=Production admission lapsed::" if os.environ.get("GITHUB_ACTIONS") == "true" else ""
    print(
        f"{annotation}PRODUCTION_ADMISSION_LAPSED: stored evidence expired at {expires.isoformat()}; "
        "--require-admitted refuses it until the owner renews it on the real host",
        file=sys.stderr,
    )


def self_test() -> None:
    if not MANDATORY_RELEASE_IDS <= REQUIRED_IDS:
        raise SystemExit("self-test failed: frozen mandatory IDs are not in the inventory")
    packet = load(PACKET)
    as_of = packet_clock(packet)
    validate(packet, now=as_of, artifact_root=PACKET.parent)
    bad_admission = copy.deepcopy(packet)
    bad_admission["admission_status"] = "ADMITTED"
    unmet = next(
        control for control in bad_admission["controls"] if control["id"] in MANDATORY_RELEASE_IDS
    )
    unmet["status"] = "pending"
    unmet.pop("evidence", None)
    try:
        validate(bad_admission, now=as_of, artifact_root=PACKET.parent)
    except InvalidPacket:
        pass
    else:
        raise SystemExit("self-test failed: unsupported admission was accepted")
    bad_evidence = copy.deepcopy(packet)
    stripped = next(
        control for control in bad_evidence["controls"] if control["id"] in MANDATORY_RELEASE_IDS
    )
    stripped["status"] = "verified"
    stripped.pop("evidence", None)
    try:
        validate(bad_evidence, now=as_of, artifact_root=PACKET.parent)
    except InvalidPacket:
        pass
    else:
        raise SystemExit("self-test failed: evidence-free verification was accepted")
    demoted = copy.deepcopy(packet)
    next(control for control in demoted["controls"] if control["id"] in MANDATORY_RELEASE_IDS)["release_required"] = False
    try:
        validate(demoted, now=as_of, artifact_root=PACKET.parent)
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
        if expired["schema_version"] == 2:
            del expired["candidate"]["external_decision_receipt"]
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
    report_lapse(packet)


def run_cli(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(
        description="Validate a production-admission evidence packet. Schema-valid is not admitted.",
    )
    parser.add_argument("packet", nargs="?", type=Path)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--self-test", action="store_true", help="Development gate: check the stored packet as of its own updated_at")
    parser.add_argument("--now", help="Injected UTC clock ending in Z")
    parser.add_argument("--artifact-root", type=Path)
    parser.add_argument("--receipt-pubkey", type=Path, help="Trusted Ed25519 public key PEM; required for v1")
    mode.add_argument("--require-admitted", action="store_true", help="Release gate: refuse preparation-only packets")
    parser.add_argument("--expected-source-commit")
    parser.add_argument("--expected-image-digest")
    parser.add_argument("--expected-environment")
    parser.add_argument("--print-ai-evidence-index", choices=("review", "admission"))
    args = parser.parse_args(argv)
    if args.require_admitted and args.now is not None:
        parser.error("release gate uses the current clock; --now is for offline validation/tests only")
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
        expected = {
            "source_commit": args.expected_source_commit,
            "image_digest": args.expected_image_digest,
            "environment": args.expected_environment,
        }
        if args.require_admitted:
            if value["admission_status"] != "ADMITTED":
                raise InvalidPacket("release requires ADMITTED; preparation is not admission")
            if not all(expected.values()):
                raise InvalidPacket("release requires expected source commit, image digest and environment")
        for key, match in expected.items():
            if match is not None and value["candidate"][key] != match:
                raise InvalidPacket(f"release target mismatch: {key}")
        if args.print_ai_evidence_index:
            if value["schema_version"] != 2:
                raise InvalidPacket("AI evidence index requires v2")
            print("AI_EVIDENCE_INDEX_SHA256: " + ai_evidence_index(value, args.print_ai_evidence_index))
    except (InvalidPacket, OSError, json.JSONDecodeError) as error:
        raise SystemExit(f"PRODUCTION_ADMISSION_EVIDENCE_REFUSED: {error}") from error
    if value["schema_version"] == 2:
        print("PRODUCTION_ADMISSION_ASSURANCE: owner-delegated-ai; external independence not claimed")
    print(f"PRODUCTION_ADMISSION_STATUS: {value['admission_status']}")


def _launched_as_cli() -> bool:
    return Path(sys.argv[0]).name in {"check_evidence_packet.py", Path(__file__).name}


if _launched_as_cli():
    run_cli()
