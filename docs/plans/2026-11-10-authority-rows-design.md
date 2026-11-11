<!-- Design produced by a read-only planning agent on 2026-11-10 from commit 46d3333; lead decisions are
at the end. Numbers in sections 4 and 9 are estimates until measured. -->

# R8 design: authority as rows, change sets, keyed set digest

All paths below are under `/Users/laptopdp/Developer/sabrang/ratahq/`. Nothing was built or run; every number in sections 4 and 9 is an estimate from reading the code and must be measured.

## 0. Summary of the design

- **Aggregates become cheaply clonable.** Replace the `BTreeMap`/`BTreeSet` fields inside the four aggregates with a copy-on-write map. `Arc::make_mut` in `touch_component` then costs a few pointer copies, so the existing staging, swap, install and publication code survives almost unchanged.
- **Change capture is tracked keys plus a targeted comparison.** The map records touched keys; at the end of a command each touched key is compared against the pre-command copy to yield upsert, delete or nothing.
- **Six collections stop being stored.** `pair_reservations`, `key_reservations`, `issued_handles`, `splits` and the credential ledger's `bindings` are already fully re-derived and compared by restore today. The owner-grant byte ledger is deleted outright, with the budgets it serves.
- **Tokens go in their own table outside the digest; assertion-replay entries stay inside it.** The rule: a row may sit outside the digest only if its absence or staleness can never grant authority.
- **The head row is the existing `service_snapshots` row.** It keeps its revision compare-and-set and now holds a small signed head instead of the composite. The pinned test names stay literally true.
- **Integrity is a row MAC plus an additive keyed set sum.** The head publishes only a keyed tag over the sum, never the sum itself.

Findings from the code that shaped this:

- The "~1.7 token exchanges per second" is a capacity division, not CPU: `max_tokens: 1_024` in `engine/ratahq-api/src/bootstrap.rs:366` over a 600 s lifetime, split by `client_share` (`engine/ratahq-service/src/client_auth.rs:1418`). (Historical: `max_tokens`, `client_share` and `MAX_RETAINED_TOKENS` were removed in R8 phase 6; only the per-client bounds of section 6 remain, and a stored policy still naming `max_tokens` refuses start-up.)
- `RataHqService::restore_sealed` (`engine/ratahq-service/src/service.rs:1331`) discards the register built from `config.handle_key`. After genesis the configured handle key is ignored in favour of the plaintext copy in the snapshot.
- Token invalidation is always by epoch (`rotate_registered_key`, `disable_registered_authority`). `revoke_token` has no production caller. The token soundness argument in section 6 depends on this.
- Live gate pins that must keep their names:
  - `complete_service_state_is_atomic_and_durable`
  - `restart_revalidates_complete_authority_and_refuses_bad_composites`
  - `overlapping_operation_retry_preserves_its_live_checkpoint`
  - `refused_cancelled_and_ambiguous_commands_preserve_one_lineage`
  - `assertion_replay_and_stale_authority_refuse_across_restart`
  - `opaque_workload_tokens_are_bounded_and_separately_authorized`
  - `per_client_retention_shares_survive_restart_and_isolate_noisy_neighbors`
  - the three PostgreSQL names in section 3.

## 1. Entity inventory

Sizes are approximate JSON bytes per row. "Head" means a scalar carried in the signed head row, not an entity row.

### Identity (`engine/ratahq-identity/src/register.rs:224`)

| Collection (row name) | Key | Size | Written by | Class |
|---|---|---|---|---|
| `identity/meta` (operator, handle-key commitment; see Q5) | `-` | 150 | genesis only | stored |
| `identity/counters` (`next_membership_ordinal`, `next_binding_ordinal`, `next_sequence`, first retained event) | `-` | 120 | every identity command | stored |
| `identity/application` | application id | 80 | `register_application` | stored |
| `identity/provider-adapter` | `kind\|issuer` | 250 | admin, rare | stored |
| `identity/provider-route` | `application\|route` | 0.5–3 K | admin, rare | stored |
| `identity/invitation` | verifier hex | 180 | issue, redeem; 24 h TTL | stored |
| `identity/recovery-codes` | membership id | 1.1 K | enrol, each code use | stored |
| `identity/recovery-attempt` | subject | 250 | begin, contest, complete | stored |
| `identity/person` | subject | 300 | create, canonicalize, compromise, case open/close, epoch | stored |
| `identity/membership` | membership id | 500 | open, every transition, attach binding (binding epoch) | stored |
| `identity/binding` | binding id | 500 | attach, every binding transition | stored |
| `identity/merge` | case id | 1–4 K | merge, split | stored |
| `identity/event` | `{sequence:020}` | 400 | every identity command (1..N inserts, N ring deletes at the cap) | stored (see Q4) |
| `pair_reservations`, `key_reservations`, `issued_handles`, `splits` | – | – | – | derived |
| `RegisterIndexes` (5 maps) | – | – | – | derived (already) |

### Tenancy (`engine/ratahq-tenancy/src/registry.rs:191`)

| Collection | Key | Size | Written by | Class |
|---|---|---|---|---|
| `tenancy/meta` (genesis state with plan) | `-` | 1–50 K | genesis, once | stored |
| `tenancy/tenant` | tenant id | 300 | `register_tenant` | stored |
| `tenancy/application` | application id | 1–2 K (declared maxima about 45 K) | register, transition, credential change | stored |
| `tenancy/lifecycle` (current, last effective, count) | application id | 120 | each transition | stored |
| `tenancy/lifecycle-transition` | `app\|{ordinal:010}` | 250 | each transition, append-only | stored (one in-memory `LifecycleHistory` maps to many rows) |
| `tenancy/credential-epoch` | `app\|{epoch:010}` | 300 | mint, revoke, compromise | stored |
| `tenancy/tombstone` (merges `tombstones` and `tombstoned_tenant`) | application id | 80 | tombstone | stored |
| `tenancy/attempt` | attempt id | 150 | each registration | stored |
| `tenancy/singleton` (`owner`, `ever_owned`) | tenant id | 120 | singleton registration, tombstone | stored |
| credential `bindings` (reference to application and environment) | – | – | – | derived |

### Client authority (`engine/ratahq-service/src/client_auth.rs:366`)

