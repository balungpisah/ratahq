use ratahq_engine::OperatorPrincipal;

use super::{InMemoryStore, MemoryOperation, State, append};
use crate::{
    AtomicServiceOperationOutcome, AuthorityCommit, AuthorityEntityPage, AuthoritySnapshot,
    AuthoritySnapshotLimits, AuthoritySnapshotRead, AuthorityStartProbe, AuthorityTokenPage,
    BusinessHistoryEvent, BusinessHistoryPage, BusinessHistoryQuery, BusinessHistoryWrite,
    ContributionRecordKind, ContributionRecordWrite, EntityKey, EntityWrite,
    MAX_AUXILIARY_PURGE_PER_COMMIT, MAX_BUSINESS_HISTORY_SCAN_WINDOW,
    MAX_OPERATION_HISTORY_BACKFILL_PAGE, MAX_OPERATION_PURGE_PER_COMMIT, MAX_STORE_KEY_BYTES,
    OperationCommit, OperationKey, OperationRecord, RegistrationArchiveRecord,
    SealedServiceSnapshot, ServiceOperationWrite, ServiceStateStore, SnapshotRevision,
    StatusChallengeRecord, StoreError, StoreEvent, StoredContributionRecord, StoredServiceSnapshot,
    SubjectSessionRecord, TokenRow, authority_write_miss, bytes_sha256, check_authority_commit,
    check_authority_page_limit, check_authority_revisions, check_business_history_event,
    check_business_history_query, check_contribution_batch, check_entity_key, check_history_scope,
    check_operation, check_operation_key, check_registration_archive,
    check_sealed_service_snapshot, check_status_challenge, check_store_key, check_subject_session,
    check_subject_session_revocation_reason, check_token_verifier,
    contribution_chain_genesis_sha256, contribution_chain_step_sha256, contribution_kind_tag,
    contribution_record_sha256, contribution_scope_moved, history_row_in_scope,
    next_authority_revision,
};
use std::collections::BTreeMap;
use std::ops::Bound;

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

    async fn commit_authority(
        &self,
        operator: &OperatorPrincipal,
        commit: AuthorityCommit<'_>,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        commit_authority(self, operator, commit)
    }

    async fn authority_entities_page(
        &self,
        operator: &OperatorPrincipal,
        after: Option<&EntityKey>,
        limit: usize,
    ) -> Result<AuthorityEntityPage, StoreError> {
        check_authority_page_limit(limit)?;
        if let Some(after) = after {
            check_entity_key(after)?;
        }
        let operator = operator.to_string();
        let start = match after {
            Some(after) => Bound::Excluded((
                operator.clone(),
                after.collection.clone(),
                after.entity_key.clone(),
            )),
            None => Bound::Included((operator.clone(), String::new(), String::new())),
        };
        self.with_state(|state| AuthorityEntityPage {
            rows: state
                .authority_entities
                .range((start, Bound::Unbounded))
                .take_while(|((owner, _, _), _)| *owner == operator)
                .take(limit)
                .map(|(_, row)| row.clone())
                .collect(),
            revision: state
                .service_snapshots
                .get(&operator)
                .map(|stored| stored.revision),
        })
    }

    async fn authority_snapshot(
        &self,
        operator: &OperatorPrincipal,
        limits: AuthoritySnapshotLimits,
    ) -> Result<AuthoritySnapshotRead, StoreError> {
        let operator = operator.to_string();
        self.with_state(|state| {
            let entities = state
                .authority_entities
                .range((operator.clone(), String::new(), String::new())..)
                .take_while(|((owner, _, _), _)| *owner == operator)
                .map(|(_, row)| row);
            let Some(entities) = bounded(entities, limits.max_entity_rows) else {
                return AuthoritySnapshotRead::EntityRowsExceedLimit;
            };
            let tokens = state
                .authority_tokens
                .range((operator.clone(), String::new())..)
                .take_while(|((owner, _), _)| *owner == operator)
                .map(|(_, row)| row);
            let Some(tokens) = bounded(tokens, limits.max_token_rows) else {
                return AuthoritySnapshotRead::TokenRowsExceedLimit;
            };
            AuthoritySnapshotRead::Complete(AuthoritySnapshot {
                head: state.service_snapshots.get(&operator).cloned(),
                entities,
                tokens,
            })
        })
    }

    async fn authority_start_probe(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<AuthorityStartProbe, StoreError> {
        self.with_state(|state| {
            let history = state
                .business_history
                .get(operator.as_str())
                .map_or(&[][..], Vec::as_slice);
            AuthorityStartProbe {
                business_history_max_revision: history
                    .iter()
                    .map(|event| event.service_revision)
                    .max()
                    .map(SnapshotRevision),
                has_operations: operator_range(&state.operation_ids, operator.as_str())
                    .next()
                    .is_some(),
                has_business_history: !history.is_empty(),
            }
        })
    }

    async fn authority_tokens_page(
        &self,
        operator: &OperatorPrincipal,
        after: Option<&str>,
        limit: usize,
    ) -> Result<AuthorityTokenPage, StoreError> {
        check_authority_page_limit(limit)?;
        if let Some(after) = after {
            check_token_verifier(after)?;
        }
        let operator = operator.to_string();
        let start = match after {
            Some(after) => Bound::Excluded((operator.clone(), after.to_owned())),
            None => Bound::Included((operator.clone(), String::new())),
        };
        self.with_state(|state| AuthorityTokenPage {
            rows: state
                .authority_tokens
                .range((start, Bound::Unbounded))
                .take_while(|((owner, _), _)| *owner == operator)
                .take(limit)
                .map(|(_, row)| row.clone())
                .collect(),
            revision: state
                .service_snapshots
                .get(&operator)
                .map(|stored| stored.revision),
        })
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
        self.with_state(|state| {
            let revision = state
                .service_snapshots
                .get(operator.as_str())
                .map_or(0, |snapshot| snapshot.revision.0);
            append_business_history_rows(
                state,
                operator.as_str(),
                events,
                retention_before_unix_seconds,
                revision,
            )
        })?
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
                .map_or(&[][..], Vec::as_slice);
            let upper_revision = query.upper_revision.unwrap_or_else(|| {
                state
                    .service_snapshots
                    .get(operator.as_str())
                    .map_or(0, |snapshot| snapshot.revision.0)
            });
            let after = query.cursor_position.unwrap_or(0);
            let start = rows.partition_point(|event| event.event_position <= after);
            let scan_window = rows[start..]
                .iter()
                .filter(|event| event.scope.tenant_id() == query.scope.tenant_id())
                .take(MAX_BUSINESS_HISTORY_SCAN_WINDOW)
                .collect::<Vec<_>>();
            let last_examined = (scan_window.len() == MAX_BUSINESS_HISTORY_SCAN_WINDOW)
                .then(|| scan_window.last().map(|event| event.event_position))
                .flatten();
            let mut matching = scan_window.into_iter().filter(|event| {
                event.service_revision <= upper_revision
                    && event.recorded_at_unix_seconds >= query.retention_before_unix_seconds
                    && history_row_in_scope(&event.scope, &query.scope)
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
                .cloned()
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
                .range((operator.to_string(), minimal_operation_key())..)
                .take_while(|((stored_operator, _), _)| stored_operator == operator.as_str())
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
            let position = state
                .business_history_ids
                .get(&(operator.to_string(), event_id.to_owned()))?;
            let rows = state.business_history.get(operator.as_str())?;
            let index = rows
                .binary_search_by_key(position, |event| event.event_position)
                .ok()?;
            rows.get(index)
                .filter(|event| {
                    event.recorded_at_unix_seconds >= retention_before_unix_seconds
                        && history_row_in_scope(&event.scope, scope)
                })
                .cloned()
        })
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
            let mut rows = operator_range(&state.registration_archives, operator.as_str())
                .map(|(_, archive)| archive)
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
        check_subject_session_revocation_reason(reason)?;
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
        check_subject_session_revocation_reason(reason)?;
        self.with_state(|state| {
            let mut revoked = 0;
            for ((_, _), session) in state
                .subject_sessions
                .range_mut((operator.to_string(), String::new())..)
                .take_while(|((owner, _), _)| owner == operator.as_str())
            {
                if session.family == family && session.revoked_at_unix_seconds.is_none() {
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
            let expired = oldest_expired(
                &state.subject_sessions,
                operator.as_str(),
                |session| session.absolute_expires_at_unix_seconds,
                before_unix_seconds,
            );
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
            purge_expired_challenges(state, operator.as_str(), challenge.issued_at_unix_seconds);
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

/// One atomic service commit, in the contract's judgement order: input gates, exact replay,
/// fences, then preflight and writes on a complete candidate that is published only when every
/// step succeeded. The candidate clone models the PostgreSQL transaction: a late refusal
/// cannot leave operation, snapshot, ledger, archive or history partially advanced.
pub(super) fn commit_service_operation_with_history(
    store: &InMemoryStore,
    operator: &OperatorPrincipal,
    write: ServiceOperationWrite<'_>,
    history: &BusinessHistoryWrite,
) -> Result<AtomicServiceOperationOutcome, StoreError> {
    let ServiceOperationWrite {
        snapshot,
        expected,
        operation,
        prune_before_unix_seconds,
        records,
        expected_record_count,
    } = write;
    check_sealed_service_snapshot(snapshot)?;
    check_operation(operation)?;
    check_contribution_batch(records)?;
    for event in &history.events {
        check_business_history_event(event)?;
    }
    if let Some(archive) = &history.registration_archive {
        check_registration_archive(archive)?;
    }
    let parts = OperationCommit {
        operation,
        prune_before_unix_seconds,
        records,
        expected_record_count,
        history,
    };
    let operator = operator.to_string();
    let recorded_at = store.now_unix_seconds()?;
    store.with_state(|base| {
        if let Some(outcome) = replay(base, &operator, operation, prune_before_unix_seconds)? {
            return Ok(outcome);
        }
        let mut state = base.clone();
        let next = fence(&state, &operator, Some(expected))?;
        let additions = prepare_operation(&mut state, &operator, &parts)?;
        apply_operation(&mut state, &operator, &parts, additions, next, recorded_at)?;
        write_head(&mut state, &operator, snapshot, next);
        append(
            &mut state,
            recorded_at,
            StoreEvent::ServiceSnapshotReplaced {
                operator_principal: operator,
                service_snapshot_sha256: bytes_sha256(&snapshot.snapshot_bytes),
            },
        );
        *base = state;
        Ok(AtomicServiceOperationOutcome::Committed { revision: next })
    })?
}

/// [`ServiceStateStore::commit_authority`] on a candidate clone, in the same judgement order
/// as the PostgreSQL adapter. Nothing is journalled.
pub(super) fn commit_authority(
    store: &InMemoryStore,
    operator: &OperatorPrincipal,
    commit: AuthorityCommit<'_>,
) -> Result<AtomicServiceOperationOutcome, StoreError> {
    check_authority_commit(&commit)?;
    let operator = operator.to_string();
    let recorded_at = store.now_unix_seconds()?;
    store.with_state(|base| {
        if let Some(parts) = &commit.operation
            && let Some(outcome) = replay(
                base,
                &operator,
                parts.operation,
                parts.prune_before_unix_seconds,
            )?
        {
            return Ok(outcome);
        }
        let mut state = base.clone();
        let next = fence(&state, &operator, commit.expected)?;
        let additions = commit
            .operation
            .as_ref()
            .map(|parts| prepare_operation(&mut state, &operator, parts))
            .transpose()?;
        check_authority_revisions(&commit, next)?;
        apply_entity_writes(&mut state, &operator, commit.entities)?;
        apply_token_writes(
            &mut state,
            &operator,
            commit.token_inserts,
            commit.token_deletes,
        )?;
        if let (Some(parts), Some(additions)) = (&commit.operation, additions) {
            apply_operation(&mut state, &operator, parts, additions, next, recorded_at)?;
        }
        write_head(&mut state, &operator, commit.head, next);
        *base = state;
        Ok(AtomicServiceOperationOutcome::Committed { revision: next })
    })?
}

/// Every item, or `None` as soon as there are more than `limit`.
fn bounded<'a, T: Clone + 'a>(items: impl Iterator<Item = &'a T>, limit: u64) -> Option<Vec<T>> {
    let mut kept = Vec::new();
    for item in items {
        if kept.len() as u64 >= limit {
            return None;
        }
        kept.push(item.clone());
    }
    Some(kept)
}

/// The head-row revision fence: the stored revision must equal `expected`, and the commit
/// assigns its successor.
fn fence(
    state: &State,
    operator: &str,
    expected: Option<SnapshotRevision>,
) -> Result<SnapshotRevision, StoreError> {
    let current = state
        .service_snapshots
        .get(operator)
        .map(|stored| stored.revision);
    if current != expected {
        return Err(StoreError::RevisionConflict {
            expected: expected.map(|revision| revision.0),
            found: current.map(|revision| revision.0),
        });
    }
    next_authority_revision(expected)
}

fn write_head(
    state: &mut State,
    operator: &str,
    snapshot: &SealedServiceSnapshot,
    next: SnapshotRevision,
) {
    state.service_snapshots.insert(
        operator.to_owned(),
        StoredServiceSnapshot {
            snapshot: snapshot.clone(),
            revision: next,
        },
    );
}

/// The operation's own fences after the revision fence: the ledger count, the stored head's
/// digest witness, the operation-id binding and the record-key scope rule. Returns the chained
/// ledger rows the commit appends.
fn prepare_operation(
    state: &mut State,
    operator: &str,
    parts: &OperationCommit<'_>,
) -> Result<Vec<StoredContributionRecord>, StoreError> {
    let OperationCommit {
        operation,
        prune_before_unix_seconds,
        records,
        expected_record_count,
        ..
    } = *parts;
    // An expired row is past the replay horizon even while the amortized purge has not
    // reached it: it neither replays nor conflicts, and the key binds fresh.
    remove_operation(state, operator, &operation.key);
    let last = state
        .contribution_records
        .get(operator)
        .and_then(|rows| rows.last());
    let actual = last.map_or(0, |row| row.sequence);
    if actual != expected_record_count {
        return Err(StoreError::RevisionConflict {
            expected: Some(expected_record_count),
            found: Some(actual),
        });
    }
    let head = match last {
        Some(row) if contribution_record_sha256(&row.record_bytes) != row.record_sha256 => {
            return Err(StoreError::Backend {
                reason: format!(
                    "stored contribution record {} digest mismatch",
                    row.sequence
                ),
            });
        }
        Some(row) => row.chain_sha256.clone(),
        None => contribution_chain_genesis_sha256(),
    };
    if let Some(bound) = state
        .operation_ids
        .get(&(operator.to_owned(), operation.operation_id.clone()))
        .cloned()
    {
        let retained = state
            .operations
            .get(&(operator.to_owned(), bound.clone()))
            .is_some_and(|stored| {
                stored.record.created_at_unix_seconds >= prune_before_unix_seconds
            });
        if retained {
            return Err(StoreError::RecordRefused {
                reason: "operation id is already bound to a different operation key".to_owned(),
            });
        }
        // The only binding is expired: release the identifier on this commit rather than
        // whenever the amortized purge reaches the row.
        remove_operation(state, operator, &bound);
    }
    let rows = state
        .contribution_records
        .get(operator)
        .map_or(&[][..], Vec::as_slice);
    for record in records {
        if let Some(index) = state.contribution_latest.get(&(
            operator.to_owned(),
            contribution_kind_tag(record.kind),
            record.record_key.clone(),
        )) && rows
            .get(*index)
            .is_none_or(|row| row.scope_key != record.scope_key)
        {
            return Err(StoreError::RecordRefused {
                reason: contribution_scope_moved(&record.record_key),
            });
        }
    }
    chain_additions(records, actual, head)
}

/// Retention, the receipt, the ledger rows, the archive and history of a judged operation.
fn apply_operation(
    state: &mut State,
    operator: &str,
    parts: &OperationCommit<'_>,
    additions: Vec<StoredContributionRecord>,
    next: SnapshotRevision,
    recorded_at: u64,
) -> Result<(), StoreError> {
    let history = parts.history;
    // Retention runs after every fence, so a refused commit erases nothing.
    purge_expired_operations(state, operator, parts.prune_before_unix_seconds);
    purge_expired_archives(state, operator, recorded_at);
    purge_expired_challenges(state, operator, recorded_at);
    insert_operation(state, operator, parts.operation.clone());
    append_contribution_rows(state, operator, additions);
    if let Some(archive) = &history.registration_archive {
        persist_registration_archive(state, operator, archive)?;
    }
    if !history.events.is_empty() {
        append_business_history_rows(
            state,
            operator,
            &history.events,
            history.retention_before_unix_seconds,
            next.0,
        )?;
    }
    Ok(())
}

/// Exact entity writes, judged per kind in the PostgreSQL adapter's statement order: deletes,
/// replaces, then inserts. A replace or delete whose expected MAC differs from the stored row's
/// misses. Batch keys are distinct ([`check_authority_commit`]).
fn apply_entity_writes(
    state: &mut State,
    operator: &str,
    writes: &[EntityWrite<'_>],
) -> Result<(), StoreError> {
    let key = |collection: &str, entity_key: &str| {
        (
            operator.to_owned(),
            collection.to_owned(),
            entity_key.to_owned(),
        )
    };
    let (mut deletes, mut deleted) = (0, 0_u64);
    for write in writes {
        if let EntityWrite::Delete {
            key: target,
            expected_row_mac,
        } = write
        {
            deletes += 1;
            let slot = key(&target.collection, &target.entity_key);
            if state
                .authority_entities
                .get(&slot)
                .is_some_and(|stored| stored.row_mac == *expected_row_mac)
            {
                state.authority_entities.remove(&slot);
                deleted += 1;
            }
        }
    }
    if deleted != deletes as u64 {
        return Err(authority_write_miss("delete", deletes, deleted));
    }
    let (mut replaces, mut replaced) = (0, 0_u64);
    for write in writes {
        if let EntityWrite::Replace {
            row,
            expected_row_mac,
        } = write
        {
            replaces += 1;
            if let Some(stored) = state
                .authority_entities
                .get_mut(&key(&row.collection, &row.entity_key))
                .filter(|stored| stored.row_mac == *expected_row_mac)
            {
                *stored = (*row).clone();
                replaced += 1;
            }
        }
    }
    if replaced != replaces as u64 {
        return Err(authority_write_miss("replace", replaces, replaced));
    }
    let (mut inserts, mut inserted) = (0, 0_u64);
    for write in writes {
        if let EntityWrite::Insert(row) = write {
            inserts += 1;
            let slot = key(&row.collection, &row.entity_key);
            if let std::collections::btree_map::Entry::Vacant(vacant) =
                state.authority_entities.entry(slot)
            {
                vacant.insert((*row).clone());
                inserted += 1;
            }
        }
    }
    if inserted != inserts as u64 {
        return Err(authority_write_miss("insert", inserts, inserted));
    }
    Ok(())
}

/// Exact token deletes over rows stored before this commit, then inserts that must each create
/// their row. Verifiers are distinct across both ([`check_authority_commit`]).
fn apply_token_writes(
    state: &mut State,
    operator: &str,
    inserts: &[TokenRow],
    deletes: &[String],
) -> Result<(), StoreError> {
    let mut deleted = 0_u64;
    for verifier in deletes {
        if state
            .authority_tokens
            .remove(&(operator.to_owned(), verifier.clone()))
            .is_some()
        {
            deleted += 1;
        }
    }
    if deleted != deletes.len() as u64 {
        return Err(authority_write_miss("token delete", deletes.len(), deleted));
    }
    let mut inserted = 0_u64;
    for token in inserts {
        let slot = (operator.to_owned(), token.verifier.clone());
        if let std::collections::btree_map::Entry::Vacant(vacant) =
            state.authority_tokens.entry(slot)
        {
            vacant.insert(token.clone());
            inserted += 1;
        }
    }
    if inserted != inserts.len() as u64 {
        return Err(authority_write_miss(
            "token insert",
            inserts.len(),
            inserted,
        ));
    }
    Ok(())
}

/// The disposition read: an exact retained operation under this key replays with the
/// operator's current revision, a different meaning conflicts, and anything else is fresh.
fn replay(
    state: &State,
    operator: &str,
    operation: &OperationRecord,
    prune_before_unix_seconds: u64,
) -> Result<Option<AtomicServiceOperationOutcome>, StoreError> {
    let Some(existing) = state
        .operations
        .get(&(operator.to_owned(), operation.key.clone()))
        .filter(|stored| stored.record.created_at_unix_seconds >= prune_before_unix_seconds)
    else {
        return Ok(None);
    };
    let existing = existing.verified_record()?;
    if existing.semantic_fingerprint_sha256 != operation.semantic_fingerprint_sha256 {
        return Err(StoreError::IdempotencyConflict {
            key: operation.key.idempotency_key.clone(),
        });
    }
    let revision = state
        .service_snapshots
        .get(operator)
        .map(|stored| stored.revision)
        .ok_or_else(|| StoreError::Backend {
            reason: "operation exists without an operator service revision".to_owned(),
        })?;
    Ok(Some(AtomicServiceOperationOutcome::Existing {
        revision,
        operation: Box::new(existing),
    }))
}

fn chain_additions(
    records: &[ContributionRecordWrite],
    mut sequence: u64,
    mut head: String,
) -> Result<Vec<StoredContributionRecord>, StoreError> {
    records
        .iter()
        .map(|record| {
            sequence = sequence.checked_add(1).ok_or_else(|| StoreError::Backend {
                reason: "contribution record sequence numbering is exhausted".to_owned(),
            })?;
            let record_sha256 = contribution_record_sha256(&record.record_bytes);
            head = contribution_chain_step_sha256(
                &head,
                record.kind,
                &record.record_key,
                &record_sha256,
            );
            Ok(StoredContributionRecord {
                sequence,
                kind: record.kind,
                record_key: record.record_key.clone(),
                scope_key: record.scope_key.clone(),
                record_bytes: record.record_bytes.clone(),
                record_sha256,
                chain_sha256: head.clone(),
                projection: record.projection.clone(),
            })
        })
        .collect()
}

fn append_contribution_rows(
    state: &mut State,
    operator: &str,
    additions: Vec<StoredContributionRecord>,
) {
    let rows = state
        .contribution_records
        .entry(operator.to_owned())
        .or_default();
    for row in additions {
        let index = rows.len();
        let kind = contribution_kind_tag(row.kind);
        state
            .contribution_latest
            .insert((operator.to_owned(), kind, row.record_key.clone()), index);
        state
            .contribution_first_in_scope
            .entry((operator.to_owned(), kind, row.scope_key.clone()))
            .or_insert(index);
        if row.kind == ContributionRecordKind::Claim {
            state
                .contribution_scope_claims
                .entry((operator.to_owned(), row.scope_key.clone()))
                .or_default()
                .insert(row.record_key.clone(), index);
        }
        rows.push(row);
    }
}

fn persist_registration_archive(
    state: &mut State,
    operator: &str,
    archive: &RegistrationArchiveRecord,
) -> Result<(), StoreError> {
    let key = (operator.to_owned(), archive.request_id.clone());
    let refused = || StoreError::RecordRefused {
        reason: "registration archive is missing its pending filing or already decided".to_owned(),
    };
    match (&archive.decision, state.registration_archives.get_mut(&key)) {
        (None, None) => {
            state.registration_archives.insert(key, archive.clone());
        }
        (None, Some(_)) => {
            return Err(StoreError::IdempotencyConflict {
                key: archive.request_id.clone(),
            });
        }
        (Some(_), None) => return Err(refused()),
        // The first decision replaces the pending row whole, deadline included: the decision
        // deadline is supplied by the service at decision time.
        (Some(_), Some(existing)) if existing.decision.is_none() => *existing = archive.clone(),
        // A convergent re-decision commits a fresh operation and leaves the first ruling.
        (Some(decision), Some(existing))
            if existing
                .decision
                .as_ref()
                .is_some_and(|current| current.status == decision.status) => {}
        (Some(_), Some(_)) => return Err(refused()),
    }
    Ok(())
}

fn insert_operation(state: &mut State, operator: &str, record: OperationRecord) {
    state.operation_ages.insert((
        operator.to_owned(),
        record.created_at_unix_seconds,
        record.key.clone(),
    ));
    state.operation_ids.insert(
        (operator.to_owned(), record.operation_id.clone()),
        record.key.clone(),
    );
    state.operations.insert(
        (operator.to_owned(), record.key.clone()),
        MemoryOperation {
            result_sha256: bytes_sha256(&record.result_bytes),
            record,
        },
    );
}

fn remove_operation(state: &mut State, operator: &str, key: &OperationKey) {
    if let Some(stored) = state.operations.remove(&(operator.to_owned(), key.clone())) {
        state
            .operation_ids
            .remove(&(operator.to_owned(), stored.record.operation_id.clone()));
        state.operation_ages.remove(&(
            operator.to_owned(),
            stored.record.created_at_unix_seconds,
            key.clone(),
        ));
    }
}

/// Amortized purge: at most [`MAX_OPERATION_PURGE_PER_COMMIT`] expired rows of this operator,
/// oldest first. Identifier reuse never waits for the drain: the commit releases an expired
/// binding eagerly.
fn purge_expired_operations(state: &mut State, operator: &str, before: u64) {
    let expired = state
        .operation_ages
        .range((operator.to_owned(), 0, minimal_operation_key())..)
        .take_while(|(owner, created_at, _)| owner == operator && *created_at < before)
        .take(MAX_OPERATION_PURGE_PER_COMMIT)
        .map(|(_, _, key)| key.clone())
        .collect::<Vec<_>>();
    for key in expired {
        remove_operation(state, operator, &key);
    }
}

fn minimal_operation_key() -> OperationKey {
    OperationKey {
        client_id: String::new(),
        application_id: String::new(),
        tenant_id: String::new(),
        api_major: String::new(),
        operation_kind: String::new(),
        idempotency_key: String::new(),
    }
}

/// The rows of one operator in a `(operator, id)`-keyed map.
fn operator_range<'a, V>(
    map: &'a BTreeMap<(String, String), V>,
    operator: &'a str,
) -> impl Iterator<Item = (&'a (String, String), &'a V)> + 'a {
    map.range((operator.to_owned(), String::new())..)
        .take_while(move |((owner, _), _)| owner == operator)
}

/// Oldest-first selection of at most [`MAX_AUXILIARY_PURGE_PER_COMMIT`] expired keys.
fn oldest_expired<V>(
    map: &BTreeMap<(String, String), V>,
    operator: &str,
    deadline: impl Fn(&V) -> u64,
    now_unix_seconds: u64,
) -> Vec<(String, String)> {
    let mut expired = operator_range(map, operator)
        .map(|(key, value)| (deadline(value), key))
        .filter(|(deadline, _)| *deadline < now_unix_seconds)
        .collect::<Vec<_>>();
    expired.sort();
    expired
        .into_iter()
        .take(MAX_AUXILIARY_PURGE_PER_COMMIT)
        .map(|(_, key)| key.clone())
        .collect()
}

fn purge_expired_archives(state: &mut State, operator: &str, now_unix_seconds: u64) {
    for key in oldest_expired(
        &state.registration_archives,
        operator,
        |archive| archive.retention_deadline_unix_seconds,
        now_unix_seconds,
    ) {
        state.registration_archives.remove(&key);
    }
}

fn purge_expired_challenges(state: &mut State, operator: &str, now_unix_seconds: u64) {
    for key in oldest_expired(
        &state.status_challenges,
        operator,
        |challenge| challenge.expires_at_unix_seconds,
        now_unix_seconds,
    ) {
        state.status_challenges.remove(&key);
    }
}

/// Append an ordered batch under fresh positions and purge, oldest first and bounded, the
/// operator's rows recorded before `retention_before_unix_seconds`. A repeated event id
/// refuses before anything changes.
fn append_business_history_rows(
    state: &mut State,
    operator: &str,
    events: &[BusinessHistoryEvent],
    retention_before_unix_seconds: u64,
    service_revision: u64,
) -> Result<(), StoreError> {
    let mut position = state
        .business_history_high_water
        .get(operator)
        .copied()
        .unwrap_or(0);
    let mut batch = std::collections::BTreeSet::new();
    let mut pending = Vec::with_capacity(events.len());
    for source in events {
        if state
            .business_history_ids
            .contains_key(&(operator.to_owned(), source.event_id.clone()))
            || !batch.insert(source.event_id.as_str())
        {
            return Err(StoreError::IdempotencyConflict {
                key: source.event_id.clone(),
            });
        }
        position = position.checked_add(1).ok_or_else(|| StoreError::Backend {
            reason: "business history position numbering is exhausted".to_owned(),
        })?;
        let mut event = source.clone();
        event.event_position = position;
        event.service_revision = service_revision;
        if event.coverage_revision == 0 {
            event.coverage_revision = service_revision;
        }
        pending.push(event);
    }
    for event in &pending {
        state.business_history_ids.insert(
            (operator.to_owned(), event.event_id.clone()),
            event.event_position,
        );
    }
    let rows = state
        .business_history
        .entry(operator.to_owned())
        .or_default();
    rows.extend(pending);
    let mut expired = rows
        .iter()
        .filter(|event| event.recorded_at_unix_seconds < retention_before_unix_seconds)
        .map(|event| (event.recorded_at_unix_seconds, event.event_position))
        .collect::<Vec<_>>();
    expired.sort_unstable();
    expired.truncate(MAX_AUXILIARY_PURGE_PER_COMMIT);
    if !expired.is_empty() {
        let purged = expired
            .into_iter()
            .map(|(_, position)| position)
            .collect::<std::collections::BTreeSet<_>>();
        rows.retain(|event| {
            let keep = !purged.contains(&event.event_position);
            if !keep {
                state
                    .business_history_ids
                    .remove(&(operator.to_owned(), event.event_id.clone()));
            }
            keep
        });
    }
    state
        .business_history_high_water
        .insert(operator.to_owned(), position);
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::super::InMemoryStore;
    use crate::conformance::support::{
        OperationWrite, commit_operation, projection_fields, publish_head,
    };
    use crate::*;
    use ratahq_engine::OperatorPrincipal;

    fn sealed(bytes: &[u8]) -> SealedServiceSnapshot {
        SealedServiceSnapshot {
            snapshot_bytes: bytes.to_vec(),
        }
    }

    fn operator(value: &str) -> OperatorPrincipal {
        OperatorPrincipal::new(value).unwrap()
    }

    #[tokio::test]
    async fn atomic_late_failure_rolls_back_expired_operation_release() {
        let store = InMemoryStore::new();
        let principal = operator("operator-history-late-rollback");
        publish_head(&store, &principal, &sealed(b"history-state-1"), None)
            .await
            .unwrap();
        let old_key = OperationKey {
            client_id: "client-history".to_owned(),
            application_id: "application-history".to_owned(),
            tenant_id: "tenant-history".to_owned(),
            api_major: "v1".to_owned(),
            operation_kind: "history-test".to_owned(),
            idempotency_key: "history-old".to_owned(),
        };
        let old_operation = OperationRecord {
            key: old_key.clone(),
            operation_id: "operation-history-reused".to_owned(),
            semantic_fingerprint_sha256: format!("sha256:{}", "a".repeat(64)),
            created_at_unix_seconds: 1,
            result_bytes: b"old-result".to_vec(),
        };
        let record = ContributionRecordWrite {
            kind: ContributionRecordKind::Claim,
            record_key: "tenant\u{1f}application\u{1f}claim".to_owned(),
            scope_key: "tenant\u{1f}application\u{1f}subject".to_owned(),
            record_bytes: b"claim-bytes".to_vec(),
            projection: Some(projection_fields()),
        };
        commit_operation(
            &store,
            &principal,
            OperationWrite {
                head: &sealed(b"history-state-2"),
                expected: SnapshotRevision(1),
                operation: &old_operation,
                prune_before_unix_seconds: 0,
                records: std::slice::from_ref(&record),
                expected_record_count: 0,
            },
        )
        .await
        .unwrap();

        // Corrupt only the stored witness. The late chain validation occurs after the expired
        // operation-id binding would be released on a non-transactional implementation.
        {
            let mut state = store.state.lock().unwrap();
            state
                .contribution_records
                .get_mut(principal.as_str())
                .unwrap()[0]
                .record_sha256 = format!("sha256:{}", "0".repeat(64));
        }
        let new_key = OperationKey {
            idempotency_key: "history-new".to_owned(),
            ..old_key.clone()
        };
        let new_operation = OperationRecord {
            key: new_key.clone(),
            operation_id: old_operation.operation_id.clone(),
            semantic_fingerprint_sha256: format!("sha256:{}", "b".repeat(64)),
            created_at_unix_seconds: 2,
            result_bytes: b"new-result".to_vec(),
        };
        assert!(matches!(
            commit_operation(
                &store,
                &principal,
                OperationWrite {
                    head: &sealed(b"history-state-3"),
                    expected: SnapshotRevision(2),
                    operation: &new_operation,
                    prune_before_unix_seconds: 2,
                    records: &[],
                    expected_record_count: 1,
                },
            )
            .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(
            store
                .get_operation(&principal, &old_key)
                .await
                .unwrap()
                .is_some()
        );
        assert!(
            store
                .get_operation(&principal, &new_key)
                .await
                .unwrap()
                .is_none()
        );
        let state = store.state.lock().unwrap();
        assert_eq!(
            state
                .service_snapshots
                .get(principal.as_str())
                .unwrap()
                .revision,
            SnapshotRevision(2)
        );
        assert_eq!(
            state
                .operation_ids
                .get(&(principal.to_string(), old_operation.operation_id.clone())),
            Some(&old_key)
        );
    }

    /// Guarantee probe: asserts what the store holds, independent of the returned error.
    /// `scripts/falsify_guards.py` reruns it with the head fence in `fence` (the
    /// fence every [`ServiceStateStore::commit_authority`] passes through) disabled.
    #[tokio::test]
    async fn probe_a_stale_writer_changes_neither_bytes_nor_revision() {
        let store = InMemoryStore::new();
        let principal = operator("operator-principal");
        publish_head(&store, &principal, &sealed(b"first"), None)
            .await
            .unwrap();
        publish_head(
            &store,
            &principal,
            &sealed(b"second"),
            Some(SnapshotRevision(1)),
        )
        .await
        .unwrap();
        let _ = publish_head(
            &store,
            &principal,
            &sealed(b"clobber"),
            Some(SnapshotRevision(1)),
        )
        .await;
        let read = store
            .get_service_snapshot(&principal)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(read.snapshot, sealed(b"second"));
        assert_eq!(read.revision, SnapshotRevision(2));
    }

    #[tokio::test]
    async fn operation_creation_time_validator_is_postgres_safe() {
        let base = OperationRecord {
            key: OperationKey {
                client_id: "client".to_owned(),
                application_id: "application".to_owned(),
                tenant_id: "tenant".to_owned(),
                api_major: "v1".to_owned(),
                operation_kind: "submission".to_owned(),
                idempotency_key: "key".to_owned(),
            },
            operation_id: "operation".to_owned(),
            semantic_fingerprint_sha256: format!("sha256:{}", "d".repeat(64)),
            created_at_unix_seconds: 1,
            result_bytes: b"result".to_vec(),
        };
        assert!(check_operation(&base).is_ok());
        for invalid in [0, i64::MAX as u64 + 1] {
            let operation = OperationRecord {
                created_at_unix_seconds: invalid,
                ..base.clone()
            };
            assert!(matches!(
                check_operation(&operation),
                Err(StoreError::RecordRefused { .. })
            ));
        }
        let uppercase_digest = OperationRecord {
            semantic_fingerprint_sha256: format!("sha256:{}", "A".repeat(64)),
            ..base.clone()
        };
        assert!(matches!(
            check_operation(&uppercase_digest),
            Err(StoreError::RecordRefused { .. })
        ));
        let empty_lookup_key = OperationKey {
            idempotency_key: String::new(),
            ..base.key
        };
        let store = InMemoryStore::new();
        assert!(matches!(
            store
                .get_operation(&operator("operator"), &empty_lookup_key)
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
    }

    #[tokio::test]
    async fn registration_archive_decision_copies_deadline_and_metadata() {
        let store = InMemoryStore::new();
        crate::conformance::check_registration_archive_filing_transitions_to_decision(&store)
            .await
            .unwrap();
        let principal = operator("operator-archive-pending-decision");
        let decided = store
            .get_registration_archive(&principal, "request.archive")
            .await
            .unwrap()
            .unwrap();
        for field in ["operator", "request", "metadata"] {
            let mut corrupt = decided.clone();
            match field {
                "operator" => corrupt.operator_principal = "operator-other".to_owned(),
                "request" => corrupt.request_id = "request-other".to_owned(),
                _ => corrupt.verifying_key = [0; 32],
            }
            store
                .with_state(|state| {
                    state
                        .registration_archives
                        .insert((principal.to_string(), decided.request_id.clone()), corrupt)
                })
                .unwrap();
            assert!(
                store
                    .get_registration_archive(&principal, &decided.request_id)
                    .await
                    .is_err(),
                "{field}"
            );
        }
    }
}
