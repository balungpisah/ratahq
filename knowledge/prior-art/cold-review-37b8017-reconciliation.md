---
type: Decision
title: Cold review 37b8017 reconciliation
description: Disposition register for every finding and retained non-finding in the rejected exact-commit review of 37b8017.
tags:
  - prior-art
  - review
  - identity
  - integration
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Cold review 37b8017 reconciliation

## Review identity and status

The preserved [independent cold review](../references/ratahq-okf-0.2-cold-adversarial-review-37b8017.md) covers exact clean commit `37b8017f255be168674180892dc223b32c3ddf6d`. The artifact is 395 lines, has SHA-256 `99c3ac2d66843efc1753ddf5891d522621b5438254ecb03012562bbe8a9fa81e`, and reports 0 Blockers, 2 Majors, 4 Minors and 5 Notes/non-findings with exact verdict `Not ready`.

This is rejection evidence, not readiness evidence. It confirms the user's central surviving-record rule and most of the preceding membership/OAuth/event repairs, while finding two missing authority lineages exposed only by cross-card semantic review. Every actionable item is accepted below. Completion requires current authoritative cards, destructive mutations, all historical suites, a clean repair commit, and another independent exact-commit review with zero Blockers and zero unresolved Majors.

## Actionable finding dispositions

| ID | Disposition | Current authority | Verification obligation |
| --- | --- | --- | --- |
| CR37-M1 | **Accepted.** Identity singularly owns `ParticipationEpoch`, keyed by immutable `ParticipationEpochId`, with one reserving/current epoch per `SubjectId`, complete states/transitions, compare-and-set revision, atomic activation manifest/optional first membership, terminal successor semantics, separate decision rights, canonical-person-tombstone coexistence, complete dependency fencing, and restore/failover rules. | [participation epoch lifecycle](../architecture/participation-epoch-lifecycle.md), [re-entry after exit](../trust/re-entry-after-exit.md), [identity and binding](../architecture/identity-context-and-external-account-binding.md) | Reject missing/rival owner, two-current epochs, terminal reactivation, incomplete activation, missing first-membership atomicity, omitted downstream epoch, person-payload resurrection, and restore ambiguity. |
| CR37-M2 | **Accepted.** The selected human OAuth profile has one immutable internal `HumanAuthorityOrigin`—person, participation epoch, originating membership, their invalidation epochs, application and tenant—bound before rendering and copied through transaction, consent, grant, code, access token and refresh family. Every cut requires the same origin; successor membership or restore cannot substitute. | [OAuth delegation and grant lifecycle](../architecture/oauth-delegation-and-grant-lifecycle.md), [integration decision](../architecture/multi-application-integration-protocol-decision.md) | Reject an artifact without the exact origin, origin changes between descendants/rotation, selection after consent, old-grant/new-membership substitution, participation exit, cache and restore resurrection. |
| CR37-m1 | **Accepted.** The canonical claim envelope conditionally requires protected origin `MembershipId`, origin membership/binding or attribution epoch, application/tenant, material alias/role and attribution assurance; genuinely independent claims name an alternative basis. Historical origin carries no current membership authority. | [authority and claims](../evidence/authority-and-claims.md), [claim lifecycle](../evidence/claim-lifecycle.md) | Reject a membership-attributed claim without protected origin, successor/account-recycling rebinding, or use of origin provenance as current authority. |
| CR37-m2 | **Accepted.** `SubjectHandle` is removed as a competing coordinate. `ApplicationMembershipHandle` is the sole application-visible human/member address, points to exactly one membership, rotates after terminal rejoin, is not stable across memberships/apps, and authorizes no predecessor/successor join. Recipient-scoped aliases/resources remain separately purpose-bound. | [vocabulary](../vision/vocabulary.md), [identity and binding](../architecture/identity-context-and-external-account-binding.md), [integration decision](../architecture/multi-application-integration-protocol-decision.md) | Active-text discovery plus mutations reject a second handle, stable cross-membership join, canonical-ID exposure, or old-handle reuse. |
| CR37-m3 | **Accepted.** All current shorthand separates claim-object survival from authority: terminal/erased material keeps its disposition; a surviving claim stays attached to `SubjectId` with provenance/lifecycle, while prior eligibility, presentation, standing, consent, recipient relationship and membership authority do not resume. | [retention, erasure and exit](../passport/retention-erasure-and-exit.md), [claim lifecycle](../evidence/claim-lifecycle.md), [re-entry](../trust/re-entry-after-exit.md), [authoritative state](../architecture/authoritative-state-and-lifecycle.md) | Reject the stale “restore no claims” phrase and any automatic eligibility/presentation authority for a surviving object. |
| CR37-m4 | **Accepted.** Readiness now states that knowledge, conceptual model, conceptual architecture, reference-architecture principles and technology decisions exist, all pre-implementation. Exact-review Majors block architecture readiness; implementation and empirical/production evidence remain later. | [status and readiness](../vision/status-and-readiness.md) | Reject “conceptual architecture is next” and any production/implementation inference from conceptual selection. |

## Retained notes and non-findings

| ID | Current disposition |
| --- | --- |
| CR37-N1 | **Retained.** A surviving skill, achievement, contribution or other valid claim remains attached to the canonical human with original provenance/lifecycle; old relationship authority ends and a successor receives no automatic use right. |
| CR37-N2 | **Retained.** One canonical `SubjectId` denotes one actual human; many application memberships/aliases remain subordinate and private. |
| CR37-N3 | **Retained.** Create, suspended-only reactivate, and terminal rejoin are disjoint; a successor membership receives a fresh ID, handle, epochs and authority chain. |
| CR37-N4 | **Retained.** Sole Operation, subjectless workload OAuth, atomic human code redemption, frozen ordinary event enrollment/gap recovery, and independent signed control notices remain strong repairs. |
| CR37-N5 | **Retained.** Attack resistance remains explicitly bounded and empirical; graph/Markov/rating machinery does not claim to prove trust or eliminate Sybil, collusion, whitewashing, capture or uncertainty. |

## Completion rule

This register records accepted conceptual repairs; it does not self-certify them. Closure requires exact report verification, current-card occurrence/ownership inventories, destructive removal and additive-contradiction tests, prior regression suites, an exact clean repair commit, and a new independent review reporting no Blocker or unresolved Major. It authorizes no implementation, dependency admission, deployment, personal-data processing, or production-readiness claim.
