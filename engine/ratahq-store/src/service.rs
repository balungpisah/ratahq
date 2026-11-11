//! Sealed service state, operation receipts, and business-history contract.

use std::future::Future;

use ratahq_engine::OperatorPrincipal;
use serde::{Deserialize, Serialize};

use super::{
    AuthorityCommit, AuthorityEntityPage, AuthoritySnapshotLimits, AuthoritySnapshotRead,
    AuthorityStartProbe, AuthorityTokenPage, BusinessEventKind, EntityKey,
    MAX_OPERATION_RESULT_BYTES, MAX_SERVICE_SNAPSHOT_BYTES, MAX_STORE_KEY_BYTES, SnapshotRevision,
    StoreError, canonical_bytes, capacity, check_key, check_opaque_bytes, check_sha256, refused,
};
use crate::contribution::ContributionRecordWrite;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SealedServiceSnapshot {
    pub snapshot_bytes: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredServiceSnapshot {
    pub snapshot: SealedServiceSnapshot,
    pub revision: SnapshotRevision,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OperationKey {
    pub client_id: String,
    pub application_id: String,
    pub tenant_id: String,
    pub api_major: String,
    pub operation_kind: String,
    pub idempotency_key: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OperationRecord {
    pub key: OperationKey,
    pub operation_id: String,
    pub semantic_fingerprint_sha256: String,
    /// Client-declared creation time after service freshness validation. The store assigns no
    /// meaning to it; it only applies the service-supplied proven retention cutoff.
    pub created_at_unix_seconds: u64,
    /// Exact canonical result bytes. Result meaning and decoding remain service-owned.
    pub result_bytes: Vec<u8>,
}

/// The scope in which a committed business event may be read.  Scopes are structural
/// coordinates, never a free-form tenant filter supplied by a caller.  The service constructs
/// this value from the authenticated workload before a write, and the store repeats the scope
/// predicate on every history read.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "kebab-case")]
pub enum HistoryScope {
    Workload {
        client_id: String,
        application_id: String,
        tenant_id: String,
    },
    Tenant {
        tenant_id: String,
    },
}

impl HistoryScope {
    pub fn tenant_id(&self) -> &str {
        match self {
            Self::Workload { tenant_id, .. } | Self::Tenant { tenant_id } => tenant_id,
        }
    }

    pub fn workload_coordinates(&self) -> Option<(&str, &str, &str)> {
        match self {
            Self::Workload {
                client_id,
                application_id,
                tenant_id,
            } => Some((client_id, application_id, tenant_id)),
            Self::Tenant { .. } => None,
        }
    }
}

/// Whether a stored history row is visible to a read under `query`.
///
/// Rows are written under a workload scope only ([`check_business_history_event`] refuses a
/// `Tenant` row); `Tenant` is a query scope. A row is visible when its workload lies inside
/// the query: the same workload, or the same tenant. A row that is not workload-scoped is
/// visible to nothing. Both adapters apply exactly this rule to list and detail reads.
pub fn history_row_in_scope(row: &HistoryScope, query: &HistoryScope) -> bool {
    let HistoryScope::Workload {
        client_id,
        application_id,
        tenant_id,
    } = row
    else {
        return false;
    };
    match query {
        HistoryScope::Workload {
            client_id: query_client,
            application_id: query_application,
            tenant_id: query_tenant,
        } => {
            client_id == query_client
                && application_id == query_application
                && tenant_id == query_tenant
        }
        HistoryScope::Tenant {
            tenant_id: query_tenant,
        } => tenant_id == query_tenant,
    }
}

/// Stable typed coordinates for an event.  Payload and evidence bytes are intentionally
/// absent; authorized current-state reads remain the source of those details.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryTarget {
    pub resource_type: String,
    pub resource_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_id: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessEventSummary {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epoch: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_count: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idempotency_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_presentation_grant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipient: Option<String>,
    /// The caller's mandatory reason category, for identity adjudication writes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_class: Option<String>,
    /// The adjudicator client that made an identity adjudication write.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adjudicator_client_id: Option<String>,
    /// On a dual-control decision: the client that filed the proposal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposer_client_id: Option<String>,
    /// On a dual-control decision: the proposer's reason category.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposer_reason_class: Option<String>,
}

fn default_business_history_provenance() -> String {
    // Migration 0002 predates the provenance field. Those rows were written by the same
    // atomic operation path, so deserializing an old event must preserve that meaning rather
    // than turning a recoverable legacy row into a permanent read failure.
    "atomic-operation".to_owned()
}

/// A committed, secret-free business history row, written under a workload scope.
/// `event_position` is assigned by the store; callers leave it at zero. `service_revision` is
/// the complete-state revision that committed the row and is filled by the store on write.
/// `recorded_at_unix_seconds` is server time.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessHistoryEvent {
    pub event_id: String,
    pub schema_version: u16,
    pub scope: HistoryScope,
    pub actor_client_id: String,
    pub kind: BusinessEventKind,
    pub target: HistoryTarget,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation_id: Option<String>,
    pub recorded_at_unix_seconds: u64,
    pub result_state: String,
    pub summary: BusinessEventSummary,
    /// `atomic-operation` is assigned to live writes; it is the only accepted provenance.
    #[serde(default = "default_business_history_provenance")]
    pub provenance: String,
    /// Covered durable snapshot revision. Store adapters replace zero on a live append with
    /// the committed revision.
    #[serde(default)]
    pub coverage_revision: u64,
    #[serde(default)]
    pub service_revision: u64,
    #[serde(default)]
    pub event_position: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BusinessHistoryWrite {
    pub events: Vec<BusinessHistoryEvent>,
    /// Service-proven history retention cutoff: the same commit purges, oldest first and at
    /// most [`MAX_AUXILIARY_PURGE_PER_COMMIT`] rows, this operator's history recorded before it.
    pub retention_before_unix_seconds: u64,
    /// Registration filing/decision archive mutation committed alongside the operation when
    /// present. It stores only public key, contact and subject metadata; no seed or token.
    pub registration_archive: Option<RegistrationArchiveRecord>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationArchiveRecord {
    /// The deployment instance that owns this archive.  Request ids are generated by the
    /// service, but are not a sufficient partition key when two authorities can see the same
    /// applicant identity.
    pub operator_principal: String,
    /// The applicant workload's authoritative tenant, recorded when the live write supplies
    /// it. The operator partition remains the status lookup boundary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope_tenant_id: Option<String>,
    pub request_id: String,
    pub application_id: String,
    pub key_id: String,
    pub verifying_key: [u8; 32],
    pub contact: String,
    pub subjects: Vec<String>,
    pub filed_at_unix_seconds: u64,
    pub pending_expires_at_unix_seconds: u64,
    pub retention_deadline_unix_seconds: u64,
    /// `atomic-operation` for a live write; it is the only accepted provenance.
    pub provenance: String,
    /// Covered durable snapshot revision. Persistence fills this for a live operation.
    pub coverage_revision: u64,
    pub decision: Option<RegistrationArchiveDecision>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationArchiveDecision {
    pub status: String,
    pub decided_by_client_id: String,
    pub decided_at_unix_seconds: u64,
    pub operation_id: String,
    pub reason: Option<String>,
    pub approved_client_id: Option<String>,
    pub approved_workload_id: Option<String>,
    pub tenant_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StatusChallengeRecord {
    /// Challenges are partitioned by the authority that issued them, just like archives.
    pub operator_principal: String,
    pub challenge_id: String,
    pub application_id: String,
    pub key_id: String,
    pub verifying_key: [u8; 32],
    pub nonce_digest: String,
    pub issued_at_unix_seconds: u64,
    pub expires_at_unix_seconds: u64,
}

/// Longest absolute lifetime any adapter accepts for one subject session.
pub const MAX_SUBJECT_SESSION_LIFETIME_SECONDS: u64 = 24 * 60 * 60;
/// Bytes of the opaque, tamper-evident session anchor the service persists.
pub const MAX_SUBJECT_SESSION_ANCHOR_BYTES: usize = 4096;
/// Session bounds shared by every adapter; they are exactly migration `0006`'s column checks.
pub const MAX_SUBJECT_SESSION_CLASS_BYTES: usize = 64;
pub const MAX_SUBJECT_SESSION_REVOCATION_REASON_BYTES: usize = 128;
/// Verifier key versions are `1..=` this value: the PostgreSQL column is a positive `SMALLINT`.
pub const MAX_SUBJECT_SESSION_VERIFIER_KEY_VERSION: u16 = i16::MAX as u16;

/// One durable end-person session (`docs/plans/end-person-authentication.md` §3, P2).
///
/// Keyed by `verifier`, an HMAC-SHA-256 of the raw cookie handle under a service custody key
/// identified by `verifier_key_version`; the raw handle never reaches a store. `family` is the
/// membership the session belongs to, so a membership-wide revocation is one statement.
/// `anchor` is the identity crate's tamper-evident anchor, opaque here.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectSessionRecord {
    pub operator_principal: String,
    pub verifier: String,
    pub verifier_key_version: u16,
    pub family: String,
    pub application_id: String,
    pub class: String,
    pub anchor: Vec<u8>,
    pub issued_at_unix_seconds: u64,
    pub last_used_at_unix_seconds: u64,
    pub idle_timeout_seconds: u64,
    pub absolute_expires_at_unix_seconds: u64,
    pub revoked_at_unix_seconds: Option<u64>,
    pub revocation_reason: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BusinessHistoryQuery {
    pub scope: HistoryScope,
    pub cursor_position: Option<u64>,
    pub upper_revision: Option<u64>,
    pub limit: u16,
    pub kind: Option<BusinessEventKind>,
    pub state: Option<String>,
    pub from_unix_seconds: Option<u64>,
    pub to_unix_seconds: Option<u64>,
    pub identifier: Option<String>,
    /// Effective server-derived retention cutoff. Adapters enforce it on every list read so
    /// bounded physical cleanup can lag without exposing logically expired history.
    pub retention_before_unix_seconds: u64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BusinessHistoryPage {
    pub events: Vec<BusinessHistoryEvent>,
    pub next_cursor_position: Option<u64>,
    pub upper_revision: u64,
    /// Cutoff applied to this page. The API binds it into its opaque cursor so later pages
    /// continue the same snapshot without accepting a caller-supplied retention boundary.
    pub retention_before_unix_seconds: u64,
}

/// The complete candidate for an atomic service-state, operation, and contribution write.
///
/// Grouping the inputs borrows the caller's staged bytes without allocating or copying them.
/// `expected` fences the service revision, while `expected_record_count` fences the ledger.
/// History is supplied separately to [`ServiceStateStore::put_service_snapshot_and_operation_with_history`].
#[derive(Clone, Copy, Debug)]
pub struct ServiceOperationWrite<'a> {
    pub snapshot: &'a SealedServiceSnapshot,
    pub expected: SnapshotRevision,
    pub operation: &'a OperationRecord,
    pub prune_before_unix_seconds: u64,
    pub records: &'a [ContributionRecordWrite],
    pub expected_record_count: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AtomicServiceOperationOutcome {
    Committed {
        revision: SnapshotRevision,
    },
    Existing {
        revision: SnapshotRevision,
        operation: Box<OperationRecord>,
    },
}

/// Domain sub-trait for sealed composite service snapshots, atomic operations, history,
/// registration archives, and status challenges.
pub trait ServiceStateStore: Send + Sync {
    /// Publish the complete opaque service state under the operator's sole revision
    /// authority, replacing it whole and journalling the replacement. Empty or oversized
    /// bytes refuse.
    ///
    /// `expected` fences the write: `None` means "no row yet", `Some(r)` means "the row
    /// is at revision `r`". A mismatch refuses with [`StoreError::RevisionConflict`] and
    /// writes nothing, so a second writer cannot silently discard the first one's state.
    /// A successful write assigns exactly revision 1 when `expected` is `None`, or
    /// exactly `r + 1` when `expected` is `Some(r)`; revision exhaustion refuses without
    /// writing. The returned value is that exact newly assigned revision. Callers may
    /// therefore bind a staged snapshot to its publication revision before issuing the
    /// compare-and-set.
    fn put_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedServiceSnapshot,
        expected: Option<SnapshotRevision>,
    ) -> impl Future<Output = Result<SnapshotRevision, StoreError>> + Send {
        // R8 phase 6 removes this default
        async move {
            let _ = (self, operator, snapshot, expected);
            Err(StoreError::Backend {
                reason: "the legacy sealed composite write is not supported by this store \
                         implementation"
                    .to_owned(),
            })
        }
    }

    fn get_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> impl Future<Output = Result<Option<StoredServiceSnapshot>, StoreError>> + Send;

    /// A handle that serves this store's read-only queries on the writer's own
    /// connection capacity, when a backend has any. Only the single serialized
    /// writer uses it, for the probes it performs while holding the commit
    /// mutex: those reads must not queue behind unrelated serving traffic.
    /// Stores without a separate writer pool return the same handle unchanged.
    fn writer_routed(self: &std::sync::Arc<Self>) -> std::sync::Arc<Self> {
        std::sync::Arc::clone(self)
    }

    /// Atomically publish one complete service candidate and its immutable operation
    /// result. An exact existing operation returns its original bytes and leaves the
    /// service revision unchanged. `prune_before` is a service-proven horizon, not a
    /// store clock decision. Contribution rows append in the same transaction, fenced by
    /// `expected_record_count`. Existing operation replay writes nothing, including no
    /// contribution rows. An operation identifier may name only one retained operation
    /// key per operator; attempting to bind it to another key refuses atomically with
    /// `RecordRefused`. Pruning is amortized: each committed write deletes up to
    /// [`MAX_OPERATION_PURGE_PER_COMMIT`](crate::MAX_OPERATION_PURGE_PER_COMMIT) of this operator's rows older than the horizon,
    /// oldest first, so expired rows may stay readable until a later commit drains them.
    /// Expiry never waits for that drain to release an identifier or a key: rebinding an
    /// id whose only binding is expired succeeds on the same commit, and an operation key
    /// whose stored row is expired neither replays nor conflicts but commits fresh. Point
    /// reads ([`ServiceStateStore::get_operation`],
    /// [`ServiceStateStore::get_operation_by_id`]) do not know the horizon, so the
    /// service filters expired rows out of what it serves.
    fn put_service_snapshot_and_operation(
        &self,
        operator: &OperatorPrincipal,
        write: ServiceOperationWrite<'_>,
    ) -> impl Future<Output = Result<AtomicServiceOperationOutcome, StoreError>> + Send {
        // R8 phase 6 removes this default
        async move {
            let _ = (self, operator, write);
            Err(StoreError::Backend {
                reason: "the legacy sealed composite write is not supported by this store \
                         implementation"
                    .to_owned(),
            })
        }
    }

    /// Read a supported operation result in the authenticated service operator's partition.
    fn get_operation(
        &self,
        operator: &OperatorPrincipal,
        key: &OperationKey,
    ) -> impl Future<Output = Result<Option<OperationRecord>, StoreError>> + Send;

    /// Read a retained operation by its operator-scoped public identifier, verifying exact
    /// result bytes. Unknown or pruned identifiers return `None`; invalid identifiers refuse.
    fn get_operation_by_id(
        &self,
        operator: &OperatorPrincipal,
        operation_id: &str,
    ) -> impl Future<Output = Result<Option<OperationRecord>, StoreError>> + Send;

    /// Publish the complete service candidate, immutable operation result, contribution rows,
    /// and secret-free business events as one durable effect. The default implementation delegates
    /// writes without history; adapters publishing history override this method so a failed event
    /// insert cannot leave a committed operation without its history.
    ///
    /// Judgement order is the same as the method above: an exact existing operation replays
    /// before any history or archive is judged, then the fences, then history and archive.
    /// A history event id that is already stored (or repeats in the batch) is
    /// `IdempotencyConflict`. A filing for a request that already has an archive is
    /// `IdempotencyConflict`. A decision for a request without its filing is `RecordRefused`; a
    /// decision with the stored decision's status is convergent (the commit succeeds and the
    /// first ruling stands); a decision with a different status is `RecordRefused`.
    fn put_service_snapshot_and_operation_with_history(
        &self,
        operator: &OperatorPrincipal,
        write: ServiceOperationWrite<'_>,
        history: &BusinessHistoryWrite,
    ) -> impl Future<Output = Result<AtomicServiceOperationOutcome, StoreError>> + Send {
        // R8 phase 6 removes this default
        async move {
            if !history.events.is_empty() || history.registration_archive.is_some() {
                return Err(StoreError::Backend {
                    reason: "atomic business history is not supported by this store implementation"
                        .to_owned(),
                });
            }
            let outcome = self
                .put_service_snapshot_and_operation(operator, write)
                .await?;
            Ok(outcome)
        }
    }

    /// Commit the head row, exact entity writes, token rows and an optional operation as one
    /// durable effect (design section 3, "Contract rules").
    ///
    /// Judgement order: [`check_authority_commit`](crate::check_authority_commit) input gates; an exact retained operation
    /// replays as `Existing` and writes nothing at all; the head-row revision fence (`None`
    /// assigns 1, `Some(r)` assigns `r + 1`, a mismatch is `RevisionConflict`); the ledger
    /// count, operation-id and record-scope rules of the operation; every written row and
    /// inserted token carries the new revision; entity writes are exact (`Insert` creates,
    /// `Replace` and `Delete` find exactly one row); token deletes each remove exactly one
    /// stored row, then token inserts create; then history and archive. Any refusal writes
    /// nothing anywhere. Operation, archive and
    /// challenge retention run as in
    /// [`Self::put_service_snapshot_and_operation_with_history`] when an operation is present.
    /// The store-global journal is not appended to.
    fn commit_authority(
        &self,
        operator: &OperatorPrincipal,
        commit: AuthorityCommit<'_>,
    ) -> impl Future<Output = Result<AtomicServiceOperationOutcome, StoreError>> + Send {
        // R8 phase 6 removes this default
        async move {
            let _ = (self, operator, commit);
            Err(StoreError::Backend {
                reason: "authority rows are not supported by this store implementation".to_owned(),
            })
        }
    }

    /// One page of the operator's entity rows after `after`, in `(collection, entity_key)`
    /// byte order, with the head revision read in the same snapshot. `limit` is
    /// 1..=[`MAX_AUTHORITY_PAGE_ROWS`](crate::MAX_AUTHORITY_PAGE_ROWS).
    fn authority_entities_page(
        &self,
        operator: &OperatorPrincipal,
        after: Option<&EntityKey>,
        limit: usize,
    ) -> impl Future<Output = Result<AuthorityEntityPage, StoreError>> + Send {
        // R8 phase 6 removes this default
        async move {
            let _ = (self, operator, after, limit);
            Err(StoreError::Backend {
                reason: "authority rows are not supported by this store implementation".to_owned(),
            })
        }
    }

    /// One page of the operator's token rows after `after`, in verifier byte order, with the
    /// head revision read in the same snapshot.
    fn authority_tokens_page(
        &self,
        operator: &OperatorPrincipal,
        after: Option<&str>,
        limit: usize,
    ) -> impl Future<Output = Result<AuthorityTokenPage, StoreError>> + Send {
        // R8 phase 6 removes this default
        async move {
            let _ = (self, operator, after, limit);
            Err(StoreError::Backend {
                reason: "authority rows are not supported by this store implementation".to_owned(),
            })
        }
    }

    /// The head, every entity row and every token row from one consistent snapshot
    /// (PostgreSQL: one `REPEATABLE READ READ ONLY` transaction). Reading stops as soon as a
    /// kind holds more rows than its limit and reports that instead of returning rows.
    fn authority_snapshot(
        &self,
        operator: &OperatorPrincipal,
        limits: AuthoritySnapshotLimits,
    ) -> impl Future<Output = Result<AuthoritySnapshotRead, StoreError>> + Send {
        // R8 phase 6 removes this default
        async move {
            let _ = (self, operator, limits);
            Err(StoreError::Backend {
                reason: "authority rows are not supported by this store implementation".to_owned(),
            })
        }
    }

    /// The start-up probe of design section 12, F4: the operator's highest business-history
    /// revision and whether any operation receipt or history row exists. Bounded work: the
    /// newest history row by position and two existence checks, never a table scan.
    fn authority_start_probe(
        &self,
        operator: &OperatorPrincipal,
    ) -> impl Future<Output = Result<AuthorityStartProbe, StoreError>> + Send {
        // R8 phase 6 removes this default
        async move {
            let _ = (self, operator);
            Err(StoreError::Backend {
                reason: "authority rows are not supported by this store implementation".to_owned(),
            })
        }
    }

    /// Append history rows for maintenance/recovery writes that do not publish an operation.
    /// Normal consumer mutations must use the atomic method above.
    fn append_business_history(
        &self,
        operator: &OperatorPrincipal,
        events: &[BusinessHistoryEvent],
        retention_before_unix_seconds: u64,
    ) -> impl Future<Output = Result<(), StoreError>> + Send {
        async move {
            let _ = (self, operator, events, retention_before_unix_seconds);
            Err(StoreError::Backend {
                reason: "business history is not supported by this store implementation".to_owned(),
            })
        }
    }

    /// Enumerate bounded pages of surviving operation receipts. Rows are ordered by
    /// `(created_at_unix_seconds, operation_id)`; the pair supplied as `after` is an opaque
    /// service cursor and never caller authority.
    fn list_operations_for_history_backfill(
        &self,
        operator: &OperatorPrincipal,
        after_created_at_unix_seconds: Option<u64>,
        after_operation_id: Option<&str>,
        limit: u16,
    ) -> impl Future<Output = Result<Vec<OperationRecord>, StoreError>> + Send {
        async move {
            let _ = (
                self,
                operator,
                after_created_at_unix_seconds,
                after_operation_id,
                limit,
            );
            Err(StoreError::Backend {
                reason: "operation history backfill is not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    fn business_history(
        &self,
        operator: &OperatorPrincipal,
        query: &BusinessHistoryQuery,
    ) -> impl Future<Output = Result<BusinessHistoryPage, StoreError>> + Send {
        async move {
            let _ = (self, operator, query);
            Err(StoreError::Backend {
                reason: "business history is not supported by this store implementation".to_owned(),
            })
        }
    }

    fn business_history_detail(
        &self,
        operator: &OperatorPrincipal,
        scope: &HistoryScope,
        event_id: &str,
        retention_before_unix_seconds: u64,
    ) -> impl Future<Output = Result<Option<BusinessHistoryEvent>, StoreError>> + Send;

    /// Read one archive by its operator-scoped request identity, including ownership for
    /// authorization of receipts whose requests have left the live queue.
    fn get_registration_archive(
        &self,
        operator: &OperatorPrincipal,
        request_id: &str,
    ) -> impl Future<Output = Result<Option<RegistrationArchiveRecord>, StoreError>> + Send {
        async move {
            let _ = (self, operator, request_id);
            Err(StoreError::Backend {
                reason: "registration archive lookup is not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Read durable registration archives by the original public identity. The result is
    /// intentionally a bounded metadata record and never includes a private seed or token.
    fn registration_archives(
        &self,
        operator: &OperatorPrincipal,
        application_id: &str,
        key_id: &str,
        verifying_key: &[u8; 32],
    ) -> impl Future<Output = Result<Vec<RegistrationArchiveRecord>, StoreError>> + Send {
        async move {
            let _ = (self, operator, application_id, key_id, verifying_key);
            Err(StoreError::Backend {
                reason: "registration archives are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Insert one upgrade backfill archive outside a business operation. Normal filing and
    /// decision rows use the atomic snapshot/history method above.
    fn put_registration_archive(
        &self,
        operator: &OperatorPrincipal,
        archive: &RegistrationArchiveRecord,
    ) -> impl Future<Output = Result<(), StoreError>> + Send {
        async move {
            let _ = (self, operator, archive);
            Err(StoreError::Backend {
                reason:
                    "registration archive backfill is not supported by this store implementation"
                        .to_owned(),
            })
        }
    }

    fn put_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge: &StatusChallengeRecord,
    ) -> impl Future<Output = Result<(), StoreError>> + Send {
        async move {
            let _ = (self, operator, challenge);
            Err(StoreError::Backend {
                reason: "status challenges are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Atomically consume one applicant status challenge. A second consume, an expired record,
    /// or an unknown challenge is indistinguishable to the caller and returns `None`.
    fn consume_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge_id: &str,
        now_unix_seconds: u64,
    ) -> impl Future<Output = Result<Option<StatusChallengeRecord>, StoreError>> + Send {
        async move {
            let _ = (self, operator, challenge_id, now_unix_seconds);
            Err(StoreError::Backend {
                reason: "status challenges are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Read a challenge without consuming it. Signature verification happens before the
    /// single-use delete so an invalid proof cannot burn a valid applicant challenge.
    fn get_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge_id: &str,
    ) -> impl Future<Output = Result<Option<StatusChallengeRecord>, StoreError>> + Send {
        async move {
            let _ = (self, operator, challenge_id);
            Err(StoreError::Backend {
                reason: "status challenges are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Store a new subject session. A duplicate verifier is an `IdempotencyConflict`.
    fn put_subject_session(
        &self,
        operator: &OperatorPrincipal,
        session: &SubjectSessionRecord,
    ) -> impl Future<Output = Result<(), StoreError>> + Send {
        async move {
            let _ = (self, operator, session);
            Err(StoreError::Backend {
                reason: "subject sessions are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Read one session by verifier, revoked or not.
    fn get_subject_session(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
    ) -> impl Future<Output = Result<Option<SubjectSessionRecord>, StoreError>> + Send {
        async move {
            let _ = (self, operator, verifier);
            Err(StoreError::Backend {
                reason: "subject sessions are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Record a use of a live session. Returns `false` when the session is unknown or revoked.
    fn touch_subject_session(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
        last_used_at_unix_seconds: u64,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        async move {
            let _ = (self, operator, verifier, last_used_at_unix_seconds);
            Err(StoreError::Backend {
                reason: "subject sessions are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Revoke one live session. Returns `false` when it is unknown or already revoked. A reason
    /// outside [`check_subject_session_revocation_reason`] is `RecordRefused`.
    fn revoke_subject_session(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
        reason: &str,
        now_unix_seconds: u64,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        async move {
            let _ = (self, operator, verifier, reason, now_unix_seconds);
            Err(StoreError::Backend {
                reason: "subject sessions are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Revoke every live session of one family. Returns how many were revoked. The reason is
    /// judged like [`Self::revoke_subject_session`]'s.
    fn revoke_subject_session_family(
        &self,
        operator: &OperatorPrincipal,
        family: &str,
        reason: &str,
        now_unix_seconds: u64,
    ) -> impl Future<Output = Result<u64, StoreError>> + Send {
        async move {
            let _ = (self, operator, family, reason, now_unix_seconds);
            Err(StoreError::Backend {
                reason: "subject sessions are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Delete sessions whose absolute expiry is before `before_unix_seconds`, at most
    /// [`MAX_AUXILIARY_PURGE_PER_COMMIT`] per call, oldest expiry first (then verifier).
    /// Returns how many were deleted.
    fn purge_subject_sessions(
        &self,
        operator: &OperatorPrincipal,
        before_unix_seconds: u64,
    ) -> impl Future<Output = Result<u64, StoreError>> + Send {
        async move {
            let _ = (self, operator, before_unix_seconds);
            Err(StoreError::Backend {
                reason: "subject sessions are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }
}

pub fn check_sealed_service_snapshot(snapshot: &SealedServiceSnapshot) -> Result<(), StoreError> {
    capacity::check_encoded_len_against_budget(
        snapshot.snapshot_bytes.len(),
        MAX_SERVICE_SNAPSHOT_BYTES,
        "sealed service snapshot",
    )
}

pub fn check_operation(operation: &OperationRecord) -> Result<(), StoreError> {
    check_operation_key(&operation.key)?;
    check_key(&operation.operation_id, "operation id")?;
    check_sha256(
        &operation.semantic_fingerprint_sha256,
        "operation semantic fingerprint",
    )?;
    if operation.created_at_unix_seconds == 0 || operation.created_at_unix_seconds > i64::MAX as u64
    {
        return refused("operation creation time must be positive and PostgreSQL-representable");
    }
    check_opaque_bytes(
        &operation.result_bytes,
        MAX_OPERATION_RESULT_BYTES,
        "operation result",
    )
}

pub fn check_operation_key(key: &OperationKey) -> Result<(), StoreError> {
    for (value, label) in [
        (&key.client_id, "operation client id"),
        (&key.application_id, "operation application id"),
        (&key.tenant_id, "operation tenant id"),
        (&key.api_major, "operation API major"),
        (&key.operation_kind, "operation kind"),
        (&key.idempotency_key, "operation idempotency key"),
    ] {
        check_key(value, label)?;
    }
    Ok(())
}

pub const MAX_BUSINESS_HISTORY_EVENT_BYTES: usize = 16 * 1024;
pub const MAX_BUSINESS_HISTORY_PAGE: u16 = 200;
pub const DEFAULT_BUSINESS_HISTORY_PAGE: u16 = 50;
pub const DEFAULT_BUSINESS_HISTORY_RETENTION_SECONDS: u64 = 365 * 24 * 60 * 60;
pub const MAX_BUSINESS_HISTORY_RETENTION_SECONDS: u64 = 10 * 365 * 24 * 60 * 60;
/// The one retention rule for rows that share the service commit path. Every adapter applies
/// it exactly; nothing else deletes these rows.
///
/// - **Registration archives and status challenges** expire when their retention deadline or
///   expiry is before the purge time. Each committed atomic operation purges its own operator's
///   expired archives and challenges at the store's commit time; each status-challenge insert
///   purges its own operator's expired challenges at the new challenge's issue time. Another
///   operator's rows are never touched.
/// - **Business history** rows recorded before a write's `retention_before_unix_seconds` are
///   purged by that write. Reads apply their own cutoff, so a lagging purge never exposes them.
/// - **Subject sessions** whose absolute expiry is before the cutoff are purged by
///   [`ServiceStateStore::purge_subject_sessions`].
///
/// Each purge deletes at most this many rows of each kind, oldest first (deadline or expiry,
/// then the row's identifier); a backlog drains over later calls.
pub const MAX_AUXILIARY_PURGE_PER_COMMIT: usize = 1_000;
/// Tenant-scoped history rows one list page examines, in position order, before the
/// kind/state/time/workload/identifier filters apply. A selective filter therefore costs at most
/// this many rows per page: when the window fills before `limit + 1` rows match, the page is
/// short (possibly empty) and its continuation cursor resumes after the last examined row.
pub const MAX_BUSINESS_HISTORY_SCAN_WINDOW: usize = 1_000;
const _: () = assert!(MAX_BUSINESS_HISTORY_SCAN_WINDOW > MAX_BUSINESS_HISTORY_PAGE as usize);
/// Maximum number of surviving operation receipts inspected in one upgrade-history page.
/// Startup backfill advances this cursor across bounded transactions so a large receipt table
/// cannot monopolize the service process.
pub const MAX_OPERATION_HISTORY_BACKFILL_PAGE: u16 = 200;
pub const STATUS_CHALLENGE_TTL_SECONDS: u64 = 120;

pub fn check_history_scope(scope: &HistoryScope) -> Result<(), StoreError> {
    match scope {
        HistoryScope::Workload {
            client_id,
            application_id,
            tenant_id,
        } => {
            check_key(client_id, "history client id")?;
            check_key(application_id, "history application id")?;
            check_key(tenant_id, "history tenant id")?;
        }
        HistoryScope::Tenant { tenant_id } => check_key(tenant_id, "history tenant id")?,
    }
    Ok(())
}

pub fn check_business_history_event(event: &BusinessHistoryEvent) -> Result<(), StoreError> {
    check_key(&event.event_id, "business history event id")?;
    if event.schema_version != 1 {
        return refused("business history schema version is unsupported");
    }
    check_history_scope(&event.scope)?;
    if event.scope.workload_coordinates().is_none() {
        return refused("business history rows are written under a workload scope");
    }
    check_key(&event.actor_client_id, "business history actor client id")?;
    check_key(&event.target.resource_type, "business history target type")?;
    check_key(&event.target.resource_id, "business history target id")?;
    if let Some(value) = event.target.secondary_id.as_deref() {
        check_key(value, "business history target secondary id")?;
    }
    if let Some(operation_id) = event.operation_id.as_deref() {
        check_key(operation_id, "business history operation id")?;
    }
    if event.provenance.as_str() != "atomic-operation" {
        return refused("business history provenance is unsupported");
    }
    if event.recorded_at_unix_seconds == 0 || event.recorded_at_unix_seconds > i64::MAX as u64 {
        return refused(
            "business history recorded time must be positive and PostgreSQL-representable",
        );
    }
    check_key(&event.result_state, "business history result state")?;
    if let Some(label) = event.summary.label.as_deref() {
        check_key(label, "business history summary label")?;
    }
    if let Some(state) = event.summary.state.as_deref() {
        check_key(state, "business history summary state")?;
    }
    if let Some(signal_type) = event.summary.signal_type.as_deref() {
        check_key(signal_type, "business history summary signal type")?;
    }
    if let Some(idempotency_key) = event.summary.idempotency_key.as_deref() {
        check_key(idempotency_key, "business history idempotency key")?;
    }
    if let Some(subject) = event.summary.subject.as_deref() {
        check_key(subject, "business history summary subject")?;
    }
    if let Some(grant_id) = event.summary.owner_presentation_grant_id.as_deref() {
        check_key(grant_id, "business history summary grant id")?;
    }
    if let Some(purpose) = event.summary.purpose.as_deref() {
        check_key(purpose, "business history summary purpose")?;
    }
    if let Some(recipient) = event.summary.recipient.as_deref() {
        check_key(recipient, "business history summary recipient")?;
    }
    if let Some(reason_class) = event.summary.reason_class.as_deref() {
        check_key(reason_class, "business history summary reason class")?;
    }
    if let Some(adjudicator) = event.summary.adjudicator_client_id.as_deref() {
        check_key(
            adjudicator,
            "business history summary adjudicator client id",
        )?;
    }
    if let Some(proposer) = event.summary.proposer_client_id.as_deref() {
        check_key(proposer, "business history summary proposer client id")?;
    }
    if let Some(reason) = event.summary.proposer_reason_class.as_deref() {
        check_key(reason, "business history summary proposer reason class")?;
    }
    let bytes = canonical_bytes(event)?;
    if bytes.len() > MAX_BUSINESS_HISTORY_EVENT_BYTES {
        return refused("business history event exceeds the bounded row size");
    }
    Ok(())
}

pub fn check_business_history_query(query: &BusinessHistoryQuery) -> Result<(), StoreError> {
    check_history_scope(&query.scope)?;
    if query.limit == 0 || query.limit > MAX_BUSINESS_HISTORY_PAGE {
        return refused(format!(
            "business history page size must be between 1 and {MAX_BUSINESS_HISTORY_PAGE}"
        ));
    }
    if query
        .from_unix_seconds
        .zip(query.to_unix_seconds)
        .is_some_and(|(from, to)| from > to)
    {
        return refused("business history time range is reversed");
    }
    if query
        .state
        .as_ref()
        .is_some_and(|state| state.len() > MAX_STORE_KEY_BYTES)
    {
        return refused("business history state is too long");
    }
    if query
        .identifier
        .as_ref()
        .is_some_and(|value| value.len() > MAX_STORE_KEY_BYTES)
    {
        return refused("business history identifier is too long");
    }
    Ok(())
}

pub fn check_registration_archive(record: &RegistrationArchiveRecord) -> Result<(), StoreError> {
    check_key(&record.operator_principal, "registration archive operator")?;
    if let Some(tenant_id) = &record.scope_tenant_id {
        check_key(tenant_id, "registration archive scope tenant")?;
    }
    check_key(&record.request_id, "registration archive request id")?;
    check_key(
        &record.application_id,
        "registration archive application id",
    )?;
    check_key(&record.key_id, "registration archive key id")?;
    if record.verifying_key.iter().all(|byte| *byte == 0) {
        return refused("registration archive verifying key is invalid");
    }
    if record.contact.is_empty() || record.contact.len() > 2048 || record.subjects.is_empty() {
        return refused("registration archive metadata is outside its bounds");
    }
    if record.filed_at_unix_seconds == 0
        || record.pending_expires_at_unix_seconds < record.filed_at_unix_seconds
        || record.retention_deadline_unix_seconds < record.filed_at_unix_seconds
    {
        return refused("registration archive timestamps are not ordered");
    }
    if record.provenance.as_str() != "atomic-operation" {
        return refused("registration archive provenance is unsupported");
    }
    if let Some(decision) = &record.decision {
        check_key(&decision.status, "registration archive status")?;
        check_key(
            &decision.decided_by_client_id,
            "registration archive decision actor",
        )?;
        check_key(
            &decision.operation_id,
            "registration archive decision operation",
        )?;
        if decision.decided_at_unix_seconds < record.filed_at_unix_seconds {
            return refused("registration archive decision predates filing");
        }
    }
    Ok(())
}

/// The gate every adapter applies before storing a subject session.
pub fn check_subject_session(record: &SubjectSessionRecord) -> Result<(), StoreError> {
    check_key(&record.operator_principal, "subject session operator")?;
    check_sha256_hex(&record.verifier, "subject session verifier")?;
    check_key(&record.family, "subject session family")?;
    check_key(&record.application_id, "subject session application id")?;
    check_bounded_text(
        &record.class,
        MAX_SUBJECT_SESSION_CLASS_BYTES,
        "subject session class",
    )?;
    if record.verifier_key_version == 0
        || record.verifier_key_version > MAX_SUBJECT_SESSION_VERIFIER_KEY_VERSION
    {
        return refused(format!(
            "subject session verifier key version must be 1..={MAX_SUBJECT_SESSION_VERIFIER_KEY_VERSION}"
        ));
    }
    if record.anchor.is_empty() || record.anchor.len() > MAX_SUBJECT_SESSION_ANCHOR_BYTES {
        return refused("subject session anchor is out of bounds");
    }
    if record.absolute_expires_at_unix_seconds <= record.issued_at_unix_seconds
        || record.absolute_expires_at_unix_seconds - record.issued_at_unix_seconds
            > MAX_SUBJECT_SESSION_LIFETIME_SECONDS
        || record.idle_timeout_seconds == 0
        || record.idle_timeout_seconds > MAX_SUBJECT_SESSION_LIFETIME_SECONDS
        || record.last_used_at_unix_seconds < record.issued_at_unix_seconds
        || record.absolute_expires_at_unix_seconds > i64::MAX as u64
    {
        return refused("subject session lifetime is out of bounds");
    }
    if let Some(reason) = &record.revocation_reason {
        check_subject_session_revocation_reason(reason)?;
    }
    if record.revoked_at_unix_seconds.is_some() != record.revocation_reason.is_some() {
        return refused("subject session revocation time and reason must appear together");
    }
    Ok(())
}

/// The gate every adapter applies to the reason a revocation writes.
pub fn check_subject_session_revocation_reason(reason: &str) -> Result<(), StoreError> {
    check_bounded_text(
        reason,
        MAX_SUBJECT_SESSION_REVOCATION_REASON_BYTES,
        "subject session revocation reason",
    )
}

fn check_bounded_text(value: &str, maximum: usize, label: &str) -> Result<(), StoreError> {
    if value.is_empty() || value.len() > maximum || value.contains('\0') {
        return refused(format!(
            "{label} must be nonempty, NUL-free and at most {maximum} bytes"
        ));
    }
    Ok(())
}

fn check_sha256_hex(value: &str, label: &str) -> Result<(), StoreError> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return refused(format!("{label} must be 64 lowercase hex characters"));
    }
    Ok(())
}

pub fn check_status_challenge(record: &StatusChallengeRecord) -> Result<(), StoreError> {
    check_key(&record.operator_principal, "status challenge operator")?;
    check_key(&record.challenge_id, "status challenge id")?;
    check_key(&record.application_id, "status challenge application id")?;
    check_key(&record.key_id, "status challenge key id")?;
    check_sha256(&record.nonce_digest, "status challenge nonce digest")?;
    if record.verifying_key.iter().all(|byte| *byte == 0) {
        return refused("status challenge verifying key is invalid");
    }
    if record.issued_at_unix_seconds == 0
        || record.expires_at_unix_seconds > i64::MAX as u64
        || record.expires_at_unix_seconds < record.issued_at_unix_seconds
        || record.expires_at_unix_seconds - record.issued_at_unix_seconds
            > STATUS_CHALLENGE_TTL_SECONDS
    {
        return refused("status challenge lifetime is outside its bounded window");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use crate::conformance::support::{history_event, workload};
    use crate::*;

    #[test]
    fn provenance_validators_reject_retired_backfill_rows() {
        let scope = workload(
            "client-provenance",
            "application-provenance",
            "tenant-provenance",
        );
        let mut event = history_event(
            "event-provenance",
            scope,
            200,
            BusinessEventKind::ClaimSubmitted,
        );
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

    /// A store that implements only the required reads: every legacy sealed-composite write
    /// falls through to the refusing defaults, so implementors may drop their legacy impls.
    struct ReadOnlyStore;

    impl ServiceStateStore for ReadOnlyStore {
        async fn get_service_snapshot(
            &self,
            _: &ratahq_engine::OperatorPrincipal,
        ) -> Result<Option<StoredServiceSnapshot>, StoreError> {
            Ok(None)
        }

        async fn get_operation(
            &self,
            _: &ratahq_engine::OperatorPrincipal,
            _: &OperationKey,
        ) -> Result<Option<OperationRecord>, StoreError> {
            Ok(None)
        }

        async fn get_operation_by_id(
            &self,
            _: &ratahq_engine::OperatorPrincipal,
            _: &str,
        ) -> Result<Option<OperationRecord>, StoreError> {
            Ok(None)
        }

        async fn business_history_detail(
            &self,
            _: &ratahq_engine::OperatorPrincipal,
            _: &HistoryScope,
            _: &str,
            _: u64,
        ) -> Result<Option<BusinessHistoryEvent>, StoreError> {
            Ok(None)
        }
    }

    #[tokio::test]
    async fn legacy_composite_writes_refuse_by_default() {
        let store = ReadOnlyStore;
        let operator = ratahq_engine::OperatorPrincipal::new("operator-default").unwrap();
        let snapshot = SealedServiceSnapshot {
            snapshot_bytes: b"head".to_vec(),
        };
        let operation = crate::conformance::support::operation("default", "default", 'a', 1);
        let write = ServiceOperationWrite {
            snapshot: &snapshot,
            expected: SnapshotRevision(1),
            operation: &operation,
            prune_before_unix_seconds: 0,
            records: &[],
            expected_record_count: 0,
        };
        let legacy = |error: &StoreError| {
            matches!(error, StoreError::Backend { reason }
                if reason.contains("legacy sealed composite write is not supported"))
        };
        assert!(legacy(
            &store
                .put_service_snapshot(&operator, &snapshot, None)
                .await
                .unwrap_err()
        ));
        assert!(legacy(
            &store
                .put_service_snapshot_and_operation(&operator, write)
                .await
                .unwrap_err()
        ));
        let history = crate::conformance::support::no_history();
        assert!(legacy(
            &store
                .put_service_snapshot_and_operation_with_history(&operator, write, &history)
                .await
                .unwrap_err()
        ));
    }
}
