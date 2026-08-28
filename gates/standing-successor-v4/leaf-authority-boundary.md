# Standing successor v4 authority-boundary gates

- [x] A1: One frozen Ed25519 verification key authenticates a canonical authorization domain that binds exact v4 fixture, implementation, review target/report, held-out cell set, nonce and expiry.
  EVIDENCE: `src/successor_authority.rs` defines a deny-unknown-fields canonical claims payload, validates every frozen identity against `TrustedAuthorityConfig`, and uses `ed25519-dalek` v3 `verify_strict`; `successor_authority_contract` covers payload tampering, unknown fields, wrong signatures/keys, and separately re-signed fixture/implementation/target/report/cell-set/seed substitutions.

- [x] A2: System time, not caller time, enforces validity and an atomic create-new durable ledger consumes the nonce before seed access; replay and cap-plus-one mutations refuse.
  EVIDENCE: public `verify_and_consume` obtains `SystemTime` internally, enforces issuance/expiry and a frozen maximum window, validates an existing non-symlink ledger directory, creates the exact lowercase nonce marker with `create_new`, writes the canonical authorization digest, then syncs marker and parent. The focused suite proves future/expired/overlong refusal, replay, eight-way concurrent single-winner consumption, symlink refusal, and refusal at cap before a cap-plus-one marker.

- [x] A3: A noncloneable, nonserializable consumed permit is required by every held-out world, mechanism, calibration and report seam; all unguarded public paths refuse.
  EVIDENCE: `ConsumedHeldOutPermit` has no clone/debug/serde surface; `generate_authorized_heldout_world`, `execute_successor_cell_inner`, `apply_authorized_heldout_calibration`, `analyze_authorized_heldout`, and authorized report validation each recheck the exact fixture/implementation/cell-set triple. Public generation, execution, bundle, calibration and analysis APIs reject held-out input; focused authority/world/analysis tests and all-target Clippy pass without seed access.

- [x] A4: The complete authorized held-out path is implemented and contract-tested without reading the real seed or instantiating a held-out coordinate.
  EVIDENCE: `authorized_heldout_path_is_capability_typed_without_executing_a_coordinate` compiles the guarded world, bundle/execution, calibration, report and report-validation seams as one capability-typed path; public refusal tests cover unguarded access. The test does not open the external seed, build a held-out world, consume a nonce or emit a report.
