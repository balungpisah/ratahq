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

- the [canonical-person facts](canonical-person-continuity-control-and-data-disposition.md): `PersonContinuityRoot` keyed by `SubjectId`, one `PersonControlRisk` aggregate and its `ControllerGrant` lineage, separately keyed `IdentityResolutionCase` aggregates, field/object-scoped `PersonDataDisposition`, and the minimal non-reassignment continuity marker;
- the [participation-epoch aggregate](participation-epoch-lifecycle.md) keyed by `ParticipationEpochId`, with one serializable current-epoch reservation per `SubjectId`;
- the internal application-membership aggregate keyed by `MembershipId`, binding exactly one `SubjectId` and one `ParticipationEpochId` to exactly one `ApplicationId` and therefore to that application's one immutable owning `TenantId`;
- the external-principal binding and application-local account binding used to authenticate or resolve that membership; and
- the single application-visible `ApplicationMembershipHandle` for each membership and presentation aliases, which reveal neither the canonical `SubjectId` nor other memberships.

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
- every pair-reserving membership binds exactly one `SubjectId` and its exact current `ParticipationEpochId` to exactly one `ApplicationId`;
- one (`SubjectId`, `ApplicationId`) pair has at most one pair-reserving membership, although that membership may have many authenticators, external-principal bindings, roles, or presentation aliases;
- one active exact `ExternalPrincipalRef` or `ApplicationAccountRef` is reserved to at most one `SubjectId` and one pair-reserving membership in its exact namespace, and resolves only to the capability allowed by their current states;
- one application has exactly one owning `TenantId`, including a system-created singleton tenant for a standalone application; and
- no application or tenant may enumerate the person's other memberships, bindings, aliases, claims, or participation merely because they share the RataHQ person.

As direct corollaries, one active membership binds exactly one `SubjectId` to exactly one `ApplicationId`; one (`SubjectId`, `ApplicationId`) pair has at most one active membership; and one active exact `ExternalPrincipalRef` or `ApplicationAccountRef` resolves to at most one `SubjectId`. The pair-reserving and binding-reservation rules below are intentionally stronger because they also prevent a second creation while the first relation is provisional, restricted, suspended, leaving, or quarantined.

Every membership records the internal canonical `MembershipId`, `SubjectId`, exact `ParticipationEpochId` and participation invalidation position, current continuity/control-risk revision and person invalidation epoch, `ApplicationId`, the registry-resolved owning `TenantId`, application-local account reference where present, external principals/authenticators, roles or member state asserted by the application, creation route (`oauth`, `direct-signup`, `invitation`, or governed migration), controller confirmation, authority/purpose, lifecycle state, proof and policy versions, effective/expiry time, and transition provenance. The tenant and exact epoch are revalidated at every authoritative transition: a provisional first membership may bind the one reserving proposed/review epoch, while effect-authorizing membership requires that exact epoch to be active. Neither is a caller-supplied second owner. Applications never receive `MembershipId`; where an API must address the relation it receives an unpredictable, non-reassigned `ApplicationMembershipHandle` scoped to that one `ApplicationId`. This is the only application-visible subject/member address—there is no separate stable `SubjectHandle`. It cannot be compared or resolved across applications, never authorizes a join to predecessor or successor membership state, and changes for every post-terminal rejoin or successor application.

## Normative ApplicationMembership lifecycle

Identity is the sole lifecycle owner. Every membership has a monotonic `membership_epoch`, a monotonic `binding_epoch`, one current state, one non-reassigned handle, and protected predecessor/successor references where applicable. State changes use expected revision plus a pair reservation; no Registry, application, authentication, OAuth, event, projection, import, administrator, or restore path may patch this state.

The complete membership state set is:

| State | Meaning | Reserves (`SubjectId`, `ApplicationId`) as the current membership? |
| --- | --- | --- |
| `provisional` | The relation was created through an authorized create-or-bind branch, but person activation, proof, invitation, collision review, or application admission is incomplete. Only explicitly bounded local effects are available. | yes |
| `active` | The membership may be used, subject to current binding, person, application, policy, grant, and assurance checks. | yes |
| `restricted` | The relation remains current, but a declared subset of effects is denied pending a policy, review, or remedy condition. | yes |
| `suspended` | No new membership-authorized effect is permitted until a named reversible condition is resolved and the membership is expressly reactivated. | yes |
| `leaving` | An authorized terminal departure has committed. New effects are fenced while bindings and dependencies are closed. This state cannot return to a live state. | yes, until terminal closure |
| `terminated` | Ordinary terminal end of this relation. The ID and handle remain historical and can never become current again. | no |
| `superseded` | Terminal replacement caused by an authorized identity repair or successor application/membership. The predecessor ID and handle can never become current again. | no |
| `tombstoned` | Terminal minimized record after authorized erasure/retention expiry. Only protected non-reassignment, collision, disposition, and repair lineage remain. | no |

