# Mathematical and contract audit

Reviewed snapshot: HEAD `294c4724462ac0d54a7b25e5b5a1e112a37dc86b`, including the working-tree files. This is an audit and remediation specification; no application source was changed. Exact coverage is in `coverage-math.txt`.

The elementary engine arithmetic is coherent: BigRational operations are exact, observation sums widen both u32 counts before addition, affirmative support requires a strict majority, identical observations collapse and conflicting observations refuse, and roster grouping counts the whole roster. Attribution conserves each terminal's nonnegative atom mass exactly. Those facts do not validate the executor's claimed provenance or the statistical candidate. Concrete gaps below prevent an assurance claim that all mathematics and lifecycle contracts are sound.

Exposure matters. MATH-01 is reachable through authenticated operator artifact ingestion and subsequent attribution/scores, although artifacts explicitly remain quarantined. The Phase 4 reliability and Phase 5 room projection functions are exported library candidates with no current production consumer/API activation path. MATH-02 through MATH-11 concern these candidates or their contract APIs; they must be fixed before activation, but this report does not claim they currently issue public production reputation scores. Statistical model calibration, real-world independence, and propagation invariance need evidence beyond code tests.

## Findings and remediation contracts

### MATH-01 — Artifact binding accepts inconsistent provenance and restart weights

Priority: high. Confirmed structural validation defect, operator runtime/quarantined artifact path. Source: `engine/ratahq-engine/src/execution.rs:240`, especially 259-318; validation at 215-227 and 323-355. Callers: `engine/ratahq-api/src/lib.rs:289`, `engine/ratahq-store/src/memory.rs:534`; PostgreSQL calls the same binding function.

`verify_binding` checks the set of anchor names, but not the normalized values against manifest raw weights. It scans only node atoms, leaving sink hops unchecked against the manifest. For node hops it checks that each edge exists and that principal/budget strings match, but it does not check hop continuity, origin anchor, final terminal, or equality of hop control disposition with the manifest source. Principal budget sink amounts are never checked for nonnegativity or accounting consistency.

Trigger: use a valid stored manifest with equal raw anchor weights; submit a normalized artifact vector of 9/10 and 1/10 instead of 1/2 and 1/2. It passes the set/positive/sum checks, and `anchor_relative_scores` divides by the altered weights. A sink atom may similarly carry a complete-looking hop on a nonexistent edge. Disconnected node hop chains and invented non-unknown control dispositions pass. These are mechanical contradictions of supplied inputs, separate from the expressly unsolved question of executor truthfulness. Arithmetic totals can conserve while attribution lineage is false.

Minimal remediation: compute expected normalized manifest weights with checked encodability; compare exact values. Reuse one hop-binding validator across node and sink atoms, and verify endpoint continuity and origin/terminal semantics under an explicit sink convention. Bind source control disposition to the manifest. Define and enforce the budget sink accounting equations the executor actually guarantees; at minimum reject negative amounts. Do not add an undocumented global mass=1 assumption: terminal accounting currently permits partial artifacts, and the executor contract must decide that separately.

- [ ] MATH-01a: Stored artifact ingestion rejects mismatched anchor weights, nonexistent sink edges, disconnected chains, wrong origin/final node and false control dispositions; valid multi-hop/node/sink fixtures still work. Test both memory and PostgreSQL adapters through their normal ingestion interfaces.
- [ ] MATH-01b: Budget sink nonnegativity and declared conservation equations are enforced, with one negative test per equation and a valid clipping fixture.
- [ ] MATH-01c: CLI commands distinguish standalone bookkeeping from verified manifest binding; output/documentation must not imply an unchecked digest was authenticated.

### MATH-02 — Trial precommitment requires knowing the future adjudicated result

Priority: high. Confirmed temporal contract contradiction, internal reliability candidate. Source: `engine/ratahq-service/src/reliability_derivation.rs:157` and 565-573. Test construction: 1407-1507 and `refresh_trial_commitment` at 1538.

