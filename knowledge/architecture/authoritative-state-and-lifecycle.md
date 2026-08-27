---
type: Contract
title: Authoritative state and lifecycle
description: Each governed fact and lifecycle transition has one authoritative owner, causal history, explicit dependencies, and retention-bounded payload semantics.
tags:
  - architecture
  - authoritative-state
  - lifecycle
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Authoritative state and lifecycle

RataHQ is provenance-first: accepted source facts, authority, identity, and lifecycle state precede graph construction, interpretation, projection, search, or audit presentation. Each authoritative fact has one owning module and one command interface. Replicas, event streams, caches, graphs, indexes, projections, exports, audit views, and search documents can carry or represent an owner's records, but none may silently become a second writer or source of truth.

An authoritative record is authoritative only for the statement its owner is empowered to make. A registry record establishes application registration, not evidence truth. A verified external principal supports a bounded binding ceremony, not personhood. A claimant owns its assertion within its authority, not the historical event or another claimant's conclusion. A policy decision permits or refuses one use; it does not make the input true or the method useful. An Eligibility snapshot record establishes what one fixed selector inspected and selected, and a Derivation run record establishes what was computed; neither is truth or a trait of the subject.

The seams below are logical ownership and test seams. They do not require a microservice, process, database, event-sourcing implementation, programming language, or blockchain. They specialize the [architecture principles](architecture-principles.md), the planes in [authority, state, and computation planes](authority-state-and-computation-planes.md), the module seams in [module interface catalog](module-interface-catalog.md), and the existing [system context](system-context-and-module-map.md). Authority to propose, approve, operate, review, contest, and remedy a transition remains separated under [decision rights](../governance/decision-rights.md) and [constitutional governance](../governance/constitutional-governance.md); storage ownership does not combine those roles.

## Authoritative aggregate inventory

