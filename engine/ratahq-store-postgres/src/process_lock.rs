//! One process at a time may write one operator's records.
//!
//! The serving process and every offline command that writes hold the same PostgreSQL session
//! advisory lock on a connection of their own. The revision check of each authority commit stays
//! the guarantee against lost updates; this lock makes the second process refuse before it reads,
//! so a command beside a running service never leaves that service on old state.
//!
//! PostgreSQL releases the lock when the session ends, so a crashed process leaves nothing to
//! clean up. The lock needs a direct server session: a transaction-mode connection pooler would
//! break it.

use std::{str::FromStr, time::Duration};

use sqlx::{ConnectOptions, Connection, PgConnection, postgres::PgConnectOptions};

/// First key of the advisory lock, so that it cannot meet another use of advisory locks.
const LOCK_NAMESPACE: i32 = 0x5261_7461;
/// Bound on one connection attempt or one round trip.
const STEP_TIMEOUT: Duration = Duration::from_secs(5);
/// How often a waiting process tries again.
const RETRY_INTERVAL: Duration = Duration::from_millis(200);
/// The server ends the session of a holder that vanished without closing it (host or network
/// loss) after about 25 seconds, and never ends an idle one.
const SESSION_OPTIONS: [(&str, &str); 6] = [
    ("statement_timeout", "5s"),
    ("idle_session_timeout", "0"),
    ("tcp_keepalives_idle", "10"),
    ("tcp_keepalives_interval", "5"),
    ("tcp_keepalives_count", "3"),
    ("jit", "off"),
];

/// Why the lock was not taken.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProcessLockError {
    /// Another process holds it.
    Held,
    /// The database did not answer.
    Unavailable,
}

/// What one check of a held lock found.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProcessLockCheck {
    /// The session is alive, or was replaced and the lock taken again.
    Held,
    /// The session is gone and the lock could not be taken again yet: the database does not
    /// answer, or has not noticed the end of this process's own lost session. Check again.
    Unreachable,
    /// The session was lost and another process took the lock.
    Taken,
}

/// The held lock. Dropping it closes its connection, which releases the lock.
#[derive(Debug)]
pub struct ProcessLock {
    options: PgConnectOptions,
    operator: String,
    session: Option<PgConnection>,
    /// Backend of the last session that held the lock.
    backend: i32,
}

impl ProcessLock {
    /// Take the lock for `operator`, waiting up to `wait` for a holder that is stopping.
    pub async fn acquire(
        url: &str,
        operator: &str,
        wait: Duration,
    ) -> Result<Self, ProcessLockError> {
        let options = PgConnectOptions::from_str(url).map_err(|_| ProcessLockError::Unavailable)?;
        Self::acquire_with_options(options, operator, wait).await
    }

    /// [`Self::acquire`] with connect options a URL cannot carry conveniently.
    pub async fn acquire_with_options(
        options: PgConnectOptions,
        operator: &str,
        wait: Duration,
    ) -> Result<Self, ProcessLockError> {
        let options = options.options(SESSION_OPTIONS);
        let deadline = tokio::time::Instant::now() + wait;
        let mut session = connect(&options).await?;
        while !try_lock(&mut session, operator).await? {
            if tokio::time::Instant::now() >= deadline {
                return Err(ProcessLockError::Held);
            }
            tokio::time::sleep(RETRY_INTERVAL).await;
        }
        let backend = backend(&mut session).await?;
        Ok(Self {
            options,
            operator: operator.to_owned(),
            session: Some(session),
            backend,
        })
    }

    /// Prove that the session, and with it the lock, is still alive. A lost session is replaced
    /// at once when nobody else has taken the lock, so a database restart alone ends nothing.
    pub async fn check(&mut self) -> ProcessLockCheck {
        // Taken out first: a session whose round trip failed or timed out is not used again.
        if let Some(mut session) = self.session.take()
            && matches!(
                tokio::time::timeout(STEP_TIMEOUT, session.ping()).await,
                Ok(Ok(()))
            )
        {
            self.session = Some(session);
            return ProcessLockCheck::Held;
        }
        self.retake().await.unwrap_or(ProcessLockCheck::Unreachable)
    }

    async fn retake(&mut self) -> Result<ProcessLockCheck, ProcessLockError> {
        let mut session = connect(&self.options).await?;
        if try_lock(&mut session, &self.operator).await? {
            self.backend = backend(&mut session).await?;
            self.session = Some(session);
            return Ok(ProcessLockCheck::Held);
        }
        Ok(match holder(&mut session, &self.operator).await? {
            Some(backend) if backend != self.backend => ProcessLockCheck::Taken,
            Some(_) | None => ProcessLockCheck::Unreachable,
        })
    }
}

async fn connect(options: &PgConnectOptions) -> Result<PgConnection, ProcessLockError> {
    bounded(options.connect()).await
}

/// The second key names the operator inside its schema: a database may hold several of each.
async fn try_lock(session: &mut PgConnection, operator: &str) -> Result<bool, ProcessLockError> {
    bounded(
        sqlx::query_scalar(
            "SELECT pg_try_advisory_lock($1, hashtext(current_schema() || '/' || $2))",
        )
        .bind(LOCK_NAMESPACE)
        .bind(operator)
        .fetch_one(session),
    )
    .await
}

async fn backend(session: &mut PgConnection) -> Result<i32, ProcessLockError> {
    bounded(sqlx::query_scalar("SELECT pg_backend_pid()").fetch_one(session)).await
}

/// The backend that holds the lock now.
async fn holder(
    session: &mut PgConnection,
    operator: &str,
) -> Result<Option<i32>, ProcessLockError> {
    bounded(
        sqlx::query_scalar(
            "SELECT pid FROM pg_locks WHERE locktype = 'advisory' AND granted AND objsubid = 2 \
             AND database = (SELECT oid FROM pg_database WHERE datname = current_database()) \
             AND classid = $1::int4::oid \
             AND objid = hashtext(current_schema() || '/' || $2)::oid",
        )
        .bind(LOCK_NAMESPACE)
        .bind(operator)
        .fetch_optional(session),
    )
    .await
}

async fn bounded<T>(
    step: impl Future<Output = Result<T, sqlx::Error>>,
) -> Result<T, ProcessLockError> {
    match tokio::time::timeout(STEP_TIMEOUT, step).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(_)) | Err(_) => Err(ProcessLockError::Unavailable),
    }
}
