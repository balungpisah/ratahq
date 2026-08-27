# Gates: reference-architecture integration and review

Scope: Integrate the fourteen-card reference architecture, deterministic checks, navigation, lineage and immutable human review.

- [x] I1: All fourteen cards are indexed, structurally valid and linked from existing canonical architecture/trust cards where materially required.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage
  EXPECT: /INDEX COVERAGE: complete/ and /OKF 0\.2 VALID/
  EVIDENCE: `python3 scripts/okf_lint.py knowledge --check-index-coverage` reports `INDEX COVERAGE: complete` and `OKF 0.2 VALID`; the architecture checker reports 14/14 cards. Both new cards and the preserved/reconciled rejected review are indexed.

- [x] I2: The reference-architecture checker and its negative mutation suites validate inventory, modules, state, privacy, research, scenarios and immutable-review evidence while disclaiming semantic proof.
  CHECK: python3 scripts/check_reference_architecture.py knowledge --check all && bash scripts/test_reference_architecture_checks.sh
  EXPECT: /REFERENCE ARCHITECTURE DOCUMENTATION: complete/ and /REFERENCE_ARCHITECTURE_CHECK_TESTS_OK/
  EVIDENCE: The checker reports 14/14 cards plus complete modules/state/privacy/research/scenarios and still prints `SEMANTIC REVIEW: immutable human review required`. Mutations reject missing bootstrap/root lifecycle/selection phase/module ownership, assurance laundering, forbidden truth/oracle claims, missing papers, malformed scenarios and early/late missing IDs; all twenty-three review-checker positive/adversarial tests pass, including alternative heading forms, contradictory evidence declarations, and preservation of inline examples.

- [x] I3: All earlier production-documentation and trust-foundation suites still pass without placeholders or diff errors.
  CHECK: bash scripts/test_production_docs.sh && if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this' knowledge --glob '!**/references/**'; then exit 1; else echo NO_PLACEHOLDERS; fi && git diff --check
  EXPECT: /ALL_PRODUCTION_DOCUMENTATION_GATES_OK/ and /NO_PLACEHOLDERS/
  EVIDENCE: `bash scripts/test_production_docs.sh` reports `ALL_PRODUCTION_DOCUMENTATION_GATES_OK`; the exact non-reference placeholder scan and `git diff --check` pass after the repair.

- [x] I4: All four authored reference-architecture leaves pass parent replay and the aggregate reference-architecture runner reports complete.
  CHECK: bash scripts/test_reference_architecture.sh
  EXPECT: /ALL_REFERENCE_ARCHITECTURE_GATES_OK/
  EVIDENCE: Parent replay reports `ALL MET (26 met)` across the four authored leaves, and `bash scripts/test_reference_architecture.sh` reports `ALL_REFERENCE_ARCHITECTURE_GATES_OK` after replaying all prior and second-repair checks, including root/genesis, four-phase derivation, AR-37/38 and twenty-three review-parser tests.

- [x] I5: A fresh independent review of an exact clean commit is first written to temporary Markdown, then preserved verbatim with baseline, line count, SHA-256, verdict and exact finding counts; every accepted finding is repaired or explicitly retained.
  CHECK: python3 scripts/check_reference_architecture_review.py reference-architecture-review-evidence.json
  EXPECT: /REFERENCE ARCHITECTURE REVIEW: verified/ and /REVIEW BLOCKERS: 0/
  EVIDENCE: The review was written first to `/tmp/ratahq-reference-architecture-third-review.sYfHm1/ratahq-okf-0.2-reference-architecture-third-cold-review.md` and preserved byte-for-byte as `knowledge/references/ratahq-okf-0.2-reference-architecture-third-cold-review-de06248.md`: exact baseline `de0624890078575a28219bfa054b4ccfa01780cd`, 231 lines, SHA-256 `a0099c8e38792d7f70c3f1148fc4bb0319d946d797bb5bd95eb9f3938bb72eb7`, Ready-with-bounded-gates verdict, 0 Blocker, 0 Major, 2 Minor, 3 Note, and no unresolved Major IDs. RA-MIN-07 and RA-MIN-08 are repaired; RA-NOTE-09 through RA-NOTE-11 remain explicit stage boundaries. Machine evidence enumerates all five exact headings and verifies the tracked immutable artifact.
