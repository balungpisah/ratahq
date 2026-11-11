//! Contextual Passport v2 evidence: delivery identity first, digest-keyed immutability,
//! grounded transitions and tombstoning erasure.
//!
//! Every suite here expects a store whose tenant `tenant-1` has an empty evidence journal.
//! Each also proves, through the adapter's whole-journal witness, that the whole journal grew
//! by exactly `tenant-1`'s rows: nothing was journalled under any other tenant.

use super::support::{Ctx, JournalTotals, JournalWitness, Outcome, tenant_journal_all};
use crate::{
    EvidenceDeliveryKey, EvidenceErasureRequest, EvidencePayload, EvidencePutOutcome,
    EvidenceRecordEnvelope, EvidenceTransitionEnvelope, EvidenceV2Store,
    MAX_EVIDENCE_LIFECYCLE_REVISION, StoreError, StoreEvent, bytes_sha256,
};

const TENANT: &str = "tenant-1";
const KIND: &str = "typed-interaction-event";

/// The whole journal grew from `baseline` by exactly [`TENANT`]'s stream (which was empty at
/// `baseline`), and its newest row is that stream's newest: no row landed in any other tenant.
async fn ensure_only_tenant_journalled<S: EvidenceV2Store + JournalWitness>(
    store: &S,
    baseline: JournalTotals,
    label: &str,
) -> Outcome {
    let stream = tenant_journal_all(store, TENANT).await?;
    let totals = store.journal_totals().await?;
    ensure_eq!(
        totals.rows,
        baseline.rows + stream.len() as u64,
        "{label}: the whole journal grew by exactly {TENANT}'s rows"
    );
    let newest = stream
        .iter()
        .map(|row| row.record.sequence)
        .max()
        .unwrap_or(0)
        .max(baseline.max_sequence);
    ensure_eq!(
        totals.max_sequence,
        newest,
        "{label}: the newest row anywhere is {TENANT}'s newest"
    );
    Ok(())
}

fn delivery(key: &str) -> EvidenceDeliveryKey {
    EvidenceDeliveryKey {
        tenant_id: TENANT.to_owned(),
        key_epoch: 1,
        idempotency_key: key.to_owned(),
    }
}

fn envelope(id: &str, key: &str, bytes: &[u8]) -> EvidenceRecordEnvelope {
    EvidenceRecordEnvelope {
        record_kind: KIND.to_owned(),
        record_id: id.to_owned(),
        delivery: delivery(key),
        record_bytes: bytes.to_vec(),
    }
}

fn transition(
    id: &str,
    key: &str,
    target_id: &str,
    expected_lifecycle_revision: u64,
    bytes: &[u8],
) -> EvidenceTransitionEnvelope {
    EvidenceTransitionEnvelope {
        transition_id: id.to_owned(),
        target_kind: KIND.to_owned(),
        target_id: target_id.to_owned(),
        delivery: delivery(key),
        expected_lifecycle_revision,
        transition_bytes: bytes.to_vec(),
    }
}

/// Delivery identity is judged first: an exact redelivery is a no-op and a bound key with new
/// content conflicts; a record identity is admitted once with immutable bytes; refusals write
/// and journal nothing.
pub async fn check_evidence_records_are_immutable_and_deliveries_are_idempotent<
    S: EvidenceV2Store + JournalWitness,
>(
    store: &S,
) -> Outcome {
    let baseline = store.journal_totals().await?;
    let first = store
        .put_evidence_record(&envelope("event-1", "idem-1", b"wire-bytes"))
        .await
        .ctx("first record")?;
    ensure!(
        matches!(first, EvidencePutOutcome::Stored { .. }),
        "first record stored: {first:?}"
    );
    ensure_eq!(
        store
            .put_evidence_record(&envelope("event-1", "idem-1", b"wire-bytes"))
            .await
            .ctx("redelivery")?,
        EvidencePutOutcome::DuplicateDelivery,
        "an exact redelivery is a no-op"
    );
    for (label, candidate, conflict) in [
        (
            "bound key, new content",
            envelope("event-2", "idem-1", b"other"),
            "idempotency",
        ),
        (
            "same identity, new bytes",
            envelope("event-1", "idem-2", b"tampered"),
            "immutable",
        ),
        (
            "same identity, new key",
            envelope("event-1", "idem-3", b"wire-bytes"),
            "refused",
        ),
    ] {
        let refused = store.put_evidence_record(&candidate).await;
        let matched = match conflict {
            "idempotency" => matches!(refused, Err(StoreError::IdempotencyConflict { .. })),
            "immutable" => matches!(refused, Err(StoreError::ImmutableConflict { .. })),
            _ => matches!(refused, Err(StoreError::RecordRefused { .. })),
        };
        ensure!(matched, "{label}: {refused:?}");
    }
    ensure_eq!(
        store.list_evidence_records(TENANT).await.ctx("list")?.len(),
        1,
        "refusals store nothing"
    );
    ensure_eq!(
        store
            .tenant_journal(TENANT, 0, 100)
            .await
            .ctx("journal")?
            .len(),
        1,
        "refusals journal nothing"
    );
    ensure_only_tenant_journalled(store, baseline, "refusals journal nothing").await?;
    let read = store
        .get_evidence_record(TENANT, KIND, "event-1")
        .await
        .ctx("read")?
        .ctx("stored record")?;
    ensure_eq!(read.record_sha256, bytes_sha256(b"wire-bytes"), "witness");
    ensure_eq!(
        read.payload,
        EvidencePayload::Available {
            record_bytes: b"wire-bytes".to_vec()
        },
        "payload"
    );
    ensure_eq!(
        store
            .get_evidence_delivery(&delivery("idem-1"))
            .await
            .ctx("delivery")?,
        Some(bytes_sha256(b"wire-bytes")),
        "delivery binding"
    );
    Ok(())
}

