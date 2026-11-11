//! Authority rows: keyed entity rows and token rows committed with the head row.
//!
//! Design: `docs/plans/2026-11-10-authority-rows-design.md` section 3. The head is the
//! operator's `service_snapshots` row; entity and token rows are partitioned by operator and
//! written only by [`ServiceStateStore::commit_authority`](crate::ServiceStateStore::commit_authority),
//! which never appends to the store-global journal (lead decision 6). Row values and MACs are
//! opaque here: the service computes and verifies them.

use std::collections::BTreeSet;

use crate::{
    BusinessHistoryWrite, ContributionRecordWrite, OperationRecord, SealedServiceSnapshot,
    SnapshotRevision, StoreError, check_business_history_event, check_contribution_batch,
    check_operation, check_registration_archive, refused,
};

/// Entity writes, token inserts and token deletes one commit may carry. Bounds transaction and
/// statement size.
pub const MAX_ENTITY_WRITES_PER_COMMIT: usize = 16_384;
/// Entity and token value bytes one commit may carry.
pub const MAX_AUTHORITY_COMMIT_VALUE_BYTES: usize = 16 * 1024 * 1024;
/// Largest page either authority read returns; larger requests refuse.
pub const MAX_AUTHORITY_PAGE_ROWS: usize = 10_000;
/// Migration `0009` column bounds; every adapter refuses exactly what the columns refuse.
pub const MAX_AUTHORITY_COLLECTION_BYTES: usize = 128;
pub const MAX_ENTITY_KEY_BYTES: usize = 1024;
pub const MAX_ENTITY_VALUE_BYTES: usize = 1024 * 1024;
pub const MAX_TOKEN_VALUE_BYTES: usize = 8 * 1024;
pub const MAX_AUTHORITY_IDENTIFIER_BYTES: usize = 512;
/// `schema_version` is a positive PostgreSQL `SMALLINT`.
pub const MAX_ENTITY_SCHEMA_VERSION: u16 = i16::MAX as u16;
pub const AUTHORITY_ROW_MAC_BYTES: usize = 32;
/// Largest signed head a commit may write. The format-11 head is fixed-shape JSON: nine keys,
/// an operator principal of at most 128 bytes, five integers and 256 hex characters, under
/// 700 bytes in the worst case. The bound is the head's own and does not depend on the legacy
/// composite budget.
pub const MAX_AUTHORITY_HEAD_BYTES: usize = 4096;
/// The first bytes of every format-10 sealed composite an earlier build wrote to the head
/// column. That codec (deleted in R8 phase 6) serialized one fixed wire struct with
/// `serde_json::to_vec`: compact JSON in declaration order, `format_version` first and the
/// identity component's `snapshot` first inside it, in every build that wrote format 10. A
/// real composite is far larger than [`MAX_AUTHORITY_HEAD_BYTES`], so a read recognises it
/// from these bytes alone, without transferring the value.
pub const LEGACY_COMPOSITE_PREFIX: &[u8] = br#"{"format_version":10,"identity":{"snapshot":"#;

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct EntityKey {
    pub collection: String,
    pub entity_key: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EntityRow {
    pub collection: String,
    pub entity_key: String,
    pub tenant_id: Option<String>,
    pub schema_version: u16,
    /// The revision of the commit that wrote this row version.
    pub written_revision: SnapshotRevision,
    pub value_bytes: Vec<u8>,
    pub row_mac: [u8; AUTHORITY_ROW_MAC_BYTES],
}

impl EntityRow {
    pub fn key(&self) -> EntityKey {
        EntityKey {
            collection: self.collection.clone(),
            entity_key: self.entity_key.clone(),
        }
    }
}

/// One exact entity change. `Insert` must create its row; `Replace` and `Delete` must find
/// exactly one row whose stored `row_mac` equals `expected_row_mac` (design section 12,
/// adopted recommendation 3). Any miss refuses the whole commit.
#[derive(Clone, Copy, Debug)]
pub enum EntityWrite<'a> {
    Insert(&'a EntityRow),
    Replace {
        row: &'a EntityRow,
        expected_row_mac: [u8; AUTHORITY_ROW_MAC_BYTES],
    },
    Delete {
        key: &'a EntityKey,
        expected_row_mac: [u8; AUTHORITY_ROW_MAC_BYTES],
    },
}

impl EntityWrite<'_> {
    pub fn collection(&self) -> &str {
        match self {
            Self::Insert(row) | Self::Replace { row, .. } => &row.collection,
            Self::Delete { key, .. } => &key.collection,
        }
    }

    pub fn entity_key(&self) -> &str {
        match self {
            Self::Insert(row) | Self::Replace { row, .. } => &row.entity_key,
            Self::Delete { key, .. } => &key.entity_key,
        }
    }
}

