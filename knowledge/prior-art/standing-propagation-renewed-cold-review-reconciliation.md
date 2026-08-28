---
type: Review Reconciliation
title: Standing propagation renewed cold-review reconciliation
description: The second exact rejected Stage 11 review is preserved and its two Majors, one Minor and four retained Notes have explicit ordered dispositions.
tags:
  - prior-art
  - standing
  - propagation
  - review
status: draft
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Standing propagation renewed cold-review reconciliation

## Immutable reviewed evidence

The [verbatim 245-line renewed report](../references/ratahq-okf-0.2-standing-propagation-renewed-cold-review-46eaabb.md) reviews exact clean commit `46eaabbd4ff862b78f527d0d7ee0e85e852b4bc2` in the unique external `/tmp/ratahq-stage11-cold-review-2pJVMSbs/repo` workspace. Its preserved bytes have SHA-256 `a95aa5dcc666fefea0175711b9511ad0a8d14a1ee6ee3e2c07c45d2010f7302c`. It reported **0 Blocker, 2 Major, 1 Minor, 4 Note**, unresolved Major IDs `SP-MAJ-01`, `SP-MAJ-02`, and verdict **Not ready for Stage 11 completion; two load-bearing semantic contradictions remain.**

This register preserves that second rejected verdict alongside the [first rejected review and reconciliation](standing-propagation-cold-review-reconciliation.md). The repairs below do not rewrite either report, make either report passing, or close the final-review gate. They are conceptual corrections and regression obligations; no implementation, empirical validation or production surface is claimed.

## Complete ordered disposition

The rows remain in exact renewed-report order. `Accepted — repaired` means the finding is accepted and the named current contracts contain its requested conceptual correction. `Retained — bounded finding` keeps the observation as an explicit regression boundary.

| Finding ID and exact title | Disposition | Repair or retained boundary |
| --- | --- | --- |
| **SP-MAJ-01 — Principal-coordinate collapse invents typed paths that are absent from the sealed graph** | **Accepted — repaired.** | The [computation contract](../trust/standing-propagation-computation-contract.md) now separates `RawSemanticStateCoordinate`/`ComputationalStateCoordinate`, accountable `CanonicalInfluencePrincipalKey`/control budgets and outward `PresentationAlias`. Distinct semantic objects retain incoming state and rows even under one principal. Collapse requires a complete preselection `RepresentationalEquivalenceCertificate`; shared issuer, subject, controller or partial neighborhood never suffices. The byte-pinned no-splice fixture keeps `claim1` and `claim2` separate and requires `x_t=0` at every depth while their outgoing routes share one principal/control budget. A successor participation epoch remains semantic provenance/invalidation and never creates another permanent human principal budget. |
| **SP-MAJ-02 — Restart mass has contradictory mandatory concentration denominators** | **Accepted — repaired.** | The computation, [monitoring](../operations/propagation-observability-and-attack-monitoring.md), [simulator](../trust/standing-simulator-and-falsification.md) and SP-22 now partition every terminal ledger exactly as `F_L=A_L+D_L`. Anchor grouping, top-`k` and HHI use only anchor-origin `A_L`; source/principal/control/dependency/path/edge measures use only depth-positive `D_L`; full conservation uses `F_L`. An anchor-only ledger is non-anchor `not-measurable` and never receives an invented source principal, controller or dependency. Every query names its own ledger and denominator kind. |
| **SP-MIN-01 — Four registry rows double-wrap their governed state type** | **Accepted — repaired.** | The [parameter registry](../trust/standing-parameter-registry.md) defines exactly one global `GovernedState<PayloadFor<Family>>` wrapper through the exhaustive `family_values: ExhaustiveMap<ParameterFamily, GovernedState<PayloadFor<ParameterFamily>>>` map across all 22 families. Table cells name only payload `T`; byte-pinned fixtures cover every permitted state and reject nested, missing, duplicated or row-specific governed-state wrappers. |
| **SP-NOTE-01 — The clipped-restart recurrence remains numerically coherent within its corrected semantic boundary** | **Retained — bounded finding.** | Exact rational arithmetic, row-substochastic transition, sink conservation, contraction, clipping, hard depth, residual and deterministic full rebuild remain required after lawful state coordinates and ledger denominators are fixed. Numerical coherence is not semantic, empirical, fairness, attack-resistance, implementation or production evidence. |
| **SP-NOTE-02 — Release, rollback, emergency control, and Common-independence remain fail closed** | **Retained — bounded finding.** | Immutable signed run-boundary pairs, stale-instance refusal, successor-only rollback, narrowing-only emergency control, Common-independent material/high lineage, separated authority and disabled person-facing modes remain load-bearing. Governance cannot approve a semantically invalid oracle. |
| **SP-NOTE-03 — Monitoring and simulation remain broad, privacy-bounded, and nonaccusatory outside the denominator defect** | **Retained — bounded finding.** | The repaired denominator contract retains all distribution, attack, fairness, privacy, uncertainty, dispute, drift and anomaly-nonclaim duties. The 22 scenarios are conceptual fixtures; structural and mutation checks do not prove behavioral execution or validation. |
| **SP-NOTE-04 — Direct evidence and no propagation remain legitimate winners; empirical claims remain bounded** | **Retained — bounded finding.** | Direct/Bayesian/no-propagation comparators remain first-class winners. Ties, safer baselines, missing evidence, unknown dimensions or breached ceilings reject propagation. Neither the repair nor a green aggregate authorizes implementation, person-facing output, empirical validity or production propagation. |

## Final-review boundary

The repaired tree is eligible for a final exact-commit cold review only after all named consumers, glossary, index, log, checker, destructive mutations and historical aggregates agree with both rejected reports and reconciliations. That review must be written completely outside the repository against one clean detached full commit before its line count, digest, counts and verdict are measured and preserved verbatim. Until it reports no unresolved Blocker or Major and every finding is reconciled, I7 and Stage 11 semantic review remain open.
