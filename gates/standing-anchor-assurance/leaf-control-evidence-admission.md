# Standing control-evidence admission-contract experiment gates

Scope: one test-only integration file,
`experiments/standing-propagation-oracle/tests/control_evidence_admission_contract.rs`.
It answers one bounded question: what is the smallest explicit evidence-admission
contract that may upgrade a node from `UnknownOrUnavailable` to a stronger
`ControlDisposition` while staying deterministic, fail-closed, and honest about
hidden collusion? It is not a production implementation, an external ceremony, a
PKI deployment or an algorithm selection.

Admission is modelled as beginning **after** authenticity verification. A
`VerifiedControlReceipt` represents a receipt whose origin and integrity are
already established outside this contract; there is no `signature_valid` field,
no key, no signature and no simulated cryptography. The issuer's authority group
is supplied by the policy, never by the receipt, so an actor-supplied issuer can
never authorize itself. The receipt's stable evidence digest is derived from
length-prefixed content fields, so a receipt whose identity disagrees with its
content is unrepresentable rather than merely rejected.

The exact rule, in order:
1. a policy whose `required_distinct_authority_groups` is zero admits nothing;
2. a receipt is applicable only if its issuer is configured as authorized, the
   issuer is not the subject, and subject, evidence epoch and policy scope all
   match the policy exactly;
3. applicable receipts collapse by derived evidence digest;
4. no applicable receipt leaves the subject `UnknownOrUnavailable`;
5. any independence assertion alongside any common-control assertion, or two
   different asserted controllers, is `ProvisionalOrContested`;
6. one asserted controller alone is `KnownCommonControl`, with no threshold;
7. independence requires the configured number of distinct authority groups;
8. anything else stays `UnknownOrUnavailable`.

Two simplifications were adopted against the drafted rule and are recorded here.
Deriving the evidence digest from content removes one admission check and the
collision assumption it would have depended on. Deriving the contested case key
from the policy scope rather than the subject keeps a contested outcome strictly
weaker than independence; a per-subject case key would give each contested
member its own budget, which is exactly the treatment independence buys.

Two limitations were accepted rather than patched, and each has its own test.
A minimum threshold of two is **not** hard-coded: the threshold is a policy
input, and hard-coding two would introduce an untuned constant this experiment
has no basis to choose. The common-control branch has **no** threshold on
purpose: requiring a quorum before believing an adverse assertion is the
fail-open choice, and the cost is that one authorized issuer can conservatively
suppress a subject. The contract is fail-closed against over-crediting, not
against under-crediting.

Fixture: 16 nodes, target `synthetic-00005`, grouped members
`synthetic-00009` and `synthetic-00010`, governed class budget `1/2`.

- [x] A1: Missing admissible evidence remains `UnknownOrUnavailable` and the oracle refuses before propagation.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract empty_evidence_remains_unknown_and_the_oracle_refuses && echo ADMISSION_UNKNOWN_DEFAULT_OK
  EXPECT: ADMISSION_UNKNOWN_DEFAULT_OK
  EVIDENCE: The exact filtered test passes 1/1. Under a complete valid policy set an empty receipt list yields `Admission::unknown("admission-no-admissible-evidence")` with zero admitted receipts and zero counted authority groups, and all 16 nodes carry that disposition. `execute` returns `OracleError::Refused` whose message contains both `unknown-or-unavailable` and the reason class, and `terminal_value` returns `Err`, so no candidate output exists. An empty policy set reaches the same refusal by the second route, `admission-policy-absent`: there is no default policy, so silence never becomes authority.

- [x] A2: Self-assertion, unauthorized issuers and vacuous policies cannot upgrade an unknown subject.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract self_asserted_or_unauthorized_evidence_cannot_upgrade_unknown && echo ADMISSION_AUTHORITY_OK
  EXPECT: ADMISSION_AUTHORITY_OK
  EVIDENCE: The exact filtered test passes 1/1. Eight distinctly named unlisted issuers admit zero receipts and count zero authority groups: `authorized_issuers` is policy-only and no receipt field can write it, so an actor-supplied issuer cannot authorize itself. A subject listed as an authorized issuer for its own policy still cannot vouch for itself: one self-receipt plus one genuine beta receipt admits exactly 1 receipt and counts exactly `{authority-group:beta}`, landing on `admission-authority-threshold-unmet`. A policy with `required_distinct_authority_groups = 0` returns `admission-policy-vacuous-threshold` before any receipt is read, even when handed the full valid corpus. Mutation checks: deleting the `issuer_id == subject_node` clause fails 1 test; deleting the zero-threshold guard fails 2 tests.

