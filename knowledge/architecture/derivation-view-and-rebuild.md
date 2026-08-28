---
type: Contract
title: Derivation views and deterministic rebuild
description: Immutable pre-selection authorizations, realized eligibility records, pre-execution specifications, linked run records, dependency indexes, invalidation, and deterministic rebuild keep every graph and trust output derived, inspectable, and safely replaceable.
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

The derivation runtime exposes one small, explicitly phased interface: seal an authorized eligibility-selection specification; execute only that specification to record one realized eligibility snapshot; seal a derivation specification that references that exact snapshot; execute only that derivation specification to record one run/result; invalidate by canonical dependency; replay exact historical selection and execution where retained artifacts permit; and rebuild a derived family through the same four phases. Storage layout, graph engine, queue, cache, numerical library, and internal adapters stay behind that seam. The interface composes with [architecture principles](architecture-principles.md), [authoritative state and lifecycle](authoritative-state-and-lifecycle.md), [recipient assurance evidence and lifecycle](recipient-assurance-evidence-and-lifecycle.md), [information-flow and disclosure enforcement](information-flow-and-disclosure-enforcement.md), and the failure semantics in [consistency and failure model](consistency-and-failure-model.md).

## Derivation object model

The runtime keeps eight distinct derived/control objects. Their identities are content-addressed or equivalently immutable within an owning namespace; replacement creates a new version rather than changing prior meaning. The Graph eligibility and derivation module is the singular logical record owner for the four phase artifacts below. Authority supplies the exact decisions they reference, Evidence and lifecycle remains the source owner, and Information-flow enforcement binds each protected read and effect. Owning a selection or run record is authority only about what RataHQ authorized, observed, and computed; it never makes membership, exclusion, graph shape, or output authoritative truth about a person.

### Eligibility selection specification / Selection authorization

An immutable pre-selection **`EligibilitySelectionSpecification`** (also called the **`SelectionAuthorization`**) is sealed before the selector may read any substantive protected source object or candidate membership. Its logical record-owner interface is `sealSelection(AuthorizedSelectionRequest, RequestContext) -> Outcome<EligibilitySelectionSpecification>`; the Authority and Information-flow modules make the permit/flow decisions supplied in that request, while Graph eligibility and derivation validates and seals their exact bounded composition. It records:

- specification identity/content digest; complete proposition, purpose, recipient/relying party, consequence, requested output class and publication class; canonical application/tenant and subject/resource scope; for every person-level or application-membership-mediated request the exact internal `SubjectId`, `PersonContinuityRoot`/`PersonControlRisk`/required `ControllerGrant`/applicable `IdentityResolutionCase` revisions and person invalidation epoch, required `PersonDataDisposition` versions, active `ParticipationEpochId`/revision/invalidation position, and applicable originating `MembershipId`/membership/binding epochs; expiry; and the separately owned authority and flow-decision identities that permit selection;
- authoritative source cut and separate invalidation cut; exact policy, grant, consent, Assurance-requirement, proposition-specific assurance-decision, recipient/processor aggregate revisions and assurance/invalidation watermarks; owner, identity/binding, lifecycle, retention, incident, secrecy/integrity-label schema and declassification versions;
- a deterministic candidate-universe and dependency-discovery procedure, typed semantic and edge admissibility rules, vocabulary/mapping/anchor versions, inclusion and exclusion predicates, safe gap taxonomy, ordering, cardinality/resource budgets, and the exact protected fields the selector may inspect;
- for Common or an overlapping material/high class, the common-input-universe rule or a previously sealed design-selection-lineage identity/digest, candidate families, objectives, evaluation data, comparisons, tuning boundaries, stopping/tie-break rules, actor-exposure disposition, approval and precommitment time; and
- the required audit schema, selector/workload identity and implementation artifact, expected safe failure behavior, and the dependency roles whose later change invalidates the selection.

Phase 1 may use the fixed control-metadata bootstrap and ordinary authorization/flow machinery needed to construct and seal this object, but it may not enumerate or read substantive evidence, inspect candidate membership, construct a graph, or observe a trust output. A selector cannot amend, replace, or choose between selection specifications after candidate observation. Missing Common-development lineage or an indeterminate protected-input rule makes the selection class unavailable before the first source read.

### Eligibility snapshot record

