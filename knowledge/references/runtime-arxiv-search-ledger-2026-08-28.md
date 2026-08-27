# Runtime and service execution arXiv search ledger — 2026-08-28

This source record preserves complete candidate accounting for [runtime and service execution research](../prior-art/runtime-and-service-execution-research.md). It is historical process evidence, not proof that coverage or dispositions remain current.

## Client and exact query policy

- Client: `/Users/laptopdp/.codex/skills/neuroarxiv/scripts/search_arxiv.py` against the official arXiv export API, category-sequential, relevance ordered, three-second courtesy delay, deduplicated by unversioned arXiv ID while retaining returned latest-version metadata.
- Run date: 2026-08-28, Asia/Jakarta.
- Screen 1: `--category cs.DC --category cs.PL --category cs.OS --category cs.SE --term "structured concurrency" --term "task cancellation" --term "asynchronous runtime" --term "cooperative scheduling" --term "async await cancellation" --max-results 6 --since-years 12 --no-widen`. Category counts 5/5/0/5; **14 unique** after one cross-category duplicate.
- Screen 2: `--category cs.DC --category cs.OS --category cs.PF --category cs.NI --term "tail latency overload control" --term "load shedding" --term "backpressure" --term "deadline propagation" --term "request admission control" --term "graceful shutdown" --max-results 8 --since-years 12 --no-widen`. Category counts 8/1/6/5; **20 unique** after cross-category deduplication.
- Screen 3: `--category cs.PL --category cs.SE --category cs.DC --term "async Rust" --term "cancellation safety" --term "structured concurrency" --term "deterministic concurrency testing" --term "systematic concurrency testing" --term "task supervision" --max-results 8 --since-years 0 --no-widen`. Category counts 3/5/3; **10 unique**, five already present and five new.
- No screen widened. Across all screens there are **39 unique** records. Search results can change after the run; a later run must preserve its own accounting.

## Complete candidate ledger

