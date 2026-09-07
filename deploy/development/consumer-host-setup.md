# Consumer host setup for Raya and Rakan

RataHQ answers only on the private Hetzner network under `ratahq.internal` (`10.42.1.20`). It has
no public HTTP or HTTPS port. Verify rather than assume:
`python3 scripts/development/check-firewall-posture.py` must print `FIREWALL_POSTURE_OK`. This
sentence was untrue between 2026-09-02 and 2026-09-07, when the edge answered `/readyz` to the
open internet. The certificate comes from Caddy's local CA; the root is
`runtime/edge-root.crt` beside the deployment (public material, not a secret).

A workload host needs exactly three things:

1. Name resolution: `10.42.1.20 ratahq.internal` in `/etc/hosts`, or the private DNS zone.
2. The pinned root: copy `edge-root.crt` to the host and set `RATAHQ_EDGE_ROOT=<path>` for the
   consumer process. The client then trusts that root only. Never disable certificate validation.
3. The credential the operator onboarded, with `--token-audience https://ratahq.internal/api/v1/token`.

Smoke test from the host:

```sh
curl --cacert edge-root.crt https://ratahq.internal/readyz
RATAHQ_EDGE_ROOT=edge-root.crt ratahq-consumer submit \
  --base-url https://ratahq.internal --credential <credential.json> --input <request.json>
```

Onboarded and waiting: `client-development` (application `consumer-development`) and
`client-second-development` (application `consumer-second-development`). Their private credentials
stay with the workloads; the operator holds only the public projections.
