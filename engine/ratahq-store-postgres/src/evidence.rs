//! Immutable evidence records, lifecycle transitions, delivery bindings, erasure and
//! continuity rosters.

use crate::PostgresStore;
use crate::journal::{append_journal, tenant_journal_high_water_on};
use crate::rows::{
    now_unix_seconds, read_failed, revision_for_row, revision_from_row, verify_bytes_digest,
};
use crate::transaction::AttemptError;
use ratahq_store::{
    EvidenceDeliveryKey, EvidenceDeliveryPage, EvidenceErasureRequest, EvidencePayload,
    EvidencePutOutcome, EvidenceRecordEnvelope, EvidenceRecordKey, EvidenceRecordPage,
    EvidenceSnapshotCut, EvidenceTransitionEnvelope, EvidenceTransitionPage, EvidenceV2Store,
    MAX_EVIDENCE_LIFECYCLE_REVISION, MAX_EVIDENCE_PAGE_ROWS, SealedContinuityRoster,
    SnapshotRevision, StoreError, StoreEvent, StoredContinuityRoster, StoredEvidenceRecord,
    StoredEvidenceRecordCoordinate, StoredEvidenceTransition, StoredEvidenceTransitionCoordinate,
    TenantJournalRecord, bytes_sha256, check_continuity_roster, check_evidence_delivery_key,
    check_evidence_erasure_request, check_evidence_page_limit, check_evidence_record_envelope,
    check_evidence_record_key, check_evidence_transition_envelope, check_sha256, check_store_key,
    evidence_record_witness_mismatch, evidence_transition_witness_mismatch,
};
use sqlx::{PgConnection, Row};
use std::collections::BTreeMap;

/// Decode the 32 raw digest bytes from a `sha256:<64 hex>` witness for storing in `payload_sha256`.
fn sha256_bytes_from_digest(digest: &str) -> Result<[u8; 32], StoreError> {
    let hex = digest
        .strip_prefix("sha256:")
        .ok_or_else(|| StoreError::Backend {
            reason: "evidence digest is missing sha256: prefix".to_owned(),
        })?;
    if hex.len() != 64 {
        return Err(StoreError::Backend {
            reason: format!("evidence digest hex length is {}, expected 64", hex.len()),
        });
    }
    let mut out = [0_u8; 32];
    let bytes = hex.as_bytes();
    for (index, slot) in out.iter_mut().enumerate() {
        let hi = hex_nibble(bytes[index * 2])?;
        let lo = hex_nibble(bytes[index * 2 + 1])?;
        *slot = (hi << 4) | lo;
    }
    Ok(out)
}

fn hex_nibble(byte: u8) -> Result<u8, StoreError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        _ => Err(StoreError::Backend {
            reason: "evidence digest contains non-hex byte".to_owned(),
        }),
    }
}

