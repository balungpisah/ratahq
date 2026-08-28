# Standing successor v6 publication and audit gates

- [ ] P1: Local staging/publication uses descriptor-relative no-follow operations on every supported platform with one unambiguous recoverable commit point.
  EVIDENCE: pending

- [ ] P2: Wall-clock and monotonic lease validity are rechecked immediately before publication; custodian commit is idempotently recoverable after ambiguous transport failure.
  EVIDENCE: pending

- [ ] P3: The final envelope embeds approval, claim and commit receipts, review identity, complete lineage and an independently authenticated digest.
  EVIDENCE: pending

- [ ] P4: A bounded read-only offline verifier can deserialize and exactly recompute the saved artifact without seed derivation or any execution capability.
  EVIDENCE: pending

- [ ] P5: No public unbounded v6 deserialization surface exists; cap+1 strings/collections refuse during decoding before material allocation.
  EVIDENCE: pending
