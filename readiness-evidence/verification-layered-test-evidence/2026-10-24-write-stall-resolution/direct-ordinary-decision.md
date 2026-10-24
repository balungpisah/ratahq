# Direct ordinary performance decision — 2026-10-24

The corrected four-pair profile diagnostic FAILED its screening rule:
mutation mean during reads fell 8.32095% / 22.97045% at mixed8/32, while the
rule required 10% at both. All 24 trials remain, including every outlier.
The preceding identical-binary preflight refusal measured zero requests.
No ordinary stage ran. The separate original-write-only supervisor therefore
skipped its conditional campaign. Production changes are reverted again;
the opt-in buffered emitter correction remains independently useful.

Decision correction: the per-phase 10% rule was an internal screening choice,
not the user's original end-to-end requirement. A reduction below that screen
is not evidence that ordinary original-baseline write p99 fails. Requiring the
screen has repeatedly prevented any ordinary test of the history prototype.
Do not relabel that diagnostic as a pass or claim its specific 114 ms pause
has been causally explained. Instead make the direct ordinary measurements
below decisive. This is a disclosed change to the screening decision, not to
the original write-tail, throughput or read-preservation margins.

Use the already frozen, correctness-tested history candidate b6d92429 (runtime
9b14db6; unchanged by cfg-only a7ca6e6) as an UNADOPTED experimental binary.
Keep production source reverted during measurement. No tuning, rebuilding or
new candidate selection from these results. One fresh eight-pair AB/BA campaign
compares original f074 against b6 across write8/write32/mix8/mix32: 64 trials,
1000 requests each. For EACH case require median goodput >=-3% and write p99
<=+5%; mixed read p99 must also be <=+5%. This directly covers all original
write concerns and preserves read gains in the original mixed comparison.

Only if that passes, run ONE fresh eight-pair current c864 comparison across
all seven cases, 112 trials / 97024 requests. Require mixed-write p99 at least
10% lower at both levels, goodput >=-3% in every case, and read p99 <=+5% where
present. Report write-only tails and every losing pair even where not a
separate current gate. Both binaries are ordinary release/locked Rust1.97.1,
stripnone, no injected flags, same machine/default4workers/cadence61/writer3,
4CPU quota/affinity, analyzed256seed/fixed64 pages, native fullbody plus one
warmup GET/worker; slow-body retains its established 64-read socket fixture.

Every trial, failure and outlier is retained. No competing builds/heavy checks,
HTTP retries, exclusions, cross-campaign pooling or reruns until pass. Previous
failed profiles and ordinary prototypes retain their outcomes. If either new
ordinary campaign fails, the prototype remains unadopted and the corresponding
concern remains open. If BOTH pass, restore its exact tested production bytes,
verify identity and publish an assessment that explicitly discloses this
screening change and the limits of synthetic finite-cohort evidence.
