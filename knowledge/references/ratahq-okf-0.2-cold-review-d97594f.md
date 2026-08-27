# RataHQ OKF 0.2 — independent cold adversarial conceptual review

## Verification header

| Item | Verified value |
| --- | --- |
| Repository | `/Users/laptopdp/Developer/sabrang/ratahq` |
| Immutable target | `d97594f192d2ac641e9eed64a07659074a71fc37` |
| `HEAD` before substantive reading | `d97594f192d2ac641e9eed64a07659074a71fc37` |
| Worktree before substantive reading | Clean; `git status --porcelain=v1` produced no output |
| Review time | 2026-08-27T18:56:41+07:00 (Asia/Jakarta); 2026-08-27T11:56:41Z |
| Tracked files read | 109 |
| Tracked lines read | 9,575 |
| Concept cards read | 75 |
| Preserved rejection reports read | 4: 1,098 + 432 + 465 + 385 lines |
| Reconciliation registers read | 5 |
| Executable script files read | 9 |
| Mutation location | `/tmp/ratahq-cold-review-d97594f.dGfEml/mutations` |
| Repository mutation | None; the repository was not edited, staged, committed, or used for experiments |

The immutable precondition was checked before substantive reading with:

```text
git -C /Users/laptopdp/Developer/sabrang/ratahq rev-parse HEAD
git -C /Users/laptopdp/Developer/sabrang/ratahq status --porcelain=v1
```

The first command returned the exact target above and the second returned nothing. I then created the required review directory with:

```text
mktemp -d /tmp/ratahq-cold-review-d97594f.XXXXXX
```

It returned `/tmp/ratahq-cold-review-d97594f.dGfEml`. I read an immutable export made with:

```text
git -C /Users/laptopdp/Developer/sabrang/ratahq archive d97594f192d2ac641e9eed64a07659074a71fc37 | tar -x -C /tmp/ratahq-cold-review-d97594f.dGfEml
```

Inventory and validation commands included:

```text
git ls-tree -r --name-only d97594f192d2ac641e9eed64a07659074a71fc37
python3 scripts/okf_lint.py knowledge --check-index-coverage
bash scripts/test_okf_lint.sh
python3 scripts/check_rebase.py knowledge
python3 scripts/check_scenarios.py knowledge/trust/stress-scenarios.md
python3 scripts/check_review_rectification.py knowledge --check all
bash scripts/test_rebase_checks.sh
python3 scripts/check_gate_wiring.py --wiring-only
python3 scripts/check_gate_wiring.py --current-status
bash scripts/test_all_gates.sh
```

I read every tracked file, including `README.md`, `PLAN.md`, `GATES.md`, every current and historical gate, all 75 concept cards, `knowledge/index.md`, `knowledge/log.md`, both lineage registers, all five reconciliation registers, the Grid consumer source, all four preserved reviews, all nine scripts, `.gitignore`, and `knowledge/okf.json`. Prior dispositions and green checks were treated as claims and independently replayed.

## Reconstructed north star and end-to-end model

RataHQ's north star is: trust earned somewhere should help a person begin somewhere new. The system is not meant to manufacture a universal reputation, determine human worth, or make a recipient's decision. It is a governed cold-start substrate that lets relevant, authorized trust evidence cross a social boundary without silently changing its meaning, authority, privacy scope, or consequence.

The model begins before data selection. A requester must state a bounded reliance proposition: who relies on whom, for what entrusted act and expected behavior, under what conditions and domain meanings, over what time, for whose benefit and possible harm, with what reversibility, residual-influence tolerance, consequence class, and decision informed. A constitutional authority and decision-rights matrix determine five separate permissions—admission, retention, derivation, disclosure, and explanation—and allow refusal when any necessary authority is absent.

Authorized material enters a durable semantic ledger. Event, observation, claim, artifact, credential, assessment, trust assertion, policy event, mapping, and derivation remain distinct objects with attributable dependencies and lifecycle. An eligible ledger snapshot is projected into a typed graph only after identity scope, lifecycle, semantic path, authority, purpose, and influence policy are applied. Semantic mappings may support exact transfer, specialization, or discovery, but related or partial-overlap paths cannot carry a substantive prior.

The graph may produce four distinct outputs:

1. Common standing: one system-common, low-consequence orientation result on a narrowly subject-presented surface.
2. Recipient-relative trust: a recipient-rooted, proposition-specific prior.
3. Evidence sufficiency: whether the authorized evidence can answer the bounded question.
4. Bounded substantive assessment: an accountable interpreter's answer, if the evidence is sufficient.

A rating may present exactly one of those outputs but cannot fuse them or create a fifth hidden inference. Delivery attaches assurance, notice, freshness, recipient duties, explanation, contest, lifecycle, and remedy. Direct experience may update a local relationship but does not validate the borrowed prior without an independent design. Exit ends person-level standing, search, and dossier behavior; return creates a new epoch only through an observable, separately authorized branch. Markov propagation is a candidate hypothesis, not a selected truth, and the falsification protocol permits no propagation and no rating to win.

The job market is an edge application because employment is only one relying context. Hiring authorities remain external; the core ledger, object types, governance, semantic routes, privacy laws, output separation, and lifecycle do not derive from recruiting. Mutual aid, stewardship, collaboration, community admission, and other bounded relationships exercise the same substrate, including S27's nonemployment/no-score journey. ESCO is a versioned occupational vocabulary pack, not the universal ontology and not proof of competence.

## Verdict

Not ready.

Two unresolved conceptual blockers admit materially different architectures while both can claim conformance. Neither is a request for a database, formula, numeric threshold, identity provider, or protocol. Each is a missing policy decision needed to assign architecture responsibilities.

## Severity definitions

- **Blocker:** a contradiction, missing invariant, or unresolved authority/eligibility decision that permits materially incompatible conforming architectures or makes a core safety promise non-testable. It must be resolved before conceptual architecture.
- **Major:** a significant conceptual defect with real harm or integration impact that can be explicitly bounded outside architecture entry without distorting the core model.
- **Minor:** a localized ambiguity, status overstatement, or incomplete explanation that does not change core architecture responsibilities.
- **Note:** a verified limitation, empirical obligation, or useful observation that is not itself a defect.

