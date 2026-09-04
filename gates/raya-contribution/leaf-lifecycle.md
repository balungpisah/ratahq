# Gates: raya lifecycle vocabulary

Scope: Close contribution-seam Gap 7 in the canonical claim-lifecycle knowledge card.

- [x] L1: The claim lifecycle card contains every §5 raya-to-RataHQ mapping, including withdrawal-of-consent distinction.
  CHECK: rg -n 'withdraw_vouch|file_case|voided|upheld|rule_appeal|verify|withdraw_consent|proven-false-stake-returned' knowledge/evidence/claim-lifecycle.md
  EXPECT: /withdraw_consent/
  EVIDENCE: `knowledge/evidence/claim-lifecycle.md:39-47` records all nine §5 rows: `withdraw_vouch`, `file_case`, voided/upheld/appeal rulings, `verify`, the three no-word mappings, and `withdraw_consent`; the exact CHECK passed.

- [x] L2: The card names RataHQ work for Expiry and Supersession and states that raya never sends Correction.
  CHECK: rg -n 'Expiry|Supersession|Correction|review-need|supersedes|never sends' knowledge/evidence/claim-lifecycle.md
  EXPECT: /never sends/
  EVIDENCE: `knowledge/evidence/claim-lifecycle.md:44-46` says raya never sends Correction, witnessed facts use `supersedes`, replacement lineage changes scoped eligibility, and Expiry adds a review-need date without decay; the exact CHECK passed.

- [x] L3: Lifecycle semantics remain compatible with founding laws and the bundle lints.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage
  EXPECT: /INDEX COVERAGE: complete/
  EVIDENCE: INDEX COVERAGE: complete | OKF 0.2 VALID
