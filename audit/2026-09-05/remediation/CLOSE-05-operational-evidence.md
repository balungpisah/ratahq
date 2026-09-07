# CLOSE-05 — Operational recovery, resource and trust-boundary evidence

Status: **satisfied for CLOSE-05 on the authorized development host** (`sabrang-dev-01`,
Hetzner `cx23`, 2026-09-07). Local disposable drills remain on record below. Image publication
is out of scope. PERSIST-07 stays open: this host's deployed image 404s contribution writes, and
the dense HTTP / startup-memory residuals from leaf 1.4.1 are unchanged.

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

### First SQL-bounded Passport correction (historical `53285eb`, 2026-09-06)

The projection now stores validated grant, period, confidentiality, signal-type and lifecycle
metadata beside every immutable claim version. A metadata-only `contribution_projection_current`
row points to the latest version for each operator/scope/claim key. The same fenced transaction
publishes the ledger append, derived index, sealed snapshot and idempotency result. The immutable
ledger remains SELECT/INSERT-only; the derived index requires SELECT/INSERT/UPDATE, not DELETE.

One PostgreSQL statement checks grant existence, counts the full eligible selection independently
of the cursor, and fetches at most `limit + 1` payloads. Its count branch scans current metadata
directly; its page branch stops at the byte-ordered primary-key limit, then performs one indexed
ledger lookup per selected key. No historical-version sort, subject-payload materialization or
application-memory contribution cache remains. Numeric metadata preserves the complete unsigned
64-bit time range. Counts and payloads share one MVCC snapshot, including during lifecycle writes.

The first SQL implementation was **not accepted**: materializing overlapping metadata sets
reached 24.2 reads/s with p95 1,893 ms at roughly 10,000 dense claims, failing the new gates.
Its plan wrote 361 temporary blocks. The current index and direct count/page branches replace
that design. The failed [report](evidence/passport-projection-materialized-failed.json) and
[plan](evidence/passport-projection-materialized-failed-plan.json) are retained. Experimental
TOAST tuning was discarded; the final profiles use a fresh database matching the shipped schema.

Three consecutive profiles on one fresh disposable ledger used the same M1 Pro / Docker Desktop
host, PostgreSQL 17.11, release images, pinned-TLS Caddy, one subject, 32 workers, 90 s writes,
20 s reads, 20 s mixed traffic and 32 replay senders. Read-phase populations exclude the later
mixed/replay admissions; plan measurements use the larger end-of-profile population.

| Observation | Profile 1 | Profile 2 | Profile 3 |
| --- | ---: | ---: | ---: |
| Active claims during reads / after profile | 8,557 / 8,840 | 16,953 / 17,244 | 26,548 / 26,830 |
| Write admissions/s | 94.8 | 89.8 | 103.1 |
| Last-third / first-third write rate | 1.23 | 0.72 | 0.94 |
| Passport reads/s | 48.2 | 53.6 | 52.6 |
| Passport read p95 | 729 ms | 767 ms | 750 ms |
| Peak API / PostgreSQL container memory | 11.7 / 182.2 MiB | 11.9 / 197.2 MiB | 13.4 / 202.7 MiB |
| Post-profile SQL execution | 8.119 ms | 14.636 ms | 15.853 ms |
| Payload rows fetched for limit 200 | 201 | 201 | 201 |
| Temporary blocks written | 0 | 0 | 0 |

All three profiles pass every stress verdict. Passport phases must now contain only successful
reads, sustain at least **32/s**, and have p95 at most **1,000 ms**; thresholds are explicit in
each report. The saved v8 dense regression fails both new performance checks. These are local
regression gates, not a production SLO. Maintaining the derived index adds one metadata upsert
per claim version; observed write rates were 89.8–103.1/s versus 109.0/s in the prior v8 dense run.
That comparison is not an isolated, paired write-overhead benchmark.

Evidence: profiles [1](evidence/passport-projection-dense-1.json),
[2](evidence/passport-projection-dense-2.json), [3](evidence/passport-projection-dense-3.json);
their [first](evidence/passport-projection-dense-1-plan.json),
[second](evidence/passport-projection-dense-2-plan.json) and
[third](evidence/passport-projection-dense-3-plan.json) execution plans;
[ledger, query and image measurements](evidence/passport-projection-measurements.json).
An actual process restart after 26,830 claims preserved a limit-one page, global counts and
cursor; edge readiness returned in 1.090 s including Docker restart/polling, and the subsequent
Passport read returned 200 in 48 ms. This was not an isolated startup benchmark.
[Restart observations](evidence/passport-projection-restart.json).

