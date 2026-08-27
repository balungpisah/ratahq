# RataHQ OKF 0.2 — fresh cold adversarial identity and integration review

## Review identity

- **Repository:** `/Users/laptopdp/Developer/sabrang/ratahq`
- **Reviewed commit:** `3a7db4e8adccf1b8c579157e127cd1e3dbebe3f0`
- **Branch observed:** `main`
- **Review mode:** fresh, independent, cold, adversarial, read-only
- **Repository mutation:** none
- **Review date:** 2026-08-28, Asia/Jakarta
- **Primary question:** Does the repaired conceptual baseline coherently enforce one canonical RataHQ `SubjectId` per actual human, many application memberships per human through OAuth or direct signup, one tenant owner per application, and one attack-resistant integration protocol without unresolved Blocker or Major defects?

## Verdict

**Not ready to proceed to the next architecture phase.**

The human-identity correction is substantially coherent: a canonical `SubjectId` denotes one actual human; aliases and application memberships sit beneath that person; uncertain duplicates are provisional, suspected, contested, merged, or split rather than normalized as alternate personas. The application cardinality correction is also coherent: one `ApplicationId` has one owning `TenantId`, and no authoritative `InstallationId` remains.

The integration baseline is not yet coherent, however. Two current normative cards still publish operation state machines that directly contradict the card declared to be the singular normative Operation model. The contradiction is sufficiently central to block schema, persistence, API, cancellation, batch, retry, and conformance design. Four further Major defects remain: the explicitly permitted client-credentials workload path has no matching subjectless OAuth aggregate/lifecycle; wildcard event enrollment contradicts the explicit event-type opt-in rule; the repair removed the observable resource-revision/stream-sequence/cursor contract needed to detect and reconcile event gaps; and the green semantic-repair gates do not inspect dependent cards for these contradictions.

## Finding counts

| Severity | Count | IDs |
| --- | ---: | --- |
| Blocker | 1 | `FIP-B01` |
| Major | 4 | `FIP-M01` through `FIP-M04` |
| Minor | 3 | `FIP-m01` through `FIP-m03` |
| Note / non-finding | 5 | `FIP-N01` through `FIP-N05` |

**Unresolved Blocker IDs:** `FIP-B01`

**Unresolved Major IDs:** `FIP-M01`, `FIP-M02`, `FIP-M03`, `FIP-M04`

---

## Findings

### FIP-B01 — Blocker — Three active cards still define incompatible authoritative Operation state machines

#### Evidence

The new dedicated Operation card says its three fields are the normative state and defines these phases:

- `registered`
- `evaluating`
- `effect-commit-pending`
- `effect-committed`
- `post-effect`
- `reconciling`
- `terminal`

Evidence: `knowledge/architecture/operation-receipt-and-effect-lifecycle.md:41-68`.

It also explicitly says that `accepted`, `blocked`, and `partially-complete` are not independent Operation states, and defines the only total compact projection:

- `running`
- `outcome-unknown`
- `effect-committed`
- `succeeded`
- `rejected`
- `failed`
- `cancelled`
- `superseded`
- `expired`

Evidence: `knowledge/architecture/operation-receipt-and-effect-lifecycle.md:109-125`.

But the current integration decision calls a different vocabulary “the authoritative phases”:

- `admission`
- `reserved`
- `committing`
- `commit-unknown`
- `committed`
- `post-commit-processing`
- `awaiting-external-effect`
- `external-effect-unknown`
- `terminal`

Evidence: `knowledge/architecture/multi-application-integration-protocol-decision.md:89-93`.

Those terms are not aliases in the canonical mapping. Some also collapse phase and effect knowledge: `commit-unknown` and `external-effect-unknown` are modeled as `effect_knowledge` in the dedicated card, not phases.

The current application contract defines a third operation resource state list:

- `accepted`
- `running`
- `blocked`
- `partially-complete`
- `succeeded`
- `failed`
- `cancelled`
- `expired`

Evidence: `knowledge/architecture/application-api-and-event-contract.md:26-40`, especially line 32.

This third list makes `accepted`, `blocked`, and `partially-complete` states even though the dedicated card explicitly rejects that. It also omits `outcome-unknown`, `effect-committed`, `rejected`, and `superseded`, which are essential to avoid false rollback and hidden batch state.

