# Standing propagation offline oracle

This crate is an isolated executable oracle for `ContextualTypedLipschiTrust-Exp-1`. It is not a RataHQ service, reusable production library, endpoint, worker, database integration, deployment artifact, or person-facing computation surface.

The [v7 AI technical-review policy](../../knowledge/operations/standing-successor-ai-review-policy.md) permits a disclosed AI reviewer to satisfy the successor technical-review gate. Run `python3 scripts/check_standing_successor_ai_review.py --policy-only` from the repository root to validate that rule, or supply completed review evidence to evaluate the actual review gate. External custody and execution requirements remain separate. The frozen v6 protocol retains its original approval contract.

The executable accepts only visibly synthetic `internal-experiment` manifests. It refuses Common, recipient-relative, lawful-replay, ineligible/adverse, unknown-control, incomplete-path-authority, unpinned, noncontraction, resource-exhausting, or inconsistent inputs. Every successful artifact is marked `quarantined-internal-experiment` and `production_authorized: false`.

Implemented structural semantics:

- arbitrary-precision reduced rational arithmetic and canonical ordered reduction;
- typed semantic coordinates kept distinct from influence principals and budget keys;
- explicit lawful control disposition and one shared budget across a principal/control group;
- anchor copy collapse and exact normalization;
- edge attenuation/time factors, snapshot-wide dependency copy collapse and class discount;
- total principal/control budget allocation before row construction;
- row-substochastic transition without row renormalization;
- hard-depth clipped restart, optional exact epsilon stop, contraction and residual bound;
- exact transition, distance, row and clip sinks;
- atomic anchor/hop lineage through transitions and clipping;
- exact `F_L=A_L+D_L` node/sink partition and per-step conservation;
- canonical artifact SHA-256 and input-order determinism.

The crate does not implement eligibility selection, ontology policy, identity resolution, control-group discovery, representational-equivalence certification, signed release verification, lawful replay, empirical outcomes, calibration, fairness/privacy measurement, production monitoring, incremental execution, or promotion. Those remain refusal or downstream evidence boundaries.

Run the pinned example:

```sh
cargo run --locked --bin standing-oracle -- fixtures/one-hop.synthetic.json
```

Run the 22-scenario synthetic fixture harness:

```sh
cargo run --locked --bin standing-simulate
```

The harness executes source-frozen synthetic fixtures and matched candidate treatments for all 22 scenarios. Its report explicitly separates mechanism diagnostics from candidate outcomes. It binds 45 candidate executions to the selected two-channel candidate, authenticated synthetic control/lifecycle history, exact candidate artifacts or typed refusals, and seven comparator outputs. All 22 scenario-level matched candidate outcomes satisfy the development `1/40` induced-orientation harm ceiling. The older mechanism-fixture census remains 13 pass, 7 fail, and 2 unavailable because it diagnoses rejected or noncandidate mechanisms rather than authorizing the selected candidate. SP-22's expected empty depth-positive denominator is `not-applicable`, not missing evidence. SP-01's 1,000-identity diagnostic remains outside the adapter's 512-node execution ceiling.

“Synthetic fixture complete” establishes only deterministic local fixture execution. Thresholds are `source-frozen-development-diagnostic`: there are zero prospectively set thresholds and zero held-out candidate evidence items. Fixture outcomes are not algorithm acceptance and can never authorize advancement. Representative-population safety, external uncertainty bounds, affected-party/model-risk review, field utility, candidate safety, and production authorization remain unestablished; the disposition is `direct-evidence/no-propagation`.

Run the synthetic-population campaign (dense families are unpaired):

```sh
cargo run --locked --bin standing-population-campaign
```

The campaign executes five population families × four replicates across separate training and development splits. Every non-anchor target runs the candidate plus eight baselines, producing 3,960 method rows per split. Calibration is fitted only on training rows. The candidate-derived development result passes the descriptive safe-baseline conjunction across proposition Brier, utility Brier, coverage, and marginalized/noncohort Brier; against direct-only and Bayesian-direct its exact utility Brier delta is `-3726859/3387510720` (lower is better). Three scenarios (SP-02, SP-10, and SP-19) are directly modeled by these static population families; nineteen dynamic, control-specific, or richer-outcome scenarios remain outside this campaign. This development pass does not authorize advancement: held-out cells and prospective thresholds remain zero, and representative-population safety, advancement, and production authorization remain false.

Legitimate-team and reciprocal-ring populations use family-specific seeds and are labeled `unpaired-dense-family`; they are not a controlled family-to-family pair. Only candidate-versus-baseline comparisons within the same generated cell are matched.

Run the matched common-control population treatments:

