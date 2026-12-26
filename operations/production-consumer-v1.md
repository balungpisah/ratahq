# Production Consumer Path v1 operations and release boundary

Status: local release-candidate runbook. This document is not production-admission evidence.
Every command below is an operator action; values are examples or references, never live
credentials.

## Runtime contract

The process accepts exactly two bootstrap environment variables:

- `RATAHQ_CONFIG_PATH` is an absolute path to a bounded UTF-8 JSON document with
  `config_version: 1`.
- `RATAHQ_DATABASE_URL` is a secret PostgreSQL URL. It has no default, must select TLS in a
  real deployment, and must not appear in the JSON, logs, image, ConfigMap, command line, or
  incident record.

One optional tuning variable, `RATAHQ_CLOCK_STEP_TOLERANCE_MILLIS`, exists for evidence runs
only (see "Time health"). It carries no secret and no authority; a production deployment leaves
it unset.

The version 1 JSON requires `listen_address`, HTTPS `public_issuer`, non-empty
`public_audience`, governed `operator_id`, stable `instance_id`, `custody_bundle`,
`genesis_plan`, `management_bootstrap`, `max_request_bytes`, and
`shutdown_grace_seconds`. The v1 config carries no human-authentication surface:
there is no assurance catalog, authentication-fact age, or provider route list —
workload EdDSA assertions and `rt1_` bearer tokens are the only authentication
contract. Each file reference is an absolute path plus a lowercase SHA-256
digest. `genesis_plan` also carries the canonical, bounded `AttemptId` string. The custody bundle contains
`state_binding` (the Ed25519 seed that signs the authority head), the
`history_cursor_secret` that MACs consumer history cursors, the mandatory
`authority_integrity` secret that keys the authority-row MACs and the head tag (without it
startup refuses as `integrity-secret`; changing it makes stored rows unverifiable), and the
separate handle-derivation key defined by the owning service. A bundle with
any other member is refused, and the refusal never shows a value. `ratahq-api init` writes seven distinct
secrets: those four, the evidence attestation secret, one tenant continuity-governor seed and
the evidence master secret. Configured contextual evidence also requires its attestation secret and
tenant governor signing seeds. The optional `provider_client_secrets` list holds the client secrets
that sign-in providers issued (see "Provider client secrets"). The management bootstrap file contains the initial
management-client authority and between one and 256 exact approved consumer onboarding packages. Each
package seals its tenant/application templates, client registration and grant, activation
references, and credential timing; the HTTP caller selects only the approved application
identifier. Contribution records are namespaced by
(tenant, application), so each pair admits exactly one registered client — a later
registration on an occupied pair is refused as `client_registration_conflict`. The retention policy has positive idempotency age/future-skew bounds, a replay horizon covering their
sum, and positive per-client bounds; a policy that still names the retired
`max_tokens` or `max_assertion_replays` is refused. Those protected
files are mounted read-only and are never stored in this repository.

`public_issuer` is one validated HTTPS origin: a validated host with an optional nonzero port
and optional trailing slash. User-info, path, query, and fragment components refuse during
configuration loading, before a PostgreSQL connection or any genesis/bootstrap mutation.

The example at `deploy/config/production-consumer-v1.json.example` is deliberately unusable
as production identity. Startup must fail for missing, duplicate, unknown, malformed,
oversized, relative-path, digest-mismatched or unsupported-version input. It must also fail if
the database URL is absent. No secret value may be logged; diagnostics identify the field or
reference, not its contents.

Operational bounds are part of the admission contract. `max_request_bytes` is positive and
at most 1 MiB; `shutdown_grace_seconds` is 1 through 120. The API applies the repository's
smaller per-field and per-collection bounds after the transport limit.

## Trusted identity provisioning

Workload registration and authentication do not create people, establish identity continuity,
or supply human disclosure consent. Before submitting a claim or registering a presentation
grant, an operator provisions the application's membership through the service-owned identity
register. Consumers use the returned application-scoped, 32-character lowercase hexadecimal
handle as `subject`; they do not supply a canonical person identifier.

After database preparation and least-privilege grants, with the serving process stopped,
use the same runtime configuration and custody that will serve the database:

```sh
ratahq-api seed --file /protected/path/memberships.json
```

The bounded JSON document accepts `memberships` and an optional `continuity_roster`:

```json
{
  "memberships": [{
    "application": "application-example",
    "tenant": "tenant-example",
    "subject": "person-example",
    "participation_epoch": "participation-example-v1",
    "account_user": "account-example"
  }]
}
```

`seed` checks runtime database privileges, establishes or restores the configured service,
and prints a receipt containing the application, subject, tenant, membership and handle for
each declaration. A subject who is already a person but has no membership in the declared
application is refused with `identity-provisioning-refused`, and nothing from the file is stored:
`seed` creates people and repeats earlier declarations, and never adds an existing person to a
further application or brings back someone who left. Repeating a membership declaration returns
the same handle. `seed` does not install workload authority; normal `serve` startup installs the
configured management bootstrap.

First-binding invitations go to the application, never to the operator (owner decision 1):
the application's workload calls `POST /api/v1/memberships/{handle}/invitations` and delivers the
once-shown secret to the person, who redeems it at `https://$SUBJECT_HOST/me` with a fresh sign-in.
Release builds of `seed` print no invitations and `ratahq-api membership invite` refuses; both
work only in a `dev-identity` development build (`cargo build -p ratahq-api --features
dev-identity`), for local work with the dev-only `ratahq-test-idp`. The API process makes the code
exchange and the key refresh itself: it needs direct HTTPS egress to each route's public token
endpoint and, when the route has one, its `jwks_uri`, which may be on another host (no proxy is
used, so the address check sees the real destination). The subject-session key is HKDF-derived
from `history_cursor_secret`; rotating that secret signs every person out, invalidates history
cursors and ends the open codes of a [return](#return-of-an-account). Set `RATAHQ_API_TRUSTED_PROXY` to the edge (for example `caddy`) so per-client sign-in
limits key on the real client address.

Set `RATAHQ_API_SUBJECT_ORIGIN` to the https address of the person's page (compose derives
`https://$SUBJECT_HOST`). Passkeys belong to that host name, so keep it stable: passkeys made for one
host do not work on another. Without the setting no passkey can be added or used. The service logs
`passkey-counter-went-back` with the application when a passkey's use counter goes backwards; that
use was refused, and the refusal is recorded. A production build permits one replacement after
completed recovery. An account that never had a passkey cannot add its first by sign-in. Once
passkeys are stored, an image without passkey support refuses to start on that data.
After a replacement passkey has been added, even an image that supports passkeys but
predates recovery replacements refuses to start on that data. Do not roll back past
the release that introduced replacement passkeys.

An optional continuity roster declares `tenant_id`, an advancing `roster_version`, and
`entries` containing `application`, `subject`, `control_group_id`, and `disposition`.
Every entry must refer to a membership declaration in the same file **under the roster's
`tenant_id`** — a same-application, same-subject membership belonging to another tenant is
refused — and the CLI resolves each entry's handle from this run's receipts.
The operation is **not atomic**: membership commits can precede a roster refusal. Inspect
the result before retrying; an already-published roster version cannot be reused.

This is a trusted operator CLI, not an identity-provisioning or evidence-ingestion HTTP API.
Seed documents are bounded to 1 MiB and reject unknown fields. Do not generate new custody
for an existing database. Configure governed evidence catalogs with the provisioned signer
handles before serving derivation requests; absent catalogs refuse rather than echo policy
configuration. Reliability computation is separate from the served trust opinions.

Identity linkage alone never expands a projection. A request that selects another
application's records is refused until sharing is published.

## Trusted offline commands

Beyond `seed`, the `ratahq-api` binary carries offline subcommands for custody-gated
operations that must never enter HTTP. Each uses the same runtime configuration and custody
files as `serve`, reads one bounded (≤ 1 MiB) JSON file that rejects unknown fields (except
`operator-access renew`, which reads none), prints
a JSON receipt to stdout, and exits nonzero with detail on stderr for any refusal. None is
an ingestion API. Stop the serving process before a command that writes. The serving process,
`seed` and every command that writes hold one PostgreSQL session lock per operator, so a second
one refuses with "another ratahq-api process is running on this database; stop it first" and
changes nothing. Stop the service for `evidence retention` too. Opening the ledger can finish
a pending erasure, so this command also holds the lock and settles the removals list.
It requires completed genesis and refuses an empty database without creating a list or
initializing the database.
A starting service waits
up to 30 seconds for the process it replaces. If a running service loses the lock's session, for
example in a database restart, it takes the lock again; if another process took it first, the
service stops (`process-lock-taken`). The lock uses one more database connection and needs a
direct session: do not put a transaction-mode connection pooler before the database.

`seed` and every command that writes first apply what the database lacks from the removals list,
as a start of the service does, and refuse where a start would refuse (see "The removals list").
After a restore, put the newest list in place before the first command, not only before the first
start.

```sh
ratahq-api evidence admit --file bundle.json        # admit a signed evidence bundle
ratahq-api evidence transition --file x.json        # signed lifecycle/erasure transitions
ratahq-api evidence retention --file query.json     # one record's retention disposition
ratahq-api grouping sign --file content.json        # governor-sign a grouping content
ratahq-api roster publish --file roster.json        # publish a continuity roster
ratahq-api membership transition --file x.json      # apply one membership transition
ratahq-api removals init                            # create the removals list, once
ratahq-api operator-access renew                    # renew the operator's own access
```

`evidence admit` takes `{"tenant_id", "records": [...]}` where each record carries
`signature_hex`, `provenance`, `authority`, `protected_references`, `retention`, and a
typed `record` (`{"kind": "event", "wire": {...}}`); it admits through the durable ledger
with the configured attestation secret, so signature, provenance, tenant, and field-class
checks all apply. `evidence transition` takes `{"tenant_id", "transitions": [...]}` with
`signature_hex`, `provenance`, and a signed lifecycle `wire` — the path used for erasure and
every other transition kind. `evidence retention` takes `{"tenant_id", "record"}` where
`record` is a record reference (`{"kind": "event", "id": "..."}`) and prints its
disposition.

`grouping sign` takes a bare `RoomInfluenceGroupingContent` (tenant, application, room,
projection epoch, freeze time, entries) whose shape matches served admission. It signs under
the tenant's custody governor seed and prints the complete grouping wire object — submit
that output verbatim as the **`grouping`** field of the
`POST /api/v1/passport/room-moderation-projection` request body. Signing is
governed-room-only: a grouping for any (application, room) not declared in the governed
catalog refuses — including every grouping under a catalog with no rooms.

