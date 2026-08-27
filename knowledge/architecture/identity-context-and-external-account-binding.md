---
type: Lifecycle Model
title: Identity context and external-account binding
description: One RataHQ Subject ID names one identity context while explicit, private, auditable bindings connect that context to many namespaced external principals.
tags:
  - architecture
  - identity
  - account-linking
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Identity context and external-account binding

A `SubjectId` names exactly one RataHQ identity context. It is an opaque, never-reassigned system identifier for a governed continuity of claims, control, and presentation. An **identity context is not a claim of one biological human**, one legal identity, one login account, or one globally visible profile. A person may maintain multiple deliberately unlinked contexts under [identity plurality](../passport/identity-plurality.md), and RataHQ must not infer their relationship.

## Canonical identifiers and cardinality

An `ExternalPrincipalRef` is the versioned tuple:

```text
(provider-kind, canonical-issuer, namespace-scope-kind, namespace-scope-id,
 provider-subject, namespace-version)
```

The canonical external key always includes **issuer, a tagged namespace scope, subject, and namespace version**. `namespace-scope-kind` is one of the adapter contract's explicit kinds—provider-public, pairwise-sector, tenant, or application—and `namespace-scope-id` is its canonical value; an issuer-wide public subject uses a declared issuer-scoped sentinel rather than an absent or empty value. The versioned provider adapter selects this tag/value from the provider's published subject contract. Callers cannot choose it. Provider-kind selects the adapter and comparison contract; it is not a substitute for issuer. Issuer, scope, and subject values use exact octet/string comparison after only the canonicalization explicitly required by that provider contract. Case folding, Unicode normalization, URL rewriting, alias resolution, or local “cleanup” is forbidden unless the provider specification mandates it and the namespace version records the canonicalization and scope-selection rule.

Every application belongs to exactly one administrative `TenantId`; a standalone application receives a system-created singleton tenant. That administrative tenant is distinct from the external subject's tagged scope: a provider-public or pairwise-sector subject is not relabeled as tenant-scoped merely because the request carries a `TenantId`. The exact scope tag/value is used unchanged for authoritative uniqueness, cache keys, audit, events, restore, and namespace migrations.

Email address, telephone number, display name, username, employee number without issuer namespace, OAuth access token, device ID, and application-local database row are attributes or proofs, not stable external keys. Mutable or recycled attributes can help a reviewed recovery ceremony but never resolve or auto-link a context.

The invariants are:

- one identity context may have **many external-principal bindings** and many authentication methods;
- one active `ExternalPrincipalRef` resolves to **at most one identity context** globally within that exact namespace;
- one provider subject under two issuer, tagged scope, environment, or namespace versions is two different external keys;
- public and pairwise OIDC subjects remain scoped to their issuer and client/sector contract; a pairwise subject is never correlated across sectors by heuristic;
- a binding proves only that an authorized ceremony associated the external principal with the context at a time and assurance level;
- no uniqueness rule claims one-human-one-context, and separate contexts are not treated as suspicious by default; and
- identity linkage is sensitive evidence and cannot be enumerated across applications, tenants, recipients, or contexts.

Every application receives an application-scoped opaque handle for an authorized context. The canonical `SubjectId` and other applications' handles or bindings are not disclosed merely because the application contributed evidence about the same context.

## Binding record

Each binding records the `ExternalPrincipalRef`, `SubjectId`, application/tenant through which it was established, state, authority and purpose, ceremony and adapter version, proof references or digests, authentication assurance and freshness, subject-controller confirmation, risk checks, created/effective/expired times, superseded binding, dispute/compromise flags, and the actor and policy versions for every transition. Raw OAuth tokens, recovery secrets, biometric data, and unnecessary provider profile attributes are not retained as binding evidence.

The uniqueness reservation for an active external key and creation of its binding is one atomic authoritative operation. Retries use the same operation identity. Search indexes, caches, provider profile data, and graph similarity cannot decide uniqueness.

## Identity-context creation and control

Creating a context is an explicit, idempotent operation authorized for a registered application flow or a platform subject flow. It provides notice of RataHQ identity semantics, records the controller grant and applicable consent/policy versions, creates one new opaque `SubjectId`, and may atomically establish the first external binding after the full Link ceremony. It does not search for a “matching human,” require a universal legal identity, or collapse an existing context. A person choosing a fresh legitimate context receives a fresh `SubjectId`; anti-abuse treatment follows public influence rules rather than secret identity correlation.

