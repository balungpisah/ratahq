---
type: Computation Contract
title: Standing propagation computation contract
description: The experimental contextual standing candidate has one deterministic positive-only clipped-restart computation over an immutable typed eligibility snapshot.
tags:
  - trust
  - standing
  - propagation
  - computation
status: draft
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Standing propagation computation contract

This card defines the exact semantic computation for **`ContextualTypedLipschiTrust-Exp-1`**. The method is selected only for preregistered offline simulation and non-person-affecting shadow falsification. Production continues to serve direct evidence/no propagation. The formula is neither a production calibration nor a claim that clipping, convergence, or a source theorem makes propagation safe.

The method consumes one already completed, immutable typed eligibility snapshot. It cannot discover authority, repair an ineligible edge, infer personhood, choose anchors, reinterpret adverse material, change disclosure, or write any result back as evidence or lifecycle truth. Ontology and policy decide where affirmative trust may travel; this method only computes how much of the already-authorized affirmative mass travels.

## Four-phase and release binding

The [four-phase derivation contract](../architecture/derivation-view-and-rebuild.md) controls the computation:

1. Phase 1 seals an `EligibilitySelectionSpecification` before substantive candidate inspection. It fixes the proposition, mode, input-universe rule, semantic/dependency admissibility, anchor-policy reference, time/source cuts, Common-independence lineage where required, and safe gaps. A parameter cannot widen any of them.
2. Phase 2 executes only that specification and seals one `EligibilitySnapshotRecord`. Only disposition `selected` with complete, fresh material dependencies is usable. The snapshot, not a live ledger query, is the complete computation input.
3. Phase 3 seals a `DerivationSpecification` before graph construction. It binds the exact snapshot digest, one immutable signed `MethodRelease`, one compatible immutable signed `ParameterSetVersion`, exact arithmetic/ordering rules, output and explanation schemas, resource refusal limits, and publication boundary.
4. Phase 4 verifies those exact digests, computes, and seals a `DerivationRunRecord`. A stale dependency, changed release, changed value, missing artifact, partial load, or mismatched activation epoch returns unavailable; no run substitutes a local, library, tenant, operator, or environment default.

Every parameter change creates a new `ParameterSetVersion`, new Phase-3 specification, and new run. Activation occurs only at a run boundary under [method release and live tuning](../operations/method-release-and-live-tuning.md). An old result retains its old identities; rollback is a new successor, never mutation or reactivation.

## Exact input type

For one `DerivationSpecification`, the computation input is the tuple

`I = (S, M, P, A, T, N)`

where:

- `S` is the exact usable `EligibilitySnapshotRecord` and its canonical dependency digest;
- `M` is the exact `MethodRelease` for this family;
- `P` is the complete `ParameterSetVersion` described by the [standing parameter registry](standing-parameter-registry.md);
- `A` is the immutable anchor/root policy and exact anchor entries referenced by `S` and `P`;
- `T` is the represented-time cut and lifecycle/time-policy versions already fixed during selection; and
- `N` is the release-pinned numerical and canonical-ordering contract.

The realized graph is finite. Each node has a stable node ID, public semantic node class, canonical human-influence principal where applicable, lifecycle/version lineage, and visibility class. An eligible propagating edge is exactly

`e = (edge_id, u, v, edge_type, semantic_path_id, dependency_id, dependency_class, affirmative_strength, observed_time)`.

`affirmative_strength` is a canonical nonnegative rational in `[0,1]` supplied by the already-approved semantic edge rule; the algorithm cannot infer it from volume or topology. `dependency_id` names the canonical upstream Observation/Claim/control dependency, not a copied object. `dependency_class` comes from the sealed dependency policy. `observed_time` is the policy-selected represented-time coordinate. A future, ambiguous, or missing required coordinate makes the affected snapshot unusable rather than receiving a convenient weight.

