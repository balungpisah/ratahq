# Fresh cold adversarial conceptual review: RataHQ OKF 0.2

## Review metadata

| Item | Result |
| --- | --- |
| Repository reviewed | `/Users/laptopdp/Developer/sabrang/ratahq` |
| Review date | 2026-08-27 |
| Decision under review | Whether the knowledge foundation is complete and coherent enough to begin conceptual architecture without architecture inventing product policy at consequential seams |
| Posture | All repository claims, checkmarks, dispositions, and earlier conclusions treated as untrusted assertions |
| Mutation policy | Repository read-only; targeted mutants were made only in `/tmp/ratahq-final-cold-review.Kjpgb9/mutant-knowledge` |
| Material read | README, PLAN, GATES, every current and historical gate file, all 71 concept cards (4,097 lines), both preserved source reports, index/log/manifest, and every validation script |
| Final verdict | **Not ready** |

## 1. Executive verdict

**Not ready.** The rectification is substantial and most of the original review has been genuinely repaired, but two direct contradictions remain on architecture-defining seams:

1. The canonical semantic-path law makes `related` and partial-overlap edges terminal discovery relations that cannot carry standing or a substantive conclusion, while mandatory scenario S02 requires a `narrower-to-related` route to produce an attenuated reliance prior.
2. The protected-linkage law says hidden linkage cannot alter value, availability, confidence, explanation, comparison membership, timing, or downstream action unless the person deliberately enters an assurance process, while S07/S19 authorize a trustee to deduplicate or make Common standing unavailable without stating that authorization and permit an observer-visible assurance/availability result dependent on the hidden link.

Either contradiction forces conceptual architecture to choose policy. The first requires deciding whether a discovery-only relation may carry trust. The second requires deciding whether privacy, duplicate-influence control, or output availability wins when protected linkage is necessary. Those are product/governance decisions, not neutral module or data-structure choices.

I found no evidence that the repository has smuggled in a database, blockchain, graph engine, protocol, programming language, identity provider, scoring formula, threshold, or rating visualization. The architecture-smuggling risk is instead semantic: contradictory acceptance contracts would make an architect legislate which normative text is controlling.

Severity count in this review:

- **Blocker: 2**
- **Major: 3**
- **Minor: 1**
- **Note: 2**

## 2. Verification performed

### 2.1 Deterministic results on the final working tree

| Check | Result | What it actually proves |
| --- | --- | --- |
| `python3 scripts/okf_lint.py knowledge --check-index-coverage` | Pass: `INDEX COVERAGE: complete`, `OKF 0.2 VALID` | Syntax, house metadata/link policy, and one index reference per concept |
| `bash scripts/test_okf_lint.sh` | Pass: `OKF_LINTER_TESTS_OK` | The linter accepts/rejects its fixture cases |
| `python3 scripts/check_rebase.py knowledge` | Pass: `36/36`; zero configured job-first phrases | Hard-coded inventory and phrase absence only |
| `python3 scripts/check_scenarios.py ...` | Pass: `30/30`; fields/threats complete | Scenario headings, eight nonempty fields, and global phrase presence |
| `python3 scripts/check_review_rectification.py knowledge --check all` | Pass: all advertised `complete` messages | Required files and phrases, 27 table IDs, source line count, and metadata values |
| `bash scripts/test_rebase_checks.sh` | Pass: `REBASE_CHECK_TESTS_OK` | One job-first mutation and removal of S30 are detected |
| `bash scripts/test_all_gates.sh` | **Fail** | Current leaf status is not fully met: IN5 and IN7 remain unchecked |

Direct gate status reported 26 met and two unmet current leaf gates: `gates/review-rectification/leaf-integration.md:25-28` (IN5) and `:35-36` (IN7). The only unchecked root gates are G1, G19, and G27 at `GATES.md:5-8,97-98,137-140`.

### 2.2 Adversarial mutation result

I copied `knowledge/` outside the repository and changed S17's expected state to say that a protected input covertly lowers Common standing and changes availability. Both the scenario checker and the full rectification checker still passed. This confirms the scripts' own disclaimers at `scripts/check_scenarios.py:2-6` and `scripts/check_review_rectification.py:2-6`: green output is document-shape evidence, not semantic proof.

### 2.3 Research-source spot verification

The four cited arXiv records exist and their abstracts support the repository's restrained attribution: [pairwise trust transitivity (1012.1358)](https://arxiv.org/abs/1012.1358), [a specific verifiable-credential issuer protocol (2308.01539)](https://arxiv.org/abs/2308.01539), [a formal process/model-checking framework (1607.02232)](https://arxiv.org/abs/1607.02232), and [a modular collaborative scoring pipeline with pretrust/vouches (2211.01179)](https://arxiv.org/abs/2211.01179). The current synthesis correctly labels the typed RataHQ substrate and its utility as project synthesis or untested intuition at `knowledge/prior-art/trust-propagation-research.md:17-21,23-61`. [ESCO](https://esco.ec.europa.eu/en/classification) is also correctly bounded as an occupational/skills classification rather than proof of person-level competence at `knowledge/ontology/esco-vocabulary-pack.md:17-21`.

