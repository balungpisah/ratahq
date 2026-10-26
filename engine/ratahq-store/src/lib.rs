//! Owned persistence contract for the first-party engine.
//!
//! Per the reference architecture, the domain side owns its persistence traits: this crate
//! defines the [`Store`] contract in RataHQ types only — no `sqlx`, no rows, no JSON
//! framework types — plus an in-memory reference implementation that fixes the semantics
//! every adapter must reproduce. The PostgreSQL adapter lives in `ratahq-store-postgres`
//! and is admitted separately.
//!
//! Semantics every implementation must honor, fixed here and tested against the reference:
//!
//! - **Digest-keyed records are immutable.** Manifests and execution artifacts are keyed by
//!   their own content digest: storing the identical content again is an idempotent no-op,
//!   and storing different content under an existing key refuses with a conflict. There is
//!   no update and no delete.
//! - **Current-state records are replaced, never merged.** A roster is current state: a
//!   put replaces the previous roster whole. Every replacement is journalled, so history
//!   is in the journal, not in overwritten rows.
//! - **The journal is append-only with a gapless sequence.** Events are assigned
//!   consecutive sequence numbers starting at 1; readers page by `after_sequence`.
//! - **Sealed service state is opaque and is the sole revision authority.** Complete sealed
//!   bytes are stored verbatim. The store never parses or verifies them: verification belongs
//!   to whoever holds the verifying keys. The store refuses empty or oversized snapshots.
//! - **Nothing is validated away.** The store refuses invalid input rather than storing
//!   it: a snapshot that fails structural validation, a manifest whose digest does not
//!   verify, an artifact that fails its own `validate`, an artifact whose manifest is not
//!   already stored or whose binding to it does not verify, and any record containing
//!   U+0000 (which no backend can represent) all refuse. A stored record is one the
//!   engine already accepted.
//! - **v2 evidence bytes are opaque, evidence identities are not.** Contextual Passport v2
//!   evidence records and lifecycle transitions are stored as exact canonical bytes the
//!   store never parses, under identities and delivery keys it does judge: a record
//!   identity is immutable, a delivery identity is idempotent, and every novel transition
//!   compares and advances the target record's per-record lifecycle revision atomically with
//!   its transition row, delivery binding, and journal event. A transition whose target record
//!   is not stored refuses, and erasure replaces the content payload with a non-reconstructing
//!   tombstone only when the authoritative erasure transition is already stored. Erasure
//!   preserves identity, delivery binding, the lifecycle revision, and the original content
//!   digest — a tombstone is a disposition record, not a deletion of history.

pub mod capacity;
#[cfg(any(test, feature = "conformance"))]
pub mod conformance;
pub mod memory;

use std::collections::BTreeMap;

