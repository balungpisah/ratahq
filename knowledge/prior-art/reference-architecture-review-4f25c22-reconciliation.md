---
type: Decision
title: Reference architecture review 4f25c22 reconciliation
description: The renewed exact-commit review's root/genesis, eligibility-phase, and evidence-parser findings are repaired while another immutable review remains mandatory.
tags:
  - prior-art
  - architecture
  - review
  - reconciliation
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Reference architecture review 4f25c22 reconciliation

The renewed independent cold review inspected exact clean commit `4f25c22c3ba73307e07abef96fe11fbd701fbf27`. Its 282-line report is preserved byte-for-byte as [reference architecture re-review 4f25c22](../references/ratahq-okf-0.2-reference-architecture-re-review-4f25c22.md), with SHA-256 `410646b96eb984f3be5bf3e8c45e70e29fa0edff99a4e2f7cb289dc95b09aa3a`. The verdict was **Not ready for technology-selection planning** with **0 Blocker, 2 Major, 1 Minor, 5 Note**.

The first repair had closed ordinary control-read recursion and cold restore, but the renewed review correctly found two earlier lifecycle phases still unmodeled: creating the first control state/root transition, and selecting protected eligible inputs before execution authorization. This reconciliation records their repair. It does not reverse the historical verdict or open technology selection; both changes require another exact-commit independent review.

## Finding dispositions

| Finding | Disposition | Repair and surviving obligation |
| --- | --- | --- |
| `RA-MAJ-03` — Root-control lifecycle and first control-state creation have no owned mutation ceremony | Repaired; re-review required | The existing Authority, policy, and grants module now singularly owns the deployment-scoped `RootRelease` namespace and transition history. A charter-constituted Root Release Authority approves semantics; independent Root Custodians hold proposal carriers; Activation Verifiers attest the exact environment/transition; and a named operator executes without inheriting approval. A root-specific `RootTransitionContext` and one-use `GenesisCapability` create only the first system-management tenant/application, nominated operator authentication route, minimum policies, owner/base-label records, and bootstrap-audit acceptance in quarantine. Atomic visibility commit and irreversible `GenesisHandoff` revoke the capability and leave a non-reusable tombstone. Proposal, quorum, predecessor/epoch, activation, withdrawal, emergency fencing, root invalidation, restore, rollback refusal, interrupted/concurrent attempts, verifier loss, and no persistent superuser are explicit. AR-37 attacks the full lifecycle. Runtime custody, atomicity, and recovery still require later executable evidence. |
| `RA-MAJ-04` — Pre-run specification circularly depends on an Eligibility snapshot produced by protected computation | Repaired; re-review required | The derivation contract is now an acyclic four-phase chain: immutable `EligibilitySelectionSpecification/SelectionAuthorization` before any protected candidate read; immutable `EligibilitySnapshotRecord` recording realized included/excluded/gap dependencies, digest and observed revisions/watermarks; immutable `DerivationSpecification/RunAuthorization` referencing that exact usable snapshot and freezing method/configuration/randomness before graph/output execution; and immutable `DerivationRunRecord/ResultManifest` recording execution/publication. The graph eligibility and derivation module owns the four records as derived/control lineage, not source truth. Authorization, flow, audit, Common-development precommitment, invalidation, replay, rebuild, restore, erasure/artifact loss, cancellation and safe refusal are phase-specific. AR-38 attacks compute-then-sign and post-observation selection. Runtime phase ordering and noninterference remain later evidence gates. |
| `RA-MIN-06` — Review checker accepts malformed extra Major headings outside the evidence ledger | Repaired | The checker now inspects every Markdown heading beginning `RA-`, rejects any depth or text not exactly `#### RA-SEVERITY-NN — title`, and still requires canonical heading/evidence equality. Six added negative classes cover ASCII hyphen, wrong depth, missing title, unknown severity, duplicate ID with altered punctuation, and unledgered canonical headings; all sixteen semantic tests pass. |
| `RA-NOTE-04` — Recipient-assurance ownership is coherent | Retained non-finding | Requirement, evidence/lifecycle, proposition decision, and receipt remain separately owned and revision/watermark-bound end to end. |
| `RA-NOTE-05` — Audit and accountability is canonical without swallowing operations | Retained non-finding | The product audit module remains separate from authoritative health, release, incident and continuity operation state. |
| `RA-NOTE-06` — Multi-application identity and tenant isolation remain coherent | Retained non-finding | The root/genesis ceremony creates one explicit system-management tenant/application; after handoff the ordinary one-tenant-per-application and exact external-principal rules remain unchanged. |
| `RA-NOTE-07` — North star and anti-universal-rank boundary remain intact | Retained non-finding | Neither root control nor eligibility phases authorize dossier construction, universal reputation, output fusion, propagation, rating, or a job-market core. |
| `RA-NOTE-08` — Runtime, field, security, legal and production proof remain open | Retained non-finding and stage boundary | Conceptual coherence and textual tests do not prove implementation, privacy, attack resistance, legal sufficiency, performance, operability, recipient compliance, or portable-trust utility. |

## Ownership and phase reconciliation

There is no new product-data module. Root lifecycle is a narrow transition seam of the existing Authority owner: constitutional semantic approval, artifact-record ownership, custody, activation verification, operation, review, and ordinary product authority are distinct. External root carriers cannot become active truth independently. Genesis is the only pre-`RequestContext` mutation ceremony and terminates irreversibly at handoff.

There is also no circular derivation object. Selection rules and authority are frozen before protected selection; realized membership is recorded after selection; execution rules are frozen after that record but before graph/output computation; the run record follows execution. No later artifact can authorize, mutate, or repair an earlier phase. Realized eligibility remains a derived interpretation and cannot flow backward into claims, identity, policy, or lifecycle.

## Readiness decision

Technology-selection planning remains closed. It may open only after a fresh independent reviewer inspects the next exact clean commit, writes a complete temporary Markdown report first, and reports zero Blockers and zero unresolved Majors under the hardened evidence parser. A passing result would admit only technology-selection planning—not implementation, production, migration, propagation, rating, or consequential use.

## Evidence posture

- **Source evidence:** the preserved report, exact baseline, line count, digest, findings, notes and verdict remain immutable historical evidence.
- **RataHQ synthesis:** root/genesis ownership and the four-phase eligibility/derivation protocol are reasoned repairs, not paper or runtime results.
- **Still unproved:** ceremony atomicity, custody compromise resistance, phase noninterference, rebuild equivalence, operational fitness and real-world utility require later executable and empirical evidence.
