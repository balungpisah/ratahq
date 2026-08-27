# Gates: authoritative persistence and transaction selection

Scope: Select the initial authoritative persistence/transaction model without claiming implementation or production evidence.

- [x] P1: A reproducible Greenfield research packet accounts for all 62 unique arXiv candidates, six isolated abstract reads, current PostgreSQL behavior, and current Rust ecosystem candidates with explicit limits.
  CHECK: python3 scripts/check_persistence_decision.py knowledge --check research
  EXPECT: /PERSISTENCE RESEARCH: complete/
  EVIDENCE: Four fixed no-widen screens produced 29, 0, 21, and 12 unique records after deduplication. The complete ledger accounts for 6 finalists, 28 supporting/trap candidates, and 28 exclusions. Each finalist read is abstract-only and isolated; the recommendation, load-bearing risk, first step, and open workload/operations thread are explicit.

- [x] P2: PostgreSQL is selected as one authoritative commit domain with normalized current state, append-addressable lifecycle history, protected payload separation, operation receipts, causal obligations, and a transactional outbox.
  CHECK: python3 scripts/check_persistence_decision.py knowledge --check decision
  EXPECT: /PERSISTENCE DECISION: PostgreSQL/ and /TRANSACTION MODEL: relational current state plus lifecycle journal and outbox/
  EVIDENCE: The decision binds PostgreSQL 18.6 as the dated evaluation baseline, one logical writable-primary authority, serializable mutation profile, bounded retry, unknown-commit resolution, consistent rebuild cuts, tenant/application constraints, RLS defense in depth, durable outbox scans, receiver acceptance evidence, and quarantined non-resurrecting restore.

- [x] P3: Full event sourcing, premature distributed/multi-writer storage, logical decoding as primary event source, no-history current tables, and blockchain/authenticated-log authority have explicit dispositions.
  CHECK: python3 scripts/check_persistence_decision.py knowledge --check decision
  EXPECT: /PERSISTENCE DECISION: PostgreSQL/
  EVIDENCE: RataHQ keeps causal history without requiring immutable payloads to reconstruct present authority. Distributed storage returns only for measured topology/scale requirements and equivalent semantics; the selected shape remains replaceable under export, migration, restore, and reassessment gates.

- [x] P4: Current Rust persistence and test crates have exact dated versions and admitted, conditional, fallback, reference-only, counter-candidate, or rejected dispositions rather than automatic adoption.
  CHECK: python3 scripts/check_persistence_decision.py knowledge --check crates
  EXPECT: /RUST PERSISTENCE CANDIDATES: dispositioned/
  EVIDENCE: SQLx/sqlx-cli 0.9.0, proptest 1.11.0, proptest-state-machine 0.8.0, testcontainers 0.28.0, Diesel 2.3.12, tokio-postgres 0.7.18, outbox-postgres 0.3.0, EventCore 2.0.1, KurrentDB eventstore 4.0.0, and FoundationDB 0.11.0 retain exact evidence-limited dispositions.

- [x] P5: Persistence selection is integrated without contradicting the earlier language decision, authorizing implementation, selecting physical topology or advancing any readiness row.
  CHECK: bash scripts/test_technology_selection.sh
  EXPECT: /ALL_TECHNOLOGY_SELECTION_GATES_OK/
  EVIDENCE: Ten destructive mutations, both then-current technology leaf gate files, complete OKF/index coverage, the prior reference-architecture aggregate, placeholder scan, and diff hygiene pass. At that stage Rust was the primary language and PostgreSQL the selected initial authority while runtime, web framework, external broker, graph engine, cloud, cryptographic suite, and physical topology remained unselected; later stages select runtime and bounded authentication/crypto profiles without implementation.