use ratahq_engine::{
    ExecutionArtifact, FirstPartyControlRoster, MechanismManifest, ObservationSnapshot,
    OperatorPrincipal,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub use capacity::{
    CAPACITY_MEASUREMENT_RESIDUAL, CapacityModel, POSTGRES_BYTEA_MAX_BYTES, ProducerBounds,
    check_encoded_len_against_budget, complete_composite_encoded_len,
    encoded_complete_composite_is_persistable,
};
pub use memory::InMemoryStore;

/// The revision of one operator's complete service snapshot or one continuity roster.
///
/// Monotonic per operator, and the fence a writer compares against. It is the row's version,
/// not the snapshot's content: two writes of identical bytes still advance it, because what is
/// being fenced is "did anyone else write since I read", not "did the content change".
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
pub struct SnapshotRevision(pub u64);

impl std::fmt::Display for SnapshotRevision {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum StoreError {
    /// Another writer changed the row since the revision this write expected. Nothing was
    /// written. Retrying blindly would be the clobber this refusal exists to prevent.
    #[error("snapshot revision conflict: expected {expected:?}, found {found:?}")]
    RevisionConflict {
        expected: Option<u64>,
        found: Option<u64>,
    },
    /// A digest-keyed record already exists with different content. Immutable records are
    /// never overwritten; the conflict is reported, not resolved.
    #[error("immutable record {key} already exists with different content")]
    ImmutableConflict { key: String },
    /// An idempotency key was already bound to a different semantic fingerprint.
    #[error("operation idempotency key {key} is already bound to different meaning")]
    IdempotencyConflict { key: String },
    /// The record was refused before storage: the store persists only inputs the engine
    /// itself accepts.
    #[error("record refused before storage: {reason}")]
    RecordRefused { reason: String },
    /// The record could not be canonically serialized, so no digest or row exists for it.
    #[error("record could not be serialized: {reason}")]
    Serialization { reason: String },
    /// The backing storage failed. The operation may or may not have taken effect;
    /// adapters must document their ambiguity behavior.
    #[error("storage backend failed: {reason}")]
    Backend { reason: String },
    /// The backing storage failed at a point where the adapter can prove the operation did
    /// not take effect: the failure happened before any commit request was sent (connection
    /// acquisition, `BEGIN`, a statement inside the transaction), or the commit request was
    /// definitively refused as a serialization abort. Nothing was written, so the caller's
    /// prior state is still the durable truth and the identical operation may be retried.
    /// Adapters that cannot draw this line must report [`StoreError::Backend`] instead.
    #[error("storage backend failed before commit; nothing was applied: {reason}")]
    NotCommitted { reason: String },
    /// The journal is not gapless from 1: `rows` stored rows reach sequence
    /// `high_water`, so a sequence in between is missing. Adapters never create
    /// holes, so this is tampered or corrupted durable truth, and reads refuse
    /// rather than serving over it.
    #[error("journal is not gapless: {rows} stored rows reach sequence {high_water}")]
    JournalNotGapless { rows: u64, high_water: u64 },
}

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
    if !(1..=200).contains(&query.limit) {
        return refused("contribution projection limit must be between 1 and 200");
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

/// One append-only journal event. The store assigns `sequence` (gapless, from 1) and
/// `recorded_at_unix_seconds`; the caller supplies what happened.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct JournalRecord {
    pub sequence: u64,
    pub recorded_at_unix_seconds: u64,
    pub event: StoreEvent,
}

/// What happened, in engine vocabulary. Payload digests, never payload copies: the journal
/// explains history, the tables hold state.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "kebab-case")]
pub enum StoreEvent {
    RosterReplaced {
        operator_principal: String,
        roster_sha256: String,
    },
    ServiceSnapshotReplaced {
        operator_principal: String,
        service_snapshot_sha256: String,
    },
    SnapshotStored {
        consumer_id: String,
        snapshot_epoch: String,
        snapshot_sha256: String,
    },
    ManifestStored {
        mechanism_sha256: String,
    },
    ArtifactStored {
        artifact_sha256: String,
        manifest_sha256: String,
    },
    /// One Contextual Passport v2 evidence record was stored under its immutable
    /// `(tenant_id, record_kind, record_id)` identity.
    EvidenceRecordStored {
        tenant_id: String,
        record_kind: String,
        record_id: String,
        record_sha256: String,
    },
    /// One v2 evidence lifecycle transition was stored, targeting an already-stored
    /// record in the same tenant partition.
    EvidenceTransitionStored {
        tenant_id: String,
        transition_id: String,
        target_kind: String,
        target_id: String,
        transition_sha256: String,
    },
    /// A v2 evidence record's content payload was replaced by its non-reconstructing
    /// tombstone under an already-stored erasure transition. Identity and delivery binding
    /// survive; content does not.
    EvidenceRecordErased {
        tenant_id: String,
        record_kind: String,
        record_id: String,
        erasure_transition_id: String,
        tombstone_sha256: String,
    },
    /// One tenant's sealed canonical-continuity roster was replaced whole. The bytes are
    /// opaque to the store exactly like a sealed service snapshot's.
    ContinuityRosterReplaced {
        tenant_id: String,
        roster_sha256: String,
    },
}

impl StoreEvent {
    /// The tenant partition the event belongs to, when it carries one. Evidence record,
    /// transition, erasure, and continuity-roster events are tenant-scoped; every other
    /// event is store-global and returns `None`.
    ///
    /// Tenant-scoped events are the ones [`EvidenceV2Store::tenant_journal`] serves: each
    /// append assigns them a per-tenant `tenant_sequence` in commit order so one tenant's
    /// history can be paged, verified gapless, and fenced without scanning or advancing
    /// on every other tenant's writes or on store-global bookkeeping.
    pub fn tenant_id(&self) -> Option<&str> {
        match self {
            Self::EvidenceRecordStored { tenant_id, .. }
            | Self::EvidenceTransitionStored { tenant_id, .. }
            | Self::EvidenceRecordErased { tenant_id, .. }
            | Self::ContinuityRosterReplaced { tenant_id, .. } => Some(tenant_id),
            Self::RosterReplaced { .. }
            | Self::ServiceSnapshotReplaced { .. }
            | Self::SnapshotStored { .. }
            | Self::ManifestStored { .. }
            | Self::ArtifactStored { .. } => None,
        }
    }
}

/// One journal record in a single tenant's evidence stream.
///
/// `tenant_sequence` is the gapless per-tenant coordinate assigned at commit order over
/// tenant-scoped events only (see [`StoreEvent::tenant_id`]); `record` is the underlying
/// journal row, whose `sequence` is the global coordinate. Tenant sequences are dense in
/// exactly the way global sequences are, scoped: two observations of one tenant's stream
/// with equal high waters saw the identical history, and a removed or reordered middle
/// row produces a gap a verifier refuses rather than reads past.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TenantJournalRecord {
    pub tenant_sequence: u64,
    pub record: JournalRecord,
}

/// Encoded authority budget for the 512 MiB deployment. Staging, decoding and signing
/// need substantially more memory than the stored bytes. Oversized historical rows are
/// refused on read as well as write; this is an operational limit, not a wire version.
pub const MAX_SERVICE_SNAPSHOT_BYTES: usize = 8 * 1024 * 1024;

/// The largest sealed registry component the complete service snapshot may contain.
///
/// Derived from the complete-service publication budget and the real nested encoding: the
/// public composite JSON-encodes each component as a padded base64 string (`4·⌈n/3⌉+2`
/// bytes). A registry that nested at this cap into an otherwise-empty composite still
/// fits in [`MAX_SERVICE_SNAPSHOT_BYTES`], which itself fits in PostgreSQL `bytea`.
///
/// Declared tenancy maxima (50,000 applications × 256 capabilities × 128-byte identifiers,
/// plus endpoints, contacts, display text, lifecycle history and credential epochs) generate
/// identifier characters alone that already exceed both this cap and `bytea`. Those producer
/// bounds are not a persistability proof — [`CapacityModel::declared`] reports only that its
/// partial estimate exceeds the budgets; the model omits PDP policy/delegation payloads and
/// makes no complete-state fit assertion. Publication refuses oversized snapshots before a
/// write; an accepted snapshot remains restorable. Peak RSS and p95 write time on named hardware are unmeasured
/// ([`CAPACITY_MEASUREMENT_RESIDUAL`]).
pub const MAX_REGISTRY_SNAPSHOT_BYTES: usize = capacity::max_payload_for_base64_budget(
    MAX_SERVICE_SNAPSHOT_BYTES as u64 - capacity::COMPLETE_COMPOSITE_ENVELOPE_RESERVE_BYTES,
) as usize;

/// Exact lowercase-hex length of a detached ed25519 signature (64 bytes). Continuity-roster
/// writes refuse any other shape; the store never verifies the signature cryptographically.
pub const CONTINUITY_SIGNATURE_HEX_LEN: usize = 128;

pub const MAX_OPERATION_RESULT_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_STORE_KEY_BYTES: usize = 512;

/// Greatest journal page either [`Store`] adapter serves in one call, whatever the caller
/// asks for. Callers that need more page with `after_sequence`. The serving shell caps
/// lower still, and rebuild pages at 512; this bound exists so one unbounded `LIMIT`
/// cannot turn a journal read into an O(history) allocation.
pub const MAX_JOURNAL_PAGE: usize = 10_000;

/// Greatest number of expired operation rows one committed service write deletes.
/// Pruning is amortized: a backlog older than the service horizon drains oldest-first
/// over later commits instead of stalling one commit, while expiry still releases
/// operation identifiers immediately (see [`ServiceStateStore::put_service_snapshot_and_operation`]).
pub const MAX_OPERATION_PURGE_PER_COMMIT: usize = 1_000;

/// The largest v2 evidence record or lifecycle transition payload this store will hold.
///
/// The bytes are opaque, but the producer's own bounds make the worst case small: evidence
/// identifiers are capped at 128 bytes, justifications at 1,024, context collections at a
/// governed maximum of 4, and every other wire field is a fixed-size digest, timestamp, or
/// small enum. 1 MiB is far above any wire the contracts can produce and still refuses
/// something genuinely unbounded.
pub const MAX_EVIDENCE_RECORD_BYTES: usize = 1024 * 1024;
/// Greatest per-record lifecycle revision representable by both Store adapters. PostgreSQL
/// uses a native `BIGINT` on the hot row-lock path; the in-memory reference deliberately
/// shares that ceiling so adapter substitution cannot change exhaustion behavior.
pub const MAX_EVIDENCE_LIFECYCLE_REVISION: u64 = i64::MAX as u64;

/// The largest v2 evidence tombstone this store will hold. A tombstone carries record
/// coordinates and lifecycle disposition — never content — so its bound is far below the
/// record bound.
pub const MAX_EVIDENCE_TOMBSTONE_BYTES: usize = 16 * 1024;

/// The largest sealed canonical-continuity roster this store will hold.
///
/// Continuity rosters are a separate `bytea` object, not nested inside the complete-service
/// JSON composite. 128 MiB is below PostgreSQL `bytea` ([`POSTGRES_BYTEA_MAX_BYTES`]) with
/// the same class of headroom as [`MAX_SERVICE_SNAPSHOT_BYTES`]. Declared continuity-entry
/// maxima are modelled in [`CapacityModel`]; they are not a persistability proof by themselves.
pub const MAX_CONTINUITY_ROSTER_BYTES: usize = 128 * 1024 * 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SealedServiceSnapshot {
    pub snapshot_bytes: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredServiceSnapshot {
    pub snapshot: SealedServiceSnapshot,
    pub revision: SnapshotRevision,
}

#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OperationKey {
    pub client_id: String,
    pub application_id: String,
    pub tenant_id: String,
    pub api_major: String,
    pub operation_kind: String,
    pub idempotency_key: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OperationRecord {
    pub key: OperationKey,
    pub operation_id: String,
    pub semantic_fingerprint_sha256: String,
    /// Client-declared creation time after service freshness validation. The store assigns no
    /// meaning to it; it only applies the service-supplied proven retention cutoff.
    pub created_at_unix_seconds: u64,
    /// Exact canonical result bytes. Result meaning and decoding remain service-owned.
    pub result_bytes: Vec<u8>,
}

/// The scope in which a committed business event may be read.  Scopes are structural
/// coordinates, never a free-form tenant filter supplied by a caller.  The service constructs
/// this value from the authenticated workload before a write, and the store repeats the scope
/// predicate on every history read.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields, tag = "kind", rename_all = "kebab-case")]
pub enum HistoryScope {
    Workload {
        client_id: String,
        application_id: String,
        tenant_id: String,
    },
    Tenant {
        tenant_id: String,
    },
}

impl HistoryScope {
    pub fn tenant_id(&self) -> &str {
        match self {
            Self::Workload { tenant_id, .. } | Self::Tenant { tenant_id } => tenant_id,
        }
    }

    pub fn workload_coordinates(&self) -> Option<(&str, &str, &str)> {
        match self {
            Self::Workload {
                client_id,
                application_id,
                tenant_id,
            } => Some((client_id, application_id, tenant_id)),
            Self::Tenant { .. } => None,
        }
    }
}

/// Business event kinds deliberately exclude reads, failed attempts, authentication and
/// transport telemetry.  A successful passport read is not an event in this ledger: history
/// describes committed business changes, while operational telemetry remains separate.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum BusinessEventKind {
    ClaimSubmitted,
    LifecycleChanged,
    ClientOnboarded,
    ClientRotated,
    ClientDisabled,
    RegistrationFiled,
    RegistrationApproved,
    RegistrationRefused,
    IdentityCaseOpened,
    IdentityCaseClosed,
    IdentityPersonCanonicalized,
    IdentityPersonCompromised,
    IdentityProposalFiled,
    IdentityProposalApproved,
    IdentityProposalWithdrawn,
    IdentityProposalRefused,
    IdentityProviderRouteRegistered,
    IdentityProviderRouteKeysRotated,
    IdentityProviderRouteWithdrawn,
    IdentityInvitationRedeemed,
    IdentityInvitationIssued,
    SubjectLeft,
    SubjectBindingLinked,
    SubjectBindingUnlinked,
}

impl BusinessEventKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ClaimSubmitted => "claim-submitted",
            Self::LifecycleChanged => "lifecycle-changed",
            Self::ClientOnboarded => "client-onboarded",
            Self::ClientRotated => "client-rotated",
            Self::ClientDisabled => "client-disabled",
            Self::RegistrationFiled => "registration-filed",
            Self::RegistrationApproved => "registration-approved",
            Self::RegistrationRefused => "registration-refused",
            Self::IdentityCaseOpened => "identity-case-opened",
            Self::IdentityCaseClosed => "identity-case-closed",
            Self::IdentityPersonCanonicalized => "identity-person-canonicalized",
            Self::IdentityPersonCompromised => "identity-person-compromised",
            Self::IdentityProposalFiled => "identity-proposal-filed",
            Self::IdentityProposalApproved => "identity-proposal-approved",
            Self::IdentityProposalWithdrawn => "identity-proposal-withdrawn",
            Self::IdentityProposalRefused => "identity-proposal-refused",
            Self::IdentityProviderRouteRegistered => "identity-provider-route-registered",
            Self::IdentityProviderRouteKeysRotated => "identity-provider-route-keys-rotated",
            Self::IdentityProviderRouteWithdrawn => "identity-provider-route-withdrawn",
            Self::IdentityInvitationRedeemed => "identity-invitation-redeemed",
            Self::IdentityInvitationIssued => "identity-invitation-issued",
            Self::SubjectLeft => "subject-left",
            Self::SubjectBindingLinked => "subject-binding-linked",
            Self::SubjectBindingUnlinked => "subject-binding-unlinked",
        }
    }
}

/// Stable typed coordinates for an event.  Payload and evidence bytes are intentionally
/// absent; authorized current-state reads remain the source of those details.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryTarget {
    pub resource_type: String,
    pub resource_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_id: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessEventSummary {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub epoch: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal_type: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject_count: Option<u16>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idempotency_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_presentation_grant_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub purpose: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recipient: Option<String>,
    /// The caller's mandatory reason category, for identity adjudication writes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason_class: Option<String>,
    /// The adjudicator client that made an identity adjudication write.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adjudicator_client_id: Option<String>,
    /// On a dual-control decision: the client that filed the proposal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposer_client_id: Option<String>,
    /// On a dual-control decision: the proposer's reason category.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposer_reason_class: Option<String>,
}

