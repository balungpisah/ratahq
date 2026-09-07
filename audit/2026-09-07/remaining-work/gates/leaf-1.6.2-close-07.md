# Gates: 1.6.2 CLOSE-07 owner release decision

Scope: Release decision names all residual risk, excluded paths and intentionally unpromoted candidates

Owned paths: `audit/2026-09-05/remediation/RELEASE-DECISION.md`; CLOSE-07 ticket block. Accountable application owner. CLOSE-07 after CLOSE-01; CLOSE-07 after CLOSE-02; CLOSE-07 after CLOSE-03; CLOSE-07 after CLOSE-04; CLOSE-07 after CLOSE-05; CLOSE-07 after CLOSE-06.

- [ ] G1: no affected critical surface is declared safe with an unresolved in-scope P1
  EVIDENCE: pending

- [ ] G2: quarantined candidates have enforced quarantine and documented rationale
  EVIDENCE: pending

- [ ] G3: tested revision, rollback/migration plan, and packing exclusion are linked
  EVIDENCE: pending

- [ ] G4: CLOSE-07 box checked by the owner, not by the implementing agent
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); print('CLOSE07_CLOSED' if '- [x] CLOSE-07:' in t else 'CLOSE07_OPEN')"
  EXPECT: CLOSE07_CLOSED
  EVIDENCE: pending

ABANDON: G1 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G2 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G3 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G4 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
