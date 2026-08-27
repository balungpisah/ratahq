---
type: Assurance Model
title: Verification and test evidence
description: Layered, risk-based verification with real dependencies, anti-theater rules, and production-evidence semantics.
tags:
  - assurance
  - verification
  - testing
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Verification and test evidence

Tests are evidence about a named claim under named conditions. A green suite is not a blanket claim of correctness, safety, fairness, reliability, or production readiness. Each material invariant has an accountable owner, a test or review oracle, a production monitor where observable, and a safe response when the oracle is missing or fails.

## Verification map

The verification owner maintains a bidirectional map from requirement/invariant and threat to test, environment, data/fault model, expected result, evidence artifact, owner, expiry, and release gate. Orphan requirements and orphan tests are both reviewed. Changed contracts invalidate dependent evidence until impact analysis establishes otherwise.

Required layers are selected by risk, but an applicable layer cannot be omitted silently:

| Layer | Required claim and examples | Minimum evidence |
| --- | --- | --- |
| Static analysis | Type/lint/format rules, dependency/API misuse, secrets, unsafe patterns, policy/schema validation | Tool/configuration version, complete target set, findings and dispositions |
| Unit tests | Local transformations, policy decisions, state transitions, boundary/error cases | Deterministic pass over exact source/build |
| Property/metamorphic tests | Idempotency, monotonic restrictions, noninterference, serialization round trips, order/replay invariance | Generators/relations, seeds, shrink result, counterexample retention |
| Integration tests | Store, queue, identity provider, policy engine, object storage, clock, telemetry, and cryptographic behavior | Production-compatible versions and failure cases |
| Contract tests | API/event/webhook schemas, producer-consumer versions, OAuth/OIDC adapter behavior, error/refusal semantics | Both sides or published conformance suite; backward/forward matrix |
| End-to-end tests | Tenant onboarding, account linking, evidence ingestion, correction, derivation, disclosure, revocation, export, deletion, notification, and remedy | User-visible outcome plus audit/telemetry and downstream effect |
| Privacy/security/adversarial tests | Protected-input noninterference, cross-tenant access, enumeration, replay, injection, abuse, collusion/Sybil, privilege and recovery attacks | Threat-linked negative tests, independent review, unresolved-risk disposition |
| Performance/reliability tests | Load, burst, soak, saturation, hot tenant/key, failover, dependency loss, clock skew, queue/replay, telemetry pressure | Representative distributions, tail results, resource/cost profile, safe degradation |
| Migration/restore tests | Old/new compatibility, counts/semantics, idempotent restart, backup restore, deletion/revocation precedence | Clean-environment execution and reconciliation report |
| Production verification | Canary guardrails, synthetic probes, SLI observation, incident/fault rehearsal | Bounded real release tied to exact artifact/configuration |

Tests using mocks establish local behavior only. Every critical external dependency has tests against a real compatible instance or provider sandbox plus bounded production probes; the evidence states what the substitute cannot validate. A passing sandbox does not prove provider quotas, latency, data handling, outage modes, or production credentials.

## Domain invariants

Verification explicitly covers:

- one exact external principal binding is not active against two canonical human `SubjectId` records within its namespace; suspected duplicates and merge/split/unlink/recovery conflicts fail closed;
- tenant/application isolation and non-enumeration across identity, evidence, graph, telemetry, export, and administration;
- denied or hidden inputs cannot alter observable outputs where noninterference is required;
- insufficient/unknown evidence returns unavailable and absence does not become negative evidence;
- propagation and rating stay disabled unless their independent eligibility gates pass; a high score cannot replace evidence sufficiency;
- correction, revocation, erasure, exit, re-entry, retention, and downstream notice preserve lifecycle rules;
- migrations, replay, retries, duplicated/out-of-order events, partial failure, and clock uncertainty do not duplicate authority or resurrect invalid state;
- explanations and audit records match the exact policy, data, graph, and method versions used.

## Fault and adversarial evidence

