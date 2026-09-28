# Backend review results

Reviewed 2026-09-28 against the current working tree. This review owns the store and
PostgreSQL persistence changes plus the read-only probe; it does not claim cryptographic
correctness from source inspection or from mock fixtures. No production endpoint was called
by this station.

The source probe now passes every check: `python3
audit/2026-09-28/browser-remediation/backend-review-probe.py` reports no failures. The
earlier six findings were rechecked after implementation:

- Memory publication now clones the complete state and swaps it only after operation,
  snapshot, contribution, archive, history, cleanup, and journal work succeeds. The late
  expired-operation release/corrupt-contribution fixture proves the old maps remain unchanged
  on a late error (`engine/ratahq-store/src/memory.rs:523`; test near `:2630`).
- Memory archive decisions replace the complete pending archive, including the decision-time
  retention deadline and provenance/coverage metadata, matching the PostgreSQL update
  (`engine/ratahq-store/src/memory.rs:776`; test near `:2700`).
- Both adapters enforce the server-derived history cutoff on list and detail reads and echo the
  applied cutoff in the page. PostgreSQL converts all time bounds with checked `u64` to `i64`
  conversion (`engine/ratahq-store/src/memory.rs:834`,
  `engine/ratahq-store-postgres/src/lib.rs:2500`).
- Operation-history backfill is bounded by `MAX_OPERATION_HISTORY_BACKFILL_PAGE`, uses a
  complete `(created_at_unix_seconds, operation_id)` cursor, verifies stored result digests,
  and is implemented in both adapters (`engine/ratahq-store/src/lib.rs:1680`,
  `engine/ratahq-store-postgres/src/lib.rs:2430`).
- History `coverage_revision` is filled only when a live event leaves it zero; an upgrade row's
  explicit coverage boundary survives the append in both adapters.
- PostgreSQL now keeps a payload-free per-operator high-water row in additive migration 0003.
  Retention can erase every event without reusing an old cursor position. The runtime role has
  only `SELECT, INSERT, UPDATE` on this fence, mirrored in the deployment and production
  journey grant copies.

The four review passes produced this evidence.

## Contract, replay, cursor, and proof boundary

The status routes and OpenAPI entries are present. Source inspection shows exact custom proof
type/audience, EdDSA algorithm, issuer/subject identity, key id, challenge, nonce digest, and
time checks before the store's single-use consume. Status lookup binds the configured operator,
application id, key id, and exact public key. The Postgres consume remains one expiry-guarded
`DELETE ... RETURNING`, which is the correct cross-process/restart primitive.

History cursors carry scope/filter/revision state in the API envelope. Store list methods use
lookahead and the last returned position. The memory and PostgreSQL adapters now preserve
positions across full retention purge through the high-water fence.

## Publication, scope, archive, and retention

PostgreSQL operation/snapshot/contribution/archive/history/cleanup/journal work remains inside
one serializable transaction. The new PostgreSQL regression covers a filing whose stored JSON
decision is JSON `null`, an approval attempt that updates the archive and then hits a duplicate
history event, and assertions that the operation, snapshot revision, archive, and JSON-null
pending state all roll back. A successful approval then asserts the full archive, including its
new retention deadline.

The memory suite covers the same archive parity and late publication failure. History list/detail
tests cover cutoff filtering, page cutoff echo, tenant scope, stable position, and explicit
backfill coverage. PostgreSQL-only tests cover stable operation backfill pages, checked cursor
bounds, history list/detail retention, and cursor continuation after the payload table has been
fully purged.

The source probe also passes the affected-workload scope check, bounded archive/challenge
cleanup check, configurable retention check, and deployment grant check. History rows contain
typed summaries and coordinates only; no seed, assertion, token, claim payload, or evidence
payload is persisted by the store contract.

## Upgrade and compatibility review

The service source now enumerates surviving operations in bounded pages and reconstructs only
known committed business-action kinds with `sealed-state-backfill` provenance and a snapshot
coverage revision. Registration archive upgrade conflicts compare durable identity and decision
metadata before accepting an exact retry. Legacy business-history JSON without the new
provenance field deserializes as `atomic-operation`, preserving compatibility with rows written
by the original atomic path (`engine/ratahq-store/src/lib.rs:710`).

The service-owned `backfilled_history_event_compatible` helper intentionally preserves the
first publisher's provenance, coverage, and server event time while comparing identity, scope,
actor, target, result, and summary (`engine/ratahq-service/src/persistence.rs:2460-2478`). That
allows a normal atomic row to satisfy a later sealed-state backfill for the same committed
operation without rewriting the durable source boundary; the parent confirmed this is the
required restart compatibility behavior.

## Executed checks and limits

Passing source/compile evidence:

- `cargo test -p ratahq-store --lib` — 53 passed.
- `cargo test -p ratahq-store-postgres --test postgres_semantics --no-run` — test binary compiled.
- `python3 audit/2026-09-28/browser-remediation/backend-review-probe.py` — `failed: []`.
- `python3 -m py_compile audit/2026-09-28/browser-remediation/backend-review-probe.py` — passed.

The PostgreSQL semantic tests require `RATAHQ_TEST_DATABASE_URL`; it was unset for this station,
so no green claim is made for the database rollback, migration-0003/high-water, grant-readiness,
status challenge consume, or cross-process nonce tests. The parent station reports that its live
fixture migration/grants and upgrade recovery exercised the durable history/archive path; those
results still need the final native gate run after migration 0003 is applied.

Remaining real checks are:

1. Run the PostgreSQL semantic suite with the live fixture, including archive JSON-null rollback,
   high-water cursor continuation, migration checksum/readiness, and exact grants.
2. Submit two valid status proofs concurrently and after a process restart; exactly one must
   consume the challenge.
3. Complete approval, refusal, expiry, and re-filing journeys, proving original application/key
   lookup remains bound to the original public key and leaks no existence information.
4. Replay a registration after a lost response with only the wrapper timestamp changed, then with
   a semantic or authority field changed; only the first is an exact replay.
5. Query manager and affected-client history, paginate across concurrent commits, and exercise
   cursor scope/filter mismatch refusal.
