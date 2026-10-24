# Warm-ledger comparison protocol — 2026-10-24

The statistics-controlled 64-seed pool comparison is still finishing. Its completed
write trials retain a second issue: even after analyzing 64 rows, the disposition
statement sometimes touches about 160 cached pages per call and sometimes does
not appear among the costly statements. This small initial table remains near
the planner's choice between broad-prefix indexes and the complete receipt key.
All those trials/outliers remain evidence; do not call their work invariant.

Expose the seed count explicitly (default remains 64). For the final warm-ledger
campaigns use **256 seed claims**, ANALYZE after seeding, 32 warmup reads and
autovacuum disabled on the disposable server. This is a disclosed, separate
experiment to measure a populated/analyzed ledger rather than plan selection
from tiny bootstrap tables; do not pool its timings with any 64-seed campaign.
All admission/replay/restart checks must use the actual seed count.

Before long measurements, run one current-profile write/32 trial, 2,000 requests,
with 256 seeds and the same before/after-500-writes plan inspection. Verify the
initial reproduced receipt plan and statement work, retaining the intervention
overhead and complete data. If its initial plan is still inappropriate, report
that result and revise the design prospectively rather than claim stable plans.

Absent an independently supported runtime intervention, retain the original
three-connection runtime and ordinary candidate SHA256
`20511ed982f6bcef83102ebf5b679cebe28e9e65c67df151c6266d69b38f75d3`.
Compare it with reconstructed original baseline SHA256
`f074ef9e65c039276b9beb7bf6b106b5bf4563c2cc06c605f63ae6b56085fa7a`:

1. Eight AB/BA pairs of all seven established saturation cases: 1,000 ordinary
   requests, 64 slow-body reads, now explicitly with 256 analyzed seeds.
2. Eight AB/BA pairs each of write/8, write/32, mix/8 and mix/32 at 80 total
   requests/s, 1,000 requests, same analyzed 256-seed fixture. Include backlog
   in scheduled-arrival latency and report HTTP latency separately.

Retain prior 3% write-goodput and 5% mixed-write-tail investigation margins; all
correctness checks, pairs, losses and outliers are mandatory. No concurrent
builds/heavy checks, retries or excluded trials. These measurements do not erase
cold-fixture behavior, prove historical macOS pause causes or establish capacity
for an unspecified deployment. A rejected/uncertain runtime optimization stays
rejected/uncertain; a measurement repair is not an application performance fix.
