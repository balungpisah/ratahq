# Development deployment

This Compose stack runs RataHQ, PostgreSQL, Prometheus, Alertmanager, and a restricted HTTPS consumer
edge on one development host. It is a trial environment, not production-admission evidence.
PostgreSQL and observability traffic remain on an internal Docker network. Private client keys are
generated and retained by each workload; they never enter the repository, bootstrap document,
server, or proxy.

## Edge policy

The edge is reachable only from the private cloud network, under a private name such as
`ratahq.internal`, with a certificate from Caddy's local CA. It exposes exactly:

- `GET /healthz` and `GET /readyz`;
- `POST /api/v1/token`, authenticated by the registered client's signed assertion;
- `POST /api/v1/trust/operations`, authenticated by a scoped bearer token and an exact
  `Idempotency-Key` header;
- `GET /api/v1/trust/operations/{operation_id}`, authenticated by a scoped bearer token.

All management paths, unknown paths, and unsupported methods return an edge-owned `404`. The edge
accepts at most 1 MiB per request, emits no CORS headers, and does not enable request logging. A web
browser must call a backend-for-frontend such as Raya or Rakan; it must never hold a workload's
private key or RataHQ bearer token.

RataHQ has no host port. An operator can reach management through the Hetzner SSH allowlist without
making it public. The helper resolves the current private container address and opens only a local
listener:

```sh
RATAHQ_SSH_IDENTITY=~/.ssh/<key> \
  ../../scripts/development/open-management-tunnel.sh sabrang@<development-host>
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
not grant authority. Raya and Rakan should call these commands through their backends; no frontend
is required for service-to-service integration, and browser code must not receive these credentials.

Required untracked inputs beside `compose.yaml`:

- `.env` containing random `RATAHQ_MIGRATION_PASSWORD`, `RATAHQ_RUNTIME_PASSWORD`, and the
  `DEVELOPMENT_DOMAIN`;
- `runtime/` containing `runtime.json`, `genesis-plan.json`, `custody.json`, and
  `management-bootstrap.json` with matching digests.
- workload credential files outside the deployment host. `ratahq-consumer key generate` creates a
  new mode-0600 credential and prints only its public registration projection.

Start or update the stack with:

```sh
docker compose build migrate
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

The first PostgreSQL initialization creates separate migration and runtime roles. The migration
container applies embedded migrations, and the one-shot grant container removes schema creation
rights and grants only the runtime table contract before RataHQ starts.

## Rolling a new image

The host holds only `deploy/` and `scripts/development/`, not a checkout, and has no swap, so the
image is built elsewhere for `linux/amd64` and shipped by digest-preserving save/load:

```sh
docker buildx build --platform linux/amd64 -t ratahq:development --load .
docker save ratahq:development | gzip -1 | ssh -i <key> sabrang@<host> 'gunzip | docker load'
rsync -a --exclude=runtime/ --exclude=.env --exclude='*.example' \
  deploy/development deploy/observability deploy/sql sabrang@<host>:/opt/sabrang/ratahq/deploy/
rsync -a scripts/development/ sabrang@<host>:/opt/sabrang/ratahq/scripts/development/
ssh sabrang@<host> 'cd /opt/sabrang/ratahq/deploy/development && docker compose up -d --remove-orphans --no-build'
```

Take a backup (below) before the roll, confirm the loaded image id equals the local one, and
verify afterwards with `docker compose ps`, the `listening` log event, all four
`ratahq_readiness` gauges at 1 on the internal `/metrics`, Prometheus `/api/v1/targets` reporting
the `ratahq` job `up`, a public `404` for `/metrics`, and `check-edge-policy.sh`.

## Backup and restore

`../../scripts/development/backup-postgres.sh` runs on the host from cron (`17 3 * * *` UTC, log
in `/opt/sabrang/backups/backup.log`) or by hand. It records exact row counts, takes one
custom-format `pg_dump` while the stack keeps serving, encrypts it with age to the single public
recipient in `/opt/sabrang/backups/age-recipient.txt`, shreds the plaintext, writes a manifest
(checksums, data cutoff time, versions, row counts, compatible image and configuration digests),
and prunes pairs older than fourteen days. It refuses to run without a recipient, so no plaintext
backup can exist at rest. The decrypting identity is generated and kept off the host
(`age-keygen -o ~/.config/sabrang/ratahq-backup.agekey`, mode 0600); a backup readable from the
host it protects does not survive losing that host.

Copy `ratahq-*.dump.age` and `ratahq-*.manifest.json` off the host, then rehearse recovery where
the identity lives:

```sh
../../scripts/development/rehearse-restore.sh \
  --backup ratahq-<stamp>.dump.age --manifest ratahq-<stamp>.manifest.json \
  --identity ~/.config/sabrang/ratahq-backup.agekey --runtime-dir deploy/development/runtime \
  --record rehearsal.json
```

It needs nothing from the source host. It verifies both checksums, restores into a disposable
PostgreSQL on a private Docker network, re-applies the least-privilege grants, requires every
table's row count to equal the manifest, starts the manifest's exact image against the restored
database, waits for readiness, requires all four readiness gauges at 1, proves an unauthenticated
consumer read is refused with a typed problem, stops the process gracefully (exit 0,
`shutdown-complete`), restarts it, and requires the durable tables unchanged (startup
reconciliation may append journal entries). It then destroys the target and shreds the plaintext.

Rehearsed 2026-09-03 from a laptop holding only the ciphertext, manifest, identity, image and
runtime configuration: recovery to readiness in 4 s, data cutoff 73 s before the rehearsal began,
every step passed, and the source database was confirmed unchanged afterwards. This is a
development rehearsal, not production evidence: the off-host copy is a manual pull to one
workstation, not policy-managed storage with retention and dual control, and no workload
credential was available for an authenticated byte-identical read on real data (the exact
spawned-binary gate covers that path with synthetic credentials).

### Off-site copy

`../../scripts/development/offsite-sync.sh` pushes ciphertext and manifests, never the recipient
file or logs, to an rsync-over-SSH store described by `/opt/sabrang/backups/offsite.env` (mode
0600; see the script header for the four variables). It creates the remote directory, transfers,
then requires a checksum-mode dry run to report nothing left to change. Deletions are not
propagated: retention on the store is the store's policy. For a Hetzner Storage Box, enable SSH
support on the box, add the host's dedicated public key to its authorized keys, use port 23, and
record the box's host key in the host's `known_hosts` before the first run. Cron chains
`backup-postgres.sh && offsite-sync.sh`; until `offsite.env` exists the second step refuses loudly
in `backup.log` rather than pretending a copy left the host.

## Paging

Prometheus scrapes the internal `/metrics` endpoint, loads
`deploy/observability/alerts.yaml`, and sends firing alerts to Alertmanager. Neither service has a
host port or public Caddy route; Alertmanager joins the `edge` network for egress to the paging
API only. The repository receiver (`deploy/observability/alertmanager.yaml`) retains alerts for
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
`severity=warn` is delivered once a day, which is how the known missing contextual probe stays
visible without paging. This development receiver still does not satisfy production admission:
that needs the assigned, accepted responders in `operations/production-admission/operations.md`
and the receipt retained in the evidence packet.

## Private name and pinned root

The edge answers on a private name, for example `ratahq.internal`, resolvable only inside the
Hetzner network (`10.42.1.20`). Caddy's `tls internal` issues the certificate from a local CA that
lives in the `caddy-data` volume, so the root survives image rolls and is regenerated only if that
volume is deleted. The name is not only an edge setting: `runtime.json` carries `public_issuer`,
the process refuses to start unless the management bootstrap's `token_endpoint_audience` equals
`<public_issuer>/api/v1/token`, and a database that already holds sealed client state refuses a
bootstrap that differs from the one it was born with (`BootstrapMismatch`). Changing the name
therefore means a new ledger, not a rotation: stop the stack, remove the PostgreSQL volume,
regenerate `runtime/` with the new issuer and matching bootstrap digest, set
`DEVELOPMENT_DOMAIN=<name>` in `.env`, and start fresh. Every consumer package is consumed
again through the tunnel. Do this only on a trial host whose ledger may be discarded.

Each workload host (Raya, Rakan) then needs three things and nothing else:

1. `<name>` resolving to `10.42.1.20`, via `/etc/hosts` or the private DNS zone;
2. `runtime/edge-root.crt` installed as the only trusted issuer for that origin — pin the file in
   the HTTP client, never disable certificate validation;
3. `--token-audience https://<name>/api/v1/token` for every consumer credential; the old name
   stops working for token exchange the moment the rotation lands.

Prove the edge from a workload host, not from the deployment host:

```sh
DEVELOPMENT_EDGE_CA=edge-root.crt ../../scripts/development/check-edge-policy.sh https://<name>
openssl s_client -connect <name>:443 -servername <name> -CAfile edge-root.crt </dev/null
```

Admission evidence for "resolve from two networks" is satisfied by two distinct workload hosts on
the private network; a public resolver must fail to resolve the name. Leaving the single cloud
later means one swap: replace `tls internal` with a public issuer, point a public record at the
edge, reopen 443 in `deploy/hetzner/main.tf`, and drop the pinned root from the workloads.
