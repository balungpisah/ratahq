# Gates: standing synthetic population campaign

Scope: Execute the real candidate and all safe comparators across matched training/development populations without crossing the held-out authorization boundary.

- [x] PC1: Five population families, four replicates, and all non-anchor targets execute in both training and development splits.
  EVIDENCE: canonical census is 20 cells and 3,960 method rows per split; focused contract passed.
- [x] PC2: Candidate and eight baselines share exact world/target populations, with training-only calibration and development-only evaluation.
  EVIDENCE: all nine ordered methods share 440 targets per split; successor-analysis split guards and exact replay validation passed.
- [x] PC3: Reports contain candidate-derived Brier, utility, coverage, calibration, confident-error, and cohort outcomes plus matched safe-baseline deltas.
  EVIDENCE: descriptive conjunction passed; direct-only/Bayesian-direct utility Brier delta is `-3726859/3387510720`.
- [x] PC4: The campaign is deterministic, source-frozen development evidence only, has no held-out capability, and never authorizes production.
  EVIDENCE: pinned digest `670b8b2a64f6ef9c1a750f1942a47c9bac710ccda2d8bd82ba5100c51aa57b7a` matched; held-out/prospective counts are zero and authority flags false.
- [x] PC5: Focused lint/tests and independent adversarial review pass with zero Blockers or Majors.
  EVIDENCE: `ALL_STANDING_POPULATION_CAMPAIGN_GATES_OK`; independent re-review found 0 Blockers, 0 Majors, 0 Minors.
