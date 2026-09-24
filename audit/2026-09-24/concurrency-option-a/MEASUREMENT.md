# Option A: measured A/B comparison

## Verdict

**Read/write overload isolation improves; a general speedup is not established. A fresh verification run measured lower normal-load throughput in all three repeated cases.** The original campaign's 48,000 and the verification run's 6,000 normal-load requests all returned HTTP 200. Every completed trial passed admission-count, exact-replay and conflicting-replay checks. The two campaigns use different request counts and are reported separately, not pooled.

With 520 stalled-body write connections, the baseline rejected all 256 measured Passport reads across four repetitions (503). Option A completed **236/256 (92.2%)**; **20 hit the benchmark client's one-second timeout** in one repetition. Readiness returned 200 in all eight overload trials. Median sampled peak API RSS fell from **37.32 to 24.10 MiB (35.4%)** in that specific workload. The after variant does more useful work, so these are overload resource observations, not equal-work per-request memory measurements.

Ordinary-load goodput medians moved between **−7.5% and +13.4%**, with substantial run-to-run variation and mixed directions. This does **not** prove a speedup, uniformly lower latency, or statistical performance equivalence. The shared developer host was busy: one in-run load-average sample was **210.8 / 212.0 / 133.1 on eight logical CPUs**. Unrelated VM, Erlang and desktop workloads remained active. No other workload was stopped to improve the result.

## Normal load

Four independent trials per variant per case, 1,000 requests per trial. Values below are medians of trial metrics, not pooled percentiles or significance tests. Before → after. Goodput counts successful responses only. Mixed traffic has equal total read/write counts, split across worker roles.

| Case (kind:workers) | Successful requests/s | Change | p95 ms | p99 ms |
| --- | ---: | ---: | ---: | ---: |
| read:8 | 457.2 → 423.1 | -7.5% | 32.5 → 37.0 | 44.5 → 52.8 |
| read:64 | 474.7 → 494.1 | +4.1% | 209.5 → 178.1 | 243.2 → 204.9 |
| write:8 | 34.8 → 39.4 | +13.4% | 476.8 → 328.5 | 1237.2 → 550.4 |
| write:64 | 38.9 → 36.9 | -5.1% | 2058.7 → 2200.9 | 2332.6 → 2363.5 |
| mix:8 | 56.9 → 60.2 | +5.9% | 282.6 → 264.4 | 566.2 → 424.7 |
| mix:64 | 58.6 → 59.0 | +0.7% | 2003.6 → 2093.1 | 2356.9 → 2346.4 |

Resource observations cover the API process only, excluding PostgreSQL and the driver. CPU is cumulative process CPU-seconds during each 1,000-request phase. RSS is sampled every 200 ms plus phase boundaries; peaks between samples may be missed. Each cell is the median of four trials.

| Case | CPU seconds before → after | Sampled peak RSS MiB before → after |
| --- | ---: | ---: |
| read:8 | 1.385 → 1.415 | 14.76 → 14.96 |
| read:64 | 1.375 → 1.390 | 17.88 → 18.32 |
| write:8 | 6.545 → 5.745 | 11.35 → 11.52 |
| write:64 | 6.565 → 6.505 | 14.78 → 13.09 |
| mix:8 | 5.000 → 4.915 | 20.02 → 20.45 |
| mix:64 | 4.635 → 4.850 | 38.99 → 37.10 |

Raw trial ranges and paired changes are in [summary.json](summary.json). For example, baseline write:8 goodput ranged from 20.6 to 47.8 requests/s; the after range was 33.3 to 52.9. Read:8 paired changes ranged from −24.3% to +19.2%. Reporting only favorable medians would conceal this uncertainty.

## Overload experiment

