# Research computation audit

This leaf fully reviewed 29 computation-source Rust files (13,539 lines), fully read 13 integration-test files, and inspected explicit ranges plus test declarations in eight historical research-spike test files. The separate custody/replay leaf owns the successor, replacement, and two-channel files and 14 remaining integration-test files. `coverage-research.txt` records every source/test disposition, including two custody-source files read before the partition. No source was changed and no experiment, test, protected state, or production action was executed by this leaf.

The four confirmed defects below affect research libraries and local tools. None is established as a vulnerability in the active production service. The parent reported 50 passing tests across six safe contract suites and passing dependency advisories; those results do not exercise these newly identified edge conditions and are not this leaf's own execution evidence.

## Confirmed defects

### RESEARCH-01 — P2: Exact rational output can violate its own decoding contract

Exposure: local research oracle and comparator artifacts, including public library callers. ISO-oriented dimensions: reliability, maintainability.

Evidence: `experiments/standing-propagation-oracle/src/rational.rs:85` rejects more than 64 digits per integer component; `:144` serializes the unrestricted result of arbitrary-precision arithmetic without checking those same bounds. `src/oracle.rs:482` multiplies three input factors and retains the result in the output routes; `:78` serializes the full artifact successfully. Comparator outputs use the same rational type.

Reachable trigger: a valid small manifest can contain two factors equal to 1/10^63. Both encoded denominators fit 64 decimal digits, but their exact product has denominator 10^126, which has 127 digits. With affirmative strength one, the product becomes the serialized retained route weight. The serializer accepts it, whereas deserializing that same artifact rejects the rational. No large graph, long run, or protected execution is necessary for this representability mismatch.

Impact: successfully emitted JSON is not necessarily replayable through the crate's own types. Artifact production may finish before downstream validation/import fails. This is a format-closure defect, not an arithmetic rounding defect.

Challenge: parser tests at `src/rational.rs:197` cover canonical grammar, input caps and a small round trip, but not arithmetic growth. Input bounds alone cannot bound exact products, normalized sums, clipping ratios or iterative denominators. The fixed small synthetic fixtures may remain representable; this does not establish that any preserved artifact is currently corrupt.

Minimal remediation: enforce the documented rational encoding bound before successful artifact serialization, returning a typed resource/encoding error; alternatively version a distinct output format with an explicit larger, bounded decoding contract. Do not silently round exact quantities or merely relax the input cap. A shared arithmetic/encoding boundary can prevent the duplicated engine/research implementations drifting again.

Regression acceptance: arithmetic-derived values just below, at, and above the encoding boundary must either round-trip exactly or fail before an artifact is declared successfully produced. Include the composed edge-factor path and a comparator output, not only direct parser examples.

### RESEARCH-02 — P2: A declared common-control group can receive several independent budgets

Exposure: direct calls to the legacy research `execute(&Manifest)` seam and `standing-oracle` input files. ISO-oriented dimensions: reliability, security of declared input invariants.

Evidence: `src/oracle.rs:184` enforces one budget key per influence principal, and `:196` one class per budget key. For `KnownCommonControl`, `:216` delegates to `require_group_fields` at `:932`, which checks only nonempty group/epoch and the required class. No map enforces one budget key per declared control group. `apply_principal_budgets` at `:596` groups exclusively by `route.budget_key` and grants each key its class budget.

Reachable trigger: two different influence principals declare the same common-control group and epoch, but each uses a different budget key. Keep their edge accounting consistent with their own source nodes. All listed validation rules pass, and each distinct key receives the full common-control budget. The same structural issue applies to provisional and authorized-opaque grouping variants. It does not require falsely asserting independence: the shared controller is already explicitly declared.

Impact: the raw research oracle can compute outputs inconsistent with its stated shared-control budget model. Repeated distinct principals can multiply the group's total allocated capacity. This is not a demonstrated attack against the service's authenticated authority path.

