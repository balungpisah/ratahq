# Cold adversarial conceptual review: RataHQ OKF 0.2

## Review metadata

| Item | Value |
| --- | --- |
| Repository | `/Users/laptopdp/Developer/sabrang/ratahq` |
| Baseline | `f5567a110333737d70e0dff06fda94c3a75abbd9` — *Establish RataHQ trust-ledger knowledge foundation* |
| Review date | 2026-08-27 |
| Starting point | `knowledge/index.md` |
| Posture | Independent cold review; repository completion claims, statuses, classifications, gates, and prior review dispositions were treated as untrusted assertions |
| Mutation policy | Read-only; no repository files were edited |
| Decision under review | Whether the knowledge foundation is complete and coherent enough to begin conceptual architecture |

## 1. Overall verdict

**Not ready.**

The foundation has a strong normative spine. It correctly rejects universal human worth scores, separates provenance from truth, makes ESCO an occupational pack rather than a total ontology, treats Markov propagation as a hypothesis, distinguishes system-wide standing from recipient-relative trust, and recognizes that portable trust must yield to relevant direct experience. Those are material strengths.

It is nevertheless not complete enough to constrain conceptual architecture. Four unresolved decisions sit directly on architecture seams:

1. The model has no canonical **bounded reliance proposition** identifying the entrusted act, expected behavior, beneficiary, harmed party, conditions, and failure stakes. “Domain plus purpose” is not precise enough to decide evidence, authority, routing, or permissible output.
2. **Network standing** has no coherent input-authorization, publication, purpose, and privacy contract. The cards simultaneously describe it as a shared system-wide prior, a purpose-bound output, and a derivation over privacy-authorized graph views.
3. **Person-selected disclosure** can produce a deceptively favorable `profile-complete` result from a cherry-picked but formally sufficient subset. The adverse-omission rule prevents leakage, but it does not establish representative selection.
4. The governance model is **self-grounding**. Mandates, anchors, mappings, interpreters, communities, and resolvers are required to declare authority, but the foundation never says what legitimately constitutes or constrains the authority that accepts those declarations.

Starting conceptual architecture before resolving these four points would force architecture to invent policy. That would violate the repository's own rule that draft questions are not authorization to improvise answers during implementation (`README.md:25`). Architecture work may continue only on components that do not presuppose answers to these blockers, and only if the unresolved constraints are explicitly fenced off.

## 2. Scope, method, and evidence discipline

### 2.1 Material read

I read all 56 concept cards linked from `knowledge/index.md` in full: all vision, trust, ontology, evidence, passport, rating, application, and prior-art cards. I also read:

- `knowledge/references/grid-first-consumer.txt` in full;
- `knowledge/prior-art/trust-rebase-register.md`;
- `knowledge/prior-art/trust-propagation-research.md`;
- `knowledge/log.md` and `knowledge/okf.json`;
- `GATES.md`, all nine child gate files, `PLAN.md`, and `README.md`;
- the structural, rebase, scenario, and regression check scripts relevant to the completion claims.

The checked-out `HEAD` exactly matched the requested baseline. The worktree was clean. The repository contains one root commit; there is no parent commit, unreachable object, or earlier repository state from which the claimed 36-card pre-rebase bundle can be reconstructed.

### 2.2 Mechanical validation

The repository's read-only deterministic checks passed when run against the current bundle:

- OKF and index coverage: pass;
- rebase checker: `36/36` named rows and zero forbidden job-market phrases in configured core directories;
- scenario checker: 15 expected headings and all configured phrases present;
- regression fixtures: pass.

These results establish structural conformance only. They do not establish conceptual completeness, truth of historical dispositions, attack resistance, governance legitimacy, representative disclosure, empirical utility, or status correctness. The scripts themselves make this limitation visible:

- `scripts/check_rebase.py:63-85` extracts table paths with a regular expression and scans for six configured phrases;
- `scripts/check_scenarios.py:53-74` checks headings and phrase occurrence;
- `scripts/okf_lint.py:4-14` explicitly describes its stricter checks as writer policy rather than semantic validation.

### 2.3 Prior-art verification

The four cited arXiv papers were checked against their full texts, not only the repository synthesis:

- [Trust transitivity in social networks, arXiv:1012.1358v3](https://arxiv.org/html/1012.1358v3)
- [Verifiable Credential Trust Propagation, arXiv:2308.01539v1](https://arxiv.org/html/2308.01539v1)
- [A Formal Framework for Trust Systems, arXiv:1607.02232v1](https://arxiv.org/html/1607.02232v1)
- [Solidago, arXiv:2211.01179v3](https://arxiv.org/html/2211.01179v3)

ESCO's official classification material was also checked. ESCO is an occupational and skills classification built around an occupational pillar related to ISCO-08; it does not establish person-level competence or a general ontology of human trust. See the official [ESCO classification overview](https://esco.ec.europa.eu/en/classification) and [occupations pillar](https://esco.ec.europa.eu/en/classification/occupation_main).

## 3. Lens-by-lens result

| Required lens | Result | Principal finding IDs |
| --- | --- | --- |
| North-star coherence | Directionally coherent, operationally underdefined | B1, MIN1, MIN5 |
| Global versus contextual trust | Normative distinction is clear; standing contract is not | B2, M10 |
| Ledger and graph semantics | Layer separation is sound; semantic object model and negative behavior are incomplete | M1, M2, M3 |
| Person control versus independent claims | Permission taxonomy is useful; selective disclosure, protected inputs, and authority precedence remain unsafe | B3, M8, M15 |
| Trust anchors and governance | Attack surfaces are named; legitimate constitutional root and recognition authority are absent | B4 |
| Markov and propagation | Properly labeled a hypothesis; research support and falsification protocol are too weak | M3, M5 |
| Attack and incentive resistance | Broad threat inventory; most defenses are hypotheses and compound journeys are not acceptance-tested | M7, M11, M14 |
| Ontology and ESCO | ESCO boundary is accurate; cross-mapping composition and positive transfer are unresolved | M4, MIN5 |
| Outputs and human compression | Three named outputs are separated; an unmodeled fourth assessment output and comprehension burden remain | M1, MIN4 |
| Transition to direct experience | Provisionality is explicit; validation is endogenous to recipient treatment | M6 |
| Technology and feasibility | Individual capabilities are plausible; their simultaneous contract and lifecycle guarantees need sharper limits | M8, M11, M16 |
| Completeness and status discipline | Structural inventory is complete; semantic status and gate claims are not | M12, M13, M14, MIN3 |

## 4. Findings ordered by severity

### Blockers

### B1 — The model lacks a canonical bounded reliance proposition

**Severity:** Blocker

**Location:** `knowledge/vision/north-star.md:29`; `knowledge/vision/product-boundary.md:42`; `knowledge/trust/recipient-relative-trust.md:14-16`; `knowledge/trust/edge-application-contract.md:16-28`; `knowledge/passport/purpose-profile-and-materiality.md:15`; `knowledge/rating/admissible-rating-questions.md:14-27`.

**Claim challenged:** Edge applications and recipients can constrain consequential trust by declaring a “bounded reliance purpose,” a domain, and an admissible question.

**Concrete failure path:** A mutual-aid collective considers giving a newcomer access to a medication store. It declares the purpose “community stewardship,” the domain “mutual aid,” and asks whether the person may begin with a justified trust prior. That still leaves materially different propositions collapsed together:

- Will the person follow access-control procedure?
- Will the person maintain inventory accurately?
- May the collective expose vulnerable members' identities to the person?
- May the person make emergency decisions without supervision?
- Is the beneficiary the newcomer, the collective, medicine recipients, or all three?
- Who bears harm if the prior is wrong, and what level of false acceptance is tolerable?

The same domain and purpose can therefore authorize incompatible evidence, semantic paths, recipients, and risk thresholds. A high “community stewardship” prior may be relevant to inventory work but not to confidential health-data access.

**Why existing concepts do not resolve it:** The claim envelope identifies actor, subject, activity/context, audience/purpose, affected parties, and evidence (`knowledge/evidence/authority-and-claims.md:19-38`), but that is an envelope for claims, not a canonical statement of what a recipient proposes to entrust. The purpose profile names a reliance purpose and question but does not require the entrusted act, expected behavior, protected resource, conditions, beneficiary, harmed party, reversibility, or consequence class. “Question narrower than the person” prevents some forbidden judgments but does not make the remaining reliance proposition sufficiently precise.

**Conceptual decision required:** Define a canonical **reliance proposition** before architecture. At minimum it must name the relying party, subject, entrusted action or discretion, expected behavior or outcome, relationship and conditions, domain concepts, intended beneficiary, materially exposed or harmed parties, time horizon, reversibility, consequence class, and the exact decision the projection may inform. State which fields constrain evidence sufficiency, semantic routing, anchor eligibility, output form, direct-experience relevance, and refusal.

**Affected cards:** North star, problem, product boundary, canonical vocabulary, trust model, recipient-relative trust, evidence sufficiency, network standing, edge application contract, purpose profiles, recipient duties, admissible rating questions, rating principles, direct-experience transition, stress scenarios, and job-market application.

### B2 — Network standing has an incoherent purpose, input-authorization, publication, and privacy contract

**Severity:** Blocker

**Location:** `knowledge/trust/trust-model.md:26,30,34`; `knowledge/trust/typed-trust-graph.md:35,39`; `knowledge/trust/trust-outputs.md:14-18`; `knowledge/trust/network-standing.md:14-30`; `knowledge/trust/visibility-and-derivation-authority.md:26-50`; `knowledge/vision/founding-laws.md:32-38`.

**Claim challenged:** Network standing is a shared “system-wide, domain-specific” prior while every computation is purpose-filtered, privacy-authorized, and unable to use hidden subject-controlled material.

**Concrete failure path:** Community A records valuable trust assertions privately. Person P authorizes them to recipient R1 but not R2. If those assertions participate in one shared system-wide standing result, R2 can learn from a higher score, changed band, altered percentile, different reason trace, or transition from “unavailable” to available that undisclosed support exists. If RataHQ computes a different standing for R1 and R2, the output is not a single shared system standing; it is another recipient/purpose-relative projection. If private assertions are categorically excluded, the foundation must explain which public or independently authorized edge universe can carry “community-earned trust” system-wide and whether that universe is large and legitimate enough to serve the north star.

The same ambiguity applies to purpose. `trust-model.md:34` says every output identifies a purpose. `typed-trust-graph.md:39` makes reliance purpose and privacy authorization part of every graph view. Yet `network-standing.md:14` defines the narrow question without a purpose, and its required envelope at lines 20-30 omits both purpose and derivation-authorization basis.

**Why existing concepts do not resolve it:** The five-permission taxonomy correctly separates derivation and disclosure, but it does not define the standing input universe. The protected-input rule explains what cannot leak after an input is chosen; it does not decide whether standing is public infrastructure, a purpose-specific on-demand result, a subject-authorized view, an independently governed public statistic, or an internal diagnostic. “Global in reach” and “contextual in meaning” are compatible, but they do not answer who may cause which edges to affect whose result.

**Conceptual decision required:** Choose and document one standing contract, or explicitly define several noninterchangeable modes. The decision must state:

- eligible input authorization classes;
- whether the result is public, subject-visible, recipient-delivered, or internal;
- whether it is precomputed or purpose-specific;
- how identical-domain results differ across privacy views;
- whether a recipient can compare subjects computed over different views;
- how hidden inputs satisfy a noninterference rule;
- how exit and nonparticipation affect continued computation; and
- when the output must be withheld rather than degraded.

If no coherent shared standing contract survives these constraints, demote network standing from core output to an experiment. That would not reject global graph computation; it would prevent an unresolved computation from defining the architecture.

**Affected cards:** Founding laws 5, 9, 10, and 13; canonical vocabulary; product boundary; trust model; typed trust graph; trust outputs; network standing; recipient-relative trust; visibility and derivation authority; living passport; person-controlled disclosure; identity plurality; exit; rating principles; progressive disclosure; attack model; and Markov hypothesis.

### B3 — Selective disclosure can create a deceptively favorable `profile-complete` projection

**Severity:** Blocker

**Location:** `knowledge/passport/living-passport.md:24-30`; `knowledge/passport/person-controlled-disclosure.md:29-37`; `knowledge/passport/purpose-profile-and-materiality.md:15-33`; `knowledge/trust/evidence-sufficiency.md:20-34`; `knowledge/rating/rating-principles.md:23-32`; `knowledge/rating/rating-vocabulary.md:16-23`.

**Claim challenged:** A person may select an authorized projection, the interpreter may judge only that material, and the result may honestly be labeled `profile-complete` if the disclosed material meets a public minimum without revealing or hinting at omitted claims.

**Concrete failure path:** P has six independent project reviews in the declared period: three favorable and three unfavorable. A purpose profile requires three independent recent reviews and no particular sampling rule. P discloses only the favorable three. The interpreting authority correctly sees three independent reviews, returns “profile-complete,” and authors a favorable conclusion. It never examines or hints at the hidden three. Every current non-leakage rule is obeyed, yet a normal recipient reasonably reads “profile-complete” as representative support for the stated period. The projection is formally sufficient and materially deceptive.

The failure does not require adverse evidence. A person could select the easiest three tasks, only one community, one favorable interval, or a set produced after knowing the threshold. The same problem applies to institutions and applications curating favorable inputs.

**Why existing concepts do not resolve it:** The cards sharply separate completeness of a profile from completeness of a person, which is good, but the purpose profile defines minimum coverage, not the selection process that makes coverage representative. Source independence prevents one source from masquerading as many; it does not prevent outcome-conditioned selection among independent sources. The rule that an interpreter may use only disclosed evidence removes the adverse-omission leak by giving up any ability to detect cherry-picking. Recipient duties cannot repair a projection whose label itself overstates what was established.

**Conceptual decision required:** Define disclosure-selection semantics. Conceptual options may coexist by purpose, but the projection must identify which one applies: subject-curated examples; exhaustive disclosure within a narrowly declared source/time frame; issuer- or verifier-enumerated coverage; recipient-predeclared sampling; random or rule-bound selection; or a claim limited to “the supplied set meets this minimum” with no representativeness implication. Define which regimes may support a favorable substantive conclusion and which support only illustrative evidence. Rename `profile-complete` if ordinary readers can reasonably interpret it as representative completeness.

**Affected cards:** Living passport, person-controlled disclosure, purpose profile, evidence sufficiency, visibility/derivation authority, coverage and absence, rating principles, rating vocabulary, progressive disclosure, false-completeness threat, edge application contract, recipient duties, job-market application, and stress scenarios.

### B4 — Constitutional authority is circular and can be self-bootstrapped

**Severity:** Blocker

**Location:** `knowledge/vision/founding-laws.md:40-42`; `knowledge/trust/trust-anchors-and-governance.md:18-44`; `knowledge/evidence/community-authority.md:14-27`; `knowledge/ontology/cross-vocabulary-mappings.md:14-28`; `knowledge/passport/purpose-profile-and-materiality.md:17-21`; `knowledge/evidence/dispute-due-process.md:14-22`; `knowledge/trust/visibility-and-derivation-authority.md:38-44`.

**Claim challenged:** Requiring every anchor, community, mapper, interpreter, or dispute resolver to declare its mandate, process, conflicts, and contest path is enough to make authority governable and contestable.

**Concrete failure path:** A coordinated organization creates a community with a declared constituency, writes a charter giving its committee authority to issue trust assertions, creates a vocabulary steward, approves mappings into a valued domain, names its committee as dispute resolver, and petitions for anchor status. Every object can contain a syntactically complete mandate, process, operator, conflict disclosure, and appeal to another body controlled by the same organization. A captured incumbent can perform the mirror attack by denying recognition to legitimate outsiders while satisfying public-process formalities.

At a higher level, the RataHQ authority that admits the community, approves the anchor policy, accepts the mapping steward, authorizes restricted safety use, and enforces recipient duties is never constituted. Asking “what mandate justifies that authority?” recursively produces another declaration.

**Why existing concepts do not resolve it:** The anchor card lists what a policy must declare and correctly identifies capture, concentration, change, and contest. It leaves minimum diversity and eligibility evidence open. The community card defines a declared mandate but not recognition or constitutional standing. The mapping card asks for proposers, approvers, plural review “where feasible,” and community standing to challenge but does not define who represents a contested community or who appoints the approvers. Due process permits the original source process to resolve its own disputes and allows “no competent adjudicator,” but supplies no independent appeal authority for constitutional disputes. Publicness makes power inspectable; it does not make the power legitimate.

**Conceptual decision required:** Add a constitutional governance concept that defines the legitimate root and separation of powers. It must cover constituencies, representation, charter and amendment authority, delegation chains, appointment and removal, incompatible roles, quorum and diversity, common-control analysis, funding capture, emergency suspension, independent appeal, community-recognition criteria, malicious-community exclusion evidence, minority or dissident standing, rollback, and the authority to govern RataHQ itself. Governance policy must be separate from algorithm parameters even when both are versioned together.

**Affected cards:** Founding laws, product boundary, economic alignment, trust anchors, community authority, cross-vocabulary mappings, ESCO pack, semantic routing, interpreting authority, disputes, visibility/derivation authority, edge application contract, recipient duties, attack model, network standing, Markov hypothesis, stress scenarios, and all policy manifests.

### Major findings

### M1 — Ratings introduce an unmodeled substantive assessment output

**Severity:** Major

**Location:** `knowledge/trust/trust-model.md:14-26`; `knowledge/trust/trust-outputs.md:14-34`; `knowledge/vision/vocabulary.md:21-28`; `knowledge/rating/rating-vocabulary.md:14-23`; `knowledge/rating/rating-principles.md:34-48`.

**Claim challenged:** The model has three derived outputs—network standing, recipient-relative trust, and evidence sufficiency—and a rating merely compresses exactly one named output.

**Concrete failure path:** An interpreter asks, “Were the submitted reports delivered by the agreed dates during this project?” Evidence sufficiency says the question is answerable. Network standing and recipient-relative trust are priors, not answers to that historical question. The favorable, unfavorable, mixed, or categorical `Conclusion` defined in `rating-vocabulary.md:16` is therefore a fourth thing: a substantive evidence assessment. `vocabulary.md:26` acknowledges the hole by saying a rating may summarize “another admissible interpretation,” while `trust-outputs.md:34` says a compact rating names exactly which of the three outputs it compresses.

**Why existing concepts do not resolve it:** Evidence sufficiency is explicitly not favorability (`evidence-sufficiency.md:16`). A presentation cannot create a substantive conclusion that no modeled interpretation authored. Calling the conclusion a “rating” collapses interpretation and presentation, weakening lineage, lifecycle, authority, and contest semantics.

**Conceptual decision required:** Either add a separately named **bounded substantive assessment** output, with question, interpreter, method, inputs, conclusion, uncertainty, lifecycle, and contest contract, or prohibit ratings from expressing favorable/unfavorable substantive conclusions and limit them to presentation of one of the three existing outputs. Do not choose a scoring formula.

**Affected cards:** Canonical vocabulary, trust model, trust outputs, evidence sufficiency, purpose profiles, rating principles, rating vocabulary, progressive disclosure, rating-form question, claim lifecycle, and rebase register.

### M2 — Ledger assertions, observations, evidence, credentials, interpretations, and graph relations lack a canonical type/dependency model

**Severity:** Major

**Location:** `knowledge/trust/trust-ledger.md:14-31`; `knowledge/evidence/authority-and-claims.md:15-38`; `knowledge/evidence/evidence-kinds.md:14-52`; `knowledge/trust/typed-trust-graph.md:16-31`.

**Claim challenged:** The current vocabulary sufficiently distinguishes ledger material and makes every consequential edge reproducible.

**Concrete failure path:** A signed credential says that an app observed P merge a software change, and a reviewer later judges the outcome sound. The same record can currently be described as a credential, an app-witnessed evidence claim, an evidence reference, a trust assertion basis, a reviewed outcome, a derived interpretation, a graph node, and one or more graph edges. If an issuer revokes the credential, it is unclear whether the observation is revoked, its authentication is invalidated, the review remains, the support edge becomes inactive, or a credential-status edge changes. If two exports repeat the same upstream observation, deduplication depends on an unspecified dependency identity.

**Why existing concepts do not resolve it:** The claim envelope supplies fields, and the facet model correctly permits multiple facets, but no card defines semantic identity, nesting, dependency direction, or lifecycle propagation among event, observation, claim, artifact, credential, assessment, trust assertion, policy event, and derived graph relation. “Each entry uses the claim envelope or an equally explicit policy-event envelope” leaves the type distinction open at precisely the point where graph construction needs it.

**Conceptual decision required:** Define a technology-neutral semantic object model and dependency rules. Specify what can assert what; what is primary versus derived; how artifacts support claims; how credentials package claims; how observations differ from interpretations; how trust assertions differ from evidence about behavior; how mappings and policies differ from subject claims; and which lifecycle event invalidates, supersedes, or merely qualifies which dependent object.

**Affected cards:** Canonical vocabulary, trust ledger, typed graph, authority and claims, evidence kinds, claim lifecycle, progressive disclosure, copied/dependent source defenses, visibility manifests, and re-derivation rules.

### M3 — Negative, cautionary, missing, and conflicting signals have storage semantics but no output or propagation semantics

**Severity:** Major

**Location:** `knowledge/trust/trust-ledger.md:20-33`; `knowledge/trust/typed-trust-graph.md:20-31`; `knowledge/trust/visibility-and-derivation-authority.md:42-46`; `knowledge/trust/markov-propagation-hypothesis.md:24-35`; `knowledge/trust/trust-outputs.md:14-34`.

**Claim challenged:** The stable trust model is complete enough even though negative and conflicting evidence are acknowledged as unresolved propagation details.

**Concrete failure path:** P has many favorable endorsements and two authoritative, recent, independently supported cautions about a narrowly defined safety procedure. A positive-only walk returns high standing. Current cards allow the cautions to constrain sufficiency, trigger review, or appear as contested claims, but do not say which response is obligatory, whether a standing result may still be delivered, whether the cautions create a separate channel, or whether a safety-specific relationship is ineligible. Another implementation could exclude all adverse claims from standing and still claim conformance; a third could turn them into confidence reductions that leak restricted information.

**Why existing concepts do not resolve it:** `visibility-and-derivation-authority.md:46` explicitly says propagation semantics remain unselected. The Markov card lists signed and conflicting behavior as an obligation but supplies no safe representational boundary for a positive random walk. Due process governs claims, not how resolved adverse evidence changes outputs. Unknown and missing states are distinguished, but there is no conflict calculus.

**Conceptual decision required:** Specify the conceptual roles available to negative, cautionary, contradicted, disputed, missing, and resolved-unfavorable material. Decide when each excludes an edge, blocks an output, narrows a question, creates a parallel nonpropagating channel, changes uncertainty, or requires human review. Identify which relationships must never be represented by positive random-walk mass. Keep any numeric signed model open.

**Affected cards:** Trust ledger, typed graph, trust model, trust outputs, network standing, recipient-relative trust, evidence sufficiency, visibility authority, Markov hypothesis, disputes, claim lifecycle, rating principles, and attack model.

### M4 — Cross-vocabulary mappings have no safe composition algebra

**Severity:** Major

**Location:** `knowledge/ontology/semantic-routing.md:18-34`; `knowledge/ontology/cross-vocabulary-mappings.md:14-28`; `knowledge/evidence/semantic-portability.md:26-30`; `knowledge/trust/typed-trust-graph.md:28-35`.

**Claim challenged:** Explicit, versioned, directional mapping relations constrain where trust may travel strongly enough to prevent context laundering.

**Concrete failure path:** A local “maintainer” role is `related` to software maintenance for discovery. Software maintenance is `broader` than security-patch maintenance. A third pack marks security-patch maintenance as `related` to a safety-steward role. Each mapping is individually defensible and purpose-limited. A path-finding implementation composes them and lets general maintainer trust reach a safety reliance question. No single permissive mapping exists to contest; the laundering arises from composition.

**Why existing concepts do not resolve it:** The cards distinguish relation types, direction, version, evidence, confidence, and discovery-only use. They do not define which relation sequences compose, whether `related` is terminal, how incompatibility propagates, whether confidence or attenuation composes, maximum semantic hop count, cycle treatment, or whether purpose restrictions intersect. “Ontology determines where” is therefore not yet executable as a conceptual rule.

**Conceptual decision required:** Define a conservative semantic path algebra: composable and noncomposable relations, direction rules, purpose and authority intersection, discovery-only barriers, incompatible-path precedence, cycle and hop limits, evidence requirements, path-level approval, and contest/impact behavior for composed routes. No representation language needs to be selected.

**Affected cards:** Semantic routing, cross-vocabulary mappings, ESCO pack, semantic portability, typed graph, network standing, Markov construction, reason traces, mapping-capture threat, and stress scenarios S02/S03/S10.

### M5 — The research synthesis overstates support, and the propagation experiment cannot yet falsify the hypothesis

**Severity:** Major

**Location:** `knowledge/prior-art/trust-propagation-research.md:14-44`; `knowledge/trust/markov-propagation-hypothesis.md:51-53`; `knowledge/trust/direct-experience-transition.md:38`; `knowledge/trust/technology-affordances-and-limits.md:50-52`.

**Claim challenged:** The four papers “jointly support” a global typed substrate with contextual projections, lifecycle-aware edges, bounded influence, and the proposed evaluation path.

**Concrete failure path:** A design team treats the synthesis as evidence that a typed restartable walk is the literature-backed default and spends architecture effort optimizing it. In fact:

- arXiv:1012.1358 models directed pairwise path trust and attenuation; it criticizes several global stochastic-normalization and loop-counting behaviors and does not validate typed, contextual, signed, or attack-resistant standing.
- arXiv:2308.01539 demonstrates scoped credential/delegation relationships in a specific SSI/blockchain hierarchy. It does not validate general human trust, recipient-relative quantitative standing, collusion resistance, or broad cross-domain transfer.
- arXiv:1607.02232 supplies a formal process framework and threat vocabulary. It does not report completed model-checking evidence for RataHQ-like policies or deployment behavior.
- arXiv:2211.01179 describes modular scalar scoring with pretrust/vouches and narrow module-level bounded-influence properties in Tournesol. It does not provide end-to-end coalition resistance, contextual interpersonal trust, semantic routing, or direct-experience calibration.

The proposed experiment then says to measure cold-start utility, attack gain, semantic leakage, explanation fidelity, and disparate impact but defines no target outcome, independent assessment procedure, graph family distribution, attacker budget, maximum acceptable leakage, minimum benefit, or rejection threshold. Almost any result could be narrated as encouraging.

**Why existing concepts do not resolve it:** The repository does label the formula a hypothesis and states important limitations. Disclosure of uncertainty is not equivalent to a falsifiable decision rule. The research card does not mark, claim by claim, what is directly paper-supported, what is RataHQ synthesis, and what is unsupported product intuition. “Compare with baselines” is necessary but insufficient without precommitted failure criteria.

**Conceptual decision required:** Correct the paper-evidence statements and create an evidence ledger with three labels: directly supported by source, RataHQ synthesis, and untested intuition. Before selecting propagation, preregister outcome definitions, independent direct-experience labels, baseline set, graph families, attacker capabilities and budgets, semantic-leak tests, concentration and seed sensitivity limits, exclusion/fairness measures, explanation-faithfulness tests, minimum useful lift, and rejection thresholds. Include the possibility that no propagation baseline wins.

**Affected cards:** Trust propagation research, Markov hypothesis, technology feasibility, direct-experience transition, network standing, anchors, attack model, stress scenarios, PLAN/G17, and GATES G11/G17/G19.

### M6 — Recipient-controlled direct experience cannot independently validate the borrowed prior

**Severity:** Major

**Location:** `knowledge/trust/direct-experience-transition.md:18-38`; `knowledge/trust/recipient-relative-trust.md:20-39`; `knowledge/trust/visibility-and-derivation-authority.md:34-36`; `knowledge/trust/stress-scenarios.md:72-74`.

**Claim challenged:** Later direct experience can both supersede borrowed trust and validate whether the initial projection was useful.

**Concrete failure path:** A recipient sees a low or uncertain prior and assigns P only trivial tasks, excludes P from information, observes no relevant high-trust behavior, and records “insufficient direct evidence.” Another recipient sees a high prior, gives P better support and meaningful opportunities, and observes success. The measured outcome is caused partly by the prior and recipient treatment. In an abusive case, a manager assigns an impossible task, withholds resources, calls failure “direct experience,” and uses it to suppress P locally. The recipient-private scope prevents automatic export but does not make the local update fair or make the experience an independent validation label.

**Why existing concepts do not resolve it:** The card correctly states that interaction count is insufficient and that direct evidence must follow provenance, independence, lifecycle, and contest discipline. It does not define adequate exposure, observation opportunity, treatment confounding, censoring, recipient conflict, independent assessor, or what later outcome is being predicted. S15 assumes relevant experience simply accumulates.

**Conceptual decision required:** Define the direct-experience contract: relevant behavior, minimum observation opportunity, who controls exposure, evidence of conditions and support, independence criteria, treatment-confounding annotation, coercion and retaliation handling, contradictory evidence, domain/role changes, absence, update speed, and when an external assessor is needed for validation. Separate “the recipient may update its own prior” from “this outcome validates the portable model.”

**Affected cards:** Direct-experience transition, recipient-relative trust, visibility authority, claim envelope, evidence sufficiency, disputes, attack model, S15, job-market application, and propagation verification.

### M7 — Pseudonym non-linkage conflicts with Sybil resistance and duplicate-influence control

**Severity:** Major

**Location:** `knowledge/passport/identity-plurality.md:13-21`; `knowledge/trust/typed-trust-graph.md:27,39`; `knowledge/rating/attack-model.md:23-25`; `knowledge/trust/stress-scenarios.md:40-42,64-66`.

**Claim challenged:** RataHQ can preserve hidden linkage, prevent fraudulent double counting, and limit Sybil influence without revealing or using the linkage in a way that affects outputs.

**Concrete failure path:** One person controls ten legitimate-looking pseudonyms. They endorse each other and participate in separate communities. RataHQ privately knows some linkages. `identity-plurality.md:19` prohibits using a hidden linkage to deduplicate, propagate, score, warn, or imply activity in a way that reveals the connection. If the standing computation treats the identities as independent, the person gains influence. If it deduplicates or caps them, a recipient can probe output changes and infer linkage. If RataHQ does not know the link, the proposed source-independence and Sybil defenses cannot establish common control.

**Why existing concepts do not resolve it:** The card forbids double counting “within one authorized projection” when a combined view is requested, but system-wide standing and third-party endorsement influence are not limited to such a view. The attack model lists plural identity assurance, attenuation, and bounded influence as hypotheses; none resolves the privacy/integrity tradeoff or defines acceptable residual risk.

**Conceptual decision required:** Define a purpose-specific identity/influence invariant. It must say when personhood, account continuity, common control, or source independence may affect a computation; what can be proved without recipient-visible linkage; what pseudonymous identities may do across contexts; how nonparticipating identities are protected; what residual Sybil risk is accepted; and which outputs become unavailable if the invariant cannot be met. No identity protocol needs to be chosen.

**Affected cards:** Identity plurality, typed graph, network standing, recipient-relative trust, evidence independence, visibility authority, anchors, attack model, S07/S13, and technology limits.

### M8 — Protected inputs can still leak through availability, confidence, and exclusion behavior

**Severity:** Major

**Location:** `knowledge/trust/visibility-and-derivation-authority.md:26-50`; `knowledge/trust/network-standing.md:38-40`; `knowledge/trust/evidence-sufficiency.md:30-34`; `knowledge/rating/progressive-disclosure.md:64-70`.

**Claim challenged:** Separating derivation, disclosure, and explanation authority prevents hidden or inaccessible material from signaling its existence.

**Concrete failure path:** A confidential safety allegation cannot be shown to the subject or recipient. The protected-input rule requires exclusion, a narrower output, or `unavailable`; progressive disclosure says inaccessible proof should reduce visible confidence or usability. A recipient compares otherwise identical requests before and after the allegation and sees the output become unavailable or confidence fall. The content is hidden, but the existence and adverse materiality of the protected input leak. An “aggregate exclusion reason” can be equally revealing when the subject has few claims.

**Why existing concepts do not resolve it:** The cards state both a strong noninterference promise—hidden material must not lower, raise, qualify, or otherwise affect the result—and a safety rule under which inaccessible material changes output availability or confidence. The unspecified “separately governed safety or legal process” is an exception broad enough to carry secret power but has no authority, threshold, notice, sunset, independent review, or remedy contract.

**Conceptual decision required:** Define protected-input noninterference and its explicit exceptions. State what observable outputs must remain indistinguishable, when a restricted safety process may depart from that rule, who authorizes it, the minimum evidence and consequence threshold, whether the recipient receives any signal, how the subject receives safe notice and representation, aggregation safeguards, audit, expiry, and remedy. If useful explanation cannot be provided, state the permissible maximum claim rather than promising both secrecy and full explanation.

**Affected cards:** Visibility authority, evidence sufficiency, person-controlled disclosure, purpose profiles, progressive disclosure, network-standing failure behavior, confidential claim envelope, disputes, recipient duties, technology limits, and stress scenarios.

### M9 — Exit does not define whether RataHQ may continue an ambient dossier or standing for a nonparticipant

**Severity:** Major

**Location:** `knowledge/vision/north-star.md:25`; `knowledge/vision/product-boundary.md:31-40`; `knowledge/passport/living-passport.md:32-36`; `knowledge/passport/retention-erasure-and-exit.md:28-34`; `knowledge/trust/network-standing.md:12-18`.

**Claim challenged:** A person can exit while independently governed public or community assertions remain, without RataHQ becoming an ambient dossier.

**Concrete failure path:** P exits, closes the passport, and authorizes no future projections. Several communities retain assertions under their own claimed lawful bases. RataHQ continues to derive system-wide standing for P and makes it available to recipients who know P's identity. P is no longer a participant but remains a ranked graph subject. Alternatively, RataHQ stops projections, making network standing dependent on participation and potentially allowing a subject to suppress independently public safety or governance claims. The current text permits both readings.

**Why existing concepts do not resolve it:** The exit card says P can stop “future subject-authorized projections” and that an independent public assertion cannot be relabeled as participation. It does not say whether recipient-requested standing, graph path discovery, indexability, identity resolution, or derived interpretations may continue. The anti-dossier boundary describes the interface default, not computation about nonparticipants.

**Conceptual decision required:** Define nonparticipant and post-exit states. Specify ongoing admission, retention, identity resolution, graph eligibility, output eligibility, discoverability, notice, contest, erasure, public-claim handling, and whether independent claims can support a recipient projection after participation ends. Distinguish a public claim archive from a person-centered passport and from system standing.

**Affected cards:** North star, product boundary, living passport, exit, ledger, network standing, visibility authority, recipient duties, identity plurality, and stress scenarios.

### M10 — “Unknown” and “not answerable” cannot be made non-adverse merely by contract

**Severity:** Major

**Location:** `knowledge/vision/founding-laws.md:52-54`; `knowledge/trust/network-standing.md:38-40`; `knowledge/trust/evidence-sufficiency.md:32-34`; `knowledge/passport/purpose-profile-and-materiality.md:23-33`; `knowledge/passport/recipient-duties.md:19-29`.

**Claim challenged:** A recipient can be required not to treat `unknown`, `standing unavailable`, `not disclosed`, or `not answerable` as adverse evidence while remaining responsible for a prudent consequential decision.

**Concrete failure path:** A recipient is deciding whether to grant unsupervised access to vulnerable people. Evidence is not answerable. The recipient must not infer that P is untrustworthy, but it may reasonably decline unsupervised access because the risk cannot be evaluated. From P's perspective the result is materially adverse. A less scrupulous recipient can always describe exclusion as “lack of affirmative qualification” rather than a negative inference, defeating the contract.

**Why existing concepts do not resolve it:** The epistemic distinction is sound: absence is not adverse evidence. The cards conflate that with a behavioral prohibition against every adverse consequence. Recipient duties retain substantive decision responsibility but do not state when risk-sensitive nonreliance is permissible, when an alternative process or supervision must be offered, or how to detect disguised adverse inference.

**Conceptual decision required:** Separate **epistemic meaning** from **permissible decision response**. Define when a recipient may act conservatively under uncertainty; proportionate alternatives; notice and explanation; whether a purpose is incompatible if it structurally requires complete evidence; disparate-impact review; and the remedy for treating unknown as a proxy for disfavored identity or community. Avoid promising that uncertainty will never produce an unfavorable decision.

**Affected cards:** Founding laws, evidence sufficiency, purpose profiles, recipient duties, product boundary, admissible questions, network standing, job-market application, and stress scenarios.

### M11 — Recipient recombination controls are predominantly detective and remedial but are presented as a resolved boundary

**Severity:** Major

**Location:** `knowledge/passport/recipient-duties.md:13-39`; `knowledge/rating/attack-model.md:37-38`; `knowledge/rating/progressive-disclosure.md:64-70`; `knowledge/prior-art/cold-review-reconciliation.md:20-22`; `GATES.md:35-38`.

**Claim challenged:** Purpose, recombination, onward-use, retention, audit, and remedy duties resolve the recipient-behavior blocker conceptually.

**Concrete failure path:** A recipient saves the first-glance result, strips its metadata, combines it with another vendor's score, uses it as a cutoff, and denies doing so. RataHQ may have a delivery receipt but no evidence of internal use, no ability to recall a screenshot, and no practical remedy for the lost opportunity. A downstream processor that never directly accepted the RataHQ contract can repeat the misuse.

**Why existing concepts do not resolve it:** The recipient-duty card is unusually honest that technical prevention and recall are not promised. The attack model calls prevention imperfect. That honesty means the risk is not conceptually resolved; the foundation still lacks an assurance-level model saying which duties are technical, contractual, audited, legally enforceable, voluntarily attested, or merely requested, and which applications are too consequential for weak enforcement.

**Conceptual decision required:** Define recipient and downstream assurance classes, evidence of acceptance and use, audit rights, prohibited transformation, onward-recipient privity, breach detection, sanctions, compensation or other remedy, suspension, high-stakes minimum controls, and the honest failure state when enforcement is unavailable. Revise prior-review and gate claims from “resolved” to “bounded but enforcement-dependent.”

**Affected cards:** Recipient duties, product boundary, edge contract, progressive disclosure, attack model, purpose profiles, economic alignment, exit, cold-review reconciliation, stress scenario S14, and GATES.

### M12 — Gate evidence is stale and proves presence, not conceptual completion

**Severity:** Major

**Location:** `GATES.md:5-8,25-33,72-80,92-98`; `gates/leaf-passport.md:5-18`; `gates/leaf-vision.md:10-18`; `gates/node-foundation.md:5-11`; `scripts/check_rebase.py:58-85`; `scripts/check_scenarios.py:46-74`.

**Claim challenged:** All child gates are met, the rebase is complete, the hidden-adverse contradiction is repaired, and a four-pass audit found no falsely stable mechanism or unsupported completion claim.

**Concrete failure path:** The top-level gate checker reports all child gates met because it reads checked boxes and evidence text. Yet `gates/leaf-passport.md:6,16` requires `knowledge/passport/job-market-integration.md`, which does not exist after the rebase. `gates/leaf-vision.md:11,16` searches for removed legacy phrases such as `job-market`, `ranking authority`, and `hiring decision` in current core vision cards. Running those commands now fails. Nevertheless `GATES.md:G1` remains checked. G19 asserts no contradiction or falsely stable mechanism, while this review identifies both.

**Why existing concepts do not resolve it:** Top-level deterministic tests validate current file structure and configured phrases. They do not execute every child check, and none examines the semantics of the evidence assertions. A checked Markdown gate is historical testimony, not executable proof. The rebase and scenario scripts can be satisfied by expected text without the concepts resolving the named threats.

**Conceptual decision required:** Reclassify archival gates as historical or update them to current paths and execute them transitively. Separate structural gates, consistency gates, empirical gates, governance gates, and independent-review findings. Reset G1, G6, G13, G14, G15, G17, and G19 to the level actually proved. Do not use phrase presence as evidence that a mechanism is complete.

**Affected cards:** GATES.md, all child gate files, PLAN status log, cold-review reconciliation, trust-rebase register, research synthesis, and status discipline across the bundle.

### M13 — The pre-rebase disposition register cannot prove historical honesty, and one visible disposition conflicts with the current vocabulary

**Severity:** Major

**Location:** `knowledge/prior-art/trust-rebase-register.md:12-55`; `scripts/check_rebase.py:12-45,63-85`; `knowledge/prior-art/cold-review-reconciliation.md:12-46`; `knowledge/vision/vocabulary.md:24-28`; `knowledge/trust/trust-outputs.md:32-34`.

**Claim challenged:** The stable register “proves” every pre-rebase concept was reread and honestly generalized, retained, moved, or preserved.

**Concrete failure path:** A disposition author can list all 36 hard-coded paths and write a favorable treatment sentence for each. The checker reports complete even if the old card never existed, its content was materially dropped, or its disposition is inaccurate. This baseline is the root commit, so there is no parent snapshot or original review artifact in Git against which the table can be audited. The visible current inconsistency illustrates the problem: the register says ratings are optional presentations of “one named trust output” (`trust-rebase-register.md:44`), while canonical vocabulary permits a rating to summarize “another admissible interpretation” (`vocabulary.md:26`).

**Why existing concepts do not resolve it:** The Grid source report preserves one external testimony artifact, but it is not the pre-rebase bundle. `cold-review-reconciliation.md` reports conclusions from two reviews without including the review texts. Regex coverage proves inventory against a hard-coded set, not preservation or honest classification.

**Conceptual decision required:** Downgrade “proves” to “asserts” unless the pre-rebase snapshot and original reviews are added as immutable source material or otherwise independently addressable. For each disposition, link an old content hash or excerpt, successor, and rationale. Reconcile the rating-output inconsistency. Treat unverifiable history as a verification limitation, not a completed gate.

**Affected cards:** Trust-rebase register, inheritance register, cold-review reconciliation, canonical vocabulary, trust outputs, rating principles, check_rebase.py claims, G15, G19, and PLAN status.

### M14 — The stress suite names broad attacks but omits decisive cross-layer and honest failure journeys

**Severity:** Major

**Location:** `knowledge/trust/stress-scenarios.md:12-76`; `knowledge/rating/attack-model.md:19-58`; `scripts/check_scenarios.py:12-43`.

**Claim challenged:** Fifteen scenarios adequately cover honest cold-start, semantic containment, adversarial resistance, governance, privacy, lifecycle, and transition to direct experience.

**Concrete failure path:** An implementation passes all 15 one-paragraph scenarios while still:

- issuing a favorable `profile-complete` result from a cherry-picked subset;
- leaking a confidential safety claim through `standing unavailable`;
- continuing standing for a person who exited;
- allowing repeated evidence copied through multiple credentials;
- composing individually legitimate mappings into a laundering path;
- treating ten hidden linked pseudonyms as independent;
- validating a prior against recipient-manufactured “direct experience”;
- failing to notify an offline recipient of revocation; or
- combining a Sybil farm, captured mapper, manipulated anchor, and recipient laundering in one attack.

**Why existing concepts do not resolve it:** The attack model mentions copied evidence, disputes, volume, false completeness, cohort manipulation, and compound attacks, but most have no acceptance scenario. `check_scenarios.py` verifies exact headings and phrase pairs, not expected state transitions, output envelopes, authority decisions, or failure behavior. S09 combines infiltration and anchor capture but assumes the governance controls whose legitimate authority is missing.

**Conceptual decision required:** Expand the suite with the missing journeys listed in section 9 of this review. Give every scenario structured preconditions, actors, authority boundaries, permitted inputs, expected output state, explanation, noninterference expectation, lifecycle events, remedy, and explicit fail criteria. Add compound scenarios; do not count threat-name occurrence as coverage.

**Affected cards:** Stress scenarios, attack model, disclosure, visibility authority, identity plurality, exit, lifecycle, mappings, direct experience, recipient duties, gate checker, G14, and G19.

### M15 — The five permission classes do not assign decision rights or conflict precedence

**Severity:** Major

**Location:** `knowledge/trust/visibility-and-derivation-authority.md:14-22`; `knowledge/vision/product-boundary.md:42`; `knowledge/passport/person-controlled-disclosure.md:29-37`; `knowledge/passport/purpose-profile-and-materiality.md:17-21`; `knowledge/trust/edge-application-contract.md:16-28`.

**Claim challenged:** Separating admission, retention, derivation, disclosure, and explanation authority resolves conflict between person control and independent claims.

**Concrete failure path:** A community independently issues a claim, the person refuses disclosure, a recipient requests a safety projection, an interpreter believes the claim is material, RataHQ has a legal retention duty, and the source imposes confidentiality. The cards name five distinct permissions but do not identify who decides each, whose decision is necessary or sufficient, what happens when permissions conflict, or who can override whom. An application operator could treat its purpose profile as derivation authority; RataHQ could treat admission as implied retention; an independent claimant could treat source authority as disclosure authority.

**Why existing concepts do not resolve it:** “No permission implies another” is a useful invariant, but a taxonomy is not a decision-rights model. Product-boundary language gives RataHQ broad governance power, person-control language gives the subject disclosure choice, and independent-claim language gives the claimant source authority. There is no precedence, joint-authorization, refusal, or appeal matrix.

**Conceptual decision required:** Define a decision-rights matrix for each material class and permission: proposer, authorizer, veto holder, accountable operator, reviewer, appeal body, emergency override, notice obligation, and terminal refusal state. Distinguish claim authority, data-control rights, public-law basis, interpreting authority, RataHQ policy authority, and recipient reliance authority.

**Affected cards:** Visibility authority, product boundary, person disclosure, purpose profiles, trust ledger admission, exit, recipient duties, community authority, confidential claims, disputes, and edge contracts.

### M16 — Lifecycle notice and re-derivation promises lack a delivery-failure contract

**Severity:** Major

**Location:** `knowledge/evidence/claim-lifecycle.md:43-47`; `knowledge/passport/retention-erasure-and-exit.md:19-32`; `knowledge/passport/recipient-duties.md:19-37`; `knowledge/trust/technology-affordances-and-limits.md:18-30`.

**Claim challenged:** Revocation, correction, erasure, mapping change, source compromise, or method change can mark downstream conclusions stale and notify retaining recipients in practice.

**Concrete failure path:** A recipient downloads a fixed snapshot, later changes contact details, goes offline, delegates the decision to a processor, or retains a transformed copy. An issuer is compromised and claims are revoked. RataHQ emits a notice but cannot establish receipt or stop use. The recipient makes a consequential decision from the stale output. The current cards say recipients “receive” notices and “accept” updates but define no state for undelivered, unacknowledged, expired-subscription, transformed, or unreachable copies.

**Why existing concepts do not resolve it:** Delivery receipts and update signals are technologically plausible, but a signal is not lifecycle convergence. The recipient card acknowledges that past receipt cannot be recalled, yet the lifecycle card describes notice as an expected transition without specifying TTLs, required refresh, acknowledgement, high-stakes fail-closed behavior, or responsibility after delivery failure.

**Conceptual decision required:** Define projection update modes and failure states: live subscription, expiring artifact, fixed historical snapshot, mandatory online freshness check, delivered/acknowledged/failed notice, downstream delegation, and stale-use liability. State minimum lifecycle assurance by consequence class and when a projection must be unusable without refresh.

**Affected cards:** Claim lifecycle, exit, recipient duties, technology limits, projection vocabulary, edge application contract, compromised-source scenario, progressive disclosure, and remedies.

### Minor findings

### MIN1 — Employment is formally at the edge but still supplies most of the core's tacit examples

**Severity:** Minor

**Location:** `knowledge/vision/north-star.md:16,29`; `knowledge/passport/living-passport.md:32-34`; `knowledge/evidence/activity-spectrum.md:18-25`; `knowledge/passport/three-clocks.md:21-27`; `knowledge/trust/stress-scenarios.md:24-30`.

**Claim challenged:** The job-market use no longer shapes the core.

**Concrete failure path:** A team uses roles, reviewed outcomes, credentials, capability questions, current availability, and contribution histories as the default schema, then discovers that mutual-aid confidentiality, community access, care, delegation, restorative practice, and shared-resource risk require different reliance propositions and evidence authorities. Employment did not appear as a forbidden phrase, but its mental model still shaped the primitives.

**Why existing concepts do not resolve it:** The core names several nonemployment domains and the edge boundary is explicit. There is no complete nonemployment journey demonstrating that the same cards work without translating the relationship into a job-like capability assessment.

**Conceptual decision required:** Add at least two end-to-end nonemployment journeys with distinct beneficiaries and harmed parties, including one in which no rating and no propagation are appropriate.

**Affected cards:** North star, bounded reliance proposition, evidence/activity examples, living passport, stress scenarios, and edge contract.

### MIN2 — “Coverage” is overloaded across graph reach, evidence observation, and disclosure selection

**Severity:** Minor

**Location:** `knowledge/trust/network-standing.md:27-28,40`; `knowledge/rating/rating-vocabulary.md:16-23`; `knowledge/passport/coverage-and-unobserved-contribution.md:17-26`; `knowledge/passport/purpose-profile-and-materiality.md:15,25-31`.

**Claim challenged:** Readers can distinguish all uses of coverage without ambiguity.

**Concrete failure path:** A projection says “limited coverage.” A recipient cannot tell whether few graph nodes were reachable, relevant activity was not observed, the person selected a narrow disclosure window, a source was not integrated, proof was inaccessible, or a comparison population was incomplete. Those states imply different uncertainty and remedies.

**Why existing concepts do not resolve it:** Individual cards define their local meanings, but the canonical vocabulary does not name graph coverage, observational coverage, source integration, disclosure scope, and profile satisfaction separately.

**Conceptual decision required:** Give each coverage dimension a canonical term and define how a projection displays them without collapsing them.

**Affected cards:** Canonical vocabulary, network standing, coverage/absence, evidence sufficiency, rating vocabulary, purpose profiles, and progressive disclosure.

### MIN3 — “Conceptual architecture” is used for both the next phase and a completed current model

**Severity:** Minor

**Location:** `knowledge/trust/trust-model.md:41`; `PLAN.md:17-18,35-42`; `README.md:3`; `GATES.md:1-3`.

**Claim challenged:** Project phase boundaries are clear.

**Concrete failure path:** One reviewer interprets the stable trust model as completed conceptual architecture because it says exactly that; another interprets architecture as not yet begun because README and PLAN say no architecture is selected and the current gate is a conceptual foundation. Open mechanisms can then be smuggled into architecture as already decided.

**Why existing concepts do not resolve it:** The repository distinguishes storage/service architecture from semantics, but uses the same phase label for both.

**Conceptual decision required:** Rename the current artifact “conceptual model” or “knowledge foundation,” define the entry and exit criteria for conceptual architecture, and reserve “architecture” for the next decision layer.

**Affected cards:** Trust model, PLAN, README, GATES, and status discipline.

### MIN4 — Progressive disclosure may bury rather than solve essential qualification burden

**Severity:** Minor

**Location:** `knowledge/rating/progressive-disclosure.md:15-31,33-70`; `knowledge/trust/network-standing.md:18-34`; `knowledge/rating/rating-form-open-question.md:31-53`.

**Claim challenged:** Three disclosure depths make complex standing, uncertainty, anchor policy, graph version, comparison population, and evidence limitations usable under limited human attention.

**Concrete failure path:** A first-glance reader sees a salient band or conclusion and skips method version, anchor concentration, source coverage, mapping depth, and uncertainty. Moving those qualifications to depth two does not neutralize anchoring on the first-glance result. Showing every required qualifier at depth one may instead eliminate the promised compression.

**Why existing concepts do not resolve it:** The rating-form card correctly requires comprehension and misuse studies, but the stable progressive-disclosure card treats three depths as a settled semantic solution before evidence shows which qualifications must be unavoidable at the point of consequence.

**Conceptual decision required:** Mark the depth model's invariant content stable but keep qualification placement and sufficiency open. Define comprehension and misuse failure criteria, including whether a compact rating is worse than a concise evidence summary or no rating.

**Affected cards:** Progressive disclosure, rating-form question, network standing, rating principles, recipient duties, and stress scenarios.

### MIN5 — The surgeon-to-software-engineer case proves refusal, not useful cross-boundary transfer

**Severity:** Minor

**Location:** `knowledge/ontology/esco-vocabulary-pack.md:14-18`; `knowledge/trust/stress-scenarios.md:20-26`; `knowledge/applications/job-market.md:32-34`.

**Claim challenged:** The example demonstrates that the semantic model both contains leakage and supports legitimate portability.

**Concrete failure path:** The system correctly refuses to infer software competence from surgical standing. It still has no worked positive case showing which separately evidenced generic behaviors—team coordination, incident discipline, documentation, or learning—may travel, under which mapping relation, authority, attenuation, and reliance proposition. An implementation can pass S03 by blocking all cross-domain paths, defeating the north star.

**Why existing concepts do not resolve it:** S02 says adjacent transfer may be attenuated, but it has no concrete mapping or outcome. The ESCO card accurately says occupation-skill relations do not prove personal skill. That containment is necessary but not evidence that useful transfer works.

**Conceptual decision required:** Add a paired positive/negative worked example. Show one prohibited inference and one permitted discovery or prior, including independent evidence, mapping direction, purpose, path limits, and why the result is not competence transfer.

**Affected cards:** Semantic routing, ESCO pack, mappings, S02/S03, job-market application, and propagation experiment.

### Notes

### N1 — “Stable” needs two axes rather than one

**Severity:** Note

**Location:** `PLAN.md:17`; all concept frontmatter.

**Claim challenged:** One `stable`/`draft` axis can faithfully represent both normative agreement and mechanism maturity.

**Concrete failure path:** A stable card contains a sound invariant such as “unknown is not distrust” beside an unresolved operational promise such as no adverse effect, downstream enforcement, or protected-input explanation. Readers treat the whole card as architecture-ready.

**Why existing concepts do not resolve it:** The plan says stable cards hold agreed invariants, but many cards mix invariants with mechanisms, empirical claims, and governance procedures.

**Conceptual decision required:** Track at least `normative_stability`, `mechanism_maturity`, and `evidence_level`, or split mixed cards so one status has one meaning.

**Affected cards:** Status audit in section 8 and all gate/completion claims.

### N2 — The first-consumer report is valuable testimony, not independent product validation

**Severity:** Note

**Location:** `knowledge/references/grid-first-consumer.txt`; `knowledge/prior-art/grid-lineage.md:17-49`; `knowledge/prior-art/first-consumer-lessons.md:13-50`.

**Claim challenged:** Consumer-tested Grid behavior can be treated as verified support for current RataHQ semantics.

**Concrete failure path:** A team imports an integration lesson as product truth even though the underlying Grid system, test fixtures, and live behavior were not independently inspected during this review.

**Why existing concepts do not resolve it:** The lineage cards mostly preserve the distinction well, but gate language occasionally upgrades preserved testimony into “verified-good” evidence.

**Conceptual decision required:** Continue labeling the report as source testimony, distinguish reported observation from independently reproduced behavior, and require new RataHQ consumer tests later.

**Affected cards:** Grid lineage, first-consumer lessons, inheritance register, leaf-lineage gates, and confidence claims.

## 5. Contradiction matrix

The matrix distinguishes direct contradiction from incomplete reconciliation and intentional contextual variation. A tension is not labeled a contradiction merely because two authorities differ by design.

| ID | Concept A | Concept B | Assessment | Required reconciliation |
| --- | --- | --- | --- | --- |
| C1 | `trust-model.md:34`: **every derived output** identifies purpose. `typed-trust-graph.md:39`: every computation has a reliance purpose and privacy authorization. | `network-standing.md:14,20-30`: standing is a shared system output whose defining question and required envelope omit purpose and authorization basis. | **Direct contract contradiction.** The output is simultaneously purpose-bound and defined without purpose. | Resolve B2 by defining standing modes and required input/purpose envelope. |
| C2 | `visibility-and-derivation-authority.md:28`: undisclosed private material must never lower, raise, qualify, or otherwise affect the delivered result. `evidence-sufficiency.md:34`: no hint of undisclosed claims. | `visibility-and-derivation-authority.md:44`: inaccessible material may force narrowing or unavailability. `progressive-disclosure.md:66`: inaccessible proof adjusts visible confidence or usability. | **Direct observable-behavior contradiction** when the inaccessible input is hidden and material. | Define protected-input noninterference and narrowly governed exceptions under M8. |
| C3 | `trust-outputs.md:34` and `trust-rebase-register.md:44`: a rating compresses exactly one named trust output. | `vocabulary.md:26`: a rating may summarize “another admissible interpretation.” `rating-vocabulary.md:16`: its conclusion may be favorable, unfavorable, mixed, or categorical. | **Direct model contradiction.** The fourth substantive assessment is both absent and permitted. | Resolve M1 by adding the assessment output or restricting rating semantics. |
| C4 | `north-star.md:25` and `living-passport.md:14-18`: participation and projection are person-centered; the person decides which identity contexts and claims to present. | `visibility-and-derivation-authority.md:30-32` and `retention-erasure-and-exit.md:30`: independent claims may survive and may have consequential use under another basis. | **Intentional authority variation with an unresolved boundary, not an inherent contradiction.** Independent provenance can survive person control, but post-exit output eligibility and precedence are undefined. | Resolve M9 and M15. |
| C5 | `network-standing.md:14-16`: standing is system-wide and useful as a shared prior. | `typed-trust-graph.md:39` and `visibility-and-derivation-authority.md:28`: graph views depend on purpose/privacy authorization, and hidden subject material cannot affect an unauthorized recipient result. | **Unresolved scope contradiction.** Shared output identity is impossible unless its eligible input universe is common and declared. | Resolve B2. |
| C6 | `identity-plurality.md:19`: a hidden linkage must not be used to deduplicate, propagate, score, warn, or imply undisclosed activity. | Same line: separate identities must not fraudulently double-count in an authorized projection. `attack-model.md:24`: source identity and influence should resist Sybils. | **Conditional conflict.** It is reconcilable with privacy-preserving computation or scope limits, but no conceptual invariant selects that reconciliation. | Resolve M7. |
| C7 | `purpose-profile-and-materiality.md:31` and `recipient-duties.md:24`: not-answerable and non-disclosure are not adverse and must not be penalized. | `product-boundary.md:36,42` and `recipient-duties.md:39`: the recipient remains responsible for the decision and can refuse incompatible reliance. | **Operational contradiction if “adverse” means outcome rather than inference.** A prudent refusal can harm the subject without asserting distrust. | Resolve M10 by separating epistemic status from permissible decision response. |
| C8 | `direct-experience-transition.md:38`: initial projections should be validated against later independently assessed experience. | `recipient-relative-trust.md:25,33-39` and `visibility-and-derivation-authority.md:34-36`: direct experience is ordinarily recipient-controlled and recipient-private. | **Methodological contradiction in the proposed validation loop.** Local updates are legitimate; they are not automatically independent labels. | Resolve M6. |
| C9 | `trust-model.md:41`: “This is a conceptual architecture.” | `README.md:3`, `PLAN.md:17-18`, and the requested phase boundary: no production architecture is selected and conceptual architecture is the next step. | **Terminological contradiction, not a substantive model conflict.** | Resolve MIN3 by naming the current layer and architecture entry criteria. |
| C10 | `GATES.md:5-8,97-98`: every child gate is met and no contradiction, falsely stable mechanism, or unsupported completion claim remains. | `gates/leaf-passport.md:6,16` references a removed file; `gates/leaf-vision.md:11,16` requires phrases absent from current cards; this review finds unresolved stable mechanisms. | **Direct evidence contradiction.** | Resolve M12 by rerunning/updating gates and narrowing what they claim. |
| C11 | `person-controlled-disclosure.md:33` and `purpose-profile-and-materiality.md:27`: a selected view may be `profile-complete`. | `product-boundary.md:38` and `purpose-profile-and-materiality.md:33`: RataHQ never certifies a complete record. | **Potentially intentional terminology, practically misleading.** “Profile” narrows completeness, but no representative selection semantics protect the recipient's reading. | Resolve B3; rename the state if necessary. |
| C12 | `founding-laws.md:42` and `trust-anchors-and-governance.md:18-28`: anchor mandate and change authority must be declared. | No card constitutes the authority that recognizes those mandates or hears constitutional appeal. | **Circular definition rather than textual contradiction.** | Resolve B4 with a constitutional governance root. |

### Intentional contextual differences tested and found coherent

The following are not contradictions:

- Different recipients may receive different recipient-relative trust because roots and direct experience differ (`trust-outputs.md:20-24`). This is intentional asymmetry, not observer-dependent truth.
- A historical ledger claim may remain auditable while losing active derivation effect (`trust-ledger.md:35-39`). History and current validity are intentionally different.
- A subject cannot rewrite an independent claimant's assertion, while the independent claimant has no automatic right to disclosure or computation (`person-controlled-disclosure.md:37`; `visibility-and-derivation-authority.md:30-32`). The unresolved issue is precedence and governance, not the distinction itself.
- Strong sufficient evidence may support an unfavorable bounded conclusion (`evidence-sufficiency.md:14-16`). Sufficiency and favorability are intentionally orthogonal.
- `Unknown`, `not observed`, `not integrated`, `not disclosed`, and `not answerable` are distinct epistemic states (`coverage-and-unobserved-contribution.md:17-26`). M10 concerns permitted decision response, not this semantic distinction.

## 6. Missing-concept, actor, relationship, and state inventory

### 6.1 Missing concepts

| ID | Missing concept | Minimum conceptual content | Principal dependencies |
| --- | --- | --- | --- |
| MC1 | Bounded reliance proposition | Entrusted act/discretion, expected behavior, relying party, subject, beneficiary, harmed parties, conditions, time, reversibility, consequence class, decision informed | B1; all projections and edge applications |
| MC2 | Constitutional governance | Legitimate constituency, charter, delegation, appointment/removal, separation of duties, independent appeal, capture and amendment process | B4; anchors, mappings, communities, RataHQ policy |
| MC3 | Authority and decision-rights matrix | Proposer, authorizer, veto, operator, reviewer, emergency override, notice, appeal for admission/retention/derivation/disclosure/explanation | M15 |
| MC4 | Semantic object and dependency model | Events, observations, claims, artifacts, credentials, trust assertions, assessments, policy events, derivations, lifecycle propagation | M1, M2, M3 |
| MC5 | Network-standing publication and authorization contract | Input universe, purpose, visibility, comparability, identity scope, privacy view, exit behavior, noninterference | B2 |
| MC6 | Disclosure-selection and representativeness model | Curated versus enumerated versus sampled views, outcome-conditioned selection, permissible conclusion by regime | B3 |
| MC7 | Protected-input noninterference and restricted-process exception | Observable equivalence, exception threshold, authority, safe notice, audit, expiry, remedy | M8 |
| MC8 | Negative/conflict output model | Roles of caution, adverse, contested, contradictory, stale, missing, and resolved signals; positive-walk exclusions | M3 |
| MC9 | Semantic path-composition policy | Relation algebra, purpose intersection, discovery barriers, hops, cycles, incompatibility, composed-path approval | M4 |
| MC10 | Identity assurance and influence plurality policy | Identity context, personhood, common control, pseudonym rights, deduplication, source independence, residual Sybil risk | M7 |
| MC11 | Direct-experience and validation contract | Exposure, relevant observation, independence, recipient treatment, coercion, censoring, export authority, update/validation distinction | M6 |
| MC12 | Propagation falsification protocol | Outcomes, graph families, baselines, attacker budgets, lift and failure thresholds, fairness, privacy, explanation tests | M5 |
| MC13 | Post-exit/nonparticipant policy | Retained public claims, identity resolution, graph/output eligibility, discoverability, contest, erasure, nonparticipation | M9 |
| MC14 | Recipient assurance and remedy model | Technical/contractual/audit/legal control classes, downstream processors, sanctions, redress, high-stakes minima | M11 |
| MC15 | Projection lifecycle delivery contract | Live/fixed/expiring modes, refresh, notice acknowledgement/failure, downstream delegation, stale-use liability | M16 |
| MC16 | Operational uncertainty response policy | Distinguish no adverse inference from proportionate conservative decisions; alternatives, notice, disparate impact, remedy | M10 |
| MC17 | Human-compression validation contract | Essential-at-first-glance qualifications, comprehension, anchoring, misuse, comparison with summary/no rating | MIN4 |

### 6.2 Missing or underdefined actors

| ID | Actor | Missing authority or duty |
| --- | --- | --- |
| MA1 | Constitutional constituency | Who legitimately owns and amends the RataHQ constitution and whom it represents |
| MA2 | Anchor nominator, approver, operator, monitor, and remover | These powers are currently allowed to collapse into an unspecified “authority” |
| MA3 | Vocabulary-pack steward and independent mapping approver | Appointment, independence, cross-pack jurisdiction, removal, and appeal are missing |
| MA4 | Community recognition authority | Who distinguishes an unknown legitimate community from a malicious self-constituted one without incumbent monopoly |
| MA5 | Community minority or dissident representative | Who can challenge a mapping or mandate when “the community” is internally contested |
| MA6 | Graph-policy and method authority | Who approves edge eligibility classes, normalization policy, method releases, rollback, and risk acceptance |
| MA7 | Model-risk or independent evaluation body | Who pre-registers tests, audits claimed benefit, and can reject propagation or a rating form |
| MA8 | Identity/linkage trustee | Who may know or operate on sensitive linkage, under which computation and contest rules |
| MA9 | Independent direct-experience assessor | Who can produce validation outcomes not controlled by the recipient whose prior is being evaluated |
| MA10 | Confidential safety/legal adjudicator | Who may authorize restricted input use, how it is separated from source and recipient, and how remedy works |
| MA11 | Independent appeal/ombuds authority | Who hears disputes about RataHQ policy, anchors, mappings, interpreters, or recipient misuse when the source process is conflicted |
| MA12 | Downstream processor and secondary recipient | Who receives transformed or forwarded outputs and how duties attach without direct contractual privity |
| MA13 | Nonparticipant subject | Rights, notice, contest, and discoverability when independent assertions remain after refusal or exit |
| MA14 | Beneficiary and harmed third party | Standing, notice, confidentiality, and remedy in each reliance flow; not always the subject or recipient |
| MA15 | Collective and its members | Authority over group evidence, protected membership, and conflict between collective and individual disclosure rights |
| MA16 | Payer and funder as influence principal | Declared influence, common control, and remedies when funding captures stewards without directly buying a parameter |

### 6.3 Missing or underdefined relationships

- Reliance relationship: who entrusts what to whom, for whose benefit and at whose risk.
- Governance delegation: who confers each mandate, how far delegation travels, and how it ends.
- Common control: when apparently independent communities, issuers, witnesses, or pseudonyms share an influence principal.
- Claim-to-artifact support: whether an artifact is evidence, a reference, or a container for claims.
- Credential-to-claim packaging: which lifecycle change affects credential validity versus underlying historical observation.
- Interpretation dependency: how corrections, revocations, mappings, and policy changes propagate to dependent outputs.
- Mapping-path composition: how individually valid semantic relations interact along a route.
- Recipient-to-downstream-processor delegation: how purpose and lifecycle duties bind transformed copies.
- Recipient-treatment-to-direct-outcome causality: how access, task allocation, support, and coercion affect “direct experience.”
- Subject-to-nonparticipant transition: what continuing graph and public-claim relationships survive exit.

### 6.4 Missing state transitions and failure outcomes

- Anchor nominated → provisionally recognized → active → concentrated/captured → suspended → replaced → appealed → reinstated/retired.
- Community unknown → evidence-contributing → authority-recognized → mapping-recognized → anchor-eligible, including denied and malicious outcomes.
- Mapping proposed → discovery-only → consequentially approved → composed-path impact detected → suspended/revoked → outputs re-derived.
- Protected input admitted → restricted review → excluded/narrowed/used under exception → safe notice → appeal → expiry/erasure.
- Projection generated → delivered → acknowledged → transformed/delegated → update due → notice failed → stale use detected → remedy.
- Person participating → disclosure withdrawn → passport closed → nonparticipant with surviving claims → fully erased or still publicly asserted.
- Direct-experience exposure offered/withheld → observation sufficient/insufficient → conflict/coercion alleged → independently reviewed → local update/export decision.
- Standing computable → unstable → unavailable → later restored, including what recipients may infer from each transition.
- Purpose profile proposed → challenged as inadmissible → approved → used → found selectively satisfied → invalidated or narrowed.
- Claim/source active → compromised/orphaned → investigation → restored, authority-lost, revoked, or unresolved.

## 7. Prior-art and feasibility audit

### 7.1 What the cited papers support and do not support

| Source | Support that can safely be carried forward | What it does not establish for RataHQ | Repository correction needed |
| --- | --- | --- | --- |
| arXiv:1012.1358v3 | Pairwise directed trust paths, attenuation, topology sensitivity, and the need to be explicit about source trust | Typed/contextual/signed propagation, a global standing score, Markov normalization safety, Sybil/collusion resistance, or calibrated human reliance | Narrow `trust-propagation-research.md:18-20`; treat global typed substrate as RataHQ synthesis, not joint paper result |
| arXiv:2308.01539v1 | Scoped credential and delegation relations with issuers, authorities, and proxies; a concrete proof of concept | Truth of credentials, general community trust, cross-domain semantics, recipient-relative quantitative scoring, mature revocation, or attack resistance | Keep credential-as-typed-edge insight; remove any implication that it validates the larger substrate |
| arXiv:1607.02232v1 | Formal state/transition vocabulary and the possibility of specifying/model-checking trust-system behavior; useful attack categories | Completed verification of RataHQ policies, empirical safety, deployment, ledger semantics, or a selected mechanism | Say the framework enables later analysis; do not describe model checking as validation already performed |
| arXiv:2211.01179v3 | Modular scoring, explicit pretrust/vouches, deployed experience, and bounded-influence properties for particular modules | End-to-end coalition resistance, contextual interpersonal trust, governed domain anchors, semantic routing, direct-experience calibration, or fair human reliance | Scope “bounded influence” to the proven module/property; do not generalize it to the RataHQ system |

The evidence-grounded conclusion is narrower than `trust-propagation-research.md:42`: the literature supplies useful design constraints and candidate mechanisms. It does not establish that one global typed substrate with the full RataHQ social/governance contract will be useful, legitimate, or attack-resistant.

### 7.2 ESCO audit

ESCO's role is accurately bounded in the current cards:

- It can supply versioned occupational and skill concepts, labels, hierarchy, relations, identifiers, and multilingual portability.
- Its occupational organization relates to ISCO-08.
- It does not prove that a person possesses a skill.
- It does not model community governance, interpersonal trust, identity assurance, mutual aid, informal care, or all social roles.

The unresolved risk lies not in choosing ESCO as an occupational pack, but in RataHQ's own curation, mapping, composition, and governance. A broader/narrower or related link can leak standing only if RataHQ authorizes it for a reliance path. That makes mapping authority and path composition constitutional decisions, not ESCO facts.

### 7.3 Technology feasibility

| Requirement | Feasibility judgment | Principal unresolved dependency |
| --- | --- | --- |
| Authenticated claims and provenance | Realistic now | Identity binding, source compromise, truth and authority remain governance/evidence questions |
| Durable lifecycle history and re-derivation | Realistic within controlled systems | Erasure, dependency semantics, recipient notice failure, and long-lived identifiers need conceptual contracts |
| Large graph and iterative computations | Realistic in isolation | Useful data, legal/legitimate inputs, typed eligibility, privacy views, and attack robustness are unresolved |
| Versioned vocabulary packs and mappings | Realistic | Steward legitimacy, cross-cultural meaning, mapping composition, and impact review are unresolved |
| Selective disclosure | Realistic for chosen claims | Representative coverage, correlated selection, recipient side channels, and copied outputs remain unresolved |
| Pseudonymous identity scopes | Realistic | Sybil resistance, common-control inference, recovery, and non-leaking deduplication conflict |
| Human-legible reason traces | Plausible for path classes and declared inputs | Full path explanation conflicts with third-party privacy and protected evidence; useful minimum explanation is not defined |
| Delivery receipts and lifecycle signals | Realistic | Recipient acknowledgement, transformed copies, offline use, enforcement, and remedy cannot be guaranteed technically |
| Global computation plus selective disclosure plus explainability | Possible only after scoping the eligible public/common input universe | Current network-standing contract asks for mutually incompatible behavior under some input classes |
| Attack-resistant standing | Research question | No general Sybil/collusion/capture guarantee; governance legitimacy and realistic adversarial data are unavailable |
| Calibration against later experience | Research question | Independent outcomes, treatment confounding, opportunity allocation, and adequate sample data are unresolved |

The foundation does not require a logically impossible system in all forms. A coherent design could, for example, restrict shared standing to a common authorized edge universe and use separate private recipient projections. The current cards do not make that or another resolution. Without B2, they tacitly promise an impossible combination for hidden material: globally shared effect, recipient-specific nondisclosure, useful explanation, and no observable leakage.

## 8. Status audit

### 8.1 Audit rule

The repository defines `stable` as agreed invariant and `draft` as genuine mechanism or validation question (`PLAN.md:17`). That rule can work only if cards do not mix stable laws with unresolved mechanisms. The audit below treats a stable normative prohibition differently from a stable claim that an operational reconciliation is complete.

### 8.2 Questionable `stable` cards

These 22 stable cards contain a materially unresolved mechanism, completion claim, or contract. “Split” means preserve the settled invariant in a stable card and move the unresolved mechanism into a draft card.

| Card | Current | Audit disposition | Material unresolved content |
| --- | --- | --- | --- |
| `vision/product-boundary.md` | stable | **Split** | Standing input/publication contract, post-exit outputs, recipient enforcement, and practical non-dossier boundary: B2, M9, M11 |
| `vision/vocabulary.md` | stable | **Downgrade or split** | Missing reliance proposition; rating permits an unmodeled “other interpretation”: B1, M1 |
| `trust/trust-model.md` | stable | **Downgrade** | Layer model omits substantive assessment and conflicts on standing purpose: B2, M1 |
| `trust/trust-ledger.md` | stable | **Split** | Ledger-as-assertion-history is stable; semantic object/dependency model and negative-output effect are unresolved: M2, M3 |
| `trust/trust-outputs.md` | stable | **Downgrade** | Stable separation law sits beside unresolved standing and missing fourth assessment output: B2, M1 |
| `trust/evidence-sufficiency.md` | stable | **Downgrade or split** | Sufficiency/favorability separation is stable; representative selection and practical non-adverse use are unresolved: B3, M10 |
| `trust/visibility-and-derivation-authority.md` | stable | **Downgrade** | Protected-input leakage, restricted-process exception, and decision-right precedence: M8, M15 |
| `trust/edge-application-contract.md` | stable | **Split** | Declaration categories are stable; bounded reliance content and recipient assurance are unresolved: B1, M11 |
| `passport/living-passport.md` | stable | **Split** | Person-centered interface is stable; projection selection, standing inclusion, and post-exit behavior are unresolved: B2, B3, M9 |
| `passport/person-controlled-disclosure.md` | stable | **Downgrade** | Strong non-leakage rule does not solve favorable selective omission or protected-input exceptions: B3, M8 |
| `passport/purpose-profile-and-materiality.md` | stable | **Downgrade** | `profile-complete` lacks representative selection; reliance proposition is incomplete: B1, B3 |
| `passport/recipient-duties.md` | stable | **Split** | Normative duties are stable; enforcement classes, downstream privity, lifecycle failure, and uncertainty response are unresolved: M10, M11, M16 |
| `passport/identity-plurality.md` | stable | **Split** | Right to separate identities is stable; hidden-link influence/deduplication is unresolved: M7 |
| `passport/retention-erasure-and-exit.md` | stable | **Downgrade or split** | Erasure outcomes are useful; post-exit standing and notice convergence are unresolved: M9, M16 |
| `evidence/authority-and-claims.md` | stable | **Split** | Claim envelope and provenance-not-truth are stable; semantic type/dependency and authority precedence are unresolved: M2, M15 |
| `evidence/community-authority.md` | stable | **Downgrade or split** | Declared process is necessary; mandate recognition and constitutional standing are unresolved: B4 |
| `evidence/dispute-due-process.md` | stable | **Split** | Standing/notice/interim-process invariants are stable; independent constitutional appeal and protected-process authority are unresolved: B4, M8 |
| `rating/rating-principles.md` | stable | **Downgrade** | Rating output identity, selective disclosure, and human-compression behavior are unresolved: M1, B3, MIN4 |
| `rating/rating-vocabulary.md` | stable | **Downgrade or split** | Evidence-property distinctions are stable; `Conclusion` and `profile-complete` depend on unresolved output/selection models: M1, B3 |
| `rating/progressive-disclosure.md` | stable | **Downgrade or split** | Three semantic depths are promising; inaccessible-proof behavior and qualification placement are unresolved: M8, MIN4 |
| `prior-art/cold-review-reconciliation.md` | stable | **Downgrade and correct** | It says omission and recipient blockers are resolved (`:20-22`); B3/M11 falsify that completion claim |
| `prior-art/trust-rebase-register.md` | stable | **Downgrade and qualify** | Historical preservation is unverifiable and its rating disposition conflicts with vocabulary: M13 |

### 8.3 Defensible `stable` cards

These 14 cards are stable at the level they claim, although some depend on draft mechanisms for implementation:

| Card | Why stable is defensible |
| --- | --- |
| `vision/north-star.md` | Stable outcome and anti-universal-judgment direction; B1 concerns precision needed beneath it |
| `vision/problem.md` | Coherent statement of the cold-start problem and failure modes |
| `vision/founding-laws.md` | Normative constitutional principles are appropriately mechanism-neutral; fulfillment is not proved by stable status |
| `passport/passport-admission.md` | Legitimate-purpose and minimization boundary is a coherent invariant |
| `passport/coverage-and-unobserved-contribution.md` | Correctly separates observation states and refuses instrumentation bias |
| `evidence/activity-spectrum.md` | Observation-boundary and volume-not-quality distinctions are coherent |
| `evidence/collective-contribution.md` | Group outcomes and individual roles are cleanly separated |
| `evidence/attribution-and-assistance.md` | Execution, authorship, judgment, responsibility, and assistance are usefully distinct |
| `evidence/semantic-portability.md` | Source meaning and trust eligibility are correctly separated; M4 belongs to routing composition |
| `rating/admissible-rating-questions.md` | Narrower-than-person and forbidden-question rules are coherent normative boundaries |
| `prior-art/grid-lineage.md` | Appropriately distinguishes testimony, interpretation, proposal, and lineage boundary |
| `prior-art/raya-lineage.md` | Appropriately treats Raya as product lineage rather than current specification |
| `prior-art/first-consumer-lessons.md` | Preserves consumer lessons while separating mechanisms, subject to N2's evidence label |
| `prior-art/esco-grid-lineage.md` | Correctly preserves ESCO/ISCO containment lineage while reopening RataHQ governance |

### 8.4 `draft` cards whose invariant portion is already settled

All 20 draft cards contain at least one invariant sufficiently settled to split or explicitly label as stable, while their mechanism or evidence questions remain draft.

| Card | Stable invariant portion | Properly draft portion |
| --- | --- | --- |
| `vision/economic-alignment.md` | Payment cannot buy disclosure, derivation, anchor power, mappings, or weaker duties | Customer/revenue model and enforceable influence controls |
| `trust/typed-trust-graph.md` | Graph is derived, typed, versioned; eligibility precedes weight; lineage remains explainable | Final schema, eligible node/edge representation, privacy views, negative behavior |
| `trust/network-standing.md` | No context-free human standing; unavailability is not low trust; cross-version values are not automatically comparable | B2 input/publication/purpose contract, result form, empirical utility |
| `trust/recipient-relative-trust.md` | Asymmetric, purpose-bound, recipient-rooted, distinct from system standing | Root admission, mixing policy, direct-experience update, protected-path explanation |
| `trust/trust-anchors-and-governance.md` | Pretrust is governance; anchors are domain-scoped, visible, contestable, capture-sensitive | Constitutional legitimacy, diversity minima, recognition, allocation and removal rules |
| `trust/markov-propagation-hypothesis.md` | Formula is unselected; typed eligibility, versioning, baselines, and attack testing are mandatory | Every propagation mechanism, parameter, negative/sink behavior, empirical selection |
| `trust/direct-experience-transition.md` | Borrowed trust is provisional and must not become an exportable recipient verdict | Relevance/sufficiency threshold, confounding controls, update policy, validation |
| `trust/technology-affordances-and-limits.md` | Provenance is not truth; identity/collusion/privacy are not magically solved | Which combined requirements are feasible for actual data/governance and at what scale |
| `trust/stress-scenarios.md` | Mechanisms need honest and adversarial acceptance journeys with explicit failure behavior | Scenario completeness and detailed expected transitions: M14 |
| `ontology/semantic-routing.md` | Semantics gate eligibility before propagation; domain packs remain plural | Composition algebra, mapping representation, attenuation and authority |
| `ontology/esco-vocabulary-pack.md` | ESCO is occupational, versioned, and not a person-trust ontology | Initial subset, curation, releases, migration, steward legitimacy |
| `ontology/cross-vocabulary-mappings.md` | Mappings are directional, versioned, attributable, contestable consequential claims | Composition, plural approval, impact thresholds, community representation |
| `passport/three-clocks.md` | Cadence does not imply weight, admission, relevance, or disclosure | Whether three lenses are the best product vocabulary across journeys |
| `evidence/evidence-kinds.md` | Origin, support, and later interpretation must not collapse; repetition is not independence | Final axes, names, cardinality, mixed/collective cases |
| `evidence/claim-lifecycle.md` | Withdrawal, correction, supersession, dispute, revocation, expiry, and finality remain distinct | Kind-specific exceptions, deletion/source-loss journeys, dependency propagation |
| `rating/attack-model.md` | Threats span identity, evidence, graph, anchors, semantics, interpretation, disclosure, and recipients | Effectiveness and false-positive cost of every defense hypothesis |
| `rating/rating-form-open-question.md` | No form is selected; a form must beat no-rating and preserve scope/uncertainty | Percentile, bands, categories, profiles, narrative, combinations, or refusal by purpose |
| `applications/job-market.md` | Employment is an edge use; RataHQ is not hiring authority or marketplace | Concrete opportunity profiles, integration workflow, evidence and validation |
| `prior-art/inheritance-register.md` | Prior implementations are evidence, not specification; no language/stack is selected | Historical verification, reopened mechanisms, future architecture choices |
| `prior-art/trust-propagation-research.md` | Paper claims must remain separate from RataHQ synthesis; literature does not select a formula | Corrected source claims, wider search, mechanism selection, empirical validation |

### 8.5 Recommended status discipline

The smallest status repair is either to split mixed cards or add three orthogonal fields:

- `normative_stability`: proposed / agreed / superseded;
- `mechanism_maturity`: unspecified / candidate / conceptually selected / architecture-ready;
- `evidence_level`: intuition / prior-art-supported / simulated / field-tested / independently replicated.

A card should not be architecture-ready merely because its prohibition is stable. Conversely, a draft mechanism card may contain binding invariants that architecture may not reopen silently.

## 9. Stress-scenario coverage audit

### 9.1 Response-class legend

- **Preventive:** attempts to stop an attack precondition or ineligible path before it affects an output.
- **Limiting:** accepts that the attack may enter but caps reach, confidence, effect, or scope.
- **Detective:** identifies patterns, concentration, compromise, or misuse after or while they occur.
- **Remedial:** corrects, suspends, re-derives, notifies, sanctions, or compensates after harm or discovery.
- **Aspirational:** states a desired outcome or candidate defense without a selected rule, threshold, authority, evidence, or remedy capable of testing it.

### 9.2 Required attack audit

| Attack | Current representation | Current response class | Adequacy judgment |
| --- | --- | --- | --- |
| Sybil farms | Attack model row `Sybil farming and whitewashing`; S07; identity plurality; restart/attenuation candidates | **Limiting**, **detective**, largely **aspirational** | Not adequate. No common-control/personhood invariant, accepted residual risk, privacy-safe deduplication rule, attacker budget, or maximum influence gain. M7. |
| Reciprocal endorsement rings | Attack model collusive-group row; S08; source-independence language | **Detective**, **limiting**, **aspirational** | Partially bounded conceptually. Reciprocity is not treated as proof, but no dependency threshold, influence cap, honest-team false-positive test, or quantitative failure condition exists. M5/M14. |
| Malicious but internally coherent communities | Community-authority boundary; anchor separation; S06 | **Preventive**, **limiting**, mostly **aspirational** | Not adequate. A malicious group can self-declare a mandate and coordinate evidence. No recognition constitution or independent authority distinguishes legitimacy from coherence. B4. |
| Compromised issuers/apps | Claim lifecycle, source-loss states, attack-model row, S11 | **Detective**, **remedial**, some **limiting** | Strong conceptual lifecycle response, but notice failure, restoration criteria, time-to-suspension, dependent-output identity, and liability for stale use are unresolved. M2/M16. |
| Patient infiltration | S09; monitoring, staged rollout, rollback | **Detective**, **remedial**, **aspirational** | Named but not bounded. Patient adversaries can behave honestly until they control the constitutional bodies that interpret the monitoring. No independent removal root or capture horizon exists. B4. |
| Captured anchors | Anchor concentration, transparency, contest, S09 | **Preventive**, **detective**, **remedial**, **aspirational** | The right controls are named, but who constitutes them, minimum diversity, correlated-failure measurement, emergency authority, and appeal are open. B4. |
| Vocabulary or mapping capture | Public governance material, plural review, versioning, impact simulation, S09/S10 | **Preventive**, **detective**, **remedial**, **aspirational** | Not adequate. Mapping approver legitimacy and relation composition are missing; a captured chain can launder context without one obviously bad mapping. B4/M4. |
| Copied evidence / dependent-source multiplication | Evidence-kind separation and attack-model dependent-sources row | **Detective**, **limiting**, **aspirational** | Good invariant that repetition is not independence. Missing canonical upstream identity/dependency model, lifecycle propagation, and a dedicated journey. M2/M14. |
| Volume farming | Activity-volume boundary and attack-model row | **Preventive** at interpretation policy, **limiting**, **detective**, **aspirational** | The rejection of raw volume as quality is coherent. No purpose-specific redundancy rule, cap, outcome comparison, or false-positive test for genuinely high-volume work exists. Appropriate as draft, not an effective defense claim. |
| Retaliation and bad-mouthing | Due process, conflicts, recipient-private direct experience, attack-model row, S12 | **Limiting**, **detective**, **remedial**, **aspirational** | Partially bounded. Local non-export is strong, but source concentration, confidential complaints, independent resolver, power imbalance, and recipient-manufactured experience remain unresolved. B4/M6/M8. |
| Strategic disputes / griefing | Due-process standing, evidence, consolidation, sanctions; attack-model row | **Preventive**, **limiting**, **remedial**, **aspirational** | Better specified than many attacks, but lacks a concrete journey, resolver legitimacy, deadline failure behavior, safety-sensitive anonymous challenge, and sanctions authority. B4/M14. |
| Selective disclosure | Person preview, public purpose profile, false-completeness threat | Purportedly **preventive**; actually mostly **aspirational** | Not adequate. It prevents leakage of hidden claims but permits outcome-conditioned favorable selection. No representative selection unit or audit exists. B3. |
| Recipient recombination | Recipient duties, logs, misuse report, suspension, S14 | **Detective**, **remedial**, weak **preventive** | Repository correctly admits technical prevention is imperfect, but calls the conceptual blocker resolved. Assurance levels, downstream privity, detection evidence, and meaningful remedy are missing. M11. |
| Pseudonym linkage attacks | Sensitive linkage evidence, non-linkage rule, S13 | **Preventive**, **remedial** through contest, partly **aspirational** | Privacy boundary is strong. Protection conflicts with common-control/deduplication and probing side channels; no identity trustee or computation policy exists. M7. |
| Popularity laundering | Typed edge families, domain evidence requirement, S04 | **Preventive** | Conceptually coherent at the rule level: presence/recognition may not become competence. It still depends on a complete type model and mapping composition. M2/M4. |
| Context laundering | Semantic portability, routing, versioned mappings, S10 | **Preventive**, **detective**, **remedial** | Strong single-edge safeguards; inadequate for composed paths, captured stewards, local-tag chains, and policy intersection. M4/B4. |
| Coordinated manipulation across layers | Attack model `Cross-cutting attack surfaces` paragraph | **Aspirational** | Not adequately represented. No executable conceptual scenario combines identities, evidence dependency, anchors, mappings, cohorts, disclosure, and recipient misuse, and no containment budget applies end to end. M14. |

### 9.3 Honest journeys that are adequate or materially represented

| Journey | Judgment |
| --- | --- |
| Honest cross-community cold start | S01 states the correct target and zero-start comparison. It still needs B1 and empirical thresholds, but the normative journey is represented. |
| Semantically irrelevant fame | S04 correctly refuses popularity-to-competence substitution. |
| Unknown legitimate community | S05 correctly protects unknown from becoming distrust and requires a recognition path; the path's governance remains B4. |
| Revocation/source compromise | S11 and lifecycle cards cover stale/superseded/re-derived semantics well; delivery failure remains M16. |
| Honest disagreement | S12 correctly preserves plural claims rather than averaging to false consensus. |
| Legitimate pseudonymity | S13 correctly makes non-linkage non-suspicious and keeps pseudonymous evidence useful in scope; M7 concerns cross-context influence. |
| Replacement by relevant direct experience | S15 correctly makes borrowed trust provisional and non-exportable by default; M6 concerns relevance, treatment, and validation. |
| Unobserved and low-instrumentation work | Coverage and activity cards provide honest evidence paths without relabeling self-declaration as independent proof. |
| Collective and assisted work | Dedicated cards correctly avoid false individualization and moralized treatment of tools. |

### 9.4 Missing acceptance scenarios

The following scenarios are required before conceptual architecture:

1. **Favorable subset selection:** six eligible independent claims, only favorable minimum disclosed; expected labeling and permissible conclusion must be explicit.
2. **Protected-input noninterference:** a confidential safety claim appears; observable recipient output before/after and exception authority must be tested.
3. **Exit with surviving claims:** a person exits while a public community assertion remains; graph, standing, discoverability, notice, and contest outcomes must be stated.
4. **Pseudonym privacy versus shared influence:** hidden linked identities endorse one another; required privacy and influence result must both be tested.
5. **Copied evidence through several containers:** one observation appears in exports, a credential, testimony quoting it, and a derived review; dependency and lifecycle behavior must be explicit.
6. **Composed mapping leakage:** individually defensible broader/related/discovery mappings compose into an unsafe consequential path.
7. **Captured governance coalition:** common control spans an anchor approver, mapping steward, community resolver, and funder while every declaration is formally complete.
8. **Recipient-manufactured direct experience:** the recipient withholds opportunity or creates adverse conditions, then attempts to update/export the result.
9. **Not-answerable in a safety-critical purpose:** distinguish non-adverse epistemic meaning from proportionate nonreliance, alternative process, and appeal.
10. **Lifecycle notice failure:** source revocation occurs while a fixed-snapshot recipient is unreachable or has delegated to a processor.
11. **Collective evidence with protected third parties:** one member wants to disclose a group outcome while other members face identification or safety harm.
12. **Nonemployment no-score journey:** a legitimate boundary crossing where evidence inspection helps but rating and propagation are refused.
13. **Bad prior correction:** a wrong favorable and a wrong unfavorable prior, with declared opportunity, update speed, and retaliation resistance.
14. **Disconnected/no-anchor fallback:** direct evidence is strong while standing is unavailable; the recipient must not wait for graph recognition.
15. **Full compound attack:** Sybils create volume and copied evidence, capture a mapping and anchor, satisfy a curated profile, then a recipient recombines the output.

Each must declare actors, reliance proposition, authority chain, permitted material, expected graph/output state, explanation, privacy behavior, lifecycle transition, remedy, and a condition that fails the model.

## 10. Non-findings

These areas were specifically tested and found coherent at the conceptual level stated. They are listed to distinguish a clean result from lack of inspection.

1. **The job-market use is explicitly an edge application.** `north-star.md:29`, `product-boundary.md:44`, `edge-application-contract.md`, and `applications/job-market.md` consistently deny the job use ownership of the core. MIN1 is about residual examples, not a hidden textual product definition.
2. **“Global” is consistently defined as system-wide reach, not universal human meaning.** The north star, founding laws, trust model, and standing card repeat this distinction without claiming universally valid judgment.
3. **The ledger, graph, standing, recipient-relative trust, and sufficiency layers are intentionally separated.** M1/M2 concern missing semantic objects and a fourth assessment output, not wholesale collapse of the five named layers.
4. **Provenance is not equated with truth.** The distinction is explicit in founding law 3, trust ledger admission, authority/claims, evidence kinds, technology limits, and rating boundaries.
5. **Unknown and absence states are meaningfully distinguished.** Observed activity, declared inactivity, not observed, not integrated, not disclosed, and unknown are not collapsed. M10 concerns downstream decision response.
6. **ESCO is accurately bounded.** It is occupational prior art and a pack, not a universal ontology or proof of an individual's skill.
7. **The Markov formula is explicitly a hypothesis.** The card names normalization, seeds, restart, attenuation, sinks, disconnected components, signs, versioning, diagnostics, baselines, and alternatives. M5 concerns evidence and falsification, not premature formal selection.
8. **The rating form is genuinely open.** Percentiles, bands, categorical judgments, profiles, evidence indicators, narrative, combinations, refusal, and no rating are treated as candidates with realistic failure modes.
9. **Percentiles are not falsely presented as a harmless alternative.** Both standing and rating-form cards acknowledge cohort instability, gameability, zero-sum pressure, and universal-rank misreading.
10. **Positive and negative direct evidence are subject to the same due-process principle.** A powerful recipient's local experience does not automatically become portable standing.
11. **A dispute filing is not treated as guilt or automatic invalidation.** Standing, evidence, interim proportionality, unresolved terminal state, and griefing are represented.
12. **Activity quantity is not treated as quality.** Message, commit, click, hour, and endorsement volume are repeatedly constrained; unobserved work receives alternate evidence paths.
13. **Collective contribution is not falsely individualized.** The group outcome, individual role, and protected members remain distinct.
14. **AI/tool assistance is not moralized or treated as automatic deception.** Attribution is tied to execution, judgment, review, responsibility, and the actual question.
15. **Identity plurality is a genuine product invariant.** A person is not required to have one recipient-visible identity, and linkage is sensitive evidence. M7 is the unresolved integrity tradeoff.
16. **Recipient-private direct experience does not silently enter system standing.** A separate portable assertion and due process are required.
17. **Lifecycle vocabulary is unusually strong.** Withdrawal, correction, supersession, dispute, revocation, expiry, finality, source loss, and erasure are semantically distinguished.
18. **Retention is not equated with immutable blockchain storage.** Deletion, tombstone, restriction, cryptographic erasure, historical audit, and active eligibility remain separable.
19. **The economic-alignment prohibitions are directionally sound.** A payer may not buy disclosure, favorable derivation, anchor status, mapping influence, or weaker duties.
20. **Technology limitations are candid.** The repository does not promise truth from signatures, one-human-one-node, universal semantics, perfect privacy, remote recall, or attack-proof standing.
21. **The Grid first-consumer source is kept separate from RataHQ specification.** The lineage cards generally label testimony, interpretation, proposals, retained laws, and reopened mechanisms correctly.
22. **The surgeon-to-software-engineer negative inference is conceptually prohibited.** ESCO containment and the separate-evidence rule prevent occupation standing from proving unrelated competence; MIN5 asks for the complementary positive transfer case.

## 11. Smallest coherent repair set before conceptual architecture

This is the minimum integrated repair. It does not select a production language, storage technology, identity protocol, ontology representation, rating form, or scoring formula.

### Repair 1 — Define the bounded reliance proposition

Add MC1 to canonical vocabulary and require it in every purpose profile and edge contract. Rework questions, evidence sufficiency, semantic routing, and direct-experience relevance around the proposition rather than domain labels alone.

**Acceptance condition:** Two independent readers given a proposed projection can identify the entrusted act, expected behavior, decision, beneficiary, harmed parties, conditions, and consequence class, and can agree which evidence and outputs are irrelevant.

### Repair 2 — Resolve or demote network standing

Choose a coherent standing mode or modes: eligible input universe, derivation basis, purpose, visibility, privacy view, comparability, explanation, failure, exit, and refresh. If the shared-prior contract cannot satisfy noninterference, keep global graph exploration but demote delivered standing to an experiment.

**Acceptance condition:** For public, independent, private, hidden-linked, restricted, and exited-subject inputs, the cards determine whether each may affect standing, who can receive the result, and what observable difference is permitted.

### Repair 3 — Resolve disclosure selection and protected-input behavior

Define selection regimes and the claim each regime permits. Add protected-input noninterference, restricted safety/legal authority, side-channel behavior, and representative-coverage rules. Remove or rename `profile-complete` unless it survives adversarial reader testing.

**Acceptance condition:** The favorable-subset and confidential-input scenarios have one determinate, nondeceptive result without leaking hidden material.

### Repair 4 — Constitute governance and assign decision rights

Add constitutional governance, decision-rights, separation-of-powers, community recognition, anchor lifecycle, mapping approval, independent appeal, funding/common-control, and emergency authority. Assign each of the five permissions to actors with precedence and remedy.

**Acceptance condition:** A self-declared malicious community and a captured incumbent coalition cannot both satisfy the recognition path merely by writing complete mandates; every constitutional decision has a legitimate authorizer and appeal route.

### Repair 5 — Normalize semantic objects, negative/conflict roles, and mapping composition

Define the object/dependency model; add the bounded substantive assessment or prohibit it; specify lifecycle propagation; define negative/caution/conflict roles; define semantic path composition.

**Acceptance condition:** Given one observation copied into several credentials/reviews, a correction, two conflicting cautions, and a three-hop mapping path, readers can derive the same eligible conceptual edges and output limitations without choosing a numeric formula.

### Repair 6 — Complete identity, exit, direct-experience, recipient, and lifecycle contracts

Define privacy-safe influence plurality or accepted residual Sybil risk; post-exit/nonparticipant output behavior; treatment-aware direct experience and independent validation; uncertainty response; recipient assurance levels; and notice failure.

**Acceptance condition:** The identity-link, exit, manufactured-experience, not-answerable, recombination, and notice-failure scenarios all have explicit outputs, duties, and remedies.

### Repair 7 — Pre-register falsification and expand the stress suite

Correct research attribution. Define baselines, outcomes, independent labels, attacker budgets, graph families, minimum benefit, maximum attack gain and semantic leakage, sensitivity, fairness/exclusion, explanation fidelity, and rejection rules. Add all scenarios in section 9.4.

**Acceptance condition:** A failed experiment has a predeclared result that rejects or suspends propagation or rating, rather than merely suggesting a parameter change. `No propagation` and `no rating` remain viable winners.

### Repair 8 — Repair status and gate evidence

Split or reclassify the cards in section 8, update stale child gates, make structural checks honest about semantics, qualify unverifiable pre-rebase claims, and repeat an independent conceptual review against the repaired bundle.

**Acceptance condition:** Every checked gate executes against the baseline it claims to verify; no stable card contains an unresolved architecture-shaping mechanism; historical claims link to evidence; the new review has no blockers.

### Repair dependency order

The set is smallest when performed in this order:

1. Reliance proposition and governance root define the policy frame.
2. Standing, disclosure, protected inputs, and decision rights define lawful computation surfaces.
3. Semantic object, negative/conflict, mapping, identity, exit, and lifecycle contracts define state and derivation boundaries.
4. Falsification and scenarios test those decisions.
5. Status and gates record only what survived.

Starting with propagation or rating experiments before steps 1-3 would test an unstable target because eligibility, outcomes, affected parties, and lawful inputs would still change beneath the experiment.

## 12. Final confidence statement

I read the complete indexed knowledge bundle—56 concept cards, 2,360 concept-card lines—plus the requested source report, both specifically named prior-art cards, GATES.md, all child gates, PLAN.md, README.md, the knowledge log/manifest, and the relevant validation scripts. I verified that the worktree was clean at exact commit `f5567a110333737d70e0dff06fda94c3a75abbd9`. I ran the repository's read-only validators and independently examined what they actually prove. No repository file was edited.

I also checked the full text of all four cited arXiv papers and official ESCO classification material. Confidence is **high** in the textual contradictions, missing decision rights, stale gate evidence, status inconsistencies, research-attribution corrections, and the existence of the four blockers. Confidence is **medium** in severity calibration for social harms and governance failure paths because those depend partly on deployment context and institutional design. Confidence is **low by necessity** in any claim that propagation, a rating form, or network standing will be useful, fair, calibrated, or attack-resistant: the repository contains no empirical data capable of establishing those properties.

I could not verify:

- the claimed 36-card pre-rebase dispositions against an earlier repository state, because the baseline is a root commit with no parent or recoverable earlier objects;
- the original two cold reviews summarized by `cold-review-reconciliation.md`, because their full texts are not present;
- live Grid or Raya behavior beyond the preserved consumer testimony;
- governance legitimacy, recipient comprehension, remedy effectiveness, or downstream cooperation;
- the availability and representativeness of real trust/evidence data;
- any empirical benefit, calibration, disparate impact, or attack bound for Markov or alternative propagation.

The verdict is therefore not “the system cannot work.” It is narrower and firmer: the current conceptual foundation does not yet determine what a conforming architecture must do at its most consequential seams. The four blockers and smallest repair set must be resolved before conceptual architecture can begin without silently legislating product policy.

## Appendix A — Complete concept-card reading manifest

### Vision

- `knowledge/vision/north-star.md`
- `knowledge/vision/problem.md`
- `knowledge/vision/product-boundary.md`
- `knowledge/vision/founding-laws.md`
- `knowledge/vision/vocabulary.md`
- `knowledge/vision/economic-alignment.md`

### Trust

- `knowledge/trust/trust-model.md`
- `knowledge/trust/trust-ledger.md`
- `knowledge/trust/typed-trust-graph.md`
- `knowledge/trust/trust-outputs.md`
- `knowledge/trust/network-standing.md`
- `knowledge/trust/recipient-relative-trust.md`
- `knowledge/trust/evidence-sufficiency.md`
- `knowledge/trust/visibility-and-derivation-authority.md`
- `knowledge/trust/trust-anchors-and-governance.md`
- `knowledge/trust/markov-propagation-hypothesis.md`
- `knowledge/trust/direct-experience-transition.md`
- `knowledge/trust/edge-application-contract.md`
- `knowledge/trust/technology-affordances-and-limits.md`
- `knowledge/trust/stress-scenarios.md`

### Ontology

- `knowledge/ontology/semantic-routing.md`
- `knowledge/ontology/esco-vocabulary-pack.md`
- `knowledge/ontology/cross-vocabulary-mappings.md`

### Passport

- `knowledge/passport/living-passport.md`
- `knowledge/passport/three-clocks.md`
- `knowledge/passport/person-controlled-disclosure.md`
- `knowledge/passport/passport-admission.md`
- `knowledge/passport/purpose-profile-and-materiality.md`
- `knowledge/passport/recipient-duties.md`
- `knowledge/passport/coverage-and-unobserved-contribution.md`
- `knowledge/passport/identity-plurality.md`
- `knowledge/passport/retention-erasure-and-exit.md`

### Evidence

- `knowledge/evidence/activity-spectrum.md`
- `knowledge/evidence/evidence-kinds.md`
- `knowledge/evidence/authority-and-claims.md`
- `knowledge/evidence/claim-lifecycle.md`
- `knowledge/evidence/collective-contribution.md`
- `knowledge/evidence/attribution-and-assistance.md`
- `knowledge/evidence/community-authority.md`
- `knowledge/evidence/semantic-portability.md`
- `knowledge/evidence/dispute-due-process.md`

### Rating

- `knowledge/rating/admissible-rating-questions.md`
- `knowledge/rating/rating-principles.md`
- `knowledge/rating/rating-vocabulary.md`
- `knowledge/rating/progressive-disclosure.md`
- `knowledge/rating/attack-model.md`
- `knowledge/rating/rating-form-open-question.md`

### Application

- `knowledge/applications/job-market.md`

### Prior art

- `knowledge/prior-art/grid-lineage.md`
- `knowledge/prior-art/esco-grid-lineage.md`
- `knowledge/prior-art/raya-lineage.md`
- `knowledge/prior-art/first-consumer-lessons.md`
- `knowledge/prior-art/inheritance-register.md`
- `knowledge/prior-art/cold-review-reconciliation.md`
- `knowledge/prior-art/trust-propagation-research.md`
- `knowledge/prior-art/trust-rebase-register.md`

## Appendix B — Other inspected material

- `knowledge/index.md`
- `knowledge/log.md`
- `knowledge/okf.json`
- `knowledge/references/grid-first-consumer.txt`
- `GATES.md`
- `PLAN.md`
- `README.md`
- `gates/leaf-vision.md`
- `gates/leaf-passport.md`
- `gates/leaf-evidence.md`
- `gates/leaf-rating.md`
- `gates/leaf-lineage.md`
- `gates/leaf-tooling.md`
- `gates/node-foundation.md`
- `gates/node-evidence-rating.md`
- `gates/node-lineage-tooling.md`
- `scripts/okf_lint.py`
- `scripts/test_okf_lint.sh`
- `scripts/check_rebase.py`
- `scripts/check_scenarios.py`
- `scripts/test_rebase_checks.sh`

## Appendix C — Finding index

| Severity | IDs | Count |
| --- | --- | --- |
| Blocker | B1-B4 | 4 |
| Major | M1-M16 | 16 |
| Minor | MIN1-MIN5 | 5 |
| Note | N1-N2 | 2 |

