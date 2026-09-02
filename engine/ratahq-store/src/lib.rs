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
//! - **Sealed control-plane state is opaque.** A tenant-registry snapshot is stored as
//!   signed bytes plus its detached signature. The store never parses, interprets, or
//!   verifies those bytes: verification belongs to whoever holds the verifying key. The
//!   store's only judgement is that neither half is empty, because a snapshot that cannot
//!   be verified is not a snapshot.
//! - **Nothing is validated away.** The store refuses invalid input rather than storing
//!   it: a snapshot that fails structural validation, a manifest whose digest does not
//!   verify, an artifact that fails its own `validate`, an artifact whose manifest is not
//!   already stored or whose binding to it does not verify, and any record containing
//!   U+0000 (which no backend can represent) all refuse. A stored record is one the
//!   engine already accepted.
//! - **v2 evidence bytes are opaque, evidence identities are not.** Contextual Passport v2
//!   evidence records and lifecycle transitions are stored as exact canonical bytes the
//!   store never parses, under identities and delivery keys it does judge: a record
//!   identity is immutable, a delivery identity is idempotent, a transition whose target
//!   record is not stored refuses, and erasure replaces the content payload with a
//!   non-reconstructing tombstone only when the authoritative erasure transition is
//!   already stored. Erasure preserves identity, delivery binding, and the original
//!   content digest — a tombstone is a disposition record, not a deletion of history.

pub mod memory;

use ratahq_engine::{
    ExecutionArtifact, FirstPartyControlRoster, MechanismManifest, ObservationSnapshot,
    OperatorPrincipal,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

pub use memory::InMemoryStore;

/// The revision of one operator's registry snapshot row.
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

/// A stored registry snapshot together with the revision it was read at.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredRegistrySnapshot {
    pub snapshot: SealedRegistrySnapshot,
    pub revision: SnapshotRevision,
}

#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum StoreError {
    /// Another writer changed the row since the revision this write expected. Nothing was
    /// written. Retrying blindly would be the clobber this refusal exists to prevent.
    #[error("registry snapshot revision conflict: expected {expected:?}, found {found:?}")]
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
    /// The operator's sealed tenant-registry snapshot was replaced whole. The digest is
    /// taken over the sealed bytes exactly as supplied; the store still does not read them.
    RegistrySnapshotReplaced {
        operator_principal: String,
        registry_snapshot_sha256: String,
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
    /// One Contextual Passport v2 evidence record was stored under its immutable identity.
    EvidenceRecordStored {
        record_kind: String,
        record_id: String,
        record_sha256: String,
    },
    /// One v2 evidence lifecycle transition was stored, targeting an already-stored record.
    EvidenceTransitionStored {
        transition_id: String,
        target_kind: String,
        target_id: String,
        transition_sha256: String,
    },
    /// A v2 evidence record's content payload was replaced by its non-reconstructing
    /// tombstone under an already-stored erasure transition. Identity and delivery binding
    /// survive; content does not.
    EvidenceRecordErased {
        record_kind: String,
        record_id: String,
        erasure_transition_id: String,
        tombstone_sha256: String,
    },
    /// One tenant's sealed canonical-continuity roster was replaced whole. The bytes are
    /// opaque to the store exactly like a sealed registry snapshot's.
    ContinuityRosterReplaced {
        tenant_id: String,
        roster_sha256: String,
    },
}

/// The largest sealed snapshot this store will hold.
///
/// The bytes are opaque, so the store cannot judge their content — but it can refuse to be a
/// place where something unbounded is put.
///
/// The number is derived, not chosen. `ratahq-tenancy` permits 50,000 applications, each
/// declaring up to 256 capability identifiers of up to 128 bytes, plus endpoints, contacts,
/// display text, quotas, lifecycle history and credential epochs — and the snapshot is JSON,
/// which roughly doubles binary sizes. An earlier value of 64 MiB was below what those limits
/// allow: a registry that every tenancy bound accepted could become unstorable, and the service
/// would poison itself holding state it could not persist. 4 GiB is above the producer's
/// worst case and still refuses something genuinely unbounded.
pub const MAX_REGISTRY_SNAPSHOT_BYTES: usize = 4 * 1024 * 1024 * 1024;

