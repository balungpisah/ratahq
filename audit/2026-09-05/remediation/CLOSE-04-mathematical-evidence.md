# CLOSE-04 — Mathematical guarantees: independent evidence over the admitted domain

Status: **uncertified candidate (1.3.1 retain, 2026-09-07)**. Exact-arithmetic, lifecycle and
encodability properties have executable evidence and an independent reviewer (OpenAI Codex,
review C) confirmed the decisive assertions for MATH-01, MATH-07, MATH-08 and MATH-11 and for
the research arithmetic tickets RESEARCH-01/02/04/05. On 2026-09-05 the candidate tickets
MATH-02/03/04/05/06/09/10 received behavioral regressions (listed below) that passed in the
locked real-PostgreSQL workspace run. Those regressions have **not** had an independent
numerical review. `CANDIDATE-PROMOTION-DECISION.md` retains Phase 4/5 reliability and
room-moderation stewardship. This gate records that uncertified state; it does not check the
CLOSE-04 ledger box. Arithmetic tests cannot certify model validity (RESEARCH-08 stays a
retain-quarantine decision).

## Evidence that stands

| Property | Where it is executed | Independent check |
| --- | --- | --- |
| Exact normalized weights, chain continuity, sink/control accounting bind an artifact to its manifest (MATH-01) | `engine/ratahq-engine/src/execution.rs` `remediation_math_01_*` (8) | Codex: `execution.rs:876` refuses 9/10,1/10 against equal manifest weights; pre-fix compared anchor names only. Residual: malformed matrix runs through `verify_binding`, not both adapters' ingestion. |
| Context reuse cannot outlive a mapping's validity; pack/version-qualified endpoints (MATH-07/08) | `context_contracts.rs` `remediation_math_07_*` (4), `_08_*` (1) | Codex: VERIFIED, guard-deletion counterfactual fails. |
| Raw evidence identity cannot reset a terminal lifecycle (MATH-11) | `evidence_contracts.rs` `remediation_math_11_*` (2) | Codex: VERIFIED across all seven admission methods. |
| Every emitted rational is re-parseable under its declared 64-digit schema (MATH-06, RESEARCH-01) | `reliability_derivation.rs` `remediation_math_06_*` (2), `room_moderation_projection.rs` (2), `rational.rs`/`oracle_contract.rs` `remediation_research_01_*` (2) | Codex: research side VERIFIED (no silent rounding). Service side **WEAK**: the 64-digit posterior case is masked by an unrelated `exp_positive` refusal, so the encodability guard itself is not what the test exercises. Open below. |
| Research bounds are intersected with immutable ceilings and charged before expansion (RESEARCH-05) | `oracle_contract.rs` `remediation_research_05_*` (4) | Codex found the control-group key/epoch bypass; fixed in this pass and covered by the same test. |
| Conservation identities (node + sink mass, anchor-origin + depth-positive) hold at every depth | `oracle.rs` `iterate` refuses on any inequality; exercised by every oracle contract test | Source-derived; the audit's challenge notes accept the recurrence as coherent, not externally proven. |
| Preserved Beta tail counterexample is enclosed; only closed-form Beta shapes are published, the general incomplete beta is refused (MATH-05) | `reliability_derivation.rs` `remediation_math_05_tiny_upper_bound_encloses_independent_decimal_oracle`, `_05_closed_forms_have_independent_algebraic_enclosures`, `_05_wilson_lower_bound_matches_independent_references` | The Decimal(110) quantile computed independently by the audit probe is pinned as exact rationals bracketing the returned bounds; the algebraic case checks Beta(a,1)/Beta(1,b) closed forms. Independent review of these regressions is pending. |
| Trial registration is prospective and binds every coordinate (MATH-02) | `remediation_math_02_chronological_register_before_outcome`, `_02_post_outcome_and_tampered_commitment_refuse`, `_02_registration_binds_every_prospective_coordinate_only`, `_02_unforeseen_unfavorable_still_derives` | Passed 2026-09-05 in the workspace run; independent review pending. |
| Same-controller and unknown-control terminals abstain; declared dependencies collapse permutation-invariantly (MATH-03) | `remediation_math_03_same_controller_adjudication_abstains_even_for_singleton`, `_03_unknown_terminal_control_abstains_for_each_singleton_role`, `_03_transitive_declared_dependencies_collapse_permutation_invariant`, `_03_partition_caps_vary_independently` | Passed 2026-09-05; the integration fixture in `consumer_boundary_contextual_passport.rs` had to register observer/resolver continuity to publish, which is the intended refusal. Independent review pending. |
| Coverage is order- and duplicate-invariant across maturity (MATH-04) | `remediation_math_04_duplicate_permutation_and_unrelated_population_are_invariant`, `_04_unresolved_and_mixed_maturity_are_order_independent` | Passed 2026-09-05; independent review pending. |
| Wire guard abstains on the exact 65-digit posterior before intervals; adjacent 64-digit case publishes and round-trips (MATH-06 service side, A11 contract) | `remediation_math_06_wire_guard_abstains_on_exact_65_digit_posterior_before_intervals`, `_06_adjacent_64_digit_posterior_publishes_and_round_trips`, `_06_published_rationals_round_trip_fromstr`; room: `_06_room_unencodable_product_refuses`, `_06_room_adjacent_64_digit_product_round_trips`, `_06_room_projection_rationals_round_trip` | Original result: encodability guard exercised directly; independent review pending at publication. 2026-10-19 A11 cutover: an unencodable posterior produces a valid `ArithmeticUnavailable` abstention rather than an error. Encodability and adjacent 64-digit publication remain unchanged; both cases passed in the final full PostgreSQL-backed workspace run. |
| No caller stewardship bonus; inert options removed from schema v3 (MATH-09/10) | `remediation_math_09_zero_bonus_emits_no_affirmative_stewardship_eligibility`, `remediation_math_10_schema_v3_removes_inert_options_and_build_identity_claims` | Passed 2026-09-05; independent review pending. |
| Independent numerical probe (audit witness) | retired | `audit/2026-09-05/math-numeric-probe.py` extracted the pre-fix `log_gamma`/incomplete-beta bodies and could only demonstrate the defect; it was removed on 2026-09-05 when that code was replaced. Its output stays in `math-numeric-probe.log`; its independent Decimal(110) value is pinned in the MATH-05 regression above. |

## Open under this gate (candidate surfaces, quarantined)

These stay `[ ]` in the ledger. The 2026-09-07 owner decision retains quarantine rather than
promoting. Independent review of the 2026-09-05 regressions has still not been performed.

- **MATH-02/03/04/05/06/09/10** — behavioral regressions exist and pass; independent review of
  their decisive assertions has not been performed. Reviewer questions to answer: does the
  prospective registration freeze bind outcome type and maturity rules; is the DSU dependency
  collapse exhaustive for shared controllers; are the closed-form Beta enclosures the only
  published shapes and is every other shape refused rather than approximated.

None of these are reachable from the current public consumer contract (`consumer.rs` still emits
`PropagationNotAuthorized`; Phase 5 checks guard that branch). Quarantine limits exposure but does
not make this gate complete. Further in-repo candidate repairs are not a public contract until a
replacement promotion decision exists. Only genuinely undecided statistical semantics or
admissible-domain policy require the accountable model owner; those decisions must precede tests
that encode them.

## Not established by this gate

Calibration, independence and sample-selection validity in a real population; any claim that the
Beta/Wilson enclosures are certified over the whole admitted domain; convergence of the oracle's
epsilon stop to the residual bound (the stop is deliberately delta-based, see `research.md`).
