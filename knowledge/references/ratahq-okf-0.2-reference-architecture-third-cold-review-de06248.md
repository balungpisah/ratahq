# RataHQ OKF 0.2 reference-architecture third cold adversarial review

## Executive verdict

The two load-bearing defects from the renewed review are conceptually repaired. The root-release/genesis model now has one deployment-scoped record owner, separated semantic approval/custody/activation/operation roles, a bounded pre-`RequestContext` transition context, a one-use exact genesis cut, atomic visibility, irreversible handoff, root invalidation, rollback refusal, and quarantined restore. The derivation model now has an acyclic four-phase chain in which selection rules are sealed before candidate observation, realized eligibility is recorded afterward, execution is separately authorized before graph/output work, and the run record follows execution.

No unresolved Blocker or Major was found. Two bounded local defects remain. The immutable-review checker still ignores several Markdown/HTML forms that can carry an unledgered `RA-` finding and does not require one non-contradictory final-verdict declaration. Separately, the prose disagrees on whether a root epoch transition invalidates sessions, while the session fact does not explicitly bind a root issuance/revalidation epoch. Neither changes the selected architecture or requires a cross-card authority redesign, but both should be repaired before relying on the final automated evidence gate or choosing session-transition mechanics.

Baseline commit: `de0624890078575a28219bfa054b4ccfa01780cd`

Finding counts: **0 Blocker, 0 Major, 2 Minor, 3 Note**.

Unresolved Major IDs: none

Final verdict: **Ready for technology-selection planning with bounded nonblocking research/validation gates**

## Baseline and evidence integrity

- Repository: `/Users/laptopdp/Developer/sabrang/ratahq`.
- Required baseline: `de0624890078575a28219bfa054b4ccfa01780cd`.
- Opening `git rev-parse HEAD`: `de0624890078575a28219bfa054b4ccfa01780cd`.
- Opening `git status --short`: empty.
- Review mode: independent cold semantic review of the committed baseline. No repository file was created, edited, staged, or committed.
- Read scope: `PLAN.md`, `GATES.md`, all five reference-architecture leaves, all fourteen architecture/research/scenario cards inventoried by `scripts/check_reference_architecture.py`, the complete system and thirteen-module maps, linked tenant/application, identity, authentication, authorization, governance, assurance, information-flow, projection, explanation, Common, API/runtime, lifecycle, consistency, recipient, and operations contracts needed to test consistency, both rejected reports and reconciliations, both architecture checkers, mutation suites, and the research synthesis.
- Read-only deterministic suites all passed: `python3 scripts/check_reference_architecture.py knowledge --check all`; `bash scripts/test_reference_architecture_checks.sh`; `python3 scripts/test_reference_architecture_review_checks.py`; `bash scripts/test_reference_architecture.sh`; `python3 scripts/okf_lint.py knowledge --check-index-coverage`; and `git diff --check`.
- The suites reported fourteen of fourteen cards, thirteen complete module contracts, complete state/privacy/research/scenario shapes, sixteen passing review-parser tests, complete index coverage, and `ALL_REFERENCE_ARCHITECTURE_GATES_OK`. Their explicit human-review disclaimer remains controlling; textual presence was not treated as semantic proof.
- The repository's historical 46-paper screen was not recreated. The surviving six finalist records and disclosed read notes remain the inspectable research boundary.

## Prior-finding audit