- [x] A3: Wrong subject, wrong evidence epoch and wrong policy scope cannot upgrade an unknown subject.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract wrong_subject_epoch_or_scope_receipts_cannot_upgrade_unknown && echo ADMISSION_SCOPE_BINDING_OK
  EXPECT: ADMISSION_SCOPE_BINDING_OK
  EVIDENCE: The exact filtered test passes 1/1. Each of the three inapplicable corpora, and their union, admits zero receipts and resolves to `admission-no-admissible-evidence`; the three failures do not combine into an upgrade. The positive control is the same two issuers with the exact subject, epoch and scope, which resolves to `KnownIndependent`, so the three checks are what refused. One stale receipt inside an otherwise complete corpus still costs the upgrade: the subject lands on `admission-authority-threshold-unmet` and the whole run refuses with that reason class in the message. Mutation checks: deleting the epoch clause fails 2 tests; deleting the scope clause fails 2 tests.

- [x] A4: Duplicate, replayed and reordered equivalent receipts are deterministic and cannot increase the distinct authority-group count.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract duplicate_replayed_and_reordered_receipts_are_deterministic && echo ADMISSION_REPLAY_OK
  EXPECT: ADMISSION_REPLAY_OK
  EVIDENCE: The exact filtered test passes 1/1. Sixteen identical receipts collapse to exactly 1 evidence digest and 1 authority group, leaving `admission-authority-threshold-unmet`. Reversed, rotated-by-7 and doubled-plus-reversed corpora all produce an `Admission` equal to the forward one and byte-identical manifests; the tripled corpus reproduces the identical `artifact_sha256`, and the reversed corpus reproduces the identical terminal value. Two receipts differing in any identity field have different digests and two differing in none have the same digest, with no third case, because the digest is derived from exactly the identity fields under a length-prefixed encoding that needs no separator assumption.

- [x] A5: Two authorized issuers inside one configured authority group cannot impersonate two independent authorities.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract two_issuers_in_one_authority_group_cannot_impersonate_two_authorities && echo ADMISSION_GROUP_COLLAPSE_OK
  EXPECT: ADMISSION_GROUP_COLLAPSE_OK
  EVIDENCE: The exact filtered test passes 1/1. Two genuinely authorized alpha issuers admit 2 receipts but count exactly `{authority-group:alpha}`, so a threshold of 2 is unmet. Adding a third alpha issuer to the policy admits 3 receipts and still counts 1 group. Swapping exactly one issuer for the beta group, changing nothing else, is the whole difference between refusal and `KnownIndependent`. End to end, an alpha-only corpus refuses the entire run with `admission-authority-threshold-unmet`. Mutation check: counting issuer identities instead of configured authority groups fails 3 tests.

- [x] A6: Receipts from the configured number of distinct authorized authority groups produce `KnownIndependent` and feed the existing control-aware manifest and oracle behavior exactly.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract sufficient_authority_groups_feed_the_existing_control_aware_behavior_exactly && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract a_configured_threshold_of_one_upgrades_on_one_authority_group && echo ADMISSION_UPGRADE_OK
  EXPECT: ADMISSION_UPGRADE_OK
  EVIDENCE: Both exact filtered commands pass 1/1. One alpha and one beta receipt per node admit 2 receipts and count `{authority-group:alpha, authority-group:beta}`, upgrading every node to `KnownIndependent`. The admitted manifest is byte-identical to the untransformed candidate manifest, executes to the identical `artifact_sha256` `4cef66b5fca6c9668812bd7059882fa1ce8a52ca65e5e4211e634e944d9268d6`, and its terminal value `1/32` equals `execute_candidate_world(world, "synthetic-00005").exact_orientation` exactly, with `quarantined-internal-experiment` and `production_authorized=false`. Raising the configured threshold to 3 refuses the identical corpus, so the threshold is a real policy input. The recorded limitation is executable rather than argued: a configured threshold of 1 upgrades on one authority group, while the identical corpus under threshold 2 refuses, and the lenient policy still cannot be reached by self-assertion, an unlisted issuer, a stale receipt, a wrong scope or a zero threshold.

