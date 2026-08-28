---
type: Experiment Freeze
title: Standing successor replacement pre-reveal freeze
description: Exact Stage 16 implementation and preregistration evidence repairing the rejected successor protocol while keeping held-out execution blocked.
tags:
  - trust
  - standing
  - propagation
  - experiment
  - preregistration
status: draft
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Standing successor replacement pre-reveal freeze

Stage 16 freezes an additive v3 descriptive experiment without changing Pilot 1 or the rejected v2 fixture. The executable implementation baseline is `58a5bc0b02d2374a42f08061c4dd51cdbe015e84`. The replacement preregistration freeze is `ec289b7fe082b2b0951083683e5a2427776bd190`. The fixture byte SHA-256 is `09f8a194853f2589099346afc0a771b6f691262056df292c64ae2455941695b1`; its canonical-document SHA-256 is `f33674dd16cad89e8fbc40c3ed01263abfd81f8d2c47b46a5027e2b1256f742c`.

The tracked fixture contains only seed commitment `faba1ffab24468522c7bbe6175fba4c8b4e4f7bef634344c3a29b25777e8e330`. The secret is outside the repository under restricted technical custody. This is technical role isolation, not a claim of institutional independence. No successor held-out world or report has been generated.

## Rejected-review repair ledger

| Finding | Stage 16 disposition and evidence |
| --- | --- |
| SCR-BLK-01 | **Repaired, pending fresh review.** `successor_runner.rs` executes NoPropagation, seven comparators and the unchanged candidate through one 9-by-60 path and emits a strict self-validating report. |
| SCR-BLK-02 | **Repaired, pending fresh review.** `successor_analysis.rs` fixes every nonanchor target, the first anchor focal, common denominators and typed availability. |
| SCR-BLK-03 | **Repaired, pending fresh review.** Four fixed bins with Beta(1,1) are fitted per method on training only; unsupported output maps to exact `1/2` for full-population Brier/ECE and coverage stays separate. This is an unvalidated RataHQ synthesis, not an arXiv-established formula. |
| SCR-BLK-04 | **Repaired, pending fresh review.** Dense families share a family-independent match seed and all nontreatment components; the runner binds a pair-basis digest and validates the typed pair before computing an absolute raw-orientation delta. |
| SCR-BLK-05 | **Repaired at the pre-reveal boundary, pending fresh review.** Only a commitment is tracked; the runtime secret type is nonserializable, redacted and zeroized. Public runner APIs refuse held-out execution. |
| SCR-BLK-06 | **Repaired, pending fresh review.** Typed evaluator controls and every method/report row bind preregistration, frozen implementation, cell, spec, world, mechanism, pair basis, split, family, replicate, match, focal, target and control identities. |
| SCR-MAJ-01 | **Repaired, pending fresh review.** Cohort and noncohort Brier, coverage and deltas use explicit exact denominators and failure states. |
| SCR-MAJ-02 | **Repaired, pending fresh review.** Confident error uses the frozen boundary-inclusive Boolean predicate; zero denominators remain typed failures. |
| SCR-MAJ-03 | **Repaired, pending fresh review.** Ordinary execution requires full world regeneration and a canonical mechanism view; evaluator permutation is a separate mechanism-preserving shell bound to an application cell. |
| SCR-MAJ-04 | **Repaired, pending fresh review.** `SimpleEligibleAggregate` is honestly frozen as global eligible incoming evidence, not community evidence. |
| SCR-MAJ-05 | **Repaired, pending fresh review.** Path inspection is capped at 65,536 counted expansions and refuses before cap plus one; report work is capped at 40 cells and 21,600 rows. |
| SCR-MAJ-06 | **Repaired at the schema/refusal boundary, pending fresh review.** A separate strict, expiring, one-run authorization contract binds reviewer identity, independence, conflicts, scope, verdict, report hash, target commit, fixture, implementation, seed commitment, cell set and nonce. No authorization artifact exists, and public held-out paths refuse. |
| SCR-MIN-01 | **Repaired, pending fresh review.** The replacement is descriptive-only and has no advancement threshold, precedence or tie breaker; advancement and production are structurally false. |

The four review notes remain load-bearing: comparator component evidence does not establish experiment validity; Pilot 1 remains rejected and no propagation retained; production stays unauthorized; prior art supports design choices only and does not identify a winner.

## Frozen census and verification boundary

The frozen base census is five families by three splits by four replicates: 60 cells, 60 targets and 540 method rows per cell, 32,400 total rows. A report contains exactly 20 training cells plus exactly 20 cells from one application split, never pooled, for 21,600 rows. Public code currently permits Training and Development only. A future held-out run requires a new exact-target review with zero unresolved Blocker or Major plus a separately issued, atomically consumed one-run authorization.

The integrated pre-reveal replay passed 76 Rust tests, formatting, clippy with warnings denied, diff hygiene, OKF/index validation, OKF mutations, rebase mutations, the preserved rejected-review verifier and its ten mutations, and all 25 replacement leaf gates. These tests establish contract behavior at frozen synthetic dimensions; they do not establish external validity, fairness, privacy, an algorithm winner or production readiness.
