# Receipt plan inspection protocol — 2026-10-24

After the writer-planning comparison, run one additional unchanged current-profile
write/32 trial: 2,000 requests, autovacuum disabled, manual ANALYZE after 500 completed
writes, with all earlier within-trial controls. On a separate observer connection,
prepare the adapter's exact receipt SELECT under force_generic_plan before timing,
using an existing synthetic receipt's bindings. Capture its cached plan before and
after ANALYZE. This reproduces the cached SELECT mechanism on the same data; it is
not a claim to inspect another backend's actual prepared statement.

Retain only node/index/relation names and numeric costs/cardinalities. Remove all
conditions, output expressions and actual bindings. No raw SQL plan is persisted.
The observer's plan-cache setting does not alter application connections. Its plan
inspection/ANALYZE overhead remains included in this diagnostic experiment.
