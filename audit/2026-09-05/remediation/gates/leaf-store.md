# Gates: store continuity signatures

Scope: PERSIST-06. Own `engine/ratahq-store/src/lib.rs`, `memory.rs`, and `engine/ratahq-store-postgres/**`. PLAN.md contract 26.

- [x] G1: PERSIST-06 regressions pass against ratahq-store-postgres (validator, memory adapter, postgres adapter when a database is configured).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-store-postgres PERSIST-06
  EXPECT: REGRESSION_PASSED: PERSIST-06:
  EVIDENCE: REGRESSION_PASSED: PERSIST-06: 4 executed (lib validator + tests/remediation_persist_06.rs validator/memory/postgres; 0 ignored). With RATAHQ_TEST_DATABASE_URL on a disposable postgres:16.15-alpine, postgres adapter writes ran in 1.59s (no skip). Without the URL the same 4 names still execute: postgres adapter falls back to the shared validator, never #[ignore].

- [x] G2: PERSIST-06 regressions also pass in ratahq-store (shared table + memory adapter).
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-store PERSIST-06
  EXPECT: REGRESSION_PASSED: PERSIST-06:
  EVIDENCE: REGRESSION_PASSED: PERSIST-06: 3 executed (persist_06_tests::validator, memory::validator, memory::adapter shape/CAS/conflict). Full `cargo test -p ratahq-store`: 23 passed, 0 failed, 0 ignored.

- [x] G3: rustfmt is clean for both owned packages.
  CHECK: cargo fmt --manifest-path engine/Cargo.toml -p ratahq-store -p ratahq-store-postgres -- --check && echo FMT_OK
  EXPECT: FMT_OK
  EVIDENCE: FMT_OK (`cargo fmt -p ratahq-store -p ratahq-store-postgres` then `--check`). clippy `--all-targets --all-features -D warnings` on both packages: exit 0.

- [x] G4: Four passes completed (implement, expert re-read, defect hunt, polish) with validation before either adapter write and RecordRefused not SQL/backend failure.
  EVIDENCE: Pass 1 — shared `check_continuity_roster` requires exactly 128 lowercase hex before either adapter write; table `continuity_signature_shape_cases` (empty/short/long/nonhex/uppercase/valid) reused by postgres. Pass 2 — registry-snapshot gate kept loose (512/nonempty); crypto stays at the owner; shape judged before CAS so occupied-tenant malformed sigs are RecordRefused not RevisionConflict; migration 0005 CHECK left untouched (sqlx checksum). Pass 3 — audit trigger `x` is RecordRefused; invalid puts leave row/revision/journal unchanged; CAS/conflict still work; ran against real Postgres. Pass 4 — `is_lowercase_hex` shared with sha256; rustfmt; clippy -D warnings; CAS success journals once.