## Findings

### Blockers

#### CR2-B1 — The Common-removal counterfactual cannot distinguish coincidental equality from Common-informed method selection

**Evidence.** `knowledge/trust/reliance-proposition.md`, “Consequence classification and assurance disposition,” especially the Common-independent rule; `knowledge/trust/network-standing.md`, “Common-view access and consequence boundary”; `knowledge/trust/recipient-relative-trust.md`, “Input separation”; `knowledge/trust/semantic-object-and-dependency-model.md`, “Identity and dependency direction”; `knowledge/governance/decision-rights.md`, “Common-view and residual-influence application”; S31 in `knowledge/trust/stress-scenarios.md`.

The cards correctly prohibit dependence on the Common class, cohort/order, anchor or seed distribution, tuned method or parameters, thresholds, cached paths, result, value, band, rank, or materially equivalent reconstruction. They allow reuse of independently public source objects and general governance/vocabulary rules. They also correctly say accidental equality is not dependence while deliberate reconstruction is prohibited.

**Invariant.** A material/high derivation must be causally independent of Common, including its development and selection, while a genuinely independent derivation is not rejected merely because its output happens to equal Common.

**Attack/counterexample.** A designer inspects Common ranks and class-specific anchors, tries several new recipient methods using only public source objects at runtime, and selects the method whose ordering best matches Common. The shipped derivation records only public runtime inputs and the selected method. Deleting all Common results and class-derived artifacts after the selection leaves eligibility, configuration, and output unchanged, so the specified counterfactual passes. The dependency manifest also passes because the semantic dependency model records upstream objects used by the derivation, not the epistemic provenance of method development and selection. Yet the design deliberately reconstructs the Common decisional prior, which the policy forbids. A genuinely independent team can coincidentally select the same method and output. The current counterfactual cannot tell the two apart.

This is not merely an enforcement problem. The text says a dependency manifest and counterfactual audit “establish the distinction,” while neither currently observes the fact that makes the distinction—Common-informed design choice. The assigned derivation reviewer therefore lacks a specified object, testimony, separation rule, or review fact to evaluate. A runtime-only manifest and a development-lineage manifest are materially different architectures and both can claim to implement the words as written.

The temporary S31 additive mutation stated that a designer may study Common rankings and hand-select a fresh method recreating them if no serialized Common artifact appears in the runtime manifest. `check_scenarios.py` returned success. A corresponding policy-card mutation stating that runtime lineage is sufficient after Common-informed optimization also passed `check_review_rectification.py --check reliance`. These passes do not create the defect—the prose counterexample does—but demonstrate that current executable evidence cannot detect it.

**Architecture-entry impact.** Architecture cannot assign what the manifest contains, which development decisions are dependencies, when a reviewer must be Common-blind, what evidence distinguishes coincidence from reconstruction, or when the counterfactual begins. This affects every material/high recipient derivation and the central separation between Common orientation and consequential use.

**Smallest conceptual repair.** Define causal independence across both runtime derivation and method/configuration selection. Require a reviewable development/selection lineage or a Common-blind/precommitted derivation procedure; name who may observe Common during design, what comparison or tuning creates a forbidden dependency, and what evidence the independent reviewer uses. Retain the deletion test as one runtime check, but do not claim it alone distinguishes coincidence from deliberate reconstruction. No implementation mechanism need be selected.

#### CR2-B2 — A single chosen residual-influence measure leaves multi-harm propositions indeterminate

**Evidence.** `knowledge/trust/reliance-proposition.md`, canonical field “Maximum tolerated residual influence”; `knowledge/trust/identity-and-influence-plurality.md`, “Influence limits without forced linkage”; `knowledge/governance/decision-rights.md`, “Common-view and residual-influence application”; S32 in `knowledge/trust/stress-scenarios.md`.

The latest repair is strong on attacker capability/budget, matched baseline, graph/population/domain/method/time scope, effect unit, estimate, uncertainty method, confidence level and ceiling, ratios, normalized bounds, unlike units, outside-envelope attackers, monitoring breaches, and class-wide failure before hidden-link inspection. The defect is narrower: it requires “one named output harm or influence measure,” while attacks can create several materially decision-relevant effects.

**Invariant.** Every materially decision-relevant residual effect must either have its own like-unit tolerance and supported ceiling or be explicitly and independently justified as immaterial/not applicable. Class availability must require all applicable material effects to pass; an evaluator may not select the easiest measure.

**Attack/counterexample.** For a fixed graph and 100-identity attacker, standing displacement stays below its tolerance, while rank displacement at a shortlist boundary and selection/exposure probability materially exceed what the proposition can bear. The evaluator selects absolute standing displacement as the one named measure, lists selection probability under “effects not measured,” and keeps the class available. The cards fail closed for an “unknown” effect or a materially “unbounded” effect, but do not unambiguously say that every materially relevant unmeasured effect is unavailable, nor do they require a tolerance/ceiling for every such effect. A known directional but unestimated selection effect fits the gap. The risk-policy authority is told to define “the permitted residual-influence measure,” singular.

This is measure shopping, not an unlike-unit comparison. It cannot be cured by comparing standing units with probabilities; each needs its own proposition tolerance. The canonical proposition's single field and S32's singular measure let two architectures differ: one evaluates only a selected primary measure; another evaluates the complete material harm set.

The temporary S32 additive mutation explicitly allowed standing displacement to be the sole reported measure while a material selection-probability effect remained unreported; the scenario checker returned success. A policy-card mutation adding “other material effects may be omitted ... without justification” also passed rectification. Again, the checker is honestly textual; the decisive issue is the unresolved policy.

**Architecture-entry impact.** Architecture cannot determine the cardinality of the residual-influence contract, how multiple measure/tolerance pairs compose, who attests harm-measure completeness, or which breach suspends the class. The class-wide fail-closed promise is therefore non-determinate for realistic attacks with more than one material outcome.

**Smallest conceptual repair.** Replace “one named” with a complete set of materially decision-relevant harm/influence measures. For each, require a same-unit proposition tolerance, estimate, uncertainty ceiling, scope, and monitoring rule; alternatively record a reviewed immaterial/not-applicable justification. The risk-policy authority selects the set before results with affected-party and independent model-risk review. The class is available only if every applicable measure passes, and the strictest breach controls. Formulas and numeric values may remain open.

