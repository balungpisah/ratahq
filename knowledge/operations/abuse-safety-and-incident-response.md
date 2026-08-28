---
type: Operations
title: Abuse, safety, and incident response
description: Owned prevention, reporting, containment, recovery, notification, remedy, and learning procedures address technical incidents and abuse of RataHQ's trust surfaces.
tags:
  - operations
  - abuse
  - safety
  - incident-response
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Abuse, safety, and incident response

RataHQ treats adversarial pressure, operational accidents, recipient misuse, and abuse of process as normal conditions. Response protects affected people and the trust constitution as well as infrastructure. A safety claim, fraud signal, anomaly, report, or incident association is not proof of guilt or untrustworthiness and must not silently enter standing, a rating, or a recipient decision.

Actions remain subject to [dispute due process](../evidence/dispute-due-process.md), [identity and influence plurality](../trust/identity-and-influence-plurality.md), and [recipient assurance and remedy](../trust/recipient-assurance-and-remedy.md). Safety containment can restrict a dangerous capability, but it cannot become a covert adverse trust assertion.

## Abuse and safety scope

The abuse owner maintains a versioned taxonomy covering account takeover and recovery abuse; fake tenants and applications; Sybil, collusion, reciprocal inflation, evidence fabrication, replay, and copied attribution; compromised or captured issuers, communities, anchors, interpreters, and reviewers; private-identity-link discovery and coercive linking; participant enumeration and output probing; cross-application event/correlation joins; webhook replay, destination rebinding and control-notice suppression; graph or semantic laundering; selective-disclosure misrepresentation; harassment, stalking, doxxing, discrimination, retaliation, and coercion; malicious disputes or reporting abuse; bulk extraction and dossier construction; recipient retention, onward disclosure, automated-decision, and stale-use violations; insider abuse; resource exhaustion; dependency and supply-chain compromise; and breach of confidentiality, integrity, availability, or privacy.

For every class, the register names targets and affected populations, signals and their limitations, prevention, rate/resource bounds, human review, false-positive and false-negative harms, containment options, evidence retention, appeal/remedy, owner, and validation status. Controls are tested across tenants, external-application memberships, languages, accessibility needs, low-activity people, nonparticipants, and legitimate application-scoped pseudonyms.

## Reporting abuse without enabling abuse

People, nonparticipants, tenants, recipients, researchers, and operators have authenticated and safely unauthenticated reporting channels appropriate to risk, with accessibility and language support, emergency guidance, acknowledgement, case identifier, confidentiality choices, expected process, status updates, review, and appeal. Anonymous or pseudonymous reporting is supported where feasible; identity is collected only when necessary for response.

Intake rate limits spam and coordinated flooding without requiring public disclosure of a target's identity or trust history. Reporter identity and report contents are need-to-know, never become graph evidence by default, and are protected from the reported party and unrelated tenant administrators. Repeated or disputed reports are not automatically malicious. Measures against knowingly abusive reporting require evidence, proportionality, independent review, notice where safe, and appeal; they cannot be used to silence criticism, security research, claims about powerful actors, or lawful disputes.

Immediate safety action may temporarily restrict access or disclosure when a documented harm threshold is met, but it is narrowly scoped, time-bounded, reviewed, and noninferential. Public error shape must not reveal a hidden complaint, identity link, or protected record. Temporary containment is not a substantive trust conclusion.

An emergency disclosure for credible imminent harm requires a predeclared policy, legally and constitutionally authorized decision-maker, least identifying sufficient data, independent or two-person approval where time permits, recipient verification, time-bounded access, conspicuous audit, later review, and notice to the affected person when safe and lawful. Emergency access does not create a reusable recipient grant, graph edge, or exception to unrelated disclosure. Abuse of the emergency path is itself a high-severity incident.

## Incident command and severity

An incident is a suspected or confirmed event that threatens people, data, authority, service, or control evidence. Severity considers affected people and vulnerable groups; sensitivity and linkability; number of tenants/applications/memberships; exploitability and persistence; integrity and semantic impact on claims or projections; unauthorized disclosure or decision use; safety and retaliation; availability and recovery; cross-border or contractual duties; and confidence/unknowns. Low technical scope can still be high severity when private linkage or a consequential output is exposed.

Each severity has an incident commander, security lead, privacy/data lead, service owner, communications lead, affected-person/remedy owner, evidence/forensics custodian, tenant liaison, and legal/compliance adviser as needed. Deputies, authority, out-of-band communications, escalation targets, decision log, handoff, and executive/governance notification are rehearsed. Conflicts of interest trigger independent leadership or review.

## Response lifecycle

