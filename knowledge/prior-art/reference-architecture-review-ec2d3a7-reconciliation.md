---
type: Decision
title: Reference architecture review ec2d3a7 reconciliation
description: All findings from the rejected exact-commit review are repaired or explicitly retained, and readiness remains closed pending a new immutable review.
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

# Reference architecture review ec2d3a7 reconciliation

The independent cold review inspected exact clean commit `ec2d3a794d35417aff71ad34f9fbd399637e0db5`. Its 280-line report is preserved byte-for-byte as [reference architecture cold review ec2d3a7](../references/ratahq-okf-0.2-reference-architecture-cold-review-ec2d3a7.md), with SHA-256 `a017619c66c86e7a6661de97c8147dc712ed40e9ab15a17cbcd2b353a6629ed5`. The verdict was **Not ready for technology-selection planning** with **0 Blocker, 2 Major, 5 Minor, 3 Note**.

This card records the repair disposition. It does not reverse the historical verdict, claim that textual repair proves the architecture, or open technology selection. Because both Majors changed load-bearing cross-card contracts, a new independent review of a new exact clean commit is mandatory.

## Finding dispositions

| Finding | Disposition | Repair and surviving obligation |
| --- | --- | --- |
| `RA-MAJ-01` — Authorization and information-flow enforcement have no non-circular bootstrap contract | Repaired for ordinary reads and cold restore; root lifecycle later deepened | [Control metadata bootstrap and recovery](../architecture/control-metadata-bootstrap-and-recovery.md) defines an independently verified `RootControlBundle`, owner-assigned `BaseControlLabel`, typed `ControlAccessContext`, seven exhaustive fixed purposes, non-enumerating observable budgets, bootstrap audit, an acyclic ordinary sequence, cache/freshness rules, and quarantined restore ending in an immutable `EnforcementSnapshot`. The renewed review accepted those steady-state semantics but found first-install/root mutation separately under `RA-MAJ-03`; [the next reconciliation](reference-architecture-review-4f25c22-reconciliation.md) records that later repair. Ordinary authorization and flow control remain mandatory before substantive/product access or effect. |
| `RA-MAJ-02` — Recipient-assurance policy, evidence, and lifecycle lack one coherent authoritative owner | Repaired; re-review required | [Recipient assurance evidence and lifecycle](../architecture/recipient-assurance-evidence-and-lifecycle.md) separates the policy-owned consequence-to-minimum `Assurance requirement`, the new module's authoritative recipient/processor evidence and lifecycle aggregate, the authority module's proposition-specific `Recipient assurance decision`, and the projection module's observational receipt. Revisions plus assurance/invalidation watermarks now bind authorization, derivation, projection, invalidation, and restore. Material/high self-approval is forbidden. AR-31 covers expiry, withdrawal, breach, and processor change. Runtime evidence remains mandatory. |
| `RA-MIN-01` — Review checker can accept contradictory unresolved majors | Repaired | The checker now requires an empty unresolved-major set for an entry verdict, exact stable finding IDs/headings, exact severity reconciliation, unique IDs, one canonical finding-count line, and one canonical `Unresolved Major IDs: none` line. Ten positive and adversarial checker tests guard the contract. |
| `RA-MIN-02` — Derivation manifest conflates pre-run specification with post-run result identity | Initial split repaired; later deepened into four acyclic phases | The first repair separated pre-run execution authorization from its post-run result. The renewed review then found that realized eligibility could not itself be known before protected selection. The current architecture therefore separates pre-selection `EligibilitySelectionSpecification/SelectionAuthorization`, post-selection `EligibilitySnapshotRecord`, pre-execution `DerivationSpecification/RunAuthorization`, and post-execution `DerivationRunRecord/ResultManifest`; [the 4f25c22 reconciliation](reference-architecture-review-4f25c22-reconciliation.md) records that later repair. No later artifact can authorize or mutate an earlier phase. |
| `RA-MIN-03` — Audit module name and owned scope drift | Repaired | `Audit and accountability` is now the canonical product-module name. It owns minimized audit evidence, pipeline coverage/gaps, case-scoped views, and accountability derivations. Runtime health/capacity, release/change, incident case truth/commands, and continuity execution state remain with their named operations owners outside this product module. |
| `RA-MIN-04` — Missing load-bearing threat scenarios | Repaired structurally and later expanded; behavioral proof remains open | The suite now has the stable contiguous set AR-01 through AR-38. AR-29 through AR-36 add bootstrap recursion, cold restore, recipient assurance lifecycle, critical audit degradation, cancellation after partial effect, rights-capacity starvation, adapter observability exfiltration, and mixed-version migration; AR-37/38 add root/genesis lifecycle and eligibility-selection precommitment. The checker requires every exact ID and named threat anchor, but the scenarios remain conceptual falsification contracts rather than test results. |
| `RA-MIN-05` — Broad arXiv search is not repository-reproducible | Repaired by narrowing | [Reference architecture research](reference-architecture-research.md) now states that 46 is historical accounting without a preserved raw ledger or exact query/run manifest. Only the six exact finalist identifiers and recorded read notes form the inspectable evidence boundary. No search completeness or reproducibility claim survives. |
| `RA-NOTE-01` — Structural checks appropriately disclaim semantic proof | Retained non-finding | The aggregate checker still prints that immutable human review is required. Hardening its structure does not promote it to semantic evidence. |
| `RA-NOTE-02` — North star and anti-dossier boundary survive | Retained non-finding and regression constraint | Portable community trust remains a bounded cold-start prior. Universal reputation, whole-person truth, person discovery, output fusion, and premature propagation/rating remain prohibited or disabled. |
| `RA-NOTE-03` — Technology neutrality is real | Retained non-finding and entry constraint | The repaired contracts still select responsibilities, semantics, and evidence obligations—not a language, database, graph engine, topology, cloud, queue, cryptographic suite, or blockchain. Technology selection must later demonstrate the seams rather than redefine them. |

## Cross-card reconciliation

The repairs preserve singular ownership and acyclic flow:

1. preliminary control reads are authorized only by the fixed bootstrap domain and cannot reach product evidence;
2. a complete ordinary request then receives both an authority decision and an information-flow decision;
3. recipient/processor evidence is read from its sole authoritative lifecycle owner, while policy supplies the minimum requirement and authority records the proposition decision;
4. a pre-run derivation specification freezes authorization and dependencies before computation, and a linked post-run record reports what happened;
5. projection binds the current assurance decision and its underlying revisions/watermarks, while delivery receipts remain observations; and
6. lifecycle, breach, revocation, erasure, policy, assurance, schema, method, or restore changes advance invalidation and cannot be repaired from graph, projection, receipt, search, cache, backup, or audit copies.

## Readiness decision

Technology-selection planning remains closed. It may open only if a fresh independent reviewer inspects the new exact clean commit, writes a complete temporary Markdown report first, finds zero Blockers and zero unresolved Majors, and the preserved report plus machine evidence pass the strengthened immutable-review checker. Even a passing review would admit only technology-selection planning—not implementation, production readiness, propagation, rating, or consequential use.

## Evidence posture

- **Source evidence:** the preserved report, exact baseline commit, line count, digest, finding headings, counts, and verdict are immutable historical evidence.
- **RataHQ synthesis:** the repair dispositions and reconciled flow are reasoned architecture changes made in response to that review.
- **Still unproved:** implementation correctness, attack resistance, privacy, legal sufficiency, operational fitness, performance, usability, and field utility require later executable and empirical evidence.