Challenge: `tests/oracle_contract.rs:355` tests splitting one *principal*, which does not catch splitting one *group across different principals*. Its helper at `:20` constructs group keys from budget keys, making this inconsistency difficult to express accidentally. The newer gameplay adapter at `src/gameplay_candidate.rs:236` sets both group and budget from the production authority's canonical result, so that path already prevents the described trigger. Historical research adapters also explicitly derive shared budget keys; those are upstream protections, not validation at the raw public oracle seam.

Minimal remediation: derive grouped budget identity from the declared, scoped control identity, or reject inconsistent mappings before route construction. Preserve deliberate epoch/scope semantics; do not require a literal group-key string to equal a prefixed budget-key string when valid adapters use prefixes.

Regression acceptance: two distinct principals with the same declared group cannot obtain two budgets even when caller-supplied budget keys differ. Cover common, provisional and opaque variants, input permutation, and the existing canonical adapter output.

### RESEARCH-03 — P2: Gameplay envelope validation panics on a one-element execution vector

Exposure: public research `gameplay::validate_envelope`, which accepts deserialized reports. ISO-oriented dimension: reliability.

Evidence: `src/gameplay.rs:470` rejects an empty `candidate_executions` vector or invalid members, but `:481` immediately indexes member one. `validate_envelope` at `:257` calls this report validation before checking the report digest. Aggregate count fields at the start of validation are compared with constants; actual per-scenario execution cardinality is not first checked.

Reachable trigger: retain one otherwise valid execution in a scenario from a canonical serialized report and leave the top-level counts unchanged. The vector passes the nonempty/member checks and indexing `[1]` panics in both debug and release builds. A stale digest does not save the path because the digest check occurs later.

Impact: malformed research evidence terminates the caller instead of producing the promised typed invalid-report result. This finding does not claim any authority escalation or accepted forged report.

Challenge: `tests/gameplay_contract.rs:50` exercises the empty-vector case, swapped scenarios, malformed hashes and comparator content changes. It does not test exactly one execution. Normal generation does construct the intended pair/triple, so generated reports do not inherently hit the panic.

Minimal remediation: validate exact expected execution cardinality and recompute the total census before accessing members; obtain control/treatment through checked access. Preserve SP-04's additional assurance execution explicitly.

Regression acceptance: empty, one-element, extra-element and inconsistent-census reports return errors without unwinding. Canonical pairs and the intended three-execution case still validate. Run this against deserialized copies of existing development fixtures; no held-out campaign is required.

### RESEARCH-04 — P2: Malformed world values can panic before returning validation errors

Exposure: public research `WorldArtifact` methods on caller-created/deserialized values. ISO-oriented dimension: reliability.

Evidence and triggers: `src/experiment_world.rs:416` adds unrestricted `u32` evidence fields while checking whether their sum is one. A malformed present record with a sum beyond `u32::MAX` panics in overflow-checking builds before returning `Err`. Separately, `comparator_input` at `:477` checks endpoint membership but uses `Rational::new(1, anchors.len() as i64)` at `:508`; an empty anchor collection reaches the constructor's explicit nonzero-denominator assertion at `src/rational.rs:29` in all builds.

Impact: the public fallible world boundary is not total over its deserializable input. This matters to local tools and research importers. The overflowing record is not asserted to be accepted in release: the subsequent canonical-content replay at `src/experiment_world.rs:451` can reject it. Valid generated worlds have bounded binary observations and nonempty anchors.

Challenge: `tests/experiment_world_contract.rs:42` checks spec bounds and artifact tampering, but does not put overflowing values in `EvidenceRecord` or empty the anchor list before `comparator_input`. `candidate_world_adapter.rs:340` already uses `checked_add` for its separate admission path; its positive invariant does not protect callers of `WorldArtifact::validate` itself.

Minimal remediation: validate binary observation alternatives directly or use checked addition; refuse empty/invalid anchor distributions before computing weights in the comparator projection. Keep the projection's intentional independence from evaluator metadata instead of adding a full evaluator replay merely to guard the denominator.

