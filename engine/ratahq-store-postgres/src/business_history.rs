//! Business-history cursor fences, atomic append/retention, and scoped reads.

use crate::PostgresStore;
use crate::rows::{from_json, read_failed, revision_for_row, revision_from_row, to_json};
use crate::transaction::AttemptError;
use ratahq_engine::OperatorPrincipal;
use ratahq_store::{
    BusinessHistoryEvent, BusinessHistoryPage, BusinessHistoryQuery,
    MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT, SnapshotRevision, StoreError,
    check_business_history_event, check_business_history_query, check_history_scope,
    check_store_key,
};
use sqlx::PgConnection;
use sqlx::Row;

/// Lock and return the durable per-operator history cursor fence.  It is separate from the
/// payload table so retention can erase every visible event without allowing a later append to
/// reuse an old cursor position.
pub(crate) async fn lock_business_history_high_water(
    connection: &mut PgConnection,
    operator: &str,
) -> Result<i64, AttemptError> {
    sqlx::query(
        "INSERT INTO business_history_high_water (operator_principal, event_position)
         SELECT $1, COALESCE(MAX(event_position), 0)
         FROM business_history WHERE operator_principal = $1
         ON CONFLICT (operator_principal) DO NOTHING",
    )
    .bind(operator)
    .execute(&mut *connection)
    .await?;
    Ok(sqlx::query_scalar(
        "SELECT event_position FROM business_history_high_water
         WHERE operator_principal = $1 FOR UPDATE",
    )
    .bind(operator)
    .fetch_one(&mut *connection)
    .await?)
}

async fn update_business_history_high_water(
    connection: &mut PgConnection,
    operator: &str,
    event_position: i64,
) -> Result<(), AttemptError> {
    sqlx::query(
        "UPDATE business_history_high_water SET event_position = $2
         WHERE operator_principal = $1",
    )
    .bind(operator)
    .bind(event_position)
    .execute(&mut *connection)
    .await?;
    Ok(())
}

async fn insert_business_history_row(
    connection: &mut PgConnection,
    operator: &str,
    position: i64,
    source: &BusinessHistoryEvent,
    service_revision: i64,
) -> Result<(), AttemptError> {
    let mut persisted = source.clone();
    persisted.event_position = u64::try_from(position).map_err(|_| {
        AttemptError::Refused(StoreError::Backend {
            reason: "business history position is not representable".to_owned(),
        })
    })?;
    persisted.service_revision = u64::try_from(service_revision).map_err(|_| {
        AttemptError::Refused(StoreError::Backend {
            reason: "business history service revision is not representable".to_owned(),
        })
    })?;
    if persisted.coverage_revision == 0 {
        persisted.coverage_revision = persisted.service_revision;
    }
    let event_json = to_json(&persisted)?;
    let (scope_kind, scope_client_id, scope_application_id, scope_tenant_id) =
        history_scope_columns(&persisted.scope);
    sqlx::query(
        "INSERT INTO business_history
         (operator_principal, event_position, event_id, schema_version,
          scope_kind, scope_client_id, scope_application_id, scope_tenant_id,
          actor_client_id, event_kind, target_type, target_id, target_secondary_id,
          operation_id, recorded_at_unix_seconds, result_state, summary, service_revision, event)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19)",
    )
    .bind(operator)
    .bind(position)
    .bind(&persisted.event_id)
    .bind(i16::try_from(persisted.schema_version).map_err(|_| {
        AttemptError::Refused(StoreError::RecordRefused {
            reason: "business history schema version is not PostgreSQL-representable".to_owned(),
        })
    })?)
    .bind(scope_kind)
    .bind(scope_client_id)
    .bind(scope_application_id)
    .bind(scope_tenant_id)
    .bind(&persisted.actor_client_id)
    .bind(persisted.kind.as_str())
    .bind(&persisted.target.resource_type)
    .bind(&persisted.target.resource_id)
    .bind(&persisted.target.secondary_id)
    .bind(&persisted.operation_id)
    .bind(
        i64::try_from(persisted.recorded_at_unix_seconds).map_err(|_| {
            AttemptError::Refused(StoreError::RecordRefused {
                reason: "business history recorded time is not PostgreSQL-representable".to_owned(),
            })
        })?,
    )
    .bind(&persisted.result_state)
    .bind(to_json(&persisted.summary)?)
    .bind(service_revision)
    .bind(event_json)
    .execute(connection)
    .await
    .map_err(|error| {
        if error.as_database_error().is_some_and(|database| {
            database.is_unique_violation()
                && database.constraint() == Some("business_history_event_id")
        }) {
            AttemptError::Refused(StoreError::IdempotencyConflict {
                key: persisted.event_id.clone(),
            })
        } else {
            AttemptError::from(error)
        }
    })?;
    Ok(())
}