| Prior finding | Third-review disposition | Evidence and residual result |
| --- | --- | --- |
| `RA-MAJ-01` — circular ordinary authorization/IFC bootstrap | Repaired | `control-metadata-bootstrap-and-recovery.md:18-20,82-105,107-152` defines owner-labeled, fixed-purpose, exact, non-enumerating preliminary reads and bootstrap audit; `:123-138` gives an acyclic sequence; `:154-170` gives quarantined recovery and an `EnforcementSnapshot`. Ordinary product access remains separately authorized and flow-checked. |
| `RA-MAJ-02` — no owner for recipient-assurance evidence/lifecycle | Repaired | `recipient-assurance-evidence-and-lifecycle.md:18-31,33-54,56-77` separates the requirement, evidence/lifecycle record, proposition decision, and receipt observation; the state inventory, module catalog, projection, dependency, invalidation, and restore contracts bind exact revisions and watermarks. |
| `RA-MIN-01` — Ready evidence could retain unresolved Majors | Repaired | `check_reference_architecture_review.py:57-79,81-168,175-185` now requires zero Major count, an empty stable-ID unresolved set, evidence/report heading equality, and count reconciliation. A narrower remaining syntax/verdict gap is reported as `RA-MIN-07`. |
| `RA-MIN-02` — one manifest mixed pre-run and post-run facts | Repaired and deepened | `derivation-view-and-rebuild.md:25-72` separates the first authorization/result pair and the second authorization/result pair. Replay, rebuild, projection, and lifecycle invalidation carry the same phase identities. |
| `RA-MIN-03` — Audit module name/scope drift | Repaired | `system-context-and-module-map.md:64-70`, `module-interface-catalog.md:165-173`, and `authoritative-state-and-lifecycle.md:39-43` use `Audit and accountability`; health, release, incident, and continuity source state stays with explicit operations owners. |
| `RA-MIN-04` — missing threat families | Repaired structurally | AR-29 through AR-36 cover the first repair families; AR-37 and AR-38 cover root/genesis and phase ordering. Exact IDs and fields are checked. Behavioral evidence correctly remains open. |
| `RA-MIN-05` — unreproducible broad search | Repaired by narrowing | `reference-architecture-research.md:18-26,52-62` says the raw query/candidate ledger is absent, the number 46 is historical accounting, and only six exact finalist records/read notes are inspectable. |
| `RA-MAJ-03` — root lifecycle/genesis had no owned mutation ceremony | Repaired | The root/genesis attack matrix below found one coherent owner and lifecycle with no product-data module or persistent bypass. |
| `RA-MAJ-04` — pre-run specification depended circularly on realized eligibility | Repaired | The four-phase audit below found no protected selection before selection authorization and no later artifact able to authorize an earlier phase. |
| `RA-MIN-06` — malformed ATX Major heading escaped review evidence | Partially repaired; successor local defect found | The checker rejects the six supplied ATX mutations, including wrong depth and punctuation. It still accepts Setext/HTML forms and contradictory verdict declarations; see `RA-MIN-07`. |
| Prior Notes | Retained | Assurance ownership, Audit/accountability scope, identity/tenancy, north star, technology neutrality, and open runtime/field gates remain non-findings. |

## New findings

### Blocker

No Blocker findings.

### Major

No Major findings.

### Minor

#### RA-MIN-07 — Review evidence still ignores non-ATX RA headings and contradictory verdict declarations

**Citations:** `scripts/check_reference_architecture_review.py:26-39,133-185`; `scripts/test_reference_architecture_review_checks.py:19-174`; `gates/reference-architecture/leaf-integration-review.md:25-28`; `GATES.md:223-226`.

**Counterexample / failure trace:** Starting from the unit suite's valid zero-finding report/evidence, each of the following was tested directly against `validate_review_semantics(...)`: a Setext heading `RA-MAJ-99 — hidden major` followed by hyphens; an HTML `<h4>RA-MAJ-99 — hidden major</h4>` heading; a seven-hash RA-like heading; an added final declaration `Final verdict: **Not ready for technology-selection planning**`; and `Unresolved Major IDs: no`. Every mutant returned an empty error list. The checker scans only one- through six-hash ATX headings and merely searches for the Ready verdict anywhere. Its message calls the count/unresolved forms canonical, but the regex deliberately accepts multiple spellings and does not bind one final verdict declaration.

**Violated invariant:** The preserved report's complete finding set, severity totals, unresolved-Major declaration, and final verdict must reconcile exactly with machine evidence; malformed or alternative heading syntax must fail closed rather than disappear.

**Consequence:** G43/I5 can print a verified Ready result for a report that carries an unledgered Major in another real Markdown/HTML heading form or separately declares a contradictory final verdict. This does not weaken the reviewed architecture itself, but it makes the final automation less authoritative than its gate wording.

