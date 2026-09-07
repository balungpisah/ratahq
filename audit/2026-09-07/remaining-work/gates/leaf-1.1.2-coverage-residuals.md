# Gates: 1.1.2 Closed-ticket coverage residual register

Scope: One register listing all 22 closed tickets with named REVIEW gaps; no silent mechanism reopens

Owned paths: `audit/2026-09-07/remaining-work/COVERAGE-RESIDUALS.md` (create). Do not flip closed REMEDIATION-GATES boxes.

- [x] G1: register file exists and names all 22 coverage-residual tickets
  CHECK: python3 -c "from pathlib import Path; need=['PERSIST-01','PERSIST-02','SEC-04','SEC-06','SEC-07','SEC-08','SEC-12','SEC-01','SEC-02','SEC-11','MATH-01','PERSIST-06','T01','T06','T07','IDTEN-01','IDTEN-02','IDTEN-03','IDTEN-05','RESEARCH-01','RESEARCH-03','CUSTODY-01']; t=Path('COVERAGE-RESIDUALS.md').read_text(); missing=[i for i in need if i not in t]; print('REGISTER_22' if not missing else 'INCOMPLETE')"
  EXPECT: REGISTER_22
  EVIDENCE: REGISTER_22 — COVERAGE-RESIDUALS.md names all 22 tickets

- [x] G2: each row cites the ledger gap in one sentence and a file/test to add if coverage is later strengthened
  EVIDENCE: COVERAGE-RESIDUALS.md table (22 tickets) has Named remaining gap + Later coverage if strengthened

- [x] G3: none of the 22 closed tickets were unchecked
  CHECK: python3 -c "from pathlib import Path; need=['PERSIST-01','PERSIST-02','SEC-04','SEC-06','SEC-07','SEC-08','SEC-12','SEC-01','SEC-02','SEC-11','MATH-01','PERSIST-06','T01','T06','T07','IDTEN-01','IDTEN-02','IDTEN-03','IDTEN-05','RESEARCH-01','RESEARCH-03','CUSTODY-01']; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); reopened=[i for i in need if f'- [ ] {i}:' in t]; print('STILL_CLOSED' if not reopened else 'ACCIDENTAL_REOPEN')"
  EXPECT: STILL_CLOSED
  EVIDENCE: STILL_CLOSED

- [x] G4: register states these are CLOSE-01 strength items, not new P1 findings
  CHECK: python3 -c "from pathlib import Path; t=Path('COVERAGE-RESIDUALS.md').read_text(); print('REGISTER_FRAMED' if 'CLOSE-01 strength' in t and 'not new P1' in t else 'REGISTER_UNFRAMED')"
  EXPECT: REGISTER_FRAMED
  EVIDENCE: REGISTER_FRAMED