| Collection | Key | Size | Written by | Class |
|---|---|---|---|---|
| `clock_high_water_unix_seconds`, `contribution_chain` | – | – | nearly every commit | head scalars |
| `client/meta` (retention policy) | `-` | 200 | startup install | stored |
| `client/registration` | client id | 450 | register, rotate, disable | stored |
| `client/grant` | client id | 450 | same | stored |
| `client/application-authority` | application id | 1–4 K | onboarding, lifecycle | stored |
| `client/onboarding-package` | application id | 1–4 K | startup, consume | stored |
| `client/consumed-onboarding-package` | application id | 60 | onboarding | stored (set) |
| `client/registration-approved` | client id | 60 | approval | stored (set) |
| `client/adjudication-client` | client id | 60 | startup reconcile | stored (set) |
| `client/retired-adjudicator-key` | key hex | 80 | reconcile | stored (set) |
| `client/registration-request` | request id | 600 | file, decide, prune | stored |
| `client/identity-proposal` | proposal id | 1–3 K | propose, decide, prune | stored |
| `client/assertion-replay` | `sha256(client\0jti)` hex | 110 | every token exchange; TTL at most 330 s | stored, ephemeral, inside the digest |
| tokens | verifier hex | 450 | every token exchange; TTL at most 600 s | ephemeral, own table, outside the digest |
| `eligible_clients` | – | – | – | deleted |
| expiry buckets, per-client live counters, (tenant, application) to client | – | – | – | derived (new) |
| `pending_records` | – | – | – | transient, never stored (unchanged) |

### Owner grants (`engine/ratahq-service/src/owner_grants.rs:89`)

| Collection | Key | Size | Written by | Class |
|---|---|---|---|---|
| `grants/grant` | `tenant␟application␟grant_id` | 350 | register, withdraw, supersede, narrow, reclaim | stored |
| `grants/consent-revision` | `tenant␟application␟handle` | 90 | every effective grant mutation | stored |
| `OwnerGrantLedger` (byte ledger) | – | – | – | deleted with the budgets |
| scope to grant ids, per-membership grant count | – | – | – | derived (new; removes the full scan at `owner_grants.rs:425`) |

### Invariants that span entities, and how load checks them

Every check runs in the component loader's `finish()`, after the set digest has verified and before anything is installed. These are the existing `RestoredRegisterView` and `RegistryView` checks, with "compare a stored map" replaced by "build the map and refuse a collision".

- **Reservations and bindings.** Building `key_reservations` from bindings where `state.holds_reservation()` refuses a second holder of one canonical key. Every such binding must name an existing membership.
- **Pair reservations and memberships.** Building `pair_reservations` from pair-reserving memberships refuses a second holder of one `subject|application`.
- **Handles.** Each membership handle is re-derived from the configured key and must be unique. `issued_handles` is the resulting set.
- **`splits` and merges.** `splits` is built from `merge.split_repaired_by`; a repair named by two merges refuses.
- **Credential ledger and applications.** `bindings` is built from epoch records and refuses a reference owned twice. There is at most one active epoch per application. `check_live_credentials_and_provenance` stays as is.
- **Lifecycle.** Transition rows must be gapless from ordinal 0 to the count in `tenancy/lifecycle`. The existing replay is the check.
- **Unchanged checks.** Row key equals the identity the record carries; ordinals are below counters; counters are below the ceiling; fence cause versus binding state; invitation, recovery and provider-route references; singleton ownership and lifetime; genesis disposition; client registration and grant pairs; proposal and queue validation.
- **Events.** Sequences are strictly increasing, below `next_sequence`, and contiguous from the first retained sequence.
- **Owner grants.** A grant's scope must have a consent-revision row.
- **Replay entries and tokens.** Each names a registered client. Per-client counts are rebuilt.

## 2. Change capture

### Comparison

| Option | Verdict |
|---|---|
| A. Tracked collections with an undo log of prior values | Sound, but every mutation of every derived index needs an inverse and undo must replay in reverse. Invasive in a 5,000-line register. |
| B. Commands emit change sets explicitly | Rejected. There are about a hundred mutation sites. One forgotten emission makes memory and rows diverge silently until the next start refuses on digest mismatch. It would need option C as an oracle anyway. |
| C. Diff a working copy against the base | Correct by construction but costs O(state) per command, which is the problem being removed. Kept as the test oracle. |
| **Recommended: A-prime** | Tracked copy-on-write collections. Undo is "drop the working copy". The change set is a comparison restricted to touched keys. |

### The mechanism

Add one new dependency-free workspace crate, `engine/ratahq-state`, with:

- `CowMap<K, V>` and `CowSet<K>`. A fixed-depth, 64-way radix over a 64-bit SipHash of the key (std `RandomState`, per-process keys), with:
  - a root `Arc<[Option<Arc<Node>>; 64]>`;
  - depth 1 for small collections and depth 3 for population-scale ones;
  - leaves `Arc<Vec<(K, Arc<V>)>>`, sorted.
- `clone()` is one `Arc` increment.
- Mutations (`get_mut`, `insert`, `remove`, `retain`, `get_or_default_mut`) path-copy at most three 64-slot nodes and one leaf, and push the key into a `dirty` set.
- There is no `iter()`. The names are `unordered_iter()` and `sorted_iter()`, so every call site chooses at compile time.
- `Serialize` emits a sorted map, so legacy bytes are identical during the transition. `Debug` is sorted. `PartialEq` short-circuits on pointer equality.
- `RowChange { collection: &'static str, key: String, tenant: Option<String>, value: Option<Vec<u8>> }`.

Each aggregate gains three functions:

- `rows(&self, emit)` — full export, used by genesis, tests and the oracle.
- `take_changes(&mut self, base: &Self, emit)` — drains the dirty sets. For each touched key it compares `base.get(k)` with `self.get(k)` and emits an upsert, a delete or nothing. Scalar "meta" structs are compared by value.
- `loader()`, then `accept(row)`, then `finish()`.

A `get_mut` that changes nothing emits nothing. That fixes C2 without touching the thirty-odd `observe_service_time` sites. The clock and the chain head are head scalars, so a claim submission writes zero entity rows.

### Composition with identity's `preflighted` and `transact`

Neither signature changes (`engine/ratahq-identity/src/register.rs:284-313`).

- `transact` keeps `let mut working = self.clone()`. The clone is now about twenty `Arc` increments, which resolves the rest of E5. A refusal drops `working` with its dirty sets.
- `preflighted` keeps its test-mode "a refused command wrote nothing" assertion.
- Add a second test-mode assertion on success: the targeted change set equals a full row diff of the before and after states. The whole identity suite then proves change capture.
- `events: VecDeque` becomes `CowMap<u64, IdentityEvent>` plus a first-retained scalar, serialized as a sequence for legacy bytes.

### Composition with the service's four-component staging

In `engine/ratahq-service/src/service.rs`:

