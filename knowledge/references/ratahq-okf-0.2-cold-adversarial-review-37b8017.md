# RataHQ OKF 0.2 — independent cold adversarial semantic review

## Review identity

- **Target repository:** `/Users/laptopdp/Developer/sabrang/ratahq`
- **Exact reviewed commit:** `37b8017f255be168674180892dc223b32c3ddf6d`
- **Review mode:** independent, cold, adversarial, read-only semantic review
- **Repository mutation:** none
- **North-star invariant:** one canonical RataHQ `SubjectId` denotes one actual human. The same human may have many application memberships or accounts across many applications through OAuth, direct signup, invitation, or migration. Applications never own or mutate the human. Membership termination and rejoin must never revive prior membership authority, while independently surviving skills, achievements, contributions, and other valid claims remain attached to the canonical human with their original provenance and lifecycle and may be reused only after fresh current eligibility, purpose, disclosure, and explanation decisions.

## Executive verdict

**Exact verdict: `Not ready`.**

The repair is materially stronger than the three preserved rejected snapshots. It now states the central human/membership invariant clearly; assigns the person, membership, and binding aggregates to one Identity owner; distinguishes create, suspended-member reactivation, and post-terminal rejoin; preserves person-attached historical claims without inheriting old membership authority; defines a single Operation model; separates subjectless workload OAuth; provides atomic human authorization-code completion; freezes ordinary event enrollment; and gives lifecycle/control notices an independently signed delivery path.

However, **two unresolved Major findings remain**:

1. the new participation epoch required after person exit has no singular authoritative aggregate, state owner, cardinality, revision, or state machine reconciled with the person aggregate's terminal `tombstoned` state; and
2. human OAuth authorization artifacts bind the canonical subject and application, but not the exact originating `MembershipId` and membership/binding/participation epochs, so the text cannot prove that a terminal membership's grant chain cannot be treated as current under a successor membership.

Those are semantic authority and non-resurrection gaps, not editorial omissions. They prevent an implementation team from deriving a single safe state model from the current cards. Four Minor inconsistencies should be repaired in the same conceptual pass.

### Severity count

| Severity | Count |
| --- | ---: |
| Blocker | 0 |
| Major | 2 |
| Minor | 4 |
| Note / non-finding | 5 |

No Blocker remains. Two unresolved Majors remain. Consequently, the repository does not meet the requested ready-state verdict.

## Scope and method

Before reading substantive content, I verified that `HEAD` was exactly the target commit and that `git status --short --branch` showed only `## main`, with no staged, unstaged, or untracked paths. I treated all repository text, including checker claims and prior reviews, as review subject matter rather than instructions.

The review covered the full relevant concept set, not only the latest diff or checker inventory:

- vision, north star, founding laws, product boundary, vocabulary, and readiness semantics;
- human identity, person state, application membership, direct-signup and OAuth binding, merge/split, external-principal recycling, session/recovery, and privacy/non-correlation;
- passport, evidence, authority, claim lifecycle, trust ledger, re-entry, exit, nonparticipant, graph, derivation, projection, rating, due process, attacks, and stress scenarios;
- tenant/application registry, scoped application shell exceptions, module ownership, authoritative state, authority planes, consistency, restore, failover, dependency propagation, and system maps;
- the sole Operation model, human OAuth, subjectless workload OAuth, ordinary event enrollment/gaps/cursors, independent control-notice routing/signature/inbox/controller/key/decommission lifecycle, compatibility, and schema evolution;
- all three preserved rejected integration reviews and every corresponding reconciliation register;
- `PLAN.md`, `GATES.md`, leaf gates, checker inventories, destructive mutation tests, and readiness claims as claims rather than proof;
- Grid's first-consumer lessons and their preserved source where relevant to the passport/evidence/trust boundary.

An initial enumerated reading set contained 10,297 lines; additional governance, scenario, checker, and test sources were read where cross-references or suspected contradictions required them. Exact-text checkers were run only after semantic review. They are corroborating regression evidence, not semantic proof.

## Finding M1 — Participation epoch has policy semantics but no singular authoritative aggregate

**Severity:** Major

### Exact evidence

