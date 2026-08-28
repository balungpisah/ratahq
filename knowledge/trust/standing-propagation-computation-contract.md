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

This card defines the exact semantic computation for **`ContextualTypedLipschiTrust-Exp-1`**. The method is selected only for preregistered offline simulation and non-person-affecting shadow falsification. The only authorized production-target disposition is direct evidence/no propagation; no implemented production surface is claimed. The formula is neither a production calibration nor a claim that clipping, convergence, or a source theorem makes propagation safe.

The method consumes one already completed, immutable typed eligibility snapshot. It cannot discover authority, repair an ineligible edge, infer personhood, choose anchors, reinterpret adverse material, change disclosure, or write any result back as evidence or lifecycle truth. Ontology and policy decide where affirmative trust may travel; this method only computes how much of the already-authorized affirmative mass travels.

## Four-phase and release binding

The [four-phase derivation contract](../architecture/derivation-view-and-rebuild.md) controls the computation:

1. Phase 1 seals an `EligibilitySelectionSpecification` before substantive candidate inspection. It fixes an immutable external `ModeScope` discriminator together with the proposition, input-universe rule, semantic/dependency/principal-accounting admissibility, anchor-policy reference, time/source cuts, Common-independence lineage where required, and safe gaps. `ModeScope` is not a parameter and a parameter cannot widen any of these fields.
2. Phase 2 executes only that specification and seals one `EligibilitySnapshotRecord`. Only disposition `selected` with complete, fresh material dependencies is usable. The snapshot, not a live ledger query, is the complete computation input.
3. Phase 3 seals a `DerivationSpecification` before graph construction. It copies the Phase-1 `ModeScope` and requires byte equality with the mode scope in the snapshot, method-release scope and parameter-set header before it binds the exact snapshot digest, one immutable signed `MethodRelease`, one compatible immutable signed `ParameterSetVersion`, exact arithmetic/ordering rules, output and explanation schemas, resource refusal limits, and publication boundary. A cross-mode set or successor is schema-invalid before graph construction.
4. Phase 4 verifies those exact digests, computes, and seals a `DerivationRunRecord`. A stale dependency, changed release, changed value, missing artifact, partial load, or mismatched activation epoch returns unavailable; no run substitutes a local, library, tenant, operator, or environment default.

Every parameter change creates a new `ParameterSetVersion`, new Phase-3 specification, and new run. Activation occurs only at a run boundary under [method release and live tuning](../operations/method-release-and-live-tuning.md). An old result retains its old identities; rollback is a new successor, never mutation or reactivation.

## Exact input type

For one `DerivationSpecification`, the computation input is the tuple

`I = (Q, S, M, P, A, T, N)`

where:

- `Q` is the exact external Phase-1 `ModeScope` discriminator and digest;
- `S` is the exact usable `EligibilitySnapshotRecord` and its canonical dependency and influence-accounting digests;
- `M` is the exact `MethodRelease` for this family;
- `P` is the complete `ParameterSetVersion` described by the [standing parameter registry](standing-parameter-registry.md);
- `A` is the immutable anchor/root policy and exact anchor entries referenced by `S` and `P`;
- `T` is the represented-time cut and lifecycle/time-policy versions already fixed during selection; and
- `N` is the release-pinned numerical and canonical-ordering contract.

The realized graph is finite. Each node has a stable node ID, public semantic node class, accountable source-authority provenance, lifecycle/version lineage, and visibility class. For every node that may source an edge, Phase 2 also records one typed canonical influence principal, one canonical influence-source class, one control-group disposition and all separately authorized control dimensions required by the evaluation protocol. An eligible propagating edge is exactly

`e = (edge_id, u, v, edge_type, semantic_path_id, dependency_id, dependency_class, affirmative_strength, observed_time, influence_principal_key, control_disposition)`.

`affirmative_strength` is a canonical nonnegative rational in `[0,1]` supplied by the already-approved semantic edge rule; the algorithm cannot infer it from volume or topology. `dependency_id` names the canonical upstream Observation/Claim/control dependency, not a copied object. `dependency_class` comes from the sealed dependency policy. `observed_time` is the policy-selected represented-time coordinate. The two influence fields must equal the Phase-2 source-node accounting record. A future, ambiguous, mismatched or missing required coordinate makes the affected snapshot unusable rather than receiving a convenient weight.