- **`touch_component`, `ComponentTracker`, `StagingBackup`, `rollback_staging_backup`, `take_staged_components`:** kept. The lazy backup is the pre-command `Arc`; `Arc::make_mut` is now cheap.
- **`seal_from_checkpoint`:** replaced by `collect_authority_changes(&backup) -> Vec<RowChange>` (asks only the dirty components) followed by `IntegrityState::advance(changes, candidate_revision) -> (SealedAuthorityHead, Vec<EntityWrite>, WitnessUpdates)`.
- **`StagedCandidate`:** becomes `StagedCommit { head, writes, token_rows, integrity_after, witness_updates, components }`.
- **`install_staged_candidate`:** becomes `install_staged_commit`. Same swap, plus installing `integrity_after` and the witness updates.
- **`PersistedService.checkpoint: Option<SealedServiceState>`:** becomes `integrity: IntegrityState { sum: [u64; 4], entity_count: u64 }`, always present after start.
- **Deleted:** `stage_command`, `reinstall_checkpoint`, `install_sealed_candidate`, `VerifiedComposite`, `SealedServiceState` and its wire types, `reference_staging`.
- **Genesis:** becomes the same staged path with `expected: None` and the genesis-disposition guard lifted for that one call.

The service also holds a writer-only `WitnessIndex: CowMap<u128, [u8; 32]>`, mapping a truncated SHA-256 of collection and key to the row's MAC. Replace and delete subtract the old term from this retained value. They never re-encode the old value, which could differ after a code upgrade and would drift the sum. This index is also the hook for on-demand loading later: a non-resident entity keeps only its witness, and a row fetched later is checked against it.

### Composition with read publication

Nothing changes in `ReadAuthority`, `ReadCore` or `publish_read_authority` (`engine/ratahq-service/src/persistence.rs:2558`).

- A publication is still four `Arc` clones of immutable aggregates.
- It is immutable because the writer's first touch clones the aggregate struct, which shares every subtree, and then path-copies only what it touches.
- Readers never see staged state: the working copies are swapped out during the store await, exactly as today.

Cost per command, estimated:

- About 0.3 µs per copied directory node.
- One leaf copy of `n / 64^depth` entries (38 entries at 10 million rows, depth 3).
- One `Arc<V>` clone of the touched record.
- A membership provisioning touches about twelve keys, so tens of microseconds, independent of population.

Cost per publication: four `Arc` increments and one `ReadAuthority` allocation, as today.

## 3. Store schema and contract

### Tables (new migration, next free number, nominally `0009_authority_rows.sql`)

- **`service_snapshots`** is unchanged and is the head row: `operator_principal` primary key, `snapshot_bytes` (the signed head, about 500 bytes), `snapshot_sha256`, `revision`. Add `ALTER TABLE … ADD CONSTRAINT … CHECK (octet_length(snapshot_bytes) <= 4096) NOT VALID`.
- **`authority_entities`**:
  - `operator_principal TEXT`
  - `collection TEXT COLLATE "C"`
  - `entity_key TEXT COLLATE "C"` (1 to 1024 bytes)
  - `tenant_id TEXT NULL`
  - `schema_version SMALLINT`
  - `written_revision BIGINT`
  - `value_bytes BYTEA` (1 byte to 1 MiB)
  - `row_mac BYTEA` (exactly 32 bytes)
  - `PRIMARY KEY (operator_principal, collection, entity_key)`
  - No secondary index in this pass. `tenant_id` is covered by the MAC and filled where an entity has exactly one tenant. It serves accounting now and tenant-scoped loading later.
- **`authority_tokens`**:
  - `operator_principal`, `verifier TEXT COLLATE "C"` (64 hex), `client_id`
  - `expires_at_unix_seconds BIGINT`, `issued_revision BIGINT`
  - `value_bytes BYTEA` (at most 8 KiB), `row_mac BYTEA` (32)
  - `PRIMARY KEY (operator_principal, verifier)`
  - index `(operator_principal, expires_at_unix_seconds)`

`engine/ratahq-store-postgres/permissions.json` adds:

- `authority_entities`: SELECT, INSERT, UPDATE, DELETE
- `authority_tokens`: SELECT, INSERT, DELETE

`service_snapshots` is unchanged. Regenerate with `scripts/generate_postgres_capabilities.py --write`.

### Trait (`engine/ratahq-store/src/service.rs`)

One commit method replaces `put_service_snapshot`, `put_service_snapshot_and_operation` and `put_service_snapshot_and_operation_with_history`. That also removes D12.

```rust
pub enum EntityWrite<'a> { Insert(&'a EntityRow), Replace(&'a EntityRow), Delete(&'a EntityKey) }
pub struct AuthorityCommit<'a> {
    pub head: &'a SealedServiceSnapshot,
    pub expected: Option<SnapshotRevision>,
    pub entities: &'a [EntityWrite<'a>],
    pub token_inserts: &'a [TokenRow],
    pub expire_tokens_through_unix_seconds: Option<u64>,
    pub operation: Option<OperationCommit<'a>>, // receipt, prune horizon, records, expected_record_count, history
}
fn commit_authority(&self, operator, commit) -> Result<AtomicServiceOperationOutcome, StoreError>;
fn get_service_snapshot(&self, operator) -> Result<Option<StoredServiceSnapshot>, StoreError>; // unchanged
fn authority_entities_page(&self, operator, after: Option<&EntityKey>, limit) -> Result<AuthorityEntityPage, StoreError>;
fn authority_tokens_page(&self, operator, after: Option<&str>, limit) -> Result<AuthorityTokenPage, StoreError>;
```

Both page types carry `revision: Option<SnapshotRevision>`, read in the same statement as the rows.

### Contract rules, identical for both adapters

- **Judgement order is unchanged:** exact operation replay first (returns `Existing`, writes nothing, including no entity or token rows), then the revision fence, then history and archive.
- **The fence is unchanged:** `SELECT revision … FOR UPDATE` on the head row under SERIALIZABLE. `None` yields 1; `Some(r)` yields `r + 1`; a mismatch is `RevisionConflict` with nothing written anywhere. The head row lock stays the per-operator serialization point.
- **Entity writes are exact:**
  - `Insert` must create a row.
  - `Replace` and `Delete` must affect exactly one row.
  - Each row's `written_revision` must equal the new revision.
  - Any miss refuses the whole commit with `RecordRefused`. The service maps this to a conflict and poisons, because durable truth diverged from memory.
- **Token expiry is a bounded predicate delete,** at most `MAX_TOKEN_PURGE_PER_COMMIT = 1_000`, oldest first.
- **Per-request bounds:** `MAX_ENTITY_WRITES_PER_COMMIT = 16_384` and 16 MiB of values per commit. The reason is bounded transaction and statement size. Over-size refuses before any write.
- **Pages** are keyset-ordered by `(collection, entity_key)` in byte order and bounded by `MAX_AUTHORITY_PAGE_ROWS = 10_000`.

