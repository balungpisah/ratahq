# Standing falsification pilot evidence gates

- [x] I1: The preregistration, frozen Git commit, report and canonical digests form one reproducible evidence chain.
  CHECK: bash scripts/test_standing_falsification_pilot.sh
  EVIDENCE: The aggregate verifies Git bytes, preregistration SHA, repeated execution, exact report bytes and report SHA.

- [x] I2: Every unavailable mandatory comparator is explicit and advancement-blocking.
  EVIDENCE: Seven named comparators remain in the report and are never treated as not-applicable or favorable missingness.

- [x] I3: The exact conjunctive disposition is rejection with no propagation retained.
  EVIDENCE: One hard failure, seven unavailable comparators and pending independent review yield `rejected-no-propagation-retained`.

- [x] I4: OKF/index evidence and focused oracle/pilot gates pass without empirical overclaim.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage && bash scripts/test_standing_falsification_pilot.sh
  EVIDENCE: OKF/index coverage is complete and the focused aggregate ends with `ALL_STANDING_FALSIFICATION_PILOT_GATES_OK`.

- [x] I5: Historical gates pass and the exact report/evidence closure is committed from a clean tree.
  CHECK: bash scripts/test_standing_propagation_decision.sh && git status --porcelain=v1
  EVIDENCE: Historical replay ends with `ALL_STANDING_PROPAGATION_GATES_OK`; exact result baseline `827f47525ab8f7cfda03e9c5dd24831c25b1afc3` binds the preserved report and evidence before this clean-tree closure.
