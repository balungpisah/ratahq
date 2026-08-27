---
type: Contract
title: OAuth delegation and grant lifecycle
description: RataHQ's narrow OAuth authorization-server role has singular owners, exact cardinalities, current-authority cuts and fail-closed grant, code, token and refresh-family lifecycles distinct from OIDC login.
tags:
  - architecture
  - oauth
  - authorization
  - lifecycle
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# OAuth delegation and grant lifecycle

RataHQ operates a **narrow OAuth authorization server for access to RataHQ APIs**. It does not become a general identity provider or OpenID Provider. Separately, the Authentication, session, and recovery module is an **OIDC relying party** when an external provider is used to authenticate or help bind an application membership. An OIDC `sub`, ID token or login session cannot be redeemed as a RataHQ OAuth grant, access token, `SubjectId`, evidence claim or permission.

The **Authority, policy, and grants module** owns the complete OAuth delegation lifecycle: authorization transaction/PAR record, consent decision, authorization grant, authorization code, access-token record and refresh-token family. The Tenant and application registry owns the client registration. Authentication owns only bounded actor/client authentication facts and session assurance. Resource/domain owners alone own the authoritative API action. The Application protocol adapter validates OAuth wire/profile rules and routes commands but owns none of these states.

## Aggregate inventory and cardinality

| Aggregate | Singular owner | Exact cardinality and binding | Non-authority |
| --- | --- | --- | --- |
| `OAuthClient` | Tenant and application registry | Exactly one `ApplicationId`, its one canonical `TenantId`, environment and client class; an application may have many clients; redirect URIs, authentication method/key epoch, allowed resources/RAR types and lifecycle are versioned. A client never moves to another tenant/application; approved transfer creates a new client and successor relation. | Registration is not subject consent, grant, recipient assurance or domain authority. |
| `AuthorizationTransaction` including PAR | Authority, policy, and grants | Exactly one PAR request object, client/application/tenant, requested resource indicators and RAR authorization details, redirect URI, PKCE challenge, state/nonce commitments, expiry and request digest. After authenticated subject selection it binds exactly one `SubjectId`; before that it is explicitly subject-unbound. At most one current Consent decision, Grant and Code arise from it. | A request is not consent or permission. Front-channel parameters cannot widen the pushed request. |
| `ConsentDecision` | Authority, policy, and grants; the human is semantic grantor where applicable | Exactly one transaction, subject, client/application/tenant, purpose, requested and approved resources/actions/fields, consequence/recipient constraints, policy version, UI/content version, time and evidence. One current decision; later change is a new superseding decision. | UI click is not personhood, evidence truth, community authority or an irrevocable waiver. |
| `AuthorizationGrant` | Authority, policy, and grants | Exactly one subject, client, application, tenant, resource-server/audience set, approved RAR details, purpose, consent/mandate and originating transaction. One transaction issues at most one grant; reauthorization creates a successor rather than silently widening it. A grant may issue many sequential access tokens and at most one refresh family for the profile. | It authorizes only the encoded bounded delegation; it is not authentication, evidence, standing or recipient permission beyond scope. |
| `AuthorizationCode` | Authority, policy, and grants | Exactly one grant, transaction, client, redirect URI, PKCE challenge/method, subject, issue/expiry time and one-use redemption marker. At most one code per transaction and exactly one successful redemption. | Possession alone is insufficient; it cannot be transferred or replayed. |
| `AccessTokenRecord` | Authority, policy, and grants | One opaque token handle belongs to exactly one grant, client, application/tenant, subject, audience/resource, scope/RAR set, issuance epoch and expiry. A grant may have many records, each independently revocable but never wider/longer-lived than the grant. | A positive lookup is not the resource owner's final authorization decision. |
| `RefreshTokenFamily` | Authority, policy, and grants | Exactly one grant/client/application/tenant/subject and one lineage. It contains monotonically numbered rotations with at most one current usable generation; reuse fences the family and affected access tokens. | It cannot survive grant/client/subject invalidation or change its binding during rotation. |

OAuth material uses random non-enumerable identifiers and purpose-separated hashes/references. Application-visible subject handles remain scoped according to the identity contract; protocol records do not expose the canonical `SubjectId` to a client unless a separately authorized interface explicitly requires it.

## Lifecycle state machines