Every included edge must be affirmative, active, authorized, consent-compatible, purpose-compatible, semantically composable in its direction, within its mapping-hop limit, visible to the declared mode, and eligible under the exact identity/influence and dependency policies. Terminal discovery, broader-to-narrower inference without independent evidence, cycles, incompatibility, unresolved semantics, and every nonpropagating adverse/conflict role are absent before weighting. A large multiplier can never cure failed eligibility.

## Mode separation

| Mode | Input and anchors | Output and current disposition |
| --- | --- | --- |
| **Common standing** | One common authorized input universe and constitutional Common anchor policy. Viewer identity is access/accountability only and cannot change nodes, anchors, value, availability, comparison, or trace. | No current `ContextualTypedLipschiTrust-Exp-1` Common release exists. All Common computation and acceptance parameters are unset, so propagation is unavailable. Any future release remains limited/reversible, subject-presented, non-enumerable, and separately reviewed. |
| **Recipient-relative** | One named recipient, proposition, authorized recipient roots and eligible direct experience. Its root mix is separately versioned. Direct evidence remains a labeled component; the walk cannot turn the recipient's adverse decision into portable negative mass. | No current person-facing release exists. A limited/reversible configuration would be distinct from Common. Material/high configuration additionally requires Common-independent runtime, candidate generation, tuning, validation, selection and approval; missing or exposed lineage makes Phase 2 unavailable. |
| **Internal experiment** | Separately authorized synthetic, historical, or scenario snapshot plus a preregistered anchor scenario. It has its own selection, snapshot, release, parameters, run namespace and explanation boundary. | This is the only enabled mode. Values and availability remain quarantined and cannot affect eligibility, access, ordering, rating, recommendation, disclosure, treatment, opportunity, or recipient action. |

Values from different modes, proposition/domain scopes, anchor policies, graph cuts, coverage boundaries, methods, or parameter sets are not comparable, cache-compatible, or interchangeable. Material/high runtime and its candidate space, objectives, cohorts, anchors, tuning runs, thresholds, validation artifacts, selectors, reviewers and approvers remain Common-independent even if a numerical result happens to match Common.

`ModeScope` is a fixed binding field outside the governed parameter-family map. A `ParameterSetVersion` is born scoped to exactly one Phase-1 mode and cannot change that scope through a successor. Presenting an Internal-experiment set to recipient-relative or Common Phase 1, or changing only `internal-experiment → recipient-relative → common`, fails schema compatibility before Phase 2/3 graph work; it is not a value that can be tuned, defaulted or rolled back.

### Recipient direct-experience transition

Recipient-relative computation additionally requires the exact `direct_experience_transition_policy_ref` from the parameter registry. Its immutable policy consumes an independently authorized, proposition-specific direct-experience sufficiency state—not elapsed time or interaction count alone—and returns borrowed-prior retention `β(s)` in `[0,1]`. The state record binds exposure and assignment, observation opportunity, support and task conditions, treatment confounding, coercion/retaliation, censoring, attribution, dispute, lifecycle and assessor authority.

Within one proposition/lifecycle chain, `β` is monotone nonincreasing along every permitted sufficiency transition. The portable-anchor component from `recipient_root_mix` is multiplied by `β(s)`; removed mass goes to a named `direct-experience-transition` sink and is never redistributed. At the policy's declared sufficient state, retention must reach its precommitted zero or subordinate cap and direct evidence must be the dominant separately labeled basis. A later material proposition, domain, authorization or lifecycle change creates a new four-phase chain rather than increasing `β` inside the old chain.

Eligible positive direct experience may enter only its declared recipient-local positive channel. Negative, cautionary, contradicted, disputed, missing and resolved-unfavorable direct experience remains in the nonpropagating adverse/conflict channel; it can narrow, withhold, change uncertainty or trigger review but never becomes negative seed or walk mass. Exposure-insufficient or censored states cannot claim observed inability; contested/coercive or attribution-uncertain states apply the policy's explicit unchanged/narrowed/withheld result. Missing, unsigned, expired, nonmonotone, count-only, scope-mismatched or adverse-mass-producing transition policy makes the entire recipient configuration unavailable before graph construction.

