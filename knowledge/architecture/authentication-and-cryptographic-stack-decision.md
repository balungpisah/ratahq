---
type: Decision Record
title: Authentication and cryptographic stack decision
description: RataHQ selects bounded OIDC and WebAuthn ceremonies, opaque server-side sessions and access tokens, asymmetric workload authentication, rustls transport, and purpose-separated cryptographic custody without turning authentication or cryptography into trust authority.
tags:
  - architecture
  - authentication
  - cryptography
  - oidc
  - webauthn
  - sessions
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Authentication and cryptographic stack decision

> **2026-12-23.** The owner decided that RataHQ passkeys are needed from the start, before linking, sharing, disputing, or leaving. See [person control decisions](../passport/person-control-decisions-2026-12-23.md). Decided, not built.

## Decision

RataHQ selects one bounded stack for implementation planning:

1. **Federated human authentication:** OpenID Connect Core 1.0 Authorization Code Flow with PKCE `S256`, transaction-specific `state` and `nonce`, exact redirect matching, issuer binding and the defenses in RFC 9700. OAuth access tokens are never accepted as login identity.
2. **First-party human authentication:** WebAuthn Level 3 passkeys with user verification for ordinary authenticated use and fresh user verification for sensitive ceremonies. A context may enroll several credentials. Synced and device-bound credentials retain distinct assurance, recovery and compromise facts.
3. **Browser continuity:** a high-entropy opaque cookie handle referencing authoritative server-side session state in PostgreSQL. RataHQ does not place a general bearer JWT, refresh token or authorization state in browser storage.
4. **Application and workload authentication:** separately registered confidential clients use asymmetric authentication, initially mutual TLS or `private_key_jwt`, and receive narrowly audience-, tenant-, application-, environment-, purpose- and scope-bound access. A symmetric client secret requires a dated exception and rotation plan; a general-purpose API-key mode is not selected.
5. **RataHQ-issued access material:** opaque, short-lived, revocable tokens by default. Their server-side records retain scope, audience, application, tenant, actor/control fact, issue and expiry, credential/policy/root epochs, sender constraint where required, family and causation. Possession is input to authorization, never authorization itself.
6. **Transport cryptography:** rustls 0.23.x with its AWS-LC provider is the initial Rust TLS baseline. TLS 1.3 is preferred; TLS 1.2 is enabled only for a declared interoperability population under BCP 195. Earlier TLS, silent downgrade and unreviewed termination are prohibited.
7. **Application cryptographic custody:** all non-protocol cryptography crosses a RataHQ `CryptoCustody` port using purpose, operation, stable key handle, version and policy intent. Envelope encryption uses short-lived data-encryption keys protected by a separately custodied key-encryption key and binds ciphertext to canonical tenant/application/data-purpose/schema context as authenticated associated data. KMS/HSM/vendor and exact data-at-rest algorithm profile remain a later deployment decision.
8. **Secret handling:** secrets use explicit non-logging wrappers and best-effort zeroization; protocol libraries and custody providers own primitives. RataHQ writes no cryptographic primitive and no generic “encrypt/sign/JWT” helper.

**Superseded identity note (2026-08-28):** this decision originally preserved a rule that one RataHQ Subject ID named an identity context, not necessarily one human. The current authoritative rule is one canonical `SubjectId` per actual human, with many application memberships and aliases beneath it. The technology choice is unchanged: an OIDC `sub`, passkey credential, certificate subject, client ID, key, session or token proves only its declared control fact in its exact namespace. None proves global human uniqueness or may create/merge/split a person, admit evidence, make graph edges eligible, compute standing, or authorize disclosure.

This is a conceptual selection. It **does not authorize implementation, deployment, identity-provider operation, internet exposure, processing of personal data, dependency admission, or a production-readiness claim**. It follows the [authentication and cryptography research](../prior-art/authentication-and-cryptography-research.md), [authentication contract](authentication-session-and-recovery.md), [external-account binding contract](identity-context-and-external-account-binding.md), and [cryptographic custody contract](../operations/cryptographic-key-and-secret-custody.md). The later [multi-application integration protocol decision](multi-application-integration-protocol-decision.md) resolves the previously open authorization-server role: RataHQ conceptually operates a narrow OAuth authorization server for delegated access to RataHQ APIs, but remains neither a general OpenID Provider nor a public identity service.

