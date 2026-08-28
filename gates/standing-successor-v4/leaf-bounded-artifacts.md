# Standing successor v4 bounded-artifact gates

- [x] B1: Public artifact loaders refuse bytes above exact per-artifact caps before deserialization and reject trailing or unknown data.
  EVIDENCE: `cargo test --test bounded_artifact_contract` passes 4/4, including byte and regular-file exact-cap/cap-plus-one cases, trailing JSON, strict-target unknown fields, directory and symlink refusal; `src/bounded_artifact.rs` exposes only class-bounded byte/file loaders and reads at most cap-plus-one.

- [x] B2: Rational parsing limits sign/digit/denominator work before BigInt allocation; exact-cap inputs pass and cap-plus-one fails.
  EVIDENCE: `cargo test rational::tests --lib` passes 2/2; `bounded_canonical_grammar_is_checked_before_big_integer_parsing` proves the 130-byte/64-digit exact boundary and rejects cap-plus-one, zero denominator, noncanonical signs/zeros, negative denominator and trailing data.

- [x] B3: All v1/v2/v3 fixtures and rejected-review reports remain byte-identical and their historical validators continue to pass.
  EVIDENCE: `scripts/test_standing_propagation_oracle.sh` passes every historical preregistration/report contract plus deterministic artifact digests; v3 fixture bytes remain SHA-256 `09f8a194853f2589099346afc0a771b6f691262056df292c64ae2455941695b1`. `scripts/test_standing_successor_v3_review.sh` verifies the 6/4/1/4 rejected register and passes all 21 verifier mutations.

- [x] B4: Resource, serialization and decode bounds are frozen in the v4 fixture and every output remains descriptive/nonproduction.
  EVIDENCE: v4 freeze `6b58b7c…` pins all five artifact-byte caps, rational 130-byte/64-digit limits, 40-cell/540-row/21,600-row report limits, method/path work caps and descriptive-only rejected/nonproduction disposition. Three preregistration contract tests and 11 section mutations pass.
