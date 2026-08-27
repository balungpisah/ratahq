---
type: Contract
title: Projection and selective disclosure
description: Purpose-bound projection packages minimize disclosure while keeping source authority, lifecycle, verification, delivery, and cryptographic mechanisms distinct.
tags:
  - architecture
  - projections
  - selective-disclosure
  - privacy
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Projection and selective disclosure

A projection is a rebuildable, recipient- and purpose-bound view over authorized authoritative state under the [ledger, graph, and projection runtime](ledger-graph-and-projection-runtime.md). It is not a new source of truth, a whole-person credential, or a durable grant. The projection module owns disclosure selection from an already eligible result, minimization, packaging, freshness, and delivery preparation; Graph eligibility and derivation owns the separately authorized eligibility-selection and execution phase records; the evidence ledger continues to own accepted claims and lifecycle relations; the [recipient assurance evidence and lifecycle module](recipient-assurance-evidence-and-lifecycle.md) owns recipient and downstream-processor control evidence and assessment state; policy/grant owners continue to own requirements and decisions; and [information-flow enforcement](information-flow-and-disclosure-enforcement.md) mediates every effect.

## Distinct artifacts and authority

| Artifact | Meaning and owner | Never means |
| --- | --- | --- |
| **Authoritative claim** | A claimant's scoped assertion and lifecycle record, owned by the evidence ledger under [authority and claims](../evidence/authority-and-claims.md). | Factually true merely because its provenance, signature, or credential status verifies. |
| **Recipient assurance record** | Current scoped recipient/downstream-processor control evidence, verification, independent assessment, lifecycle, revisions, and watermarks, owned by Recipient assurance evidence and lifecycle. | A policy requirement, proposition permit, self-approved material/high assurance, or proof of future compliance. |
| **Recipient assurance decision** | One immutable Authority-module decision comparing an exact Assurance requirement with exact current assurance revisions/watermarks for one complete reliance proposition. | Recipient control evidence, a reusable grant, or permission after a material revision/watermark changes. |
| **Projection package** | A canonical, minimized assembly of authorized claims, derivations, restrictions, lineage, freshness, and explanation references for one recipient, purpose, and reliance proposition. | Source truth, a grant for another purpose, or an immortal copy of source payloads. |
| **Verifier presentation** | A disclosure rendered from one package for one verifier interaction, possibly revealing claims, predicates, or proofs. | The package itself, universal identity, recipient authority, consent, or factual truth. |
| **Receipt** | Evidence that a named delivery, acknowledgement, status check, or explicitly self-reported use event occurred under a versioned contract. | Proof of unobserved use, comprehension, compliant use, deletion, or human forgetting. |
| **Notice** | A lifecycle message about correction, expiry, revocation, erasure, invalidation, refresh, breach, or changed restrictions. | Delivery, acknowledgement, compliance, or retroactive erasure unless the corresponding states are separately established. |

An **explanation** is another distinct artifact governed by the [contextual explanation contract](contextual-explanation-contract.md). A verifier may receive a presentation and no deeper explanation, or an authorized explanation through a separate decision. A receipt and Notice carry only the minimum content needed for accountability and lifecycle handling; neither becomes a shadow projection.

## Projection seam and request

The projection module exposes one external seam: given an authenticated presenter, subject context, named recipient, governed purpose, complete reliance proposition, consequence class, requested claim or predicate set, selection regime, freshness requirement, delivery mode, explanation need, authorization references, exact Assurance requirement and assurance-decision identities, and the recipient/processor aggregate revisions plus assurance/invalidation watermarks evaluated by that decision, return one versioned **Projection package** or a typed `deny`, `challenge`, or `unavailable` result.

The recipient, purpose, reliance proposition, decision informed, and assurance package are fixed before the eligibility-selection authorization is sealed and therefore before protected source selection, derivation, disclosure selection, or proof generation. A later recipient, downstream-processor set or scope, assurance revision/watermark, broader purpose, changed predicate, comparison, model feature, or onward transformation is a new request, a new assurance decision, and a new four-phase selection/derivation chain. The module cannot create claim, identity, recipient, community, consent, control evidence, assessment, eligibility, or policy authority to satisfy a request.

## Projection package contract

A package records:

