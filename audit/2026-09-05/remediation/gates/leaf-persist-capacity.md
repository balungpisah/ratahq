# Gates: persist-capacity (PERSIST-07)

Scope: Aggregate publication budget vs real JSON nested encoding and PostgreSQL `bytea`. Capacity comments/tests in `ratahq-store` plus unowned `directory.rs` and a new service test file. Do not weaken PERSIST-06. No multi-GiB fixtures. Hardware unnamed → no invented p95/RSS.

- [x] G1: PERSIST-07 regressions pass on ratahq-store (generated model, nested encoding, parameterized small-limit publication fence).
  CHECK: export CARGO_TARGET_DIR=/tmp/ratahq-persist-capacity-target && python3 audit/2026-09-05/check_regression.py engine ratahq-store PERSIST-07
  EXPECT: REGRESSION_PASSED: PERSIST-07:
  EVIDENCE: test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 23 filtered out; finished in 0.01s | REGRESSION_PASSED: PERSIST-07: 8 executed

- [x] G2: PERSIST-07 regressions pass on ratahq-service (real six-component `to_bytes` nested encoding matches the store model).
  CHECK: export CARGO_TARGET_DIR=/tmp/ratahq-persist-capacity-target && python3 audit/2026-09-05/check_regression.py engine ratahq-service PERSIST-07
  EXPECT: REGRESSION_PASSED: PERSIST-07:
  EVIDENCE: test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s | REGRESSION_PASSED: PERSIST-07: 2 executed

- [x] G3: PERSIST-06 still passes on ratahq-store (capacity work must not weaken continuity-signature validation).
  CHECK: export CARGO_TARGET_DIR=/tmp/ratahq-persist-capacity-target && python3 audit/2026-09-05/check_regression.py engine ratahq-store PERSIST-06
  EXPECT: REGRESSION_PASSED: PERSIST-06:
  EVIDENCE: test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 28 filtered out; finished in 0.00s | REGRESSION_PASSED: PERSIST-06: 3 executed

- [x] G4: rustfmt --check on touched store/service files.
  CHECK: cargo fmt --manifest-path engine/Cargo.toml -p ratahq-store -- --check && rustfmt --check --edition 2024 engine/ratahq-service/src/directory.rs engine/ratahq-service/tests/remediation_persist_07.rs && echo FMT_OK
  EXPECT: FMT_OK
  EVIDENCE: FMT_OK

- [x] G5: Four improvement passes recorded; producer maxima are not labeled persistable; p95/RSS explicitly unmeasured; no accepted store put leaves an unrestorable publication.
  EVIDENCE: Pass 1 — generated `capacity` model (collections, nested JSON `Vec<u8>` integer arrays, retained history, unbounded identity/authn journals); derived `MAX_REGISTRY_SNAPSHOT_BYTES` from `MAX_SERVICE_SNAPSHOT_BYTES` minus envelope / worst-case 4n+1 so a max registry still nests into an empty composite; `check_sealed_service_snapshot` uses the publication-budget predicate; parameterized small-limit fences; no multi-GiB alloc. Pass 2 — expert re-read: nested encoding matches real `SealedServiceState::to_bytes` (service 2 tests); identifier term 50_000×256×128 generated; PDP decisions are omitted, so the aggregate is explicitly a partial estimate and makes no complete-state fit assertion; that estimate exceeds 512 MiB and 1 GiB `bytea`; `CAPACITY_MEASUREMENT_RESIDUAL` names unnamed hardware. Pass 3 — defect hunt: added bounded identity/authn terms into the nested sum; replaced the misleading complete/lower-bound names and fit verdict with `modelled_components_worst_nested_json_estimate` and `partial_estimate_within_budgets`; clippy `-D warnings` (no `expect_err`, const asserts); PERSIST-06 still 3 executed. Pass 4 — rustfmt; directory comment that 100k principals is not persistability; accepted InMemoryStore put round-trips after over-budget predicate refuse. Residual: PDP policy/delegation capacity and peak RSS/p95 measurements remain open; persist-consumer still poisons on store `RecordRefused` after `mark_poisoned` (file exclusive); pre-poison size check not wired here. 4 of 4 passes; fourth found only clippy/const polish already applied.
