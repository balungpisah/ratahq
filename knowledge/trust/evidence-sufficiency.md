---
type: Policy
title: Evidence sufficiency
description: Sufficiency decides whether authorized evidence can answer a bounded question and remains independent of favorable standing or outcome.
tags:
  - trust
  - evidence
  - sufficiency
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Evidence sufficiency

**Evidence sufficiency** is a gate on what RataHQ may responsibly conclude. It asks whether the authorized evidence has enough relevant observation coverage, source integration, disclosure scope, profile satisfaction, strength, independence, recency, accessibility, and authority to answer one bounded question.

Sufficiency is neither favorability nor confidence. Strong sufficient evidence may support an unfavorable conclusion. Weak evidence about an excellent contributor remains insufficient. High network standing cannot manufacture proof of a capability, and low or unavailable standing cannot invalidate strong direct evidence.

## Evaluation

A public purpose profile declares:

- the exact question and domain;
- material contexts and represented period;
- acceptable evidence kinds and minimum observation coverage;
- necessary authority and source-independence conditions;
- freshness and lifecycle requirements;
- treatment of conflicts, disputes, and protected proof under [noninterference](visibility-and-derivation-authority.md#protected-input-noninterference); and
- when a narrower question remains answerable.

The named interpreting authority applies that profile only to material the person authorized it to use. It may return sufficient, sufficient only for a narrower declared scope, or not answerable.

Sufficiency also depends on the [disclosure-selection regime](disclosure-selection.md). A subject-curated set can be sufficient for claims about the supplied examples while remaining insufficient for a claim about typical performance or a whole period. Only a valid frame-complete set or rule-bound sample may support the corresponding coverage or representative conclusion.

## Non-leakage

The result may state the public profile, authorized period, selection regime, supplied evidence classes, and visible limitations. It must never reveal, count, characterize, or hint at undisclosed claims. “Not answerable,” “unobserved,” “unmapped,” “not disclosed,” and **unknown** are epistemic states, not adverse trust signals. They establish no fact of unreliability, dishonesty, inactivity, or low standing.

## Epistemic meaning and decision response

No-adverse-inference does not promise a favorable real-world outcome. A recipient remains responsible for a **decision response** under uncertainty and may decline a particular reliance when the unassessed harm is material and the response is proportionate to that bounded risk. It may not translate unknown into a negative fact, use it as a proxy for a disfavored identity or community, or demand broader disclosure by calling refusal suspicious.

A proportionate uncertainty policy is public before disclosure and states:

- the consequence class and why affirmative evidence is necessary for the entrusted action;
- less restrictive alternatives such as a narrower task, supervision, staged access, an alternative evidence path, or human review, and why any unavailable alternative is infeasible;
- notice to the person distinguishing the epistemic state from the operational decision and identifying the accountable decision-maker;
- periodic impact and disparate-impact review across identity, community, documentation, and observation-coverage conditions; and
- a contest, correction, reassessment, and remedy path for misuse or disguised adverse inference.

If a purpose structurally requires evidence that legitimate participants cannot safely provide, RataHQ must mark the purpose profile incompatible or narrow the question. It must not promise that every unknown state can avoid an unfavorable decision, only that the decision cannot pretend unknown is distrust and must satisfy the declared safeguards.

## Graph relationship

Graph connectivity and standing have graph-coverage properties, but they do not replace substantive evidence or its observation coverage, source-integration status, disclosure scope, and profile satisfaction. If a trust projection includes both standing and a capability conclusion, each receives its own sufficiency statement. This prevents a socially central person from receiving unsupported competence claims and an unknown outsider from having valid evidence ignored.

The detailed property vocabulary remains in [rating vocabulary](../rating/rating-vocabulary.md); [purpose profiles](../passport/purpose-profile-and-materiality.md) govern materiality and disclosure.
