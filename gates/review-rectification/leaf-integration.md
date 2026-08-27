# Gates: cold-review integration

Scope: Integrate all leaves; resolve recipient/lifecycle/status/scenario/gate findings; prove readiness for a final cold review.

- [x] IN1: All preserved cold-review findings and notes have explicit dispositions with affected concepts and evidence.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check findings
  EXPECT: /REVIEW FINDINGS: 27\/27 disposed/, /FRESH REVIEW FINDINGS: 8\/8 disposed/, /IMMUTABLE REVIEW FINDINGS: 3\/3 disposed/, /A9919E5 FINAL REVIEW FINDINGS: 8\/8 disposed/, and /D97594F COLD REVIEW FINDINGS: 4\/4 disposed/
  EVIDENCE: The findings checker reports 27/27 original, 8/8 follow-on, 3/3 immutable-baseline, 8/8 a9919e5, and 4/4 d97594f items disposed. The five reports remain verbatim at 1,098, 432, 465, 385, and 444 lines; the newest SHA-256 is `c7c972700863deda070f63332544d8803274b502c7294c6a5c183165e1f4b1b3`, with earlier identities still verified by the checker.

- [x] IN2: Recipient assurance and projection lifecycle define control classes, downstream privity, remedy, live/fixed/expiring modes, acknowledgement, notice failure, refresh, and stale-use liability by consequence class.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check lifecycle
  EXPECT: /RECIPIENT ASSURANCE SHAPE: present/ and /DELIVERY FAILURE SHAPE: present/
  EVIDENCE: `RECIPIENT ASSURANCE SHAPE: present` and `DELIVERY FAILURE SHAPE: present`; the assurance card states technical, contractual, audit, and legal limits, and the delivery card distinguishes sent, delivered, acknowledged, refreshed, failed-notice, and stale-use states.

- [x] IN3: Structured scenarios and mutation tests preserve declared fields and reviewed counterexamples while remaining honestly labeled as textual regression evidence.
  CHECK: python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md && bash scripts/test_rebase_checks.sh
  EXPECT: /SCENARIOS: 37\/37 present/, /TEXTUAL OUTCOME ANCHORS: 14\/14 present/, /SEMANTIC REVIEW: human immutable review required/, and /REBASE_CHECK_TESTS_OK/
  EVIDENCE: The checker reports 37/37 scenarios, complete fields/threats, 14/14 textual anchors, and mandatory immutable review. Replacement/additive mutants now cover runtime-only independence, Common-informed selection, missing lineage, coincidental equality, single-measure shopping, post-result thresholds, and averaging away a failed dimension, alongside earlier attacks. They remain narrow textual alarms.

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
  EVIDENCE: Commands report index coverage complete across 78 concept cards, `OKF 0.2 VALID`, linter tests passing, rebase 36/36 with zero job-core leaks, 37/37 scenarios, all five review disposition totals, all rectification shapes, `REBASE_CHECK_TESTS_OK`, noncircular wiring, no placeholders, and clean diff formatting.

- [x] IN7: Four-pass integration audit finds no unresolved blocker, direct contradiction, falsely stable mechanism, or unsupported completion claim.
  EVIDENCE: Pass 1 verified 78 concept cards, five source reports, statuses, links, index and noncircular gates. Pass 2 traced proposition→complete harm/tolerance policy and proposition→Common-blind design selection→runtime derivation→outputs/delivery/lifecycle. Pass 3 replayed all 27+8+3+8+4 review items through S01–S37 and mutants. Pass 4 searched runtime-only proof, public-method copying, role exposure, metric shopping, aggregate/subgroup hiding, post-result thresholds, hidden inputs, and readiness overclaim. It repaired stale edge, rating and re-entry/compound wording; no direct contradiction remains. G19 and aggregate G27 remain open for a new immutable review.
