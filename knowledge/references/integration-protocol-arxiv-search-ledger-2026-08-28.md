---
type: Reference
title: Integration protocol arXiv search ledger — 2026-08-28
description: Reproducible accounting for the API contract, schema evolution, GraphQL/gRPC and event-delivery prior-art search.
tags:
  - references
  - arxiv
  - api
  - events
status: draft
normative_stability: descriptive
mechanism_maturity: research_only
evidence_level: sourced
---

# Integration protocol arXiv search ledger — 2026-08-28

## Reproduction

Client: `/Users/laptopdp/.codex/skills/neuroarxiv/scripts/search_arxiv.py`. Every call used `--no-widen`; category calls were sequential. Date: 2026-08-28.

Exact screens:

1. `cs.SE cs.DB`; terms `REST API evolution`, `OpenAPI backward compatibility`, `schema evolution distributed systems`, `Protocol Buffers evolution`; 15 years; 10/category: **0 + 0**.
2. `cs.DC cs.SE cs.NI`; terms `webhook reliability`, `at least once delivery`, `event driven API`, `CloudEvents interoperability`, `event schema evolution`; 15 years; 8/category: **1 + 1 + 0**, 2 unique records that recur in the broadened delivery set.
3. `cs.SE cs.NI`; terms `REST GraphQL gRPC comparison`, `contract based API testing`, `API schema validation`, `SDK code generation`, `HTTP API evolution`; 12 years; 10/category: **0 + 0**.

Each thin lane received one direct term broadening:

- API evolution: `cs.SE`; `API evolution`, `API compatibility`, `RESTful API`, `OpenAPI`, `schema evolution`; 15 years; max 12: **12**.
- Delivery: `cs.DC cs.DB`; `event delivery`, `message delivery`, `at-least-once`, `exactly-once`, `event schema`; 15 years; max 10/category: **8 + 8, 14 unique**.
- Paradigms/testing: `cs.SE`; `GraphQL`, `gRPC`, `contract testing`, `API testing`, `client code generation`; 12 years; max 12: **12**.

The initial event results are duplicates of the broadened delivery set. Final union: **38/38 unique arXiv IDs accounted for: 6 finalists, 10 supporting/trap records, 22 exclusions**.

## Candidate disposition

