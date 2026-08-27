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

RataHQ is **deny by default**. Authentication supplies bounded facts; it is not a permit. Every read, mutation, identity transition, evidence admission, graph inclusion, derivation, search, bulk job, export, disclosure, delivery, administrative action, and audit access crosses an authorization decision point before work and again before any externally visible effect when material dependencies may have changed.

## Decision architecture

- A **policy administration point** accepts only authorized, reviewed, versioned policy changes and retains lineage, effective time, migration, rollback, tests, and approvals.
- A **policy information point** supplies authoritative actor, subject, application/tenant, resource, purpose, proposition, recipient, assurance, delegation, lifecycle, classification, risk, and incident facts with freshness metadata.
- A **policy decision point** evaluates a complete request against an immutable policy-set version and returns one typed result.
- A **policy enforcement point** mediates the operation, binds the result to exact inputs, enforces obligations and filters, and prevents bypass through alternate APIs, jobs, caches, search, exports, support tools, or direct storage access.

These are logical roles and may share a deployable while preserving independent contracts and tests. The policy engine cannot become the source of truth for identities, claims, grants, recipient assurance, or lifecycle state.

Authorization is necessary but not sufficient for protected computation or release. The independently testable [information-flow and disclosure enforcement](information-flow-and-disclosure-enforcement.md) seam composes the permit with secrecy/integrity labels, destination and transformation constraints, declassification or endorsement authority, and the exact proposed effect. Neither decision may stand in for the other, and both fail closed when their material context is missing or stale.

## Decision request and result

Every request names:

- authenticated actor, actor kind, `ApplicationId`, its canonical non-null `TenantId` (including a registry-created singleton tenant for a standalone application), session/credential epoch, assurance, and freshness;
- subject identity context or explicitly subjectless resource, without exposing unrelated identity links;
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

Only complete decisions with immutable input references may be cached. The cache key includes actor, application/tenant, subject, action, resource/version, fields/query, purpose, recipient/proposition, assurance/session epoch, delegation chain, policy set, relevant lifecycle epochs, and environment. Positive decisions use short, risk-bounded expiry and event-driven invalidation; negative caching must not prolong restored rights or leak existence. Caching is forbidden where required revocation or consent freshness cannot be met.

A cache miss, policy service outage, replica lag beyond the bound, invalidation uncertainty, clock anomaly, or partial decision yields `unavailable`. Local fallback policy may only deny or support a preregistered strictly narrower low-risk mode. It never reuses the last positive decision for consequential disclosure or mutation.

Long-running and asynchronous work is authorized at acceptance and reauthorized before each protected read and effect. Batch authorization is per item unless one decision proves identical scope; denied or unavailable items remain explicit and cannot be omitted from a claimed-complete result.

## Purpose and noninterference enforcement

Purpose is a governed identifier linked to allowed operations, fields, recipients, retention, derivations, and prohibitions; free text does not authorize use. A new purpose, recipient, decision, audience, or consequence creates a new evaluation. Application access to one identity context never enables reverse lookup, directory enumeration, graph-neighbor inspection, hidden-link probing, or another application's handle.

Common-view and recipient-specific outputs obey the noninterference and design-lineage rules in the [edge application contract](../trust/edge-application-contract.md). Authorization cannot make a prohibited derivation legitimate. A policy that permits reading source data does not automatically permit graph use, rating, model training, export, or disclosure.

## Explanation and audit

Every result retains the decision identity, evaluated policy and fact versions, rule identifiers, inputs by protected reference/digest, obligations, reason category, decision time, expiry, enforcement outcome, and override/break-glass lineage. That record supplies exact protected reason material to the [contextual explanation module](contextual-explanation-contract.md), which owns recipient- and purpose-specific explanation artifacts. Subject- and operator-facing views state what was requested, which authority was missing or controlling, what can be corrected or contested, and which details are withheld to protect others. They must not leak hidden identities, security controls, sealed evidence, or another tenant's existence.

Audit is tamper-evident, time-synchronized, privacy-bounded, access-controlled, retention-governed, and exportable for an authorized review. Policy authors cannot erase adverse decisions. Audit failure blocks consequential effects unless a constitutionally approved, narrowly scoped emergency procedure explicitly defines safe operation, independent approval, durable local evidence, notice, expiry, and reconciliation.

## Administrative and emergency access

Administrative access uses named human or workload identities, phishing-resistant authentication, just-in-time minimal role, purpose, ticket/incident reference, approval, time bound, and monitored session. Break-glass access is never a generic superuser bypass: it is restricted to preregistered safety/availability actions, cannot silently disclose passports or modify trust outputs, triggers independent notification and review, and expires automatically.

## Required production evidence

- A machine-readable action/resource/purpose matrix demonstrating an enforcement point for every API, worker, batch, export, search, projection, webhook, administration, and direct-data path.
- Policy unit, property, mutation, differential, and integration tests for precedence, missing facts, field/row filtering, delegation narrowing, revocation races, cache keys/invalidation, bulk partial results, and fail-closed outages.
- Measured revocation and policy-propagation bounds under normal load, partitions, clock skew, rollback, queue backlog, restore, and regional failover.
- Explanation tests for actionability, consistency, localization/accessibility, and non-disclosure of hidden identities or cross-tenant state.
- Periodic access, role, service-account, orphaned-grant, separation-of-duties, and break-glass review evidence tied to deployed policy versions.

## Release-blocking failures

Release is blocked by an unmediated path; implicit permit from authentication, tenant membership, payment, or record ownership; missing actor/subject/purpose/resource context; policy without immutable version and tests; delegation expansion; revocation outside its bound; incomplete cache key; stale positive failover; per-batch silent omission; explanation that leaks protected state; unaudited administration; or a permit that cannot be tied to the exact external effect.

## Technology-selection boundary

This contract does not choose RBAC, ABAC, relationship-based access control, a policy language/engine, token format, sidecar, gateway, cache, database policy, or service topology. Multiple mechanisms may compose only behind one testable decision contract. No product can replace the constitutional allocation of authority or turn cached authorization into evidence truth.

## Standards used as mechanism references

- [NIST SP 800-162, Guide to Attribute Based Access Control](https://csrc.nist.gov/pubs/sp/800/162/upd2/final) supplies useful terminology for subject, object, operation, environment and policy information; it does not select RataHQ's authority hierarchy.
- [RFC 9457, Problem Details for HTTP APIs](https://www.rfc-editor.org/rfc/rfc9457.html) can carry stable safe denial/challenge/unavailable categories, but protected details still require minimization.
