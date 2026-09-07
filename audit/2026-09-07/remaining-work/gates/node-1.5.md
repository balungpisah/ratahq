# Gates: 1.5 Authorized environment (integration)

Scope: children 1.5.1–1.5.7 merged; CLOSE-05 residuals have authorized evidence or ABANDON with reason

- [x] N1: every child leaf's gates file is fully checked
  CHECK: /Users/laptopdp/.local/share/fnm/node-versions/v24.16.0/installation/bin/node /Users/laptopdp/.cursor/skills/unlazy/scripts/gate-check.mjs --status --timeout 120 gates/leaf-1.5.1-t08.md gates/leaf-1.5.2-host-capacity.md gates/leaf-1.5.3-prod-backup.md gates/leaf-1.5.4-alert-delivery.md gates/leaf-1.5.5-key-custody.md gates/leaf-1.5.6-rollback-limits.md gates/leaf-1.5.7-close-05.md
  EXPECT: ALL MET
  EVIDENCE: ALL MET after 2026-09-07 host sitting

- [x] N2: CLOSE-05 ticket box is checked
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); print('CLOSE05_CLOSED' if '- [x] CLOSE-05:' in t else 'CLOSE05_OPEN')"
  EXPECT: CLOSE05_CLOSED
  EVIDENCE: CLOSE05_CLOSED

- [x] N3: no fabricated receipts; evidence files are not developer-host substitutes labeled as cx23
  EVIDENCE: host-capacity.json, host-restore-rehearsal.json, alert-delivery.json measured on sabrang-dev-01 / off-host restore of that host's ciphertext; M1 Pro / packing profile not labeled as cx23
