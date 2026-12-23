---
type: Implementation Evidence
title: Standing propagation offline oracle
description: An isolated synthetic-only Rust oracle executes the exact clipped-restart structural contract while preserving the no-production and empirical-evidence boundaries.
tags:
  - trust
  - standing
  - propagation
  - implementation
  - experiment
status: draft
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Standing propagation offline oracle

> **Historical, 2026-12-24.** The code, fixtures, commands and evidence files this card names were removed from the repository together with the rejected candidate. They remain in git history up to commit `e7e885c`. No command below can be run from a current checkout.

> **Superseded for production, 2026-11-10.** The production-target disposition this card states as current (direct evidence/no propagation) was replaced on 2026-11-10 by the owner's written [live trust risk acceptance](live-trust-risk-acceptance-2026-11-10.md): RataHQ serves live trust opinions computed by [evidence-flow trust](evidence-flow-trust.md), a different method under governed releases. The oracle's production doors stay closed; the live method does not run in the oracle, which serves as its independent cross-check.

The isolated crate at `experiments/standing-propagation-oracle` is the first executable artifact for `ContextualTypedLipschiTrust-Exp-1`. It is an offline correctness oracle and structural falsification harness, not an application runtime or production library. It contains no HTTP server, worker runtime, database adapter, authoritative-state reader, deployment artifact, activation path, recipient output or person-facing integration.

The executable accepts only visibly synthetic `internal-experiment` manifests. Common, recipient-relative and lawful-replay modes refuse before graph construction. Every successful artifact is labeled `quarantined-internal-experiment` with `production_authorized=false`. The only authorized production-target disposition remains direct evidence/no propagation.

## Implemented contract slice

The oracle implements arbitrary-precision reduced rational arithmetic; canonical ordered reduction; separate semantic coordinate, influence-principal and control-budget identities; explicit lawful control dispositions; anchor normalization; edge attenuation/time factors; dependency copy collapse and class discount; snapshot-wide principal/control budgeting; a row-substochastic transition; exact clipped-restart iteration; hard depth and optional epsilon stopping; contraction and residual bounds; transition/distance/row/clip sinks; atomic anchor/source-hop lineage; canonical output digests; and exact `F_L=A_L+D_L` node/sink partitions.

Input validation fails closed on an unpinned identity, duplicate coordinate or edge, ineligible/adverse edge, conflicting dependency class, unknown control, split principal budget, missing governed class, invalid rational bound, incomplete path authority, unauthorized path continuation, anchor/cap incompatibility, noncontraction or resource exhaustion. A permanent human principal can retain distinct successor/historical semantic coordinates while receiving exactly one shared budget. Principal equality never splices two semantic rows.

The byte-pinned one-hop fixture produces artifact SHA-256 `0ffeae71318a9a87e3a1a8d5f372624e46904c07e8009494a56e7437e1dc84b5`. Repeated execution and input reordering reproduce the same canonical artifact.

## Structural scenario harness

The deterministic structural harness preserves all 22 scenario IDs from [standing propagation stress scenarios](standing-propagation-stress-scenarios.md). It currently executes structural portions of seven:

- SP-01: 1/10/100/1,000 explicitly common-controlled synthetic identities share one exact outgoing budget;
- SP-06: successor participation and historical provenance coordinates share one permanent-human budget;
- SP-14: input order is byte-deterministic and an immutable parameter successor changes its bound artifact;
- SP-16: an ineligible/adverse route refuses before weighting;
- SP-20: every artifact stays quarantined and Common execution refuses;
- SP-21: dependency copies collapse and clipped mass retains atomic lineage; and
- SP-22: every executed node/sink ledger and full iteration satisfies the exact anchor/depth-positive partition.

The pinned harness report SHA-256 is `329812cf1c5cba9440eede7a60ae5c787759bb5618ee3249920f8e3323391a85`. Its status is deliberately bounded: 22 scenarios accounted for, seven structurally exercised, zero behaviorally complete, and all 22 still requiring prospective preregistration. A structural fixture is not evidence of attack resistance, usefulness, calibration, fairness, privacy, remedy, monitoring behavior or external validity.

## Still absent and refused

Eligibility selection, ontology authority, identity resolution, group discovery, representational-equivalence certification, signed release verification, lawful historical replay, real-person data, empirical outcome labels, calibration/utility thresholds, cohort definitions, privacy attacks, representative fairness evaluation, remedy exercises, independent model-risk approval, incremental execution and shadow integration are not implemented.

The next executable stage is not production integration. [Standing comparator readiness](standing-comparator-readiness.md) now supplies seven exact baselines, five independent synthetic world families and a frozen successor manifest with matched controls, thresholds, held-out seed namespaces and explicit utility/calibration/cohort/privacy-probe measures. No successor result exists: the exact frozen implementation must receive independent cold review before any separately authorized held-out run. `behaviorally_complete_count` remains zero and no-propagation remains the winner.

The first bounded successor is now preserved in [standing falsification pilot 1](standing-falsification-pilot-1.md). It freezes before results, executes four invariant measure families and rejects advancement after exact captured-anchor gain `1/16`, seven unavailable mandatory comparators and pending review. It does not satisfy the broader experimental requirements in this section.

## Verification

`scripts/test_standing_propagation_oracle.sh` runs formatting, warning-free Clippy, unit/contract tests, repeated CLI execution, pinned artifact digests, 22-scenario accounting, quarantine assertions, a production-dependency/surface scan and repository diff hygiene. Success ends with `ALL_STANDING_PROPAGATION_ORACLE_GATES_OK`.
