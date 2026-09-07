# Gates: 1.5.2 Host RSS and write p95

Scope: Peak RSS and p95 write time on named deployment hardware for the real encoding/backend

Owned paths: CLOSE-05 residual "Peak RSS and p95 write time"; PERSIST-07 measurement evidence in CLOSE-05; may check PERSIST-07 after 1.4.1 in-repo remainder is done. Requires host authorization. Developer Docker and Store 1M profiles are not this leaf.

- [ ] G1: named hardware recorded (cx23 or the current production class) with CPU/RAM/disk
  EVIDENCE: pending

- [ ] G2: representative peak RSS for API and PostgreSQL recorded
  EVIDENCE: pending

- [ ] G3: p95 write time recorded under the agreed load
  EVIDENCE: pending

- [ ] G4: evidence file is not the M1 Pro Docker sitting and not the 1 CPU/1 GiB packing profile labeled as production
  EVIDENCE: pending

- [ ] G5: PERSIST-07 box checked only if 1.4.1 in-repo remainder is also done, or residual architecture is named in the evidence
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); print('PERSIST07_CLOSED' if '- [x] PERSIST-07:' in t else 'PERSIST07_OPEN')"
  EXPECT: PERSIST07_CLOSED
  EVIDENCE: pending

ABANDON: G1 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G2 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G3 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G4 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G5 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
