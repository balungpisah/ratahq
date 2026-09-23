---
type: Operations Model
title: Deployment, configuration, and change
description: Progressive, compatible, reversible change control for code, configuration, policy, schemas, data, and models.
tags:
  - operations
  - deployment
  - change
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Deployment, configuration, and change

Every executable, configuration, policy, feature flag, vocabulary, schema, data migration, graph method, and model change is a versioned production change. A “configuration-only” change is not lower risk when it can alter eligibility, disclosure, propagation, rating, retention, identity linkage, or remedy.

## Change record and separation of duties

Each change record names the accountable change owner, intent, affected contracts and populations, source/build/configuration identities, dependencies, compatibility window, verification evidence, rollout stages, observability, rollback trigger, rollback procedure, data consequence, approver, and expiry/re-review date. Under the [owner-delegated AI admission policy](production-ai-admission-policy.md), a disclosed AI reviewer may approve a core production release, including after contributing to its implementation. External assurance is optional; actual review and current evidence are required. The external v1 route retains its author/approver separation. Emergency authority is narrow, time-bound, fully audited, and followed by review under the selected policy.

Only immutable artifacts are promoted between environments. Environment-specific values are declared configuration with schema, type, safe default, owner, sensitivity, validation, and history. Secrets are references to governed custody, never copied into source, build output, logs, or general configuration history.

## Progressive deployment

The release path is `build verified → isolated test → integration/staging → shadow or dual-read where safe → canary → bounded production cohort → full production`. Promotion requires the previous stage’s gate evidence and a human-readable comparison against the last production-validated version. Canary selection cannot exploit protected traits or quietly expose people to a higher-consequence decision. Internal experiments cannot produce person-level outcomes.

Each stage declares duration or sample sufficiency, success/error/guardrail metrics, privacy and correctness invariants, manual/automatic halt thresholds, and the maximum affected population. No stage promotes merely because no alert fired; telemetry coverage and statistical power must be adequate for the claim. A rollout that reaches an unknown state freezes promotion and returns affected trust outputs unavailable.

## Feature flags

A feature flag has an owner, purpose, default, targeting rule, creation and expiry dates, dependency graph, kill behavior, audit history, and removal issue. The safe default preserves denial, refusal, no-propagation, no-rating, and last production-validated behavior. Flag evaluation failure or unavailable control plane cannot enable a consequential feature. Authorization and evidence rules are not bypassable experiments.