/// Append `events` after the locked `high_water` position and advance the fence past them.
/// The caller holds the fence from [`lock_business_history_high_water`].
pub(crate) async fn insert_business_history_rows(
    connection: &mut PgConnection,
    operator: &str,
    high_water: i64,
    events: &[BusinessHistoryEvent],
    service_revision: i64,
) -> Result<(), AttemptError> {
    let mut position = high_water;
    for source in events {
        position = position.checked_add(1).ok_or_else(|| {
            AttemptError::Refused(StoreError::Backend {
                reason: "business history position numbering is exhausted".to_owned(),
            })
        })?;
        insert_business_history_row(
            &mut *connection,
            operator,
            position,
            source,
            service_revision,
        )
        .await?;
    }
    update_business_history_high_water(connection, operator, position).await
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

fn history_scope_columns(
    scope: &ratahq_store::HistoryScope,
) -> (&'static str, Option<&str>, Option<&str>, &str) {
    match scope {
        ratahq_store::HistoryScope::Workload {
            client_id,
            application_id,
            tenant_id,
        } => ("workload", Some(client_id), Some(application_id), tenant_id),
        ratahq_store::HistoryScope::Tenant { tenant_id } => ("tenant", None, None, tenant_id),
    }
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
                let high_water =
                    lock_business_history_high_water(&mut *connection, &operator).await?;
                let service_revision: i64 = sqlx::query_scalar(
                    "SELECT COALESCE(revision, 0) FROM service_snapshots WHERE operator_principal = $1",
                )
                .bind(&operator)
                .fetch_optional(&mut *connection)
                .await?
                .flatten()
                .unwrap_or(0);
                insert_business_history_rows(
                    &mut *connection,
                    &operator,
                    high_water,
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
            None => {
                let upper_probe_q = sqlx::query_scalar::<_, Option<i64>>(
                    "SELECT revision FROM service_snapshots WHERE operator_principal = $1",
                )
                .bind(&operator_name);
                crate::diag::rd_fetch!(self, "srv", "hrev", upper_probe_q, fetch_one)
                    .map_err(read_failed)?
                    .map(revision_from_row)
                    .transpose()?
                    .map(|revision| revision.0)
                    .unwrap_or(0)
            }
        };
        let after = query.cursor_position.unwrap_or(0);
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
        let mut statement = sqlx::query(
            "SELECT event_position, service_revision, recorded_at_unix_seconds, event FROM business_history
             WHERE operator_principal = $1 AND event_position > $2 AND service_revision <= $3
               AND scope_tenant_id = $4
               AND (($5::text IS NULL AND $6::text IS NULL)
                    OR (scope_kind = 'workload' AND scope_client_id = $5 AND scope_application_id = $6))
               AND ($7::text IS NULL OR event_kind = $7)
               AND ($8::text IS NULL OR result_state = $8)
               AND ($9::bigint IS NULL OR recorded_at_unix_seconds >= $9)
               AND ($10::bigint IS NULL OR recorded_at_unix_seconds <= $10)
               AND recorded_at_unix_seconds >= $11
               AND ($12::text IS NULL OR strpos(event_id, $12) > 0 OR strpos(target_id, $12) > 0
                    OR strpos(target_secondary_id, $12) > 0 OR strpos(summary->>'idempotency_key', $12) > 0)
             ORDER BY event_position LIMIT $13",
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
            .bind(i64::from(query.limit) + 1);
        let rows = crate::diag::rd_fetch!(self, "srv", "hpage", statement, fetch_all)
            .map_err(read_failed)?;
        let mut events = Vec::with_capacity(query.limit as usize);
        for row in rows.into_iter().take(query.limit as usize + 1) {
            let position: u64 = u64::try_from(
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
                    reason: "stored business history recorded time disagrees with its key"
                        .to_owned(),
                });
            }
            event.event_position = position;
            check_business_history_event(&event)?;
            events.push(event);
        }
        let next_cursor_position = (events.len() > query.limit as usize)
            .then(|| events[query.limit as usize - 1].event_position);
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
        let hist_q = sqlx::query(
            "SELECT event_position, service_revision, recorded_at_unix_seconds, event
             FROM business_history
             WHERE operator_principal = $1 AND event_id = $2
               AND recorded_at_unix_seconds >= $3",
        )
        .bind(operator.as_str())
        .bind(event_id)
        .bind(retention_before);
        let row = crate::diag::rd_fetch!(self, "srv", "hist", hist_q, fetch_optional)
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
