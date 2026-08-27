---
type: Lifecycle Model
title: Human identity and application-account binding
description: One canonical RataHQ Subject ID denotes one actual human while explicit memberships bind that human to many application accounts and presentation aliases.
tags:
  - architecture
  - identity
  - account-linking
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Human identity and application-account binding

A canonical RataHQ `SubjectId` denotes exactly one actual human. It is an opaque, never-reassigned system identifier for that human's governed continuity of claims, rights, participation, control, and remedy. One human is intended to have at most one active canonical `SubjectId` in RataHQ. A `SubjectId` is not a public name, civil identifier, login account, application user ID, OAuth subject, pseudonym, profile, or claim that every biographical attribute is known.

Technology cannot perfectly prove that two signups are or are not the same biological person. That epistemic limit does not change the referent into a persona or “identity context.” It creates explicit `provisional`, `suspected-duplicate`, and `contested` states, conservative authority, and governed resolution. A duplicate `SubjectId` is a possible integrity defect to investigate and repair, never a legitimate way for one human to multiply portable trust and never, by suspicion alone, evidence of fraud or untrustworthiness.

The filename and some historical links retain the former phrase “identity context.” Before the 2026-08-28 correction, that phrase meant a canonical subject that need not be one human. That doctrine is superseded. Current cards use **person** for the canonical `SubjectId`, **application membership** for an application's relationship to the person, and **presentation alias** for a name or pseudonym that may remain hidden from other recipients.

## Canonical aggregates and ownership

The Identity owner is the singular writer for:

- the person aggregate keyed by `SubjectId`, including canonical status, controller grants, suspected-duplicate cases, merge/split dispositions, and minimal non-reassignment tombstones;
- the internal application-membership aggregate keyed by `MembershipId`, binding exactly one `SubjectId` to exactly one `ApplicationId` and therefore to that application's one immutable owning `TenantId`;
- the external-principal binding and application-local account binding used to authenticate or resolve that membership; and
- application-scoped subject handles and presentation aliases, which reveal neither the canonical `SubjectId` nor other memberships.

The Tenant/application registry exclusively owns `ApplicationId -> TenantId`. The Identity owner consumes that current registry fact and cannot invent or override it. There is no normative `InstallationId` aggregate. A tenant-specific deployment or integration is represented by its registered `ApplicationId`; a non-authoritative product-family label may group applications for discovery but grants no identity, data, token, event, or cross-tenant authority.

The constitutional identity-policy authority sets admissible proof, collision handling, privacy, and risk classes. A subject controller proposes ordinary creation/link/unlink actions. A separately accountable identity adjudicator authorizes contested continuity, merge, or erroneous-merge split after conflicts are declared. An independent reviewer examines consequential or disputed decisions, and an appeal body can affirm, narrow, remand, correct, or refuse. Application operators, tenant administrators, OAuth providers, communities, payers, recipients, and support personnel do not become person-identity authorities through their ordinary roles.

## External principal and application membership

An `ExternalPrincipalRef` is the versioned tuple:

```text
(provider-kind, canonical-issuer, namespace-scope-kind, namespace-scope-id,
 provider-subject, namespace-version)
```

The canonical external key always includes issuer, a tagged namespace scope, subject, and namespace version. `namespace-scope-kind` is one of the provider adapter's explicit contracts—provider-public, pairwise-sector, tenant, or application—and `namespace-scope-id` is its canonical value. The versioned adapter selects the tag/value; callers cannot choose it. Issuer, scope, and subject use exact comparison after only provider-mandated canonicalization recorded by `namespace-version`. Email, telephone, display name, username, device ID, mutable employee number, OAuth access token, and an unnamespaced row ID are attributes or proofs, not canonical keys.

An application-local account uses an equally explicit `ApplicationAccountRef`:

```text
(ApplicationId, account-namespace, application-user-id, namespace-version)
```

Direct signup binds this account reference; OAuth/OIDC signup may bind both it and the exact external principal. Neither path creates a second kind of RataHQ person. The authoritative cardinalities are:

- one active canonical `SubjectId` denotes one actual human, and one human is intended to have at most one such active ID;
- one person may have memberships in many applications;
- one active membership binds exactly one `SubjectId` to exactly one `ApplicationId`;
- one (`SubjectId`, `ApplicationId`) pair has at most one active membership, although that membership may have many authenticators, external-principal bindings, roles, or presentation aliases;
- one active exact `ExternalPrincipalRef` or `ApplicationAccountRef` resolves to at most one `SubjectId` and one active membership in its exact namespace;
- one application has exactly one owning `TenantId`, including a system-created singleton tenant for a standalone application; and
- no application or tenant may enumerate the person's other memberships, bindings, aliases, claims, or participation merely because they share the RataHQ person.

