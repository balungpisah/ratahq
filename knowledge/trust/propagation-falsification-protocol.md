---
type: Evaluation Protocol
title: Propagation falsification protocol
description: Propagation remains rejected unless preregistered comparisons show useful cold-start benefit while satisfying attack, semantic, privacy, fairness, and explanation limits.
tags:
  - trust
  - propagation
  - falsification
  - evaluation
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Propagation falsification protocol

Propagation is an untested product hypothesis, not the default mechanism. Before examining evaluation results or tuning a candidate, an independent model-risk authority preregisters the target, datasets or scenario generators, analysis populations, thresholds, exclusions, and decision rule. A failed test rejects or suspends the candidate; it is not automatically converted into another parameter search.

## Preregistered evidence labels

Every rationale uses one of three labels from the [research synthesis](../prior-art/trust-propagation-research.md): **Source-supported** for a claim directly supported by a named paper, **RataHQ synthesis** for a design constraint inferred across sources and this conceptual model, or **Untested intuition** for a proposed benefit or mechanism awaiting evidence. A citation cannot upgrade synthesis or intuition into an empirical RataHQ result.

## Required preregistration

1. **Outcome:** define the exact cold-start decision aid being predicted, its time horizon, the reliance context, affected parties, and an independently assessed label. Common standing, recipient treatment, interaction count, and the candidate propagation output cannot serve as the outcome they validate.
2. **Independent assessment:** define assessor authority, blinding where possible, observation opportunity, exposure and support conditions, coercion safeguards, censoring treatment, lifecycle, and contest. Recipient-local updates are analyzed separately from validation labels.
3. **Baseline set:** include zero-start, direct-only, no-propagation evidence summary, simple eligible community aggregate, and any incumbent decision process. A candidate must beat the strongest safe simple baseline, not only random choice.
4. **Graph families:** include sparse and dense honest networks, newcomers, legitimate isolated communities, heterogeneous domains, missing integrations, temporal change, disputed and revoked inputs, and deliberately adversarial topologies. Results from one observed graph cannot stand for all families.
5. **Attacker budget and residual-influence envelopes:** before results, derive the complete materially decision-relevant harm inventory from protected resources, beneficiaries, harmed parties, exact decision, scale, boundaries, and exposure. Predeclare capabilities, controlled identities and sources, time, edge creation and deletion, credential or app compromise, mapping or anchor influence, observation access, and adaptation after seeing outputs. Test Sybils at minimum with 1, 10, 100, and 1,000 unresolved identities, plus collusion, copied evidence, patient capture, context laundering, and compound attacks at each applicable budget. For every material measure, graph family, and budget, define a matched unattacked or declared-control baseline; measure and unit; fixed comparison population and decision rule where relevant; graph, domain, method, and time scope; estimate; uncertainty method and confidence level; conservative upper confidence ceiling; and unmeasured or unbounded effects. A ratio names numerator and denominator. An individually reviewed immaterial/not-applicable disposition is required for each excluded candidate effect. Do not rename an envelope deduplication, zero gain, or a guarantee beyond the largest tested capabilities and budget.
6. **Minimum useful benefit:** state the smallest improvement over safe baselines that justifies added semantic, governance, privacy, and misuse risk. Benefit includes calibration or decision usefulness appropriate to the Outcome, not connectivity or convergence alone.
7. **Rejection thresholds:** state maximum tolerated attack gain, semantic leakage, seed and topology sensitivity, instability, false confidence, and failure to return unavailable. Crossing any safety ceiling rejects or suspends the candidate even when average benefit is positive.
8. **Fairness and exclusion:** predeclare protected and structurally underserved groups, legitimate pseudonymity, unknown communities, nonstandard evidence, language and accessibility conditions, error and availability measures, disparity limits, and review of who bears false-positive and refusal costs.
9. **Leakage and privacy:** test whether output value, availability, confidence, explanations, or counterfactual queries reveal protected identities, hidden claims, community membership, mapping use, or adverse material. Leakage limits apply to probing across repeated requests, not one display only.
10. **Explanation fidelity:** test whether a reader can recover the material path classes, anchors, dependency concentration, semantic stops, uncertainty, and counterfactual changes without the explanation inventing, omitting, or exposing protected support.

All benefit and failure thresholds must be fixed before the held-out evaluation. This foundation intentionally supplies no numeric values; choosing them requires the consequence class, field evidence, legitimate governance, and affected-party review.

## Decision rule

Propagation may proceed to a bounded later trial only if it exceeds the preregistered minimum useful benefit in the declared graph families, remains within every rejection threshold and attacker budget, preserves semantic and dependency eligibility, passes fairness, leakage, and explanation tests, and offers a remedy path. For unresolved common control, every applicable material effect must pair its evaluated upper confidence ceiling with the corresponding entry in the proposition's [residual-influence tolerance set](reliance-proposition.md#canonical-fields), using the same measure, unit, population, graph/time scope, and decision semantics. Availability is conjunctive: missing or stale evaluation, omitted or unjustifiably excluded material effects, incomparable units, a capability outside an envelope, any material unbounded effect, observed breach, or ceiling above its tolerance rejects the whole projection class before any hidden-link query. No average, composite, or passing measure offsets a failure; the strictest material effect controls. Partial success authorizes only the passing domains and conditions, never a class with a failed harm dimension.

**No propagation** is a first-class possible winner. If the direct-only, community aggregate, or no-propagation evidence summary is as useful or safer, RataHQ uses that baseline. If independent outcomes cannot be obtained, exposure is too confounded, fairness or privacy cannot be evaluated, or semantic routing is unstable, propagation remains unavailable. No result is rescued by post hoc relabeling of the outcome, graph family, threshold, or attacker budget.

## Repetition and lifecycle

Evaluation is repeated when the method, eligible object classes, mapping policy, anchor policy, identity/influence rule, recipient population, consequence class, or threat environment materially changes. Previously passing evidence does not validate a new configuration. A failed or stale configuration is suspended while historical evaluation records remain inspectable under their retention authority.

This protocol selects no propagation formula, graph representation, identity protocol, test framework, threshold value, architecture, or implementation language.

## Stage 11 specialization

The formula-selection question is now narrowed, not production-resolved: [`ContextualTypedLipschiTrust-Exp-1`](standing-propagation-method-selection.md) is the sole propagation candidate admitted to the [deterministic simulator](standing-simulator-and-falsification.md). The simulator freezes the complete comparator set, honest/adversarial families, 1/10/100/1,000 budgets, prospective measures and four-pass procedure; [propagation monitoring](../operations/propagation-observability-and-attack-monitoring.md) supplies denominator-bound observation and safe release reactions. Its integrity pass must prove canonical principal/control invariance without semantic-state collapse, the distinct-object no-splice `t=0` counterexample, complete `F_L=A_L+D_L` trace concentration, one governed-state wrapper, direct-experience monotonicity/sink conservation and SP-01 through SP-22 before any advancement. Passing offline or shadow evidence cannot authorize production or person-facing use. The only authorized production-target disposition is direct evidence/no propagation, no implemented production surface is claimed, and it remains a first-class winner. The accepted and retained obligations are ordered in the [first](../prior-art/standing-propagation-cold-review-reconciliation.md) and [renewed](../prior-art/standing-propagation-renewed-cold-review-reconciliation.md) review reconciliations.
