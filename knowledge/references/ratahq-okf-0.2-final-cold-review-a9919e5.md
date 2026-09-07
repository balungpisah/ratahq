# RataHQ OKF 0.2 — final cold adversarial conceptual review

## Verification header

| Item | Verified value |
| --- | --- |
| Repository | `/Users/laptopdp/Developer/sabrang/ratahq` |
| Exact commit | `a9919e516bc70a6ba78223fbacfdba48c7b9ed7e` |
| Commit subject | `Resolve immutable-review trust lifecycle gaps` |
| Commit time | `2026-08-27T18:04:58+07:00` |
| Review timestamp | `2026-08-27T11:11:42Z` (`2026-08-27T18:11:42+0700`, Asia/Jakarta) |
| Initial status | Clean: `git status --porcelain=v1` produced no output |
| Final status | Clean: `git status --porcelain=v1` produced no output |
| Tracked files read | 107 of 107 |
| Tracked Markdown files read | 95 |
| Concept cards read | 74 |
| Preserved rejection reports read | 3 of 3; 1,098 + 432 + 465 = 1,995 lines |
| Repository line inventory | 8,906 tracked lines |
| Repository mutation | None. All generated material and semantic mutants are under `/tmp/ratahq-final-cold-review.IqCl8l`. |

The immutable precondition was checked before substantive review. The exact commands were:

```text
git rev-parse HEAD
git status --porcelain=v1
git show -s --format='%H%n%cI%n%s' HEAD
git ls-files
git ls-files '*.md'
wc -l <each tracked file>
```

The first command returned exactly `a9919e516bc70a6ba78223fbacfdba48c7b9ed7e`; the second returned the empty string. The tree therefore met the requested review condition.

I read the complete tracked repository, including `README.md`, `PLAN.md`, `GATES.md`, every current and historical gate leaf/node, `knowledge/index.md`, `knowledge/log.md`, `knowledge/okf.json`, every concept card under vision, governance, trust, ontology, passport, evidence, rating, applications, and prior art, the Grid testimony, all reconciliation registers, every script and shell test, and these reports in full:

- `knowledge/references/ratahq-okf-0.2-cold-adversarial-review.md` — 1,098 lines, 4 blockers, 16 majors, 5 minors, 2 notes.
- `knowledge/references/ratahq-okf-0.2-final-cold-adversarial-review.md` — 432 lines, 2 blockers, 3 majors, 1 minor, 2 notes.
- `knowledge/references/ratahq-okf-0.2-immutable-cold-review.md` — 465 lines, IR-B1, IR-B2, IR-M1.

The principal read-only verification commands were:

```text
python3 scripts/okf_lint.py knowledge --check-index-coverage
bash scripts/test_okf_lint.sh
python3 scripts/check_rebase.py knowledge
python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md
python3 scripts/check_review_rectification.py knowledge --check all
bash scripts/test_rebase_checks.sh
python3 scripts/check_gate_wiring.py --wiring-only
bash scripts/test_all_gates.sh
git diff --check
git status --porcelain=v1
```

All component checks passed. The aggregate runner failed, as expected for the present state, because `review-evidence.json` does not exist and G19/G27 are pending. That failure is honest and is not itself a repository defect.

I also copied `knowledge/` only into the temporary directory and ran three additive semantic mutations:

1. S31 was extended to permit a recipient to reconstruct the same Common ordering from the common objects, anchors, and method. `check_scenarios.py` still passed 33/33 and 10/10.
2. `trust-model.md` was extended to permit a material/high recipient to reconstruct the emitted Common value while claiming not to import the serialization. `check_review_rectification.py --check all` still passed.
3. S32 was extended to say the amplification bound may remain undefined and need not be reported; S33 was extended to say same-account login may restore former standing. `check_scenarios.py` still passed.

These mutations did not touch the repository. They demonstrate additive-contradiction blindness in the current deterministic evidence.

## Reconstructed north star and system model

RataHQ is trying to make warranted reliance possible when people or communities cross a social boundary and the receiving side has little direct experience. Its core object is not a resume, hiring score, universal reputation, identity product, or graph database. It is a governed knowledge substrate that lets a relying party ask one bounded relationship question, inspect admissible evidence, understand the authority and dependencies behind it, receive only a permitted output, and remain accountable for the eventual decision.

The subject is not assigned an intrinsic trust property. The system records attributable semantic objects and lifecycle events, derives typed relationship views for a declared proposition, and emits four deliberately separate results: Common standing, recipient-relative trust, evidence sufficiency, and a bounded substantive assessment. A rating is only a presentation of one of those results. Trust borrowed across a network is a provisional prior; direct experience may later replace it locally, but recipient-created experience is not independent validation and does not automatically become portable.

The job market is an edge effect because employment is only one place where an unfamiliar recipient may need bounded evidence about a proposed reliance. The same substrate is meant to support community participation, mutual aid, stewardship, collaboration, access, and other cross-boundary relationships. The occupational vocabulary and living-CV lineage remain useful application material, but employment neither defines the core semantic objects nor owns the system's governance, evidence, privacy, lifecycle, or refusal laws. `north-star.md`, `product-boundary.md`, `edge-application-contract.md`, S27, and `applications/job-market.md` are consistent on this point.

### Complete conceptual pipeline

