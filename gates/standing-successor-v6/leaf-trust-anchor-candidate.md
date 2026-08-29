# Standing successor v6 external trust-anchor candidate gates

- [x] T1: A bounded canonical candidate binds a nonzero epoch, ceremony/policy digests, distinct approver/custodian/executor and at least three witness organizations, endpoint hosts, TLS SPKI digests and Ed25519 keys; executor attestation root/policy/format and measurement are complete.
  CHECK: cargo test --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test successor_v6_trust_anchor_contract candidate_topology
  EXPECT: /test result: ok/
  EVIDENCE: Exact filtered command passes 2/2 (1 filtered); the accepted canonical candidate exposes all six declared roles and executor attestation constraints, while topology mutations refuse zero epoch, count/quorum escapes, weak/reused keys, reused organization/host/SPKI claims, malformed identifiers/digests and cap+1 witnesses.

- [x] T2: Every role proves possession of its declared Ed25519 key over the same domain-separated payload digest and exact role/organization identity; missing, duplicate, swapped, malformed, unknown and mutation cases refuse.
  CHECK: cargo test --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test successor_v6_trust_anchor_contract proof
  EXPECT: /test result: ok/
  EVIDENCE: Exact filtered command passes 1/1 (2 filtered); deterministic synthetic test signers prove the valid path, and missing, duplicate, reordered, signature-swapped, malformed, unknown-role, role/organization-bound, signature, payload and declared-key mutations all refuse.

- [x] T3: The public boundary explicitly reports administrative independence as unverified and exposes no custody-policy constructor, frozen-fixture conversion, signer/private key, transport, filesystem, seed or execution capability.
  CHECK: python3 scripts/check_v6_trust_anchor_boundary.py
  EXPECT: /V6_TRUST_ANCHOR_BOUNDARY_OK/
  EVIDENCE: Exact static command prints `V6_TRUST_ANCHOR_BOUNDARY_OK`; it confirms the sole independence status is `UnverifiedSelfAssertion`, public fields and deserialization are absent, parsing is bounded/canonical, proof bindings are complete, and signer, constructor, conversion, transport, filesystem, process and live-module bridges are absent.

- [x] T4: Formatting, strict all-target lint and focused custody, execution-wire, capability-containment and trust-anchor contracts pass without protected-state access.
  CHECK: bash scripts/check_v6_trust_anchor_regressions.sh
  EXPECT: /V6_TRUST_ANCHOR_REGRESSIONS_OK/
  EVIDENCE: Exact regression command prints `V6_TRUST_ANCHOR_REGRESSIONS_OK`; all three static boundary checks, formatting and strict locked all-target/all-feature Clippy pass, with custody 7/7, execution-wire 3/3 and trust-anchor 3/3 contracts passing.
