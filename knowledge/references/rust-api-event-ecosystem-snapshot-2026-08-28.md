---
type: Reference
title: Rust API and event ecosystem snapshot — 2026-08-28
description: Dated official-source observations for Rust JSON/OpenAPI validation and generation, CloudEvents/AsyncAPI, HTTP problems, webhook signing and OAuth integration candidates.
tags:
  - references
  - rust
  - api
  - events
  - oauth
status: draft
normative_stability: descriptive
mechanism_maturity: research_only
evidence_level: sourced
---

# Rust API and event ecosystem snapshot — 2026-08-28

## Method and limit

Versions came from crates.io metadata via `cargo search`/`cargo info`; features and advertised specification support came from each crate's published metadata/source documentation. Standards status came from the official sources linked below. Versions are dated observations, not pins, dependency admission or production endorsement.

## Standards/tooling tension

OpenAPI 3.2.0 is current. The [official specification](https://spec.openapis.org/oas/v3.2.0.html) is newer than the selected Rust baseline: `utoipa` 5.5.0 exposes OpenAPI 3.1 and `openapi-to-rust` 0.14.0 calls 3.2 experimental. RataHQ therefore selects OpenAPI 3.1.2 for the first interoperable contract and requires a 3.2 spike before promotion. JSON Schema stays at [2020-12](https://json-schema.org/specification). AsyncAPI uses current [3.1.0](https://www.asyncapi.com/docs/reference/specification/v3.1.0); CloudEvents uses stable [1.0.2](https://github.com/cloudevents/spec/tree/v1.0.2).

## Candidate observations

| Candidate | Official-source observation | Disposition and load-bearing caveat |
| --- | --- | --- |
| `serde` 1.0.229 | Current crates.io serialization framework. | Selected baseline candidate. Generic derive behavior does not encode closed-input/open-response asymmetry, opaque IDs, decimal/time policy or public compatibility. Wire/domain adapters remain explicit. |
| `schemars` 1.2.2 | Rust 1.74; JSON Schema generation with explicit OpenAPI 3.0 transformations and many type features. | Counter-check candidate only. Generated schema must never overwrite the contract, and transformations/defaults must be fixture-tested. |
| `jsonschema` 0.52.0 | Rust 1.85; validation with default HTTP/file resolution and selectable rustls provider; conformance feature available. | Selected validation spike. Disable external resolution and vendor schemas; test official suite plus hostile depth, regex, URI and numeric inputs. Defaults otherwise create SSRF/local-file risk. |
| `utoipa` 5.5.0 | Rust 1.75; OpenAPI 3.1; Axum extras and many type integrations. Source serializes version 3.1.0 and does not expose 3.2. | Selected documentation/comparison candidate, not contract authority. Feature additions and derives can change output; diff every generated artifact. |
| `openapi-to-rust` 0.14.0 | Rust 1.88; advertises typed Rust models, HTTP/SSE clients and Axum servers from OpenAPI 3.0/3.1 with experimental 3.2. | SDK/server-codegen spike only. Generated types stay outside domain modules. Experimental dialect support is not evidence of semantic compatibility. |
| `cloudevents-sdk` 0.9.0 | Official Rust CloudEvents SDK; Axum, Reqwest, HTTP/Hyper and broker integrations are feature-gated. | Selected envelope adapter spike. It does not supply RataHQ event minimization, schema compatibility, subscription authority, retry, dead letter or catch-up. |
| `roas-asyncapi` 0.4.0 | Parser/validator advertising AsyncAPI 2.6/3.0/3.1; default feature is 3.1. | Validation spike candidate. Low version and ecosystem maturity require official-schema cross-validation; no runtime authority or codegen reliance. |
| `asyncapi-rust` 0.5.0 | Rust 1.85; generates AsyncAPI 3.0 for WebSockets and async protocols. | Counter-candidate because the selected contract is 3.1 and external delivery is HTTP webhook. Useful only if output equivalence is proven. |
| `http-api-problem` 0.60.0 | Axum and JSON Schema features; package description still names RFC 7807. | Adapter candidate only. RFC 9457 member handling, safe extensions, localization and non-enumeration need RataHQ-owned tests. |
| `httpsig` 0.0.26 | Rust 1.85; advertises RFC 9421; tracing enabled by default; RSA optional. | Webhook signature spike only. Low pre-1.0 version, exact covered-component profile, secret-safe tracing, Ed25519, proxy reconstruction and official vectors are admission gates. |
| `http-content-digest` 0.2.0 | Implements `Content-Digest` on `http` request/response types. | Spike companion only. Algorithm allowlist, exact raw-body boundary and streaming/body-rewrite behavior need independent vectors. |
| `serde_jcs` 0.2.0 | Rust 1.85; advertises RFC 8785 canonicalization. | Conditional semantic-fingerprint candidate, not general JSON transport or webhook verification. Numeric/Unicode input profile must be restricted before canonicalization. |
| `oauth2` 5.0.0 | Rust 1.65; client library with PKCE and HTTP clients; default Reqwest/rustls. | Existing relying-party/client building block only. It is not a RataHQ authorization server and does not provide PAR/RAR consent, grant authority, token lifecycle or resource-server policy. |
| `axum` 0.8.9 | Current selected HTTP adapter line at snapshot date. | Already selected by runtime decision. Extractors/middleware may parse transport only; current application authority and command semantics remain owned ports. |

## Components deliberately not selected

- No Rust authorization-server framework is selected. The security boundary is too consequential to infer completeness from a crate name; the implementation packet must compare dedicated AS products/libraries against PAR, RAR, opaque tokens, grant lifecycle, current-state authorization and operational isolation.
- No generic AsyncAPI generator is selected. Hand-authored event semantics plus schema validation and fixtures come first.
- No generic retry SDK is selected. Consequential retry depends on original semantic command and idempotency receipt, not transport error class alone.
- No GraphQL or gRPC public framework is selected. A later measured adapter must pass the same authority/privacy/compatibility gates without becoming canonical.
- No HTTP-signature crate is admitted. `httpsig`/`http-content-digest` are compatibility-spike inputs only; an external verifier implementation must independently agree on every byte and signature component.

## Dependency-admission questions

Before any candidate enters product code, record locked version/features/MSRV, transitive licenses/advisories, unsafe/FFI/native build, default network/file access, duplicate JSON behavior, size/depth/regex bounds, panic behavior, no-log guarantees, official conformance suite, cross-language fixtures, reproducible code generation, maintenance/abandonment signal, update/rollback procedure and semantic-diff owner.

The most important ecosystem finding is negative: no crate simultaneously supplies RataHQ's tenant/application shell, external-principal linkage, rich current grant, command receipts, privacy projection, event minimization, delivery reconciliation and version policy. Those stay in owned deep modules; libraries implement narrow protocol mechanics.