PostgreSQL uses one statement per kind with `unnest` arrays, in the transaction that already holds the operation, ledger, projection and history writes. This goes in a new `engine/ratahq-store-postgres/src/authority_rows.rs`, called from `service_operations.rs`.

The memory adapter (`engine/ratahq-store/src/memory/service.rs`) adds two `BTreeMap`s to `State` and stages the same checks before mutating.

### Conformance (`engine/ratahq-store/src/conformance/`)

The existing `check_service_snapshot_*` and `check_atomic_*` functions are rewritten onto `commit_authority`. New checks:

- `check_authority_entity_writes_are_exact_or_refuse_whole`
- `check_authority_conflict_writes_no_rows_tokens_or_operation`
- `check_authority_replay_writes_no_entity_rows`
- `check_authority_pages_are_ordered_bounded_and_report_one_revision`
- `check_authority_tokens_insert_expire_and_page`
- `check_authority_rows_are_operator_partitioned`
- `check_authority_commit_bounds_are_refused`

### The pinned PostgreSQL names

- **`service_snapshot_is_the_only_revision_authority`.** The head row is the only revision source.
  - A commit with `None` yields 1; with `Some(1)` and entity writes yields 2.
  - Stale `Some(1)` and `None` both refuse with `RevisionConflict`.
  - After the refusals, head bytes, revision, entity pages, token pages and journal are byte-identical to before.
  - Every page reports the head's revision, and no row's `written_revision` exceeds it.
- **`atomic_service_operation_is_concurrent_partitioned_and_restart_durable`.** Concurrent commits for two operators carry head, entity writes, operation, records and history.
  - Each is all-or-nothing.
  - Neither operator's pages show the other's rows.
  - Exact replay returns `Existing` and changes no entity row.
  - A new pool reads the identical head, pages and operation.
- **`concurrent_service_snapshot_writers_leave_exactly_one_winner`.** Eight rounds; two writers with the same expected revision each `Replace` one shared key with different values and `Insert` a distinct key.
  - Exactly one winner and one `RevisionConflict` per round.
  - The shared key holds the winner's value, the loser's distinct key is absent, and the head is the winner's.

### Coordination

- Wave 2B may also want the next migration number. Allocate at landing.
- D3 decides whether a commit still appends to the global `journal`. Until then the commit appends one event as today.

## 4. Integrity construction

### Keys

Add a new 32-byte custody secret `authority_integrity` to `CustodyMaterial` (`engine/ratahq-service/src/custody.rs`). It is subject to the same all-zero and reuse refusals as the others. Derive four sub-keys by HKDF-SHA-256 with the existing salt and distinct `info` strings:

- `K_row`
- `K_term`
- `K_head`
- `K_tok`

Precompute the inner and outer HMAC states once per key.

### Row MAC (stored in `row_mac`)

```
M_row = signing_message("ratahq:authority:entity-row:v1",
          [operator, collection, entity_key, tenant-presence ‖ tenant,
           schema_version, written_revision, SHA-256(value_bytes)])
tag   = HMAC-SHA-256(K_row, M_row)
```

`signing_message` is the length-prefixed encoder in `engine/ratahq-canonical/src/lib.rs`. `written_revision` is the revision of the commit that wrote this row version, so two versions of one key always have different MAC inputs unless they are the same row.

### Set sum (never stored, never logged)

```
term(row) = HMAC-SHA-256(K_term, signing_message("ratahq:authority:set-term:v1", [tag]))
D         = Σ term(row) mod 2^256   (little-endian 256-bit integers, [u64; 4] with carry)
n         = number of rows
```

The writer holds `D` and `n` in memory and updates them by adding and subtracting terms.

### Head (stored in `service_snapshots.snapshot_bytes`, format 11)

```
head_tag  = HMAC-SHA-256(K_head, signing_message("ratahq:authority:head-tag:v1", [operator, revision, n, D]))
signature = Ed25519(state-binding key) over
            signing_message("ratahq:service:authority-head:v1",
              [operator, "format:11", revision, n, head_tag,
               clock_high_water, chain_length, chain_head_sha256])
```

The head is canonical JSON of those fields plus `signature_hex`. There is no nonce: the revision is inside both the tag and the signature. The head is deterministic for a given state. That preserves exact-byte readback after an ambiguous commit, and the overlapping identical genesis that `an_overlapping_exact_genesis_observes_the_same_durable_publication` pins.

### Token MAC

`HMAC(K_tok, signing_message("ratahq:authority:token-row:v1", [operator, verifier, client_id, expires_at, issued_revision, SHA-256(value)]))`. The loader also requires the decoded value to agree with the columns.

### Security argument

The adversary reads and writes every table and holds no key.

- **Forgery.** Creating or altering a row, or moving a value to another key, collection, tenant, schema, revision or operator, requires forging HMAC under `K_row`.
- **Mix-and-match.** With forgery excluded, a row set the adversary presents consists of row versions that existed at some time, at most one per key. The loader refuses duplicate keys itself and does not rely on the primary key.
- **Any set other than the one committed at revision r fails.** Let S* differ from S_r. The difference of the sums is a non-empty ±1 combination of terms of distinct row versions.
  - If HMAC-SHA-256 is a PRF and `K_term` is secret, those terms are independent uniform 256-bit values the adversary has never seen in any form.
  - The stored MAC is under an independent key, and the head exposes only a PRF output over `D`.
  - So the difference is zero with probability about 2^-256 per attempt.
- **Attempts are online and loud.** Each attempt is a service start that refuses.
- **Consequence.** Dropping a row, resurrecting a deleted row, rolling one or several rows back to older valid versions, or pairing an old head with a newer or mixed row set are all refused at the next start.
- **During a run** the instance never reads rows back, so tampering cannot influence it. A missing row is also caught earlier, when next replaced or deleted, by the exact-row-count rule.

### What remains possible

- **Denial of service** by any corruption.
- **Reading all plaintext.**
- **Whole-authority rollback.** Replaying a head together with the complete row set that was committed with it verifies. That is out of scope exactly as today. As today, it is refused only when the contribution ledger has advanced since, through the chain-head check.

### Construction relied on, and where this departs from it

The closest published construction is MSet-Add-Hash from Clarke, Devadas, van Dijk, Gassend and Suh, "Incremental Multiset Hash Functions and Their Application to Memory Integrity Checking", ASIACRYPT 2003. It is a keyed additive multiset hash, secure when the key is secret.

Secret terms are essential. With known terms, XOR falls to linear algebra once more than 256 versions exist, and addition falls to Wagner's generalized-birthday attack (CRYPTO 2002) against Bellare–Micciancio-style incremental hashes. That is why the term is never the stored MAC and `D` is never written.

