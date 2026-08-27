# Gates: identity and integration-protocol repair integration

Scope: Reconcile all repair leaves, preserve earlier suites and require a fresh exact-commit cold review.

- [x] N1: All four repair leaves pass their own checks with direct evidence.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/integration-protocol-repair/leaf-human-identity.md && node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/integration-protocol-repair/leaf-operation-oauth.md && node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/integration-protocol-repair/leaf-event-evolution.md && node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/integration-protocol-repair/leaf-review-evidence.md
  EXPECT: /ALL MET/
  EVIDENCE: Parent replay reports all H1–H5, O1–O5, E1–E5 and R1–R5 met with direct checker/mutation evidence.

- [x] N2: Shared architecture, integration decision, vocabulary, index and log pass the reviewed-consumer structural consistency inventories; semantic closure remains N6.
  CHECK: python3 scripts/check_integration_protocol_repair.py knowledge --check all
  EXPECT: /ALARMS: pass/
  EVIDENCE: The 2026-08-28 all-category run returned complete/consistent for human identity/canonical-person facts, participation epoch/membership/binding, Operation/OAuth, event/evolution and exact review reconciliation, followed by `ALARMS: pass (not semantic proof)`. Inventories include declared person/epoch/membership/origin/claim/notice consumers and retain the independent semantic-review disclaimer.

- [x] N3: Destructive mutations reject every old contradiction and each cold-review failure mode.
  CHECK: bash scripts/test_integration_protocol_repair_checks.sh
  EXPECT: /INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK/
  EVIDENCE: `INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK mutations=118` verifies the five exact rejected artifacts/reconciliations plus the passing review/reconciliation and rejects removals or additive contradictions for canonical-person fact separation/current-effect combinations, participation-epoch ownership/cardinality/atomicity, membership/binding lifecycle, unbound PAR and exact human OAuth origin, claim provenance/survival, post-exit protected continuity, handle singularity, readiness chronology, notice identity/lifecycle, scoped shell and the earlier Operation/workload/event findings.

- [x] N4: OKF/index, production-documentation, reference-architecture and technology-selection suites all pass after the repair.
  CHECK: bash scripts/test_integration_protocol_repair.sh
  EXPECT: /ALL_INTEGRATION_PROTOCOL_REPAIR_GATES_OK/
  EVIDENCE: Direct 2026-08-28 replay returned `REBASE_CHECK_TESTS_OK`, `ALL_PRODUCTION_DOCUMENTATION_GATES_OK`, `ALL_REFERENCE_ARCHITECTURE_GATES_OK`, `ALL_TECHNOLOGY_SELECTION_GATES_OK`, `INDEX COVERAGE: complete` and `OKF 0.2 VALID`. The historical integration selector checker was narrowed from a universal record shell to exact external-request/application-mediated-record scope with two destructive fixtures.

- [x] N5: Diff hygiene and non-reference placeholder scans pass without implementation or production-readiness overclaim.
  CHECK: git diff --check
  EXPECT: empty output
  EVIDENCE: `git diff --check` is empty and the aggregate non-reference marker scan finds no TODO/TBD/FIXME/placeholder/coming-soon/fill-this marker. Current cards and reconciliation retain the explicit conceptual-only, no-implementation/no-production-readiness boundary.

- [x] N6: A fresh independent review of an exact clean repair commit reports zero Blockers and zero unresolved Majors, with its temporary Markdown preserved and cryptographically bound.
  CHECK: python3 scripts/check_integration_protocol_repair_review.py integration-protocol-repair-review-evidence.json
  EXPECT: /INTEGRATION PROTOCOL REPAIR REVIEW: verified/
  EVIDENCE: The independent review of exact clean commit `e79bd4da65a3dfb950bf1e779e2a253b11296cae` reports `Ready with bounded nonblocking corrections`, 0 Blockers, 0 Majors, 2 Minors and 5 Notes. Its temporary artifact is preserved verbatim as a tracked 448-line file with SHA-256 `384c616d696e0ae74e5529089d6fbb79285b996e39ead9c89d6febff904e7762`; both Minors and all Notes are reconciled, the bounded corrections are committed at `cfb0448de7479bd85c80b475b5ab82085a65d846`, and the immutable evidence checker verifies commit ancestry, bytes, counts, verdict and rows.
