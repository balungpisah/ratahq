# Trimmed-tail-credit experiment gates

Scope: one test-only integration file,
`experiments/standing-propagation-oracle/tests/trimmed_tail_credit_contract.rs`.

This probe attempts to repair quorum credit's threshold-completion
amplification without changing the oracle or weakening the preserved
counterexamples. Quorum credit reaches zero on the lone captured anchor but
lets the quorum-completing voice unlock credited gain `1/12` against raw gain
`1/48`; raising the quorum relocates that jackpot instead of removing it.

Candidate: **trimmed-tail credit**. For quorum `k`, sort the positive
per-anchor-group contributions from largest to smallest, remove the largest
`k - 1`, and sum the remainder. Equivalently
`C_k(c) = total positive contribution - sum of the largest k-1 positive
contributions`, with fewer than `k` positive groups refused as zero. Computed
exactly from terminal trace atoms; the oracle itself is unchanged.

- [x] T1: Canonical lone captured-anchor cell: raw attacked value stays positive, trimmed-tail quorum-2 credit and credited gain are exactly zero, and the raw trace is preserved underneath rather than erased.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test trimmed_tail_credit_contract canonical_lone_captured_cell_credits_zero_and_preserves_raw_trace && echo TRIM_CANONICAL_ZERO_OK
  EXPECT: TRIM_CANONICAL_ZERO_OK
  EVIDENCE: The exact filtered test passes 1/1. The raw captured-anchor gain is exactly 1/24 and stays positive; trimmed-tail quorum-2 credit is zero in both arms and the credited gain is exactly zero; the attacked trace still records the captured group's 1/24 terminal mass, so the unsafe raw positive is preserved, not erased.

- [x] T2: Pure credit-function marginal bound, exhaustively enumerated on an exact-rational grid: for every vector, quorum, and added contribution `x` (new group and increment of an existing group), `C_k(existing + x) - C_k(existing) <= x`, with ties, zeros, dust, dominant contributors, and more contributors than the quorum included.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test trimmed_tail_credit_contract marginal_bound_survives_exhaustive_rational_enumeration && echo TRIM_MARGINAL_BOUND_OK
  EXPECT: TRIM_MARGINAL_BOUND_OK
  EVIDENCE: The exact filtered test passes 1/1 in about 8 seconds. 2,801 grid vectors (lengths 0-4 over {0, 1/1000, 1/48, 1/24, 1/16, 1/8, 1}), quorums 1-5, and seven added contributions (including dust 1/1000 and a dominant 2) produce exactly 473,865 checked additions across new-group and per-coordinate increments; every delta lies in [0, x]. The marginal bound survived the full enumeration.

- [x] T3: Quorum-one compatibility: `C_1` equals the exact raw conserved terminal value on oracle cells and equals the positive-contribution total on every enumerated vector.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test trimmed_tail_credit_contract quorum_one_equals_raw_conserved_value && echo TRIM_QUORUM_ONE_OK
  EXPECT: TRIM_QUORUM_ONE_OK
  EVIDENCE: The exact filtered test passes 1/1. On all six oracle cells (0-2 honest supporters, control and attacked), quorum-1 trimmed-tail credit equals the conserving raw terminal value exactly; on all 2,801 enumerated vectors it equals the positive total and agrees with the incumbent rule at quorum 1.

- [x] T4: Below-quorum refusal: fewer than `k` positive groups credit exactly zero, and zero-mass groups never count toward the quorum.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test trimmed_tail_credit_contract below_quorum_refusal_credits_zero_and_ignores_zero_mass && echo TRIM_REFUSAL_OK
  EXPECT: TRIM_REFUSAL_OK
  EVIDENCE: The exact filtered test passes 1/1. Across all 2,801 vectors and quorums 1-6, fewer than k positive groups always credit exactly zero; a zero-mass ghost group never satisfies the quorum ({1/4, 0} refuses quorum 2, credits 1/4 at quorum 1); the empty vector credits zero at every quorum.

- [x] T5: Quorum-completing capture, replayed: raw gain, captured contribution, old quorum-credit gain, and trimmed-tail gain are measured exactly; the trimmed-tail credited gain is no larger than the captured group's own attacked contribution at quorum 2 and at the relocated quorum 3, or the failure is preserved.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test trimmed_tail_credit_contract quorum_completing_capture_gain_is_bounded_by_own_contribution && echo TRIM_COMPLETION_OK
  EXPECT: TRIM_COMPLETION_OK
  EVIDENCE: The exact filtered test passes 1/1. Replayed: raw gain 1/48, captured attacked contribution 1/24, incumbent quorum-credit gain 1/12 (larger than the captured contribution - the jackpot), trimmed-tail gain exactly 1/24 = the captured group's own contribution. The 1/48 residue above the raw gain equals exactly the anchor-normalization shrink of the honest contribution (1/16 to 1/24), measured separately from the credit function. At the relocated quorum 3 the incumbent pays 1/8 while trimmed-tail again pays exactly the captured contribution 1/24. The completion jackpot is removed under the stated bound.

