---
type: Decision
title: Cold review 635630f reconciliation
description: Disposition register for every finding and retained non-finding in the rejected exact-commit review of 635630f.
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

# Cold review 635630f reconciliation

## Review identity and status

The preserved [independent cold review](../references/ratahq-okf-0.2-cold-adversarial-review-635630f.md) covers exact clean commit `635630f331de07b38fe492926183dacef6ed3715`. The artifact is 306 lines, has SHA-256 `ab6f4cb5e699f02862d3d670dfca108525f77087429f0f55dfb569078c0c6904`, and reports 0 Blockers, 1 Major, 3 Minors and 5 Notes/non-findings with exact verdict `Not ready`.

This is rejection evidence, not readiness evidence. It accepts the new `ParticipationEpoch`, immutable `HumanAuthorityOrigin`, protected claim provenance, surviving-record rule, and sole public membership handle. It finds one separate canonical-person state defect plus three bounded inconsistencies. Every actionable item is accepted below. Completion requires authoritative current cards, destructive mutations, all historical suites, a clean repair commit, and another independent exact-commit review with zero Blockers and zero unresolved Majors.

## Actionable finding dispositions

| ID | Disposition | Current authority | Verification obligation |
| --- | --- | --- | --- |
| 635-M1 | **Accepted.** The overloaded person enum is removed. Identity separately owns a permanent `PersonContinuityRoot`, complete `PersonControlRisk` and terminal `ControllerGrant` lineage, separately keyed `IdentityResolutionCase`, and field/object `PersonDataDisposition`. Each has exact key, revision/invalidation, complete states/transitions, restore precedence, and one cross-fact current-effect predicate. A canonical minimal continuity marker plus erased optional payload plus active successor epoch is valid; suspended/recovery-held/uncontrolled control plus active epoch cannot authorize an ordinary effect. | [canonical person continuity, control, identity cases, and data disposition](../architecture/canonical-person-continuity-control-and-data-disposition.md), [identity and binding](../architecture/identity-context-and-external-account-binding.md), [participation epoch](../architecture/participation-epoch-lifecycle.md) | Reject a combined person enum, whole-person tombstone as authority state, missing transition, person-data rehydration, suspended-control bypass, erased-optional-payload denial, case state used as standing, terminal controller-grant recovery, incomplete merge/split application, or restore of an older positive fact. |
| 635-m1 | **Accepted.** A human-delegation PAR is explicitly human/epoch-unbound. Only the CAS human-selection transition binds the exact immutable `HumanAuthorityOrigin`; every later transaction state and descendant preserves it. | [participation epoch](../architecture/participation-epoch-lifecycle.md), [OAuth lifecycle](../architecture/oauth-delegation-and-grant-lifecycle.md) | Reject preselection human/epoch binding, caller-supplied origin, selection after rendering/consent, or a post-selection descendant without the identical origin. |
| 635-m2 | **Accepted.** Every membership records exactly one epoch, but a provisional first membership may bind the one reserving proposed/review epoch. Membership becomes or remains effect-authorizing only while that exact epoch is active. | [identity and binding](../architecture/identity-context-and-external-account-binding.md), [participation epoch](../architecture/participation-epoch-lifecycle.md), [integration decision](../architecture/multi-application-integration-protocol-decision.md) | Reject the blanket “every membership binds an active epoch,” active membership under non-active epoch, or loss of atomic first-membership activation. |
| 635-m3 | **Accepted.** Each binding has immutable `BindingId`, one parent `MembershipId`, terminal predecessor/successor lineage, revision and epoch. Proven same-human terminal rejoin serializably reacquires the exact principal-key reservation and creates a fresh binding under the successor membership; the predecessor never changes parent or state. Provider-subject recycling uses a new-controller/namespace review and inherits nothing. | [identity and binding](../architecture/identity-context-and-external-account-binding.md), [integration decision](../architecture/multi-application-integration-protocol-decision.md), [architecture stress scenarios](../trust/architecture-stress-scenarios.md) | Reject binding reparenting/reactivation, same-key creation before terminal/reservation proof, missing predecessor lineage, storage-by-principal overwrite semantics, or recycling treated as same-human return. |

## Retained notes and non-findings

| ID | Current disposition |
| --- | --- |
| 635-N1 | **Retained.** Independently valid skills, achievements, contributions and other claim objects survive membership termination with original protected provenance; prior authority, eligibility, presentation and consent do not. |
| 635-N2 | **Retained.** Exact immutable `HumanAuthorityOrigin` closes successor substitution for human OAuth after selection. |
| 635-N3 | **Retained.** One human/many private app relations and the sole app-scoped `ApplicationMembershipHandle` remain coherent and non-enumerating. |
| 635-N4 | **Retained.** Operation, subjectless workload OAuth, event evolution/cursors and independent signed control notices remain coherent. |
| 635-N5 | **Retained.** The bundle remains conceptual and pre-implementation; no production-readiness, deployment, empirical effectiveness, universal score, or proven attack-resistance claim is made. |

## Completion rule

This register records accepted conceptual repairs; it does not self-certify them. Closure requires exact report verification, current-card owner/state/consumer inventories, destructive removal and additive-contradiction tests, prior regression suites, an exact clean repair commit, and a new independent review reporting no Blocker or unresolved Major. It authorizes no implementation, dependency admission, deployment, personal-data processing, or production-readiness claim.
