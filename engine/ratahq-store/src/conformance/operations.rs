//! Atomic service operations: replay, fences, operation identifiers, retention and the
//! contribution ledger that rides with each commit.

use ratahq_engine::OperatorPrincipal;

use super::support::{
    Ctx, Outcome, WITNESS_TENANT, commit_operation, commit_operation_with_history, history_event,
    operation, operator, projection_query, publish_head, record, sealed, tenant_journal_all,
    workload, write,
};
use crate::{
    AtomicServiceOperationOutcome, AuthorityStartProbe, BusinessEventKind, BusinessHistoryWrite,
    ContributionChainHead, ContributionRecordKind, MAX_OPERATION_HISTORY_BACKFILL_PAGE,
    MAX_OPERATION_PURGE_PER_COMMIT, MAX_STORE_KEY_BYTES, OperationRecord,
    RegistrationArchiveRecord, SnapshotRevision, Store, StoreError, TenantJournalRecord,
    contribution_chain_genesis_sha256, contribution_chain_step_sha256, contribution_record_sha256,
};

/// What a refused or replayed commit must leave alone besides the head and the ledger: the
/// witness tenant's evidence stream (authority commits journal nothing) and the operator's
/// start probe (no receipt and no history row lands).
async fn untouched<S: Store>(
    store: &S,
    principal: &OperatorPrincipal,
) -> Result<(Vec<TenantJournalRecord>, AuthorityStartProbe), String> {
    Ok((
        tenant_journal_all(store, WITNESS_TENANT).await?,
        store
            .authority_start_probe(principal)
            .await
            .ctx("start probe")?,
    ))
}

fn committed(outcome: &AtomicServiceOperationOutcome, revision: u64) -> bool {
    matches!(outcome, AtomicServiceOperationOutcome::Committed { revision: found } if found.0 == revision)
}

