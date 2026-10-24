# Transaction boundary attribution — 2026-10-24

Status: declared after the complete 12-trial I/O-cadence intervention, before
building or measuring the following diagnostic extension.

The event_interval=1 prototype is rejected: mean mix/32 read-cohort pending time
fell 34.16% and median mixed write p99 fell 12.77% at 32, but mixed/8 p99 increased
22.83% across two pairs. The second prototype mix/8 trial also had a slower quiet
period; retain it. Read-cohort mix/8 mean execution remained about 15 ms for both
policies. No ordinary acceptance campaign was launched and source was restored.
This demonstrates that reactor cadence can affect part of the 32-worker wait,
not a complete root cause or an acceptable fix at both concurrency levels.

Extend opt-in PostgreSQL timing to separate writer connection acquisition,
transaction BEGIN, transaction body, COMMIT, and the body's disposition, pruning,
snapshot replacement, operation-id release, ledger insertion, history and journal
steps. Only static names and numbers may be emitted. To distinguish acquisition
from BEGIN in the cfg-enabled build, explicitly acquire the same writer-pool
connection and begin the serializable transaction borrowing it. Default builds
retain the original pool-owned transaction path. This diagnostic lease-shape
qualification must be retained; timing is not ordinary acceptance evidence.

Run current default-cadence profiling only: write/32, mix/8, mix/32, two repeats,
1,000 requests, analyzed 256 seeds, 64-row pages. Compare read-cohort and subsequent
mutation costs inside each mixed trial; use write-only as another diagnostic
reference. Preserve every failure, event and outlier. No build overlaps timing.
Use the result to choose the next single mechanism intervention; do not tune
several unrelated runtime settings or weaken transaction/authorization semantics.
