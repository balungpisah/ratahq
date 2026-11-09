//! PostgreSQL adapter for the [`ratahq_store::Store`] contract.
//!
//! # Standing of this crate
//!
//! This is the locally verified PostgreSQL implementation of the authoritative Store contract.
//! It provides explicit migration/runtime separation, exact migration verification, bounded
//! runtime-readiness checks, revision fencing, and atomic service-state/operation publication.
//! Those are on-box guarantees, not production admission: deployment TLS/custody, availability,
//! performance, and review under the production admission policy still require real release
//! evidence. The owner-delegated AI profile permits review without external assurance.
//!
//! # Semantics
//!
//! The in-memory reference in `ratahq_store::memory` fixes the semantics. This adapter
//! reproduces them exactly and is tested against the same suite:
//!
//! - **Digest-keyed immutability.** Manifests and artifacts are keyed by their own content
//!   digest; snapshots by `(consumer, epoch)`. A second put of identical content is an
//!   idempotent no-op; different content under an existing key is
//!   [`StoreError::ImmutableConflict`]. Conflict is decided by reading the existing row and
//!   comparing, never by `ON CONFLICT DO UPDATE` — an upsert would silently destroy the
//!   very conflict the contract requires be reported.
//! - **Whole replacement for current state.** A roster put deletes and re-inserts the row
//!   inside one transaction. History is in the journal, not in the overwritten row. A
//!   complete sealed service snapshot is the sole operator revision authority, and its
//!   replacement is **fenced**: the caller states the revision it believes the row holds, the
//!   adapter compares that against the row read inside the same serializable transaction, and
//!   a mismatch is [`StoreError::RevisionConflict`] with nothing written — no row change and
//!   no journal append. Blind replace-whole is what let two writers clobber each other.
//! - **Sealed service bytes are opaque.** Complete snapshots are stored in `bytea` and are
//!   never parsed, decoded, or verified here. Reads fail closed on a corrupted row — the
//!   stored `sha256` witness must re-derive from the bytes — but authenticity is the sealed
//!   state's signatures' job, and verification belongs to the key holder, not this adapter.
//! - **Gapless append-only journal.** Sequences start at 1 with no holes; see
//!   [`migrations/0001_schema.sql`](../migrations) for why a PostgreSQL sequence is
//!   deliberately not used.
//! - **Nothing is validated away.** `manifest.verify_digest()`, `artifact.validate()`, and
//!   `artifact.verify_binding()` against the already-stored manifest run before any artifact row
//!   is written; a refusal produces [`StoreError::RecordRefused`] and no storage effect. Reads are
//!   fail-closed too: a stored row whose digest no longer re-derives is reported as
//!   [`StoreError::Backend`] rather than returned.
//!
//! # Projection parity tests
//!
//! `scripts/production-consumer/postgres-gate.sh` runs the adapter suite normally and with
//! `--cfg ratahq_test_projection_parity`. Only the opt-in test build runs the full-state
//! fresh/general projection oracle; ordinary debug and release builds keep the direct fast path.
//! Integration tests build this crate as a dependency, where `cfg(test)` is not set.
//!
//! # Transactions and retry
//!
//! Every mutating operation runs as one `SERIALIZABLE` transaction containing both the
//! table mutation and its journal append. SQLSTATE `40001` (serialization failure),
//! `40P01` (deadlock detected), and `23505` (unique violation, which under concurrent
//! inserts is the same "someone else got there first" signal) are classified as retryable,
//! except an operation-id collision, which refuses the insert. The *complete* attempt is
//! re-run, up to [`MAX_TRANSACTION_ATTEMPTS`] attempts, with a
//! small bounded backoff. A retry re-reads current state, so a genuine immutable conflict
//! still resolves to a conflict rather than being retried away. A database error raised before
//! `COMMIT` was sent — pool acquisition, `BEGIN`, any statement in the attempt, or retries
//! exhausted — maps to [`StoreError::NotCommitted`] carrying the driver's reason: the
//! transaction provably did not commit. Only a failure while awaiting `COMMIT` (other than a
//! definitive `40001`/`40P01` abort) maps to the ambiguous [`StoreError::Backend`].
//!
//! A [`StoreError::RevisionConflict`] is **not** in that classification and can never enter
//! the retry path: it is a decided outcome of the domain contract, raised by the attempt body
//! as a refusal rather than by the driver as a SQLSTATE, and the retry loop returns refusals
//! to the caller unchanged. Retrying one would re-read the same advanced revision and refuse
//! again — or worse, if it were treated as a serialization abort, it would invite exactly the
//! blind overwrite the fence exists to prevent.
//!
//! # The fence protects cooperative writers only — known gap
//!
//! The compare-and-set is correct for everything that goes through this adapter. It is not a
//! database-enforced invariant: `revision` and `lifecycle_revision` are ordinary mutable columns
//! with check constraints, and no trigger forces a direct content/history write to advance them.
//! Consequences, all real:
//!
//! - An operations tool that updates snapshot bytes directly without bumping `revision` leaves a
//!   service holding the old revision, whose next write can overwrite the intervening state.
//! - A delete-and-reinsert by another SQL writer can reuse an earlier snapshot revision, which
//!   is ABA: a stale expectation can match a row that is not the row it was taken from.
//! - A direct evidence-transition insert that does not advance `lifecycle_revision`, or a direct
//!   counter rewrite without the transition/delivery/journal tuple, bypasses the lifecycle fence.
//!   Service rebuild cross-checks refuse that divergence, but the serving role must still be the
//!   only cooperative writer.
//!
//! [`PostgresStore::check_runtime_readiness`] verifies that the serving role has only SELECT on
//! the migration ledger and the bounded DML its tables require, at table and column level
//! (including MAINTAIN), is a member of no other role, owns no object, does not
//! hold CREATE on the database, and can execute no function except the two
//! migration-defined SECURITY INVOKER functions in its schema and no SECURITY DEFINER function
//! outside the system catalog. Deployment must still ensure no
//! separate role or direct SQL tool writes these rows; the fence protects cooperative writers,
//! not a database owner that deliberately bypasses it.
//!
//! # Commit ambiguity and exact reconciliation
//!
//! If the connection is lost, cancelled, or errors **while awaiting `COMMIT`**, this
//! adapter surfaces [`StoreError::Backend`] and **the operation may or may not have applied**.
//! Failures before `COMMIT` is sent are not ambiguous and surface as
//! [`StoreError::NotCommitted`].
//! SQLx rollback-on-drop is not proof that a sent `COMMIT` did not land. The owning service
//! therefore performs exact snapshot and immutable-operation readback; a matching pair settles
//! success, a divergent pair conflicts, and unavailable observation poisons the process until
//! restart reloads durable truth. The adapter itself does not claim an external commit oracle.
//!
//! # Connection
//!
//! [`PostgresStore::migrate`] applies schema changes under deployment authority;
//! [`PostgresStore::connect_runtime`] never migrates and verifies exact embedded checksums.
//! [`PostgresStore::check_runtime_readiness`] additionally proves a writable primary and the
//! minimal current-schema runtime DML grants while requiring the migration ledger to be
//! SELECT-only. No default or fallback database is embedded. Every pool bounds connection
//! acquisition. Serving and writer pools also bound every session (`statement_timeout`,
//! `lock_timeout`, `idle_in_transaction_session_timeout`); migration pools do not. A session
//! timeout (SQLSTATE 57014, 55P03 or 25P03) is not retried by the adapter; inside a write
//! transaction it is raised before `COMMIT` and so is [`StoreError::NotCommitted`].
//!
//! A runtime store holds two pools built from the same options: a serving pool for concurrent
//! reads and a small writer pool for mutating transactions, mutation pre-read probes,
//! snapshot/receipt readback, and public registration status writes. Serving-pool
//! saturation cannot consume writer connections; writer-side users still compete.
//!
//! # Internal layout
//!
//! The composed [`Store`](ratahq_store::Store) contract is implemented through its four
//! domain traits, each delegating to private, concern-local implementations:
//! `service_operations` owns the atomic commit stages; `contribution`, `evidence`, `registry`,
//! `business_history`, `registration`, and `journal` own their entity SQL and row mapping.
//! `connection` owns pools, migrations, and readiness; `transaction` owns complete-attempt retry
//! and commit-error classification; `rows` contains shared decoding and integrity helpers.