/// The first commit binds the key and appends the ledger; an exact repeat is `Existing` with
/// the original revision and writes nothing; a stale ledger count refuses without effect; a
/// different meaning under the key is an idempotency conflict; repeated claim keys append a
/// new version rather than replacing the old one.
pub async fn check_atomic_records_are_fenced_exact_and_replay_safe<S: Store>(store: &S) -> Outcome {
    let principal = operator("operator-principal")?;
    let initial = sealed(b"complete-service-state");
    ensure_eq!(
        publish_head(store, &principal, &initial, None)
            .await
            .ctx("genesis")?,
        SnapshotRevision(1),
        "genesis revision"
    );
    let first = operation("idem-1", "operation.1", 'b', 100);
    let candidate = sealed(b"complete-service-v2");
    let records = [
        record(
            ContributionRecordKind::Claim,
            "tenant\u{1f}application\u{1f}claim-1",
            "tenant\u{1f}application\u{1f}subject",
            b"claim-bytes",
        ),
        record(
            ContributionRecordKind::Event,
            "tenant\u{1f}application\u{1f}event-1",
            "tenant\u{1f}application\u{1f}claim-1",
            b"event-bytes",
        ),
    ];
    let outcomes = [
        commit_operation(
            store,
            &principal,
            write(&candidate, 1, &first, 0, &records, 0),
        )
        .await
        .ctx("first commit")?,
        commit_operation(
            store,
            &principal,
            write(&candidate, 1, &first, 0, &records, 0),
        )
        .await
        .ctx("repeat commit")?,
    ];
    ensure!(
        committed(&outcomes[0], 2),
        "the first commit publishes revision 2: {:?}",
        outcomes[0]
    );
    ensure!(
        matches!(&outcomes[1], AtomicServiceOperationOutcome::Existing { revision: SnapshotRevision(2), operation } if **operation == first),
        "the exact repeat is Existing at revision 2: {:?}",
        outcomes[1]
    );
    let rows = store
        .list_contribution_records(&principal)
        .await
        .ctx("ledger")?;
    ensure_eq!(
        rows.iter().map(|row| row.sequence).collect::<Vec<_>>(),
        vec![1, 2],
        "ledger sequences"
    );
    for (row, source) in rows.iter().zip(&records) {
        ensure_eq!(row.kind, source.kind, "row kind");
        ensure_eq!(row.record_key, source.record_key, "row key");
        ensure_eq!(row.record_bytes, source.record_bytes, "row bytes");
    }
    let committed_snapshot = store
        .get_service_snapshot(&principal)
        .await
        .ctx("snapshot")?;
    let journal = untouched(store, &principal).await?;

    let mut stale = first.clone();
    stale.key.idempotency_key = "stale-count".to_owned();
    stale.operation_id = "operation.claim-update".to_owned();
    ensure_eq!(
        commit_operation(
            store,
            &principal,
            write(&initial, 2, &stale, 100, &records, 0)
        )
        .await,
        Err(StoreError::RevisionConflict {
            expected: Some(0),
            found: Some(2),
        }),
        "a stale ledger count refuses"
    );
    ensure!(
        store
            .get_operation(&principal, &stale.key)
            .await
            .ctx("stale read")?
            .is_none(),
        "the refused operation is not bound"
    );
    ensure_eq!(
        store
            .get_service_snapshot(&principal)
            .await
            .ctx("snapshot")?,
        committed_snapshot,
        "snapshot unchanged"
    );
    ensure_eq!(
        store
            .list_contribution_records(&principal)
            .await
            .ctx("ledger")?,
        rows,
        "ledger unchanged"
    );
    ensure_eq!(
        untouched(store, &principal).await?,
        journal,
        "journal and probe unchanged"
    );

    let replay = commit_operation(
        store,
        &principal,
        write(&initial, 1, &first, 100, &records, 0),
    )
    .await
    .ctx("replay")?;
    ensure!(
        matches!(replay, AtomicServiceOperationOutcome::Existing { .. }),
        "replay beats stale fences: {replay:?}"
    );
    ensure_eq!(
        store
            .get_service_snapshot(&principal)
            .await
            .ctx("snapshot")?,
        committed_snapshot,
        "replay writes no snapshot"
    );
    ensure_eq!(
        store
            .get_operation(&principal, &first.key)
            .await
            .ctx("operation read")?,
        Some(first.clone()),
        "the original operation stays bound"
    );
    ensure_eq!(
        store
            .list_contribution_records(&principal)
            .await
            .ctx("ledger")?,
        rows,
        "replay writes no ledger rows"
    );
    ensure_eq!(
        untouched(store, &principal).await?,
        journal,
        "replay journals nothing"
    );

    let mut conflict = first.clone();
    conflict.semantic_fingerprint_sha256 = super::support::digest('c');
    let refused = commit_operation(
        store,
        &principal,
        write(&candidate, 1, &conflict, 0, &[], 2),
    )
    .await;
    ensure!(
        matches!(refused, Err(StoreError::IdempotencyConflict { .. })),
        "different meaning under one key: {refused:?}"
    );
    ensure_eq!(
        store
            .get_operation(&principal, &first.key)
            .await
            .ctx("operation read")?,
        Some(first.clone()),
        "the conflict leaves the original binding"
    );

    let updated = [crate::ContributionRecordWrite {
        record_bytes: b"claim-updated".to_vec(),
        ..records[0].clone()
    }];
    let outcome = commit_operation(
        store,
        &principal,
        write(&candidate, 2, &stale, 0, &updated, 2),
    )
    .await
    .ctx("claim update")?;
    ensure!(committed(&outcome, 3), "claim update commits: {outcome:?}");
    let updated_rows = store
        .list_contribution_records(&principal)
        .await
        .ctx("ledger")?;
    ensure_eq!(&updated_rows[..2], rows.as_slice(), "earlier versions kept");
    ensure_eq!(updated_rows.len(), 3, "a repeated key appends");
    ensure_eq!(updated_rows[2].sequence, 3, "appended sequence");
    ensure_eq!(
        updated_rows[2].record_bytes,
        updated[0].record_bytes,
        "appended bytes"
    );
    Ok(())
}