### Items I am not sure of, for the cryptographic review

1. **Not the published form.** The published form stores a nonce-masked sum; this design stores a PRF tag over a sum kept in process memory. I believe the adversary sees strictly less, but it is not the proven form. I have not re-read the paper's exact theorem and attack model; I cite from memory.
2. **Term derivation.** `term = PRF(K_term, tag)` composes two PRFs under independent keys. The alternative is an independent PRF directly over the row fields, at about twice the hashing cost.
3. **Hand-rolled HMAC.** `hmac_sha256` in `custody.rs` has an RFC 5869 vector test only. Add RFC 4231 vectors.
4. **Unmeasured bound.** The "2^-256 per attempt" figure is an elementary argument under the PRF assumption, not a reduction with stated advantage terms.
5. **Role of the signature.** The Ed25519 signature adds nothing against this adversary beyond `head_tag`. It gives public attributability only; security rests on the HMAC keys.
6. **Memory disclosure.** `D` and the keys sit in process memory. A memory-disclosure adversary is out of scope, as it is for every existing key.

### Start-up verification and cost

Per row: one SHA-256 over the value, one HMAC over about 250 bytes, one short HMAC, and a constant-time compare (`subtle`). That is about 1.1 KB hashed.

| Cost per million rows | With SHA extensions | Software SHA-256 |
|---|---|---|
| MAC and term only | about 0.5–1 s | about 4–5 s |
| Whole load (transfer, decode, map and index build), single-threaded | about 5–10 s | more |

### Fail-closed behaviour

On any mismatch nothing is installed or published, and there is no fallback to an empty service. The error names the failing check:

- `AuthorityRowInvalid { collection, key }`
- `AuthoritySetMismatch { expected_count, found_count }`
- `StaleSealedState` (deleted in R8 phase 6b, never constructed: a head at another revision
  refuses as `AuthorityRowsRefused` with check `head-revision`)
- `StateBindingInvalid`

## 5. Start-up, restore, genesis

Load order in `PersistedService::start`:

1. **Read the head.**
   - Absent head, and no entity row, token row or contribution head: fresh pre-genesis service.
   - Absent head with any such row: refuse.
2. **Check the head.** Parse `format_version` first. Anything but 11 refuses; a format-10 blob gets a message naming re-initialisation. Verify the signature and the operator. Require `head.revision == stored.revision`. This is the existing freshness rule, unchanged.
3. **Page entities.** Each page must report the head's revision. On a mismatch restart the load, at most three attempts in all, then refuse (`store-moved`); the final digest check makes this an availability rule, not a security one. Per row: verify the MAC, refuse a duplicate key or `written_revision > revision`, accumulate the term, record the witness, and hand the row to its component loader by collection prefix. An unknown collection or schema version refuses.
4. **Check the set.** Compare `n` and `head_tag`. Only then run the loaders' `finish()` (section 1 invariants; derived indexes built here), then the cross-component checks.
5. **Page tokens.** Verify MACs; an invalid one refuses.
6. **Check the contribution chain head** against the head scalars. This is the existing O(1) check.
7. **Publish** the read authority.

Other points:

- **Genesis** is the first staged commit, with `expected: None` and revision 1, writing the plan's rows. The receipt and idempotent-replay rules are unchanged.
- **Version refusal** is now the head's `format_version` plus the per-row `schema_version`. The client-authority "version 12" and owner-grant "version 1" disappear.
- **Partial writes cannot happen.** Head, entity rows, token rows, receipt, records, projection, history and archive are one SERIALIZABLE transaction. An out-of-band partial state is caught by the digest.
- **Ambiguous commits** are reconciled as today, by reading the head back and comparing bytes at the candidate revision.

### Backup and restore drill

A `pg_dump` snapshot contains a consistent head and rows, so a restored instance verifies everything at start. Rehearsal time now grows with population and should be recorded. Script changes:

- `scripts/development/rehearse-restore.sh:228` — add the two new tables to the allowed count-drift list.
- `scripts/development/rehearse-version-compatibility.sh` — it reads format-10 bytes; update it.
- `scripts/production-consumer/benchmark-concurrency.py:873` — same.
- `scripts/production-consumer/snapshot-capacity-preflight.sql` and its test — delete.
- `scripts/falsify_guards.py:641` — re-anchor the mutation anchors.

## 6. Tokens and replay

### Why tokens may sit outside the digest

The argument holds under four conditions the implementation must keep:

- Token rows are immutable after insert. Delete `revoke_token` and the `revoked` field.
- The MAC covers verifier, client, expiry and every field.
- Every authorization re-checks the record against the digest-covered registration and grant epochs. `authorize_operation` already does this.
- An expired record is refused whether or not the row exists.

Then deleting a token row only denies service. Resurrecting one yields a record that is either expired or already valid. Forging one needs `K_tok`.

### Why replay entries must stay inside the digest

Deleting one lets a captured assertion be replayed after a restart, so its absence grants something. Replay entries are ordinary rows in `client/assertion-replay`. `assertion_replay_and_stale_authority_refuse_across_restart` keeps passing with no behaviour change. Q3 gives the alternative.

### Fast authorization

`authorize` stays a pure in-memory lookup in the published `ClientAuthAuthority`, with no store round trip:

- one SHA-256 of the presented token;
- one `CowMap` lookup;
- the epoch comparison.

Tokens are loaded at start. The single writer inserts after acknowledgement and prunes by expiry.

### Pruning

The full-map `retain` on every exchange (`client_auth.rs:1455`, `:1567-1570`) is replaced by:

- expiry buckets, `CowMap<u64 /* expiry second */, Vec<verifier>>`, with an "oldest bucket" scalar;
- per-client live counters;
- at most 64 expired entries pruned per commit (a per-request bound).

### Bounds

`eligible_clients` and `client_share` are deleted. `RetentionPolicy` becomes:

- `max_live_tokens_per_client`, default 1,024;
- `max_live_assertions_per_client`, default 512.

The reason is fairness: one client cannot crowd out another, and each client's memory and rows are bounded. There is no global cap and no dependence on how many clients ever existed. System-wide exchange rate is then bounded by the single writer's commit rate, which must be measured.

## 7. Phasing

Each phase ends green and committable. Phases 0, 1, 2a and 2b do not touch the three crates other workers are editing and can start now.

