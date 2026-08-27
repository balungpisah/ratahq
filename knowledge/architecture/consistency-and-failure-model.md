---
type: Contract
title: Consistency and failure model
description: Per-aggregate ordering, cross-aggregate eventual consistency, explicit unknown outcomes, watermarks, backpressure, recovery, and restore validation make partial failure safe and observable.
tags:
  - architecture
  - consistency
  - failure
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Consistency and failure model

RataHQ provides strong, narrow guarantees at authoritative owner seams and explicit weaker guarantees across aggregates, derivations, projections, and external systems. It does not claim a single global order, universal instantaneous freshness, or end-to-end exactly-once effects. Safe refusal and visible incompleteness are valid outcomes.

The model preserves two independent defenses. [Authorization and policy enforcement](authorization-and-policy-enforcement.md) establishes whether an actor may attempt an operation; [information-flow and disclosure enforcement](information-flow-and-disclosure-enforcement.md) establishes whether protected information may enter, influence, or leave that computation. Success in one does not compensate for failure in the other. A narrow [control metadata bootstrap and recovery](control-metadata-bootstrap-and-recovery.md) decision assembles the facts needed by both without reading substantive product data. Purpose, named product recipient, and complete reliance proposition are then bound before evidence selection or ordinary product computation and rechecked before protected effects.

This card supplies the failure semantics for [authoritative state and lifecycle](authoritative-state-and-lifecycle.md) and [derivation views and deterministic rebuild](derivation-view-and-rebuild.md). Those cards define meaning and ownership; this one defines what callers may observe when commits, causal propagation, rebuild, delivery, or recovery are incomplete.

## Aggregate ordering

Each authoritative aggregate has one owning module, a monotonic revision or equivalent serialization token, and one accepted transition order. The owner commits the state mutation, local revision, causal record, and idempotency result atomically. A successful result identifies the committed revision. Commands whose meaning depends on current state provide an expected revision; mismatch returns `conflict` for reload/review rather than last-write-wins.

Local order establishes only that aggregate's accepted lifecycle. Occurred, observed, effective, accepted, and recorded times remain distinct. A late claim may describe an earlier event, but its timestamp cannot insert it before a revocation or rewrite the owner's committed history. Restores and migrations preserve aggregate identity, revisions, tombstones, and uniqueness epochs.

Declared uniqueness invariants—one active versioned external principal resolving to at most one `SubjectId`/binding reservation, one resolved human retaining at most one canonical `SubjectId`, and every `ApplicationId` belonging to exactly one canonical non-null `TenantId`—are committed with the owning aggregate or a documented transactional uniqueness scope. The Identity owner separately orders `PersonContinuityRoot`, `PersonControlRisk`/`ControllerGrant`, `IdentityResolutionCase`, and field/object `PersonDataDisposition`; it does not invent one combined person enum. Because technology cannot perfectly prove human uniqueness at admission, possible duplicates or conflations enter an explicit case lifecycle with scoped interim decisions and may not silently merge trust, bindings or authority.

## Cross-aggregate consistency

There is no atomic transaction or total order across unrelated authoritative aggregates unless a particular interface explicitly declares and tests one. Registration, identity, policy/grants, evidence, lifecycle, graph, projection, audit, search, and delivery can observe one another eventually through causal records. Workflows retain causation and required predecessor revisions, and expose intermediate state.

Cross-aggregate correctness is achieved through:

- a durable process/workflow identity with explicit steps, preconditions, compensation authority, deadline, and terminal/safe state;
- the fixed control-metadata decision before each preliminary registry/authentication/identity/policy/label/incident read, followed by ordinary reauthorization and flow checks before every substantive protected read and external effect, not only at initial acceptance;
- causal dependencies and per-aggregate/partition watermarks rather than invented wall-clock order;
- durable invalidation when a later authoritative transition can change already-derived meaning; and
- reconciliation against authoritative owners, with a deterministic four-phase selection/derivation rebuild as the oracle for derived views.

