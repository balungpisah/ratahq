---
type: Decision Record
title: Multi-application integration protocol decision
description: RataHQ selects a contract-first REST/JSON API, narrow OAuth authorization server, durable command receipts, CloudEvents webhooks, explicit compatibility policy, and thin replaceable SDKs for many mutually isolated applications.
tags:
  - architecture
  - api
  - oauth
  - webhooks
  - versioning
  - sdk
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: prior_art_supported
---

# Multi-application integration protocol decision

## Decision

RataHQ selects one external integration profile for implementation planning:

1. **Canonical public API:** HTTPS resource and command endpoints using JSON, described contract-first by OpenAPI 3.1.2 with JSON Schema 2020-12. OpenAPI 3.2.0 is monitored but is not admitted until the selected validators, generators, diff tools and representative application clients pass a 3.2 compatibility spike.
2. **Application shell:** every request and durable record resolves an exact registered application, canonical non-null tenant, installation, environment, client and authority grant. One RataHQ Subject ID names exactly one RataHQ identity context; applications link their own user identities to it through explicit lifecycle transitions and receive only application-scoped subject handles.
3. **Delegated API authority:** RataHQ operates a narrow OAuth 2.0 authorization server and resource server for RataHQ APIs. It does not operate a general identity provider or OpenID Provider. Authorization Code with PKCE `S256`, mandatory pushed authorization requests, rich authorization details and audience binding carry exact RataHQ authority; server-side grants remain authoritative.
4. **Commands and receipts:** consequential writes are explicit command endpoints with required idempotency keys, semantic request fingerprints, preconditions where state-dependent, one durable operation record and a stable receipt. Timeout or disconnect never implies rollback; exact retry and operation lookup resolve unknown commit.
5. **Queries:** bounded HTTPS `GET` projections return only policy-authorized, purpose-bound fields and opaque handles. Pagination, filtering, sorting, expansion and cost are allowlisted and bounded. Query capability never becomes graph traversal, cross-application enumeration or authorization.
6. **Errors:** `application/problem+json` following RFC 9457, with stable problem type, safe machine code, correlation/operation coordinates and typed violations. Errors preserve non-enumeration and never leak canonical subject, tenant, binding, policy, graph or credential state.
7. **Events:** CloudEvents 1.0.2 structured JSON over HTTPS webhooks, documented by AsyncAPI 3.1.0. Delivery is at least once, may be duplicated, delayed, reordered or interrupted, and is completed by a subscription-scoped catch-up/reconciliation API. RataHQ makes no exactly-once or global-order promise.
8. **Webhook integrity:** RFC 9530 `Content-Digest` plus a RataHQ profile of RFC 9421 HTTP Message Signatures using an asymmetric key and bounded replay window. The first compatibility spike uses Ed25519, exact covered components and overlap rotation; dependency admission may reject that algorithm or crate without weakening the signature/profile boundary.
9. **Evolution:** `/api/v1` is the major compatibility line. Additive changes are permitted only where the schema declares them safe; removals, meaning changes, newly required input, narrowed ranges and closed-enum expansion are breaking. Every deprecation names a replacement, announcement, observation period and removal boundary.
10. **SDKs:** machine-readable contracts, examples, conformance fixtures and a protocol test kit are the product boundary. Generated SDKs are thin transport adapters around owned application/domain types; no SDK owns authorization, consent, identity linkage, retry policy, trust interpretation or webhook correctness.

This is a conceptual technology selection. It **does not authorize implementation, dependency admission, client registration, internet exposure, personal-data processing, deployment, migration, or production readiness**. The normative application semantics remain in the [application API and event contract](application-api-and-event-contract.md); this card selects a wire profile that must preserve them.

## Application, tenant and identity shell

The public contract distinguishes these identities explicitly:

| Identity | Meaning | Forbidden shortcut |
| --- | --- | --- |
| `ApplicationId` | one registered product/integration namespace | client ID, hostname or organization name alone |
| `TenantId` | canonical non-null authority and isolation boundary | optional header, default tenant or app-chosen string |
| `InstallationId` | one application enabled in one tenant/environment under lifecycle state | application membership or OAuth consent alone |
| `ClientId` | one registered OAuth/workload client belonging to an application/environment | person, installation or tenant administrator |
| `SubjectId` | internal RataHQ identity context | one-human-one-ID or a portable public identifier |
| `SubjectHandle` | opaque application-scoped reference to one accessible context | canonical Subject ID, email, provider subject or cross-app join key |
| `ExternalPrincipalBinding` | explicit versioned link between an app/provider principal and a context | login success or matching biographical fields |
| `AuthorizationGrantId` | current server-side permission lifecycle | scope string, access-token possession or cached consent |

An application may have many tenant installations and many registered clients. A tenant may accept many applications. A standalone application still receives a system-created singleton tenant; tenant is never null or omitted. One identity context may have many explicitly governed external-principal bindings from different applications, OAuth clients or identity providers. The same underlying context is represented by different unpredictable handles to different applications; handles are also tenant-bound unless an explicitly authorized cross-tenant presentation creates a new disclosure object. RataHQ retains the canonical mapping and never exposes a join oracle. Create, challenge, activate, suspend, conflict, transfer, unlink and tombstone follow the existing [external-account binding lifecycle](identity-context-and-external-account-binding.md); the wire API cannot compress them into a boolean link.

Every route derives application, tenant, installation and client from authenticated server-side registration and checks any supplied coordinate for exact equality. A caller cannot choose authority by changing a header or path. Shared clients across unrelated applications, wildcard tenants, ambient super-tenant access, null tenant ownership and production fallback tenants are prohibited.

Application registration, installation, suspension, credential rotation, subject binding, grant, subscription, transfer and deletion are durable state machines. A suspended application or installation disables token issuance, API effects, webhook delivery and catch-up according to explicit disposition rules; it does not erase or transfer evidence silently.

## Canonical HTTP and JSON profile

### Contract authority

The committed schema bundle is the external source of truth. It contains OpenAPI 3.1.2 documents, standalone JSON Schema 2020-12 resources, AsyncAPI 3.1.0, CloudEvent data schemas, problem-type registry, examples, compatibility classifications and conformance fixtures. External references are vendored and content-addressed at release time; production validators never dereference arbitrary network `$ref` values. Reference cycles, document size/depth, regular expressions, examples and rendered Markdown are bounded and sanitized.

Rust domain types are not serialized directly. A thin adapter maps validated wire types into owned application commands and maps authorized projections back into wire types. `utoipa`, `schemars` or code generators may check or render the contract, but no derive macro silently changes it. CI validates both directions with golden fixtures and rejects undocumented operations, status codes, fields, nullability, defaults and examples.

### JSON representation rules

- Media type is `application/json`; errors use `application/problem+json`; CloudEvents use `application/cloudevents+json`.
- Names are lower `snake_case`. Every top-level payload is an object. Arrays have declared maximum length and deterministic ordering semantics where order matters.
- Duplicate object keys, invalid UTF-8, non-finite numbers, numbers outside the declared range, unbounded nesting and trailing data are rejected. Unicode is not silently normalized for identity or equality.
- Opaque identifiers are ASCII strings with a declared type-specific prefix/format and no embedded Subject ID, tenant, database key or business meaning. Clients compare them only for exact equality within their declared scope.
- Integers represented as JSON numbers remain inside the interoperable signed 53-bit range. Larger counters, exact decimals, money-like values and cryptographic quantities are canonical decimal strings with schema validation. Durable domain values never use binary floating point.
- Instants are RFC 3339 UTC strings ending in `Z`, with one declared precision per field. Dates and civil times use separate formats. Server time, observed time, claimed time, effective time and expiry are never conflated.
- Binary values are unpadded base64url strings unless an external standard fixes another encoding. Hashes and signatures include an algorithm/profile field and version.
- Absence and JSON `null` are distinct only when the schema and prose define both. Request schemas are closed by default and reject unknown members. Response schemas are open only at named extension-safe points, and clients must ignore unknown response members there.
- Tagged unions have a required stable discriminator. Closed enums cannot gain a value within a major version; open vocabularies use strings plus an explicit unknown-value path. SDK enums are non-exhaustive where the contract is open.
- Defaults are server behavior, never hidden client serialization. A consequential omitted field may not acquire a new default within a major line if that changes authority, disclosure, retention or meaning.

