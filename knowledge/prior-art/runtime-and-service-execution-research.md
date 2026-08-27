---
type: Research Synthesis
title: Rust runtime and service execution research
description: Greenfield prior-art and current ecosystem research selects Tokio with an owned supervisor and Axum/Tower HTTP boundary while keeping cancellation, admission, shutdown, and durable effects under RataHQ semantics.
tags:
  - prior-art
  - architecture
  - rust
  - concurrency
  - reliability
status: draft
normative_stability: historical
mechanism_maturity: not_applicable
evidence_level: prior_art_supported
---

# Rust runtime and service execution research

## Mode and decision

This NeuroArxiv run used **Greenfield mode** on 2026-08-28. RataHQ has a reviewed reference architecture, Rust as its primary language, and PostgreSQL as its initial authoritative database, but no application code, runtime, HTTP framework, schema, deployment, or workload measurements.

The mechanism question was: which Rust execution/API/worker model is the smallest one that can preserve bounded task ownership, cooperative cancellation, fair admission, backpressure, graceful and forced shutdown, and receipt-based `UnknownCommit` resolution without allowing framework behavior to redefine domain or transaction semantics?

The recommendation is **Tokio 1.x with a RataHQ-owned supervisor, Axum as a thin HTTP adapter, and Tower/Tower HTTP only as reviewed outer middleware**. Durable PostgreSQL receipts/outbox/checkpoints—not spawned tasks—survive process failure. No actor framework, workflow engine, external broker, microservices, generic in-memory job queue, second async runtime, or specialized executor is selected.

Tokio 1.53.1, Tokio-util 0.7.19, Axum 0.8.9, Tower 0.5.3, and Tower HTTP 0.7.0 are current dated evaluation baselines. They are not accepted dependencies or production pins. The companion [runtime execution decision](../architecture/runtime-http-and-worker-execution-decision.md) translates this direction into exact boundaries and gates.

## Decision packet

### Success criteria

- One Rust runtime ecosystem fits SQLx/PostgreSQL, HTTP, workers, testing, observability, and operational diagnosis.
- Every first-party task is owned, named, bounded, causally linked, observed, and joined or durably abandoned.
- HTTP disconnect, deadline, cancellation, task abort, panic, runtime shutdown, or process death never falsely establishes database rollback.
- Admission protects critical rights/security work, per-tenant fairness, memory, database connections, and downstream capacity under overload.
- Required post-commit work is durable before acknowledgement and recovers after forced termination.
- The pure domain kernel remains independent of runtime, framework, protocol, database, and telemetry types.
- Runtime and framework can be replaced through deep ports without moving authority.

### Constraints and assumptions

- Initial topology is a modular monolith with one primary language and one logical PostgreSQL writer authority.
- Multiple edge applications and tenants share the platform; tenant context must not leak across pooled tasks or connections.
- Trust, identity, dispute, erasure, exit, rights, invalidation, and notice paths can be consequential and require reserved capacity.
- Workload, request mix, contention, latency objectives, deployment platform, replica count, and graph-compute profile remain unknown.
- Cost and effort are not limiting, but unnecessary operational surfaces still increase failure and proof burden.

### Non-goals

- Selecting TLS/ingress, serialization format, API description generator, cloud, orchestrator, process count, graph compute engine, cryptographic suite, identity provider, or observability backend.
- Assuming asynchronous execution makes domain work safe, fair, durable, or correct.
- Optimizing benchmark throughput before exact cancellation, overload, shutdown, and recovery behavior exists.

## Searched

The deterministic client `/Users/laptopdp/.codex/skills/neuroarxiv/scripts/search_arxiv.py` queried the official arXiv export API category-sequentially with `--no-widen`. The [complete runtime arXiv ledger](../references/runtime-arxiv-search-ledger-2026-08-28.md) records every exact query, identifier, title, screen, and disposition.

