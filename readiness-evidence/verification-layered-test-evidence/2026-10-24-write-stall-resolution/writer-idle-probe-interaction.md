# Writer idle-probe interaction — 2026-10-24

Two async workers with the shared-compute/batching prototype failed the
prespecified diagnostic: mutation time during reads changed +5.62% / -6.92%
at 8/32. All eight trials remain. No worker-count policy is adopted.

SQLx 0.9.0 unconditionally pings on pool release, including draining pending
results and rollback after cancellation (pool/connection.rs:314), then its
default test_before_acquire pings again on idle checkout (pool/inner.rs:473).
PgConnection::ping sends a protocol Sync and waits for ReadyForQuery; this
round trip does not appear as an SQL statement in pg_stat_statements.

Test the atomic-batch a26579d implementation plus a writer-only hot-reuse
policy: disable the unconditional checkout test, with before_acquire explicitly
pinging when metadata.idle_for >=1 second. Recently released writer connections
reuse their successful return-time validation. Leave SQLx's mandatory return
ping/rollback drain, pool bounds, acquire deadline, session bounds, serving
pool and migration pool unchanged. A connection can die after either form of
validation; existing pre-commit/ambiguous-commit error classification must
remain fail-closed. This adds no command retry or SQLx patch.

Before timing run the entire real PostgreSQL suite, adding cases for killed
recent/idle writer sessions and cancelled writer queries retaining their pool
capacity until server completion. Run affected Clippy/format/build checks.
Shared-read correctness and prior atomic-batch semantic coverage still apply;
repeat runtime tests affected by any new code. Freeze both ordinary/profile
executables before timing.

First two AB/BA profile pairs write8/mix8/mix32 against frozen batch5f56;
1000 requests, analyzed256seed/fixed64 pages, native fullbody, full stall
observer, default4 async workers/cadence61/compute2, same quota and affinity.
Proceed only with >=10% lower median per-trial mean mutation duration during
reads at BOTH mixed levels. Capture checkout/acquire and poll changes.

Ordinary gates remain four current c864 pairs read8/32,write32,mix8/32
(>=10% mixed-write p99 improvement; goodput>=-3%,read p99<=+5%), eight original
f074 mixed pairs (write p99<=+5%, goodput>=-3%,read p99<=+5%), then eight fresh
all-seven-case pairs against current. No builds/heavy analyses during timing.
Preserve every trial, failure and outlier. Earlier rejected prototypes retain
their outcomes; this interaction needs its own acceptance. Revert failed new
production policy changes.
