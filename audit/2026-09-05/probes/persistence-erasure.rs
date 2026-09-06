    #[tokio::test]
    async fn audit_pending_erasure_still_authorizes_inspection_and_manifest_ignores_completion() {
        let store = InMemoryStore::new();
        let signer = signing_key(1);
        let eraser = signing_key(2);
        let governor = signing_key(9);
        let mut keys = registry(&[("actor-1", &signer), ("actor-2", &eraser)]);
        keys.establish_continuity_governor(tenant(), verifying(&governor)).unwrap();
        let faulty = FaultInjectedStore { inner: store.clone(), fail_erasure: true, stale_roster_read: false };
        let mut ledger = DurableEvidenceLedger::open(faulty, keys.clone(), tenant(), clock_at(NOW)).await.unwrap();
        let (wire, sig) = signed_event_wire("audit-erasure", "actor-1", "audit-admit", "audit-fact", &signer);
        let digest = wire.content_digest.clone();
        ledger.admit(default_submission(wire, sig)).await.unwrap();
        let (erase, sig) = signed_transition_wire("audit-erase", "actor-2", "audit-erase-key", event_ref("audit-erasure"), TransitionKind::Erasure, &digest, &eraser);
        assert!(ledger.submit_transition(transition_submission(erase, sig)).await.is_err());
        assert_eq!(ledger.view().status(&event_ref("audit-erasure")), Some(LifecycleStatus::Erased));
        ledger.authorize_inspection(&InspectionRequestor::ApplicationConsumer {
            application_id: app(), purpose: id("capability-evidence", RegisteredPurposeId::new),
        }, &event_ref("audit-erasure")).await.unwrap();
        let manifest = ledger.seal_state_manifest(|bytes| encode_hex(&governor.sign(bytes).to_bytes())).await.unwrap();
        let repaired = DurableEvidenceLedger::open(store, keys, tenant(), clock_at(NOW)).await.unwrap();
        repaired.verify_state_manifest(&manifest).await.unwrap();
        eprintln!("AUDIT CONFIRMED: erased live state authorizes inspection; pre-tombstone manifest verifies after payload erasure");
    }
