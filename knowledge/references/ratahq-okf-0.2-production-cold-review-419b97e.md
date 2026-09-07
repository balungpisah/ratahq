# RataHQ OKF 0.2 — independent cold adversarial production-documentation review

## Verification header

| Item | Verified value |
| --- | --- |
| Repository | `/Users/laptopdp/Developer/sabrang/ratahq` |
| Exact immutable target | `419b97ebff8d4114acfa2b5452b0fd927f771d8a` |
| `HEAD` before substantive reading | `419b97ebff8d4114acfa2b5452b0fd927f771d8a` |
| Worktree before substantive reading | Clean; `git status --porcelain=v1` produced no output |
| Review date | 2026-08-27, Asia/Jakarta |
| Immutable export | `/tmp/ratahq-production-review.HLbjDO` |
| Tracked files read | 144 |
| Tracked lines read | 13,525 |
| Authored concept cards read | 100 |
| New architecture/operations cards read | 21 |
| Readiness rows audited | 40 |
| Repository mutation | None; all review work and mutants stayed under `/tmp` |

The hard precondition was checked before substantive reading:

```text
git rev-parse HEAD
git status --porcelain=v1
```

The first command returned the exact target above. The second returned no entries. I exported that commit with `git archive` into the fresh directory named above and reviewed the export, not the checkout.

The corpus included every tracked file: README, PLAN, root and leaf gates, all 100 authored cards, all 37 structured scenarios, the forty-row readiness ledger, the Grid testimony, all six preserved review reports, every reconciliation and lineage register, both review-evidence formats, and every Python and shell checker. Earlier verdicts, checked boxes, and textual checker output were treated as claims rather than semantic authority.

## Verdict

**Ready for implementation planning with bounded nonblocking implementation/validation gates.**

I found **0 Blockers, 0 Majors, 3 Minors, and 4 Notes**.

The expanded bundle now documents the responsibilities needed to plan a production implementation without silently collapsing a RataHQ identity into an OAuth account, a tenant into a community, authentication into authorization, evidence into truth, or operational success into valid trust. The three minor findings are local specification/checker defects with small repairs. None changes the north star, authority model, identity plurality, evidence semantics, or safe fallback.

This verdict does not say RataHQ is production-ready. Every readiness row is correctly still `documented`. It says implementation planning may begin because owners, required artifacts, gates, failure states, lifecycle states, and technology-selection boundaries are present. Production entry remains gated by implemented, integrated, and production-validated evidence for the exact release and scope.

## Severity definitions

- **Blocker:** unresolved concept, authority, precedence, or missing production domain that permits materially incompatible implementations or defeats a founding invariant.
- **Major:** significant gap that must be repaired before implementation planning can responsibly assign modules and work.
- **Minor:** local inconsistency, stale reference, or checker defect whose intended contract is otherwise determinate.
- **Note:** bounded later implementation or validation obligation that already has an owner, gate, and safe fallback.

## Reconstructed product and architecture

RataHQ is passport and evidence infrastructure for many edge applications. Its north star remains: **trust earned somewhere should help a person begin somewhere new**. The job market is one edge use, not the system's definition.

The production-documentation architecture is coherent as the following responsibility chain:

1. A tenant/application registry admits an accountable integration and gives it an isolated audience, lifecycle, credentials, quotas, capabilities, and policy context. Registration does not grant community, recipient, payer, subject, evidence, or constitutional authority.
2. Authentication adapters validate bounded facts from OAuth, OIDC, passkeys/WebAuthn, institutional SSO, or future mechanisms. Those facts cannot directly mutate an identity context, binding, claim, graph, projection, grant, or policy.
3. A `SubjectId` identifies one RataHQ identity context, not one biological human, legal person, provider account, or public profile. A person may retain multiple deliberately unlinked contexts.
4. One context may bind many exact external principals. Each active external key resolves to at most one context in its exact namespace. Linking, unlinking, conflict, transfer, merge, split, recovery, provider loss/recycling, compromise, suspension, and tombstone are explicit transitions.
5. Authorization evaluates actor, subject, application/tenant, action, resource, purpose, recipient, proposition, assurance, delegation, lifecycle, and versioned policies. Missing or conflicting context produces deny, challenge, conflict, or unavailable rather than an inferred permit.
6. The evidence ledger owns accepted claims and lifecycle dependencies. The typed graph is a versioned derived view. A projection is a purpose- and recipient-bound disclosure. Graphs and projections cannot mutate identity or source claims.
7. APIs and events expose those module capabilities through versioned, idempotent, retry-aware, consistency-explicit contracts. Partial results, stale state, unknown commit outcomes, duplicate events, dead letters, and deprecations are first-class.
8. Security, privacy, key custody, data governance, audit, abuse response, compliance, reliability, change, recovery, verification, supply chain, support, and retirement each have an accountable control lifecycle and release-blocking failure behavior.
9. The readiness ledger composes those responsibilities. `documented`, `implemented`, `integrated`, `production-validated`, and `retired` are not interchangeable; the weakest applicable material requirement controls.
10. Propagation and rating remain separately disabled unless their empirical, harm, privacy, comprehension, attack, and baseline gates pass. Refusal, unavailable, no-propagation, and no-rating are valid operational outcomes.

