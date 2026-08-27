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
2. **Application and human shell:** every external application-API request resolves one exact registered application, that application's canonical non-null owning tenant and environment, plus the applicable authenticated client and disjoint human or workload authority variant. Every application-mediated durable record carries the immutable application/tenant/environment coordinates and only the client, principal, membership, grant or recipient coordinates applicable to its owner and operation. Canonical person, source, constitutional, root/genesis and continuing control-obligation records retain their own authority shape and are never forced under an application client or grant. One internal RataHQ `SubjectId` denotes one actual human. The human may have many explicit participation epochs and application memberships/external-principal bindings through OAuth or direct signup, while applications receive only the current relation's `ApplicationMembershipHandle`.
3. **Delegated API authority:** RataHQ operates a narrow OAuth 2.0 authorization server and resource server for RataHQ APIs. It does not operate a general identity provider or OpenID Provider. Authorization Code with PKCE `S256`, mandatory pushed authorization requests, rich authorization details and audience binding carry exact RataHQ authority; server-side grants remain authoritative.
4. **Commands and receipts:** consequential writes are explicit command endpoints with required idempotency keys, semantic request fingerprints, preconditions where state-dependent and one authoritative operation aggregate. Timeout or disconnect never implies rollback; exact retry and operation lookup resolve unknown commit. HTTP and batch views are derived from the same operation state.
5. **Queries:** bounded HTTPS `GET` projections return only policy-authorized, purpose-bound fields and opaque handles. Pagination, filtering, sorting, expansion and cost are allowlisted and bounded. Query capability never becomes graph traversal, cross-application enumeration or authorization.
6. **Errors:** `application/problem+json` following RFC 9457, with stable problem type, safe machine code, correlation/operation coordinates and typed violations. Errors preserve non-enumeration and never leak canonical subject, tenant, binding, policy, graph or credential state.
7. **Events:** CloudEvents 1.0.2 structured JSON over HTTPS webhooks, documented by AsyncAPI 3.1.0. Recipient-visible event and causal handles are application/subscription scoped. Delivery is at least once, may be duplicated, delayed, reordered or interrupted, and is completed by ordinary-data reconciliation plus a separate minimized lifecycle/control-notice channel. RataHQ makes no exactly-once or global-order promise.
8. **Webhook integrity:** RFC 9530 `Content-Digest` plus a RataHQ profile of RFC 9421 HTTP Message Signatures binds the exact target, unpredictable subscription/delivery coordinates and transmitted bytes. The first compatibility spike uses Ed25519, exact covered components and overlap rotation; dependency admission may reject that algorithm or crate without weakening the signature/profile boundary.
9. **Evolution:** `/api/v1` is the major compatibility line. Compatibility includes success, problem/retry/acknowledgement, event subscription, identity scope, privacy/authority, limits and emergency-retirement behavior. Purpose-bounded minimal schema coordinates may outlive protected details only while required for receipt interpretation or accountability; they are never an indefinite reconstruction store.
10. **SDKs:** machine-readable contracts, examples, conformance fixtures and a protocol test kit are the product boundary. Generated SDKs are thin transport adapters around owned application/domain types; no SDK owns authorization, consent, identity linkage, retry policy, trust interpretation or webhook correctness.

This is a conceptual technology selection. It **does not authorize implementation, dependency admission, client registration, internet exposure, personal-data processing, deployment, migration, or production readiness**. The normative application semantics remain in the [application API and event contract](application-api-and-event-contract.md); this card selects a wire profile that must preserve them.

## Application, tenant and human shell

The public contract distinguishes these identities explicitly:

