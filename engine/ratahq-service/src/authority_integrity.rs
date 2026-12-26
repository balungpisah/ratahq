//! Authority integrity: row MACs, the keyed additive set sum, the head tag and signature, token
//! MACs and the keyed witness index (`docs/plans/2026-11-10-authority-rows-design.md` section 4
//! as amended by section 12, F1–F7).
//!
//! The set sum `D` and every term are secret: they never leave the process (F5). Nothing here
//! serializes them, [`IntegrityState`]'s `Debug` redacts the sum, and no error variant carries a
//! sum, a term or a key. The head publishes only a PRF tag over `D`.
//!
//! The signed head (format 11) is what `service_snapshots.snapshot_bytes` holds (R8 phase 5):
//! the store's revision compare-and-set fences it, and start-up verifies it before it reads a
//! single entity row.

use std::collections::BTreeMap;

use ratahq_canonical::signing_message;
use ratahq_state::RowChange;
use ratahq_store::{
    AUTHORITY_ROW_MAC_BYTES, EntityKey, EntityRow, EntityWrite, SnapshotRevision, TokenRow,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::{
    client_auth::{ClientAuthHeadScalars, TokenRowChange},
    error::ServiceError,
    state_binding::{StateBindingSigner, StateBindingVerifyingKey},
};

/// `info` labels for the five sub-keys, `K_x = HMAC-SHA-256(authority_integrity, info_x)`
/// (F7; RFC 5869 section 3.3 for a uniform input secret).
pub(crate) const ROW_KEY_INFO: &[u8] = b"ratahq:authority-integrity:row-key:v1";
pub(crate) const TERM_KEY_INFO: &[u8] = b"ratahq:authority-integrity:term-key:v1";
pub(crate) const HEAD_KEY_INFO: &[u8] = b"ratahq:authority-integrity:head-key:v1";
pub(crate) const TOKEN_KEY_INFO: &[u8] = b"ratahq:authority-integrity:token-key:v1";
pub(crate) const WITNESS_KEY_INFO: &[u8] = b"ratahq:authority-integrity:witness-key:v1";
pub(crate) const RECEIPT_KEY_INFO: &[u8] = b"ratahq:authority:receipt-mac:v1";
pub(crate) const HISTORY_KEY_INFO: &[u8] = b"ratahq:authority:history-mac:v1";
pub(crate) const REMOVALS_KEY_INFO: &[u8] = b"ratahq:removals-list:mac:v1";

pub(crate) const ENTITY_ROW_DOMAIN: &str = "ratahq:authority:entity-row:v1";
pub(crate) const SET_TERM_DOMAIN: &str = "ratahq:authority:set-term:v1";
pub(crate) const HEAD_TAG_DOMAIN: &str = "ratahq:authority:head-tag:v1";
pub(crate) const HEAD_SIGNATURE_DOMAIN: &str = "ratahq:service:authority-head:v1";
pub(crate) const TOKEN_ROW_DOMAIN: &str = "ratahq:authority:token-row:v1";
pub(crate) const WITNESS_INDEX_DOMAIN: &str = "ratahq:authority:witness-index:v1";
pub(crate) const RECEIPT_MAC_DOMAIN: &str = "ratahq:authority:receipt-mac:v1";
pub(crate) const HISTORY_MAC_DOMAIN: &str = "ratahq:authority:history-mac:v1";

/// The head row's `format_version`.
pub(crate) const AUTHORITY_HEAD_FORMAT_VERSION: u32 = 11;
/// The format as the tag and the signature cover it.
const HEAD_FORMAT_FIELD: &[u8] = b"format:11";
/// The version of every row this service writes (JSON through the stored codecs). It goes up when
/// a stored form changes: there is no reader for another one, and the start says so.
///
/// 2: the identity rows of a return, and of a recovery that names its basis.
/// 3: never released.
/// 4: the identity rows of a closed access, of a linked or unlinked account, and of the requests
///    to remove a passkey.
/// 5: the claims, which keep that they were disputed, and the sign-ins that people removed.
pub(crate) const ENTITY_SCHEMA_VERSION: u16 = 5;
type Mac = [u8; AUTHORITY_ROW_MAC_BYTES];

/// HMAC-SHA-256 with the key's inner and outer pad blocks absorbed once.
#[derive(Clone)]
struct PrecomputedHmac {
    inner: Sha256,
    outer: Sha256,
}

impl PrecomputedHmac {
    fn new(key: &[u8]) -> Self {
        const BLOCK: usize = 64;
        let mut block = [0_u8; BLOCK];
        if key.len() > BLOCK {
            block[..32].copy_from_slice(Sha256::digest(key).as_slice());
        } else {
            block[..key.len()].copy_from_slice(key);
        }
        let mut inner = Sha256::new();
        inner.update(block.map(|byte| byte ^ 0x36));
        let mut outer = Sha256::new();
        outer.update(block.map(|byte| byte ^ 0x5c));
        Self { inner, outer }
    }

    fn tag(&self, message: &[u8]) -> Mac {
        let mut inner = self.inner.clone();
        inner.update(message);
        let mut outer = self.outer.clone();
        outer.update(inner.finalize());
        outer.finalize().into()
    }
}

pub(crate) fn tags_equal(left: &Mac, right: &Mac) -> bool {
    bool::from(left.ct_eq(right))
}

/// The sub-keys of the `authority_integrity` custody secret. Not `Clone`; `Debug` redacts.
pub(crate) struct AuthorityIntegrityKeys {
    row: PrecomputedHmac,
    term: PrecomputedHmac,
    head: PrecomputedHmac,
    token: PrecomputedHmac,
    witness: PrecomputedHmac,
    receipt: PrecomputedHmac,
    history: PrecomputedHmac,
    removals: PrecomputedHmac,
    /// Only [`Self::process_local`], a unit-test constructor, sets this: production keys always
    /// come from the configured custody secret.
    ephemeral: bool,
}

impl std::fmt::Debug for AuthorityIntegrityKeys {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AuthorityIntegrityKeys")
            .field("keys", &"<redacted>")
            .field("ephemeral", &self.ephemeral)
            .finish()
    }
}

/// The key of the removals list ([`crate::removals`]). `Debug` redacts.
#[derive(Clone)]
pub(crate) struct RemovalsKey(PrecomputedHmac);

impl RemovalsKey {
    pub(crate) fn tag(&self, message: &[u8]) -> [u8; 32] {
        self.0.tag(message)
    }
}

impl std::fmt::Debug for RemovalsKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("RemovalsKey(<redacted>)")
    }
}

impl AuthorityIntegrityKeys {
    pub(crate) fn removals_key(&self) -> RemovalsKey {
        RemovalsKey(self.removals.clone())
    }

