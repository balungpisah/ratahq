---
type: Decision
title: API schema evolution and retention
description: Observable success, failure, event, authority, identity, limit, and acknowledgement semantics evolve under one explicit compatibility registry with purpose-bounded non-reconstructive history.
tags:
  - architecture
  - api
  - schema
  - compatibility
  - retention
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# API schema evolution and retention

Compatibility is what an authorized client can observe and act upon, not merely whether JSON still parses. Wire schema, error and retry behavior, event selection, privacy enforcement, identifier scope, limits, acknowledgement, and retirement all belong to the contract. Machine schema diff is necessary but cannot discover every semantic break; accountable semantic review is mandatory.

## Versioned release authority

Each release has one content-addressed contract bundle containing OpenAPI, JSON Schema, AsyncAPI/event schemas, problem types and codes, lifecycle/operation projections, signature profile, limits profile, conformance fixtures, semantic change registry, migration guide, supported-version/deprecation record, and SDK-generation inputs. The committed bundle is authoritative over Rust derives, server annotations, generated documentation, and SDKs.

A release decision records old and new bundle digest, affected endpoints/events/clients, machine diff, semantic classification, privacy/security review, owner, rollout/rollback plan, notice, support boundary, and evidence. Any observable change omitted from that registry blocks release.

## Compatibility taxonomy

| Change class | Default classification and required behavior |
| --- | --- |
| Optional response field | Additive only at a named extension point where unknown-field fixtures prove clients ignore it safely; otherwise breaking |
| Request field, validation, default, null, unit, time or normalization | Adding optional input is coordination-sensitive and cannot alter omitted behavior; required input, narrowed range, changed validation/default/null/unit/time/Unicode meaning is breaking |
| Identifier or authority scope | Any change to tenant/application/subscription/subject/resource/operation scope, opacity, uniqueness, binding, audience, permission, or ownership is breaking and requires migration/non-correlation fixtures |
| HTTP status or operation state | Adding, removing, remapping, or changing terminality/transition meaning is breaking, even when the body still parses |
| Problem type or machine error code | Adding is additive only in an explicitly open documented namespace with unknown-code fixtures and unchanged status/retry meaning; otherwise addition, removal, rename, remap, or changed redaction is breaking |
| Retry and backoff | Any change to `retriable`, retry condition, idempotency expectation, `Retry-After`, backoff, attempt/age limit, unknown-commit handling, or terminality is breaking |
| Rate/resource limit | A reduction, new dimension, changed quota scope, pagination/cursor bound, payload/response/time limit, priority, or overload behavior is breaking unless the prior contract explicitly published the bound as dynamic and the new value remains inside that bound |
| Event schema or meaning | Field rules follow response rules; changed event type meaning, ordering/revision semantics, data class, purpose, resource scope, or retention is breaking |
| New event type | Opt-in only. It is not delivered to an existing subscription until an authorized subscription revision explicitly adds the type and supported schema range; wildcard resolves once to a versioned explicit approved set and never means future automatic enrollment |
| Event acknowledgement | Changing accepted status, response deadline, durable-inbox requirement, duplicate response, retry-on-status rule, or distinction between receipt and business application/remedy is breaking |
| Control-notice channel or acknowledgement | Changing `notice_channel_id` binding/ownership, `notice_id` stability, attempt identity, signed headers/components/tag, ordinary-versus-notice inbox routing, target/controller recovery, accepted receipt statuses, action-receipt semantics, expiry, or post-revocation authority is breaking; it can never silently fall back to `subscription_id` or an ordinary data grant |
| Privacy or authority tightening | Behavior-breaking even when immediately necessary for safety or constitutional correctness; it follows the emergency enforcement contract below and is never mislabeled compatible |
| Disclosure expansion or weakened authority | Prohibited without new authority and purpose review; a version bump cannot legalize or legitimize it |
| Deprecation or emergency retirement | Breaking at removal. Ordinary retirement requires replacement, usage inventory, notice and support window; emergency retirement may be immediate only through the recorded exception below |

A behavior is not made additive by hiding it behind `404`, returning less data, changing timing, or updating generated SDKs. Server, documentation, examples, fixtures, and SDKs must agree on error, retry, status, event, limit, and acknowledgement behavior.

## Event subscription negotiation

Every subscription revision records an explicit allowlist of event types, a supported schema range per type, the governed catalog version used to resolve it, and a digest of that resolved approved set. If a request uses wildcard syntax, the server resolves it once during authorized creation or revision and freezes the resulting set. Wildcard never denotes a live category, and a type defined after that revision never joins the set automatically. Adding a type or widening its schema range requires a new authorized subscription revision and resolved-set digest; ordinary API or schema version negotiation cannot silently perform that opt-in. No future-category enrollment capability is selected. AsyncAPI subscription schemas, examples, migration fixtures, server projections, and SDKs expose the same resolved set/digest and cannot encode a live wildcard.

