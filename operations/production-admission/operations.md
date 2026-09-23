# Production admission operations agreement

Status: **template — NOT production-admission evidence**. This agreement turns the Group 2
requirements into records that accountable humans must complete, approve, exercise, and retain.
`role-roster.json.example` is deliberately unassigned. **A template, an `UNASSIGNED` value, a
missing alternate, an unaccepted rota, an unprovisioned channel, or absent drill evidence does
not satisfy production admission.** Admission remains refused until every required assignment is
named, accepted, current, supported by retained evidence, and bound to the exact environment and release.

The active `owner-delegated-ai` admission policy in `governance.md` permits AI review of these
records and final release approval. External reviewers, signatures, custody organizations, and
witnesses are optional. Actual operators and their acceptance, access, paging and custody evidence
are still required. Internal operational dual control below protects secret handling; it does not
require recruiting external organizations or giving an AI agent custody of secrets.

This agreement inherits the runtime, redaction, idempotency, recovery, and rollback constraints in
`operations/production-consumer-v1.md`. Never put credentials, private keys, bearer tokens, client
assertions, database URLs, custody/bootstrap content, request bodies, or other secret values in an
incident, inventory, ticket, chat, or evidence packet. Record secret identifiers, versions, hashes
where safe, and custody-system references instead.

## 1. Controlled roster and acceptance

Copy `role-roster.json.example` into the governed operations system (not this repository), replace
every `UNASSIGNED`, and collect timestamped acceptance from each primary and alternate. The
Operations Owner owns roster completeness and weekly validation; the Release Approver verifies it
before each admission. No person may approve their own access, break-glass use, or key transfer.
Evidence and release approval may be reviewed by the owner's delegated AI agent. Alternates have
the same competence and access readiness as primaries but act only when
the primary hands off or is unavailable.

| Role | Accountable duty | Required alternate |
|---|---|---|
| Operations Owner | rota, runbook, drills, records, and corrective actions | Deputy Operations Owner |
| Primary On-call | acknowledge alerts, triage, open the private incident channel | Secondary On-call |
| Incident Commander (IC) | severity, objectives, assignments, cadence, escalation, close | Deputy IC |
| Technical Lead | diagnosis, containment, rollback/recovery proposals, reconciliation | Deputy Technical Lead |
| Communications Lead | internal updates and approved public status messages | Deputy Communications Lead |
| Scribe | immutable timeline, decisions, evidence references, action log | Deputy Scribe |
| Access Owner | access inventory, least privilege, reviews and revocation | Deputy Access Owner |
| Secret Custodian A | one side of dual-controlled secret/key acts | Alternate Custodian A |
| Secret Custodian B | independent second side; never shares Custodian A's account | Alternate Custodian B |
| Security/Privacy Lead | exposure assessment, regulatory/customer escalation | Deputy Security/Privacy Lead |
| Release Approver | delegated AI reviewer or optional external reviewer; verifies evidence and admits/refuses release | Named replacement reviewer |

Role combinations are forbidden where they defeat dual control or independent approval. Custodian
A and B, and the requester and approver of secret/access operations, must be different people
using individual identities. When a witness participates, they must be distinct from the executor.
The release AI reviewer may share the owner's workspace; it must disclose common control.
The IC may delegate work but remains accountable.

## 2. On-call rota, escalation, and handoff

The governed rota records timezone, coverage window, primary, secondary, escalation contacts,
effective/expiry timestamps, and acceptance references. It provides continuous coverage for the
declared service hours; uncovered time is an admission blocker. The paging service, private
incident channel, and public status channel are the exact provisioned identifiers in the roster,
not example names.

### Severity and timers

Timers start at the earliest alert, report, or detection timestamp and use a monotonic incident
timer where possible. Missing a timer automatically escalates to the next contact and Operations
Owner; it never silently resets.

