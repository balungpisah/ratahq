# CLOSE-04 independent review — the five open tickets (2026-09-08)

Reviewer: Muse Code, powered by Meta Muse Spark.

Independence statement: I authored none of `engine/ratahq-service/src/reliability_derivation.rs`,
none of any `remediation_math_*` test, and none of the 2026-09-07/08 audit commits. In particular I
did not write `remediation_math_02_registered_outcome_type_must_match_the_settled_outcome` or
`remediation_math_09_stewardship_stays_quarantined_and_unscorable`. Everything below was produced
in this session from the current tree at `d2d3951`, by reading source, re-running the ticket
regressions, breaking guards on purpose (each mutation reverted with `git checkout --`, tree
verified clean afterwards), and by an independent Python oracle (`/tmp/math05_oracle.py`, kept for
re-running; exact bit-for-bit transcription into Rust verified with temporary tests, also reverted).

Method note, carried forward from the handoff: green tests are not evidence. Every guard below was
challenged by mutation. Where mutation could not settle a question (MATH-05's sub-ulp probes), I
settled it with an independent high-precision oracle instead of recording a pass — and I say
exactly where the committed tests are weaker than the claim.

Headline verdicts:

| Ticket | Verdict |
| --- | --- |
| MATH-02 (no retrofit of prospective declarations) | VERIFIED (behavior; named guard is redundant, documented) |
| MATH-05 (interval enclosures) | VERIFIED (by independent oracle; committed tests are weak detectors) |
| MATH-09 (stewardship quarantine) | VERIFIED |
| PERSIST-03 (lifecycle compare-and-swap) | WEAK (memory path verified; live-PostgreSQL path not executable here) |
| CLOSE-04 (aggregate) | WEAK — arithmetic holds; model validity is out of scope by definition |

No counterexamples falsifying any intact-code claim were found. Details per ticket follow.

---

## MATH-02 — VERIFIED (behavior; the named comparison is redundant, not dead)

Claim: a prospective reliability declaration cannot be retrofitted to an outcome it did not
register for.

### What the test actually exercises

`remediation_math_02_registered_outcome_type_must_match_the_settled_outcome`
(`engine/ratahq-service/src/reliability_derivation.rs:3170`) registers `other-outcome-type`
against a real `binary-support` outcome and asserts abstention with zero counts. It passes, but —
as its own comment admits — it does **not** reach the `outcome_type` comparison in
`registration_eligible` (`reliability_derivation.rs:865`). The declaration is dropped earlier, at
the `declaration_matches_key` prefilter (`reliability_derivation.rs:507-510`), which requires
`declaration.outcome_type == key.outcome_type` (`:743`) before `collect_declared_trial` ever runs.

I confirmed this partition by mutation (each reverted afterwards, tree clean):

- M2a — neutered only the `registration_eligible` comparison (`==` replaced with a tautology):
  all 5 MATH-02 tests still pass. The comparison changes nothing observable in the tested
  scenario; the prefilter refuses first.
- M2b — removed `outcome_type` from **both** `declaration_matches_key` and
  `registration_eligible`: the mismatch test FAILS (the foreign declaration settles). So no
  hidden third layer enforces this; the two layers jointly own the behavior.
- M2c — inverted the `registration_eligible` comparison (`==` to `!=`): 3 honest-cut MATH-02
  tests fail. The branch is live on the honest path, not dead code.

The `registration_eligible` comparison is reachable in exactly one scenario the committed test
does not construct: key and declaration agreeing on a foreign outcome type (bypassing the
prefilter together). There it is the operative guard, and M2c proves it evaluates. Redundant in
the tested scenario, load-bearing in that one. The in-test comment says this; it is accurate.

### Retrofit paths the test does not cover, checked by reading

- Maturity rules: `maturity_horizon_seconds` is committed in the registration digest
  (`registration_digest`, `:2025`) and maturity enters coverage only through
  `matures_at_unix_seconds` (`:971-976`) gated by the calculation cutoff. A declaration cannot
  adopt a different horizon after the fact without changing its digest, which breaks the
  assessment's protected reference.
- `declared_at_unix_seconds`: digest-committed (`:2013`) and checked three ways in
  `declaration_precommitted` (`:816-829`): digest pinned in the assessment's protected
  references, `declared_at <= assessment.occurred_at`, and both strictly before the outcome's
  `occurred_at`. Post-hoc backdating requires forging a new declaration and planting its digest
  in an already-admitted assessment record.
- Protected-reference chain: a resolution naming an existing but wrong assessment is a hard
  `Err(LedgerEvidenceMismatch)` (`:794-800`), not a silent mis-settlement. Fail-closed.
- Residual, named honestly: `occurred_at` timestamps are caller-supplied envelope claims; only
  `ingested_at` comes from the ledger clock, and it gates the cutoff, not chronology. So
  chronological precommitment is exactly as strong as timestamp authenticity at admission — an
  admission-layer property, outside this derivation ticket.

Verdict MATH-02: VERIFIED. The no-retrofit behavior holds through two jointly-sufficient layers
plus digest-committed maturity/timing plus fail-closed linkage errors.

---

## MATH-05 — VERIFIED by independent oracle (committed tests are weak detectors)

Claim: published intervals actually enclose the true value.

### The mutation result first, honestly

I reproduced the handoff probe: `certified_sqrt_upper` returning `low` instead of `high` — a
strict under-estimate that falsifies the "certified upper" claim outright — leaves all 3 MATH-05
tests **and all 42 `reliability_derivation` tests** green. The binary search ends with
`low + 1 == high`, so the error is one unit at `extra_places`, finer than the published
`quantile_decimal_places`. The committed tests assert enclosure inside oracle windows wider than
one internal ulp, so they cannot see this class of violation. This confirms the handoff's point:
mutation cannot settle MATH-05. What settles it is the oracle below.

### Independent oracle (not the repository's own routines)

`/tmp/math05_oracle.py` re-implements `certified_sqrt_upper`, `floor_to_i64`,
`decimal_outward_rational`, `wilson_lower_bound`, `atanh_bound`, `ln_bound` (+`ln2_bound`,
`ln_on_half_to_one`), `exp_positive`/`exp_bound`, `certified_power`, against truth from Python
`Decimal` at 100 digits (and exact `Fraction` algebra where applicable). Transcription fidelity
was verified, not assumed: temporary Rust tests (reverted) asserted exact string equality with
oracle-predicted values — 4 Wilson fixtures including `wilson(7,3,2401/625,6) = 396773/1000000`,
`certified_sqrt_upper(2401/625,10) = 49/25` exactly, `exp_positive(3,64)` and `(1,64)` interval
endpoints, `ln_bound(1/2,64)` endpoints, `certified_power(39/40,2,128)` endpoints. All passed;
the port is bit-for-bit faithful on every path it checks.

Settled answers to the handoff's four questions:

1. **Is `extra_places` always large enough?** The question dissolves on inspection, in the
   code's favor: every internal error is **one-sided in the safe direction**, so its magnitude
   is irrelevant to validity, only to tightness. `certified_sqrt_upper` returns the smallest
   grid multiple whose square is `>= value` (binary-search invariant: `high` always satisfies;
   verified by reading `:1860-1887`), i.e. error in `[0, 10^-extra)`, always an over-estimate.
   Wilson then over-estimates the subtracted radius (both factors upper-bracketed) and floors
   outward — each step moves the published lower bound *down*. The Wilson path uses
   `extra = max(decimal_places + 4, 8)` with admitted `decimal_places` in 4..9
   (`reliability_derivation.rs:32-33,1809`); the Beta path uses a fixed 12
   (`CERTIFIED_SQRT_EXTRA_PLACES`, `:38`). Sweep: 18 radicands from `10^-64` to `10^64` ×
   extras {8,9,10,12,13} — every result `>=` true sqrt, gap `< 10^(-extra+1)`. Inputs too large
   for the `i64` grid (e.g. encodable `10^63`) do not mis-estimate: a temporary test confirmed
   `certified_sqrt_upper` and `wilson_lower_bound` both return `Err` (fail-closed via checked
   arithmetic), and that test passed. VERIFIED.
2. **`decimal_outward_rational` direction, ties, zero?** Floor for lower bounds, ceiling for
   upper (`:1889-1916`); exact ties return the exact value in both directions; zero maps to
   zero; negatives are refused; the `> 1` cap is unreachable for its callers (Wilson lower `<=
   1` since `lower <= center/denom <= 1`; Beta quantiles lie in `[0,1]`). Oracle unit checks on
   ties, zero, thirds, and boundary-adjacent values all hold with `hi - lo <= 1 ulp`.
   VERIFIED.
3. **Is `wilson_lower_bound` still a true lower bound with upper brackets inside?** Yes — an
   upper bracket inside a *subtracted* term is the correct direction (subtract more, bound
   lower). Clipping a negative intermediate to zero is safe: the exact Wilson lower is `>= 0`
   always (`center^2 - radius^2 = p_hat^2 (1 + z^2/n) >= 0`, checked algebraically). Sweep: 15
   `(successes, failures, z^2)` cases — `(7,3)`, `(0,k)`, `(k,0)`, `(1,1)`, `(1024,0)` with
   `z^2 = 1024`, `z^2` from `10^-12` to `10^12`, counts to `2^40` — × published places {4,6,9}:
   every published value `<=` Decimal-100 truth, nearly all within 3 published ulps (extreme
   `z^2` degrades to conservative-but-valid, e.g. `z^2 = 10^12` publishes 0 against truth
   `10^-12`). One oracle artifact noted and resolved: for `s = 0` the exact Wilson lower is
   identically 0 (`center == radius`), while Decimal-100 `sqrt()` rounding printed truth as
   `-9.1e-102`; sub-`1e-90` "truth" values are oracle noise, treated as exact zero, after which
   the full sweep reports ALL-ENCLOSURES-HOLD. VERIFIED.
4. **`exp_positive` / `ln_bound` enclosure-or-refusal?** Both return valid enclosures or
   `ArithmeticUnavailable` — never a narrowed non-enclosure. `atanh_bound`'s remainder
   `|u|^(2n+3) / ((2n+3)(1-u^2))` is a valid geometric domination (successive-term ratio `<
   u^2`); on term exhaustion the loop returns the wide-but-valid interval, and only a remainder
   `>= 1` refuses. Codex C's stale complaint is fixed: the Taylor loop now waits out initial
   `ratio >= 1` terms and dominates the tail geometrically (`:1762-1769`); `exp_positive(3,64)`
   succeeds while `(64,64)` and `(65,64)` refuse, exactly as the committed boundary test
   asserts. `ln_bound` halves into `[1/2, 1]` and subtracts with flipped `ln2` bounds in the
   correct direction (`:1668`). Oracle: 9 exp cases (incl. all three refusals), 9 ln cases
   (incl. `x = 0` and `x = 2` refusals), tiny-term-budget enclosure-or-refusal, 3
   `certified_power` enclosures, plus the in-test tiny-alpha fixture (`alpha ~ 0.0365`, `p =
   39/40`, 128 terms) recomputed independently: encloses truth (`0.5 + 5.39e-63`) with published
   `[0.499999999, 0.500000001]`, inside the test's Decimal-110 window. VERIFIED.

A note on `certified_power`'s confusing shape: `certified_power(base, exponent)` computes
`base^(1/exponent)` (the `exponent == 2` arm correctly calls the *sqrt* bracket, since
Beta`(a,1)` quantiles are `p^(1/a)`). Naming is misleading; semantics are consistent at both
call sites. Not a defect.

Verdict MATH-05: VERIFIED over the admitted domain — by the oracle, not by the committed tests,
which remain weak detectors of sub-ulp internal error. If the owner wants the tests to match the
claim, the cheapest load-bearing addition would assert exact published strings (e.g.
`396773/1000000`) rather than window membership; I add no regression here (see "Regressions" —
deliberately none), I only record that the current windows cannot see the M5a probe.

---

## MATH-09 — VERIFIED

Claim: stewardship stays quarantined and unscorable.

Codex C's three reasons describe code that no longer exists; I verified the removal is complete,
not merely asserted:

- `StewardshipSummary` is constructed empty-and-zero at the only derivation construction site
  (`reliability_derivation.rs:650-653`); the room-projection test fixture does the same
  (`room_moderation_projection.rs:949-952`).
- `ParticipantInfluence.stewardship_bonus` is always `Rational::zero()` (`:439`); the
  `total_influence` sum at `:494-498` adds it, which is dead `+ 0` arithmetic, not a scoring
  path.
- Defense in depth at the projection boundary: any snapshot carrying a non-zero stewardship
  bonus *or* a non-zero `stewardship_bonus_ceiling` is refused
  (`room_moderation_projection.rs:376-382`).
- Parameter admission refuses any non-zero `stewardship_bonus_ceiling`
  (`reliability_derivation.rs:1425`).
- Public HTTP: no `DurableEvidenceLedger` or `room_moderation` in `ratahq-api` (as CLOSE-01
  established); the restored quarantine guard
  `production_contract_remains_outside_projection_module` passes here, and the full service
  phase-5 gate is green (191 passed, 0 failed, `CPV2_PHASE5_SERVICE_OK`).

Mutation: deleting the ceiling guard makes
`remediation_math_09_stewardship_stays_quarantined_and_unscorable` FAIL (re-run this session;
reverted). The ticket's own regression is load-bearing on exactly the property it names. (I am
not its author, so this counts as the independent eyes the ticket was waiting for.)

