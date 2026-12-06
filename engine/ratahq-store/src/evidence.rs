//! Contextual Passport v2 evidence persistence contract and validation.

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, future::Future};

use super::{
    CONTINUITY_SIGNATURE_HEX_LEN, MAX_CONTINUITY_ROSTER_BYTES, MAX_EVIDENCE_LIFECYCLE_REVISION,
    MAX_EVIDENCE_RECORD_BYTES, MAX_EVIDENCE_TOMBSTONE_BYTES, SnapshotRevision, StoreError,
    TenantJournalRecord, check_key, check_opaque_bytes, is_lowercase_hex, refused,
};

/// Why a stored evidence row no longer agrees with its detached witness. Every adapter judges
/// rows with [`evidence_record_witness_mismatch`] / [`evidence_transition_witness_mismatch`] and
/// reports a mismatch through [`EvidenceWitnessMismatch::into_store_error`]: corruption is
/// reported, never returned.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum EvidenceWitnessMismatch {
    /// The row does not hold exactly one payload form with its matching witness: available
    /// content with a tombstone witness, or a tombstone without one.
    PayloadForm,
    /// Available content does not re-derive `record_sha256`.
    RecordDigest {
        expected: String,
        recomputed: String,
    },
    /// Tombstone bytes do not re-derive `tombstone_sha256`.
    TombstoneDigest {
        expected: String,
        recomputed: String,
    },
    /// Transition bytes do not re-derive `transition_sha256`.
    TransitionDigest {
        expected: String,
        recomputed: String,
    },
}

impl EvidenceWitnessMismatch {
    /// The fail-closed read error for the row named `identity`.
    pub fn into_store_error(self, identity: &str) -> StoreError {
        let reason = match self {
            Self::PayloadForm => format!(
                "stored evidence record {identity} does not hold exactly one payload form with \
                 its matching witness"
            ),
            Self::RecordDigest {
                expected,
                recomputed,
            } => format!(
                "stored evidence record {identity} digest mismatch: expected {expected}, \
                 recomputed {recomputed}"
            ),
            Self::TombstoneDigest {
                expected,
                recomputed,
            } => format!(
                "stored evidence record {identity} tombstone digest mismatch: expected \
                 {expected}, recomputed {recomputed}"
            ),
            Self::TransitionDigest {
                expected,
                recomputed,
            } => format!(
                "stored evidence transition {identity} digest mismatch: expected {expected}, \
                 recomputed {recomputed}"
            ),
        };
        StoreError::Backend { reason }
    }
}

/// Judge one stored record from the digests recomputed over whatever payload it holds:
/// `content_sha256` when it holds content, `tombstone_bytes_sha256` when it holds a tombstone.
/// Callers that hold the bytes hash them once; PostgreSQL coordinate listings pass digests the
/// database recomputed without moving the bytes.
pub fn evidence_record_witness_mismatch(
    record_sha256: &str,
    content_sha256: Option<&str>,
    tombstone_bytes_sha256: Option<&str>,
    tombstone_sha256: Option<&str>,
) -> Option<EvidenceWitnessMismatch> {
    match (content_sha256, tombstone_bytes_sha256, tombstone_sha256) {
        (Some(recomputed), None, None) => {
            (recomputed != record_sha256).then(|| EvidenceWitnessMismatch::RecordDigest {
                expected: record_sha256.to_owned(),
                recomputed: recomputed.to_owned(),
            })
        }
        (None, Some(recomputed), Some(witness)) => {
            (recomputed != witness).then(|| EvidenceWitnessMismatch::TombstoneDigest {
                expected: witness.to_owned(),
                recomputed: recomputed.to_owned(),
            })
        }
        _ => Some(EvidenceWitnessMismatch::PayloadForm),
    }
}

/// [`evidence_record_witness_mismatch`] for a row whose payload bytes are in hand.
pub fn stored_evidence_record_witness_mismatch(
    stored: &StoredEvidenceRecord,
) -> Option<EvidenceWitnessMismatch> {
    let (content, tombstone) = match &stored.payload {
        EvidencePayload::Available { record_bytes } => {
            (Some(super::bytes_sha256(record_bytes)), None)
        }
        EvidencePayload::Erased { tombstone_bytes } => {
            (None, Some(super::bytes_sha256(tombstone_bytes)))
        }
    };
    evidence_record_witness_mismatch(
        &stored.record_sha256,
        content.as_deref(),
        tombstone.as_deref(),
        stored.tombstone_sha256.as_deref(),
    )
}

