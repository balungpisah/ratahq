# RataHQ consumer-boundary findings

## 1. Baseline

All timings are wall-clock `real` time from `/usr/bin/time -p`.

| Command | Result | Wall time |
|---|---:|---:|
| `bash scripts/production-consumer/run-scoped-gates.sh public-contract contract surface config` | PASS — `PRODUCTION_CONSUMER_SCOPED_GATES_OK (4 selected gates)` | 1.09s |
| `cd engine && cargo test --locked -p ratahq-api --test consumer_api && cd ..` | PASS — 9 passed, 0 failed | 0.72s |
| `python3 scripts/check_contextual_passport_v2_phase5.py --all` | PASS — `CPV2_PHASE5_ALL_OK` | 390.29s |
| `bash scripts/production-consumer/process-journey.sh` | PASS — `PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK`; all three required real-process tests passed | 28.98s |

The process baseline ran in the background against the script-created disposable PostgreSQL container and volume. No developer database was used.

## 2. Coverage checklist

### HTTP boundary

- [x] Happy path for all seven routes and response contract fields — `boundary_routes_fixtures_shapes_headers`, `v1_routes_use_only_the_owning_service`, `public_contract_golden_fixtures_match_wire_adapters`.
- [x] Every checked-in negative and boundary fixture sent byte-for-byte to the live server with an exact registered problem code — `boundary_routes_fixtures_shapes_headers`; registry closure is proved by `exact_problem_codes_are_exhaustive_and_non_enumerating`.
- [x] `Idempotency-Key`: missing, body-only, header and body, 21/22/128/129 characters, non-URL-safe characters, same/same replay, same/different conflict, different client, restart replay — `boundary_idempotency_and_parallel_replay`, `boundary_auth_tenants_and_gets`.
- [x] Auth: absent token, expired assertion, wrong audience, different signing key, old token after disablement, rotation and old key/token — `boundary_auth_tenants_and_gets`.
- [x] Tenant isolation: cross-tenant operation reads and lifecycle mutation — `boundary_auth_tenants_and_gets`, `process_proves_genesis_onboarding_auth_and_bounded_isolation`.
- [x] Size: exactly `max_request_bytes`, one byte over, deep JSON, long in-bound and over-bound fields — `boundary_parser_size_and_redaction`, `configured_request_limit_is_exact_and_structural_bounds_refuse`, `v1_routes_use_only_the_owning_service`.
- [x] Malformed: invalid UTF-8, wrong content type, empty body, array, unknown fields, duplicate JSON keys and duplicate headers — `boundary_parser_size_and_redaction`, `boundary_idempotency_and_parallel_replay`.
- [x] Twenty parallel same-key POSTs produce one operation ID — `boundary_idempotency_and_parallel_replay`, `idempotency_header_boundaries_replay_scope_and_parallelism`.
- [x] GET unknown, malformed, cross-tenant and cross-route operation IDs — `boundary_auth_tenants_and_gets`.
- [x] Response/header redaction for assertion text, database URL, key material and internal config path — `boundary_parser_size_and_redaction`; startup diagnostic redaction is also covered by `process_refuses_all_negative_cases_without_bypass`.
- [x] Post, process restart on the same database, GET and exact replay — `boundary_idempotency_and_parallel_replay`, `process_proves_result_retry_conflict_restart_and_recovery`.
- [x] Security headers on successful POST/GET and problem responses — `boundary_routes_fixtures_shapes_headers`, `malformed_body_path_namespace_redaction_and_all_security_headers`.
- [x] Valid `application/json` media-type parameters — `boundary_valid_json_media_type_parameters_are_accepted` (**fixed; Finding 1**).

### Rust crate boundary

- [x] Full public Phase 4 flow: publish signed continuity, admit signed assessment/outcome/resolution, seal, derive a published snapshot, and verify it — `real_phase4_snapshot_drives_real_phase5_and_reopens_byte_identically`.
- [x] Full public Phase 5 flow from that verified snapshot through a governor-signed grouping — `real_phase4_snapshot_drives_real_phase5_and_reopens_byte_identically`.
- [x] Exact public refusals: schema/digest/parameter/lineage/collection/declaration, policy/grouping/projection/snapshot authentication and consistency — `phase4_parameter_admission_exact_errors_and_boundaries`, `phase4_public_input_collection_and_lineage_boundaries_are_exact`, `malformed_declaration_is_refused_at_derivation_not_build`, `phase5_policy_has_exact_schema_digest_bound_and_grid_refusals`, `phase5_grouping_empty_duplicate_unsorted_and_identifier_boundaries_are_exact`, `real_phase4_snapshot_drives_real_phase5_and_reopens_byte_identically`.
- [x] Zero, one, max, max-plus-one, empty collections, duplicate IDs/participants and unsorted inputs — the Phase 4/5 tests named above.
- [x] Deterministic byte output across repeated derivation/projection and JSON restoration — `real_phase4_snapshot_drives_real_phase5_and_reopens_byte_identically`, `phase4_parameter_admission_exact_errors_and_boundaries`.
- [x] Persistence: reopen the same store, reseal, rederive and reproduce the snapshot/projection exactly — `real_phase4_snapshot_drives_real_phase5_and_reopens_byte_identically`.

## 3. Findings

### Finding 1 — Valid JSON media type with a charset parameter was rejected — fixed

- **Boundary:** HTTP.
- **Expected:** The OpenAPI operation accepts an `application/json` request body (`api/production-consumer-v1/openapi.json:14`). `application/json; charset=utf-8` is the same media type with a valid parameter, so a consumer should receive the documented successful token response for an otherwise valid request.
- **Actual before the fix:** The live binary returned status **415**, `Content-Type: application/problem+json`, and:

  ```json
  {"code":"unsupported-media-type","detail":"content type must be application/json","request_id":"rqh-0000000000000001","status":415,"title":"Unsupported Media Type","type":"https://api.ratahq.test/problems/v1/unsupported-media-type"}
  ```

  Headers include `cache-control: no-store`, `x-content-type-options: nosniff`, `content-security-policy: default-src 'none'; frame-ancestors 'none'`, `referrer-policy: no-referrer`, and `x-request-id: rqh-0000000000000001`; no secret is reflected.
- **Original repro:** `boundary_valid_json_media_type_parameters_are_accepted` in `engine/ratahq-api/tests/consumer_boundary_process.rs`. Before the fix, the disposable process harness reported `4 passed; 1 failed`; assertion actual `415`, expected `200`.
- **Severity:** **major** — standards-conforming JSON clients can be rejected before authentication solely because they attach a charset parameter.
- **Resolution:** `StrictJson` now compares the media-type essence while leaving full parameter syntax validation to Axum's JSON extractor. It still rejects missing, non-JSON, and structured-suffix media types. The same live-process regression now passes; the final disposable workspace run reports `5 passed; 0 failed` for `consumer_boundary_process` and `PRODUCTION_CONSUMER_WORKSPACE_OK`.

No crate-boundary contract deviations were observed by the public-only integration suite.

## 4. Things you could not test and why

- Real deployment ingress, external identity provider, external key custody, Kubernetes shutdown routing, backup restoration, abrupt PostgreSQL crash/corruption and production TLS were not testable from this repository-local consumer boundary. The runbook itself classifies these as deployment-specific evidence (`operations/production-consumer-v1.md:117-121,207-212`).
- Entropy quality of an idempotency key cannot be established from syntax or black-box API behavior; the contract explicitly assigns CSPRNG generation to the client (`api/production-consumer-v1/README.md:13-15`). Length and alphabet enforcement were tested.
