# Writer planning intervention — 2026-10-24

All four statistics interventions completed with correctness intact. Manual ANALYZE
reduced the disposition statement from approximately 613–627 cached-page touches per
call to 9–10, and receipt/id lookups from approximately 153–156 to 2–3. These changes
occurred while the ledger grew, with automatic analyze disabled. Statistics/planning
is therefore a demonstrated source of the earlier workload variance. Pool/4 remains
an unaccepted exploratory result because its gains/losses are confounded by that work
variation; production capacity remains three writer connections.

Test one application policy change: `plan_cache_mode=force_custom_plan` on the
reserved WRITER pool only. Serving and migration pools retain their current policies.
Keep all connection limits, liveness checks, transaction isolation, retries, revision
fences and authorization unchanged. This tests whether planning for current bindings
and relation size avoids a plan retained from the tiny bootstrap tables. Planning
overhead is included; do not presume the policy is beneficial.

Build before/after profiles from the same source path and lockfile with matched
Rust/Cargo 1.97.1 release/locked, build-override strip=none, and the opt-in timing cfg.
Run four alternating AB/BA pairs each of write/32 and mix/32 with 2,000 requests,
64 seeds, 32 warmup reads and the same diagnostic observer. Disable autovacuum on
this disposable server for BOTH variants so an uncontrolled ANALYZE cannot determine
the comparison. Do not manually analyze during these trials. No competing builds
or heavy checks; retain every trial and outlier.

Adopt only if statement work stabilizes and end-to-end results improve without
correctness failures. Follow an accepted intervention with eight ordinary AB/BA
pairs of all seven established workloads (1,000 ordinary requests, 64 slow-body
reads, normal PostgreSQL autovacuum), comparing the current ordinary binary against
the policy candidate. Then execute the declared 80-request/s comparison against
the reconstructed original baseline. Record exact candidate identities before
measurement. Maintain the earlier practical margins and report all regressions.
