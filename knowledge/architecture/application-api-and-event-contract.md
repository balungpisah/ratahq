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

Every request is authenticated as one registered application and carries request ID, tenant/application context, API contract version, operation, declared purpose, exactly one applicable principal variant—human actor/session/delegation or subjectless workload principal/grant—idempotency key for retryable mutations, expected resource revision where applicable, accepted response version, and trace correlation. The server derives authoritative application/tenant/audience from registration rather than trusting caller-supplied values. Client authentication alone is never authorization; a workload request has no fake/null `SubjectId` or membership, and the disjoint principal variants cannot convert.

Resource IDs are opaque, never reassigned, and scoped where disclosure requires it. Subject references exposed to an application are application-scoped handles, not canonical `SubjectId` values or another application's provider subject. URLs, errors, pagination cursors, timing, counts, rate-limit state, exports, and event topics must not enable cross-application enumeration.

## Commands, queries, and asynchronous operations

Commands express intent to create or transition one governed resource; clients do not upload a replacement server record. Every command performs authentication, authorization, schema/semantic validation, lifecycle precondition and optimistic revision checks, then returns a durable result with resource/operation ID and revision or one explicit refusal. Bulk commands retain a result for every submitted item and never present partial acceptance as atomic success.

Queries declare fields, filters, purpose, recipient/proposition where applicable, page size and consistency/freshness requirement. Server-side authorization filters both rows and fields before pagination/counting so totals and cursors do not leak protected existence. Search never becomes a hidden identity-link or Common-standing directory. A response states source watermark, generated time, completeness, staleness, policy/schema/method versions where material, and lifecycle state.

Long-running ingestion, export, graph, projection, deletion, backfill and reconciliation return the canonical [Operation resource](operation-receipt-and-effect-lifecycle.md). It exposes that card's authoritative `phase`, `effect_knowledge`, `final_outcome`, revision, retryability, safe reason/remedy and observation token; a compact `status`, when needed, is only the total derived projection defined there. Progress, per-item outcomes, authorization/freshness, retry/cancel semantics and result expiry are projections of the same aggregate. `partially-complete` is permitted only as the derived summary of a qualifying parent batch, never as a child or standalone Operation state. A challenge, dependency or rate condition is an annotation, never `blocked` state. Polling or event notification does not create or advance a second operation. Cancellation records the canonical `cancellation-requested` annotation once commit may have begun and never reports a committed effect as cancelled.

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

An application subscribes only to approved event types and schema ranges, resources, purposes, fields, tenant/application scope, destination, and data classification. Every subscription revision stores the explicit resolved event-type set, schema range per type, catalog version, and set digest. Wildcard syntax is resolved once to that versioned explicit set and then frozen; it never denotes a live category, and a type defined later never joins automatically. Adding a type or widening its schema range requires a new authorized subscription revision. Subscription creation and destination/key changes require fresh application authorization, endpoint-control verification, and hostile-destination validation. A topic never bypasses object authorization, and an event does not contain another application's handle or hidden identity linkage.

The canonical internal event, operation, causation, and trace coordinates never cross the public boundary. Each subscription fan-out receives independently random external event, causal, and operation handles; the external event ID is retry-stable only inside that subscription. CloudEvents uniqueness is **(`source`, `id`)**, and receiver event deduplication uses (`source`, `subscription_id`, `id`) rather than `id` alone. A new unpredictable `delivery_id` identifies each HTTP attempt. Thus one internal event sent to two applications exposes no equal identifier join key, while a retry to one subscription retains the same event identity and a different attempt identity.

Every delivery binds the exact raw body, registered public target, `subscription_id`, and `delivery_id` under the exact RFC 9421/RFC 9530 profile in [event delivery security and control notices](event-delivery-security-and-control-notices.md). That contract fixes label, algorithm identifier, component order and parameters, target reconstruction, metadata issuer/schema/trust/cache, rotation/revocation/compromise, receiver inbox keys, and connection-time DNS/IP pinning. Redirects and credentials are forbidden; connect/TLS/first-byte/total/header/body work is bounded. A receiver verifies those controls before parsing business data and acknowledges only after durable inbox acceptance.

Delivery is **at least once**: duplicates, delays and out-of-order arrival are expected. No exactly-once claim is made across the recipient boundary. Retry uses bounded exponential delay with jitter, maximum age/attempts, destination-specific concurrency and circuit breaking. Permanent rejection, repeated timeout, subscription suspension, or retry exhaustion enters an owned dead-letter/reconciliation state and notifies the accountable operator.

