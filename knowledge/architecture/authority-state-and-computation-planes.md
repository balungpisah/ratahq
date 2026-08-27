---
type: Model
title: Authority, state, and computation planes
description: Five logical planes preserve singular authority, governed source state, rebuildable derivation, purpose-bound disclosure, and privacy-bounded accountability.
tags:
  - architecture
  - authority
  - data-flow
  - computation
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Authority, state, and computation planes

The planes are logical responsibility groupings. They clarify legal information flow and forbidden reverse flow; they do not imply a process, microservice, network zone, repository, programming language, database, graph engine, blockchain, queue, or deployment topology. A deployable may contain several planes so long as module ownership, interface enforcement, causal context, least privilege, and independent verification survive.

## Authority plane

The **Authority plane** decides whether an action may exist and under which exact conditions. It resolves the constitutional mandate, registered application and canonical tenant, authenticated actor and assurance, subject control, community or claimant authority, bounded reliance proposition, recipient and assurance package, five permission classes, grants and delegation, policy versions, purpose, consequence, incident restrictions, and terminal refusal.

It owns no identity, claim, graph, or projection content. Its policy and grant records are authoritative only for authority decisions; storing a charter, appointment, mandate, proposition, or grant does not legitimate it. Legitimacy still terminates in the affected constituency, ratified charter, separated decision rights, and applicable subject/source authority. Authentication facts are inputs, never permits. Lower authority may narrow but cannot widen constitutional or affected-person constraints. Every decision returns `permit`, `deny`, `challenge`, or `unavailable`, bound to exact actor, `TenantId`, `ApplicationId`, subject or subjectless resource, action, purpose, recipient, proposition, fields, quantity, assurance, policy set, lifecycle epochs, expiry, obligations, and decision identity.

## Authoritative state plane

The **Authoritative state plane** records governed source facts through singular owners:

- the registry owns tenant and application identity, membership, capabilities, credentials by reference, configuration, and lifecycle;
- identity owns `SubjectId`, exact external-principal bindings, application-scoped handles, control grants, conflicts, and identity lifecycle;
- policy and grants own immutable versions and records of delegation, revocation, proposition approval, recipient assurance, and constitutional decisions without owning the human or institutional decision right that produced them;
- evidence and lifecycle own claims, provenance, authority and consent references, claim versions, disputes, corrections, revocations, erasure dispositions, dependency relations, and source watermarks.

Strong consistency applies at the owning aggregate and uniqueness seam; no global ordering is implied. Causal history retains operation/event identity, authoritative revision, actor and authority, occurred/effective/accepted/recorded times where distinct, causation, disposition, and dependency consequences. Payload retention remains purpose- and authority-bounded: erasure may remove content and preserve only the minimum non-reusable tombstone. A search index, replica, graph, projection, audit view, backup, or delivery receipt cannot acquire mutation authority by possession.

## Derivation plane

The **Derivation plane** constructs eligible typed graph snapshots and the four separately named trust outputs from an authorized source watermark. A derivation manifest pins the proposition; recipient roots where permitted; exact eligible claim and edge versions; lifecycle exclusions; identity-link scope; policy, vocabulary, mapping and anchor versions; Common-independence lineage where required; method/code artifacts and parameters; randomness seed; schema; uncertainty method; evaluator/reviewer lineage; and invalidation rules.

Graph and method implementations are replaceable. Incremental graph or output maintenance is an optimization. A deterministic full rebuild from the manifest and authoritative sources is the correctness oracle; replay of a historical manifest is distinct from rebuilding current state. A mismatch beyond the declared deterministic tolerance yields `diverged` or `unavailable`, quarantines the version, and never writes an inferred correction back to source state.

Derived state carries source watermark, processed watermark, gaps, generated time, completeness, staleness, lifecycle status, policy/schema/method versions, uncertainty, and supported consequence classes. It may be eventually consistent, but it cannot hide that fact.

## Projection and disclosure plane

The **Projection and disclosure plane** selects, minimizes, explains, packages, delivers, refreshes, restricts, invalidates, and deletes an authorized projection for one named recipient and proposition. It reauthorizes before externally visible effect, enforces field and row filters before pagination or counting, applies recipient assurance and noninterference, and emits a projection lifecycle result: `generated`, `delivered`, `acknowledged`, `failed-notice`, `stale`, `invalidated`, `refreshed`, `deleted`, or a safe refusal.

