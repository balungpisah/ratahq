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
//! (including PostgreSQL 17 MAINTAIN), is a member of no other role, owns no object, does not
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
//! reads and a small writer pool reserved for mutating transactions and the single writer's
//! snapshot/receipt reads, so read saturation cannot starve a write or its readback.

use std::{
    future::Future,
    pin::Pin,
    str::FromStr,
    sync::Arc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use ratahq_engine::{
    ExecutionArtifact, FirstPartyControlRoster, MechanismManifest, ObservationSnapshot,
    OperatorPrincipal,
};
use ratahq_store::{
    AtomicServiceOperationOutcome, BusinessHistoryEvent, BusinessHistoryPage, BusinessHistoryQuery,
    BusinessHistoryWrite, ContributionChainHead, ContributionProjectionCounts,
    ContributionProjectionFields, ContributionProjectionPage, ContributionProjectionQuery,
    ContributionProjectionState, ContributionRecordKind, ContributionRecordWrite,
    EvidenceDeliveryKey, EvidenceErasureRequest, EvidencePayload, EvidencePutOutcome,
    EvidenceRecordEnvelope, EvidenceTransitionEnvelope, JournalRecord,
    MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT, MAX_CONTRIBUTION_PROJECTION_PAGE_BYTES,
    MAX_EVIDENCE_LIFECYCLE_REVISION, MAX_JOURNAL_PAGE, MAX_OPERATION_PURGE_PER_COMMIT,
    OperationKey, OperationRecord, RegistrationArchiveRecord, SealedContinuityRoster,
    SealedServiceSnapshot, SnapshotRevision, StatusChallengeRecord, Store, StoreError, StoreEvent,
    StoredContinuityRoster, StoredContributionRecord, StoredEvidenceRecord,
    StoredEvidenceTransition, StoredServiceSnapshot, bytes_sha256, check_business_history_event,
    check_business_history_query, check_continuity_roster, check_contribution_projection_query,
    check_contribution_record, check_contribution_record_chain, check_contribution_record_key,
    check_evidence_delivery_key, check_evidence_erasure_request, check_evidence_record_envelope,
    check_evidence_transition_envelope, check_history_scope, check_operation, check_operation_key,
    check_registration_archive, check_sealed_service_snapshot, check_status_challenge,
    check_store_key, check_stored_contribution_record, content_sha256,
    contribution_chain_genesis_sha256, contribution_chain_step_sha256, contribution_record_sha256,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::Value;
use sqlx::{
    PgConnection, Row,
    postgres::{PgConnectOptions, PgPool, PgPoolOptions},
};

/// Bounded number of attempts for one mutating operation. The first attempt is included, so
/// this is one attempt plus four retries.
pub const MAX_TRANSACTION_ATTEMPTS: u32 = 5;

/// Backoff granularity between retried attempts. Deliberately small: the retryable classes
/// are short concurrency conflicts, not overload signals.
const RETRY_BACKOFF_STEP: Duration = Duration::from_millis(5);

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

/// The exact least-privilege DML matrix runtime readiness requires: every domain table the
/// migrator creates, with precisely the privileges the adapter's statements need and nothing
/// more. This is the single source the deployment template
/// (`deploy/sql/least-privilege.sql.example`) and the process gate mirror.
///
/// Contextual Passport v2 evidence: `evidence_records` is inserted and
/// UPDATEd for lifecycle-revision advancement and erasure (content nulled, tombstone written),
/// never deleted; `evidence_transitions` and `evidence_deliveries` are append-only;
/// `continuity_rosters` is replaced whole (DELETE then INSERT) under a `SELECT ... FOR UPDATE`
/// revision fence. PostgreSQL grants either row lock only with UPDATE privilege, exactly like the
/// service snapshot fence. Eligible memberships are insert/delete only: sequence lives on
/// `contribution_projection_current`, so Active/Disputed flips do not UPDATE ancestor rows.
const REQUIRED_TABLE_PRIVILEGES: &[(&str, &[&str])] = &[
    ("journal", &["SELECT", "INSERT"]),
    ("rosters", &["SELECT", "INSERT", "DELETE"]),
    ("snapshots", &["SELECT", "INSERT"]),
    ("manifests", &["SELECT", "INSERT"]),
    ("artifacts", &["SELECT", "INSERT"]),
    (
        "service_snapshots",
        &["SELECT", "INSERT", "UPDATE", "DELETE"],
    ),
    ("operations", &["SELECT", "INSERT", "UPDATE", "DELETE"]),
    ("contribution_records", &["SELECT", "INSERT"]),
    (
        "contribution_projection_current",
        &["SELECT", "INSERT", "UPDATE"],
    ),
    ("contribution_projection_partitions", &["SELECT", "INSERT"]),
    (
        "contribution_projection_counts",
        &["SELECT", "INSERT", "UPDATE", "DELETE"],
    ),
    (
        "contribution_projection_members",
        &["SELECT", "INSERT", "DELETE"],
    ),
    ("evidence_records", &["SELECT", "INSERT", "UPDATE"]),
    ("evidence_transitions", &["SELECT", "INSERT"]),
    ("evidence_deliveries", &["SELECT", "INSERT"]),
    (
        "continuity_rosters",
        &["SELECT", "INSERT", "UPDATE", "DELETE"],
    ),
    ("business_history", &["SELECT", "INSERT", "DELETE"]),
    (
        "registration_archives",
        &["SELECT", "INSERT", "UPDATE", "DELETE"],
    ),
    ("status_challenges", &["SELECT", "INSERT", "DELETE"]),
    (
        "business_history_high_water",
        &["SELECT", "INSERT", "UPDATE"],
    ),
];

/// PostgreSQL-backed implementation of [`Store`].
///
/// Two pools share one set of connect options (same server, role, TLS and session bounds):
/// `pool` serves concurrent lock-free reads, and `writer` is reserved for mutating
/// transactions and the reads a single writer needs to reconcile them (service snapshot and
/// operation-receipt readback). Up to 256 concurrent Passport reads can hold every serving
/// connection; without a reserved writer pool a write's `BEGIN` or its exact readback could
/// wait out the acquire bound behind them.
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

    /// Run one attempt inside a `SERIALIZABLE` transaction, retrying the complete attempt on
    /// a retryable SQLSTATE up to [`MAX_TRANSACTION_ATTEMPTS`] times.
    ///
    /// A driver failure is classified by where it happened. Before `COMMIT` is sent (pool
    /// acquisition, `BEGIN`, any statement in the attempt) the transaction cannot have
    /// committed, so it surfaces as [`StoreError::NotCommitted`]. A `COMMIT` answered with a
    /// serialization abort (`40001`/`40P01`) is likewise a definitive rollback. Any other
    /// failure while awaiting `COMMIT` stays the ambiguous [`StoreError::Backend`].
    async fn in_serializable_transaction<T, F>(&self, mut attempt: F) -> Result<T, StoreError>
    where
        F: FnMut(&mut PgConnection) -> AttemptFuture<'_, T> + Send,
        T: Send,
    {
        let mut attempts: u32 = 0;
        loop {
            attempts += 1;
            match self.try_once(&mut attempt).await {
                Ok(value) => return Ok(value),
                // A refusal is a decided outcome of the domain contract (conflict, refused
                // record, serialization). Retrying it would only produce it again.
                Err(AttemptError::Refused(error)) => return Err(error),
                Err(AttemptError::Sql(error)) => {
                    let retryable = is_retryable_sqlstate(sqlstate_of(&error).as_deref());
                    if retryable && attempts < MAX_TRANSACTION_ATTEMPTS {
                        tokio::time::sleep(RETRY_BACKOFF_STEP * attempts).await;
                        continue;
                    }
                    return Err(StoreError::NotCommitted {
                        reason: describe_sql_error(&error, attempts, retryable),
                    });
                }
                Err(AttemptError::Commit(error)) => {
                    let code = sqlstate_of(&error);
                    let aborted = is_commit_abort_sqlstate(code.as_deref());
                    if aborted && attempts < MAX_TRANSACTION_ATTEMPTS {
                        tokio::time::sleep(RETRY_BACKOFF_STEP * attempts).await;
                        continue;
                    }
                    let reason = format!(
                        "commit failed: {}",
                        describe_sql_error(&error, attempts, aborted)
                    );
                    return Err(if aborted {
                        StoreError::NotCommitted { reason }
                    } else {
                        StoreError::Backend { reason }
                    });
                }
            }
        }
    }

    async fn try_once<T, F>(&self, attempt: &mut F) -> Result<T, AttemptError>
    where
        F: FnMut(&mut PgConnection) -> AttemptFuture<'_, T> + Send,
        T: Send,
    {
        // The isolation level rides on BEGIN itself: one round trip, and the same guarantee as
        // a `SET TRANSACTION` issued as the transaction's first statement.
        let mut transaction = self
            .writer
            .begin_with("BEGIN ISOLATION LEVEL SERIALIZABLE")
            .await?;
        let value = attempt(&mut transaction).await?;
        // Failure here is the ambiguous case documented at the crate root: the transaction
        // may or may not have committed. Everything above failed before COMMIT was sent.
        transaction.commit().await.map_err(AttemptError::Commit)?;
        Ok(value)
    }
}

/// The complete migration, primary and least-privilege audit over one pool's sessions.
async fn audit_runtime_pool(pool: &PgPool) -> Result<(), StoreError> {
    verify_runtime_migrations(pool).await?;
    let mut transaction = pool.begin().await.map_err(readiness_error)?;
    let primary: bool = sqlx::query_scalar("SELECT NOT pg_is_in_recovery()")
        .fetch_one(&mut *transaction)
        .await
        .map_err(readiness_error)?;
    let writable: bool =
        sqlx::query_scalar("SELECT current_setting('transaction_read_only') = 'off'")
            .fetch_one(&mut *transaction)
            .await
            .map_err(readiness_error)?;
    if !primary || !writable {
        return Err(StoreError::Backend {
            reason: "runtime readiness refused: PostgreSQL endpoint is not a writable primary"
                .to_owned(),
        });
    }

    let forbidden_role_attributes: (bool, bool, bool, bool, bool) = sqlx::query_as(
        "SELECT rolsuper, rolcreatedb, rolcreaterole, rolreplication, rolbypassrls \
         FROM pg_roles WHERE rolname = current_user",
    )
    .fetch_one(&mut *transaction)
    .await
    .map_err(readiness_error)?;
    if forbidden_role_attributes.0
        || forbidden_role_attributes.1
        || forbidden_role_attributes.2
        || forbidden_role_attributes.3
        || forbidden_role_attributes.4
    {
        return Err(StoreError::Backend {
            reason:
                "runtime readiness refused: role has a forbidden PostgreSQL authority attribute"
                    .to_owned(),
        });
    }
    // Privilege functions only see what the login itself holds (or inherits). A NOINHERIT
    // member can still `SET ROLE` and act with another role's privileges, so any membership
    // refuses.
    let member_of_role: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_auth_members AS membership \
         JOIN pg_roles AS login ON login.oid = membership.member \
         WHERE login.rolname = current_user)",
    )
    .fetch_one(&mut *transaction)
    .await
    .map_err(readiness_error)?;
    if member_of_role {
        return Err(StoreError::Backend {
            reason: "runtime readiness refused: role is a member of another role".to_owned(),
        });
    }
    // TEMPORARY is revoked by the deployment grants (least-privilege.sql.example) but not
    // refused here: it grants no write over RataHQ data, and every fresh database (a restore
    // target included) grants it to PUBLIC by default.
    for privilege in ["CREATE"] {
        let granted: bool = sqlx::query_scalar(
            "SELECT has_database_privilege(current_user, current_database(), $1)",
        )
        .bind(privilege)
        .fetch_one(&mut *transaction)
        .await
        .map_err(readiness_error)?;
        if granted {
            return Err(StoreError::Backend {
                reason: format!("runtime readiness refused: database must not grant {privilege}"),
            });
        }
    }
    // An owner holds every privilege on what it owns regardless of grants. The owner
    // dependency catalog covers schemas, tables, functions and every other object in this
    // database, plus shared objects such as databases.
    let owns_objects: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_shdepend AS dependency \
         WHERE dependency.deptype = 'o' \
           AND dependency.refclassid = 'pg_authid'::regclass \
           AND dependency.refobjid = (SELECT oid FROM pg_roles WHERE rolname = current_user) \
           AND dependency.dbid IN (0, (SELECT oid FROM pg_database \
                                       WHERE datname = current_database())))",
    )
    .fetch_one(&mut *transaction)
    .await
    .map_err(readiness_error)?;
    if owns_objects {
        return Err(StoreError::Backend {
            reason: "runtime readiness refused: role owns database objects".to_owned(),
        });
    }
    // A SECURITY DEFINER function runs with its owner's privileges, so a PUBLIC-executable
    // one can rewrite the ledger although the runtime's own grants cannot. The migration's
    // functions are SECURITY INVOKER with PUBLIC execution revoked; the runtime may execute
    // exactly those two in its schema and no definer function anywhere outside the catalog.
    let unexpected_function: Option<String> = sqlx::query_scalar(
        "SELECT procedure.oid::regprocedure::text FROM pg_proc AS procedure \
         JOIN pg_namespace AS namespace ON namespace.oid = procedure.pronamespace \
         WHERE has_function_privilege(current_user, procedure.oid, 'EXECUTE') \
           AND ((procedure.prosecdef \
                 AND namespace.nspname NOT IN ('pg_catalog', 'information_schema')) \
                OR (namespace.nspname = current_schema() \
                    AND procedure.oid NOT IN ( \
                        'contribution_partition_id(text,text,text,text,text)'::regprocedure, \
                        'contribution_projection_apply(text,bigint,bigint)'::regprocedure))) \
         ORDER BY 1 LIMIT 1",
    )
    .fetch_optional(&mut *transaction)
    .await
    .map_err(readiness_error)?;
    if let Some(function) = unexpected_function {
        return Err(StoreError::Backend {
            reason: format!(
                "runtime readiness refused: role may execute unexpected function {function}"
            ),
        });
    }

    // PostgreSQL 17 added MAINTAIN (VACUUM, ANALYZE, REINDEX, REFRESH, CLUSTER, LOCK TABLE).
    let server_version: i32 =
        sqlx::query_scalar("SELECT current_setting('server_version_num')::int")
            .fetch_one(&mut *transaction)
            .await
            .map_err(readiness_error)?;
    let mut table_privileges = vec![
        "SELECT",
        "INSERT",
        "UPDATE",
        "DELETE",
        "TRUNCATE",
        "REFERENCES",
        "TRIGGER",
    ];
    if server_version >= 170_000 {
        table_privileges.push("MAINTAIN");
    }
    // Privileges PostgreSQL can also grant per column. `has_table_privilege` ignores column
    // grants, so `UPDATE (record_bytes)` on the ledger would otherwise pass the table check.
    const COLUMN_PRIVILEGES: &[&str] = &["SELECT", "INSERT", "UPDATE", "REFERENCES"];
    let schema_usage: bool =
        sqlx::query_scalar("SELECT has_schema_privilege(current_user, current_schema(), 'USAGE')")
            .fetch_one(&mut *transaction)
            .await
            .map_err(readiness_error)?;
    let schema_create: bool =
        sqlx::query_scalar("SELECT has_schema_privilege(current_user, current_schema(), 'CREATE')")
            .fetch_one(&mut *transaction)
            .await
            .map_err(readiness_error)?;
    if !schema_usage || schema_create {
        return Err(StoreError::Backend {
            reason: "runtime readiness refused: schema must grant USAGE without CREATE".to_owned(),
        });
    }
    for (table, privileges) in REQUIRED_TABLE_PRIVILEGES {
        let exists: bool = sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL")
            .bind(*table)
            .fetch_one(&mut *transaction)
            .await
            .map_err(readiness_error)?;
        if !exists {
            return Err(StoreError::Backend {
                reason: format!("runtime readiness refused: required table {table} is absent"),
            });
        }
        for privilege in &table_privileges {
            let granted: bool =
                sqlx::query_scalar("SELECT has_table_privilege(current_user, $1, $2)")
                    .bind(*table)
                    .bind(*privilege)
                    .fetch_one(&mut *transaction)
                    .await
                    .map_err(readiness_error)?;
            let required = privileges.contains(privilege);
            if granted != required {
                return Err(StoreError::Backend {
                    reason: if required {
                        format!("runtime readiness refused: missing {privilege} on {table}")
                    } else {
                        format!("runtime readiness refused: forbidden {privilege} on {table}")
                    },
                });
            }
            if !required
                && COLUMN_PRIVILEGES.contains(privilege)
                && has_any_column_privilege(&mut transaction, table, privilege).await?
            {
                return Err(StoreError::Backend {
                    reason: format!(
                        "runtime readiness refused: forbidden column {privilege} on {table}"
                    ),
                });
            }
        }
    }
    for function in [
        "contribution_partition_id(text,text,text,text,text)",
        "contribution_projection_apply(text,bigint,bigint)",
    ] {
        let executable: bool =
            sqlx::query_scalar("SELECT has_function_privilege(current_user, $1, 'EXECUTE')")
                .bind(function)
                .fetch_one(&mut *transaction)
                .await
                .map_err(readiness_error)?;
        if !executable {
            return Err(StoreError::Backend {
                reason: format!("runtime readiness refused: missing EXECUTE on {function}"),
            });
        }
    }
    let migrations_select: bool = sqlx::query_scalar(
        "SELECT has_table_privilege(current_user, '_sqlx_migrations', 'SELECT')",
    )
    .fetch_one(&mut *transaction)
    .await
    .map_err(readiness_error)?;
    let mut migrations_extra = false;
    for privilege in table_privileges
        .iter()
        .copied()
        .filter(|privilege| *privilege != "SELECT")
    {
        let granted: bool =
            sqlx::query_scalar("SELECT has_table_privilege(current_user, '_sqlx_migrations', $1)")
                .bind(privilege)
                .fetch_one(&mut *transaction)
                .await
                .map_err(readiness_error)?;
        migrations_extra |= granted;
        if COLUMN_PRIVILEGES.contains(&privilege) {
            migrations_extra |=
                has_any_column_privilege(&mut transaction, "_sqlx_migrations", privilege).await?;
        }
    }
    if !migrations_select || migrations_extra {
        return Err(StoreError::Backend {
            reason: "runtime readiness refused: migration ledger must be SELECT-only".to_owned(),
        });
    }
    transaction.rollback().await.map_err(readiness_error)?;
    Ok(())
}

