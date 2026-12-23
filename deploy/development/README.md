# Development deployment

This Compose stack runs RataHQ, PostgreSQL, Prometheus, Alertmanager, and a restricted HTTPS consumer
edge on one development host. It is a trial environment, not production-admission evidence.
PostgreSQL and observability traffic remain on an internal Docker network. Private client keys are
generated and retained by each workload; they never enter the repository, bootstrap document,
server, or proxy.

The host is small (2 vCPU, 4 GB, no swap), so every service declares a memory and PID
ceiling (API 1 GiB, PostgreSQL 1 GiB, Prometheus 512 MiB, Caddy 256 MiB, shell 256 MiB,
Alertmanager 128 MiB, oidc-egress 64 MiB; ~3.2 GB in total). Every container runs with a read-only root filesystem,
`no-new-privileges` and all capabilities dropped. PostgreSQL adds back only the five its
entrypoint's root→`postgres` handoff needs (`CHOWN`, `DAC_READ_SEARCH`, `FOWNER`, `SETGID`,
`SETUID`); Caddy runs as uid 65533 and binds 80/443 through the per-container
`net.ipv4.ip_unprivileged_port_start=0` sysctl, keeping `NET_BIND_SERVICE` only in its bounding set
because the image's `caddy` binary carries that file capability and cannot be executed without it.
A one-shot `caddy-volumes` job (CHOWN + DAC_READ_SEARCH, no network) hands the two Caddy volumes to
that uid on every `up`. Third-party images are pinned by digest. A runaway tenant is
killed inside its own cgroup rather than by the kernel choosing a victim. Measured steady-state use
of the release images is an order of magnitude below these ceilings;
`scripts/production-consumer/check-packaging.sh` asserts them on the rendered configuration.

## Authority rows

The authority is stored as rows. Each commit writes its entity and token rows, the signed head
(as `service_snapshots.snapshot_bytes`) and the operation in one transaction. Startup verifies
the head, every row, the row set and the tokens before it serves anything; any failure refuses
the start and names the failing check.

The `authority_integrity` custody secret is mandatory: without it the service does not start.
Do not change or remove it while the database holds rows; the rows would no longer verify.
The composite-snapshot secrets `identity_snapshot` and `registry_snapshot` are retired; a
custody bundle that still names either is refused by name until the key is removed and the
bundle's digest is repinned in `runtime.json` (the 2026-11-11 entry under "Stored-format
cutovers start a fresh ledger" below gives the exact step). The head in `service_snapshots` is at most 4,096
bytes (migration 0010). Migration 0011 stamps each operation receipt with its commit's
revision; a receipt stored before it refuses start-up (`operation-revision`) until the
database is initialised again. Migration 0012 drops the unused `rosters`, `snapshots`,
`manifests` and `artifacts` tables and the journal rows without a tenant; the `migrate`
service applies it while the API is stopped.

A database written before this change (a composite snapshot, or the dual-write rows of the
previous build) does not start and names re-initialisation. Initialise the development
database again; nothing is migrated. An integrity failure on a current database needs
investigation and recovery from a consistent backup with its matching custody bundle.

## Business history and applicant status

The API records committed business actions and retains registration status independently of
shorter operation-replay retention. Set `RATAHQ_HISTORY_RETENTION_SECONDS` in the Compose
`.env` to override the default 31,536,000 seconds (365 days); the supported range is 1 through
315,360,000 seconds. Invalid values refuse startup. Expired history is hidden immediately,
with bounded physical cleanup on writes. The original downloaded applicant credential file
proves access to pending, approved, refused or expired registration status; it is never uploaded.

Upgrade through the embedded additive migrations 0002 and 0003 and the matching runtime grants.
Migration 0003 preserves history pagination positions after retention removes all prior events.
Recoverable older operations are marked with backfill provenance; pruned actions cannot be
recreated. Keep a history-writing backend during a UI rollback. See the
[browser remediation rollout](../../audit/2026-09-28/browser-remediation/ROLLOUT.md) for the
backup, restore, rollout and rollback sequence.

## Edge policy

