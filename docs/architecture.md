# Architecture

The runtime is one Rust 2024 workspace under [`engine/`](../engine/) — a
modular monolith, not a fleet. One [`Dockerfile`](../Dockerfile) builds three
binaries from it:

- `ratahq-api` — the service (consumer API + loopback management plane)
- `ratahq-shell` — the BFF (demo workbench + opt-in operator console)
- `ratahq-consumer` — the consumer client CLI / reference SDK

## Crate map

Read [`engine/Cargo.toml`](../engine/Cargo.toml) for the member list, then
each crate's `src/lib.rs` top comment for its contract. The load-bearing
boundaries:

- `ratahq-tenancy` / `ratahq-identity` — tenant resolution and the key
  register; every authenticated fact flows through here
- `ratahq-authn` — EdDSA assertion verification, token mint, session handling
- `ratahq-api` — HTTP surface, typed `problem+json`, idempotency + replay
  enforcement, persistence wiring
- `ratahq-contract` — the dependency-light wire contract: the closed problem
  registry and the identifier/idempotency/history/verifying-key grammars that
  the API, service, shell, and consumer client all enforce; the API depends on
  it, never on the consumer client
- `ratahq-shell` — browser-facing BFF; holds workload credentials, never the
  other way round; the operator console adds gated `/operator/*` reads
  ([its README](../engine/ratahq-shell/README.md))

## Boundaries that matter

- **Edge**: Caddy is the only public listener; management, `/metrics`, and
  unknown paths are edge-owned 404s. Policy: [the stack runbook](../deploy/development/README.md).
- **Custody**: workload private keys never enter the repo, the bootstrap
  document, or the server — onboarding proves custody, not registration.
- **Operator**: the console runs in a second shell process sharing the API's
  network namespace; the public shell keeps no operator role (enforced by
  `scripts/development/check-compose-config.sh`).
- **Persistence**: `Store` composes `ServiceStateStore`, `ContributionLedgerStore`,
  and `EvidenceV2Store`; engine artifacts and the global journal are the separate
  `EngineArtifactStore` capability, bounded explicitly where needed. Both adapters
  implement all four. Each method belongs to one domain trait; concrete adapter
  callers import the trait they use. Shared adapter conformance suites live in
  `ratahq_store::conformance`, compiled only under `cfg(test)` or the non-default
  `conformance` feature.
- **Evidence isolation**: memory and PostgreSQL key records and lifecycle
  transitions by tenant. Reads, erasure, continuity rosters, and ledger rebuilds
  retain that tenant boundary; equal local IDs in different tenants are distinct.

## Design vocabulary

The conceptual layer lives in [`knowledge/architecture/`](../knowledge/architecture/)
(typed claims, passport projections, standing/contribution semantics).
[`docs/records/`](records/index.md) holds the frozen implementation-phase
decisions that shaped it.
