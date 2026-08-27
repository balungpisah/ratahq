---
type: Lifecycle Model
title: Participation epoch lifecycle
description: Identity owns one serializable current participation epoch per canonical human without reopening exited epochs or erased person payloads.
tags:
  - architecture
  - identity
  - participation
  - lifecycle
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Participation epoch lifecycle

The canonical `SubjectId` is the permanent, non-reassigned continuity root for one actual human. It is not an account, application membership, participation period, consent, or claim. Exit terminates a period of RataHQ participation but does not invent a new human; return starts a new authoritative `ParticipationEpoch` beneath the same continuity root.

Identity is the sole storage and transition owner of the `ParticipationEpoch` aggregate. Admission, retention, derivation, disclosure, explanation, review, appeal, and operational activation remain separate decision rights. Identity may commit only an activation manifest containing the required current decisions; storage ownership gives it none of those policy powers.

## Aggregate, key, and cardinality

Every aggregate records:

- immutable unpredictable `ParticipationEpochId`, canonical `SubjectId`, monotonic subject-local `epoch_ordinal`, predecessor epoch where one exists, and creation cause;
- monotonic `participation_epoch_revision` used by compare-and-set;
- one lifecycle state and state reason, proposed/effective/expiry times, controller and identity-continuity proof references, and the current canonical-person invalidation epoch;
- exact admission, retention, derivation, disclosure, explanation, review, appeal, incident, policy, and root decision identifiers/revisions required for its current state;
- requested and activated application memberships and presentation aliases by protected reference, including which first membership is part of activation;
- surviving-claim disposition summary, dependency manifest, invalidation watermark, audit causation, notice/remedy state, predecessor/successor lineage, and retention/erasure disposition.

A `SubjectId` may have many historical epochs but at most one **epoch-reserving** aggregate in `proposed`, `under-review`, `contested`, `active`, or `exiting`. `refused`, `exited`, `superseded`, and `tombstoned` are terminal and do not reserve the current slot. At most one epoch is `active`. Creating or activating another epoch while a reserving epoch exists conflicts safely; concurrent applications cannot create separate current epochs.

Every `ApplicationMembership` belongs to exactly one `ParticipationEpochId`; a provisional first membership may bind the one reserving proposal/review epoch, while an effect-authorizing membership requires that exact epoch active. Every current human authentication session, selected human OAuth transaction and its decision/grant/code/token/refresh-family descendants, ordinary human-authorized subscription, eligibility snapshot, derivation, projection, disclosure package, and person-level output records that exact epoch plus the invalidation coordinates required by its owner. A human-delegation PAR is explicitly human/epoch-unbound until the one compare-and-set human-selection transition; from selection onward the transaction and every descendant carry the same immutable `HumanAuthorityOrigin`. A historical claim may predate or outlive an epoch, but any current use records the epoch that authorized that use.

## Complete lifecycle

```text
create -> proposed
proposed -> under-review | refused
under-review -> active | contested | refused
contested -> under-review | refused
active -> exiting
exiting -> exited
proposed | under-review | contested -> superseded
refused | exited | superseded -> tombstoned
```

There is no transition from a terminal state. A return after `exited` creates a successor epoch with a fresh ID, ordinal, revision, activation manifest, decisions, memberships, grants, subscriptions, derivations, and projections. A refused proposal may be appealed while its appeal window is open, but an accepted appeal creates a successor proposal; it does not rewrite the terminal refusal. A tombstone retains only purpose-bounded non-reassignment, collision, causal, decision, and remedy lineage.

`proposed` records the subject's deliberate request and intended relations but authorizes no product effect. `under-review` means the complete required decision set is being assembled. `contested` freezes activation while continuity, authority, whitewashing-policy application, conflict, or appeal is unresolved. `active` is the only state that may support a newly permitted person-level effect. `exiting` immediately fences new effects while closure and notices complete. `exited` proves the epoch is terminal; it is not a distrust or claim-truth judgment.

## Canonical-person facts are not participation state

Identity maintains the orthogonal [canonical-person continuity, control-risk, identity-case, and data-disposition facts](canonical-person-continuity-control-and-data-disposition.md) independently from participation. A root remains canonical through exit and return; its minimized or erased payload is not reactivated. When law and policy require prior personal payload to remain erased, a successor epoch references only the minimum protected continuity/non-reassignment fact needed to avoid a second canonical human; it cannot reconstruct erased identity, claim, credential, alias, or linkage content.

There is no combined person-status enum. `PersonContinuityRoot`, `PersonControlRisk`, `ControllerGrant`, `IdentityResolutionCase`, and field/object `PersonDataDisposition` each have their own complete lifecycle and invalidation coordinate. A successor epoch may become active under a retained minimal continuity marker without reversing the predecessor epoch or any minimized/erased field. Every protected effect applies the canonical-person current-effect predicate and the exact current participation epoch; neither substitutes for the other.

## Proposal, review, and atomic activation

The subject is the proposer and necessary authorizer for new participation. The chartered admission authority authorizes the epoch. Retention authority fixes prior and proposed material disposition. Derivation, disclosure, and explanation authorities authorize only their own future classes. Identity verifies canonical continuity, uniqueness/duplicate case, controller proof, and aggregate revision. The operational steward requests activation but cannot approve missing decisions. Independent review and appeal decide only their constituted questions.

