# RataHQ OKF 0.2 — final cold adversarial identity and integration review

## Review identity

- **Repository:** `/Users/laptopdp/Developer/sabrang/ratahq`
- **Reviewed commit:** `7f2351bbbef5028b0c7a2d5f62111573f28aa3e1`
- **Branch observed:** `main`
- **Review posture:** fresh, independent, cold, adversarial, read-only
- **Review date:** 2026-08-28, Asia/Jakarta
- **Repository mutation:** none
- **Primary question:** Does the exact clean repair commit coherently establish one canonical RataHQ `SubjectId` per actual human, many application memberships/accounts per human through OAuth or direct signup, one immutable tenant owner per application identifier, one Operation authority, disjoint human/workload OAuth, and recipient-safe event evolution with no unresolved Blocker or Major?

## Verdict

**Not ready for the next conceptual-architecture phase.**

The second repair successfully closes every previously reported Blocker and the central human/application model is now materially coherent. One canonical `SubjectId` denotes one actual human; duplicate uncertainty remains explicit rather than becoming a persona model; one human can have many application memberships; application-visible handles are scoped; every `ApplicationId` has one immutable owning `TenantId`; and `InstallationId` is rejected as authority. The canonical Operation model is now singular across the inspected consumers. The subjectless workload OAuth family, frozen event enrollment, subscription-scoped reconciliation coordinates, and ordinary-data/control-notice separation are also much stronger.

Four unresolved Major defects remain, however:

1. an active authority-plane card assigns unqualified `membership` to the Registry, contradicting the canonical Application-membership owner;
2. the central `ApplicationMembership` aggregate has cardinalities and transitions but no normative lifecycle state machine, leaving termination, rejoin/reactivation, identifier reuse, and dependency fencing ambiguous;
3. the supposedly complete human OAuth family permits `consent/mandate` without defining a human mandate aggregate and has no successful terminal state for an authorization transaction after code redemption; and
4. the independent mandatory control-notice channel does not define the authoritative delivery coordinate/profile that replaces or survives the ordinary data subscription it is explicitly distinct from.

These defects are bounded and repairable. None reopens the rejected installation model, the old multiple-persona doctrine, the prior Operation Blocker, or the workload fake-subject defect. But each forces a future implementer to invent authority, state, or security semantics at a load-bearing seam. The exact-commit semantic gate therefore cannot close yet.

## Finding counts

| Severity | Count | IDs |
| --- | ---: | --- |
| Blocker | 0 | none |
| Major | 4 | `RIR-M01` through `RIR-M04` |
| Minor | 3 | `RIR-m01` through `RIR-m03` |
| Note / non-finding | 5 | `RIR-N01` through `RIR-N05` |

**Unresolved Blocker IDs:** none

**Unresolved Major IDs:** `RIR-M01`, `RIR-M02`, `RIR-M03`, `RIR-M04`

---

## Findings

### RIR-M01 — Major — Application-membership ownership is still split between Registry and Identity

#### Evidence

The canonical vocabulary defines **Application membership** as the authoritative relation between one `SubjectId` and one `ApplicationId`:

- `knowledge/vision/vocabulary.md:19-24`

The dedicated identity contract makes the Identity owner the singular writer of the membership aggregate keyed by `MembershipId`:

- `knowledge/architecture/identity-context-and-external-account-binding.md:23-34`
- specifically lines 27-30.

The current module map agrees:

- Registry owns application identity, immutable tenant ownership, OAuth clients, workload principals, credentials, quotas and configuration;
- Identity owns OAuth/direct-signup application-membership bindings and privacy-preserving handles.

Evidence:

- `knowledge/architecture/system-context-and-module-map.md:53-58`
- `knowledge/architecture/module-interface-catalog.md:47-65`

But another active normative architecture card states:

> the registry owns tenant and application identity, membership, capabilities, credentials by reference, configuration, and lifecycle

Evidence:

- `knowledge/architecture/authority-state-and-computation-planes.md:30-39`, especially line 34.

Under the repository's canonical vocabulary, unqualified “membership” means the human-to-application aggregate, not merely the immutable `ApplicationId -> TenantId` ownership relation. The next bullet then gives Identity only `SubjectId`, external-principal bindings, handles, control grants, conflicts, and identity lifecycle; it omits the application-membership aggregate. This is an active split-owner statement, not historical review prose.

The repaired checker does not inspect this card in its `membership-and-application-owner` inventory:

- `scripts/check_integration_protocol_repair.py:55-72`
- the inventory at lines 66-69 includes Identity, Session, Registry, Decision, Vocabulary, Authoritative State, and Module Catalog, but not `authority-state-and-computation-planes.md`.

#### Consequence

An implementer following the planes card can place membership creation, status, roles, termination, or restoration under the Registry, while the Identity contract places the same aggregate and its handles under Identity. That changes:

- whether a tenant/application administrator can create or terminate a human membership;
- which transaction owns (`SubjectId`, `ApplicationId`) uniqueness;
- which owner advances `membership_epoch` and invalidates sessions/OAuth grants;
- which restore path can reactivate membership state;
- whether registry transfer or decommission can rewrite a person's relation; and
- which audit and remedy authority is accountable.

The contradiction is especially dangerous because the repository correctly insists elsewhere that each authority has one owner.

#### Required repair

1. Replace the planes-card registry bullet with exact registry-owned concepts, for example tenant/application registration, immutable tenant ownership, client/workload-principal registration, credentials, capabilities, configuration and lifecycle.
2. Add the `ApplicationMembership` aggregate, `MembershipId`, application-account/principal bindings, handles and membership lifecycle explicitly to the Identity bullet.
3. Add `authority-state-and-computation-planes.md` to the declared membership/owner consumer inventory.
4. Add an additive mutation that reassigns application membership to Registry or another module and require failure.
5. Search every active card for unqualified `membership` ownership and distinguish tenant-to-application ownership from human Application membership.

#### Closure evidence

- Exactly one active module owns the Application-membership aggregate and every mutation.
- Registry ownership language cannot be read as owning human membership.
- The new mutation fails when rival ownership is inserted.
- A fresh review finds no second writer or ambiguous owner.

---

### RIR-M02 — Major — The canonical ApplicationMembership has no normative state machine or rejoin identity rule

#### Evidence

The identity contract correctly defines the aggregate key and cardinalities:

- one membership binds one `SubjectId` to one `ApplicationId`;
- one (`SubjectId`, `ApplicationId`) pair has at most one active membership;
- one membership may retain bindings/authenticators/roles/aliases;
- applications receive a scoped `ApplicationMembershipHandle` rather than `MembershipId`.

Evidence:

- `knowledge/architecture/identity-context-and-external-account-binding.md:23-32`
- `knowledge/architecture/identity-context-and-external-account-binding.md:53-63`

The same card says each membership records a **lifecycle state**, effective/expiry time, and transition provenance:

- `knowledge/architecture/identity-context-and-external-account-binding.md:63`.

It lists transition-shaped prose for Join, Reject, Conflict, Unlink principal, Leave application, Transfer binding, Recovery, Provider deletion/reassignment, Compromise/suspension, and Tombstone:

- `knowledge/architecture/identity-context-and-external-account-binding.md:113-129`.

But it never defines the membership's states, legal transitions, terminal states, reactivation rules, or valid combinations with binding/person/application state. The only explicit state machine in the card is the **person** state machine at lines 78-92.

This omission now conflicts with adjacent exactness claims:

- `knowledge/vision/vocabulary.md:21` says `MembershipId` is never reused after termination.
- `knowledge/trust/re-entry-after-exit.md:48` says return “may create or reactivate” specifically authorized application memberships.
- `knowledge/architecture/multi-application-integration-protocol-decision.md:59` says membership is a durable state machine.
- `knowledge/architecture/multi-application-integration-protocol-decision.md:118` says each lifecycle exposes its own state, notice, contest and remedy.
- `knowledge/architecture/authentication-session-and-recovery.md:51,68,72-80` depends on membership state and epoch for session issuance, leave, recovery and quarantine.
- `knowledge/architecture/oauth-delegation-and-grant-lifecycle.md:70-74,90-94` depends on current membership/binding state at OAuth cuts.

No current card answers whether:

- `Leave application` is terminal or reversible;
- a return reactivates the old `MembershipId` or creates a successor;
- a terminated `ApplicationMembershipHandle` remains a tombstone, is restored, or is replaced;
- a suspended membership can return to active while a terminated one cannot;
- application decommission, tenant-change succession, merge/split, and provider loss terminate, suspend, or supersede membership;
- two historical memberships for the same (`SubjectId`, `ApplicationId`) may exist if only one is active; or
- rejoin invalidates every old session, grant, token, subscription, cursor and disclosure coordinate before a successor becomes active.

#### Consequence

The system can satisfy “at most one active membership” in mutually incompatible ways. One implementation may resurrect old grants and handles by reactivating the same aggregate; another may create a new aggregate but accidentally violate uniqueness or reconnect old provider bindings; a third may reuse a terminated public handle despite the non-reassignment rule. This directly affects the user's core “one human, many app memberships” model.

#### Required repair

1. Publish one normative membership state machine, separate from person and principal-binding state.
2. Define states such as proposed/provisional, active, restricted, suspended, leaving, terminated, superseded and tombstoned only if each has a precise meaning and transition rule.
3. State which states count as “active” for (`SubjectId`, `ApplicationId`) uniqueness.
4. Define rejoin: whether only a nonterminal suspended membership can reactivate, and whether a terminated membership always yields a successor `MembershipId` and new public handle.
5. Define the old/new membership and binding disposition for tenant-change successor application, person merge/split, provider recycling, application deletion, exit/re-entry, compromise, restore and erasure.
6. Define mandatory epoch advances and dependent session/OAuth/event/projection invalidation at every material transition.
7. Add model and race mutations for leave/rejoin, suspend/reactivate, duplicate join, old-handle replay, restore resurrection and successor rebinding.

