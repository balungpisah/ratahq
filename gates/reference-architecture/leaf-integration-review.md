# Gates: reference-architecture integration and review

Scope: Integrate the fourteen-card reference architecture, deterministic checks, navigation, lineage and immutable human review.

- [x] I1: All fourteen cards are indexed, structurally valid and linked from existing canonical architecture/trust cards where materially required.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage
  EXPECT: /INDEX COVERAGE: complete/ and /OKF 0\.2 VALID/
  EVIDENCE: `python3 scripts/okf_lint.py knowledge --check-index-coverage` reports `INDEX COVERAGE: complete` and `OKF 0.2 VALID`; the architecture checker reports 14/14 cards. Both new cards and the preserved/reconciled rejected review are indexed.

- [x] I2: The reference-architecture checker and its negative mutation suites validate inventory, modules, state, privacy, research, scenarios and immutable-review evidence while disclaiming semantic proof.
  CHECK: python3 scripts/check_reference_architecture.py knowledge --check all && bash scripts/test_reference_architecture_checks.sh
  EXPECT: /REFERENCE ARCHITECTURE DOCUMENTATION: complete/ and /REFERENCE_ARCHITECTURE_CHECK_TESTS_OK/
  EVIDENCE: The checker reports 14/14 cards plus complete modules/state/privacy/research/scenarios and still prints `SEMANTIC REVIEW: immutable human review required`. Mutations reject missing bootstrap/root lifecycle/selection phase/module ownership, assurance laundering, forbidden truth/oracle claims, missing papers, malformed scenarios and early/late missing IDs; all sixteen review-checker adversarial tests pass.

- [x] I3: All earlier production-documentation and trust-foundation suites still pass without placeholders or diff errors.
  CHECK: bash scripts/test_production_docs.sh && if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this' knowledge --glob '!**/references/**'; then exit 1; else echo NO_PLACEHOLDERS; fi && git diff --check
  EXPECT: /ALL_PRODUCTION_DOCUMENTATION_GATES_OK/ and /NO_PLACEHOLDERS/
  EVIDENCE: `bash scripts/test_production_docs.sh` reports `ALL_PRODUCTION_DOCUMENTATION_GATES_OK`; the exact non-reference placeholder scan and `git diff --check` pass after the repair.

- [x] I4: All four authored reference-architecture leaves pass parent replay and the aggregate reference-architecture runner reports complete.
  CHECK: bash scripts/test_reference_architecture.sh
  EXPECT: /ALL_REFERENCE_ARCHITECTURE_GATES_OK/
  EVIDENCE: Parent replay reports `ALL MET (26 met)` across the four authored leaves, and `bash scripts/test_reference_architecture.sh` reports `ALL_REFERENCE_ARCHITECTURE_GATES_OK` after replaying all prior and second-repair checks, including root/genesis, four-phase derivation, AR-37/38 and sixteen review-parser tests.

- [ ] I5: A fresh independent review of an exact clean commit is first written to temporary Markdown, then preserved verbatim with baseline, line count, SHA-256, verdict and exact finding counts; every accepted finding is repaired or explicitly retained.
  CHECK: python3 scripts/check_reference_architecture_review.py reference-architecture-review-evidence.json
  EXPECT: /REFERENCE ARCHITECTURE REVIEW: verified/ and /REVIEW BLOCKERS: 0/
  EVIDENCE: pending
