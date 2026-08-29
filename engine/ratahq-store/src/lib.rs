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
//! - **Nothing is validated away.** The store refuses invalid input rather than storing
//!   it: a snapshot that fails structural validation, a manifest whose digest does not
//!   verify, an artifact that fails its own `validate`, an artifact whose manifest is not
//!   already stored or whose binding to it does not verify, and any record containing
//!   U+0000 (which no backend can represent) all refuse. A stored record is one the
//!   engine already accepted.

pub mod memory;

use ratahq_engine::{
    ExecutionArtifact, FirstPartyControlRoster, MechanismManifest, ObservationSnapshot,
    OperatorPrincipal,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub use memory::InMemoryStore;

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum StoreError {
    /// A digest-keyed record already exists with different content. Immutable records are
    /// never overwritten; the conflict is reported, not resolved.
    #[error("immutable record {key} already exists with different content")]
    ImmutableConflict { key: String },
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
}

/// The persistence contract. Async so network-backed adapters fit; the in-memory reference
/// resolves immediately. Implementations must be `Send + Sync`.
pub trait Store: Send + Sync {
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
    /// `limit`.
    fn journal(
        &self,
        after_sequence: u64,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<JournalRecord>, StoreError>> + Send;
}

/// Canonical content digest used for digest-keyed records: `sha256:<hex>` over the
/// canonical serde bytes.
pub fn content_sha256<T: Serialize>(value: &T) -> Result<String, StoreError> {
    Ok(format!(
        "sha256:{:x}",
        Sha256::digest(canonical_bytes(value)?)
    ))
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
