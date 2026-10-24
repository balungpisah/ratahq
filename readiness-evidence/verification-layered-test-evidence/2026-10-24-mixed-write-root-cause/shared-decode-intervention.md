# Share pure Passport decode within one flight — 2026-10-24

Status: prospective, before implementation/build/measurement.

The 20-trial ordinary worker-budget experiment rejected reducing workers from
four to two: read goodput fell 6.41%/13.72%; mixed-write p99 rose 14.52%/20.73%
at 8/32. No runtime cap is adopted. Native SQL probing demonstrated additional
shared endpoint/host latency during the read burst, while the transaction trace
showed amplification across sequential commit steps and the serialized writer
queue. Cadence-only tuning was already rejected; pool acquisition was small.

The current single-flight implementation shares a raw store result but clones
its whole page and decodes/validates every record separately for each caller.
Test removing that repeated pure work. Share an immutable raw page plus its pure
projection result for identical selections under the same publication. Include
rendered subject and the prepared standalone/multi-scope decode eligibility in
the key; existing query fields cover the remaining rendered header and effective
page selection. Keep each caller's membership/consent witnesses, any required
fresh caller-scope probe, commit-generation catch-up, final authorization and
trusted-time sampling independent. Share failures too; final authorization must
still precede release of either success or error. Do not cache across completed
flights, add retries, or add an await between fetched-result settlement and
final authorization. Preserve leader/follower cancellation behavior.

Use immutable Arc ownership to avoid a raw deep copy. Clone the typed projection
only when returning the existing owned public result; do not change wire types.
Run affected service/API tests, especially coalescing, cancellation, unpublished
commit generations, revocation, snapshot bounds and malformed lookahead, plus
formatting/lint checks. Default runtime cadence, worker count and pools stay fixed.

First use four AB/BA pairs of ordinary read/8, read/32, write/32, mix/8, mix/32
(1,000 requests, analyzed 256 seeds, fixed 64-row pages) against retained current
20511ed9. Require at least 10% lower median mixed-write p99 at both 8 and 32,
no more than 3% lower read/write goodput and no more than 5% higher read p99.
Retain every pair and all failures. Only a passing exploratory result proceeds
to eight fresh pairs of all seven original cases; compare original-baseline
mixed tails directly as well before claiming the original regression resolved.
