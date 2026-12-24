//! State coordinates and continuity rosters. A child of `evidence_persistence.rs`: it sees
//! that module's private items, and what the parent needs back is `pub(super)`.

use super::*;

// --------------------------------------------------------------------------
// State coordinates and the state manifest
// --------------------------------------------------------------------------

/// The exact durable coordinates of one ledger: the tenant evidence stream's high water,
/// row and binding counts, and a digest over every stored coordinate. Derived only from
/// the store, so any ledger instance over the same store reproduces it byte-for-byte.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct StateCoordinates {
    /// Greatest committed `tenant_sequence` of this tenant's evidence stream. Only
    /// this tenant's own journal rows advance it; unrelated commits anywhere else do
    /// not move it.
    pub(super) tenant_evidence_revision: u64,
    pub(super) record_count: usize,
    pub(super) transition_count: usize,
    pub(super) delivery_count: usize,
    pub(super) state_digest: String,
}

/// The canonical inputs to the state digest, sorted so the digest is independent of the order
/// the store happens to return rows in. Payload discriminator, per-record lifecycle revision,
/// and tombstone digest are bound so neither a counter rewrite nor physical erasure can reproduce
/// a prior manifest.
#[derive(Serialize)]
struct StateDigestInput {
    records: Vec<(String, String, String, u64, String, Option<String>)>,
    transitions: Vec<(String, String)>,
    deliveries: Vec<(String, u64, String, String)>,
}

/// The state coordinates of one cut in their governor-signed form. Only its digest leaves this
/// module: a snapshot names the exact evidence state it was derived from.
#[derive(Serialize)]
pub(super) struct EvidenceStateManifest {
    pub(super) schema_version: &'static str,
    pub(super) tenant_id: TenantId,
    pub(super) tenant_evidence_revision: u64,
    pub(super) record_count: usize,
    pub(super) transition_count: usize,
    pub(super) delivery_count: usize,
    pub(super) state_digest: String,
    pub(super) signature_hex: String,
}

/// The exact bytes a state manifest's governor signature covers: every manifest coordinate
/// except the signature itself.
#[derive(Serialize)]
struct EvidenceStateManifestSeal<'a> {
    schema_version: &'static str,
    tenant_id: &'a TenantId,
    tenant_evidence_revision: u64,
    record_count: usize,
    transition_count: usize,
    delivery_count: usize,
    state_digest: &'a str,
}

impl EvidenceStateManifest {
    pub(super) fn seal_bytes(&self) -> Result<Vec<u8>, EvidencePersistenceError> {
        let seal = EvidenceStateManifestSeal {
            schema_version: self.schema_version,
            tenant_id: &self.tenant_id,
            tenant_evidence_revision: self.tenant_evidence_revision,
            record_count: self.record_count,
            transition_count: self.transition_count,
            delivery_count: self.delivery_count,
            state_digest: &self.state_digest,
        };
        serde_json::to_vec(&seal).map_err(serialization_error)
    }
}