/// A committed, secret-free business history row. `event_position` is assigned by the store;
/// callers leave it at zero. `service_revision` is the complete-state revision that committed
/// the row and is filled by the store on write. `recorded_at_unix_seconds` is server time.
fn default_business_history_provenance() -> String {
    // Migration 0002 predates the provenance field. Those rows were written by the same
    // atomic operation path, so deserializing an old event must preserve that meaning rather
    // than turning a recoverable legacy row into a permanent read failure.
    "atomic-operation".to_owned()
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BusinessHistoryEvent {
    pub event_id: String,
    pub schema_version: u16,
    pub scope: HistoryScope,
    pub actor_client_id: String,
    pub kind: BusinessEventKind,
    pub target: HistoryTarget,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub operation_id: Option<String>,
    pub recorded_at_unix_seconds: u64,
    pub result_state: String,
    pub summary: BusinessEventSummary,
    /// `atomic-operation` is assigned to live writes; it is the only accepted provenance.
    #[serde(default = "default_business_history_provenance")]
    pub provenance: String,
    /// Covered durable snapshot revision. Store adapters replace zero on a live append with
    /// the committed revision.
    #[serde(default)]
    pub coverage_revision: u64,
    #[serde(default)]
    pub service_revision: u64,
    #[serde(default)]
    pub event_position: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BusinessHistoryWrite {
    pub events: Vec<BusinessHistoryEvent>,
    /// History may only be appended alongside a newly committed service revision.  The store
    /// derives this from the snapshot write, so this is a validation hint for adapters and is
    /// not caller authority.
    pub retention_before_unix_seconds: u64,
    /// Registration filing/decision archive mutation committed alongside the operation when
    /// present. It stores only public key, contact and subject metadata; no seed or token.
    pub registration_archive: Option<RegistrationArchiveRecord>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationArchiveRecord {
    /// The deployment instance that owns this archive.  Request ids are generated by the
    /// service, but are not a sufficient partition key when two authorities can see the same
    /// applicant identity.
    pub operator_principal: String,
    /// The applicant workload's authoritative tenant, recorded when the live write supplies
    /// it. The operator partition remains the status lookup boundary.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope_tenant_id: Option<String>,
    pub request_id: String,
    pub application_id: String,
    pub key_id: String,
    pub verifying_key: [u8; 32],
    pub contact: String,
    pub subjects: Vec<String>,
    pub filed_at_unix_seconds: u64,
    pub pending_expires_at_unix_seconds: u64,
    pub retention_deadline_unix_seconds: u64,
    /// `atomic-operation` for a live write; it is the only accepted provenance.
    pub provenance: String,
    /// Covered durable snapshot revision. Persistence fills this for a live operation.
    pub coverage_revision: u64,
    pub decision: Option<RegistrationArchiveDecision>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RegistrationArchiveDecision {
    pub status: String,
    pub decided_by_client_id: String,
    pub decided_at_unix_seconds: u64,
    pub operation_id: String,
    pub reason: Option<String>,
    pub approved_client_id: Option<String>,
    pub approved_workload_id: Option<String>,
    pub tenant_id: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct StatusChallengeRecord {
    /// Challenges are partitioned by the authority that issued them, just like archives.
    pub operator_principal: String,
    pub challenge_id: String,
    pub application_id: String,
    pub key_id: String,
    pub verifying_key: [u8; 32],
    pub nonce_digest: String,
    pub issued_at_unix_seconds: u64,
    pub expires_at_unix_seconds: u64,
}

/// Longest absolute lifetime any adapter accepts for one subject session.
pub const MAX_SUBJECT_SESSION_LIFETIME_SECONDS: u64 = 24 * 60 * 60;
/// Bytes of the opaque, tamper-evident session anchor the service persists.
pub const MAX_SUBJECT_SESSION_ANCHOR_BYTES: usize = 4096;

/// One durable end-person session (`docs/plans/end-person-authentication.md` §3, P2).
///
/// Keyed by `verifier`, an HMAC-SHA-256 of the raw cookie handle under a service custody key
/// identified by `verifier_key_version`; the raw handle never reaches a store. `family` is the
/// membership the session belongs to, so a membership-wide revocation is one statement.
/// `anchor` is the identity crate's tamper-evident anchor, opaque here.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectSessionRecord {
    pub operator_principal: String,
    pub verifier: String,
    pub verifier_key_version: u16,
    pub family: String,
    pub application_id: String,
    pub class: String,
    pub anchor: Vec<u8>,
    pub issued_at_unix_seconds: u64,
    pub last_used_at_unix_seconds: u64,
    pub idle_timeout_seconds: u64,
    pub absolute_expires_at_unix_seconds: u64,
    pub revoked_at_unix_seconds: Option<u64>,
    pub revocation_reason: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BusinessHistoryQuery {
    pub scope: HistoryScope,
    pub cursor_position: Option<u64>,
    pub upper_revision: Option<u64>,
    pub limit: u16,
    pub kind: Option<BusinessEventKind>,
    pub state: Option<String>,
    pub from_unix_seconds: Option<u64>,
    pub to_unix_seconds: Option<u64>,
    pub identifier: Option<String>,
    /// Effective server-derived retention cutoff. Adapters enforce it on every list read so
    /// bounded physical cleanup can lag without exposing logically expired history.
    pub retention_before_unix_seconds: u64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BusinessHistoryPage {
    pub events: Vec<BusinessHistoryEvent>,
    pub next_cursor_position: Option<u64>,
    pub upper_revision: u64,
    /// Cutoff applied to this page. The API binds it into its opaque cursor so later pages
    /// continue the same snapshot without accepting a caller-supplied retention boundary.
    pub retention_before_unix_seconds: u64,
}

/// The complete candidate for an atomic service-state, operation, and contribution write.
///
/// Grouping the inputs borrows the caller's staged bytes without allocating or copying them.
/// `expected` fences the service revision, while `expected_record_count` fences the ledger.
/// History is supplied separately to [`ServiceStateStore::put_service_snapshot_and_operation_with_history`].
#[derive(Clone, Copy, Debug)]
pub struct ServiceOperationWrite<'a> {
    pub snapshot: &'a SealedServiceSnapshot,
    pub expected: SnapshotRevision,
    pub operation: &'a OperationRecord,
    pub prune_before_unix_seconds: u64,
    pub records: &'a [ContributionRecordWrite],
    pub expected_record_count: u64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AtomicServiceOperationOutcome {
    Committed {
        revision: SnapshotRevision,
    },
    Existing {
        revision: SnapshotRevision,
        operation: Box<OperationRecord>,
    },
}

/// The delivery identity of one v2 evidence submission: `(tenant_id, key_epoch,
/// idempotency_key)`. The same idempotency key under a different tenant or key epoch names
/// a distinct delivery, exactly as the evidence contracts decide it.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct EvidenceDeliveryKey {
    pub tenant_id: String,
    pub key_epoch: u64,
    pub idempotency_key: String,
}

/// One v2 evidence record presented for storage: an immutable identity, a delivery
/// identity, and the exact canonical wire bytes. The bytes are opaque to the store —
/// schema, digests, lifecycle, and authority are the owning service's judgement, made
/// before the record ever reaches this contract.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvidenceRecordEnvelope {
    /// The evidence object kind, e.g. `typed-interaction-event`. Part of the immutable
    /// record identity.
    pub record_kind: String,
    /// The record's stable typed identifier. Part of the immutable record identity.
    pub record_id: String,
    pub delivery: EvidenceDeliveryKey,
    /// Exact canonical bytes, stored verbatim and never parsed. `bytea`-transparent: the
    /// U+0000 rule for `jsonb` records does not apply.
    pub record_bytes: Vec<u8>,
}

/// The outcome of presenting one v2 evidence record or transition for storage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EvidencePutOutcome {
    /// Newly stored under this delivery identity.
    Stored { record_sha256: String },
    /// This delivery identity is already bound to this exact content: an idempotent no-op.
    DuplicateDelivery,
}

/// What a stored v2 evidence record currently holds. Erasure replaces `Available` with
/// `Erased` and never the other way: a tombstone is terminal.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EvidencePayload {
    Available {
        record_bytes: Vec<u8>,
    },
    /// The non-reconstructing disposition record. Opaque to the store like the record
    /// bytes; the owning service decides what coordinates it carries.
    Erased {
        tombstone_bytes: Vec<u8>,
    },
}

/// One stored v2 evidence record. Identity, delivery binding, the original content digest,
/// and the per-record lifecycle revision survive erasure. The revision starts at zero when
/// the record is admitted and advances exactly once with each newly stored transition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredEvidenceRecord {
    /// The tenant partition this record's identity is scoped to. Equals
    /// `delivery.tenant_id`: the partition and the delivery binding share the tenant
    /// coordinate by construction, and a stored row where they disagree is corruption.
    pub tenant_id: String,
    pub record_kind: String,
    pub record_id: String,
    /// `sha256:<hex>` over the record bytes as first stored. Retained after erasure as the
    /// record's content witness; it can no longer be re-derived from what is held, which
    /// is exactly what makes the tombstone non-reconstructing.
    pub record_sha256: String,
    pub delivery: EvidenceDeliveryKey,
    pub payload: EvidencePayload,
    /// Monotonic compare-and-swap fence local to `(tenant_id, record_kind, record_id)`.
    /// This is not an operator snapshot revision and the record identity is
    /// tenant-partitioned: two tenants may each hold the same `(record_kind, record_id)`
    /// with independent revisions.
    pub lifecycle_revision: u64,
    /// `sha256:<hex>` over the tombstone bytes, present exactly when the payload is
    /// [`EvidencePayload::Erased`] and `None` while the record bytes are held. The tombstone
    /// is opaque and non-reconstructing, but it is still digest-witnessed: a read whose
    /// tombstone bytes no longer re-derive this witness is corruption and fails closed, so
    /// erasure disposition records cannot be silently rewritten in place.
    pub tombstone_sha256: Option<String>,
}

/// One v2 evidence lifecycle transition presented for storage. The target record must
/// already be stored. `expected_lifecycle_revision` is required: exact duplicate delivery
/// replays are judged first without consulting it; every novel transition atomically compares
/// it with the target record and increments the row together with transition, delivery, and
/// journal persistence.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvidenceTransitionEnvelope {
    pub transition_id: String,
    pub target_kind: String,
    pub target_id: String,
    pub delivery: EvidenceDeliveryKey,
    pub expected_lifecycle_revision: u64,
    pub transition_bytes: Vec<u8>,
}

/// One stored v2 evidence lifecycle transition. Transitions are immutable and are never
/// erased: they are the authority under which record content is erased.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredEvidenceTransition {
    /// The tenant partition this transition's identity is scoped to. Equals
    /// `delivery.tenant_id`: the partition and the delivery binding share the tenant
    /// coordinate by construction, and a stored row where they disagree is corruption.
    pub tenant_id: String,
    pub transition_id: String,
    pub target_kind: String,
    pub target_id: String,
    pub transition_sha256: String,
    pub delivery: EvidenceDeliveryKey,
    pub transition_bytes: Vec<u8>,
}

/// The payload-free coordinates of one stored v2 evidence record: identity, delivery
/// binding, content witness, payload form, tombstone witness, and lifecycle revision.
/// Listing coordinates verifies payload digests exactly like the full listing, but does
/// not return the payload bytes, so state-manifest work never moves record content.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredEvidenceRecordCoordinate {
    pub tenant_id: String,
    pub record_kind: String,
    pub record_id: String,
    pub record_sha256: String,
    pub delivery: EvidenceDeliveryKey,
    /// `true` exactly when the stored payload is [`EvidencePayload::Erased`].
    pub erased: bool,
    pub lifecycle_revision: u64,
    pub tombstone_sha256: Option<String>,
}