- opaque package/version and subject-presentation reference scoped to the recipient and purpose, without exposing canonical identity or hidden links; protected internal lineage to the exact `PersonContinuityRoot`, `PersonControlRisk`/required `ControllerGrant`, applicable `IdentityResolutionCase`, consumed `PersonDataDisposition` revisions/person invalidation epoch, active `ParticipationEpochId`/revision/invalidation position and, where application-mediated, originating `MembershipId`/membership/binding epochs that authorized this package;
- named recipient, presenter, application/tenant, purpose, reliance proposition, consequence class, assurance package, Assurance requirement and assurance-decision identities, exact recipient/processor assurance revisions and assurance/invalidation watermarks, grant and policy versions, creation time, expiry, and maximum uses;
- requested questions, disclosed fields or **Predicate** statements, permitted conclusion, disclosure-selection regime and frame, and explicit omission boundary that does not hint at hidden content;
- referenced Authoritative claim IDs/versions and lifecycle state; source and processed watermarks; immutable `EligibilitySelectionSpecification`, immutable realized `EligibilitySnapshotRecord`, immutable linked `DerivationSpecification`, and immutable linked `DerivationRunRecord`/`ResultManifest` identities/digests; semantic, vocabulary, mapping, selection-procedure, method, and output-schema versions; uncertainty and known authorized gaps;
- the [four trust outputs](../trust/trust-outputs.md) as separate typed fields when present: Common standing, recipient-relative trust, evidence sufficiency, and bounded substantive assessment—never one unlabeled rank, color, or score;
- source integrity and verification claims with their exact limits; information-flow restrictions; explanation envelope; retention, onward-use, transformation, refresh, contest, remedy, and Notice obligations; and
- package lifecycle, delivery mode, current-status location or procedure where applicable, adapter profile if used, and dependency/invalidation references.

The package is a materialized view. Correction, dispute, revocation, expiry, erasure, source loss, participation exit/re-entry, membership terminalization/succession, linkage change, policy/grant/Assurance-requirement change, recipient or processor evidence/assessment change, reviewer withdrawal, processor addition/removal, breach, suspension, repair, retirement, selection-procedure or method withdrawal, phase-artifact invalidation, or key/profile retirement can invalidate it. A successor participation epoch or membership never makes a predecessor package current. A newer material assurance or selection invalidation watermark makes the package and any queued delivery stale before reassessment completes. Controlled copies are deleted, restricted, or regenerated from surviving authoritative state and versioned artifacts through a new four-phase chain. If required source payload, selection/design lineage, selector artifact or method artifact has been legitimately erased, the package is not replayed from an audit digest, old snapshot, graph or run result; it becomes invalidated or unavailable with the minimum authorized tombstone and notice.

Package validity is multi-dimensional: source authenticity, claim lifecycle, derivation reproducibility, disclosure authority, current recipient/processor assurance revisions and watermarks, purpose compatibility, selection meaning, and freshness are reported independently. A package may remain authentic as a historical byte sequence after its grant, claim, assurance evidence, assessment, or processor scope changes; that authenticity does not make current use valid. Consent or another processing basis is referenced from its authoritative owner and evaluated for this release, never minted by package construction. The assurance decision and delivery receipt are likewise references or observations, never promoted into assurance evidence.

## Trust-output mode restrictions

Common standing remains system-common for its exact manifest: viewer identity and local history cannot change the value. Person-level access still requires an expiring, nontransferable, subject-presented grant for one named authenticated Advisory viewer and subject. Packages prohibit participant enumeration, identifier lookup, reverse search, grant reuse, unnamed delegation, bulk access, republication, scraping, systematic shortlisting, and use as a preliminary filter for a material opportunity. If the complete surface is not `limited-reversible`, Common standing is unavailable rather than strengthened with a disclaimer.

Recipient-relative trust is bound to the named recipient's authorized roots and relevant direct experience and cannot be compared with another recipient's private view. For `material-controlled` or `high-consequence` use it satisfies both runtime and development [Common independence and design lineage](../trust/common-independence-and-design-lineage.md); a package cannot hide Common dependence behind a selective presentation. Evidence sufficiency returns only sufficient, limited to a narrower question, or not answerable from authorized evidence without an adverse omission signal. Bounded substantive assessment identifies its accountable interpreter, exact question, method, evidence, conclusion, uncertainty, lifecycle, and contest route. No package lets one mode borrow another's authority.

## Selective-disclosure adapter

The **Selective-disclosure adapter** is a replaceable internal adapter at the presentation seam. It accepts an authorized package, exact disclosure plan, verifier binding, freshness material, and challenge context; it returns a Verifier presentation plus adapter-verification material or a typed failure. It may implement selective-claim revelation, predicates, unlinkable-showing techniques, holder binding, or another approved mechanism.

