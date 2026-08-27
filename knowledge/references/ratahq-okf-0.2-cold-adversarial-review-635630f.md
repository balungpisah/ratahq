# RataHQ OKF 0.2 — independent cold adversarial semantic review

## Review identity

- **Repository:** `/Users/laptopdp/Developer/sabrang/ratahq`
- **Exact reviewed commit:** `635630f331de07b38fe492926183dacef6ed3715`
- **Review mode:** independent, cold, adversarial, read-only semantic review
- **Repository mutation:** none
- **Review artifact:** this Markdown file was created only in a unique directory under `/tmp`
- **North-star under review:** one permanent, non-reassigned canonical `SubjectId` denotes one actual human; that human may participate through many application memberships, while terminal relationship authority never revives and independently retained claims can remain attached to the human under their own provenance, lifecycle, and fresh-use decisions.

## Exact verdict

**Exact verdict: `Not ready`.**

The fourth repair closes the two Majors and four Minors reported against `37b8017`. The new `ParticipationEpoch` aggregate has a singular Identity owner, one-current cardinality, terminal successor semantics, an atomic activation boundary, and downstream invalidation coordinates. Human OAuth descendants now carry one immutable exact `HumanAuthorityOrigin`, so a successor epoch or membership cannot satisfy a predecessor grant. The claim envelope now retains protected origin-membership attribution without turning provenance into current authority. `ApplicationMembershipHandle` is now the sole application-visible member address.

One independent Major remains. The canonical-person aggregate still publishes an incomplete and internally overloaded “control, risk, and data-disposition” state machine. It calls `tombstoned` both the terminal outcome of person-state exit and a payload-minimization condition beneath which a new active participation epoch may operate, but it does not define the current-effect predicate or the legal recovery, merge, split, and post-tombstone transitions. Session issue and every protected effect are required to validate that person state. Consequently, two conforming implementers can reach opposite authorization and erasure outcomes for the same returning human.

Three Minor gaps remain: a blanket participation-epoch sentence contradicts the deliberately human-unbound PAR phase; the integration decision says every membership binds an active epoch even though initial admission intentionally creates a provisional membership under a proposed epoch; and the terminal-binding/rejoin text does not explicitly define the fresh binding record and lineage when the same legitimate external principal is used after terminal leave.

### Severity count

| Severity | Count |
| --- | ---: |
| Blocker | 0 |
| Major | 1 |
| Minor | 3 |
| Note / non-finding | 5 |

There is no evidence of a remaining Blocker. The one Major is an authoritative state-model ambiguity, not a missing implementation detail, so the exact-commit semantic gate cannot close.

## Scope and review method

Before substantive reading, I verified:

- `git rev-parse HEAD` returned exactly `635630f331de07b38fe492926183dacef6ed3715`;
- `git status --short` and `git status --porcelain=v1 -uno` were empty; and
- the worktree contained no staged, unstaged, or untracked repository changes.

I treated gates, checkmarks, tests, prior reviews, and reconciliations as claims to audit, never as semantic proof. The review covered the current OKF 0.2 bundle and indirect consumers, including:

- north star, founding laws, product boundary, vocabulary, readiness, and one-human/many-membership semantics;
- canonical person identity, controller state, duplicate/merge/split repair, participation epochs, memberships, bindings, aliases, sessions, recovery, and application/tenant ownership;
- OAuth human delegation and subjectless workload authority, Operation state, application API, events, subscriptions/cursors, independent control notices, compatibility, and restore;
- evidence authority, canonical claim envelope, claim lifecycle, retained public and private claim behavior, exit, nonparticipation, re-entry, trust ledger, graph eligibility, derivation, projection, disclosure, due process, and governance decision rights;
- architecture owner maps, module catalog, authoritative-state inventory, consistency/failure behavior, restore/failover rules, scenarios, production-readiness boundary, and technology-selection boundary;
- all four rejected integration reviews and their reconciliation registers: `b9a542c`, `3a7db4e`, `7f2351b`, and the 395-line `37b8017` report with CR37-M1/M2/m1–m4;
- `PLAN.md`, repair leaf/node gates, `check_integration_protocol_repair.py`, its 94 destructive mutations, and all aggregate documentation gates.

