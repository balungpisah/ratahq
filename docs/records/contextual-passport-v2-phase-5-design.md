# Contextual Passport v2 Phase 5 design decision

Date: 2026-09-02. Status: frozen before Phase 5 projection code.

This decision covers only an internal, in-memory room-moderation projection. It authorizes no Phase
6, production API, database-served weight, person-facing numeric score, external pilot, or relaxation
of `propagation-not-authorized`.

## Ownership and arithmetic

`RoomModerationPolicy` is consumer-owned and digest-bound. It may select supported room event types,
local ordering/collapse/review thresholds, presentation density, workflow, and one visible development
cap from `{1x, 1.25x, 1.5x, 2x}`. It cannot alter evidence meaning, reliability arithmetic,
stewardship eligibility, Passport parameters, context transfer, or snapshot publication.

The newcomer baseline is exactly one rational influence unit for every established canonical control
budget. Multiple application handles in one control budget split that one unit without disclosing the
internal control-group identifier. Every handle allocation remains positive. A published prior-epoch
snapshot may add

```text
candidate reliability bonus = conservative lower quantile × reliability bonus ceiling
```

bounded again by the policy's total-multiplier headroom. Abstained, absent, stale, current-epoch,
wrong-context, or non-reproducing snapshots add no bonus or refuse the projection as appropriate.
Stewardship stays separate and its bonus remains exactly zero because Phase 4 admits only the frozen
zero-ceiling candidate.

All arithmetic, scaling, thresholds, caps, and comparisons use `Rational` exactly.

## Freeze and governed grouping

Weights are frozen strictly before the room vote opens. Every contributing snapshot must have a
calculation cutoff no later than the freeze and an epoch strictly earlier than the room decision
epoch. The projection accepts no current vote, result, majority, engagement, popularity, exposure, or
recipient-satisfaction input and has no Evidence Ledger write path. Only a later independently
eligible outcome can affect a future Reliability Snapshot.

Principal and reciprocal grouping cannot be trusted as caller labels. A bounded
`RoomInfluenceGrouping` is therefore digest-bound and authenticated under the ledger's continuity
governor. Canonical control groups come from the authenticated continuity roster. Individual,
control, principal, and reciprocal bonus pools are each capped; group cap application is monotone and
can only reduce candidate bonuses. Unknown, contested, duplicate, incomplete, foreign-room, or
post-freeze grouping refuses the projection. Internal group identities never appear in the output.

## Materialization and output boundary

`ratahq-room-moderation-projection/1` is an in-memory, digest-bound artifact carrying room, policy,
room-context, manifest, grouping, continuity-roster, snapshot, freeze/epoch, and method lineage. It
contains application membership handles and bounded influence allocations for internal consumer
application, not public source rankings. Replay re-verifies every snapshot and requires byte equality.
No persistence, API, fixture, production behavior, or person-facing view is added in Phase 5.
