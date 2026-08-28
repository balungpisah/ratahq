# RataHQ OKF 0.2 Stage 11 renewed cold adversarial review

Reviewed commit: `46eaabbd4ff862b78f527d0d7ee0e85e852b4bc2`

Review workspace: `/tmp/ratahq-stage11-cold-review-2pJVMSbs/repo`

Finding counts: **0 Blocker, 2 Major, 1 Minor, 4 Note**.

Unresolved Blocker IDs: none

Unresolved Major IDs: SP-MAJ-01, SP-MAJ-02

Final verdict: **Not ready for Stage 11 completion; two load-bearing semantic contradictions remain.**

## Scope, isolation, and evidence boundary

I reviewed a unique clone outside the source repository, detached at the full commit above. Before and after the review, `git rev-parse HEAD` returned the exact reviewed commit, `git status --short --branch` returned only `## HEAD (no branch)`, and both working-tree and index diffs were empty. The source checkout was independently observed clean on `main` at the same commit. I made no repository edit, checkout, commit, staging operation, or other source mutation.

I read the complete user brief; `PLAN.md`; `GATES.md`; all five Stage-11 leaf/node gate ledgers; all ten Stage-11 cards; the search ledger; the historical trust-propagation research; all 17 named consumers; vocabulary, index, and log; the decision checker; its 76-mutation suite; the review verifier and its 14-mutation suite; the aggregate shell gate; the relevant schema/test surfaces; the exact rejected 240-line first report; and its ordered reconciliation. I also inspected the repair diff from `7b7c1bcc97241b4909a5d5c8d85aa6f562a2dc39` to the reviewed commit.

The full isolated aggregate completed with `ALL_STANDING_PROPAGATION_GATES_OK`. That establishes documentation shape, links, declared counts, immutable historical evidence, mutation coverage, and historical structural compatibility. It does not establish semantic correctness, behavioral execution, empirical utility, attack resistance, or production readiness; the repository's checker says the same.

The prior-art audit was brownfield and evidence-bounded. I verified the retained arXiv metadata and the load-bearing Solidago/LipschiTrust claims against the official arXiv record/full text, and checked the official records for MeritRank, Evidence-Based Subjective Logic, and SybilSCAR. The source claims remain properly separated from RataHQ synthesis and untested intuition. The search contract is reproducible as a bounded inventory, but it is intentionally not a literature-completeness study. I did not treat current web search, paper deployment elsewhere, or repository prose as empirical validation of RataHQ.

## Executive assessment

The stage makes a disciplined experimental decision: `ContextualTypedLipschiTrust-Exp-1` is the sole propagation candidate for preregistered offline and non-person-affecting shadow falsification, while direct evidence/no propagation remains both the only authorized production-target disposition and a legitimate experimental winner. The choice is defensible as an experiment because the computation is deterministic, clipped, restartable, positive-only, hard-depth bounded, sink-accounted, governed, and explicitly compared with simpler baselines. It is not a production selection.

Most of the first review's repairs are real. The tree now contains a snapshot-wide principal/control budget, complete source-hop tags, a direct-experience transition family, external `ModeScope`, bounded-inventory research wording, and non-serving production-target wording. Release, rollback, governance, Common-independence, simulator, privacy, adverse-signal, and no-propagation boundaries remain unusually explicit.

Two repaired load-bearing areas nevertheless fail semantic counterexamples:

1. the new `ComputationalNodeKey` collapses substantively distinct source-capable Claims, Artifacts, Assessments, and similar objects onto their common issuer/principal coordinate for both incoming and outgoing edges, thereby creating compositional walks that do not exist in the sealed typed graph; and
2. the computation excludes depth-zero restart mass from every source/principal/control denominator, while monitoring requires those same grouped postings to reconcile to the full final-output or sink total, including anchor-origin postings.

The first defect can transmit standing along an unauthorized invented route. The second makes the mandatory concentration gate non-executable under one canonical interpretation. Both are conceptual, not merely implementation omissions, and both survive every textual/mutation gate. Stage 11 therefore cannot close G80/I7 at this commit.

## Accepted repair audit

