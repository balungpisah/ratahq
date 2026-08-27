---
type: Contract
title: Operation receipt and effect lifecycle
description: One authoritative Operation aggregate resolves idempotency, commit ambiguity, effect knowledge, final outcome, batch composition, cancellation and retention for every mutating application command.
tags:
  - architecture
  - operations
  - idempotency
  - lifecycle
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Operation receipt and effect lifecycle

Every mutating application command creates or resolves exactly one canonical **`Operation` aggregate**. The **Application command, query, and event module** is its sole owner. The target domain module remains the sole owner of the requested domain effect; it does not keep a rival idempotency receipt or protocol-status machine. One declared authoritative-command transaction atomically binds the Operation transition to the target aggregate transition, lifecycle record, invalidation/audit obligations and outbox records. A protocol handler, worker, queue, HTTP response, polling resource, SDK future, batch summary, trace or delivery attempt may observe or project an Operation, but cannot advance or reinterpret it.

This separates two exact statements:

- the Operation owner says which command was accepted, which semantic fingerprint it carried, what phase and effect knowledge are current, and what final result is durable; and
- the target owner says what domain state changed at which revision under which authority.

Neither can manufacture the other's fact. Their commit link makes disagreement detectable and release-blocking.

## Identity, scope and ownership

`OperationId` is opaque, never reassigned and stable across every retry of one intended command. Before the first commit attempt, the caller either supplies an allowed idempotency key or receives the operation coordinate durably enough to reuse it. The aggregate records:

- `OperationId`, major API line, operation kind/schema version, owner version and created/accepted/terminal times;
- authenticated caller, registered `ClientId`, `ApplicationId`, canonical owning `TenantId`, environment, and target aggregate type/identity when disclosure permits;
- the caller idempotency key, normalization version and complete **semantic fingerprint** over every meaning-bearing field, including subject, actor, resource, purpose, recipient, proposition, authority, requested effect, preconditions, effective time and payload version;
- phase, effect knowledge, final outcome, retryability, safe reason, challenge/contest/remedy route, expected/current target revision and authority/policy epochs;
- the database transaction/commit coordinate available to the adapter, target aggregate revision and causal-record identities after commit, without treating a PostgreSQL transaction ID or timestamp as global semantic order;
- parent/child and item coordinates for a batch, causation, supersession and cancellation requests; and
- retention class, retry/key horizon, protected-result reference, erasure disposition and non-reusable tombstone.

The exact uniqueness scope is `(ClientId, ApplicationId, owning TenantId, major API line, operation kind, idempotency-key)`. Every coordinate comes from authenticated registry resolution; no caller-supplied tenant or generic opaque "operation scope" may weaken it. A same-scope retry with the same normalization version and fingerprint resolves the existing Operation and returns its current or original terminal result. Reuse with different meaning is a terminal-safe `idempotency-conflict` refusal and never executes the new meaning. A different key denotes a different requested operation and must still pass domain semantic-duplicate rules.

## One normative state model

The aggregate has three orthogonal fields. They are the normative state; convenient transport labels are derived later.

### Phase

| Phase | Meaning | Allowed next phase |
| --- | --- | --- |
| `registered` | Identity/fingerprint are durable; no domain evaluation or effect has begun. | `evaluating`, `terminal` |
| `evaluating` | Current authentication, authority, flow, lifecycle, schema and domain preconditions are being evaluated. | `effect-commit-pending`, `terminal` |
| `effect-commit-pending` | The authoritative transaction may have been sent; rollback is no longer knowable from client cancellation or transport loss. A proven pre-commit serialization abort may retry in this phase with the same identity/cut. | `effect-commit-pending`, `effect-committed`, `reconciling`, or `terminal` only after positive no-commit proof |
| `effect-committed` | The domain transition and Operation commit link are durable. This is the irreversible authoritative-effect boundary. | `post-effect`, `terminal` |
| `post-effect` | Required causal, invalidation or external-effect obligations remain; the authoritative domain effect is already committed. | `terminal` |
| `reconciling` | Commit or external-effect knowledge is incomplete and protected from duplicate attempt. | `effect-committed`, `post-effect`, `terminal` |
| `terminal` | Final outcome is immutable except for a separately authorized correction record; no work may silently resume. | none |

### Effect knowledge

`effect_knowledge` is exactly one of:

- `not-attempted` — the authoritative commit boundary has not been entered;
- `not-committed` — rollback or rejection before commit is positively established;
- `commit-in-flight` — the commit boundary has been entered and outcome is not yet known;
- `committed(target-revision, causal-records, commit-coordinate)` — the authoritative domain effect is durable;
- `external-effect-unknown(effect-id)` — the authoritative effect is committed but one declared downstream effect cannot yet be established; or
- `indeterminate(recovery-reference)` — the authority needed to settle commit knowledge is under fenced recovery.

