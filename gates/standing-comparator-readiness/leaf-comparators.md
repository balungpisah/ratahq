# Standing comparator implementation gates

- [x] C1: Canonical typed input/output validation rejects duplicates, unknown nodes, invalid probabilities, negative evidence and incompatible method parameters.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test comparator_contract validation
  EXPECT: /test result: ok/
  EVIDENCE: 2026-08-28 check passed (1 passed). `validation_rejects_malformed_contract_inputs` covers duplicate nodes, unknown observation endpoints, negative exact evidence, evidence-bearing missing payloads, conflicting dependency reuse, incompatible parameters, zero restart probability and zero path depth; it also rejects cap+1 node, observation, PPR-iteration and path-depth inputs (`10,000`, `100,000`, `64`, `8` frozen maxima). Implementation validates anchor identity/weights and schemas before execution.

- [x] C2: `ZeroStart`, `DirectEvidenceOnly`, `BayesianDirect` and `NoPropagationEvidenceSummary` execute exact nonpropagating semantics with explicit uncertainty.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test comparator_contract nonpropagating
  EXPECT: /test result: ok/
  EVIDENCE: 2026-08-28 check passed (1 passed). The exact `p=3,n=1` characterization verifies `None/1`, `3/4` with `u=1/5`, fixed-prior `2/3` with `u=1/3`, summary-only `None` with `u=1/5`, canonical totals, and zero-evidence Bayesian abstention.

- [x] C3: `SimpleEligibleAggregate`, `PlainPPR-EigenTrust` and `BoundedDepthPath` execute exact, dependency-aware synthetic-only semantics.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test comparator_contract graph_baselines
  EXPECT: /test result: ok/
  EVIDENCE: 2026-08-28 check passed (1 passed). Exact examples verify arithmetic-mean aggregate `3/4`, one-step rational PPR `1/2`, and best path `(1/2)*(3/4)=3/8` with selected nodes/dependencies, selected evidence totals and `u=1/7`.

- [x] C4: Every canonical comparator is deterministic under input permutation and emits an ordered quarantined artifact with `production_authorized=false`.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test comparator_contract deterministic
  EXPECT: /test result: ok/
  EVIDENCE: 2026-08-28 check passed (1 passed). `run_all` emits the frozen seven-method order; reversing suite inputs, nodes and observations preserves byte-identical JSON. It refuses suites whose canonical target or evidence differs across comparators, so outputs cannot compare different worlds. Every output asserts the output/method schemas, quarantine publication state and `production_authorized=false`.

- [x] C5: Identity-copy, duplicate-dependency, captured-anchor, disconnected, zero-evidence and semantic-ineligible defects are adversarially tested.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test comparator_contract adversarial
  EXPECT: /test result: ok/
  EVIDENCE: 2026-08-28 check passed (1 passed). The adversarial test covers byte-identical copied dependency collapse, explicit missingness, ineligible exclusion, captured-anchor behavior in both PPR and the path length floor, disconnected reciprocal cycles, zero-quality edges, and empty dependency traces on abstention; conflicting identity-copy payloads are rejected by C1.

- [x] C6: The comparator module adds no service, persistence, live-data or production authorization surface and leaves pilot-1 bytes/results unchanged.
  EVIDENCE: 2026-08-28 warning-denied `cargo clippy --locked --all-targets` passed and the complete locked crate suite passed (30 tests, including both frozen pilot report checks). A scoped surface search found no network/service/database/file access or production authorization, and `git diff --exit-code` confirmed no changes to pilot source, tests or fixtures.