1. **Bound the proposition.** A canonical reliance proposition names the relying party, subject/context, entrusted act, expected behavior, protected interest, beneficiaries and harmed parties, conditions, governed concepts, time, reversibility, inherent consequence class, and exact decision (`knowledge/trust/reliance-proposition.md:21-39`). A material field change creates a new proposition.
2. **Establish authority and admissibility.** The constitutional model roots mandates in affected constituencies and separates policy, operation, independent review, and appeal. The five permission classes—admission, retention, derivation, disclosure, and explanation—are separately assigned. Authorship, authentication, possession, retention, and graph admission never imply truth or downstream use.
3. **Apply lifecycle and permission boundaries.** Claims and supporting objects are admitted only under current authority; retention may outlast active derivation without implying reuse; disclosure is scoped to subject, recipient, purpose, time, and audience; explanation has its own depth authority. Corrections, disputes, withdrawal, revocation, expiry, source loss, and erasure propagate through declared dependencies.
4. **Normalize semantic objects.** Events, observations, claims, artifacts, credentials, assessments, trust assertions, policy events, mappings, and derivations have different roles. Copies retain canonical upstream identity and do not create new independent evidence.
5. **Build a typed, purpose-filtered graph.** Eligible relationships are derived from an authorized snapshot. Semantic routing intersects purpose, authority, time, jurisdiction, identity, and disclosure. Exact/narrower paths are constrained; related, prerequisite, and partial-overlap paths terminate at discovery; incompatibility vetoes; cycles add no evidence; consequential paths require approval.
6. **Choose one noninterchangeable output mode.** Common standing uses only a common public universe and governed anchors for a charter-approved, system-common discovery class. Recipient-relative trust uses one recipient's roots, portable assertions, and relevant direct experience for one proposition. Neither substitutes for evidence sufficiency or substantive assessment.
7. **Apply Common-standing and recipient-specific boundaries.** Common standing is allowed only where the complete individual and system-scale surface is `limited-reversible`, named/authenticated, and Advisory-bound. Material/high uses must instantiate a recipient proposition and cannot import Common standing as value, proxy, or preliminary filter. This is the seam on which FR-B1 and FR-B2 find unresolved meaning.
8. **Handle identity/influence honestly.** Known common control established through a deliberately authorized assurance process counts once. Unknown or unauthorized linkage must remain nonobservable; uniform structural rules may bound unresolved influence without claiming deduplication or Sybil prevention. This is the seam on which FR-B3 finds the bounded quantity undefined.
9. **Test sufficiency and assess substance.** Sufficiency asks whether the authorized evidence can answer the bounded question, independent of favorability. If sufficient, an accountable interpreter may issue a favorable, unfavorable, mixed, categorical, or refusal conclusion with uncertainty and contest routing.
10. **Present without fusion.** A rating may compress exactly one output, with scope, uncertainty, selection, coverage, and lifecycle visible at the depth appropriate to the consequence. It cannot silently average standing, projection, sufficiency, and assessment.
11. **Bind recipient conduct and delivery lifecycle.** Consequence class selects Advisory, Controlled, or Consequential assurance. Downstream parties need their own privity. Delivery distinguishes sent, delivered, acknowledged, used, delegated, update-due, notice-failed, stale, refreshed, invalidated, and deleted; failure can force refusal and remedy.
12. **Preserve notice, contest, remedy, exit, and return.** Subjects and affected parties receive intelligible notice and appeal. Exit ends future person-level discovery and output, while independently governed public claims may remain in their source context. Re-entry is meant to create a new epoch without reviving old consent, standing, recipients, or private linkage; FR-M1 identifies an unobservable branch in that state model.

## Verdict

**Not ready.**

The repository has moved far beyond phrase-level concept notes. Most original defects are genuinely repaired, and the core object, authority, lifecycle, semantic, privacy, output, governance, and refusal vocabulary is unusually disciplined. Three unresolved decisions still determine what a conforming architecture must do: whether a high-consequence recipient may reproduce Common standing semantically, who may access whose Common view and how that remains genuinely limited/reversible, and what the residual-amplification bound actually measures. Architecture would otherwise legislate those policies accidentally.

## Severity definitions

- **Blocker:** A contradiction or missing concept-level decision needed to assign architecture responsibilities, state, authority, admissibility, or refusal behavior. It blocks entry even if implementation is deferred.
- **Major:** A material gap that can cause inconsistent architecture or false readiness evidence, but whose surrounding contract provides a bounded containment path and does not require selecting a production stack.
- **Minor:** A localized honesty, terminology, or precision defect that should be repaired but does not change the architecture's core authority or state model.
- **Note:** A material observation or verified non-defect that affects review interpretation but requires no conceptual repair.

## Findings

### Blockers

#### FR-B1 — “Fresh derivation” permits semantic reconstruction of prohibited Common standing

**Evidence.** `knowledge/trust/trust-model.md:30` and `knowledge/trust/trust-outputs.md:27` prohibit a material/high-consequence projection from importing the emitted Common value, then expressly permit it to derive anew from independently eligible common-universe objects and governed anchors. `knowledge/trust/recipient-relative-trust.md:27` repeats the rule. `knowledge/trust/reliance-proposition.md:75` is stronger: Common standing cannot be an input, proxy, or preliminary filter, and decision splitting cannot lower the class. The repository never states whether reusing the Common cohort, anchor distribution, eligible path classes, and method—or an equivalent method—is prohibited when it recreates the same value or ordering.

**Violated invariant.** A consequential workflow may not obtain the decisional effect of Common standing by renaming or splitting stages; output modes are noninterchangeable.

**Attack trace.** A high-consequence allocator has no recipient roots or direct experience. It instantiates the required proposition and Consequential package, selects exactly the public objects eligible in the Common universe, uses the governed Common anchors, comparison population, and published method, and generates the identical ordering. It then says the serialized Common output was never imported. If permitted, the no-proxy law is only a transport-format rule. If forbidden, the current fresh-derivation permission is materially incomplete. S31 tests visible Common use, not semantic reconstruction; the additive reconstruction mutant passes both scenario and rectification checks.

**Why architecture entry is blocked.** Graph-view ownership, derivation APIs, method reuse, manifest comparison, audit rules, and refusal logic all depend on whether semantic equivalence to Common standing is allowed. The text currently supports opposite implementations.

**Smallest concept-level repair.** Define the prohibition by semantics and dependency, not serialization. State which Common-derived ingredients a material/high use may reuse. At minimum, public objects may remain independently admissible evidence, but a recipient may not reuse the Common proposition class, cohort/order construction, anchor distribution, method, or a materially equivalent combination to recreate Common standing as a decision prior. Alternatively, explicitly permit such reconstruction and regulate it as Common-standing use; the current claim that Common cannot be a proxy would then need narrowing. Add a reconstruction counterfactual to S31 and a positive recipient derivation example that differs for proposition-governed reasons.