| Phase | Scope | Files | Proof | Parallel with |
|---|---|---|---|---|
| 0 | `ratahq-state`: `CowMap`, `CowSet`, `RowChange` | new `engine/ratahq-state/`, `engine/Cargo.toml` | model test against `BTreeMap` under random operations; clone-isolation; sorted `Serialize` equals `BTreeMap` bytes | 1 |
| 1 | Store contract, both adapters, conformance, migration, grants; old methods remain | `engine/ratahq-store/src/service.rs`, `memory/service.rs`, `conformance/`; `engine/ratahq-store-postgres/src/authority_rows.rs`, `service_operations.rs`, `migrations/0009…`, `permissions.json`, `tests/postgres_semantics.rs` | new `check_authority_*` on both adapters; pinned names untouched | 0, 2a, 2b |
| 2a | Identity on `CowMap`; four maps derived; `rows`, `take_changes`, loader; legacy seal bytes unchanged | `engine/ratahq-identity/src/register*.rs` | existing suite; `restoring_a_current_snapshot_reseals_to_the_same_bytes`; new oracle in `preflighted`; `rows_then_loader_equals_restore` | 2b, 1 |
| 2b | Tenancy, same | `engine/ratahq-tenancy/src/registry.rs`, `credential.rs`, `lifecycle.rs`, `snapshot.rs` | same pattern | 2a, 1 |
| 2c | Client authority and owner grants on `CowMap`; token and replay indexes; per-client bounds; `revoke_token` removed; codecs | `engine/ratahq-service/src/client_auth.rs`, `owner_grants.rs` | retention tests rewritten; `per_client_retention_shares_…` body updated | after current service workers |
| 3 | Integrity module and in-process shadow: every commit computes the change set and head, applies it to a shadow row map, and under test asserts loader(shadow) equals live and recomputed sum equals running sum | new `engine/ratahq-service/src/authority_integrity.rs`, `authority_rows.rs`; `custody.rs`; `service.rs`; `persistence.rs`; `engine/ratahq-api/src/runtime_config.rs` and `init` for the new secret | whole service and API suites run with the shadow assertion on; RFC 4231 vectors; tamper table (flip, drop, resurrect, roll back one row, wrong operator, wrong key) | after 2a–2c |
| 4 | Dual write: `commit_authority` also carries the legacy blob; start loads the blob as authority and requires the row load to equal it | `persistence.rs`, both adapters, fault stores in `engine/ratahq-service/tests/` | full workspace gate, `postgres-gate.sh`, `process-journey.sh` with the equality check as a hard failure | after 1 and 3 |
| 5 | Flip: rows are authority; blob no longer written; pinned test bodies rewritten | `persistence.rs`, `service.rs`, `tests/consumer_restart_replay.rs`, `registry_persistence.rs`, `genesis_bootstrap.rs`, `postgres_semantics.rs` | all gates; new load-refusal tests | after 4 |
| 6 | Deletion (section 8); ceilings removed; scripts; `docs/architecture.md` Persistence and Startup paragraphs; knowledge card | as listed | workspace gate; `audit-contract.sh` | after 5 |
| 7 | Capacity measurement and statement | new example and script (section 9) | recorded numbers | with 6 |

**Riskiest step: phase 5.** It is de-risked by phase 3 (capture, codecs and digest proven against every existing test with no durability change) and phase 4 (the PostgreSQL path and the loader proven equal to the blob through every gate before the blob stops being authority).

**Second risk: phase 2a,** a type swap across a 5,000-line register. It is contained by unchanged legacy bytes, `assert_indexes_match_a_rebuild`, and the compile-time split of `unordered_iter` and `sorted_iter`.

## 8. What gets deleted, and what replaces its protection

### Code

- **Service:**
  - `engine/ratahq-service/src/snapshot_capacity.rs`
  - `engine/ratahq-service/src/sealed_bytes.rs`
  - the `state_binding_message` four-digest form in `state_binding.rs`
  - `SealedServiceState` and wire types, `VerifiedComposite`, `seal`, `seal_with_registry`, `seal_from_checkpoint`, `check_capacity`, `check_snapshot_capacity`, `stage_command`, `reinstall_checkpoint`, `install_sealed_candidate`
  - `seal_state` and `restore_sealed_state` (Q9)
  - `run_with_capacity`'s limit parameter and the management reserve
- **Identity and tenancy:** `engine/ratahq-identity/src/snapshot.rs`, `engine/ratahq-tenancy/src/snapshot.rs`, their two custody secrets, and the legacy backfill functions in `register_restore.rs`.
- **Store:** the three old store methods; `MAX_SERVICE_SNAPSHOT_BYTES`, `MAX_REGISTRY_SNAPSHOT_BYTES` and the composite parts of `engine/ratahq-store/src/capacity.rs`.
- **Client and grants:** `eligible_clients`, `client_share`, `OwnerGrantLedger`.

### Ceilings removed

- `MAX_APPLICATION_IDENTIFIERS`, `MAX_LEDGER_APPLICATIONS`, `MAX_TENANTS`
- `MAX_EPOCHS_PER_APPLICATION` (rows per epoch)
- `LifecycleHistory::MAX_TRANSITIONS` (rows per transition)
- `MAX_OUTSTANDING_INVITATIONS` (already one per membership, which bounds it by population)
- `MAX_RETIRED_ADJUDICATOR_KEYS`, `MAX_RETAINED_ASSERTIONS`, `MAX_RETAINED_TOKENS`
- the three owner-grant byte budgets, replaced by a per-membership live-grant bound (Q7)

### Bounds kept

Each of these has a per-request or fairness reason:

- pending registration requests (unauthenticated queue abuse)
- open proposals, in total and per proposer
- retained decided requests and closed proposals (retention)
- per-record field bounds
- onboarding packages per startup configuration
- the event ring (Q4)

### Tests

| Deleted or rewritten | Replacement |
|---|---|
| `staging_oracle_tests.rs::checkpoint_staging_is_byte_identical_to_the_reference_path` | Same command script, new oracle: targeted change set equals full row diff; loader over durable rows equals live state; refused commands leave head and rows untouched; restart equality |
| `service.rs` tests on the reference path (`refused_staged_contribution_…`, `contribution_without_atomic_operation_…`) | Re-targeted at the single staging path |
| `remediation_persist_10_verified_composite_rejects_spliced_components` | `load_refuses_one_row_rolled_back_to_an_older_valid_version`, `load_refuses_a_dropped_or_resurrected_row` |
| `remediation_persist_10_foreign_state_binding_key_refuses_decode` | `load_refuses_a_head_or_rows_authenticated_under_other_keys` |
| `v9_sealed_state_requires_a_fresh_ledger` | `a_format_10_snapshot_refuses_start_and_names_reinitialisation` |
| `…decoder_does_not_absorb_restore_freshness`, `…install_still_binds_expected_revision`, the sealed-state restore tests in `tests/registry_persistence.rs` | `load_refuses_a_head_whose_revision_is_not_the_stores`, `a_page_from_another_revision_is_retried_then_refused` |
| `snapshot_capacity_tests.rs` (four) and `tests/remediation_persist_07.rs` (five) | `command_cost_is_flat_in_population`; per-client and per-membership fairness tests; `check_authority_commit_bounds_are_refused` |
| `owner_grants_component_over_cap_refuses_below_ordinary_limit` | `one_membership_cannot_exceed_its_grant_bound_and_others_are_unaffected` |
| `restart_revalidates_complete_authority_and_refuses_bad_composites` (pinned) | Same name; body becomes the tamper table against stored rows |
| `write_path_profile.rs` | Repurposed to profile the new path |

