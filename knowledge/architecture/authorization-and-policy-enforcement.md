---
type: Contract
title: Authorization and policy enforcement
description: Every protected operation is denied by default and decided from explicit actor, subject, purpose, resource, delegation, assurance, and versioned policy context.
tags:
  - architecture
  - authorization
  - policy
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Authorization and policy enforcement

RataHQ is **deny by default**. Authentication supplies bounded facts; it is not a permit. Every ordinary product read, mutation, identity transition, evidence admission, graph inclusion, derivation, search, bulk job, export, disclosure, delivery, administrative action, and audit access crosses an ordinary authorization decision point before work and again before any externally visible effect when material dependencies may have changed. The small set of reads required to construct that decision crosses the distinct, deny-by-default [control metadata bootstrap and recovery](control-metadata-bootstrap-and-recovery.md) contract; it is mediated access, not an implicit permit or control-plane exception.

## Decision architecture

- A **policy administration point** accepts only authorized, reviewed, versioned policy changes and retains lineage, effective time, migration, rollback, tests, and approvals.
- A **policy information point** supplies authoritative actor, subject, application/tenant, resource, purpose, proposition, recipient, assurance, delegation, lifecycle, classification, risk, and incident facts with freshness metadata. Before an ordinary decision exists, it can obtain only the exact control fields admitted by a fixed control-metadata purpose and base label; it cannot browse its sources.
- A **policy decision point** evaluates a complete request against an immutable policy-set version and returns one typed result.
- A **policy enforcement point** mediates the operation, binds the result to exact inputs, enforces obligations and filters, and prevents bypass through alternate APIs, jobs, caches, search, exports, support tools, or direct storage access.

The same Authority, policy, and grants module owns one separate non-product root transition/genesis seam. A charter-constituted Root Release Authority approves semantics; Root Custodians hold proposal carriers; Activation Verifiers check activation; the module alone records proposal, activation, predecessor/epoch, withdrawal/fence, invalidation, and genesis state. `RootTransitionContext` cannot be substituted for `RequestContext` or `ControlAccessContext`. Its epoch-one `GenesisCapability` can stage only the exact first management tenant/application, authentication route, minimum deny-by-default policies, owner/base-label records, and bootstrap-audit acceptance, and is irreversibly revoked at handoff. This is an initialization of ordinary enforcement, not a policy exception, administrator permit, or fourteenth product-data module.

These are logical roles and may share a deployable while preserving independent contracts and tests. The policy engine cannot become the source of truth for identities, claims, grants, recipient assurance, or lifecycle state.

Authorization is necessary but not sufficient for protected computation or release. The independently testable [information-flow and disclosure enforcement](information-flow-and-disclosure-enforcement.md) seam composes the permit with secrecy/integrity labels, destination and transformation constraints, declassification or endorsement authority, and the exact proposed effect. Neither decision may stand in for the other, and both fail closed when their material context is missing or stale.

## Preliminary control-metadata decision

An ordinary policy decision cannot be required to authorize reads of the facts needed to construct itself. The separate `Control-metadata access` decision permits only seven fixed internal purposes: exact registry resolution, authentication validation, narrow identity-binding resolution, one policy/authority snapshot, control-label compilation, incident restriction lookup, and quarantined recovery reconciliation. Each request is bound to the verified root bundle, named enforcement or recovery boundary, exact owner/resource digest, owner-assigned base label, immutable fields/cardinality/observable budget, freshness, bootstrap-audit identity, and canonical tenant/application immediately after registry resolution.

The preliminary result is `control-permit`, `deny`, `challenge`, or `unavailable`. A `control-permit` is unusable at an ordinary enforcement point and cannot authorize mutation or reach evidence, graph, derivation, projection, explanation, search, product audit, bulk/list, reverse, fuzzy, or cross-tenant data. The independently typed root/genesis capability is equally unusable there and cannot inspect any product resource. Subjectless access is limited to exact application/authentication or intrinsically subjectless resource resolution; it ends when the applicable current `ApplicationMembershipHandle` or recipient-scoped subject/alias reference is known and required. Public errors, result size, retries, cache behavior, and latency do not disclose existence, candidates, owner state, or the failing step.