Fault experiments derive from dependency contracts, observed incidents, capacity limits, and domain state machines, not just tool defaults. They include application-level faults—wrong-but-well-formed data, stale authorization, partial migration, silent notification loss, conflicted identity binding, and misleading success—as well as process, network, storage, and region faults. Experiments have a hypothesis, blast radius, abort control, observer, recovery verification, and cleanup proof.

Phoebe supports grounding injected system-call failures in observed production behavior and reports findings in two real applications ([Zhang et al., 2020](https://arxiv.org/abs/2006.04444)). A study of public chaos-engineering repositories found much heavier coverage of network disruption and instance termination than application faults ([Owotogbe et al., 2025](https://arxiv.org/abs/2505.13654)). Both motivate RataHQ's mixed infrastructure-and-semantic fault catalogue, but neither supplies its oracle, validates its safeguards, or proves production experiments harmless.

## Test-evidence quality and anti-theater rules

Every retained test evidence object records claim, source/build/configuration/policy/schema/model digests, environment and dependency versions, data provenance or generator, seed, execution time, full result, coverage/limitations, reviewer, and expiry/re-run triggers. Raw machine output is retained or content-addressed; summaries link to it. Flaky tests are failures until quarantined with an owner, bounded scope, expiry, and proof the release claim does not depend on them.

The following do not satisfy a production gate alone: test names, screenshots, manually edited pass tables, coverage percentages, mocks, one happy path, tests that cannot fail, stale results from another architecture, ignored failures, rerunning until green without diagnosis, or a vendor compliance badge. Mutation testing or deliberate negative controls verify that critical gates detect meaningful defects. Independent review samples claims back to raw evidence.

No aggregate pass rate can offset failure of a release-blocking invariant. Subgroup, boundary, low-volume, omitted/displaced-population, and worst-case effects remain visible rather than averaged away, consistent with the [residual-influence contract](../trust/residual-influence-contract.md).

## Required production evidence

| Accountable owner | Required artifact/evidence | Verification gate | Release-blocking failure / rollback | Lifecycle state |
| --- | --- | --- | --- | --- |
| Verification owner | Requirement-threat-test map and exact machine-readable results | Completeness, negative-control, freshness, and reviewer audit | Block release; restore last evidenced artifact/configuration | `documented → implemented → integrated → production-validated → retired` |
| Domain owner | Semantic invariant suite including refusal/no-propagation/no-rating | Mutation and end-to-end tests prove each invariant can fail and is enforced | Disable affected output; return unavailable |
| Dependency owner | Real-dependency contract/conformance evidence and bounded probes | Version/behavior matrix passes | Pin/revert dependency or suspend dependent journey |
| Reliability/recovery owner | Performance, fault, migration, and restore reports | Representative rehearsal meets declared budgets and reconciles state | Halt rollout; roll back, restore, or fail closed |

Production validation requires evidence from the promoted artifact/configuration in bounded production operation; pre-production tests remain necessary but cannot promote their own lifecycle state.

## Release-blocking failures

Release is blocked by an untested material invariant; missing oracle; test evidence not bound to exact artifacts; critical behavior covered only by mocks; absent real-dependency evidence; flaky required test; privacy/security/adversarial failure; performance beyond capacity/SLO; failed migration/restore reconciliation; stale evidence; or an inability to verify safe unavailable/refusal/no-propagation/no-rating behavior.

## Technology-selection boundary

This contract does not select a test framework, language, CI provider, load tool, property-testing library, fault injector, or coverage metric. Technology selection must support reproducible evidence, realistic dependencies, controllable faults, protected-data handling, exact artifact binding, and retention of counterexamples.

## Related concepts

- [Propagation falsification protocol](../trust/propagation-falsification-protocol.md) supplies propagation-specific evaluation.
- [Common independence and design-selection lineage](../trust/common-independence-and-design-lineage.md) supplies an information-barrier oracle.
- [Stress scenarios](../trust/stress-scenarios.md) provide cross-concept journeys.
- [Deployment, configuration, and change](deployment-configuration-and-change.md) consumes release evidence.