**Smallest coherent repair:** Parse Markdown headings with a real parser or conservatively reject every heading-form/HTML-heading `RA-(BLK|MAJ|MIN|NOTE)` token not present as one canonical level-four ATX heading. Require exactly one canonical final-verdict line equal to evidence and exactly the literal line `Unresolved Major IDs: none`. Add Setext, HTML heading, seven-hash text, duplicate/contradictory verdict, and nonliteral unresolved-declaration tests while preserving a valid zero- or nonzero-finding pass case.

#### RA-MIN-08 — Root-transition effects on established sessions are contradictory and under-bound

**Citations:** `knowledge/architecture/control-metadata-bootstrap-and-recovery.md:57-61,140-146,172-178`; `knowledge/architecture/authorization-and-policy-enforcement.md:74-84`; `knowledge/architecture/authentication-session-and-recovery.md:41-55,75-86`; `knowledge/trust/architecture-stress-scenarios.md:524-536`.

**Counterexample / failure trace:** Session S is issued under root epoch 8 and records application/tenant, method/assurance, policy epoch, and credential/session epoch, but no root issuance or revalidation epoch. Epoch 9 changes accepted authentication-route or assurance semantics. The root contract explicitly invalidates control permits/caches and `EnforcementSnapshot` objects, while the authorization contract additionally invalidates cached ordinary decisions; neither explicitly revokes, revalidates, or rebinds established sessions. AR-37's observable outcome says rotation invalidates old control results **and sessions** within declared bounds, and the root production-evidence list demands session invalidation. A current bootstrap authentication check might safely reevaluate S under epoch 9, but the interface does not require a root-bound session fact or state whether compatibility preserves S, step-up is required, or the session family is revoked.

**Violated invariant:** A root transition must have one exact, testable effect on every authorization input and cache/session surface; a pre-transition authentication fact cannot silently survive a semantic change that invalidates its basis.

**Consequence:** Technology candidates can implement three materially different behaviors—unconditional session revocation, compatibility-based revalidation, or unchanged acceptance—while each cites part of the current text. A stale session cannot bypass current ordinary authorization, but it can create inconsistent challenge, logout, incident, and recovery behavior and make AR-37's required observation untestable.

**Smallest coherent repair:** Add root issuance/revalidation identity to the bounded authentication/session fact or a referenced compatibility decision. For every activation, withdrawal, fence, expiry, and handoff, state whether sessions are revoked, challenged, or revalidated; bind the result to the current root epoch and set a measured propagation bound. Reconcile AR-37's unconditional wording with that rule and add a rotation fixture that changes authentication semantics. This is a bounded session/root lifecycle clarification, not a new authority or module.

## Root and genesis attack matrix

| Attack surface | Traced contract | Result |
| --- | --- | --- |
| Singular active root truth | `control-metadata-bootstrap-and-recovery.md:22-39` assigns the deployment namespace and transition record to Authority/policy; external carriers are proposals only | Pass |
| Approval versus ownership versus operation | Root Release Authority, Authority-module record ownership, Root Custodians, Activation Verifiers, transition operator, ordinary administrator, reviewer, and product authority are expressly non-inheriting (`:24-26,41-61`; `constitutional-governance.md:45-60`) | Pass |
| First transition before `RequestContext` | `RootTransitionContext` has exact deployment/predecessor/epoch, approval/quorum, custody/verifier, operator mandate, attempt, time/environment, and bootstrap-audit facts with no product selector (`control-metadata-bootstrap-and-recovery.md:41-55`) | Pass |
| Epoch-one proposal and quorum | Expected-empty namespace, exact predecessor absence, monotonic epoch, independently attested artifact/environment, and one compare-and-set attempt are fixed (`:37,51-57,69-76`) | Pass |
| Nominated operator and capability | The proof creates an attempt-bound authentication fact, not a session; `GenesisCapability` lists exact writes and no read/list/effect (`:63-80`; `authentication-session-and-recovery.md:22-27`) | Pass |
| Exact first control cut | One management tenant/application, authentication route, minimum deny policy, owner/base labels, and audit acceptance only (`control-metadata-bootstrap-and-recovery.md:65-78`) | Pass |
| Atomic visibility | Staged owner records stay quarantined; one root-owned pointer advances only after all owner receipts and audit acceptances; lost response resolves by attempt identity (`:74-78`) | Pass |
| Crash, retry, concurrency | Same-attempt resume is idempotent, conflicting attempts lose, partial state cannot appear empty or serve, and genesis cannot be restarted with changed semantics (`:71-80`) | Pass |
| Handoff and tombstone | Ordinary management authentication precedes explicit irreversible handoff; the proof/capability is revoked and a non-reusable tombstone prevents reopen/restore repeat (`:77-80`) | Pass |
| Rotation/withdrawal/fence | Exact predecessor/epoch, compare-and-set activation, normal withdrawal, narrower emergency fence, invalidation, no old-root fallback, and higher-epoch semantic rollback are explicit (`:53-61`) | Pass except the bounded session ambiguity in `RA-MIN-08` |
| Verifier/custodian loss | Threshold never falls; only a predeclared recovery quorum or properly approved higher epoch can restore liveness (`:61`) | Pass |
| Restore | Root chain, current withdrawal/fence state, genesis handoff/tombstone, owners, lifecycle, labels, assurance and later negative state are reconciled before `EnforcementSnapshot` and scope reopening (`:154-170`) | Pass |
| Forbidden hidden authority | No external active truth, fourteenth product-data module, permanent superuser, reusable initializer, direct-storage write, or root/genesis product-evidence access is permitted (`:26,39,65-80,181-187`) | Pass |

