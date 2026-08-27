---
type: Open Question
title: Rating form open question
description: The final rating form remains open while percentile, calibrated bands, categorical judgments, profiles, and narratives are evaluated against shared criteria.
tags:
  - rating
  - open-question
  - evaluation
status: draft
normative_stability: mixed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Rating form open question

The final mechanics and presentation of a rating are an open question. Percentile, calibrated bands, categorical judgments, multidimensional profiles, evidence-strength indicators, and concise narrative summaries are candidates; none must be treated as selected. Different domains or purposes may ultimately justify different forms, but that possibility is also a hypothesis to evaluate rather than a decision.

This question cannot be resolved by choosing the format that looks most precise. Any candidate must preserve the laws in [rating principles](./rating-principles.md) and the first-glance, explanation, and proof depths in [progressive disclosure](./progressive-disclosure.md).

## Candidate forms and unresolved problems

| Candidate | Potential value | Unresolved problems |
| --- | --- | --- |
| **Percentile** | Gives a compact relative position within a reference population and may be familiar to readers. | It requires a defensible comparison population, sampling boundary, time window, and treatment of authorized coverage and missing observation. The result changes when the cohort changes even if the person's evidence does not. Small, biased, gameable, or non-representative cohorts create unstable precision; ties and sparse evidence complicate ranking; relative position does not show absolute capability; and readers may misread a scoped percentile as universal human rank. Percentiles can intensify zero-sum behavior and pressure to optimize visible activity. |
| **Calibrated bands** | Can communicate bounded levels with less false precision and can pair a conclusion with confidence or evidence sufficiency. | “Calibrated” requires a declared outcome, population, horizon, and ongoing validation. Band boundaries may become arbitrary gates, hide meaningful within-band differences, drift across domains, and invite threshold gaming. A band can still be mistaken for a fixed trait. |
| **Categorical judgment** | Uses domain language such as demonstrated, emerging, or insufficient evidence and may align with an explicit review question. | Category meanings and reviewer consistency may be weak; ordinal labels can disguise a score; “insufficient evidence” may be misread as poor ability; and categories can fossilize culturally narrow expectations. |
| **Multidimensional profile** | Preserves distinctions among several relevant capabilities or contribution dimensions instead of collapsing them into one total order. | Dimensions can multiply reading burden, imply independence when traits interact, and recreate a universal score if consumers add them. Selecting dimensions is itself a consequential judgment that may exclude unmeasured forms of contribution. |
| **Evidence-strength indicator** | Makes coverage, independence, recency, and contest state prominent without pretending to rate capability directly. | Strong evidence can support an unfavorable conclusion and weak evidence can concern a capable person; readers may confuse evidence strength with performance. Combining several evidence properties can become another opaque composite. |
| **Concise narrative** | Can state context, limits, and contradictions in natural language and avoid a false numeric ordering. | Narratives are slower to compare, may vary by author or generator, can bury adverse facts, and can reproduce bias through tone. Fluent AI-generated prose may imply authority or certainty absent from the evidence. |

These forms are not necessarily exclusive. A combined presentation could carry complementary meaning, but combination also increases complexity and can let one salient number overpower all qualifications. The decision therefore includes whether a rating should exist for a given question at all. When evidence is too sparse, stale, conflicted, inaccessible, or purpose-mismatched, an explicit refusal to rate may be the most faithful outcome.

## Evaluation criteria

Candidate forms must be compared against the same criteria:

1. **Interpretability:** Can a first-time reader state what the rating does and does not mean?
2. **Context fidelity:** Does the form keep the domain, role, purpose, conditions, and time boundary visible?
3. **Uncertainty honesty:** Can low confidence, missing coverage, conflict, and insufficient evidence be shown without looking like a negative judgment?
4. **Recency behavior:** Does the form reveal its evidence window and respond intelligibly when inputs become stale, corrected, disputed, revoked, or superseded?
5. **Evidence drillability:** Can the reader trace the conclusion through explanation to supporting and challenging proof?
6. **Calibration or consistency:** Relative to a declared question, do similar evidence situations produce meaningfully consistent interpretations, and do stated confidence or outcome expectations match observed results where such validation is appropriate?
7. **Attack resistance:** How does the form behave under fake identity, collusion, volume farming, misrepresented assistance, compromised sources, dispute abuse, repetition, staleness, manipulated cohorts, compelled disclosure, and rating laundering?
8. **Fairness and access:** Who is disadvantaged by missing integrations, conventional credentials, small cohorts, language, disability, geography, career gaps, or nonstandard work?
9. **Contestability:** Can a subject or affected party understand and challenge the inputs, scope, interpretation, and consequential use?
10. **Decision usefulness:** Does the form improve a reader's ability to choose what evidence to inspect without substituting for the reader's decision?
11. **Gaming pressure:** What behavior does the form reward, and how cheaply can participants optimize the display without improving real contribution?
12. **Misuse resistance:** How easily can a scoped orientation be copied into a universal rank, automated cutoff, or unrelated decision?
13. **Stability and sensitivity:** Does the conclusion change for understandable reasons when the evidence, cohort, purpose, or method changes, and does it avoid arbitrary movement from inconsequential changes?

## Evidence needed before selection

A decision should be supported by representative examples across reliance and contribution domains, graph positions, evidence richness, activity contexts, and disclosure constraints; comprehension studies at all three disclosure depths; calibration or consistency analysis appropriate to each candidate; adversarial exercises based on the [attack model](./attack-model.md); disparate-impact and accessibility review; and tests of how recipients use or misuse the result in realistic consequential decisions.

Evaluation must include sparse and contradictory records, legitimate pseudonymous work, ordinary text discussion, AI-assisted work, app-tracked real activity, compromised-source scenarios, and people with unconventional evidence histories. It must also compare the candidate rating against simpler alternatives, including no rating and a concise evidence summary.

Before any study, the evaluation must preregister the proposition, output being presented, target readers, realistic task, candidate forms, no-rating baseline, sample and exclusions, comprehension questions, misuse probes, decision-usefulness measure, subgroup and accessibility analysis, stopping rule, and rejection thresholds. A candidate fails if readers systematically confuse the rating with another output, infer whole-person or cross-purpose meaning, treat insufficient or protected evidence as adverse, cannot recover scope and uncertainty, misuse it more than the no-rating baseline, or creates material subgroup harm without a justified and less harmful alternative. Passing a laboratory comprehension test is not field validation; consequential release still requires bounded piloting, monitoring, contest, and rollback.

No formula, weights, thresholds, architecture, implementation language, comparison cohort, or visualization is chosen here. Selection remains open until evidence shows that a candidate is understandable, useful, contestable, context-preserving, and safer than its alternatives for the stated purpose.
