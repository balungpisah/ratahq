---
type: Lifecycle Model
title: Canonical person continuity, control, identity cases, and data disposition
description: Identity separates the permanent human continuity root from current controller risk, duplicate adjudication, and field-level retention so erasure never becomes an authority state.
tags:
  - architecture
  - identity
  - control
  - erasure
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Canonical person continuity, control, identity cases, and data disposition

One non-reassigned `SubjectId` denotes one actual human. That durable referent is not a login status, participation state, controller credential, duplicate suspicion, retention decision, or container of data that must remain readable forever. Identity is the singular storage and transition owner of four orthogonal authoritative facts:

1. `PersonContinuityRoot` says which permanent internal identifier currently denotes the human;
2. `PersonControlRisk` and its `ControllerGrant` lineage say whether a controller may exercise each class of current human authority;
3. `IdentityResolutionCase` records suspected duplicate, merge, erroneous-merge split, and related adjudication without turning suspicion into person state; and
4. `PersonDataDisposition` determines whether each protected field/object class is retained, restricted, minimized, or erased.

These facts share an Identity owner and causal transaction boundary where required, but they are not one enum. Exit and return change [participation epochs](participation-epoch-lifecycle.md), not the continuity root or data disposition. Erasing payload does not suspend or authorize control. Recovering control does not reconstruct erased payload. A duplicate case can narrow effects without becoming evidence of character or trustworthiness.

## Person continuity root

`PersonContinuityRoot` is keyed by immutable `SubjectId` and records a monotonic `continuity_revision`, the intended one-human referent, creation/adjudication lineage, current disposition, predecessor/successor aliases created by identity repair, the current `person_invalidation_epoch`, and only the minimum purpose-bounded non-reassignment/collision/remedy marker that must survive payload erasure.

Its complete disposition lifecycle is:

```text
create -> provisional
provisional -> canonical | refused
canonical -> superseded                 # only by an atomically applied merge resolution
superseded -> canonical                 # only by an atomically applied erroneous-merge split for the same human
provisional | refused -> retired
```

`refused` and `retired` cannot authorize participation or an ordinary product effect. A refused proposal may be appealed, but success creates a new reviewed transition or candidate as the governing procedure specifies; it never silently becomes canonical. `superseded` is a protected internal alias to the continuing root and grants no product authority. Its only return to `canonical` is an adjudicated split proving that this same non-reassigned ID again denotes its original actual human. No state change assigns the ID to another human.

A canonical root remains `canonical` when the human exits, has no membership, erases all erasable payload, or later returns. There is therefore no whole-person `tombstoned` state. A **continuity marker** is the minimal payload of a canonical, superseded, refused, or retired root after applicable data dispositions; it is not a lifecycle state and cannot reconstruct erased attributes.

## Person control and risk

`PersonControlRisk` is keyed one-to-one by `SubjectId`. It records a monotonic `control_risk_revision`, `person_invalidation_epoch`, one state, reason and scope, current `ControllerGrantId` set, allowed/denied action classes where restricted, assurance/policy/incident versions, effective/expiry times, open case dependencies, remedy and audit causation.

The complete state lifecycle is:

```text
create -> unverified
unverified -> enabled | restricted | suspended | uncontrolled
enabled -> restricted | suspended | recovery-held | uncontrolled
restricted -> enabled | suspended | recovery-held | uncontrolled
suspended -> enabled | restricted | recovery-held | uncontrolled
recovery-held -> enabled | restricted | suspended | uncontrolled
uncontrolled -> recovery-held
```

`enabled` permits only action classes separately authorized by current participation, membership, policy, purpose, grant, flow, assurance, incident, and data dependencies. `restricted` uses a closed allow/deny action-class decision and never means a vague reduced score. `suspended` denies every ordinary controller-authorized product effect but preserves specifically authorized subject-rights, exit, appeal, notice, remedy, and recovery routes. `recovery-held` permits only the named recovery/rights/appeal procedure. `uncontrolled` means no controller currently has valid authority; it permits only externally initiated safety duties and a governed path into `recovery-held`. `unverified` permits only bounded creation/review steps named by policy.