mod business_history;
mod connection;
mod contribution;
mod evidence;
mod journal;
mod projection_commit;
mod registration;
mod registry;
mod rows;
mod service_operations;
mod subject_sessions;
mod transaction;

#[cfg(test)]
mod tests;

use crate::connection::{
    PoolPurpose, audit_runtime_pool, connect_pool, probe_writable_primary, run_migrations,
    verify_runtime_migrations,
};
use ratahq_engine::{
    ExecutionArtifact, FirstPartyControlRoster, MechanismManifest, ObservationSnapshot,
    OperatorPrincipal,
};
use ratahq_store::{
    AtomicServiceOperationOutcome, BusinessHistoryEvent, BusinessHistoryPage, BusinessHistoryQuery,
    BusinessHistoryWrite, ContributionChainHead, ContributionLedgerStore,
    ContributionProjectionPage, ContributionProjectionQuery, ContributionRecordKind,
    EngineArtifactStore, EvidenceDeliveryKey, EvidenceErasureRequest, EvidencePutOutcome,
    EvidenceRecordEnvelope, EvidenceTransitionEnvelope, EvidenceV2Store, JournalRecord,
    OperationKey, OperationRecord, RegistrationArchiveRecord, SealedContinuityRoster,
    SealedServiceSnapshot, ServiceOperationWrite, ServiceStateStore, SnapshotRevision,
    StatusChallengeRecord, StoreError, StoredContinuityRoster, StoredContributionRecord,
    StoredEvidenceRecord, StoredEvidenceRecordCoordinate, StoredEvidenceTransition,
    StoredEvidenceTransitionCoordinate, StoredServiceSnapshot, TenantJournalRecord,
};
use sqlx::postgres::PgConnectOptions;
use sqlx::postgres::PgPool;
use std::collections::BTreeMap;
use std::str::FromStr;

