# RataHQ OKF 0.2 — integration protocol cold adversarial review

**Reviewed repository:** `/Users/laptopdp/Developer/sabrang/ratahq`  
**Reviewed commit:** `b9a542c6e27ffdd468ac398b2468b723027e353f`  
**Review posture:** independent conceptual review of the selected multi-application integration protocol  
**Repository mutation:** none; the review artifact was created under `/tmp`

## Executive conclusion

The packet is not coherent enough to serve as the stable base for another technology-selection packet. Its security posture is unusually disciplined in several important respects: it preserves one `SubjectId` as one identity context rather than one human, separates authentication, account linking and delegated authorization, rejects token/scope/SDK/event-signature authority inflation, avoids exactly-once and global-order claims, and repeatedly confines the result to conceptual selection.

The load-bearing defect is the application/tenant model. The new decision says one application may have many tenant installations and that every request resolves an application, tenant, installation and client. The frozen registry and module contracts still say every `ApplicationId` has exactly one owning `TenantId` and always resolves to that tenant. The packet never introduces an authoritative `Installation` owner or a client-to-installation association that can disambiguate a multi-tenant client. This is not an implementation detail: it determines every authorization, idempotency, event, isolation, restore and audit key.

Six further Major defects are bounded but consequential: split operation ownership and incompatible state vocabularies; incomplete OAuth client/install/grant lifecycle ownership; externally stable event IDs that can become a cross-application correlation oracle; an incompletely bound webhook signature profile; catch-up rules that can suppress mandatory revocation/erasure notices; and an incomplete compatibility taxonomy with an indefinite-retention contradiction. The 38-paper arithmetic is exact, but the claimed six full reads are not independently reproducible from committed artifacts.

## Scope and method

I read all 17 files changed by the reviewed commit in full:

1. `GATES.md`
2. `PLAN.md`
3. `gates/technology-selection/leaf-integration-protocol.md`
4. `knowledge/architecture/application-api-and-event-contract.md`
5. `knowledge/architecture/authentication-and-cryptographic-stack-decision.md`
6. `knowledge/architecture/authentication-session-and-recovery.md`
7. `knowledge/architecture/multi-application-integration-protocol-decision.md`
8. `knowledge/architecture/technology-selection-and-polyglot-policy.md`
9. `knowledge/index.md`
10. `knowledge/log.md`
11. `knowledge/prior-art/api-event-and-versioning-research.md`
12. `knowledge/references/integration-protocol-arxiv-search-ledger-2026-08-28.md`
13. `knowledge/references/rust-api-event-ecosystem-snapshot-2026-08-28.md`
14. `scripts/check_authentication_crypto_decision.py`
15. `scripts/check_integration_protocol_decision.py`
16. `scripts/test_integration_protocol_decision_checks.sh`
17. `scripts/test_technology_selection.sh`

I then followed the directly relevant conceptual dependencies: tenant/application registry; identity context and external-account binding; authentication/session/recovery; authorization and information-flow enforcement; authoritative state/lifecycle; consistency/failure; authoritative persistence/transaction; ledger/graph/projection runtime; module interface catalog; key/secret custody; production-readiness checklist; disaster recovery; data governance; abuse/incident response; and the preceding runtime/authentication decisions. I treated all scripts as textual alarms, not semantic evidence. I also checked the six finalist arXiv records against their primary arXiv abstracts; that corroborates the high-level descriptions, not the undocumented full-reader process.

## Finding summary

| Severity | Count | IDs |
| --- | ---: | --- |
| Blocker | 1 | IP-B01 |
| Major | 6 | IP-M01 through IP-M06 |
| Minor | 1 | IP-m01 |
| Note | 4 | IP-N01 through IP-N04 |
| **Total observations** | **12** | 8 unresolved defects, 4 non-findings/retained gates |

## Findings

### IP-B01 — Blocker — Application, tenant, installation and client cardinalities contradict the frozen registry

**Evidence.** `knowledge/architecture/multi-application-integration-protocol-decision.md`, “Application, tenant and identity shell,” lines 25, 43–56: every request and durable record resolves application, tenant, installation, environment, client and grant; an application may have many tenant installations; a tenant may accept many applications; route authority is derived from registration. `knowledge/architecture/tenant-and-application-registry.md`, “Application record,” lines 17 and 27–35: a tenant is the namespace for one or more applications and each application has exactly one owning `TenantId`. `knowledge/architecture/module-interface-catalog.md`, registry module, lines 47–52: `ApplicationId` always resolves to the same `TenantId`. Its `RequestContext` contract (lines 22–25) has application and canonical tenant but no installation or client. The new decision registers `ClientId` to application/environment (lines 123–126) while `authorization_details` later names tenant/installation (line 128). No existing authoritative-state inventory, module owner or restore sequence owns `Installation`.

