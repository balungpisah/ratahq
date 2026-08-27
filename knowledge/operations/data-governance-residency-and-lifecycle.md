---
type: Governance
title: Data governance, residency, and lifecycle
description: Data is inventoried, minimized, purpose-bound, provenance-preserving, region-aware, portable, and verifiably retired across source and derived stores.
tags:
  - operations
  - data-governance
  - privacy
  - lifecycle
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Data governance, residency, and lifecycle

RataHQ governs information from collection proposal through verified disposition. Storage is not authority: possession does not authorize admission, derivation, disclosure, reuse, linkage, or retention. [Passport admission and minimization](../passport/passport-admission.md), [claim lifecycle](../evidence/claim-lifecycle.md), [person-controlled disclosure](../passport/person-controlled-disclosure.md), and [retention, erasure, and exit](../passport/retention-erasure-and-exit.md) remain the semantic contract.

## Data inventory and classification

The accountable data owner maintains a processing and lineage register for canonical human records; external application memberships and principal bindings; private linkage claims; profile and contact data; claims and evidence references; credentials and assessments; community and tenant records; policy and consent/authorization events; graph edges and snapshots; projections and ratings; disputes, safety reports, and remedies; API operations and idempotency records; internal events and subscription-scoped fan-out aliases; webhook attempts and dead letters; application-delivery-owned `ControlNoticeChannel` records and former-recipient bindings; lifecycle/control-notice obligations, attempts, receipt acknowledgements, action receipts, and remedies; schema-coordinate tombstones; audit and security telemetry; exports; support records; analytics and research datasets; caches, search indexes, queues, replicas, backups, and vendor-held copies.

Each dataset and material field has a steward; subjects and affected nonparticipants; source and provenance; classification; purposes and prohibited uses; authority and lawful/legitimate basis to be assessed for each jurisdiction; tenant and identity scope; allowed derivations and disclosures; region and transfer constraints; integrity and availability needs; retention trigger and duration; erasure and hold behavior; backup treatment; export/portability rule; recipients and subprocessors; and lifecycle state.

Classification accounts for harm, not just identifiability. Private identity linkage, graph neighborhoods, negative or disputed signals, protected-trait or inferable attributes, authentication and recovery data, precise activity, safety reports, and cross-context projections receive heightened control. Pseudonymous data remains governed when it can affect or be related to a person. Public source does not mean unrestricted purpose.

## Minimization and purpose control

Collection begins with a named purpose and the least sensitive sufficient representation. The owner documents why each material field, cadence, precision, and retention period is necessary; what happens without it; and which downstream uses are prohibited. Optional data is genuinely optional, and refusal or non-disclosure does not become an adverse signal. New uses, joins, derived features, and model or graph inputs require a compatibility and authority review before processing.

Analytics, research, product experimentation, model training, and operational debugging are separate purposes rather than implied reuse rights. De-identification or aggregation claims name the transformation, attacker knowledge, re-identification and singling-out tests, small-group controls, linkage risk, review cadence, and prohibited joins. A dataset whose residual person risk is material remains governed personal or sensitive data regardless of its label.

Applications receive only data and outputs authorized for their tenant, named recipient, person, purpose, and time. No tenant can enumerate another tenant's external bindings, search for a person across applications, or infer that two application-scoped handles name the same human through counts, timing, errors, availability, graph changes, or exports. Data-quality correction preserves claimant and lineage; it never silently rewrites an independent assertion.

## Provenance and integrity

Every authoritative object records source, claimant or actor, identity/tenant context, authority, acquisition method, event and receipt time, schema and semantic version, permitted purpose, lifecycle status, and dependencies. Transformations record code or method version, parameters, policy version, input snapshot identifiers, mapping versions, output identifier, and reproducibility limits. [Semantic containment](../ontology/semantic-path-composition.md) remains enforceable through export, migration, analytics, and restore.

Integrity controls detect accidental or unauthorized mutation, duplication, truncation, replay, ordering failure, and lineage break. Correction, supersession, dispute, revocation, erasure, and expiry are explicit events or governed transformations, not unexplained in-place changes. Integrity evidence proves continuity of recorded bytes and process only within its threat model; it does not prove truth or fairness.

## Residency and cross-border control

Before a tenant, person, or dataset is admitted, a jurisdiction and residency profile resolves allowed storage, processing, support access, key custody, backup, observability, export, and subprocessor regions. The routing decision is recorded and continuously reconciled with actual resource locations and vendor commitments. Replicas, temporary processing, disaster recovery, content delivery, telemetry, support access, and vendor diagnostics count as data movement.

If a required region or transfer mechanism becomes unavailable or invalid for the selected legal posture, new affected processing and transfer stop. Existing data is contained, the accountable owner and qualified counsel assess migration or deletion, and the service returns a bounded degraded or unavailable state. RataHQ does not silently reroute data across a prohibited boundary to preserve uptime.

## Retention, erasure, hold, and exit

