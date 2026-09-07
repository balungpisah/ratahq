# Gates: 1.3.1 Owner promote-or-retain decision

Scope: Written decision for Phase 4/5 reliability, v2 durable evidence, and room-moderation promotion; quarantine remains enforced until promote

Owned paths: new `audit/2026-09-05/remediation/CANDIDATE-PROMOTION-DECISION.md` (or append RESEARCH-08-DECISION.md). Do not edit engine code except if the decision requires a quarantine-enforcement test.

- [ ] G1: decision file exists and is signed by the accountable owner role (name/date)
  CHECK: test -f ../../2026-09-05/remediation/CANDIDATE-PROMOTION-DECISION.md && printf 'DECISION_FILE_OK\n'
  EXPECT: DECISION_FILE_OK
  EVIDENCE: pending

- [ ] G2: decision explicitly retains or promotes each of: Phase 4/5 reliability, DurableEvidenceLedger, room-moderation stewardship
  EVIDENCE: pending

- [ ] G3: if retain: consumer.rs still emits PropagationNotAuthorized; Phase 5 still guards that branch
  CHECK: rg -n 'PropagationNotAuthorized' ../../../engine/ratahq-service/src/consumer.rs
  EXPECT: PropagationNotAuthorized
  EVIDENCE: pending

- [ ] G4: if promote: this leaf records the schema/version/migration decision before 1.3.2–1.3.5 start
  EVIDENCE: pending

- [ ] G5: RESEARCH-08 retain-quarantine is not silently treated as model certification
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/remediation/RESEARCH-08-DECISION.md').read_text(); print('RESEARCH08_PRESENT')"
  EXPECT: RESEARCH08_PRESENT
  EVIDENCE: pending

ABANDON: G1 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G2 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G3 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G4 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
ABANDON: G5 accountable owner / administrator authorization not granted this sitting; in-repo Wave A completed without promoting candidates or fabricating CLOSE-05/07 evidence