The apparent self-initialization problem is resolved without pretending the candidate file is already active truth: the independently approved epoch-one carrier may initialize only the fixed root-transition/bootstrap-audit append path it names, and activation makes the Authority-owned transition visible through one point. The ceremony is a deliberately narrow pre-ordinary mutation domain, not an ordinary permit.

## Four-phase derivation audit

| Phase | Owner and seal | Permitted protected activity | Change/failure behavior | Result |
| --- | --- | --- | --- | --- |
| 1. `EligibilitySelectionSpecification` / `SelectionAuthorization` | Graph eligibility and derivation owns the immutable record but only seals exact Authority/IFC decisions (`derivation-view-and-rebuild.md:23-35`; `module-interface-catalog.md:115-123`) | Control/public artifact metadata only; no substantive candidate membership, graph, or output observation | Pins source/invalidation and assurance cuts, procedure, fields/budgets, semantics, selector, audit and Common/development precommitment; missing lineage refuses before read | Pass |
| 2. `EligibilitySnapshotRecord` | Same logical owner executes only the sealed specification (`derivation-view-and-rebuild.md:37-46`) | Exact authorized candidate reads; ordinary authorization, IFC and audit are revalidated before first and each material read/effect | Records eligible, materially inspected excluded, gaps, digest, actual revisions/watermarks and a usable or terminal non-usable disposition without outward exclusion leakage | Pass |
| 3. `DerivationSpecification` / `RunAuthorization` | Same owner seals a new immutable record referencing exactly one usable snapshot (`:48-60`) | May read the immutable snapshot and exact method/control metadata; cannot redo selection or observe graph/output | Fixes method/code, parameters, ordering, environment, randomness, uncertainty, schema and publication boundary; material change returns stale/unavailable | Pass |
| 4. `DerivationRunRecord` / `ResultManifest` | Same owner records the immutable post-execution result (`:62-72`) | Executes only the frozen snapshot/specification and records actual reads/effects | Carries result/digest, processed watermarks, gaps/cancellation/partial status, equivalence and publication disposition; cannot repair earlier phases | Pass |

Additional attacks passed:

- `sealSelection` cannot manufacture authority and cannot inspect candidate membership. Candidate-universe and discovery **procedure**, rather than realized membership, is fixed pre-observation.
- Common/development lineage begins before candidate generation and is sealed into Phase 1 (`common-independence-and-design-lineage.md:37-57`); final membership or a clean runtime cannot backfill it.
- Excluded/gap dependency lineage is protected internal state and dependency-index input; outward results cannot reveal existence (`derivation-view-and-rebuild.md:39-46,103-107`).
- Source, policy, grant, assurance, lifecycle, label, lineage, artifact or invalidation change can make a phase non-usable; queued work and caches do not retain an old positive decision (`recipient-assurance-evidence-and-lifecycle.md:69-77`; `derivation-view-and-rebuild.md:117-125`).
- Cancellation before/during selection seals an unused/cancelled authorization or non-usable snapshot; cancellation during execution prevents publication and seals the run disposition (`consistency-and-failure-model.md:109-118`).
- Replay selection, replay derivation, current rebuild, restore, and re-evaluation have distinct inputs and claims (`derivation-view-and-rebuild.md:153-167`). Erasure or artifact loss may make replay unavailable without immortal payloads.
- Publication occurs only after the run record is sealed and current source/selection/assurance/invalidation conditions still match; otherwise the generation remains quarantined (`:127-143`).
- Incremental maintenance has no independent truth claim and is compared with a complete new four-phase rebuild across membership, dependencies, four outputs, uncertainty, explanations, disclosure, lifecycle, and refusal (`:145-151`).
- Restored phase artifacts stay quarantined historical material. A later artifact, projection, audit digest, cache or result cannot act as earlier authority or resurrect erased/withdrawn state (`:153-171`).