| Prior finding | Semantic disposition at this commit |
| --- | --- |
| `SP-MAJ-01`, canonical-principal accounting | **Partially repaired, still unresolved.** The budget allocation and refusal rules are executable, but the chosen state-coordinate collapse conflates principal accounting with typed graph identity and creates false paths. See current SP-MAJ-01. |
| `SP-MAJ-02`, trace-derived concentration | **Partially repaired, still unresolved.** The trace now retains the necessary source/principal/control/dependency fields and pins equal-hop attribution, but computation and monitoring disagree on whether restart mass belongs in non-anchor denominators. See current SP-MAJ-02. |
| `SP-MAJ-03`, direct-experience displacement | **Resolved.** The registry contains a digest-bound transition-policy family; sufficiency is not count/time alone; `beta(s)` is monotone; removed portable mass enters a named sink; adverse evidence cannot enter walk mass; missing/incompatible policy refuses. |
| `SP-MIN-01`, mode both invariant and parameter | **Resolved.** `ModeScope` is an external Phase-1 discriminator, copied for byte equality and excluded from the 22 families; cross-mode presentation/successorship is schema-invalid before graph construction. |
| `SP-MIN-02`, literature-completeness overclaim | **Resolved.** G74, the ledger, and synthesis consistently claim only complete accounting of the bounded fetched inventory plus six direct additions. Threat evidence is separated from algorithm ranking and zero/irrelevant results remain visible. |
| `SP-MIN-03`, present-tense serving claim | **Resolved.** The cards consistently describe a production-target disposition and state that no implemented production surface is claimed. |
| `SP-NOTE-01` through `SP-NOTE-04` | **Retained and reverified.** They are recorded below as current bounded findings, with the two Major exceptions made explicit. |

## Algorithm, computation, and research audit

The research ledger accounts for 31 deduplicated deterministic-client records and six separately verified direct sources. Seven isolated reads retain two full-text and five abstract-only levels. The bare-category widening that returned unrelated records is disclosed; the direct/Bayesian screen's zero result is preserved. The family comparison covers typed restartable Markov, PPR/EigenTrust-like, bounded-influence/Solidago, path/flow, Sybil/community, direct/Bayesian/nonpropagating, bounded depth, and no propagation. The algorithm-candidate and threat/monitoring score tables are separated.

Choosing a clipped-restart family for falsification is reasonable, but the evidence supports only that it is a useful candidate to try. Solidago's contraction, modularity, single-user vouch-removal bound, synthetic/data evaluation, and reported Tournesol use do not validate RataHQ's typed human-standing semantics, coalition resistance, governed anchors, fairness, or direct-experience transition. The cards preserve those limits and forbid importing donor numeric defaults.

The exact recurrence, rational arithmetic, deterministic ordering, no-renormalization sinks, hard depth, residual bound, positive-only behavior, full-rebuild oracle, zero semantic divergence for incremental execution, and refusal conditions are internally coherent after a transition matrix and trace semantics have been fixed. The false-coordinate and denominator defects below occur before or around that coherent recurrence; convergence cannot cure them.

## Complete parameter-family audit

All 22 required families are present exactly once as rows:

1. `anchor_policy_ref`
2. `recipient_root_policy_ref`
3. `recipient_root_mix`
4. `direct_experience_transition_policy_ref`
5. `edge_type_attenuation`
6. `canonical_principal_budget`
7. `dependency_discount`
8. `time_decay_schedule`
9. `restart_probability`
10. `distance_decay`
11. `max_contributing_depth`
12. `node_clip_cap`
13. `convergence_epsilon`
14. `residual_acceptance_ceiling`
15. `coverage_acceptance_profile_ref`
16. `concentration_acceptance_profile_ref`
17. `sensitivity_suite_ref`
18. `empirical_uncertainty_ref`
19. `residual_influence_tolerance_ref`
20. `trace_resource_budget`
21. `execution_resource_budget`
22. `incremental_execution_mode`

Each family has meaning/unit, bounds, experimental default or explicit unset/refuse state, scope/phase, unsafe interactions, owner/approval, metric prerequisites, and successor/expiry behavior. Only time decay disabled, convergence epsilon disabled, and full-rebuild-only incremental execution are experimental starting choices. `ModeScope` remains external. All other uncalibrated numeric and policy-bearing values remain unset. The only registry defect I found is the bounded type-layer ambiguity in SP-MIN-01.

## Release, tuning, governance, monitoring, and simulator audit

