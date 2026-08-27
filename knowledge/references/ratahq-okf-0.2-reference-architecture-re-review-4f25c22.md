# RataHQ OKF 0.2 reference-architecture renewed cold adversarial review

## Executive verdict

**Not ready for technology-selection planning**

The repaired baseline is materially stronger than `ec2d3a794d35417aff71ad34f9fbd399637e0db5`. The ordinary control-read recursion is now resolved by a narrow fixed-purpose bootstrap; recipient-assurance requirement, evidence/lifecycle, proposition decision, and receipt have distinct owners; the pre-run and post-run derivation records are separated; Audit and accountability is canonical; the scenario set has 36 stable entries; and the broad arXiv search claim is honestly narrowed.

Two new load-bearing gaps nevertheless remain. First, the independently verified `RootControlBundle` has activation, expiry, predecessor, withdrawal, and approval state but no named authoritative record owner or mutation interface, while the fixed bootstrap cannot mutate and every ordinary command requires an already-existing application/tenant context. A genuinely empty deployment therefore cannot create its first management application, tenant, operator authentication context, or rotate/withdraw the root without an undocumented privileged path. Second, the supposedly pre-run derivation specification must contain the exact Eligibility snapshot identity/digest and eligible object IDs, even though that snapshot is itself created by protected eligibility computation; the rebuild sequence also says it seals the specification before reconstructing eligibility. Implementers must either select inputs before the precommitment or create/change the specification after seeing the selection.

The architecture remains conceptually repairable and its north star does not need reopening, but both gaps affect cross-card authority and sequencing. Technology-selection planning should remain closed until they are repaired and independently re-reviewed.

Baseline commit: `4f25c22c3ba73307e07abef96fe11fbd701fbf27`

Finding counts: **0 Blocker, 2 Major, 1 Minor, 5 Note**.

Unresolved Major IDs: `RA-MAJ-03`, `RA-MAJ-04`

## Baseline and evidence integrity

- Repository: `/Users/laptopdp/Developer/sabrang/ratahq`
- Required immutable baseline: `4f25c22c3ba73307e07abef96fe11fbd701fbf27`
- Opening `git rev-parse HEAD`: `4f25c22c3ba73307e07abef96fe11fbd701fbf27`
- Opening `git status --porcelain=v1 -uall`: empty.
- Review mode: independent cold semantic review of committed content. No file was created, edited, staged, or committed inside the repository.
- Read scope: `PLAN.md`, `GATES.md`, all five reference-architecture leaves, the complete 14-card inventory used by `scripts/check_reference_architecture.py`, the system context and 13-module map, relevant identity/tenant/authorization/trust/disclosure/operations cards, the rejected `ec2d3a7` report, its reconciliation, the architecture and immutable-review checkers and mutation tests, and the research synthesis.
- The six exact finalist arXiv version pages were independently opened to confirm title, author, version, and abstract-level mechanism identity. This was not a recreation of the historical 46-candidate screen and supplies no new claim of search completeness.
- Deterministic suites rerun read-only: `python3 scripts/check_reference_architecture.py knowledge --check all`, `bash scripts/test_reference_architecture_checks.sh`, `python3 scripts/test_reference_architecture_review_checks.py`, and `bash scripts/test_reference_architecture.sh`. All passed. Their structural-only disclaimer remains controlling.

## Previous-finding disposition audit

The reconciliation was treated as a hypothesis. Each earlier item was retraced through owners, dependency identities, invalidation, restore, and observable behavior.

