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

The version 1 JSON requires `listen_address`, HTTPS `public_issuer`, non-empty
`public_audience`, governed `operator_id`, stable `instance_id`, `custody_bundle`,
`genesis_plan`, `management_bootstrap`, `max_request_bytes`, and
`shutdown_grace_seconds`. It also requires a validated nonempty `assurance_catalog`, positive
`max_authentication_fact_age_seconds`, and at most 128 validated `provider_routes`; an empty
route list is explicit and valid for workload-only v1. Each file reference is an absolute path plus a lowercase SHA-256
digest. `genesis_plan` also carries the canonical, bounded `AttemptId` string. The custody bundle contains
the six domain signing keys, session key identifier, and separate handle-derivation key defined by the owning service; the
management bootstrap file contains the initial management-client authority, between one and
256 exact approved consumer onboarding packages, and its explicit retention policy. Each
package seals its tenant/application templates, client registration and grant, roster and
admission policy, activation references, and credential timing; the HTTP caller selects only
the approved application identifier. The retention policy has positive idempotency age/future-skew bounds, a replay horizon covering their
sum, and positive `max_operations`, `max_assertion_replays`, and `max_tokens`. Those protected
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

## Database preparation and least privilege

Use separate migration and runtime roles. The migration role owns the deployment schema; the
runtime role receives only schema usage and DML. Never grant either role superuser,
`CREATEDB`, `CREATEROLE`, replication, or bypass-RLS privileges.

1. Create an empty deployment database/schema and the two login roles through the platform's
   governed database workflow.
2. Set only `RATAHQ_DATABASE_URL` to the migration-role URL in an isolated operator
   environment and run `ratahq-api --migrate-only`. Migration mode must not read or mount
   `RATAHQ_CONFIG_PATH`, custody, genesis, or bootstrap inputs. It runs every embedded SQLx
   migration transactionally and exits zero without opening a listener. A nonzero result stops
   the release.
3. As the schema owner, adapt and execute `deploy/sql/least-privilege.sql.example` with
   explicit `ratahq_schema`, `ratahq_runtime_role`, and `ratahq_migration_role` psql
   variables. Review the resolved statements before execution.
4. Replace `RATAHQ_DATABASE_URL` with the runtime-role URL. Normal startup verifies
   migration compatibility, writable-primary posture, and the exact supported-path table
   privileges in a rolled-back metadata transaction, but cannot create or alter schema objects.
   The runtime role has `SELECT` only on `_sqlx_migrations`; migration-ledger mutation is
   explicitly revoked. Prove this by denying `CREATE` on the schema and starting the candidate
   before admission.

The exact readiness/privilege verification runs immediately after the migration-free runtime
connection and before service restore, genesis, or bootstrap publication; the same check then
runs periodically. An owner, superuser, or otherwise overprivileged runtime login refuses
startup and must leave the configured operator's durable state absent.

Do not let multiple replicas race first genesis. The supplied manifest starts one replica
with `Recreate`; change that only after process-level concurrency and deployment evidence
supports it.

Before applying the supplied Kubernetes objects, the operator must create `ratahq-config`
with key `production-consumer-v1.json`, `ratahq-genesis-plan` with key
`genesis-plan.json`, `ratahq-custody` with keys `custody-bundle.json` and
`management-bootstrap.json`, and `ratahq-database` with distinct `migration-url` and
`runtime-url` keys. These are governed prerequisites, not repository defaults. Apply and
observe the `ratahq-migrate` Job to successful completion before creating the Deployment.

## Genesis and first startup

1. Obtain independently governed custody and management-bootstrap artifacts outside the
   repository. Verify owner, purpose, validity window, filesystem owner/mode, and recorded
   SHA-256 values. Local custody merely means the process can read a mounted file; it is not
   external custody, approval, or production authorization.
2. Generate the repository-defined genesis plan from the intended empty deployment state.
   Record its immutable digest and positive attempt in config. `LocalGenesisApproval` is
   deterministically fixed from that plan and attempt; do not create a separate approval
   file or bypass token.