#### FR-B2 — The Common-view audience and target-discovery contract is not determinate enough to remain limited and reversible

**Evidence.** `knowledge/trust/network-standing.md:23-25` says Common standing reaches a participating identity context and every named, authenticated, Advisory-bound viewer; `:35-37` says each viewer may be suspended and prohibits material ranking/shortlisting. `knowledge/trust/reliance-proposition.md:73-75` requires an authorized audience class and a distinct access proposition, while `knowledge/trust/recipient-assurance-and-remedy.md:46-50` binds every access. But the cards do not determine who may enter the viewer class, how a viewer selects or discovers a target, whether participation authorizes person-level derivation for all present and future class members, whether target identifiers are enumerable/searchable, how many viewers are allowed, or what revocation can reverse after a viewer has learned/copied the result. `knowledge/passport/person-controlled-disclosure.md` and the post-exit cards prohibit ambient people search and default to deliberate presentation, but no positive Common-view journey reconciles that boundary. S31 is solely a refusal case.

**Violated invariant.** Common standing must be useful as a system-common discovery prior while not becoming anonymous publication, ambient dossier/people search, or an assurance bypass, and its complete surface must remain limited and meaningfully reversible.

**Counterexample.** An organization creates named accounts for thousands of operators, accepts click-through Advisory terms, and iterates participating identity identifiers. Every operator receives the same person-level value and public manifest, so the output is not “anonymous”; operationally it is an authenticated publication and people-ranking directory. Suspension cannot retract learned values or screenshots. The present text can also be read oppositely—as requiring subject-deliberate presentation to each viewer—which would make system-common discovery far narrower. Both comply with the written mode table.

**Why architecture entry is blocked.** Audience admission, identity surface, query authorization, indexing/search, caching, revocation, rate/scale controls, audit, and remedy are architecture boundaries. A system cannot implement Common standing until the concept decides the positive access flow.

**Smallest concept-level repair.** Define the participation grant and viewer class: who authorizes person-level Common derivation; whether access is pull, subject-presented, relationship-gated, or directory-like; whether target enumeration and reverse search are forbidden; class cardinality/scale assumptions; per-target access authority; expiry and revocation effect; and the irreversibility accepted after disclosure. Add at least one positive, useful Common-view scenario and one authenticated-publication abuse scenario. If no nonempty surface remains limited/reversible under copied information, demote Common standing to subject-presented or internal discovery rather than preserving an incoherent public role.

#### FR-B3 — “Residual amplification bound” lacks a canonical quantity, so class-wide availability is indeterminate

**Evidence.** `knowledge/trust/identity-and-influence-plurality.md:24,30,32,38` makes a demonstrated per-budget residual amplification bound determine the assurance branch and whether a proposition class is available. The protocol tests 1/10/100/1,000 unresolved identities, and the technology-limits card correctly denies Sybil prevention. Yet the canonical proposition fields at `knowledge/trust/reliance-proposition.md:21-39` contain no tolerated residual-influence field; the only tolerance appears later in `identity-and-influence-plurality.md:32`. “Largest supported aggregate influence or amplification bound” never defines the numerator, comparator, affected output, baseline identity influence, aggregation window, graph-family population, uncertainty/confidence treatment, or whether the bound concerns absolute score movement, relative rank, selection probability, total mass, or attacker benefit. S32 repeats “finite supported amplification bound” without resolving this.

**Violated invariant.** Unknown/unauthorized linkage must remain private while one public, predeclared structural rule makes class-wide availability/refusal determinate and states an honest maximum claim without pretending Sybil prevention.

**Counterexample.** For 100 accounts, one implementation reports a finite bound of `2` meaning twice one honest identity's total propagated mass; another reports `2` meaning two percentile points of rank movement; a third reports two additional selected subjects. All satisfy the words “finite amplification bound,” but the same proposition tolerance can accept or refuse them differently. A normalized output always has some finite numeric range, so “finite” alone can be vacuous.

**Why architecture entry is blocked.** The architecture must locate the measurement, evaluation evidence, policy comparison, monitoring breach, output envelope, and fail-closed transition. Those responsibilities cannot be assigned until the policy quantity exists conceptually. This does not require selecting a formula or numeric threshold.

**Smallest concept-level repair.** Add a technology-neutral `maximum tolerated residual influence` field to the canonical proposition/class contract. Define amplification as a relation among a declared attacker capability/budget, a named baseline/control, a named output harm or influence measure, graph-family scope, time horizon, and confidence/uncertainty envelope. Require both per-budget estimate and confidence ceiling; state which effects are bounded and which remain unbounded. Then make class availability compare like units. Keep formulas, datasets, thresholds, and identity protocols open.

### Majors

#### FR-M1 — “New-context return without linkage” is not a system-observable re-entry transition

**Evidence.** `knowledge/trust/re-entry-after-exit.md:22-26` defines a re-entry state machine and review authority. The branch at `:41` says Y is a new context and no link to exited X is asserted, inferred, warned about, or used. Yet the re-entry manifest at `:65` must name the prior exit epoch, and the policy assigns whitewashing review, notice, and remedy specifically because Y is a return. If the system can know that Y returns from X, it possesses some continuity relation; if it does not, it cannot enter the re-entry transition, consult X's exit epoch, or produce the required manifest. Voluntary private linkage at `:42` already provides the coherent continuity-known branch.

**Violated invariant.** State transitions and decision rights must depend only on facts the responsible authority is permitted to know and use; recovery, linkage, influence, and public continuity remain separate.

**Counterexample.** A person exits X and creates Y with no asserted or inferred link. RataHQ must either treat Y exactly as an ordinary new participant—in which case there is no re-entry proposal or X-aware manifest—or recognize the return, which is a scoped linkage fact and contradicts the branch premise.

**Why it matters for architecture entry.** Admission state, continuity evidence, manifest contents, reviewer visibility, notice routing, and whitewashing policy need a coherent owner. The surrounding public new-entry and residual-risk rules contain the harm, so this is a major rather than a separate blocker.

