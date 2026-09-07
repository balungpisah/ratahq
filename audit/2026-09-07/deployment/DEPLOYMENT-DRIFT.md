# Deployment drift found on sabrang-dev-01 (2026-09-07)

Found while trying to fix a 404 on contribution writes. The repository was clean at
`3ac12ae`; the drift was entirely between the repository and the running host, and between
the running host and the documents describing it.

## What was actually deployed

`/opt/sabrang/ratahq` on `sabrang-dev-01` was a hand-copied tree, **not a git checkout**. It
had no revision marker of any kind, so nothing could report what was running.

- Image `ratahq:development` built `2026-09-02T23:54`. It has no `init` subcommand.
- The deployed `Caddyfile` routed `/api/v1/trust/operations` and
  `/api/v1/trust/operations/{id}` — the **retired** paths. `PLAN.md` item 30 and the T02 leaf
  both say those must not be resurrected.
- The same Caddyfile had **no** contribution, passport or dispute routes at all.

`RELEASE-DECISION.md` names tested revision `ce3b9d9` (2026-09-07). The host was five days
behind that, and no document recorded the gap because no document recorded the deployment.

## Finding 1 — the edge was open to the internet

The `sabrang-development` firewall carried three rules that no document declares and that
`deploy/hetzner/main.tf` does not contain:

```
in tcp  80  0.0.0.0/0, ::/0   Public ACME HTTP challenge
in tcp  443 0.0.0.0/0, ::/0   Public HTTPS edge
in udp  443 0.0.0.0/0, ::/0   Public HTTP3 edge
```

`https://ratahq.internal/readyz` returned `{"status":"ready"}` to a probe from an unrelated
mobile network with no credential and no SSH access. The retired
`POST /api/v1/trust/operations` returned 401 from the API, proving the route was served
rather than absent.

Four documents asserted the opposite and none of them was checked:

- `deploy/hetzner/README.md` — "no public HTTP or HTTPS rule exists"
- `deploy/development/consumer-host-setup.md` — "It has no public HTTP or HTTPS port"
- `deploy/development/README.md` — "reachable only from the private cloud network"
- `deploy/development/Caddyfile` header — "answers only on the private cloud network"

The certificate served publicly was Caddy's local CA with a twelve-hour lifetime, so the
public listener was never part of a working public design. It was drift.

Exposure bound: the deployment held no user data (9 MB; 53 journal rows, 2 operations, one
service and one registry snapshot), served no contribution write route, and required
authentication on the routes it did serve.

## Finding 2 — terraform state would have hidden it, then broken production

`terraform.tfstate` recorded **one** rule for that firewall. The live firewall had **four**.
A `tofu apply` would therefore have deleted tcp/80, tcp/443 and udp/443 as unmanaged drift,
taking the edge down, rather than reporting a security-boundary change. Applying terraform
was avoided for that reason and the rules were removed deliberately instead.

## Disposition

- The three public rules were removed 2026-09-07. `/readyz` now times out from the internet
  and still answers on `10.42.1.20`. Live rules are SSH-only again, which also reconciles the
  firewall with `main.tf`.
- `scripts/development/check-firewall-posture.py` reads the live firewall and fails closed on
  any wildcard source or any port beyond SSH. It has a `--self-test`.
- `scripts/development/check-deployed-contract.sh` asks a live deployment which routes it
  actually serves, separating a stale image from a drifted Caddyfile.
- `deploy/hetzner/README.md` and `deploy/development/consumer-host-setup.md` now name the
  check instead of asserting the posture unverified.
- The host is being rebuilt from `3ac12ae` under `operations/clean-cut-deployment.md`, which
  requires recording the deployed revision.

## What this says about the audit

Every ledger gate passed while the deployed system served retired routes to the open internet
and served none of the current contract. That is not a gap in any one ticket. It is that the
whole ledger tests the repository, and nothing tested the deployment. The two checks above are
the first that look at a running host.

CLOSE-05 recorded "deployed image and Caddyfile do not serve contribution writes" as a
PERSIST-07 measurement obstacle. It was the visible edge of this.

## Cutover executed 2026-09-07

`sabrang-dev-01` was rebuilt from `4d6132a` under `operations/clean-cut-deployment.md`.
The old tree is retained at `/opt/sabrang/ratahq-old-20260907T101140Z` for rollback, and
`/opt/sabrang/ratahq/DEPLOYED-REVISION` now records the revision and time.

Result, verified against the live host over the private network:

```
POST /api/v1/token                                SERVED (400)
POST /api/v1/contribution/typed-claims            SERVED (401)
POST /api/v1/contribution/lifecycle-events        SERVED (401)
GET  /api/v1/passport/subjects/.../projection     SERVED (401)
GET  /api/v1/contribution/claims/.../dispute-state SERVED (401)
POST /api/v1/management/applications              DENIED at the edge
DEPLOYED_CONTRACT_OK
```

The retired `/api/v1/trust/operations` and `/demo/trust/operations` now return a bare edge
404 instead of the API's 401. `FIREWALL_POSTURE_OK`, and `/readyz` times out from the public
internet while answering on `10.42.1.20`. Raya was untouched throughout: the wipe was scoped
to the `sabrang-development` Compose project, and `raya-rehearsal` kept its four days of
uptime and all three volumes.

### Four steps the runbook was missing, found by running it

Each of these broke the cutover and none was written down anywhere. They are now in
`operations/clean-cut-deployment.md`.

1. **BuildKit.** The Dockerfile uses cache mounts. The host's legacy builder refuses them and
   the `docker-buildx` package was not installed.
2. **`init` bakes its own paths.** It records `--directory` verbatim, so `runtime.json`
   pointed at `/out/runtime/custody.json` while Compose mounts the file at
   `/run/secrets/ratahq/custody.json`. The service refused with "custody bundle could not be
   read". The three paths must be rewritten to the container mount points.
3. **`init` defaults to loopback.** `listen_address` came out as `127.0.0.1:8791`, which
   passes the container's own healthcheck and still gives Caddy a 502, because Caddy dials
   across the bridge network. It must be `0.0.0.0:8791`.
4. **The shell credential is outside the tree.** `.env` points `RATAHQ_SHELL_CREDENTIAL` at
   `/opt/sabrang/ratahq/secrets/`, and the old file names a tenant and client that a clean cut
   destroys. `init`'s `demo-credential.json` has the same `{client_id, key_id, seed}` shape and
   replaces it.

A fifth, smaller trap: editing `runtime.json` does not restart a running container, so the
first fix appeared not to work until `ratahq` was restarted explicitly. And the Compose
project is `sabrang-development`, which is not derived from the directory name and is not in
`.env`, so `-p` must be passed or a second orphaned project is created.
