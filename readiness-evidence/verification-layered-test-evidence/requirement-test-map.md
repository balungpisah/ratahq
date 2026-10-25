---
type: Verification Evidence
title: Requirement-threat-test map — verification / layered test evidence
description: Bidirectional map from each load-bearing engine and experiment requirement to the exact test functions that verify it and the threat or negative case each covers.
tags:
  - assurance
  - verification
  - testing
  - readiness-evidence
status: draft
normative_stability: proposed
mechanism_maturity: implemented
evidence_level: measured
---

# Requirement-threat-test map

This is the "Requirement-threat-test map" artifact required by the readiness-ledger row
**Verification / layered test evidence**, under the contract in
[verification and test evidence](../../knowledge/operations/verification-and-test-evidence.md).

Every test name below was read out of the source tree at commit `8b9585f`; none is
aspirational. The companion evidence object is `evidence.json` in this directory, and the
reproducible gate is `scripts/readiness/verification_layered.sh`.

**What this map does not claim.** A green suite is evidence about named claims under named
conditions. It is not a correctness, safety, fairness, or production-readiness claim. The
"Layer applicability" section below declares, rather than omits, the layers that are absent.

## Counting

| Scope | Test functions |
| --- | --- |
| `engine` workspace (5 crates, unit + integration) | 124 |
| `experiments/standing-propagation-oracle` contract suites (`tests/`) | 180 |
| `experiments/standing-propagation-oracle` in-crate suites (`src/`) | 16 |
| **Total** | **320** |

The engine count is the exact figure `cargo test --locked` reports from `engine/`: 67 in
`ratahq-engine` units, 4 in `ratahq-store`, 5 in `ratahq-store-postgres` units, 7 in the
DB-gated Postgres parity suite, 14 in the API shell suite, 6 in CLI units, 21 in the CLI
command suite.

## How to read a row

| Column | Meaning |
| --- | --- |
| Requirement / invariant | The load-bearing claim, in the vocabulary of the crate that owns it. |
| Threat / negative case | The adversarial or failure condition the tests deliberately exercise. Where a threat is *known unsolved*, the test pins the counterexample rather than the fix. |
| Test functions | Exact `#[test]` / `#[tokio::test]` function names in the source tree. |

---

## 1. Engine core — exact arithmetic and canonical identifiers

Owner surface: `engine/ratahq-engine/src/rational.rs`, `engine/ratahq-engine/src/domain.rs`.

Requirement: all engine arithmetic is exact arbitrary-precision rational, never floating
point; every identifier is validated at the boundary under one canonical grammar.

| Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- |
| Rational values canonicalize and survive serialization unchanged | A non-canonical or oversized numeric literal reaching the big-integer parser as a resource sink | `canonicalizes_and_round_trips`, `bounded_canonical_grammar_is_checked_before_big_integer_parsing` |
| Identifiers are canonical at construction; budget coordinates have exact formats | Non-canonical, empty, or lookalike identifiers admitted and later treated as distinct principals | `canonical_identifiers_validate_at_the_boundary`, `budget_coordinates_are_exact_formats` |

The experiments crate carries the same two rational-core tests independently
(`experiments/standing-propagation-oracle/src/rational.rs`): `canonicalizes_and_round_trips`,
`bounded_canonical_grammar_is_checked_before_big_integer_parsing`. They are separate
functions in a separate crate, not a shared fixture — the duplication is deliberate so the
quarantined experiment cannot drift onto the production numeric core.

## 2. Decided algorithm 1 — first-party control roster → disposition

Owner surface: `engine/ratahq-engine/src/roster.rs` (6 tests).

| Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- |
| A single-holder subject is known-independent and receives its own budget | — | `single_holder_is_known_independent_with_own_budget` |
| Identities sharing one controller share exactly one governed budget | Sybil budget inflation by registering extra identities under one controller | `multi_holder_group_shares_exactly_one_governed_budget` |
| Grouping is computed over the whole roster, not the requested subset | Query-scoped grouping that hides co-control by asking narrowly | `grouping_counts_the_whole_roster_not_the_requested_subset` |
| A subject absent from the roster refuses the whole request with its reason class | Silent default to "independent" for an unknown subject | `absent_entry_refuses_the_whole_request_with_the_reason_class` |
| Empty and duplicate requests refuse | Degenerate input treated as a vacuous success | `empty_and_duplicate_requests_refuse` |
| Output is deterministic and order-insensitive | Input permutation changing the disposition set | `dispositions_are_deterministic_and_order_insensitive` |

**Declared unsolved.** The engine does not verify roster truthfulness. That limitation is
pinned by the experiment counterexamples in section 15, not repaired here.

## 3. Decided algorithm 2 — control-evidence admission

Owner surface: `engine/ratahq-engine/src/admission.rs` (23 tests).

| Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- |
| Absent evidence stays `unknown` and refuses; no subject defaults to a policy | Absence converted into negative or positive evidence | `empty_evidence_remains_unknown_and_refuses`, `a_subject_without_a_policy_refuses_rather_than_defaulting` |
| Only a verified signature admits a receipt, bound to the receipt domain | Signature forgery; cross-domain signature reuse | `only_a_verified_signature_admits_a_receipt`, `a_signature_is_bound_to_the_receipt_domain` |
| A receipt verified under one policy cannot be reused under another | Policy laundering — carrying an admission across policy scopes | `a_receipt_verified_under_one_policy_cannot_be_laundered_into_another` |
| Receipts bind subject, evidence epoch, and policy scope | Replay of a valid receipt against the wrong subject/epoch/scope | `wrong_subject_epoch_or_scope_receipts_cannot_upgrade_unknown` |
| Self-asserted and unauthorized evidence cannot upgrade `unknown` | An identity vouching for its own independence | `self_asserted_or_unauthorized_evidence_cannot_upgrade_unknown` |
| Policy construction is fail-closed | Zero threshold, ambiguous config, mismatched subjects, mixed operators | `zero_threshold_policy_is_refused_at_construction`, `policy_construction_refuses_ambiguous_and_malformed_configuration`, `a_policy_set_refuses_mismatched_subjects_and_mixed_operators` |
| Two issuers inside one authority group count as one authority | Authority-group splitting to manufacture a quorum | `two_issuers_in_one_authority_group_cannot_impersonate_two_authorities` |
| Sufficient distinct authority groups upgrade to known-independent; a configured threshold of one is honored exactly | Threshold drift; off-by-one quorum | `sufficient_authority_groups_upgrade_to_known_independent`, `a_configured_threshold_of_one_upgrades_on_one_authority_group` |
| Conflicting applicable evidence becomes `contested` and never independent | Conflict resolved silently in favor of the permissive reading | `conflicting_applicable_evidence_becomes_contested_and_never_independent` |
| An admissible common-control assertion produces shared budgeting | Declared co-control ignored at budgeting time | `admissible_common_control_assertion_produces_shared_budgeting` |
| Duplicate, replayed, and reordered receipts are deterministic | Replay-driven nondeterminism or double counting | `duplicate_replayed_and_reordered_receipts_are_deterministic`, `dispositions_are_deterministic_and_order_insensitive` |
| Empty and duplicate requests refuse | Degenerate request treated as success | `empty_and_duplicate_requests_refuse` |
| Wire formats are exact | Non-canonical identifiers or sloppy hex accepted at the boundary | `serde_round_trips_are_stable`, `identifiers_reject_non_canonical_values`, `hex_decoding_is_exact` |
| **Known-unsolved counterexamples are pinned, not fixed** | Hidden collusion between authority groups; alias self-assertion indistinguishable from third-party evidence | `hidden_collusion_between_authority_groups_is_indistinguishable`, `alias_self_assertion_is_indistinguishable_from_third_party_evidence` |

