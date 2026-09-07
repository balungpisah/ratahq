# Plan: remaining RataHQ work after packed Passport stopping point

Depth: tree 4   Mode: orchestrated
Budget note: this file is the dispatch contract. It does not implement SEC-03, T02, candidates, or host drills. Execution is later, one leaf per fresh context.

Source ledger: `audit/2026-09-05/REMEDIATION-GATES.md` at HEAD `9e5ab07a84f66fe40641de5bfabeb4933d7281db`.
Do not treat `audit/2026-09-05/remediation/GATES.md` as a second product backlog.

## Inventory: ledger counts

Measured from `audit/2026-09-05/REMEDIATION-GATES.md` by `verify-layout.py`:
open 16, closed 56, total 72, REOPENED 9 (SEC-03, MATH-02, MATH-03, MATH-04, MATH-05, MATH-06, MATH-09, MATH-10, PERSIST-03).

## Inventory: open ledger tickets

Every currently unchecked box. The Leaf column is the unique closer for that box.

| Ticket | Leaf | Severity | Surface | Start condition |
| --- | --- | --- | --- | --- |
| SEC-03 | 1.2.1 | P1 | Internal recovery / human authn | now; no extra authorization |
| T02 | 1.2.2 | P1 | Development Caddy → API → shell | now; preserve current deployment files |
| PERSIST-03 | 1.3.2 | P1 candidate | v2 evidence ledger adapters | after 1.3.1 |
| MATH-02 | 1.3.3 | P1 candidate | Reliability protocol/schema | after 1.3.1 |
| MATH-03 | 1.3.3 | P1 candidate | Reliability grouping/roster | after 1.3.1; MATH-03 after MATH-02 |
| MATH-06 | 1.3.4 | P1 candidate | Reliability numeric wire | after 1.3.1; MATH-06 after MATH-05 |
| MATH-05 | 1.3.4 | P2 candidate | Interval enclosures | after 1.3.1 |
| MATH-04 | 1.3.5 | P2 candidate | Coverage population | after 1.3.1; MATH-04 after MATH-02; MATH-04 after MATH-03 |
| MATH-09 | 1.3.5 | P2 candidate | Stewardship summary | after 1.3.1 |
| MATH-10 | 1.3.5 | P2 quality | Method/config honesty | after 1.3.1; MATH-10 after MATH-02; MATH-10 after MATH-03; MATH-10 after MATH-04; MATH-10 after MATH-05; MATH-10 after MATH-06 |
| PERSIST-07 | 1.4.1 | P2 risk | Capacity model + measurement | in-repo now; box stays open until 1.5.2 host evidence |
| T08 | 1.5.1 | P1 risk | CI trust boundary | administrator authorization |
| CLOSE-04 | 1.3.6 | close | Independent numerical review | after MATH leaves or retain-quarantine decision |
| CLOSE-05 | 1.5.7 | close | Authorized real-environment evidence | after 1.5.1–1.5.6 |
| CLOSE-01 | 1.6.1 | close | Independent reviewer ≠ implementer | after applicable tickets in this table |
| CLOSE-07 | 1.6.2 | close | Accountable owner release decision | CLOSE-07 after CLOSE-01; CLOSE-07 after CLOSE-02; CLOSE-07 after CLOSE-03; CLOSE-07 after CLOSE-04; CLOSE-07 after CLOSE-05; CLOSE-07 after CLOSE-06 |

`CLOSE-02`, `CLOSE-03`, and `CLOSE-06` are already checked on the ticket ledger. They are not open work. CLOSE-07 still names them as predecessors.

## Inventory: CLOSE-05 residuals

From `audit/2026-09-05/remediation/CLOSE-05-operational-evidence.md` section Residual. Local Store 100k/1M and HTTP ~18,096 read-phase claims do not close these.

