# RataHQ OKF 0.2 cold adversarial semantic review — `e79bd4d`

## Review identity

- Repository: `/Users/laptopdp/Developer/sabrang/ratahq`
- Reviewed commit: `e79bd4da65a3dfb950bf1e779e2a253b11296cae`
- Commit subject: `Separate canonical person state from participation`
- Review mode: fresh, independent, cold, adversarial semantic review
- Repository mutation: none
- Review artifact: this temporary Markdown file; it is not part of the repository
- Exact verdict: **Ready with bounded nonblocking corrections**

This verdict means the exact reviewed commit has no Blocker and no Major conceptual defect in the reviewed identity/integration boundary. It is eligible to satisfy the requested semantic-closure criterion of zero Blockers and zero unresolved Majors. Two Minor cross-card wording/readiness defects should be repaired because they can mislead an implementer or the next reviewer. This verdict does **not** authorize implementation, dependency admission, deployment, personal-data processing, production use, or any claim of empirically demonstrated attack resistance.

## Exact commit and cleanliness proof

### Opening proof

Before substantive review:

```text
$ git rev-parse HEAD
e79bd4da65a3dfb950bf1e779e2a253b11296cae

$ git status --porcelain=v1 | wc -l
0
```

The commit identity was also inspected directly:

```text
commit e79bd4da65a3dfb950bf1e779e2a253b11296cae
AuthorDate: Fri Aug 28 04:53:28 2026 +0700
CommitDate: Fri Aug 28 04:53:28 2026 +0700
Subject: Separate canonical person state from participation
```

### Closing proof

After the complete read, semantic attacks, and checker execution:

```text
$ git rev-parse HEAD
e79bd4da65a3dfb950bf1e779e2a253b11296cae

$ git status --porcelain=v1
<no output>

$ git diff --check
<no output>

$ git ls-files --others --exclude-standard | wc -l
0

$ git diff --quiet
exit 0

$ git diff --cached --quiet
exit 0
```

The repository therefore ended on the exact requested commit with no staged, unstaged, or untracked repository changes.

## Severity counts

| Severity | Count | Gate consequence |
| --- | ---: | --- |
| Blocker | 0 | None |
| Major | 0 | None; the exact review does not require `Not ready` |
| Minor | 2 | Repair for clarity and current phase truth; nonblocking to the zero-Blocker/zero-Major semantic gate |
| Note / explicit non-finding | 5 | Retained strengths or bounded limitations, not defects |

## Scope and method

I did not review only commit `e79bd4d`'s diff, its checkmarks, or its gate summary. I used the diff only to identify the newest repair surface, then reviewed the current bundle as a whole and searched all indirect consumers.

The measured repository scope was:

- 165 Markdown files under `knowledge/`, 20,162 lines total;
- 141 active/non-reference Markdown files, 12,715 lines total;
- 24 reference Markdown files, 7,447 lines total; and
- 32 Python or shell checker/test scripts.

The review method combined:

1. complete current-file inventory, front-matter/title/description inspection, and repository-wide full-text searches across the active bundle;
2. line-by-line reading of every load-bearing current identity, participation, membership, binding, OAuth, claim, retention/exit/re-entry, authorization, derivation/projection, authoritative-state, module, integration-protocol, readiness, and trust-ledger card;
3. complete reading of all five preserved rejected integration reviews and all five reconciliations;
4. explicit tracking of `635-M1`, `635-m1`, `635-m2`, and `635-m3` into their current normative cards and indirect consumers;
5. owner/cardinality/state/transition/atomicity/current-cut/restore and valid-combination audits;
6. hostile journey simulation for races, successor substitution, partial merge/split, restore resurrection, privacy leakage, erasure, and claim-authority laundering; and
7. direct execution and adversarial interpretation of the repository's textual checks, destructive mutation suite, and aggregate gates.

Historical review artifact verification:

| Review | Lines | SHA-256 | Historical verdict |
| --- | ---: | --- | --- |
| `ratahq-okf-0.2-integration-protocol-cold-review-b9a542c.md` | 329 | `55d2493b7366f82fbd4548efd4ecf3b3f3438e481a96d2bb3edd2b4ffd947103` | Not ready for further technology selection |
| `ratahq-okf-0.2-identity-integration-cold-review-3a7db4e.md` | 682 | `102dfae0ba246db0523005905c6831d00a94f5fdf7cf10ea9f06a9ed3279525f` | Not ready to proceed to the next architecture phase |
| `ratahq-okf-0.2-final-identity-integration-cold-review-7f2351b.md` | 708 | `3d3fdb40d9b62db6357a92632f7f6507d0815c202d5faad663ea724b0b3c4a04` | Not ready for the next conceptual-architecture phase |
| `ratahq-okf-0.2-cold-adversarial-review-37b8017.md` | 395 | `99c3ac2d66843efc1753ddf5891d522621b5438254ecb03012562bbe8a9fa81e` | Not ready |
| `ratahq-okf-0.2-cold-adversarial-review-635630f.md` | 306 | `ab6f4cb5e699f02862d3d670dfca108525f77087429f0f55dfb569078c0c6904` | Not ready |

The measured line counts and hashes match the immutable identities stated by the five reconciliations and the repair checker. The reconciliations total 237 lines and explicitly remain repair registers rather than passing evidence.

## Findings

### E79-m1 — Status card names an already-repaired historical rejection as the current readiness reason

**Severity: Minor**

**Location:** `knowledge/vision/status-and-readiness.md:48-52`, specifically line 50.

The status card correctly says that the bundle now contains the knowledge foundation, conceptual model, conceptual architecture, reference-architecture principles, and technology-selection decisions, and that all are pre-implementation. It then says, however, that the current identity/integration architecture is specifically blocked because “the 37b8017 review requires authoritative participation-epoch and exact human-OAuth origin-membership lineage repairs.”

That sentence is no longer current phase truth:

- the `37b8017` reconciliation records `CR37-M1` and `CR37-M2` as accepted repairs in `knowledge/prior-art/cold-review-37b8017-reconciliation.md:24-33`;
- the later preserved `635630f` review accepted those two repaired lineages and instead rejected a separate overloaded canonical-person model, as recorded in `knowledge/prior-art/cold-review-635630f-reconciliation.md:18-31`;
- commit `e79bd4d` contains the accepted `635-M1/m1/m2/m3` repair set; and
- the live planning/gate artifacts await this later exact-commit semantic review rather than the already-superseded `37b8017` repair step.

**Adversarial consequence:** a downstream reader following the designated readiness card can reasonably conclude that the current work item is still ParticipationEpoch/HumanAuthorityOrigin repair, skip the canonical-person repair lineage, or report the wrong blocking review. The authoritative semantic cards themselves remain correct, so this is not a Major owner/lifecycle defect.

**Required repair:** retain the generic rule that any unresolved exact-review Blocker or Major blocks readiness, but replace the historical `37b8017`-specific clause with current phase truth. The card should identify the `635630f` findings as repaired and this exact `e79bd4d` review as the independent closure evidence, or avoid hard-coding one obsolete review while linking to the live gate/reconciliation chain.

**Checker blind spot:** `scripts/check_integration_protocol_repair.py:635-644` requires only the generic phase inventory, “All remain pre-implementation,” and the phrase “unresolved Blocker or Major.” Its stale-phase forbidden strings detect an older “conceptual architecture is next” sentence, not an obsolete review pointer. The corresponding mutation at `scripts/test_integration_protocol_repair_checks.sh:396-399` proves phrase presence, not chronological truth.

### E79-m2 — Exit shorthand says all RataHQ identity resolution ends although internal continuity resolution must survive

**Severity: Minor**

**Location:** `knowledge/passport/retention-erasure-and-exit.md:31-39`, specifically line 35.

The exit card says that exit ends “identity resolution by RataHQ.” Read literally, that includes the protected internal identity-resolution capability needed to preserve one-human/one-`SubjectId`, prevent reassignment and duplicates, attach independently retained claims to the same human, and recognize a legitimate return.

Current authoritative consumers say the narrower and coherent rule:

- the same card says return creates a new epoch on the same canonical person when continuity is established (`retention-erasure-and-exit.md:37`);
- post-exit state retains purpose-bounded canonical non-reassignment and duplicate-prevention state while private aliases and memberships are erased/restricted (`knowledge/trust/nonparticipant-and-post-exit.md:22-32`);
- return resolves the same `SubjectId`, and an apparent newcomer remains provisional/suspected-duplicate rather than gaining a clean second identity (`nonparticipant-and-post-exit.md:40-42`; `knowledge/trust/re-entry-after-exit.md:18-34`);
- the canonical root remains canonical after exit and is distinct from erasable payload (`knowledge/architecture/canonical-person-continuity-control-and-data-disposition.md:37-43`); and
- a successor epoch may use the minimal protected continuity marker without reconstructing erased content (`knowledge/architecture/participation-epoch-lifecycle.md:54-58`).