| Previous item | Renewed disposition | Traced evidence and residual status |
| --- | --- | --- |
| `RA-MAJ-01` — ordinary authorization/IFC bootstrap recursion | Substantially repaired for steady-state requests and cold restore; not sufficient for system genesis/root lifecycle | The fixed seven-purpose `ControlAccessContext`, owner-assigned base labels, non-enumerating budgets, bootstrap audit, ten-step sequence, and quarantined restore remove the original ordinary-read recursion (`control-metadata-bootstrap-and-recovery.md:18-20,37-43,62-107,109-125`; `information-flow-and-disclosure-enforcement.md:35-39`). A new, narrower but load-bearing initialization/root-mutation gap is reported as `RA-MAJ-03`; it is not a restatement of the original product-read recursion. |
| `RA-MAJ-02` — no owner for recipient-assurance evidence/lifecycle | Repaired | The four objects now have distinct owners (`recipient-assurance-evidence-and-lifecycle.md:18-31`), the aggregate owns processor/evidence/assessment/lifecycle revisions and watermarks (`:45-54`), and changes bind invalidation, queued/cached work, restore, and effect-time reauthorization (`:69-77`; `derivation-view-and-rebuild.md:29-35,82-84`; `projection-and-selective-disclosure.md:42-54,102-106`). No receipt/evidence laundering path was found. |
| `RA-MIN-01` — Ready evidence could declare unresolved Majors | Core repair accepted; a distinct parser gap remains | The checker now requires zero majors, an empty unresolved list, stable evidence objects, report-heading equality, and count reconciliation (`check_reference_architecture_review.py:42-170`). A malformed additional Major heading can still evade the heading parser; this bounded new defect is `RA-MIN-06`. |
| `RA-MIN-02` — pre-run/post-run manifest conflation | The phase split itself is repaired; a new earlier-stage circularity remains | Specification versus run record is now explicit across derive, replay, rebuild, projection, and older runtime cards (`derivation-view-and-rebuild.md:25-49,130-142`; `ledger-graph-and-projection-runtime.md:40`). The exact Eligibility snapshot is still required inside the already-sealed pre-run specification even though it must first be computed; see `RA-MAJ-04`. |
| `RA-MIN-03` — Audit module name/scope drift | Repaired | `Audit and accountability` is canonical in the system map, catalog, and authoritative inventory (`system-context-and-module-map.md:64-68`; `module-interface-catalog.md:161-169`; `authoritative-state-and-lifecycle.md:37,41`). Runtime health, release, incident truth, and continuity remain with named operations owners outside the product module. |
| `RA-MIN-04` — missing load-bearing threat scenarios | Structurally repaired; two new scenario obligations follow current Majors | The suite now has exact AR-01 through AR-36 and adds bootstrap, restore, assurance, audit degradation, cancellation, capacity, adapter, and migration attacks. It still lacks empty-system/root-rotation and eligibility-selection precommitment scenarios because those gaps were newly discovered here. |
| `RA-MIN-05` — non-reproducible broad arXiv search | Repaired by honest narrowing | The card explicitly says the raw ledger/query/run manifest is absent, 46 is historical accounting, and only six exact finalist records/read notes are inspectable (`reference-architecture-research.md:18-26,52-62`). No completeness claim survives. |
| `RA-NOTE-01` — checks are structural | Retained | Every aggregate runner still says immutable human review is required; the passing suites were not used as semantic proof. |
| `RA-NOTE-02` — north star/anti-dossier boundary survives | Retained | Common remains restricted and subject-presented; the four outputs do not fuse; universal ranking and whole-person truth are rejected; propagation/rating remain disabled. |
| `RA-NOTE-03` — technology neutrality is real | Retained | No language, database, graph store, queue, cloud, blockchain, proof suite, or deployment topology is selected. The unresolved findings are semantic sequencing/ownership defects, not requests for a specific stack. |

## New findings

### Blocker

No Blocker findings.

### Major

#### RA-MAJ-03 — Root-control lifecycle and first control-state creation have no owned mutation ceremony

**Citations:** `knowledge/architecture/control-metadata-bootstrap-and-recovery.md:22-35,45-60,62-76,78-93,103-107,127-141`; `knowledge/architecture/module-interface-catalog.md:22-26,41-49,61-69`; `knowledge/architecture/system-context-and-module-map.md:70-80`; `knowledge/architecture/tenant-and-application-registry.md:15-31,46-58`; `knowledge/architecture/authorization-and-policy-enforcement.md:30-36,38-58`; `knowledge/architecture/architecture-principles.md:22,26-29`.

**Counterexample / failure trace:** Start a genuinely new RataHQ environment with the documented independently held `RootControlBundle` but no registry rows, tenant, application, platform-management credential, session, or policy aggregate. The root explicitly contains no tenant membership, reusable product credential, general operator entitlement, or ordinary permit. The preliminary contract permits only seven fixed read/reconcile purposes, and every `control-permit` forbids mutation. The registry's mutation interface requires `ApplicationCommand, RequestContext`; the shared `RequestContext` always includes a canonical non-null `ApplicationId` and `TenantId`. Authentication establishment requires an `ApplicationContext`. The bootstrap can resolve only an application that already exists. Therefore no documented path can authenticate the first accountable operator and create the first tenant/application/policy state.