Every included edge must be affirmative, active, authorized, consent-compatible, purpose-compatible, semantically composable in its direction, within its mapping-hop limit, visible to the declared mode, and eligible under the exact identity/influence and dependency policies. Terminal discovery, broader-to-narrower inference without independent evidence, cycles, incompatibility, unresolved semantics, and every nonpropagating adverse/conflict role are absent before weighting. A large multiplier can never cure failed eligibility.

## Mode separation

| Mode | Input and anchors | Output and current disposition |
| --- | --- | --- |
| **Common standing** | One common authorized input universe and constitutional Common anchor policy. Viewer identity is access/accountability only and cannot change nodes, anchors, value, availability, comparison, or trace. | No current `ContextualTypedLipschiTrust-Exp-1` Common release exists. All Common computation and acceptance parameters are unset, so propagation is unavailable. Any future release remains limited/reversible, subject-presented, non-enumerable, and separately reviewed. |
| **Recipient-relative** | One named recipient, proposition, authorized recipient roots and eligible direct experience. Its root mix is separately versioned. Direct evidence remains a labeled component; the walk cannot turn the recipient's adverse decision into portable negative mass. | No current person-facing release exists. A limited/reversible configuration would be distinct from Common. Material/high configuration additionally requires Common-independent runtime, candidate generation, tuning, validation, selection and approval; missing or exposed lineage makes Phase 2 unavailable. |
| **Internal experiment** | Separately authorized synthetic, historical, or scenario snapshot plus a preregistered anchor scenario. It has its own selection, snapshot, release, parameters, run namespace and explanation boundary. | This is the only enabled mode. Values and availability remain quarantined and cannot affect eligibility, access, ordering, rating, recommendation, disclosure, treatment, opportunity, or recipient action. |

Values from different modes, proposition/domain scopes, anchor policies, graph cuts, coverage boundaries, methods, or parameter sets are not comparable, cache-compatible, or interchangeable. Material/high runtime and its candidate space, objectives, cohorts, anchors, tuning runs, thresholds, validation artifacts, selectors, reviewers and approvers remain Common-independent even if a numerical result happens to match Common.

## Canonical arithmetic and ordering

The semantic oracle uses nonnegative reduced rational numbers, exact addition, multiplication, division, comparison and coordinatewise minimum. Durations and age buckets are integers. There is no random choice. Maps and reductions are ordered lexicographically by canonical byte encoding of mode, node ID, source ID, dependency ID, edge type, semantic-path ID and edge ID in that order where applicable. Duplicate keys, noncanonical encodings, overflow in a bounded implementation, or a nonfinite value are errors, not alternate orderings.

A `MethodRelease` may implement this semantic oracle using another pinned numerical environment only when it records a conservative per-coordinate error interval and proves the same categorical state, eligibility, stop depth, reason trace ordering and acceptance/refusal result. Exact rational full rebuild remains the oracle. A numerical tolerance can never hide a changed node, path class, category, withholding decision, explanation or ordering.

## Deterministic graph construction

### Anchors

The applicable immutable anchor policy supplies a finite nonempty list `(node_id, anchor_group_id, raw_anchor_weight)` with positive rational weights. Every anchor node must be eligible in the same snapshot, mode, proposition, domain, identity scope and time. Duplicate node entries are summed only when the policy explicitly gives them the same canonical anchor dependency; conflicting entries make the run unavailable.

Let `h_v` be the exact sum for node `v`. The normalized anchor vector is

`a_v = h_v / Σ_j h_j`.

Thus `Σ_v a_v = 1`. There is no inferred, popularity-based, last-known, tenant-specific or library anchor fallback. Empty anchors, an unauthorized anchor, an anchor-policy digest mismatch, or an anchor concentration above a preregistered acceptance ceiling returns unavailable; it never falls back to a popular component.

### Edge, dependency and time factors

For each edge, the complete parameter set supplies an edge-type attenuation `g(edge_type)` in `[0,1]`. Its time factor is either disabled, yielding `1`, or an exact bucket schedule:

