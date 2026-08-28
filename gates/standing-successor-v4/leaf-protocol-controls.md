# Standing successor v4 protocol/control gates

- [x] C1: Match IDs are a single canonical function of split and replicate, so no alternate outcome-bearing namespace can pass validation or seed derivation.
  EVIDENCE: `canonical_match_id` is the sole split/replicate namespace and `MatchIdentity::validate` requires exact equality before cell hashing or seed derivation; world-contract mutation tests reject alternate IDs and pin the deterministic 20-cell held-out digest.

- [x] C2: Dense differentials use all 60 paired targets with exact unsupported `1/2`, bind target identities and report both treatment-family support counts and asymmetry.
  EVIDENCE: `dense_differentials` requires 60 ordered candidate rows in each matched family, compares target/truth/utility row by row, maps unavailable scores to exact `1/2`, divides both means by 60, and reports both support counts plus their absolute difference. The 396-second runner contract passes exact recomputation over 20+20 cells.

- [x] C3: Evaluator permutation is applied through a typed evaluator-label join/evaluation surface while mechanism inputs remain byte-identical; a no-op control mutation refuses.
  EVIDENCE: `EvaluatorControlShell` materializes ordinary and permuted typed evaluator rows while preserving subject/truth/utility; validation rejects equal/no-op rows. The runner hashes one unchanged mechanism output set joined separately to both evaluator-row sets and requires distinct evaluator and joined hashes.

- [x] C4: Every decision threshold is explicitly `DescriptiveOnly` with no numeric value; advancement, winner selection and production remain structurally absent.
  EVIDENCE: `successor_analysis::MetricDefinition` now carries the zero-field `DescriptiveOnly` type for all six definitions; `cargo test --test successor_analysis_contract` passes 16/16, including all-definitions descriptive-only and the public development-calibration refusal of training and held-out rows.
