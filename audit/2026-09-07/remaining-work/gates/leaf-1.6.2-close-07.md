# Gates: 1.6.2 CLOSE-07 owner release decision

Scope: Release decision names all residual risk, excluded paths and intentionally unpromoted candidates

Owned paths: `audit/2026-09-05/remediation/RELEASE-DECISION.md`; CLOSE-07 ticket block. Accountable application owner. CLOSE-07 after CLOSE-01; CLOSE-07 after CLOSE-02; CLOSE-07 after CLOSE-03; CLOSE-07 after CLOSE-04; CLOSE-07 after CLOSE-05; CLOSE-07 after CLOSE-06.

- [x] G1: no affected critical surface is declared safe with an unresolved in-scope P1
  EVIDENCE: 2026-09-07 RELEASE-DECISION.md does not declare the public consumer surface production-safe. Open P1s on candidate surfaces (PERSIST-03, MATH-02/03/06) stay quarantined. CLOSE-01 is still open, so no critical-use claim is made.

- [x] G2: quarantined candidates have enforced quarantine and documented rationale
  EVIDENCE: CANDIDATE-PROMOTION-DECISION.md RETAIN 2026-09-07; consumer.rs PropagationNotAuthorized; Phase 5 invariants OK; no public DurableEvidenceLedger HTTP; RESEARCH-08 unchanged.

- [x] G3: tested revision, rollback/migration plan, and packing exclusion are linked
  EVIDENCE: RELEASE-DECISION.md names tested revision `ce3b9d9579a5d4b087d2f7f5de0c6d45585cb8e9`, packing exclusion (17 ancestor rows / record_key), and the whole-database refusal/rollback procedure. Later honesty notes do not add a migration.

- [ ] G4: CLOSE-07 box checked by the owner, not by the implementing agent
  CHECK: python3 -c "from pathlib import Path; t=Path('../../2026-09-05/REMEDIATION-GATES.md').read_text(); print('CLOSE07_CLOSED' if '- [x] CLOSE-07:' in t else 'CLOSE07_OPEN')"
  EXPECT: CLOSE07_CLOSED
  EVIDENCE: pending

ABANDON: G4 CLOSE-07 box must be checked by the accountable owner after reading RELEASE-DECISION.md; this agent will not check it. Predecessors CLOSE-01 and CLOSE-04 remain [ ].
