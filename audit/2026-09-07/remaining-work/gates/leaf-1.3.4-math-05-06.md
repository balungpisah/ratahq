# Gates: 1.3.4 MATH-05 and MATH-06

Scope: Claimed interval enclosures have an error guarantee; every emitted rational round-trips under its schema

Owned paths: reliability numerical routines and numeric wire boundary; MATH-05 and MATH-06 ledger blocks. MATH-06 after MATH-05. Coordinate RESEARCH-01 without conflating formats.

REVIEW residuals: independent high-precision oracle in the regression; `exp_positive` must not mask the 64-digit cap; exact 65-digit witness; exhaustion case.

- [ ] G1: MATH-05 uses certified brackets or a narrowed admitted domain; nonconvergence is signaled
  CHECK: python3 ../../../audit/2026-09-05/check_regression.py engine ratahq-service MATH-05
  EXPECT: REGRESSION_PASSED: MATH-05:
  EVIDENCE: pending

- [ ] G2: independent high-precision oracle is in the regression, not a threshold-only check
  EVIDENCE: pending

- [ ] G3: MATH-06 64-digit admitted cap producing a 65-digit posterior is refused by the encodability guard itself
  CHECK: python3 ../../../audit/2026-09-05/check_regression.py engine ratahq-service MATH-06
  EXPECT: REGRESSION_PASSED: MATH-06:
  EVIDENCE: pending

- [ ] G4: no silent rounding; all output fields round-trip
  EVIDENCE: pending

- [ ] G5: MATH-05 and MATH-06 boxes checked, or ABANDON with retain-quarantine reason
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); print('MATH0506_CLOSED' if '- [x] MATH-05:' in t and '- [x] MATH-06:' in t else 'MATH0506_OPEN')"
  EXPECT: MATH0506_CLOSED
  EVIDENCE: pending

ABANDON: G1 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G2 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G3 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G4 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G5 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
