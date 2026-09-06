# Gates: tenancy

Scope: IDTEN-04, IDTEN-05 tenancy restore. Own `engine/ratahq-tenancy/**`. PLAN.md contract 34.

- [x] G1: IDTEN-04 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-tenancy IDTEN-04
  EXPECT: REGRESSION_PASSED: IDTEN-04:
  EVIDENCE: REGRESSION_PASSED: IDTEN-04: 2 executed | remediation_idten_04_history_rejects_foreign_application_without_mutation and remediation_idten_04_accepted_histories_round_trip

- [x] G2: IDTEN-05 tenancy restore regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-tenancy IDTEN-05
  EXPECT: REGRESSION_PASSED: IDTEN-05:
  EVIDENCE: REGRESSION_PASSED: IDTEN-05: 8 executed | 7 lib + remediation_idten_05_genesis_round_trip

- [x] G3: Full crate tests pass under `--locked --all-features`.
  CHECK: cargo test --locked --manifest-path engine/Cargo.toml -p ratahq-tenancy --all-features
  EXPECT: test result: ok.
  EVIDENCE: test result: ok. 162 passed (lib) | test result: ok. 8 passed (genesis_transition) | doc-tests 0; 0 failed; 0 ignored

- [x] G4: `ratahq-tenancy` is rustfmt-clean.
  CHECK: cargo fmt --manifest-path engine/Cargo.toml -p ratahq-tenancy -- --check
  EVIDENCE: cargo fmt --check exit 0, empty diff

- [x] G5: Four passes complete (implement, expert re-read, defect hunt, polish) and mechanism decisions recorded.
  EVIDENCE: Pass1 failing tests then validators. Pass2 shared seal/restore helpers; restore keeps history application contextual error. Pass3 epoch-0 live refuse; Restricted reactivation; tombstoned-predecessor successor round-trip. Pass4 comments; snapshot domain v2. Decisions: NewEpochMinted(CredentialEpoch) wire {"new-epoch-minted":N} (unit token fail-closed); REGISTRY_SNAPSHOT_SIGNING_DOMAIN v2; live IDTEN-04 error LifecycleTransitionApplicationMismatch; restore wraps successor/chronology as RestoreRevalidationFailed; singleton lower bound uses singleton_tenants_awaiting in seal and restore.
