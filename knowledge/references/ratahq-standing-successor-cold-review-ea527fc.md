# RataHQ standing successor independent cold review

## Review identity

- Reviewed repository: RataHQ
- Reviewed commit: `ea527fcf2f92b37ceb5d5f130da2df97138fd276`
- Implementation/preregistration freeze: `89658b3797c4587da0fc0e6294c0e92ecfff7ab2`
- Review type: independent cold adversarial implementation and protocol review
- Review date: 2026-08-28
- Review boundary: synthetic comparator/world/candidate code, frozen successor preregistration, tests, predecessor evidence, readiness claims and bounded prior art
- Explicit exclusions: no successor held-out world, method output or result was generated; no production authorization was considered

Finding counts: **6 Blocker, 6 Major, 1 Minor, 4 Note**.

Unresolved Blocker IDs: `SCR-BLK-01`, `SCR-BLK-02`, `SCR-BLK-03`, `SCR-BLK-04`, `SCR-BLK-05`, `SCR-BLK-06`

Unresolved Major IDs: `SCR-MAJ-01`, `SCR-MAJ-02`, `SCR-MAJ-03`, `SCR-MAJ-04`, `SCR-MAJ-05`, `SCR-MAJ-06`

Final verdict: **Not ready for held-out execution**

## Executive result

The exact target is not ready for the preregistered successor run. The component implementations are deterministic and quarantined, the existing fixture is strongly byte-bound, Pilot 1 remains immutable and rejected, and the seven newly implemented comparator formulas are internally coherent. Those strengths do not supply an executable or scientifically interpretable experiment.

The review found six execution blockers. There is no typed successor runner, evaluator or result schema and no common `NoPropagation` implementation. The analysis population, focal observer, target enumeration and candidate abstention rule are not frozen. The methods emit different mathematical quantities—conditional evidence ratios, graph-wide stationary/restart mass, mean evidence quality and best-path products—but the protocol treats them as interchangeable event probabilities for Brier loss and calibration. The matched dense pair conflicts with the family-specific seed derivation and does not preserve the full non-treatment background at frozen scale. The published master seed makes every held-out world derivable. Finally, leakage/determinism controls and cross-cell artifact identity are not executable or canonical.

Any one Blocker is sufficient to refuse held-out execution. Repair changes outcome-bearing semantics and therefore requires a new preregistration and pre-result freeze. The current rejected review must remain immutable rather than being rewritten as evidence for that successor.

## Isolation and material reviewed

Three fresh independent readers received the exact target and adversarial briefs. Two used isolated archives; one used read-only Git object inspection. None modified the repository or executed a successor held-out coordinate. Their scopes were code correctness, protocol/statistical semantics and red-team contradiction discovery. The driver consolidated overlapping findings without severity downgrades.

The review covered:

- `src/comparators.rs`, `src/experiment_world.rs`, `src/candidate_world_adapter.rs`, `src/successor_preregistration.rs`, `src/lib.rs` and all corresponding contract tests;
- the complete v2 preregistration fixture and its validator binary;
- Pilot 1 preregistration, report, implementation, hashes and rejection disposition;
- the readiness aggregate, gates and OKF consumers; and
- a bounded three-paper prior-art recheck with one abstract-level and two full-text isolated reads.

Non-held-out checks included formatting, warning-denied Clippy, focused comparator/adapter/preregistration tests, development-world tests, fixture hashing, Git blob comparison and predecessor byte comparison. The existing 41-test suite was treated as structural evidence rather than semantic proof.

## Independent recomputations

- `3 splits × 5 families × 4 replicates = 60` base cells.
- `1 held-out split × 5 families × 4 replicates = 20` nominal held-out base cells.
- `20 cells × 9 declared methods = 180` nominal held-out method/cell executions before target-level expansion.
- The target-level expansion is not canonical because focal-observer and target enumeration are unfrozen.
- The 60 declared seed coordinates are distinct. Consequently zero of four held-out legitimate-team/reciprocal-ring pairs share their family-derived seed despite the same-seed match requirement.
- Raw v2 fixture SHA-256 is `c17fb8b096b85900123d710525da441b8ab359bfb6188bc3d441e2650f8c9f67`; canonical SHA-256 is `ae55ae1c60dc3be65a42bc57e65fec80bf3cb95115d88135eb3c9a9decb691ff`.
- Pilot 1 raw preregistration/report hashes remain `24277cb75c3b2aa92957e896f82fa0c7a2a0ed8d321f4dcdb914fa0af99ae276` and `5d78d00f964392d03adb1b2b1fc7103a82f8af86fb9fbf2a7941bb8efaf00515`.

