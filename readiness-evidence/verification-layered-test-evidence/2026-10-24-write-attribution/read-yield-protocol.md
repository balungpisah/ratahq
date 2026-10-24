# Read-completion scheduling experiment — 2026-10-24

The completed ordinary saturation campaign reproduces a mixed-write tail increase
in all eight pairs at both concurrency levels: median write p99 +39.01% at 8 and
+88.31% at 32, despite total goodput +17.22%/+21.15%. Write-only goodput improves.
At 80 total requests/s mixed scheduled write-p99 medians are −9.14% and +4.70%,
with mixed paired signs against the 5% margin. The saturated tail remains open.

Test a narrow scheduling hypothesis: coalesced Passport fetch completions can
make many read tasks synchronously decode/finalize/serialize in a burst while the
owned writer needs executor time for its database futures. Add exactly one
`tokio::task::yield_now().await` after `prepared.fetch().await` in the Passport
HTTP handler, before catch-up time sampling and the fresh final authorization
load. Keep the page permit held through serialization. No lock, authorization,
publication, admission, persistence, database or resource limit is changed.

This is an experiment, not a claim that scheduler contention is established.
Build an ordinary prototype using the same source path, lockfile, Rust/Cargo
1.97.1 release/locked settings, build-override strip=none and no Rust flags.
Preserve current ordinary20511e and restore source after the experimental build.

Compare current/3 versus the prototype in four alternating AB/BA pairs each of
read/8, read/32, mix/8 and mix/32, 1,000 requests, 256 analyzed seeds and fixed
64-row pages. Use the existing independent fixture and all correctness checks.
No competing builds/heavy checks; retain every trial and outlier. A useful
result requires at least 10% lower median mixed write p99 at BOTH levels,
read goodput within 3%, read p99 within 5%, and no mixed-goodput regression over
3%. Four exploratory pairs are not acceptance evidence. Only expand a promising
result to eight-pair full ordinary verification and affected API correctness
tests; reject an ineffective or read-harming prototype rather than retain it.