`roster publish` takes the same `continuity_roster` document `seed` accepts
(`tenant_id`, `roster_version`, `entries`), resolves each `(application, subject)` entry
through the live identity register, refuses any entry whose membership belongs to another
tenant, signs under the tenant's governor seed, and publishes. A non-advancing version is
refused.

`membership transition` takes `{"actor", "transition", "reason_class"}` plus exactly one addressing
shape — `{"membership": "..."}` directly, or `{"application": "...", "subject": "..."}`
resolved through the pair reservation — and applies the transition through the ordinary
commit path. `actor` is the client id of whoever decided it: the operator's own client or an
identity adjudicator; any other is refused. The command cannot check who runs it, so name the
person who really decided: whoever ends a membership may not approve the return of its
person's account. History shows the name that was given here, which is a claim and no proof;
whoever can run commands on this host already controls the service. Address the membership directly once it is terminal. `leave` and `close-termination` are refused: departure is the subject's own act and
needs that subject's capability, which the operator channel cannot hold
(`docs/plans/end-person-authentication.md`, decision 2).

## Governed computations

The reliability route derives from the tenant's durable, admitted evidence ledger;
the room-moderation route computes bounded participant influence from admitted prior
snapshots and a governor-signed grouping. Neither returns a policy configuration
as a substitute for a computation.

Declarations must cover the durable assessment commitments and bind every qualifying
resolution: active in the same application, occurred strictly before the calculation
cutoff, and ingested at or before that cutoff. Clearing later-binding digests cannot
make a durably resolved assessment unresolved. More than one qualifying resolution
for an assessment refuses derivation; resolve the ambiguity through the trusted
evidence lifecycle rather than selecting the favorable resolution.

Admitted arithmetic that cannot produce encodable capped weights or a certified
posterior returns a valid snapshot with `arithmetic-unavailable` abstention. When
weights are unavailable, effective counts are zero while authenticated raw counts
remain visible. An unavailable Wilson diagnostic uses the conservative lower bound
zero without weakening the separately certified posterior.

Produce the governor-signed grouping with the offline
`ratahq-api grouping sign --file content.json` command above; its stdout is the request
body's `grouping` field value.

Catalog digests bind canonical serialized content. In particular, integral rational
values serialize as `"1"` and `"0"`, not `"1/1"` and `"0/1"`. Mapping admission still
requires distinct proposer and approver identities and refuses reliability transfer.
Missing or inadmissible requested vocabulary packs or mapping sets return
`context-catalog-refused`; a runtime without both evidence custody and a catalog
returns `contextual-evidence-unconfigured`.

Pass the exact reliability snapshot into the room request. Its calculation epoch
must precede the projection epoch, and its calculation cutoff must not exceed the
weights-freeze time. Weights must freeze before voting opens. Fresh snapshots cannot
be retroactively used for an earlier freeze.
All supplied snapshots replay against one authenticated tenant evidence/roster cut,
bounded by opening and closing manifest checks. A concurrent evidence change refuses
the projection rather than mixing cuts.

The executable smoke uses real HTTP processes, trusted membership/roster provisioning,
and separate migration-owner and least-privilege runtime roles:

```sh
python3 scripts/derivation_smoke.py \
  --binary engine/target/debug/ratahq-api \
  --consumer-binary engine/target/debug/ratahq-consumer \
  --database-url "$DISPOSABLE_RUNTIME_DATABASE_URL" \
  --migration-url "$DISPOSABLE_MIGRATION_DATABASE_URL" \
  --foreign-sources 8
```

Both binaries must already be built (`cargo build --locked -p ratahq-api -p
ratahq-consumer-client`); without `--binary` the script attempts that build
itself. `--migration-url` defaults to `--database-url` when omitted, and
`--foreign-sources` selects 1–8 additional applications. Each holds its own account, because
`seed` never puts one person in two applications, and the smoke checks that none of their
records can be read through the first application. Use an **empty disposable PostgreSQL database**,
never a deployed database. The smoke migrates and seeds it, verifies
unconfigured and empty-ledger refusals, computes room influence, and checks
forged declarations, foreign tenants, unauthorized signers, and
unprovisioned memberships. Its generated credentials and processes are
temporary; run it and record the result — this document does not claim it
has already passed.

## Authority storage and upgrades

The authority is stored as rows: `authority_entities` (identity, tenancy, client-authority and
owner-grant entities) and `authority_tokens`, plus one signed head of format 11 in
`service_snapshots.snapshot_bytes`. Each commit writes its changed rows, the head and the
operation in one serializable transaction under the revision fence. The head is at most
4,096 bytes: the store refuses a larger head before writing, and the column has a CHECK with the
same bound. The schema is one baseline migration, `0001_schema.sql`. Each operation receipt is
stamped with the revision of the commit that wrote it. `history-revision` and
`operation-revision` refuse a rollback of the head and its rows that left newer history or
receipts untouched (a partial restore, or tampering that does not rewrite those tables). They
do not stop an attacker who can write `operations` or `business_history`. Every row of both tables carries a MAC, checked when the row
is read to answer a request or a replay: a wrong one refuses (`receipt-mac`, `history-mac`). A
receipt's revision stamp is outside its MAC, so such an attacker can still lower a stamp.
Authority commits journal nothing: the `journal` table holds only the tenant evidence streams.

Startup verifies, in order, before it serves anything: the `authority_integrity` secret is
configured; the start probe; the head (format, operator, signature, revision equal to the
store's); the entity rows, read in pages up to the verified count (`set-count`); once they
are read and before any is verified, no business history and no operation receipt above the
head revision in the first probe; then the entity rows verify (shape, schema, MAC, written
revision, order) with the set count and digest; the tokens, read in pages after the entity rows
verify, each page at the verified head's revision (a page at another revision restarts the
load, at most three attempts in all), each token naming a registered client within its
per-client bound; then the contribution chain head and, as the last read, the start probe
again, against the head revision. If one of these last checks fails, start-up re-reads the
head: a moved head restarts the load within the same three attempts, an unmoved one refuses.
Every receipt or history row present when that final probe runs, which is after the last page
read, is at or below the verified head; a change after the final probe is outside the start-up
check. Any failure installs nothing and names its
check (for example `head-format`, `head-signature`, `head-revision`, `row-mac`, `set-count`,
`set-digest`, `history-revision`, `operation-revision`, `token-count`, `store-moved`). Without a head, any authority row, contribution record, operation
receipt or business-history row refuses the start; the deciding probe is read after the
emptiness reads, and a head that appears on the re-read is loaded instead.

Bounds that remain are fairness and request bounds:

- live tokens per client (`max_live_tokens_per_client`, default and `init` value 1,024) and
  live assertion-replay entries per client (`max_live_assertions_per_client`, default and
  `init` value 512); a full client receives 429 `access-token-capacity-exhausted` or
  `assertion-replay-capacity-exhausted`;
- at most 64 live owner-presentation grants per membership in one application; a further grant
  is refused as `owner-presentation-capacity` before mutation and never evicts a live grant.

The global token cap (`max_tokens`), the global replay guard (`max_assertion_replays`), the
retired-adjudicator-key ceiling and the owner-grant byte budgets are gone; a retention policy
that still names either retired field is refused. The API admits at most 64 requests (32 reads and 32 writes), with a separate
16-page Passport limit.

The baseline schema is a **clean cut**. A database made by an earlier build does not start: its
applied migrations differ from the binary's, so both `ratahq-api migrate` and startup refuse. The
answer is re-initialisation, and no migration or compatibility decoder exists. Re-initialise:
retire the old database (keep its final backup as the record), regenerate bootstrap with
`ratahq-api init`, start against an empty database and re-onboard consumers.
Startup time and memory now grow with the number of rows; measure them before admitting growth.

The sealed evidence-state manifest is `ratahq-evidence-state-manifest/3`: its
coordinates are tenant-scoped (`tenant_evidence_revision`, record/transition/
delivery counts, and the tenant state digest), replacing version /2's
store-global `journal_high_water`. Manifests sealed under /2 are refused as
malformed rather than re-interpreted, so an upgrade across this cutover cannot
reuse old sealed manifests — operators must re-derive them from current durable
evidence after the new version seals its first state.

The 2026-09-28 composite measurements in
[`snapshot-capacity.md`](../audit/2026-09-28/system-sweep/snapshot-capacity.md) describe the
retired composite snapshot and do not apply to authority rows.

For an isolated full HTTP/PostgreSQL regression run, build `ratahq-api` in release
mode and run `scripts/production-consumer/benchmark-concurrency.py --candidate
/absolute/path/to/ratahq-api --output /path/to/results.json --repetitions 2`.
The harness creates synthetic credentials and disposable databases, checks reads,
writes and mixed traffic, and holds 520 incomplete writers to prove admission shedding
and reserved read capacity. Every trial checks exact replay, conflicting retry,
pagination totals, the single format-11 head within 4,096 bytes and the same outcomes after a graceful API
restart with the previously issued token. This loopback run measures local regression
behavior; deployed TLS, proxy behavior, container limits and host SLOs need their own
observations.

## Database preparation and least privilege

Use separate migration and runtime roles. The migration role owns the deployment schema; the
runtime role receives only schema usage, required DML and named invoker-function execution. Never grant either role superuser,
`CREATEDB`, `CREATEROLE`, replication, or bypass-RLS privileges. The migration role must not be
the cluster's bootstrap superuser: PostgreSQL cannot later demote that role.

1. Create an empty deployment database/schema and the two login roles through the platform's
   governed database workflow.
2. Set only `RATAHQ_DATABASE_URL` to the migration-role URL in an isolated operator
   environment and run `ratahq-api --migrate-only`. Migration mode must not read or mount
   `RATAHQ_CONFIG_PATH`, custody, genesis, or bootstrap inputs. It runs every embedded SQLx
   migration transactionally and exits zero without opening a listener. A nonzero result stops
   the release.
3. As the schema owner, adapt and execute `deploy/sql/least-privilege.sql.example` with
   explicit `ratahq_schema`, `ratahq_runtime_role`, and `ratahq_migration_role` psql
   variables. Review the resolved statements before execution. It also revokes PUBLIC
   `CONNECT`/`TEMPORARY` on the connected database and grants the runtime role `CONNECT`;
   revoke PUBLIC `CONNECT` on `postgres` and `template1` on the host as well.
4. Replace `RATAHQ_DATABASE_URL` with the runtime-role URL. Normal startup verifies
   migration compatibility, writable-primary posture, and the exact supported-path table and
   function privileges in a rolled-back metadata transaction, but cannot create or alter schema objects.
   The runtime role has `SELECT` only on `_sqlx_migrations`; migration-ledger mutation is
   explicitly revoked. Prove this by denying `CREATE` on the schema and starting the candidate
   before admission.