/// Bounded number of attempts for one mutating operation. The first attempt is included, so
/// this is one attempt plus four retries.
pub const MAX_TRANSACTION_ATTEMPTS: u32 = 5;

/// PostgreSQL-backed implementation of [`Store`](ratahq_store::Store).
///
/// Two pools share one set of connect options (same server, role, TLS and session bounds):
/// `pool` serves concurrent lock-free reads. `writer` serves mutating transactions,
/// mutation pre-read probes, snapshot/receipt readback, and public registration status
/// writes. A writer-routed handle shares these same connections and database identity,
/// not a separate pool. Serving saturation cannot consume writer capacity, but writer
/// users can still queue behind each other within the acquire timeout.
#[derive(Clone, Debug)]
pub struct PostgresStore {
    pool: PgPool,
    writer: PgPool,
}

impl PostgresStore {
    /// Connect to the operator-supplied PostgreSQL URL and run the embedded migrations.
    ///
    /// The URL is the operator's entire choice of server, database, schema, role, and TLS
    /// posture. This crate embeds no default and never falls back to a local database.
    pub async fn connect(url: &str) -> Result<Self, StoreError> {
        let options = PgConnectOptions::from_str(url).map_err(|error| StoreError::Backend {
            reason: format!("postgres url rejected: {error}"),
        })?;
        Self::connect_with_options(options).await
    }

    /// Apply the embedded migration set and close the database pool without constructing a
    /// serving store. Deployment can grant this one-shot process DDL while keeping the runtime
    /// role limited to DML.
    pub async fn migrate(url: &str) -> Result<(), StoreError> {
        let options = PgConnectOptions::from_str(url).map_err(|error| StoreError::Backend {
            reason: format!("postgres url rejected: {error}"),
        })?;
        Self::migrate_with_options(options).await
    }

