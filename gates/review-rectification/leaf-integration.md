# Gates: cold-review integration

Scope: Integrate all leaves; resolve recipient/lifecycle/status/scenario/gate findings; prove readiness for a final cold review.

- [x] IN1: All 27 original findings and all eight first-fresh-review findings/notes have explicit dispositions with affected concepts and evidence.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check findings
  EXPECT: /REVIEW FINDINGS: 27\/27 disposed/ and /FRESH REVIEW FINDINGS: 8\/8 disposed/
  EVIDENCE: `REVIEW FINDINGS: 27/27 disposed`, `FRESH REVIEW FINDINGS: 8/8 disposed`, and `HISTORICAL CLAIMS: qualified`; both verbatim reports and both reconciliation registers are indexed, and every row names a repair plus residual validation.

- [x] IN2: Recipient assurance and projection lifecycle define control classes, downstream privity, remedy, live/fixed/expiring modes, acknowledgement, notice failure, refresh, and stale-use liability by consequence class.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check lifecycle
  EXPECT: /RECIPIENT ASSURANCE SHAPE: present/ and /DELIVERY FAILURE SHAPE: present/
  EVIDENCE: `RECIPIENT ASSURANCE SHAPE: present` and `DELIVERY FAILURE SHAPE: present`; the assurance card states technical, contractual, audit, and legal limits, and the delivery card distinguishes sent, delivered, acknowledged, refreshed, failed-notice, and stale-use states.

- [x] IN3: Thirty structured scenarios and mutation tests enforce fields and known reviewed invariants rather than inventory alone.
  CHECK: python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md && bash scripts/test_rebase_checks.sh
  EXPECT: /SCENARIOS: 30\/30 present/ and /REBASE_CHECK_TESTS_OK/
  EVIDENCE: `SCENARIOS: 30/30 present`, `STRUCTURED FIELDS: complete`, `REQUIRED THREATS: complete`, `SEMANTIC CONTRACTS: 7/7 guarded`, and `REBASE_CHECK_TESTS_OK`. Mutants remove S30 and introduce related-edge prior transfer, hidden-link selective unavailability, completeness leakage, protected-input penalty, and post-exit person discovery; every mutant is rejected.

- [x] IN4: Every concept carries the three readiness axes and vocabulary distinguishes all coverage dimensions.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check status
  EXPECT: /STATUS AXES: present/ and /COVERAGE VOCABULARY: present/
  EVIDENCE: `STATUS AXES: present` and `COVERAGE VOCABULARY: present`; no concept is marked architecture-ready, and source reports below references remain verbatim non-concept evidence.

- [x] IN5: Historical gates are machine-labeled, current gates execute through noncircular wiring, and no phrase-presence result claims semantic completion.
  CHECK: python3 scripts/check_gate_wiring.py --wiring-only
  EXPECT: /GATE WIRING: noncircular/
  EVIDENCE: `GATE WIRING: noncircular`; each superseded `gates/*.md` carries `historical: true`, IN5 invokes only the wiring checker, and the aggregate runner independently requires final-review evidence, substantive root status, current leaf status, structural checks, mutations, and diff hygiene. Structural outputs use `SHAPE: present`.

- [x] IN6: Bundle conformance, index coverage, links, rebase constraints, and all pre-review regression tests pass.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage && bash scripts/test_okf_lint.sh && python3 scripts/check_rebase.py knowledge && python3 scripts/check_review_rectification.py knowledge --check all
  EXPECT: /INDEX COVERAGE: complete/, /OKF 0\.2 VALID/, /REVIEW RECTIFICATION SHAPES: present/
  EVIDENCE: `INDEX COVERAGE: complete`, `OKF 0.2 VALID`, `OKF_LINTER_TESTS_OK`, `REBASE COVERAGE: complete (36/36)`, `CORE JOB-MARKET LEAKS: 0`, `SCENARIOS: 30/30 present`, `SEMANTIC CONTRACTS: 7/7 guarded`, `REVIEW RECTIFICATION SHAPES: present`, `REBASE_CHECK_TESTS_OK`, and `git diff --check` passed together. The aggregate runner intentionally remains red until G19 evidence exists.

- [x] IN7: Four-pass integration audit finds no unresolved blocker, direct contradiction, falsely stable mechanism, or unsupported completion claim.
  EVIDENCE: Pass 1 checked all interfaces, statuses, links, index coverage, and gate wiring. Pass 2 traced reliance→evidence→graph→outputs→recipient/lifecycle and governance→identity/disclosure/exit seams. Pass 3 replayed all F1–F6 counterexamples plus five executable mutants. Pass 4 searched completion claims and canonical vocabulary across all current cards, finding and correcting residual `low`/`controlled` consequence aliases. No card claims architecture readiness; independent review remains open at G19.
