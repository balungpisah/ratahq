# Cold independent adversarial conceptual review — RataHQ Stage 11

Reviewed commit: `7b7c1bcc97241b4909a5d5c8d85aa6f562a2dc39`

Review scope: the exact committed tree above, extracted and replayed in an isolated temporary clone. No later working-tree state was used as evidence. The user brief, `PLAN.md`, `GATES.md`, every Stage-11 standing-propagation gate, all ten new Stage-11 knowledge cards, the research ledger and synthesis, the seventeen named consumers, `knowledge/index.md`, `knowledge/log.md`, `knowledge/vision/vocabulary.md`, and the Stage-11 decision/review checkers, schemas, shell tests, and mutation fixtures were read. Textual checks were treated as alarms only, not semantic proof.

Finding counts: **0 Blocker, 3 Major, 3 Minor, 4 Note**.

Unresolved Blocker IDs: none

Unresolved Major IDs: SP-MAJ-01, SP-MAJ-02, SP-MAJ-03

Final verdict: **Not ready for Stage 11 completion; three load-bearing conceptual gaps remain.**

## Executive disposition

The experimental containment is real: no person-facing release is enabled, Common and recipient propagation are unset, direct evidence/no propagation is the declared safe outcome, and release/rollback/kill/multi-instance rules consistently fail closed. The clipped-restart recurrence itself is mathematically coherent: exact rational arithmetic, substochastic rows, sink conservation, hard depth, an L1 contraction, a conservative residual bound, deterministic trace reconciliation, and full-rebuild equivalence compose without an internal algebraic contradiction.

The stage is nevertheless not complete. Its exact graph construction invokes a canonical-human accounting step that it never defines. Its mandatory source/human/control concentration monitoring requires contribution dimensions that the declared trace does not retain. Its recipient mode requires direct experience to displace borrowed prior through a separate transition policy, yet that policy is absent from the parameter families and compatibility checks. These are not missing production measurements; they are missing semantics in the purportedly complete conceptual contract.

## Findings

#### SP-MAJ-01 — Canonical-principal influence accounting is asserted but has no executable rule

Severity: Major.

Evidence:

- `knowledge/trust/typed-trust-graph.md:21` permits canonical humans, memberships, aliases, communities, institutions, claims, artifacts, and other node classes while requiring memberships and aliases not to add human influence. Lines 42–44 make one `SubjectId` the intended human influence principal, require aliases/memberships not to multiply it, and say the protected person coordinate supplies the one-human budget.
- `knowledge/trust/standing-propagation-computation-contract.md:48-50` puts a canonical human-influence principal on each applicable node, but the edge type and all subsequent formulas remain node-indexed. Lines 92–98 define exact dependency collapse, then state only that “canonical human-influence accounting is applied before this step” and that memberships/aliases do not get extra rows. No grouping, allocation, cap, unresolved-control, or merge/split formula is supplied.
- `knowledge/trust/standing-propagation-computation-contract.md:102-106` constructs `W_uv` and applies `b(class(u))` separately to every source node `u`. A human represented by several eligible source nodes can therefore receive several row budgets unless an unstated pre-transform removes or couples them.
- `knowledge/trust/standing-parameter-registry.md:45,63` governs a row budget only by public source semantic class. Lines 102–114 require a map entry for every source class but require neither a canonical-principal grouping artifact nor an invariant allocation across all rows controlled by one principal. Line 118 simultaneously declares identity/influence rules categorically non-tunable.
- `knowledge/trust/standing-propagation-computation-contract.md:110-146` caps target state by public node class and proves contraction of the resulting recurrence, but it does not define or prove a bound on the total output perturbation attributable to one canonical principal. A per-target mass cap is not, by itself, a one-human influence budget.

Consequence:

Two conforming implementations can build different transition matrices from the same sealed snapshot: one can collapse all nodes sharing a human principal before row construction; another can give each node its class row. Alias, membership, claim, artifact, community, or issuer fan-out can then multiply or redirect influence despite the settled one-human invariant. The computation is not exact at its identity boundary, and the experiment cannot honestly characterize its local clip as the complete influence bound it intends to test.

