# Gates: api

Scope: SEC-04, SEC-05, SEC-12. Own `engine/ratahq-api/**`. Depends on persist-consumer `poison_flag()`. PLAN.md 3–4.

- [x] G1: SEC-04 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-api SEC-04
  EXPECT: REGRESSION_PASSED: SEC-04:
  EVIDENCE: `CARGO_TARGET_DIR=/tmp/ratahq-api-target python3 audit/2026-09-05/check_regression.py engine ratahq-api SEC-04` → `REGRESSION_PASSED: SEC-04: 6 executed`. Handlers sample `trusted_unix_now()` only after `lock_for_authorized_now()` (30s lock wait). Queued expired assertion/token refused on token, write, read, and operation-result with no protected result; queued forward clock onboard+GET operation returned 200 (no clock-rollback). Client-supplied `created_at` left intact on onboarding/lifecycle.

- [x] G2: SEC-05 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-api SEC-05
  EXPECT: REGRESSION_PASSED: SEC-05:
  EVIDENCE: `CARGO_TARGET_DIR=/tmp/ratahq-api-target python3 audit/2026-09-05/check_regression.py engine ratahq-api SEC-05` → `REGRESSION_PASSED: SEC-05: 3 executed`. `/readyz` uses `poison_flag()` + database + clock + `accepting`; no `try_lock()` on the work mutex. Holding a work lock stays ready; poison/clock/database/shutdown return 503 without blocking. Process poison monitor still `try_lock()`s so transient persist poison cannot stop a healthy process.

- [x] G3: SEC-12 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-api SEC-12
  EXPECT: REGRESSION_PASSED: SEC-12:
  EVIDENCE: `CARGO_TARGET_DIR=/tmp/ratahq-api-target python3 audit/2026-09-05/check_regression.py engine ratahq-api SEC-12` → `REGRESSION_PASSED: SEC-12: 3 executed`. Passport uses `ApiQuery`. Duplicate query keys are refused after percent-decoding the key (not last-wins), including `purpose` vs `pur%70ose`. Missing/malformed/invalid encoding/unknown field return 400 `application/problem+json` `malformed-request` with matching `request_id` without invoking the service. Valid query still reaches the service (403 scope on management token; raya `wire_ceremony` passport GET 200 unchanged).