## Canonical arithmetic and ordering

The semantic oracle uses nonnegative reduced rational numbers, exact addition, multiplication, division, comparison and coordinatewise minimum. Durations and age buckets are integers. There is no random choice. Maps and reductions are ordered lexicographically by canonical byte encoding of mode, node ID, source ID, dependency ID, edge type, semantic-path ID and edge ID in that order where applicable. Duplicate keys, noncanonical encodings, overflow in a bounded implementation, or a nonfinite value are errors, not alternate orderings.

A `MethodRelease` may implement this semantic oracle using another pinned numerical environment only when it records a conservative per-coordinate error interval and proves the same categorical state, eligibility, stop depth, reason trace ordering and acceptance/refusal result. Exact rational full rebuild remains the oracle. A numerical tolerance can never hide a changed node, path class, category, withholding decision, explanation or ordering.

## Deterministic graph construction

### Anchors

The applicable immutable anchor policy supplies a finite nonempty list `(node_id, anchor_group_id, anchor_dependency_id, raw_anchor_weight)` with positive rational weights. Every anchor node must be eligible in the same snapshot, mode, proposition, domain, identity scope and time. Before normalization, node IDs are replaced by the canonical `ComputationalNodeKey` defined below. Copies at one `(ComputationalNodeKey, anchor_group_id, anchor_dependency_id)` retain their maximum weight, not their sum; multiple authorized anchor dependencies under one canonical principal/control budget must allocate one fixed policy-owned principal-anchor budget. Missing that budget, a conflicting key or alias/membership fan-out makes the run unavailable.

Let `h_k` be the exact retained policy allocation for computational node `k`. The normalized base anchor vector is

`a^base_k = h_k / Σ_j h_j`.

Thus `Σ_k a^base_k = 1`. Common and Internal experiments not modeling recipient transition use `a=a^base`, `A=Σ_k a_k=1` and transition loss `τ=0`.

Recipient-relative mode constructs separately normalized authorized channel vectors `a^portable`, `a^recipient-root` and `a^direct-positive` for every channel with nonzero `recipient_root_mix` weight `m_c`, where `Σ_c m_c=1`. Given the lawful sufficiency state `s`, it defines

`a_k = β(s)m_portable a^portable_k + m_recipient-root a^recipient-root_k + m_direct-positive a^direct-positive_k`,

`τ = (1-β(s))m_portable`, and `A=Σ_k a_k=1-τ`.

No remaining channel is renormalized: `τ` is the exact removed borrowed-prior mass and belongs to the `direct-experience-transition` sink. A missing nonzero channel, adverse material in the positive channel or a mix/policy digest mismatch refuses. There is no inferred, popularity-based, last-known, tenant-specific or library anchor fallback. Empty anchors, an unauthorized anchor, an anchor-policy digest mismatch, or an anchor concentration above a preregistered acceptance ceiling returns unavailable; it never falls back to a popular component.

### Edge, principal, dependency and time factors

For each edge, the complete parameter set supplies an edge-type attenuation `g(edge_type)` in `[0,1]`. Its time factor is either disabled, yielding `1`, or an exact bucket schedule:

`time(e) = retention(edge_type) ^ floor(age_T(e) / bucket_duration(edge_type))`,

where `retention` is rational in `[0,1]`, the duration is a positive integer time unit, and `age_T(e)` is the nonnegative age at the fixed represented-time cut. Lifecycle expiry and temporal semantic eligibility were already decided upstream; time weighting cannot restore an expired edge.

First define `z_e = affirmative_strength(e) × g(edge_type(e)) × time(e)`. The following **non-tunable pre-`W` transform** then runs in this exact order: influence-key resolution, dependency collapse, dependency-class discount, canonical-budget allocation, and only then `W`/transition construction. Implementations cannot commute these steps.

#### Canonical influence keys and grouping

Every eligible source node resolves from its authoritative provenance to exactly one `CanonicalInfluencePrincipalKey = (principal_kind, canonical_principal_id, authority_epoch)`, one `CanonicalInfluenceSourceClass`, and one `ControlDisposition`. Raw graph node ID is never an influence principal:

