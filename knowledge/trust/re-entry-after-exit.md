---
type: Lifecycle Model
title: Re-entry after exit
description: Returning creates a new authoritative participation epoch on the canonical human; surviving claim objects keep provenance while prior authority and eligibility never resume automatically.
tags:
  - trust
  - identity
  - lifecycle
  - exit
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Re-entry after exit

> **2026-12-23.** Facts that products sent about the person's linked accounts are erased on leaving, so they do not survive for reuse. A product needs the person's consent to add them again. See [person control decisions](../passport/person-control-decisions-2026-12-23.md). Decided, not built.

Exit remains effective for a canonical person until that human deliberately proposes re-entry. Re-entry creates a new Identity-owned [participation epoch](../architecture/participation-epoch-lifecycle.md) under the same `SubjectId`; it does not create a legitimate second canonical person. No old consent, standing, rating, application membership, recipient relationship, discoverability, claim eligibility, or erased material silently resumes. A surviving claim object keeps its independent provenance and lifecycle as described below.

Technology may fail to recognize a returning human who presents a new application account or pseudonym. That limitation creates a provisional or suspected-duplicate identity case, not an entitlement to a clean second `SubjectId`. The case is protected, non-adverse, and resolved under the [human identity lifecycle](../architecture/identity-context-and-external-account-binding.md). Until resolution, it receives no old-state restoration and no unrestricted portable influence.

## Policy view of state transitions

The authoritative aggregate, cardinality, states, revisions, one-current reservation, atomic activation, dependency cuts, and restore rules are owned by the architecture lifecycle card. This policy-level journey summarizes them; it is not a rival state machine. Known continuity follows:

`exited predecessor -> proposed -> under-review | contested -> active | refused`

An apparently new signup follows:

`new account/alias presented -> create-or-bind review -> existing SubjectId bound | provisional -> active | suspected-duplicate/contested | refused`

**Superseded branch vocabulary (before 2026-08-28):** the former model named `same-context return`, `ordinary new participation with no system linkage`, `privately continuity-authenticated re-entry`, and `disputed or externally asserted linkage`. It said an unlinked signup was `not a re-entry transition` and received an `ordinary admission manifest`. Those labels are preserved here only as history. They are not current states: the current model binds the returning human to the canonical `SubjectId` or uses provisional/suspected-duplicate/contested resolution.

The subject proposes re-entry and which application relations or presentation aliases to create for the new epoch. The chartered admission authority reviews new participation conditions. The Identity owner validates canonical continuity and binding state and is the sole writer of the `ParticipationEpoch` aggregate, but cannot invent or reactivate product permissions. Because exit terminally closed the old memberships, an approved application relation is always a new successor `ApplicationMembership` with a fresh `MembershipId` and `ApplicationMembershipHandle`; it is never membership reactivation. The operational steward requests activation only after the complete decision manifest exists; one serializable Identity command establishes the epoch and any included first successor membership atomically. Independent review handles contested identity, whitewashing-policy effects, and materially consequential eligibility. The subject and affected claimants receive intelligible reasons and may appeal. Refusal says only that RataHQ cannot constitute the proposed epoch under current authority; it is not a distrust claim.

Re-entry triggers fresh decisions under all five [permission classes](../governance/decision-rights.md):

- **Admission:** new subject-controlled material, participation terms, memberships, and aliases require current authority.
- **Retention:** erased material remains erased and restricted/tombstoned material keeps its prior disposition; recovery does not recreate it.
- **Derivation:** graph targeting, standing eligibility, surviving-claim use, and identity assurance are re-evaluated for the new epoch.
- **Disclosure:** no old recipient or audience authority revives; every projection receives current scope and consent.
- **Explanation:** the person receives included source classes, identity assurance state, public rules, residual uncertainty, and contest path without exposing unrelated aliases or applications.

## Return branches