**Adversarial consequence:** a conforming implementer who follows the broad exit sentence could delete or disable the minimal internal resolution/collision function, permitting a returning human to receive a second canonical ID or making independently retained person-attached claims unreachable. Another implementer following the authoritative architecture would retain it. That is an avoidable cross-card ambiguity. Because the detailed authoritative cards and adjacent return sentence strongly disambiguate the intended rule, the defect is Minor rather than Major.

**Required repair:** say that exit ends future **application-facing, passport-discovery, and person-level product resolution**, while purpose-bounded internal canonical continuity, non-reassignment, duplicate prevention, rights/remedy routing, and authorized return resolution may remain. State explicitly that this minimal remainder is not discoverability, an ambient dossier, or authority to reconstruct erased data.

**Checker blind spot:** the current repair checker verifies claim survival, person-state separation, return combinations, and high-signal token inventories, but it does not reject the broad phrase “identity resolution by RataHQ” or model the difference between public/product resolution and protected internal continuity resolution.

## Cross-card semantic matrix

| Concern | Authoritative owner/card | Required cross-card consumers reviewed | Result |
| --- | --- | --- | --- |
| Human referent and permanent ID | Identity; `canonical-person-continuity-control-and-data-disposition.md:17-43` and `identity-context-and-external-account-binding.md:17-35` | principles, vocabulary, state inventory, system map, module catalog, consistency, privacy, re-entry | Coherent: one non-reassigned `SubjectId` denotes one actual human; epistemic uncertainty is a protected case, not permission for personas |
| Current human control | Identity; `PersonControlRisk` plus `ControllerGrant` at canonical-person card lines 45-77 | auth/session, OAuth, participation, derivation, projection, restore | Coherent: enabled is necessary but insufficient; terminal grants never revive; restricted/suspended/recovery-held/uncontrolled have narrow predicates |
| Duplicate/merge/split adjudication | Identity storage; constituted adjudicator semantic decision; canonical-person card lines 79-97 | decision rights, membership assignment, participation epochs, claims, invalidation, remedy | Coherent: separate case aggregate, scoped interim effect, atomic manifest, repair-held path, no suspicion-as-standing |
| Field/object retention and erasure | Identity record owner with retention/erasure decision authority; canonical-person card lines 99-111 | exit, claims, derivations, projections, restore | Coherent: object-scoped, monotonic minimization, terminal erased version, no payload rehydration |
| Participation period | Identity; `participation-epoch-lifecycle.md:18-66` | membership, session, OAuth, derivation, projection, rights, re-entry | Coherent: one reserving/current epoch, one active, terminal successor only, atomic optional first membership |
| Application membership | Identity; `identity-context-and-external-account-binding.md:68-110` | Registry, OAuth/session, application API, events, projections, re-entry | Coherent: one pair-reserving relation per human/application; terminal return creates fresh ID/handle/epochs/authority |
| Principal/account binding | Identity; identity card lines 112-125 | auth/session, OAuth, cache, restore, provider adapters | Coherent: immutable `BindingId`, one parent, terminal predecessor, serializable exact-key reacquisition, recycling is a different branch |
| Surviving claim object | Evidence owner/claimant authority; `authority-and-claims.md:20-42`, `claim-lifecycle.md:46-50` | identity, exit, passport, re-entry, authoritative state | Coherent: attached to human with protected original provenance; provenance grants no current relationship authority |
| Human OAuth delegation | Authority, policy, and grants; `oauth-delegation-and-grant-lifecycle.md:20-54` | participation, membership, session, API contract, effect enforcement | Coherent: PAR unbound before CAS selection; every descendant carries identical immutable `HumanAuthorityOrigin`; no successor substitution |
| Workload OAuth | Authority plus Registry-owned client/workload registration; OAuth card lines 20-27 and 42-54 | API, authentication, operation/effect boundary | Coherent: subjectless, no nullable/fake human, no refresh family, cannot convert to human delegation |
| Operation/effect knowledge | Domain owner of one canonical `Operation` aggregate | API, OAuth issuance/effects, delivery, persistence, consistency | Coherent: one state model, explicit unknown commit, no transport-success rival authority |
| Ordinary events/cursors | Event delivery owner under frozen subscription revision | API evolution, contract, persistence, integration decision | Coherent: recipient-scoped IDs, gap before cursor advance, bounded catch-up, no future wildcard enrollment |
| Mandatory control notices | Independent `ControlNoticeChannel` | events, API contract/evolution, data governance, app deletion | Coherent: narrow post-revocation delivery power survives without ordinary data authority |
| Derivation and projection | Four-phase derived-state owners; exact source/decision lineage | current person, epoch, membership, binding, claims, flow, restore | Coherent: exact predecessors are dependencies; successor never satisfies predecessor; full rebuild remains oracle |
| Privacy and non-correlation | Identity handles/aliases plus flow/disclosure policy | application API/events, errors, search, audit, exports | Coherent: one human does not become an app-visible global join key; application sees only scoped membership handle |
| Restore/failover | Each aggregate owner under ordered reconciliation | roots, control, cases, data, epochs, membership/binding, grants, claims, cursors, derived state | Coherent: higher invalidation/more restrictive terminal fact wins; old positive state cannot restore authority |
| Readiness | Status card and gate/reconciliation chain | plan, gates, historical reviews, semantic review | One Minor chronological drift: E79-m1 |
| Exit identity resolution | Retention/exit shorthand under canonical Identity authority | nonparticipant, re-entry, canonical root, claims | One Minor scope ambiguity: E79-m2 |