Verdict MATH-09: VERIFIED. No path computes stewardship influence anywhere the test does not
look — I swept `stewardship` across `ratahq-service` and `ratahq-api` and read every
non-test hit.

---

## PERSIST-03 — WEAK (memory path verified; live-PostgreSQL path not executable here)

Claim: concurrent or uncertain evidence writes cannot acknowledge an unreplayable history.

What changed since Codex C is real: both adapters now compare `expected_lifecycle_revision`
(`engine/ratahq-store/src/memory.rs:981-986`; `engine/ratahq-store-postgres/src/lib.rs:2253-2259`,
the latter inside a serializable transaction behind `SELECT ... FOR UPDATE` on the target row,
`:2237-2244` — the correct pattern). The `evidence_contracts.rs` line Codex C called a false CAS
assertion is now the honest field comment at `:1170-1173`: "only the store can enforce the
durable compare-and-swap fence." Confirmed by reading.

Mutation (reverted): disabling the memory-adapter comparison makes exactly two regressions fail
— `remediation_persist_03_simultaneous_handles_leave_one_transition` (service) and
`remediation_persist_03_transition_cas_is_atomic_and_duplicate_first` (store). These two are the
CAS-decisive guards. Notably, `stale_two_writer_refuses_unreplayable_pairs` still passes with
the store CAS disabled, because the ledger resyncs from the store and refuses
`TransitionForbidden` at its own layer — it is a ledger-resync test, not a store-fence test.
That partition is worth keeping in mind if these tests are ever cited as "the CAS proof": the
CAS proof is the simultaneous-handles pair plus the store unit test, both of which I broke and
watched fail.

