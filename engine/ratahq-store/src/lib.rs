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
//! - **The journal is the tenant evidence stream: append-only and gapless per tenant.** Every
//!   event belongs to one tenant; each append takes the next `tenant_sequence` of that tenant's
//!   stream from 1, and readers page one tenant's stream by `after_tenant_sequence`. Authority
//!   commits journal nothing.
//! - **The authority head is opaque and is the sole revision authority.** Its signed bytes
//!   and the authority rows' values are stored verbatim. The store never parses or verifies
//!   them: verification belongs to whoever holds the verifying keys. The store refuses an
//!   empty head or one over `MAX_AUTHORITY_HEAD_BYTES`. A stored head over that bound is
//!   refused from its length and a short prefix without being transferred; the prefix is
//!   compared, not parsed, only to tell an earlier build's format-10 composite
//!   (`StoreError::LegacyCompositeHead`) from any other oversized value.
//! - **Nothing is validated away.** The store refuses invalid input rather than storing
//!   it: a record that fails its shape gates, and any record containing U+0000 (which no
//!   backend can represent), refuses. A stored record is one the engine already accepted.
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

mod authority;
#[cfg(any(test, feature = "conformance"))]
pub mod conformance;
mod contribution;
mod evidence;
pub mod memory;
mod service;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub use authority::*;
pub use contribution::*;
pub use evidence::*;
pub use memory::InMemoryStore;
pub use ratahq_contract::BusinessEventKind;
pub use service::*;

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
    /// The stored authority head is a format-10 sealed composite an earlier build wrote, over
    /// [`MAX_AUTHORITY_HEAD_BYTES`]. It was recognised from its first bytes
    /// ([`LEGACY_COMPOSITE_PREFIX`]) and refused without being transferred. Authority rows have
    /// no migration from it: the deployment is re-initialised.
    #[error(
        "the stored authority head is an earlier build's format-10 sealed composite \
         ({stored_bytes} bytes); re-initialise the deployment to adopt authority rows"
    )]
    LegacyCompositeHead { stored_bytes: u64 },
}

/// One append-only journal event. The store assigns `sequence` (increasing across all tenants;
/// not gapless, and not a coordinate any reader verifies) and `recorded_at_unix_seconds`; the
/// caller supplies what happened.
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
    /// The tenant partition the event belongs to. Every event is tenant-scoped: evidence
    /// records, transitions, erasures and continuity-roster replacements.
    ///
    /// [`EvidenceV2Store::tenant_journal`] serves each tenant's events: each append assigns a
    /// per-tenant `tenant_sequence` in commit order so one tenant's history can be paged,
    /// verified gapless, and fenced without scanning or advancing on every other tenant's
    /// writes.
    pub fn tenant_id(&self) -> &str {
        match self {
            Self::EvidenceRecordStored { tenant_id, .. }
            | Self::EvidenceTransitionStored { tenant_id, .. }
            | Self::EvidenceRecordErased { tenant_id, .. }
            | Self::ContinuityRosterReplaced { tenant_id, .. } => tenant_id,
        }
    }
}

/// One journal record in a single tenant's evidence stream.
///
/// `tenant_sequence` is the gapless per-tenant coordinate assigned in commit order (see
/// [`StoreEvent::tenant_id`]); `record` is the underlying journal row, whose `sequence` is
/// the store-wide order. Two observations of one tenant's stream with equal high waters saw
/// the identical history, and a removed or reordered middle row produces a gap a verifier
/// refuses rather than reads past.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TenantJournalRecord {
    pub tenant_sequence: u64,
    pub record: JournalRecord,
}

/// Exact lowercase-hex length of a detached ed25519 signature (64 bytes). Continuity-roster
/// writes refuse any other shape; the store never verifies the signature cryptographically.
pub const CONTINUITY_SIGNATURE_HEX_LEN: usize = 128;

pub const MAX_OPERATION_RESULT_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_STORE_KEY_BYTES: usize = 512;

/// Greatest tenant journal page either [`Store`] adapter serves in one call, whatever the
/// caller asks for. Callers that need more page with `after_tenant_sequence`. The serving shell caps
/// lower still, and rebuild pages at 512; this bound exists so one unbounded `LIMIT`
/// cannot turn a journal read into an O(history) allocation.
pub const MAX_JOURNAL_PAGE: usize = 10_000;