| Identity | Meaning and cardinality | Forbidden shortcut |
| --- | --- | --- |
| `ApplicationId` | one registered application/integration with exactly one owning `TenantId` | a product family spanning tenants, client ID, hostname or organization name alone |
| `TenantId` | canonical non-null owner, authority and isolation boundary for one or more applications | optional header, default tenant or app-chosen string |
| `ClientId` | one registered OAuth/workload client belonging to exactly one application/environment; many clients may belong to an application | person, tenant administrator or reusable cross-application client |
| `SubjectId` | one opaque, never-reassigned canonical RataHQ record denoting one actual human | public identifier, login account, persona, or claim that uniqueness was perfectly proved |
| `ParticipationEpochId` | canonical internal identity of one proposed/current/historical participation period beneath one `SubjectId`; at most one reserving/current epoch per human; never disclosed to an application | another human, membership, public identifier, or reactivation of a terminal epoch |
| `MembershipId` | canonical internal identity of one governed relation between a human's exact participation epoch and one application account/principal; many historical memberships may belong to one human; never disclosed to an application | a public handle, a second RataHQ person, OAuth consent or login success alone |
| `ApplicationMembershipHandle` | the sole application-visible human/member address: unpredictable, non-reassigned public reference to one `MembershipId`, scoped to exactly one `ApplicationId`, unresolvable across applications, and rotated for every terminal rejoin | canonical `MembershipId`, `ParticipationEpochId`, `SubjectId`, provider subject, stable cross-membership handle or authority over predecessor/successor records |
| `ExternalPrincipalBinding` | explicit versioned binding between an exactly namespaced app/provider principal and one human | matching attributes, OAuth callback or direct-signup form submission alone |
| `AuthorizationGrantId` | current server-side delegated-permission lifecycle | scope string, access-token possession or cached consent |

RataHQ hosts many applications. Every `ApplicationId` resolves to exactly one owning `TenantId`; a standalone application receives a system-created singleton tenant. A product offered to several tenants registers a distinct tenant-owned `ApplicationId` per tenant. An optional future product-family/catalog label may group those registrations for administration, but it is never request, authorization, idempotency, event, restore or data-isolation authority. The rejected independent `InstallationId` model is not an aggregate and cannot appear in an authoritative key.

One human may be a member/controller of many application accounts. Identity—not Registry—is the singular owner of the one-current `ParticipationEpoch` aggregate, `ApplicationMembership` aggregate, internal IDs, sole public `ApplicationMembershipHandle`, bindings, epochs and lifecycles. OAuth binding and direct signup enter the same governed create-or-bind lifecycle. Each membership records exactly one `ParticipationEpochId`: a provisional first membership may bind the one reserving proposed/review epoch, but a membership authorizes effects only when that exact epoch is active. Its exact pair-reserving states are `provisional`, `active`, `restricted`, `suspended`, and `leaving`; terminal states are `terminated`, `superseded`, and `tombstoned`. Only `suspended` may reactivate. A terminal epoch, membership ID, handle, or binding never becomes current; post-terminal return creates a fresh epoch, successor membership, handle and binding lineage after exhaustive session/OAuth/event/projection fencing. Surviving skills, achievements, contributions, and other claims remain person-attached canonical history with their original source and membership provenance; they are not erased by membership closure, but a successor membership receives no inherited authority to use or disclose them. A new signup first creates a provisional candidate or binds to the existing human after appropriate current proof; it never blindly manufactures another canonical person. One exact active external-principal key resolves to at most one `SubjectId` and pair-reserving membership. After terminal leave, the same proven human may serializably reacquire that key only through a fresh `BindingId` subordinate to the successor membership; the predecessor binding remains terminal and unchanged. Suspected duplicates, uncertain identity and contested bindings remain explicit and fail closed. Merge or split is a separately authorized, notified, contestable and audited resolution that invalidates affected epochs, handles, grants, projections and graph eligibility; it is not ordinary account linking. Authentication establishes only bounded control of a credential or external principal and cannot by itself prove uniqueness, evidence truth or authorization.

Every route derives application, owning tenant, environment and client from authenticated server-side registration and checks any supplied coordinate for exact equality. A caller cannot choose authority by changing a header, path, `ApplicationMembershipHandle` or token field. Shared clients across applications, wildcard tenants, ambient super-tenant access, null tenant ownership, production fallback tenants and installation aliases are prohibited.

