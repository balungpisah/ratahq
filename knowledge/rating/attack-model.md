---
type: Threat Model
title: Trust and rating attack model
description: Identity, evidence, graph, anchors, semantics, interpretation, and disclosure can all be manipulated; defenses remain testable hypotheses.
tags:
  - rating
  - threats
  - abuse
  - evidence
status: draft
---

# Trust and rating attack model

RataHQ operates where subjects, communities, witnesses, apps, issuers, reviewers, anchor stewards, vocabulary stewards, and recipients may all face incentives to shape trust. This attack model asks how the ledger, typed graph, standing, recipient-relative trust, evidence sufficiency, or compact rating can become misleading even when some inputs are authentic. It informs tests and review; it does not label every unusual pattern as abuse or claim that any defense is attack-proof.

Candidate defenses below are hypotheses to evaluate. Each can create false positives, exclusion, privacy costs, or new attack surfaces, so none is a guarantee and none should silently become an accusation.

## Threats and candidate defense hypotheses

| Threat | Manipulation and likely harm | Candidate defense hypotheses and limits |
| --- | --- | --- |
| **Fake identity or account control** | An attacker invents a person, impersonates another person, shares an account, or attributes group activity to one subject. Apparently valid events then support the wrong identity. | Hypotheses include scoped identity binding, source-specific attribution statements, account-control change signals, cross-source consistency checks, and a contest path for impersonation. Stronger identity checks may exclude legitimate pseudonymous or low-documentation contributors and still cannot prove who performed every action. |
| **Sybil farming and whitewashing** | One operator creates identities, transfers trust among them, discards exposed identities, and re-enters under fresh ones. | Hypotheses include costly or plural identity assurance, recipient-rooted computation, restart and attenuation, bounded influence, entry-age context, and uncertainty. None proves one-human-one-node or makes a global walk Sybil-proof; pseudonymity and legitimate re-entry must remain possible. |
| **Reciprocal or collusive groups** | Participants coordinate endorsements, reviews, interactions, or work attribution so each member appears independently corroborated. A dense group can manufacture consensus while preserving superficially distinct identities. | Hypotheses include relationship disclosure, conflict declarations, common-pattern analysis, reviewer diversity, independent outcome evidence, and limiting the confidence contributed by tightly connected sources. Legitimate teams and communities also coordinate, so network patterns are reasons for scrutiny rather than proof of collusion. |
| **Anchor or steward capture** | An actor gains control of seeds, trust mass, mappings, or policy rollout and changes global effects while the formula appears unchanged. | Hypotheses include diverse independent roots, public allocation, separation of duties, concentration reporting, impact simulation, staged changes, monitoring, contest, and rollback. Governance can still be captured slowly or through correlated institutions. |
| **Context laundering** | A valid edge is relabeled, broadly mapped, or copied across domains so unrelated standing appears applicable. | Hypotheses include typed edges, versioned vocabulary packs and mappings, asymmetric relations, mapping authority, expiry, semantic-path explanations, and re-derivation. Ontologies encode institutional choices and can themselves reproduce bias or capture. |
| **Volume farming** | A subject produces messages, commits, clicks, tasks, streaks, or low-value artifacts optimized for whatever appears to increase a rating. Quantity crowds out relevance, difficulty, and outcomes. | Hypotheses include treating volume as descriptive context, requiring question-relevant evidence, emphasizing reviewed outcomes and bounded quality judgments, detecting abrupt or repetitive patterns, and capping the interpretive effect of redundant events. Any cap or pattern rule may undervalue genuinely high-volume work and remains an evaluation candidate, not a selected formula. |
| **Misrepresented assistance or authorship** | Fluent text, generated outputs, delegated work, ghost work, or shared accounts are presented as evidence of a contribution the subject did not make. | Hypotheses include the [attribution and assistance model](../evidence/attribution-and-assistance.md), evidence of attributable decisions and responsibility, and scoped review. Legitimate AI-assisted or collaborative work is not an attack, and AI-detection classifiers are not definitive proof. |
| **Compromised apps or issuers** | A compromised, malicious, coerced, or careless app, institution, or reviewer issues authentic-looking but false or mis-scoped claims. Provenance can faithfully identify the compromised source while the content remains untrustworthy. | Hypotheses include separating the observing system from its accountable operator, explicit authority boundaries, incident signals, source-loss states, revocation, independent corroboration, downstream notice, and rapid reconsideration. Source reputation can itself be gamed or stale. |
| **Repeated or dependent sources** | One claim is copied across exports, apps, institutions, witnesses, or derived summaries and mistaken for multiple independent observations. The same upstream error gains artificial weight through repetition. | Hypotheses include source-lineage inspection, common-origin grouping, claim deduplication, and visible concentration or independence indicators. Lineage may be incomplete, and similar independent observations must not be automatically collapsed merely because they agree. |
| **Stale evidence** | Old achievements, roles, reviews, or activity are presented as current capability after skills, conditions, authorization, or source integrity have changed. | Hypotheses include showing evidence and observation periods, purpose-specific freshness review, stale-state propagation, refresh conditions, and supersession links. There is no universal expiry period: old evidence may remain relevant, while recent evidence may already be invalid. |
| **Retaliation or coercive testimony** | A manager, colleague, institution, community, or recipient uses a negative claim, withheld endorsement, coordinated dispute, or threatened disclosure to punish a person. The threat can also deter legitimate contest. | Hypotheses include conflict and relationship context, protected contest and response paths, disagreement visibility, evidence-based review, source concentration limits, and safety-sensitive disclosure. These measures cannot eliminate power imbalance and may themselves expose the person unless access is carefully bounded. |
| **False completeness or compelled disclosure** | A subject or intermediary falsely claims that a trust projection satisfies a public purpose profile, or a recipient demands excessive disclosure and treats refusal as adverse. | Hypotheses include public purpose profiles, non-adverse sufficiency outcomes, preview before authorization, refusal to certify a complete passport, and recipient duties. RataHQ must never expose hidden facts as an anti-omission defense. |
| **Bad-faith or coordinated disputes** | A rival or coordinated group files weak, repetitive, retaliatory, or strategically timed disputes to stigmatize a subject or freeze a consequential rating. | Hypotheses include standing, grounds and evidence requirements, consolidation, proportional interim treatment, bounded resolution, conflict review, and contestable abuse findings under [dispute due process](../evidence/dispute-due-process.md). Friction must not suppress good-faith or safety-sensitive challenges. |
| **Strategic rating question or domain** | An author selects a flattering window or labels a whole-person judgment as a domain such as “overall contribution” or “trustworthiness.” | Hypotheses include policy-level forbidden questions, a question narrower than the person, public purpose profiles, named interpreting authority, and independent governance review. Narrow wording can still hide an impermissible construct. |
| **Manipulated comparison population** | An author chooses, filters, duplicates, or changes a percentile cohort to produce a desired relative position without changing the person's evidence. | Hypotheses include public cohort definitions and versions, inclusion rules, sensitivity analysis, auditability, minimum sample and stability tests, and refusal when the comparison is indefensible. A disclosed cohort can still be biased or gameable. |
| **Rating laundering and recipient recombination** | A scoped rating is copied into an unrelated decision, stripped of uncertainty, used as an automated cutoff, or combined with other ratings into a de facto global rank. | Hypotheses include non-commensurability metadata, semantic depths that travel with delivery, recipient duties, use logs, expiry, misuse reporting, and refusal of incompatible integrations. Once copied, prevention is imperfect; accountability and remedy remain required. |

