# Measuring consumer concurrency

The [benchmark](../scripts/production-consumer/benchmark-concurrency.py) owns a disposable PostgreSQL container, creates fresh databases and
provisions synthetic credentials and memberships through the application. It never
accepts a live database URL. Install its Python dependencies from
[the script requirements](../scripts/requirements.txt) and build both release binaries with matched compiler,
lockfile and flag settings. Record their SHA256 values and source identities.

Keep builds and heavy checks outside the measurement window. Preserve every
trial, failure and outlier. The harness verifies admission counts, exact replay,
divergent replay refusal, snapshot preflight and process restart for every trial.
It sends no retries. Slow-body overload refusals are reported separately from
timed successful reads. These synthetic loopback measurements have no TLS/edge
and use PostgreSQL on tmpfs; they do not establish deployment capacity.

## Choose and record the workload

| Mode | Conditions | What it measures |
| --- | --- | --- |
| Default finite load | 64 seeds, up to 200 rows/read, normal database maintenance | Bootstrap and growth behavior, including plan/statistics changes. |
| Analyzed populated fixture | Explicit seed count, ANALYZE before warmup, automatic maintenance disabled only on the disposable server | A comparison with controlled initial statistics. |
| Fixed arrival rate | Explicit ordinary cases and requests/s; each request retains its scheduled arrival | Latency under equal offered load, including client backlog. |

At even concurrency the finite mixed case has separate read and write worker
cohorts. Faster reads can finish their cohort earlier, changing the time course
of read pressure. With a growing ledger, a page larger than the initial seed
count also changes response sizes. Set the seed count above the requested page
size to compare full pages, and retain response byte counts. Keep all these
conditions explicit when interpreting or comparing campaigns.

An example populated-fixture comparison from the repository root:

```sh
python3 scripts/production-consumer/benchmark-concurrency.py \
  --before /absolute/before-ratahq-api --after /absolute/after-ratahq-api \
  --stable-statistics --seed-claims 256 --read-limit 64 \
  --repetitions 8 --output saturation.json \
  --build-settings 'record exact compiler, source, lockfile and flags for both builds'
```

Choose an offered rate below both versions' observed saturation for a fixed-load
comparison. Record that rate and the calibration rule before inspecting paced
latencies. For example, after choosing a suitable rate:

```sh
python3 scripts/production-consumer/benchmark-concurrency.py \
  --before /absolute/before-ratahq-api --after /absolute/after-ratahq-api \
  --stable-statistics --seed-claims 256 --read-limit 64 \
  --cases write:8,write:32,mix:8,mix:32 --arrival-rate 60 \
  --repetitions 8 --output paced.json \
  --build-settings 'same recorded build identities as the saturation campaign'
```

Use `paced.per_kind.*.p99_scheduled_ms` for latency from scheduled arrival,
including queue backlog; `per_kind.*.p99_ms` is HTTP through the complete response
body. Report both and `max_start_delay_ms`. Goodput at a fixed offered rate cannot
establish equal saturation capacity. Summarize medians of per-trial percentiles
and paired ratios; retain raw rows and uncertainty rather than pooling requests
or treating a nonsignificant result as equivalence.

## Attribute time before changing the runtime

The [observer](../scripts/production-consumer/profile-concurrency.py) wraps the same fixture and checks on Linux. It adds
50 ms process/thread, cgroup CPU and PostgreSQL wait sampling, plus statement
execution/buffer counters. Missing kernel pressure interfaces are recorded as
null. SQL text, parameters, credentials and response bodies are excluded.
Diagnostic overhead is included and its timings belong to a separate campaign.

To add service subphase events to a profiling binary, build in a separate target
directory so the ordinary comparison binary is preserved:

```sh
cd engine
env -u CARGO_ENCODED_RUSTFLAGS \
  RUSTFLAGS='--cfg ratahq_write_path_profile' \
  CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP=none \
  CARGO_TARGET_DIR=/absolute/separate-profile-target \
  cargo build --release --locked -p ratahq-api
```

The cfg enables timings for preparation, pre-reads, staging, serialization,
history checks, persistence and installation/publication. Ordinary builds
compile these marks out. Compare profiling builds with profiling builds using
identical settings; use ordinary builds for acceptance measurements.

The observer can run an explicitly requested `--analyze-after-writes` intervention
with `--disable-autovacuum` in its disposable database. Its receipt-plan
reproduction uses a separate observer connection and strips all plan conditions
and output expressions. It does not inspect another backend's prepared statement.
Use these diagnostics to test a mechanism, then verify any accepted runtime
change independently with ordinary binaries and the relevant correctness gates.

The same cfg also enables API writer-lock, mutation and Passport fetch/catch-up/
finalization/serialization diagnostics. Future poll wall time, inactive pending
time and first-wake-to-poll delay distinguish execution from waiting. Pending
time includes reactor, network and database delays; it is not PostgreSQL
execution time. An enclosing future can poll a child without that child waking;
the diagnostic retains that case instead of inventing a ready timestamp.

Transaction-boundary diagnostics separate writer connection acquisition, BEGIN,
transaction work and COMMIT. Only the profiling cfg explicitly acquires a pooled
connection and begins a borrowed transaction to expose these boundaries; ordinary
builds keep the original pool-owned transaction path. These diagnostic timings
cannot substitute for ordinary acceptance measurements.

The [root-cause evidence guide](../readiness-evidence/verification-layered-test-evidence/2026-10-24-mixed-write-root-cause/README.md)
also retains an optional native libcurl client and reproduction instructions.
It consumes complete response bodies, blocks internal retries and joins each
successful timed request to sanitized server telemetry by request ID. Its
per-worker connection warmups differ from the Python client campaign, so keep
the campaigns separate. Handler time ends before full network consumption and
is rounded to milliseconds. Compare client and handler tails independently;
subtracting their percentiles does not partition request latency.
