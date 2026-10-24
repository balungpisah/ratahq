# crypto-bigint exposure review — 2026-10-24

RUSTSEC-2026-0387 affects crypto-bigint 0.5.5 in engine/Cargo.lock. The
upstream fix is >=0.7.6; this repository has NOT patched that library.
The advisory describes secret-dependent branches and states that applications
using the affected operations on **secret integers** may leak cryptographic
secrets. Source: https://rustsec.org/advisories/RUSTSEC-2026-0387.html and
https://github.com/RustCrypto/crypto-bigint/pull/1365.

The reviewed dependency closure is crypto-bigint -> elliptic-curve ->
ecdsa/primeorder/p256/p384 -> openidconnect 4.0.1 -> ratahq-shell. The exact
package identities, registry checksums and edges are in the adjacent
`2026-10-24-crypto-bigint-public-verification-graph.json` record. The separate
research-oracle lockfile has no crypto-bigint dependency.

In the checksum-pinned openidconnect 4.0.1 source, all p256/p384 uses occur
in `src/core/crypto.rs::verify_ec_signature`: an IdP public JWK's x/y
coordinates construct a VerifyingKey, then verify the public ID-token
message and signature. No secret ECDSA integer or private signing/decryption
operation reaches this dependency through the application's OIDC verifier.
The provider metadata can select ECDSA; this is NOT an RS256-only or
unreachable-code argument. HMAC client-secret authentication uses HMAC, and
the consumer Ed25519 signing path uses a separate curve25519 implementation.
No first-party crate directly depends on crypto-bigint, p256 or p384.

Disposition: a narrowly scoped non-exploitability exception for this public
signature-verification use, following the existing RSA advisory policy.
Signature validation and provider algorithm interoperability remain intact.
This does not assert that crypto-bigint is fixed or safe for secret arithmetic.
A compatible upstream openidconnect update is preferred; its upstream main
and published 4.0.1 dependency declarations reviewed today still require
p256 0.13 / p384 0.13 and their affected crypto-bigint 0.5 dependency.

`scripts/security/check_crypto_bigint_exposure.py` runs before CI's audits and
in the local verification entrypoint. While this exception exists, any new
consumer, direct dependency edge, version, registry source/checksum change,
second version, or use from the research oracle fails closed. Nine tests
cover the accepted graph and rejected boundary changes. This graph guard is
not a proof about future application call semantics: adding secret integer
operations to an existing consumer requires removing or re-reviewing this
exception. Remove the ignore entry and this dated guard requirement when a
compatible fixed dependency is adopted; cargo-audit then remains authoritative.