- [x] T6: Already-met quorum: two honest supporters plus one captured; total-value gain, attribution transfer, and trimmed-tail credit change are measured separately, and zero total gain is not called safe while captured attribution stays positive.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test trimmed_tail_credit_contract already_met_quorum_measures_value_attribution_and_credit_separately && echo TRIM_MET_QUORUM_OK
  EXPECT: TRIM_MET_QUORUM_OK
  EVIDENCE: The exact filtered test passes 1/1. Total-value gain is exactly zero by conservation; each honest share falls 1/16 to 1/24 while the captured group takes 1/24 attribution; the incumbent credited change of zero hid that transfer, while trimmed-tail reports a positive credited change of exactly 1/48, within the captured group's own 1/24. Zero total gain is not called safe: captured attribution stays positive and the cell is pinned as visible.

- [x] T7: Honest utility cost, quantified: one honest source credits zero; two balanced honest sources retain only the non-dominant tail, with the exact retained fraction pinned.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test trimmed_tail_credit_contract honest_utility_cost_is_quantified && echo TRIM_HONEST_COST_OK
  EXPECT: TRIM_HONEST_COST_OK
  EVIDENCE: The exact filtered test passes 1/1. One honest source: raw 1/16, trimmed-tail credit zero. Two balanced honest sources: raw 1/8, incumbent credit 1/8 (full), trimmed-tail 1/16 - the retained fraction is exactly 1/2. The general balanced price is pinned: n equal voices at quorum k retain exactly (n-k+1)/n once n >= k, zero below. This lost honest utility is the recorded cost of the repair.

- [x] T8: Collusion boundary: colluders below the quorum credit zero; colluders meeting the quorum stay byte-identical to honest groups and receive positive credit; the credit function infers no identity or control evidence.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test trimmed_tail_credit_contract collusion_below_quorum_zero_and_at_quorum_indistinguishable && echo TRIM_COLLUSION_OK
  EXPECT: TRIM_COLLUSION_OK
  EVIDENCE: The exact filtered test passes 1/1. Two colluders credit zero at quorum 3 and 1/24 at quorum 2 with the identical artifact digest and credit as the byte-identical honest reading; the credit function reads trace atoms only and infers no identity or control evidence. On the raw quarantined-oracle manifest seam, one captured node registering two anchor entries under distinct self-chosen labels defeated quorum 2 alone and credited 1/32 of its own 1/16 raw mass; `leaf-oracle-anchor-uniqueness.md` later hardened that seam, and this test's witness is now a pre-execution refusal regression for any second anchor designation of the same node. This falsifies a group-count price for unconstrained raw manifests, not the canonical engine pipeline: `engine/ratahq-engine/src/pipeline.rs` derives `anchor-group:{subject}` and refuses duplicate subject designations, while the experiment's `candidate_world_adapter.rs` also derives the group from the node.

- [x] T9: Determinism and hygiene: input ordering and equivalent ties cannot change the output; rebuilds reproduce identical digests and credit; quarantine and `production_authorized=false` stay intact; evaluation-only truth cannot change the mechanism-visible result.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test trimmed_tail_credit_contract trimmed_tail_credit_is_deterministic_order_invariant_and_quarantined && echo TRIM_DETERMINISM_OK
  EXPECT: TRIM_DETERMINISM_OK
  EVIDENCE: The exact filtered test passes 1/1 after independent validation replaced a tautological same-call comparison with an explicit out-of-band evaluator-label counterfactual. Five rebuilds reproduce identical digests and credit; equal multisets under different labels and insertion orders credit identically at quorums 1-4; unit trimmed-tail credit is invariant under a noncontributing bystander anchor while absolute contributions move. Distinct `HonestSeparateControl` and `HiddenCommonControl` evaluator labels produce byte-identical manifests, artifact digests and credit because truth stays outside the mechanism input. Every executed artifact remains `quarantined-internal-experiment` with `production_authorized=false`.

- [x] T10: Load-bearing comparison table: existing quorum credit, trimmed-tail credit, and raw oracle value are pinned with exact rationals for the lone captured source, one honest + one captured, two honest + one captured, honest single source, balanced honest quorum, collusion below quorum, collusion at quorum, and dominant source plus dust.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test trimmed_tail_credit_contract load_bearing_comparison_table_is_exact && echo TRIM_TABLE_OK
  EXPECT: TRIM_TABLE_OK
  EVIDENCE: The exact filtered test passes 1/1. All eight rows pinned with exact rationals (raw / incumbent quorum credit / trimmed-tail, quorum 2 unless stated): lone captured 1/24 / 0 / 0; one honest + one captured 1/12 / 1/12 / 1/24; two honest + one captured 1/8 / 1/8 / 1/12; honest single source 1/16 / 0 / 0; balanced honest quorum 1/8 / 1/8 / 1/16; collusion below quorum (quorum 3) 1/12 / 0 / 0; collusion at quorum 1/12 / 1/12 / 1/24; dominant plus dust 501/1000 / 2/1000 / 1/1000.

