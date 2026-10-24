# Original write-only confirmation — 2026-10-24

The active buffered-profiler protocol compares both mixed levels against the
original f074 baseline and all seven cases against current c864. The user's
brief also names original write-only goodput losses. An improvement against
current alone does not directly close that original comparison.

Before reading any results from the active buffered-profiler campaign, add
one separate final ordinary comparison: eight fresh alternating AB/BA pairs
of write/8 and write/32, 32 trials, 1000 requests each, original f074 versus
ordinary candidate b6d92429. Same Rust1.97.1/release/locked/no-injected-flags,
4CPU quota/default workers/pools/affinity, analyzed256seed/fixed64 fixture,
native fullbody client and unchanged replay/restart/admission/preflight checks.
Require median goodput no more than 3% lower and write p99 no more than 5%
higher at BOTH levels. Preserve every trial/outlier and paired loss. No pooling
with the mixed comparison or earlier campaigns, no retries or selective reruns.

Run only after all four active stages pass and stop, so no measurement or
build competes with it. If any preceding gate fails, do not run it as acceptance.
If this final original write-only comparison fails, the corresponding original
concern remains unresolved; the earlier passing cases cannot override it.
