# Standing successor protocol-audit gates

- [x] P1: The audit independently recomputes split/family/replicate cell counts, method coverage and derived-control accounting.
  EVIDENCE: Independent read-only recomputation confirms 60 base/20 held-out cells, nine declared methods and 180 nominal held-out method/cell executions, but target-level counts are undefined and zero of four held-out dense pairs share their family-derived seed.

- [x] P2: Every metric is checked for estimand, unit, direction, eligibility, denominator, comparison set and threshold semantics.
  EVIDENCE: All ten metrics were tabulated. The audit found incompatible probability scales, undefined populations/abstention, an unused noncohort control, an undefined confident-error predicate and displayed noninferiority inconsistent with rejecting ties.

- [x] P3: Multiplicity, ties, missing/unknown/invalid values, deterministic repeats and leakage probes are checked for fail-closed advancement.
  EVIDENCE: Conjunctive missing/tie behavior is conservative, but leakage/repeat transformations, canonical byte surfaces and cross-cell lineage are not executable. The public master seed also defeats held-out blindness.

- [x] P4: The audit checks pilot-1 immutability, captured-anchor continuity, no post-result tuning and exact pre-result Git/digest binding.
  EVIDENCE: Pilot 1 bytes and rejection remain exact; v2 raw/canonical hashes and relevant freeze/audit blobs match. Captured-anchor `1/16 > 0` with a zero threshold means the unchanged candidate is already ineligible for advancement.

- [x] P5: Every protocol finding names severity, exact evidence, consequence and whether it blocks held-out execution.
  EVIDENCE: The preserved report gives every consolidated finding exact evidence, consequence, required repair and execution disposition and ends with canonical counts and a rejecting verdict.
