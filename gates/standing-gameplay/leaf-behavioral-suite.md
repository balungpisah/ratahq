# Gates: standing gameplay behavioral suite

> Superseded and reopened 2026-09-01. The checked claims below were based on fixture
> execution, not candidate behavioral evidence. Closure now belongs to
> `gates/standing-gameplay-repair/node-integration.md`; historical evidence is retained
> only as an audit trail.

Scope: Execute all 22 standing-propagation gameplay scenarios against frozen synthetic matched controls with explicit measures, thresholds, harm ceilings, and fail-closed release dispositions.

- [ ] GP1: Every SP-01 through SP-22 scenario has a deterministic executable behavioral fixture, at least one matched control, and no structural-only or unexecuted status.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test gameplay_contract all_scenarios_execute_with_matched_behavioral_evidence -- --exact
  EXPECT: /test result: ok/
  EVIDENCE: `gameplay_contract::all_scenarios_execute_with_matched_behavioral_evidence` passed; canonical census is 22/22.

- [ ] GP2: Every scenario report records exact observed/reference values, units, comparison rules, prospective thresholds, conservative harm ceilings, and a safe disposition.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test gameplay_contract every_measure_is_complete_and_fail_closed -- --exact
  EXPECT: /test result: ok/
  EVIDENCE: `gameplay_contract::every_measure_is_complete_and_fail_closed` passed.

- [ ] GP3: Candidate failures, unknowns, telemetry loss, and safer-baseline wins cannot be averaged away and always retain direct evidence/no propagation.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test gameplay_contract strictest_effect_and_missing_evidence_retain_no_propagation -- --exact
  EXPECT: /test result: ok/
  EVIDENCE: strictest-effect contract passed; canonical census is 11 pass, 8 fail, 3 unavailable with suite advancement rejected.

- [ ] GP4: Canonical reports are byte-deterministic, mutation-tested, quarantined, and make no production or real-population safety claim.
  CHECK: bash scripts/test_standing_gameplay.sh
  EXPECT: /ALL_STANDING_GAMEPLAY_GATES_OK/
  EVIDENCE: `bash scripts/test_standing_gameplay.sh` emitted `ALL_STANDING_GAMEPLAY_GATES_OK`, including forged-obligation and forged-authority refusals.

- [ ] GP5: A separate adversarial review finds no unresolved implementation blocker or major semantic contradiction in the synthetic behavioral suite.
  EVIDENCE: final independent adversarial re-review reported 0 Blockers and 0 Majors and approved closure for synthetic-local completeness.

- [ ] GP6: Real-population validation, affected-party review, and production authorization remain explicit external release gates rather than fabricated local evidence.
  CHECK: cargo run --quiet --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --bin standing-simulate | python3 scripts/check_standing_gameplay_report.py -
  EXPECT: /EXTERNAL_RELEASE_EVIDENCE: pending/ and /PRODUCTION_AUTHORIZED: false/
  EVIDENCE: canonical checker emitted `EXTERNAL_RELEASE_EVIDENCE: pending` and `PRODUCTION_AUTHORIZED: false`.