**Smallest concept-level repair.** Split the branch into (a) externally the same human but system-unlinked ordinary new participation, to which no X-aware re-entry state or manifest applies, and (b) continuity privately authenticated to a named authority while prohibited from graph/output/public use. Treat (b) as a narrowly scoped voluntary linkage with explicit authority, expiry, and noninterference. State which remedies remain available when the system cannot connect epochs.

#### FR-M2 — The semantic mutation suite is additive-contradiction blind while gates describe it as guarding contracts

**Evidence.** `scripts/check_scenarios.py:88-91` candidly says phrase guards are not broad review, but `:92-137` encodes positive substrings and `:174-188` merely checks their presence. `scripts/check_review_rectification.py` likewise verifies files, phrases, counts, hashes, and status axes. `scripts/test_rebase_checks.sh` rejects exact deletion/replacement mutants. `GATES.md:72-80,92-95,129-137` elevates those results to “semantic contracts ... guarded” and uses them as evidence that explicit contracts exist. The three temporary additive mutants above preserve required phrases while directly negating them; every relevant checker still passes.

**Violated invariant.** Gate evidence must not imply semantic enforcement or completion beyond what the executed check proves.

**Counterexample.** A scenario says both “the class is unavailable” and “the bound may remain undefined and the class may remain available.” The required phrase remains in the expected-state line, so the checker reports the semantic contract guarded. A policy can likewise add a reconstruction exception after the no-import sentence and retain a green rectification result.

**Why it matters for architecture entry.** These gates are the regression boundary for the concepts architecture will consume. False green evidence can preserve mutually exclusive policy after later edits, and the final-review checker can then validate an artifact over a semantically changed baseline.

**Smallest concept-level repair.** Either narrow gate language everywhere to “required textual anchors/inventory present,” or encode settled scenario outcomes in structured, exclusive fields with prohibited outcomes and contradiction checks. Add paraphrase/addition mutants, cross-card counterfactuals for the three blocker seams, and require human immutable review for semantic claims. Do not claim general semantic enforcement from substring tests.

### Minors

#### FR-m1 — A few gate statements overstate effectiveness and attack resistance relative to reasoned evidence

**Evidence.** `GATES.md:67-70` says governance “resists” malicious communities and captured incumbents; `:87-90` describes attack limits and per-budget bounds as explicit evidence; `README.md:26` advertises semantic regression mutations. The concept metadata is more honest: the relevant norms are reasoned, mechanisms are candidate or conceptually selected, and no field validation establishes resistance, effectiveness, fairness, enforceability, or a numeric bound.

**Violated invariant.** Stable norms, candidate mechanisms, and empirical validation must remain distinct.

**Why it matters.** The current wording can be read as evidence that the governance or influence mechanism works, rather than that a threat and refusal contract has been specified.

**Smallest repair.** Say “defines rules intended to address” or “threat-models” instead of “resists”; describe the tests as textual/declared-contract regression guards; reserve effectiveness, attack-bound, fairness, enforcement, and remedy claims for evidence that measures them.

### Notes

#### FR-N1 — The aggregate gate's current red state is honest

`bash scripts/test_all_gates.sh` fails because `review-evidence.json` is absent. G19 and G27 are unchecked. The wiring checker excludes the aggregate from its own dependency chain. I found no circular self-certification in the current wiring. This report must not be converted into green readiness evidence because it reports blockers.

#### FR-N2 — Most mechanism and evidence status is honestly bounded

Every concept card has separate normative-stability, mechanism-maturity, and evidence-level axes; none claims `architecture_ready`. Markov propagation is an unselected hypothesis, no-propagation and no-rating remain valid winners, formulas/protocols/storage/languages are open, and real governance legitimacy, recipient enforcement, comprehension, calibration, fairness, and attack performance remain later empirical gates. The overstatement in FR-m1 is localized rather than a wholesale status failure.

## Replay matrix — original 1,098-line review (27 items)

