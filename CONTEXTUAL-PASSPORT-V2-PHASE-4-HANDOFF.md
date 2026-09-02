# Handoff prompt — Contextual Passport v2 Phase 4: reliability and stewardship derivation

Paste this whole file as the first message of a new session, or tell the session to read and execute it.

---

Repo: `/Users/laptopdp/Developer/sabrang/ratahq`, branch `main`. Read `git log --oneline -3` first; the
Phase 3 foundation and its review-hardening round landed as `11a8469`, and the Phase 3 sign-off plus
this handoff landed in the commit after it. Never commit unless explicitly asked. Never push.

## Where we are

Phases 0–3 of Contextual Passport v2 are implemented, gated, and signed off (2026-09-02). Authoritative
documents, in precedence order:

1. `CONTEXTUAL-PASSPORT-V2-IMPLEMENTATION-PLAN.md` — the plan. Sections that govern Phase 4: §9
   (reliability and stewardship model), §12.2 (`PassportDerivationParameterSet`), §13 (the twelve
   anti-circularity invariants), §14 (persistence), §18 Phase 4 checklist, §19 completion gates, §20
   non-goals, §21 current handoff state.
2. `CONTEXTUAL-PASSPORT-V2-PHASE-0-RESEARCH.md` — the frozen research decision. §2 (selected
   candidate, estimand, eligible trial, Beta posterior, parameter grid, Wilson comparator, nonbinary
   outcomes), §3 (missingness, calibration, abstention), §4 (evaluation measures and the conjunctive
   gate framework), §5 (no decay), §6 (dependency and control), §8 (stewardship fixed to zero first),
   §13 (unresolved limits), §14 (implementation consequence).
3. Code you build on, all in `engine/ratahq-service/src/`: `context_contracts.rs` (Phase 1),
   `evidence_contracts.rs` (Phase 2: `UnifiedEvidenceLedger`, record refs, lifecycle status,
   resolutions), `evidence_persistence.rs` (Phase 3: `DurableEvidenceLedger`, `EvidenceKeyRegistry`,
   `EvidenceStateManifest`, `CanonicalContinuityRosterWire`, `shared_control_budget`,
   `InspectionRequestor`), re-exported through `lib.rs`. Exact arithmetic lives in
   `engine/ratahq-engine/src/rational.rs` (`Rational`, a checked `BigRational`).
4. Gate convention: `gates/contextual-passport-v2-phase3/leaf-persistence.md`, its runner
   `scripts/check_contextual_passport_v2_phase3.py`, and `GATES.md` entry `G123`. Mirror these for
   Phase 4.

If any instruction below conflicts with the plan or the research decision, stop and flag it; do not
invent semantics.

## What Phase 4 is (plan §18)

- Implement the selected conservative reliability candidate family with exact/reproducible arithmetic
  where practical.
- Implement favorable/adverse separation, uncertainty, minimum support, calibration, recency,
  default-disabled transfer/decay successors, independence, and group caps.
- Implement separately bounded field stewardship without double counting.
- Materialize only reproducible Reliability Snapshots with complete lineage.

The first candidate is fixed by research §14: context-specific conservative Beta posterior, Wilson as
a comparator only, dependency/control accounting, no decay, no vocabulary transfer, stewardship bonus
fixed to zero. Later candidates are explicit ablations or successors, never silent additions.

## Hard constraints

- Additive only. Production still returns direct evidence plus typed `propagation-not-authorized`.
  No API surface, no fixture, no database-served score, no projection, no person-facing output, no
  production behavior change. `DurableEvidenceLedger` and `UnifiedEvidenceLedger` stay admission and
  persistence boundaries; derivation reads from them and never writes back (invariant 4).
- Every derived value carries complete lineage: input record digests, method identifier, parameter-set
  digest, vocabulary pack and mapping-set versions, control/continuity lineage, calculation cutoff
  epoch, and the evidence state manifest digest it was derived under. A snapshot that cannot
  reproduce exactly from its declared inputs is refused (invariant 12).
- `PassportDerivationParameterSet` is a versioned, digest-bound wire object (plan §12.2): immutable,
  complete, activated only at a run boundary, carried in every result. No runtime input may mutate
  it. Recency/decay and vocabulary transfer must be present as parameters and must be `disabled` in
  the first candidate; stewardship bonus ceiling must be zero in the first candidate.
- Arithmetic: counts, posterior mean, caps, budgets, and every comparison use `Rational` exactly.
  Beta credible-interval quantiles and the Wilson bound are not rational in general. Decide this
  FIRST and record it in a short design note before writing derivation code. Recommended: a
  deterministic bounded-precision evaluation with a frozen precision parameter inside the parameter
  set, rounding every lower bound downward and every upper bound upward (conservative), with a test
  that proves bit-identical replay and monotone conservatism. Floats without a frozen precision and
  rounding direction are not acceptable.
