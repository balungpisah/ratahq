---
type: Model
title: Module interface catalog
description: Deep logical modules expose small typed interfaces while concentrating authority, hidden complexity, consistency, refusal, and verification locally.
tags:
  - architecture
  - modules
  - interfaces
  - testability
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Module interface catalog

A **module** is anything with one **interface** and an implementation. The **seam** is where that interface lives; an **adapter** is a concrete role that satisfies it. **Depth** is leverage at the interface: callers exercise substantial governed behavior through a small contract, while **locality** keeps change, invariants, defects, and verification with the owner. These are logical terms. A module or seam does not imply a microservice, process, repository, team, network call, programming language, database, blockchain, queue, or deployment unit.

Each interface below includes type-level operations plus invariants, ordering, error modes, authorization, consistency, freshness, and performance obligations. Callers and tests use the same seam. Provider-, storage-, crypto-, method-, protocol-, and transport-specific adapters remain inside the owning module unless two real implementations need an internal seam.

## Shared interface types

Every command or query carries `RequestContext`: request/operation identity; authenticated actor and assurance; `ApplicationId` and its canonical non-null `TenantId`; subject context or an explicit subjectless marker; action/resource/version; purpose; recipient and bounded reliance proposition where applicable; policy, grant and Assurance-requirement versions; proposition-specific assurance-decision identity plus recipient/processor aggregate revisions and assurance/invalidation watermarks where applicable; causation/correlation; data classification; lifecycle epochs; and freshness requirement.

The preliminary reads needed to build an ordinary `RequestContext` use the distinct, narrower `ControlAccessContext` in [control metadata bootstrap and recovery](control-metadata-bootstrap-and-recovery.md). That guard is a cross-module enforcement seam, not a fourteenth state-owning module: each authoritative owner exposes only its exact fixed-purpose control view; the root bundle constrains the guard; Authority records the control decision; information-flow enforcement validates base labels and the bound effect; and bootstrap audit records the attempt. A `control-permit` is not accepted by any ordinary module interface and cannot authorize substantive data, mutation, computation, or delivery.

Every interface returns a typed outcome rather than throwing ambiguity across the seam:

```text
Outcome<T> = Ok<T>
           | Denied<safe-reason, contest-route>
           | Challenge<required-assurance>
           | Conflict<safe-current-reference>
           | Unavailable<dependency, retry-or-terminal>
           | Invalid<violations>
```

Specialized outcomes may add `Unbound`, `Accepted`, `Pending`, `Partial`, `Stale`, `Invalidated`, `NotAnswerable`, `AssuranceInsufficient`, or `CategoricallyProhibited`. None may silently become success, disappear from a batch, or imply that a subject is untrustworthy. Every success carries authoritative revision or source/processed watermark, material versions, completeness/freshness, lifecycle status, and audit causation appropriate to its state.

## 1. Tenant and application registry module

- **Small interface:** `registerOrTransition(ApplicationCommand, RequestContext) -> Outcome<RegisteredApplication>` and `resolveApplication(ApplicationCredentialRef, RequestContext) -> Outcome<ApplicationContext>`.
- **Owned state:** singular authoritative `TenantId` and `ApplicationId` records, exactly-one tenant membership including singleton tenants, accountable operator, capabilities, credential references/epochs, quotas, integration configuration, policy links, and registry lifecycle/tombstones.
- **Hidden complexity:** operator verification, capability review, transfers, environment isolation, quota composition, credential rotation/compromise, configuration versioning, namespace migration, and decommission reconciliation.
- **Must not decide:** subject linkage, personhood, community mandate, evidence truth or admission, graph eligibility, recipient reliance, standing, disclosure, or governance legitimacy.
- **Typed outcomes:** `Registered`, `Resolved`, `Restricted`, `Suspended`, `Tombstoned`, `Denied`, `Conflict`, `Unavailable`, or `Invalid`.
- **Consistency promise:** authoritative revision and identifier uniqueness are strongly consistent at the owned aggregate; `ApplicationId` always resolves with the same non-null canonical `TenantId`; IDs and tombstones survive restore and are never reassigned.
- **Interface test surface:** singleton-tenant creation, application isolation, role noninheritance, transfer, idempotent transition, revision race, credential rotation/revocation, suspend/decommission/restore, and no cross-application enumeration. See [tenant and application registry](tenant-and-application-registry.md).