## 9. Capacity statement

None of this is measured.

### Memory

In-memory state stays complete, so RAM is the population limit. Per entity, including record, key, `Arc`, leaf slot, derived index entries and a roughly 90-byte witness:

| Entity | Estimate |
|---|---|
| Person | 0.4–0.5 KB |
| Membership | 0.9–1.1 KB |
| Binding | 1.1–1.4 KB |
| Recovery-code set | 2.5–3 KB |
| Owner grant with its consent revision | about 0.9 KB |
| Token | about 0.6 KB |

For one million persons with 1.2 memberships and 1.5 bindings each:

- about 3.5–4 GB for identity alone;
- 5–9 GB with a grant per membership and recovery codes enrolled.

The current 512 MiB container would hold on the order of 50,000 persons. This is the reason the on-demand step exists. That step needs no change to schema or integrity: resident entities keep full state; non-resident ones keep only the witness.

### Start-up

About 4–6 rows per person. At 5–10 µs per row single-threaded, that is roughly 30–60 s per million persons. MAC and decode can move to the bounded blocking pool if that is too slow.

### Write cost

- **In-memory staging:** tens of microseconds, independent of population.
- **Token exchange:** head update, one token insert, one replay insert, bounded prunes.
- **Claim submission:** zero entity rows.
- **Membership provisioning:** about 8–12 rows.
- **Grant mutation:** 2 rows.
- **Merge or split:** proportional to the two persons' memberships and bindings.
- **Throughput:** one writer times the transaction latency, perhaps a few hundred commits per second.

### How to measure

- **New `engine/ratahq-service/examples/authority_scale.rs`** (release build, `InMemoryStore`). Populate N persons with configurable fan-out, then report load time, per-command staging time at N and at N/100 (must be flat), and publication time.
- **A wrapper script** to capture peak RSS, since the workspace forbids `unsafe`.
- **Extend `engine/ratahq-store-postgres/examples/write_txn_timing.rs`** for commit latency per command class and exchange throughput.
- Record results in `docs/plans/2026-11-10-codebase-untangling-pass-2.md` and state them in `docs/architecture.md`.

## 10. Open questions for the lead

1. **Head row location.** Reuse `service_snapshots`, or add `authority_heads` and drop the old table? Recommend reuse: pins, scripts and grants stay valid.
2. **MAC key source.** New custody secret `authority_integrity`, or derive from the state-binding seed? Recommend the new secret (one key, one primitive), and retire the identity-snapshot and registry-snapshot secrets in phase 6. That removes two fields from `PublishedVerificationKeys`.
3. **Replay entries.** Digest-covered rows, or memory-only with a restart floor that refuses assertions with `iat <= durable clock + 30 s`? Recommend rows. The floor is sound and cheaper but refuses fresh exchanges for up to 30 s after a restart and changes a pinned behaviour.
4. **Identity events.** Keep the 16,384-event ring as digest-covered rows, or make it an append-only journal table bound by a chain head and not held in memory? No production code reads it. Recommend the ring for this pass and the journal as a follow-up.
5. **Handle-derivation key.** Keep the plaintext in `identity/meta`, or take it only from configuration and store a keyed commitment? Recommend the commitment. Today the configured key is silently ignored after genesis, and this would remove a secret from the database and every backup.
6. **Global journal append per commit.** Keep until D3 decides. Recommend that D3 remove it before phase 5, so the new commit path is never contended on the journal tail.
7. **Bound values.** Proposed: 1,024 live tokens and 512 live assertions per client; 64 live owner grants per membership per application; one outstanding invitation per membership. These need your confirmation.
8. **Authority-only rollback.** Add a start-up check that `business_history_high_water` does not exceed the head revision? Recommend yes if that table's semantics allow it; I did not verify them.
9. **`seal_state` and `restore_sealed_state`.** These have test callers only. Recommend deleting them and expressing the freshness tests at the load boundary.
10. **Row value encoding.** JSON through the existing `Stored*` codecs, or a compact binary form? Recommend JSON now; `schema_version` allows a later change per collection.
11. **Start-up target.** What load time per million persons is acceptable? That decides whether parallel verification belongs in this pass.

### Critical Files for Implementation

- `/Users/laptopdp/Developer/sabrang/ratahq/engine/ratahq-service/src/service.rs`
- `/Users/laptopdp/Developer/sabrang/ratahq/engine/ratahq-service/src/persistence.rs`
- `/Users/laptopdp/Developer/sabrang/ratahq/engine/ratahq-identity/src/register.rs`
- `/Users/laptopdp/Developer/sabrang/ratahq/engine/ratahq-store/src/service.rs`
- `/Users/laptopdp/Developer/sabrang/ratahq/engine/ratahq-store-postgres/src/service_operations.rs`

## 11. Lead decisions on the open questions (2026-11-10)

1. Head row: reuse `service_snapshots`.
2. MAC key: new custody secret `authority_integrity`; the identity-snapshot and registry-snapshot
   secrets retire in phase 6.
3. Assertion-replay entries: digest-covered rows.
4. Identity events: the bounded ring as digest-covered rows in this pass; an append-only journal table
   is a follow-up.
5. Handle-derivation key: taken from configuration only; the store keeps a keyed commitment; a
   mismatch refuses start.
6. Global journal: `commit_authority` does not append to the store-global journal (inventory D3). The
   legacy commit path keeps its behaviour until it is deleted.
7. Bounds: 1,024 live tokens and 512 live assertions per client; 64 live owner grants per membership
   per application; one outstanding invitation per membership. They are fairness bounds and become
   configuration if a platform needs different values.
8. Authority-only rollback: add the start-up check against the business-history high water if that
   table's semantics allow it; the implementer verifies and reports.
9. `seal_state` / `restore_sealed_state`: deleted; freshness is tested at the load boundary.
10. Row value encoding: JSON through the existing stored codecs.
11. Start-up: measure first; parallel verification joins this pass only if the measured load exceeds
    60 s per million persons.