Compose publishes the edge on the host's public address (`0.0.0.0` and `[::]`, tcp/80, tcp/443,
udp/443). By owner decision (2026-09-24) the development edge is open to the internet so
consumers anywhere can use the consumer API: the host edge policy is `open` (see "Host edge
firewall" below) and authentication is the boundary. The `allowlist` policy, which drops those
ports on the public interface for every source not listed in `/etc/ratahq/edge-allowlist`,
remains selectable. Management routes stay unreachable because the Caddyfile proxies only the
routes below and answers everything else with 404. The demo shell (`shell.<name>`) is reachable
from the internet as well; it has no browser authentication and is limited only by its per-client
demo rate limit. Workloads use a private name such as `ratahq.internal` and a certificate from
Caddy's local CA. It exposes exactly:

- `GET /healthz` and `GET /readyz`;
- `POST /api/v1/token`, authenticated by the registered client's signed assertion;
- `POST /api/v1/contribution/typed-claims`, authenticated by a scoped bearer token, an exact
  `Idempotency-Key`, `Expected-Participation-Epoch`, and `Owner-Presentation-Grant-Id`;
- `POST /api/v1/contribution/lifecycle-events`, authenticated by a scoped bearer token, an exact
  `Idempotency-Key`, and `Expected-Participation-Epoch`;
- `POST /api/v1/registration-requests`, filed through the applicant-facing credential with an exact
  `Idempotency-Key`; queue reads and decisions stay management-only. At most 100 requests wait
  undecided; one still undecided 7 days after filing lapses, stops holding a slot, and drops out
  of queue reads (its filing receipt stays in the operation ledger, and the applicant may refile);
- `POST /api/v1/registration-status/challenge` and `POST /api/v1/registration-status`, a separate
  proof-only applicant status boundary. Challenge issuance is uniform and the consumed proof grants
  status lookup only; it cannot mint a workload token or recover a seed;
- `POST /api/v1/history` and `/api/v1/history/detail`, authenticated by a scoped workload bearer
  and limited to redacted committed business history;
- `GET /api/v1/passport/subjects/{subject}/projection`, authenticated by a scoped bearer token and
  bound by grant, purpose, recipient, and period query parameters;
- `POST /api/v1/passport/grants`, `GET /api/v1/passport/grants/{grant_id}`, and
  `POST /api/v1/passport/grants/{grant_id}/{withdraw,supersede,narrow}`, authenticated by a scoped
  bearer token (with `Idempotency-Key` on writes) for owner-presentation grant lifecycle;
- `POST /api/v1/passport/reliability-derivation`, `POST /api/v1/passport/room-moderation-projection`,
  and `POST /api/v1/passport/trust-opinion`, authenticated by a scoped bearer token;
- `GET /api/v1/contribution/claims/{claim_id}/dispute-state`, authenticated by a scoped bearer token;
- `GET /api/v1/access`, authenticated by a scoped bearer token, for when the caller's own access ends;
- `POST /api/v1/evidence/records`, `POST /api/v1/evidence/transitions`, and
  `GET /api/v1/evidence/platform-handle`, authenticated by a scoped bearer token (with
  `Idempotency-Key` equal to the signed wire key on writes);
- `POST /api/v1/memberships`, `GET /api/v1/memberships/{handle}`, and
  `POST /api/v1/memberships/{handle}/invitations`, authenticated by a scoped bearer token (with
  `Idempotency-Key` on writes) for application-scoped membership enrolment, inspection, and
  first-binding invitations.

Subject and claim identifiers are opaque UTF-8, including URI-shaped values such as
`example://member/<slug>/event/<n>`. HTTP clients percent-encode each value as one path segment
(`:` kept, `/` as `%2F`) without changing the identifier in the JSON body. The edge matcher allows
that encoded form and the Go-decoded form where `%2F` became `/`. The retired count-based operations
path is not forwarded.

All management paths, `/metrics`, unknown paths, and unsupported methods return an edge-owned `404`.
The edge accepts at most 1 MiB per request, emits no CORS headers, and does not enable request
logging. A web browser must call a backend-for-frontend such as a consumer application's own
backend or `ratahq-shell`; it must never hold a workload's private key or RataHQ bearer token.
`../../scripts/development/check-edge-route-contract.sh` derives the API allowlist from
`api/production-consumer-v1/openapi.json` and traverses disposable Caddy handlers with mock
upstreams (Docker required). That mock sentinel is not T02 acceptance. Live policy checks and
the real Caddy→API→shell journey run as part of the local smoke and T02 harness below.

RataHQ has no host port. An operator can reach management through an SSH tunnel without
making it public. The helper resolves the current private container address and opens only a local
listener:

```sh
RATAHQ_SSH_IDENTITY=~/.ssh/<key> \
  ../../scripts/development/open-management-tunnel.sh <user>@<development-host>
ratahq-consumer onboard \
  --base-url http://127.0.0.1:18791 \
  --token-audience https://<development-domain>/api/v1/token \
  --credential /secure/path/manager.json \
  --application-id <preapproved-application-id>
```

The local HTTP exception exists only at the SSH tunnel listener. `ratahq-consumer` requires HTTPS
for every non-loopback origin. The explicit token audience remains the registered public HTTPS
token URL even though the management request travels through the tunnel.

## Workload onboarding

1. The consumer runs `ratahq-consumer key generate` and retains the resulting mode-0600 private
   credential outside the repository and deployment host.
2. The consumer gives the operator only `ratahq-consumer key public` output. Its 32-byte public
   `verifying_key` array is already in the bootstrap contract's exact JSON representation.
3. The operator reviews that public key and application coordinates, includes them in one exact
   approved bootstrap package, and deploys the matching bootstrap digest.
4. Through the SSH tunnel, the operator activates that preapproved package with `onboard`.
5. The consumer uses its own credential with `submit` and `get` against the public HTTPS origin.

This is deliberately not self-service registration: generating a key proves key custody but does
not grant authority. Consumer services call these commands through their backends; no frontend
is required for service-to-service integration, and browser code must not receive these credentials.

## Demo shell

The `shell` compose service runs `ratahq-shell` in its demo role behind a second Caddy site,
`shell.<domain>`, on the same private network. It holds one onboarded workload credential
from `RATAHQ_SHELL_CREDENTIAL`, pinned to the edge root like any workload. It is never the manager
credential, and the container sets no management variables, so the operator role does not exist
in the cloud. The shell edge forwards only:

- `GET /` (landing, zero scripts), `/static/*` (the shell serves `app.js` and `app.css`),
  `/healthz`, and `/readyz`;
- `GET /workbench` (integration workbench document and `app.js` surface);
- `GET /join`, `POST /join/requests`, `POST /join/status/challenge`, and `POST /join/status`
  (self-service filing and credential-file status proof; the shell serves `join.js`);
- `GET /consumer`, `GET /consumer/config` (approved-consumer console; the shell serves
  `consumer.js`; both pages share the wrapped `/static/noble-ed25519.js` bundle);
- `POST /consumer/verify`, `/consumer/typed-claims`, `/consumer/lifecycle-events`,
  `/consumer/projection`, `/consumer/dispute-state`, `/consumer/history`,
  `/consumer/history/detail`, `/consumer/memberships`, `/consumer/memberships/inspect`,
  `/consumer/evidence/platform-handle`, `/consumer/evidence/records`,
  `/consumer/evidence/transitions`, `/consumer/passport/grants`,
  `/consumer/passport/grants/inspect`, `/consumer/passport/grants/withdraw`,
  `/consumer/passport/grants/supersede`, `/consumer/passport/grants/narrow`, and
  `/consumer/passport/trust-opinion` (one caller-signed assertion per call,
  exchanged once);
- `POST /demo/contribution/typed-claims`;
- `POST /demo/contribution/lifecycle-events`;
- `GET /demo/contribution/claims/{claim_id}/dispute-state`;
- `GET /demo/passport/subjects/{subject}/projection`.

Subject and claim IDs are percent-encoded as one path segment. Passport queries preserve the
grant, purpose, recipient, period, and optional cursor/limit bindings. `/operator`, `/operator/*`,
`/metrics`, `/api/v1/token`, retired `/demo/trust` paths, and unsupported methods remain edge-owned
404s without CORS. Verify with:

```sh
DEVELOPMENT_EDGE_CA=runtime/edge-root.crt \
DEVELOPMENT_RESOLVE=shell.<domain>:443:<public-ipv4> \
  ../../scripts/development/check-shell-edge-policy.sh https://shell.<domain>
```

Compose interpolation requires `RATAHQ_MIGRATION_PASSWORD`, `RATAHQ_RUNTIME_PASSWORD`, and
`DEVELOPMENT_DOMAIN`. Missing values fail `docker compose config` with those names.
`RATAHQ_POSTGRES_SUPERUSER_PASSWORD` is optional and read only when the data volume is first
initialised: empty or unset gives the `postgres` bootstrap superuser a random password that no
operator file records; it remains in the postmaster's environment inside the container. The
official image's `pg_hba.conf` trusts the local socket and loopback TCP (`127.0.0.1`, `::1`)
without any password, so whoever can exec into the container is superuser
(`docker compose exec postgres psql -U postgres`); the password guards only connections from
other containers on the backend network.
`RATAHQ_SHELL_CREDENTIAL` is optional for config: empty or unset mounts the tracked nonsecret
fixture `fixtures/shell-credential.compose-config.json` so admission `check-engineering.sh` can
render the complete stack in an empty operator environment. That fixture is not a credential;
`ratahq-shell` refuses it at boot. Runtime `up` of the demo shell still needs a real mode-0600
workload credential path.

Required untracked inputs beside `compose.yaml` for a running stack:

- `.env` containing random `RATAHQ_MIGRATION_PASSWORD`, `RATAHQ_RUNTIME_PASSWORD`,
  the `DEVELOPMENT_DOMAIN`, and `RATAHQ_SHELL_CREDENTIAL` (host path to the demo
  shell's workload credential, mode 0600);
- `runtime/` containing `runtime.json`, `genesis-plan.json`, `custody.json`, and
  `management-bootstrap.json` with matching digests.
- workload credential files outside the deployment host. `ratahq-consumer key generate` creates a
  new mode-0600 credential and prints only its public registration projection.

Start or update the stack with:

```sh
docker compose build migrate shell
docker compose up -d
docker compose ps
curl --fail --silent --show-error --cacert runtime/edge-root.crt "https://${DEVELOPMENT_DOMAIN}/readyz"
DEVELOPMENT_EDGE_CA=runtime/edge-root.crt \
  ../../scripts/development/check-edge-policy.sh "https://${DEVELOPMENT_DOMAIN}"
```

Export the edge root once after the first start and keep it beside `runtime/`; it is public
material, not a secret:

```sh
docker compose cp caddy:/data/caddy/pki/authorities/local/root.crt runtime/edge-root.crt
```

The first PostgreSQL initialization bootstraps as the `postgres` superuser and
`create-runtime-role.sh` creates two login roles: `ratahq_migration` (NOSUPERUSER, NOCREATEDB,
NOCREATEROLE; owner of the `ratahq` database and its `public` schema) and `ratahq_runtime`
(NOINHERIT, no attributes). It also revokes PUBLIC `CONNECT`/`TEMPORARY` on `postgres` and
`template1`. The migration container applies embedded migrations as `ratahq_migration`, and the
one-shot grant container (also `ratahq_migration`) revokes PUBLIC `CONNECT`/`TEMPORARY` on the
`ratahq` database, grants the runtime role `CONNECT`, removes schema creation rights and grants
only the runtime table contract before RataHQ starts. Runtime readiness refuses a login that
holds any forbidden table or column privilege (including PostgreSQL 17 `MAINTAIN`), database
`CREATE`, membership in any role, ownership of any object, or EXECUTE on any
function other than the two migration functions (including any SECURITY DEFINER function).

Volumes initialised before 2026-09-24 bootstrapped with `ratahq_migration` as the superuser.
PostgreSQL refuses to demote a bootstrap superuser (`ALTER ROLE ratahq_migration NOSUPERUSER`
fails with "The bootstrap superuser must have the SUPERUSER attribute"), so such a volume is
converted only by the clean cut in `operations/clean-cut-deployment.md`; the same release
changes the embedded migration checksum, so the new image refuses the old ledger anyway.

### Operator console

The public `shell` keeps no operator role; `check-compose-config.sh` enforces that. The operator
console (`GET /operator`) runs in a second, opt-in shell process from `compose.operator.yaml`. It
joins the RataHQ container's network namespace, so management is its loopback origin, and it holds
the manager credential. Caddy routes `operator.<domain>` to it; the SSH tunnel stays available as
the fallback when the edge is closed:

```sh
openssl rand -hex 32 > /secure/path/operator-token && chmod 600 /secure/path/operator-token
RATAHQ_SHELL_OPERATOR_CREDENTIAL=/secure/path/manager.json \
RATAHQ_SHELL_OPERATOR_TOKEN_FILE=/secure/path/operator-token \
  docker compose -f compose.yaml -f compose.operator.yaml up -d shell-operator
```

Dispute reads use the manager credential and require the claim's application ID. The operator
shell does not hold or fall back to a workload credential. Both credential and operator-token
files are mode 0600.

```sh
# From the operator workstation, with the Caddy root trusted (same pinned root as workloads):
# browse https://operator.<development-host>/operator and log in once with the token.
# Tunnel fallback:
../../scripts/development/open-management-tunnel.sh <user>@<development-host> 18890 8890
# Browse http://127.0.0.1:18890/operator and log in once with the token.
```

Login exchanges the token for a session cookie (`HttpOnly`, `Secure`, `SameSite=Strict`,
30-minute idle and 12-hour absolute expiry); the token is never stored by the page. Login is
per-client rate-limited (burst 5, one per minute; an IPv6 client is keyed by its /64), and
cookie-authenticated writes send a
per-session CSRF token. Scripts keep using the `Authorization: Bearer` header, which the
operator gate still accepts.

Single sign-on (optional) adds a sign-in button beside the token form. The shell
speaks generic OpenID Connect (authorization code plus PKCE) to the configured
issuer; provider traffic traverses the `oidc-egress` allowlist proxy (see
`oidc-egress.md`), because the console process has no internet egress. Six
variables enable it, all-or-nothing, and boot refuses a partial set:

```sh
RATAHQ_SHELL_OIDC_ISSUER=https://accounts.google.com
RATAHQ_SHELL_OIDC_CLIENT_ID=<oauth-client-id>
RATAHQ_SHELL_OIDC_CLIENT_SECRET_FILE=/secure/path/oidc-client-secret
RATAHQ_SHELL_OIDC_ALLOWLIST_FILE=/secure/path/oidc-allowlist
RATAHQ_SHELL_OIDC_REDIRECT_URL=https://operator.<development-host>/operator/oidc/callback
RATAHQ_SHELL_OIDC_EGRESS_PROXY=http://oidc-egress:8888
```

The secret and allowlist files are mode 0600. The allowlist holds one
`issuer subject` pair per line (`#` comments allowed); every line's issuer
must equal `RATAHQ_SHELL_OIDC_ISSUER`, and subjects outside it are refused
after a successful provider login. The redirect URL must match the OAuth
client's registered callback exactly, and the proxy's
`RATAHQ_OIDC_EGRESS_HOSTS` must list the provider's hosts (for Google:
`accounts.google.com oauth2.googleapis.com openidconnect.googleapis.com
www.googleapis.com`). Successful SSO mints the standard session cookie;
token login and the tunnel fallback keep working, including while the
provider is unreachable. SSO keeps no pending-login table: the `state`
sent to the provider is authenticated under a per-process random key and
the PKCE verifier and nonce are derived from it, so abandoned logins from
any number of sources cannot block another operator's sign-in. A login
must return within 10 minutes and from the same `shell-operator` process;
a recreate in between means starting over.

Persist both paths in `.env` (like `RATAHQ_SHELL_CREDENTIAL`) so later compose invocations do not
need them inline. The `shell-operator` image builds from the repository root, so sync `Dockerfile`
and `engine/` to the host before building — the deployment checkout is a file copy, not a clone.

Both files are mode 0600 and readable by uid 65532. Recreate `shell-operator` whenever `ratahq`
is recreated, because a shared network namespace does not follow a replaced container. Rotate the
operator bearer by replacing the token file and recreating `shell-operator`; a restart does not
re-read it because `.env` paths resolve at creation. Recreating also ends every browser
session (sessions are memory-only), so rotation logs the console out everywhere by construction.
To retire the console, `stop`/`rm`
`shell-operator` — nothing else changes.

Exposure: `shell-operator` listens on `0.0.0.0:8890` inside the RataHQ network namespace so
Caddy (`operator.<domain>` → `ratahq:8890`) and the tunnel can reach it, which means any peer
on the backend network can reach `:8890` too. Only
`/operator/*` (operator bearer required), `/operator`, `/static/*`, `/healthz`, and `/readyz`
answer there. The overlay sets `RATAHQ_SHELL_DEMO_ROUTES=disabled`, so the unauthenticated `/demo/*`
routes and the workbench page are absent (`404 not-found`) and the manager credential is used only
behind the operator bearer. Do not remove that setting.

### Public tenant site

The landing page, join, and approved-consumer console are servable on a
public name (`PUBLIC_HOST`, for example `ratahq.org`) while the workbench
and the demo surface stay private:

- DNS: an `A` record for the apex (and `www`, which only redirects to the
  apex) pointing at the host. In Cloudflare use DNS-only (grey cloud):
  proxying would terminate TLS in front of Caddy and hide visitor IPs from
  the filing limiter.
- Set `PUBLIC_HOST` in the host `.env` (nonsecret, beside
  `OPERATOR_PUBLIC_HOST`); without it the site keeps the unroutable
  `public.invalid` default and stays a single effective site.
- Unlike the `.internal` sites, the public block carries no `tls internal`:
  Caddy issues a public certificate automatically on first request. The
  route checker refuses the config if `tls internal` ever appears there.
- Paths outside the public allowlist (`/workbench`, `/demo/*`,
  `/operator*`, `/api/*`, `/healthz`, `/metrics`, unknown routes) get a
  friendly edge-owned HTML denial, never the shell. Join filings from the
  internet land in the operator queue under the existing per-client limiter
  (burst 3, one per ten minutes); approval stays human.

Verify after DNS resolves:

```sh
bash scripts/development/check-public-edge-policy.sh https://ratahq.org
# PUBLIC_EDGE_POLICY_OK
```

### Local smoke

From the repository root:

```sh
scripts/development/local-stack.sh
# Leave the authenticated stack running for browser/API journeys:
LOCAL_STACK_KEEP=1 scripts/development/local-stack.sh
```

Requires Docker, Compose 2.24.4+ (`!override` port replacement), Python 3, and curl. The script uses
a unique project and image tags, a scratch deployment mirror, generated random database passwords,
and fresh `ratahq-api init` material. It migrates/grants PostgreSQL, onboards the demo application
through the API container's loopback management listener, exports Caddy's local root, starts the
shell, and runs both live edge-policy checks. It does not read the development `.env` or `runtime/`.

The T02 real-process contract is a separate disposable chain that reuses the already-built
`ratahq:development` and `ratahq-shell:development` images rather than rebuilding:

```sh
scripts/development/check-real-edge-journey.sh
```

The harness migrates and grants PostgreSQL, provisions the demo membership through
`ratahq-api seed` before starting the API writer, and uses the returned canonical
handle for every accepted claim and projection. An authenticated opaque subject
alias is refused; opaque claim identifiers still traverse both edges unchanged.
It prints `REAL_EDGE_JOURNEY_OK` after token exchange, authenticated claim/lifecycle
submission, grant-bound projection, dispute query, shell submit and shell dispute
query, and handler typed refusals. It then prints `EDGE_DENIALS_OK` after the live
`check-edge-policy.sh` / `check-shell-edge-policy.sh` probes. Cleanup checks that
every container running before the harness started remains running. The mock
`DEVELOPMENT_EDGE_ROUTE_CONTRACT_OK` check is not that acceptance.

Only Caddy and the shell publish loopback ports; neither the API nor PostgreSQL is host-published.
The browser URL is **loopback HTTP**; shell → Caddy → API uses TLS to Caddy with the pinned root,
then the private container network to the API. `DOMAIN` defaults to `ratahq.local.test`;
`LOCAL_EDGE_PORT` optionally selects an available port in 1024–65535 (otherwise one is selected).
Prometheus and Alertmanager are disabled in this smoke stack.

Standard output is one summary JSON containing URLs, ports, bootstrap demo coordinates, onboarding
operation ID, credential/root paths, and the exact teardown command. Logs and both policy OK markers
go to standard error. Unless `LOCAL_STACK_KEEP=1`, those paths and resources are removed on exit.
Failures also clean up only this project. Kept stacks print the teardown command and save the
summary at `<scratch>/development/local-stack-summary.json`.

Bootstrap requires a nonexistent output directory, so initialization mounts a scratch parent.
Only generated runtime file-reference paths are relocated to Compose's mount paths; pinned digests
are unchanged. Nonsecret configuration copies are mode 0644 for container readers; manager/demo
credentials remain mode 0600 owned by UID 65532. Docker must support bind-mount ownership changes
(including Docker Desktop's file-sharing translation); a refusal never falls back to tracked inputs.

### Local stress

```sh
LOCAL_STACK_KEEP=1 scripts/development/local-stack.sh > summary.json
scripts/development/stress-local-stack.py summary.json --workers 32 --write-seconds 90 --subjects 64
```

The stress tool bypasses the shell (its demo limiter is a feature) and drives the API through Caddy
with pinned TLS: every worker exchanges the demo credential for its own bearer token and then submits
typed claims spread over `--subjects` subjects, pages the Passport, and replays one idempotency key
from many senders at once. It samples container memory/CPU and edge readiness during the run and
fails if any 5xx appears, if a replay produced more than one effect or a divergent replay was not
refused, if any subject's Passport does not account for every accepted admission, if readiness
dropped, if a container restarted, if the API exceeded half its ceiling, or if write throughput
decayed as the ledger grew (last third of a ≥60 s write phase below 60% of the first third).
Passport reads must all succeed, sustain at least `--min-read-rps` (default 32/s), and stay
within `--max-read-p95-ms` (default 1000 ms). Empty or refused read phases fail those checks;
thresholds are included in each report. These are local regression gates, not a production SLO.
Use `--subjects 1` on repeated runs against the same kept stack to measure a growing dense
subject; retain each report and its `passport_active_total`, rather than comparing only elapsed
write durations. Requires the `cryptography` Python package.

Measured 2026-09-06 on an M1 Pro with 32 concurrent writers, after contribution rows and the
idempotency ledger moved out of the sealed snapshot: token exchange p50 148 ms; admissions 106/s
flat across 90 s (per-10 s buckets 86–123/s, p50 281 ms, p99 711 ms) reaching 9,675 signals while
the sealed snapshot stayed at 63 KB (revision 9,712; 9,675 contribution rows and 9,676 operation
rows live in their own tables). Peak API RSS 33 MiB. Commits no longer re-seal claim history.
The first DB-backed read cut regressed dense Passport reads to 2.8/s at roughly 10,000 claims
because it transferred and decoded the whole subject for every page. The first indexed correction
(`53285eb`) fetched only `limit + 1` payloads but still scanned current metadata for counts and
serialized reads with writes. Its three dense profiles reached 8,557, 16,953 and 26,548 active
claims during reads: 48.2–53.6 reads/s and p95 729–767 ms.

The current cut transactionally maintains exact radix16 temporal counts and eligible-key
memberships alongside the latest metadata pointer. An arbitrary inclusive unsigned-64-bit period
has at most 466 disjoint cover nodes; count lookups no longer scan the subject's current claims.
Each node seeks directly past the byte-ordered cursor and contributes at most `limit + 1` eligible
keys. The global merge precedes payload fetching, so only `limit + 1` payloads are transferred
and decoded. Metadata candidates are bounded by `cover_nodes * (limit + 1)`, not just the page
size. A separate GiST consent-overlap lookup preserves grant existence even when every matching
claim is ineligible or confidential.
Store connections set PostgreSQL `jit=off`: a wide custom plan must not compile LLVM code for
these bounded indexed probes. This is the runtime session profile, not benchmark-only tuning.
Serving sessions also start with `statement_timeout=15s`, `lock_timeout=2s` and
`idle_in_transaction_session_timeout=10s`, and a request waits at most 5 s for a pooled
connection. The slowest measured whole-request p99 is 628.7 ms (1M-claim Passport read) and the
worst saturated write 2.3 s, so a timeout is an anomaly. Statement (SQLSTATE 57014), lock
(55P03) and idle-in-transaction (25P03) timeouts are not retried and fail the operation closed.
The migration-only process keeps PostgreSQL's unbounded session defaults; its connection
acquisition is bounded at 5 s like the serving pool's.

The API holds its service mutex only for preparation and final authorization. SQL and bounded
payload decoding run outside it. Finalization resamples trusted time, checks current authority
and health, and requires the database snapshot revision to lie between the prepared and current
local revisions. Coherent older data from an overlapping local write is allowed; stale authority,
a different service instance, a revision below the prepared revision, or an externally advanced
database fails closed. This does not detect a whole-database rollback across process restarts.

This trades storage and transactional write work for bounded reads: each eligible current claim
has 17 temporal memberships, with exact count deltas coalesced across a write batch. Membership
rows store only the eligible key; payload sequence is read from current metadata. Ancestor rows
are inserted or deleted only when eligibility, activity, or partition changes. Historical
claim versions remain immutable. Measured profiles, write costs and remaining limits are recorded
in `audit/2026-09-05/remediation/CLOSE-05-operational-evidence.md`.

To reproduce storage-scale profiles, set `RATAHQ_BENCH_DATABASE_URL` to a disposable PostgreSQL
database whose login can create schemas, then run:

```sh
cargo run --manifest-path engine/Cargo.toml --release -p ratahq-store-postgres \
  --example passport_scaling -- --rows 100000,1000000 --workers 32
```

The example populates through the production Store transaction, checks exact counts and page
contents during lifecycle churn, and reports batch-write rate, single-transition latency,
table/index bytes and WAL volume. Its deterministic 1,792-byte opaque payloads are storage fixtures, not HTTP
admissions. It creates its own schema and drops it by default; `--keep-schema` retains it for
execution plans. Read gates remain 32/s and 1,000 ms p95. Use the HTTP stress tool separately
to exercise authentication, API locking, domain decoding and the pinned-TLS edge.

### Chaos drill

`scripts/development/drill-chaos-battery.py` is an opt-in drill, not a gate. It drives mixed
read/write load through the edge of a development consumer stack while it injects backend faults
(API SIGKILL, Postgres restart, 30 s API↔Postgres partition, 40 s API freeze, restart loop). After
each phase it checks readiness, exact-byte replay of every non-200 write key, Passport accounting,
one byte-identical replay, one divergent 409, and container logs for panics. It kills and restarts
containers, so point it only at a development stack with a throwaway ledger. The script docstring
lists every flag; `--help` prints them.

```sh
scripts/development/drill-chaos-battery.py --ssh-target <host> --edge-host <edge-name> \
  --edge-ca <edge-root.crt> --credential <demo-credential.json> \
  --bootstrap <bootstrap-summary.json> --evidence /tmp/chaos-evidence.json
```

## Rolling a new image

The host holds only `deploy/` and `scripts/development/`, not a checkout, and has no swap, so the
images are built elsewhere for `linux/amd64` and shipped by digest-preserving save/load. Three
images roll together: the runtime (`ratahq:development`, default target), the demo shell
(`ratahq-shell:development`, target `shell`), and the IdP egress proxy
(`ratahq-oidc-egress:development`, target `oidc-egress`; see `oidc-egress.md`).

```sh
docker buildx build --platform linux/amd64 -t ratahq:development --load .
docker buildx build --platform linux/amd64 --target shell -t ratahq-shell:development --load .
docker buildx build --platform linux/amd64 --target oidc-egress -t ratahq-oidc-egress:development --load .
docker save ratahq:development ratahq-shell:development ratahq-oidc-egress:development | gzip -1 | ssh -i <key> <user>@<host> 'gunzip | docker load'
rsync -a --exclude=runtime/ --exclude=.env --exclude='*.example' \
  deploy/development deploy/observability deploy/sql <user>@<host>:<checkout>/deploy/
# The deployment record hashes this one .example; the exclusion above would leave it stale.
rsync -a deploy/sql/least-privilege.sql.example <user>@<host>:<checkout>/deploy/sql/
rsync -a scripts/development/ <user>@<host>:<checkout>/scripts/development/
ssh <user>@<host> 'cd <checkout>/deploy/development && docker compose up -d --remove-orphans --no-build'
```

Two roll gotchas, both bitten on 2026-09-25:

- When the operator overlay is active, the `up` above must name both files
  (`-f compose.yaml -f compose.operator.yaml`): a base-only `up
  --remove-orphans` deletes `shell-operator` and `oidc-egress` as orphans.
- `rsync` replaces the `Caddyfile` inode, and the container's read-only file
  bind still points at the old one, so `caddy reload` reports "config is
  unchanged" and keeps serving the stale matchers. After any `Caddyfile`
  change, force-recreate the edge instead:
  `docker compose up -d --no-build --force-recreate caddy`.

A released, signed image is selected without editing `compose.yaml`: set
`RATAHQ_IMAGE=ghcr.io/balungpisah/ratahq@sha256:<digest>` (and, if one is published,
`RATAHQ_SHELL_IMAGE`) in the host `.env`, pull it, and `up -d --no-build`. Never run
`docker compose build` while a digest reference is set. The deployed `compose.yaml` then stays
byte-identical to the repository file, which is what makes the deployment traceable.

After every roll, record what is running and compare it with the repository:

```sh
# On the host, from the deployment directory; <commit> is the revision the tree was shipped from.
../../scripts/development/record-deployment.sh --revision <commit>
# On a workstation:
ssh <user>@<host> cat <checkout>/DEPLOYED-REVISION > deployed-revision.txt
scripts/development/verify-deployment-record.sh deployed-revision.txt
```

`record-deployment.sh` refuses, and writes nothing, if any container runs an image other than the
one the compose files and `.env` resolve to.

Take a backup (below) before the roll, confirm the loaded image ids equal the local ones, and
verify afterwards with `docker compose ps`, the `listening` log event, all four
`ratahq_readiness` gauges at 1 on the internal `/metrics`, Prometheus `/api/v1/targets` reporting
the `ratahq` job `up`, a public `404` for `/metrics`, `check-edge-policy.sh`, and
`check-shell-edge-policy.sh`. On the host, which has no name entry for the development domain,
both checks need the origin, the edge root and a resolve override:

```sh
export DEVELOPMENT_EDGE_CA=$PWD/runtime/edge-root.crt
DEVELOPMENT_RESOLVE=<domain>:443:127.0.0.1 \
  ../../scripts/development/check-edge-policy.sh https://<domain>
DEVELOPMENT_RESOLVE=shell.<domain>:443:127.0.0.1 \
  ../../scripts/development/check-shell-edge-policy.sh https://shell.<domain>
```

### Stored-format cutovers start a fresh ledger

When a release changes the sealed record format (2026-09-05: typed claims moved from
`claim_type` to `signal_type` + `category`, and `finalized` became a required field; 2026-09-06:
contribution rows and the idempotency ledger left the sealed snapshot for their own tables, the
migration history was rebaselined to one schema file, and the sealed state format became v8), the
new build **refuses** a ledger written by the previous build at startup. All component snapshots
use padded standard base64 strings rather than JSON integer arrays. Subject participation epochs
are derived from each subject's first admitted claim row, not stored in the seal.
`contribution_records` carries `scope_key` and the post-row `chain_sha256`; Passport and dispute
reads and contribution write preflights query these database rows rather than a committed
in-memory contribution index. Startup compares the last row's sequence and chain head with the
sealed O(1) contribution chain (`length`, `head_sha256`), without replaying all rows.
This is a head check, not a full-ledger integrity audit: serving reads verify fetched byte digests
and decoded identities, but do not prove query completeness or detect an interior rewrite whose
unkeyed digest was also replaced. The database and its indexed selection remain trusted;
runtime grants prohibit updating or deleting contribution rows. The derived current projection
table has SELECT/INSERT/UPDATE, but no DELETE permission. Partitions have SELECT/INSERT; temporal
counts require SELECT/INSERT/UPDATE/DELETE; eligible memberships require SELECT/INSERT/DELETE.
The runtime may execute
only the two named invoker projection functions supplied by `deploy/sql/least-privilege.sql.example`;
their PUBLIC execution grants are revoked. No extension, sequence grant or security-definer
function is needed.
All derived changes publish inside the same fenced transaction as the immutable append,
snapshot and operation result. Full audit reads verify gapless sequences and chain continuity.
Passport counts use exact temporal summaries rather than current-claim scans. Only the bounded
page and its lookahead payload are fetched, and only the page is decoded; pages stop at 200 rows
or 1 MiB of stored claim bytes, whichever comes first, summed from stored lengths before any
payload is read; revision, grant existence, counts and
page share one statement snapshot. Confidentiality, consent/activity periods, current lifecycle
eligibility, and byte-ordered exclusive claim-ID cursors are applied inside that selection.
The temporal-table, function and index additions change the embedded migration checksum:
this is another fresh-ledger cut even though the sealed JSON wire remains v8.
Use `RATAHQ_VERSION_BASE=53285eb` to rehearse the first indexed v8 ledger against this schema.
The 2026-09-24 change that resolves projection partitions by primary key edits the same schema
file, so it is also a fresh-ledger cut.
The 2026-09-26 move from PostgreSQL 17 to 18.6 changes no schema, but a PG 17 data directory does
not start under 18, and the PG 18 image keeps PGDATA at `/var/lib/postgresql/18/docker` with the
volume mounted at `/var/lib/postgresql`. It rolls as the same fresh-ledger cut.
2026-10-22: the sealed composite moves from v8 to v9. The v9 seal carries three
component snapshots — `identity`, `registry`, and `client_authority` — bound by one
`state_binding` signature plus the durable `revision`. Custody uses independent
identity, registry and state-binding signing seeds, plus `history_cursor_secret`
for consumer history cursors and the configured evidence secrets. Retired pipeline
configuration and custody fields are refused rather than accepted as aliases. This is another
fresh-ledger cutover: a database, snapshot, runtime configuration, or custody bundle
produced for v8 is refused, not migrated — move the old `runtime/` aside, regenerate
bootstrap with `ratahq-api init`, and re-onboard every consumer package.
No backfill, in-place migration or runtime
compatibility decoder is provided.

2026-10-22: the sealed composite moves from v9 to **v10**, a further fresh-ledger
cutover. It now has four components — `identity`, `registry`, `client_authority`
(v12), and `owner_grants` (v1) — with required identity-bound owner grants and
their consent revisions owned only by the fourth component. The v7
`state_binding` domain binds all four component digests plus the durable revision.
A v9 database or snapshot cannot be upgraded in place: regenerate bootstrap with
`ratahq-api init` and re-onboard consumers against a fresh ledger. Only client
authority v12 and owner grants v1 restore; every other version is refused.
No compatibility decoder or migration path is provided.

2026-11-11: authority rows replace the sealed composite (R8 phases 5 and 6), a further
fresh-ledger cutover. `service_snapshots` holds only the signed format-11 authority head, at
most 4,096 bytes; migration `0010_authority_head_bound.sql`, applied by the `migrate` service on
`up`, adds a `NOT VALID` CHECK with that bound. The custody secrets `identity_snapshot` and
`registry_snapshot` are retired, and a custody bundle that still names either is refused by
name; `authority_integrity` is mandatory. `ratahq-api init` writes seven secrets. A database
written by an earlier build does not start and names re-initialisation. To roll while keeping
`runtime/` (and with it the manager, demo and workload credentials and the approved packages),
on the host in `deploy/development`, as the owner of `runtime/`:

```sh
python3 - <<'PY'
import hashlib, json, pathlib, secrets
custody = pathlib.Path("runtime/custody.json")
runtime = pathlib.Path("runtime/runtime.json")
bundle = json.loads(custody.read_text())
for retired in ("identity_snapshot", "registry_snapshot"):
    bundle.pop(retired, None)
# Only for a database that is being reset: a fresh secret makes existing rows unverifiable.
bundle.setdefault("authority_integrity", secrets.token_hex(32))
custody.write_text(json.dumps(bundle, indent=2) + "\n")
config = json.loads(runtime.read_text())
config["custody_bundle"]["sha256"] = hashlib.sha256(custody.read_bytes()).hexdigest()
runtime.write_text(json.dumps(config, indent=2) + "\n")
print("custody bundle repinned")
PY
```

It prints no secret value. Then reset the ledger with the backup, `down`, `volume rm` and `up`
sequence below and re-onboard every package. Regenerating `runtime/` with `ratahq-api init`
instead (see the end of this section) produces a bundle that is already correct.

`scripts/development/rehearse-version-compatibility.sh`
proves that both directions fail closed whenever the base revision (`RATAHQ_VERSION_BASE`, default
`294c4724`) carries the synthetic fixture generator; a base without it refuses the rehearsal by
name, and the roll is a ledger reset regardless:

```sh
ssh <user>@<host> 'cd <checkout>/deploy/development \
  && ../../scripts/development/backup-postgres.sh \
  && docker compose down \
  && docker volume rm sabrang-development_postgres-data \
  && docker compose up -d --remove-orphans --no-build'
```

The final backup is the record of the retired ledger; keep it off-host with its manifest. The
`caddy-data` volume is untouched, so the edge root and `runtime/edge-root.crt` stay valid. A fresh
PostgreSQL volume re-runs genesis and the initial management authority on first start, after
which every preapproved consumer package (the consumer workloads', and the shell's
`client-second-development`) is activated again through the SSH tunnel with `ratahq-consumer
onboard`; workloads keep their existing credentials and audience. Consumers then resubmit
under the current wire; a request that still carries retired field names is refused as
`malformed-request`.

`runtime/` is reused unchanged only while the bootstrap digest did not move. The 2026-09-06
release also changed `management-bootstrap.json` (the retention policy no longer carries
`max_operations`; retained operations live in the `operations` table bounded by the retention
cutoff), so a `runtime/` written by the previous `init` is refused as `configuration is invalid`.
Before starting the new image, move the old `runtime/` aside, regenerate it with
`ratahq-api init --directory runtime --public-origin https://<domain> --listen 0.0.0.0:8791` (run
as the runtime uid, as `scripts/development/local-stack.sh` does), copy `edge-root.crt` back, and
redistribute the new manager and demo credentials: the shell's `RATAHQ_SHELL_CREDENTIAL` and the operator's
`onboard` tunnel use the freshly minted files, and each consumer's approved package is
added back to the new `management-bootstrap.json` with the matching digest in `runtime.json`
before its `onboard`, exactly as in "Workload onboarding".

## Backup and restore

`../../scripts/development/backup-postgres.sh` runs on the host from cron (log in
`<backup-dir>/backup.log`) or by hand. It exports one REPEATABLE READ snapshot and
keeps that transaction open, reads every row count on that snapshot, takes one custom-format
`pg_dump --snapshot` of the same snapshot while the stack keeps serving, and streams the dump
bytes straight through age to the single public recipient in
`<backup-dir>/age-recipient.txt`. No plaintext dump file is written; the plaintext digest
is computed from the stream. Ciphertext is written under a `.partial` name and renamed only after
the whole pipeline succeeds, the manifest (checksums, data cutoff time, versions, row counts,
the image the `ratahq` container runs and the configuration digests) is written before the
ciphertext is renamed and published right after it, backup ids carry
eight random bytes, and an exclusive lock refuses a second run in the same directory. Pairs older
than fourteen days are pruned. It refuses to run without a recipient. This is a statement about
what the script writes, not a guarantee of physical erasure on the host's storage. The
decrypting identity is generated and kept off the host (`age-keygen -o
<backup-identity>`, mode 0600); a backup readable from the host it protects
does not survive losing that host. A failed run raises the `RataHQBackupFailed` page in
Alertmanager and the next successful run resolves it. It cannot report a run that never started or
was killed with SIGKILL, so still check that a new pair appears every day.
`../../scripts/development/drill-backup-restore.sh` rehearses
the whole contract against a disposable stack (concurrent writer, killed encryptor, same-second
runs, injected cleanup failure, changed configuration bytes).

Copy `ratahq-*.dump.age` and `ratahq-*.manifest.json` off the host, then rehearse recovery where
the identity lives:

```sh
../../scripts/development/rehearse-restore.sh \
  --backup ratahq-<stamp>.dump.age --manifest ratahq-<stamp>.manifest.json \
  --identity <backup-identity> --runtime-dir deploy/development/runtime \
  --record rehearsal.json
```

It needs nothing from the source host. It verifies both checksums, restores into a disposable
PostgreSQL on a private Docker network, re-applies the least-privilege grants, requires every
table's row count to equal the manifest, starts the manifest's exact image against the restored
database, waits for readiness, requires all four readiness gauges at 1, proves an unauthenticated
consumer read is refused with a typed problem, stops the process gracefully (exit 0,
`shutdown-complete`), restarts it, and requires the durable tables unchanged (startup
reconciliation may append journal entries). It then destroys the target and shreds the plaintext.

A passing run is a development rehearsal, not production evidence. The exact spawned-binary gate
covers an authenticated byte-identical read with synthetic credentials.

### Off-site copy

`../../scripts/development/offsite-sync.sh` pushes ciphertext and manifests, never the recipient
file or logs, to an rsync-over-SSH store described by `<backup-dir>/offsite.env` (mode
0600; see the script header for the four variables). It creates the remote directory, transfers,
then requires a checksum-mode dry run to report nothing left to change. Deletions are not
propagated: retention on the store is the store's policy. Add the host's dedicated public key to
the store's authorized keys, and record the store's host key in the host's `known_hosts` before
the first run. Cron chains `backup-postgres.sh && offsite-sync.sh`; until `offsite.env` exists the
second step refuses loudly in `backup.log` rather than pretending a copy left the host.

### The removals list

`operations/production-consumer-v1.md` ("The removals list") says what it is and when a start is
refused. On this stack its directory is `runtime/removals`, mounted at `/var/lib/ratahq/removals`.
To turn it on for a host that already runs:

```sh
sudo install -d -m 0700 -o 65532 -g 65532 runtime/removals
# add to runtime/runtime.json:  "removals_file": "/var/lib/ratahq/removals/removals.jsonl"
docker compose stop ratahq
docker compose run --rm ratahq removals init
docker compose up -d ratahq
```

A new host needs only the first two steps: the first start creates the list.

`../../scripts/development/copy-removals.sh` encrypts the list to the recipient in
`<copy-dir>/age-recipient.txt` and copies it to the store in `<copy-dir>/offsite.env`, in the same
form as for the off-site copy above but with its own path, and better its own store. Run it from
root's cron every few minutes: what is not copied yet is lost with the host. The file name starts
with the number of lines, so the last name in order is the newest. It raises no page when it
fails; check that new copies arrive after a departure.

To restore, decrypt the newest copy with the identity kept off the host, put it in place with
owner 65532 and mode 0600, and start the service. For the rehearsal pass it with
`--removals removals.jsonl`; the record then says how many removals were applied.

## Paging

Prometheus scrapes the internal `/metrics` endpoint, loads
`deploy/observability/alerts.yaml`, and sends firing alerts to Alertmanager. Neither service has a
host port or public Caddy route. Alertmanager's v2 API (silences, alert injection) is
unauthenticated, so it shares a network only with Prometheus: the internal `observability`
network, plus its own `alert-egress` network for the paging API. Caddy, the shell and RataHQ
cannot reach it; `check-paging.sh` joins `observability` to inject its synthetic alert.
Prometheus runs without `--web.enable-lifecycle`, so no peer can `POST /-/quit` or `/-/reload`;
apply changed rules or configuration with `docker compose restart prometheus`. Prometheus scrapes
only the RataHQ process, so `backup-postgres.sh` reports its own failure with the `amtool` inside
the Alertmanager container. The repository receiver (`deploy/observability/alertmanager.yaml`) retains alerts for
local inspection but deliberately pages nobody. The host replaces it without touching the
repository:

1. Create a bot with @BotFather, open a chat with it (or add it to a responders group) and send
   one message; read the chat id from `https://api.telegram.org/bot<token>/getUpdates`.
2. Copy `alertmanager.telegram.yaml.example` to `alertmanager.yaml` beside `compose.yaml` (mode
   0600, untracked), fill in the token and chat id, and add `ALERTMANAGER_CONFIG=./alertmanager.yaml`
   to `.env`.
3. `docker compose up -d alertmanager`, then run `../../scripts/development/check-paging.sh`.

The rehearsal validates the file with `amtool`, proves Telegram accepts the token and chat id,
injects one uniquely identified synthetic `severity=page` alert through the real Alertmanager,
waits for the group to flush, requires the alert active and no notification failure in the log,
and prints the rehearsal id. The alert resolves itself after two minutes so the resolved message
is exercised too. The receipt on the responder's phone is the part the script cannot collect;
record the rehearsal id next to it. `severity=page` repeats every 4 h until resolved;
`severity=warn` is delivered once a day, so known gaps stay visible without paging. This
development receiver still does not satisfy production admission:
that needs the assigned, accepted responders in `operations/production-admission/operations.md`
and the receipt retained in the evidence packet.

## Private name and pinned root

The edge answers on a private name, for example `ratahq.internal`, resolvable only where the
operator puts it (a workload `/etc/hosts` entry pointing at the deployment host). Under the `open`
edge policy anyone can connect to the address; the name, the pinned root and the onboarded
credential are what a working consumer needs, and authentication is what refuses everyone else.
Caddy's `tls internal` issues the certificate from a local CA that
lives in the `caddy-data` volume, so the root survives image rolls and is regenerated only if that
volume is deleted. The name is not only an edge setting: `runtime.json` carries `public_issuer`,
the process refuses to start unless the management bootstrap's `token_endpoint_audience` equals
`<public_issuer>/api/v1/token`, and a database that already holds sealed client state refuses a
bootstrap that differs from the one it was born with (`BootstrapMismatch`). Changing the name
therefore means a new ledger, not a rotation: stop the stack, remove the PostgreSQL volume,
regenerate `runtime/` with the new issuer and matching bootstrap digest, set
`DEVELOPMENT_DOMAIN=<name>` in `.env`, and start fresh. Every consumer package is consumed
again through the tunnel. Do this only on a trial host whose ledger may be discarded.

Each consumer workload host then needs three things and nothing else:

1. `<name>` resolving to the deployment host (`<public-ipv4>`), via `/etc/hosts` or a private DNS zone;
2. `runtime/edge-root.crt` installed as the only trusted issuer for that origin — pin the file in
   the HTTP client, never disable certificate validation;
3. `--token-audience https://<name>/api/v1/token` for every consumer credential; the old name
   stops working for token exchange the moment the rotation lands.

Prove the edge from a workload host, not from the deployment host:

```sh
DEVELOPMENT_EDGE_CA=edge-root.crt ../../scripts/development/check-edge-policy.sh https://<name>
openssl s_client -connect <name>:443 -servername <name> -CAfile edge-root.crt </dev/null
```

Admission evidence for "resolve from two networks" is satisfied by two distinct workload hosts
with operator-managed resolution (`/etc/hosts` or a private zone) while public resolvers fail
to resolve the name. Moving the edge behind a public issuer later means: replace `tls internal`
with the public issuer, point a public record at the edge, and drop the pinned root from the
workloads (the edge ports are already open under the `open` policy).

## Host edge firewall

The host applies its own edge policy and does not rely on a provider's cloud firewall, which no
repository file describes. Do not enable `nftables.service` with its stock `/etc/nftables.conf`:
it would flush Docker's chains.

### Policies

`../../scripts/development/apply-edge-firewall.sh` enforces one of two policies, named by
`RATAHQ_EDGE_POLICY` in `/etc/ratahq/edge-firewall.env` (the unit's `EnvironmentFile`; `--policy`
on the command line overrides it). Unset or empty means `allowlist`, so an install that predates
the setting keeps its behaviour; any other value is refused before a rule changes (exit 2).

- `open` (the owner decision of 2026-09-24): the edge answers
  the internet on tcp/80, tcp/443 and udp/443. Authentication is the boundary (signed client
  assertions, scoped bearer tokens, the pinned edge root) and the Caddyfile keeps management
  routes at 404. The script deletes the `RATAHQ-EDGE` jumps and chains in both families if they
  exist (exactly what `--remove` deletes), changes nothing else, and prints
  `EDGE_FIREWALL_OPEN_OK: interface=... policy=open`. It does not read the allowlist file, so the
  unit runs unchanged. The demo shell (`shell.<name>`) is reachable too; its only brake is the
  per-client demo rate limit (10 requests/s, burst 20), and see the known limit at the end of this
  section for IPv6 clients.
- `allowlist`: the chain described below; only listed sources reach the edge.

Switch with the env file and a restart of the unit (both directions are idempotent):

```sh
sudoedit /etc/ratahq/edge-firewall.env   # RATAHQ_EDGE_POLICY=open; keep any RATAHQ_EDGE_INTERFACE line
sudo /usr/local/sbin/ratahq-apply-edge-firewall --dry-run   # optional: shows what would change
sudo systemctl restart ratahq-edge-firewall.service
sudo python3 ../../scripts/development/check-firewall-posture.py --host   # EDGE_FIREWALL_POSTURE_OK policy=open
```

Rolling the open policy back means closing the edge again: set `RATAHQ_EDGE_POLICY=allowlist`,
make sure `/etc/ratahq/edge-allowlist` lists every consumer source that must keep working (an
empty file closes the edge to everyone), restart the unit (`EDGE_FIREWALL_OK ... policy=allowlist`),
then verify with `--host` and `--expect-closed` below. The env file is read, not sourced: the last
`RATAHQ_EDGE_POLICY=` line wins and a trailing comment makes the value invalid.

### Allowlist policy

`apply-edge-firewall.sh` installs one `RATAHQ-EDGE` chain per address
family, hooked first in `DOCKER-USER` (IPv4 reaches Caddy by DNAT through `FORWARD`) and in
`INPUT` (IPv6 is answered by `docker-proxy` on the host). It matches only the public interface,
the original conntrack direction and original destination port 80/443: replies to outbound HTTPS
(Alertmanager to Telegram, image pulls) and container-to-container traffic are never touched, and
traffic from the host itself or its containers to the public address does not arrive on the public
interface. Sources in `/etc/ratahq/edge-allowlist` (format: `edge-allowlist.example`; root-owned,
not group/world-writable) are let through; everything else is dropped. Wildcards are refused, and
so are prefixes wider than `/8` (IPv4) or `/32` (IPv6), since `0.0.0.0/1` plus `128.0.0.0/1` is
the whole internet, and loopback, link-local and multicast networks. A missing or invalid
allowlist installs the chain with no allowed source and exits 1, so the failure mode is a closed
edge. An interface that does not exist (`ip link show dev`) is refused before any rule changes: a
typo would otherwise exempt every real packet. The script is idempotent (`iptables-restore
--noflush` rebuilds the chain atomically; jumps are inserted only when absent), prints
`EDGE_FIREWALL_OK` or `EDGE_FIREWALL_REFUSED`, and has `--dry-run` and `--remove`.

`ratahq-edge-firewall.service` re-applies the selected policy at boot and whenever
`docker.service` restarts; its header carries the install commands. It runs from a root-owned
copy in `/usr/local/sbin`, never from this operator-writable tree. At boot there are a few seconds
between Docker publishing the ports and the unit running; under the allowlist policy only the
cloud firewall covers that window.

Removing the host layer entirely (not needed to open the edge; use the `open` policy for that), in
this order (the unit is enabled and `WantedBy=docker.service`, so `--remove` alone is undone at the
next Docker restart or reboot):

```sh
sudo systemctl disable --now ratahq-edge-firewall.service
sudo /usr/local/sbin/ratahq-apply-edge-firewall --remove   # EDGE_FIREWALL_REMOVED
```

The unit deliberately has no `ExecStop` that removes the chain: through `PartOf=` it is stopped
whenever Docker stops or restarts, and containers can keep serving while Docker restarts, so a
removing `ExecStop` would open the edge on every Docker restart.

### Verify

Verify on the host, and from a machine with both IPv4 and IPv6 connectivity (the two families are
filtered by different hooks, so probe both public addresses). `--host` reads the policy from the
same env file (or `--policy`):

```sh
sudo python3 ../../scripts/development/check-firewall-posture.py --host   # EDGE_FIREWALL_POSTURE_OK policy=open|allowlist
# open policy, from any machine:
python3 scripts/development/check-firewall-posture.py \
    --expect-open <public-ipv4> <public-ipv6>     # EDGE_OPEN_OK
# allowlist policy, from a machine NOT on the allowlist:
python3 scripts/development/check-firewall-posture.py \
    --expect-closed <public-ipv4> <public-ipv6>   # EDGE_CLOSED_OK
```

`--expect-closed` is not meaningful under the open policy (the edge is supposed to answer, so it
exits 1); `--expect-open` is its counterpart and exits 1 unless tcp/443 accepts on every address.
Both exit 2 (`EDGE_FIREWALL_POSTURE_INCONCLUSIVE`) when the probe cannot leave the machine (no
route for that family); that is not a pass. A vantage point whose IPv6 is silently broken
upstream looks like a DROP, so confirm it has working IPv6 first (e.g. `curl -6
https://example.com`).

Under the open policy `--host` refuses any `RATAHQ-EDGE` chain or any jump to it in either family
(a half-removed allowlist is neither policy) and still refuses any other Docker port published on
a non-loopback address. Under the allowlist policy `--host` refuses unless the chain is the first rule of `INPUT` and `DOCKER-USER` (and
`DOCKER-USER` first in `FORWARD`) and contains exactly the rules the apply script renders: the
exemption for every interface except the public one (`--interface`, else the IPv4 default-route
interface), per edge port allow rules for allowlisted sources followed by the `DROP`, then the
final `RETURN`. Any other rule in the chain, in either family, is refused. It also refuses any
other Docker port (or port range) published on a non-loopback address. `scripts/development/test-edge-firewall.sh` proves the
behaviour in a disposable privileged Ubuntu 24.04 network-namespace simulation.

Known limit: IPv6 clients reach Caddy through `docker-proxy`, so Caddy (and the shell's demo rate
limiter behind it) sees them as the Docker gateway address, not their own.