The only pre-`RequestContext` workflow is epoch-one genesis. The Authority module serializes one deployment-scoped `GenesisAttempt` against expected-empty owner namespaces. Registry, authentication, Authority, base-label owners, and bootstrap audit stage exact attempt-bound records in quarantine; no staged record is ordinarily visible. One root-owned compare-and-set visibility pointer commits the complete cut after every owner receipt verifies. A crash resumes the same attempt idempotently or leaves it fenced; a competing attempt conflicts. `GenesisHandoff` irreversibly revokes the capability and records a tombstone, so restore or rollback cannot make the deployment look empty and repeat initialization.

An accepted evidence command may therefore be visible in its aggregate before graph or projection refresh. A policy revocation may be authoritative before every cache and worker has consumed its event. During that window, affected derived/current use is stale, invalidated, pending, or unavailable according to the declared bound; old positive state is not silently served as current.

No interface implies read-your-writes, monotonic reads, causal reads, consistent snapshot, or global serializability. An interface that offers one of these names its scope, token, timeout, fallback, and verification tests. Otherwise a caller supplies an observation token and receives either a view that covers it or an explicit non-current state.

## Idempotency and semantic duplication

**Idempotency** is scoped to retrying one intended command, not deduplicating the world. A retryable mutation resolves one canonical [`Operation`](operation-receipt-and-effect-lifecycle.md) from `(ClientId, ApplicationId, owning TenantId, major API line, operation kind, idempotency key)` plus a versioned complete semantic fingerprint. Every scope coordinate comes from authenticated registry resolution. The Application command, query, and event module is the sole owner of this aggregate. The target owner does not persist a rival operation status or idempotency result; at the effect boundary one declared transaction atomically commits the Operation effect link, target mutation/revision, causal record and required obligations.

- Same scope/key and same normalized semantic command: return the same Operation, including its phase, effect knowledge, final result when terminal, committed target revision and downstream effect knowledge.
- Same scope/key with different semantic content: return `conflict`; never overwrite the old reservation or guess caller intent.
- A different key: a different operation. It may still be a semantic duplicate and must pass domain rules rather than transport deduplication.

Normalization is versioned and excludes transport noise while retaining every meaning-bearing field, including subject, purpose, recipient, proposition, authority, source identity, effective scope, preconditions and payload version. Retention covers the maximum retry/delayed-delivery window plus governed margin, while erasure may replace protected result detail with the Operation contract's minimum non-reconstructive tombstone. After the advertised key horizon, a caller cannot assume retry suppression and must first resolve the Operation; a new command requires new authority and cannot be represented as a retry of the erased operation.

Two witnesses can legitimately assert similar propositions. Two copies, exports, credentials, or signatures rooted in one canonical Observation remain one evidentiary dependency. Semantic duplicate detection can flag review, link copies to a canonical upstream identity, or reject a uniqueness violation, but cannot erase provenance, collapse independent witnesses, infer hidden identity, or silently merge claims.

## Unknown commit

An **unknown commit** occurs when the caller loses a response or times out after the Operation entered `effect-commit-pending`. Timeout, disconnect, process cancellation, gateway failure or retry exhaustion does not establish rejection or rollback.

The Operation identity/fingerprint is durable before commit attempt. The caller resolves uncertainty by querying it or retrying the exact same idempotency key and normalized command. The one normative model is `phase + effect_knowledge + final_outcome`; `not-seen` is only a lookup result, not an Operation state. `commit-in-flight` and `indeterminate` prohibit a duplicate attempt. `not-seen` is safe to resubmit only within the stated status-consistency and key-retention contract.

The system does not issue a compensating semantic reversal merely because the client timed out. Compensation is a new authorized lifecycle command, records causation, and respects effects already observed by others. For a protected external effect whose commit status is unknown, new attempts pause or use the receiver's stable idempotency capability; absent that capability, state remains `delivery-unknown` and reconciliation/notice owns resolution.

