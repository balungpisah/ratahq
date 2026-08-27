# Gates: cold-review integration

Scope: Integrate all leaves; resolve recipient/lifecycle/status/scenario/gate findings; prove readiness for a final cold review.

- [x] IN1: All preserved cold-review findings and notes have explicit dispositions with affected concepts and evidence.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check findings
  EXPECT: /REVIEW FINDINGS: 27\/27 disposed/, /FRESH REVIEW FINDINGS: 8\/8 disposed/, /IMMUTABLE REVIEW FINDINGS: 3\/3 disposed/, and /A9919E5 FINAL REVIEW FINDINGS: 8\/8 disposed/
  EVIDENCE: The findings checker reports 27/27 original, 8/8 follow-on, 3/3 immutable-baseline, and 8/8 a9919e5 findings/notes disposed. The four reports remain verbatim at 1,098, 432, 465, and 385 lines with SHA-256 `f994eb98cee487a778266fc0df5b64c677f934200315e6812c5da44a28b98d19`, `454fa34d75afc7d1b070c38a023d25d6b206710b37ea2d5dd189f8e1c8dda504`, `480deb4609592917af738dc2704d1f3c97f37d9ac789952ffc9723b5354fa4d4`, and `78d5a6b9b95cb0ac35556e9328124eb23329915cfe6f98d33aad33675ed0aaf8`.

- [x] IN2: Recipient assurance and projection lifecycle define control classes, downstream privity, remedy, live/fixed/expiring modes, acknowledgement, notice failure, refresh, and stale-use liability by consequence class.
  CHECK: python3 scripts/check_review_rectification.py knowledge --check lifecycle
  EXPECT: /RECIPIENT ASSURANCE SHAPE: present/ and /DELIVERY FAILURE SHAPE: present/
  EVIDENCE: `RECIPIENT ASSURANCE SHAPE: present` and `DELIVERY FAILURE SHAPE: present`; the assurance card states technical, contractual, audit, and legal limits, and the delivery card distinguishes sent, delivered, acknowledged, refreshed, failed-notice, and stale-use states.

- [x] IN3: Structured scenarios and mutation tests preserve declared fields and reviewed counterexamples while remaining honestly labeled as textual regression evidence.
  CHECK: python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md && bash scripts/test_rebase_checks.sh
  EXPECT: /SCENARIOS: 35\/35 present/, /TEXTUAL OUTCOME ANCHORS: 12\/12 present/, /SEMANTIC REVIEW: human immutable review required/, and /REBASE_CHECK_TESTS_OK/
  EVIDENCE: The checker reports 35/35 scenarios, complete fields/threats, 12/12 textual outcome anchors, and `SEMANTIC REVIEW: human immutable review required`. Replacement and additive mutants cover Common reconstruction/access, authenticated publication, undefined residual envelope, and unobservable re-entry. The tooling and gates state that these are selected textual alarms, not general contradiction detection.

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
  EVIDENCE: Commands report index coverage complete, `OKF 0.2 VALID`, linter tests passing, rebase 36/36 with zero job-core leaks, 35/35 scenarios, all four review disposition totals, all rectification shapes, `REBASE_CHECK_TESTS_OK`, noncircular wiring, no placeholders, and clean diff formatting.

- [x] IN7: Four-pass integration audit finds no unresolved blocker, direct contradiction, falsely stable mechanism, or unsupported completion claim.
  EVIDENCE: Pass 1 verified 75 concept cards, four source reports, interfaces, statuses, links, index coverage, and noncircular gates. Pass 2 traced proposition→Common access or recipient derivation→four outputs→delivery/lifecycle and governance→residual influence→exit/observable return. Pass 3 replayed all 27+8+3+8 review items through S01–S35 and replacement/additive mutants. Pass 4 searched Common reconstruction/publication, unlike-unit bounds, unobservable return, semantic-check overclaim, hidden inputs, and architecture-readiness language. Two additional contradictions were corrected during reread: publication-to-every-viewer wording and non-material non-recall exposure. No direct contradiction remains; independent cold review remains root G19.
