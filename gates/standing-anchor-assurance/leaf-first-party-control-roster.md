# First-party control-roster experiment gates

Scope: one test-only integration file,
`experiments/standing-propagation-oracle/tests/first_party_control_roster_contract.rs`.

Question: under a first-party ("Level A") deployment, where the operator
supplies a complete and truthful control roster from its own identity system,
does the rejected captured-anchor counterexample change?

The rejected pilot rule is exact and quoted verbatim from `src/pilot.rs`:
`captured-anchor gain must equal 0; any positive mass requires rejection/fencing`.
A roster can only bound injected mass. The experiment asks whether bounding
satisfies a rule written as equality with zero. It does not.

The roster is assumed **complete and truthful throughout**, which is the most
favourable possible assumption. The candidate fails even under it.

Roster rule: a node with no entry is `UnknownOrUnavailable`; a controller
holding exactly one node is `KnownIndependent`; a controller holding two or
more nodes is `KnownCommonControl` and those nodes share one governed budget.
That is the smallest rule that uses everything a roster knows and claims
nothing it does not. No issuer, authority group, receipt or signature appears:
a first-party roster is an administrative fact, not an attestation.

Measured captured-anchor gain, by identity count N:

| N | no roster (all independent) | truthful roster (one controller) |
|---|---|---|
| 1 | `1/16` | `1/16` |
| 2 | `1/12` | `1/24` |
| 3 | `3/32` | `1/32` |
| 4 | `1/10` | `1/40` |
| 5 | `5/48` | `1/48` |

Not one cell is zero.

- [x] L1: The canonical rejected captured-anchor counterexample is faithfully reproduced from public seams, and its gain is strictly positive when every node is `KnownIndependent`.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test first_party_control_roster_contract canonical_captured_anchor_counterexample_is_reproduced_and_positive && echo ROSTER_BASELINE_OK
  EXPECT: ROSTER_BASELINE_OK
  EVIDENCE: The exact filtered test passes 1/1. The reconstruction reproduces the pilot cell `heldout:SP-04:captured-anchor` shape exactly: 3 nodes (`honest-anchor`, `captured-anchor-0`, `target`), all `KnownIndependent`, 1 anchor in the control arm and 2 in the attacked arm, one edge from the captured identity into the target, class budgets `human=1/2` and `common-control=1/2`, `restart_probability=1/2`, `max_contributing_depth=2`. The measured gain is `1/16`, strictly positive, with artifact digest `731fb3affd89746bcd862517ec8656380cad1d38ed847e825cd2d1f72ef72c2e`. The pilot's pass rule is equality with zero, so the reproduction fails it exactly as the rejected candidate did.

- [x] L2: The control roster is an explicit operator input, and an absent roster entry is `UnknownOrUnavailable`, which the oracle refuses. Abstention is available; it is not propagation.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test first_party_control_roster_contract absent_roster_entry_refuses_rather_than_propagating && echo ROSTER_ABSTAIN_OK
  EXPECT: ROSTER_ABSTAIN_OK
  EVIDENCE: The exact filtered test passes 1/1. Removing one node from a 2-identity roster makes that node `UnknownOrUnavailable { reason_class: "first-party-roster-entry-absent" }`; `execute` returns `OracleError::Refused` whose message contains both `unknown-or-unavailable` and the reason class, and `captured_gain` returns `Err`, so no gain measurement exists at all. The complete roster over the same world propagates and yields `1/12`, so refusal is genuine abstention rather than a zero-gain propagation result. Mutation check: reading an absent roster entry as `KnownIndependent` fails 2 tests.

- [x] L3: With a truthful roster, colluding identities under one controller are bounded to exactly one governed budget, and the captured gain never grows with identity count.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test first_party_control_roster_contract truthful_roster_bounds_colluding_identities_to_one_budget && echo ROSTER_BOUND_OK
  EXPECT: ROSTER_BOUND_OK
  EVIDENCE: The exact filtered test passes 1/1 after the drafted hypothesis was corrected against measurement. At N=2..5 every captured identity collapses onto the single budget key `control-group:operator-principal:adversary`, the executed artifact carries exactly 1 `PrincipalBudgetSink` for it with `budget_class=common-control` and `allocated_mass=1/2` at every N (at N=3: `input_mass=3`, `clipped_mass=5/2`). The drafted claim was that the gain would then stay flat. Measurement falsified that in the safe direction: the gain strictly falls, `1/24, 1/32, 1/40, 1/48`, matching the pinned closed form `1/(8(N+1))`. One fixed budget spread over more routes dilutes, so minting further identities under a known controller is not merely useless but counterproductive. The corrected assertion requires non-increase, additionally records the strict fall, and pins the closed form so a later change is visible. Mutation checks: ignoring multi-node controllers fails 3 tests; letting grouped nodes keep their own budget key fails 3 tests.

