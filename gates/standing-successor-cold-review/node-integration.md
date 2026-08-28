# Standing successor cold-review integration gates

- [x] I1: Prior-art, code and protocol audits are complete and their strongest findings are preserved without severity downgrades.
  EVIDENCE: Three isolated paper reads and three fresh exact-commit audits complete. Consolidation retains the strongest overlapping severities as 6 Blockers, 6 Majors, 1 Minor and 4 Notes.

- [x] I2: One exact cold-review report records target commit, verdict, finding counts, evidence and execution disposition.
  EVIDENCE: The 195-line report names full target/freeze commits, canonical counts and unresolved IDs, exact evidence/repairs and verdict `Not ready for held-out execution`; SHA-256 is `eec08c1089037060b8b140e3aecdea6085271a9c95ce771e9bc88f6cf5545bf7`.

- [x] I3: Every finding has an explicit accepted, repaired, bounded or rejected-with-proof disposition; Blockers and Majors cannot remain unresolved if execution is permitted.
  EVIDENCE: The reconciliation contains one ordered row per finding. All 12 Blocker/Major findings are accepted-open, the Minor is accepted for successor repair, all Notes are retained, and execution is explicitly refused.

- [ ] I4: A verifier binds the report bytes, target commit, verdict, counts and ordered finding identities.
  EVIDENCE: pending

- [ ] I5: Focused and historical regressions pass after reconciliation, with no successor result artifact and no preregistered held-out execution.
  EVIDENCE: pending

- [ ] I6: The exact review evidence and final execution authority are committed from a clean tree.
  EVIDENCE: pending
