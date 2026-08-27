---
type: Vocabulary
title: Rating vocabulary
description: Distinct terms prevent inference outputs, coverage dimensions, sufficiency, confidence, uncertainty, selection, and recency from collapsing into one quality signal.
tags:
  - rating
  - vocabulary
  - uncertainty
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Rating vocabulary

| Term | Meaning |
| --- | --- |
| **Assessment conclusion** | The bounded answer authored by an interpreting authority under the [substantive-assessment contract](../trust/bounded-substantive-assessment.md). It may be favorable, unfavorable, mixed, or categorical. The rating merely presents it. |
| **Graph coverage** | Which eligible nodes, edges, components, and anchor-connected paths are represented by the graph view. It says nothing by itself about relevant human activity. |
| **Observation coverage** | Which relevant periods, contexts, conditions, and observable activity the admitted evidence could speak to. It describes reach, not quality. |
| **Source integration status** | Whether a relevant source is connected, absent, unavailable, or known to exist outside integration. It is not evidence about the subject. |
| **Disclosure scope** | Which material classes and frame were authorized for this recipient and proposition. It must not leak facts about material outside that authorization. |
| **Evidence strength** | How directly, independently, authoritatively, and reliably the included evidence bears on the question. Strong evidence can support an unfavorable conclusion. |
| **Sufficiency** | Whether the named coverage dimensions and evidence strength meet the public minimum needed to answer the question at all. Insufficient means not rateable, not incapable. |
| **Confidence** | The interpreting authority's warranted confidence that the conclusion follows from the authorized inputs under the declared method and purpose. It is not confidence in the person's worth or future success. |
| **Uncertainty** | The known reasons the conclusion could differ, including limits in a named coverage dimension, conflicting evidence, attribution limits, model assumptions, or sampling variation. |
| **Profile satisfaction** | Whether the supplied material satisfies the purpose profile under its named selection regime. “Profile-satisfied” alone never means complete or representative. |
| **Selection regime** | Subject-curated, frame-complete, rule-bound sample, or illustrative rules governing what was supplied and therefore what conclusion is permitted. |
| **Recency** | The relationship between evidence time and the question's declared freshness need. Recency is separate from strength and favorability. |

Interfaces and contracts must not collapse these properties—or the four noninterchangeable trust outputs—into one “evidence score.” Low confidence, absence, inaccessibility, non-disclosure, and not-answerable states may not be rendered as visually adverse judgments about the person. A protected input may not influence even availability or confidence unless its authority permits that outward derivation under the [noninterference contract](../trust/visibility-and-derivation-authority.md).
