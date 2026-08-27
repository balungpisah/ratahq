---
type: Model
title: System context and module map
description: RataHQ is a multi-application trust-ledger service with explicit actors, trust boundaries, deep module ownership, and fail-closed flows.
tags:
  - architecture
  - system-context
  - boundaries
status: draft
normative_stability: proposed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# System context and module map

RataHQ is passport and evidence infrastructure used by many edge applications. Its north star remains that trust earned in one community may help an identity context begin a bounded relationship somewhere new. It stores and transforms governed claims; it does not certify a whole person, manufacture global personhood, or let an application reinterpret evidence as universal reputation.

## Actors and authority

| Actor | May do | Never gains merely by participating |
| --- | --- | --- |
| Subject controller | Control an identity context, authorize linkage and disclosure, contest claims, and exercise applicable lifecycle rights | Authority to rewrite another claimant's testimony or demand positive standing |
| Application operator | Register an application, authenticate its calls, submit authorized claims, and request governed outputs | Community authority, recipient authority, payer privilege, or constitutional authority |
| Tenant administrator | Administer an isolation and billing boundary and its applications | Authority over subject linkage, evidence truth, graph eligibility, or another tenant |
| Community authority | Define and administer claims within a declared community mandate | Recipient authority or platform constitutional authority |
| Recipient or relying party | Receive an authorized projection for one [reliance proposition](../trust/reliance-proposition.md) and accept its duties | General discovery, onward use, or access to hidden identity linkage |
| Payer | Pay an invoice or fund operation | Access, ranking influence, governance vote, or evidentiary authority |
| Constitutional authority | Approve platform-wide rules through [constitutional governance](../governance/constitutional-governance.md) | Ownership of a subject, community, or recipient decision |
| Evidence issuer or witness | Assert only within its provenance and observation authority | Login authority, identity-linkage authority, or universal truth |
| Authentication provider | Supply a bounded authentication fact through an adapter | Proof of biological personhood, character, contribution, or authorization to use evidence |
| Independent reviewer or auditor | Evaluate a declared control or decision within a mandate | Operational mutation rights or ambient dossier access |
| Platform operator | Operate approved mechanisms under least privilege and audited procedures | Permission to bypass subject rights or constitutional limits for convenience |

One organization can occupy multiple roles only through separately recorded grants. Payment, application ownership, community administration, recipient use, and constitutional governance are never inferred from one another.

## Trust boundaries

1. **Subject-device boundary.** Browsers, mobile clients, authenticators, and recovery channels are untrusted until a bounded proof is verified; device possession does not settle personhood.
2. **Application and tenant boundary.** Every request is bound to an application and exactly one tenant isolation context. A standalone application receives a system-created singleton tenant; missing tenant context is never encoded as null or inferred independently by a downstream module. Identifiers, credentials, quotas, configuration, and results cannot leak across this boundary.
3. **External-provider boundary.** OAuth/OIDC issuers, credential issuers, webhooks, and community applications can be stale, compromised, replayed, reassigned, or unavailable. Their assertions retain source and namespace.
4. **Control-plane boundary.** Registration, policy publication, key rotation, operator access, and emergency action are higher-risk than ordinary data-plane requests and require separate authority and audit.
5. **Authoritative-data boundary.** Identity binding, application registry, grants, and ledger claims each have one authoritative owner. A cache, search index, graph, analytics store, or projection cannot become the source of truth.
6. **Derivation boundary.** Graph eligibility and derived trust outputs are versioned interpretations of authorized source state, never facts that may flow backward to alter claims or identity.
7. **Recipient boundary.** Delivery loses technical control over human memory and unauthorized copies. Consequence-appropriate assurance and remedy remain mandatory under [recipient assurance](../trust/recipient-assurance-and-remedy.md).
8. **Operations and audit boundary.** Production operators and audit readers receive task-bounded access. Logs are privacy-bounded evidence, not a second passport.

## Module map

