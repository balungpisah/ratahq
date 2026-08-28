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

Potential node classes include canonical human subjects, application memberships, presentation aliases, communities, accountable institutions, Events, Observations, Claims, Artifacts, Credentials, Assessments, Trust assertions, Policy events, Mappings, Derivations, vocabulary concepts, and trust anchors. A canonical human node is keyed by the protected `SubjectId`; membership and alias nodes are subordinate scoped surfaces and cannot add independent human influence. Whether every class is represented directly remains open. Keeping the conceptual classes and canonical upstream dependencies distinct prevents a convenient implementation graph from redefining the product model or multiplying copied evidence.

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

Every graph view applies the [human identity, alias privacy, and influence integrity](identity-and-influence-plurality.md) contract. One canonical `SubjectId` is one intended human influence principal; aliases and application memberships cannot multiply it. The view separately declares what counts as an independent evidence source. Legitimate alias non-disclosure is never suspicion.

Canonical accounting can prevent a person's aliases from adding human influence without authorizing evidence from a hidden alias. The graph includes only material eligible for the declared application, alias, proposition, and purpose, while the protected person coordinate supplies the one-human budget. A `provisional`, `suspected-duplicate`, or `contested` record is not presumed independent: it receives the predeclared containment rule or makes the class unavailable, never a selective adverse penalty. Every view states the complete evaluated residual-influence set—attacker capability/budget, matched baseline, measure/unit, graph/population/time scope, estimate and ceiling, corresponding tolerance, false-merge/missed-duplicate assumptions, unbounded effects, and reviewed immaterial dispositions. A missing, stale, incomparable, over-tolerance, or unbounded material effect makes the class unavailable. Merge or split advances the identity dependency epoch and invalidates every affected graph and derivative before reuse.

These are conceptual privacy/integrity rules, not an identity-proofing protocol. Canonical evidence dependencies separately prevent one Observation copied across accounts or Credentials from multiplying.

## Global graph, scoped views

The global substrate permits system-wide path discovery. Every computation operates on a declared graph view: a purpose, domain family, vocabulary version, mapping-path policy, identity/influence mode, time boundary, lifecycle policy, negative-signal policy, and privacy authorization. Recipient-relative views add the recipient's roots. This produces different lawful projections without maintaining contradictory ledgers.

## Explainability requirement

For every material output, RataHQ must be able to render a human-legible reason trace from the material authorized for that output: which classes of paths contributed, which public eligibility rules excluded inputs, how anchors mattered, where semantic mappings were used, and how sensitive the result is to authorized material inputs. A protected input that is unauthorized for the output is excluded before computation and has no outward effect on value, confidence, eligibility, availability, explanation, timing, or downstream action. It cannot silently reduce the claim. A separately labeled [Restricted process](visibility-and-derivation-authority.md#restricted-process-exception) may constrain its specifically authorized safety or legal act only under that process's authority, threshold, notice, audit, expiry, and remedy contract; it never edits or annotates the trust output.

The exact graph schema, database, partition strategy, identity mechanism, and computation representation remain open. The historical [Markov hypothesis](markov-propagation-hypothesis.md) is superseded as the current experimental target by [`ContextualTypedLipschiTrust-Exp-1`](standing-propagation-method-selection.md). That experiment consumes only one already sealed typed eligibility snapshot under the exact [computation contract](standing-propagation-computation-contract.md) and [parameter registry](standing-parameter-registry.md); it cannot add an edge, infer a link, change eligibility or write graph output back as truth. The non-tunable pre-`W` transform allocates every source-capable object's outgoing routes under its canonical principal/control budget without replacing that object's `RawSemanticStateCoordinate`; see the [first cold-review reconciliation](../prior-art/standing-propagation-cold-review-reconciliation.md). Distinct Claims, Artifacts, Assessments, memberships and other semantic objects retain separate state and rows unless a complete preselection `RepresentationalEquivalenceCertificate` proves full typed equivalence; outward `PresentationAlias` records never become graph nodes or splice paths, as recorded by the [renewed reconciliation](../prior-art/standing-propagation-renewed-cold-review-reconciliation.md). The only authorized production-target disposition is direct evidence/no propagation, no implemented production surface is claimed, and no implementation is authorized.
