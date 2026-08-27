# Persistence and Rust ecosystem snapshot — 2026-08-27

This source record preserves volatile database and crate observations used by [authoritative persistence research](../prior-art/persistence-and-transaction-research.md). Versions and documentation are dated observations, not dependency pins, endorsements, security audits, or proof of RataHQ fit.

## PostgreSQL

| Surface | Observed source and fact | RataHQ caveat |
| --- | --- | --- |
| Current patched release | [PostgreSQL 18.6 release, 2026-08-13](https://www.postgresql.org/about/news/postgresql-186-1711-1615-1519-1424-and-19-beta-3-released-3365/) reports 28 security fixes, more than 110 bug fixes, and an SSI conflict-detection race fix | Evaluate on 18.6 or later patched 18.x; 19 Beta is not a production candidate |
| Serializable isolation | [Transaction isolation](https://www.postgresql.org/docs/18/transaction-iso.html) documents SSI, SQLSTATE `40001`, retry obligation and predicate-lock behavior | Serialization protects committed transaction schedules, not business semantics or unknown commit |
| Rebuild snapshot | [`SET TRANSACTION`](https://www.postgresql.org/docs/18/sql-set-transaction.html) documents `SERIALIZABLE READ ONLY DEFERRABLE` and exported snapshots | Snapshot lifetime/coordinator failure and explicit RataHQ watermarks still require tests |
| Constraints | [Constraints](https://www.postgresql.org/docs/18/ddl-constraints.html) recommends `UNIQUE`, `EXCLUDE`, or `FOREIGN KEY` rather than cross-row `CHECK`; [PostgreSQL 18 release notes](https://www.postgresql.org/docs/18/release-18.html) add temporal `WITHOUT OVERLAPS`/`PERIOD` constraints | Database constraints enforce only encoded invariants; restore/migration and temporal semantics still need exact design |
| Row-level security | [Row security](https://www.postgresql.org/docs/18/ddl-rowsecurity.html) documents default deny, owner/superuser/`BYPASSRLS` bypass, `FORCE ROW LEVEL SECURITY`, and referential-integrity covert-channel risk | Defense in depth only; use scoped roles/composite constraints and non-enumerating application outcomes |
| Outbox polling | [`SELECT ... SKIP LOCKED`](https://www.postgresql.org/docs/18/sql-select.html) says it gives an inconsistent view unsuitable for general reads but useful for queue-like tables | Use only for bounded work claiming, never authoritative completeness |
| Wake-up hint | [`LISTEN`](https://www.postgresql.org/docs/18/sql-listen.html) and [`NOTIFY`](https://www.postgresql.org/docs/18/sql-notify.html) document commit timing, setup race and transient notification behavior | Poll durable outbox state after connect/reconnect; notification is never the event record |
| Backup/PITR | [Continuous archiving and PITR](https://www.postgresql.org/docs/18/continuous-archiving.html) documents base backups, WAL archives, warm standby, consistent recovery points and timelines | Byte/database consistency does not prove current authorization or non-resurrection; restored scope stays quarantined |

## Preferred spike candidates

| Crate/tool | Observed version/source | Useful surface | Admission caveat |
| --- | --- | --- | --- |
| `sqlx` | [0.9.0](https://docs.rs/crate/sqlx/0.9.0), released 2026-05-21 | Pure-Rust PostgreSQL driver, explicit SQL, optional compile-time query checking, pool, transaction/savepoint, migration and notification support | Verify exact Rust/MSRV, TLS features, cancellation, commit ambiguity, SQLSTATE/constraint mapping, pool bounds and PostgreSQL 18.6 behavior; 0.9 followed a maintainer-organization transfer |
| `sqlx-cli` | [0.9.0 offline mode](https://docs.rs/crate/sqlx-cli/0.9.0) | `cargo sqlx prepare --workspace --check`, migration/database commands | Generated `.sqlx` metadata must match reviewed migrations and is not semantic proof |
| `#[sqlx::test]` | [SQLx 0.9 test macro](https://docs.rs/sqlx/0.9.0/sqlx/attr.test.html) | Per-test PostgreSQL databases, migrations and fixtures | Requires privileged test database management; failed databases persist for diagnosis; no crash/failover proof by itself |
| `proptest` | [1.11.0](https://docs.rs/crate/proptest/1.11.0), released 2026-03-24 | Generated inputs and shrinking for pure domain and persistence properties | Current project describes passive maintenance; review ownership/advisories and preserve deterministic regression cases |
| `proptest-state-machine` | [0.8.0](https://docs.rs/crate/proptest-state-machine/0.8.0), released 2026-03-24 | Abstract sequential state-machine sequence generation | Documentation says concurrent runner is not supported; retain a separate real concurrent transaction harness |
| `testcontainers` | [0.28.0](https://docs.rs/crate/testcontainers/0.28.0), released 2026-08-06 | Exact disposable PostgreSQL images and integration environments | Docker/runtime dependency and container startup do not reproduce managed service, storage, failover or production load automatically |

## Counter-candidates and references

| Candidate | Observed version/source | Useful lesson | Current disposition |
| --- | --- | --- | --- |
| `diesel` | [2.3.12](https://docs.rs/crate/diesel/2.3.12), released 2026-08-07; [`diesel_migrations` 2.3.2](https://docs.rs/diesel_migrations/2.3.2) | Mature typed query builder; versioned transactional migrations | Counter-spike only: `libpq`/native dependency and DSL add a boundary around PostgreSQL-specific semantics |
| `tokio-postgres` | [0.7.18](https://docs.rs/crate/tokio-postgres/0.7.18), released 2026-06-12 | Native asynchronous protocol client with typed query APIs | Low-level fallback; RataHQ would own more pooling, query verification and migration machinery |
| `outbox-postgres` | [0.3.0](https://docs.rs/crate/outbox-postgres/0.3.0), released 2026-06-13 | Same-transaction SQLx insertion, `SKIP LOCKED`, `LISTEN`/`NOTIFY`, polling, dead-letter example | Reference only: 25% docs.rs item coverage, SQLx 0.8.6 dependency, generic JSON/status/GC semantics, small/new project |
| `eventcore` and `eventcore-postgres` | [EventCore 2.0.1](https://docs.rs/eventcore/2.0.1) and [PostgreSQL adapter 2.0.1](https://docs.rs/crate/eventcore-postgres/2.0.1), both observed after rapid 2026 releases | Typed multi-stream event-sourcing API, PostgreSQL ACID/advisory-lock/checkpoint implementation | Reference/counter-spike only: full event sourcing is rejected; framework command semantics, immutable triggers, privacy and churn are load-bearing risks |
| KurrentDB `eventstore` | [Rust client 4.0.0](https://docs.rs/crate/eventstore/4.0.0) and [KurrentDB Rust guide](https://docs.kurrent.io/clients/rust/) | Dedicated stream revisions, event identity, subscriptions and gRPC client | Rejected initial authority: separate immutable event store and operational/protocol/data-gravity surface |
| `foundationdb` | [0.11.0](https://docs.rs/crate/foundationdb/0.11.0) wrapping FoundationDB's C API | Strict-serializable ordered KV transactions, explicit maybe-committed modeling | Rejected absent scale need: unsafe boot/FFI boundary, installed native client, pre-1.0 API warning, application-owned schema/index layer; FoundationDB transactions are bounded to about five seconds |
| CockroachDB | [Current developer basics](https://www.cockroachlabs.com/docs/stable/developer-basics.html) | Distributed ACID SQL, serializable default and PostgreSQL-wire compatibility | Rejected absent region/availability requirement: client retries, placement/operations and compatibility surface must earn their cost |

## Explicit observations

- SQLx's transaction type rolls back an in-progress transaction on drop, but that local cleanup rule does not prove a `COMMIT` whose response was lost did not commit. [SQLx transaction documentation](https://docs.rs/sqlx/0.9.0/sqlx/struct.Transaction.html)
- SQLx `PgListener` reconnects, while its own documentation says notifications received during a lost connection are not returned. A durable outbox scan is therefore mandatory. [SQLx `PgListener`](https://docs.rs/sqlx/0.9.0/sqlx/postgres/struct.PgListener.html)
- The outbox-postgres and EventCore PostgreSQL adapters observed here still depend on SQLx 0.8.6 while the current SQLx release is 0.9.0. This is not automatically unsafe, but it widens dependency/version evaluation and argues against premature framework adoption.
- FoundationDB's official developer guide describes strict-serializable ACID transactions and a roughly five-second long-transaction limit; the Rust wrapper exposes a `MaybeCommitted` concept. Those are useful comparison semantics, not reasons to choose FoundationDB. [FoundationDB developer guide](https://apple.github.io/foundationdb/developer-guide.html)

Recheck every version, owner, license, advisory, feature set, MSRV, transitive dependency, unsafe/native boundary and compatibility claim at spike freeze and again at implementation acceptance.
