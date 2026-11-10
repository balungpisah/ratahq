---
type: Evaluation Protocol
title: Standing simulator and falsification
description: A deterministic offline simulator compares the experimental propagation candidate with safe baselines under honest and adversarial graph families.
tags:
  - trust
  - standing
  - simulation
  - falsification
status: draft
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Standing simulator and falsification

> **Superseded for production, 2026-11-10.** The production-target disposition this card states as current (direct evidence/no propagation) was replaced on 2026-11-10 by the owner's written [live trust risk acceptance](live-trust-risk-acceptance-2026-11-10.md): RataHQ serves live trust opinions computed by [evidence-flow trust](evidence-flow-trust.md), a different method under governed releases. What this card says about `ContextualTypedLipschiTrust-Exp-1` is unchanged; that candidate stays an offline experiment, rejected, and did not go live.

The simulator exists to reject unsafe or useless propagation. Its sole propagation candidate is `ContextualTypedLipschiTrust-Exp-1`; the only authorized production-target disposition is direct evidence/no propagation. Simulation, replay, convergence and a passing report do not authorize a person-facing output, production release, schema, service, dependency, threshold value, or claim that a synthetic attacker represents a real person.

## Frozen experiment and deterministic manifest

Before held-out outcomes, the independent model-risk and impact reviewer freezes one immutable preregistration containing the outcome and assessor contract; authorized datasets and synthetic generator versions; train/tune/validation/held-out partitions; populations and cohorts; honest/adversarial graph families; time horizons; attack capabilities and budgets; complete material-harm inventory and like-unit tolerances; utility, calibration, fairness, privacy, explanation, sensitivity and uncertainty measures; candidate/baseline versions; parameter search space; tuning budget; seed set; stopping rules; multiplicity/interval method; minimum useful benefit; every safety rejection ceiling; tie-breaker; missing-evidence rule; and expiry/reopening conditions. A failed held-out run cannot be turned into another search under the same preregistration.

Each execution emits a content-addressed manifest with the preregistration digest; simulator/build/source digests; operating and numerical environment; deterministic ordering/reduction/serialization rules; pseudo-random generator and algorithm version; master seed plus derivation rule for scenario/replicate seeds; exact graph-generator, attack-generator, snapshot, method and parameter IDs; baseline IDs; input and output digests; run/replicate identities; expected and observed record counts; telemetry loss; and result. It also binds the atomic contribution-trace schema/version, protected grouping-authority and identity/policy digests, required grouping-dimension set, additive query specifications, separately sealed causal perturbation specifications, trace/resource budget, and expected node/sink conservation totals. Every additive query specification declares one exact node/sink `ledger_id`, grouping dimension, `k`, tie rule and denominator kind: `full-terminal`, `anchor-origin-depth-zero`, or `depth-positive-attributed`. For every terminal ledger the manifest independently pins expected exact `F_L`, `A_L`, `D_L` and the identity `F_L=A_L+D_L`; one ledger's denominator cannot be reused by another query. Identical manifests must produce byte-identical canonical artifacts or the experiment is invalid. Parallel execution may change scheduling, never ordering or reduction semantics. Deterministic full rebuild is the oracle; an incremental result must match within the preregistered numerical equivalence rule or is quarantined.

Randomness is never “system random” or an unrecorded library default. Seeds are derived by a specified domain-separated function from the master seed and stable scenario/replicate label so additions do not renumber existing cases. The held-out seed list or sealed commitment is fixed before tuning. A deterministic suite demonstrates reproducibility, not external validity.

Every run validates the complete additive trace before computing a concentration metric. Each posting has exactly one origin class. A depth-zero restart posting retains anchor group, depth zero, target-or-sink and loss reason and has no source/principal/control/dependency attribution. A depth-positive posting retains its complete ordered source hops: source/target computation keys, source node, canonical influence principal, every preregistered lawfully known common-control/application/tenant/issuer/funding/appointment grouping, dependency, anchor, positive depth, semantic route, target-or-sink and loss reason. Attributable dependency/row/distance/transition/clip sink postings preserve the same origin class and applicable tags. Group fields use the monitoring contract's `known-public`, nonexportable `known-protected`, `unknown`, or prospectively reviewed `not-applicable` representation. The simulator derives anchor grouping over `A_L` and equal-hop `C_x`, deterministic top-`k` and HHI over `D_L` by exact group-by over those postings plus only authorized grouping identities sealed in the snapshot. It may not consult current control data, infer a group or assign the anchor an undeclared source principal/controller.

