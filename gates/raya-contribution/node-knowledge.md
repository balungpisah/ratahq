# Gates: raya knowledge integration

Scope: Integrate lifecycle and rating decisions without contract drift.

- [x] K1: Lifecycle and rating leaves are fully met.
  CHECK: node /Users/laptopdp/.agents/skills/unlazy/scripts/gate-check.mjs --status gates/raya-contribution/leaf-lifecycle.md gates/raya-contribution/leaf-rating.md
  EXPECT: /ALL MET/
  EVIDENCE: gates/raya-contribution/leaf-rating.md: 3 gates | ALL MET (6 met)

- [x] K2: The complete knowledge bundle lints with index coverage.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage
  EXPECT: /INDEX COVERAGE: complete/
  EVIDENCE: INDEX COVERAGE: complete | OKF 0.2 VALID
