---
type: Review Reconciliation
title: Standing successor v4 repair register
description: Executable disposition of every finding retained from the rejected v3 exact-target review.
tags:
  - trust
  - standing
  - review
  - verification
status: stable
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Standing successor v4 repair register

This register maps all 15 consolidated v3 review findings to the additive v4 freeze. “Closed in implementation” means the cited executable contract passes; it does not authorize a run. A fresh independent review of the exact v4 target is still mandatory, and can reopen any item.

| Finding | V4 disposition and executable evidence |
| --- | --- |
| V3R-BLK-01 | **Closed in implementation.** Public world, execution, bundle and calibration paths reject held-out input. Capability-typed seams require `ConsumedHeldOutPermit`; public-refusal and guarded-path signature contracts pass. |
| V3R-BLK-02 | **Closed in implementation.** The guarded world → bundle/execution → frozen calibration → report → report-against-input path compiles as one contract without seed access or held-out instantiation. |
| V3R-BLK-03 | **Closed in implementation.** `ExecutedCellBundle` carries its world; analysis reruns the canonical view and all method rows. Report-against-input validation rebuilds the whole report. Rehashed row/truth/basis/report mutations refuse. |
| V3R-BLK-04 | **Closed in implementation; governance limitation retained.** Nine authority tests cover strict Ed25519 claims, wrong key/signature, unknown fields and every exact-identity substitution. The fixture freezes only the public key. This proves technical authentication, not institutional issuer independence. |
| V3R-BLK-05 | **Closed in implementation; local-storage limitation retained.** System time and atomic `create_new` precede synchronized nonce durability. Replay/concurrency/cap/symlink tests pass and the permit rechecks the recomputed cell-set digest. Privileged rollback remains outside the model. |
| V3R-BLK-06 | **Closed in implementation.** `canonical_match_id(split, replicate)` is mandatory before cell hashing or seed derivation; alternatives refuse. The exact 20-cell-set SHA-256 is `d086f7a8578370e43e6c4c71ab6c41f4e6245c6a13a5a3a76e388f3df1dc6028`. |
| V3R-MAJ-01 | **Closed in implementation.** Dense comparison uses the same ordered 60 targets, exact `1/2` for unavailable values, both support counts and absolute support-count asymmetry. Cross-target/truth/utility substitutions refuse. |
| V3R-MAJ-02 | **Closed in implementation.** One unchanged method-output set is joined to ordinary and genuinely permuted typed evaluator rows. No-op controls refuse; evaluator-row and joined hashes differ while method-output hashes remain equal. |
| V3R-MAJ-03 | **Closed in implementation.** The registered binding ties fixture SHA-256 `2a13c7c636de938fe55f6d8739267f379cdf271bdca60d5ff6a05475f32d4d4a` to core baseline `e3ae6cf0880c0d30c9d1781900fd0ca2b217928d`. Cross-binding tests refuse. |
| V3R-MAJ-04 | **Closed in implementation.** Artifact loaders reject cap+1 before strict JSON decoding; rational grammar rejects over 130 bytes or 64 integer digits before `BigInt`. Bounded, rational and unknown/trailing-field tests pass. |
| V3R-MIN-01 | **Closed in implementation.** Every metric definition carries zero-field `DescriptiveOnly`; no numeric advancement threshold remains. Reports cannot authorize advancement or production. |
| V3R-NOTE-01 | **Retained.** Exact 60-cell/32,400-row design and 20-training + 20-application report census remain frozen; the full aggregate passes. |
| V3R-NOTE-02 | **Retained.** Common estimand, training-only calibration, unsupported `1/2`, coverage and exact rational losses remain pinned and pass 16 analysis contracts. |
| V3R-NOTE-03 | **Retained.** Absolute rational dense arithmetic remains exact, now over the repaired common population. |
| V3R-NOTE-04 | **Retained.** Candidate rejection/no-propagation retention, predecessor bytes, concealed commitment, quarantine and nonproduction remain intact. The v3 verifier still passes all 21 mutations. |

## Frozen boundary

- Core implementation baseline: `e3ae6cf0880c0d30c9d1781900fd0ca2b217928d`.
- V4 preregistration freeze: `6b58b7cfb84dbd70b5d54456b36f3b654fa1a840`.
- V4 fixture: 4,498 bytes; bytes SHA-256 `2a13c7c636de938fe55f6d8739267f379cdf271bdca60d5ff6a05475f32d4d4a`; canonical JSON SHA-256 `26e78ec0301a88091e6823dc7118410c5fd13521b44e07b52869ffe2291c4ad6`.
- No real seed read, held-out world, nonce consumption, authorization artifact or result occurred during repair.