    pub async fn migrate_with_options(options: PgConnectOptions) -> Result<(), StoreError> {
        let pool = connect_pool(options, PoolPurpose::Migration).await?;
        let result = run_migrations(&pool).await;
        pool.close().await;
        result
    }

    /// Connect for normal serving without issuing any schema-changing statement. Startup
    /// verifies the exact embedded migration versions and checksums first, so an empty, stale,
    /// modified, or newer schema refuses rather than failing later on an arbitrary request.
    pub async fn connect_runtime(url: &str) -> Result<Self, StoreError> {
        let options = PgConnectOptions::from_str(url).map_err(|error| StoreError::Backend {
            reason: format!("postgres url rejected: {error}"),
        })?;
        Self::connect_runtime_with_options(options).await
    }

    pub async fn connect_runtime_with_options(
        options: PgConnectOptions,
    ) -> Result<Self, StoreError> {
        let store = Self::connect_serving_pools(options).await?;
        if let Err(error) = verify_runtime_migrations(&store.pool).await {
            store.close().await;
            return Err(error);
        }
        Ok(store)
    }

    /// Connect using explicit SQLx connect options, then run the embedded migrations.
    ///
    /// This exists for callers that must set connection options a URL cannot carry
    /// conveniently — principally tests, which pin a per-run `search_path`. It leaks the
    /// SQLx type deliberately rather than reimplementing a URL parser.
    pub async fn connect_with_options(options: PgConnectOptions) -> Result<Self, StoreError> {
        Self::migrate_with_options(options.clone()).await?;
        Self::connect_serving_pools(options).await
    }

    /// Build the serving read pool and the dedicated writer pool from identical options.
    async fn connect_serving_pools(options: PgConnectOptions) -> Result<Self, StoreError> {
        let pool = connect_pool(options.clone(), PoolPurpose::Serving).await?;
        match connect_pool(options, PoolPurpose::Writer).await {
            Ok(writer) => Ok(Self { pool, writer }),
            Err(error) => {
                pool.close().await;
                Err(error)
            }
        }
    }

    /// Close both pools, waiting for checked-out connections to be returned. This waits on the
    /// server; callers that must exit on a deadline bound it themselves.
    pub async fn close(&self) {
        self.pool.close().await;
        self.writer.close().await;
    }

    /// Verify that this already-migrated runtime connection is attached to a writable primary
    /// with exactly the table privileges used by the supported Store path. The probe performs
    /// no domain writes and explicitly rolls its read-only metadata transaction back.
    ///
    /// The full audit runs over both the serving (read) pool and the dedicated writer pool, so
    /// neither pool can reach a session whose posture differs from the one verified. It costs
    /// hundreds of catalog round trips: run it at startup, and use
    /// [`Self::check_runtime_liveness`] for periodic probes.
    pub async fn check_runtime_readiness(&self) -> Result<(), StoreError> {
        audit_runtime_pool(&self.pool).await?;
        audit_runtime_pool(&self.writer).await
    }

    /// Cheap periodic probe: one round trip per pool proving each can still acquire a session
    /// on a writable primary. It does not repeat the migration and least-privilege audit that
    /// [`Self::check_runtime_readiness`] performs once at startup.
    pub async fn check_runtime_liveness(&self) -> Result<(), StoreError> {
        probe_writable_primary(&self.pool).await?;
        probe_writable_primary(&self.writer).await
    }
}

impl EngineArtifactStore for PostgresStore {
    async fn put_roster(&self, roster: &FirstPartyControlRoster) -> Result<(), StoreError> {
        self.put_roster_impl(roster).await
    }