Semantic review proceeded by reconstructing each authoritative aggregate, its key/cardinality, owner, complete states, legal transitions, effect-time predicate, invalidation dependencies, atomic boundary, successor rule, and restore rule. I then ran adversarial journeys that substituted a successor membership, restored an older snapshot, reused the same provider principal, activated an epoch under an erased person payload, and replayed a pre-selection OAuth transaction.

As corroborating evidence only, the following commands passed at the target commit:

- `python3 scripts/okf_lint.py knowledge --check-index-coverage` — `INDEX COVERAGE: complete`, `OKF 0.2 VALID`;
- `python3 scripts/check_integration_protocol_repair.py knowledge --check all` — all declared structural inventories passed with the checker’s correct “not semantic proof” disclaimer;
- `bash scripts/test_integration_protocol_repair_checks.sh` — `mutations=94`;
- `bash scripts/test_all_gates.sh` — `ALL_CURRENT_GATES_OK`.

## Finding 635-M1 — Canonical-person control/risk/data-disposition is not a complete authoritative state model

**Severity: Major**

### Exact evidence

- `knowledge/architecture/identity-context-and-external-account-binding.md:23-31` makes Identity the singular owner of the person aggregate, including canonical status, controller grants, duplicate cases, merge/split dispositions, and minimal tombstones.
- `knowledge/architecture/identity-context-and-external-account-binding.md:138-148` calls one construct the “canonical-person control, risk, and data-disposition state” and publishes this state-machine shorthand:

  ```text
  provisional -> active -> restricted/suspended -> exiting -> tombstoned
  provisional/active -> suspected-duplicate -> active | contested | merge-authorized
  active/merged -> erroneous-merge-suspected -> contested -> split-authorized
  ```

- That table does not enumerate legal transitions from `restricted` or `suspended` back to a permitted current-control state; it does not define what `merge-authorized`, `merged`, `split-authorized`, or terminal `contested` transition to; and it gives no complete state semantics for controller loss/restoration.
- `knowledge/architecture/identity-context-and-external-account-binding.md:140` simultaneously says `tombstoned` minimizes the person payload and that a later active epoch may be constituted beneath the root “without changing the tombstone.” Thus the same named state is both the terminal end of the published person-state chain and a continuing data-disposition condition compatible with new active participation.
- `knowledge/architecture/participation-epoch-lifecycle.md:54-58` correctly says person payload must not be reactivated, but still describes the old names as one combined “control/risk and data-disposition facet.” It requires every protected effect to check this facet as well as the exact participation epoch without defining which tombstoned/restricted/suspended combinations permit which effects.
- `knowledge/architecture/participation-epoch-lifecycle.md:70-76` makes the canonical-person control/risk and invalidation fact the first mandatory current-authority cut.
- `knowledge/architecture/authentication-session-and-recovery.md:49-53` binds sessions to the person epoch and requires Identity’s current state, while `:72-76` places `membership-and-person-state-validated` on the only successful login path. It does not say whether a tombstoned person root with a newly active participation epoch passes, challenges, or fails.
- `knowledge/architecture/authoritative-state-and-lifecycle.md:30` exposes commands to restrict, suspend, begin exit, and tombstone the human aggregate, but no corresponding complete state inventory, recovery commands, or valid-combination table.
- `knowledge/architecture/consistency-and-failure-model.md:23-29` requires one accepted transition order per aggregate, and `:132-159` requires restore to reconcile canonical-person invalidation before reopening. The person aggregate currently lacks the closed transition system against which that reconciliation can be evaluated.

### Why this is a conceptual defect

This is not a request to select a database enum or code structure. The concept must answer which authoritative fact determines current human control/risk eligibility while an independently retained person tombstone determines payload disposition. It currently supplies one overloaded state vocabulary and requires downstream enforcement to consult it, but does not give one deterministic answer.

### Adversarial journey