- Open 520 POST connections with valid command headers and declared 4,096-byte JSON bodies, but send no body. Then issue 64 concurrent authenticated Passport GETs with a one-second client timeout.
- Every baseline trial retained exactly 512 pending write bodies; every after trial retained exactly 256. Excess writes were shed. This validates that the fixture exercised admission rather than malformed-header rejection.
- Before: 0, 0, 0, 0 reads succeeded. After: 64, 64, 44, 64 succeeded. No after read returned 503; the 20 non-successes were client timeouts. All timings and status distributions are retained in the raw results.
- Each overload trial finished in under 1.5 seconds, before the 15-second body deadline could free blocked capacity. Sockets were closed afterward; ledger verification confirmed no additional admissions.
- This is a targeted overload shape, not a general availability SLO. Fast 503 responses are not compared against successful projections as a latency win. Connection-header flooding and disconnect recovery are covered by regression tests, not timed here.

## Build and environment

- Before: commit `280b20fda4241748ee6fc9dc005e5d4fa1974103`.
- After: Option A engine changes, uncommitted during measurement and subsequently committed as `f366396`, recorded in [refactor.patch](refactor.patch), SHA-256 `e1b81ced7d4e9ddf3681181cc48dcc0cfa393cb7cb5893a998692914706eef20`. This engine diff was rechecked after measurement. The patch records tracked engine changes sufficient for release builds; the added test-only modules are included in the commit, not this recorded patch.
- Both: `cargo build --release --locked -p ratahq-api`; rustc 1.97.1 (8bab26f4f 2026-07-14); identical Cargo.lock SHA-256 `c64a8ad209c0801f5f88e66c75577e0dda67b11903a9763a1d768e293879957b`.
- Baseline used an isolated Cargo target directory. Sharing a target directory initially reused the wrong executable; that artifact was rejected before any trials. The harness refuses identical before/after hashes.
- Before executable SHA-256: `b5e732f735d8a5e7dea40bbcc8cf60c7850b7ac1e4fa5374e2bc7ca4a41f24a7`.
- After executable SHA-256: `4a09d1d409c25792b1c2feabdd9494e1cb50b349f31385ec9506578d30a877e7`.
- Apple M1 Pro, eight logical CPUs, 16 GiB RAM, macOS 27 arm64. Docker VM: eight CPUs, 8,319,770,624 bytes memory. [Host sample](host.json).
- PostgreSQL 16.15 Alpine, disposable loopback-only container, tmpfs database storage; exact image ID recorded in results. Ordinary PostgreSQL transactional behavior retained; tmpfs is not representative production disk durability or I/O latency.
- Direct loopback HTTP/1.1, without TLS, proxy, BFF or network delay. No automatic client retries. API and load generator share the host. Closed-loop workers: not an open-loop saturation/SLO benchmark, and no coordinated-omission correction.

## Method and correctness checks

Each trial starts a fresh database and API process, using the same synthetic offline-init fixture within its invocation, least-privilege runtime role and shared token outside timing. Seed 64 valid typed claims and run 32 warmup reads. Read, write and 50:50 mixed cases use eight or 64 workers; unique writes have equal-size bodies and deterministic receipt/idempotency keys. Worker startup is synchronized; latency covers HTTP dispatch through complete response-body reading. Trial order is AB, BA, AB, BA for each case. Setup, migrations, authentication, seeding and verification are outside timing.

After every trial, scan all Passport pages, reject duplicate claim IDs/cursors, and require exact equality between visible claims, active counts and seeds plus successful writes. Replay the saved seed command and require byte-identical output; change its meaning under the same key and require 409. These checks test this workload's integrity; they are not a formal proof of the whole system.

There are **56 compared trials: 48 normal-load trials and eight overload trials**. The first invocation was deliberately interrupted before its execution-tool time budget; [results-part1.json](results-part1.json) honestly retains that interrupted invocation status and all 25 completed trials. Its lone write:64 baseline trial has no completed partner and is excluded, not overwritten. The full write:64 case and remaining cases were rerun in [results-part2.json](results-part2.json), which completed successfully. Each compared case thus has exactly four complete before/after pairs. Fixture keys/timestamps differ between invocations, not between variants within a compared case. Smoke-test data is separate and excluded from summaries.

