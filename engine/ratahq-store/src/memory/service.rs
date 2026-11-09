use super::{
    InMemoryStore, MemoryOperation, append, append_business_history_rows,
    commit_service_operation_with_history, purge_expired_auxiliary_rows,
};
use ratahq_engine::OperatorPrincipal;

use crate::{
    AtomicServiceOperationOutcome, BusinessHistoryEvent, BusinessHistoryPage, BusinessHistoryQuery,
    BusinessHistoryWrite, MAX_BUSINESS_HISTORY_SCAN_WINDOW, MAX_OPERATION_HISTORY_BACKFILL_PAGE,
    MAX_STORE_KEY_BYTES, OperationKey, OperationRecord, RegistrationArchiveRecord,
    SealedServiceSnapshot, ServiceOperationWrite, ServiceStateStore, SnapshotRevision,
    StatusChallengeRecord, StoreError, StoreEvent, StoredServiceSnapshot, SubjectSessionRecord,
    bytes_sha256, check_business_history_event, check_business_history_query, check_history_scope,
    check_operation_key, check_registration_archive, check_sealed_service_snapshot,
    check_status_challenge, check_store_key, check_subject_session, history_scope_matches,
};

impl ServiceStateStore for InMemoryStore {
    async fn put_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedServiceSnapshot,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        check_sealed_service_snapshot(snapshot)?;
        let digest = bytes_sha256(&snapshot.snapshot_bytes);
        let recorded_at = self.now_unix_seconds()?;
        let operator = operator.to_string();
        self.with_state(|state| {
            let current = state
                .service_snapshots
                .get(&operator)
                .map(|stored| stored.revision);
            if current != expected {
                return Err(StoreError::RevisionConflict {
                    expected: expected.map(|revision| revision.0),
                    found: current.map(|revision| revision.0),
                });
            }
            let next = SnapshotRevision(
                current
                    .map_or(Some(1), |revision| revision.0.checked_add(1))
                    .ok_or_else(|| StoreError::Backend {
                        reason: "service snapshot revision numbering is exhausted".to_owned(),
                    })?,
            );
            state.service_snapshots.insert(
                operator.clone(),
                StoredServiceSnapshot {
                    snapshot: snapshot.clone(),
                    revision: next,
                },
            );
            append(
                state,
                recorded_at,
                StoreEvent::ServiceSnapshotReplaced {
                    operator_principal: operator,
                    service_snapshot_sha256: digest,
                },
            );
            Ok(next)
        })?
    }

    async fn get_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<StoredServiceSnapshot>, StoreError> {
        self.with_state(|state| {
            let stored = state.service_snapshots.get(operator.as_str());
            if let Some(stored) = stored {
                check_sealed_service_snapshot(&stored.snapshot)?;
            }
            Ok(stored.cloned())
        })?
    }

    async fn put_service_snapshot_and_operation(
        &self,
        operator: &OperatorPrincipal,
        write: ServiceOperationWrite<'_>,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        let empty_history = BusinessHistoryWrite {
            events: Vec::new(),
            retention_before_unix_seconds: 0,
            registration_archive: None,
        };
        self.put_service_snapshot_and_operation_with_history(operator, write, &empty_history)
            .await
    }

    async fn put_service_snapshot_and_operation_with_history(
        &self,
        operator: &OperatorPrincipal,
        write: ServiceOperationWrite<'_>,
        history: &BusinessHistoryWrite,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        commit_service_operation_with_history(self, operator, write, history)
    }

    async fn append_business_history(
        &self,
        operator: &OperatorPrincipal,
        events: &[BusinessHistoryEvent],
        retention_before_unix_seconds: u64,
    ) -> Result<(), StoreError> {
        for event in events {
            check_business_history_event(event)?;
        }
        let revision = self.with_state(|state| {
            Ok(state
                .service_snapshots
                .get(operator.as_str())
                .map_or(0, |snapshot| snapshot.revision.0))
        })??;
        self.with_state(|state| {
            append_business_history_rows(
                state,
                operator.as_str(),
                events,
                retention_before_unix_seconds,
                revision,
            )
        })??;
        Ok(())
    }

    async fn business_history(
        &self,
        operator: &OperatorPrincipal,
        query: &BusinessHistoryQuery,
    ) -> Result<BusinessHistoryPage, StoreError> {
        check_business_history_query(query)?;
        self.with_state(|state| {
            let rows = state
                .business_history
                .get(operator.as_str())
                .cloned()
                .unwrap_or_default();
            let upper_revision = query.upper_revision.unwrap_or_else(|| {
                state
                    .service_snapshots
                    .get(operator.as_str())
                    .map(|snapshot| snapshot.revision.0)
                    .unwrap_or_else(|| {
                        rows.iter()
                            .map(|event| event.service_revision)
                            .max()
                            .unwrap_or(0)
                    })
            });
            let after = query.cursor_position.unwrap_or(0);
            let scan_window = rows
                .into_iter()
                .filter(|event| {
                    event.event_position > after
                        && event.scope.tenant_id() == query.scope.tenant_id()
                })
                .take(MAX_BUSINESS_HISTORY_SCAN_WINDOW)
                .collect::<Vec<_>>();
            let last_examined = (scan_window.len() == MAX_BUSINESS_HISTORY_SCAN_WINDOW)
                .then(|| scan_window.last().map(|event| event.event_position))
                .flatten();
            let mut matching = scan_window.into_iter().filter(|event| {
                event.service_revision <= upper_revision
                    && event.recorded_at_unix_seconds >= query.retention_before_unix_seconds
                    && history_scope_matches(&event.scope, &query.scope)
                    && query.kind.is_none_or(|kind| event.kind == kind)
                    && query
                        .state
                        .as_deref()
                        .is_none_or(|state| event.result_state == state)
                    && query
                        .from_unix_seconds
                        .is_none_or(|from| event.recorded_at_unix_seconds >= from)
                    && query
                        .to_unix_seconds
                        .is_none_or(|to| event.recorded_at_unix_seconds <= to)
                    && query.identifier.as_deref().is_none_or(|needle| {
                        event.event_id.contains(needle)
                            || event.target.resource_id.contains(needle)
                            || event
                                .target
                                .secondary_id
                                .as_deref()
                                .is_some_and(|value| value.contains(needle))
                            || event
                                .summary
                                .idempotency_key
                                .as_deref()
                                .is_some_and(|value| value.contains(needle))
                    })
            });
            let mut events = matching
                .by_ref()
                .take(query.limit as usize + 1)
                .collect::<Vec<_>>();
            let next_cursor_position = if events.len() > query.limit as usize {
                Some(events[query.limit as usize - 1].event_position)
            } else {
                last_examined
            };
            events.truncate(query.limit as usize);
            Ok(BusinessHistoryPage {
                events,
                next_cursor_position,
                upper_revision,
                retention_before_unix_seconds: query.retention_before_unix_seconds,
            })
        })?
    }

    async fn list_operations_for_history_backfill(
        &self,
        operator: &OperatorPrincipal,
        after_created_at_unix_seconds: Option<u64>,
        after_operation_id: Option<&str>,
        limit: u16,
    ) -> Result<Vec<OperationRecord>, StoreError> {
        if limit == 0 || limit > MAX_OPERATION_HISTORY_BACKFILL_PAGE {
            return Err(StoreError::RecordRefused {
                reason: "operation history backfill page is outside its bound".to_owned(),
            });
        }
        if after_operation_id.is_some() != after_created_at_unix_seconds.is_some() {
            return Err(StoreError::RecordRefused {
                reason: "operation history backfill cursor is incomplete".to_owned(),
            });
        }
        if after_created_at_unix_seconds.is_some_and(|value| value > i64::MAX as u64) {
            return Err(StoreError::RecordRefused {
                reason: "operation history backfill cursor is not PostgreSQL-representable"
                    .to_owned(),
            });
        }
        if let Some(operation_id) = after_operation_id {
            check_store_key(operation_id, "operation history backfill cursor")?;
        }
        self.with_state(|state| {
            let mut rows = state
                .operations
                .iter()
                .filter(|((stored_operator, _), _)| stored_operator == operator.as_str())
                .map(|(_, stored)| stored.verified_record())
                .collect::<Result<Vec<_>, _>>()?;
            rows.sort_by(|left, right| {
                (left.created_at_unix_seconds, &left.operation_id)
                    .cmp(&(right.created_at_unix_seconds, &right.operation_id))
            });
            Ok(rows
                .into_iter()
                .filter(|operation| {
                    after_created_at_unix_seconds.is_none_or(|after| {
                        (
                            operation.created_at_unix_seconds,
                            operation.operation_id.as_str(),
                        ) > (after, after_operation_id.unwrap_or_default())
                    })
                })
                .take(usize::from(limit))
                .collect())
        })?
    }

    async fn business_history_detail(
        &self,
        operator: &OperatorPrincipal,
        scope: &crate::HistoryScope,
        event_id: &str,
        retention_before_unix_seconds: u64,
    ) -> Result<Option<BusinessHistoryEvent>, StoreError> {
        check_history_scope(scope)?;
        if event_id.is_empty() || event_id.len() > MAX_STORE_KEY_BYTES {
            return Err(StoreError::RecordRefused {
                reason: "business history event id is not canonical".to_owned(),
            });
        }
        self.with_state(|state| {
            Ok(state
                .business_history
                .get(operator.as_str())
                .and_then(|events| {
                    events.iter().find(|event| {
                        event.event_id == event_id
                            && event.recorded_at_unix_seconds >= retention_before_unix_seconds
                            && history_scope_matches(&event.scope, scope)
                    })
                })
                .cloned())
        })?
    }

    async fn get_registration_archive(
        &self,
        operator: &OperatorPrincipal,
        request_id: &str,
    ) -> Result<Option<RegistrationArchiveRecord>, StoreError> {
        check_store_key(request_id, "registration archive request id")?;
        self.with_state(|state| {
            let archive = state
                .registration_archives
                .get(&(operator.to_string(), request_id.to_owned()));
            if let Some(archive) = archive {
                check_registration_archive(archive)?;
                if archive.operator_principal != operator.as_str()
                    || archive.request_id != request_id
                {
                    return Err(StoreError::Backend {
                        reason: "stored registration archive identity disagrees with its key"
                            .to_owned(),
                    });
                }
            }
            Ok(archive.cloned())
        })?
    }

    async fn registration_archives(
        &self,
        operator: &OperatorPrincipal,
        application_id: &str,
        key_id: &str,
        verifying_key: &[u8; 32],
    ) -> Result<Vec<RegistrationArchiveRecord>, StoreError> {
        self.with_state(|state| {
            let mut rows = state
                .registration_archives
                .values()
                .filter(|archive| {
                    archive.operator_principal == operator.as_str()
                        && archive.application_id == application_id
                        && archive.key_id == key_id
                        && &archive.verifying_key == verifying_key
                })
                .cloned()
                .collect::<Vec<_>>();
            rows.sort_by(|left, right| {
                (left.filed_at_unix_seconds, &left.request_id)
                    .cmp(&(right.filed_at_unix_seconds, &right.request_id))
            });
            for row in &rows {
                check_registration_archive(row)?;
            }
            Ok(rows)
        })?
    }

    async fn put_registration_archive(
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
        self.with_state(|state| {
            let key = (operator.to_string(), archive.request_id.clone());
            if let Some(existing) = state.registration_archives.get(&key) {
                if existing == archive {
                    return Ok(());
                }
                return Err(StoreError::IdempotencyConflict {
                    key: archive.request_id.clone(),
                });
            }
            state.registration_archives.insert(key, archive.clone());
            Ok(())
        })?
    }

    async fn put_subject_session(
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
        self.with_state(|state| {
            let key = (operator.to_string(), session.verifier.clone());
            if state.subject_sessions.contains_key(&key) {
                return Err(StoreError::IdempotencyConflict {
                    key: "subject-session".to_owned(),
                });
            }
            state.subject_sessions.insert(key, session.clone());
            Ok(())
        })?
    }

    async fn get_subject_session(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
    ) -> Result<Option<SubjectSessionRecord>, StoreError> {
        self.with_state(|state| {
            state
                .subject_sessions
                .get(&(operator.to_string(), verifier.to_owned()))
                .cloned()
        })
    }

    async fn touch_subject_session(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
        last_used_at_unix_seconds: u64,
    ) -> Result<bool, StoreError> {
        self.with_state(|state| {
            match state
                .subject_sessions
                .get_mut(&(operator.to_string(), verifier.to_owned()))
            {
                Some(session) if session.revoked_at_unix_seconds.is_none() => {
                    session.last_used_at_unix_seconds = session
                        .last_used_at_unix_seconds
                        .max(last_used_at_unix_seconds);
                    true
                }
                _ => false,
            }
        })
    }

    async fn revoke_subject_session(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
        reason: &str,
        now_unix_seconds: u64,
    ) -> Result<bool, StoreError> {
        self.with_state(|state| {
            match state
                .subject_sessions
                .get_mut(&(operator.to_string(), verifier.to_owned()))
            {
                Some(session) if session.revoked_at_unix_seconds.is_none() => {
                    session.revoked_at_unix_seconds = Some(now_unix_seconds);
                    session.revocation_reason = Some(reason.to_owned());
                    true
                }
                _ => false,
            }
        })
    }

    async fn revoke_subject_session_family(
        &self,
        operator: &OperatorPrincipal,
        family: &str,
        reason: &str,
        now_unix_seconds: u64,
    ) -> Result<u64, StoreError> {
        self.with_state(|state| {
            let mut revoked = 0;
            for ((owner, _), session) in state.subject_sessions.iter_mut() {
                if owner == operator.as_str()
                    && session.family == family
                    && session.revoked_at_unix_seconds.is_none()
                {
                    session.revoked_at_unix_seconds = Some(now_unix_seconds);
                    session.revocation_reason = Some(reason.to_owned());
                    revoked += 1;
                }
            }
            revoked
        })
    }

    async fn purge_subject_sessions(
        &self,
        operator: &OperatorPrincipal,
        before_unix_seconds: u64,
    ) -> Result<u64, StoreError> {
        self.with_state(|state| {
            let expired = state
                .subject_sessions
                .iter()
                .filter(|((owner, _), session)| {
                    owner == operator.as_str()
                        && session.absolute_expires_at_unix_seconds < before_unix_seconds
                })
                .map(|(key, _)| key.clone())
                .take(crate::MAX_AUXILIARY_PURGE_PER_COMMIT)
                .collect::<Vec<_>>();
            for key in &expired {
                state.subject_sessions.remove(key);
            }
            expired.len() as u64
        })
    }

    async fn put_status_challenge(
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
        self.with_state(|state| {
            purge_expired_auxiliary_rows(state, challenge.issued_at_unix_seconds);
            let key = (operator.to_string(), challenge.challenge_id.clone());
            if state.status_challenges.contains_key(&key) {
                return Err(StoreError::IdempotencyConflict {
                    key: challenge.challenge_id.clone(),
                });
            }
            state.status_challenges.insert(key, challenge.clone());
            Ok(())
        })?
    }

    async fn get_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge_id: &str,
    ) -> Result<Option<StatusChallengeRecord>, StoreError> {
        if challenge_id.is_empty() || challenge_id.len() > MAX_STORE_KEY_BYTES {
            return Ok(None);
        }
        self.with_state(|state| {
            let challenge = state
                .status_challenges
                .get(&(operator.to_string(), challenge_id.to_owned()))
                .cloned();
            if let Some(challenge) = &challenge {
                check_status_challenge(challenge)?;
            }
            Ok(challenge)
        })?
    }

    async fn consume_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge_id: &str,
        now_unix_seconds: u64,
    ) -> Result<Option<StatusChallengeRecord>, StoreError> {
        if challenge_id.is_empty() || challenge_id.len() > MAX_STORE_KEY_BYTES {
            return Ok(None);
        }
        self.with_state(|state| {
            let key = (operator.to_string(), challenge_id.to_owned());
            let Some(challenge) = state.status_challenges.remove(&key) else {
                return Ok(None);
            };
            check_status_challenge(&challenge)?;
            if challenge.expires_at_unix_seconds < now_unix_seconds {
                return Ok(None);
            }
            Ok(Some(challenge))
        })?
    }

    async fn get_operation(
        &self,
        operator: &OperatorPrincipal,
        key: &OperationKey,
    ) -> Result<Option<OperationRecord>, StoreError> {
        check_operation_key(key)?;
        self.with_state(|state| {
            state
                .operations
                .get(&(operator.to_string(), key.clone()))
                .map(MemoryOperation::verified_record)
                .transpose()
        })?
    }

    async fn get_operation_by_id(
        &self,
        operator: &OperatorPrincipal,
        operation_id: &str,
    ) -> Result<Option<OperationRecord>, StoreError> {
        crate::check_store_key(operation_id, "operation id")?;
        self.with_state(|state| {
            let Some(key) = state
                .operation_ids
                .get(&(operator.to_string(), operation_id.to_owned()))
            else {
                return Ok(None);
            };
            state
                .operations
                .get(&(operator.to_string(), key.clone()))
                .map(MemoryOperation::verified_record)
                .transpose()
        })?
    }
}
