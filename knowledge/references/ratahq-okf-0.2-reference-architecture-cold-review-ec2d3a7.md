# RataHQ OKF 0.2 reference-architecture cold adversarial review

## Exact baseline and repository-state verification

- Repository: `/Users/laptopdp/Developer/sabrang/ratahq`
- Required baseline: `ec2d3a794d35417aff71ad34f9fbd399637e0db5`
- Opening `git rev-parse HEAD`: `ec2d3a794d35417aff71ad34f9fbd399637e0db5`
- Opening `git status --porcelain=v1`: empty
- Opening branch display: `## main`
- Review mode: independent cold read of committed content; no repository file was modified, staged, committed, or otherwise mutated.
- Report creation: this complete report was first written to a newly created temporary directory outside the repository, as required.
- Deterministic checks run read-only: `python3 scripts/check_reference_architecture.py knowledge --check all`, `bash scripts/test_reference_architecture_checks.sh`, and `bash scripts/test_reference_architecture.sh` all passed. Their own disclaimer is controlling: these are structural regression checks, not semantic proof.
- External source spot-check: the six exact arXiv records were checked against their direct arXiv abstract pages for title, author, version, and abstract-level mechanism boundaries. This did not recreate the claimed 46-paper search.

## Executive verdict

**Not ready for technology-selection planning.**

The baseline is unusually disciplined about the north star, non-universal meaning, singular source authority, deterministic rebuild, lifecycle invalidation, tenant and identity cardinality, selective disclosure, explanation fidelity, human-receipt limits, and technology neutrality. The twenty-eight scenarios are substantive rather than decorative, and the deterministic tooling correctly disclaims semantic proof.

Two unresolved Major findings nevertheless prevent entry. First, authorization and information-flow enforcement form a circular bootstrap at the first protected read: authorization requires authoritative facts, while every read of those facts is said to require an already-authorized, fully labeled operation; the ingest journey also reads registry/authentication/identity before constituting the reliance request. Second, the source of truth for recipient-assurance evidence is contradictory and incomplete: the new plane and module cards assign it to policy/grants, the canonical authorization card explicitly says policy cannot own it, and no other authoritative aggregate owns the recipient-supplied control evidence and its lifecycle. Both can produce either a hidden bypass or stale/fabricated authorization.

Finding counts: **0 Blocker, 2 Major, 5 Minor, 3 Note**. Both Majors are unresolved. No Minor is used to inflate the verdict.

## Severity definitions

- **Blocker:** the reference architecture cannot preserve a founding invariant even with a plausible bounded repair, or the reviewed baseline/provenance is invalid.
- **Major:** a load-bearing semantic, authority, privacy, lifecycle, recovery, or correctness contract has a counterexample that must be repaired before technology-selection planning. Any unresolved Major forces `Not ready`.
- **Minor:** a bounded ambiguity, verification weakness, or coverage gap that does not by itself invalidate the selected path but must be repaired or explicitly retained.
- **Note:** an observation, retained research/implementation gate, or explicit strength with no present defect.

## Findings

### Blocker

No Blocker findings.

### Major

#### RA-MAJ-01 — Authorization and information-flow enforcement have no non-circular bootstrap contract

**Citations:** `knowledge/architecture/information-flow-and-disclosure-enforcement.md:18-22,35-41,77-83`; `knowledge/architecture/authorization-and-policy-enforcement.md:17-28`; `knowledge/architecture/authority-state-and-computation-planes.md:83-94`; `knowledge/architecture/module-interface-catalog.md:24,71-87`; `knowledge/architecture/consistency-and-failure-model.md:130-139`; `knowledge/trust/architecture-stress-scenarios.md:20-32`.

**Counterexample / failure trace:** An unauthenticated request arrives with an application credential and an external login response. The registry must read the application record to obtain canonical `ApplicationId`/`TenantId`; authentication must read issuer/session/credential state; identity must read the binding to obtain an application handle; the policy information point must read policy, grants, lifecycle, recipient assurance, and incident facts. But the information-flow contract says every read crosses the flow seam and that purpose, named recipient, complete reliance proposition, consequence, and intended effect are resolved before protected inputs are read. Flow labels are themselves derived from the authoritative registry, identity, grant, policy, claim, recipient, and lifecycle state. Authorization therefore needs protected facts and labels to decide, while protected facts and labels need an authorization decision to be read. The documented journey actually performs register/authenticate/resolve in steps 1-2 and constitutes the reliance request only in step 3. AR-01, by contrast, demands zero protected reads before the complete packet.

