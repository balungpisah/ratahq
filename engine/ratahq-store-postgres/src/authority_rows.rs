//! Authority entity and token rows: one statement per write kind inside the service commit
//! transaction, keyset pages, and the one-snapshot load read.

use crate::PostgresStore;
use crate::rows::{read_failed, revision_for_row, revision_from_row};
use crate::service_operations::read_service_snapshot;
use crate::transaction::AttemptError;
use ratahq_engine::OperatorPrincipal;
use ratahq_store::{
    AUTHORITY_ROW_MAC_BYTES, AuthorityCommit, AuthorityEntityPage, AuthoritySnapshot,
    AuthoritySnapshotLimits, AuthoritySnapshotRead, AuthorityStartProbe, AuthorityTokenPage,
    EntityKey, EntityRow, EntityWrite, MAX_AUTHORITY_PAGE_ROWS, StoreError, TokenRow,
    authority_write_miss, check_authority_page_limit, check_entity_key, check_entity_row,
    check_token_row, check_token_verifier,
};
use sqlx::PgConnection;
use sqlx::Row;

#[derive(Default)]
struct EntityColumns {
    collections: Vec<String>,
    entity_keys: Vec<String>,
    expected_row_macs: Vec<Vec<u8>>,
    tenant_ids: Vec<Option<String>>,
    schema_versions: Vec<i16>,
    written_revisions: Vec<i64>,
    value_bytes: Vec<Vec<u8>>,
    row_macs: Vec<Vec<u8>>,
}

impl EntityColumns {
    fn push_key(&mut self, collection: &str, entity_key: &str) {
        self.collections.push(collection.to_owned());
        self.entity_keys.push(entity_key.to_owned());
    }

    fn push_row(&mut self, row: &EntityRow) -> Result<(), StoreError> {
        self.push_key(&row.collection, &row.entity_key);
        self.tenant_ids.push(row.tenant_id.clone());
        self.schema_versions
            .push(
                i16::try_from(row.schema_version).map_err(|_| StoreError::RecordRefused {
                    reason: "authority entity schema version is not PostgreSQL-representable"
                        .to_owned(),
                })?,
            );
        self.written_revisions
            .push(revision_for_row(row.written_revision)?);
        self.value_bytes.push(row.value_bytes.clone());
        self.row_macs.push(row.row_mac.to_vec());
        Ok(())
    }

    fn len(&self) -> usize {
        self.collections.len()
    }
}

#[derive(Default)]
struct TokenColumns {
    verifiers: Vec<String>,
    client_ids: Vec<String>,
    expires_at: Vec<i64>,
    issued_revisions: Vec<i64>,
    value_bytes: Vec<Vec<u8>>,
    row_macs: Vec<Vec<u8>>,
}

/// The owned column arrays of one commit's entity and token writes, built once before the
/// transaction so every retried attempt binds the same arrays.
pub(crate) struct AuthorityWrites {
    deletes: EntityColumns,
    replaces: EntityColumns,
    inserts: EntityColumns,
    tokens: TokenColumns,
    token_deletes: Vec<String>,
}

impl AuthorityWrites {
    pub(crate) fn from_commit(commit: &AuthorityCommit<'_>) -> Result<Self, StoreError> {
        let mut deletes = EntityColumns::default();
        let mut replaces = EntityColumns::default();
        let mut inserts = EntityColumns::default();
        for write in commit.entities {
            match write {
                EntityWrite::Insert(row) => inserts.push_row(row)?,
                EntityWrite::Replace {
                    row,
                    expected_row_mac,
                } => {
                    replaces.push_row(row)?;
                    replaces.expected_row_macs.push(expected_row_mac.to_vec());
                }
                EntityWrite::Delete {
                    key,
                    expected_row_mac,
                } => {
                    deletes.push_key(&key.collection, &key.entity_key);
                    deletes.expected_row_macs.push(expected_row_mac.to_vec());
                }
            }
        }
        let mut tokens = TokenColumns::default();
        for token in commit.token_inserts {
            tokens.verifiers.push(token.verifier.clone());
            tokens.client_ids.push(token.client_id.clone());
            tokens.expires_at.push(unix_seconds_for_row(
                token.expires_at_unix_seconds,
                "authority token expiry",
            )?);
            tokens
                .issued_revisions
                .push(revision_for_row(token.issued_revision)?);
            tokens.value_bytes.push(token.value_bytes.clone());
            tokens.row_macs.push(token.row_mac.to_vec());
        }
        Ok(Self {
            deletes,
            replaces,
            inserts,
            tokens,
            token_deletes: commit.token_deletes.to_vec(),
        })
    }

