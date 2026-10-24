# Write-performance attribution — 2026-10-24

Local execution on the managed Linux machine followed the committed protocols.
Every experiment and interrupted attempt is retained. The original macOS and
earlier Linux records remain unchanged; these campaigns have separate settings
and their timings are not pooled.

## What changed

The benchmark now supports fixed arrival rates with backlog-included latency,
explicit seed/page sizes, fixture ANALYZE with disposable maintenance control,
and response byte counts. An optional Linux/PostgreSQL observer records process,
thread, cgroup and statement/buffer diagnostics. The opt-in Rust cfg records real
write subphases and compiles out of ordinary builds. Collector and backlog tests
run in CI; benchmarks remain opt-in. The writer pool remains three connections
and its production query-planning policy is unchanged.

## Demonstrated mechanisms and qualifications

- In four controlled within-trial experiments, ANALYZE reduced disposition-query
  buffer touches per call from about 613–627 to 9–10 while the ledger grew.
  Receipt/id SELECT-class touches fell from about 153–156 to 2–3. This establishes
  a statistics effect on actual application statement work.
- An exact receipt SELECT prepared on a separate observer connection retained
  operations_by_id before ANALYZE and used operations_pkey afterward. This is a
  reproduction of the cached-plan mechanism, not inspection of another backend's
  actual prepared statement. Conditions, outputs and bindings were stripped.
- The initial mixed fixture has separate read and write cohorts at 8/32 workers.
  Candidate read cohorts finished in about one second; baseline cohorts continued
  for 12–18 seconds. With a 200-row limit and only 64 initial claims, read pages
  also grow differently as writes progress. These finite-load results are real,
  but do not isolate equal-offered-load latency or constant response work.
- Staging averaged about 0.14 ms and installation/publication about 0.01 ms in
  release profiles. Most mutation wall time was in database pre-reads/history/
  persistence, including pool, wire and execution delays. Cumulative SQL times
  can overlap and are not a wall-time partition.
- A fourth writer connection did not improve the later analyzed comparison:
  write goodput −0.04%, mixed goodput −0.49%, with median write p99 +3.36% and
  +1.27%. Its earlier apparent gains were confounded by statement-work changes.
  The resource increase was rejected.
- The writer-wide custom-plan policy was not accepted: its incomplete experiment
  showed lower buffer work but slower journal/projection execution and worse
  end-to-end writes in completed candidate trials. Planning and execution costs
  were not separately timed. Five trials completed; a subsequent execution group
  was killed by SIGKILL. The cause was not established and kernel OOM counters
  were zero. Preserve that incomplete run; do not count it as a full campaign.

The original individual macOS pauses cannot be assigned a cause from these Linux
experiments. Cold tiny-ledger planning behavior is a distinct operational finding;
normalizing the warm fixture is a measurement repair, not an application fix for
all cold-start behavior. The conditional token/JTI extraction remains untriggered.

## Final comparison conditions

Both ordinary binaries use Linux x86_64 Rust/Cargo 1.97.1, release/locked,
build-override strip=none, no injected Rust flags. The reconstructed original
baseline qualifies its production build graph, not a complete historical tree or
baseline test suite. Baseline SHA256 is f074ef9e65c039276b9beb7bf6b106b5bf4563c2cc06c605f63ae6b56085fa7a;
candidate SHA256 is 20511ed982f6bcef83102ebf5b679cebe28e9e65c67df151c6266d69b38f75d3.

Each fresh PostgreSQL 18.6 Alpine database has 256 genuine fixture claims, then
ANALYZE and 32 warmup reads. Automatic maintenance is disabled only on this
disposable server. Both request 64-row read pages with enough admitted data to
fill the same page/cursor. Verification still traverses every admitted claim.
The 256-row receipt-plan check used operations_pkey before and after growth.
All source, compiler, binary and harness identities are retained. The managed cgroup allowed four CPUs and 16 GiB. Exact sign tests treat trial pairs as units and assume independent pair signs; shared-host temporal dependence limits inference. The original three primary concerns are distinguished from additional exploratory comparisons.