1. Human H exits participation. Epoch E1 becomes `exited`; memberships become terminal; the person payload is minimized and the person facet reaches `tombstoned` under the published chain.
2. H later proves continuity and activates successor epoch E2 under the same `SubjectId`, as the new participation contract expressly permits without changing the tombstone.
3. Application A creates successor membership M2 and H attempts login and OAuth approval.
4. One implementation treats `person=tombstoned` as terminal and rejects session issue despite active E2. A second changes `person` back to `active`, risking forbidden payload/state resurrection. A third ignores person state whenever the epoch is active, allowing a later person-control suspension or unresolved duplicate risk to be bypassed.
5. A restore sees the same root tombstone, active E2, current controller grant, and old person-state chain but has no valid-combination table or transition order establishing which interpretation is authoritative.

The same ambiguity appears without exit: a person-level `suspended` or `restricted` state has no legal remediation transition, while `merge-authorized` and `split-authorized` are neither clearly terminal decisions nor clearly person states. Implementers must invent authority behavior.

### Consequences

- legitimate re-entry can be permanently unavailable even after every epoch decision is valid;
- a workaround can reactivate or reconstruct an erased person payload;
- another workaround can ignore a current control-risk suspension because participation is active;
- merge/split/controller recovery can have divergent transition semantics across modules;
- session, OAuth, membership, derivation, projection, cache, and restore enforcement cannot share one exact current-person predicate;
- checker and property tests cannot enumerate all legal/illegal person-state combinations.

### Required conceptual repair

Choose one authoritative model and propagate it:

1. Prefer separate, orthogonal facts/aggregates: a permanent `PersonContinuity` root and field/object `PersonDataDisposition`, a complete current `PersonControlRisk` state machine, and explicit duplicate/merge/split case lifecycles; or define an equally precise product-state Cartesian model with valid combinations.
2. Give every fact one key, singular Identity writer, monotonic revision/invalidation coordinate, complete state inventory, legal transitions, terminal rules, and restore precedence.
3. Define the exact predicate used by membership/session/OAuth/derivation/projection effects when an active epoch exists beneath a minimized/tombstoned payload.
4. State how controller proof is created, suspended, recovered, transferred, or revoked without reconstructing erased payload.
5. Define merge-authorized/merged/split-authorized outcomes and their relationship to the continuing root, successor epochs, memberships, and claim attribution.
6. Add valid-combination and restore tests for tombstoned-payload + active epoch, suspended-control + active epoch, controller recovery, merge/split, and second exit.

## Finding 635-m1 — Blanket epoch binding contradicts the intentionally human-unbound PAR phase

**Severity: Minor**

### Exact evidence

- `knowledge/architecture/participation-epoch-lifecycle.md:33-35` says every current human OAuth transaction records the exact `ParticipationEpochId` and invalidation coordinates.
- `knowledge/architecture/oauth-delegation-and-grant-lifecycle.md:31-40` correctly defines `HumanAuthorityOrigin` but explicitly says the authorization transaction is human-unbound at PAR acceptance and is bound only at human selection before rendering or consent.
- `knowledge/architecture/oauth-delegation-and-grant-lifecycle.md:42-47` repeats that a current `AuthorizationTransaction`/PAR is initially human-unbound.
- `knowledge/architecture/multi-application-integration-protocol-decision.md:110-114` also preserves the correct unbound-PAR rule.
- `scripts/check_integration_protocol_repair.py:367-387` requires the blanket “Every current human ... OAuth transaction” sentence as proof of downstream binding, while `scripts/test_integration_protocol_repair_checks.sh:328-331` makes removing it a failing mutation. The checker therefore positively preserves the contradiction instead of recognizing the lifecycle-qualified exception.

### Consequence

An implementation following the participation card literally must either select a human/epoch before authentication, accept a caller-supplied origin, or refuse valid PAR objects. The OAuth owner correctly forbids all three. The detailed OAuth contract makes the intended behavior recoverable, so this is Minor rather than Major, but the summary and test should not contradict the owner.

### Required repair

State that a human-delegation PAR is explicitly unbound until the one compare-and-set human-selection transition. From that transition onward, the transaction and every descendant carry the identical immutable `HumanAuthorityOrigin`. Update the checker and mutation to require the qualified rule rather than the blanket sentence.

## Finding 635-m2 — Integration summary says provisional memberships bind an active epoch

**Severity: Minor**

