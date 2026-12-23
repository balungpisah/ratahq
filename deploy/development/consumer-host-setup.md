# Consumer workload host setup

RataHQ answers only under `ratahq.internal`, served from the deployment host's public addresses
(`<public-ipv4>` and `<public-ipv6>`; ask the operator). By owner decision (2026-09-24) the
development edge is open to the internet (tcp/80, tcp/443, udp/443; host edge policy `open`, see
`README.md`, "Host edge firewall"), so consumers anywhere can use the consumer API. Authentication
is the boundary: the token exchange requires the registered client's signed assertion, every other
API call a scoped bearer token, and the client pins the edge root. Management routes stay
unreachable at the edge (the Caddyfile answers 404). The demo shell workbench
(`shell.ratahq.internal`) is reachable from the internet too; it has no browser authentication and
only its per-client demo rate limit (10 requests/s, burst 20) slows it down.

A consumer host no longer needs an entry in the host allowlist (`/etc/ratahq/edge-allowlist`) or
a change to the cloud firewall. Verify rather than assume: from any machine,
`check-firewall-posture.py --expect-open <public-ipv4> <public-ipv6>` must print
`EDGE_OPEN_OK`, and `check-firewall-posture.py --host` on the deployment host must print
`EDGE_FIREWALL_POSTURE_OK policy=open`. The certificate comes from Caddy's local CA; the root is
`runtime/edge-root.crt` beside the deployment (public material, not a secret).

A workload host needs exactly three things:

1. Name resolution: `<public-ipv4> ratahq.internal` (or `<public-ipv6> ratahq.internal`)
   in `/etc/hosts`, or the private DNS zone.
2. The pinned root: copy `edge-root.crt` to the host and set `RATAHQ_EDGE_ROOT=<path>` for the
   consumer process. The client then trusts that root only. Never disable certificate validation.
3. The credential the operator onboarded, with `--token-audience https://ratahq.internal/api/v1/token`.

Smoke test from the host:

```sh
curl --cacert edge-root.crt https://ratahq.internal/readyz
RATAHQ_EDGE_ROOT=edge-root.crt ratahq-consumer submit-typed-claim \
  --base-url https://ratahq.internal --credential <credential.json> \
  --input <request.json> --expected-participation-epoch <epoch> \
  --owner-presentation-grant-id <grant id>
```

Onboarded and waiting: `client-local-demo` (application `application-local-demo`).
Its private credential stays with the workload; the operator holds only the public
projection.