The conflict also appears in cancellation vocabulary. The dedicated card records a generic `cancellation-requested` annotation at or after `effect-commit-pending` (`operation-receipt-and-effect-lifecycle.md:136-140`), while scenario AR-33 publishes `cancellation-requested-after-effect` as a named nonterminal observation (`knowledge/trust/architecture-stress-scenarios.md:468-480`). That observation is not defined in the canonical projection table.

#### Consequence

An implementer cannot determine:

- which phase enum is stored;
- whether `blocked` is a phase, annotation, or transport projection;
- whether partial completion is a parent-only derived summary or a writable operation state;
- whether `commit-unknown` belongs to phase or effect knowledge;
- which values are legal in OpenAPI, storage constraints, SDK enums, events, audit, or conformance fixtures;
- which cancellation observation is canonical; or
- whether an old client can safely interpret the repaired state machine.

This is substantively the same failure class as prior finding `IP-M01`, which the reconciliation claims is repaired.

#### Required repair

1. Make `operation-receipt-and-effect-lifecycle.md` the sole enum and transition authority.
2. Replace `multi-application-integration-protocol-decision.md:91` with the exact canonical phase, effect-knowledge, and final-outcome fields or an explicit link with no restated enum.
3. Replace `application-api-and-event-contract.md:32` with the canonical fields and total compact projection; state that `partially-complete` is parent-batch projection only.
4. Either define `cancellation-requested-after-effect` as an exact derived observation in the canonical card or use the existing `cancellation-requested` term consistently.
5. Add cross-card destructive fixtures that insert either rival vocabulary into the decision, application contract, system map, persistence card, or scenarios and require failure.

#### Closure evidence

- Repository-wide Operation vocabulary scan has no active rival state model.
- Transition table and every dependent summary use the same canonical values.
- API/schema fixture, storage constraint fixture, batch fixture, cancellation race fixture, and status projection fixture all derive from that one table.
- Fresh cold review finds no second writable or normative vocabulary.

---

### FIP-M01 — Major — The permitted client-credentials workload grant has no matching subjectless OAuth lifecycle

#### Evidence

The authentication/cryptographic decision explicitly selects a machine workload path:

> Client credentials grant is permitted only for the client's own bounded workload authority.

Evidence: `knowledge/architecture/authentication-and-cryptographic-stack-decision.md:84-89`.

The integration decision repeats that client credentials carry a registered workload's bounded authority and says OAuth objects bind a subject handle **or workload**:

- `knowledge/architecture/multi-application-integration-protocol-decision.md:111-117`
- `PLAN.md:293`

But the card that claims to own the **complete OAuth delegation lifecycle** models only the human authorization-code family:

- `AuthorizationTransaction` is subject-unbound only until authenticated subject selection, then binds exactly one `SubjectId`; it produces consent, grant, and code (`oauth-delegation-and-grant-lifecycle.md:24-30`).
- `AuthorizationGrant` binds exactly one subject and one originating transaction (`:29`).
- every `AccessTokenRecord` binds a subject (`:31`).
- every `RefreshTokenFamily` binds a subject (`:32`).
- the lifecycle and current-authority cuts are PAR, human rendering/approval, authorization-code issuance/redemption, access/refresh issuance, introspection, and protected effect (`:36-61`).

There is no subjectless `WorkloadGrant`, no client-credentials token transaction, no workload consent/mandate cardinality, no rule saying refresh is forbidden or allowed for that path, and no cut defining exactly which application/workload authority is revalidated at token issue and protected effect.

#### Consequence

The repository simultaneously permits and cannot represent a client-credentials grant. Implementers must either:

- invent a subject placeholder;
- misuse a human `SubjectId` for an application workload;
- bypass the declared grant lifecycle and current-authority cuts;
- silently treat client authentication as authorization; or
- reject a path the selected decision says is permitted.

Any of those outcomes violates the human/application separation and reopens prior `IP-M02` for workload clients.

#### Required repair

Choose one explicit path:

1. **Model client credentials:** add a separate subjectless `WorkloadAuthorizationGrant` or a tagged grant principal union with disjoint human/workload variants; define exact owner, application/tenant/client/audience/action/purpose/cardinality, issuance, token, refresh prohibition or policy, introspection, revocation, transfer, incident, restore, retention, and protected-effect cuts; prohibit conversion between variants.
2. **Do not select client credentials yet:** remove every statement that permits the grant and keep workload access unavailable until its lifecycle is selected.

