#!/usr/bin/env python3
"""Negative tests for immutable reference-architecture review semantics."""

from __future__ import annotations

import copy
import importlib.util
import unittest
from pathlib import Path


CHECKER_PATH = Path(__file__).with_name("check_reference_architecture_review.py")
SPEC = importlib.util.spec_from_file_location("reference_architecture_review_checker", CHECKER_PATH)
if SPEC is None or SPEC.loader is None:
    raise RuntimeError(f"cannot import {CHECKER_PATH}")
CHECKER = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(CHECKER)

BASELINE = "a" * 40
MINOR_1 = "#### RA-MIN-01 — First bounded finding"
MINOR_2 = "#### RA-MIN-02 — Second bounded finding"
NOTE_1 = "#### RA-NOTE-01 — Retained validation gate"


def valid_evidence() -> dict[str, object]:
    return {
        "baseline_commit": BASELINE,
        "verdict": "Ready for technology-selection planning",
        "blockers": 0,
        "majors": 0,
        "minors": 2,
        "notes": 1,
        "unresolved_majors": [],
        "findings": [
            {"id": "RA-MIN-01", "severity": "Minor", "heading": MINOR_1},
            {"id": "RA-MIN-02", "severity": "Minor", "heading": MINOR_2},
            {"id": "RA-NOTE-01", "severity": "Note", "heading": NOTE_1},
        ],
    }


def valid_report() -> str:
    return f"""# Immutable review

Baseline: `{BASELINE}`

Finding counts: **0 Blocker, 0 Major, 2 Minor, 1 Note**.

{MINOR_1}

Details.

{MINOR_2}

Details.

{NOTE_1}

Details.

Unresolved Major IDs: none

Final verdict: **Ready for technology-selection planning**
"""


