# Standing successor v5 integration gates

- [x] I1: One bounded high-level run API owns authorization loading, stable-ledger consumption, then seed-file opening, exact census, recomputation, final validation and atomic envelope persistence.
  EVIDENCE: the sole public v5 entry delegates to one crate-private transaction in that exact order; invalid signature test proves refusal before seed open, and output uses same-directory no-clobber hard-link persistence after sync.

- [x] I2: Every V4R Blocker/Major has executable repair evidence and the retained scientific strengths remain unchanged.
  EVIDENCE: sealed key/policy/ledger, owning consume-before-seed transaction, retained seed commitment, opaque world provenance, refused public adapters, session-only report recomputation, evaluated control, bounded parsing, expiry checks and no-follow paths map one-for-one to 6 Blockers and 4 Majors; historical v4 fixture tests pass.

- [x] I3: Additive v5 fixture freezes exact implementation, sealed policy/ledger identity, seed lineage, final envelope, evaluated control and resource/disposition semantics before seed access.
  EVIDENCE: implementation `b19d47b…`, fixture bytes `e04a58b8…`, exact cell set `13fb5c9b…`, policy `875dc542…` and ledger namespace `0af8e06a…` are frozen with three strict fixture tests and thirteen mutation refusals.

- [x] I4: Full Rust, mutation, OKF and historical regressions pass; v1-v4 evidence remains byte-identical and rejected.
  EVIDENCE: `test_standing_successor_v5_core.sh` reports `ALL_STANDING_SUCCESSOR_V5_CORE_GATES_OK`; historical standing decision replay passes, v3 rejection verifies with 21 mutations, v4 fixture contracts pass, and OKF 0.2/index coverage are complete.

- [ ] I5: Fresh isolated exact-target review either authorizes exactly one descriptive session or preserves refusal; no seed/held-out/result occurs during implementation/review.
  EVIDENCE: pending
