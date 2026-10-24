# History batch interaction — 2026-10-24

Fresh projection bd5cb16 failed its total-mutation diagnostic (+0.14% / +6.75%
at mixed8/32). All twelve trials remain; no ordinary acceptance ran. Its
projection/journal phase itself fell about 25–30%, but other waits offset that
reduction. The failed production prototype was reverted, not adopted.

Test a new interaction: the exact fresh-projection/writer-reuse/batching
prototype plus a general history batch insert. Reserve the cursor range and
insert all history events in one statement. Use ordinality to preserve order,
return the first uninserted event as the same idempotency refusal, and roll
back the entire reservation/batch on conflict. Keep checked numeric conversion,
coverage revision and legacy fence recovery semantics. Replace the existing
row-at-a-time helper for every caller, without a parallel compatibility path.

Keep history retention after the insert, but combine its bounded deletion with
the final journal/projection statement. When the fresh projection probe cannot
apply, it must do nothing, including no purge, before falling back. Existing
rows and just-inserted expired events remain visible to the retention statement;
do not fuse insert and retention under one statement snapshot. Archive writes
retain their existing separate handling and refusal rules. No schema, migration,
resource/worker/pool change, retry, weaker isolation or delayed read publication.

Before timing run all affected PostgreSQL semantics, including batch order,
within-batch/existing duplicate rollback, cursor overflow/concurrent recovery,
new expired event cleanup, fresh projection parity and rejection rollback;
format/Clippy and frozen ordinary/profile builds. API/service checks already
passed unchanged code in the preceding interaction.

Diagnostic: two AB/BA profile pairs write8/mix8/mix32 versus writer-reuse ccfe0acc
(the same control as the failed fresh projection experiment), requiring >=10%
lower median per-trial mean mutation duration during reads at BOTH mixed levels.
Report the phase movement; do not pool earlier trials or discard outliers.
Then four ordinary current c864 pairs read8/32,write32,mix8/32 (>=10% mixed-write
p99 reduction, goodput>=-3%,read p99<=+5%), eight original f074 mixed pairs
(write p99<=+5%,goodput>=-3%,read p99<=+5%), and eight fresh all-seven-case current
pairs with the same current margins. Same analyzed256seed/fixed64 pages,
1000 requests (slow-body64), native fullbody, default4 workers/cadence61/compute2,
4CPU quota and unchanged affinity. No builds/heavy checks during timing.
Revert failed new production changes; earlier failures remain failures.
