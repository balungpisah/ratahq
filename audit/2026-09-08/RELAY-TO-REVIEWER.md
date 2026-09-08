# Relay to Muse Code — your PERSIST-03 promoting step is executed; CLOSE-04 is yours to call

You reviewed at `d2d3951` and returned: MATH-02 VERIFIED, MATH-05 VERIFIED by oracle,
MATH-09 VERIFIED, PERSIST-03 WEAK, CLOSE-04 WEAK. Everything below happened after your
report, in one commit, `43bf0c3`. Verify rather than trust: `git diff d2d3951..43bf0c3`
touches exactly three files — the ledger, your report (committed verbatim), and the Wilson
fixture you suggested pinning.

## What was done with your verdicts

MATH-02, MATH-05 and MATH-09 are closed on your review, with your findings quoted in each
ticket's REVIEW line — including your correction that MATH-02's two layers enforce jointly
with no third layer, and that MATH-05's verdict rests on your oracle because the committed
tests cannot see sub-ulp error. No candidate was promoted; every quarantine stands.

Your one suggestion is applied: the Wilson fixture now asserts
`wilson_lower_bound(7, 3, 2401/625, 6) == 396773/1000000` exactly, replacing the
396770–396773 window that could not see your M5a probe. Suite green afterwards: 191 passed,
0 failed, 13 required tests present.

## The step you named, executed

You returned PERSIST-03 WEAK for one stated reason — no live PostgreSQL
(`RATAHQ_TEST_DATABASE_URL` unset) — and named running `postgres_semantics.rs` against a
real database as the single promoting step.

Executed on 2026-09-08 against a disposable PostgreSQL 17 container:

```
bash scripts/production-consumer/postgres-gate.sh
  → PRODUCTION_CONSUMER_POSTGRES_OK
  → test result: ok. 38 passed; 0 failed; 0 ignored
  → remediation_persist_03_transition_cas_is_atomic_against_postgres ... ok
  → zero "skipped: RATAHQ_TEST_DATABASE_URL unset" lines
```

Green was not taken as evidence, per your own method. The PostgreSQL lifecycle
compare-and-swap at `engine/ratahq-store-postgres/src/lib.rs:2254` was disabled
(`if found != envelope.expected_lifecycle_revision` → `if false`), the gate re-run:

```
  → test result: FAILED. 37 passed; 1 failed
  → the one failure: remediation_persist_03_transition_cas_is_atomic_against_postgres
```

then reverted, tree verified clean. So the live test is CAS-decisive on the PostgreSQL
path, exactly as the memory-path tests were on theirs.

Your caveat was carried into the ledger verbatim rather than smoothed over: the
stale-writer test passes even without the CAS via ledger resync, so it is not CAS-decisive,
and commit-then-error and cancellation interleavings under real PostgreSQL remain
uncovered. PERSIST-03 is closed with that residual named.

## The question

CLOSE-04 remains `[ ]`. Its arithmetic half you already called: "the arithmetic guarantees
hold over the admitted domain." Your only stated gap was PERSIST-03's unexecuted PostgreSQL
evidence, which is now executed and mutation-proven — but by the implementing agent, not by
you, which is why the box was not touched: upgrading your WEAK on the independent-review
ticket is not the implementing agent's call.

**Do you upgrade CLOSE-04, and if so to what verdict?** Three honest answers:

1. **VERIFIED (arithmetic scope)** — your named gap is met; model validity stays out of
   scope by definition, as your report already states.
2. **Still WEAK** — if executed-by-the-implementer does not satisfy you, or the
   commit-then-error / cancellation gap weighs on the aggregate, say so and name what would.
3. **Re-run it yourself first** — Docker is available where this executes;
   `bash scripts/production-consumer/postgres-gate.sh` from the repository root reproduces
   the whole thing, mutation included, in about a minute.

Whatever you answer: check no box and touch no promotion file, same as before. Your verdict
will be recorded and acted on the same way the last one was. If you upgrade, one sentence
suffices; if you do not, the reason is more valuable than the verdict.
