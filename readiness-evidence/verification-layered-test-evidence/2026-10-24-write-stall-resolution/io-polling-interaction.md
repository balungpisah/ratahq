# I/O polling under shared bounded computation — 2026-10-24

The bounded-worker ec81a13 candidate passes the current-version screen
(mixed-write p99 -16.93% / -34.68%, read throughput +28.47% / +70.33%), but
its eight-pair original comparison still fails (+29.92% / +28.17% mixed-write
p99). All 72 trials remain; no full confirmation ran. It is provisional.

Test Tokio event_interval=1 with the shared, bounded computation candidate.
The earlier standalone cadence experiment under the older read implementation
and Python transport failed mixed/8 and remains rejected. This experiment
tests the interaction under the new CPU placement and native full-body client;
it does not change that earlier outcome or any acceptance threshold.

First freeze ordinary/profile binaries with the same workers, pools, total
quotas, page budget, fixtures and build settings. Run two AB/BA diagnostic pairs
of mix8/32: ec81a13 profile7db1 versus the new profile, complete stall observer,
1,000 requests, analyzed256 seeds, fixed64 pages. Inspect mutation pending time
and database phases during the read cohort. Continue to ordinary acceptance
only if median per-trial mean mutation execution during that cohort improves
by at least 10% at both levels. Keep all host stalls and request failures.

Ordinary acceptance remains four pairs across read8/32, write32, mix8/32
against c864 (>=10% mixed-write p99 improvement, <=3% goodput loss, <=5%
read-tail increase), eight original f074 mixed8/32 pairs (write p99 <=+5%),
then eight fresh all-seven-case pairs against current. No builds during timing.
API process-boundary tests, existing service/API evidence, formatting and lint
must pass before measurement. Revert the policy if it fails its declared gates.
