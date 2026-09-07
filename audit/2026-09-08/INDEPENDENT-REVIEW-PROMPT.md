# Handoff prompt — independent review of the five open RataHQ tickets

Give this whole file to a reviewer who has **not** written the code or tests below. It is
written for a fresh session with no prior context on this repository. It supersedes
`audit/2026-09-07/handoff/CLOSE-04-NUMERICAL-REVIEW-PROMPT.md`, which was written when seven
MATH tickets were open; four have closed since.

---

## Who you must be

You are the independent reviewer for CLOSE-04 and the four tickets routed into it. You must not
be the author of `engine/ratahq-service/src/reliability_derivation.rs`, of any
`remediation_math_*` test in it, or of the 2026-09-07/08 audit commits.

Two tickets are open **specifically because the last agent could not review its own work**. If
you wrote `remediation_math_02_registered_outcome_type_must_match_the_settled_outcome` or
`remediation_math_09_stewardship_stays_quarantined_and_unscorable`, you are that agent. Stop.

## What this system does, and why care is warranted

RataHQ derives a **reliability score about a person** from a ledger of claims, vouches and
outcomes: effective favourable/unfavourable counts, independent-cluster counts, a Wilson lower
bound, a Beta posterior mean, a coverage rate.

A wrong number here is not a crash. It is a quiet, official-looking judgement about a real
person that travels somewhere they have never been. Treat overstated confidence as the primary
failure mode.

**Nothing here is live.** The whole derivation is quarantined: no public HTTP route reaches it,
the consumer path emits `ContextualAbstentionReason::PropagationNotAuthorized`, and a non-zero
`stewardship_bonus_ceiling` is refused at parameter admission. Your review does not lift that.
It tells the owner whether they could.

## Method that is expected of you

Green tests are not evidence. On 2026-09-07 two guards were deleted and the entire suite stayed
green. The prior agent verified guards by **breaking them on purpose** and checking whether the
ticket's own regression noticed. Four tickets closed that way; the five below did not.

Where mutation cannot settle a question, say so rather than record a pass. That distinction is
the main thing this handoff carries forward.

## The five tickets

### MATH-02 — open on independence, not on a known defect

Claim: a prospective reliability declaration cannot be retrofitted to an outcome it did not
register for.

`remediation_math_02_registered_outcome_type_must_match_the_settled_outcome` derives a cut whose
declaration registers `other-outcome-type` against a real `binary-support` outcome, and asserts
the result abstains and counts nothing. It passes.

What you must check, because the prior agent could not certify its own test:

- Does the test actually exercise what it claims? Note that deleting the `outcome_type`
  comparison in `registration_eligible` changes nothing observable — a mismatched declaration
  stops matching an outcome record upstream and is dropped first. Forcing that branch false does
  break the honest cut, so it is live but redundant.
- Is there a path that retrofits a declaration which this test does not cover — maturity rules,
  `declared_at_unix_seconds`, the protected-reference chain?

### MATH-05 — open because mutation could not settle it

Claim: published intervals actually enclose the true value.

Two of Codex C's three reasons are answered: `exp_positive` no longer refuses when the first
Taylor ratio is at least one, and three independent-oracle tests exist. **The enclosure
primitives are the open question.**

`certified_sqrt_upper` (`reliability_derivation.rs`, around line 1849) was made to return `low`
instead of `high` — a strict under-estimate that falsifies the "certified upper" claim outright
— and **every MATH-05 test still passed**. The binary search ends with `low + 1 == high`, so the
error is one unit at `extra_places`, finer than the published `quantile_decimal_places`. The
probe was below the output precision. It proves nothing either way.

Settle these with an **independent high-precision oracle** — Python `decimal` at far higher
precision, `mpmath`, or exact rationals you write yourself. Do not use the repository's own
routines as the oracle; that is circular.

1. Is `extra_places` always large enough that internal error cannot reach the published digit,
   across the whole admitted domain rather than the fixture values?
2. Does `decimal_outward_rational` round in the direction that preserves the bound in every
   branch, including at exact ties and at zero?
3. Is `wilson_lower_bound` still a true **lower** bound when `certified_sqrt_upper` supplies
   both the radicand and `z`? An upper bracket inside a subtracted term flips direction.
4. Can `exp_positive` or `ln_bound` return a pair that does not enclose the true value, or
   exhaust `terms` and silently narrow instead of refusing?

### MATH-09 — open on independence

Claim: stewardship stays quarantined and unscorable.

Codex C's three reasons describe code that no longer exists. The scoring path was removed rather
than repaired: `eligible_records` and `bonus` are constructed empty and zero, and
`PassportDerivationParameterSet` refuses any non-zero `stewardship_bonus_ceiling`.

