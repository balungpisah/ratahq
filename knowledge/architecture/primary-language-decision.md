---
type: Decision Record
title: Rust primary production language decision
description: Rust is selected as RataHQ's one primary production language for planning, subject to executable ecosystem, correctness, and operability gates before implementation acceptance.
tags:
  - architecture
  - technology-selection
  - rust
  - polyglot
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Rust primary production language decision

## Decision

**Rust is RataHQ's one primary production language.** This selection governs planned first-party authoritative modules, policy and control code, APIs, workers, deterministic rebuilds, projections, adapters, command-line tools, and operational binaries. SQL, configuration, schemas, shell glue, infrastructure definitions, and isolated non-production research notebooks are governed artifacts but do not become additional production application languages merely by existing.

The initial physical topology is a **modular monolith** in one Cargo workspace. Deep logical modules remain ownership and test seams, not automatic crates, processes, services, repositories, teams, or network calls. A crate boundary is introduced only when it deepens an interface or controls dependencies; a service boundary requires a separate distributed-systems decision.

This decision selects a planning baseline. It **does not authorize implementation** and, at the time it was made, did not select a database, async runtime, web framework, queue, policy engine, identity provider, cryptographic suite, serialization format, cloud, container topology, or graph engine. The later [authoritative persistence and transaction decision](authoritative-persistence-and-transaction-decision.md) selects PostgreSQL without changing the language decision. The later [runtime, HTTP, and worker execution decision](runtime-http-and-worker-execution-decision.md) selects Tokio and Axum without changing the language decision. At the language-decision stage, External broker, policy engine, identity provider, cryptographic suite, serialization format, TLS/ingress, cloud, process/container topology, and graph compute engine remained unselected. The later [authentication and cryptographic stack decision](authentication-and-cryptographic-stack-decision.md) selects bounded identity-protocol, session/token, TLS/provider-spike and custody profiles while leaving provider/vendor and deployment decisions open. This decision does not make any production-readiness row advance beyond `documented`; neither does any later conceptual-selection stage.

## Why Rust fits RataHQ

RataHQ has unusually many closed state transitions and refusal outcomes: root/genesis, session compatibility, application and binding lifecycle, claims, disputes, recipient assurance, four-phase eligibility/derivation, invalidation, delivery, erasure, exit, and restore. Rust enums, newtypes, pattern matching, `Result`, ownership, visibility, and trait/module boundaries provide one coherent static vocabulary for making those transitions explicit and refactor-visible.

Rust also spans the intended application envelope without precommitting a second language: network services, protocol adapters, transaction orchestration, background workers, deterministic data transformation, cryptography, graph/rebuild computation, command-line recovery tools, and compact deployment artifacts. That breadth reduces interoperability and incident complexity. It is a fit judgment, not a claim that the compiler proves business correctness.

The decision follows the [primary language research](../prior-art/primary-language-research.md), the [technology and polyglot policy](technology-selection-and-polyglot-policy.md), and the [architecture decision program](architecture-decision-and-validation-program.md).

## Mandatory Rust profile

1. **Stable compiler only.** The implemented Cargo roots and container build pin Rust 1.97.1 with Rust 2024 edition. A separately recorded minimum supported Rust version and upgrade cadence are required before production acceptance; nightly-only language features are prohibited on production paths.
2. **One workspace, one primary language.** First-party production application code is Rust. A second production language requires the complete existing polyglot admission packet and cannot be smuggled in as an adapter, sidecar, generated service, migration tool, or “temporary” worker.
3. **Safe first-party baseline.** Workspace lints set `unsafe_code = "forbid"` for first-party crates. Any future exception requires an isolated deep boundary, documented safety invariant, necessity proof, model/test evidence, dependency and platform review, named owner, and removal path.
4. **Typed domain before framework types.** `TenantId`, `ApplicationId`, `SubjectId`, principal namespaces, root/session epochs, revisions, watermarks, purposes, propositions, consequence classes, decisions, phases, and lifecycle states receive explicit opaque types or enums. Strings, integers, JSON values, generic maps, and ORM rows cannot serve as interchangeable domain identities.
5. **Expected failure is data.** Ordinary domain and dependency outcomes use closed error/result types. `panic!`, `unwrap`, `expect`, process abort, timeout, cancellation, and task failure cannot stand in for `Denied`, `Challenge`, `Conflict`, `Unavailable`, `Invalid`, `UnknownCommit`, or another governed outcome. Panic containment is an incident boundary, not business control flow.
6. **Pure deterministic kernel.** Domain transition and derivation functions receive explicit time, randomness, policy, source cuts, and artifacts. They do not read ambient clocks, global configuration, network, storage, or randomness. Canonical output and replay rules are versioned separately from in-memory representation.
7. **Effects behind owned adapters.** Storage, queueing, transport, OAuth/OIDC, passkeys, cryptography, policy evaluation, telemetry, search, and delivery expose narrow RataHQ types. External library types do not leak across module seams or redefine authority, identity, lifecycle, failure, or truth.
8. **Concurrency is bounded.** Every spawned task has an owner, purpose, deadline, cancellation behavior, backpressure budget, join/supervision disposition, trace causation, and shutdown/restore rule. `Send`/`Sync` and memory safety are necessary but do not prove ordering, idempotency, fairness, unknown-commit, or durable recovery.
9. **Dependency trust is explicit.** Lockfiles, provenance, advisories, licenses, maintainership, unsafe usage, transitive native code, feature flags, release cadence, patch exercises, and abandoned-crate response are reviewed. Cargo reproducibility is useful but does not prove a dependency safe.
10. **No framework-shaped core.** Web, async, database, serialization, and telemetry frameworks remain outer adapters. The authoritative/domain kernel compiles and tests without starting a runtime, network listener, database, or telemetry exporter.