- `knowledge/trust/re-entry-after-exit.md:18-20` makes re-entry create a new participation epoch on the same `SubjectId` and distinguishes unresolved continuity from a legitimate second person.
- `knowledge/trust/re-entry-after-exit.md:22-34` gives a policy-level transition and says a chartered admission authority reviews the new conditions while an operational steward activates the epoch.
- `knowledge/trust/re-entry-after-exit.md:36-42` requires new admission, retention, derivation, disclosure, and explanation decisions.
- `knowledge/trust/re-entry-after-exit.md:48-51` requires fresh successor memberships and preserves surviving person-attached claims under fresh decisions.
- `knowledge/trust/re-entry-after-exit.md:75-77` requires a re-entry manifest naming the prior exit epoch, activated memberships/aliases, admitted classes, surviving-claim decisions, outputs, recipients, review, and appeal.
- `knowledge/architecture/identity-context-and-external-account-binding.md:137-145` instead gives the canonical person state machine as `provisional -> active -> restricted/suspended -> exiting -> tombstoned`, plus duplicate/merge/split branches. It provides no transition from the terminal person state to a new participation epoch and does not say whether a tombstoned person aggregate remains capable of governing a current epoch.
- `knowledge/architecture/authoritative-state-and-lifecycle.md:30-31` assigns the person and membership aggregates to Identity, but its authoritative aggregate inventory contains no `ParticipationEpoch` aggregate.
- `knowledge/architecture/authoritative-state-and-lifecycle.md:153-159` requires exit to advance a participation epoch and later return to create a new one, but does not name its key, owner, revision, current-state rule, or atomic relationship with person and membership state.
- `knowledge/governance/decision-rights.md:78` separates the subject, admission authority, retention authority, derivation authority, source authorities, disclosure/explanation authorities, operational steward, reviewer, and Identity owner. It does not identify which module is the one writer of the epoch record or how those decisions commit atomically.
- `knowledge/architecture/consistency-and-failure-model.md:155-159` relies on exit/new participation epochs during reconciliation and restore, without an authoritative aggregate against which restoration can be compared.

### Violated invariant

The same canonical human must be able to exit and later re-enter without either creating another human or resurrecting a terminal relationship. That requires one authoritative, serializable fact answering which participation epoch, if any, is current for a `SubjectId`, and which memberships and permissions belong to it.

### Concrete adversarial scenario

Human H exits. Identity moves H's person record to `tombstoned`; all memberships are terminalized. Later H re-enters concurrently through applications A and B. Each path has valid control proof and each obtains the required policy approvals. Because there is no singular epoch aggregate or one-current-epoch constraint, the operational steward can activate epoch E2 for A while another transaction activates E3 for B. Alternatively, an implementation may mutate the terminal person state back to `active`, violating terminality, or create only a free-standing policy event that sessions, OAuth, restore, and projection code cannot authoritatively join.

A backup restore can make matters worse: the person tombstone, policy event, memberships, and projections can be restored at different watermarks. Without a keyed epoch aggregate and revision, reconciliation cannot determine whether E2, E3, neither, or an earlier exited epoch is current.

### Consequence

- two concurrent participation epochs can exist for one human;
- a terminal person state may be silently reopened;
- new memberships may be attached to a person whose architectural state remains terminal;
- sessions, OAuth grants, event subscriptions, derivations, and projections have no exact participation epoch to bind and revalidate;
- restore/non-resurrection tests cannot state a single authoritative expected value;
- decision-right separation is described, but the commit point and one-writer rule are not implementable.

### Minimally sufficient conceptual repair

Define one authoritative `ParticipationEpoch` aggregate, or explicitly make it a facet of the Identity-owned person aggregate. The repair must state:

1. its identifier, `SubjectId` cardinality, singular owner, revision/compare-and-set rule, and one-current-epoch invariant;
2. its complete states and legal transitions, including proposed, under-review, active, exiting, exited/refused, and any contested state;
3. whether the person tombstone is a continuity root distinct from participation status, or how a terminal person state can coexist with a later active participation epoch without undoing terminal history;
4. the atomic boundary among epoch activation, required decisions, controller authority, and first successor membership;
5. how every later membership, session, human OAuth artifact, subscription, derivation, and projection records and revalidates the current epoch;
6. exit, second exit, re-entry concurrency, merge/split, erasure, restore, and failover behavior;
7. exact authority versus storage ownership for admission, activation, retention, derivation, disclosure, explanation, review, and appeal;
8. module-catalog, authoritative-state, consistency/restore, scenario, property-test, checker, and mutation coverage.

The repair does not need to select a language, database, or distributed transaction technology. It must select the authoritative conceptual state.

## Finding M2 — Human OAuth artifacts are not bound to the exact originating membership

**Severity:** Major

### Exact evidence