    async fn get_roster(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<FirstPartyControlRoster>, StoreError> {
        self.get_roster_impl(operator).await
    }

    async fn put_snapshot(&self, snapshot: &ObservationSnapshot) -> Result<(), StoreError> {
        self.put_snapshot_impl(snapshot).await
    }

    async fn get_snapshot(
        &self,
        consumer_id: &str,
        snapshot_epoch: &str,
    ) -> Result<Option<ObservationSnapshot>, StoreError> {
        self.get_snapshot_impl(consumer_id, snapshot_epoch).await
    }

    async fn put_manifest(&self, manifest: &MechanismManifest) -> Result<(), StoreError> {
        self.put_manifest_impl(manifest).await
    }

    async fn get_manifest(
        &self,
        mechanism_sha256: &str,
    ) -> Result<Option<MechanismManifest>, StoreError> {
        self.get_manifest_impl(mechanism_sha256).await
    }

    async fn put_artifact(&self, artifact: &ExecutionArtifact) -> Result<String, StoreError> {
        self.put_artifact_impl(artifact).await
    }

    async fn get_artifact(
        &self,
        artifact_sha256: &str,
    ) -> Result<Option<ExecutionArtifact>, StoreError> {
        self.get_artifact_impl(artifact_sha256).await
    }

    async fn journal(
        &self,
        after_sequence: u64,
        limit: usize,
    ) -> Result<Vec<JournalRecord>, StoreError> {
        self.journal_impl(after_sequence, limit).await
    }

    async fn journal_high_water(&self) -> Result<u64, StoreError> {
        self.journal_high_water_impl().await
    }

    async fn journal_head(&self) -> Result<u64, StoreError> {
        self.journal_head_impl().await
    }
}

impl ServiceStateStore for PostgresStore {
    async fn put_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedServiceSnapshot,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        self.put_service_snapshot_impl(operator, snapshot, expected)
            .await
    }

    async fn get_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<StoredServiceSnapshot>, StoreError> {
        self.get_service_snapshot_impl(operator).await
    }

    fn writer_routed(self: &std::sync::Arc<Self>) -> std::sync::Arc<Self> {
        // The serialized writer's own probes borrow the writer pool: a serving
        // read burst cannot then delay the commit-critical read it holds up.
        std::sync::Arc::new(Self {
            pool: self.writer.clone(),
            writer: self.writer.clone(),
        })
    }

    async fn put_service_snapshot_and_operation(
        &self,
        operator: &OperatorPrincipal,
        write: ServiceOperationWrite<'_>,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        self.put_service_snapshot_and_operation_impl(operator, write)
            .await
    }

    async fn put_service_snapshot_and_operation_with_history(
        &self,
        operator: &OperatorPrincipal,
        write: ServiceOperationWrite<'_>,
        history: &BusinessHistoryWrite,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        self.put_service_snapshot_and_operation_with_history_impl(operator, write, history)
            .await
    }

    async fn append_business_history(
        &self,
        operator: &OperatorPrincipal,
        events: &[BusinessHistoryEvent],
        retention_before_unix_seconds: u64,
    ) -> Result<(), StoreError> {
        self.append_business_history_impl(operator, events, retention_before_unix_seconds)
            .await
    }

    async fn list_operations_for_history_backfill(
        &self,
        operator: &OperatorPrincipal,
        after_created_at_unix_seconds: Option<u64>,
        after_operation_id: Option<&str>,
        limit: u16,
    ) -> Result<Vec<OperationRecord>, StoreError> {
        self.list_operations_for_history_backfill_impl(
            operator,
            after_created_at_unix_seconds,
            after_operation_id,
            limit,
        )
        .await
    }

    async fn business_history(
        &self,
        operator: &OperatorPrincipal,
        query: &BusinessHistoryQuery,
    ) -> Result<BusinessHistoryPage, StoreError> {
        self.business_history_impl(operator, query).await
    }

    async fn business_history_detail(
        &self,
        operator: &OperatorPrincipal,
        scope: &ratahq_store::HistoryScope,
        event_id: &str,
        retention_before_unix_seconds: u64,
    ) -> Result<Option<BusinessHistoryEvent>, StoreError> {
        self.business_history_detail_impl(operator, scope, event_id, retention_before_unix_seconds)
            .await
    }

    async fn get_registration_archive(
        &self,
        operator: &OperatorPrincipal,
        request_id: &str,
    ) -> Result<Option<RegistrationArchiveRecord>, StoreError> {
        self.get_registration_archive_impl(operator, request_id)
            .await
    }

