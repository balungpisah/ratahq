# Standing comparator readiness integration gates

- [x] I1: Research, comparator, world, candidate-adapter and successor-preregistration leaf contracts agree and are complete.
  EVIDENCE: The aggregate gate checker reports all 29 leaf gates met; the shared schemas, exact formula pins and canonical method order are contract-tested.

- [x] I2: The successor preregistration is bound to an exact pre-result commit and no successor report exists.
  EVIDENCE: Commit `89658b3797c4587da0fc0e6294c0e92ecfff7ab2` reproduces the current fixture bytes and raw/canonical digests; the repository scan finds no pilot-v2 report identity or artifact.

- [x] I3: The focused executable aggregate passes without executing a preregistered successor held-out cell.
  EVIDENCE: `scripts/test_standing_comparator_readiness.sh` validates contracts, hashes, quarantine, OKF and diff hygiene. Its only preregistration operations parse, validate and hash; no result runner exists.

- [x] I4: OKF consumers state readiness without claiming algorithm discovery, empirical success, independent approval or production authorization.
  EVIDENCE: The readiness card, offline-oracle consumer, pilot-1 evidence, index and log preserve the rejected predecessor and pre-result boundary; OKF lint and index coverage pass.

- [x] I5: The complete historical standing-propagation aggregate passes unchanged.
  EVIDENCE: `bash scripts/test_standing_propagation_decision.sh` completes with `ALL_STANDING_PROPAGATION_GATES_OK`, recursively preserving the prior reviews, destructive checks, knowledge contracts and architecture integration chain.

- [x] I6: The exact pre-result freeze and readiness-evidence baseline are recorded before final clean-tree closure.
  EVIDENCE: Pre-result freeze `89658b3797c4587da0fc0e6294c0e92ecfff7ab2` precedes evidence baseline `b290be1539e4bee138703095a7b873a59ab51a60`. The latter records the passing focused and historical aggregates, exact digest binding, no-result scan and bounded OKF consumers; neither contains a successor report.
