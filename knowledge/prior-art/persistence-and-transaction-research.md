---
type: Research Synthesis
title: Authoritative persistence and transaction research
description: Greenfield prior-art and ecosystem research selects PostgreSQL relational current state with lifecycle history and an atomic outbox over full event sourcing or premature distributed storage.
tags:
  - prior-art
  - persistence
  - transactions
  - postgresql
  - event-sourcing
status: draft
normative_stability: historical
mechanism_maturity: not_applicable
evidence_level: prior_art_supported
---

# Authoritative persistence and transaction research

## Mode and decision boundary

This NeuroArxiv run used **Greenfield mode** on 2026-08-27. RataHQ has a frozen logical/reference architecture and a selected Rust planning language, but no application implementation, schema, database, deployed workflow, workload measurement, region topology, or migration constraint. The decision is therefore: choose the smallest authoritative persistence and transaction architecture that can later prove the existing contracts.

The recommendation is **PostgreSQL relational current state plus append-addressable lifecycle history, atomic operation receipts/idempotency and a transactional outbox**. Full event sourcing, a dedicated event database, a distributed transactional key-value database, and active-active/multi-writer SQL are not selected. PostgreSQL 18.6 and SQLx 0.9.0 are dated evaluation candidates, not production evidence.

The companion [PostgreSQL persistence decision](../architecture/authoritative-persistence-and-transaction-decision.md) translates the evidence into an exact conceptual profile and executable gates.

## Decision packet

### Mechanism-level problem

RataHQ must atomically preserve one authoritative owner's accepted transition, aggregate revision, idempotency result, causal/invalidation obligations and downstream handoff while keeping unknown commits honest. It also needs a causal history that supports explanation, dispute and rebuild without making protected personal payloads physically immortal or allowing replay/restore to resurrect erased state.

### Fixed success criteria

- One current authoritative writer per governed state class; no graph, cache, queue, journal, backup or audit copy becomes another authority.
- Aggregate revision/compare-and-set and declared uniqueness constraints; no last-write-wins for governed state.
- Atomic current mutation, lifecycle transition, operation receipt and outbox handoff.
- Same-key/same-command retry returns the original result; same key/different command conflicts.
- Serialization abort and unknown commit remain different typed outcomes.
- Canonical tenant/application scope survives every key, relation, query, outbox/inbox item, backup and restore path.
- Occurred, effective, observed, accepted and recorded times remain separate.
- Protected payload can be erased or restricted while an authorized minimal non-reusable tombstone preserves non-resurrection and causal meaning.
- Derived graph/search/projection state is disposable and reproducible from an authorized source cut; it never repairs source truth.
- Internal causal work is at-least-once/idempotent with explicit gaps; no external exactly-once claim.
- Clean restore reconciles later revocation/erasure/exit and rebuilds derivatives before reopening.

### Constraints, assumptions and non-goals

Correctness, security, privacy, operability and reversibility outrank implementation speed and cost. A Linux deployment and small expert team remain planning assumptions. Data volume, event rate, tenant/application count, connection concurrency, latency/SLO, RPO/RTO, region count, residency, retention, graph size and growth are unknown. No globally distributed write requirement exists merely because RataHQ's trust system has global scope.

This run does not choose cloud, region topology, standby/failover product, backup service, connection proxy, object store, broker, graph/search engine, cryptography, Rust async runtime, or production crate versions. It does not authorize implementation.

## Search and isolation record

The bundled deterministic arXiv client queried categories sequentially and did not widen any screen:

1. `cs.DB`, `cs.DC`, `cs.SE`, `cs.CR`; no age cutoff; phrases `serializable snapshot isolation`, `transactional outbox`, `event sourcing`, `append-only log`, `invariant confluence`, `bitemporal database`; eight results per category. Result: **29 unique**.
2. `cs.DB`, `cs.DC`, `cs.CR`; no age cutoff; phrases `transaction time valid time database`, `temporal database audit`, `database erasure immutable log`, `cryptographic erasure database`, `change data capture transactional`, `event sourcing schema evolution`; eight results per category. Result: **0**.
3. `cs.DB`, `cs.DC`, `cs.CR`; twelve-year window; phrases `right to be forgotten`, `crypto shredding`, `temporal databases`, `bitemporal`, `change data capture`, `outbox pattern`; eight results per category. Result: **21 unique**.
4. `cs.DB`, `cs.DC`; twelve-year window; phrases `distributed SQL serializable transactions`, `strict serializability`, `globally distributed database`, `deterministic database transactions`, `transactional key value store`, `multi region database`; eight results per category. Result: **12 unique** after four cross-category duplicates.