    pub(crate) fn from_secret(secret: &[u8; 32]) -> Self {
        let derive = |info: &[u8]| PrecomputedHmac::new(&crate::custody::hmac_sha256(secret, info));
        Self {
            row: derive(ROW_KEY_INFO),
            term: derive(TERM_KEY_INFO),
            head: derive(HEAD_KEY_INFO),
            token: derive(TOKEN_KEY_INFO),
            witness: derive(WITNESS_KEY_INFO),
            receipt: derive(RECEIPT_KEY_INFO),
            history: derive(HISTORY_KEY_INFO),
            removals: derive(REMOVALS_KEY_INFO),
            ephemeral: false,
        }
    }

    /// Unit tests only: each of the five core authority-row sub-keys' HMAC over `message`, in
    /// field order (row, term, head, token, witness). Two sub-keys tag a fixed message alike
    /// exactly when they are the same key, so this compares the keys [`Self::from_secret`]
    /// derived without exposing them.
    #[cfg(test)]
    pub(crate) fn sub_key_tags_for_test(&self, message: &[u8]) -> [Mac; 5] {
        [
            self.row.tag(message),
            self.term.tag(message),
            self.head.tag(message),
            self.token.tag(message),
            self.witness.tag(message),
        ]
    }

    /// Unit tests only: HMAC tags for the `receipt` and `history` sub-keys over `message`.
    #[cfg(test)]
    pub(crate) fn receipt_and_history_key_tags_for_test(&self, message: &[u8]) -> [Mac; 2] {
        [self.receipt.tag(message), self.history.tag(message)]
    }

    /// Unit tests only: a process-local random key. Rows MACed under it can never be written
    /// ([`AuthorityAdvance::durable_writes`] refuses them). Production has no such key: the
    /// `authority_integrity` custody secret is mandatory (R8 phase 5).
    #[cfg(test)]
    pub(crate) fn process_local() -> Result<Self, ServiceError> {
        let mut secret = [0_u8; 32];
        getrandom::fill(&mut secret).map_err(|_| ServiceError::CustodyRefused {
            detail: "no randomness for the process-local authority integrity key".to_owned(),
        })?;
        let mut keys = Self::from_secret(&secret);
        keys.ephemeral = true;
        Ok(keys)
    }

    /// `M_row` (section 4, F3): the tag input of one row version.
    fn row_message(
        operator: &str,
        collection: &str,
        entity_key: &str,
        tenant: Option<&str>,
        schema_version: u16,
        written_revision: u64,
        value: &[u8],
    ) -> Option<Vec<u8>> {
        let tenant = tenant_field(tenant)?;
        Some(signing_message(
            ENTITY_ROW_DOMAIN,
            [
                operator.as_bytes(),
                collection.as_bytes(),
                entity_key.as_bytes(),
                tenant.as_slice(),
                &schema_version.to_be_bytes(),
                &written_revision.to_be_bytes(),
                &ratahq_canonical::sha256(value),
            ],
        ))
    }

    /// The row MAC stored in `row_mac`; `None` for a present-but-empty tenant (F3).
    pub(crate) fn row_mac(&self, operator: &str, row: &EntityRow) -> Option<Mac> {
        Self::row_message(
            operator,
            &row.collection,
            &row.entity_key,
            row.tenant_id.as_deref(),
            row.schema_version,
            row.written_revision.0,
            &row.value_bytes,
        )
        .map(|message| self.row.tag(&message))
    }

    fn term(&self, row_mac: &Mac) -> Mac {
        self.term
            .tag(&signing_message(SET_TERM_DOMAIN, [row_mac.as_slice()]))
    }

    /// The witness slot of one entity key: a keyed index, so an API client choosing keys (an
    /// assertion `jti`) cannot grind a collision (F2).
    pub(crate) fn witness_slot(&self, collection: &str, entity_key: &str) -> u128 {
        let tag = self.witness.tag(&signing_message(
            WITNESS_INDEX_DOMAIN,
            [collection.as_bytes(), entity_key.as_bytes()],
        ));
        let mut slot = [0_u8; 16];
        slot.copy_from_slice(&tag[..16]);
        u128::from_be_bytes(slot)
    }

    pub(crate) fn token_mac(&self, operator: &str, token: &TokenRow) -> Mac {
        self.token.tag(&signing_message(
            TOKEN_ROW_DOMAIN,
            [
                operator.as_bytes(),
                token.verifier.as_bytes(),
                token.client_id.as_bytes(),
                &token.expires_at_unix_seconds.to_be_bytes(),
                &token.issued_revision.0.to_be_bytes(),
                &ratahq_canonical::sha256(&token.value_bytes),
            ],
        ))
    }

    /// The head tag covers every field of the head (F1).
    fn head_tag(
        &self,
        operator: &str,
        revision: SnapshotRevision,
        entity_count: u64,
        sum: &SetSum,
        scalars: &ClientAuthHeadScalars,
    ) -> Mac {
        self.head.tag(&signing_message(
            HEAD_TAG_DOMAIN,
            [
                operator.as_bytes(),
                HEAD_FORMAT_FIELD,
                &revision.0.to_be_bytes(),
                &entity_count.to_be_bytes(),
                &sum.to_le_bytes(),
                &scalars.clock_high_water_unix_seconds.to_be_bytes(),
                &scalars.contribution_chain_length.to_be_bytes(),
                scalars.contribution_chain_head_sha256.as_bytes(),
            ],
        ))
    }

    /// The 32-byte HMAC over an operation receipt, bound to `operator` and every field of
    /// [`ratahq_store::OperationRecord`] (excluding `receipt_mac` itself).
    pub(crate) fn receipt_mac(
        &self,
        operator: &str,
        record: &ratahq_store::OperationRecord,
    ) -> Mac {
        self.receipt.tag(&signing_message(
            RECEIPT_MAC_DOMAIN,
            [
                operator.as_bytes(),
                record.key.client_id.as_bytes(),
                record.key.application_id.as_bytes(),
                record.key.tenant_id.as_bytes(),
                record.key.api_major.as_bytes(),
                record.key.operation_kind.as_bytes(),
                record.key.idempotency_key.as_bytes(),
                record.operation_id.as_bytes(),
                record.semantic_fingerprint_sha256.as_bytes(),
                &record.created_at_unix_seconds.to_be_bytes(),
                &ratahq_canonical::sha256(&record.result_bytes),
            ],
        ))
    }

