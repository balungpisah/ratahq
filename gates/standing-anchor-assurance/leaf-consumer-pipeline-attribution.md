# Consumer pipeline, attribution and revocation experiment gates

Scope: one test-only integration file,
`experiments/standing-propagation-oracle/tests/consumer_pipeline_contract.rs`.

This closes the research phase for the first-party ("Level A") engine. It
proves the three remaining algorithms on makeup consumer-shaped data, end to
end, with no production or library source change: the full pipeline chain,
attribution from the oracle's own trace atoms, and revocation including its
normalization effect. The snapshot type, pipeline and attribution resolver are
private to the test. Nothing here authorizes non-synthetic input or production
output.

Makeup fixture: ten people, two designated anchors (persons 00 and 01), one
manager holding two accounts (persons 03 and 04), ten observations of which
two are adverse-majority and one is a tie.

Two findings surfaced during construction and are recorded rather than papered
over. First, the oracle refuses any edge not already marked eligible
affirmative support, so exclusion is the adapter's duty: adverse-majority
observations never become edges and stay countable via `excluded_adverse`.
Second, a tied observation (equal affirmative and adverse counts) is excluded
as well, because support requires a strict affirmative majority; a tie is not
support.

- [x] P1: A makeup consumer snapshot flows through the whole chain to a positive, quarantined, deterministic result.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test consumer_pipeline_contract makeup_snapshot_flows_through_the_whole_chain && echo PIPELINE_CHAIN_OK
  EXPECT: PIPELINE_CHAIN_OK
  EVIDENCE: The exact filtered test passes 1/1. Roster derivation holds end to end: the manager's two accounts share the single budget key `control-group:employee:manager`, the other eight subjects are `KnownIndependent`, and nobody is unknown. Of ten canonical observations, seven become eligible edges and three are excluded (two adverse-majority plus the tie), with admitted plus excluded covering all ten. The run executes with `quarantined-internal-experiment` and `production_authorized=false`, artifact digest `ca09f6e8002fa7dea8b3829515bd1ef58777c17a08ca77212119b5d70d75441c`, and positive terminal values `person-02=13/224`, `person-05=15/1792`. Five rebuilds give byte-identical manifests and the identical artifact digest. Mutation check: admitting ties as support fails this gate.

- [x] P2: An incomplete roster refuses the whole pipeline; display-only consumer metadata cannot change manifest bytes, digest or output.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test consumer_pipeline_contract incomplete_roster_refuses_and_display_metadata_cannot_leak && echo PIPELINE_ROSTER_LEAK_OK
  EXPECT: PIPELINE_ROSTER_LEAK_OK
  EVIDENCE: The exact filtered test passes 1/1. Removing one person from the roster makes exactly that node `UnknownOrUnavailable { reason_class: "first-party-roster-entry-absent" }` and the pipeline refuses with that reason class in the message. Renaming every display name changes neither the manifest bytes, the snapshot digest nor the artifact digest, while the positive control (one changed observation count) moves the snapshot digest. Mutation checks: reading an absent roster entry as `KnownIndependent` fails 1 test; letting display names enter the snapshot digest fails 1 test.

- [x] P3: Duplicate and reordered observations are deterministic; conflicting duplicates refuse rather than resolving silently.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test consumer_pipeline_contract observations_are_order_invariant_and_conflicting_duplicates_refuse && echo PIPELINE_REPLAY_OK
  EXPECT: PIPELINE_REPLAY_OK
  EVIDENCE: The exact filtered test passes 1/1. Reversed and identically-duplicated observation lists produce byte-identical manifests. A duplicate with the same identity (source, target, dependency) but a different count refuses with `conflicting duplicate observation` rather than last-write-wins, and an observation with no observed count at all is `Invalid`. Mutation check: replacing the conflict refusal with last-write-wins fails 1 test.

- [x] P4: Attribution conserves exactly: for every node, per-anchor-group contributions sum to the node's exact value, and every contribution names its full hop receipts.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test consumer_pipeline_contract attribution_conserves_exactly_and_names_full_receipts && echo ATTRIBUTION_CONSERVES_OK
  EXPECT: ATTRIBUTION_CONSERVES_OK
  EVIDENCE: The exact filtered test passes 1/1. Attribution is pure bookkeeping over the oracle's own terminal trace atoms: grouping by `anchor_group` and summing reproduces every node's exact value with no unattributed remainder, e.g. `person-02 = 3/112 + 1/32 = 13/224` across the two designated anchor groups, and `person-07 = 0` with an empty attribution. Every contribution names a designated anchor group only. All 12 hops across terminal atoms carry a nonempty source, budget key, dependency, both epochs and a non-unknown control disposition, so each contribution is a complete receipt chain. Mutation check: dropping multi-hop atoms from attribution fails 2 tests, including conservation.

