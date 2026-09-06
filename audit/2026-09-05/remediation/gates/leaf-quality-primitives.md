# Gates: security primitive ownership

Scope: SEC-RISK-03 after behavioral security leaves. Inventory only in still-unowned files; closed crates may switch to an already-equivalent maintained primitive without changing contracts. No generic utility crate rewrite. No unproven timing-vulnerability claim. Four passes.

- [x] G1: Inventory complete; homemade XOR-loop compares gone from API extraction and shell config; those call sites and authn use `subtle::ConstantTimeEq`; service JWT decode uses the same `URL_SAFE_NO_PAD` engine as the client; no `ratahq-utils` / `ratahq-primitives` crate.
  CHECK: test ! -d engine/ratahq-utils && test ! -d engine/ratahq-primitives && ! grep -R -F 'difference |= a ^ b' --include='*.rs' engine >/dev/null && grep -q ConstantTimeEq engine/ratahq-api/src/extract.rs && grep -q ConstantTimeEq engine/ratahq-shell/src/config.rs && grep -q ConstantTimeEq engine/ratahq-authn/src/session.rs && grep -q URL_SAFE_NO_PAD engine/ratahq-service/src/client_auth.rs && grep -q 'fn decode_base64url' engine/ratahq-service/src/client_auth.rs && grep -q URL_SAFE_NO_PAD engine/ratahq-consumer-client/src/lib.rs && printf 'QUALITY_PRIMITIVES_INVENTORY_OK\n'
  EXPECT: QUALITY_PRIMITIVES_INVENTORY_OK
  EVIDENCE: QUALITY_PRIMITIVES_INVENTORY_OK. Production XOR-loop compares: 0 engine `*.rs` matches. `subtle::ConstantTimeEq` at `ratahq-api/src/extract.rs`, `ratahq-shell/src/config.rs`, `ratahq-authn/src/session.rs` (authn not edited). `URL_SAFE_NO_PAD` decode in `client_auth.rs` and encode in `ratahq-consumer-client`. No `ratahq-utils`/`ratahq-primitives`. Six test-local `TABLE` JWT builders left in closed-leaf integration tests.

- [x] G2: Domain boundaries retained: API/shell keep local wrappers; JWT decode stays in `client_auth`; Ed25519 verifying-key JSON stays in `dto`; authn session verifier not reopened; no shared compare/JWT helper crate.
  CHECK: grep -q 'fn constant_time_eq' engine/ratahq-api/src/extract.rs && ! grep -q ratahq_authn engine/ratahq-api/src/extract.rs && grep -q 'pub fn constant_time_eq' engine/ratahq-shell/src/config.rs && ! grep -q ratahq_authn engine/ratahq-shell/src/config.rs && ! grep -q ratahq_service engine/ratahq-shell/src/config.rs && grep -q 'mod ed25519_public_key' engine/ratahq-api/src/dto.rs && grep -q URL_SAFE_NO_PAD engine/ratahq-api/src/dto.rs && grep -q 'fn decode_base64url' engine/ratahq-service/src/client_auth.rs && ! grep -q ratahq-utils engine/Cargo.toml && ! grep -q ratahq-primitives engine/Cargo.toml && printf 'QUALITY_PRIMITIVES_BOUNDARIES_OK\n'
  EXPECT: QUALITY_PRIMITIVES_BOUNDARIES_OK
  EVIDENCE: QUALITY_PRIMITIVES_BOUNDARIES_OK. Local `constant_time_eq` wrappers remain in API/shell (no `ratahq_authn` import). JWT decode stays private in `client_auth`. 32-byte verifying-key JSON stays in `dto::ed25519_public_key`. Workspace members unchanged besides `subtle`/`base64` deps.