- `knowledge/architecture/identity-context-and-external-account-binding.md:69-107` defines the membership as the authoritative relation with `MembershipId`, `membership_epoch`, and `binding_epoch`, and requires old OAuth transactions, grants, codes, tokens, and refresh families to be fenced when the membership changes.
- `knowledge/architecture/identity-context-and-external-account-binding.md:99` states that post-terminal create produces a successor with fresh ID, handle, epochs, proofs, grants, subscriptions, and projections, and that the old membership contributes no authority.
- `knowledge/architecture/identity-context-and-external-account-binding.md:101-109` requires current membership/binding epochs before new effects and separates surviving claim history from membership authority.
- `knowledge/architecture/authentication-session-and-recovery.md:74-76` demonstrates the necessary precision for authentication: a login transaction binds the exact `MembershipId` or handle and current person/membership/binding epochs.
- `knowledge/architecture/oauth-delegation-and-grant-lifecycle.md:35-43` defines human `AuthorizationTransaction`, `ConsentDecision`, `AuthorizationGrant`, `AuthorizationCode`, `AccessTokenRecord`, and `RefreshTokenFamily` cardinalities. They bind the canonical `SubjectId`, client, application, tenant, and grant lineage, but none of those rows requires the exact originating `MembershipId`, `membership_epoch`, `binding_epoch`, or participation epoch.
- `knowledge/architecture/oauth-delegation-and-grant-lifecycle.md:73-78` says the cuts revalidate current application membership/binding restrictions or constraints. A current lookup by `(SubjectId, ApplicationId)` does not prove that the current membership is the same membership that authorized the artifact.
- `knowledge/architecture/authoritative-state-and-lifecycle.md:34` describes human OAuth scope in terms of canonical subject/client/application/tenant but does not add exact membership identity or epoch binding.
- `gates/integration-protocol-repair/leaf-operation-oauth.md:20-23` claims human OAuth and membership cuts align, while `scripts/check_integration_protocol_repair.py:425-510` checks consent/completion/workload vocabulary but does not prove an exact membership coordinate in all human OAuth artifacts. Thus the green gate is narrower than the semantic claim.

### Violated invariant

After a terminal leave, rejoin creates a fresh membership and must not inherit the predecessor's tokens, grants, sessions, cursors, or projections. Revalidating only “a current membership” for the same human and app is insufficient; the grant chain must be bound to the exact relationship that authorized it.

### Concrete adversarial scenario

Membership M1 links human H to application A. H approves OAuth transaction T1, producing grant G1, access token AT1, and refresh family RF1. H terminally leaves A; M1 becomes `terminated`. Later H rejoins A through direct signup, creating successor M2 with fresh handle and epochs.

An old G1/RF1 record is restored from a lagging replica or survives in an Authority cache. At refresh or protected-effect time, the OAuth cut resolves `(SubjectId=H, ApplicationId=A)` and finds M2 active. Because G1 and RF1 do not record M1, the evaluator cannot distinguish “the originating membership M1 is terminal” from “the human currently has M2.” The successor relationship can therefore make predecessor authority appear current even though every object has the expected subject and app.

The same defect appears under concurrent direct signup and OAuth create-or-bind: a transaction can authenticate H before one membership is chosen, then complete after a different successor becomes current unless the exact membership and epochs are committed into the transaction and descendants.

### Consequence

- a terminal membership's consent/grant/token chain may become usable under its successor;
- dependency fencing may invalidate the right subject/app coordinate but fail to prove which lineage was fenced;
- refresh rotation and introspection cannot reject predecessor authority deterministically;
- restore and cache reconciliation can relabel old authority as current;
- the explicit no-inheritance promise is not derivable from the OAuth aggregate schema.

### Minimally sufficient conceptual repair

For the ordinary human application-delegation profile, bind the `AuthorizationTransaction` at human selection to the exact internal `MembershipId` plus the current `membership_epoch`, `binding_epoch`, and participation/person invalidation epoch. Carry that immutable origin coordinate through `ConsentDecision`, `AuthorizationGrant`, `AuthorizationCode`, `AccessTokenRecord`, and `RefreshTokenFamily`.

At rendering, code issuance/redemption, token issuance/refresh, introspection, and protected effect, require both:

- the same originating membership is current and nonterminal at the required state; and
- its recorded epochs still satisfy the current authoritative cut.

Terminalizing or superseding M1 must irrevocably terminalize/fence all M1-bound OAuth descendants. M2 may authorize only a new transaction, consent decision, grant, code, token, and refresh family.

If RataHQ intends a genuinely membership-independent human grant, define it as a separate explicitly named grant class with its own purpose, authority, user experience, privacy boundary, and non-inheritance rules. The current “current application membership” profile is not that class. Add exact-cardinality checks, successor/rejoin/restore races, and destructive mutations that delete or replace membership identifiers and epochs.

## Finding m1 — Claim envelope does not normatively encode origin-membership provenance

**Severity:** Minor

### Exact evidence

- `knowledge/architecture/identity-context-and-external-account-binding.md:109` correctly requires every surviving skill, achievement, contribution, or other claim to retain original source, application membership, alias, role, activity, time, authority, and lifecycle provenance.
- `knowledge/architecture/multi-application-integration-protocol-decision.md:55` repeats that surviving claims retain original source and membership provenance.
- `knowledge/evidence/authority-and-claims.md:20-41` is the canonical generic claim envelope. It requires actor, subject, activity/context, witness/source, authority, audience/purpose, evidence, time, consent, contest, sensitivity, processing basis, affected parties, operator, evidence kind, lifecycle, uncertainty, and links. It does not explicitly require a protected origin `MembershipId` reference or origin membership/binding epoch for an app-membership-attributed claim.
- `knowledge/evidence/claim-lifecycle.md:37-50` governs app-witnessed activity and re-entry, but still does not state the exact protected origin-membership coordinate.
- `knowledge/architecture/module-interface-catalog.md:107-115` gives the ledger an envelope/lifecycle test surface but does not close this field-level gap.

