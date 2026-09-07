# CLOSE-07 — Release decision input (2026-09-07)

This is the accountable owner's input, not the decision. The implementing agent will not check
the CLOSE-07 ledger box. It names every residual, every excluded path and every intentionally
unpromoted candidate after the 2026-09-07 remaining-work sitting.

Tested revision: `98931a346f7d19723f66457868742d924ba961dd` (`98931a3`, 2026-09-07). Supersedes
`ce3b9d9`, which was named before CLOSE-01 closed and before verification was repaired.
`98931a3` is the revision GitHub Actions run 34122635488 verified green on Hetzner
`sabrang-ci-01` across all five jobs, and the revision recorded in
`/opt/sabrang/ratahq/DEPLOYED-REVISION` on `sabrang-dev-01`. Packing stop at
`9e5ab07` is unchanged: 17 ancestor `record_key` rows retained.

Later Passport scaling and host CLOSE-05 measurements are in
[CLOSE-05](CLOSE-05-operational-evidence.md). They do not replace independent review
(CLOSE-01) or authorize deployment.

## What is safe to say

- The **current public consumer contract** has repository repairs for PERSIST-01/02, SEC-04,
  SEC-01/02/10, MATH-01, T01, in-repo SEC-03, and T02 (`REAL_EDGE_JOURNEY_OK`). This is **not**
  a claim that every repaired invariant is independently validated. CLOSE-01 remains open.
  CLOSE-04 remains open: MATH candidates are uncertified. No critical surface is declared
  production-safe in this file.
- Readiness no longer flaps under healthy writes (SEC-05), held authorization permits are bound
  to every freshness axis (SEC-09), exhausted session families fail closed (SEC-02), framework
  extractor rejections keep the typed envelope and request id (SEC-12/13), and client refresh
  waits are bounded (SEC-08).
- Backup and restore have a live, repeatable drill that passes end to end and that caught three
  real script defects (T03/T04/T05).
- Gate honesty holds: zero-passed or skipped runs cannot print a workspace sentinel (T06), the
  admission verifier cannot print ADMITTED from fabricated evidence (T01), verification never
  mutates the live tree (T11), setup is one versioned declaration with PEP 440 ordering (T09),
  the abstention probe reads the exact contract path and reports its own age (T10).
- CLOSE-02 was reopened and freshly executed after the ledger fixes: **1095 engine tests,
  0 failed, 0 ignored**, real disposable PostgreSQL/process paths, strict workspace Clippy and
  formatting passed. `evidence/workspace-followup-result.json` records exact input/output hashes
  and the unchanged engine/workspace-gate source state. The final compatibility script was
  separately executed successfully after its build-provenance repair. This replaces the stale
  1087-test evidence, not independent review or deployment approval. The two earlier CLOSE-03
  (`REMEDIATION_CONTRACTS_OK`) runs remain historical and were not rerun as a full aggregate here.

## Open P1 items (block critical reliance on the affected surface)

| Ticket | Surface | Why it is still open |
| --- | --- | --- |
| PERSIST-03 | Candidate v2 evidence ledger | Codex C reopened for missing lifecycle CAS. Later in-repo adapters compare `expected_lifecycle_revision`; that is not CLOSE-01 recertification. 1.3.1 **retains** quarantine. Not public HTTP. |
| MATH-02, MATH-03, MATH-06 | Phase 4/5 reliability candidate | Codex C reopen reasons remain uncertified. 1.3.1 **retains** quarantine. Consumer path still emits `PropagationNotAuthorized`. |

T08 runner isolation is **closed**: verification is Hetzner `sabrang-ci-01` off the app
private network; signing does not share that host. Image publication is out of scope and
is not an open gate.

## Open P2/P3 items

MATH-04, MATH-05, MATH-09, MATH-10 (candidate semantics and inert options; quarantined).
Recorded test-coverage gaps on otherwise closed tickets: PERSIST-01/02, SEC-01/04/06/07/11,
MATH-01, PERSIST-06, IDTEN-01/02/03, RESEARCH-01/03, CUSTODY-01, T07 (each ledger REVIEW
line lists the missing cases).