3. Run the migration-only step, then start `ratahq-api` with the runtime role. Startup
   must either atomically publish/recover durable genesis and sealed service state, or exit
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
cross-tenant refusals, idempotent replay hits, conflicting replay refusals, abstention reason
counts, shutdown duration, restart recovery, and migration compatibility. Alerts must be
bounded and redact authorization headers, client assertions, database URLs, request bodies,
custody material, and bootstrap content.

The v1 process proof starts two exact, startup-approved consumer packages under distinct live
tenants. It proves that callers cannot supply or forge a tenant coordinate and that either
valid consumer receives the same non-enumerating `operation-not-found` refusal when reading the
other tenant/application's operation. This is local process evidence, not evidence that a real
deployment's ingress, identity provider, or custody controls preserve the same isolation.

Consequential calls use the supported `/api/v1` routes and carry exactly one bounded
`Idempotency-Key` header. The key is transport metadata, not a caller-editable tenant, role, or
authority field in the JSON body. Missing, duplicate, non-ASCII, whitespace-bearing, and
oversized keys refuse before the owning service is called.

Send `SIGTERM` for shutdown. Stop new readiness immediately, allow admitted requests up to
the configured grace period, durably settle or expose their operation records, close the
PostgreSQL pool, and exit. Kubernetes allows 45 seconds around the default 30-second process
grace. A service instance whose durable write becomes ambiguous remains poisoned, leaves
readiness, and exits nonzero for supervisor restart; it never clears its own poison. `SIGKILL`
is an incident: restart and reconcile by the same full-scoped idempotency key; never infer
rollback from a broken connection.

Unexpected completion or failure of the HTTP serving task is itself a fatal process condition
and exits nonzero; it is not converted into a healthy idle process. A supervisor may relaunch
only through the same complete startup reconciliation.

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

Management-bootstrap and custody rotation require an independently approved ceremony and an
implementation-supported sealed-state transition. The v1 local candidate does not establish
external key custody or authorize such a ceremony. If no repository-supported transition is
available, stop the release; do not replace mounted signing material underneath a running
process and do not edit sealed rows.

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
- For corrupt, unverifiable, ambiguous or revision-conflicting sealed state, remove the
  instance from readiness and quarantine the database copy. Do not auto-heal, select a
  convenient revision, or deserialize unverified state into authority.
- For PostgreSQL commit ambiguity, retry only through the supported idempotent operation
  boundary and read the durable operation record. Do not assume an error means no effect.
- For suspected key exposure, withdraw ingress, revoke at the external provider where
  available, preserve forensic copies under policy, and require fresh independently approved
  custody before recovery.

## Backup, restore and restart rehearsal

Take PostgreSQL backups with a mechanism that yields one transactionally consistent database
state and includes the SQLx migration table, sealed complete-service snapshot, assertions'
replay records, opaque token verifiers, current authority epochs, and exact operations. For
this v1 consumer flow, the authoritative consumer record is the
sealed complete-service state plus each exact durable operation result, which embeds the
derived manifest and complete admission provenance. Raw HTTP request inputs and submitted
evidence are not separately retained by this flow; pre-existing generic input, manifest, or
journal tables are not proof that this path wrote them. Back up the database as a complete
transactionally consistent unit, but describe and restore only the state the supported path
actually owns. Encrypt backups under external custody, restrict restore rights, record
checksums and retention, and test restoration. Never export raw tokens or protected mounted
files as application data; custody/bootstrap backup follows its separate external policy.

Replay and idempotency records are security and correctness state, not disposable cache. The
service-owned retention policy bounds token/assertion and operation state while keeping replay
horizon at least the complete accepted idempotency window. Cleanup is part of the same atomic
service/operation publication; operators must not manually delete rows to meet a storage target.

Restore into a new isolated database, never over the source. Apply no ad-hoc row edits. Start
the exact compatible image with ingress disabled and references whose digests match the
restored authority. The instance must verify migrations and sealed state before readiness.
Run deterministic read/retry/conflict/isolation checks, stop it gracefully, restart it, and
repeat the reads. Any digest, signature, revision, provenance, replay, or authority mismatch
keeps the restore quarantined.

