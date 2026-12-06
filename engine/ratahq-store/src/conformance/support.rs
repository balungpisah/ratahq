//! Fixtures and error plumbing shared by the conformance suites.

use std::fmt::Debug;

use ratahq_engine::OperatorPrincipal;

pub use crate::memory::OperationRowForTest;
use crate::{
    AtomicServiceOperationOutcome, AuthorityCommit, BusinessEventKind, BusinessEventSummary,
    BusinessHistoryEvent, BusinessHistoryWrite, ContributionLedgerStore,
    ContributionProjectionFields, ContributionProjectionQuery, ContributionProjectionState,
    ContributionRecordKind, ContributionRecordWrite, EvidenceV2Store, HistoryScope, HistoryTarget,
    MAX_JOURNAL_PAGE, OperationCommit, OperationKey, OperationRecord, SealedContinuityRoster,
    SealedServiceSnapshot, ServiceStateStore, SnapshotRevision, StoreError, TenantJournalRecord,
};

pub type Outcome = Result<(), String>;

/// Attach a label to a fallible step so a failing suite names the step that failed.
pub trait Ctx<T> {
    fn ctx(self, what: &str) -> Result<T, String>;
}

impl<T, E: Debug> Ctx<T> for Result<T, E> {
    fn ctx(self, what: &str) -> Result<T, String> {
        self.map_err(|error| format!("{what}: {error:?}"))
    }
}

impl<T> Ctx<T> for Option<T> {
    fn ctx(self, what: &str) -> Result<T, String> {
        self.ok_or_else(|| format!("{what}: absent"))
    }
}

pub fn operator(name: &str) -> Result<OperatorPrincipal, String> {
    OperatorPrincipal::new(name).ctx("operator principal")
}

pub fn sealed(bytes: &[u8]) -> SealedServiceSnapshot {
    SealedServiceSnapshot {
        snapshot_bytes: bytes.to_vec(),
    }
}

pub fn digest(letter: char) -> String {
    format!("sha256:{}", letter.to_string().repeat(64))
}

/// One operation under the shared fixture key, distinguished by idempotency key and id.
pub fn operation(
    idempotency_key: &str,
    operation_id: &str,
    fingerprint: char,
    created_at_unix_seconds: u64,
) -> OperationRecord {
    OperationRecord {
        key: OperationKey {
            client_id: "client.one".to_owned(),
            application_id: "application.one".to_owned(),
            tenant_id: "tenant.one".to_owned(),
            api_major: "v1".to_owned(),
            operation_kind: "consumer-submission".to_owned(),
            idempotency_key: idempotency_key.to_owned(),
        },
        operation_id: operation_id.to_owned(),
        semantic_fingerprint_sha256: digest(fingerprint),
        created_at_unix_seconds,
        result_bytes: format!("result-{operation_id}").into_bytes(),
        receipt_mac: None,
    }
}

/// One head publication fenced at `expected` that carries an operation receipt, its ledger
/// rows and nothing else: what the suites commit through [`commit_operation`].
#[derive(Clone, Copy, Debug)]
pub struct OperationWrite<'a> {
    pub head: &'a SealedServiceSnapshot,
    pub expected: SnapshotRevision,
    pub operation: &'a OperationRecord,
    pub prune_before_unix_seconds: u64,
    pub records: &'a [ContributionRecordWrite],
    pub expected_record_count: u64,
}

pub fn write<'a>(
    head: &'a SealedServiceSnapshot,
    expected: u64,
    operation: &'a OperationRecord,
    prune_before_unix_seconds: u64,
    records: &'a [ContributionRecordWrite],
    expected_record_count: u64,
) -> OperationWrite<'a> {
    OperationWrite {
        head,
        expected: SnapshotRevision(expected),
        operation,
        prune_before_unix_seconds,
        records,
        expected_record_count,
    }
}

