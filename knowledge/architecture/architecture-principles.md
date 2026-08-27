---
type: Principle
title: Architecture principles
description: Provenance-first, policy-enforced architecture keeps authority singular, derivations rebuildable, disclosure purpose-bound, and mechanisms replaceable.
tags:
  - architecture
  - principles
  - authority
  - provenance
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Architecture principles

RataHQ selects a **provenance-first, policy-enforced architecture with rebuildable derived views**. It records bounded assertions and their authority before it computes interpretations; it authorizes purpose, recipient, and bounded reliance before selecting inputs; and it can discard and reconstruct every derived view from governed authoritative state and versioned artifacts. The architecture realizes the [founding laws](../vision/founding-laws.md), [canonical vocabulary](../vision/vocabulary.md), and [decision rights](../governance/decision-rights.md) without selecting a deployment topology or technology.

## Decision rules

1. **Authority has one owner.** Each authoritative registry record, identity context and binding, policy or grant, and evidence/lifecycle record has exactly one owning module and one mutation interface. Replicas, caches, search indexes, graphs, projections, analytics, and audit views may witness or derive state; none may compete for authority.
2. **Provenance precedes interpretation.** A claim first retains claimant, subject, authority, scope, purpose, evidence reference, time, consent, contest, sensitivity, affected parties, and lifecycle context under [authority and claims](../evidence/authority-and-claims.md). Authenticated origin and integrity do not establish factual truth, independence, relevance, or current validity.
3. **Causal history is durable; payloads are not immortal.** Transitions retain causation, version, authority, disposition, and dependency consequences only while authorized. [Governed erasure](../passport/retention-erasure-and-exit.md) may remove sensitive payloads and leave a minimal non-reusable tombstone; append-oriented history is not a promise of permanent inspectability.
4. **Identity semantics are narrower than personhood.** One opaque, never-reassigned `SubjectId` names exactly one identity context; one context may have many external-principal bindings, while one active exact `ExternalPrincipalRef` resolves to at most one context. Multiple deliberately unlinked contexts remain legitimate. Authentication or credential truth never proves one-human-one-context, character, contribution, claim truth, or trustworthiness.
5. **Tenant and application context is canonical and non-null.** Every `ApplicationId` belongs to exactly one `TenantId`; a standalone application receives a registry-created singleton tenant. The same pair and exact external namespace scope participate in authorization, identity uniqueness, caches, audit, events, restore, and migration. Downstream modules do not invent a missing-tenant convention.
6. **Purpose, recipient, and reliance precede computation.** Every consequential request supplies the canonical [bounded reliance proposition](../trust/reliance-proposition.md), named recipient, decision, consequence class, and recipient assurance before evidence selection, graph construction, derivation, or disclosure. A label such as “hiring,” “safety,” or “trust” is not a proposition.
7. **Permissions remain separate.** Admission, retention, derivation, disclosure, and explanation are five independent permission classes. Authentication grants none. A permit for one class, purpose, recipient, subject, resource, field set, application, tenant, time, or version cannot be widened or reused as another.
8. **Authorization and information-flow control are defense in depth.** Every protected operation crosses a deny-by-default enforcement seam, while protected-input noninterference independently prevents unauthorized material from changing value, confidence, eligibility, availability, explanation, timing class, refresh behavior, or downstream action. A read permit does not imply permission to derive, train, rank, export, or disclose.
9. **Graphs are typed derived views, never truth.** A graph is a versioned proposition-bounded interpretation of eligible source records. It cannot flatten claim kinds, contexts, authorities, or lifecycle states, and a graph, graph database, path cache, or search index never becomes the source of truth or writes an inference into identity or evidence.
10. **The four trust outputs do not fuse.** Common standing, recipient-relative trust, evidence sufficiency, and bounded substantive assessment answer different questions under [trust outputs](../trust/trust-outputs.md). A rating presents exactly one named output; no universal score, whole-person rank, color, or hidden composite replaces them.
11. **Common is a restricted mode, not a universal prior.** Common standing is available only for a complete `limited-reversible` surface through an expiring subject-presented grant to one named authenticated Advisory viewer. It is not a directory, reverse search, bulk or account-gated publication, material shortlist, essential-opportunity allocator, or input to `material-controlled` or `high-consequence` computation.
12. **Material derivations are causally Common-independent.** Runtime removal of Common artifacts is necessary but insufficient. Method generation, selection, tuning, validation, and approval also require precommitted Common-blind [design-selection lineage](../trust/common-independence-and-design-lineage.md); missing or uncertain lineage makes the class unavailable.
13. **Deterministic full rebuild is the correctness oracle.** Incremental maintenance may reduce latency or work, but a deterministic full rebuild from an authorized source watermark plus pinned policy, vocabulary, mapping, anchor, method, schema, code, parameter, and randomness artifacts defines correctness. Incremental-only correctness is rejected; divergence quarantines the derived version rather than blessing current cache state.
14. **Consistency and freshness are interface facts.** Each interface states its authoritative revision or watermark, processed watermark, gaps, invalidations, generated time, policy/schema/method versions, staleness bound, and permitted consequence classes. Eventual state is never presented as strongly current, and partial state is never presented as complete.
15. **Derivation, projection, cryptography, and methods are replaceable.** Graph engines, projection formats, search mechanisms, identity providers, cryptographic schemes, protocols, formulas, and model implementations are adapters or implementation choices behind a seam. Replacement must preserve semantic identifiers, authority, lineage, failure behavior, lifecycle effects, and rebuild evidence; cryptographic proof never turns a signed assertion into truth.
16. **Explanation is generated from authorized lineage.** A material output exposes its proposition, eligible authority classes, exclusions under public rules, uncertainty, source and processed watermarks, policy and method versions, lifecycle state, limitations, and contest route. Explanation must be useful without revealing hidden linkage, protected inputs, security controls, or another tenant's existence.
17. **Safe refusal is a first-class successful outcome.** `deny`, `challenge`, `conflict`, `unavailable`, `not answerable`, `assurance-insufficient`, and `categorically prohibited` remain typed and non-stigmatizing. A safe refusal identifies the failed contract class and correction, appeal, or narrower-proposition route without claiming the subject is untrustworthy or exposing protected reasons.
18. **Lifecycle change propagates by dependency, not mutation of history.** Correction, dispute, withdrawal, revocation, expiry, source loss, unlinking, policy change, erasure, exit, method withdrawal, and recipient breach append or record governed transitions, invalidate dependent views, and trigger recomputation, notice, restriction, or deletion. They do not silently rewrite old meaning or resurrect state on restore.
19. **Accountability is evidence, not ambient access.** Audit retains the least identifying causal proof needed to review authority and effects. It is separately authorized, purpose- and retention-bounded, and cannot become a second passport, people-search corpus, graph input, behavioral profile, or product analytics source merely because it is tamper-evident.
20. **Logical decomposition does not dictate physical design.** A logical module seam does not imply a microservice, network hop, process, repository, team, programming language, database, graph store, blockchain, queue, cloud, or deployment unit. Several modules may share one deployable when their interfaces, ownership, access paths, transactions, and tests preserve depth and locality.
21. **Topology and language follow measured evidence.** No blockchain is necessary to call a history a ledger, no graph database is necessary to derive a graph, and no programming language is selected by these principles. The later [technology-selection policy](technology-selection-and-polyglot-policy.md) evaluates replacements against the fixed semantic contract.
22. **Production claims require operational evidence.** A source-supported law or RataHQ synthesis does not prove an implementation. Release claims require interface conformance, rebuild equivalence, authorization/noninterference, tenant isolation, lifecycle, restore, failure-injection, explanation, and audit reconciliation evidence against the deployed version.

