# CLOSE-05 — Operational recovery, resource and trust-boundary evidence

Status: **partially satisfied**. Local disposable drills exist and pass for backup/restore,
alert rules, gate isolation and clean setup. Real-environment evidence that needs the production
host, the runner fleet, real key custody or a paging receiver was **not** gathered here because it
requires authorization the remediation does not have. Those items are listed under "Residual".

## Recorded evidence (this host: Apple Silicon macOS, Docker Desktop; base revision 294c4724)

### Backup and restore drill (T03, T04, T05)

`bash scripts/development/drill-backup-restore.sh --evidence-dir audit/2026-09-05/remediation/evidence`
printed `BACKUP_RESTORE_DRILL_OK`. Machine record: `evidence/backup-restore-drill.json`;
manifest without recipient: `evidence/backup-manifest.json`; rehearsal records
`evidence/restore-normal.json`, `evidence/restore-injected-cleanup-failure.json`.

| Case | Result |
| --- | --- |
| Concurrent writer during backup (T03) | Writer committed rows across the window (17 before, 35 in manifest, 248 after); the restored counts equal the manifest exactly on every table. |
| Byte-flipped archive (T03) | Refused at `ciphertext-checksum`, no container created. |
| Encryptor SIGKILLed at 0 s, 0.4 s, 1.2 s (T04) | Each run refused; no plaintext `.dump`, no surviving `.partial`, no new files published. |
| Whole backup script SIGKILLed (T04) | One `.partial` left, no manifest, no plaintext; not discoverable as a backup. Two snapshot-holder sessions remained until terminated (see residual). |
| Two backups in the same second (T04) | One completed, one refused by the exclusive lock. |
| Normal restore rehearsal (T05) | `RESTORE_REHEARSAL_OK`, `target_destroyed: true`, no owned container or network left. |
| Injected cleanup failure (T05) | Exit 1, `RESTORE_REHEARSAL_CLEANUP_FAILED`, `target_destroyed: false`, exact residue `injected:ratahq-rehearsal-app-…`. |
| Changed `runtime.json` / `genesis-plan.json` (T05) | Refused at `runtime-compatibility` / `genesis-compatibility` before any container was created. |

The drill found and this pass fixed three live defects in `backup-postgres.sh` that the
structural check could not see: the snapshot id was captured with psql's table decoration
(invalid `--snapshot`), `BEGIN`/`COMMIT` command tags leaked into the table list, and the
snapshot-holder child inherited the backup lock so a following run was refused for up to thirty
minutes. Every backup now stamps `application_name` on its holder session and terminates it
server-side.

### Alerting (T10)

`promtool test rules deploy/observability/alerts_test.yaml` (inside `prom/prometheus:v3.5.0`)
prints `SUCCESS` for absent, violation, holding and the new "stale while still scraped" case. The
probe exports `ratahq_contextual_probe_last_run_unix_seconds`; the stale rule uses probe
execution age, not sample age. Alert **delivery** to a paging receiver was not exercised.

### Verification isolation (T11) and clean setup (T09)

`python3 scripts/falsify_guards.py --self-test-isolation` → `FALSIFY_ISOLATION_OK` with
symlinks materialized and mutation writes contained to the disposable copy.
`python3 audit/2026-09-05/probe_t09_clean_environment.py` → `T09_CLEAN_ENVIRONMENT_OK`
including prerelease/boundary version ordering and the CI requirements check.

Follow-up corrected the hand-written comparator and incorrect expectations in that probe:
the checker now uses the declared `packaging` dependency. Both reported counterexamples refuse.
The corrected empty-environment probe was rerun successfully, including actionable refusal
before dependency installation and successful clean setup afterward. The dedicated Python
regression suite passed two tests (nine version cases plus malformed-specifier rejection).

### Version compatibility and data-aware rollback follow-up

