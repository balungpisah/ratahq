# Mixed-write root cause protocol — 2026-10-24

Status: declared before the new diagnostic measurements. Earlier evidence is immutable.

Question: why does the analyzed, fixed-page candidate retain worse saturated mixed-write
p99 despite better reads, throughput and comparable quiet-period writes?

An existing, separately instrumented 64-seed run suggests amplification during the
short candidate read cohort. That observation does not identify its runtime cause
and does not substitute for the final 256-seed conditions.

1. Preserve ordinary baseline f074ef9e and candidate 20511ed9 binaries. Keep compiler,
   lockfile, release flags, seed count 256, read limit 64, ANALYZE and disposable
   automatic-maintenance controls matched. Do not build during timed campaigns.
2. Add opt-in API diagnostics under the existing profiling cfg: writer-lock wait,
   mutation execution, Passport fetch/catch-up/finalization/serialization; record
   future poll wall time, inactive pending time and first-wake-to-poll delay.
   These counters contain only static labels, numeric trace IDs and timings.
   Pending time includes I/O/reactor delays: do not label it PostgreSQL execution.
   A task can be polled by an enclosing future without its child waking; retain
   that case explicitly rather than manufacture a ready timestamp.
3. Observe API per-thread CPU/run-queue delay, cgroup throttling, PostgreSQL active
   statement classes/waits and interval statement counters. Keep diagnostic and
   ordinary timings separate. Start with two AB/BA pairs of write/32, mix/8 and
   mix/32 (1,000 requests/trial), expanding only to resolve specific ambiguity.
4. Analyze writes overlapping the read cohort versus subsequent writes, and
   complete request tails versus API queue/execution and service subphases.
   Preserve all trials, failures and outliers. Use controlled interventions only
   after specifying the mechanism they distinguish. Do not adopt a resource
   increase, a weakened authorization rule or a causally unsupported workaround.
5. If a targeted runtime change is justified, declare its source and acceptance
   conditions before its ordinary comparison. Require improvement in mixed-write
   tails without materially giving back the read gains or write-only goodput;
   retain the existing 3% goodput / 5% p99 investigation margins. Use paired
   ordinary comparisons and relevant correctness gates, then inspect actual CI.

No timing across machines, old fixtures or profiling/ordinary binaries is pooled.
A finite read-burst effect and equal-arrival-rate behavior remain separate findings.