**Contradiction/failure scenario.** Application `A` is installed in tenants `T1` and `T2`. The old registry invariant requires `A -> exactly one TenantId`; the new protocol requires `A -> many Installation -> many TenantId`. A client registered only to `A/environment` cannot uniquely derive `T1/I1` or `T2/I2` from server registration. Accepting a tenant/installation from a path or authorization object makes caller input choose authority; forcing `A` to its old owning tenant makes the multi-installation claim false. Creating one application record per tenant destroys the promised stable application namespace and changes OAuth audience, event source and client ownership semantics.

**Why it matters.** Tenant is the isolation and authority boundary. An underdetermined or contradictory key permits cross-tenant effects, makes subject handles and event subscriptions ambiguous, and invalidates restore cardinality checks. Every north-star protection against graph/join or trust-ledger leakage depends on exact application/tenant scope.

**Minimal concrete repair.** Define and propagate one canonical model before further selection: distinguish `OwnerTenantId` (administrative owner, if retained) from customer/service `TenantId`; add an authoritative `Installation` aggregate with exactly one `(ApplicationId, TenantId, Environment)` relation and governed lifecycle; define whether a `ClientId` belongs only to application/environment or has explicit installation associations; require unambiguous server-side resolution; update registry, `RequestContext`, module catalog, authoritative-state inventory, persistence keys, operation/subscription identities, restore steps and cardinality tests together. Do not patch this by renaming the two tenant meanings without separate types.

### IP-M01 — Major — “One durable operation record” conflicts with split ownership and three incompatible state machines

**Evidence.** `multi-application-integration-protocol-decision.md`, “Resources, commands and durable operations,” lines 91–102, requires one record in the same authoritative transaction and terminal outcomes `succeeded`, `rejected before effect`, `failed ... with effect status`, `cancelled before the prohibited phase`, or `superseded`. `knowledge/architecture/application-api-and-event-contract.md`, “Commands and durable receipts,” defines `accepted/running/blocked/partially-complete/succeeded/failed/cancelled/expired`. `module-interface-catalog.md`, application module, lines 147–152, says the application module owns protocol operation records/status while the authoritative command idempotency result stays with the domain owner. `knowledge/architecture/consistency-and-failure-model.md`, lines 51–67 and 109–130, uses `not-seen/in-progress/committed/rejected/conflict/indeterminate`, separate cancellation phase names and a broader partial-failure vocabulary. `knowledge/architecture/authoritative-persistence-and-transaction-decision.md`, transaction/storage-shape sections, places mutation, idempotency receipt and outbox in the owning aggregate transaction.

**Contradiction/failure scenario.** The domain owner commits the effect and receipt, but the application module crashes before changing its protocol record. One surface says `running` or `expired`, another says `committed`, and the new record may say `failed after bounded processing`. A revocation or cancellation racing after acceptance has no defined “prohibited phase,” so one implementation retries a protected effect and another cancels required notice work. A batch item may be `partially-complete`, which is absent from the selected terminal model.

**Why it matters.** A receipt is the public evidence of what the system did. Divergent status authorities can falsely report rollback, duplicate a consequential effect, or hide partial effects—directly corrupting the trust-ledger accountability boundary.

**Minimal concrete repair.** Publish one normative operation model: identify the authoritative owner; if a transport projection exists, make it explicitly derived with a reconciliation watermark. Map admission, precondition failure, commit attempt, unknown commit, domain processing, external handoff, cancellation/revocation and expiry to one state-transition table. Define the irreversible/prohibited phase per command class, batch/item composition, terminal effect-status fields, result-detail erasure/tombstone behavior, and the transactional link to PostgreSQL receipt/outbox state.

### IP-M02 — Major — The OAuth authorization-server role is coherent, but its authoritative lifecycle is not integrated

**Evidence.** `multi-application-integration-protocol-decision.md`, “Narrow OAuth authorization server,” lines 114–134, selects Authorization Code + PKCE, mandatory PAR, RAR, resource indicators, governed registration, opaque tokens, revocation and introspection. Lines 128–134 correctly state that `AuthorizationGrant` remains server-side authority and that authentication, linking and authorization are distinct. Lines 52–56 declare client, installation and grant lifecycle states durable, but do not specify their owners or transitions. `authentication-and-cryptographic-stack-decision.md` and `authentication-session-and-recovery.md` select RataHQ as an OIDC relying party for authentication and make identity/session facts non-authoritative. `authoritative-state-and-lifecycle.md` inventories grants and registry/application state but not the new PAR/authorization transaction, installation, OAuth client or consent lifecycle.

**Contradiction/failure scenario.** A user links an external principal, starts PAR/authorization, then the installation is transferred/suspended or the binding is challenged before code redemption. Another implementation validates only at PAR, one at the consent screen, and one only at API effect time. Client-credentials and refresh-token paths can survive client rotation or installation removal differently. Introspection cache freshness is forbidden from overriding current authority, but no maximum staleness or invalidation owner is specified.

**Why it matters.** OAuth objects are security protocol state, not authority by themselves. Without exact owners and revalidation cuts, transient protocol possession can silently become delegation or linkage authority, violating the north-star separation between identity context, evidence, consent and current policy.