- [x] G3: SEC-RISK-03 regressions pass on service, API, and shell (exact equality / fail-closed encodings; no timing-oracle assertion).
  CHECK: CARGO_TARGET_DIR=/tmp/ratahq-qp-service python3 audit/2026-09-05/check_regression.py engine ratahq-service SEC-RISK-03 && CARGO_TARGET_DIR=/tmp/ratahq-qp-api python3 audit/2026-09-05/check_regression.py engine ratahq-api SEC-RISK-03 && CARGO_TARGET_DIR=/tmp/ratahq-qp-shell python3 audit/2026-09-05/check_regression.py engine ratahq-shell SEC-RISK-03 && printf '\nSEC_RISK_03_REGRESSION_OK\n'
  EXPECT: SEC_RISK_03_REGRESSION_OK
  EVIDENCE: check_regression.py SEC-RISK-03: ratahq-service 2 executed, ratahq-api 2 executed, ratahq-shell 2 executed (6 prefix tests). Combined SEC_RISK_03_REGRESSION_OK. Also `strict_private_key_jwt_profile_is_fail_closed` still ok after the decode switch.

- [x] G4: rustfmt clean on touched production files; comments name maintained primitives without claiming a measured timing exploit or parser bypass.
  CHECK: rustfmt --check --edition 2024 engine/ratahq-api/src/extract.rs engine/ratahq-api/src/dto.rs engine/ratahq-api/src/test_support.rs engine/ratahq-shell/src/config.rs engine/ratahq-service/src/client_auth.rs engine/ratahq-service/tests/client_authentication.rs && ! grep -E -i 'timing exploit|timing-oracle|parser bypass established|remote timing' engine/ratahq-api/src/extract.rs engine/ratahq-shell/src/config.rs engine/ratahq-service/src/client_auth.rs && printf 'QUALITY_PRIMITIVES_FMT_OK\n'
  EXPECT: QUALITY_PRIMITIVES_FMT_OK
  EVIDENCE: QUALITY_PRIMITIVES_FMT_OK. rustfmt --check --edition 2024 on the six touched Rust files. Comments name subtle/URL_SAFE_NO_PAD and do not claim a measured timing oracle or parser bypass.

## Four passes

1. Implement. Replaced homemade XOR-loop compares in API extraction and shell config with `subtle::ConstantTimeEq` behind the existing local wrappers. Replaced homemade JWT `decode_base64url` in unowned `client_auth.rs` with the client's `base64` `URL_SAFE_NO_PAD` engine, keeping empty/padding/`len%4==1` fail-closed. Switched API `dto` 32-byte verifying-key JSON and in-crate JWT test helper to the same engine. Added `remediation_sec_risk_03` fixtures.
2. Domain expert. Did not add a generic util crate. Did not import `ratahq-authn` into API/shell. Did not reopen authn (already on `subtle`). JWT decode stays in `client_auth`; verifying-key JSON stays in `dto`. Shell idempotency stays a local pre-check; the shared table is the service profile copied into a shell fixture.
3. Defect hunt. Restored dto's original `len==43` / last-char `=` refusal so the public diagnostic strings stay the same. Reran `strict_private_key_jwt_profile_is_fail_closed` after the decode switch (ok). Leftover-bits (`e9`), padding, and standard-alphabet fixtures refuse. Production XOR-loop compare helpers: 0.
4. Polish. rustfmt on touched files. Removed an unused clippy allow. Comments state the stack forbid-list reason and explicitly do not claim a timing exploit.

## Inventory left in place

Test-local unpadded-base64url `TABLE` copies remain in six closed-leaf integration/journey files (`ratahq-api/tests/consumer_api.rs`, `consumer_boundary_http.rs`, `consumer_boundary_process.rs`, `production_consumer_process.rs`; `ratahq-service/tests/consumer_service_journey.rs`, `consumer_restart_replay.rs`). They are not production parsers. Rewriting them would be a generic fixture cleanup, not a contract-matched primitive switch. Snapshot hex helpers in identity/tenancy/authz stay in those domains.
