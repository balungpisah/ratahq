# Gates: 1.5.5 Key custody

Scope: Who holds HandleDerivationKey and the evidence attestation secret; rotation; encryption at rest

Owned paths: CLOSE-05 residual "Key custody"; operations docs. Do not commit secrets. Requires owner.

- [ ] G1: named holders for HandleDerivationKey and attestation secret
  EVIDENCE: pending

- [ ] G2: rotation procedure exists and has been rehearsed once or scheduled with a date
  EVIDENCE: pending

- [ ] G3: encryption-at-rest location is named (not "redacted in Debug")
  EVIDENCE: pending

- [ ] G4: no secret material added to the git worktree
  CHECK: git -C ../../.. status --porcelain | python3 -c "import sys; t=sys.stdin.read(); print('SECRETS_STAGED' if any(x in t.lower() for x in ('.pem','credential.json','.env')) else 'NO_SECRET_PATHS')"
  EXPECT: NO_SECRET_PATHS
  EVIDENCE: pending

ABANDON: G1 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G2 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G3 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G4 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
