# Standing successor v6 independent execution boundary gates

- [x] E1: A provider-neutral module defines bounded unverified lease and terminal wire contracts whose complete job identity binds campaign, epoch, lease, executor measurement, attestation evidence digest, distinct X25519/Ed25519 public keys and validity interval.
  CHECK: cargo test --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test successor_v6_execution_contract
  EXPECT: /test result: ok/
  EVIDENCE: exact contract command passes 3/3; canonical lease and committed/burned terminal fixtures bind and recompute the complete shared job identity.

- [x] E2: The boundary is seed-free and cannot be mistaken for provider verification: it has no seed-bearing field or accessor, no public unchecked constructor, no production transport/local executor, and no public type or method whose name claims parsed evidence is verified.
  CHECK: python3 scripts/check_v6_execution_boundary.py
  EXPECT: /V6_EXECUTION_BOUNDARY_OK/
  EVIDENCE: exact static boundary command prints `V6_EXECUTION_BOUNDARY_OK`; it checks private wrapper fields, bounded parsers, canonical-byte inspection and forbidden authority, private-material, transport, process, file and signing surfaces.

- [x] E3: Exact mutation tests refuse unknown fields, malformed or reused keys, zero epoch, invalid validity intervals, recomputed-identity mismatch, unknown terminal state and committed/burned payload inconsistencies; cap+1 input refuses.
  CHECK: cargo test --manifest-path experiments/standing-propagation-oracle/Cargo.toml --test successor_v6_execution_contract mutation
  EXPECT: /test result: ok/
  EVIDENCE: exact filtered mutation command passes 1/1 (2 filtered); it covers every listed refusal plus oversized attestation-format and malformed scientific-payload cases.

- [x] E4: The additive boundary preserves formatting, strict all-target lint and every existing v6 custody, interpretation, publication and audit contract without protected-state access.
  CHECK: bash scripts/check_v6_execution_regressions.sh
  EXPECT: /V6_EXECUTION_REGRESSIONS_OK/
  EVIDENCE: exact regression command prints `V6_EXECUTION_REGRESSIONS_OK`; fmt and strict locked all-target/all-feature clippy pass, as do v5 fail-closed 4/4, v6 custody 7/7, execution 3/3, interpretation 5/5, audit 4/4 and publication 4/4.
