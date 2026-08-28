# Standing successor v4 code review — 41e1694

Exact target: `41e1694e588b5201e0d8f297f01be4ffdd65eb8e`

Verdict: **REFUSE — not ready for one descriptive held-out run.**

## Findings

1. **Blocker — frozen trust root bypass.** `TrustedAuthorityConfig::new` publicly accepts an arbitrary verification key and expected claims. The permit retains/checks only fixture, implementation and cell-set digests, so a caller-selected key can mint a downstream-accepted permit. Restrict construction to a v4 policy factory bound to the frozen key and exact review record, and carry that policy identity downstream.
2. **Blocker — signed seed commitment is dropped.** The permit omits the seed commitment; a public `TrackedSeedPlan` can mint a seed capability for any commitment, and held-out generation does not compare it to the authorization. Bind commitment into both types and compare before derivation and report validation.
3. **Blocker — no reviewed end-to-end run boundary.** Public seed verification is independent of a permit and the complete-path test only compiles function pointers. Add one reviewed high-level entry point that owns bounded authorization loading, consumption, then seed opening, exact census, report validation and durable output.
4. **Major — ledger durability is path-raceable.** Directory validation, enumeration, marker creation and directory sync reopen pathnames. Use one no-follow directory handle and descriptor-relative operations.

Verification: target and tracked tree matched; focused authority/bounds/world/analysis/historical suites were green. The reviewer did not access the external seed/private key, instantiate held-out, consume a real nonce, authorize, or produce a result.
