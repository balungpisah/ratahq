# Standing propagation offline oracle

This crate is an isolated executable oracle for `ContextualTypedLipschiTrust-Exp-1`. It is not a RataHQ service, reusable production library, endpoint, worker, database integration, deployment artifact, or person-facing computation surface.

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

The harness executes source-frozen synthetic fixtures for all 22 scenarios. Its v4 report explicitly separates 15 candidate-development diagnostics, 4 lifecycle-conformance scenarios, 1 fail-closed rehearsal, and 2 trace-conformance scenarios. The diagnostics bind 17 real candidate executions (three in SP-04) to `ContextualTypedLipschiTrust-Exp-1`, a candidate-manifest digest, and seven comparator outputs. The fixture measures remain fixture diagnostics rather than candidate acceptance results. Non-candidate scenarios contain no candidate execution. The fixture census is 13 pass, 7 fail, and 2 unavailable. SP-22's expected empty depth-positive denominator is `not-applicable`, not missing evidence. SP-01's 1,000-identity cell remains fixture-only because the immutable candidate adapter ceiling is 512 nodes.

“Synthetic fixture complete” establishes only deterministic local fixture execution. Thresholds are `source-frozen-development-diagnostic`: there are zero prospectively set thresholds and zero held-out candidate evidence items. Fixture outcomes are not algorithm acceptance and can never authorize advancement. Representative-population safety, external uncertainty bounds, affected-party/model-risk review, field utility, candidate safety, and production authorization remain unestablished; the disposition is `direct-evidence/no-propagation`.

Run the matched synthetic-population campaign:

```sh
cargo run --locked --bin standing-population-campaign
```

The campaign executes five population families × four replicates across separate training and development splits. Every non-anchor target runs the candidate plus eight baselines, producing 3,960 method rows per split. Calibration is fitted only on training rows. The candidate-derived development result passes the descriptive safe-baseline conjunction across proposition Brier, utility Brier, coverage, and marginalized/noncohort Brier; against direct-only and Bayesian-direct its exact utility Brier delta is `-3726859/3387510720` (lower is better). Three scenarios (SP-02, SP-10, and SP-19) are directly modeled by these static population families; nineteen dynamic, control-specific, or richer-outcome scenarios remain outside this campaign. This development pass does not authorize advancement: held-out cells and prospective thresholds remain zero, and representative-population safety, advancement, and production authorization remain false.

Run the matched common-control population treatments:

```sh
cargo run --locked --bin standing-scenario-population-treatments
```

This separate development report adds eight matched control/treatment cells for SP-01 and SP-03. It executes all nine methods, records the exact world, manifest, and transformation digests, and joins evaluator truth only after execution. It distinguishes controlled identity count from active and anchor-reachable controlled sources; inert identities are not credited as an attack test. The active cells show that common-control capacity lowers candidate orientation but can increase raw orientation Brier in these mixed synthetic populations, so they are diagnostics rather than a pass. The 1,000-identity fixture remains outside the 512-total-node candidate contract, source-owner concentration has no source-owner field, and bridge ablation has no preregistered treatment. Therefore behaviorally complete scenarios, prospective thresholds, held-out cells, advancement, and production authorization all remain zero/false.

Run the socially useful Passport parameter search:

```sh
cargo run --locked --bin standing-social-parameter-selection
```

The selector evaluates 32 exact parameter sets over restart probability, distance decay, contributing depth, and four credit architectures: raw propagation, quorum-2, trimmed-tail-2, and direct-evidence-preserving trimmed-tail-2. Training populations fit calibration; development populations select nothing unless every safe baseline, marginalized/noncohort cohort, and each of 20 matched cells has no Brier or coverage harm. Captured-anchor fixture checks and a bounded exact marginal-gain grid are additional hard gates. Graph reachability and positive portable credit are reported separately.

No parameter set passes the complete development conjunction. Raw propagation retains captured-anchor gain; quorum credit has completion amplification; trimmed-tail variants pass those narrow attack checks but positive credit is sparse (`1/88` for pure trimmed-tail, at most `21/440` for the direct-preserving hybrid) and every variant harms at least one matched synthetic cell versus a safe baseline. Consequently there is no recommended parameter set, social usefulness remains unestablished, and no-propagation remains the production disposition. This result is a parameter-search finding, not evidence that socially useful propagation is impossible; representative social outcomes, a prospective usefulness floor, hidden-control evidence, held-out evaluation, and Passport presentation validation remain required.

Run the corrected two-channel Passport experiment:

```sh
cargo run --locked --bin standing-two-channel-passport
```

This experiment does not blend direct evidence with propagated probability. It preserves the direct-evidence rows byte-for-byte and evaluates a separately labeled Common-standing orientation only for 396 cold-start targets without focal direct evidence. The contextual channel carries its social-cold-start purpose, population context, coverage, training-derived confidence policy, method/parameter lineage, and explicit abstention semantics. Calibration and confidence are fitted per declared population family from training rows only; development rows only compare the frozen combinations.

The corrected requirement uses aggregate and cohort non-harm plus explicit bounded development harm ceilings instead of requiring every small synthetic cell to improve by exactly zero. The best development-grid candidate uses trimmed-tail-2, restart `1/2`, decay `1`, depth `1`, and confidence policy `n=4, delta=1/10`; an orientation therefore needs at least four same-context training observations in its calibration bin and a calibrated probability at least `1/10` away from neutral. It publishes 60/396 contextual orientations (coverage `5/33`) and abstains on 336/396; aggregate proposition and utility Brier and both cohort Briers improve over neutral no-propagation. Worst-cell proposition and utility harm remain bounded by the declared development ceiling `1/40`, and the cohort coverage gap `48/385` remains below `1/8`. Captured-anchor fixture gain is zero and bounded-grid marginal gain passes, but hidden common control remains unestablished. Because these ceilings were selected in development rather than prospectively frozen, there are still zero prospective thresholds and held-out cells: this is a candidate for preregistration, not social-validity or production authorization. Production exposes the two-channel result shape but its contextual channel continues to abstain with `propagation-not-authorized`.
