---
type: Review Reconciliation
title: Standing successor v4 review 41e1694 reconciliation
description: Three independent reviews refuse held-out execution and define the next additive authority/orchestration repair.
tags:
  - trust
  - standing
  - review
  - reconciliation
status: stable
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Standing successor v4 review 41e1694 reconciliation

Three isolated static reviewers examined exact clean target `41e1694e588b5201e0d8f297f01be4ffdd65eb8e`. All returned **REFUSE / not ready for one descriptive held-out run**. None accessed the external seed or private key, instantiated a held-out world, consumed a real nonce, created an authorization, or produced a result.

Preserved reports:

- code review: 14 lines, SHA-256 `2fc4c7eb9e9eaeae6bbc056ce539b1552091ba6757ce48060c5ff8a1440f54c0`;
- protocol review: 14 lines, SHA-256 `5f5538ee61902ba79277ae05e22e42d80e34082064a105d7d24c0e093e147ff8`;
- integrity review: 20 lines, SHA-256 `c3b047c6fca85565f03867a6d97dad97ae530dc651390684d8336147b5337eab`.

Strongest-severity consolidation is **6 Blocker, 4 Major, 1 Note**.

| Finding | Consolidated disposition | Required next-freeze evidence |
| --- | --- | --- |
| V4R-BLK-01 | **Accepted.** Generic public authority configuration makes the trusted Ed25519 key/review identities caller-selectable. | Seal one v5 policy constructor to the exact frozen key, fixture, implementation and approving review evidence; retain/check its policy identity downstream. |
| V4R-BLK-02 | **Accepted.** No owning end-to-end transaction enforces nonce consumption before seed opening and exact report persistence. | Implement one narrow bounded run session that consumes authority, then opens/verifies seed, executes exact census, recomputes, validates and atomically persists one envelope. |
| V4R-BLK-03 | **Accepted.** Permit/world lineage drops the signed seed commitment, allowing a caller-selected seed plan. | Bind commitment into both seed capability and run session; compare it before any derivation and carry it through bundles/report. |
| V4R-BLK-04 | **Accepted.** Caller-selected ledger directories allow one signed nonce to be consumed once per namespace. | Bind a single canonical stable directory handle/identity into the sealed policy; remove per-call ledger selection. |
| V4R-BLK-05 | **Accepted.** Public candidate-adapter paths can execute a deserialized/generated held-out-labeled world without a permit. | Make held-out world provenance opaque and guard every public computation adapter, not only the nine-method runner. |
| V4R-BLK-06 | **Accepted.** Public standalone report `validate` can accept a self-consistent forged held-out report. | Make structural validation nonpublic/non-authoritative; expose held-out validity only as authenticated exact recomputation against bound inputs/session. |
| V4R-MAJ-01 | **Accepted.** Evaluator control hashes a label join but defines divergence from cloned identical method outputs. | Compute a preregistered evaluator-dependent descriptive statistic on ordinary and permuted joined populations; do not require its value to be zero. |
| V4R-MAJ-02 | **Accepted.** `SignedAuthorization::from_json` bypasses the frozen 64-KiB cap. | Remove/private raw parsing; bounded bytes/file loading must be the only production parser. |
| V4R-MAJ-03 | **Accepted.** Borrowed permit is reusable after expiry and does not enforce one completed run. | Replace it with an owning stateful session, retain expiry/nonce, recheck time and consume the session into exactly one report envelope. |
| V4R-MAJ-04 | **Accepted.** Ledger/artifact path validation and later open/create/sync are pathname-raceable. | Use one no-follow handle and descriptor-relative enumeration/create/sync; add rename/symlink race tests where supported. |
| V4R-NOTE-01 | **Retained.** Canonical cells, common-population dense arithmetic, world-bearing recomputation, bounded rational work and descriptive/nonproduction disposition are meaningful strengths. | Preserve these semantics; they do not offset any Blocker/Major. |

## Decision

The v4 fixture and implementation are preserved as rejected pre-result evidence. They authorize nothing. No signature or result will be created for v4. The next admissible work is an additive v5 authority/session repair followed by another exact-target review. Pilot 1 remains rejected and NoPropagation remains retained; no algorithm has been found.
