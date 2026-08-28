# Standing falsification pilot preregistration gates

- [x] P1: The complete preregistration and implementation are committed before held-out execution.
  EVIDENCE: Exact commit `1abcf18328d352ade6d94e62a4ed211da25aee0e` contains both; the verifier compares current preregistration bytes with `git show` from that commit.

- [x] P2: All 22 scenario IDs, all nine canonical comparators and the 1/10/100/1,000 identity budgets are complete and canonically ordered.
  EVIDENCE: Typed validation and destructive tests reject omission, reordering, duplication or availability changes.

- [x] P3: Every measure fixes its unit, comparison, threshold and hard-rejection status before results.
  EVIDENCE: Four exact measures bind nonincreasing identity gain, zero captured-anchor gain, zero semantic-route violation and zero artifact divergence.

- [x] P4: Seeds are committed and derived by stable domain-separated cell labels.
  EVIDENCE: A 32-byte master seed and its SHA-256 commitment are frozen; each report row records its derived seed without position-based renumbering.

- [x] P5: Missing evidence, ties, pending review and material changes cannot favor propagation.
  EVIDENCE: The frozen rules say reject advancement, prefer no propagation on ties, require all comparators, retain pending review and expire on any method/parameter/generator/outcome/threshold/threat/scope change.
