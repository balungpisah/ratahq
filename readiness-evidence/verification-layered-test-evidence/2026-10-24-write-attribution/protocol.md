# Write attribution protocol — 2026-10-24

Recorded before this campaign. Earlier campaigns and outliers remain unchanged.

The previous benchmark measures a write concern but does not assign its cause. This
follow-up uses the same Linux machine, original harness, fixture, loopback transport,
fresh databases, 64 seeds, 32 warmup reads and PostgreSQL 18.6 Alpine. No competing
builds/tests run during measurement. No individual retry or outlier exclusion is allowed.

1. Diagnostic campaign: reconstructed pre-13a Linux baseline versus the final delivery
   runtime (`33afae5`, production inputs identical at `fdeab6d`), four alternating
   AB/BA pairs each of write/32 and mix/32, 2,000 requests per trial. These are
   exploratory diagnostics, not a replacement for the earlier predeclared comparisons.
   Record exact binary hashes. Collect Linux process CPU, scheduler and I/O counters,
   cgroup CPU throttling and pressure every 50 ms; sample PostgreSQL wait groups on a
   separate administrator connection. Enable pg_stat_statements and I/O timing on the
   disposable database; record statement-class execution totals/maxima, buffer and I/O
   counters outside timing. Do not retain SQL text, parameters or credentials.
2. Follow demonstrated mechanisms with narrow runtime changes and meaningful tests.
   Diagnose staging/database subphases if external attribution is insufficient. Keep
   diagnostic overhead/settings equal across variants; do not pool diagnostic and
   ordinary trials or infer causality from correlation alone.
3. After any fix, build before/after using identical Rust 1.97.1 release/locked
   settings, build-override strip=none, without injected Rust flags. Preserve old
   binaries before rebuilding. Run an independent ordinary campaign using eight
   AB/BA pairs of all seven established cases (1,000 ordinary requests, 64 slow-body
   reads). If no runtime fix is justified, retain the diagnostic outcome explicitly.
4. Correctness must pass all admission/replay/conflict/restart and snapshot-preflight
   checks, with every timed request successful. Expected slow-body overload refusals
   remain separate. Report every case, pair and outlier, including losses.
5. Retain prior practical margins: 3% write-only goodput and 5% mixed/8 write p99;
   additionally investigate mixed/32 write p99. Trial pairs are the sampling unit.
   Use paired ratios and exact sign tests against margins, with simultaneous
   uncertainty across the three original primary concerns acknowledged. An
   insignificant result is not equivalence. Read-path gains must be preserved;
   synthetic loopback results are not production-capacity evidence.

This machine can establish local repeatability and test a local causal intervention.
It cannot recover the unrecorded cause of historical macOS pauses or establish
deployment capacity. Those limits do not prevent this investigation.