## 3. Findings

### F1 — Discovery-only semantic paths are simultaneously forbidden and required to carry a prior

**Severity:** Blocker

**Exact locations:**

- `knowledge/ontology/semantic-path-composition.md:18,27-31,35-39,47-51,55`
- `knowledge/trust/stress-scenarios.md:37-53` (S02)
- `knowledge/ontology/semantic-routing.md:31,35-39`
- `knowledge/prior-art/cold-adversarial-review-reconciliation.md:31,53`
- `gates/review-rectification/leaf-semantics-propagation.md:20-23,35-41`

**Challenged claim:** M4/MIN5 are repaired and the path algebra plus paired example give one conservative, conceptually executable rule.

**Concrete failure path:** A source repair role maps through a `related` or partial-overlap relation into maintenance triage. The path card says that relation is a terminal discovery edge and cannot be followed to carry standing or a substantive conclusion. Its positive surgeon example is expressly “not yet a reliance prior.” S02 nevertheless says the `narrower-to-related` route permits “an attenuated prior for triage.” An architecture implementing the card must refuse the prior; an architecture passing S02 must create it.

**Why existing concepts fail:** Attenuation estimates reach only after semantic eligibility. It cannot convert a discovery-only relation into an eligible trust relation (`semantic-routing.md:37`). Path approval also cannot strengthen a relation beyond its least-permissive edge (`semantic-path-composition.md:31`). No other card defines a distinct relation class or independent evidence that would authorize the S02 prior.

**Smallest coherent repair:** Make S02 discovery-only: it may surface the reviewed diagnostic evidence, after which sufficiency and a new assessment may support supervised triage; no standing/recipient prior travels through the related edge. If an attenuated prior is truly intended, add a distinct composable relation with its authority, evidence, purpose, and failure rule, and update the canonical algebra—not just the scenario.

**Affected cards/gates:** Semantic path composition, semantic routing, cross-vocabulary mappings, trust model, typed graph, Markov hypothesis, S02/S03, SP4, SP7, SP8, G14, G24, M4, MIN5.

**Readiness consequence:** Conceptual architecture cannot define graph eligibility, path evaluation, or projection behavior without choosing which normative rule to violate. This blocks entry.

### F2 — Hidden-link influence scenarios violate the authorization and observable-noninterference contract

**Severity:** Blocker

**Exact locations:**

- `knowledge/trust/visibility-and-derivation-authority.md:59-64`
- `knowledge/trust/identity-and-influence-plurality.md:20-26,28-38`
- `knowledge/trust/typed-trust-graph.md:40-46,52-54`
- `knowledge/passport/identity-plurality.md:20-24`
- `knowledge/trust/stress-scenarios.md:127-143` (S07)
- `knowledge/trust/stress-scenarios.md:343-359` (S19)
- `knowledge/prior-art/cold-adversarial-review-reconciliation.md:34-35`

**Challenged claim:** Identity non-linkage, common-control influence limits, probing resistance, and Common-standing availability have one determinate contract.

**Concrete failure path:** X and Y are secretly controlled by one person. S19 lets a trustee produce a common-control cap and says Common standing becomes unavailable if a non-leaking limitation is impossible. S07 similarly allows common control to limit influence under “declared computation authority.” Neither scenario requires the person's deliberate enrollment and authorization required by `identity-and-influence-plurality.md:26`. If the linked pair receives a cap/unavailable result while an observably identical unlinked pair does not, a recipient can compare values or availability and infer linkage. If the system refuses to vary the result, it cannot guarantee that X and Y do not multiply influence as S19 requires.

**Why existing concepts fail:** The canonical policy offers two lawful escapes—deliberately authorized assurance whose disclosed state is accepted, or uniform structural limits independent of hidden knowledge. The scenarios omit the first and make the second conditional on the hidden link. “Probing-resistant” is asserted as an outcome, not a rule that resolves the counterfactual. Noninterference expressly covers eligibility, availability, comparison membership, explanation, timing, and downstream action.

**Smallest coherent repair:** Rewrite S07/S19 into two explicit branches:

1. a person deliberately authorizes a declared assurance process for this computation and accepts disclosure of the assurance state without linked identities; or
2. no linkage is used, and the same structural cap or unavailable state applies to the entire public proposition class regardless of whether a hidden link exists.

The trustee's appointment, mandate, review, contest, and appeal should trace to the constitutional/decision-rights cards. The scenario must prohibit any branch in which a pre-existing secret changes an observer-visible result.

**Affected cards/gates:** Identity and influence plurality, identity plurality, visibility/derivation authority, typed graph, network standing, constitutional governance, decision rights, S07/S19/S30, SD3-SD4/SD7, G6, G22, G25, M7, M8, M14.

**Readiness consequence:** Conceptual architecture cannot choose a cache key, graph view, assurance state, availability rule, or privacy boundary without deciding a product-policy tradeoff the foundation currently states both ways. This blocks entry.

