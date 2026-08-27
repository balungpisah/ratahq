---
type: Feasibility Map
title: Technology affordances and limits
description: Current technology can represent and test typed trust candidates, but cannot establish their truth, usefulness, semantic legitimacy, fairness, privacy, or attack resistance.
tags:
  - trust
  - feasibility
  - technology
status: draft
normative_stability: mixed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Technology affordances and limits

RataHQ needs both an ideal direction and an honest account of what present technology can enable heuristically. This knowledge foundation distinguishes technical affordance from validated product mechanism and leaves architecture selection to a later phase.

## Feasible now in principle

Existing systems technology can support:

- authenticated, signed, or otherwise integrity-protected claims with source provenance;
- verifiable credentials and scoped delegation without requiring every claim to use them;
- durable event and lifecycle histories with correction, revocation, and re-derivation;
- global graph construction and Markov, personalized-walk, bounded-depth, or other iterative computations at useful scale;
- versioned vocabulary packs, stable identifiers, explicit mappings, and semantic filters;
- recipient-rooted projections, privacy-aware access control, one protected canonical person coordinate with application-scoped pseudonymous aliases, and selective disclosure;
- immutable pre-selection authorizations, immutable realized eligible/excluded dependency records, separately immutable pre-execution derivation specifications, linked immutable post-execution result manifests, counterfactual sensitivity checks, and human-legible reason traces;
- simulation of honest, Sybil, collusive, captured-anchor, and context-laundering scenarios; and
- delivery receipts, lifecycle notices, audit logs, and contractual enforcement signals for recipients.

These capabilities are sufficient to prototype and evaluate bounded candidates. They do not establish that a trust cold-start bridge will be useful, legitimate, fair, privacy-preserving, or safer than no propagation.

## Not guaranteed by current technology

No available mechanism automatically guarantees:

- that an authenticated claim is true, fair, relevant, or independently observed;
- that one account equals one human, or that a registration/proofing mechanism can perfectly enforce one-human-one-canonical-ID; a human may legitimately have many accounts and aliases beneath the canonical person;
- Sybil-proof or collusion-proof Common standing under arbitrary anchors and topology; a complete residual-influence evaluation only describes preregistered capabilities and budgets, matched baselines, the enumerated material measure set, graph/population/time scopes, and confidence ceilings;
- objective mappings across cultures, communities, occupations, and purposes;
- a universal transitivity law for trust;
- perfect detection of copied evidence, coordinated actors, compromised issuers, or patient capture;
- perfect privacy once a recipient learns information, or remote deletion of human memory and unauthorized copies;
- explanation that reveals every path without exposing protected third parties; or
- unbiased consequential use merely because a model is transparent.

Current technology also cannot simultaneously promise perfect duplicate detection, zero false merges, zero residual Sybil gain, hidden-alias non-correlation, and resistance to output probing. The [identity and influence policy](identity-and-influence-plurality.md) therefore treats one-human-one-canonical-ID as the intended semantic invariant while requiring provisional/suspected-duplicate states, non-adverse containment, explicit false-merge and missed-duplicate evidence, protected aliases/memberships, a declared residual Sybil envelope, and `unavailable` where the needed assurance is unsupported. “Bounded” means preregistered evaluation at attacker budgets including 1, 10, 100, and 1,000 attempted accounts, with a complete material-harm inventory and per-measure baseline, unit, graph/population/time scope, estimate, uncertainty, ceiling, and tolerance. It does not mean perfect deduplication or an unbounded-attacker guarantee. Missing/stale evaluation, omitted effects, incomparable units, breached ceilings, or material unbounded effects make the class unavailable; the strictest effect controls. The concrete identity/privacy mechanism and numeric policy remain open.

## Heuristic contract

A heuristic is acceptable only when its target, calibration evidence, false-positive cost, attack adaptation, uncertainty, and contest path are declared. Structural signals may cap influence or trigger review; they do not prove malicious intent. Identity assurance may weight confidence in continuity; it does not establish character or performance. Semantic similarity may propose mappings; it does not approve them.

## Staged validation

Any empirical loop follows the [propagation falsification protocol](propagation-falsification-protocol.md) and [direct-experience contract](direct-experience-transition.md). It preregisters independent outcomes, exposure and confounding treatment, graph families, simple and no-propagation baselines, attacker budgets, minimum useful benefit, rejection thresholds, fairness and exclusion, leakage, and explanation fidelity. The project deepens only where a candidate passes every precommitted boundary; otherwise the safer baseline wins.

This map selects no storage architecture, graph engine, identity protocol, formula, threshold, credential format, privacy technique, or implementation language.