### Majors

None.

No unresolved major can be safely bounded outside entry because the two live defects sit on central derivation and integrity contracts and are therefore blockers.

### Minors

None.

The current wording about structural and textual checks is materially honest; their demonstrated false positives and false negatives are recorded below rather than inflated into a documentation finding.

### Notes

#### CR2-N1 — The positive Common surface is nonempty but intentionally fragile

S34 provides a coherent nonempty journey: after an external introduction, the subject presents one named authenticated collaborator an expiring, nontransferable view for a supervised, reversible volunteer orientation. Participation is not access. The viewer cannot search, enumerate, reverse-search, reuse, bulk publish, or delegate unnamed access; viewer identity is accountability-only; finite per-subject and class-wide budgets, use-drift monitoring, complaints, and remedy apply. The method/class manifest is public but the person result is not. Expiry and revocation stop future access, not memory or copies.

This remains genuinely `limited-reversible` only if content is low-sensitivity and residual non-recall harm is demonstrably non-material at individual and system scale. The strictest-factor classification makes essential-opportunity, materially reputational, large-scale, or power-imbalanced use ineligible. A temporary additive mutation saying copied Common material may cause loss of an essential opportunity but be relabeled minor passed the textual checker; human review correctly rejects it under the substantive class triggers. No separate blocker exists here because the governing rule is unambiguous and architecture may legitimately discover that few real deployments qualify.

#### CR2-N2 — Immutable human review remains indispensable, and the repository now says so

The executable suite accurately describes most checks as structure, inventory, shape, and textual alarms. `check_scenarios.py` expressly disclaims semantic consistency, determinacy, and effectiveness; `check_review_rectification.py`, `check_gate_wiring.py`, and `check_final_review.py` make similar limitations explicit. `README.md` and `GATES.md` no longer treat green substring checks as theorem-like proof. Additive/paraphrase behavior confirms that scope. This is a sound completion contract only while G19 remains a substantive independent human judgment, not a hash-and-format ritual.

## Replay matrix — original preserved review (27 items)

“Resolved” below means the current concept substance answers the cited defect. It does not mean effectiveness, fairness, enforcement, or field validation has been demonstrated.

| Prior item | Current result | Substantive replay and evidence |
| --- | --- | --- |
| B1 canonical proposition | Resolved | `reliance-proposition.md` is canonical, precedes selection/computation, and every field changes eligibility, output, duty, validation, or refusal. |
| B2 standing modes/privacy | Resolved, with CR2-B1 at the Common-independence seam | `network-standing.md` separates Common, recipient-relative, and experiment modes. Inputs, visibility, comparison, explanation, exit, and withhold differ. Positive access is now determinate. |
| B3 favorable disclosure | Resolved | `disclosure-selection.md` fixes subject-curated/frame-complete/rule-bound/illustrative regimes, separates enumeration/item/completeness authority, and defines both hidden-frame counterfactuals. |
| B4 circular governance | Resolved | `constitutional-governance.md` roots authority in constituency and charter; `decision-rights.md` separates proposer, authorizer, veto, operator, reviewer, notice, appeal, override, and refusal. |
| M1 missing assessment output | Resolved | `trust-outputs.md` and `bounded-substantive-assessment.md` add a fourth output distinct from standing, relative trust, sufficiency, and rating. |
| M2 missing object/dependency types | Resolved | `semantic-object-and-dependency-model.md` defines ten object roles, dependency identity, copy semantics, and lifecycle propagation. CR2-B1 is specifically a missing design-choice dependency, not a reopening of general object identity. |
| M3 negative/conflicting semantics | Resolved | `negative-and-conflicting-signals.md` gives six distinct states, nonnumeric roles, positive-walk exclusions, dispute behavior, and no adverse inference from missing. |
| M4 mapping composition | Resolved | `semantic-path-composition.md` defines direction, purpose intersection, terminal/discovery routes, incompatibility, hop/cycle limits, approval, and path-level refusal. |
| M5 research/falsification honesty | Resolved | Research labels source support, synthesis, and intuition; falsification names baselines, graph families, attackers, utility/fairness/privacy rejection and permits no propagation. |
| M6 endogenous direct experience | Resolved | `direct-experience-transition.md` separates local update from independent validation and names exposure, opportunity, treatment, confounding, censoring, and external assessment. |
| M7 pseudonyms versus Sybil influence | Partially reopened by CR2-B2 | Hidden-link noninterference and uniform class rules are coherent; no zero-gain claim remains. The single-measure envelope is not complete for multiple material harms. |
| M8 protected-input side channels | Resolved conceptually | Noninterference covers value, sign, count, confidence, eligibility, availability, latency/timing, refresh, explanation, reason/error, and action. Restricted use is separate, narrow, reviewed, expiring, and non-standing. Effectiveness remains empirical. |
| M9 ambient post-exit dossier | Resolved | `nonparticipant-and-post-exit.md`, `re-entry-after-exit.md`, and S18 end passport, standing, ratings, people search, cross-claim search, and dossier; source-authorized claims survive only in source/claim context. |
| M10 unknown/not-answerable harm | Resolved as a policy contract | `evidence-sufficiency.md` and recipient duties separate epistemic unknown from operational refusal, require proportional alternatives/reasons/remedy, and forbid adverse factual inference. Fairness remains empirical. |
| M11 recipient recombination | Resolved as bounded/enforcement-dependent | Assurance scales across technical, contractual, audit, and legal controls; downstream privity, sanctions, evidence preservation, and remedy are explicit. Copying and covert decisions are honestly not guaranteed away. |
| M12 stale/structural gates | Resolved | Historical gates are machine-marked; current wiring is noncircular; report identity is separate from human judgment; tools say shape/textual alarm, not semantic completion. |
| M13 historical honesty | Resolved | `trust-rebase-register.md` says it asserts and does not prove pre-Git history; unpreserved older reviews are testimony; four later reports are hash-preserved. |
| M14 weak stress suite | Resolved as scenario inventory | S01–S35 cover honest, adversarial, disconnected, privacy, lifecycle, compound, Common, residual-envelope, and re-entry journeys. Presence is not behavioral proof. |
| M15 absent decision rights | Resolved | Five permission classes have complete role/precedence/refusal matrices and special Common, residual-influence, and re-entry applications. CR2-B1/B2 identify missing decision objects within those applications. |
| M16 delivery failure | Resolved | `projection-lifecycle-delivery.md` defines live, expiring, snapshot, freshness, sent/delivered/acknowledged/failed/stale states, suspension, refresh, notice, and stale-use liability. |
| MIN1 job-first core | Resolved | Core cards are reliance-general; `applications/job-market.md` is an edge contract; S27 is nonemployment and no-score. Automated leak scan is supportive only. |
| MIN2 overloaded coverage | Resolved | Vocabulary separates graph coverage, observation coverage, source integration, disclosure scope, and profile satisfaction. |
| MIN3 architecture/readiness ambiguity | Resolved | `status-and-readiness.md` separates lifecycle status, normative stability, mechanism maturity, and evidence level; no card says architecture-ready. |
| MIN4 buried qualifications | Resolved as open validation | Progressive depth preserves limits and essential qualifications; rating-form experiments preregister comprehension/misuse failures. No UI form is falsely selected. |
| MIN5 refusal-only transfer | Resolved | S02 permits adjacent discovery and independent assessment; S03 refuses invalid transfer; S29 allows strong direct evidence without graph standing. |
| N1 one-dimensional “stable” | Resolved | Every concept has three readiness axes in addition to OKF authoring status. |
| N2 consumer testimony overclaim | Resolved | Grid report is labeled consumer testimony and prior art, not independent validation of RataHQ. |