/// Indexed contribution reads select the latest version per key, the first row per scope,
/// the chain head over every row, and stay inside their operator. A record key that is not a
/// valid contribution key refuses the whole commit.
pub async fn check_contribution_reads_select_scope_versions<S: Store>(store: &S) -> Outcome {
    let principal = operator("read-scopes")?;
    let snapshot = sealed(b"sealed");
    publish_head(store, &principal, &snapshot, None)
        .await
        .ctx("genesis")?;
    ensure!(
        store
            .contribution_chain_head(&principal)
            .await
            .ctx("empty head")?
            .is_none(),
        "an empty ledger has no head"
    );
    let first = operation("first", "first", 'a', 100);
    let records = [
        record(ContributionRecordKind::Claim, "zeta", "subject", b"zeta-v1"),
        record(
            ContributionRecordKind::Claim,
            "alpha",
            "subject",
            b"alpha-v1",
        ),
        record(ContributionRecordKind::Event, "event", "subject", b"event"),
        record(
            ContributionRecordKind::Claim,
            "beta",
            "other-subject",
            b"beta",
        ),
    ];
    commit_operation(
        store,
        &principal,
        write(&snapshot, 1, &first, 0, &records, 0),
    )
    .await
    .ctx("first commit")?;
    let second = operation("second", "second", 'b', 100);
    let update = [record(
        ContributionRecordKind::Claim,
        "zeta",
        "subject",
        b"zeta-v2",
    )];
    commit_operation(
        store,
        &principal,
        write(&snapshot, 2, &second, 0, &update, 4),
    )
    .await
    .ctx("second commit")?;
    let rows = store
        .list_contribution_records(&principal)
        .await
        .ctx("ledger")?;
    let expected_head = records.iter().chain(update.iter()).fold(
        contribution_chain_genesis_sha256(),
        |head, row| {
            contribution_chain_step_sha256(
                &head,
                row.kind,
                &row.record_key,
                &contribution_record_sha256(&row.record_bytes),
            )
        },
    );
    ensure_eq!(
        store
            .contribution_chain_head(&principal)
            .await
            .ctx("head")?,
        Some(ContributionChainHead {
            sequence: 5,
            chain_sha256: expected_head,
        }),
        "chain head over every row"
    );
    ensure_eq!(
        store
            .latest_contribution_record(&principal, ContributionRecordKind::Claim, "zeta")
            .await
            .ctx("latest")?,
        Some(rows[4].clone()),
        "latest version of a repeated key"
    );
    ensure_eq!(
        store
            .first_contribution_record_in_scope(
                &principal,
                ContributionRecordKind::Claim,
                "subject"
            )
            .await
            .ctx("first in scope")?,
        Some(rows[0].clone()),
        "first row of a scope"
    );
    ensure_eq!(
        store
            .contribution_projection(&principal, &projection_query("subject"))
            .await
            .ctx("projection")?
            .records,
        vec![rows[1].clone(), rows[4].clone()],
        "projection lists latest claim versions by key"
    );
    ensure!(
        store
            .latest_contribution_record(&principal, ContributionRecordKind::Claim, "missing")
            .await
            .ctx("missing latest")?
            .is_none(),
        "missing key"
    );
    ensure!(
        store
            .first_contribution_record_in_scope(
                &principal,
                ContributionRecordKind::Claim,
                "missing"
            )
            .await
            .ctx("missing scope")?
            .is_none(),
        "missing scope"
    );
    let empty = store
        .contribution_projection(&principal, &projection_query("missing"))
        .await
        .ctx("empty projection")?;
    ensure_eq!(
        empty,
        crate::ContributionProjectionPage {
            snapshot_revision: Some(SnapshotRevision(3)),
            ..crate::ContributionProjectionPage::default()
        },
        "an empty selection still reports its snapshot revision"
    );
    ensure!(
        store
            .latest_contribution_record(
                &operator("other-operator")?,
                ContributionRecordKind::Claim,
                "zeta"
            )
            .await
            .ctx("other operator")?
            .is_none(),
        "reads stay inside their operator"
    );
    let third = operation("invalid-scope", "invalid-scope", 'c', 100);
    let invalid = [record(
        ContributionRecordKind::Claim,
        "valid",
        "bad\nscope",
        b"bytes",
    )];
    let refused = commit_operation(
        store,
        &principal,
        write(&snapshot, 3, &third, 0, &invalid, 5),
    )
    .await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "a control character in a scope key refuses: {refused:?}"
    );
    Ok(())
}

