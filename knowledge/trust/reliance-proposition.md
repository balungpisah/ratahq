---
type: Model
title: Bounded reliance proposition
description: One canonical proposition states exactly who proposes to entrust what to whom, for whose benefit, under which conditions, and for which decision.
tags:
  - trust
  - reliance
  - contracts
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Bounded reliance proposition

A **bounded reliance proposition** is the canonical policy object for one proposed use of RataHQ. It describes a relationship and a decision, not a trait of a person. A purpose label, domain, question, role, or output request is not a substitute for the complete proposition.

Every purpose profile, graph view, trust projection, rating, edge application request, and validation claim refers to the same proposition without silently broadening or rewriting it. If a material field changes, the requester has proposed a different proposition and must repeat admissibility, authority, and recipient review.

## Canonical fields

| Field | Required meaning |
| --- | --- |
| **Relying party** | The accountable person or organization that will rely, including the human decision-maker when an application is only a delivery surface. |
| **Subject / entrusted party** | The identity context, person, team, or institution asked to perform the entrusted act or exercise the entrusted discretion. |
| **Entrusted act or discretion** | The concrete action, access, custody, judgment, responsibility, or relationship the relying party proposes to entrust. |
| **Expected behavior or outcome** | The observable behavior or bounded outcome whose support is being considered; never a whole-person character label. |
| **Protected resource or interest** | The property, access, safety, confidentiality, relationship, right, opportunity, or other interest exposed by reliance. |
| **Beneficiary** | Each person or collective intended to benefit; this may differ from both relying party and subject. |
| **Harmed party** | Each person or collective foreseeably and materially exposed if the reliance is wrong, withheld, or misused, including protected third parties. |
| **Relationship and conditions** | The role, supervision, support, safeguards, collaborators, environment, jurisdiction, and other conditions under which reliance is proposed. |
| **Domain concepts** | The exact governed concepts and versions that bound relevant meaning and any allowed semantic transfer. |
| **Time horizon** | When the entrustment begins and ends, the evidence period that may bear on it, and when reconsideration is required. |
| **Reversibility** | What can be stopped, restored, corrected, compensated, or not undone after a mistaken decision. |
| **Maximum tolerated residual influence** | A proposition-specific upper tolerance stated in the same named harm or influence unit as the applicable unresolved-control evaluation. It declares attacker capability and budget, matched baseline, affected output effect, graph-family and population scope, time horizon, and confidence ceiling. A bare finite number or generic “Sybil resistance” is invalid. `Not applicable` is allowed only when the requested derivation uses no identity-dependent graph influence; the manifest names that reason. |
| **Consequence class** | The governed risk class—`limited-reversible`, `material-controlled`, or `high-consequence`—derived from exposure, reversibility, scale, power imbalance, essential opportunity, and rights or safety effects. It selects a minimum assurance package; it is not an assurance result or a score of the subject. |
| **Decision informed** | The exact decision for which the projection is advisory, the alternatives available, and decisions the projection may not inform. |

The proposition also identifies its proposer, version, interpreting authority, applicable [decision rights](../governance/decision-rights.md), and the constituency-recognized policy authority under the [constitutional charter](../governance/constitutional-governance.md). Those fields show who may use the proposition; they do not make an inadmissible proposition legitimate.

## Field-to-policy effects

The proposition governs all later work through the following **field-to-policy** effects:

| Proposition field | Evidence effect | Graph-eligibility effect | Output effect | Recipient-duty and validation effect |
| --- | --- | --- | --- | --- |
| Relying party and Decision informed | Evidence must be authorized for this recipient relationship and cannot be repurposed for another decision. | Recipient roots and access rights are scoped to this relying party. Common standing uses no recipient roots: its computation follows one common-view class, while each access still binds a named authenticated relying party without changing the value. | The named relying party, common-view class where applicable, and exact advisory decision remain visible. | Duties bind the accountable relying party, common-view operator, and any downstream delegate; validation tests the complete decision surface, scale, and exclusion effect rather than its label. |
| Subject / entrusted party and identity context | Evidence must concern the stated subject in the stated identity context. | Hidden identity linkage is ineligible unless separately authorized for this proposition; unproved independence cannot be treated as independent support. | No other identity or whole-person conclusion is implied. | Contest, notice, and remedy reach the affected identity context without compelling unrelated linkage. |
| Entrusted act and Expected behavior or outcome | Relevance and sufficiency are tested against the act and observable behavior, not a broad domain label. | Only edge types and semantic paths capable of supporting that behavior may participate. | The conclusion cannot exceed the named behavior or substitute a character judgment. | Direct-experience validation must observe the same behavior under materially comparable conditions. |
| Protected resource, Beneficiary, and Harmed party | Materiality includes evidence about foreseeable benefit, exposure, conflicts, and third-party rights when lawfully usable. | Eligibility excludes paths whose use would create disproportionate exposure or bypass an affected party's rights. | The output states protected interests and affected-party limits without exposing protected content. | Notice, alternatives, redress, and remedy are owed to the parties named by the proposition, not only the subject. |
| Relationship, conditions, and Domain concepts | Evidence from materially different conditions requires an explicit relevance justification. | Vocabulary relations, mappings, authority, and path purpose must remain compatible with these fields. | Conditions and semantic distance travel with every conclusion. | The recipient must preserve the conditions; validation cannot claim success after changing them without declaring a new proposition. |
| Time horizon | Freshness, observation period, and lifecycle state are assessed for the declared interval. | Edges outside the eligible period or review state do not participate. | The result states represented time and reconsideration conditions. | Retention, refresh, direct-experience update, and stale-use duties use this horizon. |
| Maximum tolerated residual influence | Evaluation evidence must name the matched unattacked or declared-control baseline, attacker capability/budget, effect measure, graph-family population, time horizon, and confidence ceiling in like units. | A rule is eligible only inside its evaluated threat envelope; unknown effects, incomparable units, stale evidence, or a confidence ceiling above tolerance make the whole proposition class unavailable before any hidden-link query. | The output names the measured effect and upper confidence ceiling, which attacker budgets are covered, which effects remain unbounded, and the maximum claim. | Monitoring compares the same measure and horizon; a breach, scope change, or unevaluated attacker suspends the class rather than being averaged into another metric. |
| Reversibility and Consequence class | Higher or less reversible exposure requires stronger relevance, authority, independence, accessibility, and sufficiency. | Weakly governed, disputed, privacy-incompatible, or sensitive paths become ineligible as consequence rises. | Permissible compression narrows as explanation and uncertainty become more material; refusal remains an allowed output. | Recipient assurance, human review, alternatives, appeal, audit, and remedy strengthen with consequence; validation measures false reliance, false refusal, affected-party harm, and correction. |

## Consequence classification and assurance disposition

Consequence class and assurance disposition are different. The class describes the inherent bounded risk of the proposed reliance before controls. The disposition states whether the recipient's demonstrated controls satisfy the class. A charter-delegated risk-policy authority versions the classification and mapping table. The proposer supplies the facts; the RataHQ policy authority applies the table; `material-controlled` and `high-consequence` classifications receive independent review; the subject and materially affected parties receive reasons and may appeal. A recipient cannot classify its own request more leniently.

The classes are exhaustive for an otherwise admissible proposition:

| Consequence class | Trigger | Minimum recipient assurance package | If the package is absent |
| --- | --- | --- | --- |
| **`limited-reversible`** | Reliance effects are limited and readily reversible; any information that cannot be recalled after lawful viewing is low-sensitivity and its residual disclosure harm is demonstrably non-material; the use does not control an essential opportunity or protected right and has no material safety effect or severe power imbalance. | **Advisory** | `assurance-insufficient — projection refused` |
| **`material-controlled`** | Material opportunity, resources, privacy, reputation, or relationship is exposed, but the decision remains bounded and meaningfully reversible under accountable controls. | **Controlled** | `assurance-insufficient — projection refused` |
| **`high-consequence`** | A materially difficult-to-reverse effect, rights or safety exposure, essential opportunity, protected-third-party risk, large scale, or severe power imbalance is present. | **Consequential** | `assurance-insufficient — projection refused` |