## 2. Identity context and binding module

- **Small interface:** `resolve(VerifiedExternalPrincipal, ApplicationContext) -> IdentityResolution` and `transition(IdentityCommand, RequestContext) -> Outcome<IdentityTransition>`.
- **Owned state:** `SubjectId`, exact versioned `ExternalPrincipalRef`, one-active-key uniqueness reservation, application-scoped handles, controller grants, binding and context lifecycle, conflicts, merge/split/transfer lineage, and minimal tombstones.
- **Hidden complexity:** provider namespace canonicalization, atomic link ceremonies, control conflict, recovery interaction, recycled accounts, hidden-link privacy, concurrency, cache invalidation, and restoration of uniqueness.
- **Must not decide:** biological/legal personhood, trustworthiness, claim truth/admission, graph eligibility, Common-control inference, recipient purpose, disclosure, or standing.
- **Typed outcomes:** `Resolved`, `Unbound`, `Linked`, `Unlinked`, `Transferred`, `Merged`, `Split`, `Conflict`, `Suspended`, `ProviderUnavailable`, `NamespaceUnsupported`, `Denied`, or `Unavailable`.
- **Consistency promise:** one context may have many bindings; one active exact external key resolves to at most one context. Binding reservation and transition are atomic, while authorized reads expose only application-scoped handles and freshness-bounded lifecycle state.
- **Interface test surface:** exact issuer/scope/version cardinality, simultaneous link race, retry, public/pairwise isolation, tenant omission, transfer/merge/split separation, account recycling, provider loss, erasure/tombstone/restore, and cross-context non-enumeration. See [identity context and external-account binding](identity-context-and-external-account-binding.md).

## 3. Authentication, session, and recovery module

- **Small interface:** `establish(AuthenticationCeremony, ApplicationContext) -> AuthenticationOutcome` and `transitionSession(SessionCommand, RequestContext) -> Outcome<SessionFact>`.
- **Owned state:** ceremony transactions, authenticator references and state, bounded authentication facts, session and credential epochs, revocation, step-up challenges, recovery process state, quarantine, and safe non-enumerating failure evidence.
- **Hidden complexity:** OAuth/OIDC/passkey adapters, issuer and audience validation, PKCE/nonce/replay defense, session rotation, refresh reuse, device/channel binding, risk signals, recovery factors, provider outage, and operator authentication.
- **Must not decide:** authorization, identity merge/link, personhood, claim authority or truth, graph participation, recipient assurance, disclosure, standing, or governance power.
- **Typed outcomes:** `Authenticated`, `SessionIssued`, `Revoked`, `Challenge`, `Unbound`, `Conflict`, `Suspended`, `Denied`, `ProviderUnavailable`, or `Unavailable`.
- **Consistency promise:** success is bound to exact application/tenant/audience, ceremony, assurance, freshness, and credential/session epoch; revocation reaches enforcement within a declared measured bound; stale positive authentication never silently authorizes a protected effect.
- **Interface test surface:** protocol conformance, mix-up and replay, session swapping/fixation, rotation and concurrent logout, revocation bounds, provider outage/key change, recovery takeover/quarantine, secret minimization, and proof that authentication grants no other permission. See [authentication, session, and recovery](authentication-session-and-recovery.md).

## 4. Authority, policy, and grants module

- **Small interface:** `decide(DecisionRequest) -> DecisionOutcome` and `applyAuthorityChange(AuthorityCommand, RequestContext) -> Outcome<AuthorityVersion>`.
- **Owned state:** immutable records of constitutional/policy versions, purpose profiles, registered reliance propositions, consequence classification, consequence-to-minimum **Assurance requirement** versions, grants, delegation chains, revocation, decision-right mandates, incident restrictions, proposition-specific **Recipient assurance decisions**, other decisions, and effective/expiry lineage. It owns neither recipient/processor control evidence nor its assessment lifecycle. Record ownership does not transfer the human or institutional decision right.
- **Hidden complexity:** five-permission composition, precedence, field/row obligations, role separation, common control, policy migration, delegation narrowing, revocation propagation, cache safety, decision-reason redaction, requirement selection, current assurance-revision/watermark binding, independent decision review, emergency expiry, and appeal linkage.
- **Must not decide:** factual claim truth, identity continuity, authentication success, semantic usefulness of a model, source lifecycle facts, constitutional legitimacy by self-assertion, or a recipient's substantive reliance decision.
- **Typed outcomes:** `Permit<scope, obligations>`, `Deny`, `Challenge`, `Unavailable`, `Published`, `Revoked`, `Superseded`, `Expired`, or `Invalid`.
- **Consistency promise:** a decision binds one immutable policy set and exact context; omitted context is never a wildcard. Authority changes are strongly consistent at their owned aggregate, and revocation/invalidation reach every enforcement point within a declared bound.
- **Interface test surface:** default deny, five-permission nonimplication, precedence, purpose/recipient change, proposition completeness, consequence-to-package selection, recipient self-approval refusal, assurance revision/watermark freshness, processor change, delegation narrowing, cache-key completeness, revocation race, Common prohibition, break-glass limits, safe explanation, and unavailable-on-unknown. See [authorization and policy enforcement](authorization-and-policy-enforcement.md), [recipient assurance evidence and lifecycle](recipient-assurance-evidence-and-lifecycle.md), [decision rights](../governance/decision-rights.md), and [constitutional governance](../governance/constitutional-governance.md).