| # | arXiv ID | Title | Disposition |
| ---: | --- | --- | --- |
| 1 | `1912.09686` | QuickREST: Property-based Test Generation of OpenAPI-Described RESTful APIs | **Finalist — agent-reported full text; synthesis retained**: executable contract mechanism |
| 2 | `2008.12808` | A First Look at the Deprecation of RESTful APIs | **Finalist — agent-reported full text; synthesis retained**: compatibility/deprecation evidence |
| 3 | `2407.14361` | FuzzTheREST | Excluded: narrower fuzzer evaluation |
| 4 | `1811.04659` | Modern RESTful API DLs and frameworks | Excluded: descriptive overview, weak direct mechanism evidence |
| 5 | `2504.16833` | LRASGen | Excluded: LLM-generated specifications are not suitable contract authority |
| 6 | `2204.12148` | Morest | Supporting: stateful execution-feedback testing |
| 7 | `2007.10405` | Collecting Service-Based Maintainability Metrics | Excluded: maintainability metrics do not decide the protocol |
| 8 | `1901.01538` | RESTful API Automated Test Case Generation | Supporting: white-box API fault-generation counterpoint |
| 9 | `2511.18038` | MASTEST | Excluded: early LLM multi-agent test pipeline, not contract semantics |
| 10 | `2606.10465` | MASTOR | Excluded: semantic oracle generation is implementation-stage evidence |
| 11 | `2607.04325` | Using OAI Overlay to Enhance REST API Fuzzing | Excluded: useful later test-data mechanism, not selection evidence |
| 12 | `2501.08598` | LlamaRestTest | Excluded: API fuzzing optimization, not protocol decision |
| 13 | `2512.04096` | Formal Specification for Fast ACS | Excluded: internal file/RDMA delivery topology does not fit public webhooks |
| 14 | `1208.5620` | Self-Stabilizing Byzantine Resilient Topology Discovery and Message Delivery | Excluded: unrelated adversarial network-topology problem |
| 15 | `1911.11286` | LogPlayer: Fault-tolerant Exactly-once Delivery using gRPC Asynchronous Streaming | **Finalist — agent-reported full text; synthesis retained**: exposes receiver-transaction assumptions |
| 16 | `2603.14690` | Cykas sender-side causal message delivery | Excluded: causal distributed protocol is not required externally |
| 17 | `2604.04890` | Policy-Enabled Multi-Hop Routing for Cross-Chain Message Delivery | Excluded: unrelated cross-chain routing |
| 18 | `2109.12185` | Message Delivery in the Plane by Robots with Different Speeds | Excluded: term collision |
| 19 | `2608.03836` | Resume Means Resume | Supporting: effect/checkpoint conformance trap |
| 20 | `1907.06250` | Delivery, consistency, and determinism | **Finalist — agent-reported full text; synthesis retained**: delivery versus observable consistency |
| 21 | `2410.15533` | Real-time Event Joining in Practice With Kafka and Flink | Supporting: operational event-time/schema/delivery tradeoffs |
| 22 | `2312.06893` | Styx | Excluded: controlled stateful-function runtime, not recipient boundary |
| 23 | `2403.13629` | CheckMate | Excluded: internal checkpoint protocol selection |
| 24 | `2504.17106` | Transactional Cloud Applications | Supporting: transactions plus delivery/lifecycle problem map |
| 25 | `2103.10169` | Hazelcast Jet | Excluded: engine-specific performance design |
| 26 | `1410.2803` | Efficient State-based CRDTs by Delta-Mutation | Excluded: RataHQ does not need multi-master external convergence |
| 27 | `2209.05833` | White-Box and Black-Box Fuzzing for GraphQL APIs | Excluded: testing method does not remove GraphQL authority/cost concerns |
| 28 | `2003.04761` | REST vs GraphQL: A Controlled Experiment | Supporting: small query-authoring productivity evidence |
| 29 | `2012.07380` | Automatic Property-based Testing of GraphQL APIs | Supporting: GraphQL schema-derived testing capability |
| 30 | `1907.13012` | An Empirical Study of GraphQL Schemas | **Finalist — agent-reported full text; synthesis retained**: schema topology and worst-case risk |
| 31 | `2009.05632` | A Principled Approach to GraphQL Query Cost Analysis | **Finalist — agent-reported full text; synthesis retained**: required mitigation cost |
| 32 | `1906.07535` | Migrating to GraphQL | Excluded: response-size benefit does not dominate security semantics |
| 33 | `2404.05598` | Hook-in Privacy Techniques for gRPC-based Microservice Communication | Supporting: privacy interceptor helps show transport is not privacy authority |
| 34 | `1809.08319` | Generating GraphQL-Wrappers for REST(-like) APIs | Supporting: translation loses/needs relationship and auth metadata |
| 35 | `2108.11139` | Learning GraphQL Query Costs | Excluded: learned estimate adds a model where static bounded REST suffices |
| 36 | `2504.05738` | MioHint | Excluded: implementation-stage white-box testing optimization |
| 37 | `2005.08708` | A Link Generator for OpenAPI-to-GraphQL Translations | Supporting: schema translation mismatch trap |
| 38 | `2604.15465` | GraphQLify | Excluded: source-to-wrapper conversion does not establish RataHQ fit |

## Isolated-reader evidence record

One isolated reader received one paper and the decision packet only:

| Paper | Reader lane | Read result |
| --- | --- | --- |
| `1912.09686v1` | `integration_quickrest_reader` | agent reported full text; structured synthesis retained; raw transcript/page record absent |
| `2008.12808v1` | `integration_deprecation_reader` | agent reported full text; structured synthesis retained; raw transcript/page record absent |
| `1907.13012v1` | `integration_graphql_reader` | agent reported full text; structured synthesis retained; raw transcript/page record absent |
| `2009.05632v1` | `integration_graphql_cost_reader` | agent reported full text; structured synthesis retained; raw transcript/page record absent |
| `1911.11286v1` | `integration_logplayer_reader` | agent reported full text; structured synthesis retained; raw transcript/page record absent |
| `1907.06250v1` | `integration_delivery_reader` | agent reported full text; structured synthesis retained; raw transcript/page record absent |

Zero-result and thin screens are retained rather than padded. Search ranking is candidate discovery, not proof of completeness or quality. The six full-text labels are author-recorded agent reports, not independently replayable reading evidence, because raw transcripts, PDF digests and page spans were not retained. Their synthesis is evidence about the studied mechanisms only; official current standards and project constraints decide the final profile.
