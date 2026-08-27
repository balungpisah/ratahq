---
type: Architecture
title: Security and privacy engineering
description: Security and privacy controls protect people, evidence, and service operation through owned threat models, isolation, verification, and explicit residual-risk decisions.
tags:
  - operations
  - security
  - privacy
  - risk
status: draft
normative_stability: agreed
mechanism_maturity: conceptually_selected
evidence_level: reasoned
---

# Security and privacy engineering

Security protects the confidentiality, integrity, availability, and accountable use of RataHQ's systems. Privacy engineering limits the adverse consequences of collecting, linking, deriving, disclosing, and retaining information about people. Neither discipline proves that a claim is true, that a relationship is legitimate, or that a person is trustworthy. Cryptography, authentication, anomaly detection, and security certification supply bounded evidence about controls; they do not override [provenance is not truth](../vision/founding-laws.md), [identity plurality](../passport/identity-plurality.md), semantic containment, or a required `unavailable` result.

## Invariants inherited from the trust foundation

- Person control, purpose limitation, data minimization, legitimate identity non-linkage, contest, refusal, and exit are security properties, not optional interface features.
- A tenant, application, community, recipient, payer, operator, and governance authority receive only separately constituted capabilities. Registration or payment grants none of the others.
- Hidden identity linkage must not affect graph eligibility, output availability, scores, warnings, or error shape in a way that reveals the linkage. Isolation covers inference and observability as well as direct reads.
- A protected record may be authentic and intact yet false, unfair, stale, irrelevant, or outside the requested reliance proposition. Security tooling never upgrades its semantic authority.
- When policy, identity assurance, source integrity, purpose, or dependency state is insufficient, the protected behavior is deny, quarantine, or [refusal](../trust/technology-affordances-and-limits.md), not silent broadening.

## Assets and protected properties

The security owner maintains a versioned asset-and-flow register covering canonical human records and external-application membership bindings; private linkage claims; credentials, sessions, keys, and secrets; ledger assertions and evidence references; provenance and policy history; graph snapshots and derivations; disclosed projections; dispute and safety material; audit evidence; source code, build artifacts, configuration, infrastructure, backups, exports, observability data, and administrative channels. Each entry names its accountable owner, data classification, authorized purposes, trust zone, dependencies, recovery objective, retention rule, and consequences of confidentiality, integrity, availability, or privacy failure.

The register includes people and authority as assets at risk: subjects, nonparticipants, recipients, reporters, reviewers, operators, stewards, and affected third parties. Harassment, dossier creation, retaliation, discriminatory inference, coercive linking, denial of remedy, semantic laundering, and availability manipulation are first-class harms even when no conventional confidentiality breach occurs.

## Actors and threat model

Threat modeling covers unauthenticated outsiders; malicious or compromised tenants and applications; colluding communities, anchors, issuers, and recipients; account takeover; credential stuffing; output probing; Sybil and reciprocal-inflation actors; malicious insiders; overprivileged support staff; compromised dependencies and build systems; cloud and identity providers; researchers; and accidental operator error. The model traces abuse cases across admission, authentication, linking, ingestion, retention, graph computation, projection, disclosure, export, dispute, deletion, and incident response.

Every material design or change has a threat-model record naming assets, actors, entry points, data flows, trust assumptions, privacy harms, mitigations, detection, affected populations, residual risk, and an owner. Threat models are reviewed before implementation, before production promotion, after a material architecture or purpose change, after a serious incident, and on a fixed schedule. Automated scanning is supporting evidence, never the threat model itself.

A security and privacy impact assessment is mandatory for a new high-consequence use, sensitive data class, identity-linking path, cross-context derivation, monitoring capability, external recipient class, or materially changed threat. It records alternatives including noncollection and no-feature, necessity and proportionality, affected-person consultation where safe, nonparticipants, protected or vulnerable groups, mitigations, unresolved harms, and approval. An assessment that exists only after implementation cannot authorize launch retroactively.

## Trust zones and isolation

Trust zones are explicit at least for public clients; edge applications and tenant namespaces; identity-provider adapters; policy decision and enforcement points; ingestion quarantine; authoritative ledger writes; graph and derivation workers; disclosure delivery; webhook signing and hostile-destination egress; signing-metadata publication; operator and support tooling; audit evidence; key custody; backup and recovery; and external vendors. Every crossing has authenticated workload identity, narrow authorization, input and output validation, rate and resource bounds, encrypted transport where applicable, versioned contracts, auditable decisions, and a fail-closed behavior.

Tenant isolation applies to storage, caches, indexes, queues, object names, metrics, logs, exports, backups, support tools, and error responses. Cross-tenant operations require an explicit product contract and authority rather than a privileged query. Production and nonproduction use separate identities, data, secrets, network paths, and administrative authority; production personal data is not copied into development by default. Synthetic or irreversibly transformed fixtures are preferred, and any exception is purpose-bound, approved, time-limited, inventoried, and destroyed with evidence.

Provider controls, including physical and facility protection, are inherited only to the documented extent of current contractual and independent evidence. Provider administration, support, account recovery, control-plane access, organization ownership transfer, and billing-account compromise are modeled as privileged attack paths. RataHQ retains an independently controlled recovery and provider-exit route proportional to the service's consequence.

