---
type: Decision Record
title: PostgreSQL authoritative persistence and transaction decision
description: RataHQ selects PostgreSQL relational current state, append-addressable lifecycle history, one atomic Operation aggregate and outbox, and rebuildable derived generations without making an immutable event log the sole source of truth.
tags:
  - architecture
  - persistence
  - postgresql
  - transactions
  - outbox
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# PostgreSQL authoritative persistence and transaction decision

## Decision

RataHQ selects **PostgreSQL as the initial authoritative database**, with PostgreSQL 18.6 as the dated evaluation baseline. The logical model is **normalized relational current state plus append-addressable lifecycle history**, not full event sourcing. Every accepted application command uses the one authoritative [`Operation`](operation-receipt-and-effect-lifecycle.md) owned by the Application command, query, and event module. At the irreversible effect boundary, one declared transaction atomically commits the target owner's current-state mutation/revision/lifecycle record, the Operation's effect link and result, causal/invalidation/audit obligations, and transactional-outbox rows.

The initial system has one authoritative PostgreSQL database and one logical writable-primary authority. Logical module and schema ownership remain separate even when co-located. Read replicas, standby/failover products, regions, backup products, cloud services, connection proxies, object stores, search stores, graph engines, and external brokers remain unselected. A failover cannot create two accepted writer histories.

The initial derived graph, dependency index, projection, and search generations may be kept in separately owned PostgreSQL schemas when that is the smallest operable topology. They remain disposable, versioned, non-authoritative generations and can later move behind the existing event/interface boundary without moving source authority.

This is a conceptual technology selection. It **does not authorize implementation, production deployment, migration, personal-data ingestion, or advancement of a production-readiness row beyond `documented`**. It follows the [persistence and transaction research](../prior-art/persistence-and-transaction-research.md), [consistency and failure model](consistency-and-failure-model.md), [authoritative lifecycle](authoritative-state-and-lifecycle.md), and [derivation/rebuild contract](derivation-view-and-rebuild.md).

## Authoritative storage shape

Each authoritative owner receives a narrow schema or equivalently enforced ownership boundary. The application role has no ambient ability to write another owner's tables; maintenance and migration identities are separate, time-bounded, and audited. Storage co-location does not merge Registry, Identity, Authority, Evidence, Assurance, Audit, or other semantic ownership.

For each governed aggregate, the relational model separates:

1. **Current state** — one normalized row or bounded relational set with aggregate identity, canonical tenant/application scope, lifecycle state, monotonic revision, controlling policy/root/schema epochs, and the minimum current fields needed by its owner.
2. **Lifecycle journal** — one append-addressable transition record with stable event/operation identity, owner and aggregate identity, prior/new revision, transition type, actor/authority, tenant/application, distinct time meanings, causation, policy/schema versions, disposition, and protected-payload reference/digest.
3. **Protected payload** — purpose- and retention-bounded content stored separately enough that erasure, restriction, key destruction, or legal hold can change its disposition without rewriting the meaning of the lifecycle transition.
4. **Operation receipt (canonical `Operation` aggregate)** — the authenticated `ClientId`, `ApplicationId`, owning `TenantId`, major API line, operation kind and idempotency key; normalization version and complete semantic fingerprint; canonical phase, effect knowledge and final outcome; target transaction/revision/causal links; typed result or protected result reference; parent/child item coordinates, retry horizon and erasure-safe tombstone. “Operation receipt” is retained as a storage-shape name only: this is the one writable operation/idempotency authority, while HTTP, polling, queue and SDK records are projections or observations.
5. **Causal obligation** — transactional outbox and invalidation rows carrying stable identity, exact source coordinates, predecessor/stream revision, tenant/application, causation, schema, classification, retention, and payload/reference needed by the declared consumer.

The lifecycle journal is append-addressable, not physically immortal. A transition's existence and non-reusable tombstone may survive while protected content is erased or restricted. No digest, WAL record, replica, backup, outbox payload, audit row, or derived view may be used to reconstruct content whose authorized disposition is erased.

