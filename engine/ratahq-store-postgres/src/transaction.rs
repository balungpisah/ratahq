//! Serializable whole-attempt retry and commit-ambiguity classification.

use crate::{MAX_TRANSACTION_ATTEMPTS, PostgresStore};
use ratahq_store::StoreError;
use ratahq_telemetry::metrics::STORE_SSI_RETRIES;
use sqlx::PgConnection;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::Ordering;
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

/// SQLSTATE class 23, integrity constraint violation: the server judged the input itself, so
/// re-sending the identical statement can only be refused again.
pub(crate) fn is_integrity_violation_sqlstate(code: Option<&str>) -> bool {
    code.is_some_and(|code| code.starts_with("23"))
}

/// A failure to obtain a connection for an autocommit statement: the statement was never
/// sent, so nothing was applied.
pub(crate) fn autocommit_not_sent(error: sqlx::Error) -> StoreError {
    StoreError::NotCommitted {
        reason: describe_sql_error(&error, 1, false),
    }
}

/// The failure of one autocommit statement after it was sent. The statement is its own
/// transaction, so its answer is its commit, and the classification mirrors `COMMIT`'s:
/// an integrity-constraint violation is a definitive refusal of the input
/// ([`StoreError::RecordRefused`]); a serialization failure or deadlock is a definitive
/// rollback ([`StoreError::NotCommitted`]); anything else — a lost connection, a
/// cancellation, a server shutdown — may or may not have applied ([`StoreError::Backend`]).
/// Call sites that map one constraint to a contract outcome (a duplicate key to
/// `IdempotencyConflict`) do so before calling this.
pub(crate) fn autocommit_failed(error: sqlx::Error) -> StoreError {
    let code = sqlstate_of(&error);
    let reason = describe_sql_error(&error, 1, false);
    if is_integrity_violation_sqlstate(code.as_deref()) {
        StoreError::RecordRefused { reason }
    } else if is_commit_abort_sqlstate(code.as_deref()) {
        StoreError::NotCommitted { reason }
    } else {
        StoreError::Backend { reason }
    }
}

