---
type: Decision Record
title: Tokio, Axum, and supervised execution decision
description: RataHQ selects Tokio as its Rust async runtime and Axum over Tower as its HTTP adapter while keeping task ownership, cancellation, admission, shutdown, and durable work semantics inside explicit RataHQ modules.
tags:
  - architecture
  - rust
  - tokio
  - axum
  - concurrency
  - operations
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Tokio, Axum, and supervised execution decision

## Decision

RataHQ selects **Tokio 1.x as the one asynchronous runtime** and **Axum over Tower as the initial HTTP adapter**. Tokio 1.53.1, Tokio-util 0.7.19, Axum 0.8.9, Tower 0.5.3, and Tower HTTP 0.7.0 are dated evaluation baselines, not dependency pins or production acceptance. One explicitly constructed Tokio runtime exists per operating-system process; nested application runtimes and a second async ecosystem are prohibited.

The initial application remains a modular monolith. API, authoritative command, query, outbox, projection, maintenance, and administrative execution are logical roles behind deep modules. They may be co-located or assigned to separately supervised process roles later without changing authority or contracts. This decision does not select replica count, container/orchestrator, ingress, TLS termination, cloud, region topology, or process placement.

Axum owns HTTP routing, extraction, and response adaptation only. Tower and Tower HTTP may supply reviewed outer transport middleware. `axum`, `tower`, `hyper`, Tokio, SQLx, headers, status codes, request extensions, task-local values, spans, and middleware errors never enter the pure domain kernel or define identity, authority, tenancy, lifecycle, transaction, trust, or refusal semantics.

The execution model is **supervised cooperative concurrency with durable effects**. Every RataHQ-spawned task belongs to a named supervisor, work class, scope, causal operation, capacity budget, deadline/cancellation contract, failure policy, and join/drain path. Required work that must survive a process is first made durable in PostgreSQL; spawning an async task is never durable acceptance.

This is a conceptual technology selection. It **does not authorize implementation, deployment, network exposure, dependency admission, personal-data processing, or advancement of any production-readiness row beyond `documented`**. It follows the [runtime and service research](../prior-art/runtime-and-service-execution-research.md), [primary language decision](primary-language-decision.md), [persistence decision](authoritative-persistence-and-transaction-decision.md), and [consistency and failure model](consistency-and-failure-model.md).

## Runtime ownership and supervision

Process bootstrap constructs the Tokio runtime explicitly so worker-thread count, blocking-pool limit, thread names, enablement, shutdown, metrics, and test configuration are reviewable. Library and domain code receives owned ports and explicit context; it never calls a global runtime handle to invent work.

A small RataHQ **Supervisor** module is the only first-party production seam permitted to create long-lived tasks. It owns a root cancellation token, a `JoinSet` or equivalently observed fixed-subsystem set, and a registry of named child groups. `tokio_util::task::TaskTracker` and child `CancellationToken`s are preferred candidates for dynamic worker groups only when task results and failures are separately observed. Dropping `TaskTracker` does not abort its tasks; dropping a `JoinSet` aborts its tasks. Neither behavior is accepted implicitly.

The rules are:

1. Every long-lived subsystem returns a closed `SubsystemExit` containing identity, cause, last durable coordinates, in-flight counts, and cleanup disposition.
2. A panic or unexpected exit in an authoritative, identity, policy, audit, outbox, or serving-fence subsystem begins controlled process drain. It is not silently restarted in memory.
3. Expected dependency outage, lease loss, cancellation, maintenance, or policy refusal is typed state rather than panic.
4. Local fan-out is lexically owned and joined before its parent returns. A dropped `JoinHandle`—which Tokio documents as detaching work—is prohibited outside the supervisor adapter and tests.
5. Handler code does not spawn required post-response work. Mandatory invalidation, audit, notice, projection, or delivery obligations are transactional outbox records.
6. Unbounded task creation, unbounded channels, unbounded per-request fan-out, and unbounded completed-result retention are prohibited.
7. Runtime worker count and queue/semaphore limits are configuration with minimum/maximum bounds and capacity evidence, never ambient tuning folklore.

No actor framework, workflow engine, in-memory restart tree, or general job framework is selected. Actor-like ownership is permitted as an internal implementation technique only when it does not hide durable state, mailbox bounds, cancellation, ordering, or failure outcomes.

## Request and command boundary

The HTTP path has ordered, explicitly tested stages:

1. listener and protocol limits;
2. connection/request identity and privacy-bounded trace context;
3. method/path/header/body-size and content-type validation before unbounded buffering or deserialization;
4. authentication fact resolution;
5. canonical tenant/application/subject/purpose context construction;
6. work-class and per-tenant admission;
7. API version, idempotency key, command/query parsing, and semantic validation;
8. application port invocation with RataHQ types;
9. domain and persistence execution; and
10. stable transport mapping and minimized observability.

