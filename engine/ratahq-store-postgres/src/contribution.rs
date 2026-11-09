//! Contribution ledger reads, projection selection, and concern-local row mapping.

use crate::PostgresStore;
use crate::rows::{read_failed, revision_from_row};
use ratahq_engine::OperatorPrincipal;
use ratahq_store::{
    ContributionChainHead, ContributionProjectionCounts, ContributionProjectionFields,
    ContributionProjectionPage, ContributionProjectionQuery, ContributionProjectionState,
    ContributionRecordKind, MAX_CONTRIBUTION_PROJECTION_PAGE_BYTES, StoreError,
    StoredContributionRecord, check_contribution_projection_query, check_contribution_record_chain,
    check_contribution_record_key, check_stored_contribution_record,
};
use sqlx::Row;

/// The contribution row projection shared by ordinary reads. Numeric projection coordinates
/// are cast to text deliberately: the stored record decoder treats them as bounded decimal
/// strings before widening them to the contract's `u64` values.
pub(crate) const CONTRIBUTION_COLUMNS: &str = "sequence, kind, record_key, scope_key, record_bytes, record_sha256, chain_sha256, \
     projection_grant_id, projection_purpose, projection_recipient, \
     projection_consent_start::text, projection_consent_end::text, projection_activity_at::text, \
     projection_confidential, projection_signal_type, projection_state";

/// The same contribution row projection when the row is selected through a stable SQL alias.
/// Keep this next to [`CONTRIBUTION_COLUMNS`] so a new column cannot silently drift between
/// qualified and unqualified reads.
pub(crate) const CONTRIBUTION_COLUMNS_QUALIFIED: &str = "record.sequence, record.kind, record.record_key, record.scope_key, record.record_bytes, \
     record.record_sha256, record.chain_sha256, record.projection_grant_id, \
     record.projection_purpose, record.projection_recipient, \
     record.projection_consent_start::text, record.projection_consent_end::text, \
     record.projection_activity_at::text, record.projection_confidential, \
     record.projection_signal_type, record.projection_state";

/// The contribution projection used by the operation disposition CTE. Aliases are explicit so
/// the row can be consumed by [`contribution_row`] alongside the other CTE outputs.
pub(crate) const CONTRIBUTION_COLUMNS_LAST_RECORD: &str = "sequence, kind, record_key, scope_key, record_bytes, record_sha256, chain_sha256, \
     projection_grant_id, projection_purpose, projection_recipient, \
     projection_consent_start::text AS projection_consent_start, \
     projection_consent_end::text AS projection_consent_end, \
     projection_activity_at::text AS projection_activity_at, projection_confidential, \
     projection_signal_type, projection_state";

pub(crate) fn contribution_kind_name(kind: ContributionRecordKind) -> &'static str {
    match kind {
        ContributionRecordKind::Claim => "claim",
        ContributionRecordKind::Event => "event",
    }
}

pub(crate) fn contribution_kind_from_name(
    kind: &str,
) -> Result<ContributionRecordKind, StoreError> {
    match kind {
        "claim" => Ok(ContributionRecordKind::Claim),
        "event" => Ok(ContributionRecordKind::Event),
        _ => Err(StoreError::Backend {
            reason: "stored contribution kind is invalid".to_owned(),
        }),
    }
}

pub(crate) fn contribution_projection_state_name(
    state: ContributionProjectionState,
) -> &'static str {
    match state {
        ContributionProjectionState::Active => "active",
        ContributionProjectionState::Disputed => "disputed",
        ContributionProjectionState::Ineligible => "ineligible",
    }
}

pub(crate) fn contribution_projection_state_from_name(
    state: &str,
) -> Result<ContributionProjectionState, StoreError> {
    match state {
        "active" => Ok(ContributionProjectionState::Active),
        "disputed" => Ok(ContributionProjectionState::Disputed),
        "ineligible" => Ok(ContributionProjectionState::Ineligible),
        _ => Err(StoreError::Backend {
            reason: "stored contribution projection state is invalid".to_owned(),
        }),
    }
}

