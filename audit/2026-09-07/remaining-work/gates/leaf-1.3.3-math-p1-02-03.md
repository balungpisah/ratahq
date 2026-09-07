# Gates: 1.3.3 MATH-02 and MATH-03

Scope: Prospective reliability declarations exist before outcomes; effective samples respect independence and caps

Owned paths: reliability protocol/evidence schema and grouping/roster in `engine/ratahq-service`; MATH-02 and MATH-03 ledger blocks. MATH-03 after MATH-02 inside this leaf.

Reconfirm current tests against REVIEW: REOPENED before rewriting. `CLOSE-04-mathematical-evidence.md` claims later regressions exist; the ledger box is still open until independent review (1.3.6) and this leaf's residual defects are gone.

- [ ] G1: MATH-02 registration commitment includes outcome type and maturity rules (frozen decision 13)
  CHECK: python3 ../../../audit/2026-09-05/check_regression.py engine ratahq-service MATH-02
  EXPECT: REGRESSION_PASSED: MATH-02:
  EVIDENCE: pending

- [ ] G2: chronological success and failure journeys do not retrofit protected references; deleting the historical-reference check fails the test
  EVIDENCE: pending

- [ ] G3: MATH-03 unknown resolver does not publish; same-controller resolvers are not independent; dependency collapse is permutation-invariant
  CHECK: python3 ../../../audit/2026-09-05/check_regression.py engine ratahq-service MATH-03
  EXPECT: REGRESSION_PASSED: MATH-03:
  EVIDENCE: pending

- [ ] G4: unknown independence abstains; declared authority dependencies and grouped caps are tested
  EVIDENCE: pending

- [ ] G5: MATH-02 and MATH-03 boxes checked, or ABANDON with retain-quarantine reason
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); print('MATH0203_CLOSED' if '- [x] MATH-02:' in t and '- [x] MATH-03:' in t else 'MATH0203_OPEN')"
  EXPECT: MATH0203_CLOSED
  EVIDENCE: pending

ABANDON: G1 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G2 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G3 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G4 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G5 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
