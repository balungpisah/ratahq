# Standing successor v5 sealed-authority gates

- [x] A1: Production trust configuration can only originate from the exact frozen v5 policy key, fixture, implementation and approving review evidence; arbitrary caller keys/claims cannot mint a usable session.
  EVIDENCE: `replacement_preregistration_v5::execute_one_descriptive_heldout` is the sole public entry and constructs crate-private `FrozenRunPolicy` from fixture `e04a58b8…`, implementation `b19d47b…`, fixed Ed25519 key and signed review identities. Ten authority contracts include wrong-key and every-identity substitution refusal.

- [x] A2: One stable no-follow ledger identity is sealed into policy; the same authorization cannot be consumed through alternate directories and pathname swaps refuse.
  EVIDENCE: fixture policy binds canonical path digest `0af8e06a…`; the trusted config owns the opened directory handle and rechecks its namespace/device/inode. Replay race, alternate ledger, symlink and path-replacement contracts pass.

- [x] A3: Authorization parsing is bounded before serde, and the owning session retains key/policy/review/seed/nonce/expiry identities with system-time checks through finalization.
  EVIDENCE: authorization loading is no-follow and capped at 64 KiB before strict serde; `ActiveHeldOutSession` retains all identities and rechecks system-time liveness at world, execution, analysis and envelope validation seams.

- [x] A4: The session is consumed into exactly one final envelope and cannot be cloned, serialized, replayed or reused after expiry.
  EVIDENCE: `ConsumedHeldOutPermit::enter(self, FnOnce)` creates a scoped noncloneable/nonserde session; the owning transaction emits one canonical world-bearing envelope through no-clobber atomic persistence. Replay/concurrency/time tests and warnings-as-errors compile pass.