The same ownership gap appears after genesis. The root bundle has predecessor, activation, expiry, independent approvals, emergency withdrawal, owner identities, purpose vocabulary, field/cardinality budgets, base-label schema, and freshness rules. Those are authoritative control semantics, yet the catalog says bootstrap is not a fourteenth state-owning module and assigns no existing module ownership or mutation seam for root publication, activation, rotation, withdrawal, rollback adjudication, or custody-state reconciliation. “At least two authorities verify” identifies a verification condition, not the semantic decision right, record owner, or transition interface. An implementation must invent an initializer/root publisher outside the catalog, give an existing module an undocumented exception, or make the first management application/root immutable forever.

**Violated invariant:** Every authoritative state and lifecycle transition has one owner and one mutation interface; every mutation is attributable, tenant/application-scoped when ordinary operation begins, auditable, rollback-resistant, and unable to become a generic privileged bypass. The bootstrap seam must not hide a fourteenth state-owning module.

**Consequence:** Technology candidates cannot be compared against one fixed startup and root-rotation contract. One team may embed a permanent superuser or database seed; another may place root state in policy, deployment configuration, key custody, or the registry; another may allow an unsigned local initializer. Those choices change authority, tenant isolation, rollback behavior, restore, and compromise blast radius rather than merely implementing the same architecture.

**Smallest coherent repair:** Define a technology-neutral **root release and genesis ceremony**. Name separately (a) the constituted authority that approves root semantics, (b) the singular authoritative artifact owner/namespace and versioned transition record, and (c) operational custody/activation verifiers. State whether this owner is an existing Authority/policy module with an externally held release artifact or a deliberately external constitutional root, and map it without inventing a product-data module. Define one bounded initial ceremony that creates the first system-management tenant/application, accountable operator authentication route, minimum policy set, owner/base-label records, bootstrap-audit acceptance, and handoff point after which all changes use ordinary module commands. Define root proposal, quorum approval, activation, predecessor/epoch monotonicity, withdrawal, emergency fencing, cache invalidation, restore, and rollback refusal. The ceremony must be non-repeatable or explicitly versioned, non-enumerating, incapable of product evidence access, and unable to persist as a general bypass. Add empty-install, interrupted-genesis, concurrent-root, rollback, verifier-loss, and first-application scenarios.

#### RA-MAJ-04 — The pre-run specification circularly depends on an Eligibility snapshot produced by protected computation

**Citations:** `knowledge/architecture/derivation-view-and-rebuild.md:21-38,51-55,80-90,104-120,130-142`; `knowledge/architecture/module-interface-catalog.md:111-119,182-184`; `knowledge/architecture/authority-state-and-computation-planes.md:42-48,88-100`; `knowledge/architecture/ledger-graph-and-projection-runtime.md:36-45`; `knowledge/architecture/information-flow-and-disclosure-enforcement.md:77-89`.

**Counterexample / failure trace:** A recipient-relative derivation is authorized for one proposition and source cut. The card says the immutable `Derivation specification/Run authorization` is sealed before **any protected computation**, and that it contains the exact immutable Eligibility snapshot identity/digest plus every eligible object/dependency ID and version. But the Eligibility snapshot is itself a proposition-specific policy-evaluated selection created only after purpose, recipient, assurance, lifecycle, information-flow, semantic-path, retention, and Common restrictions are applied to protected source objects. Its identity, digest, and membership cannot be known before that selection runs.

The full-rebuild sequence makes the contradiction observable: step 1 seals the specification before computation; step 3 then reconstructs canonical dependencies and the dependency index, and step 4 builds eligibility snapshots. Yet the already-sealed specification was required to name that exact snapshot and membership. If an implementation computes eligibility first, substantive protected selection occurred outside the promised pre-run object. If it fills or reseals the specification afterward, the “immutable pre-run” commitment is post hoc. If it omits the realized membership, the documented exact-input contract is false. A malicious or merely adaptive selector can inspect candidate evidence or Common-correlated material before deciding which snapshot to bless, while the final specification still appears perfectly precommitted.

**Violated invariant:** Authorization, source/invalidation cut, selection rules, method, and randomness must be fixed before their corresponding protected computation; Common-independent selection lineage must not be reconstructed after candidate observation; full rebuild and replay must consume acyclic, immutable phase artifacts.

**Consequence:** Implementations can disagree about which object authorizes eligibility selection, when protected evidence is first read, whether input membership is precommitted or observed, and what deterministic rebuild compares. This weakens Common independence, hidden-input noninterference, reproducibility, audit causality, and the guarantee that a post-hoc result bundle cannot masquerade as pre-run authorization.