- a canonical human and every eligible membership, presentation alias, role, contribution, Claim, Artifact, Assessment or assertion subordinate to that human use `human(SubjectId, ParticipationEpochId, person_invalidation_epoch)`;
- an application/workload and its subordinate assertions use `application(ApplicationId, nonnull TenantId, controller_epoch)`; an institution, issuer, steward or other accountable nonhuman authority uses `nonhuman(authority_kind, canonical_authority_id, authority_epoch)`;
- a community source uses `collective(canonical_collective_authority_id, authority_epoch)` only for an assertion actually authorized to the collective; member assertions retain their human keys and membership count creates no collective mass;
- an Observation, Claim, Artifact, Credential, Event, Assessment, Trust assertion, Mapping, Derivation or policy object never becomes an independent principal merely by being a node: it inherits the accountable human/nonhuman/collective issuer or controller recorded by its source authority; and
- an anchor is seed mass, not a source-row principal. If an anchor authority separately sources an edge, it uses that authority's ordinary nonhuman or collective key.

Each principal has one canonical source class based on accountable authority (`human`, `application/workload`, `institution/issuer`, `collective`, or another schema-declared nonhuman class), not on whether the graph wrapper is an alias, membership, claim or artifact. Conflicting principal or source-class assignments, a source with no accountable authority, or two keys for one source node makes the snapshot unusable.

The transform also assigns every graph node one `ComputationalNodeKey`: a canonical influence-principal key for a canonical person/authority or any source-capable membership, alias or subordinate object under it; otherwise `object(node_id, version)` for a non-source terminal object. Both source and target coordinates use this function. Thus aliases, memberships and subordinate source objects do not create separate state-vector coordinates or rows; the protected source-node IDs remain only in lineage tags. A target presented later through an authorized alias is a projection of the canonical computational result, not another mass-bearing node. Missing, conflicting or privacy-unauthorized coordinate mapping refuses rather than retaining a raw alias row.

`ControlDisposition` is exactly one of:

- `known-independent`, making the budget key the principal key;
- `known-common-control(ControlGroupKey, control_epoch)`, making every lawfully known member share that one budget key;
- `provisional-or-contested(IdentityResolutionCaseId, case_epoch)`, making all candidates lawfully named by that case share one unresolved-case budget only when the sealed identity/influence policy authorizes this conservative containment;
- `authorized-opaque-group(OpaqueControlKey, control_epoch)`, usable only when an authorized influence-integrity process may provide equality/grouping without disclosing protected linkage; or
- `unknown-or-unavailable(reason_class)`.

No topology, name, alias similarity, tenant adjacency, timing or hidden-link probe may invent a grouping. `unknown-or-unavailable`, a contested case without a complete lawful candidate set, or protected linkage lacking authority to affect this output makes the affected class unavailable. When an opaque group is lawful, its key may affect internal budget equality but outward traces reveal only the safe group reason; otherwise protected facts have no effect. A provisional source is never presumed independent and hidden unrelated memberships are never queried.

The resulting `CanonicalBudgetKey` is the known control/opaque/case key when present and otherwise the principal key. Its canonical budget class is the principal's canonical source class for `known-independent`, `common-control` for a known group, `provisional-or-contested` for a resolution case, and `authorized-opaque-control` for an opaque group. These explicit group classes resolve mixed member source kinds without post-result choice. `unknown-or-unavailable` has no budget class and refuses. The immutable parameter value `canonical_principal_budget(class)` is applied once to that budget key, never once per node, alias, membership, dependency or row.

#### Dependency collapse and total budget allocation

For each canonical dependency `d`, canonicalize atomic route keys

`r = (budget_key, influence_principal_key, source_node_id, target_node_id, computational_source_key, computational_target_key, edge_type, semantic_path_id, control_dimensions)`

across the entire snapshot. Multiple copies at one route retain `max(z_e)`, not their sum. Let retained weights be `r_i`, `R_d = Σ_i r_i`, and `m_d = max_i r_i`. If `R_d = 0`, the dependency contributes zero; otherwise its single dependency budget is allocated as `c_i = m_d × r_i / R_d`. Adding copies, aliases, memberships, source nodes or routes cannot increase the dependency total above `m_d`.

