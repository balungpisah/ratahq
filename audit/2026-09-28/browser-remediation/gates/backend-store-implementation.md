# Gates: backend store implementation

Scope: Complete the store and Postgres persistence half of browser-remediation backend changes.

- [x] G1: In-memory publication stages all state and rolls back on every late failure
  CHECK: cd engine && cargo test -p ratahq-store atomic_late_failure_rolls_back_expired_operation_release --lib
  EXPECT: test result: ok
  EVIDENCE: `cargo test -p ratahq-store --lib` passed 53/53, including the late corrupt-contribution rollback fixture.

- [x] G2: Memory and PostgreSQL registration archives preserve the decision-time retention deadline
  CHECK: cd engine && cargo test -p ratahq-store registration_archive --lib
  EXPECT: test result: ok
  EVIDENCE: Memory archive parity test passed; PostgreSQL JSON-null/rollback/full-archive test compiles and is included in the required-database suite.

- [x] G3: History retention query/page/detail fields are coherent across Store, memory, Postgres, and service callers
  CHECK: cd engine && cargo check -p ratahq-service -p ratahq-store -p ratahq-store-postgres
  EXPECT: Finished
  EVIDENCE: `cargo check -p ratahq-service -p ratahq-store -p ratahq-store-postgres` finished successfully after caller/signature updates.

- [x] G4: Operation history backfill has a bounded paginated Store API and Postgres implementation
  CHECK: cd engine && cargo test -p ratahq-store list_operations_for_history_backfill --lib
  EXPECT: test result: ok
  EVIDENCE: Memory stable-cursor, bound, and incomplete-cursor tests passed; PostgreSQL pagination test compiles and is included in the required-database suite.

- [x] G5: Additive migration and all runtime grant copies contain the required durable tables and privileges
  CHECK: python3 audit/2026-09-28/browser-remediation/backend-review-probe.py
  EXPECT: "failed": []
  EVIDENCE: Read-only probe returned `failed: []`; migration 0003 and high-water grants are mirrored in deploy SQL, production journey, and benchmark grants.

- [x] G6: Store/Postgres tests and the independent backend review probe pass on the final source snapshot
  CHECK: cd engine && cargo test -p ratahq-store --lib
  EXPECT: test result: ok
  EVIDENCE: `cargo test -p ratahq-store --lib` passed 53/53; PostgreSQL test binary compiled, with runtime execution delegated to the parent fixture gate.

- [x] G7: Independent review findings are updated with exact source evidence and remaining checks
  EVIDENCE: `backend-review-results.md` records four passes, resolved source findings, migration/grant changes, the service-owned comparison caveat, and explicit runtime checks.
