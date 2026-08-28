---
type: Prior Art
title: Standing successor v6 custody and durable-audit research
description: Bounded prior art for moving campaign single-use to verifiable append-only custody and making the one-shot result independently reproducible.
tags:
  - trust
  - standing
  - authorization
  - transparency
  - reproducibility
status: draft
normative_stability: proposed
mechanism_maturity: candidate
evidence_level: prior_art_supported
---

# Standing successor v6 custody and durable-audit research

## Question and boundary

V5 proved that an operator-owned filesystem cannot simultaneously be the experiment runner and rollback-resistant authority for “exactly one campaign.” It also proved that deterministic in-session recomputation is not enough when the persisted artifact loses the authorization and provenance required for an independent later verifier.

This bounded refresh asks which established abstractions support the next repair. It does **not** claim that any paper validates RataHQ's algorithm, experimental design, exact protocol or eventual result.

## Screened evidence

1. Cong Yue et al., “GlassDB: An Efficient Verifiable Ledger Database System Through Transparency,” arXiv:2207.00944v3, 2023. <https://arxiv.org/abs/2207.00944>. Evidence level: system design and experimental evaluation. Relevant result: transparency logs make append-only history verifiable even when the maintainer is not fully trusted, while transactional state needs an explicit concurrency mechanism. Limitation: GlassDB does not prove that a particular external deployment or threat model is suitable for RataHQ.
2. Akash Dhruv and Anshu Dubey, “Managing Software Provenance to Enhance Reproducibility in Computational Research,” arXiv:2308.15637v2, 2023. <https://arxiv.org/abs/2308.15637>. Evidence level: practices/review. Relevant result: a reproducible computational study needs a comprehensive trace of its execution environment and artifacts. Limitation: it supplies documentation guidance, not a cryptographic authorization protocol.
3. Oreofe Solarin et al., “Reproducibility is Not Enough: Artifact Verifiability in Decentralized-Build Package Ecosystems,” arXiv:2608.18180v1, 2026. <https://arxiv.org/abs/2608.18180>. Evidence level: empirical artifact-verification study. Relevant result: determinism alone is insufficient; independent verification also needs recoverable source state, environment, dependencies and instructions, and provenance attestations still need a complete rebuild specification. Limitation: software builds differ from scientific world/report recomputation, so the mapping is conceptual.
4. Chris Lamb and Stefano Zacchiroli, “Reproducible Builds: Increasing the Integrity of Software Supply Chains,” arXiv:2104.06020v1, 2021. <https://arxiv.org/abs/2104.06020>. Evidence level: practice synthesis. Relevant result: independent parties can compare bit-identical outputs only after agreeing on exact source and dependency versions. Limitation: reproducible builds establish artifact/source correspondence, not experimental validity or one-run custody.

## Selected path

Adopt one narrow two-authority protocol:

1. A **review approver** signs a bounded approval receipt containing the exact reviewed commit, tracked review-report digest, canonical `APPROVE` verdict, zero unresolved Blockers/Majors, fixture, implementation, cell set, seed commitment, interpretation-manifest digest and custodian identity. The run authorization cannot supply its own expected review values.
2. An **independent campaign custodian** owns a rollback-resistant append-only state machine keyed by the complete campaign digest. Its atomic transition is `open -> claimed -> committed` or `open -> claimed -> burned`. Only one claim can ever succeed, independent of nonce and output path. Every transition returns a signed receipt plus a verifiable log checkpoint/inclusion proof.
3. The local runner consumes a valid claim before seed access, stages bounded output through descriptor-relative operations, rechecks wall-clock plus monotonic lease immediately before publication, and treats local publication as recoverable staging rather than final authority.
4. The custodian commits the exact final envelope digest idempotently. A result is authoritative only when its envelope contains the approval, claim and commit receipts and their log proofs.
5. A separate bounded **offline verifier** performs no seed derivation and grants no run capability. It authenticates all receipts, reconstructs held-out audit provenance from the signed lineage, validates every serialized world, and recomputes every execution, calibration, control, metric, report and envelope byte from the exact frozen code contract.

The interpretation manifest must enumerate all ten report families, their populations/denominators/pooling, and their primary/diagnostic/historical roles. It must explicitly prohibit significance, ranking, causal-leakage, fairness, external-validity and multiplicity-selection claims.

## Why this path

- A new pathname hash or local lock cannot repair rollback by the same operator; the authority boundary must move.
- A second nonce field cannot create campaign-global single-use; the custodian must compare-and-set one complete campaign identity.
- A self-hash cannot authenticate a mutable artifact; the committed digest needs an independently verifiable receipt.
- Keeping opaque provenance only in process protects execution but destroys later audit; v6 must separate a non-executing audit capability from the run capability.

## Explicit limitations

- The repository can implement and test protocol types, canonical digests, receipt verification, bounded parsing, state-machine conformance and the offline verifier. It cannot honestly claim rollback resistance until a separately administered custodian is deployed and reviewed.
- A transparency proof establishes consistency/inclusion under its stated threat model, not truth of the scientific result.
- An independently reproducible synthetic result remains descriptive and cannot establish external validity, production safety, fairness or a deployable ranking algorithm.

## First implementation step and verification plan

First freeze the v6 approval/custody/audit interfaces and a complete interpretation manifest **without any production custodian implementation or held-out execution**. Use a deterministic in-memory conformance model only for exhaustive state-machine tests.

Verification must include: alternate review target/report/verdict refusal; two distinct-nonce claims for one campaign with exactly one success; rollback/checkpoint inconsistency refusal; idempotent commit recovery; expiry at the publication linearization point; descriptor-relative swap tests; bounded cap+1 decoding before allocation; signed-envelope mutation refusal; independent post-serialization full recomputation; and a fresh exact-target review. Until an external custodian identity and approving receipt exist, the only valid runtime outcome is refusal.