| Authoritative aggregate | One owning module | Commands at the public seam | Invariants and non-authority |
| --- | --- | --- | --- |
| Root release and genesis transition | Authority, policy, and grants | propose root release, activate, withdraw or emergency-fence; reserve/resume genesis, commit, hand off | A charter-constituted Root Release Authority approves semantics; the module singularly owns the deployment-scoped artifact namespace and transition record; separate custodians and Activation Verifiers hold/check releases. Exact predecessor and monotonic epoch prevent forks and rollback. Genesis is one-use, product-blind, and cannot persist as a superuser or fourteenth module. |
| Tenant and application registration | Tenant and application registry | register, approve, restrict, suspend, rotate credential epoch, transfer under review, decommission, tombstone | Every `ApplicationId` belongs to exactly one canonical non-null `TenantId`; a standalone application receives a registry-created singleton tenant. Registration grants no subject, community, recipient, payer, evidence, or governance authority. |
| Identity context and controller grant | Identity resolution and binding | create context, add/remove controller, restrict, suspend, begin exit, tombstone | One opaque never-reassigned `SubjectId` names exactly one RataHQ identity context. It does not name one biological human; a person may hold multiple deliberately unlinked contexts, and no command may infer or enumerate that relationship. |
| External-principal binding and uniqueness reservation | Identity resolution and binding | link, unlink, transfer, conflict, compromise, provider-loss, merge, split | The exact versioned external key and active uniqueness reservation are atomic. Search, graph similarity, email, names, tenant co-membership, and cached results cannot decide linkage. Merge, split, transfer, recovery, and evidence reattribution are distinct commands. |
| Policy set, semantic mapping, Assurance requirement, and governed policy event | Authority, policy, and grants, administered under the applicable governance or vocabulary mandate | adopt, amend, schedule, activate, suspend, retire, approve exception | Each immutable version has scope, authority chain, approvals, effective interval, precedence, migration rule, tests, and supersession. The Assurance requirement maps consequence/domain conditions to a minimum package; it does not assert that a recipient currently satisfies it. A directional Mapping remains attributable and purpose-limited. A lower authority may narrow but cannot widen a superior rule. |
| Grant, consent, delegation, mandate, and revocation | Authority, policy, and grants; the recorded grantor remains the semantic authority | issue, narrow, delegate, revoke, expire, contest | Scope binds actor, application and canonical tenant, subject/resource, purpose, recipient, reliance proposition, action, fields, consequence ceiling, time, uses, and re-delegation. Possession, authentication, payment, application ownership, and tenant membership never imply a grant. |
| Evidence object and claim lifecycle | Evidence ledger | admit, correct, supersede, withdraw, dispute, resolve dispute, revoke, expire, reattribute under separate authority, erase or restrict | Event, Observation, Claim, Artifact, Credential, Assessment, and Trust assertion retain the distinct identities in the [semantic dependency model](../trust/semantic-object-and-dependency-model.md). Policy events/Mappings and Derivations retain their semantic classes but are owned by the policy and derivation rows respectively. An owner changes only the facet it controls. Lifecycle never propagates by semantic contagion. |
| Recipient and downstream-processor assurance evidence and lifecycle | Recipient assurance evidence and lifecycle | submit evidence/attestation, register processor, record verification or independent assessment, qualify, dispute/resolve, record breach, suspend, record repair/restore, revoke, expire, restrict/erase, retire | It owns source, reviewer/authority/independence, scope, evidence and assessment versions, processor set, lifecycle, aggregate revision, and assurance/invalidation watermarks. A recipient cannot self-approve material/high claims. It does not own the minimum-package rule, proposition-specific permit, or projection/delivery receipt. See [recipient assurance evidence and lifecycle](recipient-assurance-evidence-and-lifecycle.md). |
| Recipient assurance decision | Authority, policy, and grants | decide or refuse assurance for one complete reliance proposition; invalidate/supersede/expire decision | The immutable decision binds one Assurance requirement version and exact current recipient/processor assurance revisions and watermarks. It is authoritative only about the policy decision made, never the underlying control evidence, continuing compliance, or a reusable grant. |
| Immutable `EligibilitySelectionSpecification`/`SelectionAuthorization` and linked immutable `EligibilitySnapshotRecord` | Graph eligibility and derivation | validate exact Authority/flow decisions and seal selection before substantive protected reads; execute selection; record realized eligible/excluded dependencies, gaps, digest, observed revisions/watermarks and disposition; invalidate or retire | The specification is authoritative only about the fixed proposition, source/invalidation cut, selection rules, permissions and precommitted Common/development lineage. The snapshot record is authoritative only about what that bounded selection attempt inspected and selected. Realized membership remains derived and neither artifact is source truth or run authority. |
| Derivation definition, immutable `DerivationSpecification`/`RunAuthorization`, immutable linked `DerivationRunRecord`/`ResultManifest`, run disposition and dependency relation | Graph eligibility and derivation | register version; validate exact external decisions and seal execution against one exact usable snapshot; execute and record run; publish/quarantine result; suspend version; invalidate; retire | The specification fixes the exact selection/snapshot identities and realized dependencies plus method/configuration/randomness before graph/output execution. The run record links the complete chain and records observed execution inputs, output/digest, generated time, equivalence and publication disposition. This state is authoritative only about the declared method, exact run and dependency relation; outputs remain derived. |
| Projection package and delivery lifecycle | Passport projection and disclosure | generate from an eligible run and current assurance decision, deliver, acknowledge, record notice, refresh, invalidate, expire, delete | The package and receipt are authoritative about what RataHQ generated and observed in delivery, not recipient control evidence, assessment, compliance, or continuing truth. `sent`, `delivered`, `acknowledged`, and `complied` are never conflated. |
| Accountability record | Audit and accountability | append decision/effect evidence, declare an audit gap, restrict, disclose under audit authority, retain or erase under policy | It is authoritative only that the audit module recorded an act, control result, or known gap within its integrity limits; review/accountability views derived from it do not override any owning aggregate. Product/runtime health telemetry, release state, incident case truth, and continuity state remain with the linked operational owners outside this product module. |

An aggregate may be implemented as several records, and one transaction may enforce a declared cross-record uniqueness invariant. The ownership rule remains: exactly one module records each state transition at one public seam. The authorized semantic actor and required reviewers still come from the applicable decision-right contract; the module cannot approve its own authority. Root Release Authority decision, root-record ownership, custody, activation verification, operation, review, and ordinary product authority are separate roles. Lifecycle is not a shared writable table or a universal lifecycle owner: the owner of each aggregate owns that aggregate's lifecycle, while cross-object propagation is a derived obligation. Other modules request a command or react to a causal record; they do not patch the owner's storage.