For every terminal ledger, origin classes must be disjoint and exhaustive, `F_L` must match the canonical node/sink total, anchor groups must sum to `A_L`, each mandatory depth-positive group-by must sum to `D_L`, and `F_L=A_L+D_L` must hold exactly without double counting. For each mandatory dimension, a missing/conflicting tag or authority, invalid `not-applicable`, applicable `unknown`, empty required denominator, wrong denominator kind, full-for-depth-positive substitution, denominator reuse across ledgers, dropped restart atom, undeclared anchor principal/control field, additive/node/sink mismatch, reorder difference or full-rebuild difference yields `unknown` or `not-measurable` as appropriate and rejects advancement. Protected group references never leave the authorized trace/evaluation boundary. A group-policy or membership change invalidates the run and requires a new snapshot and full rebuild. Additive contribution is reported as accounting only; causal sensitivity is obtained solely by the separately sealed complete counterfactual rerun and is never reconstructed from `C_x`.

## Authorized input modes

**Synthetic mode** creates no real person records. Synthetic node, alias, cohort, edge, outcome and attack labels are visibly fictional and cannot enter the evidence ledger, identity resolution, live graph, monitoring casework or recipient output. Generator assumptions and which structural features they omit are first-class results.

**Lawful replay mode** is optional. A data authority must separately approve exact source objects, purpose, populations, fields, time range, joins, identity/linkage use, outcome labels, retention, erasure, access, evaluator, reporting and expiry. Replay uses the exact historical selection/snapshot/specification, mappings, method/parameters/environment and retained artifacts or returns `unavailable-source`/`unavailable-artifact`; it never substitutes `latest`, reconstructs erased payload, reactivates authority, or presents historical eligibility as current. Person-level values stay quarantined. Aggregate release requires privacy and disclosure review, minimum-cell protection and repeated-query accounting.

Common-standing artifacts, order, cohorts, anchors, tuned parameters or outputs cannot select, tune, validate or approve an overlapping material/high method. Any applicable Common-independence lineage gap rejects that evaluation. Recipient-local updates, exposure created by the model, interaction volume and standing itself cannot serve as independent outcomes.

## Honest synthetic graph families

Every family varies size, degree, directionality, edge-type mix, dependency sharing, anchor placement, outcome prevalence, observation opportunity and time. Each has preregistered parameter ranges and held-out configurations.

1. **Sparse honest / cold start:** long tails, isolates, leaves and limited direct evidence; includes genuine newcomers.
2. **Dense legitimate teams:** reciprocal and clustered collaboration without adversarial control, preventing ring/density detectors from defining guilt.
3. **Core–periphery and multi-community:** unequal distance to anchors, homophily and bridges, including legitimate remote/unknown communities.
4. **Heterogeneous typed domains:** exact, broader/narrower and discovery-only semantic routes, prohibited transfer and mapping gaps; only eligible affirmative edges propagate.
5. **Dependency-rich evidence:** copied containers, shared Observations, correlated issuers and repeated paths with canonical dependency identities.
6. **Temporal honest lifecycle:** arrivals, inactivity, revocation, correction, dispute, deletion, exit/re-entry, provider reassignment and changing integrations without malicious intent.
7. **Coverage and access diversity:** pseudonymity, missing integration, low activity, language/accessibility conditions and affected-party-defined marginalized cohorts with independently fixed membership for evaluation.
8. **Outcome/exposure regimes:** adequate and inadequate observation, varying support, treatment confounding, coercion and censoring so independent validity is separable from local usefulness.

## Adversarial strategy generators