`time(e) = retention(edge_type) ^ floor(age_T(e) / bucket_duration(edge_type))`,

where `retention` is rational in `[0,1]`, the duration is a positive integer time unit, and `age_T(e)` is the nonnegative age at the fixed represented-time cut. Lifecycle expiry and temporal semantic eligibility were already decided upstream; time weighting cannot restore an expired edge.

First define `z_e = affirmative_strength(e) × g(edge_type(e)) × time(e)`. Then collapse repeated use of one canonical upstream dependency across the entire snapshot before any source-row normalization:

1. For one dependency `d`, canonicalize route keys `(u, v, edge_type, semantic_path_id)` across all source nodes. Multiple copies at one route retain `max(z_e)`, not their sum.
2. Let the retained route weights be `r_i`, `R = Σ_i r_i`, and `m = max_i r_i`. If `R = 0`, the dependency contributes zero. Otherwise its one dependency budget is allocated as `c_i = m × r_i / R`. Adding copies or routes cannot increase the dependency's total above `m`.
3. Multiply every `c_i` by the exact discount `η(dependency_class)`. `independent` is fixed at `1`; identical copies have already added zero mass. A shared-Observation, shared-issuer, common-control, repeated-path or other declared class requires an explicit governed discount. `unknown`, conflicting classifications, or a class absent from the parameter map makes the run unavailable.

This is dependence containment, not a finding of collusion. It preserves one upstream dependency budget while retaining its declared target allocation. Canonical human-influence accounting is applied before this step; memberships and aliases do not obtain additional source rows.

### Row-substochastic transition

Sum the retained discounted contributions from source `u` to target `v` as `W_uv`. The parameter set supplies one source-semantic-class row budget `b(class(u))` in `[0,1]`. Define

`P_uv = b(class(u)) × W_uv / max(1, Σ_j W_uj)`.

Therefore each row sum is at most its row budget and at most `1`. Unlike ordinary stochastic normalization, weak total affirmative support below one stays weak; no observation and a weak positive relation are not both promoted to a full row. A zero row remains zero. Unused row budget, dependency discount loss, time loss, edge attenuation loss and later clip loss go to separately recorded non-person sink accounts. They are not redistributed to popular neighbors, interpreted as adverse material, or used to alter anchors.

## Clipped restart computation

The complete parameter set supplies:

- restart probability `ρ` with `0 < ρ ≤ 1`;
- distance decay `δ` with `0 < δ ≤ 1`;
- hard maximum contributing depth `D`, a positive integer;
- node clip caps `C(class(v))` with `0 < C ≤ 1`; and
- optional convergence threshold `ε`, either disabled or a nonnegative rational.

Every node that has anchor mass must satisfy `C(class(v)) ≥ ρ a_v`; otherwise the parameters are incompatible. Let `b_max = max_u b(class(u))` and

`L = (1 - ρ) × δ × b_max`.

The propagation candidate requires `ρ < 1` and `L < 1`. `ρ = 1` is permitted only as the anchor-only/no-propagation comparator. Define coordinatewise `clip_C(y)_v = min(C(class(v)), y_v)`. Start at depth zero and iterate:

`x^(0) = clip_C(ρ a)`

`y^(k) = ρ a + (1 - ρ) δ Pᵀ x^(k-1)`

`x^(k) = clip_C(y^(k))`, for `k = 1 ... D`.

No final renormalization occurs: withheld, attenuated and clipped mass is meaningful sink mass and cannot be laundered back into surviving nodes. At every step the exact sink accounts are

`distance_sink_k = (1 - ρ)(1 - δ) Σ_u x^(k-1)_u`,

`row_sink_k = (1 - ρ)δ Σ_u x^(k-1)_u (1 - Σ_v P_uv)`, and

`clip_sink_k = Σ_v (y^(k)_v - x^(k)_v)`.

