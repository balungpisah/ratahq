# Gates: 1.3 Quarantined candidates (integration)

Scope: children 1.3.1–1.3.6 merged; either retain-quarantine is documented or promoted surfaces satisfy their tickets

- [x] N1: every child leaf's gates file is fully checked
  CHECK: /Users/laptopdp/Library/Application\ Support/AionUi/aionui/runtime/node/node-v24.11.0-darwin-arm64/bin/node /Users/laptopdp/.cursor/skills/unlazy/scripts/gate-check.mjs --status --timeout 120 gates/leaf-1.3.1-owner-quarantine-decision.md gates/leaf-1.3.2-persist-03.md gates/leaf-1.3.3-math-p1-02-03.md gates/leaf-1.3.4-math-05-06.md gates/leaf-1.3.5-math-p2.md gates/leaf-1.3.6-close-04.md
  EXPECT: ALL MET
  EVIDENCE: 2026-09-07 1.3.1 G1–G5 MET (RETAIN). 1.3.2 G5 honesty MET; G1–G4/G6 ABANDON retain-quarantine. 1.3.3–1.3.5 all G* ABANDON retain-quarantine. 1.3.6 G1/G4 MET (uncertified + no calibration claim); G2/G3 ABANDON. gate-check treats ABANDON as honest exit.

- [x] N2: public consumer path still contains PropagationNotAuthorized, or 1.3.1 evidence quotes a promote decision
  CHECK: rg -n 'PropagationNotAuthorized' ../../../engine/ratahq-service/src/consumer.rs
  EXPECT: PropagationNotAuthorized
  EVIDENCE: engine/ratahq-service/src/consumer.rs:658 and :1268 PropagationNotAuthorized (no promote)

- [x] N3: no public HTTP was added for DurableEvidenceLedger
  CHECK: python3 -c "from pathlib import Path; t=Path('../../../engine/ratahq-api/src/consumer.rs').read_text(); print('LEAK' if 'DurableEvidenceLedger' in t else 'NO_PUBLIC_V2_EVIDENCE_HTTP')"
  EXPECT: NO_PUBLIC_V2_EVIDENCE_HTTP
  EVIDENCE: NO_PUBLIC_V2_EVIDENCE_HTTP