## Protocol profiles

### Federated OIDC relying party

Each provider route is pre-registered to an exact application, canonical non-null tenant, issuer, client, redirect set, subject-scope rule, claim allowlist, assurance mapping, signing-algorithm allowlist, key/metadata freshness bound and lifecycle policy. Dynamic discovery may refresh an already authorized issuer; it cannot authorize an arbitrary issuer or endpoint. Provider metadata, authorization endpoint, token endpoint and JWKS origins are validated against the registered route and fetched with bounded size, time, redirects and network destinations.

The only initial interactive profile is `response_type=code` with PKCE `S256`. Every attempt owns single-use, expiring, server-side transaction state binding application, tenant, route, issuer, redirect, initiating user-agent context, `state`, `nonce`, PKCE verifier digest, requested assurance and eventual external-principal namespace. Callback processing validates the authorization response issuer or an equally strong mix-up defense before exchanging the code. Code exchange and ID-token validation require the expected issuer, audience, authorized party where applicable, nonce, time claims, signature, allowed algorithm and current acceptable key. Unknown `kid`, stale metadata, key-set ambiguity, clock uncertainty beyond the declared skew, callback replay or storage uncertainty returns `unavailable` or a non-enumerating failure without a session.

Claims are minimized. `iss` plus the adapter-selected tagged subject scope and `sub` establish one external-principal key; email, name, phone, avatar, group or role claims do not silently establish identity linkage, truth or authorization. Pairwise and public subject identifiers are never compared across their declared sector/provider boundary. Account creation and binding remain explicit ceremonies after authentication.

RFC 9700 is normative for this profile. OAuth 2.1 draft 15 is a monitored consolidation only because, on 2026-08-28, it remains an expiring Internet-Draft. Implicit and resource-owner-password grants, wildcard production redirects, open redirectors, unbound callback state and accepting a provider access token as identity are prohibited.

### First-party WebAuthn relying party

RataHQ acts only as a WebAuthn relying party in this decision. Registration and authentication ceremonies bind the exact relying-party ID, allowed origins, application/tenant, context, challenge, ceremony kind, user handle, policy version and expiry. The user handle is random and non-global and encodes no Subject ID, tenant, application, email, phone or provider principal. Challenges contain at least 256 bits from the operating-system CSPRNG, are single-use and are retained only as server-side ceremony state.

The initial profile uses discoverable passkeys where the product journey requires them, requires user verification for a successful ordinary passkey login, and requires fresh user verification for binding, credential management, recovery changes and other step-up actions. User presence without verification is not an automatic fallback. Attestation is `none` by default; an enterprise or regulated authenticator policy may require attestation only through a separate privacy and assurance decision. Attestation, backup eligibility/state, authenticator attachment, transport, sign-counter behavior and extension output are recorded as bounded facts, not scores of human reliability.

Users are encouraged to enroll more than one independent usable authenticator. Synced passkeys improve availability but inherit the sync provider's account and recovery threat; device-bound passkeys improve some custody properties but raise loss/recovery risk. Neither mode is universally “stronger,” and neither is a RataHQ-controlled backup. Credential deletion, suspected cloning/counter anomaly, metadata change, device loss, ecosystem compromise and recovery advance credential/session epochs and invoke the explicit lifecycle.

RataHQ never receives or stores biometric templates. It stores only the public credential and protocol/lifecycle data needed by the relying party. CTAP is owned by client platforms and authenticators; the CTRAPS evidence means RataHQ must not claim that WebAuthn removes compromised-endpoint/authenticator or credential-management threats.

### Recovery

