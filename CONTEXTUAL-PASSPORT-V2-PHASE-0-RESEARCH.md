# Contextual Passport v2 Phase 0 research decision

Status: selected internal development direction; no implementation or release authorization.

Decision date: 2026-09-01.

This record resolves the research questions in Section 16 of
`CONTEXTUAL-PASSPORT-V2-IMPLEMENTATION-PLAN.md` far enough to begin contract design. It combines an
arXiv category-divergence pass with full-paper and standards review across statistics, strategic
reputation, community moderation, private identity, and vocabulary transfer.

It does not authorize a concealed campaign, external pilot, person-facing result, production
activation, or use of either consumed held-out campaign. No result from those campaigns is a tuning
input here.

## 1. Decision in plain language

RataHQ should learn whether a source has been accurate about one declared kind of claim in one
declared context by looking at later, independently eligible outcomes. It should preserve uncertainty
when those outcomes are sparse, dependent, selectively resolved, or contested.

It should not turn popularity, votes, blocks, reports, graph centrality, account count, or vocabulary
proximity into evidence that a person is generally reliable. Those inputs have narrower uses:

- ordinary votes may order content inside a room;
- blocks and mutes immediately protect the actor who uses them;
- reports route a scoped claim to review;
- provenance and control relationships limit which observations count as independent;
- ESCO and local vocabularies describe and discover contexts; and
- canonical identity accounting prevents one person from multiplying a shared influence budget.

The first reliability candidate is therefore a conservative context-specific Bayesian count model,
with Wilson as an audit comparator, not a graph-propagation model and not a universal person weight.
Adverse information remains a separate staged, nonnumeric process. Vocabulary transfer and recency
decay begin disabled.

## 2. Selected statistical candidate

### 2.1 Estimand and eligible trial

The estimand is not “how good is this person?” It is the probability that a source's assessment of a
specific registered claim type, direction, context, outcome type, and protocol is supported by an
eligible terminal resolution.

An eligible binary trial must have:

- an assessment issued before its outcome;
- a predeclared success/failure interpretation;
- a terminal resolution before the calculation cutoff;
- outcome and resolution authority adequate for that interpretation;
- recorded observation opportunity, treatment, confounding, censoring, contest, and represented time;
- no dependence on the Passport output being evaluated;
- one canonical dependency identity for copied or jointly caused evidence; and
- no current-event influence on the weight applied to that event.

Unresolved observations are not failures. Repeated copies are not trials. A room vote, engagement,
recipient satisfaction, or Passport-created opportunity is not an independent validation outcome.

### 2.2 Conservative contextual Beta posterior

For source `s` and exact context/protocol key `c`, let `S_sc` and `F_sc` be independently eligible
resolved favorable and unfavorable binary trials. Let `m_c` be a documented parent baseline computed
without the target source where feasible, and let `kappa` be a small capped prior effective sample
size:

```text
p_sc ~ Beta(kappa * m_c, kappa * (1 - m_c))

p_sc | data ~ Beta(kappa * m_c + S_sc,
                   kappa * (1 - m_c) + F_sc)
```

The snapshot reports, rather than hiding:

- posterior mean;
- central credible interval;
- conservative lower posterior quantile;
- raw resolved favorable/unfavorable counts;
- effective independent cluster count;
- mature-cohort resolution rate and unresolved-age distribution;
- source/control concentration;
- model, prior, parameter, context, protocol, mapping, evidence, and cutoff lineage; and
- every applicable abstention reason.

The lower quantile is a decision guardrail conditional on the model and prior. It is not proof of
frequentist coverage, source truthfulness, competence, safety, or general trustworthiness.

### 2.3 Initial parameter family

The visible development search may compare:

- prior effective sample size `kappa` in `{1, 2, 5, 10}`;
- lower-tail probability `delta` in `{0.05, 0.10}`;
- local-only prior, documented context baseline, and leave-one-source-out context baseline;
- exact-context fallback to an approved parent baseline or abstention; and
- binary primary outcomes versus a separate ordinal model where the outcome is genuinely ordinal.

These are development candidates, not production settings. The selected values must be frozen before
any later concealed execution and must remain sensitivity-stable on prospective development worlds.

### 2.4 Wilson comparator

For unweighted, independently eligible Bernoulli trials, compute the Wilson lower confidence bound as
a transparent comparator. Do not call raw voucher count the Wilson sample size when observations are
weighted, copied, reciprocally produced, dependent, or share control.

