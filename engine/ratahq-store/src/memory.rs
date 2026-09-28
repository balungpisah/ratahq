//! In-memory reference store.
//!
//! This is the semantic reference every adapter is tested against, and the store used by
//! local tooling and tests. It is process-local and unsynchronized across processes; it is
//! not a durability claim.

use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

use ratahq_engine::{
    ExecutionArtifact, FirstPartyControlRoster, MechanismManifest, ObservationSnapshot,
    OperatorPrincipal,
};

use crate::{
    AtomicServiceOperationOutcome, ContributionChainHead, ContributionProjectionCounts,
    ContributionProjectionPage, ContributionProjectionQuery, ContributionProjectionState,
    ContributionRecordKind, ContributionRecordWrite, EvidenceDeliveryKey, EvidenceErasureRequest,
    EvidencePayload, EvidencePutOutcome, EvidenceRecordEnvelope, EvidenceTransitionEnvelope,
    JournalRecord, MAX_EVIDENCE_LIFECYCLE_REVISION, MAX_JOURNAL_PAGE,
    MAX_OPERATION_PURGE_PER_COMMIT, OperationKey, OperationRecord, SealedContinuityRoster,
    SealedServiceSnapshot, SnapshotRevision, Store, StoreError, StoreEvent, StoredContinuityRoster,
    StoredContributionRecord, StoredEvidenceRecord, StoredEvidenceTransition,
    StoredServiceSnapshot, bytes_sha256, check_continuity_roster,
    check_contribution_projection_query, check_contribution_record,
    check_contribution_record_chain, check_contribution_record_key, check_evidence_delivery_key,
    check_evidence_erasure_request, check_evidence_record_envelope,
    check_evidence_transition_envelope, check_operation, check_operation_key,
    check_sealed_service_snapshot, check_stored_contribution_record, content_sha256,
    contribution_chain_genesis_sha256, contribution_chain_step_sha256,
    contribution_projection_row_admitted, contribution_record_sha256,
};
struct MemoryOperation {
    record: OperationRecord,
    result_sha256: String,
}

impl MemoryOperation {
    fn verified_record(&self) -> Result<OperationRecord, StoreError> {
        if bytes_sha256(&self.record.result_bytes) != self.result_sha256 {
            return Err(StoreError::Backend {
                reason: "stored operation result digest mismatch".to_owned(),
            });
        }
        Ok(self.record.clone())
    }
}

#[derive(Default)]
struct State {
    rosters: BTreeMap<String, FirstPartyControlRoster>,
    service_snapshots: BTreeMap<String, StoredServiceSnapshot>,
    operations: BTreeMap<(String, OperationKey), MemoryOperation>,
    operation_ids: BTreeMap<(String, String), OperationKey>,
    contribution_records: BTreeMap<String, Vec<StoredContributionRecord>>,
    snapshots: BTreeMap<(String, String), (String, ObservationSnapshot)>,
    manifests: BTreeMap<String, MechanismManifest>,
    artifacts: BTreeMap<String, ExecutionArtifact>,
    evidence_records: BTreeMap<(String, String), StoredEvidenceRecord>,
    evidence_transitions: BTreeMap<String, StoredEvidenceTransition>,
    evidence_deliveries: BTreeMap<EvidenceDeliveryKey, String>,
    continuity_rosters: BTreeMap<String, StoredContinuityRoster>,
    journal: Vec<JournalRecord>,
}

/// Process-local reference implementation of [`Store`].
#[derive(Clone, Default)]
pub struct InMemoryStore {
    state: Arc<Mutex<State>>,
}

impl InMemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn with_state<R>(&self, apply: impl FnOnce(&mut State) -> R) -> Result<R, StoreError> {
        self.state
            .lock()
            .map(|mut state| apply(&mut state))
            .map_err(|_| StoreError::Backend {
                reason: "in-memory store lock poisoned".to_owned(),
            })
    }

    /// Test seam for rebuild-hardening: overwrite one stored evidence record's payload bytes and
    /// recompute its digest witness and delivery binding consistently, bypassing immutability, so
    /// a rebuild in another crate can be driven against tampered durable truth that still
    /// satisfies the store's own digest checks. The signature is deliberately NOT recomputed — a
    /// tamperer without the signing key cannot forge it, which is exactly what the ledger's
    /// rebuild re-verification must catch. This is not a production capability: the reference
    /// store is otherwise append-only and immutable, and the row's private state is unreachable
    /// from outside this crate, so a rebuild test needs this narrow injection point.
    #[doc(hidden)]
    pub fn overwrite_evidence_record_bytes_for_test(
        &self,
        record_kind: &str,
        record_id: &str,
        record_bytes: Vec<u8>,
    ) -> Result<(), StoreError> {
        let digest = bytes_sha256(&record_bytes);
        self.with_state(|state| {
            let identity = (record_kind.to_owned(), record_id.to_owned());
            if let Some(delivery) = state
                .evidence_records
                .get(&identity)
                .map(|row| row.delivery.clone())
            {
                state.evidence_deliveries.insert(delivery, digest.clone());
            }
            if let Some(row) = state.evidence_records.get_mut(&identity) {
                row.record_sha256 = digest;
                row.payload = EvidencePayload::Available { record_bytes };
                row.tombstone_sha256 = None;
            }
        })
    }

    /// Test seam for rebuild-hardening: remove one stored evidence transition row and its delivery
    /// binding while leaving its journal event intact, reproducing an attacker (or a partial
    /// crash) that deleted the authoritative erasure transition out from under an erased record.
    /// The surviving journal event with no stored row is what the rebuild's reverse cross-check
    /// must refuse. Not a production capability; transitions are otherwise immutable and never
    /// erased.
    #[doc(hidden)]
    pub fn remove_evidence_transition_for_test(
        &self,
        transition_id: &str,
    ) -> Result<(), StoreError> {
        self.with_state(|state| {
            if let Some(removed) = state.evidence_transitions.remove(transition_id) {
                state.evidence_deliveries.remove(&removed.delivery);
            }
        })
    }

    /// Test seam for rebuild-hardening: excise one journal record by sequence, leaving the
    /// remaining sequences untouched so the journal develops a gap. The rebuild's gapless-sequence
    /// check must refuse a history with a hole rather than read past it. Not a production
    /// capability; the journal is otherwise append-only.
    #[doc(hidden)]
    pub fn remove_journal_record_for_test(&self, sequence: u64) -> Result<(), StoreError> {
        self.with_state(|state| {
            state.journal.retain(|record| record.sequence != sequence);
        })
    }

    /// Test seam for lifecycle-exhaustion parity. Production writes can only advance this
    /// counter through `put_evidence_transition`; tests may place an existing row at the shared
    /// adapter ceiling to prove the next write refuses without effects.
    #[doc(hidden)]
    pub fn set_evidence_lifecycle_revision_for_test(
        &self,
        record_kind: &str,
        record_id: &str,
        revision: u64,
    ) -> Result<(), StoreError> {
        let identity = (record_kind.to_owned(), record_id.to_owned());
        self.with_state(|state| {
            let record = state.evidence_records.get_mut(&identity).ok_or_else(|| {
                StoreError::RecordRefused {
                    reason: format!(
                        "evidence record {}/{} is not stored",
                        identity.0, identity.1
                    ),
                }
            })?;
            record.lifecycle_revision = revision;
            Ok(())
        })?
    }
}

fn now_unix_seconds() -> Result<u64, StoreError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|_| StoreError::Backend {
            reason: "system wall clock is before the Unix epoch".to_owned(),
        })
}

fn append(state: &mut State, recorded_at: u64, event: StoreEvent) {
    let sequence = state.journal.len() as u64 + 1;
    state.journal.push(JournalRecord {
        sequence,
        recorded_at_unix_seconds: recorded_at,
        event,
    });
}

/// Fail closed on a corrupted evidence row, on every read path (`get` and `list` alike): the
/// witness digest must still re-derive from whatever payload the row holds. An available row
/// re-derives its content witness and carries no tombstone witness; an erased row re-derives
/// its tombstone witness, which is what stops a disposition record being silently rewritten
/// in place. The reference reproduces exactly what the PostgreSQL adapter checks.
fn verify_evidence_record_digests(stored: &StoredEvidenceRecord) -> Result<(), StoreError> {
    match &stored.payload {
        EvidencePayload::Available { record_bytes } => {
            if bytes_sha256(record_bytes) != stored.record_sha256 {
                return Err(StoreError::Backend {
                    reason: format!(
                        "stored evidence record {}/{} digest mismatch",
                        stored.record_kind, stored.record_id
                    ),
                });
            }
            if stored.tombstone_sha256.is_some() {
                return Err(StoreError::Backend {
                    reason: format!(
                        "available evidence record {}/{} carries a tombstone witness",
                        stored.record_kind, stored.record_id
                    ),
                });
            }
        }
        EvidencePayload::Erased { tombstone_bytes } => {
            let Some(witness) = &stored.tombstone_sha256 else {
                return Err(StoreError::Backend {
                    reason: format!(
                        "erased evidence record {}/{} has no tombstone witness",
                        stored.record_kind, stored.record_id
                    ),
                });
            };
            if bytes_sha256(tombstone_bytes) != *witness {
                return Err(StoreError::Backend {
                    reason: format!(
                        "stored evidence record {}/{} tombstone digest mismatch",
                        stored.record_kind, stored.record_id
                    ),
                });
            }
        }
    }
    Ok(())
}

/// Fail closed on a corrupted transition row, on every read path (`get` and `list` alike).
fn verify_evidence_transition_digests(stored: &StoredEvidenceTransition) -> Result<(), StoreError> {
    if bytes_sha256(&stored.transition_bytes) != stored.transition_sha256 {
        return Err(StoreError::Backend {
            reason: format!(
                "stored evidence transition {} digest mismatch",
                stored.transition_id
            ),
        });
    }
    Ok(())
}

impl Store for InMemoryStore {
    async fn put_roster(&self, roster: &FirstPartyControlRoster) -> Result<(), StoreError> {
        let digest = content_sha256(roster)?;
        let recorded_at = now_unix_seconds()?;
        self.with_state(|state| {
            state
                .rosters
                .insert(roster.operator_principal.to_string(), roster.clone());
            append(
                state,
                recorded_at,
                StoreEvent::RosterReplaced {
                    operator_principal: roster.operator_principal.to_string(),
                    roster_sha256: digest,
                },
            );
        })
    }