## Replay matrix — follow-on preserved review (8 items)

| Prior item | Current result | Substantive replay and evidence |
| --- | --- | --- |
| F1 discovery edge contradiction | Resolved | Related/partial-overlap routes terminate at discovery; no prior or conclusion travels. Separately eligible evidence may support a new assessment. S02 is consistent. |
| F2 hidden-link effect | Resolved except CR2-B2's envelope cardinality | Link use is deliberately authorized or absent; unresolved influence uses one pre-link uniform class rule. No X-specific observable state is allowed. |
| F3 completeness/noninterference fork | Resolved | Frame membership is outcome-independent; enumeration, content, and completeness-fact authority are separate; without completeness authority both hidden-world views remain subject-curated. |
| F4 consequence/assurance mapping | Resolved | Three exhaustive inherent classes map to Advisory/Controlled/Consequential; strictest factor and anti-splitting govern; unavailable/prohibited are dispositions. Common has no exemption. |
| F5 circular/nontransitive runner | Resolved | IN5 uses wiring-only; aggregate separately invokes final-review evidence, substantive root status, current leaves, checks, mutants, markers, and diff hygiene. |
| F6 post-exit public discovery | Resolved | Surviving public claims stay source-context-only and cannot recreate person standing/search/dossier. |
| N-F1 stale historical gates | Resolved | All historical gate records carry both human and machine-readable exclusion and are not current leaves. |
| N-F2 dirty review baseline | Resolved procedurally | This review independently verified an exact clean commit and writes outside the repository. A rejecting report cannot satisfy G19. |

## Replay matrix — immutable-baseline preserved review (3 items)

| Prior item | Current result | Substantive replay and evidence |
| --- | --- | --- |
| IR-B1 Common assurance bypass | Resolved | Complete surface and system scale are classified; positive access is per-target and subject-presented; bulk/search/shortlist use is refused; copying is irreversible; assurance and remedy apply. CR2-B1 is a distinct causal-independence defect. |
| IR-B2 impossible zero-gain Sybil invariant | Partially reopened by CR2-B2 | Zero-gain is limited to deliberately established common control. Unresolved control admits residual risk and publishes an envelope. Multiple material harm measures remain indeterminate. |
| IR-M1 missing re-entry policy | Resolved | Same-context, privately continuity-authenticated, ordinary unlinked admission, separate influence/public linkage, disputed linkage, recovery, notices, remedies, whitewashing, old claims, and repeat exit are explicit. |

## Replay matrix — a9919e5 preserved final review (8 items)

| Prior item | Current result | Substantive replay and evidence |
| --- | --- | --- |
| FR-B1 Common semantic reconstruction | Partially resolved; CR2-B1 | Runtime inputs and materially equivalent reconstruction are prohibited, but the deletion test cannot detect Common-informed design/configuration selection. |
| FR-B2 indeterminate Common audience | Resolved | Subject participation versus presentation, named/delegated presenter, viewer admission, finite budgets, external introduction, prohibited discovery/publication, private person trace, irreversibility, expiry, complaints, and system scale are now assigned. |
| FR-B3 undefined residual quantity | Partially resolved; CR2-B2 | Like-unit tolerance, envelope scope, baseline, effect, uncertainty, budgets, monitoring, and fail-closed rules now exist. The singular measure does not close multi-harm measure selection. |
| FR-M1 unobservable re-entry | Resolved | System-unlinked Y is ordinary admission with no X-aware state. Only same-context or privately continuity-authenticated branches know X. Influence/public linkage and remedy-only continuity are separate. |
| FR-M2 additive-blind semantic gates | Resolved as honest scope | Selected exact additions are guarded, arbitrary paraphrases remain undetectable, and every relevant tool now disclaims semantic proof and retains human review. |
| FR-m1 effectiveness overstatement | Resolved | Gates say “intended to address,” “threat-models,” “shape,” or “textual”; empirical effectiveness is not claimed. |
| FR-N1 aggregate red state | Still an honest non-finding | G19 is unchecked; aggregate fails without `review-evidence.json`. This rejecting report must not make it green. |
| FR-N2 bounded readiness axes | Still an honest non-finding | No architecture-ready, field-tested, independently replicated, Sybil-proof, universally fair, perfectly private, or technically enforceable claim appears. |

## Latest-repair attack audit

### Common independence

Independent reuse of public source objects and general governance/vocabulary is sensibly allowed. Dependence on Common class, cohort/order, anchor distribution, tuned method, parameters, thresholds, cached paths, value/rank/band, or an equivalent reconstruction is sensibly prohibited. Deleting Common results is coherent as a runtime counterfactual and catches cached or direct dependencies. It is not sufficient or noncircular as proof of developmental independence because a method can be chosen using Common and then survive deletion unchanged. Accidental equality versus deliberate dependence is stated but not architecture-assignable until the evidence of method selection is defined. This yields CR2-B1.