Retention is event-triggered and purpose-specific rather than “forever by default.” The schedule distinguishes authoritative ledger events, independently governed claims, identity bindings, raw evidence, projections, derived graph state, disclosure receipts, disputes, abuse reports, API operation/idempotency records, event fan-out and delivery attempts, former-recipient notice bindings/channels, notice obligations/attempts/receipt acknowledgements/action receipts/remedies, schema coordinates, audit evidence, telemetry, support records, exports, caches, replicas, and backups. Expiry prevents new use and begins disposition unless a documented independent duty or legal hold applies.

Public content-addressed API/schema bundles may remain as non-personal interface history. Record-level operation, event, delivery, causation, recipient, and schema coordinates may not inherit that retention. Under [API schema evolution and retention](../architecture/api-schema-evolution-and-retention.md), each receives a finite purpose-specific horizon. When retry, delivery, contest, security, or remedy still requires a remainder after detail erasure, it is an application/subscription- or application/control-notice-channel-scoped, exact-lookup-only, non-reconstructive tombstone with no canonical subject/resource, payload, evidence, internal event/operation/trace ID, precise target/controller/time, free text, or globally joinable identifier. It cannot authorize replay, linkage, graph use, analytics, or disclosure and expires or becomes unusable when its scoped lookup secret is destroyed.

Ordinary data-event authorization and lifecycle/control-notice obligation have separate retention authority. Revoking a grant ends full event catch-up but may preserve only the minimized former-recipient coordinate necessary to deliver and evidence a deletion, stop-use, invalidation, correction, or safety notice. The application delivery module owns that `ControlNoticeChannel`; its opaque `notice_channel_id` binds immutably to one application, environment, and former-recipient relation independently of every `subscription_id`, grant, client, event, and disclosure receipt. While a duty remains live, the bounded record may retain current/retired target revision, endpoint-control/recovery proof, signing profile/metadata epoch, lifecycle/expiry, stable notice identity, fresh-attempt evidence, receipt acknowledgement, action receipt, and remedy state. Access is exact, restricted, and audited. The coordinate cannot expose new data, authorize identity linkage, restore application credentials, or restore API/event/catch-up authority.

Application or ordinary-subscription deletion does not silently erase a live channel. Endpoint loss, failed endpoint revalidation, recipient-controller compromise, or unsafe DNS/certificate state suspends automation and moves the obligation into controlled recovery/operator remedy; a new target requires proof of the same immutable former-recipient binding. RataHQ signing-key compromise suspends affected attempts and preserves the stable notice identity while reissue uses a new attempt identity under a safe key. Restore reapplies channel/obligation expiry, retired target revisions, key revocation, receipt and action-remedy state before any dispatch and cannot revive a retired channel or ordinary data authority. Once every obligation, contest, remedy, and independently required accountability horizon closes, target/controller and notice detail are erased; any remaining channel-scoped disposition evidence meets the same non-reconstruction rule and becomes unusable when its scoped lookup secret is destroyed.

An erasure request resolves the person's identity and authority without coercive cross-context linkage, maps all in-scope source and derived data, distinguishes correction or unlinking from deletion, and returns an intelligible receipt describing completed, pending, refused, and retained items with reasons and review path. A legal hold is case-scoped, authorized, access-restricted, time-bounded or reviewed, and auditable; it suspends deletion only for identified material and never authorizes unrelated derivation or disclosure. Qualified counsel decides jurisdiction-specific duties.

Deletion propagates through authoritative stores, graph eligibility, materialized projections, indexes, caches, queues, analytics/features, test fixtures, replicas, exports under RataHQ control, and vendor systems. Dependency lineage triggers re-derivation or invalidation so a deleted input does not survive as an unexplained score. Previously delivered lawful information and human memory cannot be remotely erased; recipient duties, deletion notices, and remedy address that limit without pretending technical certainty.

Backups use expiry or cryptographic/disposition mechanisms consistent with recovery. When immediate item-level deletion is infeasible, the item is unavailable to ordinary restore/use, the exception and maximum persistence are declared, and restore workflows reapply tombstones and lifecycle events before service resumes. Backup retention may not become a shadow production archive.

## Export and portability

Person and tenant exports are authenticated, purpose-bound, rate-limited, encrypted in transit and at rest where appropriate, expiring, and audited. A portable export uses documented, versioned formats and includes provenance, context, lifecycle, disputes, semantic mappings, method/policy versions, units, uncertainty, and omission boundaries necessary to prevent misleading reuse. It separates subject-provided material, independent claims, RataHQ derivations, and third-party material whose disclosure is not authorized.

Export does not grant recipient authority beyond the applicable contract, and portability does not imply semantic equivalence in a receiving system. Bulk administrative export requires separately constituted authority and cannot become a people-search or cross-tenant dossier surface.

## Data-control lifecycle state

Each data control record names an accountable owner, steward/operator, dataset scope, purpose, artifact, verification gate, failure behavior, exception and expiry, and one distinct readiness state: **documented**, **implemented** in isolation, **integrated** across all source/derived/replica/vendor paths, **production-validated** with current reconciliation and exercised rights, or **retired** with processing stopped and disposition verified. Dataset lifecycle states such as active, disputed, held, expired, erased, or archived remain separate from control readiness.

