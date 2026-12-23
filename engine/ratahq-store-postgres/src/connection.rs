//! Pool construction, migrations, and least-privilege runtime readiness.

use ratahq_store::StoreError;
use serde::Deserialize;
use sqlx::AssertSqlSafe;
use sqlx::Connection;
use sqlx::PgConnection;
use sqlx::Row;
use sqlx::postgres::PgConnectOptions;
use sqlx::postgres::PgPool;
use sqlx::postgres::PgPoolOptions;
use std::sync::OnceLock;
use std::time::Duration;

static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");

#[derive(Debug, Deserialize)]
struct CapabilityManifest {
    version: u32,
    tables: Vec<TableCapability>,
    functions: Vec<FunctionCapability>,
    migration_ledger: MigrationLedgerCapability,
}

#[derive(Debug, Deserialize)]
struct TableCapability {
    name: String,
    privileges: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct FunctionCapability {
    name: String,
    signature: String,
    privilege: String,
}

#[derive(Debug, Deserialize)]
struct MigrationLedgerCapability {
    name: String,
    privileges: Vec<String>,
}

/// The schema-owned current least-privilege capability manifest. Deployment and process-grant
/// setup mirror this JSON; they do not scrape Rust source formatting.
fn capability_manifest() -> &'static CapabilityManifest {
    static MANIFEST: OnceLock<CapabilityManifest> = OnceLock::new();
    MANIFEST.get_or_init(|| {
        let manifest: CapabilityManifest =
            match serde_json::from_str(include_str!("../permissions.json")) {
                Ok(manifest) => manifest,
                Err(error) => panic!("invalid PostgreSQL capability manifest: {error}"),
            };
        if manifest.version != 1 {
            panic!(
                "unsupported PostgreSQL capability manifest version: {}",
                manifest.version
            );
        }
        manifest
    })
}

