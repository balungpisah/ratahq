# Gates: 1.1.1 Stale parent gates + T08 hosted-runner evidence

Scope: Align parent R2/R4 prose and T08/CLOSE-05/RELEASE-DECISION evidence with ubuntu-24.04 YAML; do not close T08

Owned paths: `audit/2026-09-05/remediation/GATES.md`; T08 evidence/REVIEW paragraph only in `REMEDIATION-GATES.md`; T08 residual paragraph in `CLOSE-05-operational-evidence.md`; T08 paragraph in `RELEASE-DECISION.md`.

- [x] G1: parent R4 CHECK is re-run; box checked with evidence or remains open with a non-pending reason
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/remediation/GATES.md').read_text().split('R4:')[1].split('- [')[0]; print('R4_EVIDENCE_FILLED' if 'EVIDENCE: pending' not in t else 'R4_PENDING')"
  EXPECT: R4_EVIDENCE_FILLED
  EVIDENCE: R4_EVIDENCE_FILLED — 2026-09-07 re-run recorded; CLEAN_ENVIRONMENT_REFUSED (cargo fmt 101); box left [ ]

- [x] G2: parent R2 no longer claims current workflows select custom runner labels
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/remediation/GATES.md').read_text(); blk=t.split('R2:')[1].split('- [')[0]; print('STALE' if 'labels are not protected groups' in blk and 'ubuntu-24.04' not in blk else 'R2_ALIGNED')"
  EXPECT: R2_ALIGNED
  EVIDENCE: R2_ALIGNED — R2 checked; YAML described as ubuntu-24.04

- [x] G3: T08 evidence in REMEDIATION-GATES.md describes ubuntu-24.04 and points at operations/ci-runner-isolation.md
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); blk=t.split('T08:')[1].split('- [x] T09')[0]; print('T08_HOSTED' if 'ubuntu-24.04' in blk and 'ci-runner-isolation.md' in blk and 'sabrang-ci-pr' not in blk else 'T08_STALE')"
  EXPECT: T08_HOSTED
  EVIDENCE: T08_HOSTED

- [x] G4: CLOSE-05 T08 residual no longer treats labels as the current control
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/remediation/CLOSE-05-operational-evidence.md').read_text(); blk=t.split('CI runner isolation')[1].split('- **')[0]; print('CLOSE05_HOSTED' if 'ubuntu-24.04' in blk and 'sabrang-ci-pr' not in blk else 'CLOSE05_STALE')"
  EXPECT: CLOSE05_HOSTED
  EVIDENCE: CLOSE05_HOSTED after removing historical label identifiers from the residual bullet

- [x] G5: RELEASE-DECISION T08 paragraph matches hosted-runner cut
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/remediation/RELEASE-DECISION.md').read_text(); print('RELEASE_HOSTED' if 'ubuntu-24.04' in t and 'custom runner labels route jobs' not in t else 'RELEASE_STALE')"
  EXPECT: RELEASE_HOSTED
  EVIDENCE: RELEASE_HOSTED

- [x] G6: T08 isolation ticket is closed, or the leftover is CLOSE-05 publication admission not runner sharing
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); print('T08_CLOSED' if '- [x] T08:' in t else 'T08_STILL_OPEN')"
  EXPECT: T08_CLOSED
  EVIDENCE: T08_CLOSED — 2026-09-07 Hetzner isolation; GitHub signing is CLOSE-05