Control of a context is a versioned grant, not possession of the `SubjectId`. The grant names permitted controller actions, authenticators/bindings that can exercise them, assurance, delegation prohibition, effective/expiry times, recovery route, and lifecycle state. Adding or removing a controller, removing the last usable authenticator, transferring control, or exiting requires step-up, notice, conflict checks, and a safe recovery or explicit terminal path. An application operator, tenant administrator, community authority, payer, evidence issuer, recipient, authentication provider, or support agent never becomes controller merely through its role.

Context lifecycle is `active`, `restricted`, `suspended`, `exiting`, or `tombstoned`, with reason, authority, effective time, review/appeal and dependent-state consequences. Restriction and suspension are narrow and contestable. Exit follows [retention, erasure, and exit](../passport/retention-erasure-and-exit.md); re-entry follows the [re-entry contract](../trust/re-entry-after-exit.md) and never silently reactivates old bindings, grants, consent, evidence, graph eligibility, or disclosure.

## Linking authority and ceremony

A Link operation requires all of the following:

1. a currently authenticated controller of the target identity context at assurance appropriate to linkage;
2. fresh proof of control of the exact external principal through its registered provider adapter;
3. explicit confirmation naming both contexts, application/tenant, consequences, intended evidence scope, and whether the link will be disclosed;
4. authorization under constitutional, platform, subject, tenant/application, and incident policy;
5. an unexpired, single-use transaction bound to initiating session, target context, provider, issuer, tagged namespace scope, application, tenant, redirect origin, nonce, and verifier; and
6. an atomic no-conflict check against the authoritative external-key reservation.

Link transaction tokens are high-entropy, short-lived, single-use, audience-restricted, and protected against CSRF, replay, login-CSRF, browser/session swapping, open redirects, and authorization-response mix-up. Completion in a different session, application, tenant, issuer, redirect, or context fails closed. Application credentials prove which application is calling; even a compromised application credential cannot authorize a cross-tenant linkage or impersonate the subject controller.

OAuth/OIDC, passkeys, provider sessions, recovery proofs, and institutional credentials are authentication inputs only. They never silently establish personhood, merge contexts, admit evidence, authorize graph use, or authorize disclosure.

## Lifecycle transitions

All transitions append a causally linked record. Content erasure may leave a minimal collision-prevention and accountability tombstone under the retention policy.

| Transition | Preconditions and result |
| --- | --- |
| **Link** | Complete the ceremony above; reserve the exact external key and activate one binding. Existing claims do not move and the linkage is not disclosed automatically. |
| **Reject** | Record a subject cancellation, insufficient proof, prohibited purpose, stale ceremony, or policy refusal without creating a binding. Rejection is not evidence of fraud. |
| **Conflict** | If a key is already active elsewhere, proofs disagree, provider namespace changed, or uniqueness cannot be established, quarantine the proposed binding. Never auto-merge, pick the older/newer account, or reveal the other context. |
| **Unlink** | Require authorized context control and consequence-aware confirmation. Revoke resolution through that key and sessions depending on it. Historical claims stay with their original context and provenance; downstream invalidation and notices follow their own contracts. |
| **Transfer** | Move one external binding only after control and notice for source and target contexts or a governed recovery/adjudication path. Use revoke-then-reserve atomically; do not transfer evidence, grants, standing, or undisclosed linkage. |
| **Merge** | After high-assurance control or adjudication for every participating context, create or select one continuing context, individually decide binding transfers, preserve source-context tombstones and provenance, and recompute authorized outputs. A merge never asserts biological identity and never launders conflicting evidence. |
| **Split** | Create a new identity context and explicitly assign only approved bindings and future control. Existing claims remain attached to their original context unless a separately authorized correction or reattribution claim moves them. Both contexts receive new app-scoped handles where authorized. |
| **Recovery** | Restore control through the recovery contract and a new authenticator/session epoch. Recovery alone cannot create or transfer a binding, reactivate claims, link other contexts, admit evidence, enable graph use, or disclose information. |
| **Provider deletion** | Mark the binding provider-deleted or unverifiable, revoke dependent login capability, retain only governed provenance/tombstone, and invalidate outputs that required current provider control. It does not delete the RataHQ context. |
| **Provider subject reassignment or account recycling** | Treat a provider's namespace epoch or continuity uncertainty as a new `namespace-version`; quarantine resolution and require fresh verification and reviewed transfer. A new holder never inherits the old binding, evidence, grants, or sessions. |
| **Compromise** | Revoke affected bindings/authenticators and dependent sessions, freeze merge/transfer/high-risk disclosure, notify through independent channels, preserve forensic evidence within policy, and enter adjudication/recovery. Compromise is not a finding about the subject's character. |
| **Suspension** | Temporarily stop login resolution, linkage changes, graph use, or disclosure at the narrowest justified scope with reason, notice, review time, appeal, and explicit reinstatement. It does not erase the context. |
| **Tombstone** | After governed exit or deletion, remove prohibited content and retain only a non-reusable ID/key digest or keyed collision marker, disposition, timing, and authority needed for safety, rights, and non-reassignment. Tombstones are not searchable profiles. |

