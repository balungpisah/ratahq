# Gates: two-live-tenant consumer isolation

Scope: Prove two independently authenticated live tenants through bounded exact startup-approved packages, without ambient cross-tenant administration.

- [x] M1: Startup validates a bounded, unique set of exact onboarding packages and every package is independently one-use.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test consumer_service_journey bounded_onboarding_packages_are_exact_and_one_use -- --exact 2>&1 && echo PCV1_M1_OK
  EXPECT: PCV1_M1_OK
  EVIDENCE: 2026-08-31 final workspace passed bounded exact one-use onboarding packages.

- [x] M2: One owning service creates two approved tenant/application packages and authenticates both clients while deriving every tenant coordinate server-side.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test consumer_service_journey two_live_tenants_are_mutually_isolated -- --exact 2>&1 && echo PCV1_M2_OK
  EXPECT: PCV1_M2_OK
  EVIDENCE: 2026-08-31 final workspace passed the two-live-tenant owning-service test.

- [x] M3: Cross-tenant lookup, operation replay, idempotency collision and lifecycle targeting are mutually non-enumerating and cannot mutate either tenant.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test consumer_service_journey cross_tenant_replay_and_management_refuse_without_mutation -- --exact 2>&1 && echo PCV1_M3_OK
  EXPECT: PCV1_M3_OK
  EVIDENCE: 2026-08-31 final workspace passed cross-tenant replay/management refusal without mutation.

- [x] M4: The spawned-process PostgreSQL journey proves both tenants before and after process restart without maintenance or database setup paths.
  CHECK: scripts/production-consumer/process-journey.sh
  EXPECT: PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK
  EVIDENCE: 2026-08-31 independent spawned-process rerun passed all three tests and emitted `PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK`.

- [x] M5: One valid client exhausting its operation, assertion-replay and token shares cannot consume another tenant's reserved bounded capacity, before or after restart.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test consumer_service_journey per_client_retention_shares_survive_restart_and_isolate_noisy_neighbors -- --exact 2>&1 && echo PCV1_M5_OK
  EXPECT: PCV1_M5_OK
  EVIDENCE: 2026-08-31 final workspace passed operation/assertion/token saturation isolation before and after restart.