No substantive reliance proposition is needed for these control reads. The fixed system purpose and internal recipient replace it only for the preliminary access. The complete governed purpose, named product recipient, proposition, consequence, recipient assurance, fields/quantity, intended effect, and contributing control-result identities are required before the ordinary policy decision can permit the first substantive evidence selection or product computation.

## Decision request and result

Every ordinary decision request names:

- authenticated actor, actor kind, `ApplicationId`, its canonical non-null `TenantId` (including a registry-created singleton tenant for a standalone application), session/credential epoch, root issuance/revalidation epoch and compatibility-decision identity where required, assurance, and freshness;
- canonical human `SubjectId`, application membership/alias where required, or explicitly subjectless resource, without exposing unrelated memberships or identity links;
- action, canonical resource type and instance/version, requested fields, query scope, and quantity;
- declared purpose, relying party/recipient, reliance proposition and consequence class where applicable;
- community mandate, evidence authority, disclosure grant, delegation chain, and recipient assurance references as applicable;
- constitutional, platform, tenant/application, subject, community, recipient, incident, and data-jurisdiction policy versions;
- network, time, environment, risk and dependency freshness facts needed by those policies; and
- unique decision/request identity and causation for audit and effect binding.

Omitted required context is not a wildcard. The result is one of:

- `permit`, with exact action/resource/field/row scope, purpose, audience, expiry, maximum uses, obligations, filters, policy versions, and decision identity;
- `deny`, with stable reason category and safe explanation;
- `challenge`, with the additional authentication or confirmation required before a new decision; or
- `unavailable`, when policy, facts, revocation, assurance, lineage, or enforcement cannot be established within its bound.

Permit is not transferable to a different operation, subject, resource version, recipient, purpose, application, tenant, session, or batch item. Policy inputs, cache keys, audits, events, and migrations use the registry's same tenant identity; no enforcement point invents a separate absent-tenant convention. A decision does not establish claim truth or model usefulness.

## Policy composition and precedence

Authorization is the conjunction of applicable constitutional limits, categorical prohibitions, platform safety controls, identity/binding state, tenant and application restrictions, community mandate, evidence authority, subject grant, reliance proposition, recipient assurance, data governance, and active incident controls. Lower authority may narrow but cannot widen higher authority. The strictest applicable consequence, assurance, purpose, retention, field, population, and onward-use restriction controls.

Conflicting policy, unknown applicability, missing version, stale required fact, or unsupported obligation produces `unavailable`, not a guessed precedence. Policy migration specifies how in-flight requests, queued jobs, cached results, existing sessions, grants, subscriptions, and delivered projections behave at the effective boundary.

## Delegation and revocation

Delegation is an explicit, signed or equivalently authenticated grant from an authorized principal to a named delegate. It is bounded by application/tenant, subject/resource, actions, fields, purpose, recipient, consequence ceiling, environment, use count, time, and re-delegation rule. A delegate cannot expand or combine grants, change purpose, substitute a recipient, evade separation of duties, or make authority durable by issuing a longer child grant. The complete delegation chain is evaluated and audited.

Revocation targets a grant, delegation subtree, role, credential/session epoch, binding, application, recipient, policy version, or incident scope. It is authoritative immediately and reaches all enforcement points, caches, queues, derivations, exports, subscriptions, and delivery workers within a declared measured bound. Work not yet externally committed is reauthorized. Already delivered information follows notice, restriction, deletion, accountability, and remedy rather than a false promise of remote forgetting.

## Cache and distributed enforcement

Only complete decisions with immutable input references may be cached. The cache key includes actor, application/tenant, subject, action, resource/version, fields/query, purpose, recipient/proposition, assurance/session epoch, session root issuance/revalidation epoch and compatibility-decision identity, delegation chain, policy set, relevant lifecycle epochs, and environment. Positive decisions use short, risk-bounded expiry and event-driven invalidation; negative caching must not prolong restored rights or leak existence. Caching is forbidden where required revocation or consent freshness cannot be met.