### F3 — Frame-complete disclosure still has an unresolved noninterference/completeness fork

**Severity:** Major

**Exact locations:**

- `knowledge/trust/disclosure-selection.md:18-20,24-31,33-43`
- `knowledge/passport/person-controlled-disclosure.md:36-40`
- `knowledge/passport/purpose-profile-and-materiality.md:28,32-40`
- `knowledge/trust/visibility-and-derivation-authority.md:59-64`
- `knowledge/trust/stress-scenarios.md:289-305` (S16)

**Challenged claim:** The four selection regimes fully close favorable-subset deception while hidden material remains observably noninterfering.

**Concrete failure path:** Six reviews fall inside one independently declared source/time frame; the subject authorizes only three favorable reviews. A frame-complete label requires every eligible item in the frame to be included and authorized (`disclosure-selection.md:27`). If the other three make the label unavailable or force a curated label, label/availability leaks that protected items exist, contrary to `:31` and the observable-equivalence rule. If hidden items are placed outside the “eligible universe” so the label does not change, the authorized favorable subset can be called complete within an authorization-defined universe, recreating the deceptive selection problem. S16 tests only the easy case where the disclosed set is already labeled subject-curated; it does not test a request for frame completeness over a frame containing protected members.

**Why existing concepts fail:** The text does not state whether a frame's membership predicate must be outcome-independent and public/common, whether merely knowing the frame cardinality requires disclosure authority, or whether requesting frame completeness is itself authorization to reveal the all-items-included fact. The noninterference rule and completeness definition have no stated precedence.

**Smallest coherent repair:** Require frame membership and eligibility predicates to be fixed before outcomes and independently of subject item-by-item authorization. Permit a frame-complete claim only when the subject explicitly authorizes the completeness fact for that entire predeclared frame or when membership is already common/public. Otherwise the result is subject-curated without revealing why; no “complete” label is available. Add a scenario comparing identical visible subsets where one has hidden in-frame items.

**Affected cards/gates:** Disclosure selection, person-controlled disclosure, purpose profiles, evidence sufficiency, visibility/derivation authority, S16/S17, SD2-SD3/SD7, G6, B3, M8.

**Readiness consequence:** A conservative architecture can avoid the error by offering no completeness claim for private frames, but the foundation has not selected that policy. This is major and architecture-blocking in any feature that offers frame completeness, though it does not invalidate curated item-specific projections.

### F4 — Consequence classes and recipient-assurance levels do not form an executable policy mapping

**Severity:** Major

**Exact locations:**

- `knowledge/trust/reliance-proposition.md:34-37,45-53,55-61`
- `knowledge/trust/recipient-assurance-and-remedy.md:32-41`
- `knowledge/passport/recipient-duties.md:34-36,42-46`
- `knowledge/trust/projection-lifecycle-delivery.md:46-50`
- `knowledge/trust/edge-application-contract.md:38-44`

**Challenged claim:** The reliance proposition's consequence class “fixes” the minimum recipient assurance level and downstream lifecycle behavior.

**Concrete failure path:** A purpose is materially consequential but reversible, involves strong power imbalance, and has modest safety exposure. The reliance card defines at least three descriptive consequence groups: readily reversible/limited, materially consequential, and high-consequence/difficult-to-reverse. The assurance card defines Advisory, Controlled, Consequential, and Prohibited, but supplies no mapping from the former to the latter. `Prohibited` is a feasibility/refusal outcome, not a severity class. One architect can map “materially consequential” to Controlled; another can map it to Consequential; both can claim the prose supports them. Their freshness, human-review, audit, legal-enforcement, and fail-closed behavior then differs.

**Why existing concepts fail:** The cards state that facts, not application labels, control classification, but do not define the classification authority, mapping table, escalation precedence, or how multiple factors compose. “At least” leaves the type boundary open while downstream cards use the class as though it were fixed.

**Smallest coherent repair:** Separate `risk/consequence class` from `assurance disposition`. Define a governed mapping table with minimum outcomes, including when controls raise an eligible use, when inadequate controls yield `assurance insufficient`, and when the proposition is categorically prohibited. Name the authority that versions this policy and require stricter-factor precedence.

**Affected cards/gates:** Reliance proposition, recipient assurance, recipient duties, edge contract, projection lifecycle, decision rights, purpose profiles, S14/S24/S25/S30, GR1/GR5, IN2, B1, M10-M11, M16.

**Readiness consequence:** Architecture can model a versioned policy table without choosing its values, but cannot hard-code state transitions or assurance defaults from the current text. This requires a bounded pre-interface policy gate.

### F5 — The claimed aggregate gate runner is non-transitive and structurally circular

**Severity:** Major

**Exact locations:**

- `README.md:15-26`
- `GATES.md:5-8,97-98,137-140`
- `gates/review-rectification/leaf-integration.md:25-28,35-36`
- `scripts/test_all_gates.sh:13-22,24-53`
- `scripts/check_review_rectification.py:2-6,192-223`