/// One round trip proving the pool reaches a writable primary: not in recovery and not
/// defaulting sessions to read-only.
async fn probe_writable_primary(pool: &PgPool) -> Result<(), StoreError> {
    let writable: bool = sqlx::query_scalar(
        "SELECT NOT pg_is_in_recovery() AND current_setting('transaction_read_only') = 'off'",
    )
    .fetch_one(pool)
    .await
    .map_err(readiness_error)?;
    if writable {
        Ok(())
    } else {
        Err(StoreError::Backend {
            reason: "runtime liveness refused: PostgreSQL endpoint is not a writable primary"
                .to_owned(),
        })
    }
}

/// True when the current role holds `privilege` on `table` or on any of its columns.
async fn has_any_column_privilege(
    connection: &mut PgConnection,
    table: &str,
    privilege: &str,
) -> Result<bool, StoreError> {
    sqlx::query_scalar("SELECT has_any_column_privilege(current_user, $1, $2)")
        .bind(table)
        .bind(privilege)
        .fetch_one(connection)
        .await
        .map_err(readiness_error)
}

fn readiness_error(error: sqlx::Error) -> StoreError {
    StoreError::Backend {
        reason: format!("runtime readiness check failed: {error}"),
    }
}

/// Server-side bounds for every serving session, sent as startup options.
///
/// A dropped request future does not cancel its statement: SQLx pings the connection before
/// returning it to the pool, so it stays occupied until the server finishes. Without bounds a
/// `SELECT ... FOR UPDATE` blocked by another session waits forever while the owning service
/// holds its mutex. SQLSTATE 57014 (statement timeout), 55P03 (lock timeout) and 25P03
/// (idle-in-transaction timeout, which also terminates the session) are not in
/// [`is_retryable_sqlstate`], so each fails the operation closed without retry. Inside a write
/// transaction each is raised before `COMMIT`, so it surfaces as [`StoreError::NotCommitted`].
///
/// `statement_timeout` sits far above measured latency: the slowest recorded whole-request
/// p99 is 628.7 ms (Passport read, 1M-claim ledger, `passport-radix-1m.json`) and the worst
/// write under 48-way saturation peaked at 2.3 s end to end (PERSIST-07 `MEASUREMENT.md`).
/// Runtime row locks are held only by the single serving process, so a two-second wait is
/// already an anomaly. No store path leaves a transaction idle between statements.
const SERVING_SESSION_BOUNDS: [(&str, &str); 3] = [
    ("statement_timeout", "15s"),
    ("lock_timeout", "2s"),
    ("idle_in_transaction_session_timeout", "10s"),
];

/// Bound on waiting for a pooled connection (including establishing a new one), applied to
/// serving, writer and migration pools alike. Sixteen
/// connections at measured statement latency drain far faster; exhaustion by stuck sessions
/// refuses instead of queueing callers behind them.
const POOL_ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);

/// Serving and migration pool ceiling. Reads are lock-free SELECTs outside any
/// transaction, so additional connections add parallel read capacity without lock
/// interplay; writes serialize on the single owning-service mutex (one transaction at
/// a time) plus the periodic readiness probe. Sixteen is the measured middle: eight
/// shed reads at the 5 s acquire bound under 256-way debug saturation, while
/// thirty-two added PostgreSQL contention that slowed healthy mid-concurrency reads.
/// Revisit only with loopback A/B numbers, not by reasoning from the slot count.
const POOL_MAX_CONNECTIONS: u32 = 16;

/// Serving-pool connections opened eagerly at build. Kept far below the ceiling:
/// just enough that startup and the first burst never handshake inside a request.
const POOL_MIN_WARM_CONNECTIONS: u32 = 4;

/// Writer-pool ceiling. Writes serialize on the single owning-service mutex, so one
/// transaction is active at a time, and its exact readback polls two independent reads
/// concurrently. A failed transaction's connection does not come back at once: sqlx returns it
/// through a background ping with no timeout, so on a black-holed socket it stays checked out.
/// Three connections keep both readback reads served while that one is stuck, without
/// contending with the serving pool.
const WRITER_POOL_MAX_CONNECTIONS: u32 = 3;

/// Writer-pool connections opened eagerly at build, so the first write does not handshake.
const WRITER_POOL_MIN_WARM_CONNECTIONS: u32 = 1;

/// Whether a pool serves requests (bounded sessions) or only applies migrations. Migration DDL
/// runs once under deployment authority with the service stopped, and SQLx serialises migrators
/// on an advisory lock, so its sessions keep PostgreSQL's unbounded statement, lock and idle
/// defaults; only connection acquisition is bounded.
///
/// `Writer` pools carry exactly the serving session bounds and acquire timeout; they differ
/// only in size, and are reserved for mutations and their reconciliation reads.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PoolPurpose {
    Serving,
    Writer,
    Migration,
}

async fn connect_pool(
    options: PgConnectOptions,
    purpose: PoolPurpose,
) -> Result<PgPool, StoreError> {
    // Wide temporal covers can trigger LLVM compilation from cost estimates alone.
    // This OLTP pool uses bounded indexed probes, not JIT-worthy analytical scans.
    let mut options = options.options([("jit", "off")]);
    if purpose != PoolPurpose::Migration {
        options = options.options(SERVING_SESSION_BOUNDS);
    }
    // Serving pools open four connections at build so the first concurrent
    // burst after startup does not pay handshakes inside requests (measured
    // loopback: first 8-read burst median 66 ms cold vs 43 ms warmed over
    // eight alternating fresh servers). Migration pools stay lazy: one-shot
    // DDL under deployment authority gains nothing from idle connections.
    let (max_connections, min_connections) = match purpose {
        PoolPurpose::Serving => (POOL_MAX_CONNECTIONS, POOL_MIN_WARM_CONNECTIONS),
        PoolPurpose::Writer => (
            WRITER_POOL_MAX_CONNECTIONS,
            WRITER_POOL_MIN_WARM_CONNECTIONS,
        ),
        PoolPurpose::Migration => (POOL_MAX_CONNECTIONS, 0),
    };
    PgPoolOptions::new()
        .max_connections(max_connections)
        .min_connections(min_connections)
        .acquire_timeout(POOL_ACQUIRE_TIMEOUT)
        .connect_with(options)
        .await
        .map_err(|error| StoreError::Backend {
            reason: format!("postgres connection failed: {error}"),
        })
}

async fn run_migrations(pool: &PgPool) -> Result<(), StoreError> {
    MIGRATOR
        .run(pool)
        .await
        .map_err(|error| StoreError::Backend {
            reason: format!("migration failed: {error}"),
        })
}

async fn verify_runtime_migrations(pool: &PgPool) -> Result<(), StoreError> {
    let applied =
        sqlx::query("SELECT version, checksum, success FROM _sqlx_migrations ORDER BY version")
            .fetch_all(pool)
            .await
            .map_err(|error| StoreError::Backend {
                reason: format!("runtime migration verification failed: {error}"),
            })?;
    let expected: Vec<_> = MIGRATOR.iter().collect();
    if applied.len() != expected.len() {
        return Err(StoreError::Backend {
            reason: format!(
                "runtime migration verification failed: expected {} applied migrations, found {}",
                expected.len(),
                applied.len()
            ),
        });
    }
    for (row, migration) in applied.iter().zip(expected) {
        let version: i64 = row
            .try_get("version")
            .map_err(|error| StoreError::Backend {
                reason: format!("runtime migration version could not be read: {error}"),
            })?;
        let checksum: Vec<u8> = row
            .try_get("checksum")
            .map_err(|error| StoreError::Backend {
                reason: format!("runtime migration checksum could not be read: {error}"),
            })?;
        let success: bool = row
            .try_get("success")
            .map_err(|error| StoreError::Backend {
                reason: format!("runtime migration disposition could not be read: {error}"),
            })?;
        if version != migration.version
            || checksum.as_slice() != migration.checksum.as_ref()
            || !success
        {
            return Err(StoreError::Backend {
                reason: format!(
                    "runtime migration verification failed at version {version}: embedded version/checksum/success does not match"
                ),
            });
        }
    }
    Ok(())
}

/// Boxed future returned by one transaction attempt body.
type AttemptFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, AttemptError>> + Send + 'a>>;

/// Internal attempt outcome. Kept separate from [`StoreError`] so the retry classifier can
/// still see the SQLSTATE; refusals carry the already-decided contract error through
/// untouched.
enum AttemptError {
    Refused(StoreError),
    /// Failed before `COMMIT` was sent: the transaction provably did not commit.
    Sql(sqlx::Error),
    /// Failed while awaiting `COMMIT`: committed or not, unless the server answered with a
    /// definitive serialization abort.
    Commit(sqlx::Error),
}

impl From<sqlx::Error> for AttemptError {
    fn from(error: sqlx::Error) -> Self {
        Self::Sql(error)
    }
}

impl From<StoreError> for AttemptError {
    fn from(error: StoreError) -> Self {
        Self::Refused(error)
    }
}

fn sqlstate_of(error: &sqlx::Error) -> Option<String> {
    match error {
        sqlx::Error::Database(database) => database.code().map(|code| code.into_owned()),
        _ => None,
    }
}

/// Retry classification, per the persistence decision card.
///
/// - `40001` serialization failure and `40P01` deadlock detected are proven pre-commit
///   aborts: the transaction did not commit, so re-running the complete attempt is safe.
/// - `23505` unique violations not already classified at their write site mean a concurrent
///   insert won first. Re-running re-reads that row and resolves deterministically to an
///   idempotent success or immutable conflict. An operation-id collision is refused at insert.
///
/// Everything else — domain conflict, invalid input, connection loss, syntax, permissions —
/// is not a serialization retry.
fn is_retryable_sqlstate(code: Option<&str>) -> bool {
    matches!(code, Some("40001" | "40P01" | "23505"))
}

/// A `COMMIT` answered with one of these SQLSTATEs rolled the transaction back: PostgreSQL
/// raises serialization failures and deadlocks before the commit record is written. Every other
/// commit-time failure — lost connection, cancellation, a FATAL termination that may follow a
/// local commit — is ambiguous and never retried here.
fn is_commit_abort_sqlstate(code: Option<&str>) -> bool {
    matches!(code, Some("40001" | "40P01"))
}

fn describe_sql_error(error: &sqlx::Error, attempts: u32, retryable: bool) -> String {
    match (sqlstate_of(error), retryable) {
        (Some(code), true) => {
            format!("postgres error {code} still retryable after {attempts} attempts: {error}")
        }
        (Some(code), false) => format!("postgres error {code}: {error}"),
        (None, _) => format!("postgres error: {error}"),
    }
}

fn now_unix_seconds() -> Result<i64, StoreError> {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .map_err(|_| StoreError::Backend {
            reason: "system wall clock is before the Unix epoch".to_owned(),
        })?;
    i64::try_from(seconds).map_err(|_| StoreError::Backend {
        reason: "system wall clock is beyond the representable journal range".to_owned(),
    })
}

fn to_json<T: Serialize>(value: &T) -> Result<Value, StoreError> {
    serde_json::to_value(value).map_err(|error| StoreError::Serialization {
        reason: error.to_string(),
    })
}

/// Lock and return the durable per-operator history cursor fence.  It is separate from the
/// payload table so retention can erase every visible event without allowing a later append to
/// reuse an old cursor position.
async fn lock_business_history_high_water(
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

async fn persist_registration_archive(
    connection: &mut PgConnection,
    archive: &RegistrationArchiveRecord,
) -> Result<(), AttemptError> {
    let archive_json = to_json(archive)?;
    if archive.decision.is_none() {
        sqlx::query(
            "INSERT INTO registration_archives
             (operator_principal, request_id, application_id, key_id, verifying_key,
              scope_tenant_id, filed_at_unix_seconds, pending_expires_at_unix_seconds,
              retention_deadline_unix_seconds, archive)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)",
        )
        .bind(&archive.operator_principal)
        .bind(&archive.request_id)
        .bind(&archive.application_id)
        .bind(&archive.key_id)
        .bind(archive.verifying_key.as_slice())
        .bind(&archive.scope_tenant_id)
        .bind(i64::try_from(archive.filed_at_unix_seconds).map_err(|_| {
            AttemptError::Refused(StoreError::RecordRefused {
                reason: "registration archive filing time is not PostgreSQL-representable"
                    .to_owned(),
            })
        })?)
        .bind(
            i64::try_from(archive.pending_expires_at_unix_seconds).map_err(|_| {
                AttemptError::Refused(StoreError::RecordRefused {
                    reason: "registration archive expiry is not PostgreSQL-representable"
                        .to_owned(),
                })
            })?,
        )
        .bind(
            i64::try_from(archive.retention_deadline_unix_seconds).map_err(|_| {
                AttemptError::Refused(StoreError::RecordRefused {
                    reason: "registration archive retention is not PostgreSQL-representable"
                        .to_owned(),
                })
            })?,
        )
        .bind(archive_json)
        .execute(&mut *connection)
        .await
        .map_err(|error| {
            if error
                .as_database_error()
                .is_some_and(|database| database.is_unique_violation())
            {
                AttemptError::Refused(StoreError::IdempotencyConflict {
                    key: format!("{}:{}", archive.operator_principal, archive.request_id),
                })
            } else {
                AttemptError::from(error)
            }
        })?;
    } else {
        let expected_status = archive
            .decision
            .as_ref()
            .map(|decision| decision.status.as_str());
        let updated = sqlx::query(
            "UPDATE registration_archives SET archive = $3, scope_tenant_id = $4,
                    retention_deadline_unix_seconds = $5
             WHERE operator_principal = $1 AND request_id = $2 AND archive->>'decision' IS NULL",
        )
        .bind(&archive.operator_principal)
        .bind(&archive.request_id)
        .bind(archive_json)
        .bind(&archive.scope_tenant_id)
        .bind(
            i64::try_from(archive.retention_deadline_unix_seconds).map_err(|_| {
                AttemptError::Refused(StoreError::RecordRefused {
                    reason: "registration archive retention is not PostgreSQL-representable"
                        .to_owned(),
                })
            })?,
        )
        .execute(&mut *connection)
        .await?;
        if updated.rows_affected() != 1 {
            let existing = sqlx::query_scalar::<_, Value>(
                "SELECT archive FROM registration_archives
                 WHERE operator_principal = $1 AND request_id = $2",
            )
            .bind(&archive.operator_principal)
            .bind(&archive.request_id)
            .fetch_optional(&mut *connection)
            .await?;
            let existing = existing
                .map(|value| from_json::<RegistrationArchiveRecord>(value, "registration archive"))
                .transpose()
                .map_err(AttemptError::Refused)?;
            if existing
                .as_ref()
                .and_then(|record| record.decision.as_ref())
                .is_some_and(|decision| Some(decision.status.as_str()) == expected_status)
            {
                // A convergent re-decision records a new operation/history row while retaining
                // the original archive decision and provenance.
                return Ok(());
            }
            return Err(AttemptError::Refused(StoreError::RecordRefused {
                reason: "registration archive is missing its pending filing or already decided"
                    .to_owned(),
            }));
        }
    }
    Ok(())
}

fn from_json<T: DeserializeOwned>(content: Value, label: &str) -> Result<T, StoreError> {
    serde_json::from_value(content).map_err(|error| StoreError::Backend {
        reason: format!("stored {label} row does not deserialize: {error}"),
    })
}

/// Fail-closed read gate: a stored row whose content no longer re-derives to the digest it
/// was stored under is corruption, and corruption is reported, never returned.
fn verify_content_digest<T: Serialize>(
    value: &T,
    expected: &str,
    label: &str,
) -> Result<(), StoreError> {
    let recomputed = content_sha256(value)?;
    if recomputed == expected {
        Ok(())
    } else {
        Err(StoreError::Backend {
            reason: format!(
                "stored {label} row digest mismatch: expected {expected}, recomputed {recomputed}"
            ),
        })
    }
}

/// Fail-closed integrity gate for opaque `bytea` values. Unlike JSON records, these bytes
/// deliberately have no store-owned schema, but a digest witness still detects storage
/// corruption before the adapter returns them to the owning service.
fn verify_bytes_digest(bytes: &[u8], expected: &str, label: &str) -> Result<(), StoreError> {
    let recomputed = bytes_sha256(bytes);
    if recomputed == expected {
        Ok(())
    } else {
        Err(StoreError::Backend {
            reason: format!(
                "stored {label} bytes digest mismatch: expected {expected}, recomputed {recomputed}"
            ),
        })
    }
}

fn operation_row(
    row: &sqlx::postgres::PgRow,
    key: OperationKey,
) -> Result<OperationRecord, StoreError> {
    let result_bytes: Vec<u8> = row.try_get("result_bytes").map_err(read_failed)?;
    let result_sha256: String = row.try_get("result_sha256").map_err(read_failed)?;
    verify_bytes_digest(&result_bytes, &result_sha256, "operation result")?;
    let operation = OperationRecord {
        key,
        operation_id: row.try_get("operation_id").map_err(read_failed)?,
        semantic_fingerprint_sha256: row
            .try_get("semantic_fingerprint_sha256")
            .map_err(read_failed)?,
        created_at_unix_seconds: u64::try_from(
            row.try_get::<i64, _>("created_at_unix_seconds")
                .map_err(read_failed)?,
        )
        .map_err(|_| StoreError::Backend {
            reason: "stored operation creation time is negative".to_owned(),
        })?,
        result_bytes,
    };
    check_operation(&operation).map_err(|error| StoreError::Backend {
        reason: format!("stored operation row is invalid: {error}"),
    })?;
    Ok(operation)
}

fn contribution_kind_name(kind: ContributionRecordKind) -> &'static str {
    match kind {
        ContributionRecordKind::Claim => "claim",
        ContributionRecordKind::Event => "event",
    }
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