Multiply each allocation by the exact discount `η(dependency_class(d))` to obtain `d_i`. `independent` is fixed at `1`; identical copies already add zero. Shared-Observation, shared-issuer, common-control, repeated-path or another declared class requires an explicit discount. Unknown, conflicting or absent classification refuses.

For one canonical budget key `q`, let its class budget be `B_q = canonical_principal_budget(class(q))` and let `H_q = Σ_{i:budget(i)=q} d_i` across **all** its source nodes, rows and dependencies. Allocate

`p_i = 0` when `H_q = 0`, otherwise `p_i = d_i × min(1, B_q / H_q)`.

Thus `Σ_{i:q} p_i ≤ B_q ≤ 1` regardless of alias, membership, subordinate-object, dependency or row fan-out. `principal_budget_sink_q = H_q - Σ_{i:q} p_i` and `unused_principal_budget_q = B_q - Σ_{i:q} p_i` are exact, distinct sink diagnostics. Dependency-copy and dependency-discount losses are also recorded before this sink. This transform is containment and attribution, not a claim of personhood, independence, guilt or complete coalition resistance.

### Row-substochastic transition

Sum the principal-budgeted atomic allocations by canonical computational coordinates as

`W_kl = Σ_{i:computational_source(i)=k,computational_target(i)=l} p_i`

and define

`P_kl = W_kl`

Every computational source row belongs to exactly one principal and budget key, so each row is substochastic and the **sum of all principal rows under one known control budget key** is at most `B_q ≤ 1`. Alias, membership and subordinate source-node count cannot change the matrix coordinates. Weak support remains weak; there is no per-node renormalization and no alias-specific row budget. A zero row remains zero. Unused principal budget, dependency collapse/discount loss, time loss, edge attenuation loss and later distance/row/clip loss remain separately recorded non-person sinks. They are not redistributed to popular neighbors, interpreted as adverse material, or used to alter anchors.

## Clipped restart computation

The complete parameter set supplies:

- restart probability `ρ` with `0 < ρ ≤ 1`;
- distance decay `δ` with `0 < δ ≤ 1`;
- hard maximum contributing depth `D`, a positive integer;
- canonical computational-node clip caps `C(class(k))` with `0 < C ≤ 1`; and
- optional convergence threshold `ε`, either disabled or a nonnegative rational.

Every computational node that has effective anchor mass must satisfy `C(class(k)) ≥ ρ a_k`; otherwise the parameters are incompatible. Let `B_max = max_q canonical_principal_budget(class(q))` and

`L = (1 - ρ) × δ × B_max`.

The propagation candidate requires `ρ < 1` and `L < 1`. `ρ = 1` is permitted only as the anchor-only/no-propagation comparator. Define coordinatewise `clip_C(y)_k = min(C(class(k)), y_k)`. Start at depth zero and iterate:

`x^(0) = clip_C(ρ a)`

`y^(k) = ρ a + (1 - ρ) δ Pᵀ x^(k-1)`

`x^(k) = clip_C(y^(k))`, for `k = 1 ... D`.

No final renormalization occurs: withheld, attenuated and clipped mass is meaningful sink mass and cannot be laundered back into surviving nodes. At every step the exact sink accounts are

`transition_sink_k = ρτ`,

`distance_sink_k = (1 - ρ)(1 - δ) Σ_u x^(k-1)_u`,

`row_sink_k = (1 - ρ)δ Σ_u x^(k-1)_u (1 - Σ_v P_uv)`, and

`clip_sink_k = Σ_v (y^(k)_v - x^(k)_v)`.

They satisfy the exact conservation check `Σ_v x^(k)_v + transition_sink_k + distance_sink_k + row_sink_k + clip_sink_k = ρ + (1-ρ)Σ_u x^(k-1)_u`. Define `initial_clip_sink = Σ_k(ρa_k-x^(0)_k)`; initialization satisfies `Σ_k x^(0)_k + ρτ + initial_clip_sink = ρ`, and anchor-cap compatibility requires `initial_clip_sink=0`. Failure is a computation error. Coordinatewise clipping is nonexpansive and the row-substochastic operator makes the iteration an `L`-contraction in L1. After each step, compute

`Δ_k = ||x^(k) - x^(k-1)||_1`

and the conservative fixed-point residual bound