Method and parameter records are immutable and signed. The lifecycle is append-only; activation occurs only at a run boundary; stale or mixed instances fail closed; suspension fences publication; rollback is a separately approved successor; emergency actions may only narrow, disable, force unavailable/no propagation, or shorten scope/expiry. Cache, projection, replay, explanation, and invalidation consequences are explicit. Proposal, validation, independent review, approval, activation, suspension, and retirement are separated; dual control, public manifests, anti-targeting, review expiry, Common-blind development, and affected-party/remedy roles are preserved.

Monitoring covers distribution, source/principal/control/dependency concentration, anchors, edge types, path/depth, reach, newcomer/marginalized cohorts, balance, popularity, calibration, uncertainty, false-positive flags, disputes/remedies, successor deltas, drift, identity budgets 1/10/100/1,000, reciprocal rings, dense clusters, patient infiltration, whitewashing, deletion, on/off behavior, bursts, public-manifest adaptation, and captured anchors. Responses act on methods/output classes and never automatically become adverse person facts.

The simulator freezes manifests, seeds, baselines, graph/attack generators, outcomes, harm measures, thresholds, and multiplicity rules before held-out results. It compares the selected candidate with zero-start, direct-only, no-propagation, Bayesian/direct, PPR/EigenTrust-like, community aggregate, and bounded-depth alternatives. All 21 named scenarios are present. Scenario SP-16 would reject a plausible unauthorized semantic chain and SP-21 exercises source/principal/controller/dependency/clipping attribution, but neither scenario is an executed behavioral artifact at this conceptual stage. SP-21 also lacks the anchor-only/depth-zero denominator fixture and the distinct-same-principal intermediate-object fixture that falsify the current contracts.

## Consumer and nonimplementation consistency

All 17 named consumers link the Stage-11 authorities and reconciliation. External `ModeScope`, direct-experience transition, trace attribution, production-target wording, Common-independence, adverse-signal separation, release control, and nonaccusatory monitoring are consistent across those consumers. Vocabulary, index, and log distinguish method, parameter set, run, mode, canonical principal/budget/node key, additive trace, transition policy/sink, and production-target disposition.

The exception is substantive rather than a missing link: `typed-trust-graph.md` says Claims, Artifacts, Assessments, memberships, aliases, and other conceptual classes remain distinct and that flattening must prove harmless, while the computation maps every source-capable subordinate object to a principal coordinate for both source and target. `semantic-path-composition.md` requires whole-path authorization and states that additive attribution cannot create new semantic authority. That makes SP-MAJ-01 a cross-consumer contradiction.

The stage consistently claims no implementation, production service, numeric production calibration, empirical validation, attack-prevention proof, universal rank, or authorization for person-facing propagation. The aggregate's passing result does not change that evidence level.

## Findings

#### SP-MAJ-01 — Principal-coordinate collapse invents typed paths that are absent from the sealed graph

Severity: Major.

Evidence:

- `knowledge/trust/standing-propagation-computation-contract.md:115-125` correctly assigns a single accountable influence principal to every source, but line 125 then uses that principal as the `ComputationalNodeKey` for any source-capable membership, alias, Claim, Artifact, Assessment, assertion, or other subordinate object. It explicitly applies the same function to both source and target coordinates and removes the distinct rows.
- Lines 141-165 retain raw source/target IDs only in route lineage, then sum every allocation by those collapsed computational coordinates into `W_kl` and set `P_kl=W_kl`. Matrix multiplication therefore permits any incoming mass at the shared coordinate to leave through every outgoing row folded into that coordinate, regardless of which raw object received the incoming mass.
- `knowledge/trust/typed-trust-graph.md:19-34` keeps Claim, Artifact, Assessment, membership, alias, person, authority, and other node classes conceptually distinct; it says flattening must prove harmless and warns that a convenient implementation graph must not redefine the product model. One-human influence accounting is separate from independent evidence-source and semantic-object identity.
- `knowledge/ontology/semantic-path-composition.md:33-39,53-59` requires the whole directed path, purpose/authority intersection, and composed relation class to be approved. It says atomic trace allocation cannot create new semantic authority.
- The canonical-principal fixtures at computation lines 263-273 test one representation against `N` aliases/memberships/subordinate objects under *identical authoritative evidence/control reality*. They do not test two substantively different objects from one issuer with different incoming and outgoing edges. SP-16 says such an unauthorized plausible chain must fail, but there is no behavioral fixture proving the selected coordinate rule meets it.

Minimal exact counterexample:

Let `a`, `claim_1`, `claim_2`, and `t` be distinct eligible typed nodes. The sealed graph has only `a -> claim_1` and `claim_2 -> t`. `claim_1` and `claim_2` are separate claims controlled by the same principal `q`; there is no `claim_1 -> claim_2` edge and no approved composed path from `a` to `t`. With `rho=1/2`, `delta=1`, unit retained route allocations, no active clip, and hard depth two, the typed graph gives `t=0`. The specified coordinate mapping makes both claims equal to `q`, creates matrix edges `a -> q` and `q -> t`, and gives `t=1/8` at depth two. I reproduced these values with exact rationals outside the repository.

Consequence/disposition:

The repair prevents budget multiplication but can redirect mass across unrelated evidence objects, propositions, semantic routes, or roles merely because they share an issuer/controller. This is not just an explanation defect: it changes the transition matrix and can produce positive orientation where the authorized typed graph contains no path. Upstream per-edge eligibility cannot authorize a novel cross-edge composition that did not exist before coordinate collapse. The selected experimental computation is therefore not exact at its semantic boundary. This Major remains unresolved and blocks G75, G78, G80, C1/C4/C7, I1/I7, and any claim that SP-16 is satisfiable by the current oracle.

The repair should separate three notions: raw semantic state coordinate, accountable influence-principal/control budget key, and presentation alias. Substantively distinct source-capable objects must retain distinct state/row continuity unless they are proven representationally equivalent under a typed invariant. The single principal/control budget can still be allocated across all of their outgoing routes without merging their incoming state. If any collapse is retained, its equivalence relation must prove identical incoming/outgoing semantic behavior, path authority, lifecycle, scope, and explanation—not merely common control.

Falsifying check:

Add a byte-pinned family with two distinct source-capable objects under one principal: one receives an eligible edge from an anchor, the other has an eligible edge to a target, and there is no eligible edge or approved composed path between them. The target must remain exactly zero. Then add an explicitly representational alias pair whose full typed incoming/outgoing semantics are declared equivalent; only that pair may collapse byte-identically. Mutations that replace object coordinates with the principal key, join different `semantic_path_id` chains at a principal, or let incoming mass exit another subordinate object's row must fail Phase 2/3 or the full-rebuild oracle.

#### SP-MAJ-02 — Restart mass has contradictory mandatory concentration denominators

Severity: Major.

Evidence:

- `knowledge/trust/standing-propagation-computation-contract.md:237-247` gives each atom `(anchor_group, ordered_source_hops, depth)`. It emits depth-zero restart atoms every iteration and explicitly says depth-zero mass belongs entirely to its anchor group, contributes zero to source-hop denominators, and that each non-anchor grouping partitions the same **depth-positive** denominator.
- `knowledge/operations/propagation-observability-and-attack-monitoring.md:28-45` instead defines an atomic tuple with `source_node_id` and says an anchor-origin posting uses its exact anchor node. It requires source/principal/control concentration to group these terminal postings.
- Monitoring lines 47-51 define `C_total` as all postings in the named output/sink ledger, require it to equal the corresponding exact node-output or sink total, and require grouping the same postings by source node, principal, controller, application, tenant, issuer, funding, and appointment to reconcile to that identical total.
- The core metric at monitoring lines 61-68 repeats that the exact final-output or named sink ledger is the denominator. SP-21 lines 182-190 likewise requires each group-by denominator to equal its named node/sink total.
- The computation simultaneously says an anchor is seed mass, not a source-row principal (`standing-propagation-computation-contract.md:121`). Monitoring does not define a canonical principal/control value for pure anchor mass that both respects that rule and reconciles the full ledger.

Minimal exact counterexample:

Use one eligible anchor, `rho=1/2`, no outgoing edges, and a compatible cap. The exact final node-output total is `1/2`. The computation's source/principal/control denominator is zero because every atom is depth zero and has no `SourceHop`. Monitoring requires the source-grouped terminal postings, using the anchor node, to total `1/2` and requires the principal/control group-bys to reconcile to the same `1/2`. Both contracts cannot be true. With ordinary paths, the mismatch persists as full output versus depth-positive output rather than zero versus nonzero.

Consequence/disposition:

The repaired trace contains the necessary fields for propagated hops, but there is no single canonical answer for mandatory concentration fractions, top-k, or HHI when restart mass is present—which is every nonzero run. An implementation must either violate the computation's fixed equal-hop convention, violate monitoring/SP-21 reconciliation, invent an anchor-as-source principal/control mapping, or use different undeclared denominators. Because concentration is a conjunctive release gate intended to detect source/control domination, this reopens the executable-metric failure in the first report. It is a Major and blocks G77, G78, G80, M1/M2/M5/M6/M7, C4, I1/I7, and the assertion that SP-21 is exact.

Choose and state one convention. The least misleading option is to keep anchor mass in the separately named anchor dimension and define every source/principal/control/dependency metric over an explicitly named depth-positive terminal denominator, with node-output reconciliation expressed as `depth-zero anchor mass + depth-positive attributed mass = full terminal total`. Alternatively, define a typed pseudo-source/principal/control attribution for anchor mass everywhere, but that would change the present rule that anchors are not source-row principals. Each output and sink query must declare which denominator it uses.

Falsifying check:

Add exact anchor-only, anchor-plus-one-hop, and clipped/sink fixtures. For every terminal ledger, separately assert full total, depth-zero anchor total, and depth-positive source-hop total. Every group-by must reconcile to its declared denominator, and their partition must reconcile to the full total without double counting. Mutations that substitute full output for depth-positive mass, assign an undeclared principal to anchor mass, drop restart atoms, or reuse one HHI denominator for a different ledger must fail trace validation and release-metric completeness.

#### SP-MIN-01 — Four registry rows double-wrap their governed state type

Severity: Minor.

Evidence:

- `knowledge/trust/standing-parameter-registry.md:24-32` defines `GovernedState<T>` and says every payload type shown in the tables is carried inside `GovernedState<...>` in serialization unless the row is a categorical fixed invariant. It also says the tables show the selected payload type separately.
- Rows 43, 44, 98, and 102 nevertheless show `GovernedState<DigestRef<RecipientRootPolicy>>`, `GovernedState<ExhaustiveMap<...>>`, `GovernedState<PositiveRational01>`, and `GovernedState<DigestRef<UncertaintyMethod>>` as the selected payload type. None is labeled a categorical fixed invariant.
- Applying the global rule literally yields `GovernedState<GovernedState<T>>` for those four rows, while reading the row literally yields one layer and makes them inconsistent with the other 18 rows. The checker only extracts row names and required phrases; it does not type-check serialized schemas.

Consequence/disposition:

The 22-family inventory and governance intent are complete, and this does not authorize a missing or defaulted value. It does, however, leave two conforming serializers/validators with different shapes and state semantics, particularly around `not-applicable` and `unset/refuse`. This is a bounded exact-schema defect and does not by itself block the conceptual selection.

Make every table row name only payload `T`, relying on the single global `GovernedState<T>` wrapper, or explicitly mark the four rows as already wrapped and exempt them from the global rule. Prefer the former for uniformity.

Falsifying check:

Materialize canonical serialized fixtures for all 22 families in every permitted state. Each must contain exactly one governed-state discriminator; nested state wrappers, omitted state wrappers, duplicate state positions, and a row-specific interpretation must be schema-invalid. A mutation that adds `GovernedState` back into one selected-payload cell must fail the registry checker.

#### SP-NOTE-01 — The clipped-restart recurrence remains numerically coherent within its corrected semantic boundary

Severity: Note.

Evidence:

Exact nonnegative rational arithmetic, deterministic canonical ordering, row-substochastic transition, `L=(1-rho) delta B_max < 1`, coordinate clipping, hard maximum depth, optional early stop, exact transition/distance/row/clip sinks, no final renormalization, residual bound, and zero-tolerance full-rebuild equivalence remain explicit in the computation contract. The aggregate and mutations preserve those textual rules.

Consequence/disposition:

Retained bounded finding. Once SP-MAJ-01 supplies semantically lawful state coordinates and SP-MAJ-02 supplies one trace denominator contract, the recurrence is a coherent falsifiable numerical oracle. This says nothing about useful outcomes, fairness, anchor legitimacy, coalition resistance, calibration, implementation, or production fitness.

Falsifying check:

Property-test exact mass conservation and the L1 contraction bound over rational graphs after the corrected coordinate construction; compare independent full rebuilds byte-for-byte; and include clipping, zero rows, transition loss, hard-depth truncation, and epsilon-stop cases. Any semantic/path difference must remain a categorical failure rather than an accepted numerical tolerance.

