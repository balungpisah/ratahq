# Standing successor v6 interpretation gates

- [x] M1: A frozen manifest enumerates every reported output, population, denominator, pooling and primary/diagnostic/historical role.
  EVIDENCE: `cargo test --test successor_v6_interpretation_contract -- --nocapture` passes 5/5; all ten metric entries map to real report outputs and carry explicit population, denominator, pooling and role.

- [x] M2: The manifest prohibits significance, multiplicity selection, ranking, causal-leakage, fairness, external-validity and production claims.
  EVIDENCE: `narrative_boundary_is_exhaustive_and_preserves_narrow_control_semantics` passes all nine frozen prohibited-claim families; exact canonical bytes/digest are mutation-tested.

- [x] M3: Evaluator control is named only as a selected-population perturbation diagnostic and dense/calibration/abstention semantics remain unchanged.
  EVIDENCE: the frozen manifest binds evaluator control to selected-population perturbation only and explicitly retains training-only calibration, neutral 1/2 full-population mapping, separate coverage, and exact matched dense populations; 5/5 interpretation contracts pass.