PERSIST-05/09 follow-up repairs authenticate authoritative reads and fence manifest collection
against cooperative journal revisions, with post-open tamper and controlled interleaving tests.
They remain candidate-only. PERSIST-07 exposes a partial size estimate, never a complete-state
fit verdict; omitted PDP contents and operational measurements remain open.

CLOSE-04 records uncertified candidate MATH work. 1.3.1 retains quarantine; the CLOSE-04
ledger box stays open. Arithmetic tests cannot certify RESEARCH-08 model validity.

## Intentionally unpromoted candidates (enforced quarantine)

Written decision: [CANDIDATE-PROMOTION-DECISION.md](CANDIDATE-PROMOTION-DECISION.md) (2026-09-07, **RETAIN**).

- Phase 4/5 reliability derivation and room-moderation projection: `consumer.rs` emits
  `ContextualAbstentionReason::PropagationNotAuthorized`; Phase 5 `check_production_invariants`
  guards that branch; the abstention probe (T10) alerts on any other outcome.
- v2 durable evidence ledger (`DurableEvidenceLedger`): store-global by decision (PERSIST-08),
  not wired to the public contract.
- Research standing candidates: RESEARCH-08 retain-quarantine decision; `advancement=false`.

## Residual risks needing authorized real-environment work (CLOSE-05)

CLOSE-05 on `sabrang-dev-01` is recorded in `CLOSE-05-operational-evidence.md` (2026-09-07).
Still open outside that ticket: PERSIST-07 contribution writes and dense-read/startup-memory
residuals; off-site backup sync; a human paging receiver; whole-database rollback remains **out
of scope** (PERSIST-09). Image publication is out of scope.

## Format and migration decisions made (rollback notes)

| Change | Old bytes | Disposition |
| --- | --- | --- |
| `ratahq-provider-assertion/2`, `ratahq-session-claim/2`, `ratahq-authentication-fact/2` | v1 refused at verify/restore | No in-place migration of v1 claims. Session reissuance does not migrate the durable service/PDP state; follow the whole-database refusal procedure below. |
| PDP snapshot schema v2; delegation ledger carries `authority_generation`; permits bind it | Old signed durable service state is incompatible even when human recovery is unused | There is no in-place migration. Before upgrade, drain writes and retain the old deployment plus an old-format database backup. Start the new version against a restored copy first. Refuse deployment on incompatible state; do not re-seal bytes the new version cannot authenticate and interpret. |
| Evidence attestation `ratahq-evidence-metadata-attestation/2` keyed by a service-held secret | Public-key MACs no longer verify | Candidate path only; existing candidate stores must be rebuilt with an established secret. |
| Evidence tombstone `ratahq-evidence-tombstone/2` | v1 has no retained-field MAC and is refused | Candidate only. Authenticate the complete retained tombstone before deleting the original entry. Available authenticated entries and pending erasures can complete into v2. Already-erased v1 rows cannot be safely upgraded from their untrusted bytes: refuse candidate startup and recover from trusted source material under an explicit migration decision; do not attach a new MAC or reconstruct erased content automatically. Old readers likewise reject v2's new required field. Keep code, database backup and attestation secret matched on rollback. |
| Population campaign schema v2 (`unpaired-dense-family`) | v1 reports still replay | Frozen v1 bytes untouched. |
| Backup manifest `schema_version: 2`, holder `application_name`, lock fd closed in children | v1 manifests restore unchanged | Operational only. |
| First Passport selection columns and transactional current metadata index (`53285eb`) | Pre-projection v8 has a different embedded schema checksum | Historical fresh-ledger cut; sealed JSON remains v8. Preserve the matching old image and whole-database backup. Its rehearsal used `RATAHQ_VERSION_BASE=6787ba2`. |
| Exact temporal counts, eligible memberships and projection maintenance functions | The first indexed v8 ledger (`53285eb`) has a different embedded schema checksum | Fresh ledger, not an in-place migration or backfill. Sealed JSON remains v8; rehearse with `RATAHQ_VERSION_BASE=53285eb`. Immutable rows stay SELECT/INSERT-only; current metadata gains UPDATE, partitions SELECT/INSERT, and counts/memberships SELECT/INSERT/UPDATE/DELETE. Grant the two named invoker functions EXECUTE and revoke PUBLIC execution. Preserve old image and complete old database together. |
| Readiness reads `commit_in_flight` next to poison | none | Process restart applies it. |
| Actions pinned to commit SHAs | tags | Update pins by reviewed change. |