The standalone PostgreSQL gate passes 31 tests, including deterministic concurrent lifecycle
publication, full unsigned-time boundaries, byte-ordered cursors, bounded corruption checks,
least-privilege enforcement, and rollback of an earlier projection-index update when a later
row fails. The schema checksum changes again despite unchanged sealed JSON v8: this is a fresh
ledger cut, not an in-place migration or backfill.

The pre-projection v8 (`6787ba2`) rehearsal passed `VERSION_COMPATIBILITY_OK`: both schema
directions refused, the untouched old backup restored to readiness, and cleanup was verified.

Final verification passed `PRODUCTION_CONSUMER_WORKSPACE_OK`: 1,138 tests across 40 result
groups, zero failed or ignored, with real PostgreSQL/process paths and strict Clippy/fmt.
All ten public-contract, Raya-fixture, contribution-authority, configuration, runbook,
observability, gate-honesty, production-doc, edge-route and version-contract checks passed.
[Verification record](evidence/passport-projection-verification.json). Both measured stacks
were torn down and their owned containers/volumes verified absent. No deployment was performed.

### Exact temporal projection and concurrent Passport reads (2026-09-06 UTC)

The follow-up removes the two remaining cardinality-dependent read paths rather than treating
a fresh ledger as a scaling fix. Eligible claims contribute to 17 exact radix16 ancestors.
An arbitrary inclusive unsigned-64-bit period decomposes into at most 466 disjoint nodes;
there is no timestamp rounding or raw-row boundary scan. SQL uses integer `div`, including
near `u64::MAX`. Each node contains active/disputed counts by signal type and byte-ordered
eligible-key memberships. Per-node cursor seeks contribute at most `limit + 1` keys to a
bounded global merge, followed by at most `limit + 1` immutable payload fetches.
Grant existence remains a separate GiST consent-overlap lookup, including confidential and
ineligible claims. Activity-within-consent is checked by both Store validation and SQL constraints.

One fenced transaction publishes the immutable batch append, latest metadata, grouped old/new
count deltas, membership changes, sealed snapshot and durable operation. Net-zero deltas cancel;
empty count nodes and obsolete memberships are removed. The append uses one `UNNEST` insert,
and maintenance considers final versions in the batch and indexed prior current rows, not
historical versions. Full authorization identities are retained and collision-checked beside
their length-framed, full-width SHA-256 partition key. No PostgreSQL extension is required.

The API now prepares under its service mutex, releases it for SQL and bounded payload decoding,
then reacquires it and resamples trusted time before final authorization. Opaque prepared/fetched
values cannot release data directly or cross service instances. Health, current authority and
the same query are checked again; `prepared_revision <= observed_revision <= current_revision`
permits coherent overlapping local writes without an equality-retry loop. An observed database
revision ahead of local authority, or below the prepared revision, refuses. This is not
multi-replica authorization synchronization or whole-database rollback resistance across restarts.

#### Final storage profiles

Fresh 100,000- and 1,000,000-current-claim datasets were populated through the production Store
atomic write API, not by inserting derived rows manually. Fixtures use deterministic,
high-entropy 1,792-byte opaque payloads; returned payloads bind both claim index and lifecycle.
They are **Store-level fixtures, not HTTP/domain admissions**. Half the timestamps are identical;
the remainder span one million seconds, with sparse grants, confidentiality and lifecycle states.
Every request checks exact global counts and page contents. These runs used the M1 Pro
(16 GiB host RAM), Docker Desktop (8 virtual CPUs), PostgreSQL 17.11 constrained to **1 CPU /
1 GiB**, release code, the unchanged 8-connection Store pool, 32 readers, 10-second selections
and 20 seconds of concurrent lifecycle churn.

| Selection | 100k reads/s / p95 ms | 1m reads/s / p95 ms |
| --- | ---: | ---: |
| Full unsigned range | 241.7 / 169.1 | 239.1 / 186.2 |
| Maximal measured cover, 464 nodes | 168.4 / 252.6 | 147.1 / 320.9 |
| Concentrated single second | 255.8 / 177.2 | 258.2 / 160.0 |
| Nonaligned spread period, 80 nodes | 209.3 / 196.1 | 113.1 / 371.3 |
| Sparse grant | 572.6 / 77.9 | 211.2 / 242.7 |
| Sparse time window, eight payloads | 1,544.1 / 51.7 | 1,413.1 / 56.1 |
| Cursor past 99% of keys | 255.3 / 177.8 | 252.0 / 177.8 |
| Exhausted cursor | 2,243.7 / 46.3 | 1,676.3 / 56.2 |
| Empty activity period | 2,098.8 / 47.7 | 1,831.8 / 54.2 |
| Missing grant | 3,714.6 / 13.4 | 3,606.0 / 13.8 |
| Safety including confidential claims | 263.6 / 175.5 | 242.5 / 200.1 |
| Reads during lifecycle churn | 266.2 / 164.3 | 252.3 / 168.3 |

