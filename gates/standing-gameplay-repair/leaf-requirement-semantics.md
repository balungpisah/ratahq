# Gates: gameplay requirement semantics

- [x] GS1: Hard invariants are separated from development diagnostics and empirical release thresholds.
  EVIDENCE: v4 taxonomy separates 15 candidate-development, 4 lifecycle-conformance, 1 fail-closed, and 2 trace-conformance scenarios; thresholds are source-frozen diagnostics.
- [x] GS2: SP-05 time/cost directions, SP-08 controls, SP-14 sensitivity, and SP-22 empty-denominator semantics are corrected.
  EVIDENCE: corrected-requirements contract passed; SP-22 now records expected empty depth-positive concentration as `not-applicable`.
- [x] GS3: Conformance and deliberate fail-closed fixtures do not enter the candidate pass/fail census.
  EVIDENCE: report taxonomy contract passed; non-candidate scenarios carry no candidate execution.
- [x] GS4: The report explicitly records zero held-out evidence and zero representative-population claims.
  EVIDENCE: canonical report and Python checker require zero held-out evidence, zero prospective thresholds, and `real_population_safety_established=false`.