#### Closure evidence

- Every membership state and transition is enumerable and owned.
- “Create” and “reactivate” are disjoint, testable operations.
- A terminated ID/handle never becomes current again unless the selected model explicitly proves that termination was not terminal.
- Session and OAuth cuts consume the same membership state/epoch.

---

### RIR-M03 — Major — The human OAuth family is not complete: human mandate authority is undefined and successful transactions never terminate

#### Evidence

The OAuth card promises exactly two complete disjoint families and says the human family uses an authenticated human plus explicit `consent/mandate`:

- `knowledge/architecture/oauth-delegation-and-grant-lifecycle.md:18-27`, especially line 22.

The aggregate table defines `ConsentDecision`, but no `HumanMandateDecision` or generic human mandate aggregate:

- `knowledge/architecture/oauth-delegation-and-grant-lifecycle.md:29-43`.

Nevertheless the human `AuthorizationGrant` binds `consent/mandate`:

- line 37.

The human issuance/refresh cut revalidates `consent/mandate`:

- line 72.

The system map repeats that the human flow records exact `consent/mandate`:

- `knowledge/architecture/system-context-and-module-map.md:75-81`, especially line 79.

The decision card, however, inventories the human family as Transaction/PAR, `ConsentDecision`, `AuthorizationGrant`, code and refresh family, with workload mandate explicitly separate:

- `knowledge/architecture/multi-application-integration-protocol-decision.md:110-116`.

Therefore either:

- human OAuth is consent-only and `/mandate` is an undefined alternative; or
- human delegation may be based on an institutional/legal/guardian mandate, in which case the aggregate, grantor authority, subject notice/contest, cardinality, lifecycle, expiry, revocation and current-authority cuts are missing.

A second lifecycle hole appears in the authorization transaction state machine:

- `knowledge/architecture/oauth-delegation-and-grant-lifecycle.md:47-63`.

`code-issued` is listed as nonterminal. Terminal transaction states are `denied`, `cancelled-before-code`, `expired`, `superseded`, and `contested`. There is no successful `completed`/`redeemed` terminal transaction state and no explicit transition after the code's atomic successful redemption. The `AuthorizationCode` itself becomes `redeemed`, but its parent transaction remains nonterminal indefinitely unless later expired or superseded, neither of which accurately states successful completion.

The checker requires many workload artifacts and cuts but does not require a human mandate disposition or a successful terminal human transaction:

- `scripts/check_integration_protocol_repair.py:293-368`.

#### Consequence

For the undefined mandate branch, an implementer must either silently treat an administrator/policy record as human consent, invent an unowned human-mandate record, or reject a path the card says is selected. For the transaction lifecycle, retention, restore, contest, idempotency, and authorization-code replay logic cannot distinguish a successfully completed ceremony from an indefinitely open `code-issued` transaction.

This is not the former workload-subject defect; the workload branch is well separated. It is an incomplete human-family authority and lifecycle.

#### Required repair

1. Choose one explicit human authority rule:
   - consent-only for ordinary human delegation; or
   - consent plus a separately named and fully governed `HumanDelegationMandateDecision` variant.
2. If mandate is selected, define its semantic grantor, subject relationship, exact authority, cardinality, lifecycle, notice/contest/remedy, expiry, revocation, retention, restore and current-authority cuts. It must never be confused with `WorkloadMandateDecision`.
3. If consent-only is selected, remove every human `consent/mandate` phrase and make `ConsentDecision` exact.
4. Add a successful terminal `AuthorizationTransaction` disposition reached atomically with or causally from successful code redemption, or explain a different exact terminal model.
5. Define how denial, contest, code expiry, successful redemption, grant supersession and transaction retention interact without resurrecting a code or grant.
6. Add state-machine mutations for undefined human mandate and missing successful terminal transaction.

#### Closure evidence

- Every selected human authority source has one named aggregate, semantic grantor, lifecycle and cut.
- Every accepted human authorization transaction reaches exactly one accurate terminal disposition.
- Restore cannot turn a completed/redeemed transaction back into `code-issued` or issue another code.

---

### RIR-M04 — Major — The independent control-notice channel lacks an exact post-subscription delivery identity and verification contract

#### Evidence

The ordinary webhook profile is exact:

- every delivery signs the raw body, registered public target, `subscription_id`, and per-attempt `delivery_id`;
- receiver inbox keys bind source, subscription, event and attempt;
- target reconstruction, signing metadata, key rotation, replay and SSRF behavior are fixed.

Evidence:

- `knowledge/architecture/event-delivery-security-and-control-notices.md:23-88`
- `knowledge/architecture/application-api-and-event-contract.md:54-70`.

The mandatory control-notice channel is explicitly **distinct from a data subscription** and must remain deliverable after ordinary subscription suspension/revocation/deletion:

- `knowledge/architecture/event-delivery-security-and-control-notices.md:128-140`.

Its authority is the former recipient relationship rather than the revoked data grant:

- line 134.

Its payload has a notice ID, application/environment, prior disclosure/receipt handle, reason, required action, time/deadline, schema, and remedy route:

- line 136.

But the card does not define:

- whether a control notice uses the former ordinary `subscription_id`, a separately registered notice-channel ID, or the prior disclosure receipt as its signed routing identity;
- how a receiver validates a notice when its ordinary subscription is suspended, revoked, deleted, or no longer configured;
- the durable inbox deduplication key for notice-level identity versus attempt-level `delivery_id`;
- whether the same RFC 9421 profile and key metadata are mandatory for notices and, if so, what value occupies the required signed `ratahq-subscription-id` header;
- how notice endpoint/key rotation is authorized after the ordinary application credential or subscription is revoked;
- how shared endpoints distinguish an ordinary data subscription from a post-revocation notice obligation; or
- what survives deletion so receiver verification can remain fail-closed without restoring ordinary data authority.

Line 140 says a purpose-bounded recipient contact/delivery coordinate is preserved, but does not name its type, scope, uniqueness, signing binding or receiver lookup semantics. Line 144 defines separate typed acknowledgement/remedy, but not the delivery/inbox identity that makes the notice authentic and replay-safe.

The application contract says “Every delivery” binds `subscription_id` and `delivery_id` at line 60, while the notice owner says the notice obligation is distinct from a data subscription at line 132. The relationship between those two assertions is unresolved.

#### Consequence

One implementation may keep using a revoked subscription as if it still authorizes delivery; another may send notices without the exact subscription-bound signature; another may create an ad hoc endpoint/key path outside the registry and SSRF profile; and a receiver may be unable to distinguish a fresh stop-use/delete instruction from a replay or a notice intended for another former relationship. A forged or misrouted negative instruction can itself cause consequential deletion or denial.

#### Required repair

1. Define one authoritative control-notice delivery channel or retained former-recipient coordinate, with one owner and immutable application/environment/recipient binding.
2. State whether it is a successor/variant of `subscription_id` or a separate `notice_channel_id`; do not leave the wire header ambiguous.
3. Define signed components, notice ID, per-attempt delivery ID, target/key metadata, replay window, durable inbox keys, shared-endpoint separation and acknowledgement semantics.
4. State how suspension, revocation, application deletion, endpoint loss, key compromise, restore, expiry and operator/remedy fallback affect the channel without restoring data access.
5. Add conformance fixtures for a signed notice after grant revocation, after ordinary subscription suspension, after application endpoint deletion, under shared endpoint, under old-key replay, and through restore.

#### Closure evidence

- A receiver can authenticate, route and deduplicate a mandatory notice without consulting an active ordinary data grant.
- The delivery coordinate cannot authorize ordinary catch-up.
- Deleted/revoked ordinary state cannot make notice delivery unsigned, ambiguous, or fail-open.

---

### RIR-m01 — Minor — “Every request and durable record” overstates the application/client/grant shell

The integration decision says every request and durable record resolves an exact registered application, owning tenant, environment, client and current authority grant:

- `knowledge/architecture/multi-application-integration-protocol-decision.md:22-35`, especially line 25.

That is too broad for the rest of the architecture. Canonical person records are not application-owned; root/genesis records precede ordinary application context; internal lifecycle/control obligations may outlive a client/grant; source claims and constitutional records can have different authority shapes; and workload versus human requests do not share the same grant type. The later request-envelope and `RequestContext` text is more careful about subjectless markers and context applicability.

Required repair: scope the sentence to external application API requests and application-integration records, or say each record carries exactly the coordinates applicable to its owner while every application-mediated record carries immutable application/tenant/environment and applicable client/authority coordinates. Do not make a `ClientId` or grant mandatory on canonical human/root/source records merely to satisfy a shell slogan.

---

### RIR-m02 — Minor — Restore still uses stale “SubjectId plurality/non-correlation” language

The consistency/restore card says restored-state validation proves:

> ... exact external-principal uniqueness, `SubjectId` plurality/non-correlation, and controller/binding epochs

Evidence:

- `knowledge/architecture/consistency-and-failure-model.md:146-160`, especially line 153.

After the user correction, plurality belongs to application memberships and presentation aliases beneath one canonical human. `SubjectId` itself is protected/internal; application-scoped handles and aliases carry the non-correlation property. “SubjectId plurality” can be read as the old multiple-context doctrine or as an undefined population property.

Required repair: replace it with exact restore obligations: one-human canonical intent plus explicit provisional/suspected-duplicate/merge/split dispositions, exact principal and membership uniqueness, and cross-application handle/alias non-correlation.

---

### RIR-m03 — Minor — Checker and gate evidence overstate consumer coverage and a membership check

The checker honestly says it provides textual/structural alarms, not semantic proof:

- `scripts/check_integration_protocol_repair.py:1-8`.