Do not represent workloads with synthetic humans or nullable subject semantics inside a human grant.

#### Closure evidence

- Every selected OAuth grant type has an exact aggregate, principal variant, owner, cardinality, state machine, current-authority cuts, and negative role-confusion fixtures.
- Client authentication cannot by itself produce a permit.
- No workload record contains or requires a fake `SubjectId`.

---

### FIP-M02 — Major — New-event enrollment has mutually exclusive wildcard rules

#### Evidence

The dedicated evolution card is categorical:

- a new event type is opt-in only;
- it is not delivered until the subscription explicitly adds the type and supported schema range;
- a wildcard means a governed approved set, never future automatic enrollment;
- this applies even to old wildcard subscriptions.

Evidence: `knowledge/architecture/api-schema-evolution-and-retention.md:27-49`, especially lines 39 and 47-49.

The application contract agrees:

- a new event type is never delivered merely because a subscription used a wildcard (`application-api-and-event-contract.md:54-64`);
- new types require explicit opt-in (`:68-78`);
- automatic enrollment is release-blocking (`:92-94`).

The current integration decision reopens the opposite rule:

> New event types require explicit subscription opt-in unless the contract already declared a safe wildcard class.

Evidence: `knowledge/architecture/multi-application-integration-protocol-decision.md:133-143`, especially line 137.

#### Consequence

An application that enrolled in a wildcard class may or may not receive a later event type without a new consent/authorization decision. This is not a harmless compatibility detail: a new event can introduce new personal data, lifecycle meaning, volume, processing duties, and receiver behavior. The conflict defeats the allowlist, current authorization, and “no automatic new-event enrollment” release blocker.

#### Required repair

Select one rule. The safer rule already dominant in two cards is:

- a wildcard resolves to an immutable or versioned explicit approved set at subscription revision;
- new types never join that set automatically;
- an authorized subscription revision or explicit version negotiation is required.

If future-category enrollment is genuinely desired, it must be a separately named capability with a closed semantic/data-class ceiling, explicit consent, compatibility and abuse analysis—not the word `wildcard`.

#### Closure evidence

- One exact rule appears in decision, evolution, application contract, AsyncAPI subscription schema, examples, migration fixtures, and checker.
- A destructive addition of `unless ... wildcard` fails.
- An old subscription never receives a newly defined type in the negative fixture.

---

### FIP-M03 — Major — Gap detection and reconciliation no longer have an observable ordering/cursor contract

#### Evidence

The research synthesis says the selected path includes:

- per-resource sequence/revision;
- pull reconciliation;
- stable sequence/checkpoint information for receiver recovery.

Evidence: `knowledge/prior-art/api-event-and-versioning-research.md:53-76` and `:91-112`, especially lines 57-58, 68, and 100.

The integration decision says duplicate, reorder, delay, and **gap** are normal and that delivery semantics fixtures must produce the documented receiver outcome:

- `knowledge/architecture/multi-application-integration-protocol-decision.md:119-131`
- acceptance gate `:204-205`
- first-step fixture `:229-233`

The current event-security card scopes identifiers and says a gap beyond retained detail yields current-state reconciliation or unavailable, but it does not define:

- a resource revision carried by the event;
- a declared ordered stream identity and sequence;
- the ordering scope;
- a subscription cursor/watermark shape;
- the invariant for cursor advancement across a gap;
- the exact pull/catch-up response when detail is retained;
- the current-state reconciliation coordinate when detail expired; or
- how a receiver detects a missing event rather than merely observing later delivery.

Evidence: `knowledge/architecture/event-delivery-security-and-control-notices.md:23-48`, `:101-105`, and `:119-123`.

The application contract likewise says duplicates and out-of-order arrival are expected and mentions catch-up, but does not supply those coordinates or ordering semantics: `knowledge/architecture/application-api-and-event-contract.md:54-66`.

Historical comparison confirms this is a repair regression, not merely an unselected detail. Commit `b9a542c...` contained `ratahqrevision`, optional narrow `ratahqstream`/`ratahqsequence`, monotonic ordering scope, subscription cursor, gap detection, bounded replay, and current-state/tombstone reconciliation. The repair replaced that section with a link to a new card that does not carry those semantics.

#### Consequence

At-least-once delivery without an ordering/revision/cursor coordinate detects duplicates but not omission. A receiver cannot know whether it missed an event, whether a late event is stale relative to current state, which cursor is safe to advance, or what state must be reconciled. The acceptance gate claims a documented gap outcome that the normative protocol no longer defines.