| Severity | Definition | Page acknowledgement | IC assigned / private channel | Containment target | Update cadence | Public status |
|---|---|---:|---:|---:|---:|---|
| SEV-1 Critical | confirmed/suspected key exposure, cross-tenant disclosure, authority corruption, widespread outage, unreconciled consequential writes, or material integrity loss | 5 min | 10 min | 30 min | every 30 min | initial update within 15 min when user impact is suspected or confirmed |
| SEV-2 Major | material degradation, repeated 5xx/readiness loss, security control failure without known exposure, or bounded customer impact | 10 min | 20 min | 60 min | every 60 min | within 30 min of confirmed user impact |
| SEV-3 Minor | limited degradation with workaround and no security/integrity impact | 30 min | 60 min if not resolved | 4 h | every 2 h | Communications Lead decides; record rationale |
| SEV-4 Advisory | no current impact; investigation or maintenance follow-up | 1 business day | as needed | planned | daily while open | normally none; record rationale |

Any responder may raise severity. Only the IC, with Security/Privacy Lead concurrence for a
security event, may lower it; the timeline records reason and time. If acknowledgement fails,
page secondary immediately, then Operations Owner after 5 more minutes, then Release Approver
after another 5. For SEV-1, engage Security/Privacy Lead and Communications Lead immediately.
External legal/regulatory or provider escalation follows the roster's governed references.

At shift change or responder replacement, outgoing and incoming holders conduct a synchronous
handoff and record: active incidents and severity; customer/tenant impact without sensitive data;
current objective; actions completed/in flight; durable operation and evidence references;
authority, readiness, database, clock, and ingress state; next deadline; hazards; and explicit
acceptance timestamp. Until acceptance, the outgoing holder remains accountable. If unreachable,
the Operations Owner records forced handoff and pages the alternate. IC transfer additionally
requires a timeline announcement and verbal read-back; channels and incident IDs do not change.

## 3. Incident command and communications

The first responder opens an incident record and the access-controlled private incident channel,
assigns a provisional severity and pages the IC. The IC assigns Technical Lead, Communications
Lead, Scribe, and Security/Privacy Lead as applicable. The private channel contains only operational
coordination and redacted references; evidence belongs in the governed record store. Membership is
least-privilege, logged, reviewed after closure, and revoked when no longer needed.

Only the Communications Lead (or alternate) may publish to the public status channel, after IC
approval and Security/Privacy review for security/privacy incidents. Public updates state observed
impact, start time, scope, mitigation, and next update time; they never speculate, attribute blame,
identify tenants, or expose protected data. Correction and resolution posts preserve prior posts.

The Scribe records: incident ID; detection source/time; severity history; role assignments and
handoffs; private/public channel references; acknowledgements and timer breaches; redacted facts;
decisions and approvers; commands/change tickets; image/config/schema and safe digest references;
containment, abort, rollback and reconciliation outcomes; status messages; recovery validation;
and follow-up owners/dates. Closure requires IC and Operations Owner approval, resolved or accepted
follow-ups, and a final public update when one was opened.

For any ambiguous write, broken connection, `SIGKILL`, poison, or interrupted change, stop new
readiness/ingress as needed and retry/read only through the same fully scoped idempotency key.
Never infer rollback, delete an operation, edit PostgreSQL rows, down-migrate, or select a convenient
sealed revision. Reconcile every admitted request against its durable operation result before
declaring recovery. Preserve the failed database and evidence. Roll back an image only when the old
binary explicitly supports installed schema/config/sealed-state revisions; otherwise restore a
verified backup into a new isolated database and repeat admission. The IC records the abort point,
last known good state, exact rollback target, approvals, validation, unresolved operations, and
customer follow-up.

## 4. Access inventory and review

The Access Owner maintains one row per human or workload grant:

`grant_id, environment, system/resource, identity_type, subject, accountable_owner, approver,
role/permissions, business_purpose, authentication/MFA, granted_at, last_used_at, reviewed_at,
review_due_at, expires_at, revocation_reference, evidence_reference, status`.