The exact readiness/privilege verification runs immediately after the migration-free runtime
connection and before service restore, genesis, or bootstrap publication, over both the serving
pool and the writer pool. It is not repeated while serving: the once-per-second readiness probe
is one round trip per pool proving it still reaches a writable primary (not in recovery, not
read-only by default), so `ratahq_readiness{component="database"}` means reachable writable
primary. Privilege or migration drift after startup is caught at the next restart. It also refuses column-level grants of forbidden privileges (and
PostgreSQL 17 `MAINTAIN`), database-level `CREATE`, ownership of any object,
membership in any other role (reachable through `SET ROLE` even when NOINHERIT), and EXECUTE on
any function beyond the two named invoker functions, including any SECURITY DEFINER function.
An owner, superuser, or otherwise overprivileged runtime login refuses startup and must leave
the configured operator's durable state absent.
Serving sessions run with `statement_timeout=15s`, `lock_timeout=2s` and
`idle_in_transaction_session_timeout=10s`; a timeout (SQLSTATE 57014, 55P03 or 25P03) is not
retried and fails the operation closed. The runtime keeps two pools built from the same URL and
session bounds: a 16-connection serving pool for reads and a 3-connection writer pool for
write transactions, mutation pre-read probes, snapshot/receipt readback, and public registration
status writes. Saturated Passport reads cannot consume writer connections. Writer-side users
still compete: supersession can issue four independent probes, so the three-connection pool
may need a second round trip, bounded by the 5-second acquire timeout.

A write that fails where the adapter can prove `COMMIT` was never sent (connection acquisition,
`BEGIN`, a statement or session timeout inside the transaction, or exhausted serialization
retries), or whose absence exact readback proves, leaves the instance ready: the staged state
was never installed, so live memory is the pre-command durable state. The caller receives 503
`dependency-unavailable` with `Retry-After: 1` and should retry the identical request under the
same `Idempotency-Key`. Only a failure while awaiting `COMMIT` that readback cannot settle, a
divergent durable state, or cancellation of an in-flight commit poisons the instance.

Named residual OPERATIONS-RETENTION-UNBATCHED: each atomic write prunes the operator's expired
operations with one unbounded, indexed `DELETE` inside the write transaction. After a long idle
period following a burst, that DELETE could exceed `statement_timeout` and refuse every write
for the operator until the backlog is removed out of band. A bounded per-write prune is not a
drop-in fix: the adapter's idempotency-key lookup and operation-id uniqueness see rows
regardless of age, so lagging deletion would diverge from the in-memory reference contract. Measure the backlog
bound before relying on this path at volume.

Immutable contribution rows remain SELECT/INSERT-only. The current projection pointer permits
UPDATE but not DELETE; partitions permit SELECT/INSERT; exact temporal counts and eligible-page
memberships permit SELECT/INSERT/UPDATE/DELETE. Grant EXECUTE on the two invoker functions named
in the privilege example, with PUBLIC execution revoked. Their updates are inseparable from
the fenced ledger append, authority rows and head, and durable operation publication.

Do not let multiple replicas race first genesis. The supplied manifest starts one replica
with `Recreate`; change that only after process-level concurrency and deployment evidence
supports it.

Ordinary reads clone the last acknowledged, installed authority publication without acquiring
the writer's service mutex. Startup publishes verified restored state or empty pre-genesis
authority; writes publish only after installation and revision/checkpoint updates. Prepare and
finalize independently load publications and sample trusted time; finalize reauthorizes before
releasing fetched successes or failures. Publication loading holds a short standard `RwLock`
only to clone an `Arc` or register/capture a local commit generation; a waiting Passport read
also uses a short settlement `Mutex`, and derivation-cache synchronization remains. These
reads are free of the writer mutex, not synchronization-free.

For Passport reads, counts and page data share one database snapshot, which may precede an
overlapping local lifecycle write. Its revision must satisfy
`prepared_revision <= fetched_revision <= current_revision`. A snapshot already covered by
committed authority proceeds immediately. A snapshot whose revision is exactly this
instance's in-flight commit target (committed in the store, not yet acknowledged and
published) waits for that commit generation to publish or settle, without refetching, and
then reauthorizes against the latest authority with freshly sampled trusted time; revocation,
expiry and poison observed then still refuse. A generation that ends unpublished refuses the
snapshot. Any other store snapshot newer than the latest local publication (an external
writer, an unexplained revision) refuses instead of serving under stale authority.
Dispute-state and operation-receipt reads fetch one row and carry no snapshot revision, so
they have no such check: the row may precede or follow an overlapping local write. This is not
automatic multi-replica state synchronization; a stale instance must restore current state
before serving again.

Token exchange runs a read-only assertion pre-check under the service mutex before staging the
exchange, so a forged or replayed assertion is refused (`invalid-client`) without sealing
service state; the staged exchange repeats every check. An assertion `iat` up to 30 seconds
ahead of the service clock is tolerated for ordinary client-clock skew; `exp` remains strict
and the assertion lifetime is still bounded in both directions. At most 16 exchanges are admitted at
once; excess exchanges receive 429 `access-token-capacity-exhausted` and should back off. A bad
assertion is refused before it takes one of those places or waits for the service lock.

The listener owns at most 1,024 connection tasks, including sockets still sending headers.
Excess sockets are closed before spawning work; this transport refusal has no HTTP response.
Completed tasks are reaped, connection-task panics stop serving, and forced shutdown aborts
owned connections rather than detaching them. The listener closes a connection that does not
deliver a complete request head within 10 seconds. HTTP keep-alive is enabled.
The same timer closes idle connections between requests. Set the proxy's upstream idle
timeout below 10 seconds so it retires pooled connections before the service closes them.
Reusing a closing connection for a non-replayable POST can cause a 502 response.
The body of a request must arrive within 15 seconds; a body still arriving then is refused as 503
`dependency-unavailable` (too slow, not malformed, so retryable). A request takes none of the
request places below until its body is complete. Until then it holds a place for its body, counted
with the memory reserved for it: its `Content-Length`, or the route's body limit without one.

| Bodies being received | At once | Body limit |
|---|---|---|
| Routes that need an access token, all clients | 256 bodies, 64 MiB; one client at most 64 bodies, 16 MiB | `max_request_bytes`, at most 1 MiB |
| Token exchange | 128 | 16 KiB |
| Registration status | 128 | 32 KiB |
| End-person routes (`/api/v1/subject/`) | 128 | 64 KiB |

An access token is checked before its request's body is received, so an unknown or expired token is
refused as 401 whatever the body holds. The four groups do not share places: when one is full, only
its own further requests are refused, with 503 `dependency-unavailable` and `Retry-After`. No single
client can fill the clients' group, but four clients that each use their whole share can fill it
together: then every client's requests with a body are refused until places are free, while requests
without a body are still served. These
limits bound what the process holds; a deployment reachable from the internet also needs a limit
per client address in front of it. The supplied Caddyfile closes a body that is still arriving after
30 seconds.

Once its body is complete, each `/api/v1` request is bounded to 120
seconds (longer than the slowest healthy write: a 30-second service-lock wait plus a 60-second
owned commit). Reads do not wait on the writer mutex; Passport may wait up to 30 seconds for a
bounded page slot and, when its snapshot came from the local in-flight commit, for that
commit's publication or terminal supervision within the same request bound. At most 64 requests run at once,
partitioned into 32 GET/HEAD requests and 32 other requests. Exhausting either the global or class capacity returns 503
`dependency-unavailable` without queueing. This reserves read capacity during write overload
and write capacity during read overload; it is not per-tenant fairness. At most 16 reads and
16 writes are on end-person routes, whose session is checked only in the database. A further
end-person request is refused with the same 503.

Two kinds of read take turns, because their work is bounded more tightly than the request places:

| Read | Turns, all clients | Turns, one client | Longest wait for a turn |
|---|---|---|---|
| Passport projection | 16 | 12 | 30 seconds, then 503 with `Retry-After` |
| Trust opinion, reliability derivation, room projection (together) | 8 | 6 | the 120-second request bound, then 503 |

A request is checked before it waits, so one that is not authorized or malformed is refused at once.
While it waits it holds no request place, so waiting reads do not keep other requests out. When its
turn comes it first waits for one of the 32 read places, then it is checked and prepared again, so a
token or membership that ended meanwhile no longer counts. The limit in the table covers only the
wait for the turn. The wait for a read place has no limit of its own, and the read holds its turn
meanwhile; both waits count towards the request's 120 seconds, after which it is refused with 503.

At most 128 reads wait at once, with 8 MiB of bodies, and at most 32 reads and 2 MiB of one client;
a further one is refused as 503 at once. The limit counts body bytes. Decoded requests can be larger:
1 MiB room projections made of one-character strings took 13 times their body when measured, and 20
times is the calculated bound for such lists. Calculated with 20 times, reads fit into the 1 GiB that
the development deployment gives the API:

| Memory | Calculation | MiB |
|---|---|---|
| Waiting reads | 8 MiB x 20 | 160 |
| Running trust reads, two copies of each request | 8 x 1 MiB x 20 x 2 | 320 |
| Requests being checked, two copies, on two processor threads | 2 x 1 MiB x 20 x 2 | 80 |
| Passport pages | 16 x 8 MiB | 128 |
| Bodies being received | 64 MiB + 14 MiB | 78 |
| Process without load, measured | | 33 |
| Left for evidence and trust graphs | 1,024 - 799 | 225 |

A trust graph build took about 1.5 GB for 2,000,000 evidence items, so about 750 bytes for one. The
225 MiB therefore hold about 300,000 items, counted over the areas in the cache and the two builds
that can run at once. Nothing in the service limits that number. A deployment with more evidence, or
with more processor threads, needs more memory; two builds at the measured size need about 3 GB, for
which the Kubernetes example gives 4 GiB. The table does not count the decoded bodies of writes or
the opened evidence of a tenant, which were not measured.

Two clients can hold all turns of a kind together, and four can take all waiting places together. The
two trust computation slots are shared by the 8 trust turns.
Probes (`/healthz`, `/readyz`, `/metrics`) bypass request admission but share the connection cap.

A mutation remains request-owned while waiting for the single service lock. After acquiring
ownership, a bounded supervisor owns the operation and resamples trusted time before execution.
A disconnected or timed-out caller no longer cancels that operation: its admission permits
(and token-exchange permit, where applicable) remain held until it settles. The supervisor
allows at most 60 seconds for the owned operation, independently of caller response patience.
An actual mutation deadline or task panic fails closed, withdraws readiness and triggers restart;
a cancelled unresolved durable commit remains poisoned. Resolve any lost response through the
same scoped idempotency key and operation receipt, never by assuming rollback.