/// Empty bytes, an empty identity and a lifecycle revision past the shared ceiling refuse
/// before storage.
pub async fn check_evidence_gates_refuse_invalid_input_before_storage<
    S: EvidenceV2Store + JournalWitness,
>(
    store: &S,
) -> Outcome {
    let baseline = store.journal_totals().await?;
    for (label, candidate) in [
        ("empty bytes", envelope("event-1", "idem-1", b"")),
        ("empty identity", envelope("", "idem-1", b"wire-bytes")),
    ] {
        let refused = store.put_evidence_record(&candidate).await;
        ensure!(
            matches!(refused, Err(StoreError::RecordRefused { .. })),
            "{label}: {refused:?}"
        );
    }
    let refused = store
        .put_evidence_transition(&transition(
            "transition-1",
            "idem-transition",
            "event-1",
            MAX_EVIDENCE_LIFECYCLE_REVISION + 1,
            b"transition",
        ))
        .await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "revision past the ceiling: {refused:?}"
    );
    ensure!(
        store
            .list_evidence_records(TENANT)
            .await
            .ctx("list")?
            .is_empty(),
        "nothing stored"
    );
    ensure!(
        store
            .tenant_journal(TENANT, 0, 100)
            .await
            .ctx("journal")?
            .is_empty(),
        "nothing journalled"
    );
    ensure_eq!(
        store.journal_totals().await?,
        baseline,
        "nothing journalled under any tenant"
    );
    Ok(())
}

/// A transition needs its stored target; delivery and identity rules mirror records; a stored
/// transition advances the target's lifecycle revision once and journals once.
pub async fn check_transitions_require_their_stored_target_and_are_immutable<
    S: EvidenceV2Store + JournalWitness,
>(
    store: &S,
) -> Outcome {
    let baseline = store.journal_totals().await?;
    let refused = store
        .put_evidence_transition(&transition(
            "transition-1",
            "idem-t1",
            "event-1",
            0,
            b"transition-bytes",
        ))
        .await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "a transition without its target: {refused:?}"
    );
    store
        .put_evidence_record(&envelope("event-1", "idem-1", b"wire-bytes"))
        .await
        .ctx("record")?;
    let stored = store
        .put_evidence_transition(&transition(
            "transition-1",
            "idem-t1",
            "event-1",
            0,
            b"transition-bytes",
        ))
        .await
        .ctx("transition")?;
    ensure!(
        matches!(stored, EvidencePutOutcome::Stored { .. }),
        "transition stored: {stored:?}"
    );
    ensure_eq!(
        store
            .put_evidence_transition(&transition(
                "transition-1",
                "idem-t1",
                "event-1",
                MAX_EVIDENCE_LIFECYCLE_REVISION,
                b"transition-bytes",
            ))
            .await
            .ctx("redelivery")?,
        EvidencePutOutcome::DuplicateDelivery,
        "an exact redelivery ignores its stale revision"
    );
    let refused = store
        .put_evidence_transition(&transition(
            "transition-1",
            "idem-t2",
            "event-1",
            1,
            b"other-bytes",
        ))
        .await;
    ensure!(
        matches!(refused, Err(StoreError::ImmutableConflict { .. })),
        "same identity, new bytes: {refused:?}"
    );
    let refused = store
        .put_evidence_transition(&transition(
            "transition-1",
            "idem-t3",
            "event-1",
            1,
            b"transition-bytes",
        ))
        .await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "same identity, new key: {refused:?}"
    );
    let read = store
        .get_evidence_transition(TENANT, "transition-1")
        .await
        .ctx("read")?
        .ctx("stored transition")?;
    ensure_eq!(
        read.transition_sha256,
        bytes_sha256(b"transition-bytes"),
        "witness"
    );
    ensure_eq!(read.target_id, "event-1", "target");
    ensure_eq!(
        store
            .list_evidence_transitions(TENANT)
            .await
            .ctx("list")?
            .len(),
        1,
        "one transition"
    );
    ensure_eq!(
        store
            .get_evidence_record(TENANT, KIND, "event-1")
            .await
            .ctx("record")?
            .ctx("stored record")?
            .lifecycle_revision,
        1,
        "the target advanced once"
    );
    ensure_eq!(
        store
            .tenant_journal(TENANT, 0, 100)
            .await
            .ctx("journal")?
            .len(),
        2,
        "record and transition journalled once each"
    );
    ensure_only_tenant_journalled(store, baseline, "record and transition").await?;
    Ok(())
}