## Messaging, queues, and external exactly-once limits

Internal causal delivery is at-least-once or equivalently retryable unless a narrower interface proves otherwise. Producers atomically commit authoritative state and a durable outbox item, or demonstrate an equivalent no-loss handoff. Consumers durably record event identity/inbox state with their derived mutation/checkpoint. Duplicate events are harmless; out-of-order events wait, quarantine, or trigger bounded reconciliation; sequence gaps prevent a complete watermark.

Queues are transport, not authority. A message can be duplicated, delayed, reordered across streams, redelivered after consumer commit, poisoned, or lost after an external receiver acts but before acknowledgement. Dead-lettering is an owned state with reason, protected payload handling, retry/repair authority, expiry, and reconciliation; it is not permission to drop the item.

RataHQ cannot guarantee exactly-once observation by an external application, webhook, email provider, export consumer, recipient, or human. Even an exactly-once-capable internal adapter cannot control a receiver's side effects or human memory. The external interface provides stable delivery/effect identity, sequence where scoped, payload/version digest, retry schedule, acknowledgement semantics, freshness/expiry, and reconciliation query. Receivers are expected to be idempotent; when they are not, duplicates and unknown effects remain explicit rather than misreported as success.

## Watermark model

A **Watermark** is scoped evidence of processing, never a global “system current” bit. Every derived/read surface that claims freshness declares:

| Watermark | Meaning |
| --- | --- |
| Source high-watermark | Highest authoritative revision known for each required aggregate stream or partition, including declared gaps and bounded-lateness assumptions. |
| Applied watermark | Highest contiguous source revision whose effects are durably reflected in this derived generation; a higher seen event does not bridge a gap. |
| Invalidation watermark | Highest contiguous lifecycle/invalidation obligation applied, including correction, dispute, revocation, erasure, exit, policy, selection procedure, method, and artifact changes. |
| Policy/effective watermark | Exact immutable policy set and effective boundary used; clock time alone does not show that a scheduled change was applied. |
| Publication watermark | Source, invalidation, policy, selection/snapshot, schema/method, derivation/run, and generation tuple that passed validation and became readable. |
| External acknowledgement watermark | Receiver-scoped highest acknowledged delivery sequence, which proves only the defined acknowledgement—not use, deletion, or compliance. |

Watermarks are vectors or equivalent scoped sets where independent partitions exist. Taking the scalar maximum is forbidden when it hides a gap. A result records known lag, missing partitions/dependencies, generated time, maximum supported staleness, expiry, and allowed decision classes. Revocation or erasure can make a result invalid even when its source applied watermark appears caught up; both source and invalidation coverage are required.

Clock skew is measured and bounded for deadlines, but clocks do not repair missing causal order. When the system cannot establish required watermark coverage within the proposition's freshness bound, the result is `pending`, `stale`, `partial`, `invalidated`, or `unavailable`—never an unlabeled old value.

## Read contracts

Every ordinary product read returns a typed envelope with request identity; application/canonical tenant and authorized current `ApplicationMembershipHandle` or recipient-scoped alias/resource scope; purpose, recipient, proposition and decision class; authoritative or derived status; object/result versions and, for a derivation, all four immutable phase identities/digests; source, applied, invalidation and policy watermarks; generated/observed/expiry times; completeness and gaps; uncertainty; permitted use; and a safe reason/contest route. A preliminary control read instead returns the smaller fixed-shape envelope in the bootstrap contract: system purpose, internal recipient, exact owner/resource digest, tenant/application as soon as known, owner/root/label/incident versions, fields/cardinality/observable budget, freshness/invalidation bound, audit identity, and typed control outcome. The two envelopes are not interchangeable.

Authoritative aggregate reads can offer current owner state at a committed local revision. Cross-aggregate and derived reads choose one explicit class:

