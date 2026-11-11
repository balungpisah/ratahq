# Authority-row cutover gate record — 2026-11-11

Status: append-only evidence. R8 phase 5 admitted on main after independent
review, six candidate gates, and merged-tree workspace verification.

Candidate: `265228f565129693f31ec7522eac0b6f2506db0f` on `r8-5`.
Base: `a38ff4861b7ab233aece981d7c2d7cd2329bd534`.
Merge: `a7a84c126468a8bb0ffe01d5b0ab04b9599d4f32`, made with
`git merge --no-ff`. The merge tree equals the candidate tree; no conflicts
or implementation changes followed candidate verification.

## Admitted behavior

Authority rows are now the durable authority. The authenticated format-11
head lives in `service_snapshots.snapshot_bytes`; the composite is neither
written nor restored. Startup requires the authority-integrity secret and
refuses legacy format-10 state, reserved head rows, and headless durable
state with a re-initialisation requirement where applicable. No migration
or headless repair is provided by this clean cut.

The startup probe precedes the head read. Business history above the
verified head refuses startup; receipts and history also refuse pre-genesis
startup without a head. Candidate, ambiguous, and fenced readback acceptance
confirm token inserts/deletes before staged state is installed.

## Candidate verification

Every gate below exited 0 on the exact candidate, between 08:41:57 and
09:14:49 UTC on 2026-11-11. The runner checked the expected SHA, clean tree,
and at least 14 GiB free before each gate.

| Command | Completion marker | Local log |
| --- | --- | --- |
| `bash scripts/verify.sh` | `VERIFY_OK` | `/tmp/ratahq-r8-5-verify.log` |
| `bash scripts/production-consumer/workspace-gate.sh` | `PRODUCTION_CONSUMER_WORKSPACE_OK` | `/tmp/ratahq-r8-5-workspace.log` |
| `bash scripts/production-consumer/postgres-gate.sh` | `PRODUCTION_CONSUMER_POSTGRES_OK` | `/tmp/ratahq-r8-5-postgres.log` |
| `bash scripts/production-consumer/process-journey.sh` | `PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK` | `/tmp/ratahq-r8-5-journey.log` |
| `bash scripts/readiness/identity_lifecycle.sh` | `IDENTITY_LIFECYCLE_OK` | `/tmp/ratahq-r8-5-identity.log` |
| `bash scripts/readiness/verification_layered.sh` | `VERIFICATION_LAYERED_OK` | `/tmp/ratahq-r8-5-layered.log` |

Log SHA-256 values, in table order:

```text
bf7e2e05f65f8976c27d817a53368ee06229ff7081b6c4b614fa51d38db9fe82
7f3a37d8860c32ad6bb4f45e37d6add2e5e478ca8f90ab688c920a38426f3e6e
c325e1f359357b1636488c3cafeb48300248823163000d9c0fe1faa59e06540e
a0492a6a347f67175320c1cb5f8033d7341a85848acfbff9746aa4e722614817
0e84fcf918e17993b9e0671359ccf47361c033663f8a544a189aed59466d3d2a
859ffe5df2ef7e35f49af8c51e1b8ca0e39dfb60928caff4278090b283b05cca
```

The authority-dual-write target passed 24/24 tests in the candidate workspace
run. The journey gate passed all six named real-binary/PostgreSQL tests.
Layered verification checked 315 mapped names (212 live, 89 retired, and
successors) and executed PostgreSQL parity against disposable Docker PostgreSQL.
The earlier reported failure at baseline `7045bb1` did not reproduce on this
candidate; no baseline repair was attempted as part of closure.

## Independent review

Startup, durable readback, and regression-test reviews found no blocker or
major issue. Friday worker 1 independently traced all four readback acceptance
points and token confirmation before publication. Worker 2 cross-checked F4
probe ordering, operator partitioning, exact headless refusals, and the
history/head tests. Both reviews were read-only; their verdicts are separate
from the runtime gates above.

Accepted review limits and follow-ups:

- The temporary global token cap remains enforced during issuance rather
  than independently by stored-token startup validation; phase 6 owns removal
  of the legacy global limits. Per-client and read bounds remain checked.
- Token readback confirms the candidate's inserts and deletes, not an exact
  global token-set match. Some adversarial combinations involving unrelated
  extra token rows lack direct end-to-end coverage.
- The pre-genesis receipt refusal test uses a headless fault-store view over
  real durable data; it proves refusal ordering, not physical head deletion.

## Merged-tree verification

`bash scripts/production-consumer/workspace-gate.sh` ran on merge `a7a84c1`
from 09:16:01 to 09:25:44 UTC and exited 0 with
`PRODUCTION_CONSUMER_WORKSPACE_OK`. Local log:
`/tmp/ratahq-r8-5-main-workspace.log`.

SHA-256:

```text
c26be43769779d2ae09f4383c99b9c8bdf31844430bad2aec6498fd7bc32e5fb
```

All recorded runs used `huacnlee/cargo 0.102.0-9`, the shared Cargo cache,
`CARGO_INCREMENTAL=0`, and `CARGO_FORK_AUTO_UPDATE=0`, with no target-directory
override. The first sandboxed verify attempt exited 101 because it could not
open the shared Cargo build lock. That attempt is not counted as a code
failure or pass; its logs were preserved with `.sandbox-denied` suffixes.
The approved rerun and merged-tree run completed outside that restriction.

Phase 6 deletion and phase 7 capacity measurement remain separate work.
This record claims no measured population capacity and no deployment.