    /// Fail-closed verification of a stored operation receipt's MAC.
    pub(crate) fn verify_receipt_mac(
        &self,
        operator: &str,
        record: &ratahq_store::OperationRecord,
    ) -> Result<(), IntegrityError> {
        let Some(stored) = record.receipt_mac else {
            return Err(IntegrityError::ReceiptMacMissing {
                operation_id: record.operation_id.clone(),
            });
        };
        let expected = self.receipt_mac(operator, record);
        if tags_equal(&stored, &expected) {
            Ok(())
        } else {
            Err(IntegrityError::ReceiptMacInvalid {
                operation_id: record.operation_id.clone(),
            })
        }
    }

    /// The 32-byte HMAC over a business-history event, bound to `operator`, `event_id`,
    /// `service_revision`, and the canonical encoding of the event (excluding the store-assigned
    /// `event_position` and `history_mac` itself).
    pub(crate) fn history_mac(
        &self,
        operator: &str,
        event: &ratahq_store::BusinessHistoryEvent,
    ) -> Result<Mac, IntegrityError> {
        let mut normalized = event.clone();
        normalized.event_position = 0;
        normalized.history_mac = None;
        let encoded = serde_json::to_vec(&normalized).map_err(|error| {
            IntegrityError::HistoryMacMalformed {
                event_id: event.event_id.clone(),
                detail: error.to_string(),
            }
        })?;
        Ok(self.history.tag(&signing_message(
            HISTORY_MAC_DOMAIN,
            [
                operator.as_bytes(),
                event.event_id.as_bytes(),
                &event.service_revision.to_be_bytes(),
                &ratahq_canonical::sha256(&encoded),
            ],
        )))
    }

    /// Fail-closed verification of a stored business-history event's MAC.
    pub(crate) fn verify_history_mac(
        &self,
        operator: &str,
        event: &ratahq_store::BusinessHistoryEvent,
    ) -> Result<(), IntegrityError> {
        let Some(stored) = event.history_mac else {
            return Err(IntegrityError::HistoryMacMissing {
                event_id: event.event_id.clone(),
            });
        };
        let expected = self.history_mac(operator, event)?;
        if tags_equal(&stored, &expected) {
            Ok(())
        } else {
            Err(IntegrityError::HistoryMacInvalid {
                event_id: event.event_id.clone(),
            })
        }
    }
}

/// Tenant absent is the byte `0x00`; present is `0x01` then the UTF-8 bytes; present but empty
/// is refused (F3).
fn tenant_field(tenant: Option<&str>) -> Option<Vec<u8>> {
    match tenant {
        None => Some(vec![0x00]),
        Some("") => None,
        Some(tenant) => {
            let mut field = Vec::with_capacity(1 + tenant.len());
            field.push(0x01);
            field.extend_from_slice(tenant.as_bytes());
            Some(field)
        }
    }
}

/// `D`: a 256-bit integer mod 2^256 in four little-endian `u64` limbs. Terms are read as
/// little-endian 256-bit integers.
#[derive(Clone, Copy, Default)]
struct SetSum([u64; 4]);

impl SetSum {
    fn limbs(term: &Mac) -> [u64; 4] {
        let mut limbs = [0_u64; 4];
        for (index, limb) in limbs.iter_mut().enumerate() {
            let mut bytes = [0_u8; 8];
            bytes.copy_from_slice(&term[8 * index..8 * index + 8]);
            *limb = u64::from_le_bytes(bytes);
        }
        limbs
    }

    fn add(&mut self, term: &Mac) {
        let mut carry = false;
        for (limb, addend) in self.0.iter_mut().zip(Self::limbs(term)) {
            let (partial, first) = limb.overflowing_add(addend);
            let (total, second) = partial.overflowing_add(u64::from(carry));
            *limb = total;
            carry = first || second;
        }
    }

    fn sub(&mut self, term: &Mac) {
        let mut borrow = false;
        for (limb, subtrahend) in self.0.iter_mut().zip(Self::limbs(term)) {
            let (partial, first) = limb.overflowing_sub(subtrahend);
            let (total, second) = partial.overflowing_sub(u64::from(borrow));
            *limb = total;
            borrow = first || second;
        }
    }

    fn to_le_bytes(self) -> [u8; 32] {
        let mut bytes = [0_u8; 32];
        for (index, limb) in self.0.iter().enumerate() {
            bytes[8 * index..8 * index + 8].copy_from_slice(&limb.to_le_bytes());
        }
        bytes
    }
}

/// The running set sum and entity count. Not `Serialize`; `Debug` redacts the sum (F5).
#[derive(Clone, Default)]
pub(crate) struct IntegrityState {
    sum: SetSum,
    entity_count: u64,
}

impl std::fmt::Debug for IntegrityState {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("IntegrityState")
            .field("sum", &"<redacted>")
            .field("entity_count", &self.entity_count)
            .finish()
    }
}

impl PartialEq for IntegrityState {
    fn eq(&self, other: &Self) -> bool {
        self.entity_count == other.entity_count
            && tags_equal(&self.sum.to_le_bytes(), &other.sum.to_le_bytes())
    }
}

impl Eq for IntegrityState {}

/// Keyed witness slot to the row MAC of the row version held there (F2). Writer-only.
#[derive(Clone, Default, Eq, PartialEq)]
pub(crate) struct WitnessIndex {
    slots: BTreeMap<u128, Mac>,
}

impl std::fmt::Debug for WitnessIndex {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WitnessIndex")
            .field("slots", &self.slots.len())
            .finish()
    }
}

impl WitnessIndex {
    fn insert_unique(
        &mut self,
        slot: u128,
        mac: Mac,
        collection: &str,
        key: &str,
    ) -> Result<(), IntegrityError> {
        match self.slots.entry(slot) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(mac);
                Ok(())
            }
            std::collections::btree_map::Entry::Occupied(_) => {
                Err(IntegrityError::WitnessCollision {
                    collection: collection.to_owned(),
                    key: key.to_owned(),
                })
            }
        }
    }

    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    pub(crate) fn len(&self) -> usize {
        self.slots.len()
    }

    pub(crate) fn apply(&mut self, updates: WitnessUpdates) {
        for (slot, mac) in updates.0 {
            match mac {
                Some(mac) => self.slots.insert(slot, mac),
                None => self.slots.remove(&slot),
            };
        }
    }
}

/// The witness changes of one staged commit, applied only when it installs. `Debug` shows the
/// count only: slots and MACs never reach a log.
#[derive(Default)]
pub(crate) struct WitnessUpdates(Vec<(u128, Option<Mac>)>);

impl std::fmt::Debug for WitnessUpdates {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("WitnessUpdates")
            .field("updates", &self.0.len())
            .finish()
    }
}