    async fn registration_archives(
        &self,
        operator: &OperatorPrincipal,
        application_id: &str,
        key_id: &str,
        verifying_key: &[u8; 32],
    ) -> Result<Vec<RegistrationArchiveRecord>, StoreError> {
        self.registration_archives_impl(operator, application_id, key_id, verifying_key)
            .await
    }

    async fn put_registration_archive(
        &self,
        operator: &OperatorPrincipal,
        archive: &RegistrationArchiveRecord,
    ) -> Result<(), StoreError> {
        self.put_registration_archive_impl(operator, archive).await
    }

    async fn put_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge: &StatusChallengeRecord,
    ) -> Result<(), StoreError> {
        self.put_status_challenge_impl(operator, challenge).await
    }

    async fn consume_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge_id: &str,
        now_unix_seconds: u64,
    ) -> Result<Option<StatusChallengeRecord>, StoreError> {
        self.consume_status_challenge_impl(operator, challenge_id, now_unix_seconds)
            .await
    }

    async fn get_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge_id: &str,
    ) -> Result<Option<StatusChallengeRecord>, StoreError> {
        self.get_status_challenge_impl(operator, challenge_id).await
    }

    async fn put_subject_session(
        &self,
        operator: &OperatorPrincipal,
        session: &ratahq_store::SubjectSessionRecord,
    ) -> Result<(), StoreError> {
        self.put_subject_session_impl(operator, session).await
    }

    async fn get_subject_session(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
    ) -> Result<Option<ratahq_store::SubjectSessionRecord>, StoreError> {
        self.get_subject_session_impl(operator, verifier).await
    }

    async fn touch_subject_session(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
        last_used_at_unix_seconds: u64,
    ) -> Result<bool, StoreError> {
        self.touch_subject_session_impl(operator, verifier, last_used_at_unix_seconds)
            .await
    }

    async fn revoke_subject_session(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
        reason: &str,
        now_unix_seconds: u64,
    ) -> Result<bool, StoreError> {
        self.revoke_subject_session_impl(operator, verifier, reason, now_unix_seconds)
            .await
    }

    async fn revoke_subject_session_family(
        &self,
        operator: &OperatorPrincipal,
        family: &str,
        reason: &str,
        now_unix_seconds: u64,
    ) -> Result<u64, StoreError> {
        self.revoke_subject_session_family_impl(operator, family, reason, now_unix_seconds)
            .await
    }

    async fn purge_subject_sessions(
        &self,
        operator: &OperatorPrincipal,
        before_unix_seconds: u64,
    ) -> Result<u64, StoreError> {
        self.purge_subject_sessions_impl(operator, before_unix_seconds)
            .await
    }

    async fn get_operation(
        &self,
        operator: &OperatorPrincipal,
        key: &OperationKey,
    ) -> Result<Option<OperationRecord>, StoreError> {
        self.get_operation_impl(operator, key).await
    }

    async fn get_operation_by_id(
        &self,
        operator: &OperatorPrincipal,
        operation_id: &str,
    ) -> Result<Option<OperationRecord>, StoreError> {
        self.get_operation_by_id_impl(operator, operation_id).await
    }
}