RFC 8785 JCS is not the general wire encoding. Where a command fingerprint or content-addressed schema artifact needs canonical bytes, RataHQ first validates and maps the payload to a versioned semantic projection and then canonicalizes that restricted projection. Webhook integrity covers the transmitted bytes with `Content-Digest`; a receiver must not reserialize JSON to verify it.

## Resources, commands and durable operations

Safe reads use `GET` and never create domain state, consent, access records beyond ordinary audit, or hidden pagination sessions. Consequential effects use explicit nouns or command resources—such as an evidence admission, binding transition, disclosure request, contest action or revocation—rather than a universal CRUD endpoint. HTTP verbs describe transport semantics; the application command name and schema describe the domain effect.

Every consequential request carries:

- authenticated application/client coordinates resolved server-side;
- canonical tenant and installation;
- actor/control fact and exact authorization grant;
- declared purpose and requested operation;
- `Idempotency-Key`, scoped to client, installation, operation kind and major API line;
- request schema version and desired response version;
- `If-Match` or an explicit expected domain revision when the effect depends on observed state; and
- trace context that is diagnostic only and never authority.

`Idempotency-Key` is a RataHQ-owned profile because the IETF draft remains expired. Keys are high-entropy opaque client values, never business identifiers or personal data. The server stores the key, a digest of the validated semantic command, current lifecycle status and eventual result in the same authoritative transaction boundary as command acceptance. Exact replay returns the same operation/result semantics; the same key with a different fingerprint returns a stable conflict problem. Expiry is longer than the maximum client retry and uncertainty horizon and is published per command class.

The response is either a completed result or `202 Accepted` with an opaque `operation_id`, `operation_url`, acceptance revision and retry guidance. The operation resource reaches one durable terminal outcome: succeeded, rejected before effect, failed after bounded processing with explicit effect status, cancelled before the prohibited phase, or superseded under a named rule. It never reports rollback merely because the caller disconnected. A client that did not receive a receipt retries the exact command; it never guesses a new key. A returned operation URL can be queried only by the same current authority or a specifically delegated observer.

Preconditions protect observed state and are separate from deduplication. Strong ETags and RFC 9110 `If-Match` protect representation replacement; domain commands may additionally require exact aggregate/root/policy/grant revisions. A failed precondition returns 412 without effect. A repeated idempotent command does not bypass a now-revoked authorization unless the operation was durably accepted under a contract that explicitly survives that revocation phase.

Batch operations are not a shortcut around per-item authority. A batch declares atomic-all, independent-items or staged semantics, maximum count, deterministic result order and idempotency at both batch and item boundaries. Partial failure is an explicit typed outcome.

## Query and problem profiles

List endpoints use opaque cursors bound to application, tenant, installation, actor, purpose, filter, sort, projection, policy/root version and expiry. Cursors reveal no row key or count and cannot be replayed under another authority. Page size, sort keys, filter operators, expansions and time ranges are allowlisted. Counts, existence, timing and pagination termination obey non-enumeration policy. Arbitrary graph traversal, ad hoc SQL-like predicates and unbounded export are not public query features.

Every response declares the projection/schema version and, where meaningful, resource revision, evaluated policy/root version, freshness and incompleteness. `200` does not imply truth, completeness, trustworthiness or current suitability beyond the stated projection. Cache validators and cache controls are purpose/recipient aware; shared caches never hold personalized or tenant-private results.

Problem details use a stable HTTPS type URI and an application-independent machine `code`. Extensions may include `request_id`, `operation_id`, `violations`, `retry_after`, `current_revision`, `required_action`, `challenge_id` or `contest_id` only when disclosure is authorized. Human `detail` is safe, non-authoritative and may vary. Clients branch on status, problem type/code and declared extensions—not English text. Authentication, authorization, missing-resource and hidden-resource failures collapse where necessary to prevent enumeration.

## Narrow OAuth authorization server

