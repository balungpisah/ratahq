---
type: Research Synthesis
title: Primary production language research
description: A greenfield comparison selects Rust over Gleam and Clojure for RataHQ's primary production language while keeping implementation fitness behind explicit executable gates.
tags:
  - prior-art
  - technology-selection
  - rust
  - programming-languages
status: draft
normative_stability: historical
mechanism_maturity: not_applicable
evidence_level: prior_art_supported
---

# Primary production language research

## Greenfield mode and decision boundary

This NeuroArxiv run used **Greenfield mode** on 2026-08-27. The conceptual and reference architecture is fixed, but no production implementation, data schema, runtime, framework, or operating team constrains the choice. The decision is narrower than “best programming language”: choose one primary production language among **Rust, Clojure, and Gleam** for RataHQ's authoritative, policy, API, worker, rebuild, and projection code.

The result is a planning decision, not production evidence. Papers do not test RataHQ, official language documentation does not prove ecosystem fitness, and no representative Rust implementation has been built. The companion [primary language decision](../architecture/primary-language-decision.md) therefore selects Rust while retaining executable validation gates before implementation acceptance.

## Decision packet

### Mechanism-level problem

RataHQ needs one language in which a small expert team can encode exact identity cardinality, authority, state machines, typed refusal outcomes, lifecycle causation, deterministic replay and full rebuild, tenant/application isolation, protocol adapters, concurrency, cancellation, backpressure, recovery, and audit lineage without distributing one invariant across runtimes.

### Hard criteria

- Invalid lifecycle and authority states should be difficult to represent and exhaustively handled when variants change.
- Expected failure must be typed data; a panic, exception, actor exit, `nil`, or untyped map is not a domain outcome.
- The language must support deterministic pure transformations while keeping I/O, time, randomness, storage, and network effects behind replaceable seams.
- Concurrency safety does not substitute for database transactions, ordering, idempotency, cancellation, overload control, or restore semantics.
- Current identity, cryptographic, database, queue, telemetry, testing, profiling, packaging, and supply-chain needs must be satisfiable without quietly adding a second production language.
- The initial topology remains a modular monolith unless later evidence justifies another process boundary.
- Correctness, security, operability, and multi-year maintenance outrank raw implementation speed. Cost and effort are not binding, but avoidable complexity remains a defect.

### Assumptions and unknowns

Linux deployment and a small expert team are conservative planning assumptions. Exact workload, graph size, latency/availability objectives, database, queue, policy engine, cloud, team hiring pool, and jurisdiction remain unknown. No candidate receives a performance claim from language design alone. Equivalent thin slices must later test the load-bearing seams.

## Search and isolation record

The deterministic arXiv client queried `cs.PL`, `cs.SE`, and `cs.DC` sequentially with no age cutoff where foundational language work remained relevant. Three screens used these mechanism phrases: `ownership type systems`, `memory safety concurrency`, `actor fault tolerance`, `functional programming reliability`, `programming language defects`, `Rust programming language safety`, `Rust memory safety`, `Erlang fault tolerance`, `static typing software defects`, `dynamic typing software quality`, `algebraic data types reliability`, `Erlang supervision fault tolerance`, and `BEAM virtual machine`.

Those screens returned 19 unique metadata records. Direct arXiv follow-up verified seven additional relevant records, for **26 unique verified records** in this run. The complete commands, identifiers, titles, discovery routes, and inclusion/exclusion dispositions are preserved in the [primary-language arXiv search ledger](../references/primary-language-arxiv-search-ledger-2026-08-27.md). Most were rejected as unrelated distributed-systems, ML, storage, or language-research mechanisms. Four finalists were read abstract-only in isolated reader turns using the same decision packet; no finalist supplied full-text-dependent claims.

