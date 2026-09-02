# Contextual Passport v2 implementation plan

Status: Phase 0 research decision recorded; Phase 1 contract implementation complete; Phase 2
evidence objects and lifecycle implementation complete; Phase 3 persistence and authorization
implementation complete; Phase 4 reliability and stewardship derivation complete and gated; Phase 5
room-moderation projection complete and gated; Phase 6 remains unauthorized.

Date frozen for reread: 2026-09-01.

This file is the durable implementation brief for the next internal Passport candidate. It records
the shared product model, ownership boundaries, safety invariants, research questions, implementation
sequence, and completion gates agreed before source changes begin. It does not authorize a concealed
evaluation, external pilot, person-facing contextual output, production activation, or relaxation of
the current `propagation-not-authorized` result.

## 1. Why v2 exists

The prior contextual candidate preserved direct evidence and correctly abstained in production, but
its replacement concealed synthetic evaluation failed three frozen conjunctive requirements:

- publication coverage was 24/365 against a 28/371 floor;
- aggregate Brier harm was `255399/94514560` against a required zero ceiling; and
- worst matched-cell Brier harm was `65/2048` against a `1/40` ceiling.

That candidate is terminally rejected. These measurements may establish rejection, but they may not
become tuning data and the campaign may not be rerun. V2 must be a materially different candidate
supported by independent development reasoning and new development simulations.

The new hypothesis is that socially useful Passport orientation requires context-specific source
reliability, meaningful resolved outcomes, bounded field stewardship, vocabulary-scoped evidence,
portable-but-private evidence semantics, and conservative independent-source aggregation. It must not
assign one universal weight, trust score, safety score, competence score, or moral status to a person.

## 2. Product result

V2 may help an authorized recipient answer three distinct questions:

1. **Collaboration orientation:** Is there enough relevant evidence to consider collaborating with
   this person for this declared activity?
2. **Capability evidence:** What resolved, relevant evidence supports or limits a bounded capability
   claim in this declared vocabulary context?
3. **Interaction caution:** Is there scoped, authorized material that requires caution, narrower use,
   review, or abstention for this interaction context?

These outputs may use some of the same source records, but they have separate eligibility rules,
methods, confidence, evidence sufficiency, lifecycle, explanations, and abstention. They must never be
averaged into one value or substituted for one another. Capability does not establish collaboration
suitability; collaboration suitability does not establish safety; caution does not establish whole-
person untrustworthiness.

The production direct-evidence channel remains authoritative and unchanged. V2 begins as an internal
candidate and shadow computation only. Existing consumers continue to receive direct evidence plus
typed contextual abstention until a separately governed release exists.

## 3. Canonical language

Use these terms consistently in code, schemas, tests, documentation, and user explanations.

- **Unified Evidence Ledger:** The accountable logical history of distinct evidence objects and their
  provenance, scope, authority, visibility, portability, lifecycle, contest, and resolution. It is
  not a person score or authoritative strength balance.
- **Canonical Person Continuity:** Internal continuity that permits one human influence budget across
  controlled application identities. It does not authorize disclosure of cross-platform identity
  links.
- **Application Membership Handle:** The application-scoped person reference visible to a consumer.
  It does not reveal the canonical person identifier.
- **Context Descriptor:** A versioned vocabulary concept, purpose, and permitted semantic routes used
  to scope an event, assessment, outcome, reliability history, or Passport view.
- **Room Context Declaration:** A consumer-signed declaration containing one primary Context
  Descriptor and a bounded number of justified secondary descriptors.
- **Typed Interaction Event:** A consumer-submitted semantic event such as an accepted contribution,
  completed commitment, review, or moderation assessment. Message count and time online are not
  meaningful interaction events.
- **Assessment:** A source's explicit, typed, scoped judgment. Observation, inferred capability, and
  willingness to collaborate are different assessment meanings.
- **Outcome:** Evidence about what occurred after or independently of an assessment. An outcome does
  not resolve its own authority, independence, observation quality, or attribution.
- **Resolution:** An accountable determination of how an outcome bears on an assessment, including
  authority, independence, confounding, contest, and appeal state.
- **Boundary Action:** A private personal action such as block, mute, allow, or deny. It immediately
  affects the actor's own experience but is not a portable finding about the target.
- **Safety Report:** A separately submitted, reasoned, scoped cautionary claim. It is not equivalent to
  a Boundary Action or a resolved-unfavorable finding.
- **Portable Evidence:** An explicitly portable, scoped record such as a signed qualification,
  verified contribution, resolved outcome, portable vouch, or demonstrated stewardship record.
- **Field Stewardship:** Outcome-supported constructive care for a field, including maintenance,
  careful review, mentoring, correction, fair dispute handling, and self-correction. Activity volume,
  harshness, gatekeeping, and frequent downvotes are not stewardship.
- **Contextual Source Reliability:** A conservative history keyed by source, claim type, vocabulary
  context, outcome type, and represented time. It replaces the idea of a person's total weight.
- **Reliability Snapshot:** A reproducible derived view of eligible resolved history under an exact
  method, parameter set, vocabulary pack, mapping set, and calculation epoch. It is not authoritative
  ledger state.
- **Room Moderation Projection:** A consumer-facing bounded projection for room-local ordering or
  review. It is separate from a Passport view.
- **Contextual Passport View:** A fresh, purpose-, recipient-, and context-scoped derivation over only
  authorized evidence. It is not a universal dossier.
- **Visibility Scope:** Who may inspect a record or explanation detail.
- **Portability Class:** Whether a record is application-local, portable Passport evidence, personal,
  or restricted safety material.

Use **allow list** and **deny list**, not white list and black list.

## 4. RataHQ and consumer boundary

### 4.1 Consumer platform owns

- rooms, listing/discoverability, membership, user interface, and progressive disclosure;
- raw messages, raw artifacts, reactions, local content ordering, and local moderation state;
- visible notice that a classified room emits Passport-relevant typed events;
- which supported event types and approved product capabilities it enables;
- its versioned `RoomModerationPolicy` within RataHQ-declared bounds;
- protected content storage and access when raw material remains outside RataHQ; and
- accountable outcome resolution only for facts within its declared authority.

### 4.2 RataHQ owns