/// An immutable token row, outside the authority digest (design section 6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TokenRow {
    /// 64 lowercase hex characters.
    pub verifier: String,
    pub client_id: String,
    pub expires_at_unix_seconds: u64,
    /// The revision of the commit that inserted this row.
    pub issued_revision: SnapshotRevision,
    pub value_bytes: Vec<u8>,
    pub row_mac: [u8; AUTHORITY_ROW_MAC_BYTES],
}

/// The operation receipt and everything that rides with it in one
/// [`ServiceStateStore::commit_authority`](crate::ServiceStateStore::commit_authority).
#[derive(Clone, Copy, Debug)]
pub struct OperationCommit<'a> {
    pub operation: &'a OperationRecord,
    pub prune_before_unix_seconds: u64,
    pub records: &'a [ContributionRecordWrite],
    pub expected_record_count: u64,
    pub history: &'a BusinessHistoryWrite,
}

#[derive(Clone, Copy, Debug)]
pub struct AuthorityCommit<'a> {
    pub head: &'a SealedServiceSnapshot,
    pub expected: Option<SnapshotRevision>,
    pub entities: &'a [EntityWrite<'a>],
    pub token_inserts: &'a [TokenRow],
    /// Verifiers of stored token rows to delete. Each must delete exactly one row, so the
    /// durable token set follows the writer's own pruning exactly; deletes run before inserts.
    pub token_deletes: &'a [String],
    pub operation: Option<OperationCommit<'a>>,
}

/// Rows in `(collection, entity_key)` byte order. `revision` is the head row's revision read
/// with the rows, `None` when the operator has no head.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AuthorityEntityPage {
    pub rows: Vec<EntityRow>,
    pub revision: Option<SnapshotRevision>,
}

/// Rows in verifier byte order, with the head revision read with them.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AuthorityTokenPage {
    pub rows: Vec<TokenRow>,
    pub revision: Option<SnapshotRevision>,
}

/// The operator's head, every entity row and every token row, read in one consistent
/// snapshot (design section 12, adopted recommendation 1). Entity rows are in
/// `(collection, entity_key)` byte order, tokens in verifier order.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AuthoritySnapshot {
    pub head: Option<crate::StoredServiceSnapshot>,
    pub entities: Vec<EntityRow>,
    pub tokens: Vec<TokenRow>,
}

/// Row ceilings for [`ServiceStateStore::authority_snapshot`](crate::ServiceStateStore::authority_snapshot).
/// The loader passes the head's entity count, so a store stuffed with extra rows is refused
/// without being read into memory (design section 12, adopted recommendation 2).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AuthoritySnapshotLimits {
    pub max_entity_rows: u64,
    pub max_token_rows: u64,
}

/// A complete snapshot, or the first ceiling the stored rows exceed. An exceeded read returns
/// no rows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AuthoritySnapshotRead {
    Complete(AuthoritySnapshot),
    EntityRowsExceedLimit,
    TokenRowsExceedLimit,
}

/// What start-up compares with the signed head before it trusts the rows (design section 12,
/// F4): the highest business-history revision, the highest operation-receipt revision and
/// whether any operation receipt or history row exists, all for one operator.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AuthorityStartProbe {
    /// `service_revision` of the operator's newest business-history row, `None` without rows.
    /// Revisions never decrease along event positions, so the newest row holds the maximum.
    pub business_history_max_revision: Option<SnapshotRevision>,
    /// The highest service revision stamped on any of the operator's stored operation
    /// receipts, `None` without receipts. The store stamps every receipt with the revision of
    /// the commit that wrote it, inside that commit; pruning an expired receipt removes its
    /// revision from the maximum.
    pub operation_max_revision: Option<SnapshotRevision>,
    pub has_operations: bool,
    pub has_business_history: bool,
}