### Exact evidence

- `knowledge/architecture/identity-context-and-external-account-binding.md:125-134` intentionally creates a provisional `SubjectId`, proposed `ParticipationEpoch`, and first provisional membership in one atomic ceremony; no membership becomes active until epoch activation.
- `knowledge/architecture/identity-context-and-external-account-binding.md:179-183` explicitly says a membership may remain provisional before epoch activation and may enter `active` only under an active epoch.
- `knowledge/architecture/participation-epoch-lifecycle.md:60-66` makes epoch activation plus any included first membership one serializable commit.
- `knowledge/architecture/multi-application-integration-protocol-decision.md:53-55` instead says “Each membership records one exact active `ParticipationEpochId`” while listing `provisional` as a pair-reserving membership state.

### Consequence

The summary can be read to prohibit the deliberate pre-activation provisional membership, to prematurely label the proposed epoch active, or to weaken the atomic activation contract. The detailed owner cards are unambiguous, so the inconsistency is bounded.

### Required repair

Say that every membership records exactly one `ParticipationEpochId`; a provisional first membership may bind the one reserving proposed/review epoch, while a membership may become or remain effect-authorizing only when that exact epoch is active. Add a contradiction mutation for “every membership binds an active epoch.”

## Finding 635-m3 — Same-principal rejoin lacks an explicit fresh binding-record identity and lineage rule

**Severity: Minor**

### Exact evidence

- `knowledge/architecture/identity-context-and-external-account-binding.md:54-64` limits one active exact external principal/account reference to one subject and one pair-reserving membership.
- `knowledge/architecture/identity-context-and-external-account-binding.md:100-110` correctly requires a post-terminal successor membership with fresh ID, handle, epochs, proofs, grants, subscriptions, and projections.
- `knowledge/architecture/identity-context-and-external-account-binding.md:112-123` says each binding is subordinate to exactly one pair-reserving membership, terminal binding states never reactivate, and an old exact key cannot be silently rebound.
- `knowledge/architecture/identity-context-and-external-account-binding.md:186-197` requires leave to revoke/quarantine bindings and later join to create a successor membership, but does not explicitly state the key/identity, predecessor link, or create transition for a new binding that uses the same legitimate provider principal after the old binding is terminal.
- `knowledge/trust/re-entry-after-exit.md:44-57` requires fresh proof and create-or-bind but likewise leaves that binding-record transition implicit.

### Adversarial journey

H leaves application A, terminalizing M1 and revoking binding B1 for external principal P. H later legitimately rejoins A using the same provider account P. The model clearly requires new membership M2 and forbids B1 reactivation, but it does not explicitly say whether Identity creates B2 keyed by `(M2,P)` under an independent active uniqueness reservation, transfers B1, or mutates B1’s parent. A storage design keyed only by P could overwrite historical linkage; one keyed by membership could create B2 safely. The conceptual model should select the latter behavior without selecting storage technology.

### Consequence

This does not revive old OAuth authority because `HumanAuthorityOrigin` contains M1, but it leaves a small gap in external-principal history, collision reservation, audit, and rejoin conformance. It is therefore Minor.

### Required repair

Define a binding’s immutable identity or immutable composite key, predecessor/successor lineage, and fresh-create rule. State that an explicitly proven same-human rejoin may create a new binding subordinate to M2 using the same exact principal key only after B1 is terminal and the active uniqueness reservation is serializably reacquired; B1 never changes parent or state. Distinguish this from provider-subject recycling, which requires the stricter namespace/version and new-controller path.

## Cross-card consistency matrix

