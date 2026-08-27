---
type: Governance
title: Constitutional governance
description: RataHQ authority terminates in an affected constituency and ratified charter, with bounded delegation, separated powers, capture controls, amendment, emergency limits, and independent appeal.
tags:
  - governance
  - constitution
  - authority
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Constitutional governance

Declarations make power inspectable; they do not make it legitimate. RataHQ's constitutional authority terminates in an explicit **constituency** acting through a ratified **charter**. Every policy mandate, appointment, delegation, anchor decision, recognition decision, restricted-process authority, and appeal body must trace through that charter to the constituency. A body that can point only to its own rules, a funder, platform ownership, technical control, or appointment by a commonly controlled affiliate has no constitutional mandate.

## Constitutional constituency

The constituency consists of three affected classes:

- the **affected-person constituency**: participating and nonparticipating subjects of claims or projections, intended beneficiaries, and materially exposed or harmed people, with safe representative paths where direct participation would create danger;
- the **community constituency**: members of evidence-contributing or applicant communities whose existence and internal mandate are evidenced by pre-existing practice rather than RataHQ recognition; and
- the **relying-party constituency**: people and accountable organizations that accept recipient duties and bear responsibility for decisions informed by RataHQ.

Constitutional standing follows material exposure or a real represented relationship; it is not a reward for favorable standing, anchor connection, payment, incorporation, conventional identity, or incumbent recognition. A person excluded by an incumbent, a minority member, or a dissident retains standing to contest the power that affects them even when their community's substantive authority is unresolved.

For inaugural ratification, a prima facie showing of material exposure or a real represented relationship is enough to enter the relevant constituency class. A disputed entrant participates provisionally rather than being excluded by the actor it may later challenge. A temporary multi-class ratification body, separately nominated and confirmed by each class and free of a founder or funder decisive bloc, reviews eligibility and common control only; it cannot recognize communities, approve anchors or mappings, operate projections, or perpetuate itself, and its mandate expires when charter bodies take office. Participation in ratification grants voice, not substantive evidence, mapping, anchor, or claim authority.

### Representation and quorum

Representatives are selected by the people in their own constituency class under disclosed terms, recall, conflict, accessibility, and minority-participation rules. No actor selects the representatives who are meant to review that actor. A constitutional quorum requires represented participation from every class, and a common-control group cannot satisfy more than one class or supply the decisive bloc. Changes that reduce person control, contest, privacy, or remedy also require affirmative assent from the affected-person constituency.

## Charter and ratification

The charter states reserved rights, prohibited whole-person and hidden-power uses, the [bounded reliance proposition](../trust/reliance-proposition.md), the five permission classes, governing bodies, powers that may be delegated, incompatible roles, quorum, diversity, reasons and notice, review, remedies, funding safeguards, and amendment rules. It binds RataHQ itself, its operators, funders, stewards, interpreters, recipients, and delegated bodies.

Founders or operators may propose an inaugural charter but cannot ratify their own authority. Before consequential governance is treated as legitimate, each constituency class must receive intelligible notice, a meaningful participation route, disclosed alternatives and conflicts, and an independently witnessed account of assent under the charter's inaugural rule. Until that ratification, the text is a proposal and cannot bootstrap anchor, community, mapping, or constitutional legitimacy.

## Delegation and separation of powers

The charter creates a public delegation chain with purpose, scope, appointing constituency or body, term, review, removal, expiry, conflicts, and powers that cannot be redelegated. Silence or operational convenience is not delegation. Delegated power returns to the charter-defined body when it expires or is removed; it does not pass to the operator holding records or computation access.

At minimum, these powers remain separated:

| Power | Constitutional responsibility | Separation rule |
| --- | --- | --- |
| Constitutional assembly | Ratifies amendments and appoints or confirms independent constitutional bodies. | Cannot operate projections, approve individual anchors or communities, or decide first-instance disputes. |
| Policy authority | Approves reliance, evidence, graph-eligibility, anchor, mapping, recipient, and validation policy within the charter. | Cannot operate the policy it approves or hear final appeals from it. |
| Root Release Authority | Approves the minimal versioned semantics that identify control owners, fixed bootstrap purposes/budgets, base-label schema, release/genesis rules, custody/verifier thresholds, and emergency fencing. | Cannot own the active artifact namespace, hold a decisive custody share, attest activation, run genesis, administer the management application, or grant product authority. |
| Operational steward | Applies admitted policy, performs ordinary administration, and issues reasons and notices. | Cannot amend its mandate, appoint its own reviewer, or convert operational access into admission, derivation, or disclosure authority. |
| Independent review and audit body | Reviews evidence of common control, concentration, funding capture, policy impact, compliance, and validation claims. | Cannot operate the reviewed activity or depend for appointment, removal, or case funding on the reviewed actor. |
| Independent appeal body | Hears appeals about RataHQ policy, recognition, anchors, mappings, restricted processes, recipient misuse, and conflicts that the original source cannot fairly resolve. | Cannot share decisive control, personnel, funding leverage, or case participation with the proposer, operator, first reviewer, or original resolver. |