/// The contract binds a `(kind, record_key)` to the scope of its first version: a later
/// version, in a later commit or the same batch, under another scope refuses the whole commit.
pub async fn check_record_key_is_bound_to_one_scope<S: Store>(store: &S) -> Outcome {
    const KEY: &str = "tenant\u{1f}application\u{1f}claim";
    const SCOPE: &str = "tenant\u{1f}application\u{1f}subject";
    const OTHER: &str = "tenant\u{1f}application\u{1f}other-subject";
    let principal = operator("operator-record-scope")?;
    let snapshot = sealed(b"record-scope");
    publish_head(store, &principal, &snapshot, None)
        .await
        .ctx("genesis")?;
    let first = operation("scope-1", "scope-1", 'a', 100);
    commit_operation(
        store,
        &principal,
        write(
            &snapshot,
            1,
            &first,
            0,
            &[record(ContributionRecordKind::Claim, KEY, SCOPE, b"v1")],
            0,
        ),
    )
    .await
    .ctx("first version")?;
    let before = (
        store
            .get_service_snapshot(&principal)
            .await
            .ctx("snapshot")?,
        store
            .list_contribution_records(&principal)
            .await
            .ctx("ledger")?,
        untouched(store, &principal).await?,
    );
    let moved = operation("scope-2", "scope-2", 'b', 100);
    let refused = commit_operation(
        store,
        &principal,
        write(
            &snapshot,
            2,
            &moved,
            0,
            &[record(ContributionRecordKind::Claim, KEY, OTHER, b"v2")],
            1,
        ),
    )
    .await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "a stored claim key may not move to another scope: {refused:?}"
    );
    let batch = [
        record(
            ContributionRecordKind::Claim,
            "tenant\u{1f}application\u{1f}batch",
            SCOPE,
            b"left",
        ),
        record(
            ContributionRecordKind::Claim,
            "tenant\u{1f}application\u{1f}batch",
            OTHER,
            b"right",
        ),
    ];
    let refused =
        commit_operation(store, &principal, write(&snapshot, 2, &moved, 0, &batch, 1)).await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "one batch may not bind a key to two scopes: {refused:?}"
    );
    ensure!(
        store
            .get_operation(&principal, &moved.key)
            .await
            .ctx("refused operation")?
            .is_none(),
        "refused commits bind no operation"
    );
    ensure_eq!(
        (
            store
                .get_service_snapshot(&principal)
                .await
                .ctx("snapshot")?,
            store
                .list_contribution_records(&principal)
                .await
                .ctx("ledger")?,
            untouched(store, &principal).await?,
        ),
        before,
        "refused commits write nothing"
    );
    let accepted = [
        record(ContributionRecordKind::Claim, KEY, SCOPE, b"v2"),
        record(ContributionRecordKind::Event, KEY, KEY, b"event"),
    ];
    let outcome = commit_operation(
        store,
        &principal,
        write(&snapshot, 2, &moved, 0, &accepted, 1),
    )
    .await
    .ctx("same-scope version and same-key event")?;
    ensure!(
        committed(&outcome, 3),
        "a new version in the same scope, and an event under the same key, commit: {outcome:?}"
    );
    let mut query = projection_query(SCOPE);
    query.scope_keys.push(OTHER.to_owned());
    let page = store
        .contribution_projection(&principal, &query)
        .await
        .ctx("projection")?;
    ensure_eq!(
        page.records
            .iter()
            .map(|row| (row.record_key.as_str(), row.record_bytes.as_slice()))
            .collect::<Vec<_>>(),
        vec![(KEY, b"v2".as_slice())],
        "the key's latest version, once, across both scopes"
    );
    Ok(())
}

/// Operation keys and identifiers are operator-partitioned, exact (opaque result bytes,
/// NUL included) and unique per operator; expiry releases both on a later commit.
pub async fn check_operations_are_operator_partitioned_and_pruned<S: Store>(store: &S) -> Outcome {
    let operator_a = operator("operator-a")?;
    let operator_b = operator("operator-b")?;
    let initial = sealed(b"initial");
    for principal in [&operator_a, &operator_b] {
        ensure_eq!(
            publish_head(store, principal, &initial, None)
                .await
                .ctx("genesis")?,
            SnapshotRevision(1),
            "genesis revision"
        );
    }
    let operation_a = OperationRecord {
        result_bytes: b"exact-result\0bytes".to_vec(),
        ..operation("same-key", "operation.a", 'a', 10)
    };
    let operation_b = OperationRecord {
        result_bytes: b"result-b".to_vec(),
        ..operation("same-key", "operation.b", 'b', 20)
    };
    let candidate = sealed(b"candidate");
    commit_operation(
        store,
        &operator_a,
        write(&candidate, 1, &operation_a, 0, &[], 0),
    )
    .await
    .ctx("operator a commit")?;
    commit_operation(
        store,
        &operator_b,
        write(&candidate, 1, &operation_b, 1_000, &[], 0),
    )
    .await
    .ctx("operator b commit")?;
    ensure_eq!(
        store
            .get_operation(&operator_a, &operation_a.key)
            .await
            .ctx("a by key")?,
        Some(operation_a.clone()),
        "operator a key"
    );
    ensure_eq!(
        store
            .get_operation(&operator_b, &operation_a.key)
            .await
            .ctx("b by key")?,
        Some(operation_b.clone()),
        "operator b holds its own row under the same key"
    );
    ensure_eq!(
        store
            .get_operation_by_id(&operator_a, &operation_a.operation_id)
            .await
            .ctx("a by id")?,
        Some(operation_a.clone()),
        "operator a id"
    );
    ensure!(
        store
            .get_operation_by_id(&operator_a, "unknown")
            .await
            .ctx("unknown id")?
            .is_none(),
        "unknown id"
    );
    ensure!(
        store
            .get_operation_by_id(&operator_b, &operation_a.operation_id)
            .await
            .ctx("cross-operator id")?
            .is_none(),
        "identifiers are operator-partitioned"
    );
    for invalid in ["", "bad\0id", &"x".repeat(MAX_STORE_KEY_BYTES + 1)] {
        let refused = store.get_operation_by_id(&operator_a, invalid).await;
        ensure!(
            matches!(refused, Err(StoreError::RecordRefused { .. })),
            "invalid id {invalid:?}: {refused:?}"
        );
    }
    let mut duplicate = operation_a.clone();
    duplicate.key.idempotency_key = "different-key-same-id".to_owned();
    let snapshot_before = store
        .get_service_snapshot(&operator_a)
        .await
        .ctx("snapshot")?;
    let journal_before = untouched(store, &operator_a).await?;
    let refused = commit_operation(
        store,
        &operator_a,
        write(&sealed(b"must-not-commit"), 2, &duplicate, 0, &[], 0),
    )
    .await;
    ensure!(
        matches!(refused, Err(StoreError::RecordRefused { .. })),
        "an id may name only one retained key: {refused:?}"
    );
    ensure_eq!(
        store
            .get_service_snapshot(&operator_a)
            .await
            .ctx("snapshot")?,
        snapshot_before,
        "refusal leaves the snapshot"
    );
    ensure!(
        store
            .get_operation(&operator_a, &duplicate.key)
            .await
            .ctx("duplicate key")?
            .is_none(),
        "refusal binds no key"
    );
    ensure_eq!(
        store
            .get_operation_by_id(&operator_a, &operation_a.operation_id)
            .await
            .ctx("a by id")?,
        Some(operation_a.clone()),
        "the original binding stays"
    );
    ensure_eq!(
        untouched(store, &operator_a).await?,
        journal_before,
        "refusal journals nothing"
    );
    let newer = OperationRecord {
        result_bytes: b"result-new".to_vec(),
        ..operation("new-key", "operation.a.new", 'c', 200)
    };
    commit_operation(
        store,
        &operator_a,
        write(&sealed(b"candidate-2"), 2, &newer, 100, &[], 0),
    )
    .await
    .ctx("newer commit")?;
    ensure!(
        store
            .get_operation(&operator_a, &operation_a.key)
            .await
            .ctx("expired key")?
            .is_none(),
        "the expired key is pruned by the operator's own commit"
    );
    ensure!(
        store
            .get_operation_by_id(&operator_a, &operation_a.operation_id)
            .await
            .ctx("expired id")?
            .is_none(),
        "the expired id is pruned"
    );
    ensure_eq!(
        store
            .get_operation_by_id(&operator_a, &newer.operation_id)
            .await
            .ctx("newer id")?,
        Some(newer),
        "the newer operation is bound"
    );
    ensure_eq!(
        store
            .get_operation(&operator_b, &operation_a.key)
            .await
            .ctx("b by key")?,
        Some(operation_b),
        "another operator's commit never prunes this operator"
    );
    Ok(())
}

