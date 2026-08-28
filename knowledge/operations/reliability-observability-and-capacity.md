---
type: Operations Model
title: Reliability, observability, and capacity
description: Measurable service, dependency, telemetry, overload, degradation, time, and cost contracts for trustworthy operation.
tags:
  - operations
  - reliability
  - observability
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Reliability, observability, and capacity

RataHQ is not reliable merely because requests return successfully. It is reliable only when the complete sociotechnical result—ingestion, authorization, evidence state, derivation, delivery, correction, and remedy—stays within declared limits. Every deployed service and background process has an accountable service owner and a measurable service contract. Missing measurements are unknown, not healthy.

## Service contract

Before implementation, the product owner classifies each user journey by consequence and names its service boundary. The service owner then records:

- **SLIs:** success, valid refusal, latency, freshness, correctness, durability, completeness, privacy noninterference, and lifecycle-notice delivery as separate measures. A fast incorrect projection is not a success.
- **SLOs and windows:** target, measurement population, rolling window, excluded traffic, low-volume treatment, and error-budget policy. Targets are governed configuration, not universal numbers in this concept.
- **Dependency budgets:** each critical dependency receives latency, availability, freshness, integrity, and recovery allowances whose composition fits the journey SLO. “The vendor has an SLA” is not evidence that the dependency budget fits.
- **Failure semantics:** overload, dependency timeout, uncertain authorization, stale graph, clock uncertainty, or incomplete evidence returns the governed `unavailable`, refusal, no-propagation, or no-rating result rather than a fabricated or stale-valid result.
- **Ownership:** a named service owner accepts the budget; a product/governance owner accepts consequence semantics; an independent reliability reviewer verifies measurement and failure behavior.

Availability denominators include requests rejected because RataHQ lacks capacity or an internal dependency failed. Valid policy refusal and intentionally unavailable results are reported separately and are not counted as infrastructure failure, but they may never be relabeled as successful trust answers.

## Observability contract

Metrics, traces, and logs share a correlation identifier, deployment/configuration version, service identity, operation class, tenant/application scope where safe, and outcome class. Telemetry must distinguish policy refusal, insufficient evidence, no propagation, no rating, overload shedding, dependency failure, and internal defect. It must not contain bearer tokens, protected linkage, raw evidence, unrestricted graph paths, or person-level trust results unless an independently governed diagnostic need permits a minimized field.