## Cross-cutting attack surfaces

An attacker can combine threats. A Sybil farm may join a reciprocal group, capture an anchor, misrepresent assisted work to farm volume, route one claim through repeated sources, approve a broad mapping, manipulate a comparison cohort, and launder the result into another purpose. A compromised issuer may retaliate through an authentic revocation. Defense evaluation must therefore consider compound attacks and the interaction among identity, topology, anchors, semantics, source independence, lifecycle state, purpose, recipient behavior, and disclosure.

Attack resistance also applies to computation and interpretation. Standing can be manipulated through seed selection, edge normalization, graph-window choice, permissive mappings, an unsuitable purpose, a confidence statement that ignores coverage gaps, an unannounced method change, or visual treatment that makes a tentative conclusion look final. The three depths in [progressive disclosure](./progressive-disclosure.md) must expose these boundaries consistently.

## Evaluation obligations

Any proposed defense should be tested for:

- whether it reduces the targeted manipulation under realistic incentives;
- false positives against legitimate collaboration, pseudonymity, accessibility needs, AI-assisted work, and uneven activity patterns;
- disparate exclusion of people with fewer credentials, integrations, or conventional work histories;
- whether an attacker can cheaply adapt or shift the manipulation elsewhere;
- privacy, consent, retaliation, and compelled-disclosure harms;
- whether the defense remains understandable and contestable at the point of consequence; and
- behavior under compromised sources and compound attacks, not only honest inputs.

Suspicion can justify a visible uncertainty increase, narrower claim, request for review, or refusal to draw a conclusion. It must not be silently converted into a factual allegation. Rating constraints are defined in [rating principles](./rating-principles.md), graph constraints in the [trust model](../trust/trust-model.md), and evidence authority in [authority and claims](../evidence/authority-and-claims.md).

This model remains draft because candidate defenses require red-team evidence, false-positive analysis, and recipient-misuse testing before any may be treated as effective.