## Stage scope for the upgrade and rollback procedures below (amended 2026-09-07)

Owner decision 2026-09-07: RataHQ has no customers and no data anyone depends on. The
procedures in this section were written to protect production data. Until that data exists,
they are **not** the operating procedure. A version change is a clean cut:
[`operations/clean-cut-deployment.md`](../../../operations/clean-cut-deployment.md).

Nothing in the code changed. Every schema-version refusal stands, and the binary still
declines durable state it cannot authenticate and interpret. Only the operator's response to
a refusal changed: destroy and re-initialise, rather than restore a verified backup and keep
the old binary.

Retaining an unused migration path had a measurable cost. `sabrang-dev-01` still runs an image
older than `/api/v1/contribution/typed-claims` (`51f5de7`, 2026-09-04) and answers 404 to every
contribution write, which is also why PERSIST-07 cannot be measured.

**Re-arm trigger.** The moment RataHQ holds data anyone outside this team would miss — the
first real tenant, the first external user, the first disputable claim — everything below
becomes mandatory again, unmodified. The backup and restore drill already exists and passes
(T03/T04/T05), so re-arming is a decision rather than a build. Record the date in
`operations/clean-cut-deployment.md` when it happens.

The format and migration table above is unchanged and still accurate. It records what is
incompatible with what, which a clean cut needs in order to know that a wipe is required.

## Rollback plan

Source rollback and data rollback are separate operations; neither is a session-only fix. The
executable rehearsal `scripts/development/rehearse-version-compatibility.sh` builds the pinned pre-v2 audit base
in a disposable detached worktree and the current working tree, then runs both services against
disposable PostgreSQL. It requires current to refuse a HEAD-populated database without recovery,
HEAD to refuse a current-populated database, and a restored untouched pre-upgrade whole-database
backup to make HEAD ready again. The local live rehearsal has exercised both refusal directions
and backup recovery; it is not a migration implementation or proof of production backup custody.
The latest rehearsal uses only generated synthetic custody with private host/UID-restricted
volume permissions and reports cleanup failures. Clean per-version target directories and
persisted PDP schema checks replace the earlier ambiguous shared-Cargo-cache runs; see
`evidence/version-compatibility-clean-provenance.md`.
No JSON-bytes unit test substitutes for this result. The two refusal directions use
separate databases in one isolated PostgreSQL: after the first fail-closed refusal, making current
write that database would itself require the manual conversion or deletion this release forbids.

Upgrade/refusal procedure: quiesce writers; take and verify a whole-database backup; restore it
to an isolated target; run the new binary against that copy. If restore reports an unsupported
schema, invalid signature or any incompatible durable state, abort the deployment and keep the
old binary and production database together. No automatic conversion is supplied by this
release, and operators must not discard or default
the missing authority generation.

Rollback procedure: if the new version has not written durable state, stop it and redeploy the
old binary against the untouched old database. If it has written, stop all writers and restore
the verified pre-upgrade whole-database backup before starting the old binary. If that backup
cannot be restored and verified, refuse rollback and escalate; do not point the old binary at
new-format data. Candidate evidence stores using the new attestation secret likewise require
their matching pre-upgrade backup and code/key material.

## Decision requested from the accountable owner

Check the CLOSE-07 ledger box only if you accept this file.

1. Confirm no critical-use claim is made until CLOSE-01 is an independent review, and that
   candidate surfaces stay excluded per `CANDIDATE-PROMOTION-DECISION.md`.
2. CLOSE-05 host evidence is already recorded; PERSIST-07 remains open.
3. Treat MATH-02/03/04/05/06/09/10 and PERSIST-03 as accepted retained quarantine, not as
   promoted work, until a replacement promotion decision exists.
4. Accept the 2026-09-07 stage scope: pre-customer deployment is a clean cut
   (`operations/clean-cut-deployment.md`), and the upgrade/rollback procedures re-arm in full
   at the first real tenant.
