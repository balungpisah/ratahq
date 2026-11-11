//! Service snapshot publication, operation receipts, and atomic commit stages.

use crate::PostgresStore;
use crate::authority_rows::AuthorityWrites;
use crate::business_history::append_business_history_rows;
use crate::contribution::{contribution_kind_name, contribution_projection_state_name};
use crate::journal::append_journal;
use crate::projection_commit::journal_snapshot_replacement;
use crate::registration::persist_registration_archive;
use crate::rows::{
    now_unix_seconds, read_failed, revision_for_row, revision_from_row, verify_bytes_digest,
    verify_recomputed_digest,
};
use crate::transaction::AttemptError;
use ratahq_engine::OperatorPrincipal;
use ratahq_store::{
    AtomicServiceOperationOutcome, AuthorityCommit, AuthorityEntityPage, AuthoritySnapshotLimits,
    AuthoritySnapshotRead, AuthorityStartProbe, AuthorityTokenPage, BusinessHistoryEvent,
    BusinessHistoryPage, BusinessHistoryQuery, BusinessHistoryWrite, ContributionRecordWrite,
    EntityKey, HistoryScope, MAX_AUXILIARY_PURGE_PER_COMMIT, MAX_OPERATION_PURGE_PER_COMMIT,
    OperationKey, OperationRecord, RegistrationArchiveRecord, SealedServiceSnapshot,
    ServiceOperationWrite, ServiceStateStore, SnapshotRevision, StatusChallengeRecord, StoreError,
    StoreEvent, StoredServiceSnapshot, SubjectSessionRecord, bytes_sha256, check_authority_commit,
    check_authority_revisions, check_business_history_event, check_contribution_batch,
    check_operation, check_operation_key, check_registration_archive,
    check_sealed_service_snapshot, check_store_key, contribution_chain_genesis_sha256,
    contribution_chain_step_sha256, contribution_record_sha256, contribution_scope_moved,
    next_authority_revision,
};
use sqlx::PgConnection;
use sqlx::Row;
use std::sync::Arc;

fn operation_row(
    row: &sqlx::postgres::PgRow,
    key: OperationKey,
) -> Result<OperationRecord, StoreError> {
    let result_bytes: Vec<u8> = row.try_get("result_bytes").map_err(read_failed)?;
    let result_sha256: String = row.try_get("result_sha256").map_err(read_failed)?;
    verify_bytes_digest(&result_bytes, &result_sha256, "operation result")?;
    let operation = OperationRecord {
        key,
        operation_id: row.try_get("operation_id").map_err(read_failed)?,
        semantic_fingerprint_sha256: row
            .try_get("semantic_fingerprint_sha256")
            .map_err(read_failed)?,
        created_at_unix_seconds: u64::try_from(
            row.try_get::<i64, _>("created_at_unix_seconds")
                .map_err(read_failed)?,
        )
        .map_err(|_| StoreError::Backend {
            reason: "stored operation creation time is negative".to_owned(),
        })?,
        result_bytes,
    };
    check_operation(&operation).map_err(|error| StoreError::Backend {
        reason: format!("stored operation row is invalid: {error}"),
    })?;
    Ok(operation)
}

// Atomic service operation commit stages. Each runs inside the single serializable attempt
// built by `put_service_snapshot_and_operation_with_history`, in the order listed there; a
// refusal from any stage rolls back every write made by the stages before it.

/// Where an atomic service operation stands once the disposition read has run.
enum OperationDisposition {
    /// The key is bound to this exact operation inside the replay horizon: return the
    /// original outcome and write nothing.
    Replay(AtomicServiceOperationOutcome),
    /// The key is free and both fences passed; the ledger extends from this chain head.
    Fresh { chain_head: String },
}

