---
type: Contract
title: Ledger, graph, and projection runtime
description: Authoritative claims, typed graph derivations, and purpose-bound projections compose through idempotent, versioned, replayable, consistency-explicit processing.
tags:
  - architecture
  - ledger
  - graph
  - projections
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Ledger, graph, and projection runtime

The evidence ledger, graph runtime, and projection runtime have different authority. The ledger owns accepted claims and lifecycle relations. A graph snapshot is a versioned eligible interpretation of ledger state for a bounded proposition. A projection is an authorized disclosure assembled from source and derivation versions. Neither graph nor projection may write inferred facts back into the ledger or identity system. The detailed [authoritative lifecycle](authoritative-state-and-lifecycle.md), [derivation and rebuild](derivation-view-and-rebuild.md), and [consistency and failure](consistency-and-failure-model.md) contracts specialize this older runtime shell and control wherever wording differs in precision.

## Authoritative records and event envelope

Accepted commands produce append-addressable lifecycle records; they do not promise physically immutable personal data. Governed erasure, restriction, cryptographic deletion, or source loss may remove protected content while preserving the minimum authorized tombstone and dependency invalidation required by [retention, erasure, and exit](../passport/retention-erasure-and-exit.md).

Every command/event carries stable event and operation IDs; aggregate/stream ID and local sequence; event/schema version; application and tenant; actor and authority; subject context where applicable; purpose and proposition; occurred/effective, observed, accepted, and recorded times where distinct; causation/correlation/trace IDs; data classification and residency; policy/consent references; payload reference/digest; and producer/adapter version. Missing required context rejects or quarantines the event before semantic use.

## Ingestion and idempotency

The ingestion module validates authentication, authorization, application capability, claim schema, claimant authority, subject attribution, provenance, consent, lifecycle preconditions, vocabulary/version, size and abuse limits before committing an operation. Reserving an idempotency key and recording its normalized command digest/result is atomic with the authoritative mutation.

The same application, operation scope and idempotency key with the same normalized command returns the original typed result. The same key with different content is a conflict. Key retention covers the maximum client retry and delayed-delivery window plus governed safety margin. Transport deduplication does not claim semantic deduplication: two distinct witnesses may legitimately describe the same activity, while one retried assertion must not become two claims.

## Ordering and concurrency

RataHQ guarantees ordering only within a declared authoritative stream, not one global order. Each aggregate uses monotonic sequence or equivalent compare-and-set revision. Commands state the expected revision where concurrent intent matters. Concurrent conflicting mutations reject for reload/review; last-write-wins is not used for binding, consent, authority, claim lifecycle, policy, or recipient assurance.

Events may arrive late, duplicated, or out of order across streams. Consumers use event identity, stream revision, causal dependencies, watermarks and bounded lateness; they quarantine impossible gaps and expose incomplete freshness. Occurrence time never overrides recorded lifecycle authority. Clock skew is measured and multiple time meanings stay distinct.

## Versioning and reproducible derivation

Derivation is an explicitly acyclic four-phase protocol. Before any substantive protected candidate read, an immutable **`EligibilitySelectionSpecification`/`SelectionAuthorization`** pins source and invalidation cuts; identity/linkage and tenant/application scope; reliance proposition; consequence; Assurance requirement, assurance decision and recipient/processor revisions/watermarks; policy, lifecycle, retention and information-flow rules; deterministic candidate-universe/discovery, inclusion/exclusion and semantic-path rules; vocabulary/mapping/anchor versions; selector artifact; audit obligations; and precommitted Common/development design-selection lineage. Selection reauthorizes and flow-checks the protected reads and emits an immutable **`EligibilitySnapshotRecord`** with exact realized eligible and excluded dependency IDs/versions, gaps, digest, observed revisions/watermarks and disposition. Only a usable snapshot may be referenced by a separately sealed **`DerivationSpecification`/`RunAuthorization`**, which fixes method/code artifact, parameters, ordering, numerical environment, randomness, uncertainty and output schema before graph/output execution. After execution, a separately immutable **`DerivationRunRecord`/`ResultManifest`** links the entire chain and records observed execution inputs, output identity/digest, processed watermarks, generated time, completeness, equivalence evidence and disposition. No later artifact can authorize, change or repair an earlier phase.