| Concern | Authoritative card(s) | Indirect consumers checked | Result |
| --- | --- | --- | --- |
| One human / one canonical continuity root | founding laws; identity/binding | north star, vocabulary, trust ledger, graph, API, restore | Pass with bounded duplicate uncertainty |
| Participation epoch owner and one-current cardinality | participation epoch lifecycle | identity, authoritative state, planes, module catalog, system map, consistency, governance | Pass |
| Epoch lifecycle and terminal successor | participation epoch lifecycle | re-entry, membership, session, OAuth, derivation, projection, restore | Pass except person-root model M1 |
| Initial epoch + first membership atomicity | participation epoch lifecycle; identity/binding | re-entry, authoritative state, governance | Pass; summary wording m2 |
| Membership singular owner/cardinality | identity/binding | registry, planes, module catalog, API, session, integration decision | Pass |
| Suspend/reactivate vs terminal rejoin | identity/binding | session, re-entry, OAuth, scenarios | Pass |
| Same-principal post-terminal binding | identity/binding | re-entry, session | Bounded ambiguity m3 |
| Human OAuth exact origin | OAuth lifecycle | integration decision, API, session, authoritative state, module catalog, restore | Pass after human selection; unbound-PAR wording m1 |
| Workload OAuth subjectlessness | OAuth lifecycle | authentication decision, API, module catalog, system map | Pass |
| Claim survival vs authority survival | authority and claims; claim lifecycle | identity, re-entry, retention, passport, authoritative state, derivation | Pass |
| Protected origin membership provenance | authority and claims | claim lifecycle, module catalog, identity, restore | Pass |
| Sole app-visible handle / non-correlation | identity/binding; vocabulary | API, integration decision, events, consistency | Pass |
| Operation ownership and unknown commit | Operation lifecycle | API, consistency, persistence, module map, scenarios | Pass |
| Ordinary events and cursor gaps | event delivery; API evolution | API contract, persistence, integration decision | Pass |
| Independent control notice after revocation | event delivery | API, data governance, evolution, integration decision | Pass |
| Derivation/projection successor fencing | derivation/rebuild; projection/disclosure | trust graph, consistency, re-entry | Pass |
| Implementation/production claim boundary | status/readiness; PLAN | gates, technology decisions, production checklist | Pass |

## Owner, cardinality, lifecycle, and atomicity audit

| Aggregate / fact | Singular owner | Cardinality | Lifecycle completeness | Atomicity / current-effect cut | Audit result |
| --- | --- | --- | --- | --- | --- |
| Canonical `SubjectId` continuity root | Identity | intended one active canonical root per human; duplicates governed | Incomplete combined person/control/risk/data-disposition machine | Current-person check required but valid combinations missing | **Major fail (635-M1)** |
| `ParticipationEpoch` | Identity | many historical, at most one reserving/current and one active per subject | Complete proposed/review/contest/active/exit/terminal successor model | One CAS activation; optional first membership same commit; restore fail-closed | Pass |
| `ApplicationMembership` | Identity | one pair-reserving membership per subject/application; many terminal historical successors | Complete current/terminal states and create/reactivate/rejoin separation | Epoch/member/binding/person/application cuts; exhaustive fence | Pass |
| External principal/account binding | Identity | one active exact key reservation | States are complete, but fresh same-key successor identity is implicit | Transfer atomic; same-key terminal rejoin needs explicit create rule | Minor gap (635-m3) |
| `HumanAuthorityOrigin` and OAuth descendants | Authority/policy/grants | one exact origin per selected transaction and every descendant | Complete human transaction/grant/code/token/family lifecycle | Origin bound before rendering; preserved at every cut | Pass; pre-selection summary contradiction m1 |
| Workload OAuth | Registry registration + Authority mandate/grant | subjectless principal/client/mandate/grant coordinates | Complete, no refresh/conversion | Revalidated at issuance/introspection/effect | Pass |
| Claim object | Evidence ledger; claimant remains semantic author | one object/version/lifecycle lineage per assertion | Withdrawal/correction/supersession/dispute/revocation/expiry/finality explicit | Origin provenance never current authority; reuse enters fresh selection/derivation | Pass |
| Operation | Application command/query/event module | one operation per exact idempotency coordinate/fingerprint | Complete phase/effect/final model | Domain revision + Operation effect link atomically commit | Pass |
| Subscription/cursor/delivery | Application delivery owners | scoped per application/subscription | Frozen enrollment, gap, cursor, terminal closure explicit | Current authority at selection/dispatch/catch-up; attempt dedup | Pass |
| Control notice channel | Application delivery module | one immutable app/environment/former-recipient channel | Independent terminal lifecycle and restore rules | Signed independent delivery survives ordinary revocation only for negative duty | Pass |
| Selection/derivation/projection | Graph eligibility/derivation and passport projection owners | immutable four-phase chain per request | Invalidation/successor/erase/rebuild explicit | Exact active epoch/member and authority cut at protected read/effect | Pass |