All twelve phases at both sizes pass the unchanged **32 reads/s / 1,000 ms p95** gates with
zero correctness errors. These are local regression thresholds, not production SLOs.
SQL cardinality checks confirm exactly 100,000 / 1,000,000 current claims and 1,542,920 /
15,429,200 memberships: 17 for each of the 90,760 / 907,600 eligible current claims.

Both custom and generic plans were executed for all eleven static selections at each size.
None sequentially scans the claim, current-metadata, count or membership tables; small scans of
the four partition identities and one snapshot row remain legitimate. Membership scans reject
zero rows after lookup. The largest measured candidate merges are 2,074 / 5,646 metadata rows;
the bound is `cover_nodes * 201`, **not 201 metadata rows**. Payload fetches never exceed 201,
and no plan writes temporary blocks.

A forced-custom million-row query initially triggered LLVM JIT and took 1,408 ms. Repeated
JIT-enabled executions took 41–62 ms versus 4.3–5.5 ms with JIT disabled; the initial startup
cost was not separately isolated. Store connections now set `jit=off` for this OLTP workload,
not just in the benchmark. Final profiles were rerun on fresh datasets with that source change.
The final 464-node custom plan took 5.133 ms, without JIT.

#### Write and storage costs

| Observation | 100k | 1m |
| --- | ---: | ---: |
| Atomic batch size | 1,000 claims | 1,000 claims |
| Batch population rate | 2,211.9 claims/s | 2,238.8 claims/s |
| Single lifecycle transitions under 32 readers | 119 in 20 s | 113 in 20 s |
| Transition rate / p95 | 5.94/s / 223.1 ms | 5.62/s / 244.5 ms |
| Derived projection tables and indexes | 0.602 GiB | 6.019 GiB |
| Immutable contribution table, indexes and TOAST | 0.255 GiB | 2.545 GiB |

The 17 memberships per eligible claim are a substantial storage/write tradeoff. Sizes are
after population and exclude WAL, backups and replicas. Batch ingestion and a single lifecycle
writer under saturated readers are different workloads; neither is individual HTTP admission
throughput nor an isolated paired measurement of index overhead.

#### Packed partition_no stopping point

The same PostgreSQL 17.11 `postgres:17-bookworm` digest, 1 CPU / 1 GiB container, 8-connection
pool, 32 readers and 1,792-byte fixtures were re-run on one disk-backed volume for an unpacked
`8db73fc` baseline and the packed schema. Membership still stores 17 ancestor `record_key`
rows per eligible claim. Counts, page order, grant/confidentiality/lifecycle rules and the
466-node cover bound are unchanged. Cardinality on the packed run is again 100,000 / 1,000,000
current claims and 1,542,920 / 15,429,200 memberships.

Sequence is no longer stored on memberships. Pages merge cover keys first, then join
`contribution_projection_current` only for the `limit + 1` keys; joining current per cover
node missed the 1m nonaligned 1,000 ms p95 gate twice before that change. `partition_no` is a
dense `INTEGER` assigned with `MAX + row_number` only for new identities, not a PostgreSQL
sequence. Concurrent first inserts share the journal's SERIALIZABLE/23505 retry budget;
exhaustion is SQLSTATE `22003` without wrap; a logical schema copy restores the same numbers
and pages.

| Observation | Unpacked 100k / 1m (same sitting) | Packed 100k / 1m |
| --- | ---: | ---: |
| Derived projection tables and indexes | 0.602 / 6.020 GiB | **0.359 / 3.585 GiB** |
| Membership table and indexes | 0.525 / 5.252 GiB | 0.288 / 2.881 GiB |
| Immutable contribution table, indexes and TOAST | 0.255 / 2.683 GiB | 0.255 / 2.683 GiB |
| Batch population rate | 2,098 / 2,198 claims/s | 3,247 / 2,788 claims/s |
| Lifecycle transitions under 32 readers | 4.64/s / 5.15/s | 4.84/s / 5.09/s |
| Full-range reads, rps / p95 ms | 222.8 / 255.0 and 222.3 / 224.6 | 221.2 / 223.8 and 205.4 / 225.9 |
| Nonaligned 80-node reads, rps / p95 ms | 205.6 / 200.5 and 110.0 / 417.6 | 221.0 / 194.3 and 148.0 / 315.5 |

