# Gates: raya wire integration

Scope: Integrate the Gap 1 and Gap 2 implementation.

- [x] I1: The wire/counts leaf is fully met.
  CHECK: node /Users/laptopdp/.agents/skills/unlazy/scripts/gate-check.mjs --status gates/raya-contribution/leaf-wire-counts.md
  EXPECT: /ALL MET/
  EVIDENCE: gates/raya-contribution/leaf-wire-counts.md: 7 gates | ALL MET (7 met)

- [x] I2: The affected service and API in-memory suites pass; DB-backed process suites are retained for the root workspace gate.
  CHECK: cargo test --locked --manifest-path engine/Cargo.toml -p ratahq-service && cargo test --locked --manifest-path engine/Cargo.toml -p ratahq-api --lib --test consumer_api --test consumer_boundary_http --test raya_contribution_seam --test operator_shell
  EXPECT: /test result: ok/
  EVIDENCE: {"code":null,"duration_ms":30,"event":"http-request","level":"info","method":"POST","request_id":"rqh-000000000000008d","route":"/api/v1/token","status":200,"ts":1788513707.427731} | {"code":"claim-no
