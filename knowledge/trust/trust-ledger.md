---
type: Model
title: Trust ledger
description: The ledger is a durable history of distinct semantic objects, dependencies, and lifecycle events, not a reputation balance or technology choice.
tags:
  - trust
  - ledger
  - provenance
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Trust ledger

The **Trust ledger** records distinct semantic objects and what authorized actors asserted, observed, issued, assessed, mapped, governed, challenged, corrected, withdrew, or revoked. Its job is accountable memory and reproducible derivation. It does not decide the truth of a claim and does not store a person's standing as an authoritative balance.

## Ledger material

Material may include Events, Observations, Claims, Artifacts, Credentials, Assessments, Trust assertions, Policy events, Mappings, Derivations, community decisions, identity-linkage attestations, consent and disclosure receipts, disputes, responses, and lifecycle events. The [semantic object and dependency model](semantic-object-and-dependency-model.md) defines their distinct identities and effects. Claims use the [claim envelope](../evidence/authority-and-claims.md#claim-envelope); other objects use an envelope that declares the corresponding actor, authority, scope, dependency, time, authorization, lifecycle, and contest fields rather than pretending every object is a Claim.

A trust assertion minimally names:

- asserter and subject under declared identity scopes;
- relationship type and direction;
- domain or vocabulary concept and version;
- basis, observation boundary, and supporting evidence references;
- confidence or uncertainty if the asserter supplies it;
- creation time, represented period, and expiry or review need;
- audience, consent, use, and disclosure constraints;
- authority and conflicts of interest;
- lifecycle and contest state; and
- signature or integrity mechanism when one exists.

Negative or cautionary assertions require the same scoped authority and due process as favorable ones. Silence is not a negative edge. “Trust” cannot be granted without saying trust for what.

Every dependency names the canonical upstream semantic identity and controlling source when known. Several signatures, credentials, exports, summaries, or graph edges that repeat one upstream Observation remain dependent copies. They may improve availability or packaging, never independence. Unknown lineage is visible uncertainty rather than permission to count each wrapper separately.

## Durable does not mean immortal or append-only at any cost

The conceptual requirement is reproducible, accountable history. It does not select blockchain, event sourcing, immutable storage, or public visibility. Privacy, safety, lawful erasure, key compromise, and source withdrawal can require deletion, tombstoning, access restriction, or cryptographic erasure. A minimal lifecycle tombstone and the protected four-phase lineage—pre-selection authorization, realized eligibility record, pre-execution derivation specification, and post-execution run/result record—can retain that a dependency became ineligible without retaining unnecessary personal content. Selection replay or derivation replay may then become explicitly `unavailable-source` or `unavailable-artifact` rather than justify prohibited retention; neither an old snapshot nor a digest can reconstruct erased source.

Historical entries do not remain derivation-effective forever. Active graph views apply object-specific lifecycle, authorization, purpose, dependency, and retention rules. A corrected or revoked assertion may remain visible to an authorized auditor while contributing no current effect. Revoking a Credential changes its issuer warrant without erasing a separately witnessed Event; correcting an Observation makes material dependent Assessments stale or review-required without rewriting their authors' conclusions.

Exit is a Policy event that ends future person-level eligibility for the canonical `SubjectId` under its manifest. Re-entry is a later, distinct participation-epoch Policy event under [re-entry after exit](re-entry-after-exit.md), not deletion of Exit. It names activated application memberships/aliases, renewed permissions, and fresh eligibility decisions. An apparently new signup whose human continuity is unresolved receives a provisional or suspected-duplicate identity event, not an unrestricted second-person Admission. Old subject-controlled material, consent, standing, and recipient relationships do not reactivate by implication; independently surviving claims retain their own provenance and require a new derivation decision.

## Admission

Syntactic validity and authenticated origin are insufficient for admission. The assertion also needs a legitimate purpose, scoped authority, minimal content, known vocabulary status, contest path, and an honest evidence class. RataHQ may quarantine unsupported or dangerous material without converting quarantine into a judgment about the subject.

The [typed trust graph](typed-trust-graph.md) is derived from eligible ledger material. This separation makes re-derivation possible when evidence, dependencies, mappings, anchors, identity policy, or other policy changes, without requiring any particular ledger technology.

## Typed contribution claims and lossless Passport views

Edge applications submit typed claims with their complete claim envelope and lifecycle, not an
`affirmative` or `adverse` `uint32` attached to a subject pair. A pair count collapses who spoke,
what kind of evidence they supplied, the bounded activity and domain, their authority and vantage,
the consent and contest path, time, dependency, and current lifecycle state. That loss makes the
count incapable of serving as authoritative ledger material and makes silence especially easy to
misstate as adverse evidence.

The supported purpose-bound Passport projection preserves a lossless page of `signals`, each
containing its typed `claim`, lifecycle `state`, and `finalized` flag. Its `counts_by_type` maps
each platform-declared `signal_type` to `{active, disputed}` over the full authorized selection,
not merely the current page. Finalized-active claims count as active; disputed signals stay
visible without active credit. Withdrawn, revoked, corrected, superseded, and expired payloads
are excluded. Stable tenant/application/claim-key ordering and opaque `next_cursor` values
support pagination, including colliding local IDs, without reducing the record to fixed domain counts.

This is an owner-presented view bound to the authenticated tenant/application, subject, grant,
purpose, recipient, and period. The query window must overlap each claim's consent period, and
the activity timestamp must lie within that consent period. Missing records do not imply
inactivity or non-disclosure. Reviewed safety reports remain typed claims restricted to their
authorized safety purpose, not “adverse” edges. The authoritative record remains the typed claim
and its lifecycle events; neither type counts nor downstream selections become a universal
person score or a reverse admission path for pair integers.

The subject coordinate is an active application-scoped membership handle resolved by the
service-owned IdentityRegister. Trusted operator provisioning is separate from workload
authentication. Sharing between applications is not published: naming another application as a
source is refused. Once it is published, a selected source application contributes only when that
source registered a matching standalone owner-presentation grant for its active membership handle.
Shared person continuity or a source claim's consent fields alone never widen disclosure.
Authorization is checked again before releasing a fetched page.