/// The largest signature string this store will hold. A detached ed25519 signature is 128 hex
/// characters; anything materially larger is not a signature.
pub const MAX_SIGNATURE_BYTES: usize = 512;

/// PostgreSQL `bytea` is limited to 1 GiB. This lower bound leaves headroom for the row,
/// transaction and driver while still accommodating the complete bounded service composite.
pub const MAX_SERVICE_SNAPSHOT_BYTES: usize = 512 * 1024 * 1024;
pub const MAX_OPERATION_RESULT_BYTES: usize = 16 * 1024 * 1024;
pub const MAX_STORE_KEY_BYTES: usize = 512;

/// The largest v2 evidence record or lifecycle transition payload this store will hold.
///
/// The bytes are opaque, but the producer's own bounds make the worst case small: evidence
/// identifiers are capped at 128 bytes, justifications at 1,024, context collections at a
/// governed maximum of 4, and every other wire field is a fixed-size digest, timestamp, or
/// small enum. 1 MiB is far above any wire the contracts can produce and still refuses
/// something genuinely unbounded.
pub const MAX_EVIDENCE_RECORD_BYTES: usize = 1024 * 1024;

/// The largest v2 evidence tombstone this store will hold. A tombstone carries record
/// coordinates and lifecycle disposition — never content — so its bound is far below the
/// record bound.
pub const MAX_EVIDENCE_TOMBSTONE_BYTES: usize = 16 * 1024;

/// The largest sealed canonical-continuity roster this store will hold.
///
/// Derived like [`MAX_REGISTRY_SNAPSHOT_BYTES`]: `ratahq-tenancy` permits 50,000
/// applications, each continuity entry binds bounded identifiers (≤128 bytes) plus JSON
/// overhead, so the producer's worst case is tens of megabytes. 128 MiB is above it and
/// still refuses something unbounded.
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

/// One operator's sealed tenant-registry snapshot: the signed bytes and the detached
/// signature that authenticates them, which are only ever stored and returned together.
///
/// The bytes are **opaque** to the store. Registry identifiers, tombstones, and versions
/// live inside them, and the store neither parses nor validates any of it — a snapshot is
/// meaningful only to a holder of the verifying key, and the store holds no key.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SealedRegistrySnapshot {
    /// The sealed snapshot exactly as it was signed. Binary, not text and not JSON.
    pub snapshot_bytes: Vec<u8>,
    /// The detached signature over `snapshot_bytes`, hex-encoded. Stored alongside the
    /// bytes and returned with them: a snapshot whose signature was dropped is worthless.
    pub signature_hex: String,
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
    /// Stored (or already stored byte-identically under this exact delivery identity).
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

/// One stored v2 evidence record. Identity, delivery binding, and the original content
/// digest survive erasure — invalidation safety needs them — but the content bytes do not.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredEvidenceRecord {
    pub record_kind: String,
    pub record_id: String,
    /// `sha256:<hex>` over the record bytes as first stored. Retained after erasure as the
    /// record's content witness; it can no longer be re-derived from what is held, which
    /// is exactly what makes the tombstone non-reconstructing.
    pub record_sha256: String,
    pub delivery: EvidenceDeliveryKey,
    pub payload: EvidencePayload,
    /// `sha256:<hex>` over the tombstone bytes, present exactly when the payload is
    /// [`EvidencePayload::Erased`] and `None` while the record bytes are held. The tombstone
    /// is opaque and non-reconstructing, but it is still digest-witnessed: a read whose
    /// tombstone bytes no longer re-derive this witness is corruption and fails closed, so
    /// erasure disposition records cannot be silently rewritten in place.
    pub tombstone_sha256: Option<String>,
}