/// Erasure needs a stored transition targeting exactly the record; it is terminal and
/// idempotent, keeps identity, delivery binding and content witness, never re-admits, and
/// journals once.
pub async fn check_erasure_requires_its_stored_transition_and_tombstones<
    S: EvidenceV2Store + JournalWitness,
>(
    store: &S,
) -> Outcome {
    let baseline = store.journal_totals().await?;
    store
        .put_evidence_record(&envelope("event-1", "idem-1", b"wire-bytes"))
        .await
        .ctx("record")?;
    let erasure = EvidenceErasureRequest {
        tenant_id: TENANT.to_owned(),
        record_kind: KIND.to_owned(),
        record_id: "event-1".to_owned(),
        erasure_transition_id: "transition-erase".to_owned(),
        tombstone_bytes: b"tombstone-coordinates".to_vec(),
    };
    let refused = store.erase_evidence_record(&erasure).await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "no stored erasure transition: {refused:?}"
    );
    store
        .put_evidence_record(&envelope("event-2", "idem-2", b"other-wire"))
        .await
        .ctx("second record")?;
    store
        .put_evidence_transition(&transition(
            "transition-erase",
            "idem-t1",
            "event-2",
            0,
            b"erasure-wire",
        ))
        .await
        .ctx("foreign transition")?;
    let refused = store.erase_evidence_record(&erasure).await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "a transition targeting another record: {refused:?}"
    );
    store
        .put_evidence_transition(&transition(
            "transition-erase-1",
            "idem-t2",
            "event-1",
            0,
            b"erasure-wire-1",
        ))
        .await
        .ctx("erasure transition")?;
    let erasure = EvidenceErasureRequest {
        erasure_transition_id: "transition-erase-1".to_owned(),
        ..erasure
    };
    store.erase_evidence_record(&erasure).await.ctx("erase")?;
    store
        .erase_evidence_record(&erasure)
        .await
        .ctx("idempotent re-erase")?;
    let mut different = erasure.clone();
    different.tombstone_bytes = b"other-tombstone".to_vec();
    let refused = store.erase_evidence_record(&different).await;
    ensure!(
        matches!(refused, Err(StoreError::ImmutableConflict { .. })),
        "a different tombstone: {refused:?}"
    );
    let erased = store
        .get_evidence_record(TENANT, KIND, "event-1")
        .await
        .ctx("read")?
        .ctx("erased record")?;
    ensure_eq!(
        erased.record_sha256,
        bytes_sha256(b"wire-bytes"),
        "content witness kept"
    );
    ensure_eq!(erased.delivery, delivery("idem-1"), "delivery kept");
    ensure_eq!(
        erased.payload,
        EvidencePayload::Erased {
            tombstone_bytes: b"tombstone-coordinates".to_vec()
        },
        "tombstone payload"
    );
    ensure_eq!(
        store
            .put_evidence_record(&envelope("event-1", "idem-1", b"wire-bytes"))
            .await
            .ctx("redelivery")?,
        EvidencePutOutcome::DuplicateDelivery,
        "the delivery binding survives erasure"
    );
    for key in ["idem-fresh", "idem-fresh2"] {
        let refused = store
            .put_evidence_record(&envelope("event-1", key, b"anything"))
            .await;
        ensure!(
            matches!(refused, Err(StoreError::RecordRefused { .. })),
            "{key} may not re-admit the erased record: {refused:?}"
        );
    }
    let refused = store
        .put_evidence_record(&envelope("event-1", "idem-fresh3", b"wire-bytes"))
        .await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "the original bytes under a new key may not re-admit: {refused:?}"
    );
    let erasures = store
        .tenant_journal(TENANT, 0, 100)
        .await
        .ctx("journal")?
        .iter()
        .filter(|row| matches!(row.record.event, StoreEvent::EvidenceRecordErased { .. }))
        .count();
    ensure_eq!(erasures, 1, "erasure journalled once");
    ensure_only_tenant_journalled(store, baseline, "erasure").await?;
    Ok(())
}