fn contribution_projection_state_name(state: ContributionProjectionState) -> &'static str {
    match state {
        ContributionProjectionState::Active => "active",
        ContributionProjectionState::Disputed => "disputed",
        ContributionProjectionState::Ineligible => "ineligible",
    }
}

/// Disjoint aligned radix16 cover of an inclusive u64 interval. u128 admits the exclusive
/// endpoint 2^64, including the root node without overflow. At most 466 nodes: the two
/// boundary paths contribute <=15 siblings at each of 15 depths, plus <=16 at their join.
/// No timestamp rounding, raw-row boundary scan, or signed-u64 narrowing is involved.
fn contribution_range_cover(start: u64, end: u64) -> (Vec<i16>, Vec<String>) {
    let mut cursor = u128::from(start);
    let exclusive_end = u128::from(end) + 1;
    let mut levels = Vec::new();
    let mut prefixes = Vec::new();
    while cursor < exclusive_end {
        let mut level = 0_i16;
        let mut width = 1_u128;
        while level < 16 && cursor % (width * 16) == 0 && width * 16 <= exclusive_end - cursor {
            level += 1;
            width *= 16;
        }
        levels.push(level);
        prefixes.push((cursor / width).to_string());
        cursor += width;
    }
    (levels, prefixes)
}

fn contribution_projection_fields(
    row: &sqlx::postgres::PgRow,
) -> Result<Option<ContributionProjectionFields>, StoreError> {
    let fields = (
        row.try_get::<Option<String>, _>("projection_grant_id")
            .map_err(read_failed)?,
        row.try_get::<Option<String>, _>("projection_purpose")
            .map_err(read_failed)?,
        row.try_get::<Option<String>, _>("projection_recipient")
            .map_err(read_failed)?,
        row.try_get::<Option<String>, _>("projection_consent_start")
            .map_err(read_failed)?,
        row.try_get::<Option<String>, _>("projection_consent_end")
            .map_err(read_failed)?,
        row.try_get::<Option<String>, _>("projection_activity_at")
            .map_err(read_failed)?,
        row.try_get::<Option<bool>, _>("projection_confidential")
            .map_err(read_failed)?,
        row.try_get::<Option<String>, _>("projection_signal_type")
            .map_err(read_failed)?,
        row.try_get::<Option<String>, _>("projection_state")
            .map_err(read_failed)?,
    );
    let (
        grant_id,
        purpose,
        recipient,
        consent_start,
        consent_end,
        activity_at,
        confidential,
        signal_type,
        state,
    ) = match fields {
        (None, None, None, None, None, None, None, None, None) => return Ok(None),
        (
            Some(grant_id),
            Some(purpose),
            Some(recipient),
            Some(consent_start),
            Some(consent_end),
            Some(activity_at),
            Some(confidential),
            Some(signal_type),
            Some(state),
        ) => (
            grant_id,
            purpose,
            recipient,
            consent_start,
            consent_end,
            activity_at,
            confidential,
            signal_type,
            state,
        ),
        _ => {
            return Err(StoreError::Backend {
                reason: "stored contribution projection is incomplete".to_owned(),
            });
        }
    };
    let timestamp = |value: &str| {
        value.parse::<u64>().map_err(|_| StoreError::Backend {
            reason: "stored contribution projection timestamp is invalid".to_owned(),
        })
    };
    let state = match state.as_str() {
        "active" => ContributionProjectionState::Active,
        "disputed" => ContributionProjectionState::Disputed,
        "ineligible" => ContributionProjectionState::Ineligible,
        _ => {
            return Err(StoreError::Backend {
                reason: "stored contribution projection state is invalid".to_owned(),
            });
        }
    };
    Ok(Some(ContributionProjectionFields {
        grant_id,
        purpose,
        recipient,
        consent_start: timestamp(&consent_start)?,
        consent_end: timestamp(&consent_end)?,
        activity_at: timestamp(&activity_at)?,
        confidential,
        signal_type,
        state,
    }))
}

fn contribution_row(row: &sqlx::postgres::PgRow) -> Result<StoredContributionRecord, StoreError> {
    let sequence = row.try_get::<i64, _>("sequence").map_err(read_failed)?;
    let sequence = u64::try_from(sequence)
        .ok()
        .filter(|sequence| *sequence > 0)
        .ok_or_else(|| StoreError::Backend {
            reason: "stored contribution sequence is not positive".to_owned(),
        })?;
    let kind = match row
        .try_get::<String, _>("kind")
        .map_err(read_failed)?
        .as_str()
    {
        "claim" => ContributionRecordKind::Claim,
        "event" => ContributionRecordKind::Event,
        _ => {
            return Err(StoreError::Backend {
                reason: "stored contribution kind is invalid".to_owned(),
            });
        }
    };
    let record = StoredContributionRecord {
        sequence,
        kind,
        record_key: row.try_get("record_key").map_err(read_failed)?,
        scope_key: row.try_get("scope_key").map_err(read_failed)?,
        record_bytes: row.try_get("record_bytes").map_err(read_failed)?,
        record_sha256: row.try_get("record_sha256").map_err(read_failed)?,
        chain_sha256: row.try_get("chain_sha256").map_err(read_failed)?,
        projection: contribution_projection_fields(row)?,
    };
    check_stored_contribution_record(&record)?;
    Ok(record)
}

/// Translate a journal page request into database bounds, or `None` when no row can match.
fn journal_bounds(after_sequence: u64, limit: usize) -> Option<(i64, i64)> {
    if limit == 0 {
        return None;
    }
    // No stored sequence can exceed `i64::MAX`, so an `after` at or above it excludes
    // everything rather than overflowing.
    let after = i64::try_from(after_sequence).ok()?;
    let limit = i64::try_from(limit.min(MAX_JOURNAL_PAGE)).unwrap_or(i64::MAX);
    Some((after, limit))
}

fn journal_row(row: &sqlx::postgres::PgRow) -> Result<JournalRecord, StoreError> {
    let sequence: i64 = row.try_get("sequence").map_err(read_failed)?;
    let recorded_at: i64 = row
        .try_get("recorded_at_unix_seconds")
        .map_err(read_failed)?;
    let event: Value = row.try_get("event").map_err(read_failed)?;
    Ok(JournalRecord {
        sequence: u64::try_from(sequence).map_err(|_| StoreError::Backend {
            reason: format!("journal row has non-positive sequence {sequence}"),
        })?,
        recorded_at_unix_seconds: u64::try_from(recorded_at).map_err(|_| StoreError::Backend {
            reason: format!("journal row has negative recorded_at {recorded_at}"),
        })?,
        event: from_json(event, "journal event")?,
    })
}

/// Widen a stored `BIGINT` revision to the contract's `u64`.
///
/// The schema constrains the column to `> 0`, so this only fails on a row that was written
/// around the CHECK — corruption, which is reported rather than returned.
fn revision_from_row(stored: i64) -> Result<SnapshotRevision, StoreError> {
    u64::try_from(stored)
        .map(SnapshotRevision)
        .map_err(|_| StoreError::Backend {
            reason: format!("stored revision is non-positive: {stored}"),
        })
}

/// Narrow a revision the adapter is about to write down to the column's `BIGINT`.
///
/// Unreachable in practice — see `migrations/0001_schema.sql` — but a
/// revision that cannot be represented is a refusal to write, never a silently wrapped value.
fn revision_for_row(revision: SnapshotRevision) -> Result<i64, StoreError> {
    i64::try_from(revision.0).map_err(|_| StoreError::Backend {
        reason: format!("revision {revision} is beyond the representable column range"),
    })
}

fn read_failed(error: sqlx::Error) -> StoreError {
    StoreError::Backend {
        reason: format!("postgres read failed: {error}"),
    }
}

/// Widen a stored v2 evidence key epoch to the contract's `u64`. The schema constrains
/// the column to `>= 0`, so this only fails on a row written around the CHECK —
/// corruption, which is reported rather than returned.
fn evidence_epoch_from_row(stored: i64) -> Result<u64, StoreError> {
    u64::try_from(stored).map_err(|_| StoreError::Backend {
        reason: format!("stored evidence key epoch is negative: {stored}"),
    })
}

/// Narrow a v2 evidence key epoch for storage. The contract gate already refuses epochs
/// beyond `i64::MAX`, but an unrepresentable value is a refusal to write, never a
/// silently wrapped one.
fn evidence_epoch_for_row(epoch: u64) -> Result<i64, AttemptError> {
    i64::try_from(epoch).map_err(|_| {
        AttemptError::Refused(StoreError::RecordRefused {
            reason: "evidence key epoch is not PostgreSQL-representable".to_owned(),
        })
    })
}

/// Widen a stored per-record lifecycle revision. The schema constrains this native BIGINT
/// to the range shared by both adapters.
fn evidence_lifecycle_revision_from_row(stored: i64) -> Result<u64, StoreError> {
    u64::try_from(stored).map_err(|_| StoreError::Backend {
        reason: format!("stored evidence lifecycle revision is negative: {stored}"),
    })
}

/// Narrow the next per-record lifecycle revision for the PostgreSQL row. The caller checks the
/// shared adapter ceiling before reaching this conversion.
fn evidence_lifecycle_revision_for_row(revision: u64) -> Result<i64, AttemptError> {
    i64::try_from(revision).map_err(|_| {
        AttemptError::Refused(StoreError::Backend {
            reason: format!(
                "evidence lifecycle revision {revision} is beyond the representable column range"
            ),
        })
    })
}

/// Rebuild the contract's stored-record view from one row, fail-closed: an available
/// payload whose digest no longer re-derives is corruption and is reported, never
/// returned; a tombstoned payload carries no re-derivable content by design.
fn evidence_record_row(row: &sqlx::postgres::PgRow) -> Result<StoredEvidenceRecord, StoreError> {
    let record_kind: String = row.try_get("record_kind").map_err(read_failed)?;
    let record_id: String = row.try_get("record_id").map_err(read_failed)?;
    let tenant_id: String = row.try_get("tenant_id").map_err(read_failed)?;
    let key_epoch: i64 = row.try_get("key_epoch").map_err(read_failed)?;
    let idempotency_key: String = row.try_get("idempotency_key").map_err(read_failed)?;
    let record_sha256: String = row.try_get("record_sha256").map_err(read_failed)?;
    let record_bytes: Option<Vec<u8>> = row.try_get("record_bytes").map_err(read_failed)?;
    let tombstone_bytes: Option<Vec<u8>> = row.try_get("tombstone_bytes").map_err(read_failed)?;
    let tombstone_sha256: Option<String> = row.try_get("tombstone_sha256").map_err(read_failed)?;
    let lifecycle_revision: i64 = row.try_get("lifecycle_revision").map_err(read_failed)?;
    let payload = match (record_bytes, tombstone_bytes, tombstone_sha256) {
        // Available content carries no tombstone witness: its presence would mean the row
        // was erased and then resurrected without going through `erase_evidence_record`.
        (Some(bytes), None, None) => {
            verify_bytes_digest(&bytes, &record_sha256, "evidence record")?;
            EvidencePayload::Available {
                record_bytes: bytes,
            }
        }
        // An erased payload is non-reconstructing by design, but its tombstone bytes still
        // carry a detached digest witness so storage corruption is caught on read, exactly
        // like the available content witness above.
        (None, Some(bytes), Some(witness)) => {
            verify_bytes_digest(&bytes, &witness, "evidence record tombstone")?;
            EvidencePayload::Erased {
                tombstone_bytes: bytes,
            }
        }
        _ => {
            return Err(StoreError::Backend {
                reason: format!(
                    "stored evidence record {record_kind}/{record_id} does not hold exactly \
                     one payload form with its matching witness"
                ),
            });
        }
    };
    let tombstone_witness = tombstone_witness(&payload);
    Ok(StoredEvidenceRecord {
        record_kind,
        record_id,
        record_sha256,
        delivery: EvidenceDeliveryKey {
            tenant_id,
            key_epoch: evidence_epoch_from_row(key_epoch)?,
            idempotency_key,
        },
        payload,
        lifecycle_revision: evidence_lifecycle_revision_from_row(lifecycle_revision)?,
        tombstone_sha256: tombstone_witness,
    })
}

/// The stored tombstone witness, present only on an erased payload. Read paths carry it so
/// the owning service can re-check the coupling; `evidence_record_row` has already failed
/// closed on a mismatch.
fn tombstone_witness(payload: &EvidencePayload) -> Option<String> {
    match payload {
        EvidencePayload::Available { .. } => None,
        EvidencePayload::Erased { tombstone_bytes } => Some(bytes_sha256(tombstone_bytes)),
    }
}

fn evidence_transition_row(
    row: &sqlx::postgres::PgRow,
) -> Result<StoredEvidenceTransition, StoreError> {
    let transition_id: String = row.try_get("transition_id").map_err(read_failed)?;
    let target_kind: String = row.try_get("target_kind").map_err(read_failed)?;
    let target_id: String = row.try_get("target_id").map_err(read_failed)?;
    let tenant_id: String = row.try_get("tenant_id").map_err(read_failed)?;
    let key_epoch: i64 = row.try_get("key_epoch").map_err(read_failed)?;
    let idempotency_key: String = row.try_get("idempotency_key").map_err(read_failed)?;
    let transition_sha256: String = row.try_get("transition_sha256").map_err(read_failed)?;
    let transition_bytes: Vec<u8> = row.try_get("transition_bytes").map_err(read_failed)?;
    verify_bytes_digest(&transition_bytes, &transition_sha256, "evidence transition")?;
    Ok(StoredEvidenceTransition {
        transition_id,
        target_kind,
        target_id,
        transition_sha256,
        delivery: EvidenceDeliveryKey {
            tenant_id,
            key_epoch: evidence_epoch_from_row(key_epoch)?,
            idempotency_key,
        },
        transition_bytes,
    })
}

/// Append one journal record with the next gapless sequence, inside the caller's
/// transaction. The maximum is read and the successor written in the same statement and the
/// same serializable transaction as the mutation being recorded, so either both are visible
/// or neither is.
async fn append_journal(
    connection: &mut PgConnection,
    recorded_at: i64,
    event: StoreEvent,
) -> Result<(), AttemptError> {
    let payload = to_json(&event)?;
    sqlx::query(
        r#"INSERT INTO journal ("sequence", recorded_at_unix_seconds, event)
           SELECT COALESCE(MAX("sequence"), 0) + 1, $1, $2 FROM journal"#,
    )
    .bind(recorded_at)
    .bind(payload)
    .execute(connection)
    .await?;
    Ok(())
}

impl Store for PostgresStore {
    async fn put_roster(&self, roster: &FirstPartyControlRoster) -> Result<(), StoreError> {
        let operator = roster.operator_principal.to_string();
        let digest = content_sha256(roster)?;
        let content = to_json(roster)?;
        let recorded_at = now_unix_seconds()?;

        self.in_serializable_transaction(move |connection| {
            let (operator, digest, content) = (operator.clone(), digest.clone(), content.clone());
            Box::pin(async move {
                // Whole replacement, not a merge: the previous row is removed outright.
                sqlx::query("DELETE FROM rosters WHERE operator_principal = $1")
                    .bind(&operator)
                    .execute(&mut *connection)
                    .await?;
                sqlx::query(
                    "INSERT INTO rosters (operator_principal, content, content_sha256) \
                     VALUES ($1, $2, $3)",
                )
                .bind(&operator)
                .bind(&content)
                .bind(&digest)
                .execute(&mut *connection)
                .await?;
                append_journal(
                    connection,
                    recorded_at,
                    StoreEvent::RosterReplaced {
                        operator_principal: operator,
                        roster_sha256: digest,
                    },
                )
                .await
            })
        })
        .await
    }