| Finalist | Read | Role in decision | Score |
| --- | --- | --- | ---: |
| [Kani: A Model Checker for Rust, arXiv:2607.01504v1](https://arxiv.org/abs/2607.01504v1) | Abstract-only, isolated | Rust guarantees and compiler boundary | 8.0/10 |
| [Practical Optional Types for Clojure, arXiv:1812.03571](https://arxiv.org/abs/1812.03571) | Abstract-only, isolated | Recovering static confidence in dynamic Clojure | 6.0/10 |
| [An Erlang Implementation of Multiparty Session Actors, arXiv:1608.03321](https://arxiv.org/abs/1608.03321) | Abstract-only, isolated | Actor reliability versus protocol correctness | 6.5/10 |
| [On the Impact of Programming Languages on Code Quality, arXiv:1901.10220](https://arxiv.org/abs/1901.10220) | Abstract-only, isolated | Methodological warning against language folklore | 8.5/10 |

Scores express usefulness for this packet, not paper quality or a language grade. Thin search coverage is itself evidence: arXiv does not contain a direct, controlled Rust-versus-Clojure-versus-Gleam evaluation for this system.

## Evidence map

### Static guarantees plus explicit verification

**Source-supported:** The Kani abstract says Rust's ownership type system prevents memory errors in safe code while functional correctness, unsafe-code soundness, and absence of runtime panics remain outside ordinary compilation. It reports an MIR/CBMC model checker, six previously unknown industrial-case-study bugs, and more than 16,000 standard-library proof harnesses per code change.

**RataHQ synthesis:** Rust's compiler is useful precisely because it can encode enums, ownership, and concurrency constraints before execution, but compilation must never be described as proof of policy, tenant isolation, replay correctness, or recovery. Candidate Kani harnesses or equivalent model/property tests should target root/session, identity binding, eligibility-phase, replay, and unsafe-boundary invariants.

**Trap:** “Written in Rust” is not a security argument. Panics, logic errors, unsafe dependencies, protocol misuse, bad queries, and distributed races remain possible.

### Dynamic data plus optional typing

**Source-supported:** The Typed Clojure abstract describes an optional sound type system for Clojure using occurrence typing, with adaptations for multimethods, nullable Java interop, and heterogeneous immutable dictionaries. It reports a formal model, soundness proof, and analysis of two substantial codebases.

**RataHQ synthesis:** Clojure's immutable persistent collections and value/identity distinction fit event and ledger transformations well. But using optional typing at only selected boundaries produces two semantic regimes, while using it pervasively adds another discipline and tool whose coverage must be audited. Runtime specs remain valuable for wire/data validation but do not make internal variants exhaustive.

**Trap:** A map with a spec is not automatically a closed state machine, and Clojure's official spec rationale explicitly says spec is not a type system.

### Actor isolation plus protocol obligations

**Source-supported:** The Erlang session-actor abstract says actor message passing is effective for reliable/fault-tolerant systems, but communication patterns can remain informal and errors may be detected late or not at all. Its prototype adds runtime multiparty-protocol monitoring to Erlang/OTP and reports DNS and chat case studies.

**RataHQ synthesis:** Gleam improves this baseline with algebraic data types, typed `Result`, typed actor messages, and OTP supervision. Those are strong fits for explicit outcomes and fault containment. They still do not provide database consistency, replay, idempotency, cancellation, backpressure, semantic restore, or policy correctness automatically.

**Trap:** “Let it crash” is not a disposition for an unknown commit, duplicated effect, stale policy, or partially applied lifecycle transition. Restarting a process cannot decide whether a protected effect happened.

### Language labels do not predict system quality

**Source-supported:** The code-quality reproduction abstract reports that a prominent eleven-language GitHub study was only partially reproduced; reanalysis found methodological flaws, only four associations survived, and their effect sizes were exceedingly small.

**RataHQ synthesis:** General defect correlations receive no selection weight. The decision follows RataHQ-specific mechanisms, current ecosystem evidence, and later equivalent experiments.

**Trap:** Neither popularity nor an ecosystem-wide defect chart can replace a project-specific correctness and operations packet.

## Current official-source snapshot

Volatile language and runtime facts were checked against current official sources rather than papers:

- Rust's current stable release is [1.98.0](https://blog.rust-lang.org/2026/08/20/Rust-1.98.0/). The official book documents [enums and pattern matching](https://doc.rust-lang.org/book/ch06-00-enums.html) and ownership-based [concurrency checks](https://doc.rust-lang.org/book/ch16-00-concurrency.html); Cargo documents lockfiles as dependency snapshots for [deterministic builds](https://doc.rust-lang.org/cargo/faq.html#why-have-cargolock-in-version-control).
- Clojure's current stable release is [1.12.5](https://clojure.org/releases/downloads), targeting JVM bytecode with Java 25 recommended. Official rationale emphasizes [immutable persistent data and concurrency](https://clojure.org/about/rationale), while the official [spec rationale](https://clojure.org/about/spec) identifies Clojure as dynamic and spec as runtime/specification machinery rather than a type system.
- Gleam's current release index identifies [v1.18.0](https://gleam.run/news/). The official language tour makes expected failures typed [`Result`](https://tour.gleam.run/data-types/results/), and [`gleam_otp` v1.3.0](https://gleam-otp.hexdocs.pm/) supplies typed actors and supervisors. The official [externals guide](https://gleam.run/documentation/externals/) warns that external-language code is not analyzed or type-checked by the Gleam compiler and reduces editor assistance.

These versions are a dated research snapshot, not permanent pins. The executable spike must pin its own toolchain and dependencies.

## Candidate comparison

| Criterion | Rust | Gleam | Clojure |
| --- | --- | --- | --- |
| Closed domain variants and exhaustive handling | Strong native fit through enums and pattern matching | Strong native fit through custom types and pattern matching | Dynamic by default; conventions/specs or optional typing recover only declared coverage |
| Expected failure as typed data | Strong `Result`/`Option` fit | Strong `Result` fit and no exception-based ordinary errors | Achievable by convention, but exceptions, `nil`, and heterogeneous maps remain easy to admit |
| Memory and shared-state concurrency | Ownership rejects many unsafe/data-race patterns; async/distributed logic still manual | BEAM isolation and supervision are excellent; mailbox/protocol and durable-effect semantics remain explicit work | Immutability and JVM concurrency are strong; dynamic shape errors remain runtime concerns |
| Deterministic CPU-heavy rebuild and graph work | Strong control of representation, parallelism, and resource use | Suitable for orchestration; CPU-heavy work and global recovery data need separate proof | Capable on JVM, with GC/resource behavior requiring measurement |
| Current platform/ecosystem confidence | Broad native ecosystem, but each security-sensitive crate still requires audit | Pure-Gleam coverage for every required security/data/telemetry seam is not yet verified; externals would be load-bearing | Full JVM interop gives broad mature coverage, with null/exception and Java-boundary discipline required |
| One-language pressure | Lowest among the three for the combined API, worker, protocol, and computation scope | Highest risk of Erlang/Elixir externals becoming a de facto second production language | Low at source level, though Java APIs remain part of the operational/debugging surface |
| Development ergonomics | Highest learning and compile-time cost; strong refactoring feedback | Cleanest typed functional ergonomics and strongest operational-concurrency model | Fastest exploratory data work and REPL feedback; weakest default static boundary |

No aggregate score can compensate for an unverified hard ecosystem seam or weak domain-state boundary. Rust wins this packet. Gleam is the strongest runner-up and remains a legitimate future candidate for a separately justified isolated edge—not an assumed second runtime. Clojure remains valuable prior art for immutable data transformation and interactive system design, not the default authoritative implementation language.

## Selected path

Select **Rust as RataHQ's one primary production language**. Begin with a Cargo workspace organized as a modular monolith whose crates follow deep-module ownership rather than service boundaries. Keep the domain kernel pure and typed; isolate storage, time, randomness, network, identity providers, cryptography, telemetry, and delivery behind adapters. Forbid first-party unsafe code initially, make expected failures explicit enums, and keep panics outside ordinary request/worker control flow.

This is a RataHQ synthesis from mechanism evidence and current official documentation. No paper recommends this exact system or proves Rust is superior in general.

## First executable step and verification plan

Implementation remains unauthorized in this stage. The first later executable artifact should be a disposable Rust language-fit spike, not the production repository skeleton. Its frozen packet should exercise:

1. root/session compatibility and identity-binding state transitions as exhaustive types;
2. the four eligibility/derivation phases with deterministic canonical replay;
3. cancellation, deadline, backpressure, duplicate, reorder, unknown-commit, and restore outcomes;
4. compile-only and minimal integration probes for candidate database, OAuth/OIDC, WebAuthn/passkey, cryptography, policy, telemetry, queue, and serialization libraries;
5. stable-toolchain builds, first-party `unsafe` prohibition, dependency audit, tests, model/property checks, profiling, packaging, and diagnosis; and
6. a matched Gleam or Clojure counter-spike only if the Rust spike fails a preregistered material bound rather than because another syntax feels nicer.

The load-bearing risk is not Rust performance. It is that ownership/async complexity slows domain work or encourages bypass types, panics, clone-heavy code, giant framework-coupled modules, or unsafe dependencies. Review must reject those failure modes rather than counting compilation as success.

## Open thread

The evidence does not answer whether the eventual team can maintain deep Rust expertise and on-call debugging quality over years. Before implementation acceptance, the language packet needs named maintainers, review coverage, onboarding evidence, and a current whole-ecosystem dependency audit.