Every membership records the internal canonical `MembershipId`, `SubjectId`, `ApplicationId`, the registry-resolved owning `TenantId`, application-local account reference where present, external principals/authenticators, roles or member state asserted by the application, creation route (`oauth`, `direct-signup`, `invitation`, or governed migration), controller confirmation, authority/purpose, lifecycle state, proof and policy versions, effective/expiry time, and transition provenance. The tenant is revalidated from the registry at every authoritative transition; it is not a caller-supplied second owner. Applications never receive `MembershipId`; where an API must address the relation it receives an unpredictable, non-reassigned `ApplicationMembershipHandle` scoped to that one `ApplicationId`. That handle cannot be compared or resolved across applications and changes when a tenant-change successor application requires an expressly rebound membership.

## Person and membership creation

OAuth and direct signup both enter one explicit `create-or-bind-membership` ceremony. Authentication first establishes only bounded control of the presented principal/account. It does not prove that the controller is a new human, establish civil identity, admit evidence, authorize graph participation, or confer disclosure authority.

The ceremony then chooses exactly one recorded branch:

1. **Bind existing person.** A currently authenticated controller proves control of an existing `SubjectId`; the Identity owner atomically creates or returns the one membership for (`SubjectId`, `ApplicationId`) and binds the new account/principal if no conflict exists.
2. **Create provisional person.** If the participant represents that they have no RataHQ person and policy permits creation, the Identity owner creates a `provisional` `SubjectId`, one controller grant, and the first membership atomically. It records the proof class, duplicate checks actually performed, residual uncertainty, review/expiry bound, and which portable effects remain unavailable until activation.
3. **Quarantine possible duplicate.** If current evidence conflicts or indicates a possible existing person, the proposed membership and candidate person enter `suspected-duplicate` or `contested`. The system neither silently creates an unrestricted second person nor reveals the possible existing record. Local access that does not multiply portable influence may continue only under an explicit risk decision.
4. **Reject or defer.** Missing authority, stale proof, provider uncertainty, uniqueness reservation failure, or unavailable review yields a typed, non-enumerating refusal or `unavailable`; it is never permission to guess.

No branch uses name, email, device, activity, social graph, graph neighbors, or similarity as automatic identity truth. Such signals may only open a privacy-governed duplicate review and cannot by themselves merge people or produce an adverse output. A direct-signup implementation may ask for an existing-account sign-in or recovery challenge before new-person creation, but it cannot force disclosure of unrelated aliases or application memberships.

## Person state and duplicate resolution

The canonical state machine is:

```text
provisional -> active -> restricted/suspended -> exiting -> tombstoned
provisional/active -> suspected-duplicate -> active | contested | merge-authorized
active/merged -> erroneous-merge-suspected -> contested -> split-authorized
```

`provisional` means the intended human referent and controller are recorded but activation evidence or the collision-review bound is incomplete. Portable standing, cross-application derivation, consequential disclosure, controller transfer, and identity-sensitive merge are unavailable unless their policy expressly admits the recorded assurance. Expiry without resolution restricts the record; it does not silently activate it.

`suspected-duplicate` records candidate `SubjectId`s or a candidate-to-existing relationship, reason class, permissible reviewers, evidence scope, expiry, affected capabilities, and noninterference boundary. The case is itself protected data. It does not disclose the other record, lower a score, publish a warning, or justify treating either human as dishonest. Where allowing both records to affect the same portable computation could multiply influence, the affected computation uses a predeclared uniform bound or becomes unavailable; it never secretly selects a target for punishment.

`contested` freezes merge, split, controller transfer, high-consequence disclosure, and new portable influence at the narrowest affected scope. All parties who can safely be notified receive the proposed referent, evidence classes, restrictions, reviewer, deadline, and appeal route without exposing another person's credentials or protected aliases.

### Canonical merge

A merge is permitted only when the adjudicator finds, under the declared proof and review standard, that two `SubjectId`s refer to the same actual human and that the continuing ID/controller disposition is authorized. It:

- selects one continuing canonical `SubjectId`; marks every superseded ID as a non-reusable alias/tombstone that resolves only inside the Identity owner;
- moves each membership and external binding through an individually authorized, conflict-checked transition rather than bulk copying authority;
- preserves original claim, evidence, participation, and controller provenance; conflicting facts remain conflicting and no source assertion is rewritten;
- revokes or challenges affected sessions, tokens, recovery routes, grants, exports, subscriptions, and application handles as their contracts require;
- invalidates every graph view, projection, standing, rating, explanation, cache, search result, comparison population, and recipient artifact whose membership, independence, lineage, or authorization could change; and
- records notice, appeal, rollback limits, and a complete before/after dependency manifest.

A merge means “these duplicate RataHQ records have been adjudicated as one human.” It does not certify legal name, every attribute, honesty, or claim truth. Automatic merge, oldest/newest-wins, email equality, provider equality across scopes, graph similarity, and support-only approval are prohibited.

### Erroneous-merge split

A split repairs a merge that joined two or more actual humans or mixed their memberships/claims. It never creates a second identity for one human as a presentation feature. The adjudicator identifies the continuing person and creates or restores a canonical `SubjectId` for each other actual human; establishes separate controller and recovery grants; explicitly assigns each membership and binding; and quarantines ambiguous items until the proper claimant/source can reattribute them. No claim, evidence, trust edge, sanction, or favorable history moves merely because it was present on the merged record.

Split advances all affected identity, membership, credential, policy, graph, projection, disclosure, and event epochs. It revokes or challenges sessions; invalidates and rebuilds derivatives from authoritative assignments; issues correction or lifecycle notices to authorized recipients; preserves a protected lineage between the erroneous merge and repair; and provides remedy for harms caused by prior coalescing. Until repair completes, affected consequential output is `unavailable`, not guessed from the old merge.

## Membership and binding transitions

All transitions are idempotent, causally linked, and effect-time reauthorized.

| Transition | Preconditions and result |
| --- | --- |
| **Link** | A current person controller and fresh exact account/principal proof authorize adding a binding to the existing application membership. Atomic uniqueness prevents another subject or membership from owning it. |
| **Join application** | Creates the sole active (`SubjectId`, `ApplicationId`) membership after current account control, person control or new-person ceremony, application policy, notice, and registry tenant revalidation. It does not import the application's roles as RataHQ authority. |
| **Reject** | Records cancellation, insufficient proof, prohibited purpose, stale ceremony, or policy refusal without a membership/binding. Rejection is not fraud evidence. |
| **Conflict** | Quarantines an account/principal already bound elsewhere, contradictory controller proof, namespace change, or uncertain uniqueness. It reveals no other person and never auto-merges. |
| **Unlink principal** | Revokes resolution and dependent sessions through one principal after step-up and consequence-aware confirmation. The application membership and person remain unless separately transitioned. |
| **Leave application** | Ends the membership, revokes its account bindings, sessions, roles, subscriptions, and future application access, and applies claim/retention duties independently. It does not delete the person or memberships in other applications. |
| **Transfer binding** | Moves one account/principal only after source and target control or governed adjudication, using atomic revoke-then-reserve. It transfers no claims, standing, consent, or other membership. |
| **Recovery** | Restores bounded control through a new authenticator/session epoch. Recovery cannot create another person, establish duplicate identity, transfer a membership, merge/split, admit evidence, or disclose data. |
| **Provider deletion/reassignment** | Revokes or quarantines the binding, advances namespace version where continuity is uncertain, and requires fresh reviewed proof. A recycled account inherits nothing. |
| **Compromise/suspension** | Revokes affected authenticators and sessions; freezes risky linkage, merge/split, export, graph use, and disclosure at the narrowest scope; gives notice, review, appeal, and reinstatement rules. |
| **Tombstone** | Removes prohibited content while retaining only purpose-bounded collision/non-reassignment markers, disposition, authority, and repair lineage. Tombstones are not searchable profiles. |

## Presentation aliases and privacy

One human may use many names, pseudonyms, roles, and application-local profiles without receiving multiple canonical people. A `PresentationAlias` is subordinate to one `SubjectId` and scoped to an application, recipient, community, or purpose. Its relation to other aliases is protected identity-linkage data. Applications receive application-scoped opaque subject handles; ordinary recipients see only the authorized alias and material. The canonical `SubjectId`, other aliases, other application memberships, and duplicate-review state are not disclosed or made inferable through values, availability, errors, timing, counts, explanations, webhook identifiers, logs, exports, or support tools.

Canonical human continuity may be used internally only for the exact constituted purposes that require it: preventing two active canonical records after adequate adjudication, routing subject rights, and enforcing authorized influence integrity. It does not authorize an ambient dossier or cross-application discovery. A hidden alias or membership never changes a recipient's projection unless the person or another valid right-holder authorizes the required scope. Pseudonymity remains legitimate; the difference is that aliases are privacy surfaces of one person record rather than additional canonical people.