Framework middleware cannot authorize an action merely because it ran earlier in the stack. The application port revalidates exact canonical context. Request extensions and task locals may carry transport metadata for ergonomics but are not authoritative input; every protected port receives the explicit typed context it needs.

An authoritative command has a client-supplied or server-ceremony-derived stable operation identity and idempotency key before transaction execution. The handler may return a committed typed result, a durable pending/operation reference, a conflict/refusal, an unavailable result, or transport failure. A successful HTTP response is not the definition of commit, and loss of the response is not rejection.

HTTP status mapping remains a versioned adapter. In particular, `202`, `408`, `429`, `499`-like internal observation, `500`, `502`, `503`, and `504` cannot by themselves say whether an authoritative mutation committed. Clients resolve an ambiguous command through the operation resource and stable idempotency key.

## Deadlines and cancellation

Each operation distinguishes caller patience, transport deadline, admission deadline, domain validity horizon, transaction-attempt budget, and downstream obligation deadline. One generic timeout cannot collapse them.

- **Before admission:** a disconnect or elapsed transport budget may stop work without creating acceptance.
- **After admission but before durable effect:** cooperative cancellation may stop the operation if its exact typed outcome and cleanup are known.
- **Inside an authoritative transaction:** cancellation is a request, not proof. The transaction runner owns rollback, commit, driver-error classification, and operation-receipt resolution. A dropped future or connection never becomes `Rejected` by assumption.
- **After authoritative commit:** client cancellation cannot undo the fact. Required work continues from durable outbox obligations; optional presentation work may stop.
- **Queries and derived runs:** cancellation follows the existing phase-specific non-publication and sealed-disposition rules; partial results never masquerade as complete.
- **After external handoff:** cancellation becomes a tracked recall/restriction request and receiver disposition, not remote deletion.

Tokio `select!` drops losing futures. It is permitted only when every losing branch has a reviewed cancellation-safety argument or is an intentionally disposable computation. Looping over `select!`, biased polling, queued semaphore acquisition, partial I/O, database transactions, and protocol framing require explicit negative tests. Cancellation tokens signal intent; they neither interrupt arbitrary code atomically nor prove cleanup complete.

Generic Tower timeout or retry middleware is prohibited around authoritative mutations. A transport timeout may bound safe parsing, reads, queries, or pre-admission work when cancellation semantics are proven. Authoritative retry remains inside the persistence transaction runner and only for its exact classified outcomes. Tower `Buffer` is prohibited on authoritative command paths because it creates an opaque spawned queue; an owned, observable, work-class-specific admission seam is required instead.

## Admission, fairness, and backpressure

Capacity is partitioned into named work classes at least for emergency rights/security/revocation, authoritative commands, ordinary queries, batch/import, derivation/rebuild, outbox/notice delivery, and operator recovery. Each class declares:

- global, tenant/application, identity/principal, and endpoint limits;
- maximum in-flight work, queued work if any, body bytes, fan-out, database connections, and downstream concurrency;
- admission order, fairness/starvation rule, reserved capacity, and overload result;
- deadline and cancellation behavior;
- cost estimate and actual-cost observation; and
- recovery/hysteresis rule after overload.

The default is **early refusal, not hidden buffering**. Tower concurrency-limit and load-shed components may enforce a proven outer bound, but RataHQ owns semantic per-class/per-tenant admission. `429` is used only for an authenticated caller-specific limit with safe retry guidance; capacity or dependency unavailability maps to a non-enumerating `503`/typed unavailable result. High consequence and rights paths retain reserved capacity, but no class has infinite priority or can starve all others indefinitely.

The arXiv evidence supports early class-aware admission and exposes a fairness/SLO tradeoff; it does not choose RataHQ's numeric limits. Limits remain unselected until a frozen workload and adversarial load test exist.

## Blocking and CPU-bound work

Async runtime threads perform no blocking filesystem, DNS, CPU-heavy graph calculation, compression, cryptographic batch, synchronous foreign call, or unbounded destructor work. Tokio documents that a started `spawn_blocking` job cannot be aborted and can make shutdown wait indefinitely. Therefore:

- `spawn_blocking` is limited to named, bounded, eventually terminating adapter calls behind a semaphore and deadline/abandonment policy;
- blocking work cannot hold an authoritative transaction or tenant capacity permit across an uncontrolled call;
- CPU-heavy graph/rebuild work uses a separately bounded compute pool or later worker-process role with exact input/output and cancellation checkpoints; and
- an uninterruptible foreign function requires its own process boundary before production admission if it can exceed the shutdown envelope.