impl From<&StoredEvidenceRecord> for StoredEvidenceRecordCoordinate {
    fn from(row: &StoredEvidenceRecord) -> Self {
        Self {
            tenant_id: row.tenant_id.clone(),
            record_kind: row.record_kind.clone(),
            record_id: row.record_id.clone(),
            record_sha256: row.record_sha256.clone(),
            delivery: row.delivery.clone(),
            erased: matches!(row.payload, EvidencePayload::Erased { .. }),
            lifecycle_revision: row.lifecycle_revision,
            tombstone_sha256: row.tombstone_sha256.clone(),
        }
    }
}

/// The payload-free coordinates of one stored v2 evidence lifecycle transition.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredEvidenceTransitionCoordinate {
    pub tenant_id: String,
    pub transition_id: String,
    pub target_kind: String,
    pub target_id: String,
    pub transition_sha256: String,
    pub delivery: EvidenceDeliveryKey,
}

impl From<&StoredEvidenceTransition> for StoredEvidenceTransitionCoordinate {
    fn from(row: &StoredEvidenceTransition) -> Self {
        Self {
            tenant_id: row.tenant_id.clone(),
            transition_id: row.transition_id.clone(),
            target_kind: row.target_kind.clone(),
            target_id: row.target_id.clone(),
            transition_sha256: row.transition_sha256.clone(),
            delivery: row.delivery.clone(),
        }
    }
}

/// An erasure request: replace one stored record's content payload with a tombstone under
/// an already-stored erasure transition targeting exactly that record. The request is
/// resolved inside `tenant_id`'s partition only — the record, the transition, and the
/// tombstone all belong to the same tenant.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvidenceErasureRequest {
    pub tenant_id: String,
    pub record_kind: String,
    pub record_id: String,
    pub erasure_transition_id: String,
    /// Opaque non-reconstructing disposition bytes, bounded by
    /// [`MAX_EVIDENCE_TOMBSTONE_BYTES`].
    pub tombstone_bytes: Vec<u8>,
}

/// One tenant's sealed canonical-continuity roster: current state replaced whole, exactly
/// like a first-party control roster, with history in the journal. The bytes are opaque to
/// the store; continuity semantics belong to the owning service and its roster version.
///
/// The detached governor signature is stored alongside the bytes and returned with them:
/// a roster whose signature was dropped, or is not exactly 128 lowercase hex, cannot be
/// re-verified on open, so it is not a roster.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SealedContinuityRoster {
    pub roster_bytes: Vec<u8>,
    /// The detached governor signature over `roster_bytes`, exactly 128 lowercase hex
    /// characters. Stored with the bytes and returned with them so an opener holding the
    /// verifying key can re-authenticate the roster rather than trusting the row. The store
    /// judges shape only; it does not verify the signature.
    pub signature_hex: String,
}

/// A stored continuity roster together with the revision it was read at. The revision is the
/// compare-and-set fence [`EvidenceV2Store::put_continuity_roster`] writes against, exactly like
/// [`StoredServiceSnapshot`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredContinuityRoster {
    pub roster: SealedContinuityRoster,
    pub revision: SnapshotRevision,
}

/// The persistence contract. Async so network-backed adapters fit; the in-memory reference
/// resolves immediately. `Store` composes the three service domain sub-traits: any type that
/// implements [`ServiceStateStore`], [`ContributionLedgerStore`] and [`EvidenceV2Store`] is a
/// `Store` through the blanket implementation below, so consumers keep `S: Store` bounds while
/// adapters implement each domain trait directly. Engine artifact access is the separate
/// [`EngineArtifactStore`] capability: callers that read or write artifacts, manifests,
/// rosters, observation snapshots, or the global journal bound it explicitly.
/// Implementations must be `Send + Sync`, which every domain sub-trait already requires.
pub trait Store: ServiceStateStore + ContributionLedgerStore + EvidenceV2Store {}
impl<T> Store for T where T: ServiceStateStore + ContributionLedgerStore + EvidenceV2Store {}