Required correction:

Define one deterministic, non-tunable pre-`W` principal-accounting transform. It must specify: the canonical influence key for every eligible source class; the behavior for nonhuman sources, common control, provisional/contested/unknown control, and hidden linkage; the total principal budget; exact allocation across that principal's rows and dependencies; composition order with dependency collapse, class row budgets, time factors, and sinks; trace attribution; identity merge/split invalidation; and refusal rules when the grouping cannot be established without prohibited inference. If the intended rule is that the eligibility snapshot already contains only principal-collapsed rows, make that a typed snapshot invariant and define the exact collapse there rather than leaving it as prose.

Falsifying check:

Build a pair of byte-pinned snapshots with identical evidence and control reality: one represents a human with one source node, the other with `N` aliases/memberships/subordinate source nodes sharing the same canonical principal, including mixed public node classes and shared/independent dependencies. Full rebuild must produce the declared invariant transition allocation, node/sink outputs, and principal trace in both worlds. Mutations that omit the principal key, change grouping order, split the budget per node, or mark unresolved control independent must make Phase 2/3 refuse or make the fixture fail.

#### SP-MAJ-02 — Mandatory source/control concentration cannot be derived from the declared trace

Severity: Major.

Evidence:

- `knowledge/operations/propagation-observability-and-attack-monitoring.md:30-39` defines mandatory contribution `c(x,y)` and requires top-`k`/HHI by canonical humans, sources, communities, common-control groups, edges, paths, and dependencies. Lines 51–60 additionally require source/controller/app/tenant/funding concentration and whitewash/control-budget monitoring.
- `knowledge/trust/standing-propagation-computation-contract.md:174-178` defines the full internal additive trace tags as anchor group, depth, ordered edge-type/semantic-path class, canonical dependency ID, and dependency class. It does not retain source node, canonical human principal, source/control group, application, tenant, issuer, or funding/appointment group on each contribution.
- Dependency collapse occurs across all source nodes (`knowledge/trust/standing-propagation-computation-contract.md:92-98`). After collapse and nonlinear coordinate clipping, the aggregate dependency/path tags cannot uniquely reconstruct how much clipped contribution came from each source or canonical principal unless source/principal lineage was carried through every tag.
- `knowledge/trust/standing-simulator-and-falsification.md:95-99` makes source/control/anchor/dependency HHI, ablations, and exact explanation/rebuild behavior conjunctive rejection measures, while `GATES.md:407-410` claims the monitoring catalogue is complete.

Consequence:

A run can satisfy the declared trace reconciliation while being unable to compute a mandatory release metric. Implementers would have to invent an attribution convention, rerun ungoverned calculations, or silently omit canonical-human/control concentration. That defeats exact reproducibility precisely where the method is supposed to detect identity multiplication, captured control, and concentrated attack benefit. The monitoring gate is therefore not executable from its pinned semantic artifacts.

Required correction:

Extend the canonical contribution algebra and trace schema so every atomic contribution retains source node, canonical influence principal, every lawfully known control grouping needed by mandatory metrics, dependency, anchor, depth, and semantic route through collapse and clipping. Define how unknown/protected groupings are represented without leakage, how group changes invalidate observations, and which concentration measures become `unknown`/release-blocking when a lawful grouping is unavailable. Pin the additive attribution rule and the separate causal ablation rule; do not treat the former as causal.

Falsifying check:

For a graph containing two source nodes under one principal, two principals under one known controller, unknown control, a shared dependency, and a clipped target, derive every mandatory `C_x`, HHI, top-`k`, and sink denominator solely from the sealed run trace and snapshot identities. The results must reconcile exactly under reordered input and full rebuild, disclose no protected linkage outward, and become `unknown` rather than guessed when grouping authority is absent. A mutation deleting any required source/principal tag must fail trace validation or release-metric completeness.

