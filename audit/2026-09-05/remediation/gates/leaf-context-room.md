# Gates: context and room projection

Scope: MATH-07, MATH-08, room-side MATH-06 encodability. Own `context_contracts.rs` and `room_moderation_projection.rs`. Keep quarantined. PLAN.md 18, 19, 17-room.

- [x] G1: MATH-07 regressions pass.
  CHECK: env CARGO_TARGET_DIR=/tmp/ratahq-context-room-target python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-07
  EXPECT: REGRESSION_PASSED: MATH-07:
  EVIDENCE: REGRESSION_PASSED: MATH-07: 4 executed. Tests: expired mapping reuse through active set refuses; exact expiry now=expires_at refuses and now=expires_at-1 admits; future-effective mapping evaluated earlier refuses; room cannot outlive selected mapping while a shorter room with the same refs admits; secondary mapped context cannot outlive its mapping; room expiry equal to mapping expiry admits.

- [x] G2: MATH-08 regressions pass.
  CHECK: env CARGO_TARGET_DIR=/tmp/ratahq-context-room-target python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-08
  EXPECT: REGRESSION_PASSED: MATH-08:
  EVIDENCE: REGRESSION_PASSED: MATH-08: 1 executed. Table: A:x→B:y Incompatible plus A:y→B:x ExactEquivalent admits; same-pack reverse still refuses; pack-id shared with versions 1 vs 2 admits; same directed endpoints with mixed relations still refuse.

- [x] G3: Room MATH-06 regressions pass (prefix isolated from reliability MATH-06).
  CHECK: env CARGO_TARGET_DIR=/tmp/ratahq-context-room-target cargo test --locked -p ratahq-service --manifest-path engine/Cargo.toml --all-features remediation_math_06_room -- --nocapture --test-threads=1
  EXPECT: test result: ok.
  EVIDENCE: lib `test result: ok. 2 passed; 0 failed; 0 ignored`. `remediation_math_06_room_unencodable_product_refuses` (1/10^32 × 1/10^33 → ArithmeticUnavailable, no rounding); `remediation_math_06_room_projection_rationals_round_trip` (coprime overlapping-group projections serde round-trip and every parsed rational is_encodable). Cargo exit 0.

- [x] G4: Owned files format.
  CHECK: rustfmt --edition 2024 --check engine/ratahq-service/src/context_contracts.rs engine/ratahq-service/src/room_moderation_projection.rs && printf 'FMT_OK\n'
  EXPECT: FMT_OK
  EVIDENCE: `rustfmt --edition 2024 --check` on the two owned files exited 0 and printed FMT_OK.

- [x] G5: Room projection stays quarantined (no production consumer activation).
  CHECK: python3 -c "from pathlib import Path; t=Path('engine/ratahq-service/src/consumer.rs').read_text(); assert 'ratahq-room-moderation-projection/1' not in t; print('ROOM_PROJECTION_QUARANTINED')"
  EXPECT: ROOM_PROJECTION_QUARANTINED
  EVIDENCE: ROOM_PROJECTION_QUARANTINED. `production_contract_remains_outside_projection_module` still asserts consumer.rs omits ROOM_MODERATION_PROJECTION_SCHEMA and that schema remains `ratahq-room-moderation-projection/1`.

- [x] G6: Four improvement passes recorded (implement, expert re-read, defect hunt, polish).
  EVIDENCE: Pass 1 implement: descriptor `require_active` on each selected mapping; room lifetime ⊆ mapping ∩ set ∩ source/target pack windows; mapping incompatibility keys are unordered (pack-id, pack-version, concept-id) endpoints; room outputs refuse via `ArithmeticUnavailable` when `is_encodable` fails. Fail-first: MATH-07 0 passed/3 failed, MATH-08 0 passed/1 failed, unencodable product did not refuse. Pass 2 expert: check the raw quantile×ceiling product before the headroom min so an unencodable intermediate cannot become a silent zero; re-check mapped target pack activity at descriptor use; rename helper `require_room_encodable` so it does not collide with reliability MATH-06. Pass 3 defect hunt: secondary context cannot outlive its mapping; equal mapping/room expiry still admits; same-directed mixed relations still refuse; quarantine test stopped pinning the reliability parameter schema after that leaf moved it to `/2`. Pass 4 polish: rustfmt owned files; single mapping-window mutation in fixtures; drop unused clone. Fourth pass found nothing further in the two owned files.