Application registration, suspension, credential rotation, subject binding, membership, grant, subscription, transfer and deletion are durable state machines. Suspending an application disables token issuance, protected API effects and ordinary data delivery according to explicit disposition rules; mandatory minimized lifecycle/control notices retain only their separately governed delivery authority. Evidence is never silently erased or transferred.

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

Safe reads use `GET` and never create domain state, consent, access records beyond ordinary audit, or hidden pagination sessions. Consequential effects use explicit command resources—such as evidence admission, binding transition, disclosure request, contest action or revocation—rather than a universal CRUD endpoint. HTTP verbs describe transport semantics; the application command name and schema describe the domain effect.

Every consequential request carries authenticated application/client coordinates resolved server-side; the application's owning tenant; exact actor/control fact and authorization grant; purpose and command kind; `Idempotency-Key` scoped to client, application, tenant, command kind and major API line; request and desired response schema versions; an exact domain precondition where applicable; and diagnostic-only trace context. Keys are high-entropy opaque client values, never business identifiers or personal data.

The singular normative model is the [operation receipt and effect lifecycle](operation-receipt-and-effect-lifecycle.md). The Application command, query, and event module owns the authoritative `Operation` aggregate and atomically commits its idempotency key, semantic fingerprint, phase/effect knowledge, result coordinates, lifecycle record and required outbox obligations with the target domain transition. The target domain module owns only its domain state/effect and keeps no competing protocol or idempotency status record. A read projection may expose transport statuses only through the card's fixed mapping and reconciliation watermark.

This decision does not restate an Operation enum or transition table. The dedicated Operation card is the sole authority for the exact `phase`, `effect_knowledge`, `final_outcome`, legal combinations, transition rules, cancellation annotation and total compact `status` projection. OpenAPI schemas, storage constraints, SDKs, events and conformance fixtures must derive from that authority and may not introduce aliases. A disconnect or expiry never manufactures rollback. Exact replay returns the same Operation semantics; the same key with a different fingerprint conflicts. Result detail may be erased under purpose policy, but the Operation card's minimal non-reconstructive tombstone remains sufficient to prevent duplicate execution and false rollback.

Preconditions are separate from deduplication. A repeated command never bypasses current authority unless the canonical Operation lifecycle explicitly preserves its earlier authority cut across that change. Batch commands use only the composition modes selected by the Operation card; every item has its required authoritative child or exact item projection, so partial completion is a derived parent-batch summary rather than a writable Operation state.

The response is a completed projection or `202 Accepted` with an opaque application-scoped `operation_id`, operation URL, acceptance revision and retry guidance. Only the same current authority or a specifically delegated observer may query it. Problem status, retryability, `Retry-After`, cancellation response and polling view are derived from the authoritative operation transition table.

## Query and problem profiles

List endpoints use opaque cursors bound to application, its owning tenant, actor, purpose, filter, sort, projection, policy/root version and expiry. Cursors reveal no row key or count and cannot be replayed under another authority. Page size, sort keys, filter operators, expansions and time ranges are allowlisted. Counts, existence, timing and pagination termination obey non-enumeration policy. Arbitrary graph traversal, ad hoc SQL-like predicates and unbounded export are not public query features.

Every response declares the projection/schema version and, where meaningful, resource revision, evaluated policy/root version, freshness and incompleteness. `200` does not imply truth, completeness, trustworthiness or current suitability beyond the stated projection. Cache validators and cache controls are purpose/recipient aware; shared caches never hold personalized or tenant-private results.

Problem details use a stable HTTPS type URI and an application-independent machine `code`. Extensions may include `request_id`, `operation_id`, `violations`, `retry_after`, `current_revision`, `required_action`, `challenge_id` or `contest_id` only when disclosure is authorized. Human `detail` is safe, non-authoritative and may vary. Clients branch on status, problem type/code and declared extensions—not English text. Authentication, authorization, missing-resource and hidden-resource failures collapse where necessary to prevent enumeration.