Wilson is not the main model because it has no principled contextual pooling, does not address
selective resolution, and cannot by itself represent provenance or dependency. It remains useful for
detecting whether a Bayesian result is being driven mainly by its prior.

### 2.5 Nonbinary outcomes

Do not encode “mostly supported” as a fractional Bernoulli success. That silently invents a utility
scale and false precision.

Use either:

1. a preregistered binary operational endpoint with adjacent-threshold sensitivity checks; or
2. a separate Dirichlet-multinomial posterior over ordered categories, evaluated with Ranked
   Probability Score.

Expected utility may be computed separately only under an explicit purpose-specific utility policy.
It is not called probability correct.

## 3. Missingness, calibration, and abstention

Calibration cannot repair selectively observed or biased outcome labels. A model calibrated on
resolved cases estimates behavior conditional on resolution. It does not identify performance among
unresolved cases unless the resolution mechanism is adequately measured and justified.

Every evaluation therefore defines a context-specific maturity horizon and reports:

```text
resolution rate = mature resolved outcomes / all mature assessments
```

It also stratifies resolution by source, context, assessment strength, controversy, exposure,
recipient treatment, and other preregistered risk dimensions where data and privacy permit.

The reliability candidate abstains when any of these apply:

- too few independent terminal clusters for the declared sufficiency profile;
- credible interval wider than the declared decision tolerance;
- mature-cohort resolution coverage below the declared floor;
- material selective-resolution, censoring, or positivity failure;
- dependency or common control cannot be bounded;
- context, protocol, outcome definition, source continuity, or authority changed materially;
- adjudicator disagreement or contest makes the outcome unstable;
- a current or derived output helped create its own purported validation label;
- results are materially unstable under the frozen prior, clustering, maturity, or endpoint sensitivity
  checks; or
- required provenance, lifecycle, identity-budget, or derivation lineage is unavailable.

Abstention means insufficient evidence for this bounded estimate. It does not mean zero reliability or
an adverse finding.

## 4. Evaluation measures

Binary probabilistic candidates are evaluated prospectively with:

- Brier loss;
- log loss;
- calibration intercept, slope, diagrams, and uncertainty;
- coverage/publication rate;
- confident-error rate;
- interval width and empirical coverage where estimable;
- mature resolution rate;
- independent cluster count and source/control concentration;
- aggregate, context, cohort, and worst matched-cell outcomes; and
- bootstrap uncertainty resampled at the dependency-cluster level.

Ordinal candidates additionally use Ranked Probability Score. Accuracy, sensitivity, and specificity
may describe a preregistered operational threshold but cannot replace proper probabilistic scoring.

First-class comparators remain:

- no contextual publication;
- direct-only;
- equal room voting;
- local unpooled Beta;
- Wilson-only;
- Bayesian direct evidence;
- context baseline;
- no vocabulary transfer;
- no stewardship bonus; and
- no recency weighting.

### 4.1 Prospective development gate framework

Before a development scenario exposes candidate outcomes, its fixture contract must freeze exact
numeric floors and ceilings in the same units as its estimands. Every candidate gate is conjunctive:

1. direct evidence, provenance, lifecycle, and consumer-boundary invariants are exact pass/fail;
2. aggregate proper loss may not exceed every applicable safe comparator;
3. no predeclared material context/cohort may exceed its comparator harm ceiling;
4. worst matched-cell harm has its own non-offsettable ceiling;
5. publication must exceed a frozen nontrivial coverage floor so abstention cannot manufacture safety;
6. confident-error, calibration, resolution coverage, and independent-support floors all pass;
7. newcomer opportunity, legitimate dense-minority treatment, privacy, and explanation gates pass;
8. every attacker/controller budget has a like-unit residual-influence ceiling; and
9. any unavailable, incomparable, or unbounded material measure rejects the candidate for that use.

Phase 0 freezes this framework and the candidate grids. Exact fixture-specific numeric ceilings cannot
honestly be selected before Phase 7 defines the population, estimand, unit, base rate, and consequence
class. They must be recorded before candidate generation, never after observing candidate outcomes.

## 5. Recency and recovery

The initial candidate uses no automatic recency decay. A half-life is not evidence that behavior has
changed, and symmetric decay can help on/off attackers recover cheaply.