/// One commit purges at most [`MAX_OPERATION_PURGE_PER_COMMIT`] expired rows, oldest first;
/// expiry releases an identifier on the very next commit; later commits drain the rest.
pub async fn check_operation_purge_is_capped_oldest_first_and_releases_ids_eagerly<S: Store>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-purge-cap")?;
    let candidate = sealed(b"candidate");
    publish_head(store, &principal, &candidate, None)
        .await
        .ctx("genesis")?;
    let operation_at = |index: usize, created_at: u64| {
        operation(
            &format!("key-{index}"),
            &format!("operation-{index}"),
            'a',
            created_at,
        )
    };
    let backlog = MAX_OPERATION_PURGE_PER_COMMIT + 5;
    let mut revision = 1;
    for index in 0..backlog {
        let outcome = commit_operation(
            store,
            &principal,
            write(
                &candidate,
                revision,
                &operation_at(index, 100 + index as u64),
                0,
                &[],
                0,
            ),
        )
        .await
        .ctx("backlog commit")?;
        ensure!(
            committed(&outcome, revision + 1),
            "fresh key committed: {outcome:?}"
        );
        revision += 1;
    }
    commit_operation(
        store,
        &principal,
        write(
            &candidate,
            revision,
            &operation_at(backlog, 10_000),
            5_000,
            &[],
            0,
        ),
    )
    .await
    .ctx("drain commit")?;
    revision += 1;
    for index in 0..MAX_OPERATION_PURGE_PER_COMMIT {
        ensure!(
            store
                .get_operation(&principal, &operation_at(index, 0).key)
                .await
                .ctx("purged read")?
                .is_none(),
            "expired row {index} below the purge cap must be gone"
        );
    }
    for index in MAX_OPERATION_PURGE_PER_COMMIT..backlog {
        ensure!(
            store
                .get_operation(&principal, &operation_at(index, 0).key)
                .await
                .ctx("lingering read")?
                .is_some(),
            "expired row {index} above the purge cap must stay readable"
        );
    }
    let lingering = backlog - 1;
    let rebound = OperationRecord {
        result_bytes: b"rebound".to_vec(),
        ..operation(
            "key-rebound",
            &format!("operation-{lingering}"),
            'b',
            10_000,
        )
    };
    commit_operation(
        store,
        &principal,
        write(&candidate, revision, &rebound, 5_000, &[], 0),
    )
    .await
    .ctx("rebind commit")?;
    revision += 1;
    ensure!(
        store
            .get_operation(&principal, &operation_at(lingering, 0).key)
            .await
            .ctx("released read")?
            .is_none(),
        "rebinding an expired id releases its lingering row"
    );
    ensure_eq!(
        store
            .get_operation_by_id(&principal, &rebound.operation_id)
            .await
            .ctx("rebound id")?,
        Some(rebound.clone()),
        "the id names the new key"
    );
    let last = operation_at(backlog + 1, 10_000);
    commit_operation(
        store,
        &principal,
        write(&candidate, revision, &last, 5_000, &[], 0),
    )
    .await
    .ctx("final commit")?;
    for index in MAX_OPERATION_PURGE_PER_COMMIT..lingering {
        ensure!(
            store
                .get_operation(&principal, &operation_at(index, 0).key)
                .await
                .ctx("drained read")?
                .is_none(),
            "expired row {index} must drain on a later commit"
        );
    }
    ensure_eq!(
        store
            .get_operation(&principal, &rebound.key)
            .await
            .ctx("rebound key")?,
        Some(rebound),
        "rebound row retained"
    );
    ensure_eq!(
        store
            .get_operation(&principal, &last.key)
            .await
            .ctx("last key")?,
        Some(last),
        "last row retained"
    );
    Ok(())
}

