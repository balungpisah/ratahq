---
type: Experiment Design
title: Standing comparator readiness
description: Seven exact baselines, independent synthetic worlds and a frozen successor preregistration make the next standing experiment executable without supplying a result.
tags:
  - trust
  - standing
  - propagation
  - experiment
  - falsification
status: draft
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Standing comparator readiness

> **Historical, 2026-12-24.** The code, fixtures, commands and evidence files this card names were removed from the repository together with the rejected candidate. They remain in git history up to commit `e7e885c`. No command below can be run from a current checkout.

> **Superseded for production, 2026-11-10.** The production-target disposition this card states as current (direct evidence/no propagation) was replaced on 2026-11-10 by the owner's written [live trust risk acceptance](live-trust-risk-acceptance-2026-11-10.md): RataHQ serves live trust opinions computed by [evidence-flow trust](evidence-flow-trust.md), a different method under governed releases. What this card says about `ContextualTypedLipschiTrust-Exp-1` is unchanged; that candidate stays an offline experiment, rejected, and did not go live.

Stage 14 closes the missing machinery exposed by [standing falsification pilot 1](standing-falsification-pilot-1.md). It does not find or validate an algorithm. The unchanged `ContextualTypedLipschiTrust-Exp-1` pair remains rejected, direct evidence/no propagation remains the only authorized production-target disposition, and no production surface exists.

## Executable comparison boundary

The isolated oracle now implements all seven previously missing exact-rational baselines: `ZeroStart`, `DirectEvidenceOnly`, `BayesianDirect`, `NoPropagationEvidenceSummary`, `SimpleEligibleAggregate`, fixed-iteration `PlainPPR-EigenTrust`, and bounded-depth max-product `BoundedDepthPath`. `NoPropagation` remains a separate first-class method and wins ties. Every method receives the same canonical synthetic world and emits a quarantined deterministic artifact.

Five deterministic world families separate latent proposition truth and independently perturbed utility outcomes from topology, cohorts, missingness and observations: honest-independent, sparse-newcomer, marginalized-cohort, legitimate-team and reciprocal-ring. Matched dense controls share the declared common factors; newcomers remain reachable but sparse; marginalized missingness targets the declared cohort. Evaluator labels cannot enter the candidate adapter.

## Frozen successor before results

Exact pre-result commit `89658b3797c4587da0fc0e6294c0e92ecfff7ab2` freezes the implementation and `RataHQ-Standing-Falsification-Pilot-2` preregistration. Its canonical SHA-256 is `ae55ae1c60dc3be65a42bc57e65fec80bf3cb95115d88135eb3c9a9decb691ff`; its raw fixture SHA-256 is `c17fb8b096b85900123d710525da441b8ab359bfb6188bc3d441e2650f8c9f67`.

The plan fixes nine methods, five families, four replicates and three domain-separated splits: 60 base cells total, exactly 20 held out. Ten conjunctive metrics cover proposition and independent-utility Brier loss, sparse-newcomer coverage, exact calibration and confident error, marginalized-cohort harm, matched dense orientation, the frozen pilot-1 captured-anchor obligation, evaluator-label leakage and deterministic divergence. A failure, missing or invalid required value, zero denominator, unknown result or candidate tie rejects advancement.

No preregistered successor held-out cell has been executed and no successor result artifact exists. The [independent cold review](../references/ratahq-standing-successor-cold-review-ea527fc.md) rejected this exact design with six Blockers and six Majors, including missing runner/report semantics, incompatible method scales, unfrozen analysis populations, contradictory matching, public held-out seed material and noncanonical controls. Its [reconciliation](../prior-art/standing-successor-cold-review-ea527fc-reconciliation.md) keeps execution refused and requires a new preregistration. Passing any future synthetic plan still could not authorize production or establish field utility, representative fairness, privacy sufficiency, attack resistance or valid judgments about people.

## Verification

`scripts/test_standing_comparator_readiness.sh` checks all 29 leaf gates, 41 Rust tests, warning-denied Clippy, the exact commit/fixture binding, both digests, absence of a successor report and production authorization, OKF/index coverage and diff hygiene. It validates the preregistration but contains no successor outcome execution path. Retired 2026-10-26: that script and the successor Rust code were removed as dead code; the frozen fixtures remain.
