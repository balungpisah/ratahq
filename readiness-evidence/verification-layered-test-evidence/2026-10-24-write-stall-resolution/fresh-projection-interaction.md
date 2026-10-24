# Fresh projection interaction — 2026-10-24

The writer-reuse interaction at 3f37e25 passed its diagnostic and current
comparison, but failed the original-baseline gate: mixed-write p99 +18.46675%
/ +7.81554% at 8/32. All 84 trials remain; no confirmation ran. Its new
production changes were reverted. Earlier failed campaigns remain failed.

The measured append-journal stage includes projection materialization and is
the largest remaining transaction stage. A new single claim has no prior
projection to subtract, yet the general stored function computes the full
old/new partition, counts and membership difference.

Test a fresh-claim path together with the exact 3f37e25 batching/hot-reuse
interaction. A single statement may append the snapshot journal and directly
insert a new current projection, its 17 radix memberships and positive count
deltas, only when the partition already exists with the exact identity and
there is no prior current row. Otherwise it must make no changes and fall
back to the existing general function. No migration, schema, isolation,
retry, timeout, worker, pool capacity or read-visibility change. The operator
snapshot lock still fences the whole serializable operation.

Before timing: complete real PostgreSQL tests, including explicit fast-path
parity across visibility/state/partition cases and rollback, plus affected
format/Clippy/build checks. Freeze ordinary and profile binaries.

First two AB/BA profile pairs write8/mix8/mix32 against frozen writer-reuse
profile ccfe0acc; 1000 requests, analyzed256seed/fixed64 pages, native fullbody,
full stall observer, default4 async workers/cadence61/compute2 and same quota
and affinity. Proceed only with >=10% lower median per-trial mean mutation
time during reads at BOTH mixed levels; report append-journal phase changes.

Ordinary gates: four current c864 pairs read8/32,write32,mix8/32
(>=10% mixed-write p99 improvement; goodput>=-3%,read p99<=+5%), eight original
f074 mixed pairs (write p99<=+5%,goodput>=-3%,read p99<=+5%), then eight fresh
all-seven-case pairs against current with the same current margins. Every
trial, failure and outlier remains. No builds/heavy analysis during timing.
Revert failed new production changes. Do not combine campaigns or treat
instrumented measurements as ordinary performance acceptance.