/// A key whose row is past the horizon neither replays nor conflicts: new meaning commits
/// fresh, and the exact old meaning meets the revision fence like any new operation.
pub async fn check_expired_operation_key_neither_replays_nor_conflicts<S: Store>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-expired-key")?;
    let snapshot = sealed(b"candidate");
    publish_head(store, &principal, &snapshot, None)
        .await
        .ctx("genesis")?;
    let original = operation("key-reused", "operation.original", 'a', 100);
    commit_operation(store, &principal, write(&snapshot, 1, &original, 0, &[], 0))
        .await
        .ctx("original commit")?;
    let reused = OperationRecord {
        operation_id: "operation.reused".to_owned(),
        semantic_fingerprint_sha256: super::support::digest('c'),
        created_at_unix_seconds: 10_000,
        result_bytes: b"reused".to_vec(),
        ..original.clone()
    };
    let outcome = commit_operation(
        store,
        &principal,
        write(&snapshot, 2, &reused, 5_000, &[], 0),
    )
    .await
    .ctx("reuse commit")?;
    ensure!(
        committed(&outcome, 3),
        "new meaning past the horizon commits fresh: {outcome:?}"
    );
    ensure_eq!(
        store
            .get_operation(&principal, &original.key)
            .await
            .ctx("key read")?,
        Some(reused.clone()),
        "the key names the new row"
    );
    ensure!(
        store
            .get_operation_by_id(&principal, &original.operation_id)
            .await
            .ctx("old id")?
            .is_none(),
        "the expired id is released"
    );
    let replay = commit_operation(
        store,
        &principal,
        write(&snapshot, 1, &reused, 20_000, &[], 0),
    )
    .await;
    ensure!(
        matches!(replay, Err(StoreError::RevisionConflict { .. })),
        "an expired exact repeat meets the fence: {replay:?}"
    );
    Ok(())
}