/// One v2 evidence lifecycle transition presented for storage. The target record must
/// already be stored: a transition about a record the store has never seen is refused,
/// not archived — the same rule an artifact's manifest binding follows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvidenceTransitionEnvelope {
    pub transition_id: String,
    pub target_kind: String,
    pub target_id: String,
    pub delivery: EvidenceDeliveryKey,
    pub transition_bytes: Vec<u8>,
}

/// One stored v2 evidence lifecycle transition. Transitions are immutable and are never
/// erased: they are the authority under which record content is erased.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredEvidenceTransition {
    pub transition_id: String,
    pub target_kind: String,
    pub target_id: String,
    pub transition_sha256: String,
    pub delivery: EvidenceDeliveryKey,
    pub transition_bytes: Vec<u8>,
}

/// An erasure request: replace one stored record's content payload with a tombstone under
/// an already-stored erasure transition targeting exactly that record.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EvidenceErasureRequest {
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
/// Like a sealed registry snapshot, the detached governor signature is stored alongside the
/// bytes and returned with them: a roster whose signature was dropped cannot be re-verified
/// on open, so it is not a roster.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SealedContinuityRoster {
    pub roster_bytes: Vec<u8>,
    /// The detached governor signature over `roster_bytes`, hex-encoded. Stored with the
    /// bytes and returned with them so an opener holding the verifying key can re-authenticate
    /// the roster rather than trusting the row.
    pub signature_hex: String,
}