The local process gate proves a graceful PostgreSQL container stop/start on one explicitly
named and labelled persistent volume. It verifies both the Docker-published loopback endpoint
and the container's mounted volume name byte-for-byte before and after restart, plus an
independent graceful API restart. It does not claim abrupt
PostgreSQL crash recovery or storage-corruption recovery; those require deployment-specific
failure injection, infrastructure evidence, and governed restore rehearsal.

## Rollback

An image rollback is permitted only when the older binary explicitly accepts the installed
schema/config version and sealed-state revision. Migrations and published genesis are
forward-moving; an old image is not automatically a rollback. Never down-migrate or restore
an old backup over a live database. If compatibility is unproven, keep the deployment out of
readiness, preserve the failed database for evidence, restore the last verified backup into a
new database, and repeat the governed admission process. Consumer requests accepted after the
backup require reconciliation; they cannot be declared rolled back.

### Deferred contextual-orientation release authority

Contextual orientation has no production activation path in v1. The service always emits
`propagation-not-authorized`, zero coverage, the selected candidate identity, and null technical
package, external authorization, method-release, and parameter-set lineage. Consumer input and a
local synthetic pass cannot populate those slots or authorize representative validity.

A future release must authenticate both the byte-exact technical advancement package frozen
before held-out access for `social-r1of2-d1-l4-trim2--confidence-n4-delta1of20` and separately
supplied external production authorization bound to that package digest. The latter requires a
current epoch, validity window, and active lifecycle. Absence, technical failure, digest drift,
expiry/not-yet-valid time, stale epoch, monitoring rollback, unknown control, or a rolled-back,
revoked, or deleted authorization must alert and remain abstained. Never repair these states by
editing a response, database row, fixture, mounted artifact, or consumer request.

The first preregistered synthetic execution produced no technical advancement package: its one-use
marker was consumed before a runner/adapter capability mismatch returned `CampaignFailed`. That
preregistration is terminally rejected and cannot satisfy this release boundary. The post-failure
runner repair was separately frozen and preregistered for one replacement execution. That campaign
completed but failed its frozen coverage, aggregate-harm, and worst-cell-harm requirements. It also
cannot satisfy this release boundary. A different candidate requires independent new development,
a new concealed campaign, and a passing package before external review can begin.

Monitor contextual status/reason, coverage, all lineage slots, authority freshness/lifecycle,
package digest, and direct-evidence receipt/result-byte replay equality. Alert on any `available`
response before a separately reviewed activation release, nonzero coverage while abstained,
populated authorization lineage while unauthorized, or direct-evidence change under contextual
rollback. Rollback withdraws contextual authority and caches, leaves direct admission semantics
and exact durable replay untouched, and requires a newer externally governed authorization.

## Readiness truth and release dependencies

Locally engineered candidate scope consists of durable genesis, sealed service-state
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

The approved computation boundary derives the deterministic manifest and provenance using
repository-approved rules. Propagation remains production-unauthorized, so the supported
result is the explicit typed abstention `propagation-not-authorized`, not an invented trust
score or terminal attribution. Hidden control and collusion remain observationally
indistinguishable under the available inputs. Neither limitation may be hidden by deployment
configuration, documentation, or monitoring.

The following are genuine external release-integration dependencies and are not claims of
local completion:

1. Real environment deployment evidence: image registry provenance, target PostgreSQL/TLS,
   ingress, DNS, certificate, non-rollback wall-clock/time-health controls, observability,
   backup/restore and restart rehearsal.
2. Independently governed production custody and approval for the protected custody bundle,
   genesis intent, management bootstrap and any rotation ceremony.
3. Provider/ingress integration that enforces the intended network, certificate and secret
   delivery boundaries without changing application authority semantics.
4. Independent security and privacy review, including threat model, dependency/image scan,
   tenant isolation, retention, audit/redaction and incident handling.
5. Governed release admission by accountable owners using the complete evidence packet.
6. A future repository-approved propagation algorithm if scored propagation is desired;
   until then, abstention is the production behavior.

These dependencies prevent a claim of actual production admission. They do not erase locally
passing engineering evidence, and locally passing tests do not satisfy them.
