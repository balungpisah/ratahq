---
type: Review Reconciliation
title: Standing successor v5 review f37f13c reconciliation
description: Three isolated exact-target reviews refuse v5 held-out execution and define the next additive custody and audit repair.
tags:
  - trust
  - standing
  - review
  - authorization
  - reproducibility
status: stable
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Standing successor v5 review f37f13c reconciliation

Three isolated read-only reviewers examined exact clean target `f37f13ce33be3e7a5ea4ffda0d54f49a0635809a`. All returned **REFUSE**. No reviewer or driver accessed the external seed or private-key contents, created the v5 ledger, authorization or nonce, instantiated a held-out world, or produced a result.

The strongest consolidated register is **3 Blockers, 5 Majors, 3 Minors and 2 Notes**. Any Blocker or Major prevents the one descriptive session.

| ID | Strongest finding | Required additive repair |
|---|---|---|
| V5R-BLK-01 | Approval evidence is self-derived: trusted review target/report values are copied from the authorization being verified, while the fixture still says review pending. | Freeze and independently verify an immutable post-review approval policy containing the exact target, tracked report digest, verdict and zero unresolved Blocker/Major counts before consumption. |
| V5R-BLK-02 | Single-use is per signer-selected nonce, not per frozen experiment; distinct valid nonces can run the same campaign repeatedly. | Atomically consume one campaign identity derived from fixture, implementation, cell set, seed and approved review, regardless of nonce or output path. |
| V5R-BLK-03 | Local replay state is rollbackable: namespace identity is only a canonical pathname and same-user deletion/recreation restores a consumed authorization. | Move the singleton state to rollback-resistant custody outside the run operator's authority, or use an independently authenticated append-only service/state root. |
| V5R-MAJ-01 | Session liveness is last checked before serialization and persistence, not at the publication commit point. | Stage and sync bytes first, then recheck complete authorization immediately before a precisely defined atomic publish operation. |
| V5R-MAJ-02 | macOS ledger and output children are mutated through pathnames, so swap-and-restore races can redirect writes before post-check refusal. | Use descriptor-relative no-follow operations on every supported platform, or refuse execution where they are unavailable. |
| V5R-MAJ-03 | Publication can durably succeed and then return failure when temporary cleanup fails. | Define the durable link/rename as the commit point; cleanup after committed publication must be idempotent recovery, not reported rollback. |
| V5R-MAJ-04 | The persisted envelope omits signed authorization/review evidence and loses opaque held-out provenance on deserialize, so it cannot be independently authenticated or exactly recomputed post-session. | Persist signed authority and approved-review lineage, externally attest the final digest, and freeze a bounded read-only offline verifier that recomputes every world, execution, calibration, control, metric and report without granting execution capability. |
| V5R-MAJ-05 | Public `Deserialize` surfaces allocate unbounded envelope/world/report collections before the claimed artifact ceilings. | Remove unrestricted deserialization or implement bounded visitors and expose only artifact-class-specific bounded parsers. |
| V5R-MIN-01 | Mutable wall-clock rollback can prolong an active process-local capability. | Pair signed wall-clock validity with a monotonic deadline captured at consumption. |
| V5R-MIN-02 | The fixture does not enumerate every reported output's population, denominator, pooling, primary/diagnostic/historical role or allowed narrative. | Freeze a complete interpretation manifest and prohibit inferential significance, ranking, fairness, causal and multiplicity-selection claims. |
| V5R-MIN-03 | Ledger capacity count and distinct-nonce marker creation are not one serialized transaction. | Fold capacity and campaign singleton consumption into one durable atomic operation. |
| V5R-NOTE-01 | Evaluator control is coherent only as a selected-population perturbation diagnostic, not evidence of causal leakage, method-specific fairness or external validity. | Preserve the narrow label in the interpretation manifest. |
| V5R-NOTE-02 | Exact census, training-only calibration, neutral unsupported mapping, dense matching, evaluated control, descriptive/no-production flags and additive v4 compatibility survive review. | Retain these properties unchanged in any successor. |

V5 is immutable rejected pre-result evidence. It authorizes nothing. The next admissible work is a new additive version that moves approval and one-run custody outside the run operator, defines an unambiguous descriptor-relative publication commit, and makes the saved result independently bounded and auditable.