Rayon, a dedicated compute runtime, process pool, or specialized executor remains unselected until representative graph and cryptographic workloads exist.

## Graceful shutdown and restart

Shutdown is a state machine, not one signal handler:

1. **Fence:** publish not-ready, reject new long work, stop lease acquisition, and record the shutdown cause.
2. **Quiesce ingress:** stop accepting new connections; allow only explicitly bounded health/operation-resolution behavior if the serving environment supports it.
3. **Request stop:** cancel optional and pre-effect work through child tokens. HTTP disconnect is still not domain cancellation.
4. **Resolve authoritative work:** allow bounded transaction resolution; indeterminate client outcomes remain discoverable by operation receipt after restart.
5. **Seal workers:** finish or abandon items only at declared durable boundaries, release/expire leases, persist checkpoints and poison dispositions, and never acknowledge uncommitted work.
6. **Join:** close task trackers, observe every named child result, escalate panic/stall, and enforce the shutdown budget.
7. **Telemetry and exit:** flush bounded operational evidence without delaying correctness; record remaining counts and exit nonzero on unsafe or incomplete drain.

Forced termination is an expected fault. Correctness comes from PostgreSQL transactions, receipts, outbox rows, leases, checkpoints, and restart reconciliation—not from assuming graceful shutdown always finishes. Startup first reconciles incomplete operations and owned leases before readiness.

## HTTP and ecosystem dispositions

| Candidate | Disposition | Reason |
| --- | --- | --- |
| Tokio 1.53.1 / Tokio 1.x | **Selected runtime; dated evaluation baseline** | Direct ecosystem fit with SQLx, Axum, Hyper, Tower, cancellation/task utilities, stable Rust, and deterministic-time/test tooling. Production freeze must choose and patch a supported line, considering Tokio's LTS policy. |
| `tokio-util` 0.7.19 | **Preferred supervision utility candidate** | `CancellationToken`, `TaskTracker`, and task utilities help express owned shutdown, but their exact drop/cancel semantics require wrappers and tests. |
| Axum 0.8.9 | **Selected HTTP adapter; dated evaluation baseline** | Thin macro-free-capable routing/extraction over Tokio, Hyper, and Tower; shared `Service` seam reduces framework-specific middleware and testing surface. |
| Tower 0.5.3 / Tower HTTP 0.7.0 | **Selected outer middleware vocabulary** | Composable transport services for limits, readiness, tracing, body controls, and protocol concerns. Ordering, buffering, timeout, retry, and error mapping remain RataHQ decisions. |
| `tracing` 0.1.44 / `tracing-subscriber` 0.3.23 | Preferred observability candidates | Structured async spans fit causal operation/task evidence. Exporter, retention, redaction, cardinality, and production backend remain unselected. |
| Actix Web 4.15.0 | Credible counter-candidate | Mature and fast, but brings a separate server/service/middleware vocabulary without a measured performance gap; it does not remove Tokio or RataHQ supervision obligations. |
| Poem 3.1.12 | Counter-candidate | Full-featured and documented, but adds a broader framework surface and currently exposes an optional older Tower line; no RataHQ requirement earns that coupling. |
| Hyper directly | Low-level fallback | Maximum protocol control but too much routing, extraction, error, middleware, and lifecycle machinery for the initial adapter. Reopen only if Axum blocks a load-bearing protocol behavior. |
| Smol 2.0.2 | Rejected initial runtime | Small and capable, but Tokio-based SQLx/Axum integration would require compatibility seams and lose one coherent runtime/testing ecosystem. |
| async-std 1.13.2 | Rejected | Its own current documentation says it is discontinued in favor of Smol. |
| Glommio 0.9.0 | Rejected absent measured need | Linux/io_uring thread-per-core specialization, local executors, platform constraints, and a separate ecosystem solve an unmeasured performance problem. |
| Actor/workflow/job framework | Not selected | Durable lifecycle, ordering, mailbox, retry, cancellation, and recovery must be understood first; a framework name cannot supply those semantics. |

The [dated runtime ecosystem snapshot](../references/rust-runtime-ecosystem-snapshot-2026-08-28.md) preserves official-source observations.

## Verification candidates

- Tokio paused-time and current-thread/multithread tests for deadline, cancellation, fairness, and shutdown behavior.
- `tokio-test` 0.4.5 for focused async utilities where it adds evidence.
- `loom` 0.7.2 only for small owned synchronization primitives; it is intrusive and cannot see uninstrumented dependencies.
- `turmoil` 0.7.2 conditionally for deterministic network/host faults around adapters; it does not simulate PostgreSQL truth or prove production behavior.
- Proptest state sequences plus real PostgreSQL/Testcontainers races for operation, cancellation, retry, outbox, and restart semantics.
- Event-DPOR-inspired dependency-aware schedule exploration as a test-design principle; no specific DPOR crate is selected.

