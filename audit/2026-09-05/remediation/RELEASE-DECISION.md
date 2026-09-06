# CLOSE-07 — Release decision input (2026-09-05, remediation pass 2)

This is the accountable owner's input, not the decision. It names every residual, every
excluded path and every intentionally unpromoted candidate after two remediation passes and one
independent review. Tested revision: working tree on top of base `294c4724462ac0d54a7b25e5b5a1e112a37dc86b`
(uncommitted; commit deliberately withheld until asked).

Later Passport scaling changes and their current local measurements are recorded separately in
[CLOSE-05](CLOSE-05-operational-evidence.md). They do not replace the original independent review
or authorize deployment; the original review dispositions and external release gates remain.

## What is safe to say

- The **current public consumer contract** has repository repairs and review evidence for
  PERSIST-01/02, SEC-04, SEC-01/02/10, MATH-01 and T01. This is not a claim that every repaired
  invariant is validated. T02 remains open: its Caddy routing evidence uses mock upstreams,
  not the required real Caddy→API→shell integration. CLOSE-01 remains open under its original
  acceptance wording; performing and acting on a review does not close missing validation.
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
| SEC-03 | Internal recovery (human authn) | Recovery binds caller-supplied subject/attempt into the marker without proving an independently enrolled credential belongs to that subject; one signed passkey assertion can be re-admitted into another attempt. UV inference is fixed. Not reachable through the public consumer contract; blocks any product that exposes recovery. |
| PERSIST-03 | Candidate v2 evidence ledger | No atomic lifecycle compare-and-swap in either store adapter; two writers can both acknowledge. Quarantined; must be fixed before v2 evidence promotion. |
| MATH-02, MATH-03, MATH-06 | Phase 4/5 reliability candidate | Registration omits outcome type/maturity; independence abstention gaps; encodability guard masked. Quarantined; consumer path still emits `PropagationNotAuthorized`. |

Deployment gate T08 is also **open**: custom runner labels route jobs but do not select or
prove protected runner groups. Restricted access, ephemeral cleanup and network/credential
separation require enforcement and adversarial verification before release signing is trusted.

## Open P2/P3 items

MATH-04, MATH-05, MATH-09, MATH-10 (candidate semantics and inert options; quarantined).
Recorded test-coverage gaps on otherwise closed tickets: PERSIST-01/02, SEC-01/04/06/07/11,
MATH-01, PERSIST-06, IDTEN-01/02/03, RESEARCH-01/03, CUSTODY-01, T07 (each ledger REVIEW
line lists the missing cases).

PERSIST-05/09 follow-up repairs authenticate authoritative reads and fence manifest collection
against cooperative journal revisions, with post-open tamper and controlled interleaving tests.
They remain candidate-only. PERSIST-07 exposes a partial size estimate, never a complete-state
fit verdict; omitted PDP contents and operational measurements remain open.

CLOSE-04 contains repository-local work: independent numerical oracles, unmasked encodability
tests, property tests and candidate implementation repairs. Only unresolved semantics require
model-owner decisions; external ownership is not a reason to defer the local work.

## Intentionally unpromoted candidates (enforced quarantine)

- Phase 4/5 reliability derivation and room-moderation projection: `consumer.rs` emits
  `ContextualAbstentionReason::PropagationNotAuthorized`; Phase 5 `check_production_invariants`
  guards that branch; the abstention probe (T10) alerts on any other outcome.
- v2 durable evidence ledger (`DurableEvidenceLedger`): store-global by decision (PERSIST-08),
  not wired to the public contract.
- Research standing candidates: RESEARCH-08 retain-quarantine decision; `advancement=false`.

## Residual risks needing authorized real-environment work (CLOSE-05)

CI runner isolation probes (T08); production-host backup/restore with real custody; peak RSS and
p95 write latency (PERSIST-07); alert delivery; key custody/rotation procedures; whole-database
rollback resistance. None of these can be closed from this repository.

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

1. Confirm critical reliance is limited to the public consumer contract listed above, with
   SEC-03 recovery and every candidate surface excluded.
2. Authorize or decline the real-environment work listed under CLOSE-05.
3. Assign owners for the reopened MATH/PERSIST-03/SEC-03 items or record them as accepted risk.
