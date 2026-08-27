# Gates: cold-review integration

Scope: Integrate all leaves; resolve recipient/lifecycle/status/scenario/gate findings; prove readiness for a final cold review.

- [x] IN1: All 27 original, eight first-fresh-review, and three immutable-baseline findings/notes have explicit dispositions with affected concepts and evidence.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check findings
  EXPECT: /REVIEW FINDINGS: 27\/27 disposed/, /FRESH REVIEW FINDINGS: 8\/8 disposed/, and /IMMUTABLE REVIEW FINDINGS: 3\/3 disposed/
  EVIDENCE: The findings checker reports `REVIEW FINDINGS: 27/27 disposed`, `FRESH REVIEW FINDINGS: 8/8 disposed`, and `IMMUTABLE REVIEW FINDINGS: 3/3 disposed`. The three verbatim reports are 1,098, 432, and 465 lines with SHA-256 `f994eb98cee487a778266fc0df5b64c677f934200315e6812c5da44a28b98d19`, `454fa34d75afc7d1b070c38a023d25d6b206710b37ea2d5dd189f8e1c8dda504`, and `480deb4609592917af738dc2704d1f3c97f37d9ac789952ffc9723b5354fa4d4`.

- [x] IN2: Recipient assurance and projection lifecycle define control classes, downstream privity, remedy, live/fixed/expiring modes, acknowledgement, notice failure, refresh, and stale-use liability by consequence class.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check lifecycle
  EXPECT: /RECIPIENT ASSURANCE SHAPE: present/ and /DELIVERY FAILURE SHAPE: present/
  EVIDENCE: `RECIPIENT ASSURANCE SHAPE: present` and `DELIVERY FAILURE SHAPE: present`; the assurance card states technical, contractual, audit, and legal limits, and the delivery card distinguishes sent, delivered, acknowledged, refreshed, failed-notice, and stale-use states.

- [x] IN3: Thirty-three structured scenarios and mutation tests enforce fields and known reviewed invariants rather than inventory alone.
  CHECK: python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md && bash scripts/test_rebase_checks.sh
  EXPECT: /SCENARIOS: 33\/33 present/, /SEMANTIC CONTRACTS: 10\/10 guarded/, and /REBASE_CHECK_TESTS_OK/
  EVIDENCE: The scenario checker reports `SCENARIOS: 33/33 present`, complete structured fields and threats, and `SEMANTIC CONTRACTS: 10/10 guarded`. `bash scripts/test_rebase_checks.sh` reports `REBASE_CHECK_TESTS_OK`, including discovery-laundering, zero-gain, and re-entry-resurrection mutations.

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
  EVIDENCE: The commands report `INDEX COVERAGE: complete`, `OKF 0.2 VALID`, `OKF_LINTER_TESTS_OK`, `REBASE COVERAGE: complete (36/36)`, all three review finding totals disposed, and `REVIEW RECTIFICATION SHAPES: present`; `git diff --check` also passes.

- [x] IN7: Four-pass integration audit finds no unresolved blocker, direct contradiction, falsely stable mechanism, or unsupported completion claim.
  EVIDENCE: Pass 1 verified 74 concept cards, interfaces, statuses, links, index coverage, and noncircular gates. Pass 2 traced reliance→access→graph→four outputs→recipient/lifecycle and governance→identity/disclosure/exit/re-entry. Pass 3 replayed all 27 original, eight follow-on, and three immutable findings through S01–S33, ten field-local contracts, and the expanded mutants. Pass 4 searched for Common/material leakage, perfect-Sybil language, recovery resurrection, anonymous publication, hidden inputs, and architecture-readiness claims. No direct contradiction remains; mechanisms and empirical thresholds remain honestly open; independent cold review remains open at root G19.