## Adversarial journeys

### J1 — Old grant under successor membership

M1 authorizes T1/G1/RF1, then becomes terminal. H rejoins as M2 under E2. Every descendant of T1 carries immutable M1/E1 coordinates, and refresh/introspection/effect require those exact coordinates current. M2 cannot satisfy them. Restore also reconciles the exact origin. **Result: pass.**

### J2 — Surviving skill after membership termination

An app-witnessed skill claim C1 was attributed under M1. M1 terminates. C1 remains attached to H’s `SubjectId` only if its own retention/lifecycle allows, with protected M1 origin, source, alias/role, attribution assurance, and time. M2 receives no presentation, derivation, consent, or disclosure right. A new projection requires a fresh active epoch, selection authorization, current lifecycle/source authority, purpose, recipient, disclosure, explanation, and contest path. **Result: pass.**

### J3 — Erasure plus legitimate return

E1 exits and person payload is minimized. E2 can be activated under the same continuity root without reconstructing erased material. The participation and claim contracts are correct, but session/protected-effect handling of the still-tombstoned combined person facet is undefined. **Result: Major fail (635-M1).**

### J4 — Concurrent A/B re-entry

Two applications propose return concurrently. The one epoch-reserving Identity slot and CAS revision permit at most one reserving/current epoch. One activation may include its first membership atomically; later memberships bind the same active epoch. **Result: pass.**

### J5 — PAR before human selection

A client submits valid PAR. OAuth correctly holds it human-unbound until authenticated human selection, then CAS-binds one immutable origin before rendering. The participation card’s blanket sentence says the current transaction already records an epoch. **Result: behavior passes under OAuth owner; cross-card contract fails Minor (635-m1).**

### J6 — Same OAuth account after terminal leave

H reuses legitimate principal P to join A after M1/B1 terminalization. M2 must be new and old OAuth state cannot revive. The new binding’s identity and historical relation to B1 remain implicit. **Result: authority safety passes; lifecycle exactness has Minor gap (635-m3).**

### J7 — Restore from pre-exit snapshot

Restore reconciles current person invalidation, every epoch state/tombstone/successor, membership/binding terminal states, HumanAuthorityOrigin, claim lifecycle, grants, subscriptions, projections, and derived invalidation. Old E1/M1/G1 cannot win by timestamp. The unresolved part is the canonical-person combined state and its valid combination with E2. **Result: pass for repaired lineages; Major dependency on 635-M1.**

## Checker and mutation blind spots

1. The checker explicitly disclaims semantic proof, which is correct.
2. It checks ownership and occurrence inventories but does not parse the canonical-person state machine, enumerate its states, validate legal transitions, or compare its valid combinations with participation/session enforcement. Therefore 635-M1 remains green.
3. It positively requires the blanket “Every current human ... OAuth transaction” phrase at `scripts/check_integration_protocol_repair.py:370-387`, while another checked card requires PAR to remain human-unbound. The corresponding mutation at `scripts/test_integration_protocol_repair_checks.sh:328-331` protects the contradiction.
4. It requires exact membership-to-epoch phrases but has no mutation distinguishing “binds one exact epoch” from “binds one exact active epoch,” so 635-m2 remains green.
5. It checks binding states and terminal non-reactivation but not creation of a fresh same-principal binding under a successor membership, so 635-m3 remains green.
6. The 94 mutations are valuable regression alarms for known failures. They cannot establish state-machine completeness, valid cross-product combinations, or absence of ambiguous authority predicates.
7. `bash scripts/test_all_gates.sh` reports all current executable gates green while N6/G73 intentionally remain a human semantic review gate. That is honest; the passing output must not be interpreted as closure.

## Prior rejected-review reconciliation audit

I read and cross-checked the four required rejected reports and their registers:

1. `b9a542c` — installation/application/tenant cardinality, Operation ownership, OAuth integration, event correlation/signatures/notices/evolution;
2. `3a7db4e` — rival Operation vocabularies, missing workload OAuth, wildcard enrollment, event gap/cursor semantics, and checker scope;
3. `7f2351b` — membership ownership/lifecycle, human OAuth completion, independent control-notice delivery, and checker exactness;
4. `37b8017` — authoritative ParticipationEpoch, exact origin membership for human OAuth, claim-origin provenance, handle singularity, claim-survival wording, and readiness phase.

The current commit genuinely closes every previously actionable item in its intended area. This review does not reopen the rejected installation model, persona doctrine, rival Operation enums, fake/null workload subject, wildcard enrollment, cursor gap, notice-channel, or predecessor-grant defects. Finding 635-M1 is narrower: CR37-M1 added a correct participation aggregate but exposed that the separately retained canonical-person state model is not itself complete enough for the mandatory dual check.

## Explicit non-findings and retained strengths

### 635-N1 — The user’s surviving-record distinction is correct and now normative

A terminal membership ends relationship authority, not the truth that an independently retained skill, achievement, or contribution claim was made. The claim stays attached to the canonical human with original source and protected membership provenance under its own lifecycle. Erased, revoked, withdrawn, or otherwise terminal material does not resurrect. Any current use requires fresh epoch, eligibility, purpose, derivation, disclosure, recipient, explanation, and contest decisions.

### 635-N2 — Successor substitution is closed for human OAuth

The immutable origin includes subject/person invalidation, exact participation epoch/revision/invalidation, exact originating membership/membership/binding epochs, application, and tenant. It is copied through consent, grant, code, access token, and refresh family. A successor cannot refresh, introspect, or exercise the predecessor chain.

### 635-N3 — One human / many private application relations is coherent

One canonical human can have many memberships and aliases without exposing a global public identifier. `ApplicationMembershipHandle` is the sole application-visible address, is app- and membership-scoped, and changes on terminal rejoin. Apps cannot enumerate other memberships merely because RataHQ maintains protected continuity.

### 635-N4 — Operation, workload OAuth, event evolution, and notices remain coherent

The single Operation aggregate retains exact effect knowledge and unknown-commit behavior. Workload authority remains subjectless, mandate-backed, no-refresh, and nonconvertible. Event IDs/cursors are subscription-scoped, wildcard sets are frozen, gaps cannot be skipped, and mandatory control notices use a separately signed post-revocation channel.

### 635-N5 — No implementation or production-readiness overclaim

The bundle selects conceptual owners, cardinalities, state semantics, interface responsibilities, language/protocol decisions, failure behavior, and future evidence obligations. It does not claim working code, admitted dependencies, deployed controls, field validation, numeric trust formula, proven Sybil resistance, production operation, or independent replication.

## Required repair order

1. Repair the canonical-person control/risk/data-disposition model (635-M1) and propagate its exact current-effect predicate to session, OAuth, membership, derivation, projection, restore, module catalogs, scenarios, checker, and mutations.
2. Qualify the participation-epoch downstream sentence for pre-selection human-unbound PAR (635-m1).
3. Correct the integration summary so provisional membership can bind the one reserving proposed epoch and only effect-authorizing membership requires that epoch active (635-m2).
4. Define fresh same-principal binding identity/lineage under successor membership (635-m3).
5. Add destructive contradictions and model scenarios for every repaired boundary; run all historical suites.
6. Commit an exact clean repair and obtain another independent cold semantic review. Close N6/G73 only if it reports zero Blockers and zero unresolved Majors.

## Implementation-boundary statement

This review neither requests nor authorizes implementation. The required repairs select conceptual state and authority semantics only. They do not choose a programming language, database representation, transaction engine, identity-proofing provider, OAuth library, cryptographic suite, deployment topology, or numeric trust method. Rust, Clojure, Gleam, or any other language cannot resolve the remaining authoritative-state ambiguity by itself.

## Final integrity statement

The RataHQ repository was not edited by this review. The only created artifact is this report in `/tmp`. At final verification, the report records the exact reviewed commit and the repository’s clean state. The exact verdict remains **`Not ready`** with **0 Blockers, 1 Major, 3 Minors, and 5 Notes/non-findings**.