This is technology-neutral only in the correct sense: it fixes product responsibilities and observable invariants before choosing mechanisms. Programming language, runtime, database, queue, policy engine, identity provider, topology, and cloud still materially affect whether those invariants can be implemented and proven.

## Forty-row checklist and production-domain audit

### Coverage result

The forty rows are substantive rather than forty aliases. They cover:

- purpose, consequence, reliance, remedy, constituted governance, appeals, community/issuer onboarding, comprehension, localization, billing, entitlements, and payer separation;
- system boundaries, tenant/application lifecycle, identity binding, authentication, authorization, ledger/graph/projection processing, API/events, developer documentation, and sandboxing;
- propagation and rating enablement as separate empirical gates;
- security/privacy engineering, key and secret custody, privileged access, data lifecycle/residency, import/export, and audit accountability;
- service objectives, dependency budgets, telemetry, notices, webhook health, capacity, overload, fairness, and cost guardrails;
- deployment, configuration, feature flags, migrations, compatibility, supply chain, reproducible clean setup, and layered testing;
- operational ownership, on-call, support, status communication, abuse and incident handling, access review, and maintenance;
- jurisdictional compliance, accessibility, records, contracts, subprocessors, transfer, backup/restore, regional failure, provider exit, capability retirement, and complete system exit.

I found no missing production domain at the level required before implementation planning. Some rows intentionally point into more detailed evidence tables inside their canonical cards. Their gates are conjunctive: a passing subcontrol cannot offset a failed material subcontrol.

### Duplicate and collapsed-responsibility audit

All current rows have ten cells and distinct domain/capability names. Their owner classes and safe failures are nonblank. Apparent overlaps have different scopes:

- tenant onboarding governs an integration's administrative lifecycle; community onboarding governs authority to issue scoped claims;
- authentication establishes bounded facts; authorization grants exact actions;
- audit accountability governs review evidence; observability governs service health; the two cannot substitute for each other;
- deployment/migration verifies change; disaster recovery verifies recovery from loss; provider exit verifies substitutability or controlled retirement;
- human comprehension/localization verifies semantic understanding; accessibility/compliance verifies applicable inclusive and legal operation;
- billing/entitlement can enable contracted capacity but cannot affect trust semantics, queue priority for consequential work, disclosure, rating, or governance.

No responsibility is made optional merely because another row has related evidence.

### Applicability and exception audit

The checklist does not create a `not applicable` lifecycle state. Conditional inapplicability requires scope, reason, dependency search, affected user/tenant behavior, safe behavior, approver, evidence, expiry, and re-review. Expired or unknown applicability blocks release. Exceptions cannot waive founding laws, authorization, tenant/identity isolation, privacy noninterference, sufficiency, correction/remedy, or refusal/no-propagation/no-rating.

No current row uses a fake `N/A` escape. Rows with `None` state that no exception is authorized. Conditional rows require evidence before the journey or source class launches.

### Ownership, artifact, gate, and failure audit

Each current row names one accountable owner class, evidence artifact, gate, failure/rollback behavior, state, exception disposition, expiry, and re-review trigger. Detailed cards further separate accountable, operating, reviewing, privacy, security, continuity, and legal-adviser roles. Qualified counsel and independent assessors advise or review; they do not silently become the accountable system owner.

Release logic is conservative: exact scope and transitive dependencies must all be production-validated, no material failure may be averaged away, and rollback/safe-disable must itself be current. A narrower release is permitted only if exclusion of the other capability is architecturally and empirically demonstrated.

