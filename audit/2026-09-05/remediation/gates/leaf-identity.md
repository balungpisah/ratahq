# Gates: identity

Scope: IDTEN-01, IDTEN-02, IDTEN-03, IDTEN-05 (identity crate), SEC-RISK-02. Own `engine/ratahq-identity/**`. PLAN.md contracts 33–34, 36.

Exhaustion policy (IDTEN-03): **reserve ceiling at producer**. `checked_advance` and `require_sequence_headroom` refuse the step that would publish `u64::MAX`. Restore still refuses `MAX`. Last restorable live value is `MAX - 1`. Every successful seal restores.

- [x] G1: IDTEN-01 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-identity IDTEN-01
  EXPECT: REGRESSION_PASSED: IDTEN-01:
  EVIDENCE: test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 86 filtered out; finished in 0.03s | REGRESSION_PASSED: IDTEN-01: 3 executed

- [x] G2: IDTEN-02 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-identity IDTEN-02
  EXPECT: REGRESSION_PASSED: IDTEN-02:
  EVIDENCE: test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 86 filtered out; finished in 0.02s | REGRESSION_PASSED: IDTEN-02: 3 executed

- [x] G3: IDTEN-03 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-identity IDTEN-03
  EXPECT: REGRESSION_PASSED: IDTEN-03:
  EVIDENCE: test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 88 filtered out; finished in 0.04s | REGRESSION_PASSED: IDTEN-03: 1 executed

- [x] G4: IDTEN-05 identity restore regressions pass (membership tenant mismatch at least).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-identity IDTEN-05
  EXPECT: REGRESSION_PASSED: IDTEN-05:
  EVIDENCE: test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 88 filtered out; finished in 0.01s | REGRESSION_PASSED: IDTEN-05: 1 executed

- [x] G5: HandleDerivationKey Debug/logs omit key material; entropy/custody boundary is explicit.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-identity SEC-RISK-02
  EXPECT: REGRESSION_PASSED: SEC-RISK-02:
  EVIDENCE: test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 87 filtered out; finished in 0.00s | REGRESSION_PASSED: SEC-RISK-02: 2 executed

- [x] G6: ratahq-identity is rustfmt-clean.
  CHECK: cargo fmt --manifest-path engine/Cargo.toml -p ratahq-identity -- --check
  EVIDENCE: (no output)

- [x] G7: full ratahq-identity crate tests pass.
  CHECK: cargo test --locked --manifest-path engine/Cargo.toml -p ratahq-identity --all-features
  EXPECT: test result: ok. 89 passed
  EVIDENCE: test result: ok. 89 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.14s | Doc-tests ratahq_identity 0 passed