They satisfy the exact conservation check `Σ_v x^(k)_v + distance_sink_k + row_sink_k + clip_sink_k = ρ + (1-ρ)Σ_u x^(k-1)_u`. Failure is a computation error. Coordinatewise clipping is nonexpansive and the row-substochastic operator makes the iteration an `L`-contraction in L1. After each step, compute

`Δ_k = ||x^(k) - x^(k-1)||_1`

and the conservative fixed-point residual bound

`R_k = L × Δ_k / (1 - L)`.

If `ε` is enabled, execution stops at the first canonically ordered step with `Δ_k ≤ ε`; otherwise it executes exactly through `D`. It never executes beyond `D`. The run records actual contributing depth, `Δ_k`, `R_k`, whether the stop was `epsilon` or `hard-depth`, and whether the applicable acceptance ceiling was met. A hard-depth result is a declared truncated orientation with a residual bound, not an exact stationary value. Convergence, low residual, or a full mass total is not semantic or empirical validation.

## Confidence, uncertainty, coverage and withholding

The scalar `x_v` is an experimental orientation value, not confidence and not evidence sufficiency. The method emits a structured uncertainty envelope with distinct, non-offsetting dimensions:

- numerical interval and exact residual bound;
- reachable eligible nodes and edges by depth and edge type;
- anchor-reachable mass, unreachable components, zero/sink mass and represented-time span;
- eligible, materially excluded and gap reason classes without disclosing protected existence;
- anchor, edge-type, time-policy and topology sensitivity from the preregistered counterfactual suite;
- anchor-group, dependency, path-depth, edge-type and clipping concentration;
- canonical dependency coverage and every `unknown` or refused dependency state;
- empirical outcome interval and declared confidence level only when independently assessed outcomes and a preregistered uncertainty method exist; and
- limits from missing integrations, observation opportunity, exposure, support, censoring, legitimate pseudonymity and structurally underserved graph families.

Coverage fractions are emitted only when their denominators were fixed before result inspection; otherwise the output gives counts and `denominator-unavailable`. A dense graph is not high confidence and a sparse graph is not low standing. No composite uncertainty or average can offset a failed dimension.

Before a person-facing mode could be usable, its parameter set must explicitly set and pass current residual, coverage, concentration, privacy, fairness, calibration, explanation and complete like-unit residual-influence acceptance references. All are currently unset. An Internal experiment may preserve a failed candidate result under publication state `quarantined` with a failed evaluation disposition, but it cannot become a usable trust output.

The run is `unavailable`, or publication is `quarantined` with the exact failed evaluation disposition, as applicable, when any of the following occurs: unusable or stale snapshot; missing or invalid release/value; empty or invalid anchors; unresolved dependency class; noncontraction; resource or trace budget exhaustion; deterministic replay failure; incremental/full-rebuild divergence; unbounded material uncertainty; missing prerequisite metric; breached acceptance ceiling; explanation failure; or policy, release, kill, privacy, fairness, Common-independence or residual-influence invalidation. Unavailability means “no justified propagated orientation,” not low standing or hidden adverse material. Direct evidence/no propagation remains available under its own authority.

## Positive-only adverse and conflict behavior

Negative, Cautionary, Contradicted, Disputed, Missing and Resolved-unfavorable material has the determinate roles in [negative and conflicting signals](negative-and-conflicting-signals.md): exclusion, block, narrowing, separate channel, uncertainty change or review. None becomes an edge weight, negative seed, subtractive mass, clip input or normalization term. Positive and adverse quantities never cancel.

If upstream policy excludes or blocks a positive relation because a scoped adverse finding establishes a missing required condition, the snapshot records the safe role and the edge is absent. A contradiction or dispute stays a dependency/review state and may make the affected output unavailable; the method never chooses the more numerous side. Missing material changes coverage or availability only under the public rule. Protected material unauthorized for the mode has no effect on value, confidence, availability, explanation, timing or downstream action. A separately authorized restricted process remains outside this output.

