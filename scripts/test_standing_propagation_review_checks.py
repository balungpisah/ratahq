#!/usr/bin/env python3
"""Adversarial semantic checks for the Stage 11 cold-review verifier."""

from __future__ import annotations

import copy

import check_standing_propagation_review as checker


REVIEWED = "a" * 40
RECONCILED = "b" * 40
DIGEST = "c" * 64
VERDICT = "Ready with bounded nonblocking corrections"


def evidence() -> dict[str, object]:
    return {
        "reviewed_commit": REVIEWED,
        "reconciliation_commit": RECONCILED,
        "report_sha256": DIGEST,
        "report_line_count": 17,
        "verdict": VERDICT,
        "blockers": 0,
        "majors": 0,
        "minors": 2,
        "notes": 1,
        "unresolved_blockers": [],
        "unresolved_majors": [],
        "finding_ids": ["SP-MIN-01", "SP-MIN-02", "SP-NOTE-01"],
    }


def report() -> str:
    return f"""# Standing propagation cold review

Reviewed commit: {REVIEWED}
Finding counts: **0 Blocker, 0 Major, 2 Minor, 1 Note**.
Final verdict: **{VERDICT}**
Unresolved Blocker IDs: none
Unresolved Major IDs: none

#### SP-MIN-01 — First bounded correction

Detail.

#### SP-MIN-02 — Second bounded correction

Detail.

#### SP-NOTE-01 — Traceability note
"""


def reconciliation() -> str:
    return f"""# Standing propagation review reconciliation

Reviewed commit: {REVIEWED}
Reconciliation commit: {RECONCILED}
Report SHA-256: {DIGEST}
Report line count: 17 lines
Final verdict: {VERDICT}
Finding counts: 0 Blocker, 0 Major, 2 Minor, 1 Note
Closure: zero unresolved Blockers and zero unresolved Majors

| Finding | Disposition |
| --- | --- |
| SP-MIN-01 | Resolved |
| SP-MIN-02 | Resolved |
| SP-NOTE-01 | Accepted |
"""


def errors_for(
    data: dict[str, object], report_text: str, reconciliation_text: str
) -> list[str]:
    errors: list[str] = []
    checker.validate_counts(data, errors)
    report_ids = checker.validate_report(data, report_text, REVIEWED, errors)
    checker.validate_reconciliation(data, reconciliation_text, report_ids, errors)
    return errors


def require_failure(label: str, data: dict[str, object], report_text: str, reconciliation_text: str) -> None:
    if not errors_for(data, report_text, reconciliation_text):
        raise AssertionError(f"mutation unexpectedly passed: {label}")


def main() -> int:
    baseline = evidence()
    report_text = report()
    reconciliation_text = reconciliation()
    baseline_errors = errors_for(baseline, report_text, reconciliation_text)
    if baseline_errors:
        raise AssertionError("valid semantic fixture failed: " + "; ".join(baseline_errors))

    mutations: list[tuple[str, dict[str, object], str, str]] = []

    changed = copy.deepcopy(baseline)
    changed["blockers"] = 1
    mutations.append(("nonzero blocker", changed, report_text, reconciliation_text))

    changed = copy.deepcopy(baseline)
    changed["majors"] = 1
    mutations.append(("nonzero major", changed, report_text, reconciliation_text))

    changed = copy.deepcopy(baseline)
    changed["unresolved_blockers"] = ["SP-BLK-01"]
    mutations.append(("unresolved blocker", changed, report_text, reconciliation_text))

    changed = copy.deepcopy(baseline)
    changed["finding_ids"] = ["SP-MIN-02", "SP-MIN-01", "SP-NOTE-01"]
    mutations.append(("finding order", changed, report_text, reconciliation_text))

    mutations.extend(
        [
            ("malformed heading", baseline, report_text.replace("#### SP-MIN-01 —", "### SP-MIN-01 —"), reconciliation_text),
            ("duplicate finding", baseline, report_text.replace("SP-MIN-02", "SP-MIN-01"), reconciliation_text),
            ("wrong count declaration", baseline, report_text.replace("2 Minor", "3 Minor"), reconciliation_text),
            ("missing reviewed commit", baseline, report_text.replace(REVIEWED, "d" * 40), reconciliation_text),
            ("wrong verdict", baseline, report_text.replace(VERDICT, "Not ready"), reconciliation_text),
            ("unresolved marker removed", baseline, report_text.replace("Unresolved Major IDs: none", "Unresolved Major IDs: SP-MAJ-01"), reconciliation_text),
            ("reconciliation row missing", baseline, report_text, reconciliation_text.replace("| SP-MIN-02 | Resolved |\n", "")),
            ("reconciliation digest mismatch", baseline, report_text, reconciliation_text.replace(DIGEST, "e" * 64)),
            ("reconciliation count mismatch", baseline, report_text, reconciliation_text.replace("2 Minor, 1 Note", "1 Minor, 2 Note")),
            ("reconciliation unresolved mismatch", baseline, report_text, reconciliation_text.replace("zero unresolved Blockers", "one unresolved Blocker")),
        ]
    )

    for label, data, mutated_report, mutated_reconciliation in mutations:
        require_failure(label, data, mutated_report, mutated_reconciliation)

    print(f"STANDING_PROPAGATION_REVIEW_CHECK_TESTS_OK ({len(mutations)} mutations)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