The clean-provenance rehearsal passed on this local Docker host; the earlier shared-target-cache
run is superseded, not additional compatibility evidence. See
`evidence/version-compatibility-clean-provenance.md` for source/binary/persisted-format checks.

- Runtime, genesis, custody and management bootstrap inputs were generated afresh from the typed
  process-test constructors. No development runtime or credential file was read or copied. The
  host source stayed `0700`/`0400`; a root initializer placed it in a named volume owned by uid
  65532 with `0700` directories and `0400` files.
- Actual pre-v2 service source (the pinned audit-base revision) populated PostgreSQL;
  the current service refused durable restore without any human recovery use.
- Current service populated a separate database; the old service refused durable restore.
- The actual pre-upgrade database backup restored into an isolated database and made the old
  service ready again. `--migrate-only` left the old snapshot digest/revision/size unchanged.
- Sentinel: `VERSION_COMPATIBILITY_OK ... cleanup=verified`, emitted only after all tracked
  containers, network, fixture volume, images, worktree and temporary files were absent.
- Binary SHA-256: old `9415c7747d26ce589e5b27ea03f0f5d4de7b08c4153ee53176f986327bd6c07f`;
  current clean build `98c11c33dde2a9f4954040e3379fe07b4273f1aed6d073db8e1544739a1d68bd`.
- Temporary worktrees, rehearsal containers and network were removed. The source baseline is
  pinned so a later commit does not accidentally replace the old reader with the new one.

`bash scripts/development/test-version-compatibility-contract.sh` printed
`VERSION_COMPATIBILITY_CONTRACT_TEST_OK`. It rejects deployment-runtime sources and broad file
permissions; its controlled cleanup failure exited 1, printed
`VERSION_COMPATIBILITY_CLEANUP_FAILED` with named injected residue, and emitted no success sentinel.
Mock Docker inventory and removal failures also exit nonzero with UNKNOWN/named residue;
successful cleanup is checked against a real daemon. Self-tests use their own sentinel and
cannot report that compatibility phases ran. All Docker resources are registered before
creation, including helper containers, and termination signals trigger cleanup.

This is a compatibility/refusal and backup-recovery test, not an in-place migration. It does
not prove production backup custody or recovery of writes newer than the backup. The canonical
script now removes the shared target-cache mount in disposable Dockerfiles and checks actual
persisted old/current PDP schema coordinates before attempting cross-version restore.
The final canonical script was then executed directly: all three phases, both persisted-schema
checks and verified cleanup passed. Raw output: `evidence/version-compatibility-followup-output.txt`.

The rehearsal was later generalised (2026-09-06): each source version now writes its own
synthetic fixture through its own generator test (`generate_synthetic_version_compatibility_fixture`),
so a binary always starts on files of its own format and every refusal is attributable to the
database; the base is `RATAHQ_VERSION_BASE` (default `294c4724`), readiness failures print the
container diagnostic, and a base without the generator is refused by name. The pinned base
`294c4724` has no generator and its `management-bootstrap.json` format differs (no
`max_operations`), so against it the drill refuses:
`VERSION_COMPATIBILITY_REFUSED: base 294c4724… has no synthetic fixture generator; roll it as a
fresh-ledger cutover`. A same-source base (dangling commit of the working tree) ran both
generators, both image builds and verified cleanup up to the expected
`old and current images contain the same binary` refusal. `test-version-compatibility-contract.sh`
→ `VERSION_COMPATIBILITY_CONTRACT_TEST_OK`.

### Sealed-state scaling cut and stress measurement (2026-09-06, PERSIST-07)

`scripts/development/stress-local-stack.py` against a disposable `local-stack.sh` stack (Caddy
edge with pinned TLS, release images, PostgreSQL 17; M1 Pro, Docker Desktop; 32 writers,
90 s writes, 20 s reads, 20 s mixed, 32-sender replay):

