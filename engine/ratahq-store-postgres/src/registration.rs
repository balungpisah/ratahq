//! Registration archives, status challenges, and bounded auxiliary retention.

use crate::PostgresStore;
use crate::rows::{from_json, read_failed, to_json};
use crate::transaction::AttemptError;
use ratahq_engine::OperatorPrincipal;
use ratahq_store::{
    MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT, RegistrationArchiveRecord, StatusChallengeRecord,
    StoreError, check_registration_archive, check_status_challenge, check_store_key,
};
use serde_json::Value;
use sqlx::PgConnection;
use sqlx::Row;

pub(crate) async fn persist_registration_archive(
    connection: &mut PgConnection,
    archive: &RegistrationArchiveRecord,
) -> Result<(), AttemptError> {
    let archive_json = to_json(archive)?;
    if archive.decision.is_none() {
        sqlx::query(
            "INSERT INTO registration_archives
             (operator_principal, request_id, application_id, key_id, verifying_key,
              scope_tenant_id, filed_at_unix_seconds, pending_expires_at_unix_seconds,
              retention_deadline_unix_seconds, archive)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
        )
        .bind(&archive.operator_principal)
        .bind(&archive.request_id)
        .bind(&archive.application_id)
        .bind(&archive.key_id)
        .bind(archive.verifying_key.as_slice())
        .bind(&archive.scope_tenant_id)
        .bind(i64::try_from(archive.filed_at_unix_seconds).map_err(|_| {
            AttemptError::Refused(StoreError::RecordRefused {
                reason: "registration archive filing time is not PostgreSQL-representable"
                    .to_owned(),
            })
        })?)
        .bind(
            i64::try_from(archive.pending_expires_at_unix_seconds).map_err(|_| {
                AttemptError::Refused(StoreError::RecordRefused {
                    reason: "registration archive expiry is not PostgreSQL-representable"
                        .to_owned(),
                })
            })?,
        )
        .bind(
            i64::try_from(archive.retention_deadline_unix_seconds).map_err(|_| {
                AttemptError::Refused(StoreError::RecordRefused {
                    reason: "registration archive retention is not PostgreSQL-representable"
                        .to_owned(),
                })
            })?,
        )
        .bind(archive_json)
        .execute(&mut *connection)
        .await
        .map_err(|error| {
            if error
                .as_database_error()
                .is_some_and(|database| database.is_unique_violation())
            {
                AttemptError::Refused(StoreError::IdempotencyConflict {
                    key: format!("{}:{}", archive.operator_principal, archive.request_id),
                })
            } else {
                AttemptError::from(error)
            }
        })?;
    } else {
        let expected_status = archive
            .decision
            .as_ref()
            .map(|decision| decision.status.as_str());
        let updated = sqlx::query(
            "UPDATE registration_archives SET archive = $3, scope_tenant_id = $4,
                    retention_deadline_unix_seconds = $5
             WHERE operator_principal = $1 AND request_id = $2 AND archive->>'decision' IS NULL",
        )
        .bind(&archive.operator_principal)
        .bind(&archive.request_id)
        .bind(archive_json)
        .bind(&archive.scope_tenant_id)
        .bind(
            i64::try_from(archive.retention_deadline_unix_seconds).map_err(|_| {
                AttemptError::Refused(StoreError::RecordRefused {
                    reason: "registration archive retention is not PostgreSQL-representable"
                        .to_owned(),
                })
            })?,
        )
        .execute(&mut *connection)
        .await?;
        if updated.rows_affected() != 1 {
            let existing = sqlx::query_scalar::<_, Value>(
                "SELECT archive FROM registration_archives
                 WHERE operator_principal = $1 AND request_id = $2",
            )
            .bind(&archive.operator_principal)
            .bind(&archive.request_id)
            .fetch_optional(&mut *connection)
            .await?;
            let existing = existing
                .map(|value| from_json::<RegistrationArchiveRecord>(value, "registration archive"))
                .transpose()
                .map_err(AttemptError::Refused)?;
            if existing
                .as_ref()
                .and_then(|record| record.decision.as_ref())
                .is_some_and(|decision| Some(decision.status.as_str()) == expected_status)
            {
                // A convergent re-decision records a new operation/history row while retaining
                // the original archive decision and provenance.
                return Ok(());
            }
            return Err(AttemptError::Refused(StoreError::RecordRefused {
                reason: "registration archive is missing its pending filing or already decided"
                    .to_owned(),
            }));
        }
    }
    Ok(())
}

