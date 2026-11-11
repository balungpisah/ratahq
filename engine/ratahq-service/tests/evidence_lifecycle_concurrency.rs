#![allow(clippy::unwrap_used)]

use ratahq_store::{
    EvidenceDeliveryKey, EvidencePutOutcome, EvidenceRecordEnvelope, EvidenceTransitionEnvelope,
    EvidenceV2Store, InMemoryStore, MAX_EVIDENCE_LIFECYCLE_REVISION, StoreError,
};

fn delivery(idempotency_key: &str) -> EvidenceDeliveryKey {
    EvidenceDeliveryKey {
        tenant_id: "tenant-concurrency".to_owned(),
        key_epoch: 1,
        idempotency_key: idempotency_key.to_owned(),
    }
}

fn transition(
    transition_id: &str,
    idempotency_key: &str,
    expected_lifecycle_revision: u64,
) -> EvidenceTransitionEnvelope {
    EvidenceTransitionEnvelope {
        transition_id: transition_id.to_owned(),
        target_kind: "typed-interaction-event".to_owned(),
        target_id: "event-concurrent".to_owned(),
        delivery: delivery(idempotency_key),
        expected_lifecycle_revision,
        transition_bytes: transition_id.as_bytes().to_vec(),
    }
}

#[tokio::test]
async fn concurrent_store_handles_commit_one_lifecycle_transition_and_no_loser_effects() {
    let store = InMemoryStore::new();
    store
        .put_evidence_record(&EvidenceRecordEnvelope {
            record_kind: "typed-interaction-event".to_owned(),
            record_id: "event-concurrent".to_owned(),
            delivery: delivery("record-delivery"),
            record_bytes: b"canonical-record".to_vec(),
        })
        .await
        .unwrap();

    let left = transition("transition-left", "delivery-left", 0);
    let right = transition("transition-right", "delivery-right", 0);
    let left_handle = store.clone();
    let right_handle = store.clone();
    let (left_result, right_result) = tokio::join!(
        left_handle.put_evidence_transition(&left),
        right_handle.put_evidence_transition(&right)
    );

    let (winner, loser) = match (&left_result, &right_result) {
        (
            Ok(EvidencePutOutcome::Stored { .. }),
            Err(StoreError::RevisionConflict {
                expected: Some(0),
                found: Some(1),
            }),
        ) => (&left, &right),
        (
            Err(StoreError::RevisionConflict {
                expected: Some(0),
                found: Some(1),
            }),
            Ok(EvidencePutOutcome::Stored { .. }),
        ) => (&right, &left),
        unexpected => panic!("expected one winner and one revision conflict, got {unexpected:?}"),
    };

    let record = store
        .get_evidence_record(
            "tenant-concurrency",
            "typed-interaction-event",
            "event-concurrent",
        )
        .await
        .unwrap()
        .unwrap();
    assert_eq!(record.lifecycle_revision, 1);
    assert_eq!(
        store
            .list_evidence_transitions("tenant-concurrency")
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        store
            .tenant_journal("tenant-concurrency", 0, 100)
            .await
            .unwrap()
            .len(),
        2
    );
    // The whole journal, every tenant: the record and the winning transition only.
    assert_eq!(store.journal_len_for_test().unwrap(), (2, 2));
    assert!(
        store
            .get_evidence_transition("tenant-concurrency", &loser.transition_id)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        store.get_evidence_delivery(&loser.delivery).await.unwrap(),
        None
    );

    let duplicate = EvidenceTransitionEnvelope {
        expected_lifecycle_revision: MAX_EVIDENCE_LIFECYCLE_REVISION,
        ..winner.clone()
    };
    assert_eq!(
        store.put_evidence_transition(&duplicate).await.unwrap(),
        EvidencePutOutcome::DuplicateDelivery
    );
    assert_eq!(
        store
            .list_evidence_transitions("tenant-concurrency")
            .await
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        store
            .tenant_journal("tenant-concurrency", 0, 100)
            .await
            .unwrap()
            .len(),
        2
    );
    // The whole journal, every tenant: the record and the winning transition only.
    assert_eq!(store.journal_len_for_test().unwrap(), (2, 2));
}
