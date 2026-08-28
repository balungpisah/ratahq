# Standing oracle executable-boundary gates

- [x] B1: The executable accepts only synthetic Internal-experiment manifests and refuses Common, recipient-relative and lawful replay.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml refuses_person_facing_replay_and_ineligible_inputs
  EVIDENCE: Contract tests exercise all three refusals; every successful artifact is quarantined and production-authorized false.

- [x] B2: The experiment remains isolated from service, persistence, worker and deployment surfaces.
  CHECK: bash scripts/test_standing_propagation_oracle.sh
  EVIDENCE: The aggregate scans Cargo/source/tests for Axum, Tokio, SQLx, PostgreSQL, HTTP router and listener surfaces and finds none.

- [x] B3: Exact snapshot, method release, method family, parameter set and scenario identities are mandatory.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml
  EVIDENCE: Validation rejects empty pins, wrong schema/method family, duplicates and incomplete typed fields before graph construction.

- [x] B4: Control equality is explicit and unknown control fails closed without topology or alias inference.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml
  EVIDENCE: Typed dispositions cover independent, common, contested and opaque authority; unknown/unavailable refuses and principal budget splitting is mutation-tested.

- [x] B5: Resource ceilings and malformed rational/eligibility/path inputs refuse rather than defaulting.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml
  EVIDENCE: Node/edge/trace ceilings, rational bounds, anchor caps, dependency classes, positive-only eligibility and path-continuation authority are checked explicitly.
