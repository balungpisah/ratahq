---
type: Contract
title: Authentication, session, and recovery
description: Authentication adapters establish bounded account-control facts; sessions and recovery never silently expand identity, evidence, graph, or disclosure authority.
tags:
  - architecture
  - authentication
  - sessions
  - recovery
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Authentication, session, and recovery

Authentication answers a narrow question: did an actor demonstrate control of an approved authenticator or external account under a named ceremony, assurance, and time? Authorization separately decides whether that actor may perform an action. Authentication does not by itself prove that the controller is a new or unique human, establish legal identity, or prove honesty, contribution, fitness, or trustworthiness. RataHQ's canonical referent remains one actual human per `SubjectId`; uncertainty about uniqueness enters the explicit identity lifecycle.

OAuth, OIDC, passkeys/WebAuthn, institutional SSO, direct-signup credentials, recovery credentials, and future mechanisms are versioned **adapters** behind one internal authentication seam. An adapter cannot directly create/merge/split a person, mutate an application membership or binding, or change a claim, graph, projection, grant, or policy.

## Genesis operator authentication

A genuinely empty deployment has no `ApplicationContext`, so it uses one narrower non-login ceremony defined by the approved epoch-one [root release](control-metadata-bootstrap-and-recovery.md#first-install-genesis-ceremony). `validateGenesisOperator(GenesisOperatorProof, RootTransitionContext)` validates only the precommitted one-use nominated-operator proof reference, method and assurance, deployment/genesis identity, reserved attempt, audience, challenge, expiry, Activation Verifier evidence, and bootstrap-audit acceptance. It returns an accountable `GenesisAuthenticationFact` bound to that attempt. It creates no session, tenant membership, `SubjectId`, external-principal binding, reusable product credential, role, or ordinary permit.

`stageGenesisRoute(GenesisCapability, GenesisAuthenticationFact)` may then stage only the exact first management application's approved operator authentication route and initial credential/session epoch in quarantine. The route becomes usable only after the complete `GenesisCommit`; the nominated operator must then perform an ordinary application-bound authentication ceremony before receiving the first `RequestContext`. The resulting session is bound to the epoch-one root and `genesis-only-fenced` state and can authorize only the exact handoff operation. `GenesisHandoff` atomically revalidates that one session under the epoch-one ordinary-active semantics, records the handoff compatibility decision and root revalidation epoch, revokes every other genesis-bound session if one exists in error, revokes the one-use proof and capability, and advances their tombstone/epoch. Backup restore, replay, a second verifier, or a changed ceremony therefore cannot reuse them. A mismatched operator, route, attempt, artifact, challenge, environment, or existing genesis state is non-enumerating `Conflict`/`Unavailable`, never fallback to local support or a default password.

## Separate facts and authorities

| Fact or authority | Owner | Never inferred from login |
| --- | --- | --- |
| Authentication | Authentication module | Broad authorization or truth of provider attributes |
| Account control | Identity binding plus a fresh approved proof | Control of other principals, memberships, aliases, or people |
| Canonical human continuity / legal identity attributes | [Human identity lifecycle](identity-context-and-external-account-binding.md) plus a separate evidence/assurance process where required | Authentication success, one-account-one-human, or proof of perfect global uniqueness |
| Membership and alias linkage | [Explicit binding lifecycle](identity-context-and-external-account-binding.md) | Similar names, emails, devices, activity, graph, or active sessions |
| Evidence admission | [Evidence authority](../evidence/authority-and-claims.md) and application contract | The provider authenticated the claimant |
| Graph eligibility and derivation | Versioned graph policy and proposition | The evidence exists or a subject logged in |
| Disclosure authority | Subject grant, recipient proposition, assurance, and policy | Session access to a profile screen |
| Governance or operator authority | Separately delegated role and strong session | Tenant/application ownership or payment |

## Adapter result contract

Every successful adapter result includes provider/adaptor kind and version; exact issuer and the adapter-selected, versioned subject namespace `(scope-kind, scope-id)`; application/client and its canonical non-null tenant; audience; authentication time; method and context; user-presence/verification facts where provided; key or credential identifier; nonce/transaction binding; provider metadata/key version; expiry; and validation result. The adapter derives the tagged scope from the provider's public, pairwise-sector, tenant, or application subject contract; callers cannot choose it. A standalone application still carries its system-created singleton `TenantId`. Unknown, missing, unverifiable, stale, or contradictory required fields fail closed.

For OIDC, the adapter validates issuer, audience and authorized party, signature and allowed algorithm, nonce, time bounds, authorization-code and redirect binding, and provider key/metadata freshness. OAuth access tokens alone are authorization artifacts for a resource and are not treated as login identity. Authorization-code flows follow current PKCE and mix-up defenses; implicit-flow tokens, open redirectors, wildcard production redirects, and unbounded bearer-token replay are rejected.

For passkeys, the adapter validates relying-party ID/origin, challenge, credential ID, signature, sign counter or declared counter behavior, user presence, required user verification, attestation policy if any, and credential state. Synced and device-bound passkeys have different recovery and compromise properties; neither proves a unique human. Biometric templates remain inside the authenticator and are never ingested by RataHQ.

## Session contract

A session records an opaque session ID; authenticated actor and application/tenant; associated `ApplicationMembershipHandle`, internal `ParticipationEpochId` and `MembershipId` where resolved; protected `PersonContinuityRoot`, `PersonControlRisk`, required `ControllerGrant`, applicable `IdentityResolutionCase`, person-data dependencies and their revisions/invalidation epoch; participation, membership, and binding epochs; authenticator and assurance facts; issue, last-use, absolute-expiry and idle-expiry times; device/channel binding where supported; allowed authentication purposes; policy and credential epoch; **root issuance epoch**, **root revalidation epoch**, referenced **RootSessionCompatibilityDecision** when those epochs differ, revocation/challenge state; and parent/recovery/delegation causation. It never exposes the canonical `SubjectId`, `ParticipationEpochId`, or `MembershipId` to the application. An `AuthenticationFact` exposes the necessary protected bindings internally and cannot be used under another root, application, participation epoch, membership, controller/case/data cut, or identity epoch merely because its credential remains current.

The session owner consumes, but never mutates, Identity's normative canonical-person, participation, membership and binding facts. Ordinary session issue first applies the exact [canonical-person current-effect predicate](canonical-person-continuity-control-and-data-disposition.md#exact-current-effect-predicate) for the requested session class. A canonical root with enabled control and an active epoch may receive an ordinary session even when optional person payload is minimized or erased; erased content is neither reconstructed nor treated as a denial by itself. Suspended/recovery-held/uncontrolled control permits only the separately named rights/recovery/appeal session class. Membership-authorized ordinary session issue requires `active`; policy may issue a deliberately capability-reduced session for `provisional` or `restricted`. `suspended`, `leaving`, `terminated`, `superseded`, and `tombstoned` membership issues no ordinary session. A membership `suspended -> active|restricted` reactivation is an Identity command after fresh checks, never a side effect of login or recovery; `leaving` and terminal states cannot reactivate. Every relevant canonical-person, membership, or binding revision change rejects an old authentication fact and revokes or challenges the affected session family before use. A successor membership, even for the same human and application, has a new `MembershipId`, handle, binding lineage, and epochs and therefore requires a fresh authentication ceremony; no session is rebound.

Sessions are short enough to bound stale authority. Rotation at login, privilege elevation, recovery, sensitive mutation, and suspected compromise prevents fixation. Refresh material is rotation- or sender-constrained, stored separately from access/session artifacts, and revoked on reuse detection. Logout revokes the current session; “logout all,” credential compromise, account suspension, application suspension, binding change, or policy action revokes the appropriate session family. Revocation reaches enforcement within a declared measured bound.

### Root-transition session rule

Every accepted root transition includes one immutable `RootSessionCompatibilityDecision`, approved as part of the root semantics and applied by the authentication module to its owned session state. The decision names the deployment and predecessor/new root identities, affected application/authentication-route/session families, compared route and assurance semantics, one allowed disposition, activation boundary, maximum propagation interval, and verification evidence. It cannot grant product authority, lengthen a session, weaken its original assurance, or preserve a session whose credential, application, binding, policy, recovery, or incident state would otherwise reject it.

| Root event | Required session disposition |
| --- | --- |
| Higher-epoch activation with proven compatible authentication semantics | Before the next use and no later than the measured propagation bound, validate the session and its underlying authenticator/route against the new root. On success, atomically record the new `root_revalidation_epoch` and decision identity; on uncertainty, return `unavailable`; on an unmet fresh-presence or assurance requirement, return `challenge`; on incompatibility or invalid state, revoke the affected family. Acceptance without this transition is forbidden. |
| Higher-epoch activation with changed or incompatible route/assurance semantics | Challenge with the exact required new ceremony when safe, or revoke the affected family. A successful new ceremony rotates the session and binds it to the new root; the old authentication fact never survives unchanged. |
| Normal withdrawal, emergency fence, or expiry without an already active valid successor | Revoke every session family in the affected deployment or narrower fenced scope within the root transition's measured propagation bound and keep protected work `unavailable`. Later recovery or successor activation requires a new authentication ceremony; an older root or session is not reactivated. |
| Epoch-one `GenesisHandoff` | Revalidate only the exact first ordinary management session as part of the atomic handoff and bind it to ordinary-active epoch-one semantics. Revoke all other genesis-bound sessions plus the one-use genesis proof/capability, then retain their tombstones. |

At every session use, refresh, step-up, bootstrap authentication validation, and effect-time reauthorization, enforcement compares current root identity and invalidation position with the session's issuance/revalidation record. A displaced epoch yields only the recorded revalidation, challenge, revocation, or `unavailable` path. Root invalidation reaches session validation and every dependent cache before the declared transition bound; uncertainty about coverage fails closed.

Step-up reauthentication is required for binding, unlink, membership transfer/leave, duplicate adjudication, merge, erroneous-merge split, recovery changes, credential enrollment/removal, export, consequential disclosure, operator impersonation, security settings, and other policy-classified actions. Merge/split additionally require independent identity authority; step-up alone is insufficient. A recent low-assurance login is not silently upgraded. A challenge that cannot be completed yields `challenge` or `unavailable`, never an old permit.

## Login state machine

`initiated -> account-route-bound -> proof-validated -> principal/account-resolved -> membership-and-person-cut-validated -> policy-evaluated -> session-issued` is the only success path. Each transaction is single-use and bound to application, registry-owned tenant, exact `MembershipId`/handle where resolved, current continuity/control-risk/controller/case/data and participation/membership/binding revisions, redirect/origin, requested assurance, initiating user agent or channel, nonce/verifier, and expiry. A noncanonical root; suspended/recovery-held/uncontrolled control for an ordinary session; a blocking case decision; missing required data; cancellation, mismatch, replay, ambiguity, provider outage, stale keys; provisional/restricted membership outside the permitted session class; conflicted/suspended binding; `suspended|leaving|terminated|superseded|tombstoned` membership; failed policy; or storage uncertainty terminates without an ordinary session. Minimized/erased optional payload alone does not fail the cut.

Session issue never creates a person or membership implicitly. An unbound OAuth principal or direct-signup account enters the same explicit `create-or-bind-membership` decision with notice and confirmation: bind to a controlled existing `SubjectId`, create a policy-bounded provisional person plus first membership, quarantine a suspected duplicate, or refuse/defer. The system never silently chooses between an existing session and a newly authenticated account (“session swapping”), and it never turns application signup into an unrestricted duplicate human.

## Recovery contract

Recovery restores bounded control when ordinary authenticators are lost; it is not a weaker alternate login with superpowers. It moves `PersonControlRisk` through `recovery-held` and creates a successor `ControllerGrant`; a revoked, superseded, or tombstoned grant never reactivates. Enrollment requires a healthy authenticated session, step-up, confirmation through an independent channel when available, and a recorded recovery risk profile. Supported recovery may combine pre-enrolled recovery codes, additional passkeys, verified organizational process, trusted contacts, delayed manual review, or other policy-approved factors. Security questions and publicly discoverable biographical facts are not sufficient.

A recovery attempt records rate limits, risk evidence, challenged factors, reviewer conflicts, notifications, delay, and outcome without retaining reusable secrets. High-risk recovery enters a quarantine epoch: old sessions and affected authenticators are revoked; participation activation, membership linkage/transfer, duplicate resolution, merge/split, export, graph participation changes, and consequential disclosure remain frozen for a declared delay or independent review; old and new channels receive actionable notice and contest paths. Recovery can restore bounded control of the already selected person/membership, but cannot prove global uniqueness, create another person, activate a participation epoch, resolve a duplicate case, merge/split, admit evidence, change a claim's lifecycle/eligibility, authorize graph use, or authorize disclosure. Recovery alone cannot change participation or membership state. After recovery, an independently authorized Identity command may reactivate only a nonterminal `suspended` membership under its current participation/application/person/policy/remedy cuts. Recovery can never revive a terminal participation epoch or a `leaving`, `terminated`, `superseded`, or `tombstoned` membership, reuse their handle, or bind their sessions/OAuth/event/projection state to a successor.

Lost or compromised recovery factors can be rotated only after a stronger or independently reviewed ceremony. Support agents cannot view recovery secrets, override uniqueness, or both investigate and approve their own recovery action. Failed attempts do not reveal whether an identity, application, email, external principal, or recovery channel exists.

## Service and operator authentication

Applications and internal workloads use separately registered, audience-restricted, capability-minimal credentials with rotation, revocation, provenance, and environment isolation. Human operators use phishing-resistant authentication at the required assurance, just-in-time role elevation, short sessions, explicit reason, and independent approval for high-risk actions. Operator impersonation, if constitutionally permitted at all, is visible to the subject where safe, cannot obtain raw authenticators, cannot bypass policy, and is fully audited.

## Failure and privacy behavior

Authentication endpoints return stable non-enumerating outcomes, apply layered rate and abuse controls, and avoid differential content or timing where feasible. Logs exclude passwords, private keys, passkey credential secrets, raw tokens, authorization codes, cookies, recovery codes, full provider payloads, and biometric information. Provider claims are minimized and retained only when separately admitted as evidence.

If revocation, credential state, issuer metadata, signing keys, binding status, risk policy, session store, or audit obligation cannot be checked within its freshness bound, login or the protected action is unavailable. Cached authentication can support only explicitly bounded low-risk continuity; it cannot authorize linkage or consequential disclosure beyond the dependency's freshness.

## Required production evidence

- Protocol conformance and negative tests for every adapter, including issuer/audience confusion, nonce and PKCE errors, algorithm/key confusion, redirect abuse, token replay, passkey origin/RP mismatch, cloned credentials, and provider outage/key rotation.
- Session tests for fixation, CSRF, XSS exposure assumptions, rotation, idle/absolute expiry, concurrent logout, refresh reuse, privilege change, every membership state and epoch, canonical root/control-risk/controller/case/data combination, tombstoned/minimized payload plus active successor epoch, suspended control plus active epoch, credential/application/membership/binding suspension, suspend/reactivate, leave/rejoin, successor membership/binding, terminal-handle replay, merge/split epoch change, restore non-resurrection, and revocation propagation. Root-transition fixtures must cover compatible revalidation, changed authentication semantics requiring challenge or revocation, withdrawal, emergency fence, expiry, propagation loss, and genesis handoff; every accepted fact must name the current root revalidation epoch and exact compatibility decision where required.
- Recovery threat model and exercises for SIM/email takeover, lost devices, malicious support, social engineering, insider collusion, notification failure, recovery racing, and account enumeration.
- Genesis authentication tests for nominated-operator substitution, proof/challenge replay, verifier or custody loss, interrupted and concurrent attempts, route quarantine, ordinary post-commit login, handoff revocation, restore non-reuse, and absence of a persistent bootstrap account or session.
- Assurance matrix mapping every sensitive action to required method, freshness, step-up, quarantine, approval, fallback and terminal unavailable state.
- Privacy review of adapter fields, telemetry, error behavior, retention, subject notice, and provider-data deletion.

## Release-blocking failures

Release is blocked if a default, reusable, support-held, or uncommitted genesis credential exists; genesis authentication creates an ordinary session or survives handoff; OAuth/OIDC/passkey/direct-signup success directly grants application authority; access tokens are accepted as person identity; authentication silently creates, duplicates, merges, or splits a person; session issue bypasses the exact canonical-person predicate, membership/epoch cuts, or permits suspended control; erased optional payload is reconstructed or treated as whole-person terminal state; create and reactivate are conflated; authentication or recovery revives a terminal controller grant, membership, binding, or session; sessions lack application/tenant/membership/audience and identity-epoch binding, root issuance/revalidation identity, rotation, expiry, or bounded revocation; login/link transactions can be replayed or swapped; recovery resolves uniqueness or bypasses quarantine; support can seize/merge a person alone; or secrets/tokens appear in logs.

## Technology-selection boundary

The later [authentication and cryptographic stack decision](authentication-and-cryptographic-stack-decision.md) selects OIDC code flow with PKCE, WebAuthn passkeys, opaque PostgreSQL-backed sessions and access tokens, asymmetric workload authentication, rustls/AWS-LC as a TLS spike baseline, and a purpose-level custody seam. It does not choose an identity-as-a-service vendor, KMS/HSM, certificate authority, risk engine, messaging channel, deployment topology, or final dependency set; at that stage the public authorization-server role also remained open. The subsequent [multi-application integration protocol decision](multi-application-integration-protocol-decision.md) selects a narrow OAuth authorization server for RataHQ APIs while rejecting general OpenID Provider/identity-service scope and leaving the implementation product open. Every selection preserves the separation among login, account control, canonical-human continuity, membership/alias linkage, admission, derivation, and disclosure.

## Standards used as mechanism references

- [NIST SP 800-63B-4](https://pages.nist.gov/800-63-4/sp800-63b.html) informs authenticator, session, phishing resistance, recovery, and assurance controls; RataHQ must still risk-classify its own actions.
- [OAuth 2.0 Security Best Current Practice, RFC 9700](https://www.rfc-editor.org/rfc/rfc9700.html) is the baseline for OAuth adapter hardening.
- [OpenID Connect Core 1.0](https://openid.net/specs/openid-connect-core-1_0.html) defines authentication claims and issuer/subject semantics, not RataHQ linkage or personhood.
- [Web Authentication Level 3](https://www.w3.org/TR/webauthn-3/) is a W3C Recommendation dated 2026-08-25 and describes passkey/public-key ceremonies and privacy boundaries; Recommendation status does not remove implementation and authenticator-ecosystem validation obligations.
