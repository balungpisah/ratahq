# Gates: 1.5.3 Production backup host

Scope: Encrypted backup + restore/cleanup on the deployment host with real age-identity custody

Owned paths: CLOSE-05 residual "Production backup host"; operational scripts only if a defect is found on that host. Requires authorization. Disposable Docker `BACKUP_RESTORE_DRILL_OK` is not this leaf.

- [ ] G1: written authorization for the production-class host and custody material
  EVIDENCE: pending

- [ ] G2: encrypted backup created on that host; restore rehearsal matches snapshot; cleanup destroys owned resources
  EVIDENCE: pending

- [ ] G3: SIGKILL leftover snapshot-session behavior is measured and documented for that host
  EVIDENCE: pending

- [ ] G4: no real customer dumps are left plaintext
  EVIDENCE: pending

ABANDON: G1 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G2 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G3 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G4 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
