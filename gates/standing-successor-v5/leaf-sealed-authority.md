# Standing successor v5 sealed-authority gates

- [ ] A1: Production trust configuration can only originate from the exact frozen v5 policy key, fixture, implementation and approving review evidence; arbitrary caller keys/claims cannot mint a usable session.
  EVIDENCE: pending

- [ ] A2: One stable no-follow ledger identity is sealed into policy; the same authorization cannot be consumed through alternate directories and pathname swaps refuse.
  EVIDENCE: pending

- [ ] A3: Authorization parsing is bounded before serde, and the owning session retains key/policy/review/seed/nonce/expiry identities with system-time checks through finalization.
  EVIDENCE: pending

- [ ] A4: The session is consumed into exactly one final envelope and cannot be cloned, serialized, replayed or reused after expiry.
  EVIDENCE: pending
