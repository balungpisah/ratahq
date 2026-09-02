# Development deployment

This Compose stack runs RataHQ, PostgreSQL, Prometheus, Alertmanager, and a restricted HTTPS consumer
edge on one development host. It is a trial environment, not production-admission evidence.
PostgreSQL and observability traffic remain on an internal Docker network. Private client keys are
generated and retained by each workload; they never enter the repository, bootstrap document,
server, or proxy.

## Edge policy

The public edge exposes exactly:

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
curl --fail --silent --show-error "https://${DEVELOPMENT_DOMAIN}/readyz"
../../scripts/development/check-edge-policy.sh "https://${DEVELOPMENT_DOMAIN}"
```

The first PostgreSQL initialization creates separate migration and runtime roles. The migration
container applies embedded migrations, and the one-shot grant container removes schema creation
rights and grants only the runtime table contract before RataHQ starts.

Prometheus scrapes the internal `/metrics` endpoint, loads
`deploy/observability/alerts.yaml`, and sends firing alerts to Alertmanager. Neither service has a
host port or public Caddy route. The shipped Alertmanager receiver retains alerts for local
inspection but deliberately pages nobody. Before production admission, replace it in the governed
deployment with the assigned paging receiver, send a synthetic alert through the complete route,
and retain the receiver acknowledgement in the production evidence packet.