/// The exact least-privilege DML matrix runtime readiness requires: every domain table the
/// migrator creates, with precisely the privileges the adapter's statements need and nothing
/// more. The source is `permissions.json`; the deployment template and process gate mirror it.
///
/// Contextual Passport v2 evidence: `evidence_records` is inserted and
/// UPDATEd for lifecycle-revision advancement and erasure (content nulled, tombstone written),
/// never deleted; `evidence_transitions` and `evidence_deliveries` are append-only;
/// `continuity_rosters` is replaced whole (DELETE then INSERT) under a `SELECT ... FOR UPDATE`
/// revision fence. PostgreSQL grants either row lock only with UPDATE privilege, exactly like the
/// service snapshot fence. Eligible memberships are insert/delete only: sequence lives on
/// `contribution_projection_current`, so Active/Disputed flips do not UPDATE ancestor rows.
/// The complete migration, primary and least-privilege audit over one pool's sessions.
pub(crate) async fn audit_runtime_pool(pool: &PgPool) -> Result<(), StoreError> {
    verify_runtime_migrations(pool).await?;
    let mut transaction = pool.begin().await.map_err(readiness_error)?;
    let server_version: i32 =
        sqlx::query_scalar("SELECT current_setting('server_version_num')::int")
            .fetch_one(&mut *transaction)
            .await
            .map_err(readiness_error)?;
    require_supported_postgres(server_version)?;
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
    // one can rewrite the ledger although the runtime's own grants cannot. The manifest's
    // functions are SECURITY INVOKER with PUBLIC execution revoked; the runtime may execute
    // exactly those functions in its schema and no definer function anywhere outside the catalog.
    let manifest = capability_manifest();
    let allowed_function_predicate = manifest
        .functions
        .iter()
        .enumerate()
        .map(|(index, _)| format!("procedure.oid = ${}::regprocedure", index + 1))
        .collect::<Vec<_>>()
        .join(" OR ");
    let unexpected_function_query = format!(
        "SELECT procedure.oid::regprocedure::text FROM pg_proc AS procedure \
         JOIN pg_namespace AS namespace ON namespace.oid = procedure.pronamespace \
         WHERE has_function_privilege(current_user, procedure.oid, 'EXECUTE') \
           AND ((procedure.prosecdef \
                 AND namespace.nspname NOT IN ('pg_catalog', 'information_schema')) \
                OR (namespace.nspname = current_schema() \
                    AND NOT ({allowed_function_predicate}))) \
         ORDER BY 1 LIMIT 1"
    );
    let mut unexpected_function_statement =
        sqlx::query_scalar::<_, String>(AssertSqlSafe(unexpected_function_query));
    for function in &manifest.functions {
        unexpected_function_statement = unexpected_function_statement
            .bind(format!("{}({})", function.name, function.signature));
    }
    let unexpected_function: Option<String> = unexpected_function_statement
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

    const TABLE_PRIVILEGES: &[&str] = &[
        "SELECT",
        "INSERT",
        "UPDATE",
        "DELETE",
        "TRUNCATE",
        "REFERENCES",
        "TRIGGER",
        "MAINTAIN",
    ];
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
    for table_capability in &manifest.tables {
        let table = table_capability.name.as_str();
        let privileges = &table_capability.privileges;
        let exists: bool = sqlx::query_scalar("SELECT to_regclass($1) IS NOT NULL")
            .bind(table)
            .fetch_one(&mut *transaction)
            .await
            .map_err(readiness_error)?;
        if !exists {
            return Err(StoreError::Backend {
                reason: format!("runtime readiness refused: required table {table} is absent"),
            });
        }
        for privilege in TABLE_PRIVILEGES {
            let granted: bool =
                sqlx::query_scalar("SELECT has_table_privilege(current_user, $1, $2)")
                    .bind(table)
                    .bind(*privilege)
                    .fetch_one(&mut *transaction)
                    .await
                    .map_err(readiness_error)?;
            let required = privileges.iter().any(|required| required == privilege);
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
    for function in &manifest.functions {
        if function.privilege != "EXECUTE" {
            return Err(StoreError::Backend {
                reason: format!(
                    "runtime readiness refused: unsupported function privilege {} on {}",
                    function.privilege, function.name
                ),
            });
        }
        let signature = format!("{}({})", function.name, function.signature);
        let executable: bool =
            sqlx::query_scalar("SELECT has_function_privilege(current_user, $1, 'EXECUTE')")
                .bind(&signature)
                .fetch_one(&mut *transaction)
                .await
                .map_err(readiness_error)?;
        if !executable {
            return Err(StoreError::Backend {
                reason: format!("runtime readiness refused: missing EXECUTE on {signature}"),
            });
        }
    }
    if manifest.migration_ledger.privileges.len() != 1
        || manifest.migration_ledger.privileges[0] != "SELECT"
    {
        return Err(StoreError::Backend {
            reason: "runtime readiness refused: migration ledger capability must be SELECT-only"
                .to_owned(),
        });
    }
    let migrations_select: bool =
        sqlx::query_scalar("SELECT has_table_privilege(current_user, $1, 'SELECT')")
            .bind(&manifest.migration_ledger.name)
            .fetch_one(&mut *transaction)
            .await
            .map_err(readiness_error)?;
    let mut migrations_extra = false;
    for privilege in TABLE_PRIVILEGES
        .iter()
        .copied()
        .filter(|privilege| *privilege != "SELECT")
    {
        let granted: bool = sqlx::query_scalar("SELECT has_table_privilege(current_user, $1, $2)")
            .bind(&manifest.migration_ledger.name)
            .bind(privilege)
            .fetch_one(&mut *transaction)
            .await
            .map_err(readiness_error)?;
        migrations_extra |= granted;
        if COLUMN_PRIVILEGES.contains(&privilege) {
            migrations_extra |= has_any_column_privilege(
                &mut transaction,
                &manifest.migration_ledger.name,
                privilege,
            )
            .await?;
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
pub(crate) async fn probe_writable_primary(pool: &PgPool) -> Result<(), StoreError> {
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
/// [`crate::transaction::is_retryable_sqlstate`], so each fails the operation closed without retry.
/// Inside a write transaction each is raised before `COMMIT`, so it surfaces as
/// [`StoreError::NotCommitted`].
///
/// `statement_timeout` sits far above measured latency: the slowest recorded whole-request
/// p99 is 628.7 ms (Passport read, 1M-claim ledger, `passport-radix-1m.json`) and the worst
/// write under 48-way saturation peaked at 2.3 s end to end (PERSIST-07 `MEASUREMENT.md`).
/// Runtime row locks are held only by the single serving process, so a two-second wait is
/// already an anomaly. A retried authority commit also waits, within the same bound, for the
/// other operators' open authority commits, and they wait for it; a retried evidence write and
/// the other tenants' evidence writes do the same. No store path leaves a transaction idle
/// between statements.
pub(crate) const SERVING_SESSION_BOUNDS: [(&str, &str); 3] = [
    ("statement_timeout", "15s"),
    ("lock_timeout", "2s"),
    ("idle_in_transaction_session_timeout", "10s"),
];

/// Bound on waiting for a pooled connection (including establishing a new one), applied to
/// serving, writer and migration pools alike. Sixteen
/// connections at measured statement latency drain far faster; exhaustion by stuck sessions
/// refuses instead of queueing callers behind them.
pub(crate) const POOL_ACQUIRE_TIMEOUT: Duration = Duration::from_secs(5);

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

/// Writer-pool ceiling. Service mutations serialize, but their independent pre-read
/// probes overlap (up to four for supersession), and public registration status writes
/// also use this pool. Excess acquisitions queue within the acquire bound. Three
/// connections also allow two reconciliation reads while a failed transaction's
/// connection is still checked out for SQLx's background ping. Serving reads cannot
/// consume these connections.
const WRITER_POOL_MAX_CONNECTIONS: u32 = 3;

/// Writer-pool connections opened eagerly at build, so the first write does not handshake.
const WRITER_POOL_MIN_WARM_CONNECTIONS: u32 = 1;

/// Dedicated evidence-writer pool ceiling: multi-tenant evidence intake and continuity roster
/// writes run here so bursts across tenants cannot starve `authority_writer` or `/readyz`.
const EVIDENCE_WRITER_POOL_MAX_CONNECTIONS: u32 = 8;

/// Evidence-writer connections opened eagerly at build.
const EVIDENCE_WRITER_POOL_MIN_WARM_CONNECTIONS: u32 = 1;

/// Configurable connection ceilings for the three runtime pools (`serving`, `writer`,
/// `evidence_writer`). Zero values fall back to the built-in defaults.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PostgresPoolConfig {
    pub serving_max_connections: u32,
    pub writer_max_connections: u32,
    pub evidence_writer_max_connections: u32,
}

impl Default for PostgresPoolConfig {
    fn default() -> Self {
        Self {
            serving_max_connections: POOL_MAX_CONNECTIONS,
            writer_max_connections: WRITER_POOL_MAX_CONNECTIONS,
            evidence_writer_max_connections: EVIDENCE_WRITER_POOL_MAX_CONNECTIONS,
        }
    }
}

/// SQLx validates and drains every connection before returning it to the idle pool.
/// Reuse that result briefly on the reserved writer path; check again after idle time.
/// This does not change on-release validation, cancellation draining, or error semantics.
const WRITER_IDLE_PROBE_INTERVAL: Duration = Duration::from_secs(1);

/// Whether a pool serves requests (bounded sessions) or only applies migrations. Migration DDL
/// runs once under deployment authority with the service stopped, and SQLx serialises migrators
/// on an advisory lock, so its sessions keep PostgreSQL's unbounded statement, lock and idle
/// defaults; only connection acquisition is bounded.
///
/// `Writer` and `EvidenceWriter` pools carry the serving session bounds and acquire timeout;
/// `EvidenceWriter` isolates multi-tenant evidence writes from the single-writer authority path
/// and `/readyz`.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PoolPurpose {
    Serving,
    Writer,
    EvidenceWriter,
    Migration,
}

pub(crate) async fn connect_pool(
    options: PgConnectOptions,
    purpose: PoolPurpose,
) -> Result<PgPool, StoreError> {
    connect_pool_with_limit(options, purpose, None).await
}

pub(crate) async fn connect_pool_with_limit(
    options: PgConnectOptions,
    purpose: PoolPurpose,
    max_connections_override: Option<u32>,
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
    let (default_max, default_min) = match purpose {
        PoolPurpose::Serving => (POOL_MAX_CONNECTIONS, POOL_MIN_WARM_CONNECTIONS),
        PoolPurpose::Writer => (
            WRITER_POOL_MAX_CONNECTIONS,
            WRITER_POOL_MIN_WARM_CONNECTIONS,
        ),
        PoolPurpose::EvidenceWriter => (
            EVIDENCE_WRITER_POOL_MAX_CONNECTIONS,
            EVIDENCE_WRITER_POOL_MIN_WARM_CONNECTIONS,
        ),
        PoolPurpose::Migration => (POOL_MAX_CONNECTIONS, 0),
    };
    let max_connections = max_connections_override
        .filter(|value| *value > 0)
        .unwrap_or(default_max);
    let min_connections = default_min.min(max_connections);
    let mut pool = PgPoolOptions::new()
        .max_connections(max_connections)
        .min_connections(min_connections)
        .acquire_timeout(POOL_ACQUIRE_TIMEOUT);
    if matches!(purpose, PoolPurpose::Writer | PoolPurpose::EvidenceWriter) {
        pool = pool
            .test_before_acquire(false)
            .before_acquire(|connection, metadata| {
                Box::pin(async move {
                    if metadata.idle_for >= WRITER_IDLE_PROBE_INTERVAL {
                        connection.ping().await?;
                    }
                    Ok(true)
                })
            });
    }
    pool.connect_with(options)
        .await
        .map_err(|error| StoreError::Backend {
            reason: format!("postgres connection failed: {error}"),
        })
}

pub(crate) async fn run_migrations(pool: &PgPool) -> Result<(), StoreError> {
    MIGRATOR
        .run(pool)
        .await
        .map_err(|error| StoreError::Backend {
            reason: format!("migration failed: {error}"),
        })
}

pub(crate) async fn verify_runtime_migrations(pool: &PgPool) -> Result<(), StoreError> {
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

fn require_supported_postgres(server_version: i32) -> Result<(), StoreError> {
    if server_version < 180_000 {
        return Err(StoreError::Backend {
            reason: "runtime readiness refused: PostgreSQL 18 or newer required".to_owned(),
        });
    }
    Ok(())
}

#[cfg(test)]
mod version_tests {
    use super::*;
    #[test]
    fn runtime_version_floor_fails_closed() {
        for version in [0, 160_000, 170_009, 179_999] {
            assert!(
                matches!(require_supported_postgres(version), Err(StoreError::Backend { reason })
                if reason == "runtime readiness refused: PostgreSQL 18 or newer required")
            );
        }
        for version in [180_000, 180_006, 190_000] {
            assert!(require_supported_postgres(version).is_ok());
        }
    }
}
