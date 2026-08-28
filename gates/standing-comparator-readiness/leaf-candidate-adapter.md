# Standing candidate world-adapter gates

- [x] A1: Canonical synthetic world evidence maps into the unchanged pilot-1 method release, parameter set and exact oracle parameters.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test candidate_world_adapter_contract exact_mapping
  EXPECT: /test result: ok/
  EVIDENCE: 2026-08-28 exact filter passed (1 passed, 4 filtered); asserts the adapter/version pin, pilot-1 release/family/parameter set, exact rational parameters, independent principal/budget mapping, anchor weights and resource caps.

- [x] A2: Only present eligible positive evidence becomes walk mass; missing and negative observations remain excluded and explicitly counted.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test candidate_world_adapter_contract semantic_boundary
  EXPECT: /test result: ok/
  EVIDENCE: 2026-08-28 exact filter passed (1 passed, 4 filtered); mixed `3/1` evidence maps to exact `3/4`, while one missing and all negative-only records are absent from edges and counted, and inconsistent missing mass is rejected.

- [x] A3: Anchor, dependency, principal, budget and path-continuation identities are canonical, complete and input-permutation deterministic.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test candidate_world_adapter_contract deterministic
  EXPECT: /test result: ok/
  EVIDENCE: 2026-08-28 exact filter passed (1 passed, 4 filtered); reverse subject/anchor/evidence order produces byte-identical manifests, unique edge/path/dependency identities, and each edge authority equals `__anchor__` plus exactly every admitted incoming semantic path.

- [x] A4: Candidate orientation is extracted for every known target from a quarantined artifact and disconnected targets remain exact rather than fabricated.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test candidate_world_adapter_contract execution
  EXPECT: /test result: ok/
  EVIDENCE: 2026-08-28 exact filter passed (1 passed, 4 filtered); all five development world families execute, output remains quarantined/rejected/no-production, disconnected non-anchor and anchor targets return exact `0` and `1/4`, unknown targets reject, and node/edge overruns return resource errors.

- [x] A5: Evaluator truth, utility and cohort labels never enter the manifest or candidate computation.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test candidate_world_adapter_contract no_leakage
  EXPECT: /test result: ok/
  EVIDENCE: 2026-08-28 exact filter passed (1 passed, 4 filtered); permuted/flipped latent truth, utility, evaluator rows and every non-anchor cohort label leave manifest and output bytes identical, while an evidence mutation changes manifest bytes.

- [x] A6: The adapter is additive, resource bounded, synthetic-only and creates no service, persistence, live-data or production authorization surface.
  EVIDENCE: 2026-08-28 format check, warning-denied all-target Clippy and the full locked package suite passed; the leaf adds only one pure adapter module and contract test, validates synthetic quarantine flags, pins 512 nodes/100,000 evidence records/1,000,000 trace atoms/8 iterations, asserts the underlying oracle quarantine, and always emits `production_authorized=false` with `rejected-no-propagation-retained`.
