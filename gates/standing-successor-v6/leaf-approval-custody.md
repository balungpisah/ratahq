# Standing successor v6 approval and custody gates

- [x] C1: A separately signed approval receipt freezes exact target, review report, verdict, zero unresolved Blockers/Majors and complete campaign lineage outside the run authorization.
  EVIDENCE: `cargo test --test successor_v6_custody_contract -- --nocapture` passes `exact_approval_and_campaign_lineage_are_required`; alternate review target/report, REFUSE, nonzero Blocker/Major and signature mutations refuse.

- [x] C2: One campaign digest has an atomic append-only `open -> claimed -> committed|burned` state machine; distinct nonces/output paths cannot create a second claim.
  EVIDENCE: the 6/6 custody contract includes campaign-global second-nonce refusal plus idempotent same-payload terminal recovery and conflicting commit/burn refusal.

- [x] C3: Every custody transition carries a signed receipt and verifiable checkpoint/inclusion proof; rollback, fork and stale-checkpoint mutations refuse.
  EVIDENCE: `checkpoint_tracker_refuses_stale_forked_and_rollback_evidence` passes signed sibling-fork, old-checkpoint rollback, signature mutation and insufficient-quorum refusals; `committed_history_remains_audit_verifiable_after_claim_expiry` proves the complete witnessed chain remains auditable after expiry. Freshness remains relative to the latest externally supplied quorum checkpoint; quorum-wide withholding is outside the protocol's detectable view.

- [x] C4: Repository code has no operator-owned production custodian fallback; absence of the independently administered service fails before seed access.
  EVIDENCE: production-prefix source contract passes with no signing key, filesystem/output path, production custodian or deserializable claim constructor; the module exposes verification-only policy/receipt/checkpoint surfaces and a `cfg(test)` conformance custodian.
