---
type: Contract
title: Derivation views and deterministic rebuild
description: Immutable pre-run specifications, linked run records, eligibility snapshots, dependency indexes, invalidation, and deterministic rebuild keep every graph and trust output derived, inspectable, and safely replaceable.
tags:
  - architecture
  - derivation
  - rebuild
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Derivation views and deterministic rebuild

Every graph, eligibility set, trust result, passport projection, explanation view, search document, analytic rollup, and audit presentation is a rebuildable interpretation of authoritative state. None owns identity, authority, policy, grants, evidence, or source lifecycle. Incremental processing is permitted only as a performance optimization; deterministic full rebuild from an authorized source cut is the correctness oracle.

The derivation runtime exposes a small interface: seal an authorized pre-run specification; evaluate that specification against its exact authorized snapshot; return a versioned run record/result or safe refusal; invalidate by canonical dependency; replay an exact historical run where retained artifacts permit; and rebuild a derived family from another sealed specification. Storage layout, graph engine, queue, cache, numerical library, and internal adapters stay behind that seam. The interface composes with [architecture principles](architecture-principles.md), [authoritative state and lifecycle](authoritative-state-and-lifecycle.md), [recipient assurance evidence and lifecycle](recipient-assurance-evidence-and-lifecycle.md), [information-flow and disclosure enforcement](information-flow-and-disclosure-enforcement.md), and the failure semantics in [consistency and failure model](consistency-and-failure-model.md).

## Derivation object model

The runtime keeps seven distinct derived/control objects. Their identities are content-addressed or equivalently immutable within an owning namespace; replacement creates a new version rather than changing prior meaning.

### Derivation specification / Run authorization

An immutable pre-run **Derivation specification** (also called the **Run authorization**) is sealed before any protected computation. It records:

- specification identity and content digest; requested output class; complete versioned [bounded reliance proposition](../trust/reliance-proposition.md), purpose, accountable recipient/relying party, consequence class, Assurance requirement and proposition-specific assurance-decision identities, decision informed, authorization expiry, and permitted publication class;
- authoritative source and invalidation cut with per-stream or per-partition watermarks; exact immutable Eligibility snapshot identity/digest and eligible object/dependency IDs and versions; lifecycle dispositions; declared gaps and excluded inputs with reason;
- identity-context scope and authorized linkage facts without exposing or inferring unrelated contexts; canonical `ApplicationId` and non-null `TenantId` context where the run is application-mediated;
- policy set, grants/consent/delegation, exact recipient and downstream-processor assurance aggregate revisions plus assurance/invalidation watermarks, information-flow labels and allowed declassifications, retention class, and authorization/enforcement decision identities;
- graph schema, typed edge rules, vocabulary/mapping packs, anchor/root set, eligibility and invalidation rules, output schema, and explanation contract versions;
- method/code artifact, parameters, numerical environment and declared tolerance, deterministic ordering and reduction rules, randomness seed where relevant, external dependency captures, and producer/adapter versions;
- uncertainty method, residual-influence tolerance set and evidence, evaluator/reviewer lineage, approval and expiry, plus design-selection lineage and Common-independence disposition where required.

The specification contains no output identity, output digest, generated time, observed equivalence result, superseding-run identity, or post-run publication result. It fixes authorization, exact source/invalidation cut, eligible input snapshot, method, configuration, ordering, numerical environment, and randomness before execution. If any material dependency changes or cannot be read at the declared revision, execution returns `stale` or `unavailable`; it does not edit or re-seal the specification after seeing a result.

### Derivation run record / Result manifest

An immutable post-run **Derivation run record** (also called the **Result manifest**) is created only after an attempt reaches a recordable disposition. It records:

- run identity and exact specification identity/content digest; workload/actor, attempt identity, started/completed/recorded times, and implementation/adapter identity actually observed;
- validated source, invalidation, policy, grant, recipient/processor assurance and artifact revisions/watermarks actually read; Eligibility snapshot and input/dependency digest; gaps, cancellation and partial-effect disposition;
- output identity/digest and schema, processed source and invalidation watermarks, completeness/freshness/lifecycle, uncertainty, numerical/tolerance result, and safe failure where no output exists;
- replay and incremental/full-rebuild equivalence evidence, invariant and golden-fixture results, predecessor or superseded-run linkage, invalidation dependencies, and audit causation; and
- publication disposition: `not-publishable`, `quarantined`, `candidate`, `published`, `superseded`, `invalidated`, `expired`, or `deleted`, with the separately authorized publication decision/effect reference.

The run record faithfully states what happened; it cannot widen, repair, or substitute the pre-run authorization. Both objects are immutable as semantic records, while their protected payload references still obey retention, erasure, source-loss, and access policy. If a required retained artifact disappears legitimately, a historical run may remain minimally identified while replay returns `unavailable-artifact`.

### Eligibility snapshot

An immutable **Eligibility snapshot** is the proposition-specific, policy-evaluated source set at one declared source cut. Eligibility is computed after purpose, recipient, reliance, consequence, recipient assurance, authority, lifecycle, information-flow, visibility, semantic-path, retention, and Common restrictions are known. Broad possession or read authorization does not imply graph or output eligibility.

Each included object names its exact version, semantic class, dependency role, controlling source, authority, visibility, lifecycle state, materiality role, represented time, and reason for inclusion. Each material exclusion records a safe reason category without leaking protected existence. Missing policy, lineage, recipient assurance, material dependency, or influence evaluation returns unavailable; the runtime does not weaken the proposition, infer a substitute recipient, use hidden linkage, or silently reduce the evidence set.

### Typed graph view

A **Typed graph view** is a replaceable representation of selected eligible objects and directional dependencies. Nodes and edges retain semantic class, relation type, provenance, controlling source, authority, proposition compatibility, visibility, lifecycle, represented time, and version. Copies or signatures of one upstream object retain one canonical dependency identity and do not multiply independence.

Graph topology never decides admission, identity, truth, authority, policy, disclosure, or lifecycle. Inferred edges are scoped run products, cannot be written back as claims or bindings, and cannot become eligibility inputs unless a separately authorized source object is admitted through the evidence owner. Hidden identity linkage neither changes value nor selects unavailability without the deliberately authorized assurance process in the canonical identity/influence policy.

### Trust result view

The runtime preserves the four outputs in [trust outputs](../trust/trust-outputs.md) as distinct result types:

1. **Common standing** is available only for an approved common-view proposition class whose complete surface is `limited-reversible`, with one common authorized input universe. The Derivation specification binds that class and common input universe; each access separately binds one named authenticated Advisory viewer and an expiring subject-presented grant. Requester identity is accountability-only and cannot change the specification, value, comparison population, availability, or reason trace. Directory enumeration, reverse search, bulk publication, systematic shortlisting, essential-opportunity allocation, or any material/high surface makes this mode unavailable.
2. **Recipient-relative trust** uses one named recipient's roots and direct experience. For `material-controlled` or `high-consequence` use, it is independent of relevant Common information both at runtime and throughout candidate generation, selection, tuning, validation, and approval. Missing or uncertain design-selection lineage makes the whole overlapping class unavailable.
3. **Evidence sufficiency** returns sufficient, limited to a narrower question, or not answerable from authorized evidence. It never hints that undisclosed adverse material exists, and standing cannot manufacture sufficiency.
4. **Bounded substantive assessment** records the accountable interpreter, exact question, method, authorized evidence, conclusion, uncertainty, lifecycle, and contest route. It owns favorability or refusal; neither standing nor sufficiency silently supplies that conclusion.

The four result types may be presented together but are never combined into an unlabeled number, rank, band, or color. A graph engine or projection format is replaceable and has no authority to collapse these contracts.

### Projection view

A projection is a minimized, recipient- and purpose-bound disclosure assembled from an eligible result plus current authorization, flow-control, freshness, explanation, and recipient-assurance decisions. It records source, Derivation specification, run record/result, Assurance requirement, assurance-decision, and recipient/processor assurance revision/watermark versions plus one of the explicit lifecycle modes and states in [projection lifecycle delivery](../trust/projection-lifecycle-delivery.md). A cached package, screenshot, export, credential, signature, selective-disclosure proof, assurance decision, or delivery receipt does not become source truth or recipient control evidence.