| Aggregate | Nonterminal states | Terminal states and required behavior |
| --- | --- | --- |
| Client | `pending-review`, `active`, `restricted`, `suspended`, `transfer-pending` | `revoked`, `decommissioned`, `tombstoned`; suspension/transfer blocks new transactions and issuance, and affected grants/tokens are fenced. Transfer creates new coordinates after review, never mutation of tenant ownership. |
| Authorization transaction | `par-accepted`, `awaiting-authentication`, `awaiting-approval`, `approved`, `code-issued` | `denied`, `cancelled-before-code`, `expired`, `superseded`, `contested`; no terminal transaction can issue a new code. |
| Consent decision | `approved-current`, `denied-current`, `contested`, `resolution-pending` | `withdrawn`, `superseded`, `resolved-approved`, `resolved-denied`, `expired`; withdrawal/denial invalidates dependent grant authority within the declared bound. |
| Grant | `active`, `restricted`, `suspended`, `contested`, `recovery-held` | `revoked`, `expired`, `superseded`, `tombstoned`; only active and fully current grants may issue or authorize. Restriction never widens. |
| Code | `issued` | `redeemed`, `expired`, `revoked`, `invalidated`; redemption is atomic single use even under races. |
| Access token | `active`, `suspended` | `revoked`, `expired`, `superseded`; cached positive status cannot cross its validation bound. |
| Refresh family | `active`, `rotating`, `suspended`, `recovery-held` | `reuse-detected`, `revoked`, `expired`, `superseded`, `tombstoned`; reuse detection revokes/fences the complete family and invokes incident/recovery handling. |

No lifecycle name is transport success. Each transition is authorized, compare-and-set, causal, auditable and idempotent. Revocation, expiry and terminal states are monotonic. A token artifact cannot restore or widen its parent grant; a restored database cannot make an older client, consent, grant, code or token current.

## Current-authority validation cuts

Possessing an earlier positive result never bypasses a later cut. Each cut records the exact checked revisions/epochs, safe outcome and invalidation deadline.

1. **PAR acceptance:** authenticate the client according to its class; resolve it to exactly one active application and canonical tenant; validate exact redirect URI, pushed request digest, PKCE S256, resource indicators, RAR types/details, requested purpose/actions/fields, response mode and size/expiry limits; reject request-URI replay or front-channel widening. The subject may still be unbound.
2. **Rendering and approval:** resolve a fresh human authentication/session fact to one current `SubjectId`; revalidate client/application/tenant, transaction digest/expiry, current binding/subject restrictions, policy, purpose, recipient/consequence constraints and incident state before rendering. Approval displays the exact requested and resulting authority. A changed request or stale dependency starts a new transaction; consent is never inferred.
3. **Authorization-code issuance and redemption:** immediately before issuance revalidate the approved decision and grant cut. Redemption atomically verifies client authentication where required, code/client/redirect binding, PKCE verifier, single use, expiry, subject/grant/client/application lifecycle and policy/revocation epochs. Failure consumes or safely fences the code according to the profile; it never issues partial tokens.
4. **Access-token issuance and refresh:** revalidate current client, application/tenant, subject, grant, consent/mandate, policy, incident, resource/audience and requested authority. Refresh rotates atomically, preserves or narrows authority, detects reuse and never extends beyond grant/consent maxima. Unknown rotation outcome is resolved against the same family generation, not retried as a new lineage.
5. **Introspection:** authenticate and authorize the resource server; return only audience-appropriate minimized status. `active=true` requires current token, grant, client, application/tenant, subject/binding, policy and incident epochs within the declared freshness bound. Unknown or stale authority is inactive/unavailable according to the non-enumerating profile, never a cached positive.
6. **Protected effect:** the resource/domain owner validates token audience and current introspection or equivalent authoritative lookup **and independently reruns RataHQ action authorization, information-flow, lifecycle, purpose, recipient and proposition checks at the effect boundary**. Introspection says the token is currently usable within its bounded delegation; it does not command the effect. A revocation between admission and effect makes the Operation challenge, reject or become unavailable before commit.

Long-running or queued work revalidates at every protected read and effect. A token valid at queue admission cannot authorize execution after grant, client, subject, policy or incident change.

## Suspension, transfer, unlink, revocation, contest and recovery