**Minimal concrete repair.** Add an OAuth role/owner and transition card before implementation selection. Define owners and cardinalities for `Client`, `Installation`, `AuthorizationTransaction/PAR`, `ConsentDecision`, `AuthorizationGrant`, code, access token and refresh family; list revalidation points at PAR acceptance, authorization rendering/approval, code redemption, token/refresh issuance, introspection and protected effect; bind all objects to issuer/environment/application/install/tenant/client/subject handle/purpose/audience; state suspension, transfer, unlink, revocation, expiry, contest and recovery dispositions. Keep the selected AS distinct from the authentication RP.

### IP-M03 — Major — Retry-stable event IDs can become a cross-application correlation oracle

**Evidence.** `multi-application-integration-protocol-decision.md`, “Envelope and data,” lines 140–149, makes `source` application-scoped and tenant/installation coordinates subscription-scoped, but merely calls `id` stable and retry-invariant. Lines 155–161 say the event ID is assigned before dispatch and reused for every attempt and that receiver state deduplicates on event ID. The identity shell (lines 47–54) forbids cross-application handles and join oracles. `application-api-and-event-contract.md`, event section, requires stable event identity but does not close its disclosure scope.

**Failure scenario.** One internal revocation or evidence lifecycle event is fanned out to subscriptions for applications `A` and `B`. If both receive the same CloudEvents `id`, colluding or breached recipients can join records even though `source`, subject and tenant handles differ. The ID itself becomes the canonical cross-app key that the rest of the profile carefully removes.

**Why it matters.** Cross-application non-correlation is a core identity and privacy invariant. A single stable envelope coordinate can undo subject-handle isolation and expose graph/lifecycle co-occurrence.

**Minimal concrete repair.** Keep any canonical internal event identity non-disclosed. Generate a stable, unpredictable ID per subscription (or at least per application+installation disclosure) and retry that ID only within the same delivery scope. Normatively define CloudEvents uniqueness as `(source,id)` and the scope of causation/operation handles. Add two-subscriber non-correlation fixtures while retaining internal causation for audit/reconciliation.

### IP-M04 — Major — The webhook signature profile does not cryptographically bind the subscription/delivery contract it tells receivers to verify

**Evidence.** `multi-application-integration-protocol-decision.md`, lines 155–167: subscription ownership, endpoint challenge and SSRF/DNS rules are prose; the required signed components are `@method`, `@target-uri`, `content-digest`, `content-type`, with signature time/key/profile parameters. The body fields at lines 140–147 contain tenant/installation but no `subscription_id` or `delivery_id`; nevertheless line 165 requires “event/subscription binding.” `application-api-and-event-contract.md`, event delivery section, requires destination-bound keys, bounded timestamps and delivery ID. The decision leaves production algorithm/crate admission open, which is appropriate, but the protocol binding itself must be complete now.

**Failure scenario.** Two subscriptions use the same verified endpoint or signing lineage. A valid signed delivery for subscription `S1` can be accepted into `S2` because neither a signed header nor the body names the intended subscription/delivery. Behind a proxy, languages reconstruct `@target-uri` differently; an operator may fail open to restore delivery. Key metadata lacks a normative issuer/audience/schema/cache/overlap/revocation format. DNS can be re-resolved between validation and connection unless the connection-time address policy is specified.

**Why it matters.** A signature proves bytes from a key, not authorization, recipient, subscription or truth. Ambiguous binding enables replay, cross-purpose disclosure and operational fail-open paths at the boundary of the trust ledger.

**Minimal concrete repair.** Add unpredictable `subscription_id` and `delivery_id` to the envelope or signed headers and require them in the signature coverage and receiver inbox key. Specify signature label, algorithm identifier, component order/parameters, public target URI reconstruction and trusted-forwarding rule. Define signing-metadata issuer, endpoint, JSON/JWK schema, trust anchor, cache maximum, overlap/revocation/compromise behavior and fail-closed rules. Make endpoint validation an executable contract: resolve and classify every address at connection time, pin the connection to an allowed result, forbid redirects/credentials, bound response/body/time, and revalidate on change.

### IP-M05 — Major — Current-authorization catch-up can suppress mandatory revocation, erasure and safety notices

**Evidence.** `multi-application-integration-protocol-decision.md`, lines 149 and 155–161, says deletion/revocation events are minimized, but a suspended/revoked subscription cannot use old cursors and application/installation suspension disables webhook delivery and catch-up under unspecified disposition rules (line 56). `application-api-and-event-contract.md`, event/capacity sections, requires protected delivery capacity, revocation/rights/incident notices and reconciliation. `consistency-and-failure-model.md`, lines 109–126, says required invalidation, audit, rights, security and notice work continues after cancellation and has protected capacity. `module-interface-catalog.md`, passport module, lines 127–133, owns notice retry, erasure propagation and breach remedy.