- canonical semantic types and validation rules for submitted events;
- evidence, authority, provenance, identity/control, deduplication, and lifecycle admission;
- vocabulary packs, governed mappings, and semantic-routing eligibility;
- visibility and portability enforcement after ingestion;
- contextual reliability, stewardship, independence, and control-group derivation;
- approved Passport methods, parameter profiles, publication rules, and abstention;
- contextual Passport result contracts and safe explanation views;
- dispute, correction, withdrawal, revocation, expiry, and rederivation behavior; and
- release lineage, monitoring, rollback, replay, and audit evidence.

### 4.3 Boundary invariants

- A consumer chooses which known events to support; it cannot redefine their meaning.
- A custom consumer event initially remains ledger evidence only. It affects a derivation only after a
  governed mapping to a RataHQ semantic type.
- A consumer cannot rename `message-liked` as `competence-confirmed`.
- Raw conversation content is not required for ordinary derivation. A typed event may carry a
  protected reference or digest when authorized inspection is necessary.
- A consumer may select among approved Passport profiles but cannot override Passport mathematics,
  independence rules, adverse-evidence treatment, or publication thresholds.
- A consumer may choose compact, standard, or detailed views only within the fields and visibility
  authorized by RataHQ. It cannot request hidden internal weights or combine the three Passport
  outputs into one score.
- Listed and unlisted rooms follow the same evidence-integrity rules. Listing controls discovery, not
  mathematical validity or accountability.

## 5. Context and vocabulary model

ESCO is the first occupational vocabulary pack, not a universal ontology. The initial ESCO pack must
pin its exact upstream version, identifiers, included concepts and relations, curation rationale,
steward, migration policy, and prohibited inferences. The implementation should curate a useful
subset and support governed expansion rather than requiring every ESCO concept in the first product
surface.

Every room declares:

- exactly one primary context;
- a bounded number of secondary contexts;
- a reason for each secondary context;
- vocabulary and pack versions;
- declared purposes and supported event types;
- visibility and portability defaults;
- notice version and effective period; and
- accountable consumer/application identity.

The exact maximum number of secondary contexts is a governed parameter. Adding many contexts to
manufacture broad strength must fail closed.

Contexts outside ESCO use governed vocabulary packs or consumer-local concepts with stable IDs,
owners, versions, definitions, expiry/deprecation, and allowed purposes. A local concept remains local
until an accountable mapping is approved. Automated similarity may propose a mapping but cannot
authorize it. `related`, `partial-overlap`, and `prerequisite` relations support discovery only; they
do not transfer source reliability or competence conclusions.

## 6. Evidence and event model

The following objects remain distinct even when one user action creates several of them:

1. **Interaction event** — what the application says occurred.
2. **Assessment** — what a source judged or predicted.
3. **Outcome** — what was later or independently observed.
4. **Resolution** — how an authorized process connects outcome to assessment.
5. **Boundary action** — a personal preference or protection action.
6. **Safety report** — a reasoned cautionary claim requiring its own lifecycle.
7. **Portable credential or claim** — an explicitly portable signed assertion.

Each authoritative record needs, as applicable:

- stable event/object ID and schema version;
- source application, tenant, membership handle, and accountable actor;
- internal subject/control references without unnecessary external linkage disclosure;
- context descriptors and exact vocabulary/mapping versions;
- semantic event or claim type;
- occurrence and represented time, ingestion time, and calculation eligibility epoch;
- provenance, evidence references/digests, and observation opportunity;
- authority scope, purpose, conflicts, and independence dependencies;
- visibility scope and portability class;
- signature, key epoch, idempotency identity, and canonical content digest;
- lifecycle status, predecessor/successor, correction, withdrawal, revocation, and expiry;
- dispute, appeal, interim treatment, and terminal resolution; and
- data-retention or erasure disposition.

Duplicate delivery never creates duplicate influence. Several copied events sharing one upstream fact
remain one dependency for independence analysis.

### 6.1 Vouch meanings

A vouch must declare one meaning rather than becoming a generic positive edge:

- **direct observation:** “I personally observed this bounded behavior or outcome”;
- **bounded capability assessment:** “I assess this capability in this context”;
- **collaboration willingness:** “I would consider collaborating under these conditions”; or
- another separately registered claim type.

The meanings may have different outcome definitions, reliability histories, portability, and
publication rules. They never become interchangeable votes.

### 6.2 Meaningful contribution

Field contribution may be reflected only through typed, attributable events with meaningful outcomes,
for example an accepted contribution, completed commitment, confirmed useful answer, review later
matched to an outcome, correction, maintained artifact, mentoring result, or fairly resolved dispute.

Message volume, reaction volume, time online, popularity, exposure created by Passport, and raw
transaction count do not establish contribution, competence, reliability, or stewardship.

## 7. Positive, adverse, and personal signals

### 7.1 Ordinary votes

A plain upvote or downvote may affect room-local ordering under the consumer's policy. It does not
affect Passport reliability or the target's Passport unless the actor deliberately creates a typed
assessment with an eligible meaning.

Useful typed adverse reasons may include technically incorrect, off-topic, unsafe advice, poor
explanation, spam, or conduct concern. These remain distinct because their outcomes and authorities
differ.

### 7.2 Blocks, mutes, and reports

- A block, mute, allow, or deny action is personal and immediately affects only the actor's own
  experience.
- A block does not silently become a report.
- A reasoned report is a separate cautionary claim with provenance, context, visibility, contest, and
  expiry.
- Independent corroboration may strengthen the basis for protected review but does not expand the
  report's context or authority.
- A confirmed, accountable, appealable resolution may become scoped restricted or portable evidence
  only under its declared policy.
- A rejected resolution creates no negative effect on the subject. Whether and how it updates source
  calibration must account for ambiguity, good-faith reporting, observation conditions, and
  retaliation risk.
- Unresolved concern may narrow, withhold, require review, or cause typed abstention. It is not a
  negative person score.

Passport-level adverse treatment requires stronger support than favorable orientation because its
harm profile differs. Missing evidence is never adverse evidence. Favorable and adverse source
reliability histories remain separate.

## 8. Portability, privacy, and identity

### 8.1 Portability classes