    /// Deletes, replaces and inserts, then token deletes and token inserts. Each
    /// statement's affected-row count must equal its batch, or the whole attempt is refused.
    /// Inserts use `ON CONFLICT DO NOTHING` so an existing key is a counted miss, not a unique
    /// violation the retry loop would replay.
    pub(crate) async fn apply(
        &self,
        connection: &mut PgConnection,
        operator: &str,
    ) -> Result<(), AttemptError> {
        if self.deletes.len() > 0 {
            let deleted = sqlx::query(
                "DELETE FROM authority_entities AS stored \
                 USING unnest($2::text[], $3::text[], $4::bytea[]) \
                     AS batch(collection, entity_key, expected_row_mac) \
                 WHERE stored.operator_principal = $1 AND stored.collection = batch.collection \
                   AND stored.entity_key = batch.entity_key \
                   AND stored.row_mac = batch.expected_row_mac",
            )
            .bind(operator)
            .bind(&self.deletes.collections)
            .bind(&self.deletes.entity_keys)
            .bind(&self.deletes.expected_row_macs)
            .execute(&mut *connection)
            .await?;
            exact("delete", self.deletes.len(), deleted.rows_affected())?;
        }
        if self.replaces.len() > 0 {
            let replaced = sqlx::query(
                "UPDATE authority_entities AS stored SET tenant_id = batch.tenant_id, \
                     schema_version = batch.schema_version, \
                     written_revision = batch.written_revision, \
                     value_bytes = batch.value_bytes, row_mac = batch.row_mac \
                 FROM unnest($2::text[], $3::text[], $4::bytea[], $5::text[], $6::smallint[], \
                     $7::bigint[], $8::bytea[], $9::bytea[]) \
                     AS batch(collection, entity_key, expected_row_mac, tenant_id, schema_version, \
                         written_revision, value_bytes, row_mac) \
                 WHERE stored.operator_principal = $1 AND stored.collection = batch.collection \
                   AND stored.entity_key = batch.entity_key \
                   AND stored.row_mac = batch.expected_row_mac",
            )
            .bind(operator)
            .bind(&self.replaces.collections)
            .bind(&self.replaces.entity_keys)
            .bind(&self.replaces.expected_row_macs)
            .bind(&self.replaces.tenant_ids)
            .bind(&self.replaces.schema_versions)
            .bind(&self.replaces.written_revisions)
            .bind(&self.replaces.value_bytes)
            .bind(&self.replaces.row_macs)
            .execute(&mut *connection)
            .await?;
            exact("replace", self.replaces.len(), replaced.rows_affected())?;
        }
        if self.inserts.len() > 0 {
            let inserted = sqlx::query(
                "INSERT INTO authority_entities (operator_principal, collection, entity_key, \
                     tenant_id, schema_version, written_revision, value_bytes, row_mac) \
                 SELECT $1, * FROM unnest($2::text[], $3::text[], $4::text[], $5::smallint[], \
                     $6::bigint[], $7::bytea[], $8::bytea[]) \
                 ON CONFLICT (operator_principal, collection, entity_key) DO NOTHING",
            )
            .bind(operator)
            .bind(&self.inserts.collections)
            .bind(&self.inserts.entity_keys)
            .bind(&self.inserts.tenant_ids)
            .bind(&self.inserts.schema_versions)
            .bind(&self.inserts.written_revisions)
            .bind(&self.inserts.value_bytes)
            .bind(&self.inserts.row_macs)
            .execute(&mut *connection)
            .await?;
            exact("insert", self.inserts.len(), inserted.rows_affected())?;
        }
        if !self.token_deletes.is_empty() {
            let deleted = sqlx::query(
                "DELETE FROM authority_tokens \
                 WHERE operator_principal = $1 AND verifier = ANY($2::text[])",
            )
            .bind(operator)
            .bind(&self.token_deletes)
            .execute(&mut *connection)
            .await?;
            exact(
                "token delete",
                self.token_deletes.len(),
                deleted.rows_affected(),
            )?;
        }
        if !self.tokens.verifiers.is_empty() {
            let inserted = sqlx::query(
                "INSERT INTO authority_tokens (operator_principal, verifier, client_id, \
                     expires_at_unix_seconds, issued_revision, value_bytes, row_mac) \
                 SELECT $1, * FROM unnest($2::text[], $3::text[], $4::bigint[], $5::bigint[], \
                     $6::bytea[], $7::bytea[]) \
                 ON CONFLICT (operator_principal, verifier) DO NOTHING",
            )
            .bind(operator)
            .bind(&self.tokens.verifiers)
            .bind(&self.tokens.client_ids)
            .bind(&self.tokens.expires_at)
            .bind(&self.tokens.issued_revisions)
            .bind(&self.tokens.value_bytes)
            .bind(&self.tokens.row_macs)
            .execute(&mut *connection)
            .await?;
            exact(
                "token insert",
                self.tokens.verifiers.len(),
                inserted.rows_affected(),
            )?;
        }
        Ok(())
    }
}