## 5. Recipient assurance evidence and lifecycle module

- **Small interface:** `apply(RecipientAssuranceCommand, RequestContext) -> Outcome<RecipientAssuranceRevision>` and `readCurrent(RecipientAssuranceQuery, RequestContext) -> Outcome<RecipientAssuranceSnapshot>`.
- **Owned state:** scoped recipient and downstream-processor identities; control evidence and attestation versions, provenance, source and verification; reviewer/assessor identity, authority, independence, method, assessment and qualifications; accepted downstream duties; dispute, breach, suspension, verified repair, restoration, revocation, expiry, restriction, erasure and retirement; aggregate revisions; assurance and invalidation watermarks; and minimal tombstones.
- **Hidden complexity:** control/evidence coverage, issuer and reviewer qualification, separation of duty, scope normalization, processor inheritance without widening, expiry, competing or withdrawn attestations, dispute interim state, breach propagation, repair review, non-enumerating reads, retention, restore reconciliation, and dependency invalidation.
- **Must not decide:** consequence classification or minimum Assurance requirement; proposition admissibility, authorization or disclosure; recipient selection; identity linkage; claim truth; graph eligibility; trust output; review authority by self-assertion; or whether a decision or projection/delivery receipt proves compliance.
- **Typed outcomes:** `SubmittedUnassessed`, `Verified`, `AssessedCurrent`, `Qualified`, `Disputed`, `BreachOpen`, `Suspended`, `RepairPendingReview`, `Restored`, `Revoked`, `Expired`, `Restricted`, `Erased`, `Retired`, `Conflict`, `Denied`, `Challenge`, `Invalid`, or `Unavailable`.
- **Consistency promise:** compare-and-set mutation gives one monotonic aggregate revision and advances the relevant assurance/invalidation watermark. A current snapshot binds exact recipient, processor set, operating scope, evidence/reviewer versions and freshness. Unknown, stale, disputed, breached, suspended, revoked, expired, incompletely restored, or self-approved material control is never emitted as current.
- **Interface test surface:** material/high self-approval refusal; reviewer mandate and independence; source/scope/expiry/withdrawal; processor add/remove/substitution; dispute and independent resolution; breach, suspension, verified repair, restore, revocation, expiry, erasure and retirement; revision/idempotency races; non-enumeration; invalidation propagation; and restore without resurrection. See [recipient assurance evidence and lifecycle](recipient-assurance-evidence-and-lifecycle.md) and [recipient assurance and remedy](../trust/recipient-assurance-and-remedy.md).

## 6. Information-flow and disclosure enforcement module

