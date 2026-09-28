# Browser remediation implementation report

Implemented the five-surface redesign, durable business history, and original-file applicant status tracking. The original audit is `../browser-sweep/REPORT.md`. `regression-results.json` maps each B01–B20 finding to its observation and evidence.

## Delivered behavior

- Landing, Join, Console, Workbench and Operator share a responsive dark teal design, clear navigation, local feedback, accessible regions and complete result views.
- Console offers six guided claim templates, seven lifecycle actions, complete paginated Passport results, JSON copy/download and scoped history with authorized details.
- Mutation identity is reserved before signing. Duplicate clicks cannot race; uncertain writes preserve immutable input and the original key, and reconcile against the exact committed history event. Lock invalidates late callbacks and clears credential state. Invalid credentials lock automatically.
- Join freezes filed applications, keeps re-download safe, and checks pending/approved/refused/expired status with the original credential file. Pending refresh recovers from transient failures. Rate-limit responses carry actionable Retry-After information.
- Operator reads the authoritative client inventory, refreshes registration queues while preserving drafts and focus, checks typed registration records, and separates committed history from diagnostics.
- History, operation receipts, registrations and business state commit atomically. History is scoped by authenticated authority, records affected workload and acting client separately, and excludes claim/evidence payloads, seeds and proofs. Authenticated cursors bind scope, filters and snapshot revision and survive restarts.
- Default history/archive retention is 365 days, configurable with `RATAHQ_HISTORY_RETENTION_SECONDS`. Logical expiry applies before bounded physical cleanup. A durable high-water fence prevents cursor positions being reused after complete retention purge.
- Dedicated 120-second status challenges are persisted, key-bound, single-use and cryptographically separated from workload authentication. Challenge issuance does not disclose whether an application exists.
- Additive migrations 0002/0003, exact runtime grants, typed clients, BFF routes, schemas and edge allowlists are included. Startup reconstructs only recoverable older business actions and labels their provenance/coverage honestly.

## Executed browser and durability checks

All business mutations used disposable local PostgreSQL/API/BFF fixtures and synthetic credentials.

| Check | Evidence |
|---|---|
| B01–B20 observations | `regression-results.json`; `verify-evidence.py` reports 20/20 |
| Six templates and seven lifecycle actions | `evidence/B14-six-guided-templates.json`, `seven-lifecycle-live.json` |
| Lost response, double activation, late verification and revoked credential | `evidence/B02-duplicate-submit.json`, `B03-lock-generation.json`, `B09-revoked-client-lock.json`, `unknown-reconciled-exact-key.json` |
| Full projection and >50 history records, exact replay, semantic conflict, scope/filter/tamper rejection | `evidence/B01-complete-paginated-projection.json`, `history-pagination-scope-replay.json` |
| Pre-upgrade receipt replays its exact result/ID without another history event | `evidence/legacy-receipt-replay.json` |
| Receipt pruning permits a new semantic generation without overwriting history; conflicts leave API healthy | `evidence/history-after-replay-prune.json` |
| Cursor continuity across elapsed time and restart | `evidence/history-cursor-restart.json` |
| Status domain/key/time validation, concurrent replay and restart | `evidence/status-proof-live.json` |
| Timestamp-only registration retry, refusal and effective expiry | `evidence/registration-retry-refused-expired.json` |
| Atomic rollback after injected history INSERT failure | `evidence/history-atomic-rollback.json` |
| Expired history is hidden while its row still physically exists | `evidence/history-effective-retention.json` |
| Pre-upgrade simulation recovers 73 surviving operations | `evidence/upgrade-simulation.json` |
| Latest migrations/grants and affected-client history; original-file status after workload disablement | `evidence/final-upgrade.json`, `bff-status-problem-code.json` |
| Database backup restored, API started, original-file status/history served | `evidence/backup-restore-api.json` |
| All five surfaces at 320/390/768/1366/1920 and 200% CSS enlargement | `evidence/responsive-layout.json`, `css-zoom-*.json`, `layout-failures.json` |
| Chromium, Firefox and WebKit: 15 page loads plus 3 authenticated console journeys | `evidence/cross-browser.json` |
| Keyboard Tab/Enter unlock, history and Lock | `evidence/keyboard-console.json` |
| Axe scans, including authenticated history; gradient/clipped text contrast measured separately | `evidence/axe-*.json`, `operator-manual-contrast.json` |
| Independent frontend review and additional queue outage regression | `frontend-review.md`, `evidence/frontend-regressions.json` |

No automated axe violations were found. Operator gradient/clipped-text checks needed manual calculation; measured text contrast is at least 5.15:1 against the evaluated surfaces. CSS enlargement is a reflow test, not a claim that native browser zoom or a screen reader was exercised. Native screen-reader validation remains a manual release check.

## Native verification

Workspace formatting, strict all-target/all-feature clippy, all-target compilation and all 963 workspace library tests pass. The complete shell test suite and all 64 service journey/restart integration tests also pass. PostgreSQL/process, contracts, packaging and real Caddy edge outcomes are recorded in the final verification manifest with their logs.

## Release boundaries

This is repository implementation and local validation, not deployment or external production admission. Follow `ROLLOUT.md`: back up and restore-test, migrate and grant, deploy compatible API writer, then shell/edge. A UI rollback can retain the writer; reverting to a backend that omits history writes creates an audit gap. Pruned pre-upgrade actions cannot be reconstructed.

Final native check outcomes and exact artifact hashes are recorded in `evidence/final-verification.json`.
