//! Gapless journal append, paging, high-water observation, and row mapping.

use crate::PostgresStore;
use crate::rows::{from_json, read_failed, to_json};
use crate::transaction::AttemptError;
use ratahq_store::{JournalRecord, MAX_JOURNAL_PAGE, StoreError, StoreEvent};
use serde_json::Value;
use sqlx::PgConnection;
use sqlx::Row;

/// Translate a journal page request into database bounds, or `None` when no row can match.
pub(crate) fn journal_bounds(after_sequence: u64, limit: usize) -> Option<(i64, i64)> {
    if limit == 0 {
        return None;
    }
    // No stored sequence can exceed `i64::MAX`, so an `after` at or above it excludes
    // everything rather than overflowing.
    let after = i64::try_from(after_sequence).ok()?;
    let limit = i64::try_from(limit.min(MAX_JOURNAL_PAGE)).unwrap_or(i64::MAX);
    Some((after, limit))
}

fn journal_row(row: &sqlx::postgres::PgRow) -> Result<JournalRecord, StoreError> {
    let sequence: i64 = row.try_get("sequence").map_err(read_failed)?;
    let recorded_at: i64 = row
        .try_get("recorded_at_unix_seconds")
        .map_err(read_failed)?;
    let event: Value = row.try_get("event").map_err(read_failed)?;
    Ok(JournalRecord {
        sequence: u64::try_from(sequence).map_err(|_| StoreError::Backend {
            reason: format!("journal row has non-positive sequence {sequence}"),
        })?,
        recorded_at_unix_seconds: u64::try_from(recorded_at).map_err(|_| StoreError::Backend {
            reason: format!("journal row has negative recorded_at {recorded_at}"),
        })?,
        event: from_json(event, "journal event")?,
    })
}

/// Append one journal record with the next gapless sequence, inside the caller's
/// transaction. The maximum is read and the successor written in the same statement and the
/// same serializable transaction as the mutation being recorded, so either both are visible
/// or neither is.
pub(crate) async fn append_journal(
    connection: &mut PgConnection,
    recorded_at: i64,
    event: StoreEvent,
) -> Result<(), AttemptError> {
    let payload = to_json(&event)?;
    sqlx::query(
        r#"INSERT INTO journal ("sequence", recorded_at_unix_seconds, event)
           SELECT COALESCE(MAX("sequence"), 0) + 1, $1, $2 FROM journal"#,
    )
    .bind(recorded_at)
    .bind(payload)
    .execute(connection)
    .await?;
    Ok(())
}

impl PostgresStore {
    pub(crate) async fn journal_impl(
        &self,
        after_sequence: u64,
        limit: usize,
    ) -> Result<Vec<JournalRecord>, StoreError> {
        let Some((after, limit)) = journal_bounds(after_sequence, limit) else {
            return Ok(Vec::new());
        };
        let rows = sqlx::query(
            r#"SELECT "sequence", recorded_at_unix_seconds, event FROM journal
               WHERE "sequence" > $1 ORDER BY "sequence" ASC LIMIT $2"#,
        )
        .bind(after)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(read_failed)?;
        rows.iter().map(journal_row).collect()
    }

    pub(crate) async fn journal_high_water_impl(&self) -> Result<u64, StoreError> {
        // One aggregate probe over the sequence primary key: row count equals the
        // high water if and only if the journal is gapless from 1, and the events
        // themselves are never loaded. An empty journal reports (0, NULL).
        let row: (i64, Option<i64>) =
            sqlx::query_as(r#"SELECT COUNT(*), MAX("sequence") FROM journal"#)
                .fetch_one(&self.pool)
                .await
                .map_err(read_failed)?;
        let rows = u64::try_from(row.0).map_err(|_| StoreError::Backend {
            reason: "stored journal row count is not a count".to_owned(),
        })?;
        let high_water = row.1.map_or(Ok(0), |sequence| {
            u64::try_from(sequence).map_err(|_| StoreError::Backend {
                reason: "stored journal high water is not a sequence".to_owned(),
            })
        })?;
        if rows == high_water {
            Ok(high_water)
        } else {
            Err(StoreError::JournalNotGapless { rows, high_water })
        }
    }

    pub(crate) async fn journal_head_impl(&self) -> Result<u64, StoreError> {
        // MAX over the sequence primary key is one index descent; no row count, so the
        // probe does not grow with the journal.
        let head: Option<i64> = sqlx::query_scalar(r#"SELECT MAX("sequence") FROM journal"#)
            .fetch_one(&self.pool)
            .await
            .map_err(read_failed)?;
        head.map_or(Ok(0), |sequence| {
            u64::try_from(sequence).map_err(|_| StoreError::Backend {
                reason: "stored journal head is not a sequence".to_owned(),
            })
        })
    }
}