## Module and plane ownership audit

All thirteen numbered catalog modules have one small interface, owned state, substantial hidden complexity, forbidden decisions, typed outcomes, a consistency promise, and an interface-level test surface. No logical seam requires a microservice or language boundary.

| Module | Singular state/decision boundary | Result |
| --- | --- | --- |
| Tenant/application registry | Tenant/application identity, cardinality, lifecycle and configuration; registration grants no evidence/community/recipient authority | Coherent |
| Identity context/binding | `SubjectId`, exact external bindings, uniqueness, controllers and identity lifecycle; no personhood inference | Coherent |
| Authentication/session/recovery | Ceremony, credential/session epochs and bounded authentication facts; no authorization | Coherent with `RA-MIN-08` clarification |
| Authority/policy/grants | Policies, grants, requirements, proposition decisions and root/genesis transition records; constituted actors retain semantic rights | Coherent |
| Recipient assurance evidence/lifecycle | Recipient/processor evidence, review, breach/repair and watermarks; no requirement or permit authority | Coherent |
| Information-flow/disclosure enforcement | Label schemas/instances, flow decisions and effect bindings; no policy or truth authority | Coherent |
| Evidence/lifecycle ledger | Claim/provenance/lifecycle source state and watermarks; no graph/output conclusion | Coherent |
| Graph eligibility/derivation | Four immutable phase records and rebuildable graph/results; no source truth or self-authorization | Coherent |
| Passport projection/disclosure | Minimized package and delivery lifecycle; no eligibility, assurance evidence or compliance truth | Coherent |
| Contextual explanation | Rebuildable faithful explanation artifacts; no target decision or broader authority | Coherent |
| Application API/event delivery | Transport operations, subscriptions, compatibility and delivery state; no domain bypass | Coherent |
| Search/read model | Disposable authorization-partitioned indexes; no identity/source conflict or discovery authority | Coherent |
| Audit/accountability | Minimized audit acceptance, integrity/gaps and case views; operational health/release/incident/continuity state remains elsewhere | Coherent |

The five planes preserve one legal direction: Authority constrains source commands and derived work; authoritative owners supply exact facts; the derivation plane produces typed views; projection minimizes and delivers; accountability witnesses decisions/effects. The forbidden reverse flows reject inference-to-source, delivery-to-authority, authentication-to-permit, copied-state-to-source, policy-to-foreign-state, protected-input leakage, Common-to-consequential selection, and audit-to-product use (`authority-state-and-computation-planes.md:65-89`). No singular-owner or decision-right conflict was found.

## Identity, tenancy, and application plurality

- One `SubjectId` names one RataHQ identity context, not one human. Multiple deliberately unlinked contexts remain legitimate and non-suspicious (`identity-context-and-external-account-binding.md:15-18,34-44`).
- One context may have many external-principal bindings; one active exact issuer/tagged-scope/subject/version key resolves to at most one context. Provider-public, pairwise-sector, tenant, and application namespaces are not collapsed (`:21-44`).
- Every application has one canonical non-null administrative tenant, including a singleton tenant. That tenant is distinct from provider subject scope and is carried into policy, uniqueness, cache, events, audit, migration, backup and restore (`:28-30`; `tenant-and-application-registry.md:15-35,74-78`).
- Applications receive scoped opaque subject handles. Canonical IDs, other application handles, link counts and other-tenant existence are not exposed.
- Registry/authentication/identity bootstrap uses exact non-enumerating lookups and fixed response/timing/cache budgets. Ordinary search, pagination, logs, metrics, support, exports, backups and migration retain the same tenant/application and hidden-link constraints.
- OAuth/OIDC/passkeys and future adapters establish bounded control facts only. Binding, personhood, evidence admission, graph use, disclosure and governance remain separate.

