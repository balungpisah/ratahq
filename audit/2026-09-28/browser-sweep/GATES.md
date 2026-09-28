# Gates: RataHQ GhostChrome browser sweep

Scope: Audit every shipped browser surface and its user workflows using GhostChrome, with reproducible functionality and usability findings. Audit only; no product fixes.

- [x] G1: Inventory all routes, controls, roles, and test environment.
  EVIDENCE: Five routes and 144 controls inventoried in evidence/control-inventory.json; environment.json and manifest.json identify isolated shells, database, revision, and binaries.
- [x] G2: Exercise landing navigation and workbench claim, lifecycle, dispute, and Passport workflows, including failures.
  EVIDENCE: evidence/workbench-examples.json, all-lifecycle-transitions.json, correction-default-result.json, workbench-idempotency.json; pagination-verified.json verifies 8 pages / 15 unique signals; negative-input evidence retained.
- [x] G3: Exercise registration and consumer unlock, signing, read/write, lock, and recovery flows.
  EVIDENCE: evidence/fullflow-claim.json, fullflow-projection.json, fullflow-lifecycle.json verify the real registration-to-consumer journey; pending-credential.json, refusal-recorded.json, invalid-file, lock-race and network evidence cover failures.
- [x] G4: Exercise operator authentication, dashboard, approvals, onboarding, lifecycle, disputes, roster, filters, and session controls.
  EVIDENCE: evidence/rotate-confirmed.json, disable-confirmed.json, rotate-lookup-confirmed.json, approvals-all.json, activity-filter-*.json, operator-session-expired.json; operator-run.log records remaining form and confirmation checks. SSO unconfigured and disclosed in report limits.
- [x] G5: Inspect desktop/mobile layout, keyboard navigation, accessible names, feedback, errors, and network/browser failures on all surfaces.
  EVIDENCE: evidence/responsive-layout.json covers four widths on each surface; axe-*.json covers all five; keyboard-*.json, skip-*.json, operator-feed-keyboard.json and viewport PNGs cover visual/keyboard review.
- [x] G6: Reproduce findings, distinguish confirmed defects from observations/blocked coverage, and deliver a prioritized evidence-linked report.
  EVIDENCE: REPORT.md and findings.json contain 20 evidence-linked findings, prioritized 3 P1 / 15 P2 / 2 P3, including one explicitly labeled usability gap; report names testing limits and distinguishes expected refusals.
