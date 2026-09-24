# Concurrency lane: audit, remedies, measurements

## Verdict

**The lane is healthy; backpressure works end to end.** Overload degrades exactly as
designed: absorb within capacity, shed fast beyond it (measured 35–44 ms p50 for
excess writes across six runs and three pool sizes), and the ledger stays consistent
in every run, including one where the shared host degraded mid-run (sheds stayed
proper 503s, accounting still matched).

Shipped (see [lane.patch](lane.patch), uncommitted at measurement time):

- concurrent claim-submission reads — mechanism proven, production magnitude below
  this host's resolution (see below);
- `REQUEST_TIMEOUT` 90 s → 120 s — the old bound equalled the slowest healthy write
  (15 + 30 + 60); the margin is now pinned by test;
- pool ceiling 8 → 16 — replicated shed elimination (debug 256-way sheds 16 → 0 in
  two runs; release sheds zero everywhere);
- serving-pool pre-warm of 4 — warm wins 7/8 alternating fresh-server pairs,
  first-burst medians 65.9 ms → 42.8 ms;
- test-only capacity knob + an HTTP contention test (2 shed fast, 2 absorb, no
  permit leak).

**No slowdown was observed for any change in any paired trial. No speedup is claimed
beyond the pool-warm pairs.** The host ran at ~50x CPU oversubscription (see
[host.json](host.json)); between-run comparisons are unreliable and only
alternating/paired data carries weight. In particular the write goodput effect of
concurrent reads is directionally supported (mechanism proven, after never worse in
any pair) but its magnitude is unestablished here: the clean 500-request pair tied
37.0 vs 37.2/s.

## What changed

| File | Change |
| --- | --- |
| `engine/ratahq-service/src/persistence.rs` | `join_reads` (`std::pin` + `poll_fn`, no new runtime dep) for the two claim-submission SELECTs and the atomic-write readback probes; sequential error precedence preserved |
| `engine/ratahq-api/src/consumer.rs` | `REQUEST_TIMEOUT` 90 → 120 s with honest bound arithmetic; test-only `with_capacities` knob |
| `engine/ratahq-api/src/consumer/mutation_tests.rs` | HTTP contention test: 4 concurrent exchanges vs 2 write slots |
| `engine/ratahq-api/src/passport_concurrency.rs` | Overlap proof test (250 ms injected latency, ~250 ms total) + fail-closed/retry/precedence test |
| `engine/ratahq-api/src/remediation.rs` | Timeout test pins `REQUEST_TIMEOUT > BODY + LOCK + MUTATION` |
| `engine/ratahq-service/Cargo.toml` | Test-only `time` feature for the overlap test's fail-fast timeout |
| `engine/ratahq-store-postgres/src/lib.rs` | `POOL_MAX_CONNECTIONS` 16; serving pools pre-warm 4 |
| `operations/production-consumer-v1.md` | Request-bound wording updated to 120 s |

## Normal load (sanctioned harness, AB/BA)

`raw/bench_ab_write.json`, write:64, 500 requests × 2 reps (bounded-verification
shape): rep1 before 12.4/s vs after 49.1/s — the before trial is a first-trial
cold outlier; rep2 after 37.2/s vs before 37.0/s — a tie. All 2000 requests 200;
all integrity checks passed.

`raw/bench_ab_read.json`, read:64, 1000 × 2: rep1 before 484.3/s vs after
398.4/s; rep2 after 584.9/s vs before 404.0/s. Split reps: parity within noise.
All 4000 requests 200; all integrity checks passed.

`raw/bench_ab.json` is smoke only and, per repo convention, is not performance
evidence; it is retained for fixture provenance.

## Saturation probes (scratch `laneprobe.py`, kept in /tmp)

Each run: disposable Postgres 16.15 + release/debug binary, 1024-burst, 30–45 s
sustained 256-way writes, read curve 1/16/32/64/256, 400-worker oversubscription,
then replay + accounting verification. All runs consistent.

