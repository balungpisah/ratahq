# Gates: versioned consumer HTTP contract

Scope: Expose the owning-service contract through bounded `/api/v1` REST/JSON and stable problem responses only.

- [x] H1: Token, management onboarding, lifecycle, consumer submission and operation lookup routes call only owning-service seams; raw Store/engine artifact and maintenance-token access are absent from `/api/v1`.
  CHECK: cd engine && cargo test --locked -p ratahq-api --test consumer_api v1_routes_use_only_the_owning_service -- --exact 2>&1 && echo PCV1_H1_OK
  EXPECT: PCV1_H1_OK
  EVIDENCE: 2026-08-31 exact test passed; `PCV1_H1_OK`.

- [x] H2: Content type, total body, nesting, collection, field and unknown-field bounds refuse malformed requests with stable RFC 9457-style machine codes.
  CHECK: cd engine && cargo test --locked -p ratahq-api --test consumer_api malformed_and_oversized_requests_refuse_before_domain_work -- --exact 2>&1 && echo PCV1_H2_OK
  EXPECT: PCV1_H2_OK
  EVIDENCE: 2026-08-31 exact test passed; `PCV1_H2_OK`, including configured smaller body ceiling.

- [x] H3: Missing/invalid/expired/revoked tokens, stale authority, cross-tenant targets, conflicting replay and production-authority forgery map to non-enumerating typed responses without leaking backend details.
  CHECK: cd engine && cargo test --locked -p ratahq-api --test consumer_api authority_isolation_conflict_and_forgery_problems_are_stable -- --exact >/dev/null && cargo test --locked -p ratahq-api --lib consumer::tests::credential_existence_failures_collapse_to_non_enumerating_codes -- --exact 2>&1 && echo PCV1_H3_OK
  EXPECT: PCV1_H3_OK
  EVIDENCE: 2026-08-31 exact test passed; `PCV1_H3_OK`; service retains exact internal codes while HTTP collapses credential-existence failures.

- [x] H4: Canonical problem/security fixtures cover the stable success-independent v1 response contract, and the process contract checker verifies the packaged route/configuration surface.
  CHECK: cd engine && cargo test --locked -p ratahq-api --test consumer_api problem_security_and_credential_redaction_are_stable -- --exact >/dev/null && cd .. && scripts/production-consumer/check-contract.sh
  EXPECT: PRODUCTION_CONSUMER_CONTRACT_OK
  EVIDENCE: 2026-08-31 canonical fixture passed and process checker emitted `PRODUCTION_CONSUMER_CONTRACT_OK`.

- [x] H5: API tests, strict lint and formatting pass.
  CHECK: cd engine && cargo test --locked -p ratahq-api && cargo clippy --locked -p ratahq-api --all-targets --all-features -- -D warnings && cargo fmt --all -- --check && echo PCV1_H5_OK
  EXPECT: PCV1_H5_OK
  EVIDENCE: 2026-08-31 final workspace passed API tests, strict all-target/all-feature clippy and formatting.
