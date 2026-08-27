---
type: Reference
title: Authentication arXiv search ledger — 2026-08-28
description: Reproducible candidate accounting for the authentication, recovery, token and cryptographic-agility research packet.
tags:
  - references
  - arxiv
  - authentication
  - cryptography
status: draft
normative_stability: descriptive
mechanism_maturity: research_only
evidence_level: sourced
---

# Authentication arXiv search ledger — 2026-08-28

## Method

Source: arXiv export API through `/Users/laptopdp/.codex/skills/neuroarxiv/scripts/search_arxiv.py`. All screens used `--no-widen`; no search-engine result was silently substituted.

| Screen | Categories | Terms | Window / cap | Result |
| --- | --- | --- | --- | --- |
| O1 exact OAuth security phrases | `cs.CR`, `cs.SE` | `OAuth PKCE security`; `OpenID Connect attacks`; `OAuth mix-up attack`; `bearer token replay` | 15 years / 8 per category | **0**; preserved as a thin screen |
| O2 direct OAuth follow-up | `cs.CR` | `OAuth`; `OIDC`; `PKCE`; `authorization code`; `single sign-on` | 15 years / 12 | **11 unique** |
| P1 passkeys/recovery | `cs.CR`, `cs.HC` | `WebAuthn security`; `passkeys account recovery`; `FIDO2 authentication`; `syncable passkeys` | 12 years / 8 per category | 7 in `cs.CR`, 1 duplicate in `cs.HC`; **7 unique** |
| C1 crypto lifecycle | `cs.CR`, `cs.DC` | `cryptographic key rotation`; `envelope encryption key management`; `cryptographic agility`; `key compromise recovery`; `workload identity authentication` | 15 years / 8 per category | 8 in `cs.CR`, 1 in `cs.DC`; **9 unique** |

No further widening was performed. Exact phrases caused O1's miss; O2 was the single direct follow-up permitted by the research protocol. Category/keyword search is not a complete systematic review and publication metadata says nothing about paper quality.

## Complete deduplicated disposition

**27/27 unique arXiv IDs accounted for:** 6 finalists, 7 supporting/trap records, 14 exclusions.

