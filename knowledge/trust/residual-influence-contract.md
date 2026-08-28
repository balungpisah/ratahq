---
type: Policy
title: Residual-influence completeness contract
description: Every materially decision-relevant unresolved-control effect is predeclared, bounded in its own unit, or reviewed as immaterial before a projection class can be available.
tags:
  - trust
  - identity
  - sybil-resistance
  - evaluation
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Residual-influence completeness contract

Unresolved common control can affect several outcomes at once. A small change in standing units can coexist with a large change in rank near a boundary, selection probability, exposure, exclusion, resource allocation, or aggregate attention. RataHQ therefore does not let an evaluator choose one favorable measure and call the unresolved-control risk bounded.

The contract has three ordered objects: a complete harm inventory, a proposition-specific tolerance set, and evaluated residual-influence envelopes. All are scoped policy and evaluation claims, not a promise of Sybil prevention.

## Complete material-harm inventory

Before any attack result is observed, the risk-policy authority derives the foreseeable influence-harm inventory from the proposition's protected resources, beneficiaries, harmed parties, exact decision and alternatives, comparison or allocation rule, scale, time horizon, and downstream exposure. A harm or influence effect is materially decision-relevant when it could materially change a person's or collective's treatment, opportunity, reputation, privacy, safety, access, rank at a consequential boundary, selection or exposure probability, resource distribution, or the relying party's decision under the declared surface.

The inventory must cover every such effect, including effects on subjects who are omitted, displaced, or never inspected. A known directional effect with no trustworthy estimate remains material and unbounded; difficulty of measurement is not an immateriality justification. Aggregate measures do not erase a materially harmed subgroup or boundary population.

For each candidate effect the inventory records either:

- **applicable and material**, with a named measure and unit; or
- **immaterial / not applicable**, with a proposition-specific reason, affected parties considered, evidence, reviewer, expiry, and the condition that reopens it.

The entire set may be `not applicable` only when the requested derivation uses no identity-dependent graph influence. An omitted or unjustified materially relevant effect makes the class unavailable.

## Residual-influence tolerance set

Every applicable material effect receives its own entry in the proposition's **residual-influence tolerance set**. Each entry fixes, before results:

- the harm or influence measure, unit, protected resource, affected party, and decision connection;
- any numerator and nonzero denominator, or the fixed comparison population, boundary, and decision rule for rank or probability;
- attacker capability and controlled-identity budgets, graph family, population, domain, method/policy version, time horizon, and adaptation scope;
- the maximum tolerated upper confidence ceiling in that same unit and the required uncertainty semantics; and
- monitoring frequency, breach behavior, and the condition requiring a new proposition version.

Unlike units remain separate. No weighted average, composite score, normalization, favorable aggregate, or passing dimension may offset a failed, absent, stale, incomparable, outside-envelope, or materially unbounded dimension. A joint envelope is allowed only if it still publishes a separate conservative ceiling and like-unit tolerance for every material effect and preserves the worst-dimension result.

## Authority and temporal order

The chartered risk-policy authority owns the inventory and tolerance set. Representatives of subjects and foreseeably affected parties identify harms and challenge omissions. An independent model-risk and impact reviewer attests, before results, that the inventory is reasonably complete, every material effect has a suitable measure or reviewed immateriality disposition, and the evaluation design can produce the required ceilings. The evaluator estimates the envelopes but cannot select, drop, merge, relabel, or relax measures after seeing which results are favorable. The operator only compares like-unit ceilings with their corresponding tolerances.

A newly discovered material effect, changed decision surface, or changed scale suspends the affected class immediately. It creates a new versioned inventory and prospective tolerance decision; the same run cannot cure the omission by adding a convenient post-result threshold. Subjects and materially affected parties may contest the inventory, tolerance, evidence, or classification through the independent appeal path.

## Evaluation and composition

For every material measure and each applicable attacker budget and graph family, the residual-influence envelope states attacker capabilities, matched baseline/control world, intervention and resulting topology, measure and unit, population/domain/method/time scope, estimate, uncertainty method, confidence level, conservative upper confidence ceiling, and effects not measured or bounded.

Class availability is conjunctive: every applicable material measure must have current comparable evaluation and its upper confidence ceiling must be at or below its own tolerance. **The strictest material effect controls.** One breach, absent ceiling, unsupported attacker, stale evaluation, material unknown, or unjustified omission makes the entire proposition class unavailable before any hidden-link query. Monitoring applies the same per-measure rules; it never averages a breach away.

The output manifest publishes the complete material measure set, individual dispositions, scopes, ceilings, tolerances, unbounded effects, reviewer and version, plus the maximum claim actually supported. It does not expose protected identity linkage or imply that pseudonymity is suspicious.

This contract specializes [identity and influence plurality](identity-and-influence-plurality.md), the [bounded reliance proposition](reliance-proposition.md), [propagation falsification](propagation-falsification-protocol.md), and [decision rights](../governance/decision-rights.md). It selects no metric values, formula, dataset, confidence level, identity system, graph algorithm, or enforcement technology.

For the Stage 11 experiment, the [standing parameter registry](standing-parameter-registry.md) requires an immutable `residual_influence_tolerance_ref`, while the [simulator](standing-simulator-and-falsification.md) and [monitoring contract](../operations/propagation-observability-and-attack-monitoring.md) require a separate like-unit envelope at every applicable graph family, capability and 1/10/100/1,000 identity budget. The repaired computation applies one `canonical_principal_budget` across all rows/dependencies under each lawful principal/control key while retaining distinct semantic state coordinates; a successor `ParticipationEpochId` for the same permanent `SubjectId` does not create another human principal budget. Atomic trace concentration uses per-ledger `A_L` and `D_L`, and neither budget nor additive share substitutes for the complete harm inventory or causal ablation. The [first](../prior-art/standing-propagation-cold-review-reconciliation.md) and [renewed](../prior-art/standing-propagation-renewed-cold-review-reconciliation.md) reconciliations record these boundaries. These cards supply no tolerance and claim no envelope has passed.
