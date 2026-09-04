# ratahq-shell

Browser-facing backend-for-frontend for RataHQ. One binary, two roles:

- **demo** (no auth, rate-limited): submit typed claims and read their dispute state.
- **operator** (bearer secret, only with the SSH tunnel): config status and
  application onboarding.

Browser → ratahq-shell → ratahq-api. The browser never talks to ratahq-api.

## What the browser may and may not see

May see: the demo page, submitted claim JSON, contribution results,
problem+json errors, the shell-generated idempotency key (response header).

Never sees: workload private keys, client assertions, RataHQ bearer tokens.
Those live only in this process and in files it reads at boot. The operator
bearer secret travels only in the `Authorization` header to the shell and is
compared in constant time. Nothing secret is logged or served.

## Env

| Var | Required | Notes |
|---|---|---|
| `RATAHQ_SHELL_LISTEN` | yes | e.g. `127.0.0.1:8890` |
| `RATAHQ_SHELL_BASE_URL` | yes | public edge origin, HTTPS (e.g. `https://ratahq.internal`) |
| `RATAHQ_SHELL_TOKEN_AUDIENCE` | yes | exact registered audience (e.g. `https://ratahq.internal/api/v1/token`) |
| `RATAHQ_SHELL_CREDENTIAL` | yes | workload credential JSON from `ratahq-consumer key generate` |
| `RATAHQ_EDGE_ROOT` | no | PEM of the private edge CA (honored by the client crate) |
| `RATAHQ_SHELL_MANAGEMENT_BASE_URL` | no | tunnel origin `http://127.0.0.1:18791`; enables operator role |
| `RATAHQ_SHELL_OPERATOR_TOKEN_FILE` | with mgmt | file holding one random secret (≥16 bytes) |
| `RATAHQ_SHELL_HTTP_TIMEOUT_SECONDS` | no | default 10, range 1–120 |

Management URL and token file must be set together or not at all. Config is
frozen at boot; bad values refuse startup. No CORS: same-origin only.

## Run against the dev stack

```sh
RATAHQ_SSH_IDENTITY=~/.ssh/<key> \
  ../../scripts/development/open-management-tunnel.sh sabrang@<development-host>
RATAHQ_SHELL_LISTEN=127.0.0.1:8890 \
RATAHQ_SHELL_BASE_URL=https://<development-domain> \
RATAHQ_SHELL_TOKEN_AUDIENCE=https://<development-domain>/api/v1/token \
RATAHQ_SHELL_CREDENTIAL=/secure/path/workload.json \
RATAHQ_EDGE_ROOT=edge-root.crt \
RATAHQ_SHELL_MANAGEMENT_BASE_URL=http://127.0.0.1:18791 \
RATAHQ_SHELL_OPERATOR_TOKEN_FILE=/secure/path/operator.token \
  cargo run --manifest-path engine/Cargo.toml -p ratahq-shell
```

Then open `http://127.0.0.1:8890/`. Bind loopback or a private address only:
the demo role submits under the shell's credential with rate limiting as its
only friction. Never expose the shell publicly.

## Routes

- `GET /`, `/static/*` — demo page (plain HTML+JS, no CDN).
- `POST /demo/contribution/typed-claims` `{ "claim": <Raya-native json>, "expected_participation_epoch": <uint64>, "owner_presentation_grant_id": <opaque-id>, "idempotency_key"? }` —
  generates a UUID-v4 hex key when absent, returns it in the `Idempotency-Key`
  response header; the distinct owner grant becomes upstream transport metadata and the response
  body is the RataHQ JSON unchanged.
- `GET /demo/contribution/claims/{claim_id}/dispute-state` — RataHQ JSON unchanged.
- `GET /operator/status`, `POST /operator/applications` — bearer secret;
  404 unless the management URL is set.
- `GET /operator/operations/{operation_id}` — bearer secret; reads one
  management operation through the tunnel, JSON unchanged.
- `GET /healthz`, `/readyz`.

The shell caches the RataHQ bearer token in memory and refreshes it 30 s
before expiry; a 401 drops the cache and retries the request once. The token
never leaves the process: no accessor, no log line, no disk.
Upstream problems pass through with their closed-vocabulary code
and the table's canonical status; anything else is `502 upstream-unavailable`.
