---
type: Research Synthesis
title: API, event and versioning research
description: Greenfield prior-art and current-standards research selects a contract-first REST/JSON API, narrow OAuth delegation, durable command receipts, CloudEvents webhooks, explicit evolution rules and thin SDKs for RataHQ.
tags:
  - prior-art
  - api
  - events
  - oauth
  - versioning
status: draft
normative_stability: historical
mechanism_maturity: not_applicable
evidence_level: prior_art_supported
---

# API, event and versioning research

## Mode and decision packet

**Mode:** Greenfield. RataHQ has frozen semantic and architectural contracts but no implementation or public API to preserve.

**Mechanism question:** Which public API, serialization, delegation, command-resolution, event-delivery, compatibility and SDK profile lets many mutually isolated applications use one trust/evidence infrastructure without inventing identity, tenant or authorization semantics in every client?

**Success criteria:** exact application/owning-tenant/client authority; explicit many-to-one links from application users to one canonical RataHQ human without global correlation; bounded current-state queries; durable idempotent consequential commands; resolvable unknown commit; at-least-once notifications plus reconciliation; explicit version compatibility; common-language interoperability; attack-resistant OAuth and webhook profiles; and machine-executable contracts.

**Non-goals:** choosing product endpoints, implementing the API, offering general identity/login to the internet, choosing cloud/ingress, promising exactly-once external effects, exposing the graph for arbitrary traversal, selecting first SDK languages, or advancing production readiness.

**Frozen constraints at the time of research:** Rust, Tokio/Axum, PostgreSQL authority, opaque sessions/access tokens, explicit external-principal binding, canonical non-null tenant, application-scoped handles, current authorization, durable operation receipts, transactional outbox and no derived trust output as source truth. The original packet assumed one Subject ID per identity context rather than per human; the 2026-08-28 semantic repair supersedes that assumption with one canonical human per `SubjectId` and removes the independent installation coordinate.

## Search and candidate accounting

The deterministic NeuroArxiv client ran three exact no-widen screens. The API-evolution screen and the REST/GraphQL/gRPC comparison screen returned zero; the event screen returned two records. One bounded term broadening per lane returned 12 API-evolution records, 14 unique delivery records and 12 API/paradigm records. The union is **38 unique verified arXiv records**: **6 finalists, 10 supporting/trap records and 22 exclusions**, each dispositioned exactly once in the [search ledger](../references/integration-protocol-arxiv-search-ledger-2026-08-28.md).

Each finalist was assigned to a separate isolated agent, and each agent reported a full-text read with structured mechanism, limitation, use and fit. Only the resulting paper-specific synthesis and the lane/result table were committed; raw reader transcripts, PDF digests and page spans were not retained. The packet therefore treats these as **agent-reported full-text reads with synthesis-only provenance**, not independently reproducible full-read records. Current IETF, OpenAPI, JSON Schema, CloudEvents and AsyncAPI sources supplied normative/current status; dated crate metadata supplied implementation-candidate facts. Research mechanisms do not override constitutional authority boundaries.

## Evidence map

### Executable HTTP contracts and evolution

