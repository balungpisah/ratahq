# Gates: engine-math

Scope: MATH-01 artifact binding. Own `engine/ratahq-engine/**`. Full matrix in `audit/2026-09-05/math.md` MATH-01. PLAN.md contract 12.

- [x] G1: MATH-01 regressions pass.
  CHECK: python3 audit/2026-09-05/check_regression.py engine ratahq-engine MATH-01
  EXPECT: REGRESSION_PASSED: MATH-01:
  EVIDENCE: REGRESSION_PASSED: MATH-01: 8 executed. Tests: mismatched 9/10+1/10 weights; nonexistent sink edge + forged sink identity; disconnected 0→2 then 3→2; wrong origin/final/empty-hop origin; false KnownIndependent on common-control hop; valid multi-hop node+sink+empty-hop sink+unequal 1:3 weights+empty partial; budget N/C/X negatives plus clipping 3 / 1/2 / 5/2 / 0; MATH-01c validate+attribute copy declared digest while verify_binding refuses. Store adapters already call this same function; store crates were not edited.

- [x] G2: Engine crate formats.
  CHECK: cargo fmt -p ratahq-engine --manifest-path engine/Cargo.toml -- --check
  EVIDENCE: `cargo fmt -p ratahq-engine -- --check` from engine/ exit 0, empty diff.

- [x] G3: Engine crate tests pass locked with all features.
  CHECK: cargo test --locked -p ratahq-engine --manifest-path engine/Cargo.toml --all-features
  EXPECT: test result: ok.
  EVIDENCE: `cargo test --locked -p ratahq-engine --all-features` → test result: ok. 81 passed; 0 failed; 0 ignored (lib); 0 doc-tests.

- [x] G4: Four improvement passes recorded (implement, expert re-read, defect hunt, polish).
  EVIDENCE: Pass 1 implement: exact encodable normalized weights; one hop validator for node and sink atoms (edge, identity, control, continuity, origin, terminal under extra-graph sink convention); budget N/C/X in validate (hence verify_binding). Pass 2 expert: no global mass=1; empty terminals still bind; docs split validate/attribute/scores (declared digest) from verify_binding (authenticated). Pass 3 defect hunt: sink hops were the original skip — added forged identity on a real sink edge; empty-hop sink origin absorption; 1+3 raw weights bind as 1/4+3/4; 9/10+1/10 still validates then fails binding. Pass 4 polish: rustfmt; attribution/revocation wording so an unchecked digest is not described as verified. This crate has no CLI (`[[bin]]` absent). Fourth pass found nothing further to change.

Conservation equations (declared, no global mass=1):
- N: `input_mass`, `allocated_mass`, `clipped_mass`, `unused_budget` are each nonnegative.
- C: `allocated_mass + clipped_mass = input_mass`.
- X: clipping and unused budget are exclusive on one key (`clipped_mass > 0` implies `unused_budget = 0` and conversely), matching min(input, budget) allocation. The governed budget itself is not a field on the artifact, so `allocated + unused = budget` is not independently checkable.