12. Section 4 (integrity construction) is NOT accepted until an independent cryptographic review has
    answered the six items the designer flagged. Phases 0, 1, 2a, 2b and 2c do not depend on it;
    phase 3 does.
13. Determinism rule for `CowMap`: anything that feeds an output, a digest, a signature or a stored
    byte uses `sorted_iter`; `unordered_iter` is only for order-insensitive folds.

## 12. Cryptographic review outcome — binding amendments (2026-11-10)

An independent review read section 4 against the paper itself (Clarke, Devadas, van Dijk, Gassend,
Suh, ASIACRYPT 2003: appendix B and corollary 4, Permuted-MSet-Add-Hash). Verdict: the keyed
additive set sum behind a PRF head tag is that proven variant, with a PRF instead of a permutation
(sound: the writer holds the sum) and the revision inside the tag (strictly better). No forgery or
substitution attack was found on goals G1–G3. The following are part of the design from now on.

Must-fix before phase 3:

- **F1. The head tag covers everything in the head.** `head_tag = HMAC(K_head, signing_message(
  domain, [operator, format, revision, n, D, clock_high_water, chain_length, chain_head_sha256]))`.
  The Ed25519 signature is then attribution only. (Section 4 item 5 was wrong as written: the scalars
  were covered only by the signature.)
- **F2. The witness index is keyed and exact.** Index key = `HMAC(K_wit, signing_message(domain,
  [collection, key]))` truncated to 128 bits, with a fifth HKDF label. Insert requires an empty slot;
  Replace and Delete require a present slot; otherwise the command is refused before staging. (An API
  client chooses assertion `jti` values and could otherwise grind a collision in an unkeyed index and
  corrupt the in-memory sum for good.)
- **F3. Byte encodings are pinned.** Tenant: absent = the single byte `0x00`; present = `0x01` then
  the UTF-8 bytes; a present-but-empty tenant is refused on write and on load. Integers are
  fixed-width big-endian (`schema_version` u16; `written_revision`, revision, `n` u64). `D` is 32
  bytes little-endian. Negative SMALLINT/BIGINT values are refused at load. Hand-computed vectors pin
  `M_row`, the term, `head_tag` and the token MAC.
- **F4. The out-of-scope class, stated accurately.** The adversary can present any consistent
  (head, row set) pair the writer ever sealed: (a) head and authority rows rolled back while other
  tables stay current; (b) an older head over the current rows whenever the row set recurs (common
  after an idle period, once replay rows are pruned); (c) candidates from aborted or ambiguous
  commits. To narrow it, start-up refuses when any revision-stamped row in any table (token
  `issued_revision`, operation receipts, business history) exceeds `head.revision`, and the
  pre-genesis path refuses when any of those tables has rows. The custody secret is per deployment.
  *Implemented (R8 phase 6):* every operation receipt carries the revision of the commit that wrote
  it, stamped by the store inside that commit (PostgreSQL migration
  `0011_operation_service_revision.sql`; receipts written before it take the maximum `BIGINT`,
  a revision reserved for them: commits stop one below it, `MAX_AUTHORITY_REVISION`, and
  start-up refuses such a receipt whatever the head). Start-up refuses `history-revision` for
  history and `operation-revision` for a receipt above the head, so a rollback that left newer
  receipts untouched still refuses when its history rows were deleted too. *Amended (R8 phase
  6b):* a probe read only before the head missed a receipt or history row written after it and
  before the head and page reads (a commit, then a partial rollback of head and rows). The
  deciding probe is now the last read of an accepted attempt, after the last page and the
  contribution chain head (and, without a head, after the emptiness reads); a failure there
  re-reads the head, and a moved head restarts the load within the three attempts while an
  unmoved one refuses. The contribution-chain check moved with it: it is read just before
  the final probe and judged after it, so the final checks report `history-revision`, then
  `operation-revision`, then a chain mismatch, and a chain mismatch also re-reads the head
  and may restart instead of refusing at once. The guarantee: every receipt or history row present when that final
  probe runs, which is after the last page read, is at or below the verified head; a change
  after the final probe is outside the start-up check. The first probe still refuses early. Like the history check, this narrows the class and does not close it: `service_revision`
  and the receipt are not authenticated (`result_sha256` is a plain hash), so an adversary who
  can write `operations` can lower a stamp or forge a receipt. Residual gap, possible later
  hardening (not built): a MAC per receipt under a key derived from `authority_integrity`,
  covering operator, key, operation id, fingerprint, `created_at`, `result_sha256` and
  `service_revision`, checked on replay reads and on the probe row.
- **F5. The sum never leaves the process.** `IntegrityState`'s `Debug` redacts it; no error, log line
  or panic carries `D` or a term; a test fails if `Debug` output contains the sum.
- **F6. Token loading.** Refuse `issued_revision > head.revision`; the decoded value must agree with
  every column; `revoke_token` and the `revoked` field are deleted; per-client live-token counters
  are rebuilt from rows (a fairness bound, not authority).
- **F7. HMAC and HKDF.** Add RFC 4231 cases 1, 2, 3, 4, 6, 7; RFC 5869 A.2 and A.3; a generic
  `hkdf_sha256_32(salt, ikm, info)` that the tests call; precomputed inner/outer states tested equal
  to `hmac_sha256`; `authority_integrity` in the all-zero and reuse refusals; distinct info strings;
  `subtle::ConstantTimeEq` for every tag comparison; the new domains in the workspace-wide
  domain-distinctness test. Sub-keys are derived as `K_x = HMAC(IKM, info_x)` (RFC 5869 §3.3, valid
  for a uniform input secret), so only the plain PRF assumption is used.

Adopted recommendations:

1. Start-up reads the head and every page inside one `REPEATABLE READ READ ONLY` transaction where
   the adapter can; the per-page revision check stays as the fallback rule.
   *Decision (R8 phase 6):* start-up uses the per-page revision check for both entity and token
   pages instead of one `REPEATABLE READ` transaction, because the token read must be bounded by
   values (the registered clients and their per-client bounds) verified from the entity rows
   first. Consequence: any commit during the paged load restarts it, and so does one between
   the last page and the final F4 probe when that probe or the chain check fails; after three
   attempts in all start-up refuses `store-moved`. This is an availability cost, not a security one: the set
   digest and the per-page revision still bind what is installed.
2. Paging stops as soon as the row count exceeds the head's `n` (refuse; do not load the rest).
3. `Replace` and `Delete` carry the expected old `row_mac`; a mismatch refuses the whole commit, so
   tampering during a run is caught at the next touch.
4. A later on-demand load recomputes a row's MAC from its fields and compares with the witness;
   tenant-scoped loading will need per-partition sums in the head.
5. The head JSON is parsed strictly (duplicate or unknown keys refuse).