#### Required repair

Restore a privacy-scoped reconciliation contract in the event card or a dedicated linked card:

1. define the exact optional resource revision and declared stream/sequence fields;
2. define ordering scope and explicitly deny global order;
3. bind every coordinate to application/subscription so it cannot correlate recipients;
4. define subscription cursor/watermark monotonicity, gap representation, and no-advance-across-gap behavior;
5. define bounded catch-up, current-state reconciliation, tombstone/unavailable response after retention, and current-authorization cuts;
6. define receiver handling of late events, unknown versions, erased payloads, and control notices; and
7. restore destructive reorder/gap/cursor fixtures.

#### Closure evidence

- A receiver can mechanically detect a gap within every declared ordered scope.
- Two recipients cannot correlate the same internal revision/sequence through equal public coordinates unless that equality is explicitly authorized and non-personal.
- Catch-up after revocation still denies ordinary data while independent control notices remain deliverable.
- Retention expiry yields exact current-state/tombstone/unavailable semantics.

---

### FIP-M04 — Major — Green repair gates do not test cross-card semantic coherence and currently certify false closure

#### Evidence

The repair checker correctly disclaims that it proves semantic consistency:

> These checks prove that reviewed contracts and contradiction sentinels are present. They do not prove ... protocol correctness ...

Evidence: `scripts/check_integration_protocol_repair.py:1-7`.

Its Operation/OAuth section reads only the dedicated Operation and OAuth cards and checks for required phrases there:

- files read at `scripts/check_integration_protocol_repair.py:125-156`;
- it does not scan the integration decision or application contract for rival Operation vocabularies;
- it does not check the client-credentials workload path.

Its event/evolution section reads only the dedicated event and evolution cards (`:159-188`); it does not check the integration decision's wildcard exception or the missing cross-card gap/reconciliation contract.

The destructive mutation suite only changes required phrases in the dedicated cards. It has no additive mutant that inserts a rival operation state list into another active card, no workload-grant mutant, no wildcard exception mutant, and no removal of revision/sequence/cursor semantics because those semantics are already absent. Evidence: `scripts/test_integration_protocol_repair_checks.sh:1-96`.

Despite those declared limitations, current gates overstate the result:

- node N2 says all shared architecture and the integration decision use one noncontradictory model because `--check all` passes (`gates/integration-protocol-repair/node-integration.md:10-13`);
- G70 says rival status vocabularies were replaced (`GATES.md:370-373`);
- G65 says events and evolution have exact semantics (`GATES.md:343-346`);
- PLAN says only fresh review remains (`PLAN.md:379-384`).

The full aggregate suite passed during this review while `FIP-B01`, `FIP-M01`, `FIP-M02`, and `FIP-M03` remained present.

#### Consequence

The documentation assurance mechanism is green on precisely the cross-card contradictions it was meant to catch. That makes N2/G65/G70 evidence false as completion evidence, even though the scripts are honest textual alarms. A future repair could regress by adding a conflicting sentence anywhere outside the narrow checker inputs and still pass.

#### Required repair

1. Reopen N2, G65, G70, G73, and every leaf evidence row whose premise is contradicted by this report.
2. Keep the scripts' honest “textual alarm” disclaimer.
3. Extend checks to a declared inventory of all current normative consumers of Operation, OAuth principal variants, event enrollment, and gap reconciliation.
4. Add additive contradiction mutants, not only replacement/removal mutants.
5. Make gate evidence say exactly what the checker proves; reserve semantic closure for a clean exact-commit review.
6. After repairing all findings, commit, rerun all suites, and obtain a new independent review. Do not preserve this failed review as passing evidence.

#### Closure evidence

- Each cross-card contradiction in this report becomes an explicit failing mutation.
- Gate evidence distinguishes textual presence, structural consistency, and independent semantic review.
- The aggregate suite fails on the reviewed commit before repair and passes only after repair.

---

### FIP-m01 — Minor — The membership identifier has two unregistered canonical names

#### Evidence

The identity owner and session contract use `MembershipId`:

- `knowledge/architecture/identity-context-and-external-account-binding.md:23-30,63`
- `knowledge/architecture/authentication-session-and-recovery.md:49-53`

The public identity table uses `ApplicationMembershipId`:

- `knowledge/architecture/multi-application-integration-protocol-decision.md:41-50`

