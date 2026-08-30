//! PostgreSQL adapter for the [`ratahq_store::Store`] contract.
//!
//! # Standing of this crate
//!
//! This is a **dated evaluation implementation** under the PostgreSQL authoritative
//! persistence and transaction decision, evaluated against PostgreSQL 18.6 as the dated
//! baseline and SQLx 0.9 as the preferred client. The decision card selects PostgreSQL
//! conceptually and explicitly does **not** authorize production deployment; the ecosystem
//! snapshot admits SQLx as the *preferred spike client* whose production admission still
//! requires cancellation, commit-ambiguity, type-mapping, migration, TLS, pooling, and
//! failure evidence that this crate does not yet supply. Nothing here is an availability,
//! durability, or performance claim, and passing the semantic suite below is evidence of
//! contract parity only.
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
//!   sealed tenant-registry snapshot is current state on the same terms, except that its
//!   replacement is **fenced**: the caller states the revision it believes the row holds, the
//!   adapter compares that against the row read inside the same serializable transaction, and
//!   a mismatch is [`StoreError::RevisionConflict`] with nothing written — no row change and
//!   no journal append. Blind replace-whole is what let two writers clobber each other.
//! - **Sealed control-plane bytes are opaque.** Registry snapshots are stored in `bytea`
//!   with their detached signature and are never parsed, decoded, or verified here. The
//!   read still fails closed on a corrupted row — the stored `sha256` witness must
//!   re-derive from the bytes — but authenticity is the signature's job, and the signature
//!   is for the key holder, not for this adapter.
//! - **Gapless append-only journal.** Sequences start at 1 with no holes; see
//!   [`migrations/0001_store_schema.sql`](../migrations) for why a PostgreSQL sequence is
//!   deliberately not used.
//! - **Nothing is validated away.** `manifest.verify_digest()` and `artifact.validate()`
//!   run before any row is written; a refusal produces [`StoreError::RecordRefused`] and no
//!   storage effect. Reads are fail-closed too: a stored row whose digest no longer
//!   re-derives is reported as [`StoreError::Backend`] rather than returned.
//!
//! # Transactions and retry
//!
//! Every mutating operation runs as one `SERIALIZABLE` transaction containing both the
//! table mutation and its journal append. SQLSTATE `40001` (serialization failure),
//! `40P01` (deadlock detected), and `23505` (unique violation, which under concurrent
//! inserts is the same "someone else got there first" signal) are classified as retryable:
//! the *complete* attempt is re-run, up to [`MAX_TRANSACTION_ATTEMPTS`] attempts, with a
//! small bounded backoff. A retry re-reads current state, so a genuine immutable conflict
//! still resolves to a conflict rather than being retried away. Every other database error
//! maps to [`StoreError::Backend`] carrying the driver's reason.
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
//! database-enforced invariant: `revision` is an ordinary mutable column with a check
//! constraint, and there is no trigger or privilege boundary requiring a content write to
//! advance it. Two consequences, both real:
//!
//! - An operations tool that updates the snapshot bytes directly without bumping the revision
//!   leaves a service holding the old revision, whose next write is accepted and silently
//!   overwrites the intervening state.
//! - A delete-and-reinsert by another SQL writer resets the revision to its default, which is
//!   ABA: a stale expectation can match a row that is not the row it was taken from.
//!
//! Closing this needs a trigger that forces monotonic advance, or a privilege boundary that
//! stops anything but this adapter writing the table. Neither exists here.
//!
//! # Commit ambiguity — known gap
//!
//! If the connection is lost, cancelled, or errors **while awaiting `COMMIT`**, this
//! adapter surfaces [`StoreError::Backend`] and **the operation may or may not have
//! applied**. SQLx rolls an in-progress transaction back on drop, but that is local cleanup
//! and is not proof that a sent `COMMIT` did not commit. This crate does not yet model the
//! decision card's `UnknownCommit` outcome, and exact once-semantics — operation receipts,
//! idempotency keys, `effect-commit-pending`/`reconciling` phases — are deferred to the
//! receipts work that card describes. Callers must not treat a `Backend` error as proof of
//! rollback; the safe recovery is to re-read the affected key. Digest-keyed puts are
//! naturally safe to repeat: repeating an identical put is idempotent by construction.
//!
//! # Connection
//!
//! [`PostgresStore::connect`] takes an **operator-supplied** URL and runs the embedded
//! migrations against it. No default, fallback, or implicit local database is embedded
//! anywhere in this crate: if the operator supplies no URL, there is no store. Objects are
//! created unqualified, so the operator also chooses the schema through the URL's
//! `search_path` option.

