# HTTP/PostgreSQL load and restart follow-up — 2026-09-28

Current candidate: the system-sweep working tree on `d4bbcc3`. Native macOS release API,
disposable PostgreSQL 18.6 in Docker, direct loopback HTTP. Credentials and databases
are synthetic and removed after each run. No deployed host was contacted.

## Results

All 6,128 measured requests succeeded across eight trials. Each trial verified exact
retry bytes, divergent retry refusal, complete pagination/admission counts, snapshot
capacity, and the same results after a graceful process restart using the already
issued bearer token. Seed, warmup, and verification traffic is additional.

| Case | Repeat | Requests | Successful/s | Read p95 ms | Write p95 ms | Sampled RSS MiB | Ready after restart ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| read | 1 | 1000/1000 | 294.5 | 167.6 | — | 17.1 | 845 |
| read | 2 | 1000/1000 | 287.7 | 191.7 | — | 16.1 | 723 |
| write | 1 | 1000/1000 | 47.0 | — | 963.7 | 12.3 | 975 |
| write | 2 | 1000/1000 | 38.0 | — | 1316.9 | 12.3 | 834 |
| mix | 1 | 1000/1000 | 58.4 | 1167.5 | 698.4 | 28.9 | 1568 |
| mix | 2 | 1000/1000 | 47.6 | 1412.0 | 1301.7 | 27.7 | 972 |
| slow-body | 1 | 64/64 | 176.5 | 260.6 | — | 15.7 | 826 |
| slow-body | 2 | 64/64 | 200.7 | 223.0 | — | 16.0 | 732 |

Each slow-body trial opened 520 incomplete POST requests: exactly 32 held write
slots and 488 returned 503. All 64 reads over 32 workers succeeded while those
writers were held; readiness stayed 200. The old harness incorrectly required at
least 256 pending sockets and did not enforce successful reads/readiness.

## Snapshot upgrade preflight

`scripts/production-consumer/snapshot-capacity-preflight.sql` uses a read-only
PostgreSQL transaction with 15-second statement and 2-second lock timeouts. It
outputs only aggregate encoded/payload sizes and refusal counts. Envelopes above
8 MiB are counted without parsing their payload. Format 8 and the six base64
components are checked for sizing; this does not authenticate their signatures.

All trial snapshots fit: at most 21,817 encoded bytes and 15,543 authority bytes.
The separate disposable-PostgreSQL regression proves exact ordinary/hard boundary
behavior (4,194,304 and 6,288,381 bytes, plus one byte each), oversized unparseable
envelopes, malformed JSON/base64, wrong/missing format components, empty databases,
and refusal of a mutation inside the preflight transaction. The query tests and
harness helper checks are wired into the production-consumer CI job.

## Reproduction and evidence

```sh
cargo build --manifest-path engine/Cargo.toml --locked --release -p ratahq-api
python3 scripts/production-consumer/benchmark-concurrency.py \
  --candidate "$PWD/engine/target/release/ratahq-api" \
  --output /tmp/http-postgres-load.json --requests 1000 --repetitions 2 \
  --cases read:32,write:32,mix:32,slow-body:32
python3 scripts/production-consumer/test_snapshot_capacity_preflight.py
```

Raw observations, per-request latency, platform, binary and harness hashes:
[`http-postgres-load.json`](http-postgres-load.json).
Boundary-test outcome: [`snapshot-preflight-tests.txt`](snapshot-preflight-tests.txt).

## Scope

This is a correctness/recovery regression with latency observations. No production
latency SLO is asserted. Mixed-load reads reached 1.17–1.41 seconds p95 in this run.
The separate development stress gate applies its 1-second read threshold to the
dedicated read phase; that phase here stayed below 192 ms p95. Neither proves
deployed latency. RSS is sampled API-process RSS, excluding PostgreSQL and edge,
without a cgroup limit; it is not the earlier 512 MiB constrained capacity fixture.

This workload grows durable contributions, not a near-capacity authority snapshot.
The previous constrained snapshot ramp covers that distinct dimension. These
results do not establish their worst-case combination, abrupt crash recovery, TLS
behavior, a real encrypted-backup restore, or deployed snapshot compatibility.
The target host must still run the preflight and exact-candidate admission checks.

## Mixed-load baseline comparison

The first two-repeat AB/BA comparison had baseline read p95 911–967 ms versus
candidate 1,019–1,416 ms. To investigate that apparent regression, the harness
now records existing work-duration histogram deltas outside timed traffic. A
second four-repeat AB/BA comparison used the same binary hashes and fixture.
All 12,000 measured requests across the two comparisons succeeded, and every
comparison trial also passed the same graceful-restart and durable-result checks.

| Variant | Repeat | Successful/s | Read p95 ms | API CPU seconds | Mean mutation ms | Mean service-lock wait ms |
|---|---:|---:|---:|---:|---:|---:|
| before | 1 | 56.4 | 1558.7 | 3.19 | 29.08 | 295.53 |
| after | 1 | 69.7 | 924.0 | 3.03 | 22.94 | 233.50 |
| after | 2 | 72.0 | 946.1 | 3.03 | 22.24 | 223.74 |
| before | 2 | 87.7 | 714.3 | 3.03 | 18.47 | 186.36 |
| before | 3 | 86.4 | 696.1 | 3.02 | 17.66 | 179.48 |
| after | 3 | 99.4 | 641.5 | 2.85 | 16.50 | 166.85 |
| after | 4 | 90.2 | 669.7 | 3.03 | 18.00 | 185.59 |
| before | 4 | 86.0 | 750.8 | 3.11 | 19.09 | 195.19 |

The second comparison showed substantial overlap and time/order drift: baseline
read p95 696–1,559 ms versus candidate 642–946 ms. Median per-trial goodput was
86.2/s baseline and 81.1/s candidate; median per-trial read p95 was 732.6 versus
796.8 ms. Those medians do not establish an improvement or prove equivalence.
Both binaries spent roughly 3 CPU seconds per 1,000 requests, while measured
mean lock waits were 167–296 ms and owned mutations 16.5–29.1 ms. The observations
are consistent with serialized-write contention and a variable shared environment,
but they do not isolate a causal PostgreSQL/host bottleneck or establish a stable
latency regression from this patch. No speculative serving-code change was made.

Latency admission remains a controlled deployment exercise. The unchanged base
also exceeds one second in this mixed case; correctness passes must not be read
as an unconditional mixed-load performance pass.

Raw comparisons: [`http-postgres-mixed-ab.json`](http-postgres-mixed-ab.json) and
[`http-postgres-mixed-profile.json`](http-postgres-mixed-profile.json). Baseline is
`git archive d4bbcc3bf8e165d1733d8c2eba48a85223083227 engine`, compiled with the
same Rust 1.97.1 release settings in a temporary directory. Workspace package
artifacts were cleaned before building; the candidate binary was unchanged.
Historical harness sources are retained as `benchmark-harness-initial.py` and
`benchmark-harness-profile.py` for their recorded hashes (archive copies, not
standalone entrypoints). The final harness also fixes the default slow-body
worker metadata to 32 and rejects contradictory slow-body case arguments.

Final default-case smoke: all 448 measured requests and seven restart checks passed at 8/32 workers (`http-postgres-final-smoke.json`). After that run, only a comment was corrected to describe the exact coverage: admission totals and one seeded exact retry, not every operation result. Source/harness hashes are checked in `verification.json`.
