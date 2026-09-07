# Gates: 1.5.6 Rollback and deletion limits

Scope: Whole-database rollback resistance and physical deletion limits; supported restore path is not sufficient

Owned paths: CLOSE-05 residual "Rollback / deletion limits"; PERSIST-09 already says no whole-database rollback is inferred. Requires authorization.

- [x] G1: threat model says whether whole-database rollback is in or out of scope
  EVIDENCE: operations/rollback-and-deletion-limits.md — out of scope

- [x] G2: if in scope: external anchor or equivalent evidence exists; if out of scope: CLOSE-07 and PERSIST-09 text agree
  CHECK: python3 -c "from pathlib import Path; p=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); r=Path('../../2026-09-05/remediation/RELEASE-DECISION.md').read_text(); d=Path('../../../operations/rollback-and-deletion-limits.md').read_text(); print('ROLLBACK_OUT' if 'no whole-database rollback resistance is inferred' in p and 'whole-database rollback remains **out' in r and 'Out of scope' in d else 'ROLLBACK_MISMATCH')"
  EXPECT: ROLLBACK_OUT
  EVIDENCE: PERSIST-09 REVIEW, RELEASE-DECISION CLOSE-05 residual paragraph, operations/rollback-and-deletion-limits.md

- [x] G3: physical deletion / effective erasure limits are stated for production storage (not only in-repo PERSIST-04)
  EVIDENCE: operations/rollback-and-deletion-limits.md table covering PostgreSQL volume, age backups (14-day unlink), Hetzner server backups, undeclared discarded blocks
