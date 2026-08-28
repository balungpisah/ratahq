# Standing successor replacement runner/report gates

- [x] E1: One typed method enum executes NoPropagation, seven comparators and the unchanged candidate over the same canonical unit.
  EVIDENCE: `successor_runner_contract::one_common_path_covers_nine_methods_and_sixty_targets` proves the single `SuccessorMethod::ALL` path emits 9 methods for each of 60 canonical targets (540 rows), keeps ZeroStart as exact supported zero, and leaves both nonpropagating methods unsupported. Candidate execution passes the validated v3 mechanism through the existing adapter once per cell; runtime guards and tests pin Pilot-1 release/parameter set, restart `1/2`, decay `1`, depth `2`, budgets and 8 iterations. Focused result: 3/3 pass in 33.06s.

- [x] E2: Every method row binds full experiment/cell/world/target/focal/control lineage and canonical artifact bytes.
  EVIDENCE: every `BoundMethodRow` binds replacement digest, implementation identity, comparator policy plus 65,536 cap, cell/spec/world/mechanism hashes, split/family/replicate/match/control, target/focal, truth/cohort join, canonical output hash and canonical row hash. Public validation rejects duplicate target/method rows, cross-cell row swaps, altered hashes and unknown JSON fields; focused mutation assertions pass.

- [x] E3: Runner fits calibration only from training rows, evaluates development/held-out without refit and computes every typed metric exactly.
  EVIDENCE: `analyze_successor` has separate training/application arguments, calls `fit_training_calibration` only on rows proven Training, then calls the no-refit `apply_frozen_calibration` only on nontraining rows. The Training/Development contract test produces all 9 calibration tables and method metrics, typed cohort metrics, matched dense candidate differential and 10 ordered metric states. Undefined confident-error denominators are preserved as typed failures rather than imputed.

- [x] E4: Exact traversal and total-work ceilings fail closed; frozen-dimension development benchmarks remain within bounds.
  EVIDENCE: rows bind `standing-comparator-execution-policy-v1` and `MAX_PATH_EXPANSIONS=65,536`; PPR is fixed at restart `1/2` for 16 iterations and path depth at 3. Per-cell limits are 540 rows/480 executable method-targets, with 60 cells/32,400 rows total. `benchmark_development_cell` refuses non-Development or non-64/128 dimensions and measured `(540, 480)` on the frozen Development cell.

- [x] E5: Strict report schema records all failures/missingness and always emits descriptive-only, rejected/no-propagation-retained, production-false authority.
  EVIDENCE: strict deny-unknown-fields report types contain all 9 calibration identities/metrics, cohort metrics, dense candidate differential, frozen captured-anchor continuity `1/16`, typed evaluator/repeat divergences, all 10 metric states and exact cell artifact hashes. Successful report test proves both divergences are exact zero, disposition is `descriptive-only`, candidate remains `rejected-no-propagation-retained`, and advancement/production are both false.

- [x] E6: Tests exercise training/development only; source and artifact scans prove no successor held-out coordinate or result was executed.
  EVIDENCE: `rg -n 'HeldOut|held-out|heldout' experiments/standing-propagation-oracle/tests/successor_runner_contract.rs` returns no matches; tests instantiate only `SplitIdentity::Training` and `SplitIdentity::Development` and write no result artifact. Full crate aggregate passes (72 tests: 1 unit + 71 integration; 0 failures), focused 3/3 passes, `cargo fmt --check` passes, and `cargo clippy --all-targets -- -D warnings` passes.
