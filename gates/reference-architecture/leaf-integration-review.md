# Gates: reference-architecture integration and review

Scope: Integrate the twelve-card reference architecture, deterministic checks, navigation, lineage and immutable human review.

- [x] I1: All twelve cards are indexed, structurally valid and linked from existing canonical architecture/trust cards where materially required.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage
  EXPECT: /INDEX COVERAGE: complete/ and /OKF 0\.2 VALID/
  EVIDENCE: The exact check reports `INDEX COVERAGE: complete` and `OKF 0.2 VALID`; integration added all twelve index entries and linked the architecture shell, authorization, runtime, and technology-selection cards to the new controlling contracts.

- [x] I2: The reference-architecture checker and its negative mutation suite validate inventory, modules, state, privacy, research and scenarios while disclaiming semantic proof.
  CHECK: python3 scripts/check_reference_architecture.py knowledge --check all && bash scripts/test_reference_architecture_checks.sh
  EXPECT: /REFERENCE ARCHITECTURE DOCUMENTATION: complete/ and /REFERENCE_ARCHITECTURE_CHECK_TESTS_OK/
  EVIDENCE: The checker reports 12/12 cards and complete modules/state/privacy/research/scenarios while requiring immutable semantic review. The negative suite reports `REFERENCE_ARCHITECTURE_CHECK_TESTS_OK` and rejects missing cards/module fields, graph authority, incremental-only correctness, credential-as-truth, missing paper provenance, and malformed scenarios.

- [x] I3: All earlier production-documentation and trust-foundation suites still pass without placeholders or diff errors.
  CHECK: bash scripts/test_production_docs.sh && if rg -n 'TODO|TBD|FIXME|placeholder|coming soon|fill this' knowledge --glob '!**/references/**'; then exit 1; else echo NO_PLACEHOLDERS; fi && git diff --check
  EXPECT: /ALL_PRODUCTION_DOCUMENTATION_GATES_OK/ and /NO_PLACEHOLDERS/
  EVIDENCE: The aggregate reference runner replays `scripts/test_production_docs.sh`, which reports `ALL_PRODUCTION_DOCUMENTATION_GATES_OK`; its placeholder scan and `git diff --check` also pass.

- [x] I4: All four authored reference-architecture leaves pass parent replay and the aggregate reference-architecture runner reports complete.
  CHECK: bash scripts/test_reference_architecture.sh
  EXPECT: /ALL_REFERENCE_ARCHITECTURE_GATES_OK/
  EVIDENCE: Parent gate replay reports `ALL MET (24 met)` across four leaves, and `bash scripts/test_reference_architecture.sh` reports `ALL_REFERENCE_ARCHITECTURE_GATES_OK`.

- [ ] I5: A fresh independent review of an exact clean commit is first written to temporary Markdown, then preserved verbatim with baseline, line count, SHA-256, verdict and exact finding counts; every accepted finding is repaired or explicitly retained.
  CHECK: python3 scripts/check_reference_architecture_review.py reference-architecture-review-evidence.json
  EXPECT: /REFERENCE ARCHITECTURE REVIEW: verified/ and /REVIEW BLOCKERS: 0/
  EVIDENCE: pending
