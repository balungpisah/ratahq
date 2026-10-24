# Write-stall continuation — 2026-10-24

Status: prospective. Continue from the rejected prototypes and sealed 95c66f1
evidence; do not reinterpret a failed gate as a pass.

The ordinary native campaign retained two shared-response mixed/8 trials whose
largest write delays started after the read cohort ended. Existing observation
omitted cgroup memory reclaim and PostgreSQL process scheduling/fault counters.
The current machine has about 14.8 GiB charged memory, mostly file cache, against
16 GiB, and historical memory-limit encounters. Those cumulative counters do
not establish what happened during earlier trials.

First combine the frozen native full-body client with existing API/PG profiling
and the Linux/SQL observer. Add interval memory.events/stat/current, process page
faults, PostgreSQL process CPU/scheduling/I/O, and host CPU totals. Retain only
numeric counters, fixed wait classes and validated request IDs. No SQL text,
bindings, credentials or response bodies. Four AB/BA pairs each of mixed/8 and
write/8 compare frozen transaction-profile and shared-response-profile binaries;
the latter remains a rejected diagnostic prototype. All original fixture and
replay/restart/admission/preflight checks remain. Use analyzed256 seeds, fixed64
pages, 1,000 timed requests, four CPU quota, default workers/cadence/pools and
the same native warmups. No competing builds/heavy checks during measurement.

Classify waits from overlapping traces before choosing an intervention. If
memory reclaim correlates, test a controlled file-cache intervention outside
timing; if PostgreSQL/backend waits correlate, target that demonstrated path.
Any production candidate must preserve authorization, atomicity/idempotency,
bounded admission and read gains, then pass fresh ordinary comparisons including
the original baseline. The previous 3% goodput/5% tail investigation margins
remain; eight pairs and nonsignificance do not establish equivalence. Retain all
failures, outliers and differing-client campaigns separately.