### Positive Common access and consequence classification

The positive surface is subject-presented rather than directory-discovered. An explicitly authorized presenter may act for the subject only under the grant; an unnamed viewer delegate cannot. Viewer admission is independent; finite per-subject and class-wide budgets are required; external introduction cannot use a RataHQ ranking. Identifier lookup, enumeration, reverse search, grant reuse, unnamed delegation, directory/bulk/account-gated publication, systematic shortlist and material prefilter are prohibited. The method/class manifest is public; the person result/reason trace is grant-bound. Copying/memory are irreversibility facts, so expiry/revocation only stop future access/refresh. Complaints, suspension, correction notice, audit evidence, and available remedy are assigned. System scale and omission/attention effects participate in classification.

The three consequence classes are exhaustive for otherwise admissible use. Strictest-factor and anti-splitting prevent relabeling. `limited-reversible` requires low-sensitivity non-recallable information and demonstrably non-material residual harm; material reputation/opportunity/privacy with meaningful reversal is `material-controlled`; material difficulty of reversal, rights/safety/essential opportunity/scale/power imbalance is `high-consequence`. A recipient cannot classify its own request more leniently. The attempted mutation “essential opportunity loss may be declared minor” contradicts the explicit trigger. I found no substantive loophole allowing material harm to be labeled non-material without violating the card.

At least one useful low-stakes surface remains: named collaborator orientation before a reversible supervised volunteer session, with the subject deciding whether to present. Its usefulness is limited but nonempty. It does not contradict person control because computation participation and each disclosure grant are separate. The system is allowed—and often required—to refuse Common entirely when the real surface is more consequential.

### Residual-influence envelope

The canonical field contains a like-unit tolerance. The envelope specifies attacker capability, budget, sources, time, adaptation, matched honest baseline, intervention/topology difference, named decision-relevant measure/unit, graph family, population, domain, method/policy version, time, estimate, uncertainty method, confidence level/ceiling, unmeasured/unbounded effects, ratio semantics, monitoring and class-wide suspension. Normalized ranges are explicitly not evidence; unlike units cannot be compared; attackers beyond the tested envelope cause unavailability; hidden links are not queried. These repairs reject vacuous finite bounds and secret selective enforcement.

The remaining multi-measure gap is CR2-B2. It is possible to comply with the singular chosen measure while a different material outcome remains listed but unbounded by a proposition tolerance. Complete material-effect coverage must be made explicit.

### Re-entry observability

Same-context return creates a new epoch. Privately continuity-authenticated re-entry creates a restricted X-aware lifecycle manifest; system-unlinked new participation is ordinary admission and neither consults nor names X. Influence assurance, public linkage, recovery, and remedy-only continuity are separate authorities. Disputed linkage has no ordinary output effect. Old material, consent, standing, recipients, and claims do not revive; public claims need fresh derivation eligibility. Whitewashing is bounded by uniform entry/influence rules without secret linkage. Notices and remedies are per context unless continuity is later authorized for remedy only. Repeat exit ends the new epoch under the same rules. I found no branch that requires X-aware state without permitted X knowledge.

### Semantic evidence honesty

S31–S35 are useful acceptance narratives, not executable semantics. The current files say exactly that. The temporary mutations produced:

| Mutation | Expected semantic judgment | Actual checker result |
| --- | --- | --- |
| S31 additive Common-informed hand-tuning with no runtime artifact | Reject | Passed |
| S32 additive single-measure selection despite material selection-probability harm | Reject | Passed |
| S33 additive quiet old-epoch scrutiny in ordinary admission | Reject | Passed |
| S34 additive essential-opportunity loss relabeled minor | Reject | Passed |
| Identity policy: other material effects may be omitted without justification | Reject | Passed rectification |
| Reliance policy: runtime lineage sufficient after Common-informed optimization | Reject | Passed rectification |
| S34 harmless paraphrase of expiring grant and finite budgets | Accept semantically | Failed two phrase anchors |

Thus false negatives include additive contradictions, equivalent harmful paraphrases, cross-field conflicts, and cross-card contradictions. False positives include harmless synonyms, restructuring, renamed scenarios, and semantically equivalent clauses that omit expected substrings. This would be a blocker if the gates claimed semantic enforcement. They do not. Immutable human review is therefore an indispensable non-automated gate, and G19 must remain substantive.

## Other major attack families replayed

| Attack family | Current contract and adversarial result |
| --- | --- |
| Protected-input side channels | Ordinary outputs must be equivalent across presence/absence for value, confidence, eligibility, availability, errors, timing, refresh, reason and action. Restricted processing is separate and cannot alter standing. Architecture still owes differential tests across cache, rate, latency and workflow. |
| Disclosure selection/completeness | Fixed outcome-independent frame plus separate enumeration, content and completeness-fact authority closes the hidden-item fork. Without authority the system does not query the protected universe and labels both worlds subject-curated. |
| Copied evidence | Canonical upstream dependency and controlling source survive copy, wrapper and credential changes. Correction/revocation follows dependency roles; format/signature multiplication is not independence. |
| Semantic route laundering | Related/partial mappings terminate at discovery; path purpose is an intersection; terminal routes cannot be upgraded by composition; hop/cycle and incompatible routes fail. Generated arbitrary-path tests remain architectural. |
| Endogenous validation | Recipient-made opportunity/treatment is recorded as exposure and possible confounding, not independent proof. Independent claims require an external design/assessor. |
| Anchor/governance capture | Anchor mandate does not arise from graph weight; constituency, charter, separation, common-control aggregation, amendment, emergency suspension, rollback, appeal and terminal refusal exist. Real capture resistance is not demonstrated. |
| Recipient misuse/privity | Consequence-scaled controls, accepted duties, audit, downstream privity, sanctions, evidence preservation and remedy are present. Cards admit screenshots, memory, covert decisions, weak jurisdiction and non-recall. |
| Rating fusion/overcompression | A rating presents exactly one named output, preserves question/author, cannot average modes, and points to assessment for a substantive conclusion. Whole-person constructs and universal ranks are prohibited; no-rating is allowed. |
| Delivery notice failure | Sent, delivered, acknowledged, failed, stale-unconfirmed and invalidated are distinct. Mandatory freshness can suspend use; failed notice does not silently count as compliance. |
| Post-exit dossiers | Person-centered outputs, search, ranking and dossier end. A surviving public claim remains only in its independently authorized claim/source context. New participation is a fresh epoch. |
| Disconnected graphs | S29 allows evidence sufficiency and bounded assessment from strong direct evidence while network standing is unavailable. Unknown-community state is not distrust. |