- `complete-current`: covers the required source and invalidation cut within all freshness bounds;
- `complete-bounded-stale`: complete for a named older cut and permitted only for declared historical/advisory use;
- `partial`: enumerates unavailable items/partitions without implying absence, favorability, or completeness;
- `rebuilding` or `pending`: the requested observation token/cut is not yet published;
- `invalidated` or `expired`: prior material exists but cannot be used under the request; or
- `unavailable`: authority, policy, flow, lineage, source, artifact, assurance, or correctness cannot be established.

Batch reads preserve per-item outcomes and accurate submitted/accepted/denied/challenged/pending/stale/invalidated/unavailable counts. Denied or unavailable items do not disappear from a claimed-complete aggregate, and protected existence is represented through safe non-enumerating categories. Search, graph, analytics, projection, and audit views identify themselves as derived.

## Cancellation

**Cancellation** is a compare-and-set request against the canonical Operation to stop work that has not crossed an irreversible or durable effect point. It is best-effort and has a causal identity; disconnecting a client is not cancellation.

- While effect knowledge is `not-attempted` or positively `not-committed`, the owner may finish `cancelled-before-effect`.
- At `effect-commit-pending`, cancellation records the canonical `cancellation-requested` annotation and first resolves the commit. After authoritative commit, cancellation cannot roll back the fact or produce a cancelled final outcome. The annotation disposition becomes `effect-already-committed`; optional downstream work may stop while required invalidation, audit, rights, security, and notice work continues.
- Before protected selection, cancellation records the unused immutable selection authorization as cancelled/expired. During selection it stops further source reads, seals a non-usable cancelled snapshot record with observed dependencies/gaps, and cannot proceed to execution. During graph/output execution, cancellation prevents publication, seals the run disposition, marks the isolated generation cancelled, and applies governed retention/erasure. It never exposes a partial snapshot or generation as usable/complete and never edits an earlier phase artifact.
- After external handoff, the state is `cancellation-requested-after-handoff`; receiver acknowledgement or inability to recall is tracked. RataHQ does not claim deletion from memory or uncontrolled copies.

Clients resolve races through operation status. Cancellation itself is authorized, idempotent, audited, and scoped; it cannot be used to suppress another party's legitimate evidence, contest right, lifecycle notice, or accountability record.

## Backpressure

**Backpressure** begins at bounded admission rather than after resource exhaustion. Each workload class has bounded queues, concurrency, memory/storage, retry budget, maximum age, poison-item policy, and accountable owner. Fairness is enforced across tenants/applications without changing semantic eligibility or favoring payers in trust computation.

Protected capacity exists for revocation, erasure/rights, security response, invalidation, consequential notice, and restore reconciliation. It does not bypass authentication, authorization, flow control, or audit. Overload can reject new work as `rate-limited` or `unavailable`, defer accepted asynchronous work as `pending`, or suspend a derived class when its freshness bound is exceeded. It cannot silently sample evidence, reduce a graph, substitute a stale positive result, lower assurance, reorder an aggregate, discard poison work, or describe partial output as complete.

Retry uses exponential/bounded schedules with jitter and expiry appropriate to the work, but semantic commands retain their stable idempotency key. Retry storms are admission-controlled. Work beyond its usefulness or authority horizon expires into a terminal reconciled state; it does not run later under stale grants or a different policy.

## Partial failure and recovery

Every mutating batch item is either part of one declared atomic Operation or has its own child Operation; every submitted item remains represented. Operation lifecycle uses only the canonical phase/effect/final model. `partial` is a deterministic parent-batch summary, never an item or writable operation state. Reads and domain workflows may still use their own explicitly named `pending`, `stale`, `invalidated`, `unavailable` or domain lifecycle states. Retriable is separate from success, and safe reason categories do not leak cross-tenant, hidden-link, policy, or protected evidence state.

Recovery follows this acyclic order:

