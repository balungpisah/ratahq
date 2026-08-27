---
type: Contract
title: Contextual explanation contract
description: Explanations are faithful, purpose- and recipient-specific artifacts that expose warranted reasons and uncertainty without leaking protected inputs or overstating causality.
tags:
  - architecture
  - explanation
  - accountability
  - privacy
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Contextual explanation contract

An explanation is a governed presentation of the basis, scope, uncertainty, lifecycle, and contest path of one exact decision or output under [authorization and policy enforcement](authorization-and-policy-enforcement.md). It is not the decision, projection package, verifier presentation, receipt, Notice, source claim, or audit record. An intelligible explanation can support understanding and accountability; it does not establish that a claim is true, a credential is valid, an authorization is legitimate, a model is fair, or a conclusion is correct.

## Usage context

Every explanation request fixes its **Usage context** before explanation generation: authenticated requester and role; affected subject; named recipient or reviewer; application/tenant; exact decision, projection, presentation, lifecycle event, or refusal; declared purpose and complete reliance proposition; consequence class; intended action; language, accessibility and domain-literacy needs; requested depth; explanation authority; and policy, grant, source, selection-specification, snapshot-record, derivation-specification, run-record, method, and lifecycle versions where a derivation is involved.

Changing recipient, purpose, proposition, decision, consequence, action, or depth creates a new authorization and explanation. A recipient's permission to receive a projection does not imply permission to inspect every source, path, identity link, policy defense, or audit event. A subject's due-process explanation and an operator's diagnostic explanation may describe the same event differently because their authorized details and tasks differ, while remaining faithful to the same record.

## Explanation seam and typed artifact

The explanation module exposes one logical seam: given the Usage context and immutable references to the exact decision record, projection package, disclosed source versions, complete four-phase derivation lineage where applicable, policy trace, uncertainty record, lifecycle state, and allowed explanation depth, return a versioned explanation artifact or `deny`, `challenge`, or `unavailable`.

The artifact records explanation identity/version, target artifact and version, requester/recipient, purpose and proposition, consequence class, generated time and freshness, authorized facts and source references, reason structure, uncertainty, lifecycle, a predeclared safe-redaction policy that does not vary with hidden-input existence, contest/correction/appeal route, restrictions, policy version, explanation method/template version, and comprehension profile. It is stored and retained as a rebuildable derived view when authoritative dependencies survive, not as an alternate source of claims or immortal archive of erased payload.

## Recipient- and purpose-specific adequacy

An explanation is adequate only when it enables its intended audience to perform the task the Usage context assigns without misleading compression. At minimum it states:

- what bounded question was asked, who is relying, for what decision, under which conditions and consequence class;
- which of Common standing, recipient-relative trust, evidence sufficiency, or bounded substantive assessment is being shown, keeping all present outputs distinct;
- the disclosure-selection regime, authorized input classes, material source and four-phase derivation versions, freshness, lifecycle, and permitted conclusion;
- the decisive authorized reasons, policy obligations, uncertainty, known visible limitations, and what the result does not mean;
- whether the result is complete, limited, stale, invalidated, not answerable, denied, challenged, or unavailable under the named contract; and
- how the affected person or recipient can inspect permitted support, correct facts, contest reasoning, appeal a consequential use, request refresh, or seek remedy.

For `limited-reversible` advisory use, concise layered explanation may be adequate if the limits and deeper route are visible. `material-controlled` and `high-consequence` uses require progressively deeper source, policy, method, uncertainty, human-review, appeal, and remedy detail, plus an independent reviewer where their assurance package requires it. Complexity in the underlying implementation is not a reason to lower the minimum.

## Faithfulness and provenance fidelity

**Faithfulness** means every stated reason is mechanically or independently traceable to the exact precommitted selection rules, realized included/excluded/gap dependency lineage, precommitted execution method, observed inputs, transformations, and versions that actually determined the target result. A fluent summary, post-hoc feature importance, generic policy text, example path, or plausible narrative is not faithful unless the contract shows how it corresponds to the decision process. Illustrative evidence is labeled and cannot impersonate a decisive reason or add representativeness.