/// Bounded physical cleanup of expired registration archives and status challenges. Both have
/// logical expiry at the service boundary; this keeps the durable tables from growing forever.
/// The ctid batches are part of the commit transaction, so a later refusal rolls them back.
pub(crate) async fn purge_expired_auxiliary_rows(
    connection: &mut PgConnection,
    operator: &str,
    now: i64,
) -> Result<(), AttemptError> {
    let purge_limit =
        i64::try_from(MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT).map_err(|_| StoreError::Backend {
            reason: "auxiliary retention purge bound is not PostgreSQL-representable".to_owned(),
        })?;
    sqlx::query(
        "DELETE FROM registration_archives WHERE ctid IN (
             SELECT ctid FROM registration_archives
             WHERE operator_principal = $1 AND retention_deadline_unix_seconds < $2
             ORDER BY retention_deadline_unix_seconds, request_id LIMIT $3)",
    )
    .bind(operator)
    .bind(now)
    .bind(purge_limit)
    .execute(&mut *connection)
    .await?;
    sqlx::query(
        "DELETE FROM status_challenges WHERE ctid IN (
             SELECT ctid FROM status_challenges
             WHERE operator_principal = $1 AND expires_at_unix_seconds < $2
             ORDER BY expires_at_unix_seconds, challenge_id LIMIT $3)",
    )
    .bind(operator)
    .bind(now)
    .bind(purge_limit)
    .execute(connection)
    .await?;
    Ok(())
}

