# Standing successor v5 sealed-authority gates

- [ ] A1: Production trust configuration can only originate from the exact frozen v5 policy key, fixture, implementation and approving review evidence; arbitrary caller keys/claims cannot mint a usable session.
  EVIDENCE: REFUSED by V5R-BLK-01: review target/report trust values are copied from the authorization being verified rather than an independently frozen approving policy.

- [ ] A2: One stable no-follow ledger identity is sealed into policy; the same authorization cannot be consumed through alternate directories and pathname swaps refuse.
  EVIDENCE: REFUSED by V5R-BLK-02/03 and V5R-MAJ-02: one-use is only per nonce, same-path ledger recreation resets replay state, and macOS child mutation is pathname-relative.

- [ ] A3: Authorization parsing is bounded before serde, and the owning session retains key/policy/review/seed/nonce/expiry identities with system-time checks through finalization.
  EVIDENCE: authorization parsing is bounded, but V5R-MAJ-01 proves expiry is not rechecked at publication and V5R-MIN-01 retains wall-clock rollback risk.

- [ ] A4: The session is consumed into exactly one final envelope and cannot be cloned, serialized, replayed or reused after expiry.
  EVIDENCE: process-local session typing survives, but V5R-BLK-02/03, V5R-MAJ-03/04 show campaign reuse, rollback, ambiguous publication and unauditable persistence remain.