/// One owned entity write; [`Self::as_store_write`] is the store contract's shape.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum StagedEntityWrite {
    Insert(EntityRow),
    Replace {
        row: EntityRow,
        expected_row_mac: Mac,
    },
    Delete {
        key: EntityKey,
        expected_row_mac: Mac,
    },
}

impl StagedEntityWrite {
    pub(crate) fn as_store_write(&self) -> EntityWrite<'_> {
        match self {
            Self::Insert(row) => EntityWrite::Insert(row),
            Self::Replace {
                row,
                expected_row_mac,
            } => EntityWrite::Replace {
                row,
                expected_row_mac: *expected_row_mac,
            },
            Self::Delete {
                key,
                expected_row_mac,
            } => EntityWrite::Delete {
                key,
                expected_row_mac: *expected_row_mac,
            },
        }
    }
}

/// Whether the pre-command component held a captured row's key (F2 exactness).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BasePresence {
    Present,
    Absent,
    #[cfg(test)]
    Unknown,
}

/// One captured row change and what its base held.
#[derive(Clone)]
pub(crate) struct CapturedRow {
    pub(crate) change: RowChange,
    pub(crate) base: BasePresence,
}

#[cfg(test)]
impl From<RowChange> for CapturedRow {
    fn from(change: RowChange) -> Self {
        Self {
            change,
            base: BasePresence::Unknown,
        }
    }
}

impl std::fmt::Debug for CapturedRow {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CapturedRow")
            .field("collection", &self.change.collection)
            .field("upsert", &self.change.value.is_some())
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

/// One commit's change set, as the component `take_changes` functions emit it. `Debug` shows
/// counts only: row values are plaintext authority.
#[derive(Clone, Default)]
pub(crate) struct AuthorityChanges {
    pub(crate) rows: Vec<CapturedRow>,
    pub(crate) tokens: Vec<TokenRowChange>,
}

impl AuthorityChanges {
    /// A change set whose base presence is unknown for every row.
    #[cfg(test)]
    pub(crate) fn unknown_base(rows: Vec<RowChange>) -> Self {
        Self {
            rows: rows.into_iter().map(CapturedRow::from).collect(),
            tokens: Vec::new(),
        }
    }

    /// The memberships whose rows this writes.
    pub(crate) fn written_memberships(&self) -> Vec<ratahq_identity::MembershipId> {
        self.rows
            .iter()
            .map(|row| &row.change)
            .filter(|change| change.collection == ratahq_identity::MEMBERSHIP_COLLECTION)
            .filter(|change| change.value.is_some())
            .filter_map(|change| ratahq_identity::MembershipId::new(change.key.as_str()).ok())
            .collect()
    }
}

impl std::fmt::Debug for AuthorityChanges {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AuthorityChanges")
            .field("rows", &self.rows.len())
            .field("tokens", &self.tokens.len())
            .finish()
    }
}

/// Everything one staged commit writes, and the integrity state it leaves.
pub(crate) struct AuthorityAdvance {
    pub(crate) head: AuthorityHead,
    pub(crate) head_bytes: Vec<u8>,
    pub(crate) entity_writes: Vec<StagedEntityWrite>,
    pub(crate) token_rows: Vec<TokenRow>,
    /// Verifiers of pruned (expired) tokens.
    pub(crate) token_deletes: Vec<String>,
    pub(crate) integrity_after: IntegrityState,
    pub(crate) witness_updates: WitnessUpdates,
    /// The advance was keyed with process-local keys: its rows can never be written.
    ephemeral: bool,
}

impl std::fmt::Debug for AuthorityAdvance {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AuthorityAdvance")
            .field("entity_writes", &self.entity_writes.len())
            .field("token_inserts", &self.token_rows.len())
            .field("token_deletes", &self.token_deletes.len())
            .field("ephemeral", &self.ephemeral)
            .finish()
    }
}

/// Every row one durable commit writes: the set's entity writes, token inserts and deletes.
/// Built only by [`AuthorityAdvance::durable_writes`], which refuses an advance keyed with
/// process-local keys (a unit-test construct), so a durable commit cannot carry rows nothing can
/// verify after a restart. The head itself travels as the commit's `snapshot_bytes`.
pub(crate) struct DurableWrites {
    entity_writes: Vec<StagedEntityWrite>,
    token_rows: Vec<TokenRow>,
    token_deletes: Vec<String>,
}

impl std::fmt::Debug for DurableWrites {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("DurableWrites")
            .field("entity_writes", &self.entity_writes.len())
            .field("token_rows", &self.token_rows.len())
            .field("token_deletes", &self.token_deletes.len())
            .finish_non_exhaustive()
    }
}

impl DurableWrites {
    pub(crate) fn entity_writes(&self) -> Vec<EntityWrite<'_>> {
        self.entity_writes
            .iter()
            .map(StagedEntityWrite::as_store_write)
            .collect()
    }

    pub(crate) fn token_rows(&self) -> &[TokenRow] {
        &self.token_rows
    }

    pub(crate) fn token_deletes(&self) -> &[String] {
        &self.token_deletes
    }
}

impl AuthorityAdvance {
    /// The rows of this advance as one durable commit. Refuses process-local keys.
    pub(crate) fn durable_writes(
        &self,
        keys: &AuthorityIntegrityKeys,
    ) -> Result<DurableWrites, IntegrityError> {
        if self.ephemeral || keys.ephemeral {
            return Err(IntegrityError::EphemeralKey);
        }
        Ok(DurableWrites {
            entity_writes: self.entity_writes.clone(),
            token_rows: self.token_rows.clone(),
            token_deletes: self.token_deletes.clone(),
        })
    }
}

