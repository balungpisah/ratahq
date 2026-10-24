# Client scheduling isolation diagnostic — 2026-10-24

The event_interval=1 interaction failed its prespecified diagnostic: mutation
execution during reads improved only 3.91% / 2.81% at 8/32, below 10%.
The runtime policy is reverted in c09b8e2; all eight trials remain.

The same traces show increased PostgreSQL and API scheduler wait during the
read cohort. Test a measurement contribution without changing runtime code.
Use frozen ec81a13 profile7db1 for every trial, four Tokio workers, unchanged
4-CPU total cgroup quota and memory, same PostgreSQL/native observer/fixtures.
Pin API and the disposable PostgreSQL container to CPUs 0-3 throughout. Change
only the native client affinity: A=0-3 (overlap), B=4 (separate eligible CPU).
This host allows CPUs 0-4 under its 4-CPU quota. The observer stays unchanged.

Run two AB/BA pairs at each of mix8 and mix32: eight single-candidate trials,
1,000 requests, analyzed256 seeds, fixed64 pages, full-body native transport.
Record each condition explicitly; identical binary hashes are intentional.
Verify process affinities before accepting data. Preserve all failures/outliers.
No builds or heavy analyses during timing. Descriptively compare per-trial
mean mutation duration during reads, client/server tails, cohort duration,
API/PG scheduler wait, CPU quota throttling and host steal. A reduction of at
least 10% in read-cohort mutation duration at both levels supports material
client interference; otherwise it does not. This is diagnostic, cannot satisfy
production acceptance, and does not retroactively invalidate old campaigns.