RataHQ must issue delegated authority for its own APIs; otherwise every consuming application would invent an incompatible and less auditable delegation protocol. Therefore RataHQ operates one narrow OAuth authorization server per environment/issuer boundary and the RataHQ API acts as its resource server. This role proves and delegates control; it does not make RataHQ an OpenID Provider, social-login provider, universal account, or identity truth service.

The selected initial profile is:

- Authorization Code grant with PKCE `S256` for every public and confidential interactive client;
- RFC 9126 pushed authorization requests required for every interactive authorization request;
- RFC 9396 `authorization_details` as the sole fine-grained RataHQ authority expression;
- RFC 8707 resource indicators for the exact RataHQ API audience;
- RFC 8414 authorization-server metadata and RFC 9728 protected-resource metadata;
- exact registered redirects, issuer binding, one-time code/state/authorization transaction and RFC 9700 defenses;
- opaque, short-lived, revocable access tokens governed by the earlier authentication decision;
- manual/governed client registration with exact application, environment, client class, redirect, authentication method and allowed authorization-detail types; and
- RFC 7009 revocation plus access-token introspection restricted to RataHQ resource servers and operationally authorized services.

The RataHQ `authorization_details` object names a versioned type plus exact application installation, tenant, application-scoped subject handle or resource set, allowed actions, purpose, proposition/disclosure class, retention/redisclosure constraint and requested duration where applicable. Unknown type, field or value is rejected. The authorization screen renders this semantic object and the actual recipient/application; it never asks a person to approve an opaque scope string. The person may narrow the requested details. The durable `AuthorizationGrant` records the approved result and remains the authority checked at token issuance and API effect time.

Scopes, if exposed for compatibility, are coarse protocol capabilities only and cannot broaden or summarize away `authorization_details`. A token audience, scope or cached introspection result cannot override the current grant, installation, binding, policy, root or contest state. Token issuance returns an application-scoped subject handle; it never returns the canonical Subject ID or a cross-application correlation key.

Client credentials are permitted only for the registered workload's own bounded authority under the earlier authentication decision. They cannot create user delegation, impersonate a person or access a user's portable trust view. Refresh tokens are admitted only per client class with rotation, reuse detection, sender constraint where required and grant revalidation. Dynamic client registration, implicit grant, resource-owner password grant, device grant, token exchange, open redirect patterns, bearer tokens in URLs, `userinfo`, ID tokens and “Sign in with RataHQ” are not selected initially.

OAuth authorization and application-account linking are separate ceremonies. An application user may authenticate to an app, link an exact external principal to a RataHQ identity context, and then authorize an API use; none of those steps silently performs another. Revoking the OAuth grant does not delete the binding or evidence. Unlinking does not automatically erase a lawful historic record. Each lifecycle exposes its own current state and remedy.

## Events, subscriptions and reconciliation

### Envelope and data

Every webhook body is one CloudEvents 1.0.2 structured JSON event containing at least `specversion`, stable retry-invariant `id`, namespaced `type`, opaque application-scoped `source`, opaque authorized `subject`, occurrence `time`, `datacontenttype`, immutable `dataschema` URI and `data`. RataHQ extensions include:

- `ratahqtenant` and `ratahqinstallation` as opaque subscription-scoped coordinates;
- `ratahqrevision` for the affected authoritative resource;
- `ratahqstream` and `ratahqsequence` only when a narrow ordered stream is declared;
- `ratahqcausation` and `ratahqoperation` as opaque accessible handles;
- `ratahqclassification`, `ratahqpurpose` and `ratahqauthorizationcut`; and
- `ratahqoccurredat`, `ratahqrecordedat` and `ratahqdeliverableat` when those times differ.

Event data is the minimum authorized notification, not a replica of the trust ledger. Sensitive detail is normally retrieved through an authorized current-state API. Canonical Subject IDs, internal tenant IDs, unrelated graph neighbors, hidden evidence, scores, credentials, access tokens and raw grant structures never appear. A deletion, revocation or declassification event carries enough reference and revision to reconcile without repeating data no longer authorized for disclosure.

The data schema is independently versioned. Unknown event type or unsupported schema version is durably quarantined by a conforming receiver, not acknowledged as applied, discarded, guessed or coerced. Additive envelope extensions may be ignored only where CloudEvents and the RataHQ profile declare that safe. Meaning changes create a new event type or major data schema.

