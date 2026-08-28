# Standing successor v6 approval and custody gates

- [ ] C1: A separately signed approval receipt freezes exact target, review report, verdict, zero unresolved Blockers/Majors and complete campaign lineage outside the run authorization.
  EVIDENCE: pending

- [ ] C2: One campaign digest has an atomic append-only `open -> claimed -> committed|burned` state machine; distinct nonces/output paths cannot create a second claim.
  EVIDENCE: pending

- [ ] C3: Every custody transition carries a signed receipt and verifiable checkpoint/inclusion proof; rollback, fork and stale-checkpoint mutations refuse.
  EVIDENCE: pending

- [ ] C4: Repository code has no operator-owned production custodian fallback; absence of the independently administered service fails before seed access.
  EVIDENCE: pending
