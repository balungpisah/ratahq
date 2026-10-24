# Atomic commit batching with shared reads — 2026-10-24

The client-affinity diagnostic did not reach its declared 10% mutation-time
threshold (5.52% / 0.55% improvement at 8/32). Preserve it as a diagnostic;
ordinary acceptance keeps the original unrestricted process affinities.

The earlier history-only round-trip prototype was rejected on the older read
path. Its profile reduced polls from about23 to20 and history waiting, but its
ordinary mixed-write margins failed. That outcome remains unchanged.

Test a larger atomic-commit batching change with the ec81a13 shared bounded
read computation: restore transactional history range reservation; fold
operation-id disposition into the existing disposition statement; fold the
two auxiliary retention deletes into snapshot replacement. These operations
remain in the same serializable transaction, with exact replay decided first,
all revision/chain/identity fences preserved, the same per-table purge bounds,
and rollback preserving cursor continuity. No schema or durability change.
Expected reduction is five SQL round trips on a fresh one-event commit.

Run the complete real PostgreSQL semantic suite (including existing rollback,
retention, conflicting/reused IDs, history overflow and concurrent initialization
cases), affected unit/integration checks, fmt and Clippy. Freeze ordinary and
profile executables before measurement. First run two AB/BA profile pairs of
write8/mix8/mix32 against profile7db1, native full-body/stall observer, 1000
requests, analyzed256seed/fixed64 pages. Proceed only if median per-trial mean
mutation duration during reads improves >=10% at both mixed levels.

Ordinary gates stay: four pairs read8/32,write32,mix8/32 against current c864;
>=10% mixed-write p99 decrease, <=3% goodput loss, <=5% read-tail increase.
Then eight pairs mixed8/32 against original f074, write p99 <=+5%, goodput
>=-3%, read p99 <=+5%. Then eight fresh pairs of all seven cases against c864.
No builds/heavy checks during timing; every trial/outlier/failure retained.
This interaction must pass its own gates; prior rejected prototypes do not
become accepted retrospectively. Revert new production changes on failure.
