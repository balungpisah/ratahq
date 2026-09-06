# Gates: reliability candidate

Scope: MATH-02..06 (reliability), MATH-09, MATH-10. Own `reliability_derivation.rs` only. Keep quarantined. PLAN.md 13–16, 20–21.

- [x] G1: MATH-02 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-02
  EXPECT: REGRESSION_PASSED: MATH-02:
  EVIDENCE: REGRESSION_PASSED: MATH-02: 3 executed

- [x] G2: MATH-03 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-03
  EXPECT: REGRESSION_PASSED: MATH-03:
  EVIDENCE: REGRESSION_PASSED: MATH-03: 4 executed

- [x] G3: MATH-04 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-04
  EXPECT: REGRESSION_PASSED: MATH-04:
  EVIDENCE: REGRESSION_PASSED: MATH-04: 2 executed

- [x] G4: MATH-05 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-05
  EXPECT: REGRESSION_PASSED: MATH-05:
  EVIDENCE: REGRESSION_PASSED: MATH-05: 2 executed

- [x] G5: MATH-06 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-06
  EXPECT: REGRESSION_PASSED: MATH-06:
  EVIDENCE: REGRESSION_PASSED: MATH-06: 4 executed

- [x] G6: MATH-09 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-09
  EXPECT: REGRESSION_PASSED: MATH-09:
  EVIDENCE: REGRESSION_PASSED: MATH-09: 2 executed

- [x] G7: MATH-10 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-10
  EXPECT: REGRESSION_PASSED: MATH-10:
  EVIDENCE: REGRESSION_PASSED: MATH-10: 1 executed