Only `select(EligibilitySelectionSpecification, AuthorizedSourceAccess) -> SelectionOutcome<EligibilitySnapshotRecord>` may execute Phase 2. It revalidates the selection authorization and flow decision before the first substantive protected read and at every material read/effect boundary; audit acceptance covers the attempt, exact protected reads, exclusions, gaps and terminal disposition. It then emits one immutable **`EligibilitySnapshotRecord`** containing:

- its identity/content digest and exact selection-specification identity/digest;
- every realized eligible and materially inspected-but-excluded canonical dependency ID/version, semantic/dependency role, controlling source, authority, visibility, lifecycle, represented time, and protected reason category;
- discovered gaps and unresolved dependencies; exact source, policy, grant, identity/binding, assurance, label, mapping, lineage, artifact and invalidation revisions/watermarks actually observed; selection implementation version; started/completed/recorded times; and audit causation;
- a canonical membership/dependency digest, completeness and freshness, and one disposition: `selected`, `partial-not-usable`, `stale`, `invalidated`, `categorically-prohibited`, `unavailable-source`, `unavailable-artifact`, `cancelled`, or `failed`.

The full eligible/excluded ledger is protected internal lineage; outward safe reasons cannot reveal excluded existence. Broad possession or read authorization does not imply selection. Any source, rule, lineage, authorization, flow, assurance, lifecycle or watermark mismatch returns a non-usable record and no derivation may reference it. The record is authoritative about the bounded selection attempt, not about source truth or a person's worth, and it cannot authorize itself or a later run.

### Derivation specification / Run authorization

An immutable pre-execution **`DerivationSpecification`** (also called the **`RunAuthorization`**) is sealed in Phase 3 only after one usable immutable `EligibilitySnapshotRecord` exists and before any graph construction or trust-output computation. Its logical record-owner interface is `sealDerivation(AuthorizedDerivationRequest, EligibilitySnapshotRecord, RequestContext) -> Outcome<DerivationSpecification>`; it binds but does not manufacture the external method/interpretation authority and policy/flow decisions. It records:

- specification identity and content digest; requested output class; complete versioned [bounded reliance proposition](../trust/reliance-proposition.md), purpose, accountable recipient/relying party, consequence class, Assurance requirement and proposition-specific assurance-decision identities, decision informed, authorization expiry, and permitted publication class;
- exact selection-specification and Eligibility-snapshot-record identities/digests; authoritative source and invalidation cuts with per-stream or per-partition watermarks; realized eligible object/dependency IDs and versions; lifecycle dispositions; declared gaps and protected exclusion summary;
- canonical human and application-membership/alias scope plus authorized linkage facts without exposing or inferring unrelated memberships or aliases; exact active `ParticipationEpochId`/revision/invalidation position for person-level work; applicable originating `MembershipId`/membership/binding epochs and canonical `ApplicationId`/non-null `TenantId` where the run is application-mediated;
- policy set, grants/consent/delegation, exact recipient and downstream-processor assurance aggregate revisions plus assurance/invalidation watermarks, information-flow labels and allowed declassifications, retention class, and authorization/enforcement decision identities;
- graph schema, typed edge rules, vocabulary/mapping packs, anchor/root set, eligibility and invalidation rules, output schema, and explanation contract versions;
- method/code artifact, parameters, numerical environment and declared tolerance, deterministic ordering and reduction rules, randomness seed where relevant, external dependency captures, and producer/adapter versions;
- uncertainty method, residual-influence tolerance set and evidence, evaluator/reviewer lineage, approval and expiry, plus design-selection lineage and Common-independence disposition where required.

The specification contains no output identity, output digest, generated time, observed equivalence result, superseding-run identity, or post-run publication result. It may inspect only the immutable snapshot record and the control/artifact metadata needed to validate and seal the run; it may not redo eligibility, add an unselected dependency, construct the graph, or observe a result. It fixes exact realized membership plus method, configuration, ordering, numerical environment, randomness, output schema and publication boundary before Phase 4. If any material selection or execution dependency changes or cannot be read at its declared revision, execution returns `stale` or `unavailable`; it does not edit or re-seal either specification after seeing a graph or result.

### Derivation run record / Result manifest

