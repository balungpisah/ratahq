---
type: Model
title: Trust model
description: RataHQ separates semantic records, graph views, and four distinct derived outputs before presentation.
tags:
  - trust
  - model
  - semantics
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Trust model

RataHQ uses six conceptual layers that must not be collapsed:

1. **Trust ledger** — durable, attributable semantic objects, dependencies, and lifecycle events.
2. **Typed trust graph** — a reproducible derivation of active relationships from a declared ledger snapshot.
3. **Common standing** — a system-common, domain-specific cross-boundary orientation prior derived from a common authorized input universe with governed anchors and a declared method, available only for a genuinely limited/reversible subject-presented surface and named Advisory access.
4. **Recipient-relative trust** — a purpose-specific projection rooted in one recipient's relationships and direct experience.
5. **Evidence sufficiency** — a separate judgment about whether authorized evidence can answer the stated question at all.
6. **Bounded substantive assessment** — an accountable interpreter's answer to that question from sufficient authorized evidence.

The first two layers organize recorded and derived relationships. The last four are derived outputs, not stored personal properties. Two recipients can legitimately receive different relative-trust results from the same graph because their roots, purposes, and direct experience differ. A subject can have high Common standing but insufficient evidence for a particular claim. Strong evidence can support an unfavorable bounded assessment. These differences are information, not inconsistencies to average away.

## Core flow

Before evidence selection or graph computation, the requester supplies a canonical [bounded reliance proposition](reliance-proposition.md). Its entrusted act, expected behavior, parties, conditions, domain concepts, time, reversibility, complete residual-influence tolerance set, consequence class, and decision informed parameterize evidence relevance, graph and semantic-path eligibility, output form, recipient duties, validation, and refusal. An authorized ledger snapshot is then interpreted through the [semantic object and dependency model](semantic-object-and-dependency-model.md), filtered by those proposition fields together with identity scope, lifecycle, [semantic path composition](../ontology/semantic-path-composition.md), and [derivation authority](visibility-and-derivation-authority.md), and projected as a typed graph view. A declared computation may derive Common standing only for an approved subject-presented common-view class whose complete surface remains `limited-reversible`. A `limited-reversible` recipient projection may include that standing as a separately labeled prior. A `material-controlled` or `high-consequence` projection must satisfy [Common independence and design-selection lineage](common-independence-and-design-lineage.md): runtime Common removal leaves it unchanged, while a precommitted Common-blind development lineage shows relevant Common information did not generate, choose, tune, validate, or approve the method. An evidence-sufficiency test independently decides whether the proposition's bounded substantive question may be answered; if so, a separately accountable interpreter may author a [bounded substantive assessment](bounded-substantive-assessment.md). Presentation then compresses one permitted output without merging their meanings.

## Global and contextual

The graph may span the same RataHQ system so that trust can bridge disconnected application surfaces. Cross-community discovery is useful because paths can reach communities that a recipient does not already know. Meaning remains contextual because an edge is eligible only through its semantic object and dependency types, domain, authority, time, identity/influence rule, and approved mapping path. A broad result that drops those qualifiers violates the model.

## Invariants

- Every derived output identifies the reliance proposition and version, ledger snapshot, graph view, vocabulary-pack and mapping versions, anchor policy, method version, and represented time; no output survives a material proposition change without renewed eligibility review.
- Every included edge traces to active semantic objects and canonical upstream dependencies; copies never multiply independence.
- Negative, cautionary, conflicting, disputed, and missing material follows the explicit [nonnumeric signal policy](negative-and-conflicting-signals.md).
- A rating never invisibly fuses Common standing, recipient-relative trust, evidence sufficiency, and bounded substantive assessment.
- A recipient cannot infer undisclosed claims from a sufficiency result.
- Direct experience has a declared update relationship to portable prior trust.
- Retraction or dispute changes eligible derivations without pretending the original event never existed.

## Standing-method disposition

> **2026-11-10.** The disposition below is superseded for production. RataHQ serves live trust opinions computed by [evidence-flow trust](evidence-flow-trust.md) under the owner's written [live trust risk acceptance](live-trust-risk-acceptance-2026-11-10.md). What follows remains true of `ContextualTypedLipschiTrust-Exp-1`, which did not go live.

The current [standing-method decision](standing-propagation-method-selection.md) authorizes one clipped-restart family only as an offline and non-person-affecting shadow falsification target. Its [computation contract](standing-propagation-computation-contract.md) and [parameter registry](standing-parameter-registry.md) do not authorize a person-facing output, production calibration, service or deployment. The only authorized production-target disposition is direct evidence/no propagation, no implemented production surface is claimed, and Common and recipient-relative propagation remain disabled. Its canonical-principal/control transform and direct-experience transition are exact conceptual constraints recorded by the [first cold-review reconciliation](../prior-art/standing-propagation-cold-review-reconciliation.md), not empirical validation. The [renewed reconciliation](../prior-art/standing-propagation-renewed-cold-review-reconciliation.md) further separates raw semantic state, accountable principal/control budget and presentation alias, forbids default object collapse, and gives all 22 families one global governed-state wrapper.

This is the current **conceptual model and knowledge foundation**, not an implementation authorization. The Stage 11 experimental formula is selected only as a falsifiable conceptual target; no production formula, storage, service, endpoint, deployment or numeric production calibration is selected here.