The declaration digest includes the exact assessment, outcome and resolution content digests. The assessment must already carry that declaration digest as a protected reference, with ingestion strictly before the outcome occurs. Resolution content includes the future corroborates/contradicts bearing, justification, actor and timestamps (`evidence_contracts.rs:472`). An honest assessor cannot precommit those exact unforeseeable bytes. Fixtures construct all three records first and retrofit the declaration into the earlier assessment's references; they never exercise the required chronological workflow.

Impact: ordinary prospective trials cannot become eligible. A staged predetermined result can satisfy the shape, so the check demonstrates prior knowledge of the result rather than prior commitment to an assessment protocol.

Minimal remediation: split a prospectively registered eligibility/protocol commitment from a later resolution linkage. Precommit the assessment identity, context, outcome type, dependency, interpretation and censoring/maturity rules. Bind the later authenticated outcome/resolution to that immutable registration without making their future content part of the original commitment. Persist the registration with a trusted ingestion timestamp.

- [ ] MATH-02a: A chronological durable test registers a trial before its outcome exists, ingests the outcome and independent resolution later, and derives successfully without modifying historical references.
- [ ] MATH-02b: Post-outcome registrations, changed outcome interpretation, swapped resolution linkage and edited past commitments refuse. Both favorable and unfavorable unforeseen results pass the valid path.

### MATH-03 — Independent terminal clusters ignore available dependency and control facts

Priority: high before candidate activation. Confirmed omission of existing evidence, not a claim that hidden collusion can be inferred. Source: `reliability_derivation.rs:491`, 559-563, 631-637, 655-709, 738-741; authority dependency contract in `evidence_persistence.rs:247` and 856-917.

The only roster lookup is the assessed source's control group. The resolver is required to have a different literal handle from assessor/outcome actor, but their known common-control groups are never compared. Clusters key on `(the single source control group, canonical_dependency)` and ignore all `authority.independence_dependencies`. Every trial for one key necessarily contributes the same source group; consequently `source_control_groups.len() > 1` is unreachable, and reported distinct controls/max share are always 1/1 when any trial survives. Calling these independently resolved clusters overstates what was established.

Trigger: two differently named upstream facts both declare the same already-grounded dependence, or resolver/assessor have different handles assigned to the same established roster control group. With all caller flags true they remain eligible and separate. Persisted authority checks only ground dependency IDs and enforce purpose/conflict disjointness; they do not solve this derivation omission. The so-called reciprocal cap is a single global minimum over all trials, with no reciprocal partition input. The ring test at 2155 changes a scalar cap and creates distinct dependency names; it does not build or challenge a reciprocal graph.

Minimal remediation: define the statistical sampling unit and authoritative terminal/resolution control requirements. Collapse connected known dependencies and known common control before counting independent support. Unknown terminal independence must abstain. Either derive and freeze reciprocal/principal partitions or restrict/rename the candidate to the single aggregate cap it actually implements. Preserve disclosed limitations for genuinely unobservable collusion.

- [ ] MATH-03a: Shared declared dependency chains collapse transitively; different IDs cannot inflate effective cluster count when dependence is already recorded.
- [ ] MATH-03b: Same-controller aliases cannot adjudicate one another into independent support; unknown resolver/outcome continuity follows a documented abstention rule.
- [ ] MATH-03c: Tests construct genuine independent and reciprocal/control-coupled fixtures, vary each actual group cap independently, and assert conserved per-group allocations and effective sample size.

### MATH-04 — Maturity coverage compares different units and depends on declaration order

Priority: medium. Confirmed calculation defect, internal candidate. Source: `reliability_derivation.rs:511-534`, 660-674 and 714-727.

The denominator counts active mature assessment rows, while the numerator counts mature deduplicated dependency clusters. Two fully resolved copies sharing one dependency give 1/2 coverage and one unresolved assessment even though both records are resolved. Assessments from the same source/context/meaning/direction but unrelated protocols/outcome types enter the denominator because the required eligibility coordinates are not represented in that scan. Mature status is inserted only on the first occurrence of a cluster; if its first declaration is immature and a later equivalent declaration is mature, the latter cannot update it. Reversing declarations can therefore change coverage and publication.

