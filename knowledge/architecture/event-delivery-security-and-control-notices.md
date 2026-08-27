---
type: Contract
title: Event delivery security and control notices
description: Application-scoped event identity, exact signed-delivery binding, hostile-destination controls, and an independent minimized control-notice channel prevent correlation, replay, SSRF, and stale downstream use.
tags:
  - architecture
  - events
  - webhooks
  - security
  - lifecycle
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Event delivery security and control notices

RataHQ delivers ordinary data events at least once and never claims exactly-once application across a recipient boundary. A valid signature proves that the covered request was produced by the holder of a recognized signing key; it does not prove truth, recipient compliance, current authorization, or successful business processing. Event identity, delivery identity, authorization, acknowledgement, and lifecycle remedy are separate facts.

This contract closes four dangerous shortcuts: exposing one internal event key to several applications, signing a body without its intended subscription and attempt, treating a receiver-selected URL as harmless, and revoking the only channel through which a former recipient can be told to stop using stale data.

## Authoritative records and identifier scopes

The canonical `DomainEventId` is an internal audit and outbox coordinate. It is never placed in a public envelope, header, URL, error, cursor, log offered to an application, causation field, or operation field. A fan-out record maps that internal event to separately generated external coordinates without making the mapping queryable by applications.

| Coordinate | Generation and scope | Stability and disclosure rule |
| --- | --- | --- |
| `subscription_id` | Cryptographically unpredictable opaque value generated for one application subscription in one registered application/environment | Stable for that subscription; never reused after deletion; disclosed only to its owning application and the exact delivery endpoint |
| CloudEvents `id` | Independently random external event ID generated per subscription fan-out | Reused for retries and reconciliation only inside that subscription; a different subscription receives an unrelated value for the same internal event |
| CloudEvents `source` | Issuer-controlled URI identifying the RataHQ environment and registered application event source | Stable within that public source; contains no canonical subject, tenant-secret, or internal event coordinate |
| `delivery_id` | Independently random value generated for one HTTP attempt | Never reused, including for a retry of the same event; binds replay detection and attempt evidence |
| external causation handle | Random alias emitted only when the subscriber is authorized to follow a causal chain | Stable only for that application and subscription chain; never equals an internal operation, event, trace, or another subscription's alias |
| external operation handle | Application- and subscription-scoped alias for an operation already visible to that application | Never a canonical operation ID and never reusable as a cross-application join key |
| public resource revision | Optional positive integer emitted as `ratahqrevision` for one disclosed resource projection | Monotonic only for that resource alias inside one application/subscription/schema epoch; allocated independently from internal revisions and every other subscription |
| declared stream and sequence | Opaque random `ratahqstream` plus positive integer `ratahqsequence`, which must appear together | Sequence is contiguous only among ordinary disclosure positions selected for that exact application/subscription/stream epoch; the pair is retry-stable and never comparable with another stream |
| reconciliation cursor | Opaque authenticated token returned by pull/catch-up, not an event ID | Bound to application, subscription revision, approved event-set digest, purpose, filter/schema ranges, authorization cut, expiry, and contiguous watermarks; never accepted under another binding |

CloudEvents uniqueness is the tuple **(`source`, `id`)**. Receivers must not treat `id` alone as globally unique. Event-level durable inbox deduplication uses (`source`, `subscription_id`, `id`); attempt-level replay evidence uses (`source`, `subscription_id`, `delivery_id`). The receiver compares the signed header values with its configured subscription and rejects an unknown combination before parsing the event as business data.

Internal audit may retain a governed mapping from `DomainEventId` to fan-out records for reconciliation. That authority does not permit exposing or deriving a common external identifier. A coincidentally equal revision or sequence integer has no meaning without its unequal resource/stream and subscription aliases and is not a cross-recipient coordinate. Trace headers are freshly generated or redacted at the public boundary and cannot restore the internal join key.

## Non-correlation and retry fixtures

The conformance suite contains at least these destructive fixtures:

1. **Two-recipient fan-out.** One `DomainEventId` is delivered to application A/subscription A and application B/subscription B. Their `subscription_id`, (`source`, `id`) pair, `delivery_id`, subject handle, causation handle, operation handle, and cursor are all independently scoped and unequal. Neither public response reveals the internal ID. Public issuer/profile metadata such as an environment signing `keyid` may be equal because it identifies the service, not the event or person. Deleting the event-ID derivation or copying any event-specific external handle between recipients must fail the fixture.
2. **Same-subscription retry.** A timed-out delivery is retried to the same subscription. (`source`, `id`) and the minimized event bytes remain stable; `delivery_id`, signature creation time, nonce, and signature change. An already committed event inbox entry returns the documented acknowledgement without reapplying the business effect.
3. **Shared-endpoint separation.** Two subscriptions intentionally use the same HTTPS target. A correctly signed attempt for subscription A is rejected from subscription B's inbox because the covered `subscription_id` and configured receiver route do not match.