This plane may combine authorized source views and derived outputs without fusing their meanings. Common standing, recipient-relative trust, evidence sufficiency, and bounded substantive assessment remain independently labeled. A projection is not a new claim, a passport is not a ledger, and a rating is not a fifth interpretation. Delivery authority neither creates derivation authority nor changes source meaning.

## Accountability plane

The **Accountability plane** records privacy-bounded evidence that authority was exercised and effects occurred: decision identity, actor/workload, protected resource reference, tenant/application, purpose, policy and material system versions, causation, result, lifecycle status, time quality, integrity state, delivery/notice, review, appeal, remedy, and known gaps. Audit capture occurs at each material enforcement point and is independently reconciled with authoritative events in both directions.

Audit is tamper-evident rather than assumed tamper-proof, and it does not prove substantive correctness. Sensitive payloads, secrets, reusable credentials, hidden links, evidence bodies, and graph neighborhoods stay out by default. Audit queries require their own authority, case, purpose, retention, and audit trail; the plane never becomes a second trust ledger, passport, people directory, graph input, or ambient operator view.

## Legal flows

| From | To | Legal flow | Required guard |
| --- | --- | --- | --- |
| Authority plane | Authoritative state plane | An exact permit or governed policy transition authorizes one command. | Bind decision identity, policy version, actor, tenant/application, purpose, resource/version, obligations, and expiry; recheck material freshness before commit. |
| Authoritative state plane | Authority plane | Minimal authoritative facts and freshness support a decision. | Supply by protected reference and classification; possession of a fact grants no permission. |
| Authoritative state plane | Derivation plane | An authorized snapshot supplies eligible source versions and lifecycle state. | Pin source watermark, proposition, five permissions, policy/vocabulary/mapping/anchor versions, and protected-input exclusions. |
| Authority plane | Derivation plane | Derivation authority fixes proposition, recipient roots, input universe, consequence, method eligibility, and obligations. | Missing, stale, conflicting, prohibited, or Common-contaminated authority makes the run unavailable. |
| Authoritative state and Derivation planes | Projection and disclosure plane | Authorized source views and typed derived outputs become one minimized package. | Reauthorize disclosure and explanation; preserve output labels, uncertainty, watermarks, lifecycle, and recipient duties. |
| Projection and disclosure plane | Authoritative state plane | Delivery receipts, subject actions, recipient acknowledgements, disputes, and erasure requests enter as new governed commands. | Record only the actor's authoritative act and causation; never convert observed response or derived value into claim truth. |
| Any plane | Accountability plane | A material attempt, decision, effect, failure, or lifecycle transition emits bounded audit evidence. | Minimize content, preserve causal linkage and time quality, and fail closed or enter only an approved bounded degraded mode if required evidence cannot be accepted. |
| Accountability plane | Authorized reviewer or remedy command | A case-bounded view supports review, appeal, correction, restriction, or remedy. | Review access is independently authorized; any mutation returns through the owning module's command interface. |

## Forbidden reverse flows

The following flows are forbidden even when co-location or direct storage access would make them convenient:

1. **Derivation to source truth:** a score, path, graph edge, inference, model label, or anomaly cannot mutate a claim, `SubjectId`, binding, grant, application, tenant, or lifecycle fact.
2. **Projection to authority:** delivery, recipient acceptance, screenshot, rating, search click, or downstream decision cannot expand purpose, disclosure, evidence, governance, or recipient authority.
3. **Authentication or credential to authorization:** a valid login, OAuth/OIDC fact, passkey, institutional credential, tenant role, or payment record cannot manufacture a permit, personhood, claim truth, standing, or governance power.
4. **Search, cache, replica, backup, analytics, or audit to source truth:** derived or copied records cannot win conflicts, establish uniqueness, resurrect revoked state, or silently repair an authoritative owner.
5. **Policy engine to foreign state:** a policy decision cannot write identity, claim, recipient, or lifecycle facts; it may authorize a separately validated command only.
6. **Protected input to observable output:** unauthorized material cannot change value, band, confidence, eligibility, availability, comparison membership, explanation, error form, timing class, refresh behavior, or downstream action outside the separately governed Restricted process.
7. **Common to consequential selection:** Common values, ranks, cohorts, anchors, tuned artifacts, comparisons, or exposed human judgment cannot flow into the runtime or design-selection lineage of an overlapping `material-controlled` or `high-consequence` derivation.
8. **Audit access to product use:** privileged investigation evidence cannot become graph input, model feature, passport material, product analytics, or a recipient-visible suspicion without separate ordinary admission and all later permissions.