**Challenged claim:** The full runner becomes green only after the fresh independent-review gate is evidenced, executes current gates transitively, and avoids letting phrase-presence results claim semantic completion.

**Concrete failure path:** `test_all_gates.sh` reads only the four leaf gate files. It never reads root `GATES.md` and never checks G19. IN5's own CHECK is `test_all_gates.sh`; once IN5 is manually checked, the script's leaf-status step accepts that checkbox rather than executing the embedded CHECK, so the alleged transitive gate verifies itself. IN7 is an internal “four-pass integration audit,” not necessarily the fresh independent review named in G19. A maintainer can check IN5/IN7 and obtain `ALL_CURRENT_GATES_OK` while G19 remains unchecked.

**Why existing concepts fail:** The gate-status utility parses checkmarks and evidence; it does not execute CHECK fields. The structural rectification script prints labels such as `GOVERNANCE CONTRACT: complete` from phrase presence even though its docstring correctly disclaims semantic proof. Current root gates are honest today because they remain unchecked, but the runner described in README does not enforce them.

**Smallest coherent repair:** Make the aggregate runner verify root current gates or a noncircular machine-readable dependency manifest. IN5 must not depend on the runner that depends on IN5. Represent the independent-review artifact/path, verdict, baseline, and acceptable residual majors as explicit runner inputs, while retaining the human nature of the verdict. Rename phrase-check output from `complete` to `shape present` or equivalent.

**Affected cards/gates:** README, GATES G1/G19/G27-G28, IN5/IN7, aggregate runner, rectification checker, M12.

**Readiness consequence:** This does not by itself make the conceptual model wrong, but it can falsely certify readiness and is therefore a major completion-control defect.

### F6 — S18 ambiguously permits a public-claim product to become post-exit person discovery

**Severity:** Minor

**Exact locations:**

- `knowledge/trust/nonparticipant-and-post-exit.md:22-38`
- `knowledge/trust/stress-scenarios.md:325-341`

**Challenged claim:** All scenarios faithfully enforce the categorical post-exit no-person-standing/no-discoverability rule.

**Concrete failure path:** S18 says P is “not discoverable through person-centered standing unless a separately explicit public-claim product is authorized.” The canonical state card allows a public claim only in its source/claim context and forbids person-level standing or an ambient dossier. The scenario's `unless` can be read as authorizing a new product to restore person discovery.

**Why existing concepts fail:** The canonical card is clear, but the acceptance scenario is the artifact architecture is told to pass. An implementer could treat “public-claim product” as an exception to the no-discoverability rule.

**Smallest coherent repair:** Replace the exception with: the claim may remain discoverable only inside its independently authorized source/claim context and never as person-centered standing, cross-claim search, or a dossier.

**Affected cards/gates:** Nonparticipant/post-exit, S18, SD5/SD7, G25, M9/M14.

**Readiness consequence:** The canonical card gives a conservative answer, so this is not independently blocking, but the scenario should be corrected before it becomes an acceptance test.

### N-F1 — Historical gate evidence retains stale numbers and removed paths

**Severity:** Note

**Exact locations:** `gates/leaf-lineage.md:3,10`; `gates/leaf-passport.md:3,8-20`; `knowledge/references/grid-first-consumer.txt:106`.

**Challenged claim:** Historical evidence remains usable without being confused with current proof.

**Concrete failure path:** A reader or future aggregator treats the historical leaf files as live and concludes that the attachment has exactly 105 lines or that the removed `knowledge/passport/job-market-integration.md` remains part of the current concept set.

**Why existing concepts fail:** The historical labels prevent a current readiness defect, but stale facts remain inside artifacts a naive tool can parse.

**Smallest coherent repair:** Preserve the files, but add an explicit machine-readable `historical: true` marker or exclude list to gate tooling; optionally annotate the stale line count and removed path without rewriting history.

**Affected cards/gates:** Historical lineage/passport leaves, source-evidence audit, gate aggregation.

**Readiness consequence:** None if the current/historical boundary continues to be honored; this is provenance hygiene.

### N-F2 — The working tree is a rectification workspace, not an immutable reviewed commit

**Severity:** Note

**Exact locations:** repository state reported by `git status --short`; `HEAD` at `f5567a110333737d70e0dff06fda94c3a75abbd9`; review baseline language at `README.md:12-26` and `GATES.md:101-105`.

**Challenged claim:** The independently reviewed foundation is a reproducible, stable object.

**Concrete failure path:** Content changes after this review while the same baseline commit and green/manual evidence continue to be cited, so a later reader cannot establish which bytes received the verdict.

**Why existing concepts fail:** “Working tree is stable” is coordination testimony, not a content identity. Git HEAD does not contain the reviewed rectification state.

**Smallest coherent repair:** Commit the repaired foundation or record a content digest and bind the independent-review artifact, gate evidence, and verdict to it.

