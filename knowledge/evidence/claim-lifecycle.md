---
type: Policy
title: Claim lifecycle
description: Every evidence kind declares how claims may be withdrawn, corrected, superseded, disputed, revoked, expired, and treated as final without erasing history.
tags:
  - evidence
  - lifecycle
  - contestability
status: draft
normative_stability: mixed
mechanism_maturity: candidate
evidence_level: reasoned
---

# Claim lifecycle

Claims change without silently rewriting prior meaning. Every claim facet must declare withdrawal, correction, supersession, dispute, revocation, expiry, and finality semantics; a claim that omits any of these semantics is incomplete and must not be presented as settled evidence. Historical addressability is bounded by [retention, erasure, safety, source loss, and exit](../passport/retention-erasure-and-exit.md).

## Shared state rules

> **2026-12-23.** Every disputed fact a product sent will be set aside at once, instead of case by case. See [person control decisions](../passport/person-control-decisions-2026-12-23.md). Decided, not built.

> **2026-12-25.** Decided and built for the typed claims of a product. The person may dispute a claim that the product has marked final: "final" means only that the product itself no longer changes the claim. A claim whose dispute is not settled cannot be marked final. What replaces a claim that was ever disputed is held as disputed too, also when the product withdrew the claim first, and through a chain of replacements. The product may still withdraw its own disputed claim, and the history and the person's page keep showing that there was a dispute. A product never ends a dispute, and nobody can withdraw one yet.
>
> **2026-12-26.** Two ways around this are closed. A final claim cannot replace a disputed one, because the product would change its final claim that way. A claim is replaced only once, so that a product cannot pass a disputed replacement by naming another. The product may also withdraw a final claim while it is disputed, because that is in the person's favour; everything else about "final" stays. One limit stays and is documented: a new claim that the product does not link to the old one is not held, because RataHQ cannot know that they belong together.

| Event | Required semantic |
| --- | --- |
| Withdrawal | The claimant asks to stop standing behind or presenting the claim. Where retention remains legitimate, the prior claim is historically addressable with its withdrawn state; erasure or restriction may instead leave only a minimal tombstone. Withdrawal does not assert that the original claim was false. |
| Correction | An authorized claimant or process identifies an error and issues a linked replacement or amendment with the changed fields and reason. Presentation favors the corrected claim while preserving the prior version and correction link. |
| Supersession | A newer claim replaces an older claim for a stated scope without necessarily declaring the older one erroneous. Both remain linked; consumers see which scope and time the successor covers. |
| Dispute | A party with standing challenges truth, attribution, scope, relevance, consent, or process. The original claim follows proportional interim treatment with grounds, counter-evidence, resolver, and resolution status; a filing alone does not prove error. |
| Revocation | An authority rescinds an issuance, endorsement, authorization, or determination it was empowered to grant. The record names the revoking authority, basis, scope, and effective time; historical existence is preserved only to the extent retention remains legitimate. |
| Expiry | A declared validity period or freshness rule ends. The record becomes stale or invalid for the stated purpose without implying the historical claim was false. An expired record stops counting in [trust opinions](../trust/evidence-flow-trust.md) from its `expires_at` on; it can still be contested and repaired. Claims with no meaningful expiry must explicitly say so and may still require freshness disclosure. |
| Finality | The claim states what “final” means for its issuing or review process and whether appeal, reopening, later evidence, correction, or supersession remains possible. Final never means infallible, universally applicable, or immutable. |

Lifecycle events are themselves claims with an actor, authority, evidence, time, and contest path. They append state and relationships rather than silently editing meaning, except that legitimate erasure can remove content and retain a minimal tombstone. A current trust projection emphasizes the effective claim and discloses lifecycle state material to the authorized interpretation without revealing undisclosed ledger or passport content.

## Consumer lifecycle mapping

Each consumer platform declares the mapping from its own domain events to the RataHQ
lifecycle semantics as part of its integration. The mapping is exhaustive for that platform:
a missing platform-side word does not make the corresponding RataHQ lifecycle semantic
optional. Two platform-neutral rules hold regardless of vocabulary: consent withdrawal is a
disclosure event, not claim Withdrawal, and the platform must not invent a lifecycle event
it never sent (a later speech act is a new claim with its own provenance, not a Correction).

A complete worked adapter — one platform's events mapped to every category — is preserved
as a historical record in the [raya contribution lifecycle mapping](../prior-art/raya-contribution-seam.md); it is an example of the pattern, not a normative requirement or a privileged vocabulary.

## Required semantics by claim kind

The following matrix is normative. A concrete claim may refine these rules, but may not omit or weaken any lifecycle category.