| # | arXiv ID | Title | Disposition and reason |
| --- | --- | --- | --- |
| 1 | `1601.01229` | A Comprehensive Formal Security Analysis of OAuth 2.0 | **Finalist — full text:** formal web threat model and mix-up/session-integrity fixes. |
| 2 | `2301.12496` | Unified Singular Protocol Flow for OAuth (USPFO) Ecosystem | Excluded: proposes a new OAuth flow rather than evaluating the selected standards baseline. |
| 3 | `1808.10624` | Role of Trust in OAuth 2.0 and OpenID Connect | Excluded: conceptual role discussion with less actionable security evidence than finalists/current standards. |
| 4 | `1801.07983` | Mitigating CSRF attacks on OAuth 2.0 and OpenID Connect | Excluded: narrower historical mitigation superseded for this decision by RFC 9700's current profile. |
| 5 | `2307.16607` | OIDC²: Open Identity Certification with OpenID Connect | Excluded: extends OIDC into end-to-end certification outside the bounded login question. |
| 6 | `2103.02579` | Exploring Privacy Implications in OAuth Deployments | Supporting: empirical evidence that provider scopes and user-visible privacy choices vary and are often opaque. |
| 7 | `1901.08960` | OAuthGuard: Protecting User Security and Privacy with OAuth 2.0 and OpenID Connect | Supporting: field evidence that relying-party defects remain common; browser protector is not the RataHQ mechanism. |
| 8 | `2001.10461` | OAuth 2.0 authorization using blockchain-based tokens | Excluded: ledger-backed tokens add machinery without satisfying RataHQ's bounded auth need. |
| 9 | `2501.14397` | Streamlining Plug-and-Charge Authorization for Electric Vehicles with OAuth2 and OIDC | Excluded: strong but domain-specific device/cross-device proposal, not the initial web/workload profile. |
| 10 | `2110.01005` | Cerberus: Query-driven Scalable Vulnerability Detection in OAuth Service Provider Implementations | **Finalist — full text:** executable invariants and real library validation failures. |
| 11 | `2603.10056` | OAuthHub: Mitigating OAuth Data Overaccess through a Local Data Hub | Excluded: user-device data-sharing mediator is outside authentication/session selection. |
| 12 | `2601.06554` | QES-Backed Virtual FIDO2 Authenticators: Architectural Options for Secure, Synchronizable WebAuthn Credentials | Supporting: exposes synchronization/custody tradeoffs; specialized QES architecture not selected. |
| 13 | `2402.12864` | A Novel Protocol Using Captive Portals for FIDO2 Network Authentication | Excluded: captive-portal protocol and 15-user study do not address RataHQ web authentication. |
| 14 | `2604.20826` | An Analysis of Attack Vectors Against FIDO2 Authentication | Supporting: recent attack survey/experiments support phishing-resistance with endpoint/CA compromise limits. |
| 15 | `2412.03277` | EAP-FIDO: A Novel EAP Method for Using FIDO2 Credentials for Network Authentication | Excluded: enterprise network EAP method is outside relying-party passkeys. |
| 16 | `2105.12477` | Evaluation of Account Recovery Strategies with FIDO2-based Passwordless Authentication | **Finalist — full text:** comparative recovery weaknesses and backup-authenticator tradeoff. |
| 17 | `2305.16758` | Fast IDentity Online with Anonymous Credentials (FIDO-AC) | Excluded: attribute-credential extension belongs to a later selective-disclosure packet. |
| 18 | `2412.02349` | CTRAPS: CTAP Client Impersonation and API Confusion on FIDO2 | **Finalist — full text:** credential-management availability/privacy attacks and certification boundary. |
| 19 | `2411.08781` | Toward a Common Understanding of Cryptographic Agility — A Systematic Review | **Finalist — full text:** agility definition, layers, change operations and compatibility risks. |
| 20 | `2606.13425` | An Assessment Framework for Application-Level Cryptographic Agility | **Finalist — full text:** seven-dimensional coupling/governance/migration assessment. |
| 21 | `2404.01808` | Software-Defined Cryptography: A Design Feature of Cryptographic Agility | Excluded: high-level centralized-governance proposal with less operational detail than finalists. |
| 22 | `2606.13445` | Intent-Based Cryptographic API Design for Cryptographic Agility | Supporting: companion design strengthens purpose-level interface implications; abstract sufficed after finalist read. |
| 23 | `2604.12428` | Practical Evaluation of the Crypto-Agility Maturity Model | Excluded: critique of a maturity model; RataHQ already rejects one-dimensional agility scores. |
| 24 | `2205.10608` | The Unintended Consequences of Algorithm Agility in DNSSEC | Supporting/trap: concrete downgrade evidence against “more algorithms is safer”; DNSSEC mechanism is not transferred directly. |
| 25 | `2603.06969` | Securing Cryptography in the Age of Quantum Computing and AI | Excluded: broad review does not select the present application boundary. |
| 26 | `2603.22442` | Architecture-Derived CBOMs for Cryptographic Migration | Supporting: architecture-intent inventory informs a later CBOM gate; conceptual method is not yet validated here. |
| 27 | `2606.16223` | did:crdt: Coordination-Free Decentralised Identifiers via Signed CRDTs | Excluded: decentralized identifier/CRDT design is outside centralized authentication and custody selection. |

## Full-text isolation record

- OAuth reader: `1601.01229v4` (95 pages) and `2110.01005v5` (15 pages), read fully in one isolated turn.
- Passkey reader: `2105.12477v1` (12 pages) and `2412.02349v2` (15 pages), read fully in a second isolated turn.
- Crypto-agility reader: `2411.08781v3` (22 pages) and `2606.13425v1` (13 pages), read fully in a third isolated turn.

Each reader reported mechanism, assumptions, direct findings, tradeoffs, failure modes, limitations, supports/refutes and RataHQ-specific inferences. The synthesis preserves the distinction between direct paper claims and architecture inference.
