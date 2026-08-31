# Row-by-row disposition draft — production-readiness closure report

Source ledger: `knowledge/operations/production-readiness-checklist.md` (40 rows, coverage matrix lines 41–80).

This draft supplies one disposition per row for the orchestrator to merge. It advances nothing on its
own. Two rows are being advanced by other agents and carry a stub line only.

Scope note grounding every "State" below: the checklist's own preamble states that every row remains
`documented` until later-stage evidence earns a higher state, and `knowledge/vision/status-and-readiness.md`
records that the repository "currently contains the **knowledge foundation, conceptual model, conceptual
architecture, reference-architecture principles, and technology-selection decisions**" and that these
"remain pre-implementation". Every card referenced by the 40 rows carries
`mechanism_maturity: conceptually_selected`, except `propagation-observability-and-attack-monitoring.md`,
which is `candidate`.

A note on what is *not* evidence. The `gates/*.md` ledgers verify that a card exists and contains
required clauses (e.g. `gates/production-readiness/leaf-platform-identity.md` P1–P6 are `rg` checks over
`knowledge/architecture/*.md`). They are document-conformance ledgers, not evidence that a running system
satisfies a gate. They are cited below only where a row's gate is itself about documentation.

Likewise, a row's own canonical card is the row's *contract*. Citing the contract as evidence of itself
would be circular, so rows whose only artifact is their card are recorded as "none".

## Summary table

| # | Row (Domain / capability) | State | Primary blocker category |
| --- | --- | --- | --- |
| 1 | Product and governance / purpose and consequence | `documented` | governance decision |
| 2 | Product and governance / reliance and remedy | `documented` | implementation stage pending |
| 3 | Product and governance / constituted bodies and appeals | `documented` | governance decision |
| 4 | Product and governance / community and issuer onboarding | `documented` | external party |
| 5 | Product and governance / human comprehension and localization | `documented` | external party |
| 6 | Product and governance / commercial, billing, and entitlement separation | `documented` | governance decision |
| 7 | Architecture / system and trust boundaries | `documented` | implementation stage pending |
| 8 | Architecture / tenant onboarding and offboarding | `documented` | implementation stage pending |
| 9 | Identity and access / canonical human, membership, and conflict lifecycle | `documented` | implementation stage pending |
| 10 | Architecture / authentication and sessions | `documented` | implementation stage pending |
| 11 | Architecture / authorization and policy | `documented` | implementation stage pending |
| 12 | Architecture / ledger, graph, and projection runtime | `documented` | implementation stage pending |
| 13 | Architecture / propagation and rating enablement | `documented` | governance decision |
| 14 | Architecture / application API and event contract | `documented` | implementation stage pending |
| 15 | Architecture / developer integration, documentation, and sandbox | `documented` | implementation stage pending |
| 16 | Security and privacy / engineering | `documented` | external party |
| 17 | Security and privacy / cryptographic custody | `documented` | external party |
| 18 | Security and privacy / admin and control-plane access | `documented` | real deployment |
| 19 | Data governance / residency and lifecycle | `documented` | real deployment |
| 20 | Data / import and export | `documented` | implementation stage pending |
| 21 | Data / audit accountability | `documented` | implementation stage pending |
| 22 | Reliability and observability / service and dependencies | `documented` | real deployment |
| 23 | Reliability / observability and notification delivery | `documented` | real deployment |
| 24 | Reliability / API and webhook health | `documented` | real deployment |
| 25 | Reliability / quota, rate-limit, and overload | `documented` | real deployment |
| 26 | Reliability / cost guardrails | `documented` | real deployment |
| 27 | Delivery and change / deployment and configuration | `documented` | real deployment |
| 28 | Delivery / migrations and compatibility | `documented` | implementation stage pending |
| 29 | Delivery / software supply chain | `documented` | implementation stage pending |
| 30 | Delivery / clean-environment developer setup | advancing to `implemented` | (handled by another agent) |
| 31 | Verification / layered test evidence | advancing to `implemented` | (handled by another agent) |
| 32 | Verification / adversarial, performance, migration, restore | `documented` | real deployment |
| 33 | Operations and support / ownership, runbooks, on-call | `documented` | external party |
| 34 | Operations and support / user, tenant, and status support | `documented` | external party |
| 35 | Operations and support / abuse and incident response | `documented` | real deployment |
| 36 | Operations and support / maintenance and access review | `documented` | real deployment |
| 37 | Compliance and accessibility / privacy, contracts, records | `documented` | external party |
| 38 | Continuity / backup, restore, and regional failure | `documented` | real deployment |
| 39 | Continuity / dependency and provider exit | `documented` | real deployment |
| 40 | Retirement / capability and system exit | `documented` | real deployment |

## Counts by blocker category

Across the 38 rows dispositioned here (rows 30 and 31 are excluded — they are advancing under other agents):

| Blocker category | Rows | Row numbers |
| --- | --- | --- |
| Real deployment | 15 | 8, 18, 19, 22, 23, 24, 25, 26, 27, 32, 35, 36, 38, 39, 40 |
| Implementation stage pending | 9 | 2, 7, 12, 14, 15, 20, 21, 28, 29 |
| External party | 10 | 4, 5, 9, 10, 11, 16, 17, 33, 34, 37 |
| Governance decision | 4 | 1, 3, 6, 13 |
| **Total** | **38** | |

Partial evidence: 19 of 38 rows point at at least one real repository artifact; 19 are "none".

**Reclassification, 2026-08-30.** Rows 9, 10 and 11 moved from *implementation stage pending* to
*external party*. Their modules are built — `engine/ratahq-identity` (79 tests),
`engine/ratahq-authn` (83), `engine/ratahq-authz` (81) — and the owning service
`engine/ratahq-service` now holds the state and keys those crates documented that they could
not hold for themselves. What blocks each row is no longer code: it is independent review, a real
identity provider, and a second accountable person. **No row state changed.** All three remain
`documented`; a built module is not an advanced row, and the ledger's separation rules make
author-equals-owner a boundary for any higher state.

---

## 1. Product and governance / purpose and consequence

- **Row:** Product and governance / purpose and consequence
- **State:** `documented`
- **Blocking dependency:** *Governance decision* — **charter ratification**. The row's evidence field
  requires an *approved* purpose, prohibited-use, consequence and decision-rights record, and
  `knowledge/governance/constitutional-governance.md` states that founders or operators "may propose an
  inaugural charter but cannot ratify their own authority", and that until ratification "the text is a
  proposal". Secondary: an external party — the constituency classes and the temporary multi-class
  ratification body that must confirm eligibility and common control.
- **Partial evidence already in the repo:** none. `knowledge/vision/founding-laws.md`,
  `knowledge/governance/constitutional-governance.md` and `knowledge/governance/decision-rights.md` are the
  row's contract, and no artifact in the repository is an approval or ratification record.
- **First local step:** draft the inaugural charter's constituency-class definition and the ratification
  procedure as a separate ratifiable document, so the thing awaiting external assent is a concrete text
  rather than a description of one.

## 2. Product and governance / reliance and remedy

