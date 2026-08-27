---
type: Decision
title: Identity and integration review 3a7db4e reconciliation
description: Disposition register for every finding and retained strength in the rejected exact-commit identity and integration cold review.
tags:
  - prior-art
  - review
  - integration
  - identity
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Identity and integration review 3a7db4e reconciliation

## Review identity and status

The preserved [cold review](../references/ratahq-okf-0.2-identity-integration-cold-review-3a7db4e.md) covers exact clean commit `3a7db4e8adccf1b8c579157e127cd1e3dbebe3f0`. The immutable artifact is 682 lines, has SHA-256 `102dfae0ba246db0523005905c6831d00a94f5fdf7cf10ea9f06a9ed3279525f`, and reports 1 Blocker, 4 Majors, 3 Minors and 5 Notes with verdict `Not ready to proceed to the next architecture phase`.

This rejected review is diagnostic evidence, never passing-readiness evidence. Its central non-findings remain important: one canonical `SubjectId` per actual human, many application memberships per human, one immutable owning tenant per application identifier, and no authoritative installation coordinate are coherent. Every actionable finding below is accepted; closure still requires repaired current cards, cross-card negative mutations, all historical suites, an exact clean repair commit, and a new independent review with zero Blockers and zero unresolved Majors.

## Finding dispositions

| ID | Disposition | Required current authority | Verification obligation |
| --- | --- | --- | --- |
| FIP-B01 | **Accepted.** The dedicated Operation card is the sole enum and transition authority. Every decision, API, scenario, persistence and module summary must link to or reproduce only its exact phase, effect-knowledge, final-outcome and compact-projection fields. | [operation receipt and effect lifecycle](../architecture/operation-receipt-and-effect-lifecycle.md), [application contract](../architecture/application-api-and-event-contract.md), [integration decision](../architecture/multi-application-integration-protocol-decision.md) | Cross-card inventory plus additive rival-vocabulary mutations. |
| FIP-M01 | **Accepted.** The selected client-credentials path must use a separate subjectless workload grant variant with complete ownership, cardinality, lifecycle and current-authority cuts; synthetic or nullable human subjects are prohibited. | [OAuth delegation and grant lifecycle](../architecture/oauth-delegation-and-grant-lifecycle.md), [authentication and cryptographic decision](../architecture/authentication-and-cryptographic-stack-decision.md) | Human/workload variant, fake-subject, client-auth-only and missing-cut mutations. |
| FIP-M02 | **Accepted.** A wildcard freezes a versioned explicit approved event set at subscription revision. No newly defined event type is delivered without an authorized subscription revision. | [API schema evolution and retention](../architecture/api-schema-evolution-and-retention.md), [event delivery](../architecture/event-delivery-security-and-control-notices.md), [integration decision](../architecture/multi-application-integration-protocol-decision.md) | Cross-card wildcard-exception and automatic-enrollment mutations. |
| FIP-M03 | **Accepted.** Recipient-visible revision, stream/sequence, cursor, gap, bounded catch-up and current-state/tombstone/unavailable semantics must be mechanically sufficient, authorization-current and non-correlating across applications/subscriptions. | [event delivery](../architecture/event-delivery-security-and-control-notices.md), [application contract](../architecture/application-api-and-event-contract.md) | Removal, global-order, cross-recipient-correlation and advance-across-gap mutations. |
| FIP-M04 | **Accepted.** Text alarms remain explicitly limited, while their declared inventory must cover every current consumer and fail on additive contradictions corresponding to FIP-B01 through FIP-M03. Gate evidence may claim structural consistency only after those checks pass and semantic closure only after independent review. | Repository artifacts `scripts/check_integration_protocol_repair.py`, `scripts/test_integration_protocol_repair_checks.sh`, and `gates/integration-protocol-repair/node-integration.md` | Each reported defect must make the repaired suite fail when reintroduced. |
| FIP-m01 | **Accepted.** `MembershipId` is the canonical internal aggregate key; `ApplicationMembershipHandle` is the separate application-scoped public handle. `ApplicationMembershipId` is not a type. | [canonical vocabulary](../vision/vocabulary.md), [human identity and application binding](../architecture/identity-context-and-external-account-binding.md) | Name-inventory and forbidden-alias mutation. |
| FIP-m02 | **Accepted.** `ApplicationId -> TenantId` is immutable for the identifier lifetime. A tenant change creates a reviewed successor `ApplicationId`; predecessor coordinates never authorize the successor. | [tenant and application registry](../architecture/tenant-and-application-registry.md) | Owner-mutation and predecessor-authority mutations. |
| FIP-m03 | **Accepted.** Historical installation wording is marked superseded, and review-note evidence claims exactly one disposition table row rather than one total textual occurrence. | Repository artifacts `PLAN.md` and `gates/integration-protocol-repair/leaf-review-evidence.md` | Exact wording checks align with what the checker actually proves. |

## Retained notes and strengths

| ID | Current disposition |
| --- | --- |
| FIP-N01 | **Retained.** One canonical `SubjectId` denotes one actual human; many application memberships and aliases are subordinate to that person, while duplicate uncertainty remains explicit and non-adverse by itself. |
| FIP-N02 | **Retained with FIP-m02 clarification.** RataHQ serves many tenant-owned applications, one tenant immutably owns an application identifier, and no installation or product-family coordinate grants authority. |
| FIP-N03 | **Retained.** Internal event IDs remain undisclosed; public event/causal coordinates are recipient-scoped; each attempt has a fresh delivery ID; signatures, endpoint controls and mandatory notices remain bounded. |
| FIP-N04 | **Retained.** The earlier rejected review and its finding reconciliation remain byte-for-byte preserved and visibly non-passing. |
| FIP-N05 | **Retained.** The research packet distinguishes agent-reported full-text synthesis from absent transcripts/page evidence and keeps its exact 38-record accounting. |

## Completion rule

This register records acceptance and intended repair, not successful closure. It becomes complete only when every current card and cross-card alarm agrees, the aggregate suite fails on each reintroduced defect, all earlier suites pass, and a later independent review of an exact clean commit reports zero Blockers and zero unresolved Majors. Implementation, dependency admission, deployment and production remain unauthorized.