fn exact(kind: &str, expected: usize, affected: u64) -> Result<(), AttemptError> {
    if affected == expected as u64 {
        Ok(())
    } else {
        Err(AttemptError::Refused(authority_write_miss(
            kind, expected, affected,
        )))
    }
}

fn unix_seconds_for_row(value: u64, label: &str) -> Result<i64, StoreError> {
    i64::try_from(value).map_err(|_| StoreError::RecordRefused {
        reason: format!("{label} is not PostgreSQL-representable"),
    })
}

fn corrupt(label: &str, detail: impl std::fmt::Display) -> StoreError {
    StoreError::Backend {
        reason: format!("stored {label} row is invalid: {detail}"),
    }
}

fn mac_from_row(bytes: Vec<u8>, label: &str) -> Result<[u8; AUTHORITY_ROW_MAC_BYTES], StoreError> {
    bytes
        .try_into()
        .map_err(|bytes: Vec<u8>| corrupt(label, format!("row MAC is {} bytes", bytes.len())))
}

/// Decode one stored entity row, failing closed on any value its column checks should have
/// refused (a negative `SMALLINT`/`BIGINT` included).
fn entity_from_row(row: &sqlx::postgres::PgRow) -> Result<EntityRow, StoreError> {
    const LABEL: &str = "authority entity";
    let schema_version: i16 = row.try_get("schema_version").map_err(read_failed)?;
    let written_revision: i64 = row.try_get("written_revision").map_err(read_failed)?;
    let entity = EntityRow {
        collection: row.try_get("collection").map_err(read_failed)?,
        entity_key: row.try_get("entity_key").map_err(read_failed)?,
        tenant_id: row.try_get("tenant_id").map_err(read_failed)?,
        schema_version: u16::try_from(schema_version)
            .map_err(|_| corrupt(LABEL, format!("schema version {schema_version}")))?,
        written_revision: revision_from_row(written_revision)?,
        value_bytes: row.try_get("value_bytes").map_err(read_failed)?,
        row_mac: mac_from_row(row.try_get("row_mac").map_err(read_failed)?, LABEL)?,
    };
    check_entity_row(&entity).map_err(|error| corrupt(LABEL, error))?;
    Ok(entity)
}

fn token_from_row(row: &sqlx::postgres::PgRow) -> Result<TokenRow, StoreError> {
    const LABEL: &str = "authority token";
    let expires_at: i64 = row
        .try_get("expires_at_unix_seconds")
        .map_err(read_failed)?;
    let issued_revision: i64 = row.try_get("issued_revision").map_err(read_failed)?;
    let token = TokenRow {
        verifier: row.try_get("verifier").map_err(read_failed)?,
        client_id: row.try_get("client_id").map_err(read_failed)?,
        expires_at_unix_seconds: u64::try_from(expires_at)
            .map_err(|_| corrupt(LABEL, format!("expiry {expires_at}")))?,
        issued_revision: revision_from_row(issued_revision)?,
        value_bytes: row.try_get("value_bytes").map_err(read_failed)?,
        row_mac: mac_from_row(row.try_get("row_mac").map_err(read_failed)?, LABEL)?,
    };
    check_token_row(&token).map_err(|error| corrupt(LABEL, error))?;
    Ok(token)
}