1. fence compromised/stale writers and every product ingress, egress, publication, search, support, and ordinary operator path; establish an isolated quarantine and one new recovery epoch;
2. obtain the minimal root bundle through independent custody; verify the Root Release Authority decision, exact Authority-module root transition chain, deployment namespace, predecessor/monotonic epoch, approvals/quorum, custodian and Activation Verifier attestations, integrity, expiry, withdrawal/fence state, owner identities, base-label schema, fixed recovery budgets, and bootstrap-audit acceptance path; stop if any property is uncertain and never reactivate an older epoch;
3. initialize only the preliminary control guard and bootstrap audit, then admit backup material as untrusted quarantined bytes under an exact owner/partition restore manifest;
4. restore authoritative owners, local revisions, uniqueness, idempotency records, causal outboxes, lifecycle dispositions, erasure markers, tombstones, and owner-assigned base labels without treating any backup or derived copy as current or authoritative merely by possession;
5. reconcile root proposals/activations/withdrawals/fences, root-session compatibility decisions and their measured invalidation coverage, genesis attempt/commit/handoff/tombstone, registry/application state, credentials/sessions with root issuance/revalidation epochs, identity bindings, policies/grants/delegations, recipient assurance, incidents, claims/lifecycle, revocations, disputes, corrections, source loss, erasure/exit, tombstones, and labels against protected post-backup recovery evidence; preserve gaps and quarantine scopes rather than choosing an older positive state, accepting a displaced-root session, or reopening genesis;
6. validate singular ownership, canonical tenant/application cardinality, exact binding uniqueness, policy precedence, causal completeness, root/schema compatibility, and non-resurrection, then build one immutable enforcement snapshot binding the root, all contributing owner revisions/epochs, reconciliation watermark, unresolved scopes, generation time, and expiry;
7. enable ordinary authorization and flow checks only against that snapshot; reconcile accepted operations and unknown commits, replay causal delivery and invalidation, then create new immutable selection authorization, realized eligibility, derivation authorization and run-record phases to deterministically rebuild dependency indexes and derived generations from authorized cuts; restored phase artifacts remain quarantined historical inputs only;
8. reconcile external deliveries/notices without assuming acknowledgement or exactly-once effects; and
9. reopen product traffic scope by scope only after restored-state validation proves the snapshot current, complete, audit-accepted, and non-quarantined. Any owner transition invalidates the snapshot and any unresolved scope remains `unavailable`.

Compensation is domain-specific: revoke a mistakenly granted capability, issue a correction, invalidate a projection, notify a recipient, or create another authorized transition. It is not deletion of an already observed claim or falsification of causal history. Saga/workflow timeouts require an owner and explicit recovery path; no in-flight state may remain indefinitely ambiguous.

## Restore and restored-state validation

**Restore** is not complete when backup bytes load. Backups are untrusted/stale inputs until authenticated, decrypted under current custody, schema-validated, and reconciled with every authoritative transition that must survive the recovery point. A restored derived graph, cache, search index, projection, audit view, or queue checkpoint is never promoted to source truth.

Before protected traffic resumes, validation proves:

- independent root-bundle verification, one continuous Authority-owned root transition chain, no epoch rollback or uncertain withdrawal, committed and handed-off genesis with a non-reusable tombstone, no live genesis capability, exact fixed-purpose access, bootstrap-audit acceptance, owner-assigned base labels, control-cache invalidation, and one current immutable enforcement snapshot covering the reopened scope;
- application-to-canonical-tenant cardinality, cross-tenant isolation, opaque ID non-reassignment, one-human canonical intent with explicit provisional/suspected-duplicate/merge/split dispositions, exactly one reserving/current `ParticipationEpoch` per subject with every terminal epoch and successor reconciled, exact external-principal and membership uniqueness, cross-application handle/alias non-correlation, and controller/person/participation/membership/binding epochs;
- current policy/grant/delegation/consent precedence, exact human OAuth origin `ParticipationEpochId`/`MembershipId` and epoch lineage, credential/session revocations, application/recipient states, incident restrictions, and Common-independence lineage;
- claim/lifecycle ordering including protected origin-membership attribution where applicable, correction/dispute/revocation/source-loss states, exit and new participation epochs, erasure/restriction dispositions, minimal tombstones, and absence of forbidden payload resurrection;
- idempotency horizons and committed results, aggregate revisions, causal gaps, outbox/inbox records, unknown commits, invalidations, and external delivery/notice status;
- required code, schema, vocabulary, mapping, selector, design-selection-lineage, method, key, and four-phase record artifacts with integrity and retention authority; and
- deterministic four-phase full-rebuild equivalence, exact included/excluded/gap dependency identity, four-output separation, dependency-index completeness, watermark consistency, freshness, explanation, disclosure, and safe refusal under missing dependencies.