### Subscription lifecycle and delivery

A subscription belongs to one installation, tenant, environment, endpoint, purpose, event/filter allowlist, data classification ceiling, authorization grant, signing-key profile, retry policy and retention horizon. Endpoint ownership is verified by a bounded challenge. HTTPS validation forbids credentials in URLs, unsafe redirects, private/link-local/metadata targets unless an explicitly isolated private-delivery product is later selected, and DNS rebinding. Delivery never follows redirects.

Domain mutation and outbox insertion share the selected PostgreSQL transaction. A stable event ID is assigned before dispatch and reused for every attempt. Each attempt records subscription, event, attempt number, resolved endpoint, key/profile, response class, timing and next disposition without logging sensitive content. A 2xx response acknowledges durable receipt of that event only; the receiver must not return 2xx before its own durable inbox acceptance. `202` is not proof of business application. Timeouts, connection failure, 408, 429 and retryable 5xx follow bounded exponential backoff with jitter and `Retry-After` limits. Other responses follow the published terminal/review table. Retry exhaustion enters a durable dead-letter state and alerts the installation; it never silently discards the event.

Delivery is **at least once**. Duplicates, reordering across streams, delays, temporary gaps and delivery after a newer event are normal. Ordering is promised only as a monotonic resource revision or sequence within the specifically declared stream, and even then the receiver must detect a gap and reconcile. There is no global order across tenants, applications, subjects or resource kinds.

The pull catch-up endpoint uses a subscription-scoped opaque cursor and returns authorized events or current reconciliation records over a bounded retention window. Authorization is reevaluated at retrieval. A suspended/revoked subscription cannot use old cursors to recover inaccessible data. After event retention expires, a current-state reconciliation endpoint and explicit tombstone/gap outcome replace impossible replay. Receiver state stores event ID plus resource revision/sequence atomically with its effect if it needs exactly-once local behavior; RataHQ cannot promise that transaction for an external receiver.

### Signature profile

Each attempt includes RFC 9530 `Content-Digest` using `sha-256` over the exact transmitted body and RFC 9421 `Signature-Input`/`Signature`. The RataHQ webhook profile requires coverage of `@method`, `@target-uri`, `content-digest` and `content-type`, plus `created`, short `expires`, versioned `keyid` and a profile tag. The registered endpoint URI defines the target used in verification; proxies must preserve or explicitly supply it. The receiver verifies digest, signature, expected RataHQ key lineage, endpoint, time window and event/subscription binding before durable acceptance.

Ed25519 is the first asymmetric interoperability spike because recipients can hold public verification material without a shared signing secret. The versioned `keyid` resolves only through pinned RataHQ HTTPS signing metadata carrying an OKP/Ed25519 public JWK; unknown keys fail closed, and network retrieval is bounded and cached. Key discovery, cache bounds, overlap, revocation and compromise are explicit. The exact production signature algorithm and Rust implementation are admitted only after official vectors, RFC 9421 canonicalization/proxy tests, multi-language receiver fixtures and the cryptographic custody gates pass. TLS remains mandatory; signatures do not authorize content, prove truth, prevent a compromised authorized sender or replace subscription/grant checks.

## Versioning and compatibility

Compatibility is assessed against observable client and receiver behavior, not whether a schema file still parses.

| Change | Default classification inside `/api/v1` |
| --- | --- |
| Add optional response property at an extension-safe object | additive, after consumer fixtures pass |
| Add optional request property | server-additive but rolling/client compatibility-sensitive; require capability/version coordination and no changed omitted default |
| Add required request property or new validation constraint | breaking |
| Remove/rename property, operation, status or event type | breaking |
| Change nullability, unit, time meaning, identity scope, authority, ordering or default | breaking |
| Add value to a closed enum/discriminator | breaking |
| Add value to an explicitly open vocabulary | additive with unknown-value fixture |
| Increase maximum response cardinality/cost materially | operationally breaking unless within published bound |
| Tighten authorization or reduce disclosed data | security-correct but consumer-impacting; needs notice and typed outcome, never delayed when active harm requires immediate action |
| Add an event field at an extension-safe point | additive after receiver fixture passes |
| Change event meaning or replay/order guarantee | new type/schema major and migration |