/// Judge one stored transition from the digest recomputed over its bytes.
pub fn evidence_transition_witness_mismatch(
    transition_sha256: &str,
    recomputed: &str,
) -> Option<EvidenceWitnessMismatch> {
    (recomputed != transition_sha256).then(|| EvidenceWitnessMismatch::TransitionDigest {
        expected: transition_sha256.to_owned(),
        recomputed: recomputed.to_owned(),
    })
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

/// Greatest number of rows one keyset-paginated evidence page may request.
pub const MAX_EVIDENCE_PAGE_ROWS: usize = 1_024;

/// Keyset cursor for [`EvidenceV2Store::evidence_records_page`], ordered in byte order.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct EvidenceRecordKey {
    pub record_kind: String,
    pub record_id: String,
}

impl StoredEvidenceRecord {
    /// The keyset coordinate of this record within its tenant partition.
    pub fn key(&self) -> EvidenceRecordKey {
        EvidenceRecordKey {
            record_kind: self.record_kind.clone(),
            record_id: self.record_id.clone(),
        }
    }
}

/// One keyset page of stored evidence records together with the tenant journal head observed
/// in the same snapshot.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EvidenceRecordPage {
    pub rows: Vec<StoredEvidenceRecord>,
    pub journal_head: u64,
}

/// One keyset page of stored evidence transitions together with the tenant journal head
/// observed in the same snapshot.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EvidenceTransitionPage {
    pub rows: Vec<StoredEvidenceTransition>,
    pub journal_head: u64,
}

/// One keyset page of stored evidence delivery bindings together with the tenant journal head
/// observed in the same snapshot.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EvidenceDeliveryPage {
    pub rows: Vec<(EvidenceDeliveryKey, String)>,
    pub journal_head: u64,
}

