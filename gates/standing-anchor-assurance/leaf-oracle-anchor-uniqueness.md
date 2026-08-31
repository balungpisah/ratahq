# Oracle anchor-uniqueness hardening gates

Scope: harden the quarantined experimental oracle's manifest validation so one
node can hold at most one anchor designation,
`experiments/standing-propagation-oracle/src/oracle.rs` plus refusal
regressions in `tests/oracle_contract.rs` and
`tests/trimmed_tail_credit_contract.rs`.

Before this gate the oracle validated that every anchor references a known
node but keyed retained anchors by `(node, anchor_group, dependency_id)`, so
one node could register several anchor entries under distinct anchor-group
labels or dependency IDs, split its mass across apparent groups, and defeat
quorum-based consumer credit (the preserved trimmed-tail label witness
credited `1/32` at quorum 2 from one captured node using two labels).

The invariant hardened here: during manifest validation each anchor node may
appear at most once. Any second anchor entry for the same node returns a typed
`OracleError::Invalid` refusal with the stable message
`duplicate anchor designation for node <node>` before execution, regardless of
group, dependency ID, raw weight, or placement. No silent deduplication.

This is one narrow malformed-manifest refusal invariant on the raw
quarantined-oracle manifest seam. It is not capture detection, not Sybil
resistance, and not production readiness. Hidden control across genuinely
distinct nodes remains unresolved and byte-identical. The production engine
already enforces per-subject anchor uniqueness
(`engine/ratahq-engine/src/pipeline.rs`, `canonical_anchors` refuses
`EngineError::DuplicateAnchorDesignation`); that seam is cited, not modified.

- [x] U1: The public execution seam refuses every duplicate-node anchor form — an identical second entry, a different anchor-group label, a different dependency ID, a different raw weight, and a reordered placement — with the typed Invalid class and the stable message `duplicate anchor designation for node <node>`, returning no artifact.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test oracle_contract duplicate_anchor_designation && echo ANCHOR_UNIQUENESS_REFUSALS_OK
  EXPECT: ANCHOR_UNIQUENESS_REFUSALS_OK
  EVIDENCE: The exact filtered test `refuses_duplicate_anchor_designation_for_one_node` passes 1/1 and the check ends ANCHOR_UNIQUENESS_REFUSALS_OK. All five duplicate forms (identical second entry, different anchor-group label, different dependency ID, different raw weight, reordered placement) return a typed `OracleError::Invalid` from the public `execute` seam with the message `duplicate anchor designation for node a`; `execute` yields an `Err`, so no `ArtifactEnvelope` exists for any malformed manifest. No deduplication or max-weight entry selection occurs.

- [x] U2: Genuinely distinct anchor nodes remain accepted and execute identically: a two-anchor distinct-node manifest runs through the public seam with conserved normalization, and the canonical distinct-node contracts still pass.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test oracle_contract && echo ANCHOR_UNIQUENESS_ORACLE_OK
  EXPECT: ANCHOR_UNIQUENESS_ORACLE_OK
  EVIDENCE: The full oracle contract passes 14/14 (the 12 pre-existing tests plus the two new regressions) and the check ends ANCHOR_UNIQUENESS_ORACLE_OK. A two-anchor distinct-node manifest executes through the public seam with anchor vector `a=1/2`, `b=1/2` summing exactly to 1, `quarantined-internal-experiment` publication state and `production_authorized=false`; the canonical one-anchor manifest retains its pinned contraction `1/4` and node values `1/2`, `1/8`, `1/8`.

- [x] U3: The former trimmed-tail label-Sybil fixture now refuses before producing an artifact, while trimmed-tail credit mathematics, honest/collusive indistinguishability across genuinely distinct nodes, determinism and quarantine all remain unchanged.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test trimmed_tail_credit_contract && echo ANCHOR_UNIQUENESS_TRIM_OK
  EXPECT: ANCHOR_UNIQUENESS_TRIM_OK
  EVIDENCE: The full trimmed-tail contract passes 10/10 and the check ends ANCHOR_UNIQUENESS_TRIM_OK. The former two-label and three-label one-node witnesses both return a typed `Invalid` refusal `duplicate anchor designation for node captured` before any artifact exists. The marginal bound (473,865 enumerated additions), quorum compatibility, honest/collusive byte-identity across genuinely distinct nodes, determinism, evaluation-counterfactual noninterference and quarantine assertions all pass unchanged: no trimmed-tail mathematics was modified.