These controls prevent direct identifier equality from becoming a join oracle. They do not promise statistical unlinkability when two authorized recipients collude over public timing or payload facts. Event payloads and time precision therefore remain minimized to the receiving purpose.

## Exact HTTP message-signature profile

The selected delivery profile is CloudEvents 1.0.2 structured JSON over HTTPS with RFC 9530 content digest and RFC 9421 HTTP Message Signatures. The signature label is exactly `ratahq-webhook`. The algorithm identifier is exactly `ed25519`; accepting another algorithm requires a versioned profile and compatibility review rather than opportunistic negotiation.

The sender emits the following headers in addition to ordinary HTTP fields:

- `content-digest` over the exact transmitted body bytes;
- `ratahq-subscription-id` containing the opaque `subscription_id`;
- `ratahq-delivery-id` containing the unique attempt `delivery_id`;
- `signature-input` and `signature` using label `ratahq-webhook`.

The covered components appear in this exact order:

```text
("@method" "@target-uri" "content-digest" "content-type" "ratahq-subscription-id" "ratahq-delivery-id")
```

Required signature parameters are `created`, `expires`, `nonce`, `keyid`, `alg="ed25519"`, and `tag="ratahq-webhook-v1"`. `expires - created` may not exceed 300 seconds, and receiver clock-skew tolerance may not exceed 60 seconds. The receiver rejects an expired, future-out-of-bound, missing, duplicated, differently ordered, unknown-tag, or unknown-algorithm signature. Response and transport maxima remain release constants but must be finite and frozen in the conformance bundle before implementation admission; there is no unbounded default.

The body is parsed only after transport limits, digest, signature, subscription binding, delivery replay, and content-type checks pass. The structured envelope's `id` and `source` are therefore transitively covered by `content-digest`. Header duplication of those fields is forbidden, avoiding two competing values.

### Public target reconstruction

`@target-uri` is the exact normalized public HTTPS destination recorded on the subscription, including scheme, authority, explicit non-default port, path, and query. It is not reconstructed from an internal socket address, reverse-proxy hop, or an arbitrary inbound `Forwarded`/`X-Forwarded-*` header. Before signing, the egress service receives the registered public target through an authenticated internal request from the subscription owner.

If a controlled egress proxy performs the connection, it strips untrusted forwarding metadata, accepts target metadata only over its authenticated internal channel, connects to the validated pinned address, preserves the registered host for TLS SNI and certificate validation, and reports the exact public target back in protected delivery evidence. The receiver verifies `@target-uri` against its configured public endpoint. A mismatch fails closed; operators do not substitute a locally reconstructed URI to make a signature pass.

## Signing metadata, rotation, revocation, and compromise

Each environment publishes a versioned signing metadata document at the preconfigured issuer's `/.well-known/ratahq-webhook-signing-keys.json`. Discovery never follows an issuer supplied by an event. The trust anchor is the operator-configured issuer and environment, authenticated by Web PKI and pinned in the application registration; the document is not authority merely because a JWK parses.

The JSON document contains an exact schema/profile version, canonical issuer, intended audience `ratahq-webhook-receivers`, metadata epoch, issued/next-update times, and a `keys` array. Each public OKP JWK contains `kid`, `kty="OKP"`, `crv="Ed25519"`, `x`, `use="sig"`, `alg="EdDSA"`, activation time, retirement time, status (`prepublished`, `active`, `retiring`, or `revoked`), and optional compromise time/reason code. Duplicate `kid`, wrong issuer/audience/profile, unsupported key type/use/algorithm, invalid time ordering, or rollback of metadata epoch is rejected.

Receivers cache metadata no later than the earlier of its authenticated `next_update` and **300 seconds after successful retrieval**. An unknown `kid` triggers one rate-bounded refresh; failure to obtain current valid metadata fails closed. Normal rotation prepublishes the successor, overlaps old and new keys for at least the maximum live delivery/retry horizon plus the 300-second cache bound and 60-second clock-skew bound, then retires the old key. Retirement accepts signatures created within the declared overlap; revocation does not.

