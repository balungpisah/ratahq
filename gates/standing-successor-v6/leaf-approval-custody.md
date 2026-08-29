# Standing successor v6 approval and custody gates

- [ ] C1: A separately signed approval receipt freezes exact target, review report, verdict, zero unresolved Blockers/Majors and complete campaign lineage outside the run authorization.
  EVIDENCE: receipt verification passes locally, and generic `CampaignLineage::new` plus `TrustedCustodyPolicy::new` are now crate-private, so external callers cannot assemble a trust root. C1 remains open because no additive v6 fixture/factory pins real independently administered approver, custodian, executor and witness identities or provides the sole frozen policy constructor.

- [ ] C2: One campaign digest has an atomic append-only `open -> claimed -> committed|burned` state machine; distinct nonces/output paths cannot create a second claim.
  EVIDENCE: external transition conformance passes, and tracker bootstrap plus live-claim verification are crate-private. The unchanged replay witness still proves that the same signed claim/checkpoint can be replayed internally from genesis to reconstruct multiple live process capabilities before expiry; visibility containment is not campaign-global singleton enforcement, and the transition is not yet atomically coupled to one independent execution.

- [x] C3: Every custody transition carries a signed receipt and verifiable checkpoint/inclusion proof; rollback, fork and stale-checkpoint mutations refuse.
  EVIDENCE: `checkpoint_tracker_refuses_stale_forked_and_rollback_evidence` passes signed sibling-fork, old-checkpoint rollback, signature mutation and insufficient-quorum refusals; `committed_history_remains_audit_verifiable_after_claim_expiry` proves the complete witnessed chain remains auditable after expiry. Freshness remains relative to the latest externally supplied quorum checkpoint; quorum-wide withholding is outside the protocol's detectable view.

- [ ] C4: Repository code has no operator-owned production custodian fallback; absence of the independently administered service fails before seed access.
  EVIDENCE: no built-in signer/local custodian exists; legacy authorization consumption, plaintext runtime-seed verification and authorized held-out world generation are crate-private; and the rejected v5 public executor is permanently fail-closed before inspecting any supplied path. C4 remains open because v6 still lacks the frozen owning path whose externally pinned service dependency must be proven to fail before any independent-executor seed provisioning.
