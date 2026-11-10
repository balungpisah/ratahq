//! Sealed service snapshots: whole replacement, opaque bytes and the revision fence.
//!
//! Every suite here expects a store with an empty journal.

use super::support::{Ctx, Outcome, operator, sealed};
use crate::{
    EngineArtifactStore, ServiceStateStore, SnapshotRevision, StoreError, StoreEvent, bytes_sha256,
};

/// Opaque bytes (NUL and high bytes included) survive exactly, each put replaces the row whole
/// and journals the new digest, and operators never see each other's snapshot.
pub async fn check_service_snapshots_replace_whole_and_journal<
    S: ServiceStateStore + EngineArtifactStore,
>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-principal")?;
    ensure!(
        store
            .get_service_snapshot(&principal)
            .await
            .ctx("read")?
            .is_none(),
        "no snapshot before the first put"
    );
    let first = sealed(b"sealed\x00service\xffv1");
    ensure_eq!(
        store
            .put_service_snapshot(&principal, &first, None)
            .await
            .ctx("first put")?,
        SnapshotRevision(1),
        "first revision"
    );
    let read = store
        .get_service_snapshot(&principal)
        .await
        .ctx("read")?
        .ctx("stored snapshot")?;
    ensure_eq!(read.snapshot, first, "opaque bytes round trip");
    ensure_eq!(read.revision, SnapshotRevision(1), "read revision");
    let second = sealed(b"sealed-service-v2");
    ensure_eq!(
        store
            .put_service_snapshot(&principal, &second, Some(SnapshotRevision(1)))
            .await
            .ctx("second put")?,
        SnapshotRevision(2),
        "second revision"
    );
    let read = store
        .get_service_snapshot(&principal)
        .await
        .ctx("read")?
        .ctx("stored snapshot")?;
    ensure_eq!(read.snapshot, second, "replaced whole");
    ensure_eq!(read.revision, SnapshotRevision(2), "read revision");
    let journal = store.journal(0, 10).await.ctx("journal")?;
    ensure_eq!(
        journal.iter().map(|row| row.sequence).collect::<Vec<_>>(),
        vec![1, 2],
        "journal sequences"
    );
    ensure!(
        matches!(
            &journal[1].event,
            StoreEvent::ServiceSnapshotReplaced {
                operator_principal,
                service_snapshot_sha256,
            } if operator_principal == "operator-principal"
                && service_snapshot_sha256 == &bytes_sha256(b"sealed-service-v2")
        ),
        "the journal names the operator and the new digest: {:?}",
        journal[1].event
    );
    let other = operator("other-operator")?;
    ensure!(
        store
            .get_service_snapshot(&other)
            .await
            .ctx("other read")?
            .is_none(),
        "operators are isolated"
    );
    ensure_eq!(
        store
            .put_service_snapshot(&other, &sealed(b"theirs"), None)
            .await
            .ctx("other put")?,
        SnapshotRevision(1),
        "another operator starts at revision 1"
    );
    ensure_eq!(
        store
            .get_service_snapshot(&principal)
            .await
            .ctx("read")?
            .ctx("stored snapshot")?
            .snapshot,
        second,
        "another operator's put leaves this snapshot alone"
    );
    ensure_eq!(
        store
            .get_service_snapshot(&other)
            .await
            .ctx("other read")?
            .ctx("other snapshot")?
            .snapshot,
        sealed(b"theirs"),
        "other operator's snapshot"
    );
    Ok(())
}

/// Empty bytes refuse before storage: no row and no journal event.
pub async fn check_empty_service_snapshots_are_refused<
    S: ServiceStateStore + EngineArtifactStore,
>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-principal")?;
    let refused = store
        .put_service_snapshot(&principal, &sealed(b""), None)
        .await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "empty snapshot: {refused:?}"
    );
    ensure!(
        store
            .get_service_snapshot(&principal)
            .await
            .ctx("read")?
            .is_none(),
        "a refused snapshot stores no row"
    );
    ensure!(
        store.journal(0, 10).await.ctx("journal")?.is_empty(),
        "a refused snapshot journals nothing"
    );
    Ok(())
}

/// A correct expectation advances the revision by exactly one and every accepted write journals.
pub async fn check_service_snapshot_revisions_start_at_one_and_advance<
    S: ServiceStateStore + EngineArtifactStore,
>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-principal")?;
    let mut expected = None;
    for (index, bytes) in [b"sealed-v1", b"sealed-v2", b"sealed-v3"]
        .into_iter()
        .enumerate()
    {
        let snapshot = sealed(bytes);
        let revision = store
            .put_service_snapshot(&principal, &snapshot, expected)
            .await
            .ctx("put")?;
        ensure_eq!(
            revision,
            SnapshotRevision(index as u64 + 1),
            "returned revision"
        );
        let read = store
            .get_service_snapshot(&principal)
            .await
            .ctx("read")?
            .ctx("stored snapshot")?;
        ensure_eq!(read.snapshot, snapshot, "stored bytes");
        ensure_eq!(read.revision, revision, "stored revision");
        expected = Some(revision);
    }
    ensure_eq!(
        store
            .journal(0, 10)
            .await
            .ctx("journal")?
            .iter()
            .map(|row| row.sequence)
            .collect::<Vec<_>>(),
        vec![1, 2, 3],
        "three accepted writes, three gapless events"
    );
    Ok(())
}

