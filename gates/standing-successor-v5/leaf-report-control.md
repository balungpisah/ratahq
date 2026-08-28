# Standing successor v5 report/control gates

- [x] R1: Public held-out report validity exists only as authenticated exact recomputation against bound worlds and the owning session; structural self-hash validation is nonauthoritative/private.
  EVIDENCE: structural validation is private; public held-out validity rebuilds all executions, calibration, metrics, control, repeat, census and report under `ActiveHeldOutSession`. The complete release-mode runner contract passes 4/4.

- [x] R2: Calibration/metric/control products are semantically rebuilt, not merely accepted through self-consistency or an arbitrary authorization digest.
  EVIDENCE: report generation and final envelope validation independently recompute from 20 training plus 20 world-bearing application bundles; coordinated row/execution/report rehash mutations refuse.

- [x] R3: Evaluator control computes a frozen evaluator-dependent statistic on ordinary and permuted label joins and reports its descriptive difference without prerequiring zero.
  EVIDENCE: v5 freezes `absolute-change-in-cohort-labeled-proposition-brier-loss-v1`; tests independently recompute both joined-population losses and accept their exact absolute difference rather than requiring zero.

- [x] R4: Coordinated report/control rehash and no-op/join mutations refuse while ordinary development reports remain deterministic and nonproduction.
  EVIDENCE: exhaustive `successor_runner_contract` passes 4/4 in optimized mode (146.12 s), including full 40-cell recomputation, control-statistic mutation, joined-hash mutation, report rehash refusal and deterministic descriptive disposition.