`provisional`, `active`, `restricted`, `suspended`, and `leaving` are the **pair-reserving states**. At most one membership for a (`SubjectId`, `ApplicationId`) pair may occupy any pair-reserving state; this is stronger and less ambiguous than merely counting `active`. Historical terminal memberships may coexist only through explicit predecessor/successor lineage. A membership affected by non-permitting `PersonControlRisk`, a scoped `IdentityResolutionCase` interim decision, an exiting participation epoch, or another current ineligibility is restricted or suspended as policy requires; those facts are not copied into the membership state vocabulary.

The only legal state transitions are:

```text
create -> provisional | active
provisional -> active | restricted | suspended | leaving
active -> restricted | suspended | leaving
restricted -> active | suspended | leaving
suspended -> active | restricted | leaving
leaving -> terminated
provisional | active | restricted | suspended -> superseded
terminated | superseded -> tombstoned
```

An expiry or failed admission cannot silently activate: it uses an applicable transition to `restricted`, `suspended`, `leaving`, or `superseded`. `activate` is only `provisional -> active`; `unrestrict` is only `restricted -> active`; and **reactivate** is only `suspended -> active|restricted` after fresh control, registry, application, person, policy, incident, and remedy checks. **Create** is disjoint: it allocates a new `MembershipId` and new handle only when no pair-reserving membership exists. If one exists, create returns that membership's safe status or conflicts; it never calls reactivate implicitly. If terminal history exists, create records the latest applicable predecessor and always creates a successor with fresh ID, handle, epochs, proofs, grants, subscriptions, and projections. A `leaving`, `terminated`, `superseded`, or `tombstoned` membership cannot reactivate; the old membership contributes no authority.