fn page_limit(limit: usize) -> Result<i64, StoreError> {
    check_authority_page_limit(limit)?;
    i64::try_from(limit).map_err(|_| StoreError::RecordRefused {
        reason: "authority page size is not PostgreSQL-representable".to_owned(),
    })
}

/// One keyset page and the head revision, in one statement. The single-row outer relation
/// keeps the revision when the page is empty.
async fn entity_page(
    connection: &mut PgConnection,
    operator: &str,
    after: Option<&EntityKey>,
    limit: i64,
) -> Result<AuthorityEntityPage, StoreError> {
    const COLUMNS: &str = "collection, entity_key, tenant_id, schema_version, written_revision, \
                           value_bytes, row_mac";
    let keyset = if after.is_some() {
        "AND (collection, entity_key) > ($3::text COLLATE \"C\", $4::text COLLATE \"C\")"
    } else {
        "AND $3::text IS NULL AND $4::text IS NULL"
    };
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT (SELECT revision FROM service_snapshots WHERE operator_principal = $1) \
             AS head_revision, page.* \
         FROM (SELECT) AS one LEFT JOIN LATERAL ( \
             SELECT {COLUMNS} FROM authority_entities WHERE operator_principal = $1 {keyset} \
             ORDER BY collection, entity_key LIMIT $2) AS page ON TRUE \
         ORDER BY page.collection, page.entity_key"
    )))
    .bind(operator)
    .bind(limit)
    .bind(after.map(|key| key.collection.as_str()))
    .bind(after.map(|key| key.entity_key.as_str()))
    .fetch_all(connection)
    .await
    .map_err(read_failed)?;
    let mut page = AuthorityEntityPage::default();
    for row in &rows {
        if page.revision.is_none() {
            page.revision = row
                .try_get::<Option<i64>, _>("head_revision")
                .map_err(read_failed)?
                .map(revision_from_row)
                .transpose()?;
        }
        if row
            .try_get::<Option<String>, _>("collection")
            .map_err(read_failed)?
            .is_some()
        {
            page.rows.push(entity_from_row(row)?);
        }
    }
    Ok(page)
}

async fn token_page(
    connection: &mut PgConnection,
    operator: &str,
    after: Option<&str>,
    limit: i64,
) -> Result<AuthorityTokenPage, StoreError> {
    let rows = sqlx::query(
        "SELECT (SELECT revision FROM service_snapshots WHERE operator_principal = $1) \
             AS head_revision, page.* \
         FROM (SELECT) AS one LEFT JOIN LATERAL ( \
             SELECT verifier, client_id, expires_at_unix_seconds, issued_revision, value_bytes, \
                 row_mac \
             FROM authority_tokens WHERE operator_principal = $1 \
               AND ($3::text IS NULL OR verifier > $3::text COLLATE \"C\") \
             ORDER BY verifier LIMIT $2) AS page ON TRUE \
         ORDER BY page.verifier",
    )
    .bind(operator)
    .bind(limit)
    .bind(after)
    .fetch_all(connection)
    .await
    .map_err(read_failed)?;
    let mut page = AuthorityTokenPage::default();
    for row in &rows {
        if page.revision.is_none() {
            page.revision = row
                .try_get::<Option<i64>, _>("head_revision")
                .map_err(read_failed)?
                .map(revision_from_row)
                .transpose()?;
        }
        if row
            .try_get::<Option<String>, _>("verifier")
            .map_err(read_failed)?
            .is_some()
        {
            page.rows.push(token_from_row(row)?);
        }
    }
    Ok(page)
}

/// Rows the next snapshot page fetches: one past the ceiling, so an excess is seen without
/// reading further.
fn snapshot_page_limit(limit: u64, held: usize) -> i64 {
    let remaining = limit.saturating_sub(held as u64).saturating_add(1);
    i64::try_from(remaining.min(MAX_AUTHORITY_PAGE_ROWS as u64)).unwrap_or(i64::MAX)
}

impl PostgresStore {
    // Writer pool, like `get_service_snapshot`: these are the single writer's start-up reads.
    pub(crate) async fn authority_entities_page_impl(
        &self,
        operator: &OperatorPrincipal,
        after: Option<&EntityKey>,
        limit: usize,
    ) -> Result<AuthorityEntityPage, StoreError> {
        let limit = page_limit(limit)?;
        if let Some(after) = after {
            check_entity_key(after)?;
        }
        let mut connection = self.writer.acquire().await.map_err(read_failed)?;
        entity_page(&mut connection, operator.as_str(), after, limit).await
    }

