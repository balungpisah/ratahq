# Standing successor v6 audit review — 5a00ba1

**Verdict: REFUSE. Counts: 3 Blockers, 3 Majors, 1 Minor, 2 Notes.**

1. **Blocker — complete committed envelope is not constructible.** Publication hashes/publishes all bytes before commit evidence exists, while the final audit envelope embeds that evidence and expects it to authenticate only the nested payload (`successor_v6_publication.rs:155-205`, `successor_v6_audit.rs:50-77,148-160,303-320`). Repair: explicit payload commit, proof-bearing envelope assembly, and later descriptor-relative final publication with distinct payload/final identities.
2. **Blocker — provenance rehydration launders seed lineage.** Any serialized held-out world matching fixture/implementation/cell-set receives the approved seed commitment without proof that `match_seed_hex` derives from it (`successor_world.rs:508-543`, `successor_v6_audit.rs:183-205`). Repair: verifiable per-cell derivation evidence or post-commit master-seed reveal and exact rederivation.
3. **Blocker — no frozen authoritative policy or positive complete package exists.** Integration I1-I4 and P4 remain open while policy/lineage are caller-constructed. Repair: freeze exact keys/quorum/lineage/implementation/manifest, produce one legitimate complete replay, map every v5 finding, then re-review.
4. **Major — wall time is stale at both critical checks.** One sample is reused across staging and network commit. Repair: fresh wall time immediately before publication and terminal verification.
5. **Major — P5 overstates before-allocation enforcement.** Audit lexical limits allow 2 MiB strings and 25,000 entries; exact receipt/checkpoint/manifest/census caps run only after serde allocation. Repair: field-aware preflight/bounded visitors or narrow the claim.
6. **Major — cross-platform closure is not independently reproducible.** No digest-pinned image, tracked command, support matrix or attestation is committed. Repair: a deterministic platform recipe and captured/CI result.
7. **Minor — interpretation protection is documentary.** The package authenticates the manifest but does not require a canonical complete disclosure. Repair: validate an all-metric disclosure artifact or narrow the claim to package semantics.

Notes: total-byte bounds/private wrappers remain useful; embedded receipt/checkpoint categories and historical verification are coherent only under a genuinely frozen policy.

Review was read-only. No protected seed/key material, receipts, authorization, nonce, world, result or held-out coordinate was accessed or created.
