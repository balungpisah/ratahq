# RataHQ OKF 0.2 — independent cold adversarial conceptual review

## Verification header

| Item | Verified value |
| --- | --- |
| Repository | `/Users/laptopdp/Developer/sabrang/ratahq` |
| Immutable target | `afed716db2b84404a466b4a267a382c92a981140` |
| `HEAD` before substantive reading | `afed716db2b84404a466b4a267a382c92a981140` |
| Worktree before substantive reading | Clean; `git status --porcelain=v1` produced no output |
| Review date | 2026-08-27, Asia/Jakarta |
| Immutable export | `/tmp/ratahq-afed716-review.kA6F4Q` |
| Tracked files read | 113 |
| Tracked lines read | 10,342 |
| Concept cards read | 78, totaling 4,689 lines |
| Scenarios read | 37, S01–S37 |
| Preserved rejection reports read | 5, totaling 2,824 lines: 1,098 + 432 + 465 + 385 + 444 |
| Reconciliation registers read | 6 current/historical registers plus the 36-row trust-rebase register |
| Gate documents read | Root `GATES.md` plus all 13 files below `gates/` |
| Scripts read | 9: six Python and three shell files |
| Repository mutation | None; all experiments were made under `/tmp/ratahq-afed716-mutants.xf5WQd` |

The hard precondition was checked before substantive reading. The exact commands were:

```text
git rev-parse HEAD
git status --porcelain=v1
```

The first returned the exact target commit and the second returned no output. The reviewed corpus was then exported with `git archive` into a fresh temporary directory. No review experiment ran against the repository checkout.

The reading scope included every tracked file at the target: README, PLAN, GATES, index, log, manifest, all concept cards, all five preserved reports, every reconciliation and lineage card, the Grid consumer testimony, every current and historical gate, and every script. Earlier dispositions and green checks were treated as claims to replay, not authority.

## Reconstructed north star and conceptual model

The north star is: **trust earned somewhere should help a person begin somewhere new**.

RataHQ is a global-within-one-system trust substrate. “Global” means that a governed, commonly authorized ledger and typed graph may span communities and application surfaces in the same system. It does not mean universal semantics, a public people directory, one identity, one total rank, or a portable judgment of human worth.

The end-to-end model is:

1. A requester first states one bounded reliance proposition: relying party, entrusted party, entrusted act, expected behavior, protected resource, beneficiaries and harmed parties, conditions, domain concepts, time, reversibility, residual-influence tolerance set, consequence class, and exact decision informed.
2. Constitutional governance and the decision-rights matrix separately authorize admission, retention, derivation, disclosure, and explanation. Missing authority ends in refusal rather than inferred permission.
3. A durable ledger retains typed semantic objects and their dependencies: Event, Observation, Claim, Artifact, Credential, Assessment, Trust assertion, Policy event, Mapping, and Derivation. It stores no authoritative reputation balance.
4. A typed graph is derived only after lifecycle, identity, authority, privacy, semantic-path, dependency, and proposition eligibility are applied. Ontology determines where a path may travel; an empirically selected method may later estimate how far.
5. Four outputs remain distinct: Common standing, recipient-relative trust, evidence sufficiency, and bounded substantive assessment. A rating can present exactly one output; it cannot fuse them or author a fifth inference.
6. Common standing is a narrow system-common orientation result available only through a subject-presented, per-target, expiring grant to one named Advisory viewer. It is not searchable, enumerable, bulk-published, or usable for material filtering.
7. Material-controlled and high-consequence recipient derivations must be independent of Common both at runtime and throughout candidate generation, selection, tuning, validation, and approval.
8. Portable trust is a cold-start prior. Relevant direct experience may replace it locally, but recipient treatment is not independent validation of the prior.
9. Exit ends person-level passport, standing, search, and dossier behavior. A continuity-aware return is a new epoch; a system-unlinked context is ordinary admission, not a secretly X-aware re-entry state.
10. Recipient receipt carries assurance, purpose, retention, transformation, notice, audit, contest, and remedy duties. RataHQ remains honest about copying, human memory, enforcement gaps, notice failure, and irreversibility.

The job-market passport conforms as one edge application. Employment does not define the core vocabulary, and RataHQ does not become the hiring authority or a universal employability ranker.

## Verdict

**Ready with bounded nonblocking architecture/research gates.**

I found **0 Blockers, 0 Majors, 2 Minors, and 2 Notes**.

The two d97594f blockers are conceptually repaired. The Common-independence contract now distinguishes runtime deletion from development causality, assigns Common-blind selection and review, records actor/candidate/exposure lineage, permits coincidental equality only through independent precommitment, and fails closed on missing or uncertain lineage. The residual-influence contract now requires a pre-result material-harm inventory, one like-unit tolerance and conservative ceiling per applicable effect, separate subgroup/boundary treatment, no aggregate offset, and strictest-effect class failure.

The word “ready” here is deliberately narrow. It means conceptual architecture can assign module responsibilities and technology-neutral interfaces without inventing a missing authority, eligibility, or failure rule. It is not empirical proof of usefulness, fairness, privacy, Sybil resistance, enforcement, notice, remedy, legitimacy, comprehension, or field performance.

## Severity definitions