| Deep module | Owns | Public seam | Must not decide |
| --- | --- | --- | --- |
| Tenant and application registry | Application identity, tenant membership, lifecycle, credentials, quotas, integration configuration | Registered application context or explicit refusal | Community mandate, subject linkage, evidence truth, or trust output |
| Identity resolution and binding | RataHQ identity contexts, external-principal bindings, conflicts, merge/split records, privacy-preserving app handles | Resolve, link, unlink, transfer, recover, suspend; provider adapters remain internal | Personhood, evidence admission, graph eligibility, disclosure, or recipient purpose |
| Authentication and session | Authentication ceremonies, authenticators, assurance facts, sessions, reauthentication, recovery process | Authenticated actor/session facts or challenge/refusal | Authorization, identity merge, claim truth, or standing |
| Authority, policy, and grants | Versioned policy sets, grants, delegations, revocation, consequence-to-minimum Assurance requirements, proposition-specific assurance decisions, decision context, and safe reason categories | Permit, deny, challenge, or unavailable at every decision point | Recipient/processor control evidence, claim truth, contextual explanation artifacts, or model usefulness |
| Recipient assurance evidence and lifecycle | Recipient and downstream-processor control evidence/attestations, provenance, verification, independent assessment, scope, reviewer authority, dispute, breach, suspension, repair, revocation, expiry, retirement, and assurance/invalidation watermarks | Current minimized assurance snapshot or typed lifecycle outcome/refusal | Minimum-package policy, proposition permit, recipient self-approval for material/high claims, disclosure, or treating a receipt as compliance |
| Information-flow and disclosure enforcement | Secrecy/integrity labels, flow decisions, declassification/endorsement references, obligations, and exact effect binding | Permit, deny, challenge, unavailable, or quarantine for one labeled flow | Authority, claim truth, identity linkage, substantive interpretation, or recipient selection |
| Evidence ledger | Claims, provenance, consent and authority references, lifecycle events, dependency links, idempotent ingestion | Accepted/rejected command and authorized source view | Standing, personhood, or silent erasure of history |
| Graph and derivation runtime | Immutable pre-run Derivation specifications/Run authorizations, immutable linked run records/Result manifests, eligible typed graph snapshots, methods, lineage, invalidation, uncertainty | Versioned result/run record or unavailable | Post-hoc run authorization, admission policy, recipient authorization, or mutation of source evidence |
| Passport projection and disclosure | Purpose-bound selection, redaction, freshness, exact assurance-decision reference, delivery lifecycle and projection/delivery receipts | Authorized projection package and lifecycle notices | Recipient control evidence/assessment, compliance, new evidence, hidden linkage, or expanded purpose |
| Contextual explanation | Rebuildable explanation artifacts, exact decision lineage, uncertainty, redaction, comprehension evidence, and contest routes | Faithful purpose/recipient-specific explanation or typed refusal | Target decision, disclosure authority, factual truth, unsupported causality, or substantive favorability |
| Application API and event delivery | Protocol envelopes, command/query routing, subscriptions, retries, rate limits, compatibility | Versioned API and event contract | Bypassing an owning module because a caller is trusted |
| Search and read model | Rebuildable authorization-partitioned indexes, indexed watermarks, invalidation, and safe query diagnostics | Authorized results with explicit freshness/completeness or typed refusal | Identity linkage, person discovery, source conflict, graph eligibility, or claim truth |
| Audit and accountability | Minimized audit events, integrity checkpoints, audit-pipeline coverage/gaps, case-scoped views, export manifests, and derived accountability evidence | Bounded accountability evidence | Product/runtime health, release or incident source state; product policy; remedy outcome; or ambient access to protected content |

The boundaries are logical contracts, not a requirement for separate services. A single deployable may contain several deep modules if ownership, interfaces, transactions, access controls, and independent tests preserve the seams.

Operational health and capacity remain authoritative in [reliability, observability, and capacity](../operations/reliability-observability-and-capacity.md); release and change state in [deployment, configuration, and change](../operations/deployment-configuration-and-change.md); incident case state and response commands in [abuse, safety, and incident response](../operations/abuse-safety-and-incident-response.md); and continuity execution state in [disaster recovery and continuity](../operations/disaster-recovery-and-continuity.md). The Audit and accountability module may retain minimized causal references to those owners and derive coverage or accountability evidence, but it cannot mutate or replace their records.

## Data flow

