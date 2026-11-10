---
type: Hypothesis
title: Markov propagation hypothesis
description: A typed, restartable random walk may derive contextual standing, but its formula, parameters, and safety remain unselected pending simulation and validation.
tags:
  - trust
  - markov
  - propagation
status: draft
normative_stability: superseded
mechanism_maturity: candidate
evidence_level: reasoned
---

# Markov propagation hypothesis

> **Superseded, 2026-11-10.** Neither this formula nor its Stage 11 successor is what RataHQ serves. The live calculation is [evidence-flow trust](evidence-flow-trust.md): a seed-rooted chain that carries referral weight only, followed by a Beta posterior over favourable and unfavourable evidence. It went live under the owner's written [live trust risk acceptance](live-trust-risk-acceptance-2026-11-10.md). The note and body below are kept as lineage.

> **Historical candidate, superseded for current experimentation.** This card preserves the lineage and safety questions of the original Markov proposal. Stage 11 did not select this equation for production. It selected only [`ContextualTypedLipschiTrust-Exp-1`](standing-propagation-method-selection.md), whose exact positive-only clipped-restart computation is defined in the [standing propagation computation contract](standing-propagation-computation-contract.md), for preregistered offline and non-person-affecting shadow falsification. The only authorized production-target disposition is direct evidence/no propagation, no implemented production surface is claimed, and Common and recipient-relative propagation remain disabled. The [first cold-review reconciliation](../prior-art/standing-propagation-cold-review-reconciliation.md) preserves why the successor adds canonical principal/control budgeting, trace attribution, external mode scope and recipient-transition semantics without reviving this historical formula. The [renewed cold-review reconciliation](../prior-art/standing-propagation-renewed-cold-review-reconciliation.md) additionally requires typed semantic state to remain separate from principal/control budgeting and partitions every trace ledger into anchor-origin and depth-positive denominators.

A Markov chain is useful because repeated local transitions can produce a system-wide view of how supported trust flows through one graph. The governing slogan is: **ontology determines where trust is allowed to travel; the Markov process estimates how far it travels.**

## Candidate form

For one declared bounded reliance proposition or charter-approved Common-standing proposition class, domain, time, and graph view, a candidate iteration is:

`p_{t+1} = α Pᵀ p_t + (1 - α) s`

where `P` is a normalized **typed transition** matrix built only from semantically eligible, active edges; `s` is the governed **seed** or pretrust distribution; and `α` controls continuation versus **restart**. Equivalent formulations, bounded-depth walks, signed models, multiplex walks, and non-Markov alternatives remain candidates. This equation is a hypothesis and is **not selected** as the production formula.

The candidate notation does not establish that normalization is semantically safe or empirically useful. It is not the selected experimental formula; the exact successor contract uses row-substochastic normalization, canonical dependency collapse, clipping, hard depth and explicit sink mass. Eligibility comes from the [semantic object model](semantic-object-and-dependency-model.md), [path-composition policy](../ontology/semantic-path-composition.md), and declared [reliance proposition](reliance-proposition.md); a stochastic process cannot supply any missing authorization.

## Construction obligations

Before normalization, the method must:

1. choose a declared graph snapshot, identity policy, domain, and reliance proposition;
2. filter edges through authority, lifecycle, consent, evidence, and vocabulary compatibility;
3. distinguish direct experience, endorsement, delegation, membership, credential, presence, and semantic mapping rather than treating them as identical transitions;
4. expose how weights are obtained and prevent raw volume from automatically dominating;
5. discount repeated or dependent sources without pretending correlation detection proves collusion;
6. apply explicit distance **attenuation**, hop or influence bounds where justified, and restart behavior;
7. keep negative, cautionary, contradicted, disputed, missing, and resolved-unfavorable material in the roles defined by the [nonnumeric signal policy](negative-and-conflicting-signals.md), rather than improvising negative mass; and
8. emit convergence, graph coverage, sensitivity, and reason-trace diagnostics rather than only a number.

## Two person-facing projection modes

A Common-standing run uses the common input universe and a governed, domain-specific anchor distribution only for an approved subject-presented limited/reversible surface. A `limited-reversible` recipient-relative run may use that emitted result as a separately labeled prior. A `material-controlled` or `high-consequence` run must satisfy [Common independence and design-selection lineage](common-independence-and-design-lineage.md): public source objects and general governance/vocabulary rules may be reconsidered independently, but Common-class cohorts, anchors, tuned transitions, restart/attenuation settings, cached paths, thresholds, results, or evaluation artifacts cannot influence runtime or method selection. Runtime removal leaves the recipient configuration and output unchanged; a precommitted Common-blind development lineage establishes that candidate choice, tuning, validation, and approval would remain materially unchanged without relevant Common information. Recipient roots and direct experience remain recipient-scoped. The distributions, privacy views, and outputs remain visibly distinct and noncomparable. “Global” describes potential graph reach, not universal semantic validity or permission to mix private inputs into a common result.

An Internal experiment is a separate evaluation mode, not a third person-facing result. Its values cannot affect standing, eligibility, or recipient treatment.

## Attack limits

Restart and attenuation can bound distant influence, but do not alone defeat Sybils, collusion, reciprocal rings, captured seeds, patient infiltration, compromised issuers, context laundering, or strategic edge deletion. High connectivity may reflect a healthy community or coordinated manipulation. Low connectivity may reflect a newcomer or marginalized group. Structural anomaly signals therefore trigger uncertainty, review, or capped influence—not automatic guilt. Under the [residual-influence completeness contract](residual-influence-contract.md), an unresolved-identity policy preregisters the complete material effect set and reports a separate like-unit envelope for every applicable measure at 1, 10, 100, and 1,000-identity attacker budgets for each graph family. Each states matched baseline, fixed population and decision rule where relevant, time scope, estimate, upper confidence ceiling, and unbounded effects. Missing/stale evaluation, an omitted material measure, incomparable units, a breached ceiling, an unsupported budget, or any material unbounded effect rejects the projection class; the strictest effect controls and attenuation cannot be called perfect deduplication.

Anchor choice is the dominant constitutional attack surface. An honest algorithm over captured seeds yields captured standing. Typed semantic filters can also be attacked through permissive mappings or category capture. Method evaluation must vary both.

## Versioning and reproducibility

Every output records method **version**, parameter set, graph snapshot, semantic-object and dependency policy, vocabulary packs, composed mapping-path versions, identity/influence mode, negative-signal policy, anchor policy, eligible-edge counts, represented time, and explanation trace. A changed material input or policy produces a new Derivation; it does not rewrite the old result as though the prior computation never occurred.

## Evidence required before selection

Selection requires the preregistered [propagation falsification protocol](propagation-falsification-protocol.md): independently assessed outcomes, honest and adversarial graph families, attacker budgets, seed and topology sensitivity, semantic-leak and explanation tests, minimum useful benefit, rejection thresholds, fairness and exclusion analysis, and comparison with simpler baselines including **no propagation**. Recipient-local updates are not independent validation labels. The historical [research synthesis](../prior-art/trust-propagation-research.md) supplies limited source-supported constraints. The superseding [selection research](../prior-art/standing-propagation-selection-research.md) and [simulator/falsification contract](standing-simulator-and-falsification.md) still provide no empirical evidence that propagation works for RataHQ.
