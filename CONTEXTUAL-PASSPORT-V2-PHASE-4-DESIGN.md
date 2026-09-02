# Contextual Passport v2 Phase 4 design decision

Date: 2026-09-02. Status: frozen before Phase 4 derivation code.

This note implements only the internal Phase 4 derivation boundary. It authorizes no Phase 5,
production activation, external pilot, person-facing result, persistence of derived authority, or
relaxation of `propagation-not-authorized`.

## Arithmetic

Counts, prior components, posterior means, caps, budgets, support checks, interval-width checks, and
all publication decisions use `ratahq_engine::Rational`. Beta quantiles and Wilson bounds are not
rational in general. They are evaluated by a deterministic bounded-iteration binary search over a
fixed implementation, then converted to the decimal grid frozen in the parameter set. Lower bounds
are rounded toward zero/down and upper bounds upward. The parameter set freezes decimal places and
the iteration ceiling; admission rejects unsafe precision or iteration values. Snapshots carry the
rounded rational values, never an unconstrained float. Replay tests require byte-identical output,
and conservatism tests require lower bounds not to exceed and upper bounds not to undercut a finer
frozen evaluation.

## Reliability key and eligible trial

The exact key is source membership continuity, assessment meaning, assessment direction, exact
vocabulary context and pack version, mapping-set version, outcome type, declared protocol, and
calculation epoch. There is no total person weight and no cross-key pooling in the first candidate.

The Phase 2 records do not contain structured treatment, confounding, censoring, selective-resolution,
or Passport-influence fields. Phase 4 therefore does not infer them from prose. A digest-bound
`TrialEligibilityDeclaration` supplies those inputs, but a declaration is eligible only when its
complete content digest was committed in the assessment's immutable durable protected references and
the assessment was ledger-ingested before the outcome occurred. This makes after-outcome assertion of
“predeclared” facts a refusal rather than a caller promise. The extractor also cross-checks every typed
assessment, outcome, and terminal-resolution reference and content digest against durable truth.
Eligibility requires assessment before outcome, outcome before terminal resolution, terminal
resolution before cutoff, a predeclared binary interpretation, adequate and plural authority, a
recorded observation opportunity, stable protocol/context/authority, bounded treatment/confounding/
censoring/contest state, no Passport-created label or current-event self-weighting, and one canonical
dependency. The key's source continuity is the authenticated assessment membership handle and must be
established in the governor-authenticated continuity roster. The maturity denominator is derived from
the durable assessment cut, never supplied by the caller. Inconclusive and unresolved records are not
failures; repeated dependencies are one cluster. Unknown control makes the result unavailable rather
than adverse.

## Abstention reasons

`ReliabilityAbstentionReason` enumerates: too few eligible trials; too few independent terminal
clusters; interval too wide; mature resolution coverage below floor; selective resolution; censoring
or positivity failure; dependency unbounded; common control unavailable; material context, protocol,
outcome, continuity, or authority change; unstable contest/adjudication; self-validating output;
sensitivity instability; missing provenance; missing lifecycle; missing identity budget; missing
derivation lineage; and arithmetic unavailable. A result carries every applicable reason. Abstention
is neither zero reliability nor an adverse finding.

## Snapshot lineage and materialization

`ratahq-reliability-snapshot/1` carries the sorted input record references and content digests, method
identifier, complete parameter-set content and digest, exact vocabulary-pack identities and versions,
mapping-set identity/version/digest, control-roster content digest and revision, dependency-cluster
digests, calculation cutoff and epoch, and the authenticated evidence-state-manifest digest. It also
carries separated favorable reliability, adverse material (nonnumeric), stewardship evidence, every
abstention reason, and comparator outputs. `verify_snapshot` re-derives from the declared inputs and
requires byte equality. Phase 4 keeps snapshots in memory: plan Section 14 permits materialization for
performance but does not require persistence, and no derived database-serving path is authorized.

## Development candidate grid

The implementation admits the research Section 2.3 prior strengths `kappa ∈ {1, 2, 5, 10}`, lower
tails `delta ∈ {0.05, 0.10}`, and the three baseline modes: local-only neutral prior, documented
context baseline, and leave-one-source-out context baseline. Exact-context fallback is either the
declared baseline or abstention. Binary outcomes are implemented. The separate ordinal model is not
silently approximated and remains a successor because Phase 2 has no governed ordinal endpoint.
Wilson-only, local unpooled Beta, direct-only, and no-publication comparators are explicit outputs.
Recency/decay, vocabulary transfer, and stewardship bonus are represented parameters and must be
disabled/zero in this candidate.

The documented and leave-one-source-out baseline values are frozen run-boundary parameter inputs;
Phase 4 does not claim to estimate them or prospective calibration from this target-source cut.
`calibration_delta_from_baseline` is the exact within-snapshot audit comparison. Calibration
intercept/slope, diagrams, proper scoring, and baseline-estimation evidence remain Phase 7 evaluation
work and cannot be inferred from this field.