Receivers must quarantine and visibly report an unknown type/version; they may acknowledge durable quarantine according to the existing version's transport contract so one unknown event does not prevent durable inbox acceptance. The affected ordered-stream position remains unresolved and cannot advance its reconciliation watermark until the receiver processes the supported representation or receives a terminal reconciliation item under the [event delivery security and control-notice contract](event-delivery-security-and-control-notices.md). Unrelated declared streams may continue independently.

A breaking event migration may overlap old/new event schemas and signature keys for a bounded period. The producer records which representation was sent for each subscription and never transforms erased or unauthorized detail merely to satisfy an old consumer.

## Event ordering and reconciliation evolution

The event contract's public resource revision, declared stream/sequence, cursor binding, contiguous-watermark, gap, and terminal reconciliation semantics are observable API behavior. Adding or removing one of those fields; changing whether it is optional; changing its application/subscription/resource/stream/epoch scope; resetting or skipping a sequence outside the declared rule; changing cursor binding or advancement; changing retained catch-up bounds; or changing `current-state`, `tombstone`, or `unavailable` closure meaning is breaking. There is no global order to preserve or introduce inside an existing contract line.

Every event-contract migration fixture therefore includes old and new receivers processing duplicate, reordered, late, missing, unknown-version, erased, and control-notice cases. It proves that an old subscription's approved set is unchanged; two subscriptions expose independently scoped aliases/counters/cursors; a cursor never advances across an unresolved gap; retained catch-up is bounded and checked under current authorization; expiry yields only the declared current-state, tombstone, or unavailable result; and an independent mandatory control notice is deliverable even while ordinary data is denied or blocked.

The control-notice contract evolves as its own protocol line. Every supported release bundle freezes the `ControlNoticeChannel` schema, immutable application/environment/former-recipient binding, `ratahq-notice-channel-id` header, stable `notice_id`, fresh attempt `delivery_id`, exact signed-component order and tag, signing metadata and replay bounds, shared-endpoint discrimination, receipt status taxonomy, `NoticeActionReceipt`, target/controller recovery, operator fallback, expiry, and restore behavior. An old receiver is never made to interpret a notice under the ordinary `ratahq-subscription-id` profile. A security-driven tightening remains behavior-breaking under the emergency rule, but cannot restore ordinary data authority or remove an outstanding negative-instruction duty merely to preserve compatibility.

## Privacy and authority tightening

Tightening current authorization, disclosure, identity scope, retention, or security can break a consumer while still being mandatory. The classification remains **behavior-breaking**. An immediate enforcement exception requires:

- an authorized, recorded security/constitutional decision with threat or invalid-authority evidence, affected contract versions and applications, start time, review/expiry, and accountable owner;
- the least disruptive safe enforcement, preserving non-enumeration and returning a stable typed problem/status rather than silently changing meaning;
- explicit retryability/backoff (normally non-retryable until the client remediates), a safe remediation/migration/exit path, client inventory, notification when safe, and affected-person/recipient remedy;
- monitoring for repeated retries, inference leakage, duplicate effects, inaccessible rights or control notices, and an incident path;
- a follow-up contract release and fixture even when the unsafe behavior can never be restored.

Rollback never means reinstating disclosure or authority known to be unsafe. If the exception is invalid or overbroad, rollback narrows the enforcement to the last proven-safe rule and remedies people or applications harmed by the overreach.

## Deprecation and emergency retirement

Ordinary deprecation publishes start, replacement, migration guide, active-client inventory, direct notice, adoption telemetry, last supported date, and removal evidence. It preserves the old contract only while doing so remains authorized and safe.

Emergency retirement is an incident/governance transition, not an undocumented deployment. The decision identifies the vulnerable or prohibited versions/capabilities, reason, authority, effective deadline (including immediate), typed failure returned thereafter, data and rights impact, safe export/exit or replacement where possible, application and affected-person notice, support/remedy, evidence preservation, review date, and closure. Clients never fall back automatically to an older or broader contract.

## Purpose-bounded schema-coordinate retention

There is no indefinite per-operation, per-event, or per-person compatibility history. Public contract bundles and schemas may remain in a non-personal archive because they describe public interfaces. Linkable record-level coordinates follow a separate purpose-specific schedule.