The same recursion appears in disaster recovery. Recovery order says restore authorization, policy, key/artifact, audit, and information-flow controls before authoritative aggregate state, but policy/grant records are themselves authoritative aggregate state and label compilation depends on restored authoritative facts. Either an undocumented bootstrap reader bypasses the universal enforcement claim, or restore cannot establish the controls needed to read the state that establishes those controls.

**Violated invariant:** Every protected read must be mediated by current authorization and flow control; purpose/recipient/reliance must precede consequential protected computation; no API, worker, restore path, operator, or adapter may bypass those seams.

**Consequence:** Implementers must invent an exception. A broad “control-plane” exception becomes a confused-deputy and enumeration path across registry, identity, policy, audit, and restore. A literal implementation deadlocks login, policy evaluation, label compilation, and recovery. Different teams can choose incompatible interpretations while all claim conformance.

**Concrete repair:** Define a normative bootstrap/control-metadata access model. Classify which preliminary reads are allowed before a substantive reliance proposition; give each a narrow system purpose, subjectless/resource context where valid, recipient/audience semantics, fixed observable budget, and non-enumeration rules. Separate policy/label compilation reads from ordinary product reads without exempting them from least privilege, audit, tenant isolation, and freshness. Specify an acyclic evaluation sequence (root-of-trust and registry context; authentication fact; narrow identity resolution; authority fact snapshot; label compilation; authorization; protected product read; effect binding), including cache and restore behavior. Reconcile AR-01 and the ingest journey, and add model scenarios for policy/label bootstrap and cold restore. This changes a load-bearing cross-card contract and requires another independent semantic review.

#### RA-MAJ-02 — Recipient-assurance policy, evidence, and lifecycle lack one coherent authoritative owner

**Citations:** `knowledge/architecture/authority-state-and-computation-planes.md:22-35`; `knowledge/architecture/module-interface-catalog.md:69-77`; `knowledge/architecture/authorization-and-policy-enforcement.md:21-28,32-50`; `knowledge/architecture/authoritative-state-and-lifecycle.md:23-37,55-61`; `knowledge/trust/recipient-assurance-and-remedy.md:32-44,54-64`; `knowledge/architecture/projection-and-selective-disclosure.md:40-52`; `knowledge/architecture/system-context-and-module-map.md:50-63`.

**Counterexample / failure trace:** A high-consequence recipient previously supplied evidence of independent review, audit rights, downstream registration, and enforceable remedy. One certification expires, an auditor withdraws its attestation, and a downstream processor is added. The policy module must decide whether the Consequential package still passes. The new plane and module catalog say policy/grants own “recipient assurance,” but the canonical authorization card says the policy engine cannot become the source of truth for recipient assurance and its policy information point merely supplies authoritative facts. The recipient-assurance card says policy owns the minimum-package mapping while the recipient supplies control evidence. The authoritative aggregate inventory has no row owning that supplied evidence, its verification/assessment, expiry, dispute, revocation, breach, or processor changes. Projection owns package/receipt lifecycle, which is downstream and explicitly cannot mint consent or authority; audit cannot become source truth.

**Violated invariant:** Each governed fact and lifecycle transition has exactly one authoritative owner and one mutation interface; storage control cannot masquerade as decision rights; recipient assurance must be current before protected computation and disclosure.

**Consequence:** A future implementation can store assurance evidence in policy, registry, projection, audit, or an application table, creating duplicate owners or no owner. Stale or self-asserted recipient controls can authorize irreversible disclosure. Revocation, restore, and dependency invalidation have no canonical revision or event to follow, and an assurance receipt can be mistaken for the assurance fact itself.

**Concrete repair:** Split and name at least three objects: (1) the governed consequence-to-minimum-package policy, owned by policy authority; (2) recipient and processor control evidence/attestations with source, reviewer, scope, expiry, dispute, revocation, and breach lifecycle, owned by one explicit authoritative aggregate and interface; and (3) the proposition-specific assurance decision/receipt, owned as a decision or projection lifecycle record without becoming the evidence. Add that aggregate to the inventory, module catalog, system map, dependency index, restore order, and scenarios. Bind re-evaluation and invalidation to its revision/watermark. This is a semantic ownership change and requires another independent review.

### Minor

#### RA-MIN-01 — The immutable-review checker can accept a contradictory unresolved-major declaration