No builds or heavy checks ran alongside timing. Before these final campaigns,
only this task's Rust build outputs received POSIX_FADV_DONTNEED to relieve file
cache pressure; no files were deleted. An interrupted owned database container
was removed only after its ownership label was checked. Subsequent campaigns
used a detached supervisor with durable commands and exit statuses.

The first final campaign has eight alternating AB/BA pairs of all seven cases,
1,000 ordinary requests and 64 slow-body reads. The second has eight pairs of
write/mix at 8/32 workers and 1,000 requests per trial. Its common rate was set
prospectively to 75% of the lowest paired-case median saturation goodput, capped
at 80 and rounded down to five: the selected rate is 80 total requests/s.
Mixed offered load is therefore 40 reads plus 40 writes/s. The calibration was
saved before paced measurements. Both variants use the same arrival schedule;
late requests are retained and scheduled latency includes backlog.



## Saturation results

All 112 trials completed; **97,024/97,024 timed requests succeeded**. Sixteen slow-body trials additionally held 32 writes and observed 488 expected overload refusals each; those refusals are outside the timed-read success count. Every admission, exact replay, divergent replay, restart and snapshot-preflight check passed.

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/8 | 648.884 → 1274.110 (+96.35%) | 26.487 → 11.384 (-57.02%) | — |
| read/32 | 669.529 → 1803.638 (+169.39%) | 94.568 → 30.294 (-67.97%) | — |
| write/8 | 134.922 → 138.775 (+2.86%) | — | 79.327 → 69.100 (-12.89%) |
| write/32 | 134.432 → 136.405 (+1.47%) | — | 291.893 → 252.439 (-13.52%) |
| mix/8 | 212.559 → 249.172 (+17.22%) | 84.331 → 11.034 (-86.92%) | 48.777 → 67.806 (+39.01%) |
| mix/32 | 212.163 → 257.043 (+21.15%) | 301.417 → 20.758 (-93.11%) | 179.791 → 338.567 (+88.31%) |
| slow-body/32 | 389.587 → 1158.036 (+197.25%) | 152.872 → 26.562 (-82.62%) | — |

[Every saturation pair/trial](write-warm-saturation-summary.md) · [machine-readable summary](write-warm-saturation-summary.json) · [complete raw data](write-warm-saturation.json.gz).

The write-only median goodput losses do not reproduce in this warm normalized workload: medians improve 2.86% and 1.47%. One write/8 pair still loses 3.19%; the paired range is −3.19% to +5.03%. Its signs against the −3% margin are seven better/one worse, two-sided p=0.0703125: this does **not** establish equivalence. Write/32 pairs range −0.86% to +7.04%, with all eight above the −3% margin (p=0.0078125). These results belong to this analyzed/fixed-page workload, not the old cold fixture.

**The saturated mixed-write tail is a repeatable remaining regression.** Write p99 rises 39.01% at 8 workers and 88.31% at 32. All eight pairs exceed the +5% investigation margin at each level (two-sided p=0.0078125). The mix/8 result is an original primary concern; it survives a Bonferroni threshold of 0.05/3 across the three original primary concerns. Mix/32 remains an additional reported concern. Higher total goodput and much faster reads do not waive these write-tail losses.

## Equal offered load: 80 total requests/s

All 64 trials completed; **64,000/64,000 timed requests succeeded** with all correctness checks. The calibration input minimum was 134.431603 successful requests/s; the prospective rule selected the capped rate of 80. [Saved calibration](write-paced-calibration.json). Goodput stays near 80 because the client fixes offered load; that does not establish saturation equivalence.

| Case | Scheduled read p99 ms before → after | Scheduled write p99 ms before → after | Write pairs above/below +5% | Two-sided p |
| --- | ---: | ---: | ---: | ---: |
| write/8 | — | 14.050 → 13.220 (-5.91%) | 3/5 | 0.7265625 |
| write/32 | — | 11.648 → 12.305 (+5.64%) | 4/4 | 1 |
| mix/8 | 6.667 → 6.450 (-3.26%) | 12.780 → 11.612 (-9.14%) | 2/6 | 0.2890625 |
| mix/32 | 7.238 → 6.640 (-8.26%) | 12.761 → 13.362 (+4.70%) | 3/5 | 0.7265625 |

