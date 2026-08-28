---
type: Review Reconciliation
title: Standing propagation first cold-review reconciliation
description: The exact rejected Stage 11 review is preserved and all three Majors, three Minors and four retained Notes have explicit ordered dispositions.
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

# Standing propagation first cold-review reconciliation

## Immutable reviewed evidence

The [verbatim 240-line report](../references/ratahq-okf-0.2-standing-propagation-cold-review-7b7c1bc.md) reviews exact clean commit `7b7c1bcc97241b4909a5d5c8d85aa6f562a2dc39`. Its preserved bytes have SHA-256 `2b96bdadab75f20be4a545e03fdd2035846eb74571cd1f4086f86fcef4cd4097`. The review was completed in the unique external `/tmp/ratahq-cold-review-7b7c1bc.pMh4ip/` workspace before the report was copied verbatim into the repository. It reported **0 Blocker, 3 Major, 3 Minor, 4 Note**, unresolved Major IDs `SP-MAJ-01`, `SP-MAJ-02`, `SP-MAJ-03`, and verdict **Not ready for Stage 11 completion; three load-bearing conceptual gaps remain.**

This register preserves that rejected verdict. The repairs below do not rewrite the report, make it passing, or close the renewed-review gate. They are conceptual corrections and regression obligations; no implementation, empirical validation or production surface is claimed.

## Complete ordered disposition

The rows remain in exact report order. `Accepted — repaired` means the finding is accepted and the named current contracts contain its requested conceptual correction. `Retained — bounded finding` means the review observation remains an explicit regression boundary rather than being dismissed as nonactionable.

| Finding ID and exact title | Disposition | Repair or retained boundary |
| --- | --- | --- |
| **SP-MAJ-01 — Canonical-principal influence accounting is asserted but has no executable rule** | **Accepted — repaired.** | The [computation contract](../trust/standing-propagation-computation-contract.md) now fixes an authoritative principal/control record, canonical computational coordinates, one non-tunable pre-`W` order, snapshot-wide dependency allocation, one `canonical_principal_budget` across every controlled row/dependency, explicit sinks, refusal for unknown primary grouping, identity/control invalidation and byte-pinned alias/membership/control fixtures. The [parameter registry](../trust/standing-parameter-registry.md) makes only the class budget tunable; grouping and order remain constitutional. |
| **SP-MAJ-02 — Mandatory source/control concentration cannot be derived from the declared trace** | **Accepted — repaired.** | The computation, [monitoring](../operations/propagation-observability-and-attack-monitoring.md) and [simulator](../trust/standing-simulator-and-falsification.md) contracts now carry atomic source, principal, every required control dimension, dependency, anchor, depth, semantic route, target/sink and loss tags through collapse, allocation, transition and common-factor clipping. One fixed equal-hop additive attribution reconciles exact node/sink ledgers; causal ablation is a separate sealed rerun. Missing or lawfully unavailable mandatory grouping is `unknown/not-measurable` and release-blocking without protected-link disclosure. SP-21 is the exact repair scenario. |
| **SP-MAJ-03 — Recipient direct-experience displacement is required but absent from parameter completeness** | **Accepted — repaired.** | The registry now contains `direct_experience_transition_policy_ref` while retaining exactly 22 families, defines the digest-bound sufficiency state machine and categorical compatibility checks, and supplies byte-pinned monotonicity/positive-adverse separation fixtures. The computation applies `β(s)` only to portable anchor mass and posts removed mass to the `direct-experience-transition` sink; a missing, count-only, nonmonotone, stale or adverse-mass-producing policy refuses recipient mode. |
| **SP-MIN-01 — `standing_mode` is modeled both as an external invariant and as a governed parameter** | **Accepted — repaired.** | `ModeScope` is now a fixed external Phase-1 discriminator copied into snapshot, release, parameter-set header and Phase 3 for byte equality. It is outside the 22 parameter families and three experimental starting choices; a cross-mode set or successor is schema-invalid before graph construction. |
| **SP-MIN-02 — The root research gate overstates what the bounded search established** | **Accepted — repaired.** | The ledger, [selection research](standing-propagation-selection-research.md) and root wording now claim complete accounting only for the bounded fetched inventory and six direct-source additions, not literature completeness. Threat/monitoring evidence remains scored but is separated from the six-row algorithm-candidate ranking. Zero and irrelevant fetched results remain visible. |
| **SP-MIN-03 — “Serving behavior” implies a production system that the stage says does not exist** | **Accepted — repaired.** | Stage 11 cards and all named consumers use **the only authorized production-target disposition is direct evidence/no propagation** (or an explicitly hypothetical equivalent) and state that no implemented production surface is claimed. Present-tense serving/deployment claims are rejected by the decision checker. |
| **SP-NOTE-01 — The clipped-restart recurrence is internally coherent within its declared boundary** | **Retained — bounded finding.** | Exact rational arithmetic, principal-bounded substochastic transition, sink conservation, hard depth, clipping, contraction, residual, deterministic replay and full-rebuild equivalence remain required. This is numerical coherence only, not semantic validity, fairness, utility, attack resistance, implementation or production fitness. |
| **SP-NOTE-02 — Release, activation, rollback, kill, and Common-independence rules otherwise fail closed** | **Retained — bounded finding.** | Immutable run-boundary pairs, stale-instance refusal, forward-history rollback, narrowing-only emergency action, nonreactivation, Common-independence and separated governance remain load-bearing. Repairing external `ModeScope` removes the noted ambiguity without weakening those boundaries. |
| **SP-NOTE-03 — Monitoring and simulation are broad, privacy-bounded, and non-accusatory except for SP-MAJ-02** | **Retained — bounded finding.** | Denominator, privacy, false-positive, fairness, calibration, drift, attack-budget, shadow and anomaly-nonclaim rules remain mandatory. The accepted trace repair closes the exception only conceptually; textual structure does not prove the monitors work. |
| **SP-NOTE-04 — Direct evidence/no propagation can win and empirical claims remain bounded** | **Retained — bounded finding.** | Direct, Bayesian and no-propagation comparators remain first-class winners; ties, missing evidence, unknown dimensions, breached ceilings and safer baselines reject propagation. The production-target wording correction makes no deployment claim, and no simulation or documentation pass authorizes production. |

## Renewed-review boundary

The repair is eligible for a new exact-commit cold review only after all 17 named consumers, glossary, index, log, checker, destructive mutations and historical aggregates agree with these dispositions. The new reviewer must see this rejected report and register, examine every repaired Major/Minor and retained Note, and issue a new complete report outside the repository first. Until a renewed report has no unresolved Blocker or Major and every finding is reconciled, Stage 11 semantic review remains open.

That required renewed review was subsequently completed against exact commit `46eaabbd4ff862b78f527d0d7ee0e85e852b4bc2` and is preserved verbatim; it rejected two still-incomplete semantic repairs and one schema defect. The [renewed reconciliation](standing-propagation-renewed-cold-review-reconciliation.md) is authoritative for those follow-up repairs without rewriting this first report or its ordered dispositions. A final new exact-commit cold review remains required before I7 may close.