/// Publish `head` alone through [`ServiceStateStore::commit_authority`]: no entity or token
/// rows and no operation. Returns the revision the commit assigned.
pub async fn publish_head<S: ServiceStateStore>(
    store: &S,
    operator: &OperatorPrincipal,
    head: &SealedServiceSnapshot,
    expected: Option<SnapshotRevision>,
) -> Result<SnapshotRevision, StoreError> {
    let commit = AuthorityCommit {
        head,
        expected,
        entities: &[],
        token_inserts: &[],
        token_deletes: &[],
        operation: None,
    };
    match store.commit_authority(operator, commit).await? {
        AtomicServiceOperationOutcome::Committed { revision } => Ok(revision),
        AtomicServiceOperationOutcome::Existing { .. } => Err(StoreError::Backend {
            reason: "an authority commit without an operation cannot replay".to_owned(),
        }),
    }
}

/// Commit `write` through [`ServiceStateStore::commit_authority`] with no entity or token rows
/// and no history.
pub async fn commit_operation<S: ServiceStateStore>(
    store: &S,
    operator: &OperatorPrincipal,
    write: OperationWrite<'_>,
) -> Result<AtomicServiceOperationOutcome, StoreError> {
    commit_operation_with_history(store, operator, write, &no_history()).await
}

/// Commit `write` and `history` through [`ServiceStateStore::commit_authority`] with no entity
/// or token rows.
pub async fn commit_operation_with_history<S: ServiceStateStore>(
    store: &S,
    operator: &OperatorPrincipal,
    write: OperationWrite<'_>,
    history: &BusinessHistoryWrite,
) -> Result<AtomicServiceOperationOutcome, StoreError> {
    let commit = AuthorityCommit {
        head: write.head,
        expected: Some(write.expected),
        entities: &[],
        token_inserts: &[],
        token_deletes: &[],
        operation: Some(OperationCommit {
            operation: write.operation,
            prune_before_unix_seconds: write.prune_before_unix_seconds,
            records: write.records,
            expected_record_count: write.expected_record_count,
            history,
        }),
    };
    store.commit_authority(operator, commit).await
}

pub fn no_history() -> BusinessHistoryWrite {
    BusinessHistoryWrite {
        events: Vec::new(),
        retention_before_unix_seconds: 0,
        registration_archive: None,
    }
}

pub fn workload(client_id: &str, application_id: &str, tenant_id: &str) -> HistoryScope {
    HistoryScope::Workload {
        client_id: client_id.to_owned(),
        application_id: application_id.to_owned(),
        tenant_id: tenant_id.to_owned(),
    }
}

pub fn tenant(tenant_id: &str) -> HistoryScope {
    HistoryScope::Tenant {
        tenant_id: tenant_id.to_owned(),
    }
}

pub fn history_event(
    event_id: &str,
    scope: HistoryScope,
    recorded_at_unix_seconds: u64,
    kind: BusinessEventKind,
) -> BusinessHistoryEvent {
    BusinessHistoryEvent {
        event_id: event_id.to_owned(),
        schema_version: 1,
        scope,
        actor_client_id: "client.one".to_owned(),
        kind,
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
            idempotency_key: Some(format!("idem-{event_id}")),
            ..BusinessEventSummary::default()
        },
        provenance: "atomic-operation".to_owned(),
        coverage_revision: 0,
        service_revision: 0,
        event_position: 0,
        history_mac: None,
    }
}

