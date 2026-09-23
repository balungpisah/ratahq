# Consumer host setup for Raya and Rakan

RataHQ answers only under `ratahq.internal`, served from Contabo `154.26.135.242`.
It has no publicly reachable HTTP or HTTPS port. Two layers enforce that: the Contabo cloud
firewall (`ratahq-dev`, SSH accept only), and the host allowlist
(`/etc/ratahq/edge-allowlist`, applied by `scripts/development/apply-edge-firewall.sh`), which
drops 80/443 on the public interface from every source it does not list. A remote workload host
must be added to that allowlist (and to the cloud firewall) before it can connect. Verify rather
than assume: an external `curl -k --max-time 10 https://154.26.135.242/readyz` from an unlisted
address must time out on both public addresses, IPv4 and IPv6
(`check-firewall-posture.py --expect-closed 154.26.135.242 2407:3640:2268:1319::1`),
`check-firewall-posture.py --host` must pass on the host, and `cntb get firewall-rules` on the
attached firewall must show only the SSH accept rule. This sentence was untrue between 2026-09-02 and
2026-09-07, when the edge answered `/readyz` to the open internet. The
certificate comes from Caddy's local CA; the root is
`runtime/edge-root.crt` beside the deployment (public material, not a secret).

A workload host needs exactly three things:

1. Name resolution: `154.26.135.242 ratahq.internal` in `/etc/hosts`, or the private DNS zone.
2. The pinned root: copy `edge-root.crt` to the host and set `RATAHQ_EDGE_ROOT=<path>` for the
   consumer process. The client then trusts that root only. Never disable certificate validation.
3. The credential the operator onboarded, with `--token-audience https://ratahq.internal/api/v1/token`.

Smoke test from the host:

```sh
curl --cacert edge-root.crt https://ratahq.internal/readyz
RATAHQ_EDGE_ROOT=edge-root.crt ratahq-consumer submit \
  --base-url https://ratahq.internal --credential <credential.json> --input <request.json>
```

Onboarded and waiting: `client-local-demo` (application `application-local-demo`).
Its private credential stays with the workload; the operator holds only the public
projection.