Appointment and removal use different hands: no body may appoint and remove a controlling share of its own reviewer or appeal body. Removal is for charter-stated cause, uses notice and reasons, permits contest, and cannot be timed to decide a pending case. Temporary vacancies cannot transfer the absent body's power to the operator it oversees.

The Root Release Authority is appointed and removable under the same multi-class, common-control, term, reason, review, and appeal constraints as other constitutional bodies. Its quorum rule is fixed by the ratified charter or the active predecessor root, includes represented assent from every constituency class, counts common-controlled actors once, and cannot be lowered by the proposal it approves or by operational unavailability. A root release decision states the deployment class, predecessor/epoch rule, semantic diff, affected control and rights surfaces, compatibility, activation/expiry, custodian and Activation Verifier sets and thresholds, custody-recovery quorum, emergency-fence rule, migration, and refusal conditions. Its approval is necessary but not self-executing: the Authority, policy, and grants module owns the singular deployment-scoped transition record, independently appointed custodians present the approved carrier, and Activation Verifiers attest the exact environment and transition. None may supply the decisive share of another role.

The inaugural epoch-one release may authorize only the bounded [first-install genesis ceremony](../architecture/control-metadata-bootstrap-and-recovery.md#first-install-genesis-ceremony). It creates control state needed to enforce the charter, not constitutional legitimacy, evidence, standing, or a general operator privilege. The ceremony's one-use capability expires irreversibly at handoff. A root amendment or emergency act cannot reopen genesis, lower quorum because verifiers are unavailable, reactivate an older epoch, expose product evidence, or become a persistent superuser. Loss of enough custody/verification authority can make the platform unavailable; only the pre-ratified custody-recovery rule or a properly approved higher-epoch release can recover it.

## Common control and funding capture

**Common control** exists when apparently separate actors answer to the same influence principal through ownership, appointment or removal power, funding dependency, family or close organizational control, coordinated direction, shared beneficial interest, or another relationship capable of aligning the decision. A declaration is evidence to examine, not proof of independence. Common-controlled actors count as one source for quorum, diversity, review independence, anchor plurality, and corroboration.

For constitutional quorum, appointment, anchor plurality, and governance review, sensitive affiliation evidence may be examined only under the applicable protected-process and appeal rights. If governance independence cannot be established without violating the reliance proposition's privacy boundary, the actors cannot jointly satisfy that governance requirement. This conclusion does not disclose the linkage, enter a subject's trust path, or vary an ordinary recipient-facing result. Output-level identity and influence questions follow the separate [identity and influence plurality policy](../trust/identity-and-influence-plurality.md). Uncertainty never licenses recipient-visible pseudonym linkage or a hidden accusation.

Funding, payment, or donated operations confer no vote, veto, appointment, anchor, mapping, interpretation, recognition, or priority right. Material funding and dependencies are disclosed to the review body and affected constituency; conflicted actors recuse; the appeal and audit functions have protected resources that no party to a case can condition on its outcome. Capture findings require evidence, reasons, contest, proportionate suspension, and independent appeal.

## Amendment, emergency action, and rollback

An amendment must identify the charter provision, affected reliance and permission classes, beneficiaries and harmed parties, evidence and impact, conflicts, transition, rollback, and rights that would narrow. It receives public notice and deliberation, review by the independent body, and heightened assent from every constituency class. An ordinary policy decision, bundled method release, funding agreement, or emergency order cannot amend the charter by implication.

Emergency authority is limited to temporary suspension, narrowing, protective non-disclosure, or refusal necessary to contain a specific credible harm. It cannot create favorable standing, expand routine derivation or disclosure, permanently appoint or remove a constitutional body, suppress contest, or amend the charter. Every emergency act names its evidence, reliance propositions and permission classes affected, least-expansive action, safe notice, expiry, review date, appeal, and rollback or re-derivation duty. It expires without charter-authorized renewal and receives independent retrospective review.

## Independent appeal and terminal authority

The independent appeal body supplies the final internal review for constitutional and cross-body disputes. Its authority comes from the charter and remains accountable to the constituency through reasoned decisions, term limits, removal for cause, and amendment—not to the actor whose decision it reviews. It may affirm, narrow, suspend, remand, require remedy, or declare that no RataHQ body has legitimate authority. External legal and community remedies are not displaced.

When neither the charter nor a legitimate external public-law duty grants a power, the terminal result is refusal. An external duty can compel only its own narrow act and remains reviewable through its public-law constituency and appeal path; it does not become RataHQ constitutional legitimacy or confer a broader RataHQ power. Another declaration, policy version, operator decision, or affiliated appeal body cannot cure the missing authority.

This constitutional model defines responsibility and legitimacy. It selects no implementation language, voting technology, protocol, formula, storage system, identity system, or organizational vendor.