The last row is a negative control in the ledger's sense: it asserts that the mechanism
*cannot* tell these cases apart, so an unsafe positive is documented rather than hidden.

## 4. Decided algorithm 3 — observation → mechanism-manifest pipeline

Owner surface: `engine/ratahq-engine/src/pipeline.rs` (14 tests).

| Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- |
| A snapshot builds a deterministic, digested manifest that round-trips | Digest instability across runs or serialization | `makeup_snapshot_builds_a_deterministic_digested_manifest`, `the_manifest_round_trips_through_serde_with_a_stable_digest` |
| A tampered digest is refused | Manifest content swapped under a retained digest | `a_tampered_digest_is_refused` |
| Edge strength is the exact affirmative fraction; a tie is an exclusion, not support | A tie silently counted as weak support | `edge_strength_is_the_exact_affirmative_fraction`, `a_tie_is_not_support_and_is_counted_as_an_exclusion` |
| Identical duplicates collapse; input order is not identity | Duplicate submissions inflating support; order-derived identity | `identical_duplicates_collapse_and_input_order_is_not_identity` |
| Conflicting duplicates refuse rather than resolving silently | Silent last-write-wins conflict resolution | `conflicting_duplicates_refuse_rather_than_resolving_silently` |
| An observation with no observed count refuses | Zero-denominator fraction | `an_observation_with_no_observed_count_refuses` |
| Display metadata cannot move mechanism bytes or the digest | Presentation channel used to smuggle mechanism influence | `display_metadata_cannot_move_mechanism_bytes_or_digest` |
| Unknown endpoints and self-observations refuse | Self-vouching edges; edges to non-existent nodes | `unknown_endpoints_and_self_observations_refuse` |
| Empty and duplicate subject sets refuse | Degenerate subject set | `empty_and_duplicate_subject_sets_refuse` |
| Anchor designations are validated fail-closed | Unvalidated anchor designation granting authority | `anchor_designations_are_validated_fail_closed` |
| An incomplete roster refuses the whole manifest | Partial roster producing a partially-authorized manifest | `an_incomplete_roster_refuses_the_whole_manifest` |
| Pipeline identifiers use the canonical grammar | Non-canonical identifiers entering mechanism bytes | `pipeline_identifiers_use_the_canonical_grammar` |

## 5. Executor-boundary validation

Owner surface: `engine/ratahq-engine/src/execution.rs` (3 tests). The engine stops at the
executor boundary and models the executed artifact as *data* it must validate.

| Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- |
| A minimal quarantined artifact validates | — | `a_minimal_quarantined_artifact_validates` |
| An artifact claiming production authority, bad weights, or unknown groups refuses | A quarantined experiment artifact promoting itself to production authority | `production_claims_bad_weights_and_unknown_groups_refuse` |
| Incomplete hop receipts refuse | Truncated lineage passed off as a complete trace | `incomplete_hop_receipts_refuse` |

The same boundary is re-asserted at the two outer shells:
`an_artifact_claiming_production_authority_is_refused` (API) and
`an_artifact_claiming_production_authority_refuses` (CLI).

## 6. Decided algorithm 4 — attribution

Owner surface: `engine/ratahq-engine/src/attribution.rs` (7 tests).

| Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- |
| Multi-atom, multi-group nodes conserve exactly | Rounding or inference creating or destroying influence | `multi_atom_multi_group_nodes_conserve_exactly` |
| A zero-valued node has an empty attribution | Phantom attribution to a node that contributed nothing | `a_zero_valued_node_has_an_empty_attribution` |
| An unattributed remainder refuses the whole attribution | Residual mass quietly absorbed or spread | `an_unattributed_remainder_refuses_the_whole_attribution` |
| Insider injection is read directly from the artifact, not inferred | Insider contribution laundered into "organic" influence | `insider_injection_is_read_directly_from_the_artifact` |
| An unencodable derived total refuses instead of serializing | Lossy encoding of an exact total | `an_unencodable_derived_total_refuses_instead_of_serializing` |
| Artifact validation precedes any bookkeeping | Bookkeeping over an invalid artifact | `artifact_validation_failure_refuses_before_any_bookkeeping` |
| Output is deterministic and round-trips | Nondeterministic ordering across runs | `output_is_deterministic_and_round_trips_through_serde` |

## 7. Decided algorithm 5 — revocation and anchor-relative scoring

Owner surface: `engine/ratahq-engine/src/revocation.rs` (10 tests).

| Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- |
| A revoked world is digest-identical to one that never designated the anchor | A "ghost" of the revoked designation surviving in the manifest | `revocation_leaves_no_ghost_in_the_manifest` |
| Revoking a non-anchor, or the last anchor, refuses | Revocation used to empty the anchor set and disable the mechanism | `revoking_a_non_anchor_or_the_last_anchor_refuses` |
| A clean revoked artifact is residue-free, and residue is detected per carrier | Revoked influence surviving in one carrier while others look clean | `a_clean_revoked_artifact_is_residue_free`, `residue_is_detected_separately_in_every_carrier` |
| The residue audit refuses before it can report clean | An audit that cannot fail reporting a false all-clear | `the_residue_audit_refuses_before_it_can_report_clean` |
| Anchor-relative scores are revocation-invariant while absolute values move | Consumers reading absolute scores across a revocation event | `anchor_relative_scores_are_revocation_invariant_while_absolute_values_move`, `revoking_one_of_three_equal_anchors_scales_survivors_by_exactly_three_halves` |
| Scoring validates the artifact first | Scoring an unvalidated artifact | `anchor_relative_scoring_validates_the_artifact_first` |
| Scores and revoked snapshots are deterministic and round-trip | Nondeterminism across serialization | `scores_are_deterministic_and_round_trip_through_serde`, `revoked_snapshots_round_trip_and_stay_deterministic` |