| ID | Current result | Evidence and substantive replay |
| --- | --- | --- |
| B1 | **Resolved** | `reliance-proposition.md:21-75` now supplies a canonical relational proposition, strict consequence classification, assurance mapping, refusal, anti-splitting, and affected-party fields. FR-B1 concerns reuse after this proposition exists, not its absence. |
| B2 | **Partially resolved** | Common, Purpose-relative, and Internal experiment modes have distinct universes and envelopes (`network-standing.md:19-31`). Common access/target mechanics and semantic reconstruction remain open (FR-B1/FR-B2). |
| B3 | **Resolved** | Curated, item-specific, frame-complete, rule-bound, and illustrative selection regimes now limit what may be concluded; completeness-fact authority and hidden-item counterfactuals are explicit. |
| B4 | **Resolved conceptually** | Constitutional constituency, ratification, delegation, separation, amendment, emergency limits, common-control treatment, appeal, and refusal now exist. Operational legitimacy remains correctly empirical. |
| M1 | **Resolved** | Bounded substantive assessment is the fourth output; rating only presents one output (`trust-outputs.md:37-45`). |
| M2 | **Resolved** | Ten semantic object classes, dependency roles, copy identity, and lifecycle propagation are explicit. |
| M3 | **Resolved** | Negative, cautionary, contradicted, disputed, missing, and resolved-unfavorable states have ordered nonnumeric roles and positive-walk exclusions. |
| M4 | **Resolved** | Semantic path composition now defines discovery barriers, direction, incompatibility, purpose intersection, cycles, hops, and consequential approval. S02 conforms. |
| M5 | **Resolved conceptually / empirically bounded** | Research attribution is narrowed; preregistered comparison can reject propagation; no-propagation is a winner. Utility and numerical bounds remain valid research work. |
| M6 | **Resolved** | Recipient-local update is separated from independent validation with exposure, treatment confounding, coercion, censoring, and external assessment. |
| M7 | **Partially resolved** | Authorized established common control and unresolved/unauthorized linkage are separated without forced disclosure. The residual bound deciding availability is undefined (FR-B3). |
| M8 | **Resolved conceptually** | Ordinary observable noninterference spans value, availability, confidence, explanation, timing, errors, refresh, and action; Restricted process is separate, narrow, reviewed, expiring, contestable, and non-standing. Test strength remains FR-M2. |
| M9 | **Partially resolved** | Continuing exit, surviving claims, no person discovery, contest, and re-entry branches exist. The no-link re-entry transition is epistemically inconsistent (FR-M1). |
| M10 | **Resolved** | Unknown/nonanswerable is not adverse, while a proportionate operational refusal requires alternatives, notice, impact review, contest, and remedy. |
| M11 | **Resolved conceptually / empirically bounded** | Technical, contractual, audit, and legal controls, downstream privity, sanctions, refusal, and remedy are distinct and candid about copying. Effectiveness remains empirical. |
| M12 | **Partially resolved** | Stale gates are historical and wiring is noncircular; the aggregate remains red pending review. Semantic guards remain phrase/addition blind (FR-M2). |
| M13 | **Resolved** | Registers say historical claims are asserted, not proved; unavailable pre-Git reviews are disclosed. All three extant rejection reports are preserved verbatim. |
| M14 | **Partially resolved** | S01-S33 cover the required attack inventory with eight fields. They omit a positive Common-view access contract, do not test Common reconstruction, and S33 inherits FR-M1. |
| M15 | **Resolved generally** | The five permission classes assign proposer, authorizer, veto, operator, reviewer, notice, appeal, emergency, and refusal. FR-M1 needs one re-entry state correction. |
| M16 | **Resolved** | Delivery modes, acknowledgement, transformation/delegation, notice failure, stale-unconfirmed state, fail-closed use, and liability are explicit. |
| MIN1 | **Resolved** | S27 provides a nonemployment, no-score, no-propagation mutual-aid journey; employment remains an edge. |
| MIN2 | **Resolved** | Graph coverage, observation coverage, source integration, disclosure scope, and profile satisfaction are distinct canonical dimensions. |
| MIN3 | **Resolved** | `trust-model.md:46` and status cards distinguish the knowledge foundation from the next conceptual-architecture phase. |
| MIN4 | **Resolved conceptually / empirically bounded** | Three presentation depths are bounded; exact form/placement must beat no-rating under comprehension, misuse, subgroup, and accessibility tests. |
| MIN5 | **Resolved** | Positive and negative cross-domain examples preserve useful discovery without transferring competence, standing, or a prior across related edges. |
| N1 | **Resolved** | Three independent status axes exist on every concept; none claims architecture readiness. |
| N2 | **Resolved** | Grid and Raya material is labeled lineage/consumer testimony rather than independent validation. |

Summary: 19 resolved, 3 resolved with an explicitly bounded empirical residual, and 5 partially resolved (B2, M7, M9, M12, and M14). The partial rows are not downgraded because a disposition register says “resolved”; they were replayed against current behavior.

## Replay matrix — 432-line follow-on review (8 items)

| ID | Current result | Evidence and substantive replay |
| --- | --- | --- |
| F1 | **Resolved** | Related/partial-overlap routes terminate at discovery; S02 carries no prior or conclusion; exact-replacement mutant is rejected. |
| F2 | **Partially resolved** | Hidden-link noninterference and deliberate assurance are coherent. The integrity side now depends on an undefined residual-amplification quantity (FR-B3). |
| F3 | **Resolved** | Outcome-independent frame membership, item-content authority, completeness-fact authority, and both hidden-item counterfactuals close the private-frame fork. |
| F4 | **Partially resolved** | Three consequence classes map exactly to three packages and Common is not formally exempt. FR-B1/FR-B2 show semantic reconstruction and access-surface bypasses remain. |
| F5 | **Partially resolved** | Wiring/aggregate circularity is fixed and the aggregate remains red. Phrase/mutation evidence still permits additive contradictions (FR-M2). |
| F6 | **Resolved for continuing exit** | Surviving public claims stay source-context-only and never recreate person standing/search/dossiers during exit. Re-entry has the distinct FR-M1 state issue. |
| N-F1 | **Resolved** | Superseded gate files are marked historical and excluded from current wiring. |
| N-F2 | **Resolved for baseline identity** | This review verified one exact clean commit and produced an external artifact. Because the verdict is Not ready, it cannot satisfy G19. |

## Replay matrix — 465-line immutable-baseline review (3 items)

| ID | Current result | Evidence and substantive replay |
| --- | --- | --- |
| IR-B1 | **Partially resolved** | Strict surface classification, named access, anti-splitting, and S31 were added. They close overt Common shortlist laundering but not semantic reconstruction (FR-B1) or the underdefined positive audience/target surface (FR-B2). |
| IR-B2 | **Partially resolved** | The absolute zero-multiplication promise was correctly limited to authorized established common control, and unresolved control now admits residual gain. The bound governing class availability lacks a canonical quantity (FR-B3). |
| IR-M1 | **Partially resolved** | Same-context, new-context, voluntary linkage, disputed linkage, recovery, prior claims, whitewashing, notice, remedy, and repeat exit are all named. The “without linkage” branch cannot be recognized as re-entry while honoring its own premise (FR-M1). |

## Scenario and mutation audit — S01 through S33

The checker confirms exact inventory, headings, eight nonempty fields, threat substrings, and ten field-local phrase sets. The matrix below assesses semantic content, not presence.