**Citations:** `scripts/check_reference_architecture_review.py:83-115`; `GATES.md:223-226`; `gates/reference-architecture/leaf-integration-review.md:25-28`.

**Counterexample / failure trace:** Evidence JSON can set `majors: 0`, use an allowed Ready verdict, and set `unresolved_majors: ["RA-MAJ-X"]`. If the report contains that string and also contains a phrase matching “zero majors,” the checker accepts it; it never requires `unresolved_majors` to be empty when entry is Ready. It also does not reconcile stable finding IDs against the numeric severity totals.

**Violated invariant:** Any unresolved Major requires `Not ready`, and the review gate must bind exact finding counts to the preserved report.

**Consequence:** The automation can print `REFERENCE ARCHITECTURE REVIEW: verified` for internally contradictory evidence.

**Concrete repair:** Require `unresolved_majors == []` for either allowed verdict, parse a canonical count block or stable-ID ledger from the report, and reject duplicate/mismatched IDs and totals. A bounded local script/test repair may be accepted without another independent semantic review if no architecture text changes.

#### RA-MIN-02 — The derivation manifest conflates pre-run specification with post-run result identity

**Citations:** `knowledge/architecture/derivation-view-and-rebuild.md:21-38,93-109`; `knowledge/architecture/module-interface-catalog.md:99-107`; `knowledge/architecture/authoritative-state-and-lifecycle.md:32-34`.

**Counterexample / failure trace:** The “immutable Derivation manifest” records both the inputs needed to run and `output identity/digest`, `generated time`, `superseded run`, and equivalence evidence. `rebuild(DerivationManifest, AuthorizedSnapshot)` consumes that object. On a first run the output digest and generated time do not exist; if added later, the manifest was mutable; if the manifest is created only after the run, no immutable pre-run object fixes what was authorized to execute. The inventory separately names definition, manifest, run disposition, and dependency relation, but the object model does not preserve those phases clearly.

**Violated invariant:** Authorization, method, source cut, and randomness are fixed before computation, while the run record faithfully records what happened afterward.

**Consequence:** Implementations can hash or sign a post-hoc bundle and call it the precommitted manifest, weakening replay, Common-independence lineage, unknown-version handling, and audit causality.

**Concrete repair:** Separate immutable `DerivationSpecification/RunAuthorization` from immutable `DerivationRunRecord/ResultManifest`, with explicit content-addressed linkage and publication disposition. Clarify which object `derive` and `rebuild` consume. A bounded local conceptual repair may be accepted without a new review only if it preserves all semantics and is independently checked against the two Major repairs; otherwise re-review.

#### RA-MIN-03 — The twelfth module’s name and owned scope drift across the canonical maps

**Citations:** `knowledge/architecture/system-context-and-module-map.md:48-65`; `knowledge/architecture/module-interface-catalog.md:149-157`; `knowledge/architecture/authority-state-and-computation-planes.md:51-55`.

**Counterexample / failure trace:** The system map calls the module `Audit and operations` and assigns control evidence, health, release, incident, and accountability records. The module catalog calls it `Audit and accountability` and owns audit events, integrity checkpoints, review/export state, gaps, and remedy references; the plane is `Accountability`. A technology team can place incident/release/operational health state in this module based on the system map, while another treats those as separate production control owners based on the catalog and operations cards.

**Violated invariant:** Module, plane, and system-map names and ownership agree; one logical seam hides a coherent body of complexity.

**Consequence:** Operational control state can become an accidental second source of policy/incident truth or remain unowned, and the module deletion/depth test is not stable.

**Concrete repair:** Choose one canonical name and enumerate exactly which operational records are authoritative, derived accountability evidence, or outside the twelve-module product core. Cross-link the relevant operations owners. This bounded naming/ownership clarification may be accepted without another independent review if no authority moves.

#### RA-MIN-04 — Scenario presence is strong, but missing threat families leave the two load-bearing ambiguities untested

**Citations:** `knowledge/trust/architecture-stress-scenarios.md:18-32,398-414`; `scripts/check_reference_architecture.py:246-270`; `GATES.md:213-216`.

**Counterexample / failure trace:** The checker proves a word-family inventory and six headings, not coverage of authorization/flow bootstrap, label-policy recursion, recipient-assurance evidence expiry/revocation, audit degraded-mode loss, cancellation after partial internal effect, backpressure starvation of rights work, or restore root-of-trust reconstruction. All 28 scenarios can pass while RA-MAJ-01 and RA-MAJ-02 remain unresolved.