- **Small interface:** `checkFlow(AuthorizedOperation, LabeledInputs, Destination, Transformation, ProposedEffect) -> FlowOutcome` and `bindEffect(FlowDecision, EffectAttempt) -> Outcome<EffectBinding>`.
- **Owned state:** versioned secrecy/integrity label schemas, compiled label instances by protected reference, flow decisions, declassification and endorsement references, enforced obligations, destination/processor classifications, effect bindings, invalidation state, and bounded noninterference evidence. It does not own the grants or source facts from which labels are derived.
- **Hidden complexity:** label composition, purpose/recipient/reliance intersection, field and metadata propagation, declassification/endorsement validation, delegation narrowing, conflict separation, cache/log/queue/export/support/backup controls, timing and existence side channels, revocation races, and post-delivery enforcement limits.
- **Must not decide:** constitutional or disclosure authority, claim truth, identity linkage, recipient selection, substantive interpretation, evidence admission, graph eligibility, or whether a cryptographic proof makes a statement factual.
- **Typed outcomes:** `Permit<obligations>`, `Deny`, `Challenge`, `Unavailable`, `Quarantined`, `Invalidated`, or `EffectBound`, with a safe public reason distinct from the protected audit reason.
- **Consistency promise:** a flow decision is bound to the same immutable actor, tenant/application, subject/resource versions, purpose, recipient, proposition, consequence, policy/grant epochs, input labels, destination, transformation, and effect. Any unknown or stale material dependency fails closed; externally visible effects require a current bound decision.
- **Interface test surface:** authorization-without-flow and flow-without-authorization failures, label intersection, caller-invented/missing labels, declassification and endorsement authority, delegation/conflict narrowing, cross-tenant and cross-purpose noninterference, cache/log/timing leakage, revocation before effect, export/restore, and the human-memory limit. See [information flow and disclosure enforcement](information-flow-and-disclosure-enforcement.md).

## 7. Evidence and lifecycle ledger module

- **Small interface:** `apply(EvidenceCommand, RequestContext) -> EvidenceOutcome` and `readSource(SourceQuery, RequestContext) -> Outcome<AuthorizedSourceView>`.
- **Owned state:** claim envelopes and versions, claimant authority and provenance, evidence references, consent/processing basis, disputes, corrections, supersession, withdrawal, revocation, expiry/finality, retention/erasure disposition, authoritative source/lifecycle dependency links, idempotency records, stream revisions, source watermarks, and minimal tombstones.
- **Hidden complexity:** schema/vocabulary validation, claimant scope, attribution, semantic versus transport deduplication, optimistic concurrency, late/duplicate commands, causal ordering, dispute interaction, source loss, payload restriction/erasure, backup disposition, and dependent invalidation publication.
- **Must not decide:** personhood, whole-person worth, graph paths, standing, evidence sufficiency, bounded substantive conclusion, recipient authorization, rating presentation, or whether provenance establishes truth.
- **Typed outcomes:** `Accepted`, `Rejected`, `Conflict`, `Quarantined`, `Corrected`, `Superseded`, `Withdrawn`, `Disputed`, `Revoked`, `Expired`, `Restricted`, `Erased`, `Tombstoned`, or `Unavailable`.
- **Consistency promise:** idempotency reservation and authoritative mutation are atomic; revision/order is guaranteed only inside a declared source stream or uniqueness constraint. Historical meaning is causally addressable only within retention authority; payload erasure is real and dependent invalidation is explicit.
- **Interface test surface:** authority and envelope completeness, same/different idempotency digest, revision races, lifecycle combinations, late/duplicate/out-of-order events, correction versus erasure, source loss, dependency invalidation, backup/restore without resurrection, and proof that graph/search cannot mutate claims. See [authority and claims](../evidence/authority-and-claims.md), [claim lifecycle](../evidence/claim-lifecycle.md), [retention, erasure, and exit](../passport/retention-erasure-and-exit.md), and [ledger runtime](ledger-graph-and-projection-runtime.md).

## 8. Graph eligibility and derivation module