Only `derive(DerivationSpecification, EligibilitySnapshotRecord) -> DerivationOutcome<DerivationRunRecord>` may execute Phase 4. An immutable post-execution **`DerivationRunRecord`** (also called the **`ResultManifest`**) is created only after an attempt reaches a recordable disposition. It records:

- run identity and exact derivation-specification, selection-specification and snapshot-record identities/content digests; workload/actor, attempt identity, started/completed/recorded times, and implementation/adapter identity actually observed;
- validated source, invalidation, policy, grant, recipient/processor assurance and artifact revisions/watermarks actually read; exact `EligibilitySnapshotRecord` and input/dependency digest; gaps, cancellation and partial-effect disposition;
- output identity/digest and schema, processed source and invalidation watermarks, completeness/freshness/lifecycle, uncertainty, numerical/tolerance result, and safe failure where no output exists;
- replay and incremental/full-rebuild equivalence evidence, invariant and golden-fixture results, predecessor or superseded-run linkage, invalidation dependencies, and audit causation; and
- publication disposition: `not-publishable`, `quarantined`, `candidate`, `published`, `superseded`, `invalidated`, `expired`, or `deleted`, with the separately authorized publication decision/effect reference.

The run record faithfully states what happened; it cannot widen, repair, or substitute either earlier authorization. All four phase artifacts are immutable semantic records, while their protected payload references still obey retention, erasure, source-loss, and access policy. If required source or an implementation, mapping, lineage, key, selection or method artifact disappears legitimately, a historical artifact may remain minimally identified while selection replay or run replay returns `unavailable-source` or `unavailable-artifact`. An audit digest, projection, graph, cached membership or run result cannot reconstruct the missing payload.

### Eligibility snapshot semantics

The `EligibilitySnapshotRecord` represents the proposition-specific, policy-evaluated source set at one declared source cut. Eligibility is computed only in Phase 2 after purpose, recipient, reliance, consequence, recipient assurance, authority, lifecycle, information-flow, visibility, semantic-path, retention, and Common restrictions were frozen in Phase 1. Broad possession or read authorization does not imply graph or output eligibility.

Each included object names its exact version, semantic class, dependency role, controlling source, authority, visibility, lifecycle state, materiality role, represented time, and reason for inclusion. Each material exclusion records a safe reason category without leaking protected existence. Missing policy, lineage, recipient assurance, material dependency, or influence evaluation returns unavailable; the runtime does not weaken the proposition, infer a substitute recipient, use hidden linkage, or silently reduce the evidence set.

### Typed graph view

A **Typed graph view** is a replaceable representation of selected eligible objects and directional dependencies. Nodes and edges retain semantic class, relation type, provenance, controlling source, authority, proposition compatibility, visibility, lifecycle, represented time, and version. Copies or signatures of one upstream object retain one canonical dependency identity and do not multiply independence.

Graph topology never decides admission, identity, truth, authority, policy, disclosure, or lifecycle. Inferred edges are scoped run products, cannot be written back as claims or bindings, and cannot become eligibility inputs unless a separately authorized source object is admitted through the evidence owner. Hidden identity linkage neither changes value nor selects unavailability without the deliberately authorized assurance process in the canonical identity/influence policy.

### Trust result view

The runtime preserves the four outputs in [trust outputs](../trust/trust-outputs.md) as distinct result types:

1. **Common standing** is available only for an approved common-view proposition class whose complete surface is `limited-reversible`, with one common authorized input-universe rule sealed in the Eligibility-selection specification. The snapshot records the one realized universe and the Derivation specification binds that exact snapshot; each access separately binds one named authenticated Advisory viewer and an expiring subject-presented grant. Requester identity is accountability-only and cannot change selection, value, comparison population, availability, or reason trace. Directory enumeration, reverse search, bulk publication, systematic shortlisting, essential-opportunity allocation, or any material/high surface makes this mode unavailable.
2. **Recipient-relative trust** uses one named recipient's roots and direct experience. For `material-controlled` or `high-consequence` use, it is independent of relevant Common information both at runtime and throughout candidate generation, selection, tuning, validation, and approval. Missing or uncertain design-selection lineage makes the whole overlapping class unavailable.
3. **Evidence sufficiency** returns sufficient, limited to a narrower question, or not answerable from authorized evidence. It never hints that undisclosed adverse material exists, and standing cannot manufacture sufficiency.
4. **Bounded substantive assessment** records the accountable interpreter, exact question, method, authorized evidence, conclusion, uncertainty, lifecycle, and contest route. It owns favorability or refusal; neither standing nor sufficiency silently supplies that conclusion.

