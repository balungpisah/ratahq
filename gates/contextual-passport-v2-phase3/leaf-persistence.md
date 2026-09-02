# Gates: Contextual Passport v2 Phase 3 persistence and authorization

Scope: Prove the Phase 3 durable evidence boundary as implemented — write-ahead persistence through the existing `Store` contract, ed25519 signature authentication re-verified on rebuild, the deferred Section 6 field classes, non-reconstructing erasure tombstones, journal-ordered rebuild with bidirectional journal cross-checks, governor-signed tenant-bound state manifests, signed forward-only continuity rosters under a revision fence, and stored-declaration inspection authorization — with no silent PostgreSQL skip. Meeting this leaf authorizes no Phase 4 derivation, no production activation, no external pilot, no person-facing contextual output and no relaxation of `propagation-not-authorized`.

- [x] CP3-1: The service-crate Phase 3 suite passes with every Phase 3 foundation test and every review-hardening regression test executed by name.
  CHECK: python3 scripts/check_contextual_passport_v2_phase3.py --service
  EXPECT: CPV2_PHASE3_SERVICE_OK
  EVIDENCE: 2026-09-02 `check_contextual_passport_v2_phase3.py --service`: `cargo test --locked -p ratahq-service --lib` passed 94/94 with all 31 named Phase 3 foundation and review-hardening regression tests present; emitted `CPV2_PHASE3_SERVICE_OK`.

- [x] CP3-2: Store-contract and Postgres-library suites pass, including corrupted-bytes refusal on get and list, tombstone-digest refusal, the roster compare-and-set fence, and exact readiness-matrix coverage of every migrated domain table.
  CHECK: python3 scripts/check_contextual_passport_v2_phase3.py --store
  EXPECT: CPV2_PHASE3_STORE_OK
  EVIDENCE: 2026-09-02 `check_contextual_passport_v2_phase3.py --store`: `ratahq-store` 20/20 and `ratahq-store-postgres --lib` 6/6, including `evidence_reads_fail_closed_on_corrupted_bytes_get_and_list`, `corrupted_tombstone_bytes_are_refused_on_read`, `a_stale_expected_revision_refuses_and_changes_nothing` and `readiness_matrix_covers_every_migrated_domain_table_exactly`; emitted `CPV2_PHASE3_STORE_OK`.

- [x] CP3-3: The least-privilege boundary for the four migration 0005 tables agrees across the adapter readiness matrix, the deployment SQL template, the process gate and the readiness test, mirroring the adapter's actual statements.
  CHECK: python3 scripts/check_contextual_passport_v2_phase3.py --boundary
  EXPECT: CPV2_PHASE3_BOUNDARY_OK
  EVIDENCE: 2026-09-02 `check_contextual_passport_v2_phase3.py --boundary`: adapter `REQUIRED_TABLE_PRIVILEGES`, `deploy/sql/least-privilege.sql.example`, `scripts/production-consumer/process-journey.sh` and the readiness test agree exactly on `evidence_records` SELECT/INSERT/UPDATE, `evidence_transitions` and `evidence_deliveries` SELECT/INSERT, `continuity_rosters` SELECT/INSERT/UPDATE/DELETE (UPDATE for the `SELECT ... FOR UPDATE` fence); emitted `CPV2_PHASE3_BOUNDARY_OK`.

- [x] CP3-4: A disposable real PostgreSQL executes the five mandatory-evidence v2 parity tests and the extended least-privilege readiness test with zero failures and zero skips.
  CHECK: python3 scripts/check_contextual_passport_v2_phase3.py --postgres
  EXPECT: CPV2_PHASE3_POSTGRES_OK
  EVIDENCE: 2026-09-02 `check_contextual_passport_v2_phase3.py --postgres` ran `scripts/production-consumer/postgres-gate.sh` against a disposable `postgres:16.15-alpine` container: 23/23 adapter tests passed, 0 failed, 0 skipped, including the five `*_against_postgres` mandatory-evidence v2 parity tests and `runtime_readiness_requires_primary_writable_and_least_privilege_dml` exercising the v2 tables under the least-privilege role; emitted `PRODUCTION_CONSUMER_POSTGRES_OK` and `CPV2_PHASE3_POSTGRES_OK`.

- [x] CP3-5: Phase 3 crates pass strict lint and formatting.
  CHECK: cd engine && cargo clippy --locked -p ratahq-service -p ratahq-store -p ratahq-store-postgres --all-targets -- -D warnings && cargo fmt --all -- --check && echo CPV2_PHASE3_LINT_OK
  EXPECT: CPV2_PHASE3_LINT_OK
  EVIDENCE: 2026-09-02 `cargo clippy --locked -p ratahq-service -p ratahq-store -p ratahq-store-postgres --all-targets -- -D warnings` and `cargo fmt --all -- --check` passed; emitted `CPV2_PHASE3_LINT_OK`. `cargo clippy --workspace --all-targets -- -D warnings` is also clean.
