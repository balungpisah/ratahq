# Gates: standing gameplay candidate integration repair

Scope: Replace synthetic fixture claims with actual candidate/comparator executions, correct invalid requirement semantics, and preserve fail-closed authority.

- [x] GR1: The report distinguishes candidate evaluation, conformance, decision-rule, and fail-closed fixtures and never calls fixture completion behavioral proof.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test gameplay_contract report_taxonomy_is_explicit_and_honest -- --exact
  EXPECT: /test result: ok/
  EVIDENCE: exact test passed in the focused gameplay aggregate.

- [x] GR2: Every candidate-development scenario is bound to an actual `ContextualTypedLipschiTrust-Exp-1` oracle artifact and all seven comparator outputs from the same world; fixture measures are not represented as candidate measures.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test gameplay_contract candidate_scenarios_are_oracle_and_comparator_bound -- --exact
  EXPECT: /test result: ok/
  EVIDENCE: exact test passed; all 22 scenarios bind 45 matched executions and every execution binds seven unique comparator methods.

- [x] GR3: Unsupported policy constants, backwards robustness comparisons, confounded controls, arbitrary successor equality, and expected empty-denominator unavailability are removed or reclassified.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test gameplay_contract corrected_requirements_are_load_bearing -- --exact
  EXPECT: /test result: ok/
  EVIDENCE: corrected-requirements and forged-report tests passed; SP-22 N/A changes the honest fixture census to 13 pass / 7 fail / 2 unavailable.

- [x] GR4: The selected layered algorithm preserves explicit control capacities, expiry, captured-anchor abstention boundary, fixed-window instability fencing, feedback epoch separation, and cohort-specific baseline comparison.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test gameplay_candidate_contract
  EXPECT: /test result: ok/
  EVIDENCE: `gameplay_candidate_contract` passed 4/4.

- [x] GR5: Thresholds are labeled source-frozen development diagnostics; no retrospective fixture is represented as prospective preregistration or held-out evidence.
  CHECK: rg -n 'source-frozen-development-diagnostic' experiments/standing-propagation-oracle/src/gameplay.rs experiments/standing-propagation-oracle/README.md
  EXPECT: /source-frozen-development-diagnostic/
  EVIDENCE: v4 report and README both label thresholds `source-frozen-development-diagnostic` and record zero prospective/held-out evidence.

- [x] GR6: Determinism, forged-report rejection, lint, focused gameplay checks, full oracle replay, and an independent adversarial review all pass with zero unresolved Blockers or Majors.
  CHECK: bash scripts/test_standing_gameplay.sh
  EXPECT: /ALL_STANDING_GAMEPLAY_GATES_OK/
  EVIDENCE: focused aggregate emitted `ALL_STANDING_GAMEPLAY_GATES_OK`; deterministic report digest is `43586fec5ae36f62d0f1030bb1cf6313cab4325c6059f533ebae23224c67040b`; independent re-review found 0 Blockers, 0 Majors, 0 Minors.

- [x] GR7: Production authorization remains false and direct evidence/no propagation remains the fallback for every failed, unavailable, or externally unidentifiable requirement.
  CHECK: cargo run --quiet --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --bin standing-simulate | python3 scripts/check_standing_gameplay_report.py -
  EXPECT: /PRODUCTION_AUTHORIZED: false/
  EVIDENCE: canonical checker emitted `PRODUCTION_AUTHORIZED: false`; failed and unavailable fixtures retain direct evidence/no propagation.
