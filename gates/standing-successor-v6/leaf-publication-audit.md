# Standing successor v6 publication and audit gates

- [x] P1: Local staging/publication uses descriptor-relative no-follow operations on every supported platform with one unambiguous recoverable commit point.
  EVIDENCE: cleanup after the durable link is best-effort; every new stage has an exclusive per-process name and the final hard link must match the still-open staged device/inode before byte verification and directory fsync. Same-byte stage replacement is mutation-tested. The exact 4/4 contract passes natively and under `scripts/test_standing_successor_v6_publication_linux.sh` pinned to Linux/arm64 and an exact image digest.

- [ ] P2: Wall-clock and monotonic lease validity are rechecked immediately before publication; custodian commit is idempotently recoverable after ambiguous transport failure.
  EVIDENCE: external commit now samples fresh wall time before the request and again after the response, while monotonic expiry remains live; repeated ambiguity returns the same typed `PendingCommit` recovery capability. The gate remains open until the missing owning prepared-payload path permits positive end-to-end conformance of both branches.

- [ ] P3: The final envelope embeds approval, claim and commit receipts, review identity, complete lineage and an independently authenticated digest.
  EVIDENCE: the generic arbitrary-byte API is removed and the type flow is now prepared scientific payload → external payload-digest commit → verified proof-bearing envelope → local replica. P3 remains open because the frozen owning v6 path that alone can construct `PreparedV6AuditPayload` does not yet exist.

- [ ] P4: A bounded read-only offline verifier can deserialize and exactly recompute the saved artifact without seed derivation or any execution capability.
  EVIDENCE: implementation now rehydrates committed provenance and shares the fully replayed report core without accepting or deriving a seed; positive complete-envelope conformance remains pending because no held-out coordinate or external custody receipt is authorized.

- [x] P5: No public unbounded v6 deserialization surface exists; cap+1 strings/collections refuse during decoding before material allocation.
  EVIDENCE: allocation-bounded lexical preflights now enforce custody nesting/string/container limits and audit field-specific 64 KiB receipt/checkpoint, 32 KiB interpretation, and exact 20+20 census limits before serde. Cap+1 and census mutation tests pass; strict all-target clippy passes.