- [x] U4: Quorum credit, the consumer pipeline, evidence admission, the first-party roster, and the library suite all pass unchanged under the new invariant.
  CHECK: cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test quorum_credit_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test consumer_pipeline_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test control_evidence_admission_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test first_party_control_roster_contract && cargo test --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --lib && echo ANCHOR_UNIQUENESS_DEPENDENTS_OK
  EXPECT: ANCHOR_UNIQUENESS_DEPENDENTS_OK
  EVIDENCE: The exact aggregate passes quorum credit 6/6, consumer pipeline 8/8, control-evidence admission 13/13, first-party control roster 7/7 and the library suite 16/16 — 50 dependent tests — and ends ANCHOR_UNIQUENESS_DEPENDENTS_OK. Quarantine and production-authorization behavior are asserted throughout these suites and remain unchanged.

- [x] U5: Existing canonical manifests remain byte/output compatible: the pinned one-hop fixture still executes to the exact committed artifact digest.
  CHECK: cargo run --locked --quiet --manifest-path experiments/standing-propagation-oracle/Cargo.toml --bin standing-oracle -- experiments/standing-propagation-oracle/fixtures/one-hop.synthetic.json | python3 -c "import json,sys; envelope=json.load(sys.stdin); expected=open('experiments/standing-propagation-oracle/fixtures/one-hop.expected.sha256').read().strip(); assert envelope['artifact_sha256']==expected, envelope['artifact_sha256']; print('ANCHOR_UNIQUENESS_ONE_HOP_PINNED_OK')"
  EXPECT: ANCHOR_UNIQUENESS_ONE_HOP_PINNED_OK
  EVIDENCE: The CLI execution of `fixtures/one-hop.synthetic.json` emits an envelope whose `artifact_sha256` equals the committed pin `0ffeae71318a9a87e3a1a8d5f372624e46904c07e8009494a56e7437e1dc84b5` in `fixtures/one-hop.expected.sha256`; the check prints ANCHOR_UNIQUENESS_ONE_HOP_PINNED_OK. Independent before/after measurement: the complete pretty-printed envelope JSON is byte-identical across the change (sha256 `b4291b3d5ed774cd77aca0301d2a074aef310c9847ddfc40b09c304fc6cd01a9` on both sides).

- [x] U6: Strict hygiene holds with the engine untouched: locked all-target Clippy with `-D warnings`, crate formatting, knowledge index/OKF validation, OKF linter tests, diff hygiene, zero engine/ modifications, and nothing staged.
  CHECK: cargo clippy --locked --manifest-path experiments/standing-propagation-oracle/Cargo.toml --all-targets -- -D warnings && cargo fmt --manifest-path experiments/standing-propagation-oracle/Cargo.toml --all -- --check && python3 scripts/okf_lint.py knowledge --check-index-coverage && bash scripts/test_okf_lint.sh && git diff --check && test -z "$(git diff --name-only -- engine)" && test -z "$(git diff --cached --name-only)" && echo ANCHOR_UNIQUENESS_HYGIENE_OK
  EXPECT: ANCHOR_UNIQUENESS_HYGIENE_OK
  EVIDENCE: Locked all-target Clippy with `-D warnings` and the crate `cargo fmt --check` exit zero; `okf_lint.py --check-index-coverage` reports `INDEX COVERAGE: complete` and `OKF 0.2 VALID`; `test_okf_lint.sh` reports `OKF_LINTER_TESTS_OK`; `git diff --check` is clean; `git diff --name-only -- engine` is empty (engine seam untouched); the git index is empty (nothing staged); and the check ends ANCHOR_UNIQUENESS_HYGIENE_OK.