class ReviewSemanticChecks(unittest.TestCase):
    def assert_rejected(
        self, evidence: dict[str, object], report: str, expected_fragment: str
    ) -> None:
        errors = CHECKER.validate_review_semantics(evidence, report, BASELINE)
        self.assertTrue(errors, "mutant unexpectedly passed")
        self.assertTrue(
            any(expected_fragment in error for error in errors),
            f"missing expected error {expected_fragment!r}; got {errors!r}",
        )

    def test_valid_semantic_record_passes(self) -> None:
        self.assertEqual(
            CHECKER.validate_review_semantics(valid_evidence(), valid_report(), BASELINE), []
        )

    def test_bounded_ready_verdict_remains_allowed(self) -> None:
        evidence = valid_evidence()
        old_verdict = "Ready for technology-selection planning"
        new_verdict = (
            "Ready for technology-selection planning with bounded nonblocking "
            "research/validation gates"
        )
        evidence["verdict"] = new_verdict
        report = valid_report().replace(old_verdict, new_verdict)
        self.assertEqual(
            CHECKER.validate_review_semantics(evidence, report, BASELINE), []
        )

    def test_ready_rejects_nonempty_unresolved_majors(self) -> None:
        evidence = valid_evidence()
        evidence["unresolved_majors"] = ["RA-MAJ-01"]
        self.assert_rejected(evidence, valid_report(), "must be empty")

    def test_ready_rejects_duplicate_finding_ids(self) -> None:
        evidence = valid_evidence()
        findings = copy.deepcopy(evidence["findings"])
        assert isinstance(findings, list)
        findings.append(copy.deepcopy(findings[0]))
        evidence["findings"] = findings
        evidence["minors"] = 3
        report = valid_report().replace(
            "0 Blocker, 0 Major, 2 Minor, 1 Note",
            "0 Blocker, 0 Major, 3 Minor, 1 Note",
        )
        self.assert_rejected(evidence, report, "duplicate finding IDs")

    def test_ready_rejects_total_not_derived_from_ids(self) -> None:
        evidence = valid_evidence()
        evidence["minors"] = 3
        self.assert_rejected(evidence, valid_report(), "does not match 2 stable finding IDs")

    def test_ready_rejects_report_total_mismatch(self) -> None:
        report = valid_report().replace(
            "0 Blocker, 0 Major, 2 Minor, 1 Note",
            "0 Blocker, 0 Major, 9 Minor, 1 Note",
        )
        self.assert_rejected(valid_evidence(), report, "report minors total 9")

    def test_ready_rejects_heading_not_preserved_exactly(self) -> None:
        report = valid_report().replace(MINOR_1, "#### RA-MIN-01 — Changed title")
        self.assert_rejected(valid_evidence(), report, "do not exactly match")

    def test_ready_rejects_duplicate_report_heading(self) -> None:
        report = valid_report().replace("Details.\n\n" + MINOR_2, f"Details.\n\n{MINOR_1}\n\n{MINOR_2}")
        self.assert_rejected(valid_evidence(), report, "duplicate finding headings in report")

    def test_ready_rejects_contradictory_report_unresolved_declaration(self) -> None:
        report = valid_report().replace(
            "Unresolved Major IDs: none", "Unresolved Major IDs: `RA-MAJ-01`"
        )
        self.assert_rejected(valid_evidence(), report, "exactly the literal line")

    def test_ready_rejects_wrong_severity_for_stable_id(self) -> None:
        evidence = valid_evidence()
        findings = copy.deepcopy(evidence["findings"])
        assert isinstance(findings, list) and isinstance(findings[0], dict)
        findings[0]["severity"] = "Note"
        evidence["findings"] = findings
        self.assert_rejected(evidence, valid_report(), "severity must be Minor")

    def test_ready_rejects_ascii_hyphen_finding_heading(self) -> None:
        report = valid_report() + "\n#### RA-MAJ-99 - Hidden unresolved major\n"
        self.assert_rejected(valid_evidence(), report, "malformed RA finding heading")

    def test_ready_rejects_wrong_depth_finding_heading(self) -> None:
        report = valid_report() + "\n### RA-MAJ-99 — Hidden unresolved major\n"
        self.assert_rejected(valid_evidence(), report, "malformed RA finding heading")

    def test_ready_rejects_missing_title_finding_heading(self) -> None:
        report = valid_report() + "\n#### RA-MAJ-99 —\n"
        self.assert_rejected(valid_evidence(), report, "malformed RA finding heading")

    def test_ready_rejects_unknown_severity_finding_heading(self) -> None:
        report = valid_report() + "\n#### RA-MAJOR-99 — Hidden unresolved major\n"
        self.assert_rejected(valid_evidence(), report, "malformed RA finding heading")

    def test_ready_rejects_duplicate_id_with_altered_punctuation(self) -> None:
        report = valid_report() + "\n#### RA-MIN-01: Altered duplicate\n"
        self.assert_rejected(valid_evidence(), report, "malformed RA finding heading")

    def test_ready_rejects_unledgered_canonical_finding_heading(self) -> None:
        report = valid_report() + "\n#### RA-NOTE-99 — Unledgered note\n"
        self.assert_rejected(valid_evidence(), report, "do not exactly match")

    def test_ready_rejects_setext_finding_heading(self) -> None:
        report = valid_report() + "\nRA-MAJ-99 — Hidden unresolved major\n---\n"
        self.assert_rejected(valid_evidence(), report, "Setext RA finding heading")

    def test_ready_rejects_html_finding_heading(self) -> None:
        report = valid_report() + "\n<h4>RA-MAJ-99 — Hidden unresolved major</h4>\n"
        self.assert_rejected(valid_evidence(), report, "HTML RA finding heading")

    def test_inline_html_heading_example_is_not_a_heading(self) -> None:
        report = valid_report().replace(
            "Details.",
            "An inline `<h4>RA-MAJ-99 — example only</h4>` is quoted prose.",
            1,
        )
        self.assertEqual(
            CHECKER.validate_review_semantics(valid_evidence(), report, BASELINE), []
        )

    def test_ready_rejects_seven_hash_finding_heading(self) -> None:
        report = valid_report() + "\n####### RA-MAJ-99 — Hidden unresolved major\n"
        self.assert_rejected(valid_evidence(), report, "malformed RA finding heading")

    def test_ready_rejects_duplicate_contradictory_final_verdict(self) -> None:
        report = valid_report() + "\nFinal verdict: **Not ready for technology-selection planning**\n"
        self.assert_rejected(valid_evidence(), report, "exactly one canonical Final verdict")

    def test_ready_rejects_nonliteral_unresolved_declaration(self) -> None:
        report = valid_report().replace(
            "Unresolved Major IDs: none", "Unresolved Major IDs: no"
        )
        self.assert_rejected(valid_evidence(), report, "exactly the literal line")

    def test_ready_rejects_nonliteral_finding_count_declaration(self) -> None:
        report = valid_report().replace(
            "Finding counts: **0 Blocker, 0 Major, 2 Minor, 1 Note**.",
            "Finding counts: 0 Blockers, 0 Majors, 2 Minors, 1 Note",
        )
        self.assert_rejected(valid_evidence(), report, "literal canonical Finding counts")


if __name__ == "__main__":
    unittest.main(verbosity=2)