Flags do not replace release versioning or migration planning. Both flag states are tested, incompatible combinations are rejected, state changes emit audit/telemetry, and stale flags are removed. The vendor-neutral [OpenFeature specification](https://openfeature.dev/specification/) can standardize evaluation semantics, but it does not supply RataHQ targeting policy, safe defaults, approval, evidence, or lifecycle governance.

## Compatibility and migration

Contracts declare producer/consumer versions and backward/forward compatibility. A breaking API, event, telemetry, ledger, graph, policy, vocabulary, schema, or model change requires a versioned coexistence and retirement plan.

Schema/data/model migration records include:

- source and target invariants, scope, cardinality/count checks, provenance preservation, and privacy/retention consequences;
- expand/migrate/verify/contract phases or another proven compatible sequence;
- idempotent, restartable, rate-limited execution with checkpoints and progress telemetry;
- concurrent old/new reader-writer behavior and downgrade limits;
- dry run on representative sanitized or governed data, then canary migration;
- reconciliation of totals, sampled semantic comparisons, orphan/duplicate detection, and independent sign-off;
- rollback classification: reversible, forward-fix only, or restore/replay required; and
- explicit handling of derived projections, caches, indexes, audit references, deletion markers, and external events.

An irreversible migration is not called rollback-capable. Before it starts, a verified restore point, tested forward repair, blast-radius bound, maintenance/communication plan, and accountable approval are release gates. A model or propagation-method migration also repeats baseline comparison, sensitivity, attack, subgroup, and no-rating eligibility gates; deployment mechanics cannot approve the model.

## Rollback and emergency change

Rollback triggers include violated SLO/guardrail, privacy or authorization invariant failure, unexplained semantic divergence, migration reconciliation failure, stale or missing evidence, security incident, and inability to produce required refusals. Rollback covers code, configuration, policy, flags, data interpretation, schema compatibility, queued work, and emitted artifacts. It records whether downstream results require invalidation or notice under [projection lifecycle delivery](../trust/projection-lifecycle-delivery.md).

Emergency change may shorten ordinary review only to contain active harm. It must use pre-authorized roles, least privilege, a tested runbook, contemporaneous audit, explicit expiry, and the safest bounded action—often disabling propagation/rating or returning unavailable. Within the governed review window, operators reconcile the change into normal source/configuration, rotate emergency access if used, validate the result, and either ratify or revert it.

## Required production evidence

| Accountable owner | Required artifact/evidence | Verification gate | Release-blocking failure / rollback | Lifecycle state |
| --- | --- | --- | --- | --- |
| Change owner | Complete change record and reviewed diff over all artifact classes | Approval and policy-as-code checks bind exact digests | Reject promotion; retain last validated version | `documented → implemented → integrated → production-validated → retired` |
| Release owner | Stage plan, canary cohort, guardrails, halt/rollback automation, stage results | Canary proves safe behavior and telemetry coverage | Halt and roll back/disable affected capability | same lifecycle |
| Migration owner | Compatibility matrix, dry-run/canary evidence, reconciliation, restore/forward-fix proof | Old/new coexistence and recovery rehearsal pass | Stop migration; restore, forward-fix, or fail closed as predeclared | same lifecycle |
| Emergency commander | Incident/change record, authority use, expiry, retrospective evidence | Independent post-change review by deadline | Revert or disable if not ratified | same lifecycle |

Production validation is evidence from an actual bounded rollout and at least one successful rollback or equivalent safe-disable rehearsal on the released architecture. A written plan or staging-only execution remains documented or integrated, not production-validated.

## Release-blocking failures

Release is blocked by mutable or unidentified artifacts; unreviewed consequential configuration; an unowned flag; unsafe flag default; incompatible producer/consumer versions; non-restartable migration; absent reconciliation; untested rollback; rollback that resurrects erased/revoked data; canary without sufficient telemetry; or emergency access lacking expiry and review. Any inability to preserve refusal/no-propagation/no-rating outcomes stops promotion.

## Technology-selection boundary

This contract does not select a CI service, orchestrator, feature-flag product, migration framework, database, model registry, or language. Technology choices must later prove immutable promotion, typed/versioned configuration, compatible migration, bounded rollout, observability, and full reversal semantics.

## Related concepts

- [Semantic object and dependency model](../trust/semantic-object-and-dependency-model.md) identifies versioned dependencies.
- [Propagation falsification protocol](../trust/propagation-falsification-protocol.md) gates propagation methods independently of deployment.
- [Projection lifecycle delivery](../trust/projection-lifecycle-delivery.md) governs invalidation and downstream notice.
- [Software supply chain and delivery](software-supply-chain-and-delivery.md) establishes artifact provenance.

For standing computation, the more specific [method release and live tuning contract](method-release-and-live-tuning.md) replaces mutable feature-flag or environment-value tuning with immutable signed `MethodRelease`/`ParameterSetVersion` pairs, atomic run-boundary activation, stale-instance refusal, narrowing-only kill actions and successor-only rollback. External `ModeScope` is fixed authority, not a feature flag or one of the 22 parameter families; a cross-mode successor is schema-invalid. Each of those 22 families carries exactly one global `GovernedState<PayloadFor<Family>>` wrapper—never a missing, duplicated or row-specific wrapper. [Standing method governance](../governance/standing-method-governance.md) separates proposal, validation, independent review, approval, activation, suspension and retirement. The [first](../prior-art/standing-propagation-cold-review-reconciliation.md) and [renewed](../prior-art/standing-propagation-renewed-cold-review-reconciliation.md) reconciliations preserve the repairs. No Common or recipient propagation release exists; the only authorized production-target disposition is direct evidence/no propagation, no implemented production surface is claimed, and no deployment is authorized.