The four result types may be presented together but are never combined into an unlabeled number, rank, band, or color. A graph engine or projection format is replaceable and has no authority to collapse these contracts.

### Projection view

A projection is a minimized, recipient- and purpose-bound disclosure assembled from an eligible result plus current authorization, flow-control, freshness, explanation, and recipient-assurance decisions. It records source, Eligibility-selection specification, Eligibility-snapshot record, Derivation specification, run record/result, Assurance requirement, assurance-decision, and recipient/processor assurance revision/watermark versions plus one of the explicit lifecycle modes and states in [projection lifecycle delivery](../trust/projection-lifecycle-delivery.md). A cached package, screenshot, export, credential, signature, selective-disclosure proof, assurance decision, or delivery receipt does not become source truth or recipient control evidence.

Projection construction follows [projection and selective disclosure](projection-and-selective-disclosure.md) and [contextual explanation](contextual-explanation-contract.md). Cryptographic or non-cryptographic presentation adapters may prove bounded integrity, possession, predicate, or issuer statements; they cannot prove claim truth, personhood, purpose legitimacy, recipient compliance, or semantic fitness.

### Dependency index

The **Dependency index** maps each canonical upstream object/version, aggregate revision, policy/grant/consent/Assurance-requirement version, person continuity/control/grant/case/data disposition revision and invalidation epoch, participation/membership/binding epoch, semantic mapping, selection procedure/implementation, method/code artifact, design-selection record, recipient/processor assurance evidence revision and assurance/invalidation watermark, assurance decision, disclosure rule, key/artifact availability state, and source watermark to every Eligibility-selection specification, Eligibility-snapshot record, Derivation specification, graph view, run record, result, projection, search document, export, and notice obligation that materially depends on it. Excluded dependencies inspected by selection remain indexed through protected references because their lifecycle change may alter a later realized membership; they are not exposed through the outward index interface.

The index records dependency role and whether change can affect eligibility, conclusion, uncertainty, explanation, disclosure, freshness, retention, or recipient notice. It is derived acceleration data, not authority. False positives may cause safe extra invalidation; false negatives are correctness failures. When index coverage cannot be proven for a material scope, invalidate the containing generation or family and use full rebuild. The authoritative source record remains the fallback for reconstructing the index.

## Source cuts, watermarks, and read states

A source cut is a declared set of authoritative aggregate/partition revisions plus the policy and artifact versions needed to interpret them. There is no implied global instant across all aggregates. The pre-selection specification states each authorized source high-watermark, invalidation watermark, policy effective boundary, bounded-lateness rule, discovery procedure and causal dependency required to select for its proposition. The Eligibility-snapshot record states what selection actually inspected, included, excluded or could not resolve. The pre-execution Derivation specification freezes the exact usable snapshot and method; the post-execution run record separately states what execution actually read, each processed source/invalidation watermark, unresolved sequence gap, and output disposition.

A result state is exactly one of `complete-current`, `complete-bounded-stale`, `partial`, `rebuilding`, `invalidated`, `expired`, or `unavailable`, with reason and permitted decision classes. `partial` enumerates absent shards/items/dependencies and cannot masquerade as complete. `complete-bounded-stale` states generated time, maximum permitted age, newer known source/invalidation watermarks, and permitted historical/advisory use. Consequential use requires an authorized consistent cut inside every freshness and revocation bound; otherwise it is unavailable.

No read-your-writes, monotonic-read, causal-read, global snapshot, or automatic refresh guarantee exists unless the particular interface names and tests it. Clients that need observation of a committed command provide its aggregate revision/causal token; the runtime either returns a result whose processed watermark includes that dependency or `pending`/`stale`/`unavailable` rather than an older result labeled current.

## Invalidation

**Invalidation** is a durable obligation created when an authoritative transition or artifact-state change may alter an eligibility snapshot, graph view, result, projection, or disclosure. Triggers include correction, supersession, dispute, revocation, expiry, source loss, erasure, merge/split/unlink, participation exit/re-entry, policy/grant/consent change, recipient or assurance change, incident restriction, mapping/schema/method withdrawal, Common-independence failure, artifact/key loss, and newly discovered dependency-index gaps.

