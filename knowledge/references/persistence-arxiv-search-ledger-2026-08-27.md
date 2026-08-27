# Persistence and transaction arXiv search ledger — 2026-08-27

This source record preserves complete candidate accounting for [authoritative persistence research](../prior-art/persistence-and-transaction-research.md). It is historical research-process evidence, not proof that arXiv coverage or a disposition remains current.

## Client and exact query policy

- Client: `/Users/laptopdp/.codex/skills/neuroarxiv/scripts/search_arxiv.py` against the official arXiv export API, category-sequential, relevance ordered, three-second courtesy delay, deduplicated by unversioned arXiv ID while retaining returned latest-version metadata.
- Run date: 2026-08-27, Asia/Jakarta.
- Screen 1 arguments: `--category cs.DB --category cs.DC --category cs.SE --category cs.CR --term "serializable snapshot isolation" --term "transactional outbox" --term "event sourcing" --term "append-only log" --term "invariant confluence" --term "bitemporal database" --max-results 8 --since-years 0 --no-widen`. Category counts 8/8/8/8; deduplicated result **29**.
- Screen 2 arguments: `--category cs.DB --category cs.DC --category cs.CR --term "transaction time valid time database" --term "temporal database audit" --term "database erasure immutable log" --term "cryptographic erasure database" --term "change data capture transactional" --term "event sourcing schema evolution" --max-results 8 --since-years 0 --no-widen`. Category counts 0/0/0; result **0**.
- Screen 3 arguments: `--category cs.DB --category cs.DC --category cs.CR --term "right to be forgotten" --term "crypto shredding" --term "temporal databases" --term "bitemporal" --term "change data capture" --term "outbox pattern" --max-results 8 --since-years 12 --no-widen`. Category counts 7/8/8; deduplicated result **21**.
- Screen 4 arguments: `--category cs.DB --category cs.DC --term "distributed SQL serializable transactions" --term "strict serializability" --term "globally distributed database" --term "deterministic database transactions" --term "transactional key value store" --term "multi region database" --max-results 8 --since-years 12 --no-widen`. Category counts 8/8; four cross-category duplicates; deduplicated result **12**.
- No screen widened. Search-result content can change after the run date; a later run must record its own ledger.

## Complete candidate ledger