## Identity, tenancy, and account-binding audit

### Semantics that survived attack

- `SubjectId` means one governed RataHQ identity context. It does not mean one human, one legal identity, one OAuth account, or one public profile.
- One context can bind many external accounts and authentication methods.
- The active exact external key has at-most-one-context uniqueness.
- Issuer, provider subject, tenant/application subject namespace, provider comparison rules, and namespace version are material parts of identity.
- Email, telephone, username, display name, access token, device ID, and an app-local row are not canonical external identities.
- Public and pairwise OIDC subjects remain within their issuer and provider-defined client/sector scope; cross-sector correlation by heuristic is forbidden.
- Link creation and active-key reservation are one authoritative atomic operation with idempotent retry.
- Collision produces quarantine/conflict, not auto-merge, older-account preference, or revelation of the other context.
- Provider reassignment/recycling changes namespace continuity and cannot transfer old evidence, grants, sessions, or standing to the new holder.
- Unlinking revokes resolution and dependent sessions but does not silently move or erase historical claims.
- Transfer, merge, split, recovery, and reattribution remain separate operations with separate authority.
- Recovery restores bounded control and creates a new credential/session epoch; it cannot create linkage, reactivate claims, enable graph use, or authorize disclosure.
- Tombstones are minimal, non-reusable, non-searchable, retention-governed collision/accountability records.
- Every application sees an application-scoped handle, not the canonical `SubjectId`, another application's handle, or another provider subject.
- Hidden links cannot alter standing, availability, confidence, explanation, ranking, or action outside a deliberately authorized process.

### Multi-role separation

Tenant/application administrator, community authority, recipient/relying party, payer, constitutional authority, evidence issuer, authentication provider, subject controller, support operator, and auditor are separately granted roles. One organization may occupy several roles only through separately recorded grants and conflict handling. Application registration or payment grants none of the others.

This directly satisfies the multi-application shell the user requested: one RataHQ context can be linked, through explicit ceremonies, to many app-local, tenant-local, OAuth/OIDC, passkey, or other principals without making any external provider the canonical identity authority.

### Lifecycle and adversarial behavior

The contracts cover simultaneous link races, replay, login CSRF, authorization-response mix-up, session swapping, compromised application credentials, account takeover, malicious support, provider outage/key rotation, pairwise-subject confusion, provider deletion, account recycling, merge/split conflict, subject exit, and restored-backup resurrection. Failures are deny, challenge, conflict, quarantine, suspension, or unavailable—not guesses from mutable attributes.

MIN-1 below requests one small normalization clarification. It does not reopen the cardinality or privacy contract.

## Authorization, ledger, graph, API, and consistency audit

Authorization is deny-by-default at API, worker, batch, search, export, projection, webhook, administration, and direct-data seams. The decision contract separates `permit`, `deny`, `challenge`, and `unavailable`, binds permits to exact versions and effects, narrows delegation, propagates revocation, and refuses stale positive fallback.

The runtime correctly distinguishes:

- authoritative aggregate ordering from cross-stream eventual consistency;
- idempotent transport/command handling from semantic duplicate evidence;
- ledger records from graph derivations and delivered projections;
- replay against a pinned manifest from rebuilding against current state;
- source watermark from processed watermark;
- accepted asynchronous work from completed external effect;
- cancellation request from guaranteed rollback;
- internal atomicity from impossible exactly-once external delivery; and
- current, partial, stale, rebuilding, invalidated, and unavailable results.

Corrections, disputes, revocations, link changes, erasure, source loss, policy changes, and method withdrawal travel through dependency invalidation and notice. Restore must preserve identity uniqueness, tombstones, idempotency, revocation, policy, event offsets, and audit linkage and cannot resurrect forbidden state.

The API/event contract names idempotency conflict, optimistic revision, safe errors, authorization-before-pagination/counts, rate limits that do not change semantic output, signed/replay-bounded webhooks, dead-letter ownership, catch-up authorization, compatibility, deprecation, and client conformance. I found no interface shortcut around module authority.

## Privacy, security, operations, and commercial audit

Privacy is not reduced to confidentiality. The cards explicitly include coercive linking, dossier creation, retaliation, discriminatory inference, exclusion, denial of remedy, semantic laundering, and availability manipulation. Tenant isolation covers stores, caches, indexes, queues, logs, metrics, exports, support tools, backups, timing, counts, and errors.