fn check_text(value: &str, maximum: usize, label: &str) -> Result<(), StoreError> {
    if value.is_empty() || value.len() > maximum || value.contains('\0') {
        return refused(format!(
            "{label} must be nonempty, NUL-free and at most {maximum} bytes"
        ));
    }
    Ok(())
}

pub fn check_entity_key(key: &EntityKey) -> Result<(), StoreError> {
    check_entity_coordinates(&key.collection, &key.entity_key)
}

fn check_entity_coordinates(collection: &str, entity_key: &str) -> Result<(), StoreError> {
    check_text(
        collection,
        MAX_AUTHORITY_COLLECTION_BYTES,
        "authority entity collection",
    )?;
    check_text(entity_key, MAX_ENTITY_KEY_BYTES, "authority entity key")
}

/// The revision migration 0011 stamps on every operation receipt stored before it: the largest
/// PostgreSQL `BIGINT`. It is reserved for that meaning and is above every revision a commit can
/// assign ([`MAX_AUTHORITY_REVISION`]), so start-up refuses such a receipt whatever the head.
pub const UNVERSIONED_OPERATION_REVISION: u64 = i64::MAX as u64;

/// The highest revision a commit may assign: one below [`UNVERSIONED_OPERATION_REVISION`], so a
/// head never ties the reserved stamp. A commit past it is refused as exhausted numbering.
pub const MAX_AUTHORITY_REVISION: u64 = UNVERSIONED_OPERATION_REVISION - 1;

fn check_positive_revision(revision: SnapshotRevision, label: &str) -> Result<(), StoreError> {
    if revision.0 == 0 || revision.0 > MAX_AUTHORITY_REVISION {
        return refused(format!(
            "{label} must be positive and at most {MAX_AUTHORITY_REVISION}"
        ));
    }
    Ok(())
}

/// The shape gate every adapter applies to an entity row it writes or reads.
pub fn check_entity_row(row: &EntityRow) -> Result<(), StoreError> {
    check_entity_coordinates(&row.collection, &row.entity_key)?;
    if let Some(tenant_id) = &row.tenant_id {
        check_text(
            tenant_id,
            MAX_AUTHORITY_IDENTIFIER_BYTES,
            "authority entity tenant id",
        )?;
    }
    if row.schema_version == 0 || row.schema_version > MAX_ENTITY_SCHEMA_VERSION {
        return refused(format!(
            "authority entity schema version must be 1..={MAX_ENTITY_SCHEMA_VERSION}"
        ));
    }
    check_positive_revision(row.written_revision, "authority entity written revision")?;
    if row.value_bytes.is_empty() || row.value_bytes.len() > MAX_ENTITY_VALUE_BYTES {
        return refused(format!(
            "authority entity value must be 1..={MAX_ENTITY_VALUE_BYTES} bytes"
        ));
    }
    Ok(())
}

pub fn check_token_verifier(verifier: &str) -> Result<(), StoreError> {
    if !crate::is_lowercase_hex(verifier, 64) {
        return refused("authority token verifier must be 64 lowercase hex characters");
    }
    Ok(())
}

/// The shape gate every adapter applies to a token row it writes or reads.
pub fn check_token_row(row: &TokenRow) -> Result<(), StoreError> {
    check_token_verifier(&row.verifier)?;
    check_text(
        &row.client_id,
        MAX_AUTHORITY_IDENTIFIER_BYTES,
        "authority token client id",
    )?;
    if row.expires_at_unix_seconds > i64::MAX as u64 {
        return refused("authority token expiry is not PostgreSQL-representable");
    }
    check_positive_revision(row.issued_revision, "authority token issued revision")?;
    if row.value_bytes.is_empty() || row.value_bytes.len() > MAX_TOKEN_VALUE_BYTES {
        return refused(format!(
            "authority token value must be 1..={MAX_TOKEN_VALUE_BYTES} bytes"
        ));
    }
    Ok(())
}

