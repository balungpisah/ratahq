# Gates: release-candidate integration branch

Scope: Integrate process evidence, operational packaging, reviews and all repository-wide validation.

- [x] I1: Real process/PostgreSQL leaf is independently replayed with no skips.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/production-consumer-v1/leaf-process.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 process leaf reported ALL MET after independent real PostgreSQL/process reruns.

- [x] I2: Operational packaging/readiness leaf is independently replayed.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/production-consumer-v1/leaf-operations.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 operations leaf reported ALL MET.

- [x] I3: Two fresh adversarial fit-to-close reviews and all accepted repairs are complete.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/production-consumer-v1/leaf-review.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 review leaf reported ALL MET; two distinct FIT_TO_CLOSE artifacts retain zero blocker/major findings.

- [x] I4: Locked full workspace tests and strict all-target/all-feature clippy pass.
  CHECK: scripts/production-consumer/workspace-gate.sh && echo PCV1_I4_OK
  EXPECT: PCV1_I4_OK
  EVIDENCE: 2026-08-31 self-provisioned locked workspace gate ran every test with real PostgreSQL/process variables, strict clippy and formatting, then emitted `PRODUCTION_CONSUMER_WORKSPACE_OK`.

- [x] I5: Formatting, repository gates, OKF/index coverage and all scoped production-consumer checks pass.
  CHECK: cd engine && cargo fmt --all -- --check && cd .. && scripts/test_all_gates.sh && python3 scripts/okf_lint.py knowledge --check-index-coverage && echo PCV1_I5_OK
  EXPECT: PCV1_I5_OK
  EVIDENCE: 2026-08-31 formatting passed; repository gates emitted `ALL_CURRENT_GATES_OK`; OKF emitted `INDEX COVERAGE: complete` and `OKF 0.2 VALID`.

- [x] I6: Explicit-path diff hygiene proves no protected path access, no accidental tracked artifact, and no staging/commit/push occurred.
  CHECK: scripts/production-consumer/check-diff-hygiene.sh
  EXPECT: PRODUCTION_CONSUMER_DIFF_HYGIENE_OK
  EVIDENCE: 2026-08-31 final explicit-path checker emitted `PRODUCTION_CONSUMER_DIFF_HYGIENE_OK`; diff check passed and cached diff is empty.
