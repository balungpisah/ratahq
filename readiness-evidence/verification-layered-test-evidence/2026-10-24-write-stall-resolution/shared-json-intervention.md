# Shared JSON intervention — 2026-10-24

The 12-trial phase comparison confirms three fewer polls per write and a small
quiet-period history reduction (about 1.19 to 0.98 ms). During the read burst,
transaction phases remain broadly amplified, and serialization still costs
about 0.35 ms per reader. In the prior shared-response profile it costs
0.30–0.31 ms per reader at mixed/8: 500 callers repeatedly encode the same
shared projection. Those are wall phase timings, not exclusive CPU samples.

Revert the unqualified round-trip production changes; keep their semantic
regression tests and all evidence. Test a new read candidate extending the
previously rejected shared-decode/shared-ownership prototype with one lazy JSON
encoding per shared projection. The immutable encoding belongs to the same
short-lived result, not a global response cache. Every caller must independently
reauthorize and pass revision/publication/catch-up fences before it can access
the serialized result. Preserve caller-specific subject/scope keys, failure and
cancellation behavior, page admission, body bytes/content type, and owned-result
service APIs. No TTL, stale fallback, resource-budget increase or writer-policy
change. Tests must prove byte equivalence and shared allocation after separate
authorization; existing revocation/isolation/race tests still apply.

Freeze ordinary/profile builds. Compare current c864 to this candidate with
four AB/BA pairs of read8/32, write32, mix8/32 (40 ordinary trials), same native
full-body client, analyzed256 seeds, fixed64 pages, 1,000 requests. The same
>=10% mixed-write p99 reduction, <=3% goodput loss, <=5% read-tail increase
screen applies. If it passes, compare original f074 mixed8/32 for eight pairs;
original write tails must stay within +5%. A passing candidate then needs eight
fresh pairs across all seven cases against current, and a separate diagnostic
comparison to shared-response-profile to attribute serialization work. Preserve
all trials and failures; no builds during timing.