Minimal remediation: derive one predeclared eligible-trial population at the cutoff, deduplicate it under exactly the same unit as the resolved numerator, and establish maturity at the unit level independently of iteration order. Keep real unresolved units visible. Define how withdrawals/corrections after the cutoff affect current authority versus historical coverage instead of silently treating the current active-only rows as the original trial population.

- [ ] MATH-04a: Duplicate/copy/permutation metamorphic tests preserve coverage, unresolved count and publication; a fully resolved eligible population reports exactly 1.
- [ ] MATH-04b: An unrelated protocol/outcome family has no effect; one genuine eligible unresolved mature unit changes the denominator exactly once.
- [ ] MATH-04c: Mixed mature/immature declarations for one dependency have an explicitly defined, order-independent result.

### MATH-05 — Decimal rounding does not prove conservative Beta/Wilson enclosure

Priority: medium numerical correctness; required before presenting guaranteed conservative intervals. Confirmed Beta counterexample plus Wilson assurance gap. Source: `reliability_derivation.rs:1094-1261`; tests 1736-1814 and 2212.

The code bisects a floating approximation to the CDF, then floors/ceils its result. The approximation has no certified error bound; continued-fraction exhaustion at 256 steps returns a number without reporting convergence. Decimal rounding alone cannot establish that the true quantile lies inside the rounded interval. Existing coarse-vs-fine tests compare the same evaluator with itself. Closed-form tests cover only two benign distributions. Wilson's implementation matches the usual algebra, but its test checks only positivity, not enclosure/accuracy across accepted inputs.

Reproduced on this machine using the exact current Rust `log_gamma`, `regularized_beta` and `beta_continued_fraction` bodies and the current 128-step bisection/9-decimal rounding:

`a = 0.036525876025114006019767831284878933476580583541062182060540216`, `b = 1`, `p = .975` gives `low=0.49999999999999895`, rounded upper `0.5`. The independent Beta(a,1) closed form follows directly from CDF `x^a`: `Q(p)=p^(1/a)`. Python Decimal at 110 digits gives `0.500000000000000000000000000000000000000000000000000000000000005389610875299...`, strictly greater than the published upper endpoint. This is a tiny discrepancy, not evidence of a large real-world score error, but it disproves the claimed enclosure guarantee. It is reachable within parameters: strength=1, documented baseline=a, one unfavorable trial capped at a yields posterior Beta(a,1); central tail=1/40 is allowed.

Minimal remediation: choose an evaluator with controlled error or certified interval arithmetic, and widen to a provable bracket before outward decimal rounding. Make failure to converge/nonfinite intermediate arithmetic a typed refusal. Bound the admitted parameter domain to the validated numerical domain. Avoid promising cross-platform bit identity from platform floating transcendental functions without an explicit supported-build contract.

- [ ] MATH-05a: Independent high-precision oracle checks across the full allowed domain establish lower <= true quantile <= upper, including this grid-boundary case, extreme baselines, fractional caps and concentrated posteriors.
- [ ] MATH-05b: Wilson lower-bound fixtures cover zero/all successes, zero trials, small z² and permitted extremes, with independent references and exact promised error limits.
- [ ] MATH-05c: Forced nonconvergence and nonfinite intermediate cases refuse; the implementation's guarantee and uncertainty wording match what is actually proven.

### MATH-06 — Candidate outputs violate the Rational encoding closure contract

Priority: high for replay/serialization correctness, internal candidate. Source: `reliability_derivation.rs:755-768`, 822-877 and `room_moderation_projection.rs:394-534`; contrast `engine/ratahq-engine/src/rational.rs:12-16,48-57,171` and engine attribution/revocation guards.

