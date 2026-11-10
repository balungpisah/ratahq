//! Transaction-bound contribution projection updates and journal publication.
//!
//! The service-operation module owns the commit orchestration and disposition fences.  This
//! module owns the SQL that materializes a contribution projection as part of that same
//! serializable transaction, including the fresh-partition fast path and its parity oracle.

use crate::rows::to_json;
use crate::transaction::AttemptError;
use ratahq_store::{
    ContributionRecordWrite, MAX_AUXILIARY_PURGE_PER_COMMIT, StoreError, StoreEvent,
};
use sqlx::PgConnection;

/// Journal the snapshot replacement when `snapshot_digest` is given (the legacy commit; an
/// authority commit passes `None` and appends nothing). When the ledger batch carries
/// projection fields, the journal append rides with the projection update: a data-modifying
/// WITH query always runs to completion, and it reads and extends the gapless sequence exactly
/// as the ordinary journal append does. `contribution_projection_apply` touches neither the
/// journal nor any row read here.
pub(crate) async fn journal_snapshot_replacement(
    connection: &mut PgConnection,
    operator: &str,
    snapshot_digest: Option<String>,
    recorded_at: i64,
    records: &[(ContributionRecordWrite, String)],
    sequences: &[i64],
    history_retention_before: Option<i64>,
) -> Result<(), AttemptError> {
    let event = snapshot_digest
        .map(|service_snapshot_sha256| {
            to_json(&StoreEvent::ServiceSnapshotReplaced {
                operator_principal: operator.to_owned(),
                service_snapshot_sha256,
            })
        })
        .transpose()?;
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
                event,
                history_retention_before,
                purge_limit: i64::try_from(MAX_AUXILIARY_PURGE_PER_COMMIT).map_err(|_| {
                    StoreError::Backend {
                        reason: "business history purge bound is not PostgreSQL-representable"
                            .to_owned(),
                    }
                })?,
            };
            if records.len() == 1 && update.try_fresh(connection).await? {
                return Ok(());
            }
            update.general(connection).await?;
            Ok(())
        }
        _ if event.is_none() && history_retention_before.is_none() => Ok(()),
        _ => {
            sqlx::query(
                r#"WITH purged_history AS (
                    DELETE FROM business_history WHERE ctid IN (
                        SELECT ctid FROM business_history WHERE operator_principal = $1
                        AND recorded_at_unix_seconds < $4
                        ORDER BY recorded_at_unix_seconds, event_position LIMIT $5))
                INSERT INTO journal ("sequence", recorded_at_unix_seconds, event)
                SELECT COALESCE(MAX("sequence"), 0) + 1, $2, $3 FROM journal
                HAVING $3::jsonb IS NOT NULL"#,
            )
            .bind(operator)
            .bind(recorded_at)
            .bind(event)
            .bind(history_retention_before)
            .bind(i64::try_from(MAX_AUXILIARY_PURGE_PER_COMMIT).map_err(|_| {
                StoreError::Backend {
                    reason: "business history purge bound is not PostgreSQL-representable"
                        .to_owned(),
                }
            })?)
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
    event: Option<serde_json::Value>,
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
                SELECT COALESCE(MAX("sequence"), 0) + 1, $4, $5 FROM journal
                HAVING $5::jsonb IS NOT NULL)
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