**Smallest coherent repair:** Split selection and execution explicitly. One coherent option is: (1) seal an immutable `EligibilitySelectionSpecification/SelectionAuthorization` containing proposition, authority, source/invalidation cut, policy/assurance/flow/semantic rules, exclusions, Common lineage, and deterministic selection procedure before any source selection; (2) execute it to produce an immutable `EligibilitySnapshotRecord` containing realized object/dependency IDs, gaps, digest, and observed revisions; (3) seal the existing `DerivationSpecification/RunAuthorization` referencing that snapshot plus method/configuration/randomness before graph/output execution; and (4) emit the linked `DerivationRunRecord/ResultManifest`. An alternative may use different names but must preserve the same acyclic phase commitments and state clearly which interface owns each artifact, which phase may read protected inputs, which dependency invalidates it, and what replay/rebuild consume. Propagate the repair through the module catalog, plane journey, authoritative inventory, projection lineage, Common-independence contract, scenario suite, and deterministic checks.

### Minor

#### RA-MIN-06 — The review checker still accepts an extra malformed Major heading outside the evidence ledger

**Citations:** `scripts/check_reference_architecture_review.py:26-33,75-170`; `scripts/test_reference_architecture_review_checks.py:19-64,67-147`; `gates/reference-architecture/leaf-integration-review.md:25-28`; `GATES.md:223-226`.

**Counterexample / failure trace:** Starting from the unit test's valid evidence/report, append `#### RA-MAJ-99 - Hidden unresolved major` using an ASCII hyphen rather than the required em dash. `validate_review_semantics(...)` returns an empty error list. The heading regex collects only already-conforming `#### RA-(...)-NN — title` headings, so a severity-like heading that violates the exact format is invisible to report/evidence equality and numeric totals. The test suite checks duplicate and changed conforming headings but not extra malformed RA severity headings.

**Violated invariant:** The preserved report's exact findings and severities must reconcile to machine evidence, and malformed finding headings must fail closed rather than disappear.

**Consequence:** A contradictory report can be machine-verified even after the earlier unresolved-major fix. This does not change the architecture semantics, but it weakens G43/I5 evidence integrity.

**Smallest coherent repair:** Parse all level-four headings beginning with `RA-` or all severity-like `RA-(BLK|MAJ|MIN|NOTE)` tokens in heading position, reject any that do not match the canonical em-dash form, and require the canonical heading set to equal the evidence set. Add negative cases for ASCII hyphen, wrong heading depth, missing title, unknown severity spelling, duplicate ID with altered punctuation, and a Major-like heading outside the evidence ledger.

## Module and plane ownership matrix

### Thirteen-module audit

| Module | Source owner / state class | Decision right versus record ownership | Interface/failure assessment | Result |
| --- | --- | --- | --- | --- |
| Tenant and application registry | Authoritative tenant/application, credentials by reference, lifecycle | Operator/governance approval remains external to storage | Deep mutation/resolve seam; exact tenant cardinality and typed failure | Coherent after initialization; genesis dependency participates in `RA-MAJ-03` |
| Identity context and binding | Authoritative `SubjectId`, exact binding, uniqueness, controller/lifecycle | Subject/controller/adjudicator acts are recorded, not manufactured | Deep resolution/transition seam; plurality, conflicts, restore, non-enumeration explicit | Coherent |
| Authentication, session, recovery | Authoritative ceremony/session/epoch facts | Proof fact is not authorization/personhood | Deep provider-adapter seam; typed challenge/outage/revocation | Coherent after an application context exists; first-context dependency reinforces `RA-MAJ-03` |
| Authority, policy, and grants | Authoritative policy/grant/requirement/decision records | Constituency, grantor, subject, reviewer, and policy authorities remain semantic actors | Complete typed decision, precedence, freshness, cache, revocation | Coherent for ordinary operation |
| Recipient assurance evidence and lifecycle | Authoritative recipient/processor evidence, assessment, lifecycle, watermarks | Reviewer mandate and independence remain external decision rights | Deep CAS lifecycle with typed adverse/control states and non-enumerating reads | Coherent; previous missing owner repaired |
| Information-flow and disclosure enforcement | Label schema/instances, flow decisions, effect bindings | Declassification/endorsement authority remains separately constituted | Deep flow/effect seam, complete-path noninterference and failure closure | Coherent for ordinary/bootstrap-mediated operation |
| Evidence and lifecycle ledger | Authoritative claims/provenance/lifecycle/idempotency/watermarks | Claimant/source/subject rights remain distinct from storage | Deep command/source-view seam, causal lifecycle and erasure | Coherent |
| Graph eligibility and derivation | Specifications/run records authoritative about process; graph/results derived | Interpreter/method authority remains separately constituted | Deep typed derive/rebuild seam, but selection phase is cyclic | `RA-MAJ-04` |
| Passport projection and disclosure | Derived packages plus authoritative delivery observations | Disclosure right/recipient decision remains elsewhere | Deep package/lifecycle seam; current assurance/effect binding | Coherent |
| Contextual explanation | Rebuildable explanation artifacts/evaluation evidence | Cannot decide target, truth, authorization, or favorability | Deep trace/uncertainty/comprehension/refusal seam | Coherent |
| Application API/event delivery | Protocol operation/subscription/delivery state | Delegates semantics to owners | Deep transport compatibility/idempotency/partial outcome seam | Coherent |
| Search and read model | Disposable indexes/watermarks/invalidation | No person discovery or source-conflict authority | Deep authorized query/rebuild seam; counts/pagination filtered | Coherent |
| Audit and accountability | Minimized audit acceptance/integrity/gaps/case views | Review/remedy decisions remain with constituted bodies | Deep record/review seam; typed degraded/failure states | Coherent; operations source state correctly excluded |

