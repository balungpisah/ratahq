---
type: Concept
title: Living passport
description: A person-controlled interface assembles authorized ledger material and contextual projections without becoming the ledger or a complete dossier.
tags:
  - passport
  - person-control
  - portability
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Living passport

The RataHQ passport is a person-centered interface over authorized material in the [trust ledger](../trust/trust-ledger.md). It helps the person understand claims associated with their canonical `SubjectId`, application memberships, and presentation aliases; exercise disclosure and contest rights; and assemble a purpose-bound **trust projection** for a recipient. It is not the ledger itself, not public by default, and never implied to be a complete description of the person.

## Person-controlled continuity

The passport can follow one canonical person across many applications without forcing every membership, name, or pseudonym into one recipient-visible profile. The person decides which claims and presentation aliases to present and whether sensitive cross-membership linkage may travel. Independent sources retain authority over their own claims; person control does not allow silent rewriting.

The [three clocks](three-clocks.md) distinguish information that changes rarely, accumulates over time, or changes rapidly. These clocks guide review and presentation, not trust weight or admission.

## From ledger history to a useful projection

A passport supports progressive disclosure:

1. a concise, purpose-specific orientation;
2. contextual explanation of claims and derived trust outputs; and
3. permitted evidence and derivation lineage.

The projection contains only material the person is authorized and chooses to release under a public purpose profile. It names the [disclosure-selection regime](../trust/disclosure-selection.md) for each evidence set: subject-curated examples, a frame-complete set, a rule-bound sample, or illustrative evidence. These selections make different claims; meeting a profile minimum does not imply representative completeness.

The projection distinguishes the four outputs: Common standing; recipient-relative trust delivered in Purpose-relative projection mode; evidence sufficiency; and bounded substantive assessment. An optional rating may present exactly one of them but is not another output. The projection never uses undisclosed ledger knowledge to hint that adverse content exists. Common standing has one common input universe, cannot change with private passport contents, and is delivered identically only through an expiring subject-presented grant to one named authenticated Advisory viewer for a genuinely limited/reversible surface; it supplies no people-search surface. Purpose-relative material is a separate, recipient-bound mode.

## Boundary

The passport is one application pattern over the global substrate. It can support community entry, collaboration, stewardship, access to shared resources, and other bounded reliance contexts. The [job-market passport](../applications/job-market.md) specializes the pattern as an edge application.

The passport must not become a public background-check database or unrestricted people-search surface. Being recorded, stable, connected, or evidence-backed does not make information public, relevant, or appropriate to disclose.

Closing the passport ends future subject-authorized projections and person-level standing under the [nonparticipant and post-exit policy](../trust/nonparticipant-and-post-exit.md). Independently retained public claims remain claims of their sources, not a surviving passport or permission to assemble an ambient dossier.

A later return creates a new [participation epoch](../architecture/participation-epoch-lifecycle.md) under the same human continuity root. Signing into an old application account does not reopen the passport or restore old consent, claim eligibility, presentation, standing, recipients, or membership/disclosure authority. A surviving claim object remains attached to the canonical `SubjectId` with original provenance and lifecycle, while erased, withdrawn, revoked, or otherwise terminal material keeps that disposition. Presenting a new pseudonym does not create a second legitimate `SubjectId`; where continuity is not yet established, the signup remains provisional or suspected-duplicate and receives neither old-state restoration nor unrestricted duplicate influence.