- [x] A7: Conflicting applicable evidence becomes `ProvisionalOrContested` and never silently selects independence; one admissible common-control assertion produces shared budgeting.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract conflicting_applicable_evidence_becomes_contested_and_never_independent && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract admissible_common_control_assertion_produces_shared_budgeting && echo ADMISSION_CONFLICT_OK
  EXPECT: ADMISSION_CONFLICT_OK
  EVIDENCE: Both exact filtered commands pass 1/1. Three distinct conflict shapes all resolve to `ProvisionalOrContested`: two authorized groups asserting opposite things, one issuer asserting both, and two authorized groups naming two different controllers. Contested is strictly weaker than independence rather than merely different: both contested members share the budget key `control-group:identity-resolution-case:contested-admission:policy-scope:standing-anchor-control-admission:v1`, keep distinct influence principals, receive exactly 1 principal budget sink with `budget_class=provisional-or-contested`, `input_mass=3` against the governed budget `1/2`, and the target value falls from `1/32` to `1/48`. One admissible common-control receipt alone, with no threshold, yields `KnownCommonControl`; two members of one controller share exactly 1 sink with `input_mass=3`, `allocated_mass=1/2`, `clipped_mass=5/2`, and the value falls to `1/48`. A full independence corpus plus one contradicting authorized receipt still loses the upgrade. Mutation checks: resolving conflict to `KnownIndependent` fails 2 tests; deriving the contested case key from the subject instead of the policy scope fails 2 tests.

- [x] A8: Hidden collusion among apparently distinct authorized authority groups remains an indistinguishable counterexample, and evaluation-only truth never changes admission, manifest bytes, artifact digest or output.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract hidden_collusion_between_authority_groups_preserves_the_unsafe_positive && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract alias_self_assertion_is_indistinguishable_from_third_party_evidence && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract evaluation_only_truth_never_changes_admission_manifest_or_output && echo ADMISSION_LIMIT_REPRODUCED
  EXPECT: ADMISSION_LIMIT_REPRODUCED
  EVIDENCE: All three exact filtered commands pass 1/1. The load-bearing arms use byte-identical authority policy and byte-identical admitted receipts and differ only in `evaluator_rows`, asserted with `assert_ne!`. Both count 2 distinct authority groups, upgrade to `KnownIndependent`, produce byte-identical manifests, the identical `artifact_sha256`, and the identical positive value `1/32`, with `production_authorized=false`. The counterfactual measures exactly what the collusion bought: had one authorized issuer asserted the real controller, the members would have shared one budget and the value would be `1/48`. Both arms run the same operator, verified by a single distinct class-budget value and identical `contraction_l1`. Alias self-assertion is recorded the same way: literal self-assertion is refused, but an authorized issuer that is secretly an alias of the subject produces byte-identical manifests and the identical digest, because closing it needs a policy input naming the subject's own authority group that this contract does not have. Flipping every latent label and evaluator row and marking capture leaves the `Admission`, the manifest bytes, the terminal value and the artifact digest unchanged, while mutating a valid manifest's dependency ID changes its bytes.

- [x] A9: Admission is deterministic, quarantine and production-authorization fields stay intact, and the focused experiment plus every retained sibling contract pass under strict lint, formatting, knowledge-index and diff hygiene, with no production or library source modification.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract admission_is_deterministic_and_quarantine_fields_stay_intact && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_control_aware_adapter_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_contemporaneous_corroboration_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test anchor_history_assurance_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test candidate_world_adapter_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test oracle_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test experiment_world_contract && cargo clippy --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract -- -D warnings && cargo fmt --manifest-path experiments/standing-propagation-oracle/Cargo.toml --all -- --check && python3 scripts/okf_lint.py knowledge --check-index-coverage && bash scripts/test_okf_lint.sh && git diff --check && echo ADMISSION_REGRESSIONS_OK
  EXPECT: ADMISSION_REGRESSIONS_OK
  EVIDENCE: The exact aggregate passes admission 13/13, control-aware 11/11, corroboration 11/11, history 6/6, adapter 9/9, oracle 12/12 and experiment-world 5/5. A corpus exercising independence, common control, conflict, replay, an unlisted issuer, a stale receipt and a wrong-subject receipt, then doubled, gives byte-identical manifests, digests and terminal values across 5 repeated evaluations and lands exactly where the rule says: `synthetic-00009` on `KnownCommonControl{controller:mixed}` and `synthetic-00010` on `ProvisionalOrContested`. Determinism is also structural: the file contains no `HashMap`, `HashSet`, float, clock, environment read or randomness, and admission reads only the policy and the receipts, never the world. `quarantined-internal-experiment` with `production_authorized=false` survives on the oracle artifact, and `synthetic`, `population_aggregate_only` and `production_authorized=false` survive on the world and the candidate output. Focused locked Clippy with `-D warnings`, crate formatting, `okf_lint.py knowledge --check-index-coverage` (INDEX COVERAGE: complete, OKF 0.2 VALID), `scripts/test_okf_lint.sh` (OKF_LINTER_TESTS_OK) and `git diff --check` all exit zero. `git diff --stat HEAD` is empty and `git status --porcelain` reports nothing under `src/`, `Cargo.toml`, `Cargo.lock`, `scripts/` or `knowledge/`: the only Rust change is the new integration-test file, and no production or library source is modified.