- [x] P5: An insider anchor's injection is exactly attributable: the attributed contribution equals the measured captured gain.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test consumer_pipeline_contract insider_anchor_injection_is_exactly_attributable && echo ATTRIBUTION_INSIDER_OK
  EXPECT: ATTRIBUTION_INSIDER_OK
  EVIDENCE: The exact filtered test passes 1/1. With person-02 designated a third anchor, no baseline node attributes anything to `anchor-group:person-02`, while in the insider arm person-06's attribution reads `{person-00: 1/224, person-01: 1/192, person-02: 1/24}` and conservation holds for every node in both arms. The insider's injection is read directly from the artifact rather than inferred by subtraction, which upgrades the earlier roster experiment's "bounded" finding to "bounded and exactly attributable".

- [x] P6: Revoking an anchor removes its attributed influence completely, with no residue in any node, sink, route or atom.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test consumer_pipeline_contract revocation_removes_attributed_influence_completely && echo REVOCATION_CLEAN_OK
  EXPECT: REVOCATION_CLEAN_OK
  EVIDENCE: The exact filtered test passes 1/1. After revoking the third anchor, no node attribution, node atom or sink atom names the revoked group, and the revoked subject holds zero anchor-vector mass. Revocation leaves no ghost: the revoked run's artifact digest is identical to the run of a snapshot that never designated the third anchor at all.

- [x] P7: The normalization effect of revocation is measured and pinned: surviving anchors gain proportional share, so absolute scores are not comparable across revocation events.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test consumer_pipeline_contract revocation_redistributes_share_to_survivors_and_is_pinned && echo REVOCATION_NORMALIZATION_PINNED
  EXPECT: REVOCATION_NORMALIZATION_PINNED
  EVIDENCE: The exact filtered test passes 1/1. The oracle normalizes anchor weights to sum one (`build_anchors`), so revoking one of three equal anchors scales every surviving restart share from 1/3 to 1/2. Measured: no survivor contribution shrinks, at least one grows, and every growth equals exactly the normalization ratio 3/2. The pinned consequence is stated as a fact the consumer must be told: person-05's absolute value moves from `5/896` to `15/1792` when an unrelated anchor is revoked, even though nothing about person-05 changed, so absolute scores are not comparable across revocation events. Relative comparison under one fixed anchor set survives: person-02 outranks person-07 in both worlds.

- [x] P9: A revocation-stable score exists: each anchor group's contribution divided by its normalized restart weight is exactly invariant across revocation, including under binding budget clips.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test consumer_pipeline_contract anchor_relative_scores_are_exactly_revocation_invariant && echo REVOCATION_STABLE_SCORE_OK
  EXPECT: REVOCATION_STABLE_SCORE_OK
  EVIDENCE: The exact filtered test passes 1/1. The P7 limitation was challenged rather than accepted, and probing found a remedy: budget clipping acts on the operator rather than on the flowing per-anchor mass, verified by asserting the principal budget sinks are identical across the two- and three-anchor arms in both fixtures. Consequently every anchor group's contribution divided by its normalized restart weight is exactly equal across revocation for every subject, in the plain fixture and in a clip-heavy fixture where at least four budgets bind, while the absolute value of person-05 still moves in both. Reporting the anchor-relative vector therefore gives the consumer a score revocation cannot move; the invariance is measured on both fixture families and mechanism-explained, not asserted as a general theorem. Mutation check: dropping the weight normalization from the stable score fails 1 test.

- [x] P8: The focused experiment and every retained sibling contract pass under strict lint, formatting, knowledge-index and diff hygiene, with no production or library source modification.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test consumer_pipeline_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test first_party_control_roster_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_control_aware_adapter_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_contemporaneous_corroboration_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_history_assurance_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test candidate_world_adapter_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test oracle_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test experiment_world_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test pilot_report_contract && cargo clippy --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test consumer_pipeline_contract -- -D warnings && cargo fmt --manifest-path experiments/standing-propagation-oracle/Cargo.toml --all -- --check && python3 scripts/okf_lint.py knowledge --check-index-coverage && bash scripts/test_okf_lint.sh && git diff --check && echo PIPELINE_REGRESSIONS_OK
  EXPECT: PIPELINE_REGRESSIONS_OK
  EVIDENCE: The exact aggregate passes pipeline 7/7, roster 7/7, admission 13/13, control-aware 11/11, corroboration 11/11, history 6/6, adapter 9/9, oracle 12/12, experiment-world 5/5 and pilot-report 2/2. Focused locked Clippy with `-D warnings`, crate formatting, `okf_lint.py knowledge --check-index-coverage` (INDEX COVERAGE: complete, OKF 0.2 VALID), `scripts/test_okf_lint.sh` (OKF_LINTER_TESTS_OK) and `git diff --check` all exit zero. The only Rust change is the new integration-test file; no production or library source is modified. Five mutations caught in total across the pipeline, roster-default, duplicate-conflict, display-leak and tie-admission seams.