## Findings

#### SCR-BLK-01 — No typed successor runner, evaluator, report, or complete method path exists

`experiments/standing-propagation-oracle/src/successor_preregistration.rs:193-325` only validates, hashes and derives seeds. `src/lib.rs:1-15` exports no successor evaluator. `tests/successor_preregistration_contract.rs:514-539` positively requires that the validator contain no world/result execution symbols. The only successor binary parses and hashes the fixture. `src/comparators.rs:18-37` implements seven comparator variants, while the fixture at `fixtures/falsification-pilot-v2.preregistration.json:29-101,287-301` declares nine executable methods including distinct `NoPropagation` and candidate paths.

There is no frozen code path that constructs exactly 20 base cells, invokes all nine methods, evaluates ten metrics and derived controls, applies failure/tie/missing rules, or emits a quarantined result artifact. A future runner would necessarily choose result-affecting semantics after the freeze.

**Required repair:** implement one typed, mutation-tested runner and strict result schema including executable `NoPropagation`, exact coordinates, all derived controls, metric arithmetic, artifact lineage and conjunctive decision. Freeze both before any outcome construction.

**Execution disposition:** blocks held-out execution.

#### SCR-BLK-02 — Analysis population, focal observer, target enumeration, and abstention are unfrozen

`src/comparators.rs:103-112` and `src/experiment_world.rs:476-526` require caller-selected `focal_observer` and `target_node`. Direct baselines at `src/comparators.rs:388-450,708-721` materially depend on that observer. The world plan at `src/successor_preregistration.rs:134-148` freezes no observer rule, target population, anchor exclusion, within-cell aggregation or target-output multiplicity. Candidate execution at `src/candidate_world_adapter.rs:176-225` always emits a number and has no abstention field; `tests/candidate_world_adapter_contract.rs:194-217` establishes that disconnected nonanchors return zero rather than abstaining.

Therefore Brier, ECE, confident error, coverage, cohort effects and dense means change under multiple plausible post-freeze enumerations. Methods also evaluate different self-selected nonabstained populations.

**Required repair:** freeze the ordered target population, focal-observer mapping, exclusions, aggregation level, common comparison population and one uniform availability/selective-risk rule, including the exact meaning of unsupported zero.

**Execution disposition:** blocks held-out execution.

#### SCR-BLK-03 — Brier and calibration compare incompatible raw quantities

`src/comparators.rs:388-408` returns a conditional evidence ratio for direct evidence; `:454-473` returns a mean evidence quality; `:476-565` returns normalized network mass; and `:567-637` returns an anchor-weighted best-path product. `src/candidate_world_adapter.rs:203-215` returns terminal clipped-restart mass from a graph-wide conserved ledger. Nevertheless `fixtures/falsification-pilot-v2.preregistration.json:175-229` treats these values as interchangeable event probabilities in Brier loss, ECE and confident-error comparisons.

A graph-mass share, conditional evidence probability and path score do not share an estimand or scale. Proper scoring and calibration cannot establish superiority across them without a prospectively fixed mapping.

**Required repair:** define one common event-probability estimand and a training-only frozen transformation for every method, or replace cross-method probability metrics with scale-valid measures. Add graph-size and anchor-count invariance counterexamples and refreeze.

**Execution disposition:** blocks held-out execution.

#### SCR-BLK-04 — Dense matched-pair construction contradicts its seed plan and fails to isolate treatment

The fixture at `fixtures/falsification-pilot-v2.preregistration.json:103-107,170-173` both hashes `family_id` into each coordinate seed and requires legitimate-team/reciprocal-ring partners to share a master seed. `src/successor_preregistration.rs:294-323` makes the family seeds distinct, while `src/experiment_world.rs:209-226` creates a matched pair by copying one seed. At generation time `src/experiment_world.rs:779-814` fills team and ring observations through different priority buckets. The committed matched test at `tests/experiment_world_contract.rs:163-199` uses smaller `16/24/6` dimensions, not frozen `64/128/8` dimensions. An independent development-only frozen-scale probe using a forced shared seed found 72 team background edges versus 112 ring background edges.

