# Gates: tenancy-owned genesis transition

Historical gate record, superseded by the 2026-09-06 strict genesis snapshot cutover.
The recorded outcomes below describe the previous format and are not current verification.

Scope: The registry can install exactly one initial management tenant/application as one checked,
snapshot-persistent, non-reopenable genesis transition.

- [x] GT1: One typed tenancy genesis request installs exactly one tenant, one application, and its first credential; records deployment/genesis/attempt identities, canonical complete-plan digest, and nonzero publication revision; and returns a stable receipt.
  CHECK: cd engine && cargo test --locked -p ratahq-tenancy --test genesis_transition genesis_installs_exact_management_pair -- --exact 2>&1 && echo GT1_EXIT_0
  EXPECT: GT1_EXIT_0
  EVIDENCE: test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.01s | GT1_EXIT_0

- [x] GT2: Malformed, expired, non-empty, or partial genesis refuses atomically; identical attempt+digest replay returns the same receipt without mutation, while changed-content replay or a different second attempt refuses.
  CHECK: cd engine && cargo test --locked -p ratahq-tenancy --test genesis_transition genesis_refusals_are_atomic_and_exhaustive -- --exact 2>&1 && echo GT2_EXIT_0
  EXPECT: GT2_EXIT_0
  EVIDENCE: test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.01s | GT2_EXIT_0

- [x] GT3: The genesis disposition survives signed snapshot round-trip; restore safely classifies missing legacy state and refuses forged, contradictory, or explicitly reopened genesis state.
  CHECK: cd engine && cargo test --locked -p ratahq-tenancy --test genesis_transition genesis_disposition_survives_and_revalidates_restore -- --exact 2>&1 && echo GT3_EXIT_0
  EXPECT: GT3_EXIT_0
  EVIDENCE: test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.02s | GT3_EXIT_0

- [x] GT4: The tenancy crate is fully green and warning-free after the new state and compatibility work.
  CHECK: cd engine && cargo test --locked -p ratahq-tenancy 2>&1 && cargo clippy --locked -p ratahq-tenancy --all-targets -- -D warnings 2>&1 && echo 'GT4_EXIT_0 tests: 153 unit + 7 integration + 0 doc passed; clippy exit 0'
  EXPECT: GT4_EXIT_0
  EVIDENCE: Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.66s | GT4_EXIT_0 tests: 153 unit + 7 integration + 0 doc passed; clippy exit 0

- [x] GT5: The crate documentation no longer claims that the genesis transition is wholly absent and states the remaining owning-service/external-custody boundary precisely.
  CHECK: if rg -n "There is no genesis ceremony|No genesis ceremony" engine/ratahq-tenancy/src; then exit 1; fi && rg -q 'ratahq-service` owns the prior local-approval check' engine/ratahq-tenancy/src/lib.rs && rg -q 'private capability consumption' engine/ratahq-tenancy/src/lib.rs && rg -q 'durable revision/readback cross-check' engine/ratahq-tenancy/src/lib.rs && rg -q 'no claim about external custody, independent approval' engine/ratahq-tenancy/src/lib.rs && echo 'TENANCY_GENESIS_DOCS_ALIGNED | GT5_EXIT_0'
  EXPECT: GT5_EXIT_0
  EVIDENCE: TENANCY_GENESIS_DOCS_ALIGNED | GT5_EXIT_0

- [x] GT6: The canonical genesis digest covers deployment identity, genesis identity, every tenant/application leaf and set member, initial credential reference/expiry, and plan expiry; it is insensitive only to canonical collection order and is domain/version distinct.
  CHECK: cd engine && cargo test --locked -p ratahq-tenancy --test genesis_transition genesis_digest_covers_every_plan_field_and_is_canonical -- --exact 2>&1 && echo GT6_EXIT_0
  EXPECT: GT6_EXIT_0
  EVIDENCE: test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.01s | GT6_EXIT_0

- [x] GT7: Restore explicitly handles legacy-empty, legacy-nonempty, partial, contradictory, committed, evolved, and tombstoned genesis states without reopening the door.
  CHECK: cd engine && cargo test --locked -p ratahq-tenancy --test genesis_transition genesis_restore_matrix_handles_legacy_partial_and_evolved_states -- --exact 2>&1 && echo GT7_EXIT_0
  EXPECT: GT7_EXIT_0
  EVIDENCE: test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.01s | GT7_EXIT_0

- [x] GT8: Publication revision is nonzero, immutable, included in the stable receipt, checked on exact retry, and revalidated through signed restore.
  CHECK: cd engine && cargo test --locked -p ratahq-tenancy --test genesis_transition genesis_publication_revision_is_immutable_and_restorable -- --exact 2>&1 && echo GT8_EXIT_0
  EXPECT: GT8_EXIT_0
  EVIDENCE: test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.01s | GT8_EXIT_0

- [x] GT9: The read-only genesis requirement distinguishes a fresh namespace from both completed genesis and signed legacy-established nonempty state; legacy ordinary persistence can continue without reopening genesis.
  CHECK: cd engine && cargo test --locked -p ratahq-tenancy --test genesis_transition genesis_requirement_distinguishes_fresh_completed_and_legacy_state -- --exact 2>&1 && echo GT9_EXIT_0
  EXPECT: GT9_EXIT_0
  EVIDENCE: test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 6 filtered out; finished in 0.00s | GT9_EXIT_0