**Declared limitation** (from the crate's own header): absolute scores are *not* comparable
across revocation events, and the anchor-relative vector's invariance is measured on the
experiment's fixture families — it is not proven as a general theorem.

## 8. Store semantics — the reference implementation

Owner surface: `engine/ratahq-store/src/memory.rs` (4 tests). The trait contract lives in
`engine/ratahq-store/src/lib.rs`; the in-memory store fixes the semantics every adapter must
reproduce.

| Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- |
| Current-state records are replaced whole and every replacement is journalled | History lost in an overwritten row | `rosters_replace_and_journal` |
| Digest-keyed records are immutable: identical content is idempotent, different content under an existing key conflicts | Silent overwrite of an immutable manifest or artifact | `immutable_records_are_idempotent_and_conflict_refused` |
| An artifact requires its stored manifest and a verifying binding; NUL content refuses | Artifact stored without its manifest; U+0000 payload no backend can represent | `artifacts_require_their_stored_manifest_and_nul_content_refuses` |
| The journal is append-only with a gapless sequence from 1, paged by an after-sequence cursor | Sequence gaps or reordering breaking replay | `journal_pages_by_sequence` |

## 9. Store semantics — PostgreSQL adapter, non-DB units

Owner surface: `engine/ratahq-store-postgres/src/lib.rs` (5 tests). These run with no
database.

| Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- |
| Only genuine concurrency SQLSTATEs retry | A retry loop masking a real constraint violation | `only_concurrency_sqlstates_retry` |
| Journal bounds exclude impossible pages | Out-of-range paging returning fabricated rows | `journal_bounds_exclude_impossible_pages` |
| The digest gate accepts matching content and rejects tampering | Row content edited in the database under a retained digest | `digest_gate_accepts_matching_content_and_rejects_tampering` |
| JSON round-trips preserve the exact engine value | Lossy numeric or field-order conversion at the SQL boundary | `json_round_trip_preserves_the_engine_value` |
| An undeserializable row is a backend failure, not a panic | Process abort on corrupt storage | `undeserializable_row_is_a_backend_failure_not_a_panic` |

## 10. Store semantics — PostgreSQL parity suite (DB-gated)

Owner surface: `engine/ratahq-store-postgres/tests/postgres_semantics.rs` (7 tests). This is
the real-dependency layer for the store: the same semantics section 8 fixes in memory, run
against an actual PostgreSQL instance.

| Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- |
| Roster replacement + journalling matches the reference | Adapter drift from the owned contract | `rosters_replace_and_journal` |
| Immutability is idempotent and conflicts | Overwrite through the SQL path that the in-memory store forbids | `immutable_records_are_idempotent_and_conflict_refused` |
| Artifacts are keyed by their own digest and conflict | Digest/key mismatch introduced by the adapter | `artifacts_are_keyed_by_their_own_digest_and_conflict` |
| Invalid records are refused before storage | Invalid state persisted and read back as valid | `invalid_records_are_refused_before_storage` |
| Journal paging matches the reference | Adapter-specific paging semantics | `journal_pages_by_sequence` |
| Absent records read as `None` | Absence surfacing as an error or a default record | `absent_records_read_as_none` |
| Concurrent appends keep the sequence gapless | Two concurrent writers producing a gap or a duplicate sequence number | `concurrent_appends_keep_the_sequence_gapless` |

### Historical limitation — repaired in the current gate

At this evidence object's original baseline, every test in this suite **passed without
running** when `RATAHQ_TEST_DATABASE_URL` was unset. That historical capture remains
non-evidence for PostgreSQL. The current suite instead fails closed when the URL is absent,
and `scripts/readiness/verification_layered.sh` provisions a disposable Docker PostgreSQL
instance before running the whole workspace when no explicit isolated URL is supplied.

Consequences recorded honestly:

- The `cargo test --locked` result captured for this evidence object ran **without** a
  database. All 7 tests in this file were skipped, not executed.
- Therefore the readiness row's real-dependency claim for PostgreSQL is **not** satisfied by
  the captured run. That layer is `documented`, not evidenced, until a run with
  `RATAHQ_TEST_DATABASE_URL` set is captured and attached.
- Once the operator points the suite at a database, a broken database is a real failure, not
  a skip. The gate does not weaken in that direction.
- The gate script reports whether it used an explicit isolated URL or its disposable Docker
  PostgreSQL path; neither current path reports a skip as success.

## 11. API — operator shell, authentication and error mapping

Owner surface: `engine/ratahq-api/tests/operator_shell.rs` (14 tests) over
`engine/ratahq-api/src/error.rs` and `src/extract.rs`.

| Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- |
| Every endpoint except health refuses a missing token; a wrong token is unauthorized | Unauthenticated access to an operator endpoint | `every_other_endpoint_refuses_a_missing_token`, `a_wrong_token_is_unauthorized`, `health_is_served_without_a_token` |
| The `Bearer` scheme is case-insensitive but the token is not | Case-folding the secret and widening the accepted token set | `the_bearer_scheme_is_case_insensitive_but_the_token_is_not` |
| A weak token cannot construct the process state at all | A process started with a guessable operator token | `a_weak_token_cannot_construct_the_state_at_all` |
| Unmatched routes and methods answer in the one problem shape | An HTML error page or a second error vocabulary leaking out | `unmatched_routes_and_methods_answer_in_the_problem_shape` |
| Absent records are 404; malformed input is 400 | Malformed transport input mapped onto a domain refusal, or vice versa | `absent_records_are_not_found`, `malformed_input_is_a_bad_request` |
| An engine refusal is 422 with verbatim engine text | The shell paraphrasing or inventing a refusal reason | `an_incomplete_roster_refuses_the_whole_manifest`, `an_artifact_claiming_production_authority_is_refused` |
| A second snapshot under one epoch conflicts (409) | Immutability violated through the HTTP path | `a_second_snapshot_under_one_epoch_conflicts` |
| The journal pages by sequence and caps the limit | Unbounded page size as a resource sink | `the_journal_pages_by_sequence_and_caps_the_limit` |
| The digest the store returns is the one the engine computed | Shell-side digest recomputation diverging from the engine's | `the_manifest_digest_the_store_returns_is_the_one_the_engine_computed` |
| The whole operator path runs roster → anchor-relative scores | A path that works only stage-by-stage | `the_operator_path_runs_from_roster_to_anchor_relative_scores` |

Backend failures map to 503 with a generic body (driver text is logged, not returned); the
serialization case maps to 500. Those two arms are covered by the status/kind mapping
exercised through the store-error paths above, not by a dedicated
fault-injection test — recorded as a coverage gap in section 17.

## 12. CLI — argument grammar and exit taxonomy

Owner surface: `engine/ratahq-cli/src/lib.rs` (6 unit tests) and
`engine/ratahq-cli/tests/commands.rs` (21 tests). Exit codes: 0 success, 1 refused,
2 usage, 3 fault.

| Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- |
| Flag parsing is fail-closed and accepts both spellings of a value | A silently-ignored or ambiguous flag changing behavior | `flags_accept_both_spellings_of_a_value`, `flag_parsing_is_fail_closed`, `a_missing_required_flag_is_a_usage_error` |
| Subject lists split without trimming and refuse non-canonical elements | Whitespace-padded identifiers becoming distinct principals | `subject_lists_split_without_trimming_and_refuse_non_canonical_elements` |
| An engine error becomes its own `Display` verbatim | The CLI inventing a second refusal vocabulary | `an_engine_error_becomes_its_own_display_verbatim`, `refusals_exit_one_and_match_the_engine_error_display_exactly` |
| Two stdin inputs refuse rather than reading an exhausted stream | Second `-` silently reading empty and succeeding | `two_stdin_inputs_refuse_rather_than_reading_an_exhausted_stream`, `two_stdin_inputs_are_a_usage_error` |
| Each command prints exactly its engine result | Output drift between the CLI and the engine | `roster_dispositions_prints_the_exact_disposition_set`, `manifest_prints_the_engine_manifest_with_a_self_consistent_digest`, `attribute_prints_exact_bookkeeping_with_explicit_binding_scope`, `scores_prints_exact_bookkeeping_with_explicit_binding_scope`, `revoke_prints_the_snapshot_with_only_the_designation_removed`, `residue_reports_a_group_that_survives_nowhere`, `verify_manifest_reports_the_digest_it_recomputed` |
| Output shape is stable | Trailing-newline / formatting drift breaking downstream parsers | `output_is_pretty_printed_json_followed_by_one_newline` |
| Help and no arguments both print usage | An argument-less invocation doing something | `help_and_no_arguments_both_print_the_usage_text` |
| Stdin routing is explicit | Ambiguous input routing | `a_dash_reads_that_input_from_stdin`, `one_of_two_inputs_may_come_from_stdin` |
| Usage errors exit 2 with the usage text | A usage error indistinguishable from a refusal | `usage_errors_exit_two_and_print_the_usage_text` |
| Domain refusals exit 1 | A refusal reported as success | `revoking_the_last_anchor_refuses`, `a_tampered_manifest_digest_refuses`, `an_artifact_claiming_production_authority_refuses` |
| Input faults exit 3 and name the source | A read/parse fault mistaken for a domain refusal | `a_missing_file_exits_three`, `malformed_json_exits_three`, `json_that_is_not_the_expected_engine_type_exits_three`, `malformed_stdin_exits_three_and_names_stdin` |

---

## 13. Experiments — quarantined oracle recurrence contract

Owner surface: `experiments/standing-propagation-oracle/tests/oracle_contract.rs` (12 tests).

| Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- |
| Exact one-hop recurrence and conservation | Amplification through arithmetic | `exact_one_hop_recurrence_and_conservation` |
| One principal does not splice distinct semantic rows | Row splicing to manufacture a path | `same_principal_does_not_splice_distinct_semantic_rows` |
| Multi-hop requires explicit path-continuation authority | Unauthorized depth extension | `multi_hop_requires_explicit_path_continuation_authority` |
| Copied dependencies and a shared principal budget cannot amplify | Dependency copying as a Sybil amplifier | `copied_dependency_and_shared_principal_budget_cannot_amplify` |
| Successor epochs share one principal budget | Epoch rotation used to reset a budget | `successor_epochs_share_one_principal_budget` |
| Target clipping preserves depth-positive lineage | Clipping used to erase lineage | `target_clipping_preserves_depth_positive_lineage` |
| The canonical artifact is independent of input order | Order-dependent output | `canonical_artifact_is_independent_of_input_order` |
| Epsilon stops at the first eligible depth; rho = 1 is an anchor-only comparator | Parameter choice smuggling in extra propagation | `epsilon_stops_at_first_eligible_depth`, `rho_one_is_an_anchor_only_comparator` |
| Ineligible input, person-facing replay, budget splitting, resource overrun, unknown control/anchor/cap conflict, and unknown JSON fields all refuse | Quarantine escape; schema-drift acceptance; resource exhaustion | `refuses_person_facing_replay_and_ineligible_inputs`, `refuses_principal_budget_splitting_and_resource_overrun`, `refuses_unknown_control_anchor_cap_conflict_and_unknown_json_fields` |

## 14. Experiments — world construction, comparators, bounded artifacts, adapters

| Suite (file) | Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- | --- |
| `experiment_world_contract.rs` (5) | The experiment world validates exactly, leaks no truth into topology, covers every preregistered family, keeps missingness explicit, and is byte-deterministic | Truth assignment leaking through topology or cohorts; missingness silently becoming evidence mass; non-canonical seed | `validation_accepts_exact_specs_and_rejects_bounds_and_noncanonical_seed`, `no_leakage_topology_and_cohorts_do_not_change_with_truth_assignment`, `families_cover_every_preregistered_family_and_matched_dense_pair`, `missingness_remains_explicit_and_never_becomes_evidence_mass`, `deterministic_bytes_and_domain_commitments_are_distinct` |
| `comparator_contract.rs` (8) | Baselines follow frozen formulas, are deterministic under permutation, and bound path expansion | Malformed contract input; adversarial dependency graphs; combinatorial path explosion as a resource sink | `validation_rejects_malformed_contract_inputs`, `nonpropagating_formulas_are_exact_and_explicit`, `graph_baselines_follow_frozen_formulas`, `deterministic_outputs_survive_input_permutation`, `adversarial_dependencies_missingness_and_paths_are_safe`, `path_expansion_policy_is_public_and_versioned`, `bounded_path_accepts_exact_cap_and_refuses_before_cap_plus_one`, `bounded_path_counts_combinatorial_branches_deterministically` |
| `bounded_artifact_contract.rs` (4) | Artifact caps are exact and class-specific, enforced before decode; loading refuses non-regular paths | Oversized payload decoded before the cap is checked; symlink/directory substitution at the load path | `frozen_artifact_caps_are_exact_and_class_specific`, `byte_loader_accepts_exact_cap_and_refuses_cap_plus_one_before_json_decode`, `strict_decode_refuses_trailing_json_and_unknown_fields`, `file_loader_accepts_regular_file_and_refuses_directory_and_symlink` |
| `candidate_world_adapter_contract.rs` (9) | The public adapter maps exactly, deterministically, without leakage, and refuses held-out artifacts before computing | Held-out data reaching a public path; captured anchor unidentifiable without visible assurance | `exact_mapping`, `semantic_boundary`, `public_adapter_refuses_heldout_labeled_artifacts_before_computation`, `deterministic`, `execution`, `no_leakage`, `captured_anchor_is_unidentifiable_without_visible_assurance`, `assurance_gate_spike_propagates_supported_and_abstains_otherwise`, `assurance_gate_spike_preserves_false_supported_capture_failure` |
| `simulator_contract.rs` (3) | The scenario catalog accounts for all 22 scenarios without claiming behavioral passes; suites are byte-deterministic | A catalog that implies passes it never ran | `catalog_accounts_for_all_twenty_two_scenarios_without_claiming_behavioral_passes`, `structural_suite_is_byte_deterministic`, `identity_budget_fixture_executes_all_declared_attack_sizes` |
| `pilot_report_contract.rs` (2) | The preserved pilot report reproduces from the frozen pair, and its negative findings are load-bearing | A failure quietly dropped from a preserved report | `preserved_report_reproduces_from_the_frozen_pair`, `captured_anchor_failure_and_missing_comparators_are_load_bearing` |
| `preregistration_contract.rs` (2) | The frozen preregistration is complete, deterministic, and rejects post-result flexibility | Post-hoc analysis-plan editing | `frozen_preregistration_is_complete_and_deterministic`, `preregistration_rejects_post_result_flexibility` |
| `replacement_preregistration_contract.rs` (4) | The replacement fixture pins population/methods/worlds/seed; authorization is single-run, review-bound, expiring, never production | Mutation of a frozen fixture; an authorization escalating to production | `frozen_fixture_pins_population_methods_worlds_and_concealed_seed`, `calibration_reporting_and_dense_pair_contract_are_exact`, `mutations_and_unknown_fields_fail_closed`, `one_run_authorization_is_review_bound_expiring_and_never_production` |

## 15. Experiments — first-party control roster, admission, and consumer pipeline

These three suites are the experimental ancestors of engine sections 2–7 and carry the
counterexamples the engine deliberately does not repair.

| Suite (file) | Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- | --- |
| `first_party_control_roster_contract.rs` (7) | A truthful roster bounds colluding identities to one budget; an absent entry refuses; no roster configuration reaches zero gain while propagating | **Captured-anchor counterexample:** without the roster, extra identities inflate captured gain; honest and adversarial controllers are indistinguishable under an identical roster; a single declared insider still injects positive gain | `canonical_captured_anchor_counterexample_is_reproduced_and_positive`, `absent_roster_entry_refuses_rather_than_propagating`, `truthful_roster_bounds_colluding_identities_to_one_budget`, `without_the_roster_extra_identities_inflate_the_captured_gain`, `a_single_declared_insider_still_injects_positive_gain`, `honest_and_adversarial_controllers_are_indistinguishable_under_an_identical_roster`, `no_roster_configuration_reaches_zero_gain_while_propagating` |
| `control_evidence_admission_contract.rs` (13) | Receipt-based admission feeds the control-aware behavior exactly, with quarantine fields intact | Every threat from engine section 3, plus: evaluation-only truth must never alter the admission manifest or output | `empty_evidence_remains_unknown_and_the_oracle_refuses`, `self_asserted_or_unauthorized_evidence_cannot_upgrade_unknown`, `wrong_subject_epoch_or_scope_receipts_cannot_upgrade_unknown`, `duplicate_replayed_and_reordered_receipts_are_deterministic`, `two_issuers_in_one_authority_group_cannot_impersonate_two_authorities`, `sufficient_authority_groups_feed_the_existing_control_aware_behavior_exactly`, `conflicting_applicable_evidence_becomes_contested_and_never_independent`, `admissible_common_control_assertion_produces_shared_budgeting`, `hidden_collusion_between_authority_groups_preserves_the_unsafe_positive`, `evaluation_only_truth_never_changes_admission_manifest_or_output`, `admission_is_deterministic_and_quarantine_fields_stay_intact`, `alias_self_assertion_is_indistinguishable_from_third_party_evidence`, `a_configured_threshold_of_one_upgrades_on_one_authority_group` |
| `consumer_pipeline_contract.rs` (8) | The whole snapshot → manifest → attribution → revocation → score chain holds end to end | Display metadata leaking into mechanism; conflicting duplicates resolved silently; revoked influence surviving; score drift across revocation | `makeup_snapshot_flows_through_the_whole_chain`, `incomplete_roster_refuses_and_display_metadata_cannot_leak`, `observations_are_order_invariant_and_conflicting_duplicates_refuse`, `attribution_conserves_exactly_and_names_full_receipts`, `insider_anchor_injection_is_exactly_attributable`, `revocation_removes_attributed_influence_completely`, `revocation_redistributes_share_to_survivors_and_is_pinned`, `anchor_relative_scores_are_exactly_revocation_invariant` |

## 16. Experiments — anchor assurance family

Three suites covering whether a captured anchor can be detected before propagation.

| Suite (file) | Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- | --- |
| `anchor_contemporaneous_corroboration_contract.rs` (11) | Honest corroboration from two distinct principals supports and propagates the exact output; anything less abstains | Single/visible-control corroboration; adverse or ambiguous records; visible collusion; degenerate self-corroboration. **Unsolved:** hidden common control behind distinct principal ids remains supported and propagates an unsafe positive | `honest_corroboration_from_two_distinct_principals_supports_and_propagates_exact_output`, `single_visible_control_principal_is_unavailable_and_abstains`, `many_origins_under_one_visible_control_principal_are_unavailable_and_abstain`, `any_adverse_or_ambiguous_corroboration_is_contested_and_abstains`, `captured_anchor_with_contemporaneous_honest_contradiction_is_contested_and_abstains`, `visibly_colluding_corroborators_under_one_controller_are_unavailable_and_abstain`, `hidden_common_control_behind_distinct_principal_ids_remains_supported_and_propagates_unsafe_positive`, `inapplicable_anchor_or_epoch_records_do_not_corroborate`, `degenerate_and_self_corroborating_records_are_contested`, `assurance_is_invariant_under_record_order_and_replay`, `evaluation_only_truth_never_changes_assurance_or_candidate_input` |
| `anchor_control_aware_adapter_contract.rs` (11) | Control evidence must be complete before independence is assumed; known common control collapses origins onto one budget | The current adapter *invents* independence from distinct source ids; partial evidence assumed independent; provisional/contested control upgraded. **Unsolved:** hidden common control falsely supplied as known-independent preserves the unsafe positive | `current_adapter_invents_independence_from_distinct_source_ids`, `empty_control_evidence_defaults_every_node_to_unknown_and_refuses`, `partial_control_evidence_refuses_rather_than_assuming_independence`, `complete_known_independent_evidence_reproduces_the_exact_unchanged_candidate`, `known_common_control_collapses_distinct_origins_onto_one_budget`, `extra_identities_in_one_control_group_add_no_control_budget`, `provisional_or_contested_control_stays_grouped_and_is_never_upgraded`, `authorized_opaque_group_stays_grouped_and_claims_no_independence`, `hidden_common_control_falsely_supplied_as_known_independent_preserves_unsafe_positive`, `control_evidence_order_is_invariant_and_conflicting_duplicates_refuse`, `evaluation_only_truth_never_changes_control_aware_input_or_output` |
| `anchor_history_assurance_contract.rs` (6) | Clean training history supports and propagates the exact candidate output; sparse or erroneous history abstains | **Unsolved:** capture *after* a clean history remains supported and propagates an unsafe positive; collusive clean history is indistinguishable | `clean_training_history_supports_and_propagates_exact_candidate_output`, `sparse_training_history_is_unavailable_and_abstains`, `observed_training_error_or_ambiguity_is_contested_and_abstains`, `capture_after_clean_history_remains_supported_and_propagates_unsafe_positive`, `collusive_clean_history_remains_supported_and_is_indistinguishable`, `evaluation_only_truth_never_changes_assurance_or_candidate_input` |

## 17. Experiments — successor programme (analysis, authority, preregistration, runner, world)

| Suite (file) | Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- | --- |
| `successor_analysis_contract.rs` (16) | Method ids, estimands, denominators, directions, population construction, calibration boundaries, and cohort deltas are pinned and descriptive-only | Denominator mutation; cross-cell substitution; asymmetric abstention selecting an easier Brier population; refit on non-training data; unsupported numeric zero | `stable_method_ids_cover_no_propagation_seven_comparators_and_candidate`, `metric_contract_pins_estimands_denominators_directions_and_descriptive_only_status`, `population_is_one_sorted_unit_per_nonanchor_and_uses_first_anchor`, `availability_rules_refuse_unsupported_numeric_zero`, `evidence_summary_remains_abstaining_even_with_focal_evidence`, `exact_beta_calibration_obeys_all_boundaries_and_empty_bins`, `fit_is_training_only_and_application_is_nontraining_without_refit`, `unavailable_is_half_for_full_population_loss_while_coverage_is_separate`, `asymmetric_abstention_cannot_select_an_easier_brier_population`, `confident_error_predicate_includes_both_closed_boundaries`, `cohort_and_noncohort_brier_coverage_and_deltas_are_exact`, `zero_cohort_denominator_and_duplicate_population_are_failure_states`, `candidate_reference_cohort_comparison_rejects_denominator_mutation`, `matched_cohort_comparison_rejects_cross_cell_substitution`, `analysis_outcome_is_structurally_descriptive_only`, `contract_compiles_against_public_rational_without_exporting_module_yet` |
| `successor_authority_contract.rs` (9) | A signed authority consumes exactly one nonce and returns a narrow, single-run, non-production permit over a pre-existing real ledger | Signature tamper; identity substitution with re-signing; path replacement; symlinked ledger; replay and concurrent consumption; oversized ledger | `valid_signature_consumes_exact_nonce_and_returns_narrow_permit`, `canonical_payload_denies_unknown_fields_and_tamper`, `wrong_signature_or_trusted_key_refuses`, `every_frozen_identity_substitution_refuses_even_when_resigned`, `stable_ledger_handle_refuses_path_replacement`, `nonce_shape_single_run_and_nonproduction_disposition_are_mandatory`, `replay_and_concurrent_consumption_allow_exactly_one_success`, `ledger_must_preexist_be_real_and_remain_under_frozen_cap`, `symlink_ledger_is_refused` |
| `successor_authority.rs` (in-crate, 1) | The private clock rejects future, expired, and overlong authority | Clock-skew abuse to extend an authority window | `private_clock_rejects_future_expired_and_overlong_authority` |
| `successor_preregistration_contract.rs` (6) | Methods, formulas, worlds, cell accounting, metric definitions, thresholds, and seed namespaces are frozen pre-result and non-executing | Contract mutation after results; a validation surface that can execute a world | `pins_exact_methods_formulas_worlds_and_cell_accounting`, `pins_all_metric_definitions_directions_and_thresholds`, `seed_namespaces_are_exact_distinct_and_nonexecuting`, `strict_schema_and_any_contract_mutation_are_rejected`, `predecessor_rejection_review_and_no_production_are_immutable`, `validation_surface_has_no_world_or_result_execution_path` |
| `successor_v4_preregistration_contract.rs` (3) | The v4 fixture is strict, bounded, pre-result, and runner-bound | Mutation of a load-bearing section; unknown or trailing JSON | `frozen_v4_fixture_is_strict_bounded_pre_result_and_runner_bound`, `every_load_bearing_v4_section_refuses_mutation`, `v4_fixture_denies_unknown_and_trailing_json` |
| `successor_v5_preregistration_contract.rs` (4) | The v5 fixture binds the exact core and refuses a rejected entry before any path access | Rejected entry touching the filesystem before refusal | `frozen_v5_fixture_is_strict_pre_result_and_binds_exact_core`, `rejected_v5_entry_refuses_before_any_path_access`, `frozen_v5_fixture_denies_unknown_and_trailing_json`, `every_load_bearing_v5_section_refuses_mutation` |
| `successor_v5_run.rs` (in-crate, 1) | Invalid authority refuses before seed opening or held-out construction | Held-out world constructed under an invalid authority | `invalid_authority_refuses_before_seed_open_or_heldout_construction` |
| `successor_runner_contract.rs` (4) | The authorized held-out path is capability-typed without executing a coordinate; one common path covers nine methods and sixty targets; lineage/determinism controls and ceilings fail closed | An unauthorized caller reaching a held-out coordinate; per-method path divergence; a non-descriptive development report | `authorized_heldout_path_is_capability_typed_without_executing_a_coordinate`, `one_common_path_covers_nine_methods_and_sixty_targets`, `lineage_determinism_controls_and_ceilings_fail_closed`, `training_calibration_and_development_report_are_strict_and_descriptive` |
| `successor_world_contract.rs` (12) | Public constructors refuse held-out worlds before generation; cell identity, match-seed precommitments, dense-pair sharing, cohort views, missingness, tracked-plan commitments, lineage binding, and evaluator control are all exact | Held-out generation from a public path; family leaking into a match seed; cross-cell control; synthetic tampering; a runtime secret appearing in a plan | `public_world_constructors_refuse_held_out_before_generation`, `heldout_cell_set_digest_is_exact_and_namespace_is_canonical`, `heldout_match_seed_commitments_are_exact_four_pair_precommitments`, `w1_cell_identity_binds_every_coordinate_but_match_seed_excludes_family`, `w2_dense_pair_shares_all_non_treatment_components_at_frozen_dimensions`, `w2_all_five_families_validate_with_exact_cohorts_and_canonical_views`, `w2_sparse_newcomers_have_affirmative_anchor_paths_and_less_evidence`, `w2_marginalized_missingness_is_preferential_and_exact`, `w3_tracked_plan_only_commits_and_runtime_secret_is_redacted`, `w4_canonical_view_requires_validation_and_binds_full_lineage`, `w5_evaluator_control_is_exact_separate_and_mechanism_preserving`, `w6_cross_cell_control_and_synthetic_tampering_fail_closed` |

## 18. Experiments — v6 custody, audit, execution, interpretation, trust anchor, owning path

| Suite (file) | Requirement / invariant | Threat / negative case | Test functions |
| --- | --- | --- | --- |
| `successor_v6_custody_contract.rs` (7) | Exact approval and campaign lineage are required; a campaign-global claim is nonce-independent; terminal recovery is idempotent; burned is terminal; committed history stays audit-verifiable after claim expiry | Stale, forked, or rollback checkpoint evidence; a burned claim carrying an envelope; a parser granting a claim | `exact_approval_and_campaign_lineage_are_required`, `campaign_global_claim_is_independent_of_nonce_and_terminal_recovery_is_idempotent`, `stored_claim_evidence_replays_into_two_live_process_capabilities`, `burned_is_terminal_and_never_carries_an_envelope`, `committed_history_remains_audit_verifiable_after_claim_expiry`, `checkpoint_tracker_refuses_stale_forked_and_rollback_evidence`, `parsers_are_capped_strict_and_do_not_grant_a_claim` |
| `successor_v6_custody.rs` (in-crate, 1) | The conformance-vector fixture is byte-exact | Fixture drift invalidating custody conformance | `conformance_vectors_fixture_is_byte_exact` |
| `successor_v6_audit.rs` (in-crate, 4) | Lexical and wire preflight enforce every cap before typed decode; the parser is strict and never accepts an incomplete package; the public type has no `Deserialize` constructor | Oversized or nested-blob payload decoded before caps; an audit package constructed by deserialization, bypassing its invariants | `lexical_preflight_refuses_each_cap_before_typed_decode`, `exact_wire_preflight_enforces_nested_blob_and_census_caps`, `bounded_parser_is_strict_and_never_accepts_incomplete_package`, `public_type_has_no_deserialize_constructor` |
| `successor_v6_execution_contract.rs` (3) | The lease exposes complete untrusted job identity and canonical bytes; the terminal binds the identical job to exactly one disposition | Shape or identity escape through the execution wire; one job reaching two dispositions | `lease_exposes_complete_untrusted_job_identity_and_canonical_bytes`, `terminal_binds_the_identical_job_to_exactly_one_disposition`, `mutation_contract_refuses_every_shape_and_identity_escape` |
| `successor_v6_interpretation_contract.rs` (5) | The interpretation manifest is frozen, complete, and matches the runner metric census; every metric has a population, denominator, pooling role, and real report output; the narrative boundary is exhaustive | A metric with no real output; narrative overreach past narrow control semantics; a generic parser reintroducing deserialization | `manifest_is_frozen_complete_and_matches_runner_metric_census`, `every_metric_has_population_denominator_pooling_role_and_real_report_output`, `narrative_boundary_is_exhaustive_and_preserves_narrow_control_semantics`, `canonical_bytes_accept_exactly_and_all_mutations_or_oversize_refuse`, `module_exposes_no_deserialization_derive_or_generic_parser` |
| `successor_v6_preregistration_contract.rs` (3) | The v6 fixture is strict, pre-result, and carries no external identity | Mutation of a load-bearing section; unknown or trailing JSON; an external identity smuggled into a frozen fixture | `frozen_v6_fixture_is_strict_pre_result_and_carries_no_external_identity`, `frozen_v6_fixture_denies_unknown_and_trailing_json`, `every_load_bearing_v6_section_refuses_mutation` |
| `successor_v6_trust_anchor_contract.rs` (3) | The candidate topology is complete, bounded, canonical, and **explicitly unverified**; proofs must be complete, unique, canonical, and role-bound | An incomplete, reused, or unconstrained anchor declaration; a proof reused across roles | `candidate_topology_is_complete_bounded_canonical_and_explicitly_unverified`, `candidate_topology_refuses_incomplete_reused_or_unconstrained_declarations`, `proof_contract_accepts_only_complete_unique_canonical_role_bound_proofs` |
| `successor_v6_publication.rs` (in-crate, 4) | Publication is atomic and no-clobber; an identical existing file is recovered while conflict and expiry refuse; directory walk and final open refuse symlinks | TOCTOU inode substitution at the stage path; symlink redirection of a published replica | `atomic_no_clobber_replica_publish_is_exact`, `existing_identical_file_is_recovered_but_conflict_and_expiry_refuse`, `directory_walk_and_final_open_refuse_symlinks`, `replaced_stage_path_cannot_masquerade_as_the_opened_inode` |
| `successor_v6_run.rs` (in-crate, 3) | The owning path produces a committed, recomputable, published envelope; an ambiguous commit recovers into the same committed payload | A wrong seed or dead claim producing a partial bundle; ambiguous commit producing two payloads | `owning_path_produces_committed_recomputable_published_envelope`, `ambiguous_commit_recovers_into_the_same_committed_payload`, `wrong_seed_and_dead_claim_refuse_before_any_bundle_exists` |

---

## 19. Layer applicability — what is present and what is not

The canonical card requires that an applicable layer not be omitted silently. Declared per
layer, for commit `8b9585f`:

| Layer | Status | Basis |
| --- | --- | --- |
| Static analysis | **Present** | `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo doc`, and `unsafe_code = "forbid"` on the experiments crate, wired through `scripts/check_v6_capability_regressions.sh` and the other `check_v6_*` gates. Not re-run by this row's gate; owned by the gate scripts that already exist. |
| Unit tests | **Present** | 67 engine-crate units, 6 CLI units, 5 Postgres-adapter units, 4 store units, 16 experiments in-crate tests. |
| Property / metamorphic tests | **ABSENT — no property-based layer exists.** | No `proptest`, `quickcheck`, or `arbitrary` dependency appears in any manifest in this repository. Determinism, order-invariance, replay-invariance, and round-trip properties are covered by **hand-written example-based tests** (e.g. `dispositions_are_deterministic_and_order_insensitive`, `canonical_artifact_is_independent_of_input_order`, `assurance_is_invariant_under_record_order_and_replay`, `deterministic_outputs_survive_input_permutation`). These are metamorphic *relations* exercised at fixed inputs. There are no generators, no seeds, no shrinking, and no retained counterexamples, which is exactly the "minimum evidence" the card asks of this layer. The layer is therefore **not satisfied**, only approximated. |
| Integration tests | **Partial.** | The store's real-dependency layer exists (`postgres_semantics.rs`) but is DB-gated and skipped in the captured run (section 10). The API shell suite runs the real `axum` router in-process against the in-memory store — a real transport, a substituted store. No queue, identity provider, policy engine, object storage, or telemetry dependency exists in this system yet, so those sub-rows are inapplicable by absence of the dependency, not by choice. |
| Contract tests | **Present** | The 26 `*_contract.rs` suites in the experiments crate plus the engine/API/CLI boundary suites. These are single-sided contract suites over frozen fixtures; there is no published external conformance suite and no producer/consumer version matrix, because there is no external consumer. |
| End-to-end tests | **ABSENT against a deployed system.** | `the_operator_path_runs_from_roster_to_anchor_relative_scores` and `makeup_snapshot_flows_through_the_whole_chain` are full-chain **in-process** paths. Nothing in this repository starts a deployed instance, exercises it over a network, or observes audit/telemetry/downstream effects from the outside. Tenant onboarding, account linking, correction, disclosure, export, deletion, notification, and remedy journeys named in the card **do not exist as capabilities yet** and therefore have no E2E coverage. |
| Privacy / security / adversarial | **Partial.** | Threat-linked negative tests are extensive and named throughout this map (quarantine escape, capability typing, symlink and TOCTOU refusal, replay, nonce consumption, budget splitting, Sybil, collusion, leakage). What is absent: independent adversarial review, and a written unresolved-risk disposition register. The known-unsolved counterexamples are pinned as tests, which is a partial substitute for a disposition register. |
| Performance / reliability | **ABSENT.** | No load, burst, soak, saturation, failover, dependency-loss, or clock-skew tests exist. Bounded caps and resource-overrun refusals (`refuses_principal_budget_splitting_and_resource_overrun`, `bounded_path_accepts_exact_cap_and_refuses_before_cap_plus_one`) bound worst-case work but measure nothing. |
| Migration / restore | **ABSENT.** | No migration compatibility, restart-idempotence, or backup-restore test exists. |
| Production verification | **ABSENT.** | There is no deployment, no canary, no synthetic probe, no SLI observation. This row cannot advance past `implemented` on this evidence. |
| Mutation testing | **ABSENT as a systematic program.** | No `cargo-mutants` or equivalent is configured. The card's requirement that "mutation testing or deliberate negative controls verify that critical gates detect meaningful defects" is met on the **negative-control** branch only: many suites mutate a frozen fixture field-by-field and assert refusal — `every_load_bearing_v6_section_refuses_mutation`, `every_load_bearing_v5_section_refuses_mutation`, `every_load_bearing_v4_section_refuses_mutation`, `mutations_and_unknown_fields_fail_closed`, `mutation_contract_refuses_every_shape_and_identity_escape`, `canonical_bytes_accept_exactly_and_all_mutations_or_oversize_refuse`, `candidate_reference_cohort_comparison_rejects_denominator_mutation`, `matched_cohort_comparison_rejects_cross_cell_substitution`, `strict_schema_and_any_contract_mutation_are_rejected`, `a_tampered_digest_is_refused`, `a_tampered_manifest_digest_refuses`, `digest_gate_accepts_matching_content_and_rejects_tampering`. These mutate *data*, not *code*: they prove the fixtures are load-bearing, not that the source is free of undetected defects. |

## 20. Known orphans and coverage gaps

The card requires that orphan requirements and orphan tests both be reviewed.

- **Orphan requirement — API backend/serialization error arms.** `503 backend-unavailable`
  and `500 serialization` are implemented in `engine/ratahq-api/src/error.rs` but have no
  dedicated fault-injection test; no test forces a store backend failure through the HTTP
  path. Recorded, not repaired.
- **Orphan requirement — PostgreSQL parity in the captured run.** See section 10.
- **Orphan requirement — roster truthfulness and authority-group configuration.** The engine
  states it verifies neither. The counterexamples are pinned (section 15) rather than solved.
  This is an accepted, written limitation of the decided algorithm set, not a test gap.
- **No orphan tests found.** Every test function enumerated above maps to at least one
  requirement row in this map. The gate script enforces the converse direction: every name
  written here must still exist in the source tree.

## 21. Freshness and re-review

This map is bound to commit `8b9585f`. It expires on the next material change to any crate
or suite. Re-derive it — do not patch it — when a test function is added, removed, or
renamed; when a crate is added to the engine workspace; when a contract suite is added to
the experiments crate; or when the DB-gated layer is first captured with a real database.

## 22. Retired test names

- `a_second_snapshot_under_one_epoch_conflicts`: RETIRED 2026-10-22 the unversioned operator HTTP router was removed in remediation F-07 (commit `b6ba50b`), so `PUT /snapshot` and its 409 `immutable-conflict` response no longer exist; the underlying immutable-record contract remains proven at the store layer, including the Postgres parity suite. Gap: no current test exercises a second-snapshot conflict over HTTP because that endpoint was deleted. ; SUCCESSORS: `immutable_records_are_idempotent_and_conflict_refused`
- `a_weak_token_cannot_construct_the_state_at_all`: RETIRED 2026-10-22 `AppState::new` no longer takes a static bearer token; the operator credential is now read through `read_secret_file` with `MIN_OPERATOR_TOKEN_BYTES = 16` in `engine/ratahq-shell/src/config.rs`, which fails closed at process configuration before serving. Gap: the byte floor is implemented but no current test feeds a short token file through it. ; SUCCESSORS: none
- `a_wrong_token_is_unauthorized`: RETIRED 2026-10-22 the old operator token endpoints are gone; the successor shell gates every `/operator/*` route and asserts a wrong bearer answers 401 `invalid-token`, and the session login path asserts the same refusal with no session cookie minted. ; SUCCESSORS: `every_console_endpoint_enforces_the_operator_gate`, `login_rejects_wrong_token`
- `absent_records_are_not_found`: RETIRED 2026-10-22 the record-reading HTTP endpoints (`GET /manifest/{digest}`, `GET /roster/{principal}`, `POST /manifest`, `/attribution`, `/scores`) were removed with the router in F-07. Gap: absent engine records are no longer mapped to 404 over any HTTP surface; remaining coverage is store-level absence reads and uniform 404s on the new consumer and role-disabled shell surfaces, not the deleted engine records. ; SUCCESSORS: `absent_records_read_as_none`, `foreign_registration_management_returns_uniform_not_found_over_http`, `session_endpoints_are_not_found_without_the_role`
- `ambiguous_commit_recovers_into_the_same_committed_payload`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `an_artifact_claiming_production_authority_is_refused`: RETIRED 2026-10-22 `POST /artifact` was removed in F-07. The production-claim refusal remains proven at the engine executor boundary and through the CLI exit taxonomy. Gap: the verbatim engine refusal text inside an HTTP 422 problem body is no longer exercised anywhere. ; SUCCESSORS: `production_claims_bad_weights_and_unknown_groups_refuse`, `an_artifact_claiming_production_authority_refuses`
- `atomic_no_clobber_replica_publish_is_exact`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: `directory_walk_and_final_open_refuse_symlinks`
- `authorized_heldout_path_is_capability_typed_without_executing_a_coordinate`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `bounded_parser_is_strict_and_never_accepts_incomplete_package`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `burned_is_terminal_and_never_carries_an_envelope`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `campaign_global_claim_is_independent_of_nonce_and_terminal_recovery_is_idempotent`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `candidate_topology_is_complete_bounded_canonical_and_explicitly_unverified`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `candidate_topology_refuses_incomplete_reused_or_unconstrained_declarations`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `canonical_bytes_accept_exactly_and_all_mutations_or_oversize_refuse`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `canonical_payload_denies_unknown_fields_and_tamper`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `checkpoint_tracker_refuses_stale_forked_and_rollback_evidence`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `committed_history_remains_audit_verifiable_after_claim_expiry`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `conformance_vectors_fixture_is_byte_exact`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `every_frozen_identity_substitution_refuses_even_when_resigned`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `every_load_bearing_v6_section_refuses_mutation`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `every_metric_has_population_denominator_pooling_role_and_real_report_output`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `every_other_endpoint_refuses_a_missing_token`: RETIRED 2026-10-22 the unversioned operator endpoints were removed in F-07; the replacement shell runs the same gate before every `/operator/*` console endpoint and asserts a missing bearer answers 401 `invalid-token` with the problem content type. ; SUCCESSORS: `every_console_endpoint_enforces_the_operator_gate`
- `exact_approval_and_campaign_lineage_are_required`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `exact_wire_preflight_enforces_nested_blob_and_census_caps`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `existing_identical_file_is_recovered_but_conflict_and_expiry_refuse`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: `directory_walk_and_final_open_refuse_symlinks`
- `frozen_v6_fixture_denies_unknown_and_trailing_json`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `frozen_v6_fixture_is_strict_pre_result_and_carries_no_external_identity`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `health_is_served_without_a_token`: RETIRED 2026-10-22 `/health` was removed with the old router; `/healthz` and `/readyz` on the shell are unauthenticated liveness/readiness probes asserted 200 without any credential. ; SUCCESSORS: `activity_feed_excludes_console_polling_and_keeps_refusals`
- `invalid_authority_refuses_before_seed_open_or_heldout_construction`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `lease_exposes_complete_untrusted_job_identity_and_canonical_bytes`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `ledger_must_preexist_be_real_and_remain_under_frozen_cap`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `lexical_preflight_refuses_each_cap_before_typed_decode`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `malformed_input_is_a_bad_request`: RETIRED 2026-10-22 the old request bodies and routes were removed; malformed JSON, bad path segments, unknown query parameters, and bad session-login bodies are refused on the surviving shell and consumer surfaces. Oversized requests have separate payload-too-large coverage, not a claim of HTTP 400 equivalence. ; SUCCESSORS: `remediation_sec_13_error_classes_share_body_header_log_ids`, `remediation_sec_13_extractor_rejections_share_the_request_id`, `malformed_and_oversized_requests_refuse_before_domain_work`, `login_rejects_malformed_body`
- `manifest_is_frozen_complete_and_matches_runner_metric_census`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `module_exposes_no_deserialization_derive_or_generic_parser`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `mutation_contract_refuses_every_shape_and_identity_escape`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `narrative_boundary_is_exhaustive_and_preserves_narrow_control_semantics`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `nonce_shape_single_run_and_nonproduction_disposition_are_mandatory`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `owning_path_produces_committed_recomputable_published_envelope`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `parsers_are_capped_strict_and_do_not_grant_a_claim`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `private_clock_rejects_future_expired_and_overlong_authority`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `proof_contract_accepts_only_complete_unique_canonical_role_bound_proofs`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `public_type_has_no_deserialize_constructor`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `rejected_v5_entry_refuses_before_any_path_access`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `replaced_stage_path_cannot_masquerade_as_the_opened_inode`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: `directory_walk_and_final_open_refuse_symlinks`
- `replay_and_concurrent_consumption_allow_exactly_one_success`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `stable_ledger_handle_refuses_path_replacement`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `stored_claim_evidence_replays_into_two_live_process_capabilities`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `symlink_ledger_is_refused`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `terminal_binds_the_identical_job_to_exactly_one_disposition`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `the_bearer_scheme_is_case_insensitive_but_the_token_is_not`: RETIRED 2026-10-22 the operator bearer check moved to `check_bearer` in `engine/ratahq-shell/src/operator.rs`, which case-insensitively matches the scheme and compares the token under constant-time byte equality. Gap: the successor exercises `bearer`/`BEARER` schemes and a wrong token, but does not send a case-folded correct token; exact-equality coverage on the comparison itself remains. ; SUCCESSORS: `bearer_check_is_scheme_insensitive_token_sensitive`, `constant_time_compare_is_exact`, `remediation_sec_risk_03_operator_token_compare_is_exact_equality`
- `the_journal_pages_by_sequence_and_caps_the_limit`: RETIRED 2026-10-22 the store-backed `GET /journal` endpoint and `MAX_JOURNAL_LIMIT` HTTP clamp were removed in F-07. Store-level sequence paging and the page-size clamp remain proven, and the shell activity feed keeps after-cursor paging with a strict 1..=500 limit grammar. Gap: no HTTP journal page-by-sequence endpoint exists; the activity feed bounds its limit by refusal, not by clamping. ; SUCCESSORS: `journal_pages_by_sequence`, `journal_clamps_limit_to_max_page`, `activity_after_filter_limit_and_strict_query`
- `the_manifest_digest_the_store_returns_is_the_one_the_engine_computed`: RETIRED 2026-10-22 `GET /manifest/{digest}` was removed in F-07; the digest's binding to mechanism bytes stays proven by the engine round-trip test and the CLI verify-manifest recomputation. Gap: no HTTP surface now returns a stored manifest by digest. ; SUCCESSORS: `the_manifest_round_trips_through_serde_with_a_stable_digest`, `verify_manifest_reports_the_digest_it_recomputed`
- `the_operator_path_runs_from_roster_to_anchor_relative_scores`: RETIRED 2026-10-22 the whole roster-to-scores HTTP journey was removed in F-07; the same chain survives as the engine-level in-process pipeline contract and the CLI command sequence. Gap: nothing drives the engine path over HTTP end to end anymore. ; SUCCESSORS: `makeup_snapshot_flows_through_the_whole_chain`
- `training_calibration_and_development_report_are_strict_and_descriptive`: RETIRED 2026-10-26 the development-analysis pipeline (`analyze_successor`, report validation, `benchmark_development_cell`) had no binary or in-crate caller and was removed with the held-out layer. Gap: the nine-method development report is no longer built or checked. ; SUCCESSORS: none
- `unmatched_routes_and_methods_answer_in_the_problem_shape`: RETIRED 2026-10-22 the fallback and method-not-allowed handlers moved to the shell router, where the SEC-13 assertions require 404 `not-found` and 405 `method-not-allowed` bodies carrying correlated request IDs. ; SUCCESSORS: `remediation_sec_13_error_classes_share_body_header_log_ids`
- `valid_signature_consumes_exact_nonce_and_returns_narrow_permit`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `wrong_seed_and_dead_claim_refuse_before_any_bundle_exists`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
- `wrong_signature_or_trusted_key_refuses`: RETIRED 2026-10-26 the dead v5/v6 held-out execution layer (v5 run, v4/v5 signed authority, v6 custody, audit, execution, interpretation, trust anchor, publication commit pipeline and owning run path) was removed: no binary or live module reached it and held-out execution was never authorized. Every public path still refuses a held-out world. Gap: none of these held-out protocol properties is evidenced any more; git history before this date holds the code. ; SUCCESSORS: none
