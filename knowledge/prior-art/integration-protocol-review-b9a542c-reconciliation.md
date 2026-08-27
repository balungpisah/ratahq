---
type: Decision
title: Integration protocol review b9a542c reconciliation
description: Disposition register for every finding and retained note in the rejected multi-application integration-protocol cold review.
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

# Integration protocol review b9a542c reconciliation

## Review identity and status

The preserved [cold review](../references/ratahq-okf-0.2-integration-protocol-cold-review-b9a542c.md) covers exact clean commit `b9a542c6e27ffdd468ac398b2468b723027e353f`. The preserved artifact is 329 lines, has SHA-256 `55d2493b7366f82fbd4548efd4ecf3b3f3438e481a96d2bb3edd2b4ffd947103`, and reports 1 Blocker, 6 Major, 1 Minor and 4 Notes with verdict `Not ready for further technology selection`.

This review cannot close a readiness gate. Its eight defects are accepted. The user's later authoritative correction—one RataHQ ID corresponds to one human who may belong to many applications—also overturns IP-N01's then-valid non-finding. Historical review prose remains verbatim; current normative cards carry the repaired doctrine.

## Finding dispositions

| ID | Disposition | Required current authority | Verification obligation |
| --- | --- | --- | --- |
| IP-B01 | **Accepted; repair model intentionally differs from the review's suggested installation aggregate.** One `ApplicationId` has exactly one owning `TenantId`; RataHQ serves many such applications. An independent `InstallationId` is removed from authority. A human's many application memberships provide the needed many-app relation. | [tenant and application registry](../architecture/tenant-and-application-registry.md), [integration protocol decision](../architecture/multi-application-integration-protocol-decision.md) | Cardinality checker rejects application-to-many-tenant and ambient installation models. |
| IP-M01 | **Accepted.** One authoritative `Operation` aggregate owns idempotency, phase, effect knowledge and final outcome; every transport, decision, scenario and batch view is derived without a rival enum. | [operation receipt and effect lifecycle](../architecture/operation-receipt-and-effect-lifecycle.md), [consistency and failure model](../architecture/consistency-and-failure-model.md) | Declared consumer inventory plus transition/owner mapping and additive contradictory-vocabulary mutations. |
| IP-M02 | **Accepted.** The narrow OAuth-AS role has disjoint, complete human-delegation and subjectless-workload lifecycles. Registry owns clients/workload principals; Authority owns human transactions/consent/grants/codes/refresh and workload mandates/grants/client-credentials transactions plus tagged access tokens. | [OAuth delegation and grant lifecycle](../architecture/oauth-delegation-and-grant-lifecycle.md) | Lifecycle, fake/null-human, variant-conversion, client-auth-only, replay, stale-grant and RP/AS separation mutations. |
| IP-M03 | **Accepted.** Canonical internal event identity is never disclosed; recipient-visible event, causation and operation handles are stable only in their application/subscription scope. | [event delivery security and control notices](../architecture/event-delivery-security-and-control-notices.md) | Two-recipient non-correlation fixture and scope mutation. |
| IP-M04 | **Accepted.** The signature profile binds subscription, delivery, exact target and declared signature parameters and defines signing-metadata and endpoint-validation trust. | [event delivery security and control notices](../architecture/event-delivery-security-and-control-notices.md) | Cross-subscription replay, proxy reconstruction, DNS/redirect and key-compromise mutations. |
| IP-M05 | **Accepted.** Ordinary authorized data catch-up is separate from minimized mandatory lifecycle/control notices that retain bounded post-revocation delivery authority. | [event delivery security and control notices](../architecture/event-delivery-security-and-control-notices.md) | Revoked-recipient tombstone/control-notice scenario and capacity/expiry checks. |
| IP-M06 | **Accepted.** Compatibility covers failure/retry/ack/event/privacy/identity/limit/emergency behavior, freezes wildcard-resolved subscriptions against future event types, and treats revision/stream/sequence/cursor/gap semantics as observable. Schema-coordinate retention is purpose-bounded and non-reconstructive after detail erasure. | [API schema evolution and retention](../architecture/api-schema-evolution-and-retention.md) | Compatibility, automatic-enrollment, gap/cursor and indefinite-retention mutations. |
| IP-m01 | **Accepted.** The six reader lanes are now described as agent-reported full-text reads whose structured synthesis was retained; raw transcripts, PDF digests and page spans were not. | [research synthesis](api-event-and-versioning-research.md), [search ledger](../references/integration-protocol-arxiv-search-ledger-2026-08-28.md) | Checker rejects both an unqualified reproducibility claim and a demotion of the exact 38-record accounting. |

## Retained notes

| ID | Current disposition |
| --- | --- |
| IP-N01 | **Superseded by explicit user decision.** One `SubjectId` now denotes one actual human. The epistemic system may be uncertain and may detect duplicates, but it may not normalize multiple deliberate RataHQ personas as the canonical model. |
| IP-N02 | **Retained.** RataHQ's OIDC relying-party authentication role remains distinct from its narrow OAuth authorization-server role for RataHQ APIs. |
| IP-N03 | **Retained after hardening.** JSON, event and SDK boundaries remain non-authoritative; the repair adds missing ID, signature, notice and compatibility specificity. |
| IP-N04 | **Retained.** Alternatives remain honestly dispositioned and implementation, dependency admission, deployment and production readiness remain closed. |

## Completion rule

This reconciliation becomes complete only when every target card exists, the repair checker and destructive mutations pass, prior suites remain green, and a fresh exact-commit cold review reports no Blocker or unresolved Major. Text presence alone cannot satisfy that rule.