An event may carry a subscription-scoped public resource `ratahqrevision`. It carries `ratahqstream` and contiguous `ratahqsequence` together only for a declared ordered stream. Resource, stream, revision, sequence, event, operation, causation, and reconciliation-cursor coordinates are independently scoped per application/subscription and reveal no canonical or cross-recipient coordinate. Ordering exists only inside the declared stream/epoch or one disclosed resource projection; there is no global order, and webhook arrival order is not authority.

The pull/catch-up contract returns an opaque cursor plus per-stream contiguous watermarks and bounded typed items. A later sequence mechanically exposes a missing range, and neither server nor receiver advances the affected watermark across a missing, quarantined, or otherwise unresolved position. While detail remains retained and currently authorized, catch-up returns the authorized event. Otherwise an exact `current-state`, minimized `tombstone`, or non-enumerating `unavailable` item closes the already observable position/range; erased payload is never reconstructed. Current application/subscription/grant/purpose/resource/field/policy authority is rechecked at event selection, payload construction, delayed dispatch, catch-up, and current-state response.

Receivers durably deduplicate retries; quarantine unknown type/version without advancing the affected watermark; do not let a late or lower-revision event roll state back; and atomically store applied event/revision/sequence with their local effect when they require exactly-once local behavior. Lifecycle/control notices use an independent obligation and acknowledgement path: an ordinary gap, cursor, quarantine, retention expiry, or revoked data grant cannot block the minimized notice, and the notice neither advances the ordinary watermark nor restores data authority.

Ordinary pull/catch-up requires current authorization at retrieval. Suspension or revocation denies full historical event recovery even if it was once authorized. It does not suppress a separately authorized, minimized lifecycle/control-notice obligation: revocation, erasure, invalidation, safety stop-use, or correction notices use independent protected capacity, acknowledgement, retry, expiry, remedy, and post-revocation authority. The notice reveals no new data and cannot restore API access or a grant. Application/endpoint deletion preserves only the purpose-bounded delivery/contact and tombstone evidence needed to discharge an outstanding obligation.

Provider callbacks and inbound webhooks are untrusted external commands. They validate sender/destination, signature, timestamp, nonce/event identity, issuer/application namespace, schema version, authorization, idempotency, and lifecycle preconditions before affecting authoritative state. Provider “user deleted,” “credential revoked,” or similar events enter the explicit binding/claim lifecycle and never directly erase a RataHQ context.

## API version and deprecation policy

Compatibility is defined per command, query, resource, success and failure representation, HTTP status, operation transition, problem type/code, retryability/backoff, limit, identifier and authority scope, event type/schema/subscription, and receiver acknowledgement. [API schema evolution and retention](api-schema-evolution-and-retention.md) classifies these observable semantics in one registry. Additive optional fields are allowed only at named extension points with unknown-field fixtures. Removing, renaming, changing type/meaning/default, tightening input, changing status/terminality/retry, changing identity or authority scope, reducing a limit outside a published dynamic bound, or changing acknowledgement behavior is breaking.

Privacy, authorization, or security tightening is also behavior-breaking even when it must take effect immediately. It may bypass an ordinary compatibility window only through a recorded, scoped and expiring security/constitutional exception with a typed failure, explicit retry behavior, affected-client inventory, notice when safe, remediation/exit, monitoring, and remedy. It is never mislabeled compatible, and rollback never reinstates known-unsafe access.

Every release publishes a content-addressed schema/fixture bundle, semantic changelog, supported versions, security advisories, migration guide, deprecation start, replacement and end-of-support date. Deprecation notice reaches registered operators and usage inventory identifies active clients. Emergency retirement remains an accountable incident/governance transition with explicit refusal, authority, notice, migration/exit where safe, and remedy. Servers do not silently reinterpret old evidence or events under new semantics.

Event consumers can overlap old/new schemas and destination keys during a bounded migration. New event types require an authorized subscription revision that explicitly opts in and freezes a new resolved-set digest; neither wildcard nor version negotiation auto-enrolls them. Unknown event type/version is durably quarantined and surfaced under the existing acknowledgement contract, never guessed, applied, silently dropped, or used to advance its ordered stream; unrelated declared streams may continue.

Public content-addressed contract bundles may remain as non-personal history. Per-operation, per-event, per-attempt, and per-notice schema coordinates never remain indefinitely: a purpose-specific finite schedule erases payload and linkable detail, retaining at most an application/subscription-scoped non-reconstructive lookup tombstone for bounded retry, contest, delivery, security, or remedy. Such a tombstone contains no subject/resource, payload, canonical internal ID, exact target, free text, or globally joinable identifier; it cannot authorize replay, linkage, graph use, or disclosure.

## Integration onboarding and conformance