**Failure scenario.** A receiver goes offline, its grant or subscription is revoked, and an erasure/revocation event is emitted. When it returns it may not use the cursor because current authorization is gone; suspended delivery also blocks the event. The receiver retains a stale copy without the one message needed to stop use/delete/reconcile. Treating the old grant as authority to replay full historical events would create the opposite privacy violation.

**Why it matters.** Revocation and erasure must invalidate downstream use. Conflating permission to receive data with the obligation to receive a minimal control notice lets stale trust material survive indefinitely.

**Minimal concrete repair.** Split ordinary data-event authorization from a minimal lifecycle/control-notice channel. Define an independently governed notice obligation with recipient/installation binding, minimized non-reconstructive payload, protected capacity, acknowledgement/retry/expiry/remedy state and post-revocation authority. Specify when full replay is denied but a tombstone/reconciliation notice remains deliverable, and how app/installation deletion preserves accountability without reopening data access.

### IP-M06 — Major — Compatibility classification omits semantic break classes and contradicts governed retention

**Evidence.** `multi-application-integration-protocol-decision.md`, compatibility table lines 173–191: authorization tightening/reduced disclosure is called “security-correct but consumer-impacting,” not explicitly breaking; the table lacks addition/change of error code, retryability, status transition, rate-limit behavior, new event type/subscription semantics and receiver acknowledgement behavior. Yet `application-api-and-event-contract.md`, versioning section, says changing failure or retry semantics is breaking. Line 191 retains historical receipt/event schema coordinates “indefinitely”; `consistency-and-failure-model.md`, lines 51–57, and the data-governance/retention cards require purpose-bound horizons and non-reconstructive erasure tombstones. Numeric/retry/retention limits remain open in the decision.

**Failure scenario.** An authorization tightening changes `200` to a hidden `404`, or a previously terminal error becomes retryable, inside v1. A generated client loops or interprets absence as fact because the change was not classified behavior-breaking. A new event type is delivered to a receiver that treats unknown types as non-acknowledgeable, causing a permanent dead letter. Indefinite schema coordinates retain linkable operation/type/timing metadata after the lawful purpose ends.

**Why it matters.** Observable failures and privacy tightening are part of the public contract. Misclassification can turn safe enforcement into availability incidents, inference leaks or duplicate effects; indefinite metadata can become a durable behavioral graph.

**Minimal concrete repair.** Expand the semantic change registry to include error/type/code/status/retry/backoff/acknowledgement changes, new event types and subscription opt-in, privacy/authority tightening, identity-scope changes, limits and emergency retirement. Treat security tightening as behavior-breaking but immediately enforceable under a recorded exception, typed failure and remediation plan—not as compatibility-preserving. Replace “indefinitely” with governed, purpose-specific minimal schema-coordinate retention; state what remains after result/event detail erasure and why it is non-reconstructive.

### IP-m01 — Minor — The 38-paper accounting is exact, but six “full reads” are not independently reproducible

**Evidence.** `knowledge/references/integration-protocol-arxiv-search-ledger-2026-08-28.md`, search ledger and disposition sections, records exactly 38 unique arXiv IDs and dispositions 6 full-reader / 10 abstract-only / 22 noise; the six IDs appear once and their high-level claims agree with the corresponding primary arXiv abstracts. Lines 79–90 record reader lane names and conclusions but not the full reports, page/span coverage, prompts, extracts, timestamps or content digests. `knowledge/prior-art/api-event-and-versioning-research.md` records metrics and limitations. `GATES.md`, G63, calls the research coverage reproducible.

**Failure scenario.** A later reviewer can reproduce the search IDs and inspect abstracts but cannot determine what the six readers actually read, whether all pages were available, or how the exact percentages/limitations were extracted. The final conclusions may be correct, yet the claimed audit trail cannot be independently replayed.

**Why it matters.** Evidence provenance should meet the same standard the product applies to trust claims: recorded conclusion is not the same as reproducible observation.

**Minimal concrete repair.** Commit or content-address the six reader reports with paper version, page/span coverage, extraction notes, limitations and digest; alternatively narrow G63 and the ledger language to “author-recorded full-read summaries” and stop claiming independent reproducibility.

## Six-paper claim audit

