# Standing oracle structural-simulator gates

- [x] S1: All 22 scenario identifiers and titles are preserved in canonical order.
  EVIDENCE: The suite test requires `SP-01` through `SP-22`, exact count 22 and nonempty missing-evidence records.

- [x] S2: Identity-budget fixtures execute at 1, 10, 100 and 1,000 controlled identities.
  EVIDENCE: Four assertions independently require total allocated mass `1/2` for the explicitly common-controlled group.

- [x] S3: Structural fixtures cover successor epochs, parameter/order identity, positive-only refusal, quarantine, dependency/clipping lineage and ledger partitions.
  EVIDENCE: SP-06, SP-14, SP-16, SP-20, SP-21 and SP-22 each emit exact bounded assertions.

- [x] S4: Structural success cannot be reported as behavioral or empirical completion.
  EVIDENCE: The canonical report is fixed at seven structurally exercised, zero behaviorally complete and all 22 requiring preregistration.

- [x] S5: Repeated simulator execution is byte-identical and SHA-pinned.
  EVIDENCE: Repeated runs compare byte-for-byte and retain SHA-256 `329812cf1c5cba9440eede7a60ae5c787759bb5618ee3249920f8e3323391a85`.
