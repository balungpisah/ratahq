---
type: Research Synthesis
title: Authentication and cryptography research
description: Greenfield prior-art and current-standards research selects bounded OIDC and WebAuthn profiles, opaque server-side sessions and tokens, asymmetric workload authentication, rustls, and governed cryptographic custody for RataHQ.
tags:
  - prior-art
  - authentication
  - cryptography
  - oauth
  - webauthn
status: draft
normative_stability: historical
mechanism_maturity: not_applicable
evidence_level: prior_art_supported
---

# Authentication and cryptography research

## Research packet

**Mode:** Greenfield. The repository contains frozen semantic constraints and earlier technology selections but no implementation to preserve.

**Decision question:** Which human/workload authentication protocols, session/token model, Rust TLS/crypto provider boundary and key/secret lifecycle best realize RataHQ's many-application identity-context model without allowing authentication or cryptography to become personhood, linkage, evidence, graph or disclosure authority?

**Included:** OIDC relying-party login, first-party WebAuthn/passkeys, recovery consequences, browser sessions, application/workload authentication, RataHQ-issued access material, TLS, cryptographic custody/rotation/agility and relevant Rust candidates.

**Excluded for later packets:** provider/vendor selection, RataHQ operating a public authorization server, verifiable-credential/selective-disclosure format, trust-ledger attestation signatures, cloud/KMS/HSM choice, certificate authority, ingress/termination topology, exact data-at-rest algorithm profile and production dependency admission.

**Frozen requirements at the time of this research:** exact tenant/application/provider/issuer/subject/version namespaces; explicit external-account binding lifecycle; current-state authorization and root/session epochs; PostgreSQL authority; Rust/Tokio/Axum; no implementation authorization; no authentication fact silently changing identity, evidence, graph, rating or disclosure state. The packet's then-frozen “one Subject ID per identity context rather than per human” rule was superseded on 2026-08-28: current doctrine is one canonical `SubjectId` per actual human, many application memberships per human, and explicit uncertainty/duplicate resolution. Authentication still cannot prove that uniqueness by itself.

## Search and candidate accounting

The deterministic `search_arxiv.py` client ran fixed category/term screens with `--no-widen`. The first OAuth phrase screen honestly returned zero. One permitted direct follow-up broadened only the terms and returned 11 records. The passkey screen returned 7 unique records and the crypto-agility/custody screen returned 9. The result is **27 unique verified arXiv records**, all dispositioned once in the [search ledger](../references/authentication-arxiv-search-ledger-2026-08-28.md): **6 finalists, 7 supporting/trap records, and 14 exclusions**.

Six finalists were read **full-text in three isolated reader turns**, two papers per lane. Isolation prevented the 95-page OAuth formal model, the vivid CTAP attacks or the new crypto-agility framework from monopolizing the cross-lane recommendation. Current RFC, W3C, OpenID and NIST sources then supplied normative/current status; crate documentation supplied dated implementation facts. Papers are evidence about mechanisms and failure modes, not authority to override RataHQ's constitution.

## Finalist synthesis

