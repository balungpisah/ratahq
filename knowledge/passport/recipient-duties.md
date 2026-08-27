---
type: Policy
title: Recipient duties and downstream accountability
description: Receipt is conditional on purpose limitation, presentation integrity, retention limits, update handling, and an accountable remedy path.
tags:
  - passport
  - recipients
  - accountability
  - authorization
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Recipient duties and downstream accountability

Portability does not end person control at delivery. A recipient is the accountable party receiving a [trust projection](../vision/vocabulary.md), not merely its software. RataHQ delivers a projection only for a complete [bounded reliance proposition](../trust/reliance-proposition.md) and after the recipient accepts duties that travel with it.

## Conditions of receipt

The recipient must:

- use the projection only for the named reliance purpose, audience, and relationship;
- preserve the question, domain, source mix, scope, uncertainty, sufficiency, recency, method version, and path to permitted explanation instead of extracting a context-free score;
- not combine scoped outputs into a whole-person rank, universal eligibility rule, or reusable reputation profile;
- not demand or imply that RataHQ certifies a complete person record, and not treat non-disclosure or a not-answerable result as adverse evidence;
- limit access to authorized operators and prohibit onward disclosure, sale, model training, or unrelated reuse;
- retain the projection only for the declared period, then delete or irreversibly de-identify it unless a stated legal duty requires narrower retention;
- record receipt and material use so a person can obtain an intelligible account;
- accept correction, revocation, expiry, erasure, mapping, method, and invalidation notices for as long as it retains or uses the projection; and
- provide a complaint, investigation, correction, and remedy path for misuse.

These are conceptual conditions even before an enforcement mechanism is selected. Later architecture must distinguish contractual, technical, audit, and legal controls and state their limits. Technical prevention of copying is not promised; durable recipient accountability is required.

The required control strength is not uniform. The [recipient assurance model](../trust/recipient-assurance-and-remedy.md) maps `limited-reversible`, `material-controlled`, and `high-consequence` propositions to Advisory, Controlled, and Consequential control packages. `Assurance-insufficient` and `categorically prohibited` cause refusal; they are not packages. A recipient cannot satisfy a Consequential package through acceptance text alone. Every downstream processor or secondary recipient must be named, scoped, and bound before receiving a usable projection; otherwise onward disclosure is prohibited.

Common standing does not waive these duties. Each viewer is a named authenticated Advisory recipient even though the value is system-common and viewer identity cannot affect it. Access begins with an expiring subject-presented per-target grant; identifier lookup, participant enumeration, reverse search, grant reuse, unnamed delegation, anonymous or account-gated republication, scraping into a ranking, systematic shortlisting, and use as a preliminary filter for a material opportunity are outside receipt authority. The common-view operator monitors aggregate exclusion and use drift, while a downstream material decision requires a new proposition whose runtime and development both satisfy [Common independence and design-selection lineage](../trust/common-independence-and-design-lineage.md) before any person is filtered.

## RataHQ's duty on misuse

RataHQ must let the person report suspected misuse, preserve relevant delivery and authorization evidence, investigate within a declared process, notify affected parties when safe and lawful, suspend or refuse further delivery to a recipient whose breach creates unacceptable risk, and state what remedy it can and cannot provide. A recipient's payment or market power does not weaken these duties.

Past receipt cannot always be physically recalled. Withdrawal or erasure stops future authorized access and triggers downstream notice; it does not pretend every prior human observation can be undone. Each projection follows the explicit modes and failed-notice states in [projection lifecycle delivery](../trust/projection-lifecycle-delivery.md). Sent, delivered, acknowledged, refreshed, and complied are different states. Consequential use fails closed when required freshness cannot be established.

RataHQ refuses integrations whose normal workflow requires the entire passport, hides semantic depths, strips use restrictions, or penalizes a person for exercising disclosure choice. The recipient retains its substantive decision and accountability, but accepting RataHQ data is conditional on this contract.

Under the [evidence-sufficiency contract](../trust/evidence-sufficiency.md), unknown or not-answerable evidence has no adverse epistemic meaning: it does not prove distrust, incapability, or deception. A recipient may nevertheless choose proportionate nonreliance where the bounded proposition exposes serious harm, provided it does not disguise discrimination or a negative factual inference, explains the uncertainty, offers a less restrictive alternative where feasible, and supplies the review and remedy required by its assurance package.