- **Small interface:** `derive(DerivationSpecification, AuthorizedSnapshot) -> DerivationOutcome<DerivationRunRecord>` and `rebuild(DerivationSpecification, AuthorizedSnapshot) -> DerivationOutcome<DerivationRunRecord>`. A separately authorized preparation step creates the immutable pre-run specification; execution never accepts an editable request or a post-run result manifest as its authority.
- **Owned state:** immutable pre-run `DerivationSpecification`/`RunAuthorization` objects; immutable post-run `DerivationRunRecord`/`ResultManifest` objects linked by specification identity/digest; derived graph snapshots, eligibility decisions, processed watermarks, method/code/configuration references, design-selection lineage references, uncertainty, invalidation and publication disposition, and rebuild comparisons. It owns no source claim.
- **Hidden complexity:** typed semantic path selection, mapping and anchor policy, four-output-specific computation, Common runtime/development independence, residual-influence completeness, deterministic scheduling, incremental maintenance, numerical tolerance, backpressure, and dependency traversal.
- **Must not decide:** claim admission/truth, identity linkage, constitutional mandate, interpreting authority or admissibility of a substantive question, recipient authorization, disclosure, application registration, source lifecycle mutation, or a universal score.
- **Typed outcomes:** `Derived<output-kind>`, `NotAnswerable`, `Stale`, `Invalidated`, `Diverged`, `Pending`, `Partial`, `CategoricallyProhibited`, or `Unavailable`.
- **Consistency promise:** authorization, source/invalidation cut, eligible dependency set, method, configuration, and randomness are fixed in the immutable specification before computation. Every immutable run record links that specification and names observed inputs, output identity/digest, processed watermark, completeness, freshness, generated time, equivalence evidence, lifecycle and publication disposition. Incremental state has no independent correctness claim: deterministic full rebuild is the oracle at the declared tolerance.
- **Interface test surface:** immutable pre-run commitment, post-run linkage and publication, no post-hoc specification, typed path eligibility, four-output separation, hidden-input noninterference, Common removal and design-lineage gates, missing artifact, stale source, incremental/rebuild equivalence, replay versus current rebuild, method replacement, invalidation, and deterministic failure quarantine. See [derivation views and deterministic rebuild](derivation-view-and-rebuild.md) and [ledger, graph, and projection runtime](ledger-graph-and-projection-runtime.md).

## 9. Passport projection and disclosure module

- **Small interface:** `prepare(ProjectionRequest, RequestContext) -> ProjectionOutcome` and `transitionDelivery(ProjectionLifecycleCommand, RequestContext) -> Outcome<ProjectionState>`.
- **Owned state:** purpose-bound projection manifests and packages, disclosure/explanation selection, redaction, recipient binding, exact proposition-specific assurance-decision reference, projection/delivery receipts, delivery attempt/acknowledgement, freshness, invalidation, refresh, notice, expiry, and deletion state. A receipt is an observation, never recipient control evidence or an assurance assessment. It owns no claim or derived truth.
- **Hidden complexity:** permission composition, progressive disclosure, field/row filtering, protected-input noninterference, four-output presentation, explanation depth, recipient duty packaging, artifact/subscription modes, copying risk, notice retry, erasure propagation, and breach remedy.
- **Must not decide:** evidence admission or truth, identity linkage, graph eligibility, derivation method, proposition widening, recipient's substantive decision, or fusion into a universal rating.
- **Typed outcomes:** `Generated`, `Delivered`, `Acknowledged`, `FailedNotice`, `Stale`, `Invalidated`, `Refreshed`, `Deleted`, `NotDisclosed`, `AssuranceInsufficient`, `CategoricallyProhibited`, or `Unavailable`.
- **Consistency promise:** consequential delivery uses one authorized snapshot satisfying proposition freshness and assurance; authorization is rechecked before visible effect. Packages expose source/processed watermark and lifecycle, and stale/partial state is never relabeled current/complete.
- **Interface test surface:** purpose or recipient substitution, assurance failure, field/row leakage, Common access restrictions, four-output nonfusion, explanation redaction, timing/availability noninterference, delivery retry/acknowledgement, revocation/erasure notice, recipient breach, and human-memory limitation. See [visibility and derivation authority](../trust/visibility-and-derivation-authority.md).

## 10. Contextual explanation module

- **Small interface:** `explain(UsageContext, TargetArtifactRefs, AllowedDepth) -> ExplanationOutcome` and `invalidateExplanation(CanonicalDependency, LifecycleContext) -> Outcome<Invalidation>`.
- **Owned state:** rebuildable explanation artifacts, exact target and lineage references, reason traces, uncertainty categories, redaction policies, method/template and comprehension-profile versions, lifecycle/invalidation state, evaluation evidence, and contest/remedy links. It owns no source claim or target decision.
- **Hidden complexity:** recipient- and purpose-specific adequacy, trace/semantic fidelity, provenance-preserving summaries, protected-detail redaction, explanation-side noninterference, uncertainty decomposition, counterfactual limits, localization/accessibility, comprehension evaluation, and faithful regeneration after lifecycle change.
- **Must not decide:** authorization, disclosure authority, claim truth, credential validity, the target result, causality unsupported by the target method, substantive favorability, recipient action, or whether a protected input may be replaced by a euphemism.
- **Typed outcomes:** `Explained<artifact>`, `Denied`, `Challenge`, `Unavailable`, `Invalidated`, or `ComprehensionInsufficient`, each bound to the exact target version and safe next route.
- **Consistency promise:** every explanation is traceable to the exact authorized target, source/manifest/policy/method/lifecycle versions, generated time, and permitted depth. A dependency change invalidates or regenerates it; hidden inputs cannot alter content, depth, availability, error, timing class, or next steps.
- **Interface test surface:** target-version traceability, four-output distinction, provenance and uncertainty fidelity, protected-detail counterfactuals, unsupported causal/counterfactual language, lifecycle invalidation, role/depth isolation, localization/accessibility, comprehension thresholds, and contest/remedy routes. See [contextual explanation contract](contextual-explanation-contract.md).