| Record | Permitted purpose and trigger | Detail expiry and minimal remainder |
| --- | --- | --- |
| Command/idempotency result | Safe retry, unknown-commit resolution, contest and bounded audit from command acceptance | After the published retry/contest/accountability horizon, remove request/result/resource/subject detail; if replay suppression still has a current purpose, retain only an application-scoped keyed lookup token, contract major/schema digest, coarse disposition class, and final expiry |
| Ordinary event/fan-out | Delivery, catch-up, gap reconciliation and bounded recipient dispute from event creation | Erase payload, subject/resource, internal causation and exact timing at the governed horizon; a needed tombstone contains only subscription-scoped keyed event/position token, affected public sequence range, public schema digest, coarse delivered/not-delivered/erased disposition, and expiry, and cannot reveal an undisclosed resource |
| Delivery attempt | Replay defense and operational/incident evidence from attempt | Remove target detail, response body and precise timing when no longer needed; a bounded attempt tombstone retains scoped keyed delivery token, coarse outcome/key epoch and expiry |
| Control-notice channel | Deliver a continuing negative instruction to the exact former recipient from channel creation or first qualifying disclosure | While a duty is live, retain only immutable application/environment/former-recipient binding, opaque `notice_channel_id`, current/retired target revision, endpoint-control and recovery metadata, signing profile/metadata epoch, lifecycle, and finite expiry. After all obligations, contest, remedy, and accountability close, erase target/controller and channel detail; retain only a non-reconstructive scoped disposition tombstone or nothing |
| Control notice | Discharge and prove receipt/remedy for one continuing recipient duty from obligation creation | Keep minimized stable `notice_id`, required action, attempt/receipt/action-remedy state, key/target revision, and deadlines only until the duty, contest, and required accountability horizon closes; then retain a non-reconstructive channel-scoped disposition tombstone or nothing, as the governing schedule permits |
| Public schema/release bundle | Interpret a supported or historically contested public contract from release | Content-addressed public schema and semantic registry may outlive record detail because they contain no event, operation, subject, recipient, or behavioral occurrence |

A non-reconstructive tombstone contains no canonical `SubjectId`, external subject/resource handle, raw payload, evidence, graph/rating data, internal event/operation/trace ID, recipient target/controller, free text, exact timestamp, or globally stable identifier. It is accessible only by exact application/subscription- or application/control-notice-channel-scoped keyed lookup for the retained purpose, is excluded from search/analytics/graph construction, and expires or becomes unusable when its scoped lookup secret is destroyed. Coarse time or disposition is retained only when necessity is documented. A live former-recipient channel needed for an outstanding duty is not mislabeled a tombstone: its exceptional target/controller retention is explicit, access-restricted, purpose-bounded, finite, and incapable of authorizing ordinary data.

Retention schedules name accountable owner, purpose, trigger, maximum horizon, legal/independent duty, field set, query surface, access, erasure/hold behavior, backups/restores, and verification. Numeric horizons are release/configuration decisions that must be finite and tested before production; absence of a selected value fails closed rather than becoming forever.

Erasure, exit, revocation, or source loss can shorten or minimize record detail before the ordinary horizon. They do not remove a still-authorized replay-suppression or control-notice obligation, and that narrow remainder cannot authorize data replay, identity linkage, graph use, or disclosure. Restore reapplies expiry and tombstones before delivery or query resumes.

## Migration and verification

Each compatibility decision has positive and negative fixtures for old client/new server, new client/old server where supported, rolling producer/consumer versions, unknown fields/codes/types, changed status/retry/ack behavior, reduced authorization, new identity scope, limit reduction, emergency retirement, and record erasure. Control-notice fixtures additionally cover signed delivery after data-grant revocation and ordinary-subscription suspension; forbidden substitution of `subscription_id`; channel/notice/attempt deduplication; shared-endpoint profile separation; application/endpoint deletion; cross-channel and old/revoked-key replay; controller/key compromise; exact receipt versus action remedy; expiry/operator fallback; and restore without ordinary authority. Traffic shadowing or replay uses only authorized minimized fixtures and cannot silently retain production payloads.

SDKs expose open vocabularies as non-exhaustive/unknown-preserving types, distinguish typed failures and unknown commit, do not invent retries, and surface subscription opt-in and deprecation. An SDK release is a transport aid, not proof of server compatibility or authority.

## Release-blocking failures

Release is blocked by a change absent from the semantic registry; error/status/retry/backoff/ack behavior treated as implementation detail; automatic delivery of a new event type, including through a wildcard or live category; privacy tightening called compatible; changed identifier, revision, stream, sequence, cursor, watermark, gap, retention-closure, or authority scope without a versioned migration; cursor advance across an unresolved or quarantined position; a control-notice profile that is omitted from the release bundle, substituted with `subscription_id`, ambiguous at a shared endpoint, dependent on an ordinary grant, or unable to authenticate after application/subscription revocation; reduced limits outside a published dynamic bound; emergency retirement without typed failure, authority, notice and remedy; a generated SDK that hides unknowns or retries blindly; or record-level schema coordinates retained without a finite purpose, horizon, minimal field set and non-reconstruction test.

## Limits of this decision

This card selects evolution semantics, not a schema-registry vendor, gateway, deployment mechanism, numeric limit, retention duration, SDK language, or legal basis. Machine diff cannot prove semantic compatibility, and a retained public schema cannot reconstruct a record whose identifying and payload coordinates have been erased.
