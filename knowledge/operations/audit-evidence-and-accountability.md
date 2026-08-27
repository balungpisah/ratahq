---
type: Governance
title: Audit evidence and accountability
description: Purpose-bounded, tamper-evident audit records make authority and lifecycle actions reviewable without creating an ambient dossier.
tags:
  - operations
  - audit
  - accountability
  - privacy
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Audit evidence and accountability

Audit evidence answers who or what exercised which authority, over which object and purpose, under which policy and system versions, with what result. It supports investigation, contest, compliance evidence, control verification, and remedy. It is not a second trust ledger, a behavioral profile, proof that a decision was substantively correct, or permission to browse people.

The event contract implements [visibility and derivation authority](../trust/visibility-and-derivation-authority.md) and [recipient duties](../passport/recipient-duties.md): auditability makes separately constituted actions reviewable but creates no new authority to admit, compute, disclose, explain, or reuse them.

## Event contract

A material audit event records a stable internal audit identifier that is never disclosed as an application event, causation, operation, cursor, or correlation handle; event type and schema version; authenticated actor or workload identity and actor class; tenant/application and authority context; subject or protected-object reference in the least identifying sufficient form; declared purpose; attempted action and decision/result; reason or policy rule identifier; policy version; code, configuration, model/method, mapping, and data-snapshot versions where material; source and destination trust zones; correlation/trace identifier; authoritative event time, receipt time, time source and synchronization health; lifecycle status; and integrity-chain metadata.

Events cover privileged access and elevation; tenant/application and external-principal lifecycle; link, unlink, recovery, merge, and split decisions; claim admission and lifecycle; authorization and refusal; derivation and projection requests; person authorization and disclosure delivery; export, portability, erasure, hold, and restore; policy and configuration change; key and secret operations; audit search/export; vulnerability and incident actions; exceptions and risk acceptance; appeals and remedy; and control retirement.

Reads of private linkage, negative/disputed claims, evidence bodies, graph neighborhoods, safety cases, secret/key metadata, and bulk tenant records are material events even when no write follows. Downstream disclosure receipts and recipient lifecycle acknowledgements remain linked but tenant-visible audit views disclose only that tenant's authorized contract.

Sensitive payloads, raw credentials, secrets, tokens, evidence bodies, unnecessary query text, hidden linkage, and full graph neighborhoods do not enter audit records by default. References are used when an authorized investigator can resolve them through a separately controlled evidence path. The event schema states deliberate omissions so an auditor does not infer that absence means an action did not occur.

## Tamper evidence, availability, and time

Audit events are emitted through an authenticated, append-oriented path with sequence, hash, signature/seal, write-once control, or equivalent mechanisms selected against the threat model. Integrity checkpoints are independently stored and verified; dropped, late, duplicated, reordered, malformed, unverifiable, or clock-uncertain events produce health signals. Tamper-evident does not mean tamper-proof: the design names which compromised components, administrators, providers, or key failures can still alter, suppress, or misattribute evidence.

Material enforcement actions fail closed or enter a bounded degraded mode when their required audit event cannot be durably accepted. Lower-risk telemetry may buffer under declared capacity and delay bounds. Audit failure can never be hidden as success. Time synchronization has redundant sources, bounded skew, monotonic sequencing where wall time may jump, health alerts, and incident rules. Historical correction adds a linked event rather than rewriting the original.

## Privacy and access boundaries

Audit purpose is predefined by event class: security operations, reliability, rights fulfillment, dispute/remedy, contractual assurance, or a named legal/records duty. The audit owner minimizes fields, limits collection granularity, sets purpose-specific retention, and prohibits product analytics, employee surveillance, people search, general graph exploration, model features, ratings, or trust propagation from audit data unless a separately reviewed source is lawfully and semantically admitted—which privileged audit access alone does not authorize.

Access is deny by default and separated among operations, security investigation, privacy/rights fulfillment, tenant-visible records, independent assurance, and legal hold. Queries require a case, purpose, scoped capability, and actor attribution; sensitive searches and exports require heightened approval and are themselves audited. Support, tenant, payer, recipient, issuer, and community roles gain no general audit visibility. Subject access and explanation are provided when authorized without exposing other people, defenses, or private linkage; restriction is reasoned and contestable.

## Retention, export, and evidentiary quality

Retention is event- and purpose-specific, balancing investigation windows, records duties, person harm, and storage risk. Normal expiry, legal hold, incident preservation, backup disposition, and cryptographic-key survival are coordinated. Audit data does not survive indefinitely merely because it might someday be useful. A hold identifies matter, custodian, scope, authority, start, review/expiry, access, and release.