If the backup predates a revocation, erasure, exit, tombstone, credential compromise, or policy prohibition, later protected records or an independent recovery authority must reapply it before serving. If that evidence is unavailable, the affected scope remains quarantined/unavailable; the system never chooses the older positive state. Restore objectives never override retention law, subject rights, governance, or recipient duties.

## Failure matrix

| Failure | Safe behavior | Recovery evidence |
| --- | --- | --- |
| Owner unavailable before known commit | Operation remains `registered`/`evaluating` or finishes failed with `effect=not-committed`; retry exact key | Canonical Operation and owner revision |
| Response lost after possible commit | Operation is `effect-commit-pending`/`reconciling`; no new semantic key | Operation effect link plus target revision/causal record |
| Cancellation races authoritative commit | Resolve same Operation; cancelled only with positive no-effect, otherwise committed outcome and continuing required obligations | Operation transition and atomic target-effect link |
| OAuth client, grant, consent, token or subject authority becomes stale | Stop issuance/use and challenge, reject or remain unavailable at the next cut; no cached positive | Current OAuth aggregate revisions and effect-bound policy decision |
| Duplicate causal message | Reapply idempotently with no semantic duplicate | Inbox/event identity and unchanged result |
| Cross-stream reorder or gap | Buffer/quarantine; watermark does not advance | Missing revision reconciled or family rebuilt |
| Policy/authorization facts stale | Deny/challenge/unavailable; no cached positive fallback | Current immutable decision and bound |
| Root, base label, bootstrap audit, or enforcement snapshot missing/stale | Keep serving or restored scope fenced and `unavailable`; no control-plane fallback | Independently verified current root, owner labels/revisions, accepted control audit, reconciled snapshot |
| Root predecessor/quorum/withdrawal uncertain, verifier threshold lost, or older epoch offered | Fence affected environment; never reduce threshold or reactivate old root | Current Authority transition chain and independently verified higher-epoch activation or precommitted custody-recovery quorum |
| Genesis interrupted, concurrent, apparently empty after restore, or capability survives handoff | Quarantine; resume only exact reserved attempt before commit, otherwise refuse; never repeat after tombstone | Exact attempt receipts/visibility pointer or committed handoff/tombstone and revoked one-use proof/capability |
| Flow-control label or declassification missing | Refuse computation/disclosure regardless of permit | Valid label, authority, and recipient/purpose binding |
| Selection absent/post-hoc, snapshot incomplete/stale, or later phase offered as earlier authority | Stop protected reads or quarantine downstream work; no graph/output execution or publication | Immutable selection authorization predating first candidate read, usable snapshot with exact dependency/gap/digest/watermark lineage, separately sealed derivation authorization, linked run record |
| Derivation backlog | Mark stale/rebuilding/unavailable by consequence | Source plus invalidation watermark and rebuilt generation |
| Dependency index suspect | Invalidate containing family, not just known dependents | Reconstructed index and full-rebuild comparison |
| External acknowledgement lost | Retry the stable subscription-scoped external event ID with a fresh per-attempt `delivery_id`, or remain delivery-unknown | Receiver query/acknowledgement contract |
| Erasure during processing | Fence publication, delete/restrict intermediate state, advance invalidation | No forbidden payload across active/prior generations |
| Restore missing later lifecycle evidence | Quarantine affected scope; never resurrect older positive state | Reconciled revocation/erasure/tombstone authority |
| Common or design lineage uncertain | Entire overlapping material/high class unavailable | Independent runtime and development counterfactual evidence |

