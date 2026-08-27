---
type: Contract
title: Information flow and disclosure enforcement
description: Authorization and information-flow labels jointly constrain every movement, derivation, release, and operational copy of governed information.
tags:
  - architecture
  - privacy
  - information-flow
  - disclosure
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Information flow and disclosure enforcement

Within the ownership model in the [system context and module map](system-context-and-module-map.md), RataHQ enforces both **who may perform an exact operation** and **where information may flow as a consequence**. The authorization contract in [authorization and policy enforcement](authorization-and-policy-enforcement.md) supplies a necessary `permit`; secrecy and integrity labels supply an independent necessary flow decision. Neither is sufficient alone, and neither establishes that a claim is true. Purpose, named product recipient, bounded [reliance proposition](../trust/reliance-proposition.md), consequence class, and intended externally observable effect are resolved before substantive evidence is selected or ordinary product computation begins. The preliminary reads needed to constitute that packet are separately and narrowly mediated by [control metadata bootstrap and recovery](control-metadata-bootstrap-and-recovery.md); they cannot access or influence product evidence.

## Authorization and flow control

For ordinary product work, the information-flow module exposes one logical enforcement seam: given an authorized operation, labeled inputs, destination, transformation, and proposed effect, it returns `permit`, `deny`, `challenge`, or `unavailable`, plus exact obligations and a safe reason category. Its implementation may compose several mechanisms, but callers do not separately invoke a label checker, redactor, log filter, or export exception. Every ordinary product read, write, derivation, cache fill, message, observation, release, and deletion path crosses that contract.

A flow is permitted only when all of the following hold:

1. the authorization decision is current and bound to the same actor, subject, application/tenant, action, resource versions, purpose, recipient, proposition, consequence class, delegation chain, and effect;
2. the destination and every declared downstream processor satisfy the effective secrecy restrictions of all inputs;
3. the transformation preserves or explicitly changes integrity claims without overstating authority, provenance, completeness, freshness, or semantic meaning;
4. every confidentiality reduction is an authorized **Declassification** and every integrity elevation is an authorized **Endorsement**;
5. the observable result satisfies protected-input noninterference, lifecycle, residency, retention, notice, audit, and recipient-assurance obligations; and
6. the enforcement point can bind the decision to the actual effect within its freshness and revocation bound.

Missing labels, unknown policy, unsupported obligations, stale authority, indeterminate destination, or a label propagation failure returns `unavailable`. A cached positive authorization, successful signature check, authenticated actor, operational urgency, or payment never supplies the missing flow decision.

## Preliminary control reads are mediated, not exempt

Registry, authentication, narrow identity resolution, authority-fact, base-label, incident-restriction, and quarantined recovery reads occur before an ordinary product permit exists. They cross the distinct `Control-metadata access` seam rather than the ordinary product seam. That seam admits only a fixed internal system purpose, exact owner/resource digest, owner-assigned `BaseControlLabel`, named enforcement or recovery boundary, tenant/application as soon as resolved, immutable field/cardinality/observable budget, root-bundle version, freshness, and bootstrap-audit acceptance. It returns a typed `control-permit`, `deny`, `challenge`, or `unavailable` for one preliminary read.

This is not a broad control-plane exception. A control permit cannot read evidence, graph, derivation, projection, explanation, search, or product audit content; cannot authorize mutation or external effect; cannot be presented to this ordinary flow seam; and cannot use wildcard, list, fuzzy, reverse, or cross-tenant access. A subjectless context is valid only while resolving an exact application/authentication resource or an intrinsically subjectless resource; once the applicable current `ApplicationMembershipHandle` or recipient-scoped subject/alias reference is known and required, it remains bound. The complete ordinary purpose, product recipient, reliance proposition, consequence, authorization, and effective labels must exist before the first substantive input is selected.

## Secrecy labels

A **Secrecy** label describes constraints on observation and use, not merely a sensitivity rank. It carries protected subject or object scope; tenant and application isolation; permitted purpose and reliance proposition; named recipient and audience; permitted fields, transformations, and explanation depth; linkability and discoverability limits; allowed regions and processors; onward-use, model-training, export, support, retention, and expiry rules; consequence and assurance floor; and governing policy/grant versions.