Regression acceptance: malformed evidence sums and zero anchors return typed errors under debug and release profiles. Valid world-to-comparator mapping remains exact, and evaluator-only changes remain unable to alter the mechanism projection.

## Risks and assurance gaps

### RESEARCH-05 — P3 risk: Legacy resource limits are caller-controlled and checked after allocation

Exposure: local research CLI/library; dimensions: performance efficiency and reliability. `src/bin/standing-oracle.rs:23` reads the complete input with `fs::read`; `standing-pilot.rs:32` and `standing-preregister.rs:23` likewise have unbounded input reads. `src/oracle.rs:122` compares graph sizes only with budgets embedded in that same manifest. During iteration, traces are expanded and cloned before `enforce_trace_budget` at `:837` checks the newly constructed maps. Identifier lengths, exact-rational intermediate sizes and total bytes retained by historical iterations have no independent ceiling at this seam.

This is a boundedness risk, not a measured denial-of-service finding: these are local tools and authority over input is normally the operator's. Newer candidate adapters have fixed node/edge/depth constants, and `bounded_artifact.rs` provides byte-limited readers elsewhere. Those facts lower exposure but do not make the raw legacy path hard-bounded.

Minimal remediation: reuse a bounded regular-file reader for legacy commands, intersect requested budgets with immutable implementation maxima, and charge trace/work/byte budgets before inserting expanded atoms. Verify maximum and maximum-plus-one cases under a bounded local resource harness. Do not run expensive or protected experiment suites just to demonstrate exhaustion.

### RESEARCH-06 — P3 methodological risk: Dense-family match identifiers do not bind matched generation inputs

Exposure: descriptive population campaign and social-selection analyses; dimension: research-model coherence. `src/population_campaign.rs:241` labels legitimate-team and reciprocal-ring cells with a common `matched-dense` match identity (`:584`), but `world_spec` at `:525` and `:529` derives their generation match IDs and seeds separately from each family label. Consequently their latent labels, anchor assignments and shared background draws are not constrained to remain equal. By contrast, `WorldSpec::matched_dense_pair` at `src/experiment_world.rs:205` deliberately retains a common seed/match ID, and `tests/experiment_world_contract.rs:164` verifies the actual matched construction.

The current within-world candidate-versus-baseline comparisons still use identical worlds for both methods; this is not evidence that their paired-method Brier deltas are wrong. The risk is treating the common match metadata as evidence of a controlled team-versus-ring contrast, or later aggregating/inferencing on that assumption.

Minimal remediation: either use the common matched generation key for a prospectively versioned dense-family experiment, or give unrelated family draws distinct match IDs and explicitly describe them as unpaired. Preserve frozen historical reports. Regression acceptance must compare shared latent labels, anchors, cohort membership and intended background topology for any pair advertised as matched; row-count/replay tests alone are insufficient.

### RESEARCH-07 — P3 maintainability/performance risk: Gameplay executes candidate results that it discards

`src/gameplay_scenarios/attacks.rs:342` and analogous scenario builders attach a real development execution; `gameplay_scenarios/mod.rs:139` runs those builders and then `:150` replaces each entire execution vector with fresh matched executions. For example SP-04 first computes three executions in `attacks.rs:580`, then discards them when constructing its final matched set. The report's 45 stored executions therefore do not describe all work performed.

This duplication adds avoidable work and couples report generation to preliminary runs that are absent from the final lineage; an error in a discarded run still aborts the report. No latency percentage or measured cost is claimed. Private legacy SP-21/22 routines at `release.rs:434` and `:578` add further obsolete code, but their mere presence is not a correctness finding.

Minimal remediation: construct fixture evidence and matched candidate executions once, at one owner boundary, after preserving any intended independent checks. Acceptance: instrumentation of development-only generation shows each report-bound execution is performed once, and final canonical report bytes/taxonomy remain unchanged unless deliberately versioned.

