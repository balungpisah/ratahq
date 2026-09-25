# oidc-egress: the IdP allowlist proxy

The operator console (`shell-operator`) shares the RataHQ container's network
namespace on the internal `backend` network, so it cannot reach the internet
and cannot join another network. Operator SSO (Phase 2+) needs exactly three
kinds of HTTPS calls to the identity provider: Discovery, token exchange, and
JWKS fetch. This proxy carries them as opaque `CONNECT` tunnels and refuses
everything else.

## Selection (Phase 1 spike)

tinyproxy 1.11.3, built from the pinned release tarball (sha256 in the
`tinyproxy-builder` Dockerfile stage) into the `oidc-egress` image. No
third-party image is trusted; the tarball hash is verified at build time.

Verified against the 1.11.3 sources (not just the docs):

- `Filter <file>` + `FilterDefaultDeny Yes` + `FilterType fnmatch` with
  literal hostnames is an exact destination allowlist, and it applies to
  `CONNECT`: `reqs.c` runs `filter_run()` on the bare host (the port is
  stripped by `extract_url`), and `filter.c` matches literals exactly under
  fnmatch. Filtering compiles in by default (`FILTER_ENABLE`, default yes
  in `configure.ac`).
- `ConnectPort 443` restricts `CONNECT` to 443 (`connect-ports.c`).
- `Allow <cidr>` restricts client subnets; the entrypoint defaults to the
  three private ranges, since only backend peers can reach the listener at
  all (no published ports).
- Tunnels are opaque bytes: the proxy terminates no TLS, so the OIDC client
  secret in the token exchange passes through undecryptable.

Residuals, accepted and bounded:

- Plain-HTTP forwarding to allowlisted hosts is possible (`ConnectPort`
  governs `CONNECT` only). Same-host whitelist still applies, and Phase 2
  pins every IdP URL to `https`, so the shell never sends plaintext.
- The filter is case-sensitive: an uppercase hostname is refused. The shell
  uses lowercase provider URLs; fail-closed either way.
- License is GPL-2.0-or-later, shipped as a separate process with its
  `COPYING` at `/usr/share/licenses/tinyproxy/COPYING`: mere aggregation
  over an HTTP interface, no derivative work.

Alternatives rejected: widening the API container (most sensitive process
gains internet), moving `shell-operator` off `network_mode` (breaks loopback
management or forces a published management port), pinned-JWKS browser
handoff (breaks on provider rotation), per-host Caddy reverse proxies (would
terminate TLS and see the client secret).

## Operation

Environment (see `compose.operator.yaml`):

- `RATAHQ_OIDC_EGRESS_HOSTS`: space-separated exact IdP hostnames. Empty
  (the default) means deny everything; the proxy still runs and refuses all
  destinations. For Google: `accounts.google.com oauth2.googleapis.com
  openidconnect.googleapis.com www.googleapis.com`.
- `RATAHQ_OIDC_EGRESS_ALLOW`: space-separated client CIDRs, defaulting to
  the private ranges. This is defense in depth; the destination whitelist
  is the real boundary.
- `RATAHQ_OIDC_EGRESS_PORT`: listener port, default 8888, must stay above
  1024 (the process runs as uid 65532).

The entrypoint (`oidc-egress-entrypoint.sh`, baked into the image) validates
every value and refuses to start on anything malformed (exit 1, reason on
stderr). It renders config under `/run/tinyproxy` (tmpfs; the root
filesystem stays read-only) and execs tinyproxy in the foreground, so
container logs show the allowlist size at boot and errors only thereafter
(`LogLevel Error`).

Health is daemon-alive plus listener-answering, independent of filter
content. Logs carry no request bodies. To rotate tinyproxy releases, bump
`TINYPROXY_VERSION`/`TINYPROXY_SHA256` in the Dockerfile and roll the image
like the others (`Rolling a new image` in `README.md` covers three images).

## Phase 1 gate evidence

Local smoke 2026-09-25 (loopback-published container, four Google hosts
allowlisted), then the host-backend rerun the same day from a one-shot
`curlimages/curl@sha256:935d9100…` container on `sabrang-development_backend`
through `oidc-egress:8888` (image `ratahq-oidc-egress:development`
`7cf6936a8040`). Both runs agreed on every case:

- Direct fetch without the proxy from the backend network → connection
  failure (the network is internal; the proxy is the only way out).
- `https://accounts.google.com/.well-known/openid-configuration` → 200.
- `https://example.com/` → proxy `403 Filtered`, tunnel closed.
- `http://accounts.google.com/` (port 80) → not tunneled (see residual).
- `https://accounts.google.com:8443/` → refused.
- `https://accounts.google.com.evil.test/`,
  `https://evilaccounts.google.com/` → refused (exact match, no suffix
  games).
- Empty `RATAHQ_OIDC_EGRESS_HOSTS` → proxy runs, all destinations refused.
- Malformed hostname in env → container exits 1 with the reason on stderr.