impl ContributionLedgerStore for PostgresStore {
    async fn list_contribution_records(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Vec<StoredContributionRecord>, StoreError> {
        self.list_contribution_records_impl(operator).await
    }

    async fn contribution_chain_head(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<ContributionChainHead>, StoreError> {
        self.contribution_chain_head_impl(operator).await
    }

    async fn latest_contribution_record(
        &self,
        operator: &OperatorPrincipal,
        kind: ContributionRecordKind,
        record_key: &str,
    ) -> Result<Option<StoredContributionRecord>, StoreError> {
        self.latest_contribution_record_impl(operator, kind, record_key)
            .await
    }

    async fn first_contribution_record_in_scope(
        &self,
        operator: &OperatorPrincipal,
        kind: ContributionRecordKind,
        scope_key: &str,
    ) -> Result<Option<StoredContributionRecord>, StoreError> {
        self.first_contribution_record_in_scope_impl(operator, kind, scope_key)
            .await
    }

    async fn contribution_scope_claims(
        &self,
        operator: &OperatorPrincipal,
        scope_key: &str,
        limit: u16,
    ) -> Result<Vec<StoredContributionRecord>, StoreError> {
        self.contribution_scope_claims_impl(operator, scope_key, limit)
            .await
    }

    async fn contribution_projection(
        &self,
        operator: &OperatorPrincipal,
        query: &ContributionProjectionQuery,
    ) -> Result<ContributionProjectionPage, StoreError> {
        self.contribution_projection_impl(operator, query).await
    }
}

impl EvidenceV2Store for PostgresStore {
    async fn put_evidence_record(
        &self,
        envelope: &EvidenceRecordEnvelope,
    ) -> Result<EvidencePutOutcome, StoreError> {
        self.put_evidence_record_impl(envelope).await
    }

    async fn get_evidence_record(
        &self,
        tenant_id: &str,
        record_kind: &str,
        record_id: &str,
    ) -> Result<Option<StoredEvidenceRecord>, StoreError> {
        self.get_evidence_record_impl(tenant_id, record_kind, record_id)
            .await
    }

    async fn list_evidence_records(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceRecord>, StoreError> {
        self.list_evidence_records_impl(tenant_id).await
    }

    async fn list_evidence_record_coordinates(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceRecordCoordinate>, StoreError> {
        self.list_evidence_record_coordinates_impl(tenant_id).await
    }

    async fn put_evidence_transition(
        &self,
        envelope: &EvidenceTransitionEnvelope,
    ) -> Result<EvidencePutOutcome, StoreError> {
        self.put_evidence_transition_impl(envelope).await
    }

    async fn get_evidence_transition(
        &self,
        tenant_id: &str,
        transition_id: &str,
    ) -> Result<Option<StoredEvidenceTransition>, StoreError> {
        self.get_evidence_transition_impl(tenant_id, transition_id)
            .await
    }

    async fn list_evidence_transitions(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceTransition>, StoreError> {
        self.list_evidence_transitions_impl(tenant_id).await
    }

    async fn list_evidence_transition_coordinates(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceTransitionCoordinate>, StoreError> {
        self.list_evidence_transition_coordinates_impl(tenant_id)
            .await
    }

    async fn erase_evidence_record(
        &self,
        request: &EvidenceErasureRequest,
    ) -> Result<(), StoreError> {
        self.erase_evidence_record_impl(request).await
    }

    async fn get_evidence_delivery(
        &self,
        delivery: &EvidenceDeliveryKey,
    ) -> Result<Option<String>, StoreError> {
        self.get_evidence_delivery_impl(delivery).await
    }

    async fn list_evidence_deliveries(
        &self,
        tenant_id: &str,
    ) -> Result<BTreeMap<EvidenceDeliveryKey, String>, StoreError> {
        self.list_evidence_deliveries_impl(tenant_id).await
    }

    async fn put_continuity_roster(
        &self,
        tenant_id: &str,
        roster: &SealedContinuityRoster,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        self.put_continuity_roster_impl(tenant_id, roster, expected)
            .await
    }

    async fn get_continuity_roster(
        &self,
        tenant_id: &str,
    ) -> Result<Option<StoredContinuityRoster>, StoreError> {
        self.get_continuity_roster_impl(tenant_id).await
    }

    async fn tenant_journal(
        &self,
        tenant_id: &str,
        after_tenant_sequence: u64,
        limit: usize,
    ) -> Result<Vec<TenantJournalRecord>, StoreError> {
        self.tenant_journal_impl(tenant_id, after_tenant_sequence, limit)
            .await
    }

    async fn tenant_journal_high_water(&self, tenant_id: &str) -> Result<u64, StoreError> {
        self.tenant_journal_high_water_impl(tenant_id).await
    }

    async fn tenant_journal_head(&self, tenant_id: &str) -> Result<u64, StoreError> {
        self.tenant_journal_head_impl(tenant_id).await
    }
}
