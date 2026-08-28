---
type: Policy
title: Semantic path composition
description: Conservative path composition intersects purpose and authority, stops at discovery relations, and requires approval before a composed route can affect a consequential output.
tags:
  - ontology
  - mappings
  - routing
  - trust
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Semantic path composition

A chain of individually defensible mappings is not automatically a defensible semantic route. RataHQ evaluates the whole directed path against one bounded question before any trust or conclusion may travel. A route that fails composition can still support human discovery without becoming evidence of equivalence or competence.

## Relation algebra

| Relation | Composition rule |
| --- | --- |
| Exact equivalence | **Composable** in either declared direction only while vocabulary versions, definitions, conditions, authority, and purpose remain materially equivalent. |
| Narrower-to-broader | Directional and composable only for a preapproved roll-up or discovery purpose; it cannot establish every property of the broader concept. |
| Broader-to-narrower | Not composable for consequential inference without independent evidence satisfying the narrower concept. It may nominate a discovery candidate. |
| Prerequisite | A **terminal discovery** edge: having a prerequisite does not prove the target, and having the target does not prove how the prerequisite was acquired. |
| Related or partial overlap | A **terminal discovery** edge. It may surface source evidence for inspection but cannot be followed by another mapping to carry standing or a substantive conclusion. |
| Incompatible | A prohibition. **Incompatibility** takes precedence over permissive routes for the affected inference until an accountable review resolves the conflict. |

A path cannot become stronger than its least permissive relation. Repeating an exact, broader, narrower, or local alias relation does not wash away a terminal or incompatible edge. Mapping confidence, popularity, or quantity cannot convert a noncomposable relation into a composable one.

## Path contract

Every candidate route declares source and target concepts and versions, mapping identities, **direction**, intended inference, evidence basis, affected reliance proposition, and all limits. Its effective purpose is the **purpose intersection** shared by every mapping, source claim, policy, and recipient authorization. Empty purpose intersection makes the route ineligible. Authority, time, jurisdiction, identity scope, and disclosure permissions intersect in the same conservative way; no downstream mapping can grant authority an upstream source lacked.

Each purpose profile sets a maximum semantic **hop** count before routes are evaluated. The default is refusal when no approved limit exists. A **cycle** adds no semantic support, is collapsed for discovery, and is rejected from consequential propagation; revisiting a concept or equivalent alias cannot manufacture extra evidence or evade the hop limit.

Consequential use requires **path approval** for the composed relation class, not merely approval of each edge. The accountable mapping authority reviews the route's combined meaning, independent evidence, purpose and authority intersection, incompatible alternatives, affected communities, leakage risk, and test cases. A material new mapping, policy change, or discovered conflict suspends dependent routes until impact review and re-derivation. Automated similarity may propose paths but cannot approve them.

## Paired cross-domain example

### Prohibited transfer

High standing as a **surgeon** follows an occupational path to surgery and clinical practice. A related digital-health concept and a broad technology concept do not create a route to **software** engineering competence. `related` is terminal discovery, broader-to-narrower transfer lacks independent evidence, and the requested competence inference is outside the purpose intersection. The path is refused even if every individual mapping is plausible.

### Permitted transfer

A surgeon separately authors incident handoff documents; an independent reviewer assesses those Artifacts against disclosed criteria for structured incident documentation. A directional mapping relates the local clinical term to a cross-domain “incident documentation practice” concept for **discovery**. A software-team recipient may therefore discover and inspect that evidence when considering how the person documents incidents. The result is a bounded evidence lead, **not competence** in software engineering, programming, security, or production incident response and not yet a reliance prior. A substantive conclusion or prior requires a separately sufficient question, eligible relation, and assessment in the software conditions.

The positive case is useful because evidence crosses a boundary without semantic equivalence: independent evidence travels for inspection while the terminal discovery edge blocks stronger inference. The negative case demonstrates how the rule prevents occupational standing from riding the same path; its real-world effectiveness remains to be tested.

## Failure behavior

An unmapped, over-limit, cyclic, incompatible, unapproved, expired, or purpose-empty route returns no semantic eligibility. That result means “no justified path,” not falsehood, low quality, or distrust. The reason trace identifies the stopping relation without exposing protected source content.

This policy selects no ontology language, mapping algorithm, attenuation schedule, graph database, protocol, or implementation language.

The Stage 11 [standing computation contract](../trust/standing-propagation-computation-contract.md) consumes only paths already admitted by this policy in an immutable eligibility snapshot. Its edge attenuation, restart, clipping, depth, canonical principal/control and dependency values may reduce eligible positive mass but can never convert terminal discovery, broader-to-narrower, cyclic, incompatible, unapproved or purpose-empty routes into propagating edges. Semantic-route identity stays on each atomic trace hop through allocation and clipping; additive attribution never creates new semantic authority. The default computational state coordinate is the raw typed semantic coordinate: principal/control equality cannot splice an incoming path at one Claim or Artifact into another object's outgoing row. Only a complete preselection `RepresentationalEquivalenceCertificate` may collapse genuinely identical representations. [`ContextualTypedLipschiTrust-Exp-1`](../trust/standing-propagation-method-selection.md) is experimental only. The [first](../prior-art/standing-propagation-cold-review-reconciliation.md) and [renewed](../prior-art/standing-propagation-renewed-cold-review-reconciliation.md) reconciliations record these repairs. The only authorized production-target disposition is direct evidence/no propagation, and no implemented production surface is claimed.
