# Standing successor v6 publication and audit gates

- [ ] P1: Local staging/publication uses descriptor-relative no-follow operations on every supported platform with one unambiguous recoverable commit point.
  EVIDENCE: traversal and macOS/Linux tests are real, but V6R-MAJ-01/MIN-01 show cleanup can report failure after durable link and a stage replacement can poison the final name; the Linux run also lacks a tracked digest-pinned recipe.

- [ ] P2: Wall-clock and monotonic lease validity are rechecked immediately before publication; custodian commit is idempotently recoverable after ambiguous transport failure.
  EVIDENCE: V6R-MAJ-02/03 show one pre-staging wall timestamp is reused after I/O/network work and only one recovery attempt exists; a second ambiguity drops the recovery capability.

- [ ] P3: The final envelope embeds approval, claim and commit receipts, review identity, complete lineage and an independently authenticated digest.
  EVIDENCE: fields exist, but V6R-BLK-03 proves no producer can commit the nested payload digest and then construct/publish the proof-bearing final bytes under the current one-byte-string publication API.

- [ ] P4: A bounded read-only offline verifier can deserialize and exactly recompute the saved artifact without seed derivation or any execution capability.
  EVIDENCE: implementation now rehydrates committed provenance and shares the fully replayed report core without accepting or deriving a seed; positive complete-envelope conformance remains pending because no held-out coordinate or external custody receipt is authorized.

- [ ] P5: No public unbounded v6 deserialization surface exists; cap+1 strings/collections refuse during decoding before material allocation.
  EVIDENCE: total bounds/private wrappers hold, but V6R-MAJ-05 shows exact 64 KiB receipt/checkpoint and 20-cell census caps are checked after serde allocation under looser lexical limits.
