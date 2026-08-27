---
type: Principle
title: Rating principles
description: Contextual ratings compress evidence for limited human attention without reducing a person to one opaque or universal judgment.
tags:
  - rating
  - evidence
  - uncertainty
  - principles
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Rating principles

Ratings are permitted because humans cannot read every claim, graph path, and artifact behind a trust projection. School grades illustrate both sides of the need: a compact judgment helps people act when they cannot reread an entire body of work, yet its familiarity and usefulness do not make it complete or perfectly accurate. A RataHQ rating can direct scarce attention toward relevant evidence, but it is a derived presentation rather than a fact about the person. It must remain bounded by one exact [reliance proposition](../trust/reliance-proposition.md), one named derived output, its evidence, context, method, and time.

A rating is not a fifth inference output. It is an optional presentation of exactly one of the outputs defined in [trust outputs](../trust/trust-outputs.md): common standing, recipient-relative trust, evidence sufficiency, or bounded substantive assessment. Those outputs answer different questions and may not be averaged, stacked, color-blended, or otherwise fused into a single favorable or unfavorable impression.

No whole-person score may represent a person, their worth, character, or universal trustworthiness, whether opaque or transparent. Common standing is a system-common domain prior restricted to a genuinely `limited-reversible`, subject-presented orientation surface and one named Advisory viewer; purpose-relative projection is private and proposition-specific; neither is a global human rank. A rating must not become an automatic eligibility, shortlisting, semantic reconstruction, or substantive decision rule. The [admissible-question policy](admissible-rating-questions.md) constrains what may be rated before any evidence is selected.

## Rating laws

Every rating must satisfy all of these laws:

1. **Use an admissible question.** State a question narrower than the person and justify it under the [admissible-question policy](admissible-rating-questions.md). A broad label such as “overall contribution” or “trustworthiness” is invalid even when transparent.
2. **Declare the reliance proposition.** Identify the relying party, subject, entrusted act, expected behavior, beneficiary and exposed parties, protected resource, conditions, horizon, reversibility, complete residual-influence tolerance set or justified whole-set `not applicable`, consequence class, and exact decision informed. A rating is proposition-specific, not transferable by default.
3. **Bound the evidence and graph.** Identify the authorized evidence window, included facets, graph view, anchor and method versions, observation coverage, method-excluded inputs within that authorized set, and unresolved disputes. Do not infer or describe material outside the trust projection. More activity or connectivity is not automatically better evidence.
4. **Keep authority scoped.** Inputs retain the authority and limits of their source. Repetition from one controlling source does not create independent corroboration, and a derived rating cannot inherit more authority than its inputs.
5. **Keep outputs and properties distinct.** Name the one output being presented. Use [graph coverage, observation coverage, source integration status, disclosure scope, profile satisfaction, evidence strength, sufficiency, confidence, uncertainty, and recency](rating-vocabulary.md) only with their defined meanings. Missing, conflicting, weakly attributed, or narrowly observed evidence remains visible without becoming false precision or an unstated negative conclusion.
6. **Carry recency.** State the period represented, the freshness of material inputs, and whether later events may have changed the conclusion. Historical evidence can remain relevant without being presented as current.
7. **Open back to evidence.** A reader can move from the rating to its explanation and then to the supporting and challenging claims. The required depths are defined in [progressive disclosure](./progressive-disclosure.md).
8. **Remain revisable and contestable.** Corrections, disputes, revocations, expiry, new evidence, or a changed purpose can make a rating stale or supersede it. The subject can challenge inputs and interpretations without being able to rewrite independent evidence.
9. **State selection and satisfaction without leaking omissions.** Apply the public [purpose profile](../passport/purpose-profile-and-materiality.md) and [disclosure-selection regime](../trust/disclosure-selection.md). Show the declared evidence window, selection regime, and whether the supplied set is profile-satisfied, profile-limited, or not answerable; never reveal, count, characterize, or hint at protected inputs.
10. **Resist strategic manipulation.** Ratings must be evaluated against the [attack model](./attack-model.md). Suspicious patterns may reduce confidence or trigger review, but they do not by themselves prove misconduct.

## What a rating communicates

A rating communicates a bounded conclusion, not a measurement of an entire human. At minimum its meaning includes the named interpreting authority acting as rating author and:

- the question and contribution domain being summarized;
- the intended audience or decision purpose;
- the covered context and time window;
- the conclusion at whatever form is ultimately selected;
- confidence, material uncertainty, and evidence sufficiency as distinct properties;
- recency and any stale or expiring inputs;
- the breadth, independence, and kinds of supporting and challenging evidence;
- active disputes, material contradictions, and authorized coverage limits; and
- a route to explanation and proof.

The terms in this section have their exact meanings in [rating vocabulary](rating-vocabulary.md). Low confidence is not a low conclusion, insufficient evidence is not poor performance, and non-disclosure is not evidence of inactivity or deception.

Ratings are comparable only when their questions, contexts, purposes, output definitions, evidence standards, graph and anchor policies, method versions, and time boundaries are materially compatible. Sharing a label or display form does not make two ratings commensurable, and domain-specific ratings must never be combined into a whole-person score.

Recency is similarly contextual. Older evidence may be highly probative for a durable achievement and weak for a rapidly changing capability. A freshness statement must therefore explain why time matters for the rated question rather than applying one universal decay assumption.

## Activity does not collapse into volume

Evidence may begin with ordinary text discussion and extend to real activity tracked by apps, human testimony, institutional issuance, or reviewed outcomes. These observation contexts are described in the [activity spectrum](../evidence/activity-spectrum.md), and their claims retain the distinctions in [evidence kinds](../evidence/evidence-kinds.md).

Message counts, commits, hours, clicks, streaks, endorsements, and repeated claims can describe activity within a source boundary. They cannot alone establish originality, attribution, difficulty, judgment, benefit, or outcome quality. AI-assisted discussion may be useful evidence of a process, yet fluent volume is not independent evidence that the subject performed or understood the claimed work. A small, well-scoped reviewed outcome may be more informative than a large stream of activity.

## Boundaries

Authentication can support origin and integrity, but authenticated evidence can still be false, compromised, stale, irrelevant, collusive, or incomplete. Attack resistance means that manipulation is considered, limitations stay visible, and consequential conclusions remain inspectable and contestable; it does not mean that a rating is attack-proof.

These principles deliberately choose no rating formula, threshold, weighting, architecture, implementation language, protocol, or final visual form. The alternatives and their evaluation criteria remain an [open question](./rating-form-open-question.md).
