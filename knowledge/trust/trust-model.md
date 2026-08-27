---
type: Model
title: Trust model
description: RataHQ separates recorded assertions, derived graph structure, system-wide priors, recipient-relative trust, and evidence sufficiency.
tags:
  - trust
  - model
  - architecture
status: stable
---

# Trust model

RataHQ uses five layers that must not be collapsed:

1. **Trust ledger** — durable, attributable claims and lifecycle events.
2. **Typed trust graph** — a reproducible derivation of active relationships from a declared ledger snapshot.
3. **Network standing** — a system-wide, domain-specific prior derived with governed anchors and a declared method.
4. **Recipient-relative trust** — a purpose-specific projection rooted in one recipient's relationships and direct experience.
5. **Evidence sufficiency** — a separate judgment about whether authorized evidence can answer the stated question at all.

The first two layers are shared infrastructure. The last three are derived outputs, not stored personal properties. Two recipients can legitimately receive different relative-trust results from the same graph because their roots, purposes, and direct experience differ. A subject can have high network standing but insufficient evidence for a particular claim. Strong evidence can support an unfavorable bounded conclusion. These differences are information, not inconsistencies to average away.

## Core flow

An authorized ledger snapshot is filtered by identity scope, lifecycle, domain semantics, [derivation authority](visibility-and-derivation-authority.md), and reliance purpose. The result becomes a typed graph view. A declared computation may derive network standing from governed anchors. A recipient-relative projection may combine that standing with the recipient's own roots and direct experience. An evidence-sufficiency test independently decides whether a bounded substantive question may be answered. Presentation then compresses the permitted outputs without merging their meanings.

## Global and contextual

The graph is global within the same RataHQ system so that trust can bridge disconnected application surfaces. Global computation is useful because paths can cross communities that a recipient does not already know. Meaning remains contextual because an edge is eligible only through its type, domain, authority, time, and mapping lineage. A global result that drops those qualifiers violates the model.

## Invariants

- Every derived output identifies ledger snapshot, graph view, vocabulary-pack and mapping versions, anchor policy, method version, time, domain, and purpose.
- Every included edge traces to active ledger material; exclusions and discounts have reason classes.
- A rating never invisibly fuses network standing, recipient-relative trust, and evidence sufficiency.
- A recipient cannot infer undisclosed claims from a sufficiency result.
- Direct experience has a declared update relationship to portable prior trust.
- Retraction or dispute changes eligible derivations without pretending the original event never existed.

This is a conceptual architecture, not a storage or service decomposition. The layers may later share physical infrastructure if their semantic contracts remain distinct.