These are medians of per-trial scheduled-arrival p99, including backlog. No case shows a consistent directional +5% breach across its paired trials at this offered rate. This is not an equivalence claim: write/32 median scheduled p99 worsens 5.64%, mixed/32 worsens 4.70%, and several individual pairs worsen. [Every paced pair/trial, HTTP percentiles and scheduling delays](write-warm-paced-summary.md) · [raw data](write-warm-paced.json.gz). The fixed-rate point does not erase the saturated finite-burst regression.

## Extrema and retained losses

All pair values, every per-trial p50/p95/p99, and ranges are in the linked summaries. The [margin/extrema accounting](final-margin-and-extrema-accounting.json) additionally retains every case/variant maximum single request, maximum trial p99 and its repetition, minimum p99, response byte range and maximum paced start delay. No outlier was removed.

| Saturation case | Maximum trial read p99 ms before / after | Maximum trial write p99 ms before / after |
| --- | ---: | ---: |
| read/8 | 59.158 / 12.442 | — |
| read/32 | 101.489 / 33.019 | — |
| write/8 | — | 85.033 / 94.840 |
| write/32 | — | 329.821 / 343.303 |
| mix/8 | 100.652 / 11.719 | 63.390 / 75.286 |
| mix/32 | 346.311 / 21.839 | 196.963 / 347.966 |
| slow-body/32 | 161.348 / 40.451 | — |

## Scheduling intervention and unresolved cause

A separate ordinary prototype added one cooperative yield after publication catch-up settled and before fresh final authorization/time sampling. The earlier placement was built but not measured; its review and identity are retained. All 32 exploratory trials/32,000 requests of the settled-placement prototype passed correctness, but the prototype failed its predeclared performance criteria:

| Case | Goodput before → after | Read p99 ms before → after | Write p99 ms before → after |
| --- | ---: | ---: | ---: |
| read/8 | 1234.765 → 1184.597 (-4.06%) | 11.804 → 11.633 (-1.44%) | — |
| read/32 | 1790.568 → 1722.022 (-3.83%) | 30.169 → 33.488 (+11.00%) | — |
| mix/8 | 236.835 → 236.020 (-0.34%) | 11.701 → 12.593 (+7.63%) | 72.415 → 74.276 (+2.57%) |
| mix/32 | 250.163 → 245.948 (-1.69%) | 25.038 → 23.806 (-4.92%) | 354.190 → 326.010 (-7.96%) |

Read-only goodput fell 4.06%/3.83%, read/32 p99 increased 11.00%, mixed/8 write p99 increased 2.57%, and mixed/32 improved only 7.96%. The prototype was rejected; no scheduling/runtime fix is proposed. [Every pair/trial](write-read-yield-experiment-summary.md). The normal engine/target/release binary was rebuilt and restored to the exact measured ordinary SHA256 20511e, matching the retained immutable copy.

The saturated write-tail effect is now measured repeatably, but its exact runtime cost is **not causally resolved**. Current measurements distinguish normalized throughput from the finite read burst and from equal offered load; they do not separately identify read decode/serialization CPU, executor-ready delay, and database/pool await delay during that burst. The simple yield did not satisfy the read-preservation and write-improvement criteria. A broader runtime change would need direct attribution and independent ordinary acceptance evidence. The original macOS individual pauses remain unattributed. No blanket no-regression or performance-debt closure claim is made.

## Complete campaign and attempt accounting