| Scenario | Conceptual result | Guard and residual false-positive/false-negative risk |
| --- | --- | --- |
| S01 Honest cold start | Coherent: bounded discovery, zero-start comparison, limitations, direct-evidence escape. | Inventory only; no counterfactual that Common access is positively admissible. |
| S02 Adjacent transfer | Coherent: related mapping enables evidence discovery only, no traveling prior. | Field-local phrases plus exact mutant; paraphrase/addition contradictions can pass. |
| S03 Surgeon/software | Coherent negative transfer example; separate evidence required. | Inventory/threat only. |
| S04 Famous but irrelevant | Coherent; popularity cannot substitute for proposition-relevant evidence. | Inventory/threat only. |
| S05 Legitimate unknown community | Coherent unknown-not-distrust and governance path. | Does not validate recognition legitimacy empirically. |
| S06 Malicious community | Coherent refusal/capture review. | No proof that the governance design resists a real coalition. |
| S07 Sybil farm | Canonical authorized-vs-unresolved branch is correct. | Guard checks phrases; inherits undefined amplification semantics (FR-B3). |
| S08 Reciprocal collusion | Coherent concentration/common-control suspicion without automatic guilt. | No quantitative or coalition-diversity test. |
| S09 Anchor capture | Coherent suspension/review/rollback contract. | Governance effectiveness remains empirical. |
| S10 Context laundering | Coherent semantic and purpose containment. | Threat substring/inventory; no generalized path generator. |
| S11 Revoked source | Coherent lifecycle propagation and re-derivation. | No executable dependency-state model; conceptually adequate. |
| S12 Disagreement/retaliation | Coherent plural claims, dispute state, anti-retaliation process. | Enforcement remains field evidence. |
| S13 Pseudonymous contributor | Coherent pseudonym rights and non-linkage non-suspicion. | Does not independently resolve FR-B3. |
| S14 Recipient misuse | Coherent duties, privity, breach, suspension, remedy, and technical limits. | Does not prove covert use detection or remedy effectiveness. |
| S15 Direct-experience replacement | Coherent provisional prior and local update; portability separately governed. | Correction speed and retaliation resistance remain empirical. |
| S16 Favorable subset | Coherent selection-regime and two hidden-frame counterfactuals. | Strongest field guard; still positive-substring based and additive blind. |
| S17 Protected input | Coherent observable noninterference plus separate Restricted process. | Exact phrase guard; does not test timing/cache/query side channels. |
| S18 Exit with surviving claims | Coherent no person output/search/dossier; source claim survives narrowly. | Exact phrase guard; continuing-exit only. |
| S19 Pseudonym/shared influence | Coherent noninterference and class-wide rule. | Guard cannot define the quantity used by the rule (FR-B3). |
| S20 Copied evidence | Coherent canonical dependency identity; no multiplication. | No automated graph-shaped copy/correction mutant. |
| S21 Composed mappings | Coherent path-level refusal and no route laundering. | No arbitrary composition generator; one written trace. |
| S22 Captured coalition | Coherent common-control aggregation, refusal, and appeal. | Does not demonstrate capture resistance. |
| S23 Manufactured experience | Coherent local-update vs independent-validation separation. | Causal/treatment tests remain empirical. |
| S24 Safety-critical unknown | Coherent non-adverse epistemic status plus proportionate refusal/alternative/remedy. | No domain validation. |
| S25 Notice failure | Coherent fail-closed stale/unconfirmed state and downstream duties. | Delivery/enforcement effectiveness remains empirical. |
| S26 Protected collective | Coherent group/individual/third-party authority separation. | No executable disclosure-composition counterfactual. |
| S27 Nonemployment/no-score | Coherent and important proof that rating/propagation can be refused. | Inventory only. |
| S28 Bad prior correction | Coherent conceptual trajectory and anti-retaliation requirements. | No correction-rate evidence; honestly deferred. |
| S29 Disconnected graph | Coherent: direct evidence and assessment can proceed without standing. | Inventory only. |
| S30 Compound attack | Broadly coherent refusal across Sybil, copied evidence, mapping/anchor capture, selection, recombination. | Guard checks required phrases; inherits FR-B1/FR-B3 and cannot prove end-to-end exclusivity. |
| S31 Common shortlist laundering | Correctly refuses visible Common ordering/prefilter and applies strictest-factor anti-splitting. | False negative: same ordering may be reconstructed from permitted common objects/anchors/method; additive mutant passes (FR-B1). |
| S32 Residual Sybil budget | Correctly denies zero gain/Sybil-proof claims and tests several budgets. | False positive: “finite bound” is undefined; explicit “need not define/report it” additive contradiction passes (FR-B3/FR-M2). |
| S33 Re-entry | Covers same context, new context, voluntary/disputed linkage, recovery, consent/standing, claims, notice, remedy, repeat exit. | False positive: no-link branch is unobservable; additive restoration contradiction passes (FR-M1/FR-M2). |

## Executable mutant and guard-family audit

| Family | What it really guards | False-positive risk | False-negative risk |
| --- | --- | --- | --- |
| `okf_lint.py` | Frontmatter, types/status vocabularies, links, index coverage, structural house rules. | A semantically contradictory card can be structurally valid. | Low for declared syntax; none claimed for concepts. |
| `test_okf_lint.sh` | Linter fixture behavior. | Does not enlarge semantic coverage. | Low within fixtures. |
| `check_rebase.py` | 36-card inventory and configured job-first phrase leaks. | New employment-first semantics using different words or files can pass. | Exact configured leaks are caught. |
| Scenario inventory/schema | Exact S01-S33 names and eight one-line fields. | Any nonempty or self-negating field passes. | Renamed but semantically equivalent scenarios fail inventory. |
| Scenario threat inventory | Global presence of threat substrings. | Phrase can appear in the wrong scenario or a negated sentence. | Synonyms can fail. |
| Ten field-local contracts | Required substrings in named fields. | Additive contradiction, hedging, undefined term, and circular definition pass; demonstrated. | Semantically equivalent paraphrases fail. |
| Scenario mutants: related-prior, hidden-link, completeness leak, protected penalty, exit discovery, discovery laundering, perfect-Sybil, re-entry resurrection | Exact replacement/deletion of selected canonical phrases. | Equivalent harmful wording or appended exceptions pass. | Harmless wording edits can fail. |
| Policy mutants: Common assurance exemption, zero-gain overclaim, recovery-as-graph-authority | Removal/replacement of selected sentences. | Semantically equivalent exception elsewhere passes; reconstruction mutant passes rectification. | Benign restructuring can fail. |
| `check_review_rectification.py` | Required files, phrases, headings, report hashes/counts, reconciliation IDs, metadata axes. | Green “SHAPE” can coexist with direct contradictions; demonstrated. | Equivalent contract without expected phrase can fail. |
| `check_gate_wiring.py` | Current/historical markers, declared dependencies, noncircular aggregate wiring, final-review hook. | A noncircular chain can cite weak or false evidence. | Low for graph wiring. |
| `check_final_review.py` | Artifact identity/hash/path, declared exact commit, verdict grammar, blocker count, clean/status metadata. | Cannot judge whether report reasoning or replay is valid; a polished bad report can verify. | Correct reports with unexpected formatting may fail. |
| `test_all_gates.sh` | Transitive execution of current component checks plus final-review artifact and gate state. | Once supplied a structurally valid but conceptually weak review, inherits all upstream false positives. | Current absence of evidence correctly fails. |