Its inventory comment says a card making a normative claim must be added:

- lines 55-57.

But obvious current consumers are omitted:

- membership ownership omits `authority-state-and-computation-planes.md`, which contains `RIR-M01`;
- Operation state omits `authoritative-state-and-lifecycle.md`, despite its aggregate table and command rules;
- membership lifecycle consumers such as `re-entry-after-exit.md` are not inventoried;
- control-notice signing/identity has no dedicated declared inventory or mutation.

The root gate language is mostly careful about “declared consumers,” but `PLAN.md:386` says the checker now declares **every current consumer inventory**, which is false. `GATES.md:368` also says the membership checker verifies provisional duplicate handling, merge/split and current authentication limits, while `--check membership` primarily checks cardinality/naming/owner phrases; merge/split is checked under the separate identity path.

Required repair: expand the inventories, add topic-specific discovery rules or at minimum a reviewed generated occurrence list, add the missing mutations, and make each gate say exactly which command proves which property. Independent review must remain the semantic gate.

---

## Non-findings and retained strengths

### RIR-N01 — Note — The one-human/many-application-membership ontology is now coherent

The dominant current doctrine is clear and internally responsible:

- one canonical `SubjectId` denotes one actual human;
- one human is intended to have at most one active canonical ID;
- imperfect proof produces provisional, suspected-duplicate, contested, merge and erroneous-merge split states;
- duplicate suspicion is protected and non-adverse by itself;
- aliases, accounts, authenticators and memberships are subordinate surfaces, not extra people;
- application-scoped handles prevent ordinary cross-app correlation;
- merge/split preserves provenance and invalidates affected sessions, grants, graphs, projections and deliveries.

Primary evidence:

- `knowledge/architecture/identity-context-and-external-account-binding.md:15-168`
- `knowledge/vision/vocabulary.md:17-24`
- `knowledge/trust/identity-and-influence-plurality.md:16-65`
- `knowledge/passport/identity-plurality.md:16-26`
- `knowledge/trust/re-entry-after-exit.md:16-77`
- `knowledge/architecture/authentication-session-and-recovery.md:16-105`.

No active non-reference card was found that legitimizes deliberate multiple canonical personas for one human. Historical references retain the old doctrine as immutable review evidence and current decision cards mark it superseded.

### RIR-N02 — Note — One application/one immutable tenant/no Installation is coherent

The active model consistently says:

- every `ApplicationId` has exactly one immutable owning `TenantId`;
- a standalone application receives a singleton tenant;
- a product serving several tenants registers separate tenant-owned applications;
- tenant change creates a successor `ApplicationId` rather than mutating ownership;
- old credentials, grants, memberships, handles, subscriptions and idempotency coordinates do not authorize the successor; and
- `InstallationId` and product-family labels are non-authoritative.

Primary evidence:

- `knowledge/architecture/tenant-and-application-registry.md:15-110`
- `knowledge/architecture/multi-application-integration-protocol-decision.md:37-59`
- `knowledge/architecture/identity-context-and-external-account-binding.md:23-34,53-64`
- `knowledge/architecture/authoritative-state-and-lifecycle.md:23-34`.

No active installation aggregate or many-tenant `ApplicationId` was found outside preserved historical reviews.

### RIR-N03 — Note — The singular Operation repair closes the prior Blocker

The dedicated Operation card now owns:

- one `OperationId` and exact idempotency scope;
- semantic fingerprint;
- phase, effect knowledge and final outcome as orthogonal canonical fields;
- valid combinations and legal transitions;
- unknown commit/reconciliation;
- cancellation annotation;
- atomic and independent-item batch composition;
- transport projection;
- retention and non-reconstructive tombstone.

The integration decision, application contract, system map, module catalog, persistence, consistency and scenarios now link to that model and reject the previously rival enums. I found no active second writable Operation state vocabulary. Generic domain/read/batch outcomes remain distinguishable from Operation state.

Primary evidence:

- `knowledge/architecture/operation-receipt-and-effect-lifecycle.md:16-162`
- `knowledge/architecture/multi-application-integration-protocol-decision.md:84-96`
- `knowledge/architecture/application-api-and-event-contract.md:26-46`
- `knowledge/architecture/authoritative-state-and-lifecycle.md:23-29,46-67`
- `knowledge/architecture/consistency-and-failure-model.md:109-130`.

### RIR-N04 — Note — Subjectless workload OAuth is now complete enough at the conceptual boundary

The workload family has:

- a registered non-human `WorkloadPrincipal` and `OAuthClient` owned by Registry;
- a `WorkloadMandateDecision`, `WorkloadAuthorizationGrant`, `ClientCredentialsTransaction`, and tagged `AccessTokenRecord` owned by Authority;
- exact application/tenant/environment/audience/resource/action/purpose bindings;
- mandate/grant creation, token issuance, introspection/revocation and protected-effect cuts;
- no fake/null `SubjectId`, membership, human consent, refresh family or variant conversion;
- client authentication that never self-authorizes; and
- suspension, transfer, compromise, retirement, restore and retention treatment.