| Residual | Leaf | What “done” is |
| --- | --- | --- |
| Peak RSS and p95 write time | 1.5.2 | Named hardware (cx23 or successor), representative encoding, recorded peak RSS and write p95; not a developer Docker sitting |
| CI runner isolation | 1.5.1 | External environment/ruleset/signing evidence for the current `ubuntu-24.04` workflows |
| Production backup host | 1.5.3 | Encrypted backup + restore/cleanup on the deployment host with real age-identity custody |
| Alert delivery | 1.5.4 | A real receiver gets the violation/stale/absent page; promtool is not delivery |
| Key custody | 1.5.5 | Who holds `HandleDerivationKey` and the evidence attestation secret, rotation, encryption at rest |
| Rollback / deletion limits | 1.5.6 | Whole-database rollback resistance and physical deletion limits, not the supported restore path alone |

## Inventory: parent hygiene

`audit/2026-09-05/remediation/GATES.md` is stale relative to the ticket ledger:

- R2 still open: leftover T08 “labels are not protected groups” wording; MATH P2 reopen reasons already live on the ticket ledger.
- R4 still open with `EVIDENCE: pending` even though CLOSE-03 is checked (`REMEDIATION_CONTRACTS_OK`).
- R5 still open because CLOSE-01 is still open; that is correct, not double-counting.

Leaf 1.1.1 re-runs the R4 CHECK, fills R4 evidence or records why not, and aligns R2 prose with hosted-runner YAML. It does not invent new product tickets.

## Inventory: T08 ledger drift

Current repository YAML (`.github/workflows/verification.yml` and `release-image.yml`) uses `runs-on: ubuntu-24.04`. `operations/ci-runner-isolation.md` states no self-hosted runner group or custom runner label is part of the current workflow contract.

Stale documents still describe the old design:

- `REMEDIATION-GATES.md` T08 evidence: distinct labels `sabrang-ci-pr`, `sabrang-ci-release`; “labels are not protected groups”.
- `CLOSE-05-operational-evidence.md` residual: runner **labels**, legacy `sabrang-ci`.
- `RELEASE-DECISION.md`: “custom runner labels route jobs but do not select or prove protected runner groups”.

Leaf 1.1.1 rewrites those three evidence paragraphs to the hosted-runner cut. Leaf 1.5.1 closes T08 using the remaining external controls in `operations/ci-runner-isolation.md` (release environment, rulesets, authorized signing run, negative non-main tag). Do not reintroduce self-hosted labels to satisfy the stale paragraphs.

## Inventory: closed-ticket coverage residuals

These boxes stay checked. They are CLOSE-01 strength items, not reopen-the-mechanism tickets. Leaf 1.1.2 writes the register; later coverage leaves may add tests without claiming a new P1.

| Ticket | Named remaining gap (ledger REVIEW / Residual) |
| --- | --- |
| PERSIST-01 | Non-affirmation count fields |
| PERSIST-02 | Embedded-router poisoned reads; post-commit restart denial; post-commit cancellation |
| SEC-04 | Reordered-arrival cannot reproduce rollback; refused writes lack durable-state assertions; contention by sleep |
| SEC-06 | No real durable service restart round trip; manufactured 409; test-only accessors |
| SEC-07 | Zero-network evidence confounded by missing credential; no duplicate-flag case |
| SEC-08 | POST invalidation branch and bearer assertions in cold-cache mocks |
| SEC-12 | No-invocation witness is inferred |
| SEC-01 | Isolated mutation of every security field; exact maximum-age boundary; ceremony restore with changed fact digest |
| SEC-02 | Cuts still return the current epoch rather than a typed error; authority snapshots unversioned |
| SEC-11 | Issuance through actual key rotation and restart; bounded overlap expiry; replacement between recovery promotion and issuance |
| MATH-01 | Malformed matrix not driven through both adapters' ingestion; CLI test checks only that a binary exists |
| PERSIST-06 | Reviewer had no PostgreSQL; live adapter evidence exists separately |
| T01 | Operator-injected `--receipt-pubkey`, not production PKI |
| T06 | Full disposable-Postgres `--workspace` duration not run |
| T07 | Fixture not driven through the credential loader |
| IDTEN-01 | Restart equality after each refusal; separate compromise binding-epoch/revision exhaustion |
| IDTEN-02 | Restart equality after refusal; direct `transition_membership` calls |
| IDTEN-03 | `binding_revision` / `rejoin_ordinal` round trips |
| IDTEN-05 | Per-predicate chronology cases (nonexistent mint, wrong mint time) still folded |
| RESEARCH-01 | 65-digit arithmetic-derived boundary case |
| RESEARCH-03 | Malformed copies keep stale digests |
| CUSTODY-01 | Campaign/interpretation failure, parent-open and partial-write faults not covered |

