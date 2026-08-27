---
type: Hypothesis
title: Markov propagation hypothesis
description: A typed, restartable random walk may derive contextual standing, but its formula, parameters, and safety remain unselected pending simulation and validation.
tags:
  - trust
  - markov
  - propagation
status: draft
---

# Markov propagation hypothesis

A Markov chain is useful because repeated local transitions can produce a system-wide view of how supported trust flows through one graph. The governing slogan is: **ontology determines where trust is allowed to travel; the Markov process estimates how far it travels.**

## Candidate form

For one declared domain, purpose, time, and graph view, a candidate iteration is:

`p_{t+1} = α Pᵀ p_t + (1 - α) s`

where `P` is a normalized **typed transition** matrix built only from semantically eligible, active edges; `s` is the governed **seed** or pretrust distribution; and `α` controls continuation versus **restart**. Equivalent formulations, bounded-depth walks, signed models, multiplex walks, and non-Markov alternatives remain candidates. This equation is a hypothesis and is **not selected** as the production formula.

## Construction obligations

Before normalization, the method must:

1. choose a declared graph snapshot, identity policy, domain and reliance purpose;
2. filter edges through authority, lifecycle, consent, evidence, and vocabulary compatibility;
3. distinguish direct experience, endorsement, delegation, membership, credential, presence, and semantic mapping rather than treating them as identical transitions;
4. expose how weights are obtained and prevent raw volume from automatically dominating;
5. discount repeated or dependent sources without pretending correlation detection proves collusion;
6. apply explicit distance **attenuation**, hop or influence bounds where justified, and restart behavior;
7. handle sinks, disconnected components, negative or cautionary assertions, and conflicting evidence explicitly; and
8. emit convergence, coverage, sensitivity, and reason-trace diagnostics rather than only a number.

## Two projection modes

A system-wide network-standing run uses a governed, domain-specific anchor distribution. A recipient-relative run uses recipient roots and direct experience, possibly mixed with a declared share of system anchors. The two distributions and outputs remain visibly distinct. “Global” describes graph reach and system anchor scope, not universal semantic validity.

## Attack limits

Restart and attenuation can bound distant influence, but do not alone defeat Sybils, collusion, reciprocal rings, captured seeds, patient infiltration, compromised issuers, context laundering, or strategic edge deletion. High connectivity may reflect a healthy community or coordinated manipulation. Low connectivity may reflect a newcomer or marginalized group. Structural anomaly signals therefore trigger uncertainty, review, or capped influence—not automatic guilt.

Anchor choice is the dominant constitutional attack surface. An honest algorithm over captured seeds yields captured standing. Typed semantic filters can also be attacked through permissive mappings or category capture. Method evaluation must vary both.

## Versioning and reproducibility

Every output records method **version**, parameter set, graph snapshot, vocabulary packs, mapping versions, anchor policy, eligible-edge counts, represented time, and explanation trace. A changed input or policy produces a new derivation; it does not rewrite the old result as though the prior computation never occurred.

## Evidence required before selection

Selection requires simulation on honest and adversarial graph families, sensitivity to seeds and topology, counterfactual explanation tests, cold-start benefit, disparate-impact analysis, live calibration against subsequent direct experience, red-team scenarios, privacy analysis, and comparison with simpler baselines including no propagation. The [research synthesis](../prior-art/trust-propagation-research.md) supplies constraints, not a turnkey algorithm.
