# Vendored browser cryptography

`noble-ed25519-1.2.6.js` is the browser bundle for in-page credential
generation on the self-service join page. It is vendored byte-identical so
the join page has no runtime CDN dependency.

- Package: `noble-ed25519` 1.2.6 (latest 1.x at vendoring time)
- Source URL: https://unpkg.com/noble-ed25519@1.2.6/index.js
- SHA-256: `876d6fcdbc2943664c0f5f01a4d877719f6a42b45f9941014d4833c4c358fa24`
- Size: 22855 bytes
- Format: bare CommonJS (`module.exports`); the page loads it with a tiny
  `exports` shim, no toolchain.

The bundle ships without host primitives; the page wires `utils.sha512`
to WebCrypto `SHA-512` and `utils.randomBytes` to `crypto.getRandomValues`,
so key generation needs a secure context (https or localhost).

Verification (2026-09-24): five random keypairs derived identically to
node:crypto (boringssl), with signatures cross-verified in both directions
(10/10). Re-verify on upgrade: `node /tmp/verify-noble.mjs` pattern above
against the new bytes before committing.
