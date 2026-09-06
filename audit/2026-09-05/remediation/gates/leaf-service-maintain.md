# Gates: service maintainability

Scope: PERSIST-10 after behavioral service fixes. Own `engine/ratahq-service/src/service.rs` only (`lib.rs` comments only if needed; no new `pub use`).

- [x] G1: PERSIST-10 regression tests execute (shared fixtures, independently varied authorization dimensions).
  CHECK: export CARGO_TARGET_DIR=/tmp/ratahq-service-maintain-target && python3 audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-10
  EXPECT: REGRESSION_PASSED: PERSIST-10:
  EVIDENCE: test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 32 filtered out; finished in 0.00s | REGRESSION_PASSED: PERSIST-10: 10 executed

- [x] G2: Owned file is rustfmt-clean.
  CHECK: rustfmt --edition 2024 --check engine/ratahq-service/src/service.rs && printf 'FMT_OK\n'
  EXPECT: FMT_OK
  EVIDENCE: FMT_OK

- [x] G3: Existing action/target/role/prohibition tests still execute meaningfully.
  CHECK: export CARGO_TARGET_DIR=/tmp/ratahq-service-maintain-target && cargo test --locked -p ratahq-service --manifest-path engine/Cargo.toml --test owning_service_journey --all-features -- --nocapture --test-threads=1
  EXPECT: 35 passed
  EVIDENCE: owning_service_journey `test result: ok. 35 passed; 0 failed; 0 ignored` including action/target/role/prohibition tests.

- [x] G4: Existing foreign-key/spliced-component/stale-revision tests still execute meaningfully.
  CHECK: export CARGO_TARGET_DIR=/tmp/ratahq-service-maintain-target && cargo test --locked -p ratahq-service --manifest-path engine/Cargo.toml --all-features --test owning_service_journey spliced -- --nocapture --test-threads=1 && cargo test --locked -p ratahq-service --manifest-path engine/Cargo.toml --all-features --test owning_service_journey foreign -- --nocapture --test-threads=1 && cargo test --locked -p ratahq-service --manifest-path engine/Cargo.toml --all-features --test registry_persistence sealed_state -- --nocapture --test-threads=1
  EXPECT: test result: ok.
  EVIDENCE: spliced 2 passed; foreign 1 passed; registry_persistence sealed_state 5 passed (stale/current/unreadable/empty/probe).

- [x] G5: Existing cancellation tests still execute meaningfully.
  CHECK: export CARGO_TARGET_DIR=/tmp/ratahq-service-maintain-target && cargo test --locked -p ratahq-service --manifest-path engine/Cargo.toml --all-features --test consumer_restart_replay refused_cancelled_and_ambiguous -- --nocapture --test-threads=1
  EXPECT: test result: ok.
  EVIDENCE: `refused_cancelled_and_ambiguous_commands_preserve_one_lineage` ok; `test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out`.

- [x] G6: Decision-request construction is a single private builder (no three copied literals).
  CHECK: python3 -c "from pathlib import Path; t=Path('engine/ratahq-service/src/service.rs').read_text(); n=t.count('DecisionRequest {'); print(f'DECISION_REQUEST_LITERALS={n}'); raise SystemExit(0 if n==1 else 1)"
  EXPECT: DECISION_REQUEST_LITERALS=1
  EVIDENCE: DECISION_REQUEST_LITERALS=1

- [x] G7: Composite binding verify/parse lives in one private decoder (install and restore share it).
  CHECK: python3 -c "from pathlib import Path; t=Path('engine/ratahq-service/src/service.rs').read_text(); vm=t.count('verify_message('); vs=t.count('verify_snapshot('); print(f'VERIFY_MESSAGE={vm} VERIFY_SNAPSHOT={vs}'); raise SystemExit(0 if vm==1 and vs==1 else 1)"
  EXPECT: VERIFY_MESSAGE=1 VERIFY_SNAPSHOT=1
  EVIDENCE: VERIFY_MESSAGE=1 VERIFY_SNAPSHOT=1

- [x] G8: New types are private; no wider public mutability and no generic command framework.
  CHECK: python3 -c "from pathlib import Path; t=Path('engine/ratahq-service/src/service.rs').read_text(); pub=t.count('pub struct AuthorizationContext')+t.count('pub struct VerifiedComposite')+t.count('pub fn admit<')+t.count('generic command'); print(f'PUBLIC_NEW_TYPES={pub}'); raise SystemExit(0 if pub==0 else 1)"
  EXPECT: PUBLIC_NEW_TYPES=0
  EVIDENCE: PUBLIC_NEW_TYPES=0

- [x] G9: Freshness comparison and instance-bound custody stay explicit outside the decoder; role minting and registry-role mapping stay at their domain call sites.
  CHECK: python3 -c "from pathlib import Path; t=Path('engine/ratahq-service/src/service.rs').read_text(); assert 'ServiceCustody::establish(config.custody, &config.instance_id)' in t; assert 'if sealed.revision != current_revision' in t; assert 'if sealed.revision != expected_revision' in t; assert 'bootstrap.grant(' in t; assert 'context.registry_role(' in t or 'registry_role_for(' in t; print('FRESHNESS_INSTANCE_ROLE_EXPLICIT')"
  EXPECT: FRESHNESS_INSTANCE_ROLE_EXPLICIT
  EVIDENCE: FRESHNESS_INSTANCE_ROLE_EXPLICIT

- [x] G10: Tests fail when each relevant guard is removed (action, role, prohibition, binding, freshness).
  EVIDENCE: Isolated mutations of service.rs, then `cargo test --lib remediation_persist_10_*`. All eight failed as required: actor-from-principal, role-competence, prohibition-denied-arm, action-mismatch, target-mismatch, composite-binding, restore-freshness, install-expected-revision. File restored; 10 persist_10 tests passed afterwards.

- [x] G11: Historical guarantee commentary beside staging matches checkpoint-restore-before-await (live memory is not left ahead of the store).
  CHECK: python3 -c "from pathlib import Path; t=Path('engine/ratahq-service/src/service.rs').read_text(); assert 'Live memory is therefore back at' in t or 'live memory is therefore back at' in t.lower() or 'reinstalls the checkpoint' in t; assert 'not left ahead of the store' in t or 'not left ahead' in t; print('STAGING_COMMENTARY_CORRECT')"
  EXPECT: STAGING_COMMENTARY_CORRECT
  EVIDENCE: STAGING_COMMENTARY_CORRECT

- [x] G12: Four unlazy passes completed (implement, expert re-read, defect hunt, polish) with no remaining owned-file defect.
  EVIDENCE: Pass1 factored AuthorizationContext/VerifiedComposite and PERSIST-10 tests. Pass2 kept minting/freshness/instance explicit; reused directory verifying key. Pass3 fixed unwrap_err/unused Result/mut; 8/8 guard-removal failures. Pass4 rustfmt FMT_OK; clippy no service.rs hits; DECISION_REQUEST_LITERALS=1 VERIFY_MESSAGE=1 VERIFY_SNAPSHOT=1 PUBLIC_NEW_TYPES=0.