Inputs accept at most 64 digits in each rational component, but Rational serialization does not enforce that cap. Engine-derived outputs explicitly check `is_encodable`; reliability and room projection do not. An admitted neutral prior of strength 2 and one favorable trial with individual cap `1/(10^64-1)` yields posterior `(1+cap)/(2+cap) = 10^64/(2*10^64-1)`. Both numerator and denominator have 65 digits. Other caps can be 1, support floors 0, mature floor 0 and interval-width limit 1, all accepted. The mean is emitted in a published snapshot, which the same serde parser cannot read back.

Independent exact Fraction diagnostic executed: accepted cap denominator digits=64, posterior numerator digits=65, posterior denominator digits=65. This is an algebraic reproduction, not a separately executed public async service call. Room group scaling/products expose the same missing closure guard; the concrete counterexample here is the reliability posterior.

Minimal remediation: enforce canonical encodability on every derived rational crossing the snapshot/projection boundary, including diagnostics and nested fields, or formally expand/version the wire contract with resource bounds. Return `ArithmeticUnavailable` consistently when the chosen wire format cannot represent an exact output. Do not silently round exact means or cap allocations to make serde pass.

- [ ] MATH-06a: Derivation with the exact cap above either returns typed refusal or produces a versioned parseable result; successful snapshots and projections round-trip through their own parsers and replay exactly.
- [ ] MATH-06b: Property tests cover coprime large components, sums/products/divisions, multiple overlapping groups and all derived rational fields, with no unparseable success value.

### MATH-07 — Expired individual mappings remain usable through an active set

Priority: high contract integrity before candidate activation. Confirmed. Source: `context_contracts.rs:427`, 574-600 and 757-790.

MappingSet admission checks each mapping's lifetime at that instant, but ContextDescriptor admission later rechecks only the set lifetime. Room dependency containment likewise checks the set, not the selected mapping. Admit a set at t=1000 whose set expires at 1500 and selected mapping expires at 1100; the same checked set can declare a context at t=1200. A room can claim expiry 1400 even though its actual mapping authority ended at 1100.

Minimal remediation: at descriptor use, recheck each referenced mapping's active window. At room admission, require the room lifetime be contained in the selected mapping window as well as set/pack windows. Preserve the checked-wrapper point-in-time limitation; a previously admitted wrapper does not freeze lifecycle authority.

- [ ] MATH-07a: Admit a mapping/set before expiry, reuse after individual expiry but before set expiry, and assert refusal. Test exact expiry boundary and future-effective entries.
- [ ] MATH-07b: A room cannot outlive any selected mapping; a shorter-lived room with the same valid references still admits.

### MATH-08 — Mapping incompatibility conflates concept names from different packs

Priority: medium, confirmed false refusal. Source: `context_contracts.rs:410-481`, helper 864-875; current test at 1397 onward uses one shared pack.

MappingSet groups relations by an unordered pair of bare concept IDs. That is correct within a single pack but loses namespace identity across packs. With source pack A and target pack B both containing x and y, `A:x -> B:y (Incompatible)` and `A:y -> B:x (ExactEquivalent)` concern different concept pairs; they are currently grouped as `{x,y}` and the whole valid mapping set refuses. The existing symmetry test covers A=B and masks the cross-pack distinction.

Minimal remediation: use endpoint keys containing pack ID/version and concept ID, then make the full endpoints unordered for symmetric incompatibility. Keep genuine reverse conflicts within the same namespace refused.

- [ ] MATH-08a: Cross-pack overlapping local IDs above admit; a true reverse incompatible/equivalent pair within the same pack still refuses. Include differing versions of one pack.

### MATH-09 — Stewardship eligibility is detached from source, context and cutoff

Priority: medium, internal candidate; current numeric bonus is zero. Source: `reliability_derivation.rs:1061-1091`, call at 805; snapshot lineages at 576-586 and 836.

`stewardship_summary` checks only declared digests, active status and caller `outcome_supported`. It does not receive the reliability key or cutoff, verify subject/actor/context, prove the outcome relates to the evidence, exclude post-cutoff records, or use constructive_kind. Any two unrelated active records can become an eligible stewardship record for another source's snapshot. These records are also absent from `input_records`, although replay_input retains the declarations and the full ledger manifest binds the cut.