## Fresh verification run

A separate rerun verified the current engine diff against `refactor.patch`, the Cargo.lock hash,
and both executable hashes before execution. The harness self-tests passed. The original
56-trial summary was also independently recomputed from raw responses: successful counts,
goodput medians and integrity checks matched. No application code was changed for this rerun.

[verification-results.json](verification-results.json) records 16 completed trials, using two
AB/BA repetitions per variant and 500 requests per normal-load trial. All **6,000/6,000**
normal requests succeeded; all integrity checks passed. [verification-summary.json](verification-summary.json)
contains independently checked raw counts, median trial metrics and status distributions.
The API CPU/RSS sampler reported no sampling errors.

| Case (kind:workers) | Successful requests/s before → after | Change | p95 ms before → after | p99 ms before → after |
| --- | ---: | ---: | ---: | ---: |
| read:8 | 475.4 → 396.8 | -16.5% | 28.0 → 46.4 | 38.1 → 79.4 |
| write:64 | 48.1 → 45.9 | -4.6% | 1532.7 → 1816.3 | 1568.8 → 1875.1 |
| mix:64 | 77.7 → 72.0 | -7.3% | 1466.9 → 1625.7 | 1486.5 → 1667.4 |

Under the same 520 stalled-body POST overload, baseline reads succeeded **0/128** (all 503),
versus **128/128** after (all 200). Pending writes were exactly 512 before and 256 after;
readiness returned 200 throughout. Median sampled peak API RSS was **36.91 → 23.45 MiB**.
As in the original campaign, this is not an equal-useful-work latency or memory comparison.

The shared host's in-run load average was **8.69 / 53.16 / 113.19** on eight logical CPUs
([verification-host.json](verification-host.json)). This run was not CPU-isolated. Two
repetitions and short closed-loop phases cannot establish statistical regression size or
production SLOs, but the measured regressions must not be dismissed or presented as a speedup.
The defensible outcome is **better overload isolation with a normal-load performance regression
risk requiring profiling and longer controlled trials**, not a universal improvement.

Reproduce this bounded verification batch by adding `--requests 500 --repetitions 2
--cases read:8,write:64,mix:64,slow-body:64` to the invocation below and selecting a new output path.

## Reproduce

Use [benchmark-concurrency.py](../../../scripts/production-consumer/benchmark-concurrency.py) with two compatible release binaries built into **separate target directories**. Requirements: Docker, Python cryptography, ps, and the repository's existing stress helper. The harness creates and removes only its own labeled containers and synthetic fixtures; it never accepts a deployment database URL.

    python3 -B scripts/production-consumer/benchmark-concurrency.py \
      --before /absolute/path/to/baseline --after /absolute/path/to/current \
      --output /absolute/path/to/results.json \
      --requests 1000 --repetitions 4 --workers 8,64 \
      --build-settings 'record source revisions, compiler, flags and lockfile hash'

The default suite includes the overload case. For a bounded batch use `--cases write:64,mix:8,mix:64,slow-body:64`. Completed trials are checkpointed after each run. `--self-test` checks parsers and summary arithmetic; `--smoke` validates live fixture setup with reduced counts. Do not interpret smoke results as performance evidence.

Before committing, the harness's synthetic database passwords were changed from fixed fixture
values to per-invocation generated values, with structured URL construction, to satisfy the
release secret-hygiene gate. This changes setup only, not the measured workloads or application
binaries. The raw results retain their original harness hashes. Eight additional live smoke
trials passed with the hardened setup; they are not included in the performance summaries.

A dedicated quiet host, longer steady-state runs, larger seeded ledgers and predetermined equivalence thresholds are required before making a release performance claim. Safety/isolation benefits are supported by the measurements; normal-load regressions require investigation before calling this a performance optimization.
