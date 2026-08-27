---
type: Contract
title: Control metadata bootstrap and recovery
description: A narrow, non-circular access contract resolves the control facts needed for ordinary authorization without creating a control-plane bypass.
tags:
  - architecture
  - authorization
  - information-flow
  - recovery
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Control metadata bootstrap and recovery

RataHQ cannot require an ordinary product authorization decision before reading the registry, authentication, identity, policy, label, incident, and recovery facts needed to make that decision. It therefore defines one separate, first-class **Control-metadata access** contract. This contract is not an exemption from authorization or information-flow control. It is a smaller authorization domain with fixed system purposes, owner-assigned base labels, bounded observations, independent root verification, and its own audit acceptance. It cannot read substantive evidence, graph, derivation, projection, explanation, search, or product audit content.

An ordinary product operation uses the complete [authorization and policy enforcement](authorization-and-policy-enforcement.md) and [information-flow and disclosure enforcement](information-flow-and-disclosure-enforcement.md) contracts. A preliminary control read uses the contract in this card only until the facts required for the ordinary decision have been assembled. The two decision types are distinct, typed, and impossible to substitute for one another.

## Minimal independently verified root bundle

Each runtime or recovery environment starts from one minimal **RootControlBundle** obtained through an independently governed integrity and custody path. At least two organizationally separated authorities verify its provenance, integrity, activation, expiry, monotonic epoch, and withdrawal state before it can be activated. The implementation may use signatures, hardware-backed custody, independently compared digests, or another tested mechanism; no particular cryptographic or deployment technology is required.

The bundle contains only what is necessary to validate and constrain preliminary access:

- the stable identifiers and verification rules for the registry, authentication, identity, policy/grant, recipient-assurance evidence/lifecycle, incident, label-schema, recovery-authority, and bootstrap-audit owners;
- the fixed system-purpose vocabulary and the exact object types, fields, maximum cardinality, recipient, and operation allowed for each purpose;
- the canonical schema and integrity rules for `TenantId`, `ApplicationId`, credential/session epochs, exact external-principal references, subject handles, policy and incident epochs, owner revisions, and control-read results;
- the versioned **base-label schema** and owner-to-object label-assignment rules used before policy-specific labels can be compiled;
- the allowed freshness ceilings, invalidation requirements, observable budgets, safe result categories, and recovery-mode restrictions; and
- the bundle identity, predecessor, activation and expiry bounds, independent approvals, emergency withdrawal rule, and verification evidence.

The root bundle contains no subject evidence, graph edge, trust output, projection, reusable product credential, general operator entitlement, tenant membership, or ordinary product permit. It neither proves the truth of a claim nor authorizes a product read. Failure to verify a current bundle makes the affected environment `unavailable`; an older positive bundle is not a fallback.

## Owner-assigned base labels

Each authoritative control owner assigns a **BaseControlLabel** when it writes a control record. The label is validated against the root bundle's schema and travels with the owner revision. It names the object type, owner, tenant/application scope where known, secrecy floor, integrity provenance, allowed fixed system purposes, maximum field and row exposure, retention class, freshness ceiling, and incident/recovery constraints.

The preliminary guard evaluates the fixed purpose against this owner-assigned label without first reading ordinary policy state. Current policy, incident, or jurisdiction state may only tighten the base label after those facts become available; it cannot loosen it. Missing, malformed, caller-supplied, unknown-owner, downgraded, or stale labels produce `unavailable` and quarantine the record. Relabeling is an owner transition with a new revision and invalidation, not an adapter or reader choice.

This base-label rule breaks label recursion without treating labels as authority. The root bundle constrains label form, the authoritative owner assigns the label, the control guard mediates the preliminary read, and the later ordinary flow decision compiles the complete effective label for product use.

## Control access context and outcomes

A **ControlAccessContext** contains:

- a unique request and causal identity;
- one fixed `SystemPurpose` from the table below, never caller-defined free text;
- the named internal recipient `RataHQ enforcement boundary` or, in quarantined recovery, `RataHQ recovery boundary`;
- the exact owner and resource type plus a normalized opaque lookup digest, never a range, prefix, list, or inferred selector;
- canonical `TenantId` and `ApplicationId` as soon as they have been resolved, and no invented stand-in value before then;
- actor, credential/session epoch, external-principal reference, subject handle, or explicitly subjectless resource context only at the step where that fact validly exists;
- the root-bundle identity, owner revision or minimum revision where known, required freshness, quantity and field budget, environment, and incident/recovery mode; and
- the immediately preceding control-result identities needed to prove the acyclic chain.

No substantive reliance proposition is required for a control-metadata read because the read cannot select, compute, rank, explain, or disclose product evidence. A complete proposition, named product recipient, consequence class, and applicable recipient assurance are mandatory before the first substantive evidence selection or product computation. Control metadata cannot be retained or reused as a product input merely because it was read during bootstrap.

