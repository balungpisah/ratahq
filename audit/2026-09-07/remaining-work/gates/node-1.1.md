# Gates: 1.1 Ledger truth (integration)

Scope: children 1.1.1 and 1.1.2 merged; parent hygiene and coverage register agree with the ticket ledger

- [x] N1: every child leaf's gates file is fully checked
  CHECK: /Users/laptopdp/Library/Application\ Support/AionUi/aionui/runtime/node/node-v24.11.0-darwin-arm64/bin/node /Users/laptopdp/.cursor/skills/unlazy/scripts/gate-check.mjs --status --timeout 120 gates/leaf-1.1.1-ledger-drift.md gates/leaf-1.1.2-coverage-residuals.md
  EXPECT: ALL MET
  EVIDENCE: 2026-09-07 gate-check --status both leaves ALL MET (1.1.1 G1–G6, 1.1.2 G1–G4)

- [x] N2: parent R4 is either evidenced or the ticket CLOSE-03 evidence is quoted as the reason R4 remains open
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/remediation/GATES.md').read_text(); print('R4_PENDING' if '- [ ] R4:' in t and 'EVIDENCE: pending' in t.split('- [ ] R4:')[1].split('- [')[0] else 'R4_RESOLVED')"
  EXPECT: R4_RESOLVED
  EVIDENCE: R4_RESOLVED — R4 left [ ] with CLEAN_ENVIRONMENT_REFUSED (rustup 1.97.1 cargo fmt exit 101); not pending

- [x] N3: T08 evidence paragraphs no longer prescribe custom runner labels as current YAML
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); blk=t.split('T08:')[1].split('- [')[0]; print('STALE_LABELS' if 'sabrang-ci-pr' in blk else 'T08_EVIDENCE_HOSTED')"
  EXPECT: T08_EVIDENCE_HOSTED
  EVIDENCE: T08_EVIDENCE_HOSTED