Changing any consumed continuity/control/grant/case/data-disposition coordinate or changing, exiting, superseding, or restoring a `ParticipationEpochId` invalidates every dependent person-level phase artifact. Suspended control blocks ordinary publication even with an active epoch; erasing a required object invalidates dependent work without erasing unrelated surviving claims. A successor control grant, epoch, membership, or binding never satisfies a predecessor phase merely because `SubjectId`, `ApplicationId`, proposition, or method matches. Rebuild begins with a fresh selection specification and exact current canonical-person/epoch/membership cut; it does not relabel retained artifacts.

An invalidation records identity, trigger and canonical dependency, source revision/watermark, affected scope, earliest affected cut, policy priority, causation, required delete/restrict/rebuild/notice actions, and terminal disposition. It advances a separate invalidation watermark. Reads compare both processed source and processed invalidation watermarks; source catch-up alone cannot certify freshness. Dependency identity spans the four-phase chain: selection-rule/source changes invalidate the selection specification for future execution and its realized snapshot; snapshot invalidation makes every referencing Derivation specification unusable; and specification invalidation makes every run, result and publication stale or invalidated. No later artifact can repair an earlier invalid phase.

Material invalidation is visible before recomputation completes. A derived item moves to `stale`, `invalidated`, `rebuilding`, `deleted`, or `unavailable` as policy requires. The system must not serve an old positive result as current during an invalidation backlog. Consequential revocation, erasure, security, exit, and notice work receives protected capacity, but overload remains explicit rather than weakening authorization or flow controls.

Invalidation propagates through declared canonical dependencies, not graph adjacency alone. When a correction affects one facet, dependents are reconsidered according to that facet's role; when scope is unknown or the index is suspect, the conservative containing family is invalidated. Recompute creates a new Eligibility-selection specification, Eligibility-snapshot record, Derivation specification, and linked run record/result. It never edits a sealed artifact, silently overwrites an old run, or mutates authoritative evidence.

## Full rebuild

**Full rebuild** reconstructs a complete named derived family from an authorized authoritative source cut and the exact versioned policies, methods, schemas, mappings, and retained artifacts. It is the **correctness oracle** for every supported derived view.

A rebuild:

1. authenticates the operator/workload, resolves current policy and recipient/processor assurance state, freezes or names the source and invalidation cuts, precommits the deterministic candidate-universe/selection rules and Common/development lineage, and seals a new immutable `EligibilitySelectionSpecification` before any substantive protected source read;
2. reauthorizes and flow-checks that exact selection, reconstructs canonical dependency identities from authoritative owners, applies lifecycle/erasure dispositions, records every realized eligible/excluded dependency and gap, and seals one immutable `EligibilitySnapshotRecord`; any stale dependency, incomplete material coverage, cancellation or source/artifact loss ends in a non-usable record;
3. validates the usable snapshot, freezes the target family, method/configuration, ordering, numerical environment, randomness, output schema and publication boundary, then seals a new immutable `DerivationSpecification` that references the exact selection and snapshot identities/digests before graph/output execution;
4. revalidates the four-phase dependency chain, creates an isolated generation that cannot be read as current, and builds typed graph views and each permitted output with deterministic traversal, ordering, partitioning, reductions, seeds, and declared numerical tolerance;
5. validates counts and protected invariants without leaking excluded content; checks selection/snapshot/specification/run linkage, referential integrity, tenant/application isolation, one-human identity and one-current-participation-epoch cardinality, four-output separation, Common restrictions, and absence of forbidden reverse writes;
6. checks independently specified semantic invariants and golden fixtures, then compares any prior incremental generation against this rebuilt oracle; divergence invalidates the incremental generation rather than voting between the two; and
7. seals the immutable `DerivationRunRecord`/`ResultManifest`, then atomically publishes a generation pointer only after current source, selection, assurance and invalidation revisions/watermarks still satisfy both specifications' cut/freshness rules. Otherwise the run record states `quarantined` or `not-publishable`; a later attempt requires a new four-phase chain rather than editing an old artifact.

