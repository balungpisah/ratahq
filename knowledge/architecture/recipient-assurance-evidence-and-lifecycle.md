---
type: Contract
title: Recipient assurance evidence and lifecycle
description: One deep module owns recipient and downstream-processor control evidence, independent assessment, current assurance state, and lifecycle without taking policy or disclosure authority.
tags:
  - architecture
  - recipients
  - assurance
  - lifecycle
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Recipient assurance evidence and lifecycle

Recipient assurance has three deliberately separate meanings. The **Authority, policy, and grants module** owns the governed rule that maps consequence class and domain constraints to a minimum assurance package. The **Recipient assurance evidence and lifecycle module** defined here owns the recipient's and every downstream processor's control evidence, attestations, assessments, and lifecycle. The Authority module may then record a proposition-specific **Recipient assurance decision** against exact current assurance revisions. Projection and delivery may record only the package, decision reference, and observed receipt or notice state. Neither a decision nor a receipt becomes assurance evidence.

This separation prevents a recipient from approving itself, a policy engine from becoming the source of control facts, and a delivery acknowledgement from being interpreted as proof of compliant use. It deepens the policy in [recipient assurance and remedy](../trust/recipient-assurance-and-remedy.md) and participates in the singular ownership contract in [authoritative state and lifecycle](authoritative-state-and-lifecycle.md).

## Canonical objects and owners

| Object | One owner | Required meaning | Never means |
| --- | --- | --- | --- |
| **Assurance requirement** | Authority, policy, and grants | One immutable consequence/domain-to-minimum-package policy version, including required control classes, evidence kinds, reviewer independence, freshness, downstream, remedy, suspension, and refusal rules. | That any recipient currently satisfies the requirement. |
| **Recipient assurance record** | Recipient assurance evidence and lifecycle | One authoritative aggregate for a named recipient, its scoped operating context, downstream processors, submitted evidence and attestations, verification and independent assessment, current lifecycle, disputes, breaches, and canonical revision/watermark. | Permission for a proposition, recipient self-certification, proof of compliant future behavior, or a subject fact. |
| **Recipient assurance decision** | Authority, policy, and grants | An immutable decision or refusal for one complete reliance proposition, binding the requirement version and exact assurance revisions/watermark evaluated. | New evidence, a reusable grant, a guarantee of compliance, or authority for a changed purpose, processor, or proposition. |
| **Projection and delivery receipt** | Passport projection and disclosure | A minimized observation of what decision/package was used and what RataHQ observed about generation, delivery, acknowledgement, status, notice, or declared use. | Assurance evidence, independent assessment, unobserved use, compliance, deletion, or human forgetting. |

The evidence owner may record that an authorized reviewer made an assessment; storage does not confer the reviewer's mandate. The record therefore preserves the assessment source, reviewer identity and authority, independence class, reviewed evidence versions, method, scope, finding, qualifications, effective time, expiry, and challenge route. The recipient may submit evidence and respond to findings, but for `material-controlled` or `high-consequence` claims it cannot be the sole reviewer, resolve its own dispute, clear its own breach, lift its own suspension, or approve its own assurance state.

## Deep module interface

The module exposes one command/query seam:

```text
apply(RecipientAssuranceCommand, RequestContext)
  -> Outcome<RecipientAssuranceRevision>

readCurrent(RecipientAssuranceQuery, RequestContext)
  -> Outcome<RecipientAssuranceSnapshot>
```

`RecipientAssuranceCommand` covers submit evidence or attestation, register or remove a downstream processor, record verification, record independent assessment, qualify, dispute, resolve dispute, record breach, suspend, record verified repair, restore, revoke, expire, restrict, erase permitted payload, and retire. Each command names the recipient and operating scope, evidence or processor identity, source, competent actor/reviewer and authority, expected aggregate revision, effective and expiry times, policy basis, causation, retention, and idempotency identity. A recipient submission is always `submitted-unassessed` until the required verification and reviewer acts have occurred.

`RecipientAssuranceSnapshot` returns only an authorized, purpose-minimized view: recipient and operating scope; named downstream-processor set and their individual revisions; control class and evidence references; source and reviewer/authority; assessment and qualifications; dispute, breach, suspension, revocation, expiry, repair, and retirement dispositions; authoritative aggregate revision; per-required-control freshness; assurance watermark; known gaps; and next review deadline. It never returns a generic `trusted recipient` label.

