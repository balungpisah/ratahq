# Standing successor replacement world/lineage gates

- [x] W1: Replacement cell identity and seed derivation separate pair identity from treatment family and bind every coordinate canonically.
  EVIDENCE: `w1_cell_identity_binds_every_coordinate_but_match_seed_excludes_family` passes: pair digest/seed are equal across the two treatments, while cell digests differ and mutations to replicate, preregistration digest, and typed implementation identity all change the canonical cell digest.

- [x] W2: Dense counterfactuals share subjects, truth, utility, cohorts, anchors, missing/correct assignments and all non-treatment topology at exact frozen dimensions.
  EVIDENCE: Four focused W2 tests pass. All five frozen families regenerate and validate at 64 subjects / 128 observations through the same canonical-view API with exact cohort counts `(newcomer,marginalized,dense) = (0,0,0),(8,0,0),(0,8,0),(0,0,8),(0,0,8)`. Each sparse newcomer has one present affirmative anchor edge while every nonnewcomer has at least two incoming observations; all 16 marginalized missing assignments target the affected cohort. The dense pair retains cohort 8, 112 byte-equal common edges, 16 declared treatment edges, and byte-equal 16-missing/96-correct assignment slots.

- [x] W3: Tracked artifacts contain only a seed commitment; runtime seed verification does not log or serialize secret material.
  EVIDENCE: `w3_tracked_plan_only_commits_and_runtime_secret_is_redacted` passes: tracked JSON has only `master_seed_commitment_sha256`; the runtime capability has no `Serialize`/`Clone`, prints only `[REDACTED]`, rejects shape/commitment mismatch without echoing input, and zeroes its bytes on drop.

- [x] W4: Ordinary execution requires full regenerated world validation and exposes one canonical mechanism view/digest.
  EVIDENCE: `w4_canonical_view_requires_validation_and_binds_full_lineage` and the five-family replay pass: construction begins with `WorldArtifact::validate()` for every ordinary family, binds distinct 64-hex spec/world/mechanism digests, exposes 60 sorted nonanchors and the first sorted anchor, and refuses an ordering mutation before view construction.

- [x] W5: Evaluator-only controls use a separate typed permutation shell whose mechanism identity is unchanged and whose transformation is exact.
  EVIDENCE: `w5_evaluator_control_is_exact_separate_and_mechanism_preserving` passes: the typed control shell preserves the ordinary mechanism digest and implements the exact one-position cyclic permutation over all 60 canonical targets, including wraparound.

- [x] W6: Cross-cell/control substitution, tampering and invalid synthetic provenance fail closed.
  EVIDENCE: `w6_cross_cell_control_and_synthetic_tampering_fail_closed` passes for family substitution, ordinary/control substitution, match substitution, synthetic=false, production=true, and evidence mutation. Focused `cargo clippy --test successor_world_contract -- -D warnings` and `cargo test --test successor_world_contract` pass (9 passed, 0 failed); source scan finds generation only for training/development and no held-out coordinate.