Every release produces a machine-readable schema diff and a semantic review covering authority, privacy, identity scope, null/default behavior, error/non-enumeration, operation lifecycle, event delivery and SDK impact. A potentially breaking change cannot be reclassified as additive by tooling alone.

Deprecation requires a machine-readable marker, stable documentation, exact replacement, migration example, first-announced release/date, telemetry that distinguishes affected clients, support horizon and planned removal major/date. Runtime `Deprecation`/`Sunset` or equivalent notice is emitted where standardized and safe. A client owner is notified through its registered operational route. Security emergency removal may shorten the window only under a recorded incident decision and explicit failure mode.

Old and new major lines never share ambiguous idempotency namespaces, token audiences, webhook type meanings or SDK package majors. Compatibility shims are adapters with removal dates, metrics and tests—not conditionals inside the domain kernel. Historical receipts and events retain their original schema coordinates indefinitely even after the serving contract moves forward.

## SDK and conformance boundary

The distributable integration kit contains:

- immutable OpenAPI, JSON Schema and AsyncAPI bundles with checksums;
- positive, negative, boundary, unknown-field/value and stateful lifecycle examples;
- problem-type and event-type registries;
- a mock server that intentionally exercises delay, timeout, unknown commit, 429, duplicate, reorder, gap, stale grant and unknown version;
- a webhook verifier test corpus with raw signed bytes, invalid digests, expired signatures, key rotation and proxy target cases;
- an OAuth client conformance profile with PAR/RAR/PKCE and consent fixtures; and
- generated clients plus a language-neutral command retry/reconciliation specification.

Generated code owns encoding, decoding and HTTP mechanics only. An SDK may expose typed wire requests/responses, opaque identifiers, receipt polling, explicit retry decisions and signature verification helpers. It may not auto-retry a consequential command with a new idempotency key, hide partial/gap states, silently coerce unknown enums, infer tenant, cache authorization beyond its freshness, merge identities, interpret trust output or acknowledge a webhook before durable acceptance.

No SDK language is required to use RataHQ. Initial SDK languages are chosen from real consumer inventory, not presumed. Every generated SDK is reproducible from a pinned contract/generator tuple, reviewed as published source, semantically versioned with the API major, and tested against the same black-box conformance suite. A hand-written façade may improve ergonomics but cannot restate domain semantics.

## Alternatives considered

- **GraphQL as the canonical public API:** rejected initially. Its client-composable graph creates a second security-critical cost, traversal, field authorization and privacy-minimization subsystem without solving commands, idempotency, durable receipts, OAuth or webhook delivery. A later read-only, policy-approved projection may be tested with mandatory pagination, static cost admission, persisted queries and runtime ceilings.
- **gRPC/Protocol Buffers as the public boundary:** rejected initially. It is credible for controlled internal streaming, but browser/tool interoperability, public debugging, privacy-filtered projections, HTTP caching/problem semantics and broad application adoption matter more than binary throughput. A measured internal worker seam may reopen it.
- **External event broker/topic access:** rejected. It exposes topology and creates tenant ACL, consumer checkpoint and broker coupling before a scale need. HTTPS webhooks plus catch-up are the initial portable seam.
- **Exactly-once webhooks:** rejected as a false boundary promise. RataHQ cannot atomically commit an arbitrary recipient's business effect and checkpoint.
- **SDK-first contract:** rejected because generator behavior would become accidental public law and consumers without the chosen language would be second class.
- **OpenAPI 3.2.0 immediately:** deferred, not rejected permanently. It is the current standard, but the selected Rust generator baseline supports 3.1 and labels 3.2 experimental. Compatibility evidence, not novelty, advances the dialect.
- **General OpenID Provider / “Sign in with RataHQ”:** rejected. It would turn a trust/evidence infrastructure into a new identity provider, broaden correlation and recovery liability, and is not required to delegate access to RataHQ APIs.
- **Scopes alone for OAuth:** rejected because a flat string cannot faithfully carry the recipient-, subject-, purpose-, proposition-, retention- and action-specific authority already required by RataHQ.