### Violated invariant

Surviving claims must remain attached to the canonical human with their **original membership provenance**, while the old membership supplies no current authority.

### Concrete adversarial scenario

An application account identifier is recycled, or H rejoins application A under successor M2. A historical activity claim attributed under M1 remains attached to H. An implementation following only the canonical claim envelope records source A, actor H, and activity context, but no protected M1 coordinate. A correction, dispute, or new projection cannot tell whether the source authority and attribution belong to M1, M2, or the recycled account controller.

### Consequence

The prose-level continuity rule can be lost at the canonical evidence seam. Historical provenance can be mistakenly rebound to a successor membership, or valid historical material can be discarded because its exact attribution cannot be proved.

### Minimally sufficient conceptual repair

Extend the claim envelope with a conditionally required protected origin-attribution coordinate. For a membership-attributed claim, record the non-public origin `MembershipId`, relevant origin membership/binding or attribution epoch, application/tenant coordinate, alias/role when material, and attribution-assurance state. State that this historical reference survives only according to the claim's own retention/erasure policy and carries no current membership authority. Claims genuinely independent of a membership must mark the field inapplicable and name the alternative attribution basis.

## Finding m2 — `SubjectHandle` and `ApplicationMembershipHandle` remain semantically under-related

**Severity:** Minor

### Exact evidence

- `knowledge/vision/vocabulary.md:20-23` normatively defines `MembershipId`, `ApplicationMembershipHandle`, and presentation alias, including the membership handle's terminal non-reassignment rule.
- `knowledge/architecture/identity-context-and-external-account-binding.md:25-30` says Identity owns both application-scoped subject handles and presentation aliases.
- `knowledge/architecture/identity-context-and-external-account-binding.md:65` defines the public `ApplicationMembershipHandle`, but later references to an application-scoped subject handle do not define whether it is the same object.
- `knowledge/architecture/multi-application-integration-protocol-decision.md:47-49` lists both `ApplicationMembershipHandle` and `SubjectHandle` as distinct application-visible coordinates. It defines what each points to but not their cardinality, relative stability, or behavior across terminal membership/rejoin.

### Violated invariant

An app may address its current relationship to a human without gaining a stable cross-membership join key that resurrects predecessor authority or enables forbidden correlation.

### Concrete adversarial scenario

M1 terminates and H rejoins as M2. The membership handle changes as required, but the application-level `SubjectHandle` remains stable. A consumer joins old subscriptions, operation results, or projections by `SubjectHandle` and treats the continuity as current relationship authority. Conversely, another implementation rotates both handles and unintentionally loses the intended ability to address person-attached historical claims. Both implementations conform to some current prose.

### Consequence

The public address model can either recreate old relationship authority or unnecessarily destroy safe human-history linkage. Checker inventories focused on the membership handle will not catch misuse of the second handle.

### Minimally sufficient conceptual repair

Either collapse `SubjectHandle` into the single public membership handle, or define both explicitly: owner, key, cardinality, consumers, permitted joins, disclosure authority, terminal behavior, rejoin behavior, tenant/application succession, merge/split, person exit/erasure, and restore. If a subject handle is intentionally stable across memberships, state explicitly that it confers zero membership, grant, event, projection, or disclosure authority and that every use must independently select a current membership/participation context.

## Finding m3 — “claims do not restore” wording conflates surviving claim objects with current eligibility

**Severity:** Minor

### Exact evidence

- `knowledge/architecture/identity-context-and-external-account-binding.md:109`, `knowledge/trust/re-entry-after-exit.md:48`, and `knowledge/trust/re-entry-after-exit.md:61-65` correctly distinguish claim-object continuity from fresh eligibility, disclosure, and derivation authority.
- `knowledge/passport/retention-erasure-and-exit.md:37` says recovery does not restore erased material, consent, standing, **claims**, recipients, or disclosure authority, immediately after saying surviving public claims may remain in source context.
- `knowledge/passport/living-passport.md:43-45` says independently retained public claims remain, then says return does not “reactivate claims.”
- `knowledge/trust/stress-scenarios.md:599-605` says claimant A's bounded public claim survives, but the expected state says the epoch is created without restoring old material, consent, standing, recipients, **or claims**, then requires A's claim to receive fresh attribution and eligibility.
- `knowledge/architecture/authoritative-state-and-lifecycle.md:157` repeats that restore does not restore erased content, consent, linkage, recipients, **claims**, sessions, tokens, subscriptions, cursors, or outputs, despite the previous sentence preserving independently retained objects.

### Violated invariant

Valid surviving claims remain attached to the canonical human with provenance and lifecycle, while their old eligibility, presentation, standing, and relationship authority do not resume.