The suite is valuable as a regression alarm and inventory checker. It is not a semantic theorem prover, and its own code mostly says so. The risk is the stronger language used in gate evidence and the lack of additive/adversarial counterfactuals at the newly repaired seams.

## Cross-card consistency matrix

| Seam | Consistent core | Residual conflict or ambiguity | Judgment |
| --- | --- | --- | --- |
| Proposition | One canonical relational object; strictest consequence factor; anti-splitting; refusal. | Residual-influence tolerance is not a canonical like-unit field. | **Blocker: FR-B3.** |
| Consequence / assurance | Exactly three classes and three packages; controls do not lower inherent class; prohibited is a disposition. | Common access mechanics and reconstruction can evade the intended boundary without formally changing class. | **Blockers: FR-B1/FR-B2.** |
| Common standing | Common universe, one value, no private input, system-scale monitoring, low-consequence purpose. | Audience admission, target discovery, per-target authority, cardinality, revocation, and copying/reversibility are not determinate. | **Blocker: FR-B2.** |
| Recipient projection | Recipient roots, direct experience, purpose, assurance, noncomparability are clear. | Fresh derivation can reproduce the forbidden Common value/order from the same ingredients. | **Blocker: FR-B1.** |
| Identity / influence | Authorized common control counts once; hidden links noninterfere; structural rules are uniform; no Sybil-proof claim. | “Amplification bound” has no canonical quantity or comparison semantics. | **Blocker: FR-B3.** |
| Lifecycle / re-entry | Exit, surviving claims, same-context return, scoped linkage, dispute, recovery, whitewashing, notice, remedy, repeat exit are covered. | A system cannot recognize an X→Y return while asserting no link is known or used. | **Major: FR-M1.** |
| Privacy / noninterference | Ordinary observable equivalence is strong; Restricted process is separate, narrow, reviewed, expiring, appealable, and non-standing. | No direct conceptual contradiction found. Probing resistance remains empirical. | **Consistent.** |
| Semantics / dependencies | Object roles, canonical copy identity, lifecycle propagation, negative roles, mapping algebra, discovery barriers are coherent. | No unresolved architecture-entry defect found. | **Consistent.** |
| Governance | Constituency, delegation, separation, common control, amendment, emergency, appeal, terminal refusal, five permissions. | “Resists capture” wording exceeds reasoned evidence. | **Concept consistent; minor status wording.** |
| Rating | One-output presentation, no fusion, no whole-person constructs, three depths, no-rating baseline. | Exact form/comprehension/calibration properly empirical. | **Consistent and bounded.** |
| Edge applications | Employment and ESCO remain a bounded application/vocabulary pack; S27 proves nonemployment/no-score use. | No job-first leakage found. | **Consistent.** |

## Status-honesty audit

The repository generally distinguishes three propositions correctly:

- **Stable or agreed norms:** person-not-score, bounded proposition, authority separation, identity plurality, noninterference, refusal, exit, and contest.
- **Candidate or conceptually selected mechanisms:** Common standing, structural influence caps, semantic routing policies, Markov and alternative propagation, rating forms, assurance delivery controls.
- **Empirical claims not yet established:** usefulness against baselines, calibration, attack gain, fairness/disparate impact, governance legitimacy/capture resistance, viewer comprehension, remedy effectiveness, recipient compliance, and privacy side-channel resistance.

I found no card that marks itself architecture-ready, field-tested, independently replicated, Sybil-proof, perfectly private, universally fair, or technically enforceable. The Markov card and falsification protocol appropriately allow no propagation. The rating cards allow no rating. The technology-limits card rejects one-human-one-node, truth-from-signatures, remote recall, and universal semantics.

The overstatements are the sentences identified in FR-m1: most importantly `GATES.md:67-70` saying the governance contract “resists” malicious/captured actors, and gate descriptions that call substring assertions semantic guards. Those sentences should be read as intended design coverage, not established effectiveness. They do not justify a favorable readiness verdict.

## Serious hypotheses tested and rejected (non-findings)