## Webhook integrity and egress safety

[Event delivery security and control notices](../architecture/event-delivery-security-and-control-notices.md) is the authoritative public-delivery security profile. It prevents one canonical event, causation, operation, or trace coordinate from becoming a cross-application oracle; signs unpredictable `subscription_id` and per-attempt `delivery_id` together with the exact body and registered public target; fixes the signature label, algorithm identifier, component order and parameters; and requires receiver deduplication in the same source/subscription scope.

Signing-key metadata is accepted only from the preconfigured environment issuer and exact schema/audience under the registered trust anchor. Cache duration is finite; epoch rollback, unknown key after one bounded refresh, wrong use/algorithm, invalid activation window, revocation, and compromise fail closed. Normal overlap is derived from delivery, cache, and skew bounds; compromised keys do not receive overlap grace. Pending delivery is reissued under a safe key and new attempt ID, while already processed effects enter incident reconciliation rather than being silently replayed.

Outbound webhook destinations are hostile input. Creation and every material destination/DNS/ownership change require endpoint-control challenge and revalidation. Every connection resolves and classifies all addresses, rejects any prohibited result, pins the socket to an allowed result, validates the registered host through TLS, forbids redirects/credentials/proxy-variable rerouting, and applies finite connect, TLS, first-byte, total, response-header, and response-body limits. An internal proxy may carry the registered public target only over an authenticated stripped-header channel; arbitrary forwarded headers never define signed `@target-uri`.

Delivery security and application authorization remain separate. A valid signature cannot widen event selection; a successful endpoint challenge cannot authorize data; and a revoked data grant cannot enable ordinary catch-up. Conversely, revocation cannot suppress a separately constituted minimized control-notice duty with protected capacity and remedy escalation.

## Least privilege and secure defaults

Human and workload access is deny by default, purpose-bound, time-bounded where practical, and separated by role. Privileged actions require strong authentication, just-in-time elevation, approval proportional to consequence, and an immutable-enough audit trail. Joiner, mover, leaver, service-identity, dormant-account, emergency-access, and periodic access-review procedures have named owners and deadlines. No standing production access exists merely because a person is a developer, founder, tenant administrator, payer, or support agent.

Secure default behavior includes private canonical human records and membership linkage; no participant enumeration; no cross-application linkage disclosure; no ambient graph browsing; minimum data collection; no debug endpoints or default credentials; bounded request and graph work; safe parser and serialization settings; explicit outbound destinations; nonverbose public errors; protected administrative surfaces; and refusal on unknown policy or dependency state. A feature launches disabled until its authorization, isolation, observability, deletion, recovery, and abuse controls pass their gates.

## Engineering and vulnerability lifecycle

Security requirements enter design and acceptance criteria. Implementation uses peer review, automated static and dependency analysis, secret detection, configuration and infrastructure checks, test isolation, reproducible delivery evidence, and adversarial tests appropriate to the changed surface. Findings enter one vulnerability register with source, affected versions and tenants, exploitability, person and trust harms, severity rationale, owner, remediation deadline, compensating control, disclosure state, and closure evidence.

An authenticated vulnerability-reporting channel, safe-harbor posture, triage target, coordinated disclosure procedure, and dependency-notification intake exist before public exposure. Severity may not be lowered merely because exploitation is not yet public. An overdue or actively exploited material finding blocks promotion, disables the affected path, or invokes an independently approved time-limited exception with monitoring and expiry.

Independent penetration testing covers tenant separation, authentication and recovery, authorization bypass, linkage confidentiality, ingestion and webhook abuse, injection and deserialization, graph/resource exhaustion, disclosure grants, export and deletion, operator tooling, audit access, key compromise, and chained failures. It occurs before initial production use, after material boundary changes, and periodically according to risk. Retesting must prove closure; a report alone is not closure.

## Residual risk and exceptions

The security owner proposes residual risk; the accountable service owner owns remediation; and an authority independent of delivery accepts only specifically described, measured residual risk. Acceptance identifies affected people and tenants, purpose, attack preconditions, potential impact, compensating controls, monitoring, expiry, revocation trigger, and review date. High-consequence exceptions require privacy and governance review. No exception may waive person control, legitimate identity plurality, purpose limitation, semantic containment, contest, recipient duties, or a mandatory refusal.

Expired, unowned, unmeasured, or materially changed exceptions become release blockers. Risk acceptance never converts an unsupported trust output into a supported one.

## Control ledger and lifecycle state

Each security or privacy control has one ledger row with `control_id`, scope and threat, accountable owner, operator, required artifact, verification gate, dependencies, current state, evidence links, last and next review, failure behavior, rollback or containment action, exception and expiry, and retirement evidence. States are deliberately noninterchangeable:

1. **documented** — the contract and owner exist; no functioning-control claim follows;
2. **implemented** — the control works in an isolated environment with review and test evidence;
3. **integrated** — all intended enforcement points and failure paths use it in a production-like system;
4. **production-validated** — current production evidence, monitoring, exercises, and independent review demonstrate the bounded claim;
5. **retired** — use is disabled, dependencies migrated, access removed, retained artifacts disposed under policy, and retirement verified.