`remediation_math_09_stewardship_stays_quarantined_and_unscorable` locks that and fails when the
ceiling guard is removed. It was written by the agent that closed CLOSE-01, so it needs your eyes
rather than its author's. Check whether removal was complete, or whether a path still computes
stewardship influence somewhere the test does not look.

### PERSIST-03 — Codex C's finding looks repaired; verify it

Claim: concurrent or uncertain evidence writes cannot acknowledge an unreplayable history.

Codex C found that neither adapter performed a lifecycle compare-and-swap. Both now do:
`engine/ratahq-store/src/memory.rs:981` and
`engine/ratahq-store-postgres/src/lib.rs:2254` compare `expected_lifecycle_revision` and refuse
on mismatch, and the PostgreSQL path uses `SELECT ... FOR UPDATE`. The
`evidence_contracts.rs` line Codex C called a false CAS assertion is now a field comment, and
the surviving comment says only that the store **can** enforce the durable fence.

Regressions pass: service 4 executed, store 1 executed. Nobody has independently confirmed the
repair. Break the revision comparison in each adapter and check the regression notices; then
look for the cases Codex C listed that may still be uncovered — commit-then-error, cancellation,
and read interleavings under real PostgreSQL rather than the in-memory adapter.

### CLOSE-04 — the aggregate

> Mathematical guarantees have independent oracle/property evidence over the admitted domain.
>
> ACCEPTANCE: Exact conservation/identity/lifecycle properties, bounded encodability, certified
> interval claims and counterexample regressions. Statistical calibration/independence/sample
> selection require **separate empirical evidence**; arithmetic tests cannot certify model
> validity.

Read that last sentence twice. Arithmetic correctness is in scope. **Model validity is not, and
you must not claim it.** Whether the score is a valid way to judge a person needs real outcomes,
per `knowledge/trust/propagation-falsification-protocol.md`, and those do not exist yet.

## Commands

```sh
# One ticket's regression. Package matters: MATH-* and PERSIST-03 live in more than one.
python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-05
python3 audit/2026-09-05/check_regression.py engine ratahq-store   PERSIST-03

# Whole service suite plus its required-test list. Run from scripts/, needs a mode flag.
cd scripts && python3 check_contextual_passport_v2_phase5.py --service

# Cargo needs the engine workspace: there is no root Cargo.toml.
cd engine && cargo test -p ratahq-service --lib reliability_derivation
```

Traps that cost the previous reviewer time:

- `cargo` fails at the repository root. Use `cd engine`.
- `check_contextual_passport_v2_phase5.py` refuses when a test named in its required list no
  longer exists — that reads as a failure even when every test passes.
- Gate files under `audit/2026-09-07/remaining-work/gates/` use paths that resolve only from
  `audit/2026-09-07/remaining-work/`.
- `CHECK:` lines calling `"$UNLAZY_GATE_CHECK"` need a tool that is not in this repository. No
  repository gate depends on it.
- Commit `e21bb94` renamed and deleted tests without updating four things that named them. If a
  CHECK names a test that does not exist, look for a rename before assuming deletion.

## What to produce

Write `audit/2026-09-08/close-04-independent-review-<yourname>.md` containing:

1. Your identity, and a statement that you authored none of the code or tests reviewed.
2. Per ticket and per numeric routine: the claim, your method, the domain covered, and a verdict
   of VERIFIED, WEAK or FALSIFIED. Weak is an honest answer; guessing is not.
3. Every counterexample found, with exact inputs.
4. Any regression you add, and proof it **fails** when its guard is removed.
5. An explicit statement of what you did not cover.
6. One plain sentence on whether the arithmetic guarantees hold over the admitted domain — and a
   separate sentence stating that this says nothing about statistical model validity.

Do not check any ledger box. Do not touch `CANDIDATE-PROMOTION-DECISION.md`. Promotion is the
accountable owner's decision and needs a new dated file replacing that one.

## Read first

- `audit/2026-09-05/REMEDIATION-GATES.md` — the ledger. 67 closed, 5 open. Each open ticket's
  REVIEW line states why it is open, and none of them says "broken".
- `audit/2026-09-05/remediation/evidence/close01-independent-review-2026-09-07.md` — the CLOSE-01
  review, its mutation method, and its limits.
- `audit/2026-09-05/remediation/evidence/close01-review-C-math-persistence.md` — Codex C's
  original findings. **Many are stale.** `exp_positive` no longer refuses at a first ratio of
  one; `drift_shutdown_limit` is retired and rejected; `code_build_identity` was removed;
  `constructive_kind` no longer exists; both adapters now compare lifecycle revisions. Verify
  before repeating any of them.
- `audit/2026-09-05/remediation/CANDIDATE-PROMOTION-DECISION.md` — the RETAIN decision.
- `knowledge/trust/propagation-falsification-protocol.md` — what would actually validate the
  model, and why that is not your job here.
