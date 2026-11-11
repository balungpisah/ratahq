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

mod authority;
pub mod capacity;
#[cfg(any(test, feature = "conformance"))]
pub mod conformance;
mod contribution;
mod evidence;
pub mod memory;
mod service;

use ratahq_engine::{
    ExecutionArtifact, FirstPartyControlRoster, MechanismManifest, ObservationSnapshot,
    OperatorPrincipal,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub use authority::*;
pub use capacity::{
    CAPACITY_MEASUREMENT_RESIDUAL, CapacityModel, POSTGRES_BYTEA_MAX_BYTES, ProducerBounds,
    check_encoded_len_against_budget, complete_composite_encoded_len,
    encoded_complete_composite_is_persistable,
};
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
    /// Written only by the retired legacy composite write. No store appends it any more (an
    /// authority commit journals nothing), but journals written before phase 6 hold it, so
    /// the variant stays decodable.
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
/// Continuity rosters are a separate `bytea` object, not nested inside the complete-service
/// JSON composite. 128 MiB is below PostgreSQL `bytea` ([`POSTGRES_BYTEA_MAX_BYTES`]) with
/// the same class of headroom as [`MAX_SERVICE_SNAPSHOT_BYTES`]. Declared continuity-entry
/// maxima are modelled in [`CapacityModel`]; they are not a persistability proof by themselves.
pub const MAX_CONTINUITY_ROSTER_BYTES: usize = 128 * 1024 * 1024;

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
mod journal_event_tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    /// No store appends `ServiceSnapshotReplaced` any more, but journals written before the
    /// legacy composite write was retired hold it: such a row must still decode exactly.
    #[test]
    fn a_retired_service_snapshot_replaced_journal_row_still_decodes() {
        let digest = bytes_sha256(b"legacy-head");
        let row = serde_json::json!({
            "sequence": 7,
            "recorded_at_unix_seconds": 1_700_000_000_u64,
            "event": {
                "kind": "service-snapshot-replaced",
                "operator_principal": "operator-principal",
                "service_snapshot_sha256": digest,
            },
        });
        let decoded: JournalRecord = serde_json::from_value(row.clone()).unwrap();
        assert_eq!(
            decoded,
            JournalRecord {
                sequence: 7,
                recorded_at_unix_seconds: 1_700_000_000,
                event: StoreEvent::ServiceSnapshotReplaced {
                    operator_principal: "operator-principal".to_owned(),
                    service_snapshot_sha256: digest,
                },
            }
        );
        assert_eq!(decoded.event.tenant_id(), None);
        assert_eq!(serde_json::to_value(&decoded).unwrap(), row);
    }
}

#[cfg(test)]
mod persist_07_store_tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn operator() -> OperatorPrincipal {
        OperatorPrincipal::new("operator-principal").unwrap()
    }

    /// The persistence budget is now the authority head bound: a head one byte over
    /// [`MAX_AUTHORITY_HEAD_BYTES`] is refused before storage (no row, no journal), a head at
    /// the bound round trips exactly, and an over-bound head never replaces it.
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
        assert!(store.journal(0, 10).await.unwrap().is_empty());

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
