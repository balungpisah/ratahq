---
type: Presentation Model
title: Progressive disclosure for ratings
description: A rating opens through first-glance orientation, an explanation of its basis and limits, and inspectable proof linked to source claims.
tags:
  - rating
  - disclosure
  - evidence
  - explainability
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Progressive disclosure for ratings

Progressive disclosure lets a reader begin with a concise orientation without confusing compression for completeness. Each depth answers a different question, and every consequential rating must support all three: **first glance**, **explanation**, and **proof**.

The depths are not separate stories. The question, scope, output type, interpreting authority, graph and method version, uncertainty, recency, disputes, and five named coverage dimensions must remain consistent as the reader drills from one depth to the next.

## Depth 1: First glance — what is the bounded conclusion?

The first-glance view helps a time-limited reader decide where closer inspection is warranted. It shows:

- the rated question or contribution domain;
- the named interpreting authority and exact output being compressed;
- the context or purpose for which the rating is presented;
- the concise conclusion in the currently supported rating form;
- confidence, sufficiency, and material uncertainty alongside but semantically distinct from the conclusion using the [rating vocabulary](rating-vocabulary.md);
- the evidence period and a visible stale, disputed, profile-limited, or not-rateable state when applicable; and
- a clear path to ask why.

This depth must not present a single number as a complete account of the person. It must not use missing evidence as an adverse result, hide weakness in any named coverage dimension behind visual certainty, or imply that a rating for one domain transfers to another.

## Depth 2: Explanation — why is that conclusion supported?

The explanation gives the shortest faithful account of how the evidence bears on the rated question. It shows:

- the interpretation being made and the limits of that interpretation;
- the main supporting and challenging evidence, grouped without hiding their kinds;
- source independence and concentration, including when many records trace to one controlling source;
- graph coverage, observation coverage, source integration status, disclosure scope, and profile satisfaction, kept separate rather than collapsed into generic “coverage”;
- uncertainty drivers, conflicts, active disputes, and confidence-limiting assumptions;
- why the evidence is considered recent enough for this purpose, or why it is marked stale; and
- what event, correction, new evidence, or purpose change would require reconsideration.

An explanation must distinguish observed activity, testimony, issuance, review, and derived interpretation. It may summarize repeated evidence, but it may not turn repetition into corroboration or hide disagreement in an average.

Source count and source independence are separate. Several claims can broaden observation coverage while still tracing to one actor, app, institution, dataset, or upstream assertion; the explanation must make that dependency intelligible and keep source-integration status separate.

## Depth 3: Proof — what can the reader inspect?

The proof depth provides evidence drill-down to the claims that support, challenge, or limit the rating. For each material input, the reader can inspect:

- the original claim or an integrity-preserving reference to it;
- its evidence kind and lifecycle state;
- actor, subject, activity or context, witness or source, and authority;
- intended audience or purpose, consent scope, and use restrictions;
- supporting evidence, observation boundary, time, and known gaps;
- source relationships needed to judge independence or repetition;
- corrections, superseding claims, disputes, revocations, expiry, and responses; and
- the explicit link between that input and the derived interpretation, including material anchors, semantic mappings, and path classes where propagation is used.

The shared fields are defined by the [claim envelope](../evidence/authority-and-claims.md#claim-envelope), while changes follow the [claim lifecycle](../evidence/claim-lifecycle.md). Proof means inspectable support and lineage; it does not mean that provenance proves truth or that every reader may access every underlying artifact.

## Disclosure and access

Progressive disclosure does not override person control, source confidentiality, consent, safety, or purpose restrictions. It follows the [visibility and derivation authority](../trust/visibility-and-derivation-authority.md) contract. If an input is not authorized to affect this recipient's projection, its existence, count, sign, conflict, confidence effect, availability effect, and proof state are all noninterference-protected: the outward result must equal the result computed without that input. A restricted-process input may affect an output only under an independently authorized purpose, firewall, safe-notice, audit, expiry, and remedy contract. “Proof unavailable” cannot be used as a side channel for an otherwise invisible input.

Selective disclosure is legitimate when it follows the subject's purpose-bound authorization and a named [selection regime](../trust/disclosure-selection.md). A subject-curated or illustrative projection may say only that the supplied material supports the bounded statement. Completeness within a declared frame and bounded representativeness require their stronger regimes. No projection may claim completeness about the ledger, passport, or person, or signal that hidden claims or adverse evidence exist.

A recipient must preserve these semantic depths or provide an equivalent faithful presentation under [recipient duties](../passport/recipient-duties.md). Extracting the conclusion while dropping scope, output definition, sufficiency, method version, or the route to permitted explanation is misuse, even though RataHQ does not own the recipient's substantive decision.

## Consistency across depths

A rating fails progressive disclosure if:

- the first glance is more certain or broader than the explanation;
- the explanation cites evidence that cannot be traced at the proof depth without disclosing the limitation;
- the proof contains a material dispute, contradiction, stale input, or common-source dependency omitted above;
- deeper inspection changes the rated question rather than explaining the same question; or
- access restrictions turn “not shown” into an implied “does not exist.”

The required content can be expressed in more than one interface or medium. This concept defines the semantic depths, not a screen layout, storage architecture, or implementation technique.