The canonical product module is **Audit and accountability**. It owns audit acceptance, integrity, gaps, case access, retention, and derived accountability evidence—not every record useful to an auditor. Product/runtime health and capacity remain with [reliability, observability, and capacity](../operations/reliability-observability-and-capacity.md), release/change state with [deployment, configuration, and change](../operations/deployment-configuration-and-change.md), incident case truth and response transitions with [abuse, safety, and incident response](../operations/abuse-safety-and-incident-response.md), and continuity execution with [disaster recovery and continuity](../operations/disaster-recovery-and-continuity.md). Audit may carry minimized causal references to those records but cannot mutate or restore them.

## Command contract

Ordinary mutation uses the contract below. The sole pre-ordinary exception is the root-specific `RootTransitionContext` and epoch-one `GenesisCapability` in [control metadata bootstrap and recovery](control-metadata-bootstrap-and-recovery.md). It can record only root lifecycle and stage the exact first management tenant/application, operator authentication route, minimum policies, owner/base labels, and audit acceptance in quarantine. A complete compare-and-set commit is followed by irreversible handoff; thereafter the capability is revoked and every ordinary mutation requires `RequestContext`. It cannot read product state, carry a subject or recipient selector, or be reused for recovery, administration, or a second deployment genesis.

Every mutation command names a stable operation identity and includes, or resolves authoritatively before evaluation:

- authenticated actor and invoked role; `ApplicationId` and its registry-supplied canonical `TenantId`; subject context when applicable; action and exact target aggregate/revision;
- governed purpose, accountable recipient or relying party, the complete versioned [bounded reliance proposition](../trust/reliance-proposition.md) when trust use is proposed, and consequence class;
- authority, grant/delegation, consent, policy-set and Assurance requirement, exact recipient/processor assurance aggregate revisions and watermarks, proposition-specific assurance decision where already available, incident, classification, residency, and retention references with freshness bounds;
- normalized semantic command content, idempotency scope/key, expected aggregate revision where concurrent intent matters, causation/correlation, and client observation deadline; and
- effective and observed times where supplied, without allowing caller time to override acceptance order or lifecycle authority.

The owner authenticates the command context, asks the policy module for a decision, enforces the labels and release rules in [information-flow and disclosure enforcement](information-flow-and-disclosure-enforcement.md), validates schema and lifecycle preconditions, and commits one typed outcome. Purpose, recipient, and reliance are therefore established before substantive/product protected reads, derivation, or externally visible effects, not added as projection labels afterward. Exact preliminary control reads remain confined to the separate fixed-purpose bootstrap. Authorization is necessary but insufficient: admission, provenance, semantic eligibility, information-flow control, recipient assurance, Common restrictions, and lifecycle state are separately enforced.

The outcome is `accepted`, `rejected`, `conflict`, `challenge`, `unavailable`, or an existing result returned for an exact idempotent retry. `accepted` returns aggregate identity, committed revision, causal record identity, and effect status. A timeout is not a rejection. If the client cannot know whether the command committed, the result is an unknown commit and must be resolved by operation status or an exact idempotent retry as defined in [consistency and failure model](consistency-and-failure-model.md).

Idempotency prevents one operation retry from committing twice. It does not decide that two separately identified assertions are the same real-world fact. The owner atomically records `(caller/application, command scope, idempotency key, normalized command digest, typed result)` with the mutation. Reuse with the same normalized command returns the original result; reuse with different semantics is `conflict`. Semantic duplication remains a provenance and evidence question: two independent observations may corroborate, two copies of one upstream observation do not become independent, and apparent duplicates may require a reviewed merge or linkage rather than deletion.

## Aggregate invariants and concurrency

- State changes are serialized or compare-and-set within the owning aggregate. Each accepted change has a monotonic local revision. Last-write-wins is forbidden for identity, uniqueness, authority, consent, grants, policy, evidence lifecycle, recipient assurance, and erasure disposition.
- Root release activation is serialized by deployment namespace, exact predecessor and monotonic epoch. Concurrent activation loses with `conflict`; withdrawal/fencing advances invalidation; an older epoch never reactivates. Genesis has one reserved attempt, quarantined owner receipts, one visibility commit, one irreversible handoff and a permanent non-reusable tombstone.
- No global total order is promised. Cross-aggregate workflows use explicit causal dependencies, expected revisions, process state, and compensation commands. Their views may be eventually consistent and must expose that fact.
- A command cannot smuggle a mutation through a graph, projection, audit, search, import, restore, or administrator interface. All mutation paths cross the same owner interface and policy/flow checks.
- Restoring a backup does not make its older state current. Root proposals/activations/withdrawals/fences, genesis commit/handoff/tombstone, revoked credentials, bindings, grants, policies, claims, recipient/processor evidence, expired assessments, breaches, suspensions, erased payloads, tombstones, and invalidations must be reconciled before reopening protected effects. A prior root epoch cannot be reactivated, genesis cannot repeat, and a prior positive assurance decision, package, receipt, audit record, or derived view cannot restore assurance state.
- A derived result cannot flow backward to admit evidence, link contexts, widen a grant, change policy, or author a lifecycle event. Only a separately authorized actor may submit a new source command, whose provenance records any derived material it cites.

