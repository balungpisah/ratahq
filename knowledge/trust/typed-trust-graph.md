---
type: Model
title: Typed trust graph
description: A global multilayer graph retains edge meaning and derivation lineage so propagation cannot treat every relationship as interchangeable.
tags:
  - trust
  - graph
  - semantics
status: draft
normative_stability: mixed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Typed trust graph

The **Typed trust graph** is a versioned Derivation from an authorized ledger snapshot. It may span the same RataHQ system, but it is not one homogeneous social graph and does not replace the [semantic object and dependency model](semantic-object-and-dependency-model.md).

## Nodes and layers

Potential node classes include scoped identities, communities, accountable institutions, Events, Observations, Claims, Artifacts, Credentials, Assessments, Trust assertions, Policy events, Mappings, Derivations, vocabulary concepts, and trust anchors. Whether all are represented directly in a computation remains open. Keeping the conceptual classes and canonical upstream dependencies distinct prevents a convenient implementation graph from redefining the product model or multiplying copied evidence.

Potential edge families include:

- direct experience or observation;
- scoped trust assertion, endorsement, delegation, or caution;
- membership, role, participation, and contribution;
- credential issuance and authority delegation;
- evidence support, contradiction, dependency, and derivation;
- identity control and explicitly authorized linkage;
- semantic broader-than, narrower-than, related-to, incompatible-with, and mapped-to; and
- governance relations among anchors, stewards, methods, and policy versions.

An edge retains source, target, type, direction, sign where meaningful, domain, authority, evidence basis, observation period, freshness, lifecycle, consent, conflicts, and source-dependency information. A graph projection that flattens these fields must prove that the loss is harmless for that computation.

## Eligibility before weight

Graph construction first determines whether an edge is eligible for a named purpose. Only then may a method assign or derive weight. Eligibility considers semantic object and dependency role, [derivation authority](visibility-and-derivation-authority.md), lifecycle, the [negative/conflict role](negative-and-conflicting-signals.md), authority, identity scope, [semantic path composition](../ontology/semantic-path-composition.md), source independence, and time. A large weight cannot repair an ineligible dependency or semantic path.

## Identity and influence boundary

Every graph view applies the [identity and influence plurality](identity-and-influence-plurality.md) contract and declares what counts as an identity and an independent influence source for that purpose. Legitimate non-linkage is never suspicion. The view records which assurance it actually has: authorized common-control accounting with zero multiplicative gain for established control, uniform structurally bounded influence without person-level linkage, or independence unavailable.

A protected linkage may affect accounting only through the person's deliberately authorized, constitutionally mandated assurance process under that policy; a pre-existing hidden link never secretly changes value, availability, confidence, explanation, comparison membership, or timing. Without that authority, the view neither counts pseudonyms as proven independent nor collapses them as one person. It applies the same structural limit to every identity in the public proposition class and states the complete evaluated residual-influence measure set: for every material effect, attacker capability/budget, matched baseline, measure and unit, graph/population/time scope, estimate and upper confidence ceiling, corresponding like-unit tolerance, plus unbounded effects and reviewed immaterial dispositions. A ceiling may admit aggregate gain and is never represented as deduplication. If any material measure is omitted, its envelope is absent/stale, its tolerance is lower than its ceiling, its effect is unbounded, or the class requires complete independence, one-human-one-node assurance, or zero marginal gain, the class is declared unavailable before any hidden-link query. The strictest effect controls; a secret never selects which identity receives unavailability.

These are conceptual privacy/integrity rules, not an identity protocol. Canonical evidence dependencies still prevent one Observation copied across accounts or Credentials from multiplying; identity linkage is not needed to group a known common upstream object.

## Global graph, scoped views

The global substrate permits system-wide path discovery. Every computation operates on a declared graph view: a purpose, domain family, vocabulary version, mapping-path policy, identity/influence mode, time boundary, lifecycle policy, negative-signal policy, and privacy authorization. Recipient-relative views add the recipient's roots. This produces different lawful projections without maintaining contradictory ledgers.

## Explainability requirement

For every material output, RataHQ must be able to render a human-legible reason trace from the material authorized for that output: which classes of paths contributed, which public eligibility rules excluded inputs, how anchors mattered, where semantic mappings were used, and how sensitive the result is to authorized material inputs. A protected input that is unauthorized for the output is excluded before computation and has no outward effect on value, confidence, eligibility, availability, explanation, timing, or downstream action. It cannot silently reduce the claim. A separately labeled [Restricted process](visibility-and-derivation-authority.md#restricted-process-exception) may constrain its specifically authorized safety or legal act only under that process's authority, threshold, notice, audit, expiry, and remedy contract; it never edits or annotates the trust output.

The exact graph schema, database, partition strategy, identity mechanism, and computation representation remain open. [Markov propagation](markov-propagation-hypothesis.md) is one candidate consumer of a typed graph view and remains subject to the [falsification protocol](propagation-falsification-protocol.md).
