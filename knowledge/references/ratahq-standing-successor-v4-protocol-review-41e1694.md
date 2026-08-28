# Standing successor v4 protocol review — 41e1694

Exact target: `41e1694e588b5201e0d8f297f01be4ffdd65eb8e`

Verdict: **REFUSE — not ready for one descriptive held-out run.**

## Findings

1. **Blocker — authorization key is not rooted into permit issuance.** Generic public trusted-config construction can choose the key, target and report. The frozen fixture key never becomes a sealed authority context. Remove generic production construction and derive the context from exact frozen/reviewed inputs.
2. **Blocker — consume-before-seed is convention, not an executable transaction.** Seed verification is public without a permit and no v4 binary sequences bounded authorization, durable consumption, seed opening, 20-cell generation, recomputation and durable output. Implement one narrow owning run path.
3. **Major — evaluator-label control is tautological.** Controlled method outputs are cloned from ordinary outputs; joined evaluator rows are only hashed, and divergence compares deliberately identical output hashes. Compute and report a preregistered evaluator-dependent statistic over both joined populations without requiring its result to be zero.
4. **Major — authorization-size cap is bypassed.** `SignedAuthorization::from_json` uses unbounded `serde_json::from_slice`. Route the only parser through the 64-KiB bounded artifact loader.

Positive checks: exact fixture/hash/key/cell set, canonical census, dense common population with unavailable `1/2`, training-only calibration, recomputation APIs and descriptive disposition were coherent. Focused v4 tests and Clippy passed. The reviewer did not access secrets, instantiate held-out, consume a real nonce, authorize, or produce results.