pub fn projection_fields() -> ContributionProjectionFields {
    ContributionProjectionFields {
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

pub fn projection_query(scope_key: &str) -> ContributionProjectionQuery {
    ContributionProjectionQuery {
        scope_keys: vec![scope_key.to_owned()],
        grant_id: "grant".to_owned(),
        purpose: "living_record".to_owned(),
        recipient: "recipient".to_owned(),
        period_start: 0,
        period_end: u64::MAX,
        after_record_key: None,
        limit: 200,
    }
}

pub fn record(
    kind: ContributionRecordKind,
    record_key: &str,
    scope_key: &str,
    bytes: &[u8],
) -> ContributionRecordWrite {
    ContributionRecordWrite {
        kind,
        record_key: record_key.to_owned(),
        scope_key: scope_key.to_owned(),
        record_bytes: bytes.to_vec(),
        projection: (kind == ContributionRecordKind::Claim).then(projection_fields),
    }
}

/// The whole journal across every tenant: its row count and highest store-wide sequence. A
/// commit that must journal nothing leaves both unchanged; an append moves both, and a removal
/// moves the count.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct JournalTotals {
    pub rows: u64,
    pub max_sequence: u64,
}

/// The adapter's whole-journal witness for the conformance suites. The store contract has no
/// whole-journal read (readers page one tenant's stream), so each adapter's tests supply one:
/// the reference store through its test seam, PostgreSQL through an administrative connection.
pub trait JournalWitness: Send + Sync {
    fn journal_totals(
        &self,
    ) -> impl std::future::Future<Output = Result<JournalTotals, String>> + Send;
}

/// The adapter's whole-receipt witness for the conformance suites. The store contract has no
/// read of every operation receipt (readers look one up by key or identifier), so each
/// adapter's tests supply one: the reference store through
/// [`crate::InMemoryStore::operations_for_test`], PostgreSQL through `SELECT * FROM operations`
/// on an administrative connection.
pub trait ReceiptWitness: JournalWitness {
    /// Every stored operation receipt of every operator, with every stored column, in
    /// `(operator, key)` order. A refused or replayed write leaves it equal.
    fn operation_rows(
        &self,
    ) -> impl std::future::Future<Output = Result<Vec<OperationRowForTest>, String>> + Send;
}

impl JournalWitness for crate::InMemoryStore {
    async fn journal_totals(&self) -> Result<JournalTotals, String> {
        let (rows, max_sequence) = self.journal_len_for_test().ctx("journal totals")?;
        Ok(JournalTotals { rows, max_sequence })
    }
}

impl ReceiptWitness for crate::InMemoryStore {
    async fn operation_rows(&self) -> Result<Vec<OperationRowForTest>, String> {
        self.operations_for_test().ctx("operation rows")
    }
}

/// What a commit that journals nothing must leave alone: the witness tenant's stream, row for
/// row, and the whole journal's totals.
pub async fn journal_witness<S: EvidenceV2Store + JournalWitness>(
    store: &S,
) -> Result<(Vec<TenantJournalRecord>, JournalTotals), String> {
    Ok((
        tenant_journal_all(store, WITNESS_TENANT).await?,
        store.journal_totals().await?,
    ))
}

/// The tenant whose evidence stream the service-state, operation and authority suites watch:
/// the tenant of every fixture operation key. Authority commits journal nothing, so this stream
/// must never change under them.
pub const WITNESS_TENANT: &str = "tenant.one";

/// Every row of `tenant`'s evidence stream, paged through the adapter's own clamp.
pub async fn tenant_journal_all<S: EvidenceV2Store>(
    store: &S,
    tenant: &str,
) -> Result<Vec<TenantJournalRecord>, String> {
    let mut rows: Vec<TenantJournalRecord> = Vec::new();
    loop {
        let after = rows.last().map_or(0, |row| row.tenant_sequence);
        let page = store
            .tenant_journal(tenant, after, MAX_JOURNAL_PAGE)
            .await
            .ctx("tenant journal page")?;
        let short = page.len() < MAX_JOURNAL_PAGE;
        rows.extend(page);
        if short {
            return Ok(rows);
        }
    }
}

/// Seed [`WITNESS_TENANT`]'s evidence stream with one continuity-roster replacement and return
/// the stream, so a later comparison proves nothing was appended to it and nothing removed.
pub async fn seed_witness_journal<S: EvidenceV2Store>(
    store: &S,
) -> Result<Vec<TenantJournalRecord>, String> {
    let roster = SealedContinuityRoster {
        roster_bytes: b"journal-witness-roster".to_vec(),
        signature_hex: "a".repeat(crate::CONTINUITY_SIGNATURE_HEX_LEN),
    };
    store
        .put_continuity_roster(WITNESS_TENANT, &roster, None)
        .await
        .ctx("seed witness roster")?;
    let seeded = tenant_journal_all(store, WITNESS_TENANT).await?;
    ensure_eq!(
        seeded.len(),
        1,
        "the roster seeds exactly one witness journal row"
    );
    Ok(seeded)
}

/// Append `events` to `operator`'s business history through the only write path history has:
/// one authority commit that advances the head (genesis when the operator has none) and binds
/// a fresh receipt, purging history recorded before `retention_before_unix_seconds`. Returns
/// the revision the commit assigned, which every appended row carries.
///
/// The receipt's key, identifier and fingerprint derive from the batch itself (its events and
/// cutoff), never from the head observed: two different batches racing from one head build
/// different receipts, so the loser meets the revision fence (`RevisionConflict`) and may
/// retry the same batch under the same receipt, rather than replaying the winner's receipt.
pub async fn append_history<S: ServiceStateStore + ContributionLedgerStore>(
    store: &S,
    operator: &OperatorPrincipal,
    events: &[BusinessHistoryEvent],
    retention_before_unix_seconds: u64,
) -> Result<SnapshotRevision, StoreError> {
    let expected = store
        .get_service_snapshot(operator)
        .await?
        .map(|head| head.revision);
    let next = expected.map_or(1, |revision| revision.0 + 1);
    let batch = crate::content_sha256(&(events, retention_before_unix_seconds))?;
    let label = &batch["sha256:".len().."sha256:".len() + 32];
    let receipt = OperationRecord {
        semantic_fingerprint_sha256: batch.clone(),
        ..operation(
            &format!("history-append-{label}"),
            &format!("history.append.{label}"),
            'f',
            1,
        )
    };
    let head = sealed(format!("history-append-head-{next}").as_bytes());
    let history = BusinessHistoryWrite {
        events: events.to_vec(),
        retention_before_unix_seconds,
        registration_archive: None,
    };
    let expected_record_count = store
        .contribution_chain_head(operator)
        .await?
        .map_or(0, |chain| chain.sequence);
    let commit = AuthorityCommit {
        head: &head,
        expected,
        entities: &[],
        token_inserts: &[],
        token_deletes: &[],
        operation: Some(OperationCommit {
            operation: &receipt,
            prune_before_unix_seconds: 0,
            records: &[],
            expected_record_count,
            history: &history,
        }),
    };
    match store.commit_authority(operator, commit).await? {
        AtomicServiceOperationOutcome::Committed { revision } => Ok(revision),
        AtomicServiceOperationOutcome::Existing { .. } => Err(StoreError::Backend {
            reason: "a fresh history receipt cannot replay".to_owned(),
        }),
    }
}

/// A format-10 sealed composite exactly as an earlier build's codec serialized it (compact
/// JSON, wire field order, base64 component bytes), with `component_bytes` zero bytes in each
/// of its four components, all-zero signatures and revision 1. Real composites carried the
/// whole sealed state, so `component_bytes` of a few kilobytes models a realistic one well over
/// [`crate::MAX_AUTHORITY_HEAD_BYTES`].
pub fn legacy_format_10_composite(component_bytes: usize) -> Vec<u8> {
    // Three zero bytes are four base64 `A`s; round up so the length is whole groups.
    let component = "AAAA".repeat(component_bytes.div_ceil(3));
    let signature = "00".repeat(64);
    format!(
        concat!(
            r#"{{"format_version":10,"#,
            r#""identity":{{"snapshot":"{component}","signature_hex":"{signature}"}},"#,
            r#""registry":{{"snapshot":"{component}","signature_hex":"{signature}"}},"#,
            r#""client_authority":"{component}","owner_grants":"{component}","#,
            r#""binding_signature_hex":"{signature}","revision":1}}"#
        ),
        component = component,
        signature = signature
    )
    .into_bytes()
}