## Owner and cardinality audit

| Fact | Singular transition owner | Key/cardinality | Audit result |
| --- | --- | --- | --- |
| `PersonContinuityRoot` | Identity | one per non-reassigned `SubjectId`; one human intended to have at most one active canonical ID | Pass |
| `PersonControlRisk` | Identity | exactly one per `SubjectId`; current controller grants are referenced, not fused into participation | Pass |
| `ControllerGrant` | Identity | grant lineage under person; multiple active only under explicit quorum/ceiling policy | Pass |
| `IdentityResolutionCase` | Identity storage; constituted adjudicator decides | separately keyed non-reassigned `IdentityCaseId`; may scope one or several affected persons/relations | Pass |
| `PersonDataDisposition` | Identity record owner under semantic retention/erasure authority | one per `(SubjectId, ProtectedObjectOrDataClassId)` revision | Pass |
| `ParticipationEpoch` | Identity | many historical, at most one reserving/current and at most one active per subject | Pass |
| `ApplicationMembership` | Identity, not Registry | one pair-reserving membership per `(SubjectId, ApplicationId)`; exactly one epoch and immutable owning tenant coordinate | Pass |
| `Binding` | Identity | immutable non-reassigned `BindingId`; one parent membership; one active exact external/account key reservation | Pass |
| `ApplicationId -> TenantId` | Tenant/application Registry | exactly one immutable owner for identifier lifetime; transfer creates successor application | Pass |
| Human OAuth artifacts | Authority, policy, and grants | one immutable human origin; one decision/grant/code maxima per transaction; descendants retain exact parents | Pass |
| Workload OAuth artifacts | Authority, with Registry registration | subjectless tagged variant; one current grant per exact mandate coordinate; zero refresh families | Pass |
| Claim | Evidence/claim aggregate owner acting for the actual claimant/source authority | original subject plus conditional protected membership attribution or explicit independent basis | Pass |
| `Operation` | responsible domain owner | one idempotency coordinate and one authoritative effect-knowledge/final-outcome aggregate | Pass |

No rival writer or hidden cardinality shortcut was found. Registry never owns human membership; authentication does not own personhood or participation; OAuth does not create identity; claim provenance does not authorize relationship effects; applications cannot enumerate sibling memberships.

## Lifecycle completeness audit

### Canonical-person facts

- `PersonContinuityRoot` explicitly covers proposal, canonicalization/refusal, merge supersession, adjudicated split restoration, retirement, and terminal non-reassignment. The root remains canonical across exit and optional-payload erasure.
- `PersonControlRisk` covers unverified, enabled, restricted, suspended, recovery-held, uncontrolled, and retired behavior. Controller loss, recovery, transfer, revocation, terminal grants, and unknown transfer outcome are fail-closed.
- `IdentityResolutionCase` covers opened, investigating, resolution-proposed, contested, authorized, applying, applied, repair-held, dismissed, and closed. Atomic merge/split manifestation is separated from semantic authorization. Appeal can remand/correct/split under decision rights; a later erroneous-merge repair is a new governed case rather than mutation of a closed historical case.
- `PersonDataDisposition` covers retained, restricted, erasure-pending, minimized, and erased. Erased is terminal for that version; minimized can only lose content.

Result: pass. The former overloaded person enum identified by `635-M1` is gone rather than renamed.