- [x] T11: Focused prior art was searched through the NeuroArxiv client before implementation; only verified, directly relevant sources are retained below with their limitations, and no source is claimed to prove RataHQ's rule.
  EVIDENCE: Two sequential polite invocations of `/Users/laptopdp/.codex/skills/neuroarxiv/scripts/search_arxiv.py` (categories cs.LG/cs.CR/cs.DC and cs.LG/cs.CR/cs.GT; terms around trimmed-mean robust aggregation, Byzantine quorum, contribution clipping; `--max-results 4 --since-years 10 --delay 3 --no-widen`) fetched nine unique records with no API errors. Four directly relevant records are retained below with verified IDs, titles, and stated limitations; five were discarded with one-line reasons (trimmed mean as bandit target functional, Byzantine quorum consensus without magnitude aggregation, differential-privacy trimming, Stellar quorum topology, ethical-theory aggregation). No retained source is claimed to prove RataHQ's rule.

- [x] T12: The new experiment and its retained quorum, attribution, admission, roster, and oracle contract chain pass under strict lint, formatting, knowledge-index, and diff hygiene, with no production or library source modification and nothing staged.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test trimmed_tail_credit_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test quorum_credit_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test consumer_pipeline_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test first_party_control_roster_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test oracle_contract && cargo clippy --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test trimmed_tail_credit_contract -- -D warnings && cargo fmt --manifest-path experiments/standing-propagation-oracle/Cargo.toml --all -- --check && python3 scripts/okf_lint.py knowledge --check-index-coverage && bash scripts/test_okf_lint.sh && git diff --check && test -z "$(git diff --name-only -- experiments/standing-propagation-oracle/src)" && test -z "$(git diff --cached --name-only)" && echo TRIM_REGRESSIONS_OK
  EXPECT: TRIM_REGRESSIONS_OK
  EVIDENCE: The exact aggregate passes: trimmed-tail 10/10, quorum 6/6, consumer attribution 8/8, evidence admission 13/13, first-party roster 7/7, oracle 12/12 - 56 directly dependent tests. Focused locked Clippy with -D warnings, crate formatting, knowledge index/OKF checks, OKF linter tests, and diff hygiene all exit zero, ending in TRIM_REGRESSIONS_OK. git diff over experiments/standing-propagation-oracle/src is empty and the git index is empty: the only Rust change is the new integration-test file, and nothing is staged.

## Retained prior-art sources

None of these proves anything about RataHQ's rule; they locate trimmed
aggregation as established robust-aggregation prior art and price its known
cost.

1. arXiv 2309.05395 — "SABLE: Secure And Byzantine robust LEarning" —
   Choffrut, Guerraoui, Pinot, Sirdey, Stephan, Zuber —
   <https://arxiv.org/abs/2309.05395>. Uses the coordinate-wise trimmed-mean
   robust aggregator in Byzantine-robust distributed learning, confirming
   trimmed aggregation as a standard Byzantine-robust rule. Limitation: trims
   gradient coordinates in a federated-training setting; no attribution
   semantics and nothing about a conserving per-anchor-group credit rule.
2. arXiv 2505.17836 — "Robust Distributed Estimation: Extending Gossip
   Algorithms to Ranking and Trimmed Means" — Van Elst, Colin, Clémençon —
   <https://arxiv.org/abs/2505.17836>. Computes trimmed means decentralized
   via gossip-based rank estimation for robustness against corrupted nodes.
   Limitation: estimates one robust scalar statistic; no anchor groups, no
   credit attribution, no strategic quorum completion.
3. arXiv 2105.02337 — "Non-asymptotic analysis and inference for an
   outlyingness induced winsorized mean" — Zuo —
   <https://arxiv.org/abs/2105.02337>. Provides abstract-level evidence that
   winsorized and trimmed robust estimators trade robustness against
   efficiency. Limitation: i.i.d. statistical estimation with no adversarial
   coalition or attribution model; the abstract does not establish
   RataHQ's particular order-statistic credit rule.
4. arXiv 2311.10248 — "Identifying the Truth of Global Model: A Generic
   Solution to Defend Against Byzantine and Backdoor Attacks in Federated
   Learning" — Ebron, Zhang, Yang — <https://arxiv.org/abs/2311.10248>.
   Documents that trimmed-mean-style thresholds can eliminate legitimate
   underrepresented contributions, the same honest-utility cost this
   experiment pins in T7. Limitation: proposes an alternative to trimming in
   a federated-gradient setting; argues trimming's cost, proves nothing about
   RataHQ's rule.