1. **Onboard:** the registry validates an accountable operator, creates or selects exactly one administrative tenant namespace, and creates a versioned application record. A standalone application receives a system-created singleton tenant. No evidence or subject access exists yet.
2. **Authenticate:** an adapter verifies a ceremony; the authentication module emits bounded actor, client, assurance, and freshness facts.
3. **Resolve or bind:** identity resolution constructs the exact external-principal namespace as the provider adapter's versioned tagged scope `(scope-kind, scope-id)` and either resolves one active binding or enters an explicit link/conflict path. It never guesses the scope—or identity—from email, name, activity, or graph similarity.
4. **Authorize and constrain flow:** the policy decision evaluates actor, subject, application, tenant, resource, action, purpose, recipient, proposition, delegation, assurance, and policy versions. The information-flow module independently validates labeled inputs, transformation, destination, and proposed effect. Steps 1–3 use only the separate, fixed-purpose [control-metadata bootstrap](control-metadata-bootstrap-and-recovery.md); both ordinary decisions occur before any substantive/product protected read, write, derivation, bulk operation, or delivery.
5. **Ingest:** the ledger validates authority, provenance, consent, schema and idempotency, then records an accepted claim or explicit rejection.
6. **Establish recipient assurance:** the assurance-evidence owner returns the current minimized recipient and downstream-processor snapshot with exact aggregate revisions and assurance/invalidation watermarks. Policy compares it with the governed Assurance requirement and records a proposition-specific decision. A recipient cannot self-approve material/high claims; unknown or stale state is unavailable.
7. **Derive:** graph eligibility selects only authorized source versions. An immutable pre-run Derivation specification fixes authorization, source/invalidation cut, eligible dependencies, method/configuration, and randomness before computation; a separately immutable run record links it and reports result identity/digest, uncertainty, freshness, equivalence, and publication disposition.
8. **Project, explain, and disclose:** the projection module binds selection to one approved purpose and recipient, the exact current assurance decision and underlying assurance revisions/watermarks, and applies minimization; the explanation module produces only authorized faithful reasons at the permitted depth; current authorization and flow decisions bind the actual delivery effect and lifecycle state. The resulting receipt is an observation, never assurance evidence.
9. **React:** corrections, disputes, revocations, unlinking, policy changes, source loss, erasure, compromise, recipient/processor evidence expiry or change, breach, suspension, and retirement advance invalidation, make stale positive decisions unusable, invalidate dependent state, and deliver notices or refusal according to [projection lifecycle delivery](../trust/projection-lifecycle-delivery.md).

Each hop carries stable request/event identity, causation, `ApplicationId` and its canonical non-null `TenantId`, actor, subject context when applicable, purpose, policy version, data classification, and trace correlation. The same tenant value and external-namespace scope tag/value participate in policy, uniqueness, cache, audit, event, and migration keys. Payload minimization applies at every seam.

## Fail-closed and unavailable outcomes

`deny` means a known policy prohibits an operation. `challenge` means fresh or stronger authentication is required before reevaluation. `conflict` means supplied identity or lifecycle facts cannot satisfy uniqueness or authority. `unavailable` means the system cannot establish a required dependency, freshness bound, policy, recipient assurance, derivation, or control. These are distinct, stable outcomes; none is converted to success by a timeout, retry, administrator convenience, payment status, cached positive result, or partial response.

RataHQ fails closed when tenant context is absent, identity resolution is ambiguous, a binding is conflicted or suspended, policy cannot be evaluated, revocation freshness is outside its bound, source lineage is missing, a required derivation is stale, disclosure authority is absent, recipient assurance fails, or an integration response is incomplete. It may accept a durable command while an authorized projection is temporarily unavailable, but it must not present old projection state as current.

## Required production evidence

- Executable context and data-flow tests showing no module can bypass identity resolution, authorization, ledger admission, or disclosure enforcement.
- Tenant-isolation, cross-application non-enumeration, confused-deputy, replay, stale-cache, partial-failure, and dependency-unavailability tests.
- An ownership register mapping every authoritative record, mutation, event, cache, projection, operator role, and recovery procedure to one accountable module, including distinct recipient-assurance requirement, evidence/lifecycle, decision, and receipt owners.
- Trace evidence that decisions retain application, tenant, actor, subject, purpose, policy, lineage, and lifecycle correlation without logging prohibited content.
- Operational exercises for provider outage, policy outage, graph backlog, credential compromise, recipient evidence expiry, downstream-processor change, breach/suspension, and restoration of current assurance revisions/watermarks from authoritative state.

## Release-blocking failures

Release is blocked by any ambiguous source of truth; implicit cross-role authority; cross-tenant or cross-application enumeration; identity guessing; a write, derivation, or delivery path without an enforcement point; fail-open dependency behavior; a projection that hides staleness; unversioned policy or derivation; unreplayable authoritative state; or inability to attribute a consequential action to an actor and application.

## Technology-selection boundary

This map selects responsibilities, ownership, flows, failure semantics, and evidence obligations. It does not select a programming language, process topology, database, graph engine, identity provider, policy engine, queue, cloud, or deployment model. Technology selection must demonstrate these contracts; it cannot weaken them. A second language or service is justified only by measured operational benefit that exceeds the added seam, supply-chain, observability, and incident-response cost.

## Standards used as mechanism references

- [OpenID Connect Core 1.0](https://openid.net/specs/openid-connect-core-1_0.html) distinguishes authentication and identity claims; it does not decide RataHQ linkage, personhood, or disclosure policy.
- [OAuth 2.0 Security Best Current Practice, RFC 9700](https://www.rfc-editor.org/rfc/rfc9700.html) informs adapter hardening and token handling, not RataHQ authority.
- [CloudEvents 1.0.2](https://github.com/cloudevents/spec/blob/v1.0.2/cloudevents/spec.md) supplies useful interoperable event-envelope conventions; it does not provide delivery exactly once or choose ledger semantics.