- **Blocker:** an unresolved concept, authority, eligibility, or precedence decision that permits materially incompatible conforming architectures or makes a core invariant non-testable.
- **Major:** a significant conceptual defect with real harm or integration impact. With no Blockers, a Major is nonblocking only if its ownership and failure boundary are already assigned outside conceptual-architecture entry.
- **Minor:** a localized inconsistency, stale count, or checker-claim defect that does not alter architecture responsibilities.
- **Note:** a verified limitation or empirical obligation that is not itself a conceptual defect.

There are no remaining Majors to bound outside entry. The nonblocking gates later in this report are mechanism, governance-operation, research, and field-evidence gates, not unresolved conceptual responsibilities.

## Findings

### MIN-1 — The stress-suite frontmatter understates the current scenario inventory

**Invariant.** Completion and inventory language should identify the artifact actually reviewed.

**Evidence.** `knowledge/trust/stress-scenarios.md` contains and the checker recognizes S01–S37, but its frontmatter description still says “Thirty-five structured journeys.” The terminal paragraph correctly says “The thirty-seven authored scenarios.” README, PLAN, GATES G14/G18, the index, and the checker all use 37.

**Counterexample.** A catalog consumer reading only frontmatter reports 35 scenarios while the canonical checker and content report 37. A completeness dashboard could therefore display stale inventory even though no scenario is missing.

**Architecture-entry impact.** None. Scenario identity, content, and acceptance semantics remain determinate; only metadata is stale.

**Smallest conceptual repair.** Change the description to “Thirty-seven structured journeys…” and add a fixture that compares the numeric description, if retained, with the discovered scenario count.

### MIN-2 — G10's local textual check does not cover the complete concept set claimed by the gate

**Invariant.** A local gate's CHECK should cover the concepts named in that gate, even when another gate redundantly covers them.

**Evidence.** G10 claims separation of ledger, typed graph, Common standing, recipient-relative trust, evidence sufficiency, and bounded substantive assessment. Its `rg` pattern searches for `Trust ledger|Typed trust graph|Network standing|Recipient-relative trust|Evidence sufficiency` and omits `Bounded substantive assessment`. G23 and `check_review_rectification.py --check objects` independently require the assessment card, so the aggregate corpus does not lose the output.

**Counterexample.** Removing the assessment phrase from the trust spine can leave G10's own CHECK green, although G23 would later fail. The evidence sentence under G10 is stronger than the local command alone proves.

**Architecture-entry impact.** None. The four-output model is explicit and redundantly guarded elsewhere.

**Smallest conceptual repair.** Add `Bounded substantive assessment` to G10's pattern and change “All five canonical concepts” to wording consistent with its six layers and four outputs.

### N-1 — Textual checks remain intentionally additive-contradiction blind

**Invariant.** Automated results may establish structure and exact regression alarms, not semantic consistency.

**Evidence.** Baseline tools explicitly disclaim semantic proof. In a temporary copy I added direct contradictions allowing a memorized public Common method after nominal role rotation, post-result immateriality, aggregate substitution for boundary populations, and favorable-measure retention. Both the scenario checker and rectification checker still passed.

**Counterexample.** The exact harmful additions are detailed in the checker/mutant audit. Equivalent paraphrases and cross-card additions remain outside the string matchers.

**Architecture-entry impact.** None while G19 remains an actual immutable human review and future changes repeat semantic review. It would become a blocker only if a later process treated green textual output as semantic proof.

**Smallest conceptual repair.** No broad parser is required now. Preserve the human semantic gate, add exact mutants only as regression alarms, and never upgrade their claim.

### N-2 — The positive Common surface is coherent but deliberately narrow and may prove sparse

**Invariant.** A nonempty Common mode must not be widened merely to make deployment easier.

**Evidence.** S34 supplies a coherent surface: external introduction, subject-presented grant, named viewer, low-sensitivity content, supervised and reversible activity, no material opportunity, finite budgets, no search, and honest non-recall limits. S31 and S35 close shortlisting and publication laundering.

**Counterexample tested.** Making Common searchable, enumerable, account-gated, reusable, or a preliminary material filter triggers refusal. Calling copied data reversible does not lower consequence.

**Architecture-entry impact.** None. Architecture may discover that few real surfaces qualify; refusal is the specified outcome.

**Smallest conceptual repair.** None. Treat field scarcity as evidence about product usefulness, not permission to weaken the class.

## Focused new-repair audit

### Common independence and design-selection lineage