## Executable acceptance gates

Before runtime/framework implementation acceptance, one disposable synthetic vertical slice must pass:

| Gate | Required evidence | Failure disposition |
| --- | --- | --- |
| Task ownership | Instrumented task registry returns to zero after every request, worker item, panic, cancellation and shutdown; every spawn site has owner/class/causation/join policy | Reject supervisor/API design; no detached-task waiver |
| Commit ambiguity | Disconnect and deadline before/during/after each transaction/commit boundary produce only durable result, explicit pending/unknown, or safe precommit abort resolved by one operation identity | Reject framework timeout/transaction wrapper |
| Cancellation safety | Schedule exploration and fault injection cover every `select!`, channel, semaphore, I/O, transaction and worker safe point without loss, duplicate effect, partial publication or false rollback | Remove unsafe race or isolate behind durable protocol |
| Admission/fairness | Per-class and per-tenant overload tests prove bounded memory/tasks/connections, early typed refusal, reserved critical capacity, and declared starvation ceilings | Reject limit/order/configuration; serving stays unavailable |
| Middleware order | Permutation/negative tests prove body limit, auth context, admission, timeout, tracing, redaction and error mapping cannot bypass or reinterpret domain/persistence decisions | Reject route stack and generated API surface |
| Panic/failure supervision | Each named subsystem panic, unexpected return, dependency loss and stalled join causes the exact fence, drain, evidence and exit/recovery disposition | Reject supervisor/restart policy |
| Graceful/forced shutdown | Signal and kill at every phase preserve receipts, outbox/checkpoints, leases, non-publication, task bounds and restart reconciliation within the frozen budget | Reject process role/topology |
| Blocking isolation | Saturated blocking/CPU work cannot starve critical async work, retain permits/transactions, escape shutdown accounting, or exceed bounded resources | Reject adapter/pool; require process isolation |
| Protocol robustness | Slow body, oversize body, malformed framing/JSON, disconnect, streaming abort, retry storm and version mismatch remain bounded and non-enumerating | Reject server/middleware configuration |
| Observability privacy | Every task/operation is traceable across receipt and outbox coordinates while protected payloads, tokens, identifiers and high-cardinality attacker input remain absent or governed | Reject instrumentation/export path |
| Ecosystem and operations | Locked features/MSRV, advisories, licenses, unsafe/native code, patch/LTS exercise, profiling, live task diagnosis, load/soak and rollback satisfy the frozen envelope | Defer dependency acceptance |

## Avoid list

- No naked `tokio::spawn`, dropped `JoinHandle`, detached task, or fire-and-forget handler work.
- No unbounded MPSC channel, `FuturesUnordered`, fan-out, request body, completed `JoinSet`, blocking pool, or retry loop.
- No generic timeout/retry/buffer layer around authoritative command execution.
- No client disconnect treated as cancellation, rejection, rollback, or proof that work stopped.
- No cancellation token treated as atomic interruption or cleanup acknowledgement.
- No required effect represented only by an in-memory task or channel message.
- No framework extractor, extension, task local, status code, middleware order, or trace span as authority.
- No blocking/CPU work on runtime workers and no unabortable blocking work outside a declared bound.
- No biased `select!` without starvation analysis; no cancellation-unsafe future raced casually.
- No in-memory restart loop for a corrupted authoritative subsystem.
- No actor, workflow, broker, microservice, alternate runtime, or specialized executor without a measured hard gap and migration/exit evidence.
- No benchmark victory without fault, cancellation, fairness, shutdown, memory, and operability evidence.

## Reassessment and expiry

Reopen this decision if the synthetic slice fails a hard gate; SQLx or required security/identity libraries cannot operate safely on Tokio; Axum/Tower cannot express a required protocol or isolation behavior without pervasive bypass; cancellation or shutdown repeatedly causes unknown unowned work; a measured workload requires a different scheduler/process model; platform requirements prohibit Tokio's supported targets; maintainer/on-call capacity cannot sustain the stack; or the reference architecture materially changes.

Minor/patch upgrades do not reopen the conceptual choice when the same acceptance suite passes. Tokio/Axum/Tower major releases, runtime replacement, actor/workflow introduction, direct Hyper ownership, a second runtime, generic durable job framework, or a shift to service-per-module topology require a renewed packet. Sunk cost is never renewal evidence.
