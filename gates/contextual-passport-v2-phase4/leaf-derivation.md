# Gates: Contextual Passport v2 Phase 4 reliability and stewardship derivation

Scope: Prove the additive internal derivation candidate, exact and outward-rounded arithmetic,
eligible-trial extraction from durable evidence, dependency/control budgets, favorable/adverse and
stewardship separation, complete snapshot replay lineage, and all refusal classes. Meeting this leaf
authorizes no Phase 5, production activation, external pilot, person-facing contextual output, or
relaxation of `propagation-not-authorized`.

- [x] CP4-1: The service Phase 4 suite executes every named invariant, parameter-bound, replay,
  comparator, and matched attack test with zero failures.
  CHECK: python3 scripts/check_contextual_passport_v2_phase4.py --service
  EXPECT: CPV2_PHASE4_SERVICE_OK
  EVIDENCE: 2026-09-02 service runner passed with all 28 named Phase 4 tests present, including durable precommit, source-continuity binding, multi-handle-roster isolation, and full-derivation attack scenarios.

- [x] CP4-2: Deterministic bounded-precision Beta/Wilson evaluation is byte-identical on replay and
  outward rounding is monotone-conservative against a finer frozen grid.
  CHECK: python3 scripts/check_contextual_passport_v2_phase4.py --arithmetic
  EXPECT: CPV2_PHASE4_ARITHMETIC_OK
  EVIDENCE: 2026-09-02 arithmetic runner executed exact-cut replay, bit-identical bounded evaluation, coarse-versus-fine outward-rounding conservatism, and independent closed-form Beta(1,1)/Beta(2,1) enclosure references; emitted CPV2_PHASE4_ARITHMETIC_OK.

- [x] CP4-3: Every one of the twelve anti-circularity invariants and every governed parameter bound
  has an executed named refusal test.
  CHECK: python3 scripts/check_contextual_passport_v2_phase4.py --refusals
  EXPECT: CPV2_PHASE4_REFUSALS_OK
  EVIDENCE: 2026-09-02 refusal runner executed 12 named invariant tests, every parameter-bound mutation, post-outcome declaration and continuity-key refusals, stewardship overlap refusal, and four full-derivation matched attack classes; emitted CPV2_PHASE4_REFUSALS_OK.

- [x] CP4-4: Phase 4 and the workspace pass formatting, strict lint, check, service/store/Postgres
  library tests, and the aggregate suite has only the documented seventeen environment-gated failures.
  CHECK: python3 scripts/check_contextual_passport_v2_phase4.py --workspace
  EXPECT: CPV2_PHASE4_WORKSPACE_OK
  EVIDENCE: 2026-09-02 workspace runner passed fmt, workspace clippy -D warnings, workspace check, service/store/Postgres library suites, and recognized exactly the documented 17 absent-environment failures in the no-fail-fast aggregate.

- [x] CP4-5: All current repository gates and the Phase 3 disposable-Postgres gate still pass, with
  clean diff hygiene and unchanged production `propagation-not-authorized` behavior.
  CHECK: python3 scripts/check_contextual_passport_v2_phase4.py --regression
  EXPECT: CPV2_PHASE4_REGRESSION_OK
  EVIDENCE: 2026-09-02 regression runner emitted ALL_CURRENT_GATES_OK and CPV2_PHASE3_ALL_OK (disposable PostgreSQL 23/23, zero skips), with clean diff hygiene and the production PropagationNotAuthorized branch present.
