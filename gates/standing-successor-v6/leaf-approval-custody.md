# Standing successor v6 approval and custody gates

- [ ] C1: A separately signed approval receipt freezes exact target, review report, verdict, zero unresolved Blockers/Majors and complete campaign lineage outside the run authorization.
  EVIDENCE: receipt verification passes locally, but V6R-BLK-01 finds the trusted policy/lineage and role keys remain caller-selected because no additive v6 fixture/factory pins an independent trust anchor.

- [ ] C2: One campaign digest has an atomic append-only `open -> claimed -> committed|burned` state machine; distinct nonces/output paths cannot create a second claim.
  EVIDENCE: external transition conformance passes, but V6R-BLK-02 shows the same signed claim/checkpoint can be replayed from genesis to reconstruct multiple live process capabilities before expiry; singleton transition is not yet atomically coupled to one seed release/execution.

- [x] C3: Every custody transition carries a signed receipt and verifiable checkpoint/inclusion proof; rollback, fork and stale-checkpoint mutations refuse.
  EVIDENCE: `checkpoint_tracker_refuses_stale_forked_and_rollback_evidence` passes signed sibling-fork, old-checkpoint rollback, signature mutation and insufficient-quorum refusals; `committed_history_remains_audit_verifiable_after_claim_expiry` proves the complete witnessed chain remains auditable after expiry. Freshness remains relative to the latest externally supplied quorum checkpoint; quorum-wide withholding is outside the protocol's detectable view.

- [ ] C4: Repository code has no operator-owned production custodian fallback; absence of the independently administered service fails before seed access.
  EVIDENCE: no built-in signer/local custodian exists, and the rejected v5 public executor is now permanently fail-closed before inspecting any supplied path. C4 remains open because v6 still lacks the frozen owning path whose externally pinned service dependency must be proven to fail before seed release.
