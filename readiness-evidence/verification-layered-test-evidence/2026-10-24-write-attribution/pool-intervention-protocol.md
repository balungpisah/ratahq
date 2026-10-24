# Writer-pool headroom experiment — 2026-10-24

Exploratory hypothesis, recorded before this intervention: the baseline distributes
the three claim pre-reads over its serving and writer pools; the current runtime
correctly isolates all three on the writer pool, whose ceiling is exactly three.
SQLx returns connections through background work. Saturating that pool can delay
the following history probe/transaction while connections are returned. Early
subphase pairs show current pre-read means about 1.22 ms versus 0.95 ms, but this
alone does not establish a pooling cause.

After the declared subphase campaign completes, build an experimental current
runtime changing **only WRITER_POOL_MAX_CONNECTIONS from 3 to 4**, same source
path, lockfile, compiler, release settings and opt-in phase flags. Preserve the
original current/profile binaries and restore the source constant before committing
unless the experiment supports adopting the change.

Compare current/3 versus experimental/4 in four alternating AB/BA pairs of write/32
and mix/32, 2,000 requests, same diagnostic fixture. No other workloads/builds run
alongside it. Retain every trial and outlier. A useful mechanism requires reduced
pre-read/history/commit delay and improved end-to-end results, with all correctness
checks passing and reads preserved. Four exploratory pairs are not acceptance or
equivalence evidence; require the original full ordinary comparison before accepting
a runtime change. No improvement means reject the hypothesis, rather than keep a
larger pool speculatively. One extra connection increases the per-instance ceiling
from 19 to 20 and must be accounted for if the intervention is adopted.