/// The shape gate on the head a commit writes: nonempty and at most
/// [`MAX_AUTHORITY_HEAD_BYTES`]. The bytes are opaque here; the service verifies them.
pub fn check_authority_head(head: &SealedServiceSnapshot) -> Result<(), StoreError> {
    if head.snapshot_bytes.is_empty() || head.snapshot_bytes.len() > MAX_AUTHORITY_HEAD_BYTES {
        return refused(format!(
            "an authority head must be 1..={MAX_AUTHORITY_HEAD_BYTES} bytes"
        ));
    }
    Ok(())
}

/// The refusal both adapters return for a stored head over [`MAX_AUTHORITY_HEAD_BYTES`],
/// judged from its stored length and at most its first [`LEGACY_COMPOSITE_PREFIX`]`.len()`
/// bytes: never the value itself. An earlier build's format-10 composite is
/// [`StoreError::LegacyCompositeHead`], so start-up can name re-initialisation; any other
/// oversized value is [`StoreError::RecordRefused`].
pub fn refuse_oversized_stored_head(stored_bytes: u64, prefix: &[u8]) -> StoreError {
    if prefix.starts_with(LEGACY_COMPOSITE_PREFIX) {
        StoreError::LegacyCompositeHead { stored_bytes }
    } else {
        StoreError::RecordRefused {
            reason: format!(
                "stored authority head exceeds {MAX_AUTHORITY_HEAD_BYTES} bytes ({stored_bytes} \
                 bytes stored)"
            ),
        }
    }
}

/// The input gate both adapters apply before judging a commit: shapes, per-commit bounds,
/// one write per key, one insert per verifier, and the operation's own gates. Over-bound or
/// malformed commits refuse here, before replay, fence or any write.
pub fn check_authority_commit(commit: &AuthorityCommit<'_>) -> Result<(), StoreError> {
    check_authority_head(commit.head)?;
    let writes = commit.entities.len() + commit.token_inserts.len() + commit.token_deletes.len();
    if writes > MAX_ENTITY_WRITES_PER_COMMIT {
        return refused(format!(
            "an authority commit carries at most {MAX_ENTITY_WRITES_PER_COMMIT} entity writes, token inserts and token deletes"
        ));
    }
    let mut value_bytes = 0_usize;
    let mut keys = BTreeSet::new();
    for write in commit.entities {
        match write {
            EntityWrite::Insert(row) | EntityWrite::Replace { row, .. } => {
                check_entity_row(row)?;
                value_bytes += row.value_bytes.len();
            }
            EntityWrite::Delete { key, .. } => check_entity_key(key)?,
        }
        if !keys.insert((write.collection(), write.entity_key())) {
            return refused("an authority commit writes each entity key at most once");
        }
    }
    let mut verifiers = BTreeSet::new();
    for token in commit.token_inserts {
        check_token_row(token)?;
        value_bytes += token.value_bytes.len();
        if !verifiers.insert(token.verifier.as_str()) {
            return refused("an authority commit inserts each token verifier at most once");
        }
    }
    for verifier in commit.token_deletes {
        check_token_verifier(verifier)?;
        if !verifiers.insert(verifier.as_str()) {
            return refused(
                "an authority commit inserts or deletes each token verifier at most once",
            );
        }
    }
    if value_bytes > MAX_AUTHORITY_COMMIT_VALUE_BYTES {
        return refused(format!(
            "an authority commit carries at most {MAX_AUTHORITY_COMMIT_VALUE_BYTES} value bytes"
        ));
    }
    if let Some(operation) = &commit.operation {
        check_operation(operation.operation)?;
        check_contribution_batch(operation.records)?;
        for event in &operation.history.events {
            check_business_history_event(event)?;
        }
        if let Some(archive) = &operation.history.registration_archive {
            check_registration_archive(archive)?;
        }
    }
    Ok(())
}

/// The revision a commit fenced at `expected` assigns: 1 for a first head, `r + 1` otherwise.
pub fn next_authority_revision(
    expected: Option<SnapshotRevision>,
) -> Result<SnapshotRevision, StoreError> {
    match expected {
        None => Ok(SnapshotRevision(1)),
        Some(revision) => revision
            .0
            .checked_add(1)
            .filter(|next| *next <= MAX_AUTHORITY_REVISION)
            .map(SnapshotRevision)
            .ok_or_else(|| StoreError::Backend {
                reason: "service snapshot revision numbering is exhausted".to_owned(),
            }),
    }
}