| Report | Registered / completed trials | Successful timed requests in completed trials | Outcome |
| --- | ---: | ---: | --- |
| [write-attribution-diagnostic.json.gz](write-attribution-diagnostic.json.gz) | 1 / 0 | 0 | failed instrumentation prerequisite |
| [write-attribution-diagnostic-supported.json.gz](write-attribution-diagnostic-supported.json.gz) | 16 / 16 | 32,000 | complete |
| [write-attribution-subphases.json.gz](write-attribution-subphases.json.gz) | 16 / 16 | 32,000 | complete |
| [write-attribution-pool4.json.gz](write-attribution-pool4.json.gz) | 16 / 16 | 32,000 | complete |
| [write-statistics-intervention.json.gz](write-statistics-intervention.json.gz) | 4 / 4 | 8,000 | complete |
| [write-custom-plan-comparison.json.gz](write-custom-plan-comparison.json.gz) | 6 / 5 | 10,000 | interrupted; in-flight request count unknown |
| [write-receipt-plan-reproduction.json.gz](write-receipt-plan-reproduction.json.gz) | 1 / 1 | 2,000 | complete |
| [write-stable-pool-comparison.json.gz](write-stable-pool-comparison.json.gz) | 16 / 16 | 32,000 | complete |
| [write-warm-plan-validation.json.gz](write-warm-plan-validation.json.gz) | 1 / 1 | 2,000 | complete |
| [write-warm-saturation.json.gz](write-warm-saturation.json.gz) | 112 / 112 | 97,024 | complete |
| [write-warm-paced.json.gz](write-warm-paced.json.gz) | 64 / 64 | 64,000 | complete |
| [write-read-yield-experiment.json.gz](write-read-yield-experiment.json.gz) | 32 / 32 | 32,000 | complete |

Across separate diagnostic and final campaigns there are **283 completed trials and 343,024 successful timed requests**. This is a correctness count, not pooled timing analysis. The initial missing-PSI attempt stopped before releasing timed workers. The killed custom-plan attempt retains five complete trials and one incomplete registration; its partial in-flight samples were not durably checkpointed and are not counted as successful trials. No individual trial was selectively retried.

The initial external-only observer lacked its own launch-hash field; its exact original observer file is not attested. Its core harness hash and all raw data are retained. Every subsequent recorded observer/core digest resolves to an archived Git source snapshot. This limitation is distinct from the verified binary identities. Missing pressure counters are null, not zero. The first external campaign used the host cryptography 50 in setup; subsequent campaigns used the declared virtual environment with cryptography 49 and psycopg 3.2.12. Both variants within each campaign shared the same client environment; environments/timings are not pooled.

## Validation and delivery boundaries

Release builds of baseline/current profiles, ordinary current, and the rejected prototypes completed with retained logs; affected service Clippy and formatting checks passed. Current Python dependency/import checks, benchmark backlog helpers and all four collector/CLI/redaction tests passed. The profiler cfg executed real API writes; ordinary binaries ran the final campaigns. Earlier unrelated workspace/SDK checks were not repeated solely to duplicate their evidence. No runtime credential fixture, response body, SQL parameter or raw plan condition is included.

[Actual CI observation](write-ci-observation.json): code head 1413aba Verification 40048727345 was queued at 2026-10-24 02:12:27 UTC. Older fdeab6d Verification 40034740213 passed all 10 jobs; that result is not substituted for the new code head. Final publication status belongs to PR11 metadata. No merge, release or deployment occurred. Deployment target/access, signed image, admission/operational evidence and production-capacity verification remain the previously recorded prerequisites.

| Classification | Disposition |
| --- | --- |
| Closed locally | Reproducible measurement controls, real write attribution, source/binary identities, fixed-page and equal-arrival comparisons, retained attempts and checksums. |
| Reproduced | Saturated mixed-write p99 increases at8/32; every pair exceeds the5% investigation margin. |
| Explained | Statistics-dependent query work, cached receipt-index choice, finite cohort/read-volume confounding. |
| Unresolved | Exact runtime cause/remedy for saturated mixed-write tails and causes of historical individual macOS pauses. |
| Rejected | Fourth writer connection, writer-wide custom planning and single read-completion yield; no supported runtime optimization retained. |
| Not established | Performance equivalence, representative production capacity or deployed-environment readiness. |
