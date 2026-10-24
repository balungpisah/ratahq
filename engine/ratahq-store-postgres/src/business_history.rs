//! Business-history cursor fences, atomic append/retention, and scoped reads.

use crate::PostgresStore;
use crate::rows::{from_json, read_failed, revision_for_row, revision_from_row, to_json};
use crate::transaction::AttemptError;
use ratahq_engine::OperatorPrincipal;
use ratahq_store::{
    BusinessHistoryEvent, BusinessHistoryPage, BusinessHistoryQuery,
    MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT, MAX_BUSINESS_HISTORY_SCAN_WINDOW, SnapshotRevision,
    StoreError, check_business_history_event, check_business_history_query, check_history_scope,
    check_store_key,
};
use sqlx::PgConnection;
use sqlx::Row;

/// Append an ordered batch and its durable cursor reservation in one statement.
/// Retention runs afterward so it can see newly appended expired events. Any
/// missing insert is a conflict and rolls back the entire enclosing transaction.
pub(crate) async fn append_business_history_rows(
    connection: &mut PgConnection,
    operator: &str,
    events: &[BusinessHistoryEvent],
    service_revision: i64,
) -> Result<(), AttemptError> {
    let count = i64::try_from(events.len()).map_err(|_| StoreError::Backend {
        reason: "business history position numbering is exhausted".to_owned(),
    })?;
    let revision = u64::try_from(service_revision).map_err(|_| StoreError::Backend {
        reason: "business history service revision is not representable".to_owned(),
    })?;
    let mut persisted = events.to_vec();
    for event in &mut persisted {
        i16::try_from(event.schema_version).map_err(|_| StoreError::RecordRefused {
            reason: "business history schema version is not PostgreSQL-representable".to_owned(),
        })?;
        i64::try_from(event.recorded_at_unix_seconds).map_err(|_| StoreError::RecordRefused {
            reason: "business history recorded time is not PostgreSQL-representable".to_owned(),
        })?;
        event.service_revision = revision;
        if event.coverage_revision == 0 {
            event.coverage_revision = revision;
        }
    }
    let result = sqlx::query(include_str!("append_history.sql"))
        .bind(operator)
        .bind(count)
        .bind(i64::MAX - count)
        .bind(to_json(&persisted)?)
        .fetch_one(connection)
        .await?;
    if result
        .try_get::<Option<i64>, _>("high_water")
        .map_err(read_failed)?
        .is_none()
    {
        return Err(AttemptError::Refused(StoreError::Backend {
            reason: "business history position numbering is exhausted".to_owned(),
        }));
    }
    if let Some(key) = result
        .try_get::<Option<String>, _>("conflicting_event")
        .map_err(read_failed)?
    {
        return Err(AttemptError::Refused(StoreError::IdempotencyConflict {
            key,
        }));
    }
    Ok(())
}

/// Bounded, oldest-first business-history retention: each transaction erases at most
/// [`MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT`] expired rows, so a long idle gap cannot turn the
/// purge into an O(backlog) statement. Later appends drain the remainder.
pub(crate) async fn purge_business_history(
    connection: &mut PgConnection,
    operator: &str,
    retention_before: i64,
) -> Result<(), AttemptError> {
    let purge_limit =
        i64::try_from(MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT).map_err(|_| StoreError::Backend {
            reason: "business history purge bound is not PostgreSQL-representable".to_owned(),
        })?;
    sqlx::query(
        "DELETE FROM business_history WHERE ctid IN (
           SELECT ctid FROM business_history
           WHERE operator_principal = $1 AND recorded_at_unix_seconds < $2
           ORDER BY recorded_at_unix_seconds, event_position
           LIMIT $3)",
    )
    .bind(operator)
    .bind(retention_before)
    .bind(purge_limit)
    .execute(connection)
    .await?;
    Ok(())
}

