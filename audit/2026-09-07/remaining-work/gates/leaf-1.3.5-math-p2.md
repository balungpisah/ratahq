# Gates: 1.3.5 MATH-04, MATH-09, MATH-10

Scope: Coverage population honesty; stewardship lineage; method fields match implemented behavior

Owned paths: reliability maturity/coverage, room-moderation projection, method/schema/build provenance; MATH-04/09/10 ledger blocks. MATH-04 after MATH-02; MATH-04 after MATH-03. MATH-10 after MATH-02 through MATH-06. MATH-09 depends MATH-07 (already closed).

- [ ] G1: MATH-04 coverage uses one deduplicated eligible population; mixed-maturity fixture is chronologically consistent so the merge guard is exercised
  CHECK: python3 ../../../audit/2026-09-05/check_regression.py engine ratahq-service MATH-04
  EXPECT: REGRESSION_PASSED: MATH-04:
  EVIDENCE: pending

- [ ] G2: MATH-09 stewardship checks real linkages and source records; `constructive_kind` is not ignored; numeric bonus stays zero while quarantined
  CHECK: python3 ../../../audit/2026-09-05/check_regression.py engine ratahq-service MATH-09
  EXPECT: REGRESSION_PASSED: MATH-09:
  EVIDENCE: pending

- [ ] G3: MATH-10 inert `drift_shutdown_limit` is implemented or rejected; build identity is not one source file; differential tests show each supported option's effect
  CHECK: python3 ../../../audit/2026-09-05/check_regression.py engine ratahq-service MATH-10
  EXPECT: REGRESSION_PASSED: MATH-10:
  EVIDENCE: pending

- [ ] G4: MATH-04, MATH-09, MATH-10 boxes checked, or ABANDON with retain-quarantine reason
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); print('MATH_P2_CLOSED' if all(f'- [x] {i}:' in t for i in ('MATH-04','MATH-09','MATH-10')) else 'MATH_P2_OPEN')"
  EXPECT: MATH_P2_CLOSED
  EVIDENCE: pending

ABANDON: G1 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G2 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G3 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G4 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
