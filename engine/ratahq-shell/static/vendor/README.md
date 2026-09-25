# Vendored browser cryptography

`noble-ed25519-1.2.6.js` is the browser bundle for in-page key handling:
credential generation on the join page, per-action signing on the consumer
console. It is vendored byte-identical so the pages have no runtime CDN
dependency.

- Package: `noble-ed25519` 1.2.6 (latest 1.x at vendoring time)
- Source URL: https://unpkg.com/noble-ed25519@1.2.6/index.js
- SHA-256: `876d6fcdbc2943664c0f5f01a4d877719f6a42b45f9941014d4833c4c358fa24`
- Size: 22855 bytes
- Format: bare CommonJS (fills a free `exports` binding); the shell serves
  it inside an IIFE that scopes `exports` and publishes it to
  `window.nobleEd25519`, no toolchain, no inline page script. The bundle
  reads `exports` back at every call, and its top-level `const crypto`
  would otherwise shadow `window.crypto` realm-wide — never serve it
  bare and never shim-and-delete it.

The bundle detects host primitives itself (`self.crypto` for WebCrypto
`SHA-512`), so key handling needs a secure context (https or localhost).
The pages additionally require `window.crypto.subtle` before enabling
signing controls.

Verification (2026-09-24): five random keypairs derived identically to
node:crypto (boringssl), with signatures cross-verified in both directions
(10/10). Re-verify on upgrade: `node /tmp/verify-noble.mjs` pattern above
against the new bytes before committing.
