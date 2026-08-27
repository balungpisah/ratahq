---
type: Taxonomy
title: Evidence kinds
description: A provisional evidence-facet model preserves who made a claim, how it was supported, and which interpretation was added.
tags:
  - evidence
  - claims
  - provenance
status: draft
normative_stability: mixed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Evidence kinds

RataHQ's current working model uses six evidence facets. The first five primarily describe how support originated; derived interpretation describes a later ontological level. This asymmetry is explicit: the separation principle is stable, while the count, names, and axes remain open. Facets may support or challenge one another but are never collapsed into a generic “verified” label.

## Current working facets

### Self-declaration

A subject makes a claim about themself, their activity, an outcome, or their interpretation. It is useful for intent, context, goals, preferences, and leads for further evidence. A self-authored claim cannot independently increase an evidence rating, even when it is detailed, internally consistent, signed, repeated, or accompanied only by artifacts controlled by the same author. It may affect completeness or invite corroboration, but independence requires a source whose evidence is not under the claimant's sole control.

### Human testimony

An identified person states what they observed or judged about a subject in a defined relationship and context. Testimony must preserve the witness's vantage point, time, possible conflicts, and whether the statement describes direct observation, hearsay, or opinion.

### App-witnessed activity

An app reports events or state changes inside its declared observation boundary. The claim must identify the app, the account or actor attribution available to it, the relevant event context, and known blind spots. App-witnessed activity can establish that the app observed an event; it does not by itself establish intent, authorship beyond its attribution controls, or outcome quality.

### Institution-issued achievement

An institution, acting through an authorized process, issues a credential, award, completion, status, or result. The evidence supports that the institution made that determination under a stated scope. It does not turn the institution's judgment into universal or permanent truth.

### Reviewed outcome

A reviewer or defined review process evaluates an output against disclosed criteria. The record must retain the reviewed object or a stable reference, criteria, reviewer authority, method, result, conflicts, and limits. A reviewed outcome is stronger for the reviewed question than raw activity volume, but remains scoped to the review.

### Derived interpretation

A person or system draws a conclusion from one or more underlying claims. It must cite its inputs, distinguish inference from observation, state the method and uncertainty, and remain recomputable or explainable when inputs change. A derived interpretation never inherits more certainty, independence, or authority than its support permits.

## Separation and combination

A record declares every applicable facet and what each facet means. When one artifact plays several roles, those roles may be represented as linked claims or as explicitly separated facets: a forum post can be self-declared content and app-witnessed publication; a review can be a human-authored statement and a reviewed outcome. No arbitrary “exactly one primary kind” choice may erase that difference.

If a contribution has several independent forms of support, RataHQ preserves their links: for example, an app-witnessed change, a colleague's testimony, and a reviewed outcome about the resulting work. Consumers can see agreement, contradiction, independence, and scope rather than an unexplained composite badge.

Multiple claims from one controlling source do not become independent through repetition or format changes. A person's statement quoted by their own app export is still self-authored unless the app independently witnessed the claimed event. Likewise, an institution's authenticated issuance and a later interpretation of it are two claim kinds with different authorities.

No kind is globally superior. Fitness depends on the question and audience or purpose: self-declaration is authoritative for a person's stated goal; an app can be authoritative about events it recorded; an institution can be authoritative about what it issued; a reviewer can be authoritative only within the review mandate. This question-specific authority is defined in [authority and claims](./authority-and-claims.md).

All current facets use the same [claim lifecycle](./claim-lifecycle.md), with facet-specific withdrawal, correction, supersession, dispute, revocation, expiry, and finality semantics. The observation contexts that produce evidence are described in the [activity spectrum](./activity-spectrum.md); its six example rows are not a one-to-one taxonomy and the matching count is accidental.

This card remains draft until representative collective, assisted, community, mixed-facet, and unobserved-work cases confirm or replace the working axes.