Every material transition compare-and-sets `control_risk_revision`, advances `person_invalidation_epoch`, and exhaustively fences dependent sessions, human OAuth chains, memberships where required, subscriptions, derivations, projections, caches, indexes, and queued effects. A state never changes merely because a credential succeeds, a participation epoch activates, an application asks, or a backup contains an older positive value.

### Controller grant lifecycle

Each controller proof is represented by a non-reassigned `ControllerGrantId`, exact `SubjectId`, controller/authenticator class, proof and assurance versions, action ceiling, issuance/revalidation epoch, lifecycle state, expiry, predecessor/successor lineage, and compromise/recovery provenance. Identity is its sole writer.

```text
create -> proposed
proposed -> active | refused
active -> suspended | revoked | superseded
suspended -> active | revoked | superseded
refused | revoked | superseded -> tombstoned
```

`revoked`, `superseded`, and `tombstoned` are terminal. Recovery creates a successor grant after current proof and review; it never reactivates a terminal grant. Controller transfer atomically supersedes the old grant, creates/activates the reviewed successor, advances `PersonControlRisk`, and fences every old dependent. If that atomic result is unknown, control stays `recovery-held` or `uncontrolled`, never optimistically enabled. Multiple active grants are allowed only under an explicit controller/quorum policy; their union cannot exceed the recorded action ceiling.

## Identity-resolution case lifecycle

Duplicate suspicion, proposed merge, erroneous-merge split, disputed referent, and controller-transfer adjudication are `IdentityResolutionCase` aggregates keyed by non-reassigned `IdentityCaseId`. Each names its case kind, protected subjects/candidates, exact scope, evidence classes, reviewer/adjudicator authority, interim restrictions, deadlines, appeal, decision and application manifest. Identity owns storage/transitions; the constituted adjudicator owns the semantic resolution.

```text
create -> opened
opened -> investigating | dismissed
investigating -> resolution-proposed | dismissed
resolution-proposed -> contested | authorized | dismissed
contested -> investigating | authorized | dismissed
authorized -> applying
applying -> applied | repair-held
repair-held -> applying | contested
applied | dismissed -> closed
```

`closed` is terminal. Expiry without a safe resolution enters `dismissed` only if interim restrictions can safely end; otherwise it remains `contested` with a renewed accountable deadline. An open case changes `PersonControlRisk` or a specific membership/derivation only through an explicit scoped interim decision. It never directly changes standing or claim truth.

`authorized` is a case decision, not a person status. Applying a merge atomically changes the losing root `canonical -> superseded`, keeps the continuing root canonical, advances both invalidation epochs, individually dispositions epochs/memberships/bindings/claims, and records the manifest. Applying a split atomically restores or creates one canonical root per actual human, creates current controller grants as separately authorized, assigns each relationship and claim explicitly, and keeps ambiguity fenced. Failure after partial external work enters `repair-held`; it never publishes a half-merge or half-split as current.

## Person data disposition

`PersonDataDisposition` is keyed by `(SubjectId, ProtectedObjectOrDataClassId)` rather than by the whole human. It records a monotonic `disposition_revision`, governing retention/erasure authority, purpose, jurisdiction, legal-hold/rights constraints, state, exact fields or objects, effective time, proof of deletion/minimization where applicable, allowed residual marker, downstream invalidation watermark, and remedy/appeal.

```text
create -> retained
retained -> restricted | erasure-pending | minimized | erased
restricted -> retained | erasure-pending | minimized | erased
erasure-pending -> restricted | minimized | erased
minimized -> erased
```

`erased` is terminal for that object/version. `minimized` can only lose more content. Newly supplied information after erasure is a new protected object/version with fresh source, purpose, consent and disposition; it does not rehydrate the erased object. Legal hold or refusal after `erasure-pending` may return the item to `restricted`, never silently to ordinary retained use. The minimal continuity marker, claim tombstones, audit obligations, and independently retained claims each follow their own purpose-specific authority; one cannot be used to rebuild another.

## Exact current-effect predicate

An ordinary person-mediated protected effect is permitted only when all applicable clauses are true at one bounded authoritative cut:

```text
PersonContinuityRoot.disposition == canonical
AND PersonControlRisk.state == enabled
    OR (state == restricted AND requested_action_class is explicitly allowed)
AND every required ControllerGrant is active, current, and sufficient
AND no IdentityResolutionCase interim decision blocks this exact effect scope
AND exact ParticipationEpoch is active and current
AND, when application-mediated, exact Membership and Binding are current and permit the action
AND exact OAuth/policy/purpose/recipient/flow/assurance/incident dependencies permit it
AND every required protected field/object has a disposition that permits this use
```

