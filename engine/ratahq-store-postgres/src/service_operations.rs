//! Service snapshot publication, operation receipts, and atomic commit stages.

use crate::PostgresStore;
use crate::business_history::append_business_history_rows;
use crate::contribution::{
    contribution_kind_name, contribution_projection_state_name, contribution_row,
};
use crate::journal::append_journal;
use crate::registration::persist_registration_archive;
use crate::rows::{
    now_unix_seconds, read_failed, revision_for_row, revision_from_row, to_json,
    verify_bytes_digest,
};
use crate::transaction::AttemptError;
use ratahq_engine::OperatorPrincipal;
use ratahq_store::{
    AtomicServiceOperationOutcome, BusinessHistoryEvent, BusinessHistoryWrite,
    ContributionRecordWrite, MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT, MAX_OPERATION_PURGE_PER_COMMIT,
    OperationKey, OperationRecord, RegistrationArchiveRecord, SealedServiceSnapshot,
    ServiceOperationWrite, ServiceStateStore, SnapshotRevision, StoreError, StoreEvent,
    StoredServiceSnapshot, bytes_sha256, check_business_history_event, check_contribution_record,
    check_operation, check_operation_key, check_registration_archive,
    check_sealed_service_snapshot, check_store_key, contribution_chain_genesis_sha256,
    contribution_chain_step_sha256, contribution_record_sha256,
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

/// Disposition read, idempotent replay and the revision fences.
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
async fn read_operation_disposition(
    connection: &mut PgConnection,
    operator: &str,
    operation: &OperationRecord,
    cutoff: i64,
    expected: SnapshotRevision,
    expected_record_count: u64,
) -> Result<OperationDisposition, AttemptError> {
    let key = &operation.key;
    let disposition = sqlx::query(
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
             SELECT sequence, kind, record_key, scope_key, record_bytes, record_sha256, chain_sha256, \
             projection_grant_id, projection_purpose, projection_recipient, \
             projection_consent_start::text AS projection_consent_start, \
             projection_consent_end::text AS projection_consent_end, \
             projection_activity_at::text AS projection_activity_at, \
             projection_confidential, projection_signal_type, projection_state \
             FROM contribution_records WHERE operator_principal = $1 ORDER BY sequence DESC LIMIT 1) \
         SELECT existing.*, current_revision.revision, last_record.*, \
                id_binding.operation_id AS bound_operation_id FROM (SELECT) AS one \
         LEFT JOIN existing ON TRUE LEFT JOIN current_revision ON TRUE LEFT JOIN last_record ON TRUE \
         LEFT JOIN id_binding ON TRUE",
    )
    .bind(operator)
    .bind(&key.client_id)
    .bind(&key.application_id)
    .bind(&key.tenant_id)
    .bind(&key.api_major)
    .bind(&key.operation_kind)
    .bind(&key.idempotency_key)
    .bind(cutoff)
    .bind(&operation.operation_id)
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
    if current != Some(expected) {
        return Err(AttemptError::Refused(StoreError::RevisionConflict {
            expected: Some(expected.0),
            found: current.map(|revision| revision.0),
        }));
    }
    let last_sequence: Option<i64> = disposition.try_get("sequence").map_err(read_failed)?;
    let last = last_sequence
        .map(|_| contribution_row(&disposition))
        .transpose()?;
    let actual = last.as_ref().map_or(0, |row| row.sequence);
    if actual != expected_record_count {
        return Err(AttemptError::Refused(StoreError::RevisionConflict {
            expected: Some(expected_record_count),
            found: Some(actual),
        }));
    }
    if disposition
        .try_get::<Option<String>, _>("bound_operation_id")
        .map_err(read_failed)?
        .is_some()
    {
        return Err(AttemptError::Refused(StoreError::RecordRefused {
            reason: "operation id is already bound to a different operation key".to_owned(),
        }));
    }
    let chain_head = last.map_or_else(contribution_chain_genesis_sha256, |row| row.chain_sha256);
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
/// touch different tables; the snapshot row exists and is locked (the disposition fence found
/// it), so the replacement is an in-place UPDATE of exactly that row.
async fn replace_service_snapshot(
    connection: &mut PgConnection,
    operator: &str,
    snapshot_bytes: &[u8],
    snapshot_digest: &str,
    next: SnapshotRevision,
    retention: CommitRetention<'_>,
) -> Result<(), AttemptError> {
    let CommitRetention {
        cutoff,
        recorded_at,
        operation_id,
    } = retention;
    let auxiliary_limit =
        i64::try_from(MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT).map_err(|_| StoreError::Backend {
            reason: "auxiliary retention purge bound is not PostgreSQL-representable".to_owned(),
        })?;
    let purge_limit =
        i64::try_from(MAX_OPERATION_PURGE_PER_COMMIT).map_err(|_| StoreError::Backend {
            reason: "operation purge bound is not PostgreSQL-representable".to_owned(),
        })?;
    let replaced = sqlx::query(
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
         UPDATE service_snapshots SET snapshot_bytes = $4, snapshot_sha256 = $5, revision = $6 \
         WHERE operator_principal = $1",
    )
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

/// Journal the snapshot replacement. When the ledger batch carries projection fields, the
/// journal append rides with the projection update: a data-modifying WITH query always runs to
/// completion, and it reads and extends the gapless sequence exactly as [`append_journal`]
/// does. `contribution_projection_apply` touches neither the journal nor any row read here.
async fn journal_snapshot_replacement(
    connection: &mut PgConnection,
    operator: &str,
    snapshot_digest: String,
    recorded_at: i64,
    records: &[(ContributionRecordWrite, String)],
    sequences: &[i64],
    history_retention_before: Option<i64>,
) -> Result<(), AttemptError> {
    let event = StoreEvent::ServiceSnapshotReplaced {
        operator_principal: operator.to_owned(),
        service_snapshot_sha256: snapshot_digest,
    };
    match (sequences.first(), sequences.last()) {
        (Some(first), Some(last))
            if records
                .iter()
                .any(|(record, _)| record.projection.is_some()) =>
        {
            let update = ProjectionUpdate {
                operator,
                first: *first,
                last: *last,
                recorded_at,
                event: to_json(&event)?,
                history_retention_before,
                purge_limit: i64::try_from(MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT).map_err(
                    |_| StoreError::Backend {
                        reason: "business history purge bound is not PostgreSQL-representable"
                            .to_owned(),
                    },
                )?,
            };
            if records.len() == 1 && update.try_fresh(connection).await? {
                return Ok(());
            }
            update.general(connection).await?;
            Ok(())
        }
        _ => {
            sqlx::query(
                r#"WITH purged_history AS (
                    DELETE FROM business_history WHERE ctid IN (
                        SELECT ctid FROM business_history WHERE operator_principal = $1
                        AND recorded_at_unix_seconds < $4
                        ORDER BY recorded_at_unix_seconds, event_position LIMIT $5))
                INSERT INTO journal ("sequence", recorded_at_unix_seconds, event)
                SELECT COALESCE(MAX("sequence"), 0) + 1, $2, $3 FROM journal"#,
            )
            .bind(operator)
            .bind(recorded_at)
            .bind(to_json(&event)?)
            .bind(history_retention_before)
            .bind(
                i64::try_from(MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT).map_err(|_| {
                    StoreError::Backend {
                        reason: "business history purge bound is not PostgreSQL-representable"
                            .to_owned(),
                    }
                })?,
            )
            .execute(connection)
            .await?;
            Ok(())
        }
    }
}

struct ProjectionUpdate<'a> {
    operator: &'a str,
    first: i64,
    last: i64,
    recorded_at: i64,
    event: serde_json::Value,
    history_retention_before: Option<i64>,
    purge_limit: i64,
}