/// Disposition read, idempotent replay, the revision fences, and the record-key scope rule.
///
/// One statement, one round trip, for the whole disposition read. The DELETE releases an
/// expired row for this key: it is past the replay horizon even while the amortized purge has
/// not reached it, so it neither replays nor conflicts and the key binds fresh. Sibling WITH
/// queries share one snapshot and do not see that DELETE, so `existing` excludes expired rows
/// itself — the key is the primary key, so this is exactly the row a read after the release
/// would find. The active operation-id binding is read in the same statement and checked
/// only for a fresh operation. Expired identifier bindings are released later, with snapshot
/// replacement, so replay cannot purge unrelated expired rows. Operation disposition is still
/// decided before the revision fence, so a
/// committed request stays retryable with its original exact result even after unrelated
/// operator state has advanced. The service snapshot row lock serializes this operator's
/// appends, including the empty ledger. Do not lock contribution rows: FOR UPDATE would
/// require UPDATE privileges on the append-only table.
///
/// The ledger head is read without its payload: the chain extends from the stored
/// `chain_sha256`, and the row's byte witness is re-derived inside the database, so a commit
/// never transfers the last record's bytes. `scope_conflict` names the first batch record whose
/// `(kind, record_key)` is already stored under another scope.
async fn read_operation_disposition(
    connection: &mut PgConnection,
    operator: &str,
    operation: &OperationRecord,
    cutoff: i64,
    expected: Option<SnapshotRevision>,
    expected_record_count: u64,
    records: &[(ContributionRecordWrite, String)],
) -> Result<OperationDisposition, AttemptError> {
    let key = &operation.key;
    let disposition = sqlx::query(sqlx::AssertSqlSafe(
        "WITH released AS ( \
             DELETE FROM operations WHERE operator_principal = $1 AND client_id = $2 AND application_id = $3 \
             AND tenant_id = $4 AND api_major = $5 AND operation_kind = $6 AND idempotency_key = $7 \
             AND created_at_unix_seconds < $8), \
         id_binding AS ( \
             SELECT operation_id FROM operations WHERE operator_principal = $1 \
             AND operation_id = $9 AND created_at_unix_seconds >= $8 FOR UPDATE), \
         existing AS ( \
             SELECT operation_id, semantic_fingerprint_sha256, created_at_unix_seconds, result_bytes, result_sha256 \
             FROM operations WHERE operator_principal = $1 AND client_id = $2 AND application_id = $3 \
             AND tenant_id = $4 AND api_major = $5 AND operation_kind = $6 AND idempotency_key = $7 \
             AND created_at_unix_seconds >= $8 FOR UPDATE), \
         current_revision AS ( \
             SELECT revision FROM service_snapshots WHERE operator_principal = $1 FOR UPDATE), \
         last_record AS ( \
             SELECT sequence AS last_sequence, record_sha256 AS last_record_sha256, \
                    chain_sha256 AS last_chain_sha256, \
                    'sha256:' || encode(sha256(record_bytes), 'hex') AS last_recomputed_sha256 \
             FROM contribution_records WHERE operator_principal = $1 ORDER BY sequence DESC LIMIT 1), \
         scope_conflict AS ( \
             SELECT batch.record_key AS moved_record_key \
             FROM unnest($10::text[], $11::text[], $12::text[]) AS batch(kind, record_key, scope_key) \
             WHERE EXISTS (SELECT 1 FROM contribution_records AS stored \
                 WHERE stored.operator_principal = $1 AND stored.kind = batch.kind \
                 AND stored.record_key = batch.record_key AND stored.scope_key <> batch.scope_key) \
             LIMIT 1) \
         SELECT existing.*, current_revision.revision, last_record.*, scope_conflict.*, \
                id_binding.operation_id AS bound_operation_id FROM (SELECT) AS one \
         LEFT JOIN existing ON TRUE LEFT JOIN current_revision ON TRUE LEFT JOIN last_record ON TRUE \
         LEFT JOIN scope_conflict ON TRUE LEFT JOIN id_binding ON TRUE",
    ))
    .bind(operator)
    .bind(&key.client_id)
    .bind(&key.application_id)
    .bind(&key.tenant_id)
    .bind(&key.api_major)
    .bind(&key.operation_kind)
    .bind(&key.idempotency_key)
    .bind(cutoff)
    .bind(&operation.operation_id)
    .bind(
        records
            .iter()
            .map(|(record, _)| contribution_kind_name(record.kind))
            .collect::<Vec<_>>(),
    )
    .bind(
        records
            .iter()
            .map(|(record, _)| record.record_key.as_str())
            .collect::<Vec<_>>(),
    )
    .bind(
        records
            .iter()
            .map(|(record, _)| record.scope_key.as_str())
            .collect::<Vec<_>>(),
    )
    .fetch_one(&mut *connection)
    .await?;
    let current: Option<i64> = disposition.try_get("revision").map_err(read_failed)?;
    let current = current.map(revision_from_row).transpose()?;
    let existing_id: Option<String> = disposition.try_get("operation_id").map_err(read_failed)?;
    if existing_id.is_some() {
        let fingerprint: String = disposition
            .try_get("semantic_fingerprint_sha256")
            .map_err(read_failed)?;
        if fingerprint != operation.semantic_fingerprint_sha256 {
            return Err(AttemptError::Refused(StoreError::IdempotencyConflict {
                key: key.idempotency_key.clone(),
            }));
        }
        let existing = operation_row(&disposition, key.clone())?;
        let revision = current.ok_or_else(|| StoreError::Backend {
            reason: "operation exists without an operator service revision".to_owned(),
        })?;
        return Ok(OperationDisposition::Replay(
            AtomicServiceOperationOutcome::Existing {
                revision,
                operation: Box::new(existing),
            },
        ));
    }
    if current != expected {
        return Err(AttemptError::Refused(StoreError::RevisionConflict {
            expected: expected.map(|revision| revision.0),
            found: current.map(|revision| revision.0),
        }));
    }
    let last_sequence: Option<i64> = disposition.try_get("last_sequence").map_err(read_failed)?;
    let actual = last_sequence.map_or(Ok(0), |sequence| {
        u64::try_from(sequence)
            .ok()
            .filter(|sequence| *sequence > 0)
            .ok_or_else(|| StoreError::Backend {
                reason: "stored contribution sequence is not positive".to_owned(),
            })
    })?;
    if actual != expected_record_count {
        return Err(AttemptError::Refused(StoreError::RevisionConflict {
            expected: Some(expected_record_count),
            found: Some(actual),
        }));
    }
    let chain_head = match last_sequence {
        Some(_) => {
            let stored: String = disposition
                .try_get("last_record_sha256")
                .map_err(read_failed)?;
            let recomputed: String = disposition
                .try_get("last_recomputed_sha256")
                .map_err(read_failed)?;
            verify_recomputed_digest(
                &recomputed,
                &stored,
                &format!("contribution record {actual}"),
            )?;
            disposition
                .try_get::<String, _>("last_chain_sha256")
                .map_err(read_failed)?
        }
        None => contribution_chain_genesis_sha256(),
    };
    if disposition
        .try_get::<Option<String>, _>("bound_operation_id")
        .map_err(read_failed)?
        .is_some()
    {
        return Err(AttemptError::Refused(StoreError::RecordRefused {
            reason: "operation id is already bound to a different operation key".to_owned(),
        }));
    }
    if let Some(moved) = disposition
        .try_get::<Option<String>, _>("moved_record_key")
        .map_err(read_failed)?
    {
        return Err(AttemptError::Refused(StoreError::RecordRefused {
            reason: contribution_scope_moved(&moved),
        }));
    }
    Ok(OperationDisposition::Fresh { chain_head })
}

struct CommitRetention<'a> {
    cutoff: i64,
    recorded_at: i64,
    operation_id: &'a str,
}