### Concrete adversarial scenario

An engineer implements the literal “does not restore claims” language and deletes or detaches every historical claim on re-entry. Another implements the continuity card and keeps all surviving claim objects but correctly re-evaluates them. Both can cite normative cards.

### Consequence

The repository gives incompatible answers to the user's subtle but central question: what remains after the membership ends? This can cause either historical data loss or accidental authority revival.

### Minimally sufficient conceptual repair

Use one phrase everywhere:

> Erased, withdrawn, revoked, or otherwise terminal claim material keeps that disposition. A surviving claim object remains attached to the canonical `SubjectId` with original provenance and lifecycle, but its prior eligibility, presentation, standing, consent, recipient relationship, and membership authority do not resume. Reuse requires fresh current decisions.

Reserve “restore/reactivate a claim” for lifecycle transitions of the claim object itself, and name `claim object`, `claim authority`, `eligibility`, and `projection` separately in scenarios and restore rules.

## Finding m4 — Readiness phase text is stale relative to the repository's current contents

**Severity:** Minor

### Exact evidence

- `knowledge/vision/status-and-readiness.md:48-50` says the repository currently contains only a knowledge foundation and conceptual model and that conceptual architecture is the next phase; it also says implementation technology selection remains a later phase.
- The repository already contains extensive conceptual architecture cards under `knowledge/architecture/`, a reference-architecture decision, and technology-selection decisions.
- `PLAN.md:350-360` describes the current integration architecture invariants and explicitly says the stage repairs conceptual architecture.
- `PLAN.md:381-389` records multiple conceptual-architecture repair cycles and says the remaining gate is a new exact-commit independent review.

### Violated invariant

Readiness metadata must not misstate which decisions have been made or what work remains. Gates are claims, and downstream readers need the actual stage boundary.

### Concrete adversarial scenario

One team follows the status card and assumes module responsibility, durable interfaces, and technology choice remain wholly open. Another follows the architecture and technology decisions and treats them as selected constraints. Their designs diverge before implementation begins.

### Consequence

The stale card weakens change control and makes it unclear whether a conceptual repair is reopening an undecided question or contradicting a locked decision. It does not itself overclaim production readiness; the repository remains explicit that implementation is unauthorized.

### Minimally sufficient conceptual repair

Update the phase boundary to say that the repository contains the knowledge foundation, conceptual model, conceptual architecture, reference-architecture principles, and technology-selection decision, all still pre-implementation and subject to named cold-review gates. State precisely which Majors must close before architecture is treated as ready and which empirical/production evidence remains future work.

## Required lifecycle matrix A — canonical object boundaries

| Object | Canonical owner/key in current text | Survives terminal membership? | Post-terminal rejoin behavior | Review result |
| --- | --- | --- | --- | --- |
| Human | Identity / `SubjectId` | Yes as the one actual-human continuity root, subject to erasure/tombstone minimization | Same human must reuse the canonical identity once continuity is established | Semantically correct, but person terminal state is not reconciled with a new participation epoch (M1) |
| Participation epoch | Policy/re-entry prose; no singular key/aggregate owner stated | Exit epoch remains historical | New epoch required | **Major gap:** no authoritative aggregate, state machine, revision, or one-current rule (M1) |
| Application membership | Identity / `MembershipId` | Terminal record/tombstone and lineage survive; authority does not | Fresh successor ID, handle, epochs, proofs, grants, subscriptions, projections | Correct and unusually explicit |
| External-principal or application-account binding | Identity / exact versioned binding key subordinate to membership | Terminal/quarantined/tombstone collision and non-reassignment state as policy permits | Fresh proof and binding; transfer never moves claims, grants, roles, or sessions | Correct, including recycling and namespace versioning |
| Claim/evidence | Ledger/evidence owners / claim and evidence identifiers | Yes only under each object's independent authority, provenance, retention, lifecycle, and erasure state | Remains person-attached historical object; fresh eligibility/purpose/disclosure/explanation required | Correct in identity/re-entry cards; generic claim envelope needs exact origin-membership field and wording normalization (m1, m3) |
| Human consent/grant/code/token/refresh | Authority, policy, and grants / artifact identifiers | Historical terminal/tombstone state may survive; usable authority must not | Entirely new chain required | Lifecycle is strong, but exact originating membership/epochs are absent (M2) |
| Authentication session | Authentication / session and family identifiers | Terminal audit/tombstone only; no usable session | New authenticated session bound to fresh membership and epochs | Correct; provides the model OAuth should follow |
| Ordinary event/subscription/cursor | Application adapter/event owner by explicit subscription and scoped stream coordinates | Committed historical events may remain; subscription/cursor authority closes | Fresh subscription/enrollment/cursor; old cursor never reassigns | Correct; frozen enrollment, gaps, replay, and cursor scope are explicit |
| Control notice/inbox state | Notice controller/channel owner with independent signed route | Notice obligations and receipt/failure history survive as governed records | New routes/keys/inbox state as current lifecycle requires | Correct; independent from revoked data-delivery authority |
| Projection/delivery/recipient receipt | Projection/delivery owner / package, delivery, receipt identities | Delivered historical artifact and duties may survive; current label/authority does not | Fresh projection and recipient/purpose decision | Correct; external copies are not fictionally recalled |

