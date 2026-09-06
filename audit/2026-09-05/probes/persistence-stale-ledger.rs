    #[tokio::test]
    async fn audit_stale_ledger_commits_unreplayable_history() {
        let store = InMemoryStore::new();
        let signer = signing_key(1);
        let keys = registry(&[("actor-1", &signer)]);
        let mut first = DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW)).await.unwrap();
        let (wire, sig) = signed_event_wire("audit-event", "actor-1", "audit-admit", "audit-fact", &signer);
        let digest = wire.content_digest.clone();
        first.admit(default_submission(wire, sig)).await.unwrap();
        let mut stale = DurableEvidenceLedger::open(store.clone(), keys.clone(), tenant(), clock_at(NOW)).await.unwrap();
        let (withdraw, sig) = signed_transition_wire("audit-withdraw", "actor-1", "audit-withdraw-key", event_ref("audit-event"), TransitionKind::Withdrawal, &digest, &signer);
        assert_eq!(first.submit_transition(transition_submission(withdraw, sig)).await.unwrap(), LifecycleStatus::Withdrawn);
        let (dispute, sig) = signed_transition_wire("audit-dispute", "actor-1", "audit-dispute-key", event_ref("audit-event"), TransitionKind::Dispute, &digest, &signer);
        assert_eq!(stale.submit_transition(transition_submission(dispute, sig)).await.unwrap(), LifecycleStatus::Disputed);
        let reopened = DurableEvidenceLedger::open(store, keys, tenant(), clock_at(NOW)).await;
        assert!(matches!(reopened, Err(EvidencePersistenceError::CorruptLedger { .. })));
        eprintln!("AUDIT CONFIRMED: both lifecycle writes acknowledged, durable history cannot reopen");
    }
