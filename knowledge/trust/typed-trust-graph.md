---
type: Model
title: Typed trust graph
description: A global multilayer graph retains edge meaning and derivation lineage so propagation cannot treat every relationship as interchangeable.
tags:
  - trust
  - graph
  - semantics
status: draft
---

# Typed trust graph

The **Typed trust graph** is a versioned derivation from an authorized ledger snapshot. It may span the same RataHQ system, but it is not one homogeneous social graph.

## Nodes and layers

Potential node classes include people or scoped identities, communities, institutions, applications, issuers, activities, outcomes, claims, vocabulary concepts, and trust anchors. Whether all are represented directly in a computation remains open. Keeping the conceptual classes distinct prevents a convenient implementation graph from redefining the product model.

Potential edge families include:

- direct experience or observation;
- scoped trust assertion, endorsement, delegation, or caution;
- membership, role, participation, and contribution;
- credential issuance and authority delegation;
- evidence support, contradiction, dependency, and derivation;
- identity control and explicitly authorized linkage;
- semantic broader-than, narrower-than, related-to, and mapped-to; and
- governance relations among anchors, stewards, methods, and policy versions.

An edge retains source, target, type, direction, sign where meaningful, domain, authority, evidence basis, observation period, freshness, lifecycle, consent, conflicts, and source-dependency information. A graph projection that flattens these fields must prove that the loss is harmless for that computation.

## Eligibility before weight

Graph construction first determines whether an edge is eligible for a named purpose. Only then may a method assign or derive weight. Eligibility considers [derivation authority](visibility-and-derivation-authority.md), lifecycle, dispute state, authority, identity scope, vocabulary and mapping compatibility, source independence, and time. A large weight cannot repair an ineligible semantic path.

## Global graph, scoped views

The global substrate permits system-wide path discovery. Every computation operates on a declared graph view: a purpose, domain family, vocabulary version, identity policy, time boundary, lifecycle policy, and privacy authorization. Recipient-relative views add the recipient's roots. This produces different lawful projections without maintaining contradictory ledgers.

## Explainability requirement

For every material output, RataHQ must be able to render a human-legible reason trace: which classes of paths contributed, what was filtered or discounted and why, how anchors mattered, where semantic mappings were used, and how sensitive the result is to material inputs. The system need not expose protected third-party content, but inaccessible proof must reduce the claim it can make.

The exact graph schema, database, partition strategy, and computation representation remain open. [Markov propagation](markov-propagation-hypothesis.md) is one candidate consumer of a typed graph view.