1. **Portable Passport evidence:** Signed qualifications, verified contributions, resolved outcomes,
   explicit portable vouches, and demonstrated stewardship may cross applications when context,
   purpose, visibility, authority, and provenance permit.
2. **Application-local evidence:** Ordinary messages, reactions, local votes, room ordering, and
   informal activity remain application-local unless converted through an explicit governed claim.
3. **Personal evidence:** Boundary actions remain available to the actor's own authorized experience.
4. **Restricted safety evidence:** Reports, suspected coordinated abuse, unresolved allegations, and
   enforcement material use a protected process. They may trigger review, narrower use, or abstention
   without becoming a public accusation or hidden universal penalty.

### 8.2 Unified ledger without a universal dossier

The evidence history is logically unified around canonical continuity, while access remains scoped per
record, purpose, recipient, application, and context. A consumer normally sees an application-scoped
membership handle, not the canonical person ID or cross-platform linkage.

A contextual query authenticates the consumer and named recipient, declares its purpose and context,
selects only eligible records, enforces visibility, derives a fresh view, and returns only authorized
explanation detail. A private-context result may say “support from three independent private-context
sources” without revealing room, content, or participants.

RataHQ may enforce one human/control influence budget without disclosing why two application accounts
share a budget. Unknown, contested, or insufficient identity/control evidence fails closed; it never
becomes suspicion or adverse evidence.

## 9. Source reliability and stewardship model

### 9.1 Reliability key

There is no total person weight. Reliability is keyed by at least:

```text
source person continuity
+ assessment/claim type
+ favorable or adverse direction where applicable
+ vocabulary context and approved mapping path
+ outcome type
+ represented time/calculation epoch
```

Reliability uses only eligible terminal resolutions available before the calculation cutoff. A new
assessment cannot alter the weight applied to itself.

### 9.2 Initial statistical direction

Phase 0 selected a conservative context-specific Beta posterior as the first development candidate.
It combines, without silently collapsing:

- raw eligible resolved counts;
- effective independent counts after dependency/control clustering;
- a Wilson conservative lower bound for suitable equivalent binary directional trials;
- a small capped context-baseline prior and exact-context posterior;
- calibration relative to a neutral or simple declared baseline;
- rolling-time stability and material context change, with recency weighting initially disabled;
- observation opportunity and outcome-resolution quality;
- source/control concentration; and
- uncertainty sufficient to force abstention.

The initial prior-strength grid is `kappa ∈ {1, 2, 5, 10}` and the lower-tail grid is
`delta ∈ {0.05, 0.10}`. Wilson is a transparent small-sample audit comparator, not the complete
aggregation algorithm. Raw voucher count is not a valid Wilson sample size when vouchers are
weighted, correlated, reciprocally produced, or share control. Ordinal assessment bands use a
separate ordinal model rather than fractional Bernoulli updates. Full hierarchical logistic models,
weighted recency, and other candidates require a successor research and validation decision.

Softmax is not the default strength accumulator. It produces relative competition and can overfocus on
one source without expressing absolute evidence sufficiency. It may be evaluated only for a narrowly
defined selection role against simpler alternatives.

### 9.3 Vocabulary transfer

Reliability transfer begins disabled. ESCO hierarchy and cross-vocabulary relations support context
declaration, search, explanation, and discovery; they do not supply a prior by themselves. Partial
pooling is eligible only inside a separately approved `TransferFamily` whose proposition, outcome,
protocol, consequence, and observation conditions are materially equivalent and whose target-held-out
development tests demonstrate positive transfer. Exact-context evidence dominates. No reliability
transfers through broader, narrower, related, partial-overlap, prerequisite, incompatible, unknown,
expired, or unapproved routes merely because the route exists. Transfer-family membership, amount,
direct-evidence dominance, and lifecycle are versioned parameters and must pass cross-domain
laundering tests.

### 9.4 Field stewardship

Stewardship is separate from assessment reliability. It may produce a bounded room-moderation bonus
when supported by meaningful, resolved constructive contributions. Love of a field or protective
motivation is not inferred from harshness, voting frequency, activity volume, popularity, incumbent
status, or exclusion of newcomers.

Simulations must test that stewardship does not become gatekeeping, ideological conformity,
incumbent capture, or a second path that double-counts the same outcomes already used for reliability.

### 9.5 Time and recovery

Historical records remain intact. The initial candidate uses no automatic decay because a half-life
is not evidence of change and symmetric decay can help on/off attackers. Development reports
rolling-time stability and fixed-window sensitivity first. A successor may reduce current influence
only after observed drift, a declared change model, and forward validation under an exact parameter
set. Decay never rewrites history. Recent evidence is not automatically stronger when observation
quality is worse. Corrections and successful appeals trigger deterministic rederivation. People can
recover after errors; serious resolved findings may have longer governed lifetimes but never become
eternal whole-person labels.

## 10. Room moderation projection

Every eligible participant begins with a nonzero baseline vote. No history means uncertainty, not
silencing. Relevant prior reliability and stewardship may add a moderate bounded bonus. The initial
development family should include a transparent capped form such as:

```text
room influence = baseline + bounded reliability bonus + bounded stewardship bonus
```

This expression states structure only; it does not freeze arithmetic or values. Initial development
should test a maximum individual multiplier no greater than a small multiple of baseline, including a
candidate cap near 2×, against equal voting and stricter caps. Exact values require prospective
development selection.

All current-vote weights are frozen from prior eligible epochs. Current votes cannot validate their
own weight. One canonical person/control group shares one influence budget. Reciprocal, dense, and
common-dependency groups are capped as groups rather than counted as independent people.

Room moderation and long-term learning are separate stages:

1. the room uses prior snapshots and its bounded policy for an immediate local decision; and
2. only a later eligible independent outcome/resolution can update future source history.

The room decision, majority vote, popularity, engagement, recipient satisfaction, and Passport-driven
exposure cannot validate the model that influenced them.

## 11. Contextual Passport views

Each of the three result families reports separately:

- context and declared purpose;
- result status: available, narrowed, review-required, or abstained;
- orientation where semantically valid: positive, mixed, or caution;
- evidence sufficiency: low, moderate, or strong;
- confidence: low, moderate, or high;
- bounded independent-source/group count;
- relevant resolved-history count and freshness band;
- direct versus portable versus recipient-local evidence roles;
- limitations, missing dimensions, disputes, and abstention reasons;
- exact input-manifest, method, parameter, vocabulary, and mapping lineage; and
- authorized explanation/provenance detail.

Public numeric source weights and person leaderboards are forbidden. Internal exact values remain
available for authorized audit and deterministic replay. A subject may inspect authorized history,
corrections, uncertainty, and contest routes without gaining access to protected reporter details.

Compact, standard, and detailed projections are safe RataHQ-owned schemas. Progressive disclosure is
consumer-owned only within those schemas.

## 12. Tunable parameters and release discipline

### 12.1 Consumer-owned `RoomModerationPolicy`

Within declared safe bounds, a consumer may configure:

- supported event and typed-vote categories;
- local ordering/collapse thresholds;
- review-queue thresholds;
- presentation and progressive-disclosure choices; and
- room-specific moderation workflow.

These settings cannot change Passport evidence meaning, reliability, portability, or person-facing
publication.

### 12.2 RataHQ-owned `PassportDerivationParameterSet`

Versioned parameters include at least:

- prior family and strength;
- Wilson confidence level and minimum eligible/effective samples;
- calibration rule and uncertainty/publication requirements;
- recency/decay behavior, initially disabled;
- exact-context and approved transfer-family strength, with transfer initially disabled;
- individual, dependency, reciprocal-group, principal, and control-group caps;
- reliability and stewardship bonus ceilings;
- favorable and adverse support requirements;
- context count and mapping-hop limits;
- evidence-sufficiency and abstention thresholds; and
- monitoring, drift, shutdown, and rollback limits.

No runtime request, user, consumer, fixture, environment variable, or local operator override may
mutate these values. Parameter sets are immutable, complete, signed/digested, activated only at a run
boundary, carried in every result lineage, and changed by successor release. Emergency action may
narrow or disable output, never silently broaden it.

Development parameters may be explored on visible development simulations. Frozen evaluation
parameters cannot change after preregistration. Production parameters require an exact passing
technical package plus separate current external authorization. A consumed held-out result never
becomes tuning data.

## 13. Anti-circularity invariants

Every implementation and test must preserve all of these:

1. Strength for epoch `t` uses only eligible resolutions terminal before the epoch cutoff.
2. An assessment, vote, or report cannot improve the weight applied to itself.
3. Passport output, rank, exposure, recommendation count, engagement, or recipient satisfaction is
   never a validation outcome for the method that influenced it.
4. Propagated or inferred values never re-enter the Evidence Ledger as direct truth.
5. A room majority cannot independently resolve the correctness of that same majority.
6. Outcome authority, observation quality, treatment, confounding, censoring, coercion, retaliation,
   and dispute remain explicit.
7. One upstream observation copied through many events remains one dependency.
8. One human/common-control group cannot multiply influence through accounts, applications, exit,
   re-entry, deletion, or reciprocal rings.
9. Positive and adverse material never cancel into a deceptively neutral scalar.
10. Missing, private, inaccessible, erased, unknown, or disputed evidence never becomes adverse
    evidence.
11. Context transfer follows only exact approved versioned routes with bounded influence.
12. A cached snapshot must reproduce exactly from its declared inputs or be refused.

## 14. Persistence design

Extend the existing evidence/lifecycle authority rather than introducing a rival person-balance store.
The authoritative layer persists distinct immutable records plus explicit lifecycle transitions. It
does not persist “current trust” as authority.

Corrections, withdrawals, disputes, resolutions, expiry, revocation, and erasure are new records or
state transitions with exact predecessor/successor lineage; they do not edit history in place.
Sensitive payload may be deleted or cryptographically erased under policy while a minimal,
nonreconstructing tombstone preserves identity, lifecycle, and invalidation safety.

Derived reliability and Passport snapshots may be materialized for performance only when keyed by:

- exact eligible-evidence snapshot digest;
- method release;
- parameter-set digest;
- vocabulary-pack and mapping-set digests;
- calculation epoch and mode;
- authority/control snapshot; and
- code/build identity where required.

Stale, foreign, partially rebuilt, dependency-incomplete, or digest-mismatched snapshots are
unavailable. Rebuild and incremental paths must be byte-equivalent.

## 15. API evolution

Do not replace or silently widen the current production-consumer-v1 contract. Add internal/versioned
contracts for:

- vocabulary/context registration and lookup;
- room-context declarations and notice receipt;
- signed typed-event ingestion;
- assessment, outcome, resolution, and lifecycle submission;
- portability/visibility declarations;
- dispute, correction, withdrawal, and appeal transitions;
- room-moderation projections; and
- the three separate contextual Passport views.

Every consequential request retains authenticated tenant/application ownership, subject/application
handles, purpose, idempotency, bounded schema, and non-enumeration. Consumers explicitly adopt v2
capabilities. Unknown fields/events, invalid contexts, unauthorized resolutions, forbidden overrides,
or undisclosable material fail closed and never lower a Passport.

## 16. Research required before freezing equations

Complete and record an evidence-backed comparison of:

1. beta-binomial, hierarchical logistic, and other suitable calibrated Bayesian source models;
2. Wilson interval behavior under small independent samples and the limits of weighted/effective
   sample adaptations;
3. probabilistic-band calibration, Brier/log scoring, directional accuracy, sensitivity/specificity,
   and favorable/adverse asymmetry;
4. hierarchical shrinkage and ESCO parent/child transfer without domain laundering;
5. recency/decay models under genuine skill change, inactivity, and sparse outcomes;
6. dependency clustering and conservative effective source count under unknown common control;
7. bounded stewardship measures that do not double-count reliability or reward gatekeeping;
8. retaliation-, discrimination-, and mass-report-resistant adverse-signal rules;
9. privacy-preserving cross-application derivation and restricted safety review; and
10. comprehensible confidence/evidence-sufficiency bands for ordinary users.

Research produces candidate families and preregistered development criteria, not post-result numeric
choices. Prefer the simplest model that is calibrated, reproducible, explainable, and resistant to the
declared attacks. Equal voting, direct-only, Wilson-only, Bayesian-direct, no transfer, no stewardship,
and no contextual publication remain first-class comparators.