## Why not Gleam

Gleam is the closest alternative. Its algebraic types, exhaustive matching, typed `Result`, lightweight BEAM processes, typed actor messages, and OTP supervision fit explicit failure and service resilience exceptionally well.

It is not selected because RataHQ is not primarily a connection fan-out or volatile actor-state system. Its load-bearing work includes authoritative transactions, security protocols, deterministic replay/rebuild, graph computation, recovery tooling, and broad observability/security integration. Current official guidance makes external Erlang/Elixir code easy but explicitly outside Gleam compiler and language-server checking. Until a pure-Gleam or tightly bounded external ecosystem is proven for every critical seam, Gleam risks turning a one-language decision into Gleam plus Erlang/Elixir operational knowledge. OTP restarts also do not resolve unknown commits or semantic recovery.

Gleam may return only through the same versioned packet and evidence—not as an assumed “concurrency service.”

## Why not Clojure

Clojure's persistent immutable data, value/identity model, REPL, macros, and JVM library access are excellent for exploring evidence transformations and event-sourced models. It is a mature, legitimate choice for many systems.

It is not selected because RataHQ should default to closed compile-time domain variants across every authoritative module. Clojure is intentionally dynamic; `clojure.spec` is runtime/specification machinery rather than a type system, while Typed Clojure is optional. Requiring pervasive optional typing plus runtime specs to recover a load-bearing static boundary creates more policy and coverage complexity than beginning with Rust's uniform type system. JVM interop also retains null, exception, and foreign-object boundary work. Faster REPL iteration does not outweigh that default for this system.

Clojure remains useful design prior art; it is not a hidden scripting language for production policy or migrations.

## Evidence and acceptance gates

The language is **conceptually selected**. Before the first implementation baseline can call Rust accepted, one disposable, reproducible spike must satisfy all of these gates under a frozen packet:

| Gate | Required evidence | Failure disposition |
| --- | --- | --- |
| Domain-state fit | Root/session, binding, claim/lifecycle, assurance, and four-phase derivation transitions expressed without stringly/untyped escape hatches; compile-fail and property/model tests cover illegal transitions and new variants | Repair the model once; reject Rust if core invariants require pervasive bypass types or framework coupling |
| Deterministic rebuild | Two full runs from one pinned synthetic authorized cut yield identical canonical output; incremental candidate agrees or is quarantined under duplicate, reorder, gap, revocation, erasure, and unknown-version cases | Keep incremental disabled; reject any design that cannot provide a full oracle |
| Concurrency and failure | Deadline, cancellation, backpressure, overload, retry, duplicate, unknown-commit, shutdown, and restore fixtures yield the exact typed outcomes with no detached task or stale-positive continuation | Reject the runtime/library candidate; Rust itself remains selected only if another stable candidate satisfies the same contract cleanly |
| Ecosystem closure | Current candidates for database, OAuth/OIDC, WebAuthn, cryptography, policy, telemetry, queue, serialization, migration, and testing compile on stable Rust and pass minimal negative/security/operability probes without another production language | Replace the dependency; reopen the language decision if a critical seam remains unowned or requires pervasive FFI/sidecars |
| Supply chain | Reproducible locked build, dependency/feature inventory, license and advisory review, unsafe/native-code boundary report, SBOM/provenance plan, patch and abandoned-dependency exercise | Candidate remains unavailable until the gap is removed or separately accepted by the proper risk authority |
| Maintainer and operations | Named reviewers/on-call owners can build, test, profile, debug, package, inspect traces, diagnose a failed replay, upgrade the toolchain, and explain an unsafe dependency boundary | Defer implementation acceptance; budget cannot substitute for actual review and incident capacity |

Kani or an equivalent verification tool is a candidate for load-bearing proof harnesses, not a blanket mandate or production dependency. Its value must be tested against the actual state-machine code and CI budget. Compilation, linting, tests, a model checker, and a benchmark each prove only their own bounded property.

## Avoid list

- No Rust-plus-Clojure split between “flexible policy” and “fast core.” Policy is authoritative domain logic, not a scripting exception.
- No Rust-plus-Gleam split between “durable core” and “concurrent edge” without a measured hard gap and full polyglot packet.
- No microservices justified by borrow-checker or compile-time discomfort.
- No generic JSON/map domain model to imitate Clojure inside Rust.
- No actor abstraction that hides durable transaction, cancellation, or unknown-commit semantics.
- No `unsafe`, FFI, nightly feature, macro/proc-macro, or framework dependency merely to reduce boilerplate without reviewing its new trust boundary.
- No claim that memory safety implies privacy, authorization, correctness, attack resistance, or production readiness.

## Reassessment and expiry

Reopen this decision if the representative spike fails a hard gate; a critical ecosystem seam requires an unbounded external-language surface; Rust maintainer/reviewer coverage cannot be sustained; compile/debug/incident friction causes repeated invariant bypass; the workload becomes dominated by a mechanism better served elsewhere; current security guidance materially changes; or the conceptual architecture changes.

Normal toolchain and library upgrades do not reopen the language choice when they preserve the profile and pass the same gates. A second language remains exceptional and removable. Sunk cost never counts as renewal evidence.
