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

Before execution, an immutable **Derivation specification/Run authorization** pins source and invalidation cuts; eligible claim and edge IDs/versions; identity-context and linkage scope without hidden inference; reliance proposition; consequence, Assurance requirement, assurance-decision and recipient/processor assurance revisions/watermarks; graph schema; vocabulary and mapping packs; anchor set; method/code artifact and parameters; randomness seed where relevant; policy set; exclusion and invalidation rules; uncertainty method; evaluator/reviewer lineage; and output schema. After execution, a separately immutable **Derivation run record/Result manifest** links the specification and records observed inputs, output identity/digest, processed watermarks, generated time, completeness, equivalence evidence and disposition. A run record cannot authorize its own execution.

The [typed trust graph](../trust/typed-trust-graph.md) admits only authorized typed relations for the proposition. It does not flatten discussion, witnessed activity, institutional achievements, testimony, disputes, negative signals, or derived interpretation into interchangeable edges. Common independence and design-selection lineage are checked before material or high-consequence runs. A missing, stale, prohibited, conflicted, or unbounded material dependency makes the class unavailable.

Replay against the historical run record, its exact linked specification and retained source artifacts must reproduce the result within declared deterministic tolerances or identify the nondeterministic dependency and bounded variance. Rebuilding current state uses a newly authorized specification and is not replay. Method, policy, vocabulary, schema, anchor, assurance, or source changes create a new specification and run; they never silently overwrite old meaning.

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

Backups cover authoritative content, tombstones, identity uniqueness, idempotency records, policy/manifests, encryption/key references, stream sequences, event-delivery offsets, and audit linkage. Restore proves point-in-time objectives, then replays projections from authoritative state, reconciles side effects, and prevents obsolete credentials, grants, bindings, subscriptions, or projections from resurrecting. Derived stores may be rebuilt only when every required source and versioned artifact exists; otherwise affected output remains unavailable.

## Required production evidence

- State-machine, property and concurrency tests for idempotency, key conflict, expected revisions, late/duplicate/out-of-order events, gaps, correction, revocation, erasure, invalidation, and replay.
- Golden manifests and independent replay results across supported software versions, plus declared numeric tolerance where exact reproduction is impossible.
- Consistency/freshness contracts tested under replica lag, partition, clock skew, worker crash, queue saturation, deployment, rollback, backup restore, missing key/artifact, and regional failover.
- Load and soak results for per-class latency, throughput, lag, memory/storage growth, backpressure, noisy-neighbor isolation, poison events, and recovery time.
- End-to-end lineage evidence from accepted claim through graph snapshot and projection to delivery/notice, without prohibited identity or evidence leakage.

## Release-blocking failures

Release is blocked by non-atomic idempotency; last-write-wins on governed state; an undocumented ordering/consistency assumption; missing source or method version; unreproducible consequential derivation; graph inference that mutates claims or identity; stale/partial output presented as complete; dropped or indefinitely unowned poison work; fail-open backlog behavior; inability to invalidate dependencies; restore that resurrects revoked state; or a partial failure with ambiguous external effects.

## Technology-selection boundary

This contract does not choose event sourcing, database type, transaction model, graph engine, queue, stream processor, cache, workflow system, consistency protocol, storage format, or language. A conventional transactional design is acceptable if it demonstrates the same authoritative ownership, idempotency, ordering, versioning, replay, backpressure, partial-failure, privacy and restore contracts. Technology cannot make an empirical trust heuristic valid by itself.

## Standards used as mechanism references

- [HTTP Semantics, RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html) distinguishes standardized idempotent request methods; application commands still need explicit idempotency and conflict semantics.
- [CloudEvents 1.0.2](https://github.com/cloudevents/spec/blob/v1.0.2/cloudevents/spec.md) offers portable event-context fields. It neither guarantees ordering/exactly-once delivery nor selects RataHQ event meaning.
