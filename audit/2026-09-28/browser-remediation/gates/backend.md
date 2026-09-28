# backend acceptance gates

- [x] backend-1: Durable business history commits atomically, scopes and paginates correctly, survives restart and replay pruning
  EVIDENCE: ../evidence/history-atomic-rollback.json; history-pagination-scope-replay.json; history-cursor-restart.json; history-after-replay-prune.json; legacy-receipt-replay.json. Final independent review: no unresolved findings.

- [x] backend-2: Registration archive and single-use status proof persist with expiry, key binding, replay protection and no existence leak
  EVIDENCE: ../evidence/status-proof-live.json; registration-retry-refused-expired.json; backup-restore-api.json; final-upgrade.json. Validated domain/key/time rejection, concurrent one-use, restart, archive expiry and original-file status after workload disablement.

- [x] backend-3: Authoritative client inventory and backwards compatible registration retries
  EVIDENCE: ../evidence/B15-approved-inventory.json; registration-retry-refused-expired.json. Fresh browser approval appears in authoritative inventory; timestamp-only replay succeeds and semantic changes refuse.

- [x] backend-4: Migration grants, store/service contracts and backend tests pass (API/client/OpenAPI delegated to backend-api)
  EVIDENCE: ../evidence/rust-checks.json; process-checks.json; service-integration-final.log. 963 workspace library tests, 64 service integration tests, 54 PostgreSQL tests and exact migration/grant probes pass.

Service-side checks for these gates include retention-bound list/detail reads, typed registration
timestamp replay, semantic archive/history upgrade backfill, and exact conflict verification. The
adapter-side checks cover atomic late-failure rollback, bounded cleanup, cursor lookahead, and the
PostgreSQL pending-to-decision archive transition.
