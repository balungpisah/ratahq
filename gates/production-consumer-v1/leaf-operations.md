# Gates: operational packaging and readiness truth

Scope: Package the local release candidate and document only evidence-backed readiness and external release dependencies.

- [x] O1: Versioned configuration validates PostgreSQL URL, listener, public issuer/audience, custody references, genesis/bootstrap digests, limits and shutdown; secrets are neither defaulted nor logged.
  CHECK: scripts/production-consumer/check-config.sh
  EXPECT: PRODUCTION_CONSUMER_CONFIG_OK
  EVIDENCE: `scripts/production-consumer/check-config.sh` exited 0 and printed `PRODUCTION_CONSUMER_CONFIG_OK` after the bounded exact-package/bootstrap integration.

- [x] O2: Deployment assets run as non-root with a read-only filesystem where applicable, health/readiness separation, bounded shutdown, explicit database migration and least-privilege role guidance.
  CHECK: scripts/production-consumer/check-packaging.sh
  EXPECT: PRODUCTION_CONSUMER_PACKAGING_OK
  EVIDENCE: `scripts/production-consumer/check-packaging.sh` exited 0 and printed `PRODUCTION_CONSUMER_PACKAGING_OK`; it built the locked release binary and Docker build validation reported no warnings.

- [x] O3: Runbook covers genesis, startup, token/client rotation, monitoring, poison/conflict response, backup/restore quarantine, restart rehearsal and rollback without claiming actual production evidence.
  CHECK: scripts/production-consumer/check-runbook.sh
  EXPECT: PRODUCTION_CONSUMER_RUNBOOK_OK
  EVIDENCE: `scripts/production-consumer/check-runbook.sh` exited 0 and printed `PRODUCTION_CONSUMER_RUNBOOK_OK`; its destructive mutation deletes the restore heading and is refused.

- [x] O4: Readiness evidence names every locally closed gate and only genuine external dependencies: real deployment evidence, independent custody/approval, provider/ingress integration, external security/privacy review and governed release admission.
  CHECK: scripts/production-consumer/check-readiness.sh
  EXPECT: PRODUCTION_CONSUMER_READINESS_OK
  EVIDENCE: `scripts/production-consumer/check-readiness.sh` exited 0 and printed `PRODUCTION_CONSUMER_READINESS_OK`; its mutation removes ingress integration and is refused.

- [x] O5: The binary emits the telemetry the runbook tells operators to monitor: structured request/lifecycle logs over a closed field set, a Prometheus exposition whose labels are bounded to route templates and the closed problem vocabulary, per-component readiness gauges, a wall-clock step monitor that withdraws readiness and exits nonzero, and alert rules that reference only exported series.
  CHECK: scripts/production-consumer/check-observability.sh
  EXPECT: PRODUCTION_CONSUMER_OBSERVABILITY_OK
  EVIDENCE: 2026-09-03 `scripts/production-consumer/check-observability.sh` exited 0 and printed `PRODUCTION_CONSUMER_OBSERVABILITY_OK`: the layer-order, label-bound and unexported-metric mutation controls refused, `promtool check rules` (prom/prometheus:v3.5.0) accepted all 16 rules, and the five named telemetry/clock/client units each passed exactly once. The J3 and J6 process runs of the same date emitted `database-health-changed`, `service-poisoned`, `shutdown-begin{reason=poisoned|signal}` and per-request `http-request` lines with route templates and problem codes only.
