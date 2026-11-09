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

- `ratahq-identifiers` — the dependency-free canonical identifier byte grammar;
  domain crates retain their own identifier types and error vocabulary
- `ratahq-tenancy` — owns `TenantId`, `ApplicationId`, and `PolicyVersion`, plus
  the tenant/application registry every other crate consumes
- `ratahq-identity` — the key register; every authenticated fact flows through
  here
- `ratahq-service` `client_auth` — workload EdDSA assertion verification and the
  `rt1_` scoped bearer token it mints; there is no separate authentication crate
- `ratahq-api` — HTTP surface, typed `problem+json`, idempotency + replay
  enforcement, persistence wiring
- `ratahq-contract` — the dependency-light wire contract: the closed problem
  registry, business-event vocabulary and identifier/idempotency/history/verifying-key grammars that
  the API, service, shell, and consumer client all enforce; the API depends on
  it, never on the consumer client
- `ratahq-consumer-client` — public client types with private assertion, workload,
  management and identity operation modules. Shared endpoint builders own path
  encoding and request validation; each authentication flow retains its own
  token-exchange and retry policy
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
  callers import the trait they use. Contribution, service-state/history and
  evidence contracts have matching private modules in the reference adapter,
  behind the existing root exports and one shared state, mutex and journal.
  The PostgreSQL adapter keeps transaction orchestration separate from its
  transaction-bound projection updater. Current runtime database capabilities
  live in its `permissions.json`; the deployment SQL is regenerated with
  `python3 scripts/generate_postgres_capabilities.py --write` and checked for drift.
  The generator's `--sql` mode shares only table/function capabilities with test
  setup; database and schema access policy remains with each environment.
  Shared adapter conformance suites live in
  `ratahq_store::conformance`, compiled only under `cfg(test)` or the non-default
  `conformance` feature. The sealed service state is one composite (format 10)
  of four raw components bound by a single length-prefixed signature over their
  SHA-256 digests and the durable revision: identity, registry, client authority
  (version 12) and owner grants (version 1). Identity and registry also carry
  component signatures; client-authority and owner-grant bytes are authenticated
  by that binding alone. Every owner-presentation grant carries a required
  identity binding (membership and binding epochs), and owner grants plus their
  consent revisions live only in the owner-grant component, budgeted apart from
  the ordinary components. The sealed registration queue in client authority is
  authoritative (at most 100 pending requests, a seven-day pending lifetime, 200
  retained decisions); `registration_archives` is the durable applicant-facing
  record of the same command, written atomically in the same serializable
  transaction so status proofs need no service lock. Client authority also keeps
  `registration_approved_clients`, because archives expire while an
  approval-created client's origin must stay provable.
  The owning service holds identity, registry, client authority and owner grants as four
  copy-on-write `Arc` components. Writes and token exchanges remain serialized through the
  owned mutation path. Ordinary reads clone an immutable publication of the last
  acknowledged, installed authority without acquiring the writer's service mutex.
  Startup publishes verified restored authority (or an empty pre-genesis authority);
  successful writes publish only after candidate installation and revision/checkpoint
  updates. Staged state is never published. Prepare and finalize load publications
  independently and sample trusted time per phase; finalize reauthorizes against the latest
  authority before releasing fetched successes or failures.
  `Committing` serves the last durable publication without waiting, with one narrow
  exception: a Passport fetch whose snapshot revision is exactly this instance's in-flight
  commit target (its store commit landed, its acknowledgement and publication have not) waits
  for that commit generation to publish or settle, without refetching and without the writer
  mutex, then reauthorizes against the latest authority with freshly sampled trusted time. A
  generation that settles unpublished (error, no-op, cancellation, panic) refuses the fetched
  snapshot; a later publication cannot legalize it. Shared persistence poison and failed/closed
  mutation supervision still fail closed and wake such waits. Reads are free of the writer
  mutex, not synchronization-free: publication loading briefly takes a standard `RwLock` to
  clone one `Arc` or register/capture a commit generation, waits use a short settlement
  `Mutex`, and the derivation cut cache retains its own synchronization.
  Passport requires `prepared_revision <= fetched_revision <= current_revision`; fetched
  revisions ahead of publication that are not the exact local in-flight target (external
  writers, unexplained revisions) still refuse.
  Concurrent identical Passport selections under one publication share a single store
  attempt and pure projection validation/decode through a Tokio watch channel. The key
  also binds the rendered subject and prepared decode eligibility. Current waiters share
  immutable raw/decoded data or failure, then independently finalize authorization;
  authorization witnesses are never shared. Shared decode and JSON encoding run on bounded
  blocking work, outside Tokio's I/O workers: at most half the detected CPUs, capped at four
  and with a minimum of one. The work retains its compute permit and the caller's page
  admission through completion, including cancellation. After final authorization, HTTP
  gives each response shared ownership of the encoded bytes. The encoding has the same
  lifetime as that result, with no cache
  for later fetches; existing service callers can still request an owned projection.
  Cancelling the leader
  removes its in-flight entry and closes the channel: followers fail closed without
  retrying; a new request can start a new attempt. Cancelling a follower does not
  cancel the leader. Entries are not retained after completion or leader cancellation.
  The caller-scope probe for a multi-source projection is always a fresh query after
  the main page; it cannot join an older single-scope attempt.
  Mutation pre-read probes use the reserved writer pool, while ordinary projections
  stay on the serving pool. Four supersession probes may queue through three writer
  connections; this is bounded concurrency, not a one-round-trip guarantee.
  SQLx validates and drains returned writer connections, including cancelled queries
  and rollback. Writer checkout reuses that validation for connections idle less than
  one second and explicitly pings older idle connections. Serving and migration
  checkout validation, capacity limits and fail-closed transaction errors remain.
  PostgreSQL atomic commits batch disposition and bounded retention work in the
  same serializable transaction, with replay decided before revision checks and
  unrelated retention. All history appends reserve an ordered cursor range and
  insert the batch in one statement; a conflicting event refuses the whole batch
  and rolls back its reservation. History retention follows insertion, so it sees
  newly inserted expired rows. A single fresh claim in an existing exact
  authorization partition writes its current projection, count/member nodes and
  journal together. Existing claims, new partitions and multi-record changes use
  the general projection updater. The fresh-case probe has no effects when it
  cannot apply; both cases retain snapshot locking and whole-transaction rollback.
  Dispute and operation single-row reads retain no store-revision fence; their fetched row
  may precede or follow an overlapping write, with current authority checked at release.