1. **Prepare:** current contacts, asset and data maps, playbooks, evidence access, clean-room communications, vendor paths, templates, exercises, and safe rollback options.
2. **Detect and triage:** preserve the report, validate signals, classify suspected scope and uncertainty, protect reporters, and avoid turning detection into guilt.
3. **Contain:** revoke credentials, isolate workload/tenant/path, stop ingestion or derivation, suspend a projection or grant, block export, or serve explicit `unavailable`. Containment preserves person control and cannot reveal hidden linkage through asymmetric outcomes.
4. **Investigate and assess:** establish timeline, affected versions/data/people/tenants, attacker actions, policy and method versions, recipient exposure, integrity of outputs, legal/contractual notification triggers, and known gaps.
5. **Eradicate and recover:** remove cause and persistence, rotate custody, repair data and policy, rebuild from verified artifacts, replay lifecycle controls, invalidate/re-derive affected outputs, verify isolation, and restore gradually under monitoring.
6. **Notify and remedy:** communicate accurate known facts, uncertainty, actions, practical protection, rights, support, updates, and review paths to affected people and obligated parties on applicable timelines determined with qualified counsel.
7. **Learn:** complete a blameless but accountable postmortem, causal and control-gap analysis, affected-party review where safe, corrective owners/deadlines/gates, and verification that learning reached threat models, tests, runbooks, architecture, and governance.

## Breach notification, forensics, and evidence

Notification is an owned assessment, not a public-relations choice. A jurisdiction/contract matrix identifies who decides, applicable clocks, regulators or partners, content, affected-person communication, law-enforcement interaction, delay authority, and evidence. This document gives no jurisdiction-specific legal conclusion. Uncertainty is recorded; lack of complete forensics does not automatically justify delay.

Forensic collection is purpose-scoped and minimally sufficient. The custodian records authorization, source, method, tool/version, time and clock health, hashes or seals, copies, access, transfers, analysis, retention, and disposition. Collection avoids unrelated people, application memberships, and third-party content; broad collection requires explicit necessity, heightened approval, access separation, expiry, and review. Chain of custody supports bounded integrity and handling claims, not truth or culpability.

## Recovery, postmortem, and remedy

Recovery gates verify credential and key state, eradication, tenant isolation, authorization, audit completeness, data lineage and lifecycle, graph/projection invalidation, backup/restore, monitoring, performance, recipient notices, and safe degraded behavior. Service resumption is reversible and staged; pressure to meet uptime does not bypass refusal.

Remedy matches harm: access and credential recovery, correction or contextualization, claim/projection invalidation, recipient correction/deletion notice, fee or service remediation where applicable, safety support, appeal, independent review, and evidence needed to seek further recourse. RataHQ does not promise to erase recipient memory or illicit copies. Postmortems distinguish individual mistake, system conditions, authority failure, and abuse; learning is shared without exposing protected people or exploitable detail.

### Mandatory control notices during incident and remedy

Ordinary event subscriptions and full catch-up remain subject to current data authorization. Revocation, suspension, or incident containment stops them. It does not cancel the independently constituted obligation to deliver a minimized deletion, stop-use, invalidation, correction, safety, or recipient-duty notice under [event delivery security and control notices](../architecture/event-delivery-security-and-control-notices.md). The former recipient relationship authorizes only that negative instruction; it cannot restore access or reveal new person, evidence, graph, rating, or linkage data.

Control notices have reserved capacity separate from ordinary webhook quota, durable acknowledgement distinct from business remedy, bounded retry and expiry, dead-letter ownership, and an escalation from expired-unacknowledged to incident/remedy handling. Receiver outage, billing suspension, application deletion, endpoint loss, or exhausted ordinary delivery cannot convert an unresolved duty into success. If no safe automated route remains, the affected-person/remedy owner uses the minimum retained contact path or records an explicit unavailable/contested outcome and pursues contractual or human remedy.

An incident involving a signing-key compromise, cross-subscription identifier leak, misdirected webhook, or unsafe schema/authority change inventories every affected application and scoped disclosure without exposing the canonical internal join key. Response rotates or revokes keys, suspends unsafe delivery, prevents ordinary replay, reissues necessary attempts with new delivery IDs, invalidates linkable external aliases where feasible, delivers minimized control notices, and offers correction/contest/remedy. Receiver acknowledgement is never treated as proof that stale downstream use ended.

## Control lifecycle state

Each playbook/control names its accountable owner, service and populations, artifact, verification gate, failure/rollback, exception and expiry, and one distinct readiness state: **documented**, **implemented** in tooling or procedure, **integrated** across all services/vendors and escalation paths, **production-validated** through current exercises and real-event evidence where available, or **retired** after routing removal, evidence disposition, replacement validation, and stakeholder notice. A closed incident is not proof the response control is production-validated.

Exercise failure, stale contacts, missed acknowledgement/escalation, untested vendor path, inaccessible reporting, unsafe containment, or open material corrective action demotes readiness.

## Required production evidence