| Paper | Claimed metric/mechanism | Limitation stated in packet | Cold-review result |
| --- | --- | --- | --- |
| QuickREST, `1912.09686v1` | OpenAPI-derived positive/negative/stateful tests, response oracles, identifier reuse and shrinking; faults/drift in evaluated systems | OpenAPI 2.0; cannot test absent semantics; no proof of RataHQ auth/privacy/idempotency/events | High-level mechanism and inference are honestly bounded. No suspect precision claim; full-read process itself is not preserved. |
| REST deprecation, `2008.12808v1` | RADA: 2,224 specifications, 1,368 APIs; 251 versions introduced breaking changes; 87.3% lacked preceding deprecation information | Heuristic/spec corpus; not actual migration success; misses changes outside analyzed elements | Metrics are specific and inference is appropriately limited to explicit deprecation/notice. Reproducibility gap remains IP-m01. |
| GraphQL schemas, `1907.13012v1` | 16 commercial and 8,399 valid unique GitHub schemas; super-linear worst cases and list cycles under the paper's model | Topology does not establish resolver cost, auth leakage or production traffic | Honest support for reopening cost/security work, not proof that GraphQL is universally unsafe. |
| GraphQL cost, `2009.05632v1` | Linear-time static analysis; 10,000 generated query pairs across two commercial APIs; no underestimates; 3.0 ms median, 95% below 7.3 ms | Configuration must match resolvers; no privacy/purpose/auth/mutation result | Metrics and inference are bounded; used as evidence of a required subsystem, not as a RataHQ runtime forecast. |
| LogPlayer, `1911.11286v1` | Ordered WAL, FIFO target stream, epochs/checkpoints and atomic target effect+index underlie exactly-once; bounded TLA+ models | Arbitrary webhook receiver lacks shared transaction/FIFO gRPC assumptions | Honest negative transfer: useful mechanisms borrowed, exported exactly-once claim rejected. |
| Delivery/consistency/determinism, `1907.06250v1` | Delivery count is insufficient when nondeterministic/non-commutative processing cannot recover consistent prior output | Controlled stream processor/FlameStream and latency results do not cover webhooks/auth/erasure | Honest conceptual inference: separate durability, delivery, acknowledgement, ordering and recovery. |

The paper synthesis explicitly labels REST/JSON, PostgreSQL outbox, RAR use, handle isolation and contract-bundle authority as **RataHQ inferences, not paper claims** (`api-event-and-versioning-research.md`, lines 60–76). I found no fabricated transfer of a paper result into a production guarantee. The defect is auditability of the asserted full-text reading, not demonstrated dishonesty in the summaries.

## Audit matrix 1 — identity and cardinality

| Entity | Selected scope/cardinality | Authoritative owner/status | Audit result |
| --- | --- | --- | --- |
| `SubjectId` | Exactly one RataHQ identity context; not necessarily one human | Identity module; never public | Coherent. No one-human assertion found. |
| External principal binding | Many explicit app/provider principals may bind to one context through versioned transitions | Identity/binding lifecycle | Coherent; login and attribute matching are explicitly insufficient. |
| `SubjectHandle` | Different unpredictable app handles; tenant-bound unless a new authorized cross-tenant disclosure exists | Canonical mapping retained by RataHQ | Coherent in prose; undermined if event IDs are globally reused (IP-M03). |
| `ApplicationId` | New card: product namespace with many tenant installations | Old registry: exactly one owning tenant | Direct contradiction (IP-B01). |
| `TenantId` | New card: per-installation isolation/authority; singleton for standalone | Old card: administrative namespace owning one or more apps | Two meanings use one type (IP-B01). |
| `InstallationId` | Exactly one app enabled in one tenant/environment | No module owner, state inventory, persistence or restore contract | Missing authoritative aggregate (IP-B01/IP-M02). |
| `ClientId` | One OAuth/workload client belonging to app/environment; many per app | Registry partly stores credentials, but install association absent | Cannot derive tenant/install for a multi-tenant client (IP-B01). |
| `AuthorizationGrantId` | Current server-side, install/tenant/subject/purpose-bound | Authority owner implied; OAuth transition owner incomplete | Correct anti-inflation rule, incomplete lifecycle (IP-M02). |
| Subscription | One install/tenant/env/endpoint/purpose/grant | Application module owns subscription | Cardinality stated; lifecycle/control-notice escape incomplete (IP-M05). |
| Operation | Key scoped client+install+kind+major; one durable receipt claimed | Split between app module and domain owner | Ownership/state contradiction (IP-M01). |
| Event | Source app-scoped; tenant/install subscription-scoped | Domain outbox plus app delivery state | `id` scope unspecified and potentially correlating (IP-M03). |

## Audit matrix 2 — authority-inflation resistance

| Artifact/fact | What it may establish | Explicitly forbidden inflation | Residual concern |
| --- | --- | --- | --- |
| OIDC login/authentication fact | Control of an authentication method in a session | Personhood, identity binding, evidence, standing, policy | None at conceptual boundary. |
| PAR object/request URI | Stored authorization request parameters | Consent, grant or link | Transition/expiry owner missing (IP-M02). |
| RAR `authorization_details` | Exact requested semantics; narrowed approved result | Opaque scope as authority | Revalidation transitions incomplete (IP-M02). |
| Scope | Coarse protocol capability | Broadening/summarizing RAR | Sound. |
| Access token | Opaque short-lived carrier for a current grant check | Identity truth or current grant by possession | Cache/invalidation bound incomplete (IP-M02). |
| Consent screen/decision | Human decision on rendered recipient/purpose details | Linking, personhood, evidence truth | Durable consent-vs-grant ownership not defined. |
| Account link | Versioned external-principal relationship | OAuth authorization or evidence truth | Sound separation. |
| Client credentials | Registered workload's bounded authority | User delegation, impersonation, portable trust view | Installation binding incomplete. |
| Introspection cache | Operational hint within declared freshness | Override of current grant/install/binding/policy/root/contest | Maximum staleness/invalidation not fixed. |
| SDK result | Typed transport representation | Authorization, linking, retry policy, trust interpretation | Sound boundary. |
| Webhook signature | Integrity/origin for covered bytes | Authorization, truth, receiver compliance | Subscription binding incomplete (IP-M04). |
| `2xx`/`202` | Durable receiver inbox receipt / accepted operation | Business application, truth, rollback | Correctly limited. |