Packed WAL during the driver's populate-through-churn envelope was **8.14 GiB** (`pg_wal_lsn_diff`).
The unpacked binary's whole-process `pg_stat_wal.wal_bytes` delta for the same 100k-then-1m
script was **11.10 GiB**; the envelopes are not identical, but the packed index is not
larger-WAL. All twelve phases passed 32 reads/s and 1,000 ms p95 at both sizes after the page
join fix. This is the verified packing stopping point: do not drop `record_key` or the 17
ancestor rows unless a later measured budget, load or p95 requirement demands it.

Evidence: [packed profile](evidence/passport-packed-scaling.json),
[unpacked same-host profile](evidence/passport-unpacked-scaling-same-host.json),
[paired measurements](evidence/passport-packed-measurements.json).

#### Real HTTP integration

The final release API also passed the actual pinned-TLS Caddy stress path with 32 clients:
90 seconds of writes, 20 seconds of reads, 20 seconds of mixed traffic and 32 replay senders.
It had **18,096 active claims during reads**, reaching 18,858 after the profile. Passport reads
reached **206.7/s at 282.5 ms p95**; writes reached 88.5/s at 547.2 ms p95, with a 0.91
last-third/first-third ratio. Every stress verdict passed, including admission accounting,
cursor paging, readiness, replay singularity and absence of server errors or restarts.
Sampled API container memory peaked at 22.8 MiB. The API limit was 2 CPUs / 1 GiB; PostgreSQL
had 1 GiB and no explicit CPU cap. This is not a million-claim HTTP measurement.

A subsequent actual API restart preserved the same bearer token, limit-one page, full counts,
cursor and exclusive next page at 18,858 claims. Readiness returned in 0.818 s, including restart
and polling, and the first read took 72 ms. Independent verification gates were running, so this
is a correctness smoke, not an isolated startup benchmark.

Evidence: [100k profile](evidence/passport-radix-100k.json),
[1m profile](evidence/passport-radix-1m.json),
[100k plans](evidence/passport-radix-100k-plan.json),
[1m plans](evidence/passport-radix-1m-plan.json),
[JIT comparison](evidence/passport-radix-jit-comparison.json),
[HTTP report](evidence/passport-radix-http.json),
[restart](evidence/passport-radix-restart.json), and
[physical cardinalities, storage and resource limits](evidence/passport-radix-measurements.json).
The reproducible driver is `engine/ratahq-store-postgres/examples/passport_scaling.rs`.

The schema checksum changes relative to `53285eb`, while sealed JSON remains v8. This is a
fresh-ledger cut, not an in-place migration or backfill. Immutable rows remain SELECT/INSERT-only;
current metadata permits UPDATE, partitions SELECT/INSERT, counts SELECT/INSERT/UPDATE/DELETE,
and memberships SELECT/INSERT/DELETE. The two named invoker functions require explicit EXECUTE with
PUBLIC execution revoked. Runtime readiness and the deployment grant example enforce this split.

Final verification passed `PRODUCTION_CONSUMER_WORKSPACE_OK`: **1,151 tests across 41 result
groups**, zero failures or skips, with real PostgreSQL/process paths and strict Clippy/fmt.
The first attempt hit the unchanged 2,400-second Cargo limit with no reported test failures;
the unchanged retry completed successfully. The focused PostgreSQL gate passed 35 tests,
service restart/journey suites passed 45, and API concurrency checks passed 3. All ten
operational/public-contract checks passed. The `RATAHQ_VERSION_BASE=53285eb` rehearsal refused
both incompatible schema directions, restored the matching backup to readiness, and verified
cleanup. [Verification record](evidence/passport-radix-verification.json).

The benchmark database, retained schemas and owned volume, HTTP stack, images and scratch
were removed; the final workspace gate also left no owned process containers or volumes.
[Cleanup record](evidence/passport-radix-cleanup.json). No deployment was performed.

### Gate honesty (T06) and admission (T01)

`probe_t06_workspace_gates.py` → `T06_WORKSPACE_GATES_OK`; a zero-passed/all-skipped record is now
refused (`CPV2_PHASE4_REFUSED: workspace passed 0 test(s) …`). `probe_admission.py` runs each
preserved counterexample independently and reports `PROBE_COUNTEREXAMPLES refused=2 accepted=0`.

## Authorized host evidence (2026-09-07)