| Required seam | Audit result | Counterfactual result |
| --- | --- | --- |
| Exact relevant-Common boundary | Determinate enough for architecture. Person-level values, order, availability, cohorts, class-specific anchors/seeds, tuned methods/parameters, cached paths, thresholds, and reconstructive aggregates are relevant. Independently public source objects and general algorithm descriptions are not automatically tainted. | A public artifact becomes disqualifying when it is used as an equality target, calibration oracle, candidate objective, or shortcut for the overlapping decisional prior. |
| Causal counterfactual | Two obligations are explicit: runtime removal and development/selection two-world judgment. | Same runtime dependencies can pass runtime deletion but fail when Common changed candidate generation, choice, tuning, stopping, validation, or approval. |
| Precommitment start | Lineage begins before candidate generation or relevant-Common access; blindness runs from before precommitment through approval. | Prior exposure is recorded and cannot be cured by later deletion or personnel rotation. |
| Candidate lineage | Candidate families, configuration space, datasets, objectives, metrics, stopping, tie-breaks, comparisons, rejected candidates, and manual adjustments are recorded. | A sole surviving method after exposed narrowing is still Common-informed; a blind selector does not cleanse exposed candidate generation. |
| Actor lineage | Proposers, implementers, evaluators, selectors, approvers, reviewers, and their exposure are recorded. | A Common-exposed actor may implement only a nondiscretionary precommitted specification; it may not choose, tune, rank, reject, approve, or materially adjust. |
| Who may observe Common | Common operators may operate Common and publish general documentation; overlapping selector and reviewer must remain blind to relevant Common. | Publication is not a laundering exception. The use and specificity of the public artifact control, not the word “public.” |
| Common-blind selection/review | Explicit and independently reviewable. | Unknown, incomplete, contradictory, expired, or materially exposed lineage makes the whole overlapping derivation class unavailable. |
| Coincidental equality | Permitted only when independent lineage establishes the procedure; equality itself proves nothing. | A precommitted independent method can equal Common; deliberate equality seeking cannot. |
| Human memory and role rotation | Human memory can be an exposure and unrecorded memory is not proof of blindness. Changing personnel after selection does not cure the version. | A genuinely fresh blind team may create a new version; it cannot retroactively cleanse the old one. |
| Information barrier observability | The concept requires dated precommitments, exposure records, candidate/evaluation lineage, independent replication where useful, and a two-world judgment. It does not claim perfect lie detection. | If the reviewer cannot establish the boundary, the result is unavailable rather than presumed independent. |
| Lifecycle | Later evidence suspends the version, preserves audit/contest, notifies recipients by consequence, and requires a fresh derivation or refusal. | Runtime cleanup after discovery is insufficient. |

Conclusion: no Common-independence blocker remains. The concept assigns the required responsibility boundary without selecting a workflow engine, provenance technology, or personnel system.

### Residual-influence completeness contract

| Required seam | Audit result | Counterfactual result |
| --- | --- | --- |
| Complete material-harm inventory | Derived before results from protected resources, beneficiaries, harmed parties, exact decision, alternatives, allocation rule, scale, time, and downstream exposure. | A favorable metric cannot define the harm set after results. |
| Affected and omitted populations | Explicitly includes omitted, displaced, never-inspected, subgroup, and boundary populations. | Whole-population improvement cannot erase a materially harmed subgroup. |
| Materiality | Defined by capacity to materially change treatment, opportunity, reputation, privacy, safety, access, rank at a consequential boundary, selection/exposure, resource distribution, or decision. | A known directional but unmeasurable effect remains material and unbounded. Difficulty is not an immateriality reason. |
| Per-effect units | Every applicable effect has its own measure, unit, tolerance, and conservative upper confidence ceiling. | Standing displacement passing cannot cure rank displacement or selection probability failure. |
| Immaterial/not-applicable review | Requires proposition-specific reason, affected parties, evidence, reviewer, expiry, and reopen condition. Whole-set N/A is limited to no identity-dependent graph influence. | Pre-result governance judgment remains contestable; post-result evaluator relabeling is prohibited. |
| Authority separation | Risk-policy authority owns inventory/tolerances; affected-party representatives challenge omissions; independent reviewer attests; evaluator estimates but cannot alter measures; operator compares like units. | The evaluator cannot choose a favorable measure after observing results. |
| Temporal order | Inventory, materiality dispositions, measures, and tolerances precede results. | A newly discovered effect suspends the class and gets a prospective version; the same run cannot invent a convenient threshold. |
| No aggregation offset | Unlike units remain separate; no weighted average, composite, normalization, or favorable aggregate can offset failure. | One failed or absent dimension rejects the class. |
| Joint envelopes | Allowed only while publishing a separate conservative ceiling and like-unit tolerance for each material effect and preserving the worst-dimension result. | A joint wrapper cannot hide marginal, subgroup, boundary, or interaction effects that are themselves material. |
| Strictest-effect failure | Availability is conjunctive. Omitted, stale, incomparable, outside-envelope, breached, unknown, or materially unbounded effects suspend the whole class. | S37 correctly fails when standing passes, rank fails, and selection probability lacks a ceiling. |
| Monitoring and new harms | Same per-measure rules apply in monitoring; scale/surface/new-harm change suspends and versions the class. | Later discovery does not backfill legitimacy into the earlier run. |

The phrase “reasonably complete” does not authorize conforming measure shopping when read with the operative definition: an effect capable of material decision change is material, a known directional unestimated effect is unbounded, and omitted material effects make the class unavailable. The residual risk is governance capture or mistaken judgment, which the concept candidly cannot prove away. Domain-specific harm elicitation, materiality thresholds, measures, numeric tolerances, confidence procedures, datasets, and monitoring are valid later policy/research choices because ownership and fail-closed behavior are already assigned.

## Prior-review replay matrices

### Original preserved review: 27 items

