# Rust runtime and HTTP ecosystem snapshot — 2026-08-28

This source record preserves volatile crate and documentation observations used by [runtime execution research](../prior-art/runtime-and-service-execution-research.md). Versions are dated observations, not pins, dependency admission, security audits, or production-fit proof.

## Selected evaluation family

| Surface | Observed source and fact | RataHQ caveat |
| --- | --- | --- |
| Tokio | [Tokio 1.53.1](https://docs.rs/crate/tokio/1.53.1) is the current event-driven runtime; its docs describe multithreaded work stealing, async I/O, a rolling MSRV, and current 1.47.x/1.51.x LTS lines | Select Tokio 1.x conceptually; choose and patch the production line at spike freeze and rehearse upgrades |
| Task lifetime | [`JoinHandle`](https://docs.rs/tokio/1.53.1/tokio/task/struct.JoinHandle.html) says dropping the handle detaches the task; [`JoinSet`](https://docs.rs/tokio/1.53.1/tokio/task/struct.JoinSet.html) aborts contained tasks on drop and retains completed outputs until joined | RataHQ needs an owned wrapper and zero-unobserved-task tests; library defaults are not policy |
| Cancellation | Tokio [`select!`](https://docs.rs/tokio/1.53.1/tokio/macro.select.html) documents losing-future drop, fairness/biased mode, and cancellation-safe/unsafe operations | Audit every race; generic timeout/drop is not an authoritative outcome |
| Blocking | Tokio [`spawn_blocking`](https://docs.rs/tokio/1.53.1/tokio/task/fn.spawn_blocking.html) says started jobs cannot be aborted and may continue past shutdown timeout | Bound, semaphore, and isolate blocking work; never hold transaction/critical permits across it |
| Supervision utilities | [Tokio-util 0.7.19](https://docs.rs/crate/tokio-util/0.7.19) provides `CancellationToken`, `TaskTracker`, task and time helpers | Token cancellation is cooperative; tracker drop does not abort tasks; observe results separately |
| HTTP adapter | [Axum 0.8.9](https://docs.rs/axum/0.8.9/axum/) supplies routing, extractors and responses over Tokio/Hyper and uses Tower services rather than a separate middleware system | Keep it outer; framework types and extensions never become domain authority |
| Service middleware | [Tower 0.5.3](https://docs.rs/tower/0.5.3/tower/) supplies `Service`/`Layer`, readiness, concurrency limit, load shed, timeout, retry and optional buffer | Layer order changes semantics; buffer/timeout/retry are not admitted around authoritative commands |
| HTTP middleware | [Tower HTTP 0.7.0](https://docs.rs/crate/tower-http/0.7.0) supplies HTTP tracing, body, compression and other middleware on the common HTTP seam | Enable only reviewed features; body/decompression limits and redaction need adversarial tests |
| Graceful HTTP stop | Axum [`with_graceful_shutdown`](https://docs.rs/axum/0.8.9/axum/serve/struct.Serve.html) stops serving after a signal and awaits connection completion | One server future is only ingress quiescence, not worker/transaction/process shutdown correctness |
| Structured tracing | [Tracing 0.1.44](https://docs.rs/crate/tracing/0.1.44) and [tracing-subscriber 0.3.23](https://docs.rs/crate/tracing-subscriber/0.3.23) are current structured diagnostics candidates | Exporter/backend, privacy, retention and cardinality remain unselected |

## Runtime and HTTP counter-candidates

| Candidate | Observed version/source | Current disposition |
| --- | --- | --- |
| Actix Web | [4.15.0](https://docs.rs/crate/actix-web/4.15.0), stable Rust 1.88+, Tokio-compatible server and its own service/middleware family | Credible HTTP counter-spike only; no measured hard gap earns extra vocabulary |
| Poem | [3.1.12](https://docs.rs/crate/poem/3.1.12), broad full-featured HTTP framework; observed optional Tower 0.4 dependency | Counter-candidate; broader surface and compatibility review without a current requirement |
| Hyper | [Hyper 1.x](https://docs.rs/hyper/latest/hyper/) low-level HTTP implementation underlying Axum | Fallback only if Axum blocks a load-bearing protocol requirement |
| Smol | [2.0.2](https://docs.rs/crate/smol/2.0.2), small async runtime; docs suggest `async-compat` for Tokio libraries | Rejected initial runtime because selected database/HTTP candidates are Tokio-native |
| async-std | [1.13.2](https://docs.rs/crate/async-std/1.13.2) currently states it is discontinued in favor of Smol | Rejected |
| Glommio | [0.9.0](https://docs.rs/crate/glommio/0.9.0), Linux/io_uring cooperative thread-per-core runtime | Rejected absent a measured Linux thread-per-core workload |

## Verification candidates

| Candidate | Observed version/source | Evidence boundary |
| --- | --- | --- |
| Tokio test/time | Tokio 1.53.1 supports current-thread/multithread tests and paused virtual time | Useful for deterministic timers and local task behavior; not database/network production proof |
| `tokio-test` | [0.4.5](https://docs.rs/crate/tokio-test/0.4.5) | Focused futures/I/O helpers only; do not duplicate ordinary Tokio tests without value |
| `loom` | [0.7.2](https://docs.rs/loom/0.7.2/loom/) explores instrumented concurrency permutations with state reduction | Intrusive replacement types, invisible uninstrumented operations, large-model combinatorial growth |
| `turmoil` | [0.7.2](https://docs.rs/crate/turmoil/0.7.2) simulates deterministic Tokio-like hosts, time and network faults | Conditional adapter test tool; not PostgreSQL, kernel, orchestrator or production scheduler evidence |
| Proptest/Testcontainers/SQLx tests | Versions and caveats remain in the [persistence ecosystem snapshot](persistence-rust-ecosystem-snapshot-2026-08-27.md) | Combine pure sequences with real PostgreSQL races; no simulator replaces the authoritative adapter test |

## Explicit traps from current documentation

- Dropping a Tokio `JoinHandle` loses the result while work continues. A linter/review rule must reject naked or dropped handles; runtime shutdown still drops outstanding async tasks.
- `JoinSet` drop aborts tasks, while `TaskTracker` drop does not. Substituting one for the other changes failure semantics.
- `CancellationToken::cancel` propagation is not an atomic simultaneous observation across child nodes. A token is a request and wake-up mechanism, not a barrier or cleanup acknowledgement.
- `select!` cancellation safety belongs to the raced future. Queue-backed fair primitives can lose queue position on cancellation; partial I/O helpers can lose progress.
- `spawn_blocking` is for bounded work that finishes. Started blocking tasks cannot be aborted, and shutdown timeout merely stops waiting.
- Tower `LoadShed` rejects when the inner service is not ready; `ConcurrencyLimit` counts the scope determined by layer order; `Buffer` moves work to a spawned task. Composition order must be tested as behavior.
- Axum graceful shutdown covers its server future and connections, not RataHQ's named workers, database ambiguity, durable obligations, telemetry or process exit safety.
- Current versions may change immediately after this snapshot. Recheck version, LTS/patch support, MSRV, owners, advisories, license, features, transitive/native/unsafe code, and compatibility at spike freeze and production acceptance.
