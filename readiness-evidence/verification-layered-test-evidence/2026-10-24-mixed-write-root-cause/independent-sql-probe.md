# Independent SQL round-trip probe — 2026-10-24

Status: prospective, after the six complete transaction-attribution trials and
before building or running this probe.

The transaction diagnostic completed 6,000 requests with all checks. Pool
acquisition stayed below 0.5 ms on average during the read cohort. The transaction
body grew from about 5.6 ms in quiet writes to 18.7–22.6 ms at mix/32; history and
journal waits accounted for much of that increase. Therefore another pool-size
change is not justified by these measurements.

Run a small native SQLx probe as a separate process using a current-thread Tokio
runtime. On its own connection to the same disposable PostgreSQL, record elapsed
time for SELECT 1 every 10 ms; skip missed scheduled ticks, never catch up with a
burst. Emit only timestamps, durations and success flags. No SQL text, parameter,
credential, URL or result body is retained. Pass the disposable URL privately
through the child environment. The probe has its own executor, so its wall time
does not include API task scheduling; it still shares the machine/network/server.
This extra process and connection are diagnostic overhead, not an ordinary result.

Repeat current default-cadence profiling of write/32, mix/8 and mix/32 twice,
1,000 requests, analyzed 256 seeds and fixed 64-row pages. Keep all failures and
samples. Compare native round-trip timings during the read cohort and afterward
with the transaction-stage waits; do not equate SELECT 1 execution with the work
of a production statement. A rise in this independent probe indicates shared
endpoint/host delay; a stable probe alongside large API await inflation motivates
further API runtime attribution. Quantify absolute deltas as well as ratios.