```sh
cargo run --locked --bin standing-scenario-population-treatments
```

This separate development report adds eight matched control/treatment cells for SP-01 and SP-03. It executes all nine methods, records the exact world, manifest, and transformation digests, and joins evaluator truth only after execution. It distinguishes controlled identity count from active and anchor-reachable controlled sources; inert identities are not credited as an attack test. The active cells show that common-control capacity lowers candidate orientation but can increase raw orientation Brier in these mixed synthetic populations, so they are diagnostics rather than a pass. The 1,000-identity fixture remains outside the 512-total-node candidate contract, source-owner concentration has no source-owner field, and bridge ablation has no preregistered treatment. Therefore behaviorally complete scenarios, prospective thresholds, held-out cells, advancement, and production authorization all remain zero/false.

Run the socially useful Passport parameter search:

```sh
cargo run --locked --bin standing-social-parameter-selection
```

The selector evaluates 64 exact parameter sets over restart probability, distance decay, contributing depth, and four credit architectures: raw propagation, quorum-2, trimmed-tail-2, and direct-evidence-preserving trimmed-tail-2. Training populations fit calibration; development populations select nothing unless every safe baseline, marginalized/noncohort cohort, and each of 20 method-matched cells has no Brier or coverage harm. Captured-anchor fixture checks and a bounded exact marginal-gain grid are additional hard gates. Graph reachability and positive portable credit are reported separately.

No parameter set passes the complete development conjunction. Raw propagation retains captured-anchor gain; quorum credit has completion amplification; trimmed-tail variants pass those narrow attack checks but positive credit is sparse (`1/88` for pure trimmed-tail, at most `21/440` for the direct-preserving hybrid) and every variant harms at least one method-matched synthetic cell versus a safe baseline. Consequently there is no recommended parameter set, social usefulness remains unestablished, and no-propagation remains the production disposition. This result is a parameter-search finding, not evidence that socially useful propagation is impossible; representative social outcomes, a prospective usefulness floor, hidden-control evidence, held-out evaluation, and Passport presentation validation remain required.

Run the corrected two-channel Passport experiment:

```sh
cargo run --locked --bin standing-two-channel-passport
```

This experiment does not blend direct evidence with propagated probability. It preserves the direct-evidence rows byte-for-byte and evaluates a separately labeled Common-standing orientation only for 371 cold-start targets without focal direct evidence. The contextual channel carries its social-cold-start purpose, population context, coverage, training-derived confidence policy, method/parameter lineage, and explicit abstention semantics. Calibration and confidence are fitted per declared population family from training rows only; development rows only compare the frozen combinations.

The corrected requirement uses aggregate and cohort non-harm plus explicit bounded development harm ceilings instead of requiring every small synthetic cell to improve by exactly zero. The best development-grid candidate uses trimmed-tail-2, restart `1/2`, decay `1`, depth `4`, and confidence policy `n=4, delta=1/20`; publication additionally requires positive trace-derived raw credit. It publishes 28/371 contextual orientations (coverage `4/53`) and abstains on 343/371; aggregate proposition and utility Brier and both cohort Briers improve over neutral no-propagation. Worst-cell proposition and utility harm remain bounded by `1/40`, while each cohort exceeds the `1/40` coverage floor and their gap remains below `1/8`. Captured-anchor fixture gain is zero and bounded-grid marginal gain passes, but hidden common control remains unestablished.

The first exact preregistration bound commit `ab85cd1b5f70baabc60f98d866107a08cbc40d7f`, the complete development/gameplay envelopes, concealed 20-cell and seed commitments, and immutable thresholds before outcome access. Its one-use marker was durably consumed, but the frozen held-out runner then failed: it called the public candidate-world adapter, which correctly refuses held-out worlds, without a custody-only capability. No measurements were produced. That execution remains a terminal runner failure.

An explicitly approved replacement preregistration then bound repaired commit `7b02404398a99f6cbd2afa5d66ec19800a10fa95` and unchanged development evidence before outcome access. The one-use run completed all 20 cells and produced an immutable `fail`. Direct evidence was byte-preserved, all 2/4/6-anchor populations executed, no publication lacked positive trace-derived raw credit, and maximum cohort Brier harm was zero. However, only 24/365 eligible orientations published, below the frozen 28/371 coverage floor; aggregate Brier harm was `255399/94514560`, above zero; and worst matched-cell harm was `65/2048`, above `1/40`. Replay refused and the concealed seed was destroyed. The candidate is terminally rejected with no tuning or rerun; no technical advancement, representative validity, external pilot, or production authority exists. Production continues to return `propagation-not-authorized`.