/// Exact replay is resolved from the committed key and fingerprint alone: the incoming
/// operation id and stale fences cannot change it, and it releases no unrelated expired id.
pub async fn check_replay_does_not_release_an_unrelated_expired_operation_id<S: Store>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-replay-retention")?;
    let snapshot = sealed(b"candidate");
    publish_head(store, &principal, &snapshot, None)
        .await
        .ctx("genesis")?;
    let expired = operation("idem-1", "operation.1", 'b', 100);
    let active = OperationRecord {
        key: crate::OperationKey {
            idempotency_key: "active-key".to_owned(),
            ..expired.key.clone()
        },
        operation_id: "operation.active".to_owned(),
        created_at_unix_seconds: 10_000,
        ..expired.clone()
    };
    for (index, row) in [&expired, &active].into_iter().enumerate() {
        commit_operation(
            store,
            &principal,
            write(&snapshot, index as u64 + 1, row, 0, &[], 0),
        )
        .await
        .ctx("seed commit")?;
    }
    let head_before = store
        .tenant_journal_head(WITNESS_TENANT)
        .await
        .ctx("journal head")?;
    // Authority commits do not journal, so the journal head alone cannot witness "no write":
    // the stored head (bytes and revision) and the start probe (receipt and history
    // revisions) are read before and after as well.
    let service_head_before = store
        .get_service_snapshot(&principal)
        .await
        .ctx("service head before")?;
    let probe_before = store
        .authority_start_probe(&principal)
        .await
        .ctx("probe before")?;
    let replay = OperationRecord {
        operation_id: expired.operation_id.clone(),
        ..active.clone()
    };
    let outcome = commit_operation(
        store,
        &principal,
        write(&snapshot, 99, &replay, 5_000, &[], 99),
    )
    .await
    .ctx("replay")?;
    ensure!(
        matches!(&outcome, AtomicServiceOperationOutcome::Existing { revision: SnapshotRevision(3), operation } if **operation == active),
        "exact replay returns the committed row: {outcome:?}"
    );
    ensure_eq!(
        store
            .get_operation_by_id(&principal, &expired.operation_id)
            .await
            .ctx("expired id")?,
        Some(expired.clone()),
        "replay releases no unrelated expired id"
    );
    ensure_eq!(
        store
            .tenant_journal_head(WITNESS_TENANT)
            .await
            .ctx("journal head")?,
        head_before,
        "replay journals nothing"
    );
    ensure_eq!(
        store
            .get_service_snapshot(&principal)
            .await
            .ctx("service head after")?,
        service_head_before,
        "replay leaves the head bytes and revision unchanged"
    );
    ensure_eq!(
        store
            .authority_start_probe(&principal)
            .await
            .ctx("probe after")?,
        probe_before,
        "replay writes no receipt and no history"
    );
    let fresh = OperationRecord {
        key: crate::OperationKey {
            idempotency_key: "fresh-key".to_owned(),
            ..active.key.clone()
        },
        operation_id: expired.operation_id.clone(),
        ..active.clone()
    };
    let outcome = commit_operation(
        store,
        &principal,
        write(&snapshot, 3, &fresh, 5_000, &[], 0),
    )
    .await
    .ctx("fresh commit")?;
    ensure!(
        committed(&outcome, 4),
        "a fresh key reclaims the expired id: {outcome:?}"
    );
    ensure!(
        store
            .get_operation(&principal, &expired.key)
            .await
            .ctx("expired key")?
            .is_none(),
        "the reclaimed id's old row is released"
    );
    ensure_eq!(
        store
            .get_operation_by_id(&principal, &fresh.operation_id)
            .await
            .ctx("fresh id")?,
        Some(fresh),
        "fresh binding"
    );
    ensure_eq!(
        store
            .get_operation_by_id(&principal, &active.operation_id)
            .await
            .ctx("active id")?,
        Some(active),
        "unrelated retained binding"
    );
    Ok(())
}

/// Replay is decided before any history or archive preflight: an exact repeat that carries the
/// already committed history event and filing archive is `Existing` and writes nothing.
pub async fn check_replay_precedes_history_and_archive_preflight<S: Store>(store: &S) -> Outcome {
    let principal = operator("operator-replay-order")?;
    let snapshot = sealed(b"replay-order");
    publish_head(store, &principal, &snapshot, None)
        .await
        .ctx("genesis")?;
    let scope = workload("client.one", "application.one", "tenant.one");
    let event = history_event(
        "replay-order-event",
        scope.clone(),
        100,
        BusinessEventKind::ClaimSubmitted,
    );
    let filing = RegistrationArchiveRecord {
        operator_principal: principal.to_string(),
        scope_tenant_id: Some("tenant.one".to_owned()),
        request_id: "request.replay-order".to_owned(),
        application_id: "application.replay-order".to_owned(),
        key_id: "key.replay-order".to_owned(),
        verifying_key: [7; 32],
        contact: "applicant@example.test".to_owned(),
        subjects: vec!["subject.replay-order".to_owned()],
        filed_at_unix_seconds: 100,
        pending_expires_at_unix_seconds: 200,
        retention_deadline_unix_seconds: u64::from(u32::MAX),
        provenance: "atomic-operation".to_owned(),
        coverage_revision: 0,
        decision: None,
    };
    let with_history = operation("replay-history", "replay-history", 'a', 100);
    let history = BusinessHistoryWrite {
        events: vec![event.clone()],
        retention_before_unix_seconds: 0,
        registration_archive: None,
    };
    let outcome = commit_operation_with_history(
        store,
        &principal,
        write(&snapshot, 1, &with_history, 0, &[], 0),
        &history,
    )
    .await
    .ctx("history commit")?;
    ensure!(committed(&outcome, 2), "history commit: {outcome:?}");
    let with_filing = operation("replay-filing", "replay-filing", 'b', 100);
    let filing_history = BusinessHistoryWrite {
        events: Vec::new(),
        retention_before_unix_seconds: 0,
        registration_archive: Some(filing.clone()),
    };
    let outcome = commit_operation_with_history(
        store,
        &principal,
        write(&snapshot, 2, &with_filing, 0, &[], 0),
        &filing_history,
    )
    .await
    .ctx("filing commit")?;
    ensure!(committed(&outcome, 3), "filing commit: {outcome:?}");
    let snapshot_before = store
        .get_service_snapshot(&principal)
        .await
        .ctx("snapshot")?;
    let journal_before = untouched(store, &principal).await?;

    // `Existing` reports the operator's current revision, not the replayed commit's.
    for (label, operation, history, revision) in [
        ("replay with history", &with_history, &history, 3),
        ("replay with filing", &with_filing, &filing_history, 3),
    ] {
        let outcome = commit_operation_with_history(
            store,
            &principal,
            write(&snapshot, 1, operation, 0, &[], 7),
            history,
        )
        .await
        .ctx(label)?;
        ensure!(
            matches!(&outcome, AtomicServiceOperationOutcome::Existing { revision: found, operation: original } if found.0 == revision && **original == *operation),
            "{label} must be Existing before any preflight: {outcome:?}"
        );
    }
    ensure_eq!(
        store
            .get_service_snapshot(&principal)
            .await
            .ctx("snapshot")?,
        snapshot_before,
        "replay writes no snapshot"
    );
    ensure_eq!(
        untouched(store, &principal).await?,
        journal_before,
        "replay journals nothing"
    );
    let page = store
        .business_history(
            &principal,
            &crate::BusinessHistoryQuery {
                scope: scope.clone(),
                cursor_position: None,
                upper_revision: None,
                limit: 10,
                kind: None,
                state: None,
                from_unix_seconds: None,
                to_unix_seconds: None,
                identifier: None,
                retention_before_unix_seconds: 0,
            },
        )
        .await
        .ctx("history")?;
    ensure_eq!(
        page.events
            .iter()
            .map(|row| row.event_id.as_str())
            .collect::<Vec<_>>(),
        vec![event.event_id.as_str()],
        "replay appends no history"
    );
    ensure_eq!(
        store
            .get_registration_archive(&principal, &filing.request_id)
            .await
            .ctx("archive")?
            .map(|archive| archive.decision),
        Some(None),
        "replay leaves the filing pending"
    );
    Ok(())
}