Use individual identities; prohibit shared accounts. Separate migration/runtime database roles and
deny runtime ownership, superuser, `CREATEDB`, `CREATEROLE`, replication, bypass-RLS, schema create,
and migration-ledger mutation. Inventory deployment, registry/signing, Kubernetes, database,
observability/paging, backup/restore, status publishing, identity provider, secret/custody systems,
DNS/TLS, and evidence storage. The Access Owner reviews privileged grants monthly and all other
grants quarterly with each resource owner. Also review within 24 hours of departure/role change,
suspected compromise, break-glass use, incident finding, provider/control change, or unexplained
access; review before every admission. Unjustified, stale, unreviewed, orphaned, expired, or shared
access is revoked immediately and reconciled against provider logs. Record reviewer, decision,
changes, sampled logs, revocation proof, exceptions and exception expiry. Exceptions need Access
Owner plus Security/Privacy Lead approval and may not bypass dual control.

## 5. Secret inventory, rotation, and revocation

Secret values never enter the inventory. Record:

`secret_id, environment, purpose, system, classification, non-secret version/key_id, owner,
custodian_A, custodian_B, storage/delivery mechanism, consumers, created_at, activated_at,
rotate_by, expires_at, last_rotated_at, revocation_method, recovery/backup policy reference,
evidence_reference, status`.

Include database credentials, TLS/DNS authority, registry/signing material, paging/status tokens,
backup keys, consumer credentials, custody bundle identifiers, handle/session/domain keys, and
management bootstrap/manager authority. Rotation intervals are explicitly assigned in the governed
inventory; no blank or indefinite interval is accepted. Rotate before expiry and immediately after
suspected disclosure, custodian/access change, failed integrity check, unauthorized use, provider
notice, or incident finding. Monthly, the Secret Custodians review due dates, access logs, consumers,
and revocation capability; the Security/Privacy Lead witnesses quarterly inventory reconciliation.

Every supported rotation uses a change ticket, dual approval, fresh independently generated
material, staged consumer update, activation validation, old-version revocation, negative proof that
the old credential refuses, and inventory/evidence update. Abort on identity/digest mismatch,
missing approver, unsafe logging, failed validation, unknown consumers, or unsupported transition.
Contain impact, restore the last verified configuration only when semantically supported, and
reconcile all consumers and durable operations. Never extend tokens, replace mounted signing
material under a running process, edit sealed rows, or call containment a completed revocation.

## 6. Break-glass procedure

Break-glass is for an active SEV-1/SEV-2 when ordinary access cannot meet containment/recovery
timers; it is never convenience, admission evidence, or a substitute for supported authority
transitions. A requester records incident, scope, reason, commands/actions intended, and duration.
Two people—IC plus Access Owner or Security/Privacy Lead—approve; neither may be the requester.
Custodian A and B jointly release the time-bounded individual capability. The Scribe records access
without its value and monitors use. Scope is minimum necessary, read-only where possible, expires in
60 minutes, and renewal requires a new dual approval.

Abort and revoke immediately on scope drift, identity mismatch, audit failure, unexpected output,
or loss of a controller. On completion/abort: revoke and verify denial, rotate any exposed dependent
secret, reconcile provider/audit/database/durable-operation logs, restore intended access state,
attach approvals and timestamps, and review within 1 business day. Security/Privacy Lead and Access
Owner close the record; unresolved effects keep the incident and admission open.

## 7. Bootstrap and manager-key transfer ceremony

The management bootstrap and manager/private authority are protected artifacts, not files to send
through chat, tickets, email, source control, logs, or incident records. The source custodian,
destination Custodian A and B, approving Security/Privacy Lead, and executor must be assigned and
distinct where their operational duties conflict. An external witness is optional under v2;
record `not-witnessed` if absent. The approval binds environment,
purpose, artifact/key ID and safe digest, source/destination custody systems, validity window,
consumer set, transfer method, activation plan, revocation plan, and rollback/reconciliation plan.