    async fn get_roster(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<FirstPartyControlRoster>, StoreError> {
        self.with_state(|state| state.rosters.get(operator.as_str()).cloned())
    }

    async fn put_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedServiceSnapshot,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        check_sealed_service_snapshot(snapshot)?;
        let digest = bytes_sha256(&snapshot.snapshot_bytes);
        let recorded_at = now_unix_seconds()?;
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
        snapshot: &SealedServiceSnapshot,
        expected: SnapshotRevision,
        operation: &OperationRecord,
        prune_before_unix_seconds: u64,
        records: &[ContributionRecordWrite],
        expected_record_count: u64,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        check_sealed_service_snapshot(snapshot)?;
        check_operation(operation)?;
        for record in records {
            check_contribution_record(record)?;
        }
        let operator = operator.to_string();
        let snapshot = snapshot.clone();
        let operation = operation.clone();
        let recorded_at = now_unix_seconds()?;
        let digest = bytes_sha256(&snapshot.snapshot_bytes);
        self.with_state(|state| {
            let operation_storage_key = (operator.clone(), operation.key.clone());
            let current = state
                .service_snapshots
                .get(&operator)
                .map(|stored| stored.revision);
            // An expired row is past the replay horizon even while the amortized purge has
            // not reached it: it neither replays nor conflicts, and the key binds fresh.
            if state
                .operations
                .get(&operation_storage_key)
                .is_some_and(|stored| {
                    stored.record.created_at_unix_seconds < prune_before_unix_seconds
                })
                && let Some(stored) = state.operations.remove(&operation_storage_key)
            {
                state
                    .operation_ids
                    .remove(&(operator.clone(), stored.record.operation_id.clone()));
            }
            if let Some(existing) = state.operations.get(&operation_storage_key) {
                let existing = existing.verified_record()?;
                if existing.semantic_fingerprint_sha256 != operation.semantic_fingerprint_sha256 {
                    return Err(StoreError::IdempotencyConflict {
                        key: operation.key.idempotency_key.clone(),
                    });
                }
                let revision = current.ok_or_else(|| StoreError::Backend {
                    reason: "operation exists without an operator service revision".to_owned(),
                })?;
                return Ok(AtomicServiceOperationOutcome::Existing {
                    revision,
                    operation: Box::new(existing),
                });
            }
            if current != Some(expected) {
                return Err(StoreError::RevisionConflict {
                    expected: Some(expected.0),
                    found: current.map(|revision| revision.0),
                });
            }
            let actual = state
                .contribution_records
                .get(&operator)
                .and_then(|rows| rows.last())
                .map_or(0, |row| row.sequence);
            if actual != expected_record_count {
                return Err(StoreError::RevisionConflict {
                    expected: Some(expected_record_count),
                    found: Some(actual),
                });
            }
            if let Some(bound) = state
                .operation_ids
                .get(&(operator.clone(), operation.operation_id.clone()))
                .cloned()
            {
                let retained = state
                    .operations
                    .get(&(operator.clone(), bound.clone()))
                    .is_some_and(|stored| {
                        stored.record.created_at_unix_seconds >= prune_before_unix_seconds
                    });
                if retained {
                    return Err(StoreError::RecordRefused {
                        reason: "operation id is already bound to a different operation key"
                            .to_owned(),
                    });
                }
                // The only binding is expired: release the identifier on this commit
                // rather than whenever the amortized purge reaches the row.
                state.operations.remove(&(operator.clone(), bound));
                state
                    .operation_ids
                    .remove(&(operator.clone(), operation.operation_id.clone()));
            }
            let mut sequence = actual;
            let mut head = match state
                .contribution_records
                .get(&operator)
                .and_then(|rows| rows.last())
            {
                Some(row) => {
                    check_stored_contribution_record(row)?;
                    row.chain_sha256.clone()
                }
                None => contribution_chain_genesis_sha256(),
            };
            let additions = records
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
                .collect::<Result<Vec<_>, StoreError>>()?;
            let next =
                SnapshotRevision(
                    expected
                        .0
                        .checked_add(1)
                        .ok_or_else(|| StoreError::Backend {
                            reason: "service snapshot revision numbering is exhausted".to_owned(),
                        })?,
                );
            // Amortized purge: delete at most MAX_OPERATION_PURGE_PER_COMMIT expired
            // rows, oldest first, so an idle backlog drains over later commits instead of
            // stalling one commit. Identifier reuse does not wait for the drain: the
            // binding check above already releases expired identifiers eagerly.
            let mut expired: Vec<((String, OperationKey), u64)> = state
                .operations
                .iter()
                .filter(|((stored_operator, _), stored)| {
                    stored_operator == &operator
                        && stored.record.created_at_unix_seconds < prune_before_unix_seconds
                })
                .map(|(key, stored)| (key.clone(), stored.record.created_at_unix_seconds))
                .collect();
            expired.sort_by_key(|(_, created_at)| *created_at);
            for (key, _) in expired.into_iter().take(MAX_OPERATION_PURGE_PER_COMMIT) {
                if let Some(stored) = state.operations.remove(&key) {
                    state
                        .operation_ids
                        .remove(&(key.0.clone(), stored.record.operation_id.clone()));
                }
            }
            state.operation_ids.insert(
                (operator.clone(), operation.operation_id.clone()),
                operation.key.clone(),
            );
            state.operations.insert(
                operation_storage_key,
                MemoryOperation {
                    result_sha256: bytes_sha256(&operation.result_bytes),
                    record: operation,
                },
            );
            state.service_snapshots.insert(
                operator.clone(),
                StoredServiceSnapshot {
                    snapshot,
                    revision: next,
                },
            );
            if !additions.is_empty() {
                state
                    .contribution_records
                    .entry(operator.clone())
                    .or_default()
                    .extend(additions);
            }
            append(
                state,
                recorded_at,
                StoreEvent::ServiceSnapshotReplaced {
                    operator_principal: operator,
                    service_snapshot_sha256: digest,
                },
            );
            Ok(AtomicServiceOperationOutcome::Committed { revision: next })
        })?
    }