## Causal record contract

Each accepted transition produces an append-addressable **Causal record** with event/operation ID, aggregate ID and local revision, transition and schema versions, actor and authority, application and canonical tenant, purpose/recipient/proposition where applicable, effective/observed/accepted/recorded times, policy and grant versions, before/after lifecycle disposition by protected reference, causation/correlation, dependency identities, classification/residency/retention class, producer version, and an integrity-protected payload reference or digest where permitted.

Append-addressable history does not mean physically immutable or universally readable payloads. Personal, secret, or otherwise protected payloads **must not be immortal**. Governed correction preserves causal meaning without pretending the old statement remains current; governed restriction can seal content; erasure can delete content or keys; source loss can remove inspection material; retention expiry can remove detail. The minimum authorized causal tombstone may preserve a non-reusable identifier or keyed collision marker, disposition, authority, coarse timing, and dependency invalidation needed for safety, rights, non-resurrection, or accountability. It must not preserve reconstructable substance, searchable profile data, a stable cross-context correlator, or a digest vulnerable to dictionary recovery.

An erased dependency remains representable as `erased` or `unavailable-by-policy` so rebuild and notice processing fail safely; its forbidden payload is not recreated from an event log, replica, derived store, backup, audit record, cache, model artifact, or external delivery copy. Retention policy applies independently to command payloads, causal metadata, idempotency results, indexes, backups, logs, and delivered artifacts.

## Lifecycle propagation rule

A lifecycle transition first changes the exact object facet within the actor's authority. The owner emits affected canonical dependency identities and scope. The dependency index then classifies each dependent as `unaffected`, `qualified`, `stale`, `suspended`, `invalidated`, `deleted`, `rebuild-required`, or `unavailable`. The dependent owner creates its own lifecycle transition; no consumer silently edits another author's meaning. When dependency coverage is incomplete, a consequential view becomes unavailable rather than assumed unaffected.

The observable terminal or safe state below is a semantic commitment, not a promise that every external copy converges. Notice delivery and acknowledgement remain separate states under [projection lifecycle delivery](../trust/projection-lifecycle-delivery.md).

## Correction

**Affected dependencies:** the corrected object/version, supersession link, provenance or attribution facets changed, Eligibility-selection specifications whose declared cuts or rules cover it, Eligibility-snapshot records that inspected/included/excluded it, Derivation specifications, graph edges derived from it, run records, all four trust outputs that materially used it, explanations, projection packages, search documents, caches, exports, and delivered-recipient notice obligations.

**Required behavior:** the authorized corrector issues a linked replacement or amendment and identifies changed fields, reason, effective scope, and prior version. The prior meaning is not overwritten, except content removed under a separate erasure authority. Dependents are invalidated from the earliest affected watermark and reconsidered against the correction.

**Observable safe state:** current reads return the corrected version or `stale`/`rebuilding`/`unavailable`; no prior output is labeled current. Delivered projections are `update due` until refreshed, invalidated, or governed notice failure is explicit.

## Dispute

**Affected dependencies:** the challenged facets, dispute standing and scope, counter-evidence, interim policy, graph eligibility, sufficiency and assessment dependencies, projections, explanations, and contest/notice records.

**Required behavior:** dispute qualifies rather than automatically negates the source. A proportional interim disposition is recorded with resolver, review deadline, reason visibility, and appeal. A filing never becomes hidden adverse evidence, and dispute metadata is disclosed only where authorized and materially necessary.

**Observable safe state:** each affected use is explicitly `qualified`, `suspended`, or `unavailable` according to consequence and policy until a causally linked resolution; the system never silently carries forward a settled label.