### Participation, membership, and binding

- Participation has a closed state inventory, one-current reservation, compare-and-set revision, terminal refusal/exit/supersession/tombstone, successor-only return, activation manifest, and exact first-membership atomicity.
- Membership has a closed state inventory and disjoint `activate`, `unrestrict`, `reactivate`, and `create`. Only `suspended` reactivates; leaving and every terminal state cannot.
- Binding has a closed active/quarantined/terminal lifecycle. It never reparents or revives. Same-key legitimate return first proves predecessor terminality and serializably reacquires the reservation; provider recycling requires namespace/new-controller review.

Result: pass. `635-m2` and `635-m3` are substantively repaired.

### OAuth, operations, claims, delivery, and projections

- Human OAuth transaction, consent, grant, code, access token, and refresh family have explicit independent state sets and terminal behavior. Code redemption and parent completion are one commit.
- Workload principal, mandate, grant, transaction, and token states remain disjoint from human delegation.
- Operation models receipt, evaluation, effect-commit uncertainty, reconciliation, and terminal outcomes without conflating transport status.
- Claim lifecycle expressly preserves withdrawal, correction, supersession, dispute, revocation, expiry, and finality as separable semantics.
- Event delivery distinguishes ordinary subscriptions from independent mandatory control notices and models gap/cursor/frozen-enrollment behavior.
- Derivation/projection uses immutable phases, invalidation, and fresh rebuild rather than current-cache authority.

Result: pass.

## Atomicity and partial-application audit

| Boundary | Required atomic or fail-closed behavior | Result |
| --- | --- | --- |
| First person/epoch/membership creation | provisional person, controller grant, proposed epoch, and first provisional membership created as one bounded branch; membership becomes current only with epoch activation | Pass |
| Epoch activation plus first membership | exact manifest CAS; active epoch and included first membership become current together or neither does | Pass |
| Same-principal terminal rejoin | predecessor terminality plus exact-key reservation reacquisition plus fresh child binding serialized; no reparent | Pass |
| Controller transfer | old grant terminal plus reviewed successor and risk revision in one result; ambiguous result stays held/uncontrolled | Pass |
| Merge/split | semantic decision distinct from atomic application manifest; roots, epochs, memberships, bindings, claims individually dispositioned; ambiguity fenced | Pass |
| Partial external merge/split work | case enters `repair-held`; no half-merge/split is published as current | Pass |
| OAuth code redemption | code redeemed, transaction completed, one issuance result and optional family recorded in one Authority commit | Pass |
| Protected external effect | one Operation retains `commit-in-flight`/unknown knowledge and reconciles by stable effect identity rather than retrying as a new authority | Pass |
| Exit | active epoch enters exiting immediately; dependent relationship authority fenced; claims/deliveries follow independent lifecycle | Pass |
| Restore | ordered reconciliation precedes reopening; uncertainty remains unavailable | Pass |

The concept intentionally does not select a transaction coordinator for cross-module decisions. Instead, immutable prerequisite decisions feed one Identity-owned commit, and downstream propagation is an invalidation/fencing obligation. That is adequate conceptual architecture, not an omitted implementation transaction.

## Valid Cartesian-combination audit

The exact current-effect predicate in `canonical-person-continuity-control-and-data-disposition.md:113-131` composes rather than fuses the facts. The explicit table at lines 133-142 and its consumers support these results:

| Combination | Expected result | Review result |
| --- | --- | --- |
| canonical root + enabled control + active exact epoch + active exact membership + permitted required data | Ordinary effect may proceed only if every policy/purpose/grant/flow/source/recipient/incident cut also passes | Correct |
| canonical root + enabled control + active successor epoch + minimized/erased **optional** payload | Effect may proceed without reconstructing erased material | Correct; core legitimate-return invariant holds |
| canonical root + enabled control + active epoch + required object erased/restricted against use | Effect denied/unavailable for that exact scope | Correct |
| canonical root + suspended/recovery-held/uncontrolled control + active epoch | No ordinary effect; only named safety/rights/recovery/remedy predicate | Correct |
| canonical root + enabled control + no active epoch | No ordinary participation effect; narrow rights/recovery may remain | Correct |
| open identity case with scoped block + otherwise current facts | Only named scope is unavailable; no global adverse inference | Correct |
| exited epoch + surviving claim | Claim object may remain under source authority; no standing, presentation, consent, grant, or current membership authority | Correct |
| provisional membership + proposed/under-review reserving epoch | Bounded local/provisional behavior only; never ordinary effect-authorizing until exact epoch activation | Correct |
| successor epoch/membership presented to predecessor OAuth or projection | Mismatch; predecessor remains fenced | Correct |
| restored older enabled/active/retained snapshot + later restriction/terminal/erased fact | Later/higher invalidation or more restrictive terminal fact wins | Correct |