`commit-in-flight`, `external-effect-unknown`, and `indeterminate` are not failures, success, or permission to repeat. Reconciliation uses the same Operation identity. A worker or API timeout cannot write `not-committed`.

### Final outcome

Only `terminal` has a `final_outcome`:

- `succeeded(effect=committed)`;
- `rejected-before-effect(reason)` for a known policy, authority, validation or lifecycle refusal;
- `failed(effect=not-committed|committed|indeterminate, reason, remedy)`;
- `cancelled-before-effect`;
- `superseded-before-effect(successor-operation)`; or
- `expired-before-effect`.

There is no `cancelled-after-effect`, `rejected-after-effect`, or unqualified `failed`. A post-commit failure records `failed(effect=committed, ...)`; an unresolved commit can be terminal only under an approved retention/recovery disposition as `failed(effect=indeterminate, ...)`, with duplicate execution still prohibited and a remedy route retained. A correction, compensation, revocation or recall attempt is a new authorized Operation causally linked to the original, never a rewrite of its final outcome.

### Valid combination table

All combinations not listed are invalid and must fail storage constraints and model tests.

| Phase | Permitted effect knowledge | Permitted final outcome |
| --- | --- | --- |
| `registered` | `not-attempted` | none |
| `evaluating` | `not-attempted` or positively `not-committed` | none |
| `effect-commit-pending` | `commit-in-flight` or positively `not-committed` after a retryable abort | none |
| `effect-committed` | `committed(...)` | none |
| `post-effect` | `committed(...)` or `external-effect-unknown(...)` | none |
| `reconciling` | `commit-in-flight`, `indeterminate(...)`, `committed(...)`, or `external-effect-unknown(...)` | none |
| `terminal` | `committed(...)` | `succeeded` or `failed(effect=committed, ...)` |
| `terminal` | `not-attempted` or `not-committed` | `rejected-before-effect`, `failed(effect=not-committed, ...)`, `cancelled-before-effect`, `superseded-before-effect`, or `expired-before-effect` |
| `terminal` | `indeterminate(...)` | only `failed(effect=indeterminate, ...)` under the fenced disposition described above |

## Transition invariants

1. `registered -> terminal` is allowed only for rejection, failure, cancellation, supersession or expiry before effect.
2. Entry to `effect-commit-pending` atomically records the exact target, preconditions, fingerprint and authority cut that may commit.
3. A retry after a proven pre-commit abort remains in `effect-commit-pending`, retains the same Operation/fingerprint and revalidates the complete authority/precondition cut; an uncertain attempt enters `reconciling` instead of moving backward.
4. `effect-committed` requires the target owner revision and causal records from the same transaction. Missing or conflicting links fence both status and serving.
5. Once effect knowledge is `committed`, it never returns to a pre-effect phase and cancellation cannot create a cancelled outcome.
6. Required revocation, invalidation, audit, rights, security and lifecycle-notice work cannot be cancelled or suppressed by expiry; optional work may stop and is recorded separately.
7. Every transition is compare-and-set, append-addressable, authorized, audit-accepted and idempotent. No last-write-wins status update exists.

## Transport and query projections

The canonical operation resource exposes `phase`, `effect_knowledge`, `final_outcome`, revision, retryability, safe reason/remedy and observation token directly. If a transport needs a compact `status`, it applies this total projection and carries the canonical fields beside it:

| Canonical state | Compact status | HTTP command response | Polling meaning |
| --- | --- | --- | --- |
| `registered`, `evaluating` | `running` | `202` with Operation location, unless a terminal result completed synchronously | Work is active; no effect claim. |
| `effect-commit-pending`, `reconciling` with commit uncertainty | `outcome-unknown` | `202`; never `4xx` rollback or retry-with-new-key guidance | Resolve this Operation; do not repeat semantic effect. |
| `effect-committed`, `post-effect` | `effect-committed` | `202` when obligations remain; a synchronous domain representation may use its specified success code | The authoritative effect occurred; downstream completion is separate. |
| `terminal/succeeded` | `succeeded` | Command-specific success code or `200` on status query | Original typed result and effect reference. |
| `terminal/rejected-before-effect` | `rejected` | Typed `4xx` only when the command request is synchronously known not to have effected state | Known no effect; reason and contest/challenge route. |
| `terminal/failed(effect=...)` | `failed` | Typed `5xx`/problem response only with explicit effect knowledge | Never infer rollback from the word failed. |
| `terminal/cancelled-before-effect` | `cancelled` | `200/202` cancellation response, then status resource | Known no effect. |
| `terminal/superseded-before-effect` | `superseded` | `200/202` with successor coordinate | Follow successor; known no original effect. |
| `terminal/expired-before-effect` | `expired` | Status response | Known no effect. |