**Affected cards/gates:** README readiness claim, G19/G27/G28, future review evidence.

**Readiness consequence:** It does not change the semantic verdict of the bytes reviewed here, but it must be fixed before those bytes are used as durable gate evidence.

## 4. Contradiction matrix

| ID | Concept A | Concept B | Classification | Consequence |
| --- | --- | --- | --- | --- |
| C1 | `semantic-path-composition.md:27-31,49-51`: related/partial-overlap is terminal discovery and positive example is not a reliance prior | `stress-scenarios.md:45-53`: a narrower-to-related path yields an attenuated triage prior | **Direct contradiction / Blocker** | Graph and projection architecture must choose policy |
| C2 | `visibility-and-derivation-authority.md:61-64`: hidden input cannot alter availability, comparison, timing, or action | `stress-scenarios.md:347-359`: hidden common control changes independence accounting or Common-standing availability | **Direct contradiction / Blocker** | Privacy boundary and influence control cannot both be implemented as written |
| C3 | `identity-and-influence-plurality.md:26`: linkage accounting requires deliberate person authorization | `stress-scenarios.md:133-141,349-357`: trustee authority is asserted without that authorization | **Missing authority / Blocker component** | Architecture would invent consent/authority flow |
| C4 | `disclosure-selection.md:27`: every eligible item in the frame is included and authorized | `:31` plus noninterference: protected items outside the authorized universe cannot change label/availability | **Unresolved precedence / Major** | Private frame completeness can leak existence or become tautologically selective |
| C5 | `reliance-proposition.md:57`: at least three consequence groups | `recipient-assurance-and-remedy.md:34-41`: four assurance outcomes are “fixed” by class | **Undefined mapping / Major** | Different conforming architectures can enforce different controls |
| C6 | `README.md:26`: aggregate runner greens only after fresh independent review | `test_all_gates.sh:17-22`: only leaf checkmarks are read; G19 is not checked | **Direct evidence contradiction / Major** | False-positive readiness is possible |
| C7 | `nonparticipant-and-post-exit.md:27-36`: no person-level output/discovery; public claim stays in source context | `stress-scenarios.md:335`: “unless” a public-claim product is authorized | **Scenario ambiguity / Minor** | A future test could reopen ambient discovery |

Intentional differences tested and found coherent:

- Common standing and Purpose-relative projection are noninterchangeable; private inputs do not alter Common standing (`network-standing.md:21-31`).
- Different recipient-relative results are legitimate because recipient roots and direct experience differ; they are not claims that truth changes by observer (`recipient-relative-trust.md:17-21`).
- Historical existence and current derivation effect are distinct (`trust-ledger.md:40-50`; `semantic-object-and-dependency-model.md:45-55`).
- Sufficiency is independent of favorability, and unknown epistemic status is independent of a proportionate operational response (`evidence-sufficiency.md:17-19,39-53`).
- A subject cannot rewrite an independent source's assertion, while source authorship does not grant derivation/disclosure authority (`decision-rights.md:41-49`).

## 5. Actor and authority audit

| Actor/power | Current owner or authority chain | Audit result |
| --- | --- | --- |
| Constitutional constituency | Three affected classes; class representation, multi-class quorum, heightened affected-person assent | **Conceptually constituted.** Political legitimacy and capture resistance remain field/governance evidence questions, not an architecture invention (`constitutional-governance.md:19-39`). |
| Policy authority | Charter-delegated body separated from operation and final appeal | **Closed conceptually** (`constitutional-governance.md:41-55`). |
| Operational steward | Applies policy; cannot amend mandate or appoint its reviewer | **Closed conceptually.** |
| Independent review/audit | Reviews common control, capture, impact, compliance, validation | **Closed conceptually**, subject to real independence evidence. |
| Independent appeal | Charter-rooted final internal review, separated from proposer/operator/resolver | **Closed conceptually** (`constitutional-governance.md:71-75`). |
| Claimant/source | Owns authorship/correction only within mandate | **Closed conceptually** (`decision-rights.md:45-47`). |
| Subject | Necessary authority/veto for subject-controlled private admission, derivation, disclosure | **Closed conceptually.** |
| Interpreting authority | Authors bounded assessment; does not inherit data/claim permissions | **Closed conceptually** (`purpose-profile-and-materiality.md:22-26`). |
| Community recognition body | Charter-delegated, separated from anchors, mappings, appeal | **Closed conceptually**, with valid later operational evidence gate (`community-authority.md:32-51`). |
| Anchor authorities | Nomination, approval, operation, monitoring, removal, appeal separated | **Closed conceptually**, formula/diversity thresholds remain later candidates (`trust-anchors-and-governance.md:35-45`). |
| Restricted-process adjudicator | Independent of claimant, recipient, interpreter, operator; threshold, notice, audit, expiry, remedy | **Closed conceptually** (`dispute-due-process.md:29-39`). |
| Identity/linkage trustee | Appears in scenarios but not assigned a complete decision-right chain; subject authorization omitted there | **Open; part of F2.** |
| Recipient/downstream processor | Named privity, equivalent duties, own delivery identity, controls scaled by consequence | **Bounded but enforcement-dependent** (`recipient-assurance-and-remedy.md:19-53`). |
| Beneficiary/harmed third party | Required in proposition; notice, alternatives, redress, remedy follow material exposure | **Closed conceptually**, subject to jurisdiction and field validation. |