`R_k = L × Δ_k / (1 - L)`.

If `ε` is enabled, execution stops at the first canonically ordered step with `Δ_k ≤ ε`; otherwise it executes exactly through `D`. It never executes beyond `D`. The run records actual contributing depth, `Δ_k`, `R_k`, whether the stop was `epsilon` or `hard-depth`, and whether the applicable acceptance ceiling was met. A hard-depth result is a declared truncated orientation with a residual bound, not an exact stationary value. Convergence, low residual, or a full mass total is not semantic or empirical validation.

## Confidence, uncertainty, coverage and withholding

The scalar `x_k` is an experimental orientation value at one canonical computational coordinate, not confidence and not evidence sufficiency. The method emits a structured uncertainty envelope with distinct, non-offsetting dimensions:

- numerical interval and exact residual bound;
- reachable eligible nodes and edges by depth and edge type;
- anchor-reachable mass, unreachable components, zero/sink mass and represented-time span;
- eligible, materially excluded and gap reason classes without disclosing protected existence;
- anchor, edge-type, time-policy and topology sensitivity from the preregistered counterfactual suite;
- anchor-group, source-node, canonical-principal, lawfully known control-group, application/tenant/issuer/funding/appointment where authorized, dependency, path-depth, edge-type and clipping concentration;
- canonical dependency coverage and every `unknown` or refused dependency state;
- empirical outcome interval and declared confidence level only when independently assessed outcomes and a preregistered uncertainty method exist; and
- limits from missing integrations, observation opportunity, exposure, support, censoring, legitimate pseudonymity and structurally underserved graph families.

Coverage fractions are emitted only when their denominators were fixed before result inspection; otherwise the output gives counts and `denominator-unavailable`. A dense graph is not high confidence and a sparse graph is not low standing. No composite uncertainty or average can offset a failed dimension.

Before a person-facing mode could be usable, its parameter set must explicitly set and pass current residual, coverage, concentration, privacy, fairness, calibration, explanation and complete like-unit residual-influence acceptance references. All are currently unset. An Internal experiment may preserve a failed candidate result under publication state `quarantined` with a failed evaluation disposition, but it cannot become a usable trust output.

The run is `unavailable`, or publication is `quarantined` with the exact failed evaluation disposition, as applicable, when any of the following occurs: unusable or stale snapshot; missing or invalid release/value; empty or invalid anchors; unresolved principal/control/dependency class; noncontraction; resource or trace budget exhaustion; deterministic replay failure; incremental/full-rebuild divergence; unbounded material uncertainty; missing prerequisite metric; breached acceptance ceiling; explanation failure; or policy, release, kill, privacy, fairness, Common-independence or residual-influence invalidation. A mandatory concentration dimension whose grouping is unknown, protected without computation authority, incomplete or stale is `unknown/not-measurable` and release-blocking; it is never guessed or omitted. Unavailability means “no justified propagated orientation,” not low standing or hidden adverse material. Direct evidence/no propagation remains available under its own authority.

## Positive-only adverse and conflict behavior

Negative, Cautionary, Contradicted, Disputed, Missing and Resolved-unfavorable material has the determinate roles in [negative and conflicting signals](negative-and-conflicting-signals.md): exclusion, block, narrowing, separate channel, uncertainty change or review. None becomes an edge weight, negative seed, subtractive mass, clip input or normalization term. Positive and adverse quantities never cancel.

If upstream policy excludes or blocks a positive relation because a scoped adverse finding establishes a missing required condition, the snapshot records the safe role and the edge is absent. A contradiction or dispute stays a dependency/review state and may make the affected output unavailable; the method never chooses the more numerous side. Missing material changes coverage or availability only under the public rule. Protected material unauthorized for the mode has no effect on value, confidence, availability, explanation, timing or downstream action. A separately authorized restricted process remains outside this output.

## Explanation trace

The full internal trace follows mass through the exact computation. Every atomic rational contribution carries

`TraceTag = (anchor_group, ordered_source_hops, depth)` where each

`SourceHop = (source_node_id, target_node_id, computational_source_key, computational_target_key, influence_principal_key, control_disposition, canonical_budget_key, control_dimensions, dependency_id, dependency_class, edge_type, semantic_path_id)`.