The control guard returns exactly one of `control-permit`, `deny`, `challenge`, or `unavailable`. A `control-permit` is bound to one fixed purpose, exact resource digest, owner revision, fields, maximum rows, tenant/application scope when known, internal recipient, expiry, maximum uses, preceding result identities, obligations, and audit identity. It cannot authorize mutation, bulk access, a different control purpose, or any ordinary product operation.

## Fixed purposes and observable budgets

The following table is exhaustive. A deployment can support fewer purposes but cannot add one without a reviewed root-bundle and contract revision.

| Fixed system purpose | Valid context before the read | Maximum readable result | Observable budget and prohibition |
| --- | --- | --- | --- |
| `bootstrap.registry.resolve-application` | Subjectless; exact application credential digest, public client identifier plus verified issuer route, or already trusted internal application reference | One application record: canonical `ApplicationId`, non-null `TenantId`, lifecycle/credential epoch, allowed authentication routes, base label and owner revision | One input yields one safe status and at most one record. No listing, prefix/range query, tenant search, membership enumeration, candidate IDs, counts, or cross-tenant join. |
| `bootstrap.authentication.validate` | Subjectless until authentication succeeds; exact application/tenant from the preceding registry result and exact presented credential/session/issuer reference | One bounded authentication fact: actor/workload reference, audience, assurance, freshness, credential/session epoch and safe status | No identities, roles, claims, contacts, provider directory, credential inventory, or alternative-account hints. Invalid, unknown, expired, revoked, and wrong-tenant states share one public failure class and timing bucket unless a challenge is safe. |
| `bootstrap.identity.resolve-binding` | Exact application/tenant and authenticated actor; exact tagged issuer, namespace scope, external subject and namespace version | At most one application-scoped subject handle and binding/controller epoch, or a safe `unbound`, `conflict`, `suspended`, `provider-unavailable`, or `namespace-unsupported` status | No canonical `SubjectId` leaves the enforcement boundary; no reverse lookup, fuzzy match, link discovery, candidate list, other-application handle, binding count, or existence-distinguishing cache/timing signal. |
| `bootstrap.policy.load-authority-snapshot` | Exact application/tenant, authenticated actor, exact action/resource reference, subject handle or explicitly subjectless resource as that action permits, and exact recipient reference where applicable | Per control permit, at most one exact policy, grant, delegation, lifecycle, recipient-assurance snapshot, or incident fact with its immutable owner revision and only the decision attributes needed for one ordinary request | The policy information point may assemble those fixed records but cannot browse policy, grants, subjects, recipients, processors, or assurance evidence. No evidence body, graph/projection read, response-dependent expansion, or wildcard join; the assembled snapshot identifies every contributing owner/revision and has a fixed maximum member count. |
| `bootstrap.label.compile-control` | Exact owner/resource revisions and base labels from earlier steps; application/tenant and actor/subject context to the extent already resolved | One effective control-label set and its schema/policy/incident versions for the exact pending operation | Cannot declassify, endorse, weaken a base label, infer a product label from hidden evidence, or expose rule text through labels, errors, size, timing, or cache behavior. |
| `bootstrap.incident.read-restrictions` | Root-bundle owner identity plus exact environment and application/tenant when known; subjectless only for environment-wide restrictions | One monotonic incident epoch and the restrictions applicable to this exact chain | No incident browsing, affected-party list, investigation evidence, security-control detail, or “no incident” oracle across tenants. Only stricter controls can be contributed. |
| `recovery.verify-and-reconcile` | Isolated recovery boundary, verified current root bundle, named recovery authority, exact restore manifest/owner/partition and recovery operation | The exact control record, lifecycle disposition, revocation, erasure/tombstone, label, policy, incident, audit-acceptance, or owner revision needed by the declared recovery step | No serving, search, graph/projection computation, discretionary exploration, bulk people view, or cross-tenant result. Reads are manifest-bounded, partition-accounted, and visible only inside quarantine. |

For all purposes, the public caller receives only the eventual ordinary operation result or one safe non-enumerating bootstrap failure. It never receives control rows, internal identifiers, policy matches, label detail, cache-hit state, owner availability, candidate counts, or which preliminary step failed. Public response size, retry category, and latency class are bounded independently of protected existence. Rate, byte, row, field, and attempt budgets are fixed by the root bundle per purpose and enforced before access; exhaustion fails closed without widening the query.

## Acyclic evaluation sequence

The only valid ordinary sequence is:

1. **Verify the root.** Activate a current independently verified `RootControlBundle`, initialize the preliminary guard and bootstrap-audit acceptance path, and reject rollback or uncertain withdrawal state.
2. **Canonicalize transport context.** Parse untrusted transport input into an exact credential/application locator, request identity, network/environment facts, and fixed request-size budget without reading product or control records.
3. **Resolve registry context.** Use `bootstrap.registry.resolve-application` to obtain exactly one canonical `ApplicationId` and non-null `TenantId`; bind both into every later key, cache, audit, and decision. A miss ends in one safe public category.
4. **Validate authentication.** Use `bootstrap.authentication.validate` under that exact application/tenant. Authentication establishes bounded actor, audience, assurance, freshness, and epoch facts only.
5. **Resolve identity narrowly.** When the operation needs a subject context, use `bootstrap.identity.resolve-binding` for one exact external-principal key and return only an application-scoped handle. Operations genuinely scoped to a resource rather than a person retain an explicitly subjectless resource context; they do not invent or probe a subject.
6. **Load restrictions and authority facts.** Read the current applicable incident epoch, then a fixed-bounded set of exact policy/authority facts under separate control permits and owner-assigned base labels; assemble one snapshot that identifies every contributing owner revision. Unknown applicability, a causal gap, excess members, or freshness outside the root ceiling ends `unavailable`.
7. **Compile effective labels.** Validate each base label, apply only tightening policy/incident restrictions, and produce the labels for the exact pending ordinary request. This step cannot authorize the product operation.
8. **Constitute the ordinary request.** Bind actor, application/tenant, subject or subjectless resource, action, fields/quantity, governed purpose, named product recipient, complete reliance proposition and consequence where applicable, recipient assurance, grants/delegation, policy and lifecycle epochs, intended effect, and all preceding control-result identities.
9. **Authorize and flow-check product work.** The ordinary policy decision evaluates the complete packet. Only its current `permit`, combined with the matching effective information-flow decision, permits the exact substantive evidence selection, computation, or mutation.
10. **Bind the effect.** Before a substantive protected read that can outlive the decision or any externally observable effect, verify the owner revisions, invalidation coverage, expiry, authorization, labels, audit acceptance, and exact effect identity again. Changed material context requires a new chain; it cannot reuse the earlier positive result.

The sequence is monotonic in known context: a later stage may add or narrow facts but cannot discard `TenantId`, `ApplicationId`, actor/subject scope, owner versions, fixed purpose, restrictions, or causal identities. A caller cannot enter at a later stage with self-asserted results. Preliminary access ends before substantive work and cannot be reopened to fetch product facts.

## Cache, freshness, and invalidation

Control results may be cached only as exact, immutable, bounded results. The normalized cache key includes root-bundle identity and epoch, fixed purpose, exact resource digest, canonical tenant/application once known, actor/session/binding epochs as applicable, owner revision, base-label schema, policy and incident epochs, field/row budget, environment, and preceding result identities. Entries are never shared across tenants, applications, purposes, actors, subject handles, recovery and serving modes, or root epochs.

Every result carries the authoritative owner revision, observed time and time-quality bound, applicable invalidation position, generated time, and `valid-until`. Its lifetime is the minimum of the root ceiling, owner freshness promise, credential/session validity, binding epoch, policy/incident effective boundary, and request/effect deadline. Positive results expire at that bound and are invalidated by owner, credential, binding, policy, label, incident, application, tenant, or root changes. Negative caching is shorter and cannot reveal existence or prolong restored rights. Unknown invalidation coverage, rollback, clock anomaly, replica lag, or cache-key completeness yields `unavailable`; last-known-positive fallback is forbidden.

A cached result is evidence that one preliminary decision was made for exact inputs, not a source of control truth. The ordinary decision records every contributing owner revision and revalidates their freshness before effect. Product operations cannot use the bootstrap cache directly.

## Bootstrap audit

Every preliminary attempt and result is accepted by a dedicated **bootstrap-audit** interface named in the root bundle before the result may influence an ordinary decision. Its fixed record contains request/causal identity, fixed system purpose, internal recipient, hashed or otherwise non-reversible resource reference, canonical tenant/application once known, actor/subject-handle presence rather than unnecessary identity, owner and root versions, fields/row/byte/attempt budget, decision category, freshness/invalidation position, time quality, recovery mode, and enforcement outcome. Raw credentials, external subject values, product evidence, graph data, policy bodies, and reusable linkages are forbidden.

Bootstrap-audit writes use a fixed schema and append authority rooted directly in the verified bundle; they do not require reading the product audit corpus or obtaining an ordinary product permit. Reading, exporting, correlating, or retaining those records remains governed by the ordinary case-bounded audit contract. Audit acceptance failure returns `unavailable`, except that a root-bundle-defined durable local acceptance path may buffer the same fixed record for a strictly bounded interval; it cannot omit fields, permit product effects after its deadline, or become an operator-readable bypass. Reconciliation is mandatory before the next permitted effect.

## Cold restore and traffic reopening

