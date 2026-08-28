# Standing successor v6 publication and audit gates

- [x] P1: Local staging/publication uses descriptor-relative no-follow operations on every supported platform with one unambiguous recoverable commit point.
  EVIDENCE: safe `rustix` `OwnedFd` traversal opens every directory component with `openat(DIRECTORY|NOFOLLOW)`, creates/fsyncs a descriptor-relative 0600 stage, atomically no-clobber links, reopens/verifies exact final bytes, fsyncs the directory and removes the stage. The identical 3/3 publication contract passes on native macOS and disposable Linux/arm64 `rust:1.97.1-slim-bookworm`; symlinked directory/final, conflicting bytes and expiry refuse on both supported platform families.

- [x] P2: Wall-clock and monotonic lease validity are rechecked immediately before publication; custodian commit is idempotently recoverable after ambiguous transport failure.
  EVIDENCE: `cargo test --lib successor_v6_publication -- --nocapture` passes 3/3. `VerifiedClaim::ensure_live` is adjacent to `linkat` and is checked again by terminal verification; expiry creates no final file. An injected commit-after-success/ambiguous-response is recovered through the external client's same-campaign/same-payload recovery call and the returned signed checkpoint transition is verified.

- [x] P3: The final envelope embeds approval, claim and commit receipts, review identity, complete lineage and an independently authenticated digest.
  EVIDENCE: `successor_v6_audit.rs` embeds approval/claim/commit receipts plus genesis/claim/commit witnessed checkpoints, exact review/campaign lineage, the frozen interpretation bytes, a canonical envelope digest, and a noncircular committed-payload digest authenticated by the commit receipt; `verify_custody` reconstructs only historical read-only authority.

- [ ] P4: A bounded read-only offline verifier can deserialize and exactly recompute the saved artifact without seed derivation or any execution capability.
  EVIDENCE: implementation now rehydrates committed provenance and shares the fully replayed report core without accepting or deriving a seed; positive complete-envelope conformance remains pending because no held-out coordinate or external custody receipt is authorized.

- [x] P5: No public unbounded v6 deserialization surface exists; cap+1 strings/collections refuse during decoding before material allocation.
  EVIDENCE: public audit/custody wrappers have no `Deserialize`; total bytes, depth, per-string, per-scalar, per-container and structural-token caps run before serde. Audit 3/3, custody 6/6 and interpretation 5/5 focused tests plus `cargo clippy --all-targets -- -D warnings` pass.