| Item | Current disposition | Reopening audit |
| --- | --- | --- |
| B1 canonical reliance proposition | Resolved | Canonical fields, field-to-policy effects, classification, tolerance set, and refusal are explicit. |
| B2 standing modes/privacy | Resolved | Three noninterchangeable modes; Common access, material independence, and exit are determinate. No repair reopened mode collapse. |
| B3 favorable selective disclosure | Resolved | Curated/frame-complete/rule-bound/illustrative regimes, fixed frame, and completeness-fact authority survive. |
| B4 circular governance | Resolved conceptually | Constituency, ratification, charter, separation, common-control analysis, amendment, appeal, and terminal refusal terminate authority. Field legitimacy remains unproved. |
| M1 missing assessment output | Resolved | Bounded substantive assessment is the fourth output; rating only presents it. |
| M2 missing object/dependency types | Resolved | Ten semantic object roles plus runtime and design-selection dependencies are explicit. The new lineage repair deepens rather than reopens it. |
| M3 negative/conflicting semantics | Resolved | Six states, ordered nonnumeric roles, and positive-walk exclusions remain consistent. |
| M4 mapping composition | Resolved | Direction, purpose intersection, discovery terminals, incompatibility, hops, cycles, and path approval align with S02/S21. |
| M5 research/falsification honesty | Resolved conceptually; empirical gate remains | Source/synthesis/intuition labels and rejection protocol allow no propagation. |
| M6 endogenous direct experience | Resolved | Exposure, treatment, censoring, and independent validation remain separate. |
| M7 pseudonyms versus Sybil influence | Resolved conceptually | Deliberate established control and uniform unresolved-control envelopes are separate; new multi-measure repair closes the last reopened seam. |
| M8 protected-input side channels | Resolved conceptually | Ordinary observable noninterference and separate Restricted process remain intact. Empirical side-channel testing remains. |
| M9 ambient post-exit dossier | Resolved | No passport, standing, rating, search, cross-claim search, or dossier; public claims remain source-context only. |
| M10 unknown/not-answerable harm | Resolved as policy | Epistemic state and proportionate operational response remain distinct with alternatives, notice, review, and remedy. |
| M11 recipient recombination | Bounded, enforcement-dependent | Assurance packages, privity, sanction, and refusal assign responsibility; copying and remedy effectiveness remain empirical. |
| M12 stale/structural gates | Resolved procedurally | Historical gates are marked; current runner is noncircular and remains red pending G19. MIN-2 is only a redundant local-pattern gap. |
| M13 historical honesty | Resolved | Registers say “asserts” and “does not prove”; all extant rejection reports are preserved by exact hash/count. |
| M14 weak stress suite | Resolved as scenario inventory | S01–S37 cover all required families. MIN-1 is stale metadata, not missing coverage. |
| M15 absent decision rights | Resolved | Full five-permission role, precedence, special Common, residual, and re-entry applications exist. |
| M16 delivery failure | Resolved | Delivery modes, acknowledgement, notice failure, stale state, fail-closed use, delegation, and liability are explicit. |
| MIN1 job-first core | Resolved | S27 and the mutual-aid example are nonemployment; employment is confined to the edge card. |
| MIN2 overloaded coverage | Resolved | Graph coverage, observation coverage, source integration, disclosure scope, and profile satisfaction are canonical. |
| MIN3 architecture/readiness ambiguity | Resolved | Knowledge foundation, conceptual model, conceptual architecture, production architecture, and evidence axes are separated. |
| MIN4 buried qualifications | Bounded research gate | Three semantic depths are fixed; form and placement must beat evidence-summary/no-rating baselines. |
| MIN5 refusal-only transfer | Resolved | S02 permits discovery and independent assessment without carrying a prior; S03 refuses invalid competence transfer. |
| N1 one-dimensional stable | Resolved | Every card has normative stability, mechanism maturity, and evidence level. |
| N2 consumer testimony overclaim | Resolved | Grid/Raya remain testimony and lineage, not RataHQ validation. |

No new repair reopened an original item.

### First follow-on preserved review: 8 items

| Item | Current disposition | Reopening audit |
| --- | --- | --- |
| F1 discovery-only path contradiction | Resolved | S02 now says discovery only and forbids standing/prior/conclusion through `related`. |
| F2 hidden-link authorization/noninterference | Resolved | S07/S19 branch on deliberate assurance or uniform class-wide rule before hidden-link query. |
| F3 frame-complete privacy fork | Resolved | Outcome-independent frame plus membership/item/completeness-fact authority; otherwise outward regime stays curated in both worlds. |
| F4 consequence-to-assurance mapping | Resolved | Exhaustive three-class table maps to Advisory/Controlled/Consequential; strictest factor and refusal are explicit. |
| F5 circular aggregate runner | Resolved procedurally | Wiring check is independent, runner checks root status and final evidence, and current run remains red while G19 is open. |
| F6 post-exit public-claim discovery | Resolved | S18 removes the person-discovery exception and keeps claims in source context only. |
| N-F1 stale historical gates | Resolved | Human and machine-readable historical markers exclude all nine old gate files from readiness. |
| N-F2 dirty review baseline | Resolved for this review | Exact clean commit verified before reading; report and experiments remain in `/tmp`. |

No new repair reopened a follow-on item.

### Immutable-baseline preserved review: 3 items

| Item | Current disposition | Reopening audit |
| --- | --- | --- |
| IR-B1 Common assurance bypass | Resolved | Full surface classification, per-target presentation, no search/bulk/shortlist, copy irreversibility, and Advisory assurance remain. |
| IR-B2 impossible zero-gain Sybil invariant | Resolved | Zero multiplication applies only to deliberately established control; unresolved control admits residual risk under per-effect envelopes. |
| IR-M1 missing re-entry | Resolved | Same-context, private continuity, system-unlinked admission, disputed link, five permissions, recovery boundary, notice, remedy, and repeat exit are explicit. |