/// Judged after the fence: every written entity row and inserted token carries the new revision.
pub fn check_authority_revisions(
    commit: &AuthorityCommit<'_>,
    next: SnapshotRevision,
) -> Result<(), StoreError> {
    for write in commit.entities {
        if let EntityWrite::Insert(row) | EntityWrite::Replace { row, .. } = write
            && row.written_revision != next
        {
            return refused(format!(
                "authority entity {}/{} is written at revision {}, not the commit's {next}",
                row.collection, row.entity_key, row.written_revision
            ));
        }
    }
    for token in commit.token_inserts {
        if token.issued_revision != next {
            return refused(format!(
                "authority token is issued at revision {}, not the commit's {next}",
                token.issued_revision
            ));
        }
    }
    Ok(())
}

pub fn check_authority_page_limit(limit: usize) -> Result<(), StoreError> {
    if limit == 0 || limit > MAX_AUTHORITY_PAGE_ROWS {
        return refused(format!(
            "an authority page holds 1..={MAX_AUTHORITY_PAGE_ROWS} rows"
        ));
    }
    Ok(())
}

/// The refusal both adapters return when an exact write kind misses: `kind` is `insert`,
/// `replace`, `delete`, `token insert` or `token delete`.
pub fn authority_write_miss(kind: &str, expected: usize, affected: u64) -> StoreError {
    StoreError::RecordRefused {
        reason: format!("authority {kind} affected {affected} of {expected} rows"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ceiling is one below the reserved pre-0011 receipt stamp: the last admissible commit
    /// reaches it, the next is exhausted numbering, and no commit assigns the stamp itself.
    #[test]
    fn no_commit_assigns_the_reserved_receipt_revision() {
        assert_eq!(UNVERSIONED_OPERATION_REVISION, i64::MAX as u64);
        assert_eq!(
            next_authority_revision(Some(SnapshotRevision(MAX_AUTHORITY_REVISION - 1))),
            Ok(SnapshotRevision(MAX_AUTHORITY_REVISION))
        );
        for at in [
            MAX_AUTHORITY_REVISION,
            UNVERSIONED_OPERATION_REVISION,
            u64::MAX,
        ] {
            assert!(matches!(
                next_authority_revision(Some(SnapshotRevision(at))),
                Err(StoreError::Backend { ref reason }) if reason.contains("exhausted")
            ));
        }
        assert!(check_positive_revision(SnapshotRevision(MAX_AUTHORITY_REVISION), "row").is_ok());
        assert!(
            check_positive_revision(SnapshotRevision(UNVERSIONED_OPERATION_REVISION), "row")
                .is_err()
        );
    }

    fn head(len: usize) -> SealedServiceSnapshot {
        SealedServiceSnapshot {
            snapshot_bytes: vec![b'h'; len],
        }
    }

    fn bare(head: &SealedServiceSnapshot) -> AuthorityCommit<'_> {
        AuthorityCommit {
            head,
            expected: None,
            entities: &[],
            token_inserts: &[],
            token_deletes: &[],
            operation: None,
        }
    }

    /// The head bound is its own: a head one byte over it refuses (the legacy composite budget
    /// is megabytes and would accept it), and a head at the bound passes.
    #[test]
    fn the_authority_head_has_its_own_size_bound() {
        for refused_len in [0, MAX_AUTHORITY_HEAD_BYTES + 1] {
            let candidate = head(refused_len);
            assert!(matches!(
                check_authority_head(&candidate),
                Err(StoreError::RecordRefused { .. })
            ));
            assert!(matches!(
                check_authority_commit(&bare(&candidate)),
                Err(StoreError::RecordRefused { .. })
            ));
        }
        for accepted_len in [1, MAX_AUTHORITY_HEAD_BYTES] {
            let candidate = head(accepted_len);
            assert_eq!(check_authority_head(&candidate), Ok(()));
            assert_eq!(check_authority_commit(&bare(&candidate)), Ok(()));
        }
    }
}