No invalid combination was found that silently authorizes an ordinary effect. Rights, recovery, exit, appeal, correction, notice, and remedy use narrow separate predicates and do not turn into a generic bypass.

## Adversarial journeys

### J1 — Old human grant presented after terminal rejoin

1. Human H had epoch E1, membership M1, binding B1, and grant G1.
2. H exits; E1 exits and M1/B1 terminalize.
3. H returns under E2/M2/B2, perhaps using the same legitimate provider subject.
4. Attacker presents G1 or its refresh family while all current surface facts for H look positive.

Result: denied. G1 and every descendant retain the exact immutable E1/M1 epochs and binding coordinate. Same person/application is insufficient; M2 cannot substitute. Evidence: OAuth card lines 31-40 and 80-89; identity card lines 100-125. `635-m1/m2/m3` do not reopen the `CR37-M2` gap.

### J2 — Human-delegation PAR tries to smuggle an origin

1. Malicious client submits PAR fields that imply a chosen human, epoch, or membership.
2. Another human authenticates before consent rendering.

Result: caller origin is ignored/rejected. PAR is human-unbound. One compare-and-set selection before rendering binds the current exact origin; all descendants copy it. A stale/different origin requires a new transaction. Evidence: OAuth card lines 31-40, 46-54, and 84-89; participation card line 35. `635-m1` is repaired.

### J3 — Surviving skill after app leave

1. App A validly witnessed H's skill/contribution under M1.
2. M1 terminalizes; app relationship tokens, grants, sessions, roles, subscriptions, cursors, and projections close.
3. H later joins app B under M2.

Result: the claim can remain attached to H with M1/application/tenant/alias/role/time/authority provenance, subject to its own retention/lifecycle. M2 receives no automatic access or presentation right; fresh eligibility, purpose, disclosure, and explanation are necessary. Evidence: identity card lines 102-110; authority-and-claims lines 22-42; claim-lifecycle line 50. This is the requested surviving-record behavior.

### J4 — Erased optional payload and legitimate return

1. H exits and optional biographical/account payload is erased.
2. Minimal protected non-reassignment continuity remains.
3. H proves current control and activates a successor epoch.

Result: allowed for operations that do not require erased data. The root remains canonical; control and epoch can be current; erased data is not reconstructed. Evidence: canonical-person card lines 37-43 and 133-142; participation card lines 54-58. `635-M1` is repaired.

### J5 — Suspended controller with active epoch

1. Participation remains active while controller compromise moves risk to suspended or recovery-held.
2. An old session/token attempts an ordinary projection or membership mutation.

Result: denied/challenged/unavailable before effect. Only named rights/recovery/exit/appeal/remedy routes remain. Evidence: canonical-person card lines 45-61 and 113-142; OAuth effect cut lines 88-89.

### J6 — Concurrent application-A and application-B return

1. Two applications race to re-admit H after exit.
2. Each attempts to create an epoch and first membership.

Result: the one-current epoch reservation serializes the race. One reserving proposal/activation can win; another conflicts or binds later to the exact active epoch. First membership currentness is atomic with activation. Evidence: participation card lines 22-35 and 60-66.

### J7 — Exact provider key reused by same human versus recycled to a different human

1. Same-human branch: predecessor binding is terminal and H proves the legitimate old key.
2. Recycling branch: provider gives the apparent subject string to another controller.

Result: branch 1 can create a new `BindingId` under the successor membership only after serialized predecessor-terminal/reservation proof. Branch 2 cannot use that path; it needs namespace advancement/non-colliding key and new-controller review, inheriting nothing. Evidence: identity card lines 112-125. `635-m3` is repaired.

### J8 — Crash during merge/split application

1. Adjudicator authorizes merge or erroneous-merge split.
2. Internal manifest commits, but some external invalidation/notice work is incomplete.

Result: internal currentness is all-or-nothing at the Identity aggregate; incomplete external work enters `repair-held`/unavailable and may not publish mixed current authority. Ambiguous claims remain quarantined and derived outputs rebuild after assignment. Evidence: canonical-person card lines 79-97 and 146-154; participation card lines 80-90.

