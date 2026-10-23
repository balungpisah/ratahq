# Gates: authoritative public API contract

Scope: Prove the supported `/api/v1` transport is a thin adapter to an authoritative bounded OpenAPI 3.1.2 and JSON Schema 2020-12 bundle.

- [x] K1: The contract bundle and problem registry are closed, local-reference-only, bounded and internally valid, with checksums and positive/negative fixtures.
  CHECK: scripts/production-consumer/check-public-contract.sh
  EXPECT: PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK
  EVIDENCE: 2026-08-31 final checker emitted `PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK` with valid checksums.

- [x] K2: Consequential requests require `Idempotency-Key`; body fields cannot select idempotency, tenant, role or authority coordinates.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-api test consumer_api consequential_requests_use_bounded_idempotency_header && echo PCV1_K2_OK
  EXPECT: PCV1_K2_OK
  EVIDENCE: 2026-08-31 final API consumer suite passed idempotency-header boundary coverage.

- [x] K3: Wire DTO/domain adapters and golden fixtures prove request/response/schema parity without serializing domain commands directly.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-api test consumer_api public_contract_golden_fixtures_match_wire_adapters && echo PCV1_K3_OK
  EXPECT: PCV1_K3_OK
  EVIDENCE: 2026-08-31 final API consumer suite passed wire-adapter golden parity.

- [x] K4: Errors use `application/problem+json` and exact registered status/type/code while preserving non-enumeration.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-api test consumer_api exact_problem_codes_are_exhaustive_and_non_enumerating && echo PCV1_K4_OK
  EXPECT: PCV1_K4_OK
  EVIDENCE: 2026-08-31 final API tests passed exact reachable problem projection and non-enumeration.

- [x] K5: No undocumented `/v1`, operator, maintenance, score, artifact-upload or experiment route appears in the consumer contract or router.
  CHECK: scripts/production-consumer/check-surface.sh
  EXPECT: PRODUCTION_CONSUMER_SURFACE_OK
  EVIDENCE: 2026-08-31 surface checker emitted `PRODUCTION_CONSUMER_SURFACE_OK`.

- [x] K6: Runtime and schema share one canonical 128-byte identifier profile, and real serialized successful results validate against the closed response schemas.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-api test consumer_api public_contract_golden_fixtures_match_wire_adapters && echo PCV1_K6_OK
  EXPECT: PCV1_K6_OK
  EVIDENCE: 2026-08-31 final golden/HTTP tests passed identifier, malformed-receipt, token-alphabet and long-display output parity.

## Retired checks

- K4: RETIRED 2026-10-22 historical named problem-code test is absent; HTTP problem envelopes, registered client mappings and private-code non-enumeration have focused coverage; no successor for HTTP rendering of every registered problem code; SUCCESSOR: scripts/production-consumer/run-named-test.sh ratahq-api test consumer_api problem_security_and_credential_redaction_are_stable && scripts/production-consumer/run-named-test.sh ratahq-api lib consumer::tests::every_client_auth_error_has_an_exact_safe_consumer_mapping && scripts/production-consumer/run-named-test.sh ratahq-api test consumer_api problem_vocabulary_keeps_private_client_reasons_opaque