No one-human-one-ID assumption, tenantless application fallback, cross-application identity enumeration, or external-principal cardinality contradiction was found.

## Recipient assurance audit

The conceptual split is coherent end to end:

1. the Authority owner versions the consequence/domain-to-minimum **Assurance requirement**;
2. Recipient assurance evidence/lifecycle owns the authoritative recipient/processor record, sources, independent review, scope, lifecycle and watermarks;
3. Authority records one proposition-specific **Recipient assurance decision** against exact current revisions/watermarks; and
4. Projection owns only the package/delivery **receipt** observation.

Material/high recipients cannot be sole reviewer, resolve their own dispute, clear their breach, lift their suspension, or approve their current state (`recipient-assurance-evidence-and-lifecycle.md:24-31,45-54`). Processor substitution, evidence expiry, reviewer withdrawal, breach, repair, revocation, retirement and restore advance invalidation and reauthorization. A decision, receipt, audit event, cached permit, package or run record cannot restore assurance state. No assurance laundering or duplicate writer was found.

## Privacy, disclosure, explanation, and human boundary

- Ordinary authorization and information-flow control are independent necessary decisions. Owner base labels solve bootstrap recursion; policy/incident rules may only tighten them.
- Secrecy and integrity cover content, metadata, existence, relationships, counts, errors, timing, stores, processes, queues, caches, logs, metrics, exports, support, backups, tests and downstream processors.
- Declassification and endorsement are separate constituted transformations; authentication, provenance, signature, credential/proof validity, read access, redaction or aggregation establishes neither authority nor truth.
- Protected-input noninterference covers value, band, confidence, eligibility, availability, comparison membership, explanation, error, timing, refresh and downstream action. The Restricted process can emit only its own procedural result.
- Claims, assurance records/decisions, projection packages, verifier presentations, receipts, Notices and explanations retain distinct meanings. Predicate probing, verifier substitution, replay, stale status, downgrade, offline use and correlation are bounded or refused.
- Explanation is tied to exact target and four-phase lineage, preserves uncertainty and provenance, refuses unsafe causal/counterfactual claims, tests comprehension, and cannot sanitize a defective hidden-input result.
- Technical enforcement ends at intelligible human receipt. Current access, notices, recipient duties, sanctions, audit and remedy address residual risk without claiming remote deletion, exactly-once external effect or human forgetting.

No dossier, public people-search surface, universal reputation, fused score, job-market core, or credential/graph/audit truth backslide was found. Common remains subject-presented, named-viewer, non-enumerable and `limited-reversible`; material/high derivations remain Common-independent at runtime and during design selection.

## Scenario coverage and textual-gate audit

AR-01 through AR-38 each contain Setup, Attack/failure, Required invariant, Observable outcome, Forbidden shortcut and Evidence gate. AR-37 materially mirrors the root/genesis contract: empty start, role separation, exact cut, interruption/concurrency, rotation/withdrawal, verifier loss, rollback, cache/session effects, restore and handoff disappearance. AR-38 materially mirrors the four-phase contract and attacks compute-then-sign, mutable/post-hoc artifacts, Common-correlated selection, phase invalidation, replay, rebuild, erasure and publication.

The checker proves stable IDs, section-field presence and a threat vocabulary, not scenario truth, ordering, runtime traces or adequacy. Its field matcher can be satisfied textually and its threat anchors are global. That is acceptable because the suite, checker output, PLAN, gates and decision program all explicitly say immutable review and later model/thin-slice evidence are required. G41's evidence also says presence remains conceptual rather than behavioral proof. No semantic readiness claim was inflated from the 38/38 count.

## Research evidence audit

The six surviving exact finalists remain: CamFlow `1506.04391v3`, Graphsurge `2004.05297v2`, MeritRank `2207.09950v2`, selective-disclosure credentials `2401.08196v1`, contextualized XAI `2206.10847v3`, and Solidago `2211.01179v3`. Four records are labeled full-text and two abstract-only. The research card does not use abstract-only records for unavailable quantitative detail.