## Ingest-to-reaction journey

1. **Register and authenticate.** The registry resolves one `ApplicationId` and its canonical non-null `TenantId`; an authentication adapter supplies bounded actor, audience, assurance, freshness, and credential/session epoch facts. Neither step admits evidence.
2. **Resolve context.** Identity resolves the exact provider issuer, tagged namespace scope, subject, and namespace version to one authorized application-scoped handle or returns `unbound`, `conflict`, `suspended`, `provider-unavailable`, or `namespace-unsupported`. The canonical `SubjectId` is not exposed to the application.
3. **Constitute the request.** The caller supplies a complete purpose and bounded reliance proposition, named recipient where applicable, consequence class inputs, requested action/fields, and expected authoritative revision. Missing proposition or recipient context cannot be filled after computation.
4. **Authorize.** The Authority plane evaluates actor, subject, `TenantId`, `ApplicationId`, resource, purpose, recipient, proposition, assurance, grant/delegation, five permissions, policy versions, lifecycle epochs, and incident state. A safe refusal ends the ordinary flow without adverse inference.
5. **Ingest.** Evidence and lifecycle validate claimant authority, provenance, attribution, consent, schema, vocabulary, idempotency, causal preconditions, and retention basis. Acceptance atomically records the operation result, authoritative revision, causation, lifecycle context, and source watermark; rejection remains typed and durable.
6. **Derive.** An authorized manifest selects eligible versions at a declared watermark, preserves semantic and lineage context, applies Common restrictions and protected-input noninterference, and returns one or more of the four separately labeled outputs or `unavailable`. Incremental state is checked against deterministic rebuild evidence.
7. **Project and deliver.** Projection rechecks purpose, policy, recipient assurance, authorization, freshness, lifecycle, and disclosure/explanation scope; minimizes the package; records delivery causation; and exposes source and processed watermarks plus limitations. Partial, stale, or invalidated state is never labeled current or complete.
8. **React.** Correction, dispute, withdrawal, revocation, expiry, source loss, link change, consent or policy change, erasure, exit, method withdrawal, Common-lineage failure, recipient breach, delivery failure, or audit gap follows causal dependencies. Owners transition authoritative state; derived/search views invalidate and rebuild; projections restrict, refresh, delete, or issue notices; accountability records result and remedy without retaining prohibited payloads.

Every step preserves the same canonical tenant/application context, exact identity namespace scope, actor and authority, subject context where applicable, purpose, policy version, causation/correlation, data classification, and lifecycle status. Source and processed watermarks and derivation lineage are added at the first step where they exist and then remain bound through downstream use. Omission of context required at that step produces a typed refusal or quarantine rather than an inferred default.

## Rebuild and failure invariants

- Destroying every graph, projection, search index, cache, and analytics store must not destroy authoritative meaning.
- A fresh implementation can reconstruct an eligible view from governed authoritative state plus pinned artifacts, or it must state exactly which dependency makes the result unavailable.
- Restore cannot resurrect expired credentials, revoked grants, suspended bindings, erased payloads, exited participation, withdrawn methods, or invalidated projections.
- Incremental state and deterministic rebuild are compared at a declared semantic and numeric tolerance; mismatch preserves both evidence sets for review and blocks consequential use.
- A derived outage may delay an output but cannot corrupt source admission. An authority, audit, or source-integrity outage fails closed for the affected effect.

## Evidence posture

- **Source-supported:** the five permissions, tenant/application and `SubjectId` cardinality, bounded reliance fields, Common restrictions, four outputs, claim lifecycle, noninterference, erasure outcomes, and audit minimization are inherited from linked canonical cards.
- **RataHQ synthesis:** the five-plane arrangement, legal-flow table, forbidden reverse-flow list, journey, and rebuild oracle are reasoned architecture choices. They coordinate the sibling [system map](system-context-and-module-map.md), [authorization contract](authorization-and-policy-enforcement.md), [ledger runtime](ledger-graph-and-projection-runtime.md), and [module catalog](module-interface-catalog.md).
- **Untested intuition:** physical placement, throughput, latency, queueing, replication, storage, cryptography, and programming-language fitness remain untested until later representative implementation evidence.