Security has owned threat models, pre-implementation privacy impact assessment, trust zones, secure defaults, vulnerability lifecycle, penetration testing, residual-risk authority, exception expiry, and demotion when evidence or dependencies fail. Key custody includes secret-zero bootstrap, purpose/environment separation, rotation, revocation, compromise, recovery, algorithm migration, backup, break-glass, and destruction.

Data governance covers field-level inventory, minimization, provenance, residency, transfers, retention, erasure, holds, backups, restore-time tombstone replay, exports, vendor disposition, and derived-data invalidation. Audit evidence is purpose-bounded and tamper-evident without becoming a second passport or people-search surface.

Reliability distinguishes valid refusal from infrastructure failure while preserving both in metrics. It covers tail behavior, dependency budgets, notification delivery, overload, backpressure, clock uncertainty, cost, failure-domain loss, clean restore, and provider exit. Delivery covers immutable artifacts, configuration, flags, migrations, canarying, rollback, emergency changes, SBOM/provenance/signing, CI isolation, and compromise response.

Commercial operation is present and bounded: pricing, entitlements, invoicing/refunds/tax applicability, payment reconciliation, outage/chargeback behavior, and cost controls are required, while payment cannot buy access, standing, priority, evidence treatment, governance, or weaker recipient duties.

Governance operation, community onboarding, human comprehension, localization, developer documentation/sandbox, support, accessibility, and retirement are not left as product polish. They are release-gated responsibilities with owners and safe unavailability.

## Compatibility with the reviewed trust foundation

I found no new card that weakens the previously reviewed trust foundation:

- refusal, unavailable, no-propagation, and no-rating remain first-class safe outcomes;
- person control does not permit rewriting an independent claimant's testimony;
- identity plurality and non-linkage are preserved rather than treated as suspicious;
- Common remains subject-presented, per-target, named-viewer, non-enumerable, and limited/reversible;
- material/high derivations remain Common-independent at runtime and throughout design selection;
- the complete residual-influence harm inventory remains pre-result, per-measure, like-unit, conjunctive, and strictest-effect controlled;
- semantic mappings constrain discovery and transfer; they do not create competence or trust by adjacency;
- authentication and cryptographic integrity remain provenance/control facts, not truth or personhood;
- evidence sufficiency gates assessment, and rating remains optional presentation of exactly one output;
- recipient duty and remedy remain necessary after disclosure, with honest limits on recall and human memory; and
- portable trust remains a cold-start prior that yields to sufficient relevant direct experience, while recipient treatment is not independent validation.

There is no circular authority introduced by the tenant or authentication shell. Policy composition terminates in the existing constitutional charter and decision-rights matrix. Lower authorities may narrow but cannot widen superior authority; unresolved conflict is unavailable.

## Standards and technology-neutrality audit

The standards are generally used correctly as mechanism references rather than authority:

- RFC 9700 is correctly treated as the OAuth 2.0 Security Best Current Practice and supports exact redirects, PKCE, mix-up defenses, token replay protection, and audience restriction.
- OIDC Core is correctly limited to issuer/subject and authentication semantics; it does not establish RataHQ personhood, linkage, evidence, or disclosure authority.
- NIST SP 800-63B-4 is used for authentication/session/recovery assurance, not as a universal identity model.
- HTTP Semantics, Problem Details, CloudEvents, HTTP Message Signatures, OpenTelemetry, OpenFeature, SLSA, SPDX, SSDF, WCAG, GDPR, CSF, Privacy Framework, and continuity/log guidance are consistently bounded. Conformance to any one does not claim RataHQ readiness.

One status sentence became stale two days before this review: WebAuthn Level 3 is now a W3C Recommendation dated 2026-08-25, not a Candidate Recommendation. That is MIN-3.

The technology-selection card is appropriately non-neutral about consequences. It requires representative correctness, concurrency, security, ecosystem, performance, operations, observability, interoperability, staffing, lifecycle-cost, and replacement evidence. One primary production language is the default. A second language requires a measured capability gap and conjunctive deep-boundary, interoperability, deployment, security, observability, staffing, cost, and exit evidence. Budget freedom does not erase distributed-system or organizational complexity.

No card chooses Clojure, Rust, Java, Go, TypeScript, Python, a database, a graph engine, a cloud, a queue, or a service topology by implication.

