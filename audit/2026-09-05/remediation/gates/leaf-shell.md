# Gates: shell request IDs

Scope: SEC-13. Own `engine/ratahq-shell/src/**` only.

- [x] G1: SEC-13 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-shell SEC-13
  EXPECT: REGRESSION_PASSED: SEC-13:
  EVIDENCE: REGRESSION_PASSED: SEC-13: 10 executed | test result: ok. 10 passed; 0 failed; 0 ignored

- [x] G2: crate tests pass under --locked --all-features.
  CHECK: cargo test --locked --manifest-path engine/Cargo.toml -p ratahq-shell --all-features
  EXPECT: 0 failed
  EVIDENCE: lib 22 passed; integration 9 passed; drift 1 passed; 0 failed; 0 ignored (cargo test --locked -p ratahq-shell --all-features)

- [x] G3: rustfmt clean for ratahq-shell.
  CHECK: cargo fmt --manifest-path engine/Cargo.toml -p ratahq-shell -- --check
  EXPECT:
  EVIDENCE: cargo fmt -p ratahq-shell -- --check exit 0; no rustfmt diffs

- [x] G4: one mint in observe; handlers/headers/logs share it; four passes.
  EVIDENCE: RequestId::mint() is the only SEQUENCE.fetch_add (request_id.rs:35); production call site is observe (app.rs:231) which inserts extensions before next.run. Handlers/fallback/rate-limit read RequestId; inbound x-request-id ignored. Passes: (1) mint-once + tests (2) process-wide sequence, observe without ShellState, unassigned does not mint (3) log-id collisions across shells, rate-limit refill retry, dead_code helper (4) cfg(test) format check, drop unused AsRef, rustfmt.