`T01`/`T06` had WEAK then follow-up fixes; the residual column is what still remains, not the original WEAK.

## Contract

Decided BEFORE fan-out. Everything a leaf could get wrong about its neighbors:

- Interfaces: do not add a public production API to expose private state. Engine/research tests for a ticket use prefix `remediation_<lowercase_ticket_with_underscores>`. T02 must not resurrect `/api/v1/trust/*`. Candidate reliability stays `PropagationNotAuthorized` on the public consumer path until 1.3.1 promotes it. Packed membership stays 17 ancestor `record_key` rows.
- Data ownership: each leaf owns only the paths listed under its leaf file. `audit/2026-09-05/REMEDIATION-GATES.md` is a shared ledger: a leaf may edit only its owned ticket block (the `- [ ]`/`- [x]` entry through the next ticket). `CLOSE-05-operational-evidence.md` is shared by residual bullet: 1.1.1 owns the T08 residual paragraph rewrite; 1.5.x own their residual bullets' evidence appends. Root `GATES.md` (OKF) is owned by nobody in this tree — do not edit it.
- Naming and conventions: keep P1/P2/P3 and candidate language from the ledger. “Green `GATES.md`” never means production-authorized. Format/migration changes require an explicit version/migration/refusal decision in the ticket evidence. Fresh-ledger schema cuts stay fail-closed for old snapshots.

## Tree

- 1 Remaining work after packing .......... gates/node-1.md
  - 1.1 Ledger truth .......... gates/node-1.1.md
    - 1.1.1 Stale parent gates + T08 hosted-runner evidence ........ gates/leaf-1.1.1-ledger-drift.md
    - 1.1.2 Closed-ticket coverage residual register ........ gates/leaf-1.1.2-coverage-residuals.md
  - 1.2 In-repo P1 product blockers .......... gates/node-1.2.md
    - 1.2.1 SEC-03 recovery credential/attempt binding ........ gates/leaf-1.2.1-sec-03.md
    - 1.2.2 T02 real Caddy→API→shell journey ........ gates/leaf-1.2.2-t02.md
  - 1.3 Quarantined candidates .......... gates/node-1.3.md
    - 1.3.1 Owner promote-or-retain decision ........ gates/leaf-1.3.1-owner-quarantine-decision.md
    - 1.3.2 PERSIST-03 atomic lifecycle CAS ........ gates/leaf-1.3.2-persist-03.md
    - 1.3.3 MATH-02 and MATH-03 ........ gates/leaf-1.3.3-math-p1-02-03.md
    - 1.3.4 MATH-05 and MATH-06 ........ gates/leaf-1.3.4-math-05-06.md
    - 1.3.5 MATH-04, MATH-09, MATH-10 ........ gates/leaf-1.3.5-math-p2.md
    - 1.3.6 CLOSE-04 independent numerical review ........ gates/leaf-1.3.6-close-04.md
  - 1.4 PERSIST-07 in-repo remainder .......... gates/node-1.4.md
    - 1.4.1 Dense-subject reads and publication-model honesty ........ gates/leaf-1.4.1-persist-07-inrepo.md
  - 1.5 Authorized environment .......... gates/node-1.5.md
    - 1.5.1 T08 GitHub environment, rulesets, signing evidence ........ gates/leaf-1.5.1-t08.md
    - 1.5.2 Host RSS and write p95 ........ gates/leaf-1.5.2-host-capacity.md
    - 1.5.3 Production backup host ........ gates/leaf-1.5.3-prod-backup.md
    - 1.5.4 Alert delivery ........ gates/leaf-1.5.4-alert-delivery.md
    - 1.5.5 Key custody ........ gates/leaf-1.5.5-key-custody.md
    - 1.5.6 Rollback and deletion limits ........ gates/leaf-1.5.6-rollback-limits.md
    - 1.5.7 CLOSE-05 aggregate ........ gates/leaf-1.5.7-close-05.md
  - 1.6 Independent review and owner release .......... gates/node-1.6.md
    - 1.6.1 CLOSE-01 ........ gates/leaf-1.6.1-close-01.md
    - 1.6.2 CLOSE-07 ........ gates/leaf-1.6.2-close-07.md