## Identity, tenancy, and temporal rules

- Every tenant-scoped authoritative key, uniqueness rule, index, foreign key, Operation, journal row, outbox item, inbox/checkpoint, and derived row carries the canonical non-null `TenantId` and exact `ApplicationId` wherever the architecture requires them. Operation idempotency additionally carries authenticated `ClientId`, major API line and operation kind. A globally unique row identifier never substitutes for scope.
- Composite database constraints carry tenant/application scope through references. Cross-tenant joins or mutations require a separately named interface and authority; they are not enabled by omitting the scope column.
- PostgreSQL row-level security is a **defense in depth**, with `ENABLE` and `FORCE ROW LEVEL SECURITY`, a non-owner/non-`BYPASSRLS` application role, explicit `USING` and `WITH CHECK`, transaction-local reset-safe scope context, pool-reuse tests, and negative tests. It is not the product authorization system. Superuser, ownership, referential-integrity side channels, maintenance paths, backup, logical replication, and policy mistakes remain separate threats.
- `occurred_at`, `effective_from`/`effective_until`, `observed_at`, `accepted_at`, and `recorded_at` remain distinct typed meanings. PostgreSQL `timestamptz`, range types, exclusion/temporal constraints, and transaction time may implement declared parts; no database default or temporal feature may collapse the meanings.
- Sequence values, transaction IDs, WAL positions, commit order, UUID ordering, and timestamps are not a global semantic order. Each authoritative aggregate retains its declared revision; cross-aggregate source cuts remain vectors/scoped sets.

## Transaction profile

### Authoritative command transaction

The default evaluation profile for authoritative mutations is `SERIALIZABLE`. Weaker isolation may be admitted for a named transaction class only after its complete invariants and operations are shown invariant-confluent or are enforced by one-statement compare-and-set plus database constraints under an adversarial concurrency test. Familiarity or a throughput benchmark is not sufficient.

One retryable transaction attempt:

1. begins with exact stable command inputs, Operation identity, authenticated `(ClientId, ApplicationId, owning TenantId, major API line, operation kind, idempotency key)` scope, explicit accepted-time candidate, randomness products, authority/context references, and expected revisions;
2. loads only the rows/predicates required to revalidate current authority, lifecycle, uniqueness, and command preconditions;
3. asks the Operation owner to resolve the existing aggregate: same normalized fingerprint returns its canonical state/result, a different fingerprint conflicts, and `effect-commit-pending`/`reconciling` remains explicit;
4. invokes a pure domain transition that performs no network, filesystem, queue, clock, random, telemetry-export, or external service effect;
5. writes the target current-state change with its expected revision, lifecycle journal record, the Operation committed-effect link/result, invalidations, minimized audit obligation, and outbox rows; and
6. commits once and returns the exact operation and committed aggregate revision.

SQLSTATE `40001` serialization failure and a proven pre-commit deadlock/abort may retry the complete pure attempt with the **same** command and operation identity under bounded backoff. Domain conflict, uniqueness conflict, denial, challenge, invalid input, expiry, or unsupported version is not a serialization retry. Retry exhaustion is a typed unavailable/conflict outcome, not success.

### Unknown commit

A client or worker timeout, cancellation, disconnect, process crash, failover, or error while awaiting `COMMIT` cannot prove rollback. The adapter outcome is `UnknownCommit`; canonically, the same Operation remains `effect-commit-pending` or enters `reconciling` with indeterminate knowledge. The caller queries that aggregate or retries the exact same scoped key and fingerprint. It never generates a new key, runs compensation, or repeats an external effect merely because the response was lost.

Driver rollback-on-drop is cleanup, not proof that a sent commit did not happen. Database and Rust error taxonomies must preserve `serialization-retryable`, `precommit-aborted`, `committed`, `rejected`, `conflict`, and `indeterminate/unknown-commit` as different observations that map into the canonical Operation fields rather than becoming a second state machine.