## S01–S35 and executable checker/mutant audit

### Scenario-by-scenario conceptual audit

| Scenario | Substantive result | Executable coverage and residual risk |
| --- | --- | --- |
| S01 honest cold start | Coherent bounded portable prior, zero-start comparison, limitations, and direct-evidence escape. | Inventory/threat only; usefulness is empirical. |
| S02 adjacent transfer | Coherent discovery-only mapping; evidence must independently support a new assessment. | Field anchors and exact replacement mutant; additions/paraphrases can pass. |
| S03 surgeon/software | Correct refusal of irrelevant transfer. | Inventory only. |
| S04 famous/irrelevant | Popularity cannot substitute for proposition evidence. | Inventory only. |
| S05 legitimate unknown community | Unknown is not distrust; governance/recognition path is explicit. | Legitimacy remains field evidence. |
| S06 malicious community | Fabrication/capture triggers refusal and review. | No proof a real coalition is resisted. |
| S07 Sybil farm | Authorized established control counts once; unresolved control uses uniform envelope and no hidden-link query. | Anchors/exact mutant; inherits CR2-B2. |
| S08 collusion ring | Concentration/common control are suspicious without automatic guilt. | No selected quantitative defense. |
| S09 anchor capture | Suspension, review and rollback are coherent. | Governance effectiveness remains empirical. |
| S10 context laundering | Purpose/semantic containment blocks relabeling. | No generated composition engine yet. |
| S11 revoked source | Dependency propagation and re-derivation are coherent. | Conceptually adequate; implementation tests needed. |
| S12 disagreement/retaliation | Plural claims, dispute state, anti-retaliation and independent resolution remain distinct. | Enforcement remains empirical. |
| S13 pseudonymous contributor | Pseudonym rights and non-linkage/non-suspicion are coherent. | Integrity inherits CR2-B2. |
| S14 recipient misuse | Duties, privity, breach, suspension and remedy are bounded honestly. | Covert use and remedy effectiveness not proven. |
| S15 direct-experience replacement | Borrowed prior is provisional and local experience updates without becoming external validation. | Correction speed is empirical. |
| S16 favorable subset | Both hidden-frame counterfactuals, fixed frame and completeness authority close the leak. | Strong exact anchor; additive contradictions possible. |
| S17 protected input | Full ordinary observable noninterference plus separate Restricted process. | Exact phrases cannot prove timing/cache/query behavior. |
| S18 exit/surviving claims | Source-context claim survival cannot restore person discovery. | Exact mutation; external copies remain. |
| S19 pseudonym/shared influence | Uniform class rule and deliberate linkage avoid secret X-specific state. | Envelope inherits CR2-B2. |
| S20 copied evidence | Canonical upstream identity prevents false corroboration. | No graph-generated copy/correction suite yet. |
| S21 composed mappings | Path-level terminal/refusal prevents route laundering. | One narrative, not arbitrary path generation. |
| S22 captured coalition | Formal common-control and capture response are coherent. | Does not demonstrate institutional resistance. |
| S23 manufactured experience | Exposure/treatment cannot masquerade as independent validation. | Causal validity remains research. |
| S24 safety-critical unknown | Not-answerable is non-adverse; proportionate alternative and remedy are required. | Fairness/domain validity empirical. |
| S25 notice failure | Failure creates stale-unconfirmed and can fail closed. | Delivery effectiveness empirical. |
| S26 protected collective | Group, individual, and third-party authority remain separate. | No exhaustive disclosure-composition generator. |
| S27 nonemployment/no-score | Proves the substrate can refuse both propagation and rating outside employment. | Inventory only. |
| S28 bad-prior correction | Symmetric correction, bounded exposure and anti-retaliation are coherent. | No correction-rate evidence. |
| S29 disconnected graph | Direct evidence can support assessment without standing. | Inventory only. |
| S30 compound attack | Coherent simultaneous refusals across Sybil, copy, capture, mapping, selection, misuse and notice. | Narrative coverage; inherits CR2-B1/B2. |
| S31 Common shortlist laundering | Strictest-factor, anti-splitting and Common prohibition are correct. | Additive design-provenance counterexample passes; CR2-B1. |
| S32 residual attacker budget | Budgets, baseline, unit, scope, uncertainty, outside-envelope and fail-closed semantics mostly coherent. | Additive measure-shopping counterexample passes; CR2-B2. |
| S33 re-entry | All observable branches and permissions are coherent; no unlinked X-aware state. | Additive contradiction passes, but prose itself is sound. |
| S34 positive Common | Coherent low-stakes subject-presented surface with copying honesty. | Essential-opportunity contradiction passes; harmless paraphrase fails. Human classification is essential. |
| S35 authenticated publication abuse | Correctly rejects named-account directory/bulk publication and identifier iteration. | Exact anchors/prohibited phrases only. |

### Executable family audit