/// Bounded operation/auxiliary retention and snapshot replacement in one round trip.
///
/// Mirroring the in-memory reference, each commit purges at most
/// [`MAX_OPERATION_PURGE_PER_COMMIT`] expired rows, oldest first via the retention index, so
/// the first commit after a long idle gap cannot turn the purge into an O(backlog) statement
/// inside the latency path. Later commits drain the remainder. The purge also
/// includes an expired binding for this operation id even outside the amortized purge window.
/// Each auxiliary table retains its own original bound/order. These deletes and the replacement
/// touch different tables. When the fence found the snapshot row it is locked, and the
/// replacement is an in-place UPDATE of exactly that row; only an operator's first head
/// inserts, as in [`write_snapshot_row`].
async fn replace_service_snapshot(
    connection: &mut PgConnection,
    operator: &str,
    snapshot_bytes: &[u8],
    snapshot_digest: &str,
    next: SnapshotRevision,
    exists: bool,
    retention: CommitRetention<'_>,
) -> Result<(), AttemptError> {
    let CommitRetention {
        cutoff,
        recorded_at,
        operation_id,
    } = retention;
    let auxiliary_limit =
        i64::try_from(MAX_AUXILIARY_PURGE_PER_COMMIT).map_err(|_| StoreError::Backend {
            reason: "auxiliary retention purge bound is not PostgreSQL-representable".to_owned(),
        })?;
    let purge_limit =
        i64::try_from(MAX_OPERATION_PURGE_PER_COMMIT).map_err(|_| StoreError::Backend {
            reason: "operation purge bound is not PostgreSQL-representable".to_owned(),
        })?;
    let head_write = if exists {
        "UPDATE service_snapshots SET snapshot_bytes = $4, snapshot_sha256 = $5, revision = $6 \
         WHERE operator_principal = $1"
    } else {
        "INSERT INTO service_snapshots \
         (operator_principal, snapshot_bytes, snapshot_sha256, revision) VALUES ($1, $4, $5, $6)"
    };
    let replaced = sqlx::query(sqlx::AssertSqlSafe(format!(
        "WITH purged AS ( \
             DELETE FROM operations WHERE ctid IN ( \
             (SELECT ctid FROM operations \
              WHERE operator_principal = $1 AND created_at_unix_seconds < $2 \
              ORDER BY created_at_unix_seconds LIMIT $3) \
             UNION SELECT ctid FROM operations WHERE operator_principal = $1 \
             AND operation_id = $9 AND created_at_unix_seconds < $2)), \
         purged_archives AS ( \
             DELETE FROM registration_archives WHERE ctid IN ( \
             SELECT ctid FROM registration_archives WHERE operator_principal = $1 \
             AND retention_deadline_unix_seconds < $7 \
             ORDER BY retention_deadline_unix_seconds, request_id LIMIT $8)), \
         purged_challenges AS ( \
             DELETE FROM status_challenges WHERE ctid IN ( \
             SELECT ctid FROM status_challenges WHERE operator_principal = $1 \
             AND expires_at_unix_seconds < $7 \
             ORDER BY expires_at_unix_seconds, challenge_id LIMIT $8)) \
         {head_write}"
    )))
    .bind(operator)
    .bind(cutoff)
    .bind(purge_limit)
    .bind(snapshot_bytes)
    .bind(snapshot_digest)
    .bind(revision_for_row(next)?)
    .bind(recorded_at)
    .bind(auxiliary_limit)
    .bind(operation_id)
    .execute(connection)
    .await?;
    if replaced.rows_affected() != 1 {
        return Err(AttemptError::Refused(StoreError::NotCommitted {
            reason: format!(
                "the locked service snapshot row was not replaced ({} rows)",
                replaced.rows_affected()
            ),
        }));
    }
    Ok(())
}

/// The head-row compare-and-set read: lock the operator's row, require its revision to equal
/// `expected`, and return whether it exists. Under SERIALIZABLE an absent row has no lock;
/// concurrent first inserts collide or SSI aborts, and the retry observes the winner's revision
/// and refuses rather than clobbering it.
async fn fence_head(
    connection: &mut PgConnection,
    operator: &str,
    expected: Option<SnapshotRevision>,
) -> Result<bool, AttemptError> {
    let current: Option<i64> = sqlx::query_scalar(
        "SELECT revision FROM service_snapshots WHERE operator_principal = $1 FOR UPDATE",
    )
    .bind(operator)
    .fetch_optional(&mut *connection)
    .await?;
    let current = current.map(revision_from_row).transpose()?;
    if current != expected {
        return Err(AttemptError::Refused(StoreError::RevisionConflict {
            expected: expected.map(|revision| revision.0),
            found: current.map(|revision| revision.0),
        }));
    }
    Ok(current.is_some())
}

/// The one way a service snapshot row is replaced: the existing row, locked by the fence read,
/// is updated in place; only an operator's first snapshot inserts. The atomic commit performs
/// the same in-place update inside its retention statement (see [`replace_service_snapshot`]).
async fn write_snapshot_row(
    connection: &mut PgConnection,
    operator: &str,
    snapshot_bytes: &[u8],
    snapshot_digest: &str,
    next: SnapshotRevision,
    exists: bool,
) -> Result<(), AttemptError> {
    let statement = if exists {
        "UPDATE service_snapshots SET snapshot_bytes = $2, snapshot_sha256 = $3, revision = $4 \
         WHERE operator_principal = $1"
    } else {
        "INSERT INTO service_snapshots \
         (operator_principal, snapshot_bytes, snapshot_sha256, revision) VALUES ($1, $2, $3, $4)"
    };
    let written = sqlx::query(statement)
        .bind(operator)
        .bind(snapshot_bytes)
        .bind(snapshot_digest)
        .bind(revision_for_row(next)?)
        .execute(connection)
        .await?;
    if written.rows_affected() != 1 {
        return Err(AttemptError::Refused(StoreError::NotCommitted {
            reason: format!(
                "the fenced service snapshot row was not written ({} rows)",
                written.rows_affected()
            ),
        }));
    }
    Ok(())
}

/// Sequence numbers and chain heads for one atomic contribution ledger batch.
struct LedgerBatch {
    sequences: Vec<i64>,
    chain_heads: Vec<String>,
}

