# Gates: complete remaining-work order layout

Scope: Prove this directory is a dispatchable work order for every remaining remediation debt, without implementing that debt and without overwriting the OKF root GATES.md.

- [x] G1: PLAN.md names every currently open REMEDIATION-GATES.md ticket (16).
  CHECK: python3 verify-layout.py open-tickets
  EXPECT: OPEN_TICKETS_NAMED 16/16
  EVIDENCE: OPEN_TICKETS_NAMED 16/16

- [x] G2: PLAN.md names every CLOSE-05 residual bullet (6).
  CHECK: python3 verify-layout.py close05-residuals
  EXPECT: CLOSE05_RESIDUALS_NAMED 6/6
  EVIDENCE: CLOSE05_RESIDUALS_NAMED 6/6

- [x] G3: PLAN.md names parent remediation GATES.md R2, R4, and R5 as ledger hygiene, not as extra product tickets.
  CHECK: python3 verify-layout.py parent-hygiene
  EXPECT: PARENT_HYGIENE_NAMED
  EVIDENCE: PARENT_HYGIENE_NAMED

- [x] G4: PLAN.md records T08 ledger drift: workflows use ubuntu-24.04; REMEDIATION-GATES/CLOSE-05/RELEASE-DECISION still describe custom runner labels.
  CHECK: python3 verify-layout.py t08-drift
  EXPECT: T08_DRIFT_NAMED
  EVIDENCE: T08_DRIFT_NAMED

- [x] G5: PLAN.md names every closed ticket whose REVIEW line still records a coverage gap (22).
  CHECK: python3 verify-layout.py coverage-residuals
  EXPECT: COVERAGE_RESIDUALS_NAMED 22/22
  EVIDENCE: COVERAGE_RESIDUALS_NAMED 22/22

- [x] G6: Every open ticket has exactly one owning leaf in PLAN.md's tree.
  CHECK: python3 verify-layout.py ticket-ownership
  EXPECT: TICKET_OWNERSHIP_UNIQUE
  EVIDENCE: TICKET_OWNERSHIP_UNIQUE

- [x] G7: PLAN.md's file-ownership contract and authorization/exclusion sections are present.
  CHECK: python3 verify-layout.py contract-sections
  EXPECT: CONTRACT_SECTIONS_PRESENT
  EVIDENCE: CONTRACT_SECTIONS_PRESENT

- [x] G8: Every tree path listed in PLAN.md has a matching gates/*.md file.
  CHECK: python3 verify-layout.py gate-files
  EXPECT: GATE_FILES_EXIST
  EVIDENCE: GATE_FILES_EXIST

- [x] G9: Ledger counts re-measured from REMEDIATION-GATES.md are 16 open, 56 closed, 72 total, 9 REOPENED.
  CHECK: python3 verify-layout.py ledger-counts
  EXPECT: LEDGER_COUNTS_OK
  EVIDENCE: LEDGER_COUNTS_OK

- [x] G10: PLAN.md quotes the packed 1M projection byte count from passport-packed-measurements.json and forbids reopening packing.
  CHECK: python3 verify-layout.py packing-exclusion
  EXPECT: PACKING_EXCLUSION_OK
  EVIDENCE: PACKING_EXCLUSION_OK

- [x] G11: PLAN.md's execution order respects ledger DEPENDS (MATH-03 after MATH-02; MATH-04 after MATH-02/03; MATH-06 after MATH-05; MATH-10 after MATH-02..06; CLOSE-07 after CLOSE-01..06).
  CHECK: python3 verify-layout.py depends-order
  EXPECT: DEPENDS_ORDER_OK
  EVIDENCE: DEPENDS_ORDER_OK

- [x] G12: This layout does not implement remaining tickets; REMEDIATION-GATES.md open boxes remain open.
  CHECK: python3 verify-layout.py layout-only
  EXPECT: LAYOUT_ONLY_OK
  EVIDENCE: LAYOUT_ONLY_OK