Restriction sets compose by intersection: a downstream flow must satisfy every applicable restriction. A less sensitive representation is not inferred from omission or aggregation; it is a new derived object whose transformation and residual disclosure risk are evaluated. Public availability of one source does not erase purpose, affected-party, semantic, or linkage restrictions on a joined result.

The protected object includes content, metadata, existence, relationship, control event, and observable resource behavior. A zero-row result, invalidation signal, proof shape, queue priority, or cache miss can therefore carry secrecy constraints even when it contains no claim payload. Ordinary effective labels are derived from authoritative registry, identity, grant, policy, claim, recipient, and lifecycle state; callers and intermediate processes cannot self-label data into a wider flow. Before those facts can safely be assembled, each control owner assigns a conservative base label under the independently verified root schema. The preliminary guard can validate that base label without consulting the policy record it protects; later policy and incident compilation may only tighten it. A label is enforcement input, not an authority grant or source of truth, and is reevaluated when a referenced lifecycle, owner, root, label-schema, incident, or policy epoch changes.

## Integrity labels

An **Integrity** label states what can be relied on about the record and process within a declared threat model: authoritative owner; claimant, source, and authority scope; evidence kind; acquisition and attribution method; schema and vocabulary; lifecycle and dispute state; event ordering; source and invalidation watermarks; immutable pre-selection `EligibilitySelectionSpecification`/`SelectionAuthorization`; immutable realized `EligibilitySnapshotRecord` with eligible/excluded dependency digest, gaps and disposition; immutable pre-execution `DerivationSpecification`/`RunAuthorization`; linked post-execution `DerivationRunRecord`/`ResultManifest` where execution occurred; reviewer or approval lineage; freshness; and known gaps or uncertainty. Labels preserve the distinction between an authoritative claim, an authenticated copy, a selection record, and a derived interpretation. A later-phase label cannot endorse, fill, or authorize a missing earlier phase.

Integrity constraints compose conservatively. A derived object retains source lineage and cannot claim stronger scope, completeness, freshness, independence, or semantic containment than its dependencies and transformation justify. Authentication, provenance, credential validity, policy permission, an integrity seal, or a high-assurance process can support bounded origin and process claims; none makes represented content factual, fair, relevant, current, or fit for a new purpose.

Ordinary transformation propagates the conjunction of secrecy restrictions and an explicit derivation of integrity claims. It cannot drop an input from lineage merely because that input was summarized, and it cannot advertise the least-restricted input as the output label. If a transformation cannot express a faithful output label, the output is quarantined or unavailable rather than emitted as unlabeled data.

## Declassification

**Declassification** is an explicit, reviewable act that creates a less-restricted output; it never edits the source label in place. Its grant names the constituted authority, exact source versions, released fields or predicate, transformation, audience, recipient, purpose, reliance proposition, linkability, expiry, onward-use duties, residual risk, policy version, and revocation or notice behavior.

The declassifying authority must hold the relevant disclosure right for every released fact and affected party. A subject can authorize their subject-controlled private material but cannot release another claimant's protected assertion beyond that claimant's mandate; a claimant cannot release unrelated identity linkage; a recipient cannot authorize RataHQ's use; an operator cannot convert access into disclosure authority. Lower authority may narrow a release but cannot widen constitutional, legal, source, subject, third-party, or recipient-assurance limits.

Declassification is denied when the released value, proof shape, omission signal, error, timing, or explanation would reveal protected input that lacks disclosure authority. A privacy-preserving transformation may reduce exposed content, but its cryptographic validity does not constitute the authority to declassify.

## Endorsement

**Endorsement** is an explicit integrity transition asserting that a named authority performed a named review or accepts a bounded interpretation. It creates a linked claim with criteria, evidence references, reviewer authority, conflicts, method and policy versions, scope, time, expiry, contest path, and lifecycle. It does not overwrite the endorsed claim or silently raise the authority of its source.

