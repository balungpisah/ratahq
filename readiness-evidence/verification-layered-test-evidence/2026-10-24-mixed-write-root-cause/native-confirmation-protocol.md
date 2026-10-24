# Native confirmation and original-baseline comparison — 2026-10-24

Status: prospective, after the complete 12-trial native HTTP cross-check and
before the following confirmation measurements.

The two-pair native cross-check completed 12,000 requests, each with exactly one
outgoing header attempt and a matched sanitized server request ID. Mixed-write
client p99 medians improved 72.574→63.224 ms (8) and310.220→235.309 ms (32).
Handler p99 medians were72.5→63 and310→234 ms: write tails are server-side,
not an artifact of Python timing. Read/32 goodput improved1984.20→2816.34/s;
its client p99 median was22.298→19.510 ms, with one candidate trial worse than
its paired control (24.283 vs21.649 ms). Retain that loss and all earlier Python
read-tail gate failures. Different clients/extra warmups are separate campaigns,
not one pooled or interchangeable timing comparison.

The separate log-discard diagnostic did not support major stderr backpressure:
mixed-write p99 changed+4.92%/−1.05% at8/32. No discard mode is adopted.

Freeze the same ordinary API binaries and repeat eight fresh AB/BA pairs of all
seven original cases: read8/32, write8/32, mix8/32, slow-body32. Native libcurl
handles the six ordinary cases; the slow-body fixture deliberately keeps its
existing Python socket driver. Both variants use the same client for each case.
Keep analyzed256 seeds, fixed64-row pages, all replay/admission/restart/preflight
checks, default61 cadence, default worker count, writer3 and the same machine.
There are32 core warmups plus one native warmup GET per worker in ordinary cases.
No build or heavy check overlaps timings. Native private inputs stay on stdin.

The native helper's cleanup callback userdata gets a live stack owner through
curl_easy_cleanup; this happens after the final measured request. Request logic,
retry blockade and full-body counting stay unchanged. Recompile and repeat the
three native helper tests before timing; pin the new native binary/source.

Assess the existing prospective margins: mixed-write p99 at least10% lower at
8 and32; read/write goodput no more than3% lower; read p99 no more than5% higher.
Report every trial, pair and loss; eight pairs do not establish universal
workload equivalence. Inspect matched handler and client timings separately.
The earlier Python failures remain valid observations of that workload/driver.

Separately compare reconstructed original Linux baseline f074ef9e to the frozen
candidate for eight pairs of mix8 andmix32 using this same native setup. This is
an independent campaign, not pooled with the current-vs-candidate confirmation.
An improvement against current alone does not close the original regression.
If the original tail remains worse, explicitly retain that debt and quantify it.
No production-capacity, macOS-pause attribution, merge or deployment claim follows.