The `OR` is scoped only inside the control-risk clause. Missing, stale, ambiguous, erased, minimized-below-requirement, or conflicting facts yield `challenge` or `unavailable`; they never fall back to an older positive result. Authentication, an active epoch, an active membership, a surviving claim, or retained payload cannot substitute for another clause.

Rights, recovery, exit, appeal, notice, correction, and remedy use separately named predicates. They may remain available under `suspended`, `recovery-held`, `uncontrolled`, no active participation epoch, or restricted/erased payload only to the minimum extent required by their authority. They never authorize ordinary product use.

### Required valid and invalid combinations

| Combination | Required result |
| --- | --- |
| canonical root + enabled control + active epoch + minimized/erased optional payload | Ordinary effects may proceed only when they do not require erased material and every other cut passes. This is the normal legitimate-return case. |
| canonical root + suspended/recovery-held/uncontrolled control + active epoch | No ordinary effect; only the specifically authorized safety, rights, appeal, or recovery route. |
| canonical root + enabled control + no active epoch | Rights, recovery, exit completion, and re-entry proposal may proceed; no participation-dependent product effect. |
| superseded/refused/retired root + any positive control/epoch copy | No ordinary effect; repair or protected redirect only. |
| canonical root + enabled control + blocking case decision | The named scope is restricted or unavailable; unrelated scopes do not become adverse. |
| canonical root + enabled control + required object erased | The effect is unavailable or recomputed without that object if its sealed specification permits; content is never reconstructed. |

## Membership, session, OAuth, derivation, and projection cuts

Membership creation and transition record the exact continuity revision, control-risk revision/invalidation epoch, participation epoch, membership/binding epochs, and relevant case decision. Session issue and refresh use the exact current-effect predicate for the requested session class; a tombstoned/minimized payload is not a denial by itself. Human OAuth remains unbound before human selection; selection then records the exact `HumanAuthorityOrigin` plus the current control-risk revision/invalidation coordinate. Token issue, refresh, introspection and protected effect revalidate the same lineage.

Selection, derivation, projection, disclosure, search, event subscription, and queued effects record the exact continuity/control/case/data dependencies they actually consume. A new case restriction, control-risk transition, disposition change, merge/split, or controller change advances invalidation and makes dependent work stale/unavailable before a new effect. A surviving claim may remain authoritative evidence under its own lifecycle, but its use still enters this predicate with current eligibility and data disposition.

## Restore, failover, and tests

Restore reconciles, in order, every root disposition/revision and merge/split alias, every control-risk revision and controller-grant terminal state, every open/closed identity case and application manifest, every object/class disposition and deletion proof, then every participation/membership/OAuth/derivation/projection dependency. Higher invalidation or more restrictive/terminal object state wins over an older positive snapshot. Restore never chooses by timestamp alone, changes `erased -> retained`, reactivates a terminal controller grant, treats a closed case as open authority, or permits a superseded root to act. Any incomplete cross-fact cut remains unavailable.

Before implementation may pass this boundary, model/property/fault tests must enumerate every legal and illegal transition above plus: tombstoned/minimized payload with active successor epoch; suspended control with active epoch; no epoch with valid rights access; controller loss/recovery/transfer/revocation; duplicate case open/dismissed/authorized/applying/repair-held; merge and split at every crash point; erasure concurrent with login/OAuth/derivation; restored old enabled control or retained payload; and every valid/invalid combination table row.

Release is blocked by a whole-person tombstone used as an authority state; an ownerless or rival writer; a missing state or transition; `enabled` inferred from authentication/epoch/membership; ordinary effect under suspended/uncontrolled control; denial solely because optional payload was erased; rehydration of an erased object; merge/split state embedded in control risk; a case decision applied without its manifest; controller recovery that revives a terminal grant; restore that selects an older positive fact; or downstream enforcement that does not use one exact current cut.

This contract selects conceptual ownership, orthogonal facts, lifecycles, predicates, combinations, and recovery behavior. It does not select a programming language, storage schema, transaction engine, identity provider, proofing vendor, or deployment topology.
