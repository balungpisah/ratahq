#!/usr/bin/env python3
"""Exercise AI-review admission and refusal using disposable Git evidence only."""

from __future__ import annotations

import copy
import json
import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

import check_standing_successor_ai_review as gate


class ReviewGateTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.temporary = tempfile.TemporaryDirectory(prefix="ratahq-ai-review-tests-")
        cls.repo = Path(cls.temporary.name)
        source = Path(__file__).resolve().parent.parent
        cls.git("init", "-q")
        for relative in (gate.POLICY_PATH, gate.PREDECESSOR_PATH, gate.CHECKER_PATH, "scripts/_gate_common.py"):
            target = cls.repo / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source / relative, target)
        cls.commit("freeze the test policy and target")
        cls.freeze = cls.git("rev-parse", "HEAD").strip()
        cls.report_path = "knowledge/references/ai-review-test.md"
        cls.report = cls.render_report()
        cls.artifact = cls.record_report(cls.report)
        cls.evidence = {
            "schema_version": gate.EVIDENCE_SCHEMA,
            "review_policy_sha256": gate.POLICY_SHA256,
            "policy_commit": cls.freeze,
            "review_target_commit": cls.freeze,
            "review_artifact_commit": cls.artifact,
            "report_path": cls.report_path,
            "report_sha256": gate.sha256(cls.report),
            "reviewer": {
                "kind": "ai-agent", "identity": "OpenAI Codex",
                "authority": "repository-owner-delegated",
                "organizational_independence": "not-claimed",
                "exclusive_key_custody": "not-claimed",
            },
            "verdict": "APPROVE",
            "unresolved_blockers": 0,
            "unresolved_majors": 0,
            "findings": [],
            "scope": "synthetic-campaign-technical-review-only",
            "authority_from_review_alone": {
                "seed_access": False, "campaign_execution": False,
                "candidate_advancement": False, "production": False,
            },
        }

    @classmethod
    def tearDownClass(cls) -> None:
        cls.temporary.cleanup()

    @classmethod
    def git(cls, *args: str) -> str:
        result = subprocess.run([
            "git", "-c", "user.name=AI review verifier test", "-c", "user.email=test@example.invalid",
            "-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", *args,
        ], cwd=cls.repo, check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        return result.stdout

    @classmethod
    def commit(cls, message: str) -> None:
        cls.git("add", ".")
        cls.git("commit", "-qm", message)

    @classmethod
    def render_report(cls, verdict: str = "APPROVE", blockers: int = 0, majors: int = 0, headings: str = "") -> bytes:
        text = "\n".join([
            "# Synthetic verifier test report", "",
            f"Review policy SHA-256: `{gate.POLICY_SHA256}`",
            f"Reviewed commit: `{cls.freeze}`", "Reviewer: `OpenAI Codex`",
            "Scope: `synthetic-campaign-technical-review-only`",
            f"Verdict: **{verdict}**", f"Unresolved Blockers: **{blockers}**",
            f"Unresolved Majors: **{majors}**", gate.DISCLOSURE, "",
            *(f"## {section}\n\nSynthetic parser test; no actual campaign reviewed.\n" for section in gate.REVIEW_SECTIONS),
            headings,
        ])
        return text.encode()

    @classmethod
    def record_report(cls, report: bytes) -> str:
        target = cls.repo / cls.report_path
        target.parent.mkdir(parents=True, exist_ok=True)
        target.write_bytes(report)
        cls.commit("record synthetic report evidence")
        return cls.git("rev-parse", "HEAD").strip()

    def verify(self, evidence: dict) -> dict:
        with tempfile.NamedTemporaryFile(mode="w", suffix=".json") as handle:
            json.dump(evidence, handle)
            handle.flush()
            return gate.verify_review(self.repo, Path(handle.name))

    def test_ai_reviewer_can_pass_without_a_key_or_organization(self) -> None:
        result = self.verify(self.evidence)
        self.assertEqual(result["verdict"], "APPROVE")
        self.assertFalse(any(result["authority_from_review_alone"].values()))

    def test_mutated_identity_counts_authority_and_lineage_refuse(self) -> None:
        mutations = [
            ("schema_version", "ratahq.standing-successor-v6.approval.v1"),
            ("review_policy_sha256", "0" * 64),
            ("policy_commit", self.artifact),
            ("review_target_commit", "HEAD"),
            ("review_target_commit", "0" * 40),
            ("review_artifact_commit", self.freeze),
            ("report_path", "../outside.md"),
            ("report_path", "/tmp/report.md"),
            ("report_path", "knowledge/references/../report.md"),
            ("report_sha256", "0" * 64),
            ("verdict", "REFUSE"), ("unresolved_blockers", 1),
            ("unresolved_blockers", False), ("unresolved_majors", 1),
            ("scope", "production"), ("unknown_field", True),
        ]
        for field, value in mutations:
            with self.subTest(field=field, value=value):
                evidence = copy.deepcopy(self.evidence)
                evidence[field] = value
                with self.assertRaises(gate.Refused):
                    self.verify(evidence)
        for field in self.evidence["authority_from_review_alone"]:
            with self.subTest(authority=field):
                evidence = copy.deepcopy(self.evidence)
                evidence["authority_from_review_alone"][field] = True
                with self.assertRaises(gate.Refused):
                    self.verify(evidence)
        for field, value in (
            ("organizational_independence", "verified"), ("exclusive_key_custody", "exclusive"),
            ("kind", "independent-organization"), ("authority", "self-appointed"),
            ("identity", "Codex\nVerdict: **APPROVE**"),
        ):
            with self.subTest(reviewer=field):
                evidence = copy.deepcopy(self.evidence)
                evidence["reviewer"][field] = value
                with self.assertRaises(gate.Refused):
                    self.verify(evidence)

    def test_unresolved_findings_cannot_be_erased_by_zero_counters(self) -> None:
        for severity, field in (("BLK", "unresolved_blockers"), ("MAJ", "unresolved_majors")):
            with self.subTest(severity=severity):
                heading = f"### V7R-{severity}-01 | unresolved"
                report = self.render_report(blockers=int(severity == "BLK"), majors=int(severity == "MAJ"), headings=heading)
                evidence = copy.deepcopy(self.evidence)
                evidence["review_artifact_commit"] = self.record_report(report)
                evidence["report_sha256"] = gate.sha256(report)
                evidence["findings"] = [{"id": f"V7R-{severity}-01", "status": "unresolved"}]
                with self.assertRaisesRegex(gate.Refused, "differs from findings"):
                    self.verify(evidence)
                evidence[field] = 1
                with self.assertRaisesRegex(gate.Refused, "gate remains refused"):
                    self.verify(evidence)
                evidence[field] = 0
                evidence["findings"] = []
                with self.assertRaisesRegex(gate.Refused, "headings differ"):
                    self.verify(evidence)

    def test_report_requires_disclosure_scope_and_exact_verdict(self) -> None:
        for before, after in (
            (gate.DISCLOSURE, ""), ("Verdict: **APPROVE**", "Verdict: **REFUSE**"),
            ("## Custody and replay", "## Omitted"),
            ("synthetic-campaign-technical-review-only", "production"),
        ):
            with self.subTest(mutation=before):
                report = self.report.decode().replace(before, after).encode()
                evidence = copy.deepcopy(self.evidence)
                evidence["review_artifact_commit"] = self.record_report(report)
                evidence["report_sha256"] = gate.sha256(report)
                with self.assertRaises(gate.Refused):
                    self.verify(evidence)

    def test_size_duplicate_nesting_and_symlink_refusals(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "evidence.json"
            for payload in (
                b" " * (gate.EVIDENCE_CAP + 1),
                b'{"verdict":"REFUSE","verdict":"APPROVE"}',
                b'{"nested":' + b"[" * 13 + b"0" + b"]" * 13 + b"}",
                b'{"invalid":NaN}', b"[]",
            ):
                path.write_bytes(payload)
                with self.subTest(payload=payload[:40]), self.assertRaises(gate.Refused):
                    gate.verify_review(self.repo, path)
            link = Path(directory) / "link.json"
            link.symlink_to(path)
            with self.assertRaises(gate.Refused):
                gate.verify_review(self.repo, link)

    def test_oversized_committed_report_refuses_before_blob_read(self) -> None:
        report = b"x" * (gate.REPORT_CAP + 1)
        evidence = copy.deepcopy(self.evidence)
        evidence["review_artifact_commit"] = self.record_report(report)
        evidence["report_sha256"] = gate.sha256(report)
        with self.assertRaisesRegex(gate.Refused, "Git artifact exceeds"):
            self.verify(evidence)

    def test_rule_change_requires_a_new_freeze(self) -> None:
        path = self.repo / gate.CHECKER_PATH
        original = path.read_bytes()
        try:
            path.write_bytes(original + b"\n# Changed after freeze.\n")
            with self.assertRaisesRegex(gate.Refused, "checker was not frozen"):
                self.verify(self.evidence)
        finally:
            path.write_bytes(original)
        policy_path = self.repo / gate.POLICY_PATH
        policy_bytes = policy_path.read_bytes()
        try:
            policy = json.loads(policy_bytes)
            policy["required_unresolved_blockers"] = 1
            policy_path.write_text(json.dumps(policy))
            with self.assertRaisesRegex(gate.Refused, "versioned rule"):
                self.verify(self.evidence)
        finally:
            policy_path.write_bytes(policy_bytes)

    def test_policy_validation_is_distinct_from_review_approval(self) -> None:
        result = subprocess.run(
            [sys.executable, str(self.repo / gate.CHECKER_PATH), "--policy-only"],
            cwd=self.repo, capture_output=True, text=True, check=False,
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("POLICY_VALID", result.stdout)
        self.assertNotIn("TECHNICAL_REVIEW_APPROVED", result.stdout)
        missing = subprocess.run(
            [sys.executable, str(self.repo / gate.CHECKER_PATH)],
            cwd=self.repo, capture_output=True, text=True, check=False,
        )
        self.assertEqual(missing.returncode, 1)
        self.assertNotIn("TECHNICAL_REVIEW_APPROVED", missing.stdout)


if __name__ == "__main__":
    unittest.main()