Promotion is monotonic only through fresh evidence; a failed test, expired evidence, changed threat, bypass, incident, or broken dependency demotes the control. No card in this knowledge foundation is itself evidence that a control has advanced beyond `documented`.

## Required production evidence

| Control area | Accountable owner | Required artifact or evidence | Verification gate | Failure and rollback behavior |
| --- | --- | --- | --- | --- |
| Assets, flows, and classification | Security owner with data stewards | Current asset/data-flow register reconciled to deployed inventory | Independent sample finds no unowned material asset or undocumented zone crossing | Block release; disable or quarantine the unknown flow |
| Threat and privacy modeling | Product security owner with privacy owner | Reviewed abuse cases, data-flow diagrams, mitigations, residual-risk decisions | Design review and adversarial test trace every material threat to an effective control | Return design to `documented`; keep feature disabled |
| Identity, authorization, and isolation | Platform security owner | Role/capability matrix, policy tests, tenant-boundary and noninterference results | Negative tests and penetration test show deny-by-default and cross-tenant isolation | Revoke access, rotate credentials, isolate tenant or service, roll back release |
| Secure engineering | Engineering owner | Review records, static/dependency/configuration results, security test suite and closure records | CI and independent release review have no unaccepted blocker | Stop promotion and revert or disable affected artifact |
| Vulnerability management | Product security owner | Inventory, SLAs, triage history, exploit monitoring, remediation and retest evidence | No overdue critical/material issue; accepted residual risks remain valid | Patch, mitigate, withdraw version, or invoke incident response |
| Penetration and abuse testing | Independent test owner | Scoped report, tester independence, evidence bundle, remediation and clean retest | Initial and periodic tests cover all declared trust zones and high-harm journeys | Refuse production entry or suspend the affected capability |
| Residual risk | Accountable risk authority | Signed, expiring acceptance with affected parties, metrics, compensating controls, and triggers | Independent review verifies scope, authority, evidence, and unexpired status | Exception expires automatically; fail closed until repaired or reaccepted |
| External event delivery | Platform security owner with application-delivery owner | Scoped-ID fixtures, exact signature profile and key metadata, egress policy, DNS/SSRF/rebinding suite, key compromise and post-revocation notice exercises | Two recipients cannot join by any exposed ID; cross-subscription replay, target ambiguity, forbidden address, stale/revoked key, unbounded response, and ordinary catch-up after revocation all fail closed | Suspend ordinary delivery, rotate/revoke keys, contain egress; preserve only independently authorized minimized control notices and incident/remedy handling |

Evidence must identify the exact release, configuration, policy, data region, tenant class, and test date. Screenshots, policies, scan summaries, or vendor assurances without reproducible scope and results are insufficient.

## Release-blocking failures

Production entry or continued operation is blocked when a material asset, trust-zone crossing, privileged path, or tenant boundary is unowned or untested; a required policy defaults open; linkage confidentiality or purpose limitation can be bypassed; a canonical/cross-subscription event handle is exposed; webhook signature omits subscription/delivery/target binding; signing metadata is ambiguous, unbounded, stale, rolled back, revoked, or compromised without fail-closed response; DNS is not reclassified and pinned at connection; redirects, credentials or unbounded receiver work are possible; an exploitable material vulnerability lacks an effective mitigation; penetration-test closure is absent; production secrets or data entered an unauthorized environment; required monitoring or response is unavailable; or residual risk is missing, expired, beyond authority, or violates a founding law.

The default rollback is the narrowest proven-safe prior version. If data, policy, schema, or external disclosure cannot be safely reversed, the owner disables the affected write, derivation, or disclosure path, preserves minimum accountable evidence, serves an explicit degraded or `unavailable` outcome, and enters incident handling. Availability pressure does not authorize insecure continuation.

## Technology-selection boundary

This contract does not choose an implementation language, cloud, network architecture, identity provider, authorization engine, scanner, SIEM, secrets manager, database, sandbox, or penetration-test vendor. Selection must show how the candidate enforces every invariant, how it fails, how it is independently tested, how it can be replaced, and how its operational evidence is exported. Language and platform choices affect memory safety, concurrency failure modes, library exposure, isolation, verification, hiring, and operations, but none may redefine the trust model.

## Primary references and limitations

- [NIST Cybersecurity Framework 2.0](https://www.nist.gov/cyberframework) supplies risk-governance outcomes across Govern, Identify, Protect, Detect, Respond, and Recover; it is outcome-oriented and does not select RataHQ controls.
- [NIST Privacy Framework 1.0](https://csrc.nist.gov/pubs/cswp/10/nist-privacy-framework-version-10/final) supplies a technology-, sector-, law-, and jurisdiction-agnostic privacy-risk vocabulary; it is not legal compliance evidence.
- [OWASP ASVS](https://owasp.org/www-project-application-security-verification-standard/) supplies versioned application-security verification requirements; the exact ASVS version and applicable level must be selected and evidenced at architecture time.