    async fn get_roster(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<FirstPartyControlRoster>, StoreError> {
        let row = sqlx::query(
            "SELECT content, content_sha256 FROM rosters WHERE operator_principal = $1",
        )
        .bind(operator.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let content: Value = row.try_get("content").map_err(read_failed)?;
        let digest: String = row.try_get("content_sha256").map_err(read_failed)?;
        let roster: FirstPartyControlRoster = from_json(content, "roster")?;
        verify_content_digest(&roster, &digest, "roster")?;
        Ok(Some(roster))
    }

    async fn put_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedServiceSnapshot,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        check_sealed_service_snapshot(snapshot)?;
        let operator = operator.to_string();
        let bytes = snapshot.snapshot_bytes.clone();
        let digest = bytes_sha256(&bytes);
        let recorded_at = now_unix_seconds()?;

        self.in_serializable_transaction(move |connection| {
            let (operator, bytes, digest) = (operator.clone(), bytes.clone(), digest.clone());
            Box::pin(async move {
                // Compare and replace inside one SERIALIZABLE transaction. An absent row
                // has no lock; concurrent inserts collide or SSI aborts, then retry observes
                // the winning revision and returns a conflict rather than clobbering it.
                let current: Option<i64> = sqlx::query_scalar(
                    "SELECT revision FROM service_snapshots \
                     WHERE operator_principal = $1 FOR UPDATE",
                )
                .bind(&operator)
                .fetch_optional(&mut *connection)
                .await?;
                let current = current.map(revision_from_row).transpose()?;
                if current != expected {
                    return Err(AttemptError::Refused(StoreError::RevisionConflict {
                        expected: expected.map(|revision| revision.0),
                        found: current.map(|revision| revision.0),
                    }));
                }
                let next = SnapshotRevision(match current {
                    Some(revision) => {
                        revision
                            .0
                            .checked_add(1)
                            .ok_or_else(|| StoreError::Backend {
                                reason: "service snapshot revision numbering is exhausted"
                                    .to_owned(),
                            })?
                    }
                    None => 1,
                });
                let next_column = revision_for_row(next)?;
                sqlx::query("DELETE FROM service_snapshots WHERE operator_principal = $1")
                    .bind(&operator)
                    .execute(&mut *connection)
                    .await?;
                sqlx::query(
                    "INSERT INTO service_snapshots \
                     (operator_principal, snapshot_bytes, snapshot_sha256, revision) \
                     VALUES ($1, $2, $3, $4)",
                )
                .bind(&operator)
                .bind(&bytes)
                .bind(&digest)
                .bind(next_column)
                .execute(&mut *connection)
                .await?;
                append_journal(
                    connection,
                    recorded_at,
                    StoreEvent::ServiceSnapshotReplaced {
                        operator_principal: operator,
                        service_snapshot_sha256: digest,
                    },
                )
                .await?;
                Ok(next)
            })
        })
        .await
    }

    async fn get_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<StoredServiceSnapshot>, StoreError> {
        // Writer pool: this is the single writer's start-up read and its exact readback after
        // an unacknowledged write, which must not queue behind concurrent Passport reads.
        let row = sqlx::query(
            "SELECT CASE WHEN octet_length(snapshot_bytes) <= $2 THEN snapshot_bytes END AS snapshot_bytes, \
             snapshot_sha256, revision FROM service_snapshots WHERE operator_principal = $1",
        )
        .bind(operator.as_str())
        .bind(ratahq_store::MAX_SERVICE_SNAPSHOT_BYTES as i64)
        .fetch_optional(&self.writer)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        // One MVCC statement: never transfer an oversized historical/corrupt row.
        let bytes: Option<Vec<u8>> = row.try_get("snapshot_bytes").map_err(read_failed)?;
        let bytes = bytes.ok_or_else(|| StoreError::RecordRefused {
            reason: "service snapshot exceeds the runtime capacity budget".to_owned(),
        })?;
        let digest: String = row.try_get("snapshot_sha256").map_err(read_failed)?;
        let revision: i64 = row.try_get("revision").map_err(read_failed)?;
        verify_bytes_digest(&bytes, &digest, "service snapshot")?;
        Ok(Some(StoredServiceSnapshot {
            snapshot: SealedServiceSnapshot {
                snapshot_bytes: bytes,
            },
            revision: revision_from_row(revision)?,
        }))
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
        let empty_history = BusinessHistoryWrite {
            events: Vec::new(),
            retention_before_unix_seconds: 0,
            registration_archive: None,
        };
        self.put_service_snapshot_and_operation_with_history(
            operator,
            snapshot,
            expected,
            operation,
            prune_before_unix_seconds,
            records,
            expected_record_count,
            &empty_history,
        )
        .await
    }

    async fn put_service_snapshot_and_operation_with_history(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedServiceSnapshot,
        expected: SnapshotRevision,
        operation: &OperationRecord,
        prune_before_unix_seconds: u64,
        records: &[ContributionRecordWrite],
        expected_record_count: u64,
        history: &BusinessHistoryWrite,
    ) -> Result<AtomicServiceOperationOutcome, StoreError> {
        check_sealed_service_snapshot(snapshot)?;
        check_operation(operation)?;
        for record in records {
            check_contribution_record(record)?;
        }
        if let Some(archive) = &history.registration_archive {
            check_registration_archive(archive)?;
        }
        for event in &history.events {
            check_business_history_event(event)?;
        }
        let records: Arc<[(ContributionRecordWrite, String)]> = records
            .iter()
            .map(|record| {
                (
                    record.clone(),
                    contribution_record_sha256(&record.record_bytes),
                )
            })
            .collect();
        let operator = operator.to_string();
        let bytes = snapshot.snapshot_bytes.clone();
        let snapshot_digest = bytes_sha256(&bytes);
        let operation = operation.clone();
        let result_digest = bytes_sha256(&operation.result_bytes);
        let history_events = history.events.clone();
        let history_retention_before = history.retention_before_unix_seconds;
        let registration_archive = history.registration_archive.clone();
        let cutoff =
            i64::try_from(prune_before_unix_seconds).map_err(|_| StoreError::RecordRefused {
                reason: "operation retention cutoff is not PostgreSQL-representable".to_owned(),
            })?;
        let purge_limit =
            i64::try_from(MAX_OPERATION_PURGE_PER_COMMIT).map_err(|_| StoreError::Backend {
                reason: "operation purge bound is not PostgreSQL-representable".to_owned(),
            })?;
        let recorded_at = now_unix_seconds()?;
        self.in_serializable_transaction(move |connection| {
            let operator = operator.clone();
            let bytes = bytes.clone();
            let snapshot_digest = snapshot_digest.clone();
            let operation = operation.clone();
            let result_digest = result_digest.clone();
            let records = records.clone();
            let history_events = history_events.clone();
            let registration_archive = registration_archive.clone();
            Box::pin(async move {
                let key = &operation.key;
                // One statement, one round trip, for the whole disposition read. The DELETE
                // releases an expired row for this key: it is past the replay horizon even
                // while the amortized purge has not reached it, so it neither replays nor
                // conflicts and the key binds fresh. Sibling WITH queries share one snapshot
                // and do not see that DELETE, so `existing` excludes expired rows itself —
                // the key is the primary key, so this is exactly the row a read after the
                // release would find. Operation disposition is still decided before the
                // revision fence, so a committed request stays retryable with its original
                // exact result even after unrelated operator state has advanced. The service
                // snapshot row lock serializes this operator's appends, including the empty
                // ledger. Do not lock contribution rows: FOR UPDATE would require UPDATE
                // privileges on the append-only table.
                let disposition = sqlx::query(
                    "WITH released AS ( \
                         DELETE FROM operations WHERE operator_principal = $1 AND client_id = $2 AND application_id = $3 \
                         AND tenant_id = $4 AND api_major = $5 AND operation_kind = $6 AND idempotency_key = $7 \
                         AND created_at_unix_seconds < $8), \
                     existing AS ( \
                         SELECT operation_id, semantic_fingerprint_sha256, created_at_unix_seconds, result_bytes, result_sha256 \
                         FROM operations WHERE operator_principal = $1 AND client_id = $2 AND application_id = $3 \
                         AND tenant_id = $4 AND api_major = $5 AND operation_kind = $6 AND idempotency_key = $7 \
                         AND created_at_unix_seconds >= $8 FOR UPDATE), \
                     current_revision AS ( \
                         SELECT revision FROM service_snapshots WHERE operator_principal = $1 FOR UPDATE), \
                     last_record AS ( \
                         SELECT sequence, kind, record_key, scope_key, record_bytes, record_sha256, chain_sha256, \
                         projection_grant_id, projection_purpose, projection_recipient, \
                         projection_consent_start::text AS projection_consent_start, \
                         projection_consent_end::text AS projection_consent_end, \
                         projection_activity_at::text AS projection_activity_at, \
                         projection_confidential, projection_signal_type, projection_state \
                         FROM contribution_records WHERE operator_principal = $1 ORDER BY sequence DESC LIMIT 1) \
                     SELECT existing.*, current_revision.revision, last_record.* FROM (SELECT) AS one \
                     LEFT JOIN existing ON TRUE LEFT JOIN current_revision ON TRUE LEFT JOIN last_record ON TRUE",
                )
                .bind(&operator)
                .bind(&key.client_id)
                .bind(&key.application_id)
                .bind(&key.tenant_id)
                .bind(&key.api_major)
                .bind(&key.operation_kind)
                .bind(&key.idempotency_key)
                .bind(cutoff)
                .fetch_one(&mut *connection)
                .await?;
                let current: Option<i64> = disposition.try_get("revision").map_err(read_failed)?;
                let current = current.map(revision_from_row).transpose()?;
                let existing_id: Option<String> =
                    disposition.try_get("operation_id").map_err(read_failed)?;
                if existing_id.is_some() {
                    let fingerprint: String = disposition.try_get("semantic_fingerprint_sha256").map_err(read_failed)?;
                    if fingerprint != operation.semantic_fingerprint_sha256 {
                        return Err(AttemptError::Refused(StoreError::IdempotencyConflict {
                            key: key.idempotency_key.clone(),
                        }));
                    }
                    let existing = operation_row(&disposition, key.clone())?;
                    let revision = current.ok_or_else(|| StoreError::Backend {
                        reason: "operation exists without an operator service revision".to_owned(),
                    })?;
                    return Ok(AtomicServiceOperationOutcome::Existing {
                        revision,
                        operation: Box::new(existing),
                    });
                }
                if current != Some(expected) {
                    return Err(AttemptError::Refused(StoreError::RevisionConflict {
                        expected: Some(expected.0),
                        found: current.map(|revision| revision.0),
                    }));
                }
                let last_sequence: Option<i64> = disposition.try_get("sequence").map_err(read_failed)?;
                let last = last_sequence
                    .map(|_| contribution_row(&disposition))
                    .transpose()?;
                let actual = last.as_ref().map_or(0, |row| row.sequence);
                let mut chain_head = last.map_or_else(contribution_chain_genesis_sha256, |row| row.chain_sha256);
                if actual != expected_record_count {
                    return Err(AttemptError::Refused(StoreError::RevisionConflict {
                        expected: Some(expected_record_count),
                        found: Some(actual),
                    }));
                }
                let next = SnapshotRevision(expected.0.checked_add(1).ok_or_else(|| StoreError::Backend {
                    reason: "service snapshot revision numbering is exhausted".to_owned(),
                })?);
                let auxiliary_purge_limit = i64::try_from(
                    ratahq_store::MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT,
                )
                .map_err(|_| StoreError::Backend {
                    reason: "auxiliary retention purge bound is not PostgreSQL-representable"
                        .to_owned(),
                })?;
                // Archives and challenges have logical expiry at the service boundary and this
                // bounded physical cleanup keeps the durable tables from growing forever.  The
                // ctid batches are part of this transaction, so a later refusal rolls them back.
                sqlx::query(
                    "DELETE FROM registration_archives WHERE ctid IN (
                         SELECT ctid FROM registration_archives
                         WHERE operator_principal = $1 AND retention_deadline_unix_seconds < $2
                         ORDER BY retention_deadline_unix_seconds, request_id LIMIT $3)",
                )
                .bind(&operator)
                .bind(recorded_at)
                .bind(auxiliary_purge_limit)
                .execute(&mut *connection)
                .await?;
                sqlx::query(
                    "DELETE FROM status_challenges WHERE ctid IN (
                         SELECT ctid FROM status_challenges
                         WHERE operator_principal = $1 AND expires_at_unix_seconds < $2
                         ORDER BY expires_at_unix_seconds, challenge_id LIMIT $3)",
                )
                .bind(&operator)
                .bind(recorded_at)
                .bind(auxiliary_purge_limit)
                .execute(&mut *connection)
                .await?;
                // Amortized retention, mirroring the in-memory reference: each commit
                // purges at most MAX_OPERATION_PURGE_PER_COMMIT expired rows, oldest
                // first via the retention index, so the first commit after a long idle
                // gap cannot turn the purge into an O(backlog) statement inside the
                // latency path. Later commits drain the remainder. The purge and the
                // snapshot replacement touch different tables and share one round trip;
                // the row exists and is locked (the fence above found it), so the
                // replacement is an in-place UPDATE of exactly that row.
                let replaced = sqlx::query(
                    "WITH purged AS ( \
                         DELETE FROM operations WHERE ctid IN ( \
                         SELECT ctid FROM operations \
                         WHERE operator_principal = $1 AND created_at_unix_seconds < $2 \
                         ORDER BY created_at_unix_seconds LIMIT $3)) \
                     UPDATE service_snapshots SET snapshot_bytes = $4, snapshot_sha256 = $5, revision = $6 \
                     WHERE operator_principal = $1",
                )
                .bind(&operator)
                .bind(cutoff)
                .bind(purge_limit)
                .bind(&bytes)
                .bind(&snapshot_digest)
                .bind(revision_for_row(next)?)
                .execute(&mut *connection)
                .await?;
                if replaced.rows_affected() != 1 {
                    return Err(AttemptError::Refused(StoreError::NotCommitted {
                        reason: format!(
                            "the locked service snapshot row was not replaced ({} rows)",
                            replaced.rows_affected()
                        ),
                    }));
                }
                // Identifier reuse does not wait for the amortized purge: probe the id
                // binding first, so an id whose only binding is expired rebinds on this
                // commit instead of tripping the unique index on a row a later commit
                // would purge. The unique-violation catch on the insert below stays as
                // the race backstop.
                let bound_created_at: Option<i64> = sqlx::query_scalar(
                    "SELECT created_at_unix_seconds FROM operations \
                     WHERE operator_principal = $1 AND operation_id = $2 FOR UPDATE",
                )
                .bind(&operator)
                .bind(&operation.operation_id)
                .fetch_optional(&mut *connection)
                .await?;
                if let Some(created_at) = bound_created_at {
                    if created_at >= cutoff {
                        return Err(AttemptError::Refused(StoreError::RecordRefused {
                            reason: "operation id is already bound to a different operation key"
                                .to_owned(),
                        }));
                    }
                    sqlx::query(
                        "DELETE FROM operations \
                         WHERE operator_principal = $1 AND operation_id = $2",
                    )
                    .bind(&operator)
                    .bind(&operation.operation_id)
                    .execute(&mut *connection)
                    .await?;
                }
                let created_at = i64::try_from(operation.created_at_unix_seconds).map_err(|_| StoreError::RecordRefused {
                    reason: "operation creation time is not PostgreSQL-representable".to_owned(),
                })?;
                let mut sequence = expected_record_count;
                let mut sequences = Vec::with_capacity(records.len());
                let mut chain_heads = Vec::with_capacity(records.len());
                for (record, digest) in records.iter() {
                    sequence = sequence.checked_add(1).ok_or_else(|| StoreError::Backend {
                        reason: "contribution record sequence numbering is exhausted".to_owned(),
                    })?;
                    sequences.push(i64::try_from(sequence).map_err(|_| StoreError::RecordRefused {
                        reason: "contribution record sequence is not PostgreSQL-representable".to_owned(),
                    })?);
                    chain_head = contribution_chain_step_sha256(
                        &chain_head, record.kind, &record.record_key, digest,
                    );
                    chain_heads.push(chain_head.clone());
                }
                // The operation row and, when there are any, the whole atomic ledger batch in
                // one round trip. The ledger insert reads the operation insert's RETURNING
                // row, so the operation row is written first, as before. Every version and
                // chain step is retained, including repeated claim keys.
                let inserted = if sequences.is_empty() {
                    sqlx::query(
                        "INSERT INTO operations (operator_principal, client_id, application_id, tenant_id, api_major, operation_kind, idempotency_key, operation_id, semantic_fingerprint_sha256, created_at_unix_seconds, result_bytes, result_sha256) \
                         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
                    )
                    .bind(&operator)
                    .bind(&key.client_id)
                    .bind(&key.application_id)
                    .bind(&key.tenant_id)
                    .bind(&key.api_major)
                    .bind(&key.operation_kind)
                    .bind(&key.idempotency_key)
                    .bind(&operation.operation_id)
                    .bind(&operation.semantic_fingerprint_sha256)
                    .bind(created_at)
                    .bind(&operation.result_bytes)
                    .bind(&result_digest)
                    .execute(&mut *connection)
                    .await
                } else {
                    sqlx::query(
                        r#"WITH operation AS (
                            INSERT INTO operations (operator_principal, client_id, application_id, tenant_id, api_major,
                                operation_kind, idempotency_key, operation_id, semantic_fingerprint_sha256,
                                created_at_unix_seconds, result_bytes, result_sha256)
                            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
                            RETURNING operator_principal)
                        INSERT INTO contribution_records
                            (operator_principal, sequence, kind, record_key, scope_key, record_bytes,
                             record_sha256, chain_sha256, projection_grant_id, projection_purpose,
                             projection_recipient, projection_consent_start, projection_consent_end,
                             projection_activity_at, projection_confidential, projection_signal_type, projection_state)
                        SELECT operation.operator_principal, sequence, kind, record_key, scope_key, record_bytes,
                            record_sha256, chain_sha256, grant_id, purpose, recipient,
                            consent_start::numeric, consent_end::numeric, activity_at::numeric,
                            confidential, signal_type, state
                        FROM operation, unnest($13::bigint[], $14::text[], $15::text[], $16::text[], $17::bytea[],
                            $18::text[], $19::text[], $20::text[], $21::text[], $22::text[],
                            $23::text[], $24::text[], $25::text[], $26::boolean[], $27::text[], $28::text[])
                        AS batch(sequence, kind, record_key, scope_key, record_bytes, record_sha256,
                            chain_sha256, grant_id, purpose, recipient, consent_start, consent_end,
                            activity_at, confidential, signal_type, state)"#,
                    )
                    .bind(&operator)
                    .bind(&key.client_id)
                    .bind(&key.application_id)
                    .bind(&key.tenant_id)
                    .bind(&key.api_major)
                    .bind(&key.operation_kind)
                    .bind(&key.idempotency_key)
                    .bind(&operation.operation_id)
                    .bind(&operation.semantic_fingerprint_sha256)
                    .bind(created_at)
                    .bind(&operation.result_bytes)
                    .bind(&result_digest)
                    .bind(&sequences)
                    .bind(records.iter().map(|(record, _)| contribution_kind_name(record.kind)).collect::<Vec<_>>())
                    .bind(records.iter().map(|(record, _)| record.record_key.as_str()).collect::<Vec<_>>())
                    .bind(records.iter().map(|(record, _)| record.scope_key.as_str()).collect::<Vec<_>>())
                    .bind(records.iter().map(|(record, _)| record.record_bytes.as_slice()).collect::<Vec<_>>())
                    .bind(records.iter().map(|(_, digest)| digest.as_str()).collect::<Vec<_>>())
                    .bind(&chain_heads)
                    .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| fields.grant_id.as_str())).collect::<Vec<_>>())
                    .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| fields.purpose.as_str())).collect::<Vec<_>>())
                    .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| fields.recipient.as_str())).collect::<Vec<_>>())
                    .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| fields.consent_start.to_string())).collect::<Vec<_>>())
                    .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| fields.consent_end.to_string())).collect::<Vec<_>>())
                    .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| fields.activity_at.to_string())).collect::<Vec<_>>())
                    .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| fields.confidential)).collect::<Vec<_>>())
                    .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| fields.signal_type.as_str())).collect::<Vec<_>>())
                    .bind(records.iter().map(|(record, _)| record.projection.as_ref().map(|fields| contribution_projection_state_name(fields.state))).collect::<Vec<_>>())
                    .execute(&mut *connection)
                    .await
                };
                let inserted = inserted.map_err(|error| {
                    if error.as_database_error().is_some_and(|database|
                        database.is_unique_violation() && database.constraint() == Some("operations_by_id")
                    ) {
                        AttemptError::Refused(StoreError::RecordRefused {
                            reason: "operation id is already bound to a different operation key".to_owned(),
                        })
                    } else {
                        AttemptError::from(error)
                    }
                })?;
                let expected_rows = u64::try_from(sequences.len().max(1)).unwrap_or(u64::MAX);
                if inserted.rows_affected() != expected_rows {
                    return Err(AttemptError::Refused(StoreError::NotCommitted {
                        reason: format!(
                            "the operation and ledger insert wrote {} rows, not {expected_rows}",
                            inserted.rows_affected()
                        ),
                    }));
                }
                if let Some(archive) = &registration_archive {
                    persist_registration_archive(&mut *connection, archive).await?;
                }
                if !history_events.is_empty() {
                    let mut position =
                        lock_business_history_high_water(&mut *connection, &operator).await?;
                    for source in &history_events {
                        position = position.checked_add(1).ok_or_else(|| {
                            AttemptError::Refused(StoreError::Backend {
                                reason: "business history position numbering is exhausted".to_owned(),
                            })
                        })?;
                        let mut persisted = source.clone();
                        persisted.event_position = u64::try_from(position).map_err(|_| {
                            AttemptError::Refused(StoreError::Backend {
                                reason: "business history position is not representable".to_owned(),
                            })
                        })?;
                        persisted.service_revision = next.0;
                        if persisted.coverage_revision == 0 {
                            persisted.coverage_revision = persisted.service_revision;
                        }
                        let event_json = to_json(&persisted)?;
                        let (scope_kind, scope_client_id, scope_application_id, scope_tenant_id) =
                            history_scope_columns(&source.scope);
                        sqlx::query(
                            "INSERT INTO business_history
                             (operator_principal, event_position, event_id, schema_version,
                              scope_kind, scope_client_id, scope_application_id, scope_tenant_id,
                              actor_client_id, event_kind, target_type, target_id, target_secondary_id,
                              operation_id, recorded_at_unix_seconds, result_state, summary, service_revision, event)
                             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19)",
                        )
                        .bind(&operator)
                        .bind(position)
                        .bind(&source.event_id)
                        .bind(i16::try_from(source.schema_version).map_err(|_| {
                            AttemptError::Refused(StoreError::RecordRefused {
                                reason: "business history schema version is not PostgreSQL-representable".to_owned(),
                            })
                        })?)
                        .bind(scope_kind)
                        .bind(scope_client_id)
                        .bind(scope_application_id)
                        .bind(scope_tenant_id)
                        .bind(&source.actor_client_id)
                        .bind(source.kind.as_str())
                        .bind(&source.target.resource_type)
                        .bind(&source.target.resource_id)
                        .bind(&source.target.secondary_id)
                        .bind(&source.operation_id)
                        .bind(i64::try_from(source.recorded_at_unix_seconds).map_err(|_| {
                            AttemptError::Refused(StoreError::RecordRefused {
                                reason: "business history recorded time is not PostgreSQL-representable".to_owned(),
                            })
                        })?)
                        .bind(&source.result_state)
                        .bind(to_json(&source.summary)?)
                        .bind(revision_for_row(next)?)
                        .bind(event_json)
                        .execute(&mut *connection)
                        .await
                        .map_err(|error| {
                            if error.as_database_error().is_some_and(|database| {
                                database.is_unique_violation()
                                    && database.constraint() == Some("business_history_event_id")
                            }) {
                                AttemptError::Refused(StoreError::IdempotencyConflict {
                                    key: source.event_id.clone(),
                                })
                            } else {
                                AttemptError::from(error)
                            }
                        })?;
                    }
                    update_business_history_high_water(&mut *connection, &operator, position)
                        .await?;
                    sqlx::query(
                        "DELETE FROM business_history WHERE ctid IN (
                           SELECT ctid FROM business_history
                           WHERE operator_principal = $1 AND recorded_at_unix_seconds < $2
                           ORDER BY recorded_at_unix_seconds, event_position
                           LIMIT $3)",
                    )
                    .bind(&operator)
                    .bind(i64::try_from(history_retention_before).map_err(|_| {
                        AttemptError::Refused(StoreError::RecordRefused {
                            reason: "business history retention cutoff is not PostgreSQL-representable".to_owned(),
                        })
                    })?)
                    .bind(i64::try_from(MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT).map_err(|_| {
                        AttemptError::Refused(StoreError::Backend {
                            reason: "business history purge bound is not PostgreSQL-representable".to_owned(),
                        })
                    })?)
                    .execute(&mut *connection)
                    .await?;
                }
                let event = to_json(&StoreEvent::ServiceSnapshotReplaced {
                    operator_principal: operator.clone(),
                    service_snapshot_sha256: snapshot_digest,
                })?;
                match (sequences.first(), sequences.last()) {
                    (Some(first), Some(last)) if records.iter().any(|(record, _)| record.projection.is_some()) => {
                        // The journal append rides with the projection update: a
                        // data-modifying WITH query always runs to completion, and it reads
                        // and extends the gapless sequence exactly as `append_journal` does.
                        // The function touches neither the journal nor any row read here.
                        sqlx::query(
                            r#"WITH appended AS (
                                INSERT INTO journal ("sequence", recorded_at_unix_seconds, event)
                                SELECT COALESCE(MAX("sequence"), 0) + 1, $4, $5 FROM journal)
                            SELECT contribution_projection_apply($1, $2, $3)"#,
                        )
                        .bind(&operator)
                        .bind(first)
                        .bind(last)
                        .bind(recorded_at)
                        .bind(event)
                        .execute(&mut *connection)
                        .await?;
                    }
                    _ => {
                        sqlx::query(
                            r#"INSERT INTO journal ("sequence", recorded_at_unix_seconds, event)
                               SELECT COALESCE(MAX("sequence"), 0) + 1, $1, $2 FROM journal"#,
                        )
                        .bind(recorded_at)
                        .bind(event)
                        .execute(&mut *connection)
                        .await?;
                    }
                }
                Ok(AtomicServiceOperationOutcome::Committed { revision: next })
            })
        })
        .await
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
                let mut position =
                    lock_business_history_high_water(&mut *connection, &operator).await?;
                let service_revision: i64 = sqlx::query_scalar(
                    "SELECT COALESCE(revision, 0) FROM service_snapshots WHERE operator_principal = $1",
                )
                .bind(&operator)
                .fetch_optional(&mut *connection)
                .await?
                .flatten()
                .unwrap_or(0);
                for source in &events {
                    position = position.checked_add(1).ok_or_else(|| {
                        AttemptError::Refused(StoreError::Backend {
                            reason: "business history position numbering is exhausted".to_owned(),
                        })
                    })?;
                    insert_business_history_row(
                        &mut *connection,
                        &operator,
                        position,
                        source,
                        service_revision,
                    )
                    .await?;
                }
                update_business_history_high_water(&mut *connection, &operator, position)
                    .await?;
                sqlx::query(
                    "DELETE FROM business_history WHERE ctid IN (
                       SELECT ctid FROM business_history
                       WHERE operator_principal = $1 AND recorded_at_unix_seconds < $2
                       ORDER BY recorded_at_unix_seconds, event_position
                       LIMIT $3)",
                )
                .bind(&operator)
                .bind(retention_before)
                .bind(i64::try_from(MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT).map_err(|_| {
                    StoreError::Backend {
                        reason: "business history purge bound is not PostgreSQL-representable".to_owned(),
                    }
                })?)
                .execute(&mut *connection)
                .await?;
                Ok(())
            })
        })
        .await
    }

    async fn list_operations_for_history_backfill(
        &self,
        operator: &OperatorPrincipal,
        after_created_at_unix_seconds: Option<u64>,
        after_operation_id: Option<&str>,
        limit: u16,
    ) -> Result<Vec<OperationRecord>, StoreError> {
        if limit == 0 || limit > ratahq_store::MAX_OPERATION_HISTORY_BACKFILL_PAGE {
            return Err(StoreError::RecordRefused {
                reason: "operation history backfill page is outside its bound".to_owned(),
            });
        }
        if after_operation_id.is_some() != after_created_at_unix_seconds.is_some() {
            return Err(StoreError::RecordRefused {
                reason: "operation history backfill cursor is incomplete".to_owned(),
            });
        }
        if let Some(operation_id) = after_operation_id {
            check_store_key(operation_id, "operation history backfill cursor")?;
        }
        let after_created_at = after_created_at_unix_seconds
            .map(|value| {
                i64::try_from(value).map_err(|_| StoreError::RecordRefused {
                    reason: "operation history backfill cursor is not PostgreSQL-representable"
                        .to_owned(),
                })
            })
            .transpose()?;
        let rows = sqlx::query(
            "SELECT client_id, application_id, tenant_id, api_major, operation_kind,
                    idempotency_key, operation_id, semantic_fingerprint_sha256,
                    created_at_unix_seconds, result_bytes, result_sha256
             FROM operations
             WHERE operator_principal = $1
               AND ($2::bigint IS NULL OR created_at_unix_seconds > $2
                    OR (created_at_unix_seconds = $2 AND operation_id > $3))
             ORDER BY created_at_unix_seconds, operation_id
             LIMIT $4",
        )
        .bind(operator.as_str())
        .bind(after_created_at)
        .bind(after_operation_id)
        .bind(i64::from(limit))
        .fetch_all(&self.pool)
        .await
        .map_err(read_failed)?;
        rows.into_iter()
            .map(|row| {
                let key = OperationKey {
                    client_id: row.try_get("client_id").map_err(read_failed)?,
                    application_id: row.try_get("application_id").map_err(read_failed)?,
                    tenant_id: row.try_get("tenant_id").map_err(read_failed)?,
                    api_major: row.try_get("api_major").map_err(read_failed)?,
                    operation_kind: row.try_get("operation_kind").map_err(read_failed)?,
                    idempotency_key: row.try_get("idempotency_key").map_err(read_failed)?,
                };
                operation_row(&row, key)
            })
            .collect()
    }

    async fn business_history(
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
            None => sqlx::query_scalar::<_, Option<i64>>(
                "SELECT revision FROM service_snapshots WHERE operator_principal = $1",
            )
            .bind(&operator_name)
            .fetch_one(&self.pool)
            .await
            .map_err(read_failed)?
            .map(revision_from_row)
            .transpose()?
            .map(|revision| revision.0)
            .unwrap_or(0),
        };
        let after = query.cursor_position.unwrap_or(0);
        let kind = query.kind.map(|value| value.as_str());
        let state = query.state.as_deref();
        let identifier = query
            .identifier
            .as_deref()
            .map(|value| format!("%{value}%"));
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
               AND ($12::text IS NULL OR event_id LIKE $12 OR target_id LIKE $12 OR target_secondary_id LIKE $12
                    OR summary->>'idempotency_key' LIKE $12)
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
            .bind(identifier.as_deref())
            .bind(i64::from(query.limit) + 1);
        let rows = statement.fetch_all(&self.pool).await.map_err(read_failed)?;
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

    async fn business_history_detail(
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
        let row = sqlx::query(
            "SELECT event_position, service_revision, recorded_at_unix_seconds, event
             FROM business_history
             WHERE operator_principal = $1 AND event_id = $2
               AND recorded_at_unix_seconds >= $3",
        )
        .bind(operator.as_str())
        .bind(event_id)
        .bind(retention_before)
        .fetch_optional(&self.pool)
        .await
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

    async fn registration_archives(
        &self,
        operator: &OperatorPrincipal,
        application_id: &str,
        key_id: &str,
        verifying_key: &[u8; 32],
    ) -> Result<Vec<RegistrationArchiveRecord>, StoreError> {
        check_store_key(application_id, "registration archive application id")?;
        check_store_key(key_id, "registration archive key id")?;
        let rows = sqlx::query(
            "SELECT archive FROM registration_archives
             WHERE operator_principal = $1 AND application_id = $2 AND key_id = $3
               AND verifying_key = $4
             ORDER BY filed_at_unix_seconds, request_id",
        )
        .bind(operator.as_str())
        .bind(application_id)
        .bind(key_id)
        .bind(verifying_key.as_slice())
        .fetch_all(&self.pool)
        .await
        .map_err(read_failed)?;
        rows.into_iter()
            .map(|row| {
                let archive: RegistrationArchiveRecord = from_json(
                    row.try_get("archive").map_err(read_failed)?,
                    "registration archive",
                )?;
                check_registration_archive(&archive)?;
                Ok(archive)
            })
            .collect()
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
        let archive_json = to_json(archive)?;
        let expected_json = archive_json.clone();
        let result = sqlx::query(
            "INSERT INTO registration_archives
             (operator_principal, request_id, application_id, key_id, verifying_key,
              scope_tenant_id, filed_at_unix_seconds, pending_expires_at_unix_seconds,
              retention_deadline_unix_seconds, archive)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)
             ON CONFLICT (operator_principal, request_id) DO NOTHING",
        )
        .bind(&archive.operator_principal)
        .bind(&archive.request_id)
        .bind(&archive.application_id)
        .bind(&archive.key_id)
        .bind(archive.verifying_key.as_slice())
        .bind(&archive.scope_tenant_id)
        .bind(i64::try_from(archive.filed_at_unix_seconds).map_err(|_| {
            StoreError::RecordRefused {
                reason: "registration archive filing time is not PostgreSQL-representable"
                    .to_owned(),
            }
        })?)
        .bind(
            i64::try_from(archive.pending_expires_at_unix_seconds).map_err(|_| {
                StoreError::RecordRefused {
                    reason: "registration archive expiry is not PostgreSQL-representable"
                        .to_owned(),
                }
            })?,
        )
        .bind(
            i64::try_from(archive.retention_deadline_unix_seconds).map_err(|_| {
                StoreError::RecordRefused {
                    reason: "registration archive retention is not PostgreSQL-representable"
                        .to_owned(),
                }
            })?,
        )
        .bind(archive_json)
        .execute(&self.writer)
        .await
        .map_err(|error| StoreError::NotCommitted {
            reason: error.to_string(),
        })?;
        if result.rows_affected() == 0 {
            let existing = sqlx::query_scalar::<_, Value>(
                "SELECT archive FROM registration_archives
                 WHERE operator_principal = $1 AND request_id = $2",
            )
            .bind(operator.as_str())
            .bind(&archive.request_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(read_failed)?;
            if existing
                .as_ref()
                .is_some_and(|value| *value == expected_json)
            {
                return Ok(());
            }
            return Err(StoreError::IdempotencyConflict {
                key: format!("{}:{}", operator, archive.request_id),
            });
        }
        Ok(())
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
        sqlx::query(
            "INSERT INTO status_challenges
             (operator_principal, challenge_id, application_id, key_id, verifying_key,
              nonce_digest, issued_at_unix_seconds, expires_at_unix_seconds)
             VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
        )
        .bind(&challenge.operator_principal)
        .bind(&challenge.challenge_id)
        .bind(&challenge.application_id)
        .bind(&challenge.key_id)
        .bind(challenge.verifying_key.as_slice())
        .bind(&challenge.nonce_digest)
        .bind(
            i64::try_from(challenge.issued_at_unix_seconds).map_err(|_| {
                StoreError::RecordRefused {
                    reason: "status challenge issue time is not PostgreSQL-representable"
                        .to_owned(),
                }
            })?,
        )
        .bind(
            i64::try_from(challenge.expires_at_unix_seconds).map_err(|_| {
                StoreError::RecordRefused {
                    reason: "status challenge expiry is not PostgreSQL-representable".to_owned(),
                }
            })?,
        )
        .execute(&self.writer)
        .await
        .map_err(|error| {
            if error
                .as_database_error()
                .is_some_and(|database| database.is_unique_violation())
            {
                StoreError::IdempotencyConflict {
                    key: challenge.challenge_id.clone(),
                }
            } else {
                StoreError::NotCommitted {
                    reason: error.to_string(),
                }
            }
        })?;
        Ok(())
    }

    async fn consume_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge_id: &str,
        now_unix_seconds: u64,
    ) -> Result<Option<StatusChallengeRecord>, StoreError> {
        check_store_key(challenge_id, "status challenge id")?;
        let now = i64::try_from(now_unix_seconds).map_err(|_| StoreError::RecordRefused {
            reason: "status challenge clock is not PostgreSQL-representable".to_owned(),
        })?;
        let row = sqlx::query(
            "DELETE FROM status_challenges
             WHERE operator_principal = $1 AND challenge_id = $2
               AND expires_at_unix_seconds >= $3
             RETURNING operator_principal, challenge_id, application_id, key_id, verifying_key,
                       nonce_digest, issued_at_unix_seconds, expires_at_unix_seconds",
        )
        .bind(operator.as_str())
        .bind(challenge_id)
        .bind(now)
        .fetch_optional(&self.writer)
        .await
        .map_err(|error| StoreError::NotCommitted {
            reason: error.to_string(),
        })?;
        let Some(row) = row else {
            return Ok(None);
        };
        let bytes: Vec<u8> = row.try_get("verifying_key").map_err(read_failed)?;
        let verifying_key: [u8; 32] = bytes.try_into().map_err(|_| StoreError::Backend {
            reason: "stored status challenge verifying key is not 32 bytes".to_owned(),
        })?;
        let challenge = StatusChallengeRecord {
            operator_principal: row.try_get("operator_principal").map_err(read_failed)?,
            challenge_id: row.try_get("challenge_id").map_err(read_failed)?,
            application_id: row.try_get("application_id").map_err(read_failed)?,
            key_id: row.try_get("key_id").map_err(read_failed)?,
            verifying_key,
            nonce_digest: row.try_get("nonce_digest").map_err(read_failed)?,
            issued_at_unix_seconds: u64::try_from(
                row.try_get::<i64, _>("issued_at_unix_seconds")
                    .map_err(read_failed)?,
            )
            .map_err(|_| StoreError::Backend {
                reason: "stored status challenge issue time is negative".to_owned(),
            })?,
            expires_at_unix_seconds: u64::try_from(
                row.try_get::<i64, _>("expires_at_unix_seconds")
                    .map_err(read_failed)?,
            )
            .map_err(|_| StoreError::Backend {
                reason: "stored status challenge expiry is negative".to_owned(),
            })?,
        };
        check_status_challenge(&challenge)?;
        Ok(Some(challenge))
    }

    async fn get_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge_id: &str,
    ) -> Result<Option<StatusChallengeRecord>, StoreError> {
        check_store_key(challenge_id, "status challenge id")?;
        let row = sqlx::query(
            "SELECT operator_principal, challenge_id, application_id, key_id, verifying_key,
                    nonce_digest, issued_at_unix_seconds, expires_at_unix_seconds
             FROM status_challenges
             WHERE operator_principal = $1 AND challenge_id = $2",
        )
        .bind(operator.as_str())
        .bind(challenge_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let bytes: Vec<u8> = row.try_get("verifying_key").map_err(read_failed)?;
        let verifying_key: [u8; 32] = bytes.try_into().map_err(|_| StoreError::Backend {
            reason: "stored status challenge verifying key is not 32 bytes".to_owned(),
        })?;
        let challenge = StatusChallengeRecord {
            operator_principal: row.try_get("operator_principal").map_err(read_failed)?,
            challenge_id: row.try_get("challenge_id").map_err(read_failed)?,
            application_id: row.try_get("application_id").map_err(read_failed)?,
            key_id: row.try_get("key_id").map_err(read_failed)?,
            verifying_key,
            nonce_digest: row.try_get("nonce_digest").map_err(read_failed)?,
            issued_at_unix_seconds: u64::try_from(
                row.try_get::<i64, _>("issued_at_unix_seconds")
                    .map_err(read_failed)?,
            )
            .map_err(|_| StoreError::Backend {
                reason: "stored status challenge issue time is negative".to_owned(),
            })?,
            expires_at_unix_seconds: u64::try_from(
                row.try_get::<i64, _>("expires_at_unix_seconds")
                    .map_err(read_failed)?,
            )
            .map_err(|_| StoreError::Backend {
                reason: "stored status challenge expiry is negative".to_owned(),
            })?,
        };
        check_status_challenge(&challenge)?;
        Ok(Some(challenge))
    }

    async fn list_contribution_records(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Vec<StoredContributionRecord>, StoreError> {
        let rows = sqlx::query(
            "SELECT sequence, kind, record_key, scope_key, record_bytes, record_sha256, chain_sha256, \
             projection_grant_id, projection_purpose, projection_recipient, \
             projection_consent_start::text, projection_consent_end::text, projection_activity_at::text, \
             projection_confidential, projection_signal_type, projection_state \
             FROM contribution_records WHERE operator_principal = $1 ORDER BY sequence",
        )
        .bind(operator.as_str())
        .fetch_all(&self.pool)
        .await
        .map_err(read_failed)?;
        let records = rows
            .iter()
            .map(contribution_row)
            .collect::<Result<Vec<_>, _>>()?;
        check_contribution_record_chain(&records)?;
        Ok(records)
    }

    async fn contribution_chain_head(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<ContributionChainHead>, StoreError> {
        let row = sqlx::query(
            "SELECT sequence, kind, record_key, scope_key, record_bytes, record_sha256, chain_sha256, \
             projection_grant_id, projection_purpose, projection_recipient, \
             projection_consent_start::text, projection_consent_end::text, projection_activity_at::text, \
             projection_confidential, projection_signal_type, projection_state \
             FROM contribution_records WHERE operator_principal = $1 ORDER BY sequence DESC LIMIT 1",
        )
        .bind(operator.as_str())
        .fetch_optional(&self.pool).await.map_err(read_failed)?;
        row.as_ref()
            .map(contribution_row)
            .transpose()
            .map(|record| {
                record.map(|row| ContributionChainHead {
                    sequence: row.sequence,
                    chain_sha256: row.chain_sha256,
                })
            })
    }

    async fn latest_contribution_record(
        &self,
        operator: &OperatorPrincipal,
        kind: ContributionRecordKind,
        record_key: &str,
    ) -> Result<Option<StoredContributionRecord>, StoreError> {
        check_contribution_record_key(record_key)?;
        let row = sqlx::query(
            "SELECT sequence, kind, record_key, scope_key, record_bytes, record_sha256, chain_sha256, \
             projection_grant_id, projection_purpose, projection_recipient, \
             projection_consent_start::text, projection_consent_end::text, projection_activity_at::text, \
             projection_confidential, projection_signal_type, projection_state \
             FROM contribution_records WHERE operator_principal = $1 AND kind = $2 AND record_key = $3 \
             ORDER BY sequence DESC LIMIT 1",
        )
        .bind(operator.as_str())
        .bind(contribution_kind_name(kind))
        .bind(record_key)
        .fetch_optional(&self.pool).await.map_err(read_failed)?;
        row.as_ref().map(contribution_row).transpose()
    }

    async fn first_contribution_record_in_scope(
        &self,
        operator: &OperatorPrincipal,
        kind: ContributionRecordKind,
        scope_key: &str,
    ) -> Result<Option<StoredContributionRecord>, StoreError> {
        check_contribution_record_key(scope_key)?;
        let row = sqlx::query(
            "SELECT sequence, kind, record_key, scope_key, record_bytes, record_sha256, chain_sha256, \
             projection_grant_id, projection_purpose, projection_recipient, \
             projection_consent_start::text, projection_consent_end::text, projection_activity_at::text, \
             projection_confidential, projection_signal_type, projection_state \
             FROM contribution_records WHERE operator_principal = $1 AND kind = $2 AND scope_key = $3 \
             ORDER BY sequence LIMIT 1",
        )
        .bind(operator.as_str())
        .bind(contribution_kind_name(kind))
        .bind(scope_key)
        .fetch_optional(&self.pool).await.map_err(read_failed)?;
        row.as_ref().map(contribution_row).transpose()
    }

    async fn contribution_projection(
        &self,
        operator: &OperatorPrincipal,
        query: &ContributionProjectionQuery,
    ) -> Result<ContributionProjectionPage, StoreError> {
        check_contribution_projection_query(query)?;
        // One SQL statement fixes revision, grant overlap, counts and payloads to the same
        // MVCC snapshot. The exact cover costs <=466 indexed count lookups; each eligible
        // membership lookup stops at limit+1 before the bounded global merge. Sequence is
        // joined from current only for those merged keys, so cover width does not multiply
        // metadata probes. Payload bytes are fetched only for the byte-bounded prefix that
        // `contribution_projection_row_admitted` admits: sizes are summed from stored lengths
        // first, so an over-budget tail is never transferred or decoded.
        let (levels, prefixes) = contribution_range_cover(query.period_start, query.period_end);
        let page_bytes = i64::try_from(MAX_CONTRIBUTION_PROJECTION_PAGE_BYTES).map_err(|_| {
            StoreError::Backend {
                reason: "contribution projection page budget exceeds bigint".to_owned(),
            }
        })?;
        let rows = sqlx::query(
            r#"WITH partition AS MATERIALIZED (
                SELECT partition_id, partition_no FROM contribution_projection_partitions
                WHERE partition_id = contribution_partition_id($1, $2, $3, $4, $5)
                  AND operator_principal = $1 AND scope_key = $2
                  AND projection_grant_id = $3 AND projection_purpose = $4
                  AND projection_recipient = $5
            ), cover AS MATERIALIZED (
                SELECT node_level, node_prefix::numeric AS node_prefix
                FROM unnest($10::smallint[], $11::text[]) AS nodes(node_level, node_prefix)
            ), counts AS (
                SELECT signal_type AS projection_signal_type,
                    sum(active)::bigint AS active, sum(disputed)::bigint AS disputed
                FROM partition CROSS JOIN cover CROSS JOIN LATERAL (
                    SELECT signal_type, active, disputed FROM contribution_projection_counts
                    WHERE partition_no = partition.partition_no
                      AND node_level = cover.node_level AND node_prefix = cover.node_prefix
                    OFFSET 0
                ) AS node_counts
                GROUP BY signal_type
            ), keys AS MATERIALIZED (
                SELECT member.record_key
                FROM partition CROSS JOIN cover CROSS JOIN LATERAL (
                    SELECT record_key FROM contribution_projection_members
                    WHERE partition_no = partition.partition_no
                      AND node_level = cover.node_level AND node_prefix = cover.node_prefix
                      AND record_key > coalesce($8::text, '') COLLATE "C"
                    ORDER BY record_key LIMIT $9
                ) AS member
                ORDER BY member.record_key COLLATE "C" LIMIT $9
            ), page AS MATERIALIZED (
                SELECT current.sequence, keys.record_key
                FROM keys
                INNER JOIN contribution_projection_current AS current
                  ON current.operator_principal = $1
                 AND current.scope_key = $2
                 AND current.record_key = keys.record_key
                ORDER BY keys.record_key COLLATE "C"
            ), sized AS MATERIALIZED (
                -- octet_length reads the stored varlena length without detoasting the payload.
                SELECT page.sequence, page.record_key,
                    row_number() OVER bytes_order AS position,
                    sum(size.record_length) OVER bytes_order - size.record_length AS bytes_before
                FROM page CROSS JOIN LATERAL (
                    SELECT octet_length(record_bytes)::bigint AS record_length
                    FROM contribution_records
                    WHERE operator_principal = $1 AND sequence = page.sequence
                    LIMIT 1
                ) AS size
                WINDOW bytes_order AS (
                    ORDER BY page.record_key COLLATE "C"
                    ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW
                )
            ), bounded AS MATERIALIZED (
                SELECT sequence, record_key FROM sized
                WHERE position <= 2 OR bytes_before <= $12
            ), result AS (
                SELECT 0 AS row_kind, EXISTS (
                    SELECT 1 FROM partition CROSS JOIN LATERAL (
                        SELECT 1 FROM contribution_projection_current
                        WHERE numrange(partition_id, partition_id, '[]') &&
                              numrange(partition.partition_id, partition.partition_id, '[]')
                          AND numrange(projection_consent_start, projection_consent_end, '[]') &&
                              numrange($6::text::numeric, $7::text::numeric, '[]')
                        LIMIT 1
                    ) AS overlap
                ) AS matched_grant,
                    NULL::text AS count_signal_type, NULL::bigint AS active, NULL::bigint AS disputed,
                    NULL::bigint AS sequence, NULL::text AS kind, NULL::text AS record_key,
                    NULL::text AS scope_key, NULL::bytea AS record_bytes,
                    NULL::text AS record_sha256, NULL::text AS chain_sha256,
                    NULL::text AS projection_grant_id, NULL::text AS projection_purpose,
                    NULL::text AS projection_recipient, NULL::text AS projection_consent_start,
                    NULL::text AS projection_consent_end, NULL::text AS projection_activity_at,
                    NULL::boolean AS projection_confidential, NULL::text AS projection_signal_type,
                    NULL::text AS projection_state
                UNION ALL
                SELECT 1, NULL, projection_signal_type, active, disputed,
                    NULL, NULL, NULL, NULL, NULL, NULL, NULL,
                    NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL
                FROM counts
                UNION ALL
                SELECT 2, NULL, NULL, NULL, NULL,
                    record.sequence, record.kind, record.record_key, record.scope_key,
                    record.record_bytes, record.record_sha256, record.chain_sha256,
                    record.projection_grant_id, record.projection_purpose, record.projection_recipient,
                    record.projection_consent_start::text, record.projection_consent_end::text,
                    record.projection_activity_at::text, record.projection_confidential,
                    record.projection_signal_type, record.projection_state
                FROM bounded CROSS JOIN LATERAL (
                    SELECT * FROM contribution_records
                    WHERE operator_principal = $1 AND sequence = bounded.sequence
                    LIMIT 1
                ) AS record
            )
            SELECT result.*, (SELECT revision FROM service_snapshots WHERE operator_principal = $1)
                AS snapshot_revision
            FROM result ORDER BY row_kind, record_key COLLATE "C""#,
        )
        .bind(operator.as_str())
        .bind(&query.scope_key)
        .bind(&query.grant_id)
        .bind(&query.purpose)
        .bind(&query.recipient)
        .bind(query.period_start.to_string())
        .bind(query.period_end.to_string())
        .bind(query.after_record_key.as_deref())
        .bind(i64::from(query.limit) + 1)
        .bind(&levels)
        .bind(&prefixes)
        .bind(page_bytes)
        .fetch_all(&self.pool)
        .await
        .map_err(read_failed)?;
        let mut page = ContributionProjectionPage::default();
        // Consume rows so each wire row is released once converted, instead of holding the
        // whole result set alongside its decoded copy.
        for row in rows {
            let row = &row;
            match row.try_get::<i32, _>("row_kind").map_err(read_failed)? {
                0 => {
                    page.matched_grant = row.try_get("matched_grant").map_err(read_failed)?;
                    page.snapshot_revision = row
                        .try_get::<Option<i64>, _>("snapshot_revision")
                        .map_err(read_failed)?
                        .map(revision_from_row)
                        .transpose()?;
                }
                1 => {
                    let count = |column: &str| -> Result<u64, StoreError> {
                        let value = row.try_get::<i64, _>(column).map_err(read_failed)?;
                        u64::try_from(value).map_err(|_| StoreError::Backend {
                            reason: "stored contribution projection count is negative".to_owned(),
                        })
                    };
                    page.counts_by_type.insert(
                        row.try_get("count_signal_type").map_err(read_failed)?,
                        ContributionProjectionCounts {
                            active: count("active")?,
                            disputed: count("disputed")?,
                        },
                    );
                }
                2 => page.records.push(contribution_row(row)?),
                _ => {
                    return Err(StoreError::Backend {
                        reason: "stored contribution projection result kind is invalid".to_owned(),
                    });
                }
            }
        }
        Ok(page)
    }

    async fn get_operation(
        &self,
        operator: &OperatorPrincipal,
        key: &OperationKey,
    ) -> Result<Option<OperationRecord>, StoreError> {
        check_operation_key(key)?;
        // Writer pool: the idempotency pre-check and exact readback of the single writer.
        // Receipt reads by opaque id (`get_operation_by_id`) stay on the serving pool.
        let row = sqlx::query(
            "SELECT operation_id, semantic_fingerprint_sha256, created_at_unix_seconds, result_bytes, result_sha256 \
             FROM operations WHERE operator_principal = $1 AND client_id = $2 AND application_id = $3 AND tenant_id = $4 \
             AND api_major = $5 AND operation_kind = $6 AND idempotency_key = $7",
        )
        .bind(operator.as_str())
        .bind(&key.client_id)
        .bind(&key.application_id)
        .bind(&key.tenant_id)
        .bind(&key.api_major)
        .bind(&key.operation_kind)
        .bind(&key.idempotency_key)
        .fetch_optional(&self.writer)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        Ok(Some(operation_row(&row, key.clone())?))
    }

    async fn get_operation_by_id(
        &self,
        operator: &OperatorPrincipal,
        operation_id: &str,
    ) -> Result<Option<OperationRecord>, StoreError> {
        check_store_key(operation_id, "operation id")?;
        let row = sqlx::query(
            "SELECT client_id, application_id, tenant_id, api_major, operation_kind, idempotency_key, \
             operation_id, semantic_fingerprint_sha256, created_at_unix_seconds, result_bytes, result_sha256 \
             FROM operations WHERE operator_principal = $1 AND operation_id = $2",
        )
        .bind(operator.as_str())
        .bind(operation_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let key = OperationKey {
            client_id: row.try_get("client_id").map_err(read_failed)?,
            application_id: row.try_get("application_id").map_err(read_failed)?,
            tenant_id: row.try_get("tenant_id").map_err(read_failed)?,
            api_major: row.try_get("api_major").map_err(read_failed)?,
            operation_kind: row.try_get("operation_kind").map_err(read_failed)?,
            idempotency_key: row.try_get("idempotency_key").map_err(read_failed)?,
        };
        Ok(Some(operation_row(&row, key)?))
    }

    async fn put_snapshot(&self, snapshot: &ObservationSnapshot) -> Result<(), StoreError> {
        snapshot
            .validate_structure()
            .map_err(|error| StoreError::RecordRefused {
                reason: error.to_string(),
            })?;
        let consumer_id = snapshot.consumer_id.to_string();
        let epoch = snapshot.snapshot_epoch.to_string();
        let digest = content_sha256(snapshot)?;
        let content = to_json(snapshot)?;
        let recorded_at = now_unix_seconds()?;

        self.in_serializable_transaction(move |connection| {
            let (consumer_id, epoch, digest, content) = (
                consumer_id.clone(),
                epoch.clone(),
                digest.clone(),
                content.clone(),
            );
            Box::pin(async move {
                let existing: Option<String> = sqlx::query_scalar(
                    "SELECT content_sha256 FROM snapshots \
                     WHERE consumer_id = $1 AND snapshot_epoch = $2",
                )
                .bind(&consumer_id)
                .bind(&epoch)
                .fetch_optional(&mut *connection)
                .await?;
                match existing {
                    Some(stored) if stored == digest => Ok(()),
                    Some(_) => Err(AttemptError::Refused(StoreError::ImmutableConflict {
                        key: format!("snapshot {consumer_id}/{epoch}"),
                    })),
                    None => {
                        sqlx::query(
                            "INSERT INTO snapshots \
                             (consumer_id, snapshot_epoch, content, content_sha256) \
                             VALUES ($1, $2, $3, $4)",
                        )
                        .bind(&consumer_id)
                        .bind(&epoch)
                        .bind(&content)
                        .bind(&digest)
                        .execute(&mut *connection)
                        .await?;
                        append_journal(
                            connection,
                            recorded_at,
                            StoreEvent::SnapshotStored {
                                consumer_id,
                                snapshot_epoch: epoch,
                                snapshot_sha256: digest,
                            },
                        )
                        .await
                    }
                }
            })
        })
        .await
    }

    async fn get_snapshot(
        &self,
        consumer_id: &str,
        snapshot_epoch: &str,
    ) -> Result<Option<ObservationSnapshot>, StoreError> {
        let row = sqlx::query(
            "SELECT content, content_sha256 FROM snapshots \
             WHERE consumer_id = $1 AND snapshot_epoch = $2",
        )
        .bind(consumer_id)
        .bind(snapshot_epoch)
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let content: Value = row.try_get("content").map_err(read_failed)?;
        let digest: String = row.try_get("content_sha256").map_err(read_failed)?;
        let snapshot: ObservationSnapshot = from_json(content, "snapshot")?;
        verify_content_digest(&snapshot, &digest, "snapshot")?;
        Ok(Some(snapshot))
    }

    async fn put_manifest(&self, manifest: &MechanismManifest) -> Result<(), StoreError> {
        // Refused before storage: the store persists only what the engine itself accepts.
        manifest
            .verify_digest()
            .map_err(|error| StoreError::RecordRefused {
                reason: error.to_string(),
            })?;
        let key = manifest.mechanism_sha256.clone();
        let content = to_json(manifest)?;
        let recorded_at = now_unix_seconds()?;
        // Owned so an attempt future outlives the borrow of the caller's manifest; a retry
        // must be able to re-run the complete attempt.
        let manifest = manifest.clone();

        self.in_serializable_transaction(move |connection| {
            // Compared by value, not by key: the key is the *mechanism* digest, and a
            // manifest also carries a display annex outside that digest. Two manifests
            // sharing a mechanism digest but differing in the annex are different content
            // and must conflict, exactly as the in-memory reference decides it.
            let (key, content, manifest) = (key.clone(), content.clone(), manifest.clone());
            Box::pin(async move {
                let existing: Option<Value> =
                    sqlx::query_scalar("SELECT content FROM manifests WHERE mechanism_sha256 = $1")
                        .bind(&key)
                        .fetch_optional(&mut *connection)
                        .await?;
                match existing {
                    Some(stored) => {
                        let stored: MechanismManifest = from_json(stored, "manifest")?;
                        if stored == manifest {
                            Ok(())
                        } else {
                            Err(AttemptError::Refused(StoreError::ImmutableConflict {
                                key: format!("manifest {key}"),
                            }))
                        }
                    }
                    None => {
                        sqlx::query(
                            "INSERT INTO manifests (mechanism_sha256, content) VALUES ($1, $2)",
                        )
                        .bind(&key)
                        .bind(&content)
                        .execute(&mut *connection)
                        .await?;
                        append_journal(
                            connection,
                            recorded_at,
                            StoreEvent::ManifestStored {
                                mechanism_sha256: key,
                            },
                        )
                        .await
                    }
                }
            })
        })
        .await
    }

    async fn get_manifest(
        &self,
        mechanism_sha256: &str,
    ) -> Result<Option<MechanismManifest>, StoreError> {
        let content: Option<Value> =
            sqlx::query_scalar("SELECT content FROM manifests WHERE mechanism_sha256 = $1")
                .bind(mechanism_sha256)
                .fetch_optional(&self.pool)
                .await
                .map_err(read_failed)?;
        let Some(content) = content else {
            return Ok(None);
        };
        let manifest: MechanismManifest = from_json(content, "manifest")?;
        // Fail closed on a corrupted row: the digest must still re-derive from the content,
        // and it must still be the key the row was filed under.
        manifest
            .verify_digest()
            .map_err(|error| StoreError::Backend {
                reason: format!("stored manifest row fails its own digest: {error}"),
            })?;
        if manifest.mechanism_sha256 != mechanism_sha256 {
            return Err(StoreError::Backend {
                reason: format!(
                    "stored manifest row is filed under {mechanism_sha256} but declares {}",
                    manifest.mechanism_sha256
                ),
            });
        }
        Ok(Some(manifest))
    }

    async fn put_artifact(&self, artifact: &ExecutionArtifact) -> Result<String, StoreError> {
        // Refused before storage, same rule as manifests.
        artifact
            .validate()
            .map_err(|error| StoreError::RecordRefused {
                reason: error.to_string(),
            })?;
        let key = content_sha256(artifact)?;
        let manifest_sha256 = artifact.manifest_sha256.clone();
        let content = to_json(artifact)?;
        let recorded_at = now_unix_seconds()?;
        // Owned for the same reason as `put_manifest`: a retry re-runs the whole attempt.
        let artifact = artifact.clone();

        self.in_serializable_transaction(move |connection| {
            let (key, manifest_sha256, content, artifact) = (
                key.clone(),
                manifest_sha256.clone(),
                content.clone(),
                artifact.clone(),
            );
            Box::pin(async move {
                // The manifest the artifact binds must already be stored, and the binding
                // must verify, read inside the same serializable transaction as the
                // insert so the pair is judged against one consistent state.
                let manifest_row: Option<Value> =
                    sqlx::query_scalar("SELECT content FROM manifests WHERE mechanism_sha256 = $1")
                        .bind(&manifest_sha256)
                        .fetch_optional(&mut *connection)
                        .await?;
                let manifest: MechanismManifest = match manifest_row {
                    Some(row) => from_json(row, "manifest")?,
                    None => {
                        return Err(AttemptError::Refused(StoreError::RecordRefused {
                            reason: format!(
                                "artifact references manifest {manifest_sha256} which is not stored"
                            ),
                        }));
                    }
                };
                if let Err(error) = artifact.verify_binding(&manifest) {
                    return Err(AttemptError::Refused(StoreError::RecordRefused {
                        reason: error.to_string(),
                    }));
                }
                let existing: Option<Value> =
                    sqlx::query_scalar("SELECT content FROM artifacts WHERE artifact_sha256 = $1")
                        .bind(&key)
                        .fetch_optional(&mut *connection)
                        .await?;
                match existing {
                    Some(stored) => {
                        let stored: ExecutionArtifact = from_json(stored, "artifact")?;
                        if stored == artifact {
                            Ok(key)
                        } else {
                            Err(AttemptError::Refused(StoreError::ImmutableConflict {
                                key: format!("artifact {key}"),
                            }))
                        }
                    }
                    None => {
                        sqlx::query(
                            "INSERT INTO artifacts (artifact_sha256, manifest_sha256, content) \
                             VALUES ($1, $2, $3)",
                        )
                        .bind(&key)
                        .bind(&manifest_sha256)
                        .bind(&content)
                        .execute(&mut *connection)
                        .await?;
                        append_journal(
                            connection,
                            recorded_at,
                            StoreEvent::ArtifactStored {
                                artifact_sha256: key.clone(),
                                manifest_sha256,
                            },
                        )
                        .await?;
                        Ok(key)
                    }
                }
            })
        })
        .await
    }

    async fn get_artifact(
        &self,
        artifact_sha256: &str,
    ) -> Result<Option<ExecutionArtifact>, StoreError> {
        let content: Option<Value> =
            sqlx::query_scalar("SELECT content FROM artifacts WHERE artifact_sha256 = $1")
                .bind(artifact_sha256)
                .fetch_optional(&self.pool)
                .await
                .map_err(read_failed)?;
        let Some(content) = content else {
            return Ok(None);
        };
        let artifact: ExecutionArtifact = from_json(content, "artifact")?;
        verify_content_digest(&artifact, artifact_sha256, "artifact")?;
        Ok(Some(artifact))
    }

    async fn journal(
        &self,
        after_sequence: u64,
        limit: usize,
    ) -> Result<Vec<JournalRecord>, StoreError> {
        let Some((after, limit)) = journal_bounds(after_sequence, limit) else {
            return Ok(Vec::new());
        };
        let rows = sqlx::query(
            r#"SELECT "sequence", recorded_at_unix_seconds, event FROM journal
               WHERE "sequence" > $1 ORDER BY "sequence" ASC LIMIT $2"#,
        )
        .bind(after)
        .bind(limit)
        .fetch_all(&self.pool)
        .await
        .map_err(read_failed)?;
        rows.iter().map(journal_row).collect()
    }

    async fn journal_high_water(&self) -> Result<u64, StoreError> {
        // One aggregate probe over the sequence primary key: row count equals the
        // high water if and only if the journal is gapless from 1, and the events
        // themselves are never loaded. An empty journal reports (0, NULL).
        let row: (i64, Option<i64>) =
            sqlx::query_as(r#"SELECT COUNT(*), MAX("sequence") FROM journal"#)
                .fetch_one(&self.pool)
                .await
                .map_err(read_failed)?;
        let rows = u64::try_from(row.0).map_err(|_| StoreError::Backend {
            reason: "stored journal row count is not a count".to_owned(),
        })?;
        let high_water = row.1.map_or(Ok(0), |sequence| {
            u64::try_from(sequence).map_err(|_| StoreError::Backend {
                reason: "stored journal high water is not a sequence".to_owned(),
            })
        })?;
        if rows == high_water {
            Ok(high_water)
        } else {
            Err(StoreError::JournalNotGapless { rows, high_water })
        }
    }

    async fn journal_head(&self) -> Result<u64, StoreError> {
        // MAX over the sequence primary key is one index descent; no row count, so the
        // probe does not grow with the journal.
        let head: Option<i64> = sqlx::query_scalar(r#"SELECT MAX("sequence") FROM journal"#)
            .fetch_one(&self.pool)
            .await
            .map_err(read_failed)?;
        head.map_or(Ok(0), |sequence| {
            u64::try_from(sequence).map_err(|_| StoreError::Backend {
                reason: "stored journal head is not a sequence".to_owned(),
            })
        })
    }

    async fn put_evidence_record(
        &self,
        envelope: &EvidenceRecordEnvelope,
    ) -> Result<EvidencePutOutcome, StoreError> {
        // Refused before storage: the store persists only what its own gates accept.
        check_evidence_record_envelope(envelope)?;
        let digest = bytes_sha256(&envelope.record_bytes);
        let recorded_at = now_unix_seconds()?;
        let envelope = envelope.clone();

        self.in_serializable_transaction(move |connection| {
            let (digest, envelope) = (digest.clone(), envelope.clone());
            Box::pin(async move {
                // Delivery identity is judged first: a bound key with this exact content is
                // an idempotent no-op even when the record identity it names was later
                // erased, because the binding exists for invalidation safety, not for
                // content.
                let bound: Option<String> = sqlx::query_scalar(
                    "SELECT bound_sha256 FROM evidence_deliveries \
                     WHERE tenant_id = $1 AND key_epoch = $2 AND idempotency_key = $3",
                )
                .bind(&envelope.delivery.tenant_id)
                .bind(evidence_epoch_for_row(envelope.delivery.key_epoch)?)
                .bind(&envelope.delivery.idempotency_key)
                .fetch_optional(&mut *connection)
                .await?;
                if let Some(bound) = bound {
                    return if bound == digest {
                        Ok(EvidencePutOutcome::DuplicateDelivery)
                    } else {
                        Err(AttemptError::Refused(StoreError::IdempotencyConflict {
                            key: envelope.delivery.idempotency_key.clone(),
                        }))
                    };
                }
                let existing = sqlx::query(
                    "SELECT record_sha256, (record_bytes IS NULL) AS erased \
                     FROM evidence_records WHERE record_kind = $1 AND record_id = $2",
                )
                .bind(&envelope.record_kind)
                .bind(&envelope.record_id)
                .fetch_optional(&mut *connection)
                .await?;
                if let Some(row) = existing {
                    let stored_digest: String =
                        row.try_get("record_sha256").map_err(read_failed)?;
                    let erased: bool = row.try_get("erased").map_err(read_failed)?;
                    return if erased {
                        Err(AttemptError::Refused(StoreError::RecordRefused {
                            reason: format!(
                                "erased evidence record {}/{} cannot be re-admitted",
                                envelope.record_kind, envelope.record_id
                            ),
                        }))
                    } else if stored_digest == digest {
                        Err(AttemptError::Refused(StoreError::RecordRefused {
                            reason: format!(
                                "evidence record {}/{} is already admitted under a different \
                                 delivery identity",
                                envelope.record_kind, envelope.record_id
                            ),
                        }))
                    } else {
                        Err(AttemptError::Refused(StoreError::ImmutableConflict {
                            key: format!(
                                "evidence record {}/{}",
                                envelope.record_kind, envelope.record_id
                            ),
                        }))
                    };
                }
                let key_epoch = evidence_epoch_for_row(envelope.delivery.key_epoch)?;
                sqlx::query(
                    "INSERT INTO evidence_records \
                     (record_kind, record_id, tenant_id, key_epoch, idempotency_key, \
                      record_sha256, record_bytes, tombstone_bytes, tombstone_sha256, \
                      lifecycle_revision) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7, NULL, NULL, 0)",
                )
                .bind(&envelope.record_kind)
                .bind(&envelope.record_id)
                .bind(&envelope.delivery.tenant_id)
                .bind(key_epoch)
                .bind(&envelope.delivery.idempotency_key)
                .bind(&digest)
                .bind(&envelope.record_bytes)
                .execute(&mut *connection)
                .await?;
                sqlx::query(
                    "INSERT INTO evidence_deliveries \
                     (tenant_id, key_epoch, idempotency_key, bound_sha256) \
                     VALUES ($1, $2, $3, $4)",
                )
                .bind(&envelope.delivery.tenant_id)
                .bind(key_epoch)
                .bind(&envelope.delivery.idempotency_key)
                .bind(&digest)
                .execute(&mut *connection)
                .await?;
                append_journal(
                    connection,
                    recorded_at,
                    StoreEvent::EvidenceRecordStored {
                        record_kind: envelope.record_kind,
                        record_id: envelope.record_id,
                        record_sha256: digest.clone(),
                    },
                )
                .await?;
                Ok(EvidencePutOutcome::Stored {
                    record_sha256: digest,
                })
            })
        })
        .await
    }

    async fn get_evidence_record(
        &self,
        record_kind: &str,
        record_id: &str,
    ) -> Result<Option<StoredEvidenceRecord>, StoreError> {
        check_store_key(record_kind, "evidence record kind")?;
        check_store_key(record_id, "evidence record id")?;
        let row = sqlx::query(
            "SELECT record_kind, record_id, tenant_id, key_epoch, idempotency_key, \
             record_sha256, record_bytes, tombstone_bytes, tombstone_sha256, lifecycle_revision \
             FROM evidence_records WHERE record_kind = $1 AND record_id = $2",
        )
        .bind(record_kind)
        .bind(record_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        evidence_record_row(&row).map(Some)
    }

    async fn list_evidence_records(&self) -> Result<Vec<StoredEvidenceRecord>, StoreError> {
        let rows = sqlx::query(
            "SELECT record_kind, record_id, tenant_id, key_epoch, idempotency_key, \
             record_sha256, record_bytes, tombstone_bytes, tombstone_sha256, lifecycle_revision \
             FROM evidence_records ORDER BY record_kind, record_id",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(read_failed)?;
        rows.iter().map(evidence_record_row).collect()
    }

    async fn put_evidence_transition(
        &self,
        envelope: &EvidenceTransitionEnvelope,
    ) -> Result<EvidencePutOutcome, StoreError> {
        // Refused before storage, same rule as evidence records.
        check_evidence_transition_envelope(envelope)?;
        let digest = bytes_sha256(&envelope.transition_bytes);
        let recorded_at = now_unix_seconds()?;
        let envelope = envelope.clone();

        self.in_serializable_transaction(move |connection| {
            let (digest, envelope) = (digest.clone(), envelope.clone());
            Box::pin(async move {
                let bound: Option<String> = sqlx::query_scalar(
                    "SELECT bound_sha256 FROM evidence_deliveries \
                     WHERE tenant_id = $1 AND key_epoch = $2 AND idempotency_key = $3",
                )
                .bind(&envelope.delivery.tenant_id)
                .bind(evidence_epoch_for_row(envelope.delivery.key_epoch)?)
                .bind(&envelope.delivery.idempotency_key)
                .fetch_optional(&mut *connection)
                .await?;
                if let Some(bound) = bound {
                    return if bound == digest {
                        Ok(EvidencePutOutcome::DuplicateDelivery)
                    } else {
                        Err(AttemptError::Refused(StoreError::IdempotencyConflict {
                            key: envelope.delivery.idempotency_key.clone(),
                        }))
                    };
                }
                // Lock the target row before judging a novel transition. The row-local
                // lifecycle revision is the cooperative multi-process fence; the transaction
                // keeps this comparison atomic with transition, delivery, journal, and counter.
                let stored_revision: Option<i64> = sqlx::query_scalar(
                    "SELECT lifecycle_revision FROM evidence_records \
                     WHERE record_kind = $1 AND record_id = $2 FOR UPDATE",
                )
                .bind(&envelope.target_kind)
                .bind(&envelope.target_id)
                .fetch_optional(&mut *connection)
                .await?;
                let Some(stored_revision) = stored_revision else {
                    return Err(AttemptError::Refused(StoreError::RecordRefused {
                        reason: format!(
                            "evidence transition targets record {}/{} which is not stored",
                            envelope.target_kind, envelope.target_id
                        ),
                    }));
                };
                let found = evidence_lifecycle_revision_from_row(stored_revision)?;
                if found != envelope.expected_lifecycle_revision {
                    return Err(AttemptError::Refused(StoreError::RevisionConflict {
                        expected: Some(envelope.expected_lifecycle_revision),
                        found: Some(found),
                    }));
                }
                if found == MAX_EVIDENCE_LIFECYCLE_REVISION {
                    return Err(AttemptError::Refused(StoreError::Backend {
                        reason: format!(
                            "evidence lifecycle revision numbering is exhausted for {}/{}",
                            envelope.target_kind, envelope.target_id
                        ),
                    }));
                }
                let next_revision = evidence_lifecycle_revision_for_row(found + 1)?;
                let existing: Option<String> = sqlx::query_scalar(
                    "SELECT transition_sha256 FROM evidence_transitions \
                     WHERE transition_id = $1",
                )
                .bind(&envelope.transition_id)
                .fetch_optional(&mut *connection)
                .await?;
                if let Some(stored_digest) = existing {
                    return if stored_digest == digest {
                        Err(AttemptError::Refused(StoreError::RecordRefused {
                            reason: format!(
                                "evidence transition {} is already admitted under a different \
                                 delivery identity",
                                envelope.transition_id
                            ),
                        }))
                    } else {
                        Err(AttemptError::Refused(StoreError::ImmutableConflict {
                            key: format!("evidence transition {}", envelope.transition_id),
                        }))
                    };
                }
                let key_epoch = evidence_epoch_for_row(envelope.delivery.key_epoch)?;
                sqlx::query(
                    "INSERT INTO evidence_transitions \
                     (transition_id, target_kind, target_id, tenant_id, key_epoch, \
                      idempotency_key, transition_sha256, transition_bytes) \
                     VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
                )
                .bind(&envelope.transition_id)
                .bind(&envelope.target_kind)
                .bind(&envelope.target_id)
                .bind(&envelope.delivery.tenant_id)
                .bind(key_epoch)
                .bind(&envelope.delivery.idempotency_key)
                .bind(&digest)
                .bind(&envelope.transition_bytes)
                .execute(&mut *connection)
                .await?;
                sqlx::query(
                    "INSERT INTO evidence_deliveries \
                     (tenant_id, key_epoch, idempotency_key, bound_sha256) \
                     VALUES ($1, $2, $3, $4)",
                )
                .bind(&envelope.delivery.tenant_id)
                .bind(key_epoch)
                .bind(&envelope.delivery.idempotency_key)
                .bind(&digest)
                .execute(&mut *connection)
                .await?;
                let advanced = sqlx::query(
                    "UPDATE evidence_records SET lifecycle_revision = $3 \
                     WHERE record_kind = $1 AND record_id = $2",
                )
                .bind(&envelope.target_kind)
                .bind(&envelope.target_id)
                .bind(next_revision)
                .execute(&mut *connection)
                .await?;
                if advanced.rows_affected() != 1 {
                    return Err(AttemptError::Refused(StoreError::Backend {
                        reason: format!(
                            "locked evidence record {}/{} disappeared during transition",
                            envelope.target_kind, envelope.target_id
                        ),
                    }));
                }
                append_journal(
                    connection,
                    recorded_at,
                    StoreEvent::EvidenceTransitionStored {
                        transition_id: envelope.transition_id,
                        target_kind: envelope.target_kind,
                        target_id: envelope.target_id,
                        transition_sha256: digest.clone(),
                    },
                )
                .await?;
                Ok(EvidencePutOutcome::Stored {
                    record_sha256: digest,
                })
            })
        })
        .await
    }

    async fn get_evidence_transition(
        &self,
        transition_id: &str,
    ) -> Result<Option<StoredEvidenceTransition>, StoreError> {
        check_store_key(transition_id, "evidence transition id")?;
        let row = sqlx::query(
            "SELECT transition_id, target_kind, target_id, tenant_id, key_epoch, \
             idempotency_key, transition_sha256, transition_bytes \
             FROM evidence_transitions WHERE transition_id = $1",
        )
        .bind(transition_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        evidence_transition_row(&row).map(Some)
    }

    async fn list_evidence_transitions(&self) -> Result<Vec<StoredEvidenceTransition>, StoreError> {
        let rows = sqlx::query(
            "SELECT transition_id, target_kind, target_id, tenant_id, key_epoch, \
             idempotency_key, transition_sha256, transition_bytes \
             FROM evidence_transitions ORDER BY transition_id",
        )
        .fetch_all(&self.pool)
        .await
        .map_err(read_failed)?;
        rows.iter().map(evidence_transition_row).collect()
    }

    async fn erase_evidence_record(
        &self,
        request: &EvidenceErasureRequest,
    ) -> Result<(), StoreError> {
        // Refused before storage: tombstone bounds and identities are gate judgements.
        check_evidence_erasure_request(request)?;
        let tombstone_sha256 = bytes_sha256(&request.tombstone_bytes);
        let recorded_at = now_unix_seconds()?;
        let request = request.clone();

        self.in_serializable_transaction(move |connection| {
            let (tombstone_sha256, request) = (tombstone_sha256.clone(), request.clone());
            Box::pin(async move {
                // Erasure authority is grounded in the stored transition: it must exist
                // and target exactly the record the erasure names.
                let transition = sqlx::query(
                    "SELECT target_kind, target_id FROM evidence_transitions \
                     WHERE transition_id = $1",
                )
                .bind(&request.erasure_transition_id)
                .fetch_optional(&mut *connection)
                .await?;
                let Some(transition) = transition else {
                    return Err(AttemptError::Refused(StoreError::RecordRefused {
                        reason: format!(
                            "erasure transition {} is not stored",
                            request.erasure_transition_id
                        ),
                    }));
                };
                let target_kind: String = transition.try_get("target_kind").map_err(read_failed)?;
                let target_id: String = transition.try_get("target_id").map_err(read_failed)?;
                if target_kind != request.record_kind || target_id != request.record_id {
                    return Err(AttemptError::Refused(StoreError::RecordRefused {
                        reason: format!(
                            "erasure transition {} targets record {}/{} but the erasure \
                             names {}/{}",
                            request.erasure_transition_id,
                            target_kind,
                            target_id,
                            request.record_kind,
                            request.record_id
                        ),
                    }));
                }
                let record = sqlx::query(
                    "SELECT (record_bytes IS NULL) AS erased, tombstone_bytes \
                     FROM evidence_records WHERE record_kind = $1 AND record_id = $2",
                )
                .bind(&request.record_kind)
                .bind(&request.record_id)
                .fetch_optional(&mut *connection)
                .await?;
                let Some(record) = record else {
                    return Err(AttemptError::Refused(StoreError::RecordRefused {
                        reason: format!(
                            "evidence record {}/{} is not stored",
                            request.record_kind, request.record_id
                        ),
                    }));
                };
                let erased: bool = record.try_get("erased").map_err(read_failed)?;
                if erased {
                    let stored_tombstone: Option<Vec<u8>> =
                        record.try_get("tombstone_bytes").map_err(read_failed)?;
                    let Some(stored_tombstone) = stored_tombstone else {
                        return Err(AttemptError::Refused(StoreError::Backend {
                            reason: format!(
                                "stored evidence record {}/{} is erased without a tombstone",
                                request.record_kind, request.record_id
                            ),
                        }));
                    };
                    return if stored_tombstone == request.tombstone_bytes {
                        // Idempotent no-op with no journal append, exactly like the
                        // in-memory reference.
                        Ok(())
                    } else {
                        Err(AttemptError::Refused(StoreError::ImmutableConflict {
                            key: format!(
                                "evidence record {}/{}",
                                request.record_kind, request.record_id
                            ),
                        }))
                    };
                }
                // Erasure replaces the content payload with the tombstone in one
                // statement; identity, delivery binding, and content digest survive. The
                // tombstone carries its own detached digest witness so a corrupted
                // tombstone is caught on read, never returned.
                sqlx::query(
                    "UPDATE evidence_records \
                     SET record_bytes = NULL, tombstone_bytes = $3, tombstone_sha256 = $4 \
                     WHERE record_kind = $1 AND record_id = $2",
                )
                .bind(&request.record_kind)
                .bind(&request.record_id)
                .bind(&request.tombstone_bytes)
                .bind(&tombstone_sha256)
                .execute(&mut *connection)
                .await?;
                append_journal(
                    connection,
                    recorded_at,
                    StoreEvent::EvidenceRecordErased {
                        record_kind: request.record_kind,
                        record_id: request.record_id,
                        erasure_transition_id: request.erasure_transition_id,
                        tombstone_sha256,
                    },
                )
                .await
            })
        })
        .await
    }

    async fn get_evidence_delivery(
        &self,
        delivery: &EvidenceDeliveryKey,
    ) -> Result<Option<String>, StoreError> {
        check_evidence_delivery_key(delivery)?;
        // The gate already refuses epochs beyond i64::MAX; this is the fail-closed narrowing.
        let key_epoch = i64::try_from(delivery.key_epoch).map_err(|_| StoreError::Backend {
            reason: "evidence key epoch is beyond the representable column range".to_owned(),
        })?;
        let bound: Option<String> = sqlx::query_scalar(
            "SELECT bound_sha256 FROM evidence_deliveries \
             WHERE tenant_id = $1 AND key_epoch = $2 AND idempotency_key = $3",
        )
        .bind(&delivery.tenant_id)
        .bind(key_epoch)
        .bind(&delivery.idempotency_key)
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        Ok(bound)
    }

    async fn put_continuity_roster(
        &self,
        tenant_id: &str,
        roster: &SealedContinuityRoster,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        // Shared shape gate first: a malformed signature is RecordRefused here, never a
        // PostgreSQL CHECK failure mapped to Backend, and never a compare-and-set outcome.
        check_continuity_roster(tenant_id, roster)?;
        let digest = bytes_sha256(&roster.roster_bytes);
        let recorded_at = now_unix_seconds()?;
        let tenant_id = tenant_id.to_owned();
        let roster = roster.clone();

        self.in_serializable_transaction(move |connection| {
            let (tenant_id, digest, roster) = (tenant_id.clone(), digest.clone(), roster.clone());
            Box::pin(async move {
                // The compare half of the compare-and-set, read inside the same SERIALIZABLE
                // transaction as the write so no concurrent publisher can slip a revision in
                // between the read and the replace — the unfenced read-compare-write this
                // shape closes. `FOR UPDATE` locks an existing row outright; when absent the
                // insert below collides on the primary key or SSI aborts the loser, and the
                // retry re-reads and resolves to a conflict rather than a clobber.
                let current: Option<i64> = sqlx::query_scalar(
                    "SELECT revision FROM continuity_rosters WHERE tenant_id = $1 FOR UPDATE",
                )
                .bind(&tenant_id)
                .fetch_optional(&mut *connection)
                .await?;
                let current = current.map(revision_from_row).transpose()?;
                if current != expected {
                    // A LOGICAL refusal, not a serialization failure: the caller's belief
                    // about the row is wrong, and re-running would only find the same wrong
                    // belief. Nothing is written and nothing is journalled.
                    return Err(AttemptError::Refused(StoreError::RevisionConflict {
                        expected: expected.map(|revision| revision.0),
                        found: current.map(|revision| revision.0),
                    }));
                }
                let next = SnapshotRevision(match current {
                    Some(revision) => {
                        revision
                            .0
                            .checked_add(1)
                            .ok_or_else(|| StoreError::Backend {
                                reason: "continuity roster revision numbering is exhausted"
                                    .to_owned(),
                            })?
                    }
                    None => 1,
                });
                let next_column = revision_for_row(next)?;
                // Whole replacement, like control rosters: history is in the journal, not
                // in the overwritten row. Only the revision carries over, as `current + 1`.
                sqlx::query("DELETE FROM continuity_rosters WHERE tenant_id = $1")
                    .bind(&tenant_id)
                    .execute(&mut *connection)
                    .await?;
                sqlx::query(
                    "INSERT INTO continuity_rosters \
                     (tenant_id, roster_bytes, roster_sha256, roster_signature, revision) \
                     VALUES ($1, $2, $3, $4, $5)",
                )
                .bind(&tenant_id)
                .bind(&roster.roster_bytes)
                .bind(&digest)
                .bind(&roster.signature_hex)
                .bind(next_column)
                .execute(&mut *connection)
                .await?;
                append_journal(
                    connection,
                    recorded_at,
                    StoreEvent::ContinuityRosterReplaced {
                        tenant_id,
                        roster_sha256: digest,
                    },
                )
                .await?;
                Ok(next)
            })
        })
        .await
    }

    async fn get_continuity_roster(
        &self,
        tenant_id: &str,
    ) -> Result<Option<StoredContinuityRoster>, StoreError> {
        let row = sqlx::query(
            "SELECT roster_bytes, roster_sha256, roster_signature, revision \
             FROM continuity_rosters WHERE tenant_id = $1",
        )
        .bind(tenant_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let bytes: Vec<u8> = row.try_get("roster_bytes").map_err(read_failed)?;
        let digest: String = row.try_get("roster_sha256").map_err(read_failed)?;
        let signature_hex: String = row.try_get("roster_signature").map_err(read_failed)?;
        let stored_revision: i64 = row.try_get("revision").map_err(read_failed)?;
        verify_bytes_digest(&bytes, &digest, "continuity roster")?;
        Ok(Some(StoredContinuityRoster {
            roster: SealedContinuityRoster {
                roster_bytes: bytes,
                signature_hex,
            },
            revision: revision_from_row(stored_revision)?,
        }))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use ratahq_engine::{ControllerId, SubjectId};

    use super::*;

    fn roster() -> FirstPartyControlRoster {
        FirstPartyControlRoster {
            operator_principal: OperatorPrincipal::new("operator-principal").unwrap(),
            entries: [(
                SubjectId::new("alice").unwrap(),
                ControllerId::new("carol").unwrap(),
            )]
            .into(),
        }
    }

    #[test]
    fn radix_cover_is_exact_disjoint_bounded_and_accepts_full_u64() {
        let verify = |start: u64, end: u64| {
            let (levels, prefixes) = contribution_range_cover(start, end);
            assert_eq!(levels.len(), prefixes.len());
            assert!(levels.len() <= 466);
            let mut next = u128::from(start);
            for (level, prefix) in levels.into_iter().zip(prefixes) {
                assert!((0..=16).contains(&level));
                let width = 16_u128.pow(u32::try_from(level).unwrap());
                let lower = prefix.parse::<u128>().unwrap() * width;
                assert_eq!(lower, next, "gap or overlapping range at {start}..={end}");
                next += width;
                assert!(next <= u128::from(end) + 1);
            }
            assert_eq!(next, u128::from(end) + 1);
        };
        for start in 0..128 {
            for end in start..128 {
                verify(start, end);
                verify(u64::MAX - end, u64::MAX - start);
            }
        }
        for level in 0..16 {
            let boundary = 1_u64 << (level * 4);
            verify(boundary - 1, boundary);
            verify(1, u64::MAX - boundary);
        }
        let mut random = 0x5f47_64aa_5312_8021_u64;
        for _ in 0..2048 {
            random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
            let left = random;
            random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
            verify(left.min(random), left.max(random));
        }
        verify(0, u64::MAX);
        verify(1, u64::MAX - 1);
        assert_eq!(
            contribution_range_cover(0, u64::MAX),
            (vec![16], vec!["0".to_owned()])
        );
    }

    #[test]
    fn only_concurrency_sqlstates_retry() {
        assert!(is_retryable_sqlstate(Some("40001")));
        assert!(is_retryable_sqlstate(Some("40P01")));
        assert!(is_retryable_sqlstate(Some("23505")));
        // Not concurrency: check violation, undefined table, insufficient privilege,
        // syntax error, and a driver error with no SQLSTATE at all.
        assert!(!is_retryable_sqlstate(Some("23514")));
        assert!(!is_retryable_sqlstate(Some("42P01")));
        assert!(!is_retryable_sqlstate(Some("42501")));
        assert!(!is_retryable_sqlstate(Some("42601")));
        assert!(!is_retryable_sqlstate(None));
    }

    #[test]
    fn only_serialization_aborts_prove_a_failed_commit_rolled_back() {
        assert!(is_commit_abort_sqlstate(Some("40001")));
        assert!(is_commit_abort_sqlstate(Some("40P01")));
        // A unique violation is retryable inside the attempt but is not a commit-time proof,
        // and a lost connection (no SQLSTATE) or an admin termination may follow a local commit.
        assert!(!is_commit_abort_sqlstate(Some("23505")));
        assert!(!is_commit_abort_sqlstate(Some("57P01")));
        assert!(!is_commit_abort_sqlstate(Some("57014")));
        assert!(!is_commit_abort_sqlstate(None));
    }

    #[test]
    fn serving_session_bounds_are_set_and_fail_closed_without_retry() {
        let bound = |name: &str| {
            SERVING_SESSION_BOUNDS
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| *value)
        };
        assert_eq!(bound("statement_timeout"), Some("15s"));
        assert_eq!(bound("lock_timeout"), Some("2s"));
        assert_eq!(bound("idle_in_transaction_session_timeout"), Some("10s"));
        assert_eq!(POOL_ACQUIRE_TIMEOUT, Duration::from_secs(5));
        // query_canceled (statement/idle timeout) and lock_not_available end the operation.
        assert!(!is_retryable_sqlstate(Some("57014")));
        assert!(!is_retryable_sqlstate(Some("55P03")));
        assert!(!is_retryable_sqlstate(Some("25P03")));
    }

    #[test]
    fn journal_bounds_exclude_impossible_pages() {
        assert_eq!(journal_bounds(0, 10), Some((0, 10)));
        assert_eq!(journal_bounds(3, 1), Some((3, 1)));
        // A zero limit can never match a row.
        assert_eq!(journal_bounds(0, 0), None);
        // No stored sequence can exceed i64::MAX, so this excludes everything rather than
        // overflowing into a negative bound that would match every row.
        assert_eq!(journal_bounds(u64::MAX, 10), None);
        let past_max = u64::try_from(i64::MAX).unwrap() + 1;
        assert_eq!(journal_bounds(past_max, 10), None);
    }

    #[test]
    fn journal_bounds_clamps_limit_to_max_page() {
        let max = i64::try_from(MAX_JOURNAL_PAGE).unwrap();
        assert_eq!(journal_bounds(0, MAX_JOURNAL_PAGE), Some((0, max)));
        assert_eq!(journal_bounds(0, MAX_JOURNAL_PAGE + 1), Some((0, max)));
        assert_eq!(journal_bounds(0, usize::MAX), Some((0, max)));
    }

    #[test]
    fn digest_gate_accepts_matching_content_and_rejects_tampering() {
        let value = roster();
        let digest = content_sha256(&value).unwrap();
        assert!(verify_content_digest(&value, &digest, "roster").is_ok());

        let mut tampered = value.clone();
        tampered.entries.insert(
            SubjectId::new("bob").unwrap(),
            ControllerId::new("dave").unwrap(),
        );
        let error = verify_content_digest(&tampered, &digest, "roster").unwrap_err();
        assert!(matches!(error, StoreError::Backend { .. }));
    }

    #[test]
    fn json_round_trip_preserves_the_engine_value() {
        let value = roster();
        let encoded = to_json(&value).unwrap();
        let decoded: FirstPartyControlRoster = from_json(encoded, "roster").unwrap();
        assert_eq!(decoded, value);
    }

    #[test]
    fn undeserializable_row_is_a_backend_failure_not_a_panic() {
        let error = from_json::<FirstPartyControlRoster>(
            Value::String("not a roster".to_owned()),
            "roster",
        )
        .unwrap_err();
        assert!(matches!(error, StoreError::Backend { .. }));
    }

    #[test]
    fn remediation_persist_06_validator_shape_table() {
        ratahq_store::check_continuity_signature_shape_cases().unwrap();
    }
}