### Consistent source cuts

Long consequential rebuild reads use a `SERIALIZABLE READ ONLY DEFERRABLE` snapshot or an equivalently proven exported-snapshot protocol, after authorization freezes the required source/invalidation/policy cuts. Parallel readers may share only one exact database snapshot under a bounded coordinator lifetime. Snapshot identity does not replace the explicit aggregate/partition watermarks or make a historical cut currently eligible.

## Outbox, inbox, and external effects

The transactional outbox is a durable table, not a promise of delivery and not the audit ledger. The outbox row commits with its authoritative mutation. Workers claim bounded batches using queue-appropriate locking such as `FOR UPDATE SKIP LOCKED`; `LISTEN`/`NOTIFY` may wake a poller but is transient and never the durable signal. A periodic durable scan closes missed-notification gaps.

An internal consumer records event identity/inbox disposition, derived mutation, predecessor/gap result, and checkpoint in one transaction. Duplicate delivery is harmless; a sequence gap blocks contiguous watermark advancement. Poison/dead-letter state is an owned lifecycle with protected payload, retention, retry, repair, and terminal disposition—not deletion by a library's generic garbage collector.

For an external effect, RataHQ supplies a stable effect identity and source coordinates and records attempts and acknowledgements. Correct recovery requires authoritative, complete, current receiver acceptance evidence. Without it, the effect is `delivery-unknown`; neither an outbox nor deterministic retry can manufacture exactly-once observation.

## Erasure, restore, and WAL boundary

PostgreSQL WAL, physical replicas, and point-in-time archives are infrastructure recovery material, not the product lifecycle journal and not an erasure exception. The data inventory must cover table rows, TOAST, indexes, outbox/dead-letter payloads, logical decoding slots, replicas, backups, exports, test fixtures, and derived generations.

An erasure/restriction command atomically advances authoritative disposition, creates invalidation and serving fences, and records the minimal non-reusable tombstone. Physical removal from active/derived copies and expiry/filtering of backup material follow bounded owned workflows. Cryptographic deletion may assist but is not presumed complete merely because one key was removed.

Restored PostgreSQL bytes remain quarantined. Restore validates root/genesis, ownership, aggregate revisions, uniqueness, Operation/target effect links and tombstones, journal continuity, outbox/inbox coordinates, and later revocation/erasure/exit evidence before an enforcement snapshot reopens scope. WAL/PITR can restore database consistency; it cannot decide which older positive state remains authorized. Derived tables are rebuilt through a new four-phase chain and never promoted from backup as source truth.

## Rust persistence boundary and crate disposition

The domain kernel depends on owned persistence traits and RataHQ types, not `sqlx`, an ORM, PostgreSQL rows, JSON, or an event-sourcing framework. SQL and migration files are first-class reviewed source artifacts.