Schema or purpose change, new region/vendor, lineage gap, failed rights exercise, restore bypass, or deletion residue demotes the control. This document provides no claim that a production inventory currently exists.

## Required production evidence

| Control area | Accountable owner | Required artifact or evidence | Verification gate | Failure and rollback behavior |
| --- | --- | --- | --- | --- |
| Inventory and classification | Chief/data governance owner | Field-level processing register reconciled to stores, flows, vendors, regions, and backups | Independent sampling finds no unowned material data or purpose | Stop collection/use; quarantine unknown store or flow |
| Minimization and purpose | Product data owner with privacy owner | Necessity decisions, prohibited-use rules, authorization tests, collection telemetry | Every collected/derived field maps to a current purpose and authority | Disable collection or derivation; delete unlawful/unnecessary copies after review |
| Provenance and integrity | Ledger/data owner | Lineage manifests, lifecycle-event tests, mutation/replay controls, restore checks | Material output is reproducible or explicitly bounded; no orphan derivation | Quarantine input/output, invalidate projection, re-derive from valid snapshot |
| Residency and transfer | Data governance owner with qualified counsel | Jurisdiction profiles, actual-location inventory, vendor/transfer records, routing tests | Deployed primary, replica, backup, telemetry, support, and vendor paths match policy | Stop affected transfer; contain and migrate/delete under approved plan |
| Retention, erasure, and hold | Records/privacy owner | Field-level finite schedule, hold register, rights-case receipts, deletion manifests, former-recipient channel register, schema-coordinate and control-notice dispositions, overdue-item metrics | End-to-end exercises cover source, derived, operation/event/attempt/channel/notice/receipt/remedy coordinates, application/subscription deletion, endpoint/controller and key compromise, shared-endpoint separation, cache, replica, backup restore, and vendor; tombstones fail reconstruction and cross-application joins | Suspend conflicting use; apply the minimum scoped tombstone; deny data catch-up while preserving an authorized notice duty; suspend unsafe delivery and escalate controller/operator remedy without restoring authority |
| Backup and restore | Recovery owner with data steward | Backup inventory, retention controls, tombstone replay and restored-data reconciliation | Restored system does not resurrect deleted, revoked, expired, or region-prohibited use | Keep restore isolated; replay lifecycle controls or abandon restore |
| Export and portability | Product/data owner | Format specification, authorization and third-party filtering tests, delivery/expiry audit | Export is complete for promised scope and cannot expose other application memberships or tenants | Revoke link, stop exporter, notify/contain as incident when disclosure occurred |
| Derived-data propagation | Derivation owner | Dependency graph, invalidation/re-derivation job evidence, residue scan | Source lifecycle event reaches every material derivative within declared bound | Mark derivatives stale/unavailable; stop downstream disclosure until rebuilt |

## Release-blocking failures

Production is blocked by unowned or unclassified material data; collection without a current purpose; secret use of undisclosed identity linkage; missing provenance for consequential outputs; actual residency differing from declared policy; an unassessed subprocessor or transfer; indefinite retention or a missing finite record-level schema-coordinate horizon; a tombstone that reconstructs a person, event, operation, target, recipient, or cross-application join; inability to execute or explain applicable privacy rights; a revoked grant used for ordinary catch-up; a former-recipient channel owned by no one, bound ambiguously, retained indefinitely, usable for ordinary data, or lost on application/subscription deletion; erasure that silently cancels an outstanding recipient notice duty; endpoint/key/controller compromise that delivers fail-open or silently retargets; restore that revives a retired channel or forbidden use; legal hold used as general retention; deletion that leaves active derived influence; export that omits necessary context or crosses identity/tenant boundaries; or unverified vendor disposition.

Rollback stops the new collection, join, derivation, transfer, export, or disclosure and returns to the last verified schema and purpose contract. If deletion, disclosure, or cross-border movement is irreversible, containment, notification assessment, affected-person remedy, and explicit output invalidation replace fictional rollback.

## Technology-selection boundary

This contract chooses no database, graph store, event log, lake, warehouse, region, cloud, encryption scheme, export format, privacy-enhancing technology, deletion mechanism, or backup product. Architecture must prove lineage, region routing, rights execution, restore-safe deletion, portability, and vendor exit across the selected topology. A language or data platform can make these controls easier or harder; it cannot broaden purpose or erase recipient knowledge.

## Primary references and limitations

- [NIST Privacy Framework 1.0](https://csrc.nist.gov/pubs/cswp/10/nist-privacy-framework-version-10/final) supplies jurisdiction-agnostic privacy-risk outcomes and is not legal advice or certification.
- [EU Regulation 2016/679 (GDPR), official text](https://eur-lex.europa.eu/eli/reg/2016/679/oj) is one source for principles and rights that may apply in an assessed context. It is not treated here as universal, and only qualified counsel can decide applicability and required transfer or retention mechanisms.
