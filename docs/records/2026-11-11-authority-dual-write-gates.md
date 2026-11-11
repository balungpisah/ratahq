# Authority dual-write gate record — 2026-11-11

Status: append-only evidence. Step B candidate approved for merge; merged-tree
verification and publication are recorded separately when complete.

Candidate: `fb203647668c386503a1c3b9a2b6b7e348eeebb6` on `r8-4`.
Merge: `5c3c5af6ede7e8d55808deea68e792283bfc988e` on `main`, made with
`git merge --no-ff`. Its tree equals the tested candidate tree. Main's previous
tip `f9e1498` was an ancestor; no merge conflicts occurred.

## Verification

All four candidate gates exited zero:

| Gate | Result | Local log |
| --- | --- | --- |
| `scripts/verify.sh` | `VERIFY_OK` | `/tmp/ratahq-r8-4-verify.log` |
| `scripts/production-consumer/workspace-gate.sh` | `PRODUCTION_CONSUMER_WORKSPACE_OK` | `/tmp/ratahq-r8-4-workspace.log` |
| `scripts/production-consumer/postgres-gate.sh` | `PRODUCTION_CONSUMER_POSTGRES_OK`, 06:03:14 UTC | `/tmp/ratahq-r8-4-postgres-retry2.log` |
| `scripts/production-consumer/process-journey.sh` | Six named tests; `PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK`, 06:04:34 UTC | `/tmp/ratahq-r8-4-journey-retry2.log` |

Log SHA-256 values, in the table's order:

```text
00705db17712ef109ec24269f36d6f0dfec4db82519b02c08f43886cb0bd96c3
1c1013bb013790dd51edae5a87c6a535042714730f0b8161964b5ab1d36dd635
55885792873151fb829fa367e07e3a0b1ab41eb4d18393f4dfb307b0b549a027
b86b82b26047c639197b67e5b5dbf62636bc7500556b9bca9d775b460bb59311
```

The separate service all-features run passed at `3ad420f`; its log is
`/tmp/ratahq-r8-4-service-all-features.log`. Candidate `fb20364` changes only
one formatting wrap. The subsequent workspace gate reran the all-features
suite on the final candidate. `trail check --base main` on the candidate
reported no conflicts (zero indexed learnings and skills).

ORACLE/ADVISOR independently read the final logs and approved merge with no
blocker or major finding. PostgreSQL runs reported 93, 94, and 1 passing
tests, including concurrent snapshot consistency, exact entity writes,
token insert/delete/page, conflict atomicity, and replay without row writes.

## Interrupted attempts and decisions

- The first verify attempt exited 1 on rustfmt. Commit `fb20364` fixed the
  formatting; the recorded successful verify is the rerun.
- A disk guard stopped work before workspace below the 14 GiB threshold.
  Two local `engine/target/debug` directories were removed to recover space.
- Two PostgreSQL attempts disappeared without recorded exit status. Neither
  counts as a pass. The successful retry used an independent process session
  and retained the disk guard; its logs have the `retry2` suffix.
- The owner approved Option A for the composite-only fixture in
  `consumer_service_journey.rs`: use `authority_integrity: None` for that
  legacy storage fixture. The production startup head-revision invariant
  remains strict.
- The assertion in `consumer_restart_replay.rs` now requires the legacy
  global journal to remain unchanged while the durable revision advances.
  This follows authority-rows design section 11, decision 6: authority
  commits do not append to the legacy global journal.

## Phase 5 follow-up

Carry forward F4 coverage beyond tokens, remove headless repair during row
authority cutover, and rewrite the composite-only fixture for that phase.
These are follow-up scope, not a claim that Step B makes rows authoritative:
the legacy composite remains authoritative during dual write.

## Merged-tree verification

The workspace gate on merge `5c3c5af` completed with exit 0 and
`PRODUCTION_CONSUMER_WORKSPACE_OK`. It ran from the main worktree with
`CARGO_INCREMENTAL=0` and `CARGO_FORK_AUTO_UPDATE=0`, using the shared Cargo
cache. The local log is `/tmp/ratahq-step-b-merged-workspace.log`.
Its SHA-256 is
`fff8631af3f85d2cd24ffd4d0927e878ef7a3a18cab34cf0cd6639cf930e68dd`.
No implementation changes followed the approved candidate; this record is
the only additional file prepared for publication.