## 17. Simulation and falsification program

Development simulations must include honest and adversarial matched populations across at least:

- sparse communities, newcomers, quiet experts, and low-activity legitimate contributors;
- dense legitimate communities and captured or reciprocal coalitions;
- Sybils, shared control, hidden common control, and cross-platform whitewashing;
- accurate experts, confidently wrong incumbents, protectiveness, gatekeeping, and ideological capture;
- popularity feedback, Passport-created exposure, strategic deletion, and on/off behavior;
- positive contribution, low-quality contribution, correction, mentoring, and stewardship;
- blocks without reports, good-faith reports, malicious mass reports, retaliation, moderator capture,
  appeals, and overturned findings;
- exact versus parent/child versus related/incompatible vocabulary mappings;
- listed, unlisted, private, portable, restricted, withdrawn, erased, expired, and disputed evidence;
- one human across applications without cross-platform identity disclosure; and
- compound attacks combining control, vocabulary laundering, adverse claims, and exposure feedback.

Every scenario needs matched outcomes, thresholds, aggregate/cohort/context measures, coverage floors,
worst-cell harm ceilings, privacy checks, explanation checks, and independent review status. Passing
averages cannot offset material cohort/context harm. No-propagation and direct-only may win.

Development selection must use development worlds only. A new materially different candidate then
requires a new implementation freeze, concealed campaign, exact preregistration, preflight proving no
outcome access, explicit one-use approval, immutable interpretation, replay refusal, and seed
destruction. A synthetic pass establishes technical advancement only.

## 18. Additive implementation sequence

The implementation proceeds in this order. A later phase cannot begin until the earlier phase's gates
are executable and passing.

### Phase 0 — Freeze and research

- [x] Reread and explicitly confirm this brief.
- [x] Reconcile terminology with existing trust, evidence, identity, ontology, and operations cards.
- [x] Complete the statistical and adverse-signal research in Section 16.
- [x] Record selected candidate families, rejected alternatives, and unresolved limits in
      `CONTEXTUAL-PASSPORT-V2-PHASE-0-RESEARCH.md`.
- [x] Freeze development-only measures, candidate grids, and the conjunctive threshold framework.
      Each fixture must freeze its exact like-unit numeric floors and ceilings after defining its
      population and estimand but before generating candidate outcomes.

### Phase 1 — Context and contract foundation

- [x] Add versioned Context Descriptor and vocabulary-pack contracts.
- [x] Add Room Context Declaration with notice, primary/secondary bounds, and visibility defaults.
- [x] Add governed local vocabulary and mapping contracts.
- [x] Prove invalid, expired, incompatible, excessive, and laundering mappings fail closed.

### Phase 2 — Evidence objects and lifecycle

- [x] Add signed Typed Interaction Event, Assessment, Outcome, Resolution, Boundary Action, Safety
      Report, and Portable Claim contracts.
- [x] Add idempotency, digest, authority, context, dependency, visibility, portability, and lifecycle.
- [x] Add correction, withdrawal, dispute, appeal, resolution, expiry, revocation, erasure, and
      re-entry behavior.
- [x] Prove duplicate/copy delivery and shared dependencies cannot multiply influence.

### Phase 3 — Persistence and authorization

- [x] Persist v2 evidence through the existing authoritative evidence/lifecycle boundary.
- [x] Keep raw consumer content external by default and enforce protected-reference access.
- [x] Enforce application handles, canonical continuity, shared control budgets, and nondisclosure.
- [x] Prove rebuild, replay, rollback, stale snapshot, and erasure/tombstone behavior.
- [x] Phase 3 gate `G123` executable and passing; signed off by the repository owner on 2026-09-02.

### Phase 4 — Reliability and stewardship derivation

- [x] Implement the selected conservative reliability candidate families with exact/reproducible
      arithmetic where practical.
- [x] Implement favorable/adverse separation, uncertainty, minimum support, calibration, recency,
      default-disabled transfer/decay successors, independence, and group caps.
- [x] Implement separately bounded field stewardship without double counting.
- [x] Materialize only reproducible Reliability Snapshots with complete lineage.

### Phase 5 — Room moderation projection

- [x] Implement nonzero newcomer baseline and capped prior reliability/stewardship bonuses.
- [x] Keep consumer room policy separate from Passport parameters.
- [x] Freeze current weights before current votes and require later independent outcomes for learning.
- [x] Prove no person, reciprocal set, principal, or control group can dominate beyond its budget.

### Phase 6 — Contextual Passport views

- [ ] Implement collaboration, capability, and interaction-caution views separately.
- [ ] Implement compact, standard, and detailed safe projections.
- [ ] Enforce evidence sufficiency, confidence, limitations, privacy, dispute, and abstention.
- [ ] Preserve current direct evidence byte-for-byte and production contextual abstention.

### Phase 7 — Development simulation and candidate selection

- [ ] Execute the complete Section 17 matrix against all first-class comparators.
- [ ] Select only from prospectively frozen development criteria.
- [ ] Reject models that are unsafe, useless, poorly calibrated, incomprehensible, or privacy-invasive.
- [ ] Obtain separate adversarial review of implementation and evidence.

### Phase 8 — New concealed synthetic evaluation

- [ ] Freeze a materially different candidate and all evaluation lineage.
- [ ] Create a new concealed campaign without using prior held-out outcomes as tuning data.
- [ ] Preregister exact conjunctive pass/fail criteria and terminal rejection disposition.
- [ ] Require fresh explicit approval for exactly one execution.
- [ ] Interpret once, refuse replay, destroy the concealed seed, and publish complete evidence.

### Phase 9 — Deferred external phase

- [ ] Do not begin for a failed synthetic candidate.
- [ ] Treat a synthetic pass as technical advancement only.
- [ ] Require representative populations, independent outcomes, affected-party participation,
      comprehension testing, privacy/security/accessibility review, governance, and separate current
      production authorization before any person-facing release.

## 19. Completion gates

Internal v2 implementation is complete only when:

- direct evidence remains unchanged and independently usable;
- all new semantic objects have one owner, exact lifecycle, visibility, portability, and contest path;
- every derived value has complete input/method/parameter/vocabulary/control lineage;
- the consumer boundary is enforced by schemas and tests rather than convention;
- unknown events and mappings cannot influence Passport;
- no current action changes its own weight;
- no raw activity or popularity metric becomes contribution, reliability, or stewardship;
- newcomers retain nonzero participation while incumbents and groups remain capped;
- adverse signals remain scoped, contestable, privacy-preserving, and nonnumeric;
- cross-application continuity prevents budget multiplication without exposing identity links;
- cached and rebuilt results are deterministic and fail closed on missing lineage;
- all named gameplay and compound scenarios have executable matched outcomes and prospective ceilings;
- full repository-native tests, strict lint, schema checks, mutation checks, deterministic replay, and
  public-contract compatibility pass; and
- production still returns direct evidence plus typed `propagation-not-authorized` unless every later
  release requirement independently succeeds.

## 20. Explicit non-goals

V2 does not create:

- a universal trustworthiness, goodness, badness, safety, competence, reliability, or person-worth
  score;
- a public source-weight leaderboard;
- hidden person ranking, directory search, reverse search, bulk export, or essential-opportunity
  shortlist;
- automatic guilt from blocks, reports, anomalies, missing evidence, or identity uncertainty;
- strength from message count, reactions, engagement, popularity, or Passport-created exposure;
- automatic semantic mapping from room text or a language model;
- silent live tuning, per-person secret thresholds, or self-validating online learning;
- disclosure of canonical cross-platform identity links to consumers;
- a replacement for direct evidence, bounded substantive assessment, due process, or human judgment;
  or
- production authority from simulation, internal review, or a technical package alone.

## 21. Current handoff state

The design interview and Phase 0 research/reconciliation are complete. The selected first candidate is
a context-specific conservative Beta posterior with a Wilson comparator, explicit missingness and
dependency controls, no graph propagation, no automatic decay, no vocabulary transfer, and no
stewardship bonus. Adverse signals remain staged and nonnumeric. The Phase 1 additive contract
foundation now exists in `engine/ratahq-service/src/context_contracts.rs`: four versioned wire
schemas — `ratahq-context-descriptor/1`, `ratahq-vocabulary-pack/1`, `ratahq-mapping-set/1`, and
`ratahq-room-context-declaration/1` — with fail-closed admission and thirteen refusal-class tests,
wired through `engine/ratahq-service/src/lib.rs`. The Phase 2 additive evidence foundation now
exists in `engine/ratahq-service/src/evidence_contracts.rs`: eight versioned digest-bound wire
schemas — `ratahq-typed-interaction-event/1`, `ratahq-assessment/1`, `ratahq-outcome/1`,
`ratahq-resolution/1`, `ratahq-boundary-action/1`, `ratahq-safety-report/1`,
`ratahq-portable-claim/1`, and `ratahq-evidence-lifecycle-transition/1` — plus an in-memory
`UnifiedEvidenceLedger` admission view tracking delivery identity, record lifecycle status, and
upstream dependency identity, with twenty refusal-class tests proving unknown schema and unknown
JSON fields, expired and invalid lifecycles, malformed signature/digest shapes, tampered-content
digest mismatch, duplicate-delivery idempotency and conflicting delivery, copied deliveries sharing
one dependency budget, boundary-action and safety-report scope confinement, portable-claim plural
issuance and single declared meaning, resolution plural authority and live active targets, the
declared lifecycle state machine, transition predecessor/successor lineage binding, evidence
context bounds, safety-report self-corroboration refusal, self-directed assessment and outcome
refusal, plural appeal authority, the governed re-entry budget, idempotent transition redelivery,
tenant/key-epoch-keyed delivery identity, and grounded successor lineage. All seven evidence
objects remain distinct; boundary actions remain personal, safety reports remain restricted, and a
resolution authority must be distinct from both the assessment and outcome actors.

A fail-closed review-hardening round landed on top of the Phase 1 and Phase 2 foundations. It
narrows what admission accepts and authorizes nothing new. Three notes define its boundary:

- Signature deferral (discharged by Phase 3): this plan assigned keying, signature verification,
  and actor authentication to Phase 3 persistence and authorization. Through Phase 2, every
  `signature_sha256` field was checked for canonical digest shape only, no key registry existed,
  admission never authenticated the actor, and authority checks were structural (plurality and
  distinct handles). Phase 3 discharged the deferral in `evidence_persistence.rs`: the governed
  `EvidenceKeyRegistry` and `DurableEvidenceLedger` authenticate every durable submission and
  re-verify every stored signature on rebuild. The residual boundary is exact: the Phase 2
  `UnifiedEvidenceLedger` remains public as an in-memory contract view only, it still verifies
  digest shape alone, and no durable path admits, replays, or serves a record without registry
  verification.
- Governed parameters added by this round: `MAX_PACK_CONCEPTS = 64`, `MAX_PACK_RELATIONS = 64`,
  and `MAX_MAPPINGS_PER_SET = 32` bound vocabulary-pack and mapping-set collections, and
  `MAX_RE_ENTRIES = 1` bounds re-entry after withdrawal so withdrawal and re-entry cannot be
  cycled to multiply influence. They join the existing `MAX_CONTEXT_PURPOSES`,
  `MAX_ROOM_SECONDARY_CONTEXTS`, `MAX_ROOM_EVENT_TYPES`, `MAX_CROSS_VOCABULARY_HOPS`,
  `MAX_EVIDENCE_CONTEXTS`, and `MAX_SAFETY_CORROBORATIONS` as governed parameters; changing any
  of them is a governed-parameter change, not an admission edit.
- Deferred Section 6 field classes: provenance, evidence references/digests, and observation
  opportunity; authority scope, conflicts, and independence dependencies; ingestion time as
  distinct from occurrence time; and data-retention or erasure disposition are deliberately
  deferred to Phase 3 persistence. The Phase 1 and Phase 2 contracts do not implement, persist, or
  authorize any of them, and this deferral grants no later behavior by itself.