/// Whether the complete attempt runs again. Counts each serialization failure (`40001`) that
/// is retried.
fn retries(code: Option<&str>, retryable: bool, attempts: u32) -> bool {
    let again = retryable && attempts < MAX_TRANSACTION_ATTEMPTS;
    if again && code == Some("40001") {
        STORE_SSI_RETRIES.fetch_add(1, Ordering::Relaxed);
    }
    again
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
        attempt: F,
    ) -> Result<T, StoreError>
    where
        F: FnMut(&mut PgConnection) -> AttemptFuture<'_, T> + Send,
        T: Send,
    {
        self.in_serializable_transaction_retrying_alone(None, attempt)
            .await
    }

    /// [`Self::in_serializable_transaction`], where a retry first runs `retry_lock`, a
    /// `LOCK TABLE` statement that excludes every other transaction of the same kind.
    ///
    /// Concurrent attempts can abort each other on every round, so waiting alone does not
    /// guarantee that one gets through. `LOCK TABLE` takes no snapshot: the retry's snapshot is
    /// taken after the others have ended, and none of them can commit until it has. The lock ends
    /// with the transaction, and waiting for it is bounded by the session `lock_timeout`.
    pub(crate) async fn in_serializable_transaction_retrying_alone<T, F>(
        &self,
        retry_lock: Option<&'static str>,
        mut attempt: F,
    ) -> Result<T, StoreError>
    where
        F: FnMut(&mut PgConnection) -> AttemptFuture<'_, T> + Send,
        T: Send,
    {
        let mut attempts: u32 = 0;
        loop {
            attempts += 1;
            let lock = retry_lock.filter(|_| attempts > 1);
            match self.try_once(lock, &mut attempt).await {
                Ok(value) => return Ok(value),
                // A refusal is a decided outcome of the domain contract (conflict, refused
                // record, serialization). Retrying it would only produce it again.
                Err(AttemptError::Refused(error)) => return Err(error),
                Err(AttemptError::Sql(error)) => {
                    let code = sqlstate_of(&error);
                    let retryable = is_retryable_sqlstate(code.as_deref());
                    if retries(code.as_deref(), retryable, attempts) {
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
                    if retries(code.as_deref(), aborted, attempts) {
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

    async fn try_once<T, F>(
        &self,
        lock: Option<&'static str>,
        attempt: &mut F,
    ) -> Result<T, AttemptError>
    where
        F: FnMut(&mut PgConnection) -> AttemptFuture<'_, T> + Send,
        T: Send,
    {
        // The isolation level rides on BEGIN itself: one round trip, and the same guarantee as
        // a `SET TRANSACTION` issued as the transaction's first statement.

        let mut timing = ratahq_telemetry::Timing::start("pg-transaction");

        let mut connection = self.writer.acquire().await?;

        timing.mark("acquire");

        let mut transaction =
            sqlx::Connection::begin_with(&mut *connection, "BEGIN ISOLATION LEVEL SERIALIZABLE")
                .await?;

        timing.mark("begin");
        if let Some(lock) = lock {
            sqlx::query(lock).execute(&mut *transaction).await?;
        }
        let value = attempt(&mut transaction).await?;

        timing.mark("attempt");
        // Failure here is the ambiguous case documented at the crate root: the transaction
        // may or may not have committed. Everything above failed before COMMIT was sent.
        transaction.commit().await.map_err(AttemptError::Commit)?;

        timing.mark("commit");
        Ok(value)
    }
}

impl PostgresStore {
    /// A writer connection for one autocommit statement, classified by
    /// [`autocommit_not_sent`] when none can be had.
    pub(crate) async fn autocommit_connection(
        &self,
    ) -> Result<sqlx::pool::PoolConnection<sqlx::Postgres>, StoreError> {
        self.writer.acquire().await.map_err(autocommit_not_sent)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use sqlx::error::{DatabaseError, ErrorKind};
    use std::borrow::Cow;

    #[derive(Debug)]
    struct Sqlstate(&'static str);

    impl std::fmt::Display for Sqlstate {
        fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            write!(formatter, "synthetic error {}", self.0)
        }
    }

    impl std::error::Error for Sqlstate {}

    impl DatabaseError for Sqlstate {
        fn message(&self) -> &str {
            "synthetic"
        }

        fn code(&self) -> Option<Cow<'_, str>> {
            Some(Cow::Borrowed(self.0))
        }

        fn as_error(&self) -> &(dyn std::error::Error + Send + Sync + 'static) {
            self
        }

        fn as_error_mut(&mut self) -> &mut (dyn std::error::Error + Send + Sync + 'static) {
            self
        }

        fn into_error(self: Box<Self>) -> Box<dyn std::error::Error + Send + Sync + 'static> {
            self
        }

        fn kind(&self) -> ErrorKind {
            ErrorKind::Other
        }
    }

    fn database(code: &'static str) -> sqlx::Error {
        sqlx::Error::Database(Box::new(Sqlstate(code)))
    }

    #[test]
    fn only_a_retried_serialization_failure_is_counted() {
        let counted = |code: &str, retryable, attempts| {
            let before = STORE_SSI_RETRIES.load(Ordering::Relaxed);
            let again = retries(Some(code), retryable, attempts);
            (again, STORE_SSI_RETRIES.load(Ordering::Relaxed) - before)
        };
        assert_eq!(counted("40001", true, 1), (true, 1));
        assert_eq!(counted("40001", true, MAX_TRANSACTION_ATTEMPTS), (false, 0));
        assert_eq!(counted("40P01", true, 1), (true, 0));
        assert_eq!(counted("23505", true, 1), (true, 0));
        assert_eq!(counted("57014", false, 1), (false, 0));
    }

    #[test]
    fn autocommit_failures_are_classified_by_where_and_why_they_failed() {
        for error in [sqlx::Error::PoolTimedOut, sqlx::Error::PoolClosed] {
            assert!(matches!(
                autocommit_not_sent(error),
                StoreError::NotCommitted { .. }
            ));
        }
        for code in ["23514", "23505", "23502", "23503"] {
            assert!(
                matches!(
                    autocommit_failed(database(code)),
                    StoreError::RecordRefused { .. }
                ),
                "{code}"
            );
        }
        for code in ["40001", "40P01"] {
            assert!(
                matches!(
                    autocommit_failed(database(code)),
                    StoreError::NotCommitted { .. }
                ),
                "{code}"
            );
        }
        for error in [
            database("57014"),
            database("57P01"),
            database("53300"),
            sqlx::Error::Io(std::io::Error::other("connection reset")),
            sqlx::Error::Protocol("unexpected message".to_owned()),
        ] {
            assert!(matches!(
                autocommit_failed(error),
                StoreError::Backend { .. }
            ));
        }
    }
}
