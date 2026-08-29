# Standing anchor history-assurance experiment gates

- [x] H1: Canonical training and development source worlds validate before use, and assurance receives only explicit synthetic historical records rather than evaluation-world state.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_history_assurance_contract evaluation_only_truth_never_changes_assurance_or_candidate_input && echo ANCHOR_HISTORY_NO_LEAKAGE_OK
  EXPECT: ANCHOR_HISTORY_NO_LEAKAGE_OK
  EVIDENCE: The exact filtered test passes 1/1. Both generated source worlds call `WorldArtifact::validate()` before use; the estimator signature accepts only `&[HistoricalObservation]`, and flipping every evaluation latent/evaluator truth field leaves assurance, candidate manifest bytes and output unchanged.

- [x] H2: Clean history supports exact deterministic candidate propagation, while sparse history and any observed error or ambiguity abstain.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_history_assurance_contract clean_training_history && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_history_assurance_contract sparse_training_history && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_history_assurance_contract observed_training_error_or_ambiguity && echo ANCHOR_HISTORY_ABSTENTION_OK
  EXPECT: ANCHOR_HISTORY_ABSTENTION_OK
  EVIDENCE: All three exact filtered commands pass 1/1. Clean history returns `Supported` and byte-identical deterministic output; an empty record set returns `Unavailable`; a wrong or ambiguous historical prediction returns `Contested`; both non-supported states return no candidate output.

- [x] H3: Clean historical performance does not detect later capture or collusion; both counterexamples remain supported and propagate the unsafe positive result without production authorization.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_history_assurance_contract capture_after_clean_history && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_history_assurance_contract collusive_clean_history && echo ANCHOR_HISTORY_LIMIT_REPRODUCED
  EXPECT: ANCHOR_HISTORY_LIMIT_REPRODUCED
  EVIDENCE: Both exact filtered counterexamples pass 1/1. Post-history capture and reciprocal superficially clean collusion remain `Supported`; the unchanged candidate emits positive orientation while retaining `production_authorized=false`. This is recorded falsification of detection, not successful classification.

- [x] H4: The complete focused experiment and retained candidate/world contracts pass strict formatting and lint checks, with no production source modification.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_history_assurance_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test candidate_world_adapter_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test experiment_world_contract && cargo clippy --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_history_assurance_contract -- -D warnings && cargo fmt --manifest-path experiments/standing-propagation-oracle/Cargo.toml --all -- --check && git diff --check && echo ANCHOR_HISTORY_REGRESSIONS_OK
  EXPECT: ANCHOR_HISTORY_REGRESSIONS_OK
  EVIDENCE: The exact aggregate passes history 6/6, retained adapter 9/9 and experiment-world 5/5; focused locked Clippy with `-D warnings`, crate formatting and `git diff --check` exit zero. The only Rust change is the new integration-test file; no production source is modified.
