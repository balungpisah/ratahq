---
type: Contract
title: Application API and event contract
description: Edge applications integrate through versioned commands, queries, asynchronous operations, and privacy-scoped events with explicit retry, failure, and compatibility semantics.
tags:
  - architecture
  - api
  - events
  - integrations
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Application API and event contract

The application shell serves many independently registered applications without letting any one of them redefine RataHQ concepts or see another application's identifiers. It exposes capabilities owned by internal modules; it is not a bypass around identity, admission, graph eligibility, disclosure, governance, or lifecycle contracts.

## Request envelope and resource identity

Every request is authenticated as one registered application and carries request ID, tenant/application context, API contract version, operation, declared purpose, actor/session or delegated subject context when applicable, idempotency key for retryable mutations, expected resource revision where applicable, accepted response version, and trace correlation. The server derives authoritative application/tenant/audience from the credential rather than trusting caller-supplied values.

Resource IDs are opaque, never reassigned, and scoped where disclosure requires it. Subject references exposed to an application are application-scoped handles, not canonical `SubjectId` values or another application's provider subject. URLs, errors, pagination cursors, timing, counts, rate-limit state, exports, and event topics must not enable cross-application enumeration.

## Commands, queries, and asynchronous operations

Commands express intent to create or transition one governed resource; clients do not upload a replacement server record. Every command performs authentication, authorization, schema/semantic validation, lifecycle precondition and optimistic revision checks, then returns a durable result with resource/operation ID and revision or one explicit refusal. Bulk commands retain a result for every submitted item and never present partial acceptance as atomic success.

Queries declare fields, filters, purpose, recipient/proposition where applicable, page size and consistency/freshness requirement. Server-side authorization filters both rows and fields before pagination/counting so totals and cursors do not leak protected existence. Search never becomes a hidden identity-link or Common-standing directory. A response states source watermark, generated time, completeness, staleness, policy/schema/method versions where material, and lifecycle state.

Long-running ingestion, export, graph, projection, deletion, backfill and reconciliation return an operation resource with state `accepted`, `running`, `blocked`, `partially-complete`, `succeeded`, `failed`, `cancelled`, or `expired`; progress and per-item outcomes; authorization/freshness; retry/cancel semantics; result expiry; and safe error detail. Polling or event notification does not create a second operation. Cancellation is best-effort and reports effects already committed.

## Idempotency, concurrency, and retry

Every retryable mutation accepts an application-scoped idempotency key. The server atomically records the key, normalized command digest, operation/result, and retention deadline with the first authoritative effect. Same key and content returns the original result, including an in-progress operation; same key with different content returns conflict. Clients retain a key until a terminal result and query status after an ambiguous timeout.

Conditional mutation uses explicit resource revision or HTTP preconditions where appropriate. A stale revision returns conflict with a safe current-version reference; the server never performs an invisible last-write-wins merge of policy, grants, bindings, claims, disputes, consent, recipient assurance, or lifecycle state.

Retries are permitted only for documented outcomes and use bounded exponential delay with jitter and a server retry hint where safe. Authentication/authorization denial, semantic validation, idempotency mismatch, lifecycle conflict, and categorical prohibition are not blindly retried. Network timeout is an unknown outcome, not proof that the operation did not commit.

## Errors and partial failure

All failures use a stable machine category, human-safe title/detail, request/operation identity, retriable flag and condition, and optional field violations or contest/recovery link. Categories distinguish invalid request, unauthenticated, denied, challenge, not found/non-enumerating, conflict, precondition failure, rate limited, dependency unavailable, stale, partial, and internal failure. Sensitive policy, identity, security, cross-tenant, and evidence details are redacted consistently.

For batch and fan-out operations, transport success does not imply item success. The response states submitted, accepted, rejected, conflicted, pending, and unavailable counts plus a durable per-item result. Items never disappear because a worker, provider, region, or webhook failed. Compensation and reconciliation are explicit follow-up events.

## Rate limit and abuse contract

Rate limits and quotas are scoped by application/tenant, credential or actor, operation class, target/protected population, and infrastructure risk. They cover login/link/recovery, writes, reads/search, derivation, export, and event delivery independently. Limit responses state a safe retry window without exposing other tenants' load. Layered abuse controls may slow, challenge, restrict, or suspend; they do not silently sample evidence, alter trust values, or make paid traffic semantically privileged.

Subject rights, revocation, compromise response, invalidation, and consequential notices have protected capacity and emergency procedures. Overload yields explicit rate-limited or unavailable outcomes and backpressure; a stale or partial response is not substituted as current.

## Webhook and event delivery

An application subscribes only to approved event types, resources, purposes, fields, tenant/application scope, destination, and data classification. Subscription creation and destination/key changes require fresh application authorization and endpoint-control verification. A wildcard topic never bypasses object authorization, and an event does not contain another application's handle or hidden identity linkage.

Events use a stable event ID, type, source, subject/resource handle, event/schema version, occurred/effective and recorded time where distinct, application/tenant scope, causation/correlation, data classification, and minimal payload or authorized retrieval reference. Delivery is **at least once**: duplicates, delays and out-of-order arrival are expected. No exactly-once claim is made across the recipient boundary.

Each webhook delivery is authenticated with a rotatable application/destination-bound key or mutually authenticated channel, includes a bounded timestamp and delivery ID, and is protected against payload alteration and replay. Signature input and canonicalization are versioned. Receivers verify before processing, deduplicate by event ID, order only within declared streams, and acknowledge with the documented status before the deadline.

