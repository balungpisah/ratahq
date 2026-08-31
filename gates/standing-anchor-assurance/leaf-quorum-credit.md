# Quorum-credit experiment gates

Scope: one test-only integration file,
`experiments/standing-propagation-oracle/tests/quorum_credit_contract.rs`.

This is the adversarial probe of the two remaining "accepted" limitations:
single-insider injection and hidden collusion. The probe asks whether a credit
function over the proven exact attribution can reach the zero that the
rejected pilot rule demands (`captured-anchor gain must equal 0`), instead of
accepting that no configuration reaches it.

Candidate: quorum credit. For quorum `k`, every anchor group's contribution to
a subject is capped at the k-th largest group contribution; fewer than `k`
contributing groups credit nothing. Computed exactly from terminal trace
atoms; the oracle itself is unchanged.

- [x] Q1: On the canonical captured-anchor counterexample, quorum-2 credited gain is exactly zero while the raw gain stays positive. The previously unreachable zero is reached, at the credit layer.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test quorum_credit_contract canonical_counterexample_credits_zero_while_raw_gain_stays_positive && echo QUORUM_CANONICAL_ZERO_OK
  EXPECT: QUORUM_CANONICAL_ZERO_OK
  EVIDENCE: The exact filtered test passes 1/1. The control and attacked arms both credit exactly zero at quorum 2 because only the captured group reaches the target, while the attacked arm retains a strictly positive raw target value and raw captured-anchor gain. The rule reaches zero by abstaining at the credit layer; it does not erase or misreport the oracle's positive trace.

- [x] Q2: The credit function is sound: never exceeds raw value, equals raw value at quorum 1, credits nothing below quorum, credits balanced corroboration fully, and dust cannot unlock more than quorum-times-dust.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test quorum_credit_contract quorum_credit_is_sound && echo QUORUM_SOUNDNESS_OK
  EXPECT: QUORUM_SOUNDNESS_OK
  EVIDENCE: The exact filtered test passes 1/1. On three positive groups, quorum 1 equals the conserving raw terminal value, credit is nonnegative and monotonically nonincreasing through quorums 2–4, and quorum 4 credits zero. Two balanced `1/4` contributions credit the full `1/2`; a `1/2` giant plus `1/1000` dust credits exactly `2/1000`; a zero-mass ghost does not satisfy quorum.

- [x] Q3: A single captured anchor cannot create credit from nothing, but can complete or amplify existing corroboration; the amplification is measured and pinned, not hidden.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test quorum_credit_contract single_capture_cannot_create_credit_but_can_complete_a_quorum && echo QUORUM_COMPLETION_RISK_OK
  EXPECT: QUORUM_COMPLETION_RISK_OK
  EVIDENCE: The exact filtered test passes 1/1. With no honest supporter the quorum-2 credited gain is zero. With one honest supporter, the captured group completes quorum 2 and unlocks credited gain `1/12`, four times the raw gain `1/48`. With two honest supporters at quorum 2 the value gain is zero but the captured group takes attributed credit `1/24`; raising the quorum to 3 suppresses the one-honest case but makes the captured third voice unlock `1/8`. The completing voice is therefore the highest-value capture target.

- [x] Q4: Collusion is priced, not binary: colluding groups below the quorum credit nothing; at the quorum they are indistinguishable from honest corroboration, and that counterexample is preserved.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test quorum_credit_contract collusion_below_quorum_credits_nothing_and_at_quorum_is_indistinguishable && echo QUORUM_COLLUSION_BOUNDARY_OK
  EXPECT: QUORUM_COLLUSION_BOUNDARY_OK
  EVIDENCE: The exact filtered test passes 1/1. Two contributing colluders receive positive credit at quorum 2 with the same artifact digest and credit as the byte-identical honest interpretation; the same two groups credit exactly zero at quorum 3. Quorum sets a visible group-count price but cannot distinguish honest from collusive groups once the threshold is met.

- [x] Q5: The cost is recorded: genuinely honest single-source support is also uncredited. Quorum credit is abstention on monocultural support, not capture detection.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test quorum_credit_contract honest_single_source_support_is_also_uncredited && echo QUORUM_HONEST_COST_OK
  EXPECT: QUORUM_HONEST_COST_OK
  EVIDENCE: The exact filtered test passes 1/1. A world with one honest supporting anchor has strictly positive conserving raw value but exactly zero quorum-2 credit. This is the necessary matched-input cost of suppressing a lone captured voice, not a false claim that the mechanism identified capture.

- [x] Q6: Quorum credit over anchor-relative unit scores is deterministic and invariant to adding or removing a noncontributing bystander anchor, and quarantine fields stay intact.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test quorum_credit_contract quorum_credit_is_deterministic_revocation_invariant_and_quarantined && echo QUORUM_INVARIANCE_OK
  EXPECT: QUORUM_INVARIANCE_OK
  EVIDENCE: The exact filtered test passes 1/1. Five rebuilds reproduce the identical artifact digest and credit. Adding a noncontributing bystander changes absolute contributions through anchor normalization, while anchor-relative unit attributions and unit quorum credit remain exactly equal; removing that bystander is the inverse operation. Every executed artifact remains `quarantined-internal-experiment` with `production_authorized=false`.

- [x] Q7: The focused experiment and its directly retained attribution, admission, roster and oracle contract chain pass under strict lint, formatting, knowledge-index and diff hygiene, with no production or library source modification.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test quorum_credit_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test consumer_pipeline_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test first_party_control_roster_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test oracle_contract && cargo clippy --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test quorum_credit_contract -- -D warnings && cargo fmt --manifest-path experiments/standing-propagation-oracle/Cargo.toml --all -- --check && python3 scripts/okf_lint.py knowledge --check-index-coverage && bash scripts/test_okf_lint.sh && git diff --check && test -z "$(git diff --name-only -- experiments/standing-propagation-oracle/src)" && echo QUORUM_REGRESSIONS_OK
  EXPECT: QUORUM_REGRESSIONS_OK
  EVIDENCE: The exact aggregate passes quorum 6/6, consumer attribution 8/8, evidence admission 13/13, first-party roster 7/7 and oracle 12/12, for 46 directly dependent tests. Focused locked Clippy with `-D warnings`, crate formatting, knowledge index/OKF checks and diff hygiene all exit zero. The only Rust change is the new integration-test file; no production or library source is modified.