| Paper and read level | What was directly found | RataHQ use and limitation | Score |
| --- | --- | --- | --- |
| Fett, Küsters & Schmitz, *A Comprehensive Formal Security Analysis of OAuth 2.0*, arXiv:1601.01229v4 — **full PDF, 95 pages** | An expressive symbolic web model finds 307 credential forwarding, IdP mix-up, state leakage and naïve session-integrity attacks, then proves amended properties under explicit HTTPS, state, cookie, origin, referrer, script and issuer-intention assumptions. | Strong support for one-time issuer/client/browser-bound transaction state and callback isolation. Predates PKCE-for-all, RFC 9700, DPoP and current browser behavior; proves a model, not a crate/deployment. | 9/10 |
| Al Rahat, Feng & Tian, *Cerberus*, arXiv:2110.01005v5 — **full PDF, 15 pages** | Executable OAuth invariants found 47 flaws in ten popular Java/JavaScript libraries, including exact redirect, single-use code, client/redirect/PKCE/state, sender constraint and token-hash failures; 24 were previously unknown. | Supports independent negative tests even around a mature library. The analyzer is not Rust tooling, has false results and cannot prove deployment, crypto or RataHQ identity semantics. | 8/10 |
| Kunke et al., *Evaluation of Account Recovery Strategies with FIDO2-based Passwordless Authentication*, arXiv:2105.12477v1 — **full PDF, 12 pages** | Heuristic comparison of 12 recovery methods finds knowledge/OTP fallbacks weaken passwordless security; separately enrolled backup authenticators are the strongest deployed option considered. | Supports multiple authenticators and a separate recovery ceremony. It has no user study, studies 2021 device-bound single-factor FIDO2 and does not evaluate modern synced passkeys. | 7/10 |
| Casagrande & Antonioli, *CTRAPS*, arXiv:2412.02349v2 — **full PDF, 15 pages** | Eight CTAP weaknesses enable 11 client-impersonation/API-confusion attacks against six authenticators, including deletion, reset, lockout, tracking and DoS; certification did not cover the confused API authority. | Requires privacy-safe user handles, alternate access, explicit credential lifecycle and bounded claims. Mostly roaming-authenticator availability/privacy results; proposed countermeasures were not evaluated and RataHQ cannot fix CTAP from the server. | 8/10 |
| Näther et al., *Toward a Common Understanding of Cryptographic Agility*, arXiv:2411.08781v3 — **full PDF, 22 pages** | Systematic review defines agility as contextual changeability of cryptographic entities and separates it from versatility, interoperability and a migration event. More compatibility can expand attack/downgrade surface. | Supports narrow active profiles, inventory and controlled add/remove/enable/disable. Mixed peer/gray sources, no quality weighting and limited software examples constrain generalization. | 8/10 |
| Rameshan & Messmer, *An Assessment Framework for Application-Level Cryptographic Agility*, arXiv:2606.13425v1 — **full PDF, 13 pages** | Seven independent dimensions separate operation, creation and provider coupling; decoupling mechanism; authority; algorithm migration; and provider migration. Six prominent APIs all lack intent-based key creation and first-class cross-algorithm migration. | Supports purpose-level `CryptoCustody`, stable logical plus exact version IDs, separate rotation/algorithm/provider ceremonies and a CBOM. A new non-peer-reviewed preprint with a six-system sample; its levels are a checklist, not normative truth. | 8/10 |

### Cross-paper findings

Directly supported across the finalists:

- Protocol safety depends on the complete ceremony and application binding, not on TLS or a valid signature alone.
- Multiple providers make explicit intended-issuer state and mix-up defenses load-bearing.
- Popular libraries leave semantic validation gaps; prose obligations need negative and mutation tests.
- A weak recovery fallback becomes the effective account-security boundary.
- Passkeys remain strong phishing-resistant control proofs while endpoint, authenticator-management, availability, privacy and recovery threats remain.
- Cryptographic agility means the governed ability to change a named entity, not enabling many algorithms or providers simultaneously.
- Rotation, algorithm succession and provider relocation are different lifecycle operations.

RataHQ-specific inferences, not paper claims:

- OIDC authentication must resolve exactly one tagged external principal before an explicit create/link decision; it cannot infer a global person.
- Opaque server-side sessions and access tokens better preserve current PostgreSQL policy, revocation and root/credential epochs than self-sufficient browser JWTs for the initial system. The finalists did not compare those token architectures directly.
- The WebAuthn user handle must be random and non-global; a Subject ID, tenant, email or other correlatable identifier must not be embedded.
- The application crypto seam should accept bounded purpose/context intent, never arbitrary algorithm/provider strings or a generic `sign(bytes)`/`encrypt(bytes)` call.
- Historic ledger evidence must retain exact verification coordinates and must not be silently re-signed or semantically upgraded during migration.

## Current normative and ecosystem check

The current-source review on 2026-08-28 found:

- [RFC 9700](https://www.rfc-editor.org/rfc/rfc9700.html) is BCP 240 and the normative OAuth security baseline: exact redirects, CSRF/mix-up defenses, PKCE for public and recommended for confidential clients, no resource-owner-password grant, constrained privilege and preferably sender-constrained tokens, asymmetric confidential-client authentication and end-to-end BCP 195 TLS.
- [OAuth 2.1 draft 15](https://datatracker.ietf.org/doc/draft-ietf-oauth-v2-1/) is still an Internet-Draft expiring 2026-09-03. It is informative consolidation, not the frozen normative base.
- [OpenID Connect Core 1.0 incorporating errata set 2](https://openid.net/specs/openid-connect-core-1_0.html) defines the code-flow authentication object and issuer/subject rules; it does not define RataHQ personhood or binding.
- [WebAuthn Level 3](https://www.w3.org/TR/webauthn-3/) became a W3C Recommendation on 2026-08-25. Recency does not substitute for browser/authenticator/library interoperability evidence.
- [NIST SP 800-63B-4](https://pages.nist.gov/800-63-4/sp800-63b.html) distinguishes authentication from recovery, recognizes verifier-name-bound WebAuthn as phishing resistant, incorporates syncable authenticators and requires risk-based recovery plus notification.
- [RFC 8725](https://www.rfc-editor.org/rfc/rfc8725.html) requires callers to allowlist algorithms and bind each key to one algorithm; this supports mutually exclusive token profiles rather than a generic JWT decoder.
- [RFC 9325](https://www.rfc-editor.org/rfc/rfc9325.html) requires preference for TLS 1.3 while still permitting a correctly constrained TLS 1.2 compatibility population.
- RFC 8705 mTLS and RFC 9449 DPoP are standardized sender constraints. RFC 9700 recommends sender constraint but the deployment/client threat model must choose and operate it.

The [ecosystem snapshot](../references/rust-authentication-crypto-ecosystem-snapshot-2026-08-28.md) shows usable Rust building blocks but no crate supplies RataHQ's identity, tenant, lifecycle or authorization semantics. In particular, `openidconnect` is a relying-party/protocol building block, `webauthn-rs` contains deliberately dangerous opt-in features, `tower-sessions` exposes generic key-value session mechanics, and `rustls` provider selection can be changed by feature/configuration. Every one needs an application-owned deep seam and dependency-admission tests.

## Recommendation

Select the coherent profile recorded in the [authentication and cryptographic stack decision](../architecture/authentication-and-cryptographic-stack-decision.md):

- OIDC code flow + PKCE `S256` and exact one-time provider transaction binding for federation;
- WebAuthn L3 passkeys with user verification, multiple credentials and separate recovery;
- opaque PostgreSQL-backed browser sessions and RataHQ access tokens, stored only as keyed verifiers;
- mTLS or `private_key_jwt` for confidential application/workload clients, with sender constraint by threat class;
- rustls 0.23.x with AWS-LC as the initial TLS/provider spike baseline;
- purpose-level cryptographic custody, envelope encryption and distinct rotation/algorithm/provider migration state machines; and
- explicit secret wrappers, best-effort zeroization and no bespoke primitives or generic JWT authority.

This is one path, not a menu. It minimizes semantic duplication while leaving vendors and deployment-specific algorithm profiles replaceable. No paper proves it production-ready or uniquely optimal.

### First executable step

Do not implement the product. Build one disposable authentication slice only after implementation is separately authorized: pre-register one OIDC provider, enroll two passkeys, issue one opaque browser session, authenticate one workload and exercise one fake custody provider. Run every acceptance fault in the decision, preserve the evidence packet, then delete the slice and decide whether its dependencies may enter the product.

### Load-bearing risk

The greatest risk is **validated-credential authority inflation**: protocol code may correctly verify an ID token, passkey, certificate, client assertion or session handle and application code may then treat that success as the RataHQ identity, account link, person, role, evidence admission or current authorization. The remedy is an adapter result that contains only a bounded control fact followed by exact current-state resolution and authorization.

## Alternates considered

- **JWT browser sessions/access tokens:** familiar and horizontally verifiable, but stale embedded claims, revocation/epoch complexity, cross-token confusion and browser bearer leakage solve no initial hard requirement. Reopen only for a measured distributed-verification need.
- **Password plus TOTP as default:** broad compatibility but restores phishable shared secrets and weak recovery pressure. A compatibility password is conditional, not the starting design.
- **Email/SMS magic link or OTP recovery:** useful notice channels, but not selected as sole recovery proof because channel takeover becomes account takeover.
- **mTLS everywhere:** strong sender binding but certificate issuance, mobile/browser support, proxy termination and rotation complexity make it a confidential-workload profile, not a universal user mechanism.
- **DPoP everywhere:** useful for clients unable to use mTLS, but replay caches, canonicalization, nonce and library maturity need a dedicated gate; it remains a public-client counter-candidate.
- **`ring` rustls provider:** credible and smaller-platform alternative, but the selected AWS-LC baseline offers rustls' default/wider path and a FIPS-capable option. Provider replacement remains explicit.
- **Maximum algorithm interoperability:** rejected because compatibility is attack surface and downgrade opportunity, not agility.

## Open thread

The evidence does not choose public providers, authorization-server responsibility, mobile/public-client shapes, session/token lifetimes, passkey recovery communications, attestation exceptions, workload certificate issuer, TLS termination, KMS/HSM/vendor or the exact envelope-encryption algorithm profile. Those depend on deployment, jurisdiction and representative interoperability evidence. They must not reopen the semantic boundaries selected here.