/// Disjoint aligned radix16 cover of an inclusive u64 interval. u128 admits the exclusive
/// endpoint 2^64, including the root node without overflow. At most 466 nodes: the two
/// boundary paths contribute <=15 siblings at each of 15 depths, plus <=16 at their join.
/// No timestamp rounding, raw-row boundary scan, or signed-u64 narrowing is involved.
pub(crate) fn contribution_range_cover(start: u64, end: u64) -> (Vec<i16>, Vec<String>) {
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
    let state = contribution_projection_state_from_name(&state)?;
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

pub(crate) fn contribution_row(
    row: &sqlx::postgres::PgRow,
) -> Result<StoredContributionRecord, StoreError> {
    let sequence = row.try_get::<i64, _>("sequence").map_err(read_failed)?;
    let sequence = u64::try_from(sequence)
        .ok()
        .filter(|sequence| *sequence > 0)
        .ok_or_else(|| StoreError::Backend {
            reason: "stored contribution sequence is not positive".to_owned(),
        })?;
    let kind = contribution_kind_from_name(
        row.try_get::<String, _>("kind")
            .map_err(read_failed)?
            .as_str(),
    )?;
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

impl PostgresStore {
    pub(crate) async fn list_contribution_records_impl(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Vec<StoredContributionRecord>, StoreError> {
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {CONTRIBUTION_COLUMNS} FROM contribution_records \
             WHERE operator_principal = $1 ORDER BY sequence"
        )))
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

    pub(crate) async fn contribution_chain_head_impl(
        &self,
        operator: &OperatorPrincipal,
    ) -> Result<Option<ContributionChainHead>, StoreError> {
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {CONTRIBUTION_COLUMNS} FROM contribution_records \
             WHERE operator_principal = $1 ORDER BY sequence DESC LIMIT 1"
        )))
        .bind(operator.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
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

    pub(crate) async fn latest_contribution_record_impl(
        &self,
        operator: &OperatorPrincipal,
        kind: ContributionRecordKind,
        record_key: &str,
    ) -> Result<Option<StoredContributionRecord>, StoreError> {
        check_contribution_record_key(record_key)?;
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {CONTRIBUTION_COLUMNS} \
             FROM contribution_records WHERE operator_principal = $1 AND kind = $2 AND record_key = $3 \
             ORDER BY sequence DESC LIMIT 1"
        )))
        .bind(operator.as_str())
        .bind(contribution_kind_name(kind))
        .bind(record_key)
        .fetch_optional(&self.pool).await.map_err(read_failed)?;
        row.as_ref().map(contribution_row).transpose()
    }

    pub(crate) async fn first_contribution_record_in_scope_impl(
        &self,
        operator: &OperatorPrincipal,
        kind: ContributionRecordKind,
        scope_key: &str,
    ) -> Result<Option<StoredContributionRecord>, StoreError> {
        check_contribution_record_key(scope_key)?;
        let row = sqlx::query(sqlx::AssertSqlSafe(format!(
            "SELECT {CONTRIBUTION_COLUMNS} \
             FROM contribution_records WHERE operator_principal = $1 AND kind = $2 AND scope_key = $3 \
             ORDER BY sequence LIMIT 1"
        )))
        .bind(operator.as_str())
        .bind(contribution_kind_name(kind))
        .bind(scope_key)
        .fetch_optional(&self.pool).await.map_err(read_failed)?;
        row.as_ref().map(contribution_row).transpose()
    }

    /// The self-view read: the current claim of every record key in one scope, newest first
    /// (activity time, then latest sequence) from the `contribution_projection_current_scope_recency`
    /// index, joined to its stored row by sequence and bounded to `limit + 1`.
    pub(crate) async fn contribution_scope_claims_impl(
        &self,
        operator: &OperatorPrincipal,
        scope_key: &str,
        limit: u16,
    ) -> Result<Vec<StoredContributionRecord>, StoreError> {
        check_contribution_record_key(scope_key)?;
        if limit == 0 {
            return Err(StoreError::Backend {
                reason: "contribution scope read limit must be positive".to_owned(),
            });
        }
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            r#"SELECT {CONTRIBUTION_COLUMNS_QUALIFIED}
            FROM contribution_projection_current AS current
            CROSS JOIN LATERAL (
                SELECT * FROM contribution_records
                WHERE operator_principal = $1 AND sequence = current.sequence
                LIMIT 1
            ) AS record
            WHERE current.operator_principal = $1 AND current.scope_key = $2
            ORDER BY current.projection_activity_at DESC, current.sequence DESC
            LIMIT $3"#
        )))
        .bind(operator.as_str())
        .bind(scope_key)
        .bind(i64::from(limit) + 1)
        .fetch_all(&self.pool)
        .await
        .map_err(read_failed)?;
        rows.iter().map(contribution_row).collect()
    }

    pub(crate) async fn contribution_projection_impl(
        &self,
        operator: &OperatorPrincipal,
        query: &ContributionProjectionQuery,
    ) -> Result<ContributionProjectionPage, StoreError> {
        check_contribution_projection_query(query)?;
        // One SQL statement fixes revision, grant overlap, counts and payloads to the same
        // MVCC snapshot. The exact cover costs <=466 indexed count lookups per authorized
        // scope; each eligible membership lookup stops at limit+1 before the bounded global
        // merge across scopes. Sequence is joined from current only for those merged keys, so
        // cover width does not multiply metadata probes. Payload bytes are fetched only for
        // the byte-bounded prefix that `contribution_projection_row_admitted` admits:
        // sizes are summed from stored lengths first, so an over-budget tail is never
        // transferred or decoded.
        let (levels, prefixes) = contribution_range_cover(query.period_start, query.period_end);
        let page_bytes = i64::try_from(MAX_CONTRIBUTION_PROJECTION_PAGE_BYTES).map_err(|_| {
            StoreError::Backend {
                reason: "contribution projection page budget exceeds bigint".to_owned(),
            }
        })?;
        let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
            r#"WITH partition AS MATERIALIZED (
                SELECT matched.partition_id, matched.partition_no
                FROM unnest($2::text[]) AS scopes(scope_key)
                CROSS JOIN LATERAL (
                    SELECT partition_id, partition_no FROM contribution_projection_partitions
                    WHERE partition_id = contribution_partition_id(
                        $1, scopes.scope_key, $3, $4, $5)
                      AND operator_principal = $1 AND scope_key = scopes.scope_key
                      AND projection_grant_id = $3 AND projection_purpose = $4
                      AND projection_recipient = $5
                    LIMIT 1
                ) AS matched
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
            ), merged_keys AS MATERIALIZED (
                -- The same record_key may be admitted under several authorized scopes;
                -- dedupe the union before paginating it as one global order.
                SELECT DISTINCT member.record_key
                FROM partition CROSS JOIN cover CROSS JOIN LATERAL (
                    SELECT record_key FROM contribution_projection_members
                    WHERE partition_no = partition.partition_no
                      AND node_level = cover.node_level AND node_prefix = cover.node_prefix
                      AND record_key > coalesce($8::text, '') COLLATE "C"
                    ORDER BY record_key LIMIT $9
                ) AS member
            ), keys AS MATERIALIZED (
                SELECT record_key FROM merged_keys
                ORDER BY record_key COLLATE "C" LIMIT $9
            ), page AS MATERIALIZED (
                SELECT current.sequence, keys.record_key
                FROM keys
                INNER JOIN contribution_projection_current AS current
                  ON current.operator_principal = $1
                 AND current.scope_key = ANY($2)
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
                    {CONTRIBUTION_COLUMNS_QUALIFIED}
                FROM bounded CROSS JOIN LATERAL (
                    SELECT * FROM contribution_records
                    WHERE operator_principal = $1 AND sequence = bounded.sequence
                    LIMIT 1
                ) AS record
            )
            SELECT result.*, (SELECT revision FROM service_snapshots WHERE operator_principal = $1)
                AS snapshot_revision
            FROM result ORDER BY row_kind, record_key COLLATE "C""#
        )))
        .bind(operator.as_str())
        .bind(&query.scope_keys)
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
}
