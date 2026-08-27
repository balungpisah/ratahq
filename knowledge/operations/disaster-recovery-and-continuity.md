---
type: Operations Model
title: Disaster recovery and continuity
description: Owned backup, restoration, regional failure, continuity, and provider-exit contracts with rehearsed evidence.
tags:
  - operations
  - recovery
  - continuity
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Disaster recovery and continuity

Recovery means restoring trustworthy service, not merely starting processes or opening a database. RataHQ must recover authorization, identity boundaries, ledger integrity, deletion/revocation state, derivation dependencies, delivery state, audit evidence, and safe refusal behavior as one reconciled system.

## Business impact and recovery tiers

The continuity owner maintains a business-impact analysis for each journey and dependency. It names consequence, maximum tolerable disruption, minimum safe service, data-loss impact, recovery order, staffing/vendor dependencies, and communication obligations. From that analysis, the accountable owner approves:

- **RPO:** maximum tolerable loss measured at the authoritative commit boundary, separately for ledger facts, identity/link state, authorization/policy, audit, delivery state, and rebuildable derivatives;
- **RTO:** maximum time to restore the minimum safe capability and separately the full capability;
- restoration dependency order and manual operating limits;
- the failure domains covered, including process, zone, region, account/control plane, credential/key service, network, operator error, corruption, ransomware, and provider loss.

Different data classes may have different RPO/RTO, but their composition cannot create an incoherent state. If authorization/revocation or deletion state is less current than evidence or projections, person-level reads and derivations remain unavailable until reconciliation.

## Backup contract

The backup inventory names every authoritative store, configuration/policy repository, key dependency, audit stream, schema/version registry, object store, queue state that cannot be reconstructed, and restoration metadata. For each it records owner, scope, cadence, consistency boundary, encryption/custody, isolation, immutability where needed, retention, residency, integrity check, deletion propagation, and restore order.

Backups are protected from production credentials and routine tenant/application access. Backup success means the expected recoverable set is present and cryptographically/internally verified—not that a job exited zero. Unrecoverable derivatives are documented as rebuildable with tested source availability and bounded rebuild time. Legal hold and erasure behavior follow the data-governance contract; disaster recovery cannot become a hidden indefinite-retention path.

## Restore and reconciliation

Every restore uses a versioned runbook and clean recovery environment. Verification includes schema compatibility, counts and checksums, ledger sequence/causal invariants, identity-binding uniqueness, authorization/revocation/deletion precedence, audit continuity, reference integrity, projection invalidation, queue deduplication, tenant isolation, and sampled end-to-end semantics. The restored system remains isolated until independent verification signs the exact recovery point.

Events accepted after the recovery point are replayed only from authenticated, idempotent sources with conflict handling. If their completeness is unknown, the affected evidence/projection stays unavailable. Results issued from lost or corrupted state are identified for invalidation, recipient notice, and remedy rather than silently regenerated.

## Disaster and regional failure

The disaster plan names incident command, technical recovery lead, security/privacy lead, tenant/user communications owner, decision authority, alternate communications, access prerequisites, and vendor escalation. It defines detection, declaration, containment, failover, restore, reconciliation, validation, reopen, and post-incident transitions.

Regional or control-plane failover is not assumed safe because data replicas exist. Rehearsal proves routing, identity and policy consistency, key/secret access, clock uncertainty, capacity under lost-domain load, external callback behavior, audit continuity, and prevention of split-brain writes. If consistency cannot be established, RataHQ provides a reduced read-only mode only where freshness and consequence policy permit; otherwise it returns unavailable/refusal and emits no propagation or rating.

## Provider exit and continuity

Every critical provider has an exit dossier: exported data/configuration formats, ownership and deletion rights, cryptographic/key dependencies, network/domain/DNS control, replacement interface, egress time and cost, support termination window, contract/SLA evidence, substitute or safe shutdown path, and a periodic portability rehearsal. Provider bankruptcy, account suspension, regional withdrawal, price shock, API retirement, and irrecoverable lockout are separate scenarios.

