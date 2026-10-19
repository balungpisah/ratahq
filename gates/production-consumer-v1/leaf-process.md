# Gates: real process and PostgreSQL journey

Scope: Prove the complete consumer contract across a spawned binary and a real PostgreSQL service, including restart.

- [x] J1: One gate provisions a disposable real PostgreSQL instance, fails on unavailable database or skip output, starts the actual binary, and reports success only after all journey assertions pass.
  CHECK: scripts/production-consumer/process-journey.sh
  EXPECT: PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK
  EVIDENCE: `scripts/production-consumer/process-journey.sh` executed all exact spawned-binary tests (three at the 2026-08-31 closure; four from 2026-09-03 with J6) against its separately owned migration/runtime roles and labelled persistent volume, exited 0, and printed `PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK` with no ignored or skipped test.

- [x] J2: The journey proves startup/durable genesis, management onboarding, strict client authentication, separate authorization, tenant/application isolation and bounded control/evidence/snapshot admission.
  CHECK: scripts/production-consumer/process-journey.sh process_proves_genesis_onboarding_auth_and_bounded_isolation >/dev/null && echo PCV1_J2_OK
  EXPECT: PCV1_J2_OK
  EVIDENCE: The final J1 run executed `process_proves_genesis_onboarding_auth_and_bounded_isolation` once: 1 passed, 0 failed, 0 ignored in 5.61s, including two live tenants and lifecycle rotation/disablement.

- [x] J3: The journey proves deterministic manifest/provenance plus typed abstention, identical retry, changed replay conflict, poison-triggered nonzero exit, supervisor relaunch, independent graceful PostgreSQL/API restart and durable A/B/C recovery.
  CHECK: scripts/production-consumer/process-journey.sh process_proves_result_retry_conflict_restart_and_recovery >/dev/null && echo PCV1_J3_OK
  EXPECT: PCV1_J3_OK
  EVIDENCE: The final J1 run executed `process_proves_result_retry_conflict_restart_and_recovery` once: 1 passed, 0 failed, 0 ignored in 24.49s; the expected poison path logged nonzero refusal, then A/B/C recovery completed.

- [x] J4: Malformed, unauthorized, cross-tenant, stale, replayed assertion and production-authority-forging requests refuse, and no HTTP request or test setup uses a maintenance token or direct SQL for normal operation.
  CHECK: scripts/production-consumer/process-journey.sh process_refuses_all_negative_cases_without_bypass >/dev/null && echo PCV1_J4_OK
  EXPECT: PCV1_J4_OK
  EVIDENCE: The final J1 run executed `process_refuses_all_negative_cases_without_bypass` once: 1 passed, 0 failed, 0 ignored in 5.00s; the gate's source scan found no maintenance-token or direct-SQL normal path.

- [x] J5: Invalid public identity and overprivileged runtime posture refuse before any genesis/bootstrap write, corrected startup succeeds, and an unexpected HTTP server completion terminates the process path.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-api bin ratahq-api tests::completed_server_task_wins_the_stop_arbiter && scripts/production-consumer/process-journey.sh process_refuses_all_negative_cases_without_bypass >/dev/null && echo PCV1_J5_OK
  EXPECT: PCV1_J5_OK
  EVIDENCE: 2026-08-31 final process gate ran all three exact spawned-binary tests and emitted `PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK`; invalid issuers and migration-owner runtime posture left registry/service state absent before corrected startup. The exact server-arbiter unit passed, proving unexpected HTTP task completion wins the stop select.

- [x] J6: The runbook's restore procedure is rehearsed by the gate: one consistent dump of the live database restores into a new isolated database, the exact binary starts against it with digest-matching references, readiness follows migration and sealed-state verification, consumed assertions still refuse, reads and identical retries return byte-identical results, changed replays conflict, unknown operations are non-enumerating, a graceful restart preserves reads, and the source is untouched.
  CHECK: scripts/production-consumer/process-journey.sh process_proves_backup_restore_into_isolated_database >/dev/null && echo PCV1_J6_OK
  EXPECT: PCV1_J6_OK
  EVIDENCE: 2026-09-03 the full J1 run executed all four exact spawned-binary tests (1.86s, 20.67s, 2.44s, 2.75s; each 1 passed, 0 failed, 0 ignored) and printed `PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK`. `process_proves_backup_restore_into_isolated_database` restored a live `pg_dump` into `ratahq_process_restore_j6`, started the exact binary against it with digest-equal references, refused the consumed assertion (401 `invalid-client`), returned byte-identical result and retry bodies, refused the changed replay (409 `idempotency-conflict`), returned `operation-not-found` for an unknown id, exposed `ratahq_readiness{component="database"} 1`, survived a graceful restart with equal reads, and left the source instance's reads unchanged. This rehearses the procedure; it is not evidence about a production backup's encryption, custody or retention.

## Rejected repairs preserved by the executable gate

- Anonymous Docker publication was rejected because container restart can change the host
  endpoint. The gate binds one explicit loopback port with bounded bind-race retries and the
  process test compares the endpoint bytes before and after restart.
- A tmpfs PostgreSQL data directory was rejected because container stop/start would not prove
  durable recovery. The gate owns one labelled persistent volume and verifies its identity
  before exact cleanup.
- Treating a busy owning-service mutex as healthy was rejected. `/readyz` returns 503 while the
  service cannot be inspected, and an unresolved durable poison causes nonzero process exit;
  runtime code never clears that poison.
- Running the service as the migration owner was rejected because ownership cannot prove least
  privilege or SELECT-only migration-ledger access. The gate migrates as one owner and serves as
  a separate login with only the exact store-path table privileges.
- Recovering readiness in place after an ambiguous write was rejected. J3 requires process exit,
  supervisor-style relaunch, exact B reconciliation, fresh C, and a later independent API restart
  preserving A, B, and C.
