# Gates: complete sealed service-state persistence

Scope: Persist and restore every authoritative owning-service component as one signed, revision-bound state without weakening durable genesis.

- [x] S1: A successful durable command publishes registry, identity, sessions, directory, policy, and client authority as one bound state and installs it only after durable acknowledgement or exact readback.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test consumer_restart_replay complete_service_state_is_atomic_and_durable -- --exact 2>&1 && echo PCV1_S1_OK
  EXPECT: PCV1_S1_OK
  EVIDENCE: exact CHECK passed and emitted `PCV1_S1_OK`; the sixth bound component restores registration, grant, token and burned assertion replay state, then uses the restored token to onboard the exact approved package.

- [x] S2: Restart restores sessions, enrolment, identity, policy, registry, client replay state, and revision; stale, spliced, corrupted, future, and legacy-incomplete composites fail closed or follow an explicit migration disposition.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test consumer_restart_replay restart_revalidates_complete_authority_and_refuses_bad_composites -- --exact 2>&1 && echo PCV1_S2_OK
  EXPECT: PCV1_S2_OK
  EVIDENCE: exact CHECK passed and emitted `PCV1_S2_OK`; stale revision plus spliced and corrupted client-authority bytes refuse under the v3 six-component binding and v2 wire format.

- [x] S3: Refused, cancelled, conflicted, ambiguous and overlapping-writer commands cannot leak partial authority or report a false durable outcome.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test consumer_restart_replay refused_cancelled_and_ambiguous_commands_preserve_one_lineage -- --exact 2>&1 && echo PCV1_S3_OK
  EXPECT: PCV1_S3_OK
  EVIDENCE: `cargo test --locked -p ratahq-service --test consumer_restart_replay refused_cancelled_and_ambiguous_commands_preserve_one_lineage -- --exact` passed; the test covers refusal rollback, poll-then-drop cancellation before write, commit-then-lost-ack exact readback, and exact-state overlapping-writer reconciliation.

- [x] S4: Existing genesis, registry persistence, strict lint and formatting tests remain green.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test genesis_bootstrap --test registry_persistence && cargo clippy --locked -p ratahq-service --all-targets --all-features -- -D warnings && cargo fmt --all -- --check && echo PCV1_S4_OK
  EXPECT: PCV1_S4_OK
  EVIDENCE: exact CHECK passed: 9 genesis tests and 32 registry-persistence tests passed; strict all-target/all-feature clippy and workspace formatting check passed; emitted `PCV1_S4_OK`.