#### SP-NOTE-02 — Release, rollback, emergency control, and Common-independence remain fail closed

Severity: Note.

Evidence:

The release and governance cards retain immutable signed pairs, append-only lifecycle, atomic run-boundary activation, no mid-run changes, instance attestation, stale-state refusal, successor-only rollback, narrowing-only emergency restrictions, kill behavior, cache/projection invalidation, historical replay limits, separated roles, dual control, public manifests, anti-targeting, review expiry, and Common-blind material/high development and runtime lineage. External `ModeScope` removes the prior ambiguity.

Consequence/disposition:

Retained bounded finding. These controls contain present risk because Internal experiment is the only enabled mode and no implementation is authorized. They do not cure an invalid experimental oracle, and a green governance process cannot approve a pair while the two Majors remain unresolved.

Falsifying check:

Attempt cross-mode succession, mid-run pair change, stale-instance use, reactivation of an old ID, rollback without a new successor, emergency influence increase, targeted favorable parameterization, Common-informed material/high tuning, and publication after missing telemetry. Every case must terminate in refusal, quarantine, direct/no propagation, or unavailable with immutable audit evidence.

#### SP-NOTE-03 — Monitoring and simulation remain broad, privacy-bounded, and nonaccusatory outside the denominator defect

Severity: Note.

Evidence:

Monitoring and the 21 scenarios cover all named distribution, balance, attack, calibration, fairness, privacy, uncertainty, dispute, harm, drift, and reversion obligations. Protected-known groups remain internally opaque; unknown required grouping blocks advancement; additive accounting is distinguished from causal ablation; detector/anomaly state cannot become identity, evidence, eligibility, or a person allegation. Simulator manifests and seeds are deterministic and frozen prospectively.

Consequence/disposition:

Retained bounded finding subject to SP-MAJ-02. The catalogue is conceptually broad and appropriately cautious, but no monitor or simulator is implemented or empirically validated. Structural presence of 21 scenario headings and passing string mutations is not behavioral proof.

Falsifying check:

After repairing denominators, execute all 21 fixtures with byte-pinned manifests, independently reproduce all terminal postings and safe states, inject every declared tag/authority/telemetry mutation, and verify that no output, error, timing, label, or response leaks protected linkage or becomes an adverse person fact.

#### SP-NOTE-04 — Direct evidence and no propagation remain legitimate winners; empirical claims remain bounded

Severity: Note.

Evidence:

The method-selection, falsification, simulator, governance, stress-scenario, consumer, index, log, and vocabulary cards consistently make direct/no propagation a first-class comparator and the only authorized production-target disposition. Ties favor the safer/simple baseline; missing lawful outcomes, unknown dimensions, breached ceilings, unfair exclusion, privacy leakage, semantic instability, or an unbounded effect reject propagation. Paper results, convergence, simulation, documentation, and another system's deployment are explicitly not RataHQ validation.

Consequence/disposition:

Retained bounded finding. The selected experiment has not won an empirical decision, no person-facing configuration is available, no numeric production values are justified, and no production surface is claimed. The present two Majors require repair and another exact-commit review before even the conceptual Stage-11 gate can close.

Falsifying check:

Pre-register independent outcomes, exposure/support/censoring treatment, safe baselines, graph families, harm measures, like-unit tolerances, fairness/privacy thresholds, and stopping rules before held-out results. If direct/no propagation ties or wins, or any safety dimension is missing/unknown/breached, the system must reject propagation without post-hoc search or relabeling. Any text or manifest that calls simulation, convergence, this review, or external deployment production validation must fail.

## Final disposition

The experimental/production disposition, research limitations, 22-family inventory, external mode, direct-experience transition, release/governance system, monitoring breadth, 21-scenario suite, consumer wiring, and nonimplementation/nonempirical boundaries are substantially complete. The exact computation and mandatory trace-monitoring contract are not.

Stage 11 should remain open. Repair SP-MAJ-01 by retaining semantic-object/path continuity independently of principal/control budgeting; repair SP-MAJ-02 by defining disjoint anchor and depth-positive concentration denominators with an exact reconciliation identity; repair SP-MIN-01's one-layer state schema; mutation-test the new counterexamples; run the full aggregate; and commission another independent detached exact-commit review. No production implementation or empirical claim is authorized by this report.