On compromise, the issuer advances the metadata epoch, marks affected keys revoked with the earliest defensible compromise boundary, stops signing, suspends affected delivery if a safe key is unavailable, and reissues pending deliveries under a new key and new `delivery_id`. Receivers reject newly encountered signatures from a revoked key and quarantine previously unprocessed attempts in the affected interval; a durable inbox acknowledgement is not silently undone, but affected business effects enter incident reconciliation. Cache age is never used to overrule explicit compromise evidence. Key publication, rotation, revocation, reissue, and recipient notification are audited and exercised.

## Hostile destination and SSRF contract

Subscription creation, target change, key change, reactivation, and any material DNS/ownership change require fresh application authorization, endpoint-control challenge, and destination revalidation. Validation and every connection enforce all of the following:

- only an absolute `https` URI is allowed; user information, fragments, ambiguous percent encodings, noncanonical host forms, and IP-literal destinations are rejected;
- hostname normalization, public-suffix/ownership policy, port allowlist, CNAME-chain/delegation limit, and certificate name checks use one versioned parser profile;
- all A and AAAA answers are resolved and classified at connection time; if any candidate or CNAME target is loopback, private, link-local, carrier-grade NAT, multicast, unspecified, reserved/documentation, service-mesh/control-plane, cloud-metadata, or otherwise prohibited by the current egress policy, the attempt is rejected;
- the socket connects only to one address from that validated answer set and pins it for the connection; it does not re-resolve between policy check and connect, while TLS SNI and hostname verification continue to use the registered hostname;
- redirects are never followed, destination credentials are never sent or accepted, proxy environment variables cannot reroute the request, and the egress path cannot reach internal administration or metadata networks;
- connect, TLS, first-byte, total-request, response-header, and response-body limits are finite release constants; response bodies are unnecessary and bounded/discarded, and a status outside the acknowledgement contract is failure;
- DNS, certificate, endpoint ownership, resolved network class, or registered target change invalidates prior validation and suspends delivery until revalidated.

Endpoint verification proves control of the challenged destination at that time, not that the operator is trustworthy or authorized to receive arbitrary data. Authorization and payload minimization are re-evaluated independently.

## Ordinary data events

An ordinary subscription names application, environment, endpoint, an explicit approved event-type set and schema range per type, subject/resource scope, fields, purpose, grant/policy reference, data classification, catch-up horizon, capacity class, and lifecycle state. If an enrollment request uses wildcard syntax, creation or revision resolves it once against a governed catalog version and freezes the resulting explicit set and digest. A type defined later is never added automatically. Adding any type or widening its schema range requires a separately authorized subscription revision and new resolved-set digest; no future-category enrollment capability is selected. The AsyncAPI subscription schema and examples carry that explicit resolved set, catalog version, and digest; the stored/wire subscription representation has no live wildcard or category-enrollment meaning.

Current application, subscription, grant, purpose, subject/resource scope, field, policy/root, contest, erasure, and data-class authority is checked when an event is selected, immediately before payload construction, before dispatch after a material wait, at pull/catch-up retrieval, and before a current-state reconciliation response. Historical selection, cursor possession, or prior delivery never overrides a current cut.

Suspension or revocation stops new data selection and denies full historical catch-up. It does not erase delivery evidence or transform former authorization into a right to replay. A gap beyond retained detail yields current-state reconciliation or an explicit unavailable result, never invented events. Delivery state records pending/attempting/acknowledged/retryable-failure/permanent-rejection/dead-letter/expired without treating acknowledgement as business application.

## Observable ordering, gap detection, and reconciliation

The CloudEvents envelope may carry `ratahqrevision` when the event concerns exactly one public resource projection with revision semantics. That value is the subscription-scoped public revision described above, not the domain's canonical revision. When a subscription declares an ordered stream, both `ratahqstream` and `ratahqsequence` are mandatory; when it does not, both are absent. An ordered stream's declaration fixes its resource/event scope, schema epoch, starting position, and reset/retirement rule in the contract bundle. A sequence is contiguous over positions selected for that subscription, so receipt of sequence `n+k` after the highest contiguous sequence `n`, where `k > 1`, mechanically identifies the missing range. Webhook arrival order is never itself authoritative.

Ordering exists only within one (`application_id`, `subscription_id`, `ratahqstream`, stream epoch) scope. Resource revisions order only one disclosed resource alias in that same subscription and schema epoch. There is no order across streams, subscriptions, applications, tenants, humans, resource kinds, or epochs, and there is no global order. Stream aliases, resource aliases, revision counters, sequence counters, event IDs, and cursors are independently allocated or cryptographically scoped for each subscription; none may equal or encode the corresponding internal or other-recipient coordinate.