Impact is currently incorrect descriptive eligibility/lineage, not an inflated numeric influence score: bonus and ceiling are explicitly zero. This distinction must remain until a justified stewardship model exists.

Minimal remediation: either emit no affirmative stewardship eligibility while disabled, or implement a source/context/cutoff-bound authenticated linkage and record all consumed evidence in lineage. Treat current caller booleans as declarations requiring support, not proof.

- [ ] MATH-09a: Unrelated-source, wrong-context, unrelated-outcome, post-cutoff and stale/withdrawn evidence cannot appear as eligible stewardship. Positive fixtures prove the actual supported relationship.
- [ ] MATH-09b: Every consumed stewardship evidence/outcome digest is represented in snapshot lineage; zero-bonus and no-double-count constraints remain enforced.

### MATH-10 — Accepted configuration and build labels promise semantics they do not implement

Priority: medium maintainability/reproducibility gap, internal candidate. Source: `reliability_derivation.rs:36-100`, 889-1032, 1043-1050; computation 755-801.

`LeaveOneSourceOut` and `DocumentedContext` both use the same caller-supplied scalar baseline; no other-source population or derivation is supplied. `exact_context_fallback`, `maximum_context_count` and `drift_shutdown_limit` are accepted/digested but do not govern the calculation. Matching always requires exactly one context. `calibration_delta_from_baseline` is merely absolute posterior-mean minus prior baseline, not observed calibration error. Build identity contains method ID, package version, OS and architecture, so different code/toolchains/dependencies sharing those labels produce the same alleged code identity. Replay equality checks current code, not identification of the original code.

Minimal remediation: narrow the public candidate parameter schema to implemented behavior, or implement each mode with explicit inputs. Rename the baseline-distance diagnostic so it cannot be confused with empirical calibration. Define whether drift control is an external caller obligation and encode/test that boundary. Bind a reproducible source/build artifact digest plus numerical implementation version where exact replay is promised.

- [ ] MATH-10a: Every accepted behavior-changing parameter has a differential test showing its specified effect, or its unsupported value is refused/removed in a versioned schema.
- [ ] MATH-10b: Build lineage distinguishes source/build changes and documented supported targets; comparison reports do not call baseline distance empirical calibration.

### MATH-11 — In-memory evidence contract API can reset terminal lifecycle state

Priority: medium library boundary risk, not confirmed live durable ingestion exploit. Source: `evidence_contracts.rs:815-948`, 950-986 and 1214-1237; test 2653 onward.

UnifiedEvidenceLedger keys records solely by typed record ID. A new delivery key/epoch/tenant with the same record ID unconditionally inserts a fresh Active state. `resolve` also ignores DuplicateDelivery and always inserts Active. A withdrawn or erased record can therefore be reset through this publicly exported in-memory API, clearing the re-entry counter. Existing delivery-identity tests explicitly reuse one record ID across epochs and tenants, but assert only dependency count.

The persistence reviewer confirmed durable admission rejects existing record IDs at the store and exits on duplicate delivery before resolution insertion, neutralizing the direct live path. This finding remains a real mismatch between the reusable public contract API and its advertised lifecycle/idempotency semantics, with risk to future direct callers. It must not be reported as a current durable erasure bypass.

Minimal remediation: make the prototype admission ledger crate-private/rebuild-only if it is not a supported API, or enforce immutable record identity and tenant scoping before delivery mutation, and return unchanged state for duplicate resolution delivery. A rejected insert must not consume delivery identity.

- [ ] MATH-11a: Withdraw/erase a record, then retry same record ID under a fresh key/epoch/tenant; the chosen API refuses or isolates the tenant and preserves lifecycle/counters.
- [ ] MATH-11b: Duplicate resolution delivery cannot reactivate a disputed/withdrawn resolution. Durable store protections remain covered.

## Additional assurance limits and rejected hypotheses