/// Number `records` after `expected_record_count` and extend the hash chain from
/// `chain_head`. Every version and chain step is retained, including repeated claim keys.
fn chain_ledger_batch(
    records: &[(ContributionRecordWrite, String)],
    expected_record_count: u64,
    mut chain_head: String,
) -> Result<LedgerBatch, StoreError> {
    let mut sequence = expected_record_count;
    let mut sequences = Vec::with_capacity(records.len());
    let mut chain_heads = Vec::with_capacity(records.len());
    for (record, digest) in records {
        sequence = sequence.checked_add(1).ok_or_else(|| StoreError::Backend {
            reason: "contribution record sequence numbering is exhausted".to_owned(),
        })?;
        sequences.push(
            i64::try_from(sequence).map_err(|_| StoreError::RecordRefused {
                reason: "contribution record sequence is not PostgreSQL-representable".to_owned(),
            })?,
        );
        chain_head =
            contribution_chain_step_sha256(&chain_head, record.kind, &record.record_key, digest);
        chain_heads.push(chain_head.clone());
    }
    Ok(LedgerBatch {
        sequences,
        chain_heads,
    })
}

/// The operation row and, when there are any, the whole atomic ledger batch in one round
/// trip. The ledger insert reads the operation insert's RETURNING row, so the operation row is
/// written first. A concurrent binding of the operation id to another key is refused.
async fn insert_operation_and_ledger(
    connection: &mut PgConnection,
    operator: &str,
    operation: &OperationRecord,
    created_at: i64,
    result_digest: &str,
    records: &[(ContributionRecordWrite, String)],
    batch: &LedgerBatch,
) -> Result<(), AttemptError> {
    let key = &operation.key;
    let inserted = if batch.sequences.is_empty() {
        sqlx::query(
            "INSERT INTO operations (operator_principal, client_id, application_id, tenant_id, api_major, operation_kind, idempotency_key, operation_id, semantic_fingerprint_sha256, created_at_unix_seconds, result_bytes, result_sha256) \
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
        )
        .bind(operator)
        .bind(&key.client_id)
        .bind(&key.application_id)
        .bind(&key.tenant_id)
        .bind(&key.api_major)
        .bind(&key.operation_kind)
        .bind(&key.idempotency_key)
        .bind(&operation.operation_id)
        .bind(&operation.semantic_fingerprint_sha256)
        .bind(created_at)
        .bind(&operation.result_bytes)
        .bind(result_digest)
        .execute(connection)
        .await
    } else {
        sqlx::query(
            r#"WITH operation AS (
                INSERT INTO operations (operator_principal, client_id, application_id, tenant_id, api_major,
                    operation_kind, idempotency_key, operation_id, semantic_fingerprint_sha256,
                    created_at_unix_seconds, result_bytes, result_sha256)
                VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
                RETURNING operator_principal)
            INSERT INTO contribution_records
                (operator_principal, sequence, kind, record_key, scope_key, record_bytes,
                 record_sha256, chain_sha256, projection_grant_id, projection_purpose,
                 projection_recipient, projection_consent_start, projection_consent_end,
                 projection_activity_at, projection_confidential, projection_signal_type, projection_state)
            SELECT operation.operator_principal, sequence, kind, record_key, scope_key, record_bytes,
                record_sha256, chain_sha256, grant_id, purpose, recipient,
                consent_start::numeric, consent_end::numeric, activity_at::numeric,
                confidential, signal_type, state
            FROM operation, unnest($13::bigint[], $14::text[], $15::text[], $16::text[], $17::bytea[],
                $18::text[], $19::text[], $20::text[], $21::text[], $22::text[],
                $23::text[], $24::text[], $25::text[], $26::boolean[], $27::text[], $28::text[])
            AS batch(sequence, kind, record_key, scope_key, record_bytes, record_sha256,
                chain_sha256, grant_id, purpose, recipient, consent_start, consent_end,
                activity_at, confidential, signal_type, state)"#,
        )
        .bind(operator)
        .bind(&key.client_id)
        .bind(&key.application_id)
        .bind(&key.tenant_id)
        .bind(&key.api_major)
        .bind(&key.operation_kind)
        .bind(&key.idempotency_key)
        .bind(&operation.operation_id)
        .bind(&operation.semantic_fingerprint_sha256)
        .bind(created_at)
        .bind(&operation.result_bytes)
        .bind(result_digest)
        .bind(&batch.sequences)
        .bind(records.iter().map(|(record, _)| contribution_kind_name(record.kind)).collect::<Vec<_>>())
        .bind(records.iter().map(|(record, _)| record.record_key.as_str()).collect::<Vec<_>>())
        .bind(records.iter().map(|(record, _)| record.scope_key.as_str()).collect::<Vec<_>>())
        .bind(records.iter().map(|(record, _)| record.record_bytes.as_slice()).collect::<Vec<_>>())
        .bind(records.iter().map(|(_, digest)| digest.as_str()).collect::<Vec<_>>())
        .bind(&batch.chain_heads)
        .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| fields.grant_id.as_str())).collect::<Vec<_>>())
        .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| fields.purpose.as_str())).collect::<Vec<_>>())
        .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| fields.recipient.as_str())).collect::<Vec<_>>())
        .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| fields.consent_start.to_string())).collect::<Vec<_>>())
        .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| fields.consent_end.to_string())).collect::<Vec<_>>())
        .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| fields.activity_at.to_string())).collect::<Vec<_>>())
        .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| fields.confidential)).collect::<Vec<_>>())
        .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| fields.signal_type.as_str())).collect::<Vec<_>>())
        .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| contribution_projection_state_name(fields.state))).collect::<Vec<_>>())
        .execute(connection)
        .await
    };
    let inserted = inserted.map_err(|error| {
        if error.as_database_error().is_some_and(|database| {
            database.is_unique_violation() && database.constraint() == Some("operations_by_id")
        }) {
            AttemptError::Refused(StoreError::RecordRefused {
                reason: "operation id is already bound to a different operation key".to_owned(),
            })
        } else {
            AttemptError::from(error)
        }
    })?;
    let expected_rows = u64::try_from(batch.sequences.len().max(1)).unwrap_or(u64::MAX);
    if inserted.rows_affected() != expected_rows {
        return Err(AttemptError::Refused(StoreError::NotCommitted {
            reason: format!(
                "the operation and ledger insert wrote {} rows, not {expected_rows}",
                inserted.rows_affected()
            ),
        }));
    }
    Ok(())
}