Covered on the in-memory adapter: stale two-writer (3 kind-pairs), simultaneous handles, and
fault-injection commit-then-error (`cancellation_and_commit_then_error_reconcile`: fail-before-
commit leaves no transition and no poison; commit-then-fail still acknowledges the committed
`Withdrawn` with reopen equality; commit-then-journal-tamper poisons and refuses inspection)
plus dropped-future pause points (`dropped_transition_future_never_serves_stale_authority`).

What I did not cover — the reason for WEAK rather than VERIFIED:

- No live PostgreSQL here (`RATAHQ_TEST_DATABASE_URL` unset). The genuinely concurrent
  adapter-level test,
  `remediation_persist_03_transition_cas_is_atomic_against_postgres`
  (`engine/ratahq-store-postgres/tests/postgres_semantics.rs:3760`, two writers via
  `tokio::join`, winner-plus-`RevisionConflict`-loser, stale and exhaustion follow-ups), exists
  but was not executed in this session. The PG repair is verified by reading only.
- True async cancellation (a polled-then-dropped future mid-commit) is approximated by pause
  points and fault flags, not exercised as a real drop.
- Coherent-snapshot read interleavings under real PostgreSQL (Codex C's snapshot concern)
  remain unprobed here.

Verdict PERSIST-03: WEAK. The in-memory fence and the ledger reconciliation around it are
verified by mutation; the PostgreSQL fence is correct-by-reading with an unexecuted concurrent
test. Running `postgres_semantics.rs` against a live database is the single step that would
promote this.

---

## CLOSE-04 — aggregate

The arithmetic guarantees hold over the admitted domain: the no-retrofit behavior (MATH-02), the
interval enclosures (MATH-05, by independent oracle), and the stewardship quarantine (MATH-09)
are verified, and the lifecycle fence (PERSIST-03) is verified on the memory path with its
PostgreSQL evidence still to be executed.

This says nothing about statistical model validity: whether the score is a valid way to judge a
person requires real outcomes under `knowledge/trust/propagation-falsification-protocol.md`,
which do not exist yet, and no arithmetic test here certifies them.

---

## Regressions added: none (deliberately)

Every probe in this review was a temporary mutation or a temporary assertion test, run and then
reverted with `git checkout --`; the final tree is clean (`git status --short` empty at time of
writing, apart from this report file). Rationale: each ticket's committed regression already
exists, and my mutations proved which ones are load-bearing (MATH-09's; the PERSIST-03
simultaneous-handles pair and store CAS test; MATH-02's joint layers) versus weak (MATH-05's
windows, MATH-02's guard attribution). Adding more tests that I would then have to self-certify
would recreate the exact independence problem this review was commissioned to break. One
concrete suggestion for the owner: pin MATH-05's Wilson fixture to its exact published string
(`396773/1000000`, confirmed by two independent implementations this session) so the committed
suite can see the M5a probe.

## Explicitly not covered

- Live-PostgreSQL execution of any kind (no database URL in this environment).
- The 2026-09-08 closures of MATH-03/04/06/10 and PERSIST-07 (out of scope for this handoff;
  untouched and not re-verified here).
- True poll-drop cancellation and PG snapshot-read interleavings (see PERSIST-03).
- The full workspace gate (`workspace-gate.sh`); verification here is the five tickets'
  regressions (MATH-02: 5, MATH-05: 3, MATH-09: 2, PERSIST-03 service: 4 + store: 1 — all
  `REGRESSION_PASSED` on the clean tree) plus the service phase-5 gate (191 passed, 0 failed,
  13 required tests present, `CPV2_PHASE5_SERVICE_OK`).
- CLOSE-05 host drills, model validity, and any promotion decision. Per the handoff, I check no
  ledger box and touch no promotion file.

## Reproduction

- Ticket regressions: `python3 audit/2026-09-05/check_regression.py engine ratahq-service
  MATH-02|MATH-05|MATH-09|PERSIST-03`, `... engine ratahq-store PERSIST-03`.
- Service suite: `cd scripts && python3 check_contextual_passport_v2_phase5.py --service`
  (needs no flags beyond `--service`; `cargo` invocations need `cd engine`).
- Oracle: `python3 /tmp/math05_oracle.py` (standard library only; exit 0 with
  ALL-ENCLOSURES-HOLD; the three transient `wilson-lower s=0` lines seen mid-session were
  Decimal-`sqrt()` rounding noise at 1e-102, resolved analytically and in-script).

## Addendum (post-`RELAY-TO-REVIEWER.md`): CLOSE-04 verdict

The relay (`audit/2026-09-08/RELAY-TO-REVIEWER.md`, commit `43bf0c3`) closed MATH-02/05/09 on
this review, pinned the Wilson fixture to `396773/1000000` exactly, and executed the named
PERSIST-03 promoting step (live-PostgreSQL gate plus PG-CAS mutation). It asked whether
CLOSE-04 upgrades.

Verification performed before answering: `git diff d2d3951..43bf0c3 --stat` touches exactly
the three claimed files (ledger, this report, the Wilson pin); the ledger REVIEW lines quote
this review's findings accurately; the pin equals the oracle-predicted value from this review;
the PG fence path was re-read; and the reported mutation signature (37 passed, exactly
`remediation_persist_03_transition_cas_is_atomic_against_postgres` failing) was derived from
the code independently — that test function is the only one in the gate run asserting
evidence-transition `RevisionConflict` (remaining hits belong to service-snapshot/contribution
fences), so `if false` at `ratahq-store-postgres/src/lib.rs:2254` must fail exactly it.

First-hand re-execution was attempted and is genuinely unavailable here, not skipped: the
Docker daemon is down with a broken Desktop bundle (`kLSNoExecutableErr`, both sockets dead),
and the Homebrew fallback refuses without a `sudo chown` that was not performed. No live
PostgreSQL exists in this environment.

Verdict: **CLOSE-04 upgrades to VERIFIED (arithmetic scope).** The arithmetic guarantees hold
over the admitted domain; the live-PG execution line is implementer-witnessed with every
checkable element independently verified, as recorded above. This still says nothing about
statistical model validity. No ledger box checked here, no promotion file touched — recording
remains the owner's act.