### J9 — Restore an older positive world

1. Backup contains enabled control, active E1/M1, valid grant/token/cursor, and retained payload.
2. Later authoritative history has controller revocation, exit, erasure, gap, or successor E2/M2.

Result: restore reconciles owners and invalidation coordinates before effects; terminal/more restrictive later state wins. No old token, cursor, projection, grant, membership, epoch, or payload returns. Evidence: authoritative-state card lines 76-83; canonical-person card lines 148-154; participation card lines 88-92.

### J10 — Claim provenance used as current authority

1. Consumer sees that a claim originated under M1 and treats the protected origin as a current app membership.

Result: explicitly forbidden. Provenance can support attribution/history only; current login, grant, derivation, disclosure, and presentation each need current independent authority. Evidence: authority-and-claims lines 28 and 42; identity card line 110.

### J11 — Cross-application identity correlation

1. Applications A and B share one actual human.
2. A tries to compare its membership handle, errors, events, or OAuth material with B.

Result: canonical IDs and internal membership/epoch IDs are not externally exposed; the sole app-visible membership handle is scoped/non-reassigned and changes after terminal return. Event identifiers and application shell are scoped. Privacy tests remain required for timing/errors/support/logs/exports. Evidence: identity card lines 54-66 and 193-212. No conceptual global join key was found.

### J12 — Exit consumer follows the broad shorthand

1. Implementer reads only `retention-erasure-and-exit.md:35` and ends all identity resolution.
2. Returning H presents a new pseudonym and receives a second canonical ID because collision continuity was removed.

Result: this conflicts with the authoritative continuity and re-entry cards. The architecture would reject it, but the shorthand enables a divergent implementation reading. This is E79-m2.

### J13 — Readiness consumer follows the designated status card

1. Reviewer uses `status-and-readiness.md` as the phase authority.
2. The card points them to `37b8017` participation/OAuth repairs rather than the later canonical-person repair and current review.

Result: no runtime authority failure, but the review/gate chain is misreported. This is E79-m1.

## Checker and test evidence

Commands run against the exact clean commit:

```text
$ python3 scripts/okf_lint.py knowledge --check-index-coverage
INDEX COVERAGE: complete
OKF 0.2 VALID

$ python3 scripts/check_integration_protocol_repair.py knowledge --check all
... all five structural categories pass ...
INTEGRATION PROTOCOL TEXTUAL/STRUCTURAL ALARMS: pass (not semantic proof)

$ bash scripts/test_integration_protocol_repair_checks.sh
INTEGRATION_PROTOCOL_REPAIR_CHECK_TESTS_OK mutations=116

$ bash scripts/test_all_gates.sh
ALL_CURRENT_GATES_OK
```

These are useful regression evidence. In particular, the mutation suite exercises destructive removal and additive contradiction for historical findings rather than merely checking green phrases.

## Checker and test blind spots

1. **Presence is not semantic consistency.** The repair checker states this itself at `scripts/check_integration_protocol_repair.py:1-8`. Most checks require or forbid normalized strings. A correct sentence can coexist with a differently worded contradiction.
2. **Consumer discovery is token-based and declared-inventory based.** `discover_token_consumers` at checker lines 179-200 finds high-signal token occurrences, not semantically equivalent claims that use different vocabulary. E79-m2 is an example.
3. **Readiness chronology is not checked.** Lines 635-644 validate a phase phrase and generic blocker rule, not whether the named historical review is the current one. E79-m1 passes all checks.
4. **State machines are not parsed.** The checker does not prove transition reachability, terminal closure, mutually exclusive current states, or whether every transition has an authorization/atomicity rule. The review had to inspect these manually.
5. **The exact current-effect predicate is not executed.** Required phrases do not prove Boolean grouping, scope, or cross-fact revision consistency. The valid-combination matrix remains a future model/property-test obligation.
6. **Cross-owner failure is not simulated.** Merge/split crash points, controller transfer uncertainty, epoch activation, OAuth code redemption, and restore quarantine are prose contracts until executable fault models exist.
7. **Privacy is not measured.** No current checker demonstrates non-correlation through timing, error shape, support, logs, exports, cache keys, or real provider behavior.
8. **Attack resistance is not established.** Mutation tests guard documentation regressions, not Sybil/collusion/whitewashing/capture resistance or rating utility.
9. **Historical artifact integrity is narrow.** Hash checks prove preserved bytes, not the correctness of the old reviewers' assertions or the completeness of their research reads.
10. **No production system exists here.** Passing the aggregate gates proves a structurally valid conceptual bundle, not executable enforcement, migrations, recovery, operations, or field outcomes.

