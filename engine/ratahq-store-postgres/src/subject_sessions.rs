//! Durable subject sessions (`docs/plans/end-person-authentication.md` §3, P2).

use ratahq_engine::OperatorPrincipal;
use ratahq_store::{
    MAX_AUXILIARY_PURGE_PER_COMMIT, StoreError, SubjectSessionRecord, check_subject_session,
    check_subject_session_revocation_reason,
};
use sqlx::Row;
use sqlx::postgres::PgRow;

use crate::PostgresStore;
use crate::transaction::autocommit_failed;

fn representable(value: u64, label: &str) -> Result<i64, StoreError> {
    i64::try_from(value).map_err(|_| StoreError::RecordRefused {
        reason: format!("{label} is not PostgreSQL-representable"),
    })
}

fn unreadable(error: impl std::fmt::Display) -> StoreError {
    StoreError::Backend {
        reason: format!("stored subject session is unreadable: {error}"),
    }
}

fn unsigned(row: &PgRow, column: &str) -> Result<u64, StoreError> {
    u64::try_from(row.try_get::<i64, _>(column).map_err(unreadable)?).map_err(unreadable)
}

fn decode(row: &PgRow) -> Result<SubjectSessionRecord, StoreError> {
    let revoked: Option<i64> = row.try_get("revoked_at_unix_seconds").map_err(unreadable)?;
    let version: i16 = row.try_get("verifier_key_version").map_err(unreadable)?;
    let record = SubjectSessionRecord {
        operator_principal: row.try_get("operator_principal").map_err(unreadable)?,
        verifier: row.try_get("verifier").map_err(unreadable)?,
        verifier_key_version: u16::try_from(version).map_err(unreadable)?,
        family: row.try_get("family").map_err(unreadable)?,
        application_id: row.try_get("application_id").map_err(unreadable)?,
        class: row.try_get("class").map_err(unreadable)?,
        anchor: row.try_get("anchor").map_err(unreadable)?,
        issued_at_unix_seconds: unsigned(row, "issued_at_unix_seconds")?,
        last_used_at_unix_seconds: unsigned(row, "last_used_at_unix_seconds")?,
        idle_timeout_seconds: unsigned(row, "idle_timeout_seconds")?,
        absolute_expires_at_unix_seconds: unsigned(row, "absolute_expires_at_unix_seconds")?,
        revoked_at_unix_seconds: revoked
            .map(|at| u64::try_from(at).map_err(unreadable))
            .transpose()?,
        revocation_reason: row.try_get("revocation_reason").map_err(unreadable)?,
    };
    check_subject_session(&record).map_err(unreadable)?;
    Ok(record)
}

const COLUMNS: &str = "operator_principal, verifier, verifier_key_version, family, application_id, \
    class, anchor, issued_at_unix_seconds, last_used_at_unix_seconds, idle_timeout_seconds, \
    absolute_expires_at_unix_seconds, revoked_at_unix_seconds, revocation_reason";

