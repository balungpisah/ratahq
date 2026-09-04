# Gates: raya contribution seam root

Scope: Prove all RataHQ-owned gaps and locally applicable handshake fixtures compose.

- [x] X1: Wire/counts and knowledge integration nodes are fully met.
  CHECK: node /Users/laptopdp/.agents/skills/unlazy/scripts/gate-check.mjs --status gates/raya-contribution/node-wire.md gates/raya-contribution/node-knowledge.md
  EXPECT: /ALL MET/
  EVIDENCE: gates/raya-contribution/node-knowledge.md: 2 gates | ALL MET (4 met)

- [x] X2: All raya fixtures are fully met.
  CHECK: node /Users/laptopdp/.agents/skills/unlazy/scripts/gate-check.mjs --status gates/raya-contribution/leaf-fixtures.md
  EXPECT: /ALL MET/
  EVIDENCE: gates/raya-contribution/leaf-fixtures.md: 4 gates | ALL MET (4 met)

- [x] X3: The required OKF lint and index-coverage command passes.
  CHECK: python3 scripts/okf_lint.py knowledge --check-index-coverage
  EXPECT: /INDEX COVERAGE: complete/
  EVIDENCE: INDEX COVERAGE: complete | OKF 0.2 VALID

- [x] X4: The full engine workspace test suite passes.
  CHECK: RATAHQ_PROCESS_GATE_MODE=workspace bash scripts/production-consumer/process-journey.sh
  EXPECT: /PRODUCTION_CONSUMER_WORKSPACE_OK/
  EVIDENCE: Checking ratahq-store v0.1.0 (/Users/laptopdp/Developer/sabrang/ratahq/engine/ratahq-store) | Finished `dev` profile [unoptimized + debuginfo] target(s) in 1m 39s

- [x] X5: No response schema/example/fixture contains a whole-person number and all response fields are named in the current seam contract.
  CHECK: python3 scripts/check_raya_fixtures.py --contract
  EXPECT: /RAYA_CONTRACT_RESPONSE_OK/
  EVIDENCE: - owner-presented projection: subject, owner_presentation_grant_id, purpose, recipient, period.starts_at_unix_seconds, period.ends_at_unix_seconds, counts_by_domain.<domain>.affirmation|attestation|en

- [x] X6: Formatting, strict lint, production docs, and diff hygiene pass.
  CHECK: cargo fmt --manifest-path engine/Cargo.toml --all -- --check && cargo clippy --locked --manifest-path engine/Cargo.toml --workspace --all-targets --all-features -- -D warnings && bash scripts/test_production_docs.sh && git diff --check
  EXPECT: /ALL_PRODUCTION_DOCUMENTATION_GATES_OK/
  EVIDENCE: ALL_PRODUCTION_DOCUMENTATION_GATES_OK | Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.52s