impl ProjectionUpdate<'_> {
    async fn fresh(&self, connection: &mut PgConnection) -> Result<bool, AttemptError> {
        Ok(sqlx::query_scalar(include_str!("fresh_projection.sql"))
            .bind(self.operator)
            .bind(self.first)
            .bind(self.recorded_at)
            .bind(&self.event)
            .bind(self.history_retention_before)
            .bind(self.purge_limit)
            .fetch_one(connection)
            .await?)
    }

    async fn general(&self, connection: &mut PgConnection) -> Result<(), AttemptError> {
        sqlx::query(
            r#"WITH purged_history AS (
                DELETE FROM business_history WHERE ctid IN (
                    SELECT ctid FROM business_history WHERE operator_principal = $1
                    AND recorded_at_unix_seconds < $6
                    ORDER BY recorded_at_unix_seconds, event_position LIMIT $7)),
            appended AS (
                INSERT INTO journal ("sequence", recorded_at_unix_seconds, event)
                SELECT COALESCE(MAX("sequence"), 0) + 1, $4, $5 FROM journal)
            SELECT contribution_projection_apply($1, $2, $3)"#,
        )
        .bind(self.operator)
        .bind(self.first)
        .bind(self.last)
        .bind(self.recorded_at)
        .bind(&self.event)
        .bind(self.history_retention_before)
        .bind(self.purge_limit)
        .execute(connection)
        .await?;
        Ok(())
    }

    #[cfg(not(ratahq_test_projection_parity))]
    async fn try_fresh(&self, connection: &mut PgConnection) -> Result<bool, AttemptError> {
        self.fresh(connection).await
    }

    #[cfg(ratahq_test_projection_parity)]
    async fn try_fresh(&self, connection: &mut PgConnection) -> Result<bool, AttemptError> {
        use sqlx::Connection;

        // Both trials start from the same state; neither can publish a second journal entry.
        let mut trial = connection.begin().await?;
        if !self.fresh(&mut trial).await? {
            trial.rollback().await?;
            return Ok(false);
        }
        let fast = self.state(&mut trial).await?;
        trial.rollback().await?;

        let mut trial = connection.begin().await?;
        self.general(&mut trial).await?;
        let general = self.state(&mut trial).await?;
        trial.rollback().await?;
        if fast != general {
            return Err(StoreError::Backend {
                reason: "fresh projection drift: fast and general updater state differ".to_owned(),
            }
            .into());
        }
        self.fresh(connection).await
    }

    #[cfg(ratahq_test_projection_parity)]
    async fn state(
        &self,
        connection: &mut PgConnection,
    ) -> Result<serde_json::Value, AttemptError> {
        Ok(
            sqlx::query_scalar(include_str!("fresh_projection_state.sql"))
                .bind(self.operator)
                .fetch_one(connection)
                .await?,
        )
    }
}