| Branch | Canonical continuity | Old material and claims | Standing / influence | Privacy and remedy |
| --- | --- | --- | --- | --- |
| **Existing-person return** | Fresh control binds the return to the existing `SubjectId`; one new `ParticipationEpochId` is activated, and each specifically authorized application relation creates a successor membership bound to it with a fresh ID, handle, epochs, proofs, grants, subscriptions, and projections. Exit-terminal epochs and memberships never reactivate. | Surviving person-attached claims and evidence remain canonical history with their original provenance and lifecycle; erased material and old presentation packages are not restored. Any reuse requires fresh eligibility, purpose, disclosure, notice, and contest. | New derivation only from currently eligible material and bound to the new epoch. Old standing and identity assurance do not reactivate. | Other aliases/memberships remain hidden; the new epoch manifest and appeal are available to the person. |
| **Provisional apparent newcomer** | Current evidence does not establish an existing person and policy permits a provisional `SubjectId`. | Nothing transfers from a possible prior epoch. | Portable graph/output effects use the predeclared provisional bound or remain unavailable. | The system neither names a possible former record nor treats uncertainty as misconduct. Review has a deadline and appeal. |
| **Suspected duplicate / contested** | Evidence suggests a possible existing `SubjectId` or controllers disagree. No silent merge occurs. | Old and candidate material remain separated and ambiguous attribution is quarantined. | New portable influence and consequential output freeze at the affected scope; no adverse edge is created. | Duplicate facts are restricted to the identity case. Independent adjudication can activate, merge, split, or refuse. |
| **Incorrect merge repaired by split** | Adjudication finds that a return was merged with a different human. A separate canonical `SubjectId` is created/restored for the other person. | Memberships and claims are explicitly assigned; ambiguous material remains quarantined. | All affected graph views and projections are invalidated and rebuilt before reuse. | Both people receive notice, contest, correction, and remedy without unnecessary cross-disclosure. |

## Recovery is not graph authority or participation authority

Authentication or account recovery establishes only the declared control/continuity fact for an account or canonical person. It cannot restore erased material, create another person, activate a membership, re-admit public claims, restore standing, authorize graph use, disclose to past recipients, merge/split identity, or waive contest. Each effect requires its own current authority and purpose.

Membership **reactivation** is reserved for the reversible `suspended -> active|restricted` transition within the same nonterminal membership under the identity contract. It is not re-entry after exit. Exit moves the participation epoch through irreversible `active -> exiting -> exited` and affected memberships through irreversible `leaving -> terminated`; re-entry uses a fresh epoch plus create-or-bind only after the terminal dependency fence has revoked or invalidated old bindings, sessions, OAuth artifacts, subscriptions/cursors/queued deliveries, disclosure grants, projections, indexes, caches, and derived outputs. Every current membership and dependent artifact records the exact new `ParticipationEpochId`; old identifiers remain protected historical coordinates and cannot be attached to it.

A person may present a new pseudonym after return without exposing another alias publicly. That alias is subordinate to the same canonical `SubjectId`, and its permitted evidence surface may remain separate. The output states the exact alias/application scope rather than a generic “verified identity” label.

## Prior standing and surviving claims

A new epoch has no automatic standing carry-over. Person continuity preserves surviving canonical claims such as skills, achievements, and witnessed contributions; it does not preserve the old membership's authority to use them. Current eligible evidence may refer to historical activity only under continuing source authority, lifecycle, correct human attribution, semantic relevance, and present derivation authorization. The new result is a new Derivation with the new epoch and current policy manifest; it is not the old score switched on.

An independently retained public claim remains a claim of its source. Return does not automatically place it into person-level computation. When admitted again, it receives fresh notice and contest routing and never authorizes unrelated aggregation.

## Whitewashing and legitimate return

RataHQ does not solve whitewashing by publicly exposing civil identity, treating a pseudonym as suspicious, or auto-merging similarity matches. It protects one canonical human continuity internally, uses provisional/contested states when proof is incomplete, and applies the same published influence constraints to every applicable class. False-merge and missed-duplicate risk remain measured under the [residual-influence contract](residual-influence-contract.md). Return itself supplies neither favorable nor adverse mass.

Abuse findings from a prior epoch may affect the current person only through the claim's own continuing authority, correct attribution, notice, contest, and current purpose, or a separately governed Restricted process. A similarity signal, provider guess, or source accusation cannot become an ordinary standing penalty.

## Notice, remedy, and exit again

The re-entry manifest is the `ParticipationEpoch` activation manifest. It names the protected canonical-person reference and invalidation epoch, predecessor `ParticipationEpochId`, new ID/ordinal/revision/effective time, every required decision ID/revision, any atomically activated first membership, later activated memberships/aliases, admitted material classes, surviving claims considered or excluded, graph/output eligibility, assurance branch, public entry rules, recipients if any, review date, and appeal path. Ordinary recipients see none of the person's unrelated application or alias continuity.

Incorrect restoration, non-linkage, duplicate handling, merge, split, exclusion, or claim activation can be corrected, invalidated, re-derived, restricted, and remedied by the responsible authority. The person may exit the new epoch under [nonparticipant and post-exit](nonparticipant-and-post-exit.md) without erasing independently governed claims or waiving a pending remedy.

This policy selects no authentication, recovery, identity-proofing, matching, storage, or graph technology.