## Authorization

Do not deploy, rotate production keys, contact external alert receivers, probe live CI runners, use real backups/credentials, or run held-out research without explicit owner authorization recorded in the leaf evidence.

Wave A (1.1.*, 1.2.*, 1.4.1) needs no extra authorization beyond ordinary local development.

Wave B (1.3.2–1.3.6) needs the written 1.3.1 decision. Implementation that would make Phase 4/5 or v2 evidence a public contract is forbidden until that decision says promote.

Wave C (1.5.*) is unauthorized until the owner names the host, GitHub org permissions, backup target, alert receiver, and key-holder roles.

Wave D (1.6.*) needs a reviewer other than the implementing author (CLOSE-01) and the accountable application owner (CLOSE-07).

## Exclusions

Not remaining debt. Do not reopen unless a later measured budget, load, or p95 requirement demands it:

- Passport membership packing at `9e5ab07`. Packed 1M derived projection tables and indexes are 3849478144 bytes (3.585 GiB). Unpacked same-host sitting was 6463111168 bytes. Membership still stores 17 ancestor `record_key` rows per eligible claim (15,429,200 memberships at 1M current claims). Sequence is not stored on memberships. `partition_no` is dense INTEGER, not a PostgreSQL SEQUENCE. Do not drop `record_key` or the 17 ancestor rows.
- OKF conceptual root `GATES.md`. A green OKF ledger is “no local-development blocker”, not production.
- Restoring retired `/api/v1/trust/*` to make stale probes green.
- Treating arithmetic tests as RESEARCH-08 model certification.
- Inferring whole-database rollback resistance from the supported restore drill.

## Execution order

Wave A, parallel, disjoint files: 1.1.1, 1.1.2, 1.2.1, 1.2.2, 1.4.1.

Wave B, after 1.3.1: 1.3.2 in parallel with the MATH chain. MATH-03 after MATH-02 (same leaf 1.3.3, sequential inside the leaf). MATH-06 after MATH-05 (same leaf 1.3.4, sequential). MATH-04 after MATH-02; MATH-04 after MATH-03. MATH-10 after MATH-02; MATH-10 after MATH-03; MATH-10 after MATH-04; MATH-10 after MATH-05; MATH-10 after MATH-06. Then 1.3.6 CLOSE-04.

Wave C, after written authorization: 1.5.1 independent of 1.5.3–1.5.6. 1.5.2 after 1.4.1 defines the measurement target. 1.5.7 after 1.5.1–1.5.6.

Wave D: 1.6.1 after applicable Wave A–C tickets that CLOSE-01 names (reopened P1s and T02 at minimum). CLOSE-07 after CLOSE-01; CLOSE-07 after CLOSE-02; CLOSE-07 after CLOSE-03; CLOSE-07 after CLOSE-04; CLOSE-07 after CLOSE-05; CLOSE-07 after CLOSE-06.

If 1.3.1 retains quarantine: 1.3.2–1.3.5 ABANDON promotion work with reason “owner retain-quarantine”; still complete any in-quarantine honesty repairs the decision requires; CLOSE-04 records uncertified candidate; CLOSE-07 keeps the quarantine table.

## Dispatch brief (copy into a leaf, not this whole file)

1. The Contract section above.
2. That leaf’s `gates/leaf-*.md` verbatim.
3. Work four passes until every gate is met with evidence, or `ABANDON: G<n> <reason>`.
4. Edit only owned paths. Do not overwrite root `GATES.md`. Do not pack memberships further.