- Fail closed. Abstention is a typed result with every applicable reason from research §3, never a
  zero and never an adverse finding (invariant 10). Adverse signals stay staged and nonnumeric (plan
  §7); favorable and adverse never cancel into one scalar (invariant 9).
- Eligible trials only (research §2.1): assessment before outcome, predeclared interpretation,
  terminal resolution before cutoff, adequate authority, recorded observation opportunity, no
  dependence on Passport output, one canonical dependency per copied observation, no current-event
  self-weighting. Unresolved is not failure; copies are not trials.
- Dependency and control (research §6): collapse copies to one dependency, cluster by known
  dependencies, assign one bounded budget per canonical control group per context and epoch using
  `shared_control_budget` through the restricted safety requestor, aggregate cluster-bounded evidence
  only, keep unknown control as uncertainty (cap or unavailable, never accusation).
- Every one of the twelve anti-circularity invariants in plan §13 gets at least one named refusal
  test. Every governed parameter gets a bound refusal test. No existing test may be edited to pass.
- Style: match the fail-closed style of `evidence_persistence.rs`; `cargo fmt --all` at the end;
  `cargo clippy --workspace --all-targets -- -D warnings` clean; honest-red discipline (an absent
  database never produces green).

## Deliverables

1. A design note (short, in a new §22 of the plan or a `CONTEXTUAL-PASSPORT-V2-PHASE-4-DESIGN.md`)
   recording: the arithmetic decision above, the exact reliability key (plan §9.1), the eligible-trial
   gate, the abstention reason enumeration, the snapshot lineage fields, and which research §2.3
   grid values are implemented as development candidates. Do this before code.
2. `engine/ratahq-service/src/reliability_derivation.rs` (or a small module family) providing at least:
   - `PassportDerivationParameterSet` wire schema `ratahq-passport-derivation-parameters/1`, digest
     bound, with the §12.2 fields;
   - an eligible-trial extractor over the Phase 2/3 ledgers producing per-key `(S, F)` counts with
     dependency clustering and control budgets;
   - the conservative contextual Beta posterior (mean exact; lower quantile and central interval
     under the frozen precision rule), the Wilson comparator, the effective independent cluster
     count, the minimum-support and interval-width abstention checks, and favorable/adverse
     separation;
   - a separate stewardship evidence class with bonus fixed to zero and a double-counting refusal;
   - `ReliabilitySnapshot` wire schema `ratahq-reliability-snapshot/1` with complete lineage,
     `verify_snapshot` that refuses a snapshot that does not reproduce from its declared inputs, and
     no persistence path yet beyond what plan §14 permits (if §14 requires persistence in Phase 4,
     add it through the existing `Store` contract like Phase 3; otherwise keep snapshots in-memory
     and say so).
3. Tests: refusal-class tests per invariant, bound tests per parameter, determinism/replay tests,
   and matched honest-versus-adversarial micro-scenarios for Sybil, copied evidence, reciprocal ring,
   and popularity feedback proving no budget multiplication. First-class comparators from research §4
   (no publication, direct-only, local unpooled Beta, Wilson-only) must be computable so Phase 7 can
   compare against them.
4. Gate: `gates/contextual-passport-v2-phase4/leaf-derivation.md`, runner
   `scripts/check_contextual_passport_v2_phase4.py`, `GATES.md` entry `G124`. Add the `GATES.md`
   entry only when its leaf is met, because the unlazy stop hook blocks the session from stopping
   while any `GATES.md` box is unchecked.
5. Bookkeeping: update plan §18 Phase 4 boxes and §21, append dated bullets to `knowledge/log.md`
   (newest-first under the current date) and `PLAN.md` (dated journal), each with the scope-limiting
   sentence: derivation only; authorizes no Phase 5, no production activation, no external pilot, and
   no relaxation of `propagation-not-authorized`.

## Verification (finish criteria)

From `engine/`: `cargo fmt --all` then `cargo fmt --all --check`; `cargo clippy --workspace
--all-targets -- -D warnings`; `cargo check --workspace`; `cargo test -p ratahq-service`, `-p
ratahq-store`, `-p ratahq-store-postgres --lib` with 0 failures; `cargo test --workspace
--no-fail-fast` shows ONLY the 12 env-gated failures (3 `ratahq-api` process tests on
`RATAHQ_PROCESS_DATABASE_URL`, 9 `postgres_semantics` mandatory-evidence tests on
`RATAHQ_TEST_DATABASE_URL`). From the repo root: `bash scripts/test_all_gates.sh` prints
`ALL_CURRENT_GATES_OK`; `python3 scripts/check_contextual_passport_v2_phase3.py --all` still passes
(Docker is available for the disposable Postgres gate; `node` is on PATH); `git diff --check` clean;
nothing committed unless asked.

## Final report format

State-audit result; design decisions taken (especially arithmetic); per-invariant test name; per
deliverable status; deviations with rationale; test totals per crate; the env-gated failure list;
doc and gate artifacts created; confirmation nothing was committed. Keep the report short and plain.