| | before (sealed claims + idempotency ledger) | after (rows + `operations` authority) |
| --- | --- | --- |
| admissions | 21.5→8.5/s decaying; 1,187 in 90 s | 106/s flat (86–123 per 10 s); 9,583 in 90 s |
| write p50 / p95 / p99 | 2,564 / 4,039 / 4,689 ms | 281 / 418 / 711 ms |
| sealed snapshot | 876 KB at revision 1,325 | 63 KB at revision 9,712 |
| peak RSS API / PostgreSQL | 25 / 173 MiB | 33 / 179 MiB |
| verdicts | all true | all true; 0 restarts; readiness 19/19 |

Rows after the run: 9,675 `contribution_records` (16.7 MB), 9,676 `operations` (1.6 MB). The
seal decomposed: `client_authority` 35 KB (tokens 34, replays 34, one onboarding package,
chain head), registry 21 KB, sessions 3 KB. Replay from 32 senders produced one distinct success
body and a 409 `idempotency-conflict` for the divergent body. Reads over the one stress subject:
14 req/s, p50 2.2 s (each projection decodes every claim of that subject) — recorded as the
next limit in `deploy/development/README.md`. Browser journey on the shell (CDP Chromium,
1280 px and 390 px, no horizontal overflow) after the cut: capture → `active`; same claim id
under a fresh key → 409 `claim-conflict`; Dispute → `disputed`; Passport
`counts_by_type {community:appreciation/v1: {active 0, disputed 1}}`; an exact replay with a
fixed idempotency key returned byte-identical receipts and left one `operations` row and one
claim row.

### Database-backed reads and v8 measurement (2026-09-06)

The v8 cut removes the committed contribution index, derives subject epochs from first
admissions, and base64-encodes the five composite component snapshots. Indexed store queries
serve write preflights, Passport and dispute state. Tests preserve epoch-refusal precedence,
withdrawal exclusion from Passport, current-row reads from stale handles, exact operation replay,
startup head/count refusal, and constant sealed size across 64 independently established subjects.

Measured after verification/build jobs finished, using the same M1 Pro / Docker Desktop /
PostgreSQL 17 / pinned-TLS Caddy release stack as above. Each profile used 32 workers,
90 s writes, 20 s reads, 20 s mixed, and 32 replay senders. The dense profile followed the
64-subject profile on the same disposable ledger; its subject had about 167 prior stress claims.

| Observation | 64 subjects | One dense subject |
| --- | ---: | ---: |
| Write admissions / rate | 9,700 / 107.5/s | 9,841 / 109.0/s |
| Write p50 / p95 / p99 | 277 / 407 / 652 ms | 276 / 395 / 564 ms |
| Last-third / first-third write rate | 1.04 | 0.95 |
| Passport read rate | 193.5/s | 2.8/s |
| Passport read p50 / p95 | 162 / 186 ms | 10,587 / 11,711 ms |
| Mixed request rate | 154.6/s | 4.1/s |
| Peak API / PostgreSQL container memory | 13.6 / 191.8 MiB | 115.0 / 205.1 MiB |
| Admitted stress claims accounted for | 10,488 | 9,875 new; 10,042 visible with prior claims |
| Readiness / restarts during load | 19/19 / 0 | 22/22 / 0 |

All implemented stress verdicts passed, including write flatness (threshold 0.60), exact replay,
claim accounting and the 512 MiB API ceiling. **There is no dense-read latency verdict.**
Dense reads regressed from the earlier v7 measurement of 14/s: fetching and decoding all latest
claims for a subject before filtering/counting/paging remains expensive. This cut does not
solve that problem; SQL-side filtering/counting/paging is still needed before claiming dense-read
scalability. The dense read phase drained in 31.8 s despite its configured 20 s launch window.

