# I/O-driver polling intervention — 2026-10-24

Status: prospective, after the first complete queue/wake diagnostic campaign and
before building or measuring this intervention.

The 12-trial diagnostic campaign completed 12,000 timed requests with all checks.
At candidate mix/32, the 0.39–0.42 s read cohort raised mean mutation execution to
27.8–32.3 ms, versus 7.4–7.6 ms afterward. Mean future inactive-pending time was
24.5–29.2 ms versus 6.2–6.4 ms, but wake-to-poll delay was only 0.88–0.98 ms.
No candidate CPU-throttle event occurred. PostgreSQL statement costs rose too,
but do not account for the full application wait increase; sampled writer
transactions often waited for ClientRead. These observations motivate an I/O
reactor scheduling hypothesis, not a claim that pending time is pure server time.

Prototype: preserve the default Tokio multi-thread worker count and all API,
authority, pool, query and admission behavior. Set the runtime's event_interval
from its default 61 to 1, so ready I/O is checked between task ticks rather than
waiting through a large batch of runnable read work. Add no worker or pool slot.
An explicit runtime builder must otherwise match the former macro's enable_all
and default worker configuration. Runtime initialization failure exits refused.

First compare identical current profiling builds with and without this one
policy, two AB/BA pairs of write/32, mix/8 and mix/32, 1,000 requests, analyzed
256 seeds and 64-row pages. Keep observations separate from ordinary trials.
Test whether read-cohort mutation pending time falls by at least 30% at mix/32,
and mixed write p99 improves at both worker levels. Also retain server statement
costs, read CPU, ready delays, all failures and every trial. If the hypothesis
fails, reject it rather than relabel a different mechanism as established.

Only a supported prototype proceeds to an independent ordinary comparison
against candidate 20511ed9. Use the same final-workload settings and alternating
AB/BA pairs. Require at least 10% lower median mixed-write p99 at 8 and 32,
without more than 3% lower read/write goodput or 5% higher read p99. If exploratory
results pass, confirm with eight fresh pairs of all seven cases. Retain paired
uncertainty, outliers and all original-baseline comparisons; no nonsignificance
or partial mitigation is called equivalence or complete debt closure.