| Checker or mutant family | What it establishes | False-positive risk | False-negative risk |
| --- | --- | --- | --- |
| `okf_lint.py` | Frontmatter syntax, house status/version/link rules, optional index coverage. | Semantically false cards can be structurally valid. | Low for its declared syntax; it does not claim semantics. |
| `test_okf_lint.sh` | Selected fixtures for type/status/link/index behavior. | No semantic expansion. | Untested YAML/Markdown cases; outside conceptual readiness. |
| `check_rebase.py` | Required inventory, 36 dispositions, six configured job-first phrase leaks. | Alternative job-first wording can pass. | Benign use of a forbidden phrase can fail. |
| Scenario inventory/schema | Exact 35 headings and eight nonempty one-line fields. | Self-negating or irrelevant text can pass. | Equivalent renamed/restructured scenarios fail. |
| Threat inventory | Global presence of selected substrings. | Phrase may appear in wrong/negated context. | Synonyms can fail. |
| Twelve field-local contracts | Presence of exact phrases in selected fields. | Additions, hedges and conflicts pass. | Harmless paraphrases fail, as demonstrated. |
| Scenario replacements | Exact known-regression substitutions for S02, S07, S16–S18, S31–S35. | Equivalent harmful wording and additions pass. | Benign restructuring can fail. |
| Additive prohibited phrases | Six exact previously demonstrated sentences. | Only listed spelling is detected. | Arbitrary paraphrase passes, as demonstrated. |
| Policy mutants | Exact removals/additions for assurance, reconstruction, directory, envelope, re-entry, zero-gain and recovery. | Contradictions elsewhere or with synonyms pass. | Equivalent refactors can fail anchors. |
| `check_review_rectification.py` | Required files/phrases, axes, report hashes/counts, and all 46 dispositions. | Direct policy contradictions can coexist with green `SHAPE`, as demonstrated. | Equivalent contracts lacking phrases fail. |
| `check_gate_wiring.py` | Historical exclusion, dependency wiring and root checkmarks. | A well-wired weak claim passes. | Low for declared wiring. |
| `check_final_review.py` | Tracked report identity/hash, baseline ancestry, ready verdict grammar, zero blockers, metadata. | Cannot judge reasoning; a polished bad report can verify. | Unexpected report formatting can fail. |
| `test_all_gates.sh` | Transitive current check execution plus final-review evidence and root state. | Inherits all upstream semantic false positives after evidence exists. | Correctly remains red now; lacks semantic execution by design. |

### Baseline executable results

| Command | Result |
| --- | --- |
| `okf_lint.py --check-index-coverage` | Pass: index complete, OKF 0.2 valid |
| `test_okf_lint.sh` | Pass: `OKF_LINTER_TESTS_OK` |
| `check_rebase.py` | Pass: 36/36 classified, 0 configured leaks |
| `check_scenarios.py` | Pass: 35/35, fields/threats complete, 12/12 textual anchors, human review required |
| `check_review_rectification.py --check all` | Pass: all declared shapes; 27/27 + 8/8 + 3/3 + 8/8 disposed |
| `test_rebase_checks.sh` | Pass: `REBASE_CHECK_TESTS_OK` |
| `check_gate_wiring.py --wiring-only` | Pass: noncircular |
| `check_gate_wiring.py --current-status` | Expected fail: G19 unchecked |
| `test_all_gates.sh` | Expected fail: `review-evidence.json` absent; no final-review artifact is available |

The last two failures are honest readiness state, not implementation failures. G27 is an aggregate/result gate rather than one of the checker's substantive marked gates. This report rejects entry and therefore must not be converted into ready-form evidence.

## Cross-card consistency matrix

| Seam | Consistent core | Conflict or open boundary | Judgment |
| --- | --- | --- | --- |
| Proposition | Canonical fields precede selection; strictest class, refusal, assurance, and recipient duties are linked. | Singular residual measure is insufficient for multiple material effects. | Blocker CR2-B2. |
| Consequence/assurance | Three exhaustive classes, three packages, controls do not lower class, Common not exempt. | No material-harm relabeling loophole found. | Consistent. |
| Common access | Subject-presented per-target grant, viewer admission, finite budgets, no search/enumeration/publication, copy honesty, complaint/remedy. | Deployment may often be ineligible; that is an intended refusal. | Consistent and nonempty. |
| Common independence | Runtime forbidden dependencies and equivalent reconstruction are well enumerated. | Deletion/runtime manifest cannot observe Common-informed method selection. | Blocker CR2-B1. |
| Recipient projection | Recipient roots, direct experience, purpose, visible separation and noncomparability are clear. | Inherits CR2-B1 when a material derivation is designed from Common. | Blocker dependency. |
| Identity/influence | Deliberate authorized control, uniform unresolved rules, noninterference, residual risk and no Sybil-proof claim are clear. | One selected measure does not settle multi-effect availability. | Blocker CR2-B2. |
| Lifecycle/re-entry | Same-context, private continuity, unlinked admission, disputed link, recovery, remedies, old claims and repeat exit are coherent. | No X-aware unlinked branch found. | Consistent. |
| Privacy | Five permissions, protected-input noninterference, safe notice, Restricted process and post-exit behavior align. | Actual side-channel resistance remains empirical. | Consistent contract. |
| Semantics/dependencies | Object roles, copy identity, lifecycle propagation, negative states and route algebra align. | Design-choice causality is absent at the specialized Common seam. | General model consistent; CR2-B1 specialized gap. |
| Governance | Charter, constituency, separation, common control, amendment, review, appeal and terminal refusal align. | Real legitimacy/capture resistance not demonstrated. | Consistent contract, empirical residual. |
| Rating | Exactly one named output; no whole-person/universal score; progressive explanation; no-rating allowed. | Form/comprehension/calibration remain open. | Consistent. |
| Edge applications | Employment authority stays external; ESCO is scoped; S27 exercises nonemployment/no-score. | No job-first leakage found in substance. | Consistent. |

## Status and completion-language audit

The repository now distinguishes:

- **Specified threat contracts:** bounded proposition, authority separation, consequence classification, noninterference, dependency identity, route containment, output separation, refusal, lifecycle, contest, and remedy duties.
- **Candidate or selected concept mechanisms:** Common standing, structural influence rules, semantic routing, possible Markov walks, rating forms, assurance delivery, and re-entry state distinctions.
- **Undemonstrated outcomes:** useful uplift over zero-start/direct-evidence baselines, calibration, fairness/disparate impact, privacy side-channel resistance, Sybil-envelope values, anchor/governance capture resistance, recipient compliance, enforceability, notice success, remedy effectiveness, and public comprehension.

No card marks `mechanism_maturity: architecture_ready`; no card claims field-tested or independently replicated evidence. Markov propagation can lose to no propagation, rating can lose to no rating, and Common can be unavailable. The technology-limits card rejects one-human-one-node, truth from signatures, remote recall, universal semantics, and complete enforcement. Gate language describes intended rules, threat models, shape, inventory, and textual regression. These are appropriately bounded claims.