Retry uses bounded exponential delay with jitter, maximum age/attempts, destination-specific concurrency and circuit breaking. Permanent rejection, repeated timeout, subscription suspension, or retry exhaustion enters an owned dead-letter/reconciliation state and notifies the accountable operator. A pull/catch-up API can reconcile from an authorized cursor/watermark without granting historical events outside the subscription's current and historical authorization. Deletion/erasure can reduce retained payload while preserving a minimal governed delivery tombstone.

Provider callbacks and inbound webhooks are untrusted external commands. They validate sender/destination, signature, timestamp, nonce/event identity, issuer/application namespace, schema version, authorization, idempotency, and lifecycle preconditions before affecting authoritative state. Provider “user deleted,” “credential revoked,” or similar events enter the explicit binding/claim lifecycle and never directly erase a RataHQ context.

## API version and deprecation policy

Compatibility is defined per command, query, resource representation, error vocabulary and event schema. Additive optional fields may appear only when clients are required to ignore unknown fields safely. Removing, renaming, changing type/meaning/default, tightening previously accepted input, changing identifier scope, or changing failure/retry semantics is breaking and requires a new version or negotiated capability.

Every release publishes machine-readable schemas, semantic changelog, supported versions, security advisories, migration guide, conformance fixtures, deprecation start, replacement and end-of-support date. Deprecation notice reaches registered operators and usage inventory identifies active clients. Security or constitutional prohibition may require accelerated retirement, but it still supplies explicit refusal, notice, migration/exit path where safe, and accountable decision evidence. Servers do not silently reinterpret old evidence or events under new semantics.

Event consumers can overlap old/new schemas and destination keys during a bounded migration. Producers retain replay or transformation evidence for the supported recovery horizon. Unknown event type/version is quarantined and surfaced, never guessed or dropped as success.

## Integration onboarding and conformance

Before production, an application demonstrates registration and credential rotation; tenant and subject-handle isolation; link/login/recovery redirects; idempotent command retry; revision conflict; pagination under authorization; rate limiting/backoff; duplicate/out-of-order event handling; webhook signature/key rotation; dead-letter/catch-up; lifecycle notice; data export/deletion; and provider/application outage. Consequential consumers additionally satisfy the [edge application contract](../trust/edge-application-contract.md), proposition classification, recipient assurance, explanation, contest and remedy.

## Required production evidence

- Versioned interface schemas, generated compatibility diffs, contract/conformance fixtures, supported-version inventory, and tested client migration/deprecation rehearsals.
- Fault-injection tests for timeout-before/after commit, duplicate commands/events, reordered/gapped streams, stale revisions, partial batches, rate-limit storms, provider/webhook outage, invalid signatures, replay, key rotation, and catch-up after retention boundaries.
- Authorization and privacy tests for field/row filtering, cursor/count/timing leakage, cross-tenant handles, webhook topics, exports, errors, support access, and unbound/conflicted identities.
- Measured service objectives for request latency/error, operation age, queue/backpressure, webhook delay/success/retry age, dead letters, revocation/notice delivery, and deprecation adoption.
- An application capability and data-flow inventory tying every endpoint/event to its owning module, policy decision, authoritative effect, audit record, and release owner.

## Release-blocking failures

Release is blocked by a mutation without idempotency or conflict semantics; caller-controlled tenant identity; globally enumerable subject identifiers; silent partial result; undocumented consistency/freshness; retry that can duplicate an effect; rate limiting that changes semantic output; unsigned or replayable webhook; unowned dead letter; event authorization wider than its subscription; breaking change without a version/deprecation path; inability to identify affected clients; or an API route that bypasses an owning module.

## Technology-selection boundary

This contract was originally technology-neutral: it did not itself require REST, GraphQL, gRPC, a particular event format, gateway, queue, signing algorithm, schema registry, SDK language, or webhook vendor. The later [multi-application integration protocol decision](multi-application-integration-protocol-decision.md) now selects OpenAPI 3.1.2/JSON Schema 2020-12 REST/JSON, a narrow RataHQ OAuth authorization server, RFC 9457 problems, durable command receipts, CloudEvents 1.0.2 webhooks described by AsyncAPI 3.1.0, an RFC 9421/RFC 9530 integrity profile, explicit compatibility rules and thin SDKs. Gateway, broker, schema-registry product, first SDK languages, production OAuth-AS implementation, ingress topology and dependency admission remain open. The selected technology must preserve every semantic guarantee in this card and does not authorize implementation or production.

## Standards used as mechanism references

- [HTTP Semantics, RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html) informs method, conditional request, and retry semantics but does not make arbitrary application commands idempotent.
- [Problem Details for HTTP APIs, RFC 9457](https://www.rfc-editor.org/rfc/rfc9457.html) supplies an extensible error representation; safe RataHQ categories and redaction remain product responsibilities.
- [CloudEvents 1.0.2](https://github.com/cloudevents/spec/blob/v1.0.2/cloudevents/spec.md) is the selected interoperable envelope, not an ordering or exactly-once guarantee.
- [HTTP Message Signatures, RFC 9421](https://www.rfc-editor.org/rfc/rfc9421.html) plus [Digest Fields, RFC 9530](https://www.rfc-editor.org/rfc/rfc9530.html) are the selected webhook integrity format; the RataHQ profile, custody, replay bounds, destination binding, rotation and implementation conformance remain product responsibilities.
