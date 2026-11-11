# Authority persistence cleanup gate record — 2026-11-12

Status: append-only admission evidence for R8 phase 6. This records code
integration, not deployment, restore rehearsal, population capacity, or closure
of the remaining receipt-authentication gap.

Base: `ea788e4`. Reviewed candidate:
`63c84b4fab497f93a01b6f47026abefd811c5662` (contains `853e17a`).
Merge on main: `54adf758db9e6fc4fe32ee7edac38cd7c93bb7f6`, made with
`git merge --no-ff`, without conflicts. Both merge and candidate have tree
`15bb28cad17efeb6f322ab57cfd0605b12614999`. No implementation change was
introduced by integration. Subsequent additions are this evidence record and
its audit attachments.

## Admitted changes

The obsolete composite snapshot codecs, budgets, population ceilings, global
token cap, engine-artifact persistence, maintenance writers and refusing store
trait defaults are removed. Store methods needed by active consumers remain
explicit implementations. The journal table remains the live tenant evidence
stream; its global sequence column has not been re-keyed.

Startup authenticates the authority head, bounds entity reads, and checks each
token page against the verified store revision. The final probe of an accepted
startup attempt compares retained receipt and history revisions with that head;
a changed head can cause a bounded retry. The check covers rows present at that
final observation, not arbitrary later database changes. Real commits cannot
use the reserved `i64::MAX` unversioned-receipt stamp.

## Candidate gates

All nine gates below exited 0 on the exact candidate. The coordinator checked
each log's full HEAD header and terminal `exit=0`, as well as the runner's
terminal `done`. Commands, UTC start/end times, local log paths and SHA-256
hashes are preserved in
[candidate-gates.json](2026-11-12-authority-cleanup-evidence/candidate-gates.json).

| Gate | Evidence |
| --- | --- |
| `cargo fmt --all -- --check` | exit 0 |
| Workspace Clippy | exit 0, warnings denied |
| Store tests | exit 0 |
| Service tests, all features | exit 0 |
| `scripts/production-consumer/postgres-gate.sh` | `PRODUCTION_CONSUMER_POSTGRES_OK` |
| `scripts/readiness/verification_layered.sh` | `VERIFICATION_LAYERED_OK` |
| `scripts/production-consumer/process-journey.sh` | `PRODUCTION_CONSUMER_PROCESS_JOURNEY_OK` |
| `scripts/verify.sh` | `VERIFY_OK` |
| `scripts/falsify_guards.py` | 24 listed guarantees falsified by their guard-removal probes |

The layered gate ran the complete engine workspace through the disposable
PostgreSQL workspace gate (`PRODUCTION_CONSUMER_WORKSPACE_OK`), followed by the
representative experiment suites and test-map integrity. The map covered 322
names: 204 live, 98 retired, and the remaining successor references. The
falsifier is evidence only for its 24 manifest entries, not every system claim.
The separate journey gate includes the zero-configuration trust journey.

On merged main, `scripts/readiness/identity_lifecycle.sh` also exited 0 with
`IDENTITY_LIFECYCLE_OK`, checking both the identity suite and its pinned journey
names. Its log/hash are recorded in
[merged-identity-gate.json](2026-11-12-authority-cleanup-evidence/merged-identity-gate.json).
The complete workspace was not needlessly rerun after a tree-identical merge.

Runs used the shared Cargo cache, `huacnlee/cargo 0.102.0-9`,
`CARGO_INCREMENTAL=0`, and `CARGO_FORK_AUTO_UPDATE=0`, without a target-directory
override. Earlier interrupted attempts are not counted as passes. The first
candidate PostgreSQL run was terminated externally after its normal-mode suite
passed; the detached full rerun passed. Earlier layered and journey attempts
were also interrupted. One earlier layered log reported migration failures
after its database was removed while child tests remained alive; the final
complete run did not reproduce them. The first merged identity invocation was
denied access to the shared Cargo lock by the sandbox; the approved invocation
passed. Local logs and hashes for these attempts are preserved in
[interrupted-attempts.json](2026-11-12-authority-cleanup-evidence/interrupted-attempts.json).