Partial generation never replaces a complete published generation. Publication does not make the new view authoritative, and old generations remain accessible only for authorized bounded rollback, audit, or historical use. Erasure and restriction apply to isolated, failed, and prior generations too.

Determinism is defined at the semantic output contract, not assumed from identical bytes. Exact outputs are byte/content identical after canonical encoding. Floating, parallel, stochastic, or external-method results declare stable ordering, seeds/captures, platform constraints, tolerance, uncertainty, and which differences are decision-material. A consequential result outside tolerance is unavailable and blocks publication; tolerance cannot conceal a category, eligibility, ordering, refusal, or explanation change.

## Incremental maintenance

**Incremental maintenance** may consume causal records and invalidations to update only affected derived partitions. It must not mutate authoritative data, invent missing order across aggregates, bypass eligibility, omit negative lifecycle effects, or hide stale/partial state. Each incremental write is idempotent by event identity and target generation, checks predecessor revision or records a gap, and advances processed watermarks only after the derived mutation and durable checkpoint commit together.

Incremental output needs ongoing **equivalence** evidence against the full-rebuild oracle. Test and production-shadow cuts compare eligibility membership, canonical dependencies, graph semantics, all four typed outputs, uncertainty, explanations, disclosure eligibility, lifecycle state, and safe refusals. Exact values match exactly; tolerance-governed values meet their declared semantic tolerance. Sampling alone is insufficient for rare protected transitions: every lifecycle class and failure mode has deterministic fixtures, while periodic complete generations check the actual corpus within policy.

Any unexplained divergence, missed invalidation, impossible sequence gap, corrupt checkpoint, incompatible selection/code/policy/schema version, or unknown artifact forces the affected generation to `invalidated` or `unavailable` and triggers full four-phase rebuild or governed repair. Incremental state is never used to repair source state or backfill a missing phase artifact. A system unable to afford the rebuild needed to verify a class cannot claim that class as correct.

## Replay, rebuild, restore, and re-evaluation

These operations are distinct:

| Operation | Inputs | Required claim |
| --- | --- | --- |
| **Select** | One immutable `EligibilitySelectionSpecification` plus exact authorized owner access at its source/invalidation cuts | Performs only the precommitted protected selection; emits one immutable usable or non-usable `EligibilitySnapshotRecord`. It does not construct a graph or authorize derivation. |
| **Derive** | One immutable `DerivationSpecification` plus its exact immutable usable `EligibilitySnapshotRecord` | Executes only the frozen membership, method/configuration and randomness; emits a separately immutable linked run record/result or safe refusal. |
| **Replay selection** | One historical selection specification and snapshot record plus exact retained source/selection artifacts | Re-executes the historical selection and compares realized membership/digest, or reports the missing/nondeterministic dependency. It does not establish current eligibility. |
| **Replay derivation** | One historical run record, its linked derivation specification and snapshot record, and exact retained source/method artifacts | Reproduces that run within its declared tolerance, or reports the missing/nondeterministic dependency. It does not assert current eligibility or use a later artifact as authorization. |
| **Rebuild** | A newly authorized four-phase chain from selection specification through run record | Produces a fresh complete derived generation and serves as the incremental correctness oracle. It is not a replay of old meaning. |
| **Restore** | Authoritative backup plus later causal/tombstone/revocation/erasure evidence | Reconstitutes authoritative owners first, proves no resurrection, then rebuilds all derived stores. A restored derived backup is at most quarantine input. |
| **Re-evaluation** | A new proposition, purpose, recipient, policy, method, or source cut | Creates new eligibility and derivation identities; it cannot overwrite, relabel, or retroactively legitimize an earlier result. |

Replay may be impossible after legitimate erasure or source/artifact loss. That is an explicit `unavailable-source` or `unavailable-artifact` result, not a reason to retain prohibited payloads forever. Rebuild may produce unavailable when current source, selection lineage or recipient-assurance material is insufficient. Restore reconstitutes authoritative owners first, reconciles lifecycle and invalidation, treats every restored selection/snapshot/specification/run/result as quarantined historical material, and publishes only a newly authorized four-phase rebuild. It must never use replayability, an old eligible/excluded ledger, or a derived backup as authority to resurrect erased content, revoked grants, obsolete bindings, stale recipient assurance, or withdrawn selection/method versions.

## Failure, erasure, and external effects

