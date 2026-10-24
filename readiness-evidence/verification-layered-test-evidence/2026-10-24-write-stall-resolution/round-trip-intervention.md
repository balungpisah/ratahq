# Commit round-trip intervention — 2026-10-24

Status: prospective, after the complete 16-trial native/profile stall trace.

The trace reproduced late pauses in both versions: mutation wall times 155 and
231 ms overlap host CPU-steal intervals of 46–60%, while cgroup CPU throttling,
memory-limit encounters, page reclaim and major faults stayed zero. Some observer
intervals stretched past 200 ms. This supports a host scheduling contribution;
it does not prove every pause has that cause or erase the ordinary results.
API execution time remained mostly pending, and the slowest database phase
varied. Preserve all data and the two observer preflight failures.

The repeatable burst amplification also remains. A one-event history append
currently uses five sequential round trips: initialize fence, lock/read fence,
insert event, update fence, bounded purge. Test reserving the full event range
with one atomic upsert returning its starting position, then inserting events
and purging within the existing serializable transaction. Reservation and all
events must roll back on any failure. Preserve lazy initialization from existing
history, overflow refusal, monotonic cursors after complete retention, exact
conflict classification, and concurrent-writer serialization. Migrate both
internal callers; remove the obsolete standalone fence-update path.

Also combine the two independent bounded auxiliary retention deletes into one
statement; their per-table bounds, predicates, ordering and transaction remain.
No schema/privilege change, resource increase, retry-policy change or read-path
change. Test real PostgreSQL history rollback/overflow/retention and full existing
adapter semantics, affected Rust checks, then freeze ordinary/profile binaries.

First compare ordinary current c864 with the candidate for four AB/BA pairs of
read8/32, write32, mix8/32, analyzed256 seeds/fixed64 rows, native full-body client.
Require >=10% mixed-write p99 reduction at both levels, no >3% goodput loss and
no >5% read-tail increase. Preserve all outliers, including host stalls. If this
passes, use eight fresh pairs of all seven cases and a separate original-baseline
comparison; original write tails must be examined against the existing +5%
investigation margin before declaring resolution. If more work is required,
follow measured phase changes rather than changing the acceptance thresholds.