impl PostgresStore {
    pub(crate) async fn put_service_snapshot_impl(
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
                // Compare and replace inside one SERIALIZABLE transaction. An absent row
                // has no lock; concurrent inserts collide or SSI aborts, then retry observes
                // the winning revision and returns a conflict rather than clobbering it.
                let current: Option<i64> = sqlx::query_scalar(
                    "SELECT revision FROM service_snapshots \
                     WHERE operator_principal = $1 FOR UPDATE",
                )
                .bind(&operator)
                .fetch_optional(&mut *connection)
                .await?;
                let current = current.map(revision_from_row).transpose()?;
                if current != expected {
                    return Err(AttemptError::Refused(StoreError::RevisionConflict {
                        expected: expected.map(|revision| revision.0),
                        found: current.map(|revision| revision.0),
                    }));
                }
                let next = SnapshotRevision(match current {
                    Some(revision) => {
                        revision
                            .0
                            .checked_add(1)
                            .ok_or_else(|| StoreError::Backend {
                                reason: "service snapshot revision numbering is exhausted"
                                    .to_owned(),
                            })?
                    }
                    None => 1,
                });
                let next_column = revision_for_row(next)?;
                sqlx::query("DELETE FROM service_snapshots WHERE operator_principal = $1")
                    .bind(&operator)
                    .execute(&mut *connection)
                    .await?;
                sqlx::query(
                    "INSERT INTO service_snapshots \
                     (operator_principal, snapshot_bytes, snapshot_sha256, revision) \
                     VALUES ($1, $2, $3, $4)",
                )
                .bind(&operator)
                .bind(&bytes)
                .bind(&digest)
                .bind(next_column)
                .execute(&mut *connection)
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

    pub(crate) async fn get_service_snapshot_impl(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<StoredServiceSnapshot>, StoreError> {
        // Writer pool: this is the single writer's start-up read and its exact readback after
        // an unacknowledged write, which must not queue behind concurrent Passport reads.
        let row = sqlx::query(
            "SELECT CASE WHEN octet_length(snapshot_bytes) <= $2 THEN snapshot_bytes END AS snapshot_bytes, \
             snapshot_sha256, revision FROM service_snapshots WHERE operator_principal = $1",
        )
        .bind(operator.as_str())
        .bind(ratahq_store::MAX_SERVICE_SNAPSHOT_BYTES as i64)
        .fetch_optional(&self.writer)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        // One MVCC statement: never transfer an oversized historical/corrupt row.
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

    pub(crate) async fn put_service_snapshot_and_operation_impl(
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

    pub(crate) async fn put_service_snapshot_and_operation_with_history_impl(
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
        for record in records {
            check_contribution_record(record)?;
        }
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
                    expected,
                    expected_record_count,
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
                    snapshot_digest,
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

    pub(crate) async fn list_operations_for_history_backfill_impl(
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

    pub(crate) async fn get_operation_impl(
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

    pub(crate) async fn get_operation_by_id_impl(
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
}