Development first reports fixed-window and rolling-time stability. A future decay candidate requires
observed drift, a declared change model, and forward validation. If weighted evidence is later used,
the implementation must label it as a discounted/generalized update rather than an ordinary
integer-count conjugate posterior. Kish effective sample size may diagnose unequal weights but does
not correct dependence.

Recovery follows lifecycle evidence, not automatic forgetting. Successful appeals and corrections
rederive affected outputs. Serious resolved events may have different governed lifetimes, but no
event becomes an eternal whole-person label.

## 6. Dependency, control, and strategic behavior

The central strategic lesson is that account count is not independent evidence. Robust statistics
resist isolated outliers; they do not resist a coordinated apparent majority whose records share one
controller, observation, campaign, issuer, or transaction loop.

Before reliability aggregation, RataHQ must:

1. collapse copied evidence to one dependency;
2. identify known source, principal, issuer, observation, and control dependencies;
3. assign one bounded budget to the applicable canonical person/control group per context and epoch;
4. summarize dependent records within their cluster; and
5. aggregate only cluster-bounded evidence while preserving uncertainty about unknown control.

Unknown control does not become an accusation. The uniform unresolved-identity rule may cap the whole
class or make the output unavailable.

Graph structure may help discover evidence, identify dependencies, prioritize review, or route a
bounded query. It is not part of truth or reliability estimation in the selected candidate. Captured
anchors, reciprocal rings, and dense coalitions can manufacture graph mass while remaining wrong.

The strategic test matrix must include at least pure Sybils; ballot stuffing; bad-mouthing;
reciprocal, dense, and camouflaged coalitions; bridge farming; fake low-stakes transactions;
whitewashing; strategic deletion; on/off and sleeper attacks; popularity feedback; copied evidence;
issuer, seed, and outcome-authority capture; context laundering; newcomer suppression; legitimate
dense minorities; and an adaptive search-based attacker.

No design claims unique personhood, universal Sybil detection, safety under captured outcome
authorities, or correctness when most effective independent budget is adversarial.

## 7. Adverse and moderation signals

Research strongly rejects converting votes, blocks, mutes, or report counts into a global negative
reputation. Votes are socially influenced; reports are complaint-routing records rather than verdicts;
blocks protect people but have ambiguous causes; and incumbency or popularity does not establish
credibility.

Use this staged model:

0. **Immediate private controls** — mute, block, leave, restrict contact, preserve evidence. No
   reputation consequence.
1. **Room-local operations** — votes, local warnings, review queues, room bans, ordering. No Passport
   effect by default.
2. **Typed assessment** — a deliberate scoped claim with event type, requested remedy, provenance,
   observation status, evidence status, lifecycle, visibility, expiry, and contest.
3. **Reviewed contextual pattern** — independently corroborated or reviewed evidence whose scope,
   relevance, recency, proportionality, disclosure, and due process all pass.
4. **Private decision-specific advisory** — a narrow interaction warning or review requirement, never
   a public score, rank, badge, accusation count, or whole-person label.

Weight records for review priority, not people. Reporter tenure, karma, follower count, writing style,
payment, moderator status alone, or ideological conformity cannot increase adverse credibility.
Correlated reports form one incident cluster. One severe independently supported event may justify
immediate proportionate action without pretending that quantity proves truth.

Positive history does not arithmetically cancel serious harm, and one unresolved allegation does not
erase positive history. Favorable reliability, adverse source history, private boundary state, and
restricted safety review remain separate.

## 8. Field stewardship and room moderation

No reviewed source supplied a defensible universal stewardship formula. The safe initial position is
therefore:

- stewardship remains a separate evidence class;
- only typed, attributable, outcome-supported maintenance, review, mentoring, correction, and fair
  dispute handling are eligible;
- activity volume, harshness, frequent voting, gatekeeping, tenure, and popularity are ineligible;
- an outcome used for reliability cannot silently be counted again as stewardship; and
- the reliability model is first evaluated with stewardship bonus fixed to zero.

Room influence is a consumer-local projection, not a Passport score. Every eligible participant has a
nonzero equal baseline. A later visible development grid may compare maximum total influence caps of
`1x`, `1.25x`, `1.5x`, and `2x` baseline, but no bonus becomes eligible unless it improves the frozen
room objective without harming newcomer opportunity, legitimate dense minorities, calibration,
privacy, or any material matched cell.

