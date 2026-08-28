# Standing successor replacement path-resource gates

- [x] H1: BoundedDepthPath counts every deterministic traversal expansion and refuses before exceeding one public hard ceiling.
  EVIDENCE: `MAX_PATH_EXPANSIONS = 65_536`; `search_paths` charges immediately before every admitted outgoing-edge inspection, including guard-rejected edges, and returns `Invalid` before inspection 65,537. `bounded_path_accepts_exact_cap_and_refuses_before_cap_plus_one` passes for 65,536 successful target edges, 65,537 target edges, and 65,537 cycle-guarded edges.

- [x] H2: The ceiling is part of canonical comparator parameters/output identity or otherwise bound so two executions cannot silently use different work limits.
  EVIDENCE: public `COMPARATOR_EXECUTION_POLICY_VERSION = "standing-comparator-execution-policy-v1"` is documented as lineage-bound together with `MAX_PATH_EXPANSIONS`, with any ceiling/accounting change requiring a version bump; `path_expansion_policy_is_public_and_versioned` pins both exact values.

- [x] H3: Hand-built cap/cap+1 cases, combinatorial branching and exact frozen-dimension development inputs are tested without held-out generation.
  EVIDENCE: `bounded_path_accepts_exact_cap_and_refuses_before_cap_plus_one` constructs only named development exact-dimension inputs at cap/cap+1; `bounded_path_counts_combinatorial_branches_deterministically` covers a 2×2 branched depth-three graph and permutation equality. Focused suite: 8 passed, 0 failed; exact boundary also passes in optimized release mode.

- [x] H4: All seven prior formulas and outputs remain byte/semantically compatible below the ceiling; historical comparator tests pass.
  EVIDENCE: v1 input/output schemas, serialized structs, method version, traversal order, tie-break and successful-output construction are unchanged. Historical exact-formula and permutation/byte tests pass; the final `cargo test --all-targets` run passes 65 tests with 0 failures, and focused `cargo clippy --lib --test comparator_contract -- -D warnings` is clean.
