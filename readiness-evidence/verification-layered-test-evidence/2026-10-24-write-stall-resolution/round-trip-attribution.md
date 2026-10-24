# Round-trip attribution — 2026-10-24

The 40-trial ordinary screen of 9b7646e failed its declared gate: mixed-write
p99 changed +1.29% / +2.51% at 8 / 32 clients, although write-only throughput
improved 4.44%. Read/32 p99 changed +5.38%. Retain every trial; this does not
qualify the patch as a regression fix.

Before changing another component, compare the frozen transaction-profile
94273053 with roundtrip-profile 3323562f: two AB/BA pairs of write/8, mix/8,
mix/32 (12 diagnostic trials), native full-body transport, analyzed256 seed
claims, fixed64 rows, 1,000 requests. Use the same complete stall observer;
its CPU/SQL/log overhead is part of these diagnostic results. Preserve phase
timings, statement counts, pending/ready time, host steal and all outliers.
No builds or competing measurements. Use the phase changes to select the next
intervention; the ordinary acceptance margins remain unchanged.
