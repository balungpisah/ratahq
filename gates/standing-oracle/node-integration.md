# Standing oracle integration gates

- [x] I1: The pinned CLI fixture executes through the public binary and reproduces its exact artifact digest.
  EVIDENCE: `fixtures/one-hop.synthetic.json` repeatedly produces SHA-256 `0ffeae71318a9a87e3a1a8d5f372624e46904c07e8009494a56e7437e1dc84b5`.

- [x] I2: Formatting, warning-free Clippy and all unit/contract tests pass under the lockfile.
  EVIDENCE: `scripts/test_standing_propagation_oracle.sh` runs `cargo fmt --check`, Clippy with `-D warnings` and 20 current tests, including the frozen pilot evidence checks.

- [x] I3: The executable boundary and evidence boundary are indexed in the OKF bundle without changing the production disposition.
  EVIDENCE: The offline-oracle card, index and log distinguish prototype structural evidence from implementation integration or empirical validation.

- [x] I4: The prior conceptual decision and historical repository checks remain green.
  CHECK: bash scripts/test_standing_propagation_decision.sh
  EVIDENCE: The full inherited aggregate passes unchanged and ends `ALL_STANDING_PROPAGATION_GATES_OK` after the focused oracle aggregate.

- [x] I5: The repository ends with clean diff hygiene and one exact committed experimental baseline.
  CHECK: git diff --check
  EVIDENCE: Exact experimental baseline commit `19638fec2829dcebe953a363af4ddd39a899582c` contains the complete isolated crate, fixtures, tests, gates and OKF evidence; focused and historical aggregates passed before commit, and post-commit artifact verification reproduces the pinned digests.
