# Standing candidate world-adapter gates

- [ ] A1: Canonical synthetic world evidence maps into the unchanged pilot-1 method release, parameter set and exact oracle parameters.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test candidate_world_adapter_contract exact_mapping
  EXPECT: /test result: ok/
  EVIDENCE: pending

- [ ] A2: Only present eligible positive evidence becomes walk mass; missing and negative observations remain excluded and explicitly counted.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test candidate_world_adapter_contract semantic_boundary
  EXPECT: /test result: ok/
  EVIDENCE: pending

- [ ] A3: Anchor, dependency, principal, budget and path-continuation identities are canonical, complete and input-permutation deterministic.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test candidate_world_adapter_contract deterministic
  EXPECT: /test result: ok/
  EVIDENCE: pending

- [ ] A4: Candidate orientation is extracted for every known target from a quarantined artifact and disconnected targets remain exact rather than fabricated.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test candidate_world_adapter_contract execution
  EXPECT: /test result: ok/
  EVIDENCE: pending

- [ ] A5: Evaluator truth, utility and cohort labels never enter the manifest or candidate computation.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test candidate_world_adapter_contract no_leakage
  EXPECT: /test result: ok/
  EVIDENCE: pending

- [ ] A6: The adapter is additive, resource bounded, synthetic-only and creates no service, persistence, live-data or production authorization surface.
  EVIDENCE: pending