Recovery is a distinct high-risk state machine, not a password or support shortcut. The preferred availability mechanism is multiple pre-enrolled passkeys plus offline single-use recovery codes. A recovery code has at least 128 bits of CSPRNG entropy, is shown once, stored by RataHQ only as a keyed verifier, rotated as a set after any use, rate-limited and combined with the risk/notification/quarantine rules in the authentication contract. It is never sufficient for a sensitive post-recovery action until the quarantine and required independent factor/review finish.

Email or SMS can deliver notice and participate only in an explicitly risk-assessed multi-part recovery route; neither is selected as a sole recovery proof. Security questions, biographical data, community standing, activity history, graph neighbors and employment evidence are prohibited recovery factors. Manual support cannot approve alone, see a reusable recovery secret or infer continuity from the trust ledger.

The initial product is passwordless. If a later application proves a password compatibility requirement, it must use the RustCrypto `argon2` crate's Argon2id PHC profile with per-secret random salt, an independently custodied pepper where appropriate, versioned parameters calibrated on production-class hardware, bounded concurrent verification and transparent rehash-on-authentication. Adding passwords reopens phishing, credential-stuffing, recovery and denial-of-service gates; it is not an automatic feature of this decision.

## Session and token model

Browser sessions contain a 256-bit random opaque handle in a `Secure`, `HttpOnly`, host-only cookie with the narrowest path and an explicitly tested `SameSite` mode. The cookie name uses the `__Host-` prefix where deployment permits it. The session payload is never client-authored. All state lives in the authoritative PostgreSQL session record and follows the transaction, lifecycle journal and invalidation rules already selected for authoritative state.

The stored lookup verifier is HMAC-SHA-256 over the raw handle under a purpose-specific rotating verification key; raw handles never reach persistence, logs, metrics, traces, URLs or analytics. Key rotation supports a bounded dual-read/single-write window identified by verifier-key version. Database possession alone is therefore insufficient to mint a valid handle, while a compromised runtime remains explicitly in the threat model. Comparison uses constant-time library operations.

Session creation and every privilege elevation rotate the handle. Idle and absolute expiry, current credential/policy/root epochs, `RootSessionCompatibilityDecision`, application/tenant binding, revocation and recovery quarantine are checked at use within their freshness bounds. Logout, logout-all, credential removal, binding state change, application suspension, root transition and compromise affect the exact session family through durable invalidation. Cache uncertainty fails closed.

RataHQ-issued API access tokens follow the same opaque-verifier pattern and never encode mutable authorization as self-sufficient claims. They are short-lived and scope-minimal. Refresh material, if later admitted for a client class, is a separate one-time rotating family with reuse detection; public-client refresh material must also be sender-constrained as RFC 9700 requires. Long-lived personal tokens and general JWT bearer tokens are not selected.

The human OAuth authorization-server profile is consent-only: the canonical human's exact `ConsentDecision`, never an undefined guardian or institutional mandate, supports its `AuthorizationGrant`. Before rendering/consent, the authorization transaction binds the exact internal `HumanAuthorityOrigin` from Authentication's current fact—`SubjectId`, continuity/control-risk revisions and person invalidation epoch, `ParticipationEpochId`, participation revision/invalidation position, originating `MembershipId`, membership/binding epochs, application and tenant—and every OAuth descendant carries that immutable origin. Successful authorization-code redemption is one Authority-module commit that marks the one-use code `redeemed`, terminates its parent `AuthorizationTransaction` as `completed` and records the initial token result. A successor person-control cut, epoch or membership cannot make a predecessor chain current. Denial, contest, code expiry, grant supersession, retention minimization and restore follow that lifecycle's terminal no-resurrection/no-second-code rules. These OAuth records remain separate from Authentication's OIDC/WebAuthn/session facts.

Sender constraint is threat-driven, not decorative. Confidential clients crossing an untrusted network use mTLS certificate-bound tokens when certificate lifecycle is operable. DPoP is the counter-candidate for public clients that cannot use mTLS, but is not selected until the chosen library passes nonce, replay-cache, URI/method binding, key rotation and proxy/canonicalization gates. A sender constraint reduces stolen-token replay; it does not prevent an attacker controlling the bound client or authorized runtime.

## Workload and client authentication