| # | arXiv ID | Title | Discovery | Disposition |
| ---: | --- | --- | --- | --- |
| 1 | `2606.30553` | COSM: A Cooperative Scheduling Framework for Concurrent PIM and CPU Execution on Mobile Devices | Screen 1 | Excluded: hardware/mobile PIM scheduler |
| 2 | `2607.02529` | RepliCore: Reproducible Parallel Simulation under Asynchronous Browser Runtimes | Screen 1 | **Finalist**, abstract-only isolated read; stable visibility boundary |
| 3 | `2009.03066` | Asynchronous Runtime with Distributed Manager for Task-based Programming Models | Screen 1 | Excluded: OpenMP many-core runtime structure optimization |
| 4 | `2505.00136` | GPRat: Gaussian Process Regression with Asynchronous Tasks | Screen 1 | Excluded: Python/C++ HPX numerical library performance |
| 5 | `1511.08540` | A Cooperative Scheduling Scheme of Local Cloud and Internet Cloud for Delay-Aware Mobile Cloud Computing | Screen 1 | Excluded: mobile-cloud offload scheduling |
| 6 | `2312.16977` | Provably Fair Cooperative Scheduling | Screen 1 | **Finalist**, abstract-only isolated read; quiescent fairness for cooperative runtimes |
| 7 | `2510.11751` | Verifying Correctness of Shared Channels in a Cooperatively Scheduled Process-Oriented Language | Screen 1 | **Finalist**, abstract-only isolated read; resource-aware channel correctness |
| 8 | `2601.13341` | Reduction for Structured Concurrent Programs | Screen 1 | Supporting: commutativity-based verification including two-phase commit case study |
| 9 | `1608.02896` | A Formal, Resource Consumption-Preserving Translation of Actors to Haskell | Screen 1 | Supporting/trap: actor translation proof does not justify actor architecture |
| 10 | `1511.04926` | A framework for deadlock detection in core ABS | Screen 1 | Supporting: abstract behavioral contracts retain resource dependencies |
| 11 | `2608.02974` | ConFL: Explainable Concurrent Fault Localization via Hierarchy-Guided LLM Reasoning | Screen 1 | Excluded: LLM fault localization rather than execution design |
| 12 | `2607.13705` | AgentCompass: A Unified Evaluation Infrastructure for Agent Capabilities | Screen 1 | Excluded: LLM-agent evaluation runtime |
| 13 | `2607.00623` | SchedCheck: Schedule-Robustness Analysis for Event-Driven Block Programs | Screen 1 | Supporting: real schedule sensitivity and dependence exploration; different language/domain |
| 14 | `2307.15930` | Tailoring Stateless Model Checking for Event-Driven Multi-Threaded Programs | Screens 1 and 3 | **Finalist**, abstract-only isolated read; Event-DPOR schedule exploration |
| 15 | `2002.05896` | eSPICE: Probabilistic Load Shedding from Input Event Streams in Complex Event Processing | Screen 2 | Supporting/trap: bounded latency via selective dropping is unsafe for authoritative obligations |
| 16 | `2309.17183` | Grand Perspective: Load Shedding in Distributed CEP Applications | Screen 2 | Excluded: distributed CEP quality optimization |
| 17 | `2412.15385` | Joint Task Offloading and Routing in Wireless Multi-hop Networks Using Biased Backpressure Algorithm | Screen 2 | Excluded: wireless routing/offload problem |
| 18 | `2512.09902` | Link-Sharing Backpressure Routing In Wireless Multi-Hop Networks | Screen 2 | Excluded: wireless routing/scheduling |
| 19 | `1705.07254` | BRPL: Backpressure RPL for High-throughput and Mobile IoTs | Screen 2 | Excluded: IoT routing protocol |
| 20 | `2002.04436` | pSPICE: Partial Match Shedding for Complex Event Processing | Screen 2 | Excluded: CEP partial-state shedding; cannot discard RataHQ obligations |
| 21 | `2006.08211` | hSPICE: State-Aware Event Shedding in Complex Event Processing | Screen 2 | Excluded: CEP quality-aware event shedding |
| 22 | `2309.16405` | gSPICE: Model-Based Event Shedding in Complex Event Processing | Screen 2 | Excluded: learned CEP event shedding |
| 23 | `2604.19958` | Equinox: Decentralized Scheduling for Hardware-Aware Orbital Intelligence | Screen 2 | Supporting/trap: value-ordered shedding under constrained resources; satellite domain differs |
| 24 | `1409.5327` | Store-Forward and its implications for Proportional Scheduling | Screen 2 | Excluded: network equilibrium and proportional scheduling |
| 25 | `1911.02430` | Graph-based Approach for Buffer-aware Timing Analysis of Heterogeneous Wormhole NoCs under Bursty Traffic | Screen 2 | Excluded: network-on-chip timing analysis |
| 26 | `1606.02942` | Analysis of buffering effects on hard real-time priority-preemptive wormhole networks | Screen 2 | Supporting/trap: buffering/backpressure can amplify indirect interference |
| 27 | `2101.00267` | Sage: Using Unsupervised Learning for Scalable Performance Debugging in Microservices | Screen 2 | Supporting/trap: service dependencies cause cascading backpressure and diagnostic burden |
| 28 | `2312.15123` | Admission Control with Response Time Objectives for Low-latency Online Data Systems | Screen 2 | **Finalist**, abstract-only isolated read; early per-class admission and starvation tradeoff |
| 29 | `2512.16056` | MultiPath Memory Access: Breaking Host-GPU Bandwidth Bottlenecks in LLM Services | Screen 2 | Excluded: GPU transfer routing |
| 30 | `1701.04519` | A New Backpressure Algorithm for Joint Rate Control and Routing with Vanishing Utility Optimality Gaps and Finite Queue Lengths | Screen 2 | Supporting: explicit utility-delay/queue-bound tradeoff; network domain |
| 31 | `1502.03276` | Enhancing the Delay Performance of Dynamic Backpressure Algorithms | Screen 2 | Supporting: throughput-optimal scheduling may still have poor delay |
| 32 | `1503.06857` | Loop-Free Backpressure Routing Using Link-Reversal Algorithms | Screen 2 | Excluded: wireless/network routing |
| 33 | `2408.12702` | Ant Backpressure Routing for Wireless Multi-hop Networks with Mixed Traffic Patterns | Screen 2 | Excluded: wireless routing |
| 34 | `1912.05658` | Cross-layer Design and SDR Implementation of DSA, Backpressure Routing and Network Coding | Screen 2 | Excluded: software-defined-radio networking |
| 35 | `2602.01563` | AdNanny: One Reasoning LLM for All Offline Ads Recommendation Tasks | Screen 3 | Excluded: offline advertising model consolidation |
| 36 | `2408.08343` | API-guided Dataset Synthesis to Finetune Large Code Models | Screen 3 | Excluded: code-model dataset synthesis |
| 37 | `2509.07157` | Crossword: Adaptive Consensus for Dynamic Data-Heavy Workloads | Screen 3 | Supporting: evaluated async-Rust distributed system; consensus mechanism out of scope |
| 38 | `2509.07158` | Bodega: Serving Linearizable Reads Locally from Anywhere at Anytime via Roster Leases | Screen 3 | Supporting: evaluated async-Rust store; lease/consensus mechanism out of scope |
| 39 | `1510.05218` | Optimization of an electromagnetics code with multicore wavefront diamond blocking and multi-dimensional intra-tile parallelization | Screen 3 | Excluded: HPC stencil optimization |

Coverage: **39/39 unique arXiv IDs accounted for**; 5 finalists, 12 supporting/trap records, and 22 excluded records. All five finalists were abstract-only isolated reads; no full-text claim is made.
