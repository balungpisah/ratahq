# Gates: owning-service consumer command

Scope: Onboard applications and admit bounded trust inputs through one authenticated, authorized, idempotent service seam.

- [x] C1: The management workload consumes bounded exact tenant/application/client/workload packages and a normal client cannot self-onboard, choose a tenant/role, widen its grant or cross tenant/application context.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-service test consumer_service_journey management_onboards_and_consumers_cannot_widen_authority && echo PCV1_C1_OK
  EXPECT: PCV1_C1_OK
  EVIDENCE: 2026-08-31 final locked workspace run passed the exact management/onboarding test within the 13/13 consumer-service journey.

- [x] C2: Body, item, identifier, rational and work bounds reject before unbounded allocation or engine work; control, evidence and snapshot coordinates are service-derived and isolated.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-service test consumer_service_journey bounded_admission_and_service_derived_coordinates_fail_closed && echo PCV1_C2_OK
  EXPECT: PCV1_C2_OK
  EVIDENCE: exact CHECK passed and emitted `PCV1_C2_OK`; oversized evidence refuses before engine work and the accepted manifest coordinate equals the service-derived application id.

- [x] C3: The approved engine path deterministically derives one manifest and returns complete receipt-level admission and manifest provenance plus `propagation-not-authorized`, with no score, terminal attribution, production artifact or experimental oracle call.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-service test consumer_service_journey computation_separates_direct_evidence_from_contextual_abstention && echo PCV1_C3_OK
  EXPECT: PCV1_C3_OK
  EVIDENCE: 2026-08-31 final workspace and focused provenance runs passed deterministic manifest, complete admission audit and typed abstention assertions.

- [x] C4: Same idempotency scope/key/fingerprint returns byte-identical original result; changed meaning conflicts; stale, malformed, unauthorized and cross-context requests have stable typed refusals.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-service test consumer_service_journey retry_conflict_stale_and_isolation_outcomes_are_typed && echo PCV1_C4_OK
  EXPECT: PCV1_C4_OK
  EVIDENCE: exact CHECK passed and emitted `PCV1_C4_OK`; exact replay, semantic conflict, stale epoch, malformed token, authorized lookup and cross-application lookup refusal are exercised.

- [x] C5: Existing owning-service, tenancy, authn, authz and engine suites stay green under strict lint.
  CHECK: cd engine && cargo test --locked -p ratahq-service -p ratahq-tenancy -p ratahq-authn -p ratahq-authz -p ratahq-engine && cargo clippy --locked -p ratahq-service -p ratahq-tenancy -p ratahq-authn -p ratahq-authz -p ratahq-engine --all-targets --all-features -- -D warnings && echo PCV1_C5_OK
  EXPECT: PCV1_C5_OK
  EVIDENCE: 2026-08-31 `PRODUCTION_CONSUMER_WORKSPACE_OK` followed all locked workspace tests, strict all-target/all-feature clippy and formatting.

## Retired checks

- C2: RETIRED 2026-10-22 trust-input channel removed (remediation F-04, Step 11a); typed-command byte bounds before semantic validation and service-derived tenant/application isolation remain; no successor for trust-input item, identifier, rational or computation-work bounds, control/evidence/snapshot derivation, or pre-allocation measurement; SUCCESSOR: scripts/production-consumer/run-named-test.sh ratahq-service test consumer_service_journey typed_claim_bound_counts_service_stamps_before_semantic_validation && scripts/production-consumer/run-named-test.sh ratahq-service test consumer_service_journey two_live_tenants_are_mutually_isolated
- C3: RETIRED 2026-10-22 trust-input channel removed (remediation F-04, Step 11a); no consumer surface emits propagated standing
- C4: RETIRED 2026-10-22 trust-input channel removed (remediation F-04, Step 11a); typed-claim and lifecycle replay, semantic conflict, stale participation epoch, malformed, unauthorized and cross-context refusal coverage remain; SUCCESSOR: scripts/production-consumer/run-named-test.sh ratahq-api test contribution_contract wire_ceremony && scripts/production-consumer/run-named-test.sh ratahq-service test consumer_service_journey cross_tenant_replay_and_management_refuse_without_mutation
- C5: RETIRED 2026-10-22 ratahq-authn and ratahq-authz removed with the Wave-1 session/PDP pipeline (remediation F-04, Step 11b); owning-service, tenancy and engine suites run in the locked workspace gate (process-journey.sh workspace mode)
