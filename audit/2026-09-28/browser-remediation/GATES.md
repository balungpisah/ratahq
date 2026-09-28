# Integrated acceptance gates

- [x] integration-1: All leaf contracts integrated and evidence independently verified
  EVIDENCE: All leaf gates closed. frontend-review.md and backend-final-review.md record independent reviews; final late generation/replay review is clear.

- [x] integration-2: B01–B20 audited regressions exercised on isolated real backend
  EVIDENCE: regression-results.json maps B01–B20 to live/mock evidence; verify-evidence.py reports 20/20. Final fresh registration/claim/lifecycle/projection journey logs pass.

- [x] integration-3: History and applicant proof journeys persist across restart and reject invalid scope/replay
  EVIDENCE: evidence/status-proof-live.json; history-cursor-restart.json; backup-restore-api.json; final-upgrade.json; history-after-replay-prune.json; legacy-receipt-replay.json.

- [x] integration-4: Repository required formatting, lint, tests and contract checks pass
  EVIDENCE: evidence/rust-checks.json; static-checks.json; contracts-checks.json; process-checks.json; service-integration-final.log. Current rebuilt images pass real Caddy edge journey.

- [x] integration-5: Responsive accessibility and supported browser checks recorded
  EVIDENCE: evidence/responsive-layout.json; layout-failures.json (empty); axe-*.json; operator-manual-contrast.json; keyboard-console.json; cross-browser.json. Native screen-reader/native zoom remain explicitly unverified.

- [x] integration-6: Deployment/rollback/retention/history coverage documented and final evidence measured
  EVIDENCE: ROLLOUT.md covers additive migrations, exact grants, retention, coverage and rollback. REPORT.md and evidence/final-verification.json identify checks and tested artifacts.