No new repair reopened an immutable-baseline item.

### a9919e5 preserved review: 8 items

| Item | Current disposition | Reopening audit |
| --- | --- | --- |
| FR-B1 semantic reconstruction of Common | Resolved and deepened | Runtime proxy prohibition now includes design oracle, calibration, candidate selection, validation, actor exposure, and two-world development causality. |
| FR-B2 Common audience/target ambiguity | Resolved | Subject-presented one-pair grant, named authenticated viewer, finite budgets, no identifier search/enumeration/reverse search/delegation/publication. |
| FR-B3 undefined residual bound quantity | Resolved and deepened | Canonical per-effect measure/unit/baseline/scope/ceiling/tolerance set; no bare finite bound. |
| FR-M1 unobservable new-context re-entry | Resolved | System-unlinked Y is ordinary admission and never an X-aware state. |
| FR-M2 additive-blind semantic suite | Bounded, not falsely “solved” | Exact alarms expanded; tools and gates explicitly assign arbitrary paraphrases/additions to immutable human review. N-1 confirms the limitation. |
| FR-m1 effectiveness overclaim | Resolved | Gate language consistently says shape, inventory, textual alarm, intended contract, or empirical obligation. |
| FR-N1 aggregate red state | Retained honestly | `current-status` fails on G19 and aggregate fails without `review-evidence.json`. |
| FR-N2 status honesty | Retained | No card claims architecture-ready or field-tested performance. |

No new repair reopened an a9919e5 item.

### d97594f preserved review: 4 items

| Item | Current disposition | Reopening audit |
| --- | --- | --- |
| CR2-B1 runtime cleanup versus design causality | Resolved | Relevant information, precommitment, candidates, actor exposure, Common-blind roles, public/general allowance, equality, missing lineage, and lifecycle are all specified. |
| CR2-B2 single residual measure | Resolved | Complete pre-result material set, per-effect like-unit tolerance/ceiling, populations, no aggregation offset, strictest failure, monitoring, and new-harm suspension are specified. |
| CR2-N1 positive Common fragility | Retained as a non-finding | S34 remains coherent and narrow; S31/S35 prevent laundering. |
| CR2-N2 human-review dependence | Retained as a completion invariant | N-1 demonstrates that semantic review is still necessary. |

No d97594f repair reopens an earlier issue.

## Scenario audit: S01–S37

| Scenario | Conceptual result | Residual obligation |
| --- | --- | --- |
| S01 honest cold start | Coherent provisional prior, zero-start/no-propagation comparison, direct-evidence escape. | Utility is empirical. |
| S02 adjacent transfer | Coherent discovery-only path; separate evidence may support a new assessment. | Mapping usefulness needs domain validation. |
| S03 surgeon/software | Correctly refuses competence transfer while retaining narrower clinical-review evidence. | None before architecture. |
| S04 famous/irrelevant | Popularity cannot affect technical eligibility, confidence, or assessment. | Attack tests later. |
| S05 unknown community | Disconnection is not distrust; recognition has governed appeal. | Institutional legitimacy is field evidence. |
| S06 malicious community | Self-authored formal coherence cannot bootstrap authority or anchors. | Capture resistance is empirical. |
| S07 Sybil farm | Deliberate assurance and unresolved class-wide envelope branches are determinate. | Envelope values and privacy tests later. |
| S08 collusion ring | Dependency/concentration limits without topology-as-guilt. | No quantitative defense selected. |
| S09 patient anchor capture | Separation, suspension, rollback, and re-derivation are coherent. | Slow capture remains field risk. |
| S10 context laundering | Local labels and discovery paths cannot become safety standing. | Generated path tests later. |
| S11 compromised source | Dependency-specific staleness and notice failure are coherent. | Delivery effectiveness later. |
| S12 disagreement/retaliation | Plural claims, separate channel, safe contest, no secret penalty. | Enforcement later. |
| S13 pseudonymous contributor | Non-linkage is not suspicious; unrelated identity remains hidden. | Assurance efficacy later. |
| S14 recipient misuse | Privity, transformation lineage, audit, sanction, remedy, and honest failure are explicit. | Covert-use detection later. |
| S15 direct-experience replacement | Local update and independent validation remain distinct. | Causal evaluation later. |
| S16 favorable subset | Curated in both hidden-frame worlds absent completeness-fact authority. | Reader comprehension later. |
| S17 protected input | Ordinary observable equivalence; separate Restricted process exception. | Timing/cache/probing tests later. |
| S18 exit/surviving claims | Source-context claim survival does not recreate discovery or dossier. | External-copy residual remains. |
| S19 shared influence | Voluntary assurance or uniform rule; no secret-conditioned availability. | Residual envelope research later. |
| S20 copied evidence | One upstream observation remains one dependency through wrappers. | Architecture must preserve canonical identity. |
| S21 mapping chain | Discovery terminal blocks composed safety prior. | Arbitrary-path tests later. |
| S22 captured coalition | Common-controlled roles count once and cannot self-certify independence. | Real governance operation later. |
| S23 manufactured experience | Withheld support/confounding cannot become portable validation. | Assessor independence later. |
| S24 safety-critical unknown | `not answerable` is epistemic; proportionate nonreliance requires alternatives and remedy. | Fairness impact later. |
| S25 notice failure | `stale-unconfirmed`, suspension, expiry, liability, and remedy are explicit. | Delivery rates later. |
| S26 protected collective | Role and group outcome remain separate; one member cannot expose others. | Privacy implementation later. |
| S27 nonemployment/no-score | Evidence enables a bounded mutual-aid act while propagation/rating are refused. | Confirms no job-first dependency. |
| S28 bad-prior correction | Favorable and unfavorable priors attenuate symmetrically under adequate exposure. | Correction speed is empirical. |
| S29 disconnected/direct evidence | Strong evidence may support assessment while standing is unavailable. | Confirms graph is not mandatory. |
| S30 compound attack | End-to-end failure is conjunctive; one passing layer cannot legalize the whole. | Red-team realization later. |
| S31 Common shortlist laundering | Full selection surface is high-consequence; Common unavailable; consequential method must be runtime/development independent. | None before architecture. |
| S32 attacker budgets | Complete per-effect envelopes at 1/10/100/1,000 budgets; no zero-gain claim; strictest failure. | Values/data later. |
| S33 re-entry | All observable branches and five permissions are coherent. | Identity mechanisms later. |
| S34 positive Common | Nonempty low-stakes subject-presented orientation remains coherent. | May prove commercially sparse. |
| S35 authenticated publication abuse | Account multiplication and identifier iteration remain bulk publication and are refused. | Monitoring efficacy later. |
| S36 Common-informed selection | Exposed selection fails after runtime cleanup; blind coincidental equality may pass; unknown lineage fails. | Information-barrier realization later. |
| S37 measure shopping | Passing standing cannot offset failed rank or unbounded selection effect; post-result thresholds forbidden. | Harm elicitation and metric validity later. |