**Violated invariant:** The scenario suite should expose likely architectural counterexamples rather than create confidence from presence.

**Consequence:** G41’s “coverage” claim is broader than the scenario set’s actual falsification envelope.

**Concrete repair:** Add at least: policy/flow bootstrap; cold restore with unavailable current policy/labels; recipient-assurance evidence expiry/revocation and downstream-processor change; critical audit sink plus bounded degraded mode; cancellation/unknown internal effect; and protected-capacity starvation. Tighten the checker to stable scenario IDs or a declared coverage matrix. Scenario additions tied to either Major require re-review; purely checker-local hardening does not.

#### RA-MIN-05 — The claimed deterministic arXiv search is not independently reproducible from the repository record

**Citations:** `knowledge/prior-art/reference-architecture-research.md:18-26,52-63,165-181`; `gates/reference-architecture/leaf-research-validation.md:5-18`; `GATES.md:208-211`.

**Counterexample / failure trace:** The card records categories, mechanism phrases, a twelve-year window, three aggregate counts, and six finalists, but not the exact query strings/encoding, API endpoint and parameters, execution date/time, sorting/pagination/deduplication rules, raw 46-candidate ledger, inclusion/exclusion decisions, or the failed full-text retrieval. A reviewer cannot reproduce “46 unique candidates” or test whether a materially closer paper was dropped.

**Violated invariant:** Raw reproducible evidence and limitations should survive; a summary cannot replace the evidence record.

**Consequence:** The six finalist descriptions remain inspectable, but the search completeness and runner-up selection are assertions rather than auditable evidence. This weakens, but does not reverse, the technology-neutral selected path because the card explicitly labels the synthesis untested.

**Concrete repair:** Preserve the exact query/run manifest and candidate disposition ledger, or narrow the claim from deterministic/complete search provenance to the six-paper inspected evidence boundary. This bounded research-provenance repair may be accepted without another architecture review if it does not change the selected path or evidence strength; a changed finalist set or stronger claim requires evidence-language re-review.

### Note

#### RA-NOTE-01 — Deterministic checks are appropriately structural

**Citations:** `scripts/check_reference_architecture.py:1-7,327-332`; `scripts/test_reference_architecture.sh:20-24`; `PLAN.md:31`; `GATES.md:218-221`.

The checks passed and explicitly say immutable human review is required. This is a non-finding: the tooling does not itself claim semantic proof. The weaknesses in RA-MIN-01 and RA-MIN-04 are specific to the preservation gate and threat-family completeness, not a general accusation of test theater.

#### RA-NOTE-02 — The north star and anti-dossier boundary survive the architecture expansion

**Citations:** `knowledge/vision/north-star.md:17-34`; `knowledge/vision/product-boundary.md:17-45`; `knowledge/architecture/architecture-principles.md:18-43`; `knowledge/architecture/projection-and-selective-disclosure.md:54-58`.

The architecture consistently frames portable trust as a bounded cold-start prior, refuses universal reputation and whole-person truth, makes Common restricted and subject-presented, preserves four output types, and keeps propagation/rating disabled. No job-market or universal-score backslide was found.

#### RA-NOTE-03 — Technology neutrality is real rather than nominal

**Citations:** `knowledge/architecture/architecture-principles.md:34-43,45-57`; `knowledge/architecture/module-interface-catalog.md:18-20,159-178`; `knowledge/architecture/architecture-decision-and-validation-program.md:20-32,66-79`.

The cards avoid choosing microservices, languages, databases, graph engines, queues, blockchain, cloud, proof suite, or deployment topology. Logical seams are consistently described as co-locatable and replaceable. No hidden technology mandate was found.

## Cross-card authority/ownership matrix