Every application client has a stable internal `ClientId` plus exact tenant, application, environment, credential, audience and permitted authentication-method records. A non-human workload has a separate registered `WorkloadPrincipalId`; one or more clients may authenticate it only under the exact cardinalities in the OAuth lifecycle. Neither identifier is a `SubjectId` or application membership. Certificate subject strings, SANs and JWT `sub` values are adapter inputs, not internal identities by themselves. Registration, credential activation, overlap rotation, revocation, transfer, suspension and deletion are explicit authoritative transitions.

The preferred confidential-client methods are:

- **mTLS** where both ends and certificate issuance/rotation/revocation can be operated and tested; and
- **`private_key_jwt`** where the authorization endpoint can validate a short-lived, one-use client assertion with exact issuer/subject equal to the registered client, exact audience, expiry and replay-protected `jti` under an allowlisted algorithm/key.

Client Credentials is permitted only through the separate subjectless workload variant defined by the [OAuth delegation and grant lifecycle](oauth-delegation-and-grant-lifecycle.md). Successful mTLS or `private_key_jwt` authenticates the client but grants no authority by itself: issuance requires one explicit current `WorkloadMandateDecision` and `WorkloadAuthorizationGrant`, complete current-authority revalidation and a tagged short-lived workload token. The variant has no fake/null `SubjectId`, human membership, human consent or refresh family and cannot convert into human delegation. It cannot impersonate a person, inherit a tenant administrator, link/recover a user, admit evidence, delegate onward or access a portable human view. Client-secret authentication is compatibility-only; secrets are never accepted from public clients. Bootstrap and genesis remain governed by their narrower one-use ceremony, not by a permanent master API key.

## Transport and cryptographic custody

rustls is the selected in-process TLS library because it excludes obsolete cryptography by default, supports explicit protocol configuration and exposes a replaceable `CryptoProvider`. AWS-LC is the initial provider baseline because rustls supports it directly, it supplies the widest selected TLS feature path and has a FIPS-capable variant if a later jurisdiction requires it. AWS-LC's C/assembly FFI, build targets, advisories, validation boundary and post-quantum defaults remain dependency-admission concerns; “AWS” here names a library, not a cloud-service selection.

Every process installs exactly one reviewed crypto provider at bootstrap. Cargo features may not silently enable a second provider or TLS 1.2. Cipher suites, key-exchange groups, roots, certificate verification, client authentication, session resumption, early data, ALPN, SNI, termination and proxy trust are explicit configuration. TLS 0-RTT is disabled for authoritative or replay-sensitive requests. Internal transport is not trusted merely because it is internal.

`CryptoCustody` is an intent-level deep module. A caller asks for an operation such as `protect_session_verifier`, `encrypt_private_evidence`, `sign_application_assertion` or `generate_recovery_secret` with exact context and receives a versioned result and custody evidence. It cannot name an arbitrary algorithm, raw provider key or generic decrypt destination. Stable key handles refer to a lifecycle lineage; rotation creates a new active version, and migration records producer/verifier compatibility without pretending that old and new algorithms are interchangeable. **Rotation, algorithm succession and provider migration are distinct** audited state machines; success in one does not prove the others.

Envelope encryption records ciphertext profile, encrypted data key, key handle/version, nonce, canonical associated-data schema/version, creation context and lifecycle status. Associated data includes the minimum canonical identifiers necessary to prevent cross-tenant, cross-application, cross-purpose and cross-schema substitution. Decryption reauthorizes the exact use at effect time and returns plaintext only to a bounded secret container. Cryptographic erasure is claimed only when every required key copy, cache, backup and recovery path has a verified disposition.

## Rust component dispositions

Versions are dated evaluation baselines, not dependency pins or admission:

| Component | Disposition | Boundary |
| --- | --- | --- |
| `openidconnect` 4.0.1 over `oauth2` 5.0.0 | **Selected OIDC relying-party spike candidate** | Strongly typed code/PKCE/discovery/JWKS building blocks; RataHQ still owns issuer registration, mix-up defense, transaction state, HTTP hardening, claim minimization and lifecycle. It is not a complete identity provider or authorization server. |
| `webauthn-rs` 0.5.5 | **Selected WebAuthn relying-party spike candidate** | Stable 0.5 line only; default attestation and every `danger-*`/preview feature require explicit review. The 0.6 development line is not a production candidate. Updated 2026-12-23: the selected version is the stable 0.6.3, used unchanged, with ES256 as the only accepted key type (see the note below). |
| `tower-sessions` 0.15.0 | **Adapter counter-candidate, not session authority** | Its middleware/key-value lifecycle may be reused only behind the RataHQ session port after concurrency, invalidation, epoch, PostgreSQL transaction and cookie tests. Memory store and library defaults are prohibited in production. |
| `rustls` 0.23.43 + `aws-lc-rs` 1.18.0 | **Selected TLS/provider spike baseline** | Explicit one-provider bootstrap and protocol profile; FFI/build, platform, FIPS boundary, PQ preference and supply-chain gates remain open. Development releases are excluded. |
| `secrecy` 0.10.3 + `zeroize` 1.9.0 | **Preferred secret-handling candidates** | Reduce accidental logging/copy lifetime; zeroization is best effort and does not defeat runtime, swap, register, allocator, core-dump or hardware compromise. |
| `argon2` 0.6.0 | **Conditional password/recovery-secret hashing candidate** | Argon2id only after parameter and resource-exhaustion tests; not needed for high-entropy opaque token verifiers and does not authorize passwords. |
| Generic JWT/JOSE crate | **Not selected** | JWT processing is admitted only inside a named OIDC, client-assertion or later credential protocol profile with mutually exclusive validation rules. No decode-first, algorithm-from-input or cross-token parser. |
| KMS/HSM/vault SDK | **Not selected** | Deployment, jurisdiction, latency, outage, export, recovery and custody evidence must choose the provider behind `CryptoCustody`. |

**Note, 2026-12-23 (passkeys).** `webauthn-rs` 0.6.3 is a stable release and replaces the 0.5.5
baseline. It is used unchanged and without its optional features, behind `engine/ratahq-passkey`.
Its licence is MPL-2.0, the first dependency of this repository under that licence. The accepted
key types are one list in that crate, `ALLOWED_KEY_TYPES`: ES256 only, because this version cannot
check Ed25519 signatures. RSA keys are not accepted. Attestation is not requested.

The [dated Rust authentication and cryptography ecosystem snapshot](../references/rust-authentication-crypto-ecosystem-snapshot-2026-08-28.md) records the official-source observations and caveats.

## Executable acceptance gates

Before any implementation dependency is accepted, a disposable vertical slice must pass:

| Gate | Required evidence | Failure disposition |
| --- | --- | --- |
| OIDC protocol | Conformance and hostile-provider fixtures cover mix-up, issuer/audience/authorized-party confusion, callback/code injection, `state`/nonce/PKCE replay or downgrade, redirect abuse, stale/ambiguous JWKS, algorithm/key confusion, discovery SSRF and claim overcollection | Reject route/library/configuration |
| External binding | Concurrent login/link/unlink/transfer/recycled-provider-subject and session-swapping tests preserve exact tagged namespace and never merge or create context implicitly | Reject adapter and keep route unavailable |
| WebAuthn | Official vectors and browser/authenticator matrix cover RP/origin/challenge mismatch, user-presence versus verification, backup flags, counter behavior, credential replacement, attestation policy and compromised-client assumptions | Reject credential type or library profile |
| Sessions | Fixation, CSRF, XSS assumptions, keyed-verifier rotation, cookie scope, idle/absolute expiry, concurrent use/logout, root/credential/policy transitions and cache loss preserve one durable outcome | Reject middleware/store/profile |
| Recovery | Loss, sync-account takeover, stolen recovery code, race, support abuse/collusion, notice failure, enumeration and quarantine bypass cannot yield a sensitive effect | Reject recovery route; passwordless login may remain without it only if loss outcome is explicit |
| OAuth/tokens | Human consent-only authority and atomic code-redemption/transaction completion; denial, contest, code expiry, grant supersession and restore never issue a second code; mTLS/private-key JWT workload client registration, assertion replay, certificate/key rotation, scope/audience/tenant confusion, token theft and sender-constraint faults remain bounded and revocable | Reject human or workload flow, client method or issuance |
| TLS | Protocol/cipher/root/client-cert configuration, downgrade, resumption, 0-RTT, proxy termination, certificate rotation/revocation and interoperability pass the frozen deployment matrix | Reject TLS profile or keep endpoint unexposed |
| Custody | Inventory, envelope substitution, context/AAD mismatch, rotation, provider outage, stale caches, compromise, backup/restore, migration, destruction and cryptographic bill of materials pass | Reject provider/algorithm profile; affected use unavailable |
| Secret exposure | Logs, traces, metrics, errors, panic/core-dump policy, serialized forms, debug formatting and memory-lifetime tests find no reusable material beyond declared boundaries | Reject wrapper/instrumentation/process policy |
| Dependency admission | Locked features/MSRV, advisories, licenses, maintainership, unsafe/FFI/native build, platform matrix, reproducible build, patch and rollback exercises satisfy the selected envelope | Defer dependency; conceptual decision remains |

