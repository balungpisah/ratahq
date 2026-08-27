---
type: Governance
title: Decision rights
description: A decision-rights matrix assigns proposal, authorization, veto, operation, review, notice, appeal, emergency, and refusal for each permission class.
tags:
  - governance
  - authority
  - permissions
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Decision rights

The [constitutional charter](constitutional-governance.md) distinguishes claim authority, data-control rights, public-law basis, interpreting authority, RataHQ policy authority, and recipient reliance authority. None implies another. Every exercise of a permission names the applicable [bounded reliance proposition](../trust/reliance-proposition.md), material class, decision role, authority chain, and conflict outcome.

## Role meanings

- **Proposer** asks that a permission be exercised but cannot authorize it merely by asking.
- **Necessary authorizer** supplies an approval without which the action cannot proceed; several approvals may be jointly necessary.
- **Veto** blocks the action within a declared right even when other actors approve.
- **Operator** performs the authorized act and remains accountable for staying within it.
- **Reviewer** tests authority, evidence, conflicts, proportionality, and the reliance proposition independently of operation.
- **Notice** identifies who must receive intelligible notice, subject to a narrowly reviewed safety delay.
- **Appeal** identifies the body able to review or remedy the decision.
- **Emergency override** is the charter's temporary protective power, never a source of ordinary authority.
- **Terminal refusal** is the state used when required authority or safeguards cannot be reconciled.

## Decision-rights matrix

| Permission class | Proposer | Necessary authorizer | Veto | Operator | Reviewer | Notice | Appeal | Emergency override | Terminal refusal |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **Admission** | Claimant, accountable source, subject, community, or edge application. | The actor with authority to originate the material **and** RataHQ's charter-delegated admission authority applying minimization and legitimacy policy. Subject authorization is additionally necessary for subject-controlled private material. | The subject vetoes admission of their private material; the admission authority vetoes unsupported, excessive, dangerous, or out-of-mandate material. A claimant cannot compel admission or veto a justified rejection. | RataHQ operational steward. | Independent policy/compliance reviewer; restricted material also requires the independent restricted-process reviewer. | Claimant, subject, and affected parties when safe and lawful, including the admitted scope and contest route. | Source appeal for rejection and affected-person appeal for wrongful admission go to the independent appeal body. | May quarantine or suspend admission temporarily; cannot manufacture claimant authority or admit new material. | `admission refused` or `quarantined`; the material creates no ordinary graph or output entitlement. |
| **Retention** | Current controller, claimant, subject, dispute resolver, or competent public authority may request retention, restriction, or erasure. | A current, purpose-specific retention basis **and** RataHQ retention authority; a legal basis is independently reviewed rather than presumed from a demand. | The subject vetoes retention of subject-controlled material absent a charter-recognized overriding duty; expiry and erasure policy veto continued convenience retention. | RataHQ operational steward. | Independent privacy/compliance reviewer, separated from the team seeking continued use. | Subject, claimant, and affected parties receive the retained scope, basis, review date, and contest path unless delayed for a reviewed safety reason. | Independent appeal body, without displacing external legal remedy. | May temporarily restrict access or preserve the minimum needed for a credible safety, dispute, or legal review; cannot silently extend general retention. | `erased`, `restricted`, or `retention refused`, with current derivations made ineligible as the outcome requires. |
| **Derivation** | Named interpreting authority, relying party, or authorized edge application. | RataHQ policy authority for the proposition and graph class **plus** a valid derivation basis for every material input; subject authorization is necessary for subject-controlled private inputs. | Any missing input authority vetoes that input; the subject vetoes private-input use; the policy authority vetoes prohibited questions or paths; an affected-party right can veto disproportionate use. | RataHQ operational steward or separately accountable interpreter acting within the approved purpose profile. | Independent model/policy reviewer for the consequence class and the proposition's named interpreting authority for relevance and sufficiency. | Subject, relying party, and materially affected parties receive the proposition, included authority classes, result limits, and contest route as allowed by safe disclosure. | Independent appeal body for policy or authority; source process may hear factual input disputes only if independent. | May suspend, narrow, or refuse a derivation; cannot add secret favorable or adverse influence or turn an ineligible input into ordinary graph evidence. | `derivation unavailable` or a narrower new proposition; unavailable is not an adverse claim about the subject. |
| **Disclosure** | Subject, source with disclosure authority, relying party, or interpreting authority may request delivery. | The disclosure right-holder for each item or faithful summary **and** RataHQ disclosure authority **and** the relying party's accepted recipient contract. The subject is the right-holder for subject-controlled private material. | Any protected person or source vetoes disclosure within their valid confidentiality or data-control right; RataHQ vetoes incompatible purpose, assurance, or explanation. Independent claim authorship alone supplies no recipient disclosure right. | RataHQ operational steward and accountable delivering edge application. | Independent privacy/compliance reviewer proportionate to consequence and sensitivity. | Subject, recipient, and affected parties receive what was disclosed, to whom, for what proposition, period, duties, and remedy, except for a reviewed safe-notice limit. | Independent appeal body and the recipient-misuse remedy path. | May pause or narrow disclosure to prevent imminent harm; cannot reveal protected content, identity linkage, or the existence of hidden subject-controlled material. | `not disclosed` or `delivery refused`; no omission or distrust inference is authorized. |
| **Explanation** | Subject, relying party, affected party, reviewer, or authorized auditor. | Explanation authority for each disclosed layer **and** RataHQ's duty to provide the minimum intelligible basis required by the proposition's consequence class. | Protected third parties and valid source-confidentiality rights veto identifying detail, but cannot authorize a misleading substitute; the policy authority vetoes an unexplained consequential conclusion. | Named interpreting authority and accountable delivery operator. | Independent reviewer tests fidelity, accessibility, noninterference, and whether redaction changes the permissible claim. | The requester and affected parties receive the permitted reason, limitations, and appeal route. An unobservable protected input creates no `inaccessible proof` signal. | Independent appeal body can require a fuller safe explanation, narrower claim, remedy, or refusal for material already authorized as visible. | May temporarily redact or delay a visible detail for specific safety; cannot preserve a broader conclusion whose minimum explanation is unavailable. | For already visible material, `not explainable at required depth` narrows or refuses the dependent conclusion. An unobservable protected input is excluded with no outward effect unless the Restricted process applies. |

