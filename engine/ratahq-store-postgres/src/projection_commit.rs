//! Transaction-bound contribution projection updates.
//!
//! The service-operation module owns the commit orchestration and disposition fences.  This
//! module owns the SQL that materializes a contribution projection as part of that same
//! serializable transaction, including the fresh-partition fast path and its parity oracle.
//! Nothing here writes the store-global journal: an authority commit does not append to it.

use crate::transaction::AttemptError;
use ratahq_store::{ContributionRecordWrite, MAX_AUXILIARY_PURGE_PER_COMMIT, StoreError};
use sqlx::PgConnection;

/// Apply the committed ledger batch to the contribution projection and run the bounded
/// business-history retention purge (when `history_retention_before` is given) inside the
/// commit's transaction. A batch without projection fields only purges.
/// `contribution_projection_apply` touches no row read here.
pub(crate) async fn apply_commit_projection(
    connection: &mut PgConnection,
    operator: &str,
    records: &[(ContributionRecordWrite, String)],
    sequences: &[i64],
    history_retention_before: Option<i64>,
) -> Result<(), AttemptError> {
    let purge_limit =
        i64::try_from(MAX_AUXILIARY_PURGE_PER_COMMIT).map_err(|_| StoreError::Backend {
            reason: "business history purge bound is not PostgreSQL-representable".to_owned(),
        })?;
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
                history_retention_before,
                purge_limit,
            };
            if records.len() == 1 && update.try_fresh(connection).await? {
                return Ok(());
            }
            update.general(connection).await?;
            Ok(())
        }
        _ => match history_retention_before {
            None => Ok(()),
            Some(before) => {
                sqlx::query(
                    "DELETE FROM business_history WHERE ctid IN ( \
                     SELECT ctid FROM business_history WHERE operator_principal = $1 \
                     AND recorded_at_unix_seconds < $2 \
                     ORDER BY recorded_at_unix_seconds, event_position LIMIT $3)",
                )
                .bind(operator)
                .bind(before)
                .bind(purge_limit)
                .execute(connection)
                .await?;
                Ok(())
            }
        },
    }
}
struct ProjectionUpdate<'a> {
    operator: &'a str,
    first: i64,
    last: i64,
    history_retention_before: Option<i64>,
    purge_limit: i64,
}
impl ProjectionUpdate<'_> {
    async fn fresh(&self, connection: &mut PgConnection) -> Result<bool, AttemptError> {
        Ok(sqlx::query_scalar(include_str!("fresh_projection.sql"))
            .bind(self.operator)
            .bind(self.first)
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
                    AND recorded_at_unix_seconds < $4
                    ORDER BY recorded_at_unix_seconds, event_position LIMIT $5))
            SELECT contribution_projection_apply($1, $2, $3)"#,
        )
        .bind(self.operator)
        .bind(self.first)
        .bind(self.last)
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

        // Both trials start from the same state and are rolled back before the real apply.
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