use std::{
    future::Future,
    pin::Pin,
    str::FromStr,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use ratahq_engine::{
    ExecutionArtifact, FirstPartyControlRoster, MechanismManifest, ObservationSnapshot,
    OperatorPrincipal,
};
use ratahq_store::{
    JournalRecord, SealedRegistrySnapshot, SnapshotRevision, Store, StoreError, StoreEvent,
    StoredRegistrySnapshot, bytes_sha256, check_sealed_registry_snapshot, content_sha256,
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

/// PostgreSQL-backed implementation of [`Store`].
#[derive(Clone, Debug)]
pub struct PostgresStore {
    pool: PgPool,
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

    /// Connect using explicit SQLx connect options, then run the embedded migrations.
    ///
    /// This exists for callers that must set connection options a URL cannot carry
    /// conveniently — principally tests, which pin a per-run `search_path`. It leaks the
    /// SQLx type deliberately rather than reimplementing a URL parser.
    pub async fn connect_with_options(options: PgConnectOptions) -> Result<Self, StoreError> {
        let pool = PgPoolOptions::new()
            .max_connections(8)
            .connect_with(options)
            .await
            .map_err(|error| StoreError::Backend {
                reason: format!("postgres connection failed: {error}"),
            })?;
        MIGRATOR
            .run(&pool)
            .await
            .map_err(|error| StoreError::Backend {
                reason: format!("migration failed: {error}"),
            })?;
        Ok(Self { pool })
    }

    /// Close the pool, waiting for checked-out connections to be returned.
    pub async fn close(&self) {
        self.pool.close().await;
    }

    /// Run one attempt inside a `SERIALIZABLE` transaction, retrying the complete attempt on
    /// a retryable SQLSTATE up to [`MAX_TRANSACTION_ATTEMPTS`] times.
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
                    return Err(StoreError::Backend {
                        reason: describe_sql_error(&error, attempts, retryable),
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
        let mut transaction = self.pool.begin().await?;
        // First statement in the transaction, so this is always accepted.
        sqlx::query("SET TRANSACTION ISOLATION LEVEL SERIALIZABLE")
            .execute(&mut *transaction)
            .await?;
        let value = attempt(&mut transaction).await?;
        // Failure here is the ambiguous case documented at the crate root: the transaction
        // may or may not have committed.
        transaction.commit().await?;
        Ok(value)
    }
}

/// Boxed future returned by one transaction attempt body.
type AttemptFuture<'a, T> = Pin<Box<dyn Future<Output = Result<T, AttemptError>> + Send + 'a>>;

/// Internal attempt outcome. Kept separate from [`StoreError`] so the retry classifier can
/// still see the SQLSTATE; refusals carry the already-decided contract error through
/// untouched.
enum AttemptError {
    Refused(StoreError),
    Sql(sqlx::Error),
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
/// - `23505` unique violation on these tables can only mean a concurrent transaction
///   inserted the same key first. Re-running re-reads that row and resolves deterministically
///   to an idempotent success or an immutable conflict, so it is the same concurrency signal.
///
/// Everything else — domain conflict, invalid input, connection loss, syntax, permissions —
/// is not a serialization retry.
fn is_retryable_sqlstate(code: Option<&str>) -> bool {
    matches!(code, Some("40001" | "40P01" | "23505"))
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

/// Translate a journal page request into database bounds, or `None` when no row can match.
fn journal_bounds(after_sequence: u64, limit: usize) -> Option<(i64, i64)> {
    if limit == 0 {
        return None;
    }
    // No stored sequence can exceed `i64::MAX`, so an `after` at or above it excludes
    // everything rather than overflowing.
    let after = i64::try_from(after_sequence).ok()?;
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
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
            reason: format!("stored registry snapshot row has non-positive revision {stored}"),
        })
}

/// Narrow a revision the adapter is about to write down to the column's `BIGINT`.
///
/// Unreachable in practice — see `migrations/0003_registry_snapshot_revisions.sql` — but a
/// revision that cannot be represented is a refusal to write, never a silently wrapped value.
fn revision_for_row(revision: SnapshotRevision) -> Result<i64, StoreError> {
    i64::try_from(revision.0).map_err(|_| StoreError::Backend {
        reason: format!(
            "registry snapshot revision {revision} is beyond the representable column range"
        ),
    })
}

fn read_failed(error: sqlx::Error) -> StoreError {
    StoreError::Backend {
        reason: format!("postgres read failed: {error}"),
    }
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

    async fn put_registry_snapshot(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedRegistrySnapshot,
        expected: Option<SnapshotRevision>,
    ) -> Result<SnapshotRevision, StoreError> {
        // Refused before storage, and refused without reading the bytes: the only judgement
        // the store may make about a sealed snapshot is that both halves are present.
        check_sealed_registry_snapshot(snapshot)?;
        let operator = operator.to_string();
        // Over the sealed bytes exactly as supplied. No canonicalization, no serde: the
        // bytes were signed byte-for-byte and are stored in `bytea` byte-for-byte, so the
        // jsonb U+0000 restriction does not apply to them.
        let digest = bytes_sha256(&snapshot.snapshot_bytes);
        let bytes = snapshot.snapshot_bytes.clone();
        let signature = snapshot.signature_hex.clone();
        let recorded_at = now_unix_seconds()?;

        self.in_serializable_transaction(move |connection| {
            let (operator, digest, bytes, signature) = (
                operator.clone(),
                digest.clone(),
                bytes.clone(),
                signature.clone(),
            );
            Box::pin(async move {
                // The compare half of the compare-and-set, read inside the same SERIALIZABLE
                // transaction as the write so no one can slip a revision in between. `FOR
                // UPDATE` locks an existing row outright; when the row is absent there is
                // nothing to lock, and the insert below collides on the primary key (23505)
                // or SSI aborts the loser (40001) — both retryable, and the retry re-reads
                // and resolves to a conflict rather than a clobber.
                let current: Option<i64> = sqlx::query_scalar(
                    "SELECT revision FROM registry_snapshots \
                     WHERE operator_principal = $1 FOR UPDATE",
                )
                .bind(&operator)
                .fetch_optional(&mut *connection)
                .await?;
                let current = current.map(revision_from_row).transpose()?;

                if current != expected {
                    // A LOGICAL refusal, not a serialization failure: the caller's belief
                    // about the row is wrong, and re-running the attempt would only find the
                    // same wrong belief. It leaves the transaction with nothing written —
                    // no row change and no journal append — and propagates untouched through
                    // the retry classifier as `AttemptError::Refused`.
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
                                reason: "registry snapshot revision numbering is exhausted"
                                    .to_owned(),
                            })?
                    }
                    None => 1,
                });
                let next_column = revision_for_row(next)?;

                // Whole replacement, not a merge: the previous sealed snapshot is removed
                // outright, exactly as a roster put does it. Only the revision carries over,
                // and only as `current + 1`.
                sqlx::query("DELETE FROM registry_snapshots WHERE operator_principal = $1")
                    .bind(&operator)
                    .execute(&mut *connection)
                    .await?;
                sqlx::query(
                    "INSERT INTO registry_snapshots \
                     (operator_principal, snapshot_bytes, signature_hex, snapshot_sha256, \
                     revision) \
                     VALUES ($1, $2, $3, $4, $5)",
                )
                .bind(&operator)
                .bind(&bytes)
                .bind(&signature)
                .bind(&digest)
                .bind(next_column)
                .execute(&mut *connection)
                .await?;
                append_journal(
                    connection,
                    recorded_at,
                    StoreEvent::RegistrySnapshotReplaced {
                        operator_principal: operator,
                        registry_snapshot_sha256: digest,
                    },
                )
                .await?;
                Ok(next)
            })
        })
        .await
    }

    async fn get_registry_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<StoredRegistrySnapshot>, StoreError> {
        let row = sqlx::query(
            "SELECT snapshot_bytes, signature_hex, snapshot_sha256, revision \
             FROM registry_snapshots WHERE operator_principal = $1",
        )
        .bind(operator.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        let snapshot_bytes: Vec<u8> = row.try_get("snapshot_bytes").map_err(read_failed)?;
        let signature_hex: String = row.try_get("signature_hex").map_err(read_failed)?;
        let stored_digest: String = row.try_get("snapshot_sha256").map_err(read_failed)?;
        let stored_revision: i64 = row.try_get("revision").map_err(read_failed)?;
        // Fail closed on a corrupted row, the same rule the jsonb rows follow. This is an
        // integrity check on the storage, not a verification of the snapshot: only the
        // holder of the verifying key can do the latter, using `signature_hex`.
        let recomputed = bytes_sha256(&snapshot_bytes);
        if recomputed != stored_digest {
            return Err(StoreError::Backend {
                reason: format!(
                    "stored registry snapshot row digest mismatch: expected {stored_digest}, \
                     recomputed {recomputed}"
                ),
            });
        }
        Ok(Some(StoredRegistrySnapshot {
            snapshot: SealedRegistrySnapshot {
                snapshot_bytes,
                signature_hex,
            },
            revision: revision_from_row(stored_revision)?,
        }))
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
}