An audit export states requester and authority, case and purpose, query and filters, coverage period, systems and known gaps, schema and policy versions, time and integrity status, redactions, chain of custody, export format/version, generation time, and verifier instructions. Exports are encrypted and expiring where appropriate and logged from request through disposition. A hash or signature proves only bounded integrity and origin, not completeness or substantive correctness.

## Accountability and review

The audit owner owns schema, collection policy, access, retention, and health. Service owners own complete emission at enforcement points. Security operations owns detection uses; privacy/records owners govern personal-data use; an independent assurance owner tests completeness and abuse resistance. An audit gap names affected actions and periods, probable cause, impact, compensating evidence, notification/remedy decision, and closure—not merely a dashboard alert.

Audit evidence is sampled against authoritative source events in both directions: expected actions missing from audit and audit events lacking a valid source are failures. Tests include policy denial, cross-tenant attempt, hidden-link noninterference, privileged search, export, clock loss, queue overload, key rotation, restore, retention expiry, and attempted tampering.

## Control lifecycle state

Each audit control record names owner, event classes and purposes, schema/policy versions, required evidence, verification gate, failure behavior, exception and expiry, and one distinct state: **documented**, **implemented** in isolation, **integrated** at every intended producer and consumer, **production-validated** through current reconciliation and exercised failure paths, or **retired** after producers stop, access is removed, retained records reach governed disposition, and replacement coverage is verified. Event lifecycle and control readiness remain separate.

Missing producer coverage, clock or integrity failure, unauthorized access, schema drift, expired retention authority, or restore gap demotes readiness. This card is not production audit evidence.

## Required production evidence

| Control area | Accountable owner | Required artifact or evidence | Verification gate | Failure and rollback behavior |
| --- | --- | --- | --- | --- |
| Event/schema coverage | Audit owner with service owners | Versioned catalog mapping every material action to event, purpose, producer, and required fields | Bidirectional reconciliation finds no unexplained material source or audit gaps | Block or disable uncovered action; restore last verified producer |
| Integrity and delivery | Security platform owner | Append/seal architecture, checkpoint verifications, drop/duplicate/reorder tests and health SLO | Tamper and failure injection is detected within bound; critical event acceptance gates action | Fail closed or bounded buffer; isolate broken sink and preserve local evidence |
| Time quality | Reliability owner | Time-source inventory, skew/sequence telemetry, clock-loss exercises | Event ordering and uncertainty remain explicit through wall-clock failure | Mark time uncertain; block time-critical operations; repair and reconcile |
| Privacy and access | Privacy/audit owner | Field-minimization review, role/case matrix, query/export audit, noninterference tests | No role can browse beyond purpose; every privileged access is attributable | Revoke role/session, suspend query/export surface, assess privacy incident |
| Retention and hold | Records owner | Event-class schedule, expiry results, hold register, backup disposition | Expired records disappear from active and restored use unless validly held | Stop ingest for ungoverned class; correct policy and dispose/contain |
| Export and chain of custody | Assurance owner | Export manifest, verifier, redaction and gap record, custody history | Independent verifier reproduces integrity/coverage claims within stated limits | Withdraw defective export, correct and reissue; notify relying reviewer |
| Independent accountability | Assurance owner | Sampling plan, findings, remediation, exception and executive/governance review | No unresolved material gap or audit-abuse path remains | Block release or suspend affected capability until closure |

## Release-blocking failures

Release or continued operation is blocked when a consequential or privileged action lacks required audit coverage; a material action proceeds after critical audit rejection; integrity checking, time health, or gap detection is absent; logs contain secrets or unnecessary protected content; audit access enables tenant crossing, people search, or private-link inference; privileged access is unaudited; retention has no authority or expiry; restored logs violate deletion/hold rules; or an exported record claims completeness despite unknown coverage.

Rollback restores the last verified event schema and producer set, disables uncovered actions or audit queries, revokes excessive access, and quarantines malformed or overcollected events. If evidence was lost or disclosed, incident handling, explicit gap declaration, notification assessment, and affected-person remedy replace an impossible rollback.

## Technology-selection boundary

This contract chooses no logging library, event bus, append ledger, hash chain, signature system, time service, SIEM, archive, search engine, storage tier, or evidence format. Architecture must demonstrate end-to-end completeness, privacy bounds, time uncertainty, independent verification, provider exit, and usable export. A tamper-evident database cannot make an unjust authority legitimate or a logged decision correct.

## Primary references and limitations

- [NIST SP 800-92, Guide to Computer Security Log Management](https://csrc.nist.gov/pubs/sp/800/92/final) supplies final high-level log-management guidance. It is old and does not by itself cover RataHQ's privacy and semantic risks.
- [NIST's Log Management project](https://csrc.nist.gov/Projects/log-management) tracks the revision effort and its planning scope. Draft material is informative, not treated as final normative authority.