No vocabulary card or alias rule states that these are the same type.

#### Consequence

Schema authors can create two identifiers or expose the internal membership key when the public contract intended a scoped handle.

#### Required repair

Choose one internal aggregate type name. If public exposure needs a separate handle, name it explicitly (for example `ApplicationMembershipHandle`) and define its scope/non-correlation. Update vocabulary, identity card, session card, decision table, schemas, and checker together.

---

### FIP-m02 — Minor — Application tenant ownership is described as both lifetime-immutable and transferable

#### Evidence

The registry says an application belongs to exactly one owning tenant “for its entire active lifecycle” (`knowledge/architecture/tenant-and-application-registry.md:15-21`). The same card later permits an exceptional reviewed transfer of that same application to a different tenant and only sometimes requires decommission/new ID (`:39-43`).

#### Consequence

It is unclear whether `ApplicationId -> TenantId` is immutable forever or single-valued at each revision. The answer affects membership denormalization, Operation idempotency scope, client/grant/subscription reissue, audit, cache invalidation, and old-event interpretation.

#### Required repair

State one rule explicitly:

- immutable owner for the full identifier lifetime, with transfer represented by successor `ApplicationId`; or
- exactly one owner at every revision, with a fully specified transfer epoch and old/new coordinate migration.

Given the existing client and isolation rules, successor `ApplicationId` is the simpler and safer default.

---

### FIP-m03 — Minor — Historical/gate prose contains two misleading exactness claims

#### Evidence

`PLAN.md:341` still says “application/tenant/install/client resolution” in an earlier status log without marking that line itself superseded. The same file later rejects installation authority, and `knowledge/log.md:11` does mark the wording superseded, so this is residue rather than active architecture.

`gates/integration-protocol-repair/leaf-review-evidence.md:20-23` says IP-N01 through IP-N04 “each appear exactly once.” The reconciliation contains one table disposition row per note, but `IP-N01` also appears in the preceding explanatory paragraph (`knowledge/prior-art/integration-protocol-review-b9a542c-reconciliation.md:20-22,37-44`). The checker actually verifies exactly one **table row**, not one textual appearance (`scripts/check_integration_protocol_repair.py:204-209`).

#### Consequence

Neither issue changes the selected model, but both weaken the repository's insistence on exact historical and verification claims.

#### Required repair

- Mark the PLAN status line explicitly superseded or rewrite it as historical wording.
- Change R4 evidence to “one disposition table row per note,” matching the checker.

---

## Non-findings and retained strengths

### FIP-N01 — Note — The one-human/many-membership invariant is coherent

The central user invariant is now consistently expressed in the active normative cards:

- a canonical `SubjectId` denotes exactly one actual human;
- one human is intended to have at most one active canonical `SubjectId`;
- technology's inability to prove uniqueness creates explicit provisional/suspected-duplicate/contested states, not legitimate personas;
- one human may have many application memberships, aliases, authenticators, external principals, and local account bindings;
- one (`SubjectId`, `ApplicationId`) pair has at most one active membership;
- exact principal/account references are uniquely reserved;
- merge and erroneous-merge split preserve provenance, invalidate dependencies, fence authority, notify, contest, and remedy;
- applications receive scoped handles and cannot enumerate other memberships or duplicate cases.

Primary evidence:

- `knowledge/architecture/identity-context-and-external-account-binding.md:15-162`
- `knowledge/architecture/authentication-session-and-recovery.md:16-105`
- `knowledge/trust/identity-and-influence-plurality.md:16-65`
- `knowledge/passport/identity-plurality.md:16-26`
- `knowledge/trust/re-entry-after-exit.md:16-77`
- `knowledge/governance/decision-rights.md:76-78`

No active non-reference card was found that legitimizes multiple deliberate canonical personas for one human. Historical references retain the old doctrine as immutable review evidence; current prior-art and decision cards mark it superseded.

### FIP-N02 — Note — Application/tenant cardinality and removal of installation authority are coherent

Current active cards consistently say:

- one `ApplicationId` has one owning `TenantId` at a time;
- standalone applications receive a singleton tenant;
- a product serving several tenants registers distinct tenant-owned applications;
- product-family grouping is non-authoritative;
- no `InstallationId` can scope identity, tokens, operations, events, quotas, or data.

Primary evidence:

- `knowledge/architecture/tenant-and-application-registry.md:15-43,80-105`
- `knowledge/architecture/identity-context-and-external-account-binding.md:23-34,53-63`
- `knowledge/architecture/multi-application-integration-protocol-decision.md:37-58`

`FIP-m02` asks only for exact temporal transfer semantics; it does not reopen the one-owner/no-installation decision.

### FIP-N03 — Note — Event identity, signature, destination, and control-notice repairs are strong

The event-security card now provides:

- undisclosed internal `DomainEventId`;
- independent subscription-scoped CloudEvents IDs and causal/operation aliases;
- fresh per-attempt `delivery_id`;
- two-recipient and retry fixtures;
- exact RFC 9421 covered components and parameters;
- content digest over transmitted bytes;
- registered public-target reconstruction;
- signing metadata, cache, overlap, revocation, and compromise rules;
- connection-time DNS classification/pinning and redirect/credential prohibition;
- separate ordinary-data and mandatory minimized control-notice authority/capacity;
- receipt versus remedy separation.

Evidence: `knowledge/architecture/event-delivery-security-and-control-notices.md:17-140`.

The remaining event findings concern enrollment and gap reconciliation, not these repaired security boundaries.

### FIP-N04 — Note — Prior rejected review preservation and finding reconciliation are honest

The preserved prior review:

- is exactly 329 lines;
- has SHA-256 `55d2493b7366f82fbd4548efd4ecf3b3f3438e481a96d2bb3edd2b4ffd947103`;
- binds commit `b9a542c6e27ffdd468ac398b2468b723027e353f`;
- retains its rejected verdict and 1 Blocker / 6 Major / 1 Minor / 4 Note count.

Evidence: `knowledge/references/ratahq-okf-0.2-integration-protocol-cold-review-b9a542c.md` and `knowledge/prior-art/integration-protocol-review-b9a542c-reconciliation.md:18-48`.

Every original finding and note has a disposition row. The later user decision properly supersedes prior non-finding IP-N01. This review does not find evidence that the old report was rewritten or silently discarded. It does find that IP-M01 and part of IP-M02 are not fully closed in active cards.

### FIP-N05 — Note — Research-evidence claims are appropriately narrowed and current standards claims checked here were accurate

The research packet does not pretend to retain absent reader artifacts. It explicitly says:

- six isolated agents reported full-text reads;
- only structured synthesis was retained;
- raw transcripts, PDF digests, and page spans were not retained;
- the full-read labels are not independently replayable evidence.

Evidence:

- `knowledge/prior-art/api-event-and-versioning-research.md:31-35,39-58`
- `knowledge/references/integration-protocol-arxiv-search-ledger-2026-08-28.md:18-35,79-92`

The ledger has 38 numbered unique disposition rows: 6 finalists, 10 supporting/trap records, and 22 exclusions.

Read-only official-source checks during this review confirmed the dated claims that:

- OpenAPI 3.2.0 is the latest published OAS and is dated 2025-09-19;
- AsyncAPI 3.1.0 was released 2026-01-31 as a non-breaking minor;
- CloudEvents 1.0.2 remains the stable core/HTTP/JSON/webhook release;
- RFC 9700 is OAuth 2.0 Security Best Current Practice; and
- `draft-ietf-httpapi-idempotency-key-header-07` is expired.

These checks do not independently reproduce the six paper reads or certify every dated crate version; the repository does not claim that they do.

---

## Required audit matrices

### Canonical human and membership matrix

| Question | Result | Evidence / caveat |
| --- | --- | --- |
| Does one canonical `SubjectId` denote one actual human? | Pass | Identity card lines 17-21; founding/system/trust cards agree. |
| Is one human intended to have at most one active canonical ID? | Pass | Identity card lines 17-20, 53-61. Imperfect proof is explicitly acknowledged. |
| Are duplicates legitimate personas? | Pass: prohibited | They are provisional/suspected/contested defects or repair cases. |
| Can one human belong to many applications? | Pass | Explicit membership cardinality and OAuth/direct-signup ceremony. |
| Can one person have multiple accounts/principals in one application? | Pass | One membership may have many authenticators/account bindings. |
| Is (`SubjectId`,`ApplicationId`) membership unique? | Pass | At most one active membership. |
| Is an exact external/local principal unique? | Pass | At most one active subject and membership in its namespace. |
| Are aliases public correlators? | Pass: prohibited | App handles and aliases are scoped; canonical ID stays internal. |
| Can applications enumerate other memberships or duplicate cases? | Pass: prohibited | Values, errors, timing, events, logs, exports, and support covered. |
| Are merge and erroneous split governed? | Pass | Separate adjudication, provenance, fencing, invalidation, notice, appeal, remedy. |

