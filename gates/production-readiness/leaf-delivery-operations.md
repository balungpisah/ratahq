# Gates: reliability, delivery, verification, and operations

Scope: Measurable operational, delivery, quality, recovery, and lifecycle evidence required before production use.

- [x] O1: Service levels, dependency budgets, observability, alerting, capacity, overload, degradation, clock behavior, and cost controls have measurable contracts.
  CHECK: test -f knowledge/operations/reliability-observability-and-capacity.md && rg -n 'SLI|SLO|dependency|metric|trace|log|alert|capacity|overload|degrad|clock|cost' knowledge/operations/reliability-observability-and-capacity.md
  EXPECT: Reliability and observability evidence are explicit.
  EVIDENCE: Parent replay: `O1_OK`; measurable service, dependency, telemetry, alerting, capacity, overload, clock, and cost contracts are present.

- [x] O2: Deployment, configuration, feature flags, schema/data/model migrations, compatibility, canarying, rollback, and emergency change have rehearsed evidence gates.
  CHECK: test -f knowledge/operations/deployment-configuration-and-change.md && rg -n 'deployment|configuration|feature flag|migration|compatib|canary|rollback|emergency' knowledge/operations/deployment-configuration-and-change.md
  EXPECT: Change safety and reversal behavior are explicit.
  EVIDENCE: Parent replay: `O2_OK`; deployment, configuration, migration, compatibility, canary, rollback, and emergency-change evidence are explicit.

- [x] O3: Backup, restore, disaster recovery, business continuity, regional failure, provider exit, RPO, RTO, and restoration verification are owned and rehearsed.
  CHECK: test -f knowledge/operations/disaster-recovery-and-continuity.md && rg -n 'backup|restore|disaster|continuity|region|provider|RPO|RTO|rehears' knowledge/operations/disaster-recovery-and-continuity.md
  EXPECT: Recovery evidence and failure boundaries are explicit.
  EVIDENCE: Parent replay: `O3_OK`; backup, restore, disaster, continuity, regional/provider failure, RPO/RTO, and rehearsals are explicit.

- [x] O4: Verification covers static analysis, unit/property/integration/contract/end-to-end tests, real dependencies, privacy/security/adversarial tests, performance, migration, restore, and test-evidence quality.
  CHECK: test -f knowledge/operations/verification-and-test-evidence.md && rg -n 'static|unit|property|integration|contract|end-to-end|real dependenc|privacy|security|adversarial|performance|migration|restore|test evidence' knowledge/operations/verification-and-test-evidence.md
  EXPECT: Test layers and anti-theater rules are explicit.
  EVIDENCE: Parent replay: `O4_OK`; static through end-to-end, real-dependency, adversarial, performance, migration, restore, and evidence-quality tests are explicit.

- [x] O5: CI/CD and supply-chain controls cover review, reproducible builds, dependency provenance, SBOM, signing, scanning, isolation, promotion, attestations, and rollback.
  CHECK: test -f knowledge/operations/software-supply-chain-and-delivery.md && rg -n 'CI|review|reproducible|provenance|SBOM|sign|scan|isolat|promotion|attestation|rollback' knowledge/operations/software-supply-chain-and-delivery.md
  EXPECT: Supply-chain and delivery evidence are explicit.
  EVIDENCE: Parent replay: `O5_OK`; CI/CD, review, reproducibility, provenance, SBOM, signing, scanning, isolation, promotion, attestation, and rollback are explicit.

- [x] O6: Operational ownership covers runbooks, on-call, escalation, support, status communication, vendor dependencies, training, access review, maintenance, deprecation, and retirement.
  CHECK: test -f knowledge/operations/operational-ownership-and-support.md && rg -n 'runbook|on-call|escalat|support|status|vendor|training|access review|maintenance|deprecat|retire' knowledge/operations/operational-ownership-and-support.md
  EXPECT: Human and vendor operations are explicit.
  EVIDENCE: Parent replay: `O6_OK`; runbooks, on-call, support, vendors, training, access review, maintenance, deprecation, and retirement are explicit.

- [x] O7: The canonical readiness checklist names all domains, owner, evidence, gate, failure/rollback, state, exceptions, expiry, and re-review while prohibiting documentation-only readiness claims.
  CHECK: test -f knowledge/operations/production-readiness-checklist.md && rg -n 'Product and governance|Architecture|Security and privacy|Data|Reliability|Delivery|Verification|Operations and support|Compliance|Retirement|Owner|Evidence|Gate|Failure|State|Exception|Expiry|Re-review|documentation.*not.*production' knowledge/operations/production-readiness-checklist.md
  EXPECT: The readiness ledger is complete and completion semantics are honest.
  EVIDENCE: Parent replay: `O7_OK`; the integration-expanded 40-row checklist has all domains and required fields, rejects documentation-only readiness, and preserves explicit inapplicability.
