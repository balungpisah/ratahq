#!/usr/bin/env python3
"""Independent admission-packet regressions.

Packet construction lives only in this file. It does not call the verifier's
canonicalization helpers, and it does not reuse the probe's 0-digest/"trust me"
fabrication. Each defect case starts from a current, bound, hashed artifact and
changes one axis.
"""
from __future__ import annotations

import contextlib
import hashlib
import importlib.util
import io
import json
import subprocess
import sys
import tempfile
import unittest
from copy import deepcopy
from datetime import datetime, timedelta, timezone
from pathlib import Path
from unittest.mock import Mock, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from _gate_common import repo_root

ROOT = repo_root()
CHECKER_PATH = Path(__file__).with_name("check_evidence_packet.py")
PROBE = ROOT / "audit/2026-09-05/probe_admission.py"
REPO_PACKET = ROOT / "operations/production-admission/evidence.json"
LEGACY_PACKET = Path(__file__).with_name("fixtures") / "evidence-external-v1.json"
FIXTURE_ARTIFACT = Path(__file__).with_name("fixtures") / "artifact.txt"

COMMIT = "1" * 40
IMAGE = "sha256:" + "2" * 64
ENVIRONMENT = "fixture-environment"
NOW = datetime(2026, 9, 5, 12, 0, 0, tzinfo=timezone.utc)
NOW_TEXT = "2026-09-05T12:00:00Z"
OBSERVED = "2026-09-05T11:00:00Z"
EXPIRES = "2026-09-06T12:00:00Z"
MANDATORY = (
    "engineering.signed-image-evidence",
    "engineering.real-host-tls-ingress",
    "engineering.real-host-clock-observation",
    "engineering.real-alert-delivery",
    "engineering.real-encrypted-backup-restore",
    "operations.assigned-and-accepted-roles",
    "operations.channels-and-escalation-live",
    "operations.access-secret-breakglass-drills",
    "operations.keys-in-governed-custody",
    "governance.independent-security-review",
    "governance.independent-privacy-review",
    "governance.custody-ceremony",
    "governance.signed-admission",
)
DEFECTS = (
    "expired",
    "future-observed",
    "wrong-environment",
    "wrong-candidate",
    "missing-artifact",
    "digest-mismatch",
    "required-control-demotion",
)
ADMITTED_REACHABLE = False

SPEC = importlib.util.spec_from_file_location("check_evidence_packet", CHECKER_PATH)
if SPEC is None or SPEC.loader is None:
    raise RuntimeError(f"cannot import {CHECKER_PATH}")
CHECKER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECKER)


def repo_packet() -> dict:
    # V1 stays a separately tested contract when the active template selects v2.
    return json.loads(LEGACY_PACKET.read_text(encoding="utf-8"))


def repo_packet_expiry() -> datetime:
    packet = json.loads(REPO_PACKET.read_text(encoding="utf-8"))
    if packet["admission_status"] != "ADMITTED":
        raise unittest.SkipTest("the stored packet is not admitted, so it has no admission to expire")
    return min(
        datetime.fromisoformat(control["evidence"]["expires_at"].replace("Z", "+00:00"))
        for control in packet["controls"] if "evidence" in control
    )


def release_arguments() -> list[str]:
    candidate = json.loads(REPO_PACKET.read_text(encoding="utf-8"))["candidate"]
    return [
        str(REPO_PACKET), "--require-admitted",
        "--expected-source-commit", candidate["source_commit"],
        "--expected-image-digest", candidate["image_digest"],
        "--expected-environment", candidate["environment"],
    ]


def cli_at(clock: datetime, *args: str) -> tuple[str, str]:
    """Run the CLI with every read of the real clock answered by `clock`."""
    stdout, stderr = io.StringIO(), io.StringIO()
    injected = CHECKER.utc_now
    with patch.object(CHECKER, "utc_now", lambda now: clock if now is None else injected(now)):
        with contextlib.redirect_stdout(stdout), contextlib.redirect_stderr(stderr):
            CHECKER.run_cli(list(args))
    return stdout.getvalue(), stderr.getvalue()


def independent_artifact_bytes() -> bytes:
    return FIXTURE_ARTIFACT.read_bytes()