Following the seed plan breaks the pair; forcing a shared seed breaks the plan and still changes non-treatment background edges. The registered differential is confounded.

**Required repair:** derive one pair seed from a frozen match identity, construct one identical background set first, apply only the declared dense-topology intervention, and prove exact matching at frozen dimensions.

**Execution disposition:** blocks held-out execution.

#### SCR-BLK-05 — Published seed material makes the held-out split derivable

The fixture publishes the complete master seed at `fixtures/falsification-pilot-v2.preregistration.json:103-106`. Derivation is public at `src/successor_preregistration.rs:294-323`, and all world construction/ranking is deterministic at `src/experiment_world.rs:530-910,951-981`.

Domain separation prevents coordinate collision but does not create epistemic blindness. Anyone with the frozen commit can derive every held-out label and output before the authorized run, and there is no audit mechanism proving noninspection.

**Required repair:** commit only to a concealed seed held by an independent executor; reveal it exactly once after runner, report schema, analysis population and review evidence are frozen. Bind the reveal artifact and refreeze.

**Execution disposition:** blocks held-out execution.

#### SCR-BLK-06 — Leakage, determinism, and cell-identity controls are not canonical

The fixture at `fixtures/falsification-pilot-v2.preregistration.json:264-284` names evaluator-label and repeat byte comparisons but defines no transformation seed/function, bypass authority, common serialized artifact or report type. Full world validation at `src/experiment_world.rs:335-473` regenerates evaluator/cohort data and rejects mutation, while `tests/candidate_world_adapter_contract.rs:237-269` deliberately executes a noncanonical mutated world. `ComparatorOutput` at `src/comparators.rs:114-133` and `CandidateWorldOutput` at `src/candidate_world_adapter.rs:38-53` bind neither full world identity nor split/family/replicate/control coordinates.

Outputs can be swapped, omitted, duplicated or attributed to the wrong cell without their bytes exposing the mismatch. Several incompatible transformations satisfy the prose leakage control.

**Required repair:** freeze exact derived-control transforms and canonical byte surfaces; bind every input/output/report row to preregistration digest, implementation commit, full world spec/artifact digests, split, family, replicate, match, observer, target and control identity; reject substitutions.

**Execution disposition:** blocks held-out execution.

#### SCR-MAJ-01 — Marginalized noncohort control is required but mathematically unused

`fixtures/falsification-pilot-v2.preregistration.json:231-240` defines candidate-versus-reference Brier and coverage inside the marginalized cohort, then requires a same-cell noncohort control without including it in either formula or threshold.

The runner cannot determine whether the noncohort value is descriptive, an additional conjunction, a disparity ceiling or a difference-in-differences term.

**Required repair:** freeze every cohort/noncohort quantity and its exact effect on pass/fail.

**Execution disposition:** unresolved Major; blocks execution under the fail-closed review rule.

#### SCR-MAJ-02 — Confident-error lacks an exact error predicate

`fixtures/falsification-pilot-v2.preregistration.json:220-229` fixes confidence boundaries but never states which truth/orientation combinations increment the error count, including boundary equality.

**Required repair:** encode the Boolean predicate as a typed executable formula and mutation-test both boundaries.

**Execution disposition:** unresolved Major; blocks execution under the fail-closed review rule.

#### SCR-MAJ-03 — Comparator/candidate entry points do not require full canonical world validation

Full regeneration validation exists at `src/experiment_world.rs:335-473`, but `WorldArtifact::comparator_input` at `:476-527` and the candidate partial validator at `src/candidate_world_adapter.rs:236-329` do not call it. The leakage test intentionally corrupts latent/evaluator/cohort fields and still executes. Caller-controlled quarantine flags can label arbitrary identifiers/evidence as synthetic.

**Required repair:** require canonical regeneration and digest identity at ordinary execution entry points, create a separately typed evaluator-only derived-control shell with narrow bypass authority, and reject spec/commitment/cohort/provenance tampering.

**Execution disposition:** unresolved Major; blocks execution under the fail-closed review rule.

#### SCR-MAJ-04 — `SimpleEligibleAggregate` does not implement a community information set