## 11. Application command, query, and event module

- **Small interface:** `execute(ApplicationRequest, AuthenticatedApplication) -> ApplicationOutcome` and `deliver(SubscriptionCursor, ApplicationContext) -> DeliveryOutcome`.
- **Owned state:** protocol operation records, transport request deduplication, asynchronous operation status, subscriptions, delivery attempts, cursors, retry/dead-letter state, compatibility versions, and conformance evidence. The authoritative command's idempotency result and every domain record remain with their owning module.
- **Hidden complexity:** routing, version negotiation, pagination after authorization, rate limits, batch accounting, timeout ambiguity, command/query translation, webhook authentication, duplicate/out-of-order delivery, replay/catch-up, deprecation, and client conformance.
- **Must not decide:** tenant identity from caller input, subject identity, policy, claim admission, graph eligibility, projection content, lifecycle semantics, or any bypass around an owning module.
- **Typed outcomes:** `Succeeded`, `Accepted`, `Running`, `Blocked`, `PartiallyComplete`, `Failed`, `Cancelled`, `Expired`, `RateLimited`, `Conflict`, `Denied`, or `Unavailable`, with a per-item outcome for every batch item.
- **Consistency promise:** the interface never promises more consistency than the owning module. Mutations are idempotent under a retained operation key; events are at least once with declared ordering scope; timeout is unknown outcome rather than presumed rollback.
- **Interface test surface:** credential-derived tenant/application, cross-application non-enumeration, idempotent retry, stale revision, pagination/count filtering, complete partial batches, rate/backpressure semantics, signed delivery replay, duplicate/out-of-order events, dead-letter ownership, catch-up authorization, and compatibility migration. See [application interface and event contract](application-api-and-event-contract.md).

## 12. Search and read-model module

- **Small interface:** `query(AuthorizedReadQuery, RequestContext) -> SearchOutcome` and `rebuild(SearchManifest, AuthorizedSnapshot) -> SearchOutcome`.
- **Owned state:** replaceable indexes, indexed watermark, schema/analyzer version, authorization partitioning, invalidation state, rebuild status, and safe query diagnostics. It owns no registry, identity, claim, policy, graph, projection, or audit truth.
- **Hidden complexity:** indexing, ranking within an already authorized non-person-discovery scope, tokenization, pagination, count/timing leakage controls, stale-index detection, deletion propagation, and index replacement.
- **Must not decide:** identity linkage, Common-standing discoverability, claim truth, evidence admission, authorization, graph eligibility, recipient target selection, or conflict resolution against an authoritative owner.
- **Typed outcomes:** `Results<watermark, completeness>`, `Empty`, `Stale`, `Rebuilding`, `Invalidated`, `Denied`, or `Unavailable`.
- **Consistency promise:** results are authorization-filtered before counting/pagination and state their authoritative/indexed watermarks and staleness. Destroying the index loses no authoritative meaning; deterministic rebuild from an authorized snapshot restores only currently eligible content.
- **Interface test surface:** cross-tenant/application/subject enumeration, row/field/count/cursor/timing leakage, stale and deleted content, revoked access, rebuild equivalence, analyzer/version migration, empty-versus-hidden behavior, and proof that index content cannot settle source conflicts.

## 13. Audit and accountability module