/// One consistent multi-table snapshot cut of a tenant's evidence state (PostgreSQL: one
/// `REPEATABLE READ READ ONLY` transaction; in-memory: one state lock).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct EvidenceSnapshotCut {
    pub journal_high_water: u64,
    pub records: Vec<StoredEvidenceRecord>,
    pub transitions: Vec<StoredEvidenceTransition>,
    pub deliveries: BTreeMap<EvidenceDeliveryKey, String>,
    pub continuity_roster: Option<StoredContinuityRoster>,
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
/// [`StoredServiceSnapshot`](crate::StoredServiceSnapshot).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StoredContinuityRoster {
    pub roster: SealedContinuityRoster,
    pub revision: SnapshotRevision,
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
    ) -> impl Future<Output = Result<EvidencePutOutcome, StoreError>> + Send;

    /// Read one stored v2 evidence record from `tenant_id`'s partition. Reads fail
    /// closed: an available payload whose digest no longer re-derives is reported as
    /// [`StoreError::Backend`], never returned.
    fn get_evidence_record(
        &self,
        tenant_id: &str,
        record_kind: &str,
        record_id: &str,
    ) -> impl Future<Output = Result<Option<StoredEvidenceRecord>, StoreError>> + Send;

    /// List every stored v2 evidence record in `tenant_id`'s partition, for complete-set
    /// rebuild cross-checks.
    fn list_evidence_records(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<Vec<StoredEvidenceRecord>, StoreError>> + Send;

    /// List the payload-free coordinates of every stored v2 evidence record in
    /// `tenant_id`'s partition, ordered by `(record_kind, record_id)`. Reads fail closed
    /// exactly like [`Self::list_evidence_records`]: every payload digest is re-derived
    /// inside the store, but no payload bytes are returned.
    fn list_evidence_record_coordinates(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<Vec<StoredEvidenceRecordCoordinate>, StoreError>> + Send;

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
    ) -> impl Future<Output = Result<EvidencePutOutcome, StoreError>> + Send;

    /// Read one stored v2 evidence lifecycle transition from `tenant_id`'s partition.
    fn get_evidence_transition(
        &self,
        tenant_id: &str,
        transition_id: &str,
    ) -> impl Future<Output = Result<Option<StoredEvidenceTransition>, StoreError>> + Send;

    /// List every stored v2 evidence lifecycle transition in `tenant_id`'s partition.
    fn list_evidence_transitions(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<Vec<StoredEvidenceTransition>, StoreError>> + Send;

    /// List the payload-free coordinates of every stored v2 evidence lifecycle transition in
    /// `tenant_id`'s partition, ordered by `transition_id`. Reads fail closed exactly like
    /// [`Self::list_evidence_transitions`], but no transition bytes are returned.
    fn list_evidence_transition_coordinates(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<Vec<StoredEvidenceTransitionCoordinate>, StoreError>> + Send;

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
    ) -> impl Future<Output = Result<(), StoreError>> + Send;

    /// The digest one delivery identity is currently bound to, if any. Delivery bindings
    /// survive erasure: they exist for invalidation safety, not for content. The key
    /// already carries `tenant_id`.
    fn get_evidence_delivery(
        &self,
        delivery: &EvidenceDeliveryKey,
    ) -> impl Future<Output = Result<Option<String>, StoreError>> + Send;

    /// Every delivery binding currently stored under one tenant, keyed by delivery
    /// identity. Delivery bindings survive erasure: they exist for invalidation safety,
    /// not for content.
    fn list_evidence_deliveries(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<BTreeMap<EvidenceDeliveryKey, String>, StoreError>> + Send;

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
    /// [`ServiceStateStore::commit_authority`](crate::ServiceStateStore::commit_authority) fences the head: `None` means "no row yet", `Some(r)`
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
    ) -> impl Future<Output = Result<SnapshotRevision, StoreError>> + Send;

    /// Read one tenant's stored canonical-continuity roster.
    fn get_continuity_roster(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<Option<StoredContinuityRoster>, StoreError>> + Send;

    /// Read journal records from `tenant_id`'s evidence stream with
    /// `tenant_sequence > after_tenant_sequence`, oldest first, at most `limit`, clamped
    /// to [`MAX_JOURNAL_PAGE`](crate::MAX_JOURNAL_PAGE). A caller that needs more than the clamp pages on from the
    /// last returned `tenant_sequence`.
    ///
    /// The stream contains exactly the events whose
    /// [`StoreEvent::tenant_id`](crate::StoreEvent::tenant_id) is `tenant_id`, in commit order. Events belonging
    /// to other tenants are never returned, so a routine commit elsewhere neither appears in
    /// nor displaces this tenant's coordinates.
    fn tenant_journal(
        &self,
        tenant_id: &str,
        after_tenant_sequence: u64,
        limit: usize,
    ) -> impl Future<Output = Result<Vec<TenantJournalRecord>, StoreError>> + Send;

    /// Greatest committed `tenant_sequence` in `tenant_id`'s evidence stream, or 0 when
    /// the tenant has no journal rows.
    ///
    /// The probe also verifies the tenant stream is gapless from 1, refusing with
    /// [`StoreError::JournalNotGapless`] on a hole — adapters answer from row counts over
    /// that one tenant's stream, never by loading every event and never by scanning other
    /// tenants' rows. The stream is append-only through every adapter, so two
    /// reads with equal high waters observed the identical tenant history: nothing can
    /// change or vanish beneath the water mark. Seal, rebuild, and authenticated-cut guards
    /// compare this; its cost grows with the tenant's stream, so hot staleness probes and
    /// read-path cache keys use the cheaper [`EvidenceV2Store::tenant_journal_head`].
    fn tenant_journal_high_water(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<u64, StoreError>> + Send;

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

    /// Verify that `tenant_id`'s journal stream is gapless above `verified_floor` (an earlier
    /// verified high water), returning the current high water without scanning rows at or below
    /// `verified_floor`. When `verified_floor == 0`, this is equivalent to
    /// [`EvidenceV2Store::tenant_journal_high_water`]. If the stream's head is below
    /// `verified_floor` or any sequence in `(verified_floor, high_water]` is missing, returns
    /// [`StoreError::JournalNotGapless`].
    fn tenant_journal_high_water_since(
        &self,
        tenant_id: &str,
        verified_floor: u64,
    ) -> impl Future<Output = Result<u64, StoreError>> + Send {
        async move {
            let high_water = self.tenant_journal_high_water(tenant_id).await?;
            if high_water < verified_floor {
                return Err(StoreError::JournalNotGapless {
                    rows: high_water,
                    high_water: verified_floor,
                });
            }
            Ok(high_water)
        }
    }

    /// One keyset page of stored evidence records in `tenant_id`'s partition after `after`, in
    /// `(record_kind, record_id)` byte order, together with the tenant journal head read in the
    /// same snapshot. `limit` must be in `1..=MAX_EVIDENCE_PAGE_ROWS`.
    fn evidence_records_page(
        &self,
        tenant_id: &str,
        after: Option<&EvidenceRecordKey>,
        limit: usize,
    ) -> impl Future<Output = Result<EvidenceRecordPage, StoreError>> + Send {
        async move {
            check_key(tenant_id, "evidence tenant id")?;
            check_evidence_page_limit(limit)?;
            if let Some(cursor) = after {
                check_evidence_record_key(cursor)?;
            }
            let journal_head = self.tenant_journal_head(tenant_id).await?;
            let rows = self
                .list_evidence_records(tenant_id)
                .await?
                .into_iter()
                .filter(|row| after.is_none_or(|cursor| row.key() > *cursor))
                .take(limit)
                .collect();
            Ok(EvidenceRecordPage { rows, journal_head })
        }
    }

    /// One keyset page of stored evidence transitions in `tenant_id`'s partition after `after`,
    /// in `transition_id` byte order, together with the tenant journal head read in the same
    /// snapshot. `limit` must be in `1..=MAX_EVIDENCE_PAGE_ROWS`.
    fn evidence_transitions_page(
        &self,
        tenant_id: &str,
        after: Option<&str>,
        limit: usize,
    ) -> impl Future<Output = Result<EvidenceTransitionPage, StoreError>> + Send {
        async move {
            check_key(tenant_id, "evidence tenant id")?;
            check_evidence_page_limit(limit)?;
            if let Some(cursor) = after {
                check_key(cursor, "evidence transition id")?;
            }
            let journal_head = self.tenant_journal_head(tenant_id).await?;
            let rows = self
                .list_evidence_transitions(tenant_id)
                .await?
                .into_iter()
                .filter(|row| after.is_none_or(|cursor| row.transition_id.as_str() > cursor))
                .take(limit)
                .collect();
            Ok(EvidenceTransitionPage { rows, journal_head })
        }
    }

    /// One keyset page of stored evidence delivery bindings in `tenant_id`'s partition after
    /// `after`, in `(key_epoch, idempotency_key)` byte order, together with the tenant journal
    /// head read in the same snapshot. `limit` must be in `1..=MAX_EVIDENCE_PAGE_ROWS`.
    fn evidence_deliveries_page(
        &self,
        tenant_id: &str,
        after: Option<&EvidenceDeliveryKey>,
        limit: usize,
    ) -> impl Future<Output = Result<EvidenceDeliveryPage, StoreError>> + Send {
        async move {
            check_key(tenant_id, "evidence tenant id")?;
            check_evidence_page_limit(limit)?;
            if let Some(cursor) = after {
                check_evidence_delivery_key(cursor)?;
                if cursor.tenant_id != tenant_id {
                    return refused("evidence delivery cursor belongs to another tenant");
                }
            }
            let journal_head = self.tenant_journal_head(tenant_id).await?;
            let rows = self
                .list_evidence_deliveries(tenant_id)
                .await?
                .into_iter()
                .filter(|(key, _)| after.is_none_or(|cursor| key > cursor))
                .take(limit)
                .collect();
            Ok(EvidenceDeliveryPage { rows, journal_head })
        }
    }

    /// Read one consistent multi-table snapshot cut of `tenant_id`'s evidence state (journal
    /// high water, records, transitions, deliveries, and continuity roster). PostgreSQL runs
    /// this inside a single `REPEATABLE READ READ ONLY` transaction using keyset pagination.
    fn evidence_snapshot_cut(
        &self,
        tenant_id: &str,
    ) -> impl Future<Output = Result<EvidenceSnapshotCut, StoreError>> + Send {
        async move {
            check_key(tenant_id, "evidence tenant id")?;
            let journal_high_water = self.tenant_journal_high_water(tenant_id).await?;
            let records = self.list_evidence_records(tenant_id).await?;
            let transitions = self.list_evidence_transitions(tenant_id).await?;
            let deliveries = self.list_evidence_deliveries(tenant_id).await?;
            let continuity_roster = self.get_continuity_roster(tenant_id).await?;
            Ok(EvidenceSnapshotCut {
                journal_high_water,
                records,
                transitions,
                deliveries,
                continuity_roster,
            })
        }
    }
}

/// Gate for keyset-paginated evidence reads: `1..=MAX_EVIDENCE_PAGE_ROWS`.
pub fn check_evidence_page_limit(limit: usize) -> Result<(), StoreError> {
    if limit == 0 || limit > MAX_EVIDENCE_PAGE_ROWS {
        return refused(format!(
            "evidence page size must be between 1 and {MAX_EVIDENCE_PAGE_ROWS}"
        ));
    }
    Ok(())
}

/// Gate for an evidence record keyset cursor.
pub fn check_evidence_record_key(key: &EvidenceRecordKey) -> Result<(), StoreError> {
    check_key(&key.record_kind, "evidence record kind")?;
    check_key(&key.record_id, "evidence record id")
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
