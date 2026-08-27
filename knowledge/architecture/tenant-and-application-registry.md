---
type: Contract
title: Tenant and application registry
description: Every edge application enters through an accountable, isolated, versioned registry whose administrative, economic, community, recipient, and governance roles remain separate.
tags:
  - architecture
  - tenancy
  - applications
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Tenant and application registry

The registry is the control-plane source of truth for which applications may call RataHQ and under what operational envelope. A tenant is the mandatory administrative and isolation namespace for one or more applications. An application is one independently registered integration and authorization audience and belongs to exactly one immutable owning tenant for the full lifetime of its `ApplicationId`, including suspension, decommission and tombstone. A standalone application receives a system-created singleton tenant; absence of tenant context is never represented by `null`, an empty value, or an application ID pretending to be a tenant. Neither tenant nor application is a trust community, relying party, payer, or governor merely because it is registered.

RataHQ serves many applications, while one canonical human may hold a distinct application membership in many of them through OAuth, direct signup, invitation, or governed migration. Those memberships do not make the applications co-owners of the person and do not expose one application's user identifier to another.

There is no authoritative `InstallationId`. A tenant-specific deployment or customer integration is registered as its own `ApplicationId` with exactly one `TenantId`. A catalog or product-family label may group applications for human discovery, but it is non-authoritative and cannot scope clients, principals, memberships, tokens, event subscriptions, data, quotas, or cross-tenant access.

## First management registration

