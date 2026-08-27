---
type: Policy
title: Human identity, alias privacy, and influence integrity
description: One canonical human counts once while aliases and application memberships remain protected and uncertainty about duplicates is bounded without becoming an adverse judgment.
tags:
  - trust
  - identity
  - pseudonymity
  - sybil-resistance
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Human identity, alias privacy, and influence integrity

Identity privacy and influence integrity are different questions that share one canonical root. One RataHQ `SubjectId` denotes one actual human and is the logical person/influence principal. That person may use many pseudonyms, presentation aliases, application memberships, and authenticators without gaining additional canonical influence or exposing their linkage to recipients. RataHQ does not claim that current technology can always detect duplicate people or avoid false matches.

The pre-2026-08-28 doctrine allowed separate canonical identity contexts for one human and relied only on optional common-control accounting. It is superseded. Plurality now exists below the canonical person as protected aliases and memberships. A second `SubjectId` for the same human is a suspected duplicate or integrity defect, not a legitimate pseudonym.

## Rights and computation invariant

A person may participate through one alias without revealing another alias, civil identity, application membership, or unrelated history to a recipient. The canonical ID is never a public correlator. Alias non-disclosure is not suspicious and cannot itself lower standing, confidence, eligibility, or access.

Within one computation, all authorized edges attributed to the same canonical `SubjectId` share one human influence budget. Different accounts, aliases, credentials, communities, or copied evidence cannot multiply that budget merely by appearing as different surfaces. Source independence remains a separate question: multiple sources are independent only when their control and observation are adequately independent for the claim, not because they name different accounts.

Canonical coalescing does not authorize evidence aggregation. Each graph view still names its permitted application, membership, alias, claim, and purpose scope. A hidden membership or alias cannot contribute merely because the Identity owner knows the same `SubjectId`; eligibility and disclosure authority remain necessary. The internal person coordinate may enforce the influence cap and route rights while explanations and delivered artifacts expose only the authorized alias and the declared accounting assurance.

## Duplicate uncertainty and residual Sybil risk

`provisional`, `suspected-duplicate`, and `contested` people are not presumed to be independent canonical humans for portable influence. The applicable policy chooses, before looking at favorable outcomes, among:

- no portable graph/output eligibility until activation;
- a uniform new-person cap applied to the whole declared class;
- one shared conservative influence ceiling for the unresolved case without asserting the records are one human; or
- class-wide `unavailable` when the consequence requires stronger identity assurance.

Suspicion never becomes a negative edge, fraud label, hidden penalty, public warning, or selective unavailability. A possible duplicate case is protected adjudication data. Resolution follows the [human identity lifecycle](../architecture/identity-context-and-external-account-binding.md); a canonical merge invalidates affected derivatives, and an erroneous-merge split rebuilds them from explicit assignments.

RataHQ accepts residual Sybil risk: a missed duplicate, coordinated distinct people, compromised assurance source, stolen account, or patient whitewashing may survive. Every material computation predeclares attacker budgets including one controller operating 1, 10, 100, and 1,000 attempted accounts; false-merge and missed-duplicate assumptions; graph and time scope; matched baseline; affected measure/unit; uncertainty; upper confidence ceiling; and corresponding tolerance. Larger or materially different threats are unsupported.

The [residual-influence completeness contract](residual-influence-contract.md) remains conjunctive. Every materially decision-relevant effect has a current like-unit ceiling and tolerance or an independently reviewed immaterial/not-applicable disposition. One omitted, stale, incomparable, over-tolerance, or unbounded effect makes the class unavailable. An average or favorable dimension cannot hide a failing dimension, and a normalized output range is not proof of attack resistance.

The **residual-influence envelope** is a technology-neutral tuple rather than a bare number. It records attacker capability and controlled-account budget; a matched control world; each effect measure and unit; graph family, population, domain, policy and time scope; estimate, uncertainty method, confidence level and conservative ceiling; false-merge and missed-duplicate assumptions; and unbounded effects. The preregistration starts from the complete materially decision-relevant harm set. Every foreseeable material effect requires its own disposition; a known directional but unestimated effect is material and unbounded when it can affect the decision. The strictest material effect controls. No average, composite, passing dimension, or favorable aggregate offsets a missing or failed one, and a joint envelope must preserve each material dimension.

The system does not promise zero multiplicative gain from duplicates it fails to detect. If a proposition needs stronger assurance than the envelope supports, the class becomes unavailable before any hidden-link query by an application, graph consumer, or recipient. The Identity owner may enforce the canonical state through its protected interface; the uniform structural limits and unavailable rule remain public and do not expose which person is under review.

## Alias-linkage noninterference

Applications and recipients receive scoped opaque handles, never the canonical `SubjectId`. They cannot enumerate other memberships, reverse-search aliases, compare stable event identifiers across applications, or ask whether two handles share a person. Search, errors, timing, availability, confidence, explanations, proof shape, exports, events, audit views, and support tools preserve that boundary.

Where a recipient is authorized to see one alias surface, an undisclosed alias cannot add evidence, change the value, or create an omission signal. Internal canonical accounting may prevent prohibited multiplicative influence, but it must do so through a predeclared rule whose observable result does not identify the hidden alias. If paired-world testing shows that a viewer can infer linkage with material confidence, the affected alias-scoped output is narrowed or unavailable; privacy is not repaired with a disclaimer.

The person may deliberately authorize a combined projection or a bounded linkage assurance. The grant names aliases/memberships, proposition, recipient, permitted linkage fact, expiry, revocation, explanation, and downstream duties. It does not make all aliases public or authorize unrelated evidence. Identity-policy, computation, disclosure, and review roles remain separated through [decision rights](../governance/decision-rights.md).

Where a purpose actually requires disclosure of a common control relationship among aliases or accounts, the person deliberately enters the separate bounded assurance ceremony. Canonical human accounting itself is not optional, but disclosure and combined evidence use remain optional and purpose-bound.

## Validation and claims

Threat review covers duplicate signup, many-account farming, colluding people, provider recycling, stolen principals, false merge, missed duplicate, repeated-query correlation, probing, and adversarial adjudicator/operator behavior. Evaluation crosses recipients, time, alias combinations, eligibility, confidence, error, latency, explanation, correction, merge, split, backup/restore, and application boundaries.

No standing or rating may be described as Sybil-proof, perfectly deduplicated, or proof of one-human uniqueness. The strongest permissible claim states the human identity policy/version, activation states admitted, unresolved-case rule, attacker envelope, every material measure and tolerance, false-merge and missed-duplicate evidence, residual risk, monitoring horizon, and suspension trigger.

The base alias rights are defined in [alias plurality and protected linkage](../passport/identity-plurality.md). Standing modes are defined in [network standing](network-standing.md), and protected-input behavior in [visibility and derivation authority](visibility-and-derivation-authority.md).