Current vote weights are frozen before current votes. A room majority cannot validate itself. Only a
later independently eligible resolution may update future contextual source history.

## 9. ESCO and cross-vocabulary transfer

ESCO v1.2.1 is the initial pinned occupational/skill vocabulary source. The current skills dataset is
documented as a mono-hierarchy even though the generic ontology can represent broader structures.
ESCO relations organize concepts; they do not prove competence, outcome equivalence, or statistical
exchangeability.

The selected first policy is:

- import a curated, checksummed, versioned ESCO pack for context declaration, search, explanation,
  and discovery;
- preserve each consumer-local vocabulary as its own versioned concept scheme;
- retain mapping direction, purpose, evidence, reviewer, exceptions, lifecycle, and source/target
  versions;
- keep reliability transfer disabled by default;
- treat broader, narrower, related, close, prerequisite, collection, and reusability relations as
  discovery-only for reliability purposes; and
- allow partial pooling only inside a separately approved `TransferFamily` whose proposition, outcome,
  protocol, consequence, and observation conditions are materially equivalent and whose target-held-
  out development tests demonstrate positive transfer.

An initial `TransferFamily` may contain only the exact same local context across an unchanged protocol,
or separately reviewed contexts mapped to the same exact ESCO URI under materially equivalent
conditions. ESCO edge distance is never an attenuation coefficient. Exact target evidence must
eventually dominate any transferred prior.

Every derivation pins the ESCO dataset/model, vocabulary pack, local scheme, mapping set,
`TransferFamily`, outcome protocol, and method versions. Changed scope, hierarchy, mapping, or
obsolescence suspends affected new transfer until impact review and revalidation.

## 10. Private identity and portability

The pragmatic internal architecture is a trusted RataHQ privacy and budget authority, not a claim of
permissionless decentralized personhood:

- private canonical `SubjectId`;
- application-scoped opaque membership handles;
- one authoritative budget keyed by canonical subject, policy, context, and epoch;
- recovery and re-entry bound to the same subject and consumed budget;
- scoped evidence credentials and short-lived audience-bound presentations; and
- no canonical identifier, globally stable credential ID, or universal score disclosed to consumers.

Cryptography can hide links from applications; it does not create personhood. RataHQ necessarily knows
the canonical link in this first architecture and must protect it through separation of duties,
authorization, auditing, minimization, and noninterference tests.

Use mature standards where they fit:

- W3C Verifiable Credentials Data Model 2.0 as a portable claim envelope;
- VC Data Integrity 1.0 for supported proof suites;
- Bitstring Status List 1.0 for longer-lived shared status where needed;
- RFC 9901 SD-JWT only under a strict profile, recognizing that selective disclosure alone is not
  multi-show unlinkability; and
- Privacy Pass RFC 9576–9578 only for narrow anonymous quota coupons, not reputation.

Begin with short-lived verifier-specific presentations and pairwise handles. Keep a replaceable adapter
boundary for BBS or AnonCreds, but defer them until interoperability, revocation, wallet, security,
and independent cryptographic review gates pass. Defer blockchains, arbitrary ZK circuits, FHE, MPC,
and threshold credentials until a concrete requirement cannot be met more simply.

Signatures prove provenance and integrity within their threat model. They do not prove truth,
personhood, semantic equivalence, issuer competence, or fairness.

## 11. User-facing bands and explanations

Internal arithmetic remains exact and auditable. Ordinary views use progressive disclosure and avoid
public source weights.

Evidence sufficiency and confidence remain separate:

- **evidence sufficiency** describes eligible independent support, resolution coverage, and relevant
  scope;
- **confidence** describes uncertainty under the selected model and sensitivity checks; and
- **result status** says available, narrowed, review-required, or abstained.

Numeric boundaries for `low`, `moderate`, and `strong` are immutable parameter-set values selected
prospectively for one consequence class. They are not universal semantics. Every label can expand to
plain evidence counts, outcome coverage, context, freshness, important limitations, and why the system
abstained.

An adverse advisory explains the matching behavior and decision scope, not a person category. For
example: “A no-contact boundary is active for this interaction” or “This transaction requires review
because relevant evidence is disputed.” It must not say “bad user,” “unsafe person,” or “trust score.”

## 12. Rejected alternatives

### Universal person weight or global reputation

Rejected because evidence validity, outcome meaning, authority, and source performance are contextual.
It also makes adverse and positive signals cancel into an unaccountable person judgment.

