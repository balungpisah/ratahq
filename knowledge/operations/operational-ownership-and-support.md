---
type: Operations Model
title: Operational ownership and support
description: Accountable runbooks, on-call, escalation, support, vendor, access, maintenance, deprecation, and retirement lifecycles.
tags:
  - operations
  - ownership
  - support
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Operational ownership and support

A capability cannot enter production without a named accountable owner class, staffed operating role, support route, and safe unattended behavior. “The team” is not an owner. Human availability, authority, competence, and vendor cooperation are dependencies with measurable limits.

## Ownership record

Every service, data store, policy, schema, model/method, integration, tenant/application lifecycle, identity-binding mechanism, runbook, dashboard/alert, vendor, and retirement plan records:

- one accountable owner and a deputy, current contact/rotation, authority boundary, and coverage hours;
- user/tenant support owner, internal service owner, security/privacy/governance escalation, and executive incident authority;
- SLO, risk/consequence class, dependencies, runbooks, access roles, evidence gates, maintenance window, and review cadence;
- handover requirements, training evidence, known limitations, and safe state when coverage or authority is unavailable.

Ownership changes require acceptance by the successor and verification that access, alerts, runbooks, vendor contacts, and unresolved work transferred. An orphaned capability is suspended or retired.

## Runbooks and on-call

Runbooks exist for alert diagnosis; overload; dependency outage; notification/webhook failure; tenant suspension/offboarding; identity-binding conflict/corruption; unauthorized access; data import/export failure; migration; rollback; backup/restore; key/credential compromise; privacy request; abuse report; propagation/rating disablement; provider exit; and controlled shutdown. Each names trigger, required authority/access, prerequisites, bounded diagnostic data, decision points, safe actions, verification, escalation, communication, cleanup, and evidence to preserve.

On-call coverage matches declared service hours and consequence. The rota has primary/secondary paths, acknowledgement/escalation targets, fatigue limits, alternate communications, and manager/vendor escalation. Paging drills verify routing and access; response quality is measured by consequence containment and correct recovery, not only acknowledgement speed.

No operator may improvise a trust result to keep service “available.” When evidence, policy, identity, freshness, or method eligibility is uncertain, the runbook preserves unavailable/refusal, no-propagation, and no-rating outcomes.

## Support and status communication

People, communities, recipients, and tenant/application operators receive discoverable channels appropriate to their role. Support intake authenticates only as needed, minimizes copied evidence, prevents reporting-abuse and harassment, assigns severity/owner/deadline, and links correction, appeal, remedy, privacy, or incident procedures without asking a person to surrender unrelated identity links.

Status communication declares affected capability/population/region, user-visible effect, known safe behavior, start/update times, workarounds, and next update without exposing protected people, attackers, secrets, or unverified blame. Resolution states what is restored, what remains stale/unavailable, whether prior outputs need refresh/invalidation, and where remedy is available. Tenants cannot use a private status channel to hide a material person-facing incident.

## Access review and training

Operational access is least-privileged, role-bound, time-limited where practical, separated across development/build/promotion/production/audit, and reviewed on a risk-based schedule plus join/move/leave and incident triggers. Evidence covers granted role, business need, approver, last use, expiry, conflicting duties, service accounts, emergency access, vendor access, and removal verification.

Before taking a rota or privileged role, staff complete scenario-based training for system boundaries, privacy, identity plurality, evidence sufficiency, refusal semantics, incident command, audit handling, and the runbooks they execute. Training expiry, drill results, and remedial action are recorded. Reading a document is not operational competence.

## Vendor dependencies

Each vendor has a service owner, purpose/data/access inventory, contractual/SLA and support contacts, quota/capacity limits, maintenance/change notices, security/privacy evidence, incident obligations, performance telemetry, concentration risk, termination/exit plan, and last review. Vendor status is never substituted for RataHQ end-to-end SLO or legal accountability. Missed vendor obligations trigger escalation, degradation, replacement, or controlled capability retirement according to impact.

## Maintenance, deprecation, and retirement

Maintenance includes patching, dependency and certificate/key rotation, capacity review, data lifecycle work, access recertification, alert/runbook testing, backup restore, and evidence renewal. Deferral has an accountable risk acceptance, compensation, expiry, and re-review; indefinite deferral is a failed gate.

Deprecation names replacement or exit, affected users/dependents, announcement and migration windows, compatibility, data export, evidence/projection refresh, support end, and rollback before the point of no return. Retirement stops new use, revokes access/credentials, disables jobs/events/endpoints, handles queued work, exports/returns data, applies retention/erasure/legal hold, invalidates dependent outputs, archives minimum required evidence, terminates vendors, updates inventories/runbooks, and verifies absence of traffic and orphaned cost.

A retired capability's record remains addressable. Reintroduction is a new readiness lifecycle; it does not inherit old production validation.

## Required production evidence

| Accountable owner | Required artifact/evidence | Verification gate | Release-blocking failure / rollback | Lifecycle state |
| --- | --- | --- | --- | --- |
| Service owner | Current ownership record, deputy, SLO, dependency and maintenance inventory | Ownership/contact/access check | Suspend launch or capability if unowned | `documented → implemented → integrated → production-validated → retired` |
| Operations lead | Versioned runbooks, on-call rota, paging and scenario drills | Independent drill reaches correct safe state and evidence | Disable consequential operation; return unavailable |
| Support lead | Intake/escalation/status/remedy workflow and case-quality sample | Role-based journey and abuse-resistance review | Restrict intake or launch until safe path works |
| Vendor owner | Vendor dossier, monitored obligations, exit rehearsal | Dependency review and exit/continuity gate | Freeze expansion; degrade, replace, or retire capability |
| Retirement owner | Deprecation/retirement plan and verified completion evidence | No traffic, credentials, orphan data/jobs/cost or live dependency remains | Reopen cleanup; keep state non-retired until verified |

Production validation requires successful drills and observed operation by the assigned humans under the released access, alert, support, vendor, and communication paths. Names in a document, a rota without paging proof, or unread runbooks are not production readiness.

## Release-blocking failures

Release is blocked by absent/departed owner; uncovered consequence window; stale/unexercised runbook; inaccessible escalation; untrained privileged operator; failed paging/access drill; support route unable to reach correction/appeal/remedy; unreviewed admin/vendor access; critical vendor without operational/exit evidence; overdue maintenance exception; or retirement that can leave active credentials, data, events, projections, or costs. Failure preserves refusal/no-propagation/no-rating rather than delegating judgment to an unprepared operator.

## Technology-selection boundary

This contract does not select paging, ticketing, status-page, access-management, vendor-management, or runbook tooling, nor an organizational chart. The selected operating model must prove staffed accountability, auditable authority, safe response, privacy-bounded support, maintainability, and complete retirement.

## Related concepts

- [Decision rights](../governance/decision-rights.md) limits who may govern and execute consequential actions.
- [Recipient assurance and remedy](../trust/recipient-assurance-and-remedy.md) defines correction and remedy obligations.
- [Disaster recovery and continuity](disaster-recovery-and-continuity.md) defines recovery command and rehearsal.
- [Production-readiness checklist](production-readiness-checklist.md) is the canonical ownership/evidence ledger.