The adapter does not resolve identity, admit claims, decide truth, collect consent, authorize the verifier, select the purpose, widen disclosure, compute trust, or classify consequence. It cannot make an unauthorized disclosure permissible. A cryptographic proof can establish only the statements encoded by the selected scheme under its keys, algorithms, issuers, status inputs, and threat model; it does not establish that an underlying assertion is accurate, complete, current beyond its status contract, fairly obtained, or appropriate for reliance.

Holder or presenter binding proves only the bounded control relationship defined by the adapter profile and ceremony. It does not by itself establish biological personhood, sole control, account continuity, legal identity, claim subject attribution, or authority to act for the subject. Those facts, when needed, come from their owning modules and remain separately visible in the verification result.

The **Non-cryptographic** baseline means no specialized selective-disclosure proof: it is a canonical minimized package delivered through an authenticated, access-controlled channel with ordinary source/version references, field redaction, recipient/purpose binding, expiry, status procedure, receipt, and notices. Ordinary channel and system cryptography may still protect it. It must satisfy the same authority, minimization, noninterference, freshness, lifecycle, and remedy contract. Purposes that require a selective-disclosure cryptographic property unavailable from the baseline return `unavailable`; the system never silently broadens content as fallback.

## Predicate disclosure

A Predicate presentation answers only a predeclared bounded question such as whether an authorized value lies in a range or a current lifecycle condition holds. The predicate definition, units, comparison boundary, source fields/versions, authority, time semantics, uncertainty, and permitted conclusion are part of the package. A true predicate establishes that the proof or evaluating process returned true for those encoded inputs; it does not validate the source claim or authorize an unstated inference.

Predicates are rejected when rare combinations, repeated probing, boundary searches, or interaction with public data could reconstruct protected values or membership. A predicate cannot hide that evidence sufficiency or substantive assessment was never performed, turn `not answerable` into a favorable claim, or collapse the four trust outputs. Query budgets and response behavior are recipient- and subject-scoped and non-enumerating.

## Unlinkability and correlation

**Unlinkability** is a bounded threat-model claim, never an absolute property. Presentations use the least stable subject, claim, package, key, and status references compatible with the authorized purpose. Recipient-, purpose-, and interaction-scoped identifiers and fresh presentation material are preferred when linkability is unnecessary.

**Correlation** surfaces include stable subject or claim identifiers, public keys and issuer combinations, repeated proof material, rare attributes and predicate sets, schema fingerprints, exact timestamps, lifecycle/status endpoints, explanation text, receipt identifiers, network and device metadata, verifier challenges, access patterns, errors, and timing. The package declares which parties and observations remain linkable, how colluding verifiers or issuers change the claim, and which mitigations apply. Semantic recognition by a human, recipient-held side information, or copied disclosed content can defeat technical unlinkability and is not promised away.

Hidden identity links and protected inputs remain noninterfering. They cannot choose presentation shape, proof size class, eligibility, availability, error, timing class, refresh schedule, or explanation unless that observable relation is separately authorized. Cross-presentation analytics, deduplication, abuse controls, and status checks use privacy-bounded scopes and cannot become an ambient identity resolver.

## Freshness, revocation, and replay

**Freshness** states the source watermark, package time, claim and grant lifecycle epochs, status observation time, maximum age, expiry, required recheck, and incident-triggered invalidation rule. **Revocation** distinguishes a revoked claim or credential, withdrawn disclosure authority, revoked recipient grant, retired key/profile, and invalidated projection; one status cannot impersonate another. Current status is checked within the proposition's bound before consequential use.

**Replay** resistance binds an interactive presentation to the named Verifier, audience, purpose, proposition, package version, challenge/nonce or equivalent interaction identity, session where applicable, issued time, expiry, and permitted use count. Acceptance is recorded atomically enough to enforce the declared use contract. A captured presentation cannot be accepted for a new verifier, purpose, subject, question, or decision.

The **Verifier** interface returns separate results for syntax/profile support, cryptographic or channel verification, issuer/source reference, package and status validity, recipient/purpose/challenge binding, freshness, semantic-version compatibility, and restrictions. Unknown keys, algorithms, schemas, status, policy, or required lineage produce `unavailable`; invalid proof or known prohibition produces a safe denial. Verification never returns a generic `trusted person` result.