| Claim kind | Withdrawal | Correction | Supersession | Dispute | Revocation | Expiry | Finality |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Self-declaration | The subject may withdraw endorsement or permitted presentation; withdrawal cannot erase prior authorized use. | The subject issues a linked correction and identifies what changed. | A newer self-declaration may supersede the earlier statement for a named scope. | Affected parties may challenge factual, attribution, or consent aspects; the subject's authority over personal goals does not settle external facts. | Not normally revocable by an issuer; any platform authority to remove or invalidate presentation must be separately stated and cannot impersonate claimant withdrawal. | The claimant declares a validity or review horizon, including “no fixed expiry”; time-sensitive self-description must show staleness. | Final means only that the subject has finished this version; it remains withdrawable, correctable, disputable, and supersedable. |
| Human testimony | The witness may withdraw present endorsement, subject to retention and disclosure rules. | The witness or authorized testimony process issues a linked correction; an editor cannot silently rewrite witness meaning. | Later testimony may supersede a prior account only for the stated observations or judgment. | The subject, witness, or affected party may dispute accuracy, vantage point, conflict, or interpretation with counter-evidence. | An authorized program may revoke the testimony's accepted status or the witness's authorization; any retained history remains subject to erasure and restriction. | The record states any freshness period; if none, consumers still see observation time and contextual drift. | Final means the witness or testimony process has concluded that version, not that memory or judgment is infallible or unchallengeable. |
| App-witnessed activity | The authorized source or subject may withdraw permission to present where applicable; observed history is not converted into non-occurrence. | The app authority issues a linked correction for capture, attribution, or processing error and preserves the affected event reference. | A reprocessed or more complete event claim may supersede an earlier claim with scope and method changes disclosed. | The subject or affected party may dispute account attribution, event interpretation, completeness, consent, or app integrity. | The app authority may revoke an attestation it issued when its observation or authorization is invalidated, with reason and effective scope. | The app states event retention/freshness semantics; the historical event time remains distinct from present relevance. | Final means no further app-side processing is expected for the declared event window, not proof of off-app facts, intent, quality, or sole authorship. |
| Institution-issued achievement | The holder may withdraw it from RataHQ presentation; erasure from RataHQ does not command the independent institution's records. | The institution or authorized process issues a linked correction to erroneous identity, scope, result, or metadata. | A renewed, upgraded, or replacement achievement supersedes only the stated credential scope. | The holder or affected party may dispute identity, process, result, consent, or institutional authority through a named channel. | Only the issuing institution or a named superior authority may revoke within its mandate; reason, scope, and effective time are recorded. | The issuer declares validity and renewal semantics, including credentials with no fixed expiry; current standing stays distinct from historical issuance. | Final means the issuing or appeal process has reached its declared endpoint, while correction, authorized revocation, and later supersession remain possible. |
| Reviewed outcome | The reviewer may withdraw endorsement or the subject may withdraw presentation, with each action distinguished. | The authorized reviewer or review process issues a linked correction to criteria, evidence, calculation, or judgment. | A later review supersedes the earlier result only for named artifact versions, criteria, or purposes. | The subject, reviewer, or affected party may challenge evidence, conflicts, method, criteria, attribution, or result through the review's contest process. | The review authority may revoke the result when process validity or authorization fails; it does not revoke the underlying work. | The review states its relevance or freshness horizon and always identifies the reviewed artifact version and review time. | Final means the declared review and appeal stage is complete, not that the outcome is timeless, universal, or immune to new evidence. |
| Derived interpretation | Its author may withdraw the interpretation from use while preserving lineage to prior presentation where required. | The interpreter issues a linked correction for input, method, calculation, or explanation errors and identifies affected outputs. | Recalculation or a revised method may supersede the prior interpretation with changed inputs and assumptions disclosed. | The subject or consumer may dispute inputs, method, uncertainty, bias, purpose fit, or conclusion and attach counter-analysis. | The interpreting authority may revoke its own output or an authorized governor may invalidate its approved use; underlying source claims keep their own states. | The interpretation declares a refresh condition tied to input freshness, method version, and purpose; stale inputs make staleness visible. | Final means the named derivation run or review is complete; changed inputs, correction, dispute, revocation, or a new method can reopen or supersede it. |

## State interaction

Several states may apply at once. An expired claim may also be disputed; a superseded claim may later receive a correction; a reviewed outcome may be final within its appeal process and still be revoked for a later-discovered process failure. Interfaces must not compress these into one ambiguous active/inactive flag.

When a lifecycle event changes a graph edge, assessment, standing result, or rating input, dependent outputs are marked stale and reconsidered rather than silently carried forward. A dependency change creates an update obligation, not a fictional guarantee of convergence. Generated, delivered, acknowledged, failed-notice, stale, invalidated, refreshed, and deleted projection states follow [projection lifecycle delivery](../trust/projection-lifecycle-delivery.md). Lost, orphaned, or compromised authority uses the states in [retention, erasure, and exit](../passport/retention-erasure-and-exit.md). A continuity-aware returning subject creates a new [participation epoch](../architecture/participation-epoch-lifecycle.md). Erased, withdrawn, revoked, or otherwise terminal claim material keeps that disposition. A surviving claim object remains attached to the canonical `SubjectId` with original protected origin attribution, provenance, and lifecycle, but its prior eligibility, presentation, standing, consent, recipient relationship, and membership authority do not resume; reuse requires fresh current decisions. An apparently new person or account enters create-or-bind review; unresolved continuity becomes provisional, suspected-duplicate, or contested and cannot target old claims or gain unrestricted portable influence. Dispute behavior follows [due process](dispute-due-process.md). The rules for source independence and claim authority remain those in [evidence kinds](./evidence-kinds.md) and [authority and claims](./authority-and-claims.md).

The semantic matrix remains draft until erasure, source-loss, and dispute journeys verify that no kind needs a distinct lifecycle event or exception.