- **Row:** Product and governance / reliance and remedy
- **State:** `documented`
- **Blocking dependency:** *Implementation stage pending* — the recipient assurance and reliance module
  (`knowledge/architecture/recipient-assurance-evidence-and-lifecycle.md`, with
  `knowledge/trust/reliance-proposition.md` and `knowledge/trust/recipient-assurance-and-remedy.md`) has not
  been built; nothing in the repository can construct a reliance proposition, issue a receipt duty, or run a
  correction/appeal/remedy journey. Secondaries: charter ratification (row 3) for the appeal route the
  remedy journey terminates in, and real recipients to exercise it.
- **Partial evidence already in the repo:** none for the row's contract. The nearest artifact,
  `engine/ratahq-engine/src/error.rs`, gives typed fail-closed refusals rather than a defaulted answer, but
  it carries no proposition, recipient, receipt, or remedy semantics.
- **First local step:** define the `ReliancePropositionRef` and assurance-package types at the module seam
  and add a test that a consequential output cannot be produced without a bound proposition.

## 3. Product and governance / constituted bodies and appeals

- **Row:** Product and governance / constituted bodies and appeals
- **State:** `documented`
- **Blocking dependency:** *Governance decision* — **charter ratification and the appointment of the
  constituted bodies**. The gate requires every active mandate to terminate in an *operating* constituted
  body with an independent appeal route; no body has been constituted. Secondary: an external party — the
  people and organizations who would hold appointments without a founder or funder decisive bloc, which
  `constitutional-governance.md` requires.
- **Partial evidence already in the repo:** none. `knowledge/governance/constitutional-governance.md` and
  `knowledge/governance/decision-rights.md` specify quorum, conflict, removal, succession, emergency and
  amendment rules, but there is no ratification, appointment, meeting, decision or appeal record.
- **First local step:** write the appointment and conflict-disclosure record templates the row's evidence
  field names, so a future appointment produces a fielded artifact rather than prose.

## 4. Product and governance / community and issuer onboarding

- **Row:** Product and governance / community and issuer onboarding
- **State:** `documented`
- **Blocking dependency:** *External party* — real community and issuer organizations willing to hold a
  mandate, prove source control, and rehearse suspension, correction, source-loss and exit. Secondaries:
  charter ratification (a mandate must trace to a ratified charter) and implementation stage pending (the
  admission and claims path of `knowledge/evidence/authority-and-claims.md` is not built as a service).
- **Partial evidence already in the repo:** partial. `engine/ratahq-engine/src/admission.rs` (2200 lines)
  implements verified-receipt-to-disposition derivation under an explicit `AuthorityPolicy` /
  `AuthorityGroup` / `IssuerId` / `PolicyScopeId` model with typed `ReceiptRejection`. Scope limit, stated
  in `engine/ratahq-engine/src/lib.rs`: the crate "verifies neither roster truthfulness nor authority-group
  configuration — those are operator inputs", and their "known indistinguishable counterexamples (insider
  intent, hidden collusion, alias self-assertion) are recorded, not solved". The v6 custody protocol
  (`knowledge/operations/standing-successor-v6-external-operator-handbook.md`, "Onboarding an organization")
  and `knowledge/evidence/community-authority.md` describe the mandate shape but bind no real issuer.
- **First local step:** extend `admission.rs` with a mandate-scope check that refuses a receipt whose claim
  type falls outside its issuer's recorded mandate, with a fixture family for each refusal reason.

## 5. Product and governance / human comprehension and localization