- **Small interface:** `record(AccountabilityEvent, RequestContext) -> AuditAcceptance` and `review(AuditCaseQuery, ReviewAuthority) -> Outcome<AuditView>`.
- **Owned state:** minimized audit events, integrity checkpoints, audit-pipeline delivery/coverage health, time uncertainty, case-scoped access, retention/hold disposition, export manifests, declared audit gaps, and derived accountability records or references for review, appeal, remedy, and audit access. The constituted bodies retain their decision rights. Product/runtime health telemetry, release state, incident case truth, continuity state, and their operating commands remain with the explicit production owners outside this product module.
- **Hidden complexity:** field minimization, protected references, tamper evidence, bidirectional reconciliation, audit clock and sink health, bounded buffering/fail-closed behavior, access separation, hold/expiry, chain of custody, redaction, provider exit, and safe correlation to external operational records without copying their authority.
- **Must not decide:** substantive correctness, claim truth, standing, identity linkage, product policy, ordinary evidence admission, graph input, recipient authorization, appeal or remedy outcome, or ambient operator access.
- **Typed outcomes:** `Accepted`, `BufferedWithinBound`, `RejectedCritical`, `GapDeclared`, `ViewProduced`, `ExportProduced`, `Denied`, or `Unavailable`.
- **Consistency promise:** a material effect requiring audit commits only after durable acceptance or an explicitly authorized bounded degraded mode. Audit coverage is reconciled against source actions; retention expiry and erased payload rules survive backup restore.
- **Interface test surface:** missing/duplicate/reordered event, tamper and clock loss, critical sink failure, field minimization, privileged access attribution, tenant/case isolation, retention/hold/restore, incomplete export disclosure, bidirectional reconciliation, separation from runtime health/release/incident ownership, and proof that audit cannot become a people-search or graph source. See [audit evidence and accountability](../operations/audit-evidence-and-accountability.md), [reliability, observability, and capacity](../operations/reliability-observability-and-capacity.md), [deployment, configuration, and change](../operations/deployment-configuration-and-change.md), and [abuse, safety, and incident response](../operations/abuse-safety-and-incident-response.md).

## Cross-module seam rules

1. A caller never writes another module's owned state through shared storage, a cache, event consumer, migration, support tool, or adapter.
2. Commands express intent; the owning module validates policy, invariants, revision, idempotency, lifecycle, and audit acceptance before its authoritative effect.
3. Events report committed facts with causation and watermarks. Consumers tolerate duplicates, delay, and ordering only within declared streams; an event does not transfer mutation authority.
4. Long-running ordinary work is authorized at acceptance and again before substantive protected reads and external effects. Revocation, lifecycle change, or stale facts can turn a queued permit into `Unavailable`; preliminary control refresh remains confined to its fixed bootstrap context.
5. Every adapter preserves the canonical semantic type. Provider quirks, transport envelopes, storage rows, crypto artifacts, and method representations do not leak across the seam as new product concepts.
6. Fakes and alternate adapters replace the real adapter at the same seam. Tests do not bypass the module interface to assert internal storage shape as the product contract.
7. The deletion test must show depth: deleting a module would force its invariants and failure behavior into multiple callers. A pass-through module is folded until the seam provides real leverage and locality.
8. Owning an authoritative record is not the same as holding the underlying decision right. A module records and enforces a claimant, subject, recipient, reviewer, appeal body, or constitutional authority's constituted act; it cannot manufacture that actor's mandate from storage control.

## Deterministic rebuild contract

Graph, projection, search, cache, analytics, and other derived adapters expose an immutable pre-run specification plus a separately immutable linked run record/result manifest sufficient to destroy and reconstruct them without changing source authority. Rebuild consumes the pre-run specification and its exact authorized snapshot; the run record emits processed watermarks, content digest or equivalent comparison evidence, generated time, and publication disposition, and reports missing dependencies explicitly. Incremental maintenance is permitted only when the same interface test surface regularly compares it with full rebuild. Neither a faster adapter nor a cryptographic commitment can redefine the expected semantic result.

## Evidence posture

- **Source-supported:** owned-domain constraints, identity and tenant cardinality, five permissions, four outputs, Common restrictions, typed refusal, claim lifecycle, projection states, audit minimization, and technology neutrality come from linked canonical cards.
- **RataHQ synthesis:** the exact thirteen-module catalog, seam placement, small interfaces, typed outcome family, consistency promises, test surfaces, and rebuild contract are reasoned conceptual architecture. They deepen the [system module map](system-context-and-module-map.md) and the [plane model](authority-state-and-computation-planes.md).
- **Untested intuition:** operation counts, latency bounds, deployment placement, storage engines, protocols, cryptographic schemes, formulas, and programming language remain untested. Later technology work may replace adapters or co-locate modules but may not weaken their interfaces.