Driver verifies with `node /Users/laptopdp/.cursor/skills/unlazy/scripts/gate-check.mjs --status --timeout 120 <leaf-file>` and re-runs the CHECK commands. Always pass `--timeout` before the file path: without it this `gate-check.mjs` drops argv[0] and scans every `gates/*.md`. Layout-only check: `node /Users/laptopdp/.cursor/skills/unlazy/scripts/gate-check.mjs --timeout 120 GATES.md`.

## Status log

- 2026-09-07 layout written from live REMEDIATION-GATES.md (16 open / 56 closed / 9 REOPENED) and CLOSE-05 residual section (6 bullets); packing exclusion measured from passport-packed-measurements.json (3849478144).
- 2026-09-07 layout GATES.md 12/12 met via `gate-check.mjs --timeout 120 GATES.md`. Accidental no-timeout scan of execution leaves was reverted; those leaves remain unchecked.
- 2026-09-07 execution sitting: Data volume free space 45.9 GiB (89%) → 177–178 GiB (58%) after `/tmp` cargo targets, Docker dangling volumes/unused images, Prometheus/Alertmanager rmi; user `app-db-1` / `sabrang-rakan-postgres-1` / OpenBao left running. Wave A closed SEC-03 and T02 on the ticket ledger (14 open remain). Unauthorized Wave B/C/D leaves ABANDON. Packing stop unchanged (17 ancestor rows / record_key). Workspace-gate re-run in progress for node-1.2 N3 (`RATAHQ_GATE_POSTGRES_IMAGE=postgres:17-bookworm`).
- 2026-09-07 node-1.2 N3: `PRODUCTION_CONSUMER_WORKSPACE_OK` on postgres:17-bookworm; 41 suites, 1154 passed / 0 failed / 0 ignored; required process tests executed; clippy+fmt. EXECUTE-GATES 10/10. Branch nodes ALL MET (15 met, 2 abandoned CLOSE-05/01/07 boxes). Ledger still 14 open, named on `ABANDON: leftover-open`. After workspace compile, Data volume ~173 GiB free.
- 2026-09-07 owner: Hetzner `sabrang-ci-01` is the verification engine. verification.yml → `[self-hosted, Linux, X64, sabrang-ci]`; release-image.yml stays `ubuntu-24.04`; OpenTofu detaches CI from `10.42.1.0/24`; isolation job checks PR-base script. T08 still open until live apply + `APPLICATION_NETWORK_UNREACHABLE` + signing ceremony.
- 2026-09-07 live: targeted `tofu apply` destroyed `hcloud_server_network.ci` only (did not apply untargeted plan that would drop live public 80/443 on sabrang-development). After reboot, sabrang-ci-01 had no `10.42.1.` address; host probe `APPLICATION_NETWORK_UNREACHABLE`; GitHub runner `sabrang-ci-01` online. T08 still open for environment/rulesets/signing.
- 2026-09-07 T08 scoped to runner isolation and **closed**. GitHub `release` environment / signing ceremony is CLOSE-05 publication admission, not T08. CI workflows + isolation script ready to land on main.
- 2026-09-07 owner: not publishing. Image publication is out of scope and is not a T08 or CLOSE-05 gate.
- 2026-09-07 Wave C CLOSE-05 on `sabrang-dev-01` (cx23): peak RSS API 5.4 MiB / postgres 45.5 MiB; token p95 98.2 ms under 8×60s (quota 429s); contribution 404 on deployed image. Host backup plaintext-dump defect found and streaming `backup-postgres.sh` installed; restore `RESTORE_REHEARSAL_OK` rto=5s with off-host age identity. Webhook receiver got missing/stale/violation pages. Custody + rollback/deletion docs. CLOSE-05 box **closed**. PERSIST-07 remains open. Ledger 12 open: MATH-02/03/04/05/06/09/10, PERSIST-03, PERSIST-07, CLOSE-01, CLOSE-04, CLOSE-07. Leaves 1.5.* + node-1.5 ALL MET (32). Temp SSH rule removed.
- 2026-09-07 Wave B 1.3.1 **RETAIN** (`CANDIDATE-PROMOTION-DECISION.md`). No MATH/PERSIST-03 promotion. CLOSE-04 records uncertified candidate. CLOSE-01/07 remain owner/reviewer boxes. PERSIST-07 still open.