- **Row:** Product and governance / human comprehension and localization
- **State:** `documented`
- **Blocking dependency:** *External party* — representative people from the actual audience, required for
  the comprehension and usability tests the gate names ("Representative people can understand purpose,
  scope, uncertainty, refusal, consent, linkage, contest and remedy without misleading compression").
  Secondary: implementation stage pending — no human-facing interface exists to test; the only surfaces are
  an operator CLI and an operator HTTP shell.
- **Partial evidence already in the repo:** none. `knowledge/rating/progressive-disclosure.md` and
  `knowledge/trust/disclosure-selection.md` set the disclosure contract; there is no locale inventory,
  terminology register, translation review, or usability result.
- **First local step:** produce the language/locale inventory and terminology register for the first target
  audience, including the exact refusal, unavailable, and no-rating wordings, so a comprehension study has
  fixed stimuli.

## 6. Product and governance / commercial, billing, and entitlement separation

- **Row:** Product and governance / commercial, billing, and entitlement separation
- **State:** `documented`
- **Blocking dependency:** *Governance decision* — **the commercial model**.
  `knowledge/vision/economic-alignment.md` carries a section titled "Open business-model decision"; without
  a selected model there is no pricing/entitlement map to test, and the row's Expiry field is
  "Commercial model/version". Secondaries: external party (payment providers, tax and refund counsel) and
  implementation stage pending (the entitlement seam of
  `knowledge/architecture/tenant-and-application-registry.md` is not built).
- **Partial evidence already in the repo:** none. The "Incompatible revenue power" section of
  `economic-alignment.md` states the neutrality constraint the gate enforces, but stating a constraint is
  not evidence that a commercial path satisfies it.
- **First local step:** close the open business-model decision as a dated decision card with the
  entitlement classes enumerated, then write the negative test list proving each class cannot reach
  admission, linkage, disclosure, standing, rating, governance, or queue priority.

## 7. Architecture / system and trust boundaries

- **Row:** Architecture / system and trust boundaries
- **State:** `documented`
- **Blocking dependency:** *Implementation stage pending* — the thirteen modules of
  `knowledge/architecture/module-interface-catalog.md` (canonical map:
  `knowledge/architecture/system-context-and-module-map.md`) are not built; only a first-party engine slice
  exists, so most authority and data flows named in the map have no owning code and no fail-closed seam to
  review. Secondary: real deployment, since the failure-mode review the row requires is meant to cover a
  deployed topology.
- **Partial evidence already in the repo:** partial, for one slice. The engine workspace is split along a
  real seam — `engine/ratahq-engine` (domain and refusal), `engine/ratahq-store` (the `Store` trait),
  `engine/ratahq-store-postgres` (adapter), `engine/ratahq-api` (transport only), `engine/ratahq-cli` — and
  `engine/ratahq-api/src/lib.rs` states that "No domain rule lives in a handler" and that `axum`/`http` types
  "never define identity, authority, refusal or trust semantics here". `gates/production-readiness/leaf-platform-identity.md`
  P1 records that the system-context card contains its required sections; that is a document check, not a
  topology review. Five further modules now exist — `engine/ratahq-identity`, `engine/ratahq-authn`,
  `engine/ratahq-authz`, the owning service `engine/ratahq-service` (which holds the only register,
  session authority and decision point in the system together with every signing key), and the tenant
  and application registry `engine/ratahq-tenancy`. That realizes the authority seam and the
  control-plane seam of the map; nine modules are still empty, so the row's failure-mode review still
  has no complete topology to cover.
- **First local step:** extend `knowledge/architecture/system-context-and-module-map.md` with a marked
  overlay showing which module seams the current engine workspace actually realizes and which are empty, so
  the gap is inspectable rather than inferred.

## 8. Architecture / tenant onboarding and offboarding

- **Row:** Architecture / tenant onboarding and offboarding
- **State:** `documented`
- **Blocking dependency:** *Real deployment*. The local state machine is now implemented, but the
  production admission evidence still needs independently administered custody/approval, real operator proof,
  and a deployed genesis-and-restart rehearsal. The registry module is built —
  `engine/ratahq-tenancy` — with `registerOrTransition` and
  `resolveApplication`, the immutable exactly-one `ApplicationId -> TenantId` ownership invariant, the
  full lifecycle table, credential epochs, and tombstones. The local genesis seam now exists:
  `ApplicationRegistry::stage_genesis_registry` owns the non-reopenable transition, while
  `PersistedService::genesis` matches a startup-fixed `LocalGenesisApproval`, privately mints and
  consumes `GenesisCapability`, stages the exact management pair, and returns only after atomic
  durable publication or exact-byte readback proves the commit. This is local custody, not proof
  that the operator was independently entitled to approve genesis. Remaining deployment work
  includes the orphan-access and orphan-data checks the gate requires; and one scoping
  limit worth stating — only the registry is durable, so a restarted service has forgotten every
  session, enrolment and activated policy.
- **Partial evidence already in the repo:** substantial. `engine/ratahq-tenancy` enforces, with a
  refusal rather than a convention: immutable owning tenant (a tenant change registers a successor and
  never mutates); tombstoned identifiers never reassigned; a system-created singleton tenant owning
  exactly one application; a successor inheriting no credential or attempt coordinate; a credential
  reference bound to one application and one environment for all time, surviving revocation; and
  suspension revoking the live credential so reactivation must mint a fresh epoch. Each of those has a
  paired refusal test, and the three release-blocking ones were falsified (guard disabled, paired test
  confirmed failing). The engine remains single-operator (`OperatorPrincipal`), which is a separate
  concern from the registry's tenancy.
  Three pieces landed on 2026-08-30. **Restore is proven at the library level**:
  `ApplicationRegistry::seal`/`restore_sealed` carry a domain-separated ed25519 signature, and
  restore revalidates every record and the cross-record invariants before installing, so a
  correctly signed but internally impossible snapshot refuses rather than loads. The headline
  test the row needs passes: a tombstone survives a seal/restore round trip and the restored
  registry still refuses to reassign the identifier. **Durable storage exists**: `Store` gained
  `put_registry_snapshot`/`get_registry_snapshot` (migration
  `engine/ratahq-store-postgres/migrations/0002_registry_snapshots.sql`, `bytea`, replace-whole,
  journalled, SERIALIZABLE), verified 9/9 against a real PostgreSQL 18.6 container on
  2026-08-30. The store deliberately does not interpret the bytes it holds. **The registry's
  caller-supplied-role floor is closed for ordinary commands** when the registry is held by
  `ratahq-service`: the ordinary path routes through `admit_registry`, which derives the registry
  role from the verified session's enrolment and discards whatever role the caller wrote in its
  request. The explicitly separate maintenance-token administration seam still hands the local
  custodian mutable registry access and bypasses that pipeline; it is a documented residual floor,
  not part of the ordinary-command claim. All three ordinary-path guards were falsified — guard
  broken, paired test confirmed failing.
  The loop closed the same day. `PersistedService` (`engine/ratahq-service/src/persistence.rs`)
  owns the synchronous service and the async `Store` and is the only place they meet: a command
  runs in memory, the registry is sealed, and the sealed bytes are written before the caller is
  told it succeeded. Start-up reads the snapshot back and refuses if it does not verify, rather
  than starting empty — starting empty would free every tombstoned identifier for reuse. A failed
  durable write **poisons** the service: memory is then ahead of the store, so every later command
  refuses until an operator restarts and reloads the last durable state. Eight tests restart the
  service for real (a new `PersistedService` over the same store, not a round trip), including the
  row's headline guarantee: a tombstoned identifier is still reserved after a restart. All three
  legs were falsified — disconnect the write, skip the restore, or drop the poisoning, and the
  paired tests fail.
  An independent review of that design on 2026-08-30 rejected part of its reasoning, and the
  repair landed the same day. The original claimed that an ambiguous write was an architectural
  floor closable only by moving domain logic into the database. It is not: the sealed snapshot is
  a receipt, so on a reported write failure the store is now read back and compared to the exact
  bytes that were sealed. A write that committed and then lost its acknowledgement is recognised
  as the success it is, rather than refused and poisoned. Failures are retried first, and
  poisoning is the last resort. The refusal vocabulary now distinguishes
  `PersistenceFailed` (observation confirms the change is absent) from
  `PersistenceUnobservable` (the store could not be read, so the refusal proves nothing) —
  the earlier single variant asserted absence it had not established.
  A second review the same day rejected the "no concurrency" framing around this row, correctly:
  the stack is concurrent (pooled connections, async I/O, SERIALIZABLE journal retries), and
  `&mut self` serializes commits only within one in-process service value — it is an assumption,
  not an invariant the database upholds. An overlapping restart is enough to produce a second
  writer, which made the missing fence a present hole rather than speculative future work. The
  registry row is now fenced: `Store::put_registry_snapshot` takes the revision the caller
  believes it is replacing, a mismatch refuses with `StoreError::RevisionConflict` writing
  nothing (no row change, no journal append), and the service stops rather than retrying —
  retrying a conflict is the clobber. Migration
  `engine/ratahq-store-postgres/migrations/0003_registry_snapshot_revisions.sql`; the
  compare-and-set runs inside the existing SERIALIZABLE transaction and the conflict is raised
  as a refusal so it can never enter the retry classifier. Verified 14/14 against a real
  PostgreSQL 18.6 container, including a genuinely concurrent two-writer race with exactly one
  winner, and falsified against that same real database — remove the compare-and-set and four
  tests fail, the race test among them.
  The minimal genesis path adds an exact revision-bound receipt: the staged signed disposition
  records the store revision it must be published at, the store contract assigns exactly the next
  revision, and retry/restart returns the stored original revision rather than guessing. Exact replay
  is idempotent; changed content, another attempt, partial/non-empty state, approval mismatch,
  expiration, definite failure, ambiguous unobservable outcome, and cancellation are refusal or
  restart-settlement cases exercised by focused tenancy/service tests. A safe legacy-empty snapshot
  may publish at its actual next revision; a legacy non-empty registry is permanently ineligible.
  One honest cost remains recorded in the module: if the read-back itself fails, nothing in
  process can determine whether the change landed, and only a restart settles it. Commit
  ambiguity while awaiting `COMMIT` is unchanged and documented in the adapter. Deliberately not implemented: rolling memory back to durable state on failure, because
  a command may also have touched the identity register, session authority or decision point,
  none of which are durable — a partial rollback would leave a state no restart could reproduce.
  Accuracy note (2026-08-31), recorded without advancing any row: restore additionally
  requires the singleton lifetime record, so snapshots sealed before this session and
  holding a system-created singleton tenant no longer load. Both shapes refuse on the
  substantive ground rather than on a parse error: an old-format snapshot recording LIVE
  singleton ownership refuses because current ownership without the lifetime record is a
  state no sequence of operations produces, and an old-format snapshot holding a TOMBSTONED
  singleton application refuses because no lifetime record names the tombstoned application
  of its singleton former tenant. Each refusal leaves no registry installed. Old-format
  snapshots that never held a singleton tenant still restore unchanged.
- **First deployment step:** provide the startup `LocalGenesisApproval` from independently governed
  operator configuration and rehearse genesis, lost acknowledgement, restart, and recovery against
  the deployed store. This row does not advance merely because the local mechanism exists.

## 9. Identity and access / canonical human, membership, and conflict lifecycle

- **Row:** Identity and access / canonical human, membership, and conflict lifecycle
- **State:** `documented`
- **Blocking dependency:** *External party* — the row names an "independent identity adjudicator"
  alongside the identity owner, a separation that requires a second accountable person, and the evidence
  objects record `reviewer: pending independent review`. Secondary: real deployment. The module itself is
  no longer the blocker: it is built.
- **Partial evidence already in the repo:** substantial, and no longer none. `engine/ratahq-identity`
  (79 tests) implements the canonical person, membership reservation with its cardinality invariant,
  external-account bindings, merge and erroneous-merge split with a laundering refusal, recovery, and
  compromise. Privileged commands take a minted `capability::RoleCapability`, not a caller-built
  `IdentityActor`, and public rehydration goes through `restore_sealed`. Since the owning service exists
  (`engine/ratahq-service`), the bootstrap that mints those capabilities is held by the service
  rather than by whichever caller constructed the register. What remains open is stated in that crate's
  residual-floor section: keys live in process memory, and the genesis seam appoints the first
  administrator without an in-process check.
- **First local step:** obtain the independent review the evidence object records as pending; the
  implementation work this row was waiting on is done.

## 10. Architecture / authentication and sessions

- **Row:** Architecture / authentication and sessions
- **State:** `documented`
- **Blocking dependency:** *External party* — no provider protocol is verified anywhere in the tree.
  `ratahq-authn` verifies an adapter's domain-separated ed25519 signature over an assertion; it verifies no
  OIDC token, no PKCE verifier, no `state`/`nonce` challenge and no WebAuthn attestation, so the adapter
  remains a trusted component and whoever holds its key can assert that any ceremony happened. Closing this
  needs a real verifier against a real identity provider. Secondary: real deployment. The session module
  itself is no longer the blocker: it is built.
- **Partial evidence already in the repo:** partial, and explicitly disqualified by its own author.
  `engine/ratahq-api/src/lib.rs` gates every endpoint except `GET /health` behind a single startup operator
  token, and documents it as "an **interim operator-token gate for a localhost operator tool**", "explicitly
  *not* the selected authentication stack", with "no identity, no session, no key management, no rotation,
  no audience, no expiry, and one shared secret for all callers", which "must be replaced before any
  non-local deployment". The extractor and its typed refusal are in `engine/ratahq-api/src/extract.rs` and
  `engine/ratahq-api/src/error.rs`; behavioral tests are in `engine/ratahq-api/tests/operator_shell.rs`.
  This is evidence of a documented non-selection, not of the row's contract, and it remains a live
  deviation. Separately and more substantially, `engine/ratahq-authn` (83 tests) now implements
  fact-only login, single-use epoch-bound authentication facts, session issue/verify/revocation with
  constant-time verifier comparison, epoch displacement, and recovery. `engine/ratahq-service` holds the
  session signing key and the provider route registry, so a caller can no longer supply either.
- **First local step:** build one real provider verifier (a single OIDC adapter that checks token
  signature, `nonce` and PKCE) behind the existing `ProviderRoute` seam, so the trusted-adapter
  assumption is replaced rather than documented.

## 11. Architecture / authorization and policy

- **Row:** Architecture / authorization and policy
- **State:** `documented`
- **Blocking dependency:** *External party* — the evidence object records `reviewer: pending independent
  review`, and the row's gate ("every protected action reaches current policy decision and failure denies")
  is now evaluable but has not been evaluated by anyone other than its author. Secondary: real deployment,
  and one named in-tree gap — policy administration itself is not routed through the decision pipeline
  (`RataHqService::policy_administration` hands out `&mut` access), because who may activate or retire a
  policy is a governance question the authorization card does not answer.
- **Partial evidence already in the repo:** substantial. `engine/ratahq-authz` (81 tests) implements a
  deny-by-default decision point whose `decide` is total and has no error arm, with delegation, revocation,
  a decision cache, a decision-audit event log, and sealed restore. Authority is conferred only by
  `admit`, which revalidates the permit and returns a `PermitToAct` borrowing the decision point for the
  whole effect. `engine/ratahq-service` supplies what the crate could not: the actor in every
  `DecisionRequest` is derived from a verified session, never read from the caller's request. The
  `AuthorityPolicy` / `PolicyScopeId` types in `engine/ratahq-engine/src/admission.rs` remain a different
  question (receipt admissibility) and are still not evidence for this row.
- **First local step:** decide the governance contract for policy administration, then route it through
  the same pipeline so `policy_administration` can stop handing out `&mut` access.

## 12. Architecture / ledger, graph, and projection runtime

- **Row:** Architecture / ledger, graph, and projection runtime
- **State:** `documented`
- **Blocking dependency:** *Implementation stage pending* — the ledger, graph and projection runtime module
  (`knowledge/architecture/ledger-graph-and-projection-runtime.md`, with
  `knowledge/architecture/derivation-view-and-rebuild.md` and
  `knowledge/architecture/projection-and-selective-disclosure.md`) has not been built as the runtime the row
  contracts. What exists covers deterministic single-operator state, not graph derivation, projections,
  backpressure, or partial-failure behavior. Secondary: real deployment, for the backpressure and
  partial-failure evidence.
- **Partial evidence already in the repo:** substantial for the ledger and rebuild half.
  - Append-only journal with a gapless store-assigned sequence, documented at
    `engine/ratahq-store/src/lib.rs:16–21` ("The journal is append-only with a gapless sequence"), with
    payload digests rather than payload copies.
  - Immutability enforced in the SQL schema itself:
    `engine/ratahq-store-postgres/migrations/0001_store_schema.sql` records that snapshots, manifests and
    artifacts have "no UPDATE path and no DELETE path in the adapter, and deliberately no
    `ON CONFLICT DO UPDATE`", with manifests and artifacts keyed by their own digest.
  - Adapter semantics tests in `engine/ratahq-store-postgres/tests/postgres_semantics.rs`:
    `rosters_replace_and_journal`, `immutable_records_are_idempotent_and_conflict_refused`,
    `artifacts_are_keyed_by_their_own_digest_and_conflict`, `journal_pages_by_sequence`,
    `concurrent_appends_keep_the_sequence_gapless`, `invalid_records_are_refused_before_storage`.
  - Deterministic manifest rebuild and digest verification in `engine/ratahq-engine/src/pipeline.rs`,
    exercised by `engine/ratahq-cli/tests/commands.rs`:
    `manifest_prints_the_engine_manifest_with_a_self_consistent_digest`,
    `verify_manifest_reports_the_digest_it_recomputed`, `a_tampered_manifest_digest_refuses`.
  - The "ineligible propagation/rating stays disabled" half of the gate is upheld by construction: the
    engine "ships no propagation rule" (`engine/ratahq-engine/src/lib.rs`), and
    `an_artifact_claiming_production_authority_refuses` in the CLI tests holds the production door shut.
- **First local step:** add a replay test that rebuilds derived state from the journal alone and asserts a
  digest-identical result, which converts the current per-record determinism into the row's
  "reprocessing yields one valid state" invariant.

## 13. Architecture / propagation and rating enablement

- **Row:** Architecture / propagation and rating enablement
- **State:** `documented`
- **Blocking dependency:** *Governance decision* — **the propagation rule**.
  `engine/ratahq-engine/src/lib.rs` records that the crate "ships no propagation rule — the rejected pilot
  rule `captured-anchor gain must equal 0` stands, and accepting bounded attributable insider injection is
  a written operator decision that does not live in this repository". Until that decision is made and
  recorded, there is no rule to evaluate against a baseline. The rating half is separately open
  (`knowledge/rating/rating-form-open-question.md`). Secondaries: external party (independent evaluation of
  fairness, privacy and method lineage) and real deployment (the recipient task outcomes the gate demands).
  Note the row's own Exception field already reads "Inapplicability is the default while a release offers
  neither propagation nor rating", so the honest current disposition is the documented default, not a gap.
- **Partial evidence already in the repo:** substantial, and negative in the useful sense.
  `knowledge/trust/propagation-falsification-protocol.md`, `knowledge/trust/standing-falsification-pilot-1.md`,
  `knowledge/trust/standing-anchor-observability-limit.md`,
  `knowledge/trust/standing-propagation-computation-contract.md` and
  `knowledge/trust/standing-parameter-registry.md` define the preregistered evaluation;
  `experiments/standing-propagation-oracle/` holds the quarantined offline oracle (per lib.rs it "opens no
  production door"); `gates/standing-propagation/`, `gates/standing-falsification-pilot/`,
  `gates/standing-oracle/` and `gates/standing-comparator-readiness/` hold the ledgers; and
  `engine/ratahq-engine/src/revocation.rs` supplies the revocation-stable anchor-relative score whose
  invariance lib.rs states is "measured on the experiment's fixture families, not proven as a general
  theorem".
- **First local step:** record the propagation-rule decision as a dated decision card stating whether
  bounded attributable insider injection is accepted, with the falsification protocol's baseline bound to
  that choice — the engine cannot advance until the choice exists outside code comments.

## 14. Architecture / application API and event contract

- **Row:** Architecture / application API and event contract
- **State:** `documented`
- **Blocking dependency:** *Implementation stage pending* — no public application API exists. The
  contracts in `knowledge/architecture/application-api-and-event-contract.md` and
  `knowledge/architecture/api-schema-evolution-and-retention.md`, with the protocol chosen in
  `knowledge/architecture/multi-application-integration-protocol-decision.md` and delivery security in
  `knowledge/architecture/event-delivery-security-and-control-notices.md`, describe a module that has not
  been built. Secondary: external party — the consumer/provider matrix the gate requires needs a real
  consumer class.
- **Partial evidence already in the repo:** none, and the repository says so.
  `engine/ratahq-api/src/lib.rs` states the operator shell "is **not** the public application API",
  "conforms to none of them and claims none of them", and that its bodies "will change whenever those types
  change". That explicit non-claim is worth carrying into the report as scope hygiene, but it is not
  evidence for the row.
- **First local step:** publish the versioned request/response schema for one operation with its
  idempotency key and deprecation policy, and add a conformance fixture that fails when the schema changes
  incompatibly.

## 15. Architecture / developer integration, documentation, and sandbox

- **Row:** Architecture / developer integration, documentation, and sandbox
- **State:** `documented`
- **Blocking dependency:** *Implementation stage pending* — the row depends on row 14's API and on the
  tenant registry (row 8); with no public contract there is no reference documentation, conformance fixture
  set, sandbox, or test identity to provide. Secondary: external party — the gate is about whether "a new
  application can integrate every claimed path", which needs a real integrating application to demonstrate.
- **Partial evidence already in the repo:** thin. `engine/ratahq-cli/src/lib.rs` ships usage text and
  `engine/ratahq-cli/tests/commands.rs` pins it (`help_and_no_arguments_both_print_the_usage_text`,
  `usage_errors_exit_two_and_print_the_usage_text`, plus documented exit codes 1/2/3); the crate-level
  rustdoc in each engine crate is versioned reference material. All of it documents an operator tool, not an
  integration surface, and there is no sandbox or test identity of any kind.
- **First local step:** stand up an isolated sandbox profile for the operator shell with non-production
  fixtures and a documented reset, so the sandbox obligation has an implementation to grow from.

## 16. Security and privacy / engineering

- **Row:** Security and privacy / engineering
- **State:** `documented`
- **Blocking dependency:** *External party* — the row's evidence field requires a penetration test and a
  residual-risk approval, and `knowledge/prior-art/standing-successor-v6-independent-custody-design.md`
  names among blockers no repository change can clear "A fresh isolated exact-target review by someone who
  is neither the operator nor an author of the code". Secondaries: implementation stage pending (most of
  the attack surface the threat model would cover does not exist yet) and real deployment (scans and
  trust-zone review presume a deployed environment).
- **Partial evidence already in the repo:** partial, narrowly scoped. Independent review reports exist in
  `knowledge/references/`, including `ratahq-standing-successor-v6-security-review-5a00ba1.md`,
  `ratahq-standing-successor-v3-red-team-ae3bf0c.md`, `ratahq-standing-successor-v4-integrity-review-41e1694.md`,
  and the cold-adversarial review series, with reconciliations in `knowledge/prior-art/`. These review the
  knowledge foundation and the standing-successor protocol, not a deployed platform, and none is a
  penetration test.
- **First local step:** write the threat model for the exact code that exists today — the operator shell,
  its token gate, and the postgres adapter — so an external tester has a scoped target rather than a
  conceptual architecture.

## 17. Security and privacy / cryptographic custody

- **Row:** Security and privacy / cryptographic custody
- **State:** `documented`
- **Blocking dependency:** *External party* — independent custody organizations.
  `knowledge/prior-art/standing-successor-v6-independent-custody-design.md`, under "Blockers that no
  repository change can clear", requires "A third organization willing to run custody, operate an HSM and
  hold the seed" and "A new master seed generated inside that custodian's HSM", noting that any seed that
  "has ever existed as a plaintext file on the operator's machine is disqualified", plus a recorded key
  ceremony with per-organization attestation of independence. Secondary: real deployment, for the rotation,
  break-glass and migration rehearsals.
- **Partial evidence already in the repo:** partial, for the protocol rather than the custody.
  `knowledge/operations/standing-successor-v6-external-operator-handbook.md` specifies shared cryptographic
  conventions, the approver / campaign custodian / checkpoint witness / executor roles, offline verification
  of the final audit envelope, and conformance vectors; `gates/standing-successor-v6/leaf-approval-custody.md`
  holds its ledger. No key exists under independent custody, and the handbook's own "What this protocol does
  not establish" section bounds the claim.
- **First local step:** publish the key ceremony script and the per-organization independence attestation
  template as executable checklists, so the moment a custodian is found the ceremony is reproducible rather
  than improvised.

## 18. Security and privacy / admin and control-plane access

- **Row:** Security and privacy / admin and control-plane access
- **State:** `documented`
- **Blocking dependency:** *Real deployment* — there is no control plane to inventory. Admin role
  inventory, separation of duties, just-in-time grants with expiry, access review, break-glass and
  privileged session audit all presuppose a running environment with administrators; none exists.
  Secondary: implementation stage pending, since the audit and authority modules that would record a
  privileged session (rows 11 and 21) are unbuilt.
- **Partial evidence already in the repo:** none — and the one relevant artifact runs against the row.
  The single shared startup operator token in `engine/ratahq-api/src/lib.rs` is standing, unreviewed,
  non-rotating and identical for all callers, which is the precise condition the gate forbids ("No
  standing/unreviewed privilege can bypass person, tenant, release or audit controls"). The crate documents
  this and requires replacement before non-local deployment; recording it here as a known deviation is
  honest, recording it as partial evidence would not be.
- **First local step:** replace the single process token with per-operator credentials carrying an expiry
  and an issuance record, which turns an anonymous shared secret into a reviewable grant.

## 19. Data governance / residency and lifecycle

- **Row:** Data governance / residency and lifecycle
- **State:** `documented`
- **Blocking dependency:** *Real deployment* — the gate requires that "Every data/derivative/backup has
  lawful governed lifecycle and deletion propagation", and there are no regions, vendors, backups, or
  subprocessors to route, reconcile, or delete across. Secondaries: external party (qualified counsel, whom
  the card names as deciding jurisdiction-specific duties) and implementation stage pending (no data
  inventory or erasure path is implemented).
- **Partial evidence already in the repo:** none. `knowledge/operations/data-governance-residency-and-lifecycle.md`
  states plainly that it "provides no claim that a production inventory currently exists". The repository's
  only stored data is engine fixtures.
- **First local step:** produce the dataset and material-field inventory for the engine's existing store
  schema — roster, snapshot, manifest, artifact, journal — with steward, classification, retention trigger
  and erasure behavior per table, since that is the one real dataset available to govern.

## 20. Data / import and export

- **Row:** Data / import and export
- **State:** `documented`
- **Blocking dependency:** *Implementation stage pending* — no import or export journey exists. The row's
  evidence field requires schema/provenance validation, malware and content limits, authorization,
  reconciliation, and secure delivery of exports; none of these paths has been built against
  `knowledge/operations/data-governance-residency-and-lifecycle.md` or the API contract. Secondary:
  governance decision, since the row's Exception field states "Applicability must be decided per
  format/journey" and no format has been proposed.
- **Partial evidence already in the repo:** none. The CLI's JSON stdin/stdout handling
  (`engine/ratahq-cli/tests/commands.rs`: `a_dash_reads_that_input_from_stdin`,
  `json_that_is_not_the_expected_engine_type_exits_three`) is typed input validation for an operator tool,
  not an import journey with provenance, authorization, or reconciliation, and should not be presented as
  one.
- **First local step:** record the per-format applicability disposition — currently "no import or export
  journey is offered" — with its owner and re-review trigger, which the checklist treats as explicit
  evidence rather than omission.

## 21. Data / audit accountability

- **Row:** Data / audit accountability
- **State:** `documented`
- **Blocking dependency:** *Implementation stage pending* — the audit module of
  `knowledge/operations/audit-evidence-and-accountability.md` has not been built. The row requires events
  tied to actor and policy versions with privacy, access, retention, time and export tests; the existing
  journal records engine events with no actor, no policy version, and no access control. Secondary: real
  deployment, since retention and investigation-access evidence presume an operating system.
- **Partial evidence already in the repo:** substantial for the tamper-evidence half.
  `engine/ratahq-store/src/lib.rs` defines a gapless append-only journal in which events carry payload
  digests, never payload copies, and the store assigns the sequence; `engine/ratahq-store/src/memory.rs` and
  `engine/ratahq-store-postgres/src/lib.rs` implement it; `engine/ratahq-store-postgres/migrations/0001_store_schema.sql`
  removes the UPDATE and DELETE paths for immutable records; `engine/ratahq-store-postgres/tests/postgres_semantics.rs`
  proves gaplessness under concurrent appends and idempotent-or-conflict behavior on re-put; and
  `GET /journal?after=&limit=` in `engine/ratahq-api/src/lib.rs` makes it queryable and bounded. What is
  missing is the accountability half: actor identity, policy version, access control, and retention.
- **First local step:** add an actor and policy-version field to the journal event type and refuse to
  append an event that lacks either, which is the smallest change that converts an integrity log into an
  accountability log.

## 22. Reliability and observability / service and dependencies

- **Row:** Reliability and observability / service and dependencies
- **State:** `documented`
- **Blocking dependency:** *Real deployment* — the gate demands that "Exact journey meets budgets with
  valid denominators", and SLI/SLO measurement with valid denominators can only come from production
  observation of real traffic. `knowledge/operations/reliability-observability-and-capacity.md` sets the
  contract; nothing is deployed to measure. Secondary: implementation stage pending — there are no
  journeys yet whose budgets would be defined.
- **Partial evidence already in the repo:** none. No telemetry, SLI definition, alert rule, or measurement
  window exists.
- **First local step:** define SLIs and their denominators for the two operations the operator shell
  actually serves (manifest construction and attribution), so the measurement contract precedes the
  infrastructure rather than following it.

## 23. Reliability / observability and notification delivery

- **Row:** Reliability / observability and notification delivery
- **State:** `documented`
- **Blocking dependency:** *Real deployment* — delivery, acknowledgement, failure and expiry probes require
  a running delivery channel and real recipients; the gate's consequence ("Missing notices become
  stale-unconfirmed and consequential access suspends") is only observable in operation. Secondary:
  implementation stage pending — the projection lifecycle and delivery module
  (`knowledge/trust/projection-lifecycle-delivery.md`, with
  `knowledge/architecture/event-delivery-security-and-control-notices.md`) is unbuilt.
- **Partial evidence already in the repo:** none. There is no notification path, no telemetry pipeline, and
  no stale-unconfirmed state machine in code.
- **First local step:** implement the stale-unconfirmed state transition as a pure state machine with tests,
  independent of any transport, so the safety behavior exists before a channel does.

## 24. Reliability / API and webhook health

- **Row:** Reliability / API and webhook health
- **State:** `documented`
- **Blocking dependency:** *Real deployment* — per-version SLIs, synthetic probes, dead-letter and
  consumer-lag evidence all require a deployed API with real consumers. Secondary: implementation stage
  pending, since row 14's public API and its webhook surface do not exist; the row's own Exception field
  contemplates this ("Applicability decision required if no webhooks").
- **Partial evidence already in the repo:** none. The operator shell has no versioning, no events, no
  webhooks, and no retry or dead-letter path.
- **First local step:** record the owner-approved applicability disposition for the no-webhook state with
  its expiry and re-review trigger, since an undecided applicability blocks release on its own.

## 25. Reliability / quota, rate-limit, and overload

- **Row:** Reliability / quota, rate-limit, and overload
- **State:** `documented`
- **Blocking dependency:** *Real deployment* — burst, load and soak evidence and the "lost-domain capacity"
  measurement require infrastructure that does not exist, and the gate's cross-tenant starvation property
  cannot be observed with no tenants. Secondary: implementation stage pending — quotas are owned by the
  unbuilt tenant registry (row 8).
- **Partial evidence already in the repo:** none. There is no quota, rate limit, admission control, or load
  shedding anywhere in the engine workspace. The engine does carry a `BudgetClass` /
  `AdmissionBudgetClass` vocabulary (`engine/ratahq-engine/src/domain.rs`,
  `engine/ratahq-engine/src/admission.rs`), but those bound evidence attribution, not request capacity, and
  conflating the two would misread the row.
- **First local step:** add a bounded concurrency limit to the operator shell that returns an explicit
  unavailable rather than queueing without limit, which establishes the safe-shedding behavior at the
  smallest scale.

## 26. Reliability / cost guardrails

- **Row:** Reliability / cost guardrails
- **State:** `documented`
- **Blocking dependency:** *Real deployment* — unit cost, budgets, forecasts and anomaly alerts require a
  billed environment with observed spend. Nothing runs anywhere that costs anything.
- **Partial evidence already in the repo:** none.
- **First local step:** measure and record the deterministic per-operation compute cost of manifest
  construction and attribution on fixture families, which gives a unit-cost basis that does not depend on a
  provider.

## 27. Delivery and change / deployment and configuration

- **Row:** Delivery and change / deployment and configuration
- **State:** `documented`
- **Blocking dependency:** *Real deployment* — the gate requires that "Exact artifact passes each
  progressive stage and guardrail", and there are no stages: the repository contains no CI configuration
  (no `.github/` or equivalent), no environment definitions, and no canary or rollback target. Secondary:
  implementation stage pending, per `knowledge/operations/deployment-configuration-and-change.md`.
- **Partial evidence already in the repo:** none for the row's contract. `scripts/test_all_gates.sh` and
  the `scripts/check_*.py` family form a locally runnable gate suite, but they check documents and code
  invariants rather than promoting an immutable artifact through stages, and nothing invokes them
  automatically.
- **First local step:** add a CI configuration that runs `scripts/test_all_gates.sh` and the engine test
  suite on every change, which creates the first repeatable stage an artifact must pass.

## 28. Delivery / migrations and compatibility

- **Row:** Delivery / migrations and compatibility
- **State:** `documented`
- **Blocking dependency:** *Implementation stage pending* — there is one initial schema and no second
  version, so no compatibility matrix, dry run, canary, or reconciliation exists to evidence. Secondary:
  real deployment, for the restore and forward-fix rehearsal the row requires.
- **Partial evidence already in the repo:** partial, and small.
  `engine/ratahq-store-postgres/migrations/0001_store_schema.sql` is a real, reviewed, first-party SQL
  artifact — the header states the schema "is read here, not inferred from Rust structs" and that the file
  "embeds no database, schema, role, or grant of its own" — and
  `engine/ratahq-store-postgres/tests/postgres_semantics.rs` exercises it against a real database via a
  per-run unique schema (`unique_schema_name`). One migration is not old/new coexistence evidence.
- **First local step:** write the migration-runner harness and a no-op `0002` migration with an
  old/new coexistence test, so the compatibility obligation has machinery before it has pressure.

## 29. Delivery / software supply chain

- **Row:** Delivery / software supply chain
- **State:** `documented`
- **Blocking dependency:** *Implementation stage pending* — no build or release pipeline exists: there is
  no CI configuration in the repository, no isolated build, no SBOM generation, no signing, and no
  promotion path, so the gate ("Deployed digest independently verifies against current policy") has no
  digest to verify. Scheduling this pipeline is a program decision. Secondary: real deployment, for the
  attestation and promotion environment described in
  `knowledge/operations/software-supply-chain-and-delivery.md`.
- **Partial evidence already in the repo:** partial, at the source and materials layer.
  Git history provides reviewed-source lineage (99 commits on `main`, each a scoped change with its gate
  ledger updated); `engine/Cargo.lock` pins the exact resolved versions of 203 packages;
  `engine/Cargo.toml` defines the workspace; and the dependency selections are researched and dated in
  `knowledge/references/rust-api-event-ecosystem-snapshot-2026-08-28.md`,
  `knowledge/references/rust-authentication-crypto-ecosystem-snapshot-2026-08-28.md`,
  `knowledge/references/rust-runtime-ecosystem-snapshot-2026-08-28.md` and
  `knowledge/references/persistence-rust-ecosystem-snapshot-2026-08-27.md`. Provenance, SBOM, signing,
  scans and attestations are all absent.
- **First local step:** generate an SPDX SBOM from `engine/Cargo.lock` and commit it alongside a
  reproducible-build check, which turns a pinned dependency set into a verifiable materials list.

## 30. Delivery / clean-environment developer setup

- **Row:** Delivery / clean-environment developer setup
- **State:** advancing to `implemented` — see evidence dir. (Handled by another agent; no disposition
  drafted here.)

## 31. Verification / layered test evidence

- **Row:** Verification / layered test evidence
- **State:** advancing to `implemented` — see evidence dir. (Handled by another agent; no disposition
  drafted here.)

## 32. Verification / adversarial, performance, migration, restore

- **Row:** Verification / adversarial, performance, migration, restore
- **State:** `documented`
- **Blocking dependency:** *Real deployment* — three of the row's four legs (load/soak/failover, migration
  under real data, clean restore against a declared RPO/RTO) require infrastructure that does not exist,
  and the gate is explicitly "Worst material invariant and declared RPO/RTO/capacity pass" with no RPO/RTO
  declared. Secondary: external party — the row names an "Independent assurance owner", a separation from
  the authors that the repository cannot supply itself.
- **Partial evidence already in the repo:** partial, on the adversarial leg only.
  `engine/ratahq-cli/tests/commands.rs` carries real negative controls —
  `refusals_exit_one_and_match_the_engine_error_display_exactly`, `a_tampered_manifest_digest_refuses`,
  `an_artifact_claiming_production_authority_refuses`, `revoking_the_last_anchor_refuses` — and
  `engine/ratahq-store-postgres/tests/postgres_semantics.rs` includes
  `invalid_records_are_refused_before_storage`. Adversarial review documents exist in
  `knowledge/references/` (`ratahq-standing-successor-v3-red-team-ae3bf0c.md` and the cold-adversarial
  review series). There is no performance, failover, or restore evidence of any kind.
- **First local step:** declare provisional RPO/RTO targets for the engine's store and write the timed
  clean-restore procedure against a local postgres instance, so the restore leg has a measurable target.

## 33. Operations and support / ownership, runbooks, on-call

- **Row:** Operations and support / ownership, runbooks, on-call
- **State:** `documented`
- **Blocking dependency:** *External party* — the row requires an owner and deputy, a staffed rota, paging
  and access, and scenario drills. These are people and commitments, not artifacts; the gate ("Staffed path
  reaches correct safe state within SLO") cannot be met by a single-operator repository. Secondary: real
  deployment, since there is no service to be on call for.
- **Partial evidence already in the repo:** partial, and scoped to one protocol.
  `knowledge/operations/standing-successor-v6-external-operator-handbook.md` is a genuine operational
  runbook — per-role procedures for approver, campaign custodian, checkpoint witness and executor, an
  end-to-end campaign sequence, offline envelope verification, and conformance vectors — but it covers the
  v6 custody campaign, names no rota, and presupposes organizations that
  `knowledge/prior-art/standing-successor-v6-independent-custody-design.md` records as not yet found.
- **First local step:** write the first service runbook for the operator shell — start, health check, token
  rotation, journal inspection, safe shutdown — so an owner has something to be accountable to.

## 34. Operations and support / user, tenant, and status support

- **Row:** Operations and support / user, tenant, and status support
- **State:** `documented`
- **Blocking dependency:** *External party* — real tenants, users and recipients to support, plus staffed
  intake. The gate ("Each actor reaches correct owner without excess disclosure") requires distinct actor
  classes that do not exist in a single-operator system. Secondary: implementation stage pending, since
  role-based intake depends on the identity and tenant modules (rows 8 and 9).
- **Partial evidence already in the repo:** none. There is no intake channel, escalation path, status page,
  or notice mechanism.
- **First local step:** define the actor classes and their maximum disclosure per class as a written intake
  matrix, since the disclosure boundary is decidable now and the staffing is not.

## 35. Operations and support / abuse and incident response

- **Row:** Operations and support / abuse and incident response
- **State:** `documented`
- **Blocking dependency:** *Real deployment* — the gate is an exercise: "Representative incident is
  contained and affected people can receive remedy". Containment, forensics and breach notice all require a
  running system with real users and real data. Secondary: external party — breach notification obligations
  and the remedy route reach counsel and affected people outside the repository.
- **Partial evidence already in the repo:** partial, on the threat-modelling side.
  `knowledge/rating/attack-model.md` enumerates the abuse classes the system must resist, and
  `knowledge/operations/propagation-observability-and-attack-monitoring.md` sets the monitoring contract —
  notably the only card referenced by this checklist whose `mechanism_maturity` is `candidate` rather than
  `conceptually_selected`, so its own mechanism is still under evaluation. Neither is incident evidence.
- **First local step:** run a tabletop exercise against the one real asset that exists — a compromised
  operator token with journal access — and record containment, evidence preservation and remedy steps as
  the first incident playbook.

## 36. Operations and support / maintenance and access review

- **Row:** Operations and support / maintenance and access review
- **State:** `documented`
- **Blocking dependency:** *Real deployment* — patch, rotation, capacity and evidence schedules and access
  recertification presuppose deployed systems, credentials in use, and people holding privilege. Secondary:
  implementation stage pending, since the access records that recertification would review (rows 11 and 18)
  do not exist.
- **Partial evidence already in the repo:** thin. `engine/Cargo.lock` gives an exact pinned dependency set
  (203 packages) that a patch schedule could be defined against, and the dated ecosystem snapshots in
  `knowledge/references/` establish when each selection was last reviewed. There is no schedule, no
  rotation record, and no access recertification.
- **First local step:** add a dependency-advisory check over `engine/Cargo.lock` to the local gate suite
  and record its cadence, which creates the first maintenance obligation with a real deadline.

## 37. Compliance and accessibility / privacy, contracts, records

- **Row:** Compliance and accessibility / privacy, contracts, records
- **State:** `documented`
- **Blocking dependency:** *External party* — the row's owner field is itself "Compliance owner with
  qualified counsel", and `knowledge/operations/data-governance-residency-and-lifecycle.md` states that
  "Qualified counsel decides jurisdiction-specific duties". No counsel has assessed any jurisdiction.
  Secondaries: real deployment (contracts, subprocessors and transfer mechanisms presume operation) and
  external party again for accessibility testing with disabled users.
- **Partial evidence already in the repo:** none. `knowledge/operations/compliance-accessibility-and-assurance.md`
  states the obligations; there is no jurisdiction analysis, role determination, privacy-rights test,
  accessibility result, contract, or subprocessor record.
- **First local step:** produce the jurisdiction and controller/processor role analysis for the single
  intended first deployment jurisdiction, so counsel is engaged against a bounded question rather than an
  open one.

## 38. Continuity / backup, restore, and regional failure

- **Row:** Continuity / backup, restore, and regional failure
- **State:** `documented`
- **Blocking dependency:** *Real deployment* — a business impact analysis, backup inventory, timed clean
  restore, and regional failure rehearsal all require deployed infrastructure and a declared region
  topology. `knowledge/operations/disaster-recovery-and-continuity.md` sets RPO/RTO and rehearsal
  obligations against nothing currently running.
- **Partial evidence already in the repo:** none. The postgres adapter
  (`engine/ratahq-store-postgres/src/lib.rs`) has no backup, replication, or restore path, and no RPO or RTO
  has been declared anywhere in the repository.
- **First local step:** perform and time a `pg_dump`/restore cycle of the store schema on fixture data and
  record the observed recovery point and time, giving the first real datapoint against which an RPO/RTO can
  be declared honestly.

## 39. Continuity / dependency and provider exit

- **Row:** Continuity / dependency and provider exit
- **State:** `documented`
- **Blocking dependency:** *Real deployment* — there are no provider relationships to exit: no cloud
  account, no managed database, no identity provider, no delivery system. The gate ("Exit fits continuity
  window without orphan authority/data") and the row's re-review triggers (contract, price, API, location)
  all reference commitments that have not been made. Secondary: implementation stage pending, since the
  exit path would be built alongside the modules that adopt each provider.
- **Partial evidence already in the repo:** partial, at the code-dependency layer only.
  `engine/Cargo.lock` is a complete, exact inventory of 203 resolved package dependencies, and the
  replaceability of the persistence provider is structurally real: `engine/ratahq-store/src/lib.rs` defines
  the `Store` trait with two independent implementations
  (`engine/ratahq-store/src/memory.rs` and `engine/ratahq-store-postgres/src/lib.rs`), which is a
  demonstrated seam rather than an asserted one. No external service dependency is inventoried, because
  none is used.
- **First local step:** record the applicability disposition that no critical external or provider
  dependency currently exists — with owner, evidence, expiry and re-review trigger — which the row's own
  Exception field requires and which an undecided applicability would otherwise block release on.

## 40. Retirement / capability and system exit

- **Row:** Retirement / capability and system exit
- **State:** `documented`
- **Blocking dependency:** *Real deployment* — nothing is live, so there is no traffic to verify absent, no
  credential or job to shut down, no deprecation notice to issue, and no vendor obligation to close. The
  gate ("No live path, orphan state, unmet remedy, retention or vendor obligation remains") is vacuously
  unevaluable rather than satisfied. Secondary: implementation stage pending, since the data-disposition
  path of `knowledge/passport/retention-erasure-and-exit.md` is unbuilt.
- **Partial evidence already in the repo:** partial, and genuinely relevant.
  `engine/ratahq-engine/src/revocation.rs` implements `revoke_anchor` such that, per
  `engine/ratahq-engine/src/lib.rs`, "the revoked world is digest-identical to one that never designated
  it", plus `verify_residue_free` which audits artifacts for residue; exercised by
  `engine/ratahq-cli/tests/commands.rs` (`revoke_prints_the_snapshot_with_only_the_designation_removed`,
  `residue_reports_a_group_that_survives_nowhere`, `revoking_the_last_anchor_refuses`). This is a working
  no-orphan-state mechanism for one designation class — not for a capability or system exit. Note the
  recorded limitation: absolute scores are not comparable across revocation events.
- **First local step:** generalize `verify_residue_free` into a store-level residue audit that walks the
  journal for references to a retired object class, which is the reusable core of the row's no-orphan-state
  gate.

---

## Verification

All 40 checklist rows appear exactly once, in checklist order (matrix rows at
`knowledge/operations/production-readiness-checklist.md` lines 41–80). Sections 30 and 31 are stubs by
instruction; the remaining 38 carry a full five-field disposition. Every file, test name, and quoted line
cited above was verified to exist in the worktree before being written here.