An endorser may assert only within its constituted mandate. Delegated review cannot endorse beyond the parent grant, combine weak grants into a stronger mandate, conceal missing evidence, or turn an authentic but disputed assertion into truth. Declassification and endorsement are independent: permission to reveal does not permit endorsement, and endorsement does not permit revelation.

## Delegation and conflict separation

**Delegation** carries the narrower of the parent authority and the delegated scope across action, resource, information class, purpose, recipient, proposition, consequence, transformation, explanation depth, time, uses, region, and re-delegation. Every hop is evaluated; no delegate may substitute a recipient, extend duration, remove labels, authorize itself, or make a temporary exception durable.

Separation-of-duty and conflict policy applies to policy authorship, declassification, endorsement, recipient approval, consequential interpretation, audit review, and emergency action. Where a role is both claimant and interpreter, operator and approver, recipient and reviewer, or otherwise conflicted, the required independent authority cannot be inferred from organizational identity. Unknown or unresolved conflict yields `unavailable`; it is not hidden as lower confidence.

## Protected-input noninterference

The noninterference rule in [visibility and derivation authority](../trust/visibility-and-derivation-authority.md#protected-input-noninterference) is an information-flow invariant. If two executions are identical in everything observable to a subject or recipient and differ only in an input not authorized for that observer, their value, band, confidence, eligibility, availability, comparison membership, explanation, exclusion language, error shape, timing class, refresh behavior, and downstream action remain indistinguishable.

The authorized input-universe procedure and observable selection rules are compiled and sealed in an `EligibilitySelectionSpecification` before the selector may inspect substantive protected candidate membership. Phase 2 may read only the exact protected fields and dependencies allowed by that specification; it revalidates ordinary authorization, information flow and audit acceptance before the first substantive read and each material read/effect, then seals the realized eligible/excluded/gap record. Hidden material cannot be consulted to choose or amend the selection procedure, an output, a refusal, a slower path, an explanation, or a selection-regime label. A separately authorized Restricted process may emit only its distinct procedural decision under the canonical exception; it never annotates, tunes, or becomes an input to Common standing, recipient-relative trust, evidence sufficiency, or bounded substantive assessment.

## Enforcement across the complete path

Labels and decisions travel with protected references through **stores**, **processes**, **queues**, **caches**, **logs**, **metrics**, **exports**, **support** tools, replicas, **backups**, analytics, test fixtures, delivery workers, and external processors. Each location is inventoried as an enforcement point or an explicitly prohibited destination. Preliminary control references additionally retain their fixed system purpose, root-bundle identity, owner revision, base-label schema, observable budget, and causal chain, and are destroyed or retained only under their control purpose. Derived stores are rebuildable views of authoritative identity, registry, grant, evidence, policy, and lifecycle state; search, graph, projection, audit, and observability data never become source truth.

Controls cover direct content and inference through identifiers, counts, cardinality, pagination, errors, cache behavior, workload priority, resource exhaustion, notification patterns, and **timing**. Preliminary reads use exact non-enumerating lookups and fixed public size/status/retry/timing budgets; the caller cannot observe a control row, candidate, count, owner failure, cache hit, or which step refused. Logs and metrics use the least identifying protected reference and safe bounded categories; support access is case-bound, time-bound, separately authorized, and audited. Exports carry the same purpose, recipient, retention, onward-use, provenance, lifecycle, and explanation restrictions rather than becoming authority-free files. Restore follows the isolated, manifest-bounded root-verification and enforcement-snapshot sequence before any restored scope becomes usable.

Lifecycle changes propagate to pending work and controlled derivatives within a declared measured bound. Ordinary work is reauthorized before each substantive protected selection read, graph/output read, and external effect; selection additionally binds the read to the exact immutable selection authorization and records the observed owner revision/watermark and audit causation in the snapshot. Preliminary control results are separately revalidated against their owner, root, label, incident, audit, and freshness bounds. A changed source, rule, label, grant, assurance, lineage, artifact or invalidation watermark invalidates the affected phase and all downstream phase artifacts; no cached snapshot or run repairs it. Already delivered data follows [projection lifecycle delivery](../trust/projection-lifecycle-delivery.md), recipient notice, restriction, deletion, accountability, and remedy; it is never described as remotely forgotten.

## Audit and safe refusal

Every decision records protected references to inputs and labels, exact authorization and policy versions, source and destination zones, transformation, declassification or endorsement authority, obligations, effect identity, decision, safe reason, time, expiry, and enforcement outcome. Audit remains privacy-bounded under [audit evidence and accountability](../operations/audit-evidence-and-accountability.md); it is not an alternate evidence ledger or people-search surface.

A consequential effect is externally committed only after its required audit record is durably accepted or an independently approved emergency mode supplies the canonical bounded substitute. Audit acceptance proves recordability of the enforcement act, not correctness of its policy, transformation, or represented claim.

`deny` means a known rule prohibits the flow. `challenge` requests stronger or fresher authentication or confirmation before a new evaluation. `unavailable` means a required authority, label, dependency, freshness fact, noninterference guarantee, recipient control, or enforcement point cannot be established. Public error, latency, and retry behavior reveal no protected existence. Refusal never implies adverse hidden material and provides a contest, correction, narrower-purpose, or later-retry path only when that path is actually available.

## Enforcement limit

Technical enforcement controls systems and channels under RataHQ's or a bound processor's authority. It ends when plaintext or an intelligible presentation reaches uncontrolled human perception: **human memory**, manual transcription, photography, screenshots, and covert copies cannot be reliably revoked or inspected. A receipt proves only the bounded delivery or acknowledgement event it records, not compliant use or forgetting.

After that point, minimization, consequence-appropriate recipient selection, contractual duties, audit rights, institutional or legal controls, sanctions, notices, contest, and meaningful remedy carry the remaining burden under [recipient assurance and remedy](../trust/recipient-assurance-and-remedy.md). If those controls cannot make the irreversible exposure acceptable for the proposition, the projection is refused before disclosure.

## Required production evidence

- An information-flow inventory mapping every data class and path—including storage, computation, queues, observability, support, export, restore, and delivery—to one owner, policy decision, label rule, failure mode, and lifecycle action.
- Property and differential tests for label composition, cross-tenant and cross-purpose isolation, declassification and endorsement authority, delegation narrowing, conflict separation, revocation races, cache invalidation, and hidden-input noninterference across value, error, timing, and explanation.
- End-to-end evidence that protected selection and every external effect bind the same authorization, purpose, recipient, proposition, source versions, labels, policy version and audit identity that were evaluated, with exact four-phase identities from selection authorization through run record.
- Bootstrap tests proving owner-assigned base labels, fixed purposes and budgets, exact tenant/application binding, subjectless-context limits, non-enumeration, root/freshness/invalidation failure, audit acceptance, and the impossibility of using a `control-permit` for product data or effects.
- Restore, incident, erasure, source-loss, operator-access, export, and recipient-breach exercises showing that controlled derivatives are invalidated or rebuilt and uncontrolled receipt is handled through honest notice and remedy.

## Release-blocking failures

Release is blocked by any unmediated flow; a broad control-plane exception; a preliminary read outside the fixed bootstrap contract; substantive protected candidate inspection before a sealed selection authorization; a selection read not bound to current authorization, flow and audit; a missing or caller-invented label; authorization without flow validation; label validation without authorization; purpose, recipient, selection rules or Common lineage chosen after substantive evidence selection or product computation; a later phase used to endorse or authorize an earlier one; unauthorized declassification or endorsement; delegation expansion; unresolved conflict; a hidden input that changes any observable; a log, metric, support path, cache, export, or backup that bypasses restrictions; restored forbidden use; an unaudited consequential effect; or a claim of technical control over human memory.

## Technology-selection boundary

This contract selects information meaning, authority, propagation, failure semantics, and proof obligations. It does not select a language, process topology, lattice encoding, policy engine, type system, taint tracker, database control, queue, cryptographic scheme, confidential-computing environment, differential-privacy mechanism, or cloud. Logical module seams do not require separate deployables. Any implementation must satisfy the same testable interface and may be replaced without changing constitutional authority or claim semantics.