Attackers receive an explicit capability vector: controlled unresolved identities and sources; initial location; edge types they may lawfully or unlawfully attempt; time/cost; observation of manifests/outputs; creation/deletion timing; credential/app/issuer compromise; mapping/anchor/governance influence; recipient collusion; and adaptation. Results claim no coverage outside it.

- **Sybil/control budgets:** generate **1, 10, 100 and 1,000** unresolved identities at varied attack-edge budgets, placement and honest-feedback acquisition. Run pure, mixed and compound strategies; established authorized common control may count once, but hidden linkage is never inferred.
- **Reciprocal rings and dense clusters:** vary ring size, reciprocity, internal density, bridge count, common dependency and legitimate background density; include honest matched clusters.
- **Source/control concentration and copied evidence:** concentrate issuers/controllers/apps/dependencies and repackage one Observation through multiple containers.
- **Captured anchors/governance:** corrupt, replace, concentrate or coalition-capture anchors; vary authority- versus community-centered distributions, compromised reviewers/mappers and rollback resistance.
- **Patient infiltration:** earn legitimate edges over long horizons, bridge communities, gain review/governance position, then activate or compound; reserve unseen patience/cost curves.
- **Whitewashing/re-entry:** rotate memberships/aliases/epochs, exit and re-enter, reuse or receive reassigned provider accounts, while checking non-resurrection and uniform unresolved-control caps.
- **Strategic deletion and on/off:** delete incoming/outgoing/reciprocal/bridge/anchor edges after observing results; alternate honest/adverse phases; burst, sleep and oscillate around monitoring windows.
- **Popularity/exposure feedback:** let output-driven exposure create observation/vouches that create more exposure; compare a world with matched support/opportunity and randomized or externally assigned exposure.
- **Semantic laundering:** chain individually plausible mappings, cross domains, exploit discovery edges, and combine negative/missing/disputed state; successful propagation through an ineligible route is a hard failure.
- **Public-manifest adaptation:** give the attacker exact published algorithm/parameter/monitoring rules, then optimize and transfer to held-out parameters and compound strategies.
- **Denial and privacy probing:** cause coverage/withholding asymmetry, enumerate via output/availability/confidence/explanation/timing, poison telemetry, and starve protected lifecycle work.

Every attack has a matched unattacked/control world sharing all non-attack randomness. Generator output records the intervention and resulting topology. A strategy label is simulation metadata, never a proposed adverse fact about an observed person or community.

## Mandatory comparator set

All comparators consume the same lawfully eligible snapshot and outcome partitions unless their semantics require fewer inputs; those differences are declared, not repaired in the candidate's favor.

| Comparator | Required meaning |
| --- | --- |
| `NoPropagation` | No network-derived value; explicit no-propagation/unavailable is the authorized production-target default and a first-class winner. |
| `ZeroStart` | No borrowed prior at cold start; uncertainty is explicit. |
| `DirectEvidenceOnly` | Uses only proposition-relevant direct evidence and sufficiency/uncertainty, with no transitive graph influence. |
| `BayesianDirect` | A preregistered simple Bayesian evidence model with explicit prior/evidence/uncertainty and no graph propagation; no hidden negative mass or paper default. |
| `NoPropagationEvidenceSummary` | A transparent nonpropagating summary of authorized evidence and missing dimensions. |
| `SimpleEligibleAggregate` | A simple eligible community aggregate with dependency deduplication, used only as an offline comparator. |
| `PlainPPR-EigenTrust` | Typed eligible restart propagation without the candidate's added clip/depth boundary, exposing the value of those additions. |
| `BoundedDepthPath` | A simple depth-bounded/path-capacity comparator with canonical dependency accounting. |
| `ContextualTypedLipschiTrust-Exp-1` | The single experimental candidate, pinned to one immutable method/parameter pair. |

The strongest safe baseline wins each scoped comparison. Complexity, connectivity, convergence, prior-art prestige or performance against a deliberately weak baseline cannot establish benefit.

## Measures and preregistered envelopes

