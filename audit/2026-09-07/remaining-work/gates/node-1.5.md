# Gates: 1.5 Authorized environment (integration)

Scope: children 1.5.1–1.5.7 merged; CLOSE-05 residuals have authorized evidence or ABANDON with reason

- [x] N1: every child leaf's gates file is fully checked
  CHECK: /Users/laptopdp/Library/Application\ Support/AionUi/aionui/runtime/node/node-v24.11.0-darwin-arm64/bin/node /Users/laptopdp/.cursor/skills/unlazy/scripts/gate-check.mjs --status --timeout 120 gates/leaf-1.5.1-t08.md gates/leaf-1.5.2-host-capacity.md gates/leaf-1.5.3-prod-backup.md gates/leaf-1.5.4-alert-delivery.md gates/leaf-1.5.5-key-custody.md gates/leaf-1.5.6-rollback-limits.md gates/leaf-1.5.7-close-05.md
  EXPECT: ALL MET
  EVIDENCE: 2026-09-07 all 1.5.* G* gates ABANDON (host/GitHub/alert/key authorization not granted)

- [ ] N2: CLOSE-05 ticket box is checked
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); print('CLOSE05_CLOSED' if '- [x] CLOSE-05:' in t else 'CLOSE05_OPEN')"
  EXPECT: CLOSE05_CLOSED
  EVIDENCE: CLOSE05_OPEN — Wave C unauthorized; box correctly left [ ]

- [x] N3: no fabricated receipts; evidence files are not developer-host substitutes labeled as cx23
  EVIDENCE: no CLOSE-05 residual bullets were filled with M1 Pro / packing-profile numbers labeled as cx23; T08 evidence rewritten to ubuntu-24.04 hosted-runner cut and left open

ABANDON: N2 administrator authorization not granted this sitting; CLOSE-05 remains open; leftovers T08 CLOSE-05 named
