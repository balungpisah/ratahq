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
    AtomicServiceOperationOutcome, BusinessHistoryEvent, BusinessHistoryPage, BusinessHistoryQuery,
    BusinessHistoryWrite, ContributionChainHead, ContributionLedgerStore,
    ContributionProjectionCounts, ContributionProjectionPage, ContributionProjectionQuery,
    ContributionProjectionState, ContributionRecordKind, EngineArtifactStore, EvidenceDeliveryKey,
    EvidenceErasureRequest, EvidencePayload, EvidencePutOutcome, EvidenceRecordEnvelope,
    EvidenceTransitionEnvelope, EvidenceV2Store, JournalRecord, MAX_EVIDENCE_LIFECYCLE_REVISION,
    MAX_JOURNAL_PAGE, MAX_OPERATION_PURGE_PER_COMMIT, OperationKey, OperationRecord,
    RegistrationArchiveRecord, SealedContinuityRoster, SealedServiceSnapshot,
    ServiceOperationWrite, ServiceStateStore, SnapshotRevision, StatusChallengeRecord, StoreError,
    StoreEvent, StoredContinuityRoster, StoredContributionRecord, StoredEvidenceRecord,
    StoredEvidenceRecordCoordinate, StoredEvidenceTransition, StoredEvidenceTransitionCoordinate,
    StoredServiceSnapshot, SubjectSessionRecord, TenantJournalRecord, bytes_sha256,
    check_business_history_event, check_business_history_query, check_continuity_roster,
    check_contribution_projection_query, check_contribution_record,
    check_contribution_record_chain, check_contribution_record_key, check_evidence_delivery_key,
    check_evidence_erasure_request, check_evidence_record_envelope,
    check_evidence_transition_envelope, check_history_scope, check_operation, check_operation_key,
    check_registration_archive, check_sealed_service_snapshot, check_sha256,
    check_status_challenge, check_store_key, check_stored_contribution_record,
    check_subject_session, content_sha256, contribution_chain_genesis_sha256,
    contribution_chain_step_sha256, contribution_projection_row_admitted,
    contribution_record_sha256,
};
#[derive(Clone)]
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

#[derive(Clone, Default)]
struct State {
    rosters: BTreeMap<String, FirstPartyControlRoster>,
    service_snapshots: BTreeMap<String, StoredServiceSnapshot>,
    operations: BTreeMap<(String, OperationKey), MemoryOperation>,
    operation_ids: BTreeMap<(String, String), OperationKey>,
    contribution_records: BTreeMap<String, Vec<StoredContributionRecord>>,
    snapshots: BTreeMap<(String, String), (String, ObservationSnapshot)>,
    manifests: BTreeMap<String, MechanismManifest>,
    artifacts: BTreeMap<String, ExecutionArtifact>,
    /// `(tenant_id, record_kind, record_id)`: the record identity is tenant-partitioned.
    evidence_records: BTreeMap<(String, String, String), StoredEvidenceRecord>,
    /// `(tenant_id, transition_id)`.
    evidence_transitions: BTreeMap<(String, String), StoredEvidenceTransition>,
    evidence_deliveries: BTreeMap<EvidenceDeliveryKey, String>,
    continuity_rosters: BTreeMap<String, StoredContinuityRoster>,
    business_history: BTreeMap<String, Vec<BusinessHistoryEvent>>,
    /// Event positions remain monotonic even when retention removes every visible row.  Cursors
    /// are therefore safe across a purge and cannot accidentally resume at a reused position.
    business_history_high_water: BTreeMap<String, u64>,
    registration_archives: BTreeMap<(String, String), RegistrationArchiveRecord>,
    status_challenges: BTreeMap<(String, String), StatusChallengeRecord>,
    /// `(operator, verifier)`.
    subject_sessions: BTreeMap<(String, String), SubjectSessionRecord>,
    journal: Vec<JournalRecord>,
    /// Tenant-scoped evidence streams: `tenant_id` → `tenant_sequence` → journal record.
    /// Populated in the same locked mutation as the `journal` push, so a tenant's
    /// coordinates advance only on that tenant's own events. Stored per tenant rather
    /// than recomputed from `journal` so a row the test seam excises leaves a detectable
    /// gap here instead of silently renumbering.
    tenant_journal: BTreeMap<String, BTreeMap<u64, JournalRecord>>,
}

#[derive(Clone, Default)]
enum MemoryClock {
    #[default]
    Wall,
    Fixed(u64),
}

impl MemoryClock {
    fn now_unix_seconds(&self) -> Result<u64, StoreError> {
        match self {
            Self::Wall => now_unix_seconds(),
            Self::Fixed(now) => Ok(*now),
        }
    }
}

/// Process-local reference implementation of [`crate::Store`].
#[derive(Clone, Default)]
pub struct InMemoryStore {
    state: Arc<Mutex<State>>,
    clock: Arc<MemoryClock>,
}