| Paper and read level | Direct evidence | Use, trap and score |
| --- | --- | --- |
| Karlsson, Čaušević & Sundmark, [*QuickREST*](https://arxiv.org/abs/1912.09686v1), arXiv:1912.09686v1 — **agent-reported full text; synthesis-only provenance** | Generates conforming and deliberately invalid requests and response oracles from OpenAPI; reuses returned identifiers for stateful sequences and shrinks failures. Its industrial/open-source evaluation found validation faults and spec/implementation drift. | Make the contract executable with positive, negative, stateful and undeclared-response tests. Trap: it used OpenAPI 2.0, cannot test properties absent from the schema, and does not prove RataHQ authorization, privacy, idempotency or events. **9/10**. |
| Yasmin, Tian & Yang, [*A First Look at the Deprecation of RESTful APIs*](https://arxiv.org/abs/2008.12808v1), arXiv:2008.12808v1 — **agent-reported full text; synthesis-only provenance** | RADA analyzed 2,224 specifications from 1,368 APIs. Of 251 versions introducing breaking changes, 87.3% had no preceding deprecation information; replacement information and runtime notice were uncommon. | Require machine deprecation, replacement, removal boundary, telemetry and proactive notice. Trap: heuristic/spec-corpus results do not measure actual client migration success or changes outside its analyzed elements. **8/10**. |

### Client-composable query surfaces

| Paper and read level | Direct evidence | Use, trap and score |
| --- | --- | --- |
| Wittern et al., [*An Empirical Study of GraphQL Schemas*](https://arxiv.org/abs/1907.13012v1), arXiv:1907.13012v1 — **agent-reported full text; synthesis-only provenance** | Across 16 commercial and 8,399 valid unique GitHub schemas, the paper finds broad super-linear worst cases and list cycles enabling exponential responses under its model; pagination was not applied consistently. | Evidence against making RataHQ's sensitive evidence graph freely client-composable. Trap: schema topology does not establish resolver cost, authorization leakage or real production query traffic. **8/10**. |
| Cha et al., [*A Principled Approach to GraphQL Query Cost Analysis*](https://arxiv.org/abs/2009.05632v1), arXiv:2009.05632v1 — **agent-reported full text; synthesis-only provenance** | Formal linear-time static resolve/type complexity yields configured upper bounds. On 10,000 generated pairs for two commercial APIs, it reported no underestimates; median analysis took 3.0 ms and 95% completed below 7.3 ms. | If a later read façade exists, require bounded lists, resolver weights, static admission, runtime ceilings and preferably persisted queries. Trap: configuration must match resolvers; the work does not address privacy, purpose, authorization or mutations. **8/10**. |

### Delivery semantics and recovery

| Paper and read level | Direct evidence | Use, trap and score |
| --- | --- | --- |
| Roohitavaf et al., [*LogPlayer*](https://arxiv.org/abs/1911.11286v1), arXiv:1911.11286v1 — **agent-reported full text; synthesis-only provenance** | A durable ordered WAL, per-target FIFO stream, epochs/checkpoints and atomic target effect-plus-index produce its exactly-once claim; TLA+ models check safety/liveness under bounded assumptions. | Recipient/subscription-scoped external event IDs, per-stream sequence/revision, durable replay and receiver atomic dedupe are useful. Trap: arbitrary webhook recipients do not share the target transaction or FIFO gRPC assumptions, so RataHQ cannot export the claim. **8/10**. |
| Trofimov et al., [*Delivery, consistency, and determinism*](https://arxiv.org/abs/1907.06250v1), arXiv:1907.06250v1 — **agent-reported full text; synthesis-only provenance** | Formalizes that delivery count alone is insufficient: nondeterministic, non-commutative processing must make relevant state recoverable before dependent output or recovery can contradict already observed output. | Specify accepted-state durability, notification delivery, acknowledgement, ordering and recovery separately. Trap: the FlameStream prototype and latency results concern controlled stream processors, not public webhooks, authorization or erasure. **9/10**. |

## Cross-paper synthesis

Directly supported findings:

- A machine-readable interface can generate useful positive, negative and stateful conformance tests, but only for semantics actually represented.
- Breaking change management needs explicit machine-readable deprecation and active consumer communication; version numbers alone are weak protection.
- GraphQL's expressiveness requires a separate cost-admission system even before RataHQ's field authorization, purpose and privacy requirements are considered.
- “Exactly once” is an end-to-end state and recovery property, not a transport flag or broker/gRPC feature.
- Stable sequence/checkpoint information and atomic receiver effect-plus-deduplication can strengthen consumers, but a sender cannot impose that receiver transaction.

RataHQ inferences, not paper claims:

- Contract-first REST/JSON is the least authority-bearing initial surface: explicit endpoints make purpose, recipient, command, precondition and response projection reviewable.
- Domain mutation plus outbox insertion must be atomic in PostgreSQL; external delivery stays at least once with catch-up.
- OAuth Rich Authorization Requests can carry RataHQ's exact grant semantics more faithfully than scopes, but the internal grant remains authoritative.
- Application-scoped subject handles and explicit external-principal binding prevent the integration API from becoming a global join service.
- A contract bundle, not a Rust derive or SDK generator, must remain canonical because RataHQ accepts many applications and languages.

## Current standards check — 2026-08-28

- [OpenAPI 3.2.0](https://spec.openapis.org/oas/v3.2.0.html) is the current published OAS (2025-09-19). The specification itself warns about untrusted external references, reference-cycle exhaustion and unsanitized Markdown/HTML. The selected Rust generation candidate supports 3.1 and calls 3.2 experimental, so RataHQ freezes 3.1.2 pending a compatibility spike rather than confusing newest with safest.
- [JSON Schema 2020-12](https://json-schema.org/specification) remains the current JSON Schema version and is selected for standalone data contracts.
- [CloudEvents 1.0.2](https://github.com/cloudevents/spec/tree/v1.0.2) remains the stable core/HTTP/JSON/webhook release; it standardizes the event envelope, not delivery, authorization, ordering or reconciliation.
- [AsyncAPI 3.1.0](https://www.asyncapi.com/docs/reference/specification/v3.1.0) was released 2026-01-31 as a non-breaking minor and is selected to describe webhook operations. Its document does not create runtime guarantees.
- [RFC 9110](https://www.rfc-editor.org/rfc/rfc9110.html) defines safe/idempotent methods, validators and `If-Match`; idempotency of RataHQ POST commands still needs the application receipt protocol.
- The latest `Idempotency-Key` work, draft-ietf-httpapi-idempotency-key-header-07, is expired as of this review. RataHQ may use the familiar header name but must publish and test its own key scope, fingerprint, replay, conflict and retention semantics.
- [RFC 9457](https://www.rfc-editor.org/rfc/rfc9457.html) supplies Problem Details and requires clients to ignore wrong-typed standard members; problem extensions still need RataHQ privacy and non-enumeration policy.
- [RFC 9700](https://www.rfc-editor.org/rfc/rfc9700.html) is the OAuth security BCP. [RFC 9126](https://www.rfc-editor.org/rfc/rfc9126.html) supplies PAR, [RFC 9396](https://www.rfc-editor.org/rfc/rfc9396.html) supplies fine-grained `authorization_details`, [RFC 8707](https://www.rfc-editor.org/rfc/rfc8707.html) binds a target resource, and RFC 8414/9728 publish server/resource metadata.
- [RFC 9421](https://www.rfc-editor.org/rfc/rfc9421.html) requires each application profile to name covered components and signature parameters. [RFC 9530](https://www.rfc-editor.org/rfc/rfc9530.html) supplies `Content-Digest`. This supports signing transmitted webhook bytes without JSON reserialization.
- [RFC 8785](https://www.rfc-editor.org/rfc/rfc8785.html) canonicalizes restricted JSON, but its numeric/Unicode constraints do not make it a general semantic-normalization layer.

## The selected path

Select the [multi-application integration protocol](../architecture/multi-application-integration-protocol-decision.md):

- OpenAPI 3.1.2 plus JSON Schema 2020-12 as an executable contract-first REST/JSON API;
- an exact application/owning-tenant/client shell, one canonical human per `SubjectId`, many application memberships per human, and application-scoped subject handles;
- a narrow RataHQ OAuth authorization server using code + PKCE, mandatory PAR, RAR and audience binding, while explicitly refusing general OIDC-provider scope;
- explicit consequential commands with idempotency key, semantic fingerprint, precondition and durable operation receipt;
- bounded privacy-filtered queries and RFC 9457 problems;
- CloudEvents 1.0.2 structured JSON over signed HTTPS, transactional outbox, at-least-once delivery, per-resource sequence/revision and pull reconciliation;
- `/api/v1`, semantic compatibility review, executable schema diffs and explicit deprecation lifecycle; and
- thin generated SDKs that remain subordinate to the contract and application-owned domain semantics.

This is one coherent path, not a menu. REST, OAuth and CloudEvents are selected because their seams can be kept narrow and independently conformance-tested—not because standards eliminate domain design.

### First executable step

After separate implementation authorization, build a disposable two-application/two-tenant protocol harness. Prove opaque handle separation, narrowed PAR/RAR consent, unknown-commit resolution and duplicate/reordered/gapped signed CloudEvents from a non-Rust client. Preserve the conformance packet and delete the harness before admitting product dependencies.

### Verification plan

The decision's acceptance matrix covers schema dialect/conformance, HTTP semantics, tenant/app confusion, OAuth, identity linking, command uncertainty, query privacy/cost, safe errors, event atomicity, delivery/reconciliation, signature/proxy/replay, compatibility/deprecation, cross-language SDK behavior, abuse capacity, recovery and dependencies. Mutation tests ensure documentation cannot lose its load-bearing rules unnoticed; they do not prove runtime behavior.

### Load-bearing risk

The largest risk is **transport authority inflation**: a valid OAuth token, tenant header, subject handle, `202`, event signature, schema-valid payload or generated SDK call may be treated as sufficient domain authorization or truth. Every adapter must resolve current server-side authority and map only to a bounded application command/query/event fact.

## Alternates considered

- **GraphQL canonical API:** useful for consumer-selected read shapes, but loses because it adds graph traversal, response-cost and field-policy attack surfaces at the most privacy-sensitive boundary.
- **gRPC/Protobuf canonical API:** strong controlled-service tooling and streaming, but loses for the initial public boundary on broad HTTP/browser/tool interoperability and human-auditable privacy projections. It remains an internal candidate only after measurement.
- **External broker:** loses because applications would inherit broker identity, ACL, checkpoint and topology coupling without a demonstrated volume need.
- **Exactly-once delivery claim:** loses because RataHQ cannot participate in the arbitrary recipient's effect-plus-checkpoint transaction.
- **OpenAPI 3.2 now:** loses temporarily on validated ecosystem maturity; a conformance spike can promote it later.
- **General OIDC provider:** loses because delegated RataHQ API access does not require RataHQ to become a universal identity/login service.
- **Scopes-only OAuth:** loses because the existing grant needs exact action, subject/resource, purpose, recipient and retention dimensions.
- **Hand-written per-language SDK semantics:** loses because it guarantees drift and pushes authorization/retry interpretation to each client.

## Open thread

Research does not choose the OAuth authorization-server implementation, first SDK languages, numeric limits/retention, ingress and issuer topology, first-party mobile/browser classes, production RFC 9421 crate/algorithm admission or the event volume threshold for introducing a broker. Representative consumer and deployment evidence must choose them without reopening the selected semantic boundaries.