| Logical module | Authoritative or derived state | Decision right / authority source | Downstream consumers | Review result |
| --- | --- | --- | --- | --- |
| Tenant/application registry | Authoritative registration, canonical tenant membership, credential epochs, lifecycle | Registered operator plus policy/governance authority; storage does not confer other roles | Authentication, identity, policy, API, audit, restore | Coherent and singular |
| Identity context/binding | Authoritative `SubjectId`, exact external bindings, uniqueness, controller grants, lifecycle | Subject/controller and adjudication authorities | Authentication, policy, ledger, derivation, projection | Coherent; plurality and non-enumeration preserved |
| Authentication/session/recovery | Authoritative ceremony/session/authenticator facts only | Proof ceremony and bounded assurance policy | Policy and protected operation owners | Coherent; never personhood or permit |
| Authority/policy/grants | Authoritative policy/grant/decision records | Constituency, charter, claimant/subject/recipient authorities and separated decision rights | Every protected owner and effect | Coherent except recipient-assurance evidence ownership (RA-MAJ-02) |
| Information-flow enforcement | Authoritative flow decisions/effect bindings; compiled labels derived from owners | Existing authorization plus declassification/endorsement authority | Stores, jobs, caches, exports, projection, audit | Deep module, but bootstrap is circular (RA-MAJ-01) |
| Evidence/lifecycle ledger | Authoritative claims, provenance, lifecycle, idempotency, source watermarks | Claimant/source/subject and RataHQ admission/retention rights | Derivation, projection, search, audit | Coherent; truth laundering rejected |
| Graph eligibility/derivation | Derived graphs/results; authoritative only about method/run record | Derivation policy and interpreting authority | Projection, explanation, search | Coherent boundary; manifest phase ambiguity (RA-MIN-02) |
| Passport projection/disclosure | Derived package plus authoritative delivery observations | Separate disclosure/explanation authority and recipient contract | Verifier, recipient, notices, audit | Coherent; cannot mint claim/consent/truth |
| Contextual explanation | Derived explanation artifacts and evaluation evidence | Separate explanation authority over exact target lineage | Subject, recipient, reviewer, operator | Deep and faithful; no target-decision authority |
| Application API/event delivery | Protocol operation/delivery state only | Delegates all semantic decisions to owners | Applications and module seams | Coherent; timeouts and at-least-once explicit |
| Search/read model | Disposable authorization-partitioned indexes | No independent authority | Authorized readers | Coherent; filtering before counts/pagination required |
| Audit/accountability | Authoritative only that bounded evidence was recorded within integrity limits | Case-scoped audit/review authority | Review, appeal, remedy | Product authority excluded; name/scope drift in RA-MIN-03 |

There are no discovered duplicate writers for tenant/application, identity binding, claims/lifecycle, derivation outputs, projections, search, or audit evidence. The two exceptions are not hidden duplicates already present in the table: RA-MAJ-01 forces an undocumented bootstrap exception, and RA-MAJ-02 leaves one state family without an agreed owner.

## End-to-end ingest-to-reaction and lifecycle/restore audits

### Ingest-to-reaction

1. **Registration:** canonical non-null tenant resolution and application credentials are singular and non-authorizing.
2. **Authentication:** bounded facts remain distinct from linkage, personhood, claim truth, and permission.
3. **Identity resolution:** exact issuer/scope/version cardinality, application handles, collision conflict, and non-enumeration are coherent.
4. **Request constitution:** the complete reliance proposition, named recipient, decision, consequence, permissions, and assurance are correctly load-bearing for product evidence selection and derivation.
5. **Authorization and flow:** each is necessary and neither is truth. This is where RA-MAJ-01 breaks the documented sequence before the first protected control-fact read.
6. **Ingest:** evidence owner validates authority, provenance, consent, semantics, revision, and idempotency; graph/search cannot write back.
7. **Derive:** eligibility is proposition-specific; Common and four-output restrictions are preserved; incremental state has no independent correctness claim.
8. **Project/explain/deliver:** current authorization and flow are rechecked, artifacts remain distinct, human-receipt limits are honest.
9. **React:** correction, dispute, revocation, source loss, erasure, identity transition, policy change, exit, method withdrawal, recipient breach, and failed notice are causally propagated rather than silently rewriting history.

### Lifecycle and restore

The lifecycle card gives correction, dispute, revocation, source loss, erasure, merge/split, unlink, policy change, and exit affected-dependency, required-behavior, and safe-state contracts. Re-entry is preserved through a new participation epoch rather than restoration. Payload erasure, minimal non-reusable tombstones, causal accountability, and non-resurrection are mutually satisfiable because replay is allowed to become unavailable and restored derived stores are quarantined.

Restore correctly treats backup bytes and derived stores as untrusted/stale, requires later tombstone/revocation/erasure evidence, reconstructs authoritative owners first, and rebuilds derived views. The unresolved defect is the control bootstrap in RA-MAJ-01: the stated recovery order does not identify how policy/flow facts are safely read before their own authoritative owners and label inputs are restored.

