# Gates: supported client lifecycle

Scope: Prove that normal-path management can rotate or revoke only its own tenant's workload authority through one durable, replay-safe command.

- [x] L1: An authenticated management command rotates a target client key under expected client/key/grant epochs and immediately refuses the prior assertion and every prior token.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test consumer_service_journey management_lifecycle_rotates_and_revokes_durably -- --exact 2>&1 && echo PCV1_L1_OK
  EXPECT: PCV1_L1_OK
  EVIDENCE: 2026-08-31 final workspace consumer-service journey passed rotation and immediate old-authority refusal.

- [x] L2: Disable/revocation survives restart, exact retry returns the original result, and changed replay conflicts without advancing authority.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test consumer_service_journey lifecycle_retry_conflict_and_restart_are_exact -- --exact 2>&1 && echo PCV1_L2_OK
  EXPECT: PCV1_L2_OK
  EVIDENCE: 2026-08-31 final workspace passed durable disable, retry and conflict assertions.

- [x] L3: Cross-tenant, caller-supplied tenant/role, self-escalation, stale-precondition and unknown-target lifecycle requests fail closed without enumeration or mutation.
  CHECK: cd engine && cargo test --locked -p ratahq-service --test consumer_service_journey lifecycle_authority_is_tenant_scoped_and_fail_closed -- --exact 2>&1 && echo PCV1_L3_OK
  EXPECT: PCV1_L3_OK
  EVIDENCE: 2026-08-31 final workspace passed tenant-scoped lifecycle fail-closed assertions.

- [x] L4: The lifecycle route is present in the authoritative contract and process journey; no maintenance token, startup rewrite or direct SQL is used.
  CHECK: scripts/production-consumer/check-public-contract.sh
  EXPECT: PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK
  EVIDENCE: 2026-08-31 public-contract and process-journey sentinels passed; surface scan found no bypass.