    async fn list_contribution_records(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Vec<StoredContributionRecord>, StoreError> {
        self.with_state(|state| {
            let Some(rows) = state.contribution_records.get(operator.as_str()) else {
                return Ok(Vec::new());
            };
            for row in rows {
                check_stored_contribution_record(row)?;
            }
            check_contribution_record_chain(rows)?;
            Ok(rows.clone())
        })?
    }

    async fn contribution_chain_head(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<ContributionChainHead>, StoreError> {
        self.with_state(|state| {
            state
                .contribution_records
                .get(operator.as_str())
                .and_then(|rows| rows.last())
                .map(|row| {
                    check_stored_contribution_record(row)?;
                    Ok(ContributionChainHead {
                        sequence: row.sequence,
                        chain_sha256: row.chain_sha256.clone(),
                    })
                })
                .transpose()
        })?
    }

    async fn latest_contribution_record(
        &self,
        operator: &OperatorPrincipal,
        kind: ContributionRecordKind,
        record_key: &str,
    ) -> Result<Option<StoredContributionRecord>, StoreError> {
        check_contribution_record_key(record_key)?;
        self.with_state(|state| {
            state
                .contribution_records
                .get(operator.as_str())
                .and_then(|rows| {
                    rows.iter()
                        .rev()
                        .find(|row| row.kind == kind && row.record_key == record_key)
                })
                .map(|row| {
                    check_stored_contribution_record(row)?;
                    Ok(row.clone())
                })
                .transpose()
        })?
    }

    async fn first_contribution_record_in_scope(
        &self,
        operator: &OperatorPrincipal,
        kind: ContributionRecordKind,
        scope_key: &str,
    ) -> Result<Option<StoredContributionRecord>, StoreError> {
        check_contribution_record_key(scope_key)?;
        self.with_state(|state| {
            state
                .contribution_records
                .get(operator.as_str())
                .and_then(|rows| {
                    rows.iter()
                        .find(|row| row.kind == kind && row.scope_key == scope_key)
                })
                .map(|row| {
                    check_stored_contribution_record(row)?;
                    Ok(row.clone())
                })
                .transpose()
        })?
    }

    async fn contribution_projection(
        &self,
        operator: &OperatorPrincipal,
        query: &ContributionProjectionQuery,
    ) -> Result<ContributionProjectionPage, StoreError> {
        check_contribution_projection_query(query)?;
        self.with_state(|state| {
            let mut latest = BTreeMap::new();
            if let Some(rows) = state.contribution_records.get(operator.as_str()) {
                for row in rows.iter().filter(|row| {
                    row.kind == ContributionRecordKind::Claim && row.scope_key == query.scope_key
                }) {
                    latest.insert(row.record_key.as_str(), row);
                }
            }
            let mut page = ContributionProjectionPage {
                snapshot_revision: state
                    .service_snapshots
                    .get(operator.as_str())
                    .map(|snapshot| snapshot.revision),
                ..ContributionProjectionPage::default()
            };
            let mut counts_by_type: BTreeMap<&str, ContributionProjectionCounts> = BTreeMap::new();
            let maximum = usize::from(query.limit) + 1;
            let mut page_bytes = 0_usize;
            for row in latest.into_values() {
                let fields = row.projection.as_ref().ok_or_else(|| StoreError::Backend {
                    reason: format!(
                        "stored contribution claim {} has no projection",
                        row.sequence
                    ),
                })?;
                if fields.grant_id != query.grant_id
                    || fields.purpose != query.purpose
                    || fields.recipient != query.recipient
                    || fields.consent_start > query.period_end
                    || fields.consent_end < query.period_start
                {
                    continue;
                }
                page.matched_grant = true;
                if fields.state == ContributionProjectionState::Ineligible
                    || fields.activity_at < query.period_start
                    || fields.activity_at > query.period_end
                    || (fields.confidential && query.purpose != "safety")
                {
                    continue;
                }
                let counts = counts_by_type
                    .entry(fields.signal_type.as_str())
                    .or_default();
                let count = if fields.state == ContributionProjectionState::Disputed {
                    &mut counts.disputed
                } else {
                    &mut counts.active
                };
                *count = count.checked_add(1).ok_or_else(|| StoreError::Backend {
                    reason: "contribution projection count is exhausted".to_owned(),
                })?;
                if page.records.len() < maximum
                    && contribution_projection_row_admitted(page.records.len(), page_bytes)
                    && query
                        .after_record_key
                        .as_deref()
                        .is_none_or(|cursor| row.record_key.as_str() > cursor)
                {
                    check_stored_contribution_record(row)?;
                    page_bytes = page_bytes.saturating_add(row.record_bytes.len());
                    page.records.push(row.clone());
                }
            }
            page.counts_by_type = counts_by_type
                .into_iter()
                .map(|(signal_type, counts)| (signal_type.to_owned(), counts))
                .collect();
            Ok(page)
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

    async fn put_snapshot(&self, snapshot: &ObservationSnapshot) -> Result<(), StoreError> {
        snapshot
            .validate_structure()
            .map_err(|error| StoreError::RecordRefused {
                reason: error.to_string(),
            })?;
        let digest = content_sha256(snapshot)?;
        let recorded_at = now_unix_seconds()?;
        let key = (
            snapshot.consumer_id.to_string(),
            snapshot.snapshot_epoch.to_string(),
        );
        self.with_state(|state| match state.snapshots.get(&key) {
            Some((existing_digest, _)) if existing_digest == &digest => Ok(()),
            Some(_) => Err(StoreError::ImmutableConflict {
                key: format!("snapshot {}/{}", key.0, key.1),
            }),
            None => {
                state
                    .snapshots
                    .insert(key.clone(), (digest.clone(), snapshot.clone()));
                append(
                    state,
                    recorded_at,
                    StoreEvent::SnapshotStored {
                        consumer_id: key.0,
                        snapshot_epoch: key.1,
                        snapshot_sha256: digest,
                    },
                );
                Ok(())
            }
        })?
    }

    async fn get_snapshot(
        &self,
        consumer_id: &str,
        snapshot_epoch: &str,
    ) -> Result<Option<ObservationSnapshot>, StoreError> {
        let key = (consumer_id.to_owned(), snapshot_epoch.to_owned());
        self.with_state(|state| {
            state
                .snapshots
                .get(&key)
                .map(|(_, snapshot)| snapshot.clone())
        })
    }

    async fn put_manifest(&self, manifest: &MechanismManifest) -> Result<(), StoreError> {
        manifest
            .verify_digest()
            .map_err(|error| StoreError::RecordRefused {
                reason: error.to_string(),
            })?;
        let recorded_at = now_unix_seconds()?;
        let key = manifest.mechanism_sha256.clone();
        self.with_state(|state| match state.manifests.get(&key) {
            Some(existing) if existing == manifest => Ok(()),
            Some(_) => Err(StoreError::ImmutableConflict {
                key: format!("manifest {key}"),
            }),
            None => {
                state.manifests.insert(key.clone(), manifest.clone());
                append(
                    state,
                    recorded_at,
                    StoreEvent::ManifestStored {
                        mechanism_sha256: key,
                    },
                );
                Ok(())
            }
        })?
    }

    async fn get_manifest(
        &self,
        mechanism_sha256: &str,
    ) -> Result<Option<MechanismManifest>, StoreError> {
        self.with_state(|state| state.manifests.get(mechanism_sha256).cloned())
    }

    async fn put_artifact(&self, artifact: &ExecutionArtifact) -> Result<String, StoreError> {
        artifact
            .validate()
            .map_err(|error| StoreError::RecordRefused {
                reason: error.to_string(),
            })?;
        let manifest = self
            .with_state(|state| state.manifests.get(&artifact.manifest_sha256).cloned())?
            .ok_or_else(|| StoreError::RecordRefused {
                reason: format!(
                    "artifact references manifest {} which is not stored",
                    artifact.manifest_sha256
                ),
            })?;
        artifact
            .verify_binding(&manifest)
            .map_err(|error| StoreError::RecordRefused {
                reason: error.to_string(),
            })?;
        let digest = content_sha256(artifact)?;
        let recorded_at = now_unix_seconds()?;
        let key = digest.clone();
        self.with_state(|state| match state.artifacts.get(&key) {
            Some(existing) if existing == artifact => Ok(key.clone()),
            Some(_) => Err(StoreError::ImmutableConflict {
                key: format!("artifact {key}"),
            }),
            None => {
                state.artifacts.insert(key.clone(), artifact.clone());
                append(
                    state,
                    recorded_at,
                    StoreEvent::ArtifactStored {
                        artifact_sha256: key.clone(),
                        manifest_sha256: artifact.manifest_sha256.clone(),
                    },
                );
                Ok(key.clone())
            }
        })?
    }

    async fn get_artifact(
        &self,
        artifact_sha256: &str,
    ) -> Result<Option<ExecutionArtifact>, StoreError> {
        self.with_state(|state| state.artifacts.get(artifact_sha256).cloned())
    }

    async fn journal(
        &self,
        after_sequence: u64,
        limit: usize,
    ) -> Result<Vec<JournalRecord>, StoreError> {
        self.with_state(|state| {
            state
                .journal
                .iter()
                .filter(|record| record.sequence > after_sequence)
                .take(limit.min(MAX_JOURNAL_PAGE))
                .cloned()
                .collect()
        })
    }

    async fn journal_high_water(&self) -> Result<u64, StoreError> {
        self.with_state(|state| {
            // Incremental gapless check over sequences only: no event loads, no clone.
            // (Row count alone would miss a duplicate sequence the test seam can
            // leave behind; PostgreSQL gets uniqueness from its primary key.)
            for (index, record) in state.journal.iter().enumerate() {
                if record.sequence != index as u64 + 1 {
                    return Err(StoreError::JournalNotGapless {
                        rows: state.journal.len() as u64,
                        high_water: state.journal.last().map_or(0, |last| last.sequence),
                    });
                }
            }
            Ok(state.journal.last().map_or(0, |record| record.sequence))
        })?
    }

    async fn journal_head(&self) -> Result<u64, StoreError> {
        self.with_state(|state| state.journal.last().map_or(0, |record| record.sequence))
    }

    async fn put_evidence_record(
        &self,
        envelope: &EvidenceRecordEnvelope,
    ) -> Result<EvidencePutOutcome, StoreError> {
        check_evidence_record_envelope(envelope)?;
        let digest = bytes_sha256(&envelope.record_bytes);
        let recorded_at = now_unix_seconds()?;
        let envelope = envelope.clone();
        self.with_state(|state| {
            // Delivery identity is judged first: a bound key with this exact content is an
            // idempotent no-op even when the record identity it names was later erased,
            // because the binding exists for invalidation safety, not for content.
            if let Some(bound) = state.evidence_deliveries.get(&envelope.delivery) {
                if bound == &digest {
                    return Ok(EvidencePutOutcome::DuplicateDelivery);
                }
                return Err(StoreError::IdempotencyConflict {
                    key: envelope.delivery.idempotency_key.clone(),
                });
            }
            let identity = (envelope.record_kind.clone(), envelope.record_id.clone());
            if let Some(existing) = state.evidence_records.get(&identity) {
                return match &existing.payload {
                    EvidencePayload::Available { .. } if existing.record_sha256 == digest => {
                        Err(StoreError::RecordRefused {
                            reason: format!(
                                "evidence record {}/{} is already admitted under a different \
                                 delivery identity",
                                identity.0, identity.1
                            ),
                        })
                    }
                    EvidencePayload::Available { .. } => Err(StoreError::ImmutableConflict {
                        key: format!("evidence record {}/{}", identity.0, identity.1),
                    }),
                    EvidencePayload::Erased { .. } => Err(StoreError::RecordRefused {
                        reason: format!(
                            "erased evidence record {}/{} cannot be re-admitted",
                            identity.0, identity.1
                        ),
                    }),
                };
            }
            state.evidence_records.insert(
                identity.clone(),
                StoredEvidenceRecord {
                    record_kind: identity.0.clone(),
                    record_id: identity.1.clone(),
                    record_sha256: digest.clone(),
                    delivery: envelope.delivery.clone(),
                    payload: EvidencePayload::Available {
                        record_bytes: envelope.record_bytes,
                    },
                    tombstone_sha256: None,
                    lifecycle_revision: 0,
                },
            );
            state
                .evidence_deliveries
                .insert(envelope.delivery, digest.clone());
            append(
                state,
                recorded_at,
                StoreEvent::EvidenceRecordStored {
                    record_kind: identity.0,
                    record_id: identity.1,
                    record_sha256: digest.clone(),
                },
            );
            Ok(EvidencePutOutcome::Stored {
                record_sha256: digest,
            })
        })?
    }

    async fn get_evidence_record(
        &self,
        record_kind: &str,
        record_id: &str,
    ) -> Result<Option<StoredEvidenceRecord>, StoreError> {
        crate::check_key(record_kind, "evidence record kind")?;
        crate::check_key(record_id, "evidence record id")?;
        let identity = (record_kind.to_owned(), record_id.to_owned());
        self.with_state(|state| match state.evidence_records.get(&identity) {
            Some(stored) => {
                // Fail closed on a corrupted row: whichever payload the row holds must still
                // re-derive its witness digest. Erasure replaces the content witness with a
                // tombstone witness, so a disposition record cannot be rewritten in place
                // without detection either.
                verify_evidence_record_digests(stored)?;
                Ok(Some(stored.clone()))
            }
            None => Ok(None),
        })?
    }

    async fn list_evidence_records(&self) -> Result<Vec<StoredEvidenceRecord>, StoreError> {
        self.with_state(|state| {
            // The list path verifies every row's digest exactly like the get path and the
            // PostgreSQL adapter: a rebuild cross-check over an unverified list would trust
            // corrupted bytes the single-row read refuses.
            let mut rows = Vec::with_capacity(state.evidence_records.len());
            for stored in state.evidence_records.values() {
                verify_evidence_record_digests(stored)?;
                rows.push(stored.clone());
            }
            Ok(rows)
        })?
    }

    async fn put_evidence_transition(
        &self,
        envelope: &EvidenceTransitionEnvelope,
    ) -> Result<EvidencePutOutcome, StoreError> {
        check_evidence_transition_envelope(envelope)?;
        let digest = bytes_sha256(&envelope.transition_bytes);
        let recorded_at = now_unix_seconds()?;
        let envelope = envelope.clone();
        self.with_state(|state| {
            if let Some(bound) = state.evidence_deliveries.get(&envelope.delivery) {
                if bound == &digest {
                    return Ok(EvidencePutOutcome::DuplicateDelivery);
                }
                return Err(StoreError::IdempotencyConflict {
                    key: envelope.delivery.idempotency_key.clone(),
                });
            }
            let target = (envelope.target_kind.clone(), envelope.target_id.clone());
            let Some(found) = state
                .evidence_records
                .get(&target)
                .map(|record| record.lifecycle_revision)
            else {
                return Err(StoreError::RecordRefused {
                    reason: format!(
                        "evidence transition targets record {}/{} which is not stored",
                        target.0, target.1
                    ),
                });
            };
            if found != envelope.expected_lifecycle_revision {
                return Err(StoreError::RevisionConflict {
                    expected: Some(envelope.expected_lifecycle_revision),
                    found: Some(found),
                });
            }
            if found == MAX_EVIDENCE_LIFECYCLE_REVISION {
                return Err(StoreError::Backend {
                    reason: format!(
                        "evidence lifecycle revision numbering is exhausted for {}/{}",
                        target.0, target.1
                    ),
                });
            }
            if let Some(existing) = state.evidence_transitions.get(&envelope.transition_id) {
                return if existing.transition_sha256 == digest {
                    Err(StoreError::RecordRefused {
                        reason: format!(
                            "evidence transition {} is already admitted under a different \
                             delivery identity",
                            envelope.transition_id
                        ),
                    })
                } else {
                    Err(StoreError::ImmutableConflict {
                        key: format!("evidence transition {}", envelope.transition_id),
                    })
                };
            }
            state.evidence_transitions.insert(
                envelope.transition_id.clone(),
                StoredEvidenceTransition {
                    transition_id: envelope.transition_id.clone(),
                    target_kind: target.0.clone(),
                    target_id: target.1.clone(),
                    transition_sha256: digest.clone(),
                    delivery: envelope.delivery.clone(),
                    transition_bytes: envelope.transition_bytes,
                },
            );
            state
                .evidence_deliveries
                .insert(envelope.delivery, digest.clone());
            state
                .evidence_records
                .get_mut(&target)
                .ok_or_else(|| StoreError::Backend {
                    reason: format!(
                        "locked evidence record {}/{} disappeared during transition",
                        target.0, target.1
                    ),
                })?
                .lifecycle_revision = found + 1;
            append(
                state,
                recorded_at,
                StoreEvent::EvidenceTransitionStored {
                    transition_id: envelope.transition_id,
                    target_kind: target.0,
                    target_id: target.1,
                    transition_sha256: digest.clone(),
                },
            );
            Ok(EvidencePutOutcome::Stored {
                record_sha256: digest,
            })
        })?
    }

    async fn get_evidence_transition(
        &self,
        transition_id: &str,
    ) -> Result<Option<StoredEvidenceTransition>, StoreError> {
        crate::check_key(transition_id, "evidence transition id")?;
        self.with_state(
            |state| match state.evidence_transitions.get(transition_id) {
                Some(stored) => {
                    verify_evidence_transition_digests(stored)?;
                    Ok(Some(stored.clone()))
                }
                None => Ok(None),
            },
        )?
    }

    async fn list_evidence_transitions(&self) -> Result<Vec<StoredEvidenceTransition>, StoreError> {
        self.with_state(|state| {
            // The list path verifies every row's digest exactly like the get path and the
            // PostgreSQL adapter.
            let mut rows = Vec::with_capacity(state.evidence_transitions.len());
            for stored in state.evidence_transitions.values() {
                verify_evidence_transition_digests(stored)?;
                rows.push(stored.clone());
            }
            Ok(rows)
        })?
    }

    async fn erase_evidence_record(
        &self,
        request: &EvidenceErasureRequest,
    ) -> Result<(), StoreError> {
        check_evidence_erasure_request(request)?;
        let recorded_at = now_unix_seconds()?;
        let request = request.clone();
        self.with_state(|state| {
            let transition = state
                .evidence_transitions
                .get(&request.erasure_transition_id)
                .ok_or_else(|| StoreError::RecordRefused {
                    reason: format!(
                        "erasure transition {} is not stored",
                        request.erasure_transition_id
                    ),
                })?;
            if transition.target_kind != request.record_kind
                || transition.target_id != request.record_id
            {
                return Err(StoreError::RecordRefused {
                    reason: format!(
                        "erasure transition {} targets record {}/{} but the erasure names {}/{}",
                        request.erasure_transition_id,
                        transition.target_kind,
                        transition.target_id,
                        request.record_kind,
                        request.record_id
                    ),
                });
            }
            let identity = (request.record_kind.clone(), request.record_id.clone());
            let record = state.evidence_records.get_mut(&identity).ok_or_else(|| {
                StoreError::RecordRefused {
                    reason: format!(
                        "evidence record {}/{} is not stored",
                        identity.0, identity.1
                    ),
                }
            })?;
            let tombstone_sha256 = bytes_sha256(&request.tombstone_bytes);
            match &record.payload {
                EvidencePayload::Erased { tombstone_bytes }
                    if tombstone_bytes == &request.tombstone_bytes =>
                {
                    Ok(())
                }
                EvidencePayload::Erased { .. } => Err(StoreError::ImmutableConflict {
                    key: format!("evidence record {}/{}", identity.0, identity.1),
                }),
                EvidencePayload::Available { .. } => {
                    record.payload = EvidencePayload::Erased {
                        tombstone_bytes: request.tombstone_bytes,
                    };
                    // The tombstone is digest-witnessed like the content it replaced, so a
                    // later read fails closed if the disposition record is tampered with.
                    record.tombstone_sha256 = Some(tombstone_sha256.clone());
                    append(
                        state,
                        recorded_at,
                        StoreEvent::EvidenceRecordErased {
                            record_kind: identity.0,
                            record_id: identity.1,
                            erasure_transition_id: request.erasure_transition_id,
                            tombstone_sha256,
                        },
                    );
                    Ok(())
                }
            }
        })?
    }

    async fn get_evidence_delivery(
        &self,
        delivery: &EvidenceDeliveryKey,
    ) -> Result<Option<String>, StoreError> {
        check_evidence_delivery_key(delivery)?;
        self.with_state(|state| Ok(state.evidence_deliveries.get(delivery).cloned()))?
    }

    async fn put_continuity_roster(
        &self,
        tenant_id: &str,
        roster: &SealedContinuityRoster,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        // Shared shape gate first: a malformed signature is RecordRefused here, never a
        // later backend surprise, and never a compare-and-set outcome.
        check_continuity_roster(tenant_id, roster)?;
        let digest = bytes_sha256(&roster.roster_bytes);
        let recorded_at = now_unix_seconds()?;
        let tenant_id = tenant_id.to_owned();
        let roster = roster.clone();
        self.with_state(|state| {
            // The compare half of the compare-and-set, under the same lock as the write, so
            // no publisher can slip a roster in between a stale reader and this write.
            let current = state
                .continuity_rosters
                .get(&tenant_id)
                .map(|stored| stored.revision);
            if current != expected {
                return Err(StoreError::RevisionConflict {
                    expected: expected.map(|revision| revision.0),
                    found: current.map(|revision| revision.0),
                });
            }
            let next = SnapshotRevision(match current {
                Some(revision) => revision
                    .0
                    .checked_add(1)
                    .ok_or_else(|| StoreError::Backend {
                        reason: "continuity roster revision numbering is exhausted".to_owned(),
                    })?,
                None => 1,
            });
            state.continuity_rosters.insert(
                tenant_id.clone(),
                StoredContinuityRoster {
                    roster,
                    revision: next,
                },
            );
            append(
                state,
                recorded_at,
                StoreEvent::ContinuityRosterReplaced {
                    tenant_id,
                    roster_sha256: digest,
                },
            );
            Ok(next)
        })?
    }

    async fn get_continuity_roster(
        &self,
        tenant_id: &str,
    ) -> Result<Option<StoredContinuityRoster>, StoreError> {
        self.with_state(|state| Ok(state.continuity_rosters.get(tenant_id).cloned()))?
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ratahq_engine::{
        AnchorDesignation, ConsumerId, ControllerId, DependencyId, Observation, Rational,
        SnapshotEpoch, SubjectId,
    };

    use super::*;

    fn projection_fields() -> crate::ContributionProjectionFields {
        crate::ContributionProjectionFields {
            grant_id: "grant".to_owned(),
            purpose: "living_record".to_owned(),
            recipient: "recipient".to_owned(),
            consent_start: 0,
            consent_end: u64::MAX,
            activity_at: 1,
            confidential: false,
            signal_type: "work:review".to_owned(),
            state: ContributionProjectionState::Active,
        }
    }

    fn projection_query(scope: &str) -> ContributionProjectionQuery {
        ContributionProjectionQuery {
            scope_key: scope.to_owned(),
            grant_id: "grant".to_owned(),
            purpose: "living_record".to_owned(),
            recipient: "recipient".to_owned(),
            period_start: 0,
            period_end: u64::MAX,
            after_record_key: None,
            limit: 200,
        }
    }

    #[tokio::test]
    async fn contribution_projection_obeys_shared_store_contract() {
        crate::check_contribution_projection_store_conformance(&InMemoryStore::new())
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn contribution_projection_pages_are_bounded_by_stored_bytes() {
        crate::check_contribution_projection_byte_budget_conformance(&InMemoryStore::new())
            .await
            .unwrap();
    }

    #[test]
    fn contribution_projection_metadata_requires_bounded_canonical_shape_and_kind() {
        let mut record = ContributionRecordWrite {
            kind: ContributionRecordKind::Claim,
            record_key: "tenant\u{1f}application\u{1f}claim".to_owned(),
            scope_key: "tenant\u{1f}application\u{1f}subject".to_owned(),
            record_bytes: b"opaque-not-json".to_vec(),
            projection: Some(projection_fields()),
        };
        let invalid: &[fn(&mut crate::ContributionProjectionFields)] = &[
            |fields| fields.grant_id.clear(),
            |fields| fields.grant_id = "g".repeat(513),
            |fields| fields.recipient = "r".repeat(513),
            |fields| fields.recipient = "recipient\n".to_owned(),
            |fields| fields.signal_type.clear(),
            |fields| fields.signal_type = "é".repeat(129),
            |fields| fields.purpose = "living-record".to_owned(),
            |fields| fields.consent_start = 2,
            |fields| {
                fields.consent_start = 1;
                fields.activity_at = 0;
            },
            |fields| fields.activity_at = 2,
        ];
        for change in invalid {
            let mut fields = projection_fields();
            fields.consent_end = 1;
            change(&mut fields);
            record.projection = Some(fields);
            assert!(matches!(
                check_contribution_record(&record),
                Err(StoreError::RecordRefused { .. })
            ));
        }
        for purpose in ["living_record", "standing_evidence", "safety"] {
            let mut fields = projection_fields();
            fields.grant_id = "é".repeat(256);
            fields.recipient = "r".repeat(512);
            fields.signal_type = "é".repeat(128);
            fields.purpose = purpose.to_owned();
            fields.consent_start = u64::MAX;
            fields.activity_at = u64::MAX;
            record.projection = Some(fields);
            assert_eq!(check_contribution_record(&record), Ok(()));
        }
        record.projection = None;
        assert!(matches!(
            check_contribution_record(&record),
            Err(StoreError::RecordRefused { .. })
        ));
        record.kind = ContributionRecordKind::Event;
        assert_eq!(check_contribution_record(&record), Ok(()));
        record.projection = Some(projection_fields());
        assert!(matches!(
            check_contribution_record(&record),
            Err(StoreError::RecordRefused { .. })
        ));
    }

    #[test]
    fn contribution_projection_query_refuses_bad_coordinates_periods_and_bounds() {
        let invalid: &[fn(&mut ContributionProjectionQuery)] = &[
            |query| query.scope_key.clear(),
            |query| query.grant_id.clear(),
            |query| query.grant_id = "g".repeat(513),
            |query| query.recipient = "r".repeat(513),
            |query| query.recipient = "recipient\0".to_owned(),
            |query| query.purpose = "Safety".to_owned(),
            |query| {
                query.period_start = 2;
                query.period_end = 1;
            },
            |query| query.after_record_key = Some(String::new()),
            |query| query.after_record_key = Some("cursor\n".to_owned()),
            |query| query.after_record_key = Some("é".repeat(513)),
            |query| query.limit = 0,
            |query| query.limit = 201,
        ];
        for change in invalid {
            let mut query = projection_query("tenant\u{1f}application\u{1f}subject");
            change(&mut query);
            assert!(matches!(
                check_contribution_projection_query(&query),
                Err(StoreError::RecordRefused { .. })
            ));
        }
        let mut query = projection_query("tenant\u{1f}application\u{1f}subject");
        query.after_record_key = Some("é".repeat(512));
        query.period_start = u64::MAX;
        assert_eq!(check_contribution_projection_query(&query), Ok(()));
        query.period_start = 0;
        query.period_end = 0;
        query.limit = 1;
        assert_eq!(check_contribution_projection_query(&query), Ok(()));
    }

    fn subject(value: &str) -> SubjectId {
        SubjectId::new(value).unwrap()
    }

    fn roster() -> FirstPartyControlRoster {
        FirstPartyControlRoster {
            operator_principal: OperatorPrincipal::new("operator-principal").unwrap(),
            entries: [(subject("alice"), ControllerId::new("carol").unwrap())].into(),
        }
    }

    fn snapshot(epoch: &str, affirmative: u32) -> ObservationSnapshot {
        ObservationSnapshot {
            consumer_id: ConsumerId::new("consumer.makeup").unwrap(),
            snapshot_epoch: SnapshotEpoch::new(epoch).unwrap(),
            subjects: vec![subject("alice"), subject("bob")],
            anchors: vec![AnchorDesignation {
                subject: subject("alice"),
                raw_weight: Rational::one(),
            }],
            observations: vec![Observation {
                source: subject("alice"),
                target: subject("bob"),
                dependency: DependencyId::new("review.a.b").unwrap(),
                affirmative,
                adverse: 0,
            }],
            display: Default::default(),
        }
    }

    #[tokio::test]
    async fn rosters_replace_and_journal() {
        let store = InMemoryStore::new();
        store.put_roster(&roster()).await.unwrap();
        let mut second = roster();
        second
            .entries
            .insert(subject("bob"), ControllerId::new("carol").unwrap());
        store.put_roster(&second).await.unwrap();
        let read = store
            .get_roster(&OperatorPrincipal::new("operator-principal").unwrap())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(read, second);
        let journal = store.journal(0, 10).await.unwrap();
        assert_eq!(journal.len(), 2);
        assert_eq!(journal[0].sequence, 1);
        assert_eq!(journal[1].sequence, 2);
    }

    #[tokio::test]
    async fn immutable_records_are_idempotent_and_conflict_refused() {
        let store = InMemoryStore::new();
        store.put_snapshot(&snapshot("epoch.1", 2)).await.unwrap();
        store.put_snapshot(&snapshot("epoch.1", 2)).await.unwrap();
        assert!(matches!(
            store.put_snapshot(&snapshot("epoch.1", 3)).await,
            Err(StoreError::ImmutableConflict { .. })
        ));
        assert_eq!(store.journal(0, 10).await.unwrap().len(), 1);

        let manifest = snapshot("epoch.1", 2)
            .to_mechanism_manifest(&roster_with_bob())
            .unwrap();
        store.put_manifest(&manifest).await.unwrap();
        store.put_manifest(&manifest).await.unwrap();
        let mut tampered = manifest.clone();
        tampered.mechanism_sha256 = format!("sha256:{}", "0".repeat(64));
        assert!(matches!(
            store.put_manifest(&tampered).await,
            Err(StoreError::RecordRefused { .. })
        ));
        assert_eq!(
            store
                .get_manifest(&manifest.mechanism_sha256)
                .await
                .unwrap()
                .unwrap(),
            manifest
        );
    }

    fn roster_with_bob() -> FirstPartyControlRoster {
        let mut value = roster();
        value
            .entries
            .insert(subject("bob"), ControllerId::new("dave").unwrap());
        value
    }

    #[tokio::test]
    async fn artifacts_require_their_stored_manifest_and_nul_content_refuses() {
        let store = InMemoryStore::new();
        // An artifact whose manifest the store has never seen is refused, not archived.
        let manifest = snapshot("epoch.1", 2)
            .to_mechanism_manifest(&roster_with_bob())
            .unwrap();
        let mut artifact = ratahq_engine::ExecutionArtifact {
            schema_version: ratahq_engine::EXECUTION_ARTIFACT_SCHEMA_VERSION.to_owned(),
            manifest_sha256: manifest.mechanism_sha256.clone(),
            publication_state: "quarantined-internal-experiment".to_owned(),
            production_authorized: false,
            anchor_vector: [("anchor-group:alice".to_owned(), Rational::one())].into(),
            nodes: vec![],
            sinks: vec![],
            principal_budget_sinks: vec![],
        };
        assert!(matches!(
            store.put_artifact(&artifact).await,
            Err(StoreError::RecordRefused { .. })
        ));
        // With the manifest stored and the binding coherent, it is accepted.
        store.put_manifest(&manifest).await.unwrap();
        let digest = store.put_artifact(&artifact).await.unwrap();
        assert!(digest.starts_with("sha256:"));
        // A binding to a different digest refuses even when a manifest exists.
        artifact.manifest_sha256 = format!("sha256:{}", "a".repeat(64));
        assert!(matches!(
            store.put_artifact(&artifact).await,
            Err(StoreError::RecordRefused { .. })
        ));

        // U+0000 anywhere in a record refuses as unstorable, never as a backend failure.
        let mut nul = snapshot("epoch.2", 2);
        nul.display
            .subject_labels
            .insert("alice".into(), "nul\u{0}label".into());
        assert!(matches!(
            store.put_snapshot(&nul).await,
            Err(StoreError::RecordRefused { .. })
        ));

        // A structurally invalid snapshot refuses at ingestion.
        let mut invalid = snapshot("epoch.3", 2);
        invalid.anchors.clear();
        assert!(matches!(
            store.put_snapshot(&invalid).await,
            Err(StoreError::RecordRefused { .. })
        ));
    }

    fn sealed(bytes: &[u8]) -> SealedServiceSnapshot {
        SealedServiceSnapshot {
            snapshot_bytes: bytes.to_vec(),
        }
    }

    fn operator(value: &str) -> OperatorPrincipal {
        OperatorPrincipal::new(value).unwrap()
    }

    #[tokio::test]
    async fn service_snapshots_replace_whole_and_journal() {
        let store = InMemoryStore::new();
        let principal = operator("operator-principal");
        assert!(
            store
                .get_service_snapshot(&principal)
                .await
                .unwrap()
                .is_none()
        );

        // Opaque bytes, including NUL, survive exactly; JSON record restrictions do not apply.
        let first = sealed(b"sealed\x00service-v1");
        assert_eq!(
            store
                .put_service_snapshot(&principal, &first, None)
                .await
                .unwrap(),
            SnapshotRevision(1)
        );
        let read = store
            .get_service_snapshot(&principal)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(read.snapshot, first);
        assert_eq!(read.revision, SnapshotRevision(1));

        let second = sealed(b"sealed-service-v2");
        assert_eq!(
            store
                .put_service_snapshot(&principal, &second, Some(SnapshotRevision(1)))
                .await
                .unwrap(),
            SnapshotRevision(2)
        );
        let read = store
            .get_service_snapshot(&principal)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(read.snapshot, second);
        assert_eq!(read.revision, SnapshotRevision(2));
        let journal = store.journal(0, 10).await.unwrap();
        assert_eq!(journal.len(), 2);
        assert!(matches!(
            &journal[1].event,
            StoreEvent::ServiceSnapshotReplaced {
                operator_principal,
                service_snapshot_sha256,
            } if operator_principal == "operator-principal"
                && service_snapshot_sha256 == &crate::bytes_sha256(b"sealed-service-v2")
        ));
    }

    #[tokio::test]
    async fn empty_service_snapshots_refuse_and_operators_are_isolated() {
        let store = InMemoryStore::new();
        let principal = operator("operator-principal");
        assert!(matches!(
            store
                .put_service_snapshot(&principal, &sealed(b""), None)
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
        assert!(
            store
                .get_service_snapshot(&principal)
                .await
                .unwrap()
                .is_none()
        );
        assert!(store.journal(0, 10).await.unwrap().is_empty());

        let other = operator("other-operator");
        store
            .put_service_snapshot(&principal, &sealed(b"mine"), None)
            .await
            .unwrap();
        assert!(store.get_service_snapshot(&other).await.unwrap().is_none());
        store
            .put_service_snapshot(&other, &sealed(b"theirs"), None)
            .await
            .unwrap();
        assert_eq!(
            store
                .get_service_snapshot(&principal)
                .await
                .unwrap()
                .unwrap()
                .snapshot,
            sealed(b"mine")
        );
        let other_stored = store.get_service_snapshot(&other).await.unwrap().unwrap();
        assert_eq!(other_stored.snapshot, sealed(b"theirs"));
        assert_eq!(other_stored.revision, SnapshotRevision(1));
    }

    #[tokio::test]
    async fn a_stale_expected_revision_refuses_and_changes_nothing() {
        let store = InMemoryStore::new();
        let principal = operator("operator-principal");
        store
            .put_service_snapshot(&principal, &sealed(b"first"), None)
            .await
            .unwrap();
        store
            .put_service_snapshot(&principal, &sealed(b"second"), Some(SnapshotRevision(1)))
            .await
            .unwrap();
        assert_eq!(
            store
                .put_service_snapshot(&principal, &sealed(b"clobber"), Some(SnapshotRevision(1)))
                .await,
            Err(StoreError::RevisionConflict {
                expected: Some(1),
                found: Some(2)
            })
        );
        let read = store
            .get_service_snapshot(&principal)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(read.snapshot, sealed(b"second"));
        assert_eq!(read.revision, SnapshotRevision(2));
        assert_eq!(store.journal(0, 10).await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn a_fresh_writer_may_not_clobber_an_existing_row_and_a_stale_one_may_not_invent_it() {
        let store = InMemoryStore::new();
        let principal = operator("operator-principal");
        assert_eq!(
            store
                .put_service_snapshot(&principal, &sealed(b"x"), Some(SnapshotRevision(1)))
                .await,
            Err(StoreError::RevisionConflict {
                expected: Some(1),
                found: None
            })
        );
        store
            .put_service_snapshot(&principal, &sealed(b"x"), None)
            .await
            .unwrap();
        assert_eq!(
            store
                .put_service_snapshot(&principal, &sealed(b"y"), None)
                .await,
            Err(StoreError::RevisionConflict {
                expected: None,
                found: Some(1)
            })
        );
    }

    #[tokio::test]
    async fn identical_bytes_written_twice_still_advance_the_revision() {
        let store = InMemoryStore::new();
        let principal = operator("operator-principal");
        let same = sealed(b"identical");
        assert_eq!(
            store
                .put_service_snapshot(&principal, &same, None)
                .await
                .unwrap(),
            SnapshotRevision(1)
        );
        // The fence tracks writes, not changes.
        assert_eq!(
            store
                .put_service_snapshot(&principal, &same, Some(SnapshotRevision(1)))
                .await
                .unwrap(),
            SnapshotRevision(2)
        );
    }

    /// Guarantee probe: asserts what the store holds, independent of the returned error.
    /// `scripts/falsify_guards.py` reruns it with the fence disabled.
    #[tokio::test]
    async fn probe_a_stale_writer_changes_neither_bytes_nor_revision() {
        let store = InMemoryStore::new();
        let principal = operator("operator-principal");
        store
            .put_service_snapshot(&principal, &sealed(b"first"), None)
            .await
            .unwrap();
        store
            .put_service_snapshot(&principal, &sealed(b"second"), Some(SnapshotRevision(1)))
            .await
            .unwrap();
        let _ = store
            .put_service_snapshot(&principal, &sealed(b"clobber"), Some(SnapshotRevision(1)))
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
    async fn journal_pages_by_sequence() {
        let store = InMemoryStore::new();
        store.put_roster(&roster()).await.unwrap();
        store.put_roster(&roster()).await.unwrap();
        store.put_roster(&roster()).await.unwrap();
        let page = store.journal(1, 1).await.unwrap();
        assert_eq!(page.len(), 1);
        assert_eq!(page[0].sequence, 2);
        assert!(store.journal(3, 10).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn journal_clamps_limit_to_max_page() {
        let store = InMemoryStore::new();
        for _ in 0..MAX_JOURNAL_PAGE + 5 {
            store.put_roster(&roster()).await.unwrap();
        }
        let page = store.journal(0, usize::MAX).await.unwrap();
        assert_eq!(page.len(), MAX_JOURNAL_PAGE);
        assert_eq!(page[0].sequence, 1);
        // The remainder pages on from the last returned sequence.
        let rest = store
            .journal(page.last().unwrap().sequence, usize::MAX)
            .await
            .unwrap();
        assert_eq!(rest.len(), 5);
    }

    #[tokio::test]
    async fn journal_high_water_tracks_committed_sequences() {
        let store = InMemoryStore::new();
        assert_eq!(store.journal_high_water().await.unwrap(), 0);
        store.put_roster(&roster()).await.unwrap();
        store.put_roster(&roster()).await.unwrap();
        assert_eq!(store.journal_high_water().await.unwrap(), 2);
        assert_eq!(
            store
                .journal(store.journal_high_water().await.unwrap(), 10)
                .await
                .unwrap()
                .len(),
            0,
        );
        // A holed journal refuses the probe instead of reporting a water mark.
        store.remove_journal_record_for_test(1).unwrap();
        assert!(matches!(
            store.journal_high_water().await,
            Err(StoreError::JournalNotGapless {
                rows: 1,
                high_water: 2
            })
        ));
    }

    #[tokio::test]
    async fn production_consumer_records_are_fenced_exact_and_replay_safe() {
        let store = InMemoryStore::new();
        let principal = operator("operator-principal");
        let service = SealedServiceSnapshot {
            snapshot_bytes: b"complete-service-state".to_vec(),
        };
        assert_eq!(
            store
                .put_service_snapshot(&principal, &service, None)
                .await
                .unwrap(),
            SnapshotRevision(1)
        );
        assert_eq!(
            store
                .get_service_snapshot(&principal)
                .await
                .unwrap()
                .unwrap()
                .snapshot,
            service
        );

        let key = OperationKey {
            client_id: "client.one".to_owned(),
            application_id: "application.one".to_owned(),
            tenant_id: "tenant.one".to_owned(),
            api_major: "v1".to_owned(),
            operation_kind: "consumer-submission".to_owned(),
            idempotency_key: "idem-1".to_owned(),
        };
        let operation = OperationRecord {
            key: key.clone(),
            operation_id: "operation.1".to_owned(),
            semantic_fingerprint_sha256: format!("sha256:{}", "b".repeat(64)),
            created_at_unix_seconds: 100,
            result_bytes: b"exact-result".to_vec(),
        };
        let candidate = SealedServiceSnapshot {
            snapshot_bytes: b"complete-service-v2".to_vec(),
        };
        let records = [
            ContributionRecordWrite {
                kind: crate::ContributionRecordKind::Claim,
                record_key: "tenant\u{1f}application\u{1f}claim-1".to_owned(),
                scope_key: "tenant\u{1f}application\u{1f}subject".to_owned(),
                record_bytes: b"claim-bytes".to_vec(),
                projection: Some(projection_fields()),
            },
            ContributionRecordWrite {
                kind: crate::ContributionRecordKind::Event,
                record_key: "tenant\u{1f}application\u{1f}event-1".to_owned(),
                scope_key: "tenant\u{1f}application\u{1f}claim-1".to_owned(),
                record_bytes: b"event-bytes".to_vec(),
                projection: None,
            },
        ];
        let (first, second) = tokio::join!(
            store.put_service_snapshot_and_operation(
                &principal,
                &candidate,
                SnapshotRevision(1),
                &operation,
                0,
                &records,
                0,
            ),
            store.put_service_snapshot_and_operation(
                &principal,
                &candidate,
                SnapshotRevision(1),
                &operation,
                0,
                &records,
                0,
            ),
        );
        let outcomes = [first.unwrap(), second.unwrap()];
        assert_eq!(
            outcomes
                .iter()
                .filter(|outcome| matches!(
                    outcome,
                    AtomicServiceOperationOutcome::Committed {
                        revision: SnapshotRevision(2)
                    }
                ))
                .count(),
            1
        );
        assert_eq!(
            outcomes
                .iter()
                .filter(|outcome| matches!(outcome, AtomicServiceOperationOutcome::Existing { revision: SnapshotRevision(2), operation: existing } if **existing == operation))
                .count(),
            1
        );
        let rows = store.list_contribution_records(&principal).await.unwrap();
        assert_eq!(
            rows.iter().map(|row| row.sequence).collect::<Vec<_>>(),
            vec![1, 2]
        );
        assert_eq!(rows[0].record_bytes, records[0].record_bytes);
        assert_eq!(rows[1].record_bytes, records[1].record_bytes);
        let committed = store.get_service_snapshot(&principal).await.unwrap();
        let journal = store.journal(0, 100).await.unwrap();
        let mut stale = operation.clone();
        stale.key.idempotency_key = "stale-count".to_owned();
        assert_eq!(
            store
                .put_service_snapshot_and_operation(
                    &principal,
                    &service,
                    SnapshotRevision(2),
                    &stale,
                    100,
                    &records,
                    0,
                )
                .await,
            Err(StoreError::RevisionConflict {
                expected: Some(0),
                found: Some(2)
            }),
        );
        assert_eq!(
            store.get_operation(&principal, &stale.key).await.unwrap(),
            None
        );
        assert_eq!(
            store.get_service_snapshot(&principal).await.unwrap(),
            committed
        );
        assert_eq!(
            store.list_contribution_records(&principal).await.unwrap(),
            rows
        );
        assert_eq!(store.journal(0, 100).await.unwrap(), journal);
        assert!(matches!(
            store
                .put_service_snapshot_and_operation(
                    &principal,
                    &service,
                    SnapshotRevision(1),
                    &operation,
                    100,
                    &records,
                    0,
                )
                .await
                .unwrap(),
            AtomicServiceOperationOutcome::Existing { .. }
        ));
        assert_eq!(
            store.get_service_snapshot(&principal).await.unwrap(),
            committed
        );
        assert_eq!(
            store.list_contribution_records(&principal).await.unwrap(),
            rows
        );
        assert_eq!(store.journal(0, 100).await.unwrap(), journal);
        let mut conflict = operation.clone();
        conflict.semantic_fingerprint_sha256 = format!("sha256:{}", "c".repeat(64));
        assert!(matches!(
            store
                .put_service_snapshot_and_operation(
                    &principal,
                    &candidate,
                    SnapshotRevision(1),
                    &conflict,
                    0,
                    &[],
                    2,
                )
                .await,
            Err(StoreError::IdempotencyConflict { .. })
        ));
        assert_eq!(
            store.get_operation(&principal, &key).await.unwrap(),
            Some(operation)
        );
    }

    #[test]
    fn contribution_keys_allow_partition_separators_but_no_other_controls() {
        let mut record = ContributionRecordWrite {
            kind: crate::ContributionRecordKind::Claim,
            record_key: "tenant\u{1f}application\u{1f}claim".to_owned(),
            scope_key: "tenant\u{1f}application\u{1f}subject".to_owned(),
            record_bytes: b"claim".to_vec(),
            projection: Some(projection_fields()),
        };
        assert_eq!(check_contribution_record(&record), Ok(()));
        for key in ["", "tenant\0claim", "tenant\nclaim", "tenant\u{7f}claim"] {
            record.record_key = key.to_owned();
            assert!(matches!(
                check_contribution_record(&record),
                Err(StoreError::RecordRefused { .. })
            ));
        }
        record.record_key = "k".repeat(crate::MAX_CONTRIBUTION_RECORD_KEY_BYTES + 1);
        assert!(matches!(
            check_contribution_record(&record),
            Err(StoreError::RecordRefused { .. })
        ));
        record.record_key = "valid".to_owned();
        for scope in [
            "",
            "tenant\0subject",
            "tenant\nsubject",
            "tenant\u{7f}subject",
            &"s".repeat(crate::MAX_CONTRIBUTION_RECORD_KEY_BYTES + 1),
        ] {
            record.scope_key = scope.to_owned();
            assert!(matches!(
                check_contribution_record(&record),
                Err(StoreError::RecordRefused { .. })
            ));
        }
    }

    #[tokio::test]
    async fn contribution_reads_select_scope_versions_and_refuse_corruption() {
        let store = InMemoryStore::new();
        let principal = operator("read-scopes");
        let snapshot = SealedServiceSnapshot {
            snapshot_bytes: b"sealed".to_vec(),
        };
        store
            .put_service_snapshot(&principal, &snapshot, None)
            .await
            .unwrap();
        assert_eq!(
            store.contribution_chain_head(&principal).await.unwrap(),
            None
        );
        let mut operation = OperationRecord {
            key: OperationKey {
                client_id: "client".to_owned(),
                application_id: "application".to_owned(),
                tenant_id: "tenant".to_owned(),
                api_major: "v1".to_owned(),
                operation_kind: "submission".to_owned(),
                idempotency_key: "first".to_owned(),
            },
            operation_id: "first".to_owned(),
            semantic_fingerprint_sha256: bytes_sha256(b"first"),
            created_at_unix_seconds: 100,
            result_bytes: b"result".to_vec(),
        };
        let make_record = |kind, key: &str, scope: &str, bytes: &[u8]| ContributionRecordWrite {
            kind,
            record_key: key.to_owned(),
            scope_key: scope.to_owned(),
            record_bytes: bytes.to_vec(),
            projection: (kind == ContributionRecordKind::Claim).then(projection_fields),
        };
        let records = [
            make_record(ContributionRecordKind::Claim, "zeta", "subject", b"zeta-v1"),
            make_record(
                ContributionRecordKind::Claim,
                "alpha",
                "subject",
                b"alpha-v1",
            ),
            make_record(ContributionRecordKind::Event, "event", "subject", b"event"),
            make_record(
                ContributionRecordKind::Claim,
                "beta",
                "other-subject",
                b"beta",
            ),
        ];
        store
            .put_service_snapshot_and_operation(
                &principal,
                &snapshot,
                SnapshotRevision(1),
                &operation,
                0,
                &records,
                0,
            )
            .await
            .unwrap();
        operation.operation_id = "second".to_owned();
        operation.key.idempotency_key = "second".to_owned();
        let update = [make_record(
            ContributionRecordKind::Claim,
            "zeta",
            "subject",
            b"zeta-v2",
        )];
        store
            .put_service_snapshot_and_operation(
                &principal,
                &snapshot,
                SnapshotRevision(2),
                &operation,
                0,
                &update,
                4,
            )
            .await
            .unwrap();
        let rows = store.list_contribution_records(&principal).await.unwrap();
        let expected_head = records.iter().chain(update.iter()).fold(
            contribution_chain_genesis_sha256(),
            |head, row| {
                contribution_chain_step_sha256(
                    &head,
                    row.kind,
                    &row.record_key,
                    &contribution_record_sha256(&row.record_bytes),
                )
            },
        );
        assert_eq!(
            store.contribution_chain_head(&principal).await.unwrap(),
            Some(ContributionChainHead {
                sequence: 5,
                chain_sha256: expected_head
            })
        );
        assert_eq!(
            store
                .latest_contribution_record(&principal, ContributionRecordKind::Claim, "zeta")
                .await
                .unwrap(),
            Some(rows[4].clone())
        );
        assert_eq!(
            store
                .first_contribution_record_in_scope(
                    &principal,
                    ContributionRecordKind::Claim,
                    "subject"
                )
                .await
                .unwrap(),
            Some(rows[0].clone())
        );
        assert_eq!(
            store
                .contribution_projection(&principal, &projection_query("subject"))
                .await
                .unwrap()
                .records,
            vec![rows[1].clone(), rows[4].clone()]
        );
        assert_eq!(
            store
                .latest_contribution_record(&principal, ContributionRecordKind::Claim, "missing")
                .await
                .unwrap(),
            None
        );
        assert_eq!(
            store
                .first_contribution_record_in_scope(
                    &principal,
                    ContributionRecordKind::Claim,
                    "missing"
                )
                .await
                .unwrap(),
            None
        );
        assert_eq!(
            store
                .contribution_projection(&principal, &projection_query("missing"))
                .await
                .unwrap(),
            ContributionProjectionPage {
                snapshot_revision: Some(SnapshotRevision(3)),
                ..ContributionProjectionPage::default()
            }
        );
        assert_eq!(
            store
                .latest_contribution_record(
                    &operator("other-operator"),
                    ContributionRecordKind::Claim,
                    "zeta"
                )
                .await
                .unwrap(),
            None
        );
        store
            .with_state(|state| {
                let stored = state
                    .contribution_records
                    .get_mut(principal.as_str())
                    .unwrap();
                for index in [0, 2, 3] {
                    stored[index].record_bytes = b"corrupt-unselected-payload".to_vec();
                }
            })
            .unwrap();
        assert_eq!(
            store
                .contribution_projection(&principal, &projection_query("subject"))
                .await
                .unwrap()
                .records,
            vec![rows[1].clone(), rows[4].clone()]
        );
        assert!(matches!(
            store.list_contribution_records(&principal).await,
            Err(StoreError::Backend { .. })
        ));
        store
            .with_state(|state| {
                state
                    .contribution_records
                    .get_mut(principal.as_str())
                    .unwrap()[1]
                    .record_bytes = b"corrupt-before-cursor".to_vec();
            })
            .unwrap();
        let mut cursor_query = projection_query("subject");
        cursor_query.after_record_key = Some("alpha".to_owned());
        let cursor_page = store
            .contribution_projection(&principal, &cursor_query)
            .await
            .unwrap();
        assert_eq!(cursor_page.records, vec![rows[4].clone()]);
        assert_eq!(
            cursor_page.counts_by_type,
            BTreeMap::from([(
                "work:review".to_owned(),
                ContributionProjectionCounts {
                    active: 2,
                    disputed: 0
                },
            )])
        );
        assert!(matches!(
            store
                .contribution_projection(&principal, &projection_query("subject"))
                .await,
            Err(StoreError::Backend { .. })
        ));
        let damaged = operator("damaged");
        store
            .put_service_snapshot(&damaged, &snapshot, None)
            .await
            .unwrap();
        store
            .put_service_snapshot_and_operation(
                &damaged,
                &snapshot,
                SnapshotRevision(1),
                &operation,
                0,
                &update,
                0,
            )
            .await
            .unwrap();
        store
            .with_state(|state| {
                state
                    .contribution_records
                    .get_mut(damaged.as_str())
                    .unwrap()[0]
                    .record_bytes = b"tampered".to_vec();
            })
            .unwrap();
        assert!(matches!(
            store.contribution_chain_head(&damaged).await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store
                .latest_contribution_record(&damaged, ContributionRecordKind::Claim, "zeta")
                .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store
                .first_contribution_record_in_scope(
                    &damaged,
                    ContributionRecordKind::Claim,
                    "subject"
                )
                .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store
                .contribution_projection(&damaged, &projection_query("subject"))
                .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store.list_contribution_records(&damaged).await,
            Err(StoreError::Backend { .. })
        ));
        store
            .with_state(|state| {
                let row = &mut state
                    .contribution_records
                    .get_mut(damaged.as_str())
                    .unwrap()[0];
                row.record_bytes = update[0].record_bytes.clone();
                row.chain_sha256 = contribution_chain_genesis_sha256();
            })
            .unwrap();
        assert!(matches!(
            store.list_contribution_records(&damaged).await,
            Err(StoreError::Backend { .. })
        ));
        store
            .with_state(|state| {
                state
                    .contribution_records
                    .get_mut(damaged.as_str())
                    .unwrap()[0]
                    .projection = None;
            })
            .unwrap();
        assert!(matches!(
            store
                .latest_contribution_record(&damaged, ContributionRecordKind::Claim, "zeta")
                .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store
                .contribution_projection(&damaged, &projection_query("subject"))
                .await,
            Err(StoreError::Backend { .. })
        ));
    }

    #[tokio::test]
    async fn atomic_operations_are_operator_partitioned_and_pruned_locally() {
        let store = InMemoryStore::new();
        let operator_a = OperatorPrincipal::new("operator-a").unwrap();
        let operator_b = OperatorPrincipal::new("operator-b").unwrap();
        let initial = SealedServiceSnapshot {
            snapshot_bytes: b"initial".to_vec(),
        };
        for operator in [&operator_a, &operator_b] {
            assert_eq!(
                store
                    .put_service_snapshot(operator, &initial, None)
                    .await
                    .unwrap(),
                SnapshotRevision(1)
            );
        }
        let key = OperationKey {
            client_id: "client.one".to_owned(),
            application_id: "application.one".to_owned(),
            tenant_id: "tenant.one".to_owned(),
            api_major: "v1".to_owned(),
            operation_kind: "consumer-submission".to_owned(),
            idempotency_key: "same-key".to_owned(),
        };
        let operation_a = OperationRecord {
            key: key.clone(),
            operation_id: "operation.a".to_owned(),
            semantic_fingerprint_sha256: format!("sha256:{}", "a".repeat(64)),
            created_at_unix_seconds: 10,
            result_bytes: b"result-a".to_vec(),
        };
        let operation_b = OperationRecord {
            operation_id: "operation.b".to_owned(),
            semantic_fingerprint_sha256: format!("sha256:{}", "b".repeat(64)),
            created_at_unix_seconds: 20,
            result_bytes: b"result-b".to_vec(),
            ..operation_a.clone()
        };
        let candidate = SealedServiceSnapshot {
            snapshot_bytes: b"candidate".to_vec(),
        };
        store
            .put_service_snapshot_and_operation(
                &operator_a,
                &candidate,
                SnapshotRevision(1),
                &operation_a,
                0,
                &[],
                0,
            )
            .await
            .unwrap();
        store
            .put_service_snapshot_and_operation(
                &operator_b,
                &candidate,
                SnapshotRevision(1),
                &operation_b,
                1_000,
                &[],
                0,
            )
            .await
            .unwrap();
        assert_eq!(
            store.get_operation(&operator_a, &key).await.unwrap(),
            Some(operation_a.clone())
        );
        assert_eq!(
            store.get_operation(&operator_b, &key).await.unwrap(),
            Some(operation_b.clone())
        );
        assert_eq!(
            store
                .get_operation_by_id(&operator_a, &operation_a.operation_id)
                .await
                .unwrap(),
            Some(operation_a.clone()),
        );
        assert_eq!(
            store
                .get_operation_by_id(&operator_a, "unknown")
                .await
                .unwrap(),
            None
        );
        assert_eq!(
            store
                .get_operation_by_id(&operator_b, &operation_a.operation_id)
                .await
                .unwrap(),
            None,
        );
        for invalid in ["", "bad\0id", &"x".repeat(crate::MAX_STORE_KEY_BYTES + 1)] {
            assert!(matches!(
                store.get_operation_by_id(&operator_a, invalid).await,
                Err(StoreError::RecordRefused { .. }),
            ));
        }
        let duplicate = OperationRecord {
            key: OperationKey {
                idempotency_key: "different-key-same-id".to_owned(),
                ..key.clone()
            },
            ..operation_a.clone()
        };
        let snapshot_before = store.get_service_snapshot(&operator_a).await.unwrap();
        let journal_before = store.journal(0, 100).await.unwrap();
        assert!(matches!(
            store
                .put_service_snapshot_and_operation(
                    &operator_a,
                    &initial,
                    SnapshotRevision(2),
                    &duplicate,
                    0,
                    &[],
                    0,
                )
                .await,
            Err(StoreError::RecordRefused { .. }),
        ));
        assert_eq!(
            store.get_service_snapshot(&operator_a).await.unwrap(),
            snapshot_before
        );
        assert_eq!(
            store
                .get_operation(&operator_a, &duplicate.key)
                .await
                .unwrap(),
            None
        );
        assert_eq!(
            store
                .get_operation_by_id(&operator_a, &operation_a.operation_id)
                .await
                .unwrap(),
            Some(operation_a.clone()),
        );
        assert_eq!(store.journal(0, 100).await.unwrap(), journal_before);

        let newer = OperationRecord {
            key: OperationKey {
                idempotency_key: "new-key".to_owned(),
                ..key.clone()
            },
            operation_id: "operation.a.new".to_owned(),
            semantic_fingerprint_sha256: format!("sha256:{}", "c".repeat(64)),
            created_at_unix_seconds: 200,
            result_bytes: b"result-new".to_vec(),
        };
        store
            .put_service_snapshot_and_operation(
                &operator_a,
                &SealedServiceSnapshot {
                    snapshot_bytes: b"candidate-2".to_vec(),
                },
                SnapshotRevision(2),
                &newer,
                100,
                &[],
                0,
            )
            .await
            .unwrap();
        assert_eq!(store.get_operation(&operator_a, &key).await.unwrap(), None);
        assert_eq!(
            store
                .get_operation_by_id(&operator_a, &operation_a.operation_id)
                .await
                .unwrap(),
            None,
        );
        assert_eq!(
            store
                .get_operation_by_id(&operator_a, &newer.operation_id)
                .await
                .unwrap(),
            Some(newer),
        );
        assert_eq!(
            store.get_operation(&operator_b, &key).await.unwrap(),
            Some(operation_b)
        );
    }

    #[tokio::test]
    async fn operation_purge_is_capped_oldest_first_and_releases_ids_eagerly() {
        let store = InMemoryStore::new();
        let operator = OperatorPrincipal::new("operator-purge-cap").unwrap();
        let candidate = SealedServiceSnapshot {
            snapshot_bytes: b"candidate".to_vec(),
        };
        store
            .put_service_snapshot(&operator, &candidate, None)
            .await
            .unwrap();
        let operation_at = |index: usize, created_at: u64| OperationRecord {
            key: OperationKey {
                client_id: "client.one".to_owned(),
                application_id: "application.one".to_owned(),
                tenant_id: "tenant.one".to_owned(),
                api_major: "v1".to_owned(),
                operation_kind: "consumer-submission".to_owned(),
                idempotency_key: format!("key-{index}"),
            },
            operation_id: format!("operation-{index}"),
            semantic_fingerprint_sha256: format!("sha256:{}", "a".repeat(64)),
            created_at_unix_seconds: created_at,
            result_bytes: b"result".to_vec(),
        };
        let backlog = crate::MAX_OPERATION_PURGE_PER_COMMIT + 5;
        let mut revision = SnapshotRevision(1);
        for index in 0..backlog {
            let committed = store
                .put_service_snapshot_and_operation(
                    &operator,
                    &candidate,
                    revision,
                    &operation_at(index, 100 + index as u64),
                    0,
                    &[],
                    0,
                )
                .await
                .unwrap();
            revision = match committed {
                AtomicServiceOperationOutcome::Committed { revision } => revision,
                AtomicServiceOperationOutcome::Existing { .. } => {
                    panic!("fresh operation key replayed as existing");
                }
            };
        }
        // One commit retires the whole backlog horizon: exactly the cap purges, oldest
        // first, and the remainder stays readable until a later commit drains it.
        let drain = operation_at(backlog, 10_000);
        store
            .put_service_snapshot_and_operation(
                &operator,
                &candidate,
                revision,
                &drain,
                5_000,
                &[],
                0,
            )
            .await
            .unwrap();
        revision = SnapshotRevision(revision.0 + 1);
        for index in 0..crate::MAX_OPERATION_PURGE_PER_COMMIT {
            assert_eq!(
                store
                    .get_operation(&operator, &operation_at(index, 0).key)
                    .await
                    .unwrap(),
                None,
                "expired row {index} below the purge cap must be gone"
            );
        }
        for index in crate::MAX_OPERATION_PURGE_PER_COMMIT..backlog {
            assert!(
                store
                    .get_operation(&operator, &operation_at(index, 0).key)
                    .await
                    .unwrap()
                    .is_some(),
                "expired row {index} above the purge cap must stay readable"
            );
        }
        // Expiry releases the identifier immediately even while the row lingers: rebind
        // the newest lingering id to a fresh key on the very next commit.
        let lingering = backlog - 1;
        let rebound = OperationRecord {
            key: OperationKey {
                idempotency_key: "key-rebound".to_owned(),
                ..operation_at(lingering, 0).key.clone()
            },
            operation_id: format!("operation-{lingering}"),
            semantic_fingerprint_sha256: format!("sha256:{}", "b".repeat(64)),
            created_at_unix_seconds: 10_000,
            result_bytes: b"rebound".to_vec(),
        };
        store
            .put_service_snapshot_and_operation(
                &operator,
                &candidate,
                revision,
                &rebound,
                5_000,
                &[],
                0,
            )
            .await
            .unwrap();
        revision = SnapshotRevision(revision.0 + 1);
        assert_eq!(
            store
                .get_operation(&operator, &operation_at(lingering, 0).key)
                .await
                .unwrap(),
            None,
            "rebinding an expired id releases its lingering row"
        );
        assert_eq!(
            store
                .get_operation_by_id(&operator, &rebound.operation_id)
                .await
                .unwrap(),
            Some(rebound.clone()),
        );
        // The next commit drains the four rows the capped purge left behind.
        let last = operation_at(backlog + 1, 10_000);
        store
            .put_service_snapshot_and_operation(
                &operator,
                &candidate,
                revision,
                &last,
                5_000,
                &[],
                0,
            )
            .await
            .unwrap();
        for index in crate::MAX_OPERATION_PURGE_PER_COMMIT..lingering {
            assert_eq!(
                store
                    .get_operation(&operator, &operation_at(index, 0).key)
                    .await
                    .unwrap(),
                None,
                "expired row {index} must drain on a later commit"
            );
        }
        assert_eq!(
            store.get_operation(&operator, &rebound.key).await.unwrap(),
            Some(rebound)
        );
        assert_eq!(
            store.get_operation(&operator, &last.key).await.unwrap(),
            Some(last)
        );
    }

    #[tokio::test]
    async fn expired_operation_key_neither_replays_nor_conflicts() {
        let store = InMemoryStore::new();
        let operator = OperatorPrincipal::new("operator-expired-key").unwrap();
        let snapshot = SealedServiceSnapshot {
            snapshot_bytes: b"candidate".to_vec(),
        };
        store
            .put_service_snapshot(&operator, &snapshot, None)
            .await
            .unwrap();
        let original = OperationRecord {
            key: OperationKey {
                client_id: "client.one".to_owned(),
                application_id: "application.one".to_owned(),
                tenant_id: "tenant.one".to_owned(),
                api_major: "v1".to_owned(),
                operation_kind: "consumer-submission".to_owned(),
                idempotency_key: "key-reused".to_owned(),
            },
            operation_id: "operation.original".to_owned(),
            semantic_fingerprint_sha256: format!("sha256:{}", "a".repeat(64)),
            created_at_unix_seconds: 100,
            result_bytes: b"original".to_vec(),
        };
        store
            .put_service_snapshot_and_operation(
                &operator,
                &snapshot,
                SnapshotRevision(1),
                &original,
                0,
                &[],
                0,
            )
            .await
            .unwrap();
        let reused = OperationRecord {
            operation_id: "operation.reused".to_owned(),
            semantic_fingerprint_sha256: format!("sha256:{}", "c".repeat(64)),
            created_at_unix_seconds: 10_000,
            result_bytes: b"reused".to_vec(),
            ..original.clone()
        };
        // Same key, new meaning, past the horizon: commits fresh, no idempotency conflict.
        assert!(matches!(
            store
                .put_service_snapshot_and_operation(
                    &operator,
                    &snapshot,
                    SnapshotRevision(2),
                    &reused,
                    5_000,
                    &[],
                    0,
                )
                .await
                .unwrap(),
            AtomicServiceOperationOutcome::Committed {
                revision: SnapshotRevision(3)
            }
        ));
        assert_eq!(
            store.get_operation(&operator, &original.key).await.unwrap(),
            Some(reused.clone())
        );
        assert_eq!(
            store
                .get_operation_by_id(&operator, &original.operation_id)
                .await
                .unwrap(),
            None
        );
        // Same key and exact meaning, past the horizon: no Existing replay; the write meets
        // the revision fence like any new operation.
        assert!(matches!(
            store
                .put_service_snapshot_and_operation(
                    &operator,
                    &snapshot,
                    SnapshotRevision(1),
                    &reused,
                    20_000,
                    &[],
                    0,
                )
                .await,
            Err(StoreError::RevisionConflict { .. })
        ));
    }

    #[tokio::test]
    async fn journal_head_reports_the_last_sequence_without_gap_verification() {
        let store = InMemoryStore::new();
        assert_eq!(store.journal_head().await.unwrap(), 0);
        store.put_roster(&roster()).await.unwrap();
        store.put_roster(&roster()).await.unwrap();
        store.put_roster(&roster()).await.unwrap();
        assert_eq!(store.journal_head().await.unwrap(), 3);
        store.remove_journal_record_for_test(2).unwrap();
        // The cheap probe still answers; the verified probe is the one that refuses.
        assert_eq!(store.journal_head().await.unwrap(), 3);
        assert!(matches!(
            store.journal_high_water().await,
            Err(StoreError::JournalNotGapless { .. })
        ));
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

    fn delivery_key(key: &str) -> EvidenceDeliveryKey {
        EvidenceDeliveryKey {
            tenant_id: "tenant-1".to_owned(),
            key_epoch: 1,
            idempotency_key: key.to_owned(),
        }
    }

    fn evidence_envelope(id: &str, key: &str, bytes: &[u8]) -> EvidenceRecordEnvelope {
        EvidenceRecordEnvelope {
            record_kind: "typed-interaction-event".to_owned(),
            record_id: id.to_owned(),
            delivery: delivery_key(key),
            record_bytes: bytes.to_vec(),
        }
    }

    fn transition_envelope(
        id: &str,
        key: &str,
        target_id: &str,
        expected_lifecycle_revision: u64,
        bytes: &[u8],
    ) -> EvidenceTransitionEnvelope {
        EvidenceTransitionEnvelope {
            transition_id: id.to_owned(),
            target_kind: "typed-interaction-event".to_owned(),
            target_id: target_id.to_owned(),
            delivery: delivery_key(key),
            expected_lifecycle_revision,
            transition_bytes: bytes.to_vec(),
        }
    }

    #[tokio::test]
    async fn evidence_records_are_immutable_and_deliveries_are_idempotent() {
        let store = InMemoryStore::new();
        let first = store
            .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
            .await
            .unwrap();
        assert!(matches!(first, EvidencePutOutcome::Stored { .. }));

        // Byte-identical redelivery under the same identity: an idempotent no-op.
        assert_eq!(
            store
                .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
                .await
                .unwrap(),
            EvidencePutOutcome::DuplicateDelivery
        );
        // Same delivery identity, different content: the key is already bound to meaning.
        assert!(matches!(
            store
                .put_evidence_record(&evidence_envelope("event-2", "idem-1", b"other"))
                .await,
            Err(StoreError::IdempotencyConflict { .. })
        ));
        // Same record identity, different bytes: immutable records are never overwritten.
        assert!(matches!(
            store
                .put_evidence_record(&evidence_envelope("event-1", "idem-2", b"tampered"))
                .await,
            Err(StoreError::ImmutableConflict { .. })
        ));
        // Same record identity, same bytes, NEW delivery identity: a record is admitted
        // once; a second admission under a fresh key is the duplication influence cannot
        // multiply through.
        assert!(matches!(
            store
                .put_evidence_record(&evidence_envelope("event-1", "idem-3", b"wire-bytes"))
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
        // Every refusal wrote nothing and journalled nothing: exactly one stored record,
        // exactly one journal entry.
        assert_eq!(store.list_evidence_records().await.unwrap().len(), 1);
        assert_eq!(store.journal(0, 100).await.unwrap().len(), 1);

        let read = store
            .get_evidence_record("typed-interaction-event", "event-1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(read.record_sha256, bytes_sha256(b"wire-bytes"));
        assert_eq!(
            read.payload,
            EvidencePayload::Available {
                record_bytes: b"wire-bytes".to_vec()
            }
        );
        assert_eq!(
            store
                .get_evidence_delivery(&delivery_key("idem-1"))
                .await
                .unwrap(),
            Some(bytes_sha256(b"wire-bytes"))
        );
    }

    #[tokio::test]
    async fn evidence_gates_refuse_invalid_input_before_storage() {
        let store = InMemoryStore::new();
        // Empty bytes are nothing to store.
        assert!(matches!(
            store
                .put_evidence_record(&evidence_envelope("event-1", "idem-1", b""))
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
        // An empty record identity is refused.
        let no_id = evidence_envelope("", "idem-1", b"wire-bytes");
        assert!(matches!(
            store.put_evidence_record(&no_id).await,
            Err(StoreError::RecordRefused { .. })
        ));
        let out_of_range_revision = transition_envelope(
            "transition-1",
            "idem-transition",
            "event-1",
            MAX_EVIDENCE_LIFECYCLE_REVISION + 1,
            b"transition",
        );
        assert!(matches!(
            store.put_evidence_transition(&out_of_range_revision).await,
            Err(StoreError::RecordRefused { .. })
        ));
        assert!(store.list_evidence_records().await.unwrap().is_empty());
        assert!(store.journal(0, 100).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn transitions_require_their_stored_target_and_are_immutable() {
        let store = InMemoryStore::new();
        // A transition about a record the store has never seen is refused, not archived.
        assert!(matches!(
            store
                .put_evidence_transition(&transition_envelope(
                    "transition-1",
                    "idem-t1",
                    "event-1",
                    0,
                    b"transition-bytes"
                ))
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
        store
            .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
            .await
            .unwrap();
        assert!(matches!(
            store
                .put_evidence_transition(&transition_envelope(
                    "transition-1",
                    "idem-t1",
                    "event-1",
                    0,
                    b"transition-bytes"
                ))
                .await
                .unwrap(),
            EvidencePutOutcome::Stored { .. }
        ));
        // Delivery idempotency and identity immutability mirror the record rules.
        assert_eq!(
            store
                .put_evidence_transition(&transition_envelope(
                    "transition-1",
                    "idem-t1",
                    "event-1",
                    MAX_EVIDENCE_LIFECYCLE_REVISION,
                    b"transition-bytes"
                ))
                .await
                .unwrap(),
            EvidencePutOutcome::DuplicateDelivery
        );
        assert!(matches!(
            store
                .put_evidence_transition(&transition_envelope(
                    "transition-1",
                    "idem-t2",
                    "event-1",
                    1,
                    b"other-bytes"
                ))
                .await,
            Err(StoreError::ImmutableConflict { .. })
        ));
        assert!(matches!(
            store
                .put_evidence_transition(&transition_envelope(
                    "transition-1",
                    "idem-t3",
                    "event-1",
                    1,
                    b"transition-bytes"
                ))
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
        let read = store
            .get_evidence_transition("transition-1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(read.transition_sha256, bytes_sha256(b"transition-bytes"));
        assert_eq!(read.target_id, "event-1");
        assert_eq!(store.list_evidence_transitions().await.unwrap().len(), 1);
        assert_eq!(
            store
                .get_evidence_record("typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .lifecycle_revision,
            1
        );
        assert_eq!(store.journal(0, 100).await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn remediation_persist_03_transition_cas_is_atomic_and_duplicate_first() {
        let store = InMemoryStore::new();
        store
            .put_evidence_record(&evidence_envelope("event-cas", "idem-record", b"wire"))
            .await
            .unwrap();
        let left = transition_envelope("transition-left", "idem-left", "event-cas", 0, b"left");
        let right = transition_envelope("transition-right", "idem-right", "event-cas", 0, b"right");

        let (left_result, right_result) = tokio::join!(
            store.put_evidence_transition(&left),
            store.put_evidence_transition(&right)
        );
        let (winner, loser_delivery) = match (&left_result, &right_result) {
            (
                Ok(EvidencePutOutcome::Stored { .. }),
                Err(StoreError::RevisionConflict {
                    expected: Some(0),
                    found: Some(1),
                }),
            ) => (&left, &right.delivery),
            (
                Err(StoreError::RevisionConflict {
                    expected: Some(0),
                    found: Some(1),
                }),
                Ok(EvidencePutOutcome::Stored { .. }),
            ) => (&right, &left.delivery),
            unexpected => panic!("expected one CAS winner and one stale loser, got {unexpected:?}"),
        };

        assert_eq!(
            store
                .get_evidence_record("typed-interaction-event", "event-cas")
                .await
                .unwrap()
                .unwrap()
                .lifecycle_revision,
            1
        );
        assert_eq!(store.list_evidence_transitions().await.unwrap().len(), 1);
        assert_eq!(store.journal(0, 100).await.unwrap().len(), 2);
        assert_eq!(
            store.get_evidence_delivery(loser_delivery).await.unwrap(),
            None
        );

        let duplicate = EvidenceTransitionEnvelope {
            expected_lifecycle_revision: MAX_EVIDENCE_LIFECYCLE_REVISION,
            ..winner.clone()
        };
        assert_eq!(
            store.put_evidence_transition(&duplicate).await.unwrap(),
            EvidencePutOutcome::DuplicateDelivery
        );
        let stale = transition_envelope("transition-stale", "idem-stale", "event-cas", 0, b"stale");
        assert!(matches!(
            store.put_evidence_transition(&stale).await,
            Err(StoreError::RevisionConflict {
                expected: Some(0),
                found: Some(1),
            })
        ));
        assert_eq!(
            store.get_evidence_delivery(&stale.delivery).await.unwrap(),
            None
        );
        assert_eq!(store.list_evidence_transitions().await.unwrap().len(), 1);
        assert_eq!(store.journal(0, 100).await.unwrap().len(), 2);

        store
            .set_evidence_lifecycle_revision_for_test(
                "typed-interaction-event",
                "event-cas",
                MAX_EVIDENCE_LIFECYCLE_REVISION,
            )
            .unwrap();
        let exhausted = transition_envelope(
            "transition-exhausted",
            "idem-exhausted",
            "event-cas",
            MAX_EVIDENCE_LIFECYCLE_REVISION,
            b"exhausted",
        );
        assert!(matches!(
            store.put_evidence_transition(&exhausted).await,
            Err(StoreError::Backend { .. })
        ));
        assert_eq!(
            store
                .get_evidence_delivery(&exhausted.delivery)
                .await
                .unwrap(),
            None
        );
        assert_eq!(store.list_evidence_transitions().await.unwrap().len(), 1);
        assert_eq!(store.journal(0, 100).await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn erasure_requires_its_stored_transition_and_tombstones_without_reconstruction() {
        let store = InMemoryStore::new();
        store
            .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
            .await
            .unwrap();
        let erasure = EvidenceErasureRequest {
            record_kind: "typed-interaction-event".to_owned(),
            record_id: "event-1".to_owned(),
            erasure_transition_id: "transition-erase".to_owned(),
            tombstone_bytes: b"tombstone-coordinates".to_vec(),
        };
        // No stored erasure transition: erasure is refused, content survives.
        assert!(matches!(
            store.erase_evidence_record(&erasure).await,
            Err(StoreError::RecordRefused { .. })
        ));
        // A stored transition targeting a DIFFERENT record does not authorize this erasure.
        store
            .put_evidence_record(&evidence_envelope("event-2", "idem-2", b"other-wire"))
            .await
            .unwrap();
        store
            .put_evidence_transition(&transition_envelope(
                "transition-erase",
                "idem-t1",
                "event-2",
                0,
                b"erasure-wire",
            ))
            .await
            .unwrap();
        assert!(matches!(
            store.erase_evidence_record(&erasure).await,
            Err(StoreError::RecordRefused { .. })
        ));
        // The authoritative erasure transition, stored and targeting exactly this record.
        store
            .put_evidence_transition(&transition_envelope(
                "transition-erase-1",
                "idem-t2",
                "event-1",
                0,
                b"erasure-wire-1",
            ))
            .await
            .unwrap();
        let erasure = EvidenceErasureRequest {
            erasure_transition_id: "transition-erase-1".to_owned(),
            ..erasure
        };
        store.erase_evidence_record(&erasure).await.unwrap();
        // Re-erasure with the same tombstone is an idempotent no-op; a different tombstone
        // conflicts. The tombstone is terminal in both cases.
        store.erase_evidence_record(&erasure).await.unwrap();
        let mut different = erasure.clone();
        different.tombstone_bytes = b"other-tombstone".to_vec();
        assert!(matches!(
            store.erase_evidence_record(&different).await,
            Err(StoreError::ImmutableConflict { .. })
        ));

        let erased = store
            .get_evidence_record("typed-interaction-event", "event-1")
            .await
            .unwrap()
            .unwrap();
        // Identity, delivery binding, and the original content witness survive; content
        // does not, and the tombstone cannot reconstruct it.
        assert_eq!(erased.record_sha256, bytes_sha256(b"wire-bytes"));
        assert_eq!(erased.delivery, delivery_key("idem-1"));
        assert_eq!(
            erased.payload,
            EvidencePayload::Erased {
                tombstone_bytes: b"tombstone-coordinates".to_vec()
            }
        );
        // The delivery binding survives erasure: a byte-identical redelivery is still a
        // duplicate delivery, never a resurrection.
        assert_eq!(
            store
                .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
                .await
                .unwrap(),
            EvidencePutOutcome::DuplicateDelivery
        );
        // A NEW delivery identity cannot re-admit the erased record.
        assert!(matches!(
            store
                .put_evidence_record(&evidence_envelope("event-1", "idem-fresh", b"wire-bytes"))
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
        // Even different content under the erased identity refuses.
        assert!(matches!(
            store
                .put_evidence_record(&evidence_envelope("event-1", "idem-fresh2", b"anything"))
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
        // Erasure journalled exactly once: idempotent re-erasure does not repeat history.
        let journal = store.journal(0, 100).await.unwrap();
        assert_eq!(
            journal
                .iter()
                .filter(|record| matches!(record.event, StoreEvent::EvidenceRecordErased { .. }))
                .count(),
            1
        );
    }

    #[tokio::test]
    async fn remediation_math_01_memory_adapter_put_artifact_matrix() {
        crate::check_artifact_binding_store_conformance(&InMemoryStore::new())
            .await
            .unwrap();
    }

    #[test]
    fn remediation_persist_06_validator_shape_table() {
        crate::check_continuity_signature_shape_cases().unwrap();
    }

    #[tokio::test]
    async fn remediation_persist_06_memory_adapter_shape_cas_and_conflict() {
        crate::check_continuity_signature_store_conformance(&InMemoryStore::new())
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn continuity_rosters_replace_whole_and_journal() {
        let store = InMemoryStore::new();
        // A stand-in governor signature: the store never verifies it, but it must be the
        // shared 128-lowercase-hex shape every adapter accepts.
        let signature = "ab".repeat(64);
        assert!(
            store
                .get_continuity_roster("tenant-1")
                .await
                .unwrap()
                .is_none()
        );
        // Empty bytes are no roster.
        assert!(matches!(
            store
                .put_continuity_roster(
                    "tenant-1",
                    &SealedContinuityRoster {
                        roster_bytes: Vec::new(),
                        signature_hex: signature.clone(),
                    },
                    None
                )
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
        // An empty signature is no roster either: it could never be re-verified on open.
        assert!(matches!(
            store
                .put_continuity_roster(
                    "tenant-1",
                    &SealedContinuityRoster {
                        roster_bytes: b"continuity-v1".to_vec(),
                        signature_hex: String::new(),
                    },
                    None
                )
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
        let first = SealedContinuityRoster {
            roster_bytes: b"continuity-v1".to_vec(),
            signature_hex: signature.clone(),
        };
        // The first write fences against "no row yet" and is assigned revision 1.
        assert_eq!(
            store
                .put_continuity_roster("tenant-1", &first, None)
                .await
                .unwrap(),
            SnapshotRevision(1)
        );
        let second = SealedContinuityRoster {
            roster_bytes: b"continuity-v2".to_vec(),
            signature_hex: signature.clone(),
        };
        // A stale write — one that still believes there is no row — is refused and writes
        // nothing: the compare-and-set fence that makes publication non-clobbering.
        assert!(matches!(
            store.put_continuity_roster("tenant-1", &second, None).await,
            Err(StoreError::RevisionConflict {
                expected: None,
                found: Some(1)
            })
        ));
        // The correct fence advances the roster whole and is assigned revision 2.
        assert_eq!(
            store
                .put_continuity_roster("tenant-1", &second, Some(SnapshotRevision(1)))
                .await
                .unwrap(),
            SnapshotRevision(2)
        );
        // The newest roster wins whole; history is in the journal.
        assert_eq!(
            store
                .get_continuity_roster("tenant-1")
                .await
                .unwrap()
                .unwrap(),
            StoredContinuityRoster {
                roster: second,
                revision: SnapshotRevision(2)
            }
        );
        // Tenants are isolated.
        assert!(
            store
                .get_continuity_roster("tenant-2")
                .await
                .unwrap()
                .is_none()
        );
        let journal = store.journal(0, 100).await.unwrap();
        assert_eq!(journal.len(), 2);
        assert!(matches!(
            &journal[1].event,
            StoreEvent::ContinuityRosterReplaced {
                tenant_id,
                roster_sha256,
            } if tenant_id == "tenant-1"
                && roster_sha256 == &bytes_sha256(b"continuity-v2")
        ));
    }

    #[tokio::test]
    async fn evidence_reads_fail_closed_on_corrupted_bytes_get_and_list() {
        // The store-contract digest witness: corrupting a row's bytes is refused on BOTH the
        // single-row get and the whole-set list, for records and transitions alike. This is
        // the parity the PostgreSQL adapter already enforced on its list paths.
        let store = InMemoryStore::new();
        store
            .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
            .await
            .unwrap();
        store
            .put_evidence_transition(&transition_envelope(
                "transition-1",
                "idem-t1",
                "event-1",
                0,
                b"transition-bytes",
            ))
            .await
            .unwrap();

        // Corrupt the record's bytes behind the store's back, leaving its witness intact.
        {
            let mut state = store.state.lock().unwrap();
            let record = state
                .evidence_records
                .get_mut(&("typed-interaction-event".to_owned(), "event-1".to_owned()))
                .unwrap();
            record.payload = EvidencePayload::Available {
                record_bytes: b"tampered-bytes".to_vec(),
            };
            let transition = state.evidence_transitions.get_mut("transition-1").unwrap();
            transition.transition_bytes = b"tampered-transition".to_vec();
        }
        assert!(matches!(
            store
                .get_evidence_record("typed-interaction-event", "event-1")
                .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store.list_evidence_records().await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store.get_evidence_transition("transition-1").await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store.list_evidence_transitions().await,
            Err(StoreError::Backend { .. })
        ));
    }

    #[tokio::test]
    async fn corrupted_tombstone_bytes_are_refused_on_read() {
        // A tombstone is non-reconstructing but still digest-witnessed: rewriting the
        // disposition record in place is refused on read, exactly like content bytes.
        let store = InMemoryStore::new();
        store
            .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
            .await
            .unwrap();
        store
            .put_evidence_transition(&transition_envelope(
                "transition-erase",
                "idem-t1",
                "event-1",
                0,
                b"erasure-wire",
            ))
            .await
            .unwrap();
        store
            .erase_evidence_record(&EvidenceErasureRequest {
                record_kind: "typed-interaction-event".to_owned(),
                record_id: "event-1".to_owned(),
                erasure_transition_id: "transition-erase".to_owned(),
                tombstone_bytes: b"tombstone-coordinates".to_vec(),
            })
            .await
            .unwrap();
        // The honest tombstone reads back with its witness satisfied.
        let erased = store
            .get_evidence_record("typed-interaction-event", "event-1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            erased.tombstone_sha256.as_deref(),
            Some(bytes_sha256(b"tombstone-coordinates").as_str())
        );
        // Corrupt the tombstone bytes behind the store's back, leaving the witness intact.
        {
            let mut state = store.state.lock().unwrap();
            let record = state
                .evidence_records
                .get_mut(&("typed-interaction-event".to_owned(), "event-1".to_owned()))
                .unwrap();
            record.payload = EvidencePayload::Erased {
                tombstone_bytes: b"a-different-tombstone".to_vec(),
            };
        }
        assert!(matches!(
            store
                .get_evidence_record("typed-interaction-event", "event-1")
                .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store.list_evidence_records().await,
            Err(StoreError::Backend { .. })
        ));
    }
}