Before production, an application demonstrates registration and credential rotation; tenant and subject-handle isolation; link/login/recovery redirects; idempotent command retry; revision conflict; pagination under authorization; rate limiting/backoff; duplicate/out-of-order event handling; two-recipient non-correlation; exact signed subscription/delivery binding; key rotation, revocation and compromise; SSRF/DNS rebinding refusal; dead-letter/catch-up; post-revocation minimized control notice; data export/deletion; compatibility and emergency-retirement behavior; and provider/application outage. Consequential consumers additionally satisfy the [edge application contract](../trust/edge-application-contract.md), proposition classification, recipient assurance, explanation, contest and remedy.

## Required production evidence

- Versioned interface schemas, generated compatibility diffs, semantic change registry, contract/conformance fixtures, supported-version inventory, purpose-bounded coordinate-retention schedule, and tested client migration/deprecation/emergency-retirement rehearsals.
- Fault-injection tests for timeout-before/after commit, duplicate commands/events, two-recipient fan-out, independently scoped revision/stream/sequence/cursor coordinates, reordered/gapped streams, no cursor advance across a gap or unknown version, late/lower-revision refusal, stale revisions, partial batches, rate-limit storms, provider/webhook outage, invalid signatures, cross-subscription replay, key rotation/revocation/compromise, DNS rebinding, ordinary catch-up denial and control-notice delivery after revocation, and current-state/tombstone/unavailable closure after retention boundaries.
- Authorization and privacy tests for field/row filtering, cursor/count/timing leakage, cross-tenant handles, webhook topics, exports, errors, support access, and unbound/conflicted identities.
- Measured service objectives for request latency/error, operation age, queue/backpressure, webhook delay/success/retry age, dead letters, revocation/notice delivery, and deprecation adoption.
- An application capability and data-flow inventory tying every endpoint/event to its owning module, policy decision, authoritative effect, audit record, and release owner.

## Release-blocking failures

Release is blocked by a mutation without idempotency or conflict semantics; a second Operation enum or writable status vocabulary; caller-controlled tenant identity; globally enumerable subject identifiers; client authentication treated as authorization; a workload request with fake/null `SubjectId` or membership; human/workload principal conversion; silent partial result; undocumented consistency/freshness; retry that can duplicate an effect; rate limiting that changes semantic output; an external canonical/cross-subscription event, resource, stream, sequence, or cursor handle; unsigned subscription or delivery identity; ambiguous public-target reconstruction; unbounded or SSRF-capable delivery; unowned dead letter; event authorization wider than its subscription; revoked ordinary catch-up; cursor advance across an unresolved gap; reconstructed erased payload; a mandatory control notice suppressed by revocation, ordinary cursor, or quota; automatic new-event enrollment, including wildcard enrollment; privacy tightening mislabeled compatible; indefinite linkable schema-coordinate retention; a breaking change without a version/deprecation or emergency path; inability to identify affected clients; or an API route that bypasses an owning module.

## Technology-selection boundary

This contract was originally technology-neutral: it did not itself require REST, GraphQL, gRPC, a particular event format, gateway, queue, signing algorithm, schema registry, SDK language, or webhook vendor. The later [multi-application integration protocol decision](multi-application-integration-protocol-decision.md) now selects OpenAPI 3.1.2/JSON Schema 2020-12 REST/JSON, a narrow RataHQ OAuth authorization server, RFC 9457 problems, durable command receipts, CloudEvents 1.0.2 webhooks described by AsyncAPI 3.1.0, an RFC 9421/RFC 9530 integrity profile, explicit compatibility rules and thin SDKs. Gateway, broker, schema-registry product, first SDK languages, production OAuth-AS implementation, ingress topology and dependency admission remain open. The selected technology must preserve every semantic guarantee in this card and does not authorize implementation or production.

## Standards used as mechanism references

- [HTTP Semantics, RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html) informs method, conditional request, and retry semantics but does not make arbitrary application commands idempotent.
- [Problem Details for HTTP APIs, RFC 9457](https://www.rfc-editor.org/rfc/rfc9457.html) supplies an extensible error representation; safe RataHQ categories and redaction remain product responsibilities.
- [CloudEvents 1.0.2](https://github.com/cloudevents/spec/blob/v1.0.2/cloudevents/spec.md) is the selected interoperable envelope, not an ordering or exactly-once guarantee.
- [HTTP Message Signatures, RFC 9421](https://www.rfc-editor.org/rfc/rfc9421.html) plus [Digest Fields, RFC 9530](https://www.rfc-editor.org/rfc/rfc9530.html) are the selected webhook integrity format; the RataHQ profile, custody, replay bounds, destination binding, rotation and implementation conformance remain product responsibilities.