Three tests remain distinct. **Trace fidelity** asks whether the artifact reflects the factors and rules actually used. **Semantic fidelity** asks whether it preserves the meaning, scope, authority, lifecycle, and uncertainty of those factors. **Contextual adequacy** asks whether the authorized recipient can use it for the assigned understanding, contest, or review task. Passing one does not imply the others; an exact machine trace may be unintelligible, and a clear narrative may be false to the run.

**Provenance fidelity** preserves the distinction between claimant assertion, evidence kind, authenticated origin, lifecycle fact, derived interpretation, and explanation. The explanation names source and interpreter authority and their scope; it does not collapse `verified source` into `verified fact`, a valid credential into current suitability, an authorized computation into justified reliance, or a projection into a complete person record. Redaction may hide protected detail, but it cannot silently change who asserted what or upgrade certainty.

Where the implementation is nondeterministic, the explanation identifies the exact selection specification, snapshot record, derivation specification and run record, stable decision-relevant factors, bounded variance, and reproducibility limit. A regenerated explanation must remain semantically consistent with the recorded target result or identify why faithful regeneration is unavailable.

## Uncertainty

**Uncertainty** is separated into source uncertainty, attribution and authority limits, missing authorized coverage, selection limits, semantic or mapping distance, model or method uncertainty, nondeterministic variance, freshness, lifecycle conflict, and operational incompleteness where applicable. Confidence is not a substitute for those categories, and high standing cannot manufacture evidence sufficiency or a substantive conclusion.

Unknown, not disclosed, profile-limited, selection-basis unknown, not answerable, stale, invalidated, and unavailable have distinct meanings. None signals that hidden adverse evidence exists. The explanation states how uncertainty constrains the exact conclusion and which visible, authorized change could resolve it, without promising that more disclosure will improve the outcome.

## Counterfactual limits

A **Counterfactual** states a bounded sensitivity claim only when supported by the actual decision method: under named fixed inputs and assumptions, changing the identified authorized factor in the stated way would or could change the output. It identifies whether the claim is deterministic, probabilistic, local, monotonic, or only an example. It does not claim real-world causality, guarantee a future decision, prescribe manipulation, or imply that the person can control the factor.

Counterfactuals cannot query or reveal protected inputs, hidden links, another recipient's roots, sealed evidence, undisclosed thresholds that would enable gaming or harm, or facts outside explanation authority. They cannot say “absence of hidden material would change the result,” because unauthorized material must have no outward effect. Where no faithful and safe actionable counterfactual exists, the explanation says so and provides the available contest or review route; it does not invent one.

## Protected detail and noninterference

**Protected detail** includes hidden identity linkage, undisclosed claims and evidence, third-party identity or testimony, recipient-private roots and direct experience, confidential source methods, safety information, security controls, tenant existence, and restricted audit content. The explanation reveals only the authorized depth needed for the Usage context and uses protected references, accountable source classes, bounded summaries, or independent review where those remain faithful.

Two runs that differ only in a fact not authorized for the observer produce indistinguishable explanation content, category, depth, omission language, availability, error, timing class, and next-step path. “Details withheld,” an altered confidence, a missing section, or a refusal chosen after consulting hidden material can itself leak existence. Unauthorized material is excluded before the target computation under [information-flow enforcement](information-flow-and-disclosure-enforcement.md), so explanation does not need to rationalize a hidden effect.

If an already observable input is permitted for computation but its necessary explanation cannot safely reach a consequential recipient, the system excludes that input and recomputes when the public method allows it, or refuses the dependent conclusion. It does not use secret evidence and replace the reason with a euphemism. The separately constituted Restricted process follows its own notice, representation, review, audit, expiry, and remedy contract and never disguises its procedural output as a trust explanation.

If an existing target is discovered to have depended on an unauthorized or unexplainable protected input, explanation generation does not sanitize the defect. The target is invalidated, future use stops, affected deliveries enter the lifecycle-notice and incident path, and the accountable process determines safe notice, contest, correction, and remedy.

## Comprehension evaluation

**Comprehension** is evaluated for the intended population and task, not inferred from delivery, a consent click, reading time, or self-reported clarity alone. Before production and after material change, representative evaluation tests whether people can identify the bounded question, output type, decisive reasons, uncertainty, freshness, selection limits, prohibited inferences, available action, and contest/remedy path. It includes relevant languages, literacy levels, disabilities, devices, stress conditions, and power asymmetries.

