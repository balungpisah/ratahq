# Gates: production-readiness documentation integration

Scope: All production-readiness cards compose with the reviewed trust foundation, remain navigable, and are independently reviewable.

- [x] I1: Every new concept is indexed and the complete OKF bundle remains conformant.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage
  EXPECT: /INDEX COVERAGE: complete/ and /OKF 0\.2 VALID/
  EVIDENCE: Parent replay reports `INDEX COVERAGE: complete`, `OKF 0.2 VALID`, and `OKF_LINTER_TESTS_OK` across the 100-card authored bundle.

- [x] I2: The production-readiness checker verifies identity, checklist, domains, required card inventory, readiness states, and cross-links.
  CHECK: python3 scripts/check_production_readiness.py knowledge --check all
  EXPECT: /PRODUCTION READINESS DOCUMENTATION: complete/
  EVIDENCE: The checker reports 21/21 production cards, complete identity/tenancy contract, complete 40-row checklist, explicit readiness states, and complete production-readiness documentation; its four negative mutations pass.

- [x] I3: Existing deterministic and mutation suites still pass and no authored concept contains unfinished marker language.
  CHECK: bash scripts/test_all_gates.sh && bash scripts/test_rebase_checks.sh && if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this' knowledge --glob '!**/references/**'; then exit 1; else echo NO_PLACEHOLDERS; fi
  EXPECT: /ALL_CURRENT_GATES_OK/, /REBASE_CHECK_TESTS_OK/, and /NO_PLACEHOLDERS/
  EVIDENCE: Parent replay reports `ALL_CURRENT_GATES_OK`, `REBASE_CHECK_TESTS_OK`, and `NO_PLACEHOLDERS`; legacy trust-foundation checks retain their explicit semantic limitations.

- [x] I4: A complete coverage matrix maps every production-readiness domain to its canonical card, accountable owner class, evidence class, and release-blocking failure state.
  CHECK: rg -n 'Coverage matrix|Accountable owner|Required evidence|Release-blocking failure' knowledge/operations/production-readiness-checklist.md
  EXPECT: Four matching checklist sections or columns.
  EVIDENCE: The canonical matrix has 40 populated rows and ten operational columns: domain/capability, canonical cards, accountable owner, required evidence, gate, failure/rollback, state, exception, expiry, and re-review.

- [ ] I5: A fresh independent immutable review report is preserved as temporary Markdown first, then copied verbatim with exact baseline, line count, SHA-256, verdict, and finding counts.
  EVIDENCE: pending