/// Domain sub-trait for Level-A engine artifacts, observation snapshots, manifests, and journals.
pub trait EngineArtifactStore: Send + Sync {
    /// Replace the operator's current roster whole, journalling the replacement.
    fn put_roster(
        &self,
        roster: &FirstPartyControlRoster,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    fn get_roster(
        &self,
        operator: &OperatorPrincipal,
    ) -> impl Future<Output = Result<Option<FirstPartyControlRoster>, StoreError>> + Send;

    /// Store one structurally valid snapshot immutably, keyed by (consumer, epoch).
    /// Identical content is idempotent; different content under the same key refuses.
    fn put_snapshot(
        &self,
        snapshot: &ObservationSnapshot,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    fn get_snapshot(
        &self,
        consumer_id: &str,
        snapshot_epoch: &str,
    ) -> impl Future<Output = Result<Option<ObservationSnapshot>, StoreError>> + Send;

    /// Store one manifest immutably under its own verified mechanism digest.
    fn put_manifest(
        &self,
        manifest: &MechanismManifest,
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    fn get_manifest(
        &self,
        mechanism_sha256: &str,
    ) -> impl Future<Output = Result<Option<MechanismManifest>, StoreError>> + Send;

    /// Store one validated execution artifact immutably under its canonical content
    /// digest, returning that digest. The manifest the artifact binds must already be
    /// stored, and `ExecutionArtifact::verify_binding` against it must pass: an artifact
    /// about a mechanism the store has never seen is refused, not archived.
    fn put_artifact(
        &self,
        artifact: &ExecutionArtifact,
    ) -> impl Future<Output = Result<String, StoreError>> + Send;

    fn get_artifact(
        &self,
        artifact_sha256: &str,
    ) -> impl Future<Output = Result<Option<ExecutionArtifact>, StoreError>> + Send;

    /// Read journal records with `sequence > after_sequence`, oldest first, at most
    /// `limit`, clamped to [`MAX_JOURNAL_PAGE`]. A caller that needs more than the clamp
    /// pages on from the last returned sequence.
    fn journal(
        &self,
        after_sequence: u64,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<JournalRecord>, StoreError>> + Send;

    /// Greatest committed journal sequence, or 0 when the journal is empty.
    ///
    /// The probe also verifies the journal is gapless from 1, refusing with
    /// [`StoreError::JournalNotGapless`] on a hole — adapters answer from row
    /// counts, never by loading every event. The journal is append-only through
    /// every adapter — no update or delete path exists — so two reads with equal
    /// high waters observed the identical journal: nothing can change or vanish
    /// beneath the water mark. Seal, rebuild, and derivation guards compare this
    /// instead of loading every event; hot staleness probes use the cheaper
    /// [`EngineArtifactStore::journal_head`].
    fn journal_high_water(&self) -> impl Future<Output = Result<u64, StoreError>> + Send;

    /// Greatest committed journal sequence, or 0 when the journal is empty, WITHOUT the
    /// gapless verification [`EngineArtifactStore::journal_high_water`] performs.
    ///
    /// Adapters answer from the sequence key alone, so the probe stays cheap however long
    /// the journal grows. Because the journal is append-only and every append takes the
    /// next sequence, two reads with equal heads still observed the identical journal.
    /// Use it only for staleness comparisons on hot paths; anything that seals, rebuilds,
    /// or attests to the journal must use the verified
    /// [`EngineArtifactStore::journal_high_water`]. The default delegates to the verified
    /// probe.
    fn journal_head(&self) -> impl Future<Output = Result<u64, StoreError>> + Send {
        self.journal_high_water()
    }
}

/// Domain sub-trait for sealed composite service snapshots, atomic operations, history,
/// registration archives, and status challenges.
pub trait ServiceStateStore: Send + Sync {
    /// Publish the complete opaque service state under the operator's sole revision
    /// authority, replacing it whole and journalling the replacement. Empty or oversized
    /// bytes refuse.
    ///
    /// `expected` fences the write: `None` means "no row yet", `Some(r)` means "the row
    /// is at revision `r`". A mismatch refuses with [`StoreError::RevisionConflict`] and
    /// writes nothing, so a second writer cannot silently discard the first one's state.
    /// A successful write assigns exactly revision 1 when `expected` is `None`, or
    /// exactly `r + 1` when `expected` is `Some(r)`; revision exhaustion refuses without
    /// writing. The returned value is that exact newly assigned revision. Callers may
    /// therefore bind a staged snapshot to its publication revision before issuing the
    /// compare-and-set.
    fn put_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedServiceSnapshot,
        expected: Option<SnapshotRevision>,
    ) -> impl Future<Output = Result<SnapshotRevision, StoreError>> + Send;

    fn get_service_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> impl Future<Output = Result<Option<StoredServiceSnapshot>, StoreError>> + Send;

    /// A handle that serves this store's read-only queries on the writer's own
    /// connection capacity, when a backend has any. Only the single serialized
    /// writer uses it, for the probes it performs while holding the commit
    /// mutex: those reads must not queue behind unrelated serving traffic.
    /// Stores without a separate writer pool return the same handle unchanged.
    fn writer_routed(self: &std::sync::Arc<Self>) -> std::sync::Arc<Self> {
        std::sync::Arc::clone(self)
    }

    /// Atomically publish one complete service candidate and its immutable operation
    /// result. An exact existing operation returns its original bytes and leaves the
    /// service revision unchanged. `prune_before` is a service-proven horizon, not a
    /// store clock decision. Contribution rows append in the same transaction, fenced by
    /// `expected_record_count`. Existing operation replay writes nothing, including no
    /// contribution rows. An operation identifier may name only one retained operation
    /// key per operator; attempting to bind it to another key refuses atomically with
    /// `RecordRefused`. Pruning is amortized: each committed write deletes up to
    /// [`MAX_OPERATION_PURGE_PER_COMMIT`] of this operator's rows older than the horizon,
    /// oldest first, so expired rows may stay readable until a later commit drains them.
    /// Expiry never waits for that drain to release an identifier or a key: rebinding an
    /// id whose only binding is expired succeeds on the same commit, and an operation key
    /// whose stored row is expired neither replays nor conflicts but commits fresh. Point
    /// reads ([`ServiceStateStore::get_operation`],
    /// [`ServiceStateStore::get_operation_by_id`]) do not know the horizon, so the
    /// service filters expired rows out of what it serves.
    fn put_service_snapshot_and_operation(
        &self,
        operator: &OperatorPrincipal,
        write: ServiceOperationWrite<'_>,
    ) -> impl Future<Output = Result<AtomicServiceOperationOutcome, StoreError>> + Send;

    /// Read a supported operation result in the authenticated service operator's partition.
    fn get_operation(
        &self,
        operator: &OperatorPrincipal,
        key: &OperationKey,
    ) -> impl Future<Output = Result<Option<OperationRecord>, StoreError>> + Send;

    /// Read a retained operation by its operator-scoped public identifier, verifying exact
    /// result bytes. Unknown or pruned identifiers return `None`; invalid identifiers refuse.
    fn get_operation_by_id(
        &self,
        operator: &OperatorPrincipal,
        operation_id: &str,
    ) -> impl Future<Output = Result<Option<OperationRecord>, StoreError>> + Send;

    /// Publish the complete service candidate, immutable operation result, contribution rows,
    /// and secret-free business events as one durable effect. The default implementation delegates
    /// writes without history; adapters publishing history override this method so a failed event
    /// insert cannot leave a committed operation without its history.
    fn put_service_snapshot_and_operation_with_history(
        &self,
        operator: &OperatorPrincipal,
        write: ServiceOperationWrite<'_>,
        history: &BusinessHistoryWrite,
    ) -> impl Future<Output = Result<AtomicServiceOperationOutcome, StoreError>> + Send {
        async move {
            if !history.events.is_empty() || history.registration_archive.is_some() {
                return Err(StoreError::Backend {
                    reason: "atomic business history is not supported by this store implementation"
                        .to_owned(),
                });
            }
            let outcome = self
                .put_service_snapshot_and_operation(operator, write)
                .await?;
            Ok(outcome)
        }
    }

    /// Append history rows for maintenance/recovery writes that do not publish an operation.
    /// Normal consumer mutations must use the atomic method above.
    fn append_business_history(
        &self,
        operator: &OperatorPrincipal,
        events: &[BusinessHistoryEvent],
        retention_before_unix_seconds: u64,
    ) -> impl Future<Output = Result<(), StoreError>> + Send {
        async move {
            let _ = (self, operator, events, retention_before_unix_seconds);
            Err(StoreError::Backend {
                reason: "business history is not supported by this store implementation".to_owned(),
            })
        }
    }

    /// Enumerate bounded pages of surviving operation receipts. Rows are ordered by
    /// `(created_at_unix_seconds, operation_id)`; the pair supplied as `after` is an opaque
    /// service cursor and never caller authority.
    fn list_operations_for_history_backfill(
        &self,
        operator: &OperatorPrincipal,
        after_created_at_unix_seconds: Option<u64>,
        after_operation_id: Option<&str>,
        limit: u16,
    ) -> impl Future<Output = Result<Vec<OperationRecord>, StoreError>> + Send {
        async move {
            let _ = (
                self,
                operator,
                after_created_at_unix_seconds,
                after_operation_id,
                limit,
            );
            Err(StoreError::Backend {
                reason: "operation history backfill is not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    fn business_history(
        &self,
        operator: &OperatorPrincipal,
        query: &BusinessHistoryQuery,
    ) -> impl Future<Output = Result<BusinessHistoryPage, StoreError>> + Send {
        async move {
            let _ = (self, operator, query);
            Err(StoreError::Backend {
                reason: "business history is not supported by this store implementation".to_owned(),
            })
        }
    }

    fn business_history_detail(
        &self,
        operator: &OperatorPrincipal,
        scope: &HistoryScope,
        event_id: &str,
        retention_before_unix_seconds: u64,
    ) -> impl Future<Output = Result<Option<BusinessHistoryEvent>, StoreError>> + Send;

    /// Read one archive by its operator-scoped request identity, including ownership for
    /// authorization of receipts whose requests have left the live queue.
    fn get_registration_archive(
        &self,
        operator: &OperatorPrincipal,
        request_id: &str,
    ) -> impl Future<Output = Result<Option<RegistrationArchiveRecord>, StoreError>> + Send {
        async move {
            let _ = (self, operator, request_id);
            Err(StoreError::Backend {
                reason: "registration archive lookup is not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Read durable registration archives by the original public identity. The result is
    /// intentionally a bounded metadata record and never includes a private seed or token.
    fn registration_archives(
        &self,
        operator: &OperatorPrincipal,
        application_id: &str,
        key_id: &str,
        verifying_key: &[u8; 32],
    ) -> impl Future<Output = Result<Vec<RegistrationArchiveRecord>, StoreError>> + Send {
        async move {
            let _ = (self, operator, application_id, key_id, verifying_key);
            Err(StoreError::Backend {
                reason: "registration archives are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Insert one upgrade backfill archive outside a business operation. Normal filing and
    /// decision rows use the atomic snapshot/history method above.
    fn put_registration_archive(
        &self,
        operator: &OperatorPrincipal,
        archive: &RegistrationArchiveRecord,
    ) -> impl Future<Output = Result<(), StoreError>> + Send {
        async move {
            let _ = (self, operator, archive);
            Err(StoreError::Backend {
                reason:
                    "registration archive backfill is not supported by this store implementation"
                        .to_owned(),
            })
        }
    }

    fn put_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge: &StatusChallengeRecord,
    ) -> impl Future<Output = Result<(), StoreError>> + Send {
        async move {
            let _ = (self, operator, challenge);
            Err(StoreError::Backend {
                reason: "status challenges are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Atomically consume one applicant status challenge. A second consume, an expired record,
    /// or an unknown challenge is indistinguishable to the caller and returns `None`.
    fn consume_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge_id: &str,
        now_unix_seconds: u64,
    ) -> impl Future<Output = Result<Option<StatusChallengeRecord>, StoreError>> + Send {
        async move {
            let _ = (self, operator, challenge_id, now_unix_seconds);
            Err(StoreError::Backend {
                reason: "status challenges are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Read a challenge without consuming it. Signature verification happens before the
    /// single-use delete so an invalid proof cannot burn a valid applicant challenge.
    fn get_status_challenge(
        &self,
        operator: &OperatorPrincipal,
        challenge_id: &str,
    ) -> impl Future<Output = Result<Option<StatusChallengeRecord>, StoreError>> + Send {
        async move {
            let _ = (self, operator, challenge_id);
            Err(StoreError::Backend {
                reason: "status challenges are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Store a new subject session. A duplicate verifier is an `IdempotencyConflict`.
    fn put_subject_session(
        &self,
        operator: &OperatorPrincipal,
        session: &SubjectSessionRecord,
    ) -> impl Future<Output = Result<(), StoreError>> + Send {
        async move {
            let _ = (self, operator, session);
            Err(StoreError::Backend {
                reason: "subject sessions are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Read one session by verifier, revoked or not.
    fn get_subject_session(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
    ) -> impl Future<Output = Result<Option<SubjectSessionRecord>, StoreError>> + Send {
        async move {
            let _ = (self, operator, verifier);
            Err(StoreError::Backend {
                reason: "subject sessions are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Record a use of a live session. Returns `false` when the session is unknown or revoked.
    fn touch_subject_session(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
        last_used_at_unix_seconds: u64,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        async move {
            let _ = (self, operator, verifier, last_used_at_unix_seconds);
            Err(StoreError::Backend {
                reason: "subject sessions are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Revoke one live session. Returns `false` when it is unknown or already revoked.
    fn revoke_subject_session(
        &self,
        operator: &OperatorPrincipal,
        verifier: &str,
        reason: &str,
        now_unix_seconds: u64,
    ) -> impl Future<Output = Result<bool, StoreError>> + Send {
        async move {
            let _ = (self, operator, verifier, reason, now_unix_seconds);
            Err(StoreError::Backend {
                reason: "subject sessions are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Revoke every live session of one family. Returns how many were revoked.
    fn revoke_subject_session_family(
        &self,
        operator: &OperatorPrincipal,
        family: &str,
        reason: &str,
        now_unix_seconds: u64,
    ) -> impl Future<Output = Result<u64, StoreError>> + Send {
        async move {
            let _ = (self, operator, family, reason, now_unix_seconds);
            Err(StoreError::Backend {
                reason: "subject sessions are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }

    /// Delete sessions whose absolute expiry is before `before_unix_seconds`, at most
    /// `MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT` per call. Returns how many were deleted.
    fn purge_subject_sessions(
        &self,
        operator: &OperatorPrincipal,
        before_unix_seconds: u64,
    ) -> impl Future<Output = Result<u64, StoreError>> + Send {
        async move {
            let _ = (self, operator, before_unix_seconds);
            Err(StoreError::Backend {
                reason: "subject sessions are not supported by this store implementation"
                    .to_owned(),
            })
        }
    }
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
    /// payload's digest.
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

/// Domain sub-trait for Contextual Passport v2 evidence records, transitions, and
/// continuity rosters. Every method is tenant-partitioned: record and transition
/// identities carry `tenant_id`, reads and lists name the partition explicitly, and no
/// call ever crosses a tenant boundary.
pub trait EvidenceV2Store: Send + Sync {
    /// Store one v2 evidence record immutably under its `(tenant_id, record_kind,
    /// record_id)` identity, binding its delivery identity to the content digest. The
    /// tenant partition is `envelope.delivery.tenant_id`.
    ///
    /// Semantics, in order of judgement:
    /// - an already-bound delivery identity with this exact content is
    ///   [`EvidencePutOutcome::DuplicateDelivery`], an idempotent no-op;
    /// - an already-bound delivery identity with different content is
    ///   [`StoreError::IdempotencyConflict`];
    /// - an existing record identity under a different delivery identity refuses: a
    ///   record is admitted once, and a second admission under a new key would be the
    ///   duplication influence cannot multiply through;
    /// - an existing record identity with different bytes is
    ///   [`StoreError::ImmutableConflict`]; an erased record identity refuses any
    ///   re-admission;
    /// - otherwise the record is stored and journalled.
    fn put_evidence_record(
        &self,
        envelope: &EvidenceRecordEnvelope,
    ) -> impl Future<Output = Result<EvidencePutOutcome, StoreError>> + Send {
        async move {
            let _ = (self, envelope);
            Err(v2_evidence_unsupported())
        }
    }

    /// Read one stored v2 evidence record from `tenant_id`'s partition. Reads fail
    /// closed: an available payload whose digest no longer re-derives is reported as
    /// [`StoreError::Backend`], never returned.
    fn get_evidence_record(
        &self,
        tenant_id: &str,
        record_kind: &str,
        record_id: &str,
    ) -> impl Future<Output = Result<Option<StoredEvidenceRecord>, StoreError>> + Send {
        async move {
            let _ = (self, tenant_id, record_kind, record_id);
            Err(v2_evidence_unsupported())
        }
    }

    /// List every stored v2 evidence record in `tenant_id`'s partition, for complete-set
    /// rebuild cross-checks.
    fn list_evidence_records(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<Vec<StoredEvidenceRecord>, StoreError>> + Send {
        async move {
            let _ = (self, tenant_id);
            Err(v2_evidence_unsupported())
        }
    }

    /// List the payload-free coordinates of every stored v2 evidence record in
    /// `tenant_id`'s partition, ordered by `(record_kind, record_id)`. Reads fail closed
    /// exactly like [`Self::list_evidence_records`]: every payload digest is re-derived
    /// inside the store, but no payload bytes are returned.
    fn list_evidence_record_coordinates(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<Vec<StoredEvidenceRecordCoordinate>, StoreError>> + Send {
        async move {
            let _ = (self, tenant_id);
            Err(v2_evidence_unsupported())
        }
    }

    /// Store one v2 evidence lifecycle transition immutably under its `(tenant_id,
    /// transition_id)` identity, binding its delivery identity. The tenant partition is
    /// `envelope.delivery.tenant_id`. Exact duplicate delivery replays are no-ops even
    /// when their expected revision is stale. Otherwise the target record must exist in
    /// the same partition and its per-record lifecycle revision must equal
    /// `expected_lifecycle_revision`; mismatch is [`StoreError::RevisionConflict`]. A new
    /// transition, delivery binding, journal event, and revision increment are one atomic
    /// effect. Transitions are never erased.
    fn put_evidence_transition(
        &self,
        envelope: &EvidenceTransitionEnvelope,
    ) -> impl Future<Output = Result<EvidencePutOutcome, StoreError>> + Send {
        async move {
            let _ = (self, envelope);
            Err(v2_evidence_unsupported())
        }
    }

    /// Read one stored v2 evidence lifecycle transition from `tenant_id`'s partition.
    fn get_evidence_transition(
        &self,
        tenant_id: &str,
        transition_id: &str,
    ) -> impl Future<Output = Result<Option<StoredEvidenceTransition>, StoreError>> + Send {
        async move {
            let _ = (self, tenant_id, transition_id);
            Err(v2_evidence_unsupported())
        }
    }

    /// List every stored v2 evidence lifecycle transition in `tenant_id`'s partition.
    fn list_evidence_transitions(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<Vec<StoredEvidenceTransition>, StoreError>> + Send {
        async move {
            let _ = (self, tenant_id);
            Err(v2_evidence_unsupported())
        }
    }

    /// List the payload-free coordinates of every stored v2 evidence lifecycle transition in
    /// `tenant_id`'s partition, ordered by `transition_id`. Reads fail closed exactly like
    /// [`Self::list_evidence_transitions`], but no transition bytes are returned.
    fn list_evidence_transition_coordinates(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<Vec<StoredEvidenceTransitionCoordinate>, StoreError>> + Send
    {
        async move {
            let _ = (self, tenant_id);
            Err(v2_evidence_unsupported())
        }
    }

    /// Replace one stored record's content payload with the request's tombstone bytes,
    /// inside `request.tenant_id`'s partition.
    ///
    /// Refuses unless the named erasure transition is stored in the same partition and
    /// targets exactly the named record, and the record itself is stored. Erasure is
    /// terminal and idempotent: the same tombstone again is a no-op, a different tombstone
    /// is [`StoreError::ImmutableConflict`], and the delivery binding survives so a
    /// byte-identical redelivery after erasure still resolves as a duplicate delivery.
    fn erase_evidence_record(
        &self,
        request: &EvidenceErasureRequest,
    ) -> impl Future<Output = Result<(), StoreError>> + Send {
        async move {
            let _ = (self, request);
            Err(v2_evidence_unsupported())
        }
    }

    /// The digest one delivery identity is currently bound to, if any. Delivery bindings
    /// survive erasure: they exist for invalidation safety, not for content. The key
    /// already carries `tenant_id`.
    fn get_evidence_delivery(
        &self,
        delivery: &EvidenceDeliveryKey,
    ) -> impl Future<Output = Result<Option<String>, StoreError>> + Send {
        async move {
            let _ = (self, delivery);
            Err(v2_evidence_unsupported())
        }
    }

    /// Every delivery binding currently stored under one tenant, keyed by delivery
    /// identity. Delivery bindings survive erasure: they exist for invalidation safety,
    /// not for content.
    fn list_evidence_deliveries(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<BTreeMap<EvidenceDeliveryKey, String>, StoreError>> + Send
    {
        async move {
            let _ = (self, tenant_id);
            Err(v2_evidence_unsupported())
        }
    }

    /// Replace one tenant's sealed canonical-continuity roster whole, journalling the
    /// replacement. Current state exactly like a first-party control roster: the newest
    /// roster wins and history is in the journal. Bytes are stored verbatim and never
    /// interpreted; empty or oversized bytes refuse, and the detached governor signature
    /// must be exactly 128 lowercase hex characters. Shape is judged before the write
    /// (and before the compare-and-set fence) so a malformed signature is
    /// [`StoreError::RecordRefused`], never an incidental backend constraint failure.
    /// Cryptographic verification stays with the owning service.
    ///
    /// `expected` fences the write exactly like
    /// [`ServiceStateStore::put_service_snapshot`]: `None` means "no row yet", `Some(r)`
    /// means "the row is at revision `r`". A mismatch refuses with
    /// [`StoreError::RevisionConflict`] and writes nothing, and the comparison happens
    /// inside the same store transaction as the write, so a second publisher cannot
    /// silently discard the first one's roster. A successful write assigns exactly
    /// revision 1 when `expected` is `None`, or exactly `r + 1` when `expected` is
    /// `Some(r)`; that exact new revision is returned.
    fn put_continuity_roster(
        &self,
        tenant_id: &str,
        roster: &SealedContinuityRoster,
        expected: Option<SnapshotRevision>,
    ) -> impl Future<Output = Result<SnapshotRevision, StoreError>> + Send {
        async move {
            let _ = (self, tenant_id, roster, expected);
            Err(v2_evidence_unsupported())
        }
    }

    /// Read one tenant's stored canonical-continuity roster.
    fn get_continuity_roster(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<Option<StoredContinuityRoster>, StoreError>> + Send {
        async move {
            let _ = (self, tenant_id);
            Err(v2_evidence_unsupported())
        }
    }

    /// Read journal records from `tenant_id`'s evidence stream with
    /// `tenant_sequence > after_tenant_sequence`, oldest first, at most `limit`, clamped
    /// to [`MAX_JOURNAL_PAGE`]. A caller that needs more than the clamp pages on from the
    /// last returned `tenant_sequence`.
    ///
    /// The stream contains exactly the tenant-scoped events — every [`StoreEvent`] whose
    /// [`StoreEvent::tenant_id`] is `Some(tenant_id)` — in commit order. Events belonging
    /// to other tenants and store-global bookkeeping are never returned, so a routine
    /// commit elsewhere neither appears in nor displaces this tenant's coordinates.
    fn tenant_journal(
        &self,
        tenant_id: &str,
        after_tenant_sequence: u64,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<TenantJournalRecord>, StoreError>> + Send {
        async move {
            let _ = (self, tenant_id, after_tenant_sequence, limit);
            Err(v2_evidence_unsupported())
        }
    }

    /// Greatest committed `tenant_sequence` in `tenant_id`'s evidence stream, or 0 when
    /// the tenant has no journal rows.
    ///
    /// The probe also verifies the tenant stream is gapless from 1, refusing with
    /// [`StoreError::JournalNotGapless`] on a hole — adapters answer from row counts over
    /// that one tenant's stream, never by loading every event and never by scanning the
    /// store-global journal. The stream is append-only through every adapter, so two
    /// reads with equal high waters observed the identical tenant history: nothing can
    /// change or vanish beneath the water mark. Seal, rebuild, and authenticated-cut guards
    /// compare this instead of the global [`EngineArtifactStore::journal_high_water`]; its
    /// cost grows with the tenant's stream, so hot staleness probes and read-path cache
    /// keys use the cheaper [`EvidenceV2Store::tenant_journal_head`].
    fn tenant_journal_high_water(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<u64, StoreError>> + Send {
        async move {
            let _ = (self, tenant_id);
            Err(v2_evidence_unsupported())
        }
    }

    /// Greatest committed `tenant_sequence` in `tenant_id`'s evidence stream, or 0,
    /// WITHOUT the gapless verification
    /// [`EvidenceV2Store::tenant_journal_high_water`] performs.
    ///
    /// Adapters answer from the tenant stream's sequence key alone, so the probe stays
    /// cheap however long the journal grows. Because the stream is append-only and every
    /// tenant-scoped append takes the next `tenant_sequence`, two reads with equal heads
    /// still observed the identical tenant history. Use it only for staleness
    /// comparisons on hot paths; anything that seals, rebuilds, or attests to tenant
    /// evidence must use the verified [`EvidenceV2Store::tenant_journal_high_water`].
    /// The default delegates to the verified probe.
    fn tenant_journal_head(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<u64, StoreError>> + Send {
        async move { self.tenant_journal_high_water(tenant_id).await }
    }
}

/// The fail-closed default for stores that do not implement the Contextual Passport v2
/// evidence contract: refusing, never pretending to persist.
fn v2_evidence_unsupported() -> StoreError {
    StoreError::Backend {
        reason: "v2 evidence persistence is not supported by this store implementation".to_owned(),
    }
}

/// Canonical content digest used for digest-keyed records: `sha256:<hex>` over the
/// canonical serde bytes.
pub fn content_sha256<T: Serialize>(value: &T) -> Result<String, StoreError> {
    Ok(format!(
        "sha256:{:x}",
        Sha256::digest(canonical_bytes(value)?)
    ))
}

/// Digest over opaque bytes: `sha256:<hex>` over exactly the bytes given.
///
/// Unlike [`content_sha256`] this does not serialize anything and imposes no U+0000
/// restriction. That restriction exists only because PostgreSQL `jsonb` cannot represent
/// U+0000; sealed service snapshots are stored in `bytea`, which is byte-transparent, so
/// a NUL inside a signed payload is ordinary data and must survive a round trip untouched.
pub fn bytes_sha256(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

pub fn check_sealed_service_snapshot(snapshot: &SealedServiceSnapshot) -> Result<(), StoreError> {
    capacity::check_encoded_len_against_budget(
        snapshot.snapshot_bytes.len(),
        MAX_SERVICE_SNAPSHOT_BYTES,
        "sealed service snapshot",
    )
}

pub fn check_operation(operation: &OperationRecord) -> Result<(), StoreError> {
    check_operation_key(&operation.key)?;
    check_key(&operation.operation_id, "operation id")?;
    check_sha256(
        &operation.semantic_fingerprint_sha256,
        "operation semantic fingerprint",
    )?;
    if operation.created_at_unix_seconds == 0 || operation.created_at_unix_seconds > i64::MAX as u64
    {
        return refused("operation creation time must be positive and PostgreSQL-representable");
    }
    check_opaque_bytes(
        &operation.result_bytes,
        MAX_OPERATION_RESULT_BYTES,
        "operation result",
    )
}

pub fn check_operation_key(key: &OperationKey) -> Result<(), StoreError> {
    for (value, label) in [
        (&key.client_id, "operation client id"),
        (&key.application_id, "operation application id"),
        (&key.tenant_id, "operation tenant id"),
        (&key.api_major, "operation API major"),
        (&key.operation_kind, "operation kind"),
        (&key.idempotency_key, "operation idempotency key"),
    ] {
        check_key(value, label)?;
    }
    Ok(())
}

pub const MAX_BUSINESS_HISTORY_EVENT_BYTES: usize = 16 * 1024;
pub const MAX_BUSINESS_HISTORY_PAGE: u16 = 200;
pub const DEFAULT_BUSINESS_HISTORY_PAGE: u16 = 50;
pub const DEFAULT_BUSINESS_HISTORY_RETENTION_SECONDS: u64 = 365 * 24 * 60 * 60;
pub const MAX_BUSINESS_HISTORY_RETENTION_SECONDS: u64 = 10 * 365 * 24 * 60 * 60;
pub const MAX_BUSINESS_HISTORY_PURGE_PER_COMMIT: usize = 1_000;
/// Tenant-scoped history rows one list page examines, in position order, before the
/// kind/state/time/workload/identifier filters apply. A selective filter therefore costs at most
/// this many rows per page: when the window fills before `limit + 1` rows match, the page is
/// short (possibly empty) and its continuation cursor resumes after the last examined row.
pub const MAX_BUSINESS_HISTORY_SCAN_WINDOW: usize = 1_000;
const _: () = assert!(MAX_BUSINESS_HISTORY_SCAN_WINDOW > MAX_BUSINESS_HISTORY_PAGE as usize);
/// Maximum number of surviving operation receipts inspected in one upgrade-history page.
/// Startup backfill advances this cursor across bounded transactions so a large receipt table
/// cannot monopolize the service process.
pub const MAX_OPERATION_HISTORY_BACKFILL_PAGE: u16 = 200;
pub const STATUS_CHALLENGE_TTL_SECONDS: u64 = 120;

pub fn check_history_scope(scope: &HistoryScope) -> Result<(), StoreError> {
    match scope {
        HistoryScope::Workload {
            client_id,
            application_id,
            tenant_id,
        } => {
            check_key(client_id, "history client id")?;
            check_key(application_id, "history application id")?;
            check_key(tenant_id, "history tenant id")?;
        }
        HistoryScope::Tenant { tenant_id } => check_key(tenant_id, "history tenant id")?,
    }
    Ok(())
}

pub fn check_business_history_event(event: &BusinessHistoryEvent) -> Result<(), StoreError> {
    check_key(&event.event_id, "business history event id")?;
    if event.schema_version != 1 {
        return refused("business history schema version is unsupported");
    }
    check_history_scope(&event.scope)?;
    check_key(&event.actor_client_id, "business history actor client id")?;
    check_key(&event.target.resource_type, "business history target type")?;
    check_key(&event.target.resource_id, "business history target id")?;
    if let Some(value) = event.target.secondary_id.as_deref() {
        check_key(value, "business history target secondary id")?;
    }
    if let Some(operation_id) = event.operation_id.as_deref() {
        check_key(operation_id, "business history operation id")?;
    }
    if event.provenance.as_str() != "atomic-operation" {
        return refused("business history provenance is unsupported");
    }
    if event.recorded_at_unix_seconds == 0 || event.recorded_at_unix_seconds > i64::MAX as u64 {
        return refused(
            "business history recorded time must be positive and PostgreSQL-representable",
        );
    }
    check_key(&event.result_state, "business history result state")?;
    if let Some(label) = event.summary.label.as_deref() {
        check_key(label, "business history summary label")?;
    }
    if let Some(state) = event.summary.state.as_deref() {
        check_key(state, "business history summary state")?;
    }
    if let Some(signal_type) = event.summary.signal_type.as_deref() {
        check_key(signal_type, "business history summary signal type")?;
    }
    if let Some(idempotency_key) = event.summary.idempotency_key.as_deref() {
        check_key(idempotency_key, "business history idempotency key")?;
    }
    if let Some(subject) = event.summary.subject.as_deref() {
        check_key(subject, "business history summary subject")?;
    }
    if let Some(grant_id) = event.summary.owner_presentation_grant_id.as_deref() {
        check_key(grant_id, "business history summary grant id")?;
    }
    if let Some(purpose) = event.summary.purpose.as_deref() {
        check_key(purpose, "business history summary purpose")?;
    }
    if let Some(recipient) = event.summary.recipient.as_deref() {
        check_key(recipient, "business history summary recipient")?;
    }
    if let Some(reason_class) = event.summary.reason_class.as_deref() {
        check_key(reason_class, "business history summary reason class")?;
    }
    if let Some(adjudicator) = event.summary.adjudicator_client_id.as_deref() {
        check_key(
            adjudicator,
            "business history summary adjudicator client id",
        )?;
    }
    if let Some(proposer) = event.summary.proposer_client_id.as_deref() {
        check_key(proposer, "business history summary proposer client id")?;
    }
    if let Some(reason) = event.summary.proposer_reason_class.as_deref() {
        check_key(reason, "business history summary proposer reason class")?;
    }
    let bytes = canonical_bytes(event)?;
    if bytes.len() > MAX_BUSINESS_HISTORY_EVENT_BYTES {
        return refused("business history event exceeds the bounded row size");
    }
    Ok(())
}

pub fn check_business_history_query(query: &BusinessHistoryQuery) -> Result<(), StoreError> {
    check_history_scope(&query.scope)?;
    if query.limit == 0 || query.limit > MAX_BUSINESS_HISTORY_PAGE {
        return refused(format!(
            "business history page size must be between 1 and {MAX_BUSINESS_HISTORY_PAGE}"
        ));
    }
    if query
        .from_unix_seconds
        .zip(query.to_unix_seconds)
        .is_some_and(|(from, to)| from > to)
    {
        return refused("business history time range is reversed");
    }
    if query
        .state
        .as_ref()
        .is_some_and(|state| state.len() > MAX_STORE_KEY_BYTES)
    {
        return refused("business history state is too long");
    }
    if query
        .identifier
        .as_ref()
        .is_some_and(|value| value.len() > MAX_STORE_KEY_BYTES)
    {
        return refused("business history identifier is too long");
    }
    Ok(())
}

pub fn check_registration_archive(record: &RegistrationArchiveRecord) -> Result<(), StoreError> {
    check_key(&record.operator_principal, "registration archive operator")?;
    if let Some(tenant_id) = &record.scope_tenant_id {
        check_key(tenant_id, "registration archive scope tenant")?;
    }
    check_key(&record.request_id, "registration archive request id")?;
    check_key(
        &record.application_id,
        "registration archive application id",
    )?;
    check_key(&record.key_id, "registration archive key id")?;
    if record.verifying_key.iter().all(|byte| *byte == 0) {
        return refused("registration archive verifying key is invalid");
    }
    if record.contact.is_empty() || record.contact.len() > 2048 || record.subjects.is_empty() {
        return refused("registration archive metadata is outside its bounds");
    }
    if record.filed_at_unix_seconds == 0
        || record.pending_expires_at_unix_seconds < record.filed_at_unix_seconds
        || record.retention_deadline_unix_seconds < record.filed_at_unix_seconds
    {
        return refused("registration archive timestamps are not ordered");
    }
    if record.provenance.as_str() != "atomic-operation" {
        return refused("registration archive provenance is unsupported");
    }
    if let Some(decision) = &record.decision {
        check_key(&decision.status, "registration archive status")?;
        check_key(
            &decision.decided_by_client_id,
            "registration archive decision actor",
        )?;
        check_key(
            &decision.operation_id,
            "registration archive decision operation",
        )?;
        if decision.decided_at_unix_seconds < record.filed_at_unix_seconds {
            return refused("registration archive decision predates filing");
        }
    }
    Ok(())
}

/// The gate every adapter applies before storing a subject session.
pub fn check_subject_session(record: &SubjectSessionRecord) -> Result<(), StoreError> {
    check_key(&record.operator_principal, "subject session operator")?;
    check_sha256_hex(&record.verifier, "subject session verifier")?;
    check_key(&record.family, "subject session family")?;
    check_key(&record.application_id, "subject session application id")?;
    check_key(&record.class, "subject session class")?;
    if record.anchor.is_empty() || record.anchor.len() > MAX_SUBJECT_SESSION_ANCHOR_BYTES {
        return refused("subject session anchor is out of bounds");
    }
    if record.absolute_expires_at_unix_seconds <= record.issued_at_unix_seconds
        || record.absolute_expires_at_unix_seconds - record.issued_at_unix_seconds
            > MAX_SUBJECT_SESSION_LIFETIME_SECONDS
        || record.idle_timeout_seconds == 0
        || record.idle_timeout_seconds > MAX_SUBJECT_SESSION_LIFETIME_SECONDS
        || record.last_used_at_unix_seconds < record.issued_at_unix_seconds
        || record.absolute_expires_at_unix_seconds > i64::MAX as u64
    {
        return refused("subject session lifetime is out of bounds");
    }
    if let Some(reason) = &record.revocation_reason {
        check_key(reason, "subject session revocation reason")?;
    }
    if record.revoked_at_unix_seconds.is_some() != record.revocation_reason.is_some() {
        return refused("subject session revocation time and reason must appear together");
    }
    Ok(())
}

fn check_sha256_hex(value: &str, label: &str) -> Result<(), StoreError> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return refused(format!("{label} must be 64 lowercase hex characters"));
    }
    Ok(())
}

pub fn check_status_challenge(record: &StatusChallengeRecord) -> Result<(), StoreError> {
    check_key(&record.operator_principal, "status challenge operator")?;
    check_key(&record.challenge_id, "status challenge id")?;
    check_key(&record.application_id, "status challenge application id")?;
    check_key(&record.key_id, "status challenge key id")?;
    check_sha256(&record.nonce_digest, "status challenge nonce digest")?;
    if record.verifying_key.iter().all(|byte| *byte == 0) {
        return refused("status challenge verifying key is invalid");
    }
    if record.expires_at_unix_seconds < record.issued_at_unix_seconds
        || record.expires_at_unix_seconds - record.issued_at_unix_seconds
            > STATUS_CHALLENGE_TTL_SECONDS
    {
        return refused("status challenge lifetime exceeds the bounded window");
    }
    Ok(())
}

/// The gate every implementation applies to a v2 evidence delivery identity before
/// storing or looking anything up under it.
pub fn check_evidence_delivery_key(key: &EvidenceDeliveryKey) -> Result<(), StoreError> {
    check_key(&key.tenant_id, "evidence tenant id")?;
    check_key(&key.idempotency_key, "evidence idempotency key")?;
    if key.key_epoch > i64::MAX as u64 {
        return refused("evidence key epoch must be PostgreSQL-representable");
    }
    Ok(())
}

/// The gate every implementation applies before storing a v2 evidence record. It judges
/// only identities and bounds — the record bytes themselves are opaque and are never
/// parsed here.
pub fn check_evidence_record_envelope(envelope: &EvidenceRecordEnvelope) -> Result<(), StoreError> {
    check_key(&envelope.record_kind, "evidence record kind")?;
    check_key(&envelope.record_id, "evidence record id")?;
    check_evidence_delivery_key(&envelope.delivery)?;
    check_opaque_bytes(
        &envelope.record_bytes,
        MAX_EVIDENCE_RECORD_BYTES,
        "evidence record",
    )
}

/// The gate every implementation applies before storing a v2 evidence lifecycle
/// transition.
pub fn check_evidence_transition_envelope(
    envelope: &EvidenceTransitionEnvelope,
) -> Result<(), StoreError> {
    check_key(&envelope.transition_id, "evidence transition id")?;
    check_key(&envelope.target_kind, "evidence transition target kind")?;
    check_key(&envelope.target_id, "evidence transition target id")?;
    check_evidence_delivery_key(&envelope.delivery)?;
    if envelope.expected_lifecycle_revision > MAX_EVIDENCE_LIFECYCLE_REVISION {
        return refused(format!(
            "evidence lifecycle revision must be at most {MAX_EVIDENCE_LIFECYCLE_REVISION}"
        ));
    }
    check_opaque_bytes(
        &envelope.transition_bytes,
        MAX_EVIDENCE_RECORD_BYTES,
        "evidence transition",
    )
}

/// The gate every implementation applies before erasing a v2 evidence record.
pub fn check_evidence_erasure_request(request: &EvidenceErasureRequest) -> Result<(), StoreError> {
    check_key(&request.tenant_id, "evidence tenant id")?;
    check_key(&request.record_kind, "evidence record kind")?;
    check_key(&request.record_id, "evidence record id")?;
    check_key(
        &request.erasure_transition_id,
        "evidence erasure transition id",
    )?;
    check_opaque_bytes(
        &request.tombstone_bytes,
        MAX_EVIDENCE_TOMBSTONE_BYTES,
        "evidence tombstone",
    )
}

/// The gate every implementation applies before storing a sealed canonical-continuity
/// roster. The bytes are never read and the signature is never verified cryptographically.
/// Presence and bounds of the roster bytes still refuse, and the detached governor signature
/// must be exactly
/// [`CONTINUITY_SIGNATURE_HEX_LEN`] lowercase hex characters — the same representation
/// PostgreSQL enforces — because a roster that cannot be re-verified on open is not a
/// roster, and a nonempty-but-malformed signature must not be an adapter-specific SQL
/// failure.
pub fn check_continuity_roster(
    tenant_id: &str,
    roster: &SealedContinuityRoster,
) -> Result<(), StoreError> {
    check_key(tenant_id, "continuity roster tenant id")?;
    check_opaque_bytes(
        &roster.roster_bytes,
        MAX_CONTINUITY_ROSTER_BYTES,
        "sealed continuity roster",
    )?;
    check_continuity_signature_hex(&roster.signature_hex)
}

fn check_continuity_signature_hex(signature_hex: &str) -> Result<(), StoreError> {
    if is_lowercase_hex(signature_hex, CONTINUITY_SIGNATURE_HEX_LEN) {
        return Ok(());
    }
    Err(StoreError::RecordRefused {
        reason: "sealed continuity roster signature must be exactly 128 lowercase hex characters"
            .to_owned(),
    })
}

fn refused<T>(reason: impl Into<String>) -> Result<T, StoreError> {
    Err(StoreError::RecordRefused {
        reason: reason.into(),
    })
}

/// The lookup-time key gate every implementation shares: a read under a key that could
/// never have been stored is refused rather than silently finding nothing.
pub fn check_store_key(value: &str, label: &str) -> Result<(), StoreError> {
    check_key(value, label)
}

fn check_key(value: &str, label: &str) -> Result<(), StoreError> {
    if value.is_empty() || value.len() > MAX_STORE_KEY_BYTES || value.contains('\0') {
        return refused(format!(
            "{label} must be nonempty, NUL-free and at most {MAX_STORE_KEY_BYTES} bytes"
        ));
    }
    Ok(())
}

pub fn check_sha256(value: &str, label: &str) -> Result<(), StoreError> {
    let Some(hex) = value.strip_prefix("sha256:") else {
        return refused(format!("{label} is not a sha256 digest"));
    };
    if !is_lowercase_hex(hex, 64) {
        return refused(format!("{label} is not a canonical sha256 digest"));
    }
    Ok(())
}

fn is_lowercase_hex(value: &str, expected_len: usize) -> bool {
    value.len() == expected_len
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

fn check_opaque_bytes(bytes: &[u8], maximum: usize, label: &str) -> Result<(), StoreError> {
    if bytes.is_empty() || bytes.len() > maximum {
        return refused(format!(
            "{label} must be nonempty and at most {maximum} bytes"
        ));
    }
    Ok(())
}

/// Canonical serde bytes with the storability gate every implementation shares: content
/// containing U+0000 is refused, because PostgreSQL `jsonb` cannot represent it and the
/// reference must refuse exactly what any adapter must refuse. The refusal is a
/// `RecordRefused`, never a backend failure.
pub fn canonical_bytes<T: Serialize>(value: &T) -> Result<Vec<u8>, StoreError> {
    let bytes = serde_json::to_vec(value).map_err(|error| StoreError::Serialization {
        reason: error.to_string(),
    })?;
    if bytes.windows(6).any(|window| window == br"\u0000") {
        return Err(StoreError::RecordRefused {
            reason: "record contains U+0000, which no store backend can represent".to_owned(),
        });
    }
    Ok(bytes)
}

#[cfg(test)]
mod persist_06_tests {
    #![allow(clippy::unwrap_used)]

    #[test]
    fn remediation_persist_06_validator_shape_table() {
        super::conformance::check_continuity_signature_shape_cases().unwrap();
    }
}

#[cfg(test)]
mod persist_07_store_tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn operator() -> OperatorPrincipal {
        OperatorPrincipal::new("operator-principal").unwrap()
    }

    #[tokio::test]
    async fn remediation_persist_07_accepted_put_round_trips_and_over_budget_predicate_refuses() {
        let store = InMemoryStore::new();
        let principal = operator();
        let first = SealedServiceSnapshot {
            snapshot_bytes: b"persistable-v1".to_vec(),
        };
        let revision = ServiceStateStore::put_service_snapshot(&store, &principal, &first, None)
            .await
            .unwrap();
        assert!(
            check_encoded_len_against_budget(
                MAX_SERVICE_SNAPSHOT_BYTES.saturating_add(1),
                MAX_SERVICE_SNAPSHOT_BYTES,
                "sealed service snapshot",
            )
            .is_err()
        );
        let held = ServiceStateStore::get_service_snapshot(&store, &principal)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(held.revision, revision);
        assert_eq!(held.snapshot.snapshot_bytes, first.snapshot_bytes);

        let second = SealedServiceSnapshot {
            snapshot_bytes: b"persistable-v2".to_vec(),
        };
        ServiceStateStore::put_service_snapshot(&store, &principal, &second, Some(held.revision))
            .await
            .unwrap();
        let after = ServiceStateStore::get_service_snapshot(&store, &principal)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(after.snapshot.snapshot_bytes, second.snapshot_bytes);
    }
}

#[cfg(test)]
mod contribution_default_tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    struct UnsupportedContributionStore;

    impl ContributionLedgerStore for UnsupportedContributionStore {}

    fn assert_unsupported<T: std::fmt::Debug>(method: &str, result: Result<T, StoreError>) {
        match result {
            Err(StoreError::Backend { reason })
                if reason
                    == "contribution ledger is not supported by this store implementation" => {}
            other => panic!("{method} must refuse as unsupported, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn unsupported_contribution_store_refuses_all_reads() {
        let store = UnsupportedContributionStore;
        let operator = OperatorPrincipal::new("unsupported-contribution-store").unwrap();
        let scope = "tenant\u{1f}application\u{1f}subject";
        let query = ContributionProjectionQuery {
            scope_keys: vec![scope.to_owned()],
            grant_id: "grant".to_owned(),
            purpose: "living_record".to_owned(),
            recipient: "recipient".to_owned(),
            period_start: 1,
            period_end: 2,
            after_record_key: None,
            limit: 1,
        };

        assert_unsupported(
            "list_contribution_records",
            store.list_contribution_records(&operator).await,
        );
        assert_unsupported(
            "contribution_chain_head",
            store.contribution_chain_head(&operator).await,
        );
        assert_unsupported(
            "latest_contribution_record",
            store
                .latest_contribution_record(&operator, ContributionRecordKind::Claim, "claim-1")
                .await,
        );
        assert_unsupported(
            "first_contribution_record_in_scope",
            store
                .first_contribution_record_in_scope(&operator, ContributionRecordKind::Claim, scope)
                .await,
        );
        assert_unsupported(
            "contribution_projection",
            store.contribution_projection(&operator, &query).await,
        );
    }
}
