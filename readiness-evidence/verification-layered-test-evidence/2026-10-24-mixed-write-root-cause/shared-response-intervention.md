# Share through HTTP serialization — 2026-10-24

Status: prospective, after the complete 40-trial first sharing experiment and
before this extension is built or measured.

The first sharing version failed its declared gate. Mixed-write p99 improved
6.88%/10.99% at 8/32, but read/32 p99 increased 7.04% and mix/32 read p99 25.52%.
No full acceptance campaign was launched. Retain every pair and that rejection.
The first version still unwraps-or-deep-clones the typed projection in each
caller's finalize path to satisfy the existing owned-result interface.

First run the already-built old/new profiling binaries for two AB/BA pairs of
read/32, mix/8 and mix/32 to inspect fetch, finalization and serialization costs.
This is attribution of the rejected version, not ordinary acceptance evidence.

Then test keeping the immutable projection Arc through synchronous HTTP
serialization. Preserve the existing owned-result public method as a wrapper;
add a shared-result method with the exact same per-caller authorization and
revision/catch-up checks. HTTP serialization borrows the authorized Arc value
and produces its owned response before returning. Add no await or response cache,
and preserve all wire types, independent witnesses and fresh caller-scope probes.
The first version's raw/validated sharing and failure behavior remain as declared.

Repeat the affected service/API correctness and lint checks. Use four fresh
AB/BA pairs of the same five ordinary cases against unchanged current20511,
1,000 requests, analyzed256 seeds, fixed64 rows. The same thresholds apply:
at least 10% lower mixed-write p99 at both 8 and32, no more than3% lower
read/write goodput and5% higher read p99. A failure remains a failure. Only a
passing exploratory version proceeds to eight fresh pairs of all seven cases,
plus direct original-baseline mixed comparisons before claiming resolution.