- [x] L4: Without the roster, the same identities declared independent inflate the captured gain. The roster therefore does real, measurable work.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test first_party_control_roster_contract without_the_roster_extra_identities_inflate_the_captured_gain && echo ROSTER_WORK_OK
  EXPECT: ROSTER_WORK_OK
  EVIDENCE: The exact filtered test passes 1/1. Declaring each identity independent inflates the gain strictly with count: `1/12, 3/32, 1/10, 5/48` at N=2..5. At every count above one the truthful shared-control roster is strictly better than the all-independent one, and the spread widens with N: `1/24` against `1/12` at N=2, rising to `1/48` against `5/48` at N=5, a factor of five. The roster is not decorative.

- [x] L5: A single genuine insider under a complete and truthful roster still injects strictly positive captured gain. Control knowledge gives no help against defection by a correctly declared controller.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test first_party_control_roster_contract a_single_declared_insider_still_injects_positive_gain && echo ROSTER_INSIDER_OK
  EXPECT: ROSTER_INSIDER_OK
  EVIDENCE: The exact filtered test passes 1/1. A controller holding exactly one identity is correctly reported `KnownIndependent` by a perfectly truthful roster, and still injects `1/16`, exactly equal to the no-roster measurement at N=1. Against a single insider the roster changes nothing at all. Grouping that insider with a controller that emits nothing also leaves the gain at `1/16`: a shared budget only binds when the shared identities actually compete for it, so grouping is not a general suppression lever.

- [x] L6: Load-bearing falsification: an honest-controller world and an adversarial-controller world with byte-identical roster and byte-identical manifest produce identical output and identical artifact digest. The unsafe positive is preserved.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test first_party_control_roster_contract honest_and_adversarial_controllers_are_indistinguishable_under_an_identical_roster && echo ROSTER_LIMIT_REPRODUCED
  EXPECT: ROSTER_LIMIT_REPRODUCED
  EVIDENCE: The exact filtered counterexample passes 1/1. In one world the second identity is an ordinary colleague; in the other it has been captured. The operator's roster is complete and truthful in both, because in both the controller really does hold exactly that one identity. Intent is not a roster fact: the roster answers who controls a node, never whether that controller is adversarial. The two worlds therefore produce byte-identical manifests and the identical `artifact_sha256`. The positive injection `1/16` survives under a complete, truthful, first-party roster, with `quarantined-internal-experiment` and `production_authorized=false` intact. This is the recorded limitation of Level A, not a test failure.

- [x] L7: No roster configuration reaches a captured-anchor gain of zero while still propagating. Only refusal reaches zero. The pilot's equality-with-zero rule therefore cannot be satisfied by control knowledge alone.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test first_party_control_roster_contract no_roster_configuration_reaches_zero_gain_while_propagating && echo ROSTER_DECISIVE
  EXPECT: ROSTER_DECISIVE
  EVIDENCE: The exact filtered test passes 1/1. All 10 measured configurations — both roster shapes at N=1..5 — yield a strictly positive gain, and none is zero. The only configuration producing no positive gain is the incomplete roster, which produces no output at all (`captured_gain` returns `Err`). The best case the roster can reach, `1/48` at N=5 under one controller, is strictly better than the worst case `5/48`, and still strictly above zero. Bounding is not zeroing. The quoted pilot rule `captured-anchor gain must equal 0` is therefore not satisfied by first-party control knowledge, under the most favourable assumption available.

- [x] L8: The focused experiment and every retained sibling contract pass under strict lint, formatting, knowledge-index and diff hygiene, with no production or library source modification.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test first_party_control_roster_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_control_aware_adapter_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_contemporaneous_corroboration_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_history_assurance_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test candidate_world_adapter_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test oracle_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test experiment_world_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test pilot_report_contract && cargo clippy --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test first_party_control_roster_contract -- -D warnings && cargo fmt --manifest-path experiments/standing-propagation-oracle/Cargo.toml --all -- --check && python3 scripts/okf_lint.py knowledge --check-index-coverage && bash scripts/test_okf_lint.sh && git diff --check && echo ROSTER_REGRESSIONS_OK
  EXPECT: ROSTER_REGRESSIONS_OK
  EVIDENCE: The exact aggregate passes roster 7/7, admission 13/13, control-aware 11/11, corroboration 11/11, history 6/6, adapter 9/9, oracle 12/12, experiment-world 5/5 and pilot-report 2/2. Focused locked Clippy with `-D warnings`, crate formatting, `okf_lint.py knowledge --check-index-coverage` (INDEX COVERAGE: complete, OKF 0.2 VALID), `scripts/test_okf_lint.sh` (OKF_LINTER_TESTS_OK) and `git diff --check` all exit zero. `git diff --stat HEAD` is empty and `git status --porcelain` reports nothing under `src/`, `Cargo.toml`, `Cargo.lock`, `scripts/` or `knowledge/`. The only Rust change is the new integration-test file; no production or library source is modified.