Merge, split, transfer, and reattribution are separate operations. One cannot be used as a shortcut for another. When person-control claims conflict, the system chooses quarantine and bounded continuity service over automatic irreversible change. Affected parties receive due process under [dispute and due process](../evidence/dispute-due-process.md).

## Resolution contract

Resolution accepts a verified adapter result plus application and its canonical non-null tenant context; constructs the exact versioned external key from the adapter-selected `(scope-kind, scope-id)`; and returns one of `resolved`, `unbound`, `conflict`, `suspended`, `provider-unavailable`, or `namespace-unsupported`. `resolved` returns only the application-scoped handle and binding state authorized for the caller. `unbound` does not automatically create a RataHQ context. `conflict` does not reveal the owner or existence details of another context.

Provider outage, stale issuer metadata/keys, ambiguous issuer, missing administrative tenant context, absent or unsupported tagged subject scope, suspected reassignment, failed uniqueness reservation, or cache disagreement is fail-closed. Negative and positive resolution caches are keyed by the exact scope tag/value and bounded by provider continuity, binding state, credential revocation, and namespace version; an authoritative transition invalidates them.

## Audit, privacy, and noninterference

Audit evidence records actor, application/tenant, purpose, target pseudonym or protected reference, transition, before/after state, ceremony and policy versions, decision, reason category, causation, and time. It excludes reusable credentials, raw tokens, secret link values, biometric material, and unnecessary provider attributes. Access to linkage audit is separately authorized and itself audited.

Hidden links cannot be used to deduplicate, propagate, score, warn, rank, change availability, or answer probes in a way that reveals the relationship. Combined projections require a separate subject-authorized linkage claim and purpose. Influence protections follow [identity and influence plurality](../trust/identity-and-influence-plurality.md) without making hidden person linkage a prerequisite.

## Required production evidence

- Model-based and concurrency tests for every transition, retry, timeout, rollback, restore, and race, including simultaneous links to the same external key.
- Adversarial tests for email/username reuse, case/canonicalization confusion, malicious issuer metadata, public/pairwise subject confusion, tenant omission, provider subject recycling, account takeover, CSRF, replay, session swapping, mix-up, and compromised application credentials.
- Verified uniqueness and tombstone behavior across primary storage, replicas, backups, restore, region failover, cache invalidation, and provider namespace-version migration.
- Privacy tests proving applications, tenants, recipients, support tools, logs, timing, errors, and bulk interfaces cannot enumerate cross-context linkage.
- Audited exercises of conflict, transfer, merge, split, recovery, provider deletion, compromise, suspension, appeal, and exit with dependent-output invalidation.

## Release-blocking failures

Release is blocked by any route that uses email or username as canonical key; omits issuer, tagged scope kind/value, subject, namespace version, application, or canonical tenant context; lets a caller select provider scope; normalizes beyond the provider contract; uses different scope values in uniqueness, caches, audit, or migrations; lets one active key resolve to multiple contexts; correlates pairwise subjects; auto-merges a collision; lets a recycled account inherit continuity; accepts a replayed or session-swapped link; allows app credentials to create cross-tenant links; moves evidence during binding changes; reveals another context during conflict; or performs an unaudited lifecycle transition.

## Technology-selection boundary

This contract selects identity semantics, cardinality, module ownership, state transitions, privacy, failure behavior, and proof obligations. It does not select an identity vendor, OAuth library, passkey server, database uniqueness mechanism, cryptographic suite, workflow engine, or programming language. Provider-specific logic belongs behind versioned internal adapters and cannot leak provider quirks into the canonical identity model.

## Standards used as mechanism references

- [OpenID Connect Core 1.0](https://openid.net/specs/openid-connect-core-1_0.html) defines issuer-scoped subjects and pairwise identifiers. It supplies external authentication vocabulary, not RataHQ personhood or linkage authority.
- [OAuth 2.0 Security Best Current Practice, RFC 9700](https://www.rfc-editor.org/rfc/rfc9700.html) informs PKCE, issuer mix-up defenses, exact redirect matching, replay protection, and audience restriction.
- [Web Authentication Level 3](https://www.w3.org/TR/webauthn-3/) is a W3C Recommendation dated 2026-08-25 and documents relying-party-scoped public-key authentication; Recommendation status is not a guarantee of account continuity or identity truth.