No reviewed text lets login, matching attributes, token, scope, consent, link, SDK, signature or acknowledgement silently become personhood, evidence, graph, rating or disclosure authority. IP-M02 and IP-M04 concern lifecycle/binding completeness, not an affirmative authority-inflation claim.

## Audit matrix 3 — command failure phases

| Phase | Required observable behavior | Coherence result |
| --- | --- | --- |
| Before admission | Authenticate coordinates; current grant/policy; precondition; same key+different digest conflicts | Strong in new decision. |
| Reservation/acceptance transaction | Key, semantic digest, mutation/acceptance, receipt and outbox must share authoritative boundary | New card says one record; module catalog splits ownership (IP-M01). |
| Pre-commit rejection | Typed rejection, no effect, exact replay | Present, but vocabulary differs across cards. |
| Commit response lost | Timeout/disconnect is unknown; exact retry/status lookup | Coherent and aligned with PostgreSQL authority. |
| `COMMIT` recovery | `not-seen/in-progress/committed/.../indeterminate`; fence/reconcile owner | Existing model is strong; selected operation state mapping absent. |
| Post-commit async work | Durable status and explicit effect status | App/domain record reconciliation unspecified (IP-M01). |
| Authorization revoked mid-flight | Recheck before substantive protected read/external effect; only explicit accepted phase may survive | “Prohibited phase” not defined per command (IP-M01/M02). |
| Cancellation | Best effort; cannot undo committed fact; required notice/audit continues | Existing model strong; selected terminal mapping incomplete. |
| External handoff unknown | Stable receiver idempotency or `delivery-unknown`, reconcile | Coherent conceptually. |
| Batch | Declared atomic-all/independent/staged; item authority and result | Good rule, but partial/terminal vocabulary mismatch. |
| Retention expiry | Published horizon; tombstone may replace protected detail | Good existing model; conflicts with indefinite schema coordinates (IP-M06). |

## Audit matrix 4 — event delivery and recovery

| Stage | Selected guarantee | Audit result |
| --- | --- | --- |
| Domain commit | Authoritative mutation and outbox in one PostgreSQL transaction | Coherent. |
| Dispatch | At least once; stable retry identity; recorded attempts | Correct model; external ID scope unsafe (IP-M03). |
| Integrity | Raw-body digest and message signature, short replay window | Correct primitives; subscription/delivery/proxy/key profile incomplete (IP-M04). |
| Receiver acknowledgement | `2xx` only after durable inbox; not business application | Coherent. |
| Duplicate/reorder/gap | Normal; narrow stream revisions/sequences; gap triggers reconcile | Coherent; no exactly-once/global-order claim. |
| Dead letter | Durable state, alert, no silent discard | Coherent, though ownership/expiry remains an implementation gate. |
| Pull catch-up | Subscription cursor, bounded window, current authorization | Correct for ordinary data; unsafe for mandatory control notice (IP-M05). |
| After retention | Current-state reconciliation plus tombstone/gap | Coherent, subject to retention specification. |
| Authorization change | Reevaluate at retrieval; suspended/revoked cannot recover old data | Correct privacy rule; needs separate notice authority (IP-M05). |
| Restore | Restore outbox/inbox states, reconcile deliveries, never assume ack/exactly-once | Existing consistency/DR cards are strong. Installation owner must be added (IP-B01). |

## Audit matrix 5 — schema and rolling compatibility

| Change | Packet classification | Cold-review result |
| --- | --- | --- |
| Optional response field at named extension point | Additive after fixtures | Sound. |
| Optional request field | Coordination-sensitive; omitted default cannot change meaning | Sound. |
| Required input/new validation/narrowed range | Breaking | Sound. |
| Null/default/unit/time/identity/authority/order meaning | Breaking | Sound and precise. |
| Closed-enum growth | Breaking | Sound. |
| Open vocabulary growth | Additive with unknown fixture | Sound; SDK non-exhaustiveness required. |
| Integer/decimal/time/Unicode/opaque ID encoding | 53-bit numbers, decimal strings, typed time, no silent Unicode normalization, scoped opaque IDs | Conceptually precise; exact regex/size/precision bounds remain legitimate implementation gates. |
| Unknown request/response fields | Requests closed; responses open only at named points | Sound. |
| Canonicalization | Semantic projection then JCS for fingerprints; raw bytes for webhook digest | Sound. |
| Error/status/retry/backoff semantics | Not fully classified in selected table | Major gap (IP-M06). |
| New event type/subscription behavior | Not classified | Receiver quarantine can deadlock delivery (IP-M06). |
| Authorization/privacy tightening | “Security-correct but consumer-impacting” | Must be explicitly behavior-breaking with emergency override semantics (IP-M06). |
| Emergency retirement | Incident decision may shorten window | Directionally sound; required client failure/remedy contract should be enumerated. |
| Historical schema coordinates | Retained indefinitely | Contradicts purpose-bound retention/erasure (IP-M06). |
| Schema authority/release | Committed vendored content-addressed bundle, semantic diff, fixtures | Strong conceptual boundary; concrete registry/release mechanism remains open. |