/// The fence tracks writes, not content: identical bytes still advance the revision, journal,
/// and leave the earlier revision stale.
pub async fn check_identical_bytes_still_advance_the_revision<
    S: ServiceStateStore + EngineArtifactStore,
>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-principal")?;
    let same = sealed(b"sealed-identical");
    ensure_eq!(
        store
            .put_service_snapshot(&principal, &same, None)
            .await
            .ctx("first put")?,
        SnapshotRevision(1),
        "first revision"
    );
    ensure_eq!(
        store
            .put_service_snapshot(&principal, &same, Some(SnapshotRevision(1)))
            .await
            .ctx("identical put")?,
        SnapshotRevision(2),
        "identical bytes advance"
    );
    let read = store
        .get_service_snapshot(&principal)
        .await
        .ctx("read")?
        .ctx("stored snapshot")?;
    ensure_eq!(read.snapshot, same, "stored bytes");
    ensure_eq!(read.revision, SnapshotRevision(2), "stored revision");
    ensure_eq!(
        store.journal(0, 10).await.ctx("journal")?.len(),
        2,
        "each identical write journals"
    );
    ensure_eq!(
        store
            .put_service_snapshot(&principal, &same, Some(SnapshotRevision(1)))
            .await,
        Err(StoreError::RevisionConflict {
            expected: Some(1),
            found: Some(2),
        }),
        "the earlier revision is stale even for unchanged bytes"
    );
    Ok(())
}

/// A stale expectation refuses, names both revisions, and changes neither bytes, revision nor
/// journal.
pub async fn check_stale_expectation_refuses_and_writes_nothing<
    S: ServiceStateStore + EngineArtifactStore,
>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-principal")?;
    store
        .put_service_snapshot(&principal, &sealed(b"sealed-v1"), None)
        .await
        .ctx("first put")?;
    let second = sealed(b"sealed-v2");
    store
        .put_service_snapshot(&principal, &second, Some(SnapshotRevision(1)))
        .await
        .ctx("second put")?;
    let journal_before = store.journal(0, 100).await.ctx("journal")?;
    ensure_eq!(journal_before.len(), 2, "two accepted writes");
    ensure_eq!(
        store
            .put_service_snapshot(
                &principal,
                &sealed(b"sealed-clobber"),
                Some(SnapshotRevision(1))
            )
            .await,
        Err(StoreError::RevisionConflict {
            expected: Some(1),
            found: Some(2),
        }),
        "stale writer"
    );
    let read = store
        .get_service_snapshot(&principal)
        .await
        .ctx("read")?
        .ctx("stored snapshot")?;
    ensure_eq!(read.snapshot, second, "bytes unchanged");
    ensure_eq!(read.revision, SnapshotRevision(2), "revision unchanged");
    ensure_eq!(
        store.journal(0, 100).await.ctx("journal")?,
        journal_before,
        "a refused write journals nothing"
    );
    Ok(())
}

/// `Some(r)` against an absent row and `None` against a present row both refuse without effect.
pub async fn check_existence_expectations_refuse<S: ServiceStateStore + EngineArtifactStore>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-principal")?;
    ensure_eq!(
        store
            .put_service_snapshot(&principal, &sealed(b"sealed-v1"), Some(SnapshotRevision(1)))
            .await,
        Err(StoreError::RevisionConflict {
            expected: Some(1),
            found: None,
        }),
        "a stale writer may not invent the row"
    );
    ensure!(
        store
            .get_service_snapshot(&principal)
            .await
            .ctx("read")?
            .is_none(),
        "no row was invented"
    );
    ensure!(
        store.journal(0, 100).await.ctx("journal")?.is_empty(),
        "nothing journalled"
    );
    let stored = sealed(b"sealed-v1");
    store
        .put_service_snapshot(&principal, &stored, None)
        .await
        .ctx("first put")?;
    ensure_eq!(
        store
            .put_service_snapshot(&principal, &sealed(b"sealed-clobber"), None)
            .await,
        Err(StoreError::RevisionConflict {
            expected: None,
            found: Some(1),
        }),
        "a fresh writer may not clobber an existing row"
    );
    let read = store
        .get_service_snapshot(&principal)
        .await
        .ctx("read")?
        .ctx("stored snapshot")?;
    ensure_eq!(read.snapshot, stored, "bytes unchanged");
    ensure_eq!(read.revision, SnapshotRevision(1), "revision unchanged");
    ensure_eq!(
        store.journal(0, 100).await.ctx("journal")?.len(),
        1,
        "only the accepted write is journalled"
    );
    Ok(())
}