- **Owned state:** recipient and processor identities as scoped references; operating and processing scope; evidence and attestation versions; their provenance, issuer/source and verification; reviewer/assessor identity, authority and independence; assessment method, result and qualifications; downstream relationships and accepted duties; dispute and resolution; breach, notice, repair and review; suspension, restoration, revocation, expiry, restriction, erasure and retirement; idempotency records; aggregate revisions; assurance and invalidation watermarks; and minimal retention-governed tombstones.
- **Hidden complexity:** scope normalization, control-to-evidence coverage, issuer and reviewer qualification, independence and separation-of-duty checks, evidence freshness, processor inheritance without scope widening, competing assessments, late and withdrawn attestations, dispute interim state, breach propagation, verified repair, revocation deadlines, payload minimization, non-enumerating reads, retention, restore reconciliation, and dependency invalidation.
- **Must not decide:** consequence classification or the minimum package; purpose or proposition admissibility; authorization or disclosure; recipient selection; claim truth; identity linkage; graph eligibility; trust output; substantive recipient behavior not evidenced through an authorized process; review authority by self-assertion; or whether a projection receipt proves compliance.
- **Typed outcomes:** `SubmittedUnassessed`, `Verified`, `AssessedCurrent`, `Qualified`, `Disputed`, `BreachOpen`, `Suspended`, `RepairPendingReview`, `Restored`, `Revoked`, `Expired`, `Restricted`, `Erased`, `Retired`, `Conflict`, `Denied`, `Challenge`, `Invalid`, or `Unavailable`.
- **Consistency promise:** every accepted mutation is serialized or compare-and-set within the recipient assurance aggregate and advances a monotonic revision plus the relevant assurance/invalidation watermark. Downstream membership and its evidence transition atomically when their consistency is material. A current snapshot is valid only for its exact scope and stated freshness; unknown, stale, disputed, breached, suspended, revoked, expired, or incompletely restored material control cannot be emitted as current.
- **Interface test surface:** recipient self-approval refusal; reviewer mandate and independence; evidence source, scope, expiry, withdrawal, and replacement; downstream add/remove/change and duty inheritance; dispute and independent resolution; breach, suspension, verified repair, restoration, revocation, expiry, erasure, and retirement; concurrent expected-revision and idempotent retry; non-enumeration and tenant/application isolation; invalidation propagation; stale snapshot refusal; and restore without resurrection.

## Lifecycle and dependency contract

Each recipient and processor evidence object retains its own state and provenance. The aggregate's effective disposition is derived conservatively from required members but is authoritative only as the module's assessed control state—not as the policy decision for a proposed use. Lifecycle transitions are explicit:

```text
submitted-unassessed
  -> verified -> assessed-current -> qualified
  -> disputed | breach-open | suspended | revoked | expired | retired

breach-open | suspended
  -> repair-pending-review -> assessed-current | qualified | revoked | retired
```

Not every arrow is legal for every actor. A submitted replacement does not silently revive an expired control. A dispute does not erase the challenged evidence; it creates an interim disposition. A processor addition, scope widening, withdrawn attestation, expired certification, reviewer withdrawal, breach, suspension, revocation, or retirement advances the assurance invalidation watermark immediately, before any reassessment finishes.

The module emits canonical dependency identities and scope for every accepted transition. Authorization decisions, `EligibilitySelectionSpecification` objects, `EligibilitySnapshotRecord` objects, `DerivationSpecification` objects, run records/results, projections, explanations, subscriptions, caches, search documents, delivery attempts, and notices bind the exact requirement version plus recipient/processor aggregate revisions and assurance/invalidation watermarks they used. A newer material invalidation makes every affected phase and queued or cached positive decision stale. Selection re-reads the current minimized assurance snapshot and reauthorizes before the first substantive protected candidate read; execution and disclosure reauthorize again before graph/output reads and externally visible effect. An incomplete dependency index invalidates the containing recipient/proposition family rather than blessing an old snapshot.

## Restore and continuity

Restore reconstructs this aggregate from its authoritative backup plus later assessment, dispute, processor, breach, suspension, revocation, expiry, erasure, retirement, and invalidation evidence. Restored snapshots remain `unavailable` for consequential use until revision continuity, reviewer authority, current evidence, processor membership, erasure filtering, and assurance/invalidation watermarks are reconciled. A delivery receipt, audit event, cached authorization, projection package, derivation run record, or recipient-held copy may help detect a gap but cannot restore or overwrite assurance state.

Operational recovery must restore the module early enough to prevent authorization, derivation, projection, refresh, or notice processing from using a stale positive assurance state. If the current state cannot be established, the result is `Unavailable<recipient-assurance>`, not the last known permit.

## Required production evidence

- State-machine and property tests for every legal and illegal lifecycle transition, actor/reviewer separation, revision conflict, exact retry, expiry boundary, processor-set mutation, and stale-read outcome.
- End-to-end fixtures proving a requirement version and exact assurance revisions/watermarks bind selection authorization, realized snapshot, derivation specification, run record, projection package, effect binding, receipt, invalidation, and refresh.
- Adversarial tests for self-issued evidence, recipient self-approval, reviewer conflict or withdrawal, reused or out-of-scope attestation, processor substitution, late expiry, hidden processor, breach suppression, forged repair, and receipt-as-evidence laundering.
- Restore drills proving newer negative state wins, erased payload does not return, missing reviewer or processor evidence fails closed, derived copies do not become authority, and positive decisions remain unavailable until reconciliation completes.
- Measured propagation evidence showing expiry, breach, suspension, revocation, processor change, and retirement reach every authorization and externally visible effect within the declared consequence-specific bound.

## Release-blocking failures

Release is blocked by no singular owner for recipient or processor control evidence; the Authority or Projection module writing assurance evidence; a material/high recipient approving itself; assessment without source, reviewer, authority, independence, scope, evidence versions, or expiry; unregistered downstream processing; a receipt treated as compliance; a positive decision not bound to current revisions and watermarks; stale positive assurance after invalidation; restore from audit or derived state; last-write-wins assurance lifecycle; or uncertainty converted into a permit rather than `Unavailable` or `AssuranceInsufficient`.

## Technology-selection boundary

This contract selects ownership, interface, state, lifecycle, decision separation, dependency binding, restore behavior, and verification obligations. It does not select a database, policy engine, workflow product, credential format, audit vendor, legal regime, cryptographic proof, process topology, programming language, or deployment unit. Evidence and attestations may use replaceable adapters; no mechanism becomes recipient compliance or authority by itself.