/// The registration archive and business-history events that ride with the commit. History
/// rows carry the committed revision `next`. The final journal statement purges
/// retained history after these inserts, so it also sees newly expired rows.
async fn append_commit_history(
    connection: &mut PgConnection,
    operator: &str,
    registration_archive: Option<&RegistrationArchiveRecord>,
    events: &[BusinessHistoryEvent],
    next: SnapshotRevision,
) -> Result<(), AttemptError> {
    if let Some(archive) = registration_archive {
        persist_registration_archive(&mut *connection, archive).await?;
    }
    if events.is_empty() {
        return Ok(());
    }
    append_business_history_rows(connection, operator, events, revision_for_row(next)?).await
}

/// An authority commit's operation, owned so every retried attempt binds the same values.
struct OwnedOperation {
    operation: OperationRecord,
    result_digest: String,
    created_at: i64,
    cutoff: i64,
    records: Vec<(ContributionRecordWrite, String)>,
    expected_record_count: u64,
    history_events: Vec<BusinessHistoryEvent>,
    history_retention_before: Option<i64>,
    registration_archive: Option<RegistrationArchiveRecord>,
}

impl PostgresStore {
    /// [`ServiceStateStore::commit_authority`] as one serializable attempt: disposition or
    /// head fence, the revision rule, the head write (with retention when an operation rides),
    /// the authority rows, then the operation, ledger, history and projection. Unlike the
    /// legacy commit nothing is journalled.
    async fn commit_authority_impl(
        &self,
        operator: &OperatorPrincipal,
        commit: AuthorityCommit<'_>,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        check_authority_commit(&commit)?;
        let planned = next_authority_revision(commit.expected);
        let revision_refusal = planned
            .clone()
            .and_then(|next| check_authority_revisions(&commit, next))
            .err();
        let writes = Arc::new(AuthorityWrites::from_commit(&commit)?);
        let operation = commit
            .operation
            .map(|parts| -> Result<OwnedOperation, StoreError> {
                Ok(OwnedOperation {
                    operation: parts.operation.clone(),
                    result_digest: bytes_sha256(&parts.operation.result_bytes),
                    created_at: i64::try_from(parts.operation.created_at_unix_seconds).map_err(
                        |_| StoreError::RecordRefused {
                            reason: "operation creation time is not PostgreSQL-representable"
                                .to_owned(),
                        },
                    )?,
                    cutoff: i64::try_from(parts.prune_before_unix_seconds).map_err(|_| {
                        StoreError::RecordRefused {
                            reason: "operation retention cutoff is not PostgreSQL-representable"
                                .to_owned(),
                        }
                    })?,
                    records: parts
                        .records
                        .iter()
                        .map(|record| {
                            (
                                record.clone(),
                                contribution_record_sha256(&record.record_bytes),
                            )
                        })
                        .collect(),
                    expected_record_count: parts.expected_record_count,
                    history_events: parts.history.events.clone(),
                    history_retention_before: if parts.history.events.is_empty() {
                        None
                    } else {
                        Some(
                            i64::try_from(parts.history.retention_before_unix_seconds).map_err(
                                |_| StoreError::RecordRefused {
                                    reason: "business history retention cutoff is not PostgreSQL-representable"
                                        .to_owned(),
                                },
                            )?,
                        )
                    },
                    registration_archive: parts.history.registration_archive.clone(),
                })
            })
            .transpose()?
            .map(Arc::new);
        let expected = commit.expected;
        let operator = operator.to_string();
        let head_bytes: Arc<[u8]> = commit.head.snapshot_bytes.as_slice().into();
        let head_digest = bytes_sha256(&head_bytes);
        let recorded_at = now_unix_seconds()?;
        self.in_serializable_transaction(move |connection| {
            let operator = operator.clone();
            let head_bytes = Arc::clone(&head_bytes);
            let head_digest = head_digest.clone();
            let writes = Arc::clone(&writes);
            let operation = operation.clone();
            let planned = planned.clone();
            let revision_refusal = revision_refusal.clone();
            Box::pin(async move {
                let (exists, chain_head) = match operation.as_deref() {
                    Some(owned) => match read_operation_disposition(
                        &mut *connection,
                        &operator,
                        &owned.operation,
                        owned.cutoff,
                        expected,
                        owned.expected_record_count,
                        &owned.records,
                    )
                    .await?
                    {
                        OperationDisposition::Replay(outcome) => return Ok(outcome),
                        OperationDisposition::Fresh { chain_head } => {
                            (expected.is_some(), Some(chain_head))
                        }
                    },
                    None => (
                        fence_head(&mut *connection, &operator, expected).await?,
                        None,
                    ),
                };
                let next = planned?;
                if let Some(refusal) = revision_refusal {
                    return Err(AttemptError::Refused(refusal));
                }
                match operation.as_deref() {
                    Some(owned) => {
                        replace_service_snapshot(
                            &mut *connection,
                            &operator,
                            &head_bytes,
                            &head_digest,
                            next,
                            exists,
                            CommitRetention {
                                cutoff: owned.cutoff,
                                recorded_at,
                                operation_id: &owned.operation.operation_id,
                            },
                        )
                        .await?
                    }
                    None => {
                        write_snapshot_row(
                            &mut *connection,
                            &operator,
                            &head_bytes,
                            &head_digest,
                            next,
                            exists,
                        )
                        .await?
                    }
                }
                writes.apply(&mut *connection, &operator).await?;
                if let (Some(owned), Some(chain_head)) = (operation.as_deref(), chain_head) {
                    let batch = chain_ledger_batch(
                        &owned.records,
                        owned.expected_record_count,
                        chain_head,
                    )?;
                    insert_operation_and_ledger(
                        &mut *connection,
                        &operator,
                        &owned.operation,
                        owned.created_at,
                        &owned.result_digest,
                        &owned.records,
                        &batch,
                    )
                    .await?;
                    append_commit_history(
                        &mut *connection,
                        &operator,
                        owned.registration_archive.as_ref(),
                        &owned.history_events,
                        next,
                    )
                    .await?;
                    journal_snapshot_replacement(
                        &mut *connection,
                        &operator,
                        None,
                        recorded_at,
                        &owned.records,
                        &batch.sequences,
                        owned.history_retention_before,
                    )
                    .await?;
                }
                Ok(AtomicServiceOperationOutcome::Committed { revision: next })
            })
        })
        .await
    }
}