## Rust component dispositions

Versions are dated observations, not dependency pins or admission:

| Component | Disposition | Boundary |
| --- | --- | --- |
| `serde` 1.0.229 | **Selected wire serialization baseline candidate** | Explicit adapters and strict custom types only; derives do not own the public contract or accept ambiguous defaults. |
| `jsonschema` 0.52.0 | **Selected contract-validation spike candidate** | Network/file resolution features are disabled in production validation; official JSON Schema test suite and bounded-resource tests are mandatory. |
| `utoipa` 5.5.0 | **Selected comparison/documentation candidate** | Supports OpenAPI 3.1, not 3.2; generated output is diffed against the authoritative contract and never silently replaces it. |
| `schemars` 1.2.2 | **Counter-check candidate** | Useful for Rust/schema drift detection, not canonical schema authorship. Its transformations/defaults require fixture review. |
| `openapi-to-rust` 0.14.0 | **SDK/server-codegen spike candidate** | Advertises OpenAPI 3.0/3.1 and experimental 3.2; generated code stays outside domain modules and must pass cross-language fixtures. |
| `cloudevents-sdk` 0.9.0 | **Selected CloudEvents adapter spike candidate** | Official SDK with Axum/Reqwest integration; RataHQ still owns event types, minimization, versioning, delivery and reconciliation. |
| `roas-asyncapi` 0.4.0 | **AsyncAPI validation spike candidate** | Supports 3.1 but maturity and conformance need validation; the AsyncAPI document remains descriptive, not runtime authority. |
| `http-api-problem` 0.60.0 | **Problem-details adapter candidate** | Advertises RFC 7807; RFC 9457 extension/ignore, safe detail and non-enumeration behavior require application-owned tests. |
| `httpsig` 0.0.26 + `http-content-digest` 0.2.0 | **Webhook integrity spike candidates only** | Low-version ecosystem; must pass RFC vectors, proxy/canonicalization, Ed25519, key-rotation and multi-language interop before admission. |
| `oauth2` 5.0.0 | **Client-side/relying-party building block, not authorization server** | Does not implement RataHQ's AS, PAR/RAR grant model, consent, token authority or resource-server policy. A dedicated AS implementation or bounded internal module remains to be selected. |
| AsyncAPI code generation | **Not selected** | Schema validation and fixtures come first; no immature generator may define event semantics. |

The [dated Rust API and event ecosystem snapshot](../references/rust-api-event-ecosystem-snapshot-2026-08-28.md) records exact official-source observations and caveats.

## Executable acceptance gates

| Gate | Required evidence | Failure disposition |
| --- | --- | --- |
| Schema fidelity | Official dialect suites, vendored-reference policy, size/depth/regex bounds, golden examples and Rust/domain round trips preserve every declared constraint | Reject validator/generator/profile |
| HTTP semantics | Method safety, status, cache, ETag/precondition, media type, content negotiation and proxy behavior match the contract | Reject route/adapter |
| Command uncertainty | Crash/disconnect before and after accept/commit/receipt, duplicate and conflicting keys, expiry, concurrent retry and revoked authority yield one durable outcome | Reject command path |
| Tenant/application shell | Cross-client, cross-installation, cross-tenant, suspended app, forged coordinate and handle-swapping matrices never change authority or enumerate another context | Reject registration/resolution seam |
| OAuth AS | RFC 9700, PKCE, PAR, RAR, exact redirect/issuer/resource, code replay, consent narrowing, token/grant revocation, sender constraint and confused-client tests pass | Reject AS profile; keep delegated API unavailable |
| Identity linking | Login, binding, OAuth grant and application subject handle remain distinct under concurrency, transfer, unlink, recycled external ID and recovery | Reject journey/adapter |
| Query privacy/cost | Every filter/sort/expand/page/count path is bounded, purpose-authorized, non-enumerating and stable under policy/root changes | Reject query feature |
| Problem safety | All failure paths produce registered, schema-valid, non-sensitive, non-enumerating problems and SDKs branch without parsing prose | Reject endpoint/problem type |
| Event atomicity | Domain mutation plus outbox insertion, stable ID, retry attempt, dead letter, subscription suspension and restore survive crash/restart with no silent required-event loss | Reject publisher/dispatcher |
| Delivery semantics | Duplicate, reorder, gap, delayed old event, 2xx-before-effect trap, 429, retention expiry and catch-up produce the documented receiver outcome | Reject subscription profile |
| Webhook security | SSRF/DNS rebinding/redirect, raw-body digest, RFC 9421 vectors, URI reconstruction, clock/replay, key overlap/revocation and Ed25519 cross-language fixtures pass | Reject endpoint/signature profile |
| Evolution | Machine diff plus semantic review catches all breaking examples; old clients/receivers survive every declared additive fixture; deprecation notice and telemetry work | Reject release |
| SDKs | At least two structurally different language clients pass the same valid/invalid/unknown/64-bit/null/time/error/retry/event fixtures without semantic authority | Reject generator/SDK release |
| Abuse and capacity | Per-client/tenant/operation/query/subscription limits, body expansion, pagination scraping, OAuth request volume, webhook fan-out and retry storms fail safely | Reject exposure/profile |
| Recovery/operations | Schema registry restore, operation lookup, outbox replay, signing-key rotation, subscription catch-up, major rollback and client notification drills preserve evidence | Reject deployment candidate |
| Dependency admission | Versions/features/MSRV, advisories, licenses, unsafe/FFI, maintainership, reproducible generation, conformance and rollback satisfy the selected envelope | Defer crate/tool; decision remains conceptual |