Pull/catch-up accepts an unexpired reconciliation cursor only under its exact current binding and returns a bounded page containing `from_cursor`, `next_cursor`, per-stream `contiguous_watermark`, typed reconciliation items, and `has_more`. Numeric maximum page size, sequence span, response bytes, processing time, and retention age are finite release constants. The server issues `next_cursor` monotonically from the accepted cursor: it may advance a stream watermark only through consecutive positions. It must not advance over a missing, quarantined, or unresolved position. Cursors are opaque and need not sort lexically; only a server-issued successor and its declared watermarks establish advancement.

For every missing position inside the retained catch-up horizon, the response returns the original authorized event representation if it remains currently authorized. When exact event detail cannot be returned, the position remains unresolved until the server returns exactly one terminal reconciliation item under current authority:

- `current-state` supplies the authorized current projection, its subscription-scoped resource alias and current `ratahqrevision`, the stream position or range it supersedes, an as-of stream watermark, and schema/policy coordinates;
- `tombstone` closes an already disclosed resource or position with only its recipient-scoped alias, affected position/range, public schema digest, coarse erased/retired disposition, and expiry; it contains no erased payload or hidden identifier; or
- `unavailable` closes only the already observable position/range with a safe reason class such as retention-expired or no-longer-authorized and a remedy/contact route, without confirming any undisclosed resource or fact.

Only an event durably processed under its schema or one of those terminal items authorizes a receiver to close that position and advance its local contiguous watermark. A present but unsupported event type/version is durably quarantined and reported, not applied or used to advance the affected stream, until compatible processing or a terminal reconciliation item closes it. A late event at or below the local contiguous watermark is deduplicated by (`source`, `subscription_id`, `id`) and recorded without reapplying an effect; a late event above the watermark remains pending behind any earlier gap. A resource event with a lower public revision than the receiver's applied revision cannot roll state back. An erased payload is never reconstructed for replay. A receiver atomically stores its applied event ID, resource revision where present, stream sequence where present, and local effect if it needs exactly-once local behavior; RataHQ cannot perform that receiver transaction.

The independent lifecycle/control-notice channel is outside ordinary-data cursors and stream blockage. A control notice is processed under its own obligation and acknowledgement lifecycle even while an ordinary event is missing, quarantined, erased, denied by current authorization, or beyond retention. It may require `stop-use`, deletion, invalidation, refresh, or reconciliation, but it never advances an ordinary-data watermark or reauthorizes catch-up.

## Independent lifecycle/control-notice channel

Some prior disclosures create a continuing duty to tell their recipient that continued use is no longer allowed or safe. A `LifecycleNoticeObligation` is therefore distinct from a data subscription and is created by the authoritative domain lifecycle decision, atomically with its causal obligation/outbox record. The domain lifecycle owner determines that a notice is required and its minimum effect; the application delivery module owns attempts and acknowledgements but cannot cancel, widen, or suppress that obligation.

The former recipient relationship—not the revoked data grant—is the authority to deliver only the required negative instruction. Post-revocation delivery does not restore API access, event catch-up, identity linkage, evidence, graph data, or a new recipient grant.

A control notice contains only a recipient-scoped random notice ID; application/environment and prior disclosure/receipt handle; a coarse reason class such as `authorization-revoked`, `data-erased`, `claim-invalidated`, `safety-stop-use`, `correction-available`, or `recipient-duty-changed`; required action (`stop-use`, `delete`, `invalidate`, `refresh`, `reconcile`, or `contact`); effective time and response deadline; notice schema version; and a safe remedy/contact route. It contains no canonical `SubjectId`, internal event/operation ID, raw evidence, hidden linkage, graph neighborhood, rating, new personal data, or reconstructive explanation. When even the prior handle is no longer necessary, it is replaced by the recipient's own disclosure-receipt coordinate.

Notice obligations have independent states: `pending`, `dispatching`, `acknowledged`, `expired-unacknowledged`, `remedy-open`, `satisfied`, or `retired-by-authorized-disposition`. Acknowledgement proves durable receipt only; `satisfied` requires the separately specified recipient action or remedy evidence. They use independently reserved capacity, destination concurrency, retry schedule, maximum attempt horizon, dead-letter queue, operator alert, expiry decision, and incident/remedy escalation. Ordinary event quota exhaustion, subscription suspension, grant revocation, or application billing state cannot consume or disable that capacity.

