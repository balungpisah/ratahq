//! Contribution ledger contract and adapter-independent validation.

use std::future::Future;

use ratahq_engine::OperatorPrincipal;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{
    MAX_STORE_KEY_BYTES, SnapshotRevision, StoreError, bytes_sha256, check_opaque_bytes, refused,
};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContributionRecordKind {
    Claim,
    Event,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContributionRecordWrite {
    pub kind: ContributionRecordKind,
    pub record_key: String,
    pub scope_key: String,
    pub record_bytes: Vec<u8>,
    pub projection: Option<ContributionProjectionFields>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredContributionRecord {
    pub sequence: u64,
    pub kind: ContributionRecordKind,
    pub record_key: String,
    pub scope_key: String,
    pub record_bytes: Vec<u8>,
    pub record_sha256: String,
    pub chain_sha256: String,
    pub projection: Option<ContributionProjectionFields>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContributionChainHead {
    pub sequence: u64,
    pub chain_sha256: String,
}

/// Service-validated selection metadata, published atomically with each claim version.
/// Events have no projection. Payloads remain opaque to the store.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ContributionProjectionFields {
    pub grant_id: String,
    pub purpose: String,
    pub recipient: String,
    pub consent_start: u64,
    pub consent_end: u64,
    pub activity_at: u64,
    pub confidential: bool,
    pub signal_type: String,
    pub state: ContributionProjectionState,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ContributionProjectionState {
    Active,
    Disputed,
    Ineligible,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ContributionProjectionQuery {
    /// The authorized contribution scopes this read selects, ordered: the caller's own scope
    /// first, then each explicitly authorized source-application scope. Selection is the
    /// union of claim rows whose `scope_key` names one of these keys; `matched_grant`,
    /// `counts_by_type`, and `records` merge across all of them in one snapshot. Rows order
    /// by `record_key` globally, so one `after_record_key` cursor paginates the union.
    pub scope_keys: Vec<String>,
    pub grant_id: String,
    pub purpose: String,
    pub recipient: String,
    pub period_start: u64,
    pub period_end: u64,
    pub after_record_key: Option<String>,
    pub limit: u16,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ContributionProjectionCounts {
    pub active: u64,
    pub disputed: u64,
}

/// One coherent selection: grant existence includes ineligible claims; counts cover all
/// eligible matches irrespective of cursor; rows contain at most limit + 1 payloads and stop
/// early at the [`MAX_CONTRIBUTION_PROJECTION_PAGE_BYTES`] budget.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ContributionProjectionPage {
    /// Operator publication revision observed in the same snapshot as counts and payloads.
    pub snapshot_revision: Option<SnapshotRevision>,
    pub matched_grant: bool,
    pub counts_by_type: std::collections::BTreeMap<String, ContributionProjectionCounts>,
    pub records: Vec<StoredContributionRecord>,
}

pub const MAX_CONTRIBUTION_RECORD_KEY_BYTES: usize = 1024;
pub const MAX_CONTRIBUTION_RECORD_BYTES: usize = 1024 * 1024;
pub const CONTRIBUTION_CHAIN_DOMAIN: &str = "ratahq-contribution-chain/1";

/// Greatest `limit` a projection or self-view scope read accepts. Both reads return at most
/// `limit + 1` rows.
pub const MAX_CONTRIBUTION_SCOPE_CLAIMS_PAGE: u16 = 200;

/// Additional applications selected beyond the caller's own contribution scope.
pub const MAX_PROJECTION_SOURCES: usize = 8;
/// One caller scope plus every allowed foreign source.
pub const MAX_PROJECTION_SCOPE_KEYS: usize = 1 + MAX_PROJECTION_SOURCES;

/// Stored-payload budget for one contribution projection page. `limit` alone does not bound
/// memory: one stored claim may be up to [`MAX_CONTRIBUTION_RECORD_BYTES`], so a 200-row page
/// could be 200 MiB before decoding. Adapters therefore stop fetching once the rows already
/// selected reach this many `record_bytes`:
///
/// - the first two rows are always returned, so a page emits at least one item and, when
///   there is a successor, carries it as the lookahead that proves the page was truncated;
/// - each later row is returned only while the rows before it total at most this budget.
///
/// Fetched payload per page is therefore at most `max(budget, record) + record` = 2 MiB, and
/// the emitted prefix at most `max(budget, record)` = 1 MiB. The serving layer applies the
/// same rule through [`split_contribution_projection_page`], so a byte-truncated page ends
/// with a lookahead row and a cursor exactly like a count-truncated one.
pub const MAX_CONTRIBUTION_PROJECTION_PAGE_BYTES: usize = 1024 * 1024;

/// Whether an adapter may append the zero-based `position`th selected row to a projection
/// page whose earlier rows total `bytes_before` payload bytes (see
/// [`MAX_CONTRIBUTION_PROJECTION_PAGE_BYTES`]). The count bound (`limit + 1`) applies too.
/// Once this refuses a row it refuses every later one, so adapters stop there.
pub fn contribution_projection_row_admitted(position: usize, bytes_before: usize) -> bool {
    position < 2 || bytes_before <= MAX_CONTRIBUTION_PROJECTION_PAGE_BYTES
}

/// Split a fetched projection page into its emitted prefix and whether a lookahead row proves
/// a successor exists. Returns `(emitted, truncated)`; when truncated, the last fetched row is
/// the lookahead and the cursor is the last emitted row. Refuses a page that holds more rows
/// than `limit + 1` or than the byte budget admits, since an adapter never returns one.
pub fn split_contribution_projection_page(
    record_lengths: &[usize],
    limit: u16,
) -> Result<(usize, bool), StoreError> {
    let rows = record_lengths.len();
    let mut bytes_before = 0_usize;
    for (position, length) in record_lengths.iter().enumerate() {
        if !contribution_projection_row_admitted(position, bytes_before) {
            return refused("contribution projection page exceeds its byte budget");
        }
        bytes_before = bytes_before.saturating_add(*length);
    }
    if rows > usize::from(limit) + 1 {
        return refused("contribution projection page exceeds limit plus lookahead");
    }
    let truncated = rows > usize::from(limit)
        || (rows >= 2 && bytes_before > MAX_CONTRIBUTION_PROJECTION_PAGE_BYTES);
    Ok(if truncated {
        (rows - 1, true)
    } else {
        (rows, false)
    })
}

/// The gate every adapter applies to one commit's contribution batch: every record is valid,
/// and the batch binds each `(kind, record_key)` to one scope. Against stored rows the same
/// rule holds: a `(kind, record_key)` keeps the scope of its first version, and an adapter
/// refuses a commit that would move it.
pub fn check_contribution_batch(records: &[ContributionRecordWrite]) -> Result<(), StoreError> {
    let mut scopes = std::collections::BTreeMap::new();
    for record in records {
        check_contribution_record(record)?;
        let kind = contribution_kind_tag(record.kind);
        if let Some(scope) = scopes.insert((kind, record.record_key.as_str()), &record.scope_key)
            && scope != &record.scope_key
        {
            return refused(contribution_scope_moved(&record.record_key));
        }
    }
    Ok(())
}

/// Stable ordinal of a record kind, for keyed lookups that need `Ord`.
pub(crate) fn contribution_kind_tag(kind: ContributionRecordKind) -> u8 {
    match kind {
        ContributionRecordKind::Claim => 0,
        ContributionRecordKind::Event => 1,
    }
}

/// The refusal reason for a record key that would change scope.
pub fn contribution_scope_moved(record_key: &str) -> String {
    format!("contribution record key {record_key} is already bound to another scope")
}

/// The gate every adapter applies to a self-view scope read.
pub fn check_contribution_scope_claims_read(scope_key: &str, limit: u16) -> Result<(), StoreError> {
    check_contribution_record_key(scope_key)?;
    if !(1..=MAX_CONTRIBUTION_SCOPE_CLAIMS_PAGE).contains(&limit) {
        return refused(format!(
            "contribution scope read limit must be between 1 and {MAX_CONTRIBUTION_SCOPE_CLAIMS_PAGE}"
        ));
    }
    Ok(())
}

pub fn check_contribution_record(record: &ContributionRecordWrite) -> Result<(), StoreError> {
    check_contribution_record_key(&record.record_key)?;
    check_contribution_record_key(&record.scope_key)?;
    if record.record_bytes.is_empty() || record.record_bytes.len() > MAX_CONTRIBUTION_RECORD_BYTES {
        return Err(StoreError::RecordRefused {
            reason: "contribution record must contain 1..=1048576 bytes".to_owned(),
        });
    }
    check_contribution_record_projection(record.kind, record.projection.as_ref())?;
    Ok(())
}

pub fn check_contribution_record_key(key: &str) -> Result<(), StoreError> {
    if key.is_empty()
        || key.len() > MAX_CONTRIBUTION_RECORD_KEY_BYTES
        || key
            .chars()
            .any(|character| character.is_control() && character != '\u{1f}')
    {
        return Err(StoreError::RecordRefused {
            reason: "contribution key must contain 1..=1024 bytes and no control characters except U+001F"
                .to_owned(),
        });
    }
    Ok(())
}

pub fn check_contribution_projection_fields(
    fields: &ContributionProjectionFields,
) -> Result<(), StoreError> {
    check_contribution_projection_text(&fields.grant_id, "grant id", MAX_STORE_KEY_BYTES)?;
    check_contribution_projection_purpose(&fields.purpose)?;
    check_contribution_projection_text(&fields.recipient, "recipient", MAX_STORE_KEY_BYTES)?;
    check_contribution_projection_text(&fields.signal_type, "signal type", 256)?;
    if fields.consent_start > fields.consent_end {
        return refused("contribution consent period starts after it ends");
    }
    if fields.activity_at < fields.consent_start || fields.activity_at > fields.consent_end {
        return refused("contribution activity must lie within its consent period");
    }
    Ok(())
}

pub fn check_contribution_projection_query(
    query: &ContributionProjectionQuery,
) -> Result<(), StoreError> {
    if query.scope_keys.is_empty() || query.scope_keys.len() > MAX_PROJECTION_SCOPE_KEYS {
        return refused("contribution projection scope set must contain 1..=9 keys");
    }
    let mut seen = std::collections::BTreeSet::new();
    for scope_key in &query.scope_keys {
        check_contribution_record_key(scope_key)?;
        if !seen.insert(scope_key) {
            return refused("contribution projection scope keys must be distinct");
        }
    }
    check_contribution_projection_text(&query.grant_id, "grant id", MAX_STORE_KEY_BYTES)?;
    check_contribution_projection_purpose(&query.purpose)?;
    check_contribution_projection_text(&query.recipient, "recipient", MAX_STORE_KEY_BYTES)?;
    if query.period_start > query.period_end {
        return refused("contribution projection period starts after it ends");
    }
    if let Some(cursor) = &query.after_record_key {
        check_contribution_record_key(cursor)?;
    }
    if !(1..=MAX_CONTRIBUTION_SCOPE_CLAIMS_PAGE).contains(&query.limit) {
        return refused(format!(
            "contribution projection limit must be between 1 and {MAX_CONTRIBUTION_SCOPE_CLAIMS_PAGE}"
        ));
    }
    Ok(())
}

fn check_contribution_projection_text(
    value: &str,
    label: &str,
    maximum: usize,
) -> Result<(), StoreError> {
    if value.is_empty() || value.len() > maximum || value.chars().any(char::is_control) {
        return refused(format!(
            "contribution {label} must contain 1..={maximum} bytes and no control characters"
        ));
    }
    Ok(())
}

fn check_contribution_projection_purpose(purpose: &str) -> Result<(), StoreError> {
    if !matches!(purpose, "living_record" | "standing_evidence" | "safety") {
        return refused("contribution purpose must be living_record, standing_evidence, or safety");
    }
    Ok(())
}

fn check_contribution_record_projection(
    kind: ContributionRecordKind,
    projection: Option<&ContributionProjectionFields>,
) -> Result<(), StoreError> {
    match (kind, projection) {
        (ContributionRecordKind::Claim, Some(fields)) => {
            check_contribution_projection_fields(fields)
        }
        (ContributionRecordKind::Event, None) => Ok(()),
        _ => refused("contribution claims require projection metadata and events must not have it"),
    }
}

pub fn check_stored_contribution_record(
    record: &StoredContributionRecord,
) -> Result<(), StoreError> {
    let shape = || {
        check_contribution_record_key(&record.record_key)?;
        check_contribution_record_key(&record.scope_key)?;
        check_opaque_bytes(
            &record.record_bytes,
            MAX_CONTRIBUTION_RECORD_BYTES,
            "contribution record",
        )?;
        check_contribution_record_projection(record.kind, record.projection.as_ref())
    };
    shape().map_err(|error| StoreError::Backend {
        reason: format!(
            "stored contribution record {} has invalid metadata: {error}",
            record.sequence
        ),
    })?;
    if contribution_record_sha256(&record.record_bytes) != record.record_sha256 {
        return Err(StoreError::Backend {
            reason: format!(
                "stored contribution record {} digest mismatch",
                record.sequence
            ),
        });
    }
    Ok(())
}

/// Verify sequence and chain continuity; callers verify each row's byte digest separately.
pub fn check_contribution_record_chain(
    records: &[StoredContributionRecord],
) -> Result<(), StoreError> {
    let mut head = contribution_chain_genesis_sha256();
    let mut sequence = 0u64;
    for record in records {
        sequence = sequence.checked_add(1).ok_or_else(|| StoreError::Backend {
            reason: "contribution sequence numbering is exhausted".to_owned(),
        })?;
        head = contribution_chain_step_sha256(
            &head,
            record.kind,
            &record.record_key,
            &record.record_sha256,
        );
        if record.sequence != sequence || record.chain_sha256 != head {
            return Err(StoreError::Backend {
                reason: format!(
                    "stored contribution record {} chain mismatch",
                    record.sequence
                ),
            });
        }
    }
    Ok(())
}

pub fn contribution_record_sha256(bytes: &[u8]) -> String {
    bytes_sha256(bytes)
}

pub fn contribution_chain_genesis_sha256() -> String {
    bytes_sha256(CONTRIBUTION_CHAIN_DOMAIN.as_bytes())
}

pub fn contribution_chain_step_sha256(
    previous_head: &str,
    kind: ContributionRecordKind,
    record_key: &str,
    record_sha256: &str,
) -> String {
    let mut digest = Sha256::new();
    digest.update(CONTRIBUTION_CHAIN_DOMAIN.as_bytes());
    digest.update(previous_head.as_bytes());
    digest.update(match kind {
        ContributionRecordKind::Claim => b"claim".as_slice(),
        ContributionRecordKind::Event => b"event".as_slice(),
    });
    digest.update([0x1f]);
    digest.update(record_key.as_bytes());
    digest.update([0x1f]);
    digest.update(record_sha256.as_bytes());
    format!("sha256:{:x}", digest.finalize())
}

/// Domain sub-trait for append-only contribution records and Passport projection reads.
/// Every method defaults to a fail-closed refusal, so a store that does not implement the
/// contribution ledger refuses reads rather than reporting an empty ledger.
pub trait ContributionLedgerStore: Send + Sync {
    /// Read the operator's complete append-only contribution ledger in sequence order,
    /// refusing byte-digest, sequence-continuity or per-row chain-head mismatches.
    fn list_contribution_records(
        &self,
        operator: &OperatorPrincipal,
    ) -> impl Future<Output = Result<Vec<StoredContributionRecord>, StoreError>> + Send {
        async move {
            let _ = (self, operator);
            Err(contribution_ledger_unsupported())
        }
    }

    /// Read the last contribution row's head after verifying its byte digest.
    fn contribution_chain_head(
        &self,
        operator: &OperatorPrincipal,
    ) -> impl Future<Output = Result<Option<ContributionChainHead>, StoreError>> + Send {
        async move {
            let _ = (self, operator);
            Err(contribution_ledger_unsupported())
        }
    }

    /// Read the highest-sequence row for this identity, verifying its byte digest.
    fn latest_contribution_record(
        &self,
        operator: &OperatorPrincipal,
        kind: ContributionRecordKind,
        record_key: &str,
    ) -> impl Future<Output = Result<Option<StoredContributionRecord>, StoreError>> + Send {
        async move {
            let _ = (self, operator, kind, record_key);
            Err(contribution_ledger_unsupported())
        }
    }

    /// Read the lowest-sequence row in this scope, verifying its byte digest.
    fn first_contribution_record_in_scope(
        &self,
        operator: &OperatorPrincipal,
        kind: ContributionRecordKind,
        scope_key: &str,
    ) -> impl Future<Output = Result<Option<StoredContributionRecord>, StoreError>> + Send {
        async move {
            let _ = (self, operator, kind, scope_key);
            Err(contribution_ledger_unsupported())
        }
    }

    /// The person's own self-view read (`docs/plans/end-person-authentication.md`, Self-view):
    /// the latest version of every claim in exactly one scope, whatever its grant, purpose,
    /// eligibility or confidentiality, newest first — by activity time descending, then by the
    /// latest version's sequence descending — and bounded to `limit + 1` rows so the caller
    /// can tell a truncated list (the oldest are the ones left out). Verify every returned
    /// payload's digest. A read refused by [`check_contribution_scope_claims_read`] is
    /// `RecordRefused`.
    fn contribution_scope_claims(
        &self,
        operator: &OperatorPrincipal,
        scope_key: &str,
        limit: u16,
    ) -> impl Future<Output = Result<Vec<StoredContributionRecord>, StoreError>> + Send {
        async move {
            let _ = (self, operator, scope_key, limit);
            Err(contribution_ledger_unsupported())
        }
    }

    /// Select latest claim versions in one coherent snapshot. Match scope, grant, purpose,
    /// recipient and overlapping consent period before checking eligibility. Confidential
    /// claims are eligible only for safety; activity must lie within the requested period.
    /// Counts ignore the cursor; rows are ordered by record key using Rust byte ordering
    /// and bounded to limit + 1 and by [`contribution_projection_row_admitted`], so the page
    /// is a prefix of the selection whose payload bytes stay bounded. Rows past that bound
    /// must not be fetched or decoded. Verify every returned payload's digest. Return the operator
    /// snapshot revision from that same snapshot, including when the selection is empty.
    fn contribution_projection(
        &self,
        operator: &OperatorPrincipal,
        query: &ContributionProjectionQuery,
    ) -> impl Future<Output = Result<ContributionProjectionPage, StoreError>> + Send {
        async move {
            let _ = (self, operator, query);
            Err(contribution_ledger_unsupported())
        }
    }
}

/// The fail-closed default for stores that do not implement the contribution ledger:
/// refusing, never reporting an empty ledger.
fn contribution_ledger_unsupported() -> StoreError {
    StoreError::Backend {
        reason: "contribution ledger is not supported by this store implementation".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use crate::conformance::support::{projection_fields, projection_query};
    use crate::*;

    #[test]
    fn contribution_projection_metadata_requires_bounded_canonical_shape_and_kind() {
        let mut record = ContributionRecordWrite {
            kind: ContributionRecordKind::Claim,
            record_key: "tenant\u{1f}application\u{1f}claim".to_owned(),
            scope_key: "tenant\u{1f}application\u{1f}subject".to_owned(),
            record_bytes: b"opaque-not-json".to_vec(),
            projection: Some(projection_fields()),
        };
        let invalid: &[fn(&mut crate::ContributionProjectionFields)] = &[
            |fields| fields.grant_id.clear(),
            |fields| fields.grant_id = "g".repeat(513),
            |fields| fields.recipient = "r".repeat(513),
            |fields| fields.recipient = "recipient\n".to_owned(),
            |fields| fields.signal_type.clear(),
            |fields| fields.signal_type = "é".repeat(129),
            |fields| fields.purpose = "living-record".to_owned(),
            |fields| fields.consent_start = 2,
            |fields| {
                fields.consent_start = 1;
                fields.activity_at = 0;
            },
            |fields| fields.activity_at = 2,
        ];
        for change in invalid {
            let mut fields = projection_fields();
            fields.consent_end = 1;
            change(&mut fields);
            record.projection = Some(fields);
            assert!(matches!(
                check_contribution_record(&record),
                Err(StoreError::RecordRefused { .. })
            ));
        }
        for purpose in ["living_record", "standing_evidence", "safety"] {
            let mut fields = projection_fields();
            fields.grant_id = "é".repeat(256);
            fields.recipient = "r".repeat(512);
            fields.signal_type = "é".repeat(128);
            fields.purpose = purpose.to_owned();
            fields.consent_start = u64::MAX;
            fields.activity_at = u64::MAX;
            record.projection = Some(fields);
            assert_eq!(check_contribution_record(&record), Ok(()));
        }
        record.projection = None;
        assert!(matches!(
            check_contribution_record(&record),
            Err(StoreError::RecordRefused { .. })
        ));
        record.kind = ContributionRecordKind::Event;
        assert_eq!(check_contribution_record(&record), Ok(()));
        record.projection = Some(projection_fields());
        assert!(matches!(
            check_contribution_record(&record),
            Err(StoreError::RecordRefused { .. })
        ));
    }

    #[test]
    fn contribution_projection_query_refuses_bad_coordinates_periods_and_bounds() {
        let invalid: &[fn(&mut ContributionProjectionQuery)] = &[
            |query| query.scope_keys.clear(),
            |query| query.grant_id.clear(),
            |query| query.grant_id = "g".repeat(513),
            |query| query.recipient = "r".repeat(513),
            |query| query.recipient = "recipient\0".to_owned(),
            |query| query.purpose = "Safety".to_owned(),
            |query| {
                query.period_start = 2;
                query.period_end = 1;
            },
            |query| query.after_record_key = Some(String::new()),
            |query| query.after_record_key = Some("cursor\n".to_owned()),
            |query| query.after_record_key = Some("é".repeat(513)),
            |query| query.limit = 0,
            |query| query.limit = 201,
        ];
        for change in invalid {
            let mut query = projection_query("tenant\u{1f}application\u{1f}subject");
            change(&mut query);
            assert!(matches!(
                check_contribution_projection_query(&query),
                Err(StoreError::RecordRefused { .. })
            ));
        }
        let mut query = projection_query("tenant\u{1f}application\u{1f}subject");
        query.after_record_key = Some("é".repeat(512));
        query.period_start = u64::MAX;
        assert_eq!(check_contribution_projection_query(&query), Ok(()));
        query.period_start = 0;
        query.period_end = 0;
        query.limit = 1;
        assert_eq!(check_contribution_projection_query(&query), Ok(()));
    }

    #[test]
    fn contribution_keys_allow_partition_separators_but_no_other_controls() {
        let mut record = ContributionRecordWrite {
            kind: crate::ContributionRecordKind::Claim,
            record_key: "tenant\u{1f}application\u{1f}claim".to_owned(),
            scope_key: "tenant\u{1f}application\u{1f}subject".to_owned(),
            record_bytes: b"claim".to_vec(),
            projection: Some(projection_fields()),
        };
        assert_eq!(check_contribution_record(&record), Ok(()));
        for key in ["", "tenant\0claim", "tenant\nclaim", "tenant\u{7f}claim"] {
            record.record_key = key.to_owned();
            assert!(matches!(
                check_contribution_record(&record),
                Err(StoreError::RecordRefused { .. })
            ));
        }
        record.record_key = "k".repeat(crate::MAX_CONTRIBUTION_RECORD_KEY_BYTES + 1);
        assert!(matches!(
            check_contribution_record(&record),
            Err(StoreError::RecordRefused { .. })
        ));
        record.record_key = "valid".to_owned();
        for scope in [
            "",
            "tenant\0subject",
            "tenant\nsubject",
            "tenant\u{7f}subject",
            &"s".repeat(crate::MAX_CONTRIBUTION_RECORD_KEY_BYTES + 1),
        ] {
            record.scope_key = scope.to_owned();
            assert!(matches!(
                check_contribution_record(&record),
                Err(StoreError::RecordRefused { .. })
            ));
        }
    }
}