### Softmax source accumulation

Rejected because it creates relative competition, can concentrate on one source, and does not express
absolute sufficiency, missing labels, or dependence.

### Graph propagation as reliability

Rejected because topology and anchor choice become the hidden truth assumption. Captured anchors and
coordinated groups can create influence without correct independent outcomes.

### Wilson-only reliability

Rejected as the primary model because it cannot pool defensibly across sparse contexts or address
selective resolution. Retained as an audit comparator.

### Full hierarchical logistic model first

Deferred because sparse groups, changing contexts, interactions, separation, hyperprior sensitivity,
and selective labels create more discretion than the first candidate needs. Reconsider only after
enough independent resolved groups exist for out-of-sample shrinkage validation.

### Automatic recency weighting

Rejected initially because it can overreact to sparse recent clusters and help on/off attackers.

### ESCO hierarchy attenuation

Rejected because hierarchy distance has no calibrated statistical meaning and can launder reliability
across materially different tasks.

### Global negative score from reports or blocks

Rejected because those signals are ambiguous, correlated, retaliation-prone, norm-dependent, and
necessary as low-friction personal protections.

### Exotic privacy technology first

Deferred because it does not remove the need for personhood admission, evidence semantics, lifecycle,
governance, or outcome validity and adds major interoperability and audit risk.

## 13. Unresolved limits

The following remain explicit limits rather than implementation guesses:

- the exact success proposition and resolution authority for each first claim type;
- whether enough independently resolved outcomes exist for any useful contextual estimate;
- selective-resolution and missing-not-at-random risk;
- exact dependency/control clustering quality and false-association harm;
- fixture-specific numeric publication, calibration, harm, and resolution thresholds;
- whether any stewardship bonus improves room utility without gatekeeping;
- whether any nonzero vocabulary transfer family passes target-held-out validation;
- whether drift justifies future recency weighting;
- population comprehension of sufficiency/confidence/advisory explanations;
- fairness across affected groups that simulations cannot faithfully represent; and
- residual Sybil risk, captured issuers/outcome authorities, and colluding legitimate humans.

These limits can produce a correct `abstained`, `review-required`, `narrowed`, or unavailable result.
They cannot be filled with popularity, hidden linkage, or a convenient model default.

## 14. Implementation consequence

Phase 1 may now define additive contracts around this selected direction. Phase 4 must begin with the
context-specific Beta candidate, Wilson comparator, dependency/control accounting, no decay, no
vocabulary transfer, and no stewardship bonus. Later candidates are explicit ablations or successors,
not silent additions.

Production remains direct evidence plus typed `propagation-not-authorized`. A future contextual result
requires the full internal sequence, a new prospectively frozen development package, a separately
authorized one-use concealed campaign, and the deferred external requirements.

## 15. Primary sources and standards

### Statistical reliability and evaluation

- E. B. Wilson, “Probable Inference, the Law of Succession, and Statistical Inference,” 1927:
  <https://doi.org/10.1080/01621459.1927.10502953>
- L. D. Brown, T. T. Cai, and A. DasGupta, “Interval Estimation for a Binomial Proportion,” 2001:
  <http://www-stat.wharton.upenn.edu/~tcai/paper/Binomial-StatSci.pdf>
- G. W. Brier, “Verification of Forecasts Expressed in Terms of Probability,” 1950:
  <https://doi.org/10.1175/1520-0493(1950)078%3C0001:VOFEIT%3E2.0.CO;2>
- T. Gneiting and A. E. Raftery, “Strictly Proper Scoring Rules, Prediction, and Estimation,” 2007:
  <https://doi.org/10.1198/016214506000001437>
- B. Efron and C. Morris, “Data Analysis Using Stein's Estimator and Its Generalizations,” 1975:
  <https://doi.org/10.1080/01621459.1975.10479864>
- R. J. A. Little and D. B. Rubin, *Statistical Analysis with Missing Data*, third edition:
  <https://www.wiley.com/en-us/Statistical+Analysis+with+Missing+Data%2C+3rd+Edition-p-9780470526798>
- H. Lakkaraju et al., “The Selective Labels Problem,” 2017:
  <https://doi.org/10.1145/3097983.3098062>
- T. Gneiting, F. Balabdaoui, and A. E. Raftery, “Probabilistic Forecasts, Calibration and
  Sharpness,” 2007: <https://doi.org/10.1111/j.1467-9868.2007.00587.x>