def independent_digest() -> str:
    return hashlib.sha256(independent_artifact_bytes()).hexdigest()


def write_artifact(directory: Path) -> str:
    path = directory / "artifact.bin"
    path.write_bytes(independent_artifact_bytes())
    return independent_digest()


def evidence(digest: str, **overrides: object) -> dict:
    body = {
        "artifact_sha256": digest,
        "observed_at": OBSERVED,
        "expires_at": EXPIRES,
        "environment": ENVIRONMENT,
        "issuer": "independent-fixture",
        "immutable_uri": "artifact.bin",
        "verification": "statement-id-not-a-receipt",
        "source_commit": COMMIT,
        "image_digest": IMAGE,
    }
    body.update(overrides)
    return body


def bound_candidate(**overrides: object) -> dict:
    body = {
        "source_commit": COMMIT,
        "image_digest": IMAGE,
        "environment": ENVIRONMENT,
        "external_decision_receipt": "receipt.sig",
    }
    body.update(overrides)
    return body


def one_verified(digest: str) -> dict:
    packet = repo_packet()
    packet["candidate"] = bound_candidate()
    packet["admission_status"] = "NOT_ADMITTED"
    control = next(item for item in packet["controls"] if item["id"] == "engineering.signed-image-evidence")
    control["status"] = "verified"
    control["evidence"] = evidence(digest)
    return packet


def signed_image(packet: dict) -> dict:
    return next(item for item in packet["controls"] if item["id"] == "engineering.signed-image-evidence")


def all_mandatory_verified(digest: str, admitted: bool) -> dict:
    packet = repo_packet()
    packet["candidate"] = bound_candidate()
    packet["admission_status"] = "ADMITTED" if admitted else "NOT_ADMITTED"
    for control in packet["controls"]:
        if control["id"] in MANDATORY:
            control["status"] = "verified"
            control["evidence"] = evidence(digest)
    return packet


def independent_index_digest(packet: dict) -> str:
    fields = (
        "artifact_sha256",
        "environment",
        "expires_at",
        "image_digest",
        "immutable_uri",
        "issuer",
        "observed_at",
        "source_commit",
        "verification",
    )
    rows = []
    for control in packet["controls"]:
        if control["id"] not in MANDATORY:
            continue
        item = control["evidence"]
        row = {"id": control["id"]}
        row.update({field: item[field] for field in fields})
        rows.append(row)
    rows.sort(key=lambda row: row["id"])
    blob = json.dumps(rows, separators=(",", ":"), sort_keys=True).encode("utf-8")
    return hashlib.sha256(blob).hexdigest()


def independent_receipt_bytes(packet: dict) -> bytes:
    candidate = packet["candidate"]
    digest = independent_index_digest(packet)
    return (
        "RATAHQ_ADMISSION_RECEIPT_V1\n"
        f"source_commit={candidate['source_commit']}\n"
        f"image_digest={candidate['image_digest']}\n"
        f"environment={candidate['environment']}\n"
        f"evidence_index_sha256={digest}\n"
    ).encode("utf-8")