Preliminary control caching follows its narrower contract: exact keys additionally bind the root bundle, fixed system purpose, owner/resource digest and revision, base-label schema, incident/invalidation position, budgets, recovery/serving mode, and every preceding control-result identity. It never shares entries across a tenant, application, purpose, actor, `ApplicationMembershipHandle` or recipient-scoped subject/alias reference, root epoch, or mode. Its maximum life is the minimum contributing freshness bound; rollback, cache-key doubt, invalidation uncertainty, or a changed predecessor makes it unavailable rather than reusable.

Root activation, withdrawal, emergency fencing, expiry, verifier-set change, or genesis handoff advances the root invalidation watermark. Every preliminary permit/cache, ordinary cached decision, and enforcement snapshot bound to the displaced epoch is unusable before further substantive work. Every established session must also reach the authentication module's exact current-root disposition within that transition's measured propagation bound: explicit compatible revalidation, challenge, or revocation; withdrawal, fence, or expiry without an active successor revokes the affected session families. Authorization accepts only an `AuthenticationFact` naming the current root revalidation epoch and compatibility decision where required. An older root or unchanged session cannot be a fallback; rollback semantics require a fully approved higher epoch. Verifier loss cannot lower a threshold, and uncertain withdrawal, predecessor state, session disposition, or propagation coverage fences the environment.

A cache miss, policy service outage, replica lag beyond the bound, invalidation uncertainty, clock anomaly, or partial decision yields `unavailable`. Local fallback policy may only deny or support a preregistered strictly narrower low-risk mode. It never reuses the last positive decision for consequential disclosure or mutation.

Long-running and asynchronous product work is authorized at acceptance and reauthorized before each substantive protected read and effect. Any preliminary control refresh uses its own fixed-purpose decision and must produce a new complete ordinary decision when material context changes. Batch authorization is per item unless one decision proves identical scope; denied or unavailable items remain explicit and cannot be omitted from a claimed-complete result.

## Purpose and noninterference enforcement

Purpose is a governed identifier linked to allowed operations, fields, recipients, retention, derivations, and prohibitions; free text does not authorize use. A new purpose, recipient, decision, audience, or consequence creates a new evaluation. Application access to one human through its scoped membership/handle never enables reverse lookup, directory enumeration, graph-neighbor inspection, hidden-link probing, or another application's handle.

Common-view and recipient-specific outputs obey the noninterference and design-lineage rules in the [edge application contract](../trust/edge-application-contract.md). Authorization cannot make a prohibited derivation legitimate. A policy that permits reading source data does not automatically permit graph use, rating, model training, export, or disclosure.

## Explanation and audit

Every ordinary result retains the decision identity, evaluated policy and fact versions, rule identifiers, inputs by protected reference/digest, obligations, reason category, decision time, expiry, enforcement outcome, and override/break-glass lineage. That record supplies exact protected reason material to the [contextual explanation module](contextual-explanation-contract.md), which owns recipient- and purpose-specific explanation artifacts. Subject- and operator-facing views state what was requested, which authority was missing or controlling, what can be corrected or contested, and which details are withheld to protect others. They must not leak hidden identities, security controls, sealed evidence, or another tenant's existence.

Every preliminary attempt must instead be accepted by the fixed-schema bootstrap-audit path named in the verified root bundle before its result can influence the ordinary decision. That record contains fixed purpose, internal recipient, non-reversible resource reference, tenant/application when known, owner/root/label versions, budget, freshness/invalidation position, result, and enforcement outcome, but no raw credential, external subject, product evidence, or policy body. Product access to those audit records still requires an ordinary case-bounded authorization; bootstrap logging never creates ambient audit access.

