---
type: Vocabulary
title: Rating vocabulary
description: Distinct terms prevent evidence coverage, strength, sufficiency, confidence, uncertainty, and completeness from becoming an ambiguous quality signal.
tags:
  - rating
  - vocabulary
  - uncertainty
status: stable
---

# Rating vocabulary

| Term | Meaning |
| --- | --- |
| **Conclusion** | The bounded answer to the named rating question. It may be favorable, unfavorable, mixed, or categorical. |
| **Coverage** | Which relevant periods, contexts, sources, and observable activity the authorized evidence can speak to. Coverage describes reach, not quality. |
| **Evidence strength** | How directly, independently, authoritatively, and reliably the included evidence bears on the question. Strong evidence can support an unfavorable conclusion. |
| **Sufficiency** | Whether coverage and evidence strength meet the public minimum needed to answer the question at all. Insufficient means not rateable, not incapable. |
| **Confidence** | The interpreting authority's warranted confidence that the conclusion follows from the authorized inputs under the declared method and purpose. It is not confidence in the person's worth or future success. |
| **Uncertainty** | The known reasons the conclusion could differ, including missing coverage, conflicting evidence, attribution limits, model assumptions, or sampling variation. |
| **Profile-complete** | The trust projection meets the declared purpose profile. It never means the ledger, passport, or person is completely described. |
| **Recency** | The relationship between evidence time and the question's declared freshness need. Recency is separate from strength and favorability. |

Interfaces and contracts must not collapse these properties into one “evidence score” or use low confidence as a visually negative judgment about the person. When a property is unavailable, it is marked unknown rather than silently substituted with another.