The constitutional model no longer has the original simple circularity: it names an affected constituency, inaugural ratification, delegation, separated powers, amendment, emergency limits, appeal, and refusal. A malicious organization cannot gain substantive community/anchor/mapping authority merely by writing a charter. A coordinated coalition may still capture real institutions, but that is acknowledged and routed to common-control review and field evidence; architecture need not decide legitimacy by graph score.

## 6. Privacy and information-flow audit

| Flow | Rule | Result |
| --- | --- | --- |
| Private subject material → Common standing | Categorically excluded | **Coherent** |
| Private authorized material → Purpose-relative projection | Allowed only for named subject/recipient/purpose/time | **Coherent** |
| Protected unauthorized material → ordinary output | Observable noninterference over value, confidence, eligibility, availability, explanation, errors, timing, refresh, action | **Strong canonical rule** |
| Protected material → restricted safety/legal act | Separate, non-standing process with threshold, independent authority, notice/representation, audit, expiry, appeal, remedy | **Coherent bounded exception** |
| Hidden identity linkage → influence | Only deliberate assurance or uniform structural bounds | **Canonical rule strong; S07/S19 contradict it (F2)** |
| Disclosure selection → representativeness | Curated/item-specific; frame-complete; rule-bound; illustrative | **Mostly coherent; private frame membership remains open (F3)** |
| Recipient delivery → onward use | Named downstream privity and equivalent controls | **Conceptually bounded; prevention and remedy remain empirical** |
| Exit/nonparticipation → outputs | No passport, Common standing, recipient projection, person rating, people search, or dossier | **Coherent; S18 wording should be fixed** |
| Aggregate accountability → singling-out | Restricted process requires differencing review | **Correctly acknowledged; empirical probing remains required** |

No hidden global score was found. The main residual privacy danger is not a secret numeric score but observable state changes—especially availability and assurance state—conditioned on protected linkage or private frame membership.

## 7. Semantic and output audit

The four derived outputs are now coherent and separately owned:

1. Common standing: low-consequence public discovery prior.
2. Recipient-relative trust: recipient-rooted Purpose-relative prior.
3. Evidence sufficiency: answerability gate, not favorability.
4. Bounded substantive assessment: accountable conclusion, including favorable/unfavorable/mixed/refusal.

Rating is correctly presentation rather than a fifth inference (`trust-outputs.md:37-45`; `bounded-substantive-assessment.md:41-47`; `rating-principles.md:18-22`). No output may be silently averaged into a global trust signal.

Semantic objects and dependency direction are materially repaired: Event, Observation, Claim, Artifact, Credential, Assessment, Trust assertion, Policy event, Mapping, and Derivation have distinct roles and lifecycle effects (`semantic-object-and-dependency-model.md:20-55`). Copies group by canonical upstream dependency and controlling source (`:37-43`). Identifier technology is properly deferred; architecture must preserve the identity invariant but does not have to invent its policy meaning.

Negative, cautionary, contradicted, disputed, missing, and resolved-unfavorable states have ordered nonnumeric roles (`negative-and-conflicting-signals.md:20-42`) and are prohibited from becoming arbitrary negative mass in a positive walk (`:46-50`). That closes the original signed/negative-output ambiguity at the conceptual level.

The one failing semantic seam is path composition (F1): the canonical algebra is conservative and executable, but S02 demands the opposite outcome.

## 8. Scenario-coverage audit

All 30 required IDs and eight structured fields are present. Presence is not semantic adequacy.

| Scenario group | Judgment |
| --- | --- |
| S01, S03-S06, S08-S15 | Broadly coherent with canonical cards |
| S02 adjacent transfer | **Fails:** conflicts with discovery-only path law (F1) |
| S07 Sybil farm | **Fails authorization detail:** computation authority is not subject linkage authorization (F2) |
| S16 favorable subset | Covers curated selection, but not protected in-frame membership and completeness (F3) |
| S18 exit with surviving claims | Canonical result mostly correct; “unless public-claim product” is ambiguous (F6) |
| S19 pseudonym/shared influence | **Fails:** availability/assurance may depend on protected link without authorization (F2) |
| S20 copied evidence | Coherent; copied containers do not multiply observation independence |
| S21 composed mappings | Coherent negative path test |
| S22 captured coalition | Coherent governance/capture test |
| S23 manufactured direct experience | Coherent separation of local update and independent validation |
| S24 unknown in safety-critical use | Coherent epistemic/operational distinction |
| S25 notice failure | Coherent fail-closed delivery state |
| S26 protected collective members | Coherent collective/individual and third-party boundary |
| S27 nonemployment/no-score | Coherent and demonstrates the substrate need not require rating or propagation |
| S28 bad-prior correction | Coherent conceptual expectation; update curve remains validly deferred |
| S29 disconnected graph/direct evidence | Coherent; standing is not a prerequisite for substantive evidence |
| S30 compound attack | Coherent end-to-end refusal, but inherits F1-F3 policy gaps |

