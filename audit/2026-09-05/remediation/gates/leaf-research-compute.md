# Gates: research-compute

Scope: RESEARCH-01..04, RESEARCH-06, RESEARCH-07. Own experiment sources except successor/replacement/two_channel/bounded_artifact/heldout bin. PLAN.md 17, 38. Do not run held-out campaigns. RESEARCH-08: add a short retain-quarantine note in crate docs only if you already own that file; otherwise skip.

- [x] G1: RESEARCH-01 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py research ratahq-standing-propagation-oracle RESEARCH-01
  EXPECT: REGRESSION_PASSED: RESEARCH-01:
  EVIDENCE: test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s | REGRESSION_PASSED: RESEARCH-01: 2 executed

- [x] G2: RESEARCH-02 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py research ratahq-standing-propagation-oracle RESEARCH-02
  EXPECT: REGRESSION_PASSED: RESEARCH-02:
  EVIDENCE: test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s | REGRESSION_PASSED: RESEARCH-02: 2 executed

- [x] G3: RESEARCH-03 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py research ratahq-standing-propagation-oracle RESEARCH-03
  EXPECT: REGRESSION_PASSED: RESEARCH-03:
  EVIDENCE: test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s | REGRESSION_PASSED: RESEARCH-03: 1 executed

- [x] G4: RESEARCH-04 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py research ratahq-standing-propagation-oracle RESEARCH-04
  EXPECT: REGRESSION_PASSED: RESEARCH-04:
  EVIDENCE: test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s | REGRESSION_PASSED: RESEARCH-04: 1 executed

- [x] G5: RESEARCH-03 malformed cardinalities do not panic in release.
  CHECK: cargo test --locked --release -p ratahq-standing-propagation-oracle --manifest-path experiments/standing-propagation-oracle/Cargo.toml remediation_research_03 -- --nocapture --test-threads=1
  EXPECT: test result: ok.
  EVIDENCE: Running tests/trimmed_tail_credit_contract.rs (/tmp/ratahq-research-compute-target/release/deps/trimmed_tail_credit_contract-82df60dddf41100e) | Running tests/two_channel_passport_contract.rs (/tmp/ra

- [x] G6: RESEARCH-04 malformed worlds do not panic in release.
  CHECK: cargo test --locked --release -p ratahq-standing-propagation-oracle --manifest-path experiments/standing-propagation-oracle/Cargo.toml remediation_research_04 -- --nocapture --test-threads=1
  EXPECT: test result: ok.
  EVIDENCE: Running tests/trimmed_tail_credit_contract.rs (/tmp/ratahq-research-compute-target/release/deps/trimmed_tail_credit_contract-82df60dddf41100e) | Running tests/two_channel_passport_contract.rs (/tmp/ra

- [x] G7: rustfmt is clean for the owned crate.
  CHECK: cargo fmt --check --manifest-path experiments/standing-propagation-oracle/Cargo.toml && printf FMT_OK
  EXPECT: FMT_OK
  EVIDENCE: FMT_OK

- [x] G8: all owned remediation_research tests pass together.
  CHECK: cargo test --locked -p ratahq-standing-propagation-oracle --manifest-path experiments/standing-propagation-oracle/Cargo.toml remediation_research -- --nocapture --test-threads=1
  EXPECT: test result: ok.
  EVIDENCE: Running tests/trimmed_tail_credit_contract.rs (/tmp/ratahq-research-compute-target/debug/deps/trimmed_tail_credit_contract-d358f1ffa0adb4ac) | Running tests/two_channel_passport_contract.rs (/tmp/rata

- [x] G9: RESEARCH-07 builders no longer pre-execute discarded candidate runs (or residual is recorded).
  CHECK: python3 -c "from pathlib import Path; root=Path('experiments/standing-propagation-oracle/src/gameplay_scenarios'); hits=[p.name for p in root.glob('*.rs') if p.name!='mod.rs' and ('with_candidate_execution' in p.read_text() or 'development_execution(' in p.read_text())]; print('RESEARCH07_BUILDERS_CLEAN' if not hits else 'RESEARCH07_RESIDUAL '+','.join(hits))"
  EXPECT: RESEARCH07_BUILDERS_CLEAN
  EVIDENCE: RESEARCH07_BUILDERS_CLEAN

- [x] G10: four improvement passes completed; RESEARCH-06/08 residual is explicit.
  EVIDENCE: Pass1 implement 01-04+07 (is_encodable, grouped budget identity, cardinality, typed world errors, strip discarded builders). Pass2 expert: residual_bound can exceed 64 digits even when inputs are encodable so at-boundary execute may refuse; group identity is (kind, key, epoch) and does not require budget_key==group_key; SP-04 stays a triple. Pass3 defects: permutation borrow, missing WorldArtifactError parens, restored missing remediation_research_* tests, at-boundary execute residual. Pass4 fmt plus unused helper removal. RESEARCH-06 residual: v1 population_campaign world_spec still family-seeds team/ring so frozen campaign bytes stay unpaired; WorldSpec::matched_dense_pair remains the prospective shared-generation API. RESEARCH-08 retain-quarantine note is in gameplay.rs module docs; advancement_authorized stays false.