impl InMemoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Construct a deterministic reference store for tests whose service commands use a
    /// caller-supplied clock. The default constructor deliberately remains wall-clock based so
    /// production-like in-memory runs retain and purge auxiliary rows under the same clock
    /// contract as the PostgreSQL adapter.
    #[doc(hidden)]
    pub fn new_with_clock(now_unix_seconds: u64) -> Self {
        Self {
            state: Arc::new(Mutex::new(State::default())),
            clock: Arc::new(MemoryClock::Fixed(now_unix_seconds)),
        }
    }

    fn now_unix_seconds(&self) -> Result<u64, StoreError> {
        self.clock.now_unix_seconds()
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
        tenant_id: &str,
        record_kind: &str,
        record_id: &str,
        record_bytes: Vec<u8>,
    ) -> Result<(), StoreError> {
        let digest = bytes_sha256(&record_bytes);
        self.with_state(|state| {
            let identity = (
                tenant_id.to_owned(),
                record_kind.to_owned(),
                record_id.to_owned(),
            );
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
        tenant_id: &str,
        transition_id: &str,
    ) -> Result<(), StoreError> {
        self.with_state(|state| {
            let key = (tenant_id.to_owned(), transition_id.to_owned());
            if let Some(removed) = state.evidence_transitions.remove(&key) {
                state.evidence_deliveries.remove(&removed.delivery);
            }
        })
    }

    /// Test seam for rebuild-hardening: excise one journal record by sequence, leaving the
    /// remaining sequences untouched so the journal — and the tenant stream mirroring it —
    /// develops a gap. The rebuild's gapless-sequence check must refuse a history with a
    /// hole rather than read past it. Not a production capability; the journal is
    /// otherwise append-only.
    #[doc(hidden)]
    pub fn remove_journal_record_for_test(&self, sequence: u64) -> Result<(), StoreError> {
        self.with_state(|state| {
            if let Some(record) = state
                .journal
                .iter()
                .find(|record| record.sequence == sequence)
                && let Some(tenant_id) = record.event.tenant_id()
                && let Some(stream) = state.tenant_journal.get_mut(tenant_id)
            {
                stream.retain(|_, stored| stored.sequence != sequence);
            }
            state.journal.retain(|record| record.sequence != sequence);
        })
    }

    /// Test seam for lifecycle-exhaustion parity. Production writes can only advance this
    /// counter through `put_evidence_transition`; tests may place an existing row at the shared
    /// adapter ceiling to prove the next write refuses without effects.
    #[doc(hidden)]
    pub fn set_evidence_lifecycle_revision_for_test(
        &self,
        tenant_id: &str,
        record_kind: &str,
        record_id: &str,
        revision: u64,
    ) -> Result<(), StoreError> {
        let identity = (
            tenant_id.to_owned(),
            record_kind.to_owned(),
            record_id.to_owned(),
        );
        self.with_state(|state| {
            let record = state.evidence_records.get_mut(&identity).ok_or_else(|| {
                StoreError::RecordRefused {
                    reason: format!(
                        "evidence record {}/{}/{} is not stored",
                        identity.0, identity.1, identity.2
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
    let record = JournalRecord {
        sequence,
        recorded_at_unix_seconds: recorded_at,
        event,
    };
    if let Some(tenant_id) = record.event.tenant_id() {
        // Same assignment rule as the PostgreSQL adapter: the tenant sequence is the
        // successor of the tenant stream's present maximum, inside the same lock/transaction
        // as the journal append itself.
        let stream = state
            .tenant_journal
            .entry(tenant_id.to_owned())
            .or_default();
        let tenant_sequence = stream.last_key_value().map_or(1, |(tail, _)| tail + 1);
        stream.insert(tenant_sequence, record.clone());
    }
    state.journal.push(record);
}

fn history_scope_matches(left: &crate::HistoryScope, right: &crate::HistoryScope) -> bool {
    match (left, right) {
        (
            crate::HistoryScope::Workload {
                client_id: left_client,
                application_id: left_application,
                tenant_id: left_tenant,
            },
            crate::HistoryScope::Workload {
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
            crate::HistoryScope::Tenant { tenant_id: left },
            crate::HistoryScope::Tenant { tenant_id: right },
        ) => left == right,
        (
            crate::HistoryScope::Workload {
                tenant_id: left, ..
            },
            crate::HistoryScope::Tenant { tenant_id: right },
        )
        | (
            crate::HistoryScope::Tenant { tenant_id: left },
            crate::HistoryScope::Workload {
                tenant_id: right, ..
            },
        ) => left == right,
    }
}

fn append_business_history_rows(
    state: &mut State,
    operator: &str,
    events: &[BusinessHistoryEvent],
    retention_before_unix_seconds: u64,
    service_revision: u64,
) -> Result<(), StoreError> {
    let previous_high_water = state.business_history_high_water.get(operator).copied();
    let rows = state
        .business_history
        .entry(operator.to_owned())
        .or_default();
    let mut known = rows
        .iter()
        .map(|event| event.event_id.clone())
        .collect::<std::collections::BTreeSet<_>>();
    let mut position =
        previous_high_water.unwrap_or_else(|| rows.last().map_or(0, |event| event.event_position));
    let mut pending = Vec::with_capacity(events.len());
    for source in events {
        if !known.insert(source.event_id.clone()) {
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
    rows.extend(pending);
    rows.retain(|event| event.recorded_at_unix_seconds >= retention_before_unix_seconds);
    state
        .business_history_high_water
        .insert(operator.to_owned(), position);
    Ok(())
}

fn validate_business_history_append(
    state: &State,
    operator: &str,
    events: &[BusinessHistoryEvent],
) -> Result<(), StoreError> {
    let rows = state.business_history.get(operator);
    let mut known = rows
        .into_iter()
        .flat_map(|events| events.iter().map(|event| event.event_id.as_str()))
        .collect::<std::collections::BTreeSet<_>>();
    let last_position = state
        .business_history_high_water
        .get(operator)
        .copied()
        .or_else(|| {
            rows.and_then(|events| events.last())
                .map(|event| event.event_position)
        })
        .unwrap_or(0);
    last_position
        .checked_add(events.len() as u64)
        .ok_or_else(|| StoreError::Backend {
            reason: "business history position numbering is exhausted".to_owned(),
        })?;
    for event in events {
        if !known.insert(event.event_id.as_str()) {
            return Err(StoreError::IdempotencyConflict {
                key: event.event_id.clone(),
            });
        }
    }
    Ok(())
}

fn purge_expired_auxiliary_rows(state: &mut State, now_unix_seconds: u64) {
    let mut archives = state
        .registration_archives
        .iter()
        .filter(|(_, archive)| archive.retention_deadline_unix_seconds < now_unix_seconds)
        .map(|(key, archive)| (key.clone(), archive.retention_deadline_unix_seconds))
        .collect::<Vec<_>>();
    archives.sort_by_key(|(_, deadline)| *deadline);
    for (key, _) in archives
        .into_iter()
        .take(crate::MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT)
    {
        state.registration_archives.remove(&key);
    }

    let mut challenges = state
        .status_challenges
        .iter()
        .filter(|(_, challenge)| challenge.expires_at_unix_seconds < now_unix_seconds)
        .map(|(key, challenge)| (key.clone(), challenge.expires_at_unix_seconds))
        .collect::<Vec<_>>();
    challenges.sort_by_key(|(_, expires_at)| *expires_at);
    for (key, _) in challenges
        .into_iter()
        .take(crate::MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT)
    {
        state.status_challenges.remove(&key);
    }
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

impl EngineArtifactStore for InMemoryStore {
    async fn put_roster(&self, roster: &FirstPartyControlRoster) -> Result<(), StoreError> {
        let digest = content_sha256(roster)?;
        let recorded_at = self.now_unix_seconds()?;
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

    async fn put_snapshot(&self, snapshot: &ObservationSnapshot) -> Result<(), StoreError> {
        snapshot
            .validate_structure()
            .map_err(|error| StoreError::RecordRefused {
                reason: error.to_string(),
            })?;
        let digest = content_sha256(snapshot)?;
        let recorded_at = self.now_unix_seconds()?;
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
        let recorded_at = self.now_unix_seconds()?;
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
        let recorded_at = self.now_unix_seconds()?;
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
}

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
        for record in records {
            check_contribution_record(record)?;
        }
        for event in &history.events {
            check_business_history_event(event)?;
        }
        if let Some(archive) = &history.registration_archive {
            check_registration_archive(archive)?;
        }
        let operator = operator.to_string();
        let snapshot = snapshot.clone();
        let operation = operation.clone();
        let registration_archive = history.registration_archive.clone();
        let recorded_at = self.now_unix_seconds()?;
        let digest = bytes_sha256(&snapshot.snapshot_bytes);
        self.with_state(|base| {
            // Work on a complete candidate and publish it only after every fallible check and
            // append succeeds. The reference adapter must model the PostgreSQL transaction: a
            // late corrupt-row, archive, or history error cannot leave operation/snapshot/ledger
            // maps partially advanced.
            let mut state = base.clone();
            let operation_storage_key = (operator.clone(), operation.key.clone());
            if !history.events.is_empty() {
                validate_business_history_append(&state, &operator, &history.events)?;
            }
            if let Some(archive) = &registration_archive {
                match (
                    &archive.decision,
                    state
                        .registration_archives
                        .get(&(operator.clone(), archive.request_id.clone())),
                ) {
                    (None, Some(_)) => {
                        return Err(StoreError::IdempotencyConflict {
                            key: archive.request_id.clone(),
                        });
                    }
                    (Some(_), None) => {
                        return Err(StoreError::RecordRefused {
                            reason: "registration archive is missing its filing".to_owned(),
                        });
                    }
                    (Some(decision), Some(existing))
                        if existing
                            .decision
                            .as_ref()
                            .is_some_and(|current| current.status == decision.status) => {}
                    (Some(_), Some(existing)) if existing.decision.is_some() => {
                        return Err(StoreError::IdempotencyConflict {
                            key: archive.request_id.clone(),
                        });
                    }
                    _ => {}
                }
            }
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
            // Auxiliary browser state has independent retention.  Cleanup is bounded and sits
            // after every validation/preflight branch, so a refused commit cannot erase rows.
            purge_expired_auxiliary_rows(&mut state, recorded_at);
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
            if let Some(archive) = &registration_archive {
                if archive.decision.is_some() {
                    let existing = state
                        .registration_archives
                        .get_mut(&(operator.clone(), archive.request_id.clone()))
                        .ok_or_else(|| StoreError::RecordRefused {
                            reason: "registration archive is missing its filing".to_owned(),
                        })?;
                    // A convergent re-decision records a fresh operation/history event while
                    // preserving the first durable ruling and its original provenance.
                    if existing.decision.is_none() {
                        // Postgres replaces the complete pending archive row on its first
                        // decision. Keep the reference adapter byte-for-byte equivalent: the
                        // decision deadline is supplied by the service at decision time, and
                        // silently retaining the filing deadline would make status retention
                        // depend on which adapter is selected.
                        *existing = archive.clone();
                    }
                } else {
                    state.registration_archives.insert(
                        (operator.clone(), archive.request_id.clone()),
                        archive.clone(),
                    );
                }
            }
            if !history.events.is_empty() {
                append_business_history_rows(
                    &mut state,
                    &operator,
                    &history.events,
                    history.retention_before_unix_seconds,
                    next.0,
                )?;
            }
            append(
                &mut state,
                recorded_at,
                StoreEvent::ServiceSnapshotReplaced {
                    operator_principal: operator,
                    service_snapshot_sha256: digest,
                },
            );
            *base = state;
            Ok(AtomicServiceOperationOutcome::Committed { revision: next })
        })?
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
                .take(crate::MAX_BUSINESS_HISTORY_SCAN_WINDOW)
                .collect::<Vec<_>>();
            let last_examined = (scan_window.len() == crate::MAX_BUSINESS_HISTORY_SCAN_WINDOW)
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
        if limit == 0 || limit > crate::MAX_OPERATION_HISTORY_BACKFILL_PAGE {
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
        if event_id.is_empty() || event_id.len() > crate::MAX_STORE_KEY_BYTES {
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
                .take(crate::MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT)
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
        if challenge_id.is_empty() || challenge_id.len() > crate::MAX_STORE_KEY_BYTES {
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
        if challenge_id.is_empty() || challenge_id.len() > crate::MAX_STORE_KEY_BYTES {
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

impl ContributionLedgerStore for InMemoryStore {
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

    async fn contribution_scope_claims(
        &self,
        operator: &OperatorPrincipal,
        scope_key: &str,
        limit: u16,
    ) -> Result<Vec<StoredContributionRecord>, StoreError> {
        check_contribution_record_key(scope_key)?;
        if limit == 0 {
            return Err(StoreError::Backend {
                reason: "contribution scope read limit must be positive".to_owned(),
            });
        }
        self.with_state(|state| {
            let mut latest = BTreeMap::new();
            if let Some(rows) = state.contribution_records.get(operator.as_str()) {
                for row in rows.iter().filter(|row| {
                    row.kind == ContributionRecordKind::Claim && row.scope_key == scope_key
                }) {
                    latest.insert(row.record_key.as_str(), row);
                }
            }
            let mut newest: Vec<&StoredContributionRecord> = latest.into_values().collect();
            newest.sort_by_key(|row| {
                (
                    std::cmp::Reverse(
                        row.projection
                            .as_ref()
                            .map_or(0, |fields| fields.activity_at),
                    ),
                    std::cmp::Reverse(row.sequence),
                )
            });
            newest
                .into_iter()
                .take(usize::from(limit) + 1)
                .map(|row| {
                    check_stored_contribution_record(row)?;
                    Ok(row.clone())
                })
                .collect()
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
                    row.kind == ContributionRecordKind::Claim
                        && query.scope_keys.iter().any(|scope| scope == &row.scope_key)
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
}

impl EvidenceV2Store for InMemoryStore {
    async fn put_evidence_record(
        &self,
        envelope: &EvidenceRecordEnvelope,
    ) -> Result<EvidencePutOutcome, StoreError> {
        check_evidence_record_envelope(envelope)?;
        let digest = bytes_sha256(&envelope.record_bytes);
        let recorded_at = self.now_unix_seconds()?;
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
            let identity = (
                envelope.delivery.tenant_id.clone(),
                envelope.record_kind.clone(),
                envelope.record_id.clone(),
            );
            if let Some(existing) = state.evidence_records.get(&identity) {
                return match &existing.payload {
                    EvidencePayload::Available { .. } if existing.record_sha256 == digest => {
                        Err(StoreError::RecordRefused {
                            reason: format!(
                                "evidence record {}/{}/{} is already admitted under a different \
                                 delivery identity",
                                identity.0, identity.1, identity.2
                            ),
                        })
                    }
                    EvidencePayload::Available { .. } => Err(StoreError::ImmutableConflict {
                        key: format!(
                            "evidence record {}/{}/{}",
                            identity.0, identity.1, identity.2
                        ),
                    }),
                    EvidencePayload::Erased { .. } => Err(StoreError::RecordRefused {
                        reason: format!(
                            "erased evidence record {}/{}/{} cannot be re-admitted",
                            identity.0, identity.1, identity.2
                        ),
                    }),
                };
            }
            state.evidence_records.insert(
                identity.clone(),
                StoredEvidenceRecord {
                    tenant_id: identity.0.clone(),
                    record_kind: identity.1.clone(),
                    record_id: identity.2.clone(),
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
                    tenant_id: identity.0,
                    record_kind: identity.1,
                    record_id: identity.2,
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
        tenant_id: &str,
        record_kind: &str,
        record_id: &str,
    ) -> Result<Option<StoredEvidenceRecord>, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        crate::check_key(record_kind, "evidence record kind")?;
        crate::check_key(record_id, "evidence record id")?;
        let identity = (
            tenant_id.to_owned(),
            record_kind.to_owned(),
            record_id.to_owned(),
        );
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

    async fn list_evidence_records(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceRecord>, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            // The list path verifies every row's digest exactly like the get path and the
            // PostgreSQL adapter: a rebuild cross-check over an unverified list would trust
            // corrupted bytes the single-row read refuses.
            let mut rows = Vec::with_capacity(state.evidence_records.len());
            for stored in state.evidence_records.values() {
                if stored.tenant_id != tenant_id {
                    continue;
                }
                verify_evidence_record_digests(stored)?;
                rows.push(stored.clone());
            }
            Ok(rows)
        })?
    }

    async fn list_evidence_record_coordinates(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceRecordCoordinate>, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            let mut rows = Vec::with_capacity(state.evidence_records.len());
            for stored in state.evidence_records.values() {
                if stored.tenant_id != tenant_id {
                    continue;
                }
                verify_evidence_record_digests(stored)?;
                rows.push(StoredEvidenceRecordCoordinate::from(stored));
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
        let recorded_at = self.now_unix_seconds()?;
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
            // The partition is part of the target identity: a transition can only ever
            // resolve a record inside its own tenant partition, so a foreign-tenant
            // target id simply resolves to "not stored" here.
            let target = (
                envelope.delivery.tenant_id.clone(),
                envelope.target_kind.clone(),
                envelope.target_id.clone(),
            );
            let Some(found) = state
                .evidence_records
                .get(&target)
                .map(|record| record.lifecycle_revision)
            else {
                return Err(StoreError::RecordRefused {
                    reason: format!(
                        "evidence transition targets record {}/{}/{} which is not stored",
                        target.0, target.1, target.2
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
                        "evidence lifecycle revision numbering is exhausted for {}/{}/{}",
                        target.0, target.1, target.2
                    ),
                });
            }
            let transition_key = (
                envelope.delivery.tenant_id.clone(),
                envelope.transition_id.clone(),
            );
            if let Some(existing) = state.evidence_transitions.get(&transition_key) {
                return if existing.transition_sha256 == digest {
                    Err(StoreError::RecordRefused {
                        reason: format!(
                            "evidence transition {}/{} is already admitted under a different \
                             delivery identity",
                            transition_key.0, transition_key.1
                        ),
                    })
                } else {
                    Err(StoreError::ImmutableConflict {
                        key: format!(
                            "evidence transition {}/{}",
                            transition_key.0, transition_key.1
                        ),
                    })
                };
            }
            state.evidence_transitions.insert(
                transition_key,
                StoredEvidenceTransition {
                    tenant_id: envelope.delivery.tenant_id.clone(),
                    transition_id: envelope.transition_id.clone(),
                    target_kind: target.1.clone(),
                    target_id: target.2.clone(),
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
                        "locked evidence record {}/{}/{} disappeared during transition",
                        target.0, target.1, target.2
                    ),
                })?
                .lifecycle_revision = found + 1;
            append(
                state,
                recorded_at,
                StoreEvent::EvidenceTransitionStored {
                    tenant_id: target.0,
                    transition_id: envelope.transition_id,
                    target_kind: target.1,
                    target_id: target.2,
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
        tenant_id: &str,
        transition_id: &str,
    ) -> Result<Option<StoredEvidenceTransition>, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        crate::check_key(transition_id, "evidence transition id")?;
        let key = (tenant_id.to_owned(), transition_id.to_owned());
        self.with_state(|state| match state.evidence_transitions.get(&key) {
            Some(stored) => {
                verify_evidence_transition_digests(stored)?;
                Ok(Some(stored.clone()))
            }
            None => Ok(None),
        })?
    }

    async fn list_evidence_transitions(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceTransition>, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            // The list path verifies every row's digest exactly like the get path and the
            // PostgreSQL adapter.
            let mut rows = Vec::with_capacity(state.evidence_transitions.len());
            for stored in state.evidence_transitions.values() {
                if stored.tenant_id != tenant_id {
                    continue;
                }
                verify_evidence_transition_digests(stored)?;
                rows.push(stored.clone());
            }
            Ok(rows)
        })?
    }

    async fn list_evidence_transition_coordinates(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceTransitionCoordinate>, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            let mut rows = Vec::with_capacity(state.evidence_transitions.len());
            for stored in state.evidence_transitions.values() {
                if stored.tenant_id != tenant_id {
                    continue;
                }
                verify_evidence_transition_digests(stored)?;
                rows.push(StoredEvidenceTransitionCoordinate::from(stored));
            }
            Ok(rows)
        })?
    }

    async fn erase_evidence_record(
        &self,
        request: &EvidenceErasureRequest,
    ) -> Result<(), StoreError> {
        check_evidence_erasure_request(request)?;
        let recorded_at = self.now_unix_seconds()?;
        let request = request.clone();
        self.with_state(|state| {
            // Partition keys resolve the transition and the record inside
            // `request.tenant_id`'s partition only: a foreign-tenant transition id or
            // record identity simply does not exist here.
            let transition_key = (
                request.tenant_id.clone(),
                request.erasure_transition_id.clone(),
            );
            let transition = state
                .evidence_transitions
                .get(&transition_key)
                .ok_or_else(|| StoreError::RecordRefused {
                    reason: format!(
                        "erasure transition {}/{} is not stored",
                        transition_key.0, transition_key.1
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
            let identity = (
                request.tenant_id.clone(),
                request.record_kind.clone(),
                request.record_id.clone(),
            );
            let record = state.evidence_records.get_mut(&identity).ok_or_else(|| {
                StoreError::RecordRefused {
                    reason: format!(
                        "evidence record {}/{}/{} is not stored",
                        identity.0, identity.1, identity.2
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
                    key: format!(
                        "evidence record {}/{}/{}",
                        identity.0, identity.1, identity.2
                    ),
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
                            tenant_id: identity.0,
                            record_kind: identity.1,
                            record_id: identity.2,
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

    async fn list_evidence_deliveries(
        &self,
        tenant_id: &str,
    ) -> Result<BTreeMap<EvidenceDeliveryKey, String>, StoreError> {
        check_store_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            let mut deliveries = BTreeMap::new();
            for (key, bound) in &state.evidence_deliveries {
                if key.tenant_id != tenant_id {
                    continue;
                }
                check_evidence_delivery_key(key).map_err(|error| StoreError::Backend {
                    reason: format!("stored evidence delivery key is corrupt: {error}"),
                })?;
                check_sha256(bound, "evidence delivery bound digest").map_err(|error| {
                    StoreError::Backend {
                        reason: format!("stored evidence delivery digest is corrupt: {error}"),
                    }
                })?;
                deliveries.insert(key.clone(), bound.clone());
            }
            Ok(deliveries)
        })?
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
        let recorded_at = self.now_unix_seconds()?;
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

    async fn tenant_journal(
        &self,
        tenant_id: &str,
        after_tenant_sequence: u64,
        limit: usize,
    ) -> Result<Vec<TenantJournalRecord>, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            Ok(state
                .tenant_journal
                .get(tenant_id)
                .into_iter()
                .flat_map(|stream| stream.iter())
                .filter(|(tenant_sequence, _)| **tenant_sequence > after_tenant_sequence)
                .take(limit.min(MAX_JOURNAL_PAGE))
                .map(|(tenant_sequence, record)| TenantJournalRecord {
                    tenant_sequence: *tenant_sequence,
                    record: record.clone(),
                })
                .collect())
        })?
    }

    async fn tenant_journal_high_water(&self, tenant_id: &str) -> Result<u64, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            let Some(stream) = state.tenant_journal.get(tenant_id) else {
                return Ok(0);
            };
            let rows = stream.len() as u64;
            // Key order plus the successor-assignment rule makes `last == rows`
            // equivalent to gapless from 1, matching the PostgreSQL count-equals-max
            // probe without loading a single event.
            let high_water = stream.last_key_value().map_or(0, |(tail, _)| *tail);
            if rows == high_water {
                Ok(high_water)
            } else {
                Err(StoreError::JournalNotGapless { rows, high_water })
            }
        })?
    }

    async fn tenant_journal_head(&self, tenant_id: &str) -> Result<u64, StoreError> {
        crate::check_key(tenant_id, "evidence tenant id")?;
        self.with_state(|state| {
            Ok(state
                .tenant_journal
                .get(tenant_id)
                .and_then(|stream| stream.last_key_value())
                .map_or(0, |(tail, _)| *tail))
        })?
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use crate::{
        BusinessEventKind, BusinessEventSummary, ContributionRecordWrite, HistoryScope,
        HistoryTarget, RegistrationArchiveDecision,
    };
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
            scope_keys: vec![scope.to_owned()],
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
    async fn contribution_scope_claims_obey_shared_store_contract() {
        crate::conformance::check_contribution_scope_claims_conformance(&InMemoryStore::new())
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn contribution_projection_obeys_shared_store_contract() {
        crate::conformance::check_contribution_projection_store_conformance(&InMemoryStore::new())
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn contribution_projection_pages_are_bounded_by_stored_bytes() {
        crate::conformance::check_contribution_projection_byte_budget_conformance(
            &InMemoryStore::new(),
        )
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
            |query| query.scope_keys.clear(),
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

    fn history_event(
        event_id: &str,
        scope: HistoryScope,
        recorded_at_unix_seconds: u64,
        idempotency_key: &str,
    ) -> BusinessHistoryEvent {
        BusinessHistoryEvent {
            event_id: event_id.to_owned(),
            schema_version: 1,
            scope,
            actor_client_id: "client-actor".to_owned(),
            kind: BusinessEventKind::ClaimSubmitted,
            target: HistoryTarget {
                resource_type: "claim".to_owned(),
                resource_id: event_id.to_owned(),
                secondary_id: None,
            },
            operation_id: Some(format!("operation-{event_id}")),
            recorded_at_unix_seconds,
            result_state: "committed".to_owned(),
            summary: BusinessEventSummary {
                label: Some("claim submitted".to_owned()),
                state: Some("committed".to_owned()),
                idempotency_key: Some(idempotency_key.to_owned()),
                ..BusinessEventSummary::default()
            },
            provenance: "atomic-operation".to_owned(),
            coverage_revision: 0,
            service_revision: 0,
            event_position: 0,
        }
    }

    #[tokio::test]
    async fn business_history_scopes_tenant_rows_and_uses_last_returned_cursor() {
        let store = InMemoryStore::new();
        let principal = operator("operator-history");
        let workload = HistoryScope::Workload {
            client_id: "client-history".to_owned(),
            application_id: "application-history".to_owned(),
            tenant_id: "tenant-history".to_owned(),
        };
        let other = HistoryScope::Workload {
            client_id: "client-other".to_owned(),
            application_id: "application-other".to_owned(),
            tenant_id: "tenant-history".to_owned(),
        };
        store
            .append_business_history(
                &principal,
                &[
                    history_event("event-history-1", workload.clone(), 100, "idem-1"),
                    history_event("event-history-2", other, 101, "idem-2"),
                ],
                0,
            )
            .await
            .unwrap();

        let first = store
            .business_history(
                &principal,
                &BusinessHistoryQuery {
                    scope: HistoryScope::Tenant {
                        tenant_id: "tenant-history".to_owned(),
                    },
                    cursor_position: None,
                    upper_revision: None,
                    limit: 1,
                    kind: None,
                    state: None,
                    from_unix_seconds: None,
                    to_unix_seconds: None,
                    identifier: None,
                    retention_before_unix_seconds: 0,
                },
            )
            .await
            .unwrap();
        assert_eq!(first.events.len(), 1);
        assert_eq!(first.events[0].event_id, "event-history-1");
        assert_eq!(
            first.next_cursor_position,
            Some(first.events[0].event_position)
        );

        let second = store
            .business_history(
                &principal,
                &BusinessHistoryQuery {
                    scope: HistoryScope::Tenant {
                        tenant_id: "tenant-history".to_owned(),
                    },
                    cursor_position: first.next_cursor_position,
                    upper_revision: Some(first.upper_revision),
                    limit: 1,
                    kind: None,
                    state: None,
                    from_unix_seconds: None,
                    to_unix_seconds: None,
                    identifier: None,
                    retention_before_unix_seconds: 0,
                },
            )
            .await
            .unwrap();
        assert_eq!(second.events.len(), 1);
        assert_eq!(second.events[0].event_id, "event-history-2");
        assert_eq!(second.next_cursor_position, None);
    }

    #[tokio::test]
    async fn business_history_selective_filter_scans_a_bounded_window_per_page() {
        let store = InMemoryStore::new();
        let principal = operator("operator-history-window");
        let workload = HistoryScope::Workload {
            client_id: "client-window".to_owned(),
            application_id: "application-window".to_owned(),
            tenant_id: "tenant-window".to_owned(),
        };
        let window = crate::MAX_BUSINESS_HISTORY_SCAN_WINDOW;
        let mut events = (0..window)
            .map(|index| {
                history_event(
                    &format!("event-filler-{index}"),
                    workload.clone(),
                    100,
                    &format!("idem-filler-{index}"),
                )
            })
            .collect::<Vec<_>>();
        events.push(history_event(
            "event-needle",
            workload.clone(),
            100,
            "idem-needle",
        ));
        store
            .append_business_history(&principal, &events, 0)
            .await
            .unwrap();
        let query = BusinessHistoryQuery {
            scope: workload,
            cursor_position: None,
            upper_revision: None,
            limit: 50,
            kind: None,
            state: None,
            from_unix_seconds: None,
            to_unix_seconds: None,
            identifier: Some("needle".to_owned()),
            retention_before_unix_seconds: 0,
        };
        let first = store.business_history(&principal, &query).await.unwrap();
        assert!(first.events.is_empty());
        assert_eq!(first.next_cursor_position, Some(window as u64));
        let second = store
            .business_history(
                &principal,
                &BusinessHistoryQuery {
                    cursor_position: first.next_cursor_position,
                    upper_revision: Some(first.upper_revision),
                    ..query.clone()
                },
            )
            .await
            .unwrap();
        assert_eq!(second.events.len(), 1);
        assert_eq!(second.events[0].event_id, "event-needle");
        assert_eq!(second.next_cursor_position, None);

        let unfiltered = store
            .business_history(
                &principal,
                &BusinessHistoryQuery {
                    identifier: None,
                    limit: crate::MAX_BUSINESS_HISTORY_PAGE,
                    ..query
                },
            )
            .await
            .unwrap();
        assert_eq!(
            unfiltered.events.len(),
            crate::MAX_BUSINESS_HISTORY_PAGE as usize
        );
        assert_eq!(
            unfiltered.next_cursor_position,
            Some(u64::from(crate::MAX_BUSINESS_HISTORY_PAGE))
        );
    }

    #[tokio::test]
    async fn business_history_list_and_detail_apply_retention_cutoff() {
        let store = InMemoryStore::new();
        let principal = operator("operator-history-retention");
        let scope = HistoryScope::Tenant {
            tenant_id: "tenant-history-retention".to_owned(),
        };
        let old = history_event("event-history-old", scope.clone(), 100, "idem-old");
        let current = history_event("event-history-current", scope.clone(), 200, "idem-current");
        store
            .put_service_snapshot(&principal, &sealed(b"retention-state-1"), None)
            .await
            .unwrap();
        store
            .put_service_snapshot(
                &principal,
                &sealed(b"retention-state-2"),
                Some(SnapshotRevision(1)),
            )
            .await
            .unwrap();
        store
            .append_business_history(&principal, &[old.clone(), current.clone()], 0)
            .await
            .unwrap();
        store
            .put_service_snapshot(
                &principal,
                &sealed(b"retention-state-3"),
                Some(SnapshotRevision(2)),
            )
            .await
            .unwrap();
        let page = store
            .business_history(
                &principal,
                &BusinessHistoryQuery {
                    scope: scope.clone(),
                    cursor_position: None,
                    upper_revision: None,
                    limit: 50,
                    kind: None,
                    state: None,
                    from_unix_seconds: None,
                    to_unix_seconds: None,
                    identifier: None,
                    retention_before_unix_seconds: 150,
                },
            )
            .await
            .unwrap();
        assert_eq!(page.retention_before_unix_seconds, 150);
        assert_eq!(page.upper_revision, 3);
        assert_eq!(page.events.len(), 1);
        assert_eq!(page.events[0].event_id, current.event_id);
        assert_eq!(
            page.events[0].recorded_at_unix_seconds,
            current.recorded_at_unix_seconds
        );
        assert_eq!(page.events[0].event_position, 2);
        assert!(
            store
                .business_history_detail(&principal, &scope, &old.event_id, 150)
                .await
                .unwrap()
                .is_none()
        );
        let detail = match store
            .business_history_detail(&principal, &scope, &current.event_id, 150)
            .await
            .unwrap()
        {
            Some(detail) => detail,
            None => panic!("retained event detail is missing"),
        };
        assert_eq!(detail.event_id, current.event_id);
        assert_eq!(
            detail.recorded_at_unix_seconds,
            current.recorded_at_unix_seconds
        );
        assert_eq!(detail.event_position, 2);
    }

    #[tokio::test]
    async fn business_history_append_preserves_explicit_coverage_revision() {
        let store = InMemoryStore::new();
        let principal = operator("operator-history-coverage");
        let scope = HistoryScope::Tenant {
            tenant_id: "tenant-history-coverage".to_owned(),
        };
        let mut event = history_event(
            "event-history-coverage",
            scope.clone(),
            200,
            "idem-coverage",
        );
        event.coverage_revision = 77;
        store
            .append_business_history(&principal, std::slice::from_ref(&event), 0)
            .await
            .unwrap();
        let stored = match store
            .business_history_detail(&principal, &scope, &event.event_id, 0)
            .await
            .unwrap()
        {
            Some(stored) => stored,
            None => panic!("history row is missing"),
        };
        assert_eq!(stored.coverage_revision, 77);
    }

    #[test]
    fn provenance_validators_reject_retired_backfill_rows() {
        let scope = HistoryScope::Tenant {
            tenant_id: "tenant-provenance".to_owned(),
        };
        let mut event = history_event("event-provenance", scope, 200, "idem-provenance");
        crate::check_business_history_event(&event).unwrap();
        event.provenance = "sealed-state-backfill".to_owned();
        assert!(matches!(
            crate::check_business_history_event(&event),
            Err(StoreError::RecordRefused { .. })
        ));

        let mut archive = RegistrationArchiveRecord {
            operator_principal: "operator-provenance".to_owned(),
            scope_tenant_id: Some("tenant-provenance".to_owned()),
            request_id: "request-provenance".to_owned(),
            application_id: "application-provenance".to_owned(),
            key_id: "key-provenance".to_owned(),
            verifying_key: [7_u8; 32],
            contact: "applicant@example.test".to_owned(),
            subjects: vec!["subject-provenance".to_owned()],
            filed_at_unix_seconds: 200,
            pending_expires_at_unix_seconds: 400,
            retention_deadline_unix_seconds: 1_200,
            provenance: "atomic-operation".to_owned(),
            coverage_revision: 0,
            decision: None,
        };
        crate::check_registration_archive(&archive).unwrap();
        archive.provenance = "sealed-state-backfill".to_owned();
        assert!(matches!(
            crate::check_registration_archive(&archive),
            Err(StoreError::RecordRefused { .. })
        ));
    }

    #[tokio::test]
    async fn operation_history_backfill_pages_in_stable_order() {
        let store = InMemoryStore::new();
        let principal = operator("operator-history-backfill");
        store
            .put_service_snapshot(&principal, &sealed(b"backfill-state-1"), None)
            .await
            .unwrap();
        let make_operation = |suffix: &str, created_at_unix_seconds: u64| OperationRecord {
            key: OperationKey {
                client_id: "client-history".to_owned(),
                application_id: "application-history".to_owned(),
                tenant_id: "tenant-history-backfill".to_owned(),
                api_major: "v1".to_owned(),
                operation_kind: "backfill-test".to_owned(),
                idempotency_key: format!("idem-{suffix}"),
            },
            operation_id: format!("operation-{suffix}"),
            semantic_fingerprint_sha256: format!("sha256:{}", "a".repeat(64)),
            created_at_unix_seconds,
            result_bytes: format!("result-{suffix}").into_bytes(),
        };
        let operations = [
            make_operation("a", 100),
            make_operation("b", 100),
            make_operation("c", 101),
        ];
        for (index, operation) in operations.iter().enumerate() {
            store
                .put_service_snapshot_and_operation(
                    &principal,
                    ServiceOperationWrite {
                        snapshot: &sealed(format!("backfill-state-{}", index + 2).as_bytes()),
                        expected: SnapshotRevision(index as u64 + 1),
                        operation,
                        prune_before_unix_seconds: 0,
                        records: &[],
                        expected_record_count: 0,
                    },
                )
                .await
                .unwrap();
        }
        let first = store
            .list_operations_for_history_backfill(&principal, None, None, 2)
            .await
            .unwrap();
        assert_eq!(
            first
                .iter()
                .map(|operation| operation.operation_id.as_str())
                .collect::<Vec<_>>(),
            ["operation-a", "operation-b"]
        );
        let second = store
            .list_operations_for_history_backfill(
                &principal,
                Some(first[1].created_at_unix_seconds),
                Some(&first[1].operation_id),
                2,
            )
            .await
            .unwrap();
        assert_eq!(
            second
                .iter()
                .map(|operation| operation.operation_id.as_str())
                .collect::<Vec<_>>(),
            ["operation-c"]
        );
        assert!(matches!(
            store
                .list_operations_for_history_backfill(
                    &principal,
                    None,
                    None,
                    crate::MAX_OPERATION_HISTORY_BACKFILL_PAGE + 1,
                )
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
        assert!(matches!(
            store
                .list_operations_for_history_backfill(&principal, Some(100), None, 2)
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
    }

    #[tokio::test]
    async fn business_history_duplicate_preflight_does_not_partially_append() {
        let store = InMemoryStore::new();
        let principal = operator("operator-history-atomic");
        let scope = HistoryScope::Tenant {
            tenant_id: "tenant-history-atomic".to_owned(),
        };
        let first = history_event("event-history-atomic-1", scope.clone(), 100, "idem-1");
        store
            .append_business_history(&principal, std::slice::from_ref(&first), 0)
            .await
            .unwrap();
        let second = history_event("event-history-atomic-2", scope.clone(), 101, "idem-2");
        assert!(matches!(
            store
                .append_business_history(&principal, &[second.clone(), first.clone()], 0)
                .await,
            Err(StoreError::IdempotencyConflict { .. })
        ));
        let page = store
            .business_history(
                &principal,
                &BusinessHistoryQuery {
                    scope,
                    cursor_position: None,
                    upper_revision: None,
                    limit: 200,
                    kind: None,
                    state: None,
                    from_unix_seconds: None,
                    to_unix_seconds: None,
                    identifier: None,
                    retention_before_unix_seconds: 0,
                },
            )
            .await
            .unwrap();
        assert_eq!(
            page.events
                .iter()
                .map(|event| event.event_id.as_str())
                .collect::<Vec<_>>(),
            ["event-history-atomic-1"]
        );
    }

    #[tokio::test]
    async fn atomic_history_preflight_keeps_snapshot_operation_and_rows_unchanged() {
        let store = InMemoryStore::new();
        let principal = operator("operator-history-publish");
        store
            .put_service_snapshot(&principal, &sealed(b"history-state-1"), None)
            .await
            .unwrap();
        let key = OperationKey {
            client_id: "client-history".to_owned(),
            application_id: "application-history".to_owned(),
            tenant_id: "tenant-history".to_owned(),
            api_major: "v1".to_owned(),
            operation_kind: "history-test".to_owned(),
            idempotency_key: "history-op-1".to_owned(),
        };
        let operation = OperationRecord {
            key: key.clone(),
            operation_id: "operation-history-1".to_owned(),
            semantic_fingerprint_sha256: format!("sha256:{}", "a".repeat(64)),
            created_at_unix_seconds: 100,
            result_bytes: b"result-1".to_vec(),
        };
        let scope = HistoryScope::Workload {
            client_id: "client-history".to_owned(),
            application_id: "application-history".to_owned(),
            tenant_id: "tenant-history".to_owned(),
        };
        let event = history_event(
            "event-history-publish-1",
            scope.clone(),
            100,
            "history-op-1",
        );
        let history = BusinessHistoryWrite {
            events: vec![event.clone()],
            retention_before_unix_seconds: 0,
            registration_archive: None,
        };
        store
            .put_service_snapshot_and_operation_with_history(
                &principal,
                ServiceOperationWrite {
                    snapshot: &sealed(b"history-state-2"),
                    expected: SnapshotRevision(1),
                    operation: &operation,
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
                &history,
            )
            .await
            .unwrap();

        let second_operation = OperationRecord {
            key: OperationKey {
                idempotency_key: "history-op-2".to_owned(),
                ..key
            },
            operation_id: "operation-history-2".to_owned(),
            semantic_fingerprint_sha256: format!("sha256:{}", "b".repeat(64)),
            created_at_unix_seconds: 101,
            result_bytes: b"result-2".to_vec(),
        };
        let second_event = history_event("event-history-publish-2", scope, 101, "history-op-2");
        let invalid_history = BusinessHistoryWrite {
            // The new row comes first specifically to prove that a later duplicate cannot leave
            // it committed after preflight fails.
            events: vec![second_event, event],
            retention_before_unix_seconds: 0,
            registration_archive: None,
        };
        assert!(matches!(
            store
                .put_service_snapshot_and_operation_with_history(
                    &principal,
                    ServiceOperationWrite {
                        snapshot: &sealed(b"history-state-3"),
                        expected: SnapshotRevision(2),
                        operation: &second_operation,
                        prune_before_unix_seconds: 0,
                        records: &[],
                        expected_record_count: 0,
                    },
                    &invalid_history,
                )
                .await,
            Err(StoreError::IdempotencyConflict { .. })
        ));
        assert_eq!(
            store
                .get_service_snapshot(&principal)
                .await
                .unwrap()
                .unwrap()
                .revision,
            SnapshotRevision(2)
        );
        assert!(
            store
                .get_operation(&principal, &second_operation.key)
                .await
                .unwrap()
                .is_none()
        );
        let page = store
            .business_history(
                &principal,
                &BusinessHistoryQuery {
                    scope: HistoryScope::Tenant {
                        tenant_id: "tenant-history".to_owned(),
                    },
                    cursor_position: None,
                    upper_revision: None,
                    limit: 200,
                    kind: None,
                    state: None,
                    from_unix_seconds: None,
                    to_unix_seconds: None,
                    identifier: None,
                    retention_before_unix_seconds: 0,
                },
            )
            .await
            .unwrap();
        assert_eq!(page.events.len(), 1);
        assert_eq!(page.events[0].event_id, "event-history-publish-1");
    }

    #[tokio::test]
    async fn atomic_late_failure_rolls_back_expired_operation_release() {
        let store = InMemoryStore::new();
        let principal = operator("operator-history-late-rollback");
        store
            .put_service_snapshot(&principal, &sealed(b"history-state-1"), None)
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
        store
            .put_service_snapshot_and_operation(
                &principal,
                ServiceOperationWrite {
                    snapshot: &sealed(b"history-state-2"),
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
            store
                .put_service_snapshot_and_operation(
                    &principal,
                    ServiceOperationWrite {
                        snapshot: &sealed(b"history-state-3"),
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

    #[tokio::test]
    async fn registration_archive_decision_copies_deadline_and_metadata() {
        let store = InMemoryStore::new();
        let principal = operator("operator-history-archive");
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        store
            .put_service_snapshot(&principal, &sealed(b"archive-state-1"), None)
            .await
            .unwrap();
        let make_operation =
            |idempotency_key: &str, operation_id: &str, created_at_unix_seconds: u64| {
                OperationRecord {
                    key: OperationKey {
                        client_id: "client-history-manager".to_owned(),
                        application_id: "application-history-manager".to_owned(),
                        tenant_id: "tenant-history-archive".to_owned(),
                        api_major: "v1".to_owned(),
                        operation_kind: "registration-request".to_owned(),
                        idempotency_key: idempotency_key.to_owned(),
                    },
                    operation_id: operation_id.to_owned(),
                    semantic_fingerprint_sha256: format!("sha256:{}", "a".repeat(64)),
                    created_at_unix_seconds,
                    result_bytes: b"archive-result".to_vec(),
                }
            };
        let filing = RegistrationArchiveRecord {
            operator_principal: principal.to_string(),
            scope_tenant_id: Some("tenant-history-archive".to_owned()),
            request_id: "request-history-archive".to_owned(),
            application_id: "application-history-archive".to_owned(),
            key_id: "key-history-archive".to_owned(),
            verifying_key: [7_u8; 32],
            contact: "applicant@example.test".to_owned(),
            subjects: vec!["subject-history-archive".to_owned()],
            filed_at_unix_seconds: now,
            pending_expires_at_unix_seconds: now + 200,
            retention_deadline_unix_seconds: now + 1_000,
            provenance: "atomic-operation".to_owned(),
            coverage_revision: 2,
            decision: None,
        };
        store
            .put_service_snapshot_and_operation_with_history(
                &principal,
                ServiceOperationWrite {
                    snapshot: &sealed(b"archive-state-2"),
                    expected: SnapshotRevision(1),
                    operation: &make_operation("archive-file", "archive-file-operation", 100),
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
                &BusinessHistoryWrite {
                    events: Vec::new(),
                    retention_before_unix_seconds: 0,
                    registration_archive: Some(filing.clone()),
                },
            )
            .await
            .unwrap();
        let decided = RegistrationArchiveRecord {
            retention_deadline_unix_seconds: now + 2_000,
            provenance: "atomic-operation".to_owned(),
            coverage_revision: 3,
            decision: Some(RegistrationArchiveDecision {
                status: "approved".to_owned(),
                decided_by_client_id: "client-history-manager".to_owned(),
                decided_at_unix_seconds: now + 150,
                operation_id: "archive-approve-operation".to_owned(),
                reason: None,
                approved_client_id: Some("client-history-archive".to_owned()),
                approved_workload_id: Some("workload-history-archive".to_owned()),
                tenant_id: Some("tenant-history-archive".to_owned()),
            }),
            ..filing.clone()
        };
        store
            .put_service_snapshot_and_operation_with_history(
                &principal,
                ServiceOperationWrite {
                    snapshot: &sealed(b"archive-state-3"),
                    expected: SnapshotRevision(2),
                    operation: &make_operation(
                        "archive-approve",
                        "archive-approve-operation",
                        now + 150,
                    ),
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
                &BusinessHistoryWrite {
                    events: Vec::new(),
                    retention_before_unix_seconds: 0,
                    registration_archive: Some(decided.clone()),
                },
            )
            .await
            .unwrap();
        let archives = store
            .registration_archives(
                &principal,
                &filing.application_id,
                &filing.key_id,
                &filing.verifying_key,
            )
            .await
            .unwrap();
        assert_eq!(archives, vec![decided.clone()]);
        assert_eq!(
            store
                .get_registration_archive(&principal, &filing.request_id)
                .await
                .unwrap(),
            Some(decided.clone())
        );
        assert!(
            store
                .get_registration_archive(&principal, "request-missing")
                .await
                .unwrap()
                .is_none()
        );
        assert!(
            store
                .get_registration_archive(&operator("operator-other"), &filing.request_id)
                .await
                .unwrap()
                .is_none()
        );
        assert!(matches!(
            store.get_registration_archive(&principal, "").await,
            Err(StoreError::RecordRefused { .. })
        ));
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
                        .insert((principal.to_string(), filing.request_id.clone()), corrupt)
                })
                .unwrap();
            assert!(
                store
                    .get_registration_archive(&principal, &filing.request_id)
                    .await
                    .is_err(),
                "{field}"
            );
        }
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
                ServiceOperationWrite {
                    snapshot: &candidate,
                    expected: SnapshotRevision(1),
                    operation: &operation,
                    prune_before_unix_seconds: 0,
                    records: &records,
                    expected_record_count: 0,
                },
            ),
            store.put_service_snapshot_and_operation(
                &principal,
                ServiceOperationWrite {
                    snapshot: &candidate,
                    expected: SnapshotRevision(1),
                    operation: &operation,
                    prune_before_unix_seconds: 0,
                    records: &records,
                    expected_record_count: 0,
                },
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
                    ServiceOperationWrite {
                        snapshot: &service,
                        expected: SnapshotRevision(2),
                        operation: &stale,
                        prune_before_unix_seconds: 100,
                        records: &records,
                        expected_record_count: 0,
                    },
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
                    ServiceOperationWrite {
                        snapshot: &service,
                        expected: SnapshotRevision(1),
                        operation: &operation,
                        prune_before_unix_seconds: 100,
                        records: &records,
                        expected_record_count: 0,
                    },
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
                    ServiceOperationWrite {
                        snapshot: &candidate,
                        expected: SnapshotRevision(1),
                        operation: &conflict,
                        prune_before_unix_seconds: 0,
                        records: &[],
                        expected_record_count: 2,
                    },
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
                ServiceOperationWrite {
                    snapshot: &snapshot,
                    expected: SnapshotRevision(1),
                    operation: &operation,
                    prune_before_unix_seconds: 0,
                    records: &records,
                    expected_record_count: 0,
                },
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
                ServiceOperationWrite {
                    snapshot: &snapshot,
                    expected: SnapshotRevision(2),
                    operation: &operation,
                    prune_before_unix_seconds: 0,
                    records: &update,
                    expected_record_count: 4,
                },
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
                ServiceOperationWrite {
                    snapshot: &snapshot,
                    expected: SnapshotRevision(1),
                    operation: &operation,
                    prune_before_unix_seconds: 0,
                    records: &update,
                    expected_record_count: 0,
                },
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
                ServiceOperationWrite {
                    snapshot: &candidate,
                    expected: SnapshotRevision(1),
                    operation: &operation_a,
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
            )
            .await
            .unwrap();
        store
            .put_service_snapshot_and_operation(
                &operator_b,
                ServiceOperationWrite {
                    snapshot: &candidate,
                    expected: SnapshotRevision(1),
                    operation: &operation_b,
                    prune_before_unix_seconds: 1_000,
                    records: &[],
                    expected_record_count: 0,
                },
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
                    ServiceOperationWrite {
                        snapshot: &initial,
                        expected: SnapshotRevision(2),
                        operation: &duplicate,
                        prune_before_unix_seconds: 0,
                        records: &[],
                        expected_record_count: 0,
                    },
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
                ServiceOperationWrite {
                    snapshot: &SealedServiceSnapshot {
                        snapshot_bytes: b"candidate-2".to_vec(),
                    },
                    expected: SnapshotRevision(2),
                    operation: &newer,
                    prune_before_unix_seconds: 100,
                    records: &[],
                    expected_record_count: 0,
                },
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
                    ServiceOperationWrite {
                        snapshot: &candidate,
                        expected: revision,
                        operation: &operation_at(index, 100 + index as u64),
                        prune_before_unix_seconds: 0,
                        records: &[],
                        expected_record_count: 0,
                    },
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
                ServiceOperationWrite {
                    snapshot: &candidate,
                    expected: revision,
                    operation: &drain,
                    prune_before_unix_seconds: 5_000,
                    records: &[],
                    expected_record_count: 0,
                },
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
                ServiceOperationWrite {
                    snapshot: &candidate,
                    expected: revision,
                    operation: &rebound,
                    prune_before_unix_seconds: 5_000,
                    records: &[],
                    expected_record_count: 0,
                },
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
                ServiceOperationWrite {
                    snapshot: &candidate,
                    expected: revision,
                    operation: &last,
                    prune_before_unix_seconds: 5_000,
                    records: &[],
                    expected_record_count: 0,
                },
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
                ServiceOperationWrite {
                    snapshot: &snapshot,
                    expected: SnapshotRevision(1),
                    operation: &original,
                    prune_before_unix_seconds: 0,
                    records: &[],
                    expected_record_count: 0,
                },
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
                    ServiceOperationWrite {
                        snapshot: &snapshot,
                        expected: SnapshotRevision(2),
                        operation: &reused,
                        prune_before_unix_seconds: 5_000,
                        records: &[],
                        expected_record_count: 0,
                    },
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
                    ServiceOperationWrite {
                        snapshot: &snapshot,
                        expected: SnapshotRevision(1),
                        operation: &reused,
                        prune_before_unix_seconds: 20_000,
                        records: &[],
                        expected_record_count: 0,
                    },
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

    fn delivery_key_for(tenant: &str, key: &str) -> EvidenceDeliveryKey {
        EvidenceDeliveryKey {
            tenant_id: tenant.to_owned(),
            key_epoch: 1,
            idempotency_key: key.to_owned(),
        }
    }

    fn delivery_key(key: &str) -> EvidenceDeliveryKey {
        delivery_key_for("tenant-1", key)
    }

    fn evidence_envelope_in(
        tenant: &str,
        id: &str,
        key: &str,
        bytes: &[u8],
    ) -> EvidenceRecordEnvelope {
        EvidenceRecordEnvelope {
            record_kind: "typed-interaction-event".to_owned(),
            record_id: id.to_owned(),
            delivery: delivery_key_for(tenant, key),
            record_bytes: bytes.to_vec(),
        }
    }

    fn evidence_envelope(id: &str, key: &str, bytes: &[u8]) -> EvidenceRecordEnvelope {
        evidence_envelope_in("tenant-1", id, key, bytes)
    }

    fn transition_envelope_in(
        tenant: &str,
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
            delivery: delivery_key_for(tenant, key),
            expected_lifecycle_revision,
            transition_bytes: bytes.to_vec(),
        }
    }

    fn transition_envelope(
        id: &str,
        key: &str,
        target_id: &str,
        expected_lifecycle_revision: u64,
        bytes: &[u8],
    ) -> EvidenceTransitionEnvelope {
        transition_envelope_in(
            "tenant-1",
            id,
            key,
            target_id,
            expected_lifecycle_revision,
            bytes,
        )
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
        assert_eq!(
            store.list_evidence_records("tenant-1").await.unwrap().len(),
            1
        );
        assert_eq!(store.journal(0, 100).await.unwrap().len(), 1);

        let read = store
            .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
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
        assert!(
            store
                .list_evidence_records("tenant-1")
                .await
                .unwrap()
                .is_empty()
        );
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
            .get_evidence_transition("tenant-1", "transition-1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(read.transition_sha256, bytes_sha256(b"transition-bytes"));
        assert_eq!(read.target_id, "event-1");
        assert_eq!(
            store
                .list_evidence_transitions("tenant-1")
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(
            store
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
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
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-cas")
                .await
                .unwrap()
                .unwrap()
                .lifecycle_revision,
            1
        );
        assert_eq!(
            store
                .list_evidence_transitions("tenant-1")
                .await
                .unwrap()
                .len(),
            1
        );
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
        assert_eq!(
            store
                .list_evidence_transitions("tenant-1")
                .await
                .unwrap()
                .len(),
            1
        );
        assert_eq!(store.journal(0, 100).await.unwrap().len(), 2);

        store
            .set_evidence_lifecycle_revision_for_test(
                "tenant-1",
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
        assert_eq!(
            store
                .list_evidence_transitions("tenant-1")
                .await
                .unwrap()
                .len(),
            1
        );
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
            tenant_id: "tenant-1".to_owned(),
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
            tenant_id: "tenant-1".to_owned(),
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
            .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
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
        crate::conformance::check_artifact_binding_store_conformance(&InMemoryStore::new())
            .await
            .unwrap();
    }

    #[test]
    fn remediation_persist_06_validator_shape_table() {
        crate::conformance::check_continuity_signature_shape_cases().unwrap();
    }

    #[tokio::test]
    async fn remediation_persist_06_memory_adapter_shape_cas_and_conflict() {
        crate::conformance::check_continuity_signature_store_conformance(&InMemoryStore::new())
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

        // Payload-free coordinates are exactly the full listing without the bytes.
        let records = store.list_evidence_records("tenant-1").await.unwrap();
        assert_eq!(
            store
                .list_evidence_record_coordinates("tenant-1")
                .await
                .unwrap(),
            records
                .iter()
                .map(StoredEvidenceRecordCoordinate::from)
                .collect::<Vec<_>>()
        );
        let transitions = store.list_evidence_transitions("tenant-1").await.unwrap();
        assert_eq!(
            store
                .list_evidence_transition_coordinates("tenant-1")
                .await
                .unwrap(),
            transitions
                .iter()
                .map(StoredEvidenceTransitionCoordinate::from)
                .collect::<Vec<_>>()
        );

        // Corrupt the record's bytes behind the store's back, leaving its witness intact.
        {
            let mut state = store.state.lock().unwrap();
            let record = state
                .evidence_records
                .get_mut(&(
                    "tenant-1".to_owned(),
                    "typed-interaction-event".to_owned(),
                    "event-1".to_owned(),
                ))
                .unwrap();
            record.payload = EvidencePayload::Available {
                record_bytes: b"tampered-bytes".to_vec(),
            };
            let transition = state
                .evidence_transitions
                .get_mut(&("tenant-1".to_owned(), "transition-1".to_owned()))
                .unwrap();
            transition.transition_bytes = b"tampered-transition".to_vec();
        }
        assert!(matches!(
            store
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store.list_evidence_records("tenant-1").await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store
                .get_evidence_transition("tenant-1", "transition-1")
                .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store.list_evidence_transitions("tenant-1").await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store.list_evidence_record_coordinates("tenant-1").await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store.list_evidence_transition_coordinates("tenant-1").await,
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
                tenant_id: "tenant-1".to_owned(),
                record_kind: "typed-interaction-event".to_owned(),
                record_id: "event-1".to_owned(),
                erasure_transition_id: "transition-erase".to_owned(),
                tombstone_bytes: b"tombstone-coordinates".to_vec(),
            })
            .await
            .unwrap();
        // The honest tombstone reads back with its witness satisfied.
        let erased = store
            .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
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
                .get_mut(&(
                    "tenant-1".to_owned(),
                    "typed-interaction-event".to_owned(),
                    "event-1".to_owned(),
                ))
                .unwrap();
            record.payload = EvidencePayload::Erased {
                tombstone_bytes: b"a-different-tombstone".to_vec(),
            };
        }
        assert!(matches!(
            store
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await,
            Err(StoreError::Backend { .. })
        ));
        assert!(matches!(
            store.list_evidence_records("tenant-1").await,
            Err(StoreError::Backend { .. })
        ));
    }

    #[tokio::test]
    async fn evidence_identities_are_tenant_partitioned() {
        // Tenant partition is part of every evidence identity: the same
        // `(record_kind, record_id)` and `transition_id` under two tenants are
        // independent rows with independent lifecycle revisions, reads and lists
        // never cross partitions, and foreign-target writes resolve as "not stored".
        let store = InMemoryStore::new();
        store
            .put_evidence_record(&evidence_envelope("event-1", "idem-1", b"wire-bytes"))
            .await
            .unwrap();
        // The same record identity under a different tenant is a different record, not a
        // second admission of the first.
        assert_eq!(
            store
                .put_evidence_record(&evidence_envelope_in(
                    "tenant-2",
                    "event-1",
                    "idem-1",
                    b"other-wire"
                ))
                .await
                .unwrap(),
            EvidencePutOutcome::Stored {
                record_sha256: bytes_sha256(b"other-wire")
            }
        );
        // Reads and lists are partition-scoped.
        let one = store
            .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
            .await
            .unwrap()
            .unwrap();
        let two = store
            .get_evidence_record("tenant-2", "typed-interaction-event", "event-1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(one.tenant_id, "tenant-1");
        assert_eq!(two.tenant_id, "tenant-2");
        assert_eq!(one.record_sha256, bytes_sha256(b"wire-bytes"));
        assert_eq!(two.record_sha256, bytes_sha256(b"other-wire"));
        assert_eq!(
            store.list_evidence_records("tenant-1").await.unwrap().len(),
            1
        );
        assert!(
            store
                .list_evidence_records("tenant-3")
                .await
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            store
                .get_evidence_record("tenant-3", "typed-interaction-event", "event-1")
                .await
                .unwrap(),
            None
        );

        // The same transition id under a different tenant is a different transition;
        // lifecycle revisions are partition-local.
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
        assert_eq!(
            store
                .put_evidence_transition(&transition_envelope_in(
                    "tenant-2",
                    "transition-1",
                    "idem-t1",
                    "event-1",
                    0,
                    b"other-transition"
                ))
                .await
                .unwrap(),
            EvidencePutOutcome::Stored {
                record_sha256: bytes_sha256(b"other-transition")
            }
        );
        let one = store
            .get_evidence_transition("tenant-1", "transition-1")
            .await
            .unwrap()
            .unwrap();
        let two = store
            .get_evidence_transition("tenant-2", "transition-1")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(one.transition_bytes, b"transition-bytes".to_vec());
        assert_eq!(two.transition_bytes, b"other-transition".to_vec());
        assert_eq!(
            store
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .lifecycle_revision,
            1
        );
        assert_eq!(
            store
                .get_evidence_record("tenant-2", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .lifecycle_revision,
            1
        );

        // A transition can only resolve a record inside its own partition: a foreign
        // target id resolves as "not stored", never as a cross-tenant CAS.
        assert!(matches!(
            store
                .put_evidence_transition(&transition_envelope_in(
                    "tenant-2",
                    "transition-foreign",
                    "idem-tf",
                    "event-foreign",
                    0,
                    b"x"
                ))
                .await,
            Err(StoreError::RecordRefused { .. })
        ));

        // Erasure resolves inside the named tenant partition only: naming a transition
        // that exists in another tenant refuses rather than tombstoning foreign content.
        store
            .put_evidence_transition(&transition_envelope(
                "transition-erase",
                "idem-erase",
                "event-1",
                1,
                b"erasure-wire",
            ))
            .await
            .unwrap();
        assert!(matches!(
            store
                .erase_evidence_record(&EvidenceErasureRequest {
                    tenant_id: "tenant-2".to_owned(),
                    record_kind: "typed-interaction-event".to_owned(),
                    record_id: "event-1".to_owned(),
                    erasure_transition_id: "transition-erase".to_owned(),
                    tombstone_bytes: b"cross-tenant-tombstone".to_vec(),
                })
                .await,
            Err(StoreError::RecordRefused { .. })
        ));
        store
            .erase_evidence_record(&EvidenceErasureRequest {
                tenant_id: "tenant-1".to_owned(),
                record_kind: "typed-interaction-event".to_owned(),
                record_id: "event-1".to_owned(),
                erasure_transition_id: "transition-erase".to_owned(),
                tombstone_bytes: b"tombstone-coordinates".to_vec(),
            })
            .await
            .unwrap();
        // Tenant-1's record is tombstoned; tenant-2's same-identified record is untouched.
        assert!(matches!(
            store
                .get_evidence_record("tenant-1", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .payload,
            EvidencePayload::Erased { .. }
        ));
        assert!(matches!(
            store
                .get_evidence_record("tenant-2", "typed-interaction-event", "event-1")
                .await
                .unwrap()
                .unwrap()
                .payload,
            EvidencePayload::Available { .. }
        ));
    }
}
