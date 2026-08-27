---
type: Principle
title: Person-controlled disclosure
description: A person authorizes passport information for a defined purpose, audience, and scope instead of making their history generally available.
tags:
  - person-control
  - disclosure
  - authorization
  - privacy
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Person-controlled disclosure

Control belongs to the person represented by the [living passport](living-passport.md). Holding information or evidence does not give RataHQ, a community, a recipient, or an edge application an open-ended right to disclose, reuse, or redistribute it.

## Purpose-bound authorization

Disclosure requires the person's purpose-bound authorization. The authorization connects a defined purpose with a defined audience and scope. It answers, in human terms:

- what reliance purpose or relationship the disclosure serves;
- who is intended to receive it;
- which claims, context, and evidence are in scope;
- the period during which the authorization applies; and
- whether the person has changed or withdrawn it.

These dimensions are product commitments, not a selected technical mechanism. How authorization is represented, transported, or enforced remains an implementation question.

Before authorization, the person sees the proposed trust projection, its public [purpose profile](purpose-profile-and-materiality.md), the named recipient, the interpreting authority, the requested evidence classes and derived outputs, the graph coverage, observation coverage, source integration status, disclosure scope, profile satisfaction, and the recipient's duties. Authorization obtained without that intelligible preview is invalid.

## Selection, not exposure

The person can construct a trust projection appropriate to the purpose rather than expose the entire passport or ledger-associated history. A concise claim may be sufficient; supporting context or evidence can be shared progressively when useful. Omitting information outside the authorized view is normal and must not be treated as suspicious. RataHQ must never reveal, count, characterize, or hint at hidden claims, including by labeling a view “adverse evidence excluded.” An interpreting authority may conclude only that authorized evidence is sufficient or not sufficient for its public purpose profile; it may not use inaccessible ledger knowledge to send an adverse omission signal.

Person control over disclosure does not make a chosen subset representative. Before authorization, the projection names the governing [disclosure-selection regime](../trust/disclosure-selection.md), permitted conclusion, declared frame and selection authority if any. Subject-curated examples may support claims about those examples but not typicality or absence. A **Frame-complete set** or **Rule-bound sample** supports broader conclusions only under its declared, verifiable selection rule. Illustrative evidence adds explanation, not coverage. No complete label is permitted merely because the supplied set meets a minimum.

RataHQ does not inspect hidden private material to test whether a curated set is favorable. Instead, it prevents outcome-conditioned selection from masquerading as representative by narrowing the permitted conclusion. Thus hidden material remains noninterfering while the recipient receives an honest selection claim.

The [three clocks](three-clocks.md) do not override this boundary. Foundational information can remain private even when it is stable, accumulated achievements can be selectively presented, and living community activity can remain contextual. Stability, recency, and evidence strength do not independently authorize disclosure.

Person control applies to the person's private material; it does not let the person rewrite an independent claimant's assertion. Independent authority likewise does not grant unlimited use. The [visibility and derivation policy](../trust/visibility-and-derivation-authority.md) separates admission, computation, disclosure, and explanation so neither side becomes absolute.

## Intent and availability

Current intent and availability require explicit treatment because they can change faster than the passport's historical information. A past willingness to collaborate, join, travel, provide help, or hear about requests is not continuing authorization. Applications should rely on the person's current state and the authorization attached to the present purpose.

## Anti-dossier boundary

RataHQ must not offer a public background-check database, a people-search surface, or unrestricted browsing of passport or ledger-associated histories. Person control is not satisfied merely by allowing corrections after broad publication. The default relationship is a person deliberately presenting an authorized projection to a particular recipient context.

[Common standing](../trust/network-standing.md) follows that default rather than creating an exception. Participation authorizes the common computation, not open person-level access. The subject or an explicitly authorized presenter initiates an expiring, nontransferable grant for one named viewer and one subject; the viewer cannot enumerate participants, look up a person by identifier, reverse-search a standing value, or browse histories. The method manifest may be public, but the person-level result is not. Revocation stops future access and refresh but cannot erase a lawful viewer's memory or an illicit copy, so the complete consequence classification must treat disclosure as partly irreversible and refuse any class for which that loss is material.

Control after delivery is necessarily limited but not abandoned. [Recipient duties](recipient-duties.md) bind use, retention, onward disclosure, lifecycle notices, and remedy; [retention, erasure, and exit](retention-erasure-and-exit.md) define what later withdrawal can and cannot change.