If no equivalent replacement exists, continuity is a controlled capability retirement: stop new dependency, preserve export/appeal/notice duties, invalidate outputs that cannot be refreshed, and complete verified deletion/retention obligations. Multi-provider operation is not required unless its added failure modes and cost are justified by the business-impact analysis.

## Rehearsal programme

Tabletop exercises test authority, communications, and decision paths. Technical exercises restore from real backup artifacts into an isolated clean environment. Full continuity exercises include dependent services, identity/authentication, callbacks, traffic/capacity, and user-visible behavior. Scenarios rotate across accidental deletion, logical corruption discovered after backup, credential/key loss, region outage, provider exit, and prolonged partial failure.

Each rehearsal has a timestamp, exact build/configuration/data class, recovery point, elapsed milestones, achieved RPO/RTO, missing evidence, unsafe actions prevented, observed data loss, follow-up owner/deadline, and independent reviewer. Passing one scenario does not validate untested failure classes.

NIST SP 800-34 Rev. 1 describes contingency planning as a lifecycle connecting business-impact analysis, preventive controls, recovery strategies, plan development, testing/training, and maintenance ([official publication](https://csrc.nist.gov/pubs/sp/800/34/r1/upd1/final)). It is guidance for US federal information systems from 2010, not a RataHQ certification or a current vendor architecture; RataHQ adopts the evidence lifecycle while deriving its own consequence tiers and legal obligations.

## Required production evidence

| Accountable owner | Required artifact/evidence | Verification gate | Release-blocking failure / rollback | Lifecycle state |
| --- | --- | --- | --- | --- |
| Continuity owner | Business-impact analysis, tiered RPO/RTO, dependency/recovery order | Governance approval and annual/material-change review | Journey cannot launch above proven recovery tier | `documented → implemented → integrated → production-validated → retired` |
| Data/recovery owner | Backup inventory, successful artifact checks, clean restore and reconciliation report | Restore reaches coherent state within RPO/RTO | Keep service isolated/unavailable; repair or restore earlier point | same lifecycle |
| Incident commander | Disaster/regional exercise evidence and communication record | Failure-domain rehearsal with independent observer | Disable affected region/capability; invoke safe shutdown | same lifecycle |
| Vendor owner | Provider-exit dossier, export and replacement/shutdown rehearsal | Portability evidence fits exit window | Freeze dependency expansion; retire or replace provider | same lifecycle |

Production validation requires a successful, timed restore and at least one representative continuity/failover or safe-shutdown exercise using the released architecture and real backup format. Backup-job status, a document, or a provider assurance report alone is not production evidence.

## Release-blocking failures

Release is blocked when an authoritative store is absent from inventory; RPO/RTO is unowned; restore has never been verified; restored revocation/deletion state can lag person data unsafely; recovery requires unavailable credentials or undocumented individuals; regional failover can split writes; capacity under failure is unknown; communications lack an owner; or a critical provider has neither exit nor safe-retirement evidence. During doubt the result is unavailable, never reconstructed as low trust or converted into propagation/rating.

## Technology-selection boundary

This card does not require a cloud, region count, database replication mode, backup product, or orchestration platform. Technology selection follows the approved impact analysis and must prove consistency, isolation, recoverability, portability, clock, capacity, and erasure behavior through rehearsals.

## Related concepts

- [Retention, erasure, and exit](../passport/retention-erasure-and-exit.md) constrains backup and retirement behavior.
- [Claim lifecycle](../evidence/claim-lifecycle.md) governs invalidated or superseded evidence.
- [Projection lifecycle delivery](../trust/projection-lifecycle-delivery.md) governs stale output and notices.
- [Operational ownership and support](operational-ownership-and-support.md) defines incident roles and runbooks.