/// A refusal of the integrity construction, naming the check that failed. No variant carries a
/// sum, a term or a key.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub(crate) enum IntegrityError {
    #[error("authority row {collection}/{key} carries a present but empty tenant")]
    EmptyTenant { collection: String, key: String },
    #[error("one authority change set writes {collection}/{key} twice")]
    DuplicateChange { collection: String, key: String },
    #[error("authority row {collection}/{key} is deleted but no row version is witnessed")]
    DeleteWithoutWitness { collection: String, key: String },
    #[error(
        "authority row {collection}/{key}: whether the pre-command state held the key \
         ({base_held}) disagrees with the witness index"
    )]
    WitnessDisagreesWithBase {
        collection: String,
        key: String,
        base_held: bool,
    },
    #[error("the authority entity count is exhausted")]
    EntityCountExhausted,
    #[error("authority rows keyed with a process-local key are never written")]
    EphemeralKey,
    #[error("the authority head does not decode: {detail}")]
    HeadMalformed { detail: String },
    #[error(
        "authority head format {found} is unsupported; expected {AUTHORITY_HEAD_FORMAT_VERSION}"
    )]
    HeadFormatUnsupported { found: u32 },
    #[error("the authority head names another operator")]
    HeadOperatorMismatch,
    #[error("the authority head signature does not verify")]
    HeadSignatureInvalid,
    #[error("the authority head is at revision {head} but the store is at revision {store}")]
    StaleHead { head: u64, store: u64 },
    #[error("authority row {collection}/{key} is malformed: {detail}")]
    RowShapeInvalid {
        collection: String,
        key: String,
        detail: String,
    },
    #[error(
        "authority row {collection}/{key} has schema version {version}, and this release reads \
         only version {ENTITY_SCHEMA_VERSION}: use the release that wrote this database, or make \
         the database and the removals list anew together"
    )]
    UnsupportedSchemaVersion {
        collection: String,
        key: String,
        version: u16,
    },
    #[error("authority row collection {collection} is unknown")]
    UnknownCollection { collection: String },
    #[error("more authority rows are stored than the head's {expected}")]
    RowCountExceedsHead { expected: u64 },
    #[error("authority row {collection}/{key} fails its MAC")]
    RowMacInvalid { collection: String, key: String },
    #[error(
        "authority row {collection}/{key} was written at revision {written}, after the head's \
         {revision}"
    )]
    RowWrittenAfterHead {
        collection: String,
        key: String,
        written: u64,
        revision: u64,
    },
    #[error("authority row {collection}/{key} is presented twice")]
    DuplicateRow { collection: String, key: String },
    #[error("authority row {collection}/{key} is out of key order")]
    RowsOutOfOrder { collection: String, key: String },
    #[error("authority row {collection}/{key} collides with another row's witness slot")]
    WitnessCollision { collection: String, key: String },
    #[error("authority row {collection}/{key} is refused by its loader: {detail}")]
    RowRefusedByLoader {
        collection: String,
        key: String,
        detail: String,
    },
    #[error("the head counts {expected} authority rows but {found} are stored")]
    SetCountMismatch { expected: u64, found: u64 },
    #[error("the stored authority rows are not the set the head was sealed over")]
    SetDigestMismatch,
    #[error("a token row of client {client_id} is malformed: {detail}")]
    TokenShapeInvalid { client_id: String, detail: String },
    #[error("a token row of client {client_id} fails its MAC")]
    TokenMacInvalid { client_id: String },
    #[error(
        "a token row of client {client_id} was issued at revision {issued}, after the head's \
         {revision}"
    )]
    TokenIssuedAfterHead {
        client_id: String,
        issued: u64,
        revision: u64,
    },
    #[error("a token row of client {client_id} holds a value its columns do not describe")]
    TokenValueDisagrees { client_id: String },
    #[error("a token row of client {client_id} is presented twice or out of verifier order")]
    TokensOutOfOrder { client_id: String },
    #[error("a token row of client {client_id} is refused by its loader: {detail}")]
    TokenRefusedByLoader { client_id: String, detail: String },
    #[error("operation receipt {operation_id} is missing its integrity MAC")]
    ReceiptMacMissing { operation_id: String },
    #[error("operation receipt {operation_id} fails its integrity MAC")]
    ReceiptMacInvalid { operation_id: String },
    #[error("business history event {event_id} could not be encoded for MAC: {detail}")]
    HistoryMacMalformed { event_id: String, detail: String },
    #[error("business history event {event_id} is missing its integrity MAC")]
    HistoryMacMissing { event_id: String },
    #[error("business history event {event_id} fails its integrity MAC")]
    HistoryMacInvalid { event_id: String },
}

impl From<IntegrityError> for ServiceError {
    fn from(error: IntegrityError) -> Self {
        ServiceError::PersistenceFailed {
            detail: format!("authority integrity refused: {error}"),
        }
    }
}

/// The signed head (format 11): what `service_snapshots.snapshot_bytes` will hold.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AuthorityHead {
    pub(crate) operator: String,
    pub(crate) revision: SnapshotRevision,
    pub(crate) entity_count: u64,
    head_tag: Mac,
    pub(crate) scalars: ClientAuthHeadScalars,
    signature_hex: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct AuthorityHeadWire {
    format_version: u32,
    operator: String,
    revision: u64,
    entity_count: u64,
    head_tag_hex: String,
    clock_high_water_unix_seconds: u64,
    contribution_chain_length: u64,
    contribution_chain_head_sha256: String,
    signature_hex: String,
}

fn signature_message(
    operator: &str,
    revision: SnapshotRevision,
    entity_count: u64,
    head_tag: &Mac,
    scalars: &ClientAuthHeadScalars,
) -> Vec<u8> {
    signing_message(
        HEAD_SIGNATURE_DOMAIN,
        [
            operator.as_bytes(),
            HEAD_FORMAT_FIELD,
            &revision.0.to_be_bytes(),
            &entity_count.to_be_bytes(),
            head_tag.as_slice(),
            &scalars.clock_high_water_unix_seconds.to_be_bytes(),
            &scalars.contribution_chain_length.to_be_bytes(),
            scalars.contribution_chain_head_sha256.as_bytes(),
        ],
    )
}

impl AuthorityHead {
    fn seal(
        keys: &AuthorityIntegrityKeys,
        signer: &StateBindingSigner,
        operator: &str,
        revision: SnapshotRevision,
        state: &IntegrityState,
        scalars: &ClientAuthHeadScalars,
    ) -> Self {
        let head_tag = keys.head_tag(operator, revision, state.entity_count, &state.sum, scalars);
        let signature_hex = signer.sign_message(&signature_message(
            operator,
            revision,
            state.entity_count,
            &head_tag,
            scalars,
        ));
        Self {
            operator: operator.to_owned(),
            revision,
            entity_count: state.entity_count,
            head_tag,
            scalars: scalars.clone(),
            signature_hex,
        }
    }

    /// Canonical JSON: the wire struct's fixed field order, no whitespace.
    pub(crate) fn to_bytes(&self) -> Result<Vec<u8>, IntegrityError> {
        serde_json::to_vec(&AuthorityHeadWire {
            format_version: AUTHORITY_HEAD_FORMAT_VERSION,
            operator: self.operator.clone(),
            revision: self.revision.0,
            entity_count: self.entity_count,
            head_tag_hex: ratahq_canonical::encode_hex(&self.head_tag),
            clock_high_water_unix_seconds: self.scalars.clock_high_water_unix_seconds,
            contribution_chain_length: self.scalars.contribution_chain_length,
            contribution_chain_head_sha256: self.scalars.contribution_chain_head_sha256.clone(),
            signature_hex: self.signature_hex.clone(),
        })
        .map_err(|error| IntegrityError::HeadMalformed {
            detail: error.to_string(),
        })
    }