| Control area | Accountable owner | Required artifact or evidence | Verification gate | Failure and rollback behavior |
| --- | --- | --- | --- | --- |
| Abuse prevention and detection | Abuse/safety owner | Threat taxonomy, control map, validation by population, false-positive/negative and evasion evidence | Every material class has bounded detection, nonclaim, human review, appeal, and safe failure | Disable unsafe detector/action; revert to neutral/refusal path |
| Reporting abuse | Trust and safety owner | Accessible intake, confidentiality model, case tests, anti-retaliation and anti-report-abuse procedure | End-to-end exercises include anonymous, vulnerable, cross-tenant, and malicious-report cases | Preserve alternate intake; suspend actions that expose reporter or target |
| Incident command | Security incident owner | Severity matrix, roster/deputies, authority, contacts, vendor and out-of-band paths | Tabletop and unannounced exercise meet acknowledgement, escalation, and decision targets | Escalate to alternate commander; keep affected capability contained |
| Containment and recovery | Service/security owners | Versioned playbooks, isolation and credential actions, verified rebuild, event/key reconciliation, control-notice obligation and staged restore evidence | Exercises prove tenant/identity noninterference, output invalidation, denial of ordinary catch-up after revocation, protected minimized notice delivery, and rollback | Remain degraded/unavailable; return to verified artifact only; keep unresolved notice/remedy obligations open |
| Breach assessment and notification | Privacy/compliance owner with qualified counsel | Jurisdiction/contract matrix, decision log and communication templates | Exercise traces detection to assessed deadlines, audiences, content, and updates | Escalate overdue assessment; issue corrected notice and remedy as required |
| Forensics | Evidence custodian | Collection authority, chain of custody, tool/version validation, access and disposition records | Independent sample verifies integrity, minimization, time quality, and gaps | Stop overbroad collection; quarantine defective evidence; disclose limitations |
| Postmortem and remedy | Accountable executive/governance owner | Reviewed postmortem, affected-person impact, corrective ledger, remedy receipts | No material corrective action closes without test and owner evidence | Keep risk/capability open, restrict recurrence path, escalate overdue remedy |

## Release-blocking failures

Production is blocked by no safe reporting channel; no accountable incident commander or escalation; inaccessible or retaliatory reporting behavior; detector output treated as guilt or trust evidence; containment that exposes private linkage or crosses tenants; no way to revoke credentials, signing keys, ordinary event delivery, affected derivation/disclosure, or outputs; a revocation/erasure/safety notice that depends on the revoked grant, ordinary quota, or deleted subscription; acknowledgement treated as remedy; untested backup/recovery and vendor paths; missing forensic authorization and custody; unassessed notification duties; unsafe public communications; material exercise failures; or overdue high-severity corrective actions without effective containment.

Failure rolls back the detector, automation, policy, or release to the last verified state and places the affected surface in bounded degraded or unavailable mode. Irreversible disclosure, harmful decisions, or missed notice require explicit incident record, correction, communication, and remedy rather than a false rollback claim.

## Technology-selection boundary

This contract chooses no abuse model, rule engine, case system, pager, forensic suite, communication platform, SIEM, hosting provider, or automated response tool. Architecture must prove safe reporting, bounded signals, human authority, isolation, reproducible evidence, accessible communication, vendor exit, and drills. Machine learning or graph anomaly detection may prioritize review but cannot establish fraud, personhood, linkage, or trustworthiness.

The Stage 11 [propagation monitoring contract](propagation-observability-and-attack-monitoring.md) applies that nonclaim rule to reciprocal rings, dense clusters, captured anchors, patient infiltration, whitewashing, deletion/on-off behavior, source/control concentration and unresolved identity budgets 1/10/100/1,000. A mandatory grouping that is unknown or protected without computation authority blocks advancement; topology may not guess the link. Additive trace concentration is accounting, while causality requires a separate sealed ablation. Anchor-origin mass stays only in `A_L` and never receives an invented source, principal, controller or dependency; depth-positive attack attribution uses `D_L` and full conservation uses `F_L=A_L+D_L`. An anomaly may cap a preauthorized influence class, widen uncertainty, hold a release, trigger aggregate investigation or disable the experimental output class; it cannot write a person allegation into evidence, identity, eligibility or standing. The [standing release contract](method-release-and-live-tuning.md) supplies fail-closed quarantine, no-propagation and narrowing-only emergency behavior without authorizing an implementation. The [first](../prior-art/standing-propagation-cold-review-reconciliation.md) and [renewed](../prior-art/standing-propagation-renewed-cold-review-reconciliation.md) reconciliations retain this nonaccusatory boundary and record the trace repairs.

## Primary references and limitations

- [NIST SP 800-61 Rev. 3](https://csrc.nist.gov/pubs/sp/800/61/r3/final) integrates incident response into Cybersecurity Framework 2.0 risk management. It is general guidance and does not supply RataHQ's person-control, semantic, abuse-reporting, or remedy rules.
- [NIST Cybersecurity Framework 2.0](https://www.nist.gov/cyberframework) frames Govern, Identify, Protect, Detect, Respond, and Recover as concurrent lifecycle outcomes; use does not constitute certification.