## Material-class precedence

The matrix is applied with these authority boundaries:

- **Subject-controlled private material:** the subject's admission, derivation, and disclosure choices are necessary. No purpose profile or recipient request overrides them.
- **Independently governed assertions:** the claimant controls authorship and correction of its assertion, not RataHQ admission, retention, derivation, disclosure, explanation, or the recipient's decision. Consequential use requires separate authority, notice, and contest.
- **Recipient-private direct experience:** the recipient may use it locally for the approved proposition but cannot make it portable or system-wide without separate claim authority and due process.
- **Public governance material:** the charter-delegated body controls the policy act; public inspection is the default because the act changes others' rights or output eligibility.
- **Restricted safety or legal material:** it remains outside ordinary projections. Only the charter-authorized independent process may consider it, under the [restricted-process protections](../evidence/dispute-due-process.md#restricted-safety-or-legal-process).

## Conflict and precedence rules

1. A necessary authorization that is absent, expired, disputed beyond the permitted risk, or outside mandate causes refusal; another permission cannot fill the gap.
2. A purpose profile selects policy but grants no data or claim authority. Admission never implies retention; retention never implies derivation; derivation never implies disclosure; disclosure never implies explanation beyond the granted scope.
3. The most protective valid restriction governs overlapping rights unless a charter-recognized public-law duty expressly displaces it. That displacement is narrow, noticed where safe, independently reviewed, time-bounded, and appealable.
4. The relying party always owns its substantive decision and may decline reliance. It cannot compel a RataHQ output, alter the proposition after receipt, or recharacterize refusal as evidence against the subject.
5. Emergency power may only suspend, narrow, restrict, or refuse. It cannot create ordinary positive authority, hidden influence, permanent policy, or a favorable exception for an incumbent.
6. If protected-input use departs from ordinary noninterference, it occurs in the separately governed restricted process; the ordinary projection cannot pretend the protected input was ordinary evidence.

## Common-view and residual-influence application

Common-view computation authority and person-level access authority remain separate. The chartered policy authority approves the common proposition class, viewer-admission criteria, finite per-subject and class-wide access budgets, target-selection prohibition, comparison policy, residual-influence measure, and review cadence. The subject authorizes participation in the common computation and is the necessary disclosure authorizer for each subject-presented per-target grant; participation alone grants no viewer access. A named viewer proposes receipt, authenticates, and accepts Advisory duties but cannot authorize their own target, delegate to an unnamed operator, or enlarge the class. The operational steward validates the grant and budget and delivers the unchanged system-common value. The subject may veto future access by revocation; the policy authority or emergency steward may suspend a viewer or class. An independent privacy/impact reviewer examines scale, enumeration attempts, use drift, copying harm, complaints, and whether the surface remains limited/reversible. The appeal body can correct, narrow, suspend, remedy, or refuse but cannot recall human memory.

The chartered risk-policy authority defines the permitted residual-influence measure and the maximum tolerated value for a proposition class with affected-party review. The independent model-risk authority owns evaluation of the matched baseline, attacker envelope, estimate, uncertainty, and upper confidence ceiling. The operator compares only like units and fails closed; it cannot select the measure after observing a favorable result. For material/high recipient derivations, the derivation reviewer also verifies the Common-removal counterfactual and dependency manifest. Failure makes the derivation unavailable rather than authorizing a reconstructed proxy.

## Participation-state transition application

Exit and continuity-aware re-entry apply the same five permissions rather than forming an implied sixth shortcut. For same-context or privately continuity-authenticated re-entry, the subject is proposer and necessary authorizer for the presented identity context and private material; the chartered admission authority authorizes the new participation epoch; the retention authority preserves the prior exit outcome; the derivation authority decides current graph/output eligibility; each source retains authority over its surviving claims; and the disclosure/explanation authorities establish new audiences and reasons. The operational steward activates the epoch only after those decisions. An independent reviewer examines disputed continuity and whitewashing-policy application, and the independent appeal body can affirm, narrow, remand, correct, or refuse. Authentication, account recovery, or a public claim cannot substitute for any of these roles. A new context with no authorized continuity uses ordinary admission decision rights; no X-aware reviewer, manifest, or remedy may be invoked because the responsible authority neither knows nor may use X.

These are conceptual decision rights. They select no workflow engine, protocol, data structure, formula, storage medium, or enforcement technology.
