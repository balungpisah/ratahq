# Gates: contribution contract root

Scope: The RataHQ-owned contribution and Passport contract, validated once against the
platform-neutral public contract bundle and executable API seam. Any consumer integrates
against this contract; no consumer-specific fixture corpus, adapter policy, or display
policy is part of the acceptance surface. The Raya seam ledger under
`gates/raya-contribution/` is retained as a dated historical record only.

- [x] C1: The canonical public schemas, OpenAPI document, positive/negative fixtures, problem registry and checksum manifest pass the platform-neutral public-contract check.
  CHECK: bash scripts/production-consumer/check-public-contract.sh
  EXPECT: /PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK/
  EVIDENCE: 2026-10-19 — `bash scripts/production-consumer/check-public-contract.sh` returned `PRODUCTION_CONSUMER_PUBLIC_CONTRACT_OK`; the regenerated manifest covers all 63 current bundle files.

- [x] C2: Authenticated authority, wire ceremony, and lossless stable pagination pass the contribution-authority gate; the closed typed-claim protocol refuses undeclared fields.
  CHECK: bash scripts/production-consumer/check-contribution-authority.sh
  EXPECT: /PRODUCTION_CONTRIBUTION_AUTHORITY_OK/
  EVIDENCE: 2026-10-19 — `bash scripts/production-consumer/check-contribution-authority.sh` passed the shared schema/negative-fixture validator and the named authorization, wire-ceremony, and lossless-pagination tests.

- [x] C3: Lifecycle commands travel inside `{"event": {...}}` bodies without transport-time or epoch fields leaking into the wire schema.
  CHECK: bash scripts/production-consumer/check-contribution-lifecycle-wire.sh
  EXPECT: /PRODUCTION_CONTRIBUTION_LIFECYCLE_WIRE_OK/
  EVIDENCE: 2026-10-19 — `bash scripts/production-consumer/check-contribution-lifecycle-wire.sh` returned `PRODUCTION_CONTRIBUTION_LIFECYCLE_WIRE_OK`; public schema/examples, semantic lifecycle fingerprint, and executable wire ceremony passed. Source-text wiring assertions were removed.

- [x] C4: The complete platform-neutral API contribution suite passes.
  CHECK: cargo test --manifest-path engine/Cargo.toml -p ratahq-api --test contribution_contract
  EXPECT: /test result: ok\. [1-9][0-9]* passed; 0 failed/
  EVIDENCE: 2026-10-19 — Main ran the retargeted suite: `contribution_contract` passed 21/21 (63 tests across the four API suites).

This ledger does not claim a fresh full-workspace, formatting, lint, documentation-index,
restart, or production-deployment pass, and it no longer asserts any consumer adapter's
behavior. Its proof is the named contract checks and the targeted executable suite.