/// Greatest number of expired operation rows one committed service write deletes.
/// Pruning is amortized: a backlog older than the service horizon drains oldest-first
/// over later commits instead of stalling one commit, while expiry still releases
/// operation identifiers immediately (see [`ServiceStateStore::commit_authority`]).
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
/// Continuity rosters are a separate `bytea` object. 128 MiB is below PostgreSQL's 1 GiB
/// `bytea` maximum with ample headroom.
pub const MAX_CONTINUITY_ROSTER_BYTES: usize = 128 * 1024 * 1024;

/// The persistence contract. Async so network-backed adapters fit; the in-memory reference
/// resolves immediately. `Store` composes the three service domain sub-traits: any type that
/// implements [`ServiceStateStore`], [`ContributionLedgerStore`] and [`EvidenceV2Store`] is a
/// `Store` through the blanket implementation below, so consumers keep `S: Store` bounds while
/// adapters implement each domain trait directly. Every method of the three is required: no
/// trait answers "unsupported" on an adapter's behalf.
/// Implementations must be `Send + Sync`, which every domain sub-trait already requires.
pub trait Store: ServiceStateStore + ContributionLedgerStore + EvidenceV2Store {}
impl<T> Store for T where T: ServiceStateStore + ContributionLedgerStore + EvidenceV2Store {}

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
/// U+0000; authority heads are stored in `bytea`, which is byte-transparent, so
/// a NUL inside a signed payload is ordinary data and must survive a round trip untouched.
pub fn bytes_sha256(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

pub(crate) fn refused<T>(reason: impl Into<String>) -> Result<T, StoreError> {
    Err(StoreError::RecordRefused {
        reason: reason.into(),
    })
}

/// The lookup-time key gate every implementation shares: a read under a key that could
/// never have been stored is refused rather than silently finding nothing.
pub fn check_store_key(value: &str, label: &str) -> Result<(), StoreError> {
    check_key(value, label)
}

pub(crate) fn check_key(value: &str, label: &str) -> Result<(), StoreError> {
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

pub(crate) fn is_lowercase_hex(value: &str, expected_len: usize) -> bool {
    value.len() == expected_len
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub(crate) fn check_opaque_bytes(
    bytes: &[u8],
    maximum: usize,
    label: &str,
) -> Result<(), StoreError> {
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
    use ratahq_engine::OperatorPrincipal;

    fn operator() -> OperatorPrincipal {
        OperatorPrincipal::new("operator-principal").unwrap()
    }

    /// The persistence budget is now the authority head bound: a head one byte over
    /// [`MAX_AUTHORITY_HEAD_BYTES`] is refused before storage (no row, no receipt or history,
    /// no journal row), a head at the bound round trips exactly, and an over-bound head never
    /// replaces it.
    #[tokio::test]
    async fn remediation_persist_07_accepted_put_round_trips_and_over_budget_predicate_refuses() {
        use crate::conformance::support::publish_head;

        let store = InMemoryStore::new();
        let principal = operator();
        let over_budget = SealedServiceSnapshot {
            snapshot_bytes: vec![0; MAX_AUTHORITY_HEAD_BYTES + 1],
        };
        assert!(matches!(
            publish_head(&store, &principal, &over_budget, None).await,
            Err(StoreError::RecordRefused { .. })
        ));
        assert_eq!(
            ServiceStateStore::get_service_snapshot(&store, &principal)
                .await
                .unwrap(),
            None
        );
        assert_eq!(
            store.authority_start_probe(&principal).await.unwrap(),
            AuthorityStartProbe::default()
        );
        assert!(
            store
                .tenant_journal(crate::conformance::support::WITNESS_TENANT, 0, 10)
                .await
                .unwrap()
                .is_empty()
        );
        // The whole journal, every tenant: still empty.
        assert_eq!(store.journal_len_for_test().unwrap(), (0, 0));

        let at_budget = SealedServiceSnapshot {
            snapshot_bytes: vec![1; MAX_AUTHORITY_HEAD_BYTES],
        };
        let revision = publish_head(&store, &principal, &at_budget, None)
            .await
            .unwrap();
        let held = ServiceStateStore::get_service_snapshot(&store, &principal)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(held.revision, revision);
        assert_eq!(held.snapshot, at_budget);
        assert!(matches!(
            publish_head(&store, &principal, &over_budget, Some(held.revision)).await,
            Err(StoreError::RecordRefused { .. })
        ));
        let after = ServiceStateStore::get_service_snapshot(&store, &principal)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(after, held);
        // Head commits journal nothing, accepted or refused: the whole journal is still empty.
        assert_eq!(store.journal_len_for_test().unwrap(), (0, 0));
    }
}