## Rejected substitutions

The following substitutions are architecture errors, not implementation alternatives:

| Rejected substitution | Required correction |
| --- | --- |
| Graph, projection, search result, cache, audit record, authentication result, or credential as source of truth | Return to the singular owning module and preserve provenance. |
| A universal score or whole-person “trustworthiness” field | Request one admissible proposition and one of the four separately labeled outputs. |
| Login, credential, payment, tenant membership, or application ownership as authority | Resolve the exact independent grant and permission class. |
| Blockchain or physical immutability as a necessary ledger property | Demonstrate governed causal history, integrity, erasure, restore, and accountability semantics with a replaceable mechanism. |
| Incremental updates as the only correctness definition | Run deterministic full rebuild and compare at the declared tolerance. |
| A microservice per logical module | Choose topology later from transactions, load, failure isolation, operations, and measured cost. |
| Architecture documentation that selects a programming language | Preserve the technology-neutral contract and use the later evidence-based selection procedure. |

## Interface consequences

The [authority, state, and computation planes](authority-state-and-computation-planes.md) show legal and forbidden flows. The [module interface catalog](module-interface-catalog.md) assigns one interface, owned state, typed outcomes, consistency promise, and test surface to each deep module. The [system context and module map](system-context-and-module-map.md), [registry contract](tenant-and-application-registry.md), [identity contract](identity-context-and-external-account-binding.md), [authentication contract](authentication-session-and-recovery.md), [authorization contract](authorization-and-policy-enforcement.md), [ledger runtime](ledger-graph-and-projection-runtime.md), and [application integration contract](application-api-and-event-contract.md) specialize these rules without changing them.

## Evidence posture

- **Source-supported:** the identity cardinality, tenant/application rule, five permissions, four trust outputs, Common restrictions, reliance fields, governance chain, claim lifecycle, erasure outcomes, and noninterference duties are inherited from linked `stable` or `agreed` canonical cards.
- **RataHQ synthesis:** the singular module ownership, plane arrangement, deterministic rebuild oracle, and interface consequences are reasoned conceptual architecture derived from those contracts. They are selected for this architecture phase but are not field evidence.
- **Untested intuition:** particular performance, scaling, team, topology, storage, protocol, cryptographic, and programming-language choices remain hypotheses until representative measurement. No untested intuition may be cited as authority or production validation.
