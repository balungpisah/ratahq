#!/usr/bin/env python3
"""V2 policy regressions. All passing evidence here is fictional and temporary."""
from __future__ import annotations

import hashlib
import json
import subprocess
import sys
import tempfile
import unittest
from copy import deepcopy
from datetime import datetime, timedelta, timezone
from pathlib import Path

from test_check_evidence_packet import CHECKER, CHECKER_PATH, ROOT

# A live release check cannot inject its clock. Test-only records have a broad
# window around this process's start; verifier unit cases still inject NOW.
NOW = datetime.now(timezone.utc).replace(microsecond=0)


def utc(value):
    return value.isoformat().replace("+00:00", "Z")


NOW_TEXT = utc(NOW)
OBSERVED = utc(NOW - timedelta(hours=1))
EXPIRES = utc(NOW + timedelta(days=1))

POLICY_DIGEST = "b5bc8b3112306191253a02e87eff417f54be28bcc72751c4929a6242b753eb1d"
OPERATIONAL = {
    "engineering.signed-image-evidence", "engineering.real-host-tls-ingress",
    "engineering.real-host-clock-observation", "engineering.real-alert-delivery",
    "engineering.real-encrypted-backup-restore", "operations.assigned-and-accepted-roles",
    "operations.channels-and-escalation-live", "operations.access-secret-breakglass-drills",
    "operations.keys-in-governed-custody", "governance.custody-ceremony",
}
REVIEWS = {"security": "governance.security-review", "privacy": "governance.privacy-review", "admission": "governance.ai-admission"}
TOPICS = {
    "security": "trust-boundaries authentication-and-replay authorization-and-management tenant-isolation cryptographic-custody supply-chain-and-config ingress-and-input-bounds logging-and-redaction time-health restore-and-restart incident-and-rollback",
    "privacy": "data-inventory-and-purpose minimization-and-tenancy identifiers-logs-and-metrics retention-and-deletion access-and-disclosure processors-and-regions rights-and-incidents restore-and-redaction",
    "admission": "engineering-evidence operational-ownership key-custody security-and-privacy-reviews rollback-and-rollout readiness-applicability",
}
FIELDS = "artifact_sha256 environment expires_at image_digest immutable_uri issuer observed_at source_commit verification".split()


def digest(blob):
    return hashlib.sha256(blob).hexdigest()


def index(packet, scope):
    ids = OPERATIONAL | ({REVIEWS["security"], REVIEWS["privacy"]} if scope == "admission" else set())
    rows = [{"id": c["id"], **{key: c["evidence"][key] for key in FIELDS}} for c in packet["controls"] if c["id"] in ids]
    rows.sort(key=lambda c: c["id"])
    return digest(json.dumps(rows, sort_keys=True, separators=(",", ":")).encode())


class AiAdmissionTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        self.packet = json.loads((ROOT / "operations/production-admission/evidence.json").read_bytes())
        self.packet["candidate"] = {"source_commit": "1" * 40, "image_digest": "sha256:" + "2" * 64, "environment": "fictional-test-only"}
        self.packet["admission_status"] = "ADMITTED"
        self.assertEqual({c["id"] for c in self.packet["controls"] if c["release_required"]}, OPERATIONAL | set(REVIEWS.values()))
        self.raw = b"Fictional unit test observation; not production evidence.\n"
        (self.root / "check.txt").write_bytes(self.raw)
        for cid in OPERATIONAL:
            self.attach(cid, "check.txt", self.raw)
        for scope, cid in REVIEWS.items():
            self.write_report(scope, {
                "schema_version": "ratahq.production-ai-review.v2", "policy_sha256": POLICY_DIGEST,
                "scope": scope, "release_scope": "production-ratahq-core", "candidate": self.packet["candidate"],
                "reviewer": {"kind": "ai-agent", "identity": "fictional-test-agent", "authority": "repository-owner-delegated", "organizational_independence": "not-claimed", "exclusive_key_custody": "not-claimed", "conflicts": "Fictional common-control test fixture."},
                "observed_at": OBSERVED, "expires_at": EXPIRES, "verdict": "APPROVE",
                "unresolved_blockers": 0, "unresolved_majors": 0, "findings": [],
                "coverage": {topic: {"status": "examined", "rationale": "Fictional check for a verifier test.", "check_ids": ["test-check"]} for topic in TOPICS[scope].split()},
                "checks": [{"id": "test-check", "command": "fictional-test-command", "outcome": "PASS", "immutable_uri": "check.txt", "artifact_sha256": digest(self.raw)}],
                "limitations": "Temporary fictional fixture; no real review or production admission.",
                "evidence_index_sha256": index(self.packet, scope),
            })

    def control(self, cid):
        return next(c for c in self.packet["controls"] if c["id"] == cid)

    def attach(self, cid, name, blob):
        control = self.control(cid)
        control["status"] = "verified"
        control["evidence"] = {
            "artifact_sha256": digest(blob), "observed_at": OBSERVED, "expires_at": EXPIRES,
            **self.packet["candidate"], "issuer": "fictional-test", "immutable_uri": name,
            "verification": "fictional fixture; not an external attestation",
        }

    def write_report(self, scope, report):
        blob = (json.dumps(report, indent=2) + "\n").encode()
        (self.root / (scope + ".json")).write_bytes(blob)
        self.attach(REVIEWS[scope], scope + ".json", blob)

    def mutate_report(self, scope, change):
        report = json.loads((self.root / (scope + ".json")).read_bytes())
        change(report)
        self.write_report(scope, report)

    def validate(self):
        CHECKER.validate(self.packet, now=NOW, artifact_root=self.root)

    def refused(self, needle):
        with self.assertRaisesRegex(CHECKER.InvalidPacket, needle):
            self.validate()

    def cli(self, *args):
        path = self.root / "packet.json"
        path.write_text(json.dumps(self.packet))
        return subprocess.run([sys.executable, str(CHECKER_PATH), str(path), "--artifact-root", str(self.root), *args], capture_output=True, text=True, timeout=15)

    def test_complete_ai_packet_admits_without_external_key_or_review(self):
        self.validate()
        result = self.cli("--require-admitted", "--expected-source-commit", "1" * 40, "--expected-image-digest", "sha256:" + "2" * 64, "--expected-environment", "fictional-test-only")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("PRODUCTION_ADMISSION_STATUS: ADMITTED", result.stdout)
        self.assertIn("external independence not claimed", result.stdout)
        self.assertFalse(list(self.root.glob("*.pem")))

    def test_every_required_control_remains_required(self):
        original = deepcopy(self.packet)
        for cid in sorted(OPERATIONAL | set(REVIEWS.values())):
            with self.subTest(cid=cid):
                self.packet = deepcopy(original)
                self.control(cid)["release_required"] = False
                self.refused("required-control demotion")
                self.packet = deepcopy(original)
                self.control(cid)["status"] = "pending"
                del self.control(cid)["evidence"]
                self.refused("verified|unmet")

    def test_policy_and_schema_cannot_be_downgraded(self):
        original = deepcopy(self.packet)
        for key, value in (("policy_sha256", "0" * 64), ("admission_profile", "anything"), ("schema_version", 1), ("schema_version", True)):
            with self.subTest(key=key):
                self.packet = deepcopy(original)
                self.packet[key] = value
                self.refused("policy|unknown field|schema_version")

    def test_source_image_and_environment_replays_refused(self):
        original = deepcopy(self.packet)
        for key, value in (("source_commit", "3" * 40), ("image_digest", "sha256:" + "4" * 64), ("environment", "other")):
            with self.subTest(key=key):
                self.packet = deepcopy(original)
                self.packet["candidate"][key] = value
                for control in self.packet["controls"]:
                    if control["status"] == "verified":
                        control["evidence"][key] = value
                self.refused("wrong candidate")

    def test_changed_operational_evidence_requires_new_reviews(self):
        self.control("engineering.real-alert-delivery")["evidence"]["verification"] = "new observation"
        self.refused("wrong evidence_index_sha256")

    def test_changed_review_requires_new_admission(self):
        self.mutate_report("privacy", lambda r: r.update(limitations="Changed test limitation."))
        self.refused("wrong evidence_index_sha256")

    def test_findings_cannot_be_hidden_by_zero_counts_or_waived(self):
        original = (self.root / "security.json").read_bytes()
        for severity, key in (("Blocker", "unresolved_blockers"), ("Major", "unresolved_majors")):
            for count in (0, 1, False):
                with self.subTest(severity=severity, count=count):
                    report = json.loads(original)
                    report["findings"] = [{"id": "SEC-001", "severity": severity, "status": "unresolved", "description": "Test defect", "evidence": "fixture.rs:1", "resolution": None}]
                    report[key] = count
                    self.write_report("security", report)
                    self.refused(key)

    def test_review_rejections_and_overclaims_refused(self):
        original = (self.root / "security.json").read_bytes()
        changes = [
            (lambda r: r.update(verdict="REFUSE"), "verdict"),
            (lambda r: r.update(release_scope="all-experiments"), "release_scope"),
            (lambda r: r["reviewer"].update(organizational_independence="independent"), "organizational_independence"),
            (lambda r: r["reviewer"].update(exclusive_key_custody="claimed"), "exclusive_key_custody"),
            (lambda r: r["coverage"].pop("tenant-isolation"), "missing fields"),
            (lambda r: r["coverage"]["tenant-isolation"].update(status="not-examined"), "unexamined"),
            (lambda r: r["coverage"]["tenant-isolation"].update(check_ids=["unknown"]), "coverage evidence"),
            (lambda r: r["checks"][0].update(outcome="FAIL"), "must be unique and pass"),
            (lambda r: r["checks"][0].update(immutable_uri="missing.txt"), "missing check evidence"),
            (lambda r: r["checks"][0].update(artifact_sha256="0" * 64), "check digest mismatch"),
            (lambda r: r.update(limitations=""), "limitations"),
        ]
        for change, message in changes:
            with self.subTest(message=message):
                report = json.loads(original)
                change(report)
                self.write_report("security", report)
                self.refused(message)

    def test_expired_future_and_extended_review_window_refused(self):
        original = deepcopy(self.packet)
        for field, value, message in (("expires_at", utc(NOW - timedelta(minutes=30)), "expired"), ("observed_at", utc(NOW + timedelta(hours=1)), "future"), ("expires_at", utc(NOW + timedelta(days=2)), "wrong expires_at")):
            self.packet = deepcopy(original)
            self.control(REVIEWS["security"])["evidence"][field] = value
            self.refused(message)

    def test_release_gate_requires_admitted_and_expected_target(self):
        result = self.cli("--require-admitted")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("requires expected", result.stderr)
        result = self.cli("--expected-environment", "other")
        self.assertIn("target mismatch", result.stderr)
        self.packet["admission_status"] = "NOT_ADMITTED"
        result = self.cli("--require-admitted")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("preparation is not admission", result.stderr)

    def test_bad_json_is_bounded_before_parsing(self):
        path = self.root / "bad.json"
        for blob, error in ((b"{" + b" " * CHECKER.MAX_JSON_BYTES, "size cap"), (b'{"x":1,"x":2}', "duplicate"), (b'{"x":NaN}', "constant"), (b'{"x":' + b'[' * 25 + b']' * 25 + b'}', "nesting"), ('{"x":1}'.encode("utf-16"), "UTF-8")):
            path.write_bytes(blob)
            with self.assertRaisesRegex(CHECKER.InvalidPacket, error):
                CHECKER.load(path)
        path.unlink()
        path.symlink_to(self.root / "security.json")
        with self.assertRaisesRegex(CHECKER.InvalidPacket, "regular file"):
            CHECKER.load(path)

    def test_oversized_review_and_symlink_refused(self):
        path = self.root / "security.json"
        blob = b" " * (CHECKER.MAX_REVIEW_BYTES + 1)
        path.write_bytes(blob)
        self.attach(REVIEWS["security"], "security.json", blob)
        self.refused("size cap")
        path.unlink()
        path.symlink_to(self.root / "check.txt")
        self.refused("symlink")

    def test_malformed_types_fail_with_typed_refusal(self):
        original = deepcopy(self.packet)
        for key in ("group", "status", "id"):
            self.packet = deepcopy(original)
            self.packet["controls"][0][key] = []
            self.refused("invalid|empty")
        self.packet = deepcopy(original)
        self.packet["updated_at"] = "2026-09-23Z"
        self.refused("UTC timestamp")

    def test_preparation_can_print_the_bound_index(self):
        result = self.cli("--print-ai-evidence-index", "admission")
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(index(self.packet, "admission"), result.stdout)

    def test_release_mode_cannot_inject_clock_or_run_only_self_test(self):
        result = self.cli("--require-admitted", "--now", NOW_TEXT)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("current clock", result.stderr)
        result = self.cli("--require-admitted", "--self-test")
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn("PRODUCTION_ADMISSION_STATUS: ADMITTED", result.stdout)


if __name__ == "__main__":
    unittest.main(verbosity=2)