### Signup, linking, recovery, and correction matrix

| Journey | Selected behavior | Result |
| --- | --- | --- |
| OAuth signup | Enters `create-or-bind-membership`; auth proves principal control only | Pass |
| Direct signup | Same create-or-bind ceremony; may bind existing or create provisional | Pass |
| Invitation/migration | Explicit creation route under membership lifecycle | Pass |
| Existing-person binding | Fresh controller proof plus exact principal reservation | Pass |
| New apparent human | Provisional ID with restrictions/review/expiry | Pass |
| Possible duplicate | Quarantine without enumeration or adverse inference | Pass |
| Link | Current person control and exact fresh principal proof | Pass |
| Unlink | Revokes dependent route/session, not person/history | Pass |
| Leave application | Ends membership without deleting person/other memberships | Pass |
| Recovery | Restores bounded control; cannot create/merge/split or restore graph authority | Pass |
| Merge | Adjudicated one-human finding, one continuing ID, dependency invalidation | Pass |
| Erroneous merge split | Explicit assignment per actual human; ambiguity quarantined | Pass |
| Provider reassignment | Revokes/quarantines binding; no history inheritance | Pass |
| Re-entry after exit | Same canonical person or provisional/duplicate review; no resurrection | Pass |

### Application and tenant matrix

| Question | Result | Caveat |
| --- | --- | --- |
| Does every app have one tenant owner? | Pass | Transfer-time immutability needs `FIP-m02` clarification. |
| Does standalone mean null tenant? | Pass: prohibited | Singleton tenant required. |
| Is `InstallationId` authoritative? | Pass: prohibited | No active normative use found. |
| Does multi-tenant SaaS use one cross-tenant app ID? | Pass: prohibited | Distinct tenant-owned applications required. |
| Can a product-family label grant authority? | Pass: prohibited | Discovery only. |
| Are credentials shared across apps/environments? | Pass: prohibited | Registry and auth cards agree. |

### Operation matrix

| Area | Result |
| --- | --- |
| Singular aggregate owner | Pass in dedicated cards: Application command/query/event module |
| Target domain effect owner | Pass: target module only |
| Atomic effect/Operation link | Pass |
| Exact idempotency scope and semantic fingerprint | Pass |
| Unknown commit | Pass in dedicated card |
| Failure effect knowledge | Pass in dedicated card |
| Cancellation after commit | Pass in dedicated card; scenario label needs alignment |
| Batch semantics | Pass in dedicated card |
| Retention/tombstone | Pass |
| Cross-card phase/status consistency | **Blocker: fail (`FIP-B01`)** |

### OAuth matrix

| Area | Result |
| --- | --- |
| Registry owns OAuth clients | Pass |
| Authority owns PAR/consent/grant/code/token/refresh | Pass for human authorization-code path |
| PAR/RAR/PKCE and exact redirect/resource | Pass |
| Code single-use | Pass |
| Refresh rotation/reuse fencing | Pass |
| Introspection and effect reauthorization | Pass |
| OIDC RP versus OAuth AS separation | Pass |
| Merge/split/unlink/incident/restore fencing | Pass |
| Human grant cardinality | Pass |
| Client-credentials workload grant | **Major: fail (`FIP-M01`)** |

### Event and evolution matrix

| Area | Result |
| --- | --- |
| Internal event ID nondisclosure | Pass |
| Subscription-scoped external event identity | Pass |
| New delivery ID per attempt | Pass |
| Signature binds target/subscription/delivery/body | Pass |
| Signing metadata/rotation/compromise | Pass |
| Connection-time SSRF/DNS control | Pass |
| Ordinary data versus control notice | Pass |
| Control-notice capacity/expiry/remedy | Pass |
| New-event subscription enrollment | **Major: contradictory (`FIP-M02`)** |
| Gap detection/order/cursor/current-state reconciliation | **Major: incomplete (`FIP-M03`)** |
| Error/retry/ack/privacy/limit compatibility | Pass |
| Deprecation/emergency retirement | Pass |
| Finite, non-reconstructive record retention | Pass |

### Prior-review reconciliation matrix