### Five-plane audit

| Plane | Intended responsibility | Cross-plane result |
| --- | --- | --- |
| Authority | Constitute exact ordinary decisions and proposition-specific assurance decisions | Ordinary flow is coherent; root artifact approval/transition ownership remains outside the plane map (`RA-MAJ-03`). |
| Authoritative state | Singular registry, identity, policy/grant, assurance, and evidence owners | Product-state ownership is singular. Root-control semantics are authoritative but unmapped. |
| Derivation | Eligibility, graph, four outputs, specifications, runs, invalidation, rebuild | Authoritative/derived direction is sound; selection/specification ordering is not (`RA-MAJ-04`). |
| Projection and disclosure | Minimize, explain, package, deliver, refresh/restrict/delete | Assurance and source lineage stay references; four outputs remain distinct. |
| Accountability | Bounded evidence of attempts, decisions, effects, gaps, reviews/remedies | Canonical product module aligns with external operations owners and cannot become source truth. |

No accidental fourteenth **product-data** module was found. The bootstrap is correctly described as a cross-module read/enforcement seam. The unresolved issue is that its root release is itself authoritative control state while no product or explicitly external owner/transition seam is named.

## Bootstrap attack matrix

| Attack surface | Required property | Renewed result |
| --- | --- | --- |
| Root authority and custody | Separated approval, integrity, monotonic epoch, expiry, withdrawal, no stale fallback | Verification requirements are strong; semantic owner/mutation lifecycle is missing (`RA-MAJ-03`). |
| First deployment and first application | No permanent superuser; attributable bounded creation of first control state | No documented path (`RA-MAJ-03`). |
| Owner-assigned base labels | Owner writes conservative root-schema label; later rules only tighten | Coherent and acyclic for existing records. |
| Fixed purposes | Exhaustive seven-purpose vocabulary; no caller free text | Coherent; additions require root revision. |
| Exact resources and budgets | One digest/object, bounded fields/rows/bytes/attempts; no list/prefix/fuzzy/reverse | Coherent. |
| Tenant/application propagation | Canonical non-null pair binds every later key once resolved | Coherent for an existing application; no invented pre-resolution tenant. |
| Subjectless transitions | Only exact application/authentication or intrinsically resource-scoped paths; handle retained once known | Coherent. |
| Non-enumeration | Public shape, retry, latency, cache, counts, candidate and failure step hidden | Coherent as a conceptual contract; later differential evidence remains mandatory. |
| Cache/freshness/invalidation | Exact keys, min lifetime, owner/root/policy/incident epochs, no last-positive fallback | Coherent. |
| Bootstrap audit and degraded mode | Fixed minimized schema; acceptance before influence; bounded durable local path | Coherent for attempts. Root-owned acceptance path still depends on the unresolved root lifecycle. |
| Product-data exclusion | No evidence, graph, derivation, projection, explanation, search, product-audit content or mutation | Explicit and consistent. |
| Effect binding | Ordinary authorization plus flow decision, audit and revision revalidation before effect | Coherent. |
| Cold restore | Quarantine, independently verified root, owner-first restore, later lifecycle reconciliation, immutable enforcement snapshot, scope-by-scope reopen | Coherent for a previously initialized system with surviving root evidence. Missing current evidence fails closed. |
| Root rotation/withdrawal | One owner, proposal/approval/activation/fencing/rollback transition and cache invalidation | Verification conditions exist, but no transition owner/interface exists (`RA-MAJ-03`). |

