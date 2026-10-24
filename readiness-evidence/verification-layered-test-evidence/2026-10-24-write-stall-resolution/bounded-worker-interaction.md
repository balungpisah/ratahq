# Async worker budget with bounded computation — 2026-10-24

Atomic batching a26579d passed the diagnostic and current-version screen, but
its eight-pair original comparison retained mixed-write p99 increases of
12.23% / 11.55% at 8/32. All 84 trials remain; no full confirmation ran. The
new batching production code is reverted while testing a new interaction.

Shared projection decode/encoding now has a separate two-worker compute budget
on this four-CPU-quota host, in addition to four Tokio async workers. Compare
two versus four async workers using the SAME frozen rejected atomic-batch
profile5f56 executable. Set only TOKIO_WORKER_THREADS=4 (A) or 2 (B); leave
compute permits at two, CPU quota, affinity, database pools and all other
settings unchanged. This tests the combination; the previous two-worker
experiment on the older read implementation remains rejected.

Run two AB/BA pairs of mix8/32 as eight single-candidate diagnostic trials,
1,000 native full-body requests, analyzed256 seeds, fixed64 pages and the full
stall observer. Record conditions explicitly. Verify runtime-worker thread
counts from /proc during trials. Proceed only if median per-trial mean mutation
time during reads falls >=10% at BOTH levels. Keep every failed/outlier trial.

Only a passing diagnostic justifies a production budget policy, with matched
rebuilds and process-boundary checks before ordinary timing. A potential policy
reserves the bounded compute allowance from the detected CPU worker budget,
retaining at least one async worker; no fixed machine-specific two-worker
constant. Ordinary gates remain four current c864 pairs read8/32,write32,mix8/32
(>=10% mixed-write p99 improvement; goodput>=-3%,read p99<=+5%), eight original
f074 mixed pairs (write p99<=+5%, goodput>=-3%,read p99<=+5%), then eight fresh
all-seven-case pairs against current. Record the intended policy change and
actual worker counts; no build or heavy check overlaps timing. Failed runtime
policies are reverted, with all earlier outcomes unchanged.