The only registration without an existing ordinary `RequestContext` occurs inside the [root release and genesis ceremony](control-metadata-bootstrap-and-recovery.md#first-install-genesis-ceremony). `stageGenesisRegistry(GenesisCapability, RootTransitionContext)` accepts an Authority-module-issued capability bound to one approved epoch-one root, deployment/genesis identity, reserved attempt, exact expected-empty namespace, first system-management `TenantId`/`ApplicationId` templates, accountable operator reference, management audience, credential-reference slots, owner revision, `BaseControlLabel`, expiry, and bootstrap-audit identity. It cannot accept caller-chosen identifiers, capabilities, an additional tenant/application, or product configuration.

The registry stages those records in quarantine and returns an immutable owner receipt; neither record resolves through ordinary lookup until the root-owned `GenesisCommit` visibility pointer covers every required owner receipt. Retry with the same attempt and digest returns the same staged/committed outcome. A different attempt, an existing application/tenant or genesis tombstone, a mismatched template, or a partially populated namespace is `Conflict` or `Unavailable`, never permission to guess, delete state, or create a second management root. After `GenesisHandoff`, the genesis capability is revoked and the registry accepts every later registration only through `registerOrTransition(ApplicationCommand, RequestContext)`. The first application is an ordinary isolated management application after handoff, not a super-tenant or evidence reader.

## Application record

Every application record has:

- opaque `ApplicationId`, exactly one owning `TenantId` (including a system-created singleton tenant for a standalone application), display metadata, verified operator, accountable contacts, and jurisdictional/hosting declarations required by policy;
- application kind, allowed redirect/origin/endpoints, provider-adapter registrations, event destinations, public keys or credential references, credential version and expiry;
- declared integration capabilities: claim types it may submit, queries and projections it may request, lifecycle events it can originate, subscription topics, and maximum consequence class;
- linked but separately approved community mandates, recipient registrations, reliance propositions, payer account, and governance grants; absence of any link grants nothing;
- effective configuration and policy version, data residency/retention profile, assurance tier, quota and rate-limit profile, incident status, and risk-review evidence;
- lifecycle state, state reason, effective time, actor, approvals, superseded record, and scheduled deletion or tombstone state; and
- immutable application identity across display-name, operator-contact, credential, endpoint, pricing, and configuration changes.

The application record never embeds a second owning tenant through a client, endpoint, deployment, or installation object. An application identifier is never moved to a different tenant. A reviewed change of tenant ownership decommissions the old application and registers a successor `ApplicationId` under the new tenant, with explicit old/new owner authority, conflict review, fresh credentials and subscriptions, new or expressly rebound memberships, session revalidation, notice, audit, and rollback limits before successor activation. The predecessor/successor link is historical provenance only and grants no cross-tenant authority; old identifiers, grants, tokens, handles, subscriptions and idempotency coordinates never become valid for the successor.

Secrets are stored only by reference to approved custody. Registry reads return redacted credential metadata, never reusable secret material. Human-facing names, domains, email addresses, package identifiers, and OAuth client names are mutable attributes and are not canonical identifiers.

## Role separation

| Role | Independent grant | Boundary |
| --- | --- | --- |
| Tenant/application administrator | Registry administration grant | Cannot link subjects, admit claims, view passports, or define constitutional policy |
| Community authority | [Community mandate](../evidence/community-authority.md) | Cannot inherit application ownership or recipient access |
| Recipient or relying party | Approved proposition and [recipient assurance](../trust/recipient-assurance-and-remedy.md) | Cannot enumerate subjects or reuse another recipient's projection |
| Payer | Billing agreement | Cannot buy access, standing, priority, leniency, governance, or influence |
| Constitutional authority | [Decision-right mandate](../governance/decision-rights.md) | Cannot silently operate an application or receive subject data |
| Integration service account | Application-scoped credential and delegation | Cannot act as a human subject or escape its audience and capability set |

The same legal organization may hold several roles, but each decision records the role invoked, its grant, conflicts, and policy version. Interfaces must not present “owner” as one undifferentiated super-role.

## Lifecycle

| State or transition | Required behavior |
| --- | --- |
| `proposed -> review` | Validate operator control, declared purposes, data flows, subprocessors, endpoints, capabilities, consequence ceiling, security evidence, and conflicts. No production credential exists. |
| `review -> active` | Record independent approvals, effective policies, initial quotas, credential material reference, audit baseline, and activation time. Activation never creates evidence or subject bindings. |
| `active -> restricted` | Narrow capabilities, throughput, audiences, or consequence ceiling while investigation or remediation proceeds. Previously issued grants are reevaluated. |
| `active/restricted -> suspended` | Reject new sessions, commands, queries, deliveries, and subscription changes except governed export, correction, rights, security, and recovery operations. Revoke or disable credentials and deliveries within a declared bound. |
| `suspended -> active/restricted` | Require an explicit reviewed decision, new credential epoch, control verification, and downstream replay/reconciliation plan. It is never automatic after time elapses or payment resumes. |
| `* -> decommissioning` | Freeze new authority, notify affected actors, export authorized records, revoke credentials/subscriptions, settle in-flight operations, preserve claims under their own lifecycle, and start governed retention/deletion. |
| `decommissioning -> tombstoned` | Delete application configuration and secrets that no longer have a lawful or constitutional purpose; retain a minimal non-reusable identifier, disposition, audit proof, and collision-prevention tombstone. IDs are never reassigned. |

Operator transfer, reviewed tenant-change succession, merger, and application cloning are explicit review transitions. A tenant change always creates a successor `ApplicationId`; it never mutates `ApplicationId -> TenantId`. These transitions do not copy credentials, subject grants, external-principal bindings, community mandates, recipient propositions, or evidence authority. A new legal controller triggers conflict, assurance, notification, and jurisdiction review before access continues.

## Quota, credential, and policy controls

Quotas protect availability and bound abuse. They are measured separately for authentication, identity resolution, mutation, query, derivation, bulk/export, and event delivery. Exceeding a quota returns a stable limit outcome and retry guidance; it never silently samples evidence, returns partial standing as complete, or favors a payer in trust computation. Emergency throttles are scoped, time-bounded, reviewable, and audited.

Every machine credential is application-bound, audience-restricted, capability-minimal, rotatable without changing `ApplicationId`, and revocable independently. Overlapping rotation windows are explicit. Compromise moves the affected credential epoch to revoked, invalidates dependent sessions, pauses risky deliveries, and does not require deleting the application record. Shared credentials across applications or environments are prohibited.

An effective policy is the strict conjunction of constitutional rules, platform risk controls, tenant restrictions, application registration, subject grants, community mandate, recipient proposition, and current incident restrictions. Tenant or application configuration may narrow but never widen superior authority. Every decision carries the resolved policy-set version; unresolved or contradictory policy makes the action unavailable.

## Isolation and discoverability

Application APIs expose application-scoped opaque handles. An operator cannot list whether the same canonical human, presentation alias, external account, application membership, community membership, claim, recipient, or application exists elsewhere. The canonical `SubjectId` never crosses this boundary. Cross-application collaboration requires an explicit governed object and purpose, not a shared tenant or product-family label. Search, logs, metrics, support tools, exports, caches, webhook destinations, and test environments preserve the same isolation.

Production, staging, development, and local applications are distinct records, credentials, external-principal namespaces, endpoints, quotas, and data realms. The registry supplies the same canonical `TenantId` to policy, cache, identity, audit, event, and migration keys; no component independently invents a standalone-application convention. Synthetic data cannot be silently joined to production identities. Registry backups and disaster recovery preserve uniqueness, revoked credentials, tombstones, and lifecycle ordering.

## Delete and source-loss behavior

Deleting an application does not claim that its historical evidence never existed and does not grant the operator power to erase another claimant's authorized record. The [claim lifecycle](../evidence/claim-lifecycle.md), [retention and exit contract](../passport/retention-erasure-and-exit.md), legal holds, subject rights, community authority, and recipient-notice obligations determine each dependent object's disposition. Source loss marks provenance and verification availability; it cannot convert an app assertion into a RataHQ assertion.

## Required production evidence

- Registry schema and transition tests covering registration, restriction, suspend, reactivation, operator transfer, tenant-change successor registration, credential rotation and compromise, decommission, delete, tombstone, and restore.
- Empty-install tests covering exact genesis template, expected-empty compare-and-set, concurrent attempts, crash/retry at each staged write and visibility boundary, non-resolving quarantine, irreversible handoff, genesis tombstone restore, and proof that the first management application receives no product authority.
- Isolation tests across tenants, applications, environments, human memberships, logs, metrics, search, caches, exports, support tooling, provider namespaces, and event subscriptions, including paired tests proving the same human cannot be correlated across two applications.
- Evidence that payment status cannot change evidence admission, graph influence, rating, policy outcome, queue priority for consequential work, or governance authority.
- Credential inventory, age and rotation reports; revocation propagation measurements; orphaned-application and orphaned-secret detection.
- Quota tests proving explicit total/partial results, bounded retry behavior, and protected subject-rights and incident paths.

## Release-blocking failures

Release is blocked by an application without exactly one immutable owning tenant and accountable operator; mutation of `ApplicationId -> TenantId`; a tenant-change process that reuses predecessor credentials, grants, memberships, handles, subscriptions or idempotency coordinates; an authoritative `InstallationId` or client-selected tenant; an undocumented seed/initializer; genesis state visible before complete commit; a repeatable or caller-expandable genesis registration; a surviving genesis capability; a first management application with product/evidence privilege; a credential shared across applications or environments; implicit authority derived from tenant membership or payment; a role that combines registry administration with unrestricted subject or evidence access; canonical-human or cross-tenant enumeration; unversioned effective policy; untested suspend/delete/restore/successor transitions; reusable deleted identifiers; credential revocation outside its bound; or quotas that silently change semantic results.

## Technology-selection boundary

This contract does not choose a cloud tenancy model, database row policy, OAuth client-registration product, secret manager, billing platform, API gateway, or service topology. Any selection must enforce one authoritative application record, role separation, isolation, lifecycle, revocation, quotas, and audit under failure and restore.

## Standards used as mechanism references

- [OAuth 2.0 Security Best Current Practice, RFC 9700](https://www.rfc-editor.org/rfc/rfc9700.html) informs exact redirect handling, PKCE, audience restriction, sender-constrained tokens, and refresh-token protection. It does not grant RataHQ evidence or policy authority.
- [OpenID Connect Dynamic Client Registration 1.0](https://openid.net/specs/openid-connect-registration-1_0.html) is a possible registration-adapter vocabulary. RataHQ's accountable review and role separation are stricter product contracts and need not use dynamic registration.