## Revocation

**Affected dependencies:** the exact credential, grant, delegation subtree, mandate, endorsement, binding, session/credential epoch, application, recipient, method version, or policy scope revoked; positive authorization caches; queued work; derivations; subscriptions; deliveries; and notices.

**Required behavior:** only the competent authority revokes what it granted. New protected effects reauthorize against current state. Already observed or delivered facts are not fictionally rolled back; their use is restricted, invalidated, noticed, and remedied under the applicable contract.

**Observable safe state:** new use is denied or unavailable within the declared measured propagation bound; affected outputs are stale/invalidated, and any external uncertainty is visible. Revocation never erases an independently controlled Event, Observation, Claim, or Assessment.

## Source loss

**Affected dependencies:** source authority and inspection status, provider bindings, artifacts, credentials, claims, verification references, Eligibility-selection specifications, Eligibility-snapshot records including protected exclusions/gaps, semantic mappings and selector artifacts, Derivation specifications and method artifacts, graph paths, run records/results, projections, explanations, and future correction/contest routes.

**Required behavior:** classify the source objects as `orphaned`, `authority-lost`, `integrity-uncertain`, `provider-deleted`, or another governed exact state. Historical existence may remain supportable while current authority or inspection is not. Old authentication or signatures do not convert the assertion into RataHQ truth.

**Observable safe state:** dependent views are qualified, stale, superseded, not answerable, or unavailable; they do not continue unchanged. Missing material artifacts prevent replay/rebuild rather than invite a substitute source or silent fallback.

## Erasure

**Affected dependencies:** the authorized fields/objects, payload stores, causal records, graph and projection stores, search, caches, exports under RataHQ control, logs, metrics dimensions, backups, model or evaluation artifacts where applicable, recipient notices, and collision/non-resurrection controls.

**Required behavior:** field-by-field disposition is `erase content`, `restrict access`, `retain minimal tombstone`, or `refuse narrowly` with basis, scope, review date, and contest route where lawful. A serving fence and dependency invalidation commit no later than the erasure/restriction disposition; physical removal then completes within its declared bound. Backup expiry and restore filtering are explicit; erased material cannot be repopulated from a derived view.

**Observable safe state:** future authorized reads omit erased content and expose only the permitted disposition; affected derived outputs are deleted, invalidated, or unavailable. A minimal tombstone prevents reassignment/resurrection without becoming evidence or a profile. Unauthorized external copies cannot be guaranteed deleted, so notice and accountability remain explicit rather than described as technical recall.

## Merge and split

**Affected dependencies:** only the approved identity contexts, controller grants, individually selected external bindings, application-scoped handles, hidden-link authority, uniqueness reservations, sessions, recipient grants, graph eligibility, outputs, and notices. Evidence attribution is unaffected unless separately corrected or reattributed by its competent authority.

**Required behavior:** merge requires high-assurance control or adjudication for every participating context, preserves source-context provenance and tombstones, and transfers bindings individually. Split creates a new context and assigns only approved bindings and future control. Neither operation asserts biological identity, launders evidence, transfers standing, or reveals the relationship to ordinary applications/recipients.

**Observable safe state:** each binding resolves to at most one active context; obsolete handles and sessions no longer authorize use; protected continuity remains non-enumerable; every eligible derived result is freshly recomputed or unavailable. Ambiguity ends in `conflict` or quarantine, never automatic correlation.

## Unlink

**Affected dependencies:** the exact external binding, dependent login/session capability, application-scoped resolution, linkage-specific grants, graph eligibility, cached resolution, projections requiring current control, and notices. Claims remain on their original `SubjectId` and provenance.

**Required behavior:** authorized context control and consequence-aware confirmation revoke future resolution through that key. Unlink is not exit, evidence transfer, claim withdrawal, or proof the prior link was false.

**Observable safe state:** the external key no longer resolves to the context for new operations; affected sessions/effects are revoked or unavailable; downstream state is invalidated without revealing another context or silently deleting independently retained evidence.

## Policy change

**Affected dependencies:** the old/new immutable policy and Assurance requirement versions, effective boundary, grants and exceptions, recipient assurance decisions, active requests, queued jobs, Eligibility-selection specifications, Eligibility-snapshot records, cached decisions, Derivation specifications and run records, graph/output classes, subscriptions, delivered artifacts, retention/erasure rules, and notices.