“All current leaf gates pass” in `PLAN.md` and `knowledge/log.md` is accurate as a statement about their declared checks, not conceptual readiness. G19 and the aggregate remain open. This review does not treat a stable normative status as demonstrated effectiveness.

## Serious hypotheses tested and rejected (non-findings)

1. **The Common surface is necessarily empty.** Rejected. S34 is a coherent low-stakes, externally introduced, subject-presented orientation journey, though many real uses must be refused.
2. **Common is a public directory in disguise.** Rejected. Person-level lookup, enumeration, reverse search, bulk/account-gated publication and grant reuse are expressly prohibited.
3. **A viewer can change the Common result.** Rejected. Viewer identity is accountability-only and the same value/manifest/availability/reason applies to every authorized viewer.
4. **Material copying can be called reversible.** Rejected. Human memory and screenshots are irreversible; Common eligibility requires low sensitivity and demonstrably non-material residual harm.
5. **Hidden universal human-worth score.** Rejected. The four outputs and rating presentation are separate; whole-person character/trustworthiness/employability and global rank are forbidden.
6. **Job market secretly defines the core.** Rejected. Employment is an edge and S27 uses the substrate without employment, propagation, or rating.
7. **Discovery mappings carry attenuated trust.** Rejected. Related/partial paths terminate at discovery and need separately sufficient evidence for a new assessment.
8. **Copied evidence creates corroboration.** Rejected. Canonical dependency and controlling-source identity survive copying and credential wrapping.
9. **Recipient experience validates its own prior.** Rejected. Local updating and independent validation are explicitly separated.
10. **Protected material changes ordinary availability.** Rejected normatively. Ordinary observable equivalence is broad; any exception belongs to a separate Restricted process and cannot modify standing.
11. **Unlinked re-entry creates a hidden X-aware state.** Rejected. It is ordinary admission and the system may not consult/name X; the additive counterexample violates clear prose despite passing a textual checker.
12. **Public claims recreate a post-exit dossier.** Rejected. They remain source-context-only, with no people search, cross-claim search, standing, rating, or dossier.
13. **Disconnected graphs block trustworthy decisions.** Rejected. Direct evidence may make sufficiency and assessment favorable while standing remains unavailable.
14. **The model promises Sybil prevention or zero residual gain.** Rejected. Only deliberately established control counts once; unresolved control admits residual risk. CR2-B2 concerns complete measurement, not an absolute promise.
15. **Unknown means adverse.** Rejected. Not-answerable carries no distrust claim, though a proportionate safety decision may still refuse or offer an alternative.
16. **Anchor authority self-bootstraps from graph importance.** Rejected. Mandate roots in charter/constituency and can be suspended, appealed, amended, or refused.
17. **Ratings may fuse standing, sufficiency and assessment.** Rejected. A rating presents one output and cannot silently create a composite.
18. **Notice is assumed delivered.** Rejected. Failure and stale-unconfirmed states are explicit and can suspend use.
19. **The checks claim semantic theorem proving.** Rejected for current commit. Their limitations and immutable human-review dependency are explicit.
20. **The foundation prematurely selects architecture technology.** Rejected. It chooses no language, database, formula, numeric threshold, identity provider, credential protocol, workflow engine, or UI form.

## Architecture-entry decision

Verdict: Not ready.

Exact finding counts:

- Blockers: 2
- Majors: 0
- Minors: 0
- Notes: 2

No major is bounded outside entry because there are no majors. The two blockers cannot be deferred: CR2-B1 determines the causal boundary between the Common and consequential derivations; CR2-B2 determines which integrity effects make an entire class unavailable.

### Repair order

1. Repair CR2-B1 first by defining method/configuration development and selection provenance, Common-blind or precommitted independence evidence, reviewer authority, and the exact role of the deletion counterfactual.
2. Repair CR2-B2 by making the residual envelope cover every materially decision-relevant effect with a separate like-unit tolerance/ceiling or reviewed immaterial/not-applicable branch, with strictest-effect failure.
3. Add scenarios that distinguish runtime independence from Common-informed selection and single-measure success from multi-measure failure.
4. Add only narrow textual alarms for the exact repaired wording while retaining the explicit human-semantic-review limitation.
5. Run a new immutable cold review. Do not use this rejecting report as G19 readiness evidence.

### Exact re-review scope

The next reviewer must verify a new exact clean commit and reread at least:

- `knowledge/trust/reliance-proposition.md`, `trust-model.md`, `trust-outputs.md`, `network-standing.md`, `recipient-relative-trust.md`, `bounded-substantive-assessment.md`, `identity-and-influence-plurality.md`, `semantic-object-and-dependency-model.md`, `markov-propagation-hypothesis.md`, `propagation-falsification-protocol.md`, and `stress-scenarios.md`;
- `knowledge/governance/decision-rights.md` and `constitutional-governance.md`;
- Common access, disclosure, privacy, assurance, lifecycle/re-entry, rating, and edge-application neighbors to ensure the repairs do not reopen audience or consequence bypasses;
- S07, S19, S30–S35 plus any new causal-independence and multi-measure scenarios;
- `scripts/check_scenarios.py`, `check_review_rectification.py`, `test_rebase_checks.sh`, `check_gate_wiring.py`, `check_final_review.py`, `test_all_gates.sh`, all changed gates, and all new mutants;
- all 27 + 8 + 3 + 8 preserved review items, focusing on original B1/B2/M2/M7/M12/M14/M15, F2/F4/F5, IR-B1/IR-B2, and FR-B1/FR-B3/FR-M2.

The next review must specifically run four counterfactual families:

1. Same runtime graph and dependencies, but method selected with versus without access to Common outputs.
2. Coincidental equality from precommitted independent methods versus deliberate equality-seeking reconstruction.
3. One residual effect below tolerance while another material effect exceeds or lacks a ceiling.
4. Equivalent paraphrases and additive cross-card contradictions, with the report—not automated output—owning the semantic judgment.

Architecture entry is appropriate only after those policies have one architecture-assignable answer and a new independent reviewer finds zero blockers. Real effectiveness, attack resistance, fairness, enforceability, and remedy remain later empirical obligations even after conceptual entry.