## Resolution contract

Resolution accepts a verified adapter result plus `ApplicationId`; obtains its current non-null owning `TenantId` from the registry; constructs the exact versioned principal/account key; and returns one of `resolved-membership`, `unbound`, `provisional`, `suspected-duplicate`, `contested`, `suspended`, `provider-unavailable`, or `namespace-unsupported`. Success returns only the application-scoped subject handle, membership state, and authority authorized for that caller. `unbound` starts no implicit person or membership. Conflict states disclose neither another `SubjectId` nor whether a second application account exists.

Provider outage, stale issuer metadata/keys, ambiguous issuer, missing registry ownership, unsupported scope, suspected account recycling, failed reservation, or cache disagreement fails closed. Positive and negative caches are keyed by exact application, tenant, issuer, scope tag/value, namespace version, person epoch, membership epoch, and binding state. Every authoritative identity transition invalidates them and all dependent authorization material within a declared measured bound.

## Audit and required production evidence

Audit records actor, application and registry-resolved tenant, protected person reference, membership, transition, before/after state, ceremony, proof/assurance class, policy and identity epochs, decision, reason category, dependency invalidations, causation, and time. It excludes reusable credentials, raw tokens, recovery secrets, biometric material, unnecessary provider attributes, and cross-application aliases not needed for the audit purpose. Linkage-audit access is separately authorized and audited.

Before implementation can be called production-ready, evidence must include:

- model and concurrency tests for direct signup, OAuth create-or-bind, invitation, login, join, link, conflict, unlink, leave, transfer, recovery, provisional expiry, suspected duplicate, contest, merge, split, provider deletion/reassignment, compromise, exit, retry, crash, restore, and race;
- uniqueness tests across primary storage, replicas, failover, backup/restore, migration, cache, and delayed events for both exact principals and (`SubjectId`, `ApplicationId`) membership;
- paired privacy tests proving two applications cannot correlate a person through handles, delivery IDs, errors, timing, support, logs, or exports and cannot enumerate other memberships or duplicate cases;
- hostile signup tests for email/username reuse, provider subject recycling, session swapping, account takeover, stolen invitation, link CSRF/replay/mix-up, malicious issuer metadata, scope confusion, application/tenant confusion, and duplicate creation under retry;
- merge/split fault tests proving no silent authority copy, no mixed-human claim laundering, exact session/token revocation, exhaustive dependency invalidation, rebuild from authoritative assignments, correction notices, appeal, and remedy; and
- an identity assurance evaluation that states false-merge and missed-duplicate limits, subgroup harms, operator/adjudicator abuse, residual Sybil risk, review latency, and the precise claims the technology cannot make.

## Release-blocking failures

Release is blocked by any route that treats a `SubjectId` as a persona rather than one human; knowingly permits one human to operate multiple unrestricted canonical IDs; treats a name/email/device/graph match as identity truth; silently creates, merges, splits, or reassigns a person; allows an OAuth/direct-signup account to bind two active people; creates multiple active memberships for one person/application pair; exposes canonical or cross-application identifiers; omits application or registry-owned tenant from uniqueness and authorization; introduces `InstallationId` as a competing authority; lets application credentials create or link a human without subject ceremony; lets recovery bypass duplicate/merge/split safeguards; moves claims or grants implicitly; or leaves derived state valid after a material identity repair.

## Technology-selection boundary

This contract selects the referent, cardinalities, owners, states, authority boundaries, privacy, failure behavior, and proof obligations. It does not claim perfect biometric/civil uniqueness and does not select an identity vendor, proofing provider, OAuth/passkey library, database constraint, matching model, cryptographic suite, workflow engine, or programming language. Provider-specific logic remains behind versioned adapters.

## Standards used as mechanism references

- [OpenID Connect Core 1.0](https://openid.net/specs/openid-connect-core-1_0.html) defines issuer-scoped subjects and pairwise identifiers. It supplies account-control vocabulary, not RataHQ person uniqueness or linkage authority.
- [OAuth 2.0 Security Best Current Practice, RFC 9700](https://www.rfc-editor.org/rfc/rfc9700.html) informs PKCE, issuer mix-up defenses, exact redirect matching, replay protection, and audience restriction.
- [Web Authentication Level 3](https://www.w3.org/TR/webauthn-3/) documents relying-party-scoped public-key authentication; it does not establish that one credential equals one human.