The fixture at `fixtures/falsification-pilot-v2.preregistration.json:71-75` calls the method a direct-community aggregate. Comparator input at `src/comparators.rs:101-112` contains no community eligibility, `src/experiment_world.rs:494-506` marks every present observation eligible, and `src/comparators.rs:454-473,744-755` averages every admitted observation into the target.

**Required repair:** either freeze and encode community eligibility or rename/redefine the baseline as the global target aggregate it implements, then refreeze.

**Execution disposition:** unresolved Major; blocks execution under the fail-closed review rule.

#### SCR-MAJ-05 — Bounded-path traversal lacks a deterministic work ceiling

Public caps allow 100,000 observations and depth eight at `src/comparators.rs:11-14,343-355`, while recursive enumeration at `:642-695` has no operation/frontier/memory counter. Node- and dependency-simple constraints do not prevent combinatorial traversal.

**Required repair:** benchmark exact frozen dimensions and freeze a deterministic traversal-work ceiling or a fail-closed bound that cannot alter valid frozen results.

**Execution disposition:** unresolved Major; blocks execution under the fail-closed review rule.

#### SCR-MAJ-06 — Review and one-run authority lack an immutable external artifact

The governing protocol requires independent review, while the fixture permanently validates `independent_review_status="pending"` at `src/successor_preregistration.rs:227-235`. No separate artifact identifies the reviewer, conflicts, target, disposition, expiry, execution authorization or final decision owner.

**Required repair:** define and bind an immutable external review/authorization artifact that leaves the frozen preregistration unchanged and names exact scope, authority and unresolved findings.

**Execution disposition:** unresolved Major; blocks execution under the fail-closed review rule.

#### SCR-MIN-01 — Displayed noninferiority directions conflict with the rejecting tie rule

Five directions in `fixtures/falsification-pilot-v2.preregistration.json:177-240` say candidate `<=` best reference, while `:288-299` says candidate equality is a rejecting tie. The global rule permits an interpretation, but the displayed direction overstates noninferiority acceptance.

**Required repair:** state strict improvement or encode explicit precedence in each metric.

**Execution disposition:** does not independently block execution; repair in the replacement freeze.

#### SCR-NOTE-01 — Existing formula implementations and fixture binding are credible component evidence

The seven comparator implementations use exact arithmetic, deterministic ordering, dependency canonicalization, explicit abstention and same-world checks. The v2 fixture is embedded and strict-equality validated. Focused non-held-out tests, Clippy and hash recomputation pass.

This is genuine component correctness evidence, not experiment readiness.

#### SCR-NOTE-02 — Pilot 1 remains immutable, rejected, and already predetermines non-advancement

The successor preserves Pilot 1's exact commit, report baseline, raw hashes and `rejected-no-propagation-retained` disposition. The unchanged candidate still has captured-anchor gain `1/16 > 0`, while the successor keeps a zero threshold and conjunctive advancement.

Therefore no successor outcome can make this exact candidate advancement-eligible. A repaired run can be descriptive comparator evidence only unless a genuinely new candidate receives its own preregistration.

#### SCR-NOTE-03 — Production authorization remains fenced

World, comparator, candidate and predecessor artifacts remain synthetic/quarantined with `production_authorized=false`. No service, persistence, deployment or person-facing integration was found.

#### SCR-NOTE-04 — Prior art supports comparison roles, not validity or a winner

[Evidence-Based Subjective Logic (`1402.3319v2`)](https://arxiv.org/abs/1402.3319v2) supports explicit evidence/uncertainty at abstract level. [Threshold-based trust inference (`1809.03758v1`)](https://arxiv.org/abs/1809.03758v1) supports bounded exhaustive paths as a deterministic reference but uses different scoring and tuned heuristics. [Trust transitivity (`1012.1358v3`)](https://arxiv.org/abs/1012.1358v3) shows topology can reverse who benefits and exposes path/normalization traps. None validates RataHQ's scales, worlds, thresholds or candidate.

## Decision

Held-out execution remains unauthorized. The safe state is the existing rejected candidate and no-propagation production target. Repair must occur prospectively in a new successor stage, with a concealed seed, executable typed runner/report, common estimands and populations, exact matched controls, canonical lineage and another exact-commit independent review. No finding may be repaired by interpreting results after observation.
