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
//! `ratahq_store` fixes the contract and `ratahq_store::conformance` its executable form; the
//! same suites run against this adapter in `tests/postgres_semantics.rs`. What is specific to
//! PostgreSQL:
//!
//! - Immutable-record conflicts are decided by reading the existing row and comparing, never
//!   by `ON CONFLICT DO UPDATE`: an upsert would silently destroy the conflict the contract
//!   requires be reported.
//! - Journal coordinates are not PostgreSQL sequences: each tenant's gapless `tenant_sequence`
//!   and the store-wide `"sequence"` order are assigned inside the writing transaction; see
//!   [`migrations/0001_schema.sql`](../migrations) and `0005_tenant_journal_streams.sql`.
//! - Sealed service bytes and opaque evidence payloads live in `bytea`, byte-transparent; their
//!   detached `sha256` witnesses are re-derived on every read.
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
//! small bounded backoff. A retried authority commit first locks out the other operators'
//! authority commits, and a retried evidence write the other evidence writes, so it cannot
//! collide with them again.
//! A retry re-reads current state, so a genuine immutable conflict
//! still resolves to a conflict rather than being retried away. A database error raised before
//! `COMMIT` was sent — pool acquisition, `BEGIN`, any statement in the attempt, or retries
//! exhausted — maps to [`StoreError::NotCommitted`] carrying the driver's reason: the
//! transaction provably did not commit. Only a failure while awaiting `COMMIT` (other than a
//! definitive `40001`/`40P01` abort) maps to the ambiguous [`StoreError::Backend`].
//!
//! Single-statement writes outside a transaction (subject sessions, registration archive
//! backfill, status challenges) are classified by the same owner: a failure to obtain a
//! connection is [`StoreError::NotCommitted`]; once the statement was sent, an integrity
//! constraint violation is [`StoreError::RecordRefused`], a serialization abort or deadlock is
//! [`StoreError::NotCommitted`], and anything else is the ambiguous [`StoreError::Backend`].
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
//! Each domain trait of the composed [`Store`](ratahq_store::Store) contract is implemented in
//! its own module: `service_operations`
//! (service state, operations and the atomic commit, delegating history, registration and
//! session SQL to `business_history`, `registration`, `subject_sessions` and the authority
//! entity/token rows to `authority_rows`), `contribution`
//! and `evidence`. `journal` owns the tenant journal's appends and reads, `connection` owns pools,
//! migrations and readiness, `transaction` owns complete-attempt retry and every
//! driver-error classification, and `rows` holds shared decoding and integrity helpers.

mod authority_rows;
mod business_history;
mod connection;
mod contribution;
mod evidence;
mod journal;
mod process_lock;
mod projection_commit;
mod registration;
mod rows;
mod service_operations;
mod subject_sessions;
mod transaction;

#[cfg(test)]
mod tests;

pub use crate::connection::PostgresPoolConfig;
use crate::connection::{
    PoolPurpose, audit_runtime_pool, connect_pool, connect_pool_with_limit, probe_writable_primary,
    run_migrations, verify_runtime_migrations,
};
pub use crate::process_lock::{ProcessLock, ProcessLockCheck, ProcessLockError};
use ratahq_store::StoreError;
use sqlx::postgres::PgConnectOptions;
use sqlx::postgres::PgPool;
use std::str::FromStr;

/// Bounded number of attempts for one mutating operation. The first attempt is included, so
/// this is one attempt plus four retries.
pub const MAX_TRANSACTION_ATTEMPTS: u32 = 5;

/// PostgreSQL-backed implementation of [`Store`](ratahq_store::Store).
///
/// Three pools share one set of connect options (same server, role, TLS and session bounds):
/// `pool` serves concurrent lock-free reads and `/readyz`. `writer` serves authority mutating
/// transactions, mutation pre-read probes, snapshot/receipt readback, and public registration
/// status writes. `evidence_writer` isolates multi-tenant evidence intake and continuity roster
/// mutations so evidence bursts cannot starve `writer` or `/readyz`.
#[derive(Clone, Debug)]
pub struct PostgresStore {
    pool: PgPool,
    writer: PgPool,
    evidence_writer: PgPool,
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
        Self::connect_runtime_with_pool_config(options, PostgresPoolConfig::default()).await
    }

    /// Connect for normal serving with explicit pool size ceilings.
    pub async fn connect_runtime_with_pool_config(
        options: PgConnectOptions,
        pool_config: PostgresPoolConfig,
    ) -> Result<Self, StoreError> {
        let store = Self::connect_serving_pools_with_config(options, pool_config).await?;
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
        Self::connect_with_options_and_pool_config(options, PostgresPoolConfig::default()).await
    }

    /// Connect using explicit SQLx connect options and pool size ceilings, then run migrations.
    pub async fn connect_with_options_and_pool_config(
        options: PgConnectOptions,
        pool_config: PostgresPoolConfig,
    ) -> Result<Self, StoreError> {
        Self::migrate_with_options(options.clone()).await?;
        Self::connect_serving_pools_with_config(options, pool_config).await
    }

    /// Build the serving read pool, authority writer pool, and evidence writer pool from
    /// identical connect options.
    async fn connect_serving_pools_with_config(
        options: PgConnectOptions,
        pool_config: PostgresPoolConfig,
    ) -> Result<Self, StoreError> {
        let pool = connect_pool_with_limit(
            options.clone(),
            PoolPurpose::Serving,
            Some(pool_config.serving_max_connections),
        )
        .await?;
        let writer = match connect_pool_with_limit(
            options.clone(),
            PoolPurpose::Writer,
            Some(pool_config.writer_max_connections),
        )
        .await
        {
            Ok(writer) => writer,
            Err(error) => {
                pool.close().await;
                return Err(error);
            }
        };
        let evidence_writer = match connect_pool_with_limit(
            options,
            PoolPurpose::EvidenceWriter,
            Some(pool_config.evidence_writer_max_connections),
        )
        .await
        {
            Ok(evidence_writer) => evidence_writer,
            Err(error) => {
                writer.close().await;
                pool.close().await;
                return Err(error);
            }
        };
        Ok(Self {
            pool,
            writer,
            evidence_writer,
        })
    }

    /// Handle whose serializable transactions acquire from the dedicated `evidence_writer` pool
    /// so multi-tenant evidence writes never contend with `authority_writer` or `/readyz`.
    pub(crate) fn evidence_writer_handle(&self) -> Self {
        Self {
            pool: self.pool.clone(),
            writer: self.evidence_writer.clone(),
            evidence_writer: self.evidence_writer.clone(),
        }
    }

    /// Close all pools, waiting for checked-out connections to be returned. This waits on the
    /// server; callers that must exit on a deadline bound it themselves.
    pub async fn close(&self) {
        self.pool.close().await;
        self.writer.close().await;
        self.evidence_writer.close().await;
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