## Avoid list

- No authentication success treated as personhood, sufficient proof of new/unique human status, canonical merge/split, evidence truth, trust score or authorization; the one-human-one-canonical-ID invariant is enforced by the governed identity lifecycle, not inferred from login.
- No provider email/name/phone used as a stable external-principal key or silent linking signal.
- No OAuth implicit or password grant, access-token-as-login, wildcard production redirect, arbitrary dynamic issuer or unbound callback.
- No passkey sign counter treated as a universal monotonic clone detector; no attestation or biometric used as human merit.
- No raw session/access/recovery token at rest or in logs; no browser `localStorage` bearer token; no long-lived general personal token.
- No self-contained JWT whose stale claims bypass current PostgreSQL policy, epoch, revocation or binding state.
- No `alg=none`, input-selected algorithm, shared parser across token kinds or accepted key without exact issuer/purpose/algorithm binding.
- No single support agent, email, SMS, biography, community edge or activity history as sufficient recovery proof.
- No permanent bootstrap secret, shared tenant credential, cross-environment key, unversioned key ID or provider SDK in the domain kernel.
- No custom random generator, hash, AEAD, signature, canonicalization or constant-time comparison.
- No claim that TLS, encryption, signing, zeroization, KMS, HSM or FIPS status proves truth, authorization, privacy, deletion or production readiness.

## Reassessment and expiry

Reassess this decision on a material WebAuthn/OIDC/OAuth security revision; selected-crate abandonment or critical advisory; provider/browser/authenticator incompatibility; cryptographic deprecation; jurisdiction/FIPS/PQ requirement; repeated account takeover, recovery or token incident; inability to meet revocation/rotation bounds; deployment topology change; or authentication contract change. Dated crate baselines expire before dependency admission and are refreshed at every implementation freeze.

The first executable step is one disposable Axum/PostgreSQL slice with one pre-registered OIDC route, two passkeys for one canonical human, one opaque browser session, one mTLS or private-key-JWT workload principal/client pair, one pre-existing bounded workload mandate/grant and a fake custody provider. It injects every boundary fault above, including client-authentication-without-grant and human/workload variant confusion, and deletes all test data afterward. Passing authorizes only the next dependency review, not production.

## Open thread

Deployment facts still must choose the public identity providers, authorization-server implementation and issuer topology, mobile/browser client classes, certificate issuer and termination topology, KMS/HSM/vault, exact data-at-rest algorithm profile, recovery communications, regulated assurance targets and numeric session/token lifetimes. The later integration decision selects the narrow OAuth role, mandatory PAR/RAR delegated profile and an Ed25519 webhook-integrity spike without authorizing deployment or selecting an authorization-server product. Remaining choices may narrow the selected profiles; they cannot weaken identity plurality, explicit binding, current-state authorization, recovery quarantine or cryptographic purpose separation.