## Explicit non-findings and retained notes

### E79-N1 — One human, many private application memberships is coherent

No owner or cardinality conflict remains. `SubjectId` is the permanent internal human referent, while membership is the private per-application relationship and `ApplicationMembershipHandle` is its sole app-visible address. Duplicate uncertainty is a protected integrity case, not permission for multiple deliberate personas and not adverse character evidence.

### E79-N2 — Surviving human-attached records are separated from relationship authority

Skills, achievements, contributions, and other independently valid claim objects can survive termination with original protected provenance. Tokens, grants, sessions, consent, roles, eligibility, cursors, subscriptions, projections, and presentation authority do not. Fresh reuse is a current authorization decision. No claim-provenance laundering path was found.

### E79-N3 — The 635 repair set is substantively integrated

`635-M1` has become four orthogonal canonical-person facts plus one exact current-effect predicate. `635-m1` binds OAuth origin only at CAS human selection. `635-m2` permits a provisional first membership under the one reserving proposal while denying ordinary effects until activation. `635-m3` creates a fresh same-principal binding only after terminal/reservation proof and keeps provider recycling distinct. Indirect consumers agree on these semantics.

### E79-N4 — Operation, workload OAuth, event/cursor, and control-notice repairs remain coherent

The sole Operation model is retained; workload OAuth remains subjectless; ordinary events use scoped identity, frozen enrollment, and gap-before-cursor rules; mandatory control notices retain only narrow post-revocation delivery authority. No regression from the first three rejected review cycles was found.

### E79-N5 — The bundle is honest about implementation and empirical limits

The repository selects conceptual owners, contracts, technologies, and validation obligations but does not claim running software or production fitness. Markov propagation, rating form, identity uniqueness efficacy, privacy, attack resistance, accessibility, operational recovery, and field utility remain hypotheses or future evidence obligations. “Global” means within the governed system, not universal truth about a person.

## Repair order

No Blocker/Major repair wave is required.

1. Repair E79-m1 in `knowledge/vision/status-and-readiness.md` so the designated status card describes the current review lineage rather than the already-repaired `37b8017` findings.
2. Repair E79-m2 in `knowledge/passport/retention-erasure-and-exit.md` by distinguishing outward/person-level product resolution from narrow internal continuity, non-reassignment, duplicate prevention, rights, and return resolution.
3. Add one negative textual mutation for each phrase-level regression. These alarms should remain explicitly non-semantic.
4. Re-run OKF lint, the integration checker, all 116+ mutations, and all gates.
5. Preserve this exact review immutably and reconcile both Minors. A new full semantic review is not logically required solely because these bounded edits are wording/chronology corrections, but any repair that changes authoritative lifecycle, owner, cardinality, current-effect, or privacy semantics requires another exact-commit cold review.

## Implementation-boundary statement

This review closes only a conceptual semantic gate for the exact commit. It establishes that the reviewed bundle expresses a coherent intended architecture for one permanent human ID, many private application memberships, surviving evidence with protected historical provenance, fresh post-terminal authority, orthogonal person/participation facts, exact human OAuth lineage, fail-closed effects, and bounded trust-ledger use.

It does not demonstrate:

- a working Rust implementation or any implementation at all;
- database constraints, transaction isolation, distributed invalidation, or restore correctness;
- OAuth/OIDC/WebAuthn/provider interoperability or cryptographic custody;
- non-correlation under real traffic and operational tooling;
- lawful processing in any jurisdiction;
- identity-proofing accuracy, false-merge/missed-duplicate rates, or human recovery safety;
- Sybil, collusion, capture, laundering, whitewashing, or strategic-omission resistance;
- useful/calibrated Markov propagation, ratings, percentiles, or job-market outcomes;
- production reliability, observability, incident response, accessibility, or comprehension; or
- field validation or independent replication.

Those remain implementation, verification, governance, and empirical gates. No conceptual checkmark may be cited as production-readiness evidence.

## Final verdict

**Exact verdict: Ready with bounded nonblocking corrections.**

**Counts: 0 Blocker, 0 Major, 2 Minor, 5 Note/non-finding.**

The north-star and requested identity/integration invariants are coherent at the exact reviewed commit. A real Major was not found, so `Not ready` is not warranted for this conceptual semantic gate. The two Minors should be repaired to keep the current review chain and exit/continuity boundary unambiguous.