The steady-state bootstrap repairs the original recursion without granting product authority. The open defect is lifecycle/write bootstrap, not a return to broad product reads.

## Assurance attack matrix

| Attack | Required separation or reaction | Renewed result |
| --- | --- | --- |
| Requirement laundering | Policy owns minimum package, not current evidence | Pass. |
| Evidence/assessment ownership | One module owns recipient/processor sources, reviewer authority/independence, assessment, scope, revision | Pass. |
| Proposition decision | Authority compares exact requirement to exact current revisions/watermarks for one proposition | Pass. |
| Receipt laundering | Projection receipt observes delivery only | Pass. |
| Self-approval | Recipient cannot solely approve, resolve, repair, or restore material/high state | Pass. |
| Processor add/remove/substitution | Atomic material transition, new revision, immediate invalidation watermark | Pass conceptually; runtime atomicity/propagation remains a later evidence gate. |
| Dispute/breach/suspension/repair | Explicit interim states, independent resolution and verified repair | Pass. |
| Expiry/revocation/retirement | No stale current snapshot, queued/cached positives invalidate | Pass. |
| Dependency index | Decisions, specifications, runs, packages, explanations, subscriptions, caches/search/notices bind revisions/watermarks | Pass. |
| Restore/non-resurrection | Reconstruct from authoritative lifecycle; old decisions/packages/receipts/audit cannot restore | Pass. |

No recipient-assurance Major or duplicate writer was found. Evidence that organizations actually satisfy and maintain these controls remains correctly deferred to implementation and production validation.

## Derivation and rebuild audit

| Property | Renewed result |
| --- | --- |
| Pre-run versus post-run identity | Clear immutable `DerivationSpecification/RunAuthorization` versus linked `DerivationRunRecord/ResultManifest`; post-run record cannot authorize execution. |
| Eligibility selection phase | Circular: pre-run object requires a snapshot produced only by protected selection (`RA-MAJ-04`). |
| Derive | Fixed snapshot/method execution and typed safe refusal are coherent once an acyclic snapshot/specification pair exists. |
| Replay | Historical run + exact linked specification + retained source/artifacts; explicitly no current-eligibility claim. Pass. |
| Rebuild | Correctly current and distinct from replay, but its step order contradicts specification membership (`RA-MAJ-04`). |
| Publication | Isolated generation, linked run record, current watermark recheck, atomic pointer, quarantine on change. Pass. |
| Incremental equivalence | Optional optimization, atomic checkpoint, source plus invalidation coverage, complete oracle comparisons. Pass. |
| Common independence | Runtime and development lineage are preserved, but precommitment can be weakened at the unmodeled eligibility-selection stage until `RA-MAJ-04` is repaired. |
| Erasure/artifact loss | Replay can become `unavailable-artifact`; no immortal payload or derived restoration. Pass. |
| Unknown commit/cancellation | Exact idempotency, operation status, causal compensation, no client-disconnect rollback, no partial publication. Pass. |
| Backpressure/protected capacity | Bounded queues, authenticated rights work, finite reserved capacity, stale/unavailable transition before unsafe use. Pass conceptually. |
| Restore/non-resurrection | Owner-first reconciliation, derived quarantine, deterministic rebuild, no older-positive choice. Pass. |

## Identity and tenancy audit

- `SubjectId` consistently means one RataHQ identity context, not one biological or legal human (`identity-context-and-external-account-binding.md:15-18`). Multiple deliberately unlinked contexts are legitimate and cannot be treated as suspicion.
- One context can bind many external principals; one active exact `ExternalPrincipalRef` resolves to at most one context in its exact issuer/tagged-scope/subject/version namespace (`:21-44`). Binding reservation is atomic and restored uniqueness cannot come from caches/search/graph.
- Every application has exactly one canonical non-null tenant, including a registry-created singleton tenant. Administrative tenancy is not confused with provider subject scope (`tenant-and-application-registry.md:15-31`; `identity-context-and-external-account-binding.md:28-30`).
- No cross-tenant/application/hidden-link enumeration is authorized through reads, errors, counts, timing, caches, audit, support, backup, restore, migration, status, or bootstrap. AR-02, AR-04, AR-20, AR-28, AR-29, AR-30, and AR-35 cover the main paths.
- Authentication remains bounded control evidence and cannot imply linkage, personhood, evidence admission, graph use, disclosure, or governance authority.
- The only unresolved tenancy issue is initial creation of the first management tenant/application under `RA-MAJ-03`; ordinary multi-application cardinality is otherwise coherent.