/// The head row, verified against its digest witness. One MVCC statement that never transfers
/// an oversized historical or corrupt row.
pub(crate) async fn read_service_snapshot<'e, E: sqlx::PgExecutor<'e>>(
    executor: E,
    operator: &str,
) -> Result<Option<StoredServiceSnapshot>, StoreError> {
    let row = sqlx::query(
        "SELECT CASE WHEN octet_length(snapshot_bytes) <= $2 THEN snapshot_bytes END AS snapshot_bytes, \
         snapshot_sha256, revision FROM service_snapshots WHERE operator_principal = $1",
    )
    .bind(operator)
    .bind(ratahq_store::MAX_SERVICE_SNAPSHOT_BYTES as i64)
    .fetch_optional(executor)
    .await
    .map_err(read_failed)?;
    let Some(row) = row else {
        return Ok(None);
    };
    let bytes: Option<Vec<u8>> = row.try_get("snapshot_bytes").map_err(read_failed)?;
    let bytes = bytes.ok_or_else(|| StoreError::RecordRefused {
        reason: "service snapshot exceeds the runtime capacity budget".to_owned(),
    })?;
    let digest: String = row.try_get("snapshot_sha256").map_err(read_failed)?;
    let revision: i64 = row.try_get("revision").map_err(read_failed)?;
    verify_bytes_digest(&bytes, &digest, "service snapshot")?;
    Ok(Some(StoredServiceSnapshot {
        snapshot: SealedServiceSnapshot {
            snapshot_bytes: bytes,
        },
        revision: revision_from_row(revision)?,
    }))
}

impl ServiceStateStore for PostgresStore {
    async fn put_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedServiceSnapshot,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        check_sealed_service_snapshot(snapshot)?;
        let operator = operator.to_string();
        let bytes = snapshot.snapshot_bytes.clone();
        let digest = bytes_sha256(&bytes);
        let recorded_at = now_unix_seconds()?;