The telemetry schema is versioned. Sampling must retain errors, security-relevant events, consequential refusals, and lifecycle transitions according to policy; sampling configuration and loss estimates are themselves observable. Collection/export failure has an alert and cannot silently turn missing data into passing evidence. The vendor-neutral [OpenTelemetry signals model](https://opentelemetry.io/docs/concepts/signals/) supports correlated traces, metrics, and logs, while its [resource model](https://opentelemetry.io/docs/specs/otel/resource/) identifies the observed entity. These specifications standardize telemetry structure, not RataHQ's SLI selection, privacy safety, or operational correctness.

Each actionable alert names the violated indicator, threshold/window, consequence, owner/on-call route, runbook, and expected safe state. Multi-window burn-rate alerts should protect error budgets without paging on isolated noise. Every page must be traceable to a user or safety consequence; dashboard-only signals have an explicit review cadence. Alerts are tested through synthetic failures and reviewed for missed incidents, false positives, acknowledgement time, and resolution time.

## Capacity, overload, and degradation

Capacity plans cover interactive traffic, ingestion bursts, derivation/replay, webhook delivery, audit writes, deletion/retention work, backups, restore, and telemetry. Evidence records representative workload shape, data volume, graph size, hot-key/tenant concentration, queue depth, concurrency, dependency quotas, memory/storage headroom, and tail latency. Forecasts include growth, incident failover, reprocessing, and one major dependency or failure-domain loss.

Admission control, bounded queues, rate limits, per-tenant fairness, backpressure, cancellation, deadlines, and idempotency prevent overload from becoming silent corruption. Degradation order is predeclared:

1. shed nonessential diagnostics and internal experiments;
2. delay recomputation while exposing exact freshness and suspending uses whose maximum age is exceeded;
3. reduce optional explanation depth only when the assurance contract permits it;
4. return unavailable/refusal rather than reuse stale, cross-purpose, or partial trust results.

No degradation may weaken authorization, privacy noninterference, evidence sufficiency, identity separation, correction, audit durability, or the no-propagation/no-rating decisions.

## Clock and ordering behavior

Wall-clock time, monotonic elapsed time, and causal/version order are distinct. Persisted timestamps use an explicit offset and precision; elapsed deadlines use a monotonic clock; ordering-sensitive state uses ledger/version semantics rather than wall-clock equality. The deployment measures clock offset and uncertainty, alerts on bounds, and defines behavior during backward jumps, leap seconds, source loss, and region disagreement. If time uncertainty can change eligibility, expiry, revocation, retention, or freshness, the affected operation fails closed or remains unavailable until safely resolved.

## Cost controls

The service owner maintains unit-cost and budget signals for request classes, storage/retention, telemetry cardinality, graph recomputation, external egress, backups, and recovery capacity. Quotas and anomaly alerts prevent one tenant or replay from creating unbounded cost. Cost pressure never authorizes dropping required evidence, secretly reducing privacy/security controls, changing result semantics, or ranking/rating people to save computation. A cost-induced shutdown uses the same explicit unavailable and recovery contract as other outages.

## Required production evidence

| Accountable owner | Required artifact/evidence | Verification gate | Release-blocking failure / rollback | Lifecycle state |
| --- | --- | --- | --- | --- |
| Service owner | Versioned SLI/SLO catalogue, error-budget policy, dependency budget tree, 30-day representative measurement | Independent query reproduction and denominator audit | Missing/invalid measurement blocks release; disable affected journey or return unavailable | `documented → implemented → integrated → production-validated → retired` |
| Observability owner | Telemetry schema, privacy review, dashboards, alert catalogue, synthetic alert results, telemetry-loss signal | Injected failure reaches the right alert/runbook without protected-data leakage | Stop rollout; revert instrumentation/configuration; preserve safe refusal | same lifecycle |
| Capacity owner | Load model, benchmark, saturation/soak/failover results, headroom and cost forecast | Representative peak plus declared failure-domain loss remains within SLO or sheds safely | Roll back release, cap admission, or suspend expensive derivations | same lifecycle |
| Time/ledger owner | Clock-source inventory, offset telemetry, skew/jump tests, ordering invariants | Eligibility and expiry tests under bounded/unbounded skew | Fail closed or make affected output unavailable | same lifecycle |

Production validation requires observations from the released architecture at representative load and failure conditions; a document, dashboard definition, mocked test, or vendor promise is not production evidence. Evidence has a capture time, environment, build/configuration identity, reviewer, result, expiry, and re-review trigger.

## Release-blocking failures

Release is blocked by an unowned journey; absent or unqueryable SLI; unbudgeted critical dependency; exhausted error budget without approved recovery action; untested overload behavior; telemetry leakage; missing alert/runbook; capacity below declared peak/failover need; unsafe time behavior; or any degradation that produces propagation/rating after its gate says unavailable. Rollback means returning to the last evidenced build/configuration or disabling the journey—not merely redeploying while retaining incompatible data.

## Technology-selection boundary

This card requires observable contracts, not Kubernetes, a metrics vendor, a queue, a database, or a programming language. Architecture must expose the named signals and safe states; technology selection must later demonstrate cardinality, retention, isolation, clock, overload, and cost behavior against these gates.

## Research evidence and limitation

Production-grounded fault models can expose weaknesses missed by synthetic assumptions: Phoebe reports real-world application findings from system-call fault injection ([Zhang et al., 2020](https://arxiv.org/abs/2006.04444)). A later ecosystem study found chaos tooling concentrated on network and instance faults while application-level faults were underrepresented ([Owotogbe et al., 2025](https://arxiv.org/abs/2505.13654)). These are supporting reasons to derive failure experiments from observed RataHQ incidents and application semantics; neither paper validates RataHQ, defines its SLOs, or proves that any chaos tool is safe in production.

## Related concepts

- [Projection lifecycle delivery](../trust/projection-lifecycle-delivery.md) defines freshness and failed-notice states.
- [Evidence sufficiency](../trust/evidence-sufficiency.md) prevents operational success from masking insufficient evidence.
- [Trust outputs](../trust/trust-outputs.md) defines unavailable, no-propagation, and no-rating outcomes.
- [Production-readiness checklist](production-readiness-checklist.md) records the current evidence lifecycle.

The Stage 11 [propagation observability contract](propagation-observability-and-attack-monitoring.md) specializes these generic service rules for immutable experiment/shadow runs: denominators, missing telemetry, release-level anomaly responses, distribution/concentration/coverage, all named attacks and drift are version-pinned. Mandatory source/principal/control concentration must derive solely from the sealed atomic trace and authorized snapshot group identities. Every node/sink ledger must satisfy `F_L=A_L+D_L`; anchor concentration uses `A_L`, depth-positive source/principal/control/dependency/path/edge concentration uses `D_L`, and full conservation uses `F_L`. A missing tag, unlawful/unknown required grouping, empty denominator, reused denominator or reconciliation difference blocks advancement, and an anchor never receives an invented principal/controller. The [first](../prior-art/standing-propagation-cold-review-reconciliation.md) and [renewed](../prior-art/standing-propagation-renewed-cold-review-reconciliation.md) reconciliations record these repairs. A breach, unknown, expired or not-measurable required signal quarantines or disables propagation; it never becomes an adverse fact about a person. This monitoring design is not implemented or production-validated.