Deletion of an application registration or endpoint preserves only the purpose-bounded recipient contact/delivery coordinate and notice tombstone needed to discharge or evidence an outstanding duty. If no safe automated route remains, the obligation moves to owned operator/remedy handling rather than reopening data access or disappearing. Expiry without acknowledgement creates an explicit unresolved remedy/incident state and affected-person path; it is never recorded as successful delivery.

## Receiver acknowledgement and recovery

A webhook `2xx` acknowledges durable acceptance into the receiver inbox after signature and subscription checks. It does not attest deletion, stop-use, correction, downstream application, or truth. Control-notice action evidence uses a separate typed acknowledgement or remedy path. Other statuses follow the published retry taxonomy; ambiguous disconnect remains delivery-unknown and is retried with the same event ID and a new delivery ID.

Restore reconstructs outbox, fan-out, attempt, inbox-acknowledgement, notice-obligation, and dead-letter state from authoritative evidence. It never assumes delivery because an attempt was sent, or repeats a business effect because a receipt was lost. Restored ordinary delivery is reauthorized; unresolved control obligations are re-evaluated under their independent duty and minimized again before dispatch.

## Required production evidence

- Conformance fixtures prove two-recipient non-correlation for resource/stream/revision/sequence/cursor as well as event handles; stable same-subscription retry; unique attempt IDs; shared-endpoint separation; exact covered-component ordering; raw-body digest; target mismatch refusal; stale/future/replayed signatures; metadata rollback; normal rotation; emergency compromise; and receiver durable-inbox behavior.
- Enrollment fixtures create a subscription from wildcard syntax, freeze its explicit approved-set digest, add a new type to the catalog, and prove that the old subscription receives no such event; only a separately authorized subscription revision with a new resolved set can receive it.
- Adversarial egress tests cover mixed public/private DNS answers, rebinding between resolutions, IPv4/IPv6 variants, encoded hosts, CNAME chains, metadata endpoints, proxy variables, redirects, credential URLs, certificate mismatch, slow responses, oversized headers/bodies, and target changes.
- Reconciliation fixtures cover contiguous delivery; duplicate and reorder; a mechanically visible missing sequence; refusal to advance a cursor across the gap; bounded retained catch-up; late and lower-revision events; unknown type/version quarantine; current-state, tombstone, and unavailable closure after retention/erasure; cursor replay under another subscription or authority; and independent control-notice delivery while the ordinary stream is blocked.
- Lifecycle exercises revoke a grant while a receiver is offline, deny full catch-up and current-state detail, deliver only a minimized notice, exhaust ordinary capacity without starving notice capacity, expire unacknowledged notice into remedy, delete the application route, and restore without resurrecting data access.
- Telemetry separates selected events, attempts, acknowledgements, dead letters, control obligations, remedies, authorization refusals, security validation failures, and key epochs without logging payloads or canonical cross-application identifiers.

## Release-blocking failures

Release is blocked by disclosure of an internal event/operation/trace/revision/sequence coordinate; reuse of one external event, causal, resource, stream, or cursor coordinate across subscriptions; deduplication by `id` without `source` and subscription; automatic enrollment of a future event type through wildcard; an ordered stream without a contiguous sequence and declared scope; cursor advance across an unresolved gap; a claimed global order; unbounded catch-up; replay or current-state disclosure without current authority; erased-payload reconstruction; a control notice blocked by an ordinary cursor; unsigned subscription or delivery identity; ambiguous target reconstruction; metadata accepted from an event-selected issuer; unbounded key cache; fail-open rotation or compromise; DNS checked before but not at connection; redirects or credentials; unbounded response work; ordinary catch-up after revocation; a control notice dependent on the revoked grant or ordinary quota; acknowledgement treated as remedy; or deletion that silently removes an outstanding notice obligation.

## Standards and limitations

- [CloudEvents 1.0.2](https://github.com/cloudevents/spec/blob/v1.0.2/cloudevents/spec.md) supplies the envelope and (`source`, `id`) uniqueness rule; RataHQ supplies recipient scoping and does not inherit ordering or exactly-once delivery.
- [HTTP Message Signatures, RFC 9421](https://www.rfc-editor.org/rfc/rfc9421.html) and [Digest Fields, RFC 9530](https://www.rfc-editor.org/rfc/rfc9530.html) supply interoperable integrity primitives. The exact RataHQ component, key, destination, replay, and lifecycle profile remains a product contract and requires implementation conformance.
- Signed delivery cannot force a recipient to delete data or forget it. Contract, acknowledgement, audit, contest, incident handling, and remedy address this unavoidable recipient boundary.
