---
type: Prior Art
title: Standing successor v6 exact-review reconciliation
description: Consolidated refusal findings and bounded post-review repair status for the exact v6 custody and audit target.
tags:
  - standing
  - review
  - custody
  - audit
status: draft
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Standing successor v6 review 5a00ba1 reconciliation

Three isolated read-only reviews examined exact target `5a00ba1d79abee82a1024c66a62a93b589bf1717`. All returned **REFUSE**. No reviewer accessed protected seed/private-key contents or created receipts, authorization, nonces, worlds, results or held-out coordinates.

The strongest consolidated register is **5 Blockers, 6 Majors, 2 Minors and 3 retained Notes**.

| ID | Consolidated finding | Required repair |
|---|---|---|
| V6R-BLK-01 | No frozen owning v6 entry or external trust anchor exists; rejected v5 remains the only seed-access executor. | Freeze exact independent identities/protocols and one owning v6 transaction that obtains nonreplayable external custody before seed access. |
| V6R-BLK-02 | Signed claim artifacts can be replayed to reconstruct multiple live `VerifiedClaim` capabilities. | Couple the singleton to one-time custodian-mediated seed release/execution and current terminal status. |
| V6R-BLK-03 | Payload digest, final-envelope bytes and publication order are incompatible; no builder exists. | Typed two-phase prepared payload → external commit → proof-bearing final envelope → descriptor-relative replica publication. |
| V6R-BLK-04 | Generic publication can irreversibly commit arbitrary bytes under the singleton. | Accept only a validated opaque prepared payload from the owning v6 path. |
| V6R-BLK-05 | Audit provenance copies the approved seed commitment onto arbitrary self-consistent match seeds/worlds. | Bind every disclosed match seed to precommitted derivation evidence, or reveal/rederive from the master seed post-commit. |
| V6R-MAJ-01 | Cleanup failure after durable link is reported as rollback/failure. | Explicit recoverable local state; cleanup cannot block terminal recovery. |
| V6R-MAJ-02 | Wall time is sampled before staging and reused through the network response. | Fresh wall plus monotonic checks at each critical transition. |
| V6R-MAJ-03 | Ambiguous commit recovery is one-shot and drops recovery authority. | Resumable typed recovery through signed terminal proof or expiry/burn. |
| V6R-MAJ-04 | A final-looking writable local file exists before external authority. | Pre-authority staging only; publish final proof-bearing bytes after verified commit. |
| V6R-MAJ-05 | Exact semantic field/census caps occur after serde allocation. | Field-aware lexical/bounded decode or narrower evidence claims. |
| V6R-MAJ-06 | Cross-platform evidence lacks a tracked digest-pinned recipe/attestation. | Commit support matrix, digest-pinned command and reproducible result capture. |
| V6R-MIN-01 | Stage pathname replacement can poison the no-clobber final name. | Bind inode identity and safely clean only a verified newly linked mismatch. |
| V6R-MIN-02 | Interpretation manifest does not enforce a complete disclosure artifact. | Add canonical all-metric disclosure or narrow claims to authenticated package semantics. |

Retained strengths: descriptor-relative no-follow traversal is real; total-byte caps/private wrappers are useful; exact report semantics and post-expiry signed-history verification remain valuable conditional building blocks. V6 remains pre-result and authorizes nothing.

## Post-review repair progress

The working successor after `5a00ba1` now removes generic arbitrary-byte commitment and separates a
typed scientific payload digest from its later proof-bearing canonical envelope. External ambiguity
returns a resumable typed state, wall time is freshly sampled around the custodian response, a
durable local replica is never mistaken for external authority, and cleanup cannot revoke a durable
link. Exact nested caps are enforced before serde. Held-out worlds must match an approval-bound
four-entry match-seed commitment manifest before audit provenance can be restored. The canonical
proof-bearing envelope, not the interpretation manifest alone, is the complete disclosure artifact.
The Linux/arm64 publication replay is now digest-pinned and tracked.

These repairs address V6R-BLK-03/04/05, V6R-MAJ-01/02/03/04/05/06 and V6R-MIN-01/02 at the repository
mechanism level, but do not constitute approval. V6R-BLK-01/02 still require independently
administered identities and atomic one-time seed release; there is no owning prepared-payload
producer or positive externally committed full-envelope replay. The exact successor must therefore
remain pre-result and unauthorized pending another isolated review.

The historical v5 public executor is additionally deprecated and permanently refuses before
opening authorization, ledger, seed, or output paths. This removes the rejected executor as an
accidental escape hatch but does not substitute for the missing v6 external trust anchor or service.
