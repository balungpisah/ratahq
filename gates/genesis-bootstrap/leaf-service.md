# Gates: owning-service durable genesis entry point

Historical gate record, superseded by the 2026-09-06 single-complete-snapshot rebaseline.
The recorded outcomes below describe the previous schema and are not current verification.

Scope: The owning service privately mints and consumes a plan-bound capability and publishes the
initial management pair only through one durable typed operation.

- [x] GS1: Startup fixes one local approval before the call; the public entry point accepts only the matching checked plan/attempt, keeps the capability private, and returns a receipt carrying the stored original publication revision.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test genesis_bootstrap genesis_commits_exact_plan_and_returns_revision_bound_receipt -- --exact && echo GS1_EXIT_0
  EXPECT: GS1_EXIT_0
  EVIDENCE: exit 0; test result: ok. 1 passed; 0 failed; 8 filtered out

- [x] GS2: Missing local approval, public attempt/complete-plan substitution, and private capability attempt/digest substitution all refuse before publication; a crate-private unit test exercises the otherwise unreachable private mismatch. The `GS2_EXIT_0` sentinel is emitted only after both the public-approval and private-capability probes succeed. Expiry, registry-state, retry, and second-attempt behavior are covered by GS4, GS5, GS6, and GS9 rather than overclaimed here.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test genesis_bootstrap local_genesis_approval_refuses_missing_attempt_and_plan_substitution -- --exact && cargo test --locked -p ratahq-service genesis_capability_and_one_shot_guards_refuse_substitution_and_replay && echo GS2_EXIT_0
  EXPECT: GS2_EXIT_0
  EVIDENCE: exit 0; local approval test: 1 passed, 0 failed, 8 filtered out; private capability unit test: 1 passed, 0 failed, 20 filtered out; `GS2_EXIT_0` emitted. Expiry/malformed/partial/idempotent/different-attempt coverage also passes in the 9-test genesis target and 32-test persistence target recorded by GS6.

- [x] GS3: Every reachable definite write failure, ambiguous acknowledgement/readback, revision mismatch/conflict, and revision exhaustion leaves the staged registry outside publicly readable live state unless commit is positively observed. A commit-then-error plus failed readback returns `PersistenceUnobservable`, hides the live candidate, poisons, and resolves only after restart. Revision exhaustion refuses before put without poisoning. Candidate sealing retains the defensive failure branch, but checked bounded plans plus the current infallible in-process Ed25519 signer make that branch structurally unreachable today; no fake test hook is introduced. Interruption is separately covered by GS7. The `GS3_EXIT_0` sentinel is emitted only after all these probes complete.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test genesis_bootstrap genesis_persistence_failures_never_publish_partial_success -- --exact && echo GS3_EXIT_0
  EXPECT: GS3_EXIT_0
  EVIDENCE: exit 0; test result: ok. 1 passed; 0 failed; 8 filtered out; `GS3_EXIT_0` emitted. Cases include definite absence, blind readback, commit-then-error exact observation, commit-then-error plus failed readback/restart recovery, wrong acknowledged revision, maximum-revision refusal with zero puts/no poison, and competing writer conflict.

- [x] GS4: Restart over committed genesis refuses reopening, retains the exact disposition and stored publication revision (including legacy-empty publication above revision 1), and resolves only the committed initial application under its declared lifecycle/credential rules.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test genesis_bootstrap committed_genesis_is_irreversible_across_restart -- --exact && echo GS4_EXIT_0
  EXPECT: GS4_EXIT_0
  EVIDENCE: exit 0; test result: ok. 1 passed; 0 failed; 8 filtered out. The test starts from a correctly signed pre-genesis empty row at revision 1, publishes genesis at revision 2, advances the row to revision 3, restarts, returns the original revision-2 receipt, and resolves only the planned suspended management application.

- [x] GS5: No public generic bootstrap remains, and the public generic commit path cannot mutate a truly never-attempted registry; only typed genesis can cross that boundary. A restored non-empty legacy registry remains permanently genesis-ineligible but can perform ordinary durable commits before and after restart.
  CHECK: if rg -n "pub async fn bootstrap<|pub fn bootstrap<" engine/ratahq-service/src; then exit 1; fi && cd engine && cargo test --locked -p ratahq-service --test genesis_bootstrap ordinary_commit_cannot_bypass_genesis -- --exact && echo GS5_EXIT_0
  EXPECT: GS5_EXIT_0
  EVIDENCE: exit 0; grep found no public generic bootstrap; test result: ok. 1 passed; 0 failed; 8 filtered out; `GS5_EXIT_0` emitted. The signed legacy-nonempty row refuses genesis, commits from revision 1 to 2, restarts usable without reopening genesis, and commits to revision 3. Post-handoff generic maintenance remains the explicitly documented local-custody residual floor and is not redesigned by this leaf.

- [x] GS6: The complete owning-service target is green and warning-free.
  CHECK: cd engine && cargo test --locked -p ratahq-service && cargo clippy --locked -p ratahq-service --all-targets -- -D warnings && echo GS6_EXIT_0
  EXPECT: GS6_EXIT_0
  EVIDENCE: both commands exit 0. Full test counts: 21 unit + 9 genesis bootstrap + 35 owning-service journey + 32 registry persistence = 97 passed, 0 failed; doc-tests 0 failed. Strict all-target clippy finished successfully with `-D warnings`.

- [x] GS7: Cancelling before commit and after a store-side commit produces no receipt, leaves the live candidate unobservable, poisons the instance, and restart resolves respectively to empty or committed durable state.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test genesis_bootstrap cancelled_genesis_is_settled_only_by_restart -- --exact && echo GS7_EXIT_0
  EXPECT: GS7_EXIT_0
  EVIDENCE: exit 0; test result: ok. 1 passed; 0 failed; 8 filtered out. Both before-store-commit and after-store-commit cancellation poison the live instance; restart respectively observes empty or exact committed state, and committed restart returns the stored receipt.

- [x] GS8: A self-commit followed by stale readback and retry conflict is recognized by exact-byte final readback rather than misclassified as a foreign writer.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test genesis_bootstrap retry_conflict_after_lost_acknowledgement_recovers_own_commit -- --exact && echo GS8_EXIT_0
  EXPECT: GS8_EXIT_0
  EVIDENCE: exit 0; test result: ok. 1 passed; 0 failed; 8 filtered out; two puts prove stale readback reached the retry-conflict path before exact final readback recovered the committed bytes/revision.

- [x] GS9: Before/equal/after plan-expiry and credential-expiry boundaries plus `u64::MAX` are explicit relative to the supplied service time, without claiming a trusted wall clock.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test genesis_bootstrap genesis_time_boundaries_are_explicit -- --exact && echo GS9_EXIT_0
  EXPECT: GS9_EXIT_0
  EVIDENCE: exit 0; test result: ok. 1 passed; 0 failed; 8 filtered out; before/equal/after plan and credential expiry plus `u64::MAX` are asserted.

- [x] GS10: Genesis changes only the registry and its durable disposition; identity, directory, sessions, and policy state remain unchanged and no product authority is created.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test genesis_bootstrap genesis_changes_only_registry_state -- --exact && echo GS10_EXIT_0
  EXPECT: GS10_EXIT_0
  EVIDENCE: exit 0; test result: ok. 1 passed; 0 failed; 8 filtered out; signed non-registry components match the pre-genesis baseline.
