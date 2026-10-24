# Read CPU isolation — 2026-10-24

Shared JSON e668bd6 passes the 40-trial current-version screen: mixed-write
p99 -11.48% / -28.81%, read throughput +29.01% / +66.87%. Its separate
32-trial original-baseline comparison still fails: mixed-write p99 +26.45% /
+25.09%. The full confirmation did not run. Preserve both complete campaigns.

First attribute the encoding change with two AB/BA pairs of write8, mix8,
mix32: frozen shared-response-profile 16dd60dc versus shared-json-profile
027601d0, the existing native full-body/stall observer, analyzed256 seeds,
fixed64 pages and 1,000 requests. Diagnostic overhead remains explicit.

Test moving the shared pure decode and JSON encoding off Tokio's I/O workers,
onto bounded blocking work. Use at most half the detected CPUs, capped at four,
with a minimum of one; keep the same overall CPU/memory limits, connection
pools and page admission. Acquiring the compute permit must be asynchronous.
The work owns its compute permit and a clone of the caller's page-admission
guard until it finishes, including after caller cancellation. This prevents
cancelled requests from freeing admission while their data remains in a worker.
No new global result cache or stale fallback. Complete encoding before the
shared outcome is published; every reader still reauthorizes after fetching and
catch-up, immediately before release. Preserve the owned-result API.

Test cancellation/resource lifetime and all existing authorization, revision,
isolation and response-byte contracts. Freeze ordinary/profile binaries. Use
the same four-pair 40-trial screen against current c864 and its unchanged
10% mixed-write / 3% goodput / 5% read-tail thresholds. A passing screen must
then pass eight original f074 mixed8/32 pairs within +5% write p99, followed
by eight fresh all-seven-case pairs against current. No builds during timing;
retain all failures and outliers. The shared-JSON candidate remains provisional.
