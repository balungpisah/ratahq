---
type: Model
title: Authority and claims
description: A common claim envelope makes scope, provenance, consent, contestability, and purpose visible while separating authenticated authorization from factual truth.
tags:
  - evidence
  - authority
  - consent
  - contestability
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Authority and claims

An evidence claim is a scoped assertion by a claimant, about a subject, for an audience or purpose, supported by inspectable evidence and governed by a lifecycle. RataHQ records enough context to let people and consumers evaluate that assertion without pretending that provenance settles truth.

## Claim envelope

Every claim kind records the following fields or explicitly marks why a field is unavailable or inapplicable:

| Field | Required meaning |
| --- | --- |
| Actor | The person, system, or institution whose action is described; this may differ from the subject and claimant. |
| Subject | The person, work, outcome, credential, or other thing the claim is about. |
| Protected origin attribution | For an application-membership-attributed claim: the non-public origin `MembershipId`, origin `membership_epoch` and relevant `binding_epoch` or separately named attribution epoch, `ApplicationId` and canonical `TenantId`, plus alias/role where material and the attribution-assurance state. This is historical provenance, not current membership authority. A genuinely membership-independent claim marks this field inapplicable and names its alternative attribution basis. |
| Activity / context | What happened or was assessed, under which conditions, role, relationship, and scope. |
| Witness / source | Who or what directly supplied the observation, statement, issuance, review, or input. |
| Authority | Why the claimant or source is entitled to make this particular claim, and the boundary of that entitlement. |
| Audience / purpose | The intended consumer and decision context, including any use restrictions known when the claim was made. |
| Evidence | The supporting observation, artifact, testimony, issuance, review, or cited input, including known gaps. |
| Time | When the described activity occurred or applied, when it was observed, and when the claim was made when those differ. |
| Consent | What the subject authorized for collection, use, disclosure, and audience; absence or withdrawal must be representable. |
| Contest | How the subject or another affected party can challenge the claim, the responsible resolver if one exists, process state, and terminal outcome. |
| Sensitivity / confidentiality | The sensitivity class, source confidentiality duties, permitted redactions, and safety restrictions that govern handling or proof. |
| Processing basis / jurisdiction | The declared legitimate or legal basis for collection, retention, and disclosure, plus relevant jurisdiction or a reason this field is inapplicable. |
| Affected parties | People or groups named, inferable, or materially affected beyond the subject, with their notice, protection, consent where required, and contest rights. |
| Accountable operator | The person or organization answerable for an observing system, community process, institution, reviewer, or interpreting service. |

The envelope also names the claim's evidence kind from [evidence kinds](./evidence-kinds.md), current lifecycle state, uncertainty, and links to corrections, superseding claims, disputes, or underlying claims. A protected origin-membership coordinate survives only under the claim's own retention/erasure authority, is never disclosed merely because an application knows the current member, and cannot authorize login, grant, presentation, derivation, disclosure, or successor-membership use. A concise passport view may progressively disclose these details, but it must not discard them from the claim's meaning.

## Authority is question-specific

Authority answers “authorized to assert what, for which context?” rather than “is always trustworthy.”

- The subject is authoritative about their present goals and consent, but a self-declaration cannot independently increase an evidence rating for achievement or competence.
- A human witness can speak to what they directly observed and to clearly labeled judgment, not unseen activity or another person's intent.
- An app can speak to events inside its observation boundary and attribution controls, not facts it did not observe. Its accountable operator answers for authority, security, correction, compromise, and misuse; software is not the responsible party.
- An institution can speak to the achievement or status it issued under its mandate, not universal capability.
- A reviewer can speak to a reviewed outcome under disclosed criteria, not the whole person.
- An interpreter can describe a derivation from named inputs, but cannot manufacture source authority or certainty.
- A community can speak through testimony, issuance, or review only under the declared mandate in [community authority](community-authority.md).

Authority can be delegated, limited, or lost. A claim therefore retains the authority basis that applied when it was made and follows explicit revocation and correction semantics rather than being retroactively rewritten.

## Provenance is not truth

Cryptographic or otherwise authenticated provenance can support that a particular principal authorized a particular claim and that the represented content has not changed under the authentication scheme. It does **not** prove that the claim is factually true, complete, current, unbiased, correctly attributed to real-world activity, or appropriate for a new purpose.

Authentication answers an origin-and-integrity question. Factual confidence additionally depends on observation quality, independence, scope, conflicts, corroboration, uncertainty, and lifecycle state. An authenticated self-declaration remains a self-declaration; a signed falsehood remains false; an authentic institution-issued record may still be expired, revoked, disputed, or irrelevant to the decision at hand.

This conceptual model deliberately selects no cryptographic protocol, identity scheme, storage format, or persistence architecture.

## Consent and contest are part of meaning

Consent is scoped, not a permanent blank cheque. Presentation must respect the named audience and purpose, expose use restrictions where relevant, and represent later withdrawal without falsifying the historical record. Evidence obtained or disclosed outside its consent scope must be identifiable as such and must not silently contribute to a rating.

Contestability does not make a claim false; it makes an active disagreement processable. A dispute links the challenged claim, challenger, grounds, submitted counter-evidence, process state, and any resolution. Interim presentation is proportional to credible relevance and must not use a bare filing as a stigmatizing signal. Standing, resolvers, terminal unresolved state, and abuse resistance are defined in [dispute due process](dispute-due-process.md).

State transitions and the semantics required of each evidence kind are specified in [claim lifecycle](./claim-lifecycle.md).