- Write slots: 400 offered vs 256 slots shed the excess at 35–44 ms p50 with zero
  queueing; finite bursts at or under capacity fully absorbed. Verdict: keep 256
  (lowering only converts slow successes into instant-503s plus retries).
- Pool selection: 32 added PG contention that slowed healthy mid-concurrency reads
  (debug r_64 854 → 936 ms class); 8 shed at the 5 s acquire bound under debug
  256-way saturation (16/2048, twice) and collapsed worst at release 256-way.
  16 ties 8 when healthy and was best at 256-way with zero sheds everywhere.
- One debug-pool16 run degraded mid-run (environmental: 273 pool timeouts, then
  30 s lock sheds); consistency still matched exactly. The rerun was clean.

## Pool pre-warm experiment (`raw/poolwarm.json`)

Eight alternating fresh servers per variant; timed burst is 8 parallel reads as
the first concurrent load. Cold medians 65.9 ms, warm 42.8 ms; warm wins 7/8
pairs (cold samples 92.1, 75.5, 49.9, 41.5, 48.8, 63.4, 74.1, 68.4; warm 35.1,
39.8, 47.2, 47.2, 33.0, 54.0, 45.7, 37.0). Shipped for serving pools only.

## Correctness evidence

- New committed tests: `join_reads` overlap + precedence unit tests,
  `claim_submission_overlaps_its_two_store_reads`,
  `failed_claim_reads_fail_closed_and_retry_cleanly`,
  `small_write_class_sheds_fast_and_absorbs_within_capacity`, strengthened
  `request_timeout_exceeds_the_slowest_healthy_path`.
- Suites at record time: service lib 195, api lib 69, store 39, postgres lib 8,
  service journeys 60, api HTTP suites 42; `clippy --workspace --all-targets
  --all-features -D warnings` and `cargo fmt --check` clean.
- Every live trial passed the harness ledger checks (accounting, exact replay,
  divergent-409).

## Method notes and limits

- macOS loopback + Docker Postgres; closed-loop workers; no coordinated-omission
  correction; debug and release binaries as labelled per file.
- `sample`-based CPU profile during 256-way reads showed serde_json ser/de as the
  dominant server-CPU sink and negligible authorize-path CPU; it cannot show
  mutex/pool wait, so it informed but did not decide the pool choice.
- `RUSTFLAGS`/build: `cargo build --release --bin ratahq-api` (and debug
  equivalent); built without `--locked`, but `engine/Cargo.lock` is byte-identical
  to HEAD (`c64a8ad2…`, same graph as the option-A record), so resolution is
  identical.
- Before SHA-256: `9d249b7d…` (pristine HEAD build). After SHA-256:
  `1d515a59…` (working tree at `lane.patch`).

## Residuals (parked deliberately, not oversights)

1. Per-read cost at extreme concurrency (2–4 s at sustained 256-way) is per-request
   JSON decode/serialize plus radix-cover query cost, not admission, pool, or
   lock. Cutting it means per-read work reduction — a bigger project than lane
   tuning, gated on a concrete SLO.
2. Write goodput decays as sealed snapshots grow (replace-whole every commit).
   Incremental snapshots would break the seal/fence model: research, not a task.
3. Rejected with evidence: RwLock service (read holds already tiny per profile;
   starvation risk), keep-alive (saves ~1 ms localhost handshake vs the documented
   502 race with pooling proxies), optimistic parallel staging (breaks the
   single-writer revision chain).

## Reproduce

Sanctioned A/B (bounded shape used here):

    python3 scripts/production-consumer/benchmark-concurrency.py \
      --before /absolute/pristine --after /absolute/final \
      --output /absolute/results.json \
      --cases "write:64" --requests 500 --repetitions 2

Saturation probes used a scratch driver (same disposable-Postgres + init/migrate/
serve pattern as the harness, plus oversubscription phases and ledger accounting);
it was not committed. `raw/*.json` retain every run's full output.