    /// Strict decode: the format first, then every field exactly once and no other (adopted
    /// recommendation 5). Authenticity is [`Self::verify`].
    pub(crate) fn parse(bytes: &[u8]) -> Result<Self, IntegrityError> {
        #[derive(Deserialize)]
        struct Format {
            format_version: u32,
        }
        let malformed = |error: serde_json::Error| IntegrityError::HeadMalformed {
            detail: error.to_string(),
        };
        let format: Format = serde_json::from_slice(bytes).map_err(malformed)?;
        match format.format_version {
            AUTHORITY_HEAD_FORMAT_VERSION => {}
            found => return Err(IntegrityError::HeadFormatUnsupported { found }),
        }
        let wire: AuthorityHeadWire = serde_json::from_slice(bytes).map_err(malformed)?;
        let head_tag =
            ratahq_canonical::decode_hex_fixed::<32>(&wire.head_tag_hex).map_err(|error| {
                IntegrityError::HeadMalformed {
                    detail: format!("head_tag_hex: {error}"),
                }
            })?;
        Ok(Self {
            operator: wire.operator,
            revision: SnapshotRevision(wire.revision),
            entity_count: wire.entity_count,
            head_tag,
            scalars: ClientAuthHeadScalars {
                clock_high_water_unix_seconds: wire.clock_high_water_unix_seconds,
                contribution_chain_length: wire.contribution_chain_length,
                contribution_chain_head_sha256: wire.contribution_chain_head_sha256,
            },
            signature_hex: wire.signature_hex,
        })
    }

    /// Test-only: sign this head's fields again, as a holder of the attribution key could.
    #[cfg(test)]
    pub(crate) fn resign_for_test(&mut self, signer: &StateBindingSigner) {
        self.signature_hex = signer.sign_message(&signature_message(
            &self.operator,
            self.revision,
            self.entity_count,
            &self.head_tag,
            &self.scalars,
        ));
    }

    /// Operator, attribution signature and freshness (design section 5 step 2).
    fn verify(
        &self,
        verifying_key: &StateBindingVerifyingKey,
        operator: &str,
        stored_revision: SnapshotRevision,
    ) -> Result<(), IntegrityError> {
        if self.operator != operator {
            return Err(IntegrityError::HeadOperatorMismatch);
        }
        verifying_key
            .verify_message(
                &signature_message(
                    &self.operator,
                    self.revision,
                    self.entity_count,
                    &self.head_tag,
                    &self.scalars,
                ),
                &self.signature_hex,
            )
            .map_err(|_| IntegrityError::HeadSignatureInvalid)?;
        if self.revision != stored_revision {
            return Err(IntegrityError::StaleHead {
                head: self.revision.0,
                store: stored_revision.0,
            });
        }
        Ok(())
    }
}

/// What one commit is staged against: its operator, revision and post-command head scalars.
pub(crate) struct AdvanceContext<'a> {
    pub(crate) keys: &'a AuthorityIntegrityKeys,
    pub(crate) signer: &'a StateBindingSigner,
    pub(crate) operator: &'a str,
    pub(crate) revision: SnapshotRevision,
    pub(crate) scalars: &'a ClientAuthHeadScalars,
}

impl IntegrityState {
    /// Stage one commit: classify each change against the witness, MAC each written row
    /// version, move the sum by the old and new terms, and seal the head. Nothing in `self`
    /// or `witness` changes; the result installs only after durable acknowledgement.
    ///
    /// An upsert is an `Insert` into an empty slot and a `Replace` of a present one; a delete
    /// needs a present slot (F2). Where change capture reports whether the base held the key,
    /// that must agree with the slot, or the whole change set is refused before staging.
    /// Replace and delete subtract the term of the MAC the witness holds, never one recomputed
    /// from the old value.
    pub(crate) fn advance(
        &self,
        witness: &WitnessIndex,
        context: &AdvanceContext<'_>,
        changes: &AuthorityChanges,
    ) -> Result<AuthorityAdvance, IntegrityError> {
        let keys = context.keys;
        let mut state = self.clone();
        let mut staged: BTreeMap<u128, Option<Mac>> = BTreeMap::new();
        let mut written: std::collections::BTreeSet<(&str, &str)> =
            std::collections::BTreeSet::new();
        let mut entity_writes = Vec::with_capacity(changes.rows.len());
        for captured in &changes.rows {
            let change = &captured.change;
            if !written.insert((change.collection, change.key.as_str())) {
                return Err(IntegrityError::DuplicateChange {
                    collection: change.collection.to_owned(),
                    key: change.key.clone(),
                });
            }
            let slot = keys.witness_slot(change.collection, &change.key);
            let held = match staged.get(&slot) {
                Some(held) => *held,
                None => witness.slots.get(&slot).copied(),
            };
            let base_held = match captured.base {
                BasePresence::Present => Some(true),
                BasePresence::Absent => Some(false),
                #[cfg(test)]
                BasePresence::Unknown => None,
            };
            if base_held.is_some_and(|base_held| base_held != held.is_some()) {
                return Err(IntegrityError::WitnessDisagreesWithBase {
                    collection: change.collection.to_owned(),
                    key: change.key.clone(),
                    base_held: base_held.unwrap_or_default(),
                });
            }
            match &change.value {
                Some(value) => {
                    let row = EntityRow {
                        collection: change.collection.to_owned(),
                        entity_key: change.key.clone(),
                        tenant_id: change.tenant.clone(),
                        schema_version: ENTITY_SCHEMA_VERSION,
                        written_revision: context.revision,
                        value_bytes: value.clone(),
                        row_mac: [0; AUTHORITY_ROW_MAC_BYTES],
                    };
                    let mac = keys.row_mac(context.operator, &row).ok_or_else(|| {
                        IntegrityError::EmptyTenant {
                            collection: row.collection.clone(),
                            key: row.entity_key.clone(),
                        }
                    })?;
                    let row = EntityRow {
                        row_mac: mac,
                        ..row
                    };
                    match held {
                        None => {
                            state.entity_count = state
                                .entity_count
                                .checked_add(1)
                                .ok_or(IntegrityError::EntityCountExhausted)?;
                            entity_writes.push(StagedEntityWrite::Insert(row));
                        }
                        Some(old) => {
                            state.sum.sub(&keys.term(&old));
                            entity_writes.push(StagedEntityWrite::Replace {
                                row,
                                expected_row_mac: old,
                            });
                        }
                    }
                    state.sum.add(&keys.term(&mac));
                    staged.insert(slot, Some(mac));
                }
                None => {
                    let Some(old) = held else {
                        return Err(IntegrityError::DeleteWithoutWitness {
                            collection: change.collection.to_owned(),
                            key: change.key.clone(),
                        });
                    };
                    state.sum.sub(&keys.term(&old));
                    state.entity_count = state
                        .entity_count
                        .checked_sub(1)
                        .ok_or(IntegrityError::EntityCountExhausted)?;
                    entity_writes.push(StagedEntityWrite::Delete {
                        key: EntityKey {
                            collection: change.collection.to_owned(),
                            entity_key: change.key.clone(),
                        },
                        expected_row_mac: old,
                    });
                    staged.insert(slot, None);
                }
            }
        }
        let mut token_rows = Vec::new();
        let mut token_deletes = Vec::new();
        for token in &changes.tokens {
            match &token.value {
                Some(value) => {
                    let mut row = TokenRow {
                        verifier: token.verifier.clone(),
                        client_id: token.client_id.clone(),
                        expires_at_unix_seconds: token.expires_at_unix_seconds,
                        issued_revision: context.revision,
                        value_bytes: value.clone(),
                        row_mac: [0; AUTHORITY_ROW_MAC_BYTES],
                    };
                    row.row_mac = keys.token_mac(context.operator, &row);
                    token_rows.push(row);
                }
                None => token_deletes.push(token.verifier.clone()),
            }
        }
        let head = AuthorityHead::seal(
            keys,
            context.signer,
            context.operator,
            context.revision,
            &state,
            context.scalars,
        );
        let head_bytes = head.to_bytes()?;
        Ok(AuthorityAdvance {
            head,
            head_bytes,
            entity_writes,
            token_rows,
            token_deletes,
            integrity_after: state,
            witness_updates: WitnessUpdates(staged.into_iter().collect()),
            ephemeral: keys.ephemeral,
        })
    }