/// Derive the state coordinates of one tenant partition from the rows of one cut. Every row's
/// delivery binding must still resolve to its own witness digest; a row whose binding
/// disagrees is a divergence and refuses the derivation rather than being counted.
pub(super) fn compute_state_coordinates(
    tenant_evidence_revision: u64,
    records: &[ratahq_store::StoredEvidenceRecordCoordinate],
    transitions: &[ratahq_store::StoredEvidenceTransitionCoordinate],
    deliveries: &BTreeMap<EvidenceDeliveryKey, String>,
) -> Result<StateCoordinates, EvidencePersistenceError> {
    if deliveries.len() != records.len() + transitions.len() {
        return Err(corrupt(format!(
            "stored evidence delivery bindings count ({}) disagrees with records ({}) + transitions ({})",
            deliveries.len(),
            records.len(),
            transitions.len()
        )));
    }
    let mut record_coordinates: Vec<(String, String, String, u64, String, Option<String>)> =
        Vec::with_capacity(records.len());
    let mut transition_coordinates: Vec<(String, String)> = Vec::with_capacity(transitions.len());
    let mut delivery_coordinates: Vec<(String, u64, String, String)> =
        Vec::with_capacity(records.len() + transitions.len());

    for row in records {
        let bound = deliveries.get(&row.delivery).map(String::as_str);
        if bound != Some(row.record_sha256.as_str()) {
            return Err(corrupt(format!(
                "stored evidence record {}/{} delivery binding disagrees with its witness",
                row.record_kind, row.record_id
            )));
        }
        let (payload_kind, tombstone_digest) = if row.erased {
            ("erased".to_owned(), row.tombstone_sha256.clone())
        } else {
            ("available".to_owned(), None)
        };
        record_coordinates.push((
            row.record_kind.clone(),
            row.record_id.clone(),
            row.record_sha256.clone(),
            row.lifecycle_revision,
            payload_kind,
            tombstone_digest,
        ));
        delivery_coordinates.push((
            row.delivery.tenant_id.clone(),
            row.delivery.key_epoch,
            row.delivery.idempotency_key.clone(),
            row.record_sha256.clone(),
        ));
    }
    for row in transitions {
        let bound = deliveries.get(&row.delivery).map(String::as_str);
        if bound != Some(row.transition_sha256.as_str()) {
            return Err(corrupt(format!(
                "stored transition {} delivery binding disagrees with its witness",
                row.transition_id
            )));
        }
        transition_coordinates.push((row.transition_id.clone(), row.transition_sha256.clone()));
        delivery_coordinates.push((
            row.delivery.tenant_id.clone(),
            row.delivery.key_epoch,
            row.delivery.idempotency_key.clone(),
            row.transition_sha256.clone(),
        ));
    }

    record_coordinates.sort();
    transition_coordinates.sort();
    delivery_coordinates.sort();
    let delivery_count = delivery_coordinates.len();

    let digest_input = StateDigestInput {
        records: record_coordinates,
        transitions: transition_coordinates,
        deliveries: delivery_coordinates,
    };
    let digest_bytes = serde_json::to_vec(&digest_input).map_err(serialization_error)?;
    Ok(StateCoordinates {
        tenant_evidence_revision,
        record_count: records.len(),
        transition_count: transitions.len(),
        delivery_count,
        state_digest: sha256_digest(&digest_bytes),
    })
}

// --------------------------------------------------------------------------
// Canonical continuity with nondisclosure
// --------------------------------------------------------------------------

/// An internal control-group identity. It is never disclosed: the group
/// exists so shared influence can be counted without revealing which handle shares with which.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(transparent)]
pub struct ControlGroupId(String);

impl ControlGroupId {
    pub fn new(value: impl Into<String>) -> Result<Self, EvidenceContractError> {
        let value = value.into();
        validate_identifier("control_group_id", &value)?;
        Ok(Self(value))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ControlGroupId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for ControlGroupId {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = String::deserialize(deserializer)?;
        Self::new(value).map_err(serde::de::Error::custom)
    }
}

/// The continuity evidence for one membership handle. Only [`Established`](
/// ContinuityDisposition::Established) contributes to a shared-control budget; contested or
/// insufficient evidence fails closed as unavailable and never becomes suspicion or adverse
/// evidence about the handle.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ContinuityDisposition {
    Established,
    Contested,
    Insufficient,
}

