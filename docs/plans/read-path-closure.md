# Read-path remediation closure

## Mode and boundary

PLAN-AND-EXECUTE, authorized by the request to orchestrate completion of the remaining issues. Baseline checkout was clean on main. Provisioning, public wire formats and authority fences are preserved. Changes remain uncommitted; no branches, deployments, or historical evidence edits. Step 13b token/JTI extraction remains conditional and out of scope because current evidence does not justify it. Generic gate source-pin cleanup is not included.

## Contracts and ownership

C1: identical reads under one publication share one terminal fetch outcome, including failures, without serial retries; independent requests still finalize against current authorization. Cancellation must not retain abandoned map entries. No new background fetch tasks or retry policy.
C2: the caller-scope authorization probe must be issued after the main multi-scope fetch, not join an older in-flight fetch.
C3: writer-routed probes preserve store identity, error precedence and bounded pools. Four independent supersession reads on a three-connection pool are bounded queueing, not a deadlock; do not increase capacity or add serialization without evidence.

Native `functions.task` implementation workers could not start: their configured provider returned insufficient-credit errors before making changes. The parent implemented T1–T3 directly in the shared checkout. Fresh `reviewer` workers review the two independent slices read-only; parent owns integration and all build/test/runtime resources. No separate merge or child delegation.

| Task | Owner | Scope | Acceptance | Status |
|---|---|---|---|---|
| T1 | Parent | C1, C2; coalescer/fetch sections and regression tests | Error fan-out, cancellation cleanup, publication/query isolation, fresh caller probe and per-caller authorization | Verified; review clean |
| T2 | Parent | C3; writer routing and PostgreSQL tests; pool docs | Four-probe bounded queueing retained; routed probes progress under serving saturation; normal projection waits | Verified; review findings resolved |
| T3 | Parent | Stale dependency comment and benchmark provenance; architecture docs | Current behavior described accurately; actual before/after SHAs in campaign label | Complete |
| G1 | Parent | Combined verification | Service/API/PostgreSQL regressions; Clippy; formatting; release build and real PostgreSQL smoke | Passed |
| G2 | Parent + read-only reviewers | Focused review and final report | Findings resolved; evidence distinguishes new candidate from historical campaign | Complete |

Dependencies executed: C1/C2 → T1; C3 → T2; T1 + T2 → integrated tests and independent reviews; all code + resolved review findings → final smoke and closure. Parent performed all implementation after worker-provider failure; reviews overlapped verification against the combined checkout.

## Verification

Parent runs focused tests in engine (`cargo test --locked -p ratahq-service`, `cargo test --locked -p ratahq-api --lib passport_concurrency`, plus the PostgreSQL tests selected by T2 with disposable DB). Run `cargo fmt --all -- --check`, then release build with `CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=none`. Exercise `scripts/production-consumer/benchmark-concurrency.py --candidate <release binary> --smoke` against disposable PostgreSQL. New failure behavior needs deterministic store-path regression coverage, not just the prior isolated Tokio probe. Do not claim the historical 56-trial campaign measures this new candidate; smoke is correctness evidence, not a new performance comparison.

## Final disposition — 2026-10-23

All included findings are resolved and verified in the working tree:

- **Shared failures:** replaced success-only `OnceCell::get_or_try_init` with a watch channel carrying the terminal result. Existing waiters share errors instead of starting serial store attempts; later requests can recover through a new attempt.
- **Cancellation and retention:** a leader guard removes its own entry on every exit. Cancellation or panic closes the channel and fails followers without retries; follower cancellation leaves the leader intact. No detached fetch task was introduced.
- **Caller-probe freshness:** the multi-scope caller probe now queries the store directly after the main page, never joining older single-scope work.
- **Writer pool:** preserved the existing three-connection capacity and error precedence. Four independent probes queue within existing bounds; the one-round-trip claim was corrected. The PostgreSQL regression exercises routed pre-reads and snapshot write/readback while every serving connection is occupied, and actively verifies that an ordinary projection cannot borrow writer capacity.
- **Documentation and provenance:** architecture, operations and code comments now describe the actual sharing/dependency/pool behavior. The existing production Tokio dependency is retained, not represented as test-only. The campaign workflow records actual checkout SHAs and explicitly labels widened slow-body deadlines.

## Executed verification

| Check | Observed result |
|---|---|
| `cargo test --locked -p ratahq-service` | 373 passed |
| API library suite (`cargo test --locked -p ratahq-service -p ratahq-api --lib`) | API: 101 passed; combined library suites: 341 passed |
| Real PostgreSQL `writes_and_readback_proceed_while_every_serving_connection_is_held_by_reads` | 1 passed with disposable PostgreSQL; not a skipped DB test |
| `cargo clippy --locked -p ratahq-service -p ratahq-api -p ratahq-store-postgres --all-targets -- -D warnings` | Passed |
| `cargo fmt --all -- --check` | Passed |
| Locked release build of `ratahq-api` | Passed; local `CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=none` workaround |
| Current release `benchmark-concurrency.py --candidate ... --smoke` | `ok:true`; all 7 cases complete and healthy |
| Campaign YAML parse and `bash -n` on every run script | Passed |

The live smoke covered read/write/mix at 8 and 32 workers and slow-body at 32. All admission totals, identical replay, divergent replay 409 and restart checks passed; all snapshot-preflight refusal counts were zero. Slow-body opened 520 sockets, held 32, refused 488 with 503, served all 64 offered reads, and returned readiness 200.

Raw smoke evidence: `/Users/laptopdp/.omp/step13a-recovery-20261022/closure.iznall/candidate-smoke.json`.
Exercised release SHA256: `c0b254937f45920138c12539cb0629cd5635d2351bb6e4ab5e996ff62cbc29cc`.

## Independent review and repairs

| Native agent ID | Outcome |
|---|---|
| `FetchLifecycle`, `WriterRouting` | Implementation dispatch failed before edits due to provider credits; parent completed their scope |
| `FetchReview` | Read-only lifecycle/authorization review: no correctness findings on final code |
| `PoolReview` | Found fixture locking and insufficient polling defects; corrected to lock unrelated `rosters`, expect absent roster, and actively drive the projection. Re-review found no remaining defect |

During verification, the new fixture initially lacked required store-trait delegates, and the new revocation test incorrectly expected 401 rather than the existing 403 `workload_authority_revoked` contract. Both were corrected. The first PostgreSQL fixture locked `journal`, which also blocked snapshot writes; replacing that with unrelated roster reads resolved the test-induced lock failure. Final results above are from corrected code.

The dedicated PostgreSQL verification container was stopped and removed. The smoke harness cleaned up its disposable runtime. No credentials, provisioning state, historical reports, preserved baseline binaries, commits or deployments were changed.

## Evidence boundary

This is local implementation and correctness closure, not a deployment or a fresh performance acceptance campaign. The historical 56-trial CI result measures the earlier merged candidate; it is not claimed for this changed binary. The full workspace/release gate and remote CI campaign were not rerun. No new latency improvement or write-p99 parity is claimed.

Step 13b remains **not implemented / condition not triggered**, rather than an unfinished task in this closure.
