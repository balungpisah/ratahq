//! The authority head: whole replacement, opaque bytes and the revision fence, all through
//! [`ServiceStateStore::commit_authority`].
//!
//! Every suite here expects an empty store. Authority commits journal nothing (design
//! decision 6), so each suite first seeds the witness tenant's evidence stream with one
//! continuity-roster replacement and then proves every commit, accepted or refused, leaves it
//! exactly as seeded: nothing appended and nothing removed.

use super::support::{
    Ctx, JournalTotals, JournalWitness, Outcome, journal_witness, operator, publish_head, sealed,
    seed_witness_journal,
};
use crate::{EvidenceV2Store, ServiceStateStore, SnapshotRevision, StoreError};

/// The witness tenant's stream and the whole journal's totals.
async fn journal_all<S: EvidenceV2Store + JournalWitness>(
    store: &S,
) -> Result<(Vec<crate::TenantJournalRecord>, JournalTotals), String> {
    journal_witness(store).await
}

/// Seed the witness stream with one row and return the whole witness.
async fn seed<S: EvidenceV2Store + JournalWitness>(
    store: &S,
) -> Result<(Vec<crate::TenantJournalRecord>, JournalTotals), String> {
    seed_witness_journal(store).await?;
    let seeded = journal_all(store).await?;
    ensure_eq!(seeded.1.rows, 1, "the seed is the journal's only row");
    Ok(seeded)
}

/// Opaque bytes (NUL and high bytes included) survive exactly, each commit replaces the head
/// whole without touching the witness journal, and operators never see each other's head.
pub async fn check_service_snapshots_replace_whole_and_journal<
    S: ServiceStateStore + EvidenceV2Store + JournalWitness,
>(
    store: &S,
) -> Outcome {
    let seeded = seed(store).await?;
    let principal = operator("operator-principal")?;
    ensure!(
        store
            .get_service_snapshot(&principal)
            .await
            .ctx("read")?
            .is_none(),
        "no head before the first commit"
    );
    let first = sealed(b"sealed\x00service\xffv1");
    ensure_eq!(
        publish_head(store, &principal, &first, None)
            .await
            .ctx("first commit")?,
        SnapshotRevision(1),
        "first revision"
    );
    let read = store
        .get_service_snapshot(&principal)
        .await
        .ctx("read")?
        .ctx("stored head")?;
    ensure_eq!(read.snapshot, first, "opaque bytes round trip");
    ensure_eq!(read.revision, SnapshotRevision(1), "read revision");
    let second = sealed(b"sealed-service-v2");
    ensure_eq!(
        publish_head(store, &principal, &second, Some(SnapshotRevision(1)))
            .await
            .ctx("second commit")?,
        SnapshotRevision(2),
        "second revision"
    );
    let read = store
        .get_service_snapshot(&principal)
        .await
        .ctx("read")?
        .ctx("stored head")?;
    ensure_eq!(read.snapshot, second, "replaced whole");
    ensure_eq!(read.revision, SnapshotRevision(2), "read revision");
    ensure_eq!(
        journal_all(store).await?,
        seeded,
        "authority commits leave the witness journal unchanged"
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
        publish_head(store, &other, &sealed(b"theirs"), None)
            .await
            .ctx("other commit")?,
        SnapshotRevision(1),
        "another operator starts at revision 1"
    );
    ensure_eq!(
        store
            .get_service_snapshot(&principal)
            .await
            .ctx("read")?
            .ctx("stored head")?
            .snapshot,
        second,
        "another operator's commit leaves this head alone"
    );
    ensure_eq!(
        store
            .get_service_snapshot(&other)
            .await
            .ctx("other read")?
            .ctx("other head")?
            .snapshot,
        sealed(b"theirs"),
        "other operator's head"
    );
    ensure_eq!(
        journal_all(store).await?,
        seeded,
        "another operator's commit leaves the journal unchanged too"
    );
    Ok(())
}

/// An empty head refuses before storage: no row and no journal event.
pub async fn check_empty_service_snapshots_are_refused<
    S: ServiceStateStore + EvidenceV2Store + JournalWitness,
>(
    store: &S,
) -> Outcome {
    let seeded = seed(store).await?;
    let principal = operator("operator-principal")?;
    let refused = publish_head(store, &principal, &sealed(b""), None).await;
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
    ensure_eq!(
        journal_all(store).await?,
        seeded,
        "a refused snapshot journals nothing"
    );
    Ok(())
}

/// A correct expectation advances the revision by exactly one, and no accepted commit touches
/// the witness journal.
pub async fn check_service_snapshot_revisions_start_at_one_and_advance<
    S: ServiceStateStore + EvidenceV2Store + JournalWitness,