Cold restore runs inside an isolated quarantine with all product ingress, egress, delivery, derivation publication, search, support access, and ordinary operator access fenced. Recovery access is not a superuser mode: every read is bound to `recovery.verify-and-reconcile`, a named recovery authority, an exact signed or equivalently controlled restore manifest, one owner/partition, a field/cardinality budget, a bootstrap-audit record, and the current root bundle.

Recovery proceeds in this order:

1. fence all prior writers and serving paths; establish a new recovery epoch and verify time quality;
2. retrieve the minimal root bundle through independent custody, verify its current approvals, integrity, predecessor/epoch, expiry, withdrawal state, owner identities, base-label schema, and bootstrap-audit interface; stop if any check is uncertain;
3. initialize only the preliminary guard and bootstrap-audit acceptance path, then admit backup material as untrusted quarantined bytes under exact restore manifests;
4. restore authoritative owners and their revisions, uniqueness records, idempotency results, causal records, outboxes, lifecycle dispositions, and owner-assigned base labels without treating any backup, cache, replica, graph, projection, search index, or audit view as source truth; substantive evidence payload may be transferred only as opaque owner-bound quarantined material whose envelope and integrity are checked, and cannot be decrypted, selected, interpreted, or computed upon through the recovery purpose;
5. reconcile the registry, credentials/sessions, identity bindings, policy/grants/delegations, recipient assurance, incident state, claims/lifecycle, revocations, disputes, corrections, source loss, erasure/exit dispositions, tombstones, and label transitions against all protected post-backup recovery evidence; an absent later record never licenses the older positive state;
6. validate singular ownership, canonical tenant/application cardinality, exact binding uniqueness, root and label-schema compatibility, policy precedence, causal gaps, and non-resurrection; quarantine every unresolved owner scope;
7. build one immutable **EnforcementSnapshot** containing the verified root identity, control-owner revisions, credential/session and binding epochs, policy/grant/recipient-assurance versions, incident epoch, label-schema version, reconciliation watermark, unresolved scopes, generation time, expiry, and validation evidence;
8. enable ordinary authorization and information-flow checks against that snapshot, rebuild and validate derived generations from authorized authoritative cuts, and reconcile pending external effects and notices without assuming acknowledgement; and
9. reopen product traffic only for scopes whose snapshot is current, complete, audit-accepted, non-quarantined, and able to revalidate before effect. Any unresolved scope remains `unavailable` even if availability objectives are missed.

The enforcement snapshot is a versioned control input, not a new authoritative owner. Any contributing owner transition invalidates it. Recovery cannot broaden fixed purposes, suppress audit, expose quarantined content, use a stale positive policy, or reopen traffic merely because bytes were restored.

## Required production evidence

- A machine-readable inventory proving that only the seven fixed purposes can reach only their named owners, object types, fields, cardinalities, recipients, and modes, with no route to evidence, graph, derivation, projection, explanation, search, or product audit content.
- Model/property tests for every sequence prefix and illegal stage jump; subjectless/resource transitions; exact tenant/application binding; external-principal non-enumeration; base-label assignment and tightening; cache-key isolation; stale roots, owners, policies and invalidations; and effect-time revalidation.
- Differential tests proving that unknown, wrong-tenant, unbound, suspended, revoked, absent, and unauthorized protected resources fit the same public size, status, retry, and latency budgets and cannot be distinguished through caches, rate limits, pagination, counts, or failure placement.
- Fault-injection tests for bootstrap-audit loss, owner outage, bundle rollback/expiry/withdrawal, policy and label compilation gaps, credential revocation races, cache invalidation loss, clock anomaly, and changed context between authorization and effect.
- A cold-restore exercise starting only with quarantined backup material and independently held root evidence, proving root verification, owner restoration, lifecycle reconciliation, enforcement-snapshot construction, non-resurrection, derived rebuild, and scope-by-scope traffic reopening.

## Release-blocking failures

Release is blocked by a generic control-plane role; caller-chosen system purpose; wildcard, list, prefix, reverse, fuzzy, or cross-tenant preliminary query; missing canonical tenant/application after registry resolution; self-assigned or downgraded base label; unverified/stale root bundle; product data reachable through a control purpose; unaudited control result; control rows exposed to the caller; cache or timing enumeration; subjectless use where a subject is already known and required; a substantive read before the complete ordinary request; stale-positive fallback; recovery outside quarantine; restore from backup without later lifecycle reconciliation; or traffic reopened without a current validated enforcement snapshot.

## Technology-selection boundary

This contract selects the control objects, authority, access purposes, cardinality and observability budgets, label ownership, sequence, outcomes, freshness, audit evidence, and recovery proof obligations. It does not select a policy language, identity protocol, key scheme, signature system, database, cache, queue, service boundary, process topology, recovery product, cloud, blockchain, or programming language. Logical co-location is permitted only when the same typed decisions and negative-path tests prove that no direct-storage or operator bypass exists.