Audit is tamper-evident, time-synchronized, privacy-bounded, access-controlled, retention-governed, and exportable for an authorized review. Policy authors cannot erase adverse decisions. Audit failure blocks consequential effects unless a constitutionally approved, narrowly scoped emergency procedure explicitly defines safe operation, independent approval, durable local evidence, notice, expiry, and reconciliation.

## Administrative and emergency access

Administrative access uses named human or workload identities, phishing-resistant authentication, just-in-time minimal role, purpose, ticket/incident reference, approval, time bound, and monitored session. Break-glass access is never a generic superuser bypass: it is restricted to preregistered safety/availability actions, cannot silently disclose passports or modify trust outputs, triggers independent notification and review, and expires automatically.

Root emergency authority is narrower still: the separately constituted emergency-fence path can only suspend, narrow, or fence a root epoch and affected traffic. It cannot activate a replacement, perform or reopen genesis, lower quorum, create a management identity, extend expiry, read evidence, or issue an ordinary permit. Root release approval, artifact ownership, custody, activation verification, genesis operation, ordinary administration, and review are separately attributable.

## Required production evidence

- A machine-readable action/resource/purpose matrix demonstrating an enforcement point for every API, worker, batch, export, search, projection, webhook, administration, and direct-data path.
- Policy unit, property, mutation, differential, and integration tests for precedence, missing facts, field/row filtering, delegation narrowing, revocation races, cache keys/invalidation, bulk partial results, and fail-closed outages.
- Bootstrap sequence and negative-path tests proving fixed-purpose exhaustion, exact application/tenant propagation, permitted subjectless transitions, owner-assigned base labels, row/field/observable budgets, non-enumeration, cache isolation, audit acceptance, and rejection of every attempt to reuse a control permit for product access.
- Root/genesis tests proving separate approval/ownership/custody/verification, exact proposal-quorum-predecessor-epoch activation, one bounded empty-install policy cut, concurrent/interrupted attempt safety, irreversible ordinary handoff, withdrawal/emergency fence, cache invalidation, restore, verifier-loss refusal, rollback refusal, and zero persistent or product capability.
- Measured revocation and policy-propagation bounds under normal load, partitions, clock skew, rollback, queue backlog, restore, and regional failover.
- Explanation tests for actionability, consistency, localization/accessibility, and non-disclosure of hidden identities or cross-tenant state.
- Periodic access, role, service-account, orphaned-grant, separation-of-duties, and break-glass review evidence tied to deployed policy versions.

## Release-blocking failures

Release is blocked by an unmediated path; a generic control-plane exception; an unowned root artifact/transition; combined root approval, custody, activation, and operation; an initializer or genesis capability usable after handoff; root rollback or quorum reduction on verifier loss; a preliminary purpose, query, field, row, recipient, subjectless context, or observable outside the fixed control contract; implicit permit from authentication, tenant membership, payment, record ownership, root custody, or activation verification; missing actor/subject/purpose/resource context at the stage where it is required; substantive evidence selection before a complete ordinary request; policy without immutable version and tests; delegation expansion; revocation outside its bound; incomplete cache key; stale positive failover; per-batch silent omission; explanation that leaks protected state; unaudited control or administration; or a permit that cannot be tied to the exact external effect.

## Technology-selection boundary

This contract does not choose RBAC, ABAC, relationship-based access control, a policy language/engine, token format, sidecar, gateway, cache, database policy, or service topology. Multiple mechanisms may compose only behind one testable decision contract. No product can replace the constitutional allocation of authority or turn cached authorization into evidence truth.

## Standards used as mechanism references

- [NIST SP 800-162, Guide to Attribute Based Access Control](https://csrc.nist.gov/pubs/sp/800/162/upd2/final) supplies useful terminology for subject, object, operation, environment and policy information; it does not select RataHQ's authority hierarchy.
- [RFC 9457, Problem Details for HTTP APIs](https://www.rfc-editor.org/rfc/rfc9457.html) can carry stable safe denial/challenge/unavailable categories, but protected details still require minimization.