## Required production evidence

- Model-based, property, concurrency, and fault-injection tests for every Operation phase/effect/final combination, aggregate ordering, expected revisions, idempotency/fingerprint conflicts, semantic duplicates, unknown commits, cancellation races, compensation, and owner failover fencing.
- OAuth lifecycle tests mutate client, tenant/application, subject/binding, consent, grant, policy and incident state immediately before PAR, approval, code redemption, issuance/refresh, introspection and protected effect; no stale grant may pass.
- Queue/consumer tests for duplicate, late, reordered, missing, poison, expired, and redelivered work; atomic outbox/inbox or equivalent handoff; and external receivers with non-idempotent or unknown effects.
- Watermark/read tests under partition, replica lag, clock skew, policy boundary, invalidation backlog, corrupt checkpoint/index, missing artifact, and batch partial failure, proving stale/partial never appears current.
- Phase-order fault tests around every seal/read boundary, candidate/Common observation, cancellation, source/selector/method loss, invalidation, replay, publication and restore, proving no later phase authorizes or repairs an earlier phase and no non-usable snapshot reaches graph/output execution.
- Saturation and recovery exercises measuring protected capacity, tenant/application fairness, retry storms, backlog age, refusal thresholds, drain/rebuild time, and accurate terminal counts.
- Backup/region failover drills with pre-backup revocation, post-backup erasure/exit, key loss, incomplete causal logs, and derived-store corruption, proving restored-state validation and non-resurrection.
- Cold-start and cold-restore tests proving the preliminary decision remains exact, tenant-bound, non-enumerating, audit-accepted and unable to reach product state; owners and later lifecycle evidence reconcile before the enforcement snapshot permits any traffic.
- Empty-install/root-lifecycle tests crash and race every proposal, activation, genesis stage, commit and handoff; lose verifiers; attempt withdrawal and old-epoch rollback; restore pre/post-genesis backups; and prove one current transition chain, one management context, cache fencing, no product read, no repeated genesis, and no persistent superuser.

## Release-blocking failures

Release is blocked by a claimed cross-aggregate/global order that is not enforced; root transition without singular owner/predecessor/quorum/epoch; repeatable, concurrently visible, or partly committed genesis; a surviving genesis capability or superuser; old-root reactivation or threshold reduction after verifier loss; last-write-wins governed state; a rival protocol/domain operation status; non-atomic Operation/target-effect linkage; a failure without effect knowledge; treating transport duplication as semantic duplication; retrying unknown commit with a new operation; cancellation manufactured after effect; stale OAuth authority at any mandatory cut; protected selection before immutable selection authorization; a snapshot missing exact realized eligible/excluded/gap/digest/watermark lineage; execution authorization sealed after graph/output observation; a later phase used as earlier authority; advancing a watermark across a gap; source watermark without invalidation coverage; silent partial/batch omission; client disconnect as rollback; unbounded or ownerless poison work; stale positive fallback under policy/flow failure; external exactly-once claims; a generic recovery/control-plane bypass; restore that trusts old phase/derived state, skips independent root/genesis verification or later lifecycle reconciliation, reopens without a current enforcement snapshot, or resurrects revoked/erased/exited state; or any uncertain consequential condition presented as current trust instead of unavailable.

## Technology-selection boundary

This contract selects consistency scopes, ordering, idempotency, failure outcomes, watermarks, queue behavior, cancellation, backpressure, recovery, and restore proof obligations. It does not select a transaction protocol, consensus system, event store, broker, workflow engine, database, cache, deployment topology, programming language, cryptographic system, or blockchain. Mechanisms may change only if these observable contracts and tests remain true.