**Required behavior:** the governed policy event declares authority, approvals, precedence, effective interval, migration, rollback, affected populations, and treatment of in-flight and prior deliveries. It changes eligibility/use from its effective scope; it does not retroactively make an input true or false.

**Observable safe state:** protected effects after the boundary use the new resolved policy set or are unavailable. Old results retain their historical version and are stale, invalidated, restricted, or still historically usable only where the new policy explicitly permits it.

## Exit

**Affected dependencies:** participation epoch, controller grants, identity resolution, bindings as selected by the exit disposition, consent, future evidence admission, Common standing, recipient-relative projection, evidence sufficiency, bounded substantive assessment, ratings, passport discoverability, subscriptions, deliveries, search, retained claims owned by others, audit/contest rights, and re-entry eligibility.

**Required behavior:** stop future subject-authorized projection and person-level assembly; classify each object as erased, restricted, tombstoned, independently retained under its own authority, or already delivered. Surviving public claims remain in their source context and cannot be assembled into an ambient dossier. A later return creates a new participation epoch and new eligibility decisions; recovery does not restore erased content, consent, linkage, recipients, claims, or outputs.

**Observable safe state:** RataHQ no longer resolves or exposes the exited context for current or future person-level trust use, all four trust outputs are unavailable for new reliance on the exited epoch, and contest/remedy paths remain available without restoring participation. A lawfully retained prior delivery identifies itself only as expired/invalidated historical state under its original receipt contract; it is not current output. An unlinked new context is ordinary admission and is never secretly joined or penalized.

## Required production evidence

- State-machine and property tests for every command, lifecycle transition, illegal transition, concurrent expected-revision conflict, exact retry, key-reuse conflict, and semantic-duplication case.
- Ownership tests proving each mutation path crosses exactly one authoritative module; recipient-assurance requirements, evidence/lifecycle, decisions, and receipts remain four non-interchangeable objects; and graph, projection, audit, search, restore, and administration cannot write source truth.
- Root/genesis ownership tests proving semantic approval, singular namespace/transition ownership, custody, activation verification, operation and review remain distinct; proposal/predecessor/epoch/quorum/withdrawal/fence transitions serialize; and the first control-state cut becomes visible once, hands off irreversibly, reads no product evidence, and leaves no privileged capability.
- Dependency-impact fixtures covering correction, dispute, revocation, source loss, erasure, merge/split, unlink, policy change, exit, incomplete indexes, and failed notices across the four separately labeled trust outputs.
- Retention and restore drills proving payload deletion, tombstone minimization, non-reassignment, recipient-assurance revision/watermark reconciliation, backup expiry/filtering, and non-resurrection from replicas, receipts, logs, caches, derived stores, exports, or model artifacts.
- Privacy and authorization tests preserving canonical `SubjectId` plurality, application-to-tenant cardinality, cross-tenant isolation, hidden-link noninterference, purpose/recipient/reliance binding, Common independence, and safe refusal.

## Release-blocking failures

Release is blocked by two writers for one authoritative fact; an unowned root lifecycle, external artifact treated as independently active truth, repeated/forked root epoch, repeatable genesis, partial genesis made visible, persistent bootstrap privilege, or rollback to an older root; graph/projection/audit/search as authority; recipient control evidence without one lifecycle owner; a material/high recipient approving itself; a decision or receipt treated as assurance evidence; a missing purpose, recipient, proposition, or canonical tenant context after handoff; last-write-wins governed state; a derived result mutating source state; ambiguous lifecycle ownership; substantive selection without a sealed selection authorization; candidate-dependent or Common-dependent post-hoc selection rules; a snapshot or run record treated as authorization; any phase artifact completed after observing a later phase; incomplete dependency scope presented as unaffected; immortal protected payloads; reusable or correlatable tombstones; erasure undone by replay/restore; merge/split/unlink moving evidence implicitly; exit that leaves person-level trust output available; or any uncertainty converted to a favorable or adverse subject claim instead of safe refusal.

## Technology-selection boundary

This contract selects semantic ownership, command outcomes, causal history, lifecycle effects, retention behavior, and verification obligations. It does not select an event store, relational database, graph database, queue, cache, cryptographic erasure scheme, identifier format, deployment topology, programming language, or blockchain. Replaceable storage and cryptographic mechanisms must preserve these meanings; they never become truth themselves.
