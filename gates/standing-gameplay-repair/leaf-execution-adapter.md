# Gates: gameplay candidate execution adapter

- [x] GA1: One canonical synthetic gameplay world produces both an exact candidate artifact and all mandatory comparator outputs without evaluator leakage.
  EVIDENCE: `gameplay_candidate_contract::one_world_executes_candidate_and_all_comparators` passed; all seven comparator outputs are production-disabled.
- [x] GA2: Candidate/comparator provenance includes canonical input and artifact digests and is invariant under input order.
  EVIDENCE: order-invariance contract passed; Rust and Python recompute comparator-output digests and forged-output checks refuse mismatch.
- [x] GA3: Known common control shares one capacity; unknown mandatory control refuses rather than becoming independent.
  EVIDENCE: `gameplay_candidate_contract::common_control_shares_capacity_and_unknown_control_refuses` passed.
- [x] GA4: Expired evidence cannot create candidate mass, and exposure-created evidence cannot re-enter the same epoch.
  EVIDENCE: assurance/expiry/epoch contract passed; SP-09 excludes exactly one admitted same-epoch dependency and retains an executed artifact.