## Explanation trace

The full internal trace follows mass through the exact computation. Every rational contribution is tagged by anchor group, depth, ordered edge-type/semantic-path class, canonical dependency ID and dependency class. Dependency collapse records copy loss and allocation; row construction records unused budget; each positive `y_v` clip scales all positive tags at that coordinate by the exact common factor `x_v / y_v` and records clipped sink mass; zero `y_v` has no tags and no division. Tag sums must reconcile exactly with every `x_v` and sink account.

The run record binds the complete protected trace digest. An outward explanation is a privacy-minimized projection of that trace, never a recomputation. It names mode, proposition/domain, snapshot time, exact method/parameter/release IDs, anchor policy and concentration, contributing depth/path classes, semantic mappings and stops, dependency and clip concentration, coverage, uncertainty, sensitivity, residual, limitations and safe exclusion/gap reasons. It cannot expose another person, hidden linkage or protected source. If the full trace exceeds its preregistered fail-closed resource budget, does not reconcile, or cannot support the minimum faithful authorized explanation, the result is unavailable; top-k truncation cannot silently stand in for full lineage.

Counterfactual explanations rerun a separately sealed perturbation specification against the same immutable snapshot and exact pair. They do not delete a protected input from a live result, query hidden membership, or modify the original trace. Repeated probes remain subject to leakage and access budgets.

## Full rebuild, incremental execution and replay

Deterministic full rebuild through all four phases is the correctness oracle. Reuse of a prior row, path bucket, component or partial iteration is allowed only when every canonical dependency and controlling policy/release digest is identical. A changed snapshot, anchor policy, method or parameter set creates a new chain; an in-place update is forbidden.

An incremental candidate must produce the same eligible membership, canonical transition matrix, anchor vector, stop depth, exact rational node/sink values, uncertainty dimensions, explanations, lifecycle state and refusal as a full rebuild. The semantic equivalence tolerance is zero. Implementations using an approved approximate numerical environment must additionally satisfy their release-pinned numeric interval while preserving exact categorical equality. Unexplained divergence invalidates the incremental generation and triggers full rebuild or unavailability; results are never voted or averaged.

Historical replay uses the original four artifacts, exact release, parameters, anchors, source cut and retained implementation/numerical artifacts. It reproduces the old run or returns `unavailable-source`/`unavailable-artifact`; it does not assert current eligibility, reactivate an old release, bypass suspension, or resurrect erased material. Every cache, result and explanation key contains the complete four-phase identities plus method, parameter and activation epoch.

## Non-tunable constitutional invariants

The following are categorically outside the parameter registry: consent and derivation authority; privacy and observable noninterference; semantic and mapping-path eligibility; lifecycle and identity/influence integrity; purpose, proposition, domain and consequence limits; Common input-universe and subject-presented/non-enumeration rules; Common-independence for material/high runtime and design lineage; positive-only propagation and adverse/conflict roles; evidence sufficiency and substantive-assessment separation; complete residual-influence accounting; output/disclosure authority; contest, correction and remedy; immutable four-phase ordering; immutable release/run-boundary activation; deterministic full rebuild as oracle; and direct evidence/no propagation as the production default and possible winner.

No multiplier, threshold, override, emergency action, operator, tenant, customer, payer, application or library may tune these invariants. A requested change to one is a constitutional/policy revision with renewed review, not a parameter change.

## Evidence boundary

This contract defines a falsifiable mathematical target and safe failure behavior. It does not select production values, storage, graph engine, numerical library, service, schema, endpoint, dependency, deployment, output band, threshold or universal rank. Numeric choices other than mathematical identities remain unset until preregistered evidence and authorized review justify one exact experimental `ParameterSetVersion`. If no safe and useful set beats direct evidence/no propagation, this method is rejected.