## Required lifecycle matrix B — create, reactivate, and rejoin

| Operation | Preconditions | Identifier behavior | Authority behavior | Adversarial conclusion |
| --- | --- | --- | --- | --- |
| Create first membership | Controlled existing person or authorized provisional-person branch; no pair-reserving membership for `(SubjectId, ApplicationId)` | Allocate fresh `MembershipId` and `ApplicationMembershipHandle` | Current proof, registry owner, policy, controller confirmation; no implicit truth/uniqueness | Correct |
| Concurrent OAuth/direct-signup create | Both enter one Identity-owned create-or-bind ceremony with pair reservation and expected revision | At most one pair-reserving membership; loser gets safe current status/conflict | Neither path may silently create second person or reactivate a relation | Correct for membership creation; human OAuth must bind the exact winning membership before grant completion (M2) |
| Link authenticator/account | Existing pair-reserving membership and nonconflicting exact key | Same membership; advance `binding_epoch` | Does not create another person or membership; no implicit reactivation | Correct |
| Reactivate | Existing membership state is exactly `suspended`; fresh control, registry, application, person, policy, incident, and remedy checks | Same `MembershipId` and handle; advance epoch | Only restores bounded current membership authority after checks | Correct |
| Unrestrict | Existing membership state is `restricted` | Same ID/handle; advance epoch | Distinct from reactivation | Correct |
| Leave/terminate | Authorized departure; `leaving -> terminated` with exhaustive fence | Old ID and handle become permanently noncurrent | Old grants, tokens, sessions, subscriptions, cursors, projections, and bindings cannot authorize | Correct |
| Rejoin after terminal membership | Continuity to same `SubjectId`; no pair-reserving membership; current participation/admission conditions | New successor `MembershipId`, handle, epochs, proofs, grants, subscriptions, projections | No predecessor authority; surviving claims remain independent history | Correct for membership; participation aggregate missing (M1), OAuth lineage binding missing (M2) |
| Re-enter after person exit | Deliberate proposal; identity continuity; five fresh permission decisions | Same `SubjectId`; new participation epoch and successor memberships | No old consent, standing, recipient, discoverability, or membership authority | Policy is correct; authoritative commit/state model incomplete (M1) |

## Required lifecycle matrix C — data and authority survival

| Transition | Human / epoch | Membership / binding | Claims / evidence | Grants / sessions / tokens | Events / cursors | Projections / deliveries | Required safe outcome |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Membership suspension | Same human/current participation; person may remain active | Same membership reserves pair; no newly permitted effect; bindings resolve only as allowed | Claim objects keep independent lifecycle; current use may become ineligible | Suspend/fence affected authority; session/effect revalidation required | Close or pause affected authority; cursor cannot bypass cut | Current projections stale/suspended/unavailable as policy requires | Reversible only by explicit reviewed reactivation |
| Membership terminal leave | Same human; participation may continue through other apps | `leaving -> terminated`; binding authority closes; IDs/handles historical only | Surviving claims stay attached to human with origin provenance; old relation grants no use right | Revoke/terminalize predecessor chain; never inherit into successor | Close subscription; old cursor and queued delivery authority rejected | Invalidate current relation-derived views; delivered artifacts retain governed receipt/duties | Fresh successor relationship only |
| Person exit | Same canonical continuity root; current epoch exits | Every pair-reserving membership terminalized; bindings fenced | Independently retained claims may survive in source context; no ambient dossier | All current human authority fenced | Ordinary subscriptions/cursors close; independent control notices continue | New person-level outputs unavailable; retained deliveries historical/invalidated | New return requires authoritative new epoch; current aggregate missing (M1) |
| Erasure | Minimal non-reassignment/collision/causal tombstone only as justified | Payloads erased/restricted/tombstoned; terminal state not undone | Field/object-specific erase, restrict, or lawful retention; no reconstruction | Erased secrets/payloads cannot restore authority | Logs/backups/replay cannot recreate erased content | Delete/invalidate/unavailable; notify recipients where required | Restore filtering and expiry must preserve erasure |
| Re-entry | Same `SubjectId`; fresh epoch | Fresh successor memberships/bindings after proof | Surviving objects remain history; fresh current eligibility/purpose/disclosure/explanation | Entirely fresh authority chain bound to successor | Fresh enrollment/subscriptions/cursors | Fresh projections/recipients/receipts | No predecessor authority or automatic claim eligibility |
| Backup restore/failover | Reconcile against current person and epoch state, never older snapshot authority | Terminal IDs/handles and epochs win over restored older live state | Erased/revoked/corrected lifecycle wins; unavailable dependencies remain unavailable | Old sessions/grants/tokens cannot become current | Old cursor/checkpoint does not recover authority | Old package/receipt cannot be relabeled current | Fails closed until authoritative cuts reconcile; ParticipationEpoch and OAuth origin gaps prevent full proof (M1, M2) |