### RESEARCH-08 — Assurance gap: Synthetic conformance does not prove empirical privacy, fairness or deployment safety

`src/gameplay_scenarios/outcomes.rs:838` creates SP-17 probes whose visible, timing and error outputs are fixed constants; the reducer therefore tests fixture bookkeeping rather than measuring observable differences in the production system. `release.rs:878` creates fixed SP-21 postings and tests their grouping/partition invariants; it is not a production evidence-to-ledger integration test. Historical test-side admission/roster/credit implementations explicitly declare their synthetic and assumed-authenticity boundaries. In particular, `tests/control_evidence_admission_contract.rs:12` starts after authenticity verification and implements no cryptographic verification.

These limitations are largely disclosed correctly: gameplay outputs set real-population and advancement authorization false; population and parameter-selection reports remain descriptive; held-out execution is separated; captured-anchor and hidden-control limitations are preserved. Do not turn existing passing fixture counts into production assurance or empirical model validity. A new externally authorized evidence program is required before making such claims; no new external experiment is authorized by this audit. Acceptance for any future promotion should identify the real system under test, independent outcomes, fixed estimands, custody, and observed failure/reversion behavior rather than reusing these fixture labels.

## Mathematical and architectural challenge notes

- The raw oracle's nonnegative dependency max/allocation and principal scaling preserve a sub-stochastic transition matrix. Given positive restart probability and budgets/decay at most one, its stated contraction factor is strictly below one (or zero for the anchor-only case). Coordinate clipping is non-expansive. The iteration's exact node-plus-sink and anchor-origin/depth-positive reconciliation is coherent for the inspected recurrence. This is a source derivation, not an external proof certification.
- The residual bound uses `c * delta_L1 / (1-c)`. The epsilon stop intentionally tests successive-iterate delta, not that residual bound; `tests/oracle_contract.rs:299` explicitly tests early delta-based stopping. Without a contrary epsilon contract, this is not promoted to a defect. Depth-zero residual zero is initialization metadata, not a validated convergence result.
- Comparator direct evidence, Bayesian smoothing, arithmetic aggregate, finite-step PPR dangling redistribution, and bounded simple-path product agree with the inspected exact examples. Bounded path charges expansions before inspecting even later-rejected edges, and has a fixed ceiling; an alleged unbounded DFS was rejected after reading both source and exact-cap tests.
- Trimmed-tail credit is total contribution minus the largest positive contribution for the selected two-source rule. Holding existing contributions fixed, adding nonnegative mass increases this value by between zero and the added mass. That local bound does not prove safety when anchor normalization, control knowledge or upstream route weights also change. Quorum completion amplification and hidden-control indistinguishability remain explicit research limitations.
- Reachability to depth eight versus contributing depth two/four is deliberately a frozen availability estimand (`social_parameter_selection.rs:348`), not automatically a computation error. Coverage should therefore not be interpreted as the fraction with positive propagated credit.
- The legacy candidate adapter intentionally excludes latent/evaluator information and defaults its synthetic sources to independent. Current gameplay applies authenticated production-control derivation after that projection. Do not generalize the legacy default into an established active-service authorization bypass.
- Exact hashing/canonical ordering establishes repeatability and binding, not authenticity, independence, truthful evidence, calibration in a real population, or ISO certification.

## Handoff and improvement pass

Prioritize RESEARCH-01 through RESEARCH-04 for small defensive library changes and regression tests. Handle RESEARCH-05 through RESEARCH-07 as bounded, version-aware research maintenance. Keep RESEARCH-08 as an explicit promotion constraint. None authorizes rerunning frozen held-out campaigns or changing historical preregistrations/results.

The final challenge pass checked each defect against upstream adapter protections and existing tests, separated debug-only overflow from all-build panics, rejected unsupported production-exposure claims, and changed dense-family mismatch from an asserted faulty metric to a precisely bounded methodological risk. Coverage counts were remeasured from disk. Source-only findings have no newly executed reproductions; that verification limitation remains explicit.