The Phase 3 additive persistence and authorization foundation now exists in
`engine/ratahq-service/src/evidence_persistence.rs`, backed by additive `Store` contract extensions
in `engine/ratahq-store/src/lib.rs`, an in-memory reference implementation in
`engine/ratahq-store/src/memory.rs`, additive migration
`engine/ratahq-store-postgres/migrations/0005_contextual_passport_v2_evidence.sql` and its Postgres
implementation, all wired through `engine/ratahq-service/src/lib.rs`. It authorizes nothing new and
narrows what admission accepts. `DurableEvidenceLedger` wraps the Phase 2 `UnifiedEvidenceLedger`
with write-ahead persistence: each submission is fully admitted on a probe view, stored as one
immutable digest-witnessed row plus its delivery binding and journal event, then applied to the live
view, so a store refusal leaves the view untouched and a store/view divergence fails closed demanding
a rebuild. Phase 3 discharges the deferred signature authentication: an in-process
`EvidenceKeyRegistry` holds governed, once-established ed25519 verifying keys per
`(tenant, membership handle)` signer and per tenant continuity governor, and every submission must
carry a hex signature that both hashes to its declared `signature_sha256` and verifies strictly over
the canonical content bytes; an unknown signer, a reused key across identities, or a failed
verification is refused. The registry is deliberately not persisted, and restart re-verifies rather
than trusts: `open` re-verifies every stored record and transition signature over its canonical
content bytes under the registry it is given and re-runs the Section 6 gates at each stamped
ingestion instant, so an empty registry refuses to open a store that holds records, a row whose
content was rewritten with a recomputed unkeyed digest witness still refuses the rebuild, and a
stored propagated-or-inferred provenance refuses on restart exactly as at admission. The declared
content digest is verified against the canonical content bytes before the duplicate-delivery
short-circuit trusts it, on both the record and the transition path, and a refused transition is
side-effect-free in the Phase 2 view (delivery registration happens only on success). Ingestion time
is stamped from a single injected `EvidenceClock` and is never a caller-supplied argument; a stamp
that regresses behind the durable high water is refused. The deferred Section 6 field classes are
now durable and no wider than the deferral: provenance with an always-refused propagated-or-inferred
channel, digest-only protected references with verification, a governed observation-opportunity
identifier, authority scope with bounded purposes and conflicts and ledger-grounded independence
dependencies, ledger-stamped ingestion time kept distinct from occurrence time, and retention/erasure
disposition records (retention is a record-level disposition read from the record entry or its
tombstone; a transition carries no copy). Erasure persists the transition, swaps the live view, and
only then replaces the payload with a non-reconstructing, digest-witnessed tombstone preserving
identity, lifecycle coordinates, and the original content digest, so a tombstone failure leaves a
pending erasure the next rebuild completes rather than a store that is erased while the view is
active; delivery bindings survive erasure so a redelivery stays a duplicate and a fresh delivery
identity can never resurrect an erased record. Rebuild reads the gapless journal first (sequences
must start at 1 and increment by exactly 1), revalidates stored records at their stamped ingestion
time, replays stored transitions in journal order rather than by identifier, cross-checks rows
against journal events in both directions, asserts that every tombstoned row rebuilds to Erased,
and completes a pending erasure whose transition survived a crash; any inconsistency refuses the
open entirely. `EvidenceStateManifest` binds the tenant, journal high water, and an exact state
digest, is sealed by the continuity governor through an injected signer, and verifies tenant first
(`ForeignManifestRefused`), signature next (`ManifestUnauthenticated`), and only then coordinates,
so a regressed journal is a rollback refusal and a non-reproducing snapshot is stale.
`CanonicalContinuityRosterWire` is a governor-signed, forward-only, tenant-scoped partition of
membership handles into internal control groups; the governor signature is stored with the roster
bytes and re-verified on every open, publication is fenced by the store's compare-and-set revision,
`open_continuity_roster` is crate-internal, and `shared_control_budget` answers only how many
distinct influence budgets the roster's entire handle set occupies, to the restricted safety
process alone — a subset query, another requestor, or any unknown, contested, or insufficient
continuity fails closed as unavailable and never becomes suspicion or adverse evidence.
`DurableEvidenceLedger::authorize_inspection` enforces the Phase 1 visibility defaults as a
fail-closed matrix against the record's stored authority declaration (the bare matrix is
crate-internal, so a caller cannot synthesize a declaration) and `verify_protected_content` grants
protected-reference access only to bytes that re-derive the declared digest, so raw consumer content
stays external by default and no schema in the module can carry it.

Governed parameters added by Phase 3, each with a refusal test at bound + 1:
`MAX_AUTHORITY_PURPOSES = 8`, `MAX_AUTHORITY_CONFLICTS = 8`, `MAX_INDEPENDENCE_DEPENDENCIES = 16`,
`MAX_PROTECTED_REFERENCES = 8`, and `MAX_CONTINUITY_ENTRIES = 16384`. Changing any of them is a
governed-parameter change, not an admission edit. Re-export hygiene in
`engine/ratahq-service/src/lib.rs` is additive: `RetentionPolicy` is exported as
`EvidenceRetentionPolicy`, `IdempotencyKey` keeps its bare export and gains the alias
`EvidenceIdempotencyKey` (it would otherwise collide with `ratahq_api::extract::IdempotencyKey`),
and `EvidenceWire`, `EvidenceClock`, and `system_evidence_clock` are exported; no existing path
was removed.

