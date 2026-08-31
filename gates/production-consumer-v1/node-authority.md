# Gates: durable authority branch

Scope: Integrate complete service durability, strict workload authentication and PostgreSQL replay/operation persistence.

- [x] N1: Complete sealed service-state leaf is independently replayed.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/production-consumer-v1/leaf-service-state.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 leaf gate reported ALL MET.

- [x] N2: Client-authentication leaf is independently replayed.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/production-consumer-v1/leaf-client-auth.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 leaf gate reported ALL MET.

- [x] N3: PostgreSQL persistence leaf is independently replayed with no skip.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/production-consumer-v1/leaf-postgres.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 leaf gate reported ALL MET after root's real PostgreSQL 18/18 rerun.

- [x] N4: Cross-leaf restart test proves a token issued before process reconstruction remains valid only while every restored authority dependency remains current.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test consumer_restart_replay restart_revalidates_complete_authority_and_refuses_bad_composites -- --exact 2>&1 && echo PCV1_N4_OK
  EXPECT: PCV1_N4_OK
  EVIDENCE: 2026-08-31 final locked workspace passed the exact restart/revalidation test.

- [x] N5: Atomic state/outcome and bounded-retention leaf is independently replayed.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/production-consumer-v1/leaf-atomic-operation.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 leaf gate reported ALL MET.

- [x] N6: Supported client lifecycle leaf is independently replayed.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/production-consumer-v1/leaf-client-lifecycle.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 leaf gate reported ALL MET.
