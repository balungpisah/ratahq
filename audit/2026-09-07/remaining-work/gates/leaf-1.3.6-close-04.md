# Gates: 1.3.6 CLOSE-04 independent numerical review

Scope: Mathematical guarantees have independent oracle/property evidence over the admitted domain

Owned paths: `audit/2026-09-05/remediation/CLOSE-04-mathematical-evidence.md`; CLOSE-04 ledger block. Reviewer ≠ MATH implementer. Arithmetic tests cannot certify RESEARCH-08 model validity.

- [ ] G1: independent reviewer inspects MATH-02/03/04/05/06/09/10 decisive assertions (or records retain-quarantine uncertified)
  EVIDENCE: pending

- [ ] G2: enclosure/encodability guards are not masked by unrelated refusals
  EVIDENCE: pending

- [ ] G3: CLOSE-04 box checked only if acceptance in REMEDIATION-GATES.md is met, not because regressions exist
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); print('CLOSE04_CLOSED' if '- [x] CLOSE-04:' in t else 'CLOSE04_OPEN')"
  EXPECT: CLOSE04_CLOSED
  EVIDENCE: pending

- [ ] G4: statistical calibration/independence/sample selection are explicitly not claimed
  EVIDENCE: pending

ABANDON: G1 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G2 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G3 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G4 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