fn history_scope_matches(
    left: &ratahq_store::HistoryScope,
    right: &ratahq_store::HistoryScope,
) -> bool {
    match (left, right) {
        (
            ratahq_store::HistoryScope::Workload {
                client_id: left_client,
                application_id: left_application,
                tenant_id: left_tenant,
            },
            ratahq_store::HistoryScope::Workload {
                client_id: right_client,
                application_id: right_application,
                tenant_id: right_tenant,
            },
        ) => {
            left_client == right_client
                && left_application == right_application
                && left_tenant == right_tenant
        }
        (
            ratahq_store::HistoryScope::Tenant { tenant_id: left },
            ratahq_store::HistoryScope::Tenant { tenant_id: right },
        ) => left == right,
        (
            ratahq_store::HistoryScope::Workload {
                tenant_id: left, ..
            },
            ratahq_store::HistoryScope::Tenant { tenant_id: right },
        )
        | (
            ratahq_store::HistoryScope::Tenant { tenant_id: left },
            ratahq_store::HistoryScope::Workload {
                tenant_id: right, ..
            },
        ) => left == right,
    }
}

impl PostgresStore {
    pub(crate) async fn append_business_history_impl(
        &self,
        operator: &OperatorPrincipal,
        events: &[BusinessHistoryEvent],
        retention_before_unix_seconds: u64,
    ) -> Result<(), StoreError> {
        for event in events {
            check_business_history_event(event)?;
        }
        let operator = operator.to_string();
        let retention_before = i64::try_from(retention_before_unix_seconds).map_err(|_| {
            StoreError::RecordRefused {
                reason: "business history retention cutoff is not PostgreSQL-representable"
                    .to_owned(),
            }
        })?;
        self.in_serializable_transaction(move |connection| {
            let operator = operator.clone();
            let events = events.to_vec();
            Box::pin(async move {
                let service_revision: i64 = sqlx::query_scalar(
                    "SELECT COALESCE(revision, 0) FROM service_snapshots WHERE operator_principal = $1",
                )
                .bind(&operator)
                .fetch_optional(&mut *connection)
                .await?
                .flatten()
                .unwrap_or(0);
                append_business_history_rows(
                    &mut *connection,
                    &operator,
                    &events,
                    service_revision,
                )
                .await?;
                purge_business_history(&mut *connection, &operator, retention_before).await?;
                Ok(())
            })
        })
        .await
    }