## Deterministic and mutation evidence

### Passing deterministic evidence

All read-only checks relevant to the reviewed export passed:

```text
INDEX COVERAGE: complete
OKF 0.2 VALID
OKF_LINTER_TESTS_OK
REBASE COVERAGE: complete (36/36)
CORE JOB-MARKET LEAKS: 0
SCENARIOS: 37/37 present
STRUCTURED FIELDS: complete
REQUIRED THREATS: complete
TEXTUAL OUTCOME ANCHORS: 14/14 present
SEMANTIC REVIEW: human immutable review required
REVIEW FINDINGS: 27/27 disposed
FRESH REVIEW FINDINGS: 8/8 disposed
IMMUTABLE REVIEW FINDINGS: 3/3 disposed
A9919E5 FINAL REVIEW FINDINGS: 8/8 disposed
D97594F COLD REVIEW FINDINGS: 4/4 disposed
REBASE_CHECK_TESTS_OK
PRODUCTION READINESS DOMAINS: complete (21/21 cards)
IDENTITY AND TENANCY CONTRACT: complete
PRODUCTION READINESS CHECKLIST: complete
READINESS STATES: explicit
PRODUCTION READINESS DOCUMENTATION: complete
PRODUCTION_READINESS_CHECK_TESTS_OK
```

The four production leaves report 24 met and one deliberately open gate: I5, preservation of this independent immutable review. Root G34 and G35 are also correctly pending before evidence preservation.

### Additional temporary mutants

All additional mutations were confined to `/tmp/ratahq-production-mutants.dSH6Du`:

| Mutant | Result | Interpretation |
| --- | --- | --- |
| Blank the checklist's Identity owner cell | Incorrectly accepted | The checker counts rows and global headings but does not validate every required cell. |
| Replace cost-guardrail row with a duplicate quota row, retaining 40 rows | Incorrectly accepted | The checker does not require unique expected capability keys. |
| Change all current checklist state cells from `documented` to `production-validated` without evidence | Accepted | Expected limitation of a structural checker, but future state promotion needs a separate evidence verifier. |
| Append “Authentication grants rating and graph authority” | Accepted by identity phrase checker | Expected limitation of exact negative phrases; immutable human review remains semantic authority. |

The first two outcomes support MIN-2. The latter two are reported limitations rather than separate findings because the scripts explicitly disclaim semantic proof and the current authored content remains honest.

### Evidence limitations

Text presence cannot prove authority legitimacy, protocol correctness, privacy noninterference, complete data flow, attack resistance, recovery, accessibility, comprehension, or production performance. Checked Markdown gates are records, not runtime evidence. The readiness lifecycle correctly requires exact build/configuration/policy/environment evidence before promotion.

## Findings and smallest repairs

### MIN-1 — Tenant optionality and external namespace representation need one canonical normalization rule

**Severity:** Minor

**Locations:**

- `knowledge/architecture/tenant-and-application-registry.md:17,23`
- `knowledge/architecture/system-context-and-module-map.md:40,75,81`
- `knowledge/architecture/identity-context-and-external-account-binding.md:21-28,34-37`
- `knowledge/architecture/authentication-session-and-recovery.md:53`
- `knowledge/architecture/authorization-and-policy-enforcement.md:32-48`

**Issue:** The registry says a tenant is optional, but every application record has an owning `TenantId`, every request/hop is bound to a tenant, and absent tenant context fails closed. The external key also spells the namespace component as `tenant-or-application-namespace` without explicitly saying that this is a tagged scope selected by the provider adapter rather than an untyped string choice.

The intended safety contract is clear, but two implementation teams could represent a standalone application differently or choose different namespace scopes for the same provider. That can create avoidable cache-key, policy, or uniqueness differences.

**Smallest repair:** Choose one canonical rule and state it in all four cards. Prefer: every application belongs to exactly one administrative isolation namespace; a standalone app receives a system-created singleton tenant. Define the external subject namespace as a tagged `(scope-kind, scope-id)` selected and versioned by the provider adapter according to the provider's public, pairwise-sector, tenant, or application subject contract. The same tag/value participates in uniqueness, caches, audit, and migrations.

This does not change one-context-to-many-bindings, active-key uniqueness, identity plurality, or cross-application non-enumeration.