Readiness samples one atomic persistence lifecycle (`Ready`, `Committing`, `Poisoned`), so a
successful commit cannot produce a false terminal-poison observation across separate flags.
During `Committing`, ordinary reads serve the last durable publication, never staged state;
only a Passport snapshot of the exact in-flight target waits for its publication.
Poisoned persistence and failed/closed mutation supervision still refuse reads, and wake any
such waiting read. Writes and
token exchanges retain serialized owned execution. The single authoritative writer,
serializable database transactions, revision fencing, atomic receipt publication and final
read reauthorization remain unchanged.

Before applying the supplied Kubernetes objects, the operator must create `ratahq-config`
with key `production-consumer-v1.json`, `ratahq-genesis-plan` with key
`genesis-plan.json`, `ratahq-custody` with keys `custody-bundle.json` and
`management-bootstrap.json`, and `ratahq-database` with distinct `migration-url` and
`runtime-url` keys. The manifest claims a volume `ratahq-removals` for the removals list; copy the
list off that volume often (see "The removals list"). These are governed prerequisites, not repository defaults. Apply and
observe the `ratahq-migrate` Job to successful completion before creating the Deployment.

## Genesis and first startup

1. Obtain governed custody and management-bootstrap artifacts outside the repository. Internal
   custodians are permitted under the production AI admission policy. Verify owner, purpose,
   validity window, filesystem owner/mode, and recorded SHA-256 values. A readable mounted file
   alone does not establish custody readiness or production approval.
2. Generate the repository-defined genesis plan from the intended empty deployment state.
   Record its immutable digest and positive attempt in config. `LocalGenesisApproval` is
   deterministically fixed from that plan and attempt; do not create a separate approval
   file or bypass token.
3. Run the migration-only step, then start `ratahq-api` with the runtime role. Startup
   must either atomically publish/recover durable genesis and verified authority rows, or exit
   with a typed refusal. Never repair startup by editing PostgreSQL rows.
4. Confirm `/healthz` reports only process liveness. Confirm `/readyz` remains non-success
   until config/custody digests validate, PostgreSQL is reachable and migration-compatible,
   genesis is published, and complete service state is restored. Only readiness belongs in
   load-balancer admission.
5. Run the process consumer journey and a stop/start rehearsal against the deployment
   database. Preserve its request IDs, typed results, image digest, config digest, migration
   set, and deployment events as evidence. Do not record assertions, access tokens, private
   keys, bootstrap content, or database URLs.

## Steady-state operation

Monitor liveness and readiness separately, PostgreSQL connectivity and saturation, request
size refusals, authentication refusals, authorization refusals, stale-authority refusals,
cross-tenant refusals, idempotent replay hits, conflicting replay refusals, shutdown duration,
restart recovery, and migration compatibility. Alerts must be
bounded and redact authorization headers, client assertions, database URLs, request bodies,
custody material, and bootstrap content.

### Exported signals

The process emits exactly two telemetry channels; neither carries a header, body, path value,
token, custody value or database URL, and the gate
`scripts/production-consumer/check-observability.sh` refuses a build that would.

- **Structured logs** on standard error, one JSON object per line with `ts`, `level`, `event`
  and a closed field set. Lifecycle events: `startup-begin`, `startup-database-verified`,
  `startup-service-restored`, `startup-genesis-settled`, `startup-removals-settled`,
  `startup-removals-disabled-for-development`,
  `startup-management-bootstrap-settled`, `listening` (with `startup_ms`),
  `database-health-changed`, `service-poisoned`, `mutation-task-failed`,
  `mutation-task-unsettled`, `mutation-deadline-expired`, `clock-stepped`, `backend-failure`,
  `process-lock-changed` (with `held`),
  `database-close-timed-out` (with `timeout_ms`), `provider-key-refresh` (with `outcome`,
  `application`, `route`, and the `reason` of a failure or the new `key_set_version`),
  `provider-client-secret-missing` and `provider-client-secret-refused` (with `application`
  and `route`),
  `shutdown-begin` (with `reason`), `shutdown-complete` (with `shutdown_ms` and `outcome`), and
  `process-refused`. Every consumer request logs one `http-request` event carrying
  `request_id`, `method`, the matched `route` template, `status`, the typed problem `code` when
  refused, and `duration_ms`. Ship these lines as-is; do not parse or enrich them at the edge.
