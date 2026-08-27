---
type: Model
title: Trust outputs
description: Network standing, recipient-relative trust, and evidence sufficiency answer different questions and must be presented separately.
tags:
  - trust
  - standing
  - projection
status: stable
---

# Trust outputs

## Network standing

**Network standing** is a system-wide, domain-specific prior derived from a declared graph snapshot, eligible typed transitions, governed trust anchors, and a versioned method. It asks: *given the system's declared roots and eligible relationships in this domain, how much supported standing reaches this subject?*

It is useful for cross-community discovery and for recipients with little local graph context. It is not “how trustworthy is this person?” A standing result always carries domain, represented period, graph coverage, anchor policy, method version, uncertainty, and a route to explanation. It may be unavailable where the graph or anchors are too weak. Its full contract is in [network standing](network-standing.md).

## Recipient-relative trust

**Recipient-relative trust** asks: *given this recipient's declared roots, purpose, prior relationships, and direct experience, what justified prior may it use with this subject for this domain?* It may use network standing as one input, but does not simply relabel it. The projection explains the relative contribution of recipient roots, system anchors, portable community evidence, and direct experience.

A recipient with no roots may receive only a carefully labeled network-standing prior. A recipient with relevant experience should receive a more personalized result. Different recipients can obtain different outputs without implying that truth changes by observer. See [recipient-relative trust](recipient-relative-trust.md).

## Evidence sufficiency

**Evidence sufficiency** asks whether authorized evidence meets a public minimum to answer a bounded substantive question. It considers coverage, relevance, authority, independence, recency, accessibility, conflict, and observation limits. It is orthogonal to standing: high standing cannot manufacture evidence for a specific capability, and low standing does not negate strong direct evidence.

The non-leakage result is one of: sufficient for the named question, limited to a narrower question, or not answerable from authorized evidence. It must not reveal, count, characterize, or hint that undisclosed adverse material exists. See [evidence sufficiency](evidence-sufficiency.md).

## Presentation rule

An interface may put the three outputs near each other, but it cannot combine them into one unlabeled number, color, or rank. If a compact rating is used, its definition names exactly which output it compresses. Comparison is admissible only across materially compatible domains, purposes, graph and method versions, anchor policies, evidence standards, and time boundaries.

The eventual numeric or categorical forms remain open in [rating form](../rating/rating-form-open-question.md).