Primary evidence:

- `knowledge/architecture/oauth-delegation-and-grant-lifecycle.md:20-126`
- `knowledge/architecture/authentication-and-cryptographic-stack-decision.md:79-94`
- `knowledge/architecture/multi-application-integration-protocol-decision.md:106-118`.

`RIR-M03` concerns the human family, not a regression in the workload repair.

### RIR-N05 — Note — Ordinary event/evolution semantics and rejected-review preservation are strong

The ordinary event path now has internal-ID nondisclosure, subscription-scoped external IDs, fresh attempt IDs, exact signature components, trusted target reconstruction, metadata/key lifecycle, connection-time SSRF controls, frozen wildcard resolution, scoped revision/stream/sequence/cursor, contiguous gap detection, bounded current-authority catch-up, terminal current-state/tombstone/unavailable closure, unknown-version quarantine, and finite non-reconstructive schema-coordinate retention.

The remaining Major concerns only the independent control-notice channel's own post-subscription delivery identity/profile.

Both rejected reviews are preserved exactly:

- `ratahq-okf-0.2-integration-protocol-cold-review-b9a542c.md`: 329 lines, SHA-256 `55d2493b7366f82fbd4548efd4ecf3b3f3438e481a96d2bb3edd2b4ffd947103`.
- `ratahq-okf-0.2-identity-integration-cold-review-3a7db4e.md`: 682 lines, SHA-256 `102dfae0ba246db0523005905c6831d00a94f5fdf7cf10ea9f06a9ed3279525f`.

Their reconciliations contain one disposition row per finding/note and correctly preserve their rejected verdicts. This current report does not treat either prior rejection as passing evidence.

---

## Required audit matrices

### Canonical human and application-membership matrix

| Question | Result | Evidence / caveat |
| --- | --- | --- |
| Does one canonical `SubjectId` denote one actual human? | Pass | Identity card lines 17-21; vocabulary line 19. |
| Is one human intended to have at most one active canonical ID? | Pass | Explicit intent with epistemic limitation; duplicates are defects/review states. |
| Are aliases or app accounts separate people? | Pass: prohibited | Presentation aliases and memberships are subordinate. |
| Can one human belong to many applications? | Pass | Membership cardinality and OAuth/direct-signup create-or-bind. |
| Is one (`SubjectId`,`ApplicationId`) active membership unique? | Pass | Explicit at-most-one-active rule. |
| Is an exact external/application account key unique? | Pass | Exact versioned namespace reservation. |
| Are app handles non-correlating? | Pass | Canonical IDs/internal MembershipId stay hidden; public handles app-scoped. |
| Can suspicion become an adverse score? | Pass: prohibited | Duplicate uncertainty is protected/non-adverse and bounded uniformly. |
| Are merge and erroneous-merge split governed? | Pass | Separate adjudication, provenance, invalidation, notice, appeal, remedy. |
| Does Application membership have one owner? | **Major fail** | Registry/Identity conflict in `RIR-M01`. |
| Does Application membership have a complete lifecycle? | **Major fail** | Missing state/rejoin rules in `RIR-M02`. |

### Signup, linking, recovery, and correction matrix

| Journey | Selected behavior | Result |
| --- | --- | --- |
| OAuth signup/binding | Same explicit create-or-bind ceremony | Pass |
| Direct signup | Same explicit create-or-bind ceremony | Pass |
| Existing person joins app | Controller proof plus exact account/principal reservation | Pass |
| Apparent new human | Provisional record with bounded portable effects | Pass |
| Possible duplicate | Quarantine/contest without enumeration or adverse inference | Pass |
| Link principal | Current person control and fresh exact proof | Pass |
| Unlink principal | Revokes route/dependent sessions, not person/history | Pass |
| Leave application | Ends membership and app-local access | Semantics present, terminal identity unclear (`RIR-M02`) |
| Rejoin application | May create/reactivate authorized membership | Exact old/new MembershipId rule missing (`RIR-M02`) |
| Recovery | Restores bounded control; cannot create/merge/split or widen authority | Pass |
| Canonical merge | One continuing person ID, explicit per-membership transitions | Pass |
| Erroneous merge split | Explicit human/membership assignment and quarantine | Pass |
| Provider recycling | No automatic history inheritance | Pass |

### Application and tenant matrix

| Question | Result |
| --- | --- |
| One immutable tenant owner per ApplicationId | Pass |
| Standalone app gets singleton tenant | Pass |
| Multi-tenant product uses distinct ApplicationIds | Pass |
| Tenant change creates successor ApplicationId | Pass |
| Predecessor coordinates authorize successor | Prohibited |
| Authoritative InstallationId | Prohibited |
| Product-family label grants authority | Prohibited |
| Caller selects tenant through path/header/token | Prohibited |

### Operation matrix