        self.in_serializable_transaction(move |connection| {
            let (operator, bytes, digest) = (operator.clone(), bytes.clone(), digest.clone());
            Box::pin(async move {
                let exists = fence_head(&mut *connection, &operator, expected).await?;
                let next = next_authority_revision(expected)?;
                write_snapshot_row(&mut *connection, &operator, &bytes, &digest, next, exists)
                    .await?;
                append_journal(
                    connection,
                    recorded_at,
                    StoreEvent::ServiceSnapshotReplaced {
                        operator_principal: operator,
                        service_snapshot_sha256: digest,
                    },
                )
                .await?;
                Ok(next)
            })
        })
        .await
    }

    async fn get_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<StoredServiceSnapshot>, StoreError> {
        // Writer pool: this is the single writer's start-up read and its exact readback after
        // an unacknowledged write, which must not queue behind concurrent Passport reads.
        read_service_snapshot(&self.writer, operator.as_str()).await
    }

    async fn put_service_snapshot_and_operation(
        &self,
        operator: &OperatorPrincipal,
        write: ServiceOperationWrite<'_>,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        let empty_history = BusinessHistoryWrite {
            events: Vec::new(),
            retention_before_unix_seconds: 0,
            registration_archive: None,
        };
        self.put_service_snapshot_and_operation_with_history(operator, write, &empty_history)
            .await
    }

    async fn put_service_snapshot_and_operation_with_history(
        &self,
        operator: &OperatorPrincipal,
        write: ServiceOperationWrite<'_>,
        history: &BusinessHistoryWrite,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        let ServiceOperationWrite {
            snapshot,
            expected,
            operation,
            prune_before_unix_seconds,
            records,
            expected_record_count,
        } = write;
        check_sealed_service_snapshot(snapshot)?;
        check_operation(operation)?;
        check_contribution_batch(records)?;
        if let Some(archive) = &history.registration_archive {
            check_registration_archive(archive)?;
        }
        for event in &history.events {
            check_business_history_event(event)?;
        }
        let records: Arc<[(ContributionRecordWrite, String)]> = records
            .iter()
            .map(|record| {
                (
                    record.clone(),
                    contribution_record_sha256(&record.record_bytes),
                )
            })
            .collect();
        let operator = operator.to_string();
        let bytes = snapshot.snapshot_bytes.clone();
        let snapshot_digest = bytes_sha256(&bytes);
        let operation = operation.clone();
        let result_digest = bytes_sha256(&operation.result_bytes);
        let history_events = history.events.clone();
        let history_retention_before = history.retention_before_unix_seconds;
        let registration_archive = history.registration_archive.clone();
        let cutoff =
            i64::try_from(prune_before_unix_seconds).map_err(|_| StoreError::RecordRefused {
                reason: "operation retention cutoff is not PostgreSQL-representable".to_owned(),
            })?;
        let recorded_at = now_unix_seconds()?;
        self.in_serializable_transaction(move |connection| {
            let operator = operator.clone();
            let bytes = bytes.clone();
            let snapshot_digest = snapshot_digest.clone();
            let operation = operation.clone();
            let result_digest = result_digest.clone();
            let records = records.clone();
            let history_events = history_events.clone();
            let registration_archive = registration_archive.clone();
            Box::pin(async move {

                let mut timing = ratahq_telemetry::Timing::start("pg-operation");
                let chain_head = match read_operation_disposition(
                    &mut *connection,
                    &operator,
                    &operation,
                    cutoff,
                    Some(expected),
                    expected_record_count,
                    &records,
                )
                .await?
                {
                    OperationDisposition::Replay(outcome) => return Ok(outcome),
                    OperationDisposition::Fresh { chain_head } => chain_head,
                };

                timing.mark("disposition");
                let next = SnapshotRevision(expected.0.checked_add(1).ok_or_else(|| {
                    StoreError::Backend {
                        reason: "service snapshot revision numbering is exhausted".to_owned(),
                    }
                })?);
                replace_service_snapshot(
                    &mut *connection,
                    &operator,
                    &bytes,
                    &snapshot_digest,
                    next,
                    true,
                    CommitRetention {
                        cutoff,
                        recorded_at,
                        operation_id: &operation.operation_id,
                    },
                )
                .await?;

                timing.mark("snapshot-replace");
                let created_at =
                    i64::try_from(operation.created_at_unix_seconds).map_err(|_| {
                        StoreError::RecordRefused {
                            reason: "operation creation time is not PostgreSQL-representable"
                                .to_owned(),
                        }
                    })?;
                let batch = chain_ledger_batch(&records, expected_record_count, chain_head)?;
                insert_operation_and_ledger(
                    &mut *connection,
                    &operator,
                    &operation,
                    created_at,
                    &result_digest,
                    &records,
                    &batch,
                )
                .await?;

                timing.mark("insert-ledger");
                append_commit_history(
                    &mut *connection,
                    &operator,
                    registration_archive.as_ref(),
                    &history_events,
                    next,
                )
                .await?;

                timing.mark("append-history");
                journal_snapshot_replacement(
                    &mut *connection,
                    &operator,
                    Some(snapshot_digest),
                    recorded_at,
                    &records,
                    &batch.sequences,
                    if history_events.is_empty() { None } else {
                        Some(i64::try_from(history_retention_before).map_err(|_| StoreError::RecordRefused {
                            reason: "business history retention cutoff is not PostgreSQL-representable".to_owned(),
                        })?)
                    },
                )
                .await?;

                timing.mark("append-journal");
                Ok(AtomicServiceOperationOutcome::Committed { revision: next })
            })
        })
        .await
    }

    async fn commit_authority(
        &self,
        operator: &OperatorPrincipal,
        commit: AuthorityCommit<'_>,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        self.commit_authority_impl(operator, commit).await
    }

    async fn authority_entities_page(
        &self,
        operator: &OperatorPrincipal,
        after: Option<&EntityKey>,
        limit: usize,
    ) -> Result<AuthorityEntityPage, StoreError> {
        self.authority_entities_page_impl(operator, after, limit)
            .await
    }

    async fn authority_tokens_page(
        &self,
        operator: &OperatorPrincipal,
        after: Option<&str>,
        limit: usize,
    ) -> Result<AuthorityTokenPage, StoreError> {
        self.authority_tokens_page_impl(operator, after, limit)
            .await
    }

    async fn authority_snapshot(
        &self,
        operator: &OperatorPrincipal,
        limits: AuthoritySnapshotLimits,
    ) -> Result<AuthoritySnapshotRead, StoreError> {
        self.authority_snapshot_impl(operator, limits).await
    }

    async fn authority_start_probe(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<AuthorityStartProbe, StoreError> {
        self.authority_start_probe_impl(operator).await
    }

    async fn list_operations_for_history_backfill(
        &self,
        operator: &OperatorPrincipal,
        after_created_at_unix_seconds: Option<u64>,
        after_operation_id: Option<&str>,
        limit: u16,
    ) -> Result<Vec<OperationRecord>, StoreError> {
        if limit == 0 || limit > ratahq_store::MAX_OPERATION_HISTORY_BACKFILL_PAGE {
            return Err(StoreError::RecordRefused {
                reason: "operation history backfill page is outside its bound".to_owned(),
            });
        }
        if after_operation_id.is_some() != after_created_at_unix_seconds.is_some() {
            return Err(StoreError::RecordRefused {
                reason: "operation history backfill cursor is incomplete".to_owned(),
            });
        }
        if let Some(operation_id) = after_operation_id {
            check_store_key(operation_id, "operation history backfill cursor")?;
        }
        let after_created_at = after_created_at_unix_seconds
            .map(|value| {
                i64::try_from(value).map_err(|_| StoreError::RecordRefused {
                    reason: "operation history backfill cursor is not PostgreSQL-representable"
                        .to_owned(),
                })
            })
            .transpose()?;
        let rows = sqlx::query(
            "SELECT client_id, application_id, tenant_id, api_major, operation_kind,
                    idempotency_key, operation_id, semantic_fingerprint_sha256,
                    created_at_unix_seconds, result_bytes, result_sha256
             FROM operations
             WHERE operator_principal = $1
               AND ($2::bigint IS NULL OR created_at_unix_seconds > $2
                    OR (created_at_unix_seconds = $2 AND operation_id > $3))
             ORDER BY created_at_unix_seconds, operation_id
             LIMIT $4",
        )
        .bind(operator.as_str())
        .bind(after_created_at)
        .bind(after_operation_id)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(read_failed)?;
        rows.into_iter()
            .map(|row| {
                let key = OperationKey {
                    client_id: row.try_get("client_id").map_err(read_failed)?,
                    application_id: row.try_get("application_id").map_err(read_failed)?,
                    tenant_id: row.try_get("tenant_id").map_err(read_failed)?,
                    api_major: row.try_get("api_major").map_err(read_failed)?,
                    operation_kind: row.try_get("operation_kind").map_err(read_failed)?,
                    idempotency_key: row.try_get("idempotency_key").map_err(read_failed)?,
                };
                operation_row(&row, key)
            })
            .collect()
    }

    async fn get_operation(
        &self,
        operator: &OperatorPrincipal,
        key: &OperationKey,
    ) -> Result<Option<OperationRecord>, StoreError> {
        check_operation_key(key)?;
        // Writer pool: the idempotency pre-check and exact readback of the single writer.
        // Receipt reads by opaque id (`get_operation_by_id`) stay on the serving pool.
        let row = sqlx::query(
            "SELECT operation_id, semantic_fingerprint_sha256, created_at_unix_seconds, result_bytes, result_sha256 \
             FROM operations WHERE operator_principal = $1 AND client_id = $2 AND application_id = $3 AND tenant_id = $4 \
             AND api_major = $5 AND operation_kind = $6 AND idempotency_key = $7",
        )
        .bind(operator.as_str())
        .bind(&key.client_id)
        .bind(&key.application_id)
        .bind(&key.tenant_id)
        .bind(&key.api_major)
        .bind(&key.operation_kind)
        .bind(&key.idempotency_key)
        .fetch_optional(&self.writer)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        Ok(Some(operation_row(&row, key.clone())?))
    }

    async fn get_operation_by_id(
        &self,
        operator: &OperatorPrincipal,
        operation_id: &str,
    ) -> Result<Option<OperationRecord>, StoreError> {
        check_store_key(operation_id, "operation id")?;
        let row = sqlx::query(
            "SELECT client_id, application_id, tenant_id, api_major, operation_kind, idempotency_key, \
             operation_id, semantic_fingerprint_sha256, created_at_unix_seconds, result_bytes, result_sha256 \
             FROM operations WHERE operator_principal = $1 AND operation_id = $2",
        )
        .bind(operator.as_str())
        .bind(operation_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let key = OperationKey {
            client_id: row.try_get("client_id").map_err(read_failed)?,
            application_id: row.try_get("application_id").map_err(read_failed)?,
            tenant_id: row.try_get("tenant_id").map_err(read_failed)?,
            api_major: row.try_get("api_major").map_err(read_failed)?,
            operation_kind: row.try_get("operation_kind").map_err(read_failed)?,
            idempotency_key: row.try_get("idempotency_key").map_err(read_failed)?,
        };
        Ok(Some(operation_row(&row, key)?))
    }

    fn writer_routed(self: &Arc<Self>) -> Arc<Self> {
        // The serialized writer's own probes borrow the writer pool: a serving read burst
        // cannot then delay the commit-critical read it holds up.
        Arc::new(Self {
            pool: self.writer.clone(),
            writer: self.writer.clone(),
        })
    }

    async fn append_business_history(
        &self,
        operator: &OperatorPrincipal,
        events: &[BusinessHistoryEvent],
        retention_before_unix_seconds: u64,
    ) -> Result<(), StoreError> {
        self.append_business_history_impl(operator, events, retention_before_unix_seconds)
            .await
    }

    async fn business_history(
        &self,
        operator: &OperatorPrincipal,
        query: &BusinessHistoryQuery,
    ) -> Result<BusinessHistoryPage, StoreError> {
        self.business_history_impl(operator, query).await
    }

    async fn business_history_detail(
        &self,
        operator: &OperatorPrincipal,
        scope: &HistoryScope,
        event_id: &str,
        retention_before_unix_seconds: u64,
    ) -> Result<Option<BusinessHistoryEvent>, StoreError> {
        self.business_history_detail_impl(operator, scope, event_id, retention_before_unix_seconds)
            .await
    }

    async fn get_registration_archive(
        &self,
        operator: &OperatorPrincipal,
        request_id: &str,
    ) -> Result<Option<RegistrationArchiveRecord>, StoreError> {
        self.get_registration_archive_impl(operator, request_id)
            .await
    }

    async fn registration_archives(
        &self,
        operator: &OperatorPrincipal,
        application_id: &str,
        key_id: &str,
        verifying_key: &[u8; 32],
    ) -> Result<Vec<RegistrationArchiveRecord>, StoreError> {
        self.registration_archives_impl(operator, application_id, key_id, verifying_key)
            .await
    }

    async fn put_registration_archive(
        &self,
        operator: &OperatorPrincipal,
        archive: &RegistrationArchiveRecord,
    ) -> Result<(), StoreError> {
        self.put_registration_archive_impl(operator, archive).await
    }

    async fn put_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge: &StatusChallengeRecord,
    ) -> Result<(), StoreError> {
        self.put_status_challenge_impl(operator, challenge).await
    }

    async fn consume_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge_id: &str,
        now_unix_seconds: u64,
    ) -> Result<Option<StatusChallengeRecord>, StoreError> {
        self.consume_status_challenge_impl(operator, challenge_id, now_unix_seconds)
            .await
    }

    async fn get_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge_id: &str,
    ) -> Result<Option<StatusChallengeRecord>, StoreError> {
        self.get_status_challenge_impl(operator, challenge_id).await
    }

    async fn put_subject_session(
        &self,
        operator: &OperatorPrincipal,
        session: &SubjectSessionRecord,
    ) -> Result<(), StoreError> {
        self.put_subject_session_impl(operator, session).await
    }

    async fn get_subject_session(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
    ) -> Result<Option<SubjectSessionRecord>, StoreError> {
        self.get_subject_session_impl(operator, verifier).await
    }

    async fn touch_subject_session(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
        last_used_at_unix_seconds: u64,
    ) -> Result<bool, StoreError> {
        self.touch_subject_session_impl(operator, verifier, last_used_at_unix_seconds)
            .await
    }

    async fn revoke_subject_session(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
        reason: &str,
        now_unix_seconds: u64,
    ) -> Result<bool, StoreError> {
        self.revoke_subject_session_impl(operator, verifier, reason, now_unix_seconds)
            .await
    }

    async fn revoke_subject_session_family(
        &self,
        operator: &OperatorPrincipal,
        family: &str,
        reason: &str,
        now_unix_seconds: u64,
    ) -> Result<u64, StoreError> {
        self.revoke_subject_session_family_impl(operator, family, reason, now_unix_seconds)
            .await
    }

    async fn purge_subject_sessions(
        &self,
        operator: &OperatorPrincipal,
        before_unix_seconds: u64,
    ) -> Result<u64, StoreError> {
        self.purge_subject_sessions_impl(operator, before_unix_seconds)
            .await
    }
}