- **Client/application suspension or compromise:** stop PAR, code redemption, token issuance/refresh and effect execution; revoke or suspend dependent grants/families/tokens according to incident policy; rotate credentials only through a new epoch. Reactivation requires reviewed repair and cannot resurrect expired/revoked artifacts.
- **Tenant/application transfer:** freeze affected client issuance while reviewed. Because a client cannot change owning application/tenant, successful transfer creates new registry/client coordinates and requires new grants/consent as policy demands; old tokens never become valid for the successor.
- **Application-membership unlink or provider loss:** the identity owner records the unlink/loss. Every grant whose subject-control basis depends on it is suspended or recovery-held at the next invalidation cut. A new external account cannot inherit the old human's grant merely by presenting the same email, provider display data or recycled provider account.
- **Human duplicate/merge/split correction:** identity resolution owns the decision. OAuth artifacts are fenced and reissued after explicit current-subject/authority review; they are never silently reassigned between `SubjectId`s or used to decide the identity case.
- **Consent withdrawal or grant revocation/expiry:** atomically advance grant authority, code/token/family invalidation obligations and minimized lifecycle/control notices. Revocation takes effect at every cut within a declared bound and cannot be postponed by offline queue or stale cache.
- **Contest:** a contest records claimant, scope, evidence, interim restriction and independent resolution route. Material disputed grants are suspended; the contest itself does not reveal protected identity linkage to the client.
- **Recovery:** suspected takeover, refresh reuse, lost authenticator, compromised client or ambiguous subject control enters `recovery-held`; all positive issuance/effect paths fail closed. Recovery uses fresh bounded proof, separated approval for consequential scope, notification to existing channels where safe, session/token revocation and a new credential epoch. Recovery proves current control under its contract, not biological uniqueness or entitlement to another human's account.

## OIDC relying-party and OAuth authorization-server separation

The two roles use distinct issuer/audience expectations, client registrations, redirect URI sets, cookies/session namespaces, key purposes, token parsers, endpoint routes, telemetry categories and threat-model fixtures.

| OIDC relying-party login/binding | RataHQ OAuth authorization server |
| --- | --- |
| Consumes an external issuer's authorization response and ID token to establish a bounded authentication fact or begin an external-account binding ceremony. | Issues RataHQ authorization codes and opaque tokens representing a bounded RataHQ grant to a registered application client. |
| External issuer is authoritative only for its namespaced assertion and control ceremony. | Authority, policy, and grants is authoritative for RataHQ delegation; Registry is authoritative for the client. |
| Does not expose an OAuth grant or imply a RataHQ person merge. | Does not authenticate the human by treating its own access token as an ID token and does not issue a general identity assertion. |

An ID token at a RataHQ API, an access token at the OIDC callback, issuer confusion, audience substitution, token exchange not explicitly profiled, or shared signing keys/parsers across the roles fails closed and is release-blocking.

## Retention, erasure and restore

Authorization request details, consent text, token material and protected subject/client metadata have purpose-specific retention. Codes and raw token secrets expire quickly and are not audit payloads. Minimal non-reconstructive tombstones may retain identifiers, keyed collision/reuse markers, lifecycle disposition, grant/client coordinates, coarse times and invalidation dependencies needed to prevent replay, resurrection or false authority. They must not become an indefinite activity history or cross-application human correlator.

Restore reconciles current client/application/tenant ownership, consent/grant revisions, subject/binding and recovery state, token/family revocation, reuse/compromise, policy/incident epochs and post-backup lifecycle evidence before any endpoint returns positive status. Unresolved scope remains fenced/unavailable.

## Required verification

- protocol fixtures cover PAR/RAR/PKCE, exact redirect matching, mix-up, request-URI/front-channel replay, code substitution/replay and client/authentication-method confusion;
- state-machine and concurrency tests cover every transition, one-code/one-redemption cardinality, refresh rotation/reuse and revoke/issue races;
- cut tests mutate client, tenant/application, subject/binding, consent, grant, policy and incident state immediately before every listed validation cut and prove stale authority cannot pass;
- lifecycle tests cover suspension, transfer, unlink/provider loss, revocation, expiry, contest, recovery, duplicate/merge/split fencing and restore non-resurrection;
- role-separation tests inject ID tokens into API paths and access tokens into OIDC paths and prove key/parser/audience/issuer separation; and
- operation tests bind token-authorized commands to the canonical [Operation lifecycle](operation-receipt-and-effect-lifecycle.md) and prove cancellation or token revocation cannot falsify an already committed effect.

## Release-blocking failures

Release is blocked by an unowned OAuth artifact; a client without exactly one application/tenant; mutable tenant transfer of a client; more than one current consent/grant/code for one transaction; code replay; multiple live refresh generations; stale positive introspection; a cut that trusts issuance-time authority; token scope widening; grant survival after required revocation/unlink/compromise; silent OAuth-artifact reassignment during identity correction; OIDC/OAuth issuer, audience, key, parser or endpoint confusion; or any claim that authentication, consent or token possession establishes personhood, evidence truth or domain authorization by itself.