Every accepted material transition advances `membership_epoch`; adding, unlinking, transferring, quarantining, revoking, or replacing a binding also advances `binding_epoch`. Before any newly permitted effect, enforcement applies the exact [canonical-person current-effect predicate](canonical-person-continuity-control-and-data-disposition.md#exact-current-effect-predicate), including continuity/control-risk/controller/case/data facts, then the exact active `ParticipationEpochId` and participation invalidation position, membership identity/state/epoch, binding state/epoch, application lifecycle/credential epoch, policy/incident cuts, and required authority. The transition's dependency manifest must exhaustively:

- revoke or challenge all affected login/recovery transactions, authentication facts, sessions, cookies, refresh/session families, cached resolutions, and authorization decisions;
- deny, revoke, expire, or supersede affected OAuth PAR/authorization transactions, consents or delegation authority, grants, codes, access tokens, refresh families, introspection caches, and queued protected effects according to their owner's lifecycle;
- close membership-authorized ordinary data subscriptions; reject their cursors and replay/checkpoint authority; cancel or quarantine pending deliveries whose disclosure authority is no longer current while retaining already committed events as governed history; emit the required lifecycle/control notice through the independent control channel; and never reassign an old subscription, event, or delivery identifier;
- invalidate or make unavailable affected graph eligibility, derivation snapshots/runs, search/index/cache entries, projection packages, disclosure grants, recipient deliveries, exports, ratings, explanations, and comparison populations, followed only by fresh authorized rebuild; and
- record completion, measured propagation, gaps, failed notices, and remedy. Incomplete dependency coverage makes the affected protected effect `unavailable`; it never preserves the old epoch optimistically.

Already committed authoritative claims or already delivered artifacts are not fictionally erased by membership transition. A skill, achievement, witnessed contribution, or other surviving claim remains attached to the canonical `SubjectId` with its original source, application membership, alias, role, activity, time, authority, and lifecycle provenance. Ending or replacing the membership ends that relationship's current authority; it does not rewrite the human's history. The claim's independent retention, restriction, correction, revocation, contest, erasure, notice, and recipient-duty contracts still apply. A successor membership inherits no access or presentation right from the predecessor: any surviving claim enters a new passport projection or derivation only through fresh current eligibility, purpose, disclosure, and explanation decisions.

### Binding lifecycle and disposition

Each `ExternalPrincipalRef` or `ApplicationAccountRef` binding has an immutable non-reassigned `BindingId`, exact `MembershipId`, principal/account key, creation cause, monotonic `binding_revision`, membership-local `binding_epoch`, state, and protected predecessor/successor lineage. It is subordinate to exactly one pair-reserving membership; its parent never changes. It has one state:

```text
create -> active | quarantined
active -> quarantined | revoked | transferred
quarantined -> active | revoked | transferred
revoked | transferred -> tombstoned
```

`active` resolves only under current membership/person/application state. `quarantined` resolves no ordinary login but retains the exact uniqueness reservation while conflict, compromise, provider loss, namespace change, or recycling risk is reviewed. `revoked`, `transferred`, and `tombstoned` are terminal and resolve no login; the old binding never changes parent or becomes active again. A transfer atomically terminalizes the source binding and creates or activates an independently proven target binding without moving claims, roles, grants, or sessions.

After terminal leave, the same actual human may prove the same legitimate principal/account key for a successor membership. Identity serializably verifies the predecessor binding is terminal, reacquires the one-active-key reservation, and creates a fresh `BindingId` subordinate to the fresh successor `MembershipId`, with a predecessor link and new binding revision/epoch/proofs. The predecessor record remains terminal and unchanged. Provider-subject recycling is different: the old binding stays quarantined or tombstoned as policy permits, the adapter advances the namespace version or establishes another non-colliding key, and a new-controller create-or-bind review proves the new human; the new controller inherits nothing. Provider deletion/loss records `provider-lost` as the reason and uses `quarantined` when continuity may still be repaired or `revoked` when authority is gone. Binding erasure retains only the minimum protected collision/non-reassignment marker. Every transition advances `binding_epoch` and invokes the same exhaustive dependency fence; terminal binding state is not undone by restore.

## Person and membership creation

OAuth and direct signup both enter one explicit `create-or-bind-membership` ceremony. Authentication first establishes only bounded control of the presented principal/account. It does not prove that the controller is a new human, establish civil identity, admit evidence, authorize graph participation, or confer disclosure authority.

The ceremony then chooses exactly one recorded branch:

1. **Bind existing person.** A currently authenticated controller proves control of an existing `SubjectId`. If no pair-reserving membership exists, the Identity owner atomically creates a new membership and binds the new account/principal if no conflict exists. If a pair-reserving membership exists, the ceremony may link the new binding but returns its current status; it does not create or implicitly reactivate. A separately authorized `reactivate-membership` command is available only for `suspended` as defined above.
2. **Create provisional person.** If the participant represents that they have no RataHQ person and policy permits creation, the Identity owner creates a `provisional` `SubjectId`, one controller grant, one proposed `ParticipationEpoch`, and the first provisional membership bound to that epoch atomically. No membership becomes active until the epoch's complete decision manifest is serializably activated. The ceremony records the proof class, duplicate checks actually performed, residual uncertainty, review/expiry bound, and which bounded local effects remain available before activation.
3. **Quarantine possible duplicate.** If current evidence conflicts or indicates a possible existing person, the candidate person enters `suspected-duplicate` or `contested`; any already created membership is `provisional`, `restricted`, or `suspended` under the exact risk decision, and its bindings are quarantined where control or uniqueness is unresolved. The system neither silently creates an unrestricted second person nor reveals the possible existing record. Local access that does not multiply portable influence may continue only under an explicit risk decision.
4. **Reject or defer.** Missing authority, stale proof, provider uncertainty, uniqueness reservation failure, or unavailable review yields a typed, non-enumerating refusal or `unavailable`; it is never permission to guess.

No branch uses name, email, device, activity, social graph, graph neighbors, or similarity as automatic identity truth. Such signals may only open a privacy-governed duplicate review and cannot by themselves merge people or produce an adverse output. A direct-signup implementation may ask for an existing-account sign-in or recovery challenge before new-person creation, but it cannot force disclosure of unrelated aliases or application memberships.

## Canonical-person continuity, control, cases, and data disposition

The complete authoritative model is the separate [canonical-person continuity, control, identity-case, and data-disposition contract](canonical-person-continuity-control-and-data-disposition.md). There is no combined person-status enum. The permanent root has only `provisional`, `canonical`, `superseded`, `refused`, and `retired` dispositions; exit or erasure never changes a canonical root into a whole-person tombstone. Current controller eligibility uses the complete `PersonControlRisk` and `ControllerGrant` lifecycles. Suspected duplicate, merge, erroneous-merge split, and controller-transfer questions use separately keyed `IdentityResolutionCase` aggregates. Retention and erasure use field/object-scoped `PersonDataDisposition` records.

A minimized or erased optional payload may coexist with a canonical root, enabled control, and an active successor participation epoch; ordinary effects may proceed only without reconstructing or requiring erased material. Conversely, an active participation epoch cannot bypass suspended, recovery-held, or uncontrolled person control. All person-mediated effects use the one exact current-effect predicate in the canonical contract. Merge authorization and split authorization are case dispositions applied through atomic manifests, never person-control states.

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

## Membership and binding dispositions

All transitions are idempotent, causally linked, and effect-time reauthorized.

| Transition | Preconditions and result |
| --- | --- |
| **Link** | A current person controller and fresh exact account/principal proof authorize adding a binding to the existing application membership. Atomic uniqueness prevents another subject or membership from owning it. |
| **Join application** | `create-membership` allocates the sole pair-reserving membership after current account control, person control or new-person ceremony, exact current `ParticipationEpochId`, application policy, notice, and registry tenant revalidation. It may enter `active` only under that active epoch; before epoch activation it remains `provisional`. It does not import the application's roles as RataHQ authority and never substitutes for `reactivate-membership`. |
| **Reject** | Records cancellation, insufficient proof, prohibited purpose, stale ceremony, or policy refusal without a membership/binding. Rejection is not fraud evidence. |
| **Conflict** | Quarantines an account/principal already bound elsewhere, contradictory controller proof, namespace change, or uncertain uniqueness. It reveals no other person and never auto-merges. |
| **Unlink principal** | Revokes resolution and dependent sessions through one principal after step-up and consequence-aware confirmation. The application membership and person remain unless separately transitioned. |
| **Leave application** | Commits `active|restricted|suspended|provisional -> leaving`, immediately fences new effects, revokes or quarantines every binding, performs the exhaustive epoch/dependency protocol, then closes as `terminated`. It does not delete the person or memberships in other applications. A later join creates a successor membership and handle. |
| **Transfer binding** | Moves one account/principal only after source and target control or governed adjudication, using atomic revoke-then-reserve. It transfers no claims, standing, consent, or other membership. |
| **Recovery** | Restores bounded control through new authenticator and binding epochs. It may support a separately authorized `suspended -> active|restricted` reactivation, but cannot create another person, establish duplicate identity, transfer or revive a terminal membership, merge/split, admit evidence, or disclose data. |
| **Provider deletion/reassignment** | Revokes or quarantines only the affected binding, advances `binding_epoch` and namespace version where continuity is uncertain, and requires fresh reviewed proof. If no safe control path remains or recycling risk affects the relation, the membership becomes `suspended`; a recycled account inherits no membership, handle, session, OAuth artifact, event cursor, projection, or claim authority. |
| **Compromise/suspension** | Advances membership/binding/credential epochs, enters `suspended` when membership-wide authority is unsafe, revokes affected authenticators and sessions, and performs the exhaustive dependency protocol. Fresh reviewed remediation may reactivate this nonterminal membership; terminal state is never restored. |
| **Tenant-change successor application** | Registry leaves old ownership immutable and creates a successor `ApplicationId`. Every pair-reserving old-app membership is fenced: `leaving` completes as `terminated`, while another nonterminal state becomes `superseded` when the reviewed successor path applies or closes through `leaving -> terminated`. A membership in the successor application requires fresh create-or-bind, a new `MembershipId` and handle, and explicit proof for every rebound account/principal. No credential, role, grant, token, subscription, cursor, projection, or idempotency coordinate crosses automatically. |
| **Application suspension/deletion** | Reversible registry suspension drives affected memberships to `suspended` after epoch fencing; reinstatement requires explicit membership reactivation. Decommission or deletion drives them through `leaving -> terminated`, or `superseded` when an expressly registered successor and reviewed rebind exists. Application restore cannot resurrect them. |
| **Person merge** | For each application, if the continuing `SubjectId` already has a `provisional`, `active`, `restricted`, or `suspended` membership, that membership remains current with advanced epochs and an eligible duplicate membership becomes `superseded`; each binding is individually rebound or quarantined. If the continuing pair reservation is `leaving`, it must finish as `terminated` before any successor create. Otherwise an eligible old membership becomes `superseded` and a fresh successor membership/handle is created for the continuing person. A `leaving` source finishes termination, and terminal sources remain historical. No role, grant, claim, token, subscription, or projection transfers implicitly. |
| **Erroneous-merge split** | Every membership and binding is individually assigned. A `provisional`, `active`, `restricted`, or `suspended` membership proven to remain with its current human may stay current only with advanced epochs and exhaustive invalidation; a relation assigned to another human uses an eligible superseded predecessor plus new successor membership/handle. `leaving` completes termination, terminal records remain historical, and ambiguous relations remain suspended or quarantined. |
| **Exit and re-entry** | Exit moves the exact participation epoch through `active -> exiting -> exited` and every bound live membership through `leaving -> terminated`; independent retained claims follow their own authority. Re-entry creates one fresh successor `ParticipationEpochId` and never reactivates terminal memberships: each approved application relation is a fresh successor create-or-bind with new ID, handle, grants, event coordinates, and projections bound to the new epoch. |
| **Restore** | Restore reconciles every `PersonContinuityRoot`, `PersonControlRisk`/terminal `ControllerGrant`, `IdentityResolutionCase`, field/object `PersonDataDisposition` and highest person invalidation coordinate, then every participation epoch/revision/state/tombstone, membership/binding/application epoch and successor lineage before serving. It cannot choose an older enabled/retained fact, lower an epoch, select two reserving participation epochs, turn a terminal state current, restore a revoked binding, reuse an ID/handle, reconstruct erased payload, or make a dependent session/OAuth/event/projection current. Missing reconciliation is `unavailable`. |
| **Erasure/tombstone** | A pair-reserving membership first closes through `leaving -> terminated` (or becomes `superseded` under an identity repair). Authorized erasure then permits `terminated|superseded -> tombstoned`, removing prohibited content while retaining only purpose-bounded collision/non-reassignment markers, terminal disposition, epochs, authority, and repair lineage. Tombstones are not searchable profiles. |

## Presentation aliases and privacy

One human may use many names, pseudonyms, roles, and application-local profiles without receiving multiple canonical people. A `PresentationAlias` is subordinate to one `SubjectId` and scoped to an application, recipient, community, or purpose. Its relation to other aliases is protected identity-linkage data. Applications receive only the current relation's opaque `ApplicationMembershipHandle`; ordinary recipients see only the authorized alias and material. The canonical `SubjectId`, `ParticipationEpochId`, internal `MembershipId`, other aliases, other application memberships, and duplicate-review state are not disclosed or made inferable through values, availability, errors, timing, counts, explanations, webhook identifiers, logs, exports, or support tools.

Canonical human continuity may be used internally only for the exact constituted purposes that require it: preventing two active canonical records after adequate adjudication, routing subject rights, and enforcing authorized influence integrity. It does not authorize an ambient dossier or cross-application discovery. A hidden alias or membership never changes a recipient's projection unless the person or another valid right-holder authorizes the required scope. Pseudonymity remains legitimate; the difference is that aliases are privacy surfaces of one person record rather than additional canonical people.

## Resolution contract

Resolution accepts a verified adapter result plus `ApplicationId`; obtains its current non-null owning `TenantId` from the registry; constructs the exact versioned principal/account key; and returns one of `resolved-membership`, `unbound`, `provisional`, `restricted`, `suspended`, `leaving`, `terminated`, `superseded`, `tombstoned`, `suspected-duplicate`, `contested`, `provider-unavailable`, or `namespace-unsupported`. Success returns only the current `ApplicationMembershipHandle`, membership state/epoch, binding epoch, bounded participation-epoch status, and authority authorized for that caller. It never returns `SubjectId`, `ParticipationEpochId`, or `MembershipId` externally. A terminal result never returns the old handle as current and can only route an authorized successor/rejoin ceremony. `unbound` starts no implicit person, epoch, or membership. Conflict states disclose neither another `SubjectId` nor whether a second application account exists.

Provider outage, stale issuer metadata/keys, ambiguous issuer, missing registry ownership, unsupported scope, suspected account recycling, failed reservation, or cache disagreement fails closed. Positive and negative caches are keyed by exact application, tenant, issuer, scope tag/value, namespace version, person epoch, membership epoch, and binding state. Every authoritative identity transition invalidates them and all dependent authorization material within a declared measured bound.

## Audit and required production evidence

Audit records actor, application and registry-resolved tenant, protected person reference, membership, transition, before/after state, ceremony, proof/assurance class, policy and identity epochs, decision, reason category, dependency invalidations, causation, and time. It excludes reusable credentials, raw tokens, recovery secrets, biometric material, unnecessary provider attributes, and cross-application aliases not needed for the audit purpose. Linkage-audit access is separately authorized and audited.

Before implementation can be called production-ready, evidence must include:

- model and concurrency tests for every listed legal and illegal membership transition, direct signup, OAuth create-or-bind, invitation, login, duplicate join, link, conflict, unlink, leave/rejoin, suspend/reactivate, transfer, recovery, provisional expiry, suspected duplicate, contest, merge, split, tenant-change successor, application suspension/deletion, provider deletion/reassignment, compromise, exit/re-entry, erasure, old-handle replay, retry, crash, restore resurrection, and race;
- uniqueness tests across primary storage, replicas, failover, backup/restore, migration, cache, and delayed events for both exact principals and (`SubjectId`, `ApplicationId`) membership;
- paired privacy tests proving two applications cannot correlate a person through handles, delivery IDs, errors, timing, support, logs, or exports and cannot enumerate other memberships or duplicate cases;
- hostile signup tests for email/username reuse, provider subject recycling, session swapping, account takeover, stolen invitation, link CSRF/replay/mix-up, malicious issuer metadata, scope confusion, application/tenant confusion, and duplicate creation under retry;
- merge/split fault tests proving no silent authority copy, no mixed-human claim laundering, exact session/token revocation, exhaustive dependency invalidation, rebuild from authoritative assignments, correction notices, appeal, and remedy; and
- an identity assurance evaluation that states false-merge and missed-duplicate limits, subgroup harms, operator/adjudicator abuse, residual Sybil risk, review latency, and the precise claims the technology cannot make.

## Release-blocking failures

Release is blocked by any route that treats a `SubjectId` as a persona rather than one human; knowingly permits one human to operate multiple unrestricted canonical IDs; treats a name/email/device/graph match as identity truth; silently creates, merges, splits, or reassigns a person; lets Registry or any non-Identity owner mutate `ApplicationMembership`; allows an OAuth/direct-signup account to bind two active people; creates multiple pair-reserving memberships for one person/application pair; conflates create with reactivate; reactivates a terminal membership or reuses its ID/handle; exposes canonical or cross-application identifiers; omits application or registry-owned tenant from uniqueness and authorization; introduces `InstallationId` as a competing authority; lets application credentials create or link a human without subject ceremony; lets recovery bypass duplicate/merge/split safeguards; incompletely fences sessions, OAuth artifacts, event state, or projections after an epoch change; moves claims or grants implicitly; or leaves derived state valid after a material identity repair.

## Technology-selection boundary

This contract selects the referent, cardinalities, owners, states, authority boundaries, privacy, failure behavior, and proof obligations. It does not claim perfect biometric/civil uniqueness and does not select an identity vendor, proofing provider, OAuth/passkey library, database constraint, matching model, cryptographic suite, workflow engine, or programming language. Provider-specific logic remains behind versioned adapters.

## Standards used as mechanism references

- [OpenID Connect Core 1.0](https://openid.net/specs/openid-connect-core-1_0.html) defines issuer-scoped subjects and pairwise identifiers. It supplies account-control vocabulary, not RataHQ person uniqueness or linkage authority.
- [OAuth 2.0 Security Best Current Practice, RFC 9700](https://www.rfc-editor.org/rfc/rfc9700.html) informs PKCE, issuer mix-up defenses, exact redirect matching, replay protection, and audience restriction.
- [Web Authentication Level 3](https://www.w3.org/TR/webauthn-3/) documents relying-party-scoped public-key authentication; it does not establish that one credential equals one human.