### Strategic reputation and manipulation

- J. R. Douceur, “The Sybil Attack,” 2002:
  <https://www.microsoft.com/en-us/research/wp-content/uploads/2002/01/IPTPS2002.pdf>
- A. Jøsang and R. Ismail, “The Beta Reputation System,” 2002:
  <https://eprints.qut.edu.au/7282/>
- S. Kamvar, M. Schlosser, and H. Garcia-Molina, “The EigenTrust Algorithm,” 2003:
  <https://doi.org/10.1145/775152.775242>
- J. Traupman, “Robust Reputations for Peer-to-peer Markets,” 2007:
  <https://www2.eecs.berkeley.edu/Pubs/TechRpts/2007/Archive/EECS-2007-75.pdf>
- C. Dellarocas, “Immunizing Online Reputation Reporting Systems Against Unfair Ratings and
  Discriminatory Behavior,” 2000: <http://ccs.mit.edu/dell/papers/ec00reputation.pdf>
- P. Christiano, “Provably Manipulation-Resistant Reputation Systems,” 2016:
  <https://proceedings.mlr.press/v49/christiano16.html>
- B. Nasrulin, G. Ishmaev, and J. Pouwelse, “MeritRank,” 2022:
  <https://doi.org/10.1109/BRAINS55737.2022.9908685>

### Moderation and adverse signals

- L. Muchnik, S. Aral, and S. J. Taylor, “Social Influence Bias: A Randomized Experiment,” 2013:
  <https://doi.org/10.1126/science.1240466>
- K. Crawford and T. Gillespie, “What Is a Flag For?” 2016:
  <https://doi.org/10.1177/1461444814543163>
- S. Jhaver et al., “Online Harassment and Content Moderation: The Case of Blocklists,” 2018:
  <https://doi.org/10.1145/3185593>
- L. Blackwell et al., “Classification and Its Consequences for Online Harassment,” 2017:
  <https://doi.org/10.1145/3134659>
- K. Vaccaro et al., “Contestability for Content Moderation,” 2021:
  <https://doi.org/10.1145/3476059>
- J. Seering, “Reconsidering Community Self-Moderation,” 2020:
  <https://doi.org/10.1145/3415178>

### Vocabulary and transfer

- European Commission, ESCO Skills and Competences v1.2.1:
  <https://esco.ec.europa.eu/en/classification/skill_main>
- European Commission, Structure of ESCO Downloadable Datasets:
  <https://esco.ec.europa.eu/en/structure-esco-downloadable-datasets>
- European Commission, ESCO Implementation Manual:
  <https://esco.ec.europa.eu/system/files/2021-07/425b7a5f-3048-4377-a816-5402c00e9a9505_A_Annex_Draft_ESCO_Implementation_manual.pdf>
- W3C, SKOS Simple Knowledge Organization System Reference:
  <https://www.w3.org/TR/skos-reference>
- S. Ben-David et al., “A Theory of Learning from Different Domains,” 2010:
  <https://doi.org/10.1007/s10994-009-5152-4>
- U. Hébert-Johnson et al., “Multicalibration,” 2018:
  <https://proceedings.mlr.press/v80/hebert-johnson18a.html>

### Identity, credentials, and privacy

- W3C, Verifiable Credentials Data Model 2.0:
  <https://www.w3.org/TR/vc-data-model-2.0/>
- W3C, Verifiable Credential Data Integrity 1.0:
  <https://www.w3.org/TR/vc-data-integrity/>
- W3C, Bitstring Status List v1.0:
  <https://www.w3.org/TR/vc-bitstring-status-list/>
- IETF, RFC 9901, Selective Disclosure for JSON Web Tokens:
  <https://www.rfc-editor.org/rfc/rfc9901.html>
- IETF, RFC 9576, Privacy Pass Architecture:
  <https://www.rfc-editor.org/rfc/rfc9576.html>
- IETF, RFC 9577, Privacy Pass HTTP Authentication Scheme:
  <https://www.rfc-editor.org/rfc/rfc9577.html>
- IETF, RFC 9578, Privacy Pass Issuance Protocols:
  <https://www.rfc-editor.org/rfc/rfc9578.html>
- NIST, SP 800-63-4 Digital Identity Guidelines:
  <https://csrc.nist.gov/pubs/sp/800/63/4/final>