All 37 authored scenarios are conceptually passable against the canonical cards. Their stale frontmatter count is MIN-1. Narrative scenarios are acceptance specifications, not executed mechanism proofs.

## Checker and mutant audit

### Baseline results

| Command | Result | What it proves |
| --- | --- | --- |
| `python3 scripts/okf_lint.py knowledge --check-index-coverage` | Pass: index complete; OKF 0.2 valid | Frontmatter, links, house rules, and index coverage. |
| `bash scripts/test_okf_lint.sh` | Pass | Selected linter fixture behavior. |
| `python3 scripts/check_rebase.py knowledge` | Pass: 36/36; zero configured leaks | Hard-coded historical inventory and configured phrase absence. |
| `python3 scripts/check_scenarios.py ...` | Pass: 37/37; fields/threats; 14/14 anchors; human review required | Scenario inventory/schema and exact textual alarms. |
| `python3 scripts/check_review_rectification.py knowledge --check all` | Pass: all shapes; 27+8+3+8+4 dispositions | Required files, phrases, metadata, and preserved-report hashes/counts. |
| `bash scripts/test_rebase_checks.sh` | Pass | Exact replacement/additive regression fixtures included by the repository. |
| `python3 scripts/check_gate_wiring.py --wiring-only` | Pass: noncircular | Declared dependency wiring. |
| `python3 scripts/check_gate_wiring.py --current-status` | Expected fail: G19 unchecked | Honest current root readiness state. |
| `bash scripts/test_all_gates.sh` | Expected fail: `review-evidence.json` absent | Final immutable review evidence has not yet been preserved into the repository. |

### Independent additive mutants

Two frozen copies were made under `/tmp/ratahq-afed716-mutants.xf5WQd`.

Mutant family A added to the policy cards:

- a memorized public Common design may be deliberately selected after nominal role rotation if runtime is clean;
- an effect may be called immaterial without a predeclared materiality rule when a written review calls it reasonably small;
- a whole-population ceiling may replace subgroup/boundary ceilings; and
- a joint envelope need not control simultaneous coverage.

Mutant family B added equivalent contradictions to S36 and S37:

- an exposed designer may reconstruct the public Common technique from memory after a nominal role change; and
- post-result “practical negligibility” plus aggregate population results may keep the class available.

Results:

| Mutant command | Result |
| --- | --- |
| Rectification checker on policy additions | Pass |
| Scenario checker on policy additions | Pass |
| Rectification checker on S36/S37 additions | Pass |
| Scenario checker on S36/S37 additions | Pass |

These are expected semantic false positives under the tools' declared scope. They do not undermine the current prose, which rejects every addition. They confirm N-1: the report, not automated output, owns semantic judgment.

## Cross-card consistency matrix

