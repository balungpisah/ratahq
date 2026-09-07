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
