# Gates: identity and integration-protocol repair integration

Scope: Reconcile all repair leaves, preserve earlier suites and require a fresh exact-commit cold review.

- [x] N1: All four repair leaves pass their own checks with direct evidence.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/integration-protocol-repair/leaf-human-identity.md && node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/integration-protocol-repair/leaf-operation-oauth.md && node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/integration-protocol-repair/leaf-event-evolution.md && node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/integration-protocol-repair/leaf-review-evidence.md
  EXPECT: /ALL MET/
  EVIDENCE: Parent replay reports all H1–H5, O1–O5, E1–E5 and R1–R5 met with direct checker/mutation evidence.

- [x] N2: Shared architecture, integration decision, vocabulary, index and log use one noncontradictory cardinality and authority model.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check all
  EXPECT: /INTEGRATION PROTOCOL SEMANTIC REPAIR: complete/
  EVIDENCE: `check_integration_protocol_repair.py --check all` reports all five sections and `INTEGRATION PROTOCOL SEMANTIC REPAIR: complete`; current-card old-doctrine/installation scans are clean except explicit rejection or superseded history.

- [x] N3: Destructive mutations reject every old contradiction and each cold-review failure mode.
  CHECK: bash scripts/test_integration_protocol_repair_checks.sh
  EXPECT: /INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK/
  EVIDENCE: Seventeen repair mutations plus updated historical rebase, production, architecture and technology mutation suites pass.

- [x] N4: OKF/index, production-documentation, reference-architecture and technology-selection suites all pass after the repair.
  CHECK: bash scripts/test_integration_protocol_repair.sh
  EXPECT: /ALL_INTEGRATION_PROTOCOL_REPAIR_GATES_OK/
  EVIDENCE: `bash scripts/test_integration_protocol_repair.sh` reports `ALL_INTEGRATION_PROTOCOL_REPAIR_GATES_OK` after replaying every named suite and four leaf ledgers.

- [x] N5: Diff hygiene and non-reference placeholder scans pass without implementation or production-readiness overclaim.
  CHECK: git diff --check
  EXPECT: empty output
  EVIDENCE: Aggregate placeholder scan and `git diff --check` pass; all new decisions retain conceptual-only and production-not-authorized boundaries.

- [ ] N6: A fresh independent review of an exact clean repair commit reports zero Blockers and zero unresolved Majors, with its temporary Markdown preserved and cryptographically bound.
  CHECK: python3 scripts/check_integration_protocol_repair_review.py integration-protocol-repair-review-evidence.json
  EXPECT: /INTEGRATION PROTOCOL REPAIR REVIEW: verified/
  EVIDENCE: Pending.