## Audit matrix 6 — OAuth roles and flows

| Role/object | Selected responsibility | Boundary result |
| --- | --- | --- |
| External IdP/OpenID Provider | Authenticates through earlier OIDC RP decision | Does not grant RataHQ API authority or binding. |
| RataHQ authentication RP | Establishes session/control fact | Not a general IdP/OP. |
| Resource owner/authorizing person | Narrows rendered RAR details for actual app/recipient | Does not create identity link or evidence truth. |
| RataHQ OAuth AS | Issues delegated authority for RataHQ APIs | Coherent need; ownership/state transitions incomplete (IP-M02). |
| Application OAuth client | Registered to application/environment with exact redirects/class/auth | Tenant/installation association unresolved (IP-B01). |
| RataHQ API resource server | Checks audience and current server-side grant/policy/install/binding | Correct separation from token possession. |
| Introspection service | Restricted to resource servers/authorized operations | Cache bound/invalidation must be specified. |
| Authorization Code + PKCE | Interactive grant transport | Correctly paired with PAR/RAR and one-time state. |
| PAR | Mandatory request submission | Not consent or grant; lifecycle owner missing. |
| RAR | Sole fine-grained authority expression | Strong semantic choice. |
| Client credentials | Workload-only bounded authority | Correctly excludes user impersonation. |
| Refresh family | Rotation/reuse detection/sender constraint/grant revalidation | Correct direction; lifecycle transition table missing. |
| General OIDC Provider | Explicitly not selected; no ID token, userinfo, sign-in, dynamic registration | Enforceable protocol boundary, not merely rhetorical. |

The narrow OAuth AS and earlier OIDC RP decision are compatible: the RP consumes an external authentication assertion; the AS delegates access to RataHQ resources. The explicit absence of discovery features that would identify users to third parties (`id_token`, `userinfo`, “Sign in with RataHQ,” dynamic registration) makes the general-OP boundary testable.

## Audit matrix 7 — G63–G67 semantic coverage

| Gate | Textual alarm actually established | Semantic claim it cannot establish |
| --- | --- | --- |
| G63 research coverage | Expected phrases, counts/IDs/disposition tokens and cited artifacts exist | That six papers were fully read, metrics were extracted correctly, alternatives were fairly weighed, or evidence is independently reproducible. |
| G64 decision contract | Required profile phrases and headings exist | Cross-card cardinality, unique ownership, transition completeness, non-correlation, implementable proxy/signature semantics. |
| G65 negative mutation checks | Deleting/replacing selected phrases makes checker fail | That the checker rejects semantically equivalent defects or contradictions phrased with all expected tokens. |
| G66 scope containment | Prohibition/closure phrases and production rows are present | That a dependency was not admitted elsewhere or that every operational consequence is closed. Repository review supports containment, but the script does not prove it. |
| G67 exactness/noncontradiction | Counts, exact phrases and selected cross-links pass | “Non-contradictory” or “semantically selected.” IP-B01 and IP-M01 pass every automated check. |

The mutation tests are useful sentinels against accidental deletion. They are not validation of the gates’ stronger English assertions. G64, G65 and G67 should say they are lexical integrity alarms, while human/typed-model checks own semantic cardinality, authority, lifecycle and cross-card consistency.

## Production-claim containment audit

| Claim class | Packet status | Audit |
| --- | --- | --- |
| Conceptual protocol selection | Opened/selected | Yes: REST/JSON/OpenAPI 3.1.2, narrow AS, commands, webhooks, compatibility, SDK boundary. |
| Implementation authorization | Closed | Repeatedly and explicitly closed. |
| Dependency/crate admission | Closed | Version observations and spike candidates are not pins/admission. |
| Client registration/internet exposure/data processing | Closed | Explicitly prohibited by decision. |
| Deployment/migration | Closed | Explicitly prohibited. |
| Production readiness | Closed | Forty-row checklist remains documented-only; no row is claimed achieved. |
| OAuth AS implementation choice | Open future selection/spike | Correct retained gate. |
| Ed25519/RFC 9421 implementation | Open compatibility/admission spike | Correct retained gate; protocol binding repair IP-M04 is conceptual, not crate selection. |
| OpenAPI 3.2 adoption | Deferred pending tool/client spike | Honest reopening trigger. |
| SDK languages | Deferred to consumer inventory | Correct. |
| Numeric limits, retry/retention horizons, ingress product | Open implementation packets | Legitimate only after conceptual contradictions are repaired. |

