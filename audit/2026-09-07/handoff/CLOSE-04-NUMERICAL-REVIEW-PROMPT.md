# Handoff prompt — CLOSE-04 independent numerical review

> **SUPERSEDED 2026-09-08.** Use
> [`audit/2026-09-08/INDEPENDENT-REVIEW-PROMPT.md`](../../2026-09-08/INDEPENDENT-REVIEW-PROMPT.md)
> instead. This file was written while seven MATH tickets were open. MATH-03, MATH-04, MATH-06
> and MATH-10 have since closed against mutations their own regressions caught, and PERSIST-03
> and PERSIST-07 have moved. The replacement covers the five tickets that are actually open and
> carries the same MATH-05 dead end forward. Kept for provenance.

Give this whole file to a reviewer who has **not** written any of the code or tests below.
It is written for a fresh session with no prior context on this repository.

---

## Who you must be

You are the numerical reviewer for CLOSE-04 in the RataHQ repository. You must not be the
author of `engine/ratahq-service/src/reliability_derivation.rs` or of any
`remediation_math_*` test in it. If you wrote `remediation_math_02_registered_outcome_type_must_match_the_settled_outcome`
or `remediation_math_09_stewardship_stays_quarantined_and_unscorable`, stop: those were added
on 2026-09-07 by the agent writing this prompt, and reviewing them is exactly what you cannot do.

## What this system computes, and why it matters

RataHQ derives a **reliability score about a person** from a ledger of claims, vouches and
outcomes. The published fields include effective favourable/unfavourable counts, a count of
independent clusters, a Wilson lower bound, a Beta posterior mean and a coverage rate.

A wrong number here is not a crash. It is a quiet, official-looking judgement about a real
person that travels to places they have never been. Treat overstated confidence as the primary
failure mode, not as a rounding detail.

The whole derivation is **quarantined**: no public HTTP route reaches it, the consumer path
emits `ContextualAbstentionReason::PropagationNotAuthorized`, and the stewardship bonus ceiling
is refused if non-zero. Your review does not lift that quarantine. It informs whether the owner
could.

## What CLOSE-04 asks for, verbatim

> Mathematical guarantees have independent oracle/property evidence over the admitted domain.
>
> ACCEPTANCE: Exact conservation/identity/lifecycle properties, bounded encodability, certified
> interval claims and counterexample regressions. Statistical calibration/independence/sample
> selection require separate empirical evidence; arithmetic tests cannot certify model validity.

Read that last sentence twice. Arithmetic correctness is in scope. **Model validity is not**,
and you must not claim it.

## The routines under review

All in `engine/ratahq-service/src/reliability_derivation.rs`:

| Line | Function | Claim it makes |
| --- | --- | --- |
| 1272 | `coverage_from_units` | numerator and denominator range over one deduplicated mature population |
| 1304 | `maximum_terminal_control_share` | largest single-controller share of resolved units |
| 1539 | `beta_quantile_rounded` | a Beta quantile, rounded outward |
| 1648 | `ln_bound` | encloses the true natural log |
| 1676 | `ln_on_half_to_one` | same, on a reduced interval |
| 1743 | `exp_positive` | returns `(lower, upper)` enclosing `exp(t)` |
| 1781 | `wilson_lower_bound` | a **lower** bound on the exact Wilson expression |
| 1849 | `certified_sqrt_upper` | a certified **upper** bracket for a square root |
| 1889 | `decimal_outward_rational` | rounds away from the interval, never inward |
| 1956 | `require_encodable` | refuses any rational that cannot round-trip its schema |

## The specific open question I could not close

`certified_sqrt_upper` (1849) and `exp_positive` (1743) are the enclosure primitives that
`wilson_lower_bound` and `beta_quantile_rounded` rest on.

I attempted to verify them by mutation: I made `certified_sqrt_upper` return `low` instead of
`high` — a strict under-estimate, which falsifies the "certified upper" claim outright — and
**every MATH-05 test still passed**. The same happened when I dropped the remainder term from
`exp_positive`'s upper return.

The reason is that the binary search terminates with `low + 1 == high`, so the error is one
unit at `extra_places`, which is finer than the published `quantile_decimal_places`. My probe
was smaller than the output precision, so it could not have been detected.