Activation is one serializable Identity command over the current epoch slot. It compare-and-sets the proposal/review revision, verifies the complete activation manifest and every referenced decision is current, records `active`, advances the subject's participation invalidation position, and establishes the exact first successor membership if the proposal includes one. That first membership and its bindings become current in the same commit as activation or neither becomes current. An allowed epoch may instead activate with zero memberships; later membership creation must bind the exact active epoch. Cross-module decisions are immutable inputs to the commit, not mutable writes inside Identity.

Retry uses the same command identity and manifest digest. A crash or ambiguous response is resolved from the same epoch/operation record. A competing activation, changed controller, stale decision, prior-epoch resurrection, or partial first-membership write returns conflict or `unavailable`; it never guesses. No application can activate an epoch merely by completing OAuth, direct signup, account recovery, or membership creation.

## Current-authority and dependency cuts

Before every protected human effect, the owning module verifies:

1. the exact canonical `PersonContinuityRoot`, `PersonControlRisk`/required `ControllerGrant`, applicable `IdentityResolutionCase` interim decision, permitted `PersonDataDisposition`, and their revisions/person invalidation epoch;
2. the exact `ParticipationEpochId` is the sole active epoch and its recorded revision/invalidation position is current;
3. the exact originating `MembershipId`, `membership_epoch`, and `binding_epoch` where the effect is application-membership mediated;
4. the effect owner's grant, policy, root, incident, purpose, recipient, source, lifecycle, and data dependencies; and
5. that no exit, contest, merge/split, erasure, revocation, supersession, restore quarantine, or successor coordinate has fenced the lineage.

Changing an active epoch to `exiting` immediately denies newly permitted effects and advances the participation invalidation position. The exit command terminalizes or fences every membership, binding, session, human OAuth chain, subscription/cursor, selection snapshot, derivation, projection, cache, index, export, and queued effect bound to that epoch. Already committed claims and deliveries follow their independent lifecycle and duties; they do not become current participation authority.

## Merge, split, second exit, erasure, and return

- **Merge:** the adjudicator selects the continuing `SubjectId`; Identity supersedes every reserving duplicate epoch except the one expressly authorized to continue, advances all affected revisions, individually assigns memberships and bindings, and quarantines ambiguous claims. Epoch or decision authority is never bulk copied.
- **Erroneous-merge split:** each human receives the correct continuity root and a separately reviewed successor epoch where participation should continue. No old epoch is current for two humans; ambiguous membership, OAuth, claim, or projection lineage remains unavailable.
- **Second exit:** the successor active epoch uses the same `active -> exiting -> exited` transition and complete dependency fence. Prior exited epochs never change.
- **Erasure:** field/object-specific erasure applies to person payload, epochs, claims, bindings, audit, and deliveries under their own authority. Minimal epoch/root tombstones cannot authorize use or reconstruct content.
- **Return:** current proof resolves the same `SubjectId`, then creates one successor proposal. No account, membership, public claim, recovery result, application, or source may create or select a current epoch independently.

## Restore, failover, and cache behavior

Restore first reconciles the canonical-person root/control/grant/case/data facts and their highest invalidation coordinates; every `ParticipationEpochId`, ordinal, revision, state, terminal tombstone, and successor link; and all bound membership and downstream invalidation positions. A restored older active epoch loses to any later `exiting`, `exited`, `superseded`, or epoch-tombstoned fact; an older enabled-control or retained-data value loses to the canonical-person contract's later restriction, revocation, minimization, or erasure. If more than one reserving/current epoch appears, required decisions are missing, first-membership atomicity is uncertain, or the dependency fence is incomplete, all affected person-level effects remain `unavailable` until authoritative repair.

Caches and replicas never choose the current epoch by greatest local timestamp or by finding any active membership. They use the exact owner revision and invalidation watermark within a bounded freshness contract. Failover cannot allocate a new ordinal or activate an epoch until the one-current reservation is proven at the authoritative seam.

## Required scenarios and properties

Before implementation can pass this boundary, executable model/property tests must cover:

- first admission with and without an initial membership; concurrent A/B re-entry proposals; duplicate retry; stale review and activation; partial/unknown commit; and concurrent exit/activation;
- person-payload tombstone plus legitimate return without content resurrection; terminal epoch non-reuse; refusal/appeal successor; second exit; and no second `SubjectId` through a new account;
- membership create/reactivate/rejoin, session and human OAuth lineage, subscriptions, derivations and projections all bound to one exact active epoch;
- merge/split with competing epochs, ambiguous memberships/claims, and no authority copy;
- restore/failover at every boundary between proposal, decisions, activation, first membership, exit fence, terminalization, tombstone, and successor creation; and
- erasure, correction, source loss, recipient notice/remedy, privacy/non-correlation, and proof that historical claims can survive while current participation authority cannot.

Release is blocked by an ownerless or multi-writer epoch; more than one reserving/current epoch for a subject; a terminal epoch transition; return that changes `SubjectId` without adjudicated split; activation without the complete decision manifest; a current membership/session/OAuth/subscription/derivation/projection lacking the exact epoch; person-payload resurrection; first-membership partial commit; restore or cache selection by timestamp; or any claim that an active epoch proves identity truth, contribution, trustworthiness, consent, or eligibility.

This contract selects logical ownership, states, cardinality, atomicity, authority cuts, and failure behavior. It does not select a programming language, storage engine, transaction coordinator, identity-proofing provider, or deployment topology.