The strictest triggered factor controls; favorable factors never average down a high-consequence trigger. Splitting one decision into smaller requests does not lower the combined class. Stronger assurance may be required by a domain policy and a recipient may voluntarily supply it, but controls do not lower the inherent class. They only determine whether the proposition receives an eligible assurance disposition.

A forbidden whole-person construct, unlawful purpose, disproportionate secret-power design, absent legitimate authority, or reliance for which no permissible safeguard and remedy can make the act proportionate is **categorically prohibited**. That is an admissibility/refusal disposition, not a fourth consequence class and not an assurance package. No amount of favorable standing or recipient control cures it.

No amount of favorable standing makes a proposition answerable when relevant evidence, lawful graph eligibility, explanation, minimum recipient assurance, or remedy is inadequate. The honest result is a narrower new proposition, `assurance-insufficient`, or `categorically prohibited` as applicable. Refusal says only that RataHQ cannot support this proposition under its declared contract; it does not assert that the subject is untrustworthy.

Common standing has no exception from consequence classification, anti-splitting, recipient assurance, or the residual-influence tolerance. Its computation uses a charter-approved **common-view proposition class** that declares the participating identity surface, subject-presentation grant, viewer-admission rule, maximum unique viewers and access rate per subject and time window, target-selection rule, comparison mechanics, system operator, foreseeable copying and downstream allocation effects, and the only permitted decision: whether a named accountable viewer already introduced to the subject may inspect permitted evidence or begin a separately governed inquiry. The class is `limited-reversible` only when the complete surface remains limited and meaningfully reversible at both individual and system scale, including the irreversible fact that a viewer may remember or copy a disclosed value. Essential-opportunity allocation, systematic shortlisting, automatic suppression, directory enumeration, reverse search, bulk access, large-scale attention control, severe power imbalance, or another strict trigger makes Common standing ineligible rather than relabeling the discovery stage as low consequence.

Each access is a distinct proposition instance initiated by the subject or an explicitly authorized presenter for one subject–viewer pair. It names and authenticates the relying party, carries an expiring nontransferable presentation grant, inherits the common-view class without alteration, counts against its declared scale limit, and revalidates Advisory acceptance and the complaint/remedy path. The viewer cannot select a target by identifier search, enumerate participating identities, reverse-search a value, reuse a grant for another person, or delegate access to unnamed operators. Requester identity remains accountability-only: it never becomes a computation root and cannot change the system-common value, manifest, comparison population, availability, or reason trace. Anonymous or authenticated bulk publication is not Common standing. Expiry or revocation stops future access and refresh but cannot erase human memory or an illicit copy; that accepted irreversibility is included in classification, monitoring, notice, suspension, and remedy.

A named party wishing to entrust an act, allocate a material opportunity, shortlist people, or make a `material-controlled` or `high-consequence` decision must instantiate a new recipient-specific proposition before selection. That derivation must be **Common-independent**: removing every Common result and Common-class derived artifact must leave its input eligibility, cohort, anchor or seed distribution, path selection, method configuration, thresholds, and output unchanged. Independently public source objects, vocabulary rules, and general governance policies may remain eligible under the new proposition, but the Common proposition class, comparison cohort or order, anchor weights, tuned parameters, cached paths, result, band, rank, or a materially equivalent combination chosen to recreate them may not be a dependency. Coincidental equality of two outputs is not itself a violation; material derivation dependence or deliberate reconstruction is. A dependency manifest and counterfactual audit establish the distinction. Common standing therefore cannot be an input, proxy, semantic reconstruction, or preliminary filter for the material decision. Splitting a consequential workflow into “discovery” and “decision” stages does not change its class.

## Non-employment example

A mutual-aid collective proposes to let a named member hold one key to a medication store for thirty days, follow the logged access procedure, and make no unsupervised allocation decisions. The relying party is the collective; medicine recipients are beneficiaries and harmed parties; the protected resources are medicine, access records, and recipient confidentiality; the conditions include dual approval for allocation; the decision informed is whether to issue the limited key, not whether the member is generally trustworthy. Evidence about inventory procedure may be relevant. Popularity, unrelated occupational standing, and evidence about unsupervised clinical judgment are not.

This model defines a semantic and governance contract. It selects no implementation language, formula, protocol, identity mechanism, storage system, or presentation form.
