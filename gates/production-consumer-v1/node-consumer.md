# Gates: consumer command branch

Scope: Integrate the owning-service consumer operation and its versioned HTTP adapter.

- [x] N1: Consumer-service leaf is independently replayed.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/production-consumer-v1/leaf-consumer-service.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 leaf gate reported ALL MET.

- [x] N2: HTTP API leaf is independently replayed.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/production-consumer-v1/leaf-api.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 leaf gate reported ALL MET.

- [x] N3: The typed service result bytes are stable across retry and restart and preserve every provenance/refusal field; process gate J3 separately owns HTTP byte stability.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test consumer_service_journey complete_admission_provenance_is_deterministic_and_durable -- --exact 2>&1 && echo PCV1_CN3_OK
  EXPECT: PCV1_CN3_OK
  EVIDENCE: 2026-08-31 exact repaired provenance durability test passed; process J3 separately passed.

- [x] N4: Consumer surface scan proves no experiment crate, execution-artifact upload, score route, shared operator token or maintenance token is reachable under `/api/v1`.
  CHECK: scripts/production-consumer/check-surface.sh
  EXPECT: PRODUCTION_CONSUMER_SURFACE_OK
  EVIDENCE: 2026-08-31 surface checker emitted `PRODUCTION_CONSUMER_SURFACE_OK`.

- [x] N5: Authoritative public-contract leaf is independently replayed.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/production-consumer-v1/leaf-public-contract.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 leaf gate reported ALL MET.

- [x] N6: Complete provenance and typed-refusal leaf is independently replayed.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/production-consumer-v1/leaf-provenance.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 leaf gate reported ALL MET.

- [x] N7: Two-live-tenant isolation leaf is independently replayed.
  CHECK: node /Users/laptopdp/.codex/skills/unlazy/scripts/gate-check.mjs --status gates/production-consumer-v1/leaf-multitenant.md
  EXPECT: /ALL MET/
  EVIDENCE: 2026-08-31 leaf gate reported ALL MET.