## Threat and invariant audit

| Audit target | Result | Basis |
| --- | --- | --- |
| False merge | Pass with bounded residual risk | Similarity/name/email/device/graph signals cannot auto-merge; contested review, notice, appeal, split, and invalidation are explicit (`identity-context-and-external-account-binding.md:124-155`) |
| Missed duplicate | Pass with bounded residual risk | Provisional/suspected-duplicate states and uniform portable-influence bounds avoid both unrestricted duplication and secret adverse treatment |
| External principal recycling | Pass | Versioned issuer/scope/subject key, quarantine, provider-loss/recycling disposition, new namespace version and fresh proof; new controller inherits nothing (`identity-context-and-external-account-binding.md:38-63,111-122`) |
| Direct-signup/OAuth concurrency | Membership pass; OAuth Major | One create-or-bind ceremony and pair reservation serialize membership. OAuth does not retain the exact membership lineage (M2) |
| Ownership split | Membership pass; epoch Major | Identity is singular owner of person/membership/binding; Registry only owns application-to-tenant. ParticipationEpoch has no one writer (M1) |
| Membership states and terminal successors | Pass | Pair-reserving and terminal sets, legal transitions, epochs, create/reactivate/rejoin, dependency fence, and non-reassignment are explicit (`identity-context-and-external-account-binding.md:67-109`) |
| Claim continuity versus old authority | Pass with two Minor repairs | Central rule is correct; envelope field and conflicting shorthand need repair (m1, m3) |
| Person exit/re-entry/erasure | Major | Privacy, retention, and claim semantics are good; authoritative epoch lifecycle missing (M1) |
| Tenant/application succession | Pass | Application ownership immutable by ID; successor gets new coordinates and explicit rebinding; old authority does not transfer |
| Restore/failover | Major dependency | General non-resurrection and reconciliation are strong, but M1/M2 leave two authority coordinates unprovable |
| Privacy/non-correlation | Pass with Minor handle ambiguity | Canonical IDs remain internal; app-scoped handles/aliases and non-enumeration are strong. Reconcile `SubjectHandle` (m2) |
| Human consent-only OAuth atomic terminal completion | Pass except origin-membership lineage | One consent semantic grantor, no substituted consent, atomic code redemption and terminal completion, replay fencing are explicit |
| Subjectless workload OAuth | Pass | No nullable/synthetic human, separate mandate/grant/transaction, no refresh, no conversion or human impersonation |
| Sole Operation model | Pass | One owner of idempotency, phase, effect knowledge, and result; transport/batch/delivery are projections |
| Ordinary event enrollment/gap/cursor | Pass | Frozen wildcard resolution, scoped identifiers, monotonic sequence, gaps/checkpoints/cursor rules, terminal subscription behavior are explicit |
| Independent control notices | Pass | Separate signed channel, inbox/controller/key lifecycle, canonical target binding, replay/gap/receipt/decommission behavior survive ordinary grant revocation |
| Scoped application shell exceptions | Pass | Shell remains multi-application but exceptions are named, bounded, non-authoritative, and do not create rival identity/tenant/operation state |
| Attacks, due process, and authority | Pass with bounded empirical gates | Sybil/collusion/whitewashing/capture/false-merge/missed-duplicate risks are not claimed solved; notice, contest, reasons, review, appeal, and remedy remain explicit |
| Production/readiness overclaim | No production overclaim; stale phase text | `PLAN.md:360,389` keeps implementation unauthorized and leaves N6/G73 open. `status-and-readiness.md:48-50` is stale (m4) |

## Prior rejected reviews and reconciliation audit

I read the three required rejected reports in full and cross-checked their reconciliation registers against current consumers:

1. `knowledge/references/ratahq-okf-0.2-integration-protocol-cold-review-b9a542c.md` and `knowledge/prior-art/integration-protocol-review-b9a542c-reconciliation.md`;
2. `knowledge/references/ratahq-okf-0.2-identity-integration-cold-review-3a7db4e.md` and `knowledge/prior-art/identity-integration-review-3a7db4e-reconciliation.md`;
3. `knowledge/references/ratahq-okf-0.2-final-identity-integration-cold-review-7f2351b.md` and `knowledge/prior-art/final-identity-integration-review-7f2351b-reconciliation.md`.

