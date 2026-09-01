# Leaf gates: preregistration and one-use synthetic held-out campaign

- [x] PH1: An immutable preregistration binds candidate code identity, parameters, confidence policy, thresholds, scenario contract, cell-set digest, seed commitment, and rejection disposition.
  EVIDENCE: commit `676bce2` records canonical preregistration SHA-256 `8e8a8f429785760eca996955edfa4e892169ca67e06baf51f0827715f2b96cd5`, bound to implementation `ab85cd1b5f70baabc60f98d866107a08cbc40d7f`; preflight records `outcome_accessed: false` and the consumption marker absent.
- [x] PH2: Held-out worlds and truth remain inaccessible until a narrow, consumed, exact-lineage capability authorizes the run.
  EVIDENCE: authority, seed commitment, preregistration, and envelope mismatch preflights refuse; the durable marker records `consumed-before-seed-access`. The concealed seed was destroyed after execution and an attempted replay refused on the existing marker.
- [ ] PH3: The approved capability executes exactly once, publishes a deterministic auditable package, and refuses replay, mutation, foreign lineage, and post-result threshold changes.
  EVIDENCE: TERMINAL FAILURE — the marker was consumed exactly once and replay refused, but the frozen runner returned `CampaignFailed` before measurements/package creation. `two-channel-synthetic-heldout-execution-failure.v1.json` binds the marker and confirmed runner/adapter capability mismatch. This preregistration cannot close PH3.
- [ ] PH4: The interpretation applies only preregistered rules and distinguishes synthetic technical advancement from representative or production authorization.
  EVIDENCE: BLOCKED — no measurements reached the immutable interpreter, so no result interpretation exists. The failure artifact correctly keeps technical advancement, representative validity, external pilot, and production false.
- [x] PH5: Post-failure development preserves the public held-out refusal, makes the custody-only capability unforgeable outside the consumed custodian, and proves the complete repaired runner on a public non-evaluation smoke seed.
  EVIDENCE: `candidate_world_adapter_contract::public_adapter_refuses_heldout_labeled_artifacts_before_computation` and `two_channel_synthetic_execution::tests::selected_runner_completes_for_a_public_non_evaluation_smoke_seed` both pass; future campaign errors preserve the underlying cause.