| # | arXiv ID | Title | Discovery | Disposition |
| ---: | --- | --- | --- | --- |
| 1 | `1208.4179` | Serializable Snapshot Isolation in PostgreSQL | Screen 1 | **Finalist**, abstract-only isolated read; relational serializable boundary |
| 2 | `2201.07993` | Serializable HTAP with Abort-/Wait-free Snapshot Read | Screen 1 | Supporting: read-only snapshot mechanisms; workload differs |
| 3 | `2403.17665` | When View- and Conflict-Robustness Coincide for Multiversion Concurrency Control | Screen 1 | Supporting: isolation/robustness distinction; no RataHQ evaluation |
| 4 | `1402.2237` | Coordination Avoidance in Database Systems (Extended Version) | Screen 1 | **Finalist**, abstract-only isolated read; invariant-confluence gate |
| 5 | `2509.08014` | Polyglot Persistence in Microservices: Managing Data Diversity in Distributed Systems | Screen 1 | Excluded: broad secondary comparison and premature microservice/polyglot scope |
| 6 | `2602.23571` | OceanBase Bacchus: a High-Performance and Scalable Cloud-Native Shared Storage Architecture for Multi-Cloud | Screen 1 | Excluded: specialized disaggregated multi-cloud database internals |
| 7 | `2608.00501` | Machine-Checked Dual-Write Recovery from a Committed Log | Screen 1 | **Finalist**, abstract-only isolated read; relay/checkpoint information bound |
| 8 | `1901.00228` | Verity: Blockchains to Detect Insider Attacks in DBMS | Screen 1 | Supporting/trap: append-only database logs alone do not defeat privileged tampering |
| 9 | `2307.08381` | 2P-BFT-Log: 2-Phase Single-Author Append-Only Log for Adversarial Environments | Screen 1 | Supporting/trap: fork detection for replicated author logs, not central transaction authority |
| 10 | `1903.01919` | Blockchain Meets Database: Design and Implementation of a Blockchain Relational Database | Screen 1 | Excluded: blockchain trust/topology solves a different authority problem |
| 11 | `2606.17182` | Verified Detection and Prevention of Concurrency Anomalies in Multi-Agent Large Language Model Systems | Screen 1 | Excluded: LLM-agent concurrency domain and unneeded mechanism |
| 12 | `2605.17401` | Send: Objects, History, and Transactions in a Single-Verb Kernel | Screen 1 | Supporting: unified history/transaction language; novel mechanism not required |
| 13 | `2210.08127` | Reflections on trusting distributed trust | Screen 1 | Supporting/trap: distributed trust claims require explicit threat/authority analysis |
| 14 | `2512.16146` | Analysis of Design Patterns and Benchmark Practices in Apache Kafka Event-Streaming Systems | Screen 1 | Supporting: event-stream benchmark/design caveats; broker decision remains later |
| 15 | `2201.00063` | Croesus: Multi-Stage Processing and Transactions for Video-Analytics in Edge-Cloud Systems | Screen 1 | Excluded: specialized video/edge transactional workflow |
| 16 | `2101.08626` | Commutative Event Sourcing vs. Triple Graph Grammars | Screen 1 | Supporting: merge/event model research; not evidence that RataHQ operations commute |
| 17 | `2104.01146` | An Empirical Characterization of Event Sourced Systems and Their Schema Evolution -- Lessons from Industry | Screen 1 | **Finalist**, abstract-only isolated read; evolution, rebuild and privacy burden |
| 18 | `2606.23752` | ESAA-Conversational: An Event-Sourced Memory Layer for Continuity, Handoff, and Curation Across Heterogeneous LLM Coding Agents | Screen 1 | Excluded: LLM-agent memory application, not authoritative ledger storage |
| 19 | `2012.05231` | The Fulib Solution to the TTC 2020 Migration Case | Screen 1 | Supporting: bidirectional migration transformation; narrow tooling case |
| 20 | `2607.06471` | Domain-Driven Design in Practice: A Large-Scale Empirical Characterisation of the Open-Source Ecosystem | Screen 1 | Supporting: event sourcing recurs in DDD systems but adoption is not fit evidence |
| 21 | `2511.03690` | The OpenHands Software Agent SDK: A Composable and Extensible Foundation for Production Agents | Screen 1 | Excluded: software-agent SDK and unrelated event-sourcing observation |
| 22 | `1204.2203` | A model-driven approach for processing complex events | Screen 1 | Excluded: complex-event language/configuration, not source transaction model |
| 23 | `2308.13836` | SoK: Authenticated Prefix Relations -- A Unified Perspective On Relative Time-Stamping and Append-Only Logs | Screen 1 | Supporting/trap: authenticated append-only prefixes support integrity, not authority/erasure |
| 24 | `2603.06365` | ESAA-Security: An Event-Sourced, Verifiable Architecture for Agent-Assisted Security Audits of AI-Generated Code | Screen 1 | Excluded: agent-assisted audit workflow; not database comparison |
| 25 | `2201.07920` | Shades of Finality and Layer 2 Scaling | Screen 1 | Excluded: blockchain finality/recovery model |
| 26 | `2512.07038` | Ideal Attribution and Faithful Watermarks for Language Models | Screen 1 | Excluded: language-model attribution ledger |
| 27 | `1807.11378` | Parsec: A State Channel for the Internet of Value | Screen 1 | Excluded: blockchain payment/state-channel proposal |
| 28 | `2503.14611` | Transparent Attested DNS for Confidential Computing Services | Screen 1 | Supporting: public append-only transparency use; different threat and disclosure model |
| 29 | `2109.14303` | Towards event aggregation for reducing the volume of logged events during IKC stages of APT attacks | Screen 1 | Excluded: security-sensor event aggregation |
| 30 | `2606.06240` | TOKI: A Bitemporal Operator Algebra for Contradiction Resolution in LLM-Agent Persistent Memory | Screen 3 | Supporting: explicit isolation plus bitemporal provenance; LLM-memory domain differs |
| 31 | `1910.13784` | Forgotten @ Scale: A Practical Solution for Implementing the Right To Be Forgotten in Large-Scale Systems | Screen 3 | **Finalist**, abstract-only isolated read; deletion inventory/workflow/evidence |
| 32 | `2111.13499` | Bitemporal Property Graphs to Organize Evolving Systems | Screen 3 | Supporting: bitemporal graph representation; graph store remains derived/later |
| 33 | `2605.27171` | Faults and Pitfalls in Implementing the Right to be Forgotten | Screen 3 | Supporting: recent RTBF anti-pattern and two-phase proposal; not required for recommendation |
| 34 | `2603.23375` | Natural Language Interfaces for Spatial and Temporal Databases: A Comprehensive Overview of Methods, Taxonomy, and Future Directions | Screen 3 | Excluded: natural-language database interfaces |
| 35 | `2601.15758` | NL4ST: A Natural Language Query Tool for Spatio-Temporal Databases | Screen 3 | Excluded: natural-language query tooling |
| 36 | `2607.26520` | A Graph-Native Bitemporal Memory Store for Conversational AI Agents | Screen 3 | Supporting/trap: immutable bitemporal versions aid time travel but preserve privacy burden |
| 37 | `2510.00833` | Towards Verifiable Federated Unlearning: Framework, Challenges, and The Road Ahead | Screen 3 | Excluded: federated machine-learning unlearning |
| 38 | `2405.15474` | Unlearning during Learning: An Efficient Federated Machine Unlearning Method | Screen 3 | Excluded: federated learning algorithm |
| 39 | `2408.07587` | FedQUIT: On-Device Federated Unlearning via a Quasi-Competent Virtual Teacher | Screen 3 | Excluded: federated learning algorithm |
| 40 | `2302.12448` | Subspace based Federated Unlearning | Screen 3 | Excluded: federated learning algorithm |
| 41 | `2601.09978` | Federated Unlearning in Edge Networks: A Survey of Fundamentals, Challenges, Practical Applications and Future Directions | Screen 3 | Excluded: federated learning survey |
| 42 | `2401.11018` | Communication Efficient and Provable Federated Unlearning | Screen 3 | Excluded: federated learning algorithm |
| 43 | `2104.03834` | Bayesian Variational Federated Learning and Unlearning in Decentralized Networks | Screen 3 | Excluded: federated Bayesian learning |
| 44 | `2002.10635` | Formalizing Data Deletion in the Context of the Right to be Forgotten | Screen 3 | **Finalist**, abstract-only isolated read; deletion as technical property |
| 45 | `2210.07876` | Control, Confidentiality, and the Right to be Forgotten | Screen 3 | Supporting: deletion-as-control and history-independence framing |
| 46 | `2203.07320` | The Right to be Forgotten in Federated Learning: An Efficient Realization with Rapid Retraining | Screen 3 | Excluded: federated model retraining |
| 47 | `2512.23171` | Certifying the Right to Be Forgotten: Primal-Dual Optimization for Sample and Label Unlearning in Vertical Federated Learning | Screen 3 | Excluded: vertical federated learning algorithm |
| 48 | `2005.02205` | When Machine Unlearning Jeopardizes Privacy | Screen 3 | Supporting/trap: deletion/unlearning changes can create new privacy leakage |
| 49 | `1506.06033` | Oblivion: Mitigating Privacy Leaks by Controlling the Discoverability of Online Information | Screen 3 | Excluded: search-engine de-indexing mechanism rather than authoritative deletion |
| 50 | `2408.06063` | TruVRF: Towards Triple-Granularity Verification on Machine Unlearning | Screen 3 | Excluded: machine-unlearning verification |
| 51 | `1711.09543` | DTranx: A SEDA-based Distributed and Transactional Key Value Store with Persistent Memory Log | Screen 4 | Supporting: distributed KV/commit design; obsolete hardware/workload and no product need |
| 52 | `2606.27979` | DiStash: A Disaggregated Multi-Stash Transactional Key-Value Store | Screen 4 | Excluded: specialized disaggregated multi-medium layer |
| 53 | `2604.20587` | Making TransactionIsolation Checking Practical | Screen 4 | Supporting: black-box isolation verification and production-bug evidence |
| 54 | `2503.06284` | VerIso: Verifiable Isolation Guarantees for Database Transactions | Screen 4 | Supporting/trap: production databases still have isolation-design bugs |
| 55 | `2504.14435` | Deuteronomy 2.0: Record Caching and Latch Freedom | Screen 4 | Excluded: database-engine cache/latch internals |
| 56 | `1509.08443` | Weaver: A High-Performance, Transactional Graph Database Based on Refinable Timestamps | Screen 4 | Supporting: strict-serializable graph store exists; derived graph decision remains later |
| 57 | `1901.03772` | SSS: Scalable Key-Value Store with External Consistent and Abort-free Read-only Transactions | Screen 4 | Supporting: external-consistency design; research system not required |
| 58 | `2504.02344` | Boosting End-to-End Database Isolation Checking via Mini-Transactions (Extended Version) | Screen 4 | Supporting: compact black-box strong-isolation tests may inform spike evidence |
| 59 | `2305.14270` | NCC: Natural Concurrency Control for Strictly Serializable Datastores by Avoiding the Timestamp-Inversion Pitfall | Screen 4 | Supporting/trap: timestamp-ordering pitfalls in strict serializability |
| 60 | `2006.14346` | Fast General Distributed Transactions with Opacity using Global Time | Screen 4 | Supporting: datacenter distributed transactions with clock assumptions; scale unneeded |
| 61 | `1612.03457` | Consus: Taming the Paxi | Screen 4 | Supporting/trap: geo-transaction protocol paper lacked mature evaluation at publication |
| 62 | `1903.09106` | Distributed Transactional Systems Cannot Be Fast | Screen 4 | Supporting/trap: impossibility boundary against simultaneous fully transactional and fast reads |

Coverage: **62/62 unique arXiv IDs accounted for**; 6 finalists, 28 supporting/trap records, and 28 excluded records. All six finalists were abstract-only isolated reads; no full-text claim is made.