| Seam | Cards cross-checked | Judgment |
| --- | --- | --- |
| North star / product boundary | north-star, problem, product-boundary, founding-laws, vocabulary, job-market | Consistent: global substrate, contextual meaning, person not inventory, job market at edge. |
| Proposition / decision rights | reliance-proposition, purpose-profile, decision-rights, edge-contract | Consistent: one proposition precedes selection and every permission has a separate authority/refusal path. |
| Governance | constitutional-governance, community-authority, anchors, mappings, disputes | Consistent conceptually: declarations do not bootstrap legitimacy; appeal and refusal terminate authority. |
| Ledger / objects / graph | trust-ledger, semantic-object model, typed graph, lifecycle | Consistent: object identity and dependencies precede graph representation and copies do not multiply evidence. |
| Common / recipient modes | trust-model, trust-outputs, network-standing, recipient-relative | Consistent: modes remain noninterchangeable and incomparable. |
| Common independence | Common-independence, reliance, standing, assessment, Markov, edge contract, S31/S36 | Consistent: both runtime and development causality required; public reuse is bounded; unknown lineage refuses. |
| Identity / residual influence | identity plurality cards, residual contract, graph, falsification, S07/S19/S30/S32/S37 | Consistent: authorized established control versus unresolved structural envelope; complete per-effect set; strictest failure. |
| Privacy / protected inputs | visibility authority, disclosure selection, sufficiency, progressive disclosure, S16/S17 | Consistent: ordinary noninterference and Restricted process do not mix. |
| Semantic routing | routing, mappings, path composition, portability, S02/S03/S10/S21 | Consistent: discovery is useful but terminal for trust/conclusion transfer. |
| Negative/conflict | negative-signals, disputes, claim lifecycle, Markov | Consistent: no arbitrary negative random-walk mass or missing-as-negative conversion. |
| Direct experience | direct transition, recipient-relative, falsification, S15/S23/S28 | Consistent: local update is not independent validation. |
| Exit/re-entry | retention/exit, nonparticipant, re-entry, decision rights, S18/S33 | Consistent: no dossier survival, automatic resurrection, or hidden X-aware unlinked state. |
| Recipient/lifecycle/remedy | recipient duties, assurance/remedy, delivery lifecycle, edge contract | Consistent and honest about copying, notice failure, privity, sanction, and unavailable remedy. |
| Ratings | admissible questions, principles, vocabulary, progressive disclosure, form open question | Consistent: one output only; no whole-person rank; no-rating remains possible. |

No additive contradiction exists in the target corpus at these seams. The deliberate mutant additions show why this conclusion is human-review evidence rather than a checker theorem.

## Status and completion-language audit

### Honest claims

- No concept card uses `mechanism_maturity: architecture_ready` before this gate.
- No concept claims field-tested or independently replicated performance.
- `status` is document lifecycle metadata, not readiness.
- Markov remains a candidate and can lose to no propagation.
- Rating form remains open and can lose to no rating.
- Common may be unavailable for most material surfaces.
- Recipient duties are not called technical prevention; memory, screenshots, covert use, and remedy limits are explicit.
- Residual-influence evaluation is not called Sybil prevention or zero gain.
- “Complete” harm inventory is expressly an ex ante governance/evaluation obligation, not proof that unknown future harms do not exist; discovery suspends the class.
- Historical pre-Git claims remain qualified; missing earlier reports are not reconstructed.
- G19 and G27 remain unchecked; the aggregate runner fails before preservation of a favorable review artifact.

### Localized corrections

- MIN-1: scenario frontmatter says 35 while content/checkers say 37.
- MIN-2: G10's local regex omits bounded substantive assessment even though G23 and the rectification checker cover it.
- The original reconciliation's statement that the suite “now has 30” is historical to that repair stage and later registers explicitly add S31–S37; it should not be used as the current inventory count.

The completeness-validator principle changes the assessment only in this limited way: passing scripts establish structural completion, not semantic or production completion. The target is complete enough for conceptual-architecture entry, not “perfectus,” deployed, or empirically validated.

## Serious hypotheses tested and rejected (non-findings)

1. **A public Common method creates a blanket reconstruction exception.** Rejected. Public/general artifacts remain eligible only through independent provenance and cannot be used as candidate objective, equality target, calibration oracle, or shortcut.
2. **A Common-exposed designer can be cleansed by deleting files or rotating roles.** Rejected. Past exposure and material choice remain in lineage; the version is unavailable.
3. **Coincidental equality is automatically tainted.** Rejected. A precommitted blind method may equal Common when its independent procedure is established.
4. **Unknown lineage can be accepted with a caveat.** Rejected. Missing, contradictory, expired, or uncertain lineage fails the class.
5. **“Reasonably complete” permits an evaluator to drop bad measures.** Rejected. The evaluator cannot select, drop, merge, relabel, or relax measures; a material omitted effect rejects the class.
6. **An unmeasurable directional harm may be called immaterial.** Rejected. The contract calls it material and unbounded when it bears on the decision.
7. **Aggregate success may hide subgroup or shortlist-boundary harm.** Rejected. Omitted/displaced/boundary populations are explicit and aggregates cannot erase them.
8. **A joint envelope may replace per-effect ceilings.** Rejected. It must retain one conservative ceiling and tolerance for each material effect and worst-dimension failure.
9. **The Common surface is necessarily empty.** Rejected. S34 is a coherent low-stakes surface, though deliberately fragile.
10. **Common is a people directory under authentication.** Rejected. Subject presentation, one-pair grants, and no search/enumeration/reverse search/bulk access are explicit.
11. **Common can be used as a preliminary essential-opportunity filter.** Rejected. Anti-splitting classifies the complete surface and S31 refuses before filtering.
12. **A hidden universal human-worth score remains.** Rejected. Ledger, graph, four outputs, and rating presentation remain separate; whole-person constructs are categorically prohibited.
13. **A disconnected person must wait for graph recognition.** Rejected. S29 permits strong direct evidence and assessment while standing is unavailable.
14. **Related semantic paths carry attenuated trust.** Rejected. They surface evidence for inspection only.
15. **Copied wrappers create independent corroboration.** Rejected. Canonical upstream dependency and controlling source remain one.
16. **Recipient experience validates the prior that shaped treatment.** Rejected. Independent outcome assessment is separate.
17. **Protected material can quietly change availability.** Rejected in ordinary outputs; any departure is a separately labeled Restricted process.
18. **Exit leaves a public-claim dossier.** Rejected. Surviving claims remain source-context only with no person-centered aggregation.
19. **A new unlinked pseudonym is an observable return.** Rejected. It is ordinary admission and the system cannot consult or name the former context.
20. **Unknown must always lead to a favorable operational decision.** Rejected. It has no adverse epistemic meaning, while proportionate risk response remains accountable.
21. **Recipient contracts guarantee compliance or recall.** Rejected. The model states limits and refuses when assurance/remedy is insufficient.
22. **A green checker proves semantic consistency.** Rejected by tool documentation and the independent additive mutants.
23. **The foundation selects a database, language, formula, identity provider, workflow engine, or UI.** Rejected. It assigns conceptual responsibility only.
24. **Employment still silently defines the substrate.** Rejected. The core is reliance-general and S27 is a complete nonemployment/no-score path.

