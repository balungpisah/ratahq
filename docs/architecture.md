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
- `ratahq-canonical` — the one owner of canonical bytes: domain-separated
  length-prefixed signing messages, strict lowercase hex and `sha256:` digest
  strings; changing an output is a format change
- `ratahq-state` — copy-on-write `CowMap` / `CowSet` (O(1) clone, per-key change
  capture against a base copy) behind the identity register and the tenancy
  registry ([authority-rows design](plans/2026-11-10-authority-rows-design.md) §2)
- `ratahq-engine` — the first-party engine: `trust` (evidence-flow trust — signals, area graph,
  referral chain, community and personal views, opinions, explanations, generic
  over exact `Rational` and deterministic `Interval64`) and `beta` (certified
  regularized incomplete Beta and its quantile). Specification:
  [trust math v2](plans/2026-11-10-trust-math-v2.md); the concept is
  [evidence-flow trust](../knowledge/trust/evidence-flow-trust.md)
- `ratahq-cli` — the engine's offline file adapter (`trust --input <file>
  [--exact] [--explain]`, `trust-health`, `trust-simulate`, `trust-shadow-diff`);
  it stores and publishes nothing
- `ratahq-tenancy` — owns `TenantId`, `ApplicationId`, and `PolicyVersion`, plus
  the tenant/application registry every other crate consumes
- `ratahq-identity` — the key register; every authenticated fact flows through
  here
- `ratahq-passkey` — adding and using a passkey of the RataHQ account: the one list
  of accepted key types and the one site address around `webauthn-rs`; keeps no state
- `ratahq-service` `client_auth` — workload EdDSA assertion verification and the
  `rt1_` scoped bearer token it mints; there is no separate authentication crate
- `ratahq-service` evidence and trust — `evidence_intake` (the one admission path
  for the public evidence routes and the operator's `ratahq-api evidence`
  commands), `evidence_persistence` (the durable, signed, journaled evidence
  ledger), `trust_release` (governed `ratahq-trust-release/1`), `trust_evidence`
  (ledger records → engine inputs) and `trust_opinion` (request, answer, cache)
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
- **Member enrolment**: a platform's `trust-submit` workload creates an application-local
  account with `POST /api/v1/memberships` and reads its issued handle through
  `GET /api/v1/memberships/{handle}`. The service derives the tenant and application
  from the bearer, generates the person and participation epoch, and commits the identity
  ceremony with its idempotency receipt and `membership-enrolled` history event.
  Repeating an account with a new key returns its existing non-terminal membership;
  replaying a key returns the original bytes. The identity command is shared with
  operator provisioning, but workload enrolment records `application-declaration`.
  Such a member is usable inside its own application and remains `unclaimed`, including
  after a sign-in or invitation redemption through that platform's provider.
  Every read answers from the calling application's own records: naming another application
  as a source is refused until sharing is published.
  Declaration history refuses cross-application source selection; unlinking a binding
  does not remove this boundary. An independent RataHQ claim ceremony remains pending.
  A declared account key remains reserved after departure or an unresolved split: if
  there is no current membership, the platform cannot automatically create a replacement
  person under that key. An operator's setup does not add such a person again, and does
  not add an existing person to another application. Unresolved merge/split provenance fails
  closed.
- **Persistence**: the service authority is stored as rows. Each commit writes its
  entity and token rows, the signed format-11 head (as `service_snapshots.snapshot_bytes`)
  and the operation in one `commit_authority` transaction; the head's keyed set digest
  covers the entity rows, and token rows carry their own MAC. The `authority_integrity`
  custody secret is mandatory.
  `Store` composes `ServiceStateStore`, `ContributionLedgerStore`,
  and `EvidenceV2Store`; both adapters implement all three, and every method is required
  (no trait answers "unsupported" on an adapter's behalf). Each method belongs to one domain trait; concrete adapter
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
  `conformance` feature. The PostgreSQL schema is one baseline migration,
  `0001_schema.sql`. It holds `authority_entities` and `authority_tokens`; bounds the
  `service_snapshots` head at 4,096 bytes (`MAX_AUTHORITY_HEAD_BYTES`, which the store also
  checks before writing); requires the integrity MAC on every operation receipt and history
  event; and stamps every receipt with the revision of the commit that wrote it, indexed
  with the history revision for the start probe.
  `ServiceStateStore::commit_authority` applies exact entity inserts, replaces and deletes
  (replaces and deletes checked against the expected old row MAC), token rows and the head
  under the revision fence, in the operation's serializable transaction; it journals
  nothing. The `journal` table is the tenant evidence stream only (its store-wide
  `"sequence"` column remains as an order, verified by no reader).
  `authority_snapshot` reads the head and rows from one snapshot. A row is keyed by
  collection (`identity/…`, `tenancy/…`, `client/…`, `grants/…`) and entity key and
  carries a schema version, the revision it was written at and its MAC. The head carries the
  entity count, a keyed tag over the row set and the contribution-chain scalars, plus an
  Ed25519 attribution signature under `state_binding`
  ([design](plans/2026-11-10-authority-rows-design.md)).
  The identity register, the tenancy registry, client authority and owner grants hold their
  collections in `ratahq-state` `CowMap`/`CowSet`, hand each command's changed rows to the
  commit and load from rows at start-up; none of them has a sealed snapshot of its own.
  Every owner-presentation grant carries a required identity binding (membership and binding
  epochs); a membership holds at most 64 live grants in one application. The registration
  queue in client authority is authoritative (at most 100 pending requests, a seven-day
  pending lifetime, 200 retained decisions); `registration_archives` is the durable
  applicant-facing record of the same command, written atomically in the same serializable
  transaction so status proofs need no service lock. Client authority also keeps
  `registration_approved_clients`, because archives expire while an approval-created
  client's origin must stay provable. Per-client fairness bounds cap live tokens
  (default 1,024) and live assertion-replay entries (default 512); they are the only token
  and replay bounds, with no global cap. Start-up reads the entity rows first and verifies
  them, then reads the token rows in pages that must each report the verified head's
  revision; each token must name a registered client within its verified per-client bound,
  so only authenticated values bound the read. The retired policy fields `max_tokens` and
  `max_assertion_replays` are unknown fields: a policy that names them is refused.
  Identity keeps its event journal as a bounded retained window (16,384 newest events,
  `MAX_RETAINED_IDENTITY_EVENTS`) stored as `identity/event` rows; no command decides from it.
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
- **Startup**: start-up is the only restore. With `removals_file` configured it also applies
  every departure and erasure that an older restored database lacks, and so do `seed` and the
  offline commands that write
  (`ratahq-service/src/removals.rs`). A departure is recognised in a copy from before a
  claim or a merge too; when the database holds a listed membership id for another person,
  start-up refuses. Without the `authority_integrity` secret it
  refuses (`integrity-secret`) before reading the store. It reads the store's start probe, then
  the head (format 11, operator, signature, revision), then the entity and token rows in
  pages: every page must report the verified head's revision; a page at another revision
  restarts the load from the head the store then holds, three attempts in all, then
  `store-moved`. It verifies every row, the set count and digest, the tokens and their
  per-client bounds, then reads the contribution chain head and, as the attempt's last read,
  the start probe again: the chain head must match the head's scalars and no business
  history or operation receipt may be above the head revision (judged history, then
  receipts, then the chain). A failure of these last checks, a chain mismatch included,
  re-reads the head; a head that moved restarts the load (same three attempts), an
  unmoved head refuses. The guarantee is exactly: every receipt or history row present when
  that final probe runs, which is after the last page read, is at or below the verified head;
  a change after the final probe is outside the start-up check. The probe read before the head
  refuses as well. Only then does it install and publish.
  The history and receipt checks (`history-revision`, `operation-revision`) refuse a
  head-and-rows rollback that left newer history or receipts untouched (a partial restore, or
  tampering that does not rewrite those tables). They are not proof against an attacker who
  can write those tables. Every receipt and history row carries a
  MAC under a key derived from `authority_integrity`, checked when the row is read to answer a request or a replay: a
  missing or wrong one refuses (`receipt-mac`, `history-mac`). A receipt's revision stamp is
  outside its MAC, so such an attacker can still lower a stamp.
  Without a head, any entity row, token row, contribution record, operation receipt or
  history row refuses the start; there too the deciding probe is read last, after the
  emptiness reads, and a refusal re-reads the head (a head that appeared is loaded instead).
  A database made by an earlier build is refused before this, because its applied migrations
  differ. A head in another format is refused as `head-format`. Nothing is migrated: the
  operator re-initialises. Each refusal names its check (for example `head-format`, `head-signature`, `head-revision`, `row-mac`, `set-count`, `set-digest`,
  `history-revision`, `operation-revision`).
  Registration archives and business history are written atomically with each
  live operation, never reconstructed at boot.
  Business-history and registration-archive validators accept only
  `atomic-operation` provenance; explicitly retired backfill rows are refused,
  not relabeled.
- **Evidence isolation**: memory and PostgreSQL key records and lifecycle
  transitions by tenant. Reads, erasure, continuity rosters, and ledger rebuilds
  retain that tenant boundary; equal local IDs in different tenants are distinct.
- **Authenticated derivation cuts**: reliability derivation, room moderation and
  trust opinions share one `Arc`-backed cut per tenant in the contextual
  configuration (`open_authenticated_derivation_cut_cached` in
  [`evidence_persistence.rs`](../engine/ratahq-service/src/evidence_persistence.rs)).
  A lookup probes only the tenant journal head (`tenant_journal_head`: PostgreSQL
  `MAX(tenant_sequence)`, one index descent, no gap check) and reuses the cut when the
  head is unchanged. A changed head reopens the whole cut: it reads the tenant's complete
  records, transitions, deliveries, journal witnesses and roster, revalidates and
  re-verifies them, and accepts the cut only if the verified gapless high water
  (`tenant_journal_high_water`: `COUNT(*)`/`MAX(tenant_sequence)` over the tenant
  stream, [`journal.rs`](../engine/ratahq-store-postgres/src/journal.rs)) is equal
  before and after. An older concurrent completion cannot replace a newer cached
  revision. Admission and finalize authorization still run per request.
  Startup establishes an empty cache; ordinary authority commits
  retain it. Entries have no TTL or eviction and remain until configuration
  replacement, while in-flight requests may retain older Arcs. Cooperative writes
  must advance the journal: same-revision out-of-band payload or key tampering is
  not reauthenticated on a cache hit. The full-tenant reopen is the open residual
  EVIDENCE-UNBOUNDED-LIST ([decision record](records/2026-11-10-evidence-intake-and-live-trust.md)).
- **Evidence intake**: `POST /api/v1/evidence/records` and `/transitions` and the
  operator's `ratahq-api evidence admit|transition` all go through `EvidenceIntake`
  ([`evidence_intake.rs`](../engine/ratahq-service/src/evidence_intake.rs)).
  Authorization reads the published read authority; the write takes no service writer
  lock and is not an authority commit. Each tenant has one in-process
  `DurableEvidenceLedger` handle behind an async mutex, opened lazily by a supervised task
  that a departing request does not cancel; a handle poisoned by an uncertain store commit
  is dropped and reopened from durable truth. A workload submission must be signed over
  the canonical content bytes with the client's registered Ed25519 key at its current key
  epoch, re-checked once the tenant's ledger is held; operator-configured trusted signers
  serve only the offline tool. The ledger has its own delivery-key idempotency and one
  atomic store write (row, delivery binding, tenant journal event). Before resyncing it
  probes the MAX-only head; after a confirmed write it accepts its own sole journal delta
  through one verified `COUNT(*)`/`MAX` probe, otherwise it rebuilds. Stored entries are
  format `/3` and name the admitting authority (for a workload: client, key id, key epoch
  and verifying key, inside the service MAC); older formats are refused by name.
- **Trust serving**: `POST /api/v1/passport/trust-opinion` is prepared against the
  published read authority exactly like the passport projection (owner-presentation
  grant, admitted subject and viewer), computed without it, and released only after
  reauthorization with fresh time; a release, anchor, verifier or decay bucket that changed
  meanwhile answers `release-unavailable`
  ([`persistence/trust.rs`](../engine/ratahq-service/src/persistence/trust.rs)). At HEAD
  it uses the built-in `ratahq-trust-defaults/1` when no release is configured. The
  application's own platform handle, obtained from `GET /api/v1/evidence/platform-handle`,
  is the default anchor and verifier. A community view without a platform attestation
  abstains with `no-platform-attestation`; a personal view needs no anchor. Members
  absent from the continuity roster count as provisional.
  A governed release `ratahq-trust-release/1` is an optional override per
  (application, context): parameters, anchors, optional verifiers and a window, signed
  by the tenant's continuity governor (`ratahq-api trust-release sign`), installed in
  `contextual_evidence.trust_releases` and admitted at start. A bad release refuses
  start; a configured release that cannot serve answers `release-unavailable`, without
  falling back to defaults.
  [`trust_evidence.rs`](../engine/ratahq-service/src/trust_evidence.rs) maps the cut's
  own-application Active, unexpired records in the context, from currently admitted
  sources only, to engine inputs, with control from the continuity roster; only the selected verifiers
  (outside the author's and subject's control groups) make resolutions count. One
  `AreaGraph<Interval64>` per (tenant, application, context, release digest, decay
  bucket, tenant journal head, latest record expiry reached, non-admitted sources) is built
  in its own task on the trust compute pool (two slots, separate from the passport pool and shared
  with reliability derivations and room projections, and the API gives the three together eight turns; the tenant cut is opened
  single-flight while holding a slot), single flight per key, in a cache of
  `trust_area_cache_entries` areas (default 8, at most 256); a newer bucket, head or
  expiry evicts older entries of its scope, and a full cache evicts the least recently used area
  of the tenant that holds the most. A context without evidence is answered without a scan and
  takes no entry, so its empty area is built again for every request. The community view's chain run is kept beside its graph and
  up to 1,024 finished community opinions are memoized per entry; a personal view runs the
  sparse chain from the viewer per request. The default and release selection is specified in
  ([platform trust API](plans/2026-11-10-platform-trust-api.md) §4, §4a).

## Authority-rows scale benchmark (R8 phase 7)

Measured on a 2-vCPU, 7.8 GiB RAM Linux VM via
`cargo run --manifest-path engine/Cargo.toml --release -p ratahq-service --example authority_scale -- --persons 100000`
([`authority_scale.rs`](../engine/ratahq-service/examples/authority_scale.rs)):

| Metric | Measured value |
| --- | --- |
| Total persons (`provision_identity_membership`) | `100,016` |
| Persisted authority entity rows | `316,441` |
| Cold `PersistedService::start` row load + MAC/set-digest verification | `13,636.28 ms` (~23,200 rows/s) |
| `ReadAuthorityHandle::read_authority()` publication clone | `32.8 ns` (O(1) `Arc` clone) |
| Single-person commit at 1,000 persons (with dev `authority-shadow-oracle`) | `19,754.0 us` median (`21,590.6 us` p95) |
| Single-person commit at 100,000 persons (with dev `authority-shadow-oracle`) | `974,656.7 us` median (`1,097,843.4 us` p95) |
| Peak RSS (`VmHWM`, `InMemoryStore` + dev shadow oracle) | `1,530.7 MiB` |

Note: Cargo compiles `ratahq-service` examples with `[dev-dependencies]`, which enables the
test-only `authority-shadow-oracle` feature (retaining a full shadow copy of all entity rows
and cloning it on every commit to assert live-state parity). Production `ratahq-api` release
builds forbid `authority-shadow-oracle` (`scripts/security/check_release_features.py`), so
production commits omit the O(N) shadow copy and only stage and MAC the changed rows, while
the cold-startup verification (`13.6 s` for `316,441` rows) and publication clone (`32.8 ns`)
measure the exact production paths.

## Design vocabulary

The conceptual layer lives in [`knowledge/architecture/`](../knowledge/architecture/)
(typed claims, passport projections, standing/contribution semantics).
The trust calculation served live is
[evidence-flow trust](../knowledge/trust/evidence-flow-trust.md); the owner's written risk
acceptance that put it live is
[live trust risk acceptance](../knowledge/trust/live-trust-risk-acceptance-2026-11-10.md).
[`docs/records/`](records/index.md) holds the frozen implementation-phase
decisions that shaped it.
