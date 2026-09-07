# Gates: 1.2 In-repo P1 product blockers (integration)

Scope: children 1.2.1 SEC-03 and 1.2.2 T02 merged; recovery and edge journey both hold

- [x] N1: every child leaf's gates file is fully checked
  CHECK: /Users/laptopdp/.local/share/fnm/node-versions/v24.16.0/installation/bin/node /Users/laptopdp/.cursor/skills/unlazy/scripts/gate-check.mjs --status --timeout 120 gates/leaf-1.2.1-sec-03.md gates/leaf-1.2.2-t02.md
  EXPECT: ALL MET
  EVIDENCE: 2026-09-07 gate-check --status leaf-1.2.1 and leaf-1.2.2 ALL MET (14 gates)

- [x] N2: SEC-03 and T02 ticket boxes are checked on the ledger
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); print('SEC03', '- [x] SEC-03:' in t); print('T02', '- [x] T02:' in t); print('P1_BLOCKERS_CLOSED' if '- [x] SEC-03:' in t and '- [x] T02:' in t else 'OPEN')"
  EXPECT: P1_BLOCKERS_CLOSED
  EVIDENCE: P1_BLOCKERS_CLOSED — ledger `- [x] SEC-03:` and `- [x] T02:`

- [x] N3: workspace gate still passes after both repairs
  CHECK: RATAHQ_GATE_POSTGRES_IMAGE=postgres:17-bookworm bash ../../../scripts/production-consumer/workspace-gate.sh && printf '\nREMEDIATION_WORKSPACE_OK\n'
  EXPECT: REMEDIATION_WORKSPACE_OK
  EVIDENCE: 2026-09-07 `PRODUCTION_CONSUMER_WORKSPACE_OK` then `REMEDIATION_WORKSPACE_OK`; postgres:17-bookworm; 41 suites, 1154 passed, 0 failed, 0 ignored; required process tests executed; clippy+fmt after tests. Log: `audit/2026-09-07/remaining-work/workspace-gate-2026-09-07.log`