def openssl(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(["openssl", *args], capture_output=True, check=True, timeout=15)


def generate_and_sign(directory: Path, payload: bytes) -> tuple[Path, Path]:
    secret = directory / "secret.pem"
    public = directory / "public.pem"
    signature = directory / "receipt.sig"
    payload_path = directory / "payload.bin"
    openssl("genpkey", "-algorithm", "Ed25519", "-out", str(secret))
    openssl("pkey", "-in", str(secret), "-pubout", "-out", str(public))
    payload_path.write_bytes(payload)
    openssl("pkeyutl", "-sign", "-inkey", str(secret), "-rawin", "-in", str(payload_path), "-out", str(signature))
    return public, signature


def refuse(packet: dict, artifact_root: Path, needle: str, absent: tuple[str, ...] = (), **kwargs) -> str:
    with unittest.TestCase().assertRaises(CHECKER.InvalidPacket) as ctx:
        CHECKER.validate(packet, now=NOW, artifact_root=artifact_root, **kwargs)
    message = str(ctx.exception)
    if needle not in message:
        raise AssertionError(f"expected {needle!r} in {message!r}")
    for item in absent:
        if item in message:
            raise AssertionError(f"independent case leaked {item!r} in {message!r}")
    return message


class AdmissionTests(unittest.TestCase):
    def test_repository_packet_validates(self) -> None:
        packet = json.loads(REPO_PACKET.read_text(encoding="utf-8"))
        self.assertIn(packet["admission_status"], {"NOT_ADMITTED", "ADMITTED"})
        CHECKER.validate(packet, now=CHECKER.packet_clock(packet), artifact_root=REPO_PACKET.parent)

    def test_development_check_gives_the_same_answer_at_any_date(self) -> None:
        expiry = repo_packet_expiry()
        for clock, lapsed in (
            (datetime(2000, 1, 1, tzinfo=timezone.utc), False),
            (expiry - timedelta(seconds=1), False),
            (expiry, True),
            (datetime(2126, 1, 1, tzinfo=timezone.utc), True),
        ):
            with self.subTest(clock=clock):
                stdout, stderr = cli_at(clock, "--self-test")
                self.assertEqual(stdout, "PRODUCTION_ADMISSION_EVIDENCE_CHECKER_OK\n")
                self.assertEqual("PRODUCTION_ADMISSION_LAPSED" in stderr, lapsed, stderr)

    def test_release_check_refuses_the_stored_packet_once_it_expires(self) -> None:
        expiry = repo_packet_expiry()
        stdout, _ = cli_at(expiry - timedelta(seconds=1), *release_arguments())
        self.assertIn("PRODUCTION_ADMISSION_STATUS: ADMITTED", stdout)
        with self.assertRaisesRegex(SystemExit, "PRODUCTION_ADMISSION_EVIDENCE_REFUSED: .*expired evidence"):
            cli_at(expiry, *release_arguments())

    def test_release_check_uses_the_real_clock(self) -> None:
        if datetime.now(timezone.utc) < repo_packet_expiry():
            self.skipTest("the stored evidence has been renewed and is current")
        result = subprocess.run(
            [sys.executable, str(CHECKER_PATH), *release_arguments()],
            capture_output=True, text=True, timeout=30,
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("expired evidence", result.stderr)
        self.assertNotIn("PRODUCTION_ADMISSION_STATUS", result.stdout)

    def test_one_current_bound_verified_control_is_schema_valid_without_admission(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            digest = write_artifact(root)
            CHECKER.validate(one_verified(digest), now=NOW, artifact_root=root)

    def test_expired_fails_independently(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            digest = write_artifact(root)
            packet = one_verified(digest)
            signed_image(packet)["evidence"]["expires_at"] = "2026-09-05T11:30:00Z"
            refuse(
                packet, root, "expired evidence",
                absent=("future-observed", "wrong-environment", "wrong-candidate", "missing evidence artifact", "digest mismatch", "required-control demotion"),
            )

    def test_future_observed_fails_independently(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            digest = write_artifact(root)
            packet = one_verified(digest)
            signed_image(packet)["evidence"]["observed_at"] = "2026-09-05T13:00:00Z"
            signed_image(packet)["evidence"]["expires_at"] = "2026-09-06T13:00:00Z"
            refuse(
                packet, root, "future-observed",
                absent=("expired evidence", "wrong-environment", "wrong-candidate", "missing evidence artifact", "digest mismatch", "required-control demotion"),
            )

    def test_wrong_environment_fails_independently(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            digest = write_artifact(root)
            packet = one_verified(digest)
            signed_image(packet)["evidence"]["environment"] = "other-environment"
            refuse(
                packet, root, "wrong-environment",
                absent=("expired evidence", "future-observed", "wrong-candidate", "missing evidence artifact", "digest mismatch", "required-control demotion"),
            )

    def test_wrong_candidate_fails_independently(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            digest = write_artifact(root)
            packet = one_verified(digest)
            signed_image(packet)["evidence"]["source_commit"] = "3" * 40
            refuse(
                packet, root, "wrong-candidate",
                absent=("expired evidence", "future-observed", "wrong-environment", "missing evidence artifact", "digest mismatch", "required-control demotion"),
            )

    def test_missing_artifact_fails_independently(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            digest = write_artifact(root)
            packet = one_verified(digest)
            signed_image(packet)["evidence"]["immutable_uri"] = "missing.bin"
            refuse(
                packet, root, "missing evidence artifact",
                absent=("expired evidence", "future-observed", "wrong-environment", "wrong-candidate", "digest mismatch", "required-control demotion"),
            )

    def test_digest_mismatch_fails_independently(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            digest = write_artifact(root)
            self.assertNotEqual(digest, "e" * 64)
            packet = one_verified(digest)
            signed_image(packet)["evidence"]["artifact_sha256"] = "e" * 64
            refuse(
                packet, root, "digest mismatch",
                absent=("expired evidence", "future-observed", "wrong-environment", "wrong-candidate", "missing evidence artifact", "required-control demotion"),
            )

    def test_required_control_demotion_fails_independently(self) -> None:
        packet = repo_packet()
        target = next(control for control in packet["controls"] if control["id"] == "governance.signed-admission")
        target["release_required"] = False
        refuse(
            packet, ROOT, "required-control demotion",
            absent=("expired evidence", "future-observed", "wrong-environment", "wrong-candidate", "missing evidence artifact", "digest mismatch"),
        )

    def test_wrong_candidate_image_digest_fails_independently(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            digest = write_artifact(root)
            packet = one_verified(digest)
            signed_image(packet)["evidence"]["image_digest"] = "sha256:" + "3" * 64
            refuse(
                packet, root, "wrong-candidate",
                absent=("expired evidence", "future-observed", "wrong-environment", "missing evidence artifact", "digest mismatch", "required-control demotion"),
            )

    def test_remote_artifact_uri_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            digest = write_artifact(root)
            packet = one_verified(digest)
            signed_image(packet)["evidence"]["immutable_uri"] = "https://example.invalid/artifact.bin"
            refuse(packet, root, "not a local file", absent=("digest mismatch", "required-control demotion"))

    def test_newline_in_environment_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            digest = write_artifact(root)
            packet = one_verified(digest)
            packet["candidate"]["environment"] = "fixture-environment\nextra"
            signed_image(packet)["evidence"]["environment"] = "fixture-environment\nextra"
            refuse(packet, root, "disallowed control character")

    def test_wrong_pubkey_does_not_admit(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            digest = write_artifact(root)
            packet = all_mandatory_verified(digest, admitted=True)
            generate_and_sign(root, independent_receipt_bytes(packet))
            other_secret = root / "other-secret.pem"
            other_public = root / "other-public.pem"
            openssl("genpkey", "-algorithm", "Ed25519", "-out", str(other_secret))
            openssl("pkey", "-in", str(other_secret), "-pubout", "-out", str(other_public))
            with self.assertRaises(CHECKER.InvalidPacket) as ctx:
                CHECKER.validate(packet, now=NOW, artifact_root=root, receipt_pubkey=other_public)
            self.assertIn("receipt signature verification failed", str(ctx.exception))

    def test_unknown_field_and_nonboolean_flag_fail(self) -> None:
        packet = repo_packet()
        packet["extra"] = True
        with self.assertRaises(CHECKER.InvalidPacket) as extra:
            CHECKER.validate(packet, now=NOW)
        self.assertIn("unknown field", str(extra.exception))
        flag = repo_packet()
        flag["controls"][0]["release_required"] = 1
        with self.assertRaises(CHECKER.InvalidPacket) as typed:
            CHECKER.validate(flag, now=NOW)
        self.assertIn("release_required must be a boolean", str(typed.exception))

    def test_schema_complete_admitted_without_pubkey_is_refused(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            digest = write_artifact(root)
            packet = all_mandatory_verified(digest, admitted=True)
            (root / "receipt.sig").write_bytes(b"\x00" * 64)
            with self.assertRaises(CHECKER.InvalidPacket) as ctx:
                CHECKER.validate(packet, now=NOW, artifact_root=root)
            self.assertIn("injected receipt public key", str(ctx.exception))
            packet_path = root / "packet.json"
            packet_path.write_text(json.dumps(packet), encoding="utf-8")
            result = subprocess.run(
                [sys.executable, str(CHECKER_PATH), str(packet_path), "--now", NOW_TEXT, "--artifact-root", str(root)],
                capture_output=True, text=True, timeout=30,
            )
            combined = result.stdout + result.stderr
            self.assertNotEqual(result.returncode, 0)
            self.assertNotIn("PRODUCTION_ADMISSION_STATUS: ADMITTED", combined)
            self.assertIn("PRODUCTION_ADMISSION_EVIDENCE_REFUSED", combined)

    def test_test_key_signed_complete_fixture_is_admitted_only_with_verified_signature(self) -> None:
        global ADMITTED_REACHABLE
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            digest = write_artifact(root)
            packet = all_mandatory_verified(digest, admitted=True)
            public, signature = generate_and_sign(root, independent_receipt_bytes(packet))
            self.assertEqual(signature.name, "receipt.sig")
            CHECKER.validate(packet, now=NOW, artifact_root=root, receipt_pubkey=public)
            tampered = deepcopy(packet)
            tampered["candidate"]["environment"] = "tampered-environment"
            for control in tampered["controls"]:
                if control["id"] in MANDATORY:
                    control["evidence"]["environment"] = "tampered-environment"
            with self.assertRaises(CHECKER.InvalidPacket) as ctx:
                CHECKER.validate(tampered, now=NOW, artifact_root=root, receipt_pubkey=public)
            self.assertIn("receipt signature verification failed", str(ctx.exception))
            packet_path = root / "packet.json"
            packet_path.write_text(json.dumps(packet), encoding="utf-8")
            admitted = subprocess.run(
                [
                    sys.executable, str(CHECKER_PATH), str(packet_path),
                    "--now", NOW_TEXT, "--artifact-root", str(root),
                    "--receipt-pubkey", str(public),
                ],
                capture_output=True, text=True, timeout=30,
            )
            self.assertEqual(admitted.returncode, 0, admitted.stdout + admitted.stderr)
            self.assertIn("PRODUCTION_ADMISSION_STATUS: ADMITTED", admitted.stdout)
            ADMITTED_REACHABLE = True

    def test_preserved_probe_counterexamples_are_refused(self) -> None:
        result = subprocess.run(
            [sys.executable, str(PROBE)],
            cwd=str(ROOT), capture_output=True, text=True, timeout=60,
        )
        combined = result.stdout + result.stderr
        self.assertIn("PRODUCTION_ADMISSION_EVIDENCE_CHECKER_OK", combined)
        self.assertNotIn("COUNTEREXAMPLE ACCEPTED", combined)
        self.assertEqual(result.returncode, 1, combined)
        self.assertIn("PROBE_COUNTEREXAMPLES refused=2 accepted=0", combined)

    def test_preserved_probe_checker_errors_surface(self) -> None:
        probe = compile(PROBE.read_text(encoding="utf-8"), str(PROBE), "exec")
        for error in (TypeError("checker signature changed"), RuntimeError("checker crashed")):
            with self.subTest(error=type(error).__name__):
                module = {
                    "InvalidPacket": CHECKER.InvalidPacket,
                    "validate": Mock(side_effect=error),
                }
                with patch("runpy.run_path", return_value=module), patch.object(sys, "argv", []):
                    with self.assertRaises(type(error)):
                        exec(probe, {"__file__": str(PROBE)})
        with patch("runpy.run_path", return_value={"InvalidPacket": CHECKER.InvalidPacket}):
            with patch.object(sys, "argv", []), self.assertRaises(KeyError):
                exec(probe, {"__file__": str(PROBE)})


if __name__ == "__main__":
    outcome = unittest.main(verbosity=2, exit=False)
    if not outcome.result.wasSuccessful():
        raise SystemExit(1)
    defects = ",".join(DEFECTS)
    reachable = "yes" if ADMITTED_REACHABLE else "no"
    print("PROBE_COUNTEREXAMPLES_REFUSED")
    print(f"INDEPENDENT_DEFECTS_REFUSED={defects}")
    print("SCHEMA_ONLY_ADMITTED_UNREACHABLE")
    print(f"ADMITTED_REACHABLE={reachable}")
    print("ADMISSION_REGRESSION_OK")
    print(
        "PROBE_COUNTEREXAMPLES_REFUSED "
        f"INDEPENDENT_DEFECTS_REFUSED={defects} "
        "SCHEMA_ONLY_ADMITTED_UNREACHABLE "
        f"ADMITTED_REACHABLE={reachable} "
        f"tests={outcome.result.testsRun}"
    )
