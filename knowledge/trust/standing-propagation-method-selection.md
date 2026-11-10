---
type: Decision
title: Standing propagation method selection
description: RataHQ selects one clipped restart propagation family for falsification only while direct evidence/no propagation remains the sole authorized production-target disposition.
tags:
  - trust
  - standing
  - propagation
  - decision
status: draft
normative_stability: superseded
mechanism_maturity: candidate
evidence_level: prior_art_supported
---

# Standing propagation method selection

> **Superseded for production, 2026-11-10.** The production-target disposition below (direct evidence/no propagation) was replaced by the owner's written [live trust risk acceptance](live-trust-risk-acceptance-2026-11-10.md); RataHQ serves live trust opinions computed by [evidence-flow trust](evidence-flow-trust.md). `ContextualTypedLipschiTrust-Exp-1` stays selected only for offline falsification, stays rejected by both campaigns, and did not go live. The decision below is kept as the record of what was selected on 2026-08-28.

## Decision

RataHQ selects exactly one propagation path for offline and shadow falsification: **`ContextualTypedLipschiTrust-Exp-1`**, a typed, contextual, clipped, restartable and hard-depth-bounded member of the LipschiTrust/EigenTrust/PageRank family.

The disposition is exact:

- **Experimental:** selected for preregistered offline simulation and non-person-affecting shadow evaluation only.
- **Production target:** no propagation method is selected. The only authorized production-target disposition is direct evidence/no propagation; this is a target-state constraint, not a claim that a production surface exists.
- **Promotion:** unavailable until the complete [propagation falsification protocol](propagation-falsification-protocol.md) passes against the strongest safe baseline and a separately governed production release is approved.

This decision selects a method family and evaluation target, not a service, dependency, schema, endpoint, deployment, numeric parameter set, rating form, or universal human rank.

## Selected family signature

The candidate is recognizable only when all of these properties hold together:

1. **Typed contextual input:** one immutable [Eligibility Snapshot Record](../architecture/derivation-view-and-rebuild.md#eligibility-snapshot-record) contains only affirmative, active, authorized relationships whose semantic and dependency roles permit propagation for the exact proposition, mode, domain, time and graph family. Eligibility is complete before weighting.
2. **Governed anchors:** a versioned, nonempty pretrust/restart distribution comes only from the applicable constitutional anchor policy. An algorithm cannot invent, infer, optimize or repair anchor legitimacy.
3. **Row-substochastic outgoing influence:** an eligible source's propagating mass is bounded across its outgoing relations; unused mass goes to an explicit non-person sink/restart rather than being redistributed secretly to popular neighbors.
4. **Clipped restart iteration:** each step combines the immutable anchor contribution with attenuated inbound eligible mass, then applies a declared per-node influence clip. The canonical computation contract owns the exact symbolic formula, ordering and convergence semantics; this card imports no paper default.
5. **Hard depth and residual:** a governed maximum contributing depth bounds trust ripple and explanation. Execution may stop earlier only under the declared deterministic convergence rule; it records residual mass/error and never presents a truncated result as an exact fixed point.
6. **Canonical dependency accounting:** copied claims, shared Observations, correlated issuers, common control and repeated paths retain one upstream dependency identity and receive the declared dependence discount or refusal. Path multiplicity cannot manufacture independence.
7. **Positive-only propagation:** Negative, Cautionary, Contradicted, Disputed, Missing and Resolved-unfavorable material stays in the determinate nonpropagating roles in [negative and conflicting signals](negative-and-conflicting-signals.md). No hidden negative mass enters the walk.
8. **Explicit uncertainty and coverage:** the result includes uncertainty, reachable eligible coverage, excluded/gap reason classes, anchor and edge-type sensitivity, depth/path concentration, dependency concentration, and conditions that force unavailable.
9. **Deterministic versioning:** selection specification, snapshot, method release, parameter set, numerical environment, ordering, implementation artifact, run record and explanation identify one immutable computation. Incremental execution is optional and must be semantically equivalent to deterministic full rebuild.
10. **No authority expansion:** clipping, convergence, connectivity or a source theorem cannot authorize an edge, prove personhood, establish truth, classify guilt, override consent, widen disclosure, or turn standing into a substantive assessment.

The shape is inspired by Solidago's LipschiTrust stage, including restart, row-substochastic vouches, clipping and contraction. The typed eligibility, hard depth, dependency identity, uncertainty, contextual modes and refusal behavior are **RataHQ synthesis**, not claims that Solidago supplies them.

## Input and output boundary

The candidate consumes only the exact graph view authorized by the four-phase [derivation contract](../architecture/derivation-view-and-rebuild.md). It never reads authoritative state directly, changes eligibility after observing candidates, adds an inferred edge, or writes a result back as evidence, identity, authority or lifecycle truth.

Its output is a contextual orientation prior plus uncertainty and reason trace. It is not evidence sufficiency, a bounded substantive assessment, a fraud label, a universal comparison, or a permanent property of a human. It can return **propagation unavailable** without lowering standing or implying hidden adverse material.

## Mode separation

No mode is currently person-facing because the method remains experimental.

- A future **Common-standing** configuration would require one common authorized input universe and anchor policy, the complete surface to remain limited/reversible, subject-presented named-Advisory access, non-enumeration, and the existing system-scale consequence limits.
- A future **recipient-relative** limited/reversible configuration would add one recipient's authorized roots and direct experience without relabeling the result Common.
- Any future **material-controlled or high-consequence** recipient configuration would require runtime and development/selection [Common independence](common-independence-and-design-lineage.md). A Common-informed candidate, objective, cohort, anchor, threshold, tuning run, validation artifact, selector or approver makes the class unavailable.
- **Internal experiment** is the only active mode. Person-level values cannot affect eligibility, ordering, access, treatment, rating, recommendation, disclosure or recipient action.

Each mode needs a distinct selection specification, snapshot, method release, parameter set, run, cache namespace, evaluation report and explanation boundary. Values from different modes are not comparable or interchangeable.

## Why this path and not the alternatives

The [selection research](../prior-art/standing-propagation-selection-research.md) scored every valid isolated read and preserves the exact runner-up evidence.

- Plain PPR/EigenTrust is simpler but lacks the selected clip, hard depth, dependency and uncertainty boundaries; its source normalization also collapses meanings RataHQ keeps separate.
- MeritRank usefully frames bounded benefit but the isolated evidence is abstract-only, its objective is token allocation, and its decay heuristics have no RataHQ calibration.
- Evidence-Based Subjective Logic preserves uncertainty but requires trustworthy independence accounting at every fusion and has weaker operational evidence.
- Pure path/max-flow methods aid explanation but enlarge path-composition, dependency and performance risk.
- Sybil/community classifiers may inform aggregate monitoring but cannot safely become person-level standing or adverse facts.
- Direct evidence/no propagation remains the default and can win; it lacks only the cold-start ripple this experiment is designed to test.

## Attack and fairness disposition

No included mechanism establishes attack resistance by documentation. The experiment must cover collusion, unresolved Sybils at 1/10/100/1,000 identity budgets, reciprocal rings, captured anchors, patient infiltration, on-off behavior, whitewashing/re-entry, copied evidence, strategic edge creation/deletion, semantic laundering, popularity/exposure feedback and public-manifest adaptation.

It must separately measure legitimate sparse communities, newcomers, low-activity people, pseudonymity, missing integrations, languages, accessibility conditions and marginalized groups. A dense cluster can be healthy; sparse reach can be structural exclusion; reciprocity can be legitimate; low activity can be an observation gap. Anomaly output may cap influence, widen uncertainty, hold a release, trigger aggregate investigation or disable a class. It never automatically becomes an adverse claim about a person.

For every graph family, attacker capability and budget, the complete material harm set receives a matched baseline, measure/unit, estimate, uncertainty and upper confidence ceiling compared with its like-unit tolerance under the [residual-influence completeness contract](residual-influence-contract.md). A missing, stale, incomparable, breached or materially unbounded dimension rejects the entire class; averages cannot conceal failure.

## Calibration and drift boundary

Utility and calibration require independently assessed outcomes that record exposure, observation opportunity, support, treatment confounding, coercion and censoring. Standing, connectivity, interaction volume, recipient satisfaction and recipient-local updates cannot validate the model that influenced them.

Evidence expires on material changes to topology, edge-type mix, anchor composition, ontology/mapping policy, identity/influence rule, graph coverage, population, outcome base rate, attack prevalence, method or parameter set. Detected drift suspends or disables the method; it is not negative evidence about affected people.

## First step and promotion rule

The first authorized action is a preregistered offline experiment comparing this candidate with zero-start, direct-only, no-propagation evidence summary, simple eligible community aggregate, plain PPR/EigenTrust and bounded-depth path baselines across honest and adversarial synthetic graph families. Lawful historical replay may be added only under its own authority.

Before results, the independent model-risk authority fixes outcomes, populations, graph families, complete harm measures, attacker capabilities and budgets, utility/fairness/privacy/calibration thresholds, candidate space, tuning procedure, stopping rules, tie-breakers and rejection rule. Failure does not authorize a post-hoc parameter search under the same experiment.

Promotion requires all of the following conjunctively:

- minimum useful benefit over the strongest safe baseline on every required graph family;
- every attack, semantic, privacy, fairness, exclusion, calibration, explanation and residual-influence ceiling within its preregistered tolerance;
- deterministic replay and incremental/full-rebuild equivalence;
- lawful data and outcome authority, remedy and affected-party review;
- a separately immutable approved method/parameter release; and
- fresh independent review for the exact proposed scope.

If direct evidence/no propagation is as useful, safer, more stable or the only lawfully evaluable path, propagation is rejected.

## Load-bearing risk, avoid list and open thread

**Load-bearing risk:** the authorized anchors and graph may encode institutional capture, popularity and historical exclusion. The selected clip bounds a declared local contribution, not a patient coalition, compromised anchors, semantic laundering or complete downstream harm. Those remain empirical rejection gates.

**Avoid:** importing Solidago's numeric defaults or global scoring pipeline; calling clipping Sybil prevention; treating topology as personhood or guilt; turning missing/adverse states into negative mass; Common-informed consequential tuning; outcome self-validation; directory/bulk/ranking access; silent incremental divergence; or production promotion from simulation, documentation, convergence or one deployment elsewhere.

**Open thread:** can lawful, exposure-aware independent outcomes demonstrate useful cold-start benefit across legitimate sparse and marginalized graph families while every complete safety ceiling holds? Until answered, propagation remains unauthorized for any production target.