Derived stores are disposable for correctness but still protected for privacy. Erasure deletes or restricts eligible graph nodes/edges, results, projections, indexes, caches, search, isolated generations, backups according to policy, and advances invalidation even when recomputation cannot complete. A surviving minimal dependency tombstone may prevent resurrection without retaining source substance.

Delivery, webhook, export, and human receipt are external effects. The runtime can make internal handoff atomic with a durable outbox and consumers idempotent, but cannot guarantee exactly-once observation by an external system or human. Duplicate, late, reordered, failed, and unknown delivery are explicit. Projection receipt and notice lifecycle distinguish attempted, sent, delivered, acknowledged, complied, failed-notice, and unreachable; rebuild never fabricates external convergence.

## Required production evidence

- Golden and property-based rebuild fixtures for every object/lifecycle class, the immutable selection-specification/snapshot-record/derivation-specification/run-record phase chain, all four trust outputs, Common boundaries, semantic dependency identity, protected exclusions, and safe refusal.
- Periodic full-corpus or policy-complete rebuild comparisons against incremental generations, with measured semantic equivalence, divergence quarantine, and no publication of suspect state.
- Fault injection for duplicate/late/out-of-order causal records, missing partitions, invalidation backlog, corrupt checkpoints/indexes, clock skew, artifact/key loss, policy changes during build, cancellation, crash before/after publication, and erasure during rebuild.
- Independent selection and derivation replay across supported software/environments within declared tolerance; proof that no later phase can authorize, alter or repair an earlier one; and explicit expected unavailability after legitimate source/payload/artifact deletion.
- Restore drills proving authoritative owners recover first, tombstones/revocations/erasure survive, derived backups stay quarantined, and rebuilt search/graph/projection/audit views cannot become source truth.

## Release-blocking failures

Release is blocked by a derived writer to authoritative state; substantive selection without an immutable `EligibilitySelectionSpecification`; selection rules or Common lineage chosen after candidate observation; a snapshot without exact selection identity, realized eligible/excluded dependency identity, gaps, observed revisions/watermarks, digest and disposition; graph/output execution without a separately sealed `DerivationSpecification` referencing that exact usable snapshot; any phase artifact created or changed after observing a later phase; missing authorization/flow/audit at the protected-read boundary; a run record without exact chain identities/digests, output/disposition, generated time or observed equivalence; a snapshot or run record treated as authorization; collapsed trust outputs; Common influence on a material/high derivation; partial or stale data labeled current; source-only watermark checks that ignore assurance or invalidation; dependency-index false negatives without family invalidation; no deterministic rebuild oracle; unexplained incremental/rebuild divergence; restoration from a derived view; replay that resurrects erased content; or a claim of external exactly-once delivery.

## Technology-selection boundary

This contract selects the acyclic selection/derivation phase semantics, immutable authorizations and observed records, dependency direction, freshness, invalidation, rebuild, replay, equivalence, and failure behavior. It does not select a graph database, relational engine, stream processor, batch system, cache, search engine, numerical library, cryptographic proof system, method, programming language, deployment topology, or blockchain. All such mechanisms are replaceable adapters or implementation choices and never truth.

## Standing-method release specialization

The Stage 11 [standing computation contract](../trust/standing-propagation-computation-contract.md) binds one immutable signed `MethodRelease`, one complete compatible `ParameterSetVersion` and one activation epoch into Phase 3, then repeats the actually loaded identities in Phase 4. External Phase-1 `ModeScope` must match snapshot, release, parameter header and Phase 3 before graph construction; raw semantic-coordinate, representational-equivalence-certificate, canonical principal/control or grouping-epoch change invalidates every dependent phase and trace. A presentation-alias-only change invalidates only its outward projection and cannot alter the sealed computation. The [live-tuning contract](../operations/method-release-and-live-tuning.md) permits activation only at a new run boundary, forbids mid-run substitution, makes stale or mixed instances fail closed, and treats rollback as a new auditable successor. The [first](../prior-art/standing-propagation-cold-review-reconciliation.md) and [renewed](../prior-art/standing-propagation-renewed-cold-review-reconciliation.md) reconciliations record these repairs. This specializes the derived-view protocol without authorizing implementation or production propagation; the only authorized production-target disposition is direct evidence/no propagation and no implemented production surface is claimed.