>(
    store: &S,
) -> Outcome {
    let seeded = seed(store).await?;
    let principal = operator("operator-principal")?;
    let mut expected = None;
    for (index, bytes) in [b"sealed-v1", b"sealed-v2", b"sealed-v3"]
        .into_iter()
        .enumerate()
    {
        let snapshot = sealed(bytes);
        let revision = publish_head(store, &principal, &snapshot, expected)
            .await
            .ctx("commit")?;
        ensure_eq!(
            revision,
            SnapshotRevision(index as u64 + 1),
            "returned revision"
        );
        let read = store
            .get_service_snapshot(&principal)
            .await
            .ctx("read")?
            .ctx("stored head")?;
        ensure_eq!(read.snapshot, snapshot, "stored bytes");
        ensure_eq!(read.revision, revision, "stored revision");
        ensure_eq!(
            journal_all(store).await?,
            seeded,
            "an accepted authority commit leaves the journal unchanged"
        );
        expected = Some(revision);
    }
    Ok(())
}

/// The fence tracks writes, not content: identical bytes still advance the revision and leave
/// the earlier revision stale, with the journal untouched throughout.
pub async fn check_identical_bytes_still_advance_the_revision<
    S: ServiceStateStore + EvidenceV2Store + JournalWitness,
>(
    store: &S,
) -> Outcome {
    let seeded = seed(store).await?;
    let principal = operator("operator-principal")?;
    let same = sealed(b"sealed-identical");
    ensure_eq!(
        publish_head(store, &principal, &same, None)
            .await
            .ctx("first commit")?,
        SnapshotRevision(1),
        "first revision"
    );
    ensure_eq!(
        publish_head(store, &principal, &same, Some(SnapshotRevision(1)))
            .await
            .ctx("identical commit")?,
        SnapshotRevision(2),
        "identical bytes advance"
    );
    let read = store
        .get_service_snapshot(&principal)
        .await
        .ctx("read")?
        .ctx("stored head")?;
    ensure_eq!(read.snapshot, same, "stored bytes");
    ensure_eq!(read.revision, SnapshotRevision(2), "stored revision");
    ensure_eq!(
        journal_all(store).await?,
        seeded,
        "identical authority commits leave the journal unchanged"
    );
    ensure_eq!(
        publish_head(store, &principal, &same, Some(SnapshotRevision(1))).await,
        Err(StoreError::RevisionConflict {
            expected: Some(1),
            found: Some(2),
        }),
        "the earlier revision is stale even for unchanged bytes"
    );
    let read = store
        .get_service_snapshot(&principal)
        .await
        .ctx("read")?
        .ctx("stored head")?;
    ensure_eq!(
        read.revision,
        SnapshotRevision(2),
        "the refusal wrote nothing"
    );
    ensure_eq!(
        journal_all(store).await?,
        seeded,
        "a refused commit leaves the journal unchanged"
    );
    Ok(())
}

/// A stale expectation refuses, names both revisions, and changes neither bytes, revision nor
/// journal.
pub async fn check_stale_expectation_refuses_and_writes_nothing<
    S: ServiceStateStore + EvidenceV2Store + JournalWitness,
>(
    store: &S,
) -> Outcome {
    let seeded = seed(store).await?;
    let principal = operator("operator-principal")?;
    publish_head(store, &principal, &sealed(b"sealed-v1"), None)
        .await
        .ctx("first commit")?;
    let second = sealed(b"sealed-v2");
    publish_head(store, &principal, &second, Some(SnapshotRevision(1)))
        .await
        .ctx("second commit")?;
    let journal_before = journal_all(store).await?;
    ensure_eq!(
        &journal_before,
        &seeded,
        "two accepted authority commits journal nothing"
    );
    ensure_eq!(
        publish_head(
            store,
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
        .ctx("stored head")?;
    ensure_eq!(read.snapshot, second, "bytes unchanged");
    ensure_eq!(read.revision, SnapshotRevision(2), "revision unchanged");
    ensure_eq!(
        journal_all(store).await?,
        journal_before,
        "a refused write journals nothing"
    );
    Ok(())
}

/// `Some(r)` against an absent row and `None` against a present row both refuse without effect.
pub async fn check_existence_expectations_refuse<
    S: ServiceStateStore + EvidenceV2Store + JournalWitness,
>(
    store: &S,
) -> Outcome {
    let seeded = seed(store).await?;
    let principal = operator("operator-principal")?;
    ensure_eq!(
        publish_head(
            store,
            &principal,
            &sealed(b"sealed-v1"),
            Some(SnapshotRevision(1))
        )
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
    ensure_eq!(journal_all(store).await?, seeded, "nothing journalled");
    let stored = sealed(b"sealed-v1");
    publish_head(store, &principal, &stored, None)
        .await
        .ctx("first commit")?;
    ensure_eq!(
        publish_head(store, &principal, &sealed(b"sealed-clobber"), None).await,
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
        .ctx("stored head")?;
    ensure_eq!(read.snapshot, stored, "bytes unchanged");
    ensure_eq!(read.revision, SnapshotRevision(1), "revision unchanged");
    ensure_eq!(
        journal_all(store).await?,
        seeded,
        "neither the accepted commit nor the refusals journal anything"
    );
    Ok(())
}
