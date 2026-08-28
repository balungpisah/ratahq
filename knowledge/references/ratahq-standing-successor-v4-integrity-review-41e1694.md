# Standing successor v4 integrity review — 41e1694

Exact target: `41e1694e588b5201e0d8f297f01be4ffdd65eb8e`

Verdict: **REFUSE — not ready for one descriptive held-out run.**

Counts: **4 Blocker, 3 Major, 1 Note.**

## Findings

1. **Blocker — caller-selectable trust root.** A caller can self-sign against its own `TrustedAuthorityConfig`; downstream permits do not retain the key/review identities.
2. **Blocker — caller-selected ledger namespaces defeat `max_runs=1`.** The same genuine authorization can be consumed once in each supplied directory. Bind one canonical ledger into the sealed context.
3. **Blocker — public lower API executes forged held-out worlds.** Public/deserializable world/spec fields validate from their caller-supplied match seed, and public candidate adapter functions lack held-out capability checks. Make construction/provenance opaque and guard every held-out computation seam.
4. **Blocker — public report validation accepts forged held-out reports.** Any 64-hex authorization digest plus caller-recomputed report hash can pass structural `validate`; exact authenticated recomputation is optional. Make held-out structural validation private and expose only permit-bound input recomputation.
5. **Major — permit remains reusable after expiry.** It stores no expiry/nonce and APIs borrow it repeatedly. Use an owning stateful run session and recheck time before seed access/final report.
6. **Major — unbounded authorization parser.** Remove/private raw serde parsing in favor of the frozen cap.
7. **Major — ledger/artifact path checks have TOCTOU gaps.** Open once with no-follow semantics and use descriptor-relative operations.
8. **Note — scientific semantics behind the intended guarded path are substantially repaired.** Canonical cells, world-bearing recomputation, dense common populations and descriptive disposition are strengths but cannot offset authority blockers.

This was static and read-only. The reviewer did not access external seed/private key, instantiate held-out, consume a real nonce, authorize, or generate a result.
