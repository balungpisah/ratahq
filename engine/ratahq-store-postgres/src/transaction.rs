//! Serializable whole-attempt retry and commit-ambiguity classification.

use crate::{MAX_TRANSACTION_ATTEMPTS, PostgresStore};
use ratahq_store::StoreError;
use sqlx::PgConnection;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

/// Backoff granularity between retried attempts. Deliberately small: the retryable classes
/// are short concurrency conflicts, not overload signals.
const RETRY_BACKOFF_STEP: Duration = Duration::from_millis(5);

/// Boxed future returned by one transaction attempt body.
type AttemptFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, AttemptError>> + Send + 'a>>;

/// Internal attempt outcome. Kept separate from [`StoreError`] so the retry classifier can
/// still see the SQLSTATE; refusals carry the already-decided contract error through
/// untouched.
pub(crate) enum AttemptError {
    Refused(StoreError),
    /// Failed before `COMMIT` was sent: the transaction provably did not commit.
    Sql(sqlx::Error),
    /// Failed while awaiting `COMMIT`: committed or not, unless the server answered with a
    /// definitive serialization abort.
    Commit(sqlx::Error),
}

fn sqlstate_of(error: &sqlx::Error) -> Option<String> {
    match error {
        sqlx::Error::Database(database) => database.code().map(|code| code.into_owned()),
        _ => None,
    }
}

/// Retry classification, per the persistence decision card.
///
/// - `40001` serialization failure and `40P01` deadlock detected are proven pre-commit
///   aborts: the transaction did not commit, so re-running the complete attempt is safe.
/// - `23505` unique violations not already classified at their write site mean a concurrent
///   insert won first. Re-running re-reads that row and resolves deterministically to an
///   idempotent success or immutable conflict. An operation-id collision is refused at insert.
///
/// Everything else — domain conflict, invalid input, connection loss, syntax, permissions —
/// is not a serialization retry.
pub(crate) fn is_retryable_sqlstate(code: Option<&str>) -> bool {
    matches!(code, Some("40001" | "40P01" | "23505"))
}

/// A `COMMIT` answered with one of these SQLSTATEs rolled the transaction back: PostgreSQL
/// raises serialization failures and deadlocks before the commit record is written. Every other
/// commit-time failure — lost connection, cancellation, a FATAL termination that may follow a
/// local commit — is ambiguous and never retried here.
pub(crate) fn is_commit_abort_sqlstate(code: Option<&str>) -> bool {
    matches!(code, Some("40001" | "40P01"))
}

fn describe_sql_error(error: &sqlx::Error, attempts: u32, retryable: bool) -> String {
    match (sqlstate_of(error), retryable) {
        (Some(code), true) => {
            format!("postgres error {code} still retryable after {attempts} attempts: {error}")
        }
        (Some(code), false) => format!("postgres error {code}: {error}"),
        (None, _) => format!("postgres error: {error}"),
    }
}

impl From<sqlx::Error> for AttemptError {
    fn from(error: sqlx::Error) -> Self {
        Self::Sql(error)
    }
}

impl From<StoreError> for AttemptError {
    fn from(error: StoreError) -> Self {
        Self::Refused(error)
    }
}

impl PostgresStore {
    /// Run one attempt inside a `SERIALIZABLE` transaction, retrying the complete attempt on
    /// a retryable SQLSTATE up to [`MAX_TRANSACTION_ATTEMPTS`] times.
    ///
    /// A driver failure is classified by where it happened. Before `COMMIT` is sent (pool
    /// acquisition, `BEGIN`, any statement in the attempt) the transaction cannot have
    /// committed, so it surfaces as [`StoreError::NotCommitted`]. A `COMMIT` answered with a
    /// serialization abort (`40001`/`40P01`) is likewise a definitive rollback. Any other
    /// failure while awaiting `COMMIT` stays the ambiguous [`StoreError::Backend`].
    pub(crate) async fn in_serializable_transaction<T, F>(
        &self,
        mut attempt: F,
    ) -> Result<T, StoreError>
    where
        F: FnMut(&mut PgConnection) -> AttemptFuture<'_, T> + Send,
        T: Send,
    {
        let mut attempts: u32 = 0;
        loop {
            attempts += 1;
            match self.try_once(&mut attempt).await {
                Ok(value) => return Ok(value),
                // A refusal is a decided outcome of the domain contract (conflict, refused
                // record, serialization). Retrying it would only produce it again.
                Err(AttemptError::Refused(error)) => return Err(error),
                Err(AttemptError::Sql(error)) => {
                    let retryable = is_retryable_sqlstate(sqlstate_of(&error).as_deref());
                    if retryable && attempts < MAX_TRANSACTION_ATTEMPTS {
                        tokio::time::sleep(RETRY_BACKOFF_STEP * attempts).await;
                        continue;
                    }
                    return Err(StoreError::NotCommitted {
                        reason: describe_sql_error(&error, attempts, retryable),
                    });
                }
                Err(AttemptError::Commit(error)) => {
                    let code = sqlstate_of(&error);
                    let aborted = is_commit_abort_sqlstate(code.as_deref());
                    if aborted && attempts < MAX_TRANSACTION_ATTEMPTS {
                        tokio::time::sleep(RETRY_BACKOFF_STEP * attempts).await;
                        continue;
                    }
                    let reason = format!(
                        "commit failed: {}",
                        describe_sql_error(&error, attempts, aborted)
                    );
                    return Err(if aborted {
                        StoreError::NotCommitted { reason }
                    } else {
                        StoreError::Backend { reason }
                    });
                }
            }
        }
    }

    async fn try_once<T, F>(&self, attempt: &mut F) -> Result<T, AttemptError>
    where
        F: FnMut(&mut PgConnection) -> AttemptFuture<'_, T> + Send,
        T: Send,
    {
        // The isolation level rides on BEGIN itself: one round trip, and the same guarantee as
        // a `SET TRANSACTION` issued as the transaction's first statement.
        #[cfg(ratahq_write_path_profile)]
        let mut timing = crate::timing::PgTiming::start("pg-transaction");
        #[cfg(ratahq_write_path_profile)]
        let mut connection = self.writer.acquire().await?;
        #[cfg(ratahq_write_path_profile)]
        timing.mark("acquire");
        #[cfg(ratahq_write_path_profile)]
        let mut transaction =
            sqlx::Connection::begin_with(&mut *connection, "BEGIN ISOLATION LEVEL SERIALIZABLE")
                .await?;
        #[cfg(not(ratahq_write_path_profile))]
        let mut transaction = self
            .writer
            .begin_with("BEGIN ISOLATION LEVEL SERIALIZABLE")
            .await?;
        #[cfg(ratahq_write_path_profile)]
        timing.mark("begin");
        let value = attempt(&mut transaction).await?;
        #[cfg(ratahq_write_path_profile)]
        timing.mark("attempt");
        // Failure here is the ambiguous case documented at the crate root: the transaction
        // may or may not have committed. Everything above failed before COMMIT was sent.
        transaction.commit().await.map_err(AttemptError::Commit)?;
        #[cfg(ratahq_write_path_profile)]
        timing.mark("commit");
        Ok(value)
    }
}