### MIN-2 — The production-readiness checker does not verify its per-row completeness claim

**Severity:** Minor

**Locations:**

- `scripts/check_production_readiness.py:147-165`
- `knowledge/operations/production-readiness-checklist.md:21-39`
- `GATES.md:171-174`

**Issue:** The checklist promises every row has one owner and all required fields. The checker counts Markdown rows and searches for domain/column text globally. It accepts a blank owner cell and can accept one duplicated row replacing another while retaining forty rows. Therefore G33's evidence overstates what the checker verifies. The authored matrix itself is complete; this is a verification defect.

**Smallest repair:** Parse the matrix as exactly ten columns; require every cell nonblank; require a unique stable capability key for each of the forty expected rows; reject duplicate keys; validate current state against the allowed enum; and add negative fixtures for blank owner, blank gate/failure/expiry/re-review, duplicate key, and unknown state. Phrase-based domain anchors may remain supplemental.

State elevation should later use a separate evidence verifier bound to exact artifacts; do not make the documentation-shape checker pretend it can establish `production-validated`.

### MIN-3 — WebAuthn Level 3 standards status is stale

**Severity:** Minor

**Location:** `knowledge/architecture/authentication-session-and-recovery.md:96`

**Issue:** The card calls Web Authentication Level 3 a current Candidate Recommendation. W3C published it as a Recommendation on 2026-08-25. The technical limitations stated by the card remain sound; only the standards status is stale.

**Smallest repair:** Replace “its current Candidate Recommendation status” with “its Recommendation status does not remove implementation and authenticator-ecosystem validation obligations,” optionally pinning the 2026-08-25 Recommendation URI.

## Important non-findings

The following seams were attacked and did not produce findings:

1. **One ID is not one human.** The canonical ID names an identity context, and multiple deliberately unlinked contexts remain legitimate.
2. **Many app/OAuth bindings are first-class.** They are not aliases in a user-profile JSON field; they have exact namespace, active uniqueness, lifecycle, provenance, and audit.
3. **OAuth is not canonical identity.** OAuth/OIDC/passkeys are adapters and cannot silently merge, admit, derive, or disclose.
4. **Account recycling is not continuity.** Mutable attributes and reassigned provider accounts cannot inherit evidence or authority.
5. **Tenant is not community.** Registration, community mandate, recipient authority, payment, and constitutional governance remain separate.
6. **Payer capture is blocked conceptually.** Commercial status may affect contracted capacity, never trust semantics or governance.
7. **Graph is not ledger.** Derivations cannot rewrite authoritative evidence or identity.
8. **Eventual consistency is not hidden.** Every projection declares watermarks, gaps, freshness, and allowed use.
9. **Exactly-once is not falsely promised.** Idempotency and reconciliation address duplicates and uncertain external effects.
10. **Privacy includes side channels.** Counts, cursors, timing, logs, errors, search, support, caches, and restored data are in scope.
11. **Admin access is not a super-role.** Named, narrow, time-bound, audited access cannot bypass constitutional limits.
12. **Documentation is not readiness.** Every row remains `documented`, and release requires exact production evidence.
13. **Governance operation is not omitted.** Ratification, appointments, conflicts, quorum, meeting records, appeal, removal, succession, emergency, and amendment have an owner and gate.
14. **Community onboarding is not app registration.** Mandate, observation scope, source control, correction, suspension, source loss, and exit are separately gated.
15. **Human comprehension is a release property.** Localization, accessibility, uncertainty, refusal, consent, linkage, contest, and remedy require representative testing.
16. **Developer experience is not informal.** Clean setup, versioned docs, sandbox isolation, conformance fixtures, support, and client compatibility are required.
17. **Operational shell is broad enough.** Security, data, audit, incidents, reliability, change, DR, supply chain, support, compliance, billing, and retirement all appear.
18. **Propagation remains unselected.** Markov is still a hypothesis and no-propagation may win.
19. **Rating remains unselected.** No compact form may ship without beating evidence-summary/no-rating baselines and preserving comprehension.
20. **One language is not dogma.** It is a complexity default with an evidence-based escape, not a claim that language does not matter.

## Bounded future implementation and validation gates

The following remain mandatory after implementation planning and do not block entry because their owner, evidence, failure, and fallback are explicit:

1. Select the concrete language/runtime, storage, queue, policy, identity, cryptographic, and deployment mechanisms through reviewable decision records and representative thin slices.
2. Implement and race-test exact external-key uniqueness, namespace/version migration, collision quarantine, link/unlink/transfer/merge/split/recovery, compromise, and tombstone behavior across replicas, restore, and failover.
3. Constitute the governance bodies and demonstrate real ratification, representation, independence, funding protection, appeals, community recognition, and capture response.
4. Validate every API/event contract against real provider sandboxes and bounded production probes, including retries, unknown commits, stale keys, callback replay, rate limits, dead letters, and deprecation.
5. Establish current asset, data-flow, threat, privacy-impact, key, secret, subprocessor, jurisdiction, access, and control inventories.
6. Prove tenant/application and hidden-link noninterference across storage, indexes, queues, caches, logs, telemetry, errors, support, exports, backups, and timing.
7. Exercise incident reporting, containment, forensics, notification, recovery, remedy, and postmortem without turning suspicion into trust evidence.
8. Measure service and dependency budgets, overload behavior, notice delivery, clock uncertainty, capacity, cost, regional loss, clean restore, and provider exit.
9. Produce exact source/build/dependency provenance, SBOM, signatures, reproducible or independently compared builds, isolated CI, and trusted rollback evidence.
10. Verify rights, erasure, retention, legal hold, derived-data invalidation, backup restore, portability, accessibility, localization, and vendor disposition end to end.
11. Run layered static, unit, property, integration, contract, end-to-end, privacy, security, adversarial, performance, migration, restore, and bounded production tests with negative controls.
12. Keep Common limited to its reviewed subject-presented orientation surface; material/high outputs remain Common-independent in runtime and design lineage.
13. Keep propagation disabled until it beats preregistered no-propagation and simple baselines under all material harm ceilings.
14. Keep every rating form disabled until it beats evidence-summary/no-rating alternatives in comprehension, misuse, accessibility, fairness, and real task outcomes.
15. Preserve explicit refusal, unavailable, no-propagation, and no-rating behavior under overload, dependency loss, stale state, policy ambiguity, and commercial pressure.
16. Advance no readiness row beyond its evidence. Demote controls after material change, incident, expired evidence, broken dependency, or failed gate.

## Smallest follow-up set before freezing the implementation-planning baseline

1. Normalize tenant/app isolation and external-subject namespace representation as specified in MIN-1.
2. Strengthen `check_production_readiness.py` and its negative fixtures per MIN-2.
3. Update the WebAuthn Level 3 status per MIN-3.
4. Preserve this report verbatim, bind its exact line count and SHA-256 to `419b97ebff8d4114acfa2b5452b0fd927f771d8a`, and close I5/G34/G35 only after replaying all checks.

These repairs are local. No new conceptual review is required if the evidence-only follow-up changes only those reviewed corrections, review preservation, metadata, gates, and navigation/status records. Any broader change to identity cardinality, role authority, privacy, trust output eligibility, Common, residual influence, propagation, rating, or readiness semantics requires a new immutable review.

## Final count table

| Severity | IDs | Count |
| --- | --- | ---: |
| Blocker | None | 0 |
| Major | None | 0 |
| Minor | MIN-1–MIN-3 | 3 |
| Note | N-1–N-4 | 4 |

### Notes

- **N-1:** All forty readiness rows are presently `documented`; this is honest architecture/planning inventory, not implementation or production evidence.
- **N-2:** Governance legitimacy, community recognition, recipient enforcement, privacy, accessibility, localization, and remedy require sociotechnical field evidence, not only software tests.
- **N-3:** Common access is intentionally narrow and may remain sparse. Do not widen it to manufacture early usefulness.
- **N-4:** One-primary-language remains the correct default until a measured hard capability gap and the full polyglot admission packet justify another runtime.

## Final decision

Exact reviewed commit: `419b97ebff8d4114acfa2b5452b0fd927f771d8a`.

Verdict: **Ready for implementation planning with bounded nonblocking implementation/validation gates**.

Blockers: **0**. Majors: **0**. Minors: **3**. Notes: **4**.

The expanded Zettelkasten is complete and coherent enough to begin implementation planning after the three local corrections are recorded. It now contains the multi-application tenant/identity shell, production responsibility inventory, and safe-failure discipline the earlier trust foundation intentionally deferred. It does not claim that Markdown, green checks, or a technology choice has made RataHQ production-ready.