impl PostgresStore {
    pub(crate) async fn put_subject_session_impl(
        &self,
        operator: &OperatorPrincipal,
        session: &SubjectSessionRecord,
    ) -> Result<(), StoreError> {
        check_subject_session(session)?;
        if session.operator_principal != operator.as_str() {
            return Err(StoreError::RecordRefused {
                reason: "subject session operator does not match its store partition".to_owned(),
            });
        }
        let mut connection = self.autocommit_connection().await?;
        sqlx::query(
            "INSERT INTO subject_sessions
             (operator_principal, verifier, verifier_key_version, family, application_id, class,
              anchor, issued_at_unix_seconds, last_used_at_unix_seconds, idle_timeout_seconds,
              absolute_expires_at_unix_seconds, revoked_at_unix_seconds, revocation_reason)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13)",
        )
        .bind(&session.operator_principal)
        .bind(&session.verifier)
        .bind(i16::try_from(session.verifier_key_version).map_err(|_| {
            StoreError::RecordRefused {
                reason: "subject session key version is not PostgreSQL-representable".to_owned(),
            }
        })?)
        .bind(&session.family)
        .bind(&session.application_id)
        .bind(&session.class)
        .bind(&session.anchor)
        .bind(representable(
            session.issued_at_unix_seconds,
            "session issue time",
        )?)
        .bind(representable(
            session.last_used_at_unix_seconds,
            "session use time",
        )?)
        .bind(representable(
            session.idle_timeout_seconds,
            "session idle timeout",
        )?)
        .bind(representable(
            session.absolute_expires_at_unix_seconds,
            "session expiry",
        )?)
        .bind(
            session
                .revoked_at_unix_seconds
                .map(|at| representable(at, "session revocation time"))
                .transpose()?,
        )
        .bind(&session.revocation_reason)
        .execute(&mut *connection)
        .await
        .map_err(|error| {
            if error
                .as_database_error()
                .is_some_and(|database| database.is_unique_violation())
            {
                StoreError::IdempotencyConflict {
                    key: "subject-session".to_owned(),
                }
            } else {
                autocommit_failed(error)
            }
        })?;
        Ok(())
    }

    pub(crate) async fn get_subject_session_impl(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
    ) -> Result<Option<SubjectSessionRecord>, StoreError> {
        // Sessions are read on the writer pool: a use is immediately followed by a touch or a
        // revocation, and a lagging read must never resurrect a just-revoked session.
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {COLUMNS} FROM subject_sessions WHERE operator_principal = $1 AND verifier = $2"
        )))
        .bind(operator.as_str())
        .bind(verifier)
        .fetch_optional(&self.writer)
        .await
        .map_err(|error| StoreError::Backend {
            reason: error.to_string(),
        })?;
        row.as_ref().map(decode).transpose()
    }

    pub(crate) async fn touch_subject_session_impl(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
        last_used_at_unix_seconds: u64,
    ) -> Result<bool, StoreError> {
        let mut connection = self.autocommit_connection().await?;
        let result = sqlx::query(
            "UPDATE subject_sessions
             SET last_used_at_unix_seconds = GREATEST(last_used_at_unix_seconds, $3)
             WHERE operator_principal = $1 AND verifier = $2 AND revoked_at_unix_seconds IS NULL",
        )
        .bind(operator.as_str())
        .bind(verifier)
        .bind(representable(
            last_used_at_unix_seconds,
            "session use time",
        )?)
        .execute(&mut *connection)
        .await
        .map_err(autocommit_failed)?;
        Ok(result.rows_affected() == 1)
    }

    pub(crate) async fn revoke_subject_session_impl(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
        reason: &str,
        now_unix_seconds: u64,
    ) -> Result<bool, StoreError> {
        check_subject_session_revocation_reason(reason)?;
        let revoked_at = representable(now_unix_seconds, "session revocation time")?;
        let mut connection = self.autocommit_connection().await?;
        let result = sqlx::query(
            "UPDATE subject_sessions
             SET revoked_at_unix_seconds = $3, revocation_reason = $4
             WHERE operator_principal = $1 AND verifier = $2 AND revoked_at_unix_seconds IS NULL",
        )
        .bind(operator.as_str())
        .bind(verifier)
        .bind(revoked_at)
        .bind(reason)
        .execute(&mut *connection)
        .await
        .map_err(autocommit_failed)?;
        Ok(result.rows_affected() == 1)
    }

    pub(crate) async fn revoke_subject_session_family_impl(
        &self,
        operator: &OperatorPrincipal,
        family: &str,
        reason: &str,
        now_unix_seconds: u64,
    ) -> Result<u64, StoreError> {
        check_subject_session_revocation_reason(reason)?;
        let revoked_at = representable(now_unix_seconds, "session revocation time")?;
        let mut connection = self.autocommit_connection().await?;
        let result = sqlx::query(
            "UPDATE subject_sessions
             SET revoked_at_unix_seconds = $3, revocation_reason = $4
             WHERE operator_principal = $1 AND family = $2 AND revoked_at_unix_seconds IS NULL",
        )
        .bind(operator.as_str())
        .bind(family)
        .bind(revoked_at)
        .bind(reason)
        .execute(&mut *connection)
        .await
        .map_err(autocommit_failed)?;
        Ok(result.rows_affected())
    }

    pub(crate) async fn purge_subject_sessions_impl(
        &self,
        operator: &OperatorPrincipal,
        before_unix_seconds: u64,
    ) -> Result<u64, StoreError> {
        let cutoff = representable(before_unix_seconds, "session purge cutoff")?;
        let mut connection = self.autocommit_connection().await?;
        let result = sqlx::query(
            "DELETE FROM subject_sessions WHERE (operator_principal, verifier) IN (
                 SELECT operator_principal, verifier FROM subject_sessions
                 WHERE operator_principal = $1 AND absolute_expires_at_unix_seconds < $2
                 ORDER BY absolute_expires_at_unix_seconds, verifier
                 LIMIT $3)",
        )
        .bind(operator.as_str())
        .bind(cutoff)
        .bind(MAX_AUXILIARY_PURGE_PER_COMMIT as i64)
        .execute(&mut *connection)
        .await
        .map_err(autocommit_failed)?;
        Ok(result.rows_affected())
    }
}
