---
type: Reference
title: Rust authentication and cryptography ecosystem snapshot — 2026-08-28
description: Dated official-source observations for Rust OIDC, OAuth, WebAuthn, session, TLS, secret-handling and password-hashing candidates.
tags:
  - references
  - rust
  - authentication
  - cryptography
status: draft
normative_stability: descriptive
mechanism_maturity: research_only
evidence_level: sourced
---

# Rust authentication and cryptography ecosystem snapshot — 2026-08-28

Versions are dated observations, not pins or proof of fitness. “Latest” excludes development/pre-release lines for selection. Crate documentation and downloaded package metadata were checked on 2026-08-28; implementation must refresh versions, advisories, maintainership, feature graphs, MSRV, unsafe/FFI and platform support.

| Component | Stable observation | Relevant documented capability | Boundary or caveat | Source |
| --- | --- | --- | --- | --- |
| `openidconnect` | 4.0.1, MIT, Rust 1.65 | Strongly typed OIDC Core messages, code + PKCE example, discovery, JWKS/ID-token verification, async HTTP seam; built on `oauth2` | Not a complete identity provider. Discovery/network behavior, route registration, issuer intention, transaction state, lifecycle and RataHQ semantics remain ours. Its enum recognizes `private_key_jwt`, but this is not evidence that the client flow implements signed client assertions. | [docs.rs](https://docs.rs/openidconnect/4.0.1/openidconnect/) |
| `oauth2` | 5.0.0, MIT/Apache-2.0, Rust 1.65 | Strongly typed RFC 6749 client flows, PKCE, revocation and async HTTP integration | Own source contains a FIXME for `client_secret_jwt`/`private_key_jwt` auth extensions. It does not select or implement RataHQ's confidential-workload server boundary. | [docs.rs](https://docs.rs/oauth2/5.0.0/oauth2/) |
| `webauthn-rs` | 0.5.5 stable, MPL-2.0, Rust 1.88 | Server-side WebAuthn passkey/security-key ceremonies | Default `attestation`; `danger-allow-state-serialisation`, `danger-credential-internals`, `danger-user-presence-only-security-keys`, preview/conditional UI and provider workarounds require explicit feature rejection/admission. 0.6.1-dev is not selected. | [docs.rs](https://docs.rs/webauthn-rs/0.5.5/webauthn_rs/) |
| `tower-sessions` | 0.15.0, MIT | Tower/Axum middleware, cookie session ID, pluggable stores and expiry mechanics | Generic key-value/session lifecycle is not RataHQ epoch/revocation/transaction authority. Default memory store is not production persistence; layered caching documents concurrent-race concerns. | [docs.rs](https://docs.rs/tower-sessions/0.15.0/tower_sessions/) |
| `rustls` | 0.23.43 stable, Apache-2.0/ISC/MIT, Rust 1.71 | TLS 1.2/1.3, no obsolete crypto by default, explicit `CryptoProvider`, AWS-LC default, Ring alternative, custom provider and FIPS feature | Defaults enable TLS 1.2 and `prefer-post-quantum`; additive Cargo features can restore options. One explicit process provider and protocol config are required. 0.24.0-dev.1 is excluded. | [docs.rs](https://docs.rs/rustls/0.23.43/rustls/) |
| `aws-lc-rs` | 1.18.0, ISC plus Apache-2.0/ISC, Rust 1.71 | Ring-compatible API over AWS-LC; standard and FIPS system variants; PQ primitives | C/assembly FFI, build tools/targets, prebuilt objects, validation scope and advisory chain need review. It is a library, not selection of AWS cloud. | [docs.rs](https://docs.rs/aws-lc-rs/1.18.0/aws_lc_rs/) |
| `secrecy` | 0.10.3, MIT/Apache-2.0, Rust 1.60 | Explicit `ExposeSecret`, non-serializing/non-debugging secret wrappers, zeroize-on-drop integration | Does not provide `mlock`, `mprotect` or immunity from copies, swap, registers, allocator, core dump, runtime or microarchitectural compromise. Deserialize can create unwrapped intermediates. | [docs.rs](https://docs.rs/secrecy/0.10.3/secrecy/) |
| `zeroize` | 1.9.0, MIT/Apache-2.0, Rust 1.85 | Compiler-resistant overwrite primitives and drop patterns | Best-effort hygiene only: moves, reallocations, stack spills, registers, caches and hardware attacks can leave copies. Complex secret types should own valid drop behavior. | [docs.rs](https://docs.rs/zeroize/1.9.0/zeroize/) |
| `argon2` | 0.6.0, MIT/Apache-2.0, Rust 1.85 | RustCrypto Argon2d/i/id and PHC password-hash integration; Argon2id default family | Parameters must be frozen and benchmarked; expensive verification is an attacker-controlled resource path. Not appropriate for lookup of already high-entropy opaque tokens. | [docs.rs](https://docs.rs/argon2/0.6.0/argon2/) |

## Standards/profile compatibility notes

- `openidconnect`/`oauth2` are candidates for the relying-party client, not evidence that RataHQ can safely operate an authorization server.
- `private_key_jwt`, mTLS certificate-bound tokens and DPoP need dedicated implementation/library spikes; no current candidate is admitted merely because it can parse JWT or TLS.
- A protocol library owns parsing and cryptographic verification; a RataHQ adapter still validates exact issuer, route, tenant/application, subject scope, assurance and lifecycle and returns only a bounded authentication fact.
- The generic session middleware may adapt cookies and storage calls, but only the RataHQ session module owns fixation rotation, families, epochs, root compatibility, recovery quarantine, invalidation and authorization freshness.
- rustls provider replaceability is useful decoupling, not proof of cryptographic agility. A provider change needs semantic, known-answer, interoperability, downgrade, historical-verification, rollout and rollback evidence.

## Candidate exclusions and unresolved dependencies

- No generic JWT/JOSE crate is selected. Each admitted protocol must construct mutually exclusive validation rules and prohibit decode-first/type-confused handling.
- `ring` remains the rustls provider counter-candidate if AWS-LC cannot meet a selected platform/build/custody envelope; two active providers are not the fallback.
- No KMS, HSM, vault, certificate-authority, secrets-operator, risk engine, cookie convenience crate, DPoP crate or authorization-server framework is selected.
- `rand`/`getrandom` interfaces are transitively available, but the future dependency packet must choose one OS-CSPRNG path and prove fork/startup/error behavior rather than scatter randomness calls.
- Crate popularity, documentation coverage, Rust memory safety, FIPS validation or a successful build is not protocol conformance, side-channel proof, custody proof or production readiness.