| Candidate | Disposition | Reason |
| --- | --- | --- |
| `sqlx` 0.9.0 | **Preferred disposable-spike client** | Explicit PostgreSQL SQL, optional compile-time query checking/offline metadata, transactions, pool, migrations, test databases, and transient notification support fit a narrow adapter. Production admission still requires cancellation/commit-ambiguity, type mapping, migration, TLS, pooling, and failure tests. |
| `sqlx-cli` 0.9.0 | **Preferred spike/build tool** | Offline query metadata and migration checks can bind SQL to the reviewed schema. Generated metadata is evidence to review, not proof of semantic correctness. |
| `proptest` 1.11.0 | **Preferred test candidate** | Generate/shrink lifecycle, retry, erasure, ordering, and rebuild sequences against a pure model and the database adapter. |
| `proptest-state-machine` 0.8.0 | Conditional test helper | Useful for sequential abstract-machine traces, but current documentation says its runner is sequential only; it cannot replace concurrent database race tests. |
| `testcontainers` 0.28.0 and `#[sqlx::test]` | **Preferred integration-test candidates** | Run exact patched PostgreSQL images, isolated schemas/databases, migrations, faults, and restore fixtures. Container success is not production topology evidence. |
| `diesel` 2.3.12 | Counter-candidate | Mature typed query/migration tooling, but its DSL and `libpq`/native boundary add indirection for PostgreSQL-specific transaction, range, RLS, locking, and snapshot work. Reopen if SQLx's static coverage or driver behavior fails a hard gate. |
| `tokio-postgres` 0.7.18 | Low-level fallback | Smaller native protocol surface, but it requires more owned pooling, migration, query checking, and mapping machinery. Use only if SQLx blocks a load-bearing protocol behavior. |
| `outbox-postgres` 0.3.0 | Reference only; do not admit yet | Demonstrates same-transaction insertion, `SKIP LOCKED`, polling plus notification, and dead-letter shape, but is young, lightly documented, pinned to SQLx 0.8.6, and its generic JSON/status/garbage-collection semantics do not satisfy RataHQ's exact lifecycle and erasure contract. |
| `eventcore`/`eventcore-postgres` 2.0.1 | Reference/counter-spike only | Typed multi-stream event sourcing is relevant prior art, but full event sourcing is not selected; rapid version churn, immutable-event triggers, reconstruction, privacy, and framework-owned command semantics are wrong defaults for the authoritative core. |
| KurrentDB `eventstore` 4.0.0 | Rejected for initial authority | Adds a dedicated immutable event database and operational/protocol surface while inheriting event-evolution and erasure pressure. |
| `foundationdb` 0.11.0 | Rejected absent distributed requirement | Wraps the FoundationDB C API, requires first-party schema/layer design, includes an unsafe boot boundary, warns of pre-1.0 API flux, and solves an unproven scale/topology problem. |

No crate is accepted merely because it implements a named pattern. The [dated Rust ecosystem snapshot](../references/persistence-rust-ecosystem-snapshot-2026-08-27.md) records sources and exact observed versions.

## Why not full event sourcing

RataHQ needs a causal lifecycle history and rebuildable derived views; that does not imply rebuilding authoritative current truth from an immortal event payload stream. Full event sourcing makes every event schema and privacy mistake a permanent compatibility concern, puts upcasting/copy-transform and projection reconstruction on every recovery path, and conflicts with content erasure unless payload indirection and tombstoning are added anyway.

The selected dual representation is deliberate: normalized current state makes present authority and constraints inspectable; append-addressable lifecycle rows preserve causal transitions; protected payload separation permits governed deletion; the deterministic four-phase rebuild reconstructs only derived meaning. The lifecycle journal may be replayed for diagnosis where retained inputs permit it, but it is not allowed to resurrect erased content or supersede current owner state.

## Why not distributed or multi-writer storage

“Global trust ledger” means shared system scope, not simultaneous globally distributed commits. No measured region count, write latency, availability target, sovereignty topology, corpus, or scale currently requires CockroachDB, FoundationDB, sharding, consensus between application services, or active-active writes. Those choices add transaction retries, failure modes, operational expertise, data-placement semantics, and migration gravity before they solve a demonstrated constraint.

PostgreSQL's single authoritative commit boundary is the easiest safe commitment. A distributed candidate returns only when an approved packet supplies a hard region/availability/scale requirement, equivalent semantics, Rust ecosystem closure, tenant/residency proof, failure/partition history, restore and erasure behavior, benchmark, migration, rollback, and provider-exit evidence.

## Executable acceptance gates

Before implementation acceptance, one disposable persistence spike must satisfy all gates against the same frozen model:

| Gate | Required evidence | Failure disposition |
| --- | --- | --- |
| Transaction atomicity | Current row, revision, lifecycle record, operation result, invalidation and outbox all commit or none do across injected failure at every statement/commit boundary | Reject schema/driver/profile; no partial repair from derived state |
| Isolation and retry | Concurrent uniqueness, expected-revision, predicate, genesis, binding, grant, claim and erasure fixtures serialize or return exact conflict/retry/unknown states; retry closure has no non-database effect | Keep transaction unavailable; weaken isolation only with per-class proof and tests |
| Unknown commit | Socket/process cancellation before/during/after commit resolves through one stable Operation aggregate without duplicate mutation, rival result or false rollback | Reject driver wrapper and transaction runner |
| Tenant/application isolation | Composite constraints, roles and forced RLS reject cross-scope select/write/join/export/backup/support paths with non-enumerating results | Reject schema and access path |
| Lifecycle and erasure | Temporal meanings survive transitions; content erasure/restriction leaves only authorized tombstone and cannot be reconstructed through journal, outbox, dead letter, replica, backup or derived rebuild | Reject storage shape/retention mechanism |
| Outbox/inbox recovery | Crash, lease expiry, duplicate, reorder, gap, poison item and worker race preserve at-least-once internal processing, contiguous checkpoints and owned terminal state | Keep downstream publication unavailable |
| Rebuild equivalence | Two full reads from one pinned consistent authorized cut produce identical canonical derived output; incremental generation agrees or is quarantined | Disable incremental publication or reject source-cut mechanism |
| Restore/non-resurrection | Timed clean PITR restore plus later protected lifecycle evidence reconstitutes owners first, preserves tombstones and operation coordinates, and publishes only a new validated generation | Keep restored scope isolated/unavailable |
| Migration and exit | Expand/contract migration, old/new binary compatibility, rollback/forward-fix, logical export, PostgreSQL major upgrade and store-replacement rehearsal preserve all identities and history dispositions | Reject release/migration; no dual authority |
| Operability and supply chain | Patched version, extensions, roles, TLS, pooling, vacuum/WAL/replication/slot limits, advisories, dependencies, SBOM, backup, performance and owner/on-call drills meet the frozen envelope | Defer acceptance until the exact gap is closed |

## Avoid list

- No event table whose JSON payload is the only source of authoritative truth.
- No generic repository/ORM abstraction that hides isolation level, expected revision, tenant predicate, SQLSTATE, row count, commit ambiguity, or constraint name.
- No network call, message publish, clock read, randomness, or telemetry export inside a retryable transaction closure.
- No `LISTEN`/`NOTIFY`, CDC, replica, cache, queue, WAL or audit row treated as a durable authoritative event by possession.
- No blind retry after a commit-path I/O error and no new idempotency key for the same intended command.
- No table owner, superuser or `BYPASSRLS` application connection; no reliance on RLS as the sole authorization or noninterference control.
- No global sequence/timestamp pretending to create semantic cross-aggregate order.
- No immortal protected event payload justified by provenance, audit, replay, debugging, machine learning, or future utility.
- No automatic outbox/dead-letter garbage collection outside governed retention and erasure dispositions.
- No read replica serving consequential current state until its exact lag/freshness/invalidation contract is selected and proven.
- No PostgreSQL extension, event-sourcing framework, distributed database or managed feature before dependency, upgrade, backup, erasure, exit, and failure evidence.

## Reassessment and expiry

Reopen this decision if the spike fails a hard gate; PostgreSQL cannot meet a measured workload or residency envelope; one-writer availability is insufficient under an approved impact analysis; a required global transaction cannot be decomposed without breaking semantics; SQLx cannot preserve cancellation/commit ambiguity or required PostgreSQL features; erasure/non-resurrection cannot be proven; operational ownership cannot be sustained; or the authoritative-state contract materially changes.

Patch releases do not reopen the model but are mandatory risk events: PostgreSQL 18.6 itself fixed security issues and an SSI conflict-detection bug. Major-version upgrades, new extensions, driver major versions, failover topology, read replicas, logical decoding, external brokers, distributed writes, or a change to full event sourcing require renewed evidence. Sunk cost is never renewal evidence.