The [typed trust graph](../trust/typed-trust-graph.md) admits only authorized typed relations for the proposition. It does not flatten discussion, witnessed activity, institutional achievements, testimony, disputes, negative signals, or derived interpretation into interchangeable edges. Common independence and design-selection lineage are checked before material or high-consequence runs. A missing, stale, prohibited, conflicted, or unbounded material dependency makes the class unavailable.

Selection replay against a historical selection specification, its snapshot record and retained source/selector artifacts must reproduce membership and dependency digest or identify the missing/nondeterministic dependency. Derivation replay against the historical snapshot, derivation specification, run record and retained source/method artifacts must reproduce the result within declared deterministic tolerances or identify the bounded variance. Neither replay asserts current eligibility. Rebuilding current state creates a newly authorized four-phase chain and is not replay. Selection procedure, method, policy, vocabulary, schema, anchor, assurance, source or invalidation changes create new phase artifacts; they never silently overwrite old meaning.

## Consistency and freshness

Authoritative command acceptance is strongly consistent for the owned aggregate and uniqueness constraints. Cross-stream graph construction, search, analytics, projection refresh, and external delivery may be eventually consistent, but every surface declares:

- authoritative source watermark and processed watermark;
- unresolved gaps, invalidations, disputes and dependency state;
- generated time, method/policy/schema versions, maximum supported staleness, and expiry;
- whether the result is complete, partial, stale, rebuilding, invalidated, or unavailable; and
- which decision and consequence classes may use that state.

No read-your-writes, monotonic-read, causal, snapshot, or global-transaction guarantee is implied unless the interface names and tests it. Consequential delivery requires a consistent authorized snapshot satisfying the proposition's freshness and assurance; otherwise it is unavailable. A stale value is never relabeled current because it remains in a cache.

## Projection lifecycle

Projection generation separates eligibility, derivation, disclosure selection, recipient authorization, delivery, and acknowledgement. It produces the canonical lifecycle states in [projection lifecycle delivery](../trust/projection-lifecycle-delivery.md): generated, delivered, acknowledged, failed-notice, stale, invalidated, refreshed, and deleted. Corrections, disputes, revocations, policy/consent changes, link lifecycle, source loss, erasure, expiry, method withdrawal, and recipient breach identify affected dependencies, invalidate or restrict outputs, and schedule governed notice/recomputation.

Projections carry minimized explanation and lineage sufficient for the authorized recipient, never hidden graph paths or identity links merely because the runtime used them. The [disclosure-selection contract](../trust/disclosure-selection.md) and [person-controlled disclosure](../passport/person-controlled-disclosure.md) govern output, not storage convenience.

## Backpressure and partial failure

Each stage has bounded queues, admission control, per-tenant/application fairness, workload classes, retry budgets, poison-event quarantine, dead-letter/reconciliation ownership, lag and saturation indicators, and explicit overload outcomes. Subject rights, revocation, security, invalidation, and consequential notices receive protected capacity but still preserve authorization and audit.

Backpressure propagates to ingress before resources are exhausted. It may delay an accepted asynchronous operation but cannot silently drop it, reorder a stream, reduce evidence sets, substitute an older graph, lower assurance, or return a sampled/partial result as complete. A synchronous timeout does not prove failure; clients use operation status and idempotency before retrying.

In a partial failure, every item/stage reports `accepted`, `rejected`, `conflict`, `pending`, `partial`, `stale`, `invalidated`, or `unavailable` with safe reason and retry semantics. Side effects use transactional outbox/inbox or an equivalently demonstrated atomic handoff. Compensation is an explicit lifecycle action, not destructive rollback of claims already observed. Exactly-once external delivery is not claimed.

## Replay, restore, and reconciliation

