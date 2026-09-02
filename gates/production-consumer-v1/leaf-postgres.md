# Gates: PostgreSQL service, operation and replay persistence

Scope: Make the complete service lineage and immutable consumer operation results durable with adapter parity, bounded readiness and skip-proof evidence. Client replay/token authority remains solely in the signed service composite.

- [x] P1: Store and PostgreSQL adapters implement identical complete-service snapshot plus operator-scoped atomic operation/exact-result semantics, with no dead parallel replay/token/current-authority tables or APIs.
  CHECK: cd engine && cargo test --locked -p ratahq-store -p ratahq-store-postgres --lib 2>&1 && echo PCV1_P1_OK
  EXPECT: PCV1_P1_OK
  EVIDENCE: 2026-08-31 `cargo test --locked -p ratahq-store -p ratahq-store-postgres --lib` — 13 store-memory and 5 PostgreSQL-library tests passed; schema-clean check found no dead table definitions or legacy-unscoped bucket.

- [x] P2: Real PostgreSQL proves idempotent identical writes, conflicting replay refusal, revision fencing, concurrent replay single-use, exact readback and restart recovery without skips.
  CHECK: scripts/production-consumer/postgres-gate.sh
  EXPECT: PRODUCTION_CONSUMER_POSTGRES_OK
  EVIDENCE: 2026-08-31 real disposable PostgreSQL ran all 18 adapter tests with zero failures/skips, including atomic concurrency/operator isolation, exact migration verification and bounded readiness; direct rerun used `RATAHQ_TEST_DATABASE_URL=... cargo test ... -- --test-threads=1`.

- [x] P3: Migrations are forward-only, bounded, integrity checked and preserve the existing registry/genesis lineage under an explicit compatibility test.
  CHECK: scripts/production-consumer/postgres-gate.sh && echo PCV1_P3_OK
  EXPECT: PCV1_P3_OK
  EVIDENCE: 2026-09-02 against real PostgreSQL (23/23, no skips), exact test `migration_preserves_registry_and_adds_complete_consumer_state` passed and asserted the 0004 operator/timestamp schema plus absence of three dead tables; additive migration 0005 (Contextual Passport v2 evidence: `evidence_records`, `evidence_transitions`, `evidence_deliveries`, `continuity_rosters`) now exists and is covered by `gates/contextual-passport-v2-phase3/leaf-persistence.md`.

- [x] P4: PostgreSQL crates pass strict lint and formatting.
  CHECK: cd engine && cargo clippy --locked -p ratahq-store -p ratahq-store-postgres --all-targets --all-features -- -D warnings && cargo fmt --all -- --check && echo PCV1_P4_OK
  EXPECT: PCV1_P4_OK
  EVIDENCE: 2026-08-31 `cargo clippy --locked -p ratahq-store -p ratahq-store-postgres --all-targets --all-features -- -D warnings` and `cargo fmt --all -- --check` passed.

- [x] P5: Runtime readiness proves a writable primary, exact migrations, every required current-schema DML privilege, forbidden PostgreSQL role attributes absent, and SELECT-only migration-ledger custody without domain writes.
  CHECK: scripts/production-consumer/postgres-gate.sh && echo PCV1_P5_OK
  EXPECT: PCV1_P5_OK
  EVIDENCE: 2026-08-31 final self-provisioned PostgreSQL gate ran 18/18 without skips and emitted `PRODUCTION_CONSUMER_POSTGRES_OK`; the readiness test exercised every required/forbidden table privilege plus SUPERUSER, CREATEDB, CREATEROLE, REPLICATION and BYPASSRLS negatives before its positive DML path.