## Avoid list

- No tenant, application, installation, client, subject or grant inferred from an untrusted header, token field, hostname or optional default.
- No canonical Subject ID, provider principal, email, phone or stable cross-app identifier returned to ordinary applications.
- No login, binding, consent, token, scope or handle treated as personhood, evidence truth, trust score or current authorization by itself.
- No generic CRUD endpoint, arbitrary graph query, unbounded export, client-selected field authorization or default cross-tenant administration.
- No consequential automatic retry without the original idempotency key and semantic request; no timeout-as-rollback.
- No `200`/`202` interpreted as complete application of an asynchronous effect without its documented receipt state.
- No unknown input field, discriminator, enum, event type or schema version silently ignored, defaulted or guessed.
- No webhook payload treated as complete authoritative state; no HTTP 2xx before durable receiver acceptance.
- No exactly-once, global order, immediate delivery or infinite replay promise.
- No signature verified after JSON reserialization; no redirect-following webhook delivery; no shared webhook secret across tenants or applications.
- No generated SDK, OpenAPI derive, GraphQL schema, Protobuf definition or AsyncAPI generator becoming domain or authorization authority.
- No deprecation without replacement, owner communication, observation and removal boundary; no security harm retained solely for compatibility.
- No claim that standards compliance, a signed event, OAuth consent, schema validation or SDK success proves privacy, trustworthiness or production readiness.

## Reassessment and first step

Reassess on an OpenAPI/JSON Schema/AsyncAPI/CloudEvents/RFC revision; material OAuth BCP change; representative consumer unable to use the profile; repeated authorization, enumeration, unknown-commit, webhook or compatibility incident; signing/profile interoperability failure; major query requirement; event volume that invalidates webhooks/catch-up; or abandonment/advisory of a selected candidate.

After implementation is separately authorized, the first step is a disposable two-application/two-tenant protocol harness. One application links two local users to two opaque handles and requests a narrowed PAR/RAR OAuth grant; both issue the same consequential command under failures; the receiver then processes duplicate, reordered, missing and unknown-version signed CloudEvents and reconciles. Run every gate above from at least one non-Rust client, preserve the evidence, then delete the slice. Passing authorizes only dependency and implementation planning for the next slice.

## Open thread

Real consumer inventory must still choose the first supported SDK languages, browser/native client classes, numeric limits and retention horizons, operational issuer/hostname layout, notification channels, OAuth AS implementation strategy, deployment ingress/proxy profile and production webhook signing dependency. These may narrow the selected wire profile; they cannot reopen exact application/tenant authority, explicit linking, rich server-side grants, command receipts, at-least-once delivery, reconciliation or contract-first ownership.
