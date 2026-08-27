---
type: Vocabulary
title: Canonical product vocabulary
description: Canonical terms separate durable assertions, derived graph structure, contextual trust outputs, presentation, and use.
tags:
  - vision
  - vocabulary
  - contracts
status: stable
---

# Canonical product vocabulary

| Term | Canonical meaning |
| --- | --- |
| **Trust ledger** | The durable history of scoped claims, trust assertions, evidence references, authority, provenance, consent, and lifecycle events. It is not a balance of trust or a stored reputation score. |
| **Claim** | A scoped assertion by a claimant about a subject. Provenance supports origin and integrity, not truth. |
| **Trust assertion** | A claim that one actor, community, or institution places or withdraws bounded trust in a subject for a named domain, relationship, and time. “Vouch” and “endorsement” are application-language aliases. |
| **Typed trust graph** | A versioned derivation whose nodes and edges retain identity scope, claim type, domain, authority, direction, time, and lifecycle state. It is global within the same system but never semantically uniform. |
| **Trust anchor** | A governed source of initial trust mass or pretrust for a particular computation and domain. An anchor is a contestable policy choice, not an algorithmic fact. |
| **Network standing** | A system-wide, domain-specific derived prior produced from a declared graph snapshot, anchors, and method. It is not universal standing or a property stored on the person. |
| **Recipient-relative trust** | A projection from a named recipient's roots, purpose, and direct experience toward a subject in a named domain. It answers “why may this recipient begin with this prior?” |
| **Evidence sufficiency** | Whether the authorized evidence meets the public minimum to answer a bounded question. Insufficient means not answerable, not untrustworthy. |
| **Trust projection** | A purpose-bound package of evidence, scope, derived outputs, explanation, uncertainty, and lifecycle status released to an authorized recipient. |
| **Passport** | A person-centered interface over authorized ledger material and projections. It is one application pattern, not the ledger itself and never implied complete. |
| **Rating** | An optional compact presentation of a bounded projection. It may summarize standing, recipient-relative trust, evidence, or another admissible interpretation but cannot fuse them invisibly. |
| **Recipient** | The accountable party relying on a projection under declared duties. Software is a delivery surface, not the responsible recipient. |
| **Interpreting authority** | The accountable actor that selects an admissible question, applies a declared method, and authors a derived conclusion. A rating author is an interpreting authority for one rating. |
| **Edge application** | A product that consumes or contributes to the substrate for a bounded reliance purpose without changing the core laws. |
| **Vocabulary pack** | A versioned set of domain concepts and relations, with named stewardship and provenance, used to constrain semantic routing. |

These terms describe conceptual responsibilities, not a selected architecture. In particular, “ledger” does not select blockchain, “graph” does not select a graph database, and “Markov” does not yet select a production formula. See the [trust model](../trust/trust-model.md) and [semantic routing](../ontology/semantic-routing.md).