/// Backfill pages surviving receipts by `(created_at, operation_id)`; out-of-bound pages and
/// half cursors refuse.
pub async fn check_operation_history_backfill_pages_in_stable_order<S: Store>(
    store: &S,
) -> Outcome {
    let principal = operator("operator-history-backfill")?;
    publish_head(store, &principal, &sealed(b"backfill-state-1"), None)
        .await
        .ctx("genesis")?;
    let operations = [
        operation("idem-a", "operation-a", 'a', 100),
        operation("idem-b", "operation-b", 'a', 100),
        operation("idem-c", "operation-c", 'a', 101),
    ];
    for (index, row) in operations.iter().enumerate() {
        commit_operation(
            store,
            &principal,
            write(
                &sealed(format!("backfill-state-{}", index + 2).as_bytes()),
                index as u64 + 1,
                row,
                0,
                &[],
                0,
            ),
        )
        .await
        .ctx("backfill commit")?;
    }
    let first = store
        .list_operations_for_history_backfill(&principal, None, None, 2)
        .await
        .ctx("first page")?;
    ensure_eq!(
        first
            .iter()
            .map(|row| row.operation_id.as_str())
            .collect::<Vec<_>>(),
        vec!["operation-a", "operation-b"],
        "first page"
    );
    ensure_eq!(first[0], operations[0], "exact receipt");
    let second = store
        .list_operations_for_history_backfill(
            &principal,
            Some(first[1].created_at_unix_seconds),
            Some(&first[1].operation_id),
            2,
        )
        .await
        .ctx("second page")?;
    ensure_eq!(
        second
            .iter()
            .map(|row| row.operation_id.as_str())
            .collect::<Vec<_>>(),
        vec!["operation-c"],
        "second page"
    );
    for (label, refused) in [
        (
            "page above the bound",
            store
                .list_operations_for_history_backfill(
                    &principal,
                    None,
                    None,
                    MAX_OPERATION_HISTORY_BACKFILL_PAGE + 1,
                )
                .await,
        ),
        (
            "zero page",
            store
                .list_operations_for_history_backfill(&principal, None, None, 0)
                .await,
        ),
        (
            "time without id",
            store
                .list_operations_for_history_backfill(&principal, Some(100), None, 2)
                .await,
        ),
        (
            "id without time",
            store
                .list_operations_for_history_backfill(&principal, None, Some("operation-a"), 2)
                .await,
        ),
    ] {
        ensure!(
            matches!(refused, Err(StoreError::RecordRefused { .. })),
            "{label}: {refused:?}"
        );
    }
    Ok(())
}
