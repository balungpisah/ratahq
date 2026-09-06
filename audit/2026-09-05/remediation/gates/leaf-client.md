# Gates: consumer-client

Scope: SEC-06, SEC-07, SEC-08. Own `engine/ratahq-consumer-client/**`. PLAN.md contracts 11. Do not edit `ratahq-service` fingerprints unless the driver already applied SEC-06 service half; prefer SDK prepared-request if service files are locked.

- [x] G1: SEC-06 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-consumer-client SEC-06
  EXPECT: REGRESSION_PASSED: SEC-06:
  EVIDENCE: REGRESSION_PASSED: SEC-06: 6 executed (5 lib + 1 CLI sidecar). Later-second retry and lost-response replay send identical (idempotency_key, created_at, application_id); changed application_id with the same key 409s; prepared file bytes survive process drop.

- [x] G2: SEC-07 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-consumer-client SEC-07
  EXPECT: REGRESSION_PASSED: SEC-07:
  EVIDENCE: REGRESSION_PASSED: SEC-07: 3 executed. Unknown/typo/inapplicable flags exit 2 with usage; key generate with extra flag leaves no output file; onboard with --verbose makes zero TCP accepts.

- [x] G3: SEC-08 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-consumer-client SEC-08
  EXPECT: REGRESSION_PASSED: SEC-08:
  EVIDENCE: REGRESSION_PASSED: SEC-08: 4 executed. Concurrent cold cache: 1 token exchange / 8 waiters; delayed gen1 401 does not erase gen2 (still 2 exchanges); failed refresh unblocks waiters; quota-1 mock still serves 8 concurrent GETs.

- [x] G4: crate rustfmt is clean.
  CHECK: cargo fmt --manifest-path engine/Cargo.toml -p ratahq-consumer-client -- --check && echo FMT_OK
  EXPECT: FMT_OK
  EVIDENCE: FMT_OK

- [x] G5: locked crate tests pass with all features.
  CHECK: cargo test --locked --manifest-path engine/Cargo.toml -p ratahq-consumer-client --all-features && echo CRATE_TESTS_OK
  EXPECT: CRATE_TESTS_OK
  EVIDENCE: lib 22 passed; bin 7 passed; doctests 0; 0 failed; 0 ignored. CRATE_TESTS_OK

- [x] G6: onboarding restart behavior is documented on the SDK and CLI.
  CHECK: python3 -c "from pathlib import Path; roots=[Path('engine/ratahq-consumer-client/src/lib.rs').read_text(), Path('engine/ratahq-consumer-client/src/main.rs').read_text()]; assert('process restart' in roots[0] and 'process restart' in roots[1]); print('RESTART_DOCUMENTED')"
  EXPECT: RESTART_DOCUMENTED
  EVIDENCE: RESTART_DOCUMENTED. SDK: PreparedOnboarding rustdoc + ConsumerClient::onboard (in-memory cache is not durable). CLI USAGE: sidecar `<credential>.onboard.<application-id>.json` or --prepared-request written before HTTP; keep until observed.

- [x] G7: four unlazy passes completed (implement, expert re-read, defect hunt, polish).
  EVIDENCE: Pass1 implement prepared onboarding + FlagContract + refresh mutex. Pass2 schema ratahq-prepared-onboarding/1, atomic save_new, load_or_create race, sidecar default. Pass3 monotonic last_generation (empty-slot reset let delayed 401 drop newer token); sequential 401 fixture. Pass4 rustfmt; shared write_new_private_json.