/// A stored continuity roster together with the revision it was read at. The revision is the
/// compare-and-set fence [`Store::put_continuity_roster`] writes against, exactly like
/// [`StoredRegistrySnapshot`].
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredContinuityRoster {
    pub roster: SealedContinuityRoster,
    pub revision: SnapshotRevision,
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

    /// Replace the operator's sealed tenant-registry snapshot whole, journalling the
    /// replacement. Current state, exactly like a roster: the newest snapshot wins and the
    /// history is in the journal, not in an overwritten row.
    ///
    /// The bytes are stored verbatim and never interpreted. Empty bytes or an empty
    /// signature refuse with [`StoreError::RecordRefused`]: an unverifiable snapshot is
    /// worse than no snapshot, so it is not stored.
    /// `expected` fences the write: `None` means "no row yet", `Some(r)` means "the row is at
    /// revision `r`". A mismatch refuses with [`StoreError::RevisionConflict`] and writes
    /// nothing, so a second writer cannot silently discard the first one's state. A successful
    /// write assigns exactly revision 1 when `expected` is `None`, or exactly `r + 1` when
    /// `expected` is `Some(r)`; revision exhaustion refuses without writing. The returned value
    /// is that exact newly assigned revision. Callers may therefore bind a staged snapshot to its
    /// publication revision before issuing the compare-and-set.
    fn put_registry_snapshot(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedRegistrySnapshot,
        expected: Option<SnapshotRevision>,
    ) -> impl Future<Output = Result<SnapshotRevision, StoreError>> + Send;

    fn get_registry_snapshot(
        &self,
        operator: &OperatorPrincipal,
    ) -> impl Future<Output = Result<Option<StoredRegistrySnapshot>, StoreError>> + Send;

    /// Publish the complete opaque service state under the operator's one revision authority.
    /// Before cutover, `expected` compares to the legacy registry row. After the first complete
    /// snapshot, it compares only to the complete snapshot and legacy writes are fenced out.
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

    /// Atomically publish one complete service candidate and its immutable operation result.
    /// An exact existing operation returns its original bytes and leaves the service revision
    /// unchanged. `prune_before` is a service-proven horizon, not a store clock decision.
    fn put_service_snapshot_and_operation(
        &self,
        operator: &OperatorPrincipal,
        snapshot: &SealedServiceSnapshot,
        expected: SnapshotRevision,
        operation: &OperationRecord,
        prune_before_unix_seconds: u64,
    ) -> impl Future<Output = Result<AtomicServiceOperationOutcome, StoreError>> + Send;

    /// Read a supported operation result in the authenticated service operator's partition.
    fn get_operation(
        &self,
        operator: &OperatorPrincipal,
        key: &OperationKey,
    ) -> impl Future<Output = Result<Option<OperationRecord>, StoreError>> + Send;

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

    /// Store one v2 evidence record immutably under its `(record_kind, record_id)`
    /// identity, binding its delivery identity to the content digest.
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

    /// Read one stored v2 evidence record. Reads fail closed: an available payload whose
    /// digest no longer re-derives is reported as [`StoreError::Backend`], never returned.
    fn get_evidence_record(
        &self,
        record_kind: &str,
        record_id: &str,
    ) -> impl Future<Output = Result<Option<StoredEvidenceRecord>, StoreError>> + Send {
        async move {
            let _ = (self, record_kind, record_id);
            Err(v2_evidence_unsupported())
        }
    }

    /// List every stored v2 evidence record, for complete-set rebuild cross-checks.
    fn list_evidence_records(
        &self,
    ) -> impl Future<Output = Result<Vec<StoredEvidenceRecord>, StoreError>> + Send {
        async move {
            let _ = self;
            Err(v2_evidence_unsupported())
        }
    }

    /// Store one v2 evidence lifecycle transition immutably under its `transition_id`,
    /// binding its delivery identity. The target record must already be stored; the
    /// delivery and immutability judgements mirror [`Store::put_evidence_record`].
    /// Transitions are never erased.
    fn put_evidence_transition(
        &self,
        envelope: &EvidenceTransitionEnvelope,
    ) -> impl Future<Output = Result<EvidencePutOutcome, StoreError>> + Send {
        async move {
            let _ = (self, envelope);
            Err(v2_evidence_unsupported())
        }
    }

    fn get_evidence_transition(
        &self,
        transition_id: &str,
    ) -> impl Future<Output = Result<Option<StoredEvidenceTransition>, StoreError>> + Send {
        async move {
            let _ = (self, transition_id);
            Err(v2_evidence_unsupported())
        }
    }

    /// List every stored v2 evidence lifecycle transition.
    fn list_evidence_transitions(
        &self,
    ) -> impl Future<Output = Result<Vec<StoredEvidenceTransition>, StoreError>> + Send {
        async move {
            let _ = self;
            Err(v2_evidence_unsupported())
        }
    }

    /// Replace one stored record's content payload with the request's tombstone bytes.
    ///
    /// Refuses unless the named erasure transition is stored and targets exactly the named
    /// record, and the record itself is stored. Erasure is terminal and idempotent: the
    /// same tombstone again is a no-op, a different tombstone is
    /// [`StoreError::ImmutableConflict`], and the delivery binding survives so a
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
    /// survive erasure: they exist for invalidation safety, not for content.
    fn get_evidence_delivery(
        &self,
        delivery: &EvidenceDeliveryKey,
    ) -> impl Future<Output = Result<Option<String>, StoreError>> + Send {
        async move {
            let _ = (self, delivery);
            Err(v2_evidence_unsupported())
        }
    }

    /// Replace one tenant's sealed canonical-continuity roster whole, journalling the
    /// replacement. Current state exactly like a first-party control roster: the newest
    /// roster wins and history is in the journal. Bytes are stored verbatim and never
    /// interpreted; empty bytes, an empty signature, or oversized bytes refuse.
    ///
    /// `expected` fences the write exactly like [`Store::put_registry_snapshot`]: `None`
    /// means "no row yet", `Some(r)` means "the row is at revision `r`". A mismatch refuses
    /// with [`StoreError::RevisionConflict`] and writes nothing, and the comparison happens
    /// inside the same store transaction as the write, so a second publisher cannot silently
    /// discard the first one's roster. A successful write assigns exactly revision 1 when
    /// `expected` is `None`, or exactly `r + 1` when `expected` is `Some(r)`; that exact new
    /// revision is returned.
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

    fn get_continuity_roster(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<Option<StoredContinuityRoster>, StoreError>> + Send {
        async move {
            let _ = (self, tenant_id);
            Err(v2_evidence_unsupported())
        }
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
/// U+0000; sealed registry snapshots are stored in `bytea`, which is byte-transparent, so
/// a NUL inside a signed payload is ordinary data and must survive a round trip untouched.
pub fn bytes_sha256(bytes: &[u8]) -> String {
    format!("sha256:{:x}", Sha256::digest(bytes))
}

/// The gate every implementation applies before storing a sealed registry snapshot. It
/// checks only that both halves are present — nothing here reads, parses, or verifies the
/// snapshot, which the store is deliberately unable to do.
pub fn check_sealed_registry_snapshot(snapshot: &SealedRegistrySnapshot) -> Result<(), StoreError> {
    if snapshot.snapshot_bytes.is_empty() {
        return Err(StoreError::RecordRefused {
            reason: "sealed registry snapshot has no bytes".to_owned(),
        });
    }
    if snapshot.signature_hex.is_empty() {
        return Err(StoreError::RecordRefused {
            reason: "sealed registry snapshot has no signature".to_owned(),
        });
    }
    if snapshot.snapshot_bytes.len() > MAX_REGISTRY_SNAPSHOT_BYTES {
        return Err(StoreError::RecordRefused {
            reason: format!(
                "sealed registry snapshot is {} bytes, above the {MAX_REGISTRY_SNAPSHOT_BYTES} \
                 byte limit",
                snapshot.snapshot_bytes.len()
            ),
        });
    }
    if snapshot.signature_hex.len() > MAX_SIGNATURE_BYTES {
        return Err(StoreError::RecordRefused {
            reason: format!(
                "sealed registry snapshot signature is {} bytes, above the {MAX_SIGNATURE_BYTES} \
                 byte limit",
                snapshot.signature_hex.len()
            ),
        });
    }
    Ok(())
}

pub fn check_sealed_service_snapshot(snapshot: &SealedServiceSnapshot) -> Result<(), StoreError> {
    check_opaque_bytes(
        &snapshot.snapshot_bytes,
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
    check_opaque_bytes(
        &envelope.transition_bytes,
        MAX_EVIDENCE_RECORD_BYTES,
        "evidence transition",
    )
}

/// The gate every implementation applies before erasing a v2 evidence record.
pub fn check_evidence_erasure_request(request: &EvidenceErasureRequest) -> Result<(), StoreError> {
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
/// roster. Like the sealed registry snapshot gate, it checks presence and bounds only:
/// the bytes are never read, but both the roster bytes and the detached governor signature
/// must be present, because a roster that cannot be re-verified on open is not a roster.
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
    if roster.signature_hex.is_empty() {
        return Err(StoreError::RecordRefused {
            reason: "sealed continuity roster has no signature".to_owned(),
        });
    }
    if roster.signature_hex.len() > MAX_SIGNATURE_BYTES {
        return Err(StoreError::RecordRefused {
            reason: format!(
                "sealed continuity roster signature is {} bytes, above the {MAX_SIGNATURE_BYTES} \
                 byte limit",
                roster.signature_hex.len()
            ),
        });
    }
    Ok(())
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

fn check_sha256(value: &str, label: &str) -> Result<(), StoreError> {
    let Some(hex) = value.strip_prefix("sha256:") else {
        return refused(format!("{label} is not a sha256 digest"));
    };
    if hex.len() != 64
        || !hex
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return refused(format!("{label} is not a canonical sha256 digest"));
    }
    Ok(())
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
