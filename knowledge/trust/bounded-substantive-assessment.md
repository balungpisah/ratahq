---
type: Model
title: Bounded substantive assessment
description: A bounded substantive assessment is the fourth derived trust output and owns an evidence-based conclusion separately from rating presentation.
tags:
  - trust
  - assessment
  - interpretation
  - rating
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Bounded substantive assessment

A **Bounded substantive assessment** is the fourth derived output in the trust model. It answers a substantive question from authorized evidence; eligible Common standing may supply a discovery prior only for a `limited-reversible` proposition, recipient-relative trust supplies a proposition-specific prior, and evidence sufficiency decides whether an answer is supportable at all. None of those three outputs is itself the favorable, unfavorable, mixed, or categorical answer to a historical or evaluative question.

## Required contract

| Field | Required meaning |
| --- | --- |
| **Question** | The exact proposition to assess, bounded by subject, activity or outcome, conditions, domain, purpose, represented period, and affected parties. |
| **Interpreter** | The accountable interpreting authority, its mandate, conflicts, independence, and limits. Software may assist; it is not the accountable author. |
| **Method** | The declared interpretive rule, criteria, assumptions, and version. It must be public enough to contest and must not smuggle in a whole-person construct. |
| **Evidence** | The authorized, question-relevant objects and canonical dependencies used, including supporting and challenging material. Missing dimensions and method-excluded material within the authorized view are recorded separately and cannot contribute as evidence. |
| **Conclusion** | The bounded answer the interpreter authors. It may be favorable, unfavorable, mixed, categorical, or a refusal, but cannot exceed the evidence or question. |
| **Uncertainty** | Material observation gaps, conflicts, dependence, attribution limits, method assumptions, and alternative explanations. |
| **Lifecycle** | Creation and represented times, refresh conditions, and the effect of correction, supersession, dispute, revocation, expiry, policy change, or source loss. |
| **Contest** | Who may challenge inputs, method, authority, scope, or conclusion; the responsible resolver; interim treatment; and possible remedy. |

The assessment manifest also identifies its input dependency versions, relevant vocabulary and mapping paths, purpose profile, authorization boundary, and explanation route. A copied assessment remains one upstream interpretation, not new corroboration.

## Sufficiency before assessment

Evidence sufficiency gates the question before an interpreter may author a substantive conclusion. A `not answerable` result prohibits a favorable or unfavorable assessment. A narrower sufficiency result permits only the named narrower Question. Sufficient evidence permits assessment but does not determine its Conclusion: strong evidence may support an unfavorable answer, and high standing cannot substitute for question-specific evidence.

Common standing and recipient-relative trust may appear as clearly labeled priors only where the assessment method, purpose profile, and consequence contract authorize them. Common standing cannot enter a `material-controlled` or `high-consequence` assessment, whether serialized, relabeled, semantically reconstructed, or used to choose the assessment method. An appropriate recipient-relative derivation must satisfy both runtime and development independence under [Common independence and design-selection lineage](common-independence-and-design-lineage.md). A runtime-clean method selected, tuned, or validated against relevant Common information remains ineligible. Priors cannot be silently fused with direct evidence, and their absence or unavailability cannot become adverse evidence about the subject.

## Assessment is not Rating

A **Rating** is an optional presentation of one named derived output. It may compress a Bounded substantive assessment, but it cannot create, broaden, reverse, or combine the assessment's Conclusion. The assessment owns the interpretation; the Rating owns only faithful presentation. A rating that says “delivered as agreed,” for example, must point to the assessment that answered that Question rather than treating display vocabulary as an interpreting method.

Presentation may place standing, recipient-relative trust, sufficiency, and assessment nearby, but each retains its name, author, method, uncertainty, lifecycle, and contest route. No compact display may average them into a single trust or worth signal.

This contract chooses no assessment formula, scoring scale, threshold, protocol, implementation language, or visual Rating form.