| Area | Result |
| --- | --- |
| Singular aggregate owner | Pass |
| Target domain effect owner | Pass |
| Atomic Operation/effect link | Pass |
| Exact idempotency scope/fingerprint | Pass |
| Phase/effect/final model | Pass |
| Unknown commit | Pass |
| Cancellation boundary | Pass |
| Batch composition | Pass |
| Transport projection | Pass |
| Retention/tombstone | Pass |
| Active rival enum | None found |

### OAuth matrix

| Area | Result |
| --- | --- |
| OIDC RP versus OAuth AS | Pass |
| Registry client/workload-principal owner | Pass |
| Authority transaction/grant/token owner | Pass |
| Human PAR/RAR/PKCE/code single use | Pass |
| Human consent aggregate | Pass |
| Human mandate alternative | **Major fail: undefined (`RIR-M03`)** |
| Human transaction successful terminal state | **Major fail: absent (`RIR-M03`)** |
| Human refresh rotation/reuse | Pass |
| Subjectless workload mandate/grant | Pass |
| Client credentials current-authority cuts | Pass |
| Workload refresh | Prohibited |
| Fake/null subject | Prohibited |
| Human/workload conversion | Prohibited |
| Protected-effect reauthorization | Pass |
| Incident/restore non-resurrection | Pass |

### Event, notice, and evolution matrix

| Area | Result |
| --- | --- |
| Internal event ID nondisclosure | Pass |
| App/subscription-scoped event/causal/operation IDs | Pass |
| Fresh delivery ID each attempt | Pass |
| Exact signature profile | Pass for ordinary subscription delivery |
| Target reconstruction and SSRF | Pass |
| Signing metadata/rotation/compromise | Pass |
| Wildcard frozen to explicit set | Pass |
| Future event auto-enrollment | Prohibited |
| Public revision/stream/sequence scope | Pass |
| Mechanical gap detection | Pass |
| Cursor no-advance across gap | Pass |
| Bounded current-authority catch-up | Pass |
| Current-state/tombstone/unavailable closure | Pass |
| Unknown version quarantine | Pass |
| Independent mandatory notice obligation | Pass conceptually |
| Notice post-subscription delivery identity/profile | **Major fail (`RIR-M04`)** |
| Receipt versus remedy | Pass |
| Compatibility taxonomy | Pass |
| Purpose-bounded record retention | Pass |

### Checker and gate matrix

| Claim | Result |
| --- | --- |
| Checker disclaims semantic proof | Pass |
| 45 destructive mutations execute | Pass |
| Previous reviewed contradictions have mutations | Pass |
| Declared Operation/OAuth/event consumers are structurally checked | Pass for listed files |
| Every current membership owner consumer inventoried | Fail: planes card omitted |
| Membership lifecycle/rejoin mutation | Missing |
| Human mandate/success-terminal mutation | Missing |
| Control-notice delivery-identity mutation | Missing |
| Rejected reviews SHA/count/commit bound | Pass |
| Gate evidence always matches exact checker scope | Minor fail (`RIR-m03`) |

### Prior-review reconciliation matrix

| Prior item | Current disposition |
| --- | --- |
| IP-B01 application/tenant/installation model | Closed |
| IP-M01 Operation ownership/state | Closed |
| IP-M02 OAuth lifecycle | Workload and ordinary consent path closed; new human-authority/terminal gap `RIR-M03` |
| IP-M03 external event correlation | Closed |
| IP-M04 signature binding | Closed for ordinary delivery; independent notice coordinate gap `RIR-M04` |
| IP-M05 control-notice authority/capacity | Closed conceptually; wire/delivery identity incomplete |
| IP-M06 compatibility/retention | Closed |
| FIP-B01 rival Operation models | Closed |
| FIP-M01 workload grant family | Closed |
| FIP-M02 wildcard contradiction | Closed |
| FIP-M03 gap/cursor contract | Closed |
| FIP-M04 cross-card checker coverage | Improved but incomplete (`RIR-M01`, `RIR-m03`) |
| FIP-m01 membership identifier names | Closed |
| FIP-m02 tenant owner mutability | Closed |
| FIP-m03 history/gate exactness | Closed for reported phrases; new scope overclaims remain |

---

## Repository searches and hidden-rival audit

The review searched active non-reference cards for:

- old identity-context doctrine and deliberate multiple canonical personas;
- `InstallationId`, many-tenant ApplicationId and caller-selected tenant semantics;
- rival Operation phases/statuses and cancellation pseudo-states;
- fake/null workload subjects, workload refresh and human/workload conversion;
- wildcard future enrollment and global event order;
- cross-subscription event/resource/stream/sequence/cursor identifiers;
- `MembershipId`, `ApplicationMembershipHandle`, owner and lifecycle statements;
- control-notice signature/subscription/delivery coordinates; and
- checker consumer inventories versus actual current occurrences.

Results:

- no active old persona doctrine was found outside preserved historical references and explicitly superseded notes;
- no active authoritative installation aggregate was found;
- no active rival Operation enum was found;
- no active fake/null workload human or workload refresh path was found;
- no active wildcard future-enrollment or global-order claim was found;
- one active rival/ambiguous membership owner was found (`RIR-M01`);
- one stale restore phrase was found (`RIR-m02`); and
- the control-notice profile gap and checker coverage gap were confirmed by absence of exact normative text, not merely by one missing keyword.

---

## Commands run and results

1. `git rev-parse HEAD`
   - Result: `7f2351bbbef5028b0c7a2d5f62111573f28aa3e1`.
2. `git status --short` and `git status --porcelain=v1 -uno`
   - Result before review: empty; exact clean worktree.
3. Full numbered reads of the identity, tenant/application registry, Operation, OAuth, event delivery/control notices, evolution, application API, integration decision, authentication/session, auth/crypto, authoritative state, persistence, consistency, system map, module catalog, authority/state planes, vocabulary, principles, re-entry, scenarios, gates, PLAN, checkers and directly relevant operations cards.
   - Result: findings and matrices above.
4. Full numbered reads of both rejected reviews and both reconciliations.
   - Result: artifacts preserved and dispositions inspected.
5. `wc -l` and `shasum -a 256` for both rejected reviews.
   - Result: 329/682 lines and expected SHA-256 values matched.
6. `python3 scripts/check_integration_protocol_repair.py knowledge --check all`
   - Result: all declared textual/structural alarms passed; checker correctly says this is not semantic proof.
7. `bash scripts/test_integration_protocol_repair_checks.sh`
   - Result: `INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK mutations=45`.
8. `bash scripts/test_integration_protocol_repair.sh`
   - Result: `ALL_INTEGRATION_PROTOCOL_REPAIR_GATES_OK`.
9. `bash scripts/test_rebase_checks.sh`
   - Result: `REBASE_CHECK_TESTS_OK`.
10. `bash scripts/test_production_docs.sh`
    - Result: `ALL_PRODUCTION_DOCUMENTATION_GATES_OK`.
11. `bash scripts/test_reference_architecture.sh`
    - Result: `ALL_REFERENCE_ARCHITECTURE_GATES_OK`.
12. `bash scripts/test_technology_selection.sh`
    - Result: `ALL_TECHNOLOGY_SELECTION_GATES_OK`.
13. `bash scripts/test_all_gates.sh`
    - Result: `ALL_CURRENT_GATES_OK` while G73/N6 correctly remained open.
14. `python3 scripts/okf_lint.py knowledge --check-index-coverage`
    - Result: `INDEX COVERAGE: complete`; `OKF 0.2 VALID`.
15. `git diff --check`
    - Result: empty.
16. Repository-wide `rg` audits described above.
    - Result: prior repaired contradictions absent; new findings located.

The green tests establish declared structural alarms, preserved artifacts, mutation sensitivity for 45 known defects, gate syntax, and OKF/index validity. They do not contradict the findings: `RIR-M01` is in a normative card omitted from the relevant inventory, and `RIR-M02` through `RIR-M04` are missing-state/missing-contract defects not represented by current sentinels.

---

## Required repair order

1. **Repair `RIR-M01` first.** Restore one owner for Application membership and expand the consumer inventory.
2. **Repair `RIR-M02`.** Publish the membership lifecycle and exact rejoin/successor semantics; propagate its epoch/cuts.
3. **Repair `RIR-M03`.** Choose consent-only or define the human mandate variant, then close the successful transaction lifecycle.
4. **Repair `RIR-M04`.** Define the signed post-subscription control-notice delivery channel and receiver contract.
5. Resolve the three Minor exactness/scope defects.
6. Add additive destructive mutations for every finding.
7. Rerun all historical and repair suites.
8. Commit an exact clean repair baseline.
9. Obtain another fresh independent review of that exact commit. Close G73/N6 only with zero Blockers and zero unresolved Majors.

## Readiness boundary

This review does not authorize implementation, dependency admission, application registration, internet exposure, personal-data processing, deployment, migration, or production.

It answers only whether exact commit `7f2351bbbef5028b0c7a2d5f62111573f28aa3e1` is coherent enough to advance from the repaired conceptual integration baseline into the next conceptual-architecture phase.

It is not yet.

## Final disposition

- **One RataHQ ID denotes one actual human:** accepted as coherent.
- **One human may have many OAuth/direct-signup application memberships:** accepted as the selected ontology; aggregate lifecycle still requires `RIR-M01`/`RIR-M02` repair.
- **One immutable tenant owner per application/no Installation:** accepted as coherent.
- **One canonical Operation model:** accepted as coherent.
- **Subjectless workload OAuth:** accepted as coherent at this phase.
- **Human OAuth:** rejected pending `RIR-M03`.
- **Ordinary events/evolution:** accepted as coherent.
- **Independent control-notice delivery:** rejected pending `RIR-M04`.
- **Next conceptual-architecture phase:** do not advance yet.
- **Required next artifact:** repaired exact commit plus a fresh temporary-Markdown cold review.
