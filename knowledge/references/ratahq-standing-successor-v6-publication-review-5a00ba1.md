# Standing successor v6 publication review — 5a00ba1

**Verdict: REFUSE. Counts: 3 Blockers, 3 Majors, 2 Minors, 2 Notes.**

1. **Blocker — no frozen owning v6 path exists.** Generic public lineage/policy constructors, no v6 fixture/binary/transaction, and pending I1-I4 leave target, keys and call order unwired. Repair: immutable fixture/factory plus one claim → compute → payload → commit → final-envelope owner.
2. **Blocker — publication and audit committed digests are incompatible.** The full final envelope cannot exist before its proof, while payload-only bytes are not a parseable envelope. Repair: a typed two-phase protocol.
3. **Blocker — publication can terminally commit arbitrary bytes.** The public function accepts any nonempty bytes and performs no v6 schema, lineage, interpretation or recomputation check before consuming the singleton. Repair: accept only an opaque prepared v6 payload from the owning path.
4. **Major — wall expiry is not freshly sampled.** Repair: injected/system clock readings adjacent to both authority-sensitive operations.
5. **Major — ambiguous commit recovery is one-shot and nonresumable.** A second ambiguity drops the noncloneable claim. Repair: typed pending-recovery state or bounded state machine retaining recovery authority until terminal proof or expiry.
6. **Major — a final-looking local file precedes authority.** Refusal/ambiguity leaves it indistinguishable and owner-writable. Repair: keep pre-authority bytes under a staging identity; publish only the verified proof-bearing envelope and require verified open.
7. **Minor — stage pathname replacement can poison the final name.** Post-link verification refuses but leaves a conflicting final inode. Repair: bind the linked inode by descriptor/inode identity and safely remove only the newly linked mismatch.
8. **Minor — P5's before-allocation wording exceeds custody parser evidence.** Custody parsing has strict total byte caps but normal serde field allocation. Repair: field-aware guards or narrower wording.

Notes: descriptor traversal is a meaningful repair; the stage-sync/link/directory-sync ordering is coherent but does not solve external-authority ordering.

Review was read-only. No protected seed/key material, receipts, authorization, nonce, world, result or held-out coordinate was accessed or created.