`control_dimensions` is an exhaustive typed map for every dimension required by the sealed monitoring/evaluation protocol—such as common controller, application, tenant, issuer, funding/appointment authority and collective/community—and each entry is exactly `known(key, epoch)`, `known-absent(authority)`, `unknown(reason)`, or `protected-unavailable(reason)`. Only lawfully admitted keys enter internal grouping. Unknown/protected state remains explicit; it is not replaced with source node or principal identity.

Tags survive time/edge attenuation, snapshot-wide dependency collapse, dependency discount, canonical-budget scaling, transition, restart layering and clipping. When a dependency is allocated across several source/principal routes, the exact `c_i`, `d_i` and `p_i` shares retain their route tags. Each iteration emits depth-zero restart atoms `ρa_k` with their anchor-group/channel tags and a `ρτ` portable-channel transition-sink atom. Phase 4 multiplies tagged transition atoms, not only the collapsed matrix scalar: crossing an input trace atom of mass `m` at coordinate `k` with route atom `p_i:k→l` emits exact pre-clip mass `(1-ρ)δmp_i` and appends that route's `SourceHop`; the sum of all such atoms plus restart atoms equals `y_l`. Each positive `y_l` clip scales all positive atomic tags at that coordinate by the same exact factor `x_l/y_l` and records clipped sink mass with the same pre-clip tags; zero `y_l` has no tags and no division. Dependency, principal-budget, distance, row, transition and clip sinks retain the dimensions that produced them. Tag sums must reconcile exactly with every `W_kl`, `P_kl`, `x_k` and sink account.

Mandatory additive concentration uses only this sealed trace and one fixed attribution convention. For a depth-`d>0` atomic final or sink mass `m`, each of its `d` ordered source hops receives exactly `m/d` in each source/principal/control/dependency grouping dimension; repeated occurrences of the same group are summed. Depth-zero mass is attributed entirely to its anchor group and contributes zero to source-hop denominators. Therefore, within each non-anchor dimension, the attributed masses partition the same depth-positive denominator exactly once. For dimension key `g`, `C_g` is the canonical sum of those shares; top-`k`, fractions and HHI use that exact preregistered denominator and canonical tie order. Unknown/protected entries form an explicit unknown bucket only for diagnostic reconciliation and cannot satisfy a mandatory known-group metric. This equal-hop additive convention is bookkeeping, not a causal influence claim. Causal ablation is a separate, predeclared and separately sealed rerun that removes the authorized group at selection or transition construction, preserves all other fixed rules, and records the changed topology and result. An additive share cannot substitute for ablation and an ablation cannot rewrite the original trace.

The run record binds the complete protected trace digest and all grouping epochs. An outward explanation is a privacy-minimized projection of that trace, never a recomputation. It names mode, proposition/domain, snapshot time, exact method/parameter/release IDs, anchor policy and concentration, contributing depth/path classes, semantic mappings and stops, dependency and safely disclosable source/control concentration, unknown required dimensions, coverage, uncertainty, sensitivity, residual, limitations and safe exclusion/gap reasons. It cannot expose another person, hidden linkage or protected source. If the full trace exceeds its preregistered fail-closed resource budget, omits a required atomic dimension, does not reconcile, or cannot support the minimum faithful authorized explanation, the result is unavailable; top-k truncation cannot silently stand in for full lineage.

Counterfactual explanations rerun a separately sealed perturbation specification against the same immutable snapshot and exact pair. They do not delete a protected input from a live result, query hidden membership, or modify the original trace. Repeated probes remain subject to leakage and access budgets.

## Full rebuild, incremental execution and replay

Deterministic full rebuild through all four phases is the correctness oracle. Reuse of a prior row, principal allocation, control group, path bucket, component or partial iteration is allowed only when every canonical dependency, principal/group key and controlling policy/release digest is identical. A changed snapshot, anchor policy, method or parameter set creates a new chain; an in-place update is forbidden.

An incremental candidate must produce the same eligible membership, canonical transition matrix, anchor vector, stop depth, exact rational node/sink values, uncertainty dimensions, explanations, lifecycle state and refusal as a full rebuild. The semantic equivalence tolerance is zero. Implementations using an approved approximate numerical environment must additionally satisfy their release-pinned numeric interval while preserving exact categorical equality. Unexplained divergence invalidates the incremental generation and triggers full rebuild or unavailability; results are never voted or averaged.