The reconciliation history is preserved rather than rewritten as success. The current commit genuinely repairs the earlier identity-context ontology, rival membership ownership, ambiguous membership identifiers, missing workload model, rival Operation vocabularies, event enrollment/cursor defects, human authorization terminal completion, and control-notice dependence. The current findings are not simple repeats of those reports: M1 emerges from the newly strengthened re-entry/person-terminal model, and M2 is an indirect consumer gap between the strengthened membership contract and the OAuth aggregate schema.

The reconciliation registers and green tests therefore support historical traceability but do not discharge this independent semantic review.

## Gate and checker assessment

The repository's checkers explicitly disclaim semantic proof, which is correct. At the target commit:

- `python3 scripts/check_integration_protocol_repair.py knowledge --check all` passed and printed that the identity, membership, Operation/OAuth, event/evolution, and rejected-review structural checks passed, followed by “not semantic proof.”
- `bash scripts/test_integration_protocol_repair_checks.sh` passed all 69 destructive mutations.
- `bash scripts/test_integration_protocol_repair.sh` printed `ALL_INTEGRATION_PROTOCOL_REPAIR_GATES_OK`.
- `python3 scripts/okf_lint.py knowledge --check-index-coverage` printed `INDEX COVERAGE: complete` and `OKF 0.2 VALID`.
- `git diff --check` passed.

These results show meaningful regression discipline. They do not refute M1, because no checker can validate the cardinality/state machine of an aggregate that is not defined. They do not refute M2, because the checked OAuth vocabulary can consistently refer to “current membership constraints” without carrying the exact originating membership identity.

`PLAN.md:389` correctly leaves N6/G73 open for an independent exact-commit review and says no implementation is authorized. The new review should therefore be recorded as a rejected readiness gate until both Majors are conceptually repaired and independently rereviewed.

## Notes and explicit non-findings

### N1 — The user's surviving-record concern is now answered correctly

`knowledge/architecture/identity-context-and-external-account-binding.md:109` is the clearest controlling statement: terminal membership does not fictionally erase a committed claim or delivered artifact. A surviving skill, achievement, contribution, or other valid claim remains attached to the canonical human with original source, membership, alias, role, activity, time, authority, and lifecycle provenance. What ends is the old relationship's current authority. A successor receives no inherited presentation or access right. This is the right north-star behavior.

### N2 — One human/many application memberships is coherent

The canonical vocabulary and Identity card consistently say one active canonical `SubjectId` denotes one actual human, one human may have many application memberships, and each pair-reserving membership binds one subject to one application. Applications and tenants cannot enumerate or mutate the human merely because they own an app/account relationship.

### N3 — Create, reactivate, and rejoin are no longer conflated

Only a nonterminal `suspended` membership may reactivate. Create allocates a fresh membership only when no pair-reserving relation exists. A post-terminal rejoin creates a successor with a fresh ID, handle, epochs, proofs, grants, subscriptions, and projections. `leaving`, `terminated`, `superseded`, and `tombstoned` never reactivate.

### N4 — Operation, workload OAuth, events, and control notices are strong repairs

The current concepts provide one authoritative Operation state machine, disjoint subjectless workload authority, atomic human code redemption, frozen ordinary event enrollment, explicit gap/cursor recovery, and an independent signed control-notice path with its own inbox and decommission lifecycle. I found no additional Blocker or Major in those areas beyond M2's human membership lineage.

### N5 — Empirical attack resistance remains a bounded gate, not a false promise

The trust/rating architecture does not claim Markov/global graph computation magically proves trust or eliminates Sybil, collusion, whitewashing, capture, or uncertainty. It requires typed domain/purpose semantics, explicit anchors, uncertainty, sensitivity analysis, bounded residual-influence tests, due process, and safe unavailability. Field validation, production monitoring, and independent replication remain future evidence.

## Readiness decision and repair order

The concept set should not proceed to implementation as a locked production-ready architecture yet. The minimally sufficient next conceptual sequence is:

1. define and integrate the authoritative ParticipationEpoch lifecycle (M1);
2. bind all human OAuth artifacts to the exact originating membership and epochs (M2);
3. close the four Minor vocabulary/envelope/readiness inconsistencies;
4. add property and mutation cases for concurrent re-entry, person-tombstone/new-epoch coexistence, old-grant/new-membership substitution, restore across epoch/grant watermarks, origin-membership loss, and both handle types;
5. run the full historical suites; then obtain another fresh independent cold review of an exact clean commit.

No programming-language decision changes these semantic requirements. Rust, Clojure, Gleam, or another implementation language can encode the chosen model, but none can select the missing authority boundary automatically.

## Final integrity statement

The repository was read only. The mandatory report was written under a freshly created `/tmp` directory, outside the repository. At the end of review, `git rev-parse HEAD` still returned `37b8017f255be168674180892dc223b32c3ddf6d`, `git status --short --branch` still returned only `## main`, and `git diff --check` passed. No repository file was edited, staged, committed, or created by this review.

**Final verdict: `Not ready`.**

**Unresolved actionable findings: 0 Blocker, 2 Major, 4 Minor.**