Owner instruction this sitting: deal with the remaining CLOSE-05 residuals on the unlazy
leaves. Host: Hetzner `sabrang-dev-01` (`cx23`, 2 vCPU, 4 GiB RAM, 40 GiB disk, no swap,
Ubuntu 24.04, hel1, Hetzner backups window `06-10`). Machine records:
`audit/2026-09-07/remaining-work/evidence/`.

### Peak RSS and p95 write time

Agreed load on this host: 8 workers, 60 s, `POST /api/v1/token` through Caddy
`ratahq.internal` (the write the **deployed** image actually serves). Peak RSS: API **5.4 MiB**,
PostgreSQL **45.5 MiB** (idle 3.1 / 43.1 MiB). Token p95 **98.2 ms** (6208 requests, 39×200 /
6169×429; genesis authentication quota is 100). Loopback
`POST /api/v1/contribution/typed-claims` returns typed `404 not-found`. The live Caddyfile still
forwards retired `/api/v1/trust/*` and does not forward contribution routes. **Not** a
production SLO and **not** the M1 Pro / 1 CPU 1 GiB packing profile. PERSIST-07 remains open
until contribution writes exist on this encoding and the 1.4.1 dense-read / startup-memory
residuals are named or closed.

### Production backup host

Cron `17 3 * * *` already produced daily age ciphertext. Decrypting identity is off-host
(`~/.config/sabrang/ratahq-backup.agekey`). Restore rehearsal of
`ratahq-20260907T031701Z` against the host image
`sha256:3dc0685bc250829195bac7eb484a0750d1aec9e77ca1ae264fa64374d9b31ebb` printed
`RESTORE_REHEARSAL_OK` rto=5s, row counts matched, owned resources destroyed
(`host-restore-rehearsal.json`). Unauthenticated contribution read on that image is typed 404.

Defect found: the deployed `backup-postgres.sh` wrote a plaintext `*.dump` then encrypted it.
SIGKILL after the dump appeared left `/opt/sabrang/backups/ratahq-20260907T061158Z.dump`; it was
shredded. The streaming script from this repository was installed on the host. SIGKILL after the
snapshot holder started left `application_name=ratahq-backup-snapshot-holder-c66f929657f0368a`
active and a `.dump.age.partial`; the holder was terminated. A subsequent streaming backup printed
`DEVELOPMENT_BACKUP_OK ratahq-20260907T061211Z-03015e604a69c799`. No plaintext `*.dump` remained.
Off-site sync still prints `OFFSITE_SYNC_REFUSED` (no `offsite.env`).

### Alert delivery

Webhook sink `close05-alert-sink` on `sabrang-development_backend` received distinct routes:

| Path | Alert |
| --- | --- |
| `/missing` | `RataHQContextualProbeMissing` (Prometheus, already firing) |
| `/stale` | `RataHQContextualProbeStale` (synthetic) |
| `/violation` | `RataHQContextualProbeViolation` (synthetic) |
| `/other` | `RataHQCapacityExhausted` (from the token load) |

Alertmanager was returned to the repository silent receiver. This is delivery to a real
receiver, not a human Telegram pager. Live `/metrics` label names: `code`, `component`,
`direction`, `le`, `method`, `route`, `status`, `version`. No bearer/password/seed/attestation
needles.

### Key custody

See `operations/development-host-custody.md`. Holders: Hetzner operator / `sabrang` on
`sabrang-dev-01` for `HandleDerivationKey` in `custody.json` (`0400`, uid 65532); age decrypt
identity off-host. Attestation secret not established (empty evidence store). Encryption at rest:
unencrypted guest `ext4` plus age ciphertext for backups. Rotation scheduled **2026-10-07**.

### Rollback / deletion limits

See `operations/rollback-and-deletion-limits.md`. Whole-database rollback is **out of scope**
(PERSIST-09). Physical deletion on this host does not follow from SQL `DELETE` or from a passing
restore rehearsal.

### CI runner isolation (T08)

Closed 2026-09-07. Hetzner `sabrang-ci-01` runs verification and is not on `10.42.1.0/24`;
`release-image.yml` stays GitHub-hosted `ubuntu-24.04`. Image publication is out of scope.

## Residual (not CLOSE-05 blockers)

- PERSIST-07: contribution encoding not deployed on this host; dense HTTP reads and startup-memory
  bound still named on leaf 1.4.1. M1 Pro numbers are not cx23 SLOs.
- Off-site backup sync not configured.
- No human paging receiver (Telegram example remains untracked).
- Guest disk and Hetzner server backups are not application-managed erasure.