**That is where my method ran out, and it is the core of what you must settle:**

1. Is `extra_places` always chosen large enough that the internal error cannot reach the
   published digit, across the whole admitted domain — not just the fixture values?
2. Does `decimal_outward_rational` round in the direction that preserves the bound in every
   branch, including at exact ties and at zero?
3. Does `wilson_lower_bound` remain a true lower bound when `certified_sqrt_upper` is used for
   both the radicand and `z`? An upper bracket in a subtracted term flips direction.
4. Is there any admitted input where `exp_positive` or `ln_bound` returns a pair that does not
   enclose the true value, or exhausts `terms` and silently narrows rather than refusing?

Answer these with an **independent high-precision oracle** — Python `decimal` at far higher
precision, `mpmath`, or exact rational arithmetic you write yourself. Do not reuse the
repository's own routines as the oracle; that is circular.

## What counts as evidence, and what does not

- A passing test is **not** proof. The suite was green while the guard was deleted in two
  separate cases found on 2026-09-07 (MATH-02 and MATH-09).
- Prefer property tests over point tests: sample the admitted domain, assert the enclosure
  relation holds, and report the worst case you found.
- A counterexample is the most valuable thing you can produce. Preserve it as a regression.
- If a mutation you try is below the published precision, say so explicitly rather than
  recording a pass. That distinction is what this handoff exists to pass on.
- State the admitted domain you actually covered. Do not generalise past it.

## Commands

Run from the repository root unless stated.

```sh
# One ticket's regression (prefix is remediation_math_NN)
python3 audit/2026-09-05/check_regression.py engine ratahq-service MATH-05

# The whole service suite plus its required-test list. Run from scripts/, needs a mode flag.
cd scripts && python3 check_contextual_passport_v2_phase5.py --service

# Cargo needs the engine workspace: there is no root Cargo.toml.
cd engine && cargo test -p ratahq-service --lib reliability_derivation
```

Traps that cost me time:

- `cargo` fails at the repository root. Use `cd engine`.
- `check_contextual_passport_v2_phase5.py` must run from `scripts/` and refuses when a test
  named in its required list no longer exists — that reads as a failure even when every test
  passes.
- Gate files under `audit/2026-09-07/remaining-work/gates/` use paths that resolve only from
  `audit/2026-09-07/remaining-work/`, not from `gates/` and not from the root.
- `CHECK:` lines calling `"$UNLAZY_GATE_CHECK"` need a tool that is not in this repository.
  No repository gate depends on it.

## What to produce

Write `audit/2026-09-07/close-04-numerical-review-<yourname>.md` containing:

1. Your identity and a statement that you authored none of the code or tests reviewed.
2. Per routine: the claim, the method you used to test it, the domain you covered, and a
   verdict of VERIFIED, WEAK or FALSIFIED. Weak is an honest answer; guessing is not.
3. Every counterexample found, with the exact inputs.
4. Any regression tests you add, and proof each one **fails** when its guard is removed.
5. An explicit statement of what you did **not** cover.
6. A plain sentence on whether the arithmetic guarantees hold over the admitted domain — and a
   separate sentence stating that this says nothing about statistical model validity.

Do not check the CLOSE-04 box. Do not touch `CANDIDATE-PROMOTION-DECISION.md`. Promotion is the
accountable owner's decision and requires a new dated file replacing that one.

## Context you should read first

- `audit/2026-09-05/REMEDIATION-GATES.md` — the ledger. MATH-02/03/04/05/06/09/10 are `[ ]`
  because they are quarantined, not because they are known broken.
- `audit/2026-09-05/remediation/CANDIDATE-PROMOTION-DECISION.md` — the RETAIN decision.
- `audit/2026-09-05/remediation/CLOSE-04-mathematical-evidence.md` — what exists so far.
- `audit/2026-09-05/remediation/evidence/close01-review-C-math-persistence.md` — Codex C's
  original findings. **Several are now stale**: `exp_positive` no longer refuses at a first
  ratio of one, `drift_shutdown_limit` is retired and rejected, `code_build_identity` was
  removed, and `constructive_kind` no longer exists. Verify before repeating any of them.
- `audit/2026-09-05/remediation/evidence/close01-independent-review-2026-09-07.md` — the
  CLOSE-01 review, including the method used and its limits.
