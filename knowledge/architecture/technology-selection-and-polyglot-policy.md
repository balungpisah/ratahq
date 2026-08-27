---
type: Decision Record
title: Technology selection and polyglot policy
description: Technology-neutral contracts still impose real implementation constraints; RataHQ defaults to one primary language and expands only on measured whole-lifecycle evidence.
tags:
  - architecture
  - technology-selection
  - polyglot
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Technology selection and polyglot policy

Technology-neutral architecture does **not** mean programming language, database, queue, or deployment choice has no effect. It means RataHQ first fixes semantic invariants, authority, ownership, interfaces, failure behavior and evidence obligations without letting a favorite technology redefine the product. Selection then evaluates how well candidates realize those contracts.

The frozen inputs to selection are the [architecture principles](architecture-principles.md), [module interface catalog](module-interface-catalog.md), state and failure contracts, and the [architecture decision and validation program](architecture-decision-and-validation-program.md). Those contracts do not derive a language automatically; they define what every candidate must prove and what a language or topology may not silently redefine. The later [primary-language decision](primary-language-decision.md) applies this procedure and selects Rust for implementation planning subject to executable gates.

The default is **one primary language** for production application code. Libraries, infrastructure configuration, database query languages, build tooling, and isolated research notebooks do not automatically count as additional production languages, but any artifact on an authoritative or availability-critical runtime path receives the same ownership, security, test and lifecycle scrutiny.

## Fitness criteria

Candidates are evaluated against the actual RataHQ workload and team, including:

- correctness tools for explicit state machines, identity cardinality, policy decisions, versioned schemas and domain constraints;
- concurrency, transactions, idempotency, ordering, replay, cancellation, resource control and predictable failure behavior;
- security properties, mature cryptography/protocol libraries, dependency/supply-chain hygiene, patch cadence and unsafe-code boundary;
- database, graph, queue, OAuth/OIDC/passkey, policy, telemetry, testing and migration ecosystem maturity;
- performance for ingestion, graph construction, projection, API and background work at declared load and tail-latency targets;
- operability: build reproducibility, startup, memory/CPU, profiling, debugging, deployment, rollback, backup/restore integration and incident ergonomics;
- observability across traces, metrics, logs, profiles and causal event lineage without leaking sensitive data;
- interoperability and schema evolution across clients, storage, events and future replacement;
- hiring, onboarding, review depth, bus factor, accessibility of expertise and long-term maintainer availability; and
- total lifecycle cost: development, CI, testing, packaging, infrastructure, patching, upgrades, incident response, migrations, decommission and opportunity cost.

Familiarity is evidence about delivery risk, not proof of technical fitness. Novelty, elegance, benchmark headlines, hiring fashion, or freedom from budget constraints does not erase system complexity.

## Selection procedure

1. Freeze the relevant conceptual contracts and measurable workload, service objectives, security profile, data sizes, failure scenarios and operator/team assumptions.
2. Record mandatory capabilities and disqualifying gaps before comparing candidates.
3. Build representative thin vertical slices for uncertain high-risk seams: identity uniqueness/link races, authorized claim ingestion, graph snapshot/replay, projection delivery, provider outage, queue backpressure, and restore.
4. Run reproducible benchmark and fault experiments on equivalent hardware/configuration with source, dataset, warm-up, concurrency, percentile latency, throughput, resource use, correctness checks and variance disclosed.
5. Exercise dependency vulnerability response, library upgrade, deployment/rollback, schema migration, observability, profiling/debugging and on-call diagnosis—not only the happy path.
6. Estimate team and lifecycle evidence over a multi-year horizon, including the cost of the second-best candidate and the cost of replacement.
7. Publish a reviewable **decision record** with alternatives, evidence, limitations, risks, mitigations, expiration/review trigger, owner and reversible first step.

Microbenchmarks cannot select a platform. Correctness failures, missing ecosystem capability, operational brittleness, or team inability can outweigh raw throughput. Prototype results remain environment-bounded until production-like load and failure tests reproduce them.

## Polyglot admission rule

Adding another production language requires a **measured capability gap** that the primary language cannot meet within an agreed safety, correctness, performance, interoperability or operational bound after reasonable optimization and existing-library evaluation. Preference, speculative scale, access to budget, or an isolated benchmark win is insufficient.

The admission decision must show all of:

- a stable deep-module boundary where the second language owns a cohesive capability rather than scattering shared domain logic;
- representative benchmark/fault evidence for the unmet bound and the proposed improvement, including end-to-end serialization/network/storage cost;
- a versioned interoperability contract, compatibility tests, idempotency, deadlines, cancellation, backpressure, partial failure, schema evolution and migration/rollback;
- independent build, dependency, vulnerability, secret, signing, patch and incident-security ownership;
- deployment, rollback, scaling, backup/restore, local-development and disaster-recovery evidence for the added artifact;
- unified observability and trace correlation, plus profiling/debugging procedures across the boundary;
- sufficient hiring/on-call/review depth, named maintainers, succession, documentation and training;
- quantified lifecycle cost and complexity budget, including CI/toolchains, images, patch streams, duplicated libraries, generated clients, test matrix and decommission; and
- an exit strategy specifying source-of-truth ownership, data/protocol migration, compatibility horizon and conditions for returning to one language.

All conditions are conjunctive. If a claimed capability can be obtained with a library, data-store feature, asynchronous job, foreign-function boundary, managed component, or better algorithm, that alternative still receives security and lifecycle review but may avoid a second application-language ecosystem. Conversely, forcing one language is not virtuous when it measurably violates a hard production bound; the decision follows evidence.

## Architecture placement

Language boundaries follow deep modules in the [system map](system-context-and-module-map.md). They do not split one invariant, transaction, identity binding, policy decision, claim lifecycle or ownership model across runtimes without explicit distributed semantics and proof. Provider adapters may vary internally while exposing one canonical contract. Derived graph computation may be isolated from the authoritative ledger, but it cannot redefine graph eligibility or source meaning.

Code generation does not eliminate interoperability risk: generated clients, schema tooling and runtime behavior are versioned and tested on both sides. Shared databases are not a substitute for an interface and are prohibited as a way for one language/service to mutate another module's records.

## Reassessment and removal

Technology decisions have review triggers: sustained service-objective breach; scale/model change; critical vulnerability or abandoned dependency; major runtime/library release; repeated incident or recovery difficulty; maintainer/bus-factor loss; material infrastructure cost change; or architecture contract change. Reassessment uses current evidence and does not assume sunk cost proves fitness.

Every admitted language/runtime has an owner, support horizon, upgrade cadence, compatibility policy, risk register and decommission test. Unsupported toolchains, permanently pinned vulnerable dependencies, unrehearsed migrations, or ownerless services trigger restricted operation and removal planning before they become emergencies.

## Required production evidence

- A technology decision record with frozen requirements, candidates, representative benchmark corpus, fault results, security/ecosystem assessment, team assumptions, lifecycle-cost model, limitations and review triggers.
- Reproducible build and dependency manifests; supported runtime matrix; vulnerability/patch and upgrade exercises; deployment, rollback and restore evidence.
- Load, latency percentile, resource, concurrency, replay and correctness results for representative API, identity, ledger, graph and projection paths.
- For every additional production language, a complete polyglot admission packet covering the nine conjunctive requirements above and an independently reviewed exit rehearsal.
- Quarterly inventory showing production languages/runtimes, versions, owners, on-call/reviewer coverage, unsupported dependencies, interface versions and planned retirement.

## Release-blocking failures

Release is blocked by a technology without a reviewable decision record; benchmark without correctness/fault methodology; unsupported runtime or critical unmitigated dependency; non-reproducible build; deployment/rollback/restore that has not been exercised; observability gap across an authoritative path; or insufficient maintainers for safe review and incident response. A second production language is blocked without a measured capability gap, deep boundary, full interoperability/deployment/security/observability/hiring/lifecycle-cost evidence, and an exit strategy.

## Technology-selection boundary

This card governs how implementation technology is chosen. The first completed candidate comparison selects Rust over Gleam and Clojure as the one primary production language for planning. The second selects PostgreSQL as the initial authoritative database with normalized relational current state, append-addressable lifecycle history, operation receipts, and a transactional outbox; it rejects full event sourcing and premature distributed storage as initial authority. The third selects Tokio 1.x as the one async runtime and Axum over Tower as the initial HTTP adapter under supervised cooperative execution, bounded admission, durable-effect, cancellation, and shutdown rules. The fourth selects bounded OIDC and WebAuthn profiles, opaque PostgreSQL-backed session/access material, asymmetric confidential-client authentication, rustls/AWS-LC as a TLS spike baseline, and purpose-separated cryptographic custody. The fifth selects OpenAPI 3.1.2/JSON Schema 2020-12 REST/JSON, a narrow OAuth authorization server for RataHQ APIs, durable command receipts, CloudEvents 1.0.2/AsyncAPI 3.1.0 webhooks with RFC 9421/RFC 9530 integrity, explicit compatibility/deprecation and thin SDKs. External broker, graph compute engine, cloud, process/container placement, ingress/termination topology, identity/KMS vendors, authorization-server product, credential/proof formats, first SDK languages and physical topology remain unselected. These decisions do not authorize implementation; staged technology selection does not authorize implementation. “One primary language and one async runtime” remain complexity-control rules, while every selected mechanism remains subject to executable correctness, operability, expiry, and reassessment gates.