    pub(crate) async fn business_history_impl(
        &self,
        operator: &OperatorPrincipal,
        query: &BusinessHistoryQuery,
    ) -> Result<BusinessHistoryPage, StoreError> {
        check_business_history_query(query)?;
        let operator_name = operator.to_string();
        let retention_before =
            i64::try_from(query.retention_before_unix_seconds).map_err(|_| {
                StoreError::RecordRefused {
                    reason: "business history retention cutoff is not PostgreSQL-representable"
                        .to_owned(),
                }
            })?;
        let upper_revision = match query.upper_revision {
            Some(value) => value,
            None => sqlx::query_scalar::<_, Option<i64>>(
                "SELECT revision FROM service_snapshots WHERE operator_principal = $1",
            )
            .bind(&operator_name)
            .fetch_one(&self.pool)
            .await
            .map_err(read_failed)?
            .map(revision_from_row)
            .transpose()?
            .map(|revision| revision.0)
            .unwrap_or(0),
        };
        let after = query.cursor_position.unwrap_or(0);
        let scan_window =
            i64::try_from(MAX_BUSINESS_HISTORY_SCAN_WINDOW).map_err(|_| StoreError::Backend {
                reason: "business history scan window is not PostgreSQL-representable".to_owned(),
            })?;
        let kind = query.kind.map(|value| value.as_str());
        let state = query.state.as_deref();
        let identifier = query.identifier.as_deref();
        let from = query
            .from_unix_seconds
            .map(|value| {
                i64::try_from(value).map_err(|_| StoreError::RecordRefused {
                    reason: "history lower time bound is not PostgreSQL-representable".to_owned(),
                })
            })
            .transpose()?;
        let to = query
            .to_unix_seconds
            .map(|value| {
                i64::try_from(value).map_err(|_| StoreError::RecordRefused {
                    reason: "history upper time bound is not PostgreSQL-representable".to_owned(),
                })
            })
            .transpose()?;
        let workload_coordinates = match &query.scope {
            ratahq_store::HistoryScope::Workload {
                client_id,
                application_id,
                ..
            } => Some((client_id.as_str(), application_id.as_str())),
            ratahq_store::HistoryScope::Tenant { .. } => None,
        };
        // The scan window is an index-only range over business_history_scope_position, so every
        // page examines at most MAX_BUSINESS_HISTORY_SCAN_WINDOW rows however selective the
        // filters are. One statement keeps the window bound and its matches in one snapshot.
        let mut statement = sqlx::query(
            "WITH scan_window AS MATERIALIZED (
               SELECT event_position FROM business_history
               WHERE operator_principal = $1 AND scope_tenant_id = $4 AND event_position > $2
               ORDER BY event_position LIMIT $14
             ), matched AS (
               SELECT history.event_position, history.service_revision,
                      history.recorded_at_unix_seconds, history.event
               FROM scan_window
               JOIN business_history AS history
                 ON history.operator_principal = $1
                AND history.event_position = scan_window.event_position
               WHERE history.service_revision <= $3
                 AND history.scope_tenant_id = $4
                 AND (($5::text IS NULL AND $6::text IS NULL)
                      OR (scope_kind = 'workload' AND scope_client_id = $5 AND scope_application_id = $6))
                 AND ($7::text IS NULL OR event_kind = $7)
                 AND ($8::text IS NULL OR result_state = $8)
                 AND ($9::bigint IS NULL OR recorded_at_unix_seconds >= $9)
                 AND ($10::bigint IS NULL OR recorded_at_unix_seconds <= $10)
                 AND recorded_at_unix_seconds >= $11
                 AND ($12::text IS NULL OR strpos(event_id, $12) > 0 OR strpos(target_id, $12) > 0
                      OR strpos(target_secondary_id, $12) > 0 OR strpos(summary->>'idempotency_key', $12) > 0)
               ORDER BY history.event_position LIMIT $13
             )
             SELECT bounds.examined, bounds.last_examined, matched.event_position,
                    matched.service_revision, matched.recorded_at_unix_seconds, matched.event
             FROM (SELECT count(*) AS examined, max(event_position) AS last_examined
                   FROM scan_window) AS bounds
             LEFT JOIN matched ON true
             ORDER BY matched.event_position",
        )
            .bind(&operator_name)
            .bind(i64::try_from(after).map_err(|_| StoreError::RecordRefused {
                reason: "history cursor is not PostgreSQL-representable".to_owned(),
            })?)
            .bind(revision_for_row(SnapshotRevision(upper_revision))?);
        statement = statement.bind(query.scope.tenant_id());
        if let Some((client_id, application_id)) = workload_coordinates {
            statement = statement.bind(client_id).bind(application_id);
        } else {
            statement = statement
                .bind(Option::<&str>::None)
                .bind(Option::<&str>::None);
        }
        statement = statement
            .bind(kind)
            .bind(state)
            .bind(from)
            .bind(to)
            .bind(retention_before)
            .bind(identifier)
            .bind(i64::from(query.limit) + 1)
            .bind(scan_window);
        let rows = statement.fetch_all(&self.pool).await.map_err(read_failed)?;
        let mut examined = 0_i64;
        let mut last_examined = None;
        let mut events = Vec::with_capacity(query.limit as usize + 1);
        for row in rows.into_iter().take(query.limit as usize + 1) {
            examined = row.try_get::<i64, _>("examined").map_err(read_failed)?;
            last_examined = row
                .try_get::<Option<i64>, _>("last_examined")
                .map_err(read_failed)?;
            let Some(position) = row
                .try_get::<Option<i64>, _>("event_position")
                .map_err(read_failed)?
            else {
                continue;
            };
            let position: u64 = u64::try_from(position).map_err(|_| StoreError::Backend {
                reason: "stored business history position is negative".to_owned(),
            })?;
            let persisted_revision = u64::try_from(
                row.try_get::<i64, _>("service_revision")
                    .map_err(read_failed)?,
            )
            .map_err(|_| StoreError::Backend {
                reason: "stored business history revision is negative".to_owned(),
            })?;
            let persisted_recorded_at = u64::try_from(
                row.try_get::<i64, _>("recorded_at_unix_seconds")
                    .map_err(read_failed)?,
            )
            .map_err(|_| StoreError::Backend {
                reason: "stored business history recorded time is negative".to_owned(),
            })?;
            let mut event: BusinessHistoryEvent = from_json(
                row.try_get("event").map_err(read_failed)?,
                "business history",
            )?;
            if event.event_position != 0 && event.event_position != position {
                return Err(StoreError::Backend {
                    reason: "stored business history position disagrees with its key".to_owned(),
                });
            }
            if event.service_revision != persisted_revision {
                return Err(StoreError::Backend {
                    reason: "stored business history revision disagrees with its key".to_owned(),
                });
            }
            if event.recorded_at_unix_seconds != persisted_recorded_at {
                return Err(StoreError::Backend {
                    reason: "stored business history recorded time disagrees with its key"
                        .to_owned(),
                });
            }
            event.event_position = position;
            check_business_history_event(&event)?;
            events.push(event);
        }
        let next_cursor_position = if events.len() > query.limit as usize {
            Some(events[query.limit as usize - 1].event_position)
        } else if examined == scan_window {
            let last = last_examined.ok_or_else(|| StoreError::Backend {
                reason: "business history scan window lost its last position".to_owned(),
            })?;
            Some(u64::try_from(last).map_err(|_| StoreError::Backend {
                reason: "stored business history position is negative".to_owned(),
            })?)
        } else {
            None
        };
        events.truncate(query.limit as usize);
        Ok(BusinessHistoryPage {
            events,
            next_cursor_position,
            upper_revision,
            retention_before_unix_seconds: query.retention_before_unix_seconds,
        })
    }

    pub(crate) async fn business_history_detail_impl(
        &self,
        operator: &OperatorPrincipal,
        scope: &ratahq_store::HistoryScope,
        event_id: &str,
        retention_before_unix_seconds: u64,
    ) -> Result<Option<BusinessHistoryEvent>, StoreError> {
        check_history_scope(scope)?;
        check_store_key(event_id, "business history event id")?;
        let retention_before = i64::try_from(retention_before_unix_seconds).map_err(|_| {
            StoreError::RecordRefused {
                reason: "business history retention cutoff is not PostgreSQL-representable"
                    .to_owned(),
            }
        })?;
        let row = sqlx::query(
            "SELECT event_position, service_revision, recorded_at_unix_seconds, event
             FROM business_history
             WHERE operator_principal = $1 AND event_id = $2
               AND recorded_at_unix_seconds >= $3",
        )
        .bind(operator.as_str())
        .bind(event_id)
        .bind(retention_before)
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let position = u64::try_from(
            row.try_get::<i64, _>("event_position")
                .map_err(read_failed)?,
        )
        .map_err(|_| StoreError::Backend {
            reason: "stored business history position is negative".to_owned(),
        })?;
        let persisted_revision = u64::try_from(
            row.try_get::<i64, _>("service_revision")
                .map_err(read_failed)?,
        )
        .map_err(|_| StoreError::Backend {
            reason: "stored business history revision is negative".to_owned(),
        })?;
        let persisted_recorded_at = u64::try_from(
            row.try_get::<i64, _>("recorded_at_unix_seconds")
                .map_err(read_failed)?,
        )
        .map_err(|_| StoreError::Backend {
            reason: "stored business history recorded time is negative".to_owned(),
        })?;
        let mut event: BusinessHistoryEvent = from_json(
            row.try_get("event").map_err(read_failed)?,
            "business history",
        )?;
        if event.event_position != 0 && event.event_position != position {
            return Err(StoreError::Backend {
                reason: "stored business history position disagrees with its key".to_owned(),
            });
        }
        if event.service_revision != persisted_revision {
            return Err(StoreError::Backend {
                reason: "stored business history revision disagrees with its key".to_owned(),
            });
        }
        if event.recorded_at_unix_seconds != persisted_recorded_at {
            return Err(StoreError::Backend {
                reason: "stored business history recorded time disagrees with its key".to_owned(),
            });
        }
        event.event_position = position;
        if !history_scope_matches(&event.scope, scope) {
            return Ok(None);
        }
        check_business_history_event(&event)?;
        Ok(Some(event))
    }
}
