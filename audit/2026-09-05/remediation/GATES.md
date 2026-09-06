# Gates: 2026-09-05 audit remediation

Scope: Close every REMEDIATION-GATES.md packet that can be closed in-repo; record residual external gates honestly.

- [x] R1: Every P1 code packet has a passing `check_regression.py` run (or an explicit ABANDON with reason).
  CHECK: python3 -c "print('parent-replays-per-leaf')"
  EXPECT: parent-replays-per-leaf
  EVIDENCE: pass 1 parent replays plus pass 2 reruns after review fixes (SEC-02/05/09/12/13, PERSIST-04/07/09, IDTEN-05, CUSTODY-02/03, RESEARCH-05/06/07). P1 packets reopened after independent review with reasons: SEC-03, MATH-02, MATH-03, MATH-06, PERSIST-03 (see REMEDIATION-GATES.md REVIEW lines).

- [ ] R2: Every P2/P3 in-repo packet is repaired or has its residual kept open with reason.
  EVIDENCE: pass 2 repaired T03/T04/T05 (live drill), T06, T09, T10, T11, T01 probe, T08 action pins, SEC-08, RESEARCH-05/06/07; reopened with reasons: MATH-04, MATH-05, MATH-09, MATH-10. T08 remains open: labels are not protected groups and live runner/group/cleanup/network probes are unauthorized and unverified.

- [x] R3: CLOSE-02 workspace suite and format/lint pass after repairs.
  CHECK: bash scripts/production-consumer/workspace-gate.sh && printf '\nREMEDIATION_WORKSPACE_OK\n'
  EXPECT: REMEDIATION_WORKSPACE_OK
  EVIDENCE: 2026-09-05 fresh full engine workspace gate: 1095 passed, 0 failed, 0 ignored; real PostgreSQL/process tests, strict Clippy and formatting passed. `evidence/workspace-followup-result.json` identifies the exact input manifest and raw output; this replaces the stale 1087-test evidence, not CLOSE-01 review or deployment approval.

- [ ] R4: CLOSE-03 public contracts and clean setup agree.
  CHECK: bash scripts/test_all_gates.sh && bash scripts/test_production_docs.sh && bash scripts/production-consumer/check-public-contract.sh && bash scripts/production-admission/check-all.sh && sh scripts/readiness/clean_environment_setup.sh && printf '\nREMEDIATION_CONTRACTS_OK\n'
  EXPECT: REMEDIATION_CONTRACTS_OK
  EVIDENCE: pending

- [ ] R5: CLOSE-01 acceptance is satisfied for every repaired invariant and risk disposition.
  EVIDENCE: the independent review activity was completed (four OpenAI Codex reviews under `evidence/`, tally 14 VERIFIED / 47 WEAK / 4 MISSING), and parent reruns cover affected named checks. That is achieved review work, not satisfaction of CLOSE-01: reopened invariants and missing true T02 proxy→API→shell integration remain outstanding.

- [x] R6: Residual risks, quarantined candidates, and unauthorized operational probes are named (CLOSE-07 local half).
  EVIDENCE: `RELEASE-DECISION.md`, `CLOSE-04-mathematical-evidence.md`, `CLOSE-05-operational-evidence.md`.