| Prior item | Current disposition in this review |
| --- | --- |
| IP-B01 app/tenant/install/client cardinality | Repaired, subject to transfer-time clarification `FIP-m02` |
| IP-M01 Operation ownership/state | **Not fully repaired: `FIP-B01`** |
| IP-M02 OAuth lifecycle | Repaired for human code flow; workload path remains **`FIP-M01`** |
| IP-M03 event ID correlation | Repaired |
| IP-M04 signature binding | Repaired |
| IP-M05 mandatory control notices | Repaired |
| IP-M06 compatibility/retention | Mostly repaired; wildcard contradiction `FIP-M02` |
| IP-m01 reader reproducibility | Repaired honestly |
| IP-N01 old identity-context non-finding | Correctly superseded by user decision |
| IP-N02 RP/AS split | Retained |
| IP-N03 adapter boundaries | Retained |
| IP-N04 stage containment | Retained |

---

## Gate and test audit

### Commands run and results

1. `git rev-parse HEAD`
   - Result: `3a7db4e8adccf1b8c579157e127cd1e3dbebe3f0`
2. `git status --porcelain=v1`
   - Result at start: empty
3. `git show --stat --oneline HEAD`
   - Result: repair commit inspected; 78 files changed
4. Full numbered reads of the repaired identity, registry, Operation, OAuth, event-security, schema-evolution, application-contract, integration-decision, authentication, module-map, trust identity, re-entry, scenarios, prior-review, reconciliation, research, ledger, gates, PLAN, and checker/test files
   - Result: cross-card findings recorded above
5. Repository-wide old-doctrine, installation, Operation-state, OAuth ownership, event wildcard, membership-ID, and gap/reconciliation searches with `rg`
   - Result: no active old persona doctrine or authoritative installation aggregate; contradictions listed above found
6. `wc -l` and `shasum -a 256` on the preserved prior review
   - Result: 329 lines; expected SHA-256 matched
7. `bash scripts/test_integration_protocol_repair.sh`
   - Result: `ALL_INTEGRATION_PROTOCOL_REPAIR_GATES_OK`
8. `python3 scripts/okf_lint.py knowledge --check-index-coverage`
   - Result: `INDEX COVERAGE: complete`; `OKF 0.2 VALID`
9. `git diff --check`
   - Result: empty
10. Official web-source checks for OpenAPI, AsyncAPI, CloudEvents, RFC 9700, and the idempotency-key draft
    - Result: dated status claims checked here were accurate

### Interpretation

The green suite establishes file presence, exact phrases, preserved artifacts, index validity, and declared mutation sentinels. It does **not** establish cross-card semantic coherence. The suite's own checker says so. The fact that all tests pass while this report finds an active three-way Operation contradiction is direct evidence for `FIP-M04`, not evidence against it.

---

## Repair order

1. **Repair `FIP-B01` first.** No schema, persistence, API, worker, cancellation, batch, or SDK architecture can safely proceed while three operation state machines are active.
2. **Repair `FIP-M01`.** Decide whether client credentials are selected; then model or remove the subjectless workload grant path.
3. **Repair `FIP-M02`.** Make new-event opt-in categorical across all cards and fixtures.
4. **Repair `FIP-M03`.** Restore privacy-scoped revision/sequence/cursor/gap/current-state reconciliation semantics.
5. **Repair `FIP-M04`.** Reopen overstated gates and add cross-card/additive mutation coverage.
6. Resolve the three Minor naming/history exactness items.
7. Rerun all historical and repair suites.
8. Commit an exact clean repair baseline.
9. Obtain another independent cold review of that exact commit. Close N6/G73 only if it reports zero Blockers and zero unresolved Majors.

## Readiness boundary

This report does not authorize implementation, dependency admission, registration, deployment, migration, personal-data processing, or production. It evaluates whether the conceptual documentation is coherent enough to proceed to the next architecture phase.

At commit `3a7db4e8adccf1b8c579157e127cd1e3dbebe3f0`, it is not.

## Final review disposition

- **Central one-human/many-application-membership concept:** accepted as coherent.
- **Application/tenant/no-installation concept:** accepted, with a Minor transfer-time clarification.
- **Integration protocol semantic repair:** rejected pending `FIP-B01` and `FIP-M01`–`FIP-M04`.
- **Next architecture phase:** do not advance yet.
- **Required next artifact:** repaired exact commit plus fresh independent temporary-Markdown review.