## Module depth/interface audit

The registry, identity, authentication, policy, evidence, derivation, projection, explanation, API/event, search, and audit seams all hide material complexity behind small typed contracts. Their deletion would distribute consequential invariants into multiple callers, satisfying the stated depth test. The information-flow module is also deep in isolation, but its composition with authorization is not executable until RA-MAJ-01 is repaired.

No module is merely an obvious storage pass-through. The main locality issues are the missing recipient-assurance evidence owner (RA-MAJ-02), derivation specification/run conflation (RA-MIN-02), and audit/operations naming drift (RA-MIN-03). Logical seams remain neutral about physical topology and language.

## Privacy/disclosure/explanation audit

Authorization, secrecy/integrity flow labels, declassification, endorsement, delegation narrowing, conflict separation, operational copies, side channels, exports, restore, and post-human-receipt limits are all expressly covered. The distinction among authoritative claim, projection package, verifier presentation, receipt, Notice, and explanation is stable. Selective-disclosure adapters cannot authorize or establish truth; predicates, verifier binding, replay, status, downgrade, agility, offline limits, and the non-cryptographic baseline are bounded and replaceable.

Explanations are tied to exact target versions, actual decision traces, provenance categories, uncertainty decomposition, lifecycle, recipient/purpose/depth, comprehension evidence, contest, and remedy. Causal and counterfactual language is explicitly limited. Hidden inputs cannot be sanitized through euphemism. No privacy or explanation Major was found apart from the bootstrap circularity that affects how labels and authorization facts are obtained.

## Identity/tenant isolation audit

The baseline preserves one `SubjectId` as one RataHQ identity context rather than one human; permits multiple deliberately unlinked contexts; permits many exact namespaced external principals per context; and enforces at most one active context per exact external key. The tagged scope tuple is consistent across uniqueness, caches, events, audit, restore, and migration. Every application has exactly one canonical non-null tenant, including singleton tenants. Search, counts, pagination, errors, timing, logs, support, backups, and restore are covered by non-enumeration contracts and AR-02/03/04/22/28.

No cardinality contradiction, hidden one-human-one-ID assumption, cross-tenant default, or identity-inference write-back was found.

## Derivation/rebuild/consistency audit

Full deterministic rebuild is genuinely the correctness oracle. Incremental maintenance is optional, must checkpoint atomically, exposes gaps/watermarks, and is quarantined on divergence. Source, applied, invalidation, policy/effective, publication, and external-acknowledgement watermarks are distinct; vector/scoped watermarks cannot be collapsed to a scalar maximum. Partial/stale/rebuilding/invalidated/unavailable states remain visible. Replay, rebuild, restore, and re-evaluation are correctly separated.

Unknown commits, exact idempotency, semantic duplicates, per-aggregate order, cross-aggregate causality, cancellation, protected backpressure capacity, poison work, external exactly-once limits, numerical tolerance, missing artifacts, and disaster restoration are substantively specified. The one bounded ambiguity is the pre-run/post-run derivation manifest in RA-MIN-02. No derived-to-authoritative write path was found.

## Research provenance and evidence-strength audit

The six cited arXiv records match the titles, authors, versions, and abstract-level mechanisms on direct arXiv pages. The card consistently labels Source-supported, RataHQ synthesis, and Untested intuition; both abstract-only reads are identified and not used for quantitative/detail claims absent from their abstracts. The selected architecture is explicitly a RataHQ synthesis, not a paper-proven system. Runner-up losses are reasoned against existing invariants rather than citation scores, and the open field-utility question correctly keeps propagation/rating unavailable.

No paper laundering or production-fitness claim was found. RA-MIN-05 concerns reproducibility of the broader search and selection ledger, not false descriptions of the six finalists.

## Scenario coverage matrix and missing scenarios

| Threat family | Existing scenarios | Assessment |
| --- | --- | --- |
| Authority, declassification, endorsement, stale permit | AR-01, 05, 06, 07 | Substantive, but AR-01 conflicts with the bootstrap journey |
| Tenant/identity isolation and migration | AR-02, 03, 04, 22, 28 | Strong and mutually consistent |
| Watermarks, rebuild, restore, artifacts, lifecycle order | AR-08, 09, 10, 14, 16, 19, 21, 23 | Strong; no source-truth fallback |
| Selective disclosure, explanation, onward use, human receipt | AR-11, 12, 17, 20, 26, 27 | Strong; correlation and refusal oracles included |
| Malicious methods, Common independence, propagation/rating boundaries | AR-13, 15, 24, 25 | Strong; disabled-by-default preserved |
| Audit shadow ledger | AR-18 | Substantive but does not exercise critical sink/degraded mode |