impl PostgresStore {
    pub(crate) async fn get_registration_archive_impl(
        &self,
        operator: &OperatorPrincipal,
        request_id: &str,
    ) -> Result<Option<RegistrationArchiveRecord>, StoreError> {
        check_store_key(request_id, "registration archive request id")?;
        let row = sqlx::query(
            "SELECT archive, scope_tenant_id FROM registration_archives
             WHERE operator_principal = $1 AND request_id = $2",
        )
        .bind(operator.as_str())
        .bind(request_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        row.map(|row| {
            let archive: RegistrationArchiveRecord = from_json(
                row.try_get("archive").map_err(read_failed)?,
                "registration archive",
            )?;
            check_registration_archive(&archive)?;
            let scope_tenant_id: Option<String> =
                row.try_get("scope_tenant_id").map_err(read_failed)?;
            if archive.operator_principal != operator.as_str()
                || archive.request_id != request_id
                || archive.scope_tenant_id != scope_tenant_id
            {
                return Err(StoreError::Backend {
                    reason: "stored registration archive identity or scope disagrees with its key"
                        .to_owned(),
                });
            }
            Ok(archive)
        })
        .transpose()
    }

    pub(crate) async fn registration_archives_impl(
        &self,
        operator: &OperatorPrincipal,
        application_id: &str,
        key_id: &str,
        verifying_key: &[u8; 32],
    ) -> Result<Vec<RegistrationArchiveRecord>, StoreError> {
        check_store_key(application_id, "registration archive application id")?;
        check_store_key(key_id, "registration archive key id")?;
        let rows = sqlx::query(
            "SELECT archive FROM registration_archives
             WHERE operator_principal = $1 AND application_id = $2 AND key_id = $3
               AND verifying_key = $4
             ORDER BY filed_at_unix_seconds, request_id",
        )
        .bind(operator.as_str())
        .bind(application_id)
        .bind(key_id)
        .bind(verifying_key.as_slice())
        .fetch_all(&self.pool)
        .await
        .map_err(read_failed)?;
        rows.into_iter()
            .map(|row| {
                let archive: RegistrationArchiveRecord = from_json(
                    row.try_get("archive").map_err(read_failed)?,
                    "registration archive",
                )?;
                check_registration_archive(&archive)?;
                Ok(archive)
            })
            .collect()
    }

    pub(crate) async fn put_registration_archive_impl(
        &self,
        operator: &OperatorPrincipal,
        archive: &RegistrationArchiveRecord,
    ) -> Result<(), StoreError> {
        check_registration_archive(archive)?;
        if archive.operator_principal != operator.as_str() {
            return Err(StoreError::RecordRefused {
                reason: "registration archive operator does not match its store partition"
                    .to_owned(),
            });
        }
        let archive_json = to_json(archive)?;
        let expected_json = archive_json.clone();
        let result = sqlx::query(
            "INSERT INTO registration_archives
             (operator_principal, request_id, application_id, key_id, verifying_key,
              scope_tenant_id, filed_at_unix_seconds, pending_expires_at_unix_seconds,
              retention_deadline_unix_seconds, archive)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
             ON CONFLICT (operator_principal, request_id) DO NOTHING",
        )
        .bind(&archive.operator_principal)
        .bind(&archive.request_id)
        .bind(&archive.application_id)
        .bind(&archive.key_id)
        .bind(archive.verifying_key.as_slice())
        .bind(&archive.scope_tenant_id)
        .bind(i64::try_from(archive.filed_at_unix_seconds).map_err(|_| {
            StoreError::RecordRefused {
                reason: "registration archive filing time is not PostgreSQL-representable"
                    .to_owned(),
            }
        })?)
        .bind(
            i64::try_from(archive.pending_expires_at_unix_seconds).map_err(|_| {
                StoreError::RecordRefused {
                    reason: "registration archive expiry is not PostgreSQL-representable"
                        .to_owned(),
                }
            })?,
        )
        .bind(
            i64::try_from(archive.retention_deadline_unix_seconds).map_err(|_| {
                StoreError::RecordRefused {
                    reason: "registration archive retention is not PostgreSQL-representable"
                        .to_owned(),
                }
            })?,
        )
        .bind(archive_json)
        .execute(&self.writer)
        .await
        .map_err(|error| StoreError::NotCommitted {
            reason: error.to_string(),
        })?;
        if result.rows_affected() == 0 {
            let existing = sqlx::query_scalar::<_, Value>(
                "SELECT archive FROM registration_archives
                 WHERE operator_principal = $1 AND request_id = $2",
            )
            .bind(operator.as_str())
            .bind(&archive.request_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(read_failed)?;
            if existing
                .as_ref()
                .is_some_and(|value| *value == expected_json)
            {
                return Ok(());
            }
            return Err(StoreError::IdempotencyConflict {
                key: format!("{}:{}", operator, archive.request_id),
            });
        }
        Ok(())
    }

    pub(crate) async fn put_status_challenge_impl(
        &self,
        operator: &OperatorPrincipal,
        challenge: &StatusChallengeRecord,
    ) -> Result<(), StoreError> {
        check_status_challenge(challenge)?;
        if challenge.operator_principal != operator.as_str() {
            return Err(StoreError::RecordRefused {
                reason: "status challenge operator does not match its store partition".to_owned(),
            });
        }
        sqlx::query(
            "INSERT INTO status_challenges
             (operator_principal, challenge_id, application_id, key_id, verifying_key,
              nonce_digest, issued_at_unix_seconds, expires_at_unix_seconds)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
        )
        .bind(&challenge.operator_principal)
        .bind(&challenge.challenge_id)
        .bind(&challenge.application_id)
        .bind(&challenge.key_id)
        .bind(challenge.verifying_key.as_slice())
        .bind(&challenge.nonce_digest)
        .bind(
            i64::try_from(challenge.issued_at_unix_seconds).map_err(|_| {
                StoreError::RecordRefused {
                    reason: "status challenge issue time is not PostgreSQL-representable"
                        .to_owned(),
                }
            })?,
        )
        .bind(
            i64::try_from(challenge.expires_at_unix_seconds).map_err(|_| {
                StoreError::RecordRefused {
                    reason: "status challenge expiry is not PostgreSQL-representable".to_owned(),
                }
            })?,
        )
        .execute(&self.writer)
        .await
        .map_err(|error| {
            if error
                .as_database_error()
                .is_some_and(|database| database.is_unique_violation())
            {
                StoreError::IdempotencyConflict {
                    key: challenge.challenge_id.clone(),
                }
            } else {
                StoreError::NotCommitted {
                    reason: error.to_string(),
                }
            }
        })?;
        Ok(())
    }

    pub(crate) async fn consume_status_challenge_impl(
        &self,
        operator: &OperatorPrincipal,
        challenge_id: &str,
        now_unix_seconds: u64,
    ) -> Result<Option<StatusChallengeRecord>, StoreError> {
        check_store_key(challenge_id, "status challenge id")?;
        let now = i64::try_from(now_unix_seconds).map_err(|_| StoreError::RecordRefused {
            reason: "status challenge clock is not PostgreSQL-representable".to_owned(),
        })?;
        let row = sqlx::query(
            "DELETE FROM status_challenges
             WHERE operator_principal = $1 AND challenge_id = $2
               AND expires_at_unix_seconds >= $3
             RETURNING operator_principal, challenge_id, application_id, key_id, verifying_key,
                       nonce_digest, issued_at_unix_seconds, expires_at_unix_seconds",
        )
        .bind(operator.as_str())
        .bind(challenge_id)
        .bind(now)
        .fetch_optional(&self.writer)
        .await
        .map_err(|error| StoreError::NotCommitted {
            reason: error.to_string(),
        })?;
        let Some(row) = row else {
            return Ok(None);
        };
        let bytes: Vec<u8> = row.try_get("verifying_key").map_err(read_failed)?;
        let verifying_key: [u8; 32] = bytes.try_into().map_err(|_| StoreError::Backend {
            reason: "stored status challenge verifying key is not 32 bytes".to_owned(),
        })?;
        let challenge = StatusChallengeRecord {
            operator_principal: row.try_get("operator_principal").map_err(read_failed)?,
            challenge_id: row.try_get("challenge_id").map_err(read_failed)?,
            application_id: row.try_get("application_id").map_err(read_failed)?,
            key_id: row.try_get("key_id").map_err(read_failed)?,
            verifying_key,
            nonce_digest: row.try_get("nonce_digest").map_err(read_failed)?,
            issued_at_unix_seconds: u64::try_from(
                row.try_get::<i64, _>("issued_at_unix_seconds")
                    .map_err(read_failed)?,
            )
            .map_err(|_| StoreError::Backend {
                reason: "stored status challenge issue time is negative".to_owned(),
            })?,
            expires_at_unix_seconds: u64::try_from(
                row.try_get::<i64, _>("expires_at_unix_seconds")
                    .map_err(read_failed)?,
            )
            .map_err(|_| StoreError::Backend {
                reason: "stored status challenge expiry is negative".to_owned(),
            })?,
        };
        check_status_challenge(&challenge)?;
        Ok(Some(challenge))
    }

    pub(crate) async fn get_status_challenge_impl(
        &self,
        operator: &OperatorPrincipal,
        challenge_id: &str,
    ) -> Result<Option<StatusChallengeRecord>, StoreError> {
        check_store_key(challenge_id, "status challenge id")?;
        let row = sqlx::query(
            "SELECT operator_principal, challenge_id, application_id, key_id, verifying_key,
                    nonce_digest, issued_at_unix_seconds, expires_at_unix_seconds
             FROM status_challenges
             WHERE operator_principal = $1 AND challenge_id = $2",
        )
        .bind(operator.as_str())
        .bind(challenge_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let bytes: Vec<u8> = row.try_get("verifying_key").map_err(read_failed)?;
        let verifying_key: [u8; 32] = bytes.try_into().map_err(|_| StoreError::Backend {
            reason: "stored status challenge verifying key is not 32 bytes".to_owned(),
        })?;
        let challenge = StatusChallengeRecord {
            operator_principal: row.try_get("operator_principal").map_err(read_failed)?,
            challenge_id: row.try_get("challenge_id").map_err(read_failed)?,
            application_id: row.try_get("application_id").map_err(read_failed)?,
            key_id: row.try_get("key_id").map_err(read_failed)?,
            verifying_key,
            nonce_digest: row.try_get("nonce_digest").map_err(read_failed)?,
            issued_at_unix_seconds: u64::try_from(
                row.try_get::<i64, _>("issued_at_unix_seconds")
                    .map_err(read_failed)?,
            )
            .map_err(|_| StoreError::Backend {
                reason: "stored status challenge issue time is negative".to_owned(),
            })?,
            expires_at_unix_seconds: u64::try_from(
                row.try_get::<i64, _>("expires_at_unix_seconds")
                    .map_err(read_failed)?,
            )
            .map_err(|_| StoreError::Backend {
                reason: "stored status challenge expiry is negative".to_owned(),
            })?,
        };
        check_status_challenge(&challenge)?;
        Ok(Some(challenge))
    }
}