## Narrow OAuth authorization server

RataHQ issues delegated authority for its own APIs through one narrow OAuth authorization server per environment/issuer boundary; the RataHQ API is its resource server. This role is distinct from RataHQ's authentication role as an OIDC relying party. It proves or transports bounded control and delegation; it does not make RataHQ an OpenID Provider, social-login provider, universal account or identity-truth service.

The selected human-delegation profile is consent-only Authorization Code with PKCE `S256`; mandatory RFC 9126 PAR; RFC 9396 `authorization_details` as the sole fine-grained authority expression; RFC 8707 exact resource indicators; RFC 8414/9728 metadata; exact registered redirects/issuer; opaque short-lived access tokens; governed client registration; RFC 7009 revocation; and restricted introspection. `ConsentDecision` is the only selected human authority source; a guardian, institutional, legal or substituted mandate requires a future separately named and governed aggregate and is unavailable in this profile. The separately selected non-human profile is Client Credentials for a registered confidential client acting only under a pre-existing subjectless workload mandate and grant. Dynamic client registration, implicit grant, resource-owner password grant, device grant, token exchange, open redirects, bearer tokens in URLs, `userinfo`, ID tokens and “Sign in with RataHQ” remain unselected.

The authoritative owners, cardinalities, transitions and revalidation cuts are fixed only in the [OAuth delegation and grant lifecycle](oauth-delegation-and-grant-lifecycle.md). The Tenant and application registry owns `OAuthClient` and subjectless `WorkloadPrincipal` registrations. The Authority, policy, and grants module owns the human `AuthorizationTransaction`/PAR, `ConsentDecision`, `AuthorizationGrant`, one-time code and refresh family plus the disjoint `WorkloadMandateDecision`, `WorkloadAuthorizationGrant`, `ClientCredentialsTransaction` and tagged access-token records. Successful code redemption atomically marks the code `redeemed`, makes its parent transaction terminal `completed`, and records the one initial issuance result; the transaction's one code slot is permanently consumed and restore cannot issue a second code. At human selection, the transaction and every descendant bind the same immutable `HumanAuthorityOrigin`: exact `SubjectId`, continuity/control-risk revisions and person invalidation epoch, `ParticipationEpochId` and revision/invalidation position, originating `MembershipId`, membership/binding epochs, application and tenant. A successor person-control cut, epoch or membership never satisfies that origin. Workload artifacts contain no `SubjectId`, synthetic/nullable human, participation epoch or application membership. No independent installation coordinate exists.

For human delegation, PAR is initially human-unbound; before rendering it binds the exact `HumanAuthorityOrigin`. The same person/participation/membership/binding origin, application, tenant, client, grant, policy, root and contest state is revalidated at rendering/approval, code issuance/redemption, access/refresh issuance, introspection and immediately before each protected read/effect. For workloads, principal, application/tenant/environment, client/key/sender constraint, mandate, workload grant, audience/purpose, policy/resource and incident state is revalidated at mandate/grant creation, every client-credentials issuance, introspection and every protected read/effect. Suspension, rotation, transfer/unlink, epoch or membership succession, revocation/expiry, contest, incident and restore fail closed. Cache, token possession or successful client authentication cannot override current authority.

The human authorization screen renders the actual application/recipient and exact semantic request; a person may narrow it. The durable human grant records the approved result. Scopes are coarse protocol capabilities only and cannot broaden or summarize away `authorization_details`. Client credentials authenticate a registered confidential client but produce a token only from one explicit current subjectless workload grant; they never self-authorize, impersonate a human, bind a membership, admit evidence, delegate onward or access a portable human view. Workload tokens are short-lived and never receive refresh tokens. Human refresh families use rotation, reuse detection, sender constraint where required and complete grant revalidation. Neither grant or token variant can convert or exchange into the other.