/// One row of a canonical continuity roster: a membership handle partitioned into an internal
/// control group under a continuity disposition.
#[derive(Clone, Debug, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ContinuityEntry {
    pub membership_handle: MembershipHandle,
    pub control_group_id: ControlGroupId,
    pub disposition: ContinuityDisposition,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CanonicalContinuityRosterContent {
    pub tenant_id: TenantId,
    pub roster_version: u64,
    pub entries: Vec<ContinuityEntry>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct CanonicalContinuityRosterWire {
    pub schema_version: String,
    pub content: CanonicalContinuityRosterContent,
    pub signature_sha256: String,
    pub content_digest: String,
}

/// Decode and re-authenticate one stored continuity roster: schema, content-digest binding,
/// the governor signature carried alongside the bytes (C-E), and the duplicate-handle scan
/// (Ray4). A stored roster that no longer validates is corruption and refuses whatever read or
/// advance touched it, rather than being trusted because it once passed.
fn decode_and_verify_stored_roster(
    keys: &EvidenceKeyRegistry,
    stored: &StoredContinuityRoster,
) -> Result<CanonicalContinuityRosterWire, EvidencePersistenceError> {
    let wire: CanonicalContinuityRosterWire = serde_json::from_slice(&stored.roster.roster_bytes)
        .map_err(|error| {
        corrupt(format!(
            "stored continuity roster does not deserialize: {error}"
        ))
    })?;
    if wire.schema_version != CANONICAL_CONTINUITY_ROSTER_SCHEMA {
        return Err(corrupt(format!(
            "stored continuity roster binds schema {}",
            wire.schema_version
        )));
    }
    let content_bytes = serde_json::to_vec(&wire.content).map_err(serialization_error)?;
    if sha256_digest(&content_bytes) != wire.content_digest {
        return Err(corrupt(
            "stored continuity roster content digest does not bind its content".to_owned(),
        ));
    }
    // C-E: re-authenticate under the tenant's governor key. The signature was stored with the
    // bytes exactly so an opener holding the verifying key need not trust the row.
    keys.verify_governor_signature(
        &wire.content.tenant_id,
        &content_bytes,
        &stored.roster.signature_hex,
        &wire.signature_sha256,
    )
    .map_err(|error| {
        corrupt(format!(
            "stored continuity roster fails governor re-authentication: {error}"
        ))
    })?;
    // Ray4: re-run the duplicate-handle scan; a stored roster that repeats a handle is corrupt.
    let mut seen = BTreeSet::new();
    for entry in &wire.content.entries {
        if !seen.insert(entry.membership_handle.clone()) {
            return Err(corrupt(
                "stored continuity roster repeats a membership handle".to_owned(),
            ));
        }
    }
    Ok(wire)
}

/// Publish one tenant's canonical continuity roster. Governor-signed, forward-only, and
/// whole-replacing under a compare-and-set revision fence: the roster version must strictly
/// advance past the stored one, the content digest must bind the exact canonical content, the
/// governor signature is authenticated before any per-entry scan, and every membership handle
/// must appear once. The write is fenced against the revision read here, so a concurrent
/// publisher cannot silently discard this one.
pub async fn publish_continuity_roster<S: EvidenceV2Store>(
    store: &S,
    keys: &EvidenceKeyRegistry,
    wire: CanonicalContinuityRosterWire,
    signature_hex: &str,
) -> Result<(), EvidencePersistenceError> {
    if wire.schema_version != CANONICAL_CONTINUITY_ROSTER_SCHEMA {
        return Err(EvidencePersistenceError::Contract(
            EvidenceContractError::UnknownSchema {
                artifact: "canonical-continuity-roster",
            },
        ));
    }
    if wire.content.entries.len() > MAX_CONTINUITY_ENTRIES {
        return Err(EvidencePersistenceError::CollectionBound {
            artifact: "canonical-continuity-roster",
            field: "entries",
        });
    }
    require_digest(&wire.signature_sha256)?;
    require_digest(&wire.content_digest)?;
    let content_bytes = serde_json::to_vec(&wire.content).map_err(serialization_error)?;
    if sha256_digest(&content_bytes) != wire.content_digest {
        return Err(EvidencePersistenceError::Contract(
            EvidenceContractError::ContentDigestMismatch,
        ));
    }
    // Ray3: authenticate the governor signature immediately after the schema and digest-format
    // checks, before any per-entry scan. An unauthenticated roster is refused without spending
    // work iterating entries an attacker may have chosen.
    keys.verify_governor_signature(
        &wire.content.tenant_id,
        &content_bytes,
        signature_hex,
        &wire.signature_sha256,
    )?;
    // The per-entry duplicate-handle scan runs only once the signature authenticates the whole.
    let mut seen = BTreeSet::new();
    for entry in &wire.content.entries {
        if !seen.insert(entry.membership_handle.clone()) {
            return Err(EvidencePersistenceError::RosterHandleDuplicate);
        }
    }
    // W-E: read the stored revision for the compare-and-set fence, and validate the stored
    // roster through the same governance-internal opener the rest of the crate uses. Forward-only
    // against the stored version; a stored roster that no longer validates refuses the advance
    // rather than being replaced over unreadable state.
    let stored = store
        .get_continuity_roster(wire.content.tenant_id.as_str())
        .await?;
    let expected = stored.as_ref().map(|row| row.revision);
    if let Some(row) = &stored {
        let current = decode_and_verify_stored_roster(keys, row)?;
        if wire.content.roster_version <= current.content.roster_version {
            return Err(EvidencePersistenceError::RosterVersionRefused);
        }
    }
    let roster_bytes = serde_json::to_vec(&wire).map_err(serialization_error)?;
    store
        .put_continuity_roster(
            wire.content.tenant_id.as_str(),
            &SealedContinuityRoster {
                roster_bytes,
                signature_hex: signature_hex.to_owned(),
            },
            expected,
        )
        .await?;
    Ok(())
}

/// Bind a stored continuity roster to the latest journaled `ContinuityRosterReplaced`
/// `roster_sha256` (R5 C5), catching stale, rolled-back, or unjournaled roster rows.
pub(crate) fn verify_continuity_roster_freshness(
    stored: Option<&StoredContinuityRoster>,
    latest_journaled_sha256: Option<&str>,
) -> Result<(), EvidencePersistenceError> {
    match (stored, latest_journaled_sha256) {
        (None, None) => Ok(()),
        (None, Some(expected)) => Err(corrupt(format!(
            "journal records continuity roster {expected} with no stored row"
        ))),
        (Some(_), None) => Err(corrupt(
            "stored continuity roster has no journal event".to_owned(),
        )),
        (Some(row), Some(expected)) => {
            let actual = bytes_sha256(&row.roster.roster_bytes);
            if actual != expected {
                return Err(corrupt(format!(
                    "stored continuity roster digest {actual} disagrees with latest journaled \
                     roster_sha256 {expected}"
                )));
            }
            Ok(())
        }
    }
}

/// Read one tenant's sealed canonical continuity roster and verify its freshness against a
/// caller-supplied journal witness `latest_journaled_sha256`, re-authenticating its governor
/// signature and re-checking its schema, content digest, and handle uniqueness.
pub(crate) async fn open_continuity_roster_with_witness<S: EvidenceV2Store>(
    store: &S,
    keys: &EvidenceKeyRegistry,
    tenant_id: &TenantId,
    latest_journaled_sha256: Option<&str>,
) -> Result<Option<CanonicalContinuityRosterWire>, EvidencePersistenceError> {
    let stored = store.get_continuity_roster(tenant_id.as_str()).await?;
    verify_continuity_roster_freshness(stored.as_ref(), latest_journaled_sha256)?;
    let Some(stored) = stored else {
        return Ok(None);
    };
    Ok(Some(decode_and_verify_stored_roster(keys, &stored)?))
}

/// Resolve one handle's internal control group for crate-owned derivation only: the group
/// identity must remain inside an in-memory derivation. Unknown, contested, or insufficient
/// continuity remains unavailable.
pub(crate) fn derivation_control_group_id<'a>(
    roster: &'a CanonicalContinuityRosterWire,
    handle: &MembershipHandle,
) -> Result<&'a ControlGroupId, EvidencePersistenceError> {
    let entry = roster
        .content
        .entries
        .iter()
        .find(|entry| &entry.membership_handle == handle)
        .ok_or(EvidencePersistenceError::ContinuityUnavailable)?;
    if entry.disposition != ContinuityDisposition::Established {
        return Err(EvidencePersistenceError::ContinuityUnavailable);
    }
    Ok(&entry.control_group_id)
}
