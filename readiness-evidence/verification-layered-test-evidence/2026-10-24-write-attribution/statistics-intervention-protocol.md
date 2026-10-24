# PostgreSQL statistics intervention — 2026-10-24

The pool-headroom campaign is still finishing. Its completed write trials show
large work differences inside the same SQL classes: the receipt SELECT touches
about 2.15 million cached blocks in some trials, substantially fewer in others;
the combined disposition query varies from about 4.3 million to 0.4 million.
This prevents attributing small throughput changes to pool headroom. No pool
increase is accepted from those exploratory observations.

Test the statistics/plan hypothesis directly, with no application change:

- Four single-current-profile trials of write/32, 2,000 requests, unchanged
  64-seed/32-read fixture and 50 ms observation. The three-connection writer
  ceiling remains in force. No concurrent builds or heavy checks.
- Disable autovacuum only on this disposable PostgreSQL server, to prevent an
  uncontrolled autoanalyze. At 500 completed timed writes, the observer takes a
  statement-counter snapshot, executes ANALYZE in the trial database, and records
  exact before/after wall times and counters. Sampling may observe a few more
  than 500 writes before triggering; retain the actual count and all requests.
- Record final table scan/index counters, row/page estimates, and last manual/
  automatic analyze timestamps. No SQL text, parameters or authority are saved.
- Compare statement block touches and execution time per call before/after the
  intervention; later writes contain MORE data, not less. Any ANALYZE overhead
  remains included. Record every trial/outlier and all original correctness checks.

This is an exploratory within-trial causal intervention, not an acceptance
campaign or evidence that historical pauses had the same cause. A statistics
effect must be followed by a narrowly justified intervention and its own matched
ordinary measurements; do not change production planning policy speculatively.