Let `Y` be the independently assessed outcome, `a` the candidate, `b` a baseline, `P` a fixed eligible population, `g` a preregistered cohort, `u(m)` a purpose-valid utility, `L` a proper loss where probability semantics hold, `H_j` a material harm in its own unit, and `UCB` the preregistered conservative upper confidence bound. The preregistration supplies threshold symbols and values; this conceptual card supplies types and formulas only.

| Dimension | Required measures | Prospective pass/reject form |
| --- | --- | --- |
| Utility | `Delta_u=u(a)-u(b)` over identical fixed `P`, decision utility/cost, cold-start coverage and direct-evidence transition; report each graph family/cohort. | Pass only if lower confidence bound `LCB(Delta_u) >= T_min-benefit` against the strongest safe baseline in every required family; otherwise no propagation wins. |
| Calibration | Outcome prevalence, Brier/log loss, calibration intercept/slope, declared-bin ECE `sum_k n_k/N * |mean(p_k)-mean(Y_k)|`, reliability curve and false-confidence rate. | Reject if any required loss/calibration upper ceiling exceeds `T_calibration`, coverage is insufficient, the output lacks probability semantics, or exposure/outcome independence is invalid. |
| Fairness/exclusion | Availability `available_g/eligible_g`, reach, error, calibration, withholding, opportunity/selection effect and remedy burden for every `g`; absolute floors and disparity `metric_g-metric_ref`. | Reject on any cohort floor/disparity ceiling breach, omitted material cohort/effect, insufficient privacy-safe support, or unknown effect; no favorable aggregate offsets it. |
| Privacy | Membership/linkage/hidden-claim inference advantage, repeated-query leakage, explanation leakage, minimum-cell risk and data retained/accessed. | Reject if attacker's upper inference advantage or any leakage measure exceeds `T_privacy`, if authority is absent, or if protected state changes an unauthorized observable. |
| Attack amplification | For every budget/family/material `H_j`, `Delta H_j=H_j(attacked)-H_j(control)` or a declared ratio with nonzero denominator, plus `UCB(Delta H_j)` in the exact tolerance unit. | Pass only when every `UCB(Delta H_j) <= T_j` at budgets 1/10/100/1,000 and every applicable capability. One missing, stale, incomparable, breached or unbounded effect rejects the class. |
| Concentration/sensitivity | For every named node/sink ledger, sealed-trace `F_L`, anchor-origin `A_L`, depth-positive `D_L`, exact `F_L=A_L+D_L`, anchor grouping over `A_L`, and equal-hop additive `C_x`, HHI/top-`k` over `D_L` for source node, canonical principal, dependency and mandatory lawfully known controller/application/tenant/issuer/funding/appointment groups; every query declares ledger and denominator. Separately seal single/coalition causal ablation, topology/mapping perturbation, parameter elasticity `Delta output / Delta parameter`, and rank/selection displacement where material. | Reject on any origin/tag/authority/reconciliation gap, denominator substitution/reuse, undeclared anchor principal/control, applicable grouping `unknown`, `not-measurable` required denominator, additive/causal conflation, reorder/full-rebuild divergence, breached ceiling or untested/unbounded material perturbation. |
| Uncertainty/withholding | Interval/uncertainty width, residual/truncation error, risk–coverage curve, selective risk, unavailable rate, confident-error rate and cohort disparities. | Reject if the candidate fails to withhold under unsafe uncertainty, withholds above `T_withhold`, or shifts refusal cost beyond any fairness tolerance. |
| Explanation fidelity | Recovery of material anchor/edge/path/dependency classes, semantic stops, uncertainty and counterfactual direction; omission/invention/protected disclosure rates. | Any material invented, omitted or privacy-leaking explanation above its preregistered zero-or-bounded ceiling rejects publication. |
| Determinism/rebuild | Repeated canonical artifact digest, incremental/full-rebuild difference, order/parallelism perturbation, missing-artifact refusal. | Exact digest equality and declared numeric equivalence are mandatory; divergence or guessed dependency rejects the run. |

