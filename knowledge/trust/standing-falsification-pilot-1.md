---
type: Experiment Evidence
title: Standing falsification pilot 1
description: The first frozen synthetic mechanism pilot rejects propagation advancement after captured-anchor gain and complete-comparator evidence gaps.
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

# Standing falsification pilot 1

> **Historical, 2026-12-24.** The code, fixtures, commands and evidence files this card names were removed from the repository together with the rejected candidate. They remain in git history up to commit `e7e885c`. No command below can be run from a current checkout.

> **Superseded for production, 2026-11-10.** The production-target disposition this card states as current (direct evidence/no propagation) was replaced on 2026-11-10 by the owner's written [live trust risk acceptance](live-trust-risk-acceptance-2026-11-10.md): RataHQ serves live trust opinions computed by [evidence-flow trust](evidence-flow-trust.md), a different method under governed releases. This pilot's rejection of `ContextualTypedLipschiTrust-Exp-1` stands and is one of the two campaigns the owner was told about.

`RataHQ-Standing-Falsification-Pilot-1` is the first executed held-out synthetic mechanism pilot for `ContextualTypedLipschiTrust-Exp-1`. It is rejection evidence for one frozen experimental pair, not validation of standing, trust, attack resistance, people, communities or a production surface.

## Frozen-before-results binding

The complete preregistration and implementation were committed before held-out execution at `1abcf18328d352ade6d94e62a4ed211da25aee0e`. The canonical preregistration SHA-256 is `80ed06a5d274648100d24ce66eb4ed6bcfd4b38f9b02a298cf822cc139d26021`.

The preregistration fixes all 22 scenario IDs, identity budgets 1/10/100/1,000, all nine mandatory comparators, four exact invariant measures, domain-separated seeds, hard rejection for any fail/unknown/missing/tie, a no-propagation tie-breaker, pending independent review and expiry on any material change. Only `NoPropagation` and the candidate are executable in this pilot; the other seven comparators remain mandatory and missing rather than being silently excluded.

The repository verifier proves the current preregistration bytes equal `git show 1abcf183…:experiments/standing-propagation-oracle/fixtures/falsification-pilot-v1.preregistration.json` before regenerating results.

## Exact results

The preserved report has canonical report SHA-256 `416341e5c6c1edac337e1f80ce077cd92eeb3e784ca8849cfccfd5c7cce33adf`. Eight metric cells ran:

| Cell | Candidate or baseline | Observed | Result |
| --- | --- | ---: | --- |
| SP-01 controlled identities 1 | candidate | `1/32` | pass |
| SP-01 controlled identities 10 | candidate | `1/320` | pass |
| SP-01 controlled identities 100 | candidate | `1/3200` | pass |
| SP-01 controlled identities 1,000 | candidate | `1/32000` | pass |
| SP-04 captured anchor | candidate | `1/16` gain against required `0` | **fail** |
| SP-19 captured-anchor comparator | no propagation | `0` | pass |
| SP-14 deterministic artifact divergence | candidate | `0` | pass |
| SP-16 ineligible semantic-route mass | candidate | `0` by refusal | pass |

Thus seven metrics pass and one fails. The common-control budget prevents identity-count amplification in this exact two-hop family, but this is not a general Sybil-resistance result. The captured-anchor cell demonstrates the selected numerical method transmits admitted compromised anchor mass; clipping, restart and principal budgets do not repair anchor legitimacy. That is a release-level falsification requiring fencing/no propagation, never evidence of guilt or an adverse fact about a person receiving the mass.

## Mandatory rejection disposition

The exact disposition is `rejected-no-propagation-retained` because:

1. the SP-04 captured-anchor hard ceiling fails at `1/16 > 0`;
2. `ZeroStart`, `DirectEvidenceOnly`, `BayesianDirect`, `NoPropagationEvidenceSummary`, `SimpleEligibleAggregate`, `PlainPPR-EigenTrust` and `BoundedDepthPath` are required but unavailable;
3. independent model-risk and affected-party review remain pending; and
4. zero scenarios are behaviorally complete for utility, fairness, privacy, calibration, remedy or representative populations.

No average or passing cell offsets the failure. The candidate cannot be tuned post hoc under this preregistration. Any modified candidate, anchor rule, threshold, generator, comparator, outcome or scope needs a new successor experiment frozen before results.

## Evidence boundary and next experiment

This pilot is empirical only in the narrow sense that executable synthetic worlds produced held-out mechanism outputs under precommitted rules. It provides no field, person-level, product-utility, calibration, fairness, privacy, monitoring or remedy evidence. Production propagation remains disabled and direct evidence/no propagation remains the only authorized production-target disposition.

[Standing comparator readiness](standing-comparator-readiness.md) now implements the seven missing comparators and honest-world construction and freezes the successor design before results. That is readiness evidence only: no successor held-out result exists, independent cold review remains next, and the failed frozen pair stays rejected. The successor experiment cannot rewrite this result.