The explanation owner predeclares task-based success thresholds and harmful-misunderstanding thresholds by consequence class, records sample limits and subgroup results, and tests layered views without hiding critical limitations behind optional interaction. Failure blocks or narrows the affected use; it is not cured by adding more text. Comprehension evidence does not transfer the interpreter's or recipient's accountability to the subject.

## Refusal

**Refusal** is required when the exact target record is missing, dependencies cannot be tied to it, required freshness or policy cannot be established, requester authority is absent, a faithful explanation would expose Protected detail, the implementation cannot support the requested causal or Counterfactual claim, minimum consequence-appropriate explanation is unavailable, or comprehension evidence shows material misunderstanding without a safe narrower form.

`deny` states that a known rule prohibits the explanation. `challenge` requests stronger or fresher authentication or confirmation. `unavailable` states that a required fact, lineage, method, language/accessibility form, reviewer, or control cannot be established. Safe reason categories do not reveal hidden existence or security defenses. Where authorized, the result offers a narrower explanation, independent review, correction, contest, appeal, refresh, or remedy path; otherwise it gives no misleading workaround.

## Relationship to presentations, receipts, and notices

A [Projection package or Verifier presentation](projection-and-selective-disclosure.md) may reference an explanation envelope, but proof verification reports only the bounded cryptographic, origin, binding, status, and freshness results it actually checked. It does not narrate unverified truth. A Receipt records delivery or acknowledgement; a Notice records a lifecycle communication and required action. Each may have its own concise explanation, but none inherits access to the underlying projection or claim merely by reference.

Explanations are reauthorized at access and regenerated or invalidated when policy, grant, source, lifecycle, selection procedure/snapshot, method, mapping, any phase watermark, or target version changes. Past explanations delivered to uncontrolled human perception cannot be recalled; current access, correction and invalidation Notice, recipient duties, audit, and remedy address that limit honestly.

## Audit and accountability

The audit record links the explanation request, target version, requester and role, purpose, policy and grant versions, explanation method, authorized depth, protected-reference set, result category, delivery, and contest or remedy actions. It omits reusable secrets and unnecessary protected content. Audit inspection is separately authorized and cannot turn explanation telemetry into people search, behavioral ranking, or a second evidence source.

Subjects and affected parties receive an intelligible account of consequential use to the depth their rights and others' protections allow. Operators receive diagnostics only for a named support or incident purpose. Independent reviewers receive sufficient reproducible evidence for their mandate. These views share one faithful target record while preserving distinct access and explanation authority.

## Required production evidence

- Traceability fixtures tying every explanation statement and omission rule to the exact target input, selection authorization, realized eligibility record, derivation authorization, run/result record, policy, lifecycle state, and authorized depth.
- Golden and adversarial tests for the four trust outputs, policy decisions, projection verification, freshness, lifecycle notices, partial/unavailable states, misleading causal language, invented Counterfactuals, and provenance laundering.
- Differential noninterference tests proving hidden claims, identity links, recipient-private roots, third-party material, and Restricted-process records cannot change explanation content, error, timing, depth, or next steps for an unauthorized observer.
- Task-based Comprehension results by consequence class and relevant population, with accessibility and localization evidence, harmful-misunderstanding analysis, release thresholds, and verified remediation.

## Release-blocking failures

Release is blocked by an explanation not tied to the exact result; a narrative that substitutes for actual reasons; provenance or credential validity presented as truth; four trust outputs collapsed; uncertainty hidden or compressed into confidence; unsupported causal or Counterfactual claims; Protected detail leakage through content, omission, error, timing, or refusal; secret consequential evidence with a euphemistic explanation; missing contest or remedy route; comprehension below the declared threshold; or a recipient receiving broader explanation authority than its purpose requires.

## Technology-selection boundary

This contract selects explanation semantics, adequacy, authority, privacy, lifecycle, failure, and evidence obligations. It does not select natural-language generation, templates, rule engines, model classes, feature-attribution methods, causal models, user-interface form, accessibility technology, storage, or process topology. The logical module seam does not imply a separate deployable. An automated generator is a replaceable implementation inside the module, never the interpreting authority or proof that the explanation is faithful.