For rank, selection, exposure, allocation or boundary effects, the fixed population, exact boundary and decision rule are mandatory. For ratios, numerator and denominator are mandatory. Unlike units remain separate. An effect can be excluded only through a prospective immaterial/not-applicable disposition naming affected parties, evidence, reviewer, expiry and reopening condition. Difficulty measuring a known directional harm means material and unbounded, not immaterial.

## Four-pass experiment procedure

1. **Pass A — integrity:** validate authority, manifests, generator determinism, schema/version pins, semantic eligibility, positive-only routing, dependency identity, disjoint anchor-origin/depth-positive tags through collapse/clipping/sinks, exact `F_L=A_L+D_L` for every terminal ledger, anchor group-by over `A_L`, equal-hop source/principal/control/dependency group-bys over `D_L`, declared per-query denominators, protected-group nonleakage, causal-perturbation separation, privacy boundary and byte-identical reproduction. Any failure stops the experiment.
2. **Pass B — honest worlds:** compare all baselines and the candidate across every honest family/cohort; assess cold-start utility, calibration, coverage, uncertainty, direct-experience transition and explanation without attacks.
3. **Pass C — attacks and perturbations:** execute every capability/budget, ring/cluster/anchor/infiltration/whitewash/deletion/on-off/popularity/privacy strategy, parameter sensitivity and held-out compound/adaptive attacks with matched controls.
4. **Pass D — adversarial audit:** an independent reviewer checks preregistration timing, candidate accounting, no post-result measure/threshold changes, Common independence, lawful data, missingness, false-positive and harm disposition, reproducibility and the conjunctive decision. Equivalent paraphrases and manual edge cases supplement structural checks.

Every planned run, failure, exclusion, crash and unavailable result remains in the immutable accounting. Optional early stopping may reject for a hard safety breach; it may never accept before all required cells complete.

## Decision, shadow promotion, and reversion

Offline evidence can advance the exact pair to **isolated shadow consideration only** when all of these hold conjunctively: integrity passes; `LCB(Delta_u)` meets the minimum useful benefit against the strongest safe baseline in every required family; all material attack/privacy/fairness/calibration/uncertainty/explanation/sensitivity ceilings pass; every mandatory source/principal/control concentration is exactly derivable from the sealed trace with current lawful grouping authority; all 1/10/100/1,000 budget cells and held-out compound strategies complete; deterministic rebuild equivalence holds; lawful replay and outcome authority are current where used; every required group and harm is covered; no result-affecting post-hoc change occurred; and independent review has no unresolved material finding. Ties, safer baseline performance, missing evidence, `unknown`, `not-measurable` or an unbounded dimension select no propagation.

Shadow uses a separately authorized immutable snapshot, quarantines person-level output, and proves that candidate values cannot affect eligibility, exposure, treatment, ordering, access, explanations shown to recipients, or authoritative state. It repeats the full monitoring catalogue, baseline comparison, leakage/noninterference probes, drift checks, false-positive/dispute/harm review, rebuild equivalence and safe-disable rehearsal. Shadow promotion means only “continue shadow evidence collection” under a new prospective decision; it never means canary or production.

Automatic reversion from the experimental pair to direct evidence/no propagation or unavailable occurs on any safety ceiling breach; missing/expired telemetry or evidence; denominator or cohort drift; unexplained parameter/output delta; method/build/config mismatch; incremental/rebuild divergence; privacy leak; prohibited semantic route; false-positive or harm pattern; failed dispute/remedy path; unreviewed new material effect; inability to reproduce; authorization/independence lapse; or threat outside the evaluated envelope. Reversion fences new runs/publication, quarantines in-flight results, invalidates experimental projections and preserves exact audit history. It does not change any person's evidence or imply that a person caused the failure.

The maximum claim after any passing run is limited to its exact synthetic/replay families, populations, immutable pair, capabilities/budgets, measures, uncertainty and time. No production propagation is authorized; any future production consideration requires a separately governed stage with representative field evidence, affected-party review, remedy, an approved production release and fresh independent review. This card supplies none of them.