Missing or materially underrepresented scenarios: policy/flow/label bootstrap; cold restore when current policy or label provenance is missing; recipient-assurance evidence expiry/revocation/downstream-processor change; critical audit sink failure and bounded degraded-mode reconciliation; cancellation after partial internal effect; protected-capacity starvation under tenant/adversary load; malicious adapter exfiltration through observability/support; and schema/mapping migration with mixed-version live traffic. Scenario presence is not proof, and the suite itself says so.

## Technology-neutrality and implementation-boundary audit

The selected path fixes semantic ownership, flows, outcomes, rebuild, failure, privacy, and verification obligations without selecting a store, queue, transaction protocol, language, graph engine, proof system, cloud, blockchain, or service topology. The decision program requires a no-change candidate, representative workload, hard-invariant rejection, reversibility budget, raw evidence, expiry, and explicit accept/reject/defer/unavailable outcomes. Thin slices are experiments and do not authorize implementation.

The field-utility question is adequate and correctly load-bearing: portable priors must beat no-propagation/direct-evidence baselines within harm and privacy bounds. Reversibility and evidence expiry are strong. Technology-selection planning must wait until the two Major semantic seams are repaired; this verdict does not demand implementation evidence now.

## Explicit non-findings for high-risk questions that passed

- No universal reputation, whole-person score, job-market core, or RataHQ truth authority was introduced.
- No graph, search, cache, projection, credential, signature, authentication result, cryptographic proof, audit record, backup, or delivery receipt is allowed to become source truth.
- No derived result may write inferred state into claims, identity, grants, lifecycle, or registry.
- Common standing, recipient-relative trust, evidence sufficiency, and bounded substantive assessment remain distinct; ratings present one named output only.
- Common access remains subject-presented, named-recipient, non-enumerable, `limited-reversible`, and disabled for material/high use; material/high methods require runtime and development Common independence.
- Propagation and rating remain disabled hypotheses behind falsification and separate activation authority.
- Correction, dispute, revocation, source loss, erasure, merge/split, unlink, exit/re-entry, restore, and missing-artifact semantics do not require immortal payloads or resurrection.
- External exactly-once effects, remote deletion, human forgetting, absolute unlinkability, and cryptographic truth are not claimed.
- Identity and tenant cardinalities are consistent across the reviewed architecture and production-readiness shell.
- Deterministic rebuild, invalidation coverage, numerical tolerance, cancellation, backpressure, and restore quarantine are real contractual obligations rather than slogans.
- Explanation is faithful to exact authorized lineage, uncertainty-preserving, privacy-bounded, comprehension-tested, contestable, and honest about causal/counterfactual limits.
- The research record does not pretend that prior art proves RataHQ or production fitness.

## Exact finding counts and unresolved items

| Severity | Count | Unresolved |
| --- | ---: | ---: |
| Blocker | 0 | 0 |
| Major | 2 | 2 |
| Minor | 5 | 5 |
| Note | 3 | 0 |
| **Total** | **10** | **7 actionable** |

Unresolved Major IDs: `RA-MAJ-01`, `RA-MAJ-02`.

Minor repair/re-review dispositions:

- `RA-MIN-01`: bounded local checker/test repair; no independent semantic re-review needed in isolation.
- `RA-MIN-02`: may be a bounded local conceptual clarification only if object authority and sequencing do not change; otherwise re-review. Given RA-MAJ-01, include it in the required re-review.
- `RA-MIN-03`: bounded naming/ownership clarification; no re-review if no state or authority moves.
- `RA-MIN-04`: scenarios added for either Major must be part of the renewed independent semantic review; checker-only hardening is local.
- `RA-MIN-05`: local provenance/narrowing repair if the selected path and evidence strength do not change; otherwise evidence-language re-review.

## Final verdict

**Not ready for technology-selection planning**

## Closing repository-state verification

- Closing `git rev-parse HEAD`: `ec2d3a794d35417aff71ad34f9fbd399637e0db5`
- Closing `git status --porcelain=v1`: empty
- Closing branch display: `## main`
- The repository remained at the exact required commit and clean throughout the review.