Projection construction follows [projection and selective disclosure](projection-and-selective-disclosure.md) and [contextual explanation](contextual-explanation-contract.md). Cryptographic or non-cryptographic presentation adapters may prove bounded integrity, possession, predicate, or issuer statements; they cannot prove claim truth, personhood, purpose legitimacy, recipient compliance, or semantic fitness.

### Dependency index

The **Dependency index** maps each canonical upstream object/version, aggregate revision, policy/grant/consent/Assurance-requirement version, identity/binding epoch, semantic mapping, method/code artifact, design-selection record, recipient/processor assurance evidence revision and assurance/invalidation watermark, assurance decision, disclosure rule, key/artifact availability state, and source watermark to every Derivation specification, eligibility snapshot, graph view, run record, result, projection, search document, export, and notice obligation that materially depends on it.

The index records dependency role and whether change can affect eligibility, conclusion, uncertainty, explanation, disclosure, freshness, retention, or recipient notice. It is derived acceleration data, not authority. False positives may cause safe extra invalidation; false negatives are correctness failures. When index coverage cannot be proven for a material scope, invalidate the containing generation or family and use full rebuild. The authoritative source record remains the fallback for reconstructing the index.

## Source cuts, watermarks, and read states

A source cut is a declared set of authoritative aggregate/partition revisions plus the policy and artifact versions needed to interpret them. There is no implied global instant across all aggregates. The pre-run specification states each authorized source high-watermark, invalidation watermark, policy effective boundary, bounded-lateness rule, and causal dependency required for its proposition. The post-run record separately states what was actually read, each processed source/invalidation watermark, unresolved sequence gap, and output disposition.

A result state is exactly one of `complete-current`, `complete-bounded-stale`, `partial`, `rebuilding`, `invalidated`, `expired`, or `unavailable`, with reason and permitted decision classes. `partial` enumerates absent shards/items/dependencies and cannot masquerade as complete. `complete-bounded-stale` states generated time, maximum permitted age, newer known source/invalidation watermarks, and permitted historical/advisory use. Consequential use requires an authorized consistent cut inside every freshness and revocation bound; otherwise it is unavailable.

No read-your-writes, monotonic-read, causal-read, global snapshot, or automatic refresh guarantee exists unless the particular interface names and tests it. Clients that need observation of a committed command provide its aggregate revision/causal token; the runtime either returns a result whose processed watermark includes that dependency or `pending`/`stale`/`unavailable` rather than an older result labeled current.

## Invalidation

**Invalidation** is a durable obligation created when an authoritative transition or artifact-state change may alter an eligibility snapshot, graph view, result, projection, or disclosure. Triggers include correction, supersession, dispute, revocation, expiry, source loss, erasure, merge/split/unlink, participation exit/re-entry, policy/grant/consent change, recipient or assurance change, incident restriction, mapping/schema/method withdrawal, Common-independence failure, artifact/key loss, and newly discovered dependency-index gaps.

An invalidation records identity, trigger and canonical dependency, source revision/watermark, affected scope, earliest affected cut, policy priority, causation, required delete/restrict/rebuild/notice actions, and terminal disposition. It advances a separate invalidation watermark. Reads compare both processed source and processed invalidation watermarks; source catch-up alone cannot certify freshness.

Material invalidation is visible before recomputation completes. A derived item moves to `stale`, `invalidated`, `rebuilding`, `deleted`, or `unavailable` as policy requires. The system must not serve an old positive result as current during an invalidation backlog. Consequential revocation, erasure, security, exit, and notice work receives protected capacity, but overload remains explicit rather than weakening authorization or flow controls.

Invalidation propagates through declared canonical dependencies, not graph adjacency alone. When a correction affects one facet, dependents are reconsidered according to that facet's role; when scope is unknown or the index is suspect, the conservative containing family is invalidated. Recompute creates a new pre-run specification and linked run record/result. It never edits a sealed specification, silently overwrites an old run, or mutates authoritative evidence.