## Non-findings and retained implementation gates

### IP-N01 — Note — Identity-context semantics remain intact

The changed and dependent cards consistently say one `SubjectId` names one RataHQ identity context, not one human. Many external principals can be explicitly linked through versioned, challengeable lifecycle transitions. Authentication success, biographical matching, OAuth consent and token issuance do not merge identities. This is a non-finding. IP-M03 is a transport correlation leak, not a contradiction in the identity model itself.

### IP-N02 — Note — The OIDC RP plus narrow OAuth AS split is coherent and enforceable

Authentication consumes an external OP assertion; delegated API authorization is issued by RataHQ for its own resource server. Prohibiting ID tokens, userinfo, “Sign in with RataHQ,” open federation and dynamic registration gives conformance tests a concrete negative boundary. Selecting an AS implementation, token format and cryptographic dependencies remains properly closed.

### IP-N03 — Note — JSON, event-semantics and SDK boundaries are generally deep and non-authoritative

Null/absence, unknown fields, open/closed enums, integer/decimal representation, time meanings, Unicode, opaque IDs, semantic fingerprints and raw webhook bytes are handled with sufficient conceptual precision. Event delivery explicitly rejects exactly-once/global ordering/completeness. SDKs may encode/decode/poll/verify only; they may not infer tenant, coerce unknown enums, cache authority, invent retries or acknowledge before durable inbox acceptance. Concrete limits, generators and receiver libraries are retained implementation gates, not defects.

### IP-N04 — Note — Alternative dispositions and production containment are honest

GraphQL, gRPC, external brokers, exactly-once webhooks, OpenAPI 3.2 and a general OP are rejected or deferred for stated boundary/operability reasons with plausible reopening triggers. The paper evidence is stronger for REST/GraphQL/event/versioning than for gRPC/broker choices, but the latter are explicitly initial boundary judgments rather than scientific superiority claims. The packet never claims implementation, deployment, dependency admission or production readiness.

## Omissions and rewrite risk cross-check

| Requested risk area | Disposition |
| --- | --- |
| Authorization-server ownership | Major gap: IP-M02. |
| Consent/grant lifecycle | Major gap: IP-M02. |
| Client/install lifecycle | Blocker/Major: IP-B01, IP-M02. |
| Subject linking | Adequately separated and lifecycle-linked; non-finding IP-N01. |
| Schema registry/release process | Conceptual bundle/diff/content-addressing is strong; concrete registry/promotion/rollback remains a legitimate later gate. |
| Webhook receiver contract | Inbox/2xx/unknown-event basics are strong; binding/profile gap IP-M04. |
| Key distribution | Concept exists; normative metadata/rotation/cache contract incomplete in IP-M04. |
| Operational recovery | Existing restore/unknown-commit/rebuild model is strong; new Installation must enter it (IP-B01). |
| Abuse | Rate/backpressure/SSRF/incident posture exists; executable egress validation details belong to IP-M04. |
| Privacy/erasure/export | Strong governing cards; catch-up notice and indefinite-coordinate conflicts are IP-M05/IP-M06. |
| Multi-region/restore | No false global consistency claim; PostgreSQL authority and scoped watermarks are coherent. Multi-region topology remains closed; restore must add the new installation/client/grant state before selection. |

## Required repair sequence

1. Repair IP-B01 first and reissue a cross-card identity/cardinality table. No protocol implementation selection is meaningful until all keys have one meaning.
2. Unify operation ownership/state/failure semantics (IP-M01) and integrate OAuth lifecycle owners/revalidation (IP-M02).
3. Close event ID scope, webhook binding and mandatory-control-notice semantics (IP-M03–IP-M05).
4. Complete the compatibility/retention taxonomy (IP-M06) and preserve or narrow the full-read evidence claim (IP-m01).
5. Replace G64/G65/G67 semantic wording with accurate lexical-alarm wording or add typed/cross-card semantic tests. Re-run a cold conceptual review; automated phrase checks cannot close these findings.

## Final accounting

- Unresolved defects: **8** (`IP-B01`, `IP-M01`, `IP-M02`, `IP-M03`, `IP-M04`, `IP-M05`, `IP-M06`, `IP-m01`).
- Non-findings/retained-gate notes: **4** (`IP-N01`, `IP-N02`, `IP-N03`, `IP-N04`).
- Severity counts: **1 Blocker, 6 Major, 1 Minor, 4 Note**.
- All findings are conceptual contract defects or evidence-accounting defects. None asserts that implementation, dependency admission, deployment or production readiness has occurred.
- The worktree was clean at the reviewed commit before review and was left untouched; the report exists only under `/tmp`.

**Verdict: Not ready for further technology selection**