#### SP-MAJ-03 — Recipient direct-experience displacement is required but absent from parameter completeness

Severity: Major.

Evidence:

- `knowledge/trust/direct-experience-transition.md:21-30` separates portable prior, recipient roots, relevant direct experience, and sufficiency, and requires borrowed priors ordinarily to attenuate as relevant direct experience becomes sufficient. It explicitly says the exact curve is not selected and that time/count alone is insufficient.
- `knowledge/trust/standing-parameter-registry.md:42-43` supplies a recipient root policy reference and a static root-channel mix. Line 61 says that mix cannot let borrowed prior dominate sufficient local evidence “without a separate transition policy.” No `direct_experience_transition_policy_ref`, sufficiency state machine, monotone attenuation function, or equivalent governed family appears in the registry.
- `knowledge/trust/standing-parameter-registry.md:102-114` declares the parameter set complete when every listed family and compatibility test is present. None of the seven checks requires the separate transition policy mentioned at line 61.
- `knowledge/trust/standing-propagation-computation-contract.md:58-64` includes recipient-relative mode and direct experience in its roots, but supplies no rule for changing borrowed mass as sufficiency changes. Lines 164–166 require many person-facing acceptance references, but not this transition.
- `knowledge/prior-art/standing-propagation-selection-research.md:188-195` promises to preserve the direct-experience transition, and the simulator measures it (`knowledge/trust/standing-simulator-and-falsification.md:89-97,103-108`), so it is not an intentionally out-of-scope consumer concern.

Consequence:

A future recipient parameter set can satisfy the stated completeness checks with a static borrowed-prior mix even after sufficient local evidence exists. That contradicts the settled transition semantics and allows propagated prior to remain load-bearing when direct experience should have displaced it. Current recipient propagation is disabled, which contains immediate harm, but the stage's claimed complete registry would not fail closed when that mode is later configured.

Required correction:

Add a separately typed, digest-bound transition policy (or explicitly make recipient mode outside this method until a later reviewed stage). The policy must define the lawful sufficiency input and authority, monotone borrowed-prior attenuation/termination, positive and adverse direct-evidence separation, uncertainty/withholding, exposure/support/coercion/censoring effects, time and lifecycle invalidation, metrics, rollback/expiry, and a compatibility rule that makes recipient mode unavailable without it. If it is intended to live inside `RecipientRootPolicy`, specify that object's exact required field/schema and make the completeness checker verify it.

Falsifying check:

Hold recipient, proposition, graph, anchors, and eligible portable evidence fixed while advancing an independently authorized direct-evidence sufficiency state through every transition. The portable propagated component must never increase, must reach the declared subordinate/zero state at sufficiency, and must not turn adverse evidence into negative walk mass. Deleting the transition reference, using interaction count alone, or selecting a nonmonotone curve must invalidate the entire recipient parameter set.

#### SP-MIN-01 — `standing_mode` is modeled both as an external invariant and as a governed parameter

Severity: Minor.

Evidence:

- `knowledge/governance/standing-method-governance.md:24-37` makes purpose, recipient, audience, consequence, and Common/material mode boundaries external constitutional dependencies that cannot be parameter families; schemas must reject parameters that alias or bypass them.
- `knowledge/trust/standing-propagation-computation-contract.md:26-31` says Phase 1 fixes mode before Phase 3 binds parameters, and lines 58–64 make modes noninterchangeable.
- `knowledge/trust/standing-parameter-registry.md:32-40` nevertheless serializes `standing_mode` as one of the governed parameter families with an experimental default. Lines 56–58 give it parameter owner/approval/rollback semantics. Lines 116–120 then say constitutional mode/purpose authority is non-tunable.

Consequence:

The current Phase-1 equality and disabled person modes prevent an immediate authority bypass, but the schema vocabulary gives a successor parameter set apparent power to “select” a mode. That conflicts with the release plane's otherwise clear rule that it only binds computation already authorized upstream and invites two incompatible implementations: an external discriminator versus a tunable enum.

Required correction:

Represent mode as an immutable external scope discriminator copied from Phase 1 and equality-checked in Phase 3, not as a `GovernedState` value or parameter default. Scope each parameter schema/set to exactly one mode and reject cross-mode successors. If retained in serialization, label it explicitly as a fixed binding field outside the twenty-two parameter families and remove parameter owner/tuning language.

Falsifying check:

Attempt to create a successor parameter set whose only change is `internal-experiment -> recipient-relative` or `recipient-relative -> common`. It must be schema-invalid, not merely unavailable at execution. A mode-specific set presented under another Phase-1 mode must fail before graph construction, and a checker mutation that reclassifies the discriminator as tunable must fail.

#### SP-MIN-02 — The root research gate overstates what the bounded search established

Severity: Minor.

Evidence:

- `GATES.md:392-395` says current and foundational prior art is “completely accounted for,” while its own evidence describes a bounded 31-record screen plus six direct records and seven isolated reads.
- `knowledge/references/standing-propagation-arxiv-search-ledger-2026-08-28.md:47-51` shows all five current-search categories widened from thin exact phrases to the bare category, capped at four results each. Lines 109–115 acknowledge these were arbitrary category fallbacks. Candidate examples at lines 119–194 include unrelated motif embedding, COVID mobility, fake-news topic modeling, privacy anomaly detection, and IoT botnet classification.
- `knowledge/references/standing-propagation-arxiv-search-ledger-2026-08-28.md:94-107` preserves a zero-result direct/Bayesian/calibration search without a bounded synonym follow-up. Lines 524–535 add six known sources directly, and lines 537–539 correctly state that the result supports complete fetched-candidate accounting, not literature completeness.
- `knowledge/prior-art/standing-propagation-selection-research.md:101-126` gives an honest evidence-level table and retains direct/no propagation as a winner, but compares a reciprocity detector alongside algorithmic candidates in the same unweighted score. Lines 160–168 appropriately label the final selection as synthesis and untested intuition.

Consequence:

The experimental disposition is still modest enough to survive: it selects one candidate worth falsifying, not a production winner, and the source limitations are unusually candid. The root gate wording, however, is stronger than the actual search design and contradicts the ledger's own limit. A green textual gate can therefore be mistaken for decision-grade literature coverage.

Required correction:

Change G74 to “complete accounting of the bounded fetched inventory and direct-source additions,” matching the ledger. If comparative literature coverage is intended, rerun predeclared mechanism searches using bounded token/synonym variants rather than bare-category padding, especially for direct/Bayesian/calibration and flow/path families, and keep threat/monitoring papers separate from algorithm ranking. Preserve the current zero and irrelevant results as failed/thin screen evidence rather than deleting them.

Falsifying check:

An independent replay must reproduce the query, widening, dedupe, and disposition counts and must not label bare-category fallback as relevant literature. A coverage audit should show each required family supported by an explicit mechanism query or directly identified primary source at its declared evidence level. The gate text must remain true if no additional literature exists; a mutation changing “bounded fetched inventory” back to literature-completeness language must fail review lint.

#### SP-MIN-03 — “Serving behavior” implies a production system that the stage says does not exist

Severity: Minor.

Evidence:

- `knowledge/trust/standing-propagation-method-selection.md:24-28` says direct evidence/no propagation “remains the serving behavior” and immediately says the decision does not select a service, schema, endpoint, or deployment.
- `knowledge/trust/standing-propagation-computation-contract.md:18-20`, `knowledge/operations/propagation-observability-and-attack-monitoring.md:18`, `knowledge/trust/standing-simulator-and-falsification.md:18`, and `knowledge/log.md:5-8` repeat “production continues to serve” or “serving behavior” while also disclaiming implementation and production evidence.
- `PLAN.md:405-413` and `knowledge/operations/method-release-and-live-tuning.md:102-110` correctly state the stage is conceptual, implementation is unauthorized, and no production evidence is claimed.

Consequence:

This does not authorize propagation and does not weaken the safe default. It does, however, overstate an observed deployment fact and blurs “constitutional target/default disposition” with “currently implemented serving behavior.” That makes status reporting less reliable.

Required correction:

Use wording such as “the only authorized production-target disposition is direct evidence/no propagation” or “if/when a production surface exists, it must default to direct evidence/no propagation.” Reserve “serves,” “currently serving,” and “production continues” for verified operational evidence.

Falsifying check:

Scan Stage-11 cards and consumers for present-tense service/deployment claims. Every match must cite actual implementation evidence or be explicitly hypothetical/target-state language. A mutation replacing target-state wording with “currently serving” must fail the claim-boundary checker.

#### SP-NOTE-01 — The clipped-restart recurrence is internally coherent within its declared boundary

Severity: Note.

Evidence:

- `knowledge/trust/standing-propagation-computation-contract.md:76-106` gives exact anchor normalization, time attenuation, snapshot-wide dependency collapse, and row-substochastic construction with explicit sink loss.
- Lines 110–146 define exact rational restart/depth/clipping, conservation, `L=(1-rho)delta b_max<1`, L1 contraction, step difference, conservative residual bound, and deterministic stop semantics. Lines 182–188 require zero-tolerance semantic equivalence to full rebuild and exact historical replay or refusal.
- Lines 148–166 keep residual, coverage, sensitivity, empirical uncertainty, and acceptance dimensions non-offsetting and fail closed when missing.

Consequence / retained disposition:

No independent algebraic contradiction was found among normalization, clipping, restart, depth, dependency, time, convergence, uncertainty, sink conservation, replay, and rebuild. The proof establishes numerical behavior only; it does not cure SP-MAJ-01 or establish semantic validity, fairness, attack resistance, utility, or production fitness.

Falsifying check:

Property-test exact conservation and contraction on exhaustively enumerated small rational graphs, including zero rows, shared dependencies, clipping, disabled/enabled time decay, epsilon stop, and hard-depth stop. Reordered inputs must be byte-identical; approximate implementations must contain the exact oracle interval and preserve categorical decisions.

#### SP-NOTE-02 — Release, activation, rollback, kill, and Common-independence rules otherwise fail closed

Severity: Note.

Evidence:

- `knowledge/operations/method-release-and-live-tuning.md:18-41` keeps release authority separate from eligibility, identity, purpose, consequence, and disclosure, and requires complete immutable signed method/parameter records without hidden defaults.
- Lines 53–65 bind one pair per activation epoch/run boundary and make stale, mixed, partial, unreachable, or incompatible multi-instance state unavailable.
- Lines 78–90 make suspension conservative, rollback a newly approved forward-history successor, and kill actions narrowing-only; they cannot add anchors/edges, raise influence, lower ceilings, enable a mode, widen audience/purpose/consequence, or reactivate old authority.
- `knowledge/governance/standing-method-governance.md:24-53` preserves Common/material independence, no-propagation eligibility, noninterference, consequence limits, separated roles, and anti-common-control constraints.

Consequence / retained disposition:

Apart from the mode-field ambiguity in SP-MIN-01, no route was found by which live activation, rollback, emergency restriction, caches, historical replay, or stale instances can widen or rewrite upstream authority. Common-informed material/high selection remains categorically unavailable rather than merely discounted.

Falsifying check:

Mutation fixtures should attempt mid-run pair swaps, stale-instance quorum, old-ID rollback, cache survival, kill-switch anchor addition, lowered safety ceilings, Common-to-recipient artifact reuse, and loss of the release plane. Every case must refuse, quarantine, or select the already authorized no-propagation successor without changing authoritative evidence.

#### SP-NOTE-03 — Monitoring and simulation are broad, privacy-bounded, and non-accusatory except for SP-MAJ-02

Severity: Note.

Evidence:

- `knowledge/operations/propagation-observability-and-attack-monitoring.md:20-26` pins exact numerators/denominators, missingness, intervals, thresholds, expiry, and owners; zero/missing denominators block required comparisons.
- Lines 45–60 cover identity budgets 1/10/100/1,000, rings, dense legitimate controls, concentration, captured anchors, patient infiltration, whitewashing, deletion/on-off behavior, churn, and public-manifest adaptation.
- Lines 62–82 cover calibration, uncertainty, false positives, disputes/remedy, parameter deltas, drift, typed trigger states, privacy/minimum-cell/query budgets, and a narrow maximum monitoring claim. Lines 84–88 expressly prevent anomaly, investigation, suspension, or incident association from becoming person evidence or standing.
- `knowledge/trust/standing-simulator-and-falsification.md:36-65,67-101` supplies eight honest families, eleven adversarial generator classes, matched controls, nine comparators, and conjunctive utility/calibration/fairness/privacy/attack/uncertainty/explanation/rebuild envelopes. Lines 112–120 limit offline passing to isolated shadow and make unknown or safer-baseline performance select no propagation.

Consequence / retained disposition:

The denominators, attack budgets, false-positive caveats, fairness/privacy/calibration/drift rules, shadow boundary, and anomaly nonclaim rules are conceptually strong. No person-fact writeback route was found. This disposition is bounded by SP-MAJ-02: some mandatory concentration observations are not yet derivable from the declared trace.

Falsifying check:

For every metric, remove its denominator, cohort, uncertainty, privacy authority, or matched control and verify the run becomes `unknown`/`not-measurable` and advancement is blocked. Attempt to serialize a Sybil/ring/anomaly label into evidence, identity, standing, or a person explanation; the schema and lifecycle checker must reject it.

#### SP-NOTE-04 — Direct evidence/no propagation can win and empirical claims remain bounded

Severity: Note.

Evidence:

- `knowledge/prior-art/standing-propagation-selection-research.md:117-126,160-168` retains direct/no propagation as mandatory baseline and possible winner, labels the chosen method as synthesis, and labels expected cold-start benefit as untested intuition.
- `knowledge/trust/standing-propagation-method-selection.md:89-104` preregisters the baseline comparison and says direct/no propagation wins when equally useful, safer, more stable, or the only lawfully evaluable path.
- `knowledge/trust/standing-simulator-and-falsification.md:67-83,112-120` gives no-propagation, zero-start, direct-only, Bayesian-direct, and evidence-summary comparators; ties, missing evidence, unknown dimensions, and safer baselines select no propagation. Simulation cannot promote beyond isolated shadow.
- `knowledge/trust/standing-propagation-computation-contract.md:196-198` leaves all uncalibrated numeric choices unset and says the method is rejected if no safe useful set wins. `knowledge/log.md:8` explicitly says green documentation checks are not empirical, implementation, or production evidence.

Consequence / retained disposition:

No documentation rule forces propagation to win, and no convergence, simulator, source deployment, or structural test is laundered into RataHQ empirical validation. The selected experiment is reversible and may end in rejection. SP-MIN-03 is only a present-tense status wording defect, not a hidden production authorization.

Falsifying check:

Feed the decision procedure a tie, a utility miss, one breached subgroup/harm ceiling, an unknown denominator, unlawful replay, or a safer direct baseline. Each must select no propagation or unavailable without a post-hoc search. Any checker or governance mutation that treats experiment completion, convergence, or shadow success as production authorization must fail.

## Read-only verification evidence

The exact commit was checked out detached in `/tmp/ratahq-cold-review-7b7c1bc.pMh4ip/exact-repo`. Running `bash scripts/test_standing_propagation_decision.sh` there completed successfully with `ALL_STANDING_PROPAGATION_GATES_OK`. This aggregate includes the Stage-11 decision checker, gate replay, negative mutations, review-checker tests, historical suites, index/OKF validation, and diff hygiene as defined by the commit. The pass establishes textual/structural consistency only; it does not falsify the semantic findings above.

The reviewed source worktree was clean before review and was not edited, committed, checked out, or otherwise mutated during this review. All extraction, test byproducts, gates, and this report live only under the unique temporary directory outside the repository.