Authentication, application-membership binding and OAuth authorization are separate ceremonies. OAuth or direct signup may establish an application principal and request a binding, but neither silently creates a new canonical human when a plausible existing human is unresolved. Revoking a grant does not delete a membership or evidence; unlinking does not erase lawful history; duplicate-person resolution does not manufacture consent. Each lifecycle exposes its own state, notice, contest and remedy.

## Events, subscriptions and reconciliation

The complete normative profile is the [event delivery security and control-notice contract](event-delivery-security-and-control-notices.md). CloudEvents 1.0.2 structured JSON and AsyncAPI 3.1.0 describe the wire, while domain/outbox authority, current authorization and the subscription lifecycle remain internal.

Each recipient-visible data event has an opaque `source` scoped to its application and an unpredictable `id` derived independently for that exact application/subscription disclosure. The canonical internal event ID is never disclosed. Retry reuses the external ID only for the same subscription; CloudEvents uniqueness is the pair `(source,id)`. Subject, causation and operation handles are likewise application/subscription scoped. Two recipients observing the same internal fact receive unlinkable external coordinates.

Every delivery carries unpredictable `subscription_id` and `delivery_id` coordinates in covered headers/envelope fields. RFC 9530 `Content-Digest` covers the exact bytes. The versioned RFC 9421 profile fixes its signature label, algorithm identifier, ordered components, parameter set, `@method`, reconstructed public `@target-uri`, digest, content type, subscription and delivery coordinates, creation/expiry, `keyid` and profile version. Receiver inbox uniqueness uses the same subscription/delivery/event scope. Trusted-forwarding configuration is explicit and fail closed.

Pinned HTTPS signing metadata has a declared issuer, endpoint, schema, trust anchor, audience/profile, cache maximum, overlap window, revocation and compromise behavior. Endpoint validation resolves and classifies every connection-time address, pins the connection to one allowed result, rejects credentials and redirects, bounds request/response bytes and time, and revalidates endpoint or DNS change. A signature proves covered bytes and origin only; it never proves authorization, truth or receiver compliance.

Domain mutation and outbox obligation commit atomically. Delivery is at least once; duplicate, reorder, delay and gap are normal; 2xx acknowledges only durable receiver inbox acceptance. Attempts, retry/backoff, dead letter, acknowledgement and reconciliation remain durable. There is no global ordering or exactly-once claim.

Every subscription revision contains an explicit approved event-type set and schema range per type. Wildcard syntax resolves once against a governed catalog version and freezes that set and digest; it is not a live category. A later-defined type is never enrolled automatically. Adding a type or widening its schema range requires a new authorized subscription revision; no future-category enrollment capability is selected.

An ordinary event optionally carries a subscription-scoped public resource revision. It carries a random stream alias and contiguous sequence together only for a declared ordered stream/epoch. Resource, stream, revision, sequence and cursor coordinates are independently scoped per application/subscription and never expose their internal or other-recipient counterparts. Ordering exists only inside that declared stream or one disclosed resource projection; webhook arrival order is not authority, and no global order exists.

Pull/catch-up uses an opaque cursor bound to the application, subscription revision, approved-set digest, purpose, filters/schema ranges, authorization cut and expiry. It returns bounded pages and per-stream contiguous watermarks. A receiver detects a gap when a later contiguous-stream sequence skips positions, and neither server nor receiver advances that watermark over a missing, quarantined or unresolved position. Retained and currently authorized detail returns as events; after retention or erasure, exactly one authorized `current-state`, minimized `tombstone`, or non-enumerating `unavailable` item closes the already observable position/range. Unknown versions are quarantined without advancing their stream, late or lower-revision events cannot roll state back, and erased payload is never reconstructed.