## Privacy and disclosure audit

- Authorization and IFC are independent necessary decisions. Control reads use a distinct typed preliminary permit; ordinary substantive reads/effects require the complete packet and effective labels.
- Secrecy and integrity labels cover content, metadata, existence, relationships, stores, processes, queues, caches, logs, metrics, exports, support, backups, analytics, tests, workers, external processors, counts, errors, and timing.
- Declassification and endorsement are separately authorized transformations; neither access, redaction, aggregation, authentication, provenance, signature, credential validity, nor cryptographic proof creates truth or authority.
- Protected-input noninterference covers value, band, confidence, eligibility, availability, comparison membership, explanation, error, timing, refresh, and downstream action. The Restricted process remains separate and cannot covertly influence the four outputs.
- Authoritative claims, assurance records/decisions, projection packages, verifier presentations, receipts, notices, and explanations are not fused. Selective-disclosure cryptography is a replaceable adapter with explicit unlinkability/correlation, predicate, verifier, replay, freshness, revocation, downgrade, agility, and offline limits.
- Explanations remain target-version faithful, recipient/purpose/depth-specific, uncertainty-preserving, noninterfering, comprehension-tested, contestable, and capable of safe refusal.
- Technical control honestly ends at uncontrolled human perception. Recipient duties, notice, sanctions, audit, institutional/legal controls, and remedy carry residual risk; no remote forgetting or exactly-once external effect is claimed.
- No dossier, job-market core, universal reputation, whole-person truth, output fusion, default propagation, or rating backslide was found.

## Scenario and coverage audit

The suite has exactly AR-01 through AR-36 and every section contains Setup, Attack or failure, Required invariant, Observable outcome, Forbidden shortcut, and Evidence gate. Coverage is strong across ordinary authority, tenant/identity isolation, declassification/endorsement, stale permits, partial watermarks, rebuild divergence, restore, correlation, explanation, malicious methods, unknown artifacts, Common selection, lifecycle, onward use, audit shadow use, erasure/replay, refusal oracles, delivery races, account reassignment, event order, disabled propagation, output fusion, human receipt, crypto truth, tenant migration, control-read bootstrap, cold restore, assurance expiry, audit degradation, cancellation, capacity, adapter exfiltration, and mixed-version migration.

Two new scenarios are needed as part of the Major repairs:

1. **Empty-system and root-release lifecycle:** no tenant/application/policy state, interrupted/concurrent genesis, first operator authentication, first management application, root rotation/withdrawal, verifier loss, rollback attempt, cache invalidation, and recovery.
2. **Eligibility-selection precommitment:** hidden/Common-correlated candidate evidence changes the realized Eligibility snapshot before the run specification exists; the model must prove an earlier immutable selection authorization, exact dependency identity, noninterference, and replay/rebuild phase order.

The scenario checker verifies stable shape and threat anchors only. The suite itself correctly states that scenario presence is not behavioral proof.

## Research evidence audit

- The six exact finalist version records are inspectable: CamFlow `1506.04391v3`, Graphsurge `2004.05297v2`, MeritRank `2207.09950v2`, selective-disclosure credentials `2401.08196v1`, contextualized XAI `2206.10847v3`, and Solidago `2211.01179v3`.
- Titles, authors, versions, and abstract-level mechanism identities match the direct arXiv pages opened during this review.
- The card keeps four full-text reads separate from two abstract-only reads and does not use the abstract-only records for unavailable quantitative detail.
- The repository candidly lacks the raw query strings, candidate ledger, endpoint/run parameters, deduplication and disposition trail. Therefore 46 remains historical, non-reproducible accounting and cannot establish completeness. The six exact records are the only inspectable boundary.
- Source-supported statements, RataHQ synthesis, and untested intuition are separated. No paper is presented as proof of RataHQ, production fitness, authority legitimacy, claim truth, privacy, or field utility.
- The selected provenance-first architecture is reasoned synthesis. Its load-bearing empirical question—whether portable community trust improves real cold-start decisions enough to justify harms and complexity—remains open. Propagation and rating correctly remain unavailable.

## Deterministic tooling audit

All read-only suites passed:

```text
REFERENCE ARCHITECTURE CARDS: complete (14/14)
REFERENCE ARCHITECTURE MODULES: complete
REFERENCE ARCHITECTURE STATE MODEL: complete
REFERENCE ARCHITECTURE PRIVACY AND PROJECTION: complete
REFERENCE ARCHITECTURE RESEARCH: complete
REFERENCE ARCHITECTURE SCENARIOS: complete
SEMANTIC REVIEW: immutable human review required
REFERENCE ARCHITECTURE DOCUMENTATION: complete
REFERENCE_ARCHITECTURE_CHECK_TESTS_OK
10 immutable-review checker tests: OK
ALL_REFERENCE_ARCHITECTURE_GATES_OK
```

The architecture checker correctly inventories 14 cards, 13 module sections and seven interface fields, named state/privacy/research anchors, exact six paper IDs, and exact AR-01 through AR-36 IDs. Its negative mutations catch missing cards/fields, assurance phrase deletion, explicit graph/incremental/credential contradictions, missing paper ID, and missing scenario field/ID. These checks do not detect `RA-MAJ-03` or `RA-MAJ-04`, and they say so by requiring human review.

The immutable-review checker materially improves the earlier contract by binding a tracked report, exact SHA/line count, stable evidence ledger, zero blockers/majors, an empty unresolved-major list, canonical count line, exact baseline mention, and allowed verdict. `RA-MIN-06` is a bounded fail-open parser edge and should be repaired before G43/I5 can be trusted.

## Non-findings and retained gates

#### RA-NOTE-04 — Recipient-assurance ownership is now coherent end to end

The requirement/evidence/decision/receipt split survives module, plane, inventory, derivation, projection, dependency, queue, cache, lifecycle, and restore traces. No policy, projection, receipt, audit, or recipient self-assertion can become the assurance evidence owner.

#### RA-NOTE-05 — Audit and accountability is canonical without swallowing operations

The product module owns minimized audit acceptance, integrity, gaps, case views, retention and accountability derivations. Health/capacity, release/change, incident truth/commands, and continuity execution remain with explicit operations owners. This is a coherent boundary, not a hidden second policy store.

#### RA-NOTE-06 — Multi-application identity and tenant isolation remain coherent

The exact external-principal tuple, active-key cardinality, `SubjectId` plurality, singleton tenancy, application handles, hidden-link noninterference, and operational-path tenant keys agree across the reviewed cards. No one-human-one-ID or tenantless-app fallback was found.

#### RA-NOTE-07 — The north star and anti-universal-rank boundary remain intact

RataHQ remains a contextual trust/evidence substrate: community-earned trust may provide a bounded cold-start prior, but no universal reputation, whole-person truth, job-market core, fused score, default propagation, or default rating is authorized.

#### RA-NOTE-08 — Runtime, field-utility, security, legal, and production proof remain correctly open

The cards do not claim that conceptual coherence or structural tests establish implementation correctness, privacy, attack resistance, control enforceability, comprehension, legal sufficiency, performance, operability, recipient compliance, or useful portable trust. Those remain later thin-slice, implementation, independent validation, and production-readiness gates rather than conceptual defects.

## Smallest coherent repair set and planning-entry conditions

1. **Close root/genesis ownership:** add the root-release/genesis ceremony described under `RA-MAJ-03`, map its decision right, authoritative artifact owner, custody verifiers, lifecycle, first management tenant/application, audit, handoff, cache/restore behavior, and non-bypass properties across principles, planes, module catalog/system map, registry/authentication/authorization, consistency/restore, scenarios, and checks.
2. **Close eligibility phase ordering:** add an immutable pre-selection authorization and immutable realized eligibility record, or an equivalent explicitly acyclic object model, then bind the existing derivation specification/run record around it. Update every older manifest reference and test Common/hidden-input selection before method execution.
3. **Harden review evidence:** reject all malformed or unledgered RA finding headings and add adversarial unit cases (`RA-MIN-06`).
4. **Reconcile without evidence inflation:** update the rejected-review reconciliation to distinguish steady-state bootstrap repair from the newly discovered lifecycle/genesis gap; add the two new scenarios; keep all runtime proof and field-utility obligations open.
5. **Freeze and re-review:** create a new exact clean commit, rerun the deterministic suites, then commission a fresh independent cold review whose complete Markdown is first written outside the repository. Technology-selection planning may open only with zero Blockers and zero unresolved Majors.

Even after a passing renewed review, the admitted state would be **ready for technology-selection planning only**. It would not authorize implementation, data migration, production use, propagation, rating, or consequential reliance.

## Closing repository-state verification

- Closing `git rev-parse HEAD`: `4f25c22c3ba73307e07abef96fe11fbd701fbf27`.
- Closing `git status --porcelain=v1 -uall`: empty.
- The repository remained on the exact required commit and clean throughout this review.