1. **Preflight:** verify identities, approvals, recipient hardware/system attestation, encrypted
   authenticated transport, inventory, safe digests, backup policy, maintenance/ingress state, and
   an implementation-supported sealed-state transition. Take no action if any check is absent.
2. **Transfer under dual control:** executor initiates while both custodians observe (and any optional witness);
   destination verifies identity, byte integrity/digest, permissions and custody receipt without
   exposing content. No single person can export, decrypt, activate, or destroy it.
3. **Activate and prove:** follow the supported transition, verify readiness and intended manager
   operation, then prove old manager authentication/authority refuses. Record only identifiers,
   safe digests, timestamps, receipts, typed outcomes, and individual approvals.
4. **Reconcile:** compare source/destination inventory, custody and access logs, approved consumers,
   epochs, durable operation results, backups, and revocation state. Revoke source access and remove
   temporary copies using the custody system's recorded destruction process.
5. **Abort/rollback:** on mismatch, timeout, loss of dual control, unsupported transition, partial
   activation, or validation failure, withdraw ingress/readiness as needed, quarantine both versions,
   revoke temporary access, preserve evidence, and reconcile authority/operations. Restore the prior
   authority only if the implementation explicitly supports it and no irreversible transition
   occurred; otherwise remain unavailable and escalate. Never edit sealed state or mount-replace keys.

The runtime candidate does **not** itself establish operational custody or a repository-supported
custody/management-bootstrap rotation. If a supported transition and reviewed ceremony are
not available, the mandatory outcome is abort and refusal of release.

## 8. Drills, evidence, retention, and expiry

Run paging/escalation and IC/handoff drills quarterly; private/public communications and redaction
drills quarterly; access revocation and break-glass drills semiannually; secret rotation and
bootstrap/manager-key transfer tabletop drills quarterly and witnessed technical rehearsals at
least annually; encrypted backup restore/reconciliation drills at least quarterly. Run an extra
drill after material topology, provider, authority, runbook, role, or incident-learning change.
Drills must exercise alternates and include timer results, injected failures, abort/rollback and
reconciliation. A tabletop or template is not evidence of a technical rehearsal.

Store rosters/acceptances, rota exports, channel/access proofs, inventories and reviews, approvals,
incident timelines/status posts, custody receipts, transfer/rotation/break-glass logs, drill results,
reconciliation reports, revocation/destruction proofs, and corrective-action closure in the
governed immutable evidence store. Default retention is 24 months or the longer legal, contractual,
security, backup, or incident hold; access records and key-ceremony evidence are retained for the
credential/key lifetime plus 24 months. Record the governing policy and deletion date. Evidence is
access-controlled, tamper-evident, encrypted, redactable without destroying the original under hold,
and quarterly sampled by the Operations Owner and Security/Privacy Lead. Never retain prohibited
secret material merely as evidence.

This agreement and roster expire 90 days after approval and are reapproved before each production
admission. Immediate review is triggered by a role/alternate/channel change, missed page or timer,
failed drill, incident, access or secret compromise, authority transfer/rotation, material runtime
or infrastructure change, policy/regulatory change, evidence-control failure, or discovered roster/
inventory drift. Expiry, overdue review/action, failed reconciliation, absent acceptance, or any
`UNASSIGNED` field automatically withdraws operational readiness and blocks admission.

### Required evidence record header

Every operational act records: unique ID/type; environment; exact release/image/config safe digests
when applicable; start/end UTC timestamps; requester, executor, accountable owner, approver(s),
witness and alternates used; ticket/incident/channel references; scope; prechecks; actions and typed
results; timer measurements; abort/rollback decision; reconciliation method/result; redactions;
attachments and tamper-evident hashes; exceptions/expiry; follow-ups/owners/dates; and closure
review records. V2 permits disclosed AI closure review; external signatures are optional. Empty,
expired, unverifiable, or repository-authored example records are not evidence.