Backups cover authoritative content, tombstones, identity uniqueness, idempotency records, policy and protected phase-artifact metadata, encryption/key references, stream sequences, event-delivery offsets, and audit linkage. Restore proves point-in-time objectives, reconstitutes and reconciles authoritative owners first, quarantines every restored selection specification, snapshot, derivation specification, run/result, graph and projection, then rebuilds current derived state through a new four-phase chain. It prevents obsolete credentials, grants, bindings, subscriptions, selector/method versions, snapshots or projections from resurrecting. Historical replay is available only when every exact retained source and versioned selection/method artifact exists; otherwise it returns `unavailable-source` or `unavailable-artifact` and never reconstructs payload from audit, digest, graph or cache.

## Required production evidence

- State-machine, property and concurrency tests for idempotency, key conflict, expected revisions, late/duplicate/out-of-order events, gaps, correction, revocation, erasure, invalidation, and replay.
- Golden four-phase artifacts and independent selection/derivation replay results across supported software versions, plus declared numeric tolerance where exact reproduction is impossible.
- Consistency/freshness contracts tested under replica lag, partition, clock skew, worker crash, queue saturation, deployment, rollback, backup restore, missing key/artifact, and regional failover.
- Load and soak results for per-class latency, throughput, lag, memory/storage growth, backpressure, noisy-neighbor isolation, poison events, and recovery time.
- End-to-end lineage evidence from accepted claim through selection specification, realized snapshot, derivation specification, run/result, graph and projection to delivery/notice, without prohibited identity, excluded-membership or evidence leakage.

## Release-blocking failures

Release is blocked by non-atomic idempotency; last-write-wins on governed state; an undocumented ordering/consistency assumption; protected source selection before its immutable authorization; post-hoc candidate/Common selection; missing source, selector or method version; a later phase used to authorize or repair an earlier one; unreproducible consequential selection or derivation; graph inference that mutates claims or identity; stale/partial output presented as complete; dropped or indefinitely unowned poison work; fail-open backlog behavior; inability to invalidate any phase dependency; restore that resurrects revoked state or old eligibility; or a partial failure with ambiguous external effects.

## Technology-selection boundary

This contract does not choose event sourcing, database type, transaction model, graph engine, queue, stream processor, cache, workflow system, consistency protocol, storage format, or language. A conventional transactional design is acceptable if it demonstrates the same authoritative ownership, idempotency, ordering, versioning, replay, backpressure, partial-failure, privacy and restore contracts. Technology cannot make an empirical trust heuristic valid by itself.

The Stage 11 [standing-method decision](../trust/standing-propagation-method-selection.md) introduces no new authoritative writer. Its experimental result, protected trace, monitoring observation and release decisions remain derived/control artifacts keyed by the complete four-phase chain and immutable mode/method/parameter/activation identities. Raw semantic state coordinates, representational-equivalence certificates, principal/control budget keys and outward presentation aliases remain distinct derived namespaces. Every terminal node/sink trace ledger records disjoint full `F_L`, anchor-origin `A_L` and depth-positive `D_L` totals with exact `F_L=A_L+D_L`; none becomes evidence or identity truth. The [release contract](../operations/method-release-and-live-tuning.md) invalidates caches and projections on activation, suspension, kill, supersession or retirement; historical runs retain their original lineage and never become current evidence. The [first](../prior-art/standing-propagation-cold-review-reconciliation.md) and [renewed](../prior-art/standing-propagation-renewed-cold-review-reconciliation.md) reconciliations preserve these boundaries. Common and recipient propagation remain disabled, the only authorized production-target disposition is direct evidence/no propagation, no implemented production surface is claimed, and implementation is unauthorized.

## Standards used as mechanism references

- [HTTP Semantics, RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html) distinguishes standardized idempotent request methods; application commands still need explicit idempotency and conflict semantics.
- [CloudEvents 1.0.2](https://github.com/cloudevents/spec/blob/v1.0.2/cloudevents/spec.md) offers portable event-context fields. It neither guarantees ordering/exactly-once delivery nor selects RataHQ event meaning.