- **Startup**: restore verifies the sealed snapshot and contribution chain head only.
  Registration archives and business history are written atomically with each
  live operation, never reconstructed at boot. Composite format 10 restores only
  client authority version 12 and owner grants version 1; every other version is
  refused, not migrated.
  Business-history and registration-archive validators accept only
  `atomic-operation` provenance; explicitly retired backfill rows are refused,
  not relabeled.
- **Evidence isolation**: memory and PostgreSQL key records and lifecycle
  transitions by tenant. Reads, erasure, continuity rosters, and ledger rebuilds
  retain that tenant boundary; equal local IDs in different tenants are distinct.
- **Authenticated derivation cuts**: reliability derivation and room moderation
  share one `Arc`-backed cut per tenant in the contextual configuration. Every
  lookup probes the gapless tenant journal high water; a changed revision rebuilds
  and authenticates the cut, including its roster, before publication. An older
  concurrent completion cannot replace a newer cached revision. Admission and
  finalize authorization still run per request.
  Startup and sealed restore establish an empty cache; ordinary authority commits
  retain it. Entries have no TTL or eviction and remain until configuration
  replacement, while in-flight requests may retain older Arcs. Cooperative writes
  must advance the journal: same-revision out-of-band payload or key tampering is
  not reauthenticated on a cache hit. PostgreSQL still performs its tenant-scoped
  `COUNT(*)`/`MAX(tenant_sequence)` gap check on every lookup.

## Design vocabulary

The conceptual layer lives in [`knowledge/architecture/`](../knowledge/architecture/)
(typed claims, passport projections, standing/contribution semantics).
[`docs/records/`](records/index.md) holds the frozen implementation-phase
decisions that shaped it.