After 64 subjects: 10,489 contribution rows (18,310,766 payload bytes), 10,490 operations,
44,802-byte snapshot at revision 10,527. After the dense run: 20,364 contribution rows
(35,374,764 payload bytes), 20,365 operations, 64,090-byte snapshot at revision 20,434.
Snapshot differences between these runs include another 32 token exchanges, not retained claims.
Restart after that load reached edge readiness in 0.449 s including Docker restart and polling;
one subsequent Passport request returned the full authorized selection's count correctly (10,043 active
claims for the dense subject) in 0.347 s without contention. This is not an isolated startup
benchmark. Evidence: [64-subject observations](evidence/v8-stress-64-subjects.json),
[dense report](evidence/v8-stress-dense-subject.json),
[restart observations](evidence/v8-restart-after-load.json).

Verification: `PRODUCTION_CONSUMER_WORKSPACE_OK` with real PostgreSQL/process paths and strict
Clippy/fmt; standalone PostgreSQL gate 28 passed; standalone restart/replay suite 16 passed;
`wire_ceremony` passed; public contract, all Raya fixtures, contribution authority, configuration,
runbook, observability, aggregate gates, production docs, edge-route and version-script contracts
all exited zero. The first workspace attempt timed out during migrate-only; the final complete
run above passed without relaxing its timeout. Final container smoke confirmed HTTP 409
`participation-epoch-mismatch` takes precedence over a duplicate claim. Browser smoke confirmed
dispute write → persisted dispute read → rendered Passport with active 0 / disputed 1.
The v7 (`e21bb94`) to v8 rehearsal produced `VERSION_COMPATIBILITY_OK` with both cross-version
directions refused, old backup restored to readiness and cleanup verified.

Integrity scope: head-only startup is not a complete audit. Serving reads check fetched byte
digests and decoded identities, but cannot prove indexed-query completeness or detect interior
rewrites accompanied by recomputed unkeyed digests. The database remains trusted; runtime grants
deny contribution UPDATE/DELETE. Full audit reads check gapless sequences and chain continuity.
No deployment or external production admission is implied.

### Gate honesty (T06) and admission (T01)

`probe_t06_workspace_gates.py` → `T06_WORKSPACE_GATES_OK`; a zero-passed/all-skipped record is now
refused (`CPV2_PHASE4_REFUSED: workspace passed 0 test(s) …`). `probe_admission.py` runs each
preserved counterexample independently and reports `PROBE_COUNTEREXAMPLES refused=2 accepted=0`.

## Residual (needs authorized real-environment work)

- **Peak RSS and p95 write time** (PERSIST-07): measured on a developer host (M1 Pro, Docker
  Desktop, release images; see "Sealed-state scaling cut"), not on the `cx23` deployment host.
  The 512 MiB publication budget is enforced as a preflight predicate; the remaining growth terms
  (dense-subject read cost and transient row materialization) remain unbudgeted; v8 removed the
  committed in-memory claim index but exposed a dense-read latency regression.
- **CI runner isolation** (T08): repo-owned hardening only (distinct runner **labels**, declared
  `release` environment, SHA-pinned actions). Labels are not protected groups. Read-only inspection
  found only the legacy `sabrang-ci` runner label and no `release` environment. Protected-group
  access, ephemeral cleanup, persistence/network/credential denial, and legitimate signing probes
  were not verified; `operations/ci-runner-isolation.md` names them.
- **Production backup host**: the drill ran on a developer host against a disposable stack; the
  deployment host's storage snapshots, cron path, and real age identity custody were not exercised.
  A SIGKILLed backup client leaves its snapshot session alive until `pg_sleep(1800)` ends unless
  terminated.
- **Alert delivery**: rule evaluation is tested; no page was delivered to a real receiver.
- **Key custody**: `HandleDerivationKey` and the evidence attestation secret are typed and
  redacted; who holds them, how they rotate and how they are encrypted at rest is a deployment
  decision outside this repository.
- **Rollback / deletion limits**: the restore rehearsal proves the supported path; whole-database
  rollback resistance and physical deletion are not proven.
