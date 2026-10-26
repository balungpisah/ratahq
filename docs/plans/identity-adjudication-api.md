# Identity adjudication API — design proposal

Date: 2026-10-26. Status: **approved 2026-10-26 for Phase A only**, with a separate
adjudicator principal (decision 1, proposed option) and Phase A scope (decision 2, proposed
option). Phases B and C are not authorized. No deployment is authorized.

## Problem

`engine/ratahq-identity` implements the identity card's adjudication surface in process:
resolution cases, merge, erroneous-merge split, compromise and recovery, binding transitions.
No production path reaches any of it. The service calls only the provisioning chain
(`provision_identity_membership`, `service.rs:456`) and `transition_identity_membership`
(`service.rs:573`), and those only from the offline CLI, the seed and tests. No HTTP route
reaches the register. Consequences today:

- A case can be opened only by the `QuarantinePossibleDuplicate` create-or-bind branch, which
  the service never takes. Nothing closes a case except a merge.
- A compromised person cannot be frozen, and a recovery cannot be completed, by anyone.
- `readiness-evidence/identity-lifecycle/evidence.json` already records identity as not
  `integrated` for this reason.

The dead-code cleanup of 2026-10-26 (`7ae4002`) made `open_resolution_case` and
`close_resolution_case` `#[cfg(test)]` because their last production caller was a test seam.
This plan restores them through a real, authorized path.

## Binding constraints

From the knowledge bundle (cite, do not paraphrase into code):

- `knowledge/governance/decision-rights.md:76` and
  `knowledge/architecture/identity-context-and-external-account-binding.md:35`: a separately
  accountable adjudicator authorizes merge and split. Applications, tenant admins, support and
  operators have **no** merge/split authority. Emergency power may only quarantine or narrow.
- `knowledge/architecture/authentication-session-and-recovery.md:70,80-84`: merge/split,
  recovery and duplicate adjudication need step-up authentication; merge/split also need
  independent approval. Recovery never reactivates a membership or resolves a case.
- `knowledge/evidence/dispute-due-process.md`: notice, response, evidence access, deadlines,
  appeal; "unresolved" is an honest terminal state.
- `knowledge/architecture/canonical-person-continuity-control-and-data-disposition.md:79-97`:
  the full case lifecycle (opened → investigating → resolution-proposed → … → closed) is richer
  than the code's open/close.

The current management tier cannot satisfy these. Its only principal is a tenant-bound
workload client holding `management-onboard` (`ratahq-service consumer.rs:69`). There is no
human operator identity, no role, and no step-up.

## Proposal

### 1. A distinct adjudicator principal

Add a scope `identity-adjudication`, granted only to a separately registered workload client
(the adjudicator client). `management-onboard` must never imply it, and the onboarding flow must
refuse to grant it. Every adjudication write records the adjudicator client id, the service
`OperatorPrincipal`, and a mandatory `reason_class`. The service maps this principal to
`IdentityActorRole::IdentityAdjudicator` through `bootstrap.grant(...)`. The role is never
accepted from the request.

Step-up and human identity are out of reach until an operator identity layer exists. Until
then, this API is a **development and pilot surface only**. The readiness evidence must keep
saying so.

### 2. Operations, in phases

| Phase | Operation | Register call | Why this phase |
| --- | --- | --- | --- |
| A | Open case (`suspected-duplicate` or `contested`) | `open_resolution_case` | Narrowing only; reversible |
| A | Close case (dismiss or settle) | `close_resolution_case` | Pairs with open; the only exit besides merge |
| A | Canonicalize a provisional person | `canonicalize_person` | Already production-reachable via provisioning; expose for review |
| B | Record compromise | `record_compromise` | Emergency narrowing (suspend + quarantine) |
| B | Complete recovery | `complete_recovery` | Restores control with new binding epochs |
| C | Merge persons | `merge_persons` | Needs dual control (two distinct adjudicator approvals); separate design |
| C | Split erroneous merge | `split_merge` | Same as merge |

Out of scope, each needs end-subject authentication that does not exist yet:
`begin_recovery`, `leave_application`, `close_departure`, `link_binding`, `unlink_binding`,
and subject-initiated binding transitions.

Defect to fix alongside, in Phase A: `register_provider_adapter` (`register.rs:977`) and
`advance_provider_namespace_version` (`register.rs:1005`) write **no** journal event. Every
other privileged register command does. Add events before any of them gains a caller.

### 3. Routes (Phase A and B)

All under `/api/v1/management/identity/` (`check-surface.sh` forbids `operator` in route
names). Each POST takes exactly one `Idempotency-Key` header, a `deny_unknown_fields` body
with `reason_class` and `created_at_unix_seconds`, and returns the canonical operation
envelope. Each runs through `run_consumer_operation`, so exact replay returns 200 and a
different fingerprint returns `409 idempotency-conflict`.