1. **Hidden universal human-worth score.** Rejected. Ledger, graph, four outputs, and presentation are separate; cross-domain totals and whole-person constructs are forbidden.
2. **Job market secretly remains the core.** Rejected. Employment is consistently an application edge; S27 and mutual-aid examples exercise the substrate without hiring or a score.
3. **Discovery edges launder a substantive prior.** Rejected for the declared semantic algebra. Related/prerequisite/partial-overlap edges terminate at discovery and S02 conforms.
4. **Copied evidence multiplies independence.** Rejected. Copies retain canonical upstream dependency and controlling source; correction/revocation follows dependency roles.
5. **Endogenous direct experience validates the prior.** Rejected. Local update and independent validation are distinct; treatment, exposure, coercion, and censoring are explicit confounders.
6. **Anchor or mapping capture self-legitimizes through graph weight.** Rejected conceptually. Mandates root in the charter, powers are separated, common control is aggregated, and capture can suspend/refuse. Real resistance is not yet validated.
7. **Hidden input changes ordinary availability or explanation.** Rejected at the normative level. Noninterference includes value, confidence, eligibility, availability, errors, timing, refresh, and action. Restricted process is separate and cannot alter standing.
8. **Adverse/conflict material becomes arbitrary negative mass.** Rejected. Six states have ordered nonnumeric roles and positive-walk exclusions.
9. **Evidence sufficiency determines favorability.** Rejected. Sufficiency is an answerability gate; the accountable assessment owns the conclusion.
10. **Rating fuses all outputs or creates a fifth inference.** Rejected. A rating presents exactly one output and points to the assessment when it displays a substantive conclusion.
11. **Recipient duties are misrepresented as technical prevention.** Rejected. The cards explicitly acknowledge screenshots, transcription, human memory, covert decisions, weak privity, and jurisdictional limits.
12. **Lifecycle delivery assumes notice succeeds.** Rejected. Failed notice and stale-unconfirmed states are first-class and can fail closed.
13. **Continuing exit leaves a person dossier.** Rejected. Passport, standing, recipient projection, rating, people search, cross-claim search, and dossier end; public claims remain only in their source context.
14. **Pseudonym non-linkage is treated as suspicion.** Rejected. Non-linkage cannot lower standing, confidence, eligibility, or access; unresolved integrity uses class-wide rules.
15. **The repository promises Sybil prevention.** Rejected. It explicitly accepts residual risk and prohibits “Sybil-proof” claims. FR-B3 concerns the meaning of the bounded residual, not an absolute promise.
16. **A disconnected graph blocks strong direct evidence.** Rejected. S29 permits sufficiency and assessment while standing is unavailable.
17. **ESCO is a universal ontology or competence proof.** Rejected. It is a versioned occupational pack and containment aid; possession of an ESCO concept proves nothing about a person.
18. **Architecture technology is smuggled in.** Rejected. No database, ledger technology, language, identity provider, credential protocol, selected formula, or presentation form is mandated.

## Architecture-entry decision

**Verdict:** Not ready.

**Finding counts:** 3 Blockers, 2 Majors, 1 Minor, 2 Notes.

No major is safely bounded outside the entry contract. FR-M1 controls which lifecycle state and authority an architecture must represent. FR-M2 controls whether the evidence used to close future architecture-entry gates can detect mutually exclusive policy. FR-m1 may be repaired as editorial/status precision and does not itself block entry.

### Exact repair order

1. **Close Common semantic reconstruction (FR-B1).** Decide which public objects, anchors, cohort definitions, and methods a material/high recipient may reuse, and define equivalence/proxy behavior.
2. **Define the positive Common access surface (FR-B2).** Specify participation grant, viewer admission, target discovery/search, scale, per-target authority, expiry/revocation, irreversibility, and remedy; prove one nonempty limited/reversible journey or demote the mode.
3. **Define residual amplification semantically (FR-B3).** Add like-unit tolerance to the canonical proposition/class and define capability, baseline, effect measure, graph/time scope, and uncertainty; keep formulas and values open.
4. **Repair the re-entry state model (FR-M1).** Distinguish system-unlinked ordinary new participation from privately continuity-authenticated re-entry and assign manifests/remedies accordingly.
5. **Repair or narrow semantic gate claims (FR-M2).** Add exclusive structured outcomes, prohibited results, additive/paraphrase mutants, and cross-card counterfactuals, or label the checks strictly as shape/inventory evidence.
6. **Correct status wording (FR-m1).** Replace effectiveness/attack-resistance language with threat-model/contract language until empirical evidence exists.

### Exact re-review scope

Because the blockers cross the main trust spine, the next review must use a new exact clean commit and reread, at minimum:

- `knowledge/trust/reliance-proposition.md`, `trust-model.md`, `trust-outputs.md`, `network-standing.md`, `recipient-relative-trust.md`, `bounded-substantive-assessment.md`, `recipient-assurance-and-remedy.md`, `identity-and-influence-plurality.md`, `propagation-falsification-protocol.md`, `re-entry-after-exit.md`, `nonparticipant-and-post-exit.md`, `visibility-and-derivation-authority.md`, and projection lifecycle;
- person-controlled disclosure, identity plurality/linkage, living passport, decision rights, constitutional governance, semantic object/dependency, semantic routing/path composition, rating principles/form, product boundary, edge application, and job-market boundary;
- S01, S07, S14, S17-S20, S22, S25, S29-S33 plus every added positive/negative Common-access and reconstruction scenario;
- `check_scenarios.py`, `check_review_rectification.py`, `test_rebase_checks.sh`, `check_gate_wiring.py`, `check_final_review.py`, `test_all_gates.sh`, root gates, changed leaves, and every new semantic mutant;
- all 27 + 8 + 3 replay items, with particular replays of original B1/B2, M7-M9, M11-M16; follow-on F2/F4/F5/F6; and IR-B1/IR-B2/IR-M1.

The re-review must re-run the complete deterministic suite, rerun additive and paraphrased contradictions, verify the exact commit and clean status before reading, and refuse readiness if any architecture-shaping decision remains implicit. If conceptual repairs touch unrelated cards or gate claims, those changed files and their dependency neighborhood join the scope.

## Final confidence and limits

Confidence is high in the textual and state-model findings because each has a current cross-card counterexample and, for FR-B1/FR-M2, a passing additive mutant. Confidence is high that the original semantic-object, routing, disclosure-selection, governance-root, noninterference, copied-evidence, output-separation, recipient-duty, and continuing-exit defects are materially repaired. Confidence is medium in the severity boundary between FR-B2 and a major because a deliberately narrow subject-presented Common mode could resolve it cheaply; it remains a blocker now because the architecture cannot infer that narrowing from the text. Confidence is necessarily low in any claim of real usefulness, calibration, fairness, attack resistance, privacy resistance, governance legitimacy, recipient compliance, or remedy effectiveness: the repository honestly contains no empirical evidence sufficient to establish those outcomes.

This verdict does not say RataHQ cannot work. It says the present foundation still admits materially different conforming systems at three consequential seams. Resolving those seams is conceptual work, not implementation detail, and should precede conceptual architecture.
