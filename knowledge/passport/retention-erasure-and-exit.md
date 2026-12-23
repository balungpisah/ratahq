---
type: Policy
title: Retention, erasure, and exit
description: Provenance preservation is bounded by purpose, safety, law, source survival, and a person's ability to leave.
tags:
  - passport
  - retention
  - erasure
  - lifecycle
status: stable
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Retention, erasure, and exit

> **2026-12-23.** The owner chose what is erased when a person leaves, and that adding them again needs their consent. See [person control decisions](person-control-decisions-2026-12-23.md). Decided, not built. The law is not checked.

Auditability does not mean permanent inspectability. RataHQ preserves history only while it has a legitimate purpose and authority to retain it, subject to safety, law, and the rights of affected people.

## Erasure outcomes

An authorized erasure request can produce different outcomes by field and obligation:

- **erase content** when RataHQ has no overriding duty or safe reason to retain it;
- **restrict access** when content must temporarily survive for a dispute, legal obligation, fraud investigation, or the protection of another person;
- **retain a minimal tombstone** recording that an object once existed and was erased, without retaining its sensitive substance; or
- **refuse narrowly** when a specific overriding obligation applies, with the basis, scope, review date, and contest route explained where lawful.

Erasure must propagate to eligible graph views, derived outputs, and future trust projections. Recipients that retain a projection receive the appropriate correction, invalidation, or erasure notice under [recipient duties](recipient-duties.md). RataHQ cannot guarantee deletion of unauthorized copies, but it must not treat that limit as permission to ignore downstream accountability.

## Exit and source loss

A person can close participation and stop future subject-authorized projections without surrendering contest or remedy rights. The exit contract states what is erased, restricted, tombstoned, legally retained, independently controlled by another claimant, or already disclosed. An independently governed public assertion needs its own lawful basis and due process; it cannot be relabeled as the person's continuing participation.

Exit also ends future person-level Common standing, recipient-relative projections, ratings, passport discoverability, and application-facing or person-level product identity resolution. Purpose-bounded internal canonical continuity, non-reassignment, duplicate prevention, rights/remedy routing, and authorized-return resolution may remain. That minimal protected remainder is not discoverability, an ambient dossier, continuing membership authority, or authority to reconstruct erased data. Surviving public claims may remain in their source context, but they cannot be assembled into an ambient dossier or used to recreate current standing. The complete retention, graph eligibility, output eligibility, discoverability, notice, contest, and independent-public-claim rules are in [nonparticipant and post-exit states](../trust/nonparticipant-and-post-exit.md).

A later return creates a new [participation epoch](../architecture/participation-epoch-lifecycle.md) on the same canonical person when continuity is established. Same-account recovery does not reconstruct erased material or restore old consent, claim eligibility, presentation, standing, recipients, membership authority, or disclosure authority. Erased, withdrawn, revoked, or otherwise terminal claim material keeps that disposition. A surviving claim object remains attached to the canonical `SubjectId` with original provenance and lifecycle, but reuse requires fresh current decisions. A new pseudonym or application account does not entitle the same human to a second active canonical `SubjectId`: until continuity is established it remains provisional or suspected-duplicate, receives no old-state restoration, and cannot multiply portable influence. The case itself remains protected and is not an adverse signal.

When a source disappears, loses authority, reports compromise, or can no longer support inspection, its claims become **orphaned**, **authority-lost**, or **integrity-uncertain** as applicable. Historical existence may remain supportable while current validity or proof is not. Affected graph views and projections become stale, superseded, or not answerable; they do not continue unchanged because an old authenticated record still exists.

The exact storage and deletion mechanism remains open. These semantic outcomes constrain it.
