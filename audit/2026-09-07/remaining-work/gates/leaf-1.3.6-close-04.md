# Gates: 1.3.6 CLOSE-04 independent numerical review

Scope: Mathematical guarantees have independent oracle/property evidence over the admitted domain

Owned paths: `audit/2026-09-05/remediation/CLOSE-04-mathematical-evidence.md`; CLOSE-04 ledger block. Reviewer ≠ MATH implementer. Arithmetic tests cannot certify RESEARCH-08 model validity.

- [x] G1: independent reviewer inspects MATH-02/03/04/05/06/09/10 decisive assertions (or records retain-quarantine uncertified)
  EVIDENCE: 2026-09-07 retain-quarantine uncertified. `CANDIDATE-PROMOTION-DECISION.md` retains Phase 4/5 and stewardship. This implementing agent is not an independent numerical reviewer. CLOSE-04-mathematical-evidence.md records the candidates as uncertified. Ledger CLOSE-04 stays [ ].

- [ ] G2: enclosure/encodability guards are not masked by unrelated refusals
  EVIDENCE: pending

- [ ] G3: CLOSE-04 box checked only if acceptance in REMEDIATION-GATES.md is met, not because regressions exist
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); print('CLOSE04_CLOSED' if '- [x] CLOSE-04:' in t else 'CLOSE04_OPEN')"
  EXPECT: CLOSE04_CLOSED
  EVIDENCE: pending

- [x] G4: statistical calibration/independence/sample selection are explicitly not claimed
  EVIDENCE: CLOSE-04-mathematical-evidence.md section "Not established by this gate" still refuses calibration/independence/sample-selection validity. RESEARCH-08-DECISION.md remains retain-quarantine, not certification. 1.3.1 decision repeats that.

ABANDON: G2 owner retain-quarantine 2026-09-07; MATH-05/06 enclosure/encodability remain uncertified (no independent numerical review this sitting)
ABANDON: G3 owner retain-quarantine 2026-09-07; CLOSE-04 acceptance is not met; box stays [ ]
