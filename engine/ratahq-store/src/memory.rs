//! In-memory reference store.
//!
//! This is the semantic reference every adapter is tested against, and the store used by
//! local tooling and tests. It is process-local and unsynchronized across processes; it is
//! not a durability claim.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(test)]
mod conformance_tests;
mod contribution;
mod evidence;
mod service;

use ratahq_engine::OperatorPrincipal;

use crate::{
    BusinessHistoryEvent, EntityRow, EvidenceDeliveryKey, EvidencePayload, JournalRecord,
    OperationKey, OperationRecord, RegistrationArchiveRecord, StatusChallengeRecord, StoreError,
    StoreEvent, StoredContinuityRoster, StoredContributionRecord, StoredEvidenceRecord,
    StoredEvidenceTransition, StoredServiceSnapshot, SubjectSessionRecord, TokenRow, bytes_sha256,
};

#[derive(Clone)]
struct MemoryOperation {
    record: OperationRecord,
    result_sha256: String,
    /// The revision of the commit that wrote the receipt (design section 12, F4).
    service_revision: u64,
}

/// One stored operation receipt with every stored field, as the test seam
/// [`InMemoryStore::operations_for_test`] and the PostgreSQL tests' `SELECT * FROM operations`
/// report it. Test-only; no production path reads or writes this type.
#[doc(hidden)]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OperationRowForTest {
    pub operator_principal: String,
    pub record: OperationRecord,
    pub result_sha256: String,
    pub service_revision: u64,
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
    service_snapshots: BTreeMap<String, StoredServiceSnapshot>,
    /// `(operator, collection, entity_key)`.
    authority_entities: BTreeMap<(String, String, String), EntityRow>,
    /// `(operator, verifier)`.
    authority_tokens: BTreeMap<(String, String), TokenRow>,
    operations: BTreeMap<(String, OperationKey), MemoryOperation>,
    operation_ids: BTreeMap<(String, String), OperationKey>,
    /// `(operator, created_at, key)` of every stored operation: the oldest-first purge order.
    operation_ages: BTreeSet<(String, u64, OperationKey)>,
    /// `(operator, service_revision, key)` of every stored operation: the probe's maximum.
    operation_revisions: BTreeSet<(String, u64, OperationKey)>,
    contribution_records: BTreeMap<String, Vec<StoredContributionRecord>>,
    /// `(operator, kind, record_key)` → index of that key's latest row.
    contribution_latest: BTreeMap<(String, u8, String), usize>,
    /// `(operator, kind, scope_key)` → index of the scope's first row.
    contribution_first_in_scope: BTreeMap<(String, u8, String), usize>,
    /// `(operator, scope_key)` → claim record key → index of that claim's latest row.
    contribution_scope_claims: BTreeMap<(String, String), BTreeMap<String, usize>>,
    /// `(tenant_id, record_kind, record_id)`: the record identity is tenant-partitioned.
    evidence_records: BTreeMap<(String, String, String), StoredEvidenceRecord>,
    /// `(tenant_id, transition_id)`.
    evidence_transitions: BTreeMap<(String, String), StoredEvidenceTransition>,
    evidence_deliveries: BTreeMap<EvidenceDeliveryKey, String>,
    continuity_rosters: BTreeMap<String, StoredContinuityRoster>,
    /// Per operator, in event-position order.
    business_history: BTreeMap<String, Vec<BusinessHistoryEvent>>,
    /// `(operator, event_id)` → event position of every retained row.
    business_history_ids: BTreeMap<(String, String), u64>,
    /// Event positions remain monotonic even when retention removes every visible row.  Cursors
    /// are therefore safe across a purge and cannot accidentally resume at a reused position.
    business_history_high_water: BTreeMap<String, u64>,
    registration_archives: BTreeMap<(String, String), RegistrationArchiveRecord>,
    status_challenges: BTreeMap<(String, String), StatusChallengeRecord>,
    /// `(operator, verifier)`.
    subject_sessions: BTreeMap<(String, String), SubjectSessionRecord>,
    /// The store-wide order of the last journal append (the PostgreSQL `"sequence"` column):
    /// increasing, never reused, not a coordinate any reader verifies.
    journal_sequence: u64,
    /// The journal, as tenant evidence streams: `tenant_id` → `tenant_sequence` → record.
    /// A tenant's coordinates advance only on that tenant's own events, and a row the test
    /// seam excises leaves a detectable gap instead of silently renumbering.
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

    /// A copy that shares nothing with this store, as a restored backup would be. Test-only.
    #[doc(hidden)]
    pub fn detached_copy_for_test(&self) -> Self {
        let state = self
            .state
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone();
        Self {
            state: Arc::new(Mutex::new(state)),
            clock: Arc::clone(&self.clock),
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

    /// Test seam: overwrite one operator's stored head bytes in place, keeping its revision,
    /// with no journal entry and no bound check, as a row an earlier build wrote (for example a
    /// format-10 composite far over [`crate::MAX_AUTHORITY_HEAD_BYTES`]). Commits can never
    /// write such a head, so a read-side refusal test needs this narrow injection point; the
    /// PostgreSQL tests reach the same state with raw SQL. Refuses when no head is stored.
    #[doc(hidden)]
    pub fn overwrite_service_snapshot_bytes_for_test(
        &self,
        operator: &OperatorPrincipal,
        snapshot_bytes: Vec<u8>,
    ) -> Result<(), StoreError> {
        self.with_state(|state| {
            let stored = state
                .service_snapshots
                .get_mut(operator.as_str())
                .ok_or_else(|| StoreError::RecordRefused {
                    reason: "no stored head to overwrite".to_owned(),
                })?;
            stored.snapshot.snapshot_bytes = snapshot_bytes;
            Ok(())
        })?
    }

    /// Test seam: the whole journal across every tenant, as `(rows, highest store-wide
    /// sequence)` (`(0, 0)` when empty), the same two numbers the PostgreSQL tests read with
    /// `SELECT count(*), max("sequence") FROM journal`. Conformance suites compare it before and
    /// after commits that must journal nothing, so a row appended to or removed from any
    /// tenant's stream is seen. Read-only.
    #[doc(hidden)]
    pub fn journal_len_for_test(&self) -> Result<(u64, u64), StoreError> {
        self.with_state(|state| {
            let rows = state
                .tenant_journal
                .values()
                .map(|stream| stream.len() as u64)
                .sum();
            let highest = state
                .tenant_journal
                .values()
                .flat_map(|stream| stream.values())
                .map(|record| record.sequence)
                .max()
                .unwrap_or(0);
            (rows, highest)
        })
    }

    /// Test seam: every stored operation receipt of every operator, with every stored field
    /// (the record, its result digest and the revision of the commit that wrote it), ordered by
    /// `(operator, key)`. The PostgreSQL tests read the same columns with
    /// `SELECT * FROM operations`. Suites compare it before and after a refused or replayed
    /// write, so a stray receipt, a removed one or an in-place rewrite of any field is seen.
    /// Read-only; the digest is not re-verified here, so a tampered row is reported as stored.
    #[doc(hidden)]
    pub fn operations_for_test(&self) -> Result<Vec<OperationRowForTest>, StoreError> {
        self.with_state(|state| {
            state
                .operations
                .iter()
                .map(|((operator, _), stored)| OperationRowForTest {
                    operator_principal: operator.clone(),
                    record: stored.record.clone(),
                    result_sha256: stored.result_sha256.clone(),
                    service_revision: stored.service_revision,
                })
                .collect()
        })
    }

    /// Test seam for the revision ceiling: move one operator's stored head to `revision` in place,
    /// keeping its bytes, as no sequence of commits can in a test. Refuses when no head is
    /// stored. The PostgreSQL tests reach the same state with raw SQL.
    #[doc(hidden)]
    pub fn set_service_snapshot_revision_for_test(
        &self,
        operator: &OperatorPrincipal,
        revision: u64,
    ) -> Result<(), StoreError> {
        self.with_state(|state| {
            let stored = state
                .service_snapshots
                .get_mut(operator.as_str())
                .ok_or_else(|| StoreError::RecordRefused {
                    reason: "no stored head to move".to_owned(),
                })?;
            stored.revision = crate::SnapshotRevision(revision);
            Ok(())
        })?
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

    /// Test seam for rebuild-hardening: excise one record from `tenant_id`'s evidence stream by
    /// its `tenant_sequence`, leaving the remaining sequences untouched so the stream develops a
    /// gap. The rebuild's gapless-sequence check must refuse a history with a hole rather than
    /// read past it. Not a production capability; the journal is otherwise append-only.
    #[doc(hidden)]
    pub fn remove_journal_record_for_test(
        &self,
        tenant_id: &str,
        tenant_sequence: u64,
    ) -> Result<(), StoreError> {
        self.with_state(|state| {
            if let Some(stream) = state.tenant_journal.get_mut(tenant_id) {
                stream.remove(&tenant_sequence);
            }
        })
    }

    /// Damage the stored bytes of every version of one contribution record, so any read that
    /// touches it refuses.
    #[doc(hidden)]
    pub fn damage_contribution_record_for_test(
        &self,
        operator: &OperatorPrincipal,
        record_key: &str,
    ) -> Result<(), StoreError> {
        self.with_state(|state| {
            for row in state
                .contribution_records
                .get_mut(operator.as_str())
                .into_iter()
                .flatten()
                .filter(|row| row.record_key == record_key)
            {
                row.record_bytes = b"damaged".to_vec();
            }
        })
    }

    /// Test seam for the F4 freshness checks (design section 12): store `events` as business
    /// history of `operator` stamped with the operator's current head revision, or revision 0
    /// when it has no head, with no commit, no receipt, no head change and no retention purge.
    /// Commits always advance the head they stamp, so history at a head that did not move, or
    /// before any head, is reachable only as a tamperer or an earlier build would leave it;
    /// start-up must refuse what lies above the head it verifies. Positions and the duplicate-id
    /// refusal follow the commit path exactly.
    #[doc(hidden)]
    pub fn append_business_history_for_test(
        &self,
        operator: &OperatorPrincipal,
        events: &[BusinessHistoryEvent],
    ) -> Result<(), StoreError> {
        for event in events {
            crate::check_business_history_event(event)?;
        }
        self.with_state(|state| {
            let revision = state
                .service_snapshots
                .get(operator.as_str())
                .map_or(0, |snapshot| snapshot.revision.0);
            service::append_business_history_rows(state, operator.as_str(), events, 0, revision)
        })?
    }

    /// Test seam for the F4 rollback tamper (design section 12): delete every business-history
    /// row of `operator` stamped above `revision`, as an adversary with database write access
    /// would after restoring an older head and its rows. Event positions and the high-water
    /// mark stay as they were. Not a production capability; history is otherwise removed only
    /// by retention.
    #[doc(hidden)]
    pub fn remove_business_history_above_for_test(
        &self,
        operator: &OperatorPrincipal,
        revision: u64,
    ) -> Result<(), StoreError> {
        self.with_state(|state| {
            let operator = operator.as_str();
            let Some(rows) = state.business_history.get_mut(operator) else {
                return;
            };
            let removed: Vec<String> = rows
                .iter()
                .filter(|event| event.service_revision > revision)
                .map(|event| event.event_id.clone())
                .collect();
            rows.retain(|event| event.service_revision <= revision);
            for event_id in removed {
                state
                    .business_history_ids
                    .remove(&(operator.to_owned(), event_id));
            }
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
    // Same assignment rule as the PostgreSQL adapter: the store-wide order is the successor of
    // the last one, and the tenant sequence is the successor of the tenant stream's present
    // maximum, both inside the one lock that also writes the recorded mutation.
    state.journal_sequence = state.journal_sequence.saturating_add(1);
    let record = JournalRecord {
        sequence: state.journal_sequence,
        recorded_at_unix_seconds: recorded_at,
        event,
    };
    let stream = state
        .tenant_journal
        .entry(record.event.tenant_id().to_owned())
        .or_default();
    let tenant_sequence = stream.last_key_value().map_or(1, |(tail, _)| tail + 1);
    stream.insert(tenant_sequence, record);
}