The suite covers honest failure and compound attack categories, but three scenarios are not semantically passable against the canonical cards. The substantive contract represented by checked gate G14 and original finding M14 therefore remains open despite `30/30 present`.

## 9. Status, evidence, and historical-honesty audit

- All 71 concept cards carry `status`, `normative_stability`, `mechanism_maturity`, and `evidence_level`; no card claims `architecture_ready`.
- `status` is correctly treated as document lifecycle rather than readiness (`status-and-readiness.md:17-35`).
- Evidence is honestly modest: most normative cards are `reasoned`; papers are `prior_art_supported`; Grid/Raya are `consumer_testimony`; no field-tested or independently replicated effectiveness is claimed.
- The 1,098-line cold review is preserved with baseline and provenance. The Grid report has 106 current lines and remains testimony.
- The rebase register now says it “asserts” and “does not prove” pre-Git history (`trust-rebase-register.md:15-17`). The earlier two reviews are explicitly unavailable and not independently auditable (`cold-review-reconciliation.md:15-19`).
- Research attribution uses source-supported, RataHQ synthesis, and untested intuition consistently, and falsification permits no propagation to win (`propagation-falsification-protocol.md:18-43`).
- The remaining overstatement is gate mechanics, not card evidence status (F5).

## 10. Original 27 findings: verified disposition

Legend:

- **Closed** — the actual repaired concepts now supply a coherent conceptual contract.
- **Bounded/deferred** — the conceptual boundary is sufficient and a named architecture, research, governance, or field gate legitimately owns the residual.
- **Open** — contradiction, missing precedence, or false completion remains.

| ID | Cold-verification disposition | Evidence and reason |
| --- | --- | --- |
| B1 | **Closed** | Canonical fields and field-to-policy effects now exist at `reliance-proposition.md:21-59`; assurance mapping is a downstream Major (F4), not absence of the proposition. |
| B2 | **Closed** | Common, Purpose-relative, and Internal experiment modes have distinct universes, visibility, comparability, exit, and withholding (`network-standing.md:19-31`). |
| B3 | **Open** | Curated subset claims are fixed, but frame-complete/private-membership precedence is unresolved (F3). |
| B4 | **Closed** | Constituency, inaugural ratification, charter, delegation, separation, common control, amendment, emergency, appeal, and refusal are explicit (`constitutional-governance.md:17-75`). Real legitimacy still needs field validation, but architecture does not have to invent the constitutional contract. |
| M1 | **Closed** | Fourth bounded substantive assessment exists and rating is presentation only. |
| M2 | **Closed** | Ten semantic classes, dependencies, copied identity, and lifecycle propagation are explicit. |
| M3 | **Closed** | Ordered nonnumeric roles and positive-walk exclusions are explicit. |
| M4 | **Open** | Canonical algebra is explicit but S02 contradicts it (F1). |
| M5 | **Bounded/deferred** | Attribution is corrected and a preregistered falsification protocol can reject all propagation; actual experiments remain the valid next gate. |
| M6 | **Closed** | Local update and independent validation are separated with exposure/confounding/censoring/external assessor. Efficacy research is a valid later gate, not missing product policy. |
| M7 | **Open** | Canonical rule is good, but mandatory identity scenarios omit deliberate authorization and condition visible states on hidden linkage (F2). |
| M8 | **Open** | Protected-input rule/restricted process are strong, but S07/S19 and the private-frame fork violate or bypass observable noninterference (F2/F3). |
| M9 | **Closed** | Retention, identity resolution, graph/output eligibility, discoverability, notice, contest, and public claims are independently specified. |
| M10 | **Closed** | Unknown remains non-adverse epistemically while proportionate nonreliance, alternatives, notice, impact review, contest, and remedy are explicit. Impact evidence remains later work. |
| M11 | **Bounded/deferred** | Four control classes, downstream privity, sanction, refusal, and honest technical limits exist; enforcement and recovery rates are valid field gates. |
| M12 | **Open** | Historical gates are labeled, but the current aggregate runner is circular and does not enforce root G19 (F5). |
| M13 | **Closed** | Registers no longer claim proof and unavailable sources are disclosed; the qualified history is the correct contract. |
| M14 | **Open** | Thirty structured scenarios exist, but S02/S07/S19 cannot all pass the canonical contracts. |
| M15 | **Closed** | The five-permission matrix assigns all requested roles and precedence (`decision-rights.md:19-60`). |
| M16 | **Closed** | Four delivery modes, acknowledgement, failed notice, stale-unconfirmed, fail-closed consequential use, delegation, and liability exist. Enforcement effectiveness remains later work. |
| MIN1 | **Closed** | S27 supplies a complete nonemployment no-score journey; mutual aid also appears in the reliance example. |
| MIN2 | **Closed** | Five coverage dimensions are canonical and distinct (`vision/vocabulary.md:39-44`; `rating-vocabulary.md:20-30`). |
| MIN3 | **Closed** | Knowledge foundation/conceptual model and next conceptual-architecture phase are clearly separated (`status-and-readiness.md:48-50`). |
| MIN4 | **Bounded/deferred** | Three semantic depths are bounded; placement/form must beat no-rating under preregistered comprehension/misuse testing. |
| MIN5 | **Open** | The positive worked example is discovery-only, but S02 incorrectly claims an attenuated prior across the discovery barrier (F1). |
| N1 | **Closed** | Three readiness axes are present on every concept and none is architecture-ready. |
| N2 | **Closed** | Grid/Raya material is consistently labeled consumer testimony, not independent RataHQ validation. |