1. `cs.DC`, `cs.PL`, `cs.OS`, `cs.SE`; twelve-year window; terms `structured concurrency`, `task cancellation`, `asynchronous runtime`, `cooperative scheduling`, `async await cancellation`; six results per category. Result: **14 unique**.
2. `cs.DC`, `cs.OS`, `cs.PF`, `cs.NI`; twelve-year window; terms `tail latency overload control`, `load shedding`, `backpressure`, `deadline propagation`, `request admission control`, `graceful shutdown`; eight results per category. Result: **20 unique**.
3. `cs.PL`, `cs.SE`, `cs.DC`; no age cutoff; terms `async Rust`, `cancellation safety`, `structured concurrency`, `deterministic concurrency testing`, `systematic concurrency testing`, `task supervision`; eight results per category. Result: **10 unique**, five already seen and five new.

The three screens produced **39 unique verified arXiv records**. Five finalists were read **abstract-only in isolated reader turns** with the same frozen packet. No result depends on a full-text algorithm, unstated evaluation detail, or cross-paper prompting.

## Evidence map

| Paper | Read | Role | Score |
| --- | --- | --- | ---: |
| [Provably Fair Cooperative Scheduling, arXiv:2312.16977v1](https://arxiv.org/abs/2312.16977v1) | Abstract-only, isolated | Cooperative scheduler fairness | 8.0/10 |
| [Tailoring Stateless Model Checking for Event-Driven Multi-Threaded Programs, arXiv:2307.15930v1](https://arxiv.org/abs/2307.15930v1) | Abstract-only, isolated | Dependency-aware schedule exploration | 8.5/10 |
| [Admission Control with Response Time Objectives for Low-latency Online Data Systems, arXiv:2312.15123v1](https://arxiv.org/abs/2312.15123v1) | Abstract-only, isolated | Class-aware early admission and fairness tradeoff | 9.0/10 |
| [RepliCore: Reproducible Parallel Simulation under Asynchronous Browser Runtimes, arXiv:2607.02529v2](https://arxiv.org/abs/2607.02529v2) | Abstract-only, isolated | Stable visibility boundary | 7.5/10 |
| [Verifying Correctness of Shared Channels in a Cooperatively Scheduled Process-Oriented Language, arXiv:2510.11751v1](https://arxiv.org/abs/2510.11751v1) | Abstract-only, isolated | Resource-aware concurrency correctness | 7.5/10 |

Scores measure decision usefulness, practicality, evidence strength, constraint fit, and reversibility—not general paper quality.

### Cooperative scheduling requires an explicit fairness model

**Source-supported:** The fairness paper defines quiescent fairness for cooperative scheduling and reports a detailed formal proof for its scheduler. It specifically names async Rust as an instance of the cooperative paradigm and argues ordinary fairness needs adaptation when atomic execution sequences and preemption coexist.

**Borrow:** Define fairness at explicit yield/quiescent and admission boundaries, then test starvation under always-ready work rather than assuming the runtime scheduler is fair enough.

**Trap:** The paper provides semantics and proof, not a Tokio configuration, task supervisor, database protocol, backpressure design, benchmark, or production deployment. It cannot choose Tokio or numeric fairness limits.

### Event-driven concurrency needs schedule-aware testing

**Source-supported:** Event-DPOR adapts dynamic partial-order reduction to event-driven multithreaded programs, reports correctness for all programs and optimality for a large subclass, and acknowledges an NP-hard exact redundancy test handled with incomplete practical checks.

**Borrow:** Model cancellation, admission, commit, receipt, shutdown, lease, and publication as dependent events; prioritize materially distinct interleavings rather than relying only on random stress.

**Trap:** Event-DPOR is a verification method, not a Rust runtime. Practical checks remain incomplete, and the abstract supplies no RataHQ-like workload or production evidence.

### Early admission is safer than growing queues

**Source-supported:** Bouncer estimates percentile response time per incoming query, admits against class-specific objectives, rejects early, and adds starvation-avoidance variants. Its abstract reports simulation and a production-grade in-memory distributed graph database evaluation with a tradeoff between fairness and strict objective compliance.

**Borrow:** Gate each work class before task spawning, reject excess work early, and predeclare bounded starvation protection and reserved critical capacity.

**Trap:** The evidence does not select queue sizes or RataHQ SLOs and does not cover durable tasks, PostgreSQL, cancellation, shutdown, or unknown commits. Quality-aware event shedding from the wider screen is particularly unsafe for authoritative obligations: RataHQ must refuse whole work or record an explicit incomplete disposition, not probabilistically discard truth.

### Externally visible state needs a stable boundary

**Source-supported:** RepliCore separates asynchronous runtime progression from externally observable state and reports bitwise-identical browser simulation outputs across worker/scheduling/render variations, with divergence after relaxing key constraints.

**Borrow:** Expose operation results, worker checkpoints, derived generations, and receipts only after an explicit stable authoritative/publication boundary.

**Trap:** Browser simulation is not database transaction processing. The paper does not address cancellation, tenancy, admission, commit ambiguity, worker recovery, or production API operation.

### Resource availability is part of concurrency semantics

**Source-supported:** The shared-channel paper reports FDR refinement models and concludes that correct cooperative-runtime channel behavior depends on adequate process resources; the runtime environment must be modeled for real-world conformance.

**Borrow:** Include bounded tasks, channels, permits, threads, connections, memory, and shutdown time in correctness tests, not just performance tests.

**Trap:** Its abstract supplies no numeric bounds, deployment evidence, or direct applicability outside ProcessJ shared channels.

## Current official ecosystem findings

These are fetched documentation facts, not paper claims:

- Tokio 1.53.1 supplies a multithreaded work-stealing runtime, async I/O, synchronization, time, tasks, and an explicit LTS policy. Its own docs state that dropping a `JoinHandle` detaches work; async task abort completes at a yield, while a started `spawn_blocking` task cannot be aborted and may outlive a shutdown timeout.
- Tokio's `select!` documentation explicitly catalogs cancellation-safe and unsafe operations, queued-fairness loss, biased-polling starvation responsibility, and losing-future drop semantics.
- Tokio-util 0.7.19 provides `CancellationToken` and `TaskTracker`. The docs state cancellation propagation is not instantaneously atomic across child observations, tracker drop does not abort tasks, and graceful shutdown requires signalling plus waiting.
- Axum 0.8.9 is a Tokio/Hyper HTTP router and handler library using Tower's `Service` middleware rather than inventing another middleware system. Runtime independence is explicitly not its goal.
- Tower 0.5.3 offers service readiness, concurrency limiting, load shedding, timeout, retry and buffering; its own service-builder docs make layer order and in-flight scope material. These are mechanisms, not domain policies.
- Tower HTTP 0.7.0 adds HTTP-specific trace, body, compression and other middleware on the common HTTP/Tower seam.
- Actix Web 4.15.0 and Poem 3.1.12 are credible HTTP alternatives. Smol 2.0.2 is a credible small runtime, while async-std 1.13.2 now declares itself discontinued in favor of Smol. Glommio 0.9.0 is a Linux/io_uring thread-per-core specialization.
- Loom 0.7.2 deterministically explores instrumented concurrency operations but cannot see uninstrumented dependencies and can explode combinatorially. Turmoil 0.7.2 simulates Tokio-like networks/hosts deterministically but does not reproduce PostgreSQL or production scheduling.

Exact sources and versions are preserved in the [runtime ecosystem snapshot](../references/rust-runtime-ecosystem-snapshot-2026-08-28.md).

## Candidate comparison

| Criterion | Tokio + owned supervisor + Axum/Tower | Actix Web stack | Smol/alternate runtime stack | Actor/workflow framework |
| --- | --- | --- | --- | --- |
| SQLx/PostgreSQL fit | Direct current ecosystem | Tokio-compatible but adds service/runtime vocabulary | Compatibility adapter or alternative HTTP/database seams | Depends on framework; durable boundary may be hidden |
| Task ownership | Must be designed explicitly; good primitive coverage | Must still be designed explicitly | Must still be designed; fewer shared tools | Often convenient but mailbox/restart semantics can obscure authority |
| Cancellation evidence | Detailed official cancellation/drop caveats and utilities | Framework behavior plus Tokio still require audit | Smaller ecosystem; integration paths multiply | Framework-specific and often conflated with message/workflow cancellation |
| HTTP boundary | Thin Axum adapter over common Tower service seam | Mature full framework | Hyper/Smol integration or other framework | Orthogonal; adds surface |
| Backpressure | Tower readiness plus owned admission; avoid opaque buffer | Framework middleware plus owned admission | Owned mechanisms required | Mailbox bounds/policies require separate proof |
| Test ecosystem | Paused time, Tokio-test, Loom, Turmoil, real adapter tests | Many tests still exercise Tokio; more framework-specific surface | Different simulation and compatibility burden | Framework test harness plus database truth tests |
| Reversibility | Axum is outer adapter; domain stays pure | Replaceable if kept outer, but broader vocabulary | Runtime compatibility may leak into dependencies | State/retry/data models can create gravity |
| Known requirement fit | Strongest and smallest coherent current stack | Credible runner-up; no measured gain | Solves no current hard gap | Premature durable-semantics abstraction |

## Selected path

Select Tokio, Axum, Tower, and an owned Supervisor module as specified in the companion decision. Use one runtime per process; no nested runtime and no second executor. Make API handlers thin. Put per-class/per-tenant admission before work creation. Keep command retry and commit ambiguity inside the persistence runner. Make required work durable in the same PostgreSQL transaction. Join all local fan-out; observe every long-lived subsystem; treat forced termination as normal fault recovery.

This path is a synthesis. No paper proves Tokio or Axum superior for RataHQ. The choice follows current ecosystem closure, fewer runtime seams, explicit official caveats, replaceability, and consistency with selected SQLx/PostgreSQL candidates. The papers strengthen fairness, admission, stable-publication, resource-modeling, and test obligations.

### First executable step

Implementation remains unauthorized. The later disposable slice should contain one synthetic authoritative command, one operation query, one safe read, one outbox worker, and one fake external receiver. It must inject disconnect, deadline, cancellation, panic, overload, shutdown, kill, restart, duplicate, and sink-acknowledgement faults at every stable boundary while proving zero unowned tasks and bounded resources.

### Load-bearing risk

The greatest risk is **semantic cancellation leakage**: a Tower timeout, dropped handler future, detached task, aborted Tokio future, runtime shutdown, or blocking call may be mistaken for rollback or stopped work even though PostgreSQL or an external receiver crossed an irreversible boundary. The operation receipt and durable outbox reduce the recovery ambiguity only if every runtime path preserves their meaning.

## Alternates considered

- **Actix Web:** credible and performant, but no measured latency/throughput requirement justifies a second server/service vocabulary on top of the Tokio-compatible ecosystem. It remains the HTTP counter-spike if Axum fails a hard protocol/operability gate.
- **Poem:** broad features are not a selection advantage when RataHQ wants a thin replaceable adapter; its optional Tower dependency line also widens compatibility review.
- **Hyper directly:** too much low-level protocol and lifecycle ownership for the initial adapter; a fallback only for a demonstrated Axum limitation.
- **Smol:** coherent small runtime, but selected SQLx/Axum/Tower candidates are Tokio-native; adapters add a seam without a hard benefit.
- **async-std:** rejected because its current official package documentation declares discontinuation.
- **Glommio:** thread-per-core/io_uring specialization is attractive for a proven Linux high-throughput workload, which RataHQ does not yet have.
- **Actor/workflow/job framework:** rejected initially because its restart/mailbox/retry/durability semantics would precede the exact domain protocol they must preserve.
- **One service per deep module:** rejected because logical ownership does not require a network boundary; it multiplies partial failure and observability before a measured isolation or scaling need.

## Open thread

The evidence does not determine the production execution envelope: concurrency by endpoint and tenant, request/body/fan-out distributions, critical-class reservation, database-pool size, CPU/graph workload, shutdown budget, process-role placement, deployment platform, or actual on-call diagnostic capability. Those values must come from a frozen synthetic/representative workload and operational rehearsal; they may tune limits or split roles but cannot weaken durable-effect, ownership, cancellation, and authority semantics.