Verification is side-effect free except for the separately authorized and auditable consumption of a nonce, use count, or receipt transition. It cannot mutate the claim, refresh a package by observation, enroll a subject, or grant the verifier future access. Status and key lookups are privacy-scoped and padded or otherwise class-bounded where required so they do not become claim, subject, issuer, or revocation enumeration surfaces.

## Crypto agility and offline use

**Crypto agility** is governed through versioned adapter profiles naming suite, parameters, key and trust-anchor scope, status mechanism, privacy properties, security level, allowed claims/predicates, issue/verify software versions, activation, deprecation, expiry, and migration evidence. Negotiation is downgrade-resistant and bound to policy. Rotation or algorithm retirement does not rewrite claims; affected presentations expire or are reissued from a newly authorized package. Parallel migration remains explicit, and unsupported security properties fail closed.

**Offline** use is allowed only when the purpose profile accepts the unavoidable revocation and Notice delay. An offline presentation carries a short visible validity window, status-as-of time, fixed verifier/purpose/proposition binding, replay controls compatible with the offline channel, and a required later reconciliation or no-reuse rule. It cannot claim current validity after its window. High-consequence use requires online freshness when the canonical assurance package says so; loss of connectivity returns `unavailable`, not cached-valid.

## Delivery, receipts, and notices

Delivery follows the modes and states in [projection lifecycle delivery](../trust/projection-lifecycle-delivery.md). Generated, delivered, acknowledged, used, transformed/delegated, update due, failed-notice, stale, invalidated, refreshed, and deleted remain distinct observations. Downstream transformation creates a separately identified dependent object and separately bound recipient/processor; it does not shed lineage or restrictions. Before a consequential delivery or refresh effect, authorization and flow enforcement verify that the bound Assurance requirement, recipient/processor revisions, assurance/invalidation watermarks, and proposition-specific decision are still current; a mismatch is `unavailable` or `assurance-insufficient`, never a receipt of compliance.

Receipts minimize payload and link to protected package references. Notices state the affected package, lifecycle event, effective time, required action, deadline, status path, safe reason, and remedy route without disclosing newly protected source content. Delivery failure blocks continued consequential use and future access as required, but RataHQ does not invent acknowledgement or remote deletion.

## Required production evidence

- Conformance fixtures for package, presentation, verification, Receipt, Notice, refusal, lifecycle, and version migration, including the Non-cryptographic baseline and every enabled Selective-disclosure adapter.
- Differential privacy tests for hidden-link and protected-input noninterference across content, predicates, proof shape/size class, identifiers, status access, errors, timing, refresh, explanation, and receipt behavior.
- Adversarial tests for cross-recipient use, challenge Replay, verifier substitution, predicate probing, correlation, colluding verifiers, stale status, revoked grants/claims/keys, downgrade, algorithm retirement, offline expiry, and restore after erasure.
- End-to-end lineage and four-phase rebuild evidence from Authoritative claim, policy/grant/Assurance-requirement versions, recipient/processor assurance revisions/watermarks and proposition decision through selection specification, realized snapshot record, derivation specification, run record/result, Projection package and Verifier presentation to Receipt or Notice, without treating a later phase, decision, receipt, graph, cache or audit record as earlier-phase authority, assurance/source evidence or payload recovery.

## Release-blocking failures

Release is blocked by a projection that becomes source truth; a package without exact recipient, processor set, purpose, proposition, selection regime, Assurance requirement/decision, assurance revisions/watermarks, freshness, lifecycle, and restrictions; a decision or receipt treated as recipient control evidence or compliance; four outputs collapsed into one signal; an adapter that decides identity, consent, truth, authority, or consequence; an unlinkability claim without threat model; an unbounded correlation surface; predicate probing; missing verifier binding or Replay defense; stale or revoked state accepted as current; downgrade or unsupported-profile fallback; offline use outside its declared class; Notice state invented from send state; or erased payload reconstructed from provenance or audit.

## Technology-selection boundary

This contract chooses artifact semantics, module ownership, adapter duties, lifecycle, failure, and verification evidence. It does not select a credential model, signature or proof suite, issuer architecture, identifier system, wallet, distributed ledger, key store, status protocol, transport, serialization, or process topology. The logical module seam does not imply a separate deployable. Selective-disclosure cryptography remains a replaceable adapter, never RataHQ identity, claim truth, consent, recipient authority, or the projection itself.