## Full rebuild

**Full rebuild** reconstructs a complete named derived family from an authorized authoritative source cut and the exact versioned policies, methods, schemas, mappings, and retained artifacts. It is the **correctness oracle** for every supported derived view.

A rebuild:

1. authenticates the operator/workload, resolves current policy and recipient/processor assurance state, freezes or names the source cut, policy boundary, invalidation cut, required artifacts, target derived family, method/configuration and randomness, then seals an immutable Derivation specification before computation;
2. validates that specification and exact Authorized snapshot at execution, and creates an isolated generation that cannot be read as current;
3. reconstructs canonical dependency identities and the dependency index from authoritative state, applying lifecycle/erasure dispositions before eligibility;
4. builds eligibility snapshots, typed graph views, and each permitted output with deterministic traversal, ordering, partitioning, reductions, seeds, and declared numerical tolerance;
5. validates counts and protected invariants without leaking excluded content; checks specification/run-record linkage, referential integrity, tenant/application isolation, SubjectId plurality, four-output separation, Common restrictions, and absence of forbidden reverse writes;
6. checks independently specified semantic invariants and golden fixtures, then compares any prior incremental generation against this rebuilt oracle; divergence invalidates the incremental generation rather than voting between the two; and
7. seals the immutable Derivation run record/Result manifest, then atomically publishes a generation pointer only after current source, assurance and invalidation watermarks still satisfy the specification's cut/freshness rule. Otherwise the run record states `quarantined` or `not-publishable`; a later attempt requires a new specification rather than editing the old one.

Partial generation never replaces a complete published generation. Publication does not make the new view authoritative, and old generations remain accessible only for authorized bounded rollback, audit, or historical use. Erasure and restriction apply to isolated, failed, and prior generations too.

Determinism is defined at the semantic output contract, not assumed from identical bytes. Exact outputs are byte/content identical after canonical encoding. Floating, parallel, stochastic, or external-method results declare stable ordering, seeds/captures, platform constraints, tolerance, uncertainty, and which differences are decision-material. A consequential result outside tolerance is unavailable and blocks publication; tolerance cannot conceal a category, eligibility, ordering, refusal, or explanation change.

## Incremental maintenance

**Incremental maintenance** may consume causal records and invalidations to update only affected derived partitions. It must not mutate authoritative data, invent missing order across aggregates, bypass eligibility, omit negative lifecycle effects, or hide stale/partial state. Each incremental write is idempotent by event identity and target generation, checks predecessor revision or records a gap, and advances processed watermarks only after the derived mutation and durable checkpoint commit together.

Incremental output needs ongoing **equivalence** evidence against the full-rebuild oracle. Test and production-shadow cuts compare eligibility membership, canonical dependencies, graph semantics, all four typed outputs, uncertainty, explanations, disclosure eligibility, lifecycle state, and safe refusals. Exact values match exactly; tolerance-governed values meet their declared semantic tolerance. Sampling alone is insufficient for rare protected transitions: every lifecycle class and failure mode has deterministic fixtures, while periodic complete generations check the actual corpus within policy.

Any unexplained divergence, missed invalidation, impossible sequence gap, corrupt checkpoint, incompatible code/policy/schema version, or unknown artifact forces the affected generation to `invalidated` or `unavailable` and triggers full rebuild or governed repair. Incremental state is never used to repair source state. A system unable to afford the rebuild needed to verify a class cannot claim that class as correct.

## Replay, rebuild, restore, and re-evaluation

These operations are distinct:

| Operation | Inputs | Required claim |
| --- | --- | --- |
| **Derive** | One immutable pre-run Derivation specification plus its exact authorized snapshot | Executes only the fixed authorization, source/invalidation cut, eligible dependencies, method/configuration and randomness; emits a separately immutable linked run record/result or safe refusal. |
| **Replay** | One historical immutable run record, its linked specification, and the exact retained source/artifact versions | Reproduces that run within its declared tolerance, or reports the missing/nondeterministic dependency. It does not assert current eligibility or use the result record as authorization. |
| **Rebuild** | One newly authorized immutable Derivation specification plus its exact authorized snapshot | Produces a fresh complete derived generation and linked run record, serving as the incremental correctness oracle. It is not a replay of old meaning. |
| **Restore** | Authoritative backup plus later causal/tombstone/revocation/erasure evidence | Reconstitutes authoritative owners first, proves no resurrection, then rebuilds all derived stores. A restored derived backup is at most quarantine input. |
| **Re-evaluation** | A new proposition, purpose, recipient, policy, method, or source cut | Creates new eligibility and derivation identities; it cannot overwrite, relabel, or retroactively legitimize an earlier result. |

Replay may be impossible after legitimate erasure or source/artifact loss. That is an explicit `unavailable-artifact` result, not a reason to retain prohibited payloads forever. Rebuild may produce unavailable when current source or recipient-assurance material is insufficient. Restore must never use replayability as authority to resurrect erased content, revoked grants, obsolete bindings, stale recipient assurance, or withdrawn method versions.

## Failure, erasure, and external effects

Derived stores are disposable for correctness but still protected for privacy. Erasure deletes or restricts eligible graph nodes/edges, results, projections, indexes, caches, search, isolated generations, backups according to policy, and advances invalidation even when recomputation cannot complete. A surviving minimal dependency tombstone may prevent resurrection without retaining source substance.

Delivery, webhook, export, and human receipt are external effects. The runtime can make internal handoff atomic with a durable outbox and consumers idempotent, but cannot guarantee exactly-once observation by an external system or human. Duplicate, late, reordered, failed, and unknown delivery are explicit. Projection receipt and notice lifecycle distinguish attempted, sent, delivered, acknowledged, complied, failed-notice, and unreachable; rebuild never fabricates external convergence.

## Required production evidence

- Golden and property-based rebuild fixtures for every object/lifecycle class, immutable pre-run specification and post-run-record separation, all four trust outputs, Common boundaries, semantic dependency identity, protected exclusions, and safe refusal.
- Periodic full-corpus or policy-complete rebuild comparisons against incremental generations, with measured semantic equivalence, divergence quarantine, and no publication of suspect state.
- Fault injection for duplicate/late/out-of-order causal records, missing partitions, invalidation backlog, corrupt checkpoints/indexes, clock skew, artifact/key loss, policy changes during build, cancellation, crash before/after publication, and erasure during rebuild.
- Independent replay across supported software/environments within declared tolerance; proof that the run record cannot authorize execution or alter its linked specification; and explicit expected unavailability after legitimate payload/artifact deletion.
- Restore drills proving authoritative owners recover first, tombstones/revocations/erasure survive, derived backups stay quarantined, and rebuilt search/graph/projection/audit views cannot become source truth.

## Release-blocking failures

Release is blocked by a derived writer to authoritative state; an eligibility snapshot without purpose/recipient/reliance; no immutable pre-run specification; a specification created or changed after output observation; a specification that omits material authorization, source/invalidation or assurance cut, eligible dependencies, policy, method, design, randomness, uncertainty, or watermark lineage; a run record without exact specification identity/digest, output/disposition, generated time, or observed equivalence; a run record treated as run authorization; collapsed trust outputs; Common influence on a material/high derivation; partial or stale data labeled current; source-only watermark checks that ignore assurance or invalidation; dependency-index false negatives without family invalidation; no deterministic rebuild oracle; unexplained incremental/rebuild divergence; restoration from a derived view; replay that resurrects erased content; or a claim of external exactly-once delivery.

## Technology-selection boundary

This contract selects derivation semantics, pre-run specifications, post-run records/result manifests, dependency direction, freshness, invalidation, rebuild, replay, equivalence, and failure behavior. It does not select a graph database, relational engine, stream processor, batch system, cache, search engine, numerical library, cryptographic proof system, method, programming language, deployment topology, or blockchain. All such mechanisms are replaceable adapters or implementation choices and never truth.