- No zero-denominator overflow was found in support-edge construction: u32 operands widen to i64 first; the canonical observation check rejects 0/0. `Rational::new` and `/` can panic on zero by API design, but reviewed calculation sites establish positivity or use checked division. The existence of these methods alone is not a finding.
- Public wire structs, scalar IDs and known limitations are not automatically vulnerabilities. Receipt authenticity uses strict Ed25519, policy fingerprints prevent cross-policy reuse, replay collapses by content, and authority groups rather than issuers count toward admission. Identical verification keys in different groups and hidden alias collusion remain an explicitly documented operator-configuration trust boundary; no undisclosed attack was asserted from that fact.
- `Admission::into_subject_control` can convert a constructed/deserialized result under another policy. Current callers derive and convert together; this is an API-hardening opportunity, not a confirmed route bypass. If those values ever become authority inputs, separate validated domain objects from serializable reports.
- Revocation designation removal and exact anchor-relative division are correctly implemented for the stated inputs. Fixture construction assumes contributions rescale; tests do not prove a propagation theorem. No executor is shipped by this crate, and the module itself admits that limitation.
- Bounded caps prevent a source's total effective evidence exceeding the configured aggregate minimum. They do not, by themselves, prove Bernoulli independence or that fractional pseudo-count Beta posteriors have calibrated coverage. Those are model-assurance obligations after MATH-02/03 establish a coherent trial population.
- Current-state replay is an explicit current-truth contract. This report does not call failure to replay an obsolete manifest a bug. However, projections label snapshots as prior based on caller epoch/cutoff while current roster/lifecycle state is consumed. Before real event weighting, define immutable historical freeze semantics so changes after a claimed freeze cannot masquerade as knowledge available before voting. The current exported API has no trusted freeze receipt or historical-cut input; this remains an activation gate, not evidence of an already active voting exploit.
- Tests named `invariant_9_favorable_and_adverse_never_cancel`, `invariant_10_missing_evidence_is_abstention_not_adverse` and `invariant_11_unapproved_context_transfer_refuses` mostly construct/check a value or enum. They do not execute adversarial derivation paths. The first-class comparator test manually constructs its mean. Replace these assurance claims with causal tests over real chronological ledger cuts as part of the associated gates, rather than merely adding more named tests.
- `serde_json::to_vec(...).unwrap_or_default()` in infallible-in-practice concrete serializers was not treated as a currently reproducible digest collision. Removing silent fallbacks is a reasonable focused hardening step if errorful serializers are introduced; do not confuse lint/style preferences with observed faults.

## Verification and handoff

All assigned files were fully read; totals were remeasured with wc before writing coverage. Parent owns the fresh workspace check log; this leaf does not claim to have run a separate Rust test suite. The numerical diagnostics above were actually executed; their output is retained in `math-numeric-probe.log`. The probe script itself (`math-numeric-probe.py`) extracted the pre-fix `log_gamma`/incomplete-beta bodies from source and was retired on 2026-09-05 when MATH-05/06 replaced that code with certified closed forms and encodability guards; the independent Decimal(110) quantile it computed is now pinned in `remediation_math_05_tiny_upper_bound_encloses_independent_decimal_oracle`. It was a defect witness, not a remediation pass criterion. Findings were challenged against tests and ingestion callers; durable neutralization and current candidate boundaries are explicitly recorded.

Remediation order: MATH-01 protects an existing operator path. For candidate promotion, resolve MATH-02 trial chronology and MATH-03 sampling units before tuning statistics. Fix MATH-04/05/06, then MATH-07/08 context authority, MATH-09/10 descriptive/schema integrity and MATH-11 API coherence. Keep production activation withheld until the relevant gates pass. Pure refactoring should follow behavioral fixtures so simplification cannot erase the documented refusal boundaries.

Each checkbox above is intentionally unchecked: it describes future remediation, not work accomplished by this audit. A remediation agent must add actual runnable `CHECK`/`EXPECT` pairs for the new regressions and record commands, exact nonzero test counts and evidence; `cargo test <missing-name>` succeeding with zero tests is not acceptance. Audit completion is separately tracked in `gates/math.md`. This report is not ISO certification or proof of absence of further defects.