    /// The sum and count of `rows`, every MAC recomputed from the row's fields.
    #[cfg(any(test, feature = "authority-shadow-oracle"))]
    pub(crate) fn recompute<'a>(
        keys: &AuthorityIntegrityKeys,
        operator: &str,
        rows: impl IntoIterator<Item = &'a EntityRow>,
    ) -> Result<Self, IntegrityError> {
        let mut state = Self::default();
        for row in rows {
            let mac = keys
                .row_mac(operator, row)
                .ok_or_else(|| IntegrityError::EmptyTenant {
                    collection: row.collection.clone(),
                    key: row.entity_key.clone(),
                })?;
            state.sum.add(&keys.term(&mac));
            state.entity_count = state
                .entity_count
                .checked_add(1)
                .ok_or(IntegrityError::EntityCountExhausted)?;
        }
        Ok(state)
    }
}

/// The verified result of a load: the head, the integrity state and the witness index.
#[derive(Debug)]
pub(crate) struct VerifiedAuthority {
    pub(crate) head: AuthorityHead,
    pub(crate) integrity: IntegrityState,
    pub(crate) witness: WitnessIndex,
}

/// The configuration a load verifies against.
pub(crate) struct LoadContext<'a> {
    pub(crate) keys: &'a AuthorityIntegrityKeys,
    pub(crate) verifying_key: &'a StateBindingVerifyingKey,
    pub(crate) operator: &'a str,
    /// The head row's revision column, read with the rows.
    pub(crate) stored_revision: SnapshotRevision,
}

/// The token fields the columns duplicate.
#[derive(Deserialize)]
struct TokenColumns {
    client_id: String,
    expires_at: u64,
}

/// Design section 5, step 2: the head parses strictly, names this operator, carries a valid
/// attribution signature and is at the store's revision.
pub(crate) fn verify_head(
    context: &LoadContext<'_>,
    head_bytes: &[u8],
) -> Result<AuthorityHead, IntegrityError> {
    let head = AuthorityHead::parse(head_bytes)?;
    head.verify(
        context.verifying_key,
        context.operator,
        context.stored_revision,
    )?;
    Ok(head)
}

/// The start-up checks of design section 5, steps 2–5, as amended by section 12, over the set's
/// rows (the head row is not among them).
///
/// Rows and tokens are consumed one at a time, owned, in the store's page order (byte order of
/// `(collection, entity_key)`, then of verifier); a repeat is a duplicate and a step back is
/// refused. At most `n + 1` rows are ever pulled from `rows`: the one past the head's count
/// refuses before another is asked for (adopted recommendation 2). `accept_row` and
/// `accept_token` hand each verified row to its component loader; the caller runs the loaders'
/// `finish` only after this returns `Ok`, that is after the count and the head tag verified.
#[cfg(any(test, feature = "authority-shadow-oracle"))]
pub(crate) fn verify_load(
    context: &LoadContext<'_>,
    head_bytes: &[u8],
    rows: impl IntoIterator<Item = EntityRow>,
    tokens: impl IntoIterator<Item = TokenRow>,
    accept_row: impl FnMut(EntityRow) -> Result<(), IntegrityError>,
    mut accept_token: impl FnMut(TokenRow) -> Result<(), IntegrityError>,
) -> Result<VerifiedAuthority, IntegrityError> {
    let verified = verify_entities(context, head_bytes, rows, accept_row)?;
    let mut checker = TokenChecker::new(&verified.head);
    for token in tokens {
        checker.check(context, &token)?;
        accept_token(token)?;
    }
    Ok(verified)
}