`accepted`, `blocked`, and `partially-complete` are not independent Operation states. Acceptance is the existence of the durable aggregate; a challenge/dependency/rate condition is an annotation on its current phase; partial completion is only a batch projection. Transport delivery of a response is an observation linked to the Operation and does not change its result. Webhook subscription/delivery attempts have their own delivery aggregate and may reference an Operation without becoming its authority.

## Batches and item outcomes

A batch declares one of two modes before admission:

- **Atomic batch:** one Operation owns one target-domain transaction. Every item has a stable submitted index and derived validation/result entry, but no item can commit independently. The batch succeeds only when the one authoritative effect commits; otherwise every item states its exact no-effect/refusal status.
- **Independent-item batch:** one parent coordination Operation owns only membership, ordering, admission and the summary. Every submitted item has exactly one child Operation with a stable caller item key and its own fingerprint, lifecycle and effect. Omitted, duplicated, denied, challenged or unavailable items remain represented. The parent summary is a pure function of the complete child set: `running` while any child is nonterminal; `succeeded` only when all succeed; `failed` when all terminal and none remain unknown but at least one fails/rejects; `partially-complete` only when all known children are terminal and their terminal outcomes differ; and `outcome-unknown` while any child effect is unknown.

A parent cannot cancel, overwrite or manufacture a child's post-effect state. Retrying a batch resolves each stable item coordinate; reordering, omission or changed item semantics conflicts rather than rebinding an old child.

## Cancellation, supersession and irreversible effects

Cancellation is a command against the Operation revision, not a socket disconnect. It may produce `cancelled-before-effect` only while effect knowledge is `not-attempted` or positively `not-committed`. At or after `effect-commit-pending`, cancellation records `cancellation-requested`; the owner first resolves the commit. If committed, required post-effect obligations continue and the result cannot say cancelled. Supersession and expiry obey the same boundary.

`cancellation-requested` is the sole canonical cancellation annotation. It records request identity, requested time, observed Operation revision, requester authority and disposition (`pending-resolution`, `stopped-optional-work`, `effect-already-committed`, or `refused`). It is never a phase, `effect_knowledge`, `final_outcome` or compact `status`; phrases such as “cancellation requested after effect” are prose descriptions of this annotation with committed effect knowledge, not additional writable values.

The irreversible boundary for an authoritative command is the database commit that changes the target aggregate and Operation link together. An external handoff has its own effect identity and irreversibility evidence. Neither successful enqueue nor an HTTP response proves external observation; unknown external effect remains explicit.

## Retention, erasure and restore

Protected command/result bodies have independent purpose-bound retention. Erasure may remove or cryptographically destroy them while preserving the minimum non-reconstructive Operation tombstone needed to prevent duplicate effect and false rollback: Operation scope, keyed idempotency collision marker, normalization version, non-reconstructive fingerprint marker where safe, terminal/effect disposition, target revision/causal coordinates where lawful, coarse time/retention class and remedy reference. The tombstone cannot retain reconstructable content, a searchable human profile or a cross-application correlator.

An Operation is never deleted while its retry horizon, unknown-effect reconciliation, required lifecycle/control notice, contest, legal duty or non-resurrection dependency remains open. Restore quarantines Operations until target revisions, commit links, idempotency coordinates and later revocation/erasure evidence reconcile. An older `registered` or positive result cannot overwrite a later terminal/tombstone state.

## Required verification

- model/property tests enumerate every legal transition and reject impossible combinations, especially committed-plus-cancelled, terminal-plus-running, unqualified failure and phase rollback;
- fault injection before, during and after commit proves stable-key resolution without duplicate domain mutation;
- transaction tests prove Operation, domain revision, causal/invalidation/audit obligations and outbox commit together or not at all;
- concurrency tests cover same-key/same-fingerprint retry, same-key/different-fingerprint conflict, cancellation/commit races and supersession races;
- batch fixtures prove no item disappears and parent summaries exactly equal child outcomes;
- restore/erasure fixtures prove non-reconstruction, no duplicate mutation and no resurrection; and
- adapter conformance proves HTTP, polling, SDK and worker labels are exact projections of the canonical fields.

## Release-blocking failures

Release is blocked by a protocol operation record and domain idempotency record that can disagree; any second writable status vocabulary; a `failed` result without effect knowledge; retry under a new key after timeout; cancellation manufactured after commit; a status derived from queue or HTTP state; a parent batch that hides a child; a missing atomic target-revision/causal link; indefinite ambiguity without fenced reconciliation and remedy; or erasure that either permits duplicate execution or retains reconstructable protected content.