The four screens produced **62 unique verified arXiv records**. The [complete persistence search ledger](../references/persistence-arxiv-search-ledger-2026-08-27.md) preserves every identifier, title, discovery screen and disposition. Six finalists were read abstract-only in isolated reader turns with the same packet. No conclusion depends on a full-text-only algorithm or measurement.

| Finalist | Read | Role | Score |
| --- | --- | --- | ---: |
| [Serializable Snapshot Isolation in PostgreSQL, arXiv:1208.4179v1](https://arxiv.org/abs/1208.4179v1) | Abstract-only, isolated | Strong relational transaction boundary | 8.5/10 |
| [An Empirical Characterization of Event Sourced Systems and Their Schema Evolution, arXiv:2104.01146v1](https://arxiv.org/abs/2104.01146v1) | Abstract-only, isolated | Event-sourcing evolution/privacy/rebuild burden | 9.0/10 |
| [Machine-Checked Dual-Write Recovery from a Committed Log, arXiv:2608.00501v4](https://arxiv.org/abs/2608.00501v4) | Abstract-only, isolated | Outbox/sink acceptance and unknown effect boundary | 9.0/10 |
| [Coordination Avoidance in Database Systems, arXiv:1402.2237v4](https://arxiv.org/abs/1402.2237v4) | Abstract-only, isolated | Invariant-confluence test before weakening coordination | 8.0/10 |
| [Forgotten @ Scale, arXiv:1910.13784v1](https://arxiv.org/abs/1910.13784v1) | Abstract-only, isolated | Distributed deletion inventory and evidence | 7.5/10 |
| [Formalizing Data Deletion in the Context of the Right to be Forgotten, arXiv:2002.10635v1](https://arxiv.org/abs/2002.10635v1) | Abstract-only, isolated | Deletion as a separately testable technical property | 7.0/10 |

Scores express usefulness for this decision packet, not paper quality. The recent dual-write paper is a preprint with formal claims reported only from its abstract; it is supporting evidence, not a production guarantee.

## Evidence map

### Strong local transactions are a useful default

**Source-supported:** The PostgreSQL SSI paper describes a production implementation of Serializable Snapshot Isolation, bounded-memory work and read-only optimization. Its abstract reports performance slightly below snapshot isolation and better than traditional two-phase locking on read-intensive benchmarks.

**RataHQ synthesis:** Put current state, revision, lifecycle transition, operation receipt and outbox in one serializable transaction. Pure retryable command evaluation plus typed SQLSTATE handling lets the database reject unsafe interleavings without hiding domain conflicts. Long rebuild reads can later test the current official `SERIALIZABLE READ ONLY DEFERRABLE` facility.

**Trap:** Serializable isolation does not prove tenant isolation, business invariants, erasure, restore, idempotency semantics or external delivery. It can abort and must be retried; a lost commit response remains unknown. The paper's workload is not RataHQ's workload.

### Event sourcing supplies history but creates permanent compatibility work

**Source-supported:** The qualitative event-sourcing study covers 19 systems and 25 engineers. Its abstract identifies event evolution, steep learning, tooling scarcity, projection rebuild and privacy as recurring challenges, plus five evolution tactics.

**RataHQ synthesis:** Preserve causal lifecycle records, but do not make event payload replay the only source of authoritative current state. Separating normalized current state, lifecycle metadata and protected payload allows present authority to remain inspectable while erasure and restriction remain possible.

**Trap:** “We need provenance and rebuild” is not sufficient evidence for full event sourcing. RataHQ already rebuilds derived views from authoritative owners; requiring every old event schema and payload to reconstruct current authority adds a second, unnecessary obligation.

### A transactional outbox moves but cannot abolish the final dual-write boundary

**Source-supported:** The dual-write paper's abstract reports a machine-checked information bound: when source state is identical but sink acceptance differs, source-only recovery must duplicate or omit in one case. Complete current sink acceptance evidence plus distinguishing source coordinates permits recovery; bounded deduplication/history limits the guarantee's lifetime.

**RataHQ synthesis:** Commit an internal outbox atomically and make consumers idempotent, but require stable source/effect identities and authoritative receiver acknowledgement for external reconciliation. When acceptance evidence is unavailable, retain `delivery-unknown`; never advertise exactly once.

**Trap:** An outbox row, Kafka offset, deterministic worker or retry loop cannot determine what an uncontrolled receiver or human already observed.

### Remove coordination only after invariant proof

**Source-supported:** The invariant-confluence paper gives a necessary and sufficient criterion for safe coordination-free execution over declared application invariants and reports a proof-of-concept distributed database result.

**RataHQ synthesis:** Start authoritative commands at serializable isolation. A transaction class may later use a weaker/coordination-free path only after its specific invariant and operations are proven confluent or a one-statement compare-and-set/constraint supplies equivalent safety under concurrency tests.

**Trap:** Many operations may be confluent in general; RataHQ's singular binding, tenant/application cardinality, root epochs, grants, revisions, erasure and lifecycle transitions are not therefore proven confluent. The reported 200-server benchmark does not create a distributed requirement.

### Deletion is a system property, not one SQL statement

**Source-supported:** `Forgotten @ Scale` says practical deletion requires locating every copy, deleting within bounds and producing evidence across distributed/evolving systems, retention rules and approval workflows. The formal-deletion paper offers a cryptographic definitional framework, scenarios, pitfalls and satisfying techniques while explicitly not claiming to state current law or cover every system aspect.

**RataHQ synthesis:** Minimize the number of authoritative stores, keep a complete dependency/location inventory, separate protected payload from causal metadata, invalidate derived generations immediately, and test restore/rebuild non-resurrection independently from legal compliance.

**Trap:** A database delete, encryption-key destruction, tombstone, deletion receipt or rebuilt model cannot alone prove every controlled copy and influence was removed. Conversely, provenance is not permission to retain content forever.

## Current official-source and ecosystem snapshot

- PostgreSQL's current supported 18 line is **18.6**, released 2026-08-13 with 28 security fixes and more than 110 bug fixes, including an SSI conflict-detection race. This strongly supports a patched-minor policy rather than pinning 18.0. [PostgreSQL 18.6 release](https://www.postgresql.org/about/news/postgresql-186-1711-1615-1519-1424-and-19-beta-3-released-3365/)
- Current PostgreSQL documentation describes serializable transactions and mandatory application retries, `SERIALIZABLE READ ONLY DEFERRABLE`, row-level security and its owner/superuser/referential-integrity caveats, queue-appropriate `SKIP LOCKED`, transient `LISTEN`/`NOTIFY`, temporal constraints, and WAL/PITR. These are capabilities, not RataHQ acceptance evidence.
- SQLx 0.9.0 provides a pure-Rust PostgreSQL driver, optional compile-time checked SQL/offline metadata, transactions, pools, migrations, isolated test databases and notifications. Its 0.9 ownership/release transition and driver behavior still require supply-chain and fault review.
- Diesel 2.3.12 and tokio-postgres 0.7.18 are credible counter-candidates. EventCore/eventcore-postgres 2.0.1, outbox-postgres 0.3.0, FoundationDB's Rust wrapper 0.11.0, and KurrentDB's eventstore client 4.0.0 were inspected as pattern/platform alternatives, not admitted dependencies.
- Proptest 1.11.0, proptest-state-machine 0.8.0, testcontainers 0.28.0 and SQLx's test facilities can accelerate property/model and exact-database integration evidence; they do not prove concurrent or production behavior automatically.

The [dated Rust ecosystem snapshot](../references/persistence-rust-ecosystem-snapshot-2026-08-27.md) records exact URLs, versions, capabilities and caveats.

## Candidate comparison

| Criterion | PostgreSQL current state + lifecycle journal/outbox | Full event sourcing/event database | Distributed transactional SQL/KV |
| --- | --- | --- | --- |
| Current authoritative truth | Direct normalized constraints and owner rows | Reconstructed by folding event history or snapshots | Direct but distributed/schema layer varies |
| Causal history | Explicit lifecycle records beside current state | Native append-only streams | Must be designed above store |
| Atomic mutation/idempotency/outbox | One local transaction | Natural for event append; other current/side state still needs coordination | Possible, with distributed transaction/retry cost |
| Erasure/restriction | Protected payload can be separated from causal tombstone | Immutable streams create payload/evolution tension and often need indirection anyway | Possible but must cover replicas, layers and regions |
| Unknown commit/external effect | Explicit operation receipt plus sink acceptance | Event identity helps but external acceptance remains separate | Transaction retry APIs still expose maybe-committed/indeterminate cases |
| Derived rebuild | Authorized snapshot/current rows plus lifecycle state | Native replay, but every historical event/version becomes load-bearing | Possible; long/global read constraints vary |
| Tenant/app constraints | Composite keys/FKs, roles and RLS defense | Stream naming/ACL conventions plus event payload discipline | Application keyspace/schema discipline; platform tenant feature may be separate |
| Operational surface | One mature relational engine | Adds event database/framework/projection operations | Adds consensus, placement, failover, client and data-model complexity |
| Reversibility | Standard SQL/export and replaceable adapters | Event formats and global positions create data gravity | Platform key/schema or SQL-dialect coupling creates data gravity |
| Evidence fit now | Strongest; solves known mechanisms without assumed scale | Useful history model but known evolution/privacy burden | Solves unmeasured region/scale problem |

PostgreSQL wins because it is the smallest reversible architecture that directly supplies the required atomic boundary while letting RataHQ own lifecycle, erasure and rebuild semantics. This is a synthesis; no paper proves that exact stack superior in general.

## Selected path and first executable step

Select the architecture in the companion decision card. Keep all authoritative owners in one PostgreSQL commit domain initially, use a current-state row plus lifecycle journal/payload separation, atomically record operation results and outbox obligations, and rebuild disposable derived generations from a pinned authorized snapshot. Treat RLS as defense in depth, notifications as hints, and WAL as recovery infrastructure.

Implementation remains unauthorized. The first later executable artifact is a disposable SQLx/PostgreSQL thin slice with only representative synthetic aggregates. It must crash/race every precommit/commit/outbox boundary, resolve unknown commits by operation receipt, erase a protected payload without resurrection through restore/rebuild, and compare two full derived generations from one frozen source cut.

The load-bearing risk is not ordinary query throughput. It is whether one schema and transaction runner can preserve exact owner/tenant/revision/idempotency/erasure semantics under cancellation, failover, migration and restore without hidden ORM/framework behavior or an operationally unbounded serializable retry rate.

## Alternates considered

- **Full event sourcing/EventCore/KurrentDB:** rejected because causal history is attainable without making every historical payload and event schema the sole reconstruction path; practitioner evidence identifies exactly the evolution, rebuild and privacy burdens RataHQ is most sensitive to.
- **CockroachDB/distributed SQL:** credible when multi-region write availability becomes a real requirement, but currently adds distributed retries, placement and compatibility surface without a workload or BIA need.
- **FoundationDB:** strong transactional substrate, but requires RataHQ to build/own the relational/index/schema layer, introduces a C/unsafe client boundary and short-transaction constraints, and solves unmeasured scale.
- **PostgreSQL logical decoding as the primary event source:** rejected initially because replication slots/WAL retention and decoding semantics add operations; an explicit outbox provides governed payload, destination and lifecycle control. Logical decoding may later move outbox rows, not invent domain events.
- **No history/current tables only:** rejected because lifecycle causation, dispute, idempotency, invalidation, explanation and restore reconciliation require durable transition evidence.

## Open thread

The evidence does not answer the eventual workload and continuity envelope. Before implementation acceptance, RataHQ still needs measured aggregate sizes, mutation/read mix, contention hot spots, tenant count, retention/erasure volume, full-rebuild duration, RPO/RTO, region/residency needs, and named PostgreSQL/Rust on-call capability. Those facts may change topology or performance tactics; they do not permit weakening semantic invariants.