/// The entity half of [`verify_load`]: the head verifies, every row verifies and goes to
/// `accept_row`, at most `n + 1` rows are pulled, and the set's count and head tag verify. Only
/// a result of this may admit token rows: it is what makes the registered clients and the
/// retention policy the token read is bounded by authenticated.
pub(crate) fn verify_entities(
    context: &LoadContext<'_>,
    head_bytes: &[u8],
    rows: impl IntoIterator<Item = EntityRow>,
    mut accept_row: impl FnMut(EntityRow) -> Result<(), IntegrityError>,
) -> Result<VerifiedAuthority, IntegrityError> {
    let keys = context.keys;
    let head = verify_head(context, head_bytes)?;
    let revision = head.revision;

    let mut integrity = IntegrityState::default();
    let mut witness = WitnessIndex::default();
    let mut previous: Option<EntityKey> = None;
    for row in rows {
        let found = integrity.entity_count + 1;
        if found > head.entity_count {
            return Err(IntegrityError::RowCountExceedsHead {
                expected: head.entity_count,
            });
        }
        let named = || (row.collection.clone(), row.entity_key.clone());
        ratahq_store::check_entity_row(&row).map_err(|error| {
            let (collection, key) = named();
            IntegrityError::RowShapeInvalid {
                collection,
                key,
                detail: error.to_string(),
            }
        })?;
        if row.schema_version != ENTITY_SCHEMA_VERSION {
            let (collection, key) = named();
            return Err(IntegrityError::UnsupportedSchemaVersion {
                collection,
                key,
                version: row.schema_version,
            });
        }
        let mac = keys.row_mac(context.operator, &row).ok_or_else(|| {
            let (collection, key) = named();
            IntegrityError::EmptyTenant { collection, key }
        })?;
        if !tags_equal(&mac, &row.row_mac) {
            let (collection, key) = named();
            return Err(IntegrityError::RowMacInvalid { collection, key });
        }
        if row.written_revision > revision {
            let (collection, key) = named();
            return Err(IntegrityError::RowWrittenAfterHead {
                collection,
                key,
                written: row.written_revision.0,
                revision: revision.0,
            });
        }
        if let Some(previous) = &previous {
            let order = (previous.collection.as_str(), previous.entity_key.as_str())
                .cmp(&(row.collection.as_str(), row.entity_key.as_str()));
            match order {
                std::cmp::Ordering::Less => {}
                std::cmp::Ordering::Equal => {
                    let (collection, key) = named();
                    return Err(IntegrityError::DuplicateRow { collection, key });
                }
                std::cmp::Ordering::Greater => {
                    let (collection, key) = named();
                    return Err(IntegrityError::RowsOutOfOrder { collection, key });
                }
            }
        }
        previous = Some(row.key());
        let slot = keys.witness_slot(&row.collection, &row.entity_key);
        witness.insert_unique(slot, mac, &row.collection, &row.entity_key)?;
        accept_row(row)?;
        integrity.sum.add(&keys.term(&mac));
        integrity.entity_count = found;
    }
    if integrity.entity_count != head.entity_count {
        return Err(IntegrityError::SetCountMismatch {
            expected: head.entity_count,
            found: integrity.entity_count,
        });
    }
    let expected_tag = keys.head_tag(
        context.operator,
        revision,
        integrity.entity_count,
        &integrity.sum,
        &head.scalars,
    );
    if !tags_equal(&expected_tag, &head.head_tag) {
        return Err(IntegrityError::SetDigestMismatch);
    }

    Ok(VerifiedAuthority {
        head,
        integrity,
        witness,
    })
}

/// The token half of [`verify_load`], one row at a time in verifier order, against a head
/// [`verify_entities`] verified: shape, MAC, `issued_revision <= revision`, strictly ascending
/// verifiers, and a value that agrees with the columns.
pub(crate) struct TokenChecker {
    revision: SnapshotRevision,
    previous_verifier: Option<String>,
}

impl TokenChecker {
    pub(crate) fn new(head: &AuthorityHead) -> Self {
        Self {
            revision: head.revision,
            previous_verifier: None,
        }
    }

    pub(crate) fn check(
        &mut self,
        context: &LoadContext<'_>,
        token: &TokenRow,
    ) -> Result<(), IntegrityError> {
        let keys = context.keys;
        let revision = self.revision;
        let client_id = || token.client_id.clone();
        ratahq_store::check_token_row(token).map_err(|error| {
            IntegrityError::TokenShapeInvalid {
                client_id: client_id(),
                detail: error.to_string(),
            }
        })?;
        if !tags_equal(&keys.token_mac(context.operator, token), &token.row_mac) {
            return Err(IntegrityError::TokenMacInvalid {
                client_id: client_id(),
            });
        }
        if token.issued_revision > revision {
            return Err(IntegrityError::TokenIssuedAfterHead {
                client_id: client_id(),
                issued: token.issued_revision.0,
                revision: revision.0,
            });
        }
        if self
            .previous_verifier
            .as_deref()
            .is_some_and(|previous| previous >= token.verifier.as_str())
        {
            return Err(IntegrityError::TokensOutOfOrder {
                client_id: client_id(),
            });
        }
        self.previous_verifier = Some(token.verifier.clone());
        let agrees =
            serde_json::from_slice::<TokenColumns>(&token.value_bytes).is_ok_and(|columns| {
                columns.client_id == token.client_id
                    && columns.expires_at == token.expires_at_unix_seconds
            });
        if !agrees {
            return Err(IntegrityError::TokenValueDisagrees {
                client_id: client_id(),
            });
        }
        Ok(())
    }
}

impl IntegrityError {
    /// The load check this refusal names, for an operator-facing start-up refusal.
    pub(crate) fn check(&self) -> &'static str {
        match self {
            Self::EmptyTenant { .. } => "row-tenant",
            Self::DuplicateChange { .. } => "change-set",
            Self::DeleteWithoutWitness { .. } | Self::WitnessDisagreesWithBase { .. } => "witness",
            Self::EntityCountExhausted => "entity-count",
            Self::EphemeralKey => "ephemeral-key",
            Self::HeadMalformed { .. } | Self::HeadFormatUnsupported { .. } => "head-format",
            Self::HeadOperatorMismatch => "head-operator",
            Self::HeadSignatureInvalid => "head-signature",
            Self::StaleHead { .. } => "head-revision",
            Self::RowShapeInvalid { .. } => "row-shape",
            Self::UnsupportedSchemaVersion { .. } => "row-schema",
            Self::UnknownCollection { .. } => "row-collection",
            Self::RowCountExceedsHead { .. } | Self::SetCountMismatch { .. } => "set-count",
            Self::RowMacInvalid { .. } => "row-mac",
            Self::RowWrittenAfterHead { .. } => "row-revision",
            Self::DuplicateRow { .. } | Self::RowsOutOfOrder { .. } => "row-order",
            Self::WitnessCollision { .. } => "witness-collision",
            Self::RowRefusedByLoader { .. } => "loader",
            Self::SetDigestMismatch => "set-digest",
            Self::TokenShapeInvalid { .. } => "token-shape",
            Self::TokenMacInvalid { .. } => "token-mac",
            Self::TokenIssuedAfterHead { .. } => "token-revision",
            Self::TokenValueDisagrees { .. } => "token-value",
            Self::TokensOutOfOrder { .. } => "token-order",
            Self::TokenRefusedByLoader { .. } => "token-loader",
            Self::ReceiptMacMissing { .. } | Self::ReceiptMacInvalid { .. } => "receipt-mac",
            Self::HistoryMacMalformed { .. }
            | Self::HistoryMacMissing { .. }
            | Self::HistoryMacInvalid { .. } => "history-mac",
        }
    }
}

#[cfg(test)]
#[path = "authority_integrity_tests.rs"]
mod tests;
