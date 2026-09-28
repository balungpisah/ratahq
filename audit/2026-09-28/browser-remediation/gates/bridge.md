# bridge acceptance gates

- [x] bridge-1: All new BFF routes integrated with authenticated scoped backend and static assets
  EVIDENCE: `engine/ratahq-shell/src/app.rs`, `consumer.rs`, `join.rs`, and `operator.rs` wire the
  consumer history/detail, proof-only applicant status, operator history/detail, and live client
  inventory routes. `audit/2026-09-28/browser-remediation/UI-CONTRACT.md` freezes the browser
  request/response boundary; `audit/2026-09-28/browser-remediation/evidence/edge-contract.log`
  records the complete Caddy/OpenAPI/static route traversal as `DEVELOPMENT_EDGE_ROUTE_CONTRACT_OK`.

- [x] bridge-2: Rate limit Retry-After, registration typed lookup and frontend contracts correct
  EVIDENCE: `error::tests::rate_limit_problems_carry_retry_after` covers problem responses;
  dedicated filing/status/demo limiters emit machine-readable `Retry-After`, and the bridge
  preserves typed-client retry metadata for upstream 429s; registration decision journal entries
  persist `request_id_param` and `operator_console` verifies typed lookup after the pending queue
  is empty. Contract and handoff are in `UI-CONTRACT.md` and `BRIDGE-BACKEND-HANDOFF.md`.

- [x] bridge-3: Route security and shell regression tests pass
  EVIDENCE: `audit/2026-09-28/browser-remediation/evidence/bridge-checks.log` records successful
  `cargo check -p ratahq-shell`, 107 library tests, 30 integration tests, 26 operator-console
  tests, rustfmt, Python route-script compilation, and `git diff --check`.
