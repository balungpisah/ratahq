---
type: Policy
title: Recipient assurance and remedy
description: Consequence classes determine which technical, contractual, audit, and legal controls a recipient and every downstream processor must satisfy.
tags:
  - trust
  - recipients
  - assurance
status: draft
normative_stability: mixed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Recipient assurance and remedy

Recipient duties are promises until RataHQ can establish who accepted them, what evidence of compliance exists, what downstream parties inherit them, and what happens after breach. This concept defines control classes, assurance packages, and refusal dispositions without pretending that copying can be technically prevented.

## Control classes

Every recipient contract declares four distinct control classes:

| Control class | What can establish it | What it cannot establish alone |
| --- | --- | --- |
| **Technical** | Authenticated delivery, access restrictions, expiry, mandatory refresh, transformation controls, and machine-verifiable receipts. | Intent, lawful use after viewing, deletion of human memory, or behavior outside controlled systems. |
| **Contractual** | Named accountable parties, accepted purposes, prohibited transformations, onward-use terms, sanctions, and remedy commitments. | Compliance without monitoring, legal enforceability in every jurisdiction, or control over an unbound downstream party. |
| **Audit** | Use records, independent inspection rights, sampling, incident evidence, acknowledgement, and control testing. | Complete observation of covert decisions or copies that evade the audited boundary. |
| **Legal or institutional** | Applicable public law, regulator or professional oversight, enforceable adjudication, and compensation authority. | Automatic prevention, equal access to remedy, or legitimacy merely because an institution exists. |

No class substitutes silently for another. An interface must not call a contractual promise “technically enforced” or a delivery receipt “proof of compliant use.”

## Assurance packages and dispositions

The governed table in the bounded [reliance proposition](reliance-proposition.md#consequence-classification-and-assurance-disposition) maps the three inherent consequence classes to minimum packages. The policy authority versions that mapping; the recipient supplies control evidence but cannot classify itself; `material-controlled` and `high-consequence` uses receive independent review and appeal.

| Assurance package or disposition | Required meaning |
| --- | --- |
| **Advisory package** | A named recipient, authenticated delivery, contractual purpose acceptance, visible scope and expiry, no automatic exclusion, and a complaint path. It is the minimum only for `limited-reversible`. |
| **Controlled package** | Advisory controls plus authenticated operators, use evidence, independent audit rights, bounded retention, lifecycle acknowledgement, downstream registration, enforceable suspension, and a meaningful correction/remedy path. It is the minimum for `material-controlled`. |
| **Consequential package** | Controlled controls plus mandatory freshness, independent human review, an accountable appeal body, documented less-restrictive alternatives under uncertainty, incident response, meaningful remedy, and legal or institutional authority capable of enforcement. It is the minimum for `high-consequence`. |
| **`assurance-insufficient`** | The proposition is otherwise admissible, but demonstrated controls do not meet its minimum package. Delivery is refused; this is not an adverse fact about the subject. |
| **`categorically prohibited`** | The purpose or authority is forbidden or no lawful proportionate control/remedy can make the reliance admissible. This is not a consequence class or a stronger package; RataHQ refuses rather than legitimizing it with a disclaimer. |

The strictest risk factor and any stricter domain policy set the floor. Strong controls may satisfy that floor but never lower the underlying consequence class. An application cannot obtain a weaker package by renaming, splitting, or calling a decision advisory.

## Common-view access is not an assurance exemption

A system-common value may be computed once, but every access is initiated through an expiring, nontransferable, subject-presented grant for one subject–viewer pair and delivered to a named authenticated viewer that accepts the Advisory package. Participation in the common computation is not blanket disclosure authority to all viewers. Viewer identity and local history do not affect the computed value; they establish accountability, permitted use, complaint routing, suspension, and remedy. The viewer cannot enumerate targets, search by identifier, reverse-search a value, reuse a grant for another person, or delegate to unnamed operators. The common-view operator separately owns viewer admission, declared per-subject and class-wide viewer/access budgets, proposition-class definition, cohort and inclusion rules, system-scale impact monitoring, use-drift detection, correction, and affected-person remedy. Unlimited, undeclared, or bulk access is ineligible.

RataHQ does not anonymously or account-gatedly publish person-level Common standing as a directory. If the complete orientation surface triggers `material-controlled` or `high-consequence`—including through systematic shortlisting, essential-opportunity allocation, scale, or power imbalance—the Common-standing mode is unavailable. A recipient-specific workflow cannot weaken the class by using Common standing before it names the people it will consider or by reconstructing the same decisional prior from Common-class artifacts. It must establish the appropriate proposition and assurance before filtering, satisfy the Common-independence counterfactual, or receive no RataHQ person-level ordering for that stage.

Expiry or revocation prevents future delivery, refresh, and deeper explanation but cannot remove a value from human memory, screenshots, or covert copies. The class therefore treats disclosure itself as an irreversible exposure, limits content and cardinality accordingly, and never claims technical recall. Established misuse can trigger access suspension, correction and invalidation notices, audit, contract remedy, and compensation only where the declared authority can supply them. If that remaining exposure is not limited for the proposed class, Common standing is refused.

## Downstream privity and transformation

A downstream processor or secondary recipient receives no usable projection until it is named, accepts equivalent duties, and obtains its own scoped delivery identity. Transformation—including extracting a band, embedding a feature, generating a narrative, or joining another score—creates a dependent object whose lineage and restrictions remain attached. If equivalent privity cannot be established, onward disclosure is prohibited.

RataHQ records delivery and declared transformation, but states honestly that covert screenshots, manual transcription, and undisclosed models may evade observation. The assurance package therefore includes the recipient's independently auditable controls and sanction exposure, not only RataHQ telemetry.

## Breach, sanction, and remedy

A suspected breach enters a bounded process with evidence preservation, notice where safe, recipient response, independent review at controlled and consequential levels, and a terminal outcome. Available responses include correction, access suspension, contract termination, downstream invalidation notice, public or regulator notice where authorized, restoration after verified repair, and compensation or other meaningful remedy where the governing process can order it.

The subject receives an intelligible account of established delivery and material use. RataHQ never promises restoration of a lost opportunity it cannot provide. When effective remedy or enforcement is unavailable for the consequence class, the honest result is **assurance insufficient—projection refused**.

The delivery state machine is defined in [projection lifecycle delivery](projection-lifecycle-delivery.md); general duties remain in [recipient duties](../passport/recipient-duties.md).