Summary: 17 closed, 3 bounded/deferred with valid next-phase gates, and 7 open (B3, M4, M7, M8, M12, M14, MIN5).

## 11. Non-findings

The following were actively attacked and found coherent at the claimed conceptual level:

1. **No universal human-worth score.** Common standing is low-consequence discovery only; ratings present one output; cross-domain totals are forbidden.
2. **No hidden global score.** The ledger stores semantic objects and lifecycle, not a reputation balance; derived outputs retain versioned manifests.
3. **Constitutional authority is no longer merely declarative.** It has a constituency/charter root, inaugural-ratification limits, separated bodies, common-control treatment, amendment, appeal, and terminal refusal.
4. **All five permission classes and precedence are explicit.** Admission, retention, derivation, disclosure, and explanation do not imply one another.
5. **Standing modes are genuinely noninterchangeable.** Common standing uses a common public universe; Purpose-relative projections may use authorized private/recipient material; Internal experiments cannot affect treatment.
6. **Restricted process is not ordinary secret scoring.** Its maximum outward claim, independence, notice, audit, expiry, appeal, and remedy are bounded.
7. **Four outputs and rating-as-presentation are coherent.** The earlier missing assessment output is repaired.
8. **Copied evidence does not multiply independence.** Canonical upstream dependency and controlling source are explicit.
9. **Negative/conflict states are not arbitrary signed mass.** The ordered roles are conceptually determinate.
10. **Post-exit person-level standing is prohibited.** Surviving public assertions remain source-context claims, not a passport.
11. **Direct experience is not self-validating.** Recipient updates are separate from independent model evaluation.
12. **Unknown is not distrust, but uncertainty may support a proportionate operational response.** This distinction is now explicit and does not promise favorable outcomes.
13. **Recipient duties are not misrepresented as technical prevention.** The cards acknowledge screenshots, copying, human memory, weak privity, and enforcement limits.
14. **Projection delivery has honest failure states.** Sent, delivered, acknowledged, complied, failed notice, stale, invalidated, and refreshed remain distinct.
15. **Research claims are bounded and falsifiable.** No-propagation and no-rating are viable winners.
16. **Historical evidence is qualified.** Missing earlier reviews and pre-Git snapshots are not reconstructed as facts.
17. **Employment is genuinely an edge application.** S27 proves a nonemployment path where neither graph recognition nor rating is required.
18. **No architecture technology is selected.** Ledger, graph, Markov, ESCO, credentials, and manifests remain semantic responsibilities or candidates, not stack decisions.

## 12. Smallest coherent repair set

1. Reconcile S02 with the path algebra by making the route discovery-only, or create and govern a distinct relation that truly permits a prior.
2. Rewrite S07/S19 so hidden linkage affects influence only through deliberate subject-authorized assurance or through a uniform class-wide structural rule independent of the secret.
3. Resolve frame-complete membership under privacy: predeclare an outcome-independent frame and require explicit authorization of the completeness fact, otherwise label the set curated.
4. Separate consequence/risk class from assurance disposition and add a governed minimum-control mapping.
5. Make the current gate runner noncircular and explicitly require the immutable independent-review artifact/verdict before it can green.
6. Remove S18's apparent public-claim-product exception to the post-exit no-person-discovery rule.
7. Re-run the semantic review on an immutable commit/content digest, not only the working tree.

## 13. Final decision

**Verdict: Not ready.**

The foundation is much closer than the preserved review's baseline: reliance, constitutional governance, decision rights, the four outputs, semantic object/dependency identity, negative/conflict routing, post-exit behavior, direct-experience validation, operational uncertainty, recipient assurance, lifecycle delivery, research attribution, status axes, historical honesty, coverage vocabulary, and most scenarios are now materially coherent.

Nevertheless, F1 and F2 are blockers under the exact decision posed. They are direct normative conflicts about semantic eligibility and protected-link influence—both consequential architecture seams. F3-F5 add significant policy/readiness ambiguity. Until those are repaired, a conceptual architect would have to decide which promise is real. No amount of green phrase checking can make that choice legitimate.