    pub(crate) async fn authority_tokens_page_impl(
        &self,
        operator: &OperatorPrincipal,
        after: Option<&str>,
        limit: usize,
    ) -> Result<AuthorityTokenPage, StoreError> {
        let limit = page_limit(limit)?;
        if let Some(after) = after {
            check_token_verifier(after)?;
        }
        let mut connection = self.writer.acquire().await.map_err(read_failed)?;
        token_page(&mut connection, operator.as_str(), after, limit).await
    }

    /// One statement, so one snapshot. The newest history row is read by primary key
    /// `(operator_principal, event_position)`: every writer stamps the head revision it fenced
    /// or read in the same serializable transaction, the head revision only grows, and
    /// positions come from the operator's high-water row, so revisions never decrease along
    /// positions. The highest receipt revision is one backward step of
    /// `operations_revision_idx` `(operator_principal, service_revision)`; a receipt exists
    /// exactly when it has one.
    pub(crate) async fn authority_start_probe_impl(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<AuthorityStartProbe, StoreError> {
        let row = sqlx::query(
            "SELECT (SELECT service_revision FROM business_history \
                     WHERE operator_principal = $1 ORDER BY event_position DESC LIMIT 1) \
                 AS history_revision, \
                 (SELECT service_revision FROM operations \
                     WHERE operator_principal = $1 ORDER BY service_revision DESC LIMIT 1) \
                 AS operation_revision",
        )
        .bind(operator.as_str())
        .fetch_one(&self.writer)
        .await
        .map_err(read_failed)?;
        let business_history_max_revision = row
            .try_get::<Option<i64>, _>("history_revision")
            .map_err(read_failed)?
            .map(revision_from_row)
            .transpose()?;
        let operation_max_revision = row
            .try_get::<Option<i64>, _>("operation_revision")
            .map_err(read_failed)?
            .map(revision_from_row)
            .transpose()?;
        Ok(AuthorityStartProbe {
            business_history_max_revision,
            operation_max_revision,
            has_operations: operation_max_revision.is_some(),
            has_business_history: business_history_max_revision.is_some(),
        })
    }

    /// Head, entity pages and token pages inside one `REPEATABLE READ READ ONLY`
    /// transaction: every statement reads the snapshot its first statement took.
    pub(crate) async fn authority_snapshot_impl(
        &self,
        operator: &OperatorPrincipal,
        limits: AuthoritySnapshotLimits,
    ) -> Result<AuthoritySnapshotRead, StoreError> {
        let operator = operator.as_str();
        let mut connection = self.writer.acquire().await.map_err(read_failed)?;
        let mut transaction = sqlx::Connection::begin_with(
            &mut *connection,
            "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY",
        )
        .await
        .map_err(read_failed)?;
        let head = read_service_snapshot(&mut *transaction, operator).await?;
        let mut entities: Vec<EntityRow> = Vec::new();
        loop {
            let limit = snapshot_page_limit(limits.max_entity_rows, entities.len());
            let after = entities.last().map(EntityRow::key);
            let page = entity_page(&mut transaction, operator, after.as_ref(), limit).await?;
            let short = (page.rows.len() as i64) < limit;
            entities.extend(page.rows);
            if entities.len() as u64 > limits.max_entity_rows {
                transaction.rollback().await.map_err(read_failed)?;
                return Ok(AuthoritySnapshotRead::EntityRowsExceedLimit);
            }
            if short {
                break;
            }
        }
        let mut tokens: Vec<TokenRow> = Vec::new();
        loop {
            let limit = snapshot_page_limit(limits.max_token_rows, tokens.len());
            let after = tokens.last().map(|row| row.verifier.clone());
            let page = token_page(&mut transaction, operator, after.as_deref(), limit).await?;
            let short = (page.rows.len() as i64) < limit;
            tokens.extend(page.rows);
            if tokens.len() as u64 > limits.max_token_rows {
                transaction.rollback().await.map_err(read_failed)?;
                return Ok(AuthoritySnapshotRead::TokenRowsExceedLimit);
            }
            if short {
                break;
            }
        }
        transaction.rollback().await.map_err(read_failed)?;
        Ok(AuthoritySnapshotRead::Complete(AuthoritySnapshot {
            head,
            entities,
            tokens,
        }))
    }
}