- **`GET /metrics`** on the process listener in Prometheus text format. It is never published by
  the edge; scrape it from the deployment network only (`deploy/observability/prometheus.yaml.example`).
  Exported series: `ratahq_build_info`, `ratahq_process_start_time_seconds`,
  `ratahq_readiness{component="accepting|database|service|clock"}`,
  `ratahq_clock_drift_seconds`, `ratahq_clock_steps_total{direction}`,
  `ratahq_access_remaining_seconds{role="operator|adjudicator"}` (see
  [When access is about to end](#when-access-is-about-to-end)),
  `ratahq_http_requests_total{route,method,status}`, `ratahq_http_problems_total{code}` over the
  closed consumer problem vocabulary, the `ratahq_http_request_duration_seconds` histogram
  by route, `ratahq_work_duration_seconds{phase="service_lock_wait|mutation"}`,
  `ratahq_provider_key_refresh_total{outcome="changed|unchanged|failed"}` and
  `ratahq_provider_key_routes{state="failing|expired"}`,
  `ratahq_identity_returns{state="notice-due|waiting|ready|expired"}`,
  `ratahq_identity_returns_overruling_new` (approved within the last hour),
  `ratahq_identity_return_notice_due_age_seconds` (of the one that waits longest) and
  `ratahq_identity_return_objections_refused_total` (see
  [Return of an account](#return-of-an-account)).
  Work duration distinguishes lock contention from execution, including timeout observations;
  it does not separate synchronous staging from database time. Buckets extend through 60 seconds.
  Unregistered codes collapse into one `unregistered` label so a caller cannot grow cardinality.
  Use these measurements before tuning capacity or moving computation; boundedness and isolation
  improvements alone are not evidence of increased throughput.

`deploy/observability/alerts.yaml` holds the alert rules bound to those series: target down,
readiness withdrawn, database unhealthy, a restart, a restart loop,
authentication/authorization/stale-authority refusal surges, idempotency conflicts, capacity
exhaustion, oversized requests, dependency failures, 5xx responses, p99 latency, access that is about
to end, sign-in provider keys that cannot be refreshed or ran out, and account returns that need an
adjudicator. Load them
unchanged; extend them only with rules over exported series.

### Sign-in provider keys

The service refreshes the signing keys of every active provider route registered with a
`jwks_uri`, from that address only: hourly, five minutes after a failure, and at a sign-in whose
token names a key the route does not hold (at most once a minute per route). A changed set is
journalled as a new key-set version. A key the administrator dropped stays dropped: each refresh
leaves it out, and the first time it does is journalled. Its id is refused with it until the
administrator sets a key with that id. After setting keys, check `dropped_key_ids` in the answer: a
key left out by mistake is listed there, and setting it again brings it back. The last confirmation is journalled at most once a day.

- `RataHQSignInProviderKeyRefreshFailing`: find the route in the `provider-key-refresh` events. The
  `reason` is `address-refused` (the address may not be contacted), `provider-unreachable`,
  `answer-refused` (not a `200` answer of at most 64 KiB), `keys-unusable`, `only-dropped-keys` (the
  provider publishes nothing but keys the administrator dropped, or other keys under their ids, so
  its tokens are refused; set the provider's current keys), or
  `not-recorded` (the service could not commit). Sign-in continues with the current keys until the
  route's `keys_valid_until_unix_seconds`, six to seven days after the last successful refresh.
- `RataHQSignInProviderKeysExpired`: that limit passed and sign-in through the route is refused.
  Restore the refresh, or let the tenant administrator set the provider's current keys through the
  route's keys operation, which starts a new limit even when the keys are the same. If the provider moved its key-set address,
  register a new route; the address of an existing route cannot change.

### Provider client secrets

A provider route registered with `"token_endpoint_auth_method": "client_secret_basic"` signs people
in only when the custody bundle holds its client secret:

```json
"provider_client_secrets": [
  {
    "application": "<application id>",
    "route": "<route id>",
    "client_id": "<the route's client_id>",
    "token_endpoint": "<the route's token_endpoint>",
    "client_secret": "<issued by the provider>"
  }
]
```

All four coordinates must equal the registered route; the secret is sent to that token endpoint
only. Each route has at most one entry. After a change, compute the bundle's new SHA-256, set it in
the runtime configuration and restart. To replace a secret, add the new one at the provider first,
then change the entry, restart, and remove the old one at the provider. A sign-in on a route
whose secret is absent logs `provider-client-secret-missing` with the `application` and `route`.
When the provider refuses the secret, for example because it expired, each sign-in fails and logs
`provider-client-secret-refused`.

An earlier image reads neither the `provider_client_secrets` list nor a stored route that was
registered with `client_secret_basic`. If no such route was ever registered, remove the list and set
the bundle's new SHA-256 before going back. Once one was registered, even if it is withdrawn, an
earlier image cannot load the database; follow "Rollback" below.

### Time health

The process compares wall-clock progress against its monotonic clock every 500 ms. A step larger
than the tolerance (2000 ms by default; `RATAHQ_CLOCK_STEP_TOLERANCE_MILLIS` may set 100 through
60000 for evidence runs) is a `clock-stepped` event: readiness withdraws, `ratahq_readiness{component="clock"}`
drops to 0, `ratahq_clock_steps_total` increments, and the process exits nonzero after graceful
shutdown so the supervisor relaunches it through the full startup reconciliation. Slew is
tolerated because every sample re-baselines. Treat a clock step as a host time-synchronisation
incident, not as noise: assertion windows, token expiry, idempotency ages and retention horizons
all depend on the wall clock. Do not widen the tolerance to silence the alert.

The v1 process proof starts two exact, startup-approved consumer packages under distinct live
tenants. It proves that callers cannot supply or forge a tenant coordinate and that either
valid consumer receives the same non-enumerating `operation-not-found` refusal when reading the
other tenant/application's operation. This is local process evidence, not evidence that a real
deployment's ingress, identity provider, or custody controls preserve the same isolation.

Consequential calls use the supported `/api/v1` routes and carry exactly one bounded
`Idempotency-Key` header. The key is transport metadata, not a caller-editable tenant, role, or
authority field in the JSON body. Missing, duplicate, non-ASCII, whitespace-bearing, and
oversized keys refuse before the owning service is called.

Send `SIGTERM` for shutdown. Withdraw readiness and fence new mutations immediately. Drain
connections and already-owned mutations within one shared configured grace period, durably
settle or expose their operation records, close the PostgreSQL pools (bounded at 10 seconds;
a `database-close-timed-out` warning is logged and the process exits regardless), and exit. Queued mutations
that have not transferred ownership refuse. Exceeding the grace aborts tracked work, preserves
fail-closed ambiguity handling and exits nonzero; response cancellation alone does not do so. Kubernetes allows 45 seconds around the default 30-second process
grace. A service instance whose durable write becomes ambiguous remains poisoned, leaves
readiness, and exits nonzero for supervisor restart; it never clears its own poison. `SIGKILL`
is an incident: restart and reconcile by the same full-scoped idempotency key; never infer
rollback from a broken connection.

Unexpected completion or failure of the HTTP serving task is itself a fatal process condition
and exits nonzero; it is not converted into a healthy idle process. A supervisor may relaunch
only through the same complete startup reconciliation.

## Access renewal

**Rolling back after a renewal:** a release without renewal cannot read the `client-renewed` history
event. History pages that contain the event fail there until it passes retention.

A self-registered client's access lasts at most one year; a package approved at startup keeps the
end it was approved with. Read `GET /api/v1/management/clients` regularly: each row
carries `access_ends_at_unix_seconds`, and `renewal_due` turns true 60 days before it. To approve
another year, send `{"action":"renew-access"}` through the lifecycle route described below, with the
current epochs. The new end is one year after the approval. The client changes nothing. Access that
has ended is not renewed; the refusal is `access-renewal-refused`.

**Renew a suspended application before its access ends.** Suspension does not stop the term: its row
turns `renewal_due` like any other, and `renew-access` works and leaves it suspended. Once the access
has ended, the application can still be reactivated, but it gets no access again, by renewal or by a
new credential, and its `application_id` stays taken. The product then needs a new registration
under another `application_id`.

The operator's own access follows the same rules: one year, `renewal_due` in its last 60 days, and
no renewal once it has ended or is disabled. No request can renew it.

**Do not roll back past an operator renewal:** a release without this command does not start on a
database where the operator was renewed.

Stop the serving process, run this on the server with the same configuration and custody files as
`serve`, and start again:

```sh
ratahq-api operator-access renew
```

It takes no input file. It prints the new end, one year from now, and writes a `client-renewed`
history event for the operator's own client. The setup files do not change: they keep the first end,
and the stored later end counts. An earlier `expires_at` for the management grant is ignored and does
not shorten access. If the output is lost, start the service and read the operator's row in the client
list, or its history: a second run is refused because the new end is a year away. **Do this in time: after the end, neither the operator nor
any other client can be renewed.** Where [admission governance](production-admission/operations.md)
applies, a second person must approve it, because nobody approves their own access. An identity
adjudicator is renewed separately, in
[its startup configuration](clean-cut-deployment.md).

### When access is about to end

`ratahq_access_remaining_seconds` counts down to the end of the operator's access and, when the
startup configuration has adjudicators, to the first of their ends. It carries no names or ids, and
is negative after the end. It does not cover products: read the client list for those.

| Alert | When | Severity |
| --- | --- | --- |
| `RataHQAccessEnding` | 60 to 14 days left | `warn` |
| `RataHQAccessEndingSoon` | 14 days left or less | `page` |
| `RataHQAccessEnded` | the access has ended | `page` |
| `RataHQOperatorAccessUnknown` | no value for the operator for 10 minutes | `page` |

What to do depends on the `role` in the alert:

- **`operator`:** stop the serving process, run `ratahq-api operator-access renew` on the server, and
  start again. The section above has the details. Once the access has ended or is disabled, this is
  refused, and this release has no other way to bring it back.
- **`adjudicator`:** an adjudicator's access never lasts longer than the operator's, so renew the
  operator first if both end together. Then set a later end in the startup configuration and
  restart, as [Clean-cut deployment](clean-cut-deployment.md) describes. Delete the entry if the
  adjudicator is no longer needed.

The console shows the same alerts without the role; read the metric for it.

The alerts stop at the first scrape after the renewal. If the value is missing, the operator's access
is disabled, or the process does not answer or is older than this metric.

## Return of an account

A person who lost every way to sign in to their RataHQ account can get it back with a new sign-in.
Two adjudicators check the person, somebody tells the person, and after a wait the person finishes
it. One adjudicator alone never finishes a return, and an objection never gives anybody access.

**No deployment can finish a return yet**: it needs a sign-in to RataHQ itself, which does not exist
yet. No command or request creates such a sign-in route. An application's own route does not count.
Until it exists, do not file a return: nobody could give you a request code. Contain a stolen
account with a recorded compromise instead.

### Who can ask for it

`GET /api/v1/management/identity/persons/{subject}/return`, or **Read what can come back** in the
console, names the `ground`: the account was compromised, a split left the person without a sign-in,
or the person has no sign-in to RataHQ. It is empty while the person can still sign in, or while a
recovery or a return is open. A person whose memberships were all superseded by one adjudicator alone
may ask too; they are listed in `superseded_alone`, both adjudicators record their check, and whoever
superseded them may not approve. Do not end the last membership of a person who may want to come
back: without any current membership there is no account to return.

### Check the person

Each adjudicator checks alone, and before looking at what the other one found.

- Agree on a call in which you see the person, or meet them. An e-mail or a chat message is no check.
- Compare an identity document with the person in front of you, or ask somebody who knows them.
- Ask about the account: which products, since when, roughly which records. Do not say what you see.
- Record only the kind of check: `known-in-person`, `video-with-document`,
  `document-and-account-history` or `other-recorded-offline`. Keep notes about the person outside
  RataHQ, and never write names or addresses into `reason_class`. History shows it.
- Refuse when you are not sure. The person can ask again.
- Never file or approve the return of your own account, or of somebody you act for. The service
  cannot know whose account it is. Two other adjudicators do it.

Both must record a check where the person never had a sign-in, where one adjudicator alone superseded
their memberships, and where there is no contact or it is disputed. `needs_both_checks` names the
first two. Without a contact the service asks for both when you file. Check in every other case too.

**The request code comes from the person, to each adjudicator separately.** The person signs in on
the `/me` page with a provider account that they never used for RataHQ, and reads the code there.
Never pass it on to the other adjudicator, and do not accept it from them. Two codes that came
separately are what shows that nobody exchanged the provider account; the service cannot check how
you got yours. The code is valid for seven days, names the provider account and lets nobody in.

### File, approve and tell the person

1. The first adjudicator files the return: which memberships come back, which holds end, and how the
   person can be told. The RataHQ account always comes back. Name the contact truthfully:
   `application-record`, `adjudicator-record`, `none-on-record` or `contact-disputed`.
2. The second adjudicator reads the proposal, checks the person, enters the code that the person gave
   *them*, and approves. The approval opens the return. Nobody has access yet.
3. **The adjudicator who did not file it sends the notice.** Use the contact that was on record before
   the return, never one that the person gave during the check. **Make the notice** shows an
   objection code. Put it into the notice and nowhere else, not into a ticket or a chat.
4. Say in the notice that somebody asked for this account to come back with a new sign-in, that this
   can be finished 72 hours after this notice was recorded, and that the reader can stop it on the `/me` page with the code, under
   "I Did Not Ask for a New Sign-In", without signing in. Somebody who still signs in can only read
   until the return ends.
5. After sending it, choose **Record that the person was told**. Only then do the 72 hours begin. The
   service cannot see whether anything was sent, so the return names who recorded it and when. The
   other adjudicator reads that and asks.

Where there is no contact or it is disputed, the 72 hours begin with the approval and the owner may
hear nothing. The two checks are then the only protection.

`RataHQReturnNoticeDue` means that one approved return waited a day for its notice. Making the notice
again gives the same code as long as `history_cursor_secret` is the same. After that secret is
replaced, every open code is useless: make and send a new notice for each open return. The number of
notices is limited; `429 identity-return-notice-limited` says when to try again.

### Finish

After the wait the person has 30 days to sign in once more with the same provider account, under
"I Lost Access". Then every earlier sign-in, session, recovery code and passkey is gone. The page
asks for new recovery codes and a new passkey. A leave of a product that was begun before the return
waits for the person, who stays or leaves after a separate confirmation.

The person always gets the same refusal, whatever the reason. If they say that it does not work, read
the return: it says whether the wait is still running, the time is over, or a sign-in was taken away.

- **It ran out of time** (`RataHQReturnExpired`): choose **Close the expired return**. Do it soon: until
  then a sign-in of the person that still works can only read. A new one needs two adjudicators
  again, and nothing has to be overruled.
- **`sign_in_taken`**: one adjudicator alone may always take a sign-in away, also while a return is
  open, because a thief's sign-in must be closable at once. The return can then not be finished. It is
  also shown when the new provider account came into use in the meantime. Two adjudicators stop the
  return and approve a new one that names it as overruled. Whoever took the sign-in away
  cannot approve it. The same holds when that return has run out of time: it counts as stopped.
- **An adjudicator who filed or approved it lost the role**: a pending proposal of a revoked
  adjudicator can no longer be approved, so file it again. For an approved return, have another
  adjudicator check the person again, and stop the return if the revocation had to do with misuse.

### Objections

A sign-in of the person that still works, the objection code, or any one adjudicator stops a return
at any time before it is finished. The return names which of them it was, and who had been shown the
code. The next return has to name the stopped one, or wait 30 days.

1. Ask the person over the contact on record whether they objected. The code can also have been used
   by an adjudicator who saw it.
2. If they objected, somebody else asked for their account. Record a compromise if a sign-in may be
   in the wrong hands, and file nothing.
3. If they did not, check the person again from the start. Two adjudicators can then go on by naming
   the stopped return. `RataHQReturnOverrulesObjection` pages for each of them, so that somebody else
   looks at it too. A second one approved within the same hour does not page again.

**Going on after an objection closes every sign-in the person has left**, at the approval and not only
at the end: whoever objected with one could otherwise stop every return. If the objection was the
owner's own, they are locked out by it. The sign-ins stay closed when that return is stopped or runs
out, and no command opens them again. What is left is a new return, with the owner's own request
code. Where that return was stopped, name it, or wait 30 days; where it ran out, nothing has to be
named. So go on only after a new check, and stop such a return as soon as there is a doubt.

`RataHQReturnObjectionCodesRefused` means many wrong codes. A code cannot be guessed. Look for
automated traffic, or for people whose notice still has a code from before the secret was replaced.

Wrong objection codes are checked in the same queue as every change, so they are answered later while
the service is busy. This is a known limit. A wrong and a right code take the same way through the
service, and the limit for each address (five at once, then one a minute) keeps the queue short.

### Find an open proposal or return

The view of the person names both, by `open_proposal_id` and `open_return_id`: read
`GET …/persons/{subject}/return`, or choose **Read what can come back**. The refusal of a second filing
names the id too. There is no list of all of them, and an alert names nobody. Where you do not know
the person, ask whoever holds the management credential for the history
(`GET /api/v1/management/history`): `identity-proposal-approved` and the `identity-return-…` events have
the id of the return and name no person. `GET …/returns/{return_id}` then says whose it is, its state
and who acted on it.

### Compromise, held names and leaves

- A product account name that the compromise already quarantined cannot be quarantined a second time
  to record a separate decision about it, so a return brings it back. Keeping it
  out takes a restore of the name and a second quarantine, and no command does either yet.
- After a code recovery the record of the compromise is gone, but the account names that it
  quarantined stay quarantined. A later return lists them in `names_held` and leaves them out. No
  command restores one yet.
- Answer a leave that a thief began by recording the compromise first, and record it again after a
  code recovery. The recovery gives control back, so the thief's sign-in could open a session, finish
  the leave or object to a return. Recording the compromise again closes it.
- Whoever recorded the compromise cannot approve the return.

After a restore, read [the removals list](#the-removals-list) for what happens to open and finished
returns.

## Rotation and revocation

An authenticated management bearer rotates or disables a consumer client through
`POST /api/v1/management/clients/{client_id}/lifecycle`, with exactly one `Idempotency-Key`
header and the expected client, key, and grant epochs. Rotation supplies the replacement public
verifying key and key identifier; disablement advances and revokes the authority. A manager
cannot transition its own credential through this route. Retry the exact command to obtain the
exact durable result; stale epochs and conflicting replay refuse. Previously issued opaque
tokens remain bound to their stored epochs and refuse after rotation or disablement, and the
old private key can no longer authenticate. Do not extend a token to bridge rotation or use
direct database intervention.

To stop one application at once and be able to undo it, suspend it through
`POST /api/v1/management/applications/{application_id}/lifecycle` with `action` `suspend`, and
later `reactivate`. Suspension refuses every token of the application, also those issued before,
and every new token request. It keeps keys, epochs and expiry times, so after reactivation a token
that has not expired works again. The access term keeps running: renew it before it ends (see
"Access renewal"), because access that ended during a suspension does not come back. If a key has leaked, use client rotation or disablement instead:
suspension does not replace a key. Both actions are in business history, and
`GET /api/v1/management/clients` shows `application_state`.

**The secrets that authenticate stored data cannot be rotated.** The stored rows, the authority
head, the evidence and the removals list are verified with the secrets they were written under, and
the service keeps no older ones. Only `history_cursor_secret` (every person signs in again, history
cursors end, and every open [return](#return-of-an-account) needs a new notice) and the provider client secrets can be replaced. If any other custody secret leaks,
start a new ledger with new custody (`operations/clean-cut-deployment.md`); what the old ledger
holds does not move over. Management-bootstrap changes require a reviewed ceremony. Do not replace
mounted signing material underneath a running process and do not edit authority rows.

For urgent containment while management authority or the lifecycle endpoint itself is
unavailable, withdraw ingress and let bounded tokens expire; record this as containment, not a
completed revocation. The process gate must prove a previously valid assertion and token refuse
after each supported authority transition.

## Conflict, poison and incident response

- For an identical idempotent retry, return/read the exact durable operation result.
- For the same fully scoped key with a different semantic fingerprint, preserve the
  conflicting-replay refusal, capture identifiers and hashes (not payloads), and investigate
  the caller. Never delete the prior operation to make the request pass.
- For stale authority, unauthorized or cross-tenant requests, preserve the typed refusal and
  examine onboarding/epoch history. Never substitute a maintenance token.
- For corrupt, unverifiable, ambiguous or revision-conflicting authority state, remove the
  instance from readiness and quarantine the database copy. Do not auto-heal, select a
  convenient revision, or deserialize unverified state into authority.
- For PostgreSQL commit ambiguity, retry only through the supported idempotent operation
  boundary and read the durable operation record. Do not assume an error means no effect.
- For suspected exposure of a workload key, rotate or disable the client. For suspected exposure of
  a custody secret, withdraw ingress, preserve forensic copies under policy, and start a new ledger
  with freshly generated custody: the old one can no longer prove its own rows (see "Rotation and
  revocation", which also names the two exceptions).

## Backup, restore and restart rehearsal

Take PostgreSQL backups with a mechanism that yields one transactionally consistent database
state and includes the SQLx migration table, the authority head, entity and token rows
(assertions' replay records among them), opaque token verifiers, current authority epochs, exact operations, immutable
contribution rows, and every transactionally maintained projection table (current metadata,
partitions, counts and eligible memberships). For the consumer path, the authoritative record is
the verified authority rows and head plus each exact durable operation result and the durable
typed-claim and lifecycle records it committed.
Raw HTTP request inputs and submitted HTTP envelopes are not archived separately; admitted
typed-claim payloads and lifecycle records are retained.
The consumer path does not separately retain raw transport envelopes;
pre-existing generic input, manifest, or journal tables are not proof that a consumer operation
wrote them. Back up the database as a complete transactionally consistent unit, but describe and
restore only the state the supported path actually owns. Encrypt backups under governed custody, restrict restore rights, record
checksums and retention, and test restoration. Never export raw tokens or protected mounted
files as application data; custody/bootstrap backup follows its recorded custody policy.

Replay and idempotency records are security and correctness state, not disposable cache. The
service-owned retention policy bounds token/assertion and operation state while keeping replay
horizon at least the complete accepted idempotency window. Cleanup is part of the same atomic
service/operation publication; operators must not manually delete rows to meet a storage target.

Restore into a new isolated database, never over the source. Apply no ad-hoc row edits.
Re-apply `deploy/sql/least-privilege.sql.example` to the restored database before starting the
runtime: a database made with `createdb` grants PUBLIC `CONNECT` and `TEMPORARY`, which the
deployment grants revoke (`scripts/development/rehearse-restore.sh` already does this). Start
the exact compatible image with ingress disabled and references whose digests match the
restored authority. The instance must verify migrations and authority rows before readiness.
Run deterministic read/retry/conflict/isolation checks, stop it gracefully, restart it, and
repeat the reads. Any digest, signature, revision, provenance, replay, or authority mismatch
keeps the restore quarantined.

### Passkeys after account recovery

Only completion by an adjudicator after the waiting period ends the old passkeys.
Starting recovery, expiry of the code session and an objection leave them intact.
After completion the person must sign in to RataHQ again to add a replacement.

**Restoring a backup from before completion brings the old passkeys back.**
The removals list does not replay a recovery with a code. Check recovery records after a
restore. Repeat the affected recovery, including the waiting period and independent
review, before relying on the reset. If the restored copy already has a pending
attempt, review that attempt and complete it only if eligible. Have the person
sign in again and check the passkey list.

**A backup taken after completion but before replacement restores the empty list.**
The new passkey will no longer work. The next fresh RataHQ sign-in can confirm
one replacement again. Ask the person to sign in and register a new passkey.

### The removals list

A backup is older than what happened after it. Without more, a restore brings back a person who
left after the backup was taken, and the content of a record that was erased after it. The
removals list prevents this. It is one file, kept apart from the database backups, with every
departure, every cancelled leave, every undone merge, every erasure, every person whose access was
closed, every account return that is over, every account a person linked or unlinked and every
sign-in a person removed. At each start, before the service answers anybody, it applies what the
database lacks. `seed` and the offline commands that write do the same before they write. Without a
list the service does not start.

The file format is `ratahq-removals-list/9`. A copy from before a person linked an account still has
the application's own sign-in to it. The start ends that sign-in again, with its sessions, recovery
codes and open invitation, before anybody can use it. It does not repeat the link: the person links
the account anew. Nobody else can: the entry carries keyed checks of who linked it, and a link by
another person is refused. If that person does not come back, the account stays closed.

A copy from before an account was unlinked still has the link. The start ends it, with the
permissions that end with an unlink, and the application's sign-in opens the account again. A
sign-in that the unlink itself left closed does not: a completed return had closed it, somebody used
it for another account by then, or it had been removed before. The entry carries a keyed check of
each, and they stay closed on every copy, also on one from before the link. For an
account that was linked and unlinked more than once the last entry in the file decides, whichever of
them the copy has. The unlink waits while the copy still needs a split that the adjudicators have to
repeat, or while a check, a recovery, an account return or a compromise holds the person in it.
Until then nobody uses the account and nobody links it. It is done as soon as nothing holds the
person any more, at the latest at the next start. `startup-removals-settled` counts those that wait
as `unlinks_waiting` and is then a warning: finish what holds the person.

A copy from before a person removed a sign-in still has it. The start closes it again. If the same
sign-in came to that account again since, by whatever command, it is left alone. If the copy has no
other sign-in that works for the account, the removed one stays open, so that nobody is locked out:
see [a removed sign-in that works again](#a-removed-sign-in-that-works-again). A sign-in works only
while its provider route is live, and another removed one does not count, so more than one can stay
open. Only where the person had removed the last one too does the start close them all, because they
left none knowingly.

A start first ends what the listed splits ended and then applies the links and unlinks, because a
merged person can link no account again before the split. Then it closes the removed sign-ins. After
the departures it closes the access that was closed and stops the returns that are over. It checks
the rows by the rules of a start before each commit, so it never leaves a database that the next
start refuses.

Each leave has its own identifier.
The opening and closure share it. A split records the identifiers it cancelled
in the same authenticated entry. On restore a closure takes precedence, a
cancelled opening stays cancelled and a later departure has a new identifier.
The split's entry also names the open leaves it let stand, and an open leave
names the splits that leave its sign-in alone, both those decided when it was
listed and those still waiting to be repeated. A repeated split never
cancels those leaves, even when the backup lacks the sign-in they were begun
with. It cancels an open leave only when it was begun through the access the
split ends, or when neither the database nor the list shows whose it is.
A copy from before a merge can hold one leave on several memberships. Cancelling
it cancels it on all of them, unless it was finished on one. The application's
history names only the membership it was told was left.
If a restored copy lacks the membership the application was told about, no
cancellation event is sent, so the application must read the current state after
a restore. If a copy from before a merge lacks the sign-in a person left with,
and that merge is then undone for the first time, their leave is cancelled. The
person sees the notice and can leave again.
**Closed access.** A recorded compromise and a completed account return each add an entry for
the person, by a keyed check and not by name. Each closing has a random identifier of its own, and
the database keeps those that a person's access already had. At the start, every listed closing
that the copy does not know closes the access there: the sign-ins that were open stop working, and
the person is compromised in that copy. It does not matter how far the copy went on, so this also
holds when an older backup was started and used, and another one is restored after that.
An entry of a return also ends their codes and passkeys. Whoever was merged into the person by then
has an entry of their own, and where the copy has a merge, whoever holds the access is closed. A
person who recovered with a code after a compromise is closed again in a copy from before the
compromise, so repeat the recovery after such a restore. A copy from after the recovery knows the
compromise and stays as it was.
The entry also has a keyed check of each adjudicator who recorded the compromise since the person
last had control. After the restore they still cannot approve that person's recovery or return.
Each check also covers the identifier of the closing it was written for, so the list does not show
which closings had the same adjudicator. The checks are made with the handle key. If that key were
ever changed, none of them would match any more: whoever recorded a compromise could then approve
after a restore, without any warning. Do not change the handle key while the list is in use.

**Account returns.** [Return of an account](#return-of-an-account) says how one goes. A return that was stopped or completed is listed with its identifier. A copy in
which it is still open stops it, and its proposal can no longer be approved. A copy that lacks a
completed return does not get the new sign-in: the person needs a new return. Where the person's
view names a stopped return, the new one must name it. A return with no entry goes on in the copy
with the deadlines it had. A leave that a return or the returned person cancelled is listed too and
stays cancelled.
After a restore, read each open return again before anybody acts on it, and tell each person whose
return is gone from the copy that they need a new one.

A person has one open proposal for a return at a time. It lasts up to seven days, and a wrong one
keeps a right one out. [The view of the person](#find-an-open-proposal-or-return) names it, and the
proposal names the client id of whoever filed it. Any other adjudicator can refuse it, and the right one can be filed at once.
After the approval any adjudicator can stop the return. The next one then has to name the stopped
one, or wait 30 days. If the same adjudicator keeps filing wrong proposals or keeps stopping
returns, no command prevents it: history names them each time. Have another adjudicator refuse or
overrule, and take the adjudicator role from that client if it goes on.
Where there is no contact on record, or it is disputed, nobody can be told. The wait then starts with
the approval, and the return can be completed without any notice, so its owner may hear nothing of
it. That is why both adjudicators have to record how they checked the person. The view of the return
says which of the two began the wait: `approved_without_contact`, or `notice_recorded_by_client_id`
and `notice_recorded_at_unix_seconds`.
Only the adjudicator who makes the notice is shown the objection code. History and the view of the
return name each of them with the time. An objection says "somebody with the objection code": it can
have been the person or one of those adjudicators, so ask the person before you file again.

A leave that the repeated split cancels does not count as evidence of who left,
so it is no reason to refuse a named assignment.
The database rows have one form too, and there is no reader for an earlier one. A release that
changed it refuses to start with `authority rows refuse start (row-schema)` and names both
versions. This happens before the list is read. A backup taken with the earlier release is
refused in the same way. For this error or a list version mismatch, stop and keep the database
and the list together: the release that wrote them still reads them. Only in a disposable
development setup, recreate both the database and the list with the current release, never one
of the two; [clean-cut-deployment.md](clean-cut-deployment.md) has the procedure.

**Never rebuild the list from a database that holds real data.** Doing so loses
every entry absent from that database, including departures and erasures since
a backup was taken. Never substitute an empty list. Preserve the original list
and use a release compatible with both it and the database.

Each earlier membership in a departure records the merges that connect it
to the membership left. Each tag identifies one application of a merge. Approving
the same case again after a restore creates a fresh tag and keeps the old cancellation.
A split adds an authenticated entry cancelling that connection.
The service checks all repairs before replaying any departure, including repairs
committed to the database just before an interrupted append. It then appends any
missing repairs. An independent departure by the other person still applies.

Each departure includes an authenticated `replayed_close` flag. It is true only
when someone closes a departure that the service had replayed from the list.
The closure still ends the membership. Only the earlier entries establish who
left, so closing the departure neither identifies an unknown person nor
overrides a known one. A direct departure has the flag set to false even if it
was already closed when the service first recorded it in the list.

If a backup contains the merge but lacks its listed split, startup ends the same access
as the split did and journals the action: the rebound sign-ins and every sign-in,
passkey, recovery code, recovery, claim and invitation that came through them since the
merge. The next start completes a listed split that an earlier version ended only in part.
It leaves the assignments to the adjudicators. A warning on `startup-removals-settled` reports `splits_pending`.
On `RataHQListedSplitPending`, have two adjudicators repeat each outstanding split
using the original evidence. Restart after approval to refresh the startup gauge
`ratahq_startup_splits_pending` and confirm that it is zero.

A split that the list does not know is refused while one of its people is compromised. Every split
is refused while one of them is in a recovery or return. A listed split can be repeated while a
person is compromised, because it was decided before the restore. It ends nobody's compromise, so do
not wait with it. If the list also closed the access of the person who is separated, that closing
waits for the split and applies in the same step. They are compromised from then on, and whoever
recorded it cannot approve their return. Bring back each of them afterwards, by a recovery or a
return. No deployment can finish a return yet, see [return of an account](#return-of-an-account).

The list can name the merged membership that was left without identifying
which of the two people left it. If approval of a named assignment is refused
for that reason, a statement from the people cannot change the refusal; tell
them what follows and record what they say with the evidence of the case.
Withdraw or refuse the pending proposal and file a new split under a new case
with `ambiguous` for that relation. A second adjudicator can approve it without
another restore, including when a departure occurred while the split was pending
or was replayed by an earlier build.

In this case approval separates the two people and closes the disputed relation.
Neither receives a membership from it. The decision is final: this merge cannot
be split again. Anyone who wants to participate must join again. An account that a
platform declared cannot do that yet: the platform cannot enroll the account again
until the consent step for returning people is built. Use `remains-with` for a retained membership that stays with the
continuing person.

Set `removals_file` in `runtime.json` to an absolute path in a directory that the process may
write and that is not part of the database or its backups. Then:

| Situation | What happens |
| --- | --- |
| First start with an empty database | The list is created. |
| Start with an existing database, and the file is missing | The start is refused. Put back the newest copy. Only if there never was a list, run `ratahq-api removals init`: it creates one from what the database holds. |
| Normal start | Both sides are compared. The log event `startup-removals-settled` gives the counts: `listed`, `splits_pending`, `departures_applied`, `links_applied`, `unlinks_applied`, `unlinks_waiting`, `sign_ins_closed`, `sign_ins_left_open`, `access_closed`, `returns_stopped`, `erasures_applied`, `not_present`, `other_content`, `appended`. |
| A person leaves, closes the departure or cancels the leave, links or unlinks an account, removes a sign-in or adds a removed one again, a merge is split, a record is erased, a compromise is recorded, or an account return is stopped or completed | The entry is on disk before the request is answered. If it cannot be written, the request fails and the process stops. The database already holds the change, and the next start adds it to the list or is refused. |
| A changed, missing, reordered or foreign line | The start is refused. |
| The database holds a listed membership id for another person | The start is refused, and the message gives the line. The database went on with an older copy of the list, or without one. Use the list this database ran with, or restore the backup again and start it with the newest list. |
| `removals_file` is not set | The start is refused. Only a development setup without real people may set `"development_without_removals_list": true` instead; every start then logs the warning `startup-removals-disabled-for-development`, and a restore can undo a removal. |

The restored copy does not know a sign-in from after it was made, and the list does not record new
sign-ins. Whoever signed in for the first time since then counts as never having signed in: an
invitation works for them again, also one that the copy still holds open. Before the application
issues new invitations, check the open ones and find out, from its own records, who had signed in.

To restore: put the **newest** copy of the list in place, then start the restored database or run
an offline command on it. A listed erasure also erases a record that was corrected or revoked in
that database. Lines that are missing at the end of an old copy cannot be noticed, so an old copy
silently forgets the last removals. Copy the list off the host often, apart from the backups. Encrypt the copies: the
file has no names or account references, but it has keyed checks of people and of the adjudicators
who recorded a compromise, and an erasure entry holds the signed transition with the reason its
author wrote.

What the list does not do:

- It covers departures, cancelled leaves, undone merges, erasures, closed access, account returns
  that are over, accounts that were linked or unlinked and sign-ins that were removed, nothing
  else. Of a linked account it repeats only that the application's own sign-in ended, not who linked
  it. A new sign-in, a code recovery, a new passkey or an open return from after the backup is lost.
- It closes no removed sign-in while the account has no other one that works and was not removed.
- If a sign-in was removed after a merge, one restore loses that merge and the person then adds the
  sign-in to one of the two accounts, its removal is over for both. A second restore, from an older
  backup, can then open it on the other account without a mark.
- If somebody got a new account by a return and left it for good, a copy from before that account
  existed does not have it, and they may ask for a return again. Two adjudicators decide about it.
- If an account went through two mistaken merges and the later one was split first, a split of the
  earlier one marked `ambiguous` suspends the account but not the one that the later split gave to
  somebody else. That one is marked, and its product can give itself no permission on it.
- It does not record that a provider route was withdrawn. If the backup is from before that, the
  start counts the sign-ins of that route as working. Withdraw the route again only after the people
  who depend on it have another sign-in.
- A removal of a membership or record that the restored database does not hold is counted as
  `not_present`; there is nothing to apply. A departure is looked up under every id and subject the
  membership had, so a backup from before a claim or a merge is covered.
- An erasure names one content. If the database holds the record id with other content, that is
  another record: it stays, and the erasure is counted as `other_content`.
- It does not delete old backups. See `operations/rollback-and-deletion-limits.md`.

The list is signed with a key from `authority_integrity` custody, so it needs the same custody
bundle as the database it belongs to.

The local process gate proves a graceful PostgreSQL container stop/start on one explicitly
named and labelled persistent volume. It verifies both the Docker-published loopback endpoint
and the container's mounted volume name byte-for-byte before and after restart, plus an
independent graceful API restart. It does not claim abrupt
PostgreSQL crash recovery or storage-corruption recovery; those require deployment-specific
failure injection, infrastructure evidence, and governed restore rehearsal.

Its HTTP probes require complete `Content-Length`-framed API responses. Header-level refusals
are evaluated from that response, not subsequent socket EOF; truncation and errors before the
declared body is complete still fail the gate.

The same gate rehearses this section's restore procedure end to end
(`process_proves_backup_restore_into_isolated_database`): it takes one custom-format `pg_dump`
of the live database while the source instance keeps serving, restores it into a new isolated
database, starts the exact same binary against it with references whose digests equal the
source authority, and admits readiness only after migration and authority-row verification. It
then proves the restored instance refuses a previously consumed assertion (replay records
survived), returns the byte-identical durable result for a read and for an identical retry,
refuses the same key with a changed body, returns the non-enumerating `operation-not-found` for
an unknown operation, exposes `ratahq_readiness{component="database"} 1`, survives a graceful
restart with equal reads, and leaves the source instance's results untouched. The rehearsal
proves the procedure and the binary's behaviour under it; it does not prove a production
backup's encryption, custody, retention, or timing. Those remain deployment evidence.

#### A removed sign-in that works again

A person removed a sign-in after the backup was made, and had added the one they use now after it
too. The restored copy has only the removed one. It opens the account again, because closing it
would lock out somebody who did nothing wrong. This concerns only accounts where nothing else works
in the copy; every other removed sign-in is closed. If the person had removed several of those that
the copy has, all of them are open: the copy cannot tell which one is still theirs.

`RataHQRemovedSignInOpen` fires on `ratahq_startup_removed_sign_ins_open`, and
`startup-removals-settled` is a warning with the same number as `sign_ins_left_open`. Neither says
whose they are. The person sees it on `/me`, next to the sign-in. An adjudicator sees it in
`GET /api/v1/management/identity/persons/{subject}` as `removed_sign_ins_open`.

1. If the newer database can still be served, read its history before you replace it:
   `GET /api/v1/management/history?kind=subject-binding-unlinked&from=<time of the backup>`, the
   time in Unix seconds. Each event names the application and the membership handle, not the person
   or the sign-in. The restored copy does not have these events.
   The startup log names nobody, because no log line names a membership handle. If the history cannot
   be read, the number says only how many there are. An adjudicator can then read each person whom
   the application names, and finds `removed_sign_ins_open` on those it concerns.
2. Have the application tell each of these people, over the contact it has on record, to open `/me`,
   link the sign-in they use now and remove the marked one. If the history cannot be read, have it
   tell everybody who may have removed one since the backup.
3. If the sign-in may be in the wrong hands, do not wait for the person: an adjudicator records a
   compromise. That closes every sign-in of the person, and a code recovery opens none of them again.
4. If the person can no longer use the marked sign-in, they cannot do step 2, and a return of the
   account is refused with `identity-return-not-eligible` while that sign-in works. The way is a
   compromise first and then a return by two others: whoever recorded the compromise cannot approve
   the return. **No deployment can finish a return yet**, because it needs a sign-in to RataHQ
   itself, which does not exist yet. A compromise closes the last sign-in, and until then nobody can
   let the person in again. So if the sign-in is not in the wrong hands, wait with recording the
   compromise until a return can be finished.

Once another sign-in that was not removed works for the account, the next start closes the marked
ones, also if their person does nothing. The gauge is set at a start: restart after people have
acted, and confirm that it is zero.

**Zero does not prove that the owner is back.** Whoever holds the marked sign-in can add another one,
and the next start then closes only the marked one. Ask the person, over the contact on record,
whether they can sign in and know every sign-in on their page.

**A restore does not undo a removal**, also not one that a thief made. The list repeats what was done
last and cannot know who did it. If somebody else removed the owner's sign-ins, the way back is a
compromise, where the thief can still sign in, and then a return of the account. No deployment can
finish a return yet, because it needs a sign-in to RataHQ itself, which does not exist yet. Record
the compromise all the same, since it keeps the thief out, and tell the owner that they have to wait
for the return.

## Rollback

An image rollback is permitted only when the older binary explicitly accepts the installed
schema/config version and authority head format. Migrations and published genesis are
forward-moving; an old image is not automatically a rollback. Never down-migrate or restore
an old backup over a live database. If compatibility is unproven, keep the deployment out of
readiness, preserve the failed database for evidence, restore the last verified backup into a
new database, and repeat the governed admission process. Consumer requests accepted after the
backup require reconciliation; they cannot be declared rolled back.

### Deferred contextual-orientation release authority

This section concerns only the experimental contextual-orientation channel, which no consumer
surface emits. It does not cover the live trust opinions of
`POST /api/v1/passport/trust-opinion`: those use a different method, live since 2026-11-10 under
the owner's [risk acceptance](../knowledge/trust/live-trust-risk-acceptance-2026-11-10.md). That
record describes the code of its date, before the built-in defaults; for the current rules see
[evidence-flow trust](../knowledge/trust/evidence-flow-trust.md).
Consumer input and local synthetic results cannot authorize the experimental channel.

A future release must authenticate both the byte-exact technical advancement package frozen
before held-out access for `social-r1of2-d1-l4-trim2--confidence-n4-delta1of20` and separately
supplied external production authorization bound to that package digest. The latter requires a
current epoch, validity window, and active lifecycle. Absence, technical failure, digest drift,
expiry/not-yet-valid time, stale epoch, monitoring rollback, unknown control, or a rolled-back,
revoked, or deleted authorization must refuse activation. Never repair these states by
editing a response, database row, fixture, mounted artifact, or consumer request.

The first preregistered synthetic execution produced no technical advancement package: its one-use
marker was consumed before a runner/adapter capability mismatch returned `CampaignFailed`. That
preregistration is terminally rejected and cannot satisfy this release boundary. The post-failure
runner repair was separately frozen and preregistered for one replacement execution. That campaign
completed but failed its frozen coverage, aggregate-harm, and worst-cell-harm requirements. It also
cannot satisfy this release boundary. A different candidate requires independent new development,
a new concealed campaign, and a passing package before external review can begin.

## Readiness truth and release dependencies

Locally engineered candidate scope consists of durable genesis, authority-row
recovery, strict client authentication and replay protection, full-scoped durable operation
idempotency, PostgreSQL persistence, bounded `/api/v1` transport, typed refusal/abstention,
process restart tests, and these packaging controls. Each item is only closed when its
executable gate in `gates/production-consumer-v1/` passes in the final candidate run. Historical
test counts or this document do not close a gate.

The complete local ledger is `leaf-service-state`, `leaf-client-auth`, `leaf-postgres`,
`leaf-consumer-service`, `leaf-api`, `leaf-process`, `leaf-operations`, `leaf-review`,
`node-authority`, `node-consumer`, `node-release`, and `root`, plus aggregate gates G119
through G122. A release packet records each gate's command, sentinel, and final evidence;
unchecked or pending evidence remains open even when adjacent tests pass.

### Image provenance

`.github/workflows/release-image.yml` refuses a commit whose Verification run did not pass on
`main`. It builds the locked release image, pushes it to `ghcr.io/<owner>/ratahq` by digest only
with a BuildKit SPDX SBOM and SLSA provenance attestation, and scans it for fixed CRITICAL/HIGH
vulnerabilities. Only an image that passes is signed with Sigstore keyless signing, verified
independently, and then tagged; a refused image stays an untagged, unsigned digest. It uploads
`image-digest-record.json` with the digest, tags, source commit, workflow run, attestation and
signature status. Deployments pin `ghcr.io/<owner>/ratahq@sha256:...` from that record and
never a tag; `deploy/kubernetes/ratahq.yaml` ships with a placeholder that must be replaced.
Verify before admission with
`cosign verify --certificate-oidc-issuer https://token.actions.githubusercontent.com --certificate-identity-regexp '^https://github\.com/<owner>/ratahq/\.github/workflows/release-image\.yml@(refs/heads/main|refs/tags/v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z-]+(\.[0-9A-Za-z-]+)*)?)$' <pinned reference>`.
Keyless signing publishes the workflow identity and digest to the public Rekor log; the release
owners must accept that or replace it with a custody-held signing key before the first governed
release. The workflow is release-integration evidence only once it has run for the exact
candidate digest; its existence in the repository proves nothing.

The governed evidence, reliability-derivation and room-moderation boundaries apply
repository-approved rules and are separate from the live trust opinions. A trust opinion is about
one member, in one context, from one view; it carries its uncertainty and lineage, and withholds
values by a typed abstention, which is not a low value. It is not a universal score and is never
merged with direct evidence. No consumer surface emits a terminal attribution or
contextual-orientation output. The live method has no field evidence yet.
Hidden control and collusion remain observationally indistinguishable under the available inputs.
Neither limitation may be hidden by deployment configuration, documentation, or monitoring.

The following are genuine external release-integration dependencies. Under the owner-delegated
AI policy, external assurance is optional; local completion still requires evidence:

1. Real environment deployment evidence: image registry provenance, target PostgreSQL/TLS,
   ingress, DNS, certificate, non-rollback wall-clock/time-health controls, observability,
   backup/restore and restart rehearsal. The repository now supplies the mechanisms (the
   release-image workflow, `/metrics` and structured logs with alert rules, the in-process clock
   step monitor, and the executable restore rehearsal), but each becomes evidence only when it
   has been run against the real host: a signed digest for the exact candidate, a scraping
   Prometheus with the rules loaded and paging someone, a restore of a real encrypted backup
   into an isolated database, and a time-synchronised host observed over time.
2. Governed production custody and reviewed approval for the protected custody bundle,
   genesis intent, management bootstrap and any rotation ceremony. Internal custodians and
   AI review are permitted; external custody organizations and witnesses are optional.
3. Provider/ingress integration that enforces the intended network, certificate and secret
   delivery boundaries without changing application authority semantics.
4. AI security and privacy review (or optional external review), including threat model, dependency/image scan,
   tenant isolation, retention, audit/redaction and incident handling.
5. Governed release admission by the owner's delegated AI reviewer using the complete evidence
   packet, with zero unresolved Blockers and Majors. External approval signatures are optional.
6. A separately authorized contextual-orientation release, only if that experimental channel is
   wanted; until then, no consumer surface emits its output. Live trust opinions do not use it.

Missing evidence for these requirements will prevent a claim of actual production admission.
Locally passing engineering tests do not establish real deployment observations.

The repository-owned preparation for those dependencies lives under
`operations/production-admission/`: the engineering procedure names the exact real-environment
evidence to collect, the operations agreement supplies role/rota/escalation/access/rotation/
break-glass templates, and the governance contract supplies AI-review, custody-ceremony,
and AI-admission records. `scripts/production-admission/check-all.sh` verifies that these
mechanisms and templates are complete and that the status ledger is consistent. The ledger's
`ADMITTED` status is bound to the exact pinned candidate it records (source commit, image
digest, environment); it does not cover current HEAD or any later SDK, shell or documentation
change. Changes to a release candidate require refreshed candidate-bound evidence before
admission may be claimed again. Before applying production
migrations or activating the deployment, run the candidate-bound `--require-admitted` command
in [the admission procedure](production-admission/governance.md#4-ai-release-admission), compare
the image/config/migration digests to that evidence, and stop on any refusal or mismatch.
