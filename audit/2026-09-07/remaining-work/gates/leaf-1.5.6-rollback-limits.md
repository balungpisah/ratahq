# Gates: 1.5.6 Rollback and deletion limits

Scope: Whole-database rollback resistance and physical deletion limits; supported restore path is not sufficient

Owned paths: CLOSE-05 residual "Rollback / deletion limits"; PERSIST-09 already says no whole-database rollback is inferred. Requires authorization.

- [ ] G1: threat model says whether whole-database rollback is in or out of scope
  EVIDENCE: pending

- [ ] G2: if in scope: external anchor or equivalent evidence exists; if out of scope: CLOSE-07 and PERSIST-09 text agree
  EVIDENCE: pending

- [ ] G3: physical deletion / effective erasure limits are stated for production storage (not only in-repo PERSIST-04)
  EVIDENCE: pending

ABANDON: G1 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G2 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G3 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