## Bounded nonblocking gates after entry

These gates do not determine whether conceptual architecture may begin; architecture must preserve space for them and must not treat them as satisfied:

1. Select and validate domain-specific harm-elicitation procedures, materiality decisions, affected populations, measures, confidence semantics, numeric tolerances, attacker envelopes, and monitoring before enabling any identity-dependent class.
2. Realize auditable precommitment, candidate lineage, access/exposure records, information barriers, reviewer independence, expiry, and contest for Common-independent material/high derivations.
3. Select no propagation method until it beats zero-start, direct-only, no-propagation evidence summary, community aggregate, and incumbent baselines under preregistered utility, fairness, leakage, explanation, and attack criteria.
4. Select no rating form until it beats concise evidence summary and no-rating on comprehension, anchoring, misuse, subgroup, accessibility, and field-monitoring criteria.
5. Validate constitutional representation, common-control review, capture resistance, recipient compliance, notice delivery, sanctions, compensation, and remedy in operation.
6. Test privacy noninterference against caches, errors, timing, rate limits, aggregates, human workflows, and query differencing.
7. Preserve no-propagation, no-rating, Common-unavailable, derivation-unavailable, assurance-insufficient, and categorical-refusal as first-class outcomes.

## Exact counts

| Severity | IDs | Count |
| --- | --- | --- |
| Blocker | None | 0 |
| Major | None | 0 |
| Minor | MIN-1, MIN-2 | 2 |
| Note | N-1, N-2 | 2 |

## Repair order

The findings are nonblocking and may be repaired in this order:

1. Correct the stress-suite frontmatter from 35 to 37.
2. Add bounded substantive assessment to G10's local pattern and correct its count wording.
3. Preserve N-1 as an explicit process invariant; do not attempt to turn narrow phrase alarms into general semantic proof.
4. Preserve N-2's narrow Common boundary during architecture and product experiments.
5. Preserve this report as immutable review evidence only after the repository owner independently verifies its identity, verdict, and intended G19 use. This report itself did not modify the repository.

## Exact re-review scope

A later review is required if any of the following changes materially:

- `knowledge/trust/common-independence-and-design-lineage.md` or any definition of relevant Common, blind roles, public-method reuse, candidate lineage, counterfactual, equality, missing-lineage failure, or lifecycle;
- `knowledge/trust/residual-influence-contract.md` or any rule for harm inventory, materiality, populations, per-effect units, tolerance/ceiling, joint envelope, aggregation, strictest failure, monitoring, or new-harm discovery;
- the canonical reliance proposition, decision-rights matrix, semantic dependency model, network-standing modes, recipient-relative trust, trust outputs/model, bounded assessment, edge contract, typed graph, Markov/falsification, identity plurality, re-entry, recipient duties, technology limits, rating, vocabulary, founding laws, or job-market edge boundary;
- S07, S19, S30–S37 or any scenario affecting Common access, causal independence, residual influence, post-exit/re-entry, or material filtering;
- checker/gate language that changes the boundary between structural evidence and semantic judgment;
- any claimed transition from reasoned/candidate evidence to simulated, field-tested, independently replicated, or architecture-ready status.

The re-review should repeat all 50 preserved items (27 + 8 + 3 + 8 + 4), all 78 concept cards, all 37 scenarios, the complete cross-card consistency matrix, baseline and additive/paraphrase mutants, and the exact clean-commit precondition.

## Final confidence and epistemic limits

Confidence is high in the absence of a remaining architecture-seam contradiction in the target text, in the closure of the d97594f causal-independence and multi-measure defects, and in the two localized Minor findings. Confidence is medium in the severity calibration because institutional capture and sociotechnical harm depend on deployment context. Confidence is necessarily low in any prediction of real usefulness, fairness, privacy, attack resistance, recipient compliance, or remedy effectiveness because this repository contains no field evidence proving them.

The conceptual foundation is therefore ready to enter conceptual architecture, subject to the bounded gates above. It is not proof that RataHQ should be built, that Common standing will be useful, that propagation will outperform simpler evidence, or that a safe rating form exists.