| Method | Path |
| --- | --- |
| POST | `management/identity/persons/{subject}/resolution-cases` (body: `case`, `decision`) |
| POST | `management/identity/persons/{subject}/resolution-cases/{case}/close` |
| POST | `management/identity/persons/{subject}/canonicalize` |
| POST | `management/identity/persons/{subject}/compromise` |
| POST | `management/identity/persons/{subject}/recovery/complete` |
| GET | `management/identity/persons/{subject}` (disposition, control, uncertainty, open case) |

`{subject}` is the canonical SubjectId. It must never be derived from, or accepted as, a
consumer membership handle; consumers keep seeing handles only.

### 4. Errors

Today every `IdentityError` collapses to an opaque `422 request-refused`
(`ratahq-api consumer.rs:2154`). Add explicit codes to `CONSUMER_PROBLEM_CODES` and
`problem-types.json`: `identity-subject-unknown` (404), `identity-case-already-open` (409),
`identity-case-absent` (409), `identity-transition-refused` (422),
`identity-authority-insufficient` (403). Unlisted identity errors stay `request-refused`.

### 5. Contract, gates and console

- OpenAPI paths and schemas, `problem-types.json`, fixtures, and regenerated
  `api/production-consumer-v1/SHA256SUMS`.
- `scripts/production-consumer/check-surface.sh` `expected_methods`;
  `scripts/development/check-edge-route-contract.py` must show the edge denies the new routes
  (management stays tunnel-only).
- Business-history entries for every adjudication write.
- Shell `/operator` console: a later step (client method, handler, UI). Not part of Phase A.

## Verification

Per phase: unit tests in identity and service; HTTP tests in `ratahq-api` for auth (the
`management-onboard` scope is refused), idempotent replay, conflict, each problem code and the
journal event; the PostgreSQL parity suite; `scripts/verify.sh`;
`scripts/readiness/identity_lifecycle.sh`. Remove `#[cfg(test)]` from the two case methods
and `ResolutionCaseAbsent` in Phase A.

## Decisions needed from the owner

1. **Principal model.** A separate adjudicator client and scope (proposed), or reuse
   `management-onboard` (simpler, but it contradicts `decision-rights.md`).
2. **Scope of the first build.** Phase A only (proposed), or Phases A and B together. Phase C
   stays a separate design either way.

## Phase B and C design — 2026-10-26

Status: **approved 2026-10-26** by the owner ("list all phases … then do it").

### Phase B: record compromise

- Route: `POST management/identity/persons/{subject}/compromise` with `reason_class`, under the
  `identity-adjudication` scope and the same idempotency rules as Phase A.
- Calls `record_compromise` (narrowing only: control → `compromised`, every membership
  suspended, every binding quarantined). One adjudicator suffices: emergency power may fence
  or narrow (`knowledge/governance/decision-rights.md:45`).
- `complete_recovery` is **not** exposed. Recovery must start with the subject's own recovery
  ceremony (`begin_recovery`, SubjectController), and support staff may not both investigate and
  approve a recovery (`knowledge/architecture/authentication-session-and-recovery.md`, Recovery
  contract). Without subject authentication a compromised person stays fenced; that is the
  fail-closed outcome. Both recovery steps move to the subject-authentication backlog.
- Also: case ids are checked against the subject id as whole `-`/`_`/`.`/`:` separated tokens,
  not as a substring, so short subject ids do not refuse harmless case ids.

### Phase C: merge and split under dual control

Merge and split need independent identity authority; step-up alone is insufficient. The design
is propose-then-approve by two distinct adjudicators:

- Startup config may install **several** adjudicator clients (each its own key, epoch and
  lifecycle, reconciled as in Phase A). Two adjudicators are the minimum for Phase C routes to
  succeed; with one, proposals can be made but never approved.
- `POST management/identity/merge-proposals` (body: `case`, `continuing`, `duplicate`,
  `rebind`, `reason_class`) and `POST management/identity/split-proposals` (body: `case`,
  `merge_case`, `assignments`, `reason_class`) record a pending proposal with a frozen payload
  digest, the proposer client id and an expiry. Nothing in the register changes.
- `POST …/{proposal_id}/approve` by a **different** adjudicator client applies the exact frozen
  payload through `merge_persons` / `split_merge`. Self-approval, approval after expiry,
  approval of a payload whose preconditions changed, and a second approval are refused.
- `POST …/{proposal_id}/withdraw` (proposer) and `…/refuse` (any other adjudicator) end a
  proposal without effect. `GET …/{proposal_id}` reads it.
- Journal and history record proposer, approver, both reasons and the case id; no canonical
  subject id appears in tenant management history.
- New problem codes as needed (for example `identity-proposal-self-approval`,
  `identity-proposal-expired`, `identity-proposal-closed`).

### Operator console

`/operator` gains an identity section that calls the adjudication routes. It needs its own
adjudicator credential file in the shell, separate from the management credential; without one,
the section is absent (404), like the operator role today.

### Still blocked (needs end-subject authentication)

`begin_recovery`, `complete_recovery`, `leave_application`, `close_departure`, `link_binding`,
`unlink_binding` and subject-initiated binding transitions.