## Review and test-retirement accounting

Independent source reviews covered store/PostgreSQL deletion boundaries,
migration 0012, tenant stream preservation, service startup, API refusal
mapping, identity restoration and tenancy. The fixed `853e17a..902d233`
store review found a P2 helper defect: distinct history batches racing from
one revision shared a receipt identity. `5d894fe` derives that identity from
the batch; ten targeted PostgreSQL runs passed, followed by the final broad
gates. The startup review confirmed the final-probe race and reserved-stamp
boundary fixes, with no new source finding in its scope.

The audit then found weakened test observations: some journal checks watched
only known tenants, and receipt checks observed only named receipts or maxima.
`63c84b4` restores whole-journal totals, including the continuity suites, and
complete stored receipt values for every operator. The coordinator reviewed
the complete 12-file repair delta without a new finding. All final gates ran
after that repair. A passing earlier candidate was not used to waive these
assertion repairs.

Exact named test inventories and per-test reasons are preserved in the
[audit attachment index](2026-11-12-authority-cleanup-evidence/README.md).
They record two intervals rather than adding overlapping counts:

- `ea788e4..853e17a`: 59 mechanically labelled deletions plus four tenancy
  snapshot tests incorrectly labelled moves, hence 63 removed definitions;
  145 mechanically labelled changed bodies and 34 additions. The per-test
  audit documents the known unchanged-body parser false positive and the
  deleted Python preflight `main()` omitted by the Rust-oriented name list.
- `853e17a..63c84b4`: 32 removed definitions (22 tests and 10 conformance
  helpers), 120 changed bodies, no moves, and 13 additions. Per-test reasons
  explain every removal and replacement. Earlier reasons are superseded by
  the final repair dispositions where stated.

The history missing-fence initialization race formerly reachable through a
deleted maintenance writer is no longer reachable through the surviving
commit contract, which serializes writers on the authority head. Its rewritten
test retains real contention, deleted-fence recovery, and no-position-reuse
checks. This is a documented removal of coverage for a removed path, not
evidence that the old interleaving was exercised.

The readiness evidence map retains its historical bytes and appends nine
retirement entries. The coordinator also verified the map checker accepts the
current map and refuses injected self-cycles and missing successors; those
map-only checks are separate from the full layered gate above.

## Open limitations and operational boundary

- **Major, pre-existing receipt-authentication gap remains open.** Receipt
  bytes and their stored revisions are unauthenticated. A database writer can
  lower a stamp or forge a receipt. The new startup checks catch partial
  rollback that leaves newer receipts/history intact; they do not provide
  cryptographic receipt freshness or close arbitrary receipt forgery.
- Every token page is checked in code. The regression covers movement
  between entity rows and the first token page, including retry exhaustion.
  A revision change between two token pages after page one is accepted lacks
  a dedicated regression. This remains a nonblocking minor test gap.
- Journal re-keying is deferred. `list_contribution_records`, old-state
  refusal branches, tenancy serde forms and `evidence_journal_head` remain
  deliberately live. Phase 7 measurement is separate; no capacity claim is
  made here. `rehearse-restore.sh` was not run.
- Migration 0011 stamps existing receipts `i64::MAX`. A retained receipt with
  that stamp causes startup refusal; a database with no receipts when 0011
  ran is not affected by that rule. A format-10 composite head also refuses.
  Other headless, integrity, history and revision refusals still apply.
- Migration 0012 does not categorically refuse all older stores. With the
  service stopped, it destructively drops retired artifact tables, deletes
  journal rows without tenant identity, and enforces non-null tenant identity
  and tenant sequence. A row with tenant identity but no tenant sequence
  would abort the migration; historical reachability of that shape was not
  established in this review. No production database was migrated and no
  deployment or re-initialization was performed as part of this admission.
