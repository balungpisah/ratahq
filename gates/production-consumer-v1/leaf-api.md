# Gates: versioned consumer HTTP contract

Scope: Expose the owning-service contract through bounded `/api/v1` REST/JSON and stable problem responses only.

- [x] H1: Token, management onboarding, lifecycle, consumer submission, dispute-state, Passport and operation lookup routes call only owning-service seams; retired raw-count routes and maintenance-token access are absent from `/api/v1`.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-api test consumer_boundary_http all_supported_routes_return_contract_shapes_and_fixture_refusals >/dev/null && scripts/production-consumer/run-named-test.sh ratahq-api test raya_contribution_seam wire_ceremony >/dev/null && scripts/production-consumer/run-named-test.sh ratahq-api test consumer_api retired_pair_count_routes_are_not_supported && echo PCV1_H1_OK
  EXPECT: PCV1_H1_OK
  EVIDENCE: 2026-08-31 exact test passed; `PCV1_H1_OK`. 2026-09-05: `v1_routes_use_only_the_owning_service` was removed with the trust routes (51f5de7); the surviving route contract is defended by the three named tests.

- [x] H2: Content type, total body, nesting, collection, field and unknown-field bounds refuse malformed requests with stable RFC 9457-style machine codes.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-api test consumer_api malformed_and_oversized_requests_refuse_before_domain_work && echo PCV1_H2_OK
  EXPECT: PCV1_H2_OK
  EVIDENCE: 2026-08-31 exact test passed; `PCV1_H2_OK`, including configured smaller body ceiling.

- [x] H3: Missing/invalid/expired/revoked tokens, stale authority, cross-tenant targets, conflicting replay, epoch mismatch and platform-authority forgery map to non-enumerating typed responses without leaking backend details.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-api test consumer_boundary_http authentication_variants_collapse_and_lifecycle_revokes_old_authority >/dev/null && scripts/production-consumer/run-named-test.sh ratahq-api test raya_contribution_seam wire_ceremony >/dev/null && scripts/production-consumer/run-named-test.sh ratahq-api lib consumer::tests::credential_existence_failures_collapse_to_non_enumerating_codes && echo PCV1_H3_OK
  EXPECT: PCV1_H3_OK
  EVIDENCE: 2026-08-31 exact test passed; `PCV1_H3_OK`; service retains exact internal codes while HTTP collapses credential-existence failures. 2026-09-05: `authority_isolation_conflict_and_forgery_problems_are_stable` was removed with the trust routes (51f5de7); token/authority collapse, cross-tenant `claim-not-found`, `idempotency-conflict`, `participation-epoch-mismatch` and `typed-claim-invalid` forgery are now exercised by the named tests.

- [x] H4: Canonical problem/security fixtures cover the stable success-independent v1 response contract, and the process contract checker verifies the packaged route/configuration surface.
  CHECK: scripts/production-consumer/run-named-test.sh ratahq-api test consumer_api problem_security_and_credential_redaction_are_stable >/dev/null && scripts/production-consumer/check-contract.sh
  EXPECT: PRODUCTION_CONSUMER_CONTRACT_OK
  EVIDENCE: 2026-08-31 canonical fixture passed and process checker emitted `PRODUCTION_CONSUMER_CONTRACT_OK`.

- [x] H5: API tests, strict lint and formatting pass.
  CHECK: cd engine && cargo test --locked -p ratahq-api && cargo clippy --locked -p ratahq-api --all-targets --all-features -- -D warnings && cargo fmt --all -- --check && echo PCV1_H5_OK
  EXPECT: PCV1_H5_OK
  EVIDENCE: 2026-08-31 final workspace passed API tests, strict all-target/all-feature clippy and formatting.
