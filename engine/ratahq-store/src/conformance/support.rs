//! Fixtures and error plumbing shared by the conformance suites.

use std::fmt::Debug;

use ratahq_engine::OperatorPrincipal;

use crate::{
    BusinessEventKind, BusinessEventSummary, BusinessHistoryEvent, BusinessHistoryWrite,
    ContributionProjectionFields, ContributionProjectionQuery, ContributionProjectionState,
    ContributionRecordKind, ContributionRecordWrite, EngineArtifactStore, HistoryScope,
    HistoryTarget, MAX_JOURNAL_PAGE, OperationKey, OperationRecord, SealedServiceSnapshot,
    ServiceOperationWrite, SnapshotRevision,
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
    }
}

pub fn write<'a>(
    snapshot: &'a SealedServiceSnapshot,
    expected: u64,
    operation: &'a OperationRecord,
    prune_before_unix_seconds: u64,
    records: &'a [ContributionRecordWrite],
    expected_record_count: u64,
) -> ServiceOperationWrite<'a> {
    ServiceOperationWrite {
        snapshot,
        expected: SnapshotRevision(expected),
        operation,
        prune_before_unix_seconds,
        records,
        expected_record_count,
    }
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

/// Every journal row, paged through the adapter's own clamp.
pub async fn journal_all<S: EngineArtifactStore>(
    store: &S,
) -> Result<Vec<crate::JournalRecord>, String> {
    let mut rows = Vec::new();
    loop {
        let after = rows
            .last()
            .map_or(0, |row: &crate::JournalRecord| row.sequence);
        let page = store
            .journal(after, MAX_JOURNAL_PAGE)
            .await
            .ctx("journal page")?;
        let short = page.len() < MAX_JOURNAL_PAGE;
        rows.extend(page);
        if short {
            return Ok(rows);
        }
    }
}