Source-supported statements, RataHQ synthesis and untested intuition are separated. Papers support bounded mechanisms and design vocabulary only; none is said to prove RataHQ, authority legitimacy, privacy, production fitness, field utility or attack resistance. The raw query/candidate ledger is absent, so the 46 count is explicitly historical and non-reproducible. No paper laundering or completeness claim was found.

The load-bearing empirical question remains open: whether any authorized portable community prior beats no-propagation and direct-evidence-only baselines enough to justify privacy, exclusion, manipulation, operational and recipient risks. Propagation and rating correctly remain disabled.

## Deterministic tooling audit

The architecture checker accurately enforces its declared structural scope: fourteen cards and status fields; thirteen module sections and seven fields; selected anchors; exact finalist IDs; exact AR-01 through AR-38 IDs; and a short forbidden-language list. Mutations reject missing cards/module fields, missing root/assurance/selection anchors, graph/incremental/credential truth claims, missing finalist, missing scenario fields, and missing early/late IDs.

The immutable-review checker materially improved after both rejected reports: it binds tracked report bytes, SHA, line count, baseline ancestry, evidence fields, stable IDs, severity totals, exact ATX headings, count declaration, an empty unresolved list, and allowed Ready verdict. Sixteen supplied tests pass, including a valid report. `RA-MIN-07` is a bounded remaining fail-open outside those fixtures; structural passing output should not close I5/G43 until it is repaired or explicitly accepted with human byte-level review.

## Non-findings and retained gates

#### RA-NOTE-09 — Root/genesis and four-phase repairs close both prior Majors

The renewed architecture now answers the exact owner, authority, phase, failure, restore and non-substitution questions that caused `RA-MAJ-03` and `RA-MAJ-04`. No alternate active root, hidden product-data module, post-hoc selection authority, or later-to-earlier phase path survived the attack traces.

#### RA-NOTE-10 — Technology neutrality and stage semantics remain honest

The architecture selects responsibilities, authority, state, phase order, outcomes, privacy, failure and evidence obligations—not a language, service topology, database, graph engine, queue, cloud, blockchain, credential suite, policy engine or cryptographic mechanism. Logical modules may be co-located. Readiness here admits technology-selection planning only; it does not authorize implementation, migration, production, propagation, rating or consequential use.

#### RA-NOTE-11 — Runtime, institutional, and field evidence remains correctly open

Root custody/atomicity, phase noninterference, rebuild equivalence, tenant isolation, assurance propagation, explanation comprehension, recipient compliance, security/privacy resistance, legal sufficiency, performance, operability and real cold-start utility all require later model, thin-slice, implementation, independent validation and production evidence. Correct deferral of those proofs is not a conceptual Major.

## Planning-entry conditions and bounded repair set

Technology-selection planning may begin against this conceptual baseline, subject to these nonblocking conditions:

1. repair `RA-MIN-07` before using the checker to close the immutable evidence gate; preserve this report byte-for-byte first and add the missing parser tests;
2. reconcile `RA-MIN-08` before selecting session/authentication invalidation mechanisms, then test root rotation across compatible and incompatible session semantics;
3. keep root/genesis, four-phase selection/derivation, assurance, tenant/identity isolation, IFC/noninterference, rebuild equivalence, restore, explanation, human-disclosure and recipient-remedy obligations as hard technology-candidate constraints rather than weighted preferences;
4. use the decision program's no-change candidate, representative workload, reversibility budget, expiry and hard-invariant rejection; and
5. keep propagation, rating and consequential product use disabled until their separate empirical and governance gates pass.

No repair requires reopening the north star, changing the thirteen-module/five-plane architecture, adding a language/service, or selecting implementation technology.

## Final repository-state verification

- Closing `git rev-parse HEAD`: `de0624890078575a28219bfa054b4ccfa01780cd`.
- Closing `git status --short`: empty.
- Closing branch state remained the same committed baseline.
- No repository file was modified, staged, or committed during review.

Exact verdict: **Ready for technology-selection planning with bounded nonblocking research/validation gates**
