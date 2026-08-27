# Gates: platform, identity, tenancy, and integration shell

Scope: Technology-neutral module contracts for the RataHQ runtime shell, including multi-application identity binding and external integration.

- [x] P1: A system-context card names actors, trust boundaries, module seams, data flows, and unavailable/fail-closed outcomes.
  CHECK: test -f knowledge/architecture/system-context-and-module-map.md && rg -n 'Trust boundaries|Module map|Data flow|Fail-closed|technology-selection' knowledge/architecture/system-context-and-module-map.md
  EXPECT: Five matching architecture sections.
  EVIDENCE: Parent replay: `P1_OK`; actors, trust boundaries, module map, data flow, fail-closed outcomes, and technology-selection seams are present.

- [x] P2: Tenant/application registration is distinct from community, recipient, payer, and governance authority and has lifecycle, quotas, credentials, policies, suspension, and deletion semantics.
  CHECK: test -f knowledge/architecture/tenant-and-application-registry.md && rg -n 'Application record|Role separation|Lifecycle|quota|credential|suspend|delete' knowledge/architecture/tenant-and-application-registry.md
  EXPECT: Registration, role, control, and lifecycle contracts are present.
  EVIDENCE: Parent replay: `P2_OK`; the registry separates application lifecycle from community, recipient, payer, and constitutional authority.

- [x] P3: One canonical `SubjectId` denotes one actual human; many OAuth/direct-signup application memberships and external principals bind to that person with exact application/tenant cardinality, honest duplicate uncertainty, merge/split repair, privacy, invalidation, and audit contracts.
  CHECK: test -f knowledge/architecture/identity-context-and-external-account-binding.md && rg -n 'denotes exactly one actual human|one person may have memberships in many applications|one.*ApplicationId.*one owning.*TenantId|There is no normative `InstallationId`|provisional|suspected-duplicate|Canonical merge|Erroneous-merge split|OAuth and direct signup|invalidation|Audit' knowledge/architecture/identity-context-and-external-account-binding.md
  EXPECT: The canonical human, application-membership, uncertainty, repair, and lifecycle model is explicit.
  EVIDENCE: 2026-08-28 leaf replay returned the required identity/cardinality, OAuth/direct-signup membership, no-InstallationId, provisional/duplicate, merge/split, invalidation, and audit clauses.

- [x] P4: Authentication and sessions treat OAuth/OIDC/passkeys as adapters and separate login, account control, personhood, linkage, admission, derivation, and disclosure authority.
  CHECK: test -f knowledge/architecture/authentication-session-and-recovery.md && rg -n 'OAuth|OIDC|passkey|adapter|session|personhood|linkage|admission|disclosure|recovery' knowledge/architecture/authentication-session-and-recovery.md
  EXPECT: Authentication facts and authorization boundaries are explicit.
  EVIDENCE: Parent replay: `P4_OK`; OAuth/OIDC/passkeys are adapters and all authentication/authority separations are explicit.

- [x] P5: Authorization and policy enforcement defines deny-by-default decision points, actor/subject/purpose/resource context, delegation, revocation, caching, explanation, and audit behavior.
  CHECK: test -f knowledge/architecture/authorization-and-policy-enforcement.md && rg -n 'deny by default|decision point|delegation|revocation|cache|explanation|audit' knowledge/architecture/authorization-and-policy-enforcement.md
  EXPECT: Enforcement semantics and failure behavior are explicit.
  EVIDENCE: Parent replay: `P5_OK`; deny-by-default decision points, delegation, revocation, caching, explanation, and audit are present.

- [x] P6: Ledger ingestion, graph derivation, projections, and external integrations have idempotency, ordering, versioning, consistency, replay, backpressure, rate-limit, webhook/event, and partial-failure contracts.
  CHECK: test -f knowledge/architecture/ledger-graph-and-projection-runtime.md && test -f knowledge/architecture/application-api-and-event-contract.md && rg -n 'idempoten|ordering|version|consisten|replay|backpressure|partial failure' knowledge/architecture/ledger-graph-and-projection-runtime.md && rg -n 'rate limit|webhook|event|retry|idempoten|version|deprecat' knowledge/architecture/application-api-and-event-contract.md
  EXPECT: Internal processing and external integration behavior are both explicit.
  EVIDENCE: Parent replay: `P6_OK`; runtime and external contracts cover ordering, replay, partial failure, rate limits, webhooks, retries, and versioning.

- [x] P7: Technology selection has explicit fitness evidence and a one-primary-language default; polyglot expansion requires a measured capability gap and accounts for interoperability, deployment, security, observability, hiring, and lifecycle cost.
  CHECK: test -f knowledge/architecture/technology-selection-and-polyglot-policy.md && rg -n 'one primary language|measured capability gap|interoperab|deployment|security|observability|hiring|lifecycle cost|decision record|benchmark' knowledge/architecture/technology-selection-and-polyglot-policy.md
  EXPECT: Technology neutrality and implementation-choice consequences are both explicit.
  EVIDENCE: Parent replay: `P7_OK`; the one-primary-language default and measured polyglot exception criteria are explicit.