Historical replay uses the original four artifacts, exact release, parameters, anchors, source cut and retained implementation/numerical artifacts. It reproduces the old run or returns `unavailable-source`/`unavailable-artifact`; it does not assert current eligibility, reactivate an old release, bypass suspension, or resurrect erased material. Every cache, result and explanation key contains the complete four-phase identities plus method, parameter and activation epoch.

An identity merge, split, unlink, participation-epoch change, controller change, `IdentityResolutionCase` transition, opaque-group rotation or newly lawful/withdrawn grouping advances the corresponding identity/influence invalidation epoch. It invalidates the Phase-1 selection, Phase-2 snapshot and principal/control digest, every referencing Phase-3 specification, transition matrix, trace, metric, run and projection before reuse. Rebuild resolves keys from current authoritative provenance; it never edits an old key or reallocates an old run.

## Canonical-principal acceptance fixtures

Every validation-candidate `MethodRelease` binds byte-pinned fixture inputs, expected artifacts and SHA-256 or equivalently strong canonical digests for this transform. At minimum the fixture suite contains:

1. `principal-single-source`: one human principal, one source node, mixed shared and independent dependencies, one clipped target and exact expected principal allocation, `P`, node/sink values and principal-aggregated trace;
2. `principal-alias-membership-fanout-N`: the identical authoritative evidence/control reality represented through `N` aliases, memberships and subordinate Claim/Artifact nodes spanning raw graph node classes but the same human principal and canonical source class; and
3. `known-and-unresolved-control`: two source nodes under one human principal, two principals under one known controller, one complete provisional/contested case, one source whose primary budget grouping is unknown, one runnable source with a known primary budget but an unknown mandatory secondary control dimension, one shared dependency and a clipped target.

Fixtures 1 and 2 must have byte-identical canonical principal/dependency allocation, transition matrix, node/sink outputs, stop state and principal-aggregated trace. Their protected full traces may retain different source-node IDs, but canonical projection removes only that representational dimension and must be byte-identical; no result-affecting difference may remain. In fixture 3, unknown primary grouping must make Phase 2/3 refuse before `W`; the separately runnable known-primary/unknown-secondary case must derive every mandatory source/principal/known-control `C_g`, HHI, top-`k` and sink denominator solely from its sealed trace, while the unknown secondary dimension is exactly `unknown/not-measurable`, remains quarantined and blocks release.

Input reordering is byte-invariant. Mutations that omit or change a principal key, allocate the class budget per node, reorder grouping after dependency collapse, mark unresolved control independent, drop a required trace dimension, fail to invalidate a merge/split, or substitute additive share for causal ablation must make Phase 2/3 refuse or make the byte fixture fail. These are conceptual acceptance artifacts; no implementation or production validation is claimed.

## Non-tunable constitutional invariants

The following are categorically outside the parameter registry: external `ModeScope`; consent and derivation authority; privacy and observable noninterference; semantic and mapping-path eligibility; lifecycle and canonical-principal/control grouping rules; identity/influence integrity; purpose, proposition, domain and consequence limits; Common input-universe and subject-presented/non-enumeration rules; Common-independence for material/high runtime and design lineage; positive-only propagation and adverse/conflict roles; evidence sufficiency and substantive-assessment separation; complete residual-influence accounting; output/disclosure authority; contest, correction and remedy; immutable four-phase ordering; immutable release/run-boundary activation; deterministic full rebuild as oracle; and direct evidence/no propagation as the production target and possible winner.

No multiplier, threshold, override, emergency action, operator, tenant, customer, payer, application or library may tune these invariants. A requested change to one is a constitutional/policy revision with renewed review, not a parameter change.

## Evidence boundary

This contract defines a falsifiable mathematical target and safe failure behavior. It does not select production values, storage, graph engine, numerical library, service, schema, endpoint, dependency, deployment, output band, threshold or universal rank. Numeric choices other than mathematical identities remain unset until preregistered evidence and authorized review justify one exact experimental `ParameterSetVersion`. If no safe and useful set beats direct evidence/no propagation, this method is rejected.