Thirty refusal-class and behavior tests in the persistence module prove this: fifteen foundation
tests (byte-equivalent rebuild, ledger-stamped ingestion time distinct from occurrence time with
regression refusal, fail-closed signature authentication and key establishment,
propagated-provenance refusal, authority bounds and independence grounding, protected-reference
digest verification, the inspection visibility matrix, durable duplicate and conflicting delivery,
erasure tombstone non-reconstruction and resurrection refusal, pending-erasure completion, rollback
and stale-snapshot refusal, corrupt-history refusal, and forward-only signed nondisclosing
continuity) and fifteen review-hardening regressions (journal-order replay of same-second
transitions, deleted-erasure-transition resurrection refusal, tampered-bytes and
propagated-provenance and empty-registry rebuild refusal, stored roster signature re-verification,
tombstone failure after the view swap, stored-declaration inspection authorization, content-digest
binding before the duplicate short-circuit, the roster revision fence, excised-journal-row refusal,
unsigned and forged manifest refusal, foreign-tenant manifest refusal, and the three bound + 1
refusals). A side-effect-free-refusal regression lives in the Phase 2 module, and the
`ratahq-store` reference suite adds corrupted-bytes refusal on get and list, tombstone-digest
refusal, and the roster revision fence. The five added Postgres parity tests are mandatory-evidence
tests: they use `required_harness()` and fail by name without `RATAHQ_TEST_DATABASE_URL`, so an
absent database is never turned into a green result (without a database the workspace shows exactly
twelve env-gated failures: three `ratahq-api` process tests and nine `postgres_semantics`
mandatory-evidence tests, all panicking on the missing variable). The least-privilege boundary
covers the four migration 0005 tables identically in the adapter readiness matrix, the deployment
SQL template, the process gate, and the readiness test, and a library test asserts the matrix names
every migrated domain table exactly. Against a disposable real PostgreSQL on 2026-09-02 the adapter
suite ran 23/23 with zero skips. The executable Phase 3 gate is
`gates/contextual-passport-v2-phase3/leaf-persistence.md` (root `G123`), run by
`scripts/check_contextual_passport_v2_phase3.py`.

Phase 4 is implemented additively in `engine/ratahq-service/src/reliability_derivation.rs`, with the
arithmetic and trial-input decision frozen first in
`CONTEXTUAL-PASSPORT-V2-PHASE-4-DESIGN.md`. `PassportDerivationParameterSet` is the immutable,
digest-bound `ratahq-passport-derivation-parameters/1` wire object. It admits the research grid
`kappa ∈ {1, 2, 5, 10}`, `delta ∈ {0.05, 0.10}`, and three declared baseline modes; freezes
bounded-precision Beta/Wilson evaluation; keeps recency/decay and vocabulary transfer disabled and
the stewardship bonus at zero; and bounds every support, interval, context, mapping, cap, monitoring,
and replay parameter. Exact `Rational` arithmetic governs counts, posterior means, caps, budgets,
calibration deltas, and publication comparisons. Non-rational Beta quantiles and Wilson bounds use a
frozen deterministic bounded evaluation and become outward-rounded rational grid values before any
decision or snapshot field.

The derivation reads a current governor-authenticated `EvidenceStateManifest`, authenticated available
records through a crate-private read-only `DurableEvidenceLedger` cut, and the authenticated canonical
continuity roster. Digest-bound trial declarations supply structured treatment, confounding,
censoring, selective-resolution, and self-influence facts that Phase 2 did not encode; each complete
declaration digest must be precommitted in the immutable assessment's durable protected references
and ledger-ingested before the outcome, so post-outcome caller assertions are refused. Every typed
assessment/outcome/terminal-resolution reference, digest, timestamp, context, authority, provenance,
dependency, lifecycle state, and source membership handle is cross-checked against durable truth; the
maturity denominator is computed from the durable cut rather than accepted from the caller. Copies collapse
to one dependency cluster, all five cap classes bound effective support, unknown or plural source
control abstains, and `shared_control_budget` is invoked only through the restricted safety requestor.
Missing or inconclusive evidence is never failure or adverse evidence. Favorable and adverse material
remain separate, adverse material has no numeric score, and stewardship remains an outcome-supported
separate class whose overlap with a reliability outcome is refused and whose bonus is fixed to zero.

`ReliabilitySnapshot` is the digest-bound `ratahq-reliability-snapshot/1` in-memory materialization. It
carries complete record, method, parameter, vocabulary, mapping, control-roster, dependency-cluster,
cutoff/epoch, evidence-manifest, and code-build lineage plus its complete replay input;
`verify_snapshot` re-reads durable truth and requires byte-identical derivation. There is no snapshot
store, API, fixture, database-served score, projection, or production path. The Phase 4 runner is
`scripts/check_contextual_passport_v2_phase4.py`, its leaf is
`gates/contextual-passport-v2-phase4/leaf-derivation.md`, and root gate `G124` is 5/5. Twenty-eight named
Phase 4 tests cover deterministic arithmetic, exact-cut replay, all twelve anti-circularity invariants,
all governed parameter bounds, durable trial precommit and continuity binding, stewardship double
counting, four full-derivation matched attack classes, closed-form arithmetic references, and the Phase
7 comparators. Phase 4 derivation only; authorizes no Phase 5, no production activation, no
external pilot, and no relaxation of `propagation-not-authorized`.

Phase 5 is implemented additively in
`engine/ratahq-service/src/room_moderation_projection.rs`, with its arithmetic and trust-boundary
decision frozen first in `CONTEXTUAL-PASSPORT-V2-PHASE-5-DESIGN.md`. The digest-bound consumer-owned
`RoomModerationPolicy` can select supported room events, local thresholds, presentation/workflow, and
only the visible `{1x, 1.25x, 1.5x, 2x}` development cap; it cannot alter Passport evidence meaning,
snapshot parameters, or derivation arithmetic. Each established canonical control budget begins with
one exact nonzero rational baseline. Multiple application handles under the same control split that
unit positively without exposing the control-group identity. A verified published prior-epoch
snapshot may add its conservative lower quantile times the RataHQ-owned reliability bonus ceiling,
capped again by room-policy headroom; stewardship remains separately represented and exactly zero.

Weights freeze before voting opens, snapshot epochs must precede the decision epoch, and the module
has no current-vote/result/engagement input and no ledger write. Principal and reciprocal partitions
come only from a digest-bound, continuity-governor-authenticated `RoomInfluenceGrouping`; canonical
control comes from the authenticated roster. Group identities never enter the projection output.
Individual, control, principal, and reciprocal cap passes use exact `Rational` scaling and can only
reduce bonuses. The digest-bound `ratahq-room-moderation-projection/1` in-memory artifact carries full
policy, room-context, evidence-manifest, grouping, roster, snapshot, freeze, epoch, and replay lineage.
There is no store, API, production fixture, database-served weight, or person-facing numeric output.
Gate `G125` points to `gates/contextual-passport-v2-phase5/leaf-room-moderation.md` and its executable
runner `scripts/check_contextual_passport_v2_phase5.py`. Phase 5 projection only; authorizes no Phase
6, production activation, external pilot, or relaxation of `propagation-not-authorized`.