fn evidence_page_limit(limit: usize) -> Result<i64, StoreError> {
    check_evidence_page_limit(limit)?;
    i64::try_from(limit).map_err(|_| StoreError::RecordRefused {
        reason: "evidence page size is not PostgreSQL-representable".to_owned(),
    })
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
    let content_sha256 = record_bytes.as_deref().map(bytes_sha256);
    let tombstone_bytes_sha256 = tombstone_bytes.as_deref().map(bytes_sha256);
    if let Some(mismatch) = evidence_record_witness_mismatch(
        &record_sha256,
        content_sha256.as_deref(),
        tombstone_bytes_sha256.as_deref(),
        tombstone_sha256.as_deref(),
    ) {
        return Err(mismatch.into_store_error(&format!("{record_kind}/{record_id}")));
    }
    let payload = match (record_bytes, tombstone_bytes) {
        (Some(record_bytes), None) => EvidencePayload::Available { record_bytes },
        (None, Some(tombstone_bytes)) => EvidencePayload::Erased { tombstone_bytes },
        _ => {
            return Err(ratahq_store::EvidenceWitnessMismatch::PayloadForm
                .into_store_error(&format!("{record_kind}/{record_id}")));
        }
    };
    Ok(StoredEvidenceRecord {
        tenant_id: tenant_id.clone(),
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
        tombstone_sha256,
    })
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
    if let Some(mismatch) =
        evidence_transition_witness_mismatch(&transition_sha256, &bytes_sha256(&transition_bytes))
    {
        return Err(mismatch.into_store_error(&transition_id));
    }
    Ok(StoredEvidenceTransition {
        tenant_id: tenant_id.clone(),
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

/// Rebuild one record's payload-free coordinates from a row whose payload digests were
/// recomputed by PostgreSQL. Fails closed on the same payload-form and digest rules as
/// `evidence_record_row`, but the payload bytes never leave the database.
fn evidence_record_coordinate_row(
    row: &sqlx::postgres::PgRow,
) -> Result<StoredEvidenceRecordCoordinate, StoreError> {
    let record_kind: String = row.try_get("record_kind").map_err(read_failed)?;
    let record_id: String = row.try_get("record_id").map_err(read_failed)?;
    let tenant_id: String = row.try_get("tenant_id").map_err(read_failed)?;
    let key_epoch: i64 = row.try_get("key_epoch").map_err(read_failed)?;
    let idempotency_key: String = row.try_get("idempotency_key").map_err(read_failed)?;
    let record_sha256: String = row.try_get("record_sha256").map_err(read_failed)?;
    let record_bytes_sha256: Option<String> =
        row.try_get("record_bytes_sha256").map_err(read_failed)?;
    let tombstone_bytes_sha256: Option<String> =
        row.try_get("tombstone_bytes_sha256").map_err(read_failed)?;
    let tombstone_sha256: Option<String> = row.try_get("tombstone_sha256").map_err(read_failed)?;
    let lifecycle_revision: i64 = row.try_get("lifecycle_revision").map_err(read_failed)?;
    if let Some(mismatch) = evidence_record_witness_mismatch(
        &record_sha256,
        record_bytes_sha256.as_deref(),
        tombstone_bytes_sha256.as_deref(),
        tombstone_sha256.as_deref(),
    ) {
        return Err(mismatch.into_store_error(&format!("{record_kind}/{record_id}")));
    }
    let erased = tombstone_sha256.is_some();
    Ok(StoredEvidenceRecordCoordinate {
        tenant_id: tenant_id.clone(),
        record_kind,
        record_id,
        record_sha256,
        delivery: EvidenceDeliveryKey {
            tenant_id,
            key_epoch: evidence_epoch_from_row(key_epoch)?,
            idempotency_key,
        },
        erased,
        lifecycle_revision: evidence_lifecycle_revision_from_row(lifecycle_revision)?,
        tombstone_sha256,
    })
}

fn evidence_transition_coordinate_row(
    row: &sqlx::postgres::PgRow,
) -> Result<StoredEvidenceTransitionCoordinate, StoreError> {
    let transition_id: String = row.try_get("transition_id").map_err(read_failed)?;
    let target_kind: String = row.try_get("target_kind").map_err(read_failed)?;
    let target_id: String = row.try_get("target_id").map_err(read_failed)?;
    let tenant_id: String = row.try_get("tenant_id").map_err(read_failed)?;
    let key_epoch: i64 = row.try_get("key_epoch").map_err(read_failed)?;
    let idempotency_key: String = row.try_get("idempotency_key").map_err(read_failed)?;
    let transition_sha256: String = row.try_get("transition_sha256").map_err(read_failed)?;
    let recomputed: String = row
        .try_get("transition_bytes_sha256")
        .map_err(read_failed)?;
    if let Some(mismatch) = evidence_transition_witness_mismatch(&transition_sha256, &recomputed) {
        return Err(mismatch.into_store_error(&transition_id));
    }
    Ok(StoredEvidenceTransitionCoordinate {
        tenant_id: tenant_id.clone(),
        transition_id,
        target_kind,
        target_id,
        transition_sha256,
        delivery: EvidenceDeliveryKey {
            tenant_id,
            key_epoch: evidence_epoch_from_row(key_epoch)?,
            idempotency_key,
        },
    })
}

/// Taken by a retried evidence write. Different tenants' writes conflict on shared index pages,
/// not on each other's rows. Every evidence write locks this table before it writes anything:
/// a record by its insert, a transition by `FOR UPDATE`, an erasure by its update, and a roster
/// by [`ROSTER_LOCK`]. All of these conflict with `EXCLUSIVE`; plain reads do not.
const RETRY_LOCK: &str = "LOCK TABLE evidence_records IN EXCLUSIVE MODE";

/// A roster replacement writes no evidence record, but it appends to the same journal.
const ROSTER_LOCK: &str = "LOCK TABLE evidence_records IN ROW SHARE MODE";

impl EvidenceV2Store for PostgresStore {
    async fn put_evidence_record(
        &self,
        envelope: &EvidenceRecordEnvelope,
    ) -> Result<EvidencePutOutcome, StoreError> {
        check_evidence_record_envelope(envelope)?;
        let digest = bytes_sha256(&envelope.record_bytes);
        let payload_sha256 = sha256_bytes_from_digest(&digest)?.to_vec();
        let recorded_at = now_unix_seconds()?;
        let envelope = envelope.clone();

        self.evidence_writer_handle()
            .in_serializable_transaction(RETRY_LOCK, move |connection| {
                let (digest, payload_sha256, envelope) =
                    (digest.clone(), payload_sha256.clone(), envelope.clone());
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
                    let existing = sqlx::query(
                        "SELECT record_sha256, (record_bytes IS NULL) AS erased \
                         FROM evidence_records \
                         WHERE tenant_id = $1 AND record_kind = $2 AND record_id = $3",
                    )
                    .bind(&envelope.delivery.tenant_id)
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
                          lifecycle_revision, payload_sha256) \
                         VALUES ($1, $2, $3, $4, $5, $6, $7, NULL, NULL, 0, $8)",
                    )
                    .bind(&envelope.record_kind)
                    .bind(&envelope.record_id)
                    .bind(&envelope.delivery.tenant_id)
                    .bind(key_epoch)
                    .bind(&envelope.delivery.idempotency_key)
                    .bind(&digest)
                    .bind(&envelope.record_bytes)
                    .bind(&payload_sha256)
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
                            tenant_id: envelope.delivery.tenant_id.clone(),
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
        tenant_id: &str,
        record_kind: &str,
        record_id: &str,
    ) -> Result<Option<StoredEvidenceRecord>, StoreError> {
        check_store_key(tenant_id, "evidence tenant id")?;
        check_store_key(record_kind, "evidence record kind")?;
        check_store_key(record_id, "evidence record id")?;
        let row = sqlx::query(
            "SELECT record_kind, record_id, tenant_id, key_epoch, idempotency_key, \
             record_sha256, record_bytes, tombstone_bytes, tombstone_sha256, lifecycle_revision \
             FROM evidence_records \
             WHERE tenant_id = $1 AND record_kind = $2 AND record_id = $3",
        )
        .bind(tenant_id)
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

    async fn list_evidence_records(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceRecord>, StoreError> {
        check_store_key(tenant_id, "evidence tenant id")?;
        let rows = sqlx::query(
            "SELECT record_kind, record_id, tenant_id, key_epoch, idempotency_key, \
             record_sha256, record_bytes, tombstone_bytes, tombstone_sha256, lifecycle_revision \
             FROM evidence_records WHERE tenant_id = $1 \
             ORDER BY record_kind, record_id",
        )
        .bind(tenant_id)
        .fetch_all(&self.pool)
        .await
        .map_err(read_failed)?;
        rows.iter().map(evidence_record_row).collect()
    }

    async fn list_evidence_record_coordinates(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceRecordCoordinate>, StoreError> {
        check_store_key(tenant_id, "evidence tenant id")?;
        let rows = sqlx::query(
            "SELECT record_kind, record_id, tenant_id, key_epoch, idempotency_key, record_sha256, \
             'sha256:' || encode(sha256(record_bytes), 'hex') AS record_bytes_sha256, \
             'sha256:' || encode(sha256(tombstone_bytes), 'hex') AS tombstone_bytes_sha256, \
             tombstone_sha256, lifecycle_revision \
             FROM evidence_records WHERE tenant_id = $1 \
             ORDER BY record_kind, record_id",
        )
        .bind(tenant_id)
        .fetch_all(&self.pool)
        .await
        .map_err(read_failed)?;
        rows.iter().map(evidence_record_coordinate_row).collect()
    }

    async fn put_evidence_transition(
        &self,
        envelope: &EvidenceTransitionEnvelope,
    ) -> Result<EvidencePutOutcome, StoreError> {
        check_evidence_transition_envelope(envelope)?;
        let digest = bytes_sha256(&envelope.transition_bytes);
        let payload_sha256 = sha256_bytes_from_digest(&digest)?.to_vec();
        let recorded_at = now_unix_seconds()?;
        let envelope = envelope.clone();

        self.evidence_writer_handle()
            .in_serializable_transaction(RETRY_LOCK, move |connection| {
                let (digest, payload_sha256, envelope) =
                    (digest.clone(), payload_sha256.clone(), envelope.clone());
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
                    let target_row = sqlx::query(
                        "SELECT lifecycle_revision FROM evidence_records \
                         WHERE tenant_id = $1 AND record_kind = $2 AND record_id = $3 FOR UPDATE",
                    )
                    .bind(&envelope.delivery.tenant_id)
                    .bind(&envelope.target_kind)
                    .bind(&envelope.target_id)
                    .fetch_optional(&mut *connection)
                    .await?;
                    // The target lookup is partition-scoped: a record identity stored only
                    // under another tenant resolves as "not stored" here.
                    let Some(target_row) = target_row else {
                        return Err(AttemptError::Refused(StoreError::RecordRefused {
                            reason: format!(
                                "evidence transition targets record {}/{} which is not stored",
                                envelope.target_kind, envelope.target_id
                            ),
                        }));
                    };
                    let stored_revision: i64 = target_row
                        .try_get("lifecycle_revision")
                        .map_err(read_failed)?;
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
                         WHERE tenant_id = $1 AND transition_id = $2",
                    )
                    .bind(&envelope.delivery.tenant_id)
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
                          idempotency_key, transition_sha256, transition_bytes, payload_sha256) \
                         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
                    )
                    .bind(&envelope.transition_id)
                    .bind(&envelope.target_kind)
                    .bind(&envelope.target_id)
                    .bind(&envelope.delivery.tenant_id)
                    .bind(key_epoch)
                    .bind(&envelope.delivery.idempotency_key)
                    .bind(&digest)
                    .bind(&envelope.transition_bytes)
                    .bind(&payload_sha256)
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
                        "UPDATE evidence_records SET lifecycle_revision = $4 \
                     WHERE tenant_id = $1 AND record_kind = $2 AND record_id = $3",
                    )
                    .bind(&envelope.delivery.tenant_id)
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
                            tenant_id: envelope.delivery.tenant_id.clone(),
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
        tenant_id: &str,
        transition_id: &str,
    ) -> Result<Option<StoredEvidenceTransition>, StoreError> {
        check_store_key(tenant_id, "evidence tenant id")?;
        check_store_key(transition_id, "evidence transition id")?;
        let row = sqlx::query(
            "SELECT transition_id, target_kind, target_id, tenant_id, key_epoch, \
             idempotency_key, transition_sha256, transition_bytes \
             FROM evidence_transitions WHERE tenant_id = $1 AND transition_id = $2",
        )
        .bind(tenant_id)
        .bind(transition_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(read_failed)?;
        let Some(row) = row else {
            return Ok(None);
        };
        evidence_transition_row(&row).map(Some)
    }

    async fn list_evidence_transitions(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceTransition>, StoreError> {
        check_store_key(tenant_id, "evidence tenant id")?;
        let rows = sqlx::query(
            "SELECT transition_id, target_kind, target_id, tenant_id, key_epoch, \
             idempotency_key, transition_sha256, transition_bytes \
             FROM evidence_transitions WHERE tenant_id = $1 ORDER BY transition_id",
        )
        .bind(tenant_id)
        .fetch_all(&self.pool)
        .await
        .map_err(read_failed)?;
        rows.iter().map(evidence_transition_row).collect()
    }

    async fn erase_evidence_record(
        &self,
        request: &EvidenceErasureRequest,
    ) -> Result<(), StoreError> {
        check_evidence_erasure_request(request)?;
        let tombstone_sha256 = bytes_sha256(&request.tombstone_bytes);
        let payload_sha256 = sha256_bytes_from_digest(&tombstone_sha256)?.to_vec();
        let recorded_at = now_unix_seconds()?;
        let request = request.clone();

        self.evidence_writer_handle()
            .in_serializable_transaction(RETRY_LOCK, move |connection| {
                let (tombstone_sha256, payload_sha256, request) = (
                    tombstone_sha256.clone(),
                    payload_sha256.clone(),
                    request.clone(),
                );
                Box::pin(async move {
                    // Erasure authority is grounded in the stored transition: it must exist
                    // and target exactly the record the erasure names.
                    let transition = sqlx::query(
                        "SELECT target_kind, target_id FROM evidence_transitions \
                         WHERE tenant_id = $1 AND transition_id = $2",
                    )
                    .bind(&request.tenant_id)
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
                    let target_kind: String =
                        transition.try_get("target_kind").map_err(read_failed)?;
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
                         FROM evidence_records \
                         WHERE tenant_id = $1 AND record_kind = $2 AND record_id = $3",
                    )
                    .bind(&request.tenant_id)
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
                         SET record_bytes = NULL, tombstone_bytes = $4, tombstone_sha256 = $5, \
                             payload_sha256 = $6 \
                         WHERE tenant_id = $1 AND record_kind = $2 AND record_id = $3",
                    )
                    .bind(&request.tenant_id)
                    .bind(&request.record_kind)
                    .bind(&request.record_id)
                    .bind(&request.tombstone_bytes)
                    .bind(&tombstone_sha256)
                    .bind(&payload_sha256)
                    .execute(&mut *connection)
                    .await?;
                    append_journal(
                        connection,
                        recorded_at,
                        StoreEvent::EvidenceRecordErased {
                            tenant_id: request.tenant_id,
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

    async fn list_evidence_transition_coordinates(
        &self,
        tenant_id: &str,
    ) -> Result<Vec<StoredEvidenceTransitionCoordinate>, StoreError> {
        check_store_key(tenant_id, "evidence tenant id")?;
        let rows = sqlx::query(
            "SELECT transition_id, target_kind, target_id, tenant_id, key_epoch, \
             idempotency_key, transition_sha256, \
             'sha256:' || encode(sha256(transition_bytes), 'hex') AS transition_bytes_sha256 \
             FROM evidence_transitions WHERE tenant_id = $1 ORDER BY transition_id",
        )
        .bind(tenant_id)
        .fetch_all(&self.pool)
        .await
        .map_err(read_failed)?;
        rows.iter()
            .map(evidence_transition_coordinate_row)
            .collect()
    }

    async fn list_evidence_deliveries(
        &self,
        tenant_id: &str,
    ) -> Result<BTreeMap<EvidenceDeliveryKey, String>, StoreError> {
        check_store_key(tenant_id, "evidence tenant id")?;
        let rows = sqlx::query(
            "SELECT tenant_id, key_epoch, idempotency_key, bound_sha256 \
             FROM evidence_deliveries WHERE tenant_id = $1 ORDER BY key_epoch, idempotency_key",
        )
        .bind(tenant_id)
        .fetch_all(&self.pool)
        .await
        .map_err(read_failed)?;
        let mut deliveries = BTreeMap::new();
        for row in &rows {
            let tenant_id: String = row.try_get("tenant_id").map_err(read_failed)?;
            let key_epoch: i64 = row.try_get("key_epoch").map_err(read_failed)?;
            let idempotency_key: String = row.try_get("idempotency_key").map_err(read_failed)?;
            let bound_sha256: String = row.try_get("bound_sha256").map_err(read_failed)?;
            let key = EvidenceDeliveryKey {
                tenant_id,
                key_epoch: evidence_epoch_from_row(key_epoch)?,
                idempotency_key,
            };
            check_evidence_delivery_key(&key).map_err(|error| StoreError::Backend {
                reason: format!("stored evidence delivery key is corrupt: {error}"),
            })?;
            check_sha256(&bound_sha256, "evidence delivery bound digest").map_err(|error| {
                StoreError::Backend {
                    reason: format!("stored evidence delivery digest is corrupt: {error}"),
                }
            })?;
            deliveries.insert(key, bound_sha256);
        }
        Ok(deliveries)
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

        self.evidence_writer_handle()
            .in_serializable_transaction(RETRY_LOCK, move |connection| {
                let (tenant_id, digest, roster) =
                    (tenant_id.clone(), digest.clone(), roster.clone());
                Box::pin(async move {
                    sqlx::query(ROSTER_LOCK).execute(&mut *connection).await?;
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
        let mut connection = self.pool.acquire().await.map_err(read_failed)?;
        continuity_roster_on(&mut connection, tenant_id).await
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

    async fn tenant_journal_high_water_since(
        &self,
        tenant_id: &str,
        verified_floor: u64,
    ) -> Result<u64, StoreError> {
        self.tenant_journal_high_water_since_impl(tenant_id, verified_floor)
            .await
    }

    async fn evidence_records_page(
        &self,
        tenant_id: &str,
        after: Option<&EvidenceRecordKey>,
        limit: usize,
    ) -> Result<EvidenceRecordPage, StoreError> {
        check_store_key(tenant_id, "evidence tenant id")?;
        let limit = evidence_page_limit(limit)?;
        if let Some(cursor) = after {
            check_evidence_record_key(cursor)?;
        }
        let mut connection = self.pool.acquire().await.map_err(read_failed)?;
        evidence_records_page_on(&mut connection, tenant_id, after, limit).await
    }

    async fn evidence_transitions_page(
        &self,
        tenant_id: &str,
        after: Option<&str>,
        limit: usize,
    ) -> Result<EvidenceTransitionPage, StoreError> {
        check_store_key(tenant_id, "evidence tenant id")?;
        let limit = evidence_page_limit(limit)?;
        if let Some(cursor) = after {
            check_store_key(cursor, "evidence transition id")?;
        }
        let mut connection = self.pool.acquire().await.map_err(read_failed)?;
        evidence_transitions_page_on(&mut connection, tenant_id, after, limit).await
    }

    async fn evidence_deliveries_page(
        &self,
        tenant_id: &str,
        after: Option<&EvidenceDeliveryKey>,
        limit: usize,
    ) -> Result<EvidenceDeliveryPage, StoreError> {
        check_store_key(tenant_id, "evidence tenant id")?;
        let limit = evidence_page_limit(limit)?;
        if let Some(cursor) = after {
            check_evidence_delivery_key(cursor)?;
            if cursor.tenant_id != tenant_id {
                return Err(StoreError::RecordRefused {
                    reason: "evidence delivery cursor belongs to another tenant".to_owned(),
                });
            }
        }
        let mut connection = self.pool.acquire().await.map_err(read_failed)?;
        evidence_deliveries_page_on(&mut connection, tenant_id, after, limit).await
    }

    /// Read one consistent multi-table snapshot cut of `tenant_id`'s evidence state inside a
    /// single `REPEATABLE READ READ ONLY` transaction using keyset pagination.
    async fn evidence_snapshot_cut(
        &self,
        tenant_id: &str,
    ) -> Result<EvidenceSnapshotCut, StoreError> {
        check_store_key(tenant_id, "evidence tenant id")?;
        let page_limit = evidence_page_limit(MAX_EVIDENCE_PAGE_ROWS)?;
        let mut connection = self.pool.acquire().await.map_err(read_failed)?;
        let mut transaction = sqlx::Connection::begin_with(
            &mut *connection,
            "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY",
        )
        .await
        .map_err(read_failed)?;
        let journal_high_water = tenant_journal_high_water_on(&mut transaction, tenant_id).await?;
        let mut records = Vec::new();
        loop {
            let after = records.last().map(StoredEvidenceRecord::key);
            let page =
                evidence_records_page_on(&mut transaction, tenant_id, after.as_ref(), page_limit)
                    .await?;
            let short = (page.rows.len() as i64) < page_limit;
            records.extend(page.rows);
            if short {
                break;
            }
        }
        let mut transitions: Vec<StoredEvidenceTransition> = Vec::new();
        loop {
            let after = transitions.last().map(|row| row.transition_id.clone());
            let page = evidence_transitions_page_on(
                &mut transaction,
                tenant_id,
                after.as_deref(),
                page_limit,
            )
            .await?;
            let short = (page.rows.len() as i64) < page_limit;
            transitions.extend(page.rows);
            if short {
                break;
            }
        }
        let mut deliveries = BTreeMap::new();
        let mut after_delivery: Option<EvidenceDeliveryKey> = None;
        loop {
            let page = evidence_deliveries_page_on(
                &mut transaction,
                tenant_id,
                after_delivery.as_ref(),
                page_limit,
            )
            .await?;
            let short = (page.rows.len() as i64) < page_limit;
            after_delivery = page.rows.last().map(|(key, _)| key.clone());
            for (key, bound) in page.rows {
                deliveries.insert(key, bound);
            }
            if short {
                break;
            }
        }
        let continuity_roster = continuity_roster_on(&mut transaction, tenant_id).await?;
        transaction.rollback().await.map_err(read_failed)?;
        Ok(EvidenceSnapshotCut {
            journal_high_water,
            records,
            transitions,
            deliveries,
            continuity_roster,
        })
    }
}

async fn continuity_roster_on(
    connection: &mut PgConnection,
    tenant_id: &str,
) -> Result<Option<StoredContinuityRoster>, StoreError> {
    let row = sqlx::query(
        "SELECT roster_bytes, roster_sha256, roster_signature, revision \
         FROM continuity_rosters WHERE tenant_id = $1",
    )
    .bind(tenant_id)
    .fetch_optional(connection)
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

async fn evidence_records_page_on(
    connection: &mut PgConnection,
    tenant_id: &str,
    after: Option<&EvidenceRecordKey>,
    limit: i64,
) -> Result<EvidenceRecordPage, StoreError> {
    let keyset = if after.is_some() {
        "AND (record_kind COLLATE \"C\", record_id COLLATE \"C\") > ($3::text COLLATE \"C\", $4::text COLLATE \"C\")"
    } else {
        "AND $3::text IS NULL AND $4::text IS NULL"
    };
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT COALESCE((SELECT MAX(tenant_sequence) FROM journal WHERE tenant_id = $1), 0) \
             AS journal_head, page.* \
         FROM (SELECT) AS one LEFT JOIN LATERAL ( \
             SELECT record_kind, record_id, tenant_id, key_epoch, idempotency_key, \
                 record_sha256, record_bytes, tombstone_bytes, tombstone_sha256, \
                 lifecycle_revision \
             FROM evidence_records WHERE tenant_id = $1 {keyset} \
             ORDER BY record_kind COLLATE \"C\", record_id COLLATE \"C\" LIMIT $2) AS page ON TRUE \
         ORDER BY page.record_kind COLLATE \"C\", page.record_id COLLATE \"C\""
    )))
    .bind(tenant_id)
    .bind(limit)
    .bind(after.map(|cursor| cursor.record_kind.as_str()))
    .bind(after.map(|cursor| cursor.record_id.as_str()))
    .fetch_all(connection)
    .await
    .map_err(read_failed)?;
    let mut page = EvidenceRecordPage::default();
    for row in &rows {
        let head: i64 = row.try_get("journal_head").map_err(read_failed)?;
        page.journal_head = u64::try_from(head).map_err(|_| StoreError::Backend {
            reason: format!("stored tenant journal head is negative: {head}"),
        })?;
        if row
            .try_get::<Option<String>, _>("record_kind")
            .map_err(read_failed)?
            .is_some()
        {
            page.rows.push(evidence_record_row(row)?);
        }
    }
    Ok(page)
}

async fn evidence_transitions_page_on(
    connection: &mut PgConnection,
    tenant_id: &str,
    after: Option<&str>,
    limit: i64,
) -> Result<EvidenceTransitionPage, StoreError> {
    let rows = sqlx::query(
        "SELECT COALESCE((SELECT MAX(tenant_sequence) FROM journal WHERE tenant_id = $1), 0) \
             AS journal_head, page.* \
         FROM (SELECT) AS one LEFT JOIN LATERAL ( \
             SELECT transition_id, target_kind, target_id, tenant_id, key_epoch, \
                 idempotency_key, transition_sha256, transition_bytes \
             FROM evidence_transitions WHERE tenant_id = $1 \
               AND ($3::text IS NULL OR transition_id COLLATE \"C\" > $3::text COLLATE \"C\") \
             ORDER BY transition_id COLLATE \"C\" LIMIT $2) AS page ON TRUE \
         ORDER BY page.transition_id COLLATE \"C\"",
    )
    .bind(tenant_id)
    .bind(limit)
    .bind(after)
    .fetch_all(connection)
    .await
    .map_err(read_failed)?;
    let mut page = EvidenceTransitionPage::default();
    for row in &rows {
        let head: i64 = row.try_get("journal_head").map_err(read_failed)?;
        page.journal_head = u64::try_from(head).map_err(|_| StoreError::Backend {
            reason: format!("stored tenant journal head is negative: {head}"),
        })?;
        if row
            .try_get::<Option<String>, _>("transition_id")
            .map_err(read_failed)?
            .is_some()
        {
            page.rows.push(evidence_transition_row(row)?);
        }
    }
    Ok(page)
}

async fn evidence_deliveries_page_on(
    connection: &mut PgConnection,
    tenant_id: &str,
    after: Option<&EvidenceDeliveryKey>,
    limit: i64,
) -> Result<EvidenceDeliveryPage, StoreError> {
    let after_epoch = after
        .map(|cursor| {
            i64::try_from(cursor.key_epoch).map_err(|_| StoreError::RecordRefused {
                reason: "evidence key epoch is not PostgreSQL-representable".to_owned(),
            })
        })
        .transpose()?;
    let keyset = if after.is_some() {
        "AND (key_epoch, idempotency_key COLLATE \"C\") > ($3::bigint, $4::text COLLATE \"C\")"
    } else {
        "AND $3::bigint IS NULL AND $4::text IS NULL"
    };
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT COALESCE((SELECT MAX(tenant_sequence) FROM journal WHERE tenant_id = $1), 0) \
             AS journal_head, page.* \
         FROM (SELECT) AS one LEFT JOIN LATERAL ( \
             SELECT tenant_id, key_epoch, idempotency_key, bound_sha256 \
             FROM evidence_deliveries WHERE tenant_id = $1 {keyset} \
             ORDER BY key_epoch, idempotency_key COLLATE \"C\" LIMIT $2) AS page ON TRUE \
         ORDER BY page.key_epoch, page.idempotency_key COLLATE \"C\""
    )))
    .bind(tenant_id)
    .bind(limit)
    .bind(after_epoch)
    .bind(after.map(|cursor| cursor.idempotency_key.as_str()))
    .fetch_all(connection)
    .await
    .map_err(read_failed)?;
    let mut page = EvidenceDeliveryPage::default();
    for row in &rows {
        let head: i64 = row.try_get("journal_head").map_err(read_failed)?;
        page.journal_head = u64::try_from(head).map_err(|_| StoreError::Backend {
            reason: format!("stored tenant journal head is negative: {head}"),
        })?;
        if row
            .try_get::<Option<String>, _>("idempotency_key")
            .map_err(read_failed)?
            .is_some()
        {
            let row_tenant: String = row.try_get("tenant_id").map_err(read_failed)?;
            let key_epoch: i64 = row.try_get("key_epoch").map_err(read_failed)?;
            let idempotency_key: String = row.try_get("idempotency_key").map_err(read_failed)?;
            let bound_sha256: String = row.try_get("bound_sha256").map_err(read_failed)?;
            let key = EvidenceDeliveryKey {
                tenant_id: row_tenant,
                key_epoch: evidence_epoch_from_row(key_epoch)?,
                idempotency_key,
            };
            check_evidence_delivery_key(&key).map_err(|error| StoreError::Backend {
                reason: format!("stored evidence delivery key is corrupt: {error}"),
            })?;
            check_sha256(&bound_sha256, "evidence delivery bound digest").map_err(|error| {
                StoreError::Backend {
                    reason: format!("stored evidence delivery digest is corrupt: {error}"),
                }
            })?;
            page.rows.push((key, bound_sha256));
        }
    }
    Ok(page)
}