Ordinary data event selection, payload construction, delayed dispatch, catch-up, and current-state reconciliation each require current application/subscription/grant/purpose/resource/field/policy authority. Suspension or revocation denies historical ordinary recovery even if a cursor was once valid. A separate application-delivery-owned `ControlNoticeChannel`, bound immutably to application, environment and one internal former-recipient binding, carries minimized revocation, erasure/tombstone, security and required-remedy notices under an independently governed obligation. It uses an unpredictable `notice_channel_id`, stable `notice_id`, fresh attempt `delivery_id`, exact `ratahq-notice-channel-id`/`ratahq-notice-id` headers, and the dedicated signed `ratahq-control-notice` profile; `ratahq-subscription-id` is forbidden. Receiver inbox identity is (`source`, `notice_channel_id`, `notice_id`), with attempts separately replay-checked. `202`/`204` proves durable receipt only; a separately authenticated action receipt is required for satisfied remedy. The retained controller/target/key/channel state survives ordinary subscription/grant/application decommission only for bounded live duties, passes the same target/signing/SSRF controls, and cannot authorize data access. Endpoint or controller loss, compromise, deletion, expiry and restore suspend or retire automation and enter remedy/fallback without making delivery unsigned, reassigning the recipient or reviving ordinary authority.

## Versioning and compatibility

The complete normative matrix is the [API schema evolution and retention contract](api-schema-evolution-and-retention.md). Compatibility is assessed against observable client/receiver behavior and current security authority, not whether a schema still parses.

Inside `/api/v1`, removals/renames; newly required input; narrowed validation; changed null/default/unit/time/identity/authority/order meaning; closed-enum expansion; changed error type/code/status/retry/backoff/acknowledgement; unrequested new event delivery; changed revision/stream/sequence/cursor/gap/id scope or advancement; and material limit/cost reduction are behavior-breaking. Optional response fields and explicitly open vocabularies are additive only after unknown-value and consumer fixtures pass. Every new event type requires an authorized subscription revision that explicitly adds it and freezes a new approved-set digest; wildcard and version negotiation never auto-enroll future types.

Privacy or authority tightening is intentionally behavior-breaking but may be enforced immediately when continued compatibility would sustain active harm. A recorded incident/policy exception names the exact change, typed client failure, notice where safe, remediation, owner, scope and expiry. Compatibility never delays revocation, erasure, disclosure reduction or security containment.

Every release has machine schema diff plus semantic review for success, error, retry, acknowledgement, subscription, authority, privacy, identity, limits, retention and SDK behavior. Every deprecation names a replacement, migration, announcement, observation/support horizon and removal boundary. Emergency retirement uses a recorded authority, exact affected clients, safe typed failure and remedy.

Historical receipt/event schema coordinates are retained only for a declared interpretation, deduplication, accountability or legal purpose with owner, horizon and review. After protected detail erasure they are minimal and non-reconstructive: no payload, canonical human identifier, hidden linkage, graph content or secret remains. Expiry produces an explicit tombstone/gap or current-state reconciliation result. Old and new major lines never share ambiguous idempotency namespaces, token audiences, event meanings or SDK majors.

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
| Tenant/application/human shell | Cross-client, cross-application, cross-tenant, suspended app, forged coordinate, duplicate-human signup and handle-swapping matrices never change authority or enumerate another human | Reject registration/resolution seam |
| OAuth AS | RFC 9700, PKCE, PAR, RAR, exact redirect/issuer/resource, code replay, consent narrowing, token/grant revocation, sender constraint and confused-client tests pass | Reject AS profile; keep delegated API unavailable |
| Identity linking | Login, participation epoch, membership/binding, OAuth origin lineage and the sole `ApplicationMembershipHandle` remain distinct under concurrency, transfer, unlink, terminal rejoin, recycled external ID, recovery and restore | Reject journey/adapter |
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

- No tenant, application, client, subject or grant inferred from an untrusted header, token field, hostname or optional default; no installation alias is accepted as authority.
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
